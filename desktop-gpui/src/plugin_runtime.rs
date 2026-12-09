//! Real native Plugin Runtime for Eigna Bots:
//! - Google Gmail OAuth2 PKCE (loopback `127.0.0.1:4951` with ephemeral fallback per RFC 8252),
//!   automatic transparent token refresh, and real Gmail REST API tools (`gmail_search`,
//!   `gmail_read_message`, `gmail_create_draft`).
//! - Real GitHub, Stripe, Slack, and Linear API token verification & read-only tools.
//! - Real Custom Streamable-HTTP MCP plugin discovery (`tools/list`) & guarded execution.
//! - Safety gate: any destructive or external-send tool (`destructiveHint == true`, email send,
//!   delete, transfer, trade) NEVER executes silently and emits a `"Needs you"` approval card.

use crate::api::ApprovalItem;
use crate::cloud_vms::CloudGatewayAuth;
use crate::mcp_client::{
    requires_human_approval, GuardedToolOutcome, McpServerInfo, McpToolDescriptor,
    StreamableHttpMcpClient, DEFAULT_MARKETS_MCP_URL,
};
use crate::permissions::{configure_background_command, open_target};
use crate::plugin_oauth_client::refresh_broker_oauth_token_with_account;
use crate::plugins::{
    builtin_plugin_auth_kind, builtin_plugin_spec, is_google_workspace_slug, CustomMcpPlugin,
    DirectoryPluginApp, PluginAuthKind, PluginDirectoryState,
};
use crate::pq_vault::install_pq_tls_provider;
use crate::storage::{PluginSecretRecord, SecretStore};
use aws_lc_rs::digest::{digest, SHA256};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use base64::engine::general_purpose::{STANDARD as B64_STD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Preferred loopback callback address for native Gmail OAuth2 PKCE (RFC 8252).
/// Falls back to an ephemeral loopback port (`127.0.0.1:0`) if `4951` is busy.
pub const DEFAULT_GMAIL_OAUTH_CALLBACK_ADDR: &str = "127.0.0.1:4951";
pub const GMAIL_OAUTH_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GMAIL_OAUTH_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const GMAIL_API_BASE_URL: &str = "https://gmail.googleapis.com";
pub const GOOGLE_CALENDAR_API_BASE_URL: &str = "https://www.googleapis.com";
pub const GOOGLE_DRIVE_API_BASE_URL: &str = "https://www.googleapis.com";
pub const GOOGLE_SHEETS_API_BASE_URL: &str = "https://sheets.googleapis.com";
pub const WHATSAPP_API_BASE_URL: &str = "https://graph.facebook.com";
pub const TELEGRAM_API_BASE_URL: &str = "https://api.telegram.org";
pub const SIGNAL_API_BASE_URL: &str = "http://127.0.0.1:8080";
pub const ZERNIO_API_BASE_URL: &str = "https://zernio.com/api/v1";
pub const X_API_BASE_URL: &str = "https://api.x.com";
pub const HIGGSFIELD_API_BASE_URL: &str = "https://platform.higgsfield.ai";
pub const FIGMA_API_BASE_URL: &str = "https://api.figma.com";
pub const DEFAULT_FIGMA_DESKTOP_MCP_URL: &str = "http://127.0.0.1:3845/mcp";
pub const DEFAULT_FIGMA_REMOTE_MCP_URL: &str = "https://mcp.figma.com/mcp";
pub const DEFAULT_BLENDER_SOCKET_ADDR: &str = "127.0.0.1:9876";
pub const GITHUB_API_BASE_URL: &str = "https://api.github.com";
pub const STRIPE_API_BASE_URL: &str = "https://api.stripe.com";
pub const SLACK_API_BASE_URL: &str = "https://slack.com";
pub const LINEAR_API_BASE_URL: &str = "https://api.linear.app";

/// Scopes requested for Gmail: strictly read-only inbox + draft creation + email identity.
/// Sending emails is never granted silently and always requires human approval in Needs you.
pub const GMAIL_OAUTH_SCOPE: &str =
    "https://www.googleapis.com/auth/gmail.readonly https://www.googleapis.com/auth/gmail.compose email";

pub const MAX_GMAIL_BODY_CHARS: usize = 12_000;
const LOOPBACK_SLICE_MS: u64 = 100;
const GMAIL_OAUTH_WAIT_TIMEOUT_SECS: u64 = 180;

pub const GMAIL_OAUTH_SUCCESS_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<meta name=\"color-scheme\" content=\"dark\">\
<title>Eigna Bots</title>\
<style>html,body{margin:0;padding:0;width:100%;min-height:100vh;background:#000000;color:#ffffff;\
font-family:-apple-system,BlinkMacSystemFont,\"Inter\",\"SF Pro Text\",sans-serif;\
-webkit-font-smoothing:antialiased;}\
body{display:flex;align-items:center;justify-content:center;}\
.wrap{display:flex;flex-direction:column;align-items:center;justify-content:center;\
text-align:center;padding:32px 24px;max-width:440px;gap:18px;}\
.mark{width:48px;height:72px;color:#ffffff;\
filter:drop-shadow(0 0 28px rgba(255,255,255,0.16));}\
.title{margin:4px 0 0;font-size:22px;line-height:1.25;font-weight:600;letter-spacing:-0.02em;color:#ffffff;}\
.sub{margin:0;font-size:14px;line-height:1.55;color:#8e939c;}</style></head>\
<body><main class=\"wrap\">\
<svg class=\"mark\" xmlns=\"http://www.w3.org/2000/svg\" width=\"48\" height=\"72\" viewBox=\"0 0 433.01 651.8\" fill=\"currentColor\" aria-label=\"Eigna Bots logo\">\
<path d=\"M120.76 25.9L216.51 51.8L312.25 25.9L216.51 0Z\"/>\
<path d=\"M48.96 125.9L216.51 151.18L384.06 125.9L216.51 100.62Z\"/>\
<path d=\"M11.71 225.9L216.51 251.09L421.31 225.9L216.51 200.71Z\"/>\
<path d=\"M0 325.9L216.51 351.07L433.01 325.9L216.51 300.73Z\"/>\
<path d=\"M11.71 425.9L216.51 451.09L421.31 425.9L216.51 400.71Z\"/>\
<path d=\"M48.96 525.9L216.51 551.18L384.06 525.9L216.51 500.62Z\"/>\
<path d=\"M120.76 625.9L216.51 651.8L312.25 625.9L216.51 600Z\"/>\
</svg>\
<h1 class=\"title\">Eigna Bots</h1>\
<p class=\"sub\">Gmail connected to Eigna Bots. You can close this tab.</p>\
</main></body></html>";

const GMAIL_OAUTH_ERROR_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<meta name=\"color-scheme\" content=\"dark\">\
<title>Eigna Bots</title>\
<style>html,body{margin:0;padding:0;width:100%;min-height:100vh;background:#000000;color:#ffffff;\
font-family:-apple-system,BlinkMacSystemFont,\"Inter\",\"SF Pro Text\",sans-serif;\
-webkit-font-smoothing:antialiased;}\
body{display:flex;align-items:center;justify-content:center;}\
.wrap{display:flex;flex-direction:column;align-items:center;justify-content:center;\
text-align:center;padding:32px 24px;max-width:440px;gap:18px;}\
.mark{width:48px;height:72px;color:#ffffff;}\
.title{margin:4px 0 0;font-size:22px;line-height:1.25;font-weight:600;letter-spacing:-0.02em;color:#ffffff;}\
.sub{margin:0;font-size:14px;line-height:1.55;color:#8e939c;}</style></head>\
<body><main class=\"wrap\">\
<svg class=\"mark\" xmlns=\"http://www.w3.org/2000/svg\" width=\"48\" height=\"72\" viewBox=\"0 0 433.01 651.8\" fill=\"currentColor\" aria-label=\"Eigna Bots logo\">\
<path d=\"M120.76 25.9L216.51 51.8L312.25 25.9L216.51 0Z\"/>\
<path d=\"M48.96 125.9L216.51 151.18L384.06 125.9L216.51 100.62Z\"/>\
<path d=\"M11.71 225.9L216.51 251.09L421.31 225.9L216.51 200.71Z\"/>\
<path d=\"M0 325.9L216.51 351.07L433.01 325.9L216.51 300.73Z\"/>\
<path d=\"M11.71 425.9L216.51 451.09L421.31 425.9L216.51 400.71Z\"/>\
<path d=\"M48.96 525.9L216.51 551.18L384.06 525.9L216.51 500.62Z\"/>\
<path d=\"M120.76 625.9L216.51 651.8L312.25 625.9L216.51 600Z\"/>\
</svg>\
<h1 class=\"title\">Eigna Bots</h1>\
<p class=\"sub\">Google sign in did not complete. Return to Eigna Bots to try again.</p>\
</main></body></html>";

const BAD_REQUEST_RESPONSE: &str = "HTTP/1.1 400 Bad Request\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
Cache-Control: no-store\r\n\
Content-Length: 11\r\n\
Connection: close\r\n\r\n\
Bad Request";

const NOT_FOUND_RESPONSE: &str = "HTTP/1.1 404 Not Found\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
Cache-Control: no-store\r\n\
Content-Length: 9\r\n\
Connection: close\r\n\r\n\
Not Found";

/// Injectable upstream API base URLs so offline unit tests hit local mock `TcpListener`s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginApiEndpoints {
    pub google_token_url: String,
    pub gmail_api_base: String,
    pub google_calendar_api_base: String,
    pub google_drive_api_base: String,
    pub google_sheets_api_base: String,
    pub whatsapp_api_base: String,
    pub telegram_api_base: String,
    pub signal_api_base: String,
    pub zernio_api_base: String,
    pub x_api_base: String,
    pub higgsfield_api_base: String,
    pub figma_api_base: String,
    pub figma_desktop_mcp_url: String,
    pub blender_default_socket: String,
    pub onepassword_connect_base: Option<String>,
    pub github_api_base: String,
    pub stripe_api_base: String,
    pub slack_api_base: String,
    pub linear_api_base: String,
}

impl Default for PluginApiEndpoints {
    fn default() -> Self {
        Self {
            google_token_url: GMAIL_OAUTH_TOKEN_URL.to_string(),
            gmail_api_base: GMAIL_API_BASE_URL.to_string(),
            google_calendar_api_base: GOOGLE_CALENDAR_API_BASE_URL.to_string(),
            google_drive_api_base: GOOGLE_DRIVE_API_BASE_URL.to_string(),
            google_sheets_api_base: GOOGLE_SHEETS_API_BASE_URL.to_string(),
            whatsapp_api_base: WHATSAPP_API_BASE_URL.to_string(),
            telegram_api_base: TELEGRAM_API_BASE_URL.to_string(),
            signal_api_base: SIGNAL_API_BASE_URL.to_string(),
            zernio_api_base: ZERNIO_API_BASE_URL.to_string(),
            x_api_base: X_API_BASE_URL.to_string(),
            higgsfield_api_base: HIGGSFIELD_API_BASE_URL.to_string(),
            figma_api_base: FIGMA_API_BASE_URL.to_string(),
            figma_desktop_mcp_url: DEFAULT_FIGMA_DESKTOP_MCP_URL.to_string(),
            blender_default_socket: DEFAULT_BLENDER_SOCKET_ADDR.to_string(),
            onepassword_connect_base: None,
            github_api_base: GITHUB_API_BASE_URL.to_string(),
            stripe_api_base: STRIPE_API_BASE_URL.to_string(),
            slack_api_base: SLACK_API_BASE_URL.to_string(),
            linear_api_base: LINEAR_API_BASE_URL.to_string(),
        }
    }
}

/// Parsed 1Password secret reference (`op://vault/item/field` or `op://vault/item/section/field`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnePasswordSecretRef {
    pub vault: String,
    pub item: String,
    pub section: Option<String>,
    pub field: String,
}

impl OnePasswordSecretRef {
    pub fn canonical_uri(&self) -> String {
        match self.section.as_deref() {
            Some(sec) => format!("op://{}/{}/{}/{}", self.vault, self.item, sec, self.field),
            None => format!("op://{}/{}/{}", self.vault, self.item, self.field),
        }
    }
}

/// Returns `true` when `raw` is a 1Password secret reference (`op://...`).
pub fn is_onepassword_ref(raw: &str) -> bool {
    raw.trim().starts_with("op://")
}

fn validate_op_segment(seg: &str, name: &str) -> Result<String, String> {
    let trimmed = seg.trim();
    if trimmed.is_empty() {
        return Err(format!("1Password reference has an empty {name} segment."));
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains("..") {
        return Err(format!(
            "1Password reference has an invalid {name} segment."
        ));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || matches!(c, '\0' | ';' | '&' | '|' | '`' | '$'))
    {
        return Err(format!(
            "1Password reference contains disallowed characters in {name}."
        ));
    }
    Ok(trimmed.to_string())
}

/// Pure parser & validator for `op://vault/item/field` (and `op://vault/item/section/field`).
pub fn parse_onepassword_ref(raw: &str) -> Result<OnePasswordSecretRef, String> {
    let trimmed = raw.trim();
    let Some(rest) = trimmed.strip_prefix("op://") else {
        return Err("1Password reference must start with `op://`.".into());
    };
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        [vault, item, field] => Ok(OnePasswordSecretRef {
            vault: validate_op_segment(vault, "vault")?,
            item: validate_op_segment(item, "item")?,
            section: None,
            field: validate_op_segment(field, "field")?,
        }),
        [vault, item, section, field] => Ok(OnePasswordSecretRef {
            vault: validate_op_segment(vault, "vault")?,
            item: validate_op_segment(item, "item")?,
            section: Some(validate_op_segment(section, "section")?),
            field: validate_op_segment(field, "field")?,
        }),
        _ => Err(
            "1Password reference must have 3 or 4 segments: `op://vault/item/field` or `op://vault/item/section/field`."
                .into(),
        ),
    }
}

/// Strictly redacts every resolved secret value (and percent-encoded variant) from tool outputs,
/// trace lines, and error strings so resolved secrets never leak back to the LLM or UI logs.
pub fn redact_secrets(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_string();
    for raw in secrets {
        let secret = raw.trim();
        if secret.len() < 4 {
            continue;
        }
        if out.contains(secret) {
            out = out.replace(secret, "[REDACTED]");
        }
        let encoded = percent_encode(secret);
        if encoded.len() >= 4 && encoded != secret && out.contains(&encoded) {
            out = out.replace(&encoded, "[REDACTED]");
        }
    }
    out
}

fn resolve_onepassword_via_connect(
    connect_base: &str,
    connect_token: &str,
    parsed: &OnePasswordSecretRef,
) -> Result<String, String> {
    let base = normalize_base(connect_base);
    let client = blocking_http_client(15)?;
    let vaults_url = format!("{base}/v1/vaults");
    let v_resp = client
        .get(&vaults_url)
        .header("Authorization", format!("Bearer {}", connect_token.trim()))
        .send()
        .map_err(|e| format!("1Password Connect vaults request failed: {e}"))?;
    if !v_resp.status().is_success() {
        return Err(format!(
            "1Password Connect returned HTTP {} listing vaults.",
            v_resp.status().as_u16()
        ));
    }
    let vaults: Value = serde_json::from_str(&v_resp.text().unwrap_or_default())
        .map_err(|e| format!("Invalid 1Password Connect vaults JSON: {e}"))?;
    let vault_id = vaults
        .as_array()
        .and_then(|arr| {
            arr.iter().find_map(|v| {
                let id = v.get("id").and_then(Value::as_str)?;
                let name = v.get("name").and_then(Value::as_str).unwrap_or("");
                if id.eq_ignore_ascii_case(&parsed.vault)
                    || name.eq_ignore_ascii_case(&parsed.vault)
                {
                    Some(id.to_string())
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| format!("1Password vault `{}` not found.", parsed.vault))?;

    let items_url = format!("{base}/v1/vaults/{}/items", percent_encode(&vault_id));
    let i_resp = client
        .get(&items_url)
        .header("Authorization", format!("Bearer {}", connect_token.trim()))
        .send()
        .map_err(|e| format!("1Password Connect items request failed: {e}"))?;
    if !i_resp.status().is_success() {
        return Err(format!(
            "1Password Connect returned HTTP {} listing items.",
            i_resp.status().as_u16()
        ));
    }
    let items: Value = serde_json::from_str(&i_resp.text().unwrap_or_default())
        .map_err(|e| format!("Invalid 1Password Connect items JSON: {e}"))?;
    let item_id = items
        .as_array()
        .and_then(|arr| {
            arr.iter().find_map(|it| {
                let id = it.get("id").and_then(Value::as_str)?;
                let title = it.get("title").and_then(Value::as_str).unwrap_or("");
                if id.eq_ignore_ascii_case(&parsed.item) || title.eq_ignore_ascii_case(&parsed.item)
                {
                    Some(id.to_string())
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| format!("1Password item `{}` not found.", parsed.item))?;

    let detail_url = format!(
        "{base}/v1/vaults/{}/items/{}",
        percent_encode(&vault_id),
        percent_encode(&item_id)
    );
    let d_resp = client
        .get(&detail_url)
        .header("Authorization", format!("Bearer {}", connect_token.trim()))
        .send()
        .map_err(|e| format!("1Password Connect item fetch failed: {e}"))?;
    if !d_resp.status().is_success() {
        return Err(format!(
            "1Password Connect returned HTTP {} fetching item.",
            d_resp.status().as_u16()
        ));
    }
    let detail: Value = serde_json::from_str(&d_resp.text().unwrap_or_default())
        .map_err(|e| format!("Invalid 1Password Connect item JSON: {e}"))?;
    let section_map: HashMap<String, String> = detail
        .get("sections")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|s| {
                    let id = s.get("id").and_then(Value::as_str)?;
                    let label = s.get("label").and_then(Value::as_str).unwrap_or(id);
                    Some((id.to_string(), label.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();

    let field_val = detail
        .get("fields")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter().find_map(|f| {
                let label = f.get("label").and_then(Value::as_str).unwrap_or("");
                let id = f.get("id").and_then(Value::as_str).unwrap_or("");
                let matches_field = label.eq_ignore_ascii_case(&parsed.field)
                    || id.eq_ignore_ascii_case(&parsed.field);
                if !matches_field {
                    return None;
                }
                if let Some(ref want_sec) = parsed.section {
                    let sec_id = f
                        .get("section")
                        .and_then(|s| s.get("id"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let sec_lbl = section_map
                        .get(sec_id)
                        .map(String::as_str)
                        .unwrap_or(sec_id);
                    if !sec_id.eq_ignore_ascii_case(want_sec)
                        && !sec_lbl.eq_ignore_ascii_case(want_sec)
                    {
                        return None;
                    }
                }
                f.get("value")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
        })
        .ok_or_else(|| {
            format!(
                "1Password field `{}` not found on `{}/{}`.",
                parsed.field, parsed.vault, parsed.item
            )
        })?;
    Ok(field_val)
}

fn resolve_onepassword_via_cli(uri: &str) -> Result<String, String> {
    let candidates: [(&str, &[&str]); 2] = [("op-agent", &["read", uri]), ("op", &["read", uri])];
    let mut last_err = String::new();
    for (bin, args) in candidates {
        let mut cmd = std::process::Command::new(bin);
        cmd.args(args);
        configure_background_command(&mut cmd);
        match cmd.output() {
            Ok(out) if out.status.success() => {
                let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !val.is_empty() {
                    return Ok(val);
                }
                last_err = format!("`{bin} read` returned an empty secret.");
            }
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                last_err = if stderr.is_empty() {
                    format!("`{bin} read` exited with status {}.", out.status)
                } else {
                    format!("`{bin} read` failed: {stderr}")
                };
            }
            Err(err) => {
                last_err = format!("`{bin}` unavailable: {err}");
            }
        }
    }
    Err(format!(
        "Could not resolve 1Password reference `{uri}` ({last_err}). Install `op` CLI or configure OP_CONNECT_HOST + OP_CONNECT_TOKEN."
    ))
}

/// Resolves any secret value on demand in memory:
/// - Plain tokens return unchanged.
/// - `op://vault/item/field` references resolve via 1Password Connect Server (when `connect_base`
///   or `OP_CONNECT_HOST` + token are configured) or via local `op-agent` / `op read` subprocess
///   with hidden window flags (`configure_background_command`).
pub fn resolve_secret_value(
    raw: &str,
    connect_base: Option<&str>,
    connect_token: Option<&str>,
) -> Result<String, String> {
    let trimmed = raw.trim();
    if !is_onepassword_ref(trimmed) {
        return Ok(trimmed.to_string());
    }
    let parsed = parse_onepassword_ref(trimmed)?;
    let env_host = std::env::var("OP_CONNECT_HOST")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let env_tok = std::env::var("OP_CONNECT_TOKEN")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let effective_base = connect_base
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(env_host.as_deref());
    let effective_tok = connect_token
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(env_tok.as_deref());

    if let (Some(base), Some(tok)) = (effective_base, effective_tok) {
        return resolve_onepassword_via_connect(base, tok, &parsed);
    }
    resolve_onepassword_via_cli(&parsed.canonical_uri())
}

/// Real status of a built-in plugin derived strictly from PQ Vault credentials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginConnectionStatus {
    Connected {
        account_label: Option<String>,
        tool_count: usize,
        enabled: bool,
    },
    NeedsReconnect {
        account_label: Option<String>,
    },
    NotConnected,
}

impl PluginConnectionStatus {
    pub fn is_connected(&self) -> bool {
        matches!(self, Self::Connected { .. })
    }

    pub fn is_active(&self) -> bool {
        matches!(self, Self::Connected { enabled: true, .. })
    }

    pub fn pill_label(&self) -> String {
        match self {
            Self::Connected {
                tool_count,
                enabled: true,
                ..
            } => {
                let noun = if *tool_count == 1 { "tool" } else { "tools" };
                format!("Connected · {tool_count} {noun}")
            }
            Self::Connected {
                tool_count,
                enabled: false,
                ..
            } => {
                let noun = if *tool_count == 1 { "tool" } else { "tools" };
                format!("Paused · {tool_count} {noun}")
            }
            Self::NeedsReconnect { .. } => "Needs reconnect".into(),
            Self::NotConnected => "Not connected".into(),
        }
    }
}

pub fn now_epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Computes the honest runtime status of a built-in plugin strictly from `SecretStore`.
pub fn plugin_connection_status(
    app: &DirectoryPluginApp,
    secrets: &SecretStore,
) -> PluginConnectionStatus {
    let tool_count = builtin_plugin_spec(&app.slug)
        .map(|s| s.tool_names.len())
        .unwrap_or(app.action_count as usize);

    let accounts = secrets.plugin_accounts(&app.slug);
    if accounts.is_empty() {
        return PluginConnectionStatus::NotConnected;
    }

    let summary_label = if accounts.len() == 1 {
        accounts[0].1.account_summary()
    } else {
        let names: Vec<String> = accounts
            .iter()
            .filter_map(|(_, rec)| rec.account_display().map(str::to_string))
            .take(3)
            .collect();
        if names.is_empty() {
            Some(format!("{} accounts", accounts.len()))
        } else {
            Some(format!(
                "{} ({} accounts)",
                names.join(", "),
                accounts.len()
            ))
        }
    };

    let any_usable = accounts.iter().any(|(_, record)| {
        if record.is_eigna_oauth()
            || builtin_plugin_auth_kind(&app.slug) == PluginAuthKind::OAuth2Pkce
        {
            let has_refresh = record
                .refresh_token
                .as_deref()
                .map(str::trim)
                .is_some_and(|s| !s.is_empty());
            let access_expired = record
                .expires_at_epoch_secs
                .is_some_and(|exp| now_epoch_secs() + 60 >= exp);
            let has_access = record
                .access_token
                .as_deref()
                .map(str::trim)
                .is_some_and(|s| !s.is_empty());
            (has_access && !access_expired) || has_refresh
        } else {
            record.has_credentials()
        }
    });

    if !any_usable {
        return PluginConnectionStatus::NeedsReconnect {
            account_label: summary_label,
        };
    }

    PluginConnectionStatus::Connected {
        account_label: summary_label,
        tool_count,
        enabled: app.enabled,
    }
}

/// Counts plugins that are actually backed by real credentials or discovered custom MCP tools.
pub fn connected_plugins_count(
    dir: &PluginDirectoryState,
    custom_mcps: &[CustomMcpPlugin],
    secrets: &SecretStore,
) -> usize {
    let builtins = dir
        .apps
        .iter()
        .filter(|app| plugin_connection_status(app, secrets).is_connected())
        .count();
    let customs = custom_mcps
        .iter()
        .filter(|mcp| !mcp.discovered_tools.is_empty())
        .count();
    builtins + customs
}

/// Counts active (connected AND enabled) plugins available to Bot turns right now.
pub fn active_connected_plugins_count(
    dir: &PluginDirectoryState,
    custom_mcps: &[CustomMcpPlugin],
    secrets: &SecretStore,
) -> usize {
    let builtins = dir
        .apps
        .iter()
        .filter(|app| plugin_connection_status(app, secrets).is_active())
        .count();
    let customs = custom_mcps
        .iter()
        .filter(|mcp| mcp.enabled && !mcp.discovered_tools.is_empty())
        .count();
    builtins + customs
}

/// RFC 3986 percent encoder for OAuth query parameters and form-urlencoded bodies.
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(*byte as char);
            }
            other => {
                use std::fmt::Write;
                let _ = write!(&mut out, "%{other:02X}");
            }
        }
    }
    out
}

/// Decodes `application/x-www-form-urlencoded` query values (`+` -> space, `%XX` -> byte).
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn encode_form_urlencoded(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Generated RFC 7636 PKCE verifier, S256 challenge, and CSRF `state` token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkceChallenge {
    pub code_verifier: String,
    pub code_challenge: String,
    pub state: String,
}

pub fn generate_pkce_pair() -> Result<PkceChallenge, String> {
    let rng = SystemRandom::new();
    let mut verifier_bytes = [0u8; 32];
    rng.fill(&mut verifier_bytes)
        .map_err(|_| "System CSPRNG failed generating PKCE verifier.".to_string())?;
    let mut state_bytes = [0u8; 16];
    rng.fill(&mut state_bytes)
        .map_err(|_| "System CSPRNG failed generating OAuth state.".to_string())?;

    let code_verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
    let challenge_digest = digest(&SHA256, code_verifier.as_bytes());
    let code_challenge = URL_SAFE_NO_PAD.encode(challenge_digest.as_ref());
    let state = URL_SAFE_NO_PAD.encode(state_bytes);
    Ok(PkceChallenge {
        code_verifier,
        code_challenge,
        state,
    })
}

/// Builds Google's OAuth2 PKCE authorization URL requesting strictly `gmail.readonly`,
/// `gmail.compose`, and `email` with offline refresh token issuance.
pub fn build_gmail_authorize_url(
    client_id: &str,
    redirect_uri: &str,
    code_challenge: &str,
    state: &str,
) -> String {
    let query = encode_form_urlencoded(&[
        ("client_id", client_id.trim()),
        ("redirect_uri", redirect_uri.trim()),
        ("response_type", "code"),
        ("scope", GMAIL_OAUTH_SCOPE),
        ("access_type", "offline"),
        ("prompt", "consent"),
        ("code_challenge", code_challenge.trim()),
        ("code_challenge_method", "S256"),
        ("state", state.trim()),
    ]);
    format!("{GMAIL_OAUTH_AUTH_URL}?{query}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OAuthCallbackParse {
    Code(String),
    OAuthError(String),
    IgnoreFavicon,
    Invalid,
}

/// Parses an HTTP request line from the loopback OAuth callback listener (`GET /callback?...`).
pub fn parse_oauth_callback_request(
    request_line: &str,
    expected_state: &str,
) -> OAuthCallbackParse {
    let expected = expected_state.trim();
    if expected.is_empty() {
        return OAuthCallbackParse::Invalid;
    }
    let mut parts = request_line.split_whitespace();
    let Some(method) = parts.next() else {
        return OAuthCallbackParse::Invalid;
    };
    let Some(target) = parts.next() else {
        return OAuthCallbackParse::Invalid;
    };
    if method != "GET" {
        return OAuthCallbackParse::Invalid;
    }
    if target == "/favicon.ico" {
        return OAuthCallbackParse::IgnoreFavicon;
    }
    let Some((path, query)) = target.split_once('?') else {
        return OAuthCallbackParse::Invalid;
    };
    if path != "/callback" {
        return OAuthCallbackParse::Invalid;
    }
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "code" => code = Some(percent_decode(v)),
                "state" => state = Some(percent_decode(v)),
                "error" => error = Some(percent_decode(v)),
                _ => {}
            }
        }
    }
    if state.as_deref() != Some(expected) {
        return OAuthCallbackParse::Invalid;
    }
    if let Some(err) = error.filter(|s| !s.trim().is_empty()) {
        return OAuthCallbackParse::OAuthError(err);
    }
    match code.filter(|s| !s.trim().is_empty()) {
        Some(c) => OAuthCallbackParse::Code(c),
        None => OAuthCallbackParse::Invalid,
    }
}

/// Bound loopback OAuth callback listener tuple `(addr, code_rx, thread_handle)`.
pub type OAuthLoopbackBinding = (SocketAddr, Receiver<Result<String, String>>, JoinHandle<()>);

/// Loopback OAuth2 callback listener on `127.0.0.1:4951` (ephemeral fallback per RFC 8252).
pub struct GmailOAuthLoopbackListener;

impl GmailOAuthLoopbackListener {
    pub fn bind_preferred(
        expected_state: impl Into<String>,
        cancel: Arc<AtomicBool>,
    ) -> Result<OAuthLoopbackBinding, String> {
        let state = expected_state.into();
        if let Ok(bound) = Self::bind_addr(
            DEFAULT_GMAIL_OAUTH_CALLBACK_ADDR,
            state.clone(),
            Arc::clone(&cancel),
        ) {
            return Ok(bound);
        }
        Self::bind_addr("127.0.0.1:0", state, cancel)
    }

    pub fn bind_addr(
        addr: &str,
        expected_state: impl Into<String>,
        cancel: Arc<AtomicBool>,
    ) -> Result<OAuthLoopbackBinding, String> {
        let listener = TcpListener::bind(addr)
            .map_err(|e| format!("Failed binding loopback OAuth listener on {addr}: {e}"))?;
        let local_addr = listener
            .local_addr()
            .map_err(|e| format!("Failed reading loopback OAuth address: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("Failed setting nonblocking loopback OAuth listener: {e}"))?;

        let expected = expected_state.into();
        let (tx, rx) = mpsc::channel::<Result<String, String>>();

        let handle = thread::Builder::new()
            .name("eigna-gmail-oauth-callback".into())
            .spawn(move || {
                let success_resp = format!(
                    "HTTP/1.1 200 OK\r\n\
                     Content-Type: text/html; charset=utf-8\r\n\
                     Cache-Control: no-store\r\n\
                     Content-Length: {}\r\n\
                     Connection: close\r\n\r\n{}",
                    GMAIL_OAUTH_SUCCESS_HTML.len(),
                    GMAIL_OAUTH_SUCCESS_HTML
                );
                let error_resp = format!(
                    "HTTP/1.1 200 OK\r\n\
                     Content-Type: text/html; charset=utf-8\r\n\
                     Cache-Control: no-store\r\n\
                     Content-Length: {}\r\n\
                     Connection: close\r\n\r\n{}",
                    GMAIL_OAUTH_ERROR_HTML.len(),
                    GMAIL_OAUTH_ERROR_HTML
                );

                while !cancel.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                            let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
                            let mut buf = [0u8; 4096];
                            let n = stream.read(&mut buf).unwrap_or(0);
                            let raw = String::from_utf8_lossy(&buf[..n]);
                            let request_line = raw.lines().next().unwrap_or("");
                            match parse_oauth_callback_request(request_line, &expected) {
                                OAuthCallbackParse::Code(code) => {
                                    let _ = stream.write_all(success_resp.as_bytes());
                                    let _ = stream.flush();
                                    let _ = tx.send(Ok(code));
                                    break;
                                }
                                OAuthCallbackParse::OAuthError(err) => {
                                    let _ = stream.write_all(error_resp.as_bytes());
                                    let _ = stream.flush();
                                    let _ = tx.send(Err(format!("Google sign in declined: {err}")));
                                    break;
                                }
                                OAuthCallbackParse::IgnoreFavicon => {
                                    let _ = stream.write_all(NOT_FOUND_RESPONSE.as_bytes());
                                    let _ = stream.flush();
                                }
                                OAuthCallbackParse::Invalid => {
                                    let _ = stream.write_all(BAD_REQUEST_RESPONSE.as_bytes());
                                    let _ = stream.flush();
                                }
                            }
                        }
                        Err(err) if err.kind() == ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(LOOPBACK_SLICE_MS));
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|e| format!("Failed spawning OAuth callback thread: {e}"))?;

        Ok((local_addr, rx, handle))
    }
}

fn blocking_http_client(timeout_secs: u64) -> Result<reqwest::blocking::Client, String> {
    install_pq_tls_provider();
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))
}

fn normalize_base(base: &str) -> &str {
    base.trim().trim_end_matches('/')
}

/// Fetches the authenticated Gmail address from `GET /gmail/v1/users/me/profile`.
pub fn fetch_gmail_profile(gmail_api_base: &str, access_token: &str) -> Result<String, String> {
    let url = format!(
        "{}/gmail/v1/users/me/profile",
        normalize_base(gmail_api_base)
    );
    let client = blocking_http_client(15)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .send()
        .map_err(|e| format!("Could not reach Gmail API: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("Failed reading Gmail profile response: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "Gmail profile check returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Gmail profile JSON: {e}"))?;
    let email = val
        .get("emailAddress")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Gmail profile response missing emailAddress.".to_string())?;
    Ok(email.to_string())
}

/// Exchanges a Google OAuth2 authorization code (with PKCE `code_verifier`) for tokens,
/// verifies the connected Gmail profile, and returns a sealed [`PluginSecretRecord`].
pub fn exchange_gmail_oauth_code(
    endpoints: &PluginApiEndpoints,
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
) -> Result<PluginSecretRecord, String> {
    let cid = client_id.trim();
    if cid.is_empty() {
        return Err("Google OAuth Client ID is required.".into());
    }
    let csec = client_secret.map(str::trim).filter(|s| !s.is_empty());

    let mut form_pairs = vec![
        ("grant_type", "authorization_code"),
        ("code", code.trim()),
        ("client_id", cid),
        ("code_verifier", code_verifier.trim()),
        ("redirect_uri", redirect_uri.trim()),
    ];
    if let Some(secret) = csec {
        form_pairs.push(("client_secret", secret));
    }

    let client = blocking_http_client(20)?;
    let resp = client
        .post(&endpoints.google_token_url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(encode_form_urlencoded(&form_pairs))
        .send()
        .map_err(|e| format!("Google token exchange failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("Failed reading Google token response: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "Google token exchange returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }

    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Google token JSON: {e}"))?;
    let access_token = val
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Google token response missing access_token.".to_string())?
        .to_string();
    let refresh_token = val
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let expires_in = val
        .get("expires_in")
        .and_then(|v| v.as_i64())
        .unwrap_or(3600);
    let expires_at = now_epoch_secs().saturating_add(expires_in.max(60));

    let email = fetch_gmail_profile(&endpoints.gmail_api_base, &access_token)?;

    Ok(PluginSecretRecord {
        oauth_client_id: Some(cid.to_string()),
        oauth_client_secret: csec.map(str::to_string),
        access_token: Some(access_token),
        refresh_token,
        expires_at_epoch_secs: Some(expires_at),
        account_label: Some(email.clone()),
        account_email: Some(email),
        api_token: None,
        scope: Some(GMAIL_OAUTH_SCOPE.to_string()),
        auth_source: Some("manual_pkce".to_string()),
        custom_headers: HashMap::new(),
    })
}

/// Silently refreshes an OAuth access token when expired (or within 60 seconds of expiry).
/// - For plugins connected via 1-click Eigna OAuth (`auth_source == "eigna_oauth"`), calls
///   `POST {gateway}/v1/plugins/oauth/{provider}/refresh` and updates `record` in place.
/// - For legacy manual Google OAuth2 PKCE Gmail records, refreshes directly against Google.
///
/// Returns `Ok(true)` when refreshed (caller MUST persist updated `SecretStore`).
pub fn refresh_plugin_oauth_if_needed(
    endpoints: &PluginApiEndpoints,
    gateway_base: Option<&str>,
    gateway_auth: Option<&CloudGatewayAuth>,
    slug: &str,
    record: &mut PluginSecretRecord,
    now_epoch: i64,
) -> Result<bool, String> {
    if !record.is_eigna_oauth() {
        if slug.eq_ignore_ascii_case("gmail") {
            return refresh_gmail_token_if_needed(endpoints, record, now_epoch);
        }
        return Ok(false);
    }

    let has_access = record
        .access_token
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    let expired = record
        .expires_at_epoch_secs
        .is_some_and(|exp| now_epoch.saturating_add(60) >= exp);
    if has_access && !expired {
        return Ok(false);
    }

    let refresh_token = record
        .refresh_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            format!(
                "{} session expired. Reconnect it in Settings -> Plugins.",
                builtin_plugin_spec(slug).map(|s| s.name).unwrap_or(slug)
            )
        })?
        .to_string();

    let base = gateway_base
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "Eigna gateway URL missing for OAuth token refresh. Reconnect in Settings -> Plugins."
                .to_string()
        })?;
    let auth = gateway_auth.ok_or_else(|| {
        "Sign in with your Eigna account to refresh plugin OAuth credentials.".to_string()
    })?;

    let refreshed = refresh_broker_oauth_token_with_account(
        base,
        auth,
        slug,
        &refresh_token,
        record.account_email.as_deref(),
        record.account_label.as_deref(),
    )
    .map_err(|e| e.user_message())?;
    record.access_token = Some(refreshed.access_token);
    if let Some(secs) = refreshed.expires_in_secs {
        record.expires_at_epoch_secs = Some(now_epoch.saturating_add((secs as i64).max(60)));
    }
    if let Some(rot) = refreshed
        .refresh_token
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        record.refresh_token = Some(rot);
    }
    if let Some(sc) = refreshed
        .scope
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        record.scope = Some(sc);
    }
    if let Some(em) = refreshed
        .account_email
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        record.account_email = Some(em);
    }
    if let Some(lbl) = refreshed
        .account_label
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        record.account_label = Some(lbl);
    }
    Ok(true)
}

