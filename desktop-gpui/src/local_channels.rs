//! Local OpenClaw/Hermes-style QR Channel Pairing Bridge for Local Bots.
//!
//! Enables WhatsApp, Signal, and Telegram QR channel pairing directly on the user's machine
//! without requiring a Cloud microVM. All session state and auth credentials live strictly under
//! `~/.eigna-bots/channels/{bot_id}/{channel}/` with `0700` permissions on Unix.

use crate::cloud_vms::{ChannelActionPayload, ChannelState};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const SUPPORTED_CHANNELS: [&str; 3] = ["whatsapp", "signal", "telegram"];

const WHATSAPP_BRIDGE_SCRIPT: &str = r#"import fs from 'node:fs';
import path from 'node:path';
import makeWASocket, {
  DisconnectReason,
  fetchLatestBaileysVersion,
  useMultiFileAuthState,
} from '@whiskeysockets/baileys';

const [authDir, statePath, deviceName = 'Eigna Bots'] = process.argv.slice(2);
if (!authDir || !statePath) {
  process.exit(1);
}

fs.mkdirSync(authDir, { recursive: true, mode: 0o700 });

function readState() {
  try {
    return JSON.parse(fs.readFileSync(statePath, 'utf8'));
  } catch {
    return {
      channel: 'whatsapp',
      status: 'disconnected',
      qr: null,
      qr_version: 0,
      linked_identity: null,
      dm_policy: 'pairing',
      allow_from: [],
      pairing_requests: [],
      last_error: null,
      updated_at: '',
    };
  }
}

function writeState(patch) {
  const prev = readState();
  const next = {
    ...prev,
    ...patch,
    channel: 'whatsapp',
    updated_at: new Date().toISOString(),
  };
  const tmp = `${statePath}.tmp`;
  fs.writeFileSync(tmp, JSON.stringify(next, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, statePath);
}

let qrVersion = readState().qr_version || 0;

async function start() {
  const { state, saveCreds } = await useMultiFileAuthState(authDir);
  let version;
  try {
    const latest = await fetchLatestBaileysVersion();
    version = latest.version;
  } catch {
    version = undefined;
  }

  const sock = makeWASocket({
    auth: state,
    version,
    browser: [deviceName, 'Desktop', '1.0.0'],
    printQRInTerminal: false,
    syncFullHistory: false,
    markOnlineOnConnect: false,
  });

  sock.ev.on('creds.update', saveCreds);

  sock.ev.on('connection.update', (update) => {
    const { connection, lastDisconnect, qr } = update;
    if (qr) {
      qrVersion += 1;
      writeState({
        status: 'awaiting_scan',
        qr,
        qr_version: qrVersion,
        last_error: null,
      });
    }
    if (connection === 'open') {
      const rawId = sock.user?.id || '';
      const phone = rawId.split(':')[0]?.split('@')[0] || '';
      const identity = phone ? `+${phone}` : (sock.user?.name || 'WhatsApp Linked');
      writeState({
        status: 'connected',
        qr: null,
        linked_identity: identity,
        last_error: null,
      });
    } else if (connection === 'close') {
      const code = lastDisconnect?.error?.output?.statusCode;
      if (code === DisconnectReason.loggedOut) {
        writeState({
          status: 'disconnected',
          qr: null,
          linked_identity: null,
          last_error: null,
        });
        process.exit(0);
      } else if (code === DisconnectReason.restartRequired) {
        start().catch((err) => {
          writeState({ status: 'error', last_error: String(err?.message || err) });
          process.exit(1);
        });
      }
    }
  });
}

start().catch((err) => {
  writeState({ status: 'error', last_error: String(err?.message || err) });
  process.exit(1);
});
"#;

fn active_bridge_pids() -> &'static Mutex<HashMap<(String, String), u32>> {
    static PIDS: OnceLock<Mutex<HashMap<(String, String), u32>>> = OnceLock::new();
    PIDS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn now_iso_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{secs}")
}

pub fn normalize_channel_slug(channel: &str) -> &'static str {
    match channel.trim().to_ascii_lowercase().as_str() {
        "signal" => "signal",
        "telegram" => "telegram",
        _ => "whatsapp",
    }
}

pub fn sanitize_segment(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "default".to_string()
    } else {
        cleaned
    }
}

