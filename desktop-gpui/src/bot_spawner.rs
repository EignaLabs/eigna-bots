//! Conversational Bot-Spawns-Bot decision engine (`ReuseExistingModel` vs `CreateNewSpecialistModel`).
//!
//! Evaluates a user's Bot request (from Chat or New Bot Forge) across domain, modality, and
//! compliance boundaries against every model owned by the active organization. When an existing
//! own-weight specialist already covers the scope, the Bot spawns instantly at $0 extra training.
//! When a distinct domain, modality, or compliance boundary is needed, it explains why a new
//! own-weight specialist model is recommended and wires creation.

use crate::api::{
    eigna_model_uri, BotHandoffEvent, CoWorker, EignaModelTier, HandoffKind, HandoffStatus,
    ModelItem, DEFAULT_EIGNA_MODEL_ID, EIGNA_ORIGIN_HEADER_VALUE, EIGNA_PROTOCOL_HEADER,
    EIGNA_PROTOCOL_HEADER_VALUE,
};
use crate::engines::{DetectedLocalEngine, EngineAccount, EngineKind};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::Duration;

pub const TRAINING_METHOD_OWN_WEIGHTS: &str = "own_weights_specialist";
pub const MODEL_CREATIONS_PATH: &str = "/v1/onboarding/model-creations";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BotModality {
    Text,
    Code,
    VisionMedical,
    MediaImageVideo,
    Voice,
    Spatial3d,
}

impl BotModality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Code => "Code",
            Self::VisionMedical => "Medical imaging",
            Self::MediaImageVideo => "Image & video",
            Self::Voice => "Full-duplex voice",
            Self::Spatial3d => "3D & spatial",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComplianceBoundary {
    General,
    Clinical,
    Cybersecurity,
    Finance,
    Legal,
}

impl ComplianceBoundary {
    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General workspace",
            Self::Clinical => "Clinical & medical isolation",
            Self::Cybersecurity => "Verified cybersecurity clearance",
            Self::Finance => "Regulated finance isolation",
            Self::Legal => "Privileged legal isolation",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum SpawnDecision {
    ReuseExistingModel {
        model_id: String,
        model_name: String,
        reason: String,
        confidence: f32,
    },
    CreateNewSpecialistModel {
        suggested_kind: String,
        suggested_name: String,
        modality: BotModality,
        training_method: String,
        reason: String,
        confidence: f32,
    },
    UseHarnessModel {
        #[serde(default)]
        engine_account_id: Option<String>,
        engine_label: String,
        engine_kind: EngineKind,
        model_id: String,
        model_label: String,
        #[serde(default)]
        auto_connect_kind: Option<EngineKind>,
        reason: String,
        confidence: f32,
    },
}

impl SpawnDecision {
    pub fn is_reuse(&self) -> bool {
        matches!(self, Self::ReuseExistingModel { .. })
    }

    pub fn is_harness(&self) -> bool {
        matches!(self, Self::UseHarnessModel { .. })
    }

    pub fn harness_kind(&self) -> Option<EngineKind> {
        match self {
            Self::UseHarnessModel { engine_kind, .. } => Some(*engine_kind),
            _ => None,
        }
    }

    pub fn reason(&self) -> &str {
        match self {
            Self::ReuseExistingModel { reason, .. }
            | Self::CreateNewSpecialistModel { reason, .. }
            | Self::UseHarnessModel { reason, .. } => reason,
        }
    }

    pub fn badge_label(&self) -> String {
        match self {
            Self::ReuseExistingModel { model_name, .. } => {
                format!("Reusing existing model · {model_name}")
            }
            Self::CreateNewSpecialistModel { suggested_kind, .. } => {
                format!("Needs new own-weight specialist · {suggested_kind}")
            }
            Self::UseHarnessModel {
                engine_label,
                model_label,
                ..
            } => {
                let clean_model = model_label.trim();
                if clean_model.is_empty() || engine_label.contains(clean_model) {
                    format!("Using {engine_label}")
                } else {
                    format!("Using {engine_label} · {clean_model}")
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpawnProposalStatus {
    Pending,
    Created,
    Dismissed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotRequestProfile {
    pub domain: String,
    pub modality: BotModality,
    pub compliance_boundary: ComplianceBoundary,
    pub proposed_name: String,
    pub proposed_role: String,
    pub proposed_instructions: String,
    pub outfit_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotSpawnProposal {
    pub id: String,
    pub conversation_id: String,
    #[serde(default)]
    pub caller_bot_id: String,
    pub source_prompt: String,
    pub proposed_name: String,
    pub proposed_role: String,
    pub proposed_instructions: String,
    pub outfit_id: String,
    pub domain: String,
    pub modality: BotModality,
    pub compliance_boundary: ComplianceBoundary,
    pub recommended: SpawnDecision,
    pub override_decision: Option<SpawnDecision>,
    pub status: SpawnProposalStatus,
    pub creation_note: Option<String>,
}

/// Structured refusal returned when a Bot violates governance policy (e.g. a non-orchestrator
/// Bot attempting to spawn a new Bot, or an invalid group creation directive).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum BotActionRefusal {
    OrchestratorOnly {
        caller_bot_id: String,
        caller_bot_name: String,
        orchestrator_name: String,
    },
    UnknownCaller {
        caller_bot_id: String,
    },
    InvalidGroupRequest {
        reason: String,
    },
}

impl fmt::Display for BotActionRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OrchestratorOnly {
                caller_bot_name,
                orchestrator_name,
                ..
            } => write!(
                f,
                "{caller_bot_name} cannot spawn new Bots. Only {orchestrator_name} (Orchestrator) can create new Bots."
            ),
            Self::UnknownCaller { caller_bot_id } => {
                write!(f, "Unknown caller Bot '{caller_bot_id}'.")
            }
            Self::InvalidGroupRequest { reason } => write!(f, "{reason}"),
        }
    }
}

/// Structured `[SPAWN_BOT: ...]` directive emitted by an orchestrator Bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpawnBotDirective {
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub outfit_id: Option<String>,
    #[serde(default)]
    pub harness: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

/// Structured `[CREATE_GROUP: ...]` directive (allowed from ANY Bot).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGroupDirective {
    pub name: String,
    #[serde(alias = "memberBotIds", alias = "bots")]
    pub members: Vec<String>,
}

/// Structured `[ASK_BOT: {"to": "...", "message": "..."}]` or `@BotName` delegation directive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskBotDirective {
    pub to: String,
    pub message: String,
}

/// Enforces the strict orchestrator-only spawn policy against `coworkers`.
pub fn verify_orchestrator_caller<'a>(
    coworkers: &'a [CoWorker],
    caller_bot_id: &str,
) -> Result<&'a CoWorker, BotActionRefusal> {
    let caller = coworkers
        .iter()
        .find(|cw| cw.id == caller_bot_id)
        .ok_or_else(|| BotActionRefusal::UnknownCaller {
            caller_bot_id: caller_bot_id.to_string(),
        })?;
    if !caller.is_orchestrator {
        let orchestrator_name = coworkers
            .iter()
            .find(|cw| cw.is_orchestrator)
            .map(|cw| cw.name.clone())
            .unwrap_or_else(|| crate::state::ORCHESTRATOR_BOT_NAME.to_string());
        return Err(BotActionRefusal::OrchestratorOnly {
            caller_bot_id: caller.id.clone(),
            caller_bot_name: caller.name.clone(),
            orchestrator_name,
        });
    }
    Ok(caller)
}

