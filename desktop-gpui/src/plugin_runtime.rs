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
    StreamableHttpMcpClient,
};
use crate::permissions::open_target;
use crate::plugin_oauth_client::refresh_broker_oauth_token;
use crate::plugins::{
    builtin_plugin_auth_kind, builtin_plugin_spec, CustomMcpPlugin, DirectoryPluginApp,
    PluginAuthKind, PluginDirectoryState,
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
use std::net::{SocketAddr, TcpListener};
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
            github_api_base: GITHUB_API_BASE_URL.to_string(),
            stripe_api_base: STRIPE_API_BASE_URL.to_string(),
            slack_api_base: SLACK_API_BASE_URL.to_string(),
            linear_api_base: LINEAR_API_BASE_URL.to_string(),
        }
    }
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

    let Some(record) = secrets.plugin_secret(&app.slug) else {
        return PluginConnectionStatus::NotConnected;
    };
    if !record.has_credentials() {
        return PluginConnectionStatus::NotConnected;
    }

    if record.is_eigna_oauth() || builtin_plugin_auth_kind(&app.slug) == PluginAuthKind::OAuth2Pkce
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
        if (!has_access || access_expired) && !has_refresh {
            return PluginConnectionStatus::NeedsReconnect {
                account_label: record.account_display().map(str::to_string),
            };
        }
    }

    PluginConnectionStatus::Connected {
        account_label: record.account_display().map(str::to_string),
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
        account_label: Some(email),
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

    let refreshed = refresh_broker_oauth_token(base, auth, slug, &refresh_token)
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
        other => {
            return Err(format!("Plugin `{other}` does not accept an API token."));
        }
    };
    Ok(account_label)
}

/// Verifies an API-token plugin credential against the real service API before sealing in PQ Vault.
pub fn verify_api_token_plugin(
    endpoints: &PluginApiEndpoints,
    slug: &str,
    token: &str,
) -> Result<PluginSecretRecord, String> {
    let clean_token = token.trim();
    let account_label = verify_plugin_credential_live(endpoints, slug, clean_token, false)?;
    Ok(PluginSecretRecord {
        api_token: Some(clean_token.to_string()),
        account_label: Some(account_label),
        auth_source: Some("manual_token".to_string()),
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
        "gmail" => {
            let token = working
                .access_token
                .as_deref()
                .ok_or_else(|| "Gmail access token missing.".to_string())?;
            let email = fetch_gmail_profile(&endpoints.gmail_api_base, token)?;
            let changed = refreshed || working.account_label.as_deref() != Some(email.as_str());
            working.account_label = Some(email.clone());
            Ok((
                format!("Gmail connected as {email} (3 tools ready)."),
                changed.then_some(working),
            ))
        }
        other => {
            let token = working
                .bearer_token()
                .ok_or_else(|| format!("No credentials saved for {other}."))?
                .to_string();
            let use_bearer_linear = working.is_eigna_oauth()
                || (working.access_token.is_some() && working.api_token.is_none());
            let label = verify_plugin_credential_live(endpoints, other, &token, use_bearer_linear)?;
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

/// Discovers tools exposed by a user-added Streamable-HTTP MCP plugin.
pub fn discover_custom_mcp_plugin(
    endpoint_url: &str,
    bearer_token: Option<String>,
) -> Result<(Option<McpServerInfo>, Vec<McpToolDescriptor>), String> {
    let url = endpoint_url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("MCP URL must start with http:// or https://.".into());
    }
    let client = StreamableHttpMcpClient::new(url).with_bearer_token(bearer_token);
    let info = client.initialize().ok();
    let tools = client.list_tools()?;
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
    lower.contains("send_email")
        || lower.contains("gmail_send")
        || lower.contains("send_message")
        || lower.contains("post_message")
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
        "gmail" => vec![
            json!({
                "type": "function",
                "function": {
                    "name": "gmail_search",
                    "description": "Search the user's connected Gmail inbox using standard Gmail search syntax (for example `from:scaleway OR from:dnb newer_than:7d`) and return message metadata.",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "query": { "type": "string", "description": "Gmail search query string" },
                            "max_results": { "type": "integer", "description": "Max messages to return (1-20, default 10)" }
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
                            "message_id": { "type": "string", "description": "Gmail message ID returned by gmail_search" }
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
                            "in_reply_to": { "type": "string", "description": "Optional Message-ID header of the message being replied to" }
                        },
                        "required": ["to", "subject", "body"]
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
/// **enabled AND connected** built-in and custom MCP plugin.
pub fn connected_plugin_tool_schemas(
    dir: &PluginDirectoryState,
    custom_mcps: &[CustomMcpPlugin],
    secrets: &SecretStore,
) -> Vec<Value> {
    let mut schemas = Vec::new();
    for app in &dir.apps {
        if plugin_connection_status(app, secrets).is_active() {
            schemas.extend(builtin_tool_schemas_for(&app.slug));
        }
    }
    for mcp in custom_mcps {
        if !mcp.enabled || mcp.discovered_tools.is_empty() {
            continue;
        }
        for tool in &mcp.discovered_tools {
            let fn_name = custom_mcp_openai_tool_name(&mcp.slug, &tool.name);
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
        let mut record = self
            .plugin_secrets
            .get(slug)
            .cloned()
            .ok_or_else(|| missing_msg.to_string())?;
        let refreshed = refresh_plugin_oauth_if_needed(
            &self.endpoints,
            self.eigna_gateway_base.as_deref(),
            self.eigna_gateway_auth.as_ref(),
            slug,
            &mut record,
            now_epoch_secs(),
        )?;
        let token = record
            .bearer_token()
            .map(str::to_string)
            .ok_or_else(|| missing_msg.to_string())?;
        let is_oauth_bearer = record.is_eigna_oauth()
            || (record.access_token.is_some() && record.api_token.is_none());
        let refreshed_secret = if refreshed {
            self.plugin_secrets.insert(slug.to_string(), record.clone());
            Some((slug.to_string(), record))
        } else {
            None
        };
        Ok((token, is_oauth_bearer, refreshed_secret))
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
            let bearer = self
                .plugin_secrets
                .get(&mcp.slug)
                .and_then(|s| s.bearer_token().map(str::to_string));
            let client = StreamableHttpMcpClient::new(&mcp.endpoint_url).with_bearer_token(bearer);
            match client.call_tool_guarded(&descriptor.name, args.clone(), &mcp.discovered_tools)? {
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
                    let summary = format!("Plugin · {} · {} -> ok", mcp.name, descriptor.name);
                    return Ok(PluginToolOutcome::Executed {
                        plugin_label: mcp.name,
                        trace_line: summary,
                        result_json: truncate_chars(&payload.to_string(), MAX_GMAIL_BODY_CHARS),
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
        let enabled = self
            .directory
            .apps
            .iter()
            .any(|a| a.slug.eq_ignore_ascii_case(slug) && a.enabled);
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
        let (token, _, refreshed_secret) = self.resolve_fresh_builtin_token(
            "gmail",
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
            result_json: res.to_string(),
            refreshed_secret,
        })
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
}
