//! Multi-Device Presence ("Devices") and Peer-to-Peer Device Mesh over `eigna://` PQ.
//!
//! Every local Bot is anchored to the exact computer/device running it (for example
//! `Alexs MacBook Pro`, `Mac Studio`, `DGX Spark`, or `Cloud VM` for isolated cloud microVMs).
//!
//! Zero-config 5-tier transport stack (every peer frame sealed in `eigna://` PQ encryption):
//! 1. `Local` (`0 ms`, same machine)
//! 2. `TailscaleDirect` (auto-detected `100.64.0.0/10` Tailscale CGNAT peer fast-path)
//! 3. `LanDirect` (auto-detected private LAN subnet peer fast-path)
//! 4. `IrohP2p` (embedded `iroh` QUIC NAT hole-punching + DERP relay node ID)
//! 5. `PqGatewayRelay` (`POST/GET /v1/devices/{id}/relay` ciphertext-only fallback)

use crate::api::{
    eigna_bot_uri, CoWorker, EIGNA_ORIGIN_HEADER_VALUE, EIGNA_PROTOCOL_HEADER,
    EIGNA_PROTOCOL_HEADER_VALUE,
};
use crate::pq_auth::{is_pq_api_key, sign_pq_request};
use crate::pq_vault::{install_pq_tls_provider, write_private_file_0600};
use crate::storage::home_dir;
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use eigna_protocol::{
    open_envelope, seal_envelope, EignaEnvelope, EignaIdentity, EignaPublicIdentity, EignaUri,
    SUITE_ID_V1,
};
use eigna_sandboxd::{
    derive_iroh_node_id, validate_iroh_node_id, CloudVmPowerState, SandboxRuntimeMode,
    DEFAULT_EIGNA_RELAY_URL,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const DEVICE_IDENTITY_SCHEMA_V1: &str = "eigna-device-v1";
pub const DEVICE_RELAY_ENVELOPE_SCHEMA_V1: &str = "eigna-device-relay-v1";
pub const DEVICES_HEARTBEAT_PATH: &str = "/v1/devices/heartbeat";
pub const DEVICES_LIST_PATH: &str = "/v1/devices";
pub const DEVICE_PEER_PORT: u16 = 47_291;

/// Hardware / platform class for a workspace device.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    #[default]
    Mac,
    Linux,
    Windows,
    Ios,
    Android,
    CloudVm,
}

impl DeviceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mac => "macOS",
            Self::Linux => "Linux",
            Self::Windows => "Windows",
            Self::Ios => "iOS",
            Self::Android => "Android",
            Self::CloudVm => "Eigna Cloud",
        }
    }

    pub fn from_os_name(os: &str) -> Self {
        match os.trim().to_ascii_lowercase().as_str() {
            "macos" | "darwin" | "mac" => Self::Mac,
            "linux" => Self::Linux,
            "windows" | "win32" | "win64" => Self::Windows,
            "ios" => Self::Ios,
            "android" => Self::Android,
            "cloud_vm" | "cloud-vm" | "cloudvm" => Self::CloudVm,
            _ => Self::Linux,
        }
    }

    pub fn current() -> Self {
        Self::from_os_name(std::env::consts::OS)
    }
}

/// 5-tier device-to-device transport priority, all wrapped end-to-end in `eigna://` PQ.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum DeviceTransport {
    Local,
    TailscaleDirect,
    LanDirect,
    IrohP2p,
    PqGatewayRelay,
}

impl DeviceTransport {
    pub fn badge_label(self) -> &'static str {
        match self {
            Self::Local => "This device",
            Self::TailscaleDirect => "Tailscale Direct · PQ",
            Self::LanDirect => "LAN Direct · PQ",
            Self::IrohP2p => "P2P Mesh · PQ",
            Self::PqGatewayRelay => "Encrypted Relay · PQ",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::TailscaleDirect => "Tailscale Direct",
            Self::LanDirect => "LAN Direct",
            Self::IrohP2p => "P2P Mesh",
            Self::PqGatewayRelay => "Encrypted Relay",
        }
    }
}

fn deserialize_string_or_null<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

/// Presence record for one device in the user's Eigna workspace.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceDevice {
    #[serde(alias = "deviceId", alias = "id")]
    pub device_id: String,
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub hostname: String,
    #[serde(
        default,
        alias = "displayName",
        deserialize_with = "deserialize_string_or_null"
    )]
    pub display_name: String,
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub os: String,
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub arch: String,
    #[serde(default, alias = "deviceKind")]
    pub device_kind: DeviceKind,
    #[serde(
        default,
        alias = "irohNodeId",
        deserialize_with = "deserialize_string_or_null"
    )]
    pub iroh_node_id: String,
    #[serde(
        default,
        alias = "tailscaleIp",
        skip_serializing_if = "Option::is_none"
    )]
    pub tailscale_ip: Option<String>,
    #[serde(default, alias = "lanIp", skip_serializing_if = "Option::is_none")]
    pub lan_ip: Option<String>,
    #[serde(
        default,
        alias = "pqPubkeyFingerprint",
        alias = "pq_fingerprint",
        alias = "pqFingerprint",
        deserialize_with = "deserialize_string_or_null"
    )]
    pub pq_pubkey_fingerprint: String,
    #[serde(default, alias = "hostedBotIds", alias = "bot_ids", alias = "botIds")]
    pub hosted_bot_ids: Vec<String>,
    #[serde(default)]
    pub online: bool,
    #[serde(
        default,
        alias = "lastSeenAt",
        deserialize_with = "deserialize_string_or_null"
    )]
    pub last_seen_at: String,
    #[serde(default, alias = "isCurrentDevice")]
    pub is_current_device: bool,
}

impl WorkspaceDevice {
    /// Clean human display name for UI labels (for example `Alexs MacBook Air`).
    pub fn effective_name(&self) -> String {
        let trimmed = self.display_name.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        normalize_device_hostname(&self.hostname)
    }

    /// Compact `os · arch` platform string for device cards.
    pub fn platform_summary(&self) -> String {
        let os_label = match self.os.trim().to_ascii_lowercase().as_str() {
            "macos" | "darwin" => "macOS".to_string(),
            "linux" => "Linux".to_string(),
            "windows" => "Windows".to_string(),
            "ios" => "iOS".to_string(),
            "android" => "Android".to_string(),
            "" => self.device_kind.label().to_string(),
            other => other.to_string(),
        };
        let arch = self.arch.trim();
        if arch.is_empty() {
            os_label
        } else {
            format!("{os_label} · {arch}")
        }
    }

    /// Short fingerprint for compact display of the embedded `iroh` Node ID.
    pub fn short_iroh_id(&self) -> String {
        short_hex_id(&self.iroh_node_id)
    }

    /// Short fingerprint for the device's `eigna://` PQ public key.
    pub fn short_pq_fingerprint(&self) -> String {
        short_hex_id(&self.pq_pubkey_fingerprint)
    }
}

fn short_hex_id(raw: &str) -> String {
    let clean = raw.trim();
    if clean.is_empty() {
        return "pending".to_string();
    }
    let chars: Vec<char> = clean.chars().collect();
    if chars.len() <= 16 {
        return clean.to_string();
    }
    let head: String = chars.iter().take(8).collect();
    let tail: String = chars[chars.len().saturating_sub(6)..].iter().collect();
    format!("{head}…{tail}")
}

/// Stable device identity persisted in `~/.config/eigna/device.json` (`0600`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PersistedDeviceIdentity {
    pub schema: String,
    pub device_id: String,
    pub hostname: String,
    pub display_name: String,
    pub os: String,
    pub arch: String,
    pub device_kind: DeviceKind,
    pub iroh_node_id: String,
    pub pq_pubkey_fingerprint: String,
    pub created_at_epoch: u64,
}

/// Detected local interface IPs parsed from OS network output.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DetectedNetworkIps {
    pub tailscale_ip: Option<String>,
    pub lan_ip: Option<String>,
}

/// Resolved host machine placement for a single Bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotDevicePlacement {
    pub label: String,
    pub device_id: Option<String>,
    pub online: bool,
    pub is_cloud_vm: bool,
    pub is_current_device: bool,
    pub transport: DeviceTransport,
}

/// Formats an OS hostname into a crisp human-readable label.
///
/// Examples:
/// - `Alexs-MacBook-Air.local` -> `Alexs MacBook Air`
/// - `Mac-Studio.local` -> `Mac Studio`
/// - `dgx-spark.ts.net` -> `dgx spark`
pub fn normalize_device_hostname(raw: &str) -> String {
    let mut cleaned = raw.trim().to_string();
    if cleaned.is_empty() {
        return "This computer".to_string();
    }
    let lower = cleaned.to_ascii_lowercase();
    for suffix in [
        ".home.arpa",
        ".localdomain",
        ".local",
        ".lan",
        ".home",
        ".ts.net",
    ] {
        if lower.ends_with(suffix) && cleaned.len() > suffix.len() {
            cleaned.truncate(cleaned.len() - suffix.len());
            break;
        }
    }
    let spaced: String = cleaned
        .chars()
        .map(|ch| if ch == '-' || ch == '_' { ' ' } else { ch })
        .collect();
    let collapsed = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        "This computer".to_string()
    } else {
        collapsed
    }
}