/// Extracts bracketed directives of the form `[TAG: payload]`, handling nested JSON braces/brackets.
fn extract_bracket_directive_payloads(text: &str, tag: &str) -> Vec<String> {
    let prefix = format!("[{tag}:");
    let mut results = Vec::new();
    let mut search_from = 0usize;

    while let Some(rel) = text[search_from..].find(&prefix) {
        let start = search_from + rel + prefix.len();
        let bytes = text.as_bytes();
        let mut i = start;
        let mut bracket_depth = 1i32;
        let mut in_string = false;
        let mut escaped = false;
        let mut end_idx = None;

        while i < bytes.len() {
            let b = bytes[i];
            if in_string {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    in_string = false;
                }
            } else {
                match b {
                    b'"' => in_string = true,
                    b'[' => bracket_depth += 1,
                    b']' => {
                        bracket_depth -= 1;
                        if bracket_depth == 0 {
                            end_idx = Some(i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            i += 1;
        }

        if let Some(end) = end_idx {
            let payload = text[start..end].trim();
            if !payload.is_empty() {
                results.push(payload.to_string());
            }
            search_from = end + 1;
        } else {
            break;
        }
    }

    results
}

fn find_ascii_case_insensitive(haystack: &str, needle_lower: &str, from: usize) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle_lower.as_bytes();
    if n.is_empty() || from >= h.len() || n.len() > h.len() - from {
        return None;
    }
    'outer: for i in from..=(h.len() - n.len()) {
        for j in 0..n.len() {
            if h[i + j].to_ascii_lowercase() != n[j] {
                continue 'outer;
            }
        }
        return Some(i);
    }
    None
}

fn extract_think_blocks(raw: &str) -> (String, Vec<String>) {
    let mut visible = String::with_capacity(raw.len());
    let mut thoughts = Vec::new();
    let mut cursor = 0usize;

    while cursor < raw.len() {
        let next_think = find_ascii_case_insensitive(raw, "<think>", cursor);
        let next_thinking = find_ascii_case_insensitive(raw, "<thinking>", cursor);
        let next_open = match (next_think, next_thinking) {
            (Some(a), Some(b)) => {
                if a <= b {
                    Some((a, "<think>".len(), "</think>"))
                } else {
                    Some((b, "<thinking>".len(), "</thinking>"))
                }
            }
            (Some(a), None) => Some((a, "<think>".len(), "</think>")),
            (None, Some(b)) => Some((b, "<thinking>".len(), "</thinking>")),
            (None, None) => None,
        };

        let Some((open_idx, open_len, close_tag)) = next_open else {
            visible.push_str(&raw[cursor..]);
            break;
        };

        visible.push_str(&raw[cursor..open_idx]);
        let body_start = open_idx + open_len;
        if let Some(close_idx) = find_ascii_case_insensitive(raw, close_tag, body_start) {
            let inner = raw[body_start..close_idx].trim();
            if !inner.is_empty() {
                thoughts.push(inner.to_string());
            }
            cursor = close_idx + close_tag.len();
        } else {
            // Unclosed trailing `<think>...` block: move remainder into collapsible Thinking drawer.
            let inner = raw[body_start..].trim();
            if !inner.is_empty() {
                thoughts.push(inner.to_string());
            }
            cursor = raw.len();
        }
    }

    // Strip any orphaned closing tags left behind by malformed model output.
    let mut cleaned = visible;
    for stray in ["</think>", "</thinking>"] {
        while let Some(pos) = find_ascii_case_insensitive(&cleaned, stray, 0) {
            cleaned.replace_range(pos..pos + stray.len(), "");
        }
    }

    (cleaned, thoughts)
}

fn strip_bracket_directives(text: &str, tags: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut cursor = 0usize;

    while cursor < bytes.len() {
        let mut next_match: Option<(usize, usize)> = None;
        for tag in tags {
            let prefix = format!("[{tag}:");
            if let Some(rel) = text[cursor..].find(&prefix) {
                let idx = cursor + rel;
                if next_match.is_none_or(|(best_idx, _)| idx < best_idx) {
                    next_match = Some((idx, prefix.len()));
                }
            }
        }

        let Some((start_idx, prefix_len)) = next_match else {
            out.push_str(&text[cursor..]);
            break;
        };

        out.push_str(&text[cursor..start_idx]);
        let mut i = start_idx + prefix_len;
        let mut bracket_depth = 1i32;
        let mut in_string = false;
        let mut escaped = false;
        let mut end_idx = None;

        while i < bytes.len() {
            let b = bytes[i];
            if in_string {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    in_string = false;
                }
            } else {
                match b {
                    b'"' => in_string = true,
                    b'[' => bracket_depth += 1,
                    b']' => {
                        bracket_depth -= 1;
                        if bracket_depth == 0 {
                            end_idx = Some(i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            i += 1;
        }

        if let Some(end) = end_idx {
            cursor = end + 1;
        } else {
            // Unclosed truncated control directive at EOF: strip remainder rather than leaking JSON.
            cursor = bytes.len();
        }
    }

    out
}

fn normalize_cleaned_chat_whitespace(text: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let mut consecutive_blank = 0usize;
    for raw_line in text.lines() {
        let trimmed_end = raw_line.trim_end();
        if trimmed_end.trim().is_empty() {
            consecutive_blank += 1;
            if consecutive_blank <= 1 && !lines.is_empty() {
                lines.push("");
            }
        } else {
            consecutive_blank = 0;
            lines.push(trimmed_end);
        }
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines.join("\n").trim().to_string()
}

/// Extracts all `<think>...</think>` and `<thinking>...</thinking>` blocks (including unclosed
/// trailing blocks) into `reasoning_content` and strips raw `[SPAWN_BOT: ...]`, `[ASK_BOT: ...]`,
/// `[CREATE_GROUP: ...]`, and `[CLOUD_EXEC: ...]` control directives from visible chat text.
pub fn sanitize_assistant_turn_output(
    raw_content: &str,
    existing_reasoning: Option<String>,
) -> (String, Option<String>) {
    let (without_think, extracted_thoughts) = extract_think_blocks(raw_content);
    let without_directives = strip_bracket_directives(
        &without_think,
        &[
            "SPAWN_BOT",
            "ASK_BOT",
            "CREATE_GROUP",
            "CLOUD_EXEC",
            "CONNECT_PLUGIN",
        ],
    );
    let visible = normalize_cleaned_chat_whitespace(&without_directives);

    let mut reasoning_parts: Vec<String> = Vec::new();
    if let Some(existing) = existing_reasoning {
        let trimmed = existing.trim();
        if !trimmed.is_empty() {
            reasoning_parts.push(trimmed.to_string());
        }
    }
    for thought in extracted_thoughts {
        let clean = thought.trim();
        if clean.is_empty() {
            continue;
        }
        if !reasoning_parts
            .iter()
            .any(|existing| existing == clean || existing.contains(clean))
        {
            reasoning_parts.push(clean.to_string());
        }
    }

    let merged_reasoning = if reasoning_parts.is_empty() {
        None
    } else {
        Some(reasoning_parts.join("\n\n"))
    };
    (visible, merged_reasoning)
}

/// Parses `[SPAWN_BOT: {"name": "...", "role": "...", "instructions": "..."}]` or `[SPAWN_BOT: Name]`.
pub fn parse_spawn_bot_directives(text: &str) -> Vec<SpawnBotDirective> {
    let mut out = Vec::new();
    for payload in extract_bracket_directive_payloads(text, "SPAWN_BOT") {
        if payload.starts_with('{') {
            if let Ok(mut parsed) = serde_json::from_str::<SpawnBotDirective>(&payload) {
                parsed.name = parsed.name.trim().to_string();
                if !parsed.name.is_empty() {
                    out.push(parsed);
                }
            }
        } else {
            let clean = payload.trim().trim_matches('"').trim().to_string();
            if !clean.is_empty() {
                out.push(SpawnBotDirective {
                    name: clean,
                    role: String::new(),
                    instructions: String::new(),
                    outfit_id: None,
                    harness: None,
                    model: None,
                });
            }
        }
    }
    out
}

/// Normalizes a plugin name or alias (e.g. `"Google Calendar"`, `"gcal"`, `"github"`) into its
/// canonical plugin slug, checking built-in aliases first and then `available_plugins`.
pub fn normalize_plugin_slug_alias(
    raw: &str,
    available_plugins: &[crate::api::PluginItem],
) -> Option<String> {
    let cleaned = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '.' | ',' | '!' | '?'))
        .to_ascii_lowercase();
    if cleaned.is_empty() {
        return None;
    }

    const ALIASES: &[(&str, &str)] = &[
        ("google-workspace", "google-workspace"),
        ("google workspace", "google-workspace"),
        ("gworkspace", "google-workspace"),
        ("google-calendar", "google-calendar"),
        ("google calendar", "google-calendar"),
        ("gcalendar", "google-calendar"),
        ("gcal", "google-calendar"),
        ("google-drive", "google-drive"),
        ("google drive", "google-drive"),
        ("gdrive", "google-drive"),
        ("google-sheets", "google-sheets"),
        ("google sheets", "google-sheets"),
        ("gsheets", "google-sheets"),
        ("gmail", "gmail"),
        ("github", "github"),
        ("git hub", "github"),
        ("slack", "slack"),
        ("linear", "linear"),
        ("stripe", "stripe"),
        ("figma", "figma"),
        ("telegram", "telegram"),
        ("whatsapp", "whatsapp"),
        ("whatsapp business", "whatsapp"),
        ("signal", "signal"),
        ("higgsfield", "higgsfield"),
        ("blender", "blender"),
        ("1password", "onepassword"),
        ("onepassword", "onepassword"),
        ("edel-markets", "edel-markets"),
        ("edel markets", "edel-markets"),
        ("zernio", "zernio"),
    ];

    for (alias, slug) in ALIASES {
        if cleaned == *alias {
            return Some((*slug).to_string());
        }
    }

    for item in available_plugins {
        if item.id.eq_ignore_ascii_case(&cleaned) || item.name.eq_ignore_ascii_case(&cleaned) {
            return Some(item.id.clone());
        }
    }

    for spec in crate::plugins::BUILTIN_PLUGINS {
        if spec.slug.eq_ignore_ascii_case(&cleaned) || spec.name.eq_ignore_ascii_case(&cleaned) {
            return Some(spec.slug.to_string());
        }
    }

    None
}

/// Parses `[CONNECT_PLUGIN: <plugin_id>]` or `[CONNECT_PLUGIN: {"id": "<plugin_id>"}]` directives
/// emitted by Orchestrator or any Bot.
pub fn parse_connect_plugin_directives(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for payload in extract_bracket_directive_payloads(text, "CONNECT_PLUGIN") {
        let candidate = if payload.starts_with('{') {
            serde_json::from_str::<serde_json::Value>(&payload)
                .ok()
                .and_then(|v| {
                    v.get("id")
                        .or_else(|| v.get("plugin"))
                        .or_else(|| v.get("slug"))
                        .and_then(|s| s.as_str())
                        .map(|s| s.to_string())
                })
        } else {
            Some(payload)
        };
        if let Some(raw) = candidate {
            let trimmed = raw
                .trim()
                .trim_matches(|c: char| matches!(c, '"' | '\'' | '`'))
                .to_string();
            let resolved = normalize_plugin_slug_alias(&trimmed, &[])
                .unwrap_or_else(|| trimmed.to_ascii_lowercase().replace(' ', "-"));
            if !resolved.is_empty() && !out.iter().any(|existing| existing == &resolved) {
                out.push(resolved);
            }
        }
    }
    out
}

/// Detects direct user requests to connect a plugin (e.g. `"connect github"`,
/// `"connect google calendar"`, `"conectar gmail"`, `"link my slack"`).
///
/// Returns the canonical plugin slug when the prompt clearly asks to connect/link a specific
/// plugin, and `None` for disconnect requests or general discussion.
pub fn detect_connect_plugin_intent(
    prompt: &str,
    available_plugins: &[crate::api::PluginItem],
) -> Option<String> {
    let trimmed = prompt.trim();
    if trimmed.is_empty() || trimmed.len() > 220 {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();

    const NEGATIVE_VERBS: &[&str] = &[
        "disconnect",
        "unlink",
        "remove",
        "revoke",
        "disable",
        "desconectar",
        "desconecta",
        "desvincular",
        "trennen",
    ];
    if NEGATIVE_VERBS.iter().any(|v| lower.contains(v)) {
        return None;
    }

    const CONNECT_VERBS: &[&str] = &[
        "connect ",
        "connect my ",
        "connect to ",
        "link ",
        "link my ",
        "authorize ",
        "sign in to ",
        "login to ",
        "log in to ",
        "conectar ",
        "conecta ",
        "conectame ",
        "conéctame ",
        "vincular ",
        "vincula ",
        "verbinden ",
        "verbinde ",
    ];
    if !CONNECT_VERBS.iter().any(|v| lower.contains(v)) {
        return None;
    }

    const PHRASE_ALIASES: &[(&str, &str)] = &[
        ("google workspace", "google-workspace"),
        ("google-workspace", "google-workspace"),
        ("google calendar", "google-calendar"),
        ("google-calendar", "google-calendar"),
        ("gcalendar", "google-calendar"),
        ("gcal", "google-calendar"),
        ("google drive", "google-drive"),
        ("google-drive", "google-drive"),
        ("gdrive", "google-drive"),
        ("google sheets", "google-sheets"),
        ("google-sheets", "google-sheets"),
        ("gsheets", "google-sheets"),
        ("edel markets", "edel-markets"),
        ("edel-markets", "edel-markets"),
        ("whatsapp business", "whatsapp"),
        ("whatsapp", "whatsapp"),
        ("gmail", "gmail"),
        ("github", "github"),
        ("git hub", "github"),
        ("slack", "slack"),
        ("linear", "linear"),
        ("stripe", "stripe"),
        ("figma", "figma"),
        ("telegram", "telegram"),
        ("signal", "signal"),
        ("higgsfield", "higgsfield"),
        ("blender", "blender"),
        ("1password", "onepassword"),
        ("onepassword", "onepassword"),
        ("zernio", "zernio"),
    ];

    let contains_word_phrase = |haystack: &str, needle: &str| -> bool {
        let mut search_from = 0usize;
        while let Some(rel) = haystack[search_from..].find(needle) {
            let start = search_from + rel;
            let end = start + needle.len();
            let left_ok = start == 0
                || !haystack[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric());
            let right_ok = end == haystack.len()
                || !haystack[end..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric());
            if left_ok && right_ok {
                return true;
            }
            search_from = end;
        }
        false
    };

    for (phrase, slug) in PHRASE_ALIASES {
        if contains_word_phrase(&lower, phrase) {
            return Some((*slug).to_string());
        }
    }

    for item in available_plugins {
        let id_low = item.id.trim().to_ascii_lowercase();
        let name_low = item.name.trim().to_ascii_lowercase();
        if (!id_low.is_empty() && id_low.len() >= 2 && contains_word_phrase(&lower, &id_low))
            || (!name_low.is_empty()
                && name_low.len() >= 2
                && contains_word_phrase(&lower, &name_low))
        {
            return Some(item.id.clone());
        }
    }

    None
}

/// Parses `[CREATE_GROUP: {"name": "Launch Crew", "members": ["Coding Bot", "Research Scout"]}]`.
pub fn parse_create_group_directives(text: &str) -> Vec<CreateGroupDirective> {
    let mut out = Vec::new();
    for payload in extract_bracket_directive_payloads(text, "CREATE_GROUP") {
        if let Ok(mut parsed) = serde_json::from_str::<CreateGroupDirective>(&payload) {
            parsed.name = parsed.name.trim().to_string();
            parsed.members = parsed
                .members
                .into_iter()
                .map(|m| m.trim().to_string())
                .filter(|m| !m.is_empty())
                .collect();
            if !parsed.name.is_empty() {
                out.push(parsed);
            }
        }
    }
    out
}

/// Detects natural-language group creation requests (EN & ES) referencing existing created Bots.
/// Example: `"Create a group called Release Crew with Coding Bot and Research Scout"`.
pub fn detect_create_group_intent(
    prompt: &str,
    existing_bots: &[CoWorker],
) -> Option<CreateGroupDirective> {
    let normalized = normalize_search_text(prompt);
    if normalized.is_empty() {
        return None;
    }
    let has_group_verb = [
        "create a group",
        "create group",
        "make a group",
        "start a group",
        "new group",
        "form a group",
        "crea un grupo",
        "crear un grupo",
        "haz un grupo",
        "nuevo grupo",
    ]
    .iter()
    .any(|p| normalized.contains(p));
    if !has_group_verb {
        return None;
    }

    // Match existing created Bots mentioned by name or ID in the prompt.
    let mut matched_ids = Vec::new();
    for bot in existing_bots {
        let name_norm = normalize_search_text(&bot.name);
        let id_norm = normalize_search_text(&bot.id);
        if (!name_norm.is_empty() && normalized.contains(&name_norm))
            || (!id_norm.is_empty() && contains_word(&normalized, &id_norm))
        {
            matched_ids.push(bot.id.clone());
        }
    }
    if matched_ids.len() < 2 {
        return None;
    }

    let group_name =
        extract_group_name_from_prompt(prompt).unwrap_or_else(|| "Bot Group".to_string());
    Some(CreateGroupDirective {
        name: group_name,
        members: matched_ids,
    })
}

fn extract_group_name_from_prompt(prompt: &str) -> Option<String> {
    // Check quoted name first (e.g. `Create a group "Launch Crew" with ...`).
    if let Some(q1) = prompt.find('"') {
        if let Some(q2) = prompt[q1 + 1..].find('"') {
            let candidate = prompt[q1 + 1..q1 + 1 + q2].trim();
            if !candidate.is_empty() {
                return Some(candidate.to_string());
            }
        }
    }
    // Use ASCII lowercasing so byte indices map 1:1 to `prompt` even with Unicode chars like `İ`.
    let lower = prompt.to_ascii_lowercase();
    for marker in ["called ", "named ", "llamado ", "con nombre "] {
        if let Some(pos) = lower.find(marker) {
            let after_start = pos + marker.len();
            if !prompt.is_char_boundary(after_start) {
                continue;
            }
            let after = prompt[after_start..].trim();
            let after_lower = after.to_ascii_lowercase();
            let end = [" with ", " using ", " for ", " con ", " para ", "\n"]
                .iter()
                .filter_map(|stop| after_lower.find(stop))
                .min()
                .unwrap_or(after.len());
            let clean = after
                .get(..end)
                .unwrap_or(after)
                .trim()
                .trim_matches(['"', '\'', ':', '.', ',']);
            if !clean.is_empty() {
                return Some(clean.to_string());
            }
        }
    }
    None
}

/// Parses `[ASK_BOT: {"to": "Coding Bot", "message": "..."}]` and `@BotName` delegations
/// referencing real existing Bots in `existing_bots` (excluding `caller_bot_id`).
pub fn parse_ask_bot_directives(
    text: &str,
    existing_bots: &[CoWorker],
    caller_bot_id: &str,
) -> Vec<AskBotDirective> {
    let mut out = Vec::new();

    for payload in extract_bracket_directive_payloads(text, "ASK_BOT") {
        if let Ok(mut parsed) = serde_json::from_str::<AskBotDirective>(&payload) {
            parsed.to = parsed.to.trim().to_string();
            parsed.message = parsed.message.trim().to_string();
            if !parsed.to.is_empty() {
                out.push(parsed);
            }
        }
    }

    // Also parse `@BotName` delegations against created Bots (longest name first to avoid partial match).
    let mut bots_sorted: Vec<&CoWorker> = existing_bots
        .iter()
        .filter(|b| b.id != caller_bot_id && !b.name.trim().is_empty())
        .collect();
    bots_sorted.sort_by_key(|a| std::cmp::Reverse(a.name.len()));

    // ASCII lowercasing guarantees identical byte offsets with `text` for all UTF-8 inputs.
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let mut search = 0usize;
    while let Some(rel) = text[search..].find('@') {
        let at_idx = search + rel;
        let boundary_ok = at_idx == 0
            || bytes[at_idx - 1].is_ascii_whitespace()
            || matches!(bytes[at_idx - 1], b'(' | b'[' | b':' | b'-');
        if boundary_ok {
            let after_lower = &lower[at_idx + 1..];
            let after_orig = &text[at_idx + 1..];
            if let Some(bot) = bots_sorted.iter().find(|b| {
                let name_low = b.name.to_ascii_lowercase();
                if !after_lower.starts_with(&name_low) {
                    return false;
                }
                let next_ch = after_lower
                    .get(name_low.len()..)
                    .and_then(|s| s.chars().next());
                next_ch.is_none_or(|c| !c.is_ascii_alphanumeric())
            }) {
                let tail = after_orig.get(bot.name.len()..).unwrap_or("").trim();
                let line_end = tail.find('\n').unwrap_or(tail.len());
                let msg = tail[..line_end]
                    .trim_start_matches([':', ',', '-', ' '])
                    .trim();
                let summary = if msg.is_empty() {
                    format!("Delegated to {}", bot.name)
                } else {
                    msg.chars().take(120).collect()
                };
                if !out.iter().any(|existing| {
                    existing.to.eq_ignore_ascii_case(&bot.name)
                        || existing.to.eq_ignore_ascii_case(&bot.id)
                }) {
                    out.push(AskBotDirective {
                        to: bot.name.clone(),
                        message: summary,
                    });
                }
                let next_search = (at_idx + 1 + bot.name.len()).min(text.len());
                search = if text.is_char_boundary(next_search) {
                    next_search
                } else {
                    at_idx + 1
                };
                continue;
            }
        }
        search = at_idx + 1;
    }

    out
}

/// Resolves a Bot name or ID case-insensitively against `existing_bots`.
pub fn resolve_existing_bot<'a>(
    existing_bots: &'a [CoWorker],
    query: &str,
) -> Option<&'a CoWorker> {
    let clean = query.trim();
    if clean.is_empty() {
        return None;
    }
    existing_bots
        .iter()
        .find(|b| b.id.eq_ignore_ascii_case(clean) || b.name.eq_ignore_ascii_case(clean))
}

/// Converts parsed `[ASK_BOT: ...]` / `@BotName` delegations into typed `BotHandoffEvent` items
/// linked to real created target Bots.
pub fn build_bot_to_bot_handoffs(
    caller: &CoWorker,
    existing_bots: &[CoWorker],
    response_text: &str,
    id_prefix: &str,
) -> Vec<BotHandoffEvent> {
    let directives = parse_ask_bot_directives(response_text, existing_bots, &caller.id);
    let mut events = Vec::new();
    for (idx, directive) in directives.into_iter().enumerate() {
        if let Some(target) = resolve_existing_bot(existing_bots, &directive.to) {
            if target.id == caller.id {
                continue;
            }
            let summary = if directive.message.trim().is_empty() {
                format!("Delegated task to {}", target.name)
            } else {
                directive.message.chars().take(120).collect()
            };
            let uri = crate::api::canonical_bot_uri(&target.id).canonical();
            events.push(BotHandoffEvent {
                id: format!("{id_prefix}-b2b-{}", idx + 1),
                from_bot_id: caller.id.clone(),
                from_bot_name: caller.name.clone(),
                to_bot_id: Some(target.id.clone()),
                to_name: target.name.clone(),
                kind: HandoffKind::BotToBot,
                status: HandoffStatus::Completed,
                summary,
                target_conversation_id: None,
                target_group_id: None,
                transport_label: Some(format!("ACP · {uri}")),
                elapsed_ms: None,
            });
        }
    }
    events
}

impl BotSpawnProposal {
    pub fn effective_decision(&self) -> &SpawnDecision {
        self.override_decision.as_ref().unwrap_or(&self.recommended)
    }

    /// Manually cycles between the recommended choice and Eigna own-weight alternatives.
    pub fn toggle_override(&mut self, existing_models: &[ModelItem]) {
        let make_reuse = || {
            let (model_id, model_name) =
                pick_fallback_reusable_model(&self.domain, existing_models);
            SpawnDecision::ReuseExistingModel {
                model_id,
                model_name: model_name.clone(),
                reason: format!(
                    "Manual override: reuse {model_name} right away with $0 extra training."
                ),
                confidence: 0.72,
            }
        };
        let make_specialist = || {
            build_create_specialist_decision(
                &self.domain,
                self.modality,
                self.compliance_boundary,
                Some(
                    "Manual override: train a dedicated own-weight specialist model for this Bot.",
                ),
            )
        };

        if self.recommended.is_harness() {
            match self.effective_decision() {
                SpawnDecision::UseHarnessModel { .. } => {
                    self.override_decision = Some(make_reuse());
                }
                SpawnDecision::ReuseExistingModel { .. } => {
                    self.override_decision = Some(make_specialist());
                }
                SpawnDecision::CreateNewSpecialistModel { .. } => {
                    self.override_decision = None;
                }
            }
            return;
        }

        let currently_reuse = self.effective_decision().is_reuse();
        if currently_reuse {
            if self.recommended.is_reuse() {
                self.override_decision = Some(make_specialist());
            } else {
                self.override_decision = None;
            }
        } else if !self.recommended.is_reuse() {
            self.override_decision = Some(make_reuse());
        } else {
            self.override_decision = None;
        }
    }
}

/// Returns true when a conversational message asks to create or spawn a new Bot (EN & ES).
pub fn detect_spawn_intent(prompt: &str) -> bool {
    let normalized = normalize_search_text(prompt);
    if normalized.is_empty() {
        return false;
    }

    let question_only_prefixes = [
        "how does ",
        "how do ",
        "what bots ",
        "which bots ",
        "list my bots",
        "show my bots",
        "como funciona ",
        "que bots ",
    ];
    if question_only_prefixes
        .iter()
        .any(|p| normalized.starts_with(p))
    {
        return false;
    }

    let targets_bot = [
        " bot",
        "bot ",
        " bots",
        "assistant",
        "asistente",
        "agente",
        "agent",
    ]
    .iter()
    .any(|kw| normalized.contains(kw) || normalized == "bot");
    if !targets_bot {
        return false;
    }

    let verbs = [
        "create a ",
        "create an ",
        "create another ",
        "create new ",
        "create my ",
        "create one ",
        "create bot",
        "make a ",
        "make an ",
        "make me a ",
        "make another ",
        "make bot",
        "spin up ",
        "spawn a ",
        "spawn an ",
        "spawn another ",
        "spawn new ",
        "spawn bot",
        "build a ",
        "build an ",
        "build me a ",
        "build bot",
        "add a ",
        "add an ",
        "add another ",
        "add new ",
        "set up a ",
        "setup a ",
        "launch a ",
        "new bot",
        "crea un ",
        "crea una ",
        "crea otro ",
        "crea otra ",
        "crea nuevo ",
        "crea nueva ",
        "crea bot",
        "crear un ",
        "crear una ",
        "crear otro ",
        "crear otra ",
        "crear nuevo ",
        "crear nueva ",
        "crear bot",
        "creame un ",
        "creame una ",
        "cree un ",
        "cree una ",
        "haz un ",
        "haz una ",
        "haz bot",
        "hazme un ",
        "hazme una ",
        "monta un ",
        "monta una ",
        "lanza un ",
        "lanza una ",
        "anade un ",
        "anade una ",
        "agrega un ",
        "agrega una ",
        "configura un ",
        "configura una ",
        "arma un ",
        "arma una ",
        "nuevo bot",
        "nueva bot",
        "quiero un bot",
        "quiero una bot",
        "quiero crear un bot",
        "necesito un bot",
        "necesito crear un bot",
        "puedes crear un bot",
        "podrias crear un bot",
    ];
    verbs.iter().any(|v| normalized.contains(v))
}

/// Formats a crisp Orchestrator Bot assistant reply summarizing a prepared `BotSpawnProposal`
/// (in Spanish when the user wrote in Spanish/Spanglish, otherwise English), pointing directly
/// to the inline **Create Bot** card below so Orchestrator Bot never falls through to an LLM
/// refusal when binding connected external harnesses behind the Privacy Firewall.
pub fn format_spawn_proposal_reply(proposal: &BotSpawnProposal, prompt: &str) -> String {
    let lower = normalize_search_text(prompt);
    let is_spanish = [
        "crea ",
        "crear ",
        "creame ",
        "haz ",
        "hazme ",
        "quiero ",
        "necesito ",
        "nuevo bot",
        "nueva bot",
        "usando ",
        "asistente",
        " con ",
        " para ",
    ]
    .iter()
    .any(|kw| lower.contains(kw));

    let name = &proposal.proposed_name;
    match proposal.effective_decision() {
        SpawnDecision::UseHarnessModel {
            engine_label,
            model_label,
            auto_connect_kind,
            ..
        } => {
            let model_clean = model_label.trim();
            let target = if model_clean.is_empty() || engine_label.contains(model_clean) {
                format!("**{engine_label}**")
            } else {
                format!("**{engine_label}** (`{model_clean}`)")
            };
            if is_spanish {
                if auto_connect_kind.is_some() {
                    format!(
                        "Preparé **{name}** con {target} detrás del Eigna Privacy Firewall (conectará el harness automáticamente al crearlo). Haz clic en **Create Bot** abajo para lanzarlo."
                    )
                } else {
                    format!(
                        "Preparé **{name}** usando tu harness conectado {target} detrás del Eigna Privacy Firewall. Haz clic en **Create Bot** abajo para lanzarlo."
                    )
                }
            } else if auto_connect_kind.is_some() {
                format!(
                    "Prepared **{name}** bound to {target} behind the Eigna Privacy Firewall (will connect the harness automatically on create). Click **Create Bot** below to launch it."
                )
            } else {
                format!(
                    "Prepared **{name}** using your connected {target} harness behind the Eigna Privacy Firewall. Click **Create Bot** below to launch it."
                )
            }
        }
        SpawnDecision::ReuseExistingModel { model_name, .. } => {
            if is_spanish {
                format!(
                    "Preparé **{name}** reutilizando tu modelo **{model_name}** (sin entrenamiento adicional). Haz clic en **Create Bot** abajo para lanzarlo."
                )
            } else {
                format!(
                    "Prepared **{name}** reusing your existing **{model_name}** model ($0 extra training). Click **Create Bot** below to launch it."
                )
            }
        }
        SpawnDecision::CreateNewSpecialistModel { suggested_name, .. } => {
            if is_spanish {
                format!(
                    "Preparé **{name}** con un nuevo modelo especialista propio **{suggested_name}**. Haz clic en **Create Bot** abajo para lanzarlo."
                )
            } else {
                format!(
                    "Prepared **{name}** with a dedicated own-weight specialist **{suggested_name}**. Click **Create Bot** below to launch it."
                )
            }
        }
    }
}

fn normalize_search_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.trim().to_lowercase().chars() {
        let mapped = match ch {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            other => other,
        };
        out.push(mapped);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn contains_any(text: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| text.contains(p))
}

fn contains_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
        .any(|tok| tok == word)
}

/// Classifies a Bot description into canonical Eigna domain, modality, compliance boundary,
/// and clean default identity metadata.
pub fn classify_bot_request(description: &str, role_hint: Option<&str>) -> BotRequestProfile {
    let combined_raw = match role_hint.map(str::trim).filter(|s| !s.is_empty()) {
        Some(role) if !description.trim().is_empty() => format!("{role}. {description}"),
        Some(role) => role.to_string(),
        None => description.trim().to_string(),
    };
    let lower = normalize_search_text(&combined_raw);

    // 1. Modality detection (check specialized modalities before text fallback).
    let is_medical_imaging = contains_any(
        &lower,
        &[
            "mri",
            "dicom",
            "radiolog",
            "x-ray",
            "xray",
            "radiograph",
            "ultrasound",
            "mammogra",
            "histopath",
            "resonancia",
            "tomografia",
            "ecografia",
            "medical imaging",
            "ct scan",
            "mri/ct",
        ],
    ) || (contains_word(&lower, "ct")
        && contains_any(
            &lower,
            &["scan", "review", "imaging", "clinical", "chest", "brain"],
        ));

    let is_media_image_video = contains_any(
        &lower,
        &[
            "video editor",
            "video production",
            "video generation",
            "short-form video",
            "motion graphics",
            "thumbnail",
            "image generation",
            "render video",
            "podcast editing",
            "audio mastering",
            "color grading",
            "reel",
            "storyboard",
            "edicion de video",
            "generar video",
            "generar imagenes",
        ],
    ) || (contains_word(&lower, "video")
        && !contains_any(&lower, &["call", "meeting", "transcript"]));

    let is_voice = contains_any(
        &lower,
        &[
            "full-duplex",
            "voice bot",
            "voice agent",
            "phone receptionist",
            "phone call",
            "voice receptionist",
            "call center",
            "speech-to-speech",
            "agente de voz",
            "recepcion telefonica",
            "llamadas de voz",
        ],
    );

    let is_spatial_3d = contains_any(
        &lower,
        &[
            "3d model",
            "3d asset",
            "blender",
            "cad ",
            " cad",
            "mesh ",
            "unreal engine",
            "unity 3d",
            "spatial design",
            "modelado 3d",
        ],
    );

    let lower_without_harness_code = lower
        .replace("claude code", "claude")
        .replace("claude-code", "claude")
        .replace("open code", "opencode")
        .replace("open-code", "opencode");

    let is_coding = contains_any(
        &lower_without_harness_code,
        &[
            "rust",
            "typescript",
            "javascript",
            "python",
            "golang",
            "backend",
            "frontend",
            "full-stack",
            "fullstack",
            "devops",
            "kubernetes",
            "docker",
            "code review",
            "pull request",
            "compiler",
            "debugging",
            "microservice",
            "graphql",
            "postgres",
            "sql migration",
            "software engineer",
            "programacion",
            "codigo",
            "desarrollo",
        ],
    ) || contains_word(&lower_without_harness_code, "code")
        || contains_word(&lower_without_harness_code, "coding")
        || contains_word(&lower_without_harness_code, "api");

    // 2. Domain & compliance boundary detection.
    let is_biomedicine = contains_any(
        &lower,
        &[
            "biomedic",
            "genomic",
            "protein folding",
            "drug discovery",
            "crispr",
            "bioinformatic",
            "molecular docking",
            "clinical trial protocol",
        ],
    );

    let is_medicine = is_medical_imaging
        || contains_any(
            &lower,
            &[
                "clinical",
                "patient",
                "hospital",
                "diagnosis",
                "triage nurse",
                "physician",
                "medical",
                "pathology",
                "cardiology",
                "oncology",
                "ehr",
                "hipaa",
                "medico",
                "paciente",
                "clinico",
            ],
        );

    let is_cybersecurity = contains_any(
        &lower,
        &[
            "pentest",
            "penetration test",
            "red team",
            "offensive security",
            "exploit research",
            "exploit dev",
            "zero-day",
            "cybersecurity",
            "ciberseguridad",
            "vulnerability research",
            "reverse engineering malware",
        ],
    );

    let is_security_defensive = !is_cybersecurity
        && contains_any(
            &lower,
            &[
                "blue team",
                "soc analyst",
                "defensive security",
                "siem",
                "security audit",
                "appsec",
                "incident response",
                "seguridad defensiva",
            ],
        );

    let is_legal = contains_any(
        &lower,
        &[
            "legal",
            "contract review",
            "nda ",
            " nda",
            "litigation",
            "paralegal",
            "general counsel",
            "gdpr",
            "regulatory filing",
            "abogado",
            "juridico",
            "contrato",
        ],
    );

    let is_finance = !is_coding
        && contains_any(
            &lower,
            &[
                "finance",
                "financial",
                "accounting",
                "treasury",
                "tax filing",
                "portfolio",
                "trading",
                "risk desk",
                "invoice reconciliation",
                "payroll",
                "audit",
                "contabilidad",
                "finanzas",
                "tesoreria",
            ],
        );

    let is_sport = contains_any(
        &lower,
        &[
            "sport",
            "athlete",
            "biomechanic",
            "coaching plan",
            "marathon",
            "deporte",
            "entrenamiento deportivo",
        ],
    );

    let is_business = contains_any(
        &lower,
        &[
            "social media",
            "newsletter",
            "marketing",
            "sales",
            "crm",
            "customer support",
            "operations",
            "outreach",
            "copywriting",
            "growth",
            "business",
            "press release",
            "onboarding",
            "redes sociales",
            "boletin",
            "ventas",
            "operaciones",
            "atencion al cliente",
            "receptionist",
            "recepcion",
        ],
    );

    let domain = if is_biomedicine {
        "biomedicine"
    } else if is_medicine {
        "medicine"
    } else if is_cybersecurity {
        "cybersecurity"
    } else if is_security_defensive {
        "security"
    } else if is_spatial_3d {
        "3d"
    } else if is_media_image_video {
        "media"
    } else if is_coding {
        "coding"
    } else if is_legal {
        "legal"
    } else if is_finance {
        "finance"
    } else if is_sport {
        "sport"
    } else if is_business {
        "business"
    } else {
        "custom"
    };

    let modality = if is_medical_imaging {
        BotModality::VisionMedical
    } else if is_voice {
        BotModality::Voice
    } else if is_spatial_3d {
        BotModality::Spatial3d
    } else if is_media_image_video {
        BotModality::MediaImageVideo
    } else if is_coding {
        BotModality::Code
    } else {
        BotModality::Text
    };

    let compliance_boundary = if is_biomedicine || is_medicine {
        ComplianceBoundary::Clinical
    } else if is_cybersecurity {
        ComplianceBoundary::Cybersecurity
    } else if is_legal {
        ComplianceBoundary::Legal
    } else if is_finance {
        ComplianceBoundary::Finance
    } else {
        ComplianceBoundary::General
    };

    let (proposed_name, proposed_role, outfit_id) =
        derive_bot_identity(&lower, domain, modality, role_hint);
    let proposed_instructions = build_instructions(
        &proposed_name,
        &proposed_role,
        description,
        domain,
        modality,
    );

    BotRequestProfile {
        domain: domain.to_string(),
        modality,
        compliance_boundary,
        proposed_name,
        proposed_role,
        proposed_instructions,
        outfit_id: outfit_id.to_string(),
    }
}

fn derive_bot_identity(
    lower: &str,
    domain: &str,
    modality: BotModality,
    role_hint: Option<&str>,
) -> (String, String, &'static str) {
    if let Some(role) = role_hint.map(str::trim).filter(|s| !s.is_empty()) {
        let name = if role.to_ascii_lowercase().ends_with("bot") {
            role.to_string()
        } else {
            format!("{role} Bot")
        };
        return (name, role.to_string(), outfit_for_domain(domain));
    }

    if modality == BotModality::VisionMedical {
        let prefix = if lower.contains("german") || lower.contains("aleman") {
            "German Radiology Bot"
        } else {
            "Radiology Review Bot"
        };
        return (prefix.into(), "MRI & CT clinical review".into(), "b07");
    }
    if lower.contains("social media") || lower.contains("redes sociales") {
        let role = if lower.contains("newsletter") || lower.contains("boletin") {
            "Social media & newsletter"
        } else {
            "Social media operations"
        };
        return ("Social & Newsletter Bot".into(), role.into(), "b05");
    }
    if lower.contains("newsletter") || lower.contains("boletin") {
        return (
            "Newsletter Bot".into(),
            "Editorial & newsletter".into(),
            "b05",
        );
    }
    if lower.contains("rust") && lower.contains("billing") {
        return (
            "Rust Billing Bot".into(),
            "Rust backend & billing".into(),
            "b02",
        );
    }
    if lower.contains("rust") {
        return ("Rust Backend Bot".into(), "Rust engineering".into(), "b02");
    }
    if modality == BotModality::Voice {
        return (
            "Voice Reception Bot".into(),
            "Full-duplex voice operations".into(),
            "b09",
        );
    }

    let (name, role) = match domain {
        "coding" => ("Backend Engineering Bot", "Software engineering"),
        "medicine" => ("Clinical Assistant Bot", "Clinical operations"),
        "biomedicine" => ("Biomedicine Research Bot", "Biomedical research"),
        "cybersecurity" => ("Cybersecurity Research Bot", "Verified security research"),
        "security" => ("Defensive Security Bot", "Security operations"),
        "legal" => ("Legal Review Bot", "Contracts & compliance"),
        "finance" => ("Finance Ops Bot", "Accounting & financial risk"),
        "media" => ("Media Studio Bot", "Image & video production"),
        "3d" => ("3D Spatial Bot", "3D modeling & CAD"),
        "sport" => ("Performance Coach Bot", "Athletic coaching"),
        "business" => ("Business Ops Bot", "Operations & communications"),
        _ => ("Workspace Specialist Bot", "Focused workflow automation"),
    };
    (name.into(), role.into(), outfit_for_domain(domain))
}

fn outfit_for_domain(domain: &str) -> &'static str {
    match domain {
        "coding" => "b02",
        "finance" => "b03",
        "legal" | "security" | "cybersecurity" => "b07",
        "medicine" | "biomedicine" => "b09",
        "media" | "3d" => "b06",
        "business" => "b05",
        _ => "b01",
    }
}

fn build_instructions(
    name: &str,
    role: &str,
    description: &str,
    domain: &str,
    modality: BotModality,
) -> String {
    let trimmed = description.trim();
    if trimmed.is_empty() {
        return format!(
            "You are {name}, focused on {role}. Keep work accurate, scoped to {domain} ({}), and pause for approval before external writes.",
            modality.label().to_lowercase()
        );
    }
    format!(
        "You are {name} ({role}). Goal: {trimmed}. Stay concise, verify facts before acting, and pause for approval on high-impact actions."
    )
}

fn canonical_model_kind(model: &ModelItem) -> String {
    let raw = model
        .business
        .as_deref()
        .or(model.pack_kind.as_deref())
        .unwrap_or(model.kind.as_str());
    let lower = normalize_search_text(raw);
    let name_lower = normalize_search_text(&model.name);
    let id_lower = normalize_search_text(&model.id);
    let joined = format!("{lower} {name_lower} {id_lower}");

    if model.tier == EignaModelTier::Base || id_lower == DEFAULT_EIGNA_MODEL_ID || lower == "base" {
        return "base".into();
    }
    if joined.contains("biomedic") {
        return "biomedicine".into();
    }
    if joined.contains("cybersecurity") || joined.contains("pentest") || joined.contains("red-team")
    {
        return "cybersecurity".into();
    }
    if joined.contains("medicine") || joined.contains("radiolog") || joined.contains("clinical") {
        return "medicine".into();
    }
    if joined.contains("security") {
        return "security".into();
    }
    if joined.contains("coding") || joined.contains("code") || joined.contains("engineer") {
        return "coding".into();
    }
    if joined.contains("legal") {
        return "legal".into();
    }
    if joined.contains("finance") || joined.contains("market") {
        return "finance".into();
    }
    if joined.contains("media") || joined.contains("video") || joined.contains("image") {
        return "media".into();
    }
    if joined.contains("3d") || joined.contains("spatial") {
        return "3d".into();
    }
    if joined.contains("sport") {
        return "sport".into();
    }
    if joined.contains("business") || joined.contains("ops") || joined.contains("marketing") {
        return "business".into();
    }
    lower
}

fn model_covers_modality(model: &ModelItem, kind: &str, modality: BotModality) -> bool {
    let joined = normalize_search_text(&format!(
        "{} {} {} {}",
        model.id,
        model.name,
        model.kind,
        model.variant.as_deref().unwrap_or("")
    ));
    match modality {
        BotModality::Text => true,
        BotModality::Code => kind == "coding" || joined.contains("code") || joined.contains("dev"),
        BotModality::VisionMedical => {
            kind == "medicine"
                && !joined.contains("text-only")
                && (joined.contains("vision")
                    || joined.contains("imaging")
                    || joined.contains("radiolog")
                    || joined.contains("dicom")
                    || joined.contains("mri")
                    || joined.contains("multimodal"))
        }
        BotModality::MediaImageVideo => {
            kind == "media"
                || joined.contains("video")
                || joined.contains("image")
                || joined.contains("multimodal")
        }
        BotModality::Voice => {
            joined.contains("voice") || joined.contains("audio") || joined.contains("duplex")
        }
        BotModality::Spatial3d => {
            kind == "3d" || joined.contains("spatial") || joined.contains("cad")
        }
    }
}

fn model_respects_compliance(kind: &str, boundary: ComplianceBoundary) -> bool {
    match boundary {
        ComplianceBoundary::General => true,
        ComplianceBoundary::Clinical => kind == "medicine" || kind == "biomedicine",
        ComplianceBoundary::Cybersecurity => kind == "cybersecurity",
        ComplianceBoundary::Finance => kind == "finance",
        ComplianceBoundary::Legal => kind == "legal",
    }
}

fn suggested_specialist_name(domain: &str, modality: BotModality) -> String {
    match (domain, modality) {
        ("medicine", BotModality::VisionMedical) => "Eigna Medical Imaging Specialist".into(),
        ("medicine", _) => "Eigna Clinical Specialist".into(),
        ("biomedicine", _) => "Eigna Biomedicine Specialist".into(),
        ("coding", _) => "Eigna Coding Specialist".into(),
        ("business", BotModality::Voice) => "Eigna Voice Operations Specialist".into(),
        ("business", _) => "Eigna Business Specialist".into(),
        ("finance", _) => "Eigna Finance Specialist".into(),
        ("legal", _) => "Eigna Legal Specialist".into(),
        ("media", _) => "Eigna Media Specialist".into(),
        ("3d", _) => "Eigna 3D Spatial Specialist".into(),
        ("security", _) => "Eigna Defensive Security Specialist".into(),
        ("cybersecurity", _) => "Eigna Cybersecurity Specialist".into(),
        ("sport", _) => "Eigna Sport Specialist".into(),
        (_, BotModality::Voice) => "Eigna Voice Specialist".into(),
        _ => "Eigna Custom Specialist".into(),
    }
}

fn build_create_specialist_decision(
    domain: &str,
    modality: BotModality,
    boundary: ComplianceBoundary,
    override_reason: Option<&str>,
) -> SpawnDecision {
    let reason = if let Some(custom) = override_reason {
        custom.to_string()
    } else if modality != BotModality::Text && modality != BotModality::Code {
        format!(
            "Needs {} capability ({}) not covered by your current org models. Train a dedicated own-weight specialist.",
            modality.label().to_lowercase(),
            boundary.label().to_lowercase()
        )
    } else if boundary != ComplianceBoundary::General {
        format!(
            "Requires {} separated from your current org models. Train a dedicated own-weight {} specialist.",
            boundary.label().to_lowercase(),
            domain
        )
    } else {
        format!(
            "No existing {} specialist in your org yet. Train a dedicated own-weight {} model so this Bot learns your workflows.",
            domain, domain
        )
    };

    SpawnDecision::CreateNewSpecialistModel {
        suggested_kind: domain.to_string(),
        suggested_name: suggested_specialist_name(domain, modality),
        modality,
        training_method: TRAINING_METHOD_OWN_WEIGHTS.to_string(),
        reason,
        confidence: 0.91,
    }
}

fn pick_fallback_reusable_model(domain: &str, existing_models: &[ModelItem]) -> (String, String) {
    if let Some(exact) = existing_models
        .iter()
        .find(|m| canonical_model_kind(m) == domain)
    {
        return (exact.id.clone(), exact.name.clone());
    }
    if let Some(base) = existing_models
        .iter()
        .find(|m| m.id == DEFAULT_EIGNA_MODEL_ID || m.tier == EignaModelTier::Base)
    {
        return (base.id.clone(), base.name.clone());
    }
    if let Some(first) = existing_models.first() {
        return (first.id.clone(), first.name.clone());
    }
    (DEFAULT_EIGNA_MODEL_ID.into(), "Eigna Base".into())
}

#[derive(Debug, Clone)]
struct RequestedModelSpec {
    canonical_id: String,
    display_name: String,
    match_tokens: Vec<String>,
    explicit_tier: Option<String>,
    implied_kinds: Vec<EngineKind>,
}

#[derive(Debug, Clone)]
struct RequestedHarnessSpec {
    harness_kinds: Vec<EngineKind>,
    harness_display: Option<String>,
    model: Option<RequestedModelSpec>,
}

fn normalize_model_tokens(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lower = raw.trim().to_ascii_lowercase();
    for segment in lower.split(|c: char| !c.is_ascii_alphanumeric()) {
        if segment.is_empty() {
            continue;
        }
        // Split alpha<->digit boundaries (e.g. "llama3" -> ["llama", "3"]) except short tokens
        // like "o3", "o4", "v4", "r1", "4o" which are meaningful model tags.
        let keep_whole = matches!(
            segment,
            "o1" | "o3" | "o4" | "r1" | "v3" | "v4" | "4o" | "3d"
        );
        if keep_whole {
            out.push(segment.to_string());
            continue;
        }
        let mut buf = String::new();
        let mut prev_digit: Option<bool> = None;
        for ch in segment.chars() {
            let is_digit = ch.is_ascii_digit();
            if let Some(prev) = prev_digit {
                if prev != is_digit && !buf.is_empty() {
                    out.push(std::mem::take(&mut buf));
                }
            }
            buf.push(ch);
            prev_digit = Some(is_digit);
        }
        if !buf.is_empty() {
            out.push(buf);
        }
    }
    out
}

fn is_version_or_variant_token(tok: &str) -> bool {
    if tok.is_empty() {
        return false;
    }
    if tok.chars().next().is_some_and(|c| c.is_ascii_digit())
        && tok
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | 'o'))
    {
        return true;
    }
    matches!(
        tok,
        "pro"
            | "flash"
            | "lite"
            | "mini"
            | "nano"
            | "turbo"
            | "sol"
            | "astra"
            | "terra"
            | "neon"
            | "carbon"
            | "hydrogen"
            | "coder"
            | "thinking"
            | "latest"
            | "max"
            | "low"
            | "medium"
            | "high"
            | "xhigh"
            | "r1"
            | "v3"
            | "v4"
    )
}

