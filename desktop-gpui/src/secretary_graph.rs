//! Secretary Bot (Founder / CEO) Relationship Graph, LinkedIn `Connections.csv` Cross-Mapper,
//! Mandatory Telegram Pairing Gate, NDJSON History Scanner Parser, Commitment Extractor,
//! and Granola-Style Call Notes.

use crate::cloud_vms::{
    build_cloud_gateway_headers, CloudGatewayAuth, CloudHttpRequest, CloudHttpTransport,
};
use crate::local_detect::{enriched_path_env, resolve_command_path};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

pub const SECRETARY_GRAPH_SCHEMA_VERSION: u32 = 1;
pub const TELEGRAM_GATE_MESSAGE: &str =
    "Connect Telegram with our standard pairing first to unlock full-history scanning.";
pub const AUDIO_TRANSCRIPTIONS_PATH: &str = "/v1/audio/transcriptions";
pub const CHAT_COMPLETIONS_PATH: &str = "/v1/chat/completions";

static CALL_REC_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ContactCategory {
    Investor,
    Client,
    Team,
    Partner,
    Other,
}

impl ContactCategory {
    pub const CLUSTERS: [Self; 4] = [Self::Investor, Self::Client, Self::Team, Self::Partner];

    pub fn label(self) -> &'static str {
        match self {
            Self::Investor => "Investors",
            Self::Client => "Clients",
            Self::Team => "Team",
            Self::Partner => "Partners",
            Self::Other => "Other",
        }
    }

    pub fn infer(role: Option<&str>, company: Option<&str>) -> Self {
        let hay = format!(
            "{} {}",
            role.unwrap_or_default().to_ascii_lowercase(),
            company.unwrap_or_default().to_ascii_lowercase()
        );
        if hay.contains("partner")
            && (hay.contains("capital")
                || hay.contains("venture")
                || hay.contains("fund")
                || hay.contains("vc"))
            || hay.contains("investor")
            || hay.contains("angel")
            || hay.contains("principal")
            || hay.contains("managing director")
            || hay.contains("general partner")
        {
            Self::Investor
        } else if hay.contains("eigna")
            || hay.contains("co-founder")
            || hay.contains("staff engineer")
            || hay.contains("founding engineer")
        {
            Self::Team
        } else if hay.contains("partner") || hay.contains("alliances") || hay.contains("ecosystem")
        {
            Self::Partner
        } else if hay.contains("cto")
            || hay.contains("vp")
            || hay.contains("head of")
            || hay.contains("director")
            || hay.contains("ceo")
            || hay.contains("founder")
            || hay.contains("pilot")
            || hay.contains("client")
        {
            Self::Client
        } else {
            Self::Other
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContactNode {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub telegram_handle: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub company: Option<String>,
    #[serde(default)]
    pub previous_company: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default = "default_contact_category")]
    pub category: ContactCategory,
    #[serde(default)]
    pub last_contact_iso: Option<String>,
    #[serde(default)]
    pub last_channel: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub open_followups: Vec<String>,
    #[serde(default)]
    pub message_count: u32,
    #[serde(default)]
    pub career_changed: bool,
}

fn default_contact_category() -> ContactCategory {
    ContactCategory::Other
}

