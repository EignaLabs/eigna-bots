//! Reusable Shared Linux VM (`eigna-bots-shared-vm`, `eigna://vm/shared`) shared across
//! all Bots with isolated `/workspace/<coworker-id>` directories.
//!
//! Supports local Docker (Docker Desktop / OrbStack / Colima), local Podman, and an
//! optional remote SSH Docker host (for example an owned DGX Spark workstation).

use crate::local_detect::{enriched_path_env, resolve_command_path};
use crate::storage::{bot_workspace_dir, default_config_dir, validate_vault_secret_key};
use eigna_protocol::EignaUri;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const SHARED_VM_CONTAINER_NAME: &str = "eigna-bots-shared-vm";
pub const SHARED_VM_URI: &str = "eigna://vm/shared";
pub const SHARED_VM_DEFAULT_IMAGE: &str = "ubuntu:24.04";
pub const SHARED_VM_FALLBACK_IMAGE: &str = "alpine:3.20";
const MAX_EXEC_OUTPUT_BYTES: usize = 16 * 1024;
const EXEC_TIMEOUT_SECS: u64 = 30;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum VmBackendKind {
    LocalDocker,
    LocalPodman,
    RemoteSsh,
    #[default]
    Unavailable,
}

impl VmBackendKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::LocalDocker => "Local Docker",
            Self::LocalPodman => "Local Podman",
            Self::RemoteSsh => "Remote SSH Docker",
            Self::Unavailable => "Unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum VmPowerState {
    Running,
    Stopped,
    #[default]
    Absent,
    Unavailable,
}

impl VmPowerState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Stopped => "Stopped",
            Self::Absent => "Stopped",
            Self::Unavailable => "Runtime unavailable",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SharedVmConfig {
    #[serde(default)]
    pub remote_ssh_host: Option<String>,
    #[serde(default = "default_shared_vm_image")]
    pub image: String,
    #[serde(default)]
    pub workspaces_root: Option<String>,
}

fn default_shared_vm_image() -> String {
    SHARED_VM_DEFAULT_IMAGE.to_string()
}

impl Default for SharedVmConfig {
    fn default() -> Self {
        Self {
            remote_ssh_host: None,
            image: default_shared_vm_image(),
            workspaces_root: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SharedVmStatus {
    pub uri: String,
    pub container_name: String,
    pub container_id: Option<String>,
    pub backend: VmBackendKind,
    pub power_state: VmPowerState,
    pub uptime: Option<String>,
    pub image: String,
    pub remote_host: Option<String>,
    pub coworker_workspaces: Vec<String>,
    pub last_check_output: Option<String>,
    pub detail: String,
}

impl Default for SharedVmStatus {
    fn default() -> Self {
        Self {
            uri: SHARED_VM_URI.to_string(),
            container_name: SHARED_VM_CONTAINER_NAME.to_string(),
            container_id: None,
            backend: VmBackendKind::Unavailable,
            power_state: VmPowerState::Absent,
            uptime: None,
            image: SHARED_VM_DEFAULT_IMAGE.to_string(),
            remote_host: None,
            coworker_workspaces: Vec::new(),
            last_check_output: None,
            detail: "Single reusable container shared by all Bots.".into(),
        }
    }
}

/// Canonical `eigna://vm/shared` resource URI validated by `eigna-protocol`.
pub fn shared_vm_uri() -> EignaUri {
    EignaUri::Vm {
        vm_id: "shared".into(),
    }
}

/// Validates and normalizes a Bot ID for `/workspace/<id>`, rejecting traversal and shell chars.
pub fn sanitize_coworker_workspace_id(raw: &str) -> Result<String, String> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return Err("Bot workspace id cannot be empty.".into());
    }
    if lower.len() > 64 {
        return Err("Bot workspace id exceeds 64 characters.".into());
    }
    if lower.contains("..")
        || lower.contains('/')
        || lower.contains('\\')
        || lower.starts_with('-')
        || lower.starts_with('.')
    {
        return Err(format!("Unsafe Bot workspace id: {raw:?}"));
    }
    if !lower
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(format!(
            "Bot workspace id may only use letters, digits, dash, and underscore: {raw:?}"
        ));
    }
    Ok(lower)
}