/// Transparently refreshes a Gmail access token whenever `now_epoch + 60 >= expires_at_epoch_secs`.
/// Returns `Ok(true)` when the record was refreshed (caller MUST persist updated `SecretStore`),
/// `Ok(false)` when still fresh.
pub fn refresh_gmail_token_if_needed(
    endpoints: &PluginApiEndpoints,
    record: &mut PluginSecretRecord,
    now_epoch: i64,
) -> Result<bool, String> {
    let has_access = record
        .access_token
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    let expired = record
        .expires_at_epoch_secs
        .is_some_and(|exp| now_epoch.saturating_add(60) >= exp);
    if has_access && !expired {
        return Ok(false);
    }

    let refresh_token = record
        .refresh_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "Gmail session expired. Reconnect Gmail in Settings -> Plugins.".to_string()
        })?
        .to_string();
    let client_id = record
        .oauth_client_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "Gmail OAuth Client ID missing. Reconnect Gmail in Settings -> Plugins.".to_string()
        })?
        .to_string();
    let client_secret = record
        .oauth_client_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut form_pairs = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token.as_str()),
        ("client_id", client_id.as_str()),
    ];
    if let Some(ref secret) = client_secret {
        form_pairs.push(("client_secret", secret.as_str()));
    }

    let client = blocking_http_client(20)?;
    let resp = client
        .post(&endpoints.google_token_url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(encode_form_urlencoded(&form_pairs))
        .send()
        .map_err(|e| format!("Gmail token refresh failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("Failed reading Gmail refresh response: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "Gmail token refresh returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }

    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Gmail refresh JSON: {e}"))?;
    let new_access = val
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Gmail refresh response missing access_token.".to_string())?
        .to_string();
    let expires_in = val
        .get("expires_in")
        .and_then(|v| v.as_i64())
        .unwrap_or(3600);
    record.access_token = Some(new_access);
    record.expires_at_epoch_secs = Some(now_epoch.saturating_add(expires_in.max(60)));
    if let Some(rotated_refresh) = val
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        record.refresh_token = Some(rotated_refresh.to_string());
    }
    Ok(true)
}

/// Runs the full native desktop Gmail OAuth2 PKCE flow:
/// 1. Binds loopback callback (`127.0.0.1:4951`, falling back to ephemeral port).
/// 2. Opens Google's consent URL in the user's system browser.
/// 3. Waits for the loopback authorization code (or cancel / timeout).
/// 4. Exchanges code + PKCE verifier for access/refresh tokens and verifies `users/me/profile`.
pub fn run_gmail_oauth_pkce_flow(
    client_id: &str,
    client_secret: Option<&str>,
    cancel: Arc<AtomicBool>,
) -> Result<PluginSecretRecord, String> {
    let cid = client_id.trim();
    if cid.is_empty() {
        return Err("Enter your Google OAuth Client ID first.".into());
    }
    let pkce = generate_pkce_pair()?;
    let (addr, rx, handle) =
        GmailOAuthLoopbackListener::bind_preferred(pkce.state.clone(), Arc::clone(&cancel))?;
    let redirect_uri = format!("http://127.0.0.1:{}/callback", addr.port());
    let auth_url = build_gmail_authorize_url(cid, &redirect_uri, &pkce.code_challenge, &pkce.state);
    if let Err(err) = open_target(&auth_url) {
        cancel.store(true, Ordering::Relaxed);
        let _ = handle.join();
        return Err(format!("Could not open browser for Google sign in: {err}"));
    }

    let max_slices = (GMAIL_OAUTH_WAIT_TIMEOUT_SECS * 1000) / LOOPBACK_SLICE_MS;
    let mut received: Option<Result<String, String>> = None;
    for _ in 0..max_slices {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        match rx.try_recv() {
            Ok(outcome) => {
                received = Some(outcome);
                break;
            }
            Err(mpsc::TryRecvError::Empty) => {
                thread::sleep(Duration::from_millis(LOOPBACK_SLICE_MS));
            }
            Err(mpsc::TryRecvError::Disconnected) => break,
        }
    }
    cancel.store(true, Ordering::Relaxed);
    let _ = handle.join();

    let code = match received {
        Some(Ok(c)) => c,
        Some(Err(err)) => return Err(err),
        None => {
            return Err("Google sign in was cancelled or timed out. Try Connect again.".into());
        }
    };

    exchange_gmail_oauth_code(
        &PluginApiEndpoints::default(),
        cid,
        client_secret,
        &code,
        &pkce.code_verifier,
        &redirect_uri,
    )
}

fn extract_api_error_detail(body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        if let Some(msg) = val
            .get("error_description")
            .and_then(|v| v.as_str())
            .or_else(|| {
                val.get("error")
                    .and_then(|e| e.get("message").or(Some(e)))
                    .and_then(|v| v.as_str())
            })
            .or_else(|| val.get("message").and_then(|v| v.as_str()))
        {
            return msg.chars().take(200).collect();
        }
    }
    body.trim().chars().take(200).collect()
}

fn sanitize_mime_header(raw: &str) -> String {
    raw.replace(['\r', '\n'], " ").trim().to_string()
}

fn validate_safe_path_segment(id: &str, field: &str) -> Result<String, String> {
    let clean = id.trim();
    if clean.is_empty()
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(format!("Invalid {field} identifier."));
    }
    Ok(clean.to_string())
}

fn decode_gmail_base64(data: &str) -> Option<String> {
    let clean: String = data.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = URL_SAFE_NO_PAD
        .decode(&clean)
        .or_else(|_| URL_SAFE.decode(&clean))
        .or_else(|_| B64_STD.decode(&clean))
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len().min(MAX_GMAIL_BODY_CHARS));
    let mut in_tag = false;
    let mut prev_ws = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if !prev_ws {
                    out.push(' ');
                    prev_ws = true;
                }
            }
            c if !in_tag => {
                if c.is_whitespace() {
                    if !prev_ws {
                        out.push(' ');
                        prev_ws = true;
                    }
                } else {
                    out.push(c);
                    prev_ws = false;
                }
            }
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .trim()
        .to_string()
}

fn extract_gmail_header(payload: &Value, name: &str) -> String {
    payload
        .get("headers")
        .and_then(|h| h.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|hdr| {
                let h_name = hdr.get("name").and_then(|v| v.as_str())?;
                if h_name.eq_ignore_ascii_case(name) {
                    hdr.get("value")
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                } else {
                    None
                }
            })
        })
        .unwrap_or_default()
}

fn extract_gmail_body_from_payload(payload: &Value) -> String {
    let mut plain_parts = Vec::new();
    let mut html_parts = Vec::new();
    collect_mime_parts(payload, &mut plain_parts, &mut html_parts);
    let raw = if !plain_parts.is_empty() {
        plain_parts.join("\n\n")
    } else if !html_parts.is_empty() {
        strip_html_tags(&html_parts.join("\n"))
    } else {
        String::new()
    };
    truncate_chars(&raw, MAX_GMAIL_BODY_CHARS)
}

fn collect_mime_parts(part: &Value, plain: &mut Vec<String>, html: &mut Vec<String>) {
    let mime = part
        .get("mimeType")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if let Some(data) = part
        .get("body")
        .and_then(|b| b.get("data"))
        .and_then(|d| d.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        if let Some(decoded) = decode_gmail_base64(data) {
            if mime.starts_with("text/plain") || mime.is_empty() {
                plain.push(decoded);
            } else if mime.starts_with("text/html") {
                html.push(decoded);
            }
        }
    }
    if let Some(parts) = part.get("parts").and_then(|p| p.as_array()) {
        for sub in parts {
            collect_mime_parts(sub, plain, html);
        }
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(max_chars).collect();
    cut.push_str("\n... [truncated]");
    cut
}

/// Real Gmail API tool: search messages and fetch metadata (`From`, `Subject`, `Date`, `snippet`).
pub fn gmail_search(
    gmail_api_base: &str,
    access_token: &str,
    query: &str,
    max_results: u32,
) -> Result<Value, String> {
    let limit = max_results.clamp(1, 20);
    let base = normalize_base(gmail_api_base);
    let list_url = format!(
        "{base}/gmail/v1/users/me/messages?q={}&maxResults={limit}",
        percent_encode(query.trim())
    );
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&list_url)
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .send()
        .map_err(|e| format!("Gmail search failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("Failed reading Gmail search response: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "Gmail search returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }

    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Gmail search JSON: {e}"))?;
    let ids: Vec<String> = val
        .get("messages")
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("id").and_then(|v| v.as_str()).map(str::to_string))
                .take(limit as usize)
                .collect()
        })
        .unwrap_or_default();

    let mut messages = Vec::with_capacity(ids.len());
    for id in ids {
        let Ok(safe_id) = validate_safe_path_segment(&id, "message_id") else {
            continue;
        };
        let meta_url = format!(
            "{base}/gmail/v1/users/me/messages/{safe_id}?format=metadata&metadataHeaders=From&metadataHeaders=Subject&metadataHeaders=Date"
        );
        let Ok(m_resp) = client
            .get(&meta_url)
            .header("Authorization", format!("Bearer {}", access_token.trim()))
            .send()
        else {
            continue;
        };
        if !m_resp.status().is_success() {
            continue;
        }
        let Ok(m_body) = m_resp.text() else {
            continue;
        };
        let Ok(m_val) = serde_json::from_str::<Value>(&m_body) else {
            continue;
        };
        let payload = m_val.get("payload").unwrap_or(&Value::Null);
        messages.push(json!({
            "id": safe_id,
            "thread_id": m_val.get("threadId").and_then(|v| v.as_str()).unwrap_or(""),
            "from": extract_gmail_header(payload, "From"),
            "subject": extract_gmail_header(payload, "Subject"),
            "date": extract_gmail_header(payload, "Date"),
            "snippet": m_val.get("snippet").and_then(|v| v.as_str()).unwrap_or(""),
        }));
    }

    Ok(json!({
        "query": query.trim(),
        "count": messages.len(),
        "messages": messages,
    }))
}

/// Real Gmail API tool: read a full message and decode its MIME text body safely.
pub fn gmail_read_message(
    gmail_api_base: &str,
    access_token: &str,
    message_id: &str,
) -> Result<Value, String> {
    let safe_id = validate_safe_path_segment(message_id, "message_id")?;
    let base = normalize_base(gmail_api_base);
    let url = format!("{base}/gmail/v1/users/me/messages/{safe_id}?format=full");
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .send()
        .map_err(|e| format!("Gmail read failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("Failed reading Gmail message response: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "Gmail read returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }

    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Gmail message JSON: {e}"))?;
    let payload = val.get("payload").unwrap_or(&Value::Null);
    let decoded_body = extract_gmail_body_from_payload(payload);
    Ok(json!({
        "id": safe_id,
        "thread_id": val.get("threadId").and_then(|v| v.as_str()).unwrap_or(""),
        "from": extract_gmail_header(payload, "From"),
        "to": extract_gmail_header(payload, "To"),
        "subject": extract_gmail_header(payload, "Subject"),
        "date": extract_gmail_header(payload, "Date"),
        "message_id_header": extract_gmail_header(payload, "Message-ID"),
        "snippet": val.get("snippet").and_then(|v| v.as_str()).unwrap_or(""),
        "body": decoded_body,
    }))
}

/// Encodes an RFC 2822 UTF-8 email into base64url (no padding) for Gmail's `/drafts` endpoint.
pub fn encode_rfc2822_draft_raw(
    to: &str,
    subject: &str,
    body: &str,
    in_reply_to: Option<&str>,
) -> Result<String, String> {
    let clean_to = sanitize_mime_header(to);
    if clean_to.is_empty() {
        return Err("Draft recipient (`to`) is required.".into());
    }
    let clean_subject = sanitize_mime_header(subject);
    let mut mime = format!(
        "To: {clean_to}\r\nSubject: {clean_subject}\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=\"UTF-8\"\r\n"
    );
    if let Some(reply_id) = in_reply_to
        .map(sanitize_mime_header)
        .filter(|s| !s.is_empty())
    {
        mime.push_str(&format!(
            "In-Reply-To: {reply_id}\r\nReferences: {reply_id}\r\n"
        ));
    }
    mime.push_str("\r\n");
    mime.push_str(body);
    Ok(URL_SAFE_NO_PAD.encode(mime.as_bytes()))
}

/// Real Gmail API tool: creates a ready-to-send Gmail draft (never sends automatically).
pub fn gmail_create_draft(
    gmail_api_base: &str,
    access_token: &str,
    to: &str,
    subject: &str,
    body_text: &str,
    thread_id: Option<&str>,
    in_reply_to: Option<&str>,
) -> Result<Value, String> {
    let raw = encode_rfc2822_draft_raw(to, subject, body_text, in_reply_to)?;
    let mut message_obj = json!({ "raw": raw });
    if let Some(tid) = thread_id.map(str::trim).filter(|s| !s.is_empty()) {
        message_obj["threadId"] = Value::String(tid.to_string());
    }
    let req_payload = json!({ "message": message_obj });

    let base = normalize_base(gmail_api_base);
    let url = format!("{base}/gmail/v1/users/me/drafts");
    let client = blocking_http_client(20)?;
    let resp = client
        .post(&url)
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .json(&req_payload)
        .send()
        .map_err(|e| format!("Gmail draft creation failed: {e}"))?;
    let status = resp.status();
    let resp_body = resp
        .text()
        .map_err(|e| format!("Failed reading Gmail draft response: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "Gmail draft creation returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&resp_body)
        ));
    }

    let val: Value =
        serde_json::from_str(&resp_body).map_err(|e| format!("Invalid Gmail draft JSON: {e}"))?;
    let draft_id = val.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let msg_id = val
        .get("message")
        .and_then(|m| m.get("id"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let resp_thread = val
        .get("message")
        .and_then(|m| m.get("threadId"))
        .and_then(|v| v.as_str())
        .or(thread_id)
        .unwrap_or("");

    Ok(json!({
        "draft_id": draft_id,
        "message_id": msg_id,
        "thread_id": resp_thread,
        "to": sanitize_mime_header(to),
        "subject": sanitize_mime_header(subject),
        "status": "draft_created",
    }))
}

/// Parses an Edel Markets plugin token / endpoint string into `(endpoint_url, optional_bearer)`.
///
/// Supported formats:
/// - `<EDEL_MCP_KEY_MAINNET>` or `op://vault/edel/key` -> default MainNet `https://mcp.edel-api.xyz/mcp`
/// - `https://mcp.edel-api.xyz/mcp|<key>`
/// - `http://127.0.0.1:8765/mcp` (or `http://127.0.0.1:8765/mcp|<key>`) for explicit custom endpoints
/// - `mainnet|<key>`
pub fn parse_edel_markets_config(raw: &str) -> (String, Option<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (DEFAULT_MARKETS_MCP_URL.to_string(), None);
    }
    if let Some((left, right)) = trimmed.split_once('|') {
        let l = left.trim();
        let r = right.trim();
        let endpoint = if l.eq_ignore_ascii_case("mainnet") || l.is_empty() {
            DEFAULT_MARKETS_MCP_URL.to_string()
        } else {
            l.to_string()
        };
        let bearer = if r.is_empty() {
            None
        } else {
            Some(r.to_string())
        };
        return (endpoint, bearer);
    }
    if trimmed.eq_ignore_ascii_case("mainnet") {
        return (DEFAULT_MARKETS_MCP_URL.to_string(), None);
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return (trimmed.to_string(), None);
    }
    (
        DEFAULT_MARKETS_MCP_URL.to_string(),
        Some(trimmed.to_string()),
    )
}

/// Parsed Figma plugin configuration supporting REST PAT (`figd_...` / `op://...`),
/// local Figma Desktop MCP (`desktop` / `http://127.0.0.1:3845/mcp`), and remote
/// Streamable HTTP Figma MCP (`https://mcp.figma.com/mcp|<token>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FigmaPluginConfig {
    RestApi {
        token: String,
    },
    McpHttp {
        endpoint_url: String,
        bearer_token: Option<String>,
        is_desktop: bool,
    },
}

fn is_loopback_http_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("http://127.0.0.1")
        || lower.starts_with("http://localhost")
        || lower.starts_with("http://[::1]")
        || lower.starts_with("https://127.0.0.1")
        || lower.starts_with("https://localhost")
}

/// Parses a Figma plugin credential / endpoint string into REST API or MCP HTTP mode.
pub fn parse_figma_config(raw: &str) -> Result<FigmaPluginConfig, String> {
    parse_figma_config_with_desktop(raw, DEFAULT_FIGMA_DESKTOP_MCP_URL)
}

fn parse_figma_config_with_desktop(
    raw: &str,
    desktop_mcp_url: &str,
) -> Result<FigmaPluginConfig, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(
            "Enter a Figma Personal Access Token (`figd_...`), `op://` reference, `desktop`, or MCP URL."
                .into(),
        );
    }
    if trimmed.eq_ignore_ascii_case("desktop") {
        return Ok(FigmaPluginConfig::McpHttp {
            endpoint_url: desktop_mcp_url.to_string(),
            bearer_token: None,
            is_desktop: true,
        });
    }
    if let Some((left, right)) = trimmed.split_once('|') {
        let lhs = left.trim();
        let rhs = right.trim();
        let bearer = (!rhs.is_empty()).then(|| rhs.to_string());
        if lhs.eq_ignore_ascii_case("desktop") {
            return Ok(FigmaPluginConfig::McpHttp {
                endpoint_url: desktop_mcp_url.to_string(),
                bearer_token: bearer,
                is_desktop: true,
            });
        }
        if lhs.starts_with("http://") || lhs.starts_with("https://") {
            return Ok(FigmaPluginConfig::McpHttp {
                endpoint_url: lhs.to_string(),
                bearer_token: bearer,
                is_desktop: is_loopback_http_url(lhs),
            });
        }
        return Err(
            "Figma MCP configuration must be `desktop`, `https://mcp.figma.com/mcp|<token>`, or a `figd_...` token."
                .into(),
        );
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Ok(FigmaPluginConfig::McpHttp {
            endpoint_url: trimmed.to_string(),
            bearer_token: None,
            is_desktop: is_loopback_http_url(trimmed),
        });
    }
    Ok(FigmaPluginConfig::RestApi {
        token: trimmed.to_string(),
    })
}

