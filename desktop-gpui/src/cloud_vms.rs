//! Eigna Cloud MicroVM Control Plane client (`/v1/cloud-vms/*`) and fail-closed
//! `cybersecurity` local-only safety guard.
//!
//! All network calls execute through the pluggable [`CloudHttpTransport`] trait so unit tests
//! run 100% offline against recorded gateway responses. Never exposes underlying infrastructure
//! provider identifiers in UI copy, errors, or logs.

use crate::api::{
    EIGNA_ORIGIN_HEADER_VALUE, EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_HEADER_VALUE,
    EIGNA_SESSION_EXPIRED_MSG,
};
use crate::pq_auth::{is_pq_api_key, sign_pq_request};
use crate::pq_vault::install_pq_tls_provider;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use eigna_sandboxd::CloudVmPowerState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

pub const CLOUD_VMS_PATH: &str = "/v1/cloud-vms";
pub const BOTS_AVATAR_PATH: &str = "/v1/bots/avatar";
pub const DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS: u32 = 15;
pub const CYBERSECURITY_CLOUD_BLOCKED_MSG: &str =
    "Cybersecurity models run locally or on a dedicated GPU only (Cloud microVMs disabled for safety).";
pub const DEFAULT_CLOUD_VM_TEST_CMD: &[&str] = &[
    "sh",
    "-c",
    "uname -a && id && hostname && ls -la /workspace 2>/dev/null || pwd",
];

/// Credentials forwarded to `https://api.eigna.ai` for `/v1/cloud-vms/*` and `/v1/bots/sync`.
///
/// Prefers the member session cookie when present so the gateway resolves the verified member
/// email (`session_email`) for per-user bot sync and subscription entitlements; falls back to
/// org Bearer / PQ PoP API key or delegation bearer token when no session cookie exists.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloudGatewayAuth {
    pub session_cookie: Option<String>,
    pub api_key: Option<String>,
    pub delegation_token: Option<String>,
}

impl CloudGatewayAuth {
    pub fn has_credentials(&self) -> bool {
        self.session_cookie
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || self
                .api_key
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
            || self
                .delegation_token
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudHttpRequest {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudHttpResponse {
    pub status: u16,
    pub body: String,
}

/// Pluggable blocking HTTP transport shared by Cloud VM and Bot Sync clients (mockable in tests).
pub trait CloudHttpTransport {
    fn send(&self, req: &CloudHttpRequest) -> Result<CloudHttpResponse, String>;
}

#[derive(Debug, Clone)]
pub struct ReqwestCloudTransport {
    client: reqwest::blocking::Client,
}

impl ReqwestCloudTransport {
    pub fn new() -> Result<Self, String> {
        install_pq_tls_provider();
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(35))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        Ok(Self { client })
    }
}

impl CloudHttpTransport for ReqwestCloudTransport {
    fn send(&self, req: &CloudHttpRequest) -> Result<CloudHttpResponse, String> {
        let mut builder = match req.method {
            "GET" => self.client.get(&req.url),
            "POST" => self.client.post(&req.url),
            "PUT" => self.client.put(&req.url),
            "DELETE" => self.client.delete(&req.url),
            other => return Err(format!("Unsupported HTTP method: {other}")),
        };
        if req.timeout_secs > 0 {
            builder = builder.timeout(Duration::from_secs(req.timeout_secs));
        }
        for (k, v) in &req.headers {
            builder = builder.header(k.as_str(), v.as_str());
        }
        if let Some(body) = &req.body {
            builder = builder.body(body.clone());
        }
        let resp = builder
            .send()
            .map_err(|e| format!("Gateway request {} {} failed: {e}", req.method, req.url))?;
        let status = resp.status().as_u16();
        let body = resp
            .text()
            .map_err(|e| format!("Failed reading gateway response from {}: {e}", req.url))?;
        Ok(CloudHttpResponse { status, body })
    }
}

pub(crate) fn build_cloud_gateway_headers(
    method: &str,
    url: &str,
    body: &[u8],
    auth: &CloudGatewayAuth,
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

    if let Some(cookie) = auth
        .session_cookie
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        headers.push(("Cookie".to_string(), cookie.to_string()));
        headers.push(("Origin".to_string(), EIGNA_ORIGIN_HEADER_VALUE.to_string()));
        return Ok(headers);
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

    if let Some(tok) = auth
        .delegation_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        headers.push(("Authorization".to_string(), format!("Bearer {tok}")));
        return Ok(headers);
    }

    Err("Sign in with your Eigna account first.".to_string())
}

pub fn valid_cloud_bot_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && !value.contains("..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b))
}

/// Fail-closed check matching the gateway rule: offensive `cybersecurity` models cannot run
/// inside internet-connected Eigna Cloud microVMs. Defensive `security`, `media`, `coding`,
/// `general`, and other kinds remain allowed.
pub fn is_forbidden_cloud_vm_model(model_kind: Option<&str>, model_id: Option<&str>) -> bool {
    if let Some(kind) = model_kind {
        let norm = kind.trim().to_ascii_lowercase();
        if matches!(
            norm.as_str(),
            "cybersecurity" | "offensive_cybersecurity" | "cybersecurity_offensive"
        ) {
            return true;
        }
    }
    if let Some(id) = model_id {
        let norm = id.trim().to_ascii_lowercase();
        if norm
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|token| token == "cybersecurity")
        {
            return true;
        }
    }
    false
}

/// Server-reported power state for an isolated Eigna Cloud microVM.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CloudVmRemotePowerState {
    Provisioning,
    Awake,
    Sleeping,
    Stopped,
    Error,
}

impl CloudVmRemotePowerState {
    pub fn to_local_power_state(self) -> CloudVmPowerState {
        match self {
            Self::Awake => CloudVmPowerState::Awake,
            Self::Provisioning | Self::Sleeping | Self::Stopped | Self::Error => {
                CloudVmPowerState::Sleeping
            }
        }
    }
}

/// Strictly sanitized public Cloud microVM view returned by `/v1/cloud-vms*`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudVmView {
    pub vm_id: String,
    pub bot_id: String,
    pub region: String,
    pub runtime: String,
    pub power_state: CloudVmRemotePowerState,
    pub idle_auto_pause_secs: i32,
    pub last_activity_at: String,
    pub created_at: String,
    pub updated_at: String,
}

impl CloudVmView {
    pub fn public_region_badge(&self) -> &'static str {
        match self.region.trim().to_ascii_lowercase().as_str() {
            "ch" => "CH",
            _ => "EU",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreateCloudVmPayload {
    pub bot_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_auto_pause_secs: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecCloudVmPayload {
    pub command: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecCloudVmResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeleteCloudVmResult {
    pub deleted: bool,
    pub bot_id: String,
    pub vm_id: String,
}

#[derive(Debug, Deserialize)]
struct CloudVmListEnvelope {
    #[serde(default)]
    data: Vec<CloudVmView>,
}

#[derive(Debug, Deserialize)]
struct GatewayErrorInner {
    #[serde(default)]
    code: String,
    #[serde(default)]
    message: String,
}

#[derive(Debug, Deserialize)]
struct GatewayErrorEnvelope {
    error: GatewayErrorInner,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudVmError {
    PlanRequired,
    ForbiddenModelKind(String),
    HostUnconfigured,
    NotFound,
    Timeout,
    Unauthorized,
    InvalidRequest(String),
    Other(String),
}

impl fmt::Display for CloudVmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PlanRequired => f.write_str(
                "Eigna Cloud requires an active paid Cloud plan. Local Bots on this computer remain free.",
            ),
            Self::ForbiddenModelKind(msg) => f.write_str(msg),
            Self::HostUnconfigured => f.write_str(
                "Eigna Cloud microVM pool is temporarily unavailable. Try again shortly.",
            ),
            Self::NotFound => f.write_str("No isolated Cloud microVM exists for this Bot yet."),
            Self::Timeout => {
                f.write_str("Isolated Cloud microVM request timed out. Try waking the VM again.")
            }
            Self::Unauthorized => f.write_str(EIGNA_SESSION_EXPIRED_MSG),
            Self::InvalidRequest(msg) => f.write_str(msg),
            Self::Other(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for CloudVmError {}

pub fn parse_cloud_vm_error(status: u16, raw_body: &str) -> CloudVmError {
    let parsed = serde_json::from_str::<GatewayErrorEnvelope>(raw_body).ok();
    let code = parsed
        .as_ref()
        .map(|e| e.error.code.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let message = parsed
        .as_ref()
        .map(|e| e.error.message.trim().to_string())
        .filter(|m| !m.is_empty());

    match (status, code.as_str()) {
        (402, _) | (_, "cloud_plan_required") => CloudVmError::PlanRequired,
        (403, "cloud_vm_forbidden_for_model_kind") => {
            CloudVmError::ForbiddenModelKind(CYBERSECURITY_CLOUD_BLOCKED_MSG.to_string())
        }
        (503, "cloud_vm_host_unconfigured") | (_, "cloud_vm_host_unconfigured") => {
            CloudVmError::HostUnconfigured
        }
        (404, _) => CloudVmError::NotFound,
        (504, _) | (_, "cloud_vm_timeout") => CloudVmError::Timeout,
        (401, _) => CloudVmError::Unauthorized,
        (400, _) => CloudVmError::InvalidRequest(
            message.unwrap_or_else(|| "Invalid Cloud microVM request.".to_string()),
        ),
        _ => CloudVmError::Other(format!(
            "Eigna Cloud microVM returned HTTP {status}{}",
            if code.is_empty() {
                String::new()
            } else {
                format!(" ({code})")
            }
        )),
    }
}

fn gateway_base(gateway_url: &str) -> String {
    let trimmed = gateway_url.trim().trim_end_matches('/');
    trimmed.strip_suffix("/v1").unwrap_or(trimmed).to_string()
}

pub fn parse_cloud_vms_list_response(raw: &str) -> Result<Vec<CloudVmView>, CloudVmError> {
    let env: CloudVmListEnvelope = serde_json::from_str(raw)
        .map_err(|e| CloudVmError::Other(format!("Invalid /v1/cloud-vms response: {e}")))?;
    Ok(env.data)
}

pub fn parse_cloud_vm_view(raw: &str) -> Result<CloudVmView, CloudVmError> {
    serde_json::from_str(raw)
        .map_err(|e| CloudVmError::Other(format!("Invalid Cloud microVM JSON response: {e}")))
}

pub fn parse_exec_cloud_vm_response(raw: &str) -> Result<ExecCloudVmResult, CloudVmError> {
    serde_json::from_str(raw)
        .map_err(|e| CloudVmError::Other(format!("Invalid Cloud microVM exec response: {e}")))
}

pub fn parse_delete_cloud_vm_response(raw: &str) -> Result<DeleteCloudVmResult, CloudVmError> {
    serde_json::from_str(raw)
        .map_err(|e| CloudVmError::Other(format!("Invalid Cloud microVM delete response: {e}")))
}

/// Sanitizes raw kernel/hostname/runtime output from isolated Cloud microVMs so underlying
/// infrastructure provider identifiers never appear in client-facing UI copy or logs.
pub fn sanitize_cloud_vm_output(raw: &str) -> String {
    let mut out = raw.to_string();
    for (needle, replacement) in [
        ("-fly-", "-eigna-"),
        ("-fly", "-eigna"),
        ("-FLY", "-eigna"),
        (".fly.dev", ".eigna.cloud"),
        ("fly.io", "eigna.cloud"),
        ("flyio", "eigna"),
    ] {
        if out.contains(needle) {
            out = out.replace(needle, replacement);
        }
    }
    out
}

/// Formats bounded command output from an isolated Cloud microVM for Screen & Terminal panels.
pub fn format_cloud_vm_exec_output(res: &ExecCloudVmResult) -> String {
    let mut parts: Vec<String> = Vec::new();
    let stdout = sanitize_cloud_vm_output(res.stdout.trim_end());
    let stderr = sanitize_cloud_vm_output(res.stderr.trim_end());
    if !stdout.is_empty() {
        parts.push(stdout);
    }
    if !stderr.is_empty() {
        parts.push(format!("[stderr]\n{stderr}"));
    }
    parts.push(format!(
        "[exit {} · {} ms · isolated microVM]",
        res.exit_code, res.duration_ms
    ));
    parts.join("\n")
}

pub fn list_cloud_vms_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    transport: &dyn CloudHttpTransport,
) -> Result<Vec<CloudVmView>, CloudVmError> {
    let url = format!("{}{CLOUD_VMS_PATH}", gateway_base(gateway_url));
    let headers =
        build_cloud_gateway_headers("GET", &url, &[], auth, false).map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "GET",
            url,
            headers,
            body: None,
            timeout_secs: 15,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_cloud_vms_list_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn list_cloud_vms(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
) -> Result<Vec<CloudVmView>, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    list_cloud_vms_with_transport(gateway_url, auth, &transport)
}

pub fn provision_cloud_vm_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    payload: &CreateCloudVmPayload,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudVmView, CloudVmError> {
    if !valid_cloud_bot_id(&payload.bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud microVM: {}",
            payload.bot_id
        )));
    }
    if is_forbidden_cloud_vm_model(payload.model_kind.as_deref(), payload.model_id.as_deref()) {
        return Err(CloudVmError::ForbiddenModelKind(
            CYBERSECURITY_CLOUD_BLOCKED_MSG.to_string(),
        ));
    }
    let url = format!("{}{CLOUD_VMS_PATH}", gateway_base(gateway_url));
    let body = serde_json::to_vec(payload)
        .map_err(|e| CloudVmError::Other(format!("Failed serializing Cloud VM request: {e}")))?;
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)
        .map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "POST",
            url,
            headers,
            body: Some(body),
            timeout_secs: 35,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_cloud_vm_view(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn provision_cloud_vm(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    payload: &CreateCloudVmPayload,
) -> Result<CloudVmView, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    provision_cloud_vm_with_transport(gateway_url, auth, payload, &transport)
}

pub fn wake_cloud_vm_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudVmView, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud microVM wake: {bot_id}"
        )));
    }
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/wake",
        gateway_base(gateway_url)
    );
    let headers =
        build_cloud_gateway_headers("POST", &url, &[], auth, false).map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "POST",
            url,
            headers,
            body: None,
            timeout_secs: 35,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_cloud_vm_view(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn wake_cloud_vm(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
) -> Result<CloudVmView, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    wake_cloud_vm_with_transport(gateway_url, auth, bot_id, &transport)
}

