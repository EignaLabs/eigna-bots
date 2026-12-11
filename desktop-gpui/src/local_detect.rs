use crate::engines::{DetectedLocalEngine, EngineKind};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const DEFAULT_EIGNA_LOCAL_NODE_URL: &str = "http://127.0.0.1:8400/v1";
pub const EIGNA_LOCAL_NODE_ENV_VAR: &str = "EIGNA_LOCAL_NODE_URL";
pub const EIGNA_LOCAL_NODE_PROBE_TIMEOUT_MS: u64 = 600;

struct LocalEngineSpec {
    id: &'static str,
    kind: EngineKind,
    name: &'static str,
    commands: &'static [&'static str],
    transport: &'static str,
    default_endpoint: Option<&'static str>,
    suggested_label: &'static str,
}

const LOCAL_SPECS: [LocalEngineSpec; 9] = [
    LocalEngineSpec {
        id: "eigna-local",
        kind: EngineKind::EignaLocal,
        name: "Eigna Local Node",
        commands: &[],
        transport: "http",
        default_endpoint: Some(DEFAULT_EIGNA_LOCAL_NODE_URL),
        suggested_label: "Eigna Local Node",
    },
    LocalEngineSpec {
        id: "claude-code",
        kind: EngineKind::ClaudeCode,
        name: "Claude Code",
        commands: &["claude"],
        transport: "cli",
        default_endpoint: None,
        suggested_label: "Local Claude Code",
    },
    LocalEngineSpec {
        id: "codex",
        kind: EngineKind::Codex,
        name: "Codex",
        commands: &["codex"],
        transport: "cli",
        default_endpoint: None,
        suggested_label: "Local Codex",
    },
    LocalEngineSpec {
        id: "antigravity",
        kind: EngineKind::Antigravity,
        name: "AGY (Antigravity)",
        commands: &["agy"],
        transport: "cli",
        default_endpoint: None,
        suggested_label: "Local Antigravity",
    },
    LocalEngineSpec {
        id: "gemini-cli",
        kind: EngineKind::GeminiCli,
        name: "Gemini CLI",
        commands: &["gemini"],
        transport: "cli",
        default_endpoint: None,
        suggested_label: "Local Gemini CLI",
    },
    LocalEngineSpec {
        id: "opencode",
        kind: EngineKind::OpenCode,
        name: "OpenCode",
        commands: &["opencode"],
        transport: "cli",
        default_endpoint: None,
        suggested_label: "Local OpenCode",
    },
    LocalEngineSpec {
        id: "cursor",
        kind: EngineKind::Cursor,
        name: "Cursor",
        commands: &["cursor-agent", "cursor"],
        transport: "cli",
        default_endpoint: None,
        suggested_label: "Local Cursor",
    },
    LocalEngineSpec {
        id: "ollama",
        kind: EngineKind::Ollama,
        name: "Ollama",
        commands: &["ollama"],
        transport: "http",
        default_endpoint: Some("http://127.0.0.1:11434/v1"),
        suggested_label: "Local Ollama",
    },
    LocalEngineSpec {
        id: "lmstudio",
        kind: EngineKind::LmStudio,
        name: "LM Studio",
        commands: &["lms"],
        transport: "http",
        default_endpoint: Some("http://127.0.0.1:1234/v1"),
        suggested_label: "Local LM Studio",
    },
];