/// Returns true when `ip` lies inside Tailscale's RFC 6598 CGNAT range (`100.64.0.0/10`).
pub fn is_tailscale_cgnat_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 100 && (64..=127).contains(&b)
}

/// Returns true when `ip` is a standard RFC 1918 private LAN address
/// (`10.0.0.0/8`, `172.16.0.0/12`, or Class C private LAN).
pub fn is_private_lan_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168)
}

fn parse_ipv4_token(token: &str) -> Option<Ipv4Addr> {
    let trimmed = token.trim().trim_matches(|c: char| {
        matches!(
            c,
            ',' | ';' | '(' | ')' | '[' | ']' | '{' | '}' | '"' | '\''
        )
    });
    let bare = trimmed.split('/').next().unwrap_or(trimmed);
    bare.parse::<Ipv4Addr>().ok()
}

fn parse_tailscale_ip(raw: &str) -> Option<Ipv4Addr> {
    parse_ipv4_token(raw).filter(|ip| is_tailscale_cgnat_ipv4(*ip))
}

fn parse_private_lan_ip(raw: &str) -> Option<Ipv4Addr> {
    parse_ipv4_token(raw).filter(|ip| is_private_lan_ipv4(*ip))
}

/// Returns true when two private LAN IPv4 addresses are distinct peers on the same `/24` subnet.
pub fn same_lan_subnet(local_lan_ip: &str, target_lan_ip: &str) -> bool {
    let (Some(a), Some(b)) = (
        parse_private_lan_ip(local_lan_ip),
        parse_private_lan_ip(target_lan_ip),
    ) else {
        return false;
    };
    if a == b {
        return false;
    }
    let ao = a.octets();
    let bo = b.octets();
    ao[0] == bo[0] && ao[1] == bo[1] && ao[2] == bo[2]
}

/// Pure interface-IP parser extracting the first Tailscale CGNAT IP (`100.64.0.0/10`) and
/// private LAN IP (`10/8`, `172.16/12`, or Class C private LAN) from OS network tool output
/// (macOS/BSD `ifconfig`, Linux `ip -o -4 addr show`, Windows `ipconfig`, or raw IP lines).
pub fn parse_interface_ips(raw_output: &str) -> DetectedNetworkIps {
    let mut detected = DetectedNetworkIps::default();

    for line in raw_output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let candidate = if let Some(rest) = trimmed.strip_prefix("inet addr:") {
            rest.split_whitespace().next().and_then(parse_ipv4_token)
        } else if let Some(idx) = trimmed.find("inet ") {
            let after = &trimmed[idx + 5..];
            // Skip IPv6 `inet6` lines if matched accidentally.
            let prev_char = trimmed[..idx].chars().last();
            if prev_char.is_some_and(|c| c.is_ascii_alphanumeric()) {
                None
            } else {
                after.split_whitespace().next().and_then(parse_ipv4_token)
            }
        } else if trimmed.to_ascii_lowercase().contains("ipv4 address") {
            trimmed
                .split_once(':')
                .and_then(|(_, right)| right.split_whitespace().next())
                .and_then(parse_ipv4_token)
        } else if !trimmed.contains(' ') {
            parse_ipv4_token(trimmed)
        } else {
            None
        };

        let Some(ip) = candidate else {
            continue;
        };
        if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() {
            continue;
        }
        if is_tailscale_cgnat_ipv4(ip) {
            if detected.tailscale_ip.is_none() {
                detected.tailscale_ip = Some(ip.to_string());
            }
        } else if is_private_lan_ipv4(ip) && detected.lan_ip.is_none() {
            detected.lan_ip = Some(ip.to_string());
        }
    }

    detected
}

/// Derives a deterministic 64-hex `iroh` P2P node ID from `(device_id, pq_pubkey_fingerprint)`.
pub fn derive_device_iroh_node_id(device_id: &str, pq_pubkey_fingerprint: &str) -> String {
    let fp = if pq_pubkey_fingerprint.trim().is_empty() {
        "local-pq-pending"
    } else {
        pq_pubkey_fingerprint.trim()
    };
    derive_iroh_node_id("eigna-device-mesh", device_id.trim(), fp)
}

/// Default config directory for `~/.config/eigna/device.json`.
pub fn default_eigna_device_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("EIGNA_DEVICE_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    home_dir().join(".config").join("eigna")
}

pub fn device_identity_file_path(dir: &Path) -> PathBuf {
    dir.join("device.json")
}

fn generate_random_device_id() -> Result<String, String> {
    let rng = SystemRandom::new();
    let mut bytes = [0u8; 12];
    rng.fill(&mut bytes)
        .map_err(|_| "OS CSPRNG failed generating device identifier".to_string())?;
    let mut hex = String::with_capacity(28);
    hex.push_str("dev-");
    for byte in bytes {
        hex.push_str(&format!("{byte:02x}"));
    }
    Ok(hex)
}

fn current_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Loads or creates the persistent local device identity in `<dir>/device.json` (`0600` on Unix).
pub fn load_or_create_device_identity_in(
    dir: &Path,
    hostname: &str,
    pq_pubkey_fingerprint: &str,
) -> Result<PersistedDeviceIdentity, String> {
    let path = device_identity_file_path(dir);
    let clean_host = if hostname.trim().is_empty() {
        "local-device".to_string()
    } else {
        hostname.trim().to_string()
    };
    let clean_display = normalize_device_hostname(&clean_host);
    let os = std::env::consts::OS.to_string();
    let arch = std::env::consts::ARCH.to_string();
    let device_kind = DeviceKind::current();
    let clean_fp = pq_pubkey_fingerprint.trim().to_string();

    if path.exists() {
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut existing) = serde_json::from_str::<PersistedDeviceIdentity>(&raw) {
                if !existing.device_id.trim().is_empty() {
                    let mut changed = false;
                    if existing.hostname != clean_host {
                        existing.hostname = clean_host;
                        existing.display_name = clean_display;
                        changed = true;
                    }
                    if existing.display_name.trim().is_empty() {
                        existing.display_name = normalize_device_hostname(&existing.hostname);
                        changed = true;
                    }
                    if !clean_fp.is_empty() && existing.pq_pubkey_fingerprint != clean_fp {
                        existing.pq_pubkey_fingerprint = clean_fp;
                        changed = true;
                    }
                    let derived_iroh = derive_device_iroh_node_id(
                        &existing.device_id,
                        &existing.pq_pubkey_fingerprint,
                    );
                    if existing.iroh_node_id != derived_iroh {
                        existing.iroh_node_id = derived_iroh;
                        changed = true;
                    }
                    if existing.os != os || existing.arch != arch {
                        existing.os = os;
                        existing.arch = arch;
                        existing.device_kind = device_kind;
                        changed = true;
                    }
                    if changed {
                        if let Ok(bytes) = serde_json::to_vec_pretty(&existing) {
                            let _ = write_private_file_0600(dir, &path, &bytes);
                        }
                    }
                    return Ok(existing);
                }
            }
        }
    }

    let device_id = generate_random_device_id()?;
    let iroh_node_id = derive_device_iroh_node_id(&device_id, &clean_fp);
    let identity = PersistedDeviceIdentity {
        schema: DEVICE_IDENTITY_SCHEMA_V1.to_string(),
        device_id,
        hostname: clean_host,
        display_name: clean_display,
        os,
        arch,
        device_kind,
        iroh_node_id,
        pq_pubkey_fingerprint: clean_fp,
        created_at_epoch: current_epoch_secs(),
    };
    let bytes = serde_json::to_vec_pretty(&identity)
        .map_err(|e| format!("Failed serializing device identity: {e}"))?;
    write_private_file_0600(dir, &path, &bytes)?;
    Ok(identity)
}

/// Builds a pure default local `WorkspaceDevice` without invoking OS subprocesses
/// (safe for tests and initial bootstrap before runtime network detection).
pub fn bootstrap_local_device(hostname: &str, pq_pubkey_fingerprint: &str) -> WorkspaceDevice {
    let clean_host = if hostname.trim().is_empty() {
        "local-device".to_string()
    } else {
        hostname.trim().to_string()
    };
    let device_id = format!(
        "dev-local-{}",
        derive_iroh_node_id("bootstrap", &clean_host, pq_pubkey_fingerprint)
            .chars()
            .take(12)
            .collect::<String>()
    );
    let iroh_node_id = derive_device_iroh_node_id(&device_id, pq_pubkey_fingerprint);
    WorkspaceDevice {
        device_id,
        hostname: clean_host.clone(),
        display_name: normalize_device_hostname(&clean_host),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        device_kind: DeviceKind::current(),
        iroh_node_id,
        tailscale_ip: None,
        lan_ip: None,
        pq_pubkey_fingerprint: pq_pubkey_fingerprint.trim().to_string(),
        hosted_bot_ids: Vec::new(),
        online: true,
        last_seen_at: "Now".to_string(),
        is_current_device: true,
    }
}

/// Detects the current OS hostname at runtime (never called in unit tests).
pub fn detect_runtime_hostname() -> String {
    if let Ok(env_host) = std::env::var("HOSTNAME").or_else(|_| std::env::var("COMPUTERNAME")) {
        let trimmed = env_host.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    #[cfg(unix)]
    {
        for bin in ["/bin/hostname", "hostname"] {
            if let Ok(out) = std::process::Command::new(bin).output() {
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !s.is_empty() {
                        return s;
                    }
                }
            }
        }
    }
    "local-device".to_string()
}