/// Returns the isolated workspace mount path `/workspace/<id>` inside the shared VM.
pub fn coworker_workspace_path(coworker_id: &str) -> Result<String, String> {
    let clean = sanitize_coworker_workspace_id(coworker_id)?;
    Ok(format!("/workspace/{clean}"))
}

/// Validates an optional remote SSH host (`user@host` or `host`, optional `:port` forbidden here;
/// rejects options, spaces, and shell metacharacters).
pub fn validate_remote_ssh_host(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("SSH host cannot be empty.".into());
    }
    if trimmed.len() > 128 || trimmed.starts_with('-') {
        return Err("Invalid SSH host.".into());
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'.' | b'-' | b'_'))
    {
        return Err(format!(
            "SSH host contains disallowed characters: {trimmed:?}"
        ));
    }
    if trimmed.matches('@').count() > 1 {
        return Err("SSH host may include at most one '@'.".into());
    }
    if let Some((user, host)) = trimmed.split_once('@') {
        if user.is_empty() || host.is_empty() || host.starts_with('-') || host.starts_with('.') {
            return Err("Invalid user@host format.".into());
        }
    }
    Ok(trimmed.to_string())
}

/// Safely single-quotes a shell argument for remote SSH execution.
pub fn shell_quote(arg: &str) -> String {
    if arg.is_empty() {
        return "''".into();
    }
    if arg.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(b, b'/' | b'-' | b'_' | b'.' | b':' | b'=' | b'^' | b'$')
    }) {
        return arg.to_string();
    }
    format!("'{}'", arg.replace('\'', "'\"'\"'"))
}

/// Parses one line of `docker ps -a --format '{{.ID}}|{{.State}}|{{.Status}}|{{.Image}}'`.
pub fn parse_container_inspect_line(raw: &str) -> Option<(String, VmPowerState, String, String)> {
    let line = raw.lines().find(|l| !l.trim().is_empty())?.trim();
    let mut parts = line.splitn(4, '|');
    let id = parts.next()?.trim().to_string();
    let state_raw = parts.next()?.trim().to_ascii_lowercase();
    let status_text = parts.next()?.trim().to_string();
    let image = parts
        .next()
        .unwrap_or(SHARED_VM_DEFAULT_IMAGE)
        .trim()
        .to_string();
    if id.is_empty() {
        return None;
    }
    let power = match state_raw.as_str() {
        "running" => VmPowerState::Running,
        "exited" | "created" | "paused" | "dead" | "restarting" => VmPowerState::Stopped,
        _ => VmPowerState::Stopped,
    };
    Some((id, power, status_text, image))
}

/// Builds the Docker/Podman arguments to create the single shared reusable VM container.
pub fn build_wake_create_args(workspaces_host_dir: Option<&str>, image: &str) -> Vec<String> {
    let mut args = vec![
        "run".to_string(),
        "-d".to_string(),
        "--name".to_string(),
        SHARED_VM_CONTAINER_NAME.to_string(),
        "--label".to_string(),
        "eigna.shared=true".to_string(),
        "--label".to_string(),
        format!("eigna.uri={SHARED_VM_URI}"),
    ];
    if let Some(host_dir) = workspaces_host_dir.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("-v".to_string());
        args.push(format!("{host_dir}:/workspace"));
    }
    args.push(image.trim().to_string());
    args.push("sleep".to_string());
    args.push("infinity".to_string());
    args
}

/// Builds the Docker/Podman arguments to execute a command inside a Bot's workspace
/// on the shared container.
pub fn build_coworker_exec_args(coworker_id: &str, command: &str) -> Result<Vec<String>, String> {
    build_coworker_exec_args_with_env(coworker_id, command, &[])
}

/// Builds Docker/Podman `exec` arguments forwarding validated environment variable keys (`-e KEY`)
/// so secret values flow through child process environment rather than CLI argv.
pub fn build_coworker_exec_args_with_env(
    coworker_id: &str,
    command: &str,
    env_keys: &[&str],
) -> Result<Vec<String>, String> {
    let workdir = coworker_workspace_path(coworker_id)?;
    let mut args = vec!["exec".to_string(), "-w".to_string(), workdir];
    for key in env_keys {
        if let Ok(valid) = validate_vault_secret_key(key) {
            args.push("-e".to_string());
            args.push(valid);
        }
    }
    args.push(SHARED_VM_CONTAINER_NAME.to_string());
    args.push("sh".to_string());
    args.push("-lc".to_string());
    args.push(command.to_string());
    Ok(args)
}