fn extract_explicit_tier(tokens: &[String]) -> Option<String> {
    for tier in ["xhigh", "high", "medium", "low", "thinking", "mini", "lite"] {
        if tokens.iter().any(|t| t == tier) {
            return Some(tier.to_string());
        }
    }
    None
}

fn title_case_model_word(word: &str) -> String {
    match word {
        "gpt" => "GPT".into(),
        "agy" => "AGY".into(),
        "o1" => "o1".into(),
        "o3" => "o3".into(),
        "o4" => "o4".into(),
        "r1" => "R1".into(),
        "v3" => "V3".into(),
        "v4" => "V4".into(),
        "xhigh" => "xHigh".into(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        }
    }
}

fn format_display_from_parts(prefix: Option<&str>, parts: &[String]) -> String {
    let mut words: Vec<String> = Vec::new();
    if let Some(p) = prefix {
        if !parts
            .first()
            .is_some_and(|first| first.eq_ignore_ascii_case(p))
        {
            words.push(p.to_string());
        }
    }
    let mut i = 0;
    while i < parts.len() {
        let cur = parts[i].as_str();
        // Merge adjacent version numbers like ["5", "5"] -> "5.5" for clean Bot naming.
        if i + 1 < parts.len()
            && cur.chars().all(|c| c.is_ascii_digit())
            && parts[i + 1].chars().all(|c| c.is_ascii_digit())
            && cur.len() <= 2
            && parts[i + 1].len() <= 2
        {
            words.push(format!("{cur}.{}", parts[i + 1]));
            i += 2;
            continue;
        }
        words.push(title_case_model_word(cur));
        i += 1;
    }
    words.join(" ")
}