pub fn pause_cloud_vm_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudVmView, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud microVM pause: {bot_id}"
        )));
    }
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/pause",
        gateway_base(gateway_url)
    );
    let headers =
        build_cloud_gateway_headers("POST", &url, &[], auth, false).map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "POST",
            url,
            headers,
            body: None,
            timeout_secs: 25,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_cloud_vm_view(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn pause_cloud_vm(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
) -> Result<CloudVmView, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    pause_cloud_vm_with_transport(gateway_url, auth, bot_id, &transport)
}

pub fn exec_cloud_vm_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    command: &[&str],
    timeout_secs: Option<u32>,
    transport: &dyn CloudHttpTransport,
) -> Result<ExecCloudVmResult, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud microVM exec: {bot_id}"
        )));
    }
    let payload = ExecCloudVmPayload {
        command: command.iter().map(|s| (*s).to_string()).collect(),
        timeout_secs: Some(timeout_secs.unwrap_or(DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS)),
    };
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/exec",
        gateway_base(gateway_url)
    );
    let body = serde_json::to_vec(&payload)
        .map_err(|e| CloudVmError::Other(format!("Failed serializing exec request: {e}")))?;
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)
        .map_err(CloudVmError::Other)?;
    let http_timeout = u64::from(payload.timeout_secs.unwrap_or(15)).saturating_add(15);
    let resp = transport
        .send(&CloudHttpRequest {
            method: "POST",
            url,
            headers,
            body: Some(body),
            timeout_secs: http_timeout,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_exec_cloud_vm_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn exec_cloud_vm(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    command: &[&str],
    timeout_secs: Option<u32>,
) -> Result<ExecCloudVmResult, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    exec_cloud_vm_with_transport(gateway_url, auth, bot_id, command, timeout_secs, &transport)
}

pub fn delete_cloud_vm_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    transport: &dyn CloudHttpTransport,
) -> Result<DeleteCloudVmResult, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud microVM delete: {bot_id}"
        )));
    }
    let url = format!("{}{CLOUD_VMS_PATH}/{bot_id}", gateway_base(gateway_url));
    let headers = build_cloud_gateway_headers("DELETE", &url, &[], auth, false)
        .map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "DELETE",
            url,
            headers,
            body: None,
            timeout_secs: 25,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_delete_cloud_vm_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn delete_cloud_vm(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
) -> Result<DeleteCloudVmResult, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    delete_cloud_vm_with_transport(gateway_url, auth, bot_id, &transport)
}

/// Destroys a Bot's isolated Cloud microVM via `DELETE /v1/cloud-vms/{bot_id}`, treating
/// `404 not_found` as already-clean idempotent success (`Ok(None)`).
pub fn delete_cloud_vm_if_exists_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    transport: &dyn CloudHttpTransport,
) -> Result<Option<DeleteCloudVmResult>, CloudVmError> {
    match delete_cloud_vm_with_transport(gateway_url, auth, bot_id, transport) {
        Ok(result) => Ok(Some(result)),
        Err(CloudVmError::NotFound) => Ok(None),
        Err(err) => Err(err),
    }
}

pub fn delete_cloud_vm_if_exists(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
) -> Result<Option<DeleteCloudVmResult>, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    delete_cloud_vm_if_exists_with_transport(gateway_url, auth, bot_id, &transport)
}

/// Result of waking (if needed) and executing one command inside a Bot's isolated Cloud microVM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudVmAcpExecOutcome {
    pub vm: CloudVmView,
    pub exec: ExecCloudVmResult,
    pub woke_vm: bool,
}

/// Ensures the Bot's isolated Cloud microVM is provisioned and awake (calling `POST /v1/cloud-vms`
/// and `POST /v1/cloud-vms/:bot_id/wake` when sleeping), then executes `command` via
/// `POST /v1/cloud-vms/:bot_id/exec`. Fails closed on forbidden `cybersecurity` models before any
/// network request leaves the device.
pub fn ensure_awake_and_exec_cloud_vm_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    payload: &CreateCloudVmPayload,
    command: &[&str],
    timeout_secs: Option<u32>,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudVmAcpExecOutcome, CloudVmError> {
    if !valid_cloud_bot_id(&payload.bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud microVM: {}",
            payload.bot_id
        )));
    }
    if is_forbidden_cloud_vm_model(payload.model_kind.as_deref(), payload.model_id.as_deref()) {
        return Err(CloudVmError::ForbiddenModelKind(
            CYBERSECURITY_CLOUD_BLOCKED_MSG.to_string(),
        ));
    }
    if command.is_empty() || command.iter().all(|s| s.trim().is_empty()) {
        return Err(CloudVmError::InvalidRequest(
            "Cloud microVM exec command must not be empty.".to_string(),
        ));
    }

    let mut vm = provision_cloud_vm_with_transport(gateway_url, auth, payload, transport)?;
    let mut woke_vm = false;
    if vm.power_state != CloudVmRemotePowerState::Awake {
        vm = wake_cloud_vm_with_transport(gateway_url, auth, &payload.bot_id, transport)?;
        woke_vm = true;
    }
    let exec = exec_cloud_vm_with_transport(
        gateway_url,
        auth,
        &payload.bot_id,
        command,
        timeout_secs,
        transport,
    )?;
    Ok(CloudVmAcpExecOutcome { vm, exec, woke_vm })
}

pub fn ensure_awake_and_exec_cloud_vm(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    payload: &CreateCloudVmPayload,
    command: &[&str],
    timeout_secs: Option<u32>,
) -> Result<CloudVmAcpExecOutcome, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    ensure_awake_and_exec_cloud_vm_with_transport(
        gateway_url,
        auth,
        payload,
        command,
        timeout_secs,
        &transport,
    )
}

/// Live framebuffer screenshot & desktop status returned by `GET /v1/cloud-vms/{bot_id}/screen`
/// and `POST /v1/cloud-vms/{bot_id}/input`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CloudVmScreenResponse {
    #[serde(default)]
    pub image_b64: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub has_browser: bool,
    #[serde(default)]
    pub has_terminal: bool,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub vm: Option<CloudVmView>,
}

/// Interactive desktop input payload sent to `POST /v1/cloud-vms/{bot_id}/input`.
///
/// Matches the Eigna gateway `InputCloudVmRequest` contract
/// (`#[serde(deny_unknown_fields)]`) byte-for-byte.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CloudVmInputPayload {
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_y: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl CloudVmInputPayload {
    pub fn navigate(url: impl Into<String>) -> Self {
        Self {
            action: "navigate".into(),
            url: Some(url.into()),
            ..Default::default()
        }
    }

    pub fn open_browser() -> Self {
        Self {
            action: "open_browser".into(),
            ..Default::default()
        }
    }

    pub fn open_terminal() -> Self {
        Self {
            action: "open_terminal".into(),
            ..Default::default()
        }
    }

    pub fn click(x: i32, y: i32, double: bool) -> Self {
        Self {
            action: if double { "double_click" } else { "click" }.into(),
            x: Some(x),
            y: Some(y),
            button: if double { None } else { Some(1) },
            ..Default::default()
        }
    }

    pub fn right_click(x: i32, y: i32) -> Self {
        Self {
            action: "click".into(),
            x: Some(x),
            y: Some(y),
            button: Some(3),
            ..Default::default()
        }
    }

    pub fn scroll(x: i32, y: i32, delta_y: i32) -> Self {
        let clamped = delta_y.clamp(-100, 100);
        let non_zero = if clamped == 0 {
            if delta_y < 0 {
                -1
            } else {
                1
            }
        } else {
            clamped
        };
        Self {
            action: "scroll".into(),
            x: Some(x),
            y: Some(y),
            delta_y: Some(non_zero),
            ..Default::default()
        }
    }

    pub fn type_text(text: impl Into<String>) -> Self {
        Self {
            action: "type".into(),
            text: Some(text.into()),
            ..Default::default()
        }
    }

    pub fn press_key(key: impl Into<String>) -> Self {
        Self {
            action: "key".into(),
            key: Some(key.into()),
            ..Default::default()
        }
    }
}

