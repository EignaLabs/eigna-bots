//! Local ACP v1 JSON-RPC 2.0 server and live GUI bridge (`eigna-bots-desktop --acp`).
//!
//! Exposes standard ACP v1 lifecycle methods (`initialize`, `session/new`, `session/prompt`,
//! `session/cancel`) plus Eigna local inspection & testing extensions (`eigna/status`,
//! `eigna/bots`, `eigna/plugins`, `eigna/canvas`, `eigna/canvas/requestChange`,
//! `eigna/approvals`) over a fail-closed local-only transport:
//! - Unix (macOS/Linux): `~/.eigna-bots/acp.sock` (`0700` dir, `0600` socket)
//! - Windows: `127.0.0.1:<ephemeral>` loopback TCP
//! - Per-session 32-byte random token stored in `~/.eigna-bots/acp.json` (`0600`), cleaned on exit.

use crate::api::{ApprovalItem, ChatMessage, CoWorker};
use crate::bot_spawner::sanitize_assistant_turn_output;
use crate::canvas_artifacts::{build_canvas_change_prompt, extract_chat_artifacts, CanvasArtifact};
use crate::executor::{execute_chat, BotAcpDelegationPolicy, ChatExecutionRequest};
use crate::pq_vault::write_private_file_0600;
use crate::router::{route_turn, RouteRequest};
use crate::state::AppState;
use crate::storage::{default_config_dir, home_dir, load_secrets_from_dir, SecretStore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;

pub const ACP_PROTOCOL_VERSION: u32 = 1;
pub const ACP_TOKEN_HEADER: &str = "X-Eigna-Acp-Token";
pub const DEFAULT_REMOTE_ACP_PORT: u16 = 17945;
pub const JSONRPC_PARSE_ERROR: i64 = -32700;
pub const JSONRPC_INVALID_REQUEST: i64 = -32600;
pub const JSONRPC_METHOD_NOT_FOUND: i64 = -32601;
pub const JSONRPC_INVALID_PARAMS: i64 = -32602;
pub const JSONRPC_INTERNAL_ERROR: i64 = -32603;
pub const JSONRPC_UNAUTHORIZED: i64 = -32001;

pub const EIGNA_INSPECTION_METHODS: &[&str] = &[
    "eigna/status",
    "app.state",
    "eigna/bots",
    "bots.list",
    "bots.messages",
    "chat.send",
    "eigna/plugins",
    "eigna/canvas",
    "eigna/canvas/requestChange",
    "eigna/approvals",
];

/// Returns `true` when `ip` falls inside Tailscale's CGNAT range (`100.64.0.0/10`: `100.64.x.x`..`100.127.x.x`).
pub fn is_tailscale_ipv4(ip: &str) -> bool {
    let mut parts = ip.trim().split('.');
    let Some(a) = parts.next().and_then(|s| s.parse::<u8>().ok()) else {
        return false;
    };
    let Some(b) = parts.next().and_then(|s| s.parse::<u8>().ok()) else {
        return false;
    };
    let Some(_) = parts.next().and_then(|s| s.parse::<u8>().ok()) else {
        return false;
    };
    let Some(_) = parts.next().and_then(|s| s.parse::<u8>().ok()) else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    a == 100 && (64..=127).contains(&b)
}

/// Extracts the first valid Tailscale IPv4 (`100.64.0.0/10`) from raw command output.
pub fn parse_tailscale_ipv4(raw: &str) -> Option<String> {
    raw.split_whitespace()
        .map(str::trim)
        .find(|tok| is_tailscale_ipv4(tok))
        .map(str::to_string)
}

/// Best-effort local Tailscale IPv4 lookup (`tailscale ip -4`). Never panics or blocks on missing CLI.
pub fn detect_tailscale_ipv4() -> Option<String> {
    let candidates = [
        "tailscale",
        "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
        "/usr/local/bin/tailscale",
        "/opt/homebrew/bin/tailscale",
    ];
    for bin in candidates {
        if let Ok(out) = std::process::Command::new(bin).args(["ip", "-4"]).output() {
            if out.status.success() {
                if let Some(ip) = parse_tailscale_ipv4(&String::from_utf8_lossy(&out.stdout)) {
                    return Some(ip);
                }
            }
        }
    }
    None
}

/// Resolves the opt-in Remote Mobile ACP TCP bind address (`EIGNA_ACP_BIND` env override, or
/// `0.0.0.0:17945` when `enabled == true`). Returns `None` when disabled.
pub fn resolve_remote_acp_bind(enabled: bool) -> Option<String> {
    if let Ok(raw) = std::env::var("EIGNA_ACP_BIND") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if enabled {
        Some(format!("0.0.0.0:{DEFAULT_REMOTE_ACP_PORT}"))
    } else {
        None
    }
}

/// Formats the user-facing `host:port` pairing endpoint shown in Desktop Settings for Mobile Tailscale pairing.
pub fn format_mobile_pairing_endpoint(
    bound_addr: &str,
    detected_tailscale_ip: Option<&str>,
) -> String {
    let port = bound_addr
        .rsplit_once(':')
        .map(|(_, p)| p)
        .unwrap_or("17945");
    if let Some(ts_ip) = detected_tailscale_ip.filter(|ip| is_tailscale_ipv4(ip)) {
        return format!("{ts_ip}:{port}");
    }
    bound_addr.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AcpEndpointDescriptor {
    pub transport: String,
    pub endpoint: String,
    pub pid: u32,
    pub version: String,
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AcpSessionRecord {
    pub session_id: String,
    pub cwd: Option<String>,
    pub bot_id: String,
    pub bot_name: String,
    pub model_id: Option<String>,
    pub vm_owner_bot_id: Option<String>,
    pub is_group: bool,
    pub group_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AcpPromptResponse {
    pub raw_reply: String,
    pub thinking: Option<String>,
    pub model_id: Option<String>,
    pub routing_receipt: Option<String>,
    pub engine_label: Option<String>,
    pub pending_approval: Option<ApprovalItem>,
}

/// Pluggable prompt responder so headless ACP runs through the real `route_turn` + `execute_chat`
/// pipeline while unit tests inject deterministic recorded mock responses with zero network calls.
pub trait AcpPromptResponder: Send {
    fn respond(
        &mut self,
        state: &AppState,
        secrets: &SecretStore,
        session: &AcpSessionRecord,
        prompt: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<AcpPromptResponse, String>;
}

pub struct RealHeadlessResponder;

impl AcpPromptResponder for RealHeadlessResponder {
    fn respond(
        &mut self,
        state: &AppState,
        secrets: &SecretStore,
        session: &AcpSessionRecord,
        prompt: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<AcpPromptResponse, String> {
        let bound_account = state
            .coworker_engine_bindings
            .iter()
            .find(|b| b.agent_id == session.bot_id)
            .and_then(|b| {
                state
                    .engine_accounts
                    .iter()
                    .find(|acc| b.engine_account_id.as_deref() == Some(acc.id.as_str()))
            });
        let effective_model_id = session
            .model_id
            .as_deref()
            .or(state.selected_model_id.as_deref());
        let org_slug = state
            .eigna_account
            .as_ref()
            .map(|a| a.org_slug.as_str())
            .filter(|s| !s.trim().is_empty());

        let decision = route_turn(&RouteRequest {
            prompt,
            active_coworker_id: &session.bot_id,
            auto_router_enabled: state.auto_router_enabled,
            eigna_only_mode: state.eigna_only_mode,
            bound_account,
            all_accounts: &state.engine_accounts,
            eigna_api_base: &state.eigna_api_base,
            selected_model_id: effective_model_id,
            org_slug,
            secrets,
            markets_mcp_url: &state.markets_mcp_url,
        });

        let bot = state.coworker_by_id(&decision.effective_coworker_id);
        let system_prompt = bot
            .and_then(|b| b.system_prompt.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                let name = bot.map(|b| b.name.as_str()).unwrap_or("Eigna Bot");
                let role = bot.map(|b| b.role.as_str()).unwrap_or("Assistant");
                format!("You are {name} ({role}). Answer accurately and concisely.")
            });
        let outbound_prompt = if decision.outbound_prompt.trim().is_empty() {
            prompt.to_string()
        } else {
            decision.outbound_prompt.clone()
        };
        let history = vec![ChatMessage {
            id: "acp-user-1".into(),
            role: "user".into(),
            content: outbound_prompt,
            timestamp: "Just now".into(),
            engine_label: None,
            routing_receipt: None,
            reasoning_content: None,
            handoffs: Vec::new(),
            sender_bot_id: None,
            generated_media: None,
            attached_image_paths: Vec::new(),
            reply_to: None,
        }];
        let reasoning_effort = bot.map(|b| b.reasoning_effort).unwrap_or_default();
        let speed_tier = bot.map(|b| b.speed_tier).unwrap_or_default();
        let auto_approve_permissions = bot.map(|b| b.auto_approve_permissions).unwrap_or(true);
        let sandbox_mode = state.coworker_runtime_mode(&decision.effective_coworker_id);
        let req = ChatExecutionRequest {
            target: decision.target,
            system_prompt: Some(system_prompt),
            history,
            cancel,
            eigna_only_mode: state.eigna_only_mode,
            restore_token_map: decision.verdict.token_map,
            routing_receipt: Some(decision.receipt_pill.clone()),
            reasoning_effort,
            speed_tier,
            auto_approve_permissions,
            coworker_id: Some(decision.effective_coworker_id),
            workspace_cwd: session.cwd.clone(),
            plugin_mcp_servers: Vec::new(),
            sandbox_mode,
            cloud_quota: Some(state.cloud_quota.clone()),
            sandbox_endpoint: None,
            cloud_vm_context: None,
            plugin_runtime: None,
            user_vault_secrets: secrets.user_vault_secrets().clone(),
        };

        let res = execute_chat(req)?;
        Ok(AcpPromptResponse {
            raw_reply: res.reply,
            thinking: res.reasoning_content,
            model_id: effective_model_id.map(str::to_string),
            routing_receipt: res.routing_receipt.or(Some(decision.receipt_pill)),
            engine_label: Some(res.engine_label),
            pending_approval: res.pending_approval,
        })
    }
}

/// Resolves the directory used for `acp.sock` and `acp.json`.
///
/// Precedence:
/// 1. `EIGNA_BOTS_ACP_DIR` (explicit override)
/// 2. `<EIGNA_BOTS_STATE_DIR>/acp` (isolates headless tests from a running GUI app)
/// 3. `~/.eigna-bots`
pub fn default_acp_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("EIGNA_BOTS_ACP_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(state_dir) = std::env::var("EIGNA_BOTS_STATE_DIR") {
        let trimmed = state_dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("acp");
        }
    }
    home_dir().join(".eigna-bots")
}

/// Resolves the persisted state directory for headless `--acp` mode (`EIGNA_BOTS_STATE_DIR` or
/// `storage::default_config_dir()`).
pub fn default_acp_state_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("EIGNA_BOTS_STATE_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    default_config_dir()
}

pub fn acp_socket_path(dir: &Path) -> PathBuf {
    dir.join("acp.sock")
}

pub fn acp_descriptor_path(dir: &Path) -> PathBuf {
    dir.join("acp.json")
}

/// Generates a 32-byte cryptographically random hex session token using `aws_lc_rs`.
pub fn generate_session_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    aws_lc_rs::rand::fill(&mut bytes)
        .map_err(|_| "Failed generating random ACP token.".to_string())?;
    let mut hex = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

/// Constant-time byte equality for local session token checks.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    if a_bytes.len() != b_bytes.len() || a_bytes.is_empty() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a_bytes.iter().zip(b_bytes.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn ensure_private_dir_0700(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir)
        .map_err(|err| format!("Failed creating ACP directory {}: {err}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
            .map_err(|err| format!("Failed setting 0700 on {}: {err}", dir.display()))?;
    }
    Ok(())
}

pub fn read_acp_descriptor(dir: &Path) -> Option<AcpEndpointDescriptor> {
    let raw = fs::read_to_string(acp_descriptor_path(dir)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn make_response(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

pub fn make_error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message.into(),
        },
    })
}

pub fn make_notification(method: &str, params: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": method,
        "params": params,
    })
}