/// Injects validated per-user Vault secrets into a spawned local child [`Command`] via `cmd.env`.
pub fn apply_vault_env_to_command(cmd: &mut Command, vault_secrets: &BTreeMap<String, String>) {
    for (k, v) in vault_secrets {
        if let Ok(valid_key) = validate_vault_secret_key(k) {
            cmd.env(valid_key, v);
        }
    }
}

/// Builds the concrete OS command and argument vector for either local Docker/Podman
/// or remote SSH Docker execution.
pub fn build_vm_cli_invocation(
    config: &SharedVmConfig,
    local_bin: Option<&str>,
    docker_args: &[String],
) -> Result<(String, Vec<String>), String> {
    if let Some(raw_host) = config
        .remote_ssh_host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let host = validate_remote_ssh_host(raw_host)?;
        let remote_cmd = std::iter::once("docker".to_string())
            .chain(docker_args.iter().map(|a| shell_quote(a)))
            .collect::<Vec<_>>()
            .join(" ");
        return Ok((
            "ssh".to_string(),
            vec![
                "-o".to_string(),
                "BatchMode=yes".to_string(),
                "-o".to_string(),
                "ConnectTimeout=8".to_string(),
                host,
                remote_cmd,
            ],
        ));
    }

    let bin = local_bin
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "No local Docker or Podman runtime detected. Install Docker/OrbStack or configure a remote SSH host."
                .to_string()
        })?;
    Ok((bin.to_string(), docker_args.to_vec()))
}

/// Detects an installed local Docker or Podman binary on PATH.
pub fn detect_local_container_runtime() -> Option<(VmBackendKind, String)> {
    if let Some(p) = resolve_command_path("docker") {
        return Some((VmBackendKind::LocalDocker, p.display().to_string()));
    }
    if let Some(p) = resolve_command_path("podman") {
        return Some((VmBackendKind::LocalPodman, p.display().to_string()));
    }
    None
}

fn default_local_workspaces_dir(config: &SharedVmConfig) -> PathBuf {
    if let Some(custom) = config
        .workspaces_root
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return PathBuf::from(custom);
    }
    default_config_dir().join("shared-vm-workspaces")
}

fn run_vm_command(config: &SharedVmConfig, docker_args: &[String]) -> Result<String, String> {
    run_vm_command_with_env(config, docker_args, &BTreeMap::new())
}

fn run_vm_command_with_env(
    config: &SharedVmConfig,
    docker_args: &[String],
    vault_secrets: &BTreeMap<String, String>,
) -> Result<String, String> {
    let local = if config
        .remote_ssh_host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some()
    {
        None
    } else {
        detect_local_container_runtime().map(|(_, path)| path)
    };
    let (program, argv) = build_vm_cli_invocation(config, local.as_deref(), docker_args)?;
    let bin = if program == "ssh" {
        resolve_command_path("ssh")
            .map(|p| p.display().to_string())
            .unwrap_or(program)
    } else {
        program
    };

    let mut cmd = Command::new(&bin);
    crate::permissions::configure_background_command(&mut cmd);
    cmd.args(&argv)
        .env("PATH", enriched_path_env())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_vault_env_to_command(&mut cmd, vault_secrets);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed starting VM runtime command: {e}"))?;

    let deadline = Instant::now() + Duration::from_secs(EXEC_TIMEOUT_SECS);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("VM command timed out after {EXEC_TIMEOUT_SECS}s."));
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(format!("Error waiting for VM command: {e}"));
            }
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed reading VM command output: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !output.status.success() {
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(msg.chars().take(600).collect());
    }
    Ok(truncate_utf8_output(stdout, MAX_EXEC_OUTPUT_BYTES))
}

fn truncate_utf8_output(stdout: String, max_bytes: usize) -> String {
    if stdout.len() <= max_bytes {
        return stdout;
    }
    let mut cut = max_bytes;
    while cut > 0 && !stdout.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}\n... (truncated)", &stdout[..cut])
}