fn extract_requested_model(lower: &str) -> Option<RequestedModelSpec> {
    let raw_tokens: Vec<String> = lower
        .split_whitespace()
        .map(|tok| {
            tok.trim_matches(|c: char| {
                matches!(
                    c,
                    ',' | ';' | ':' | '!' | '?' | '(' | ')' | '[' | ']' | '"' | '\''
                )
            })
            .trim_end_matches('.')
            .to_string()
        })
        .filter(|t| !t.is_empty())
        .collect();

    for (idx, tok) in raw_tokens.iter().enumerate() {
        // 1. Slash-scoped provider/model IDs (e.g. `opencode/claude-opus-5`, `anthropic/claude-sonnet-4`).
        if let Some((prov, rest)) = tok.split_once('/') {
            if matches!(
                prov,
                "anthropic" | "openai" | "google" | "opencode" | "deepseek" | "meta-llama"
            ) && !rest.is_empty()
            {
                let match_tokens = normalize_model_tokens(rest);
                if !match_tokens.is_empty() {
                    let implied = match prov {
                        "opencode" => vec![EngineKind::OpenCode],
                        "anthropic" => vec![
                            EngineKind::OpenRouter,
                            EngineKind::ClaudeCode,
                            EngineKind::Anthropic,
                        ],
                        "openai" => {
                            vec![
                                EngineKind::OpenRouter,
                                EngineKind::OpenAi,
                                EngineKind::Codex,
                            ]
                        }
                        "google" => vec![
                            EngineKind::OpenRouter,
                            EngineKind::GoogleGemini,
                            EngineKind::Antigravity,
                        ],
                        _ => vec![EngineKind::OpenRouter],
                    };
                    let display_name = format_display_from_parts(None, &match_tokens);
                    return Some(RequestedModelSpec {
                        canonical_id: tok.clone(),
                        display_name,
                        explicit_tier: extract_explicit_tier(&match_tokens),
                        match_tokens,
                        implied_kinds: implied,
                    });
                }
            }
        }

        // 2. Claude family: `claude-*` or `opus` / `sonnet` / `haiku` (+ optional version/tier tokens).
        if tok.starts_with("claude-")
            || tok.starts_with("opus-")
            || tok.starts_with("sonnet-")
            || tok.starts_with("haiku-")
            || matches!(tok.as_str(), "opus" | "sonnet" | "haiku")
        {
            let mut phrase = vec![tok.clone()];
            let mut next = idx + 1;
            while next < raw_tokens.len() && is_version_or_variant_token(&raw_tokens[next]) {
                phrase.push(raw_tokens[next].clone());
                next += 1;
            }
            let joined = phrase.join(" ");
            let mut match_tokens = normalize_model_tokens(&joined);
            if match_tokens.first().map(String::as_str) == Some("claude") && match_tokens.len() > 1
            {
                // Keep search tokens starting at the model family (`opus`/`sonnet`/`haiku`)
                // so `claude opus 5.5` matches both `claude-opus-5-5-high` and `opus-5.5`.
                match_tokens.remove(0);
            }
            let canonical_id = if match_tokens.len() == 1
                && matches!(match_tokens[0].as_str(), "opus" | "sonnet" | "haiku")
            {
                match_tokens[0].clone()
            } else {
                format!("claude-{}", match_tokens.join("-"))
            };
            let display_name = format_display_from_parts(Some("Claude"), &match_tokens);
            return Some(RequestedModelSpec {
                canonical_id,
                display_name,
                explicit_tier: extract_explicit_tier(&match_tokens),
                match_tokens,
                implied_kinds: vec![EngineKind::ClaudeCode, EngineKind::Anthropic],
            });
        }

        // 3. OpenAI / Codex family: `gpt-*`, `gpt <ver>`, `o3`, `o4`, `o4-mini`.
        if tok.starts_with("gpt-")
            || tok == "gpt"
            || tok.starts_with("o1-")
            || tok.starts_with("o3-")
            || tok.starts_with("o4-")
            || matches!(tok.as_str(), "o3" | "o4")
        {
            let mut phrase = vec![tok.clone()];
            let mut next = idx + 1;
            while next < raw_tokens.len() && is_version_or_variant_token(&raw_tokens[next]) {
                phrase.push(raw_tokens[next].clone());
                next += 1;
            }
            if tok == "gpt" && phrase.len() == 1 {
                continue;
            }
            let canonical_id = phrase.join("-");
            let match_tokens = normalize_model_tokens(&canonical_id);
            let display_name = format_display_from_parts(None, &match_tokens);
            return Some(RequestedModelSpec {
                canonical_id,
                display_name,
                explicit_tier: extract_explicit_tier(&match_tokens),
                match_tokens,
                implied_kinds: vec![EngineKind::Codex, EngineKind::OpenAi],
            });
        }

        // 4. Gemini / Antigravity family: `gemini-*` or `gemini <ver/variant>`.
        if tok.starts_with("gemini-") || tok == "gemini" {
            let mut phrase = vec![tok.clone()];
            let mut next = idx + 1;
            while next < raw_tokens.len() && is_version_or_variant_token(&raw_tokens[next]) {
                phrase.push(raw_tokens[next].clone());
                next += 1;
            }
            if tok == "gemini" && phrase.len() == 1 {
                continue;
            }
            let canonical_id = phrase.join("-");
            let match_tokens = normalize_model_tokens(&canonical_id);
            let is_agy_series = match_tokens
                .iter()
                .any(|t| matches!(t.as_str(), "neon" | "carbon" | "hydrogen"));
            let implied_kinds = if is_agy_series {
                vec![
                    EngineKind::Antigravity,
                    EngineKind::GoogleGemini,
                    EngineKind::GeminiCli,
                ]
            } else {
                vec![
                    EngineKind::GoogleGemini,
                    EngineKind::GeminiCli,
                    EngineKind::Antigravity,
                ]
            };
            let display_name = format_display_from_parts(None, &match_tokens);
            return Some(RequestedModelSpec {
                canonical_id,
                display_name,
                explicit_tier: extract_explicit_tier(&match_tokens),
                match_tokens,
                implied_kinds,
            });
        }

        // 5. DeepSeek / Llama / Qwen / Mistral external models.
        if tok.starts_with("deepseek")
            || tok.starts_with("llama")
            || tok.starts_with("qwen")
            || tok.starts_with("mistral")
            || tok.starts_with("codestral")
            || tok.starts_with("mixtral")
        {
            let mut phrase = vec![tok.clone()];
            let mut next = idx + 1;
            while next < raw_tokens.len() && is_version_or_variant_token(&raw_tokens[next]) {
                phrase.push(raw_tokens[next].clone());
                next += 1;
            }
            if matches!(tok.as_str(), "deepseek" | "llama" | "qwen" | "mistral")
                && phrase.len() == 1
            {
                continue;
            }
            let canonical_id = phrase.join("-");
            let match_tokens = normalize_model_tokens(&canonical_id);
            let display_name = format_display_from_parts(None, &match_tokens);
            return Some(RequestedModelSpec {
                canonical_id,
                display_name,
                explicit_tier: extract_explicit_tier(&match_tokens),
                match_tokens,
                implied_kinds: vec![
                    EngineKind::EignaLocal,
                    EngineKind::Ollama,
                    EngineKind::OpenCode,
                    EngineKind::OpenRouter,
                    EngineKind::LmStudio,
                ],
            });
        }
    }

    None
}

