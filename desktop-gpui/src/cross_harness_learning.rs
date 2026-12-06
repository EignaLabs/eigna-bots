//! Cross-Harness Auto-Learning Capture (`collector` -> encrypted Bucket -> next version `v(n+1)`).
//!
//! Private work stays inside Eigna while public tasks can run through external harnesses
//! (Claude Code, Codex, AGY, Gemini CLI, OpenCode, Cursor, OpenAI, Anthropic, Google Gemini,
//! OpenRouter) in one unified interface behind Eigna's deterministic Privacy Firewall.
//!
//! When an external harness finishes a turn, this module:
//! 1. Scrubs prompt and reply locally through the deterministic Privacy Firewall (`[EIGNA_*]`),
//!    redacting secrets, tokens, PII, and local filesystem paths so zero raw secrets are stored.
//! 2. Computes the mandatory sharing label (`shareable: false` by default with explicit reason).
//! 3. Appends a structured `LearningObservation` tagged for next-version own-weight specialist training
//!    (`v(n+1)`) to `~/.config/eigna/learning-observations.jsonl` (never stuffed into prompt memory).
//! 4. Dispatches queued observations asynchronously to Eigna's encrypted Bucket endpoint when online,
//!    keeping failed uploads safely queued for retry without blocking chat.

use crate::api::{
    DEFAULT_EIGNA_MODEL_ID, EIGNA_ORIGIN_HEADER_VALUE, EIGNA_PROTOCOL_HEADER,
    EIGNA_PROTOCOL_HEADER_VALUE,
};
use crate::pq_vault::write_private_file_0600;
use crate::privacy_shield::{scan_prompt, FindingCategory, ShieldVerdict};
use crate::storage::home_dir;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const ROUTING_LANE_PUBLIC_EXTERNAL: &str = "public_external_harness";
pub const TRAINING_PIPELINE_V_NEXT: &str = "own_weights_v_next";
pub const COLLECTOR_BUCKET_PATH: &str = "/v1/collector/bucket";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearningObservation {
    pub id: String,
    pub org_id: String,
    pub target_eigna_model_id: String,
    pub source_harness: String,
    pub scrubbed_prompt: String,
    pub scrubbed_response: String,
    pub routing_lane: String,
    #[serde(default = "default_training_pipeline")]
    pub training_pipeline: String,
    pub shareable: bool,
    pub sharing_reason: String,
    pub accepted: bool,
    #[serde(default)]
    pub skipped: bool,
    #[serde(default)]
    pub synced: bool,
    #[serde(default)]
    pub redaction_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    pub created_at: String,
}

fn default_training_pipeline() -> String {
    TRAINING_PIPELINE_V_NEXT.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrubbedText {
    pub text: String,
    pub redaction_count: usize,
    pub had_secrets: bool,
    pub had_personal_or_path: bool,
    pub verdict: ShieldVerdict,
}

/// Runs deterministic Privacy Firewall redaction over text:
/// - All `privacy_shield::scan_prompt` categories (PEM keys, prefixed API keys, hex keys,
///   emails, SSNs, IBANs, payment cards, phone numbers, MRNs -> `[EIGNA_*_N]`).
/// - Bearer / JWT tokens (`[EIGNA_TOKEN_N]`) and inline key/password assignments (`[EIGNA_SECRET_N]`).
/// - Local user home & config filesystem paths (`[EIGNA_PATH_N]`).
pub fn scrub_for_learning(input: &str) -> ScrubbedText {
    let verdict = scan_prompt(input);
    let mut text = verdict.redacted_text.clone();
    let mut extra_redactions = 0usize;
    let mut had_secrets = verdict.has_category(FindingCategory::SecretsAndCredentials);
    let mut had_personal_or_path = verdict.has_category(FindingCategory::Pii);

    // 1. Redact Bearer tokens and JWT-like tokens (`eyJ...`).
    let (after_tokens, token_hits) = redact_tokens(&text);
    text = after_tokens;
    if token_hits > 0 {
        extra_redactions += token_hits;
        had_secrets = true;
    }

    // 2. Redact inline secret/password/token key=value assignments.
    let (after_kv, kv_hits) = redact_secret_assignments(&text);
    text = after_kv;
    if kv_hits > 0 {
        extra_redactions += kv_hits;
        had_secrets = true;
    }

    // 3. Redact local filesystem paths (`/Users/...`, `/home/...`, `C:\Users\...`, `~/.config/...`, `~/.ssh/...`).
    let (after_paths, path_hits) = redact_local_paths(&text);
    text = after_paths;
    if path_hits > 0 {
        extra_redactions += path_hits;
        had_personal_or_path = true;
    }

    ScrubbedText {
        text,
        redaction_count: verdict.redacted_count() + extra_redactions,
        had_secrets,
        had_personal_or_path,
        verdict,
    }
}

fn is_path_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'/' | b'\\' | b'.' | b'_' | b'-' | b'~' | b':')
}