/// Translates raw container runtime / Unix socket errors into concise, human-readable guidance
/// so users never see raw `dial unix /Users/.../.orbstack/run/docker.sock` stack traces.
pub fn humanize_vm_runtime_error(raw: &str) -> String {
    let clean = raw.trim();
    let lower = clean.to_ascii_lowercase();
    if lower.contains("dial unix")
        || lower.contains("docker.sock")
        || lower.contains("podman.sock")
        || lower.contains("orbstack")
        || lower.contains("colima")
        || lower.contains("cannot connect to the docker daemon")
        || lower.contains("is the docker daemon running")
        || (lower.contains("connect:") && lower.contains("no such file or directory"))
        || (lower.contains("connection refused") && lower.contains("docker"))
    {
        return "Local VM runtime is not running. Start Docker Desktop or OrbStack on this computer, or switch this Bot to Eigna Cloud."
            .to_string();
    }
    if lower.contains("no local docker or podman runtime") {
        return "No local VM runtime found. Install Docker Desktop or OrbStack, or switch this Bot to Eigna Cloud."
            .to_string();
    }
    if lower.contains("permission denied")
        && (lower.contains("docker") || lower.contains("podman") || lower.contains("sock"))
    {
        return "Permission denied reaching the local VM runtime. Check that Docker Desktop or OrbStack is running."
            .to_string();
    }
    if clean.is_empty() {
        return "Local VM runtime is unavailable right now.".to_string();
    }
    clean
        .strip_prefix("Runtime unreachable:")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(clean)
        .to_string()
}

fn active_backend_for(config: &SharedVmConfig) -> VmBackendKind {
    if config
        .remote_ssh_host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some()
    {
        return VmBackendKind::RemoteSsh;
    }
    detect_local_container_runtime()
        .map(|(kind, _)| kind)
        .unwrap_or(VmBackendKind::Unavailable)
}

/// Inspects the shared VM without modifying or spawning any container.
pub fn inspect_shared_vm(config: &SharedVmConfig) -> SharedVmStatus {
    let backend = active_backend_for(config);
    let remote_host = config
        .remote_ssh_host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut status = SharedVmStatus {
        uri: SHARED_VM_URI.to_string(),
        container_name: SHARED_VM_CONTAINER_NAME.to_string(),
        container_id: None,
        backend,
        power_state: if backend == VmBackendKind::Unavailable {
            VmPowerState::Unavailable
        } else {
            VmPowerState::Absent
        },
        uptime: None,
        image: config.image.clone(),
        remote_host,
        coworker_workspaces: Vec::new(),
        last_check_output: None,
        detail: String::new(),
    };

    if backend == VmBackendKind::Unavailable {
        status.detail =
            "Install Docker/OrbStack locally or set a remote SSH host to enable the shared VM."
                .into();
        return status;
    }

    let args = vec![
        "ps".to_string(),
        "-a".to_string(),
        "--filter".to_string(),
        format!("name=^/{SHARED_VM_CONTAINER_NAME}$"),
        "--format".to_string(),
        "{{.ID}}|{{.State}}|{{.Status}}|{{.Image}}".to_string(),
    ];

    match run_vm_command(config, &args) {
        Ok(out) => {
            if let Some((cid, power, uptime, image)) = parse_container_inspect_line(&out) {
                status.container_id = Some(cid);
                status.power_state = power;
                status.uptime = Some(uptime);
                status.image = image;
                status.detail = if power == VmPowerState::Running {
                    "Warm shared VM running and reused across all Bots.".into()
                } else {
                    "Shared VM exists and is stopped. Click Wake to resume immediately.".into()
                };
            } else {
                status.power_state = VmPowerState::Absent;
                status.detail = "Shared VM ready to wake on demand.".into();
            }
        }
        Err(err) => {
            status.power_state = VmPowerState::Unavailable;
            status.detail = humanize_vm_runtime_error(&err);
        }
    }
    status
}

/// Ensures `/workspace/<coworker_id>` exists inside the running shared VM.
pub fn ensure_coworker_workspace(
    config: &SharedVmConfig,
    coworker_id: &str,
) -> Result<String, String> {
    let path = coworker_workspace_path(coworker_id)?;
    let args = vec![
        "exec".to_string(),
        SHARED_VM_CONTAINER_NAME.to_string(),
        "mkdir".to_string(),
        "-p".to_string(),
        path.clone(),
    ];
    run_vm_command(config, &args)?;
    Ok(path)
}