fn extract_requested_harness_and_model(prompt: &str) -> Option<RequestedHarnessSpec> {
    let lower = normalize_search_text(prompt);
    if lower.is_empty() {
        return None;
    }

    let (harness_kinds, harness_display): (Vec<EngineKind>, Option<String>) = if lower
        .contains("claude code")
        || lower.contains("claude-code")
        || contains_word(&lower, "claude")
    {
        (
            vec![EngineKind::ClaudeCode, EngineKind::Anthropic],
            Some("Claude Code".into()),
        )
    } else if contains_word(&lower, "anthropic") {
        (
            vec![EngineKind::Anthropic, EngineKind::ClaudeCode],
            Some("Anthropic".into()),
        )
    } else if contains_word(&lower, "codex") {
        (
            vec![EngineKind::Codex, EngineKind::OpenAi],
            Some("Codex".into()),
        )
    } else if contains_word(&lower, "openai") {
        (
            vec![EngineKind::OpenAi, EngineKind::Codex],
            Some("OpenAI".into()),
        )
    } else if lower.contains("antigravity") || contains_word(&lower, "agy") {
        (
            vec![EngineKind::Antigravity],
            Some("AGY (Antigravity)".into()),
        )
    } else if lower.contains("gemini cli") || lower.contains("gemini-cli") {
        (
            vec![EngineKind::GeminiCli, EngineKind::GoogleGemini],
            Some("Gemini CLI".into()),
        )
    } else if lower.contains("google gemini") {
        (
            vec![
                EngineKind::GoogleGemini,
                EngineKind::GeminiCli,
                EngineKind::Antigravity,
            ],
            Some("Google Gemini".into()),
        )
    } else if lower.contains("opencode")
        || lower.contains("open code")
        || lower.contains("open-code")
    {
        (vec![EngineKind::OpenCode], Some("OpenCode".into()))
    } else if contains_word(&lower, "cursor") || lower.contains("cursor-agent") {
        (vec![EngineKind::Cursor], Some("Cursor".into()))
    } else if lower.contains("eigna local")
        || lower.contains("eigna-local")
        || lower.contains("local node")
    {
        (
            vec![EngineKind::EignaLocal],
            Some("Eigna Local Node".into()),
        )
    } else if contains_word(&lower, "ollama") {
        (vec![EngineKind::Ollama], Some("Ollama".into()))
    } else if lower.contains("lm studio")
        || lower.contains("lmstudio")
        || contains_word(&lower, "lms")
    {
        (vec![EngineKind::LmStudio], Some("LM Studio".into()))
    } else if lower.contains("openrouter")
        || lower.contains("open router")
        || lower.contains("open-router")
    {
        (vec![EngineKind::OpenRouter], Some("OpenRouter".into()))
    } else if contains_word(&lower, "gemini") {
        (
            vec![
                EngineKind::GoogleGemini,
                EngineKind::GeminiCli,
                EngineKind::Antigravity,
            ],
            Some("Google Gemini".into()),
        )
    } else {
        (Vec::new(), None)
    };

    let model = extract_requested_model(&lower);
    if harness_kinds.is_empty() && model.is_none() {
        return None;
    }

    Some(RequestedHarnessSpec {
        harness_kinds,
        harness_display,
        model,
    })
}

fn find_contiguous_subsequence(haystack: &[String], needle: &[String]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn score_discovered_model_match(
    candidate: &str,
    req: &RequestedModelSpec,
    account_default_model: Option<&str>,
) -> Option<i32> {
    let stripped = candidate
        .rsplit_once('/')
        .map(|(_, r)| r)
        .unwrap_or(candidate);
    let cand_tokens = normalize_model_tokens(stripped);
    if cand_tokens.is_empty() || req.match_tokens.is_empty() {
        return None;
    }

    let pos = find_contiguous_subsequence(&cand_tokens, &req.match_tokens)?;
    let end = pos + req.match_tokens.len();

    let mut score: i32 = 100;

    // Penalize if requested ended with a number (e.g. `opus 5`) and candidate continues with
    // another minor version number (`opus-5-5`), so exact `opus-5` strictly wins.
    let last_req_numeric = req
        .match_tokens
        .last()
        .is_some_and(|t| t.chars().all(|c| c.is_ascii_digit()));
    let next_cand_numeric = cand_tokens
        .get(end)
        .is_some_and(|t| t.chars().all(|c| c.is_ascii_digit()));
    if last_req_numeric && next_cand_numeric {
        score -= 45;
    }

    // Exact canonical or token-for-token match (ignoring optional leading brand token like `claude`).
    let stripped_brand = if cand_tokens.first().map(String::as_str) == Some("claude")
        && req.match_tokens.first().map(String::as_str) != Some("claude")
    {
        &cand_tokens[1..]
    } else {
        cand_tokens.as_slice()
    };
    if stripped_brand == req.match_tokens.as_slice()
        || candidate.eq_ignore_ascii_case(&req.canonical_id)
    {
        score += 40;
    }

    if account_default_model.is_some_and(|def| def.eq_ignore_ascii_case(candidate)) {
        score += 18;
    }

    if let Some(tier) = req.explicit_tier.as_deref() {
        if cand_tokens.iter().any(|t| t == tier) {
            score += 25;
        }
    } else if cand_tokens.iter().any(|t| t == "medium") {
        score += 14;
    } else if cand_tokens.iter().any(|t| t == "high") {
        score += 12;
    } else if cand_tokens.iter().any(|t| t == "xhigh") {
        score += 6;
    } else if cand_tokens.iter().any(|t| t == "low") {
        score += 4;
    } else {
        score += 16;
    }

    // Prefer cleaner, shorter IDs on ties.
    let extra_tokens = cand_tokens.len().saturating_sub(req.match_tokens.len()) as i32;
    score -= extra_tokens * 2;
    Some(score)
}

fn best_matching_model(
    models: &[String],
    req: &RequestedModelSpec,
    account_default_model: Option<&str>,
) -> Option<(String, i32)> {
    let mut best: Option<(String, i32)> = None;
    for candidate in models {
        if let Some(score) = score_discovered_model_match(candidate, req, account_default_model) {
            let replace = match &best {
                None => true,
                Some((prev_id, prev_score)) => {
                    score > *prev_score || (score == *prev_score && candidate.len() < prev_id.len())
                }
            };
            if replace {
                best = Some((candidate.clone(), score));
            }
        }
    }
    best
}

fn default_model_for_account(acc: &EngineAccount) -> String {
    if let Some(mid) = acc
        .model_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return mid.to_string();
    }
    if let Some(first) = acc.available_models().into_iter().next() {
        return first;
    }
    let fallback = acc.kind.default_model();
    if !fallback.is_empty() {
        fallback.to_string()
    } else {
        acc.kind
            .fallback_discovered_models()
            .into_iter()
            .next()
            .unwrap_or_else(|| "default".into())
    }
}

fn format_harness_bot_name(
    req_model: Option<&RequestedModelSpec>,
    engine_label: &str,
    engine_kind: EngineKind,
) -> String {
    if let Some(model) = req_model {
        let trimmed = model.display_name.trim();
        if !trimmed.is_empty() {
            return if trimmed.to_ascii_lowercase().ends_with("bot") {
                trimmed.to_string()
            } else {
                format!("{trimmed} Bot")
            };
        }
    }
    let clean_harness = engine_label
        .trim()
        .strip_prefix("Local ")
        .unwrap_or(engine_label.trim());
    let base = if clean_harness.is_empty() {
        engine_kind.label()
    } else {
        clean_harness
    };
    if base.to_ascii_lowercase().ends_with("bot") {
        base.to_string()
    } else {
        format!("{base} Bot")
    }
}

fn resolve_harness_spawn_decision(
    spec: &RequestedHarnessSpec,
    engine_accounts: &[EngineAccount],
    detected_local: &[DetectedLocalEngine],
) -> SpawnDecision {
    let target_kinds: Vec<EngineKind> = if !spec.harness_kinds.is_empty() {
        spec.harness_kinds.clone()
    } else if let Some(m) = &spec.model {
        m.implied_kinds.clone()
    } else {
        Vec::new()
    };

    let external_accounts: Vec<&EngineAccount> = engine_accounts
        .iter()
        .filter(|a| a.kind != EngineKind::Eigna)
        .collect();

    // Priority 1: Connected account whose kind matches the requested harness AND has a matching discovered_model.
    if let Some(req_model) = &spec.model {
        let mut best_p1: Option<(&EngineAccount, String, i32, usize)> = None;
        for (kind_rank, kind) in target_kinds.iter().enumerate() {
            for acc in external_accounts.iter().filter(|a| a.kind == *kind) {
                let models = acc.available_models();
                if let Some((matched, score)) =
                    best_matching_model(&models, req_model, acc.model_id.as_deref())
                {
                    let replace = match &best_p1 {
                        None => true,
                        Some((_, _, prev_score, prev_rank)) => {
                            score > *prev_score || (score == *prev_score && kind_rank < *prev_rank)
                        }
                    };
                    if replace {
                        best_p1 = Some((acc, matched, score, kind_rank));
                    }
                }
            }
        }
        if let Some((acc, matched_model, _, _)) = best_p1 {
            return SpawnDecision::UseHarnessModel {
                engine_account_id: Some(acc.id.clone()),
                engine_label: acc.label.clone(),
                engine_kind: acc.kind,
                model_id: matched_model.clone(),
                model_label: matched_model.clone(),
                auto_connect_kind: None,
                reason: format!(
                    "Matched connected {} with discovered model {matched_model}. Spawns ready right now.",
                    acc.label
                ),
                confidence: 0.96,
            };
        }
    }

    // Priority 2: Connected account whose kind matches the requested harness (binding requested model_override).
    for kind in &target_kinds {
        if let Some(acc) = external_accounts.iter().find(|a| a.kind == *kind) {
            let model_id = spec
                .model
                .as_ref()
                .map(|m| m.canonical_id.clone())
                .unwrap_or_else(|| default_model_for_account(acc));
            return SpawnDecision::UseHarnessModel {
                engine_account_id: Some(acc.id.clone()),
                engine_label: acc.label.clone(),
                engine_kind: acc.kind,
                model_id: model_id.clone(),
                model_label: model_id.clone(),
                auto_connect_kind: None,
                reason: format!(
                    "Uses your connected {} harness bound directly to {model_id}.",
                    acc.label
                ),
                confidence: 0.93,
            };
        }
    }

    // Priority 3: Detected local CLI/HTTP engine matching the requested harness (auto-connects on Create Bot).
    for kind in &target_kinds {
        if let Some(det) = detected_local
            .iter()
            .find(|d| d.installed && d.kind == *kind)
        {
            let model_id = if let Some(req_model) = &spec.model {
                best_matching_model(&det.discovered_models, req_model, None)
                    .map(|(m, _)| m)
                    .unwrap_or_else(|| req_model.canonical_id.clone())
            } else {
                det.discovered_models
                    .first()
                    .cloned()
                    .or_else(|| {
                        let d = det.kind.default_model();
                        (!d.is_empty()).then(|| d.to_string())
                    })
                    .unwrap_or_else(|| "default".into())
            };
            return SpawnDecision::UseHarnessModel {
                engine_account_id: None,
                engine_label: det.name.clone(),
                engine_kind: det.kind,
                model_id: model_id.clone(),
                model_label: model_id.clone(),
                auto_connect_kind: Some(det.kind),
                reason: format!(
                    "Detected local {} on this machine. Create Bot will connect it automatically and bind {model_id}.",
                    det.name
                ),
                confidence: 0.92,
            };
        }
    }

    // Priority 4: Any connected account (such as AGY / Antigravity or OpenCode) whose discovered_models
    // contains the requested model (e.g. `claude-opus-5-5-high` inside AGY).
    if let Some(req_model) = &spec.model {
        let mut best_p4: Option<(&EngineAccount, String, i32)> = None;
        for acc in &external_accounts {
            let models = acc.available_models();
            if let Some((matched, score)) =
                best_matching_model(&models, req_model, acc.model_id.as_deref())
            {
                let replace = match &best_p4 {
                    None => true,
                    Some((_, _, prev_score)) => score > *prev_score,
                };
                if replace {
                    best_p4 = Some((acc, matched, score));
                }
            }
        }
        if let Some((acc, matched_model, _)) = best_p4 {
            return SpawnDecision::UseHarnessModel {
                engine_account_id: Some(acc.id.clone()),
                engine_label: acc.label.clone(),
                engine_kind: acc.kind,
                model_id: matched_model.clone(),
                model_label: matched_model.clone(),
                auto_connect_kind: None,
                reason: format!(
                    "Found {matched_model} inside your connected {} harness. Spawns ready right now.",
                    acc.label
                ),
                confidence: 0.91,
            };
        }

        // Priority 4b: Any installed detected local engine whose discovered_models contains the requested model.
        let mut best_local: Option<(&DetectedLocalEngine, String, i32)> = None;
        for det in detected_local.iter().filter(|d| d.installed) {
            if let Some((matched, score)) =
                best_matching_model(&det.discovered_models, req_model, None)
            {
                let replace = match &best_local {
                    None => true,
                    Some((_, _, prev_score)) => score > *prev_score,
                };
                if replace {
                    best_local = Some((det, matched, score));
                }
            }
        }
        if let Some((det, matched_model, _)) = best_local {
            return SpawnDecision::UseHarnessModel {
                engine_account_id: None,
                engine_label: det.name.clone(),
                engine_kind: det.kind,
                model_id: matched_model.clone(),
                model_label: matched_model.clone(),
                auto_connect_kind: Some(det.kind),
                reason: format!(
                    "Found {matched_model} on detected local {}. Create Bot will connect it automatically.",
                    det.name
                ),
                confidence: 0.89,
            };
        }
    }

    // Priority 5: Explicit harness/model requested, even if not connected or detected yet.
    // Never silently ignore the user's explicit request by falling back to Eigna Base.
    let fallback_kind = target_kinds.first().copied().unwrap_or(EngineKind::Custom);
    let engine_label = spec
        .harness_display
        .clone()
        .unwrap_or_else(|| fallback_kind.label().to_string());
    let model_id = spec
        .model
        .as_ref()
        .map(|m| m.canonical_id.clone())
        .unwrap_or_else(|| {
            let def = fallback_kind.default_model();
            if !def.is_empty() {
                def.to_string()
            } else {
                fallback_kind
                    .fallback_discovered_models()
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| "default".into())
            }
        });
    SpawnDecision::UseHarnessModel {
        engine_account_id: None,
        engine_label: engine_label.clone(),
        engine_kind: fallback_kind,
        model_id: model_id.clone(),
        model_label: model_id.clone(),
        auto_connect_kind: Some(fallback_kind),
        reason: format!(
            "Requested {engine_label} ({model_id}). Create Bot will configure this harness binding (sign in under Settings if needed)."
        ),
        confidence: 0.86,
    }
}