/// Extracts and validates a Figma file key from a full Figma URL (`/design/<key>/...`,
/// `/file/<key>/...`, `/board/<key>/...`, `/proto/<key>/...`, `/slides/<key>/...`,
/// including branch URLs `/design/<key>/branch/<branch_key>/...`) or a raw file key.
pub fn extract_figma_file_key(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Figma file key or URL is required.".into());
    }
    let candidate = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let without_scheme = trimmed
            .split_once("://")
            .map(|(_, rest)| rest)
            .unwrap_or(trimmed);
        let without_fragment = without_scheme.split('#').next().unwrap_or(without_scheme);
        let without_query = without_fragment
            .split('?')
            .next()
            .unwrap_or(without_fragment);
        let segments: Vec<&str> = without_query.split('/').filter(|s| !s.is_empty()).collect();
        // segments[0] is host (e.g. www.figma.com), segments[1] is kind (design|file|board|proto|slides)
        let mut extracted: Option<&str> = None;
        for (idx, seg) in segments.iter().enumerate() {
            if matches!(
                seg.to_ascii_lowercase().as_str(),
                "design" | "file" | "board" | "proto" | "slides"
            ) {
                if let Some(key) = segments.get(idx + 1) {
                    if segments
                        .get(idx + 2)
                        .is_some_and(|s| s.eq_ignore_ascii_case("branch"))
                    {
                        if let Some(branch_key) = segments.get(idx + 3) {
                            extracted = Some(*branch_key);
                            break;
                        }
                    }
                    extracted = Some(*key);
                    break;
                }
            }
        }
        extracted.ok_or_else(|| {
            "Could not extract Figma file key from URL. Expected `/design/<key>/...` or `/file/<key>/...`."
                .to_string()
        })?
    } else {
        trimmed
    };
    validate_safe_path_segment(candidate, "file_key")
}

/// Parsed Blender plugin configuration supporting local or custom TCP JSON socket
/// (`local` / `127.0.0.1:9876` / `host:port`) and Streamable HTTP Blender MCP URLs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlenderPluginConfig {
    TcpSocket {
        host: String,
        port: u16,
    },
    McpHttp {
        endpoint_url: String,
        bearer_token: Option<String>,
    },
}

fn parse_validated_host_port(raw: &str) -> Result<(String, u16), String> {
    let trimmed = raw.trim();
    let (host_part, port_str) = if let Some(rest) = trimmed.strip_prefix('[') {
        let Some((h, after)) = rest.split_once("]:") else {
            return Err("Invalid IPv6 host:port for Blender socket.".into());
        };
        (h.trim(), after.trim())
    } else {
        let Some((h, p)) = trimmed.rsplit_once(':') else {
            return Err(
                "Blender configuration must be `local`, `host:port` (e.g. `127.0.0.1:9876`), or an HTTP MCP URL."
                    .into(),
            );
        };
        (h.trim(), p.trim())
    };
    if host_part.is_empty()
        || !host_part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
    {
        return Err("Blender socket host contains disallowed characters.".into());
    }
    let port = port_str
        .parse::<u16>()
        .ok()
        .filter(|&p| p > 0)
        .ok_or_else(|| "Blender socket port must be between 1 and 65535.".to_string())?;
    Ok((host_part.to_string(), port))
}

/// Parses a Blender plugin connection string (`""`, `"local"`, `"host:port"`, or HTTP MCP URL).
pub fn parse_blender_config(raw: &str) -> Result<BlenderPluginConfig, String> {
    parse_blender_config_with_default(raw, DEFAULT_BLENDER_SOCKET_ADDR)
}

fn parse_blender_config_with_default(
    raw: &str,
    default_socket: &str,
) -> Result<BlenderPluginConfig, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("local") {
        let (host, port) = parse_validated_host_port(default_socket)?;
        return Ok(BlenderPluginConfig::TcpSocket { host, port });
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        if let Some((lhs, rhs)) = trimmed.split_once('|') {
            let url = lhs.trim();
            let tok = rhs.trim();
            return Ok(BlenderPluginConfig::McpHttp {
                endpoint_url: url.to_string(),
                bearer_token: (!tok.is_empty()).then(|| tok.to_string()),
            });
        }
        return Ok(BlenderPluginConfig::McpHttp {
            endpoint_url: trimmed.to_string(),
            bearer_token: None,
        });
    }
    let (host, port) = parse_validated_host_port(trimmed)?;
    Ok(BlenderPluginConfig::TcpSocket { host, port })
}

const MAX_BLENDER_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

/// Sends a single Blender MCP JSON socket command (`{"type": ..., "params": ...}\n`)
/// and parses the JSON response from the Blender addon socket.
pub fn blender_socket_command(
    host: &str,
    port: u16,
    command_type: &str,
    params: Value,
    timeout_secs: u64,
) -> Result<Value, String> {
    let addr_display = if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    let mut addrs = addr_display
        .to_socket_addrs()
        .map_err(|e| format!("Invalid Blender socket address `{addr_display}`: {e}"))?;
    let sock_addr = addrs
        .next()
        .ok_or_else(|| format!("Could not resolve Blender socket address `{addr_display}`."))?;

    let timeout = Duration::from_secs(timeout_secs.max(1));
    let mut stream = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(2)).map_err(|_| {
        format!(
            "Blender MCP socket is not listening on {addr_display}. Open Blender and enable the Blender MCP addon."
        )
    })?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let req = json!({
        "type": command_type,
        "params": params,
    });
    let mut line = req.to_string();
    line.push('\n');
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("Failed sending Blender command `{command_type}`: {e}"))?;
    let _ = stream.flush();

    let mut raw = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if raw.len().saturating_add(n) > MAX_BLENDER_RESPONSE_BYTES {
                    return Err("Blender MCP response exceeded 2 MiB safety limit.".into());
                }
                raw.extend_from_slice(&chunk[..n]);
                if serde_json::from_slice::<Value>(&raw).is_ok() {
                    break;
                }
            }
            Err(err)
                if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
                    && !raw.is_empty() =>
            {
                break;
            }
            Err(err) => {
                return Err(format!("Failed reading Blender response: {err}"));
            }
        }
    }
    if raw.is_empty() {
        return Err(format!(
            "Blender MCP socket at {addr_display} closed without sending a response."
        ));
    }
    let val: Value = serde_json::from_slice(&raw)
        .map_err(|e| format!("Invalid Blender MCP JSON response: {e}"))?;
    if val
        .get("status")
        .and_then(Value::as_str)
        .is_some_and(|s| s.eq_ignore_ascii_case("error"))
    {
        let msg = val
            .get("message")
            .or_else(|| val.get("error"))
            .and_then(Value::as_str)
            .unwrap_or("Blender reported an error.");
        return Err(format!("Blender error: {msg}"));
    }
    Ok(val.get("result").cloned().unwrap_or(val))
}

/// Verifies an API-token or OAuth bearer credential against the real service API.
fn verify_plugin_credential_live(
    endpoints: &PluginApiEndpoints,
    slug: &str,
    token: &str,
    use_bearer_for_linear: bool,
) -> Result<String, String> {
    let clean_token = token.trim();
    if clean_token.is_empty() {
        return Err("Enter an API token first.".into());
    }
    let client = blocking_http_client(15)?;
    let account_label = match slug.trim().to_ascii_lowercase().as_str() {
        "github" => {
            let url = format!("{}/user", normalize_base(&endpoints.github_api_base));
            let resp = client
                .get(&url)
                .header("Authorization", format!("Bearer {clean_token}"))
                .header("Accept", "application/vnd.github+json")
                .header("User-Agent", "EignaBots")
                .send()
                .map_err(|e| format!("GitHub verification failed: {e}"))?;
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(format!(
                    "GitHub rejected token (HTTP {}): {}",
                    status.as_u16(),
                    extract_api_error_detail(&body)
                ));
            }
            let val: Value = serde_json::from_str(&body)
                .map_err(|e| format!("Invalid GitHub user JSON: {e}"))?;
            val.get("login")
                .and_then(|v| v.as_str())
                .map(|login| format!("@{login}"))
                .unwrap_or_else(|| "GitHub account".into())
        }
        "stripe" => {
            let url = format!("{}/v1/balance", normalize_base(&endpoints.stripe_api_base));
            let resp = client
                .get(&url)
                .header("Authorization", format!("Bearer {clean_token}"))
                .send()
                .map_err(|e| format!("Stripe verification failed: {e}"))?;
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(format!(
                    "Stripe rejected key (HTTP {}): {}",
                    status.as_u16(),
                    extract_api_error_detail(&body)
                ));
            }
            let val: Value = serde_json::from_str(&body)
                .map_err(|e| format!("Invalid Stripe balance JSON: {e}"))?;
            let livemode = val
                .get("livemode")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if livemode {
                "Stripe Live".into()
            } else {
                "Stripe Test".into()
            }
        }
        "slack" => {
            let url = format!(
                "{}/api/auth.test",
                normalize_base(&endpoints.slack_api_base)
            );
            let resp = client
                .post(&url)
                .header("Authorization", format!("Bearer {clean_token}"))
                .send()
                .map_err(|e| format!("Slack verification failed: {e}"))?;
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(format!("Slack returned HTTP {}.", status.as_u16()));
            }
            let val: Value = serde_json::from_str(&body)
                .map_err(|e| format!("Invalid Slack auth.test JSON: {e}"))?;
            if val.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                let err_code = val
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("invalid_auth");
                return Err(format!("Slack rejected token: {err_code}"));
            }
            let team = val.get("team").and_then(|v| v.as_str()).unwrap_or("Slack");
            let user = val.get("user").and_then(|v| v.as_str()).unwrap_or("");
            if user.is_empty() {
                team.to_string()
            } else {
                format!("{team} ({user})")
            }
        }
        "linear" => {
            let url = format!("{}/graphql", normalize_base(&endpoints.linear_api_base));
            let auth_header = if use_bearer_for_linear {
                format!("Bearer {clean_token}")
            } else {
                clean_token.to_string()
            };
            let resp = client
                .post(&url)
                .header("Authorization", auth_header)
                .json(&json!({ "query": "{ viewer { name email } }" }))
                .send()
                .map_err(|e| format!("Linear verification failed: {e}"))?;
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(format!(
                    "Linear rejected key (HTTP {}): {}",
                    status.as_u16(),
                    extract_api_error_detail(&body)
                ));
            }
            let val: Value = serde_json::from_str(&body)
                .map_err(|e| format!("Invalid Linear GraphQL JSON: {e}"))?;
            if val.get("errors").is_some() {
                return Err(format!(
                    "Linear API error: {}",
                    extract_api_error_detail(&body)
                ));
            }
            val.get("data")
                .and_then(|d| d.get("viewer"))
                .and_then(|v| v.get("email").or_else(|| v.get("name")))
                .and_then(|v| v.as_str())
                .unwrap_or("Linear workspace")
                .to_string()
        }
        "whatsapp" => {
            let (waba_or_phone, bearer) = parse_whatsapp_token(clean_token)?;
            let url = format!(
                "{}/v21.0/{}?fields=display_phone_number,verified_name",
                normalize_base(&endpoints.whatsapp_api_base),
                validate_safe_path_segment(&waba_or_phone, "phone_number_id")?
            );
            let resp = client
                .get(&url)
                .header("Authorization", format!("Bearer {bearer}"))
                .send()
                .map_err(|e| {
                    redact_secrets(&format!("WhatsApp verification failed: {e}"), &[&bearer])
                })?;
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(redact_secrets(
                    &format!(
                        "WhatsApp rejected token (HTTP {}): {}",
                        status.as_u16(),
                        extract_api_error_detail(&body)
                    ),
                    &[&bearer],
                ));
            }
            let val: Value = serde_json::from_str(&body)
                .map_err(|e| format!("Invalid WhatsApp API JSON: {e}"))?;
            val.get("verified_name")
                .or_else(|| val.get("display_phone_number"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("WhatsApp ({waba_or_phone})"))
        }
        "telegram" => {
            let url = format!(
                "{}/bot{}/getMe",
                normalize_base(&endpoints.telegram_api_base),
                clean_token
            );
            let resp = client.get(&url).send().map_err(|e| {
                redact_secrets(
                    &format!("Telegram verification failed: {e}"),
                    &[clean_token],
                )
            })?;
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(redact_secrets(
                    &format!(
                        "Telegram rejected bot token (HTTP {}): {}",
                        status.as_u16(),
                        extract_api_error_detail(&body)
                    ),
                    &[clean_token],
                ));
            }
            let val: Value = serde_json::from_str(&body)
                .map_err(|e| format!("Invalid Telegram getMe JSON: {e}"))?;
            if val.get("ok").and_then(Value::as_bool) != Some(true) {
                return Err("Telegram rejected bot token.".into());
            }
            val.pointer("/result/username")
                .and_then(Value::as_str)
                .map(|u| format!("@{u}"))
                .unwrap_or_else(|| "Telegram Bot".into())
        }
        "signal" => {
            let (bridge_base, number, bearer) =
                parse_signal_config(clean_token, &endpoints.signal_api_base)?;
            let url = format!("{}/v1/about", normalize_base(&bridge_base));
            let mut req = client.get(&url);
            if let Some(ref b) = bearer {
                req = req.header("Authorization", format!("Bearer {b}"));
            }
            let resp = req.send().map_err(|e| {
                let secrets_ref: Vec<&str> = bearer.as_deref().into_iter().collect();
                redact_secrets(&format!("Signal bridge check failed: {e}"), &secrets_ref)
            })?;
            if !resp.status().is_success() {
                return Err(format!(
                    "Signal REST bridge returned HTTP {}.",
                    resp.status().as_u16()
                ));
            }
            format!("Signal ({number})")
        }
        "zernio" => {
            let url = format!("{}/accounts", normalize_base(&endpoints.zernio_api_base));
            let resp = client
                .get(&url)
                .header("Authorization", format!("Bearer {clean_token}"))
                .send()
                .map_err(|e| {
                    redact_secrets(&format!("Zernio verification failed: {e}"), &[clean_token])
                })?;
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(redact_secrets(
                    &format!(
                        "Zernio rejected key (HTTP {}): {}",
                        status.as_u16(),
                        extract_api_error_detail(&body)
                    ),
                    &[clean_token],
                ));
            }
            "Zernio workspace".to_string()
        }
        "x" => {
            let url = format!("{}/2/users/me", normalize_base(&endpoints.x_api_base));
            let resp = client
                .get(&url)
                .header("Authorization", format!("Bearer {clean_token}"))
                .send()
                .map_err(|e| {
                    redact_secrets(&format!("X verification failed: {e}"), &[clean_token])
                })?;
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(redact_secrets(
                    &format!(
                        "X rejected token (HTTP {}): {}",
                        status.as_u16(),
                        extract_api_error_detail(&body)
                    ),
                    &[clean_token],
                ));
            }
            let val: Value =
                serde_json::from_str(&body).map_err(|e| format!("Invalid X user JSON: {e}"))?;
            val.pointer("/data/username")
                .and_then(Value::as_str)
                .map(|u| format!("@{u}"))
                .unwrap_or_else(|| "X account".into())
        }
        "higgsfield" => {
            let url = format!(
                "{}/v1/models",
                normalize_base(&endpoints.higgsfield_api_base)
            );
            let resp = client
                .get(&url)
                .header("Authorization", format!("Bearer {clean_token}"))
                .send()
                .map_err(|e| {
                    redact_secrets(
                        &format!("Higgsfield verification failed: {e}"),
                        &[clean_token],
                    )
                })?;
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(redact_secrets(
                    &format!(
                        "Higgsfield rejected key (HTTP {}): {}",
                        status.as_u16(),
                        extract_api_error_detail(&body)
                    ),
                    &[clean_token],
                ));
            }
            "Higgsfield studio".to_string()
        }
        "onepassword" => {
            let vaults = op_list_vaults_with_config(
                clean_token,
                endpoints.onepassword_connect_base.as_deref(),
            )?;
            let count = vaults.get("count").and_then(Value::as_u64).unwrap_or(0);
            format!("1Password ({count} vaults)")
        }
        "edel-markets" => {
            let (endpoint, raw_bearer) = parse_edel_markets_config(clean_token);
            let resolved_bearer = match raw_bearer {
                Some(ref b) => Some(resolve_secret_value(
                    b,
                    endpoints.onepassword_connect_base.as_deref(),
                    None,
                )?),
                None => None,
            };
            let tools = StreamableHttpMcpClient::new(&endpoint)
                .with_bearer_token(resolved_bearer.clone())
                .list_tools()
                .map_err(|err| match resolved_bearer.as_deref() {
                    Some(secret) => redact_secrets(&err, &[secret]),
                    None => err,
                })?;
            let network = if endpoint.eq_ignore_ascii_case(DEFAULT_MARKETS_MCP_URL) {
                "MainNet"
            } else {
                "Custom"
            };
            format!("Edel Markets {network} ({} tools)", tools.len())
        }
        "figma" => {
            match parse_figma_config_with_desktop(clean_token, &endpoints.figma_desktop_mcp_url)? {
                FigmaPluginConfig::RestApi { token } => {
                    let resolved_tok = resolve_secret_value(
                        &token,
                        endpoints.onepassword_connect_base.as_deref(),
                        None,
                    )?;
                    let me = figma_get_me(&endpoints.figma_api_base, &resolved_tok)
                        .map_err(|err| redact_secrets(&err, &[&resolved_tok]))?;
                    let handle = me
                        .get("handle")
                        .and_then(Value::as_str)
                        .map(|s| s.trim().trim_start_matches('@'))
                        .filter(|s| !s.is_empty());
                    let email = me
                        .get("email")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    match (handle, email) {
                        (Some(h), Some(em)) => format!("Figma (@{h} · {em})"),
                        (Some(h), None) => format!("Figma (@{h})"),
                        (None, Some(em)) => format!("Figma ({em})"),
                        (None, None) => "Figma account".into(),
                    }
                }
                FigmaPluginConfig::McpHttp {
                    endpoint_url,
                    bearer_token,
                    ..
                } => {
                    let resolved_bearer = match bearer_token {
                        Some(ref b) => Some(resolve_secret_value(
                            b,
                            endpoints.onepassword_connect_base.as_deref(),
                            None,
                        )?),
                        None => None,
                    };
                    let secret_slices: Vec<&str> = resolved_bearer.as_deref().into_iter().collect();
                    let mcp = StreamableHttpMcpClient::new(&endpoint_url)
                        .with_bearer_token(resolved_bearer.clone());
                    let _ = mcp
                        .initialize()
                        .map_err(|err| redact_secrets(&err, &secret_slices))?;
                    let tools = mcp
                        .list_tools()
                        .map_err(|err| redact_secrets(&err, &secret_slices))?;
                    format!("Figma MCP ({} tools)", tools.len())
                }
            }
        }
        "blender" => {
            match parse_blender_config_with_default(clean_token, &endpoints.blender_default_socket)?
            {
                BlenderPluginConfig::TcpSocket { host, port } => {
                    let info = blender_socket_command(&host, port, "get_scene_info", json!({}), 2)?;
                    let scene_name = info
                        .get("name")
                        .or_else(|| info.get("scene_name"))
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Scene");
                    let obj_count = info
                        .get("object_count")
                        .and_then(Value::as_u64)
                        .or_else(|| {
                            info.get("objects")
                                .and_then(Value::as_array)
                                .map(|a| a.len() as u64)
                        })
                        .unwrap_or(0);
                    let noun = if obj_count == 1 { "object" } else { "objects" };
                    format!("Blender ({scene_name} · {obj_count} {noun})")
                }
                BlenderPluginConfig::McpHttp {
                    endpoint_url,
                    bearer_token,
                } => {
                    let resolved_bearer = match bearer_token {
                        Some(ref b) => Some(resolve_secret_value(
                            b,
                            endpoints.onepassword_connect_base.as_deref(),
                            None,
                        )?),
                        None => None,
                    };
                    let secret_slices: Vec<&str> = resolved_bearer.as_deref().into_iter().collect();
                    let mcp = StreamableHttpMcpClient::new(&endpoint_url)
                        .with_bearer_token(resolved_bearer.clone());
                    let _ = mcp
                        .initialize()
                        .map_err(|err| redact_secrets(&err, &secret_slices))?;
                    let tools = mcp
                        .list_tools()
                        .map_err(|err| redact_secrets(&err, &secret_slices))?;
                    format!("Blender MCP ({} tools)", tools.len())
                }
            }
        }
        other => {
            return Err(format!("Plugin `{other}` does not accept an API token."));
        }
    };
    Ok(account_label)
}

/// Verifies an API-token plugin credential (including `op://vault/item/field` references resolved
/// on demand in memory) against the real service API before sealing in PQ Vault.
/// When an `op://` reference is provided, ONLY the reference URI is stored in Vault.
pub fn verify_api_token_plugin(
    endpoints: &PluginApiEndpoints,
    slug: &str,
    token: &str,
) -> Result<PluginSecretRecord, String> {
    let raw_token = if token.trim().is_empty() && slug.trim().eq_ignore_ascii_case("blender") {
        "local"
    } else {
        token.trim()
    };
    if raw_token.is_empty() {
        return Err("Enter an API token first.".into());
    }
    let resolved = resolve_secret_value(
        raw_token,
        endpoints.onepassword_connect_base.as_deref(),
        None,
    )?;
    let account_label = verify_plugin_credential_live(endpoints, slug, &resolved, false)
        .map_err(|err| redact_secrets(&err, &[&resolved]))?;
    Ok(PluginSecretRecord {
        api_token: Some(raw_token.to_string()),
        account_label: Some(account_label),
        auth_source: Some(if is_onepassword_ref(raw_token) {
            "onepassword_ref".to_string()
        } else {
            "manual_token".to_string()
        }),
        ..Default::default()
    })
}

/// Tests an already-connected built-in plugin live (silently refreshing expired OAuth tokens).
/// Returns `(status_message, updated_record_if_changed)`.
pub fn test_connected_plugin_with_gateway(
    endpoints: &PluginApiEndpoints,
    gateway_base: Option<&str>,
    gateway_auth: Option<&CloudGatewayAuth>,
    slug: &str,
    record: &PluginSecretRecord,
) -> Result<(String, Option<PluginSecretRecord>), String> {
    let mut working = record.clone();
    let refreshed = refresh_plugin_oauth_if_needed(
        endpoints,
        gateway_base,
        gateway_auth,
        slug,
        &mut working,
        now_epoch_secs(),
    )?;
    match slug.trim().to_ascii_lowercase().as_str() {
        "gmail" | "google-workspace" => {
            let token = working
                .access_token
                .as_deref()
                .ok_or_else(|| "Google access token missing.".to_string())?;
            let email = fetch_gmail_profile(&endpoints.gmail_api_base, token)?;
            let changed = refreshed || working.account_email.as_deref() != Some(email.as_str());
            working.account_email = Some(email.clone());
            if working.account_label.is_none() {
                working.account_label = Some(email.clone());
            }
            let display = builtin_plugin_spec(slug)
                .map(|s| s.name)
                .unwrap_or("Google");
            let count = builtin_plugin_spec(slug)
                .map(|s| s.tool_names.len())
                .unwrap_or(3);
            Ok((
                format!("{display} connected as {email} ({count} tools ready)."),
                changed.then_some(working),
            ))
        }
        "google-calendar" => {
            let token = working
                .access_token
                .as_deref()
                .ok_or_else(|| "Google Calendar access token missing.".to_string())?;
            let _ = calendar_list_events(
                &endpoints.google_calendar_api_base,
                token,
                "primary",
                None,
                None,
                1,
            )?;
            let who = working
                .account_summary()
                .unwrap_or_else(|| "Google Calendar".into());
            Ok((
                format!("Google Calendar verified ({who})."),
                refreshed.then_some(working),
            ))
        }
        "google-drive" => {
            let token = working
                .access_token
                .as_deref()
                .ok_or_else(|| "Google Drive access token missing.".to_string())?;
            let _ = drive_list_folder(&endpoints.google_drive_api_base, token, "root", 1)?;
            let who = working
                .account_summary()
                .unwrap_or_else(|| "Google Drive".into());
            Ok((
                format!("Google Drive verified ({who})."),
                refreshed.then_some(working),
            ))
        }
        "google-sheets" => {
            let token = working
                .access_token
                .as_deref()
                .ok_or_else(|| "Google Sheets access token missing.".to_string())?;
            let _ = drive_search_files(
                &endpoints.google_drive_api_base,
                token,
                "mimeType='application/vnd.google-apps.spreadsheet' and trashed=false",
                1,
            );
            let who = working
                .account_summary()
                .unwrap_or_else(|| "Google Sheets".into());
            Ok((
                format!("Google Sheets verified ({who})."),
                refreshed.then_some(working),
            ))
        }
        other => {
            let raw_token = working
                .bearer_token()
                .ok_or_else(|| format!("No credentials saved for {other}."))?
                .to_string();
            let resolved = resolve_secret_value(
                &raw_token,
                endpoints.onepassword_connect_base.as_deref(),
                None,
            )?;
            let use_bearer_linear = working.is_eigna_oauth()
                || (working.access_token.is_some() && working.api_token.is_none());
            let label =
                verify_plugin_credential_live(endpoints, other, &resolved, use_bearer_linear)
                    .map_err(|err| redact_secrets(&err, &[&resolved]))?;
            let changed = refreshed || working.account_label.as_deref() != Some(label.as_str());
            working.account_label = Some(label.clone());
            Ok((
                format!("Verified {other} ({label})."),
                changed.then_some(working),
            ))
        }
    }
}

/// Tests an already-connected built-in plugin live (refreshing Gmail OAuth token if expired).
/// Returns `(status_message, updated_record_if_changed)`.
pub fn test_connected_plugin(
    endpoints: &PluginApiEndpoints,
    slug: &str,
    record: &PluginSecretRecord,
) -> Result<(String, Option<PluginSecretRecord>), String> {
    test_connected_plugin_with_gateway(endpoints, None, None, slug, record)
}

/// Discovers tools exposed by a user-added Streamable-HTTP MCP plugin (resolving `op://` bearer
/// references on demand in memory and redacting any resolved secret from errors).
pub fn discover_custom_mcp_plugin(
    endpoint_url: &str,
    bearer_token: Option<String>,
) -> Result<(Option<McpServerInfo>, Vec<McpToolDescriptor>), String> {
    discover_custom_mcp_plugin_with_connect(endpoint_url, bearer_token, None, None)
}

pub fn discover_custom_mcp_plugin_with_connect(
    endpoint_url: &str,
    bearer_token: Option<String>,
    connect_base: Option<&str>,
    connect_token: Option<&str>,
) -> Result<(Option<McpServerInfo>, Vec<McpToolDescriptor>), String> {
    let url = endpoint_url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("MCP URL must start with http:// or https://.".into());
    }
    let resolved_bearer = match bearer_token {
        Some(raw) if !raw.trim().is_empty() => {
            Some(resolve_secret_value(&raw, connect_base, connect_token)?)
        }
        _ => None,
    };
    let secret_slices: Vec<&str> = resolved_bearer.as_deref().into_iter().collect();
    let client = StreamableHttpMcpClient::new(url).with_bearer_token(resolved_bearer.clone());
    let info = client.initialize().ok();
    let tools = client
        .list_tools()
        .map_err(|err| redact_secrets(&err, &secret_slices))?;
    Ok((info, tools))
}