pub fn build_initialize_result(live_ui_bridge: bool) -> Value {
    json!({
        "protocolVersion": ACP_PROTOCOL_VERSION,
        "agentInfo": {
            "name": "eigna-bots",
            "version": env!("CARGO_PKG_VERSION"),
            "title": "Eigna Bots",
        },
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {
                "image": false,
                "embeddedContext": true,
            },
            "eigna": {
                "liveUiBridge": live_ui_bridge,
                "subBots": true,
                "canvas": true,
                "candles": true,
                "inspectionMethods": EIGNA_INSPECTION_METHODS,
            },
        },
    })
}

pub fn build_status_value(state: &AppState, live_ui_bridge: bool) -> Value {
    let models: Vec<Value> = state
        .models
        .iter()
        .map(|m| {
            json!({
                "id": m.id,
                "name": m.name,
                "kind": m.kind,
                "readiness": m.readiness.clone().unwrap_or_else(|| m.status.clone()),
            })
        })
        .collect();
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "liveUiBridge": live_ui_bridge,
        "signedIn": state.eigna_account.is_some(),
        "orgId": state.eigna_account.as_ref().map(|a| a.org_id.clone()),
        "orgName": state.eigna_account.as_ref().map(|a| a.org_name.clone()),
        "company": state.company,
        "activeRoute": state.route.label(),
        "activeBotId": state.selected_coworker_id,
        "activeModelId": state.selected_model_id,
        "modelsCount": state.models.len(),
        "models": models,
        "devicesCount": state.workspace_devices.len(),
        "cloudQuota": state.cloud_quota,
    })
}

fn serialize_bot_entry(state: &AppState, cw: &CoWorker) -> Value {
    let vm_owner_bot_id = state.vm_owner_bot_id(&cw.id);
    json!({
        "id": cw.id,
        "name": cw.name,
        "role": cw.role,
        "status": cw.status,
        "isOrchestrator": cw.is_orchestrator,
        "modelId": cw.model_id,
        "parentBotId": cw.parent_bot_id,
        "vmOwnerBotId": vm_owner_bot_id,
        "runtimeMode": cw.runtime_mode,
        "cloudVmState": cw.cloud_vm_state,
    })
}

pub fn build_bots_value(state: &AppState) -> Value {
    let mut top_level_bots = Vec::new();
    let mut sub_bots = Vec::new();
    for cw in &state.coworkers {
        if cw.is_sub_bot() {
            sub_bots.push(serialize_bot_entry(state, cw));
        } else {
            top_level_bots.push(serialize_bot_entry(state, cw));
        }
    }
    let groups: Vec<Value> = state
        .groups
        .iter()
        .map(|g| {
            json!({
                "id": g.id,
                "name": g.name,
                "memberBotIds": g.member_bot_ids,
                "vmCount": 0,
                "vmOwnerBotId": Value::Null,
            })
        })
        .collect();
    json!({
        "topLevelBots": top_level_bots,
        "subBots": sub_bots,
        "groups": groups,
    })
}