/// Evaluates a Bot creation request against connected/detected external harnesses FIRST when the
/// prompt explicitly names a harness/provider or external model, then falls back to Eigna's
/// own-weight `ReuseExistingModel` vs `CreateNewSpecialistModel` (own-weight specialist training) engine.
pub fn evaluate_bot_spawn_request(
    description: &str,
    role_hint: Option<&str>,
    existing_models: &[ModelItem],
    engine_accounts: &[EngineAccount],
    detected_local: &[DetectedLocalEngine],
) -> (BotRequestProfile, SpawnDecision) {
    let mut profile = classify_bot_request(description, role_hint);

    // 0. Check explicit external harness/provider or external model request first.
    if let Some(harness_spec) = extract_requested_harness_and_model(description) {
        let decision =
            resolve_harness_spawn_decision(&harness_spec, engine_accounts, detected_local);
        if let SpawnDecision::UseHarnessModel {
            ref engine_label,
            engine_kind,
            ref model_label,
            ..
        } = decision
        {
            if role_hint.map(str::trim).filter(|s| !s.is_empty()).is_none()
                && profile.domain == "custom"
            {
                let smart_name =
                    format_harness_bot_name(harness_spec.model.as_ref(), engine_label, engine_kind);
                let smart_role = if model_label.trim().is_empty() {
                    engine_label.clone()
                } else {
                    format!("{engine_label} · {model_label}")
                };
                profile.proposed_name = smart_name;
                profile.proposed_role = smart_role;
                profile.proposed_instructions = build_instructions(
                    &profile.proposed_name,
                    &profile.proposed_role,
                    description,
                    &profile.domain,
                    profile.modality,
                );
            }
        }
        return (profile, decision);
    }

    // 1. Check every owned specialist model first (Company / Custom tiers).
    let specialist_candidates: Vec<(&ModelItem, String)> = existing_models
        .iter()
        .filter(|m| m.tier != EignaModelTier::Base && m.id != DEFAULT_EIGNA_MODEL_ID)
        .map(|m| (m, canonical_model_kind(m)))
        .collect();

    if let Some((matched, _)) = specialist_candidates.iter().find(|(model, kind)| {
        kind == &profile.domain
            && model_covers_modality(model, kind, profile.modality)
            && model_respects_compliance(kind, profile.compliance_boundary)
    }) {
        let decision = SpawnDecision::ReuseExistingModel {
            model_id: matched.id.clone(),
            model_name: matched.name.clone(),
            reason: format!(
                "{} already covers {} ({}) within {}. Spawn instantly at $0 extra training.",
                matched.name,
                profile.domain,
                profile.modality.label().to_lowercase(),
                profile.compliance_boundary.label().to_lowercase()
            ),
            confidence: 0.94,
        };
        return (profile, decision);
    }

    // 2. For general-purpose text bots with no specialized compliance boundary, reuse Eigna Base
    //    when available and no distinct specialist domain was requested.
    if profile.domain == "custom"
        && profile.modality == BotModality::Text
        && profile.compliance_boundary == ComplianceBoundary::General
    {
        if let Some(base) = existing_models
            .iter()
            .find(|m| m.id == DEFAULT_EIGNA_MODEL_ID || m.tier == EignaModelTier::Base)
        {
            let decision = SpawnDecision::ReuseExistingModel {
                model_id: base.id.clone(),
                model_name: base.name.clone(),
                reason: format!(
                    "{} covers general text workflows with no extra training needed ($0).",
                    base.name
                ),
                confidence: 0.84,
            };
            return (profile, decision);
        }
    }

    // 3. Otherwise recommend training a dedicated own-weight specialist model.
    let decision = build_create_specialist_decision(
        &profile.domain,
        profile.modality,
        profile.compliance_boundary,
        None,
    );
    (profile, decision)
}

/// Core deterministic Bot-Spawns-Bot decision engine comparing requested domain, modality, and
/// compliance boundary against all existing models owned by the active org.
pub fn decide_model_for_bot(
    description: &str,
    role_hint: Option<&str>,
    existing_models: &[ModelItem],
) -> (BotRequestProfile, SpawnDecision) {
    evaluate_bot_spawn_request(description, role_hint, existing_models, &[], &[])
}

/// Builds a conversational Bot-Spawns-Bot proposal card with strict orchestrator-only governance.
/// Returns `Err(BotActionRefusal::OrchestratorOnly)` whenever a non-orchestrator Bot is asked to spawn a Bot.
#[allow(clippy::too_many_arguments)]
pub fn build_bot_spawn_proposal_for_caller(
    caller_bot_id: &str,
    coworkers: &[CoWorker],
    conversation_id: &str,
    prompt: &str,
    existing_models: &[ModelItem],
    engine_accounts: &[EngineAccount],
    detected_local: &[DetectedLocalEngine],
    proposal_id: String,
) -> Result<Option<BotSpawnProposal>, BotActionRefusal> {
    if !detect_spawn_intent(prompt) {
        return Ok(None);
    }
    let caller = verify_orchestrator_caller(coworkers, caller_bot_id)?;
    let mut proposal = build_bot_spawn_proposal(
        conversation_id,
        prompt,
        existing_models,
        engine_accounts,
        detected_local,
        proposal_id,
    );
    if let Some(ref mut p) = proposal {
        p.caller_bot_id = caller.id.clone();
    }
    Ok(proposal)
}

/// Builds a conversational Bot-Spawns-Bot proposal card with full harness/model awareness.
pub fn build_bot_spawn_proposal(
    conversation_id: &str,
    prompt: &str,
    existing_models: &[ModelItem],
    engine_accounts: &[EngineAccount],
    detected_local: &[DetectedLocalEngine],
    proposal_id: String,
) -> Option<BotSpawnProposal> {
    if !detect_spawn_intent(prompt) {
        return None;
    }
    let (profile, recommended) = evaluate_bot_spawn_request(
        prompt,
        None,
        existing_models,
        engine_accounts,
        detected_local,
    );
    Some(BotSpawnProposal {
        id: proposal_id,
        conversation_id: conversation_id.to_string(),
        caller_bot_id: String::new(),
        source_prompt: prompt.trim().to_string(),
        proposed_name: profile.proposed_name,
        proposed_role: profile.proposed_role,
        proposed_instructions: profile.proposed_instructions,
        outfit_id: profile.outfit_id,
        domain: profile.domain,
        modality: profile.modality,
        compliance_boundary: profile.compliance_boundary,
        recommended,
        override_decision: None,
        status: SpawnProposalStatus::Pending,
        creation_note: None,
    })
}

/// Builds a conversational Bot-Spawns-Bot proposal card when `prompt` asks to create a Bot.
pub fn build_spawn_proposal(
    conversation_id: &str,
    prompt: &str,
    existing_models: &[ModelItem],
    proposal_id: String,
) -> Option<BotSpawnProposal> {
    build_bot_spawn_proposal(
        conversation_id,
        prompt,
        existing_models,
        &[],
        &[],
        proposal_id,
    )
}