/// Detects local Tailscale CGNAT and private LAN IPs at runtime (never called in unit tests).
pub fn detect_runtime_network_ips() -> DetectedNetworkIps {
    #[cfg(target_os = "macos")]
    {
        for bin in ["/sbin/ifconfig", "ifconfig"] {
            if let Ok(out) = std::process::Command::new(bin).output() {
                if out.status.success() {
                    return parse_interface_ips(&String::from_utf8_lossy(&out.stdout));
                }
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("ip")
            .args(["-o", "-4", "addr", "show"])
            .output()
        {
            if out.status.success() {
                return parse_interface_ips(&String::from_utf8_lossy(&out.stdout));
            }
        }
        if let Ok(out) = std::process::Command::new("ifconfig").output() {
            if out.status.success() {
                return parse_interface_ips(&String::from_utf8_lossy(&out.stdout));
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("ipconfig");
        crate::permissions::configure_background_command(&mut cmd);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                return parse_interface_ips(&String::from_utf8_lossy(&out.stdout));
            }
        }
    }
    DetectedNetworkIps::default()
}

/// Loads or creates the persistent local device identity in `<dir>/device.json`, detects local
/// Tailscale + LAN IPs, and builds the live `WorkspaceDevice` record for this machine.
pub fn detect_and_persist_local_device(
    dir: &Path,
    pq_pubkey_fingerprint: &str,
    hosted_bot_ids: Vec<String>,
) -> WorkspaceDevice {
    let hostname = detect_runtime_hostname();
    let ips = detect_runtime_network_ips();
    match load_or_create_device_identity_in(dir, &hostname, pq_pubkey_fingerprint) {
        Ok(id) => WorkspaceDevice {
            device_id: id.device_id,
            hostname: id.hostname,
            display_name: id.display_name,
            os: id.os,
            arch: id.arch,
            device_kind: id.device_kind,
            iroh_node_id: id.iroh_node_id,
            tailscale_ip: ips.tailscale_ip,
            lan_ip: ips.lan_ip,
            pq_pubkey_fingerprint: id.pq_pubkey_fingerprint,
            hosted_bot_ids,
            online: true,
            last_seen_at: "Now".to_string(),
            is_current_device: true,
        },
        Err(_) => {
            let mut dev = bootstrap_local_device(&hostname, pq_pubkey_fingerprint);
            dev.tailscale_ip = ips.tailscale_ip;
            dev.lan_ip = ips.lan_ip;
            dev.hosted_bot_ids = hosted_bot_ids;
            dev
        }
    }
}

/// Resolves the highest-priority zero-config transport between `local` and `target`.
///
/// Priority order:
/// 1. `Local` (exact same device)
/// 2. `TailscaleDirect` (both devices carry distinct valid `100.64.0.0/10` Tailscale IPs)
/// 3. `LanDirect` (both devices carry distinct private LAN IPs on the same `/24` subnet)
/// 4. `IrohP2p` (both devices carry valid embedded `iroh` P2P QUIC node IDs)
/// 5. `PqGatewayRelay` (ciphertext-only fallback via `api.eigna.ai`)
pub fn resolve_device_transport(
    local: &WorkspaceDevice,
    target: &WorkspaceDevice,
) -> DeviceTransport {
    if target.is_current_device
        || (!local.device_id.trim().is_empty() && local.device_id == target.device_id)
    {
        return DeviceTransport::Local;
    }

    if let (Some(local_ts), Some(target_ts)) = (
        local.tailscale_ip.as_deref().and_then(parse_tailscale_ip),
        target.tailscale_ip.as_deref().and_then(parse_tailscale_ip),
    ) {
        if local_ts != target_ts {
            return DeviceTransport::TailscaleDirect;
        }
    }

    if let (Some(local_lan), Some(target_lan)) = (local.lan_ip.as_deref(), target.lan_ip.as_deref())
    {
        if same_lan_subnet(local_lan, target_lan) {
            return DeviceTransport::LanDirect;
        }
    }

    if validate_iroh_node_id(local.iroh_node_id.trim()).is_ok()
        && validate_iroh_node_id(target.iroh_node_id.trim()).is_ok()
    {
        return DeviceTransport::IrohP2p;
    }

    DeviceTransport::PqGatewayRelay
}

/// Resolves which computer (or Cloud VM) owns a Bot, defaulting existing local Bots seamlessly
/// to `local_device`.
pub fn resolve_bot_host_device(
    bot: &CoWorker,
    local_device: &WorkspaceDevice,
    devices: &[WorkspaceDevice],
) -> BotDevicePlacement {
    if bot.runtime_mode == SandboxRuntimeMode::EignaCloud {
        return BotDevicePlacement {
            label: "Eigna Cloud".to_string(),
            device_id: None,
            online: bot.cloud_vm_state == CloudVmPowerState::Awake,
            is_cloud_vm: true,
            is_current_device: false,
            transport: DeviceTransport::IrohP2p,
        };
    }

    let pinned_id = bot
        .host_device_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    match pinned_id {
        None => BotDevicePlacement {
            label: local_device.effective_name(),
            device_id: Some(local_device.device_id.clone()),
            online: true,
            is_cloud_vm: false,
            is_current_device: true,
            transport: DeviceTransport::Local,
        },
        Some(target_id) if target_id == local_device.device_id => BotDevicePlacement {
            label: local_device.effective_name(),
            device_id: Some(local_device.device_id.clone()),
            online: true,
            is_cloud_vm: false,
            is_current_device: true,
            transport: DeviceTransport::Local,
        },
        Some(target_id) => {
            if let Some(peer) = devices.iter().find(|d| d.device_id == target_id) {
                BotDevicePlacement {
                    label: peer.effective_name(),
                    device_id: Some(peer.device_id.clone()),
                    online: peer.online,
                    is_cloud_vm: false,
                    is_current_device: false,
                    transport: resolve_device_transport(local_device, peer),
                }
            } else {
                BotDevicePlacement {
                    label: "Remote device".to_string(),
                    device_id: Some(target_id.to_string()),
                    online: false,
                    is_cloud_vm: false,
                    is_current_device: false,
                    transport: DeviceTransport::PqGatewayRelay,
                }
            }
        }
    }
}

/// Merges synced remote devices with `local_device`, keeping `local_device` first and online,
/// deduplicating by `device_id`, and sorting peers by online status then display name.
pub fn merge_workspace_devices(
    local_device: &WorkspaceDevice,
    remote_devices: Vec<WorkspaceDevice>,
) -> Vec<WorkspaceDevice> {
    let mut local = local_device.clone();
    local.is_current_device = true;
    local.online = true;

    let mut peers: Vec<WorkspaceDevice> = Vec::new();
    for mut dev in remote_devices {
        if dev.device_id.trim().is_empty() || dev.device_id == local.device_id {
            continue;
        }
        if peers
            .iter()
            .any(|existing| existing.device_id == dev.device_id)
        {
            continue;
        }
        dev.is_current_device = false;
        if dev.display_name.trim().is_empty() {
            dev.display_name = normalize_device_hostname(&dev.hostname);
        }
        peers.push(dev);
    }

    peers.sort_by(|a, b| {
        b.online.cmp(&a.online).then_with(|| {
            a.effective_name()
                .to_ascii_lowercase()
                .cmp(&b.effective_name().to_ascii_lowercase())
        })
    });

    let mut merged = Vec::with_capacity(peers.len() + 1);
    merged.push(local);
    merged.extend(peers);
    merged
}

// ---------------------------------------------------------------------------
// Gateway API contract (`/v1/devices/heartbeat`, `/v1/devices`, `/v1/devices/{id}/relay`)
// & `eigna://` PQ peer message dispatch
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceHeartbeatPayload {
    pub device_id: String,
    pub hostname: String,
    pub display_name: String,
    pub os: String,
    pub arch: String,
    pub device_kind: DeviceKind,
    pub iroh_node_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tailscale_ip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lan_ip: Option<String>,
    pub pq_pubkey_fingerprint: String,
    pub hosted_bot_ids: Vec<String>,
}

impl DeviceHeartbeatPayload {
    pub fn from_device(dev: &WorkspaceDevice) -> Self {
        let pq_fp = if dev.pq_pubkey_fingerprint.trim().is_empty() {
            "pending".to_string()
        } else {
            dev.pq_pubkey_fingerprint.trim().to_string()
        };
        Self {
            device_id: dev.device_id.clone(),
            hostname: dev.hostname.clone(),
            display_name: dev.effective_name(),
            os: dev.os.clone(),
            arch: dev.arch.clone(),
            device_kind: dev.device_kind,
            iroh_node_id: dev.iroh_node_id.clone(),
            tailscale_ip: dev.tailscale_ip.clone(),
            lan_ip: dev.lan_ip.clone(),
            pq_pubkey_fingerprint: pq_fp,
            hosted_bot_ids: dev.hosted_bot_ids.clone(),
        }
    }
}

/// Strictly zero-knowledge request body matching the Eigna gateway's `POST /v1/devices/{id}/relay`
/// (`RelayEnvelopeRequest` with `#[serde(deny_unknown_fields)]`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GatewayRelayEnvelopeRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub envelope_id: Option<String>,
    pub from_device_id: String,
    pub bot_id: String,
    pub pq_ciphertext_b64: String,
    pub pq_nonce_b64: String,
    pub pq_signature_b64: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttl_seconds: Option<i64>,
}

/// Wire item returned by `GET /v1/devices/{id}/relay` (`RelayEnvelope` on the Eigna gateway).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GatewayRelayEnvelopeItem {
    pub envelope_id: String,
    #[serde(default)]
    pub org_id: String,
    pub from_device_id: String,
    pub to_device_id: String,
    pub bot_id: String,
    pub pq_ciphertext_b64: String,
    pub pq_nonce_b64: String,
    pub pq_signature_b64: String,
    #[serde(default)]
    pub delivered: bool,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub expires_at: String,
}