fn github_list_issues(
    base_url: &str,
    token: &str,
    repo: &str,
    state: &str,
    limit: u32,
) -> Result<Value, String> {
    let (owner, name) = parse_github_repo(repo)?;
    let lim = limit.clamp(1, 30);
    let st = match state.trim().to_ascii_lowercase().as_str() {
        "closed" => "closed",
        "all" => "all",
        _ => "open",
    };
    let url = format!(
        "{}/repos/{owner}/{name}/issues?state={st}&per_page={lim}",
        normalize_base(base_url)
    );
    let raw = github_get_json(&url, token)?;
    let items: Vec<Value> = raw
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter(|item| item.get("pull_request").is_none())
                .map(|item| {
                    json!({
                        "number": item.get("number"),
                        "title": item.get("title"),
                        "state": item.get("state"),
                        "user": item.get("user").and_then(|u| u.get("login")),
                        "html_url": item.get("html_url"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "repo": format!("{owner}/{name}"), "count": items.len(), "issues": items }))
}

fn github_list_prs(
    base_url: &str,
    token: &str,
    repo: &str,
    state: &str,
    limit: u32,
) -> Result<Value, String> {
    let (owner, name) = parse_github_repo(repo)?;
    let lim = limit.clamp(1, 30);
    let st = match state.trim().to_ascii_lowercase().as_str() {
        "closed" => "closed",
        "all" => "all",
        _ => "open",
    };
    let url = format!(
        "{}/repos/{owner}/{name}/pulls?state={st}&per_page={lim}",
        normalize_base(base_url)
    );
    let raw = github_get_json(&url, token)?;
    let items: Vec<Value> = raw
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|item| {
                    json!({
                        "number": item.get("number"),
                        "title": item.get("title"),
                        "state": item.get("state"),
                        "draft": item.get("draft"),
                        "user": item.get("user").and_then(|u| u.get("login")),
                        "html_url": item.get("html_url"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "repo": format!("{owner}/{name}"), "count": items.len(), "pull_requests": items }))
}

fn github_get_issue(base_url: &str, token: &str, repo: &str, number: u64) -> Result<Value, String> {
    let (owner, name) = parse_github_repo(repo)?;
    let url = format!(
        "{}/repos/{owner}/{name}/issues/{number}",
        normalize_base(base_url)
    );
    let item = github_get_json(&url, token)?;
    let body = item
        .get("body")
        .and_then(|v| v.as_str())
        .map(|s| truncate_chars(s, 6_000))
        .unwrap_or_default();
    Ok(json!({
        "repo": format!("{owner}/{name}"),
        "number": item.get("number"),
        "title": item.get("title"),
        "state": item.get("state"),
        "user": item.get("user").and_then(|u| u.get("login")),
        "html_url": item.get("html_url"),
        "body": body,
    }))
}

fn parse_github_repo(repo: &str) -> Result<(String, String), String> {
    let Some((owner, name)) = repo.trim().split_once('/') else {
        return Err("GitHub repo must be formatted as `owner/repo`.".into());
    };
    Ok((
        validate_safe_path_segment(owner, "owner")?,
        validate_safe_path_segment(name, "repo")?,
    ))
}

fn github_get_json(url: &str, token: &str) -> Result<Value, String> {
    let client = blocking_http_client(20)?;
    let resp = client
        .get(url)
        .header("Authorization", format!("Bearer {}", token.trim()))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "EignaBots")
        .send()
        .map_err(|e| format!("GitHub API request failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("Failed reading GitHub response: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "GitHub API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    serde_json::from_str(&body).map_err(|e| format!("Invalid GitHub JSON: {e}"))
}

fn stripe_list_customers(base_url: &str, token: &str, limit: u32) -> Result<Value, String> {
    let lim = limit.clamp(1, 25);
    let url = format!("{}/v1/customers?limit={lim}", normalize_base(base_url));
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", token.trim()))
        .send()
        .map_err(|e| format!("Stripe customers request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Stripe API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Stripe JSON: {e}"))?;
    let items: Vec<Value> = val
        .get("data")
        .and_then(|d| d.as_array())
        .map(|arr| {
            arr.iter()
                .map(|c| {
                    json!({
                        "id": c.get("id"),
                        "email": c.get("email"),
                        "name": c.get("name"),
                        "created": c.get("created"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "count": items.len(), "customers": items }))
}

fn stripe_list_subscriptions(
    base_url: &str,
    token: &str,
    status_filter: Option<&str>,
    limit: u32,
) -> Result<Value, String> {
    let lim = limit.clamp(1, 25);
    let mut url = format!("{}/v1/subscriptions?limit={lim}", normalize_base(base_url));
    if let Some(st) = status_filter.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str(&format!("&status={}", percent_encode(st)));
    }
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", token.trim()))
        .send()
        .map_err(|e| format!("Stripe subscriptions request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Stripe API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Stripe JSON: {e}"))?;
    let items: Vec<Value> = val
        .get("data")
        .and_then(|d| d.as_array())
        .map(|arr| {
            arr.iter()
                .map(|s| {
                    json!({
                        "id": s.get("id"),
                        "customer": s.get("customer"),
                        "status": s.get("status"),
                        "current_period_end": s.get("current_period_end"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "count": items.len(), "subscriptions": items }))
}

fn slack_list_channels(base_url: &str, token: &str, limit: u32) -> Result<Value, String> {
    let lim = limit.clamp(1, 50);
    let url = format!(
        "{}/api/conversations.list?limit={lim}&types=public_channel,private_channel",
        normalize_base(base_url)
    );
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", token.trim()))
        .send()
        .map_err(|e| format!("Slack channels request failed: {e}"))?;
    let body = resp.text().unwrap_or_default();
    let val: Value = serde_json::from_str(&body).map_err(|e| format!("Invalid Slack JSON: {e}"))?;
    if val.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        return Err(format!(
            "Slack API error: {}",
            val.get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
        ));
    }
    let channels: Vec<Value> = val
        .get("channels")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .map(|ch| {
                    json!({
                        "id": ch.get("id"),
                        "name": ch.get("name"),
                        "num_members": ch.get("num_members"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "count": channels.len(), "channels": channels }))
}

fn slack_read_channel(
    base_url: &str,
    token: &str,
    channel_id: &str,
    limit: u32,
) -> Result<Value, String> {
    let safe_ch = validate_safe_path_segment(channel_id, "channel")?;
    let lim = limit.clamp(1, 30);
    let url = format!(
        "{}/api/conversations.history?channel={safe_ch}&limit={lim}",
        normalize_base(base_url)
    );
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", token.trim()))
        .send()
        .map_err(|e| format!("Slack history request failed: {e}"))?;
    let body = resp.text().unwrap_or_default();
    let val: Value = serde_json::from_str(&body).map_err(|e| format!("Invalid Slack JSON: {e}"))?;
    if val.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        return Err(format!(
            "Slack API error: {}",
            val.get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
        ));
    }
    let messages: Vec<Value> = val
        .get("messages")
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter()
                .map(|m| {
                    json!({
                        "ts": m.get("ts"),
                        "user": m.get("user"),
                        "text": m.get("text"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "channel": safe_ch, "count": messages.len(), "messages": messages }))
}

fn linear_list_issues(
    base_url: &str,
    token: &str,
    use_bearer: bool,
    limit: u32,
) -> Result<Value, String> {
    let lim = limit.clamp(1, 30);
    let url = format!("{}/graphql", normalize_base(base_url));
    let query = format!(
        "{{ issues(first: {lim}) {{ nodes {{ id identifier title url state {{ name }} assignee {{ name }} }} }} }}"
    );
    let auth_header = if use_bearer {
        format!("Bearer {}", token.trim())
    } else {
        token.trim().to_string()
    };
    let client = blocking_http_client(20)?;
    let resp = client
        .post(&url)
        .header("Authorization", auth_header)
        .json(&json!({ "query": query }))
        .send()
        .map_err(|e| format!("Linear GraphQL request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Linear API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Linear JSON: {e}"))?;
    if val.get("errors").is_some() {
        return Err(format!(
            "Linear GraphQL error: {}",
            extract_api_error_detail(&body)
        ));
    }
    let nodes = val
        .get("data")
        .and_then(|d| d.get("issues"))
        .and_then(|i| i.get("nodes"))
        .cloned()
        .unwrap_or_else(|| json!([]));
    let count = nodes.as_array().map(Vec::len).unwrap_or(0);
    Ok(json!({ "count": count, "issues": nodes }))
}

// ── Google Workspace Tools (Calendar, Drive, Sheets) ─────────────────────────────────────────

pub fn calendar_list_events(
    base_url: &str,
    access_token: &str,
    calendar_id: &str,
    time_min: Option<&str>,
    time_max: Option<&str>,
    max_results: u32,
) -> Result<Value, String> {
    let cal = percent_encode(if calendar_id.trim().is_empty() {
        "primary"
    } else {
        calendar_id.trim()
    });
    let lim = max_results.clamp(1, 50);
    let mut url = format!(
        "{}/calendar/v3/calendars/{cal}/events?singleEvents=true&orderBy=startTime&maxResults={lim}",
        normalize_base(base_url)
    );
    if let Some(tmin) = time_min.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str(&format!("&timeMin={}", percent_encode(tmin)));
    }
    if let Some(tmax) = time_max.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str(&format!("&timeMax={}", percent_encode(tmax)));
    }
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .send()
        .map_err(|e| format!("Google Calendar list failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Google Calendar API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Google Calendar JSON: {e}"))?;
    let items: Vec<Value> = val
        .get("items")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|ev| {
                    json!({
                        "id": ev.get("id"),
                        "summary": ev.get("summary"),
                        "start": ev.get("start"),
                        "end": ev.get("end"),
                        "location": ev.get("location"),
                        "html_link": ev.get("htmlLink"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "calendar_id": calendar_id, "count": items.len(), "events": items }))
}

pub fn calendar_freebusy(
    base_url: &str,
    access_token: &str,
    time_min: &str,
    time_max: &str,
    calendar_ids: &[String],
) -> Result<Value, String> {
    let items: Vec<Value> = if calendar_ids.is_empty() {
        vec![json!({ "id": "primary" })]
    } else {
        calendar_ids.iter().map(|id| json!({ "id": id })).collect()
    };
    let url = format!("{}/calendar/v3/freeBusy", normalize_base(base_url));
    let client = blocking_http_client(20)?;
    let resp = client
        .post(&url)
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .json(&json!({
            "timeMin": time_min.trim(),
            "timeMax": time_max.trim(),
            "items": items,
        }))
        .send()
        .map_err(|e| format!("Google Calendar freebusy failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Google Calendar freeBusy returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    serde_json::from_str(&body).map_err(|e| format!("Invalid freeBusy JSON: {e}"))
}

pub fn drive_search_files(
    base_url: &str,
    access_token: &str,
    query: &str,
    max_results: u32,
) -> Result<Value, String> {
    let lim = max_results.clamp(1, 30);
    let q = if query.trim().is_empty() {
        "trashed=false".to_string()
    } else if query.contains("contains") || query.contains('=') || query.contains("in parents") {
        query.trim().to_string()
    } else {
        let escaped = query.trim().replace('\'', "\\'");
        format!("name contains '{escaped}' and trashed=false")
    };
    let url = format!(
        "{}/drive/v3/files?q={}&pageSize={lim}&fields=files(id,name,mimeType,modifiedTime,size,webViewLink)",
        normalize_base(base_url),
        percent_encode(&q)
    );
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .send()
        .map_err(|e| format!("Google Drive search failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Google Drive API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Google Drive JSON: {e}"))?;
    let files = val.get("files").cloned().unwrap_or_else(|| json!([]));
    let count = files.as_array().map(Vec::len).unwrap_or(0);
    Ok(json!({ "query": q, "count": count, "files": files }))
}

pub fn drive_list_folder(
    base_url: &str,
    access_token: &str,
    folder_id: &str,
    max_results: u32,
) -> Result<Value, String> {
    let fid = if folder_id.trim().is_empty() {
        "root".to_string()
    } else {
        validate_safe_path_segment(folder_id, "folder_id")?
    };
    let q = format!("'{fid}' in parents and trashed=false");
    drive_search_files(base_url, access_token, &q, max_results)
}

pub fn drive_read_metadata(
    base_url: &str,
    access_token: &str,
    file_id: &str,
) -> Result<Value, String> {
    let safe_id = validate_safe_path_segment(file_id, "file_id")?;
    let url = format!(
        "{}/drive/v3/files/{safe_id}?fields=id,name,mimeType,modifiedTime,size,webViewLink,description,owners",
        normalize_base(base_url)
    );
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .send()
        .map_err(|e| format!("Google Drive metadata failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Google Drive metadata returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    serde_json::from_str(&body).map_err(|e| format!("Invalid Google Drive metadata JSON: {e}"))
}

pub fn sheets_read_range(
    base_url: &str,
    access_token: &str,
    spreadsheet_id: &str,
    range: &str,
) -> Result<Value, String> {
    let safe_id = validate_safe_path_segment(spreadsheet_id, "spreadsheet_id")?;
    let clean_range = range.trim();
    if clean_range.is_empty() {
        return Err("sheets_read_range requires `range` (for example `Sheet1!A1:D20`).".into());
    }
    let url = format!(
        "{}/v4/spreadsheets/{safe_id}/values/{}",
        normalize_base(base_url),
        percent_encode(clean_range)
    );
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .send()
        .map_err(|e| format!("Google Sheets read failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Google Sheets API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    serde_json::from_str(&body).map_err(|e| format!("Invalid Google Sheets JSON: {e}"))
}

// ── Messaging Suite (WhatsApp, Telegram, Signal) & Social/Creative (Zernio, X, Higgsfield) ──

fn parse_whatsapp_token(raw: &str) -> Result<(String, String), String> {
    let trimmed = raw.trim();
    let Some((lhs, rhs)) = trimmed.split_once(':') else {
        return Err(
            "WhatsApp credentials must be formatted as `phone_number_id:access_token` (or an `op://` reference)."
                .into(),
        );
    };
    let id = lhs.trim();
    let tok = rhs.trim();
    if id.is_empty() || tok.is_empty() {
        return Err("WhatsApp phone_number_id and access_token must both be non-empty.".into());
    }
    Ok((id.to_string(), tok.to_string()))
}

fn parse_signal_config(
    raw: &str,
    default_base: &str,
) -> Result<(String, String, Option<String>), String> {
    let parts: Vec<&str> = raw.trim().split('|').map(str::trim).collect();
    match parts.as_slice() {
        [number] if number.starts_with('+') => {
            Ok((default_base.to_string(), (*number).to_string(), None))
        }
        [base, number] if (base.starts_with("http://") || base.starts_with("https://")) && !number.is_empty() => {
            Ok(((*base).to_string(), (*number).to_string(), None))
        }
        [base, number, token]
            if (base.starts_with("http://") || base.starts_with("https://"))
                && !number.is_empty() =>
        {
            Ok((
                (*base).to_string(),
                (*number).to_string(),
                (!token.is_empty()).then(|| (*token).to_string()),
            ))
        }
        _ => Err(
            "Signal configuration must be `http://127.0.0.1:8080|+number` (or `bridge_url|+number|token`)."
                .into(),
        ),
    }
}

fn whatsapp_list_templates(
    base_url: &str,
    waba_id: &str,
    access_token: &str,
    limit: u32,
) -> Result<Value, String> {
    let safe_id = validate_safe_path_segment(waba_id, "waba_id")?;
    let lim = limit.clamp(1, 50);
    let url = format!(
        "{}/v21.0/{safe_id}/message_templates?limit={lim}",
        normalize_base(base_url)
    );
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", access_token.trim()))
        .send()
        .map_err(|e| format!("WhatsApp templates request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "WhatsApp API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid WhatsApp JSON: {e}"))?;
    let data = val.get("data").cloned().unwrap_or_else(|| json!([]));
    let count = data.as_array().map(Vec::len).unwrap_or(0);
    Ok(json!({ "count": count, "templates": data }))
}

fn telegram_get_updates(
    base_url: &str,
    bot_token: &str,
    offset: Option<i64>,
    limit: u32,
) -> Result<Value, String> {
    let lim = limit.clamp(1, 50);
    let mut url = format!(
        "{}/bot{}/getUpdates?limit={lim}",
        normalize_base(base_url),
        bot_token.trim()
    );
    if let Some(off) = offset {
        url.push_str(&format!("&offset={off}"));
    }
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| redact_secrets(&format!("Telegram getUpdates failed: {e}"), &[bot_token]))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(redact_secrets(
            &format!(
                "Telegram API returned HTTP {}: {}",
                status.as_u16(),
                extract_api_error_detail(&body)
            ),
            &[bot_token],
        ));
    }
    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Telegram JSON: {e}"))?;
    let updates = val.get("result").cloned().unwrap_or_else(|| json!([]));
    let count = updates.as_array().map(Vec::len).unwrap_or(0);
    Ok(json!({ "count": count, "updates": updates }))
}

fn telegram_get_chat(base_url: &str, bot_token: &str, chat_id: &str) -> Result<Value, String> {
    let url = format!(
        "{}/bot{}/getChat?chat_id={}",
        normalize_base(base_url),
        bot_token.trim(),
        percent_encode(chat_id.trim())
    );
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| redact_secrets(&format!("Telegram getChat failed: {e}"), &[bot_token]))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(redact_secrets(
            &format!(
                "Telegram API returned HTTP {}: {}",
                status.as_u16(),
                extract_api_error_detail(&body)
            ),
            &[bot_token],
        ));
    }
    let val: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Telegram JSON: {e}"))?;
    Ok(val.get("result").cloned().unwrap_or(val))
}

fn signal_receive_messages(
    bridge_base: &str,
    number: &str,
    bearer: Option<&str>,
) -> Result<Value, String> {
    let url = format!(
        "{}/v1/receive/{}",
        normalize_base(bridge_base),
        percent_encode(number.trim())
    );
    let client = blocking_http_client(20)?;
    let mut req = client.get(&url);
    if let Some(tok) = bearer {
        req = req.header("Authorization", format!("Bearer {tok}"));
    }
    let resp = req
        .send()
        .map_err(|e| format!("Signal receive request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Signal bridge returned HTTP {}.", status.as_u16()));
    }
    let messages: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Signal JSON: {e}"))?;
    let count = messages.as_array().map(Vec::len).unwrap_or(0);
    Ok(json!({ "account": number, "count": count, "messages": messages }))
}

fn signal_list_groups(
    bridge_base: &str,
    number: &str,
    bearer: Option<&str>,
) -> Result<Value, String> {
    let url = format!(
        "{}/v1/groups/{}",
        normalize_base(bridge_base),
        percent_encode(number.trim())
    );
    let client = blocking_http_client(20)?;
    let mut req = client.get(&url);
    if let Some(tok) = bearer {
        req = req.header("Authorization", format!("Bearer {tok}"));
    }
    let resp = req
        .send()
        .map_err(|e| format!("Signal list groups failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Signal bridge returned HTTP {}.", status.as_u16()));
    }
    let groups: Value =
        serde_json::from_str(&body).map_err(|e| format!("Invalid Signal JSON: {e}"))?;
    let count = groups.as_array().map(Vec::len).unwrap_or(0);
    Ok(json!({ "account": number, "count": count, "groups": groups }))
}

fn zernio_get_json(base_url: &str, path: &str, token: &str) -> Result<Value, String> {
    let url = format!("{}{path}", normalize_base(base_url));
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", token.trim()))
        .send()
        .map_err(|e| format!("Zernio API request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Zernio API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    serde_json::from_str(&body).map_err(|e| format!("Invalid Zernio JSON: {e}"))
}

fn x_get_json(url: &str, token: &str) -> Result<Value, String> {
    let client = blocking_http_client(20)?;
    let resp = client
        .get(url)
        .header("Authorization", format!("Bearer {}", token.trim()))
        .send()
        .map_err(|e| format!("X API request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "X API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    serde_json::from_str(&body).map_err(|e| format!("Invalid X API JSON: {e}"))
}

fn higgsfield_request(
    base_url: &str,
    method: &str,
    path: &str,
    token: &str,
    body_json: Option<Value>,
) -> Result<Value, String> {
    let url = format!("{}{path}", normalize_base(base_url));
    let client = blocking_http_client(30)?;
    let mut req = match method {
        "POST" => client.post(&url),
        _ => client.get(&url),
    }
    .header("Authorization", format!("Bearer {}", token.trim()));
    if let Some(payload) = body_json {
        req = req.json(&payload);
    }
    let resp = req
        .send()
        .map_err(|e| format!("Higgsfield API request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Higgsfield API returned HTTP {}: {}",
            status.as_u16(),
            extract_api_error_detail(&body)
        ));
    }
    serde_json::from_str(&body).map_err(|e| format!("Invalid Higgsfield JSON: {e}"))
}

// ── Figma REST API v1 Helpers ───────────────────────────────────────────────────────────────

fn figma_get_json(base_url: &str, path: &str, token: &str) -> Result<Value, String> {
    let url = format!("{}{path}", normalize_base(base_url));
    let client = blocking_http_client(20)?;
    let resp = client
        .get(&url)
        .header("X-Figma-Token", token.trim())
        .send()
        .map_err(|e| redact_secrets(&format!("Figma API request failed: {e}"), &[token]))?;
    let status = resp.status();
    let body = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(redact_secrets(
            &format!(
                "Figma API returned HTTP {}: {}",
                status.as_u16(),
                extract_api_error_detail(&body)
            ),
            &[token],
        ));
    }
    serde_json::from_str(&body).map_err(|e| format!("Invalid Figma API JSON: {e}"))
}

pub fn figma_get_me(base_url: &str, token: &str) -> Result<Value, String> {
    figma_get_json(base_url, "/v1/me", token)
}

pub fn figma_get_file(
    base_url: &str,
    token: &str,
    file_key_or_url: &str,
    depth: u32,
    ids: Option<&str>,
) -> Result<Value, String> {
    let key = extract_figma_file_key(file_key_or_url)?;
    let depth_clamped = depth.clamp(1, 5);
    let mut path = format!("/v1/files/{key}?depth={depth_clamped}");
    if let Some(node_ids) = ids.map(str::trim).filter(|s| !s.is_empty()) {
        path.push_str(&format!("&ids={}", percent_encode(node_ids)));
    }
    let raw = figma_get_json(base_url, &path, token)?;
    let pages: Vec<Value> = raw
        .pointer("/document/children")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .take(40)
                .map(|page| {
                    let frames: Vec<Value> = page
                        .get("children")
                        .and_then(Value::as_array)
                        .map(|kids| {
                            kids.iter()
                                .take(30)
                                .map(|node| {
                                    json!({
                                        "id": node.get("id"),
                                        "name": node.get("name"),
                                        "type": node.get("type"),
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    json!({
                        "id": page.get("id"),
                        "name": page.get("name"),
                        "type": page.get("type"),
                        "children_count": page.get("children").and_then(Value::as_array).map(Vec::len).unwrap_or(0),
                        "children": frames,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({
        "file_key": key,
        "name": raw.get("name").and_then(Value::as_str).unwrap_or(""),
        "last_modified": raw.get("lastModified"),
        "version": raw.get("version"),
        "pages_count": pages.len(),
        "pages": pages,
    }))
}

pub fn figma_get_file_components(
    base_url: &str,
    token: &str,
    file_key_or_url: &str,
) -> Result<Value, String> {
    let key = extract_figma_file_key(file_key_or_url)?;
    let raw = figma_get_json(base_url, &format!("/v1/files/{key}/components"), token)?;
    let components: Vec<Value> = raw
        .pointer("/meta/components")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .take(100)
                .map(|c| {
                    json!({
                        "key": c.get("key"),
                        "node_id": c.get("node_id"),
                        "name": c.get("name"),
                        "description": c.get("description"),
                        "containing_frame": c.pointer("/containing_frame/name"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({
        "file_key": key,
        "count": components.len(),
        "components": components,
    }))
}

pub fn figma_export_images(
    base_url: &str,
    token: &str,
    file_key_or_url: &str,
    ids: &str,
    format: &str,
    scale: f64,
) -> Result<Value, String> {
    let key = extract_figma_file_key(file_key_or_url)?;
    let clean_ids = ids.trim();
    if clean_ids.is_empty() {
        return Err("figma_export_images requires `ids` (comma-separated node IDs).".into());
    }
    let fmt = match format.trim().to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "jpg",
        "svg" => "svg",
        "pdf" => "pdf",
        _ => "png",
    };
    let clamped_scale = if scale.is_finite() {
        scale.clamp(0.01, 4.0)
    } else {
        2.0
    };
    let path = format!(
        "/v1/images/{key}?ids={}&format={fmt}&scale={clamped_scale}",
        percent_encode(clean_ids)
    );
    let raw = figma_get_json(base_url, &path, token)?;
    Ok(json!({
        "file_key": key,
        "format": fmt,
        "scale": clamped_scale,
        "images": raw.get("images").cloned().unwrap_or_else(|| json!({})),
        "err": raw.get("err").cloned().unwrap_or(Value::Null),
    }))
}

pub fn figma_list_comments(
    base_url: &str,
    token: &str,
    file_key_or_url: &str,
) -> Result<Value, String> {
    let key = extract_figma_file_key(file_key_or_url)?;
    let raw = figma_get_json(base_url, &format!("/v1/files/{key}/comments"), token)?;
    let comments: Vec<Value> = raw
        .get("comments")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .take(80)
                .map(|c| {
                    json!({
                        "id": c.get("id"),
                        "message": c.get("message"),
                        "user": c.pointer("/user/handle"),
                        "created_at": c.get("created_at"),
                        "resolved_at": c.get("resolved_at"),
                        "parent_id": c.get("parent_id"),
                        "node_id": c.pointer("/client_meta/node_id"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({
        "file_key": key,
        "count": comments.len(),
        "comments": comments,
    }))
}

// ── 1Password Metadata-Only Tools (ZERO raw secret values EVER returned to LLM!) ────────────

fn parse_onepassword_plugin_config(
    raw: &str,
    override_connect_base: Option<&str>,
) -> (Option<String>, Option<String>) {
    let trimmed = raw.trim();
    if let Some((base, tok)) = trimmed.split_once('|') {
        let b = base.trim();
        let t = tok.trim();
        if (b.starts_with("http://") || b.starts_with("https://")) && !t.is_empty() {
            return (Some(b.to_string()), Some(t.to_string()));
        }
    }
    let host = override_connect_base
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            std::env::var("OP_CONNECT_HOST")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
    let tok = if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("local") {
        Some(trimmed.to_string())
    } else {
        std::env::var("OP_CONNECT_TOKEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    (host, tok)
}

/// Lists 1Password vaults (metadata ONLY: `id` and `name`, zero secret values).
pub fn op_list_vaults_with_config(
    plugin_token: &str,
    override_connect_base: Option<&str>,
) -> Result<Value, String> {
    let (connect_base, connect_token) =
        parse_onepassword_plugin_config(plugin_token, override_connect_base);
    if let (Some(base), Some(tok)) = (connect_base, connect_token) {
        let url = format!("{}/v1/vaults", normalize_base(&base));
        let client = blocking_http_client(15)?;
        let resp = client
            .get(&url)
            .header("Authorization", format!("Bearer {tok}"))
            .send()
            .map_err(|e| redact_secrets(&format!("1Password Connect error: {e}"), &[&tok]))?;
        if !resp.status().is_success() {
            return Err(format!(
                "1Password Connect returned HTTP {} listing vaults.",
                resp.status().as_u16()
            ));
        }
        let raw: Value = serde_json::from_str(&resp.text().unwrap_or_default())
            .map_err(|e| format!("Invalid 1Password vaults JSON: {e}"))?;
        let vaults: Vec<Value> = raw
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|v| {
                        json!({
                            "id": v.get("id").and_then(Value::as_str).unwrap_or(""),
                            "name": v.get("name").and_then(Value::as_str).unwrap_or(""),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        return Ok(json!({ "count": vaults.len(), "vaults": vaults }));
    }

    let mut cmd = std::process::Command::new("op");
    cmd.args(["vault", "list", "--format=json"]);
    configure_background_command(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("1Password CLI (`op`) unavailable: {e}"))?;
    if !out.status.success() {
        return Err("1Password CLI returned an error listing vaults.".into());
    }
    let raw: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Invalid `op vault list` JSON: {e}"))?;
    let vaults: Vec<Value> = raw
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|v| {
                    json!({
                        "id": v.get("id").and_then(Value::as_str).unwrap_or(""),
                        "name": v.get("name").and_then(Value::as_str).unwrap_or(""),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({ "count": vaults.len(), "vaults": vaults }))
}

/// Lists 1Password items in a vault returning ONLY vault names, item titles, field labels,
/// and `op://vault/item/field` reference URIs. Raw secret values are NEVER returned.
pub fn op_list_items_with_config(
    plugin_token: &str,
    override_connect_base: Option<&str>,
    vault_name_or_id: Option<&str>,
) -> Result<Value, String> {
    let (connect_base, connect_token) =
        parse_onepassword_plugin_config(plugin_token, override_connect_base);
    if let (Some(base), Some(tok)) = (connect_base, connect_token) {
        let vaults_res = op_list_vaults_with_config(plugin_token, Some(&base))?;
        let vaults = vaults_res
            .get("vaults")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let target_vault = match vault_name_or_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(want) => vaults.into_iter().find(|v| {
                let id = v.get("id").and_then(Value::as_str).unwrap_or("");
                let name = v.get("name").and_then(Value::as_str).unwrap_or("");
                id.eq_ignore_ascii_case(want) || name.eq_ignore_ascii_case(want)
            }),
            None => vaults.into_iter().next(),
        }
        .ok_or_else(|| "No matching 1Password vault found.".to_string())?;

        let vid = target_vault
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let vname = target_vault
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(vid);
        let url = format!(
            "{}/v1/vaults/{}/items",
            normalize_base(&base),
            percent_encode(vid)
        );
        let client = blocking_http_client(15)?;
        let resp = client
            .get(&url)
            .header("Authorization", format!("Bearer {tok}"))
            .send()
            .map_err(|e| {
                redact_secrets(&format!("1Password items request failed: {e}"), &[&tok])
            })?;
        if !resp.status().is_success() {
            return Err(format!(
                "1Password Connect returned HTTP {} listing items.",
                resp.status().as_u16()
            ));
        }
        let raw_items: Value = serde_json::from_str(&resp.text().unwrap_or_default())
            .map_err(|e| format!("Invalid 1Password items JSON: {e}"))?;
        let items: Vec<Value> =
            raw_items
                .as_array()
                .map(|arr| {
                    arr.iter()
                    .take(50)
                    .map(|it| {
                        let title = it.get("title").and_then(Value::as_str).unwrap_or("Untitled");
                        let field_labels: Vec<Value> = it
                            .get("fields")
                            .and_then(Value::as_array)
                            .map(|flds| {
                                flds.iter()
                                    .filter_map(|f| {
                                        let label = f
                                            .get("label")
                                            .or_else(|| f.get("id"))
                                            .and_then(Value::as_str)?
                                            .trim();
                                        if label.is_empty() {
                                            return None;
                                        }
                                        // NEVER read or include `value`!
                                        Some(json!({
                                            "label": label,
                                            "reference": format!("op://{vname}/{title}/{label}"),
                                        }))
                                    })
                                    .collect()
                            })
                            .unwrap_or_else(|| {
                                vec![json!({
                                    "label": "credential",
                                    "reference": format!("op://{vname}/{title}/credential"),
                                })]
                            });
                        json!({
                            "id": it.get("id").and_then(Value::as_str).unwrap_or(""),
                            "title": title,
                            "vault": vname,
                            "category": it.get("category").and_then(Value::as_str).unwrap_or(""),
                            "fields": field_labels,
                        })
                    })
                    .collect()
                })
                .unwrap_or_default();
        return Ok(json!({
            "vault": vname,
            "count": items.len(),
            "items": items,
            "note": "Metadata only. Use the op:// references in plugin configuration; raw secret values are never exposed."
        }));
    }

    let mut cmd = std::process::Command::new("op");
    cmd.args(["item", "list", "--format=json"]);
    if let Some(v) = vault_name_or_id.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.args(["--vault", v]);
    }
    configure_background_command(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("1Password CLI (`op`) unavailable: {e}"))?;
    if !out.status.success() {
        return Err("1Password CLI returned an error listing items.".into());
    }
    let raw_items: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Invalid `op item list` JSON: {e}"))?;
    let items: Vec<Value> = raw_items
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(50)
                .map(|it| {
                    let title = it
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("Untitled");
                    let vname = it
                        .pointer("/vault/name")
                        .and_then(Value::as_str)
                        .or(vault_name_or_id)
                        .unwrap_or("Private");
                    json!({
                        "id": it.get("id").and_then(Value::as_str).unwrap_or(""),
                        "title": title,
                        "vault": vname,
                        "category": it.get("category").and_then(Value::as_str).unwrap_or(""),
                        "reference_template": format!("op://{vname}/{title}/credential"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(json!({
        "count": items.len(),
        "items": items,
        "note": "Metadata only. Raw secret values are never returned."
    }))
}

/// Evaluates whether a plugin tool is destructive or sends external communications and therefore
/// MUST be blocked pending explicit human approval in `"Needs you"`.
pub fn is_destructive_plugin_tool(
    tool_name: &str,
    custom_descriptor: Option<&McpToolDescriptor>,
) -> bool {
    if requires_human_approval(tool_name, custom_descriptor) {
        return true;
    }
    let lower = tool_name.trim().to_ascii_lowercase();
    if lower == "gmail_create_draft" {
        return false;
    }
    matches!(
        lower.as_str(),
        "calendar_create_event"
            | "sheets_append_row"
            | "sheets_update_range"
            | "whatsapp_send_message"
            | "telegram_send_message"
            | "signal_send_message"
            | "zernio_schedule_post"
            | "x_create_post"
            | "higgsfield_generate_video"
            | "figma_post_comment"
            | "blender_execute_code"
    ) || lower.contains("send_email")
        || lower.contains("gmail_send")
        || lower.contains("send_message")
        || lower.contains("post_message")
        || lower.contains("post_comment")
        || lower.contains("execute_code")
        || lower.contains("execute_blender_code")
        || lower.contains("schedule_post")
        || lower.contains("create_post")
        || lower.contains("create_event")
        || lower.contains("append_row")
        || lower.contains("update_range")
        || lower.contains("generate_video")
        || lower.contains("delete_")
        || lower.contains("remove_")
        || lower.contains("refund")
        || lower.contains("charge")
        || lower.contains("merge_pr")
        || lower.contains("close_issue")
}

/// Sanitizes a custom MCP `(slug, tool_name)` pair into an OpenAI-safe function name (`[a-zA-Z0-9_-]{1,64}`).
pub fn custom_mcp_openai_tool_name(plugin_slug: &str, tool_name: &str) -> String {
    let clean = |s: &str| -> String {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    let raw = format!("mcp__{}__{}", clean(plugin_slug), clean(tool_name));
    raw.chars().take(64).collect()
}

fn builtin_tool_schemas_for(slug: &str) -> Vec<Value> {
    match slug.trim().to_ascii_lowercase().as_str() {
        "google-workspace" => {
            let mut all = Vec::new();
            all.extend(builtin_tool_schemas_for("gmail"));
            all.extend(builtin_tool_schemas_for("google-calendar"));
            all.extend(builtin_tool_schemas_for("google-drive"));
            all.extend(builtin_tool_schemas_for("google-sheets"));
            all
        }
        "gmail" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "gmail_search",
                    "description": "Search a connected Gmail inbox using standard Gmail search syntax and return message metadata. Pass optional `account` label or email when multiple accounts are connected.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "query": { "type": "string", "description": "Gmail search query string" },
                            "max_results": { "type": "integer", "description": "Max messages to return (1-20, default 10)" },
                            "account": { "type": "string", "description": "Optional connected Gmail account label or email (e.g. personal, eigna, studio)" }
                        },
                        "required": ["query"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "gmail_read_message",
                    "description": "Read the full headers and decoded text body of a Gmail message by its message ID.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "message_id": { "type": "string", "description": "Gmail message ID returned by gmail_search" },
                            "account": { "type": "string", "description": "Optional connected Gmail account label or email" }
                        },
                        "required": ["message_id"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "gmail_create_draft",
                    "description": "Create a ready-to-send Gmail draft (never sends email automatically). Include thread_id and in_reply_to when replying to an existing thread.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "to": { "type": "string", "description": "Recipient email address" },
                            "subject": { "type": "string", "description": "Email subject line" },
                            "body": { "type": "string", "description": "Plain-text UTF-8 email body" },
                            "thread_id": { "type": "string", "description": "Optional Gmail threadId to attach the reply draft to" },
                            "in_reply_to": { "type": "string", "description": "Optional Message-ID header of the message being replied to" },
                            "account": { "type": "string", "description": "Optional connected Gmail account label or email" }
                        },
                        "required": ["to", "subject", "body"]
                    }
                }
            }),
        ],
        "google-calendar" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "calendar_list_events",
                    "description": "List upcoming events from Google Calendar.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "calendar_id": { "type": "string", "description": "Calendar ID (default `primary`)" },
                            "time_min": { "type": "string", "description": "Optional RFC-3339 lower bound" },
                            "time_max": { "type": "string", "description": "Optional RFC-3339 upper bound" },
                            "max_results": { "type": "integer", "description": "Max events (1-50)" },
                            "account": { "type": "string", "description": "Optional Google account label or email" }
                        }
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "calendar_freebusy",
                    "description": "Query Google Calendar free/busy intervals across one or more calendars.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "time_min": { "type": "string", "description": "RFC-3339 start timestamp" },
                            "time_max": { "type": "string", "description": "RFC-3339 end timestamp" },
                            "calendar_ids": { "type": "array", "items": { "type": "string" }, "description": "Optional list of calendar IDs" },
                            "account": { "type": "string", "description": "Optional Google account label or email" }
                        },
                        "required": ["time_min", "time_max"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "calendar_create_event",
                    "description": "Propose a new Google Calendar event (always requires human approval in Needs you).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "summary": { "type": "string", "description": "Event title" },
                            "start": { "type": "string", "description": "RFC-3339 start time" },
                            "end": { "type": "string", "description": "RFC-3339 end time" },
                            "calendar_id": { "type": "string", "description": "Optional calendar ID" },
                            "description": { "type": "string", "description": "Optional event notes" },
                            "account": { "type": "string", "description": "Optional Google account label or email" }
                        },
                        "required": ["summary", "start", "end"]
                    }
                }
            }),
        ],
        "google-drive" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "drive_search_files",
                    "description": "Search Google Drive files by filename or Drive query syntax (read-only).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "query": { "type": "string", "description": "Search term or Drive query" },
                            "max_results": { "type": "integer", "description": "Max files (1-30)" },
                            "account": { "type": "string", "description": "Optional Google account label or email" }
                        },
                        "required": ["query"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "drive_list_folder",
                    "description": "List files inside a Google Drive folder by folder ID (default `root`).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "folder_id": { "type": "string", "description": "Google Drive folder ID (default `root`)" },
                            "max_results": { "type": "integer", "description": "Max files (1-30)" },
                            "account": { "type": "string", "description": "Optional Google account label or email" }
                        }
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "drive_read_metadata",
                    "description": "Read metadata for a Google Drive file by file ID.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "file_id": { "type": "string", "description": "Google Drive file ID" },
                            "account": { "type": "string", "description": "Optional Google account label or email" }
                        },
                        "required": ["file_id"]
                    }
                }
            }),
        ],
        "google-sheets" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "sheets_read_range",
                    "description": "Read cell values from a Google Sheet range (for example `Sheet1!A1:D20`).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "spreadsheet_id": { "type": "string", "description": "Google Spreadsheet ID" },
                            "range": { "type": "string", "description": "A1 range notation" },
                            "account": { "type": "string", "description": "Optional Google account label or email" }
                        },
                        "required": ["spreadsheet_id", "range"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "sheets_append_row",
                    "description": "Append a row to a Google Sheet (requires human approval in Needs you).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "spreadsheet_id": { "type": "string" },
                            "range": { "type": "string" },
                            "values": { "type": "array", "items": { "type": "string" } },
                            "account": { "type": "string" }
                        },
                        "required": ["spreadsheet_id", "range", "values"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "sheets_update_range",
                    "description": "Update cells in a Google Sheet range (requires human approval in Needs you).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "spreadsheet_id": { "type": "string" },
                            "range": { "type": "string" },
                            "values": { "type": "array", "items": { "type": "array", "items": { "type": "string" } } },
                            "account": { "type": "string" }
                        },
                        "required": ["spreadsheet_id", "range", "values"]
                    }
                }
            }),
        ],
        "whatsapp" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "whatsapp_list_templates",
                    "description": "List approved WhatsApp Business message templates.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "waba_id": { "type": "string", "description": "Optional WhatsApp Business Account ID" },
                            "limit": { "type": "integer", "description": "Max templates (1-50)" }
                        }
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "whatsapp_send_message",
                    "description": "Propose sending a WhatsApp Business message (always requires Needs you human approval).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "to": { "type": "string", "description": "Recipient phone number in international format" },
                            "body": { "type": "string", "description": "Message text" },
                            "template_name": { "type": "string", "description": "Optional approved template name" }
                        },
                        "required": ["to", "body"]
                    }
                }
            }),
        ],
        "telegram" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "telegram_get_updates",
                    "description": "Fetch recent Telegram Bot updates (read-only; never joins groups).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "offset": { "type": "integer" },
                            "limit": { "type": "integer" }
                        }
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "telegram_get_chat",
                    "description": "Inspect metadata for a Telegram chat by chat_id.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "chat_id": { "type": "string" }
                        },
                        "required": ["chat_id"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "telegram_send_message",
                    "description": "Propose sending a Telegram message (always requires Needs you human approval).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "chat_id": { "type": "string" },
                            "text": { "type": "string" }
                        },
                        "required": ["chat_id", "text"]
                    }
                }
            }),
        ],
        "signal" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "signal_receive_messages",
                    "description": "Receive pending Signal messages via signal-cli-rest-api.",
                    "parameters": { "type": "object", "properties": {} }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "signal_list_groups",
                    "description": "List Signal groups visible to the connected account.",
                    "parameters": { "type": "object", "properties": {} }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "signal_send_message",
                    "description": "Propose sending a Signal message (always requires Needs you human approval).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "recipients": { "type": "array", "items": { "type": "string" } },
                            "message": { "type": "string" }
                        },
                        "required": ["recipients", "message"]
                    }
                }
            }),
        ],
        "zernio" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "zernio_list_accounts",
                    "description": "List social publishing accounts connected in Zernio.",
                    "parameters": { "type": "object", "properties": {} }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "zernio_list_queue_slots",
                    "description": "List upcoming Zernio queue slots.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "profile_id": { "type": "string" }
                        }
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "zernio_schedule_post",
                    "description": "Propose scheduling a social post in Zernio (always requires Needs you human approval).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "content": { "type": "string" },
                            "platforms": { "type": "array", "items": { "type": "string" } },
                            "scheduled_for": { "type": "string" }
                        },
                        "required": ["content", "platforms"]
                    }
                }
            }),
        ],
        "x" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "x_search_recent",
                    "description": "Search recent public posts on X via API v2.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "query": { "type": "string" },
                            "max_results": { "type": "integer" }
                        },
                        "required": ["query"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "x_get_user_tweets",
                    "description": "Read recent posts for an X user ID via API v2.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "user_id": { "type": "string" },
                            "max_results": { "type": "integer" }
                        },
                        "required": ["user_id"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "x_create_post",
                    "description": "Propose publishing a post on X (always requires Needs you human approval).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "text": { "type": "string" },
                            "reply_to_tweet_id": { "type": "string" }
                        },
                        "required": ["text"]
                    }
                }
            }),
        ],
        "higgsfield" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "higgsfield_list_models",
                    "description": "List available creative models in Higgsfield.",
                    "parameters": { "type": "object", "properties": {} }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "higgsfield_generate_image",
                    "description": "Submit an image generation job to Higgsfield.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "prompt": { "type": "string" },
                            "model": { "type": "string" },
                            "aspect_ratio": { "type": "string" }
                        },
                        "required": ["prompt"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "higgsfield_generate_video",
                    "description": "Propose a Higgsfield video generation job (always requires Needs you human approval).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "prompt": { "type": "string" },
                            "image_url": { "type": "string" },
                            "model": { "type": "string" },
                            "duration_secs": { "type": "integer" }
                        },
                        "required": ["prompt"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "higgsfield_get_job",
                    "description": "Check status and output URLs of a Higgsfield generation job.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "job_id": { "type": "string" }
                        },
                        "required": ["job_id"]
                    }
                }
            }),
        ],
        "figma" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "figma_get_me",
                    "description": "Return the authenticated Figma account handle, email, and user ID.",
                    "parameters": { "type": "object", "properties": {} }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "figma_get_file",
                    "description": "Inspect a Figma file's pages and top-level frames. Accepts a raw file key or a full Figma design/file URL.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "file_key": { "type": "string", "description": "Figma file key or full https://www.figma.com/design/<key>/... URL" },
                            "depth": { "type": "integer", "description": "Tree traversal depth (1-5, default 2)" },
                            "ids": { "type": "string", "description": "Optional comma-separated node IDs to inspect" }
                        },
                        "required": ["file_key"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "figma_get_file_components",
                    "description": "List published and local design system components in a Figma file.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "file_key": { "type": "string", "description": "Figma file key or full Figma URL" }
                        },
                        "required": ["file_key"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "figma_export_images",
                    "description": "Render and return image export URLs for specific Figma node IDs.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "file_key": { "type": "string", "description": "Figma file key or full Figma URL" },
                            "ids": { "type": "string", "description": "Comma-separated Figma node IDs (e.g. 1:2,1:3)" },
                            "format": { "type": "string", "description": "Image format: png, jpg, svg, or pdf (default png)" },
                            "scale": { "type": "number", "description": "Export scale between 0.01 and 4.0 (default 2)" }
                        },
                        "required": ["file_key", "ids"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "figma_list_comments",
                    "description": "List review comments on a Figma file.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "file_key": { "type": "string", "description": "Figma file key or full Figma URL" }
                        },
                        "required": ["file_key"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "figma_post_comment",
                    "description": "Propose posting a comment on a Figma file (always requires Needs you human approval).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "file_key": { "type": "string", "description": "Figma file key or full Figma URL" },
                            "message": { "type": "string", "description": "Comment body text" },
                            "node_id": { "type": "string", "description": "Optional target node ID" },
                            "parent_id": { "type": "string", "description": "Optional parent comment ID to reply to" }
                        },
                        "required": ["file_key", "message"]
                    }
                }
            }),
        ],
        "blender" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "blender_get_scene_info",
                    "description": "Inspect the active Blender 3D scene name, object list, camera, lighting, and render settings.",
                    "parameters": { "type": "object", "properties": {} }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "blender_get_object_info",
                    "description": "Inspect transforms, mesh bounds, modifiers, and materials for a named object in Blender.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string", "description": "Exact object name in the active Blender scene" }
                        },
                        "required": ["name"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "blender_get_viewport_screenshot",
                    "description": "Capture a preview screenshot of the current Blender 3D viewport.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "max_size": { "type": "integer", "description": "Max width/height in pixels (128-2048, default 800)" }
                        }
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "blender_execute_code",
                    "description": "Propose running a Blender Python (bpy) script inside Blender (always requires Needs you human approval).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "code": { "type": "string", "description": "Python bpy script to execute inside Blender" }
                        },
                        "required": ["code"]
                    }
                }
            }),
        ],
        "onepassword" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "op_list_vaults",
                    "description": "List 1Password vault names and IDs (metadata only; never returns secret values).",
                    "parameters": { "type": "object", "properties": {} }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "op_list_items",
                    "description": "List 1Password item titles, field labels, and op:// reference URIs (metadata only; zero raw secret values ever returned).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "vault": { "type": "string", "description": "Optional vault name or ID" }
                        }
                    }
                }
            }),
        ],
        "github" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "github_list_issues",
                    "description": "List issues in a GitHub repository (`owner/repo`).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "repo": { "type": "string", "description": "Repository in `owner/repo` format" },
                            "state": { "type": "string", "description": "open, closed, or all" },
                            "limit": { "type": "integer", "description": "Max issues (1-30)" }
                        },
                        "required": ["repo"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "github_list_prs",
                    "description": "List pull requests in a GitHub repository (`owner/repo`).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "repo": { "type": "string", "description": "Repository in `owner/repo` format" },
                            "state": { "type": "string", "description": "open, closed, or all" },
                            "limit": { "type": "integer", "description": "Max pull requests (1-30)" }
                        },
                        "required": ["repo"]
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "github_get_issue",
                    "description": "Read a single GitHub issue by number in `owner/repo`.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "repo": { "type": "string", "description": "Repository in `owner/repo` format" },
                            "number": { "type": "integer", "description": "Issue number" }
                        },
                        "required": ["repo", "number"]
                    }
                }
            }),
        ],
        "stripe" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "stripe_list_customers",
                    "description": "List recent Stripe customers (read-only).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "limit": { "type": "integer", "description": "Max customers (1-25)" }
                        }
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "stripe_list_subscriptions",
                    "description": "List Stripe subscriptions (read-only).",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "status": { "type": "string", "description": "Optional status filter (active, past_due, trialing, canceled)" },
                            "limit": { "type": "integer", "description": "Max subscriptions (1-25)" }
                        }
                    }
                }
            }),
        ],
        "slack" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "slack_list_channels",
                    "description": "List Slack channels visible to the connected Bot token.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "limit": { "type": "integer", "description": "Max channels (1-50)" }
                        }
                    }
                }
            }),
            json!({
                "type": "function",
                "function": {
                    "name": "slack_read_channel",
                    "description": "Read recent messages from a Slack channel by channel ID.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "channel": { "type": "string", "description": "Slack channel ID (e.g. C01234567)" },
                            "limit": { "type": "integer", "description": "Max messages (1-30)" }
                        },
                        "required": ["channel"]
                    }
                }
            }),
        ],
        "linear" => vec![json!({
            "type": "function",
            "function": {
                "name": "linear_list_issues",
                "description": "List recent Linear issues from the connected workspace.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": { "type": "integer", "description": "Max issues (1-30)" }
                    }
                }
            }
        })],
        _ => Vec::new(),
    }
}