/// Wakes or reuses the single shared VM (`eigna-bots-shared-vm`) and prepares isolated
/// `/workspace/<coworker-id>` directories for every Bot.
pub fn wake_shared_vm(
    config: &SharedVmConfig,
    coworker_ids: &[String],
) -> Result<SharedVmStatus, String> {
    let current = inspect_shared_vm(config);
    match current.power_state {
        VmPowerState::Running => {
            // Reuse immediately: 0s startup!
        }
        VmPowerState::Stopped => {
            run_vm_command(
                config,
                &["start".to_string(), SHARED_VM_CONTAINER_NAME.to_string()],
            )?;
        }
        VmPowerState::Absent => {
            let local_mount = if config
                .remote_ssh_host
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .is_some()
            {
                None
            } else {
                let dir = default_local_workspaces_dir(config);
                let _ = fs::create_dir_all(&dir);
                Some(dir.display().to_string())
            };
            let primary_img = if config.image.trim().is_empty() {
                SHARED_VM_DEFAULT_IMAGE
            } else {
                config.image.trim()
            };
            let create_args = build_wake_create_args(local_mount.as_deref(), primary_img);
            if let Err(primary_err) = run_vm_command(config, &create_args) {
                if primary_img != SHARED_VM_FALLBACK_IMAGE {
                    let fallback_args =
                        build_wake_create_args(local_mount.as_deref(), SHARED_VM_FALLBACK_IMAGE);
                    run_vm_command(config, &fallback_args).map_err(|fb_err| {
                        format!(
                            "Failed creating shared VM ({primary_img}: {primary_err}; {SHARED_VM_FALLBACK_IMAGE}: {fb_err})"
                        )
                    })?;
                } else {
                    return Err(primary_err);
                }
            }
        }
        VmPowerState::Unavailable => {
            return Err(current.detail);
        }
    }

    let mut prepared = Vec::new();
    for cw_id in coworker_ids {
        if let Ok(path) = ensure_coworker_workspace(config, cw_id) {
            prepared.push(path);
        }
    }

    let mut fresh = inspect_shared_vm(config);
    fresh.coworker_workspaces = prepared;
    Ok(fresh)
}

/// Runs a bounded command inside `/workspace/<coworker_id>` on the single shared VM.
pub fn exec_in_shared_vm(
    config: &SharedVmConfig,
    coworker_id: &str,
    command: &str,
) -> Result<String, String> {
    exec_in_shared_vm_with_env(config, coworker_id, command, &BTreeMap::new())
}

/// Runs a bounded command inside `/workspace/<coworker_id>` on the single shared VM,
/// forwarding validated User Vault secret keys into the container environment.
pub fn exec_in_shared_vm_with_env(
    config: &SharedVmConfig,
    coworker_id: &str,
    command: &str,
    vault_secrets: &BTreeMap<String, String>,
) -> Result<String, String> {
    let _ = ensure_coworker_workspace(config, coworker_id)?;
    let is_remote = config
        .remote_ssh_host
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    let keys: Vec<&str> = if is_remote {
        Vec::new()
    } else {
        vault_secrets.keys().map(String::as_str).collect()
    };
    let args = build_coworker_exec_args_with_env(coworker_id, command, &keys)?;
    run_vm_command_with_env(config, &args, vault_secrets)
}

/// Runs a bounded shell command inside a Local Bot's workspace directory (`~/.config/eigna/workspaces/<bot_id>`)
/// with all validated per-user Vault secrets injected as environment variables (`cmd.envs`).
pub fn run_local_bot_command_with_env(
    bot_id: &str,
    command: &str,
    vault_secrets: &BTreeMap<String, String>,
) -> Result<crate::cloud_vms::CloudVmTerminalResponse, String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("Terminal command must not be empty.".into());
    }
    let workdir = bot_workspace_dir(bot_id)?;
    fs::create_dir_all(&workdir)
        .map_err(|e| format!("Failed preparing Bot workspace {}: {e}", workdir.display()))?;
    run_shell_in_dir_with_env(&workdir, trimmed, vault_secrets)
}

