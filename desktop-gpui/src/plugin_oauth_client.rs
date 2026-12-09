//! 1-Click Browser OAuth Client for Eigna Bots Desktop (`/v1/plugins/oauth/*`).
//!
//! Connects Gmail, GitHub, Slack, Linear, and Stripe through Eigna's OAuth broker in one click
//! without requiring end-users to create OAuth apps or paste Client IDs / API tokens manually.
//! Credentials are returned via one-time `handoff_code` and sealed strictly in PQ Vault (`0600`).

use crate::cloud_vms::{build_cloud_gateway_headers, CloudGatewayAuth};
use crate::permissions::open_target;
use crate::plugin_runtime::{now_epoch_secs, percent_decode};
use crate::plugins::oauth_provider_display;
use crate::pq_vault::install_pq_tls_provider;
use crate::storage::PluginSecretRecord;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub const OAUTH_BROKER_PROVIDERS_PATH: &str = "/v1/plugins/oauth/providers";
pub const OAUTH_BROKER_EXCHANGE_PATH: &str = "/v1/plugins/oauth/exchange";
pub const OAUTH_BROKER_LOOPBACK_PATH: &str = "/oauth/callback";
pub const OAUTH_SOURCE_EIGNA_BROKER: &str = "eigna_oauth";

const LOOPBACK_SLICE_MS: u64 = 100;
const OAUTH_WAIT_TIMEOUT_SECS: u64 = 180;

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OAuthProviderInfo {
    pub slug: String,
    pub name: String,
    pub configured: bool,
    pub callback_url: String,
    #[serde(default)]
    pub scopes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OAuthProvidersResponse {
    #[serde(default)]
    pub providers: Vec<OAuthProviderInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OAuthStartResponse {
    pub authorize_url: String,
    pub state: String,
    #[serde(default)]
    pub expires_in_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OAuthExchangeResponse {
    pub provider: String,
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_in_secs: Option<u64>,
    #[serde(default)]
    pub scope: Option<String>,
    pub account_label: String,
    #[serde(default)]
    pub account_email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OAuthRefreshResponse {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_in_secs: Option<u64>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub account_email: Option<String>,
    #[serde(default)]
    pub account_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginOAuthError {
    ProviderNotConfigured {
        provider: String,
        callback_url: Option<String>,
        message: String,
    },
    AuthRequired(String),
    Cancelled,
    Failed(String),
}

impl PluginOAuthError {
    pub fn user_message(&self) -> String {
        match self {
            Self::ProviderNotConfigured { provider, .. } => {
                let display = oauth_provider_display(provider);
                format!(
                    "1-click browser connect for {display} is not enabled on this server yet. Use Advanced below to connect manually."
                )
            }
            Self::AuthRequired(msg) | Self::Failed(msg) => msg.clone(),
            Self::Cancelled => "Sign-in was cancelled. Try Connect again.".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokerHandoffCallback {
    pub handoff_code: String,
    pub provider: String,
    pub account: Option<String>,
    pub account_email: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrokerCallbackParse {
    Handoff(BrokerHandoffCallback),
    OAuthError {
        error: String,
        provider: Option<String>,
    },
    IgnoreFavicon,
    Invalid,
}

pub type BrokerLoopbackBinding = (
    SocketAddr,
    Receiver<Result<BrokerHandoffCallback, String>>,
    JoinHandle<()>,
);

fn html_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Renders the pure-black branded Eigna Bots callback completion page served by the local loopback
/// listener after the browser returns from `api.eigna.ai`.
pub fn render_broker_callback_html(heading: &str, subtitle: &str) -> String {
    let h = html_escape(heading);
    let sub = html_escape(subtitle);
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<meta name=\"color-scheme\" content=\"dark\">\
<title>Eigna Bots</title>\
<style>html,body{{margin:0;padding:0;width:100%;min-height:100vh;background:#000000;color:#ffffff;\
font-family:-apple-system,BlinkMacSystemFont,\"Inter\",\"SF Pro Text\",sans-serif;\
-webkit-font-smoothing:antialiased;}}\
body{{display:flex;align-items:center;justify-content:center;}}\
.wrap{{display:flex;flex-direction:column;align-items:center;justify-content:center;\
text-align:center;padding:32px 24px;max-width:440px;gap:18px;}}\
.mark{{width:48px;height:72px;color:#ffffff;\
filter:drop-shadow(0 0 28px rgba(255,255,255,0.16));}}\
.title{{margin:4px 0 0;font-size:22px;line-height:1.25;font-weight:600;letter-spacing:-0.02em;color:#ffffff;}}\
.sub{{margin:0;font-size:14px;line-height:1.55;color:#8e939c;}}</style></head>\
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
<h1 class=\"title\">{h}</h1>\
<p class=\"sub\">{sub}</p>\
</main></body></html>"
    )
}

/// Parses an HTTP request line received by the ephemeral loopback listener (`GET /oauth/callback?...`).
pub fn parse_broker_loopback_request(
    request_line: &str,
    expected_provider: &str,
) -> BrokerCallbackParse {
    let expected = expected_provider.trim().to_ascii_lowercase();
    if expected.is_empty() {
        return BrokerCallbackParse::Invalid;
    }
    let mut parts = request_line.split_whitespace();
    let Some(method) = parts.next() else {
        return BrokerCallbackParse::Invalid;
    };
    let Some(target) = parts.next() else {
        return BrokerCallbackParse::Invalid;
    };
    if method != "GET" {
        return BrokerCallbackParse::Invalid;
    }
    if target == "/favicon.ico" {
        return BrokerCallbackParse::IgnoreFavicon;
    }
    let Some((path, query)) = target.split_once('?') else {
        return BrokerCallbackParse::Invalid;
    };
    if path != OAUTH_BROKER_LOOPBACK_PATH {
        return BrokerCallbackParse::Invalid;
    }

    let mut handoff_code: Option<String> = None;
    let mut provider: Option<String> = None;
    let mut account: Option<String> = None;
    let mut account_email: Option<String> = None;
    let mut error: Option<String> = None;

    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "handoff_code" => handoff_code = Some(percent_decode(v)),
                "provider" => provider = Some(percent_decode(v)),
                "account" => account = Some(percent_decode(v)),
                "account_email" => account_email = Some(percent_decode(v)),
                "error" => error = Some(percent_decode(v)),
                _ => {}
            }
        }
    }

    if let Some(ref p) = provider {
        if !p.trim().eq_ignore_ascii_case(&expected) {
            return BrokerCallbackParse::Invalid;
        }
    }

    if let Some(err) = error.filter(|s| !s.trim().is_empty()) {
        return BrokerCallbackParse::OAuthError {
            error: err,
            provider,
        };
    }

    match handoff_code.filter(|s| !s.trim().is_empty()) {
        Some(code) => BrokerCallbackParse::Handoff(BrokerHandoffCallback {
            handoff_code: code,
            provider: provider
                .map(|p| p.trim().to_ascii_lowercase())
                .filter(|p| !p.is_empty())
                .unwrap_or(expected),
            account: account
                .map(|a| a.trim().to_string())
                .filter(|a| !a.is_empty()),
            account_email: account_email
                .map(|e| e.trim().to_string())
                .filter(|e| !e.is_empty()),
        }),
        None => BrokerCallbackParse::Invalid,
    }
}

/// Ephemeral loopback listener (`127.0.0.1:0`, port >= 1024) capturing `/oauth/callback?handoff_code=...`.
pub struct BrokerOAuthLoopbackListener;

impl BrokerOAuthLoopbackListener {
    pub fn bind_ephemeral(
        expected_provider: impl Into<String>,
        cancel: Arc<AtomicBool>,
    ) -> Result<BrokerLoopbackBinding, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Failed binding loopback OAuth listener: {e}"))?;
        let local_addr = listener
            .local_addr()
            .map_err(|e| format!("Failed reading loopback OAuth address: {e}"))?;
        if local_addr.port() < 1024 {
            return Err("Loopback OAuth port must be >= 1024.".into());
        }
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("Failed configuring loopback OAuth listener: {e}"))?;

        let provider = expected_provider.into().trim().to_ascii_lowercase();
        let display = oauth_provider_display(&provider).to_string();
        let (tx, rx) = mpsc::channel::<Result<BrokerHandoffCallback, String>>();

        let handle = thread::Builder::new()
            .name("eigna-plugin-oauth-callback".into())
            .spawn(move || {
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
                            match parse_broker_loopback_request(request_line, &provider) {
                                BrokerCallbackParse::Handoff(cb) => {
                                    let subtitle = match cb.account.as_deref() {
                                        Some(acc) => format!(
                                            "{display} ({acc}) connected to Eigna Bots. You can close this tab."
                                        ),
                                        None => "Connected to Eigna Bots. You can close this tab."
                                            .to_string(),
                                    };
                                    let html = render_broker_callback_html(
                                        "Connected to Eigna Bots",
                                        &subtitle,
                                    );
                                    let resp = format!(
                                        "HTTP/1.1 200 OK\r\n\
                                         Content-Type: text/html; charset=utf-8\r\n\
                                         Cache-Control: no-store\r\n\
                                         Content-Length: {}\r\n\
                                         Connection: close\r\n\r\n{}",
                                        html.len(),
                                        html
                                    );
                                    let _ = stream.write_all(resp.as_bytes());
                                    let _ = stream.flush();
                                    let _ = tx.send(Ok(cb));
                                    break;
                                }
                                BrokerCallbackParse::OAuthError { error, .. } => {
                                    let html = render_broker_callback_html(
                                        "Connection not completed",
                                        &format!(
                                            "{display} sign-in returned `{error}`. Return to Eigna Bots to try again."
                                        ),
                                    );
                                    let resp = format!(
                                        "HTTP/1.1 200 OK\r\n\
                                         Content-Type: text/html; charset=utf-8\r\n\
                                         Cache-Control: no-store\r\n\
                                         Content-Length: {}\r\n\
                                         Connection: close\r\n\r\n{}",
                                        html.len(),
                                        html
                                    );
                                    let _ = stream.write_all(resp.as_bytes());
                                    let _ = stream.flush();
                                    let _ = tx.send(Err(format!(
                                        "{display} sign-in did not complete ({error})."
                                    )));
                                    break;
                                }
                                BrokerCallbackParse::IgnoreFavicon => {
                                    let _ = stream.write_all(NOT_FOUND_RESPONSE.as_bytes());
                                    let _ = stream.flush();
                                }
                                BrokerCallbackParse::Invalid => {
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

fn blocking_http_client(timeout_secs: u64) -> Result<reqwest::blocking::Client, PluginOAuthError> {
    install_pq_tls_provider();
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| PluginOAuthError::Failed(format!("HTTP client error: {e}")))
}

fn normalize_gateway_base(base: &str) -> String {
    base.trim().trim_end_matches('/').to_string()
}

fn extract_broker_error(status: u16, body: &str, provider_hint: Option<&str>) -> PluginOAuthError {
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        let err_code = val
            .get("error")
            .and_then(|e| e.as_str().or_else(|| e.get("code").and_then(Value::as_str)))
            .unwrap_or("");
        let msg = val
            .get("message")
            .and_then(Value::as_str)
            .or_else(|| val.pointer("/error/message").and_then(Value::as_str))
            .unwrap_or("")
            .trim()
            .to_string();

        if status == 503 && err_code == "oauth_provider_not_configured" {
            let prov = val
                .get("provider")
                .and_then(Value::as_str)
                .or(provider_hint)
                .unwrap_or("plugin")
                .to_string();
            let callback_url = val
                .get("callback_url")
                .and_then(Value::as_str)
                .map(str::to_string);
            return PluginOAuthError::ProviderNotConfigured {
                provider: prov,
                callback_url,
                message: if msg.is_empty() {
                    "OAuth provider is not configured on this server yet.".to_string()
                } else {
                    msg
                },
            };
        }
        if status == 401 || status == 403 {
            return PluginOAuthError::AuthRequired(if msg.is_empty() {
                "Sign in with your Eigna account to connect plugins.".to_string()
            } else {
                msg
            });
        }
        if !msg.is_empty() {
            return PluginOAuthError::Failed(msg);
        }
        if !err_code.is_empty() {
            return PluginOAuthError::Failed(format!("OAuth error ({err_code})"));
        }
    }
    if status == 401 || status == 403 {
        return PluginOAuthError::AuthRequired(
            "Sign in with your Eigna account to connect plugins.".to_string(),
        );
    }
    PluginOAuthError::Failed(format!("OAuth broker returned HTTP {status}."))
}

/// Calls `GET /v1/plugins/oauth/providers` on `gateway_base`.
pub fn fetch_oauth_providers(
    gateway_base: &str,
    auth: &CloudGatewayAuth,
) -> Result<Vec<OAuthProviderInfo>, PluginOAuthError> {
    let url = format!(
        "{}{OAUTH_BROKER_PROVIDERS_PATH}",
        normalize_gateway_base(gateway_base)
    );
    let headers = build_cloud_gateway_headers("GET", &url, &[], auth, false)
        .map_err(PluginOAuthError::AuthRequired)?;
    let client = blocking_http_client(15)?;
    let mut req = client.get(&url);
    for (k, v) in headers {
        req = req.header(k, v);
    }
    let resp = req.send().map_err(|e| {
        PluginOAuthError::Failed(format!("Could not reach Eigna OAuth broker: {e}"))
    })?;
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .map_err(|e| PluginOAuthError::Failed(format!("Failed reading providers response: {e}")))?;
    if !(200..300).contains(&status) {
        return Err(extract_broker_error(status, &body, None));
    }
    let parsed: OAuthProvidersResponse = serde_json::from_str(&body)
        .map_err(|e| PluginOAuthError::Failed(format!("Invalid providers JSON: {e}")))?;
    Ok(parsed.providers)
}

/// Calls `POST /v1/plugins/oauth/{provider}/start` with `{ "redirect_uri": ..., "account_label"?: ... }`.
pub fn start_broker_oauth_with_account(
    gateway_base: &str,
    auth: &CloudGatewayAuth,
    provider: &str,
    redirect_uri: &str,
    account_label: Option<&str>,
) -> Result<OAuthStartResponse, PluginOAuthError> {
    let slug = provider.trim().to_ascii_lowercase();
    let url = format!(
        "{}/v1/plugins/oauth/{slug}/start",
        normalize_gateway_base(gateway_base)
    );
    let mut payload = json!({ "redirect_uri": redirect_uri.trim() });
    if let Some(lbl) = account_label.map(str::trim).filter(|s| !s.is_empty()) {
        payload["account_label"] = Value::String(lbl.to_string());
    }
    let payload_bytes = serde_json::to_vec(&payload)
        .map_err(|e| PluginOAuthError::Failed(format!("Failed encoding start payload: {e}")))?;
    let headers = build_cloud_gateway_headers("POST", &url, &payload_bytes, auth, true)
        .map_err(PluginOAuthError::AuthRequired)?;

    let client = blocking_http_client(20)?;
    let mut req = client.post(&url).body(payload_bytes);
    for (k, v) in headers {
        req = req.header(k, v);
    }
    let resp = req
        .send()
        .map_err(|e| PluginOAuthError::Failed(format!("Could not start browser sign-in: {e}")))?;
    let status = resp.status().as_u16();
    let body = resp.text().map_err(|e| {
        PluginOAuthError::Failed(format!("Failed reading OAuth start response: {e}"))
    })?;
    if !(200..300).contains(&status) {
        return Err(extract_broker_error(status, &body, Some(&slug)));
    }
    serde_json::from_str(&body)
        .map_err(|e| PluginOAuthError::Failed(format!("Invalid OAuth start JSON: {e}")))
}

/// Calls `POST /v1/plugins/oauth/{provider}/start` with `{ "redirect_uri": ... }`.
pub fn start_broker_oauth(
    gateway_base: &str,
    auth: &CloudGatewayAuth,
    provider: &str,
    redirect_uri: &str,
) -> Result<OAuthStartResponse, PluginOAuthError> {
    start_broker_oauth_with_account(gateway_base, auth, provider, redirect_uri, None)
}

/// Calls `POST /v1/plugins/oauth/exchange` with `{ "handoff_code": ... }`.
pub fn exchange_broker_handoff(
    gateway_base: &str,
    auth: &CloudGatewayAuth,
    handoff_code: &str,
) -> Result<OAuthExchangeResponse, PluginOAuthError> {
    let url = format!(
        "{}{OAUTH_BROKER_EXCHANGE_PATH}",
        normalize_gateway_base(gateway_base)
    );
    let payload_bytes = serde_json::to_vec(&json!({ "handoff_code": handoff_code.trim() }))
        .map_err(|e| PluginOAuthError::Failed(format!("Failed encoding exchange payload: {e}")))?;
    let headers = build_cloud_gateway_headers("POST", &url, &payload_bytes, auth, true)
        .map_err(PluginOAuthError::AuthRequired)?;

    let client = blocking_http_client(20)?;
    let mut req = client.post(&url).body(payload_bytes);
    for (k, v) in headers {
        req = req.header(k, v);
    }
    let resp = req
        .send()
        .map_err(|e| PluginOAuthError::Failed(format!("Could not complete OAuth exchange: {e}")))?;
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .map_err(|e| PluginOAuthError::Failed(format!("Failed reading exchange response: {e}")))?;
    if !(200..300).contains(&status) {
        return Err(extract_broker_error(status, &body, None));
    }
    serde_json::from_str(&body)
        .map_err(|e| PluginOAuthError::Failed(format!("Invalid OAuth exchange JSON: {e}")))
}

/// Calls `POST /v1/plugins/oauth/{provider}/refresh` with `{ "refresh_token": ..., "account_email"?, "account_label"? }`.
pub fn refresh_broker_oauth_token_with_account(
    gateway_base: &str,
    auth: &CloudGatewayAuth,
    provider: &str,
    refresh_token: &str,
    account_email: Option<&str>,
    account_label: Option<&str>,
) -> Result<OAuthRefreshResponse, PluginOAuthError> {
    let slug = provider.trim().to_ascii_lowercase();
    let url = format!(
        "{}/v1/plugins/oauth/{slug}/refresh",
        normalize_gateway_base(gateway_base)
    );
    let mut payload = json!({ "refresh_token": refresh_token.trim() });
    if let Some(email) = account_email.map(str::trim).filter(|s| !s.is_empty()) {
        payload["account_email"] = Value::String(email.to_string());
    }
    if let Some(lbl) = account_label.map(str::trim).filter(|s| !s.is_empty()) {
        payload["account_label"] = Value::String(lbl.to_string());
    }
    let payload_bytes = serde_json::to_vec(&payload)
        .map_err(|e| PluginOAuthError::Failed(format!("Failed encoding refresh payload: {e}")))?;
    let headers = build_cloud_gateway_headers("POST", &url, &payload_bytes, auth, true)
        .map_err(PluginOAuthError::AuthRequired)?;

    let client = blocking_http_client(20)?;
    let mut req = client.post(&url).body(payload_bytes);
    for (k, v) in headers {
        req = req.header(k, v);
    }
    let resp = req
        .send()
        .map_err(|e| PluginOAuthError::Failed(format!("Could not refresh OAuth token: {e}")))?;
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .map_err(|e| PluginOAuthError::Failed(format!("Failed reading refresh response: {e}")))?;
    if !(200..300).contains(&status) {
        return Err(extract_broker_error(status, &body, Some(&slug)));
    }
    serde_json::from_str(&body)
        .map_err(|e| PluginOAuthError::Failed(format!("Invalid OAuth refresh JSON: {e}")))
}

/// Calls `POST /v1/plugins/oauth/{provider}/refresh` with `{ "refresh_token": ... }`.
pub fn refresh_broker_oauth_token(
    gateway_base: &str,
    auth: &CloudGatewayAuth,
    provider: &str,
    refresh_token: &str,
) -> Result<OAuthRefreshResponse, PluginOAuthError> {
    refresh_broker_oauth_token_with_account(gateway_base, auth, provider, refresh_token, None, None)
}

/// Converts a redeemed broker exchange bundle into a PQ-Vault-ready [`PluginSecretRecord`].
pub fn secret_record_from_exchange(
    ex: OAuthExchangeResponse,
    now_epoch: i64,
) -> PluginSecretRecord {
    let expires_at_epoch_secs = ex
        .expires_in_secs
        .map(|s| now_epoch.saturating_add((s as i64).max(60)));
    PluginSecretRecord {
        oauth_client_id: None,
        oauth_client_secret: None,
        access_token: Some(ex.access_token),
        refresh_token: ex.refresh_token.filter(|s| !s.trim().is_empty()),
        expires_at_epoch_secs,
        account_label: Some(ex.account_label),
        account_email: ex.account_email.filter(|s| !s.trim().is_empty()),
        api_token: None,
        scope: ex.scope.filter(|s| !s.trim().is_empty()),
        auth_source: Some(OAUTH_SOURCE_EIGNA_BROKER.to_string()),
        custom_headers: HashMap::new(),
    }
}

/// Executes the complete 1-click browser OAuth flow with optional multi-account `account_label`.
pub fn run_one_click_plugin_oauth_flow_with_account(
    gateway_base: &str,
    auth: &CloudGatewayAuth,
    provider: &str,
    account_label: Option<&str>,
    cancel: Arc<AtomicBool>,
) -> Result<PluginSecretRecord, PluginOAuthError> {
    let slug = provider.trim().to_ascii_lowercase();
    let display = oauth_provider_display(&slug);

    let (addr, rx, handle) =
        BrokerOAuthLoopbackListener::bind_ephemeral(&slug, Arc::clone(&cancel))
            .map_err(PluginOAuthError::Failed)?;
    let redirect_uri = format!(
        "http://127.0.0.1:{}{OAUTH_BROKER_LOOPBACK_PATH}",
        addr.port()
    );

    let started = match start_broker_oauth_with_account(
        gateway_base,
        auth,
        &slug,
        &redirect_uri,
        account_label,
    ) {
        Ok(res) => res,
        Err(err) => {
            cancel.store(true, Ordering::Relaxed);
            let _ = handle.join();
            return Err(err);
        }
    };

    if let Err(err) = open_target(&started.authorize_url) {
        cancel.store(true, Ordering::Relaxed);
        let _ = handle.join();
        return Err(PluginOAuthError::Failed(format!(
            "Could not open browser for {display} sign-in: {err}"
        )));
    }

    let max_slices = (OAUTH_WAIT_TIMEOUT_SECS * 1000) / LOOPBACK_SLICE_MS;
    let mut received: Option<Result<BrokerHandoffCallback, String>> = None;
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

    let cb = match received {
        Some(Ok(handoff)) => handoff,
        Some(Err(err)) => return Err(PluginOAuthError::Failed(err)),
        None => return Err(PluginOAuthError::Cancelled),
    };

    let mut exchanged = exchange_broker_handoff(gateway_base, auth, &cb.handoff_code)?;
    if exchanged.account_email.is_none() {
        exchanged.account_email = cb.account_email;
    }
    if let Some(custom_lbl) = account_label.map(str::trim).filter(|s| !s.is_empty()) {
        if exchanged.account_email.is_none() && exchanged.account_label.contains('@') {
            exchanged.account_email = Some(exchanged.account_label.clone());
        }
        exchanged.account_label = custom_lbl.to_string();
    }
    Ok(secret_record_from_exchange(exchanged, now_epoch_secs()))
}

/// Executes the complete 1-click browser OAuth flow for any built-in plugin.
pub fn run_one_click_plugin_oauth_flow(
    gateway_base: &str,
    auth: &CloudGatewayAuth,
    provider: &str,
    cancel: Arc<AtomicBool>,
) -> Result<PluginSecretRecord, PluginOAuthError> {
    run_one_click_plugin_oauth_flow_with_account(gateway_base, auth, provider, None, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpStream;

    fn mock_auth() -> CloudGatewayAuth {
        CloudGatewayAuth {
            session_cookie: Some("__Host-eigna=test-session".into()),
            api_key: None,
            delegation_token: None,
        }
    }

    fn spawn_single_response_server(status_line: &'static str, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\n\
                     Content-Type: application/json\r\n\
                     Content-Length: {}\r\n\
                     Connection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        format!("http://127.0.0.1:{}", addr.port())
    }

    #[test]
    fn parses_broker_loopback_callback_handoff_errors_and_rejects_mismatched_provider() {
        let ok = parse_broker_loopback_request(
            "GET /oauth/callback?handoff_code=hc_live_abc123&provider=github&account=%40alex HTTP/1.1",
            "github",
        );
        assert_eq!(
            ok,
            BrokerCallbackParse::Handoff(BrokerHandoffCallback {
                handoff_code: "hc_live_abc123".into(),
                provider: "github".into(),
                account: Some("@alex".into()),
                account_email: None,
            })
        );

        let ws_ok = parse_broker_loopback_request(
            "GET /oauth/callback?handoff_code=hc_ws_1&provider=google-workspace&account=eigna&account_email=alex%40acme.example HTTP/1.1",
            "google-workspace",
        );
        assert_eq!(
            ws_ok,
            BrokerCallbackParse::Handoff(BrokerHandoffCallback {
                handoff_code: "hc_ws_1".into(),
                provider: "google-workspace".into(),
                account: Some("eigna".into()),
                account_email: Some("alex@acme.example".into()),
            })
        );

        let err = parse_broker_loopback_request(
            "GET /oauth/callback?error=access_denied&provider=gmail HTTP/1.1",
            "gmail",
        );
        assert_eq!(
            err,
            BrokerCallbackParse::OAuthError {
                error: "access_denied".into(),
                provider: Some("gmail".into()),
            }
        );

        let mismatch = parse_broker_loopback_request(
            "GET /oauth/callback?handoff_code=hc_live_abc123&provider=slack HTTP/1.1",
            "gmail",
        );
        assert_eq!(mismatch, BrokerCallbackParse::Invalid);

        assert_eq!(
            parse_broker_loopback_request("GET /favicon.ico HTTP/1.1", "gmail"),
            BrokerCallbackParse::IgnoreFavicon
        );
    }

    #[test]
    fn ephemeral_loopback_listener_serves_branded_html_and_returns_handoff() {
        let cancel = Arc::new(AtomicBool::new(false));
        let (addr, rx, handle) =
            BrokerOAuthLoopbackListener::bind_ephemeral("gmail", Arc::clone(&cancel)).unwrap();
        assert!(addr.port() >= 1024);

        let mut stream = TcpStream::connect(addr).unwrap();
        stream
            .write_all(
                b"GET /oauth/callback?handoff_code=hc_tok_987654&provider=gmail&account=alex%40acme.example HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
            )
            .unwrap();
        let mut resp = String::new();
        let _ = stream.read_to_string(&mut resp);
        assert!(resp.contains("200 OK"));
        assert!(resp.contains("Connected to Eigna Bots"));
        assert!(resp.contains("alex@acme.example"));

        let received = rx.recv_timeout(Duration::from_secs(2)).unwrap().unwrap();
        assert_eq!(received.handoff_code, "hc_tok_987654");
        assert_eq!(received.provider, "gmail");
        assert_eq!(received.account.as_deref(), Some("alex@acme.example"));

        cancel.store(true, Ordering::Relaxed);
        let _ = handle.join();
    }

    #[test]
    fn broker_start_503_unconfigured_exchange_and_refresh_work_with_recorded_mocks() {
        // 1. Start 200 OK (recorded B17 contract)
        let start_url = spawn_single_response_server(
            "200 OK",
            r#"{"authorize_url":"https://accounts.google.com/o/oauth2/v2/auth?state=st_123","state":"st_123","expires_in_secs":600}"#,
        );
        let started = start_broker_oauth(
            &start_url,
            &mock_auth(),
            "gmail",
            "http://127.0.0.1:49200/oauth/callback",
        )
        .unwrap();
        assert!(started
            .authorize_url
            .starts_with("https://accounts.google.com"));
        assert_eq!(started.state, "st_123");
        assert_eq!(started.expires_in_secs, 600);

        // 2. Start 503 oauth_provider_not_configured -> structured fallback trigger
        let uncfg_url = spawn_single_response_server(
            "503 Service Unavailable",
            r#"{"error":"oauth_provider_not_configured","provider":"slack","callback_url":"https://api.eigna.ai/v1/plugins/oauth/slack/callback","message":"Slack OAuth is not configured on this gateway."}"#,
        );
        let err = start_broker_oauth(
            &uncfg_url,
            &mock_auth(),
            "slack",
            "http://127.0.0.1:49200/oauth/callback",
        )
        .unwrap_err();
        match &err {
            PluginOAuthError::ProviderNotConfigured {
                provider,
                callback_url,
                ..
            } => {
                assert_eq!(provider, "slack");
                assert_eq!(
                    callback_url.as_deref(),
                    Some("https://api.eigna.ai/v1/plugins/oauth/slack/callback")
                );
            }
            other => panic!("expected ProviderNotConfigured, got {other:?}"),
        }
        assert!(err.user_message().contains("Use Advanced below"));

        // 3. Exchange handoff -> sealed PluginSecretRecord with auth_source = "eigna_oauth"
        let ex_url = spawn_single_response_server(
            "200 OK",
            r#"{"provider":"gmail","access_token":"ya29.broker_access","refresh_token":"1//broker_refresh","expires_in_secs":3600,"scope":"gmail.readonly gmail.compose","account_label":"alex@acme.example"}"#,
        );
        let ex = exchange_broker_handoff(&ex_url, &mock_auth(), "hc_live_999").unwrap();
        let rec = secret_record_from_exchange(ex, 1_700_000_000);
        assert!(rec.is_eigna_oauth());
        assert_eq!(rec.access_token.as_deref(), Some("ya29.broker_access"));
        assert_eq!(rec.refresh_token.as_deref(), Some("1//broker_refresh"));
        assert_eq!(rec.expires_at_epoch_secs, Some(1_700_003_600));
        assert_eq!(rec.account_label.as_deref(), Some("alex@acme.example"));
        assert_eq!(rec.scope.as_deref(), Some("gmail.readonly gmail.compose"));

        // 4. Silent refresh -> rotated access token
        let ref_url = spawn_single_response_server(
            "200 OK",
            r#"{"access_token":"ya29.rotated_access","refresh_token":null,"expires_in_secs":3599,"scope":"gmail.readonly gmail.compose"}"#,
        );
        let refreshed =
            refresh_broker_oauth_token(&ref_url, &mock_auth(), "gmail", "1//broker_refresh")
                .unwrap();
        assert_eq!(refreshed.access_token, "ya29.rotated_access");
        assert_eq!(refreshed.expires_in_secs, Some(3599));

        // 5. Multi-account Google Workspace start + exchange preserves account_label & account_email
        let ws_start_url = spawn_single_response_server(
            "200 OK",
            r#"{"authorize_url":"https://accounts.google.com/o/oauth2/v2/auth?prompt=consent+select_account&state=st_ws","state":"st_ws","expires_in_secs":600}"#,
        );
        let ws_started = start_broker_oauth_with_account(
            &ws_start_url,
            &mock_auth(),
            "google-workspace",
            "http://127.0.0.1:49201/oauth/callback",
            Some("studio"),
        )
        .unwrap();
        assert_eq!(ws_started.state, "st_ws");

        let ws_ex_url = spawn_single_response_server(
            "200 OK",
            r#"{"provider":"google-workspace","access_token":"ya29.ws_access","refresh_token":"1//ws_refresh","expires_in_secs":3600,"scope":"gmail.readonly calendar.events drive.readonly spreadsheets","account_label":"studio","account_email":"studio@acme.example"}"#,
        );
        let ws_ex = exchange_broker_handoff(&ws_ex_url, &mock_auth(), "hc_ws_999").unwrap();
        let ws_rec = secret_record_from_exchange(ws_ex, 1_700_000_000);
        assert_eq!(ws_rec.account_label.as_deref(), Some("studio"));
        assert_eq!(ws_rec.account_email.as_deref(), Some("studio@acme.example"));
        assert_eq!(
            ws_rec.account_summary().as_deref(),
            Some("studio · studio@acme.example")
        );
    }
}