pub fn default_eigna_home_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join(".eigna-bots");
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let trimmed = profile.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join(".eigna-bots");
        }
    }
    std::env::temp_dir().join("eigna-bots")
}

pub fn local_channels_root() -> PathBuf {
    default_eigna_home_dir().join("channels")
}

pub fn local_channel_bridge_dir() -> PathBuf {
    default_eigna_home_dir().join("channel-bridge")
}

fn ensure_private_dir(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| format!("Failed to create {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

pub fn channel_dir_at(root: &Path, bot_id: &str, channel: &str) -> PathBuf {
    root.join(sanitize_segment(bot_id))
        .join(normalize_channel_slug(channel))
}

fn state_file_path(root: &Path, bot_id: &str, channel: &str) -> PathBuf {
    channel_dir_at(root, bot_id, channel).join("state.json")
}

pub fn default_channel_state(channel: &str) -> ChannelState {
    ChannelState {
        channel: normalize_channel_slug(channel).to_string(),
        status: "disconnected".to_string(),
        qr: None,
        qr_version: 0,
        linked_identity: None,
        dm_policy: "pairing".to_string(),
        allow_from: Vec::new(),
        pairing_requests: Vec::new(),
        last_error: None,
        updated_at: String::new(),
    }
}

pub fn load_local_channel_state_at(root: &Path, bot_id: &str, channel: &str) -> ChannelState {
    let norm = normalize_channel_slug(channel);
    let path = state_file_path(root, bot_id, norm);
    let Ok(raw) = fs::read_to_string(&path) else {
        return default_channel_state(norm);
    };
    serde_json::from_str::<ChannelState>(&raw)
        .map(|mut s| {
            s.channel = norm.to_string();
            s
        })
        .unwrap_or_else(|_| default_channel_state(norm))
}

pub fn save_local_channel_state_at(
    root: &Path,
    bot_id: &str,
    state: &ChannelState,
) -> Result<(), String> {
    let dir = channel_dir_at(root, bot_id, &state.channel);
    ensure_private_dir(&dir)?;
    let path = dir.join("state.json");
    let tmp = dir.join("state.json.tmp");
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Failed to serialize channel state: {e}"))?;
    fs::write(&tmp, json).map_err(|e| format!("Failed to write {}: {e}", tmp.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, &path).map_err(|e| format!("Failed to commit {}: {e}", path.display()))?;
    Ok(())
}

pub fn list_local_channels_at(root: &Path, bot_id: &str) -> Vec<ChannelState> {
    SUPPORTED_CHANNELS
        .iter()
        .map(|ch| load_local_channel_state_at(root, bot_id, ch))
        .collect()
}

pub fn list_local_channels(bot_id: &str) -> Vec<ChannelState> {
    list_local_channels_at(&local_channels_root(), bot_id)
}

fn stop_active_bridge_process(bot_id: &str, channel: &str) {
    let key = (
        sanitize_segment(bot_id),
        normalize_channel_slug(channel).to_string(),
    );
    let pid = {
        let mut guard = active_bridge_pids()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.remove(&key)
    };
    if let Some(pid) = pid {
        #[cfg(unix)]
        {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        #[cfg(windows)]
        {
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

fn record_active_bridge_pid(bot_id: &str, channel: &str, pid: u32) {
    let key = (
        sanitize_segment(bot_id),
        normalize_channel_slug(channel).to_string(),
    );
    let mut guard = active_bridge_pids()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    guard.insert(key, pid);
}

pub fn apply_local_channel_action_at(
    root: &Path,
    bot_id: &str,
    channel: &str,
    payload: &ChannelActionPayload,
) -> Result<ChannelState, String> {
    let norm = normalize_channel_slug(channel);
    let mut state = load_local_channel_state_at(root, bot_id, norm);
    match payload.action.trim().to_ascii_lowercase().as_str() {
        "set_policy" => {
            if let Some(policy) = payload.dm_policy.as_deref() {
                let p = policy.trim().to_ascii_lowercase();
                if matches!(p.as_str(), "pairing" | "allowlist" | "disabled") {
                    state.dm_policy = p;
                }
            }
            if let Some(allow) = payload.allow_from.clone() {
                state.allow_from = allow;
            }
            state.last_error = None;
            state.updated_at = now_iso_utc();
            save_local_channel_state_at(root, bot_id, &state)?;
            Ok(state)
        }
        "approve" => {
            if let Some(code) = payload.code.as_deref().map(str::trim) {
                if let Some(pos) = state
                    .pairing_requests
                    .iter()
                    .position(|r| r.code.eq_ignore_ascii_case(code))
                {
                    let req = state.pairing_requests.remove(pos);
                    if !state.allow_from.iter().any(|s| s == &req.sender_id) {
                        state.allow_from.push(req.sender_id);
                    }
                }
            }
            state.last_error = None;
            state.updated_at = now_iso_utc();
            save_local_channel_state_at(root, bot_id, &state)?;
            Ok(state)
        }
        "dismiss" => {
            if let Some(code) = payload.code.as_deref().map(str::trim) {
                state
                    .pairing_requests
                    .retain(|r| !r.code.eq_ignore_ascii_case(code));
            }
            state.last_error = None;
            state.updated_at = now_iso_utc();
            save_local_channel_state_at(root, bot_id, &state)?;
            Ok(state)
        }
        "logout" => {
            stop_active_bridge_process(bot_id, norm);
            let dir = channel_dir_at(root, bot_id, norm);
            let _ = fs::remove_dir_all(dir.join("auth"));
            let _ = fs::remove_dir_all(dir.join("signal-data"));
            state.status = "disconnected".to_string();
            state.qr = None;
            state.linked_identity = None;
            state.last_error = None;
            state.updated_at = now_iso_utc();
            save_local_channel_state_at(root, bot_id, &state)?;
            Ok(state)
        }
        other => Err(format!("Unsupported local channel action: {other}")),
    }
}

pub fn apply_local_channel_action(
    bot_id: &str,
    channel: &str,
    payload: &ChannelActionPayload,
) -> Result<ChannelState, String> {
    apply_local_channel_action_at(&local_channels_root(), bot_id, channel, payload)
}

pub fn parse_signal_link_uri(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.starts_with("sgnl://linkdevice?") || trimmed.starts_with("tsdevice:/?") {
        return Some(trimmed.to_string());
    }
    for token in trimmed.split_whitespace() {
        if token.starts_with("sgnl://linkdevice?") || token.starts_with("tsdevice:/?") {
            return Some(token.to_string());
        }
    }
    None
}

pub fn ensure_whatsapp_bridge_script_at(bridge_dir: &Path) -> Result<PathBuf, String> {
    ensure_private_dir(bridge_dir)?;
    let pkg_path = bridge_dir.join("package.json");
    if !pkg_path.exists() {
        let pkg = r#"{
  "name": "eigna-local-channel-bridge",
  "version": "1.0.0",
  "private": true,
  "type": "module"
}
"#;
        fs::write(&pkg_path, pkg)
            .map_err(|e| format!("Failed to write {}: {e}", pkg_path.display()))?;
    }
    let script_path = bridge_dir.join("whatsapp-bridge.mjs");
    fs::write(&script_path, WHATSAPP_BRIDGE_SCRIPT)
        .map_err(|e| format!("Failed to write {}: {e}", script_path.display()))?;
    Ok(script_path)
}

fn command_exists(bin: &str, version_arg: &str) -> bool {
    Command::new(bin)
        .arg(version_arg)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn start_local_whatsapp_pair(
    root: &Path,
    bridge_dir: &Path,
    bot_id: &str,
    force_refresh: bool,
    device_name: &str,
) -> Result<ChannelState, String> {
    if !command_exists("node", "--version") {
        return Err(
            "Node.js 20+ is required for local WhatsApp QR pairing. Install Node.js or switch this Bot to Eigna Cloud."
                .to_string(),
        );
    }

    let script_path = ensure_whatsapp_bridge_script_at(bridge_dir)?;
    let baileys_dir = bridge_dir
        .join("node_modules")
        .join("@whiskeysockets")
        .join("baileys");

    if !baileys_dir.exists() {
        if !command_exists("pnpm", "--version") {
            return Err(
                "pnpm is required to initialize the local WhatsApp QR bridge. Install pnpm or switch this Bot to Eigna Cloud."
                    .to_string(),
            );
        }
        let status = Command::new("pnpm")
            .args([
                "add",
                "--dir",
                &bridge_dir.to_string_lossy(),
                "@whiskeysockets/baileys",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("Failed to initialize local WhatsApp bridge: {e}"))?;
        if !status.status.success() {
            return Err(
                "Could not install local WhatsApp QR bridge dependencies. Check your network connection or try again."
                    .to_string(),
            );
        }
    }

    let ch_dir = channel_dir_at(root, bot_id, "whatsapp");
    let auth_dir = ch_dir.join("auth");
    ensure_private_dir(&auth_dir)?;
    let state_path = ch_dir.join("state.json");

    if force_refresh {
        stop_active_bridge_process(bot_id, "whatsapp");
        let _ = fs::remove_dir_all(&auth_dir);
        ensure_private_dir(&auth_dir)?;
    }

    let mut initial = load_local_channel_state_at(root, bot_id, "whatsapp");
    if force_refresh {
        initial.qr = None;
        initial.status = "disconnected".to_string();
        initial.linked_identity = None;
        initial.last_error = None;
    }
    let prev_qr_version = initial.qr_version;
    save_local_channel_state_at(root, bot_id, &initial)?;

    let child = Command::new("node")
        .arg(&script_path)
        .arg(&auth_dir)
        .arg(&state_path)
        .arg(device_name)
        .current_dir(bridge_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to start local WhatsApp QR bridge: {e}"))?;

    record_active_bridge_pid(bot_id, "whatsapp", child.id());

    // Wait briefly for the first real QR payload or immediate reconnect.
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(250));
        let cur = load_local_channel_state_at(root, bot_id, "whatsapp");
        if cur.status == "connected"
            || cur.status == "error"
            || (cur.status == "awaiting_scan"
                && cur.qr.as_deref().is_some_and(|q| !q.trim().is_empty())
                && (!force_refresh || cur.qr_version > prev_qr_version))
        {
            return Ok(cur);
        }
    }

    Ok(load_local_channel_state_at(root, bot_id, "whatsapp"))
}

fn start_local_signal_pair(
    root: &Path,
    bot_id: &str,
    force_refresh: bool,
    device_name: &str,
) -> Result<ChannelState, String> {
    if !command_exists("signal-cli", "--version") {
        return Err(
            "Install signal-cli (brew install signal-cli) for local Signal QR pairing, or switch this Bot to Eigna Cloud."
                .to_string(),
        );
    }

    let ch_dir = channel_dir_at(root, bot_id, "signal");
    let data_dir = ch_dir.join("signal-data");
    ensure_private_dir(&data_dir)?;

    if force_refresh {
        stop_active_bridge_process(bot_id, "signal");
    }

    let mut child = Command::new("signal-cli")
        .arg("--config")
        .arg(&data_dir)
        .arg("link")
        .arg("-n")
        .arg(device_name)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to launch signal-cli link: {e}"))?;

    record_active_bridge_pid(bot_id, "signal", child.id());

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "signal-cli link did not expose stdout".to_string())?;
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let mut found_uri: Option<String> = None;

    for _ in 0..8 {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                if let Some(uri) = parse_signal_link_uri(&line) {
                    found_uri = Some(uri);
                    break;
                }
            }
            Err(_) => break,
        }
    }

    let Some(uri) = found_uri else {
        stop_active_bridge_process(bot_id, "signal");
        return Err("signal-cli did not emit a Signal link QR URI. Try again.".to_string());
    };

    let mut state = load_local_channel_state_at(root, bot_id, "signal");
    state.status = "awaiting_scan".to_string();
    state.qr = Some(uri);
    state.qr_version = state.qr_version.saturating_add(1);
    state.last_error = None;
    state.updated_at = now_iso_utc();
    save_local_channel_state_at(root, bot_id, &state)?;

    let root_bg = root.to_path_buf();
    let bot_id_bg = bot_id.to_string();
    std::thread::spawn(move || {
        if let Ok(exit) = child.wait() {
            if exit.success() {
                let mut cur = load_local_channel_state_at(&root_bg, &bot_id_bg, "signal");
                cur.status = "connected".to_string();
                cur.qr = None;
                cur.linked_identity = Some("Signal Linked".to_string());
                cur.last_error = None;
                cur.updated_at = now_iso_utc();
                let _ = save_local_channel_state_at(&root_bg, &bot_id_bg, &cur);
            }
        }
    });

    Ok(state)
}

/// Starts OpenClaw-style local QR pairing for a Local Bot (zero Cloud microVM required).
pub fn start_local_channel_pair(
    bot_id: &str,
    channel: &str,
    force_refresh: bool,
    device_name: &str,
) -> Result<ChannelState, String> {
    let root = local_channels_root();
    let bridge_dir = local_channel_bridge_dir();
    match normalize_channel_slug(channel) {
        "whatsapp" => {
            start_local_whatsapp_pair(&root, &bridge_dir, bot_id, force_refresh, device_name)
        }
        "signal" => start_local_signal_pair(&root, bot_id, force_refresh, device_name),
        "telegram" => Err(
            "Local Telegram QR pairing requires a Cloud Bot or a Telegram Bot token in Plugins."
                .to_string(),
        ),
        _ => Err("Unsupported channel.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud_vms::ChannelPairingRequest;

    fn temp_test_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("eigna-local-channels-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn list_local_channels_defaults_to_three_disconnected_channels() {
        let root = temp_test_dir("defaults");
        let list = list_local_channels_at(&root, "cw-local-1");
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].channel, "whatsapp");
        assert_eq!(list[1].channel, "signal");
        assert_eq!(list[2].channel, "telegram");
        assert!(list.iter().all(|c| c.status == "disconnected"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn local_channel_actions_persist_policy_approve_dismiss_and_logout() {
        let root = temp_test_dir("actions");
        let mut initial = default_channel_state("whatsapp");
        initial.status = "connected".into();
        initial.linked_identity = Some("+34 600 112 233".into());
        initial.pairing_requests = vec![
            ChannelPairingRequest {
                code: "K7M4P2".into(),
                sender_id: "+34 612 001 442".into(),
                sender_label: "Elena".into(),
                requested_at: "2026-12-10T01:00:00Z".into(),
            },
            ChannelPairingRequest {
                code: "R9T2W8".into(),
                sender_id: "+41 79 310 8821".into(),
                sender_label: "Marco".into(),
                requested_at: "2026-12-10T01:01:00Z".into(),
            },
        ];
        save_local_channel_state_at(&root, "cw-local-2", &initial).unwrap();

        let approved = apply_local_channel_action_at(
            &root,
            "cw-local-2",
            "whatsapp",
            &ChannelActionPayload::approve("K7M4P2"),
        )
        .unwrap();
        assert_eq!(approved.allow_from, vec!["+34 612 001 442"]);
        assert_eq!(approved.pairing_requests.len(), 1);

        let dismissed = apply_local_channel_action_at(
            &root,
            "cw-local-2",
            "whatsapp",
            &ChannelActionPayload::dismiss("R9T2W8"),
        )
        .unwrap();
        assert!(dismissed.pairing_requests.is_empty());

        let policy_updated = apply_local_channel_action_at(
            &root,
            "cw-local-2",
            "whatsapp",
            &ChannelActionPayload::set_policy("allowlist", None),
        )
        .unwrap();
        assert_eq!(policy_updated.dm_policy, "allowlist");

        let logged_out = apply_local_channel_action_at(
            &root,
            "cw-local-2",
            "whatsapp",
            &ChannelActionPayload::logout(),
        )
        .unwrap();
        assert_eq!(logged_out.status, "disconnected");
        assert!(logged_out.linked_identity.is_none());
        assert!(logged_out.qr.is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn parse_signal_link_uri_extracts_sgnl_and_tsdevice_uris() {
        assert_eq!(
            parse_signal_link_uri("sgnl://linkdevice?uuid=abc&pub_key=xyz").as_deref(),
            Some("sgnl://linkdevice?uuid=abc&pub_key=xyz")
        );
        assert_eq!(
            parse_signal_link_uri("Link URI: tsdevice:/?uuid=123&pub_key=456").as_deref(),
            Some("tsdevice:/?uuid=123&pub_key=456")
        );
        assert!(parse_signal_link_uri("Waiting for Signal daemon...").is_none());
    }

    #[test]
    fn sanitize_segment_blocks_path_traversal_and_writes_bridge_script() {
        assert_eq!(sanitize_segment("../etc/passwd"), "___etc_passwd");
        let bridge = temp_test_dir("bridge");
        let script = ensure_whatsapp_bridge_script_at(&bridge).unwrap();
        assert!(script.exists());
        assert!(bridge.join("package.json").exists());
        let _ = fs::remove_dir_all(&bridge);
    }
}