/// Interactive persistent shell request sent to `POST /v1/cloud-vms/{bot_id}/terminal`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudVmTerminalPayload {
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u32>,
}

/// Interactive persistent shell result returned by `POST /v1/cloud-vms/{bot_id}/terminal`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CloudVmTerminalResponse {
    #[serde(default)]
    pub stdout: String,
    #[serde(default)]
    pub stderr: String,
    #[serde(default)]
    pub exit_code: i32,
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub vm: Option<CloudVmView>,
}

/// One workspace directory entry returned by `GET /v1/cloud-vms/{bot_id}/files`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudVmFileEntry {
    pub name: String,
    #[serde(default)]
    pub is_dir: bool,
    #[serde(default)]
    pub size: u64,
}

/// Directory listing returned by `GET /v1/cloud-vms/{bot_id}/files?path=...`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CloudVmFilesResponse {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub entries: Vec<CloudVmFileEntry>,
    #[serde(default)]
    pub vm: Option<CloudVmView>,
}

/// Percent-encodes a URL query component (RFC 3986 unreserved bytes pass through).
pub fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        let unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/');
        if unreserved {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn parse_cloud_vm_screen_response(raw: &str) -> Result<CloudVmScreenResponse, CloudVmError> {
    let mut parsed: CloudVmScreenResponse = serde_json::from_str(raw)
        .map_err(|e| CloudVmError::Other(format!("Invalid Cloud microVM screen response: {e}")))?;
    parsed.title = sanitize_cloud_vm_output(&parsed.title);
    parsed.cwd = sanitize_cloud_vm_output(&parsed.cwd);
    Ok(parsed)
}

pub fn parse_cloud_vm_terminal_response(
    raw: &str,
) -> Result<CloudVmTerminalResponse, CloudVmError> {
    let mut parsed: CloudVmTerminalResponse = serde_json::from_str(raw).map_err(|e| {
        CloudVmError::Other(format!("Invalid Cloud microVM terminal response: {e}"))
    })?;
    parsed.stdout = sanitize_cloud_vm_output(&parsed.stdout);
    parsed.stderr = sanitize_cloud_vm_output(&parsed.stderr);
    parsed.cwd = sanitize_cloud_vm_output(&parsed.cwd);
    Ok(parsed)
}

pub fn parse_cloud_vm_files_response(raw: &str) -> Result<CloudVmFilesResponse, CloudVmError> {
    serde_json::from_str(raw)
        .map_err(|e| CloudVmError::Other(format!("Invalid Cloud microVM files response: {e}")))
}

pub fn fetch_cloud_vm_screen_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudVmScreenResponse, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud microVM screen: {bot_id}"
        )));
    }
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/screen",
        gateway_base(gateway_url)
    );
    let headers =
        build_cloud_gateway_headers("GET", &url, &[], auth, false).map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "GET",
            url,
            headers,
            body: None,
            timeout_secs: 20,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_cloud_vm_screen_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn fetch_cloud_vm_screen(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
) -> Result<CloudVmScreenResponse, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    fetch_cloud_vm_screen_with_transport(gateway_url, auth, bot_id, &transport)
}

pub fn send_cloud_vm_input_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    payload: &CloudVmInputPayload,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudVmScreenResponse, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud microVM input: {bot_id}"
        )));
    }
    if payload.action.trim().is_empty() {
        return Err(CloudVmError::InvalidRequest(
            "Cloud microVM input action must not be empty.".to_string(),
        ));
    }
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/input",
        gateway_base(gateway_url)
    );
    let body = serde_json::to_vec(payload)
        .map_err(|e| CloudVmError::Other(format!("Failed serializing VM input payload: {e}")))?;
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)
        .map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "POST",
            url,
            headers,
            body: Some(body),
            timeout_secs: 25,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_cloud_vm_screen_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn send_cloud_vm_input(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    payload: &CloudVmInputPayload,
) -> Result<CloudVmScreenResponse, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    send_cloud_vm_input_with_transport(gateway_url, auth, bot_id, payload, &transport)
}

pub fn run_cloud_vm_terminal_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    command: &str,
    timeout_secs: Option<u32>,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudVmTerminalResponse, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud microVM terminal: {bot_id}"
        )));
    }
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err(CloudVmError::InvalidRequest(
            "Terminal command must not be empty.".to_string(),
        ));
    }
    let payload = CloudVmTerminalPayload {
        command: trimmed.to_string(),
        timeout_secs: Some(timeout_secs.unwrap_or(DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS)),
    };
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/terminal",
        gateway_base(gateway_url)
    );
    let body = serde_json::to_vec(&payload)
        .map_err(|e| CloudVmError::Other(format!("Failed serializing terminal payload: {e}")))?;
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)
        .map_err(CloudVmError::Other)?;
    let http_timeout = u64::from(payload.timeout_secs.unwrap_or(15)).saturating_add(15);
    let resp = transport
        .send(&CloudHttpRequest {
            method: "POST",
            url,
            headers,
            body: Some(body),
            timeout_secs: http_timeout,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_cloud_vm_terminal_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn run_cloud_vm_terminal(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    command: &str,
    timeout_secs: Option<u32>,
) -> Result<CloudVmTerminalResponse, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    run_cloud_vm_terminal_with_transport(
        gateway_url,
        auth,
        bot_id,
        command,
        timeout_secs,
        &transport,
    )
}

pub fn list_cloud_vm_files_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    path: Option<&str>,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudVmFilesResponse, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud microVM files: {bot_id}"
        )));
    }
    let clean_path = path
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .unwrap_or("/workspace");
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/files?path={}",
        gateway_base(gateway_url),
        encode_query_component(clean_path)
    );
    let headers =
        build_cloud_gateway_headers("GET", &url, &[], auth, false).map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "GET",
            url,
            headers,
            body: None,
            timeout_secs: 15,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_cloud_vm_files_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn list_cloud_vm_files(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    path: Option<&str>,
) -> Result<CloudVmFilesResponse, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    list_cloud_vm_files_with_transport(gateway_url, auth, bot_id, path, &transport)
}

/// Request body for `POST /v1/bots/avatar`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GenerateBotAvatarPayload {
    pub prompt: String,
}

fn default_avatar_mime_type() -> String {
    "image/png".to_string()
}

/// Response body returned by `POST /v1/bots/avatar`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GenerateBotAvatarResponse {
    pub image_b64: String,
    #[serde(default = "default_avatar_mime_type")]
    pub mime_type: String,
}

pub fn parse_generate_bot_avatar_response(
    raw: &str,
) -> Result<GenerateBotAvatarResponse, CloudVmError> {
    let parsed: GenerateBotAvatarResponse = serde_json::from_str(raw)
        .map_err(|e| CloudVmError::Other(format!("Invalid Bot avatar response: {e}")))?;
    let clean = crate::avatar::strip_base64_data_uri(&parsed.image_b64);
    if clean.is_empty() {
        return Err(CloudVmError::Other(
            "Avatar generation returned an empty image.".into(),
        ));
    }
    Ok(GenerateBotAvatarResponse {
        image_b64: clean.to_string(),
        mime_type: if parsed.mime_type.trim().is_empty() {
            default_avatar_mime_type()
        } else {
            parsed.mime_type.trim().to_string()
        },
    })
}

/// Generates a custom Bot avatar PNG via `POST /v1/bots/avatar`.
pub fn generate_bot_avatar_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    prompt: &str,
    transport: &dyn CloudHttpTransport,
) -> Result<GenerateBotAvatarResponse, CloudVmError> {
    let clean_prompt = prompt.trim();
    if clean_prompt.is_empty() {
        return Err(CloudVmError::InvalidRequest(
            "Describe your Bot's look before generating.".to_string(),
        ));
    }
    let payload = GenerateBotAvatarPayload {
        prompt: clean_prompt.chars().take(400).collect(),
    };
    let url = format!("{}{BOTS_AVATAR_PATH}", gateway_base(gateway_url));
    let body = serde_json::to_vec(&payload)
        .map_err(|e| CloudVmError::Other(format!("Failed serializing avatar request: {e}")))?;
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)
        .map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "POST",
            url,
            headers,
            body: Some(body),
            timeout_secs: 45,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_generate_bot_avatar_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn generate_bot_avatar(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    prompt: &str,
) -> Result<GenerateBotAvatarResponse, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    generate_bot_avatar_with_transport(gateway_url, auth, prompt, &transport)
}

/// Response body returned by `DELETE /v1/cloud-vms/{bot_id}/files`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ClearCloudVmFilesResult {
    #[serde(default)]
    pub cleared: bool,
    #[serde(default)]
    pub bot_id: String,
    #[serde(default)]
    pub deleted_count: u64,
}

pub fn parse_clear_cloud_vm_files_response(
    raw: &str,
) -> Result<ClearCloudVmFilesResult, CloudVmError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(ClearCloudVmFilesResult {
            cleared: true,
            ..Default::default()
        });
    }
    serde_json::from_str(trimmed)
        .map_err(|e| CloudVmError::Other(format!("Invalid clear Cloud VM files response: {e}")))
}

/// Permanently clears all workspace files inside a Cloud Bot's isolated microVM via
/// `DELETE /v1/cloud-vms/{bot_id}/files`.
pub fn clear_cloud_vm_files_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    transport: &dyn CloudHttpTransport,
) -> Result<ClearCloudVmFilesResult, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for clearing Cloud VM files: {bot_id}"
        )));
    }
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/files",
        gateway_base(gateway_url)
    );
    let headers = build_cloud_gateway_headers("DELETE", &url, &[], auth, false)
        .map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "DELETE",
            url,
            headers,
            body: None,
            timeout_secs: 25,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_clear_cloud_vm_files_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn clear_cloud_vm_files(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
) -> Result<ClearCloudVmFilesResult, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    clear_cloud_vm_files_with_transport(gateway_url, auth, bot_id, &transport)
}

/// Request body sent to `PUT /v1/cloud-vms/{bot_id}/vault`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PutCloudVmVaultPayload {
    pub secrets: BTreeMap<String, String>,
}

/// Response returned by `PUT /v1/cloud-vms/{bot_id}/vault`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct PutCloudVmVaultResult {
    #[serde(default)]
    pub synced: bool,
    #[serde(default)]
    pub count: usize,
}

pub fn parse_put_cloud_vm_vault_response(raw: &str) -> Result<PutCloudVmVaultResult, CloudVmError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(PutCloudVmVaultResult {
            synced: true,
            count: 0,
        });
    }
    serde_json::from_str(trimmed)
        .map_err(|e| CloudVmError::Other(format!("Invalid Cloud VM vault response: {e}")))
}