/// Emits standard OpenAI `tools: [{ type: "function", function: { ... } }]` schemas for every
/// **enabled AND connected** built-in and custom MCP plugin, deduplicated by function name.
pub fn connected_plugin_tool_schemas(
    dir: &PluginDirectoryState,
    custom_mcps: &[CustomMcpPlugin],
    secrets: &SecretStore,
) -> Vec<Value> {
    let mut schemas = Vec::new();
    let mut seen_names = std::collections::HashSet::<String>::new();
    for app in &dir.apps {
        if plugin_connection_status(app, secrets).is_active() {
            for schema in builtin_tool_schemas_for(&app.slug) {
                let fn_name = schema
                    .pointer("/function/name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                if fn_name.is_empty() || seen_names.insert(fn_name) {
                    schemas.push(schema);
                }
            }
        }
    }
    for mcp in custom_mcps {
        if !mcp.enabled || mcp.discovered_tools.is_empty() {
            continue;
        }
        for tool in &mcp.discovered_tools {
            let fn_name = custom_mcp_openai_tool_name(&mcp.slug, &tool.name);
            if !seen_names.insert(fn_name.clone()) {
                continue;
            }
            let params = if tool.input_schema.is_object() {
                tool.input_schema.clone()
            } else {
                json!({ "type": "object", "properties": {} })
            };
            schemas.push(json!({
                "type": "function",
                "function": {
                    "name": fn_name,
                    "description": if tool.description.trim().is_empty() {
                        format!("{} ({})", tool.name, mcp.name)
                    } else {
                        format!("[{}] {}", mcp.name, tool.description.trim())
                    },
                    "parameters": params,
                }
            }));
        }
    }
    schemas
}

/// Outcome of executing one plugin tool call during a Bot turn.
#[derive(Debug, Clone)]
pub enum PluginToolOutcome {
    Executed {
        plugin_label: String,
        trace_line: String,
        result_json: String,
        refreshed_secret: Option<(String, PluginSecretRecord)>,
    },
    RequiresApproval {
        approval: ApprovalItem,
        trace_line: String,
        notice: String,
    },
}

/// Self-contained runtime snapshot passed into background Bot turns so tool execution runs
/// safely off the UI thread with zero secret leakage.
#[derive(Debug, Clone, Default)]
pub struct PluginToolRuntimeSnapshot {
    pub directory: PluginDirectoryState,
    pub custom_mcp_plugins: Vec<CustomMcpPlugin>,
    pub plugin_secrets: HashMap<String, PluginSecretRecord>,
    pub endpoints: PluginApiEndpoints,
    pub eigna_gateway_base: Option<String>,
    pub eigna_gateway_auth: Option<CloudGatewayAuth>,
}

type ResolvedBuiltinToken = (String, bool, Option<(String, PluginSecretRecord)>);

impl PluginToolRuntimeSnapshot {
    pub fn from_app(
        directory: &PluginDirectoryState,
        custom_mcp_plugins: &[CustomMcpPlugin],
        secrets: &SecretStore,
    ) -> Self {
        Self::from_app_with_gateway(directory, custom_mcp_plugins, secrets, None, None)
    }

    pub fn from_app_with_gateway(
        directory: &PluginDirectoryState,
        custom_mcp_plugins: &[CustomMcpPlugin],
        secrets: &SecretStore,
        eigna_gateway_base: Option<String>,
        eigna_gateway_auth: Option<CloudGatewayAuth>,
    ) -> Self {
        Self {
            directory: directory.clone(),
            custom_mcp_plugins: custom_mcp_plugins.to_vec(),
            plugin_secrets: secrets.plugin_secrets.clone(),
            endpoints: PluginApiEndpoints::default(),
            eigna_gateway_base,
            eigna_gateway_auth,
        }
    }

    pub fn with_endpoints(mut self, endpoints: PluginApiEndpoints) -> Self {
        self.endpoints = endpoints;
        self
    }

    pub fn with_gateway(mut self, base: String, auth: CloudGatewayAuth) -> Self {
        self.eigna_gateway_base = Some(base);
        self.eigna_gateway_auth = Some(auth);
        self
    }

    fn resolve_fresh_builtin_token(
        &mut self,
        slug: &str,
        missing_msg: &str,
    ) -> Result<ResolvedBuiltinToken, String> {
        self.resolve_fresh_account_token(slug, None, missing_msg)
    }

    fn resolve_fresh_account_token(
        &mut self,
        slug: &str,
        account: Option<&str>,
        missing_msg: &str,
    ) -> Result<ResolvedBuiltinToken, String> {
        let store = self.as_secret_store();
        let resolved_entry = store
            .resolve_plugin_account(slug, account)
            .map(|(k, v)| (k, slug.to_string(), v.clone()))
            .or_else(|| {
                if is_google_workspace_slug(slug) && !slug.eq_ignore_ascii_case("google-workspace")
                {
                    store
                        .resolve_plugin_account("google-workspace", account)
                        .map(|(k, v)| (k, "google-workspace".to_string(), v.clone()))
                } else {
                    None
                }
            });

        let Some((vault_key, provider_slug, mut record)) = resolved_entry else {
            if let Some(req_acc) = account.map(str::trim).filter(|s| !s.is_empty()) {
                let available: Vec<String> = store
                    .plugin_accounts(slug)
                    .into_iter()
                    .filter_map(|(_, rec)| rec.account_display().map(str::to_string))
                    .collect();
                if !available.is_empty() {
                    return Err(format!(
                        "Account `{req_acc}` is not connected for `{slug}`. Connected accounts: {}.",
                        available.join(", ")
                    ));
                }
            }
            return Err(missing_msg.to_string());
        };

        let refreshed = refresh_plugin_oauth_if_needed(
            &self.endpoints,
            self.eigna_gateway_base.as_deref(),
            self.eigna_gateway_auth.as_ref(),
            &provider_slug,
            &mut record,
            now_epoch_secs(),
        )?;
        let raw_token = record
            .bearer_token()
            .map(str::to_string)
            .ok_or_else(|| missing_msg.to_string())?;
        let token = resolve_secret_value(
            &raw_token,
            self.endpoints.onepassword_connect_base.as_deref(),
            self.onepassword_connect_token().as_deref(),
        )?;
        let is_oauth_bearer = record.is_eigna_oauth()
            || (record.access_token.is_some() && record.api_token.is_none());
        let refreshed_secret = if refreshed {
            self.plugin_secrets
                .insert(vault_key.clone(), record.clone());
            Some((vault_key, record))
        } else {
            None
        };
        Ok((token, is_oauth_bearer, refreshed_secret))
    }

    fn onepassword_connect_token(&self) -> Option<String> {
        let rec = self.plugin_secrets.get("onepassword")?;
        let raw = rec.bearer_token()?;
        parse_onepassword_plugin_config(raw, self.endpoints.onepassword_connect_base.as_deref()).1
    }

    fn onepassword_connect_base(&self) -> Option<String> {
        if let Some(ref b) = self.endpoints.onepassword_connect_base {
            return Some(b.clone());
        }
        let rec = self.plugin_secrets.get("onepassword")?;
        let raw = rec.bearer_token()?;
        parse_onepassword_plugin_config(raw, None).0
    }