/// Builds a deduplicated list of standard binary directories across macOS, Linux, and Windows
/// so GUI-launched apps (which may inherit a minimal `PATH`) still find user-installed CLIs.
pub fn search_directories_for(home: &Path, existing_path: Option<&str>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |p: PathBuf| {
        if !p.as_os_str().is_empty() && seen.insert(p.clone()) {
            dirs.push(p);
        }
    };

    if let Some(raw_path) = existing_path {
        for part in std::env::split_paths(raw_path) {
            push(part);
        }
    }

    #[cfg(unix)]
    {
        push(PathBuf::from("/opt/homebrew/bin"));
        push(PathBuf::from("/usr/local/bin"));
        push(home.join(".local/bin"));
        push(home.join(".bun/bin"));
        push(home.join(".cargo/bin"));
        push(home.join("Library/pnpm"));
        push(home.join(".local/share/pnpm"));
        push(home.join(".npm-global/bin"));
        push(home.join(".claude/local"));

        // Include NVM Node bin directories sorted newest-first.
        let nvm_versions = home.join(".nvm/versions/node");
        if let Ok(entries) = fs::read_dir(&nvm_versions) {
            let mut versions: Vec<String> = entries
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .collect();
            versions.sort_by(|a, b| compare_semver_desc(a, b));
            for ver in versions {
                push(nvm_versions.join(ver).join("bin"));
            }
        }

        push(PathBuf::from("/usr/bin"));
        push(PathBuf::from("/bin"));
    }

    #[cfg(target_os = "windows")]
    {
        for extra in windows_extra_search_dirs(
            home,
            std::env::var("APPDATA").ok().as_deref(),
            std::env::var("LOCALAPPDATA").ok().as_deref(),
            std::env::var("NVM_SYMLINK").ok().as_deref(),
        ) {
            push(extra);
        }
    }

    dirs
}

/// Standard Windows user CLI directories (npm global shims, pnpm, Cargo, Bun, Ollama, Cursor, NVM).
pub fn windows_extra_search_dirs(
    home: &Path,
    appdata: Option<&str>,
    localappdata: Option<&str>,
    nvm_symlink: Option<&str>,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(val) = appdata.map(str::trim).filter(|s| !s.is_empty()) {
        let base = PathBuf::from(val);
        dirs.push(base.join("npm"));
        dirs.push(base.join("pnpm"));
    }
    if let Some(val) = localappdata.map(str::trim).filter(|s| !s.is_empty()) {
        let base = PathBuf::from(val);
        dirs.push(base.join("pnpm"));
        dirs.push(base.join("Programs").join("Ollama"));
        dirs.push(
            base.join("Programs")
                .join("cursor")
                .join("resources")
                .join("app")
                .join("bin"),
        );
    }
    if let Some(val) = nvm_symlink.map(str::trim).filter(|s| !s.is_empty()) {
        dirs.push(PathBuf::from(val));
    }
    dirs.push(home.join(".local").join("bin"));
    dirs.push(home.join(".bun").join("bin"));
    dirs.push(home.join(".cargo").join("bin"));
    dirs.push(home.join(".claude").join("local"));
    dirs
}

#[cfg(any(unix, test))]
fn compare_semver_desc(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> (u32, u32, u32) {
        let trimmed = s.trim_start_matches('v');
        let mut parts = trimmed.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse(b).cmp(&parse(a))
}

pub fn enriched_path_env() -> String {
    let home = crate::storage::home_dir();
    let existing = std::env::var("PATH").ok();
    let dirs = search_directories_for(&home, existing.as_deref());
    std::env::join_paths(dirs)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|_| existing.unwrap_or_default())
}

/// Returns filename candidates for a command name. On Windows, probes `.exe`, `.cmd`, and `.bat`
/// extensions when the command has no explicit extension.
pub fn command_candidates_for_platform(command: &str, is_windows: bool) -> Vec<String> {
    let clean = command.trim();
    if clean.is_empty() {
        return Vec::new();
    }
    if !is_windows {
        return vec![clean.to_string()];
    }
    let has_ext = Path::new(clean).extension().is_some();
    if has_ext {
        vec![clean.to_string()]
    } else {
        vec![
            format!("{clean}.exe"),
            format!("{clean}.cmd"),
            format!("{clean}.bat"),
            clean.to_string(),
        ]
    }
}

