//! Per-account Joined Cross-Harness Memory (Local RAG + Auto-Import).
//!
//! Pure Rust stdlib + serde implementation (zero heavy C/SQLite crates).
//! Scans local conversation logs across installed AI harnesses (Claude Code, Codex,
//! Antigravity/AGY, Gemini CLI, Cursor, and ChatGPT `conversations.json` exports),
//! normalizes turns into [`JoinedMemoryEntry`] records stored strictly per signed-in
//! account (`joined-memory-<sha256_16(email)>.json`), and runs fast Okapi BM25
//! retrieval so switching harnesses never loses context.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Compact prompt token budget when knowledge is baked into the user's own trained model
/// weights via Fisher WSP + NCM instead of stuffed into raw context every turn.
pub const OWN_MODEL_PROMPT_TOKENS: usize = 320;

const MAX_SCAN_DEPTH: usize = 6;
const MAX_FILES_PER_HARNESS: usize = 160;
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_TOTAL_ENTRIES: usize = 2000;
const MAX_ENTRY_CHARS: usize = 600;
const MAX_KEYWORDS_PER_ENTRY: usize = 24;
const BM25_K1: f64 = 1.5;
const BM25_B: f64 = 0.75;

const STOP_WORDS: &[&str] = &[
    "the", "and", "for", "that", "this", "with", "from", "have", "are", "was", "were", "will",
    "would", "could", "should", "what", "when", "where", "which", "who", "how", "why", "you",
    "your", "our", "out", "into", "about", "just", "like", "then", "than", "them", "they", "their",
    "there", "here", "been", "being", "also", "more", "some", "such", "only", "very", "can", "not",
    "but", "all", "any", "has", "had", "did", "does", "done", "use", "using", "used", "make",
    "please", "need", "want", "yes", "true", "false", "null", "none",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JoinedMemoryEntry {
    pub id: String,
    pub source_harness: String,
    pub project: String,
    pub timestamp: String,
    pub role: String,
    pub text: String,
    #[serde(default)]
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JoinedMemorySnippet {
    pub id: String,
    pub source_harness: String,
    pub project: String,
    pub timestamp: String,
    pub role: String,
    pub text: String,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct JoinedMemoryStats {
    pub total_harnesses_joined: usize,
    #[serde(default)]
    pub harnesses: Vec<String>,
    pub total_turns: usize,
    pub estimated_massive_context_tokens: usize,
    pub own_model_prompt_tokens: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_scanned_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JoinedMemoryRetrieval {
    pub snippets: Vec<JoinedMemorySnippet>,
    pub context_block: String,
    pub stats: JoinedMemoryStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct JoinedMemoryStore {
    pub account_hash: String,
    #[serde(default)]
    pub entries: Vec<JoinedMemoryEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_scanned_at: Option<String>,
}

/// Returns the deterministic 16-hex-character SHA-256 prefix of a normalized account email.
pub fn account_email_hash_16(email: &str) -> String {
    let normalized = email.trim().to_ascii_lowercase();
    let digest = Sha256::digest(normalized.as_bytes());
    let mut out = String::with_capacity(16);
    for b in &digest[..8] {
        use std::fmt::Write;
        let _ = write!(&mut out, "{:02x}", b);
    }
    out
}

/// Strictly per-account local file path: `joined-memory-<sha256_16(email)>.json`.
pub fn joined_memory_file_path(data_dir: &Path, email: &str) -> PathBuf {
    data_dir.join(format!(
        "joined-memory-{}.json",
        account_email_hash_16(email)
    ))
}

/// Loads the per-account Joined Memory store from disk.
/// Never reads or mixes entries from another account's file.
pub fn load_joined_memory(data_dir: &Path, email: &str) -> JoinedMemoryStore {
    let trimmed = email.trim();
    if trimmed.is_empty() {
        return JoinedMemoryStore::default();
    }
    let expected_hash = account_email_hash_16(trimmed);
    let path = joined_memory_file_path(data_dir, trimmed);
    let Ok(raw) = fs::read_to_string(&path) else {
        return JoinedMemoryStore {
            account_hash: expected_hash,
            entries: Vec::new(),
            last_scanned_at: None,
        };
    };
    match serde_json::from_str::<JoinedMemoryStore>(&raw) {
        Ok(store) if store.account_hash == expected_hash => store,
        _ => JoinedMemoryStore {
            account_hash: expected_hash,
            entries: Vec::new(),
            last_scanned_at: None,
        },
    }
}

/// Persists the per-account Joined Memory store with private `0600` permissions.
pub fn save_joined_memory(
    data_dir: &Path,
    email: &str,
    store: &JoinedMemoryStore,
) -> Result<PathBuf, String> {
    let trimmed = email.trim();
    if trimmed.is_empty() {
        return Err("Account email is required for per-account joined memory".into());
    }
    let expected_hash = account_email_hash_16(trimmed);
    if !store.account_hash.is_empty() && store.account_hash != expected_hash {
        return Err("Joined memory account hash mismatch; refusing cross-account write".into());
    }
    let mut sanitized = store.clone();
    sanitized.account_hash = expected_hash;
    let path = joined_memory_file_path(data_dir, trimmed);
    let payload = serde_json::to_vec_pretty(&sanitized)
        .map_err(|e| format!("Failed to serialize joined memory: {e}"))?;
    crate::pq_vault::write_private_file_0600(data_dir, &path, &payload)
        .map_err(|e| format!("Failed to write joined memory file: {e}"))?;
    Ok(path)
}

/// Human-friendly display name for a harness identifier.
pub fn harness_display_name(harness: &str) -> &'static str {
    match harness.trim().to_ascii_lowercase().as_str() {
        "claude-code" | "claude" => "Claude Code",
        "codex" => "Codex",
        "antigravity" | "agy" => "Antigravity",
        "gemini-cli" | "gemini" => "Gemini CLI",
        "cursor" => "Cursor",
        "chatgpt" | "chatgpt-export" => "ChatGPT",
        "opencode" => "OpenCode",
        _ => "External Harness",
    }
}

/// Estimates token count (~4 chars/token plus turn framing overhead).
pub fn estimate_tokens(text: &str) -> usize {
    let chars = text.chars().count();
    if chars == 0 {
        0
    } else {
        chars.div_ceil(4)
    }
}

/// Extracts normalized lowercase keywords (stop-words removed, deduplicated).
pub fn extract_keywords(text: &str) -> Vec<String> {
    let stop: HashSet<&str> = STOP_WORDS.iter().copied().collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for tok in tokenize_text(text) {
        if tok.len() < 2 || stop.contains(tok.as_str()) {
            continue;
        }
        if seen.insert(tok.clone()) {
            out.push(tok);
            if out.len() >= MAX_KEYWORDS_PER_ENTRY {
                break;
            }
        }
    }
    out
}

fn tokenize_text(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .map(|s| {
            s.trim_matches(|c| c == '_' || c == '-')
                .to_ascii_lowercase()
        })
        .filter(|s| s.len() >= 2)
        .collect()
}

fn truncate_clean(text: &str, max_chars: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        return collapsed;
    }
    let mut out: String = collapsed
        .chars()
        .take(max_chars.saturating_sub(1))
        .collect();
    out.push('…');
    out
}

fn entry_id(harness: &str, project: &str, role: &str, text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(harness.as_bytes());
    hasher.update(b"|");
    hasher.update(project.as_bytes());
    hasher.update(b"|");
    hasher.update(role.as_bytes());
    hasher.update(b"|");
    hasher.update(text.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(20);
    for b in &digest[..10] {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{:02x}", b);
    }
    format!("jm-{hex}")
}

fn make_entry(
    source_harness: &str,
    project: &str,
    timestamp: &str,
    role: &str,
    raw_text: &str,
) -> Option<JoinedMemoryEntry> {
    let text = truncate_clean(raw_text, MAX_ENTRY_CHARS);
    if text.len() < 8 {
        return None;
    }
    let norm_role = match role.trim().to_ascii_lowercase().as_str() {
        "user" | "human" => "user",
        "assistant" | "model" | "bot" | "ai" => "assistant",
        _ => return None,
    };
    let clean_project = if project.trim().is_empty() {
        "general".to_string()
    } else {
        truncate_clean(project, 64)
    };
    let keywords = extract_keywords(&format!("{clean_project} {text}"));
    let id = entry_id(source_harness, &clean_project, norm_role, &text);
    Some(JoinedMemoryEntry {
        id,
        source_harness: source_harness.to_string(),
        project: clean_project,
        timestamp: timestamp.trim().to_string(),
        role: norm_role.to_string(),
        text,
        keywords,
    })
}

fn extract_content_text(val: &serde_json::Value) -> String {
    match val {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(items) => {
            let mut parts = Vec::new();
            for item in items {
                if let Some(s) = item.as_str() {
                    parts.push(s.to_string());
                } else if let Some(obj) = item.as_object() {
                    if let Some(t) = obj
                        .get("text")
                        .or_else(|| obj.get("content"))
                        .or_else(|| obj.get("input_text"))
                        .or_else(|| obj.get("output_text"))
                        .and_then(|v| v.as_str())
                    {
                        parts.push(t.to_string());
                    }
                }
            }
            parts.join(" ")
        }
        serde_json::Value::Object(obj) => {
            if let Some(parts) = obj.get("parts") {
                return extract_content_text(parts);
            }
            obj.get("text")
                .or_else(|| obj.get("content"))
                .map(extract_content_text)
                .unwrap_or_default()
        }
        _ => String::new(),
    }
}

/// Parses a Claude Code JSONL transcript (`~/.claude/projects/**/*.jsonl`).
pub fn parse_claude_code_jsonl(raw: &str, project: &str) -> Vec<JoinedMemoryEntry> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        let ts = val
            .get("timestamp")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let proj = val
            .get("cwd")
            .and_then(|v| v.as_str())
            .and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
            .unwrap_or(project);

        // Format A: { "type": "user"|"assistant", "message": { "role": ..., "content": ... } }
        if let Some(msg) = val.get("message").and_then(|v| v.as_object()) {
            let role = msg
                .get("role")
                .and_then(|v| v.as_str())
                .or_else(|| val.get("type").and_then(|v| v.as_str()))
                .unwrap_or_default();
            let text = msg
                .get("content")
                .map(extract_content_text)
                .unwrap_or_default();
            if let Some(entry) = make_entry("claude-code", proj, ts, role, &text) {
                out.push(entry);
            }
            continue;
        }
        // Format B: { "role": "user"|"assistant", "content": ... }
        if let Some(role) = val.get("role").and_then(|v| v.as_str()) {
            let text = val
                .get("content")
                .map(extract_content_text)
                .unwrap_or_default();
            if let Some(entry) = make_entry("claude-code", proj, ts, role, &text) {
                out.push(entry);
            }
        }
    }
    out
}

/// Parses a Codex session JSONL file (`~/.codex/sessions/**/*.jsonl`).
pub fn parse_codex_jsonl(raw: &str, project: &str) -> Vec<JoinedMemoryEntry> {
    let mut out = Vec::new();
    let mut session_project = project.to_string();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        let ts = val
            .get("timestamp")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if val.get("type").and_then(|v| v.as_str()) == Some("session_meta") {
            if let Some(cwd) = val
                .pointer("/payload/cwd")
                .and_then(|v| v.as_str())
                .and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
            {
                session_project = cwd.to_string();
            }
            continue;
        }
        // Format A: { "type": "response_item", "payload": { "type": "message", "role": ..., "content": [...] } }
        if let Some(payload) = val.get("payload").and_then(|v| v.as_object()) {
            if let Some(role) = payload.get("role").and_then(|v| v.as_str()) {
                let text = payload
                    .get("content")
                    .map(extract_content_text)
                    .unwrap_or_default();
                if let Some(entry) = make_entry("codex", &session_project, ts, role, &text) {
                    out.push(entry);
                }
                continue;
            }
            if let Some(msg_text) = payload.get("message").and_then(|v| v.as_str()) {
                let role = if payload.get("type").and_then(|v| v.as_str()) == Some("user_message") {
                    "user"
                } else {
                    "assistant"
                };
                if let Some(entry) = make_entry("codex", &session_project, ts, role, msg_text) {
                    out.push(entry);
                }
                continue;
            }
        }
        // Format B: direct { "role": ..., "content": ... }
        if let Some(role) = val.get("role").and_then(|v| v.as_str()) {
            let text = val
                .get("content")
                .map(extract_content_text)
                .unwrap_or_default();
            if let Some(entry) = make_entry("codex", &session_project, ts, role, &text) {
                out.push(entry);
            }
        }
    }
    out
}

/// Parses an Antigravity / AGY transcript JSONL file (`~/.gemini/antigravity-cli/brain/**/transcript*.jsonl`).
pub fn parse_antigravity_jsonl(raw: &str, project: &str) -> Vec<JoinedMemoryEntry> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        let ts = val
            .get("timestamp")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let role = val
            .get("role")
            .and_then(|v| v.as_str())
            .or_else(|| val.get("author").and_then(|v| v.as_str()))
            .or_else(|| val.get("type").and_then(|v| v.as_str()))
            .unwrap_or_default();
        let text = val
            .get("content")
            .or_else(|| val.get("text"))
            .or_else(|| val.get("message"))
            .map(extract_content_text)
            .unwrap_or_default();
        if let Some(entry) = make_entry("antigravity", project, ts, role, &text) {
            out.push(entry);
        }
    }
    out
}