/// Executes a bounded shell command inside `workdir` with validated User Vault secrets injected.
pub fn run_shell_in_dir_with_env(
    workdir: &std::path::Path,
    command: &str,
    vault_secrets: &BTreeMap<String, String>,
) -> Result<crate::cloud_vms::CloudVmTerminalResponse, String> {
    let started = Instant::now();
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/C", command]);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let mut c = Command::new("/bin/sh");
        c.args(["-lc", command]);
        c
    };
    cmd.current_dir(workdir)
        .env("PATH", enriched_path_env())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::permissions::configure_background_command(&mut cmd);
    apply_vault_env_to_command(&mut cmd, vault_secrets);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed starting local terminal command: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(EXEC_TIMEOUT_SECS);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "Local terminal command timed out after {EXEC_TIMEOUT_SECS}s."
                    ));
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(format!("Error waiting for local command: {e}"));
            }
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed reading local command output: {e}"))?;
    let stdout = truncate_utf8_output(
        String::from_utf8_lossy(&output.stdout).to_string(),
        MAX_EXEC_OUTPUT_BYTES,
    );
    let stderr = truncate_utf8_output(
        String::from_utf8_lossy(&output.stderr).to_string(),
        MAX_EXEC_OUTPUT_BYTES,
    );
    Ok(crate::cloud_vms::CloudVmTerminalResponse {
        stdout,
        stderr,
        exit_code: output.status.code().unwrap_or(1),
        cwd: workdir.display().to_string(),
        duration_ms: started.elapsed().as_millis() as u64,
        vm: None,
    })
}

/// Puts the shared VM to sleep (`docker stop eigna-bots-shared-vm`) preserving workspace data.
pub fn sleep_shared_vm(config: &SharedVmConfig) -> Result<SharedVmStatus, String> {
    let _ = run_vm_command(
        config,
        &["stop".to_string(), SHARED_VM_CONTAINER_NAME.to_string()],
    );
    Ok(inspect_shared_vm(config))
}

