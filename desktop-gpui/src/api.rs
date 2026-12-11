use crate::cloud_vms::{
    build_cloud_gateway_headers, CloudGatewayAuth, CloudHttpRequest, CloudHttpTransport,
    ReqwestCloudTransport,
};
use crate::engines::{
    parse_eigna_model_capabilities, AgentEngineBinding, CreateEngineAccountPayload,
    CreateEngineAccountResponse, DeleteEngineAccountResponse, DetectedLocalEngine, EngineAccount,
    EngineAccountsResponse, LocalEnginesDetectResponse, ModelCapabilities, ReasoningEffort,
    SetCoworkerEnginePayload, SetCoworkerEngineResponse, SpeedTier,
};
use crate::imports::{ImportLocalSessionPayload, ImportResult, LocalSessionsResponse};
use crate::plugins::PagedPluginsResponse;
use crate::routines::{
    CloudBotRoutine, CloudBotRoutineRun, CreateRoutinePayload, CreateRoutineResponse,
    DeleteCloudBotRoutineResponse, ListCloudBotRoutineRunsResponse, ListCloudBotRoutinesResponse,
    ReadRoutineSentencePayload, RoutineReading, RoutineSummary, RoutinesListResponse,
    UpsertCloudBotRoutineRequest,
};
use crate::turns::{default_capabilities_header_value, CAPABILITIES_HEADER};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use eigna_protocol::EignaUri;
use eigna_sandboxd::{CloudPlanTier, CloudVmPowerState, SandboxRuntimeMode};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;

pub const DEFAULT_EIGNA_GATEWAY_URL: &str = "https://api.eigna.ai";
pub const DEFAULT_EIGNA_MODEL_ID: &str = "eigna-base";
pub const EIGNA_HANDOFF_APP_ID: &str = "corpo_web";
pub const EIGNA_HANDOFF_RETURN_ID: &str = "main";
pub const EIGNA_ORIGIN_HEADER_VALUE: &str = "https://app.eigna.ai";
pub const EIGNA_PROTOCOL_HEADER: &str = eigna_protocol::HEADER_PROTOCOL;
pub const EIGNA_PROTOCOL_HEADER_VALUE: &str = "eigna/1";
pub const EIGNA_URI_HEADER: &str = "X-Eigna-Uri";
pub const EIGNA_SESSION_EXPIRED_MSG: &str =
    "Your Eigna session expired. Sign in with Eigna to continue.";

/// Returns `true` when an Eigna gateway error represents an expired/unauthorized session (`401`).
pub fn is_eigna_session_expired_error(err: &str) -> bool {
    let trimmed = err.trim();
    if trimmed == EIGNA_SESSION_EXPIRED_MSG {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.contains("http 401")
        || lower.contains("session expired")
        || lower == "unauthorized"
        || lower.ends_with(": unauthorized")
        || lower.contains("401 unauthorized")
        || lower.contains("\"error\":\"unauthorized\"")
        || lower.contains("\"error\": \"unauthorized\"")
}

/// Maps non-2xx HTTP status codes from session-authenticated Eigna endpoints into clean copy,
/// replacing raw `401` JSON payloads with [`EIGNA_SESSION_EXPIRED_MSG`].
pub fn format_eigna_session_http_error(context: &str, status: u16, body: &str) -> String {
    if status == 401 {
        return EIGNA_SESSION_EXPIRED_MSG.to_string();
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        format!("{context} (HTTP {status}).")
    } else {
        format!(
            "{context} (HTTP {status}): {}",
            trimmed.chars().take(200).collect::<String>()
        )
    }
}

/// Organization membership returned in `session.memberships` by the Eigna gateway.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EignaMembership {
    #[serde(alias = "org_id")]
    pub org_id: String,
    #[serde(default, alias = "org_slug")]
    pub org_slug: String,
    #[serde(alias = "org_display_name")]
    pub org_display_name: String,
    #[serde(default, alias = "org_sector")]
    pub org_sector: String,
    #[serde(default)]
    pub role: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "org_logo_url",
        alias = "logo_url",
        alias = "logoUrl"
    )]
    pub org_logo_url: Option<String>,
}

impl EignaMembership {
    /// Returns the trimmed custom organization logo URL or local cached path, if present.
    pub fn logo_url(&self) -> Option<&str> {
        self.org_logo_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }
}

/// Signed-in Eigna account metadata persisted in `state.json` (zero secrets).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EignaAccount {
    pub user_id: String,
    pub email: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub role: String,
    pub org_id: String,
    #[serde(default)]
    pub org_slug: String,
    pub org_name: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "org_logo_url",
        alias = "logo_url",
        alias = "logoUrl"
    )]
    pub org_logo_url: Option<String>,
    #[serde(default)]
    pub company_id: Option<String>,
    #[serde(default)]
    pub approved: bool,
    #[serde(default)]
    pub memberships: Vec<EignaMembership>,
}

impl EignaAccount {
    pub fn display_name(&self) -> String {
        self.name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| self.email.clone())
    }

    /// Returns the active organization's custom logo URL/path if configured,
    /// preferring the matching membership entry and falling back to account metadata.
    pub fn active_org_logo_url(&self) -> Option<&str> {
        self.memberships
            .iter()
            .find(|m| m.org_id == self.org_id)
            .and_then(EignaMembership::logo_url)
            .or_else(|| {
                self.org_logo_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
    }
}

/// Model tier grouping surfaced across Models, Forge, Home, and Chat.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Default)]
#[serde(rename_all = "snake_case")]
pub enum EignaModelTier {
    Base,
    #[default]
    Company,
    Custom,
}

impl EignaModelTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::Base => "Base",
            Self::Company => "Company",
            Self::Custom => "Custom",
        }
    }
}

fn normalize_eigna_uri_segment(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '-' | '_' | '.') {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('-');
        }
    }
    while out.contains("..") {
        out = out.replace("..", ".");
    }
    let trimmed = out
        .trim_matches(|c: char| !c.is_ascii_alphanumeric())
        .to_string();
    if trimmed.is_empty() || trimmed.len() > eigna_protocol::uri::MAX_SEGMENT_LEN {
        None
    } else {
        Some(trimmed)
    }
}

/// Formats a canonical `eigna://` URI for an Eigna Base, Company, or Custom model.
pub fn eigna_model_uri(
    org_slug_or_id: Option<&str>,
    model_id: &str,
    tier: EignaModelTier,
) -> Option<EignaUri> {
    let clean_model = normalize_eigna_uri_segment(model_id)?;
    let uri = if tier == EignaModelTier::Base || clean_model == DEFAULT_EIGNA_MODEL_ID {
        EignaUri::BaseModel {
            model_id: clean_model,
        }
    } else if let Some(org) = org_slug_or_id.and_then(normalize_eigna_uri_segment) {
        EignaUri::OrgModel {
            org_id: org,
            model_id: clean_model,
        }
    } else {
        EignaUri::BaseModel {
            model_id: clean_model,
        }
    };
    uri.validate().ok()?;
    Some(uri)
}

/// Formats a canonical `eigna://bot/<coworker_id>` URI.
pub fn eigna_bot_uri(coworker_id: &str) -> Option<EignaUri> {
    let clean = normalize_eigna_uri_segment(coworker_id)?;
    let uri = EignaUri::Bot { coworker_id: clean };
    uri.validate().ok()?;
    Some(uri)
}

/// Returns the canonical `eigna://bot/<bot_id>` URI, falling back to `eigna://bot/cw-general`
/// if `coworker_id` is empty or contains non-URI characters.
pub fn canonical_bot_uri(coworker_id: &str) -> EignaUri {
    eigna_bot_uri(coworker_id).unwrap_or_else(|| EignaUri::Bot {
        coworker_id: "cw-general".into(),
    })
}