/// Parses a Gemini CLI or Cursor JSON/JSONL/Markdown chat file.
pub fn parse_generic_harness_chat(
    raw: &str,
    source_harness: &str,
    project: &str,
) -> Vec<JoinedMemoryEntry> {
    let mut out = Vec::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return out;
    }

    // Try full JSON document first (Gemini CLI / Cursor JSON export)
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let messages = val
                .get("messages")
                .and_then(|v| v.as_array())
                .or_else(|| val.get("history").and_then(|v| v.as_array()))
                .or_else(|| val.as_array());
            if let Some(arr) = messages {
                for item in arr {
                    let ts = item
                        .get("timestamp")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default();
                    let role = item
                        .get("role")
                        .and_then(|v| v.as_str())
                        .or_else(|| item.get("type").and_then(|v| v.as_str()))
                        .unwrap_or_default();
                    let text = item
                        .get("content")
                        .or_else(|| item.get("text"))
                        .or_else(|| item.get("parts"))
                        .map(extract_content_text)
                        .unwrap_or_default();
                    if let Some(entry) = make_entry(source_harness, project, ts, role, &text) {
                        out.push(entry);
                    }
                }
                return out;
            }
        }
    }

    // Fallback: JSONL lines
    for line in trimmed.lines() {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(line.trim()) {
            let ts = val
                .get("timestamp")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let role = val.get("role").and_then(|v| v.as_str()).unwrap_or_default();
            let text = val
                .get("content")
                .or_else(|| val.get("text"))
                .map(extract_content_text)
                .unwrap_or_default();
            if let Some(entry) = make_entry(source_harness, project, ts, role, &text) {
                out.push(entry);
            }
        }
    }
    out
}