impl GatewayRelayEnvelopeRequest {
    /// Encodes a sealed [`DeviceRelayEnvelope`] into the Eigna gateway's strict ciphertext-only
    /// `POST /v1/devices/{id}/relay` request schema.
    pub fn from_relay_envelope(relay: &DeviceRelayEnvelope) -> Result<Self, String> {
        let encoded_envelope = serde_json::to_vec(relay)
            .map_err(|e| format!("Failed serializing PQ relay envelope: {e}"))?;
        let pq_ciphertext_b64 = B64.encode(encoded_envelope);
        let pq_nonce_b64 = relay.envelope.nonce.trim().to_string();
        let pq_signature_b64 = relay.envelope.mldsa_sig.trim().to_string();
        Ok(Self {
            envelope_id: (!relay.message_id.trim().is_empty()).then(|| relay.message_id.clone()),
            from_device_id: relay.from_device_id.clone(),
            bot_id: relay.coworker_id.clone(),
            pq_ciphertext_b64,
            pq_nonce_b64,
            pq_signature_b64,
            ttl_seconds: Some(300),
        })
    }
}

/// Plaintext Bot prompt payload that is ALWAYS sealed into `DeviceRelayEnvelope` before transit.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteBotPromptPayload {
    pub message_id: String,
    pub conversation_id: String,
    pub coworker_id: String,
    pub prompt: String,
    pub sender_device_id: String,
    pub target_device_id: String,
    pub created_at: String,
}

/// Post-quantum ciphertext-only relay frame carried over Tailscale, LAN, `iroh`, or gateway relay.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceRelayEnvelope {
    pub schema: String,
    pub message_id: String,
    pub from_device_id: String,
    pub to_device_id: String,
    pub coworker_id: String,
    pub uri: String,
    pub transport_hint: DeviceTransport,
    pub envelope: EignaEnvelope,
    pub created_at: String,
}

fn device_relay_aad(from_device_id: &str, to_device_id: &str, uri: &EignaUri) -> Vec<u8> {
    format!(
        "{DEVICE_RELAY_ENVELOPE_SCHEMA_V1}|{SUITE_ID_V1}|{from_device_id}|{to_device_id}|{}",
        uri.canonical()
    )
    .into_bytes()
}

/// Seals a remote Bot prompt into an authenticated `eigna://` PQ envelope
/// (`X25519 + ML-KEM-1024 + HKDF-SHA-384 + AES-256-GCM + Ed25519 + ML-DSA-87`).
pub fn seal_remote_bot_prompt(
    sender: &EignaIdentity,
    recipient: &EignaPublicIdentity,
    payload: &RemoteBotPromptPayload,
    transport_hint: DeviceTransport,
) -> Result<DeviceRelayEnvelope, String> {
    validate_device_id(&payload.sender_device_id)?;
    validate_device_id(&payload.target_device_id)?;
    let uri = eigna_bot_uri(&payload.coworker_id)
        .ok_or_else(|| format!("Invalid Bot id for PQ relay: {}", payload.coworker_id))?;
    let plaintext = serde_json::to_vec(payload)
        .map_err(|e| format!("Failed serializing remote Bot prompt: {e}"))?;
    let aad = device_relay_aad(&payload.sender_device_id, &payload.target_device_id, &uri);
    let envelope = seal_envelope(sender, recipient, &uri, &aad, &plaintext)
        .map_err(|e| format!("Failed sealing device PQ relay envelope: {e}"))?;
    Ok(DeviceRelayEnvelope {
        schema: DEVICE_RELAY_ENVELOPE_SCHEMA_V1.to_string(),
        message_id: payload.message_id.clone(),
        from_device_id: payload.sender_device_id.clone(),
        to_device_id: payload.target_device_id.clone(),
        coworker_id: payload.coworker_id.clone(),
        uri: uri.canonical(),
        transport_hint,
        envelope,
        created_at: payload.created_at.clone(),
    })
}

/// Verifies and decrypts a `DeviceRelayEnvelope`, failing closed on schema, URI, AAD,
/// device-routing, or hybrid PQ signature mismatch.
pub fn open_remote_bot_prompt(
    recipient: &EignaIdentity,
    expected_sender: &EignaPublicIdentity,
    relay: &DeviceRelayEnvelope,
) -> Result<RemoteBotPromptPayload, String> {
    if relay.schema != DEVICE_RELAY_ENVELOPE_SCHEMA_V1 {
        return Err(format!("Unsupported device relay schema: {}", relay.schema));
    }
    let expected_uri = eigna_bot_uri(&relay.coworker_id)
        .ok_or_else(|| format!("Invalid Bot id in relay frame: {}", relay.coworker_id))?;
    let canonical = expected_uri.canonical();
    if relay.uri != canonical || relay.envelope.uri != canonical {
        return Err("Device relay URI binding mismatch.".to_string());
    }
    let expected_aad = device_relay_aad(&relay.from_device_id, &relay.to_device_id, &expected_uri);
    let actual_aad = B64
        .decode(&relay.envelope.aad)
        .map_err(|_| "Device relay envelope AAD encoding is invalid.".to_string())?;
    if actual_aad != expected_aad {
        return Err("Device relay envelope AAD binding mismatch.".to_string());
    }
    let plaintext = open_envelope(recipient, expected_sender, &relay.envelope)
        .map_err(|e| format!("Failed opening device PQ relay envelope: {e}"))?;
    let payload: RemoteBotPromptPayload = serde_json::from_slice(&plaintext)
        .map_err(|e| format!("Invalid remote Bot prompt payload inside PQ envelope: {e}"))?;
    if payload.sender_device_id != relay.from_device_id
        || payload.target_device_id != relay.to_device_id
        || payload.coworker_id != relay.coworker_id
    {
        return Err(
            "Device relay payload routing fields do not match envelope header.".to_string(),
        );
    }
    Ok(payload)
}