/// Pushes the user's reusable Vault secrets to an active Cloud Bot microVM via
/// `PUT /v1/cloud-vms/{bot_id}/vault` so `/run/eigna-vault.env` stays up to date.
pub fn sync_cloud_vm_vault_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    secrets: &BTreeMap<String, String>,
    transport: &dyn CloudHttpTransport,
) -> Result<PutCloudVmVaultResult, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud VM vault sync: {bot_id}"
        )));
    }
    if secrets.len() > crate::storage::MAX_USER_VAULT_SECRETS {
        return Err(CloudVmError::InvalidRequest(format!(
            "Too many vault secrets (max {}).",
            crate::storage::MAX_USER_VAULT_SECRETS
        )));
    }
    for (k, v) in secrets {
        crate::storage::validate_vault_secret_key(k).map_err(CloudVmError::InvalidRequest)?;
        crate::storage::validate_vault_secret_value(v).map_err(CloudVmError::InvalidRequest)?;
    }
    let payload = PutCloudVmVaultPayload {
        secrets: secrets.clone(),
    };
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/vault",
        gateway_base(gateway_url)
    );
    let body = serde_json::to_vec(&payload)
        .map_err(|e| CloudVmError::Other(format!("Failed serializing Cloud VM vault body: {e}")))?;
    let headers =
        build_cloud_gateway_headers("PUT", &url, &body, auth, true).map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "PUT",
            url,
            headers,
            body: Some(body),
            timeout_secs: 20,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_put_cloud_vm_vault_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn sync_cloud_vm_vault(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    secrets: &BTreeMap<String, String>,
) -> Result<PutCloudVmVaultResult, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    sync_cloud_vm_vault_with_transport(gateway_url, auth, bot_id, secrets, &transport)
}

/// Scales a pointer position inside a fill-stretched live viewport (`rendered_w x rendered_h`)
/// into integer pixel coordinates `(0..vm_width, 0..vm_height)` inside the remote microVM framebuffer.
pub fn scale_screen_pointer(
    local_x: f32,
    local_y: f32,
    rendered_w: f32,
    rendered_h: f32,
    vm_width: u32,
    vm_height: u32,
) -> Option<(i32, i32)> {
    if rendered_w <= 1.0 || rendered_h <= 1.0 || vm_width == 0 || vm_height == 0 {
        return None;
    }
    let nx = (local_x / rendered_w).clamp(0.0, 1.0);
    let ny = (local_y / rendered_h).clamp(0.0, 1.0);
    let max_x = vm_width.saturating_sub(1) as f32;
    let max_y = vm_height.saturating_sub(1) as f32;
    Some(((nx * max_x).round() as i32, (ny * max_y).round() as i32))
}

/// Computes the centered `(offset_x, offset_y, draw_w, draw_h)` rectangle where a
/// `vm_width x vm_height` framebuffer renders under `ObjectFit::Contain` inside
/// `rendered_w x rendered_h`. Matches GPUI's `ObjectFit::Contain` geometry exactly.
pub fn contain_fit_rect(
    rendered_w: f32,
    rendered_h: f32,
    vm_width: u32,
    vm_height: u32,
) -> Option<(f32, f32, f32, f32)> {
    if rendered_w <= 1.0 || rendered_h <= 1.0 || vm_width == 0 || vm_height == 0 {
        return None;
    }
    let src_w = vm_width as f32;
    let src_h = vm_height as f32;
    let scale = (rendered_w / src_w).min(rendered_h / src_h);
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let draw_w = src_w * scale;
    let draw_h = src_h * scale;
    let offset_x = (rendered_w - draw_w) * 0.5;
    let offset_y = (rendered_h - draw_h) * 0.5;
    Some((offset_x, offset_y, draw_w, draw_h))
}

/// Letterbox-aware pointer scaling for `ObjectFit::Contain` VM viewports.
///
/// Maps `(local_x, local_y)` against the actual centered image rectangle inside
/// `rendered_w x rendered_h` so clicks hit exact VM framebuffer pixels even when the
/// container is wider or taller than the VM screen. Clicks inside dead letterbox bars
/// outside the image return `None` rather than mis-clicking the VM edge.
pub fn scale_screen_pointer_contain(
    local_x: f32,
    local_y: f32,
    rendered_w: f32,
    rendered_h: f32,
    vm_width: u32,
    vm_height: u32,
) -> Option<(i32, i32)> {
    let (offset_x, offset_y, draw_w, draw_h) =
        contain_fit_rect(rendered_w, rendered_h, vm_width, vm_height)?;
    if local_x < offset_x
        || local_x > offset_x + draw_w
        || local_y < offset_y
        || local_y > offset_y + draw_h
    {
        return None;
    }
    scale_screen_pointer(
        local_x - offset_x,
        local_y - offset_y,
        draw_w,
        draw_h,
        vm_width,
        vm_height,
    )
}

/// Pure sequencing guard preventing stale background screen polls from overwriting a newer
/// framebuffer returned by an interactive click, keystroke, scroll, or navigation input.
pub fn should_apply_screen_frame(
    current_seq: u64,
    last_applied_seq: u64,
    input_in_flight: u32,
    req_seq: u64,
    is_input_response: bool,
) -> bool {
    if is_input_response {
        req_seq >= last_applied_seq
    } else {
        input_in_flight == 0 && req_seq == current_seq && req_seq >= last_applied_seq
    }
}

// ── Native QR Channel Pairing (`/v1/cloud-vms/{bot_id}/channels/*`) ─────────────────────────────

pub const SUPPORTED_PAIRING_CHANNELS: [&str; 3] = ["whatsapp", "signal", "telegram"];

pub fn valid_pairing_channel(channel: &str) -> bool {
    SUPPORTED_PAIRING_CHANNELS
        .iter()
        .any(|c| c.eq_ignore_ascii_case(channel.trim()))
}

fn default_dm_policy() -> String {
    "pairing".to_string()
}

/// Pending OpenClaw-style 6-character sender pairing request queued for human approval.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChannelPairingRequest {
    pub code: String,
    pub sender_id: String,
    #[serde(default)]
    pub sender_label: String,
    #[serde(default)]
    pub requested_at: String,
}

/// Live state for one native linked-device or Bot messaging channel inside a Bot's Cloud microVM.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChannelState {
    pub channel: String,
    pub status: String,
    #[serde(default)]
    pub qr: Option<String>,
    #[serde(default)]
    pub qr_version: u64,
    #[serde(default)]
    pub linked_identity: Option<String>,
    #[serde(default = "default_dm_policy")]
    pub dm_policy: String,
    #[serde(default)]
    pub allow_from: Vec<String>,
    #[serde(default)]
    pub pairing_requests: Vec<ChannelPairingRequest>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub updated_at: String,
}

/// Response returned by `GET /v1/cloud-vms/{bot_id}/channels`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CloudVmChannelsResponse {
    pub bot_id: String,
    #[serde(default)]
    pub channels: Vec<ChannelState>,
}

/// Request body sent to `POST /v1/cloud-vms/{bot_id}/channels/{channel}/pair`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StartChannelPairPayload {
    pub force_refresh: bool,
    pub device_name: String,
}

/// Request body sent to `POST /v1/cloud-vms/{bot_id}/channels/{channel}/action`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ChannelActionPayload {
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dm_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_from: Option<Vec<String>>,
}

impl ChannelActionPayload {
    pub fn approve(code: impl Into<String>) -> Self {
        Self {
            action: "approve".into(),
            code: Some(code.into()),
            ..Default::default()
        }
    }

    pub fn dismiss(code: impl Into<String>) -> Self {
        Self {
            action: "dismiss".into(),
            code: Some(code.into()),
            ..Default::default()
        }
    }

    pub fn set_policy(dm_policy: impl Into<String>, allow_from: Option<Vec<String>>) -> Self {
        Self {
            action: "set_policy".into(),
            dm_policy: Some(dm_policy.into()),
            allow_from,
            ..Default::default()
        }
    }

    pub fn logout() -> Self {
        Self {
            action: "logout".into(),
            ..Default::default()
        }
    }
}

pub fn parse_cloud_vm_channels_response(
    raw: &str,
) -> Result<CloudVmChannelsResponse, CloudVmError> {
    let mut parsed: CloudVmChannelsResponse = serde_json::from_str(raw)
        .map_err(|e| CloudVmError::Other(format!("Invalid Cloud VM channels response: {e}")))?;
    for ch in &mut parsed.channels {
        if let Some(err) = ch.last_error.as_mut() {
            *err = sanitize_cloud_vm_output(err);
        }
    }
    Ok(parsed)
}

pub fn parse_channel_state(raw: &str) -> Result<ChannelState, CloudVmError> {
    let mut parsed: ChannelState = serde_json::from_str(raw)
        .map_err(|e| CloudVmError::Other(format!("Invalid channel state JSON response: {e}")))?;
    if let Some(err) = parsed.last_error.as_mut() {
        *err = sanitize_cloud_vm_output(err);
    }
    Ok(parsed)
}

pub fn fetch_cloud_vm_channels_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudVmChannelsResponse, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for Cloud VM channels: {bot_id}"
        )));
    }
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/channels",
        gateway_base(gateway_url)
    );
    let headers =
        build_cloud_gateway_headers("GET", &url, &[], auth, false).map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "GET",
            url,
            headers,
            body: None,
            timeout_secs: 20,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_cloud_vm_channels_response(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn fetch_cloud_vm_channels(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
) -> Result<CloudVmChannelsResponse, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    fetch_cloud_vm_channels_with_transport(gateway_url, auth, bot_id, &transport)
}

pub fn start_cloud_vm_channel_pair_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    channel: &str,
    payload: &StartChannelPairPayload,
    transport: &dyn CloudHttpTransport,
) -> Result<ChannelState, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for channel pairing: {bot_id}"
        )));
    }
    let norm_channel = channel.trim().to_ascii_lowercase();
    if !valid_pairing_channel(&norm_channel) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Unsupported pairing channel: {channel}"
        )));
    }
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/channels/{norm_channel}/pair",
        gateway_base(gateway_url)
    );
    let body = serde_json::to_vec(payload).map_err(|e| {
        CloudVmError::Other(format!("Failed serializing channel pair request: {e}"))
    })?;
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)
        .map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "POST",
            url,
            headers,
            body: Some(body),
            timeout_secs: 25,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_channel_state(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn start_cloud_vm_channel_pair(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    channel: &str,
    payload: &StartChannelPairPayload,
) -> Result<ChannelState, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    start_cloud_vm_channel_pair_with_transport(
        gateway_url,
        auth,
        bot_id,
        channel,
        payload,
        &transport,
    )
}

pub fn send_cloud_vm_channel_action_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    channel: &str,
    payload: &ChannelActionPayload,
    transport: &dyn CloudHttpTransport,
) -> Result<ChannelState, CloudVmError> {
    if !valid_cloud_bot_id(bot_id) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Invalid Bot ID for channel action: {bot_id}"
        )));
    }
    let norm_channel = channel.trim().to_ascii_lowercase();
    if !valid_pairing_channel(&norm_channel) {
        return Err(CloudVmError::InvalidRequest(format!(
            "Unsupported pairing channel: {channel}"
        )));
    }
    let url = format!(
        "{}{CLOUD_VMS_PATH}/{bot_id}/channels/{norm_channel}/action",
        gateway_base(gateway_url)
    );
    let body = serde_json::to_vec(payload).map_err(|e| {
        CloudVmError::Other(format!("Failed serializing channel action request: {e}"))
    })?;
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)
        .map_err(CloudVmError::Other)?;
    let resp = transport
        .send(&CloudHttpRequest {
            method: "POST",
            url,
            headers,
            body: Some(body),
            timeout_secs: 20,
        })
        .map_err(CloudVmError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_channel_state(&resp.body)
    } else {
        Err(parse_cloud_vm_error(resp.status, &resp.body))
    }
}