/// Parses a ChatGPT `conversations.json` export file.
pub fn parse_chatgpt_conversations_json(raw: &str) -> Vec<JoinedMemoryEntry> {
    let mut out = Vec::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return out;
    };
    let Some(conversations) = val.as_array() else {
        return out;
    };
    for conv in conversations {
        let title = conv
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("ChatGPT");
        let Some(mapping) = conv.get("mapping").and_then(|v| v.as_object()) else {
            continue;
        };
        let mut nodes: Vec<(f64, String, String)> = Vec::new();
        for node in mapping.values() {
            let Some(msg) = node.get("message").and_then(|v| v.as_object()) else {
                continue;
            };
            let role = msg
                .get("author")
                .and_then(|a| a.get("role"))
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let text = msg
                .get("content")
                .map(extract_content_text)
                .unwrap_or_default();
            let create_time = msg
                .get("create_time")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            if !text.trim().is_empty() {
                nodes.push((create_time, role.to_string(), text));
            }
        }
        nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (ts_num, role, text) in nodes {
            let ts = if ts_num > 0.0 {
                format!("{}", ts_num as u64)
            } else {
                String::new()
            };
            if let Some(entry) = make_entry("chatgpt", title, &ts, &role, &text) {
                out.push(entry);
            }
        }
    }
    out
}