pub fn resolve_command_in_dirs_for_platform(
    command: &str,
    dirs: &[PathBuf],
    is_windows: bool,
) -> Option<PathBuf> {
    let candidates = command_candidates_for_platform(command, is_windows);
    if candidates.is_empty() {
        return None;
    }
    for dir in dirs {
        for name in &candidates {
            let candidate = dir.join(name);
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn resolve_command_in_dirs(command: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    resolve_command_in_dirs_for_platform(command, dirs, cfg!(target_os = "windows"))
}

pub fn resolve_command_path(command: &str) -> Option<PathBuf> {
    let home = crate::storage::home_dir();
    let existing = std::env::var("PATH").ok();
    let dirs = search_directories_for(&home, existing.as_deref());
    resolve_command_in_dirs(command, &dirs)
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn probe_cli_version(binary: &Path, enriched_path: &str, timeout: Duration) -> Option<String> {
    let mut cmd = Command::new(binary);
    crate::permissions::configure_background_command(&mut cmd);
    let mut child = cmd
        .arg("--version")
        .env("PATH", enriched_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;

    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return None,
        }
    }

    let output = child.wait_with_output().ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    first_version_line(&stdout).or_else(|| first_version_line(&stderr))
}

pub fn first_version_line(raw: &str) -> Option<String> {
    raw.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(|line| line.chars().take(80).collect())
}

pub fn parse_ollama_tags_models(raw: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    value
        .get("models")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    item.get("name")
                        .or_else(|| item.get("model"))
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_openai_models_list(raw: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    value
        .get("data")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    item.get("id")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Resolves the normalized `/v1` base URL for `Eigna Local Node` using `env_override` when set,
/// otherwise falling back to `http://127.0.0.1:8400/v1`.
pub fn resolve_eigna_local_node_endpoint(env_override: Option<&str>) -> String {
    let raw = env_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_EIGNA_LOCAL_NODE_URL);
    let trimmed = raw.trim_end_matches('/');
    let base = trimmed
        .strip_suffix("/models")
        .or_else(|| trimmed.strip_suffix("/chat/completions"))
        .unwrap_or(trimmed)
        .trim_end_matches('/');
    if base.ends_with("/v1") || base.ends_with("/api/v1") {
        base.to_string()
    } else {
        format!("{base}/v1")
    }
}

/// Returns the active `Eigna Local Node` base URL from `EIGNA_LOCAL_NODE_URL` or the default loopback port.
pub fn eigna_local_node_endpoint() -> String {
    let env_val = std::env::var(EIGNA_LOCAL_NODE_ENV_VAR).ok();
    resolve_eigna_local_node_endpoint(env_val.as_deref())
}

/// Probes an OpenAI-compatible `Eigna Local Node` `/v1/models` endpoint with a short timeout so
/// hosts without a running local node incur zero noticeable startup latency.
pub fn probe_eigna_local_node_models_at(base_url: &str, timeout: Duration) -> (bool, Vec<String>) {
    let endpoint = resolve_eigna_local_node_endpoint(Some(base_url));
    let models_url = format!("{endpoint}/models");
    let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(timeout)
        .no_proxy()
        .build()
    else {
        return (false, Vec::new());
    };
    match client.get(&models_url).send() {
        Ok(resp) if resp.status().is_success() => {
            let body = resp.text().unwrap_or_default();
            (true, parse_openai_models_list(&body))
        }
        _ => (false, Vec::new()),
    }
}

/// Probes only `Eigna Local Node` at `base_url` (or `EIGNA_LOCAL_NODE_URL` / default `127.0.0.1:8400`)
/// and returns its [`DetectedLocalEngine`] descriptor.
pub fn probe_eigna_local_node_engine_at(
    base_url: Option<&str>,
    timeout: Duration,
) -> DetectedLocalEngine {
    let endpoint = match base_url {
        Some(raw) => resolve_eigna_local_node_endpoint(Some(raw)),
        None => eigna_local_node_endpoint(),
    };
    let (http_running, discovered_models) = probe_eigna_local_node_models_at(&endpoint, timeout);
    let version = if http_running {
        if discovered_models.is_empty() {
            Some("running".into())
        } else {
            Some(format!(
                "running ({} {})",
                discovered_models.len(),
                if discovered_models.len() == 1 {
                    "model"
                } else {
                    "models"
                }
            ))
        }
    } else {
        None
    };

    DetectedLocalEngine {
        id: "eigna-local".to_string(),
        kind: EngineKind::EignaLocal,
        name: "Eigna Local Node".to_string(),
        command: "eigna-local".to_string(),
        installed: http_running,
        version,
        transport: "http".to_string(),
        default_endpoint: Some(endpoint),
        suggested_label: "Eigna Local Node".to_string(),
        discovered_models,
        resolved_path: None,
    }
}

fn probe_ollama_models() -> (bool, Vec<String>) {
    let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(1200))
        .no_proxy()
        .build()
    else {
        return (false, Vec::new());
    };
    match client.get("http://127.0.0.1:11434/api/tags").send() {
        Ok(resp) if resp.status().is_success() => {
            let body = resp.text().unwrap_or_default();
            (true, parse_ollama_tags_models(&body))
        }
        _ => (false, Vec::new()),
    }
}

fn probe_lmstudio_models() -> (bool, Vec<String>) {
    let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(1200))
        .no_proxy()
        .build()
    else {
        return (false, Vec::new());
    };
    match client.get("http://127.0.0.1:1234/v1/models").send() {
        Ok(resp) if resp.status().is_success() => {
            let body = resp.text().unwrap_or_default();
            (true, parse_openai_models_list(&body))
        }
        _ => (false, Vec::new()),
    }
}

fn probe_spec(
    spec: &LocalEngineSpec,
    dirs: &[PathBuf],
    enriched_path: &str,
    home: &Path,
) -> DetectedLocalEngine {
    if spec.kind == EngineKind::EignaLocal {
        return probe_eigna_local_node_engine_at(
            None,
            Duration::from_millis(EIGNA_LOCAL_NODE_PROBE_TIMEOUT_MS),
        );
    }

    let mut detected_cmd = spec.commands.first().copied().unwrap_or(spec.id);
    let mut resolved: Option<PathBuf> = None;

    for candidate in spec.commands {
        if let Some(found) = resolve_command_in_dirs(candidate, dirs) {
            detected_cmd = candidate;
            resolved = Some(found);
            break;
        }
    }

    let cli_version = resolved
        .as_deref()
        .and_then(|bin| probe_cli_version(bin, enriched_path, Duration::from_millis(1800)));

    let (http_running, discovered_models) = match spec.kind {
        EngineKind::Ollama => probe_ollama_models(),
        EngineKind::LmStudio => probe_lmstudio_models(),
        kind if kind.is_local_cli() && resolved.is_some() => {
            let outcome = crate::engines::discover_local_cli_models(
                kind,
                resolved.as_deref(),
                enriched_path,
                home,
            );
            (false, outcome.models)
        }
        _ => (false, Vec::new()),
    };

    let installed = resolved.is_some() || http_running;
    let version = if http_running {
        if discovered_models.is_empty() {
            Some(
                cli_version
                    .map(|v| format!("{v} · running"))
                    .unwrap_or_else(|| "running".into()),
            )
        } else {
            Some(format!(
                "running ({} {})",
                discovered_models.len(),
                if discovered_models.len() == 1 {
                    "model"
                } else {
                    "models"
                }
            ))
        }
    } else {
        cli_version
    };

    DetectedLocalEngine {
        id: spec.id.to_string(),
        kind: spec.kind,
        name: spec.name.to_string(),
        command: detected_cmd.to_string(),
        installed,
        version,
        transport: spec.transport.to_string(),
        default_endpoint: spec.default_endpoint.map(str::to_string),
        suggested_label: spec.suggested_label.to_string(),
        discovered_models,
        resolved_path: resolved.map(|p| p.to_string_lossy().into_owned()),
    }
}

/// Scans the local machine in parallel for installed AI CLIs and running Ollama / LM Studio servers.
/// Never reads credential files or calls remote APIs.
pub fn detect_all_local_engines() -> Vec<DetectedLocalEngine> {
    let home = crate::storage::home_dir();
    let existing = std::env::var("PATH").ok();
    let dirs = search_directories_for(&home, existing.as_deref());
    let enriched_path = std::env::join_paths(&dirs)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|_| existing.unwrap_or_default());

    std::thread::scope(|scope| {
        let handles: Vec<_> = LOCAL_SPECS
            .iter()
            .map(|spec| {
                let dirs_ref = &dirs;
                let path_ref = enriched_path.as_str();
                let home_ref = home.as_path();
                scope.spawn(move || probe_spec(spec, dirs_ref, path_ref, home_ref))
            })
            .collect();

        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parses_ollama_and_lmstudio_model_responses() {
        let ollama_raw = r#"{
            "models": [
                {"name": "qwen2.5-coder:7b", "size": 4500000000},
                {"name": "llama3.2:latest", "size": 2100000000}
            ]
        }"#;
        assert_eq!(
            parse_ollama_tags_models(ollama_raw),
            vec![
                "qwen2.5-coder:7b".to_string(),
                "llama3.2:latest".to_string()
            ]
        );

        let lmstudio_raw = r#"{
            "data": [
                {"id": "qwen2.5-7b-instruct", "object": "model"},
                {"id": "deepseek-r1-distill", "object": "model"}
            ]
        }"#;
        assert_eq!(
            parse_openai_models_list(lmstudio_raw),
            vec![
                "qwen2.5-7b-instruct".to_string(),
                "deepseek-r1-distill".to_string()
            ]
        );
    }

    #[test]
    fn resolves_executable_from_enriched_nvm_and_user_dirs() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let fake_home = std::env::temp_dir().join(format!(
            "eigna-bots-detect-test-{}-{}",
            std::process::id(),
            nanos
        ));
        let nvm_old = fake_home.join(".nvm/versions/node/v20.10.0/bin");
        let nvm_new = fake_home.join(".nvm/versions/node/v22.14.0/bin");
        fs::create_dir_all(&nvm_old).unwrap();
        fs::create_dir_all(&nvm_new).unwrap();

        let old_bin = nvm_old.join("claude");
        let new_bin = nvm_new.join("claude");
        fs::write(&old_bin, "#!/bin/sh\necho 1.0\n").unwrap();
        fs::write(&new_bin, "#!/bin/sh\necho 2.0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&old_bin, fs::Permissions::from_mode(0o755)).unwrap();
            fs::set_permissions(&new_bin, fs::Permissions::from_mode(0o755)).unwrap();
        }

        #[cfg(unix)]
        {
            let dirs = search_directories_for(&fake_home, Some("/usr/bin"));
            let found = resolve_command_in_dirs("claude", &dirs).unwrap();
            // Newest NVM node version takes precedence.
            assert_eq!(found, new_bin);
        }

        let _ = fs::remove_dir_all(&fake_home);
    }

    #[test]
    fn resolves_windows_cmd_and_exe_candidates_and_appdata_dirs() {
        assert_eq!(
            command_candidates_for_platform("claude", true),
            vec!["claude.exe", "claude.cmd", "claude.bat", "claude"]
        );
        assert_eq!(
            command_candidates_for_platform("claude.exe", true),
            vec!["claude.exe"]
        );
        assert_eq!(
            command_candidates_for_platform("claude", false),
            vec!["claude"]
        );

        let extra = windows_extra_search_dirs(
            Path::new("C:\\Users\\alex"),
            Some("C:\\Users\\alex\\AppData\\Roaming"),
            Some("C:\\Users\\alex\\AppData\\Local"),
            Some("C:\\nvm4w\\nodejs"),
        );
        assert!(extra.contains(&PathBuf::from("C:\\Users\\alex\\AppData\\Roaming").join("npm")));
        assert!(extra.contains(
            &PathBuf::from("C:\\Users\\alex\\AppData\\Local")
                .join("Programs")
                .join("Ollama")
        ));
        assert!(extra.contains(&PathBuf::from("C:\\nvm4w\\nodejs")));

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "eigna-bots-win-detect-{}-{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        let shim = dir.join("codex.cmd");
        fs::write(&shim, "@echo off\r\necho 1.0\r\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let found = resolve_command_in_dirs_for_platform("codex", std::slice::from_ref(&dir), true);
        assert_eq!(found, Some(shim));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolves_eigna_local_node_endpoint_defaults_and_overrides() {
        assert_eq!(
            resolve_eigna_local_node_endpoint(None),
            "http://127.0.0.1:8400/v1"
        );
        assert_eq!(
            resolve_eigna_local_node_endpoint(Some("   ")),
            "http://127.0.0.1:8400/v1"
        );
        assert_eq!(
            resolve_eigna_local_node_endpoint(Some("http://127.0.0.1:8400")),
            "http://127.0.0.1:8400/v1"
        );
        assert_eq!(
            resolve_eigna_local_node_endpoint(Some("http://127.0.0.1:9400/v1/")),
            "http://127.0.0.1:9400/v1"
        );
        assert_eq!(
            resolve_eigna_local_node_endpoint(Some("http://127.0.0.1:9400/v1/models")),
            "http://127.0.0.1:9400/v1"
        );
    }

    #[test]
    fn discovers_eigna_local_node_auto_attaches_and_routes_bot_turn_offline() {
        use crate::api::ChatMessage;
        use crate::engines::{AuthMode, ReasoningEffort, SpeedTier};
        use crate::executor::{
            execute_chat, openai_chat_completions_url, resolve_execution_target,
            ChatExecutionRequest, ExecutionTarget,
        };
        use crate::router::{route_turn, RouteRequest};
        use crate::state::{AppState, SandboxRuntimeMode};
        use crate::storage::SecretStore;
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::atomic::AtomicBool;
        use std::sync::{Arc, Mutex};

        let recorded_models_body = r#"{"object":"list","data":[
            {"id":"eigna-pathology-v1","object":"model","owned_by":"eigna"},
            {"id":"bobby-pathology-v1","object":"model","owned_by":"eigna"},
            {"id":"cyber-christian-model","object":"model","owned_by":"eigna"},
            {"id":"eigna-media-studio-video-v1","object":"model","owned_by":"eigna"},
            {"id":"eigna-voice-studio-v1","object":"model","owned_by":"eigna"},
            {"id":"kata-voice-duplex-v1","object":"model","owned_by":"eigna"},
            {"id":"xray-demo","object":"model","owned_by":"eigna"},
            {"id":"eigna-legal-v1","object":"model","owned_by":"eigna"},
            {"id":"edel-finance-coding-canton-v1","object":"model","owned_by":"eigna"},
            {"id":"edel-finance-support-flash-v1","object":"model","owned_by":"eigna"}
        ]}"#;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback mock server");
        let port = listener.local_addr().unwrap().port();
        let captured_requests: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let captured_clone = Arc::clone(&captured_requests);
        let models_payload = recorded_models_body.to_string();

        let server_thread = std::thread::spawn(move || {
            for _ in 0..2 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                captured_clone.lock().unwrap().push(req.clone());

                let (status, body) = if req.starts_with("GET /v1/models ") {
                    ("200 OK", models_payload.clone())
                } else if req.starts_with("POST /v1/chat/completions ") {
                    (
                        "200 OK",
                        r#"{"id":"chatcmpl-local-1","object":"chat.completion","choices":[{"index":0,"message":{"role":"assistant","content":"Local pathology review complete."},"finish_reason":"stop"}]}"#.to_string(),
                    )
                } else {
                    ("404 Not Found", r#"{"error":"not found"}"#.to_string())
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });

        let base_url = format!("http://127.0.0.1:{port}/v1");
        let detected = probe_eigna_local_node_engine_at(
            Some(&base_url),
            Duration::from_millis(EIGNA_LOCAL_NODE_PROBE_TIMEOUT_MS),
        );
        assert!(detected.installed);
        assert_eq!(detected.id, "eigna-local");
        assert_eq!(detected.kind, EngineKind::EignaLocal);
        assert_eq!(detected.name, "Eigna Local Node");
        assert_eq!(
            detected.default_endpoint.as_deref(),
            Some(base_url.as_str())
        );
        assert_eq!(detected.version.as_deref(), Some("running (10 models)"));
        assert_eq!(detected.discovered_models.len(), 10);
        assert_eq!(detected.discovered_models[0], "eigna-pathology-v1");
        assert!(detected
            .discovered_models
            .iter()
            .any(|m| m == "bobby-pathology-v1"));

        // Auto-attach on startup detection without manual config.
        let mut state = AppState::bootstrap();
        state.apply_detected_local_engines(vec![detected]);
        let attached = state
            .engine_accounts
            .iter()
            .find(|a| a.id == "eng-eigna-local")
            .expect("Eigna Local Node must auto-attach when running")
            .clone();
        assert_eq!(attached.kind, EngineKind::EignaLocal);
        assert_eq!(attached.label, "Eigna Local Node");
        assert_eq!(attached.auth_mode, Some(AuthMode::LocalSubscription));
        assert_eq!(attached.endpoint.as_deref(), Some(base_url.as_str()));
        assert_eq!(attached.discovered_models.len(), 10);

        // Selecting an "eigna-*" local model resolves cleanly without being filtered out.
        let target_eigna_prefix = resolve_execution_target(
            Some(&attached),
            "https://api.eigna.ai/v1",
            Some("eigna-legal-v1"),
            &SecretStore::default(),
        );
        match target_eigna_prefix {
            ExecutionTarget::OpenAiCompat {
                label,
                endpoint,
                api_key,
                model_id,
            } => {
                assert_eq!(label, "Eigna Local Node");
                assert_eq!(endpoint, base_url);
                assert_eq!(api_key, None);
                assert_eq!(model_id, "eigna-legal-v1");
            }
            other => panic!("expected OpenAiCompat target, got {other:?}"),
        }

        // Routing in strict Eigna-Only Mode allows Eigna Local Node loopback and executes a turn.
        let secrets = SecretStore::default();
        let route = route_turn(&RouteRequest {
            prompt: "Summarize plain-text pathology workflow.",
            auto_router_enabled: true,
            eigna_only_mode: true,
            active_coworker_id: "cw-general",
            bound_account: Some(&attached),
            all_accounts: std::slice::from_ref(&attached),
            eigna_api_base: "https://api.eigna.ai/v1",
            selected_model_id: Some("bobby-pathology-v1"),
            org_slug: None,
            secrets: &secrets,
            markets_mcp_url: "http://127.0.0.1:8788",
        });
        match &route.target {
            ExecutionTarget::OpenAiCompat {
                label,
                endpoint,
                api_key,
                model_id,
            } => {
                assert_eq!(label, "Eigna Local Node");
                assert_eq!(endpoint, &base_url);
                assert_eq!(*api_key, None);
                assert_eq!(model_id, "bobby-pathology-v1");
            }
            other => panic!("expected OpenAiCompat route target, got {other:?}"),
        }
        assert_eq!(
            openai_chat_completions_url(&base_url),
            format!("http://127.0.0.1:{port}/v1/chat/completions")
        );

        let result = execute_chat(ChatExecutionRequest {
            target: route.target,
            system_prompt: Some("You are a local clinical assistant.".into()),
            history: vec![ChatMessage {
                id: "msg-local-1".into(),
                role: "user".into(),
                content: "Summarize plain-text pathology workflow.".into(),
                timestamp: "Now".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            }],
            cancel: Arc::new(AtomicBool::new(false)),
            eigna_only_mode: true,
            restore_token_map: Vec::new(),
            routing_receipt: Some(route.receipt_pill),
            reasoning_effort: ReasoningEffort::Medium,
            speed_tier: SpeedTier::Standard,
            auto_approve_permissions: true,
            coworker_id: Some("cw-general".into()),
            workspace_cwd: None,
            plugin_mcp_servers: Vec::new(),
            sandbox_mode: SandboxRuntimeMode::LocalFree,
            cloud_quota: None,
            sandbox_endpoint: None,
            cloud_vm_context: None,
            plugin_runtime: None,
            user_vault_secrets: std::collections::BTreeMap::new(),
        })
        .expect("local loopback chat turn must succeed");
        assert_eq!(result.reply, "Local pathology review complete.");

        server_thread.join().expect("mock server thread join");
        let reqs = captured_requests.lock().unwrap();
        assert!(reqs.iter().any(|r| r.starts_with("GET /v1/models ")));
        assert!(reqs
            .iter()
            .any(|r| r.starts_with("POST /v1/chat/completions ")
                && r.contains("\"model\":\"bobby-pathology-v1\"")));
    }

    #[test]
    fn skips_eigna_local_node_gracefully_when_port_is_closed() {
        use crate::state::AppState;
        use std::net::TcpListener;

        let closed_port = {
            let tmp = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
            tmp.local_addr().unwrap().port()
        };
        let closed_url = format!("http://127.0.0.1:{closed_port}/v1");
        let start = Instant::now();
        let detected = probe_eigna_local_node_engine_at(
            Some(&closed_url),
            Duration::from_millis(EIGNA_LOCAL_NODE_PROBE_TIMEOUT_MS),
        );
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "closed-port probe must return fast"
        );
        assert!(!detected.installed);
        assert!(detected.discovered_models.is_empty());
        assert!(detected.version.is_none());

        let mut state = AppState::bootstrap();
        state.apply_detected_local_engines(vec![detected]);
        assert!(
            !state
                .engine_accounts
                .iter()
                .any(|a| a.kind == EngineKind::EignaLocal),
            "closed local node must not auto-attach"
        );
    }
}