/// Removes the shared VM container cleanly (`docker rm -f eigna-bots-shared-vm`).
pub fn reset_shared_vm(config: &SharedVmConfig) -> Result<SharedVmStatus, String> {
    let _ = run_vm_command(
        config,
        &[
            "rm".to_string(),
            "-f".to_string(),
            SHARED_VM_CONTAINER_NAME.to_string(),
        ],
    );
    Ok(inspect_shared_vm(config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_coworker_workspace_ids_and_rejects_traversal() {
        assert_eq!(
            coworker_workspace_path("cw-coding").unwrap(),
            "/workspace/cw-coding"
        );
        assert_eq!(
            coworker_workspace_path("CW_General_1").unwrap(),
            "/workspace/cw_general_1"
        );

        for bad in [
            "",
            "   ",
            "..",
            "../etc",
            "cw/sub",
            "cw\\sub",
            "-flag",
            ".hidden",
            "cw;rm -rf /",
            "cw with space",
        ] {
            assert!(
                sanitize_coworker_workspace_id(bad).is_err(),
                "expected rejection for {bad:?}"
            );
        }
    }

    #[test]
    fn parses_docker_inspect_lines_for_running_and_stopped_containers() {
        let running = "9a4f8c1e2b3d|running|Up 14 minutes|ubuntu:24.04\n";
        let (id, state, uptime, img) = parse_container_inspect_line(running).unwrap();
        assert_eq!(id, "9a4f8c1e2b3d");
        assert_eq!(state, VmPowerState::Running);
        assert_eq!(uptime, "Up 14 minutes");
        assert_eq!(img, "ubuntu:24.04");

        let exited = "9a4f8c1e2b3d|exited|Exited (0) 3 minutes ago|alpine:3.20";
        let (_, state2, _, img2) = parse_container_inspect_line(exited).unwrap();
        assert_eq!(state2, VmPowerState::Stopped);
        assert_eq!(img2, "alpine:3.20");

        assert!(parse_container_inspect_line("").is_none());
    }

    #[test]
    fn multiple_coworkers_reuse_same_shared_container_with_isolated_workdirs() {
        let a = build_coworker_exec_args("cw-coding", "pwd").unwrap();
        let b = build_coworker_exec_args("cw-research", "pwd").unwrap();

        // Both target the exact same shared container name, with distinct isolated directories.
        assert_eq!(a[2], "/workspace/cw-coding");
        assert_eq!(b[2], "/workspace/cw-research");
        assert_eq!(a[3], SHARED_VM_CONTAINER_NAME);
        assert_eq!(b[3], SHARED_VM_CONTAINER_NAME);
        assert_eq!(shared_vm_uri().canonical(), SHARED_VM_URI);
    }

    #[test]
    fn builds_local_and_remote_ssh_cli_invocations_and_validates_ssh_host() {
        let local_cfg = SharedVmConfig::default();
        let create_args = build_wake_create_args(Some("/tmp/ws"), SHARED_VM_DEFAULT_IMAGE);
        assert!(create_args.contains(&SHARED_VM_CONTAINER_NAME.to_string()));
        assert!(create_args.contains(&"eigna.shared=true".to_string()));

        let (prog, argv) =
            build_vm_cli_invocation(&local_cfg, Some("/usr/local/bin/docker"), &create_args)
                .unwrap();
        assert_eq!(prog, "/usr/local/bin/docker");
        assert_eq!(argv, create_args);

        let remote_cfg = SharedVmConfig {
            remote_ssh_host: Some("dev@100.64.0.84".into()),
            ..SharedVmConfig::default()
        };
        let exec_args =
            build_coworker_exec_args("cw-coding", "uname -a && ls -la /workspace").unwrap();
        let (ssh_prog, ssh_argv) = build_vm_cli_invocation(&remote_cfg, None, &exec_args).unwrap();
        assert_eq!(ssh_prog, "ssh");
        assert!(ssh_argv.contains(&"dev@100.64.0.84".to_string()));
        let remote_cmd = ssh_argv.last().unwrap();
        assert!(remote_cmd.starts_with("docker exec -w /workspace/cw-coding eigna-bots-shared-vm"));
        assert!(remote_cmd.contains("'uname -a && ls -la /workspace'"));

        assert!(validate_remote_ssh_host("dev@100.64.0.84").is_ok());
        assert!(validate_remote_ssh_host("-oProxyCommand=evil").is_err());
        assert!(validate_remote_ssh_host("host; rm -rf /").is_err());
        assert!(validate_remote_ssh_host("a@b@c").is_err());

        // Truncating across multi-byte UTF-8 boundaries must never panic.
        let utf8_heavy = format!("{}🚀", "á".repeat(5));
        let truncated = truncate_utf8_output(utf8_heavy, 7);
        assert!(truncated.starts_with("ááá\n... (truncated)"));
    }

    #[test]
    fn humanizes_raw_docker_and_orbstack_socket_errors() {
        let raw = "Cannot connect to the Docker daemon at unix:///Users/alice/.orbstack/run/docker.sock. dial unix /Users/alice/.orbstack/run/docker.sock: connect: no such file or directory";
        let clean = humanize_vm_runtime_error(raw);
        assert!(!clean.contains("dial unix"));
        assert!(!clean.contains("docker.sock"));
        assert!(!clean.contains("/Users/"));
        assert!(clean.contains("Local VM runtime is not running"));
    }

    #[test]
    fn injects_user_vault_secrets_into_local_bot_shell_and_docker_exec_keys() {
        let mut secrets = BTreeMap::new();
        secrets.insert("EIGNA_TEST_VAULT_TOKEN".into(), "vault_tok_7719".into());
        secrets.insert("INVALID-KEY$".into(), "ignored".into());

        // Docker exec args carry only validated key names via `-e KEY`, never secret values.
        let args =
            build_coworker_exec_args_with_env("cw-coding", "env", &["EIGNA_TEST_VAULT_TOKEN"])
                .unwrap();
        assert!(args
            .windows(2)
            .any(|w| w == ["-e", "EIGNA_TEST_VAULT_TOKEN"]));
        assert!(!args.iter().any(|a| a.contains("vault_tok_7719")));

        // Local workspace shell execution receives injected env vars directly.
        let tmp =
            std::env::temp_dir().join(format!("eigna-local-vault-env-{}", std::process::id()));
        let _ = fs::create_dir_all(&tmp);
        #[cfg(target_os = "windows")]
        let cmd = "echo %EIGNA_TEST_VAULT_TOKEN%";
        #[cfg(not(target_os = "windows"))]
        let cmd = "printf '%s' \"$EIGNA_TEST_VAULT_TOKEN\"";
        let res = run_shell_in_dir_with_env(&tmp, cmd, &secrets).unwrap();
        assert_eq!(res.exit_code, 0);
        assert_eq!(res.stdout.trim(), "vault_tok_7719");
        let _ = fs::remove_dir_all(&tmp);
    }
}