/// Builds a live recommendation banner inside New Bot Forge with connected/detected harness awareness.
pub fn build_forge_recommendation_with_harnesses(
    name: &str,
    role: &str,
    instructions: &str,
    existing_models: &[ModelItem],
    engine_accounts: &[EngineAccount],
    detected_local: &[DetectedLocalEngine],
) -> Option<BotSpawnProposal> {
    let combined = [name.trim(), role.trim(), instructions.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if combined.len() < 3 {
        return None;
    }
    let role_hint = (!role.trim().is_empty()).then_some(role.trim());
    let (profile, recommended) = evaluate_bot_spawn_request(
        &combined,
        role_hint,
        existing_models,
        engine_accounts,
        detected_local,
    );
    let proposed_name = if !name.trim().is_empty() {
        name.trim().to_string()
    } else {
        profile.proposed_name
    };
    let proposed_role = if !role.trim().is_empty() {
        role.trim().to_string()
    } else {
        profile.proposed_role
    };
    Some(BotSpawnProposal {
        id: "forge-live-rec".into(),
        conversation_id: "forge".into(),
        caller_bot_id: String::new(),
        source_prompt: combined,
        proposed_name,
        proposed_role,
        proposed_instructions: profile.proposed_instructions,
        outfit_id: profile.outfit_id,
        domain: profile.domain,
        modality: profile.modality,
        compliance_boundary: profile.compliance_boundary,
        recommended,
        override_decision: None,
        status: SpawnProposalStatus::Pending,
        creation_note: None,
    })
}

/// Builds a live recommendation banner inside New Bot Forge as the user describes name/role/instructions.
pub fn build_forge_recommendation(
    name: &str,
    role: &str,
    instructions: &str,
    existing_models: &[ModelItem],
) -> Option<BotSpawnProposal> {
    build_forge_recommendation_with_harnesses(name, role, instructions, existing_models, &[], &[])
}

/// Constructs an honest local `ModelItem` entry for a newly requested own-weight specialist.
pub fn build_queued_specialist_model_item(
    suggested_kind: &str,
    suggested_name: &str,
    org_slug: Option<&str>,
    status: &str,
) -> ModelItem {
    let slug = suggested_kind
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>();
    let clean_kind = slug.trim_matches('-');
    let id = format!(
        "eigna-{}-specialist",
        if clean_kind.is_empty() {
            "custom"
        } else {
            clean_kind
        }
    );
    let uri = eigna_model_uri(org_slug, &id, EignaModelTier::Company).map(|u| u.canonical());
    ModelItem {
        id,
        name: suggested_name.to_string(),
        kind: suggested_kind.to_string(),
        status: status.to_string(),
        version: "v1.0.0".into(),
        auto_learning_units: 0,
        auto_learning_target: 100,
        tier: EignaModelTier::Company,
        business: Some(suggested_kind.to_string()),
        variant: Some(TRAINING_METHOD_OWN_WEIGHTS.to_string()),
        pack_kind: Some(suggested_kind.to_string()),
        readiness: Some(status.to_string()),
        missing: vec!["training_run".into()],
        serving_state: Some(status.to_string()),
        protocol_uri: uri,
        capabilities: None,
        hardware: None,
        base_models: Vec::new(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecialistModelCreationRequest {
    pub request_id: String,
    pub bot_name: String,
    pub suggested_kind: String,
    pub suggested_name: String,
    pub modality: BotModality,
    pub training_method: String,
    pub org_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecialistModelCreationReceipt {
    pub creation_id: String,
    pub model_id: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecialistModelCreationOutcome {
    Submitted(SpecialistModelCreationReceipt),
    QueuedOffline {
        local_model_id: String,
        detail: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCreationHttpRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCreationHttpResponse {
    pub status: u16,
    pub body: String,
}

pub trait SpecialistModelTransport {
    fn post(&self, req: &ModelCreationHttpRequest) -> Result<ModelCreationHttpResponse, String>;
}

pub struct ReqwestSpecialistTransport {
    client: reqwest::blocking::Client,
}

impl ReqwestSpecialistTransport {
    pub fn new() -> Result<Self, String> {
        crate::pq_vault::install_pq_tls_provider();
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        Ok(Self { client })
    }
}

impl SpecialistModelTransport for ReqwestSpecialistTransport {
    fn post(&self, req: &ModelCreationHttpRequest) -> Result<ModelCreationHttpResponse, String> {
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
            .map_err(|e| format!("Could not read model creation response: {e}"))?;
        Ok(ModelCreationHttpResponse { status, body })
    }
}

pub fn parse_specialist_model_creation_response(
    status: u16,
    raw: &str,
    fallback_model_id: &str,
) -> Result<SpecialistModelCreationReceipt, String> {
    if !(200..300).contains(&status) {
        return Err(format!("Model creation returned HTTP {status}."));
    }
    let val: serde_json::Value = serde_json::from_str(raw)
        .map_err(|e| format!("Invalid model creation response JSON: {e}"))?;
    let creation_id = val
        .get("creation_id")
        .or_else(|| val.get("id"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("creation-queued")
        .to_string();
    let model_id = val
        .get("model_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_model_id)
        .to_string();
    let receipt_status = val
        .get("status")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("queued")
        .to_string();
    Ok(SpecialistModelCreationReceipt {
        creation_id,
        model_id,
        status: receipt_status,
    })
}

/// Dispatches a new own-weight specialist creation request to Eigna's gateway adapter,
/// falling back cleanly to a visible offline queue state when offline or unauthenticated.
pub fn submit_specialist_model_creation<T: SpecialistModelTransport>(
    gateway_url: &str,
    session_cookie: Option<&str>,
    api_key: Option<&str>,
    req: &SpecialistModelCreationRequest,
    transport: &T,
) -> SpecialistModelCreationOutcome {
    let fallback_id = format!("eigna-{}-specialist", req.suggested_kind);
    let cookie = session_cookie.map(str::trim).filter(|s| !s.is_empty());
    let key = api_key.map(str::trim).filter(|s| !s.is_empty());
    if cookie.is_none() && key.is_none() {
        return SpecialistModelCreationOutcome::QueuedOffline {
            local_model_id: fallback_id,
            detail: "Queued locally. Sign in with Eigna to start own-weight specialist training."
                .into(),
        };
    }

    let base = gateway_url.trim_end_matches('/');
    let url = format!("{base}{MODEL_CREATIONS_PATH}");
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

    let body = serde_json::to_vec(req).unwrap_or_default();
    let http_req = ModelCreationHttpRequest { url, headers, body };
    match transport.post(&http_req) {
        Ok(resp) => {
            match parse_specialist_model_creation_response(resp.status, &resp.body, &fallback_id) {
                Ok(receipt) => SpecialistModelCreationOutcome::Submitted(receipt),
                Err(err) => SpecialistModelCreationOutcome::QueuedOffline {
                    local_model_id: fallback_id,
                    detail: format!("Queued locally ({err}). Will retry when gateway is ready."),
                },
            }
        }
        Err(err) => SpecialistModelCreationOutcome::QueuedOffline {
            local_model_id: fallback_id,
            detail: format!("Queued locally (offline: {err}). Syncs when online."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_model(
        id: &str,
        name: &str,
        kind: &str,
        tier: EignaModelTier,
        variant: Option<&str>,
    ) -> ModelItem {
        ModelItem {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            status: "ready".into(),
            version: "v2.0.0".into(),
            auto_learning_units: 30,
            auto_learning_target: 100,
            tier,
            business: Some(kind.into()),
            variant: variant.map(str::to_string),
            pack_kind: Some(kind.into()),
            readiness: Some("ready".into()),
            missing: Vec::new(),
            serving_state: Some("ready".into()),
            protocol_uri: None,
            capabilities: None,
            hardware: None,
            base_models: Vec::new(),
        }
    }

    #[test]
    fn reuses_existing_specialist_when_same_domain_and_modality_match() {
        let models = vec![
            sample_model(
                "eigna-base",
                "Eigna Base",
                "base",
                EignaModelTier::Base,
                None,
            ),
            sample_model(
                "acme-coding",
                "Acme Coding",
                "coding",
                EignaModelTier::Company,
                None,
            ),
            sample_model(
                "acme-business",
                "Acme Business",
                "business",
                EignaModelTier::Company,
                None,
            ),
        ];

        let (_, rust_decision) = decide_model_for_bot(
            "Spin up a second Rust backend bot for billing",
            None,
            &models,
        );
        match rust_decision {
            SpawnDecision::ReuseExistingModel {
                model_id,
                model_name,
                reason,
                confidence,
            } => {
                assert_eq!(model_id, "acme-coding");
                assert_eq!(model_name, "Acme Coding");
                assert!(reason.contains("$0 extra training"));
                assert!(confidence >= 0.9);
            }
            other => panic!("expected ReuseExistingModel, got {other:?}"),
        }

        let (_, social_decision) =
            decide_model_for_bot("Create a social media & newsletter bot", None, &models);
        match social_decision {
            SpawnDecision::ReuseExistingModel {
                model_id,
                model_name,
                ..
            } => {
                assert_eq!(model_id, "acme-business");
                assert_eq!(model_name, "Acme Business");
            }
            other => panic!("expected ReuseExistingModel, got {other:?}"),
        }
    }

    #[test]
    fn creates_new_specialist_for_distinct_domain_when_only_business_exists() {
        let models = vec![
            sample_model(
                "eigna-base",
                "Eigna Base",
                "base",
                EignaModelTier::Base,
                None,
            ),
            sample_model(
                "acme-business",
                "Acme Business",
                "business",
                EignaModelTier::Company,
                None,
            ),
        ];

        let (_, decision) =
            decide_model_for_bot("Spin up a Rust backend bot for billing", None, &models);
        match decision {
            SpawnDecision::CreateNewSpecialistModel {
                suggested_kind,
                modality,
                training_method,
                reason,
                ..
            } => {
                assert_eq!(suggested_kind, "coding");
                assert_eq!(modality, BotModality::Code);
                assert_eq!(training_method, TRAINING_METHOD_OWN_WEIGHTS);
                assert!(!reason.to_ascii_lowercase().contains("lora"));
                assert!(!reason.contains("--"));
            }
            other => panic!("expected CreateNewSpecialistModel, got {other:?}"),
        }
    }

    #[test]
    fn creates_new_specialist_for_new_modalities_medical_imaging_media_and_voice() {
        let models = vec![
            sample_model(
                "eigna-base",
                "Eigna Base",
                "base",
                EignaModelTier::Base,
                None,
            ),
            sample_model(
                "acme-coding",
                "Acme Coding",
                "coding",
                EignaModelTier::Company,
                None,
            ),
            sample_model(
                "acme-business",
                "Acme Business",
                "business",
                EignaModelTier::Company,
                None,
            ),
        ];

        let (mri_profile, mri_decision) =
            decide_model_for_bot("Make a German MRI/CT radiology reviewer bot", None, &models);
        assert_eq!(
            mri_profile.compliance_boundary,
            ComplianceBoundary::Clinical
        );
        match mri_decision {
            SpawnDecision::CreateNewSpecialistModel {
                suggested_kind,
                modality,
                training_method,
                ..
            } => {
                assert_eq!(suggested_kind, "medicine");
                assert_eq!(modality, BotModality::VisionMedical);
                assert_eq!(training_method, TRAINING_METHOD_OWN_WEIGHTS);
            }
            other => panic!("expected CreateNewSpecialistModel for MRI/CT, got {other:?}"),
        }

        let (_, media_decision) = decide_model_for_bot(
            "Create a short-form video production and thumbnail bot",
            None,
            &models,
        );
        assert!(matches!(
            media_decision,
            SpawnDecision::CreateNewSpecialistModel {
                ref suggested_kind,
                modality: BotModality::MediaImageVideo,
                ..
            } if suggested_kind == "media"
        ));

        let (_, voice_decision) = decide_model_for_bot(
            "Build a full-duplex voice receptionist bot for incoming phone calls",
            None,
            &models,
        );
        assert!(matches!(
            voice_decision,
            SpawnDecision::CreateNewSpecialistModel {
                modality: BotModality::Voice,
                ..
            }
        ));
    }

    #[test]
    fn enforces_compliance_boundary_separation_between_defensive_security_and_cybersecurity() {
        let models = vec![
            sample_model(
                "acme-security",
                "Acme Security",
                "security",
                EignaModelTier::Company,
                None,
            ),
            sample_model(
                "acme-business",
                "Acme Business",
                "business",
                EignaModelTier::Company,
                None,
            ),
        ];

        let (profile, decision) = decide_model_for_bot(
            "Create a red team pentest and exploit research cybersecurity bot",
            None,
            &models,
        );
        assert_eq!(
            profile.compliance_boundary,
            ComplianceBoundary::Cybersecurity
        );
        assert!(matches!(
            decision,
            SpawnDecision::CreateNewSpecialistModel {
                ref suggested_kind,
                ..
            } if suggested_kind == "cybersecurity"
        ));
    }

    #[test]
    fn supports_manual_override_both_directions_and_multilingual_triggers() {
        assert!(detect_spawn_intent(
            "Create a social media & newsletter bot"
        ));
        assert!(detect_spawn_intent(
            "Make a German MRI/CT radiology reviewer bot"
        ));
        assert!(detect_spawn_intent(
            "Spin up a second Rust backend bot for billing"
        ));
        assert!(detect_spawn_intent(
            "Crea un bot de redes sociales y boletín"
        ));
        assert!(detect_spawn_intent(
            "Hazme un bot de radiología para resonancias MRI"
        ));
        assert!(!detect_spawn_intent("How does my coding bot work?"));
        assert!(!detect_spawn_intent(
            "Explain Rust borrow checker lifetimes"
        ));

        let models = vec![
            sample_model(
                "eigna-base",
                "Eigna Base",
                "base",
                EignaModelTier::Base,
                None,
            ),
            sample_model(
                "acme-coding",
                "Acme Coding",
                "coding",
                EignaModelTier::Company,
                None,
            ),
        ];
        let mut proposal = build_spawn_proposal(
            "conv-1",
            "Spin up a second Rust backend bot for billing",
            &models,
            "sp-1".into(),
        )
        .expect("should produce proposal");

        assert!(proposal.effective_decision().is_reuse());
        proposal.toggle_override(&models);
        assert!(!proposal.effective_decision().is_reuse());
        assert!(proposal
            .effective_decision()
            .badge_label()
            .contains("Needs new own-weight specialist"));
        proposal.toggle_override(&models);
        assert!(proposal.effective_decision().is_reuse());
    }

    struct MockSpecialistTransport {
        response: Result<ModelCreationHttpResponse, String>,
    }

    impl SpecialistModelTransport for MockSpecialistTransport {
        fn post(
            &self,
            _req: &ModelCreationHttpRequest,
        ) -> Result<ModelCreationHttpResponse, String> {
            self.response.clone()
        }
    }

    #[test]
    fn submits_specialist_creation_via_recorded_mock_and_falls_back_cleanly_offline() {
        let req = SpecialistModelCreationRequest {
            request_id: "req-1".into(),
            bot_name: "German Radiology Bot".into(),
            suggested_kind: "medicine".into(),
            suggested_name: "Eigna Medical Imaging Specialist".into(),
            modality: BotModality::VisionMedical,
            training_method: TRAINING_METHOD_OWN_WEIGHTS.into(),
            org_id: "org_acme".into(),
        };

        // Recorded 202 Accepted mock
        let ok_transport = MockSpecialistTransport {
            response: Ok(ModelCreationHttpResponse {
                status: 202,
                body: r#"{"creation_id":"mc_01","model_id":"eigna-medicine-v1","status":"queued"}"#
                    .into(),
            }),
        };
        let outcome = submit_specialist_model_creation(
            "https://api.eigna.ai",
            Some("__Host-eigna=testcookie"),
            None,
            &req,
            &ok_transport,
        );
        assert_eq!(
            outcome,
            SpecialistModelCreationOutcome::Submitted(SpecialistModelCreationReceipt {
                creation_id: "mc_01".into(),
                model_id: "eigna-medicine-v1".into(),
                status: "queued".into(),
            })
        );

        // Unauthenticated / offline fallback queues cleanly without throwing
        let offline_outcome = submit_specialist_model_creation(
            "https://api.eigna.ai",
            None,
            None,
            &req,
            &ok_transport,
        );
        assert!(matches!(
            offline_outcome,
            SpecialistModelCreationOutcome::QueuedOffline { .. }
        ));
    }

    fn sample_account(
        id: &str,
        kind: EngineKind,
        label: &str,
        model_id: Option<&str>,
        discovered_models: &[&str],
    ) -> EngineAccount {
        EngineAccount {
            id: id.into(),
            kind,
            label: label.into(),
            auth_mode: Some(crate::engines::AuthMode::LocalSubscription),
            endpoint: None,
            model_id: model_id.map(str::to_string),
            discovered_models: discovered_models.iter().map(|s| (*s).to_string()).collect(),
            has_secret: false,
            created_at: "Now".into(),
            updated_at: "Now".into(),
        }
    }

    fn sample_detected(
        id: &str,
        kind: EngineKind,
        name: &str,
        command: &str,
        discovered_models: &[&str],
    ) -> DetectedLocalEngine {
        DetectedLocalEngine {
            id: id.into(),
            kind,
            name: name.into(),
            command: command.into(),
            installed: true,
            version: Some("1.0.0".into()),
            transport: "cli".into(),
            default_endpoint: None,
            suggested_label: format!("Local {name}"),
            discovered_models: discovered_models.iter().map(|s| (*s).to_string()).collect(),
            resolved_path: Some(format!("/usr/local/bin/{command}")),
        }
    }

    #[test]
    fn respects_explicit_claude_opus_5_5_request_across_connected_detected_and_agy_fallback() {
        let models = vec![sample_model(
            "eigna-base",
            "Eigna Base",
            "base",
            EignaModelTier::Base,
            None,
        )];
        let prompt = "Create a new bot con claude para opus 5.5";

        // (a) Claude Code connected (matching discovered model + clean override when not listed)
        let claude_with_55 = vec![sample_account(
            "eng-claude-code-local",
            EngineKind::ClaudeCode,
            "Local Claude Code",
            Some("sonnet"),
            &[
                "claude-opus-5-5-low",
                "claude-opus-5-5-medium",
                "claude-opus-5-5-high",
            ],
        )];
        let prop_a1 = build_bot_spawn_proposal(
            "conv-1",
            prompt,
            &models,
            &claude_with_55,
            &[],
            "sp-a1".into(),
        )
        .expect("should build proposal");
        assert_eq!(prop_a1.proposed_name, "Claude Opus 5.5 Bot");
        match prop_a1.effective_decision() {
            SpawnDecision::UseHarnessModel {
                engine_account_id,
                engine_kind,
                model_id,
                auto_connect_kind,
                ..
            } => {
                assert_eq!(engine_account_id.as_deref(), Some("eng-claude-code-local"));
                assert_eq!(*engine_kind, EngineKind::ClaudeCode);
                assert_eq!(model_id, "claude-opus-5-5-medium");
                assert_eq!(*auto_connect_kind, None);
            }
            other => panic!("expected UseHarnessModel for (a1), got {other:?}"),
        }

        // Connected Claude Code without opus-5-5 in discovered_models still binds claude-opus-5-5 override
        let claude_default = vec![sample_account(
            "eng-claude-code-local",
            EngineKind::ClaudeCode,
            "Local Claude Code",
            Some("opus"),
            &["opus", "sonnet", "haiku", "claude-opus-4-6"],
        )];
        let prop_a2 = build_bot_spawn_proposal(
            "conv-1",
            prompt,
            &models,
            &claude_default,
            &[],
            "sp-a2".into(),
        )
        .expect("should build proposal");
        assert_eq!(prop_a2.proposed_name, "Claude Opus 5.5 Bot");
        match prop_a2.effective_decision() {
            SpawnDecision::UseHarnessModel {
                engine_account_id,
                engine_kind,
                model_id,
                auto_connect_kind,
                ..
            } => {
                assert_eq!(engine_account_id.as_deref(), Some("eng-claude-code-local"));
                assert_eq!(*engine_kind, EngineKind::ClaudeCode);
                assert_eq!(model_id, "claude-opus-5-5");
                assert_eq!(*auto_connect_kind, None);
            }
            other => panic!("expected UseHarnessModel for (a2), got {other:?}"),
        }

        // (b) Claude Code NOT connected yet, but detected locally -> auto-connects on Create Bot
        let detected_claude = vec![sample_detected(
            "claude-code",
            EngineKind::ClaudeCode,
            "Claude Code",
            "claude",
            &["opus", "sonnet"],
        )];
        let prop_b = build_bot_spawn_proposal(
            "conv-1",
            prompt,
            &models,
            &[],
            &detected_claude,
            "sp-b".into(),
        )
        .expect("should build proposal");
        assert_eq!(prop_b.proposed_name, "Claude Opus 5.5 Bot");
        match prop_b.effective_decision() {
            SpawnDecision::UseHarnessModel {
                engine_account_id,
                engine_kind,
                model_id,
                auto_connect_kind,
                ..
            } => {
                assert_eq!(*engine_account_id, None);
                assert_eq!(*engine_kind, EngineKind::ClaudeCode);
                assert_eq!(model_id, "claude-opus-5-5");
                assert_eq!(*auto_connect_kind, Some(EngineKind::ClaudeCode));
            }
            other => panic!("expected UseHarnessModel for (b), got {other:?}"),
        }

        // (c) Only AGY (Antigravity) connected with `claude-opus-5-5-high` in discovered_models
        let agy_only = vec![sample_account(
            "eng-antigravity-local",
            EngineKind::Antigravity,
            "Local Antigravity",
            Some("gemini-4-neon-medium"),
            &[
                "gemini-4-neon-medium",
                "claude-opus-5-5-high",
                "claude-sonnet-5-5-medium",
            ],
        )];
        let mut prop_c =
            build_bot_spawn_proposal("conv-1", prompt, &models, &agy_only, &[], "sp-c".into())
                .expect("should build proposal");
        assert_eq!(prop_c.proposed_name, "Claude Opus 5.5 Bot");
        assert_eq!(
            prop_c.effective_decision().badge_label(),
            "Using Local Antigravity · claude-opus-5-5"
        );
        match prop_c.effective_decision() {
            SpawnDecision::UseHarnessModel {
                engine_account_id,
                engine_kind,
                model_id,
                auto_connect_kind,
                ..
            } => {
                assert_eq!(engine_account_id.as_deref(), Some("eng-antigravity-local"));
                assert_eq!(*engine_kind, EngineKind::Antigravity);
                assert_eq!(model_id, "claude-opus-5-5");
                assert_eq!(*auto_connect_kind, None);
            }
            other => panic!("expected UseHarnessModel for (c), got {other:?}"),
        }

        // Switch choice cycles cleanly: UseHarnessModel -> ReuseExistingModel -> CreateNewSpecialistModel -> UseHarnessModel
        prop_c.toggle_override(&models);
        assert!(prop_c.effective_decision().is_reuse());
        prop_c.toggle_override(&models);
        assert!(matches!(
            prop_c.effective_decision(),
            SpawnDecision::CreateNewSpecialistModel { .. }
        ));
        prop_c.toggle_override(&models);
        assert!(prop_c.effective_decision().is_harness());
    }

    fn sample_bot(id: &str, name: &str, is_orchestrator: bool) -> CoWorker {
        CoWorker {
            id: id.into(),
            name: name.into(),
            role: "Role".into(),
            status: "idle".into(),
            responsibilities: vec!["Help".into()],
            ownerless: false,
            outfit_id: Some("b01".into()),
            custom_avatar_b64: None,
            system_prompt: None,
            model_id: None,
            harness_id: None,
            reasoning_effort: crate::engines::ReasoningEffort::Medium,
            speed_tier: crate::engines::SpeedTier::Standard,
            runtime_mode: eigna_sandboxd::SandboxRuntimeMode::LocalFree,
            cloud_vm_state: eigna_sandboxd::CloudVmPowerState::LocalOnly,
            host_device_id: None,
            is_orchestrator,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        }
    }

    #[test]
    fn enforces_orchestrator_only_spawn_policy_for_callers() {
        let bots = vec![
            sample_bot("cw-general", "General Assistant", true),
            sample_bot("cw-coding", "Coding Bot", false),
            sample_bot("cw-research", "Research Scout", false),
        ];

        // Non-orchestrator MUST be refused cleanly.
        let refused = build_bot_spawn_proposal_for_caller(
            "cw-coding",
            &bots,
            "conv-2",
            "Create a Rust billing bot",
            &[],
            &[],
            &[],
            "sp-refused".into(),
        );
        assert!(matches!(
            refused,
            Err(BotActionRefusal::OrchestratorOnly { ref caller_bot_id, .. })
                if caller_bot_id == "cw-coding"
        ));

        // Orchestrator succeeds and records caller_bot_id.
        let allowed = build_bot_spawn_proposal_for_caller(
            "cw-general",
            &bots,
            "conv-1",
            "Create a Rust billing bot",
            &[],
            &[],
            &[],
            "sp-ok".into(),
        )
        .expect("orchestrator should be allowed")
        .expect("spawn intent should produce proposal");
        assert_eq!(allowed.caller_bot_id, "cw-general");
        assert_eq!(allowed.proposed_name, "Rust Billing Bot");
    }

    #[test]
    fn parses_spawn_group_and_bot_to_bot_directives_and_mentions() {
        let bots = vec![
            sample_bot("cw-general", "General Assistant", true),
            sample_bot("cw-coding", "Coding Bot", false),
            sample_bot("cw-research", "Research Scout", false),
        ];

        let spawns = parse_spawn_bot_directives(
            r#"I will spin one up: [SPAWN_BOT: {"name": "Security Auditor", "role": "AppSec", "instructions": "Review auth paths"}]"#,
        );
        assert_eq!(spawns.len(), 1);
        assert_eq!(spawns[0].name, "Security Auditor");
        assert_eq!(spawns[0].role, "AppSec");

        let groups = parse_create_group_directives(
            r#"Creating group now: [CREATE_GROUP: {"name": "Release Crew", "members": ["Coding Bot", "Research Scout"]}]"#,
        );
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "Release Crew");
        assert_eq!(groups[0].members, vec!["Coding Bot", "Research Scout"]);

        let nl_group = detect_create_group_intent(
            "Create a group called Launch Squad with Coding Bot and Research Scout",
            &bots,
        )
        .expect("should detect natural-language group request");
        assert_eq!(nl_group.name, "Launch Squad");
        assert_eq!(nl_group.members, vec!["cw-coding", "cw-research"]);

        let handoffs = build_bot_to_bot_handoffs(
            &bots[0],
            &bots,
            r#"[ASK_BOT: {"to": "Coding Bot", "message": "Audit the migration"}]
Also ping @Research Scout to compare benchmarks. Ignore email user@coding.bot"#,
            "h-1",
        );
        assert_eq!(handoffs.len(), 2);
        assert_eq!(handoffs[0].kind, HandoffKind::BotToBot);
        assert_eq!(handoffs[0].to_bot_id.as_deref(), Some("cw-coding"));
        assert_eq!(handoffs[0].summary, "Audit the migration");
        assert_eq!(handoffs[1].to_bot_id.as_deref(), Some("cw-research"));
        assert!(handoffs[1].summary.contains("compare benchmarks"));

        // Unicode length-changing characters (`İ`) and Spanish accents/emojis must never panic.
        let unicode_group = detect_create_group_intent(
            "İSTANBUL crea un grupo llamado Diseño Español 🚀 con Coding Bot y Research Scout",
            &bots,
        )
        .expect("should detect Spanish Unicode group request without panicking");
        assert_eq!(unicode_group.name, "Diseño Español 🚀");

        let unicode_handoffs = build_bot_to_bot_handoffs(
            &bots[0],
            &bots,
            "İnfo: @Coding Bot revisa el código español — rápido 🚀",
            "h-utf8",
        );
        assert_eq!(unicode_handoffs.len(), 1);
        assert_eq!(unicode_handoffs[0].to_bot_id.as_deref(), Some("cw-coding"));
        assert!(unicode_handoffs[0].summary.contains("código español"));
    }

    #[test]
    fn orchestrator_spawns_connected_external_harnesses_in_en_and_es_without_refusal() {
        let bots = vec![sample_bot("cw-general", "Orchestrator Bot", true)];
        let models = vec![sample_model(
            "eigna-base",
            "Eigna Base",
            "base",
            EignaModelTier::Base,
            None,
        )];
        let accounts = vec![
            EngineAccount {
                id: "eng-claude".into(),
                kind: EngineKind::ClaudeCode,
                label: "Local Claude Code".into(),
                auth_mode: Some(crate::engines::AuthMode::LocalSubscription),
                endpoint: None,
                model_id: Some("claude-sonnet-4-6".into()),
                discovered_models: vec!["claude-opus-5-5".into(), "claude-sonnet-4-6".into()],
                has_secret: false,
                created_at: "Now".into(),
                updated_at: "Now".into(),
            },
            EngineAccount {
                id: "eng-codex".into(),
                kind: EngineKind::Codex,
                label: "Local Codex".into(),
                auth_mode: Some(crate::engines::AuthMode::LocalSubscription),
                endpoint: None,
                model_id: Some("gpt-5-codex".into()),
                discovered_models: vec!["gpt-5-codex".into()],
                has_secret: false,
                created_at: "Now".into(),
                updated_at: "Now".into(),
            },
            EngineAccount {
                id: "eng-agy".into(),
                kind: EngineKind::Antigravity,
                label: "Local AGY".into(),
                auth_mode: Some(crate::engines::AuthMode::LocalSubscription),
                endpoint: None,
                model_id: Some("gemini-3-pro".into()),
                discovered_models: vec!["gemini-3-pro".into()],
                has_secret: false,
                created_at: "Now".into(),
                updated_at: "Now".into(),
            },
        ];

        // 1. Mixed EN/ES exact user prompt: "Create a new bot con claude para opus 5.5"
        let p1 = build_bot_spawn_proposal_for_caller(
            "cw-general",
            &bots,
            "conv-1",
            "Create a new bot con claude para opus 5.5",
            &models,
            &accounts,
            &[],
            "sp-es-claude".into(),
        )
        .expect("orchestrator allowed")
        .expect("spawn intent detected");
        match &p1.recommended {
            SpawnDecision::UseHarnessModel {
                engine_account_id,
                engine_kind,
                model_id,
                ..
            } => {
                assert_eq!(engine_account_id.as_deref(), Some("eng-claude"));
                assert_eq!(*engine_kind, EngineKind::ClaudeCode);
                assert_eq!(model_id, "claude-opus-5-5");
            }
            other => panic!("expected UseHarnessModel for Claude Opus 5.5, got {other:?}"),
        }
        let reply1 = format_spawn_proposal_reply(&p1, "Create a new bot con claude para opus 5.5");
        assert!(reply1.contains("Privacy Firewall"));
        assert!(reply1.contains("Local Claude Code"));
        assert!(reply1.contains("claude-opus-5-5"));

        // 2. Spanish Codex prompt: "Crea un bot con Codex"
        let p2 = build_bot_spawn_proposal_for_caller(
            "cw-general",
            &bots,
            "conv-1",
            "Crea un bot con Codex",
            &models,
            &accounts,
            &[],
            "sp-es-codex".into(),
        )
        .expect("orchestrator allowed")
        .expect("ES Codex spawn intent detected");
        match &p2.recommended {
            SpawnDecision::UseHarnessModel {
                engine_account_id,
                engine_kind,
                ..
            } => {
                assert_eq!(engine_account_id.as_deref(), Some("eng-codex"));
                assert_eq!(*engine_kind, EngineKind::Codex);
            }
            other => panic!("expected UseHarnessModel for Codex, got {other:?}"),
        }
        let reply2 = format_spawn_proposal_reply(&p2, "Crea un bot con Codex");
        assert!(reply2.contains("Preparé"));
        assert!(reply2.contains("Local Codex"));

        // 3. English Claude Code prompt: "Create a bot using Claude Code"
        let p3 = build_bot_spawn_proposal_for_caller(
            "cw-general",
            &bots,
            "conv-1",
            "Create a bot using Claude Code",
            &models,
            &accounts,
            &[],
            "sp-en-claude".into(),
        )
        .expect("orchestrator allowed")
        .expect("EN Claude Code spawn intent detected");
        assert_eq!(p3.recommended.harness_kind(), Some(EngineKind::ClaudeCode));
        let reply3 = format_spawn_proposal_reply(&p3, "Create a bot using Claude Code");
        assert!(reply3.starts_with("Prepared "));
        assert!(reply3.contains("Privacy Firewall"));

        // 4. Additional ES & EN verbs + AGY/Cursor/OpenCode
        for prompt in [
            "Haz un bot con AGY",
            "Spawn new bot with Cursor",
            "Necesito un bot con OpenCode",
            "Creame un bot con claude sonnet",
        ] {
            assert!(detect_spawn_intent(prompt), "missed spawn intent: {prompt}");
        }

        // 5. Directive JSON supports optional `harness` and `model` fields
        let directives = parse_spawn_bot_directives(
            r#"[SPAWN_BOT: {"name": "Claude Reviewer", "role": "Code review", "instructions": "Review PRs", "harness": "claude-code", "model": "claude-opus-5-5"}]"#,
        );
        assert_eq!(directives.len(), 1);
        assert_eq!(directives[0].harness.as_deref(), Some("claude-code"));
        assert_eq!(directives[0].model.as_deref(), Some("claude-opus-5-5"));
    }

    #[test]
    fn sanitize_assistant_turn_output_extracts_think_blocks_and_strips_directives_cleanly() {
        let raw = concat!(
            "<think>Plan 3 sub-bots for swaps.edel.finance without inventing findings.</think>\n\n",
            "Launching **3 Sub-Bots** on our shared VM now.\n",
            "[SPAWN_BOT: {\"name\": \"ContratoAnalista\", \"role\": \"Audit\", \"instructions\": \"Inspect [contracts] and \\\"ABI\\\"\"}]\n",
            "[ASK_BOT: {\"to\": \"AuditorHistorico\", \"message\": \"Check public reports\"}]\n",
            "[CREATE_GROUP: {\"name\": \"Squad\", \"members\": [\"Orchestrator Bot\", \"Coding Bot\"]}]\n",
            "[CLOUD_EXEC: {\"command\": \"ls -la /workspace\"}]\n",
            "<THINKING>Second trace block.</THINKING>\n",
            "Waiting for their real output.<think>Unclosed trailing thought"
        );
        let (clean, reasoning) =
            sanitize_assistant_turn_output(raw, Some("Existing reasoning.".into()));
        assert_eq!(
            clean,
            "Launching **3 Sub-Bots** on our shared VM now.\n\nWaiting for their real output."
        );
        assert!(!clean.contains("<think"));
        assert!(!clean.contains("[SPAWN_BOT:"));
        assert!(!clean.contains("[ASK_BOT:"));
        assert!(!clean.contains("[CREATE_GROUP:"));
        assert!(!clean.contains("[CLOUD_EXEC:"));

        let r = reasoning.expect("reasoning should be extracted");
        assert!(r.contains("Existing reasoning."));
        assert!(r.contains("Plan 3 sub-bots for swaps.edel.finance without inventing findings."));
        assert!(r.contains("Second trace block."));
        assert!(r.contains("Unclosed trailing thought"));

        // Idempotent when re-run defensively on already-sanitized content + reasoning.
        let (clean2, reasoning2) = sanitize_assistant_turn_output(&clean, Some(r.clone()));
        assert_eq!(clean2, clean);
        assert_eq!(reasoning2.as_deref(), Some(r.as_str()));

        // Stray closing tags never leak either.
        let (stray_clean, stray_reasoning) =
            sanitize_assistant_turn_output("Clean answer</think> here.</thinking>", None);
        assert_eq!(stray_clean, "Clean answer here.");
        assert!(stray_reasoning.is_none());
    }

    #[test]
    fn detects_connect_plugin_intent_and_parses_or_strips_connect_plugin_directives() {
        let custom = vec![crate::api::PluginItem {
            id: "notion".into(),
            name: "Notion".into(),
            description: "Docs".into(),
            scope: "workspace".into(),
            enabled: false,
        }];

        assert_eq!(
            detect_connect_plugin_intent("connect github", &custom).as_deref(),
            Some("github")
        );
        assert_eq!(
            detect_connect_plugin_intent("Please connect my Gmail account", &custom).as_deref(),
            Some("gmail")
        );
        assert_eq!(
            detect_connect_plugin_intent("connect google calendar", &custom).as_deref(),
            Some("google-calendar")
        );
        assert_eq!(
            detect_connect_plugin_intent("link google drive", &custom).as_deref(),
            Some("google-drive")
        );
        assert_eq!(
            detect_connect_plugin_intent("conectar google sheets", &custom).as_deref(),
            Some("google-sheets")
        );
        assert_eq!(
            detect_connect_plugin_intent("connect slack", &custom).as_deref(),
            Some("slack")
        );
        assert_eq!(
            detect_connect_plugin_intent("connect notion", &custom).as_deref(),
            Some("notion")
        );
        // Disconnect or unrelated mentions must not trigger connect intent.
        assert_eq!(
            detect_connect_plugin_intent("disconnect github", &custom),
            None
        );
        assert_eq!(
            detect_connect_plugin_intent("Review my latest github PRs", &custom),
            None
        );

        let reply = "Opening GitHub now. [CONNECT_PLUGIN: github]\nAlso preparing Calendar [CONNECT_PLUGIN: {\"id\": \"google calendar\"}]";
        assert_eq!(
            parse_connect_plugin_directives(reply),
            vec!["github".to_string(), "google-calendar".to_string()]
        );
        let (clean, _) = sanitize_assistant_turn_output(reply, None);
        assert!(!clean.contains("CONNECT_PLUGIN"));
        assert!(clean.contains("Opening GitHub now."));
    }
}