pub fn send_cloud_vm_channel_action(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    bot_id: &str,
    channel: &str,
    payload: &ChannelActionPayload,
) -> Result<ChannelState, CloudVmError> {
    let transport = ReqwestCloudTransport::new().map_err(CloudVmError::Other)?;
    send_cloud_vm_channel_action_with_transport(
        gateway_url,
        auth,
        bot_id,
        channel,
        payload,
        &transport,
    )
}

/// Encodes `data` into a sharp black-on-white RGBA QR bitmap with a standard 4-module quiet zone.
pub fn render_qr_to_rgba(data: &str, module_px: u32) -> Result<image::RgbaImage, String> {
    let trimmed = data.trim();
    if trimmed.is_empty() {
        return Err("QR payload must not be empty.".to_string());
    }
    let scale = module_px.clamp(2, 16);
    let code = qrcode::QrCode::new(trimmed.as_bytes())
        .map_err(|e| format!("Failed encoding QR code: {e}"))?;
    let modules = code.width() as u32;
    let quiet: u32 = 4;
    let total_modules = modules + quiet * 2;
    let img_px = total_modules * scale;
    let mut img =
        image::RgbaImage::from_pixel(img_px, img_px, image::Rgba([0xFF, 0xFF, 0xFF, 0xFF]));
    let dark = image::Rgba([0x0A, 0x0A, 0x0A, 0xFF]);
    for my in 0..modules {
        for mx in 0..modules {
            if code[(mx as usize, my as usize)] == qrcode::Color::Dark {
                let x0 = (mx + quiet) * scale;
                let y0 = (my + quiet) * scale;
                for dy in 0..scale {
                    for dx in 0..scale {
                        img.put_pixel(x0 + dx, y0 + dy, dark);
                    }
                }
            }
        }
    }
    Ok(img)
}

/// Renders a scannable QR code directly into a GPU-ready BGRA [`gpui::RenderImage`].
pub fn render_qr_to_image(data: &str, module_px: u32) -> Result<Arc<gpui::RenderImage>, String> {
    let mut rgba = render_qr_to_rgba(data, module_px)?;
    for px in rgba.pixels_mut() {
        px.0.swap(0, 2);
    }
    Ok(Arc::new(gpui::RenderImage::new(vec![image::Frame::new(
        rgba,
    )])))
}

/// Decodes a base64 JPEG/PNG screenshot from `/v1/cloud-vms/{bot_id}/screen` into a GPU-ready
/// BGRA [`gpui::RenderImage`] for synchronous, flicker-free frame swaps.
pub fn decode_screen_base64_to_render_image(
    image_b64: &str,
) -> Result<Arc<gpui::RenderImage>, String> {
    let trimmed = image_b64.trim();
    if trimmed.is_empty() {
        return Err("Empty microVM screen image payload.".into());
    }
    let payload = trimmed
        .split_once(";base64,")
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    let bytes = B64
        .decode(payload)
        .map_err(|e| format!("Invalid base64 screen frame: {e}"))?;
    let mut rgba = image::load_from_memory(&bytes)
        .map_err(|e| format!("Failed decoding microVM screen frame: {e}"))?
        .into_rgba8();
    // GPUI RenderImage expects BGRA pixel order (gpui-0.2.2/src/assets.rs).
    for px in rgba.pixels_mut() {
        px.0.swap(0, 2);
    }
    Ok(Arc::new(gpui::RenderImage::new(vec![image::Frame::new(
        rgba,
    )])))
}

/// Normalizes a typed URL bar string into a navigable `https://` URL.
pub fn normalize_browser_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("about:")
    {
        Some(trimmed.to_string())
    } else {
        Some(format!("https://{trimmed}"))
    }
}

/// Maps a GPUI keydown stroke while `Take over` is active into a microVM `/input` action,
/// emitting only keys strictly accepted by the gateway's `ALLOWED_INPUT_KEYS` allowlist.
pub fn map_gpui_key_to_vm_input(
    key: &str,
    key_char: Option<&str>,
    ctrl: bool,
    platform: bool,
) -> Option<CloudVmInputPayload> {
    if ctrl || platform {
        let lower = key.to_ascii_lowercase();
        if matches!(lower.as_str(), "c" | "l" | "r" | "a" | "v") {
            return Some(CloudVmInputPayload::press_key(format!("ctrl+{lower}")));
        }
        return None;
    }
    match key.to_ascii_lowercase().as_str() {
        "enter" | "return" => Some(CloudVmInputPayload::press_key("Return")),
        "backspace" => Some(CloudVmInputPayload::press_key("BackSpace")),
        "escape" => Some(CloudVmInputPayload::press_key("Escape")),
        "tab" => Some(CloudVmInputPayload::press_key("Tab")),
        "up" => Some(CloudVmInputPayload::press_key("Up")),
        "down" => Some(CloudVmInputPayload::press_key("Down")),
        "left" => Some(CloudVmInputPayload::press_key("Left")),
        "right" => Some(CloudVmInputPayload::press_key("Right")),
        "home" => Some(CloudVmInputPayload::press_key("Home")),
        "end" => Some(CloudVmInputPayload::press_key("End")),
        "pageup" => Some(CloudVmInputPayload::press_key("Page_Up")),
        "pagedown" => Some(CloudVmInputPayload::press_key("Page_Down")),
        "f5" => Some(CloudVmInputPayload::press_key("F5")),
        "space" => Some(CloudVmInputPayload::press_key("space")),
        _ => {
            let text = key_char?;
            let printable: String = text.chars().filter(|c| !c.is_control()).collect();
            if printable.is_empty() {
                None
            } else {
                Some(CloudVmInputPayload::type_text(printable))
            }
        }
    }
}

/// Returns the parent directory path within `/workspace` (clamped at `/workspace` to match gateway rules).
pub fn parent_vm_path(path: &str) -> String {
    let trimmed = path.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "/" || trimmed == "/workspace" {
        return "/workspace".to_string();
    }
    match trimmed.rfind('/') {
        Some(0) | None => "/workspace".to_string(),
        Some(idx) => {
            let candidate = &trimmed[..idx];
            if candidate.starts_with("/workspace") {
                candidate.to_string()
            } else {
                "/workspace".to_string()
            }
        }
    }
}

/// Joins a microVM directory path and child entry name cleanly.
pub fn join_vm_path(base: &str, name: &str) -> String {
    let clean_name = name.trim().trim_matches('/');
    let clean_base = base.trim().trim_end_matches('/');
    if clean_name.is_empty() {
        return if clean_base.is_empty() {
            "/".to_string()
        } else {
            clean_base.to_string()
        };
    }
    if clean_base.is_empty() || clean_base == "/" {
        format!("/{clean_name}")
    } else {
        format!("{clean_base}/{clean_name}")
    }
}

/// Formats byte counts cleanly for the Cloud microVM Files browser.
pub fn format_vm_file_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[derive(Debug, Deserialize)]
struct CloudExecDirectivePayload {
    command: String,
}

/// Extracts structured `[CLOUD_EXEC: {"command": "..."}]` tool directives emitted by a Cloud
/// microVM Bot so the ACP bridge can map them to `/v1/cloud-vms/:bot_id/exec` tool calls.
pub fn parse_cloud_vm_exec_directives(text: &str) -> Vec<String> {
    let marker = "[CLOUD_EXEC:";
    let mut commands = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel) = text[cursor..].find(marker) {
        let start = cursor + rel + marker.len();
        let rest = &text[start..];
        let mut depth = 0i32;
        let mut in_string = false;
        let mut escaped = false;
        let mut json_start = None;
        let mut end_offset = None;
        for (idx, ch) in rest.char_indices() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }
            match ch {
                '"' => in_string = true,
                '{' => {
                    if json_start.is_none() {
                        json_start = Some(idx);
                    }
                    depth += 1;
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 && json_start.is_some() {
                        end_offset = Some(idx + 1);
                        break;
                    }
                }
                ']' if depth == 0 => break,
                _ => {}
            }
        }
        if let (Some(js), Some(je)) = (json_start, end_offset) {
            let slice = &rest[js..je];
            if let Ok(parsed) = serde_json::from_str::<CloudExecDirectivePayload>(slice) {
                let clean = parsed.command.trim();
                if !clean.is_empty() {
                    commands.push(clean.to_string());
                }
            }
            cursor = start + je;
        } else {
            cursor = start;
        }
    }
    commands
}