impl ContactNode {
    pub fn initials(&self) -> String {
        let mut out = String::new();
        for part in self.name.split_whitespace().take(2) {
            if let Some(ch) = part.chars().next() {
                out.push(ch.to_ascii_uppercase());
            }
        }
        if out.is_empty() {
            "?".into()
        } else {
            out
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecondBrainTask {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub contact_name: Option<String>,
    #[serde(default = "default_task_source")]
    pub source: String, // "Telegram" | "Call" | "Gmail" | "Manual"
    #[serde(default)]
    pub due_hint: Option<String>,
    #[serde(default)]
    pub done: bool,
}

fn default_task_source() -> String {
    "Manual".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CallNoteRecord {
    pub id: String,
    pub title: String,
    #[serde(default = "default_call_app_source")]
    pub app_source: String, // "Google Meet" | "WhatsApp" | "Telegram" | "Zoom" | "Mic"
    #[serde(default)]
    pub started_at: String,
    #[serde(default)]
    pub transcript: String,
    #[serde(default)]
    pub key_points: Vec<String>,
    #[serde(default)]
    pub decisions: Vec<String>,
    #[serde(default)]
    pub commitments: Vec<String>,
    #[serde(default)]
    pub action_items: Vec<String>,
}

fn default_call_app_source() -> String {
    "Mic".into()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TelegramScanProgress {
    pub running: bool,
    pub scanned_chats: u32,
    pub total_chats: u32,
    pub scanned_messages: u64,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

impl TelegramScanProgress {
    pub fn progress_fraction(&self) -> f32 {
        if self.total_chats == 0 {
            if self.running {
                0.05
            } else {
                0.0
            }
        } else {
            (self.scanned_chats as f32 / self.total_chats as f32).clamp(0.0, 1.0)
        }
    }

    pub fn progress_percent(&self) -> u32 {
        (self.progress_fraction() * 100.0).round() as u32
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecretaryGraph {
    #[serde(default = "default_schema_version")]
    pub version: u32,
    #[serde(default)]
    pub contacts: Vec<ContactNode>,
    #[serde(default)]
    pub tasks: Vec<SecondBrainTask>,
    #[serde(default)]
    pub call_notes: Vec<CallNoteRecord>,
    #[serde(default)]
    pub last_linkedin_import_iso: Option<String>,
    #[serde(default)]
    pub last_telegram_scan_iso: Option<String>,
}

fn default_schema_version() -> u32 {
    SECRETARY_GRAPH_SCHEMA_VERSION
}

impl Default for SecretaryGraph {
    fn default() -> Self {
        Self {
            version: SECRETARY_GRAPH_SCHEMA_VERSION,
            contacts: Vec::new(),
            tasks: Vec::new(),
            call_notes: Vec::new(),
            last_linkedin_import_iso: None,
            last_telegram_scan_iso: None,
        }
    }
}

/// Mandatory owner gate: full-history Telegram scanning is strictly locked until
/// our standard Telegram Channel pairing is connected first.
pub fn can_start_telegram_history_scan(telegram_paired: bool) -> Result<(), &'static str> {
    if telegram_paired {
        Ok(())
    } else {
        Err(TELEGRAM_GATE_MESSAGE)
    }
}

/// Computes the first 16 lowercase hex chars of SHA-256 of the normalized account email.
pub fn account_email_sha256_16(email: &str) -> String {
    let normalized = email.trim().to_ascii_lowercase();
    let key = if normalized.is_empty() {
        "anonymous"
    } else {
        normalized.as_str()
    };
    let digest = Sha256::digest(key.as_bytes());
    let mut out = String::with_capacity(16);
    for b in &digest[..8] {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub fn secretary_graph_filename(email: &str) -> String {
    format!("secretary-graph-{}.json", account_email_sha256_16(email))
}

pub fn secretary_graph_path(config_dir: &Path, email: &str) -> PathBuf {
    config_dir.join(secretary_graph_filename(email))
}

pub fn load_secretary_graph(config_dir: &Path, email: &str) -> SecretaryGraph {
    let path = secretary_graph_path(config_dir, email);
    let Ok(raw) = fs::read_to_string(&path) else {
        return SecretaryGraph::default();
    };
    serde_json::from_str::<SecretaryGraph>(&raw).unwrap_or_default()
}

pub fn save_secretary_graph(
    config_dir: &Path,
    email: &str,
    graph: &SecretaryGraph,
) -> Result<PathBuf, String> {
    fs::create_dir_all(config_dir)
        .map_err(|e| format!("Failed creating secretary graph directory: {e}"))?;
    let path = secretary_graph_path(config_dir, email);
    let json = serde_json::to_string_pretty(graph)
        .map_err(|e| format!("Failed serializing secretary graph: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Failed writing secretary graph: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(path)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedInConnection {
    pub full_name: String,
    pub url: Option<String>,
    pub email: Option<String>,
    pub company: Option<String>,
    pub position: Option<String>,
    pub connected_on: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkedInImportStats {
    pub total_rows: usize,
    pub matched_existing: usize,
    pub added_new: usize,
    pub career_changes: usize,
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;
    while let Some(ch) = chars.next() {
        match ch {
            '"' if in_quotes => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            }
            '"' if !in_quotes && current.is_empty() => {
                in_quotes = true;
            }
            ',' if !in_quotes => {
                fields.push(current.trim().to_string());
                current.clear();
            }
            '\r' => {}
            _ => current.push(ch),
        }
    }
    fields.push(current.trim().to_string());
    fields
}

fn non_empty_opt(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

/// Parses standard LinkedIn `Connections.csv` (tolerating LinkedIn's optional 3-line preamble).
pub fn parse_linkedin_connections_csv(csv_text: &str) -> Result<Vec<LinkedInConnection>, String> {
    let lines: Vec<&str> = csv_text.lines().collect();
    let header_idx = lines
        .iter()
        .position(|line| {
            let low = line.to_ascii_lowercase();
            low.contains("first name") && low.contains("last name") && low.contains("company")
        })
        .ok_or_else(|| {
            "CSV does not look like a LinkedIn Connections.csv export (missing First Name / Last Name / Company header)."
                .to_string()
        })?;

    let headers: Vec<String> = parse_csv_line(lines[header_idx])
        .into_iter()
        .map(|h| h.trim_start_matches('\u{feff}').to_ascii_lowercase())
        .collect();

    let col_idx = |needle: &str| headers.iter().position(|h| h == needle);
    let i_first = col_idx("first name");
    let i_last = col_idx("last name");
    let i_url = col_idx("url");
    let i_email = col_idx("email address");
    let i_company = col_idx("company");
    let i_position = col_idx("position");
    let i_connected = col_idx("connected on");

    let mut out = Vec::new();
    for raw_line in lines.iter().skip(header_idx + 1) {
        if raw_line.trim().is_empty() {
            continue;
        }
        let cols = parse_csv_line(raw_line);
        let get = |idx: Option<usize>| {
            idx.and_then(|i| cols.get(i))
                .map(String::as_str)
                .unwrap_or("")
        };
        let first = get(i_first).trim();
        let last = get(i_last).trim();
        let full_name = format!("{first} {last}").trim().to_string();
        if full_name.is_empty() {
            continue;
        }
        out.push(LinkedInConnection {
            full_name,
            url: non_empty_opt(get(i_url)),
            email: non_empty_opt(get(i_email)),
            company: non_empty_opt(get(i_company)),
            position: non_empty_opt(get(i_position)),
            connected_on: non_empty_opt(get(i_connected)),
        });
    }
    Ok(out)
}

pub fn normalize_contact_key(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn slug_contact_id(name: &str) -> String {
    let mut out = String::from("ct-");
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// Extracts forgotten commitments & action items from Telegram messages or call transcripts
/// (English & Spanish).
pub fn extract_commitments(text: &str) -> Vec<String> {
    const PATTERNS: [&str; 17] = [
        "i'll send",
        "i will send",
        "i'll share",
        "i will share",
        "i'll follow up",
        "let's follow up",
        "follow up with",
        "remind me",
        "need to send",
        "action item",
        "next step",
        "te mando",
        "te envío",
        "te envio",
        "recuérdame",
        "recuerdame",
        "quedamos en",
    ];
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    for segment in text.split(['\n', '.', '!', ';']) {
        let cleaned = segment
            .trim()
            .trim_start_matches(['-', '*', '•', ' '])
            .trim();
        if cleaned.len() < 8 || cleaned.len() > 220 {
            continue;
        }
        let lower = cleaned.to_ascii_lowercase();
        if PATTERNS.iter().any(|p| lower.contains(p)) {
            let dedupe_key = lower.clone();
            if seen.insert(dedupe_key) {
                results.push(cleaned.to_string());
            }
        }
    }
    results
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelegramScanEvent {
    Progress(TelegramScanProgress),
    Contact(ContactNode),
    Done {
        scanned_chats: u32,
        scanned_messages: u64,
    },
    Error(String),
}

/// Parses a single NDJSON line emitted by `scripts/telegram_history_scan.py`.
pub fn parse_telegram_scan_ndjson_line(line: &str) -> Option<TelegramScanEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    let kind = val.get("type")?.as_str()?;
    match kind {
        "progress" => Some(TelegramScanEvent::Progress(TelegramScanProgress {
            running: true,
            scanned_chats: val
                .get("scanned_chats")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32,
            total_chats: val.get("total_chats").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            scanned_messages: val
                .get("scanned_messages")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
            cursor: val
                .get("cursor")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            last_error: None,
        })),
        "contact" => {
            let name = val.get("name")?.as_str()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            let id = val
                .get("id")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| slug_contact_id(&name));
            let telegram_handle = val
                .get("telegram_handle")
                .and_then(|v| v.as_str())
                .and_then(non_empty_opt);
            let company = val
                .get("company")
                .and_then(|v| v.as_str())
                .and_then(non_empty_opt);
            let role = val
                .get("role")
                .and_then(|v| v.as_str())
                .and_then(non_empty_opt);
            let summary = val
                .get("summary")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .trim()
                .to_string();
            let mut open_followups: Vec<String> = val
                .get("open_followups")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            if open_followups.is_empty() && !summary.is_empty() {
                open_followups = extract_commitments(&summary);
            }
            let category = val
                .get("category")
                .and_then(|v| v.as_str())
                .and_then(|s| serde_json::from_value(serde_json::Value::String(s.into())).ok())
                .unwrap_or_else(|| ContactCategory::infer(role.as_deref(), company.as_deref()));

            Some(TelegramScanEvent::Contact(ContactNode {
                id,
                name,
                telegram_handle,
                email: val
                    .get("email")
                    .and_then(|v| v.as_str())
                    .and_then(non_empty_opt),
                company,
                previous_company: None,
                role,
                category,
                last_contact_iso: val
                    .get("last_contact_iso")
                    .and_then(|v| v.as_str())
                    .and_then(non_empty_opt),
                last_channel: Some("Telegram".into()),
                summary,
                open_followups,
                message_count: val
                    .get("message_count")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
                career_changed: false,
            }))
        }
        "done" => Some(TelegramScanEvent::Done {
            scanned_chats: val
                .get("scanned_chats")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32,
            scanned_messages: val
                .get("scanned_messages")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
        }),
        "error" => Some(TelegramScanEvent::Error(
            val.get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("Telegram history scan failed.")
                .to_string(),
        )),
        _ => None,
    }
}

/// Pure helper that detects an active call app from a process listing (macOS / Linux / Windows).
pub fn detect_call_app_from_process_list(process_output: &str) -> Option<&'static str> {
    let low = process_output.to_ascii_lowercase();
    if low.contains("zoom.us") || low.contains("caphost") {
        Some("Zoom")
    } else if low.contains("meet.google.com") || low.contains("google meet") {
        Some("Google Meet")
    } else if low.contains("whatsapp") {
        Some("WhatsApp")
    } else if low.contains("telegram") {
        Some("Telegram")
    } else {
        None
    }
}

/// Best-effort local check for a running call app pill (zero network calls).
pub fn detect_running_call_app() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("ps")
            .args(["-axo", "comm"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        detect_call_app_from_process_list(&text)
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Parses structured JSON or markdown bullet output from `eigna-base` into a `CallNoteRecord`.
pub fn parse_structured_call_summary(
    raw_model_output: &str,
    transcript: &str,
    title: String,
    app_source: String,
    started_at: String,
) -> CallNoteRecord {
    let id = format!(
        "call-{}",
        account_email_sha256_16(&format!("{started_at}:{title}:{}", transcript.len()))
    );

    // Try JSON payload first (optionally fenced in ```json ... ```).
    let stripped = raw_model_output
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    if let Ok(val) = serde_json::from_str::<serde_json::Value>(stripped) {
        let extract_list = |key: &str| -> Vec<String> {
            val.get(key)
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default()
        };
        let key_points = extract_list("key_points");
        let decisions = extract_list("decisions");
        let mut commitments = extract_list("commitments");
        let action_items = extract_list("action_items");
        if commitments.is_empty() {
            commitments = extract_commitments(transcript);
        }
        return CallNoteRecord {
            id,
            title: val
                .get("title")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or(title),
            app_source,
            started_at,
            transcript: transcript.to_string(),
            key_points,
            decisions,
            commitments,
            action_items,
        };
    }

    // Fallback: parse markdown headings or extract commitments directly from transcript.
    let mut key_points = Vec::new();
    let mut decisions = Vec::new();
    let mut commitments = Vec::new();
    let mut action_items = Vec::new();
    let mut section = "key_points";

    for line in raw_model_output.lines() {
        let trimmed = line.trim();
        let low = trimmed.to_ascii_lowercase();
        if low.starts_with('#') || low.ends_with(':') {
            if low.contains("decision") {
                section = "decisions";
                continue;
            } else if low.contains("commitment") {
                section = "commitments";
                continue;
            } else if low.contains("action") || low.contains("follow") {
                section = "action_items";
                continue;
            } else if low.contains("key point") || low.contains("summary") {
                section = "key_points";
                continue;
            }
        }
        let bullet = trimmed
            .trim_start_matches(['-', '*', '•', ' '])
            .trim()
            .to_string();
        if bullet.len() < 4 {
            continue;
        }
        match section {
            "decisions" => decisions.push(bullet),
            "commitments" => commitments.push(bullet),
            "action_items" => action_items.push(bullet),
            _ => key_points.push(bullet),
        }
    }

    if commitments.is_empty() {
        commitments = extract_commitments(transcript);
    }
    if key_points.is_empty() && !transcript.trim().is_empty() {
        key_points.push(transcript.chars().take(180).collect());
    }

    CallNoteRecord {
        id,
        title,
        app_source,
        started_at,
        transcript: transcript.to_string(),
        key_points,
        decisions,
        commitments,
        action_items,
    }
}

impl SecretaryGraph {
    pub fn is_empty(&self) -> bool {
        self.contacts.is_empty() && self.tasks.is_empty() && self.call_notes.is_empty()
    }

    /// Cross-maps LinkedIn `Connections.csv` rows against existing Telegram/graph contacts,
    /// enriching company & role and flagging career changes when a contact moved companies.
    pub fn cross_map_linkedin_connections(
        &mut self,
        rows: &[LinkedInConnection],
    ) -> LinkedInImportStats {
        let mut stats = LinkedInImportStats {
            total_rows: rows.len(),
            ..Default::default()
        };

        for row in rows {
            let norm_name = normalize_contact_key(&row.full_name);
            let norm_email = row.email.as_deref().map(|e| e.trim().to_ascii_lowercase());

            let existing_idx = self.contacts.iter().position(|c| {
                let name_match = normalize_contact_key(&c.name) == norm_name;
                let email_match = norm_email.as_deref().is_some_and(|em| {
                    c.email
                        .as_deref()
                        .is_some_and(|ce| ce.trim().eq_ignore_ascii_case(em))
                });
                name_match || email_match
            });

            if let Some(idx) = existing_idx {
                stats.matched_existing += 1;
                let contact = &mut self.contacts[idx];
                if contact.email.is_none() {
                    contact.email = row.email.clone();
                }
                if let Some(new_company) = row.company.as_ref() {
                    match contact.company.as_deref() {
                        Some(old_company)
                            if !old_company.eq_ignore_ascii_case(new_company)
                                && !old_company.trim().is_empty() =>
                        {
                            contact.previous_company = Some(old_company.to_string());
                            contact.company = Some(new_company.clone());
                            contact.career_changed = true;
                            stats.career_changes += 1;
                        }
                        None => {
                            contact.company = Some(new_company.clone());
                        }
                        _ => {}
                    }
                }
                if let Some(new_role) = row.position.as_ref() {
                    contact.role = Some(new_role.clone());
                }
                if contact.category == ContactCategory::Other {
                    contact.category =
                        ContactCategory::infer(contact.role.as_deref(), contact.company.as_deref());
                }
            } else {
                stats.added_new += 1;
                let category =
                    ContactCategory::infer(row.position.as_deref(), row.company.as_deref());
                self.contacts.push(ContactNode {
                    id: slug_contact_id(&row.full_name),
                    name: row.full_name.clone(),
                    telegram_handle: None,
                    email: row.email.clone(),
                    company: row.company.clone(),
                    previous_company: None,
                    role: row.position.clone(),
                    category,
                    last_contact_iso: row.connected_on.clone(),
                    last_channel: Some("LinkedIn".into()),
                    summary: match (&row.position, &row.company) {
                        (Some(pos), Some(co)) => format!("{pos} at {co} (LinkedIn connection)"),
                        (Some(pos), None) => format!("{pos} (LinkedIn connection)"),
                        (None, Some(co)) => format!("{co} (LinkedIn connection)"),
                        (None, None) => "LinkedIn connection".into(),
                    },
                    open_followups: Vec::new(),
                    message_count: 0,
                    career_changed: false,
                });
            }
        }
        stats
    }

    pub fn upsert_contact(&mut self, incoming: ContactNode) {
        let norm_name = normalize_contact_key(&incoming.name);
        if let Some(existing) = self.contacts.iter_mut().find(|c| {
            c.id == incoming.id
                || normalize_contact_key(&c.name) == norm_name
                || (incoming.telegram_handle.is_some()
                    && c.telegram_handle == incoming.telegram_handle)
        }) {
            if incoming.telegram_handle.is_some() {
                existing.telegram_handle = incoming.telegram_handle;
            }
            if existing.company.is_none() {
                existing.company = incoming.company;
            }
            if existing.role.is_none() {
                existing.role = incoming.role;
            }
            if incoming.last_contact_iso.is_some() {
                existing.last_contact_iso = incoming.last_contact_iso;
            }
            if incoming.last_channel.is_some() {
                existing.last_channel = incoming.last_channel;
            }
            if !incoming.summary.is_empty() {
                existing.summary = incoming.summary;
            }
            existing.message_count = existing.message_count.max(incoming.message_count);
            for fu in incoming.open_followups {
                if !existing
                    .open_followups
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case(&fu))
                {
                    existing.open_followups.push(fu);
                }
            }
        } else {
            self.contacts.push(incoming);
        }
    }

    /// Applies an NDJSON event from `scripts/telegram_history_scan.py` into both the live
    /// progress state and the persisted relationship graph + second-brain tasks.
    pub fn apply_telegram_scan_event(
        &mut self,
        progress: &mut TelegramScanProgress,
        event: TelegramScanEvent,
    ) {
        match event {
            TelegramScanEvent::Progress(p) => {
                progress.running = true;
                progress.scanned_chats = p.scanned_chats;
                progress.total_chats = p.total_chats;
                progress.scanned_messages = p.scanned_messages;
                if p.cursor.is_some() {
                    progress.cursor = p.cursor;
                }
                progress.last_error = None;
            }
            TelegramScanEvent::Contact(contact) => {
                let contact_name = contact.name.clone();
                let followups = contact.open_followups.clone();
                self.upsert_contact(contact);
                for fu in followups {
                    self.add_task_dedup(fu, Some(contact_name.clone()), "Telegram", None);
                }
            }
            TelegramScanEvent::Done {
                scanned_chats,
                scanned_messages,
            } => {
                progress.running = false;
                progress.scanned_chats = scanned_chats;
                if progress.total_chats < scanned_chats {
                    progress.total_chats = scanned_chats;
                }
                progress.scanned_messages = scanned_messages;
                progress.last_error = None;
            }
            TelegramScanEvent::Error(msg) => {
                progress.running = false;
                progress.last_error = Some(msg);
            }
        }
    }

    pub fn add_task_dedup(
        &mut self,
        title: String,
        contact_name: Option<String>,
        source: &str,
        due_hint: Option<String>,
    ) -> bool {
        let trimmed = title.trim().to_string();
        if trimmed.is_empty() {
            return false;
        }
        if self
            .tasks
            .iter()
            .any(|t| t.title.eq_ignore_ascii_case(&trimmed))
        {
            return false;
        }
        let id = format!(
            "task-{}",
            account_email_sha256_16(&format!("{source}:{trimmed}:{}", self.tasks.len()))
        );
        self.tasks.insert(
            0,
            SecondBrainTask {
                id,
                title: trimmed,
                contact_name,
                source: source.to_string(),
                due_hint,
                done: false,
            },
        );
        true
    }

    pub fn toggle_task(&mut self, task_id: &str) -> bool {
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == task_id) {
            task.done = !task.done;
            true
        } else {
            false
        }
    }

    /// Stores a structured Granola-style call note and automatically inserts its action items
    /// and commitments into the Second-Brain Task Dashboard.
    pub fn ingest_call_note(&mut self, note: CallNoteRecord) -> usize {
        let mut added = 0usize;
        for item in note.action_items.iter().chain(note.commitments.iter()) {
            if self.add_task_dedup(item.clone(), Some(note.title.clone()), "Call", None) {
                added += 1;
            }
        }
        self.call_notes.insert(0, note);
        added
    }

    pub fn open_task_count(&self) -> usize {
        self.tasks.iter().filter(|t| !t.done).count()
    }
}

/// Starts a background 16 kHz mono WAV recording process (`ffmpeg`, `rec`, or `sox`) for
/// Granola-style live call capture. Caller stops it via [`stop_call_recording_process`].
pub fn start_call_recording_process(config_dir: &Path) -> Result<(Child, PathBuf), String> {
    let cache_dir = config_dir.join("call-notes-cache");
    fs::create_dir_all(&cache_dir)
        .map_err(|e| format!("Failed creating call-notes cache directory: {e}"))?;
    let seq = CALL_REC_SEQ.fetch_add(1, Ordering::Relaxed);
    let out_path = cache_dir.join(format!("call-recording-{seq}.wav"));
    let _ = fs::remove_file(&out_path);

    let mut cmd_opt: Option<Command> = None;
    if let Some(ffmpeg) = resolve_command_path("ffmpeg") {
        let mut cmd = Command::new(ffmpeg);
        cmd.env("PATH", enriched_path_env());
        #[cfg(target_os = "macos")]
        {
            cmd.args(["-y", "-f", "avfoundation", "-i", ":0"]);
        }
        #[cfg(target_os = "linux")]
        {
            cmd.args(["-y", "-f", "pulse", "-i", "default"]);
        }
        #[cfg(target_os = "windows")]
        {
            cmd.args(["-y", "-f", "dshow", "-i", "audio=default"]);
        }
        cmd.args(["-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"])
            .arg(&out_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd_opt = Some(cmd);
    } else if let Some(rec) = resolve_command_path("rec") {
        let mut cmd = Command::new(rec);
        cmd.env("PATH", enriched_path_env())
            .args(["-q", "-r", "16000", "-c", "1", "-b", "16"])
            .arg(&out_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd_opt = Some(cmd);
    } else if let Some(sox) = resolve_command_path("sox") {
        let mut cmd = Command::new(sox);
        cmd.env("PATH", enriched_path_env())
            .args(["-q", "-d", "-r", "16000", "-c", "1", "-b", "16"])
            .arg(&out_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd_opt = Some(cmd);
    }

    let mut cmd = cmd_opt.ok_or_else(|| {
        "Install ffmpeg or sox to listen and transcribe calls directly from your mic.".to_string()
    })?;
    crate::permissions::configure_background_command(&mut cmd);
    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed starting call audio listener: {e}"))?;
    Ok((child, out_path))
}

/// Stops an active call recording child process cleanly (sending `'q'` to ffmpeg stdin when
/// available so the WAV header finalizes), reads the WAV bytes, and removes the temp file.
pub fn stop_call_recording_process(mut child: Child, out_path: &Path) -> Result<Vec<u8>, String> {
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(b"q\n");
        let _ = stdin.flush();
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    let bytes = fs::read(out_path).map_err(|_| {
        "Call listener produced no audio. Check Microphone permission in System Settings."
            .to_string()
    })?;
    let _ = fs::remove_file(out_path);
    if bytes.len() < 1024 {
        return Err("Recorded call clip was too short to transcribe.".into());
    }
    Ok(bytes)
}

/// Transcribes WAV audio via Eigna Gateway `/v1/audio/transcriptions` (multipart/form-data).
pub fn transcribe_call_audio_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    wav_bytes: &[u8],
    transport: &dyn CloudHttpTransport,
) -> Result<String, String> {
    let base = gateway_url.trim_end_matches('/');
    let boundary = "----EignaCallNoteBoundary7MA4YWxkTrZu0gW";
    let mut body = Vec::with_capacity(wav_bytes.len() + 512);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\neigna-transcribe\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"call.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let url = format!("{base}{AUDIO_TRANSCRIPTIONS_PATH}");
    let mut headers = build_cloud_gateway_headers("POST", &url, &body, auth, false)?;
    headers.push((
        "Content-Type".into(),
        format!("multipart/form-data; boundary={boundary}"),
    ));

    let resp = transport.send(&CloudHttpRequest {
        method: "POST",
        url,
        headers,
        body: Some(body),
        timeout_secs: 60,
    })?;
    if !(200..300).contains(&resp.status) {
        return Err(format!(
            "Transcription failed (HTTP {}): {}",
            resp.status,
            resp.body.chars().take(160).collect::<String>()
        ));
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&resp.body) {
        if let Some(text) = val.get("text").and_then(|v| v.as_str()) {
            return Ok(text.trim().to_string());
        }
    }
    Ok(resp.body.trim().to_string())
}

/// Summarizes a call transcript via `eigna-base` on `/v1/chat/completions` into a structured
/// Granola-style [`CallNoteRecord`].
pub fn summarize_call_transcript_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    transcript: &str,
    title: String,
    app_source: String,
    started_at: String,
    transport: &dyn CloudHttpTransport,
) -> Result<CallNoteRecord, String> {
    let base = gateway_url.trim_end_matches('/');
    let payload = serde_json::json!({
        "model": crate::api::DEFAULT_EIGNA_MODEL_ID,
        "temperature": 0.2,
        "messages": [
            {
                "role": "system",
                "content": "You are Eigna Secretary Bot's Granola-style call notetaker. Return ONLY compact JSON with keys: title (string), key_points (string[]), decisions (string[]), commitments (string[]), action_items (string[])."
            },
            {
                "role": "user",
                "content": format!("Call source: {app_source}\nTranscript:\n{transcript}")
            }
        ]
    });
    let url = format!("{base}{CHAT_COMPLETIONS_PATH}");
    let body_bytes = payload.to_string().into_bytes();
    let headers = build_cloud_gateway_headers("POST", &url, &body_bytes, auth, true)?;

    let resp = transport.send(&CloudHttpRequest {
        method: "POST",
        url,
        headers,
        body: Some(body_bytes),
        timeout_secs: 45,
    })?;
    if !(200..300).contains(&resp.status) {
        return Err(format!(
            "Call summary failed (HTTP {}): {}",
            resp.status,
            resp.body.chars().take(160).collect::<String>()
        ));
    }
    let content = serde_json::from_str::<serde_json::Value>(&resp.body)
        .ok()
        .and_then(|v| {
            v.get("choices")?
                .get(0)?
                .get("message")?
                .get("content")?
                .as_str()
                .map(str::to_string)
        })
        .unwrap_or(resp.body);
    Ok(parse_structured_call_summary(
        &content, transcript, title, app_source, started_at,
    ))
}

/// Rich deterministic fixture dataset for visual QA screenshots (`secretary-canvas`).
pub fn fixture_secretary_graph() -> SecretaryGraph {
    SecretaryGraph {
        version: SECRETARY_GRAPH_SCHEMA_VERSION,
        contacts: vec![
            ContactNode {
                id: "ct-elena-rostova".into(),
                name: "Elena Rostova".into(),
                telegram_handle: Some("@erostova".into()),
                email: Some("elena@northstar.vc".into()),
                company: Some("Northstar Ventures".into()),
                previous_company: Some("Sequoia Scout".into()),
                role: Some("General Partner".into()),
                category: ContactCategory::Investor,
                last_contact_iso: Some("2026-12-10".into()),
                last_channel: Some("Telegram".into()),
                summary: "Interested in leading Series A; asked for updated ARR cohort deck & dedicated GPU unit economics.".into(),
                open_followups: vec![
                    "Send Series A unit economics memo before Thursday".into(),
                    "Schedule partner demo with Eigna Bots v0.21".into(),
                ],
                message_count: 148,
                career_changed: true,
            },
            ContactNode {
                id: "ct-marcus-chen".into(),
                name: "Marcus Chen".into(),
                telegram_handle: Some("@mchen_ai".into()),
                email: Some("marcus@apexvc.io".into()),
                company: Some("Apex Capital".into()),
                previous_company: None,
                role: Some("Principal".into()),
                category: ContactCategory::Investor,
                last_contact_iso: Some("2026-12-08".into()),
                last_channel: Some("Call".into()),
                summary: "Intro'd two enterprise pilot prospects in Zurich; wants monthly founder update.".into(),
                open_followups: vec!["Add Marcus to December investor update".into()],
                message_count: 64,
                career_changed: false,
            },
            ContactNode {
                id: "ct-sofia-mendez".into(),
                name: "Sofia Mendez".into(),
                telegram_handle: Some("@sofiamendez".into()),
                email: Some("sofia@heliosbio.eu".into()),
                company: Some("Helios BioLabs".into()),
                previous_company: Some("Roche Digital".into()),
                role: Some("VP of Engineering".into()),
                category: ContactCategory::Client,
                last_contact_iso: Some("2026-12-11".into()),
                last_channel: Some("Telegram".into()),
                summary: "Pilot sponsor evaluating private dedicated GPU deployment + Secretary Bot for 40 researchers.".into(),
                open_followups: vec!["Share signed DPA & dedicated H100 quote".into()],
                message_count: 219,
                career_changed: true,
            },
            ContactNode {
                id: "ct-david-kim".into(),
                name: "David Kim".into(),
                telegram_handle: Some("@dkim_ops".into()),
                email: Some("david@kestrelfin.com".into()),
                company: Some("Kestrel Financial".into()),
                previous_company: None,
                role: Some("CTO".into()),
                category: ContactCategory::Client,
                last_contact_iso: Some("2026-12-09".into()),
                last_channel: Some("Call".into()),
                summary: "Wants on-prem Zero-Knowledge Vault sync verification before signing annual contract.".into(),
                open_followups: vec![],
                message_count: 91,
                career_changed: false,
            },
            ContactNode {
                id: "ct-clara-voss".into(),
                name: "Clara Voss".into(),
                telegram_handle: Some("@claravoss".into()),
                email: Some("clara@eigna.ai".into()),
                company: Some("Eigna Labs".into()),
                previous_company: None,
                role: Some("Founding Engineer".into()),
                category: ContactCategory::Team,
                last_contact_iso: Some("2026-12-11".into()),
                last_channel: Some("Telegram".into()),
                summary: "Leading GPUI desktop polish & weight-space training pipeline.".into(),
                open_followups: vec!["Review latest eval numbers".into()],
                message_count: 512,
                career_changed: false,
            },
            ContactNode {
                id: "ct-henrik-lind".into(),
                name: "Henrik Lind".into(),
                telegram_handle: Some("@hlind".into()),
                email: Some("henrik@nordiccompute.eu".into()),
                company: Some("Nordic Compute".into()),
                previous_company: None,
                role: Some("Head of Alliances".into()),
                category: ContactCategory::Partner,
                last_contact_iso: Some("2026-12-07".into()),
                last_channel: Some("LinkedIn".into()),
                summary: "Co-selling EU sovereign AI clusters with Eigna dedicated boxes.".into(),
                open_followups: vec![],
                message_count: 37,
                career_changed: false,
            },
        ],
        tasks: vec![
            SecondBrainTask {
                id: "task-fx-1".into(),
                title: "Send Series A unit economics memo before Thursday".into(),
                contact_name: Some("Elena Rostova".into()),
                source: "Telegram".into(),
                due_hint: Some("Thu".into()),
                done: false,
            },
            SecondBrainTask {
                id: "task-fx-2".into(),
                title: "Share signed DPA & dedicated GPU quote with Helios BioLabs".into(),
                contact_name: Some("Sofia Mendez".into()),
                source: "Call".into(),
                due_hint: Some("Today".into()),
                done: false,
            },
            SecondBrainTask {
                id: "task-fx-3".into(),
                title: "Send Zero-Knowledge Vault architecture brief to Kestrel CTO".into(),
                contact_name: Some("David Kim".into()),
                source: "Call".into(),
                due_hint: Some("Tomorrow".into()),
                done: false,
            },
            SecondBrainTask {
                id: "task-fx-4".into(),
                title: "Add Marcus Chen to December founder update".into(),
                contact_name: Some("Marcus Chen".into()),
                source: "Manual".into(),
                due_hint: None,
                done: true,
            },
        ],
        call_notes: vec![CallNoteRecord {
            id: "call-fx-1".into(),
            title: "Helios BioLabs — Pilot Kickoff".into(),
            app_source: "Google Meet".into(),
            started_at: "2026-12-11 16:00".into(),
            transcript: "Sofia confirmed budget for 40 seats. I'll send the signed DPA and dedicated GPU quote today.".into(),
            key_points: vec![
                "40 researchers joining Q1 private pilot on dedicated EU GPU".into(),
                "Zero-Knowledge Vault sync passed Helios security review".into(),
            ],
            decisions: vec!["Start pilot onboarding Monday with Secretary Bot + Coding Bot".into()],
            commitments: vec!["I'll send the signed DPA and dedicated GPU quote today".into()],
            action_items: vec!["Share signed DPA & dedicated GPU quote with Helios BioLabs".into()],
        }],
        last_linkedin_import_iso: Some("2026-12-11".into()),
        last_telegram_scan_iso: Some("2026-12-11".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegram_gate_blocks_when_unpaired_and_allows_when_paired() {
        let err = can_start_telegram_history_scan(false).unwrap_err();
        assert_eq!(err, TELEGRAM_GATE_MESSAGE);
        assert!(can_start_telegram_history_scan(true).is_ok());
    }

    #[test]
    fn linkedin_csv_parser_handles_preamble_quotes_and_cross_maps_career_change() {
        let csv = concat!(
            "Notes:\n",
            "\"When exporting your connection data, you may notice that some email addresses are missing.\"\n",
            "\n",
            "First Name,Last Name,URL,Email Address,Company,Position,Connected On\n",
            "Elena,Rostova,https://linkedin.com/in/erostova,elena@northstar.vc,Northstar Ventures,\"General Partner, AI\",10 Dec 2026\n",
            "Henrik,Lind,https://linkedin.com/in/hlind,,Nordic Compute,Head of Alliances,01 Nov 2026\n"
        );
        let rows = parse_linkedin_connections_csv(csv).expect("should parse linkedin csv");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].full_name, "Elena Rostova");
        assert_eq!(rows[0].position.as_deref(), Some("General Partner, AI"));

        let mut graph = SecretaryGraph::default();
        graph.upsert_contact(ContactNode {
            id: "ct-elena".into(),
            name: "Elena Rostova".into(),
            telegram_handle: Some("@erostova".into()),
            email: None,
            company: Some("Sequoia Scout".into()),
            previous_company: None,
            role: Some("Scout".into()),
            category: ContactCategory::Other,
            last_contact_iso: Some("2026-12-01".into()),
            last_channel: Some("Telegram".into()),
            summary: "Met in Madrid".into(),
            open_followups: vec![],
            message_count: 42,
            career_changed: false,
        });

        let stats = graph.cross_map_linkedin_connections(&rows);
        assert_eq!(stats.total_rows, 2);
        assert_eq!(stats.matched_existing, 1);
        assert_eq!(stats.added_new, 1);
        assert_eq!(stats.career_changes, 1);

        let elena = graph
            .contacts
            .iter()
            .find(|c| c.name == "Elena Rostova")
            .expect("elena present");
        assert_eq!(elena.company.as_deref(), Some("Northstar Ventures"));
        assert_eq!(elena.previous_company.as_deref(), Some("Sequoia Scout"));
        assert!(elena.career_changed);
        assert_eq!(elena.category, ContactCategory::Investor);
        assert_eq!(elena.telegram_handle.as_deref(), Some("@erostova"));
    }

    #[test]
    fn ndjson_progress_and_contact_events_update_graph_and_tasks() {
        let mut graph = SecretaryGraph::default();
        let mut progress = TelegramScanProgress::default();

        let p_evt = parse_telegram_scan_ndjson_line(
            r#"{"type":"progress","scanned_chats":12,"total_chats":40,"scanned_messages":1850,"cursor":"chat_12"}"#,
        )
        .expect("progress event");
        graph.apply_telegram_scan_event(&mut progress, p_evt);
        assert!(progress.running);
        assert_eq!(progress.scanned_chats, 12);
        assert_eq!(progress.total_chats, 40);
        assert_eq!(progress.scanned_messages, 1850);
        assert_eq!(progress.progress_percent(), 30);

        let c_evt = parse_telegram_scan_ndjson_line(
            r#"{"type":"contact","name":"Sofia Mendez","telegram_handle":"@sofiamendez","message_count":90,"summary":"I'll send the DPA tomorrow."}"#,
        )
        .expect("contact event");
        graph.apply_telegram_scan_event(&mut progress, c_evt);
        assert_eq!(graph.contacts.len(), 1);
        assert_eq!(graph.tasks.len(), 1);
        assert_eq!(graph.tasks[0].source, "Telegram");

        let done_evt = parse_telegram_scan_ndjson_line(
            r#"{"type":"done","scanned_chats":40,"scanned_messages":5400}"#,
        )
        .expect("done event");
        graph.apply_telegram_scan_event(&mut progress, done_evt);
        assert!(!progress.running);
        assert_eq!(progress.progress_percent(), 100);
    }

    #[test]
    fn commitment_extractor_detects_english_and_spanish_followups() {
        let text = "Great meeting today. I'll send the deck by Friday! Also remind me to follow up with Sofia. Te mando el contrato esta tarde.";
        let found = extract_commitments(text);
        assert_eq!(found.len(), 3);
        assert!(found[0].contains("I'll send the deck by Friday"));
        assert!(found[1].contains("remind me to follow up with Sofia"));
        assert!(found[2].contains("Te mando el contrato esta tarde"));
    }

    #[test]
    fn per_account_isolation_uses_distinct_hashed_files() {
        let tmp = std::env::temp_dir().join(format!("eigna-sec-graph-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);

        let f_a = secretary_graph_filename("omar@eigna.ai");
        let f_b = secretary_graph_filename("ceo@othercorp.com");
        assert_ne!(f_a, f_b);
        assert!(f_a.starts_with("secretary-graph-"));
        assert!(f_a.ends_with(".json"));
        assert_eq!(f_a.len(), "secretary-graph-".len() + 16 + ".json".len());

        let mut g_a = SecretaryGraph::default();
        g_a.add_task_dedup("Account A task".into(), None, "Manual", None);
        save_secretary_graph(&tmp, "omar@eigna.ai", &g_a).expect("save A");

        let loaded_a = load_secretary_graph(&tmp, "OMAR@EIGNA.AI ");
        let loaded_b = load_secretary_graph(&tmp, "ceo@othercorp.com");
        assert_eq!(loaded_a.tasks.len(), 1);
        assert!(loaded_b.tasks.is_empty());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn call_note_parser_and_ingest_adds_tasks_and_detects_call_apps() {
        assert_eq!(
            detect_call_app_from_process_list("/Applications/zoom.us.app/Contents/MacOS/zoom.us"),
            Some("Zoom")
        );
        assert_eq!(
            detect_call_app_from_process_list("WhatsApp Helper"),
            Some("WhatsApp")
        );

        let raw = r#"```json
        {
          "title": "Series A Sync",
          "key_points": ["Strong Q4 retention"],
          "decisions": ["Proceed to partner meeting"],
          "commitments": ["I'll send the cohort sheet tonight"],
          "action_items": ["Send cohort sheet to Elena"]
        }
        ```"#;
        let note = parse_structured_call_summary(
            raw,
            "I'll send the cohort sheet tonight.",
            "Call".into(),
            "Google Meet".into(),
            "2026-12-11 17:00".into(),
        );
        assert_eq!(note.title, "Series A Sync");
        assert_eq!(note.key_points.len(), 1);
        assert_eq!(note.decisions.len(), 1);

        let mut graph = SecretaryGraph::default();
        let added = graph.ingest_call_note(note);
        assert_eq!(added, 2);
        assert_eq!(graph.call_notes.len(), 1);
        assert_eq!(graph.tasks.len(), 2);
    }

    #[test]
    fn transcribe_and_summarize_call_pipeline_runs_offline_against_recorded_mocks() {
        use crate::cloud_vms::CloudHttpResponse;
        use std::cell::RefCell;

        struct MockTransport {
            captured: RefCell<Vec<CloudHttpRequest>>,
        }
        impl CloudHttpTransport for MockTransport {
            fn send(&self, req: &CloudHttpRequest) -> Result<CloudHttpResponse, String> {
                self.captured.borrow_mut().push(req.clone());
                if req.url.ends_with(AUDIO_TRANSCRIPTIONS_PATH) {
                    Ok(CloudHttpResponse {
                        status: 200,
                        body:
                            r#"{"text":"I'll send the revised pilot agreement to Sofia tomorrow."}"#
                                .into(),
                    })
                } else if req.url.ends_with(CHAT_COMPLETIONS_PATH) {
                    Ok(CloudHttpResponse {
                        status: 200,
                        body: serde_json::json!({
                            "choices": [{
                                "message": {
                                    "content": r#"{"title":"Helios Pilot Sync","key_points":["Pilot approved"],"decisions":["Launch Monday"],"commitments":["I'll send the revised pilot agreement to Sofia tomorrow"],"action_items":["Send revised pilot agreement"]}"#
                                }
                            }]
                        })
                        .to_string(),
                    })
                } else {
                    Err(format!("Unexpected URL: {}", req.url))
                }
            }
        }

        let mock = MockTransport {
            captured: RefCell::new(Vec::new()),
        };
        let auth = CloudGatewayAuth {
            session_cookie: Some("sess-test".into()),
            api_key: None,
            delegation_token: None,
        };
        let transcript = transcribe_call_audio_with_transport(
            "https://api.eigna.ai",
            &auth,
            b"RIFF\x00\x00\x00\x00WAVEfmt ",
            &mock,
        )
        .expect("transcribe");
        assert!(transcript.contains("revised pilot agreement"));

        let note = summarize_call_transcript_with_transport(
            "https://api.eigna.ai",
            &auth,
            &transcript,
            "Call".into(),
            "Google Meet".into(),
            "2026-12-11 18:00".into(),
            &mock,
        )
        .expect("summarize");
        assert_eq!(note.title, "Helios Pilot Sync");
        assert_eq!(note.action_items, vec!["Send revised pilot agreement"]);
        assert_eq!(mock.captured.borrow().len(), 2);
    }
}