/// Formats the canonical `eigna://vm/shared` URI for the reusable shared VM.
pub fn eigna_shared_vm_uri() -> EignaUri {
    EignaUri::Vm {
        vm_id: "shared".into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkcePair {
    pub verifier: String,
    pub challenge: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HandoffStartResponse {
    pub object: String,
    pub handoff_id: String,
    #[serde(default)]
    pub status: String,
    pub authorization_url: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct HandoffPendingPayload {
    object: String,
    handoff_id: String,
    status: String,
    expires_at: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct HandoffSessionUser {
    id: String,
    email: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    role: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct HandoffSessionIdentity {
    org_id: String,
    #[serde(default)]
    org_slug: String,
    org_display_name: String,
    #[serde(default)]
    org_sector: String,
    #[serde(default, alias = "logo_url", alias = "logoUrl", alias = "orgLogoUrl")]
    org_logo_url: Option<String>,
    user: HandoffSessionUser,
    #[serde(default)]
    memberships: Vec<EignaMembership>,
}

impl HandoffSessionIdentity {
    fn into_account(self, company_id: Option<String>, approved: bool) -> EignaAccount {
        let mut memberships = self.memberships;
        if memberships.is_empty() {
            memberships.push(EignaMembership {
                org_id: self.org_id.clone(),
                org_slug: self.org_slug.clone(),
                org_display_name: self.org_display_name.clone(),
                org_sector: self.org_sector.clone(),
                role: self.user.role.clone(),
                org_logo_url: self.org_logo_url.clone(),
            });
        }
        EignaAccount {
            user_id: self.user.id,
            email: self.user.email,
            name: self.user.name,
            role: self.user.role,
            org_id: self.org_id,
            org_slug: self.org_slug,
            org_name: self.org_display_name,
            org_logo_url: self.org_logo_url,
            company_id,
            approved,
            memberships,
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct HandoffOnboardingPayload {
    #[serde(default)]
    org_id: String,
    #[serde(default)]
    company_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct HandoffSessionEnvelope {
    object: String,
    session: HandoffSessionIdentity,
    #[serde(default)]
    onboarding: Option<HandoffOnboardingPayload>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct HandoffRefusedInner {
    #[serde(default)]
    code: String,
    #[serde(default)]
    message: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct HandoffRefusedEnvelope {
    error: HandoffRefusedInner,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandoffExchangeOutcome {
    Pending {
        status: String,
        expires_at: String,
    },
    Complete {
        account: Box<EignaAccount>,
        session_cookie: Option<String>,
        cloud_plan: Option<CloudPlanTier>,
    },
    Refused {
        code: String,
        message: String,
    },
}

/// Resolves the Eigna gateway URL (`EIGNA_API_URL` env override -> configured base -> `https://api.eigna.ai`).
pub fn resolve_eigna_gateway_url(configured: Option<&str>) -> String {
    resolve_eigna_gateway_url_from(std::env::var("EIGNA_API_URL").ok().as_deref(), configured)
}

pub fn resolve_eigna_gateway_url_from(
    env_override: Option<&str>,
    configured: Option<&str>,
) -> String {
    let raw = env_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| configured.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or(DEFAULT_EIGNA_GATEWAY_URL);
    raw.trim_end_matches('/').to_string()
}

/// Computes `base64url_nopad(sha256(verifier))` for PKCE `S256`.
pub fn pkce_s256_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

/// Generates a fresh 64-character URL-safe PKCE verifier and matching `S256` challenge.
pub fn generate_pkce_s256() -> Result<PkcePair, String> {
    let rng = SystemRandom::new();
    let mut raw = [0u8; 48];
    rng.fill(&mut raw)
        .map_err(|_| "OS CSPRNG failed generating PKCE verifier".to_string())?;
    let verifier = URL_SAFE_NO_PAD.encode(raw);
    let challenge = pkce_s256_challenge(&verifier);
    Ok(PkcePair {
        verifier,
        challenge,
    })
}

/// Extracts the gateway session cookie pair (`name=value`) from HTTP `Set-Cookie` headers.
pub fn extract_session_cookie(set_cookie_headers: &[&str]) -> Option<String> {
    let mut fallback: Option<String> = None;
    for raw in set_cookie_headers {
        let pair = raw.split(';').next().map(str::trim).unwrap_or("");
        let Some((name, value)) = pair.split_once('=') else {
            continue;
        };
        if name.trim().is_empty() || value.trim().is_empty() {
            continue;
        }
        if name == "__Host-eigna" || name == "eigna-local" {
            return Some(pair.to_string());
        }
        if fallback.is_none() {
            fallback = Some(pair.to_string());
        }
    }
    fallback
}

/// Parses a `201 Created` JSON body from `POST /auth/handoffs/start`.
pub fn parse_handoff_start_response(raw: &str) -> Result<HandoffStartResponse, String> {
    let parsed: HandoffStartResponse =
        serde_json::from_str(raw).map_err(|e| format!("Invalid sign-in handoff response: {e}"))?;
    if parsed.object != "auth.handoff" {
        return Err(format!("Unexpected handoff object: {}", parsed.object));
    }
    if parsed.handoff_id.trim().is_empty() || parsed.authorization_url.trim().is_empty() {
        return Err("Sign-in handoff response missed handoff_id or authorization_url.".into());
    }
    let url = parsed.authorization_url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://127.0.0.1")) {
        return Err("Sign-in authorization URL must use HTTPS.".into());
    }
    Ok(parsed)
}

/// Parses an HTTP response from `POST /auth/handoffs/exchange` (`202`, `200`, or `403`).
pub fn parse_handoff_exchange_response(
    status: u16,
    raw: &str,
    set_cookies: &[&str],
) -> Result<HandoffExchangeOutcome, String> {
    match status {
        202 => {
            let pending: HandoffPendingPayload = serde_json::from_str(raw)
                .map_err(|e| format!("Invalid pending sign-in payload: {e}"))?;
            if pending.object != "auth.handoff.pending" {
                return Err(format!(
                    "Unexpected pending handoff object: {}",
                    pending.object
                ));
            }
            if pending.handoff_id.trim().is_empty() {
                return Err("Pending handoff response missed handoff_id.".into());
            }
            Ok(HandoffExchangeOutcome::Pending {
                status: pending.status,
                expires_at: pending.expires_at,
            })
        }
        200 => {
            let env: HandoffSessionEnvelope = serde_json::from_str(raw)
                .map_err(|e| format!("Invalid sign-in session payload: {e}"))?;
            if env.object != "auth.handoff.session" {
                return Err(format!("Unexpected session object: {}", env.object));
            }
            let company_id = env.onboarding.as_ref().and_then(|o| o.company_id.clone());
            if let Some(onb) = &env.onboarding {
                if !onb.org_id.is_empty() && onb.org_id != env.session.org_id {
                    return Err("Gateway onboarding organization did not match session.".into());
                }
            }
            let account = env.session.into_account(company_id, true);
            let session_cookie = extract_session_cookie(set_cookies);
            let cloud_plan = parse_cloud_plan_from_session(raw);
            Ok(HandoffExchangeOutcome::Complete {
                account: Box::new(account),
                session_cookie,
                cloud_plan,
            })
        }
        403 => {
            let parsed = serde_json::from_str::<HandoffRefusedEnvelope>(raw).ok();
            let code = parsed
                .as_ref()
                .map(|e| e.error.code.clone())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| "refused".into());
            let message = match code.as_str() {
                "expired" => {
                    "Browser sign-in expired. Click Sign in with Eigna to try again.".into()
                }
                "already_used" => {
                    "That sign-in link was already used. Start a fresh sign-in.".into()
                }
                "company_not_approved" | "denied" => {
                    "This account does not have access yet. Join the waitlist at eigna.ai/waitlist."
                        .into()
                }
                _ => parsed
                    .map(|e| e.error.message)
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| {
                        "This account does not have access yet. Join the waitlist at eigna.ai/waitlist."
                            .into()
                    }),
            };
            Ok(HandoffExchangeOutcome::Refused { code, message })
        }
        other => Err(format!(
            "Sign-in check returned HTTP {other}. Try again in a moment."
        )),
    }
}

/// Parses a `200 OK` JSON body from `GET /auth/session` or `POST /auth/switch-org`.
pub fn parse_session_response(raw: &str) -> Result<EignaAccount, String> {
    let session: HandoffSessionIdentity =
        serde_json::from_str(raw).map_err(|e| format!("Invalid Eigna session payload: {e}"))?;
    if session.org_id.trim().is_empty() || session.user.email.trim().is_empty() {
        return Err("Session payload missed org_id or user email.".into());
    }
    Ok(session.into_account(None, true))
}

/// Parses a `200 OK` JSON body from `GET /auth/session` or `POST /auth/switch-org`,
/// returning both the `EignaAccount` and optional `cloud_plan` tier.
pub fn parse_session_response_with_plan(
    raw: &str,
) -> Result<(EignaAccount, Option<CloudPlanTier>), String> {
    let account = parse_session_response(raw)?;
    let plan = parse_cloud_plan_from_session(raw);
    Ok((account, plan))
}

/// Supported direct OAuth sign-in providers matching `app.eigna.ai` and mobile clients.
pub const ALLOWED_OAUTH_PROVIDERS: [&str; 4] = ["google", "apple", "microsoft", "github"];

/// Appends optional `provider=<slug>` and `switch_account=1` query parameters to an Eigna
/// browser handoff authorization URL while preserving any `#fragment`.
pub fn build_handoff_url(
    authorization_url: &str,
    provider: Option<&str>,
    switch_account: bool,
) -> Result<String, String> {
    let base = authorization_url.trim();
    if base.is_empty() {
        return Err("Authorization URL is empty.".into());
    }
    let (without_fragment, fragment) = match base.split_once('#') {
        Some((before, frag)) => (before, Some(frag)),
        None => (base, None),
    };
    let mut out = without_fragment.to_string();
    let append_param = |url: &mut String, key: &str, val: &str| {
        let sep = if url.contains('?') {
            if url.ends_with('?') || url.ends_with('&') {
                ""
            } else {
                "&"
            }
        } else {
            "?"
        };
        url.push_str(sep);
        url.push_str(key);
        url.push('=');
        url.push_str(val);
    };

    if let Some(raw_provider) = provider.map(str::trim).filter(|s| !s.is_empty()) {
        let normalized = raw_provider.to_ascii_lowercase();
        if !ALLOWED_OAUTH_PROVIDERS.contains(&normalized.as_str()) {
            return Err(format!("Unsupported sign-in provider: {raw_provider}"));
        }
        append_param(&mut out, "provider", &normalized);
    }
    if switch_account && !out.contains("switch_account=") {
        append_param(&mut out, "switch_account", "1");
    }
    if let Some(frag) = fragment {
        out.push('#');
        out.push_str(frag);
    }
    Ok(out)
}

/// Appends `provider=<slug>` to an Eigna browser handoff authorization URL so `app.eigna.ai`
/// jumps directly into the chosen OAuth provider instead of stopping at the web login form.
pub fn build_provider_handoff_url(
    authorization_url: &str,
    provider: Option<&str>,
) -> Result<String, String> {
    build_handoff_url(authorization_url, provider, false)
}

/// Starts a PKCE `S256` browser sign-in handoff via `POST <gateway>/auth/handoffs/start`.
pub fn start_eigna_handoff(
    gateway_url: &str,
    code_challenge: &str,
) -> Result<HandoffStartResponse, String> {
    crate::pq_vault::install_pq_tls_provider();
    let base = gateway_url.trim_end_matches('/');
    let url = format!("{base}/auth/handoffs/start");
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let payload = serde_json::json!({
        "app_id": EIGNA_HANDOFF_APP_ID,
        "return_id": EIGNA_HANDOFF_RETURN_ID,
        "code_challenge": code_challenge,
        "code_challenge_method": "S256",
    });
    let resp = client
        .post(&url)
        .header("Accept", "application/json")
        .header(EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_HEADER_VALUE)
        .json(&payload)
        .send()
        .map_err(|e| format!("Could not reach {url}: {e}"))?;
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .map_err(|e| format!("Failed reading handoff start response: {e}"))?;
    if status != 201 {
        return Err(format!(
            "Eigna sign-in is unavailable right now (HTTP {status})."
        ));
    }
    parse_handoff_start_response(&body)
}

/// Polls `POST <gateway>/auth/handoffs/exchange` once and returns pending, complete, or refused.
pub fn exchange_eigna_handoff(
    gateway_url: &str,
    handoff_id: &str,
    code_verifier: &str,
) -> Result<HandoffExchangeOutcome, String> {
    crate::pq_vault::install_pq_tls_provider();
    let base = gateway_url.trim_end_matches('/');
    let url = format!("{base}/auth/handoffs/exchange");
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let payload = serde_json::json!({
        "handoff_id": handoff_id,
        "app_id": EIGNA_HANDOFF_APP_ID,
        "code_verifier": code_verifier,
    });
    let resp = client
        .post(&url)
        .header("Accept", "application/json")
        .header(EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_HEADER_VALUE)
        .json(&payload)
        .send()
        .map_err(|e| format!("Could not reach {url}: {e}"))?;
    let status = resp.status().as_u16();
    let set_cookies: Vec<String> = resp
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let cookie_refs: Vec<&str> = set_cookies.iter().map(String::as_str).collect();
    let body = resp
        .text()
        .map_err(|e| format!("Failed reading handoff exchange response: {e}"))?;
    parse_handoff_exchange_response(status, &body, &cookie_refs)
}

pub fn parse_cloud_plan_slug(raw: &str) -> Option<CloudPlanTier> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "free" | "free_local" => Some(CloudPlanTier::FreeLocal),
        "pro" | "pro_cloud" => Some(CloudPlanTier::ProCloud),
        "team" | "team_power" => Some(CloudPlanTier::TeamPower),
        "enterprise" | "enterprise_swiss" | "enterprise_s" | "enterprise_m" | "enterprise_l"
        | "enterprise_xl" => Some(CloudPlanTier::EnterpriseSwiss),
        "unlimited" => Some(CloudPlanTier::Unlimited),
        _ => None,
    }
}

fn extract_cloud_plan_from_value(val: &serde_json::Value) -> Option<CloudPlanTier> {
    let plan_str = val
        .get("cloud_plan")
        .or_else(|| val.get("cloudPlan"))
        .or_else(|| val.get("cloud_quota").and_then(|q| q.get("plan")))
        .or_else(|| val.get("cloudQuota").and_then(|q| q.get("plan")))
        .or_else(|| val.get("plan"))
        .and_then(|v| v.as_str())?;
    parse_cloud_plan_slug(plan_str)
}

/// Extracts an optional Eigna Cloud subscription tier from a `/auth/session`,
/// `/auth/switch-org`, or `/auth/handoffs/exchange` JSON payload.
pub fn parse_cloud_plan_from_session(raw: &str) -> Option<CloudPlanTier> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    extract_cloud_plan_from_value(&val)
        .or_else(|| val.get("session").and_then(extract_cloud_plan_from_value))
}

/// Fetches the current session profile, `memberships`, and optional cloud plan tier
/// via `GET <gateway>/auth/session`.
pub fn fetch_eigna_session_with_plan(
    gateway_url: &str,
    session_cookie: &str,
) -> Result<(EignaAccount, Option<CloudPlanTier>), String> {
    crate::pq_vault::install_pq_tls_provider();
    let base = gateway_url.trim_end_matches('/');
    let url = format!("{base}/auth/session");
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let resp = client
        .get(&url)
        .header("Accept", "application/json")
        .header("Cookie", session_cookie)
        .header("Origin", EIGNA_ORIGIN_HEADER_VALUE)
        .header(EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_HEADER_VALUE)
        .send()
        .map_err(|e| format!("Could not reach {url}: {e}"))?;
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .map_err(|e| format!("Failed reading session response: {e}"))?;
    if status != 200 {
        return Err(format_eigna_session_http_error(
            "Eigna session returned an error",
            status,
            "",
        ));
    }
    parse_session_response_with_plan(&body)
}

/// Fetches the current session profile and `memberships` via `GET <gateway>/auth/session`.
pub fn fetch_eigna_session(
    gateway_url: &str,
    session_cookie: &str,
) -> Result<EignaAccount, String> {
    fetch_eigna_session_with_plan(gateway_url, session_cookie).map(|(account, _)| account)
}

/// Switches the active company workspace via `POST <gateway>/auth/switch-org`, returning
/// the updated `EignaAccount`, rotated `Set-Cookie` pair, and optional cloud plan tier.
pub fn switch_eigna_org(
    gateway_url: &str,
    session_cookie: &str,
    org_slug: &str,
) -> Result<(EignaAccount, Option<String>, Option<CloudPlanTier>), String> {
    crate::pq_vault::install_pq_tls_provider();
    let slug = org_slug.trim();
    if slug.is_empty() {
        return Err("Organization slug cannot be empty.".into());
    }
    let base = gateway_url.trim_end_matches('/');
    let url = format!("{base}/auth/switch-org");
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let payload = serde_json::json!({ "org_slug": slug });
    let resp = client
        .post(&url)
        .header("Accept", "application/json")
        .header("Cookie", session_cookie)
        .header("Origin", EIGNA_ORIGIN_HEADER_VALUE)
        .header(EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_HEADER_VALUE)
        .json(&payload)
        .send()
        .map_err(|e| format!("Could not reach {url}: {e}"))?;
    let status = resp.status().as_u16();
    let set_cookies: Vec<String> = resp
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let cookie_refs: Vec<&str> = set_cookies.iter().map(String::as_str).collect();
    let body = resp
        .text()
        .map_err(|e| format!("Failed reading switch-org response: {e}"))?;
    if status != 200 {
        return Err(format_eigna_session_http_error(
            "Could not switch company workspace",
            status,
            "",
        ));
    }
    let (account, plan) = parse_session_response_with_plan(&body)?;
    let rotated_cookie = extract_session_cookie(&cookie_refs);
    Ok((account, rotated_cookie, plan))
}

/// Requests a short-lived gateway delegation bearer token using the member session cookie.
pub fn issue_eigna_delegation(gateway_url: &str, session_cookie: &str) -> Option<String> {
    crate::pq_vault::install_pq_tls_provider();
    let base = gateway_url.trim_end_matches('/');
    let url = format!("{base}/auth/delegations");
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .ok()?;
    let payload = serde_json::json!({
        "models": [],
        "scopes": ["models:read", "chat:invoke", "mcp:list_models", "mcp:chat"],
        "ttl_seconds": 900,
    });
    let resp = client
        .post(&url)
        .header("Cookie", session_cookie)
        .header("Origin", EIGNA_ORIGIN_HEADER_VALUE)
        .header(EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_HEADER_VALUE)
        .json(&payload)
        .send()
        .ok()?;
    if resp.status().as_u16() != 201 {
        return None;
    }
    let val: serde_json::Value = resp.json().ok()?;
    val.get("token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Fetches the signed-in user's full Eigna Base + Company + Custom models directly via
/// `GET <gateway>/v1/models` using the verified session cookie (zero stale delegation
/// filtering out `eigna-base`).
pub fn fetch_eigna_models_with_session(
    gateway_url: &str,
    session_cookie: &str,
    _existing_delegation: Option<&str>,
) -> Result<(Vec<ModelItem>, Option<String>), String> {
    crate::pq_vault::install_pq_tls_provider();
    let base = gateway_url.trim_end_matches('/');
    let url = if base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1/models")
    };
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(&url)
        .header("Accept", "application/json")
        .header("Cookie", session_cookie)
        .header("Origin", EIGNA_ORIGIN_HEADER_VALUE)
        .header(EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_HEADER_VALUE)
        .send()
        .map_err(|e| format!("Could not reach {url}: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("Could not read response from {url}: {e}"))?;
    if !status.is_success() {
        return Err(format_eigna_session_http_error(
            "Eigna models returned an error",
            status.as_u16(),
            &body,
        ));
    }
    let models = crate::executor::parse_eigna_models_response(&body)?;
    Ok((models, None))
}

pub const SETTINGS_THEME_PATH: &str = "/v1/settings/theme";

/// Organization brand theme palette (`primary`, `accent`, `bg`) matching `GET`/`PUT /v1/settings/theme`
/// and `app.eigna.ai`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrandThemePalette {
    pub primary: String,
    pub accent: String,
    pub bg: String,
}

/// Validates and canonicalizes a 7-character `#rrggbb` hex color (lowercase).
pub fn normalize_hex_color(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "Invalid hex color {:?} (expected #RRGGBB).",
            trimmed
        ));
    }
    Ok(format!("#{}", hex.to_ascii_lowercase()))
}

impl BrandThemePalette {
    pub fn eigna_default() -> Self {
        Self {
            primary: "#101114".into(),
            accent: "#fafafa".into(),
            bg: "#ffffff".into(),
        }
    }

    pub fn validated(&self) -> Result<Self, String> {
        Ok(Self {
            primary: normalize_hex_color(&self.primary)?,
            accent: normalize_hex_color(&self.accent)?,
            bg: normalize_hex_color(&self.bg)?,
        })
    }

    pub fn is_valid(&self) -> bool {
        self.validated().is_ok()
    }
}

/// Response shape of `GET /v1/settings/theme` and `PUT /v1/settings/theme`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OrgThemeState {
    pub org_id: String,
    #[serde(default)]
    pub theme: Option<BrandThemePalette>,
}

/// Request payload for `PUT /v1/settings/theme` (optimistic concurrency via `expected`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PutOrgThemePayload {
    pub theme: Option<BrandThemePalette>,
    pub expected: Option<BrandThemePalette>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrgThemeError {
    Unauthorized,
    Forbidden,
    Conflict,
    Invalid(String),
    Other(String),
}

impl std::fmt::Display for OrgThemeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unauthorized => f.write_str(EIGNA_SESSION_EXPIRED_MSG),
            Self::Forbidden => {
                f.write_str("Only organization admins can change the company theme.")
            }
            Self::Conflict => f.write_str(
                "Another admin updated this organization's theme. Loaded the latest colors — review and save again.",
            ),
            Self::Invalid(msg) => f.write_str(msg),
            Self::Other(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for OrgThemeError {}

pub fn parse_org_theme_state_response(raw: &str) -> Result<OrgThemeState, OrgThemeError> {
    let parsed: OrgThemeState = serde_json::from_str(raw)
        .map_err(|e| OrgThemeError::Other(format!("Invalid /v1/settings/theme response: {e}")))?;
    let normalized_theme = match parsed.theme {
        Some(palette) => Some(palette.validated().map_err(OrgThemeError::Invalid)?),
        None => None,
    };
    Ok(OrgThemeState {
        org_id: parsed.org_id,
        theme: normalized_theme,
    })
}

pub fn parse_org_theme_error(status: u16, raw_body: &str) -> OrgThemeError {
    let code = serde_json::from_str::<serde_json::Value>(raw_body)
        .ok()
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("code"))
                .and_then(|c| c.as_str())
                .map(|s| s.trim().to_ascii_lowercase())
        })
        .unwrap_or_default();
    match (status, code.as_str()) {
        (401, _) => OrgThemeError::Unauthorized,
        (403, _) => OrgThemeError::Forbidden,
        (409, _) | (_, "theme_conflict") => OrgThemeError::Conflict,
        (400, _) => OrgThemeError::Invalid("Invalid theme palette. Use #RRGGBB hex colors.".into()),
        _ => OrgThemeError::Other(format_eigna_session_http_error(
            "Organization theme request failed",
            status,
            raw_body,
        )),
    }
}

fn settings_theme_url(gateway_url: &str) -> String {
    let base = gateway_url.trim().trim_end_matches('/');
    let stripped = base.strip_suffix("/v1").unwrap_or(base);
    format!("{stripped}{SETTINGS_THEME_PATH}")
}

fn session_only_theme_headers(
    session_cookie: &str,
    has_json_body: bool,
) -> Result<Vec<(String, String)>, OrgThemeError> {
    let cookie = session_cookie.trim();
    if cookie.is_empty() {
        return Err(OrgThemeError::Unauthorized);
    }
    let mut headers = vec![
        ("Accept".to_string(), "application/json".to_string()),
        ("Cookie".to_string(), cookie.to_string()),
        ("Origin".to_string(), EIGNA_ORIGIN_HEADER_VALUE.to_string()),
        (
            EIGNA_PROTOCOL_HEADER.to_string(),
            EIGNA_PROTOCOL_HEADER_VALUE.to_string(),
        ),
    ];
    if has_json_body {
        headers.push(("Content-Type".to_string(), "application/json".to_string()));
    }
    Ok(headers)
}

/// Fetches the active organization's brand theme via `GET /v1/settings/theme` using the
/// pluggable HTTP transport (100% mockable offline in unit tests).
pub fn fetch_org_brand_theme_with_transport(
    gateway_url: &str,
    session_cookie: &str,
    transport: &dyn crate::cloud_vms::CloudHttpTransport,
) -> Result<OrgThemeState, OrgThemeError> {
    let url = settings_theme_url(gateway_url);
    let headers = session_only_theme_headers(session_cookie, false)?;
    let resp = transport
        .send(&crate::cloud_vms::CloudHttpRequest {
            method: "GET",
            url,
            headers,
            body: None,
            timeout_secs: 10,
        })
        .map_err(OrgThemeError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_org_theme_state_response(&resp.body)
    } else {
        Err(parse_org_theme_error(resp.status, &resp.body))
    }
}

pub fn fetch_org_brand_theme(
    gateway_url: &str,
    session_cookie: &str,
) -> Result<OrgThemeState, OrgThemeError> {
    let transport = crate::cloud_vms::ReqwestCloudTransport::new().map_err(OrgThemeError::Other)?;
    fetch_org_brand_theme_with_transport(gateway_url, session_cookie, &transport)
}

/// Saves or clears (`theme: None`) the active organization's brand theme via
/// `PUT /v1/settings/theme` with optimistic concurrency (`expected`).
pub fn put_org_brand_theme_with_transport(
    gateway_url: &str,
    session_cookie: &str,
    theme: Option<&BrandThemePalette>,
    expected: Option<&BrandThemePalette>,
    transport: &dyn crate::cloud_vms::CloudHttpTransport,
) -> Result<OrgThemeState, OrgThemeError> {
    let validated_theme = match theme {
        Some(p) => Some(p.validated().map_err(OrgThemeError::Invalid)?),
        None => None,
    };
    let validated_expected = match expected {
        Some(p) => Some(p.validated().map_err(OrgThemeError::Invalid)?),
        None => None,
    };
    let payload = PutOrgThemePayload {
        theme: validated_theme,
        expected: validated_expected,
    };
    let url = settings_theme_url(gateway_url);
    let body = serde_json::to_vec(&payload)
        .map_err(|e| OrgThemeError::Other(format!("Failed serializing theme payload: {e}")))?;
    let headers = session_only_theme_headers(session_cookie, true)?;
    let resp = transport
        .send(&crate::cloud_vms::CloudHttpRequest {
            method: "PUT",
            url,
            headers,
            body: Some(body),
            timeout_secs: 12,
        })
        .map_err(OrgThemeError::Other)?;
    if (200..300).contains(&resp.status) {
        parse_org_theme_state_response(&resp.body)
    } else {
        Err(parse_org_theme_error(resp.status, &resp.body))
    }
}

pub fn put_org_brand_theme(
    gateway_url: &str,
    session_cookie: &str,
    theme: Option<&BrandThemePalette>,
    expected: Option<&BrandThemePalette>,
) -> Result<OrgThemeState, OrgThemeError> {
    let transport = crate::cloud_vms::ReqwestCloudTransport::new().map_err(OrgThemeError::Other)?;
    put_org_brand_theme_with_transport(gateway_url, session_cookie, theme, expected, &transport)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealthStatus {
    pub ok: bool,
    pub server_url: String,
    pub detail: String,
}

fn default_true_pinned() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum HandoffKind {
    BotToBot,
    HarnessSubAgent,
    BotSpawned,
    GroupCreated,
    PolicyRefused,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum HandoffStatus {
    Running,
    Completed,
    Refused,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BotHandoffEvent {
    pub id: String,
    pub from_bot_id: String,
    pub from_bot_name: String,
    pub to_bot_id: Option<String>,
    pub to_name: String,
    pub kind: HandoffKind,
    pub status: HandoffStatus,
    pub summary: String,
    #[serde(default)]
    pub target_conversation_id: Option<String>,
    #[serde(default)]
    pub target_group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BotGroup {
    pub id: String,
    pub name: String,
    pub member_bot_ids: Vec<String>,
    #[serde(default = "default_true_pinned")]
    pub pinned: bool,
    pub created_at: String,
    #[serde(default)]
    pub active_conversation_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CoWorker {
    pub id: String,
    pub name: String,
    pub role: String,
    pub status: String, // "idle" | "working" | "listening" | "sleeping"
    pub responsibilities: Vec<String>,
    #[serde(default)]
    pub ownerless: bool,
    #[serde(default)]
    pub outfit_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_avatar_b64: Option<String>,
    #[serde(default)]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub harness_id: Option<String>,
    #[serde(default)]
    pub reasoning_effort: ReasoningEffort,
    #[serde(default)]
    pub speed_tier: SpeedTier,
    #[serde(default)]
    pub runtime_mode: SandboxRuntimeMode,
    #[serde(default)]
    pub cloud_vm_state: CloudVmPowerState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_device_id: Option<String>,
    #[serde(default, alias = "isOrchestrator")]
    pub is_orchestrator: bool,
    #[serde(default = "default_true_pinned")]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_id: Option<String>,
    #[serde(default = "default_true_pinned")]
    pub inherit_host_skills: bool,
    #[serde(default = "default_true_pinned", alias = "autoApprovePermissions")]
    pub auto_approve_permissions: bool,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "parentBotId"
    )]
    pub parent_bot_id: Option<String>,
}

impl CoWorker {
    /// Returns this Bot's permanently assigned voice ID, defaulting to `eigna-aria` when unset.
    pub fn effective_voice_id(&self) -> &str {
        crate::bot_voice::resolve_bot_voice_id(self.voice_id.as_deref())
    }

    /// Returns `true` when this Bot is a Sub-Bot owned by a top-level parent Bot (sharing its VM).
    pub fn is_sub_bot(&self) -> bool {
        self.parent_bot_id
            .as_deref()
            .is_some_and(|id| !id.trim().is_empty())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConversationSummary {
    pub id: String,
    pub title: String,
    pub coworker_id: String,
    pub preview: String,
    pub updated_at: String,
    #[serde(default)]
    pub has_unread: bool,
    #[serde(default)]
    pub engine_account_id: Option<String>,
    #[serde(default)]
    pub model_override: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GeneratedMediaKind {
    Video,
    Image,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedMediaAsset {
    pub kind: GeneratedMediaKind,
    pub path: String,
    pub size: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u32>,
    pub prompt: String,
    pub model_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster_path: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preview_frames: Vec<String>,
}

pub const MAX_REPLY_PREVIEW_CHARS: usize = 140;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReplyQuote {
    pub message_id: String,
    pub sender_label: String, // "You" or Bot name
    pub preview: String,      // single-line trimmed preview <= 140 chars
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub id: String,
    pub role: String, // "user" | "assistant" | "tool"
    pub content: String,
    pub timestamp: String,
    #[serde(default)]
    pub engine_label: Option<String>,
    #[serde(default)]
    pub routing_receipt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handoffs: Vec<BotHandoffEvent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender_bot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_media: Option<GeneratedMediaAsset>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attached_image_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<ReplyQuote>,
}

/// Builds a compact single-line quote (`<= 140` chars) for replying to any Bot or User message.
pub fn build_reply_quote(msg: &ChatMessage, bot_name: &str) -> ReplyQuote {
    let sender_label = if msg.role == "user" {
        "You".to_string()
    } else {
        let trimmed = bot_name.trim();
        if trimmed.is_empty() {
            "Bot".to_string()
        } else {
            trimmed.to_string()
        }
    };

    let collapsed = msg.content.split_whitespace().collect::<Vec<_>>().join(" ");
    let preview = if collapsed.is_empty() {
        match msg.generated_media.as_ref().map(|m| m.kind) {
            Some(GeneratedMediaKind::Video) => "Video".to_string(),
            Some(GeneratedMediaKind::Image) => "Image".to_string(),
            None if !msg.attached_image_paths.is_empty() => "Image".to_string(),
            None => "Message".to_string(),
        }
    } else if collapsed.chars().count() > MAX_REPLY_PREVIEW_CHARS {
        let cut: String = collapsed
            .chars()
            .take(MAX_REPLY_PREVIEW_CHARS - 1)
            .collect();
        format!("{}…", cut.trim_end())
    } else {
        collapsed
    };

    ReplyQuote {
        message_id: msg.id.clone(),
        sender_label,
        preview,
    }
}

/// Prepends reply quote context to an outgoing model prompt while leaving stored message text clean.
pub fn format_prompt_with_reply(prompt: &str, reply: Option<&ReplyQuote>) -> String {
    let Some(quote) = reply else {
        return prompt.to_string();
    };
    let clean = prompt.trim();
    if clean.is_empty() {
        format!("Replying to {}: \"{}\"", quote.sender_label, quote.preview)
    } else {
        format!(
            "Replying to {}: \"{}\"\n\n{}",
            quote.sender_label, quote.preview, clean
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApprovalItem {
    pub id: String,
    pub coworker_id: String,
    #[serde(default)]
    pub conversation_id: Option<String>,
    pub title: String,
    pub detail: String,
    pub status: String, // "pending" | "approved" | "denied"
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginItem {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub scope: String,
}

/// Live GPU, machine, VRAM, and precision/quantization telemetry attached to a model from
/// `GET /v1/models` (`hardware` object).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelHardwareTelemetry {
    pub gpu_name: String,
    pub machine_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vram_used_gb: Option<f64>,
    pub vram_total_gb: f64,
    pub precision: String,
    pub bits_per_weight: f64,
    pub quantization: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub base_models: Vec<String>,
}

/// Formats a compact precision and bits-per-weight badge for a model's hardware telemetry.
pub fn format_precision_badge(hw: &ModelHardwareTelemetry) -> String {
    let quant_lower = hw.quantization.trim().to_ascii_lowercase();
    let is_sub_quant = quant_lower == "sub-quant"
        || quant_lower == "sub_quant"
        || quant_lower == "subquant"
        || hw.precision.trim().eq_ignore_ascii_case("sub-quant")
        || hw.bits_per_weight < 1.5;
    if is_sub_quant {
        if hw.bits_per_weight.is_finite() && hw.bits_per_weight > 0.0 && hw.bits_per_weight < 1.5 {
            let formatted = format!("{:.2}", hw.bits_per_weight);
            let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
            return format!("Sub-Quant · {trimmed}-bit");
        }
        return "Sub-Quant · <1-bit".to_string();
    }
    let precision = if hw.precision.trim().is_empty() {
        hw.quantization.trim().to_ascii_uppercase()
    } else {
        hw.precision.trim().to_string()
    };
    let rounded = hw.bits_per_weight.round();
    if hw.bits_per_weight.is_finite()
        && (hw.bits_per_weight - rounded).abs() < 0.05
        && rounded >= 1.0
    {
        format!("{precision} · {}-bit", rounded as u32)
    } else {
        format!("{precision} · {:.1}-bit", hw.bits_per_weight)
    }
}

/// Returns the clamped `[0.0, 1.0]` VRAM usage ratio when live `vram_used_gb` is available
/// and `vram_total_gb > 0.0`.
pub fn vram_usage_ratio(hw: &ModelHardwareTelemetry) -> Option<f32> {
    let used = hw.vram_used_gb?;
    if !used.is_finite() || !hw.vram_total_gb.is_finite() || hw.vram_total_gb <= 0.0 {
        return None;
    }
    Some((used / hw.vram_total_gb).clamp(0.0, 1.0) as f32)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelItem {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub status: String, // "ready" | "warming" | "learning" | "asleep"
    pub version: String,
    pub auto_learning_units: u32,
    pub auto_learning_target: u32,
    #[serde(default)]
    pub tier: EignaModelTier,
    #[serde(default)]
    pub business: Option<String>,
    #[serde(default)]
    pub variant: Option<String>,
    #[serde(default)]
    pub pack_kind: Option<String>,
    #[serde(default)]
    pub readiness: Option<String>,
    #[serde(default)]
    pub missing: Vec<String>,
    #[serde(default)]
    pub serving_state: Option<String>,
    #[serde(default)]
    pub protocol_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<ModelCapabilities>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware: Option<ModelHardwareTelemetry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub base_models: Vec<String>,
}

impl ModelItem {
    pub fn effective_capabilities(&self) -> ModelCapabilities {
        self.capabilities.clone().unwrap_or_else(|| {
            parse_eigna_model_capabilities(
                &self.id,
                self.business.as_deref().or(Some(self.kind.as_str())),
                None,
            )
        })
    }

    /// Returns `true` when this model uses Eigna's NCM architecture (detected case-insensitively
    /// from `id`, `name`, `version`, `kind`, `variant`, `pack_kind`, or hardware precision/quantization).
    pub fn is_ncm_model(&self) -> bool {
        is_ncm_model(self)
    }

    /// Returns the explicit `base_models` list (or `hardware.base_models`) when present, or
    /// infers base model names cleanly from known tags in `id`/`name`/`version`/`variant`.
    pub fn resolved_base_models(&self) -> Vec<String> {
        resolve_base_models(self)
    }
}

/// Visual family identity for an open-weight base model rendered on model cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BaseModelFamily {
    Qwen,
    Gemma,
    TimesFm,
    DeepSeek,
    Kimi,
    Ergo,
    Glm,
    Muse,
    Mistral,
    Nvidia,
    Microsoft,
    Generic,
}

impl BaseModelFamily {
    pub fn from_base_model_name(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        let has_token = |needle: &str| {
            lower
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|tok| tok == needle)
        };
        if lower.contains("qwen") {
            Self::Qwen
        } else if lower.contains("timesfm")
            || lower.contains("times-fm")
            || lower.contains("google")
        {
            Self::TimesFm
        } else if lower.contains("gemma") {
            Self::Gemma
        } else if lower.contains("deepseek") {
            Self::DeepSeek
        } else if lower.contains("kimi") || lower.contains("moonshot") {
            Self::Kimi
        } else if has_token("ergo") || lower.contains("chronos") || lower.contains("amazon") {
            Self::Ergo
        } else if has_token("glm") || lower.contains("glm-") || lower.contains("glm4") {
            Self::Glm
        } else if has_token("muse") || lower.contains("llama") || has_token("meta") {
            Self::Muse
        } else if lower.contains("mistral") || lower.contains("mixtral") {
            Self::Mistral
        } else if lower.contains("nemotron") || lower.contains("nvidia") {
            Self::Nvidia
        } else if has_token("phi") || lower.contains("phi-") || lower.contains("microsoft") {
            Self::Microsoft
        } else {
            Self::Generic
        }
    }

    pub fn icon_path(self) -> &'static str {
        match self {
            Self::Qwen => "icons/model-qwen.svg",
            Self::Gemma | Self::TimesFm => "icons/model-gemma.svg",
            Self::DeepSeek => "icons/model-deepseek.svg",
            Self::Kimi => "icons/model-kimi.svg",
            Self::Ergo => "icons/model-amazon.svg",
            Self::Glm => "icons/model-glm.svg",
            Self::Muse => "icons/model-meta.svg",
            Self::Mistral => "icons/model-mistral.svg",
            Self::Nvidia => "icons/model-nvidia.svg",
            Self::Microsoft => "icons/model-microsoft.svg",
            Self::Generic => "icons/model-generic.svg",
        }
    }

    /// Crisp brand-aligned accent tint (hex RGB) for the family mark icon.
    pub fn accent_rgb(self) -> u32 {
        match self {
            Self::Qwen => 0x6366f1,
            Self::Gemma => 0x10b981,
            Self::TimesFm => 0x3b82f6,
            Self::DeepSeek => 0x2563eb,
            Self::Kimi => 0x8b5cf6,
            Self::Ergo => 0xd97706,
            Self::Glm => 0x0ea5e9,
            Self::Muse => 0x0284c7,
            Self::Mistral => 0xea580c,
            Self::Nvidia => 0x16a34a,
            Self::Microsoft => 0x0ea5e9,
            Self::Generic => 0x64748b,
        }
    }
}

fn push_unique_base_model(out: &mut Vec<String>, candidate: &str) {
    let trimmed = candidate.trim();
    if trimmed.is_empty() {
        return;
    }
    if !out
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(trimmed))
    {
        out.push(trimmed.to_string());
    }
}

/// Extracts `base_models` from a `/v1/models` JSON item, checking top-level `base_models`,
/// `hardware.base_models`, and singular `base_model` fallbacks.
pub fn extract_base_models_from_json(item: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    let collect = |val: Option<&serde_json::Value>, target: &mut Vec<String>| match val {
        Some(serde_json::Value::Array(arr)) => {
            for entry in arr {
                if let Some(s) = entry.as_str() {
                    push_unique_base_model(target, s);
                }
            }
        }
        Some(serde_json::Value::String(s)) => {
            for part in s.split(',') {
                push_unique_base_model(target, part);
            }
        }
        _ => {}
    };
    collect(item.get("base_models"), &mut out);
    if out.is_empty() {
        collect(
            item.get("hardware").and_then(|h| h.get("base_models")),
            &mut out,
        );
    }
    if out.is_empty() {
        collect(item.get("base_model"), &mut out);
    }
    if out.is_empty() {
        collect(
            item.get("hardware").and_then(|h| h.get("base_model")),
            &mut out,
        );
    }
    out
}

/// Returns explicit `base_models` (or `hardware.base_models`) when present, otherwise infers
/// known base model names cleanly from `id`, `name`, `version`, `variant`, and `pack_kind`.
pub fn resolve_base_models(model: &ModelItem) -> Vec<String> {
    let mut out = Vec::new();
    for entry in &model.base_models {
        push_unique_base_model(&mut out, entry);
    }
    if out.is_empty() {
        if let Some(hw) = model.hardware.as_ref() {
            for entry in &hw.base_models {
                push_unique_base_model(&mut out, entry);
            }
        }
    }
    if !out.is_empty() {
        return out;
    }

    let mut haystack = String::new();
    for part in [
        Some(model.id.as_str()),
        Some(model.name.as_str()),
        Some(model.version.as_str()),
        model.variant.as_deref(),
        model.pack_kind.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if !part.trim().is_empty() {
            if !haystack.is_empty() {
                haystack.push(' ');
            }
            haystack.push_str(&part.to_ascii_lowercase());
        }
    }
    let has_token = |needle: &str| {
        haystack
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|tok| tok == needle)
    };

    if haystack.contains("gemma4") || haystack.contains("gemma-4") || haystack.contains("gemma_4") {
        push_unique_base_model(&mut out, "Gemma-4");
    } else if haystack.contains("gemma") {
        push_unique_base_model(&mut out, "Gemma");
    }
    if haystack.contains("timesfm25")
        || haystack.contains("timesfm-2.5")
        || haystack.contains("timesfm_2_5")
    {
        push_unique_base_model(&mut out, "TimesFM-2.5");
    } else if haystack.contains("timesfm") {
        push_unique_base_model(&mut out, "TimesFM");
    }
    if haystack.contains("qwen4") || haystack.contains("qwen-4") || haystack.contains("qwen_4") {
        push_unique_base_model(&mut out, "Qwen4-35B-A3B");
    } else if haystack.contains("qwen") {
        push_unique_base_model(&mut out, "Qwen");
    }
    if haystack.contains("deepseek") {
        push_unique_base_model(&mut out, "DeepSeek");
    }
    if has_token("kimi") {
        push_unique_base_model(&mut out, "Kimi");
    }
    if has_token("ergo") {
        push_unique_base_model(&mut out, "Ergo");
    }
    if has_token("glm") || haystack.contains("glm-") || haystack.contains("glm4") {
        push_unique_base_model(&mut out, "GLM");
    }
    if has_token("muse") {
        push_unique_base_model(&mut out, "Muse");
    }
    if haystack.contains("chronos") {
        push_unique_base_model(&mut out, "Chronos-2");
    }
    if haystack.contains("mistral") {
        push_unique_base_model(&mut out, "Mistral");
    }
    if haystack.contains("llama") {
        push_unique_base_model(&mut out, "Llama");
    }
    if haystack.contains("nemotron") {
        push_unique_base_model(&mut out, "Nemotron");
    }
    if has_token("phi") {
        push_unique_base_model(&mut out, "Phi");
    }
    out
}

pub fn is_ncm_model(model: &ModelItem) -> bool {
    let contains_ncm = |s: &str| {
        s.to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|tok| tok == "ncm")
    };
    if contains_ncm(&model.id)
        || contains_ncm(&model.name)
        || contains_ncm(&model.version)
        || contains_ncm(&model.kind)
        || model.variant.as_deref().is_some_and(contains_ncm)
        || model.pack_kind.as_deref().is_some_and(contains_ncm)
    {
        return true;
    }
    if let Some(hw) = model.hardware.as_ref() {
        if contains_ncm(&hw.precision) || contains_ncm(&hw.quantization) {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComputerState {
    pub status: String, // "awake" | "asleep" | "starting"
    pub active_coworker: String,
    pub uptime_label: String,
    pub recent_events: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApprovalDecisionPayload {
    pub approve: bool,
    pub decision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PluginTogglePayload {
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct EignaBotsClient {
    pub base_url: String,
    http: reqwest::blocking::Client,
}

impl EignaBotsClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        crate::pq_vault::install_pq_tls_provider();
        let base_url = base_url.into().trim_end_matches('/').to_string();
        let mut default_headers = HeaderMap::new();
        let cap_name = HeaderName::from_static("eigna-bots-capabilities");
        let cap_value = HeaderValue::from_str(&default_capabilities_header_value())
            .expect("valid Eigna-Bots-Capabilities header value");
        default_headers.insert(cap_name, cap_value);
        let http = reqwest::blocking::Client::builder()
            .default_headers(default_headers)
            .timeout(Duration::from_secs(4))
            .build()
            .expect("build reqwest blocking client");
        Self { base_url, http }
    }

    pub fn capabilities_header(&self) -> (&'static str, String) {
        (CAPABILITIES_HEADER, default_capabilities_header_value())
    }

    pub fn from_env() -> Self {
        let url = std::env::var("EIGNA_BOTS_SERVER_URL")
            .or_else(|_| std::env::var("CORPO_SERVER_URL"))
            .unwrap_or_else(|_| "http://127.0.0.1:3021".to_string());
        Self::new(url)
    }

    pub fn check_health(&self) -> HealthStatus {
        let url = self.endpoint_url("/health");
        match self.http.get(&url).send() {
            Ok(resp) if resp.status().is_success() => HealthStatus {
                ok: true,
                server_url: self.base_url.clone(),
                detail: format!("Connected ({})", resp.status().as_u16()),
            },
            Ok(resp) => HealthStatus {
                ok: false,
                server_url: self.base_url.clone(),
                detail: format!("Server returned {}", resp.status().as_u16()),
            },
            Err(err) => HealthStatus {
                ok: false,
                server_url: self.base_url.clone(),
                detail: format!("Offline: {}", err),
            },
        }
    }

    pub fn fetch_coworkers(&self) -> Result<Vec<CoWorker>, String> {
        let url = self.endpoint_url("/api/coworkers");
        let body = self.get_text(&url)?;
        Self::parse_coworkers_json(&body)
            .map_err(|err| format!("Failed to parse coworkers from {}: {}", url, err))
    }

    pub fn fetch_approvals(&self) -> Result<Vec<ApprovalItem>, String> {
        let url = self.endpoint_url("/api/approvals");
        let body = self.get_text(&url)?;
        Self::parse_approvals_json(&body)
            .map_err(|err| format!("Failed to parse approvals from {}: {}", url, err))
    }

    pub fn fetch_plugins(&self) -> Result<Vec<PluginItem>, String> {
        let url = self.endpoint_url("/api/plugins");
        let body = self.get_text(&url)?;
        Self::parse_plugins_json(&body)
            .map_err(|err| format!("Failed to parse plugins from {}: {}", url, err))
    }

    pub fn fetch_models(&self) -> Result<Vec<ModelItem>, String> {
        let url = self.endpoint_url("/api/models");
        let body = self.get_text(&url)?;
        Self::parse_models_json(&body)
            .map_err(|err| format!("Failed to parse models from {}: {}", url, err))
    }

    pub fn decide_approval(&self, id: &str, approve: bool) -> Result<ApprovalItem, String> {
        let clean_id = validate_resource_id(id)?;
        let url = self.endpoint_url(&format!("/api/approvals/{}/decide", clean_id));
        let payload = ApprovalDecisionPayload {
            approve,
            decision: if approve {
                "approved".to_string()
            } else {
                "denied".to_string()
            },
        };
        self.send_json(self.http.post(&url).json(&payload), &url)
    }

    pub fn toggle_plugin(&self, id: &str, enabled: bool) -> Result<PluginItem, String> {
        let clean_id = validate_resource_id(id)?;
        let url = self.endpoint_url(&format!("/api/plugins/{}", clean_id));
        let payload = PluginTogglePayload { enabled };
        self.send_json(self.http.patch(&url).json(&payload), &url)
    }

    /// Stops a server-carried turn for `agent_id` in `thread_id`.
    pub fn stop_carried_turn(&self, agent_id: &str, thread_id: &str) -> Result<(), String> {
        let clean_agent = validate_resource_id(agent_id)?;
        let clean_thread = validate_resource_id(thread_id)?;
        let url = self.endpoint_url(&format!(
            "/api/copilotkit/agent/{}/stop/{}",
            clean_agent, clean_thread
        ));
        self.send_empty(self.http.post(&url), &url)
    }

    /// Detects locally installed CLI and HTTP AI engines (`GET /api/engines/local/detect`).
    pub fn detect_local_engines(&self) -> Result<Vec<DetectedLocalEngine>, String> {
        let url = self.endpoint_url("/api/engines/local/detect");
        let resp: LocalEnginesDetectResponse = self.send_json(self.http.get(&url), &url)?;
        Ok(resp.engines)
    }

    /// Lists connected engine accounts and per-Bot bindings (`GET /api/engines/accounts`).
    pub fn list_engine_accounts(&self) -> Result<EngineAccountsResponse, String> {
        let url = self.endpoint_url("/api/engines/accounts");
        self.send_json(self.http.get(&url), &url)
    }

    /// Creates a new engine account (`POST /api/engines/accounts`).
    pub fn create_engine_account(
        &self,
        payload: &CreateEngineAccountPayload,
    ) -> Result<EngineAccount, String> {
        let url = self.endpoint_url("/api/engines/accounts");
        let resp: CreateEngineAccountResponse =
            self.send_json(self.http.post(&url).json(payload), &url)?;
        Ok(resp.account)
    }

    /// Deletes a connected engine account (`DELETE /api/engines/accounts/:id`).
    pub fn delete_engine_account(&self, id: &str) -> Result<DeleteEngineAccountResponse, String> {
        let clean_id = validate_resource_id(id)?;
        let url = self.endpoint_url(&format!("/api/engines/accounts/{}", clean_id));
        self.send_json(self.http.delete(&url), &url)
    }

    /// Assigns or clears an engine account binding for a Bot (`PUT /api/engines/bindings/:agentId`).
    pub fn set_coworker_engine(
        &self,
        agent_id: &str,
        binding: &SetCoworkerEnginePayload,
    ) -> Result<AgentEngineBinding, String> {
        let clean_agent = validate_resource_id(agent_id)?;
        let url = self.endpoint_url(&format!("/api/engines/bindings/{}", clean_agent));
        let resp: SetCoworkerEngineResponse =
            self.send_json(self.http.put(&url).json(binding), &url)?;
        Ok(resp.binding)
    }

    /// Lists discovered local sessions for 1-click import (`GET /api/imports/local-sessions`).
    pub fn list_local_sessions(&self) -> Result<LocalSessionsResponse, String> {
        let url = self.endpoint_url("/api/imports/local-sessions");
        self.send_json(self.http.get(&url), &url)
    }

    /// Imports a discovered local session into a Bot (`POST /api/imports/local-sessions/import`).
    pub fn import_local_session(
        &self,
        session_id: &str,
        agent_id: Option<&str>,
    ) -> Result<ImportResult, String> {
        let clean_session = session_id.trim();
        if clean_session.is_empty() {
            return Err("Session id cannot be empty.".to_string());
        }
        let clean_agent = match agent_id {
            Some(id) => Some(validate_resource_id(id)?.to_string()),
            None => None,
        };
        let url = self.endpoint_url("/api/imports/local-sessions/import");
        let payload = ImportLocalSessionPayload {
            session_id: clean_session.to_string(),
            agent_id: clean_agent,
        };
        self.send_json(self.http.post(&url).json(&payload), &url)
    }

    /// Reads a natural-language routine sentence (`POST /api/routines/read`).
    pub fn read_routine_sentence(
        &self,
        sentence: &str,
        timezone: Option<&str>,
    ) -> Result<RoutineReading, String> {
        let trimmed = sentence.trim();
        if trimmed.is_empty() {
            return Err("Routine sentence cannot be empty.".to_string());
        }
        let url = self.endpoint_url("/api/routines/read");
        let payload = ReadRoutineSentencePayload {
            sentence: trimmed.to_string(),
            timezone: timezone
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty()),
        };
        self.send_json(self.http.post(&url).json(&payload), &url)
    }

    /// Lists the caller's routines (`GET /api/routines`).
    pub fn list_routines(&self) -> Result<RoutinesListResponse, String> {
        let url = self.endpoint_url("/api/routines");
        self.send_json(self.http.get(&url), &url)
    }

    /// Creates a routine (`POST /api/routines`).
    pub fn create_routine(&self, payload: &CreateRoutinePayload) -> Result<RoutineSummary, String> {
        let url = self.endpoint_url("/api/routines");
        let resp: CreateRoutineResponse =
            self.send_json(self.http.post(&url).json(payload), &url)?;
        Ok(resp.routine)
    }

    /// Deletes a routine (`DELETE /api/routines/:id`).
    pub fn delete_routine(&self, id: &str) -> Result<(), String> {
        let clean_id = validate_resource_id(id)?;
        let url = self.endpoint_url(&format!("/api/routines/{}", clean_id));
        self.send_empty(self.http.delete(&url), &url)
    }

    /// Builds the paged plugin directory URL (`GET /composio/apps?limit=...&cursor=...&q=...`).
    pub fn plugins_page_url(
        &self,
        limit: usize,
        cursor: Option<&str>,
        query: Option<&str>,
    ) -> String {
        let mut params = vec![format!("limit={}", limit.clamp(1, 200))];
        if let Some(c) = cursor.map(str::trim).filter(|c| !c.is_empty()) {
            params.push(format!("cursor={}", encode_query_component(c)));
        }
        if let Some(q) = query.map(str::trim).filter(|q| !q.is_empty()) {
            params.push(format!("q={}", encode_query_component(q)));
        }
        self.endpoint_url(&format!("/composio/apps?{}", params.join("&")))
    }

    /// Fetches a page of directory plugins (`GET /composio/apps?limit=...&cursor=...&q=...`).
    pub fn list_plugins_page(
        &self,
        limit: usize,
        cursor: Option<&str>,
        query: Option<&str>,
    ) -> Result<PagedPluginsResponse, String> {
        let url = self.plugins_page_url(limit, cursor, query);
        self.send_json(self.http.get(&url), &url)
    }

    pub fn parse_coworkers_json(raw: &str) -> Result<Vec<CoWorker>, serde_json::Error> {
        serde_json::from_str(raw)
    }

    pub fn parse_approvals_json(raw: &str) -> Result<Vec<ApprovalItem>, serde_json::Error> {
        serde_json::from_str(raw)
    }

    pub fn parse_approval_json(raw: &str) -> Result<ApprovalItem, serde_json::Error> {
        serde_json::from_str(raw)
    }

    pub fn parse_plugins_json(raw: &str) -> Result<Vec<PluginItem>, serde_json::Error> {
        serde_json::from_str(raw)
    }

    pub fn parse_plugin_json(raw: &str) -> Result<PluginItem, serde_json::Error> {
        serde_json::from_str(raw)
    }

    pub fn parse_models_json(raw: &str) -> Result<Vec<ModelItem>, serde_json::Error> {
        serde_json::from_str(raw)
    }

    fn endpoint_url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn get_text(&self, url: &str) -> Result<String, String> {
        let resp = self
            .http
            .get(url)
            .send()
            .map_err(|err| format!("Request to {} failed: {}", url, err))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(format!(
                "Server returned HTTP {} for {}",
                status.as_u16(),
                url
            ));
        }
        resp.text()
            .map_err(|err| format!("Failed to read response body from {}: {}", url, err))
    }

    fn send_json<T: DeserializeOwned>(
        &self,
        req: reqwest::blocking::RequestBuilder,
        url: &str,
    ) -> Result<T, String> {
        let resp = req
            .send()
            .map_err(|err| format!("Request to {} failed: {}", url, err))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(format!(
                "Server returned HTTP {} for {}",
                status.as_u16(),
                url
            ));
        }
        let body = resp
            .text()
            .map_err(|err| format!("Failed to read response body from {}: {}", url, err))?;
        serde_json::from_str(&body)
            .map_err(|err| format!("Failed to parse JSON response from {}: {}", url, err))
    }

    fn send_empty(&self, req: reqwest::blocking::RequestBuilder, url: &str) -> Result<(), String> {
        let resp = req
            .send()
            .map_err(|err| format!("Request to {} failed: {}", url, err))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(format!(
                "Server returned HTTP {} for {}",
                status.as_u16(),
                url
            ));
        }
        Ok(())
    }
}

fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{:02X}", byte));
        }
    }
    out
}

fn validate_resource_id(id: &str) -> Result<&str, String> {
    let trimmed = id.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('?')
        || trimmed.contains('#')
    {
        return Err(format!("Invalid resource id: {:?}", id));
    }
    Ok(trimmed)
}

// ── Zero-Card Trial Status & Stripe Customer Portal (`/v1/billing/cloud/*`, B18) ────────────

pub const BILLING_CLOUD_STATUS_PATH: &str = "/v1/billing/cloud/status";
pub const BILLING_CLOUD_PORTAL_PATH: &str = "/v1/billing/cloud/portal";

/// Authenticated Cloud billing entitlement & zero-card trial status from `GET /v1/billing/cloud/status`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudBillingStatus {
    #[serde(default)]
    pub org_id: String,
    #[serde(default)]
    pub plan: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub is_unlimited: bool,
    #[serde(default)]
    pub is_trial: bool,
    #[serde(default)]
    pub grant_source: Option<String>,
    #[serde(default)]
    pub trial_ends_at: Option<String>,
    #[serde(default)]
    pub trial_days_remaining: Option<u32>,
    #[serde(default)]
    pub has_stripe_billing: bool,
}

impl CloudBillingStatus {
    /// Resolves the effective [`CloudPlanTier`] for this billing status.
    pub fn effective_plan_tier(&self) -> Option<CloudPlanTier> {
        if self.is_unlimited {
            return Some(CloudPlanTier::Unlimited);
        }
        parse_cloud_plan_slug(&self.plan)
    }

    /// Formats the calm trial pill label (for example `"Pro Trial · 30d left"`), or `None` when not on a trial.
    pub fn trial_pill_label(&self) -> Option<String> {
        if !self.is_trial {
            return None;
        }
        let tier = match self.plan.trim().to_ascii_lowercase().as_str() {
            "pro" | "pro_cloud" => "Pro",
            "team" | "team_power" => "Team",
            p if p.starts_with("enterprise") => "Enterprise",
            _ => {
                let d = self.display_name.trim();
                if d.is_empty() {
                    "Pro"
                } else {
                    d
                }
            }
        };
        match self.trial_days_remaining {
            Some(days) => Some(format!("{tier} Trial · {days}d left")),
            None => Some(format!("{tier} Trial")),
        }
    }

    /// Formats a clean human-readable trial end date (`YYYY-MM-DD`) when available.
    pub fn trial_end_date_short(&self) -> Option<&str> {
        let raw = self.trial_ends_at.as_deref()?.trim();
        if raw.len() >= 10 {
            Some(&raw[..10])
        } else if !raw.is_empty() {
            Some(raw)
        } else {
            None
        }
    }
}

/// Hosted Stripe Customer Billing Portal URL returned by `POST /v1/billing/cloud/portal`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudBillingPortalResponse {
    pub portal_url: String,
}

pub fn parse_cloud_billing_status(raw: &str) -> Result<CloudBillingStatus, String> {
    serde_json::from_str(raw).map_err(|e| format!("Invalid cloud billing status JSON: {e}"))
}

pub fn parse_cloud_billing_portal_response(
    raw: &str,
) -> Result<CloudBillingPortalResponse, String> {
    let parsed: CloudBillingPortalResponse = serde_json::from_str(raw)
        .map_err(|e| format!("Invalid billing portal response JSON: {e}"))?;
    let url = parsed.portal_url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Billing portal response returned an invalid URL.".into());
    }
    Ok(parsed)
}

pub fn fetch_cloud_billing_status_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudBillingStatus, String> {
    let url = format!(
        "{}{BILLING_CLOUD_STATUS_PATH}",
        gateway_url.trim_end_matches('/')
    );
    let headers = build_cloud_gateway_headers("GET", &url, &[], auth, false)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "GET",
        url,
        headers,
        body: None,
        timeout_secs: 15,
    })?;
    if resp.status == 401 || resp.status == 403 {
        return Err(EIGNA_SESSION_EXPIRED_MSG.to_string());
    }
    if !(200..300).contains(&resp.status) {
        return Err(format!("Billing status returned HTTP {}.", resp.status));
    }
    parse_cloud_billing_status(&resp.body)
}