/// Parses an explicit `/vm <command>` or `/exec <command>` user prompt targeting the Bot's
/// isolated Cloud microVM.
pub fn parse_explicit_cloud_vm_slash_command(prompt: &str) -> Option<String> {
    let trimmed = prompt.trim();
    let cmd = trimmed
        .strip_prefix("/vm ")
        .or_else(|| trimmed.strip_prefix("/exec "))?;
    let clean = cmd.trim();
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::Mutex;

    struct RecordedMockTransport {
        responses: Mutex<VecDeque<CloudHttpResponse>>,
        recorded: Mutex<Vec<CloudHttpRequest>>,
    }

    impl RecordedMockTransport {
        fn new(responses: Vec<CloudHttpResponse>) -> Self {
            Self {
                responses: Mutex::new(VecDeque::from(responses)),
                recorded: Mutex::new(Vec::new()),
            }
        }

        fn recorded_requests(&self) -> Vec<CloudHttpRequest> {
            self.recorded.lock().unwrap().clone()
        }
    }

    impl CloudHttpTransport for RecordedMockTransport {
        fn send(&self, req: &CloudHttpRequest) -> Result<CloudHttpResponse, String> {
            self.recorded.lock().unwrap().push(req.clone());
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .ok_or_else(|| "Unexpected extra request in RecordedMockTransport".to_string())
        }
    }

    fn cookie_auth() -> CloudGatewayAuth {
        CloudGatewayAuth {
            session_cookie: Some("eigna_session=test-cookie".into()),
            api_key: None,
            delegation_token: None,
        }
    }

    const RECORDED_LIST_JSON: &str = r#"{
        "object": "list",
        "data": [{
            "vm_id": "vm-0196f8c0-1111-7000-8000-000000000001",
            "bot_id": "cw-forged-1",
            "region": "eu",
            "runtime": "isolated_microvm",
            "power_state": "awake",
            "idle_auto_pause_secs": 300,
            "last_activity_at": "2026-12-07T03:15:00Z",
            "created_at": "2026-12-07T03:10:00Z",
            "updated_at": "2026-12-07T03:15:00Z"
        }]
    }"#;

    const RECORDED_VM_AWAKE_JSON: &str = r#"{
        "vm_id": "vm-0196f8c0-1111-7000-8000-000000000001",
        "bot_id": "cw-forged-1",
        "region": "eu",
        "runtime": "isolated_microvm",
        "power_state": "awake",
        "idle_auto_pause_secs": 300,
        "last_activity_at": "2026-12-07T03:15:00Z",
        "created_at": "2026-12-07T03:10:00Z",
        "updated_at": "2026-12-07T03:15:00Z"
    }"#;

    const RECORDED_VM_SLEEPING_JSON: &str = r#"{
        "vm_id": "vm-0196f8c0-1111-7000-8000-000000000001",
        "bot_id": "cw-forged-1",
        "region": "eu",
        "runtime": "isolated_microvm",
        "power_state": "sleeping",
        "idle_auto_pause_secs": 300,
        "last_activity_at": "2026-12-07T03:16:00Z",
        "created_at": "2026-12-07T03:10:00Z",
        "updated_at": "2026-12-07T03:16:00Z"
    }"#;

    const RECORDED_EXEC_JSON: &str = r#"{
        "exit_code": 0,
        "stdout": "Linux eigna-vm-01 6.12.41 #1 SMP x86_64 GNU/Linux\nuid=0(root) gid=0(root)\neigna-vm-01\n/workspace\n",
        "stderr": "",
        "duration_ms": 142
    }"#;

    const RECORDED_DELETE_JSON: &str = r#"{
        "deleted": true,
        "bot_id": "cw-forged-1",
        "vm_id": "vm-0196f8c0-1111-7000-8000-000000000001"
    }"#;

    #[test]
    fn parses_recorded_cloud_vm_lifecycle_responses_and_sends_exact_contract() {
        let transport = RecordedMockTransport::new(vec![
            CloudHttpResponse {
                status: 201,
                body: RECORDED_VM_AWAKE_JSON.into(),
            },
            CloudHttpResponse {
                status: 200,
                body: RECORDED_LIST_JSON.into(),
            },
            CloudHttpResponse {
                status: 200,
                body: RECORDED_VM_AWAKE_JSON.into(),
            },
            CloudHttpResponse {
                status: 200,
                body: RECORDED_EXEC_JSON.into(),
            },
            CloudHttpResponse {
                status: 200,
                body: RECORDED_VM_SLEEPING_JSON.into(),
            },
            CloudHttpResponse {
                status: 200,
                body: RECORDED_DELETE_JSON.into(),
            },
        ]);

        let auth = cookie_auth();
        let created = provision_cloud_vm_with_transport(
            "https://api.eigna.ai",
            &auth,
            &CreateCloudVmPayload {
                bot_id: "cw-forged-1".into(),
                bot_name: Some("Video maker".into()),
                idle_auto_pause_secs: None,
                model_kind: Some("media".into()),
                model_id: Some("roman-video-v2".into()),
            },
            &transport,
        )
        .unwrap();
        assert_eq!(created.power_state, CloudVmRemotePowerState::Awake);
        assert_eq!(created.public_region_badge(), "EU");

        let listed =
            list_cloud_vms_with_transport("https://api.eigna.ai", &auth, &transport).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].bot_id, "cw-forged-1");

        let woke =
            wake_cloud_vm_with_transport("https://api.eigna.ai", &auth, "cw-forged-1", &transport)
                .unwrap();
        assert_eq!(
            woke.power_state.to_local_power_state(),
            CloudVmPowerState::Awake
        );

        let exec_res = exec_cloud_vm_with_transport(
            "https://api.eigna.ai",
            &auth,
            "cw-forged-1",
            DEFAULT_CLOUD_VM_TEST_CMD,
            Some(15),
            &transport,
        )
        .unwrap();
        assert_eq!(exec_res.exit_code, 0);
        assert_eq!(exec_res.duration_ms, 142);
        let formatted = format_cloud_vm_exec_output(&exec_res);
        assert!(formatted.contains("Linux eigna-vm-01"));
        assert!(formatted.contains("142 ms"));

        let paused =
            pause_cloud_vm_with_transport("https://api.eigna.ai", &auth, "cw-forged-1", &transport)
                .unwrap();
        assert_eq!(
            paused.power_state.to_local_power_state(),
            CloudVmPowerState::Sleeping
        );

        let deleted = delete_cloud_vm_with_transport(
            "https://api.eigna.ai",
            &auth,
            "cw-forged-1",
            &transport,
        )
        .unwrap();
        assert!(deleted.deleted);

        let reqs = transport.recorded_requests();
        assert_eq!(reqs.len(), 6);
        assert_eq!(reqs[0].url, "https://api.eigna.ai/v1/cloud-vms");
        assert!(reqs[0]
            .headers
            .iter()
            .any(|(k, v)| k == "Cookie" && v == "eigna_session=test-cookie"));
        let create_body: serde_json::Value =
            serde_json::from_slice(reqs[0].body.as_ref().unwrap()).unwrap();
        assert_eq!(create_body["model_kind"], "media");
        assert_eq!(create_body["model_id"], "roman-video-v2");
        assert_eq!(
            reqs[2].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-forged-1/wake"
        );
        assert_eq!(
            reqs[3].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-forged-1/exec"
        );
        assert_eq!(
            reqs[4].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-forged-1/pause"
        );
        assert_eq!(reqs[5].url, "https://api.eigna.ai/v1/cloud-vms/cw-forged-1");
        assert_eq!(reqs[5].method, "DELETE");
    }

    #[test]
    fn maps_402_403_and_503_recorded_gateway_errors_fail_closed() {
        let err_402 = parse_cloud_vm_error(
            402,
            r#"{"error":{"code":"cloud_plan_required","message":"cloud_plan_required","type":"gateway_error"}}"#,
        );
        assert_eq!(err_402, CloudVmError::PlanRequired);

        let err_403 = parse_cloud_vm_error(
            403,
            r#"{"error":{"code":"cloud_vm_forbidden_for_model_kind","message":"Cybersecurity models cannot run inside internet-connected Eigna Cloud microVMs; run locally on a dedicated machine instead.","type":"gateway_error"}}"#,
        );
        assert_eq!(
            err_403,
            CloudVmError::ForbiddenModelKind(CYBERSECURITY_CLOUD_BLOCKED_MSG.to_string())
        );

        let err_503 = parse_cloud_vm_error(
            503,
            r#"{"error":{"code":"cloud_vm_host_unconfigured","message":"cloud_vm_host_unconfigured","type":"gateway_error"}}"#,
        );
        assert_eq!(err_503, CloudVmError::HostUnconfigured);
        assert!(err_503.to_string().contains("Eigna Cloud microVM"));
    }

    #[test]
    fn blocks_cybersecurity_models_fail_closed_while_allowing_defensive_security_and_media() {
        assert!(is_forbidden_cloud_vm_model(Some("cybersecurity"), None));
        assert!(is_forbidden_cloud_vm_model(Some("CyberSecurity"), None));
        assert!(is_forbidden_cloud_vm_model(
            Some("offensive_cybersecurity"),
            None
        ));
        assert!(is_forbidden_cloud_vm_model(
            None,
            Some("eigna-cybersecurity-v1")
        ));

        for allowed in ["security", "media", "coding", "general", "business"] {
            assert!(
                !is_forbidden_cloud_vm_model(Some(allowed), Some(&format!("eigna-{allowed}-v1"))),
                "kind {allowed} must remain admitted"
            );
        }

        // Provision helper fails closed before any HTTP request is even sent!
        let transport = RecordedMockTransport::new(vec![]);
        let res = provision_cloud_vm_with_transport(
            "https://api.eigna.ai",
            &cookie_auth(),
            &CreateCloudVmPayload {
                bot_id: "cw-red-1".into(),
                bot_name: Some("Red Team".into()),
                idle_auto_pause_secs: None,
                model_kind: Some("cybersecurity".into()),
                model_id: Some("eigna-cybersecurity-v1".into()),
            },
            &transport,
        );
        assert!(matches!(res, Err(CloudVmError::ForbiddenModelKind(_))));
        assert!(transport.recorded_requests().is_empty());
    }

    #[test]
    fn ensure_awake_and_exec_wakes_sleeping_vm_and_blocks_cybersecurity_fail_closed() {
        let transport = RecordedMockTransport::new(vec![
            CloudHttpResponse {
                status: 200,
                body: RECORDED_VM_SLEEPING_JSON.into(),
            },
            CloudHttpResponse {
                status: 200,
                body: RECORDED_VM_AWAKE_JSON.into(),
            },
            CloudHttpResponse {
                status: 200,
                body: RECORDED_EXEC_JSON.into(),
            },
        ]);

        let out = ensure_awake_and_exec_cloud_vm_with_transport(
            "https://api.eigna.ai",
            &cookie_auth(),
            &CreateCloudVmPayload {
                bot_id: "cw-forged-1".into(),
                bot_name: Some("Cloud Coder".into()),
                idle_auto_pause_secs: None,
                model_kind: Some("coding".into()),
                model_id: Some("eigna-coding-v1".into()),
            },
            &["sh", "-c", "ls -la /workspace"],
            Some(15),
            &transport,
        )
        .unwrap();
        assert!(out.woke_vm);
        assert_eq!(out.vm.power_state, CloudVmRemotePowerState::Awake);
        assert_eq!(out.exec.exit_code, 0);
        let reqs = transport.recorded_requests();
        assert_eq!(reqs.len(), 3);
        assert_eq!(reqs[0].url, "https://api.eigna.ai/v1/cloud-vms");
        assert_eq!(
            reqs[1].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-forged-1/wake"
        );
        assert_eq!(
            reqs[2].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-forged-1/exec"
        );

        // Cybersecurity fails closed with zero HTTP calls.
        let blocked_transport = RecordedMockTransport::new(vec![]);
        let blocked = ensure_awake_and_exec_cloud_vm_with_transport(
            "https://api.eigna.ai",
            &cookie_auth(),
            &CreateCloudVmPayload {
                bot_id: "cw-red-1".into(),
                bot_name: Some("Red Team".into()),
                idle_auto_pause_secs: None,
                model_kind: Some("cybersecurity".into()),
                model_id: Some("eigna-cybersecurity-v1".into()),
            },
            &["sh", "-c", "id"],
            Some(15),
            &blocked_transport,
        );
        assert_eq!(
            blocked,
            Err(CloudVmError::ForbiddenModelKind(
                CYBERSECURITY_CLOUD_BLOCKED_MSG.to_string()
            ))
        );
        assert!(blocked_transport.recorded_requests().is_empty());

        let parsed = parse_cloud_vm_exec_directives(
            r#"Checking workspace now. [CLOUD_EXEC: {"command": "cargo test --quiet"}] Done."#,
        );
        assert_eq!(parsed, vec!["cargo test --quiet"]);
        assert_eq!(
            parse_explicit_cloud_vm_slash_command("/vm uname -a").as_deref(),
            Some("uname -a")
        );
        assert_eq!(
            parse_explicit_cloud_vm_slash_command("/exec ls -la /workspace").as_deref(),
            Some("ls -la /workspace")
        );
        assert!(parse_explicit_cloud_vm_slash_command("hello world").is_none());
    }

    #[test]
    fn live_screen_input_terminal_and_files_endpoints_work_offline_and_sanitize_providers() {
        // Generate a real 2x2 PNG in memory to verify full base64 -> BGRA RenderImage decoding.
        let mut png_bytes: Vec<u8> = Vec::new();
        let img_buf = image::RgbaImage::from_pixel(2, 2, image::Rgba([0x5E, 0xA8, 0xFF, 0xFF]));
        img_buf
            .write_to(
                &mut std::io::Cursor::new(&mut png_bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        let img_b64 = B64.encode(&png_bytes);

        let screen_json = serde_json::json!({
            "image_b64": img_b64,
            "width": 1280,
            "height": 720,
            "url": "https://eigna.ai",
            "title": "Eigna Workspace (6.12.47-fly)",
            "has_browser": true,
            "has_terminal": true,
            "cwd": "/workspace",
            "vm": {
                "vm_id": "vm_live_1",
                "bot_id": "cw-cloud-1",
                "region": "eu",
                "runtime": "eigna-microvm",
                "power_state": "awake",
                "idle_auto_pause_secs": 300,
                "last_activity_at": "2026-12-07T15:00:00Z",
                "created_at": "2026-12-07T14:55:00Z",
                "updated_at": "2026-12-07T15:00:00Z"
            }
        })
        .to_string();

        let input_json = serde_json::json!({
            "image_b64": img_b64,
            "width": 1280,
            "height": 720,
            "url": "https://docs.eigna.ai",
            "title": "Eigna Docs",
            "has_browser": true,
            "has_terminal": false,
            "cwd": "/workspace"
        })
        .to_string();

        let term_json = serde_json::json!({
            "stdout": "Linux vm-1 6.12.47-fly #1 SMP\n",
            "stderr": "",
            "exit_code": 0,
            "cwd": "/workspace/app",
            "duration_ms": 48
        })
        .to_string();

        let files_json = serde_json::json!({
            "path": "/workspace/src",
            "entries": [
                { "name": "main.rs", "is_dir": false, "size": 2048 },
                { "name": "nested", "is_dir": true, "size": 0 }
            ]
        })
        .to_string();

        let transport = RecordedMockTransport::new(vec![
            CloudHttpResponse {
                status: 200,
                body: screen_json,
            },
            CloudHttpResponse {
                status: 200,
                body: input_json,
            },
            CloudHttpResponse {
                status: 200,
                body: term_json,
            },
            CloudHttpResponse {
                status: 200,
                body: files_json,
            },
        ]);

        let screen = fetch_cloud_vm_screen_with_transport(
            "https://api.eigna.ai",
            &cookie_auth(),
            "cw-cloud-1",
            &transport,
        )
        .unwrap();
        assert_eq!(screen.width, 1280);
        assert_eq!(screen.height, 720);
        assert_eq!(screen.url, "https://eigna.ai");
        assert!(!screen.title.contains("-fly"));
        assert!(screen.title.contains("-eigna"));
        assert!(screen.has_browser);
        let decoded = decode_screen_base64_to_render_image(&screen.image_b64).unwrap();
        assert_eq!(
            decoded.size(0),
            gpui::size(gpui::DevicePixels(2), gpui::DevicePixels(2))
        );

        let after_nav = send_cloud_vm_input_with_transport(
            "https://api.eigna.ai",
            &cookie_auth(),
            "cw-cloud-1",
            &CloudVmInputPayload::navigate("https://docs.eigna.ai"),
            &transport,
        )
        .unwrap();
        assert_eq!(after_nav.url, "https://docs.eigna.ai");

        let term = run_cloud_vm_terminal_with_transport(
            "https://api.eigna.ai",
            &cookie_auth(),
            "cw-cloud-1",
            "uname -a",
            Some(15),
            &transport,
        )
        .unwrap();
        assert_eq!(term.exit_code, 0);
        assert_eq!(term.cwd, "/workspace/app");
        assert!(!term.stdout.contains("-fly"));
        assert!(term.stdout.contains("-eigna"));

        let files = list_cloud_vm_files_with_transport(
            "https://api.eigna.ai",
            &cookie_auth(),
            "cw-cloud-1",
            Some("/workspace/src"),
            &transport,
        )
        .unwrap();
        assert_eq!(files.path, "/workspace/src");
        assert_eq!(files.entries.len(), 2);
        assert_eq!(files.entries[0].name, "main.rs");
        assert!(files.entries[1].is_dir);

        let reqs = transport.recorded_requests();
        assert_eq!(reqs.len(), 4);
        assert_eq!(
            reqs[0].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-cloud-1/screen"
        );
        assert_eq!(
            reqs[1].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-cloud-1/input"
        );
        assert_eq!(
            reqs[2].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-cloud-1/terminal"
        );
        assert_eq!(
            reqs[3].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-cloud-1/files?path=/workspace/src"
        );
    }

    #[test]
    fn screen_pointer_scaling_key_mapping_and_path_helpers_behave_cleanly() {
        assert_eq!(
            scale_screen_pointer(180.0, 100.0, 360.0, 200.0, 1280, 720),
            Some((640, 360))
        );
        assert_eq!(
            scale_screen_pointer(-5.0, 300.0, 360.0, 200.0, 1280, 720),
            Some((0, 719))
        );
        assert_eq!(
            scale_screen_pointer(10.0, 10.0, 0.0, 200.0, 1280, 720),
            None
        );

        // Letterbox-aware ObjectFit::Contain pointer mapping:
        // 1. Exact aspect match (16:9 in 640x360)
        assert_eq!(
            scale_screen_pointer_contain(320.0, 180.0, 640.0, 360.0, 1280, 720),
            Some((640, 360))
        );
        // 2. Wide pillarboxed container (1200x600 hosting 1280x800 -> image drawn at x=[120..1080], y=[0..600])
        assert_eq!(
            contain_fit_rect(1200.0, 600.0, 1280, 800),
            Some((120.0, 0.0, 960.0, 600.0))
        );
        assert_eq!(
            scale_screen_pointer_contain(600.0, 300.0, 1200.0, 600.0, 1280, 800),
            Some((640, 400))
        );
        assert_eq!(
            scale_screen_pointer_contain(120.0, 0.0, 1200.0, 600.0, 1280, 800),
            Some((0, 0))
        );
        assert_eq!(
            scale_screen_pointer_contain(1080.0, 600.0, 1200.0, 600.0, 1280, 800),
            Some((1279, 799))
        );
        // Dead pillarbox bars outside the image must not fire clicks into the VM.
        assert_eq!(
            scale_screen_pointer_contain(40.0, 300.0, 1200.0, 600.0, 1280, 800),
            None
        );
        assert_eq!(
            scale_screen_pointer_contain(1150.0, 300.0, 1200.0, 600.0, 1280, 800),
            None
        );
        // 3. Tall letterboxed container (640x600 hosting 1280x720 -> image drawn at x=[0..640], y=[120..480])
        assert_eq!(
            contain_fit_rect(640.0, 600.0, 1280, 720),
            Some((0.0, 120.0, 640.0, 360.0))
        );
        assert_eq!(
            scale_screen_pointer_contain(320.0, 300.0, 640.0, 600.0, 1280, 720),
            Some((640, 360))
        );
        assert_eq!(
            scale_screen_pointer_contain(0.0, 120.0, 640.0, 600.0, 1280, 720),
            Some((0, 0))
        );
        assert_eq!(
            scale_screen_pointer_contain(640.0, 480.0, 640.0, 600.0, 1280, 720),
            Some((1279, 719))
        );
        assert_eq!(
            scale_screen_pointer_contain(320.0, 40.0, 640.0, 600.0, 1280, 720),
            None
        );
        assert_eq!(
            scale_screen_pointer_contain(320.0, 560.0, 640.0, 600.0, 1280, 720),
            None
        );
        assert_eq!(
            scale_screen_pointer_contain(10.0, 10.0, 0.0, 600.0, 1280, 720),
            None
        );

        assert_eq!(
            normalize_browser_url("eigna.ai/docs").as_deref(),
            Some("https://eigna.ai/docs")
        );
        assert_eq!(
            normalize_browser_url("https://api.eigna.ai").as_deref(),
            Some("https://api.eigna.ai")
        );
        assert_eq!(normalize_browser_url("   "), None);

        assert_eq!(
            map_gpui_key_to_vm_input("enter", None, false, false),
            Some(CloudVmInputPayload::press_key("Return"))
        );
        assert_eq!(
            map_gpui_key_to_vm_input("backspace", None, false, false),
            Some(CloudVmInputPayload::press_key("BackSpace"))
        );
        assert_eq!(
            map_gpui_key_to_vm_input("a", Some("a"), false, false),
            Some(CloudVmInputPayload::type_text("a"))
        );

        assert_eq!(parent_vm_path("/workspace/src/views"), "/workspace/src");
        assert_eq!(parent_vm_path("/workspace"), "/workspace");
        assert_eq!(parent_vm_path("/"), "/workspace");
        assert_eq!(CloudVmInputPayload::click(100, 200, false).button, Some(1));
        assert_eq!(CloudVmInputPayload::click(100, 200, true).button, None);
        assert_eq!(
            CloudVmInputPayload::scroll(100, 200, 500).delta_y,
            Some(100)
        );
        assert_eq!(join_vm_path("/workspace", "src"), "/workspace/src");
        assert_eq!(join_vm_path("/", "workspace"), "/workspace");
        assert_eq!(format_vm_file_size(512), "512 B");
        assert_eq!(format_vm_file_size(2048), "2.0 KB");
        assert_eq!(format_vm_file_size(3 * 1024 * 1024), "3.0 MB");

        let sanitized = format_cloud_vm_exec_output(&ExecCloudVmResult {
            exit_code: 0,
            stdout: "Linux 6.12.47-fly on fly.io".into(),
            stderr: String::new(),
            duration_ms: 12,
        });
        assert!(!sanitized.contains("-fly"));
        assert!(!sanitized.contains("fly.io"));
    }

    #[test]
    fn delete_cloud_vm_if_exists_destroys_vm_and_treats_404_as_already_clean() {
        let auth = CloudGatewayAuth {
            session_cookie: Some("__Host-eigna=live-cookie".into()),
            api_key: Some("eigna_stale_key".into()),
            delegation_token: None,
        };
        let transport = RecordedMockTransport::new(vec![
            CloudHttpResponse {
                status: 200,
                body: r#"{"bot_id":"cw-forged-video","vm_id":"vm-video-1","deleted":true}"#.into(),
            },
            CloudHttpResponse {
                status: 404,
                body: r#"{"error":{"code":"not_found","message":"VM not found"}}"#.into(),
            },
        ]);

        let destroyed = delete_cloud_vm_if_exists_with_transport(
            "https://api.eigna.ai",
            &auth,
            "cw-forged-video",
            &transport,
        )
        .unwrap();
        assert_eq!(
            destroyed,
            Some(DeleteCloudVmResult {
                bot_id: "cw-forged-video".into(),
                vm_id: "vm-video-1".into(),
                deleted: true,
            })
        );

        let already_clean = delete_cloud_vm_if_exists_with_transport(
            "https://api.eigna.ai",
            &auth,
            "cw-forged-local",
            &transport,
        )
        .unwrap();
        assert_eq!(already_clean, None);

        let reqs = transport.recorded.lock().unwrap();
        assert_eq!(reqs.len(), 2);
        assert_eq!(reqs[0].method, "DELETE");
        assert_eq!(
            reqs[0].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-forged-video"
        );
        assert!(reqs[0]
            .headers
            .iter()
            .any(|(k, v)| k == "Cookie" && v == "__Host-eigna=live-cookie"));
        assert_eq!(reqs[1].method, "DELETE");
        assert_eq!(
            reqs[1].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-forged-local"
        );
    }

    #[test]
    fn generate_bot_avatar_clear_cloud_vm_files_and_sync_cloud_vm_vault_match_gateway_contracts() {
        let auth = CloudGatewayAuth {
            session_cookie: Some("__Host-eigna=live-cookie".into()),
            api_key: None,
            delegation_token: None,
        };
        let transport = RecordedMockTransport::new(vec![
            CloudHttpResponse {
                status: 200,
                body: r#"{"image_b64":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==","mime_type":"image/png"}"#.into(),
            },
            CloudHttpResponse {
                status: 200,
                body: r#"{"cleared":true,"bot_id":"cw-cloud-1","deleted_count":5}"#.into(),
            },
            CloudHttpResponse {
                status: 200,
                body: r#"{"synced":true,"count":2}"#.into(),
            },
        ]);

        // 1. POST /v1/bots/avatar
        assert!(generate_bot_avatar_with_transport(
            "https://api.eigna.ai",
            &auth,
            "   ",
            &transport,
        )
        .is_err());
        let avatar = generate_bot_avatar_with_transport(
            "https://api.eigna.ai",
            &auth,
            "minimalist graphite fox robot",
            &transport,
        )
        .unwrap();
        assert_eq!(avatar.mime_type, "image/png");
        assert!(avatar.image_b64.starts_with("iVBORw0K"));

        // 2. DELETE /v1/cloud-vms/{bot_id}/files
        let cleared = clear_cloud_vm_files_with_transport(
            "https://api.eigna.ai",
            &auth,
            "cw-cloud-1",
            &transport,
        )
        .unwrap();
        assert!(cleared.cleared);
        assert_eq!(cleared.deleted_count, 5);

        // 3. PUT /v1/cloud-vms/{bot_id}/vault
        let mut secrets = BTreeMap::new();
        secrets.insert("STRIPE_API_KEY".into(), "sk_live_mock_123".into());
        secrets.insert("GITHUB_TOKEN".into(), "ghp_mock_456".into());
        let synced = sync_cloud_vm_vault_with_transport(
            "https://api.eigna.ai",
            &auth,
            "cw-cloud-1",
            &secrets,
            &transport,
        )
        .unwrap();
        assert!(synced.synced);
        assert_eq!(synced.count, 2);

        let reqs = transport.recorded.lock().unwrap();
        assert_eq!(reqs.len(), 3);
        assert_eq!(reqs[0].method, "POST");
        assert_eq!(reqs[0].url, "https://api.eigna.ai/v1/bots/avatar");
        let avatar_body: serde_json::Value =
            serde_json::from_slice(reqs[0].body.as_deref().unwrap()).unwrap();
        assert_eq!(avatar_body["prompt"], "minimalist graphite fox robot");

        assert_eq!(reqs[1].method, "DELETE");
        assert_eq!(
            reqs[1].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-cloud-1/files"
        );

        assert_eq!(reqs[2].method, "PUT");
        assert_eq!(
            reqs[2].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-cloud-1/vault"
        );
        let vault_body: serde_json::Value =
            serde_json::from_slice(reqs[2].body.as_deref().unwrap()).unwrap();
        assert_eq!(vault_body["secrets"]["STRIPE_API_KEY"], "sk_live_mock_123");
        assert_eq!(vault_body["secrets"]["GITHUB_TOKEN"], "ghp_mock_456");
    }

    #[test]
    fn right_click_payload_and_screen_frame_sequence_guard_prevent_poll_races() {
        let rc = CloudVmInputPayload::right_click(420, 180);
        let serialized: serde_json::Value = serde_json::to_value(&rc).unwrap();
        assert_eq!(serialized["action"], "click");
        assert_eq!(serialized["x"], 420);
        assert_eq!(serialized["y"], 180);
        assert_eq!(serialized["button"], 3);

        // Background poll at seq 0 applies cleanly when idle
        assert!(should_apply_screen_frame(0, 0, 0, 0, false));
        // Background poll started before a click (req_seq=0, current_seq=1) is dropped!
        assert!(!should_apply_screen_frame(1, 0, 1, 0, false));
        assert!(!should_apply_screen_frame(1, 1, 0, 0, false));
        // Input response at seq 1 applies cleanly even while another input is queued
        assert!(should_apply_screen_frame(2, 0, 1, 1, true));
        // Older input response (seq 1) arriving after seq 2 already applied is dropped
        assert!(!should_apply_screen_frame(2, 2, 0, 1, true));
    }

    #[test]
    fn channel_pairing_endpoints_decode_and_serialize_locked_contract() {
        let channels_json = r#"{
            "bot_id": "cw-cloud-1",
            "channels": [
                {
                    "channel": "whatsapp",
                    "status": "awaiting_scan",
                    "qr": "2@EignaTestQRPayload1234567890,pubkey,1",
                    "qr_version": 3,
                    "linked_identity": null,
                    "dm_policy": "pairing",
                    "allow_from": ["+34600112233"],
                    "pairing_requests": [
                        {
                            "code": "ABC123",
                            "sender_id": "+34612000999",
                            "sender_label": "Elena Navarro",
                            "requested_at": "2026-12-09T02:30:00Z"
                        }
                    ],
                    "last_error": null,
                    "updated_at": "2026-12-09T02:30:00Z"
                }
            ]
        }"#;
        let pair_json = r#"{
            "channel": "signal",
            "status": "awaiting_scan",
            "qr": "sgnl://linkdevice?uuid=test-123&pub_key=abc",
            "qr_version": 1,
            "linked_identity": null,
            "dm_policy": "pairing",
            "allow_from": [],
            "pairing_requests": [],
            "last_error": null,
            "updated_at": "2026-12-09T02:31:00Z"
        }"#;
        let action_json = r#"{
            "channel": "whatsapp",
            "status": "connected",
            "qr": null,
            "qr_version": 3,
            "linked_identity": "+34 600 112 233",
            "dm_policy": "allowlist",
            "allow_from": ["+34600112233", "+34612000999"],
            "pairing_requests": [],
            "last_error": null,
            "updated_at": "2026-12-09T02:32:00Z"
        }"#;

        let transport = RecordedMockTransport::new(vec![
            CloudHttpResponse {
                status: 200,
                body: channels_json.to_string(),
            },
            CloudHttpResponse {
                status: 200,
                body: pair_json.to_string(),
            },
            CloudHttpResponse {
                status: 200,
                body: action_json.to_string(),
            },
        ]);
        let auth = CloudGatewayAuth {
            session_cookie: Some("__Host-eigna=test".into()),
            ..Default::default()
        };

        let fetched = fetch_cloud_vm_channels_with_transport(
            "https://api.eigna.ai",
            &auth,
            "cw-cloud-1",
            &transport,
        )
        .unwrap();
        assert_eq!(fetched.bot_id, "cw-cloud-1");
        assert_eq!(fetched.channels.len(), 1);
        assert_eq!(fetched.channels[0].channel, "whatsapp");
        assert_eq!(fetched.channels[0].status, "awaiting_scan");
        assert_eq!(fetched.channels[0].qr_version, 3);
        assert_eq!(fetched.channels[0].pairing_requests.len(), 1);
        assert_eq!(fetched.channels[0].pairing_requests[0].code, "ABC123");

        let paired = start_cloud_vm_channel_pair_with_transport(
            "https://api.eigna.ai",
            &auth,
            "cw-cloud-1",
            "signal",
            &StartChannelPairPayload {
                force_refresh: true,
                device_name: "Eigna Bots Desktop".into(),
            },
            &transport,
        )
        .unwrap();
        assert_eq!(paired.channel, "signal");
        assert!(paired.qr.as_deref().unwrap().starts_with("sgnl://"));

        let approved = send_cloud_vm_channel_action_with_transport(
            "https://api.eigna.ai",
            &auth,
            "cw-cloud-1",
            "whatsapp",
            &ChannelActionPayload::approve("ABC123"),
            &transport,
        )
        .unwrap();
        assert_eq!(approved.status, "connected");
        assert_eq!(approved.linked_identity.as_deref(), Some("+34 600 112 233"));
        assert_eq!(approved.allow_from.len(), 2);

        // Reject unsupported channel before network
        assert!(start_cloud_vm_channel_pair_with_transport(
            "https://api.eigna.ai",
            &auth,
            "cw-cloud-1",
            "unknown-chat",
            &StartChannelPairPayload {
                force_refresh: false,
                device_name: "Desktop".into(),
            },
            &transport,
        )
        .is_err());

        let reqs = transport.recorded.lock().unwrap();
        assert_eq!(reqs.len(), 3);
        assert_eq!(reqs[0].method, "GET");
        assert_eq!(
            reqs[0].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-cloud-1/channels"
        );
        assert_eq!(reqs[1].method, "POST");
        assert_eq!(
            reqs[1].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-cloud-1/channels/signal/pair"
        );
        let pair_body: serde_json::Value =
            serde_json::from_slice(reqs[1].body.as_deref().unwrap()).unwrap();
        assert_eq!(pair_body["force_refresh"], true);
        assert_eq!(pair_body["device_name"], "Eigna Bots Desktop");

        assert_eq!(reqs[2].method, "POST");
        assert_eq!(
            reqs[2].url,
            "https://api.eigna.ai/v1/cloud-vms/cw-cloud-1/channels/whatsapp/action"
        );
        let action_body: serde_json::Value =
            serde_json::from_slice(reqs[2].body.as_deref().unwrap()).unwrap();
        assert_eq!(action_body["action"], "approve");
        assert_eq!(action_body["code"], "ABC123");
    }

    #[test]
    fn render_qr_to_rgba_and_image_produce_crisp_quiet_zone_and_modules() {
        assert!(render_qr_to_rgba("   ", 8).is_err());

        let rgba = render_qr_to_rgba("2@EignaV0190DemoQR,key,1", 6).unwrap();
        assert_eq!(rgba.width(), rgba.height());
        assert!(rgba.width() >= 29 * 6);
        // Top-left corner lies inside the 4-module white quiet zone
        assert_eq!(rgba.get_pixel(0, 0).0, [0xFF, 0xFF, 0xFF, 0xFF]);
        // Finder pattern top-left module at (4 * 6, 4 * 6) must be dark
        assert_eq!(rgba.get_pixel(4 * 6, 4 * 6).0, [0x0A, 0x0A, 0x0A, 0xFF]);

        let img = render_qr_to_image("sgnl://linkdevice?uuid=abc&pub_key=def", 6).unwrap();
        assert!(Arc::strong_count(&img) == 1);
    }
}
