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
use eigna_sandboxd::CloudVmPowerState;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::Duration;

pub const CLOUD_VMS_PATH: &str = "/v1/cloud-vms";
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

/// Formats bounded command output from an isolated Cloud microVM for Screen & Terminal panels.
pub fn format_cloud_vm_exec_output(res: &ExecCloudVmResult) -> String {
    let mut parts: Vec<String> = Vec::new();
    let stdout = res.stdout.trim_end();
    let stderr = res.stderr.trim_end();
    if !stdout.is_empty() {
        parts.push(stdout.to_string());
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
}