pub fn fetch_cloud_billing_status(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
) -> Result<CloudBillingStatus, String> {
    let transport = ReqwestCloudTransport::new()?;
    fetch_cloud_billing_status_with_transport(gateway_url, auth, &transport)
}

pub fn create_cloud_billing_portal_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    return_url: Option<&str>,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudBillingPortalResponse, String> {
    let url = format!(
        "{}{BILLING_CLOUD_PORTAL_PATH}",
        gateway_url.trim_end_matches('/')
    );
    let payload = match return_url.map(str::trim).filter(|s| !s.is_empty()) {
        Some(ret) => serde_json::json!({ "return_url": ret }),
        None => serde_json::json!({}),
    };
    let body = serde_json::to_vec(&payload)
        .map_err(|e| format!("Failed encoding billing portal payload: {e}"))?;
    let headers = build_cloud_gateway_headers("POST", &url, &body, auth, true)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "POST",
        url,
        headers,
        body: Some(body),
        timeout_secs: 15,
    })?;
    if resp.status == 401 || resp.status == 403 {
        return Err(EIGNA_SESSION_EXPIRED_MSG.to_string());
    }
    if resp.status == 404 {
        return Err("No linked Stripe billing profile for this workspace yet.".into());
    }
    if !(200..300).contains(&resp.status) {
        return Err(format!("Billing portal returned HTTP {}.", resp.status));
    }
    parse_cloud_billing_portal_response(&resp.body)
}