pub fn build_bot_messages_value(state: &AppState, params: &Value) -> Value {
    let requested_bot_id = params
        .get("botId")
        .or_else(|| params.get("bot_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(state.selected_coworker_id.as_str());

    let conv = state
        .conversations
        .iter()
        .find(|c| c.coworker_id == requested_bot_id && c.group_id.is_none());

    let messages: Vec<Value> = conv
        .and_then(|c| state.messages_by_conversation.get(&c.id))
        .map(|list| {
            list.iter()
                .rev()
                .take(80)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(|m| {
                    json!({
                        "id": m.id,
                        "role": m.role,
                        "content": m.content,
                        "reasoningContent": m.reasoning_content,
                        "timestamp": m.timestamp,
                        "senderBotId": m.sender_bot_id,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    json!({
        "botId": requested_bot_id,
        "conversationId": conv.map(|c| c.id.clone()),
        "messages": messages,
    })
}

pub fn build_plugins_value(state: &AppState, secrets: &SecretStore) -> Value {
    let mut seen: HashSet<String> = HashSet::new();
    let mut plugins = Vec::new();
    let mut connected_count = 0usize;

    for p in &state.plugins {
        if !seen.insert(p.id.clone()) {
            continue;
        }
        let connected = secrets
            .plugin_secret(&p.id)
            .is_some_and(|rec| rec.has_credentials());
        if connected {
            connected_count += 1;
        }
        plugins.push(json!({
            "id": p.id,
            "name": p.name,
            "category": p.scope,
            "connected": connected,
            "enabled": p.enabled,
        }));
    }
    for app in &state.plugin_directory.apps {
        if !seen.insert(app.slug.clone()) {
            continue;
        }
        let connected = secrets
            .plugin_secret(&app.slug)
            .is_some_and(|rec| rec.has_credentials());
        if connected {
            connected_count += 1;
        }
        let category = app
            .categories
            .first()
            .cloned()
            .unwrap_or_else(|| "general".into());
        plugins.push(json!({
            "id": app.slug,
            "name": app.name,
            "category": category,
            "connected": connected,
            "enabled": app.enabled,
        }));
    }
    for mcp in &state.custom_mcp_plugins {
        if !seen.insert(mcp.slug.clone()) {
            continue;
        }
        let connected = secrets
            .plugin_secret(&mcp.slug)
            .is_some_and(|rec| rec.has_credentials())
            || mcp.enabled;
        if connected {
            connected_count += 1;
        }
        plugins.push(json!({
            "id": mcp.slug,
            "name": mcp.name,
            "category": "mcp",
            "connected": connected,
            "enabled": mcp.enabled,
        }));
    }

    json!({
        "connectedCount": connected_count,
        "plugins": plugins,
    })
}

pub fn build_canvas_value(state: &AppState) -> Value {
    json!({
        "open": state.active_canvas_artifact.is_some(),
        "revision": state.canvas_revision,
        "artifact": state.active_canvas_artifact,
        "selectedCandleIndex": state.canvas_selected_candle,
        "showBidAsk": state.canvas_show_bid_ask,
        "showSpreadGuard": state.canvas_show_spread_guard,
        "showForecast": state.canvas_show_forecast,
    })
}

pub fn build_approvals_value(state: &AppState) -> Value {
    let pending: Vec<Value> = state
        .approvals
        .iter()
        .filter(|a| a.status == "pending")
        .map(|a| {
            json!({
                "id": a.id,
                "coworkerId": a.coworker_id,
                "conversationId": a.conversation_id,
                "title": a.title,
                "detail": a.detail,
                "status": a.status,
            })
        })
        .collect();
    json!({
        "pendingCount": pending.len(),
        "approvals": pending,
    })
}

pub fn resolve_session_new(
    state: &AppState,
    params: &Value,
    next_id: u64,
) -> Result<AcpSessionRecord, String> {
    let cwd = params
        .get("cwd")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let requested_group_id = params
        .get("groupId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let requested_bot_id = params
        .get("botId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let requested_bot_name = params
        .get("botName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let requested_model_id = params
        .get("modelId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let (is_group, group_id, group_member_bot_id) = if let Some(gid) = requested_group_id {
        let group = state
            .groups
            .iter()
            .find(|g| g.id == gid)
            .ok_or_else(|| format!("Group '{gid}' not found."))?;
        (
            true,
            Some(group.id.clone()),
            group.member_bot_ids.first().cloned(),
        )
    } else {
        (false, None, None)
    };

    let bot = if let Some(bid) = requested_bot_id {
        state
            .coworkers
            .iter()
            .find(|c| c.id == bid)
            .ok_or_else(|| format!("Bot '{bid}' not found."))?
    } else if let Some(bname) = requested_bot_name {
        let needle = bname.to_lowercase();
        state
            .coworkers
            .iter()
            .find(|c| c.name.to_lowercase() == needle)
            .or_else(|| {
                state
                    .coworkers
                    .iter()
                    .find(|c| c.name.to_lowercase().contains(&needle))
            })
            .ok_or_else(|| format!("Bot named '{bname}' not found."))?
    } else if let Some(member_id) = group_member_bot_id.as_deref() {
        state
            .coworkers
            .iter()
            .find(|c| c.id == member_id)
            .or_else(|| state.coworkers.first())
            .ok_or_else(|| "No Bots available in workspace.".to_string())?
    } else {
        state
            .coworkers
            .iter()
            .find(|c| c.id == state.selected_coworker_id)
            .or_else(|| state.coworkers.iter().find(|c| c.is_orchestrator))
            .or_else(|| state.coworkers.iter().find(|c| !c.is_sub_bot()))
            .or_else(|| state.coworkers.first())
            .ok_or_else(|| "No Bots available in workspace.".to_string())?
    };

    let model_id = requested_model_id
        .or_else(|| bot.model_id.clone())
        .or_else(|| state.selected_model_id.clone())
        .or_else(|| state.models.first().map(|m| m.id.clone()));

    let vm_owner_bot_id = if is_group {
        None
    } else {
        Some(state.vm_owner_bot_id(&bot.id))
    };

    Ok(AcpSessionRecord {
        session_id: format!("acp-sess-{next_id}"),
        cwd,
        bot_id: bot.id.clone(),
        bot_name: bot.name.clone(),
        model_id,
        vm_owner_bot_id,
        is_group,
        group_id,
    })
}

pub fn extract_prompt_text(params: &Value) -> Option<String> {
    if let Some(arr) = params.get("prompt").and_then(Value::as_array) {
        let mut parts = Vec::new();
        for item in arr {
            let kind = item.get("type").and_then(Value::as_str).unwrap_or("text");
            if kind == "text" {
                if let Some(t) = item.get("text").and_then(Value::as_str) {
                    let trimmed = t.trim();
                    if !trimmed.is_empty() {
                        parts.push(trimmed.to_string());
                    }
                }
            }
        }
        if !parts.is_empty() {
            return Some(parts.join("\n"));
        }
    }
    if let Some(s) = params.get("prompt").and_then(Value::as_str) {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    params
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn extract_auth_token(params: &Value) -> Option<&str> {
    params
        .get("authToken")
        .and_then(Value::as_str)
        .or_else(|| {
            params
                .get("_meta")
                .and_then(|m| m.get("authToken"))
                .and_then(Value::as_str)
        })
        .or_else(|| {
            params
                .get("headers")
                .and_then(|h| h.get(ACP_TOKEN_HEADER))
                .and_then(Value::as_str)
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub fn collect_canvas_artifacts_json(content: &str) -> Vec<CanvasArtifact> {
    let extracted = extract_chat_artifacts(content);
    let mut out: Vec<CanvasArtifact> = extracted
        .candles
        .into_iter()
        .map(CanvasArtifact::Candles)
        .collect();
    out.extend(extracted.documents);
    out
}

pub fn build_prompt_notifications(
    session_id: &str,
    thinking: Option<&str>,
    reply: &str,
    spawned_sub_bots: &[Value],
    canvas_artifacts: &[CanvasArtifact],
) -> Vec<Value> {
    let mut out = Vec::new();
    if let Some(thought) = thinking.map(str::trim).filter(|s| !s.is_empty()) {
        out.push(make_notification(
            "session/update",
            json!({
                "sessionId": session_id,
                "update": {
                    "sessionUpdate": "agent_thought_chunk",
                    "content": { "type": "text", "text": thought },
                },
            }),
        ));
    }
    if !reply.trim().is_empty() {
        out.push(make_notification(
            "session/update",
            json!({
                "sessionId": session_id,
                "update": {
                    "sessionUpdate": "agent_message_chunk",
                    "content": { "type": "text", "text": reply },
                },
            }),
        ));
    }
    for sub in spawned_sub_bots {
        out.push(make_notification(
            "session/update",
            json!({
                "sessionId": session_id,
                "update": {
                    "sessionUpdate": "sub_bot_spawned",
                    "subBot": sub,
                },
            }),
        ));
    }
    for art in canvas_artifacts {
        out.push(make_notification(
            "session/update",
            json!({
                "sessionId": session_id,
                "update": {
                    "sessionUpdate": "canvas_artifact",
                    "artifact": art,
                },
            }),
        ));
    }
    out
}

/// Pure, testable JSON-RPC 2.0 ACP v1 server handler used directly in headless `--acp` mode
/// and in unit tests.
pub struct AcpServerHandler {
    pub state: AppState,
    pub secrets: SecretStore,
    pub live_ui_bridge: bool,
    pub expected_token: Option<String>,
    pub authenticated: bool,
    pub sessions: HashMap<String, AcpSessionRecord>,
    next_session_seq: u64,
    active_cancel: Option<Arc<AtomicBool>>,
    responder: Box<dyn AcpPromptResponder>,
}

impl AcpServerHandler {
    pub fn new(state: AppState, secrets: SecretStore, live_ui_bridge: bool) -> Self {
        Self {
            state,
            secrets,
            live_ui_bridge,
            expected_token: None,
            authenticated: true,
            sessions: HashMap::new(),
            next_session_seq: 1,
            active_cancel: None,
            responder: Box::new(RealHeadlessResponder),
        }
    }

    pub fn with_responder(mut self, responder: Box<dyn AcpPromptResponder>) -> Self {
        self.responder = responder;
        self
    }

    pub fn with_required_token(mut self, token: String) -> Self {
        self.expected_token = Some(token);
        self.authenticated = false;
        self
    }

    pub fn authenticate_header_token(&mut self, token: &str) -> bool {
        let Some(expected) = self.expected_token.as_deref() else {
            self.authenticated = true;
            return true;
        };
        if constant_time_eq(expected, token.trim()) {
            self.authenticated = true;
            true
        } else {
            false
        }
    }

    fn verify_auth(&mut self, params: &Value) -> bool {
        let Some(expected) = self.expected_token.as_deref() else {
            return true;
        };
        if self.authenticated {
            return true;
        }
        if let Some(provided) = extract_auth_token(params) {
            if constant_time_eq(expected, provided) {
                self.authenticated = true;
                return true;
            }
        }
        false
    }

    /// Processes a single JSON-RPC 2.0 request line, returning `(notifications, response)`.
    pub fn handle_line(&mut self, line: &str) -> (Vec<Value>, Option<Value>) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return (Vec::new(), None);
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(err) => {
                return (
                    Vec::new(),
                    Some(make_error(
                        Value::Null,
                        JSONRPC_PARSE_ERROR,
                        format!("Invalid JSON-RPC payload: {err}"),
                    )),
                );
            }
        };
        let (notifs, resp) = self.handle_request(&req);
        (notifs, Some(resp))
    }

    /// Processes a parsed JSON-RPC 2.0 request object, returning `(notifications, response)`.
    pub fn handle_request(&mut self, req: &Value) -> (Vec<Value>, Value) {
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let Some(method) = req.get("method").and_then(Value::as_str) else {
            return (
                Vec::new(),
                make_error(id, JSONRPC_INVALID_REQUEST, "Missing JSON-RPC method."),
            );
        };
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        if !self.verify_auth(&params) {
            return (
                Vec::new(),
                make_error(
                    id,
                    JSONRPC_UNAUTHORIZED,
                    "Unauthorized: missing or invalid local ACP session token.",
                ),
            );
        }

        match method {
            "initialize" => (
                Vec::new(),
                make_response(id, build_initialize_result(self.live_ui_bridge)),
            ),
            "session/new" => {
                let seq = self.next_session_seq;
                self.next_session_seq = self.next_session_seq.saturating_add(1);
                match resolve_session_new(&self.state, &params, seq) {
                    Ok(rec) => {
                        let val = serde_json::to_value(&rec).unwrap_or_else(|_| json!({}));
                        self.sessions.insert(rec.session_id.clone(), rec);
                        (Vec::new(), make_response(id, val))
                    }
                    Err(err) => (Vec::new(), make_error(id, JSONRPC_INVALID_PARAMS, err)),
                }
            }
            "session/prompt" | "chat.send" => self.handle_session_prompt(id, &params),
            "session/cancel" => {
                if let Some(flag) = self.active_cancel.take() {
                    flag.store(true, Ordering::Relaxed);
                }
                (Vec::new(), make_response(id, json!({ "cancelled": true })))
            }
            "eigna/status" | "app.state" => (
                Vec::new(),
                make_response(id, build_status_value(&self.state, self.live_ui_bridge)),
            ),
            "eigna/bots" | "bots.list" => {
                (Vec::new(), make_response(id, build_bots_value(&self.state)))
            }
            "bots.messages" => (
                Vec::new(),
                make_response(id, build_bot_messages_value(&self.state, &params)),
            ),
            "eigna/plugins" => (
                Vec::new(),
                make_response(id, build_plugins_value(&self.state, &self.secrets)),
            ),
            "eigna/canvas" => (
                Vec::new(),
                make_response(id, build_canvas_value(&self.state)),
            ),
            "eigna/canvas/requestChange" => self.handle_canvas_request_change(id, &params),
            "eigna/approvals" => (
                Vec::new(),
                make_response(id, build_approvals_value(&self.state)),
            ),
            other => (
                Vec::new(),
                make_error(
                    id,
                    JSONRPC_METHOD_NOT_FOUND,
                    format!("Method not found: {other}"),
                ),
            ),
        }
    }

    fn resolve_or_create_session(&mut self, params: &Value) -> Result<AcpSessionRecord, String> {
        if let Some(sid) = params
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return self
                .sessions
                .get(sid)
                .cloned()
                .ok_or_else(|| format!("Unknown sessionId '{sid}'."));
        }
        let seq = self.next_session_seq;
        self.next_session_seq = self.next_session_seq.saturating_add(1);
        let rec = resolve_session_new(&self.state, params, seq)?;
        self.sessions.insert(rec.session_id.clone(), rec.clone());
        Ok(rec)
    }

    fn handle_session_prompt(&mut self, id: Value, params: &Value) -> (Vec<Value>, Value) {
        let Some(prompt_text) = extract_prompt_text(params) else {
            return (
                Vec::new(),
                make_error(
                    id,
                    JSONRPC_INVALID_PARAMS,
                    "session/prompt requires non-empty prompt text.",
                ),
            );
        };
        let session = match self.resolve_or_create_session(params) {
            Ok(s) => s,
            Err(err) => return (Vec::new(), make_error(id, JSONRPC_INVALID_PARAMS, err)),
        };
        self.execute_prompt_for_session(id, &session, &prompt_text, None)
    }

    fn handle_canvas_request_change(&mut self, id: Value, params: &Value) -> (Vec<Value>, Value) {
        let Some(instruction) = params
            .get("instruction")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return (
                Vec::new(),
                make_error(
                    id,
                    JSONRPC_INVALID_PARAMS,
                    "eigna/canvas/requestChange requires a non-empty instruction.",
                ),
            );
        };
        let Some(artifact) = self.state.active_canvas_artifact.clone() else {
            return (
                Vec::new(),
                make_error(
                    id,
                    JSONRPC_INVALID_PARAMS,
                    "No active Canvas artifact is open.",
                ),
            );
        };
        if let Some(idx) = params.get("selectedCandleIndex").and_then(Value::as_u64) {
            self.state.canvas_selected_candle = Some(idx as usize);
        }
        let built_prompt = build_canvas_change_prompt(
            &artifact,
            self.state.canvas_selected_candle,
            self.state.canvas_selected_line,
            self.state.canvas_show_bid_ask,
            self.state.canvas_show_spread_guard,
            self.state.canvas_show_forecast,
            instruction,
        );
        let session = match self.resolve_or_create_session(params) {
            Ok(s) => s,
            Err(err) => return (Vec::new(), make_error(id, JSONRPC_INVALID_PARAMS, err)),
        };
        self.execute_prompt_for_session(id, &session, &built_prompt, Some(built_prompt.clone()))
    }

    fn execute_prompt_for_session(
        &mut self,
        id: Value,
        session: &AcpSessionRecord,
        prompt_text: &str,
        canvas_prompt_echo: Option<String>,
    ) -> (Vec<Value>, Value) {
        let conv_id = if let Some(gid) = session.group_id.as_deref() {
            self.state
                .open_bot_group(gid)
                .unwrap_or_else(|| self.state.open_bot_workspace(&session.bot_id))
        } else {
            self.state.open_bot_workspace(&session.bot_id)
        };
        if let Some(mid) = session.model_id.clone() {
            self.state.select_model(Some(mid));
        }

        let user_msg_num = self.state.messages_for(&conv_id).len() + 1;
        self.state.push_message(
            &conv_id,
            ChatMessage {
                id: format!("acp-u-{user_msg_num}"),
                role: "user".into(),
                content: prompt_text.to_string(),
                timestamp: "Just now".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        );

        let cancel = Arc::new(AtomicBool::new(false));
        self.active_cancel = Some(Arc::clone(&cancel));
        let outcome =
            self.responder
                .respond(&self.state, &self.secrets, session, prompt_text, cancel);
        self.active_cancel = None;

        let resp = match outcome {
            Ok(r) => r,
            Err(err) => return (Vec::new(), make_error(id, JSONRPC_INTERNAL_ERROR, err)),
        };

        if let Some(mut approval) = resp.pending_approval {
            approval.conversation_id = Some(conv_id.clone());
            self.state.approvals.insert(0, approval);
        }

        let (clean_reply, clean_thinking) =
            sanitize_assistant_turn_output(&resp.raw_reply, resp.thinking);
        let canvas_artifacts = collect_canvas_artifacts_json(&clean_reply);
        if let Some(primary) = extract_chat_artifacts(&clean_reply).primary_artifact() {
            self.state.active_canvas_artifact = Some(primary);
            self.state.canvas_revision = self.state.canvas_revision.saturating_add(1).max(1);
        }

        let asst_msg_num = self.state.messages_for(&conv_id).len() + 1;
        self.state.push_message(
            &conv_id,
            ChatMessage {
                id: format!("acp-a-{asst_msg_num}"),
                role: "assistant".into(),
                content: clean_reply.clone(),
                timestamp: "Just now".into(),
                engine_label: resp.engine_label.clone(),
                routing_receipt: resp.routing_receipt.clone(),
                reasoning_content: clean_thinking.clone(),
                handoffs: Vec::new(),
                sender_bot_id: Some(session.bot_id.clone()),
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        );

        let before_sub_ids: HashSet<String> = self
            .state
            .coworkers
            .iter()
            .filter(|c| c.is_sub_bot())
            .map(|c| c.id.clone())
            .collect();
        let root_policy = BotAcpDelegationPolicy::root(&session.bot_id);
        let (_events, _delegations) = self.state.process_bot_response_directives_with_delegations(
            &session.bot_id,
            &conv_id,
            &resp.raw_reply,
            &root_policy,
        );

        let spawned_sub_bots: Vec<Value> = self
            .state
            .coworkers
            .iter()
            .filter(|c| c.is_sub_bot() && !before_sub_ids.contains(&c.id))
            .map(|c| serialize_bot_entry(&self.state, c))
            .collect();
        let all_sub_bots: Vec<Value> = self
            .state
            .coworkers
            .iter()
            .filter(|c| c.is_sub_bot())
            .map(|c| serialize_bot_entry(&self.state, c))
            .collect();
        let pending_approvals: Vec<Value> = self
            .state
            .approvals
            .iter()
            .filter(|a| a.status == "pending")
            .map(|a| {
                json!({
                    "id": a.id,
                    "coworkerId": a.coworker_id,
                    "title": a.title,
                    "detail": a.detail,
                    "status": a.status,
                })
            })
            .collect();

        let notifications = build_prompt_notifications(
            &session.session_id,
            clean_thinking.as_deref(),
            &clean_reply,
            &spawned_sub_bots,
            &canvas_artifacts,
        );

        let mut result = json!({
            "stopReason": "end_turn",
            "sessionId": session.session_id,
            "reply": clean_reply,
            "thinking": clean_thinking,
            "modelId": resp.model_id.or_else(|| session.model_id.clone()),
            "routingReceipt": resp.routing_receipt,
            "subBots": all_sub_bots,
            "canvasArtifacts": canvas_artifacts,
            "pendingApprovals": pending_approvals,
        });
        if let Some(prompt_echo) = canvas_prompt_echo {
            if let Some(obj) = result.as_object_mut() {
                obj.insert("prompt".into(), Value::String(prompt_echo));
            }
        }

        (notifications, make_response(id, result))
    }
}

/// Bridge message dispatched from the local ACP socket listener into the live `EignaBotsShell`.
pub struct LiveAcpBridgeRequest {
    pub id: Value,
    pub method: String,
    pub params: Value,
    pub event_tx: mpsc::Sender<LiveAcpBridgeEvent>,
}

pub enum LiveAcpBridgeEvent {
    Notification(Value),
    Response(Value),
}

/// Opt-in TCP listener for Herdr-style Mobile remote access over Tailscale/LAN.
/// Always enforces the per-session 256-bit random ACP bearer token on every TCP connection.
pub struct RemoteAcpTcpListener {
    bound_addr: String,
    shutdown: Arc<AtomicBool>,
}

impl RemoteAcpTcpListener {
    pub fn bound_addr(&self) -> &str {
        &self.bound_addr
    }

    pub fn start(
        bind_addr: &str,
        token: String,
        request_tx: mpsc::Sender<LiveAcpBridgeRequest>,
    ) -> Result<Self, String> {
        use std::net::TcpListener;

        let listener = TcpListener::bind(bind_addr)
            .or_else(|_| TcpListener::bind("0.0.0.0:0"))
            .map_err(|err| {
                format!("Failed binding remote mobile ACP TCP listener ({bind_addr}): {err}")
            })?;
        let local_addr = listener
            .local_addr()
            .map_err(|err| format!("Failed reading remote mobile ACP TCP address: {err}"))?;
        let _ = listener.set_nonblocking(true);

        let shutdown = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&shutdown);
        thread::Builder::new()
            .name("eigna-acp-remote-tcp".into())
            .spawn(move || {
                while !stop_flag.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _addr)) => {
                            let _ = stream.set_nonblocking(false);
                            let tx = request_tx.clone();
                            let tok = token.clone();
                            let _ = thread::Builder::new()
                                .name("eigna-acp-remote-conn".into())
                                .spawn(move || handle_bridge_stream(stream, tok, tx));
                        }
                        Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(std::time::Duration::from_millis(25));
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|err| format!("Failed spawning remote mobile ACP thread: {err}"))?;

        Ok(Self {
            bound_addr: local_addr.to_string(),
            shutdown,
        })
    }
}

impl Drop for RemoteAcpTcpListener {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}

/// Background local-only socket/loopback listener owned by `EignaBotsShell` with RAII cleanup.
pub struct LocalAcpListener {
    dir: PathBuf,
    descriptor: AcpEndpointDescriptor,
    shutdown: Arc<AtomicBool>,
}

impl LocalAcpListener {
    pub fn descriptor(&self) -> &AcpEndpointDescriptor {
        &self.descriptor
    }

    pub fn start_in(
        dir: PathBuf,
        request_tx: mpsc::Sender<LiveAcpBridgeRequest>,
    ) -> Result<Self, String> {
        ensure_private_dir_0700(&dir)?;
        let token = generate_session_token()?;
        let shutdown = Arc::new(AtomicBool::new(false));
        let descriptor = Self::spawn_listener(&dir, token, Arc::clone(&shutdown), request_tx)?;
        let desc_bytes = serde_json::to_vec_pretty(&descriptor)
            .map_err(|err| format!("Failed serializing ACP descriptor: {err}"))?;
        write_private_file_0600(&dir, &acp_descriptor_path(&dir), &desc_bytes)?;
        Ok(Self {
            dir,
            descriptor,
            shutdown,
        })
    }

    #[cfg(unix)]
    fn spawn_listener(
        dir: &Path,
        token: String,
        shutdown: Arc<AtomicBool>,
        request_tx: mpsc::Sender<LiveAcpBridgeRequest>,
    ) -> Result<AcpEndpointDescriptor, String> {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::net::{UnixListener, UnixStream};

        let sock_path = acp_socket_path(dir);
        if sock_path.exists() {
            // Only remove stale socket files if no live listener is accepting connections.
            if UnixStream::connect(&sock_path).is_ok() {
                return Err(format!(
                    "Another Eigna Bots ACP listener is already active at {}.",
                    sock_path.display()
                ));
            }
            let _ = fs::remove_file(&sock_path);
        }

        let listener = UnixListener::bind(&sock_path).map_err(|err| {
            format!(
                "Failed binding local ACP socket {}: {err}",
                sock_path.display()
            )
        })?;
        fs::set_permissions(&sock_path, fs::Permissions::from_mode(0o600))
            .map_err(|err| format!("Failed setting 0600 on {}: {err}", sock_path.display()))?;
        let _ = listener.set_nonblocking(true);

        let descriptor = AcpEndpointDescriptor {
            transport: "unix".into(),
            endpoint: sock_path.to_string_lossy().to_string(),
            pid: std::process::id(),
            version: env!("CARGO_PKG_VERSION").into(),
            token: token.clone(),
        };

        thread::Builder::new()
            .name("eigna-acp-socket".into())
            .spawn(move || {
                while !shutdown.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _addr)) => {
                            let _ = stream.set_nonblocking(false);
                            let tx = request_tx.clone();
                            let tok = token.clone();
                            let _ = thread::Builder::new()
                                .name("eigna-acp-conn".into())
                                .spawn(move || handle_bridge_stream(stream, tok, tx));
                        }
                        Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(std::time::Duration::from_millis(25));
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|err| format!("Failed spawning ACP socket thread: {err}"))?;

        Ok(descriptor)
    }

    #[cfg(not(unix))]
    fn spawn_listener(
        _dir: &Path,
        token: String,
        shutdown: Arc<AtomicBool>,
        request_tx: mpsc::Sender<LiveAcpBridgeRequest>,
    ) -> Result<AcpEndpointDescriptor, String> {
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|err| format!("Failed binding local loopback ACP listener: {err}"))?;
        let addr = listener
            .local_addr()
            .map_err(|err| format!("Failed reading local loopback ACP address: {err}"))?;
        let _ = listener.set_nonblocking(true);

        let descriptor = AcpEndpointDescriptor {
            transport: "tcp".into(),
            endpoint: addr.to_string(),
            pid: std::process::id(),
            version: env!("CARGO_PKG_VERSION").into(),
            token: token.clone(),
        };

        thread::Builder::new()
            .name("eigna-acp-loopback".into())
            .spawn(move || {
                while !shutdown.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _addr)) => {
                            let _ = stream.set_nonblocking(false);
                            let tx = request_tx.clone();
                            let tok = token.clone();
                            let _ = thread::Builder::new()
                                .name("eigna-acp-conn".into())
                                .spawn(move || handle_bridge_stream(stream, tok, tx));
                        }
                        Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(std::time::Duration::from_millis(25));
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|err| format!("Failed spawning ACP loopback thread: {err}"))?;

        Ok(descriptor)
    }
}

impl Drop for LocalAcpListener {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        // Only remove files if this instance still owns the descriptor token.
        let owns_descriptor = read_acp_descriptor(&self.dir)
            .is_some_and(|d| constant_time_eq(&d.token, &self.descriptor.token));
        if owns_descriptor {
            let _ = fs::remove_file(acp_descriptor_path(&self.dir));
            #[cfg(unix)]
            let _ = fs::remove_file(acp_socket_path(&self.dir));
        }
    }
}

fn write_json_line<W: Write>(writer: &mut W, val: &Value) -> io::Result<()> {
    let encoded = serde_json::to_string(val).unwrap_or_else(|_| "{}".into());
    writer.write_all(encoded.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()
}

fn handle_bridge_stream<S>(
    mut stream: S,
    expected_token: String,
    request_tx: mpsc::Sender<LiveAcpBridgeRequest>,
) where
    S: io::Read + Write,
{
    let mut authenticated = false;
    let mut buf = Vec::with_capacity(4096);
    let mut byte = [0u8; 1];

    loop {
        buf.clear();
        loop {
            match stream.read(&mut byte) {
                Ok(0) => return,
                Ok(_) => {
                    if byte[0] == b'\n' {
                        break;
                    }
                    if buf.len() < 4 * 1024 * 1024 {
                        buf.push(byte[0]);
                    }
                }
                Err(_) => return,
            }
        }
        let line = String::from_utf8_lossy(&buf);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(raw_tok) = trimmed.strip_prefix(&format!("{ACP_TOKEN_HEADER}:")) {
            if constant_time_eq(&expected_token, raw_tok.trim()) {
                authenticated = true;
            }
            continue;
        }

        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(err) => {
                let _ = write_json_line(
                    &mut stream,
                    &make_error(
                        Value::Null,
                        JSONRPC_PARSE_ERROR,
                        format!("Invalid JSON-RPC payload: {err}"),
                    ),
                );
                continue;
            }
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let Some(method) = req.get("method").and_then(Value::as_str) else {
            let _ = write_json_line(
                &mut stream,
                &make_error(id, JSONRPC_INVALID_REQUEST, "Missing JSON-RPC method."),
            );
            continue;
        };
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        if !authenticated {
            if let Some(provided) = extract_auth_token(&params) {
                if constant_time_eq(&expected_token, provided) {
                    authenticated = true;
                }
            }
        }
        if !authenticated {
            let _ = write_json_line(
                &mut stream,
                &make_error(
                    id,
                    JSONRPC_UNAUTHORIZED,
                    "Unauthorized: missing or invalid local ACP session token.",
                ),
            );
            continue;
        }

        let (event_tx, event_rx) = mpsc::channel();
        if request_tx
            .send(LiveAcpBridgeRequest {
                id: id.clone(),
                method: method.to_string(),
                params,
                event_tx,
            })
            .is_err()
        {
            let _ = write_json_line(
                &mut stream,
                &make_error(id, JSONRPC_INTERNAL_ERROR, "Eigna Bots UI bridge closed."),
            );
            return;
        }

        for ev in event_rx {
            match ev {
                LiveAcpBridgeEvent::Notification(notif) => {
                    if write_json_line(&mut stream, &notif).is_err() {
                        return;
                    }
                }
                LiveAcpBridgeEvent::Response(resp) => {
                    if write_json_line(&mut stream, &resp).is_err() {
                        return;
                    }
                    break;
                }
            }
        }
    }
}

/// Entrypoint for `eigna-bots-desktop --acp`.
///
/// 1. If a live `Eigna Bots` GUI instance is listening on the local ACP socket/loopback endpoint,
///    transparently bridges `stdin/stdout` to the live app with automatic `0600` token auth.
/// 2. Otherwise runs the ACP v1 JSON-RPC 2.0 server in headless local mode directly against the
///    user's persisted state and encrypted secrets.
pub fn run_stdio_acp() -> Result<(), String> {
    let acp_dir = default_acp_dir();
    if let Some(desc) = read_acp_descriptor(&acp_dir) {
        if try_bridge_stdio_to_live(&desc)? {
            return Ok(());
        }
    }

    let state_dir = default_acp_state_dir();
    let mut state = AppState::load_or_bootstrap_from(&state_dir);
    let secrets = load_secrets_from_dir(&state_dir);
    state.reconcile_plugins_with_secrets(&secrets);
    let mut handler = AcpServerHandler::new(state, secrets, false);

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for line_res in BufReader::new(stdin.lock()).lines() {
        let line = line_res.map_err(|err| format!("Failed reading ACP stdin: {err}"))?;
        let (notifs, maybe_resp) = handler.handle_line(&line);
        for notif in notifs {
            write_json_line(&mut out, &notif)
                .map_err(|err| format!("Failed writing ACP notification: {err}"))?;
        }
        if let Some(resp) = maybe_resp {
            write_json_line(&mut out, &resp)
                .map_err(|err| format!("Failed writing ACP response: {err}"))?;
        }
    }
    Ok(())
}

fn try_bridge_stdio_to_live(desc: &AcpEndpointDescriptor) -> Result<bool, String> {
    #[cfg(unix)]
    if desc.transport == "unix" {
        use std::os::unix::net::UnixStream;
        let Ok(stream) = UnixStream::connect(&desc.endpoint) else {
            return Ok(false);
        };
        let reader_stream = stream
            .try_clone()
            .map_err(|err| format!("Failed cloning ACP unix stream: {err}"))?;
        bridge_duplex(reader_stream, stream, &desc.token)?;
        return Ok(true);
    }

    if desc.transport == "tcp" {
        use std::net::TcpStream;
        // Fail-closed: only ever bridge to loopback addresses.
        if !desc.endpoint.starts_with("127.0.0.1:") && !desc.endpoint.starts_with("[::1]:") {
            return Ok(false);
        }
        let Ok(stream) = TcpStream::connect(&desc.endpoint) else {
            return Ok(false);
        };
        let reader_stream = stream
            .try_clone()
            .map_err(|err| format!("Failed cloning ACP loopback stream: {err}"))?;
        bridge_duplex(reader_stream, stream, &desc.token)?;
        return Ok(true);
    }

    Ok(false)
}

fn bridge_duplex<R, W>(reader: R, mut writer: W, token: &str) -> Result<(), String>
where
    R: io::Read + Send + 'static,
    W: Write,
{
    writer
        .write_all(format!("{ACP_TOKEN_HEADER}: {token}\n").as_bytes())
        .and_then(|_| writer.flush())
        .map_err(|err| format!("Failed authenticating to live Eigna Bots ACP socket: {err}"))?;

    let out_thread = thread::Builder::new()
        .name("eigna-acp-bridge-out".into())
        .spawn(move || {
            let stdout = io::stdout();
            let mut out = io::BufWriter::new(stdout.lock());
            for line in BufReader::new(reader).lines().map_while(Result::ok) {
                if out.write_all(line.as_bytes()).is_err()
                    || out.write_all(b"\n").is_err()
                    || out.flush().is_err()
                {
                    break;
                }
            }
        })
        .map_err(|err| format!("Failed spawning ACP stdout bridge: {err}"))?;

    let stdin = io::stdin();
    for line in BufReader::new(stdin.lock()).lines().map_while(Result::ok) {
        if writer.write_all(line.as_bytes()).is_err()
            || writer.write_all(b"\n").is_err()
            || writer.flush().is_err()
        {
            break;
        }
    }
    drop(writer);
    let _ = out_thread.join();
    Ok(())
}

/// Session registry shared by the live `EignaBotsShell` bridge.
pub struct LiveAcpBridgeState {
    pub sessions: HashMap<String, AcpSessionRecord>,
    next_session_seq: AtomicU64,
}

impl Default for LiveAcpBridgeState {
    fn default() -> Self {
        Self {
            sessions: HashMap::new(),
            next_session_seq: AtomicU64::new(1),
        }
    }
}

impl LiveAcpBridgeState {
    pub fn next_seq(&self) -> u64 {
        self.next_session_seq.fetch_add(1, Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{BotGroup, CoWorker, ModelItem, PluginItem};
    use crate::storage::PluginSecretRecord;
    use std::sync::Mutex;

    struct MockPromptResponder {
        response: AcpPromptResponse,
        seen_prompts: Arc<Mutex<Vec<String>>>,
    }

    impl AcpPromptResponder for MockPromptResponder {
        fn respond(
            &mut self,
            _state: &AppState,
            _secrets: &SecretStore,
            _session: &AcpSessionRecord,
            prompt: &str,
            _cancel: Arc<AtomicBool>,
        ) -> Result<AcpPromptResponse, String> {
            self.seen_prompts.lock().unwrap().push(prompt.to_string());
            Ok(self.response.clone())
        }
    }

    fn sample_state_and_secrets() -> (AppState, SecretStore) {
        let mut state = AppState::bootstrap();
        state.company = "Edel Desk".into();
        state.models = vec![ModelItem {
            id: "eigna-markets-v1".into(),
            name: "Edel Markets Specialist".into(),
            kind: "finance".into(),
            status: "ready".into(),
            version: "v1".into(),
            auto_learning_units: 12,
            auto_learning_target: 100,
            tier: crate::api::EignaModelTier::Company,
            business: Some("Edel Desk".into()),
            variant: None,
            pack_kind: None,
            readiness: Some("ready".into()),
            missing: Vec::new(),
            serving_state: Some("warm".into()),
            protocol_uri: None,
            capabilities: None,
            hardware: None,
            base_models: Vec::new(),
        }];
        state.selected_model_id = Some("eigna-markets-v1".into());

        let parent_id = state
            .coworkers
            .first()
            .map(|c| c.id.clone())
            .unwrap_or_else(|| "cw-orchestrator".into());
        if let Some(first) = state.coworkers.first_mut() {
            first.is_orchestrator = true;
        }
        state.selected_coworker_id = parent_id.clone();

        state.coworkers.push(CoWorker {
            id: "cw-sub-risk".into(),
            name: "Risk Watcher".into(),
            role: "Sub-Bot Risk Analyst".into(),
            status: "working".into(),
            responsibilities: vec!["Monitor spread guard".into()],
            ownerless: false,
            outfit_id: None,
            custom_avatar_b64: None,
            system_prompt: Some("Watch spread guard.".into()),
            model_id: Some("eigna-markets-v1".into()),
            harness_id: None,
            reasoning_effort: Default::default(),
            speed_tier: Default::default(),
            runtime_mode: Default::default(),
            cloud_vm_state: Default::default(),
            host_device_id: None,
            is_orchestrator: false,
            pinned: false,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: Some(parent_id.clone()),
        });

        state.groups.push(BotGroup {
            id: "grp-desk".into(),
            name: "Desk Room".into(),
            member_bot_ids: vec![parent_id],
            pinned: true,
            created_at: "2026-12-10T00:00:00Z".into(),
            active_conversation_id: None,
        });

        state.plugins.push(PluginItem {
            id: "edel-markets".into(),
            name: "Edel Markets".into(),
            description: "Orderbook & candles".into(),
            enabled: true,
            scope: "finance".into(),
        });

        state.approvals.push(ApprovalItem {
            id: "appr-1".into(),
            coworker_id: state.selected_coworker_id.clone(),
            conversation_id: None,
            title: "Submit limit quote".into(),
            detail: "Requires explicit confirmation".into(),
            status: "pending".into(),
        });

        let mut secrets = SecretStore::default();
        secrets.set_plugin_secret(
            "edel-markets",
            PluginSecretRecord {
                api_token: Some("tok-recorded-mock".into()),
                ..Default::default()
            },
        );
        (state, secrets)
    }

    #[test]
    fn initialize_returns_acp_v1_and_eigna_capabilities() {
        let (state, secrets) = sample_state_and_secrets();
        let mut handler = AcpServerHandler::new(state, secrets, true);
        let (notifs, resp) = handler.handle_request(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        }));
        assert!(notifs.is_empty());
        assert_eq!(resp["result"]["protocolVersion"], 1);
        assert_eq!(resp["result"]["agentInfo"]["name"], "eigna-bots");
        assert_eq!(
            resp["result"]["agentInfo"]["version"],
            env!("CARGO_PKG_VERSION")
        );
        assert_eq!(
            resp["result"]["agentCapabilities"]["eigna"]["liveUiBridge"],
            true
        );
        assert_eq!(
            resp["result"]["agentCapabilities"]["eigna"]["candles"],
            true
        );
    }

    #[test]
    fn session_new_resolves_default_bot_id_bot_name_model_and_group() {
        let (state, secrets) = sample_state_and_secrets();
        let parent_id = state.selected_coworker_id.clone();
        let parent_name = state.coworker_by_id(&parent_id).unwrap().name.clone();
        let mut handler = AcpServerHandler::new(state, secrets, false);

        // Default
        let (_, r1) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "session/new", "params": {}
        }));
        assert_eq!(r1["result"]["botId"], parent_id);
        assert_eq!(r1["result"]["vmOwnerBotId"], parent_id);
        assert_eq!(r1["result"]["isGroup"], false);

        // By botId + modelId override
        let (_, r2) = handler.handle_request(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "session/new",
            "params": { "botId": "cw-sub-risk", "modelId": "eigna-custom-v2" }
        }));
        assert_eq!(r2["result"]["botId"], "cw-sub-risk");
        assert_eq!(r2["result"]["vmOwnerBotId"], parent_id);
        assert_eq!(r2["result"]["modelId"], "eigna-custom-v2");

        // By botName (case-insensitive)
        let (_, r3) = handler.handle_request(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "session/new",
            "params": { "botName": parent_name.to_lowercase() }
        }));
        assert_eq!(r3["result"]["botId"], parent_id);

        // Group session has null vmOwnerBotId
        let (_, r4) = handler.handle_request(&json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "session/new",
            "params": { "groupId": "grp-desk" }
        }));
        assert_eq!(r4["result"]["isGroup"], true);
        assert!(r4["result"]["vmOwnerBotId"].is_null());
    }

    #[test]
    fn inspection_methods_expose_status_bots_vm_canon_plugins_canvas_and_approvals() {
        let (state, secrets) = sample_state_and_secrets();
        let parent_id = state.selected_coworker_id.clone();
        let mut handler = AcpServerHandler::new(state, secrets, false);

        let (_, status) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "eigna/status"
        }));
        assert_eq!(status["result"]["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(status["result"]["modelsCount"], 1);
        assert_eq!(status["result"]["company"], "Edel Desk");

        let (_, bots) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 2, "method": "eigna/bots"
        }));
        let sub_bots = bots["result"]["subBots"].as_array().unwrap();
        assert_eq!(sub_bots.len(), 1);
        assert_eq!(sub_bots[0]["id"], "cw-sub-risk");
        assert_eq!(sub_bots[0]["parentBotId"], parent_id);
        assert_eq!(sub_bots[0]["vmOwnerBotId"], parent_id);

        let groups = bots["result"]["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0]["vmCount"], 0);
        assert!(groups[0]["vmOwnerBotId"].is_null());

        let (_, plugins) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 3, "method": "eigna/plugins"
        }));
        assert_eq!(plugins["result"]["connectedCount"], 1);
        assert!(plugins["result"]["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == "edel-markets" && p["connected"] == true));

        let (_, canvas) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 4, "method": "eigna/canvas"
        }));
        assert_eq!(canvas["result"]["open"], false);

        let (_, approvals) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 5, "method": "eigna/approvals"
        }));
        assert_eq!(approvals["result"]["pendingCount"], 1);
        assert_eq!(approvals["result"]["approvals"][0]["id"], "appr-1");
    }

    #[test]
    fn session_prompt_sanitizes_think_spawns_sub_bot_and_extracts_candles_then_canvas_change_works()
    {
        let (state, secrets) = sample_state_and_secrets();
        let parent_id = state.selected_coworker_id.clone();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let mock_reply = r#"<think>Check NVDA intraday spread and spawn scanner.</think>
[SPAWN_BOT: {"name": "Spread Scout", "role": "Quote Analyst", "instructions": "Watch NVDA bid/ask"}]
Here is the NVDA 15m candle snapshot:

```candles
{
  "symbol": "NVDA",
  "timeframe": "15m",
  "bid": 138.40,
  "ask": 139.90,
  "candles": [
    { "label": "09:30", "open": 137.2, "high": 138.5, "low": 136.9, "close": 138.1, "volume": 1200 },
    { "label": "09:45", "open": 138.1, "high": 139.8, "low": 137.9, "close": 139.2, "volume": 1450 }
  ]
}
```"#;

        let responder = MockPromptResponder {
            response: AcpPromptResponse {
                raw_reply: mock_reply.into(),
                thinking: None,
                model_id: Some("eigna-markets-v1".into()),
                routing_receipt: Some("Eigna API · eigna-markets-v1".into()),
                engine_label: Some("Eigna API".into()),
                pending_approval: None,
            },
            seen_prompts: Arc::clone(&seen),
        };
        let mut handler =
            AcpServerHandler::new(state, secrets, false).with_responder(Box::new(responder));

        let (_, sess_resp) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "session/new", "params": {}
        }));
        let session_id = sess_resp["result"]["sessionId"]
            .as_str()
            .unwrap()
            .to_string();

        let (notifs, prompt_resp) = handler.handle_request(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "session/prompt",
            "params": {
                "sessionId": session_id,
                "prompt": [{ "type": "text", "text": "Show NVDA 15m candles" }]
            }
        }));

        let res = &prompt_resp["result"];
        assert_eq!(res["stopReason"], "end_turn");
        let reply_str = res["reply"].as_str().unwrap();
        assert!(!reply_str.contains("<think>"));
        assert!(!reply_str.contains("[SPAWN_BOT:"));
        assert!(res["thinking"]
            .as_str()
            .unwrap()
            .contains("Check NVDA intraday spread"));

        // Verify spawned Sub-Bot shares parent VM
        let sub_bots = res["subBots"].as_array().unwrap();
        let scout = sub_bots
            .iter()
            .find(|b| b["name"] == "Spread Scout")
            .expect("Spread Scout Sub-Bot should be spawned");
        assert_eq!(scout["parentBotId"], parent_id);
        assert_eq!(scout["vmOwnerBotId"], parent_id);

        // Verify Candle Chart artifact was extracted and opened in Canvas
        assert_eq!(res["canvasArtifacts"].as_array().unwrap().len(), 1);
        assert!(notifs
            .iter()
            .any(|n| n["params"]["update"]["sessionUpdate"] == "agent_thought_chunk"));
        assert!(notifs
            .iter()
            .any(|n| n["params"]["update"]["sessionUpdate"] == "sub_bot_spawned"));
        assert!(notifs
            .iter()
            .any(|n| n["params"]["update"]["sessionUpdate"] == "canvas_artifact"));

        let (_, canvas_state) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 3, "method": "eigna/canvas"
        }));
        assert_eq!(canvas_state["result"]["open"], true);
        assert_eq!(canvas_state["result"]["revision"], 1);

        // Now test eigna/canvas/requestChange
        let (_, change_resp) = handler.handle_request(&json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "eigna/canvas/requestChange",
            "params": {
                "sessionId": session_id,
                "instruction": "Tighten spread guard to 1.5%",
                "selectedCandleIndex": 1
            }
        }));
        assert_eq!(change_resp["result"]["stopReason"], "end_turn");
        let built = change_resp["result"]["prompt"].as_str().unwrap();
        assert!(built.contains("[Canvas change request for NVDA (15m)]"));
        assert!(built.contains("Focused candle #2 (09:45)"));
        assert!(built.contains("Tighten spread guard to 1.5%"));
        assert_eq!(seen.lock().unwrap().len(), 2);
    }

    #[test]
    fn socket_auth_rejects_missing_or_wrong_token_and_accepts_valid_token() {
        let (state, secrets) = sample_state_and_secrets();
        let token = generate_session_token().unwrap();
        let mut handler =
            AcpServerHandler::new(state, secrets, true).with_required_token(token.clone());

        // Missing token -> -32001
        let (_, r_missing) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}
        }));
        assert_eq!(r_missing["error"]["code"], JSONRPC_UNAUTHORIZED);

        // Wrong token -> -32001
        let (_, r_wrong) = handler.handle_request(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "initialize",
            "params": { "authToken": "0000000000000000" }
        }));
        assert_eq!(r_wrong["error"]["code"], JSONRPC_UNAUTHORIZED);

        // Valid token on initialize -> authenticates connection for subsequent calls
        let (_, r_ok) = handler.handle_request(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "initialize",
            "params": { "authToken": token }
        }));
        assert_eq!(r_ok["result"]["protocolVersion"], 1);

        let (_, r_after) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 4, "method": "eigna/status"
        }));
        assert_eq!(r_after["result"]["version"], env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn unknown_method_returns_standard_jsonrpc_method_not_found() {
        let (state, secrets) = sample_state_and_secrets();
        let mut handler = AcpServerHandler::new(state, secrets, false);
        let (_, resp) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 99, "method": "eigna/doesNotExist"
        }));
        assert_eq!(resp["error"]["code"], JSONRPC_METHOD_NOT_FOUND);
    }

    #[test]
    fn tailscale_ipv4_detection_and_mobile_acp_aliases_work_cleanly() {
        assert!(is_tailscale_ipv4("100.64.0.10"));
        assert!(is_tailscale_ipv4("100.64.0.1"));
        assert!(is_tailscale_ipv4("100.127.255.254"));
        assert!(!is_tailscale_ipv4("192.0.2.10"));
        assert!(!is_tailscale_ipv4("100.128.0.1"));
        assert_eq!(
            parse_tailscale_ipv4("100.64.0.10\nfd7a:115c:a1e0::1\n"),
            Some("100.64.0.10".to_string())
        );
        assert_eq!(
            format_mobile_pairing_endpoint("0.0.0.0:17945", Some("100.64.0.10")),
            "100.64.0.10:17945"
        );
        assert_eq!(
            format_mobile_pairing_endpoint("0.0.0.0:17945", None),
            "0.0.0.0:17945"
        );

        let (state, secrets) = sample_state_and_secrets();
        let mut handler = AcpServerHandler::new(state, secrets, true);
        let (_, st) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 10, "method": "app.state"
        }));
        assert_eq!(st["result"]["version"], env!("CARGO_PKG_VERSION"));

        let (_, bots) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 11, "method": "bots.list"
        }));
        assert!(bots["result"]["topLevelBots"]
            .as_array()
            .is_some_and(|a| !a.is_empty()));

        let (_, msgs) = handler.handle_request(&json!({
            "jsonrpc": "2.0", "id": 12, "method": "bots.messages", "params": { "botId": "cw-general" }
        }));
        assert!(msgs["result"]["messages"].is_array());
    }
}