fn is_sensitive_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    for token in [
        "auth",
        "cred",
        "credential",
        "secret",
        "token",
        "oauth",
        "cookie",
        "key",
        "password",
        "passwd",
        "settings",
        "config",
        ".env",
    ] {
        if lower == token
            || lower.starts_with(&format!("{token}."))
            || lower.starts_with(&format!("{token}_"))
            || lower.starts_with(&format!("{token}-"))
            || lower.contains(&format!(".{token}."))
            || lower.contains(&format!("_{token}."))
            || lower.contains(&format!("-{token}."))
        {
            return true;
        }
    }
    false
}

fn collect_files(
    dir: &Path,
    depth: usize,
    extensions: &[&str],
    name_prefix: Option<&str>,
    out: &mut Vec<PathBuf>,
) {
    if depth > MAX_SCAN_DEPTH || out.len() >= MAX_FILES_PER_HARNESS {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_FILES_PER_HARNESS {
            break;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let fname = entry.file_name().to_string_lossy().to_string();
        if meta.is_dir() {
            if fname == "node_modules" || fname == ".git" || fname == "target" {
                continue;
            }
            collect_files(&path, depth + 1, extensions, name_prefix, out);
        } else if meta.is_file() {
            if meta.len() == 0 || meta.len() > MAX_FILE_BYTES || is_sensitive_filename(&fname) {
                continue;
            }
            if let Some(prefix) = name_prefix {
                if !fname.starts_with(prefix) {
                    continue;
                }
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if extensions.iter().any(|e| *e == ext) {
                out.push(path);
            }
        }
    }
}

fn project_label_from_path(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .ok()
        .and_then(|rel| rel.components().next())
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "general".to_string())
}

fn now_unix_string() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

/// Scans all supported local harness folders under `home_dir` and builds a fresh
/// per-account [`JoinedMemoryStore`].
pub fn scan_local_harnesses(home_dir: &Path, email: &str) -> JoinedMemoryStore {
    let mut entries = Vec::new();
    let mut seen_ids = HashSet::new();

    let mut push_entries = |batch: Vec<JoinedMemoryEntry>| {
        for item in batch {
            if seen_ids.insert(item.id.clone()) {
                entries.push(item);
            }
        }
    };

    // 1. Claude Code (~/.claude/projects/**/*.jsonl)
    let claude_root = home_dir.join(".claude").join("projects");
    if claude_root.is_dir() {
        let mut files = Vec::new();
        collect_files(&claude_root, 0, &["jsonl"], None, &mut files);
        for file in files {
            if let Ok(raw) = fs::read_to_string(&file) {
                let proj = project_label_from_path(&claude_root, &file);
                push_entries(parse_claude_code_jsonl(&raw, &proj));
            }
        }
    }

    // 2. Codex (~/.codex/sessions/**/*.jsonl)
    let codex_root = home_dir.join(".codex").join("sessions");
    if codex_root.is_dir() {
        let mut files = Vec::new();
        collect_files(&codex_root, 0, &["jsonl"], None, &mut files);
        for file in files {
            if let Ok(raw) = fs::read_to_string(&file) {
                let proj = project_label_from_path(&codex_root, &file);
                push_entries(parse_codex_jsonl(&raw, &proj));
            }
        }
    }

    // 3. Antigravity / AGY (~/.gemini/antigravity-cli/brain/**/transcript*.jsonl)
    let agy_root = home_dir
        .join(".gemini")
        .join("antigravity-cli")
        .join("brain");
    if agy_root.is_dir() {
        let mut files = Vec::new();
        collect_files(&agy_root, 0, &["jsonl"], Some("transcript"), &mut files);
        for file in files {
            if let Ok(raw) = fs::read_to_string(&file) {
                let proj = project_label_from_path(&agy_root, &file);
                push_entries(parse_antigravity_jsonl(&raw, &proj));
            }
        }
    }

    // 4. Gemini CLI (~/.gemini/tmp/**/chats/*.json or ~/.gemini/sessions/**/*.jsonl)
    for gemini_root in [
        home_dir.join(".gemini").join("tmp"),
        home_dir.join(".gemini").join("sessions"),
    ] {
        if gemini_root.is_dir() {
            let mut files = Vec::new();
            collect_files(&gemini_root, 0, &["json", "jsonl"], None, &mut files);
            for file in files {
                if let Ok(raw) = fs::read_to_string(&file) {
                    let proj = project_label_from_path(&gemini_root, &file);
                    push_entries(parse_generic_harness_chat(&raw, "gemini-cli", &proj));
                }
            }
        }
    }

    // 5. Cursor (~/.cursor/chats/**/*.{json,jsonl})
    let cursor_root = home_dir.join(".cursor").join("chats");
    if cursor_root.is_dir() {
        let mut files = Vec::new();
        collect_files(&cursor_root, 0, &["json", "jsonl"], None, &mut files);
        for file in files {
            if let Ok(raw) = fs::read_to_string(&file) {
                let proj = project_label_from_path(&cursor_root, &file);
                push_entries(parse_generic_harness_chat(&raw, "cursor", &proj));
            }
        }
    }

    // 6. ChatGPT export (`~/.eigna/imports/conversations.json` or `~/Downloads/conversations.json`)
    for chatgpt_path in [
        home_dir
            .join(".eigna")
            .join("imports")
            .join("conversations.json"),
        home_dir.join("Downloads").join("conversations.json"),
    ] {
        if chatgpt_path.is_file() {
            if let Ok(meta) = fs::metadata(&chatgpt_path) {
                if meta.len() <= MAX_FILE_BYTES {
                    if let Ok(raw) = fs::read_to_string(&chatgpt_path) {
                        push_entries(parse_chatgpt_conversations_json(&raw));
                    }
                }
            }
        }
    }

    if entries.len() > MAX_TOTAL_ENTRIES {
        let drain_count = entries.len() - MAX_TOTAL_ENTRIES;
        entries.drain(..drain_count);
    }

    JoinedMemoryStore {
        account_hash: account_email_hash_16(email),
        entries,
        last_scanned_at: Some(now_unix_string()),
    }
}

/// Scans the current user's home directory (`HOME` / `USERPROFILE`) for local harness logs.
pub fn scan_default_local_harnesses(email: &str) -> JoinedMemoryStore {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    scan_local_harnesses(&home, email)
}

impl JoinedMemoryStore {
    /// Computes aggregate stats for UI display and the `"Own Model vs. Massive Context"` benchmark card.
    pub fn stats(&self) -> JoinedMemoryStats {
        let mut harness_set = BTreeSet::new();
        let mut total_tokens = 0usize;
        for entry in &self.entries {
            harness_set.insert(harness_display_name(&entry.source_harness).to_string());
            total_tokens += estimate_tokens(&entry.text) + 12; // ~12 tokens framing overhead/turn
        }
        let harnesses: Vec<String> = harness_set.into_iter().collect();
        JoinedMemoryStats {
            total_harnesses_joined: harnesses.len(),
            harnesses,
            total_turns: self.entries.len(),
            estimated_massive_context_tokens: total_tokens,
            own_model_prompt_tokens: OWN_MODEL_PROMPT_TOKENS,
            last_scanned_at: self.last_scanned_at.clone(),
        }
    }

    /// Fast Okapi BM25 retrieval over all joined cross-harness memory entries.
    pub fn retrieve_joined_context(&self, query: &str, top_k: usize) -> JoinedMemoryRetrieval {
        let stats = self.stats();
        if self.entries.is_empty() || top_k == 0 {
            return JoinedMemoryRetrieval {
                snippets: Vec::new(),
                context_block: String::new(),
                stats,
            };
        }

        let stop: HashSet<&str> = STOP_WORDS.iter().copied().collect();
        let query_terms: Vec<String> = tokenize_text(query)
            .into_iter()
            .filter(|t| !stop.contains(t.as_str()))
            .collect();
        if query_terms.is_empty() {
            return JoinedMemoryRetrieval {
                snippets: Vec::new(),
                context_block: String::new(),
                stats,
            };
        }

        let n_docs = self.entries.len() as f64;
        let mut doc_tokens: Vec<HashMap<String, usize>> = Vec::with_capacity(self.entries.len());
        let mut doc_lens: Vec<usize> = Vec::with_capacity(self.entries.len());
        let mut df: HashMap<String, usize> = HashMap::new();

        for entry in &self.entries {
            let mut tf: HashMap<String, usize> = HashMap::new();
            let mut count = 0usize;
            for tok in tokenize_text(&entry.text) {
                *tf.entry(tok).or_insert(0) += 1;
                count += 1;
            }
            for kw in &entry.keywords {
                *tf.entry(kw.to_ascii_lowercase()).or_insert(0) += 1;
                count += 1;
            }
            for tok in tokenize_text(&entry.project) {
                *tf.entry(tok).or_insert(0) += 1;
                count += 1;
            }
            for term in tf.keys() {
                *df.entry(term.clone()).or_insert(0) += 1;
            }
            doc_lens.push(count.max(1));
            doc_tokens.push(tf);
        }

        let avgdl = (doc_lens.iter().sum::<usize>() as f64 / n_docs).max(1.0);
        let mut scored: Vec<(f64, usize)> = Vec::new();

        for (idx, tf_map) in doc_tokens.iter().enumerate() {
            let dl = doc_lens[idx] as f64;
            let mut score = 0.0f64;
            for q in &query_terms {
                let Some(&tf_raw) = tf_map.get(q) else {
                    continue;
                };
                let tf = tf_raw as f64;
                let doc_freq = *df.get(q).unwrap_or(&0) as f64;
                let idf = ((n_docs - doc_freq + 0.5) / (doc_freq + 0.5) + 1.0).ln();
                let denom = tf + BM25_K1 * (1.0 - BM25_B + BM25_B * (dl / avgdl));
                score += idf * (tf * (BM25_K1 + 1.0)) / denom;
            }
            if score > 0.0 {
                scored.push((score, idx));
            }
        }

        scored.sort_by(|a, b| {
            b.0.total_cmp(&a.0)
                .then_with(|| self.entries[a.1].id.cmp(&self.entries[b.1].id))
        });
        scored.truncate(top_k);

        let snippets: Vec<JoinedMemorySnippet> = scored
            .into_iter()
            .map(|(score, idx)| {
                let e = &self.entries[idx];
                JoinedMemorySnippet {
                    id: e.id.clone(),
                    source_harness: e.source_harness.clone(),
                    project: e.project.clone(),
                    timestamp: e.timestamp.clone(),
                    role: e.role.clone(),
                    text: e.text.clone(),
                    score,
                }
            })
            .collect();

        let context_block = if snippets.is_empty() {
            String::new()
        } else {
            let mut used_harnesses = BTreeSet::new();
            for s in &snippets {
                used_harnesses.insert(harness_display_name(&s.source_harness));
            }
            let header = format!(
                "[Joined Memory across {}]",
                used_harnesses.into_iter().collect::<Vec<_>>().join(", ")
            );
            let lines: Vec<String> = snippets
                .iter()
                .map(|s| {
                    format!(
                        "- [{} · {}] ({}): {}",
                        s.source_harness,
                        s.project,
                        s.role,
                        truncate_clean(&s.text, 240)
                    )
                })
                .collect();
            format!("{header}\n{}\n[/Joined Memory]", lines.join("\n"))
        };

        JoinedMemoryRetrieval {
            snippets,
            context_block,
            stats,
        }
    }
}

/// Prepends compact `[Joined Memory across <harnesses>]` context to an outbound prompt
/// whenever relevant snippets exist.
pub fn prepend_joined_memory_to_prompt(
    store: &JoinedMemoryStore,
    prompt: &str,
    top_k: usize,
) -> String {
    let retrieval = store.retrieve_joined_context(prompt, top_k);
    if retrieval.context_block.is_empty() {
        prompt.to_string()
    } else {
        format!("{}\n\n{prompt}", retrieval.context_block)
    }
}

/// Builds a personalized recall test question from the user's Joined Memory for the
/// `"Try to teach your own model about you"` benchmark CTA.
pub fn build_personal_recall_prompt(store: &JoinedMemoryStore) -> String {
    let stats = store.stats();
    if stats.total_turns == 0 {
        return "What do you know about my current projects, preferred coding stack, and top priorities this week? Ask me 3 quick questions to teach you about me.".to_string();
    }
    let harness_list = if stats.harnesses.is_empty() {
        "my local harnesses".to_string()
    } else {
        stats.harnesses.join(", ")
    };
    let sample_project = store
        .entries
        .iter()
        .rev()
        .find(|e| e.project != "general" && !e.project.trim().is_empty())
        .map(|e| e.project.as_str())
        .unwrap_or("my recent work");
    format!(
        "Recall check across {harness_list} ({} turns joined): Based on my recent work on {sample_project}, summarize what I am building, the key technical decisions I made, and my top 3 next priorities.",
        stats.total_turns
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLAUDE_CODE_SAMPLE_JSONL: &str = r#"{"type":"user","timestamp":"2026-12-10T10:00:00Z","cwd":"/Users/founder/eigna-bots","message":{"role":"user","content":"We decided to build Secretary Bot with pure Rust BM25 joined memory and zero SQLite crates."}}
{"type":"assistant","timestamp":"2026-12-10T10:00:12Z","cwd":"/Users/founder/eigna-bots","message":{"role":"assistant","content":[{"type":"text","text":"Great call. Pure Rust BM25 keeps desktop startup fast and isolates each account in joined-memory-<hash>.json."}]}}
"#;

    const CODEX_SAMPLE_JSONL: &str = r#"{"type":"session_meta","timestamp":"2026-12-10T11:00:00Z","payload":{"cwd":"/Users/founder/eigna-billing"}}
{"type":"response_item","timestamp":"2026-12-10T11:01:00Z","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Stripe webhook must verify signature before crediting GPU compute balance."}]}}
{"type":"response_item","timestamp":"2026-12-10T11:01:15Z","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Added HMAC-SHA256 verification and idempotency key check on Stripe invoices."}]}}
"#;

    const CHATGPT_EXPORT_SAMPLE_JSON: &str = r#"[
  {
    "title": "Founder Investor Update",
    "mapping": {
      "n1": {
        "message": {
          "author": {"role": "user"},
          "create_time": 1733820000.0,
          "content": {"parts": ["Draft our December investor update highlighting dedicated GPUs and Fisher WSP own weights."]}
        }
      },
      "n2": {
        "message": {
          "author": {"role": "assistant"},
          "create_time": 1733820010.0,
          "content": {"parts": ["Here is a crisp 3-bullet investor update covering dedicated machines, Fisher WSP, and Eigna Bots."]}
        }
      }
    }
  }
]"#;

    #[test]
    fn parses_claude_code_codex_and_chatgpt_exports() {
        let claude = parse_claude_code_jsonl(CLAUDE_CODE_SAMPLE_JSONL, "fallback");
        assert_eq!(claude.len(), 2);
        assert_eq!(claude[0].source_harness, "claude-code");
        assert_eq!(claude[0].project, "eigna-bots");
        assert_eq!(claude[0].role, "user");
        assert!(claude[0].keywords.contains(&"secretary".to_string()));
        assert!(claude[0].keywords.contains(&"bm25".to_string()));

        let codex = parse_codex_jsonl(CODEX_SAMPLE_JSONL, "fallback");
        assert_eq!(codex.len(), 2);
        assert_eq!(codex[0].source_harness, "codex");
        assert_eq!(codex[0].project, "eigna-billing");
        assert!(codex[0].text.contains("Stripe webhook"));

        let chatgpt = parse_chatgpt_conversations_json(CHATGPT_EXPORT_SAMPLE_JSON);
        assert_eq!(chatgpt.len(), 2);
        assert_eq!(chatgpt[0].source_harness, "chatgpt");
        assert_eq!(chatgpt[0].project, "Founder Investor Update");
        assert!(chatgpt[0].text.contains("Fisher WSP"));
    }

    #[test]
    fn bm25_retrieves_relevant_cross_harness_snippets_and_formats_context_block() {
        let mut entries = parse_claude_code_jsonl(CLAUDE_CODE_SAMPLE_JSONL, "eigna-bots");
        entries.extend(parse_codex_jsonl(CODEX_SAMPLE_JSONL, "eigna-billing"));
        entries.extend(parse_chatgpt_conversations_json(CHATGPT_EXPORT_SAMPLE_JSON));

        let store = JoinedMemoryStore {
            account_hash: account_email_hash_16("founder@eigna.ai"),
            entries,
            last_scanned_at: Some("1733820100".into()),
        };

        let result = store.retrieve_joined_context("How did we design Secretary Bot BM25?", 2);
        assert_eq!(result.snippets.len(), 2);
        assert_eq!(result.snippets[0].source_harness, "claude-code");
        assert!(result.snippets[0].score > 0.0);
        assert!(result
            .context_block
            .starts_with("[Joined Memory across Claude Code]"));
        assert!(result.context_block.ends_with("[/Joined Memory]"));

        let stripe_res = store.retrieve_joined_context("Stripe webhook GPU compute signature", 2);
        assert!(!stripe_res.snippets.is_empty());
        assert_eq!(stripe_res.snippets[0].source_harness, "codex");

        let augmented =
            prepend_joined_memory_to_prompt(&store, "Explain Fisher WSP investor update", 2);
        assert!(augmented.contains("[Joined Memory across ChatGPT]"));
        assert!(augmented.ends_with("Explain Fisher WSP investor update"));
    }

    #[test]
    fn enforces_strict_per_account_isolation_on_disk() {
        let dir = std::env::temp_dir().join(format!(
            "eigna-joined-mem-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();

        let alice_store = JoinedMemoryStore {
            account_hash: account_email_hash_16("Alice@Eigna.ai"),
            entries: parse_claude_code_jsonl(CLAUDE_CODE_SAMPLE_JSONL, "alice-proj"),
            last_scanned_at: Some("100".into()),
        };
        let bob_store = JoinedMemoryStore {
            account_hash: account_email_hash_16("bob@other.io"),
            entries: parse_codex_jsonl(CODEX_SAMPLE_JSONL, "bob-proj"),
            last_scanned_at: Some("200".into()),
        };

        let alice_path = save_joined_memory(&dir, "alice@eigna.ai", &alice_store).unwrap();
        let bob_path = save_joined_memory(&dir, "bob@other.io", &bob_store).unwrap();
        assert_ne!(alice_path, bob_path);
        assert!(alice_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("joined-memory-"));

        // Refuses cross-account write with mismatched hash
        assert!(save_joined_memory(&dir, "bob@other.io", &alice_store).is_err());

        let loaded_alice = load_joined_memory(&dir, "alice@eigna.ai");
        let loaded_bob = load_joined_memory(&dir, "bob@other.io");
        assert_eq!(loaded_alice.entries.len(), 2);
        assert_eq!(loaded_alice.entries[0].source_harness, "claude-code");
        assert_eq!(loaded_bob.entries.len(), 2);
        assert_eq!(loaded_bob.entries[0].source_harness, "codex");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn computes_stats_and_token_estimation_math() {
        let mut entries = parse_claude_code_jsonl(CLAUDE_CODE_SAMPLE_JSONL, "eigna-bots");
        entries.extend(parse_codex_jsonl(CODEX_SAMPLE_JSONL, "eigna-billing"));
        entries.extend(parse_chatgpt_conversations_json(CHATGPT_EXPORT_SAMPLE_JSON));

        let store = JoinedMemoryStore {
            account_hash: account_email_hash_16("founder@eigna.ai"),
            entries,
            last_scanned_at: Some("1733820100".into()),
        };

        let stats = store.stats();
        assert_eq!(stats.total_harnesses_joined, 3);
        assert_eq!(stats.total_turns, 6);
        assert_eq!(stats.own_model_prompt_tokens, OWN_MODEL_PROMPT_TOKENS);
        assert!(stats.estimated_massive_context_tokens > 100);
        assert_eq!(stats.harnesses, vec!["ChatGPT", "Claude Code", "Codex"]);

        let recall_q = build_personal_recall_prompt(&store);
        assert!(recall_q.contains("6 turns joined"));
        assert!(recall_q.contains("Claude Code"));
    }

    #[test]
    fn scans_local_harness_directories_and_skips_sensitive_files() {
        let home = std::env::temp_dir().join(format!(
            "eigna-joined-scan-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let claude_dir = home.join(".claude").join("projects").join("demo-app");
        let codex_dir = home.join(".codex").join("sessions").join("2026");
        let agy_dir = home
            .join(".gemini")
            .join("antigravity-cli")
            .join("brain")
            .join("conv-1")
            .join("logs");
        fs::create_dir_all(&claude_dir).unwrap();
        fs::create_dir_all(&codex_dir).unwrap();
        fs::create_dir_all(&agy_dir).unwrap();

        fs::write(claude_dir.join("session.jsonl"), CLAUDE_CODE_SAMPLE_JSONL).unwrap();
        fs::write(
            claude_dir.join("auth.jsonl"),
            r#"{"role":"user","content":"super secret auth token should never be scanned"}"#,
        )
        .unwrap();
        fs::write(codex_dir.join("rollout.jsonl"), CODEX_SAMPLE_JSONL).unwrap();
        fs::write(
            agy_dir.join("transcript.jsonl"),
            r#"{"role":"user","timestamp":"2026-12-11T09:00:00Z","content":"Antigravity workflow test for joined memory across harnesses."}"#,
        )
        .unwrap();

        let store = scan_local_harnesses(&home, "founder@eigna.ai");
        let stats = store.stats();
        assert_eq!(stats.total_harnesses_joined, 3);
        assert_eq!(stats.total_turns, 5);
        assert!(store
            .entries
            .iter()
            .all(|e| !e.text.contains("super secret auth token")));

        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn secretary_bot_preset_creates_bot_enables_joined_memory_and_is_idempotent() {
        let mut state = crate::state::AppState::bootstrap();
        assert!(!state.joined_memory_enabled);

        let bot = state.create_secretary_bot();
        assert_eq!(bot.name, crate::state::SECRETARY_BOT_NAME);
        assert_eq!(bot.role, crate::state::SECRETARY_BOT_ROLE);
        assert!(state.joined_memory_enabled);
        assert_eq!(state.selected_coworker_id, bot.id);
        assert_eq!(state.route, crate::state::Route::Chat);

        let count_after_first = state.coworkers.len();
        let again = state.create_secretary_bot();
        assert_eq!(again.id, bot.id);
        assert_eq!(state.coworkers.len(), count_after_first);
    }
}