pub fn create_cloud_billing_portal(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    return_url: Option<&str>,
) -> Result<CloudBillingPortalResponse, String> {
    let transport = ReqwestCloudTransport::new()?;
    create_cloud_billing_portal_with_transport(gateway_url, auth, return_url, &transport)
}

// ── 24/7 Cloud Bot Routines Gateway Client (`/v1/bots/routines/*`, B19) ─────────────────────

pub const BOTS_ROUTINES_PATH: &str = "/v1/bots/routines";
pub const BOTS_ROUTINE_RUNS_PATH: &str = "/v1/bots/routines/runs";

pub fn list_cloud_bot_routines_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    transport: &dyn CloudHttpTransport,
) -> Result<Vec<CloudBotRoutine>, String> {
    let url = format!("{}{BOTS_ROUTINES_PATH}", gateway_url.trim_end_matches('/'));
    let headers = build_cloud_gateway_headers("GET", &url, &[], auth, false)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "GET",
        url,
        headers,
        body: None,
        timeout_secs: 15,
    })?;
    if resp.status == 401 || resp.status == 403 {
        return Err(EIGNA_SESSION_EXPIRED_MSG.to_string());
    }
    if !(200..300).contains(&resp.status) {
        return Err(format!(
            "Cloud routines list returned HTTP {}.",
            resp.status
        ));
    }
    let parsed: ListCloudBotRoutinesResponse = serde_json::from_str(&resp.body)
        .map_err(|e| format!("Invalid cloud routines JSON: {e}"))?;
    Ok(parsed.data)
}