fn is_token_value_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+' | b'/' | b'=')
}

fn redact_tokens(input: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        // Check `Bearer <token>` (case-insensitive ASCII prefix on raw bytes so multi-byte
        // UTF-8 sequences crossing `i + 7` never panic on char boundaries).
        if i + 7 <= bytes.len() && bytes[i..i + 7].eq_ignore_ascii_case(b"bearer ") {
            let mut val_start = i + 7;
            while val_start < bytes.len() && bytes[val_start] == b' ' {
                val_start += 1;
            }
            if val_start < bytes.len() && !bytes[val_start..].starts_with(b"[EIGNA_") {
                let mut end = val_start;
                while end < bytes.len() && is_token_value_char(bytes[end]) {
                    end += 1;
                }
                if end.saturating_sub(val_start) >= 12 {
                    count += 1;
                    out.push_str(&input[i..val_start]);
                    out.push_str(&format!("[EIGNA_TOKEN_{count}]"));
                    i = end;
                    continue;
                }
            }
        }

        // Check raw JWT (`eyJ...` with two dots)
        if bytes[i..].starts_with(b"eyJ") && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let mut end = i + 3;
            let mut dots = 0usize;
            while end < bytes.len() && is_token_value_char(bytes[end]) {
                if bytes[end] == b'.' {
                    dots += 1;
                }
                end += 1;
            }
            if dots >= 2 && end.saturating_sub(i) >= 24 {
                count += 1;
                out.push_str(&format!("[EIGNA_TOKEN_{count}]"));
                i = end;
                continue;
            }
        }

        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    (out, count)
}