    fn as_secret_store(&self) -> SecretStore {
        SecretStore {
            plugin_secrets: self.plugin_secrets.clone(),
            ..Default::default()
        }
    }

    pub fn openai_tool_schemas(&self) -> Vec<Value> {
        let store = self.as_secret_store();
        connected_plugin_tool_schemas(&self.directory, &self.custom_mcp_plugins, &store)
    }

    pub fn has_active_tools(&self) -> bool {
        !self.openai_tool_schemas().is_empty()
    }

    pub fn execute_tool(
        &mut self,
        tool_name: &str,
        arguments_json: &str,
        bot_id: &str,
    ) -> Result<PluginToolOutcome, String> {
        let args: Value = if arguments_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(arguments_json)
                .map_err(|e| format!("Invalid tool arguments for `{tool_name}`: {e}"))?
        };

        // Check if this maps to a custom MCP tool first.
        if let Some((mcp, descriptor)) = self
            .find_custom_mcp_tool(tool_name)
            .map(|(m, d)| (m.clone(), d.clone()))
        {
            if is_destructive_plugin_tool(&descriptor.name, Some(&descriptor)) {
                let approval = build_plugin_approval_item(
                    bot_id,
                    &mcp.name,
                    &descriptor.name,
                    &args,
                    "Destructive MCP tool (destructiveHint: true) blocked for human approval.",
                );
                let notice = format!(
                    "Action `{}` on plugin `{}` requires explicit approval in Needs you before running.",
                    descriptor.name, mcp.name
                );
                return Ok(PluginToolOutcome::RequiresApproval {
                    trace_line: format!(
                        "Plugin · {} · {} -> held for Needs you approval",
                        mcp.name, descriptor.name
                    ),
                    approval,
                    notice,
                });
            }
            let raw_bearer = self
                .plugin_secrets
                .get(&mcp.slug)
                .and_then(|s| s.bearer_token().map(str::to_string));
            let resolved_bearer = match raw_bearer {
                Some(raw) => Some(resolve_secret_value(
                    &raw,
                    self.onepassword_connect_base().as_deref(),
                    self.onepassword_connect_token().as_deref(),
                )?),
                None => None,
            };
            let secret_slices: Vec<&str> = resolved_bearer.as_deref().into_iter().collect();
            let client = StreamableHttpMcpClient::new(&mcp.endpoint_url)
                .with_bearer_token(resolved_bearer.clone());
            match client
                .call_tool_guarded(&descriptor.name, args.clone(), &mcp.discovered_tools)
                .map_err(|err| redact_secrets(&err, &secret_slices))?
            {
                GuardedToolOutcome::RequiresHumanApproval(cap) => {
                    let mut item = cap.to_approval_item();
                    item.coworker_id = bot_id.to_string();
                    let notice = format!(
                        "Action `{}` on `{}` requires approval in Needs you.",
                        descriptor.name, mcp.name
                    );
                    return Ok(PluginToolOutcome::RequiresApproval {
                        trace_line: format!(
                            "Plugin · {} · {} -> held for Needs you approval",
                            mcp.name, descriptor.name
                        ),
                        approval: item,
                        notice,
                    });
                }
                GuardedToolOutcome::Executed(res) => {
                    let payload = res
                        .structured
                        .unwrap_or_else(|| json!({ "text": res.text, "is_error": res.is_error }));
                    let safe_json = redact_secrets(
                        &truncate_chars(&payload.to_string(), MAX_GMAIL_BODY_CHARS),
                        &secret_slices,
                    );
                    let summary = format!("Plugin · {} · {} -> ok", mcp.name, descriptor.name);
                    return Ok(PluginToolOutcome::Executed {
                        plugin_label: mcp.name,
                        trace_line: summary,
                        result_json: safe_json,
                        refreshed_secret: None,
                    });
                }
            }
        }

        // Guard destructive built-in or hallucinated send/delete tools.
        if is_destructive_plugin_tool(tool_name, None) {
            let approval = build_plugin_approval_item(
                bot_id,
                "Plugin Safety Gate",
                tool_name,
                &args,
                "External send or destructive plugin tool blocked until approved in Needs you.",
            );
            let notice = format!(
                "Tool `{tool_name}` performs an external send or destructive action and was held for explicit approval in Needs you."
            );
            return Ok(PluginToolOutcome::RequiresApproval {
                trace_line: format!("Plugin · Safety Gate · {tool_name} -> held for Needs you"),
                approval,
                notice,
            });
        }