pub fn list_cloud_bot_routines(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
) -> Result<Vec<CloudBotRoutine>, String> {
    let transport = ReqwestCloudTransport::new()?;
    list_cloud_bot_routines_with_transport(gateway_url, auth, &transport)
}

pub fn upsert_cloud_bot_routine_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    routine_id: &str,
    payload: &UpsertCloudBotRoutineRequest,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudBotRoutine, String> {
    let clean_id = validate_resource_id(routine_id)?;
    let url = format!(
        "{}{BOTS_ROUTINES_PATH}/{}",
        gateway_url.trim_end_matches('/'),
        encode_query_component(clean_id)
    );
    let body = serde_json::to_vec(payload)
        .map_err(|e| format!("Failed encoding cloud routine payload: {e}"))?;
    let headers = build_cloud_gateway_headers("PUT", &url, &body, auth, true)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "PUT",
        url,
        headers,
        body: Some(body),
        timeout_secs: 15,
    })?;
    if resp.status == 401 || resp.status == 403 {
        return Err(EIGNA_SESSION_EXPIRED_MSG.to_string());
    }
    if !(200..300).contains(&resp.status) {
        return Err(format!("Cloud routine save returned HTTP {}.", resp.status));
    }
    serde_json::from_str(&resp.body).map_err(|e| format!("Invalid cloud routine JSON: {e}"))
}

pub fn upsert_cloud_bot_routine(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    routine_id: &str,
    payload: &UpsertCloudBotRoutineRequest,
) -> Result<CloudBotRoutine, String> {
    let transport = ReqwestCloudTransport::new()?;
    upsert_cloud_bot_routine_with_transport(gateway_url, auth, routine_id, payload, &transport)
}

pub fn delete_cloud_bot_routine_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    routine_id: &str,
    transport: &dyn CloudHttpTransport,
) -> Result<DeleteCloudBotRoutineResponse, String> {
    let clean_id = validate_resource_id(routine_id)?;
    let url = format!(
        "{}{BOTS_ROUTINES_PATH}/{}",
        gateway_url.trim_end_matches('/'),
        encode_query_component(clean_id)
    );
    let headers = build_cloud_gateway_headers("DELETE", &url, &[], auth, false)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "DELETE",
        url,
        headers,
        body: None,
        timeout_secs: 15,
    })?;
    if resp.status == 401 || resp.status == 403 {
        return Err(EIGNA_SESSION_EXPIRED_MSG.to_string());
    }
    if resp.status == 404 {
        return Ok(DeleteCloudBotRoutineResponse {
            deleted: false,
            id: clean_id.to_string(),
        });
    }
    if !(200..300).contains(&resp.status) {
        return Err(format!(
            "Cloud routine delete returned HTTP {}.",
            resp.status
        ));
    }
    serde_json::from_str(&resp.body).map_err(|e| format!("Invalid cloud routine delete JSON: {e}"))
}

pub fn delete_cloud_bot_routine(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    routine_id: &str,
) -> Result<DeleteCloudBotRoutineResponse, String> {
    let transport = ReqwestCloudTransport::new()?;
    delete_cloud_bot_routine_with_transport(gateway_url, auth, routine_id, &transport)
}

pub fn run_cloud_bot_routine_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    routine_id: &str,
    transport: &dyn CloudHttpTransport,
) -> Result<CloudBotRoutineRun, String> {
    let clean_id = validate_resource_id(routine_id)?;
    let url = format!(
        "{}{BOTS_ROUTINES_PATH}/{}/run",
        gateway_url.trim_end_matches('/'),
        encode_query_component(clean_id)
    );
    let headers = build_cloud_gateway_headers("POST", &url, &[], auth, false)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "POST",
        url,
        headers,
        body: None,
        timeout_secs: 45,
    })?;
    if resp.status == 401 || resp.status == 403 {
        return Err(EIGNA_SESSION_EXPIRED_MSG.to_string());
    }
    if !(200..300).contains(&resp.status) {
        return Err(format!("Cloud routine run returned HTTP {}.", resp.status));
    }
    serde_json::from_str(&resp.body).map_err(|e| format!("Invalid cloud routine run JSON: {e}"))
}

pub fn run_cloud_bot_routine(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    routine_id: &str,
) -> Result<CloudBotRoutineRun, String> {
    let transport = ReqwestCloudTransport::new()?;
    run_cloud_bot_routine_with_transport(gateway_url, auth, routine_id, &transport)
}

pub fn list_cloud_bot_routine_runs_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    routine_id: Option<&str>,
    limit: Option<u32>,
    transport: &dyn CloudHttpTransport,
) -> Result<Vec<CloudBotRoutineRun>, String> {
    let mut query = Vec::new();
    if let Some(rid) = routine_id.map(str::trim).filter(|s| !s.is_empty()) {
        query.push(format!("routine_id={}", encode_query_component(rid)));
    }
    if let Some(lim) = limit {
        query.push(format!("limit={}", lim.clamp(1, 50)));
    }
    let mut url = format!(
        "{}{BOTS_ROUTINE_RUNS_PATH}",
        gateway_url.trim_end_matches('/')
    );
    if !query.is_empty() {
        url.push('?');
        url.push_str(&query.join("&"));
    }
    let headers = build_cloud_gateway_headers("GET", &url, &[], auth, false)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "GET",
        url,
        headers,
        body: None,
        timeout_secs: 15,
    })?;
    if resp.status == 401 || resp.status == 403 {
        return Err(EIGNA_SESSION_EXPIRED_MSG.to_string());
    }
    if !(200..300).contains(&resp.status) {
        return Err(format!("Cloud routine runs returned HTTP {}.", resp.status));
    }
    let parsed: ListCloudBotRoutineRunsResponse = serde_json::from_str(&resp.body)
        .map_err(|e| format!("Invalid cloud routine runs JSON: {e}"))?;
    Ok(parsed.data)
}