fn redact_secret_assignments(input: &str) -> (String, usize) {
    let markers = [
        "api_key=",
        "apikey=",
        "secret_key=",
        "access_token=",
        "auth_token=",
        "password=",
        "passwd=",
        "private_key=",
        "client_secret=",
    ];
    let lower = input.to_ascii_lowercase();
    let lower_bytes = lower.as_bytes();
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        let matched = markers
            .iter()
            .find(|m| lower_bytes[i..].starts_with(m.as_bytes()));
        if let Some(marker) = matched {
            let val_start = i + marker.len();
            if val_start < bytes.len() && !bytes[val_start..].starts_with(b"[EIGNA_") {
                let quote = bytes
                    .get(val_start)
                    .copied()
                    .filter(|&b| b == b'"' || b == b'\'');
                let mut end = if quote.is_some() {
                    val_start + 1
                } else {
                    val_start
                };
                while end < bytes.len() {
                    let b = bytes[end];
                    if let Some(q) = quote {
                        if b == q {
                            end += 1;
                            break;
                        }
                    } else if b.is_ascii_whitespace()
                        || matches!(b, b';' | b',' | b')' | b']' | b'}')
                    {
                        break;
                    }
                    end += 1;
                }
                while end < bytes.len() && !input.is_char_boundary(end) {
                    end += 1;
                }
                let raw_len = end.saturating_sub(val_start);
                if raw_len >= 4 {
                    count += 1;
                    out.push_str(&input[i..val_start]);
                    out.push_str(&format!("[EIGNA_SECRET_KV_{count}]"));
                    i = end;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    (out, count)
}

fn redact_local_paths(input: &str) -> (String, usize) {
    let prefixes = [
        "/Users/",
        "/home/",
        "/private/var/",
        "C:\\Users\\",
        "c:\\Users\\",
        "~/.ssh/",
        "~/.config/",
        "~/.aws/",
        "~/.gnupg/",
    ];
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        let matched_prefix = prefixes
            .iter()
            .find(|p| bytes[i..].starts_with(p.as_bytes()));
        if let Some(prefix) = matched_prefix {
            let boundary_ok = i == 0
                || !bytes[i - 1].is_ascii_alphanumeric()
                    && bytes[i - 1] != b'/'
                    && bytes[i - 1] != b'\\';
            if boundary_ok {
                let mut end = i + prefix.len();
                while end < bytes.len() && is_path_char(bytes[end]) {
                    end += 1;
                }
                while end > i + prefix.len() && matches!(bytes[end - 1], b'.' | b':' | b',' | b')')
                {
                    end -= 1;
                }
                if end > i + prefix.len() {
                    count += 1;
                    out.push_str(&format!("[EIGNA_PATH_{count}]"));
                    i = end;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    (out, count)
}

/// Computes the mandatory sharing label (`shareable`, `sharing_reason`) per AGENTS.md:
/// - Items about a person / PII / local paths -> never shareable.
/// - Items in licensed kinds (cybersecurity, biomedicine, clinical medical) -> never shareable.
/// - Private org workspace items -> `shareable: false` by default with explicit reason.
pub fn compute_sharing_label(
    prompt_scrubbed: &ScrubbedText,
    response_scrubbed: &ScrubbedText,
    org_id: &str,
) -> (bool, String) {
    let combined_lower = format!(
        "{}\n{}",
        prompt_scrubbed.text.to_ascii_lowercase(),
        response_scrubbed.text.to_ascii_lowercase()
    );

    if prompt_scrubbed
        .verdict
        .has_category(FindingCategory::MedicalPhi)
        || response_scrubbed
            .verdict
            .has_category(FindingCategory::MedicalPhi)
        || combined_lower.contains("biomedic")
        || combined_lower.contains("genomic")
        || combined_lower.contains("clinical trial")
        || combined_lower.contains("patient")
        || combined_lower.contains("radiology")
    {
        return (
            false,
            "licensed_clinical_or_biomedicine_non_shareable".into(),
        );
    }

    if combined_lower.contains("pentest")
        || combined_lower.contains("exploit")
        || combined_lower.contains("zero-day")
        || combined_lower.contains("cybersecurity")
        || combined_lower.contains("red team")
    {
        return (false, "licensed_cybersecurity_non_shareable".into());
    }

    if prompt_scrubbed.had_secrets || response_scrubbed.had_secrets {
        return (false, "contains_redacted_secrets_non_shareable".into());
    }

    if prompt_scrubbed.had_personal_or_path || response_scrubbed.had_personal_or_path {
        return (
            false,
            "contains_personal_or_local_path_non_shareable".into(),
        );
    }

    if prompt_scrubbed
        .verdict
        .has_category(FindingCategory::LegalPrivileged)
        || prompt_scrubbed
            .verdict
            .has_category(FindingCategory::CapitalWeb3)
    {
        return (false, "regulated_org_domain_non_shareable".into());
    }

    let clean_org = org_id.trim();
    if clean_org.is_empty() || clean_org == "local" {
        (false, "private_workspace_default_non_shareable".into())
    } else {
        (false, "private_org_workspace_non_shareable".into())
    }
}

pub struct CaptureTurnInput<'a> {
    pub org_id: &'a str,
    pub target_eigna_model_id: &'a str,
    pub source_harness: &'a str,
    pub raw_prompt: &'a str,
    pub raw_response: &'a str,
    pub message_id: Option<&'a str>,
}

/// Captures a completed external-harness turn as a Privacy-Firewall-scrubbed `LearningObservation`
/// queued for next-version own-weight specialist training (`v(n+1)`).
/// Returns `None` if capture is disabled, if the turn ran on Eigna's own model, or if content is empty.
pub fn capture_external_harness_turn(
    capture_enabled: bool,
    target_is_external_harness: bool,
    input: CaptureTurnInput<'_>,
) -> Option<LearningObservation> {
    if !capture_enabled || !target_is_external_harness {
        return None;
    }
    let prompt_clean = input.raw_prompt.trim();
    let response_clean = input.raw_response.trim();
    if prompt_clean.is_empty() || response_clean.is_empty() {
        return None;
    }

    let prompt_scrubbed = scrub_for_learning(prompt_clean);
    let response_scrubbed = scrub_for_learning(response_clean);
    let (shareable, sharing_reason) =
        compute_sharing_label(&prompt_scrubbed, &response_scrubbed, input.org_id);

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let target_model = if input.target_eigna_model_id.trim().is_empty() {
        DEFAULT_EIGNA_MODEL_ID
    } else {
        input.target_eigna_model_id.trim()
    };
    let org_id = if input.org_id.trim().is_empty() {
        "local-workspace"
    } else {
        input.org_id.trim()
    };

    Some(LearningObservation {
        id: format!("obs-{now_ms}-{}", prompt_scrubbed.text.len()),
        org_id: org_id.to_string(),
        target_eigna_model_id: target_model.to_string(),
        source_harness: input.source_harness.trim().to_string(),
        scrubbed_prompt: prompt_scrubbed.text,
        scrubbed_response: response_scrubbed.text,
        routing_lane: ROUTING_LANE_PUBLIC_EXTERNAL.to_string(),
        training_pipeline: TRAINING_PIPELINE_V_NEXT.to_string(),
        shareable,
        sharing_reason,
        accepted: false,
        skipped: false,
        synced: false,
        redaction_count: prompt_scrubbed.redaction_count + response_scrubbed.redaction_count,
        message_id: input.message_id.map(str::to_string),
        created_at: format!("{now_ms}"),
    })
}

/// Default local queue path: `~/.config/eigna/learning-observations.jsonl`.
pub fn default_learning_queue_path() -> PathBuf {
    if let Ok(custom) = std::env::var("EIGNA_LEARNING_QUEUE_PATH") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    home_dir()
        .join(".config")
        .join("eigna")
        .join("learning-observations.jsonl")
}

/// Loads all queued `LearningObservation` lines from a JSONL file, ignoring malformed lines safely.
pub fn load_observations_jsonl(path: &Path) -> Vec<LearningObservation> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter_map(|line| serde_json::from_str::<LearningObservation>(line).ok())
        .collect()
}

/// Persists the entire `observations` queue atomically to `path` as JSONL (`0600` on Unix).
pub fn save_observations_jsonl(
    path: &Path,
    observations: &[LearningObservation],
) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid observation queue path: {}", path.display()))?;
    let mut payload = String::new();
    for obs in observations {
        let line = serde_json::to_string(obs)
            .map_err(|e| format!("Failed serializing learning observation: {e}"))?;
        payload.push_str(&line);
        payload.push('\n');
    }
    write_private_file_0600(parent, path, payload.as_bytes())
}

/// Appends one observation and saves atomically to `path`.
pub fn append_observation_jsonl(path: &Path, obs: &LearningObservation) -> Result<(), String> {
    let mut list = load_observations_jsonl(path);
    list.push(obs.clone());
    save_observations_jsonl(path, &list)
}

/// Clears all queued observations from `path`.
pub fn clear_observations_jsonl(path: &Path) -> Result<(), String> {
    if path.exists() {
        fs::remove_file(path)
            .map_err(|e| format!("Could not clear observation queue {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Counts active observations queued for next-version own-weight specialist training (`!skipped && !synced`).
pub fn queued_for_next_version_count(observations: &[LearningObservation]) -> usize {
    observations
        .iter()
        .filter(|o| !o.skipped && !o.synced)
        .count()
}

/// Counts accepted (high-signal) observations ready for next-version training.
pub fn accepted_observation_count(observations: &[LearningObservation]) -> usize {
    observations
        .iter()
        .filter(|o| o.accepted && !o.skipped)
        .count()
}

/// Updates feedback (`Useful for v(n+1)` or `Skip learning`) for an observation by observation ID or message ID.
pub fn set_observation_feedback(
    observations: &mut [LearningObservation],
    observation_or_msg_id: &str,
    accepted: bool,
    skipped: bool,
) -> Option<LearningObservation> {
    let found = observations.iter_mut().find(|o| {
        o.id == observation_or_msg_id || o.message_id.as_deref() == Some(observation_or_msg_id)
    })?;
    found.accepted = accepted;
    found.skipped = skipped;
    if accepted {
        // Re-queue accepted high-signal feedback if it had not been synced with acceptance yet.
        found.synced = false;
    }
    Some(found.clone())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BucketSyncHttpRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BucketSyncHttpResponse {
    pub status: u16,
    pub body: String,
}

pub trait BucketSyncTransport {
    fn post(&self, req: &BucketSyncHttpRequest) -> Result<BucketSyncHttpResponse, String>;
}

pub struct ReqwestBucketTransport {
    client: reqwest::blocking::Client,
}

impl ReqwestBucketTransport {
    pub fn new() -> Result<Self, String> {
        crate::pq_vault::install_pq_tls_provider();
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        Ok(Self { client })
    }
}

impl BucketSyncTransport for ReqwestBucketTransport {
    fn post(&self, req: &BucketSyncHttpRequest) -> Result<BucketSyncHttpResponse, String> {
        let mut builder = self.client.post(&req.url).body(req.body.clone());
        for (name, val) in &req.headers {
            builder = builder.header(name.as_str(), val.as_str());
        }
        let resp = builder
            .send()
            .map_err(|e| format!("Could not reach {}: {e}", req.url))?;
        let status = resp.status().as_u16();
        let body = resp
            .text()
            .map_err(|e| format!("Could not read Bucket response: {e}"))?;
        Ok(BucketSyncHttpResponse { status, body })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BucketSyncReport {
    pub synced_ids: Vec<String>,
    pub failed_count: usize,
    pub detail: String,
}

/// Dispatches pending scrubbed observations ONLY when the user has explicitly opted in
/// (`learn_from_external_harnesses == true`). Guarantees zero uploads to `/v1/collector/bucket`
/// while opted out.
pub fn sync_observations_to_bucket_if_opted_in<T: BucketSyncTransport>(
    opt_in_enabled: bool,
    gateway_url: &str,
    session_cookie: Option<&str>,
    api_key: Option<&str>,
    observations: &[LearningObservation],
    transport: &T,
) -> BucketSyncReport {
    if !opt_in_enabled {
        return BucketSyncReport {
            synced_ids: Vec::new(),
            failed_count: 0,
            detail: "Auto-learning upload is off. Turn it on in Settings to sync observations."
                .into(),
        };
    }
    sync_observations_to_bucket(
        gateway_url,
        session_cookie,
        api_key,
        observations,
        transport,
    )
}

/// Dispatches all pending (`!synced && !skipped`) scrubbed observations to Eigna's encrypted Bucket
/// ingestion endpoint. Failed items stay safely queued locally for retry.
pub fn sync_observations_to_bucket<T: BucketSyncTransport>(
    gateway_url: &str,
    session_cookie: Option<&str>,
    api_key: Option<&str>,
    observations: &[LearningObservation],
    transport: &T,
) -> BucketSyncReport {
    let pending: Vec<&LearningObservation> = observations
        .iter()
        .filter(|o| !o.synced && !o.skipped)
        .collect();
    if pending.is_empty() {
        return BucketSyncReport {
            synced_ids: Vec::new(),
            failed_count: 0,
            detail: "No pending observations to sync.".into(),
        };
    }

    let cookie = session_cookie.map(str::trim).filter(|s| !s.is_empty());
    let key = api_key.map(str::trim).filter(|s| !s.is_empty());
    if cookie.is_none() && key.is_none() {
        return BucketSyncReport {
            synced_ids: Vec::new(),
            failed_count: pending.len(),
            detail: format!(
                "Kept {} observation(s) queued locally. Sign in with Eigna to sync to your encrypted Bucket.",
                pending.len()
            ),
        };
    }

    let base = gateway_url.trim_end_matches('/');
    let url = format!("{base}{COLLECTOR_BUCKET_PATH}");
    let mut headers = vec![
        ("Accept".into(), "application/json".into()),
        ("Content-Type".into(), "application/json".into()),
        ("Origin".into(), EIGNA_ORIGIN_HEADER_VALUE.into()),
        (
            EIGNA_PROTOCOL_HEADER.into(),
            EIGNA_PROTOCOL_HEADER_VALUE.into(),
        ),
    ];
    if let Some(c) = cookie {
        headers.push(("Cookie".into(), c.to_string()));
    } else if let Some(k) = key {
        headers.push(("Authorization".into(), format!("Bearer {k}")));
    }

    let mut synced_ids = Vec::new();
    let mut failed_count = 0usize;

    for obs in pending {
        let payload = serde_json::json!({
            "idempotency_key": format!("obs-{}", obs.id),
            "source_url": format!("https://app.eigna.ai/collector/observations/{}", obs.id),
            "observation": obs,
        });
        let req = BucketSyncHttpRequest {
            url: url.clone(),
            headers: headers.clone(),
            body: serde_json::to_vec(&payload).unwrap_or_default(),
        };
        match transport.post(&req) {
            Ok(resp) if (200..300).contains(&resp.status) => {
                synced_ids.push(obs.id.clone());
            }
            _ => {
                failed_count += 1;
            }
        }
    }

    let detail = if failed_count == 0 {
        format!(
            "Synced {} observation(s) to your encrypted Bucket for next-version training.",
            synced_ids.len()
        )
    } else if synced_ids.is_empty() {
        format!(
            "Bucket offline: kept {} observation(s) safely queued locally for retry.",
            failed_count
        )
    } else {
        format!(
            "Synced {} observation(s); {} kept queued locally for retry.",
            synced_ids.len(),
            failed_count
        )
    };

    BucketSyncReport {
        synced_ids,
        failed_count,
        detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn unique_queue_path(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir()
            .join(format!(
                "eigna-learning-test-{label}-{}-{nanos}",
                std::process::id()
            ))
            .join("learning-observations.jsonl")
    }

    #[test]
    fn captures_external_harness_reply_redacts_secrets_keys_paths_and_sets_sharing_label() {
        let obs = capture_external_harness_turn(
            true,
            true,
            CaptureTurnInput {
                org_id: "org_acme",
                target_eigna_model_id: "acme-coding",
                source_harness: "Claude Code",
                raw_prompt: "Fix deploy script in /Users/alice/projects/acme/.env using ghp_1234567890abcdefghij1234 and email alice@acme.io",
                raw_response: "Updated /Users/alice/projects/acme/deploy.sh with Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U and password=supersecretvalue123",
                message_id: Some("m-42"),
            },
        )
        .expect("should capture external harness turn");

        assert_eq!(obs.org_id, "org_acme");
        assert_eq!(obs.target_eigna_model_id, "acme-coding");
        assert_eq!(obs.source_harness, "Claude Code");
        assert_eq!(obs.routing_lane, ROUTING_LANE_PUBLIC_EXTERNAL);
        assert_eq!(obs.training_pipeline, TRAINING_PIPELINE_V_NEXT);
        assert!(!obs.shareable);
        assert!(!obs.sharing_reason.is_empty());
        assert!(!obs.accepted);
        assert!(!obs.skipped);
        assert!(obs.redaction_count >= 5);

        // Zero raw secrets, keys, emails, passwords, or local paths may survive!
        assert!(!obs.scrubbed_prompt.contains("ghp_1234567890"));
        assert!(!obs.scrubbed_prompt.contains("alice@acme.io"));
        assert!(!obs.scrubbed_prompt.contains("/Users/alice/projects"));
        assert!(!obs.scrubbed_response.contains("eyJhbGci"));
        assert!(!obs.scrubbed_response.contains("supersecretvalue123"));
        assert!(!obs.scrubbed_response.contains("/Users/alice/projects"));

        // Must carry deterministic [EIGNA_*] redaction markers.
        assert!(obs.scrubbed_prompt.contains("[EIGNA_SECRET_"));
        assert!(obs.scrubbed_prompt.contains("[EIGNA_EMAIL_"));
        assert!(obs.scrubbed_prompt.contains("[EIGNA_PATH_"));
        assert!(obs.scrubbed_response.contains("[EIGNA_TOKEN_"));
        assert!(obs.scrubbed_response.contains("[EIGNA_SECRET_KV_"));
    }

    #[test]
    fn skips_capture_when_toggle_off_or_reply_came_from_eigna_model() {
        let toggle_off = capture_external_harness_turn(
            false,
            true,
            CaptureTurnInput {
                org_id: "org_acme",
                target_eigna_model_id: "eigna-base",
                source_harness: "Codex",
                raw_prompt: "Write a benchmark",
                raw_response: "Here is the benchmark.",
                message_id: Some("m-1"),
            },
        );
        assert!(toggle_off.is_none());

        let from_eigna = capture_external_harness_turn(
            true,
            false,
            CaptureTurnInput {
                org_id: "org_acme",
                target_eigna_model_id: "eigna-base",
                source_harness: "Eigna API",
                raw_prompt: "Write a benchmark",
                raw_response: "Here is the benchmark.",
                message_id: Some("m-2"),
            },
        );
        assert!(from_eigna.is_none());
    }

    #[test]
    fn computes_non_shareable_labels_for_clinical_and_cybersecurity_items() {
        let clinical_prompt = scrub_for_learning("Review patient radiology scan");
        let clinical_resp = scrub_for_learning("No acute findings noted.");
        let (shareable, reason) =
            compute_sharing_label(&clinical_prompt, &clinical_resp, "org_med");
        assert!(!shareable);
        assert!(reason.contains("clinical"));

        let cyber_prompt = scrub_for_learning("Run a red team pentest checklist");
        let cyber_resp = scrub_for_learning("Checklist prepared.");
        let (shareable_c, reason_c) = compute_sharing_label(&cyber_prompt, &cyber_resp, "org_sec");
        assert!(!shareable_c);
        assert!(reason_c.contains("cybersecurity"));
    }

    #[test]
    fn persists_updates_feedback_and_clears_jsonl_queue_safely() {
        let queue_path = unique_queue_path("persist-clear");
        let obs = capture_external_harness_turn(
            true,
            true,
            CaptureTurnInput {
                org_id: "org_acme",
                target_eigna_model_id: "acme-coding",
                source_harness: "OpenAI",
                raw_prompt: "Optimize this Rust iterator",
                raw_response: "Use fold instead of collecting intermediate Vec.",
                message_id: Some("m-10"),
            },
        )
        .unwrap();

        append_observation_jsonl(&queue_path, &obs).unwrap();
        let mut loaded = load_observations_jsonl(&queue_path);
        assert_eq!(loaded.len(), 1);
        assert_eq!(queued_for_next_version_count(&loaded), 1);

        // Mark Useful for v(n+1)
        let updated = set_observation_feedback(&mut loaded, "m-10", true, false).unwrap();
        assert!(updated.accepted);
        assert!(!updated.skipped);
        assert_eq!(accepted_observation_count(&loaded), 1);

        // Mark Skip learning
        let skipped = set_observation_feedback(&mut loaded, "m-10", false, true).unwrap();
        assert!(skipped.skipped);
        assert_eq!(queued_for_next_version_count(&loaded), 0);

        save_observations_jsonl(&queue_path, &loaded).unwrap();
        assert_eq!(load_observations_jsonl(&queue_path).len(), 1);

        clear_observations_jsonl(&queue_path).unwrap();
        assert!(load_observations_jsonl(&queue_path).is_empty());

        if let Some(parent) = queue_path.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }

    struct MockBucketTransport {
        statuses: Vec<u16>,
        idx: AtomicUsize,
    }

    impl BucketSyncTransport for MockBucketTransport {
        fn post(&self, _req: &BucketSyncHttpRequest) -> Result<BucketSyncHttpResponse, String> {
            let i = self.idx.fetch_add(1, Ordering::Relaxed);
            let status = *self.statuses.get(i).unwrap_or(&503);
            Ok(BucketSyncHttpResponse {
                status,
                body: r#"{"object":"collector.accepted","status":"accepted"}"#.into(),
            })
        }
    }

    #[test]
    fn syncs_queued_observations_and_keeps_failed_uploads_for_retry() {
        let obs1 = capture_external_harness_turn(
            true,
            true,
            CaptureTurnInput {
                org_id: "org_acme",
                target_eigna_model_id: "acme-coding",
                source_harness: "Codex",
                raw_prompt: "Prompt 1",
                raw_response: "Answer 1",
                message_id: Some("m-1"),
            },
        )
        .unwrap();
        let mut obs2 = obs1.clone();
        obs2.id = "obs-second".into();

        let transport = MockBucketTransport {
            statuses: vec![202, 503],
            idx: AtomicUsize::new(0),
        };
        let report = sync_observations_to_bucket(
            "https://api.eigna.ai",
            Some("__Host-eigna=test"),
            None,
            &[obs1.clone(), obs2],
            &transport,
        );
        assert_eq!(report.synced_ids, vec![obs1.id]);
        assert_eq!(report.failed_count, 1);
        assert!(report.detail.contains("kept queued locally"));
    }

    #[test]
    fn blocks_all_bucket_uploads_when_opt_in_is_false() {
        let obs = capture_external_harness_turn(
            true,
            true,
            CaptureTurnInput {
                org_id: "org_acme",
                target_eigna_model_id: "acme-coding",
                source_harness: "Codex",
                raw_prompt: "Refactor parser",
                raw_response: "Done.",
                message_id: Some("m-opt-out"),
            },
        )
        .unwrap();

        let transport = MockBucketTransport {
            statuses: vec![202],
            idx: AtomicUsize::new(0),
        };
        let report = sync_observations_to_bucket_if_opted_in(
            false,
            "https://api.eigna.ai",
            Some("__Host-eigna=test"),
            None,
            std::slice::from_ref(&obs),
            &transport,
        );
        assert!(report.synced_ids.is_empty());
        assert_eq!(report.failed_count, 0);
        assert_eq!(
            transport.idx.load(Ordering::Relaxed),
            0,
            "zero HTTP calls may touch /v1/collector/bucket when opt-in is false"
        );

        let opted_in_report = sync_observations_to_bucket_if_opted_in(
            true,
            "https://api.eigna.ai",
            Some("__Host-eigna=test"),
            None,
            std::slice::from_ref(&obs),
            &transport,
        );
        assert_eq!(opted_in_report.synced_ids, vec![obs.id]);
        assert_eq!(transport.idx.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn scrub_handles_multibyte_utf8_spanish_punctuation_and_emoji_without_panicking() {
        // Multi-byte UTF-8 characters positioned across byte offsets +7 (Spanish accents, ñ,
        // inverted punctuation, em-dash, middle dot, emojis, CJK, Turkish İ) must never panic.
        let samples = [
            "¿Qué tal? España — mañana · 🚀🤣 ¡Hola!",
            "hola qué haces amigo, probando ñandú con Bearer supersecrettoken123456789 y más",
            "password=\"contraseña_secreta_ñ\" y ~/.config/eigna/archivo.txt — listo",
            "İSTANBUL café 日本語 — Bearer abcdefghijklmnop",
            "aáeéiíoóuúñ¿¡—·🚀",
        ];
        for sample in samples {
            let scrubbed = scrub_for_learning(sample);
            assert!(!scrubbed.text.is_empty());
        }

        let obs = capture_external_harness_turn(
            true,
            true,
            CaptureTurnInput {
                org_id: "org_es",
                target_eigna_model_id: "eigna-base",
                source_harness: "Local Claude Code",
                raw_prompt: "¿Qué tal? Probando diseño — rápido 🚀",
                raw_response: "¡Listo! Revisé el archivo en /Users/alice/diseño.rs con Bearer token_secret_1234567890 · ok",
                message_id: Some("m-utf8"),
            },
        )
        .expect("multibyte Spanish/emoji turn should scrub without panic");
        assert!(obs.scrubbed_prompt.contains("diseño"));
        assert!(!obs.scrubbed_response.contains("token_secret_1234567890"));
        assert!(obs.scrubbed_response.contains("[EIGNA_TOKEN_1]"));
        assert!(obs.scrubbed_response.contains("[EIGNA_PATH_1]"));
    }
}