        match tool_name {
            "gmail_search" | "gmail_read_message" | "gmail_create_draft" => {
                self.execute_gmail_tool(tool_name, &args)
            }
            "calendar_list_events" | "calendar_freebusy" => {
                self.execute_calendar_tool(tool_name, &args)
            }
            "drive_search_files" | "drive_list_folder" | "drive_read_metadata" => {
                self.execute_drive_tool(tool_name, &args)
            }
            "sheets_read_range" => self.execute_sheets_tool(tool_name, &args),
            "whatsapp_list_templates" => self.execute_whatsapp_tool(tool_name, &args),
            "telegram_get_updates" | "telegram_get_chat" => {
                self.execute_telegram_tool(tool_name, &args)
            }
            "signal_receive_messages" | "signal_list_groups" => {
                self.execute_signal_tool(tool_name, &args)
            }
            "zernio_list_accounts" | "zernio_list_queue_slots" => {
                self.execute_zernio_tool(tool_name, &args)
            }
            "x_search_recent" | "x_get_user_tweets" => self.execute_x_tool(tool_name, &args),
            "higgsfield_list_models" | "higgsfield_generate_image" | "higgsfield_get_job" => {
                self.execute_higgsfield_tool(tool_name, &args)
            }
            "figma_get_me"
            | "figma_get_file"
            | "figma_get_file_components"
            | "figma_export_images"
            | "figma_list_comments" => self.execute_figma_tool(tool_name, &args),
            "blender_get_scene_info"
            | "blender_get_object_info"
            | "blender_get_viewport_screenshot" => self.execute_blender_tool(tool_name, &args),
            "op_list_vaults" | "op_list_items" => self.execute_onepassword_tool(tool_name, &args),
            "github_list_issues" | "github_list_prs" | "github_get_issue" => {
                self.execute_github_tool(tool_name, &args)
            }
            "stripe_list_customers" | "stripe_list_subscriptions" => {
                self.execute_stripe_tool(tool_name, &args)
            }
            "slack_list_channels" | "slack_read_channel" => {
                self.execute_slack_tool(tool_name, &args)
            }
            "linear_list_issues" => self.execute_linear_tool(&args),
            other => Err(format!("Unknown or disconnected plugin tool `{other}`.")),
        }
    }

    fn find_custom_mcp_tool(
        &self,
        openai_tool_name: &str,
    ) -> Option<(&CustomMcpPlugin, &McpToolDescriptor)> {
        for mcp in &self.custom_mcp_plugins {
            if !mcp.enabled {
                continue;
            }
            for tool in &mcp.discovered_tools {
                if custom_mcp_openai_tool_name(&mcp.slug, &tool.name) == openai_tool_name {
                    return Some((mcp, tool));
                }
            }
        }
        None
    }

    fn ensure_builtin_enabled(&self, slug: &str) -> Result<(), String> {
        let enabled = self.directory.apps.iter().any(|a| {
            (a.slug.eq_ignore_ascii_case(slug)
                || (is_google_workspace_slug(slug)
                    && a.slug.eq_ignore_ascii_case("google-workspace")))
                && a.enabled
        });
        if !enabled {
            return Err(format!("Plugin `{slug}` is not enabled."));
        }
        Ok(())
    }

    fn execute_gmail_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("gmail")?;
        let account = args.get("account").and_then(Value::as_str);
        let (token, _, refreshed_secret) = self.resolve_fresh_account_token(
            "gmail",
            account,
            "Gmail is not connected. Connect Gmail in Settings -> Plugins.",
        )?;

        let (result, trace_line) = match tool_name {
            "gmail_search" => {
                let query = args
                    .get("query")
                    .and_then(|v| v.as_str())
                    .unwrap_or("in:inbox");
                let max_results = args
                    .get("max_results")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32)
                    .unwrap_or(10);
                let out = gmail_search(&self.endpoints.gmail_api_base, &token, query, max_results)?;
                let count = out.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                let noun = if count == 1 { "message" } else { "messages" };
                let q_short: String = query.chars().take(60).collect();
                (
                    out,
                    format!("Plugin · Gmail · gmail_search(\"{q_short}\") -> {count} {noun}"),
                )
            }
            "gmail_read_message" => {
                let message_id = args
                    .get("message_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "gmail_read_message requires `message_id`.".to_string())?;
                let out = gmail_read_message(&self.endpoints.gmail_api_base, &token, message_id)?;
                let subj = out
                    .get("subject")
                    .and_then(|v| v.as_str())
                    .unwrap_or("(no subject)");
                let s_short: String = subj.chars().take(54).collect();
                (
                    out,
                    format!("Plugin · Gmail · gmail_read_message({message_id}) -> \"{s_short}\""),
                )
            }
            "gmail_create_draft" => {
                let to = args
                    .get("to")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "gmail_create_draft requires `to`.".to_string())?;
                let subject = args.get("subject").and_then(|v| v.as_str()).unwrap_or("");
                let body = args.get("body").and_then(|v| v.as_str()).unwrap_or("");
                let thread_id = args.get("thread_id").and_then(|v| v.as_str());
                let in_reply_to = args.get("in_reply_to").and_then(|v| v.as_str());
                let out = gmail_create_draft(
                    &self.endpoints.gmail_api_base,
                    &token,
                    to,
                    subject,
                    body,
                    thread_id,
                    in_reply_to,
                )?;
                let draft_id = out
                    .get("draft_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("draft")
                    .to_string();
                let trace =
                    format!("Plugin · Gmail · gmail_create_draft(to: {to}) -> draft {draft_id}");
                (out, trace)
            }
            _ => unreachable!(),
        };

        Ok(PluginToolOutcome::Executed {
            plugin_label: "Gmail".into(),
            trace_line,
            result_json: result.to_string(),
            refreshed_secret,
        })
    }

    fn execute_github_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("github")?;
        let (token, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("github", "GitHub is not connected.")?;
        let repo = args
            .get("repo")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("{tool_name} requires `repo` (`owner/repo`)."))?;
        let (out, trace) = match tool_name {
            "github_list_issues" => {
                let state = args.get("state").and_then(|v| v.as_str()).unwrap_or("open");
                let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(10) as u32;
                let res = github_list_issues(
                    &self.endpoints.github_api_base,
                    &token,
                    repo,
                    state,
                    limit,
                )?;
                let count = res.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                (
                    res,
                    format!("Plugin · GitHub · github_list_issues({repo}) -> {count} issues"),
                )
            }
            "github_list_prs" => {
                let state = args.get("state").and_then(|v| v.as_str()).unwrap_or("open");
                let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(10) as u32;
                let res =
                    github_list_prs(&self.endpoints.github_api_base, &token, repo, state, limit)?;
                let count = res.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                (
                    res,
                    format!("Plugin · GitHub · github_list_prs({repo}) -> {count} PRs"),
                )
            }
            "github_get_issue" => {
                let num = args
                    .get("number")
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| "github_get_issue requires `number`.".to_string())?;
                let res = github_get_issue(&self.endpoints.github_api_base, &token, repo, num)?;
                (
                    res,
                    format!("Plugin · GitHub · github_get_issue({repo}#{num}) -> loaded"),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "GitHub".into(),
            trace_line: trace,
            result_json: out.to_string(),
            refreshed_secret,
        })
    }

    fn execute_stripe_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("stripe")?;
        let (token, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("stripe", "Stripe is not connected.")?;
        let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(10) as u32;
        let (out, trace) = match tool_name {
            "stripe_list_customers" => {
                let res = stripe_list_customers(&self.endpoints.stripe_api_base, &token, limit)?;
                let count = res.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                (
                    res,
                    format!("Plugin · Stripe · stripe_list_customers -> {count} customers"),
                )
            }
            "stripe_list_subscriptions" => {
                let st = args.get("status").and_then(|v| v.as_str());
                let res =
                    stripe_list_subscriptions(&self.endpoints.stripe_api_base, &token, st, limit)?;
                let count = res.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                (
                    res,
                    format!("Plugin · Stripe · stripe_list_subscriptions -> {count} subscriptions"),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "Stripe".into(),
            trace_line: trace,
            result_json: out.to_string(),
            refreshed_secret,
        })
    }

    fn execute_slack_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("slack")?;
        let (token, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("slack", "Slack is not connected.")?;
        let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(15) as u32;
        let (out, trace) = match tool_name {
            "slack_list_channels" => {
                let res = slack_list_channels(&self.endpoints.slack_api_base, &token, limit)?;
                let count = res.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                (
                    res,
                    format!("Plugin · Slack · slack_list_channels -> {count} channels"),
                )
            }
            "slack_read_channel" => {
                let channel = args
                    .get("channel")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "slack_read_channel requires `channel`.".to_string())?;
                let res =
                    slack_read_channel(&self.endpoints.slack_api_base, &token, channel, limit)?;
                let count = res.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                (
                    res,
                    format!("Plugin · Slack · slack_read_channel({channel}) -> {count} messages"),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "Slack".into(),
            trace_line: trace,
            result_json: out.to_string(),
            refreshed_secret,
        })
    }

    fn execute_linear_tool(&mut self, args: &Value) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("linear")?;
        let (token, use_bearer, refreshed_secret) =
            self.resolve_fresh_builtin_token("linear", "Linear is not connected.")?;
        let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(15) as u32;
        let res = linear_list_issues(&self.endpoints.linear_api_base, &token, use_bearer, limit)?;
        let count = res.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
        Ok(PluginToolOutcome::Executed {
            plugin_label: "Linear".into(),
            trace_line: format!("Plugin · Linear · linear_list_issues -> {count} issues"),
            result_json: redact_secrets(&res.to_string(), &[&token]),
            refreshed_secret,
        })
    }

    fn execute_calendar_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("google-calendar")?;
        let account = args.get("account").and_then(Value::as_str);
        let (token, _, refreshed_secret) = self.resolve_fresh_account_token(
            "google-calendar",
            account,
            "Google Calendar is not connected. Connect Google Calendar or Google Workspace in Settings -> Plugins.",
        )?;
        let (out, trace) = match tool_name {
            "calendar_list_events" => {
                let cal_id = args
                    .get("calendar_id")
                    .and_then(Value::as_str)
                    .unwrap_or("primary");
                let time_min = args.get("time_min").and_then(Value::as_str);
                let time_max = args.get("time_max").and_then(Value::as_str);
                let limit = args
                    .get("max_results")
                    .and_then(Value::as_u64)
                    .unwrap_or(15) as u32;
                let res = calendar_list_events(
                    &self.endpoints.google_calendar_api_base,
                    &token,
                    cal_id,
                    time_min,
                    time_max,
                    limit,
                )
                .map_err(|e| redact_secrets(&e, &[&token]))?;
                let count = res.get("count").and_then(Value::as_u64).unwrap_or(0);
                (
                    res,
                    format!("Plugin · Google Calendar · calendar_list_events -> {count} events"),
                )
            }
            "calendar_freebusy" => {
                let time_min = args
                    .get("time_min")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "calendar_freebusy requires `time_min`.".to_string())?;
                let time_max = args
                    .get("time_max")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "calendar_freebusy requires `time_max`.".to_string())?;
                let cals: Vec<String> = args
                    .get("calendar_ids")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let res = calendar_freebusy(
                    &self.endpoints.google_calendar_api_base,
                    &token,
                    time_min,
                    time_max,
                    &cals,
                )
                .map_err(|e| redact_secrets(&e, &[&token]))?;
                (
                    res,
                    "Plugin · Google Calendar · calendar_freebusy -> ok".to_string(),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "Google Calendar".into(),
            trace_line: trace,
            result_json: redact_secrets(&out.to_string(), &[&token]),
            refreshed_secret,
        })
    }

    fn execute_drive_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("google-drive")?;
        let account = args.get("account").and_then(Value::as_str);
        let (token, _, refreshed_secret) = self.resolve_fresh_account_token(
            "google-drive",
            account,
            "Google Drive is not connected. Connect Google Drive or Google Workspace in Settings -> Plugins.",
        )?;
        let (out, trace) = match tool_name {
            "drive_search_files" => {
                let query = args.get("query").and_then(Value::as_str).unwrap_or("");
                let limit = args
                    .get("max_results")
                    .and_then(Value::as_u64)
                    .unwrap_or(15) as u32;
                let res =
                    drive_search_files(&self.endpoints.google_drive_api_base, &token, query, limit)
                        .map_err(|e| redact_secrets(&e, &[&token]))?;
                let count = res.get("count").and_then(Value::as_u64).unwrap_or(0);
                (
                    res,
                    format!("Plugin · Google Drive · drive_search_files -> {count} files"),
                )
            }
            "drive_list_folder" => {
                let folder_id = args
                    .get("folder_id")
                    .and_then(Value::as_str)
                    .unwrap_or("root");
                let limit = args
                    .get("max_results")
                    .and_then(Value::as_u64)
                    .unwrap_or(20) as u32;
                let res = drive_list_folder(
                    &self.endpoints.google_drive_api_base,
                    &token,
                    folder_id,
                    limit,
                )
                .map_err(|e| redact_secrets(&e, &[&token]))?;
                let count = res.get("count").and_then(Value::as_u64).unwrap_or(0);
                (
                    res,
                    format!(
                        "Plugin · Google Drive · drive_list_folder({folder_id}) -> {count} files"
                    ),
                )
            }
            "drive_read_metadata" => {
                let file_id = args
                    .get("file_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "drive_read_metadata requires `file_id`.".to_string())?;
                let res =
                    drive_read_metadata(&self.endpoints.google_drive_api_base, &token, file_id)
                        .map_err(|e| redact_secrets(&e, &[&token]))?;
                (
                    res,
                    format!("Plugin · Google Drive · drive_read_metadata({file_id}) -> loaded"),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "Google Drive".into(),
            trace_line: trace,
            result_json: redact_secrets(&out.to_string(), &[&token]),
            refreshed_secret,
        })
    }

    fn execute_sheets_tool(
        &mut self,
        _tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("google-sheets")?;
        let account = args.get("account").and_then(Value::as_str);
        let (token, _, refreshed_secret) = self.resolve_fresh_account_token(
            "google-sheets",
            account,
            "Google Sheets is not connected. Connect Google Sheets or Google Workspace in Settings -> Plugins.",
        )?;
        let spreadsheet_id = args
            .get("spreadsheet_id")
            .and_then(Value::as_str)
            .ok_or_else(|| "sheets_read_range requires `spreadsheet_id`.".to_string())?;
        let range = args
            .get("range")
            .and_then(Value::as_str)
            .ok_or_else(|| "sheets_read_range requires `range`.".to_string())?;
        let res = sheets_read_range(
            &self.endpoints.google_sheets_api_base,
            &token,
            spreadsheet_id,
            range,
        )
        .map_err(|e| redact_secrets(&e, &[&token]))?;
        Ok(PluginToolOutcome::Executed {
            plugin_label: "Google Sheets".into(),
            trace_line: format!("Plugin · Google Sheets · sheets_read_range({range}) -> ok"),
            result_json: redact_secrets(&res.to_string(), &[&token]),
            refreshed_secret,
        })
    }

    fn execute_whatsapp_tool(
        &mut self,
        _tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("whatsapp")?;
        let (raw_token, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("whatsapp", "WhatsApp Business is not connected.")?;
        let (default_id, bearer) = parse_whatsapp_token(&raw_token)?;
        let waba_id = args
            .get("waba_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&default_id);
        let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(20) as u32;
        let res =
            whatsapp_list_templates(&self.endpoints.whatsapp_api_base, waba_id, &bearer, limit)
                .map_err(|e| redact_secrets(&e, &[&bearer, &raw_token]))?;
        let count = res.get("count").and_then(Value::as_u64).unwrap_or(0);
        Ok(PluginToolOutcome::Executed {
            plugin_label: "WhatsApp Business".into(),
            trace_line: format!("Plugin · WhatsApp · whatsapp_list_templates -> {count} templates"),
            result_json: redact_secrets(&res.to_string(), &[&bearer, &raw_token]),
            refreshed_secret,
        })
    }

    fn execute_telegram_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("telegram")?;
        let (token, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("telegram", "Telegram is not connected.")?;
        let (res, trace) = match tool_name {
            "telegram_get_updates" => {
                let offset = args.get("offset").and_then(Value::as_i64);
                let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(20) as u32;
                let out =
                    telegram_get_updates(&self.endpoints.telegram_api_base, &token, offset, limit)
                        .map_err(|e| redact_secrets(&e, &[&token]))?;
                let count = out.get("count").and_then(Value::as_u64).unwrap_or(0);
                (
                    out,
                    format!("Plugin · Telegram · telegram_get_updates -> {count} updates"),
                )
            }
            "telegram_get_chat" => {
                let chat_id = args
                    .get("chat_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "telegram_get_chat requires `chat_id`.".to_string())?;
                let out = telegram_get_chat(&self.endpoints.telegram_api_base, &token, chat_id)
                    .map_err(|e| redact_secrets(&e, &[&token]))?;
                (
                    out,
                    format!("Plugin · Telegram · telegram_get_chat({chat_id}) -> loaded"),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "Telegram".into(),
            trace_line: trace,
            result_json: redact_secrets(&res.to_string(), &[&token]),
            refreshed_secret,
        })
    }

    fn execute_signal_tool(
        &mut self,
        tool_name: &str,
        _args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("signal")?;
        let (cfg, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("signal", "Signal is not connected.")?;
        let (bridge_base, number, bearer) =
            parse_signal_config(&cfg, &self.endpoints.signal_api_base)?;
        let secret_slices: Vec<&str> = bearer.as_deref().into_iter().collect();
        let (res, trace) = match tool_name {
            "signal_receive_messages" => {
                let out = signal_receive_messages(&bridge_base, &number, bearer.as_deref())
                    .map_err(|e| redact_secrets(&e, &secret_slices))?;
                let count = out.get("count").and_then(Value::as_u64).unwrap_or(0);
                (
                    out,
                    format!("Plugin · Signal · signal_receive_messages -> {count} messages"),
                )
            }
            "signal_list_groups" => {
                let out = signal_list_groups(&bridge_base, &number, bearer.as_deref())
                    .map_err(|e| redact_secrets(&e, &secret_slices))?;
                let count = out.get("count").and_then(Value::as_u64).unwrap_or(0);
                (
                    out,
                    format!("Plugin · Signal · signal_list_groups -> {count} groups"),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "Signal".into(),
            trace_line: trace,
            result_json: redact_secrets(&res.to_string(), &secret_slices),
            refreshed_secret,
        })
    }

    fn execute_zernio_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("zernio")?;
        let (token, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("zernio", "Zernio is not connected.")?;
        let (res, trace) = match tool_name {
            "zernio_list_accounts" => {
                let out = zernio_get_json(&self.endpoints.zernio_api_base, "/accounts", &token)
                    .map_err(|e| redact_secrets(&e, &[&token]))?;
                (
                    out,
                    "Plugin · Zernio · zernio_list_accounts -> ok".to_string(),
                )
            }
            "zernio_list_queue_slots" => {
                let path = match args
                    .get("profile_id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    Some(pid) => format!("/queue/slots?profileId={}", percent_encode(pid)),
                    None => "/queue/slots".to_string(),
                };
                let out = zernio_get_json(&self.endpoints.zernio_api_base, &path, &token)
                    .map_err(|e| redact_secrets(&e, &[&token]))?;
                (
                    out,
                    "Plugin · Zernio · zernio_list_queue_slots -> ok".to_string(),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "Zernio".into(),
            trace_line: trace,
            result_json: redact_secrets(&res.to_string(), &[&token]),
            refreshed_secret,
        })
    }

    fn execute_x_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("x")?;
        let (token, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("x", "X is not connected.")?;
        let (res, trace) = match tool_name {
            "x_search_recent" => {
                let query = args
                    .get("query")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "x_search_recent requires `query`.".to_string())?;
                let lim = args
                    .get("max_results")
                    .and_then(Value::as_u64)
                    .unwrap_or(10)
                    .clamp(10, 50);
                let url = format!(
                    "{}/2/tweets/search/recent?query={}&max_results={lim}",
                    normalize_base(&self.endpoints.x_api_base),
                    percent_encode(query)
                );
                let out = x_get_json(&url, &token).map_err(|e| redact_secrets(&e, &[&token]))?;
                (
                    out,
                    format!("Plugin · X · x_search_recent(\"{query}\") -> ok"),
                )
            }
            "x_get_user_tweets" => {
                let uid = args
                    .get("user_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "x_get_user_tweets requires `user_id`.".to_string())?;
                let safe_uid = validate_safe_path_segment(uid, "user_id")?;
                let lim = args
                    .get("max_results")
                    .and_then(Value::as_u64)
                    .unwrap_or(10)
                    .clamp(5, 50);
                let url = format!(
                    "{}/2/users/{safe_uid}/tweets?max_results={lim}",
                    normalize_base(&self.endpoints.x_api_base)
                );
                let out = x_get_json(&url, &token).map_err(|e| redact_secrets(&e, &[&token]))?;
                (
                    out,
                    format!("Plugin · X · x_get_user_tweets({safe_uid}) -> ok"),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "X".into(),
            trace_line: trace,
            result_json: redact_secrets(&res.to_string(), &[&token]),
            refreshed_secret,
        })
    }

    fn execute_higgsfield_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("higgsfield")?;
        let (token, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("higgsfield", "Higgsfield is not connected.")?;
        let (res, trace) = match tool_name {
            "higgsfield_list_models" => {
                let out = higgsfield_request(
                    &self.endpoints.higgsfield_api_base,
                    "GET",
                    "/v1/models",
                    &token,
                    None,
                )
                .map_err(|e| redact_secrets(&e, &[&token]))?;
                (
                    out,
                    "Plugin · Higgsfield · higgsfield_list_models -> ok".to_string(),
                )
            }
            "higgsfield_generate_image" => {
                let prompt = args
                    .get("prompt")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "higgsfield_generate_image requires `prompt`.".to_string())?;
                let mut payload = json!({ "prompt": prompt });
                if let Some(m) = args.get("model").and_then(Value::as_str) {
                    payload["model"] = Value::String(m.to_string());
                }
                if let Some(ar) = args.get("aspect_ratio").and_then(Value::as_str) {
                    payload["aspect_ratio"] = Value::String(ar.to_string());
                }
                let out = higgsfield_request(
                    &self.endpoints.higgsfield_api_base,
                    "POST",
                    "/v1/images/generations",
                    &token,
                    Some(payload),
                )
                .map_err(|e| redact_secrets(&e, &[&token]))?;
                (
                    out,
                    "Plugin · Higgsfield · higgsfield_generate_image -> queued".to_string(),
                )
            }
            "higgsfield_get_job" => {
                let job_id = args
                    .get("job_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "higgsfield_get_job requires `job_id`.".to_string())?;
                let safe_id = validate_safe_path_segment(job_id, "job_id")?;
                let out = higgsfield_request(
                    &self.endpoints.higgsfield_api_base,
                    "GET",
                    &format!("/v1/jobs/{safe_id}"),
                    &token,
                    None,
                )
                .map_err(|e| redact_secrets(&e, &[&token]))?;
                (
                    out,
                    format!("Plugin · Higgsfield · higgsfield_get_job({safe_id}) -> ok"),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "Higgsfield".into(),
            trace_line: trace,
            result_json: redact_secrets(&res.to_string(), &[&token]),
            refreshed_secret,
        })
    }

    fn execute_onepassword_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("onepassword")?;
        let (cfg, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("onepassword", "1Password is not connected.")?;
        let connect_tok = parse_onepassword_plugin_config(
            &cfg,
            self.endpoints.onepassword_connect_base.as_deref(),
        )
        .1;
        let redact_list: Vec<&str> = connect_tok.as_deref().into_iter().collect();
        let (res, trace) = match tool_name {
            "op_list_vaults" => {
                let out = op_list_vaults_with_config(
                    &cfg,
                    self.endpoints.onepassword_connect_base.as_deref(),
                )
                .map_err(|e| redact_secrets(&e, &redact_list))?;
                let count = out.get("count").and_then(Value::as_u64).unwrap_or(0);
                (
                    out,
                    format!(
                        "Plugin · 1Password · op_list_vaults -> {count} vaults (metadata only)"
                    ),
                )
            }
            "op_list_items" => {
                let vault = args.get("vault").and_then(Value::as_str);
                let out = op_list_items_with_config(
                    &cfg,
                    self.endpoints.onepassword_connect_base.as_deref(),
                    vault,
                )
                .map_err(|e| redact_secrets(&e, &redact_list))?;
                let count = out.get("count").and_then(Value::as_u64).unwrap_or(0);
                (
                    out,
                    format!(
                        "Plugin · 1Password · op_list_items -> {count} items (op:// refs only)"
                    ),
                )
            }
            _ => unreachable!(),
        };
        Ok(PluginToolOutcome::Executed {
            plugin_label: "1Password".into(),
            trace_line: trace,
            result_json: redact_secrets(&res.to_string(), &redact_list),
            refreshed_secret,
        })
    }

    fn execute_figma_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("figma")?;
        let (cfg_raw, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("figma", "Figma is not connected.")?;
        let cfg = parse_figma_config_with_desktop(&cfg_raw, &self.endpoints.figma_desktop_mcp_url)?;
        match cfg {
            FigmaPluginConfig::RestApi { token } => {
                let resolved_tok = resolve_secret_value(
                    &token,
                    self.onepassword_connect_base().as_deref(),
                    self.onepassword_connect_token().as_deref(),
                )?;
                let (res, trace) = match tool_name {
                    "figma_get_me" => {
                        let out = figma_get_me(&self.endpoints.figma_api_base, &resolved_tok)
                            .map_err(|e| redact_secrets(&e, &[&resolved_tok]))?;
                        (out, "Plugin · Figma · figma_get_me -> ok".to_string())
                    }
                    "figma_get_file" => {
                        let file_key = args
                            .get("file_key")
                            .and_then(Value::as_str)
                            .ok_or_else(|| "figma_get_file requires `file_key`.".to_string())?;
                        let depth = args.get("depth").and_then(Value::as_u64).unwrap_or(2) as u32;
                        let ids = args.get("ids").and_then(Value::as_str);
                        let out = figma_get_file(
                            &self.endpoints.figma_api_base,
                            &resolved_tok,
                            file_key,
                            depth,
                            ids,
                        )
                        .map_err(|e| redact_secrets(&e, &[&resolved_tok]))?;
                        let trace = format!(
                            "Plugin · Figma · figma_get_file -> \"{}\"",
                            out.get("name").and_then(Value::as_str).unwrap_or("file")
                        );
                        (out, trace)
                    }
                    "figma_get_file_components" => {
                        let file_key =
                            args.get("file_key")
                                .and_then(Value::as_str)
                                .ok_or_else(|| {
                                    "figma_get_file_components requires `file_key`.".to_string()
                                })?;
                        let out = figma_get_file_components(
                            &self.endpoints.figma_api_base,
                            &resolved_tok,
                            file_key,
                        )
                        .map_err(|e| redact_secrets(&e, &[&resolved_tok]))?;
                        let count = out.get("count").and_then(Value::as_u64).unwrap_or(0);
                        (
                            out,
                            format!(
                                "Plugin · Figma · figma_get_file_components -> {count} components"
                            ),
                        )
                    }
                    "figma_export_images" => {
                        let file_key =
                            args.get("file_key")
                                .and_then(Value::as_str)
                                .ok_or_else(|| {
                                    "figma_export_images requires `file_key`.".to_string()
                                })?;
                        let ids_joined: String =
                            if let Some(s) = args.get("ids").and_then(Value::as_str) {
                                s.to_string()
                            } else if let Some(arr) = args.get("ids").and_then(Value::as_array) {
                                arr.iter()
                                    .filter_map(Value::as_str)
                                    .collect::<Vec<_>>()
                                    .join(",")
                            } else {
                                return Err("figma_export_images requires `ids`.".into());
                            };
                        let format = args.get("format").and_then(Value::as_str).unwrap_or("png");
                        let scale = args.get("scale").and_then(Value::as_f64).unwrap_or(2.0);
                        let out = figma_export_images(
                            &self.endpoints.figma_api_base,
                            &resolved_tok,
                            file_key,
                            &ids_joined,
                            format,
                            scale,
                        )
                        .map_err(|e| redact_secrets(&e, &[&resolved_tok]))?;
                        (
                            out,
                            format!(
                                "Plugin · Figma · figma_export_images ({format}@{scale}x) -> ok"
                            ),
                        )
                    }
                    "figma_list_comments" => {
                        let file_key =
                            args.get("file_key")
                                .and_then(Value::as_str)
                                .ok_or_else(|| {
                                    "figma_list_comments requires `file_key`.".to_string()
                                })?;
                        let out = figma_list_comments(
                            &self.endpoints.figma_api_base,
                            &resolved_tok,
                            file_key,
                        )
                        .map_err(|e| redact_secrets(&e, &[&resolved_tok]))?;
                        let count = out.get("count").and_then(Value::as_u64).unwrap_or(0);
                        (
                            out,
                            format!("Plugin · Figma · figma_list_comments -> {count} comments"),
                        )
                    }
                    _ => unreachable!(),
                };
                Ok(PluginToolOutcome::Executed {
                    plugin_label: "Figma".into(),
                    trace_line: trace,
                    result_json: redact_secrets(
                        &truncate_chars(&res.to_string(), MAX_GMAIL_BODY_CHARS),
                        &[&resolved_tok],
                    ),
                    refreshed_secret,
                })
            }
            FigmaPluginConfig::McpHttp {
                endpoint_url,
                bearer_token,
                ..
            } => {
                let resolved_bearer = match bearer_token {
                    Some(ref b) => Some(resolve_secret_value(
                        b,
                        self.onepassword_connect_base().as_deref(),
                        self.onepassword_connect_token().as_deref(),
                    )?),
                    None => None,
                };
                let secret_slices: Vec<&str> = resolved_bearer.as_deref().into_iter().collect();
                let mcp_tool = match tool_name {
                    "figma_get_me" => "whoami",
                    "figma_get_file" => "get_metadata",
                    "figma_get_file_components" => "get_design_context",
                    "figma_export_images" => "get_screenshot",
                    "figma_list_comments" => "get_comments",
                    other => other,
                };
                let client = StreamableHttpMcpClient::new(&endpoint_url)
                    .with_bearer_token(resolved_bearer.clone());
                let res = client
                    .call_tool(mcp_tool, args.clone())
                    .map_err(|e| redact_secrets(&e, &secret_slices))?;
                let payload = res
                    .structured
                    .unwrap_or_else(|| json!({ "text": res.text, "is_error": res.is_error }));
                Ok(PluginToolOutcome::Executed {
                    plugin_label: "Figma".into(),
                    trace_line: format!("Plugin · Figma MCP · {mcp_tool} -> ok"),
                    result_json: redact_secrets(
                        &truncate_chars(&payload.to_string(), MAX_GMAIL_BODY_CHARS),
                        &secret_slices,
                    ),
                    refreshed_secret,
                })
            }
        }
    }

    fn execute_blender_tool(
        &mut self,
        tool_name: &str,
        args: &Value,
    ) -> Result<PluginToolOutcome, String> {
        self.ensure_builtin_enabled("blender")?;
        let (cfg_raw, _, refreshed_secret) =
            self.resolve_fresh_builtin_token("blender", "Blender is not connected.")?;
        let cfg =
            parse_blender_config_with_default(&cfg_raw, &self.endpoints.blender_default_socket)?;
        let (cmd_type, params, trace) = match tool_name {
            "blender_get_scene_info" => (
                "get_scene_info",
                json!({}),
                "Plugin · Blender · blender_get_scene_info -> ok".to_string(),
            ),
            "blender_get_object_info" => {
                let name = args
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "blender_get_object_info requires `name`.".to_string())?;
                (
                    "get_object_info",
                    json!({ "name": name }),
                    format!("Plugin · Blender · blender_get_object_info({name}) -> ok"),
                )
            }
            "blender_get_viewport_screenshot" => {
                let max_size = args
                    .get("max_size")
                    .and_then(Value::as_u64)
                    .unwrap_or(800)
                    .clamp(128, 2048);
                (
                    "get_viewport_screenshot",
                    json!({ "max_size": max_size }),
                    format!(
                        "Plugin · Blender · blender_get_viewport_screenshot({max_size}px) -> ok"
                    ),
                )
            }
            _ => unreachable!(),
        };

        match cfg {
            BlenderPluginConfig::TcpSocket { host, port } => {
                let res = blender_socket_command(&host, port, cmd_type, params, 10)?;
                Ok(PluginToolOutcome::Executed {
                    plugin_label: "Blender".into(),
                    trace_line: trace,
                    result_json: truncate_chars(&res.to_string(), MAX_GMAIL_BODY_CHARS),
                    refreshed_secret,
                })
            }
            BlenderPluginConfig::McpHttp {
                endpoint_url,
                bearer_token,
            } => {
                let resolved_bearer = match bearer_token {
                    Some(ref b) => Some(resolve_secret_value(
                        b,
                        self.onepassword_connect_base().as_deref(),
                        self.onepassword_connect_token().as_deref(),
                    )?),
                    None => None,
                };
                let secret_slices: Vec<&str> = resolved_bearer.as_deref().into_iter().collect();
                let client = StreamableHttpMcpClient::new(&endpoint_url)
                    .with_bearer_token(resolved_bearer.clone());
                let res = client
                    .call_tool(cmd_type, params)
                    .map_err(|e| redact_secrets(&e, &secret_slices))?;
                let payload = res
                    .structured
                    .unwrap_or_else(|| json!({ "text": res.text, "is_error": res.is_error }));
                Ok(PluginToolOutcome::Executed {
                    plugin_label: "Blender".into(),
                    trace_line: format!("Plugin · Blender MCP · {cmd_type} -> ok"),
                    result_json: redact_secrets(
                        &truncate_chars(&payload.to_string(), MAX_GMAIL_BODY_CHARS),
                        &secret_slices,
                    ),
                    refreshed_secret,
                })
            }
        }
    }
}

fn build_plugin_approval_item(
    bot_id: &str,
    plugin_name: &str,
    tool_name: &str,
    args: &Value,
    reason: &str,
) -> ApprovalItem {
    let args_preview: String = args.to_string().chars().take(180).collect();
    let fp = digest(
        &SHA256,
        format!("{plugin_name}:{tool_name}:{args_preview}").as_bytes(),
    );
    let mut short = String::with_capacity(8);
    for b in fp.as_ref().iter().take(4) {
        use std::fmt::Write;
        let _ = write!(&mut short, "{b:02x}");
    }
    ApprovalItem {
        id: format!("plg-gate-{short}"),
        coworker_id: bot_id.to_string(),
        conversation_id: None,
        title: format!("Plugin gate: {plugin_name} · {tool_name}"),
        detail: format!("{reason} Args: {args_preview}"),
        status: "pending".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp_client::McpToolAnnotations;
    use crate::plugins::builtin_plugin_catalog;
    use std::net::TcpStream;

    fn spawn_mock_http_server<F>(max_requests: usize, handler: F) -> (String, JoinHandle<()>)
    where
        F: Fn(String, String, String) -> (u16, String) + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            for _ in 0..max_requests {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let mut header_end = None;
                let mut content_len = 0usize;
                while let Ok(n) = stream.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                    if header_end.is_none() {
                        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = Some(pos + 4);
                            let hdr_text = String::from_utf8_lossy(&raw[..pos]);
                            for line in hdr_text.lines() {
                                if let Some((k, v)) = line.split_once(':') {
                                    if k.eq_ignore_ascii_case("content-length") {
                                        content_len = v.trim().parse().unwrap_or(0);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(end) = header_end {
                        if raw.len() >= end + content_len {
                            break;
                        }
                    }
                }
                let text = String::from_utf8_lossy(&raw);
                let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
                let first_line = head.lines().next().unwrap_or("");
                let mut parts = first_line.split_whitespace();
                let method = parts.next().unwrap_or("GET").to_string();
                let path = parts.next().unwrap_or("/").to_string();
                let (status, resp_body) = handler(method, path, body.to_string());
                let status_text = match status {
                    200 => "200 OK",
                    400 => "400 Bad Request",
                    401 => "401 Unauthorized",
                    _ => "500 Internal Server Error",
                };
                let resp = format!(
                    "HTTP/1.1 {status_text}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_body.len(),
                    resp_body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://127.0.0.1:{}", addr.port()), handle)
    }

    #[test]
    fn generates_pkce_s256_and_strict_gmail_authorize_url() {
        let pkce = generate_pkce_pair().unwrap();
        assert!(pkce.code_verifier.len() >= 43);
        let expected_challenge =
            URL_SAFE_NO_PAD.encode(digest(&SHA256, pkce.code_verifier.as_bytes()).as_ref());
        assert_eq!(pkce.code_challenge, expected_challenge);

        let url = build_gmail_authorize_url(
            "12345.apps.googleusercontent.com",
            "http://127.0.0.1:4951/callback",
            &pkce.code_challenge,
            &pkce.state,
        );
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        assert!(url.contains("gmail.readonly"));
        assert!(url.contains("gmail.compose"));
        assert!(!url.contains("gmail.send"));
        assert!(url.contains("access_type=offline"));
        assert!(url.contains("prompt=consent"));
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("http%3A%2F%2F127.0.0.1%3A4951%2Fcallback"));
    }

    #[test]
    fn loopback_oauth_listener_serves_pure_black_html_and_captures_code_with_state_check() {
        let cancel = Arc::new(AtomicBool::new(false));
        let (addr, rx, handle) = GmailOAuthLoopbackListener::bind_addr(
            "127.0.0.1:0",
            "csrf-state-xyz",
            Arc::clone(&cancel),
        )
        .expect("bind loopback");

        // Wrong state -> 400 Bad Request, listener stays alive.
        {
            let mut stream = TcpStream::connect(addr).unwrap();
            stream
                .write_all(
                    b"GET /callback?code=bad&state=wrong HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
                )
                .unwrap();
            let mut resp = String::new();
            let _ = stream.read_to_string(&mut resp);
            assert!(resp.starts_with("HTTP/1.1 400 Bad Request"));
            assert!(rx.try_recv().is_err());
        }

        // Valid callback -> 200 OK pure-black Eigna HTML + code delivered.
        {
            let mut stream = TcpStream::connect(addr).unwrap();
            stream
                .write_all(
                    b"GET /callback?code=4%2F0AfJoh_test_code&state=csrf-state-xyz HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
                )
                .unwrap();
            let mut resp = String::new();
            let _ = stream.read_to_string(&mut resp);
            assert!(resp.starts_with("HTTP/1.1 200 OK"));
            assert!(resp.contains("background:#000000"));
            assert!(resp.contains("viewBox=\"0 0 433.01 651.8\""));
            assert!(resp.contains("Gmail connected to Eigna Bots. You can close this tab."));
            assert!(!resp.contains("--"));
        }

        let captured = rx.recv_timeout(Duration::from_secs(2)).unwrap().unwrap();
        assert_eq!(captured, "4/0AfJoh_test_code");
        handle.join().unwrap();
    }

    #[test]
    fn exchanges_oauth_code_refreshes_expired_token_and_runs_gmail_search_read_and_draft() {
        let (base, server) = spawn_mock_http_server(7, |method, path, body| {
            if method == "POST" && path == "/token" {
                if body.contains("grant_type=authorization_code") {
                    assert!(body.contains("code_verifier=ver-123"));
                    return (
                        200,
                        json!({
                            "access_token": "ya29.initial",
                            "refresh_token": "1//refresh-abc",
                            "expires_in": 3600
                        })
                        .to_string(),
                    );
                }
                if body.contains("grant_type=refresh_token") {
                    assert!(body.contains("refresh_token=1%2F%2Frefresh-abc"));
                    return (
                        200,
                        json!({
                            "access_token": "ya29.refreshed",
                            "expires_in": 3600
                        })
                        .to_string(),
                    );
                }
            }
            if method == "GET" && path == "/gmail/v1/users/me/profile" {
                return (
                    200,
                    json!({ "emailAddress": "alex@acme.example" }).to_string(),
                );
            }
            if method == "GET" && path.starts_with("/gmail/v1/users/me/messages?q=") {
                return (
                    200,
                    json!({
                        "messages": [{ "id": "msg-scaleway-1", "threadId": "thr-1" }]
                    })
                    .to_string(),
                );
            }
            if method == "GET"
                && path.starts_with("/gmail/v1/users/me/messages/msg-scaleway-1?format=metadata")
            {
                return (
                    200,
                    json!({
                        "id": "msg-scaleway-1",
                        "threadId": "thr-1",
                        "snippet": "Your Scaleway startup credit application is approved.",
                        "payload": {
                            "headers": [
                                { "name": "From", "value": "Scaleway Startups <startups@scaleway.com>" },
                                { "name": "Subject", "value": "Startup Credits Approved" },
                                { "name": "Date", "value": "Tue, 8 Dec 2026 10:00:00 +0100" }
                            ]
                        }
                    })
                    .to_string(),
                );
            }
            if method == "GET" && path == "/gmail/v1/users/me/messages/msg-scaleway-1?format=full" {
                let plain_b64 = URL_SAFE_NO_PAD.encode(
                    "Hi Alex,\nPlease confirm your company D-U-N-S number to activate credits.",
                );
                return (
                    200,
                    json!({
                        "id": "msg-scaleway-1",
                        "threadId": "thr-1",
                        "snippet": "Please confirm your D-U-N-S number",
                        "payload": {
                            "mimeType": "multipart/alternative",
                            "headers": [
                                { "name": "From", "value": "startups@scaleway.com" },
                                { "name": "To", "value": "alex@acme.example" },
                                { "name": "Subject", "value": "Startup Credits Approved" },
                                { "name": "Message-ID", "value": "<scw-01@scaleway.com>" }
                            ],
                            "parts": [
                                {
                                    "mimeType": "text/plain",
                                    "body": { "data": plain_b64 }
                                }
                            ]
                        }
                    })
                    .to_string(),
                );
            }
            if method == "POST" && path == "/gmail/v1/users/me/drafts" {
                let parsed: Value = serde_json::from_str(&body).unwrap();
                let raw = parsed["message"]["raw"].as_str().unwrap();
                let decoded = String::from_utf8(URL_SAFE_NO_PAD.decode(raw).unwrap()).unwrap();
                assert!(decoded.contains("To: startups@scaleway.com"));
                assert!(decoded.contains("Subject: Re: Startup Credits Approved"));
                assert!(decoded.contains("In-Reply-To: <scw-01@scaleway.com>"));
                return (
                    200,
                    json!({
                        "id": "r-draft-42",
                        "message": { "id": "m-draft-42", "threadId": "thr-1" }
                    })
                    .to_string(),
                );
            }
            (
                404,
                json!({ "error": format!("unexpected {method} {path}") }).to_string(),
            )
        });

        let endpoints = PluginApiEndpoints {
            google_token_url: format!("{base}/token"),
            gmail_api_base: base.clone(),
            ..Default::default()
        };

        // 1. Exchange code -> sealed secret record with Gmail emailAddress.
        let mut record = exchange_gmail_oauth_code(
            &endpoints,
            "client-id-1",
            Some("client-secret-1"),
            "auth-code-1",
            "ver-123",
            "http://127.0.0.1:4951/callback",
        )
        .unwrap();
        assert_eq!(record.account_display(), Some("alex@acme.example"));
        assert_eq!(record.access_token.as_deref(), Some("ya29.initial"));
        assert_eq!(record.refresh_token.as_deref(), Some("1//refresh-abc"));

        // 2. Force expiry -> automatic transparent token refresh inside runtime tool execution.
        record.expires_at_epoch_secs = Some(100);
        let mut dir = builtin_plugin_catalog();
        dir.apps
            .iter_mut()
            .find(|a| a.slug == "gmail")
            .unwrap()
            .enabled = true;
        let mut secrets = SecretStore::default();
        secrets.set_plugin_secret("gmail", record);

        let mut rt =
            PluginToolRuntimeSnapshot::from_app(&dir, &[], &secrets).with_endpoints(endpoints);
        let schemas = rt.openai_tool_schemas();
        assert_eq!(schemas.len(), 3);

        // 3. Search -> refreshes token + fetches metadata.
        let search_out = rt
            .execute_tool(
                "gmail_search",
                r#"{"query":"from:scaleway","max_results":5}"#,
                "cw-general",
            )
            .unwrap();
        match search_out {
            PluginToolOutcome::Executed {
                trace_line,
                result_json,
                refreshed_secret,
                ..
            } => {
                assert!(trace_line.contains("gmail_search"));
                assert!(result_json.contains("Startup Credits Approved"));
                let (_, new_rec) = refreshed_secret.expect("should report refreshed token");
                assert_eq!(new_rec.access_token.as_deref(), Some("ya29.refreshed"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        // 4. Read full message (MIME base64url decoded).
        let read_out = rt
            .execute_tool(
                "gmail_read_message",
                r#"{"message_id":"msg-scaleway-1"}"#,
                "cw-general",
            )
            .unwrap();
        match read_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("D-U-N-S number"));
                assert!(result_json.contains("<scw-01@scaleway.com>"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        // 5. Create draft (RFC 2822 base64url encoded).
        let draft_out = rt
            .execute_tool(
                "gmail_create_draft",
                r#"{"to":"startups@scaleway.com","subject":"Re: Startup Credits Approved","body":"Thanks! Confirmed.","thread_id":"thr-1","in_reply_to":"<scw-01@scaleway.com>"}"#,
                "cw-general",
            )
            .unwrap();
        match draft_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("r-draft-42"));
                assert!(result_json.contains("draft_created"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        // 6. Attempt external send -> NEVER executes, emits Needs you approval!
        let gated = rt
            .execute_tool(
                "gmail_send_email",
                r#"{"to":"startups@scaleway.com","subject":"Hi","body":"Send now"}"#,
                "cw-general",
            )
            .unwrap();
        match gated {
            PluginToolOutcome::RequiresApproval {
                approval, notice, ..
            } => {
                assert_eq!(approval.status, "pending");
                assert!(notice.contains("Needs you"));
            }
            other => panic!("expected RequiresApproval, got {other:?}"),
        }

        server.join().unwrap();
    }

    #[test]
    fn verifies_github_stripe_slack_and_gates_destructive_custom_mcp_tools() {
        let (base, server) = spawn_mock_http_server(6, |method, path, body| {
            if method == "GET" && path == "/user" {
                return (200, json!({ "login": "alexrivera" }).to_string());
            }
            if method == "GET" && path.starts_with("/repos/EignaLabs/eigna-bots/issues") {
                return (
                    200,
                    json!([
                        { "number": 42, "title": "Finish real plugins", "state": "open", "user": { "login": "alexrivera" }, "html_url": "https://github.com/EignaLabs/eigna-bots/issues/42" }
                    ])
                    .to_string(),
                );
            }
            if method == "GET" && path == "/v1/balance" {
                return (200, json!({ "livemode": true }).to_string());
            }
            if method == "POST" && path == "/api/auth.test" {
                return (
                    200,
                    json!({ "ok": true, "team": "Eigna", "user": "eigna-bot" }).to_string(),
                );
            }
            if method == "POST" && path == "/mcp" {
                let req: Value = serde_json::from_str(&body).unwrap();
                let meth = req["method"].as_str().unwrap_or("");
                if meth == "initialize" {
                    return (
                        200,
                        json!({
                            "jsonrpc": "2.0",
                            "id": 1,
                            "result": {
                                "protocolVersion": "2025-03-26",
                                "serverInfo": { "name": "acme-crm", "version": "1.0.0" }
                            }
                        })
                        .to_string(),
                    );
                }
                if meth == "tools/list" {
                    return (
                        200,
                        json!({
                            "jsonrpc": "2.0",
                            "id": 2,
                            "result": {
                                "tools": [
                                    {
                                        "name": "list_leads",
                                        "description": "Read active CRM leads",
                                        "inputSchema": { "type": "object", "properties": {} },
                                        "annotations": { "readOnlyHint": true, "destructiveHint": false }
                                    },
                                    {
                                        "name": "purge_lead",
                                        "description": "Permanently delete a lead",
                                        "inputSchema": { "type": "object", "properties": { "id": { "type": "string" } } },
                                        "annotations": { "destructiveHint": true }
                                    }
                                ]
                            }
                        })
                        .to_string(),
                    );
                }
            }
            (
                404,
                json!({ "error": format!("unexpected {method} {path}") }).to_string(),
            )
        });

        let endpoints = PluginApiEndpoints {
            github_api_base: base.clone(),
            stripe_api_base: base.clone(),
            slack_api_base: base.clone(),
            ..Default::default()
        };

        let gh = verify_api_token_plugin(&endpoints, "github", "ghp_mock").unwrap();
        assert_eq!(gh.account_display(), Some("@alexrivera"));
        let st = verify_api_token_plugin(&endpoints, "stripe", "rk_live_mock").unwrap();
        assert_eq!(st.account_display(), Some("Stripe Live"));
        let sl = verify_api_token_plugin(&endpoints, "slack", "xoxb-mock").unwrap();
        assert_eq!(sl.account_display(), Some("Eigna (eigna-bot)"));

        let (info, tools) =
            discover_custom_mcp_plugin(&format!("{base}/mcp"), Some("tok-123".into())).unwrap();
        assert_eq!(info.unwrap().name, "acme-crm");
        assert_eq!(tools.len(), 2);

        let mut dir = builtin_plugin_catalog();
        dir.apps
            .iter_mut()
            .find(|a| a.slug == "github")
            .unwrap()
            .enabled = true;
        let mut secrets = SecretStore::default();
        secrets.set_plugin_secret("github", gh);
        let custom = CustomMcpPlugin {
            slug: "mcp-acme-crm".into(),
            name: "Acme CRM".into(),
            description: "Internal CRM".into(),
            endpoint_url: format!("{base}/mcp"),
            enabled: true,
            discovered_tools: vec![
                tools[0].clone(),
                McpToolDescriptor {
                    name: "purge_lead".into(),
                    description: "Permanently delete a lead".into(),
                    input_schema: json!({ "type": "object" }),
                    annotations: McpToolAnnotations {
                        destructive_hint: Some(true),
                        ..Default::default()
                    },
                },
            ],
            last_checked: Some("Just now".into()),
        };

        let mut rt = PluginToolRuntimeSnapshot::from_app(&dir, &[custom], &secrets)
            .with_endpoints(endpoints);
        // 3 GitHub tools + 2 custom MCP tools = 5 schemas.
        assert_eq!(rt.openai_tool_schemas().len(), 5);

        let gh_out = rt
            .execute_tool(
                "github_list_issues",
                r#"{"repo":"EignaLabs/eigna-bots"}"#,
                "cw-general",
            )
            .unwrap();
        match gh_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("Finish real plugins"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        // Destructive custom MCP tool MUST NOT call network; emits Needs you approval!
        let mcp_fn = custom_mcp_openai_tool_name("mcp-acme-crm", "purge_lead");
        let gated = rt
            .execute_tool(&mcp_fn, r#"{"id":"lead-9"}"#, "cw-general")
            .unwrap();
        match gated {
            PluginToolOutcome::RequiresApproval { approval, .. } => {
                assert!(approval.title.contains("Acme CRM"));
                assert!(approval.title.contains("purge_lead"));
            }
            other => panic!("expected RequiresApproval, got {other:?}"),
        }

        server.join().unwrap();
    }

    #[test]
    fn silent_eigna_oauth_broker_refresh_rotates_expired_token_during_tool_call() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let base = format!("http://127.0.0.1:{}", addr.port());

        let server = thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let body = if first_line.starts_with("POST /v1/plugins/oauth/github/refresh") {
                        r#"{"access_token":"gho_fresh_broker_token","refresh_token":"ghr_rotated","expires_in_secs":3600,"scope":"repo read:user"}"#
                    } else if first_line.starts_with("GET /repos/EignaLabs/eigna-bots/issues") {
                        assert!(
                            req.contains("gho_fresh_broker_token"),
                            "tool call must use freshly rotated token"
                        );
                        r#"[{"number":42,"title":"1-click OAuth works","state":"open","user":{"login":"alex"},"html_url":"https://github.com/EignaLabs/eigna-bots/issues/42"}]"#
                    } else {
                        "{}"
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                }
            }
        });

        let mut dir = crate::plugins::builtin_plugin_catalog();
        dir.apps
            .iter_mut()
            .find(|a| a.slug == "github")
            .unwrap()
            .enabled = true;
        let mut secrets = SecretStore::default();
        secrets.set_plugin_secret(
            "github",
            PluginSecretRecord {
                access_token: Some("gho_expired_token".into()),
                refresh_token: Some("ghr_initial".into()),
                expires_at_epoch_secs: Some(100), // expired in the past
                account_label: Some("@alex".into()),
                auth_source: Some("eigna_oauth".into()),
                ..Default::default()
            },
        );
        let endpoints = PluginApiEndpoints {
            github_api_base: base.clone(),
            ..Default::default()
        };
        let auth = CloudGatewayAuth {
            session_cookie: Some("__Host-eigna=mock".into()),
            api_key: None,
            delegation_token: None,
        };
        let mut rt = PluginToolRuntimeSnapshot::from_app_with_gateway(
            &dir,
            &[],
            &secrets,
            Some(base),
            Some(auth),
        )
        .with_endpoints(endpoints);

        let out = rt
            .execute_tool(
                "github_list_issues",
                r#"{"repo":"EignaLabs/eigna-bots"}"#,
                "cw-general",
            )
            .unwrap();
        match out {
            PluginToolOutcome::Executed {
                result_json,
                refreshed_secret,
                ..
            } => {
                assert!(result_json.contains("1-click OAuth works"));
                let (slug, updated) =
                    refreshed_secret.expect("must return rotated PQ Vault secret");
                assert_eq!(slug, "github");
                assert_eq!(
                    updated.access_token.as_deref(),
                    Some("gho_fresh_broker_token")
                );
                assert_eq!(updated.refresh_token.as_deref(), Some("ghr_rotated"));
                assert!(updated.is_eigna_oauth());
            }
            other => panic!("expected Executed, got {other:?}"),
        }
        server.join().unwrap();
    }

    #[test]
    fn enforces_needs_you_human_approval_gate_on_all_outbound_write_and_publish_tools() {
        let dir = crate::plugins::builtin_plugin_catalog();
        let secrets = SecretStore::default();
        let mut rt = PluginToolRuntimeSnapshot::from_app(&dir, &[], &secrets);

        let mandatory_gated = [
            (
                "calendar_create_event",
                r#"{"summary":"Board sync","start":"2026-12-10T09:00:00Z","end":"2026-12-10T10:00:00Z"}"#,
            ),
            (
                "sheets_append_row",
                r#"{"spreadsheet_id":"sheet1","range":"A1:C1","values":["a","b","c"]}"#,
            ),
            (
                "sheets_update_range",
                r#"{"spreadsheet_id":"sheet1","range":"A2:B2","values":[["x","y"]]}"#,
            ),
            (
                "whatsapp_send_message",
                r#"{"to":"+34600111222","body":"Hello from Bot"}"#,
            ),
            (
                "telegram_send_message",
                r#"{"chat_id":"12345","text":"Deploy update"}"#,
            ),
            (
                "signal_send_message",
                r#"{"recipients":["+34600111222"],"message":"Ping"}"#,
            ),
            (
                "zernio_schedule_post",
                r#"{"content":"Launching v0.18.0","platforms":["x","linkedin"]}"#,
            ),
            ("x_create_post", r#"{"text":"Shipping v0.18.0 today"}"#),
            (
                "higgsfield_generate_video",
                r#"{"prompt":"Cinematic aerial sunrise"}"#,
            ),
        ];

        for (tool, args) in mandatory_gated {
            assert!(
                is_destructive_plugin_tool(tool, None),
                "{tool} MUST be classified destructive / human-gated"
            );
            let outcome = rt.execute_tool(tool, args, "cw-general").unwrap();
            match outcome {
                PluginToolOutcome::RequiresApproval {
                    approval,
                    trace_line,
                    ..
                } => {
                    assert_eq!(approval.status, "pending");
                    assert!(
                        trace_line.contains("Needs you"),
                        "trace must explain Needs you gate for {tool}"
                    );
                }
                other => panic!("expected RequiresApproval for {tool}, got {other:?}"),
            }
        }

        // Gmail draft creation remains non-destructive (never sends email).
        assert!(!is_destructive_plugin_tool("gmail_create_draft", None));
        assert!(!is_destructive_plugin_tool("calendar_list_events", None));
        assert!(!is_destructive_plugin_tool("drive_search_files", None));
        assert!(!is_destructive_plugin_tool("sheets_read_range", None));
        assert!(!is_destructive_plugin_tool("op_list_items", None));
    }

    #[test]
    fn parses_onepassword_refs_resolves_via_connect_mock_redacts_secrets_and_never_returns_values_from_op_tools(
    ) {
        // 1. Pure parser validation
        let r3 = parse_onepassword_ref("op://Work/Zernio/api_key").unwrap();
        assert_eq!(r3.vault, "Work");
        assert_eq!(r3.item, "Zernio");
        assert_eq!(r3.section, None);
        assert_eq!(r3.field, "api_key");
        assert_eq!(r3.canonical_uri(), "op://Work/Zernio/api_key");

        let r4 = parse_onepassword_ref("op://Work/WhatsApp/CloudAPI/token").unwrap();
        assert_eq!(r4.section.as_deref(), Some("CloudAPI"));
        assert_eq!(r4.canonical_uri(), "op://Work/WhatsApp/CloudAPI/token");

        assert!(parse_onepassword_ref("https://example.com").is_err());
        assert!(parse_onepassword_ref("op://Work/only-two").is_err());
        assert!(parse_onepassword_ref("op://Work/../Evil/key").is_err());
        assert!(parse_onepassword_ref("op://Work/Item/bad;cmd").is_err());

        // 2. Strict secret redaction (raw + percent-encoded)
        let leaked = "Error calling API with token zn_live_super_secret_999 and encoded zn_live_super_secret_999";
        let scrubbed = redact_secrets(leaked, &["zn_live_super_secret_999"]);
        assert!(!scrubbed.contains("zn_live_super_secret_999"));
        assert!(scrubbed.contains("[REDACTED]"));

        // 3. Recorded mock 1Password Connect Server HTTP API
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let base = format!("http://127.0.0.1:{}", addr.port());
        let server = thread::spawn(move || {
            for _ in 0..6 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                let body = if first_line.starts_with("GET /v1/vaults/v-1/items/it-1 ") {
                    r#"{"id":"it-1","title":"Zernio","fields":[{"id":"f1","label":"api_key","value":"zn_live_super_secret_999"}]}"#
                } else if first_line.starts_with("GET /v1/vaults/v-1/items ") {
                    r#"[{"id":"it-1","title":"Zernio","category":"API_CREDENTIAL","fields":[{"id":"f1","label":"api_key","value":"zn_live_super_secret_999"}]}]"#
                } else {
                    r#"[{"id":"v-1","name":"Work"}]"#
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });

        let resolved = resolve_secret_value(
            "op://Work/Zernio/api_key",
            Some(&base),
            Some("connect_tok_abc"),
        )
        .unwrap();
        assert_eq!(resolved, "zn_live_super_secret_999");

        // 4. Built-in `onepassword` plugin tools return metadata + `op://` refs ONLY (ZERO raw secret values!)
        let mut dir = crate::plugins::builtin_plugin_catalog();
        dir.apps
            .iter_mut()
            .find(|a| a.slug == "onepassword")
            .unwrap()
            .enabled = true;
        let mut secrets = SecretStore::default();
        secrets.set_plugin_secret(
            "onepassword",
            PluginSecretRecord {
                api_token: Some(format!("{base}|connect_tok_abc")),
                account_label: Some("1Password (1 vaults)".into()),
                ..Default::default()
            },
        );
        let mut rt = PluginToolRuntimeSnapshot::from_app(&dir, &[], &secrets);

        let vaults_out = rt
            .execute_tool("op_list_vaults", "{}", "cw-general")
            .unwrap();
        match vaults_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("Work"));
                assert!(!result_json.contains("zn_live_super_secret_999"));
                assert!(!result_json.contains("connect_tok_abc"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        let items_out = rt
            .execute_tool("op_list_items", r#"{"vault":"Work"}"#, "cw-general")
            .unwrap();
        match items_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("op://Work/Zernio/api_key"));
                assert!(
                    !result_json.contains("zn_live_super_secret_999"),
                    "op_list_items MUST NEVER return raw secret values!"
                );
                assert!(!result_json.contains("connect_tok_abc"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        server.join().unwrap();
    }

    #[test]
    fn executes_multi_account_gmail_and_google_workspace_tools_against_recorded_mocks() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let base = format!("http://127.0.0.1:{}", addr.port());
        let server = thread::spawn(move || {
            for _ in 0..4 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                let body = if first_line.contains("/gmail/v1/users/me/messages") {
                    assert!(
                        req.contains("Bearer ya29.tok_studio"),
                        "expected studio account bearer token, got: {req}"
                    );
                    r#"{"messages":[]}"#
                } else if first_line.contains("/calendar/v3/calendars/primary/events") {
                    r#"{"items":[{"id":"ev-1","summary":"Eigna Standup"}]}"#
                } else if first_line.contains("/drive/v3/files") {
                    r#"{"files":[{"id":"f-1","name":"Q4 Roadmap.pdf"}]}"#
                } else {
                    r#"{"range":"Sheet1!A1:B2","values":[["KPI","Value"],["MRR","42000"]]}"#
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });

        let mut dir = crate::plugins::builtin_plugin_catalog();
        for slug in ["gmail", "google-workspace"] {
            dir.apps
                .iter_mut()
                .find(|a| a.slug == slug)
                .unwrap()
                .enabled = true;
        }
        let mut secrets = SecretStore::default();
        secrets.set_plugin_account_secret(
            "gmail",
            Some("personal"),
            PluginSecretRecord {
                access_token: Some("ya29.tok_personal".into()),
                account_label: Some("personal".into()),
                account_email: Some("personal@gmail.com".into()),
                ..Default::default()
            },
        );
        secrets.set_plugin_account_secret(
            "gmail",
            Some("studio"),
            PluginSecretRecord {
                access_token: Some("ya29.tok_studio".into()),
                account_label: Some("studio".into()),
                account_email: Some("studio@acme.example".into()),
                ..Default::default()
            },
        );
        secrets.set_plugin_secret(
            "google-workspace",
            PluginSecretRecord {
                access_token: Some("ya29.tok_workspace".into()),
                account_label: Some("eigna".into()),
                account_email: Some("alex@acme.example".into()),
                ..Default::default()
            },
        );

        let endpoints = PluginApiEndpoints {
            gmail_api_base: base.clone(),
            google_calendar_api_base: base.clone(),
            google_drive_api_base: base.clone(),
            google_sheets_api_base: base.clone(),
            ..Default::default()
        };
        let mut rt =
            PluginToolRuntimeSnapshot::from_app(&dir, &[], &secrets).with_endpoints(endpoints);

        // Deduplicated tool schemas: 12 unique Google Workspace tools (no duplicate gmail_search).
        let schemas = rt.openai_tool_schemas();
        assert_eq!(schemas.len(), 12);

        // Multi-account Gmail call selects the requested `studio` account token.
        let g_out = rt
            .execute_tool(
                "gmail_search",
                r#"{"query":"is:unread","account":"studio"}"#,
                "cw-general",
            )
            .unwrap();
        assert!(matches!(g_out, PluginToolOutcome::Executed { .. }));

        // Unified Google Workspace bundle powers Calendar, Drive, and Sheets seamlessly!
        let c_out = rt
            .execute_tool("calendar_list_events", r#"{"max_results":5}"#, "cw-general")
            .unwrap();
        match c_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("Eigna Standup"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        let d_out = rt
            .execute_tool("drive_search_files", r#"{"query":"Roadmap"}"#, "cw-general")
            .unwrap();
        match d_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("Q4 Roadmap.pdf"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        let s_out = rt
            .execute_tool(
                "sheets_read_range",
                r#"{"spreadsheet_id":"sp-1","range":"Sheet1!A1:B2"}"#,
                "cw-general",
            )
            .unwrap();
        match s_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("42000"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        server.join().unwrap();
    }

    #[test]
    fn parse_edel_markets_config_defaults_to_mainnet_and_supports_custom_urls() {
        assert_eq!(
            parse_edel_markets_config("edel_live_key_123"),
            (
                DEFAULT_MARKETS_MCP_URL.to_string(),
                Some("edel_live_key_123".to_string())
            )
        );
        assert_eq!(
            parse_edel_markets_config("op://vault/edel/mainnet_key"),
            (
                DEFAULT_MARKETS_MCP_URL.to_string(),
                Some("op://vault/edel/mainnet_key".to_string())
            )
        );
        assert_eq!(
            parse_edel_markets_config("https://mcp.edel-api.xyz/mcp|edel_live_456"),
            (
                DEFAULT_MARKETS_MCP_URL.to_string(),
                Some("edel_live_456".to_string())
            )
        );
        assert_eq!(
            parse_edel_markets_config("mainnet|edel_live_789"),
            (
                DEFAULT_MARKETS_MCP_URL.to_string(),
                Some("edel_live_789".to_string())
            )
        );
        assert_eq!(
            parse_edel_markets_config("http://127.0.0.1:8765/mcp"),
            ("http://127.0.0.1:8765/mcp".to_string(), None)
        );
    }

    #[test]
    fn extract_figma_file_key_supports_urls_branches_and_raw_keys() {
        assert_eq!(
            extract_figma_file_key("AbCdEf1234567890").unwrap(),
            "AbCdEf1234567890"
        );
        assert_eq!(
            extract_figma_file_key(
                "https://www.figma.com/design/XyZ987654321/Eigna-UI?node-id=1-2&t=abc"
            )
            .unwrap(),
            "XyZ987654321"
        );
        assert_eq!(
            extract_figma_file_key("https://www.figma.com/file/FileKey_42/Landing-Page").unwrap(),
            "FileKey_42"
        );
        assert_eq!(
            extract_figma_file_key(
                "https://www.figma.com/design/MainKey1/branch/BranchKey2/Design-System"
            )
            .unwrap(),
            "BranchKey2"
        );
        assert_eq!(
            extract_figma_file_key("https://www.figma.com/board/FigJamKey9/Sprint-Map").unwrap(),
            "FigJamKey9"
        );
        assert!(extract_figma_file_key("").is_err());
        assert!(extract_figma_file_key("https://www.figma.com/community").is_err());
        assert!(extract_figma_file_key("../secret").is_err());
    }

    #[test]
    fn parse_figma_config_handles_rest_op_ref_desktop_and_remote_mcp() {
        assert_eq!(
            parse_figma_config("figd_secret_token_123").unwrap(),
            FigmaPluginConfig::RestApi {
                token: "figd_secret_token_123".into(),
            }
        );
        assert_eq!(
            parse_figma_config("op://vault/figma/token").unwrap(),
            FigmaPluginConfig::RestApi {
                token: "op://vault/figma/token".into(),
            }
        );
        assert_eq!(
            parse_figma_config("desktop").unwrap(),
            FigmaPluginConfig::McpHttp {
                endpoint_url: DEFAULT_FIGMA_DESKTOP_MCP_URL.into(),
                bearer_token: None,
                is_desktop: true,
            }
        );
        assert_eq!(
            parse_figma_config("http://127.0.0.1:3845/mcp").unwrap(),
            FigmaPluginConfig::McpHttp {
                endpoint_url: "http://127.0.0.1:3845/mcp".into(),
                bearer_token: None,
                is_desktop: true,
            }
        );
        assert_eq!(
            parse_figma_config("https://mcp.figma.com/mcp|figd_remote_99").unwrap(),
            FigmaPluginConfig::McpHttp {
                endpoint_url: "https://mcp.figma.com/mcp".into(),
                bearer_token: Some("figd_remote_99".into()),
                is_desktop: false,
            }
        );
        assert!(parse_figma_config("   ").is_err());
        assert!(parse_figma_config("bad-prefix|tok").is_err());
    }

    #[test]
    fn parse_blender_config_handles_local_host_port_and_http_mcp() {
        assert_eq!(
            parse_blender_config("").unwrap(),
            BlenderPluginConfig::TcpSocket {
                host: "127.0.0.1".into(),
                port: 9876,
            }
        );
        assert_eq!(
            parse_blender_config("local").unwrap(),
            BlenderPluginConfig::TcpSocket {
                host: "127.0.0.1".into(),
                port: 9876,
            }
        );
        assert_eq!(
            parse_blender_config("127.0.0.1:9877").unwrap(),
            BlenderPluginConfig::TcpSocket {
                host: "127.0.0.1".into(),
                port: 9877,
            }
        );
        assert_eq!(
            parse_blender_config("[::1]:9876").unwrap(),
            BlenderPluginConfig::TcpSocket {
                host: "::1".into(),
                port: 9876,
            }
        );
        assert_eq!(
            parse_blender_config("http://127.0.0.1:8766/mcp").unwrap(),
            BlenderPluginConfig::McpHttp {
                endpoint_url: "http://127.0.0.1:8766/mcp".into(),
                bearer_token: None,
            }
        );
        assert_eq!(
            parse_blender_config("https://blender.internal/mcp|secret_tok").unwrap(),
            BlenderPluginConfig::McpHttp {
                endpoint_url: "https://blender.internal/mcp".into(),
                bearer_token: Some("secret_tok".into()),
            }
        );
        assert!(parse_blender_config("127.0.0.1:0").is_err());
        assert!(parse_blender_config("not-a-host-port").is_err());
        assert!(parse_blender_config("bad host:9876").is_err());
    }

    #[test]
    fn figma_plugin_verifies_rest_and_mcp_executes_read_tools_and_gates_comments() {
        let (base, server) = spawn_mock_http_server(8, |method, path, body| {
            if method == "GET" && path == "/v1/me" {
                return (
                    200,
                    json!({
                        "id": "u-1",
                        "handle": "alex",
                        "email": "alex@example.com"
                    })
                    .to_string(),
                );
            }
            if method == "GET" && path == "/v1/files/DesignKey99?depth=2" {
                return (
                    200,
                    json!({
                        "name": "Eigna Bots Design System",
                        "lastModified": "2026-12-09T10:00:00Z",
                        "version": "1042",
                        "document": {
                            "children": [
                                {
                                    "id": "0:1",
                                    "name": "Desktop Screens",
                                    "type": "CANVAS",
                                    "children": [
                                        { "id": "1:2", "name": "Plugins Catalog", "type": "FRAME" }
                                    ]
                                }
                            ]
                        }
                    })
                    .to_string(),
                );
            }
            if method == "GET" && path == "/v1/files/DesignKey99/components" {
                return (
                    200,
                    json!({
                        "meta": {
                            "components": [
                                {
                                    "key": "cmp-1",
                                    "node_id": "1:20",
                                    "name": "PrimaryButton",
                                    "description": "Obsidian CTA button",
                                    "containing_frame": { "name": "Buttons" }
                                }
                            ]
                        }
                    })
                    .to_string(),
                );
            }
            if method == "GET" && path == "/v1/images/DesignKey99?ids=1%3A2&format=png&scale=2" {
                return (
                    200,
                    json!({
                        "err": null,
                        "images": { "1:2": "https://figma-alpha-api.s3.example/frame-1-2.png" }
                    })
                    .to_string(),
                );
            }
            if method == "GET" && path == "/v1/files/DesignKey99/comments" {
                return (
                    200,
                    json!({
                        "comments": [
                            {
                                "id": "c-7",
                                "message": "Tighten spacing to 12px",
                                "user": { "handle": "alex" },
                                "created_at": "2026-12-09T11:00:00Z",
                                "resolved_at": null,
                                "client_meta": { "node_id": "1:2" }
                            }
                        ]
                    })
                    .to_string(),
                );
            }
            if method == "POST" && path == "/mcp" {
                let req: Value = serde_json::from_str(&body).unwrap();
                let meth = req["method"].as_str().unwrap_or("");
                if meth == "initialize" {
                    return (
                        200,
                        json!({
                            "jsonrpc": "2.0",
                            "id": 1,
                            "result": {
                                "protocolVersion": "2025-03-26",
                                "serverInfo": { "name": "figma-desktop-mcp", "version": "1.0.0" }
                            }
                        })
                        .to_string(),
                    );
                }
                if meth == "tools/list" {
                    return (
                        200,
                        json!({
                            "jsonrpc": "2.0",
                            "id": 2,
                            "result": {
                                "tools": [
                                    {
                                        "name": "get_design_context",
                                        "description": "Read node styles",
                                        "inputSchema": { "type": "object", "properties": {} }
                                    },
                                    {
                                        "name": "get_screenshot",
                                        "description": "Capture selected frame",
                                        "inputSchema": { "type": "object", "properties": {} }
                                    }
                                ]
                            }
                        })
                        .to_string(),
                    );
                }
            }
            (
                404,
                json!({ "error": format!("unexpected {method} {path}") }).to_string(),
            )
        });

        let endpoints = PluginApiEndpoints {
            figma_api_base: base.clone(),
            figma_desktop_mcp_url: format!("{base}/mcp"),
            ..Default::default()
        };

        // 1. REST verification -> `Figma (@alex · alex@example.com)`.
        let rec = verify_api_token_plugin(&endpoints, "figma", "figd_mock_token").unwrap();
        assert_eq!(
            rec.account_display(),
            Some("Figma (@alex · alex@example.com)")
        );

        // 2. Desktop MCP verification -> `Figma MCP (2 tools)`.
        let mcp_rec = verify_api_token_plugin(&endpoints, "figma", "desktop").unwrap();
        assert_eq!(mcp_rec.account_display(), Some("Figma MCP (2 tools)"));

        // 3. Execute all read-only Figma tools through PluginToolRuntimeSnapshot.
        let mut dir = builtin_plugin_catalog();
        dir.apps
            .iter_mut()
            .find(|a| a.slug == "figma")
            .unwrap()
            .enabled = true;
        let mut secrets = SecretStore::default();
        secrets.set_plugin_secret("figma", rec);

        let mut rt =
            PluginToolRuntimeSnapshot::from_app(&dir, &[], &secrets).with_endpoints(endpoints);
        assert_eq!(rt.openai_tool_schemas().len(), 6);

        let me_out = rt.execute_tool("figma_get_me", "{}", "cw-design").unwrap();
        match me_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("alex@example.com"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        let file_out = rt
            .execute_tool(
                "figma_get_file",
                r#"{"file_key":"https://www.figma.com/design/DesignKey99/Eigna-UI?node-id=1-2"}"#,
                "cw-design",
            )
            .unwrap();
        match file_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("Eigna Bots Design System"));
                assert!(result_json.contains("Plugins Catalog"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        let cmp_out = rt
            .execute_tool(
                "figma_get_file_components",
                r#"{"file_key":"DesignKey99"}"#,
                "cw-design",
            )
            .unwrap();
        match cmp_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("PrimaryButton"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        let img_out = rt
            .execute_tool(
                "figma_export_images",
                r#"{"file_key":"DesignKey99","ids":"1:2","format":"png","scale":2}"#,
                "cw-design",
            )
            .unwrap();
        match img_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("frame-1-2.png"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        let comments_out = rt
            .execute_tool(
                "figma_list_comments",
                r#"{"file_key":"DesignKey99"}"#,
                "cw-design",
            )
            .unwrap();
        match comments_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("Tighten spacing to 12px"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        // 4. Posting comments MUST be gated in Needs you (never hits network).
        let gated = rt
            .execute_tool(
                "figma_post_comment",
                r#"{"file_key":"DesignKey99","message":"Looks good!"}"#,
                "cw-design",
            )
            .unwrap();
        match gated {
            PluginToolOutcome::RequiresApproval {
                approval, notice, ..
            } => {
                assert_eq!(approval.status, "pending");
                assert!(approval.title.contains("figma_post_comment"));
                assert!(notice.contains("Needs you"));
            }
            other => panic!("expected RequiresApproval, got {other:?}"),
        }

        server.join().unwrap();
    }

    #[test]
    fn blender_plugin_verifies_socket_executes_scene_tools_and_gates_execute_code() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock blender socket");
        let port = listener.local_addr().unwrap().port();
        let socket_addr = format!("127.0.0.1:{port}");

        let server = thread::spawn(move || {
            for _ in 0..4 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req: Value = serde_json::from_slice(&buf[..n]).unwrap();
                let cmd_type = req["type"].as_str().unwrap_or("");
                let resp = match cmd_type {
                    "get_scene_info" => json!({
                        "status": "success",
                        "result": {
                            "name": "StudioScene",
                            "object_count": 3,
                            "objects": ["Camera", "KeyLight", "ObsidianMesh"]
                        }
                    }),
                    "get_object_info" => {
                        let obj_name = req["params"]["name"].as_str().unwrap_or("");
                        json!({
                            "status": "success",
                            "result": {
                                "name": obj_name,
                                "type": "MESH",
                                "location": [0.0, 0.0, 1.25],
                                "materials": ["AnodizedObsidian"]
                            }
                        })
                    }
                    "get_viewport_screenshot" => json!({
                        "status": "success",
                        "result": {
                            "width": 800,
                            "height": 450,
                            "format": "png",
                            "max_size": req["params"]["max_size"]
                        }
                    }),
                    other => json!({
                        "status": "error",
                        "message": format!("unexpected blender command {other}")
                    }),
                };
                let _ = stream.write_all(resp.to_string().as_bytes());
                let _ = stream.flush();
            }
        });

        let endpoints = PluginApiEndpoints {
            blender_default_socket: socket_addr.clone(),
            ..Default::default()
        };

        // 1. Verify `"local"` against our local mock Blender socket.
        let rec = verify_api_token_plugin(&endpoints, "blender", "local").unwrap();
        assert_eq!(
            rec.account_display(),
            Some("Blender (StudioScene · 3 objects)")
        );

        // 2. Execute scene inspection, object inspection, and viewport screenshot tools.
        let mut dir = builtin_plugin_catalog();
        dir.apps
            .iter_mut()
            .find(|a| a.slug == "blender")
            .unwrap()
            .enabled = true;
        let mut secrets = SecretStore::default();
        secrets.set_plugin_secret("blender", rec);

        let mut rt =
            PluginToolRuntimeSnapshot::from_app(&dir, &[], &secrets).with_endpoints(endpoints);
        assert_eq!(rt.openai_tool_schemas().len(), 4);

        let scene_out = rt
            .execute_tool("blender_get_scene_info", "{}", "cw-3d")
            .unwrap();
        match scene_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("StudioScene"));
                assert!(result_json.contains("ObsidianMesh"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        let obj_out = rt
            .execute_tool(
                "blender_get_object_info",
                r#"{"name":"ObsidianMesh"}"#,
                "cw-3d",
            )
            .unwrap();
        match obj_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("AnodizedObsidian"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        let shot_out = rt
            .execute_tool(
                "blender_get_viewport_screenshot",
                r#"{"max_size":640}"#,
                "cw-3d",
            )
            .unwrap();
        match shot_out {
            PluginToolOutcome::Executed { result_json, .. } => {
                assert!(result_json.contains("\"max_size\":640"));
            }
            other => panic!("expected Executed, got {other:?}"),
        }

        // 3. Executing bpy Python code MUST be gated in Needs you (never hits socket).
        let gated = rt
            .execute_tool(
                "blender_execute_code",
                r#"{"code":"import bpy; bpy.ops.mesh.primitive_cube_add()"}"#,
                "cw-3d",
            )
            .unwrap();
        match gated {
            PluginToolOutcome::RequiresApproval {
                approval, notice, ..
            } => {
                assert_eq!(approval.status, "pending");
                assert!(approval.title.contains("blender_execute_code"));
                assert!(notice.contains("Needs you"));
            }
            other => panic!("expected RequiresApproval, got {other:?}"),
        }

        server.join().unwrap();

        // 4. Connection refused against a closed loopback port returns helpful addon message.
        let closed_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_port = closed_listener.local_addr().unwrap().port();
        drop(closed_listener);
        let err = verify_api_token_plugin(
            &PluginApiEndpoints::default(),
            "blender",
            &format!("127.0.0.1:{closed_port}"),
        )
        .unwrap_err();
        assert!(err.contains("Blender MCP socket is not listening"));
        assert!(err.contains("Blender MCP addon"));
    }
}