pub fn list_cloud_bot_routine_runs(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    routine_id: Option<&str>,
    limit: Option<u32>,
) -> Result<Vec<CloudBotRoutineRun>, String> {
    let transport = ReqwestCloudTransport::new()?;
    list_cloud_bot_routine_runs_with_transport(gateway_url, auth, routine_id, limit, &transport)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOCK_COWORKERS_JSON: &str = r#"[
        {
            "id": "cw-finance",
            "name": "Finance Ops",
            "role": "Finance",
            "status": "working",
            "responsibilities": ["Reconcile invoices", "Flag anomalies"]
        },
        {
            "id": "cw-engineering",
            "name": "Code Reviewer",
            "role": "Engineering",
            "status": "idle",
            "responsibilities": ["Pull request triage", "Release verification"]
        }
    ]"#;

    const MOCK_APPROVALS_JSON: &str = r#"[
        {
            "id": "apr-1",
            "coworker_id": "cw-finance",
            "title": "Send Q4 summary",
            "detail": "Post to #finance",
            "status": "pending"
        },
        {
            "id": "apr-2",
            "coworker_id": "cw-engineering",
            "title": "Tag release v2.1.0",
            "detail": "Create signed tag on main",
            "status": "approved"
        }
    ]"#;

    const MOCK_PLUGINS_JSON: &str = r#"[
        {
            "id": "plg-github",
            "name": "GitHub",
            "description": "Read repos and pull requests",
            "enabled": true,
            "scope": "company"
        },
        {
            "id": "plg-slack",
            "name": "Slack",
            "description": "Team channels and status updates",
            "enabled": false,
            "scope": "company"
        }
    ]"#;

    const MOCK_MODELS_JSON: &str = r#"[
        {
            "id": "mod-code",
            "name": "Eigna Coding",
            "kind": "coding",
            "status": "ready",
            "version": "v2.0.0",
            "auto_learning_units": 64,
            "auto_learning_target": 100
        },
        {
            "id": "mod-business",
            "name": "Eigna Business",
            "kind": "business",
            "status": "learning",
            "version": "v1.1.0",
            "auto_learning_units": 45,
            "auto_learning_target": 100
        }
    ]"#;

    #[test]
    fn parses_recorded_coworkers_and_approvals() {
        let cws = EignaBotsClient::parse_coworkers_json(MOCK_COWORKERS_JSON).unwrap();
        assert_eq!(cws.len(), 2);
        assert_eq!(cws[0].id, "cw-finance");
        assert_eq!(cws[0].responsibilities.len(), 2);
        assert_eq!(cws[1].status, "idle");

        let approvals = EignaBotsClient::parse_approvals_json(MOCK_APPROVALS_JSON).unwrap();
        assert_eq!(approvals.len(), 2);
        assert_eq!(approvals[0].status, "pending");
        assert_eq!(approvals[1].status, "approved");
    }

    #[test]
    fn parses_recorded_plugins_and_models() {
        let plugins = EignaBotsClient::parse_plugins_json(MOCK_PLUGINS_JSON).unwrap();
        assert_eq!(plugins.len(), 2);
        assert!(plugins[0].enabled);
        assert!(!plugins[1].enabled);

        let models = EignaBotsClient::parse_models_json(MOCK_MODELS_JSON).unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].kind, "coding");
        assert_eq!(models[0].auto_learning_units, 64);
        assert_eq!(models[1].status, "learning");
    }

    #[test]
    fn parses_recorded_single_approval_and_plugin_mutations() {
        let approved_json = r#"{
            "id": "apr-1",
            "coworker_id": "cw-finance",
            "title": "Send Q4 summary",
            "detail": "Post to #finance",
            "status": "approved"
        }"#;
        let denied_json = r#"{
            "id": "apr-1",
            "coworker_id": "cw-finance",
            "title": "Send Q4 summary",
            "detail": "Post to #finance",
            "status": "denied"
        }"#;
        assert_eq!(
            EignaBotsClient::parse_approval_json(approved_json)
                .unwrap()
                .status,
            "approved"
        );
        assert_eq!(
            EignaBotsClient::parse_approval_json(denied_json)
                .unwrap()
                .status,
            "denied"
        );

        let toggled_plugin_json = r#"{
            "id": "plg-slack",
            "name": "Slack",
            "description": "Team channels and status updates",
            "enabled": true,
            "scope": "company"
        }"#;
        let plugin = EignaBotsClient::parse_plugin_json(toggled_plugin_json).unwrap();
        assert_eq!(plugin.id, "plg-slack");
        assert!(plugin.enabled);
    }

    #[test]
    fn handles_empty_lists_and_malformed_json() {
        assert!(EignaBotsClient::parse_coworkers_json("[]")
            .unwrap()
            .is_empty());
        assert!(EignaBotsClient::parse_approvals_json("[]")
            .unwrap()
            .is_empty());
        assert!(EignaBotsClient::parse_plugins_json("[]")
            .unwrap()
            .is_empty());
        assert!(EignaBotsClient::parse_models_json("[]").unwrap().is_empty());

        assert!(EignaBotsClient::parse_coworkers_json("{not valid").is_err());
        assert!(EignaBotsClient::parse_approvals_json(r#"[{"id": 123}]"#).is_err());
        assert!(EignaBotsClient::parse_plugins_json(r#"{"id":"plg-1"}"#).is_err());
        assert!(EignaBotsClient::parse_models_json(r#"[{"id":"m-1"}]"#).is_err());
    }

    #[test]
    fn normalizes_base_url_and_builds_api_endpoints() {
        let client = EignaBotsClient::new("http://127.0.0.1:3021///");
        assert_eq!(client.base_url, "http://127.0.0.1:3021");
        assert_eq!(
            client.endpoint_url("/api/coworkers"),
            "http://127.0.0.1:3021/api/coworkers"
        );
        assert_eq!(
            client.endpoint_url("/api/approvals"),
            "http://127.0.0.1:3021/api/approvals"
        );
        assert_eq!(
            client.endpoint_url("/api/plugins"),
            "http://127.0.0.1:3021/api/plugins"
        );
        assert_eq!(
            client.endpoint_url("/api/models"),
            "http://127.0.0.1:3021/api/models"
        );
    }

    #[test]
    fn rejects_invalid_resource_ids_before_network_call() {
        let client = EignaBotsClient::new("http://127.0.0.1:3021");
        assert!(client.decide_approval("", true).is_err());
        assert!(client.decide_approval("   ", false).is_err());
        assert!(client.decide_approval("../admin", true).is_err());
        assert!(client.decide_approval("apr/1", true).is_err());
        assert!(client.toggle_plugin("", true).is_err());
        assert!(client.toggle_plugin("plg?force=1", false).is_err());
        assert!(client.toggle_plugin("plg#frag", true).is_err());
    }

    #[test]
    fn serializes_mutation_payloads_consistently() {
        let approve_payload = ApprovalDecisionPayload {
            approve: true,
            decision: "approved".into(),
        };
        let encoded = serde_json::to_string(&approve_payload).unwrap();
        let decoded: ApprovalDecisionPayload = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, approve_payload);

        let toggle_payload = PluginTogglePayload { enabled: false };
        let encoded = serde_json::to_string(&toggle_payload).unwrap();
        let decoded: PluginTogglePayload = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, toggle_payload);
    }

    #[test]
    fn configures_eigna_bots_capabilities_header_and_builds_paged_plugin_urls() {
        let client = EignaBotsClient::new("http://127.0.0.1:3021/");
        let (header_name, header_value) = client.capabilities_header();
        assert_eq!(header_name, "Eigna-Bots-Capabilities");
        assert_eq!(header_value, "computer-step-taken conversation-work-turn");

        assert_eq!(
            client.plugins_page_url(25, None, None),
            "http://127.0.0.1:3021/composio/apps?limit=25"
        );
        assert_eq!(
            client.plugins_page_url(50, Some("50"), Some("google drive")),
            "http://127.0.0.1:3021/composio/apps?limit=50&cursor=50&q=google%20drive"
        );
        // Limit is clamped to server bounds (1..=200).
        assert_eq!(
            client.plugins_page_url(999, None, None),
            "http://127.0.0.1:3021/composio/apps?limit=200"
        );
    }

    #[test]
    fn validates_v2_mutation_ids_and_parses_ownerless_coworker() {
        let client = EignaBotsClient::new("http://127.0.0.1:3021");
        assert!(client.stop_carried_turn("../bad", "th-1").is_err());
        assert!(client.stop_carried_turn("cw-1", "th/bad").is_err());
        assert!(client.delete_engine_account("eng?drop=1").is_err());
        assert!(client.delete_routine("").is_err());
        assert!(client.read_routine_sentence("   ", None).is_err());
        assert!(client.import_local_session("   ", None).is_err());
        assert!(client
            .import_local_session("claude-code:1234", Some("../bad"))
            .is_err());

        let ownerless_json = r#"[{
            "id": "cw-shared",
            "name": "Company Desk",
            "role": "Shared",
            "status": "idle",
            "responsibilities": ["Triage"],
            "ownerless": true
        }]"#;
        let parsed = EignaBotsClient::parse_coworkers_json(ownerless_json).unwrap();
        assert!(parsed[0].ownerless);
    }

    #[test]
    fn generates_rfc7636_pkce_s256_challenge_and_resolves_gateway_url() {
        // RFC 7636 Appendix B test vector.
        let rfc_verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_s256_challenge(rfc_verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );

        let pair = generate_pkce_s256().unwrap();
        assert_eq!(pair.verifier.len(), 64);
        assert!(pair
            .verifier
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')));
        assert_eq!(pair.challenge, pkce_s256_challenge(&pair.verifier));
        assert!(!pair.challenge.contains('='));

        assert_eq!(
            resolve_eigna_gateway_url_from(None, None),
            "https://api.eigna.ai"
        );
        assert_eq!(
            resolve_eigna_gateway_url_from(
                Some("https://staging.api.eigna.ai/"),
                Some("https://api.eigna.ai")
            ),
            "https://staging.api.eigna.ai"
        );
        assert_eq!(
            resolve_eigna_gateway_url_from(Some("  "), Some("https://custom.eigna.ai///")),
            "https://custom.eigna.ai"
        );
    }

    #[test]
    fn parses_recorded_eigna_handoff_start_pending_complete_and_refused_responses() {
        // Recorded live shape from POST https://api.eigna.ai/auth/handoffs/start (HTTP 201).
        let start_json = r#"{
            "authorization_url": "https://app.eigna.ai/app?handoff_id=fa9fec78-6529-4762-afa3-708481f3c6fa",
            "expires_at": "2026-12-03T13:50:56Z",
            "handoff_id": "fa9fec78-6529-4762-afa3-708481f3c6fa",
            "object": "auth.handoff",
            "status": "waiting"
        }"#;
        let started = parse_handoff_start_response(start_json).unwrap();
        assert_eq!(started.handoff_id, "fa9fec78-6529-4762-afa3-708481f3c6fa");
        assert_eq!(
            started.authorization_url,
            "https://app.eigna.ai/app?handoff_id=fa9fec78-6529-4762-afa3-708481f3c6fa"
        );

        // Recorded live shape from POST https://api.eigna.ai/auth/handoffs/exchange (HTTP 202).
        let pending_json = r#"{
            "expires_at": "2026-12-03T13:50:56Z",
            "handoff_id": "fa9fec78-6529-4762-afa3-708481f3c6fa",
            "object": "auth.handoff.pending",
            "status": "waiting"
        }"#;
        let pending = parse_handoff_exchange_response(202, pending_json, &[]).unwrap();
        assert_eq!(
            pending,
            HandoffExchangeOutcome::Pending {
                status: "waiting".into(),
                expires_at: "2026-12-03T13:50:56Z".into(),
            }
        );

        // Recorded shape for HTTP 200 completed handoff + memberships + Set-Cookie header.
        let complete_json = r#"{
            "object": "auth.handoff.session",
            "session": {
                "org_id": "org_eigna_labs",
                "org_slug": "eigna-labs",
                "org_display_name": "Eigna Labs",
                "org_sector": "technology",
                "user": {
                    "id": "usr_owner_1",
                    "email": "founder@eigna.ai",
                    "name": "Alex",
                    "role": "admin"
                },
                "memberships": [
                    {
                        "org_id": "org_eigna_labs",
                        "org_slug": "eigna-labs",
                        "org_display_name": "Eigna Labs",
                        "org_sector": "technology",
                        "role": "admin"
                    },
                    {
                        "org_id": "org_acme_fin",
                        "org_slug": "acme-fin",
                        "org_display_name": "Acme Capital",
                        "org_sector": "finance",
                        "role": "member"
                    }
                ]
            },
            "onboarding": {
                "object": "auth.onboarding",
                "org_id": "org_eigna_labs",
                "company_id": "11111111-2222-3333-4444-555555555555",
                "company_setup": "complete",
                "member_setup": "complete"
            }
        }"#;
        let cookies = [
            "theme=light; Path=/",
            "__Host-eigna=abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789; Path=/; HttpOnly; Secure; SameSite=Strict",
        ];
        let completed = parse_handoff_exchange_response(200, complete_json, &cookies).unwrap();
        match completed {
            HandoffExchangeOutcome::Complete {
                account,
                session_cookie,
                cloud_plan,
            } => {
                assert!(account.approved);
                assert_eq!(account.email, "founder@eigna.ai");
                assert_eq!(account.display_name(), "Alex");
                assert_eq!(account.org_id, "org_eigna_labs");
                assert_eq!(account.org_name, "Eigna Labs");
                assert_eq!(account.memberships.len(), 2);
                assert_eq!(account.memberships[1].org_slug, "acme-fin");
                assert_eq!(
                    account.company_id.as_deref(),
                    Some("11111111-2222-3333-4444-555555555555")
                );
                assert_eq!(
                    session_cookie.as_deref(),
                    Some("__Host-eigna=abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")
                );
                assert_eq!(cloud_plan, None);
            }
            other => panic!("expected Complete, got {other:?}"),
        }

        // Recorded shape for HTTP 403 company_not_approved refusal.
        let unapproved_json = r#"{
            "error": {
                "type": "gateway_error",
                "message": "Sign-in hand-off refused.",
                "code": "company_not_approved"
            }
        }"#;
        let unapproved = parse_handoff_exchange_response(403, unapproved_json, &[]).unwrap();
        assert!(matches!(
            unapproved,
            HandoffExchangeOutcome::Refused { code, message }
                if code == "company_not_approved"
                    && message.contains("eigna.ai/waitlist")
                    && !message.contains("HQ")
        ));

        // Recorded shape for GET /auth/session and POST /auth/switch-org.
        let session_json = r#"{
            "org_id": "org_acme_fin",
            "org_slug": "acme-fin",
            "org_display_name": "Acme Capital",
            "org_sector": "finance",
            "user": {
                "id": "usr_owner_2",
                "name": null,
                "email": "founder@eigna.ai",
                "role": "member"
            },
            "memberships": [
                {
                    "org_id": "org_eigna_labs",
                    "org_slug": "eigna-labs",
                    "org_display_name": "Eigna Labs",
                    "org_sector": "technology",
                    "role": "admin"
                },
                {
                    "org_id": "org_acme_fin",
                    "org_slug": "acme-fin",
                    "org_display_name": "Acme Capital",
                    "org_sector": "finance",
                    "role": "member"
                }
            ]
        }"#;
        let switched = parse_session_response(session_json).unwrap();
        assert!(switched.approved);
        assert_eq!(switched.org_slug, "acme-fin");
        assert_eq!(switched.memberships.len(), 2);

        // Canonical eigna:// URI helpers.
        assert_eq!(
            eigna_model_uri(Some("eigna-labs"), "eigna-base", EignaModelTier::Base)
                .unwrap()
                .canonical(),
            "eigna://base/eigna-base"
        );
        assert_eq!(
            eigna_model_uri(Some("eigna-labs"), "coding-v2", EignaModelTier::Company)
                .unwrap()
                .canonical(),
            "eigna://org/eigna-labs/model/coding-v2"
        );
        assert_eq!(
            eigna_bot_uri("cw-coding").unwrap().canonical(),
            "eigna://bot/cw-coding"
        );
        assert_eq!(eigna_shared_vm_uri().canonical(), "eigna://vm/shared");

        // Recorded shape for HTTP 403 refused handoff.
        let refused_json = r#"{
            "error": {
                "type": "gateway_error",
                "message": "Sign-in hand-off refused.",
                "code": "expired"
            }
        }"#;
        let refused = parse_handoff_exchange_response(403, refused_json, &[]).unwrap();
        assert!(matches!(
            refused,
            HandoffExchangeOutcome::Refused { code, .. } if code == "expired"
        ));
    }

    #[test]
    fn handoff_exchange_200_completes_immediately_even_when_onboarding_flags_are_incomplete() {
        let complete_with_incomplete_onboarding = r#"{
            "object": "auth.handoff.session",
            "session": {
                "org_id": "org_eigna_labs",
                "org_slug": "eigna-labs",
                "org_display_name": "Eigna Labs",
                "org_sector": "technology",
                "user": {
                    "id": "usr_owner_1",
                    "email": "founder@eigna.ai",
                    "name": "Alex",
                    "role": "admin"
                },
                "memberships": []
            },
            "onboarding": {
                "object": "auth.onboarding",
                "org_id": "org_eigna_labs",
                "company_id": "11111111-2222-3333-4444-555555555555",
                "company_setup": "in_progress",
                "member_setup": "pending"
            }
        }"#;
        let cookies = [
            "__Host-eigna=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef; Path=/; HttpOnly; Secure",
        ];
        let outcome =
            parse_handoff_exchange_response(200, complete_with_incomplete_onboarding, &cookies)
                .unwrap();
        match outcome {
            HandoffExchangeOutcome::Complete {
                account,
                session_cookie,
                cloud_plan,
            } => {
                assert!(account.approved);
                assert_eq!(account.email, "founder@eigna.ai");
                assert_eq!(
                    session_cookie.as_deref(),
                    Some("__Host-eigna=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
                );
                assert_eq!(cloud_plan, None);
            }
            other => panic!("200 OK handoff must complete immediately, got {other:?}"),
        }
    }

    #[test]
    fn parse_cloud_plan_from_session_reads_optional_tier_fields() {
        assert_eq!(parse_cloud_plan_from_session(r#"{"org_id":"o1"}"#), None);
        assert_eq!(
            parse_cloud_plan_from_session(r#"{"cloud_plan":"pro_cloud"}"#),
            Some(CloudPlanTier::ProCloud)
        );
        assert_eq!(
            parse_cloud_plan_from_session(r#"{"cloudQuota":{"plan":"team"}}"#),
            Some(CloudPlanTier::TeamPower)
        );
        assert_eq!(
            parse_cloud_plan_from_session(r#"{"plan":"free_local"}"#),
            Some(CloudPlanTier::FreeLocal)
        );
        assert_eq!(
            parse_cloud_plan_from_session(r#"{"cloud_plan":"unlimited"}"#),
            Some(CloudPlanTier::Unlimited)
        );
        assert_eq!(
            parse_cloud_plan_from_session(
                r#"{"object":"auth.handoff.session","session":{"org_id":"o1","cloud_plan":"unlimited"}}"#
            ),
            Some(CloudPlanTier::Unlimited)
        );
    }

    #[test]
    fn handoff_exchange_and_switch_org_extract_unlimited_cloud_plan_from_recorded_payloads() {
        // Recorded shape from POST /auth/handoffs/exchange with nested session.cloud_plan.
        let handoff_unlimited = r#"{
            "object": "auth.handoff.session",
            "session": {
                "org_id": "org_eigna_labs",
                "org_slug": "eigna-labs",
                "org_display_name": "Eigna Labs",
                "org_sector": "technology",
                "cloud_plan": "unlimited",
                "user": {
                    "id": "usr_owner_1",
                    "email": "owner@example.com",
                    "name": "Alex",
                    "role": "admin"
                },
                "memberships": []
            }
        }"#;
        let cookies = ["__Host-eigna=tok_unlimited; Path=/; HttpOnly; Secure"];
        let outcome = parse_handoff_exchange_response(200, handoff_unlimited, &cookies).unwrap();
        match outcome {
            HandoffExchangeOutcome::Complete {
                account,
                session_cookie,
                cloud_plan,
            } => {
                assert_eq!(account.email, "owner@example.com");
                assert_eq!(
                    session_cookie.as_deref(),
                    Some("__Host-eigna=tok_unlimited")
                );
                assert_eq!(cloud_plan, Some(CloudPlanTier::Unlimited));
            }
            other => panic!("expected Complete with Unlimited plan, got {other:?}"),
        }

        // Recorded shape from GET /auth/session and POST /auth/switch-org with top-level cloud_plan.
        let switch_unlimited = r#"{
            "org_id": "org_eigna_labs",
            "org_slug": "eigna-labs",
            "org_display_name": "Eigna Labs",
            "org_sector": "technology",
            "cloud_plan": "unlimited",
            "user": {
                "id": "usr_owner_1",
                "email": "owner@example.com",
                "name": "Alex",
                "role": "admin"
            },
            "memberships": []
        }"#;
        let (acc, plan) = parse_session_response_with_plan(switch_unlimited).unwrap();
        assert_eq!(acc.org_slug, "eigna-labs");
        assert_eq!(plan, Some(CloudPlanTier::Unlimited));

        // Recorded shape when grant expired or org is free (cloud_plan omitted).
        let switch_free = r#"{
            "org_id": "org_free",
            "org_slug": "free-org",
            "org_display_name": "Free Org",
            "org_sector": "technology",
            "user": {
                "id": "usr_member_1",
                "email": "member@example.com",
                "name": "Member",
                "role": "member"
            },
            "memberships": []
        }"#;
        let (free_acc, free_plan) = parse_session_response_with_plan(switch_free).unwrap();
        assert_eq!(free_acc.org_slug, "free-org");
        assert_eq!(free_plan, None);
    }

    #[test]
    fn builds_reply_quotes_for_user_and_bot_messages_and_formats_outbound_prompt() {
        let long_text = format!("  First line\n\nSecond line {}  ", "word ".repeat(40));
        let bot_msg = ChatMessage {
            id: "m-10".into(),
            role: "assistant".into(),
            content: long_text,
            timestamp: "Now".into(),
            engine_label: None,
            routing_receipt: None,
            reasoning_content: None,
            handoffs: Vec::new(),
            sender_bot_id: None,
            generated_media: None,
            attached_image_paths: Vec::new(),
            reply_to: None,
        };
        let bot_quote = build_reply_quote(&bot_msg, "Eigna");
        assert_eq!(bot_quote.message_id, "m-10");
        assert_eq!(bot_quote.sender_label, "Eigna");
        assert!(!bot_quote.preview.contains('\n'));
        assert!(bot_quote.preview.chars().count() <= MAX_REPLY_PREVIEW_CHARS);
        assert!(bot_quote.preview.ends_with('…'));

        let user_img_msg = ChatMessage {
            id: "m-11".into(),
            role: "user".into(),
            content: "   ".into(),
            timestamp: "Now".into(),
            engine_label: None,
            routing_receipt: None,
            reasoning_content: None,
            handoffs: Vec::new(),
            sender_bot_id: None,
            generated_media: None,
            attached_image_paths: vec!["/tmp/photo.png".into()],
            reply_to: None,
        };
        let user_quote = build_reply_quote(&user_img_msg, "Eigna");
        assert_eq!(user_quote.sender_label, "You");
        assert_eq!(user_quote.preview, "Image");

        let video_msg = ChatMessage {
            id: "m-12".into(),
            role: "assistant".into(),
            content: String::new(),
            timestamp: "Now".into(),
            engine_label: None,
            routing_receipt: None,
            reasoning_content: None,
            handoffs: Vec::new(),
            sender_bot_id: None,
            generated_media: Some(GeneratedMediaAsset {
                kind: GeneratedMediaKind::Video,
                path: "/tmp/out.mp4".into(),
                size: "480x832".into(),
                seconds: Some(3),
                prompt: "Ocean".into(),
                model_id: "video-studio".into(),
                poster_path: None,
                preview_frames: Vec::new(),
            }),
            attached_image_paths: Vec::new(),
            reply_to: None,
        };
        assert_eq!(build_reply_quote(&video_msg, "Studio").preview, "Video");

        assert_eq!(
            format_prompt_with_reply("Make it warmer", Some(&user_quote)),
            "Replying to You: \"Image\"\n\nMake it warmer"
        );
        assert_eq!(format_prompt_with_reply("Plain", None), "Plain");

        // Backward-compatible JSON deserialization when `reply_to` is omitted in older records.
        let legacy_json = r#"{"id":"m-1","role":"user","content":"Hello","timestamp":"Now"}"#;
        let parsed: ChatMessage = serde_json::from_str(legacy_json).expect("legacy parse");
        assert_eq!(parsed.reply_to, None);

        // Roundtrip with `reply_to` populated.
        let mut with_reply = parsed;
        with_reply.reply_to = Some(bot_quote.clone());
        let encoded = serde_json::to_string(&with_reply).expect("encode with reply");
        let decoded: ChatMessage = serde_json::from_str(&encoded).expect("decode with reply");
        assert_eq!(decoded.reply_to, Some(bot_quote));
    }

    #[test]
    fn maps_401_session_errors_to_friendly_reconnect_message() {
        let raw_401_body = r#"{"error":{"code":"unauthorized"}}"#;
        for ctx in [
            "Eigna models returned an error",
            "Could not switch company workspace",
            "Eigna session returned an error",
        ] {
            let msg = format_eigna_session_http_error(ctx, 401, raw_401_body);
            assert_eq!(msg, EIGNA_SESSION_EXPIRED_MSG);
            assert!(!msg.contains("unauthorized"));
            assert!(!msg.contains("HTTP 401"));
            assert!(is_eigna_session_expired_error(&msg));
        }

        let err_503 = format_eigna_session_http_error("Eigna models returned an error", 503, "");
        assert!(!is_eigna_session_expired_error(&err_503));
        assert!(err_503.contains("HTTP 503"));
    }

    #[test]
    fn bot_handoff_event_deserializes_v011_json_without_transport_or_latency() {
        let legacy_v011 = r#"{
            "id": "h-legacy-1",
            "fromBotId": "cw-general",
            "fromBotName": "Eigna",
            "toBotId": "cw-coding",
            "toName": "Coding Bot",
            "kind": "botToBot",
            "status": "completed",
            "summary": "Reviewed patch."
        }"#;
        let parsed: BotHandoffEvent = serde_json::from_str(legacy_v011).expect("v0.11 parse");
        assert_eq!(parsed.transport_label, None);
        assert_eq!(parsed.elapsed_ms, None);
        assert_eq!(parsed.kind, HandoffKind::BotToBot);

        let mut v012 = parsed;
        v012.transport_label = Some("ACP · eigna://bot/cw-coding".into());
        v012.elapsed_ms = Some(318);
        let encoded = serde_json::to_string(&v012).unwrap();
        let decoded: BotHandoffEvent = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.transport_label.as_deref(),
            Some("ACP · eigna://bot/cw-coding")
        );
        assert_eq!(decoded.elapsed_ms, Some(318));
    }

    #[test]
    fn org_brand_theme_validates_hex_and_round_trips_get_put_conflict_and_forbidden() {
        use crate::cloud_vms::{CloudHttpRequest, CloudHttpResponse, CloudHttpTransport};
        use std::collections::VecDeque;
        use std::sync::Mutex;

        struct MockThemeTransport {
            responses: Mutex<VecDeque<CloudHttpResponse>>,
            recorded: Mutex<Vec<CloudHttpRequest>>,
        }
        impl CloudHttpTransport for MockThemeTransport {
            fn send(&self, req: &CloudHttpRequest) -> Result<CloudHttpResponse, String> {
                self.recorded.lock().unwrap().push(req.clone());
                self.responses
                    .lock()
                    .unwrap()
                    .pop_front()
                    .ok_or_else(|| "no mock response".into())
            }
        }

        let edel = BrandThemePalette {
            primary: "#041914".into(),
            accent: "#A8FAD1".into(),
            bg: "#FFFFFF".into(),
        };
        let norm = edel.validated().unwrap();
        assert_eq!(norm.primary, "#041914");
        assert_eq!(norm.accent, "#a8fad1");
        assert_eq!(norm.bg, "#ffffff");
        assert!(normalize_hex_color("#xyz123").is_err());
        assert!(normalize_hex_color("#12345").is_err());

        let transport = MockThemeTransport {
            responses: Mutex::new(VecDeque::from(vec![
                CloudHttpResponse {
                    status: 200,
                    body: r##"{"org_id":"org-helvetia","theme":{"primary":"#041914","accent":"#a8fad1","bg":"#ffffff"}}"##.into(),
                },
                CloudHttpResponse {
                    status: 200,
                    body: r##"{"org_id":"org-helvetia","theme":{"primary":"#050505","accent":"#dfe3e6","bg":"#f5f6f7"}}"##.into(),
                },
                CloudHttpResponse {
                    status: 409,
                    body: r#"{"error":{"code":"theme_conflict"}}"#.into(),
                },
                CloudHttpResponse {
                    status: 403,
                    body: r#"{"error":{"code":"forbidden"}}"#.into(),
                },
            ])),
            recorded: Mutex::new(Vec::new()),
        };

        let fetched = fetch_org_brand_theme_with_transport(
            "https://api.eigna.ai",
            "__Host-eigna=test-cookie",
            &transport,
        )
        .unwrap();
        assert_eq!(fetched.org_id, "org-helvetia");
        assert_eq!(fetched.theme, Some(norm.clone()));

        let bsns = BrandThemePalette {
            primary: "#050505".into(),
            accent: "#DFE3E6".into(),
            bg: "#F5F6F7".into(),
        };
        let saved = put_org_brand_theme_with_transport(
            "https://api.eigna.ai",
            "__Host-eigna=test-cookie",
            Some(&bsns),
            fetched.theme.as_ref(),
            &transport,
        )
        .unwrap();
        assert_eq!(
            saved.theme.as_ref().map(|t| t.accent.as_str()),
            Some("#dfe3e6")
        );

        let conflict = put_org_brand_theme_with_transport(
            "https://api.eigna.ai",
            "__Host-eigna=test-cookie",
            None,
            Some(&norm),
            &transport,
        );
        assert_eq!(conflict, Err(OrgThemeError::Conflict));

        let forbidden = put_org_brand_theme_with_transport(
            "https://api.eigna.ai",
            "__Host-eigna=test-cookie",
            None,
            None,
            &transport,
        );
        assert_eq!(forbidden, Err(OrgThemeError::Forbidden));

        let reqs = transport.recorded.lock().unwrap();
        assert_eq!(reqs.len(), 4);
        assert_eq!(reqs[0].method, "GET");
        assert_eq!(reqs[0].url, "https://api.eigna.ai/v1/settings/theme");
        assert!(reqs[0]
            .headers
            .iter()
            .any(|(k, v)| k == "Cookie" && v == "__Host-eigna=test-cookie"));
        assert!(!reqs[0].headers.iter().any(|(k, _)| k == "Authorization"));

        assert_eq!(reqs[1].method, "PUT");
        let put_body: serde_json::Value =
            serde_json::from_slice(reqs[1].body.as_deref().unwrap()).unwrap();
        assert_eq!(put_body["theme"]["accent"], "#dfe3e6");
        assert_eq!(put_body["expected"]["primary"], "#041914");
    }

    #[test]
    fn parses_cloud_billing_status_trial_pill_and_stripe_portal_with_recorded_mocks() {
        use crate::cloud_vms::{
            CloudGatewayAuth, CloudHttpRequest, CloudHttpResponse, CloudHttpTransport,
        };
        use std::collections::VecDeque;
        use std::sync::Mutex;

        struct QueueTransport {
            responses: Mutex<VecDeque<CloudHttpResponse>>,
            recorded: Mutex<Vec<CloudHttpRequest>>,
        }
        impl CloudHttpTransport for QueueTransport {
            fn send(&self, req: &CloudHttpRequest) -> Result<CloudHttpResponse, String> {
                self.recorded.lock().unwrap().push(req.clone());
                Ok(self.responses.lock().unwrap().pop_front().unwrap())
            }
        }

        let auth = CloudGatewayAuth {
            session_cookie: Some("__Host-eigna=mock-session".into()),
            api_key: None,
            delegation_token: None,
        };
        let transport = QueueTransport {
            responses: Mutex::new(VecDeque::from(vec![
                CloudHttpResponse {
                    status: 200,
                    body: r#"{"org_id":"org-acme","plan":"pro","display_name":"Pro Cloud","is_unlimited":false,"is_trial":true,"grant_source":"trial","trial_ends_at":"2027-01-08T00:00:00Z","trial_days_remaining":30,"has_stripe_billing":true}"#.into(),
                },
                CloudHttpResponse {
                    status: 200,
                    body: r#"{"portal_url":"https://billing.stripe.com/p/session/test_live_123"}"#.into(),
                },
                CloudHttpResponse {
                    status: 404,
                    body: r#"{"error":"no_stripe_customer"}"#.into(),
                },
            ])),
            recorded: Mutex::new(Vec::new()),
        };

        let status =
            fetch_cloud_billing_status_with_transport("https://api.eigna.ai", &auth, &transport)
                .unwrap();
        assert!(status.is_trial);
        assert_eq!(status.trial_days_remaining, Some(30));
        assert_eq!(status.trial_end_date_short(), Some("2027-01-08"));
        assert_eq!(
            status.trial_pill_label().as_deref(),
            Some("Pro Trial · 30d left")
        );
        assert!(status.has_stripe_billing);
        assert_eq!(status.effective_plan_tier(), Some(CloudPlanTier::ProCloud));

        let portal = create_cloud_billing_portal_with_transport(
            "https://api.eigna.ai",
            &auth,
            Some("https://bots.eigna.ai"),
            &transport,
        )
        .unwrap();
        assert_eq!(
            portal.portal_url,
            "https://billing.stripe.com/p/session/test_live_123"
        );

        let missing_err = create_cloud_billing_portal_with_transport(
            "https://api.eigna.ai",
            &auth,
            None,
            &transport,
        )
        .unwrap_err();
        assert!(missing_err.contains("No linked Stripe billing profile"));

        let reqs = transport.recorded.lock().unwrap();
        assert_eq!(reqs[0].method, "GET");
        assert_eq!(reqs[0].url, "https://api.eigna.ai/v1/billing/cloud/status");
        assert_eq!(reqs[1].method, "POST");
        assert_eq!(reqs[1].url, "https://api.eigna.ai/v1/billing/cloud/portal");
        let body_json: serde_json::Value =
            serde_json::from_slice(reqs[1].body.as_deref().unwrap()).unwrap();
        assert_eq!(body_json["return_url"], "https://bots.eigna.ai");
    }

    #[test]
    fn syncs_247_cloud_bot_routines_crud_run_and_overnight_history_with_recorded_mocks() {
        use crate::cloud_vms::{
            CloudGatewayAuth, CloudHttpRequest, CloudHttpResponse, CloudHttpTransport,
        };
        use crate::routines::{merge_cloud_routines, RoutineChannel, RoutineSummary};
        use std::collections::VecDeque;
        use std::sync::Mutex;

        struct QueueTransport {
            responses: Mutex<VecDeque<CloudHttpResponse>>,
            recorded: Mutex<Vec<CloudHttpRequest>>,
        }
        impl CloudHttpTransport for QueueTransport {
            fn send(&self, req: &CloudHttpRequest) -> Result<CloudHttpResponse, String> {
                self.recorded.lock().unwrap().push(req.clone());
                Ok(self.responses.lock().unwrap().pop_front().unwrap())
            }
        }

        let auth = CloudGatewayAuth {
            session_cookie: Some("__Host-eigna=mock-session".into()),
            api_key: None,
            delegation_token: None,
        };
        let transport = QueueTransport {
            responses: Mutex::new(VecDeque::from(vec![
                CloudHttpResponse {
                    status: 200,
                    body: r#"{"id":"rtn-overnight","bot_id":"cw-general","bot_name":"Orchestrator Bot","group_id":null,"title":"Inbox digest","instruction":"Summarize overnight inbox","cron":"0 8 * * *","interval_minutes":null,"timezone":"Europe/Madrid","enabled":true,"run_when_offline":true,"model":"eigna-base","target_vm_id":null,"last_run_at":null,"last_run_status":null,"last_output_preview":null,"next_run_at":"2026-12-10T07:00:00Z","updated_at":"2026-12-09T01:00:00Z"}"#.into(),
                },
                CloudHttpResponse {
                    status: 200,
                    body: r#"{"object":"list","data":[{"id":"rtn-overnight","bot_id":"cw-general","bot_name":"Orchestrator Bot","group_id":null,"title":"Inbox digest","instruction":"Summarize overnight inbox","cron":"0 8 * * *","interval_minutes":null,"timezone":"Europe/Madrid","enabled":true,"run_when_offline":true,"model":"eigna-base","target_vm_id":null,"last_run_at":"2026-12-09T07:00:02Z","last_run_status":"succeeded","last_output_preview":"3 new client emails summarized.","next_run_at":"2026-12-10T07:00:00Z","updated_at":"2026-12-09T07:00:02Z"}]}"#.into(),
                },
                CloudHttpResponse {
                    status: 200,
                    body: r#"{"run_id":"run-1","routine_id":"rtn-overnight","bot_id":"cw-general","bot_name":"Orchestrator Bot","group_id":null,"title":"Inbox digest","trigger":"manual","status":"succeeded","model":"eigna-base","output":"Full overnight summary","output_preview":"3 new client emails summarized.","error_code":null,"duration_ms":840,"ran_at":"2026-12-09T07:00:02Z"}"#.into(),
                },
                CloudHttpResponse {
                    status: 200,
                    body: r#"{"object":"list","data":[{"run_id":"run-1","routine_id":"rtn-overnight","bot_id":"cw-general","bot_name":"Orchestrator Bot","group_id":null,"title":"Inbox digest","trigger":"scheduled","status":"succeeded","model":"eigna-base","output":"Full overnight summary","output_preview":"3 new client emails summarized.","error_code":null,"duration_ms":840,"ran_at":"2026-12-09T07:00:02Z"}]}"#.into(),
                },
                CloudHttpResponse {
                    status: 200,
                    body: r#"{"deleted":true,"id":"rtn-overnight"}"#.into(),
                },
            ])),
            recorded: Mutex::new(Vec::new()),
        };

        let local_rtn = RoutineSummary {
            id: "rtn-overnight".into(),
            agent_id: "cw-general".into(),
            bot_id: Some("cw-general".into()),
            group_id: None,
            schedule: "Daily 8:00 (0 8 * * *)".into(),
            cron: Some("0 8 * * *".into()),
            interval_minutes: None,
            timezone: "Europe/Madrid".into(),
            instruction: "Summarize overnight inbox".into(),
            title: Some("Inbox digest".into()),
            channel: RoutineChannel {
                id: "conv-1".into(),
                name: Some("Orchestrator Bot".into()),
                title: None,
                gone: false,
            },
            enabled: true,
            run_when_offline: true,
            cloud_synced: false,
            target_vm_id: None,
            next_run_at: "Next slot".into(),
            last_run: None,
            last_run_epoch_secs: None,
            last_summary: None,
        };
        let payload = local_rtn.to_cloud_upsert("Orchestrator Bot", "eigna-base");
        let saved = upsert_cloud_bot_routine_with_transport(
            "https://api.eigna.ai",
            &auth,
            "rtn-overnight",
            &payload,
            &transport,
        )
        .unwrap();
        assert!(saved.run_when_offline);
        assert_eq!(saved.next_run_at.as_deref(), Some("2026-12-10T07:00:00Z"));

        let listed =
            list_cloud_bot_routines_with_transport("https://api.eigna.ai", &auth, &transport)
                .unwrap();
        let mut local_vec = vec![local_rtn];
        let merged = merge_cloud_routines(&mut local_vec, listed, &[]);
        assert_eq!(merged, 1);
        assert!(local_vec[0].cloud_synced);
        assert_eq!(
            local_vec[0].last_summary.as_deref(),
            Some("3 new client emails summarized.")
        );

        let ran = run_cloud_bot_routine_with_transport(
            "https://api.eigna.ai",
            &auth,
            "rtn-overnight",
            &transport,
        )
        .unwrap();
        assert_eq!(ran.status, "succeeded");
        assert_eq!(ran.duration_ms, 840);

        let runs = list_cloud_bot_routine_runs_with_transport(
            "https://api.eigna.ai",
            &auth,
            Some("rtn-overnight"),
            Some(20),
            &transport,
        )
        .unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].trigger, "scheduled");

        let deleted = delete_cloud_bot_routine_with_transport(
            "https://api.eigna.ai",
            &auth,
            "rtn-overnight",
            &transport,
        )
        .unwrap();
        assert!(deleted.deleted);

        let reqs = transport.recorded.lock().unwrap();
        assert_eq!(reqs[0].method, "PUT");
        assert_eq!(
            reqs[0].url,
            "https://api.eigna.ai/v1/bots/routines/rtn-overnight"
        );
        assert_eq!(reqs[1].method, "GET");
        assert_eq!(reqs[1].url, "https://api.eigna.ai/v1/bots/routines");
        assert_eq!(reqs[2].method, "POST");
        assert_eq!(
            reqs[2].url,
            "https://api.eigna.ai/v1/bots/routines/rtn-overnight/run"
        );
        assert_eq!(reqs[3].method, "GET");
        assert_eq!(
            reqs[3].url,
            "https://api.eigna.ai/v1/bots/routines/runs?routine_id=rtn-overnight&limit=20"
        );
        assert_eq!(reqs[4].method, "DELETE");
        assert_eq!(
            reqs[4].url,
            "https://api.eigna.ai/v1/bots/routines/rtn-overnight"
        );
    }

    #[test]
    fn build_provider_handoff_url_appends_known_providers_and_rejects_unknown() {
        assert_eq!(
            build_provider_handoff_url("https://app.eigna.ai/app?handoff_id=h_123", Some("google"))
                .unwrap(),
            "https://app.eigna.ai/app?handoff_id=h_123&provider=google"
        );
        assert_eq!(
            build_provider_handoff_url("https://app.eigna.ai/app", Some("Apple")).unwrap(),
            "https://app.eigna.ai/app?provider=apple"
        );
        assert_eq!(
            build_provider_handoff_url(
                "https://app.eigna.ai/app?handoff_id=h_123&return=main#done",
                Some("microsoft")
            )
            .unwrap(),
            "https://app.eigna.ai/app?handoff_id=h_123&return=main&provider=microsoft#done"
        );
        assert_eq!(
            build_provider_handoff_url(
                "https://app.eigna.ai/app?handoff_id=h_123",
                Some(" github ")
            )
            .unwrap(),
            "https://app.eigna.ai/app?handoff_id=h_123&provider=github"
        );
        assert_eq!(
            build_provider_handoff_url("https://app.eigna.ai/app?handoff_id=h_123", None).unwrap(),
            "https://app.eigna.ai/app?handoff_id=h_123"
        );
        assert_eq!(
            build_provider_handoff_url("https://app.eigna.ai/app?handoff_id=h_123", Some("   "))
                .unwrap(),
            "https://app.eigna.ai/app?handoff_id=h_123"
        );
        assert!(build_provider_handoff_url(
            "https://app.eigna.ai/app?handoff_id=h_123",
            Some("facebook")
        )
        .is_err());
        assert!(build_provider_handoff_url("   ", Some("google")).is_err());
    }

    #[test]
    fn is_ncm_model_detects_ncm_identifiers_versions_and_metadata_without_false_positives() {
        let mut base = ModelItem {
            id: "eigna-base".into(),
            name: "Eigna Base".into(),
            kind: "base".into(),
            status: "ready".into(),
            version: "v1".into(),
            auto_learning_units: 0,
            auto_learning_target: 100,
            tier: EignaModelTier::Base,
            business: None,
            variant: None,
            pack_kind: None,
            readiness: None,
            missing: Vec::new(),
            serving_state: None,
            protocol_uri: None,
            capabilities: None,
            hardware: None,
            base_models: Vec::new(),
        };
        assert!(!is_ncm_model(&base));

        let mut by_id = base.clone();
        by_id.id = "eigna-edel-mm-ncm-v1".into();
        assert!(is_ncm_model(&by_id));

        let mut by_version = base.clone();
        by_version.version = "v1-ncm-wsp-timesfm25".into();
        assert!(is_ncm_model(&by_version));

        let mut by_name = base.clone();
        by_name.name = "Edel NCM Specialist".into();
        assert!(is_ncm_model(&by_name));

        base.id = "eigna-finance-v1".into();
        base.name = "Finance Specialist".into();
        assert!(!is_ncm_model(&base));
    }

    #[test]
    fn resolve_base_models_parses_explicit_hardware_and_fallback_tags() {
        use gpui::AssetSource;

        let mk = |id: &str, version: &str, base_models: Vec<String>| ModelItem {
            id: id.into(),
            name: id.into(),
            kind: "company".into(),
            status: "ready".into(),
            version: version.into(),
            auto_learning_units: 0,
            auto_learning_target: 100,
            tier: EignaModelTier::Company,
            business: None,
            variant: None,
            pack_kind: None,
            readiness: None,
            missing: Vec::new(),
            serving_state: None,
            protocol_uri: None,
            capabilities: None,
            hardware: None,
            base_models,
        };

        // Explicit base_models takes precedence and dedupes case-insensitively.
        let explicit = mk(
            "eigna-edel-mm-ncm-v1",
            "v1-ncm-wsp-timesfm25",
            vec![
                "Gemma-4-E4B".into(),
                "TimesFM-2.5".into(),
                "gemma-4-e4b".into(),
            ],
        );
        assert_eq!(
            resolve_base_models(&explicit),
            vec!["Gemma-4-E4B".to_string(), "TimesFM-2.5".to_string()]
        );

        // hardware.base_models fallback when top-level base_models is empty.
        let mut from_hw = mk("eigna-finance-v2", "v2", Vec::new());
        from_hw.hardware = Some(ModelHardwareTelemetry {
            gpu_name: "NVIDIA H200".into(),
            machine_id: "node-1".into(),
            vram_used_gb: Some(24.0),
            vram_total_gb: 141.0,
            precision: "BF16".into(),
            bits_per_weight: 16.0,
            quantization: "bf16".into(),
            base_models: vec!["Qwen4-35B-A3B".into()],
        });
        assert_eq!(
            resolve_base_models(&from_hw),
            vec!["Qwen4-35B-A3B".to_string()]
        );

        // Inference from version/id when base_models is absent.
        assert_eq!(
            resolve_base_models(&mk("eigna-edel-mm-ncm-v1", "v1-gemma4-timesfm25", vec![])),
            vec!["Gemma-4".to_string(), "TimesFM-2.5".to_string()]
        );
        assert_eq!(
            resolve_base_models(&mk("eigna-coding-qwen4", "v1", vec![])),
            vec!["Qwen4-35B-A3B".to_string()]
        );
        assert_eq!(
            resolve_base_models(&mk("eigna-deepseek-v1", "v1", vec![])),
            vec!["DeepSeek".to_string()]
        );
        assert_eq!(
            resolve_base_models(&mk("eigna-kimi-v1", "v1", vec![])),
            vec!["Kimi".to_string()]
        );
        assert_eq!(
            resolve_base_models(&mk("eigna-ergo-v1", "v1", vec![])),
            vec!["Ergo".to_string()]
        );
        assert_eq!(
            resolve_base_models(&mk("eigna-glm-v1", "v1", vec![])),
            vec!["GLM".to_string()]
        );
        assert_eq!(
            resolve_base_models(&mk("eigna-muse-v1", "v1", vec![])),
            vec!["Muse".to_string()]
        );
        assert!(resolve_base_models(&mk("eigna-legal-v1", "v1.4", vec![])).is_empty());

        // JSON extraction supports top-level base_models and hardware.base_models fallback.
        let top_json = serde_json::json!({
            "id": "m1",
            "base_models": ["Qwen4-35B-A3B", "TimesFM-2.5"]
        });
        assert_eq!(
            extract_base_models_from_json(&top_json),
            vec!["Qwen4-35B-A3B".to_string(), "TimesFM-2.5".to_string()]
        );
        let hw_json = serde_json::json!({
            "id": "m2",
            "hardware": { "base_models": ["Gemma-4-E4B"] }
        });
        assert_eq!(
            extract_base_models_from_json(&hw_json),
            vec!["Gemma-4-E4B".to_string()]
        );

        // Family resolution + embedded SVG asset availability for every family.
        let cases = [
            ("Qwen4-35B-A3B", BaseModelFamily::Qwen),
            ("Gemma-4-E4B", BaseModelFamily::Gemma),
            ("TimesFM-2.5", BaseModelFamily::TimesFm),
            ("DeepSeek-V3", BaseModelFamily::DeepSeek),
            ("Kimi-K2", BaseModelFamily::Kimi),
            ("Ergo-2", BaseModelFamily::Ergo),
            ("GLM-4.5", BaseModelFamily::Glm),
            ("Muse-1", BaseModelFamily::Muse),
            ("Mistral-Large", BaseModelFamily::Mistral),
            ("Nemotron-70B", BaseModelFamily::Nvidia),
            ("Phi-4", BaseModelFamily::Microsoft),
            ("Custom-Model", BaseModelFamily::Generic),
        ];
        let assets = crate::theme::EmbeddedAssets;
        for (name, expected_family) in cases {
            let family = BaseModelFamily::from_base_model_name(name);
            assert_eq!(family, expected_family, "family mismatch for {name}");
            let icon = assets
                .load(family.icon_path())
                .expect("asset load")
                .unwrap_or_else(|| panic!("missing icon asset {}", family.icon_path()));
            assert!(!icon.is_empty());
        }
    }

    #[test]
    fn build_handoff_url_appends_switch_account_without_duplicating_or_breaking_fragment() {
        assert_eq!(
            build_handoff_url("https://app.eigna.ai/app?handoff_id=h_123", None, true).unwrap(),
            "https://app.eigna.ai/app?handoff_id=h_123&switch_account=1"
        );
        assert_eq!(
            build_handoff_url(
                "https://app.eigna.ai/app?handoff_id=h_123#done",
                Some("google"),
                true
            )
            .unwrap(),
            "https://app.eigna.ai/app?handoff_id=h_123&provider=google&switch_account=1#done"
        );
        assert_eq!(
            build_handoff_url(
                "https://app.eigna.ai/app?handoff_id=h_123&switch_account=1",
                None,
                true
            )
            .unwrap(),
            "https://app.eigna.ai/app?handoff_id=h_123&switch_account=1"
        );
        assert_eq!(
            build_handoff_url("https://app.eigna.ai/app", None, true).unwrap(),
            "https://app.eigna.ai/app?switch_account=1"
        );
    }

    #[test]
    fn session_memberships_preserve_org_logo_url_and_default_to_none() {
        let json = r#"{
            "object": "auth.handoff.session",
            "session": {
                "org_id": "org_acme",
                "org_slug": "acme",
                "org_display_name": "Acme Corp",
                "org_logo_url": "  /tmp/acme.png  ",
                "user": {
                    "id": "usr_1",
                    "email": "alex@acme.example",
                    "name": "Alex",
                    "role": "owner"
                },
                "memberships": [
                    {
                        "org_id": "org_acme",
                        "org_slug": "acme",
                        "org_display_name": "Acme Corp",
                        "logo_url": "/tmp/acme-brand.png",
                        "role": "owner"
                    },
                    {
                        "org_id": "org_eigna",
                        "org_slug": "eigna",
                        "org_display_name": "Eigna",
                        "role": "member"
                    }
                ]
            }
        }"#;
        let outcome = parse_handoff_exchange_response(200, json, &[]).unwrap();
        match outcome {
            HandoffExchangeOutcome::Complete { account, .. } => {
                assert_eq!(account.active_org_logo_url(), Some("/tmp/acme-brand.png"));
                assert_eq!(
                    account.memberships[0].logo_url(),
                    Some("/tmp/acme-brand.png")
                );
                assert_eq!(account.memberships[1].logo_url(), None);
            }
            other => panic!("expected Complete, got {other:?}"),
        }
    }
}