pub fn validate_device_id(device_id: &str) -> Result<&str, String> {
    let trimmed = device_id.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('?')
        || trimmed.contains('#')
    {
        return Err(format!("Invalid device id: {device_id:?}"));
    }
    Ok(trimmed)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceMeshAuth {
    pub session_cookie: Option<String>,
    pub api_key: Option<String>,
}

impl DeviceMeshAuth {
    pub fn has_credentials(&self) -> bool {
        self.session_cookie
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || self
                .api_key
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceHttpRequest {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceHttpResponse {
    pub status: u16,
    pub body: String,
}

/// Pluggable HTTP transport for device registry and PQ peer relay calls (mockable in unit tests).
pub trait DeviceMeshTransport {
    fn send(&self, req: &DeviceHttpRequest) -> Result<DeviceHttpResponse, String>;
}

#[derive(Debug, Clone)]
pub struct ReqwestDeviceMeshTransport {
    client: reqwest::blocking::Client,
}

impl ReqwestDeviceMeshTransport {
    pub fn new() -> Result<Self, String> {
        install_pq_tls_provider();
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(6))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        Ok(Self { client })
    }
}

impl DeviceMeshTransport for ReqwestDeviceMeshTransport {
    fn send(&self, req: &DeviceHttpRequest) -> Result<DeviceHttpResponse, String> {
        let mut builder = match req.method {
            "GET" => self.client.get(&req.url),
            "POST" => self.client.post(&req.url),
            other => return Err(format!("Unsupported device HTTP method: {other}")),
        };
        for (k, v) in &req.headers {
            builder = builder.header(k.as_str(), v.as_str());
        }
        if let Some(body) = &req.body {
            builder = builder.body(body.clone());
        }
        let resp = builder
            .send()
            .map_err(|e| format!("Device mesh request {} {} failed: {e}", req.method, req.url))?;
        let status = resp.status().as_u16();
        let body = resp
            .text()
            .map_err(|e| format!("Failed reading device mesh response from {}: {e}", req.url))?;
        Ok(DeviceHttpResponse { status, body })
    }
}

fn build_gateway_headers(
    method: &str,
    url: &str,
    body: &[u8],
    auth: &DeviceMeshAuth,
    has_json_body: bool,
) -> Result<Vec<(String, String)>, String> {
    let mut headers = vec![
        ("Accept".to_string(), "application/json".to_string()),
        (
            EIGNA_PROTOCOL_HEADER.to_string(),
            EIGNA_PROTOCOL_HEADER_VALUE.to_string(),
        ),
    ];
    if has_json_body {
        headers.push(("Content-Type".to_string(), "application/json".to_string()));
    }

    if let Some(api_key) = auth
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if is_pq_api_key(api_key) {
            let signed = sign_pq_request(api_key, method, url, body, None, None)?;
            headers.extend(signed.headers);
            return Ok(headers);
        }
        headers.push(("Authorization".to_string(), format!("Bearer {api_key}")));
        return Ok(headers);
    }

    if let Some(cookie) = auth
        .session_cookie
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        headers.push(("Cookie".to_string(), cookie.to_string()));
        headers.push(("Origin".to_string(), EIGNA_ORIGIN_HEADER_VALUE.to_string()));
    }
    Ok(headers)
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum DevicesListWire {
    Array(Vec<WorkspaceDevice>),
    Wrapped {
        #[serde(alias = "devices")]
        data: Vec<WorkspaceDevice>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RelayWireItem {
    Direct(Box<DeviceRelayEnvelope>),
    Gateway(Box<GatewayRelayEnvelopeItem>),
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum DeviceRelayPollWire {
    Array(Vec<RelayWireItem>),
    Wrapped {
        #[serde(alias = "messages", alias = "envelopes")]
        data: Vec<RelayWireItem>,
    },
}

pub fn parse_devices_list_response(raw: &str) -> Result<Vec<WorkspaceDevice>, String> {
    let parsed: DevicesListWire =
        serde_json::from_str(raw).map_err(|e| format!("Invalid /v1/devices JSON response: {e}"))?;
    Ok(match parsed {
        DevicesListWire::Array(list) | DevicesListWire::Wrapped { data: list } => list,
    })
}

pub fn parse_device_relay_poll_response(raw: &str) -> Result<Vec<DeviceRelayEnvelope>, String> {
    let parsed: DeviceRelayPollWire = serde_json::from_str(raw)
        .map_err(|e| format!("Invalid /v1/devices relay poll response: {e}"))?;
    let items = match parsed {
        DeviceRelayPollWire::Array(list) | DeviceRelayPollWire::Wrapped { data: list } => list,
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        match item {
            RelayWireItem::Direct(env) => out.push(*env),
            RelayWireItem::Gateway(gw) => {
                let bytes = B64
                    .decode(gw.pq_ciphertext_b64.trim())
                    .map_err(|_| "Invalid base64 ciphertext in gateway relay item.".to_string())?;
                let env: DeviceRelayEnvelope = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("Invalid PQ envelope inside gateway relay item: {e}"))?;
                out.push(env);
            }
        }
    }
    Ok(out)
}

/// Sends a device presence heartbeat (`POST /v1/devices/heartbeat`).
pub fn send_device_heartbeat<T: DeviceMeshTransport>(
    gateway_url: &str,
    auth: &DeviceMeshAuth,
    payload: &DeviceHeartbeatPayload,
    transport: &T,
) -> Result<Option<WorkspaceDevice>, String> {
    validate_device_id(&payload.device_id)?;
    let base = gateway_url.trim().trim_end_matches('/');
    let url = format!("{base}{DEVICES_HEARTBEAT_PATH}");
    let body = serde_json::to_vec(payload)
        .map_err(|e| format!("Failed serializing device heartbeat payload: {e}"))?;
    let headers = build_gateway_headers("POST", &url, &body, auth, true)?;
    let resp = transport.send(&DeviceHttpRequest {
        method: "POST",
        url,
        headers,
        body: Some(body),
    })?;
    if !(200..300).contains(&resp.status) {
        return Err(format!("Device heartbeat returned HTTP {}.", resp.status));
    }
    if resp.body.trim().is_empty() {
        return Ok(None);
    }
    Ok(serde_json::from_str::<WorkspaceDevice>(&resp.body).ok())
}

/// Fetches all workspace devices (`GET /v1/devices`) and merges them with `local_device`.
pub fn fetch_workspace_devices<T: DeviceMeshTransport>(
    gateway_url: &str,
    auth: &DeviceMeshAuth,
    local_device: &WorkspaceDevice,
    transport: &T,
) -> Result<Vec<WorkspaceDevice>, String> {
    let base = gateway_url.trim().trim_end_matches('/');
    let url = format!("{base}{DEVICES_LIST_PATH}");
    let headers = build_gateway_headers("GET", &url, &[], auth, false)?;
    let resp = transport.send(&DeviceHttpRequest {
        method: "GET",
        url,
        headers,
        body: None,
    })?;
    if !(200..300).contains(&resp.status) {
        return Err(format!("List devices returned HTTP {}.", resp.status));
    }
    let remote = parse_devices_list_response(&resp.body)?;
    Ok(merge_workspace_devices(local_device, remote))
}

/// Posts a ciphertext-only PQ relay envelope to `POST /v1/devices/{id}/relay`, matching
/// the Eigna gateway's strict `RelayEnvelopeRequest` wire contract (`deny_unknown_fields`).
pub fn post_device_relay<T: DeviceMeshTransport>(
    gateway_url: &str,
    auth: &DeviceMeshAuth,
    target_device_id: &str,
    envelope: &DeviceRelayEnvelope,
    transport: &T,
) -> Result<(), String> {
    let clean_id = validate_device_id(target_device_id)?;
    let base = gateway_url.trim().trim_end_matches('/');
    let url = format!("{base}/v1/devices/{clean_id}/relay");
    let wire_req = GatewayRelayEnvelopeRequest::from_relay_envelope(envelope)?;
    let body = serde_json::to_vec(&wire_req)
        .map_err(|e| format!("Failed serializing gateway PQ relay request: {e}"))?;
    let headers = build_gateway_headers("POST", &url, &body, auth, true)?;
    let resp = transport.send(&DeviceHttpRequest {
        method: "POST",
        url,
        headers,
        body: Some(body),
    })?;
    if !(200..300).contains(&resp.status) {
        return Err(format!("Device PQ relay returned HTTP {}.", resp.status));
    }
    Ok(())
}

/// Polls pending ciphertext-only PQ envelopes queued for `device_id` (`GET /v1/devices/{id}/relay`).
pub fn poll_device_relay<T: DeviceMeshTransport>(
    gateway_url: &str,
    auth: &DeviceMeshAuth,
    device_id: &str,
    transport: &T,
) -> Result<Vec<DeviceRelayEnvelope>, String> {
    let clean_id = validate_device_id(device_id)?;
    let base = gateway_url.trim().trim_end_matches('/');
    let url = format!("{base}/v1/devices/{clean_id}/relay");
    let headers = build_gateway_headers("GET", &url, &[], auth, false)?;
    let resp = transport.send(&DeviceHttpRequest {
        method: "GET",
        url,
        headers,
        body: None,
    })?;
    if !(200..300).contains(&resp.status) {
        return Err(format!(
            "Device PQ relay poll returned HTTP {}.",
            resp.status
        ));
    }
    parse_device_relay_poll_response(&resp.body)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteDispatchOutcome {
    pub delivered_via: DeviceTransport,
    pub preferred_transport: DeviceTransport,
    pub fallback_used: bool,
    pub message_id: String,
    pub target_device_name: String,
    pub receipt_label: String,
}

fn direct_peer_post<T: DeviceMeshTransport>(
    url: String,
    body: Vec<u8>,
    transport: &T,
) -> Result<(), String> {
    let resp = transport.send(&DeviceHttpRequest {
        method: "POST",
        url,
        headers: vec![
            ("Content-Type".to_string(), "application/json".to_string()),
            ("Accept".to_string(), "application/json".to_string()),
            (
                EIGNA_PROTOCOL_HEADER.to_string(),
                EIGNA_PROTOCOL_HEADER_VALUE.to_string(),
            ),
        ],
        body: Some(body),
    })?;
    if (200..300).contains(&resp.status) {
        Ok(())
    } else {
        Err(format!(
            "Peer direct endpoint returned HTTP {}.",
            resp.status
        ))
    }
}

/// Encrypts a Bot prompt inside an `eigna://` PQ envelope and dispatches it to a remote peer
/// device following the 5-tier priority stack (`TailscaleDirect` -> `LanDirect` -> `IrohP2p` ->
/// `PqGatewayRelay`), falling back cleanly if a direct path is unreachable.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_to_remote_device<T: DeviceMeshTransport>(
    sender_identity: &EignaIdentity,
    recipient_public: &EignaPublicIdentity,
    local_device: &WorkspaceDevice,
    target_device: &WorkspaceDevice,
    payload: &RemoteBotPromptPayload,
    gateway_url: &str,
    auth: &DeviceMeshAuth,
    transport: &T,
) -> Result<RemoteDispatchOutcome, String> {
    let preferred = resolve_device_transport(local_device, target_device);
    if preferred == DeviceTransport::Local {
        return Err(
            "Target device is this local computer; execute locally instead of relaying.".into(),
        );
    }

    let relay_envelope =
        seal_remote_bot_prompt(sender_identity, recipient_public, payload, preferred)?;
    let wire_bytes = serde_json::to_vec(&relay_envelope)
        .map_err(|e| format!("Failed serializing PQ peer envelope: {e}"))?;

    let mut last_error = String::new();

    // 1. TailscaleDirect fast-path
    if preferred == DeviceTransport::TailscaleDirect {
        if let Some(ts_ip) = target_device
            .tailscale_ip
            .as_deref()
            .and_then(parse_tailscale_ip)
        {
            let peer_url = format!("http://{ts_ip}:{DEVICE_PEER_PORT}/eigna/peer/relay");
            match direct_peer_post(peer_url, wire_bytes.clone(), transport) {
                Ok(()) => {
                    return Ok(RemoteDispatchOutcome {
                        delivered_via: DeviceTransport::TailscaleDirect,
                        preferred_transport: preferred,
                        fallback_used: false,
                        message_id: payload.message_id.clone(),
                        target_device_name: target_device.effective_name(),
                        receipt_label: format!(
                            "{} · {}",
                            target_device.effective_name(),
                            DeviceTransport::TailscaleDirect.badge_label()
                        ),
                    });
                }
                Err(err) => last_error = err,
            }
        }
    }

    // 2. LanDirect fast-path
    if preferred == DeviceTransport::LanDirect
        || (preferred == DeviceTransport::TailscaleDirect
            && local_device
                .lan_ip
                .as_deref()
                .zip(target_device.lan_ip.as_deref())
                .is_some_and(|(a, b)| same_lan_subnet(a, b)))
    {
        if let Some(lan_ip) = target_device
            .lan_ip
            .as_deref()
            .and_then(parse_private_lan_ip)
        {
            let peer_url = format!("http://{lan_ip}:{DEVICE_PEER_PORT}/eigna/peer/relay");
            match direct_peer_post(peer_url, wire_bytes.clone(), transport) {
                Ok(()) => {
                    return Ok(RemoteDispatchOutcome {
                        delivered_via: DeviceTransport::LanDirect,
                        preferred_transport: preferred,
                        fallback_used: preferred != DeviceTransport::LanDirect,
                        message_id: payload.message_id.clone(),
                        target_device_name: target_device.effective_name(),
                        receipt_label: format!(
                            "{} · {}",
                            target_device.effective_name(),
                            DeviceTransport::LanDirect.badge_label()
                        ),
                    });
                }
                Err(err) => last_error = err,
            }
        }
    }

    // 3. Embedded iroh P2P QUIC + DERP relay node path
    if validate_iroh_node_id(target_device.iroh_node_id.trim()).is_ok() {
        let iroh_url = format!(
            "{}/v1/iroh/peer/{}/relay",
            DEFAULT_EIGNA_RELAY_URL.trim_end_matches('/'),
            target_device.iroh_node_id.trim()
        );
        match direct_peer_post(iroh_url, wire_bytes, transport) {
            Ok(()) => {
                return Ok(RemoteDispatchOutcome {
                    delivered_via: DeviceTransport::IrohP2p,
                    preferred_transport: preferred,
                    fallback_used: preferred != DeviceTransport::IrohP2p,
                    message_id: payload.message_id.clone(),
                    target_device_name: target_device.effective_name(),
                    receipt_label: format!(
                        "{} · {}",
                        target_device.effective_name(),
                        DeviceTransport::IrohP2p.badge_label()
                    ),
                });
            }
            Err(err) => last_error = err,
        }
    }

    // 4. Stateless ciphertext-only PQ gateway relay fallback (`POST /v1/devices/{id}/relay`)
    post_device_relay(
        gateway_url,
        auth,
        &target_device.device_id,
        &relay_envelope,
        transport,
    )
    .map_err(|gateway_err| {
        if last_error.is_empty() {
            gateway_err
        } else {
            format!("{last_error}; gateway relay fallback failed: {gateway_err}")
        }
    })?;

    Ok(RemoteDispatchOutcome {
        delivered_via: DeviceTransport::PqGatewayRelay,
        preferred_transport: preferred,
        fallback_used: preferred != DeviceTransport::PqGatewayRelay,
        message_id: payload.message_id.clone(),
        target_device_name: target_device.effective_name(),
        receipt_label: format!(
            "{} · {}",
            target_device.effective_name(),
            DeviceTransport::PqGatewayRelay.badge_label()
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::ReasoningEffort;
    use std::cell::RefCell;

    const RECORDED_MACOS_IFCONFIG: &str = r#"
lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384
	inet 127.0.0.1 netmask 0xff000000
en0: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500
	inet 10.0.1.185 netmask 0xffffff00 broadcast 10.0.1.255
utun9: flags=8051<UP,POINTOPOINT,RUNNING,MULTICAST> mtu 1280
	inet 100.64.0.42 --> 100.64.0.42 netmask 0xffffffff
"#;

    const RECORDED_LINUX_IP_ADDR: &str = r#"
1: lo    inet 127.0.0.1/8 scope host lo
2: eth0    inet 10.24.8.14/24 brd 10.24.8.255 scope global eth0
5: tailscale0    inet 100.64.0.84/32 scope global tailscale0
"#;

    const RECORDED_WINDOWS_IPCONFIG: &str = r#"
Ethernet adapter Ethernet:
   IPv4 Address. . . . . . . . . . . : 172.16.40.12
   Subnet Mask . . . . . . . . . . . : 255.255.255.0
Unknown adapter Tailscale:
   IPv4 Address. . . . . . . . . . . : 100.64.12.9
"#;

    fn sample_device(
        id: &str,
        hostname: &str,
        ts_ip: Option<&str>,
        lan_ip: Option<&str>,
        iroh_id: &str,
        online: bool,
        is_current: bool,
    ) -> WorkspaceDevice {
        WorkspaceDevice {
            device_id: id.to_string(),
            hostname: hostname.to_string(),
            display_name: normalize_device_hostname(hostname),
            os: "macos".to_string(),
            arch: "aarch64".to_string(),
            device_kind: DeviceKind::Mac,
            iroh_node_id: iroh_id.to_string(),
            tailscale_ip: ts_ip.map(str::to_string),
            lan_ip: lan_ip.map(str::to_string),
            pq_pubkey_fingerprint: format!("fp-{id}"),
            hosted_bot_ids: vec!["cw-general".to_string()],
            online,
            last_seen_at: "Now".to_string(),
            is_current_device: is_current,
        }
    }

    fn sample_bot(
        id: &str,
        runtime_mode: SandboxRuntimeMode,
        cloud_vm_state: CloudVmPowerState,
        host_device_id: Option<&str>,
    ) -> CoWorker {
        CoWorker {
            id: id.to_string(),
            name: "Coding Bot".to_string(),
            role: "Engineering".to_string(),
            status: "idle".to_string(),
            responsibilities: vec!["Ship clean code".to_string()],
            ownerless: false,
            outfit_id: Some("b02".to_string()),
            custom_avatar_b64: None,
            system_prompt: None,
            model_id: None,
            harness_id: None,
            reasoning_effort: ReasoningEffort::Medium,
            speed_tier: crate::engines::SpeedTier::Standard,
            runtime_mode,
            cloud_vm_state,
            host_device_id: host_device_id.map(str::to_string),
            is_orchestrator: false,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        }
    }

    #[test]
    fn normalizes_device_hostnames_cleanly() {
        assert_eq!(
            normalize_device_hostname("Alexs-MacBook-Air.local"),
            "Alexs MacBook Air"
        );
        assert_eq!(normalize_device_hostname("Mac-Studio.local"), "Mac Studio");
        assert_eq!(
            normalize_device_hostname("Alexs-MacBook-Pro.local"),
            "Alexs MacBook Pro"
        );
        assert_eq!(normalize_device_hostname("dgx_spark.ts.net"), "dgx spark");
        assert_eq!(normalize_device_hostname("workstation.lan"), "workstation");
        assert_eq!(normalize_device_hostname("   "), "This computer");
    }

    #[test]
    fn detects_tailscale_cgnat_and_private_lan_ips_from_recorded_fixtures() {
        // RFC 6598 100.64.0.0/10 boundary checks
        assert!(is_tailscale_cgnat_ipv4(Ipv4Addr::new(100, 64, 0, 1)));
        assert!(is_tailscale_cgnat_ipv4(Ipv4Addr::new(100, 121, 90, 31)));
        assert!(is_tailscale_cgnat_ipv4(Ipv4Addr::new(100, 127, 255, 254)));
        assert!(!is_tailscale_cgnat_ipv4(Ipv4Addr::new(100, 63, 255, 255)));
        assert!(!is_tailscale_cgnat_ipv4(Ipv4Addr::new(100, 128, 0, 1)));

        // Private LAN boundary checks
        assert!(is_private_lan_ipv4(Ipv4Addr::new(10, 0, 0, 5)));
        assert!(is_private_lan_ipv4(Ipv4Addr::new(172, 16, 0, 1)));
        assert!(is_private_lan_ipv4(Ipv4Addr::new(172, 31, 255, 254)));
        assert!(!is_private_lan_ipv4(Ipv4Addr::new(172, 32, 0, 1)));
        assert!(is_private_lan_ipv4(Ipv4Addr::new(192, 168, 1, 185)));
        assert!(!is_private_lan_ipv4(Ipv4Addr::new(127, 0, 0, 1)));
        assert!(!is_private_lan_ipv4(Ipv4Addr::new(169, 254, 1, 1)));

        let mac = parse_interface_ips(RECORDED_MACOS_IFCONFIG);
        assert_eq!(mac.tailscale_ip.as_deref(), Some("100.64.0.42"));
        assert_eq!(mac.lan_ip.as_deref(), Some("10.0.1.185"));

        let linux = parse_interface_ips(RECORDED_LINUX_IP_ADDR);
        assert_eq!(linux.tailscale_ip.as_deref(), Some("100.64.0.84"));
        assert_eq!(linux.lan_ip.as_deref(), Some("10.24.8.14"));

        let win = parse_interface_ips(RECORDED_WINDOWS_IPCONFIG);
        assert_eq!(win.tailscale_ip.as_deref(), Some("100.64.12.9"));
        assert_eq!(win.lan_ip.as_deref(), Some("172.16.40.12"));
    }

    #[test]
    fn resolves_five_tier_transport_priority_and_badge_labels() {
        let local_iroh = derive_device_iroh_node_id("dev-air", "fp-air");
        let peer_iroh = derive_device_iroh_node_id("dev-studio", "fp-studio");
        assert!(validate_iroh_node_id(&local_iroh).is_ok());

        let local = sample_device(
            "dev-air",
            "Alexs-MacBook-Air.local",
            Some("100.64.0.42"),
            Some("10.0.1.185"),
            &local_iroh,
            true,
            true,
        );

        // 1. Local
        assert_eq!(
            resolve_device_transport(&local, &local),
            DeviceTransport::Local
        );
        assert_eq!(DeviceTransport::Local.badge_label(), "This device");

        // 2. TailscaleDirect wins even when LAN + iroh are also present
        let ts_peer = sample_device(
            "dev-studio",
            "Mac-Studio.local",
            Some("100.64.0.84"),
            Some("10.0.1.20"),
            &peer_iroh,
            true,
            false,
        );
        assert_eq!(
            resolve_device_transport(&local, &ts_peer),
            DeviceTransport::TailscaleDirect
        );
        assert_eq!(
            DeviceTransport::TailscaleDirect.badge_label(),
            "Tailscale Direct · PQ"
        );

        // 3. LanDirect wins when no Tailscale IP on peer but same /24 LAN subnet
        let lan_peer = sample_device(
            "dev-studio",
            "Mac-Studio.local",
            None,
            Some("10.0.1.44"),
            &peer_iroh,
            true,
            false,
        );
        assert_eq!(
            resolve_device_transport(&local, &lan_peer),
            DeviceTransport::LanDirect
        );
        assert_eq!(DeviceTransport::LanDirect.badge_label(), "LAN Direct · PQ");

        // 4. IrohP2p wins when different LAN subnet and no Tailscale, with valid iroh node IDs
        let iroh_peer = sample_device(
            "dev-dgx",
            "DGX-Spark.local",
            None,
            Some("10.0.50.10"),
            &peer_iroh,
            true,
            false,
        );
        assert_eq!(
            resolve_device_transport(&local, &iroh_peer),
            DeviceTransport::IrohP2p
        );
        assert_eq!(DeviceTransport::IrohP2p.badge_label(), "P2P Mesh · PQ");

        // 5. PqGatewayRelay fallback when no Tailscale, different LAN, and no valid iroh node ID
        let relay_peer = sample_device("dev-phone", "iPhone", None, None, "", true, false);
        assert_eq!(
            resolve_device_transport(&local, &relay_peer),
            DeviceTransport::PqGatewayRelay
        );
        assert_eq!(
            DeviceTransport::PqGatewayRelay.badge_label(),
            "Encrypted Relay · PQ"
        );
    }

    #[test]
    fn persists_stable_device_identity_with_0600_permissions() {
        let dir = std::env::temp_dir().join(format!(
            "eigna-device-id-test-{}-{}",
            std::process::id(),
            current_epoch_secs()
        ));
        let _ = fs::remove_dir_all(&dir);

        let first =
            load_or_create_device_identity_in(&dir, "Alexs-MacBook-Air.local", "pqfp_abc123")
                .unwrap();
        assert_eq!(first.schema, DEVICE_IDENTITY_SCHEMA_V1);
        assert!(first.device_id.starts_with("dev-"));
        assert_eq!(first.display_name, "Alexs MacBook Air");
        assert!(validate_iroh_node_id(&first.iroh_node_id).is_ok());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(device_identity_file_path(&dir))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        // Reloading preserves exact device_id and deterministic iroh_node_id.
        let second =
            load_or_create_device_identity_in(&dir, "Alexs-MacBook-Air.local", "pqfp_abc123")
                .unwrap();
        assert_eq!(second.device_id, first.device_id);
        assert_eq!(second.iroh_node_id, first.iroh_node_id);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolves_per_bot_host_device_for_local_remote_and_cloud_vm() {
        let local_iroh = derive_device_iroh_node_id("dev-air", "fp-air");
        let studio_iroh = derive_device_iroh_node_id("dev-studio", "fp-studio");
        let local = sample_device(
            "dev-air",
            "Alexs-MacBook-Air.local",
            Some("100.64.0.42"),
            Some("10.0.1.185"),
            &local_iroh,
            true,
            true,
        );
        let studio = sample_device(
            "dev-studio",
            "Mac-Studio.local",
            Some("100.64.0.84"),
            Some("10.0.1.20"),
            &studio_iroh,
            true,
            false,
        );
        let devices = vec![local.clone(), studio];

        // Local Bot with None host_device_id defaults seamlessly to current device
        let local_bot = sample_bot(
            "cw-local",
            SandboxRuntimeMode::LocalFree,
            CloudVmPowerState::LocalOnly,
            None,
        );
        let local_place = resolve_bot_host_device(&local_bot, &local, &devices);
        assert_eq!(local_place.label, "Alexs MacBook Air");
        assert!(local_place.online);
        assert!(local_place.is_current_device);
        assert_eq!(local_place.transport, DeviceTransport::Local);

        // Remote pinned Bot resolves to Mac Studio over TailscaleDirect
        let remote_bot = sample_bot(
            "cw-remote",
            SandboxRuntimeMode::LocalFree,
            CloudVmPowerState::LocalOnly,
            Some("dev-studio"),
        );
        let remote_place = resolve_bot_host_device(&remote_bot, &local, &devices);
        assert_eq!(remote_place.label, "Mac Studio");
        assert!(remote_place.online);
        assert!(!remote_place.is_current_device);
        assert_eq!(remote_place.transport, DeviceTransport::TailscaleDirect);

        // Cloud Bot resolves to "Eigna Cloud"
        let cloud_bot = sample_bot(
            "cw-cloud",
            SandboxRuntimeMode::EignaCloud,
            CloudVmPowerState::Awake,
            Some("dev-studio"),
        );
        let cloud_place = resolve_bot_host_device(&cloud_bot, &local, &devices);
        assert_eq!(cloud_place.label, "Eigna Cloud");
        assert!(cloud_place.is_cloud_vm);
        assert!(cloud_place.online);
        assert!(cloud_place.device_id.is_none());
    }

    struct MockMeshTransport {
        requests: RefCell<Vec<DeviceHttpRequest>>,
        responses: RefCell<Vec<Result<DeviceHttpResponse, String>>>,
    }

    impl MockMeshTransport {
        fn new(responses: Vec<Result<DeviceHttpResponse, String>>) -> Self {
            Self {
                requests: RefCell::new(Vec::new()),
                responses: RefCell::new(responses),
            }
        }
    }

    impl DeviceMeshTransport for MockMeshTransport {
        fn send(&self, req: &DeviceHttpRequest) -> Result<DeviceHttpResponse, String> {
            self.requests.borrow_mut().push(req.clone());
            let mut queue = self.responses.borrow_mut();
            if queue.is_empty() {
                return Err("No mock response left".into());
            }
            queue.remove(0)
        }
    }

    #[test]
    fn heartbeat_and_device_list_round_trip_and_merge_cleanly() {
        let local_iroh = derive_device_iroh_node_id("dev-air", "fp-air");
        let studio_iroh = derive_device_iroh_node_id("dev-studio", "fp-studio");
        let local = sample_device(
            "dev-air",
            "Alexs-MacBook-Air.local",
            Some("100.64.0.42"),
            Some("10.0.1.185"),
            &local_iroh,
            true,
            true,
        );
        let auth = DeviceMeshAuth {
            session_cookie: Some("__Host-eigna=test_session".into()),
            api_key: None,
        };

        let list_body = serde_json::json!({
            "object": "list",
            "data": [
                {
                    "device_id": "dev-studio",
                    "hostname": "Mac-Studio.local",
                    "display_name": "Mac Studio",
                    "os": "macos",
                    "arch": "aarch64",
                    "device_kind": "mac",
                    "iroh_node_id": studio_iroh,
                    "tailscale_ip": "100.64.0.84",
                    "lan_ip": "10.0.1.20",
                    "pq_pubkey_fingerprint": "fp-studio",
                    "hosted_bot_ids": ["cw-coding"],
                    "online": true,
                    "last_seen_at": "2026-12-05T03:45:00Z"
                },
                {
                    "device_id": "dev-air",
                    "hostname": "Alexs-MacBook-Air.local",
                    "display_name": "Alexs MacBook Air",
                    "os": "macos",
                    "arch": "aarch64",
                    "device_kind": "mac",
                    "iroh_node_id": local_iroh,
                    "online": true,
                    "last_seen_at": "2026-12-05T03:45:00Z"
                }
            ]
        })
        .to_string();

        let mock = MockMeshTransport::new(vec![
            Ok(DeviceHttpResponse {
                status: 200,
                body: String::new(),
            }),
            Ok(DeviceHttpResponse {
                status: 200,
                body: list_body,
            }),
        ]);

        let payload = DeviceHeartbeatPayload::from_device(&local);
        assert!(send_device_heartbeat("https://api.eigna.ai", &auth, &payload, &mock).is_ok());

        let merged = fetch_workspace_devices("https://api.eigna.ai", &auth, &local, &mock).unwrap();
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].device_id, "dev-air");
        assert!(merged[0].is_current_device);
        assert_eq!(merged[1].device_id, "dev-studio");
        assert!(!merged[1].is_current_device);
        assert_eq!(merged[1].tailscale_ip.as_deref(), Some("100.64.0.84"));

        let reqs = mock.requests.borrow();
        assert_eq!(reqs.len(), 2);
        assert_eq!(reqs[0].method, "POST");
        assert_eq!(reqs[0].url, "https://api.eigna.ai/v1/devices/heartbeat");
        assert_eq!(reqs[1].method, "GET");
        assert_eq!(reqs[1].url, "https://api.eigna.ai/v1/devices");
    }

    #[test]
    fn pq_relay_envelope_seals_opens_with_zero_plaintext_leak_and_dispatches_with_fallback() {
        let sender_id = EignaIdentity::generate().unwrap();
        let recipient_id = EignaIdentity::generate().unwrap();
        let local_iroh = derive_device_iroh_node_id("dev-air", sender_id.fingerprint());
        let studio_iroh = derive_device_iroh_node_id("dev-studio", recipient_id.fingerprint());

        let local = sample_device(
            "dev-air",
            "Alexs-MacBook-Air.local",
            Some("100.64.0.42"),
            Some("10.0.1.185"),
            &local_iroh,
            true,
            true,
        );
        let studio = sample_device(
            "dev-studio",
            "Mac-Studio.local",
            Some("100.64.0.84"),
            Some("10.0.1.20"),
            &studio_iroh,
            true,
            false,
        );

        let secret_prompt = "Summarize private Q4 treasury ledger 99418-XK";
        let prompt_payload = RemoteBotPromptPayload {
            message_id: "msg-42".into(),
            conversation_id: "conv-7".into(),
            coworker_id: "cw-coding".into(),
            prompt: secret_prompt.into(),
            sender_device_id: "dev-air".into(),
            target_device_id: "dev-studio".into(),
            created_at: "2026-12-05T03:50:00Z".into(),
        };

        let sealed = seal_remote_bot_prompt(
            &sender_id,
            &recipient_id.public_identity(),
            &prompt_payload,
            DeviceTransport::TailscaleDirect,
        )
        .unwrap();

        let wire_json = serde_json::to_string(&sealed).unwrap();
        assert!(!wire_json.contains(secret_prompt));
        assert!(!wire_json.contains("99418-XK"));
        assert!(wire_json.contains("X25519+ML-KEM-1024"));
        assert!(wire_json.contains("Ed25519+ML-DSA-87"));

        let opened =
            open_remote_bot_prompt(&recipient_id, &sender_id.public_identity(), &sealed).unwrap();
        assert_eq!(opened, prompt_payload);

        // Tampering with destination device ID fails closed.
        let mut tampered = sealed.clone();
        tampered.to_device_id = "dev-attacker".into();
        assert!(
            open_remote_bot_prompt(&recipient_id, &sender_id.public_identity(), &tampered).is_err()
        );

        // Dispatch attempts TailscaleDirect -> LanDirect -> IrohP2p -> PqGatewayRelay fallback.
        let auth = DeviceMeshAuth {
            session_cookie: Some("__Host-eigna=test_session".into()),
            api_key: None,
        };
        let mock_fallback = MockMeshTransport::new(vec![
            Err("tailscale direct port closed".into()),
            Err("lan direct port closed".into()),
            Err("iroh relay unreachable".into()),
            Ok(DeviceHttpResponse {
                status: 202,
                body: r#"{"queued":true}"#.into(),
            }),
        ]);
        let outcome = dispatch_to_remote_device(
            &sender_id,
            &recipient_id.public_identity(),
            &local,
            &studio,
            &prompt_payload,
            "https://api.eigna.ai",
            &auth,
            &mock_fallback,
        )
        .unwrap();
        assert_eq!(
            outcome.preferred_transport,
            DeviceTransport::TailscaleDirect
        );
        assert_eq!(outcome.delivered_via, DeviceTransport::PqGatewayRelay);
        assert!(outcome.fallback_used);

        // Confirm every single outbound HTTP body contained zero plaintext.
        let reqs = mock_fallback.requests.borrow();
        assert_eq!(reqs.len(), 4);
        assert!(reqs[0].url.starts_with("http://100.64.0.84:47291/"));
        assert!(reqs[1].url.starts_with("http://10.0.1.20:47291/"));
        assert!(reqs[2].url.contains("relay.eigna.ai/v1/iroh/peer/"));
        assert_eq!(
            reqs[3].url,
            "https://api.eigna.ai/v1/devices/dev-studio/relay"
        );
        for req in reqs.iter() {
            let body_str = String::from_utf8_lossy(req.body.as_deref().unwrap_or(&[]));
            assert!(!body_str.contains(secret_prompt));
            assert!(!body_str.contains("99418-XK"));
        }
        // Gateway relay request matches the Eigna gateway strict RelayEnvelopeRequest schema (deny_unknown_fields).
        let gw_body: serde_json::Value =
            serde_json::from_slice(reqs[3].body.as_deref().unwrap()).unwrap();
        let gw_obj = gw_body.as_object().unwrap();
        for key in gw_obj.keys() {
            assert!(
                matches!(
                    key.as_str(),
                    "envelope_id"
                        | "from_device_id"
                        | "bot_id"
                        | "pq_ciphertext_b64"
                        | "pq_nonce_b64"
                        | "pq_signature_b64"
                        | "ttl_seconds"
                ),
                "unexpected gateway relay key: {key}"
            );
        }
        let nonce_bytes = B64
            .decode(gw_obj["pq_nonce_b64"].as_str().unwrap())
            .unwrap();
        assert!((12..=64).contains(&nonce_bytes.len()));
        let sig_bytes = B64
            .decode(gw_obj["pq_signature_b64"].as_str().unwrap())
            .unwrap();
        assert!((16..=8192).contains(&sig_bytes.len()));

        // Poll GET /v1/devices/{id}/relay using the Eigna gateway RelayEnvelope wire format and decrypt cleanly.
        let poll_json = serde_json::json!({
            "object": "list",
            "org_id": "org-acme",
            "device_id": "dev-studio",
            "data": [{
                "envelope_id": gw_obj["envelope_id"],
                "org_id": "org-acme",
                "from_device_id": "dev-air",
                "to_device_id": "dev-studio",
                "bot_id": "cw-coding",
                "pq_ciphertext_b64": gw_obj["pq_ciphertext_b64"],
                "pq_nonce_b64": gw_obj["pq_nonce_b64"],
                "pq_signature_b64": gw_obj["pq_signature_b64"],
                "delivered": false,
                "created_at": "2026-12-05T03:50:00Z",
                "expires_at": "2026-12-05T03:55:00Z"
            }]
        })
        .to_string();
        let mock_poll = MockMeshTransport::new(vec![Ok(DeviceHttpResponse {
            status: 200,
            body: poll_json,
        })]);
        let polled =
            poll_device_relay("https://api.eigna.ai", &auth, "dev-studio", &mock_poll).unwrap();
        assert_eq!(polled.len(), 1);
        let decrypted =
            open_remote_bot_prompt(&recipient_id, &sender_id.public_identity(), &polled[0])
                .unwrap();
        assert_eq!(decrypted, prompt_payload);
    }

    #[test]
    fn parses_gateway_device_records_with_nullable_iroh_node_id() {
        let json = r#"{
            "object": "list",
            "org_id": "org-a",
            "data": [{
                "device_id": "dev-mobile-1",
                "org_id": "org-a",
                "user_id": "usr-1",
                "hostname": "Alexs-iPhone.local",
                "display_name": "Alexs iPhone",
                "os": "ios-18",
                "arch": "arm64",
                "device_kind": "ios",
                "iroh_node_id": null,
                "tailscale_ip": null,
                "lan_ip": null,
                "pq_pubkey_fingerprint": "abcd1234",
                "hosted_bot_ids": [],
                "online": true,
                "available_transports": ["pq_relay"],
                "preferred_transport": "pq_relay",
                "last_seen_at": "2026-12-05T03:55:00Z",
                "created_at": "2026-12-05T03:55:00Z"
            }]
        }"#;
        let parsed = parse_devices_list_response(json).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].device_id, "dev-mobile-1");
        assert_eq!(parsed[0].device_kind, DeviceKind::Ios);
        assert!(parsed[0].iroh_node_id.is_empty());
        assert!(parsed[0].online);
    }
}
