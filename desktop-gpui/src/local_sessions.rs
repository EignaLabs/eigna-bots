use crate::api::ChatMessage;
use crate::imports::{LocalSessionSummary, LocalSessionsResponse};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_DEPTH: usize = 6;
const MAX_FILES_PER_SOURCE: usize = 350;
const MAX_SUMMARY_SESSIONS: usize = 36;
const MAX_SCAN_BYTES: u64 = 384 * 1024;
const MAX_IMPORT_BYTES: u64 = 5 * 1024 * 1024;
const MAX_JSONL_FILE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_PREVIEW_CHARS: usize = 150;
const MAX_TITLE_CHARS: usize = 84;

struct SourceRule {
    source: &'static str,
    root_segments: &'static [&'static str],
    extensions: &'static [&'static str],
    exact_filename: Option<&'static str>,
}

const SOURCE_RULES: [SourceRule; 6] = [
    SourceRule {
        source: "claude-code",
        root_segments: &[".claude", "projects"],
        extensions: &["jsonl"],
        exact_filename: None,
    },
    SourceRule {
        source: "codex",
        root_segments: &[".codex", "sessions"],
        extensions: &["jsonl"],
        exact_filename: None,
    },
    SourceRule {
        source: "antigravity",
        root_segments: &[".gemini", "antigravity-cli", "brain"],
        extensions: &["jsonl"],
        exact_filename: Some("transcript.jsonl"),
    },
    SourceRule {
        source: "opencode",
        root_segments: &[".local", "share", "opencode", "storage", "session"],
        extensions: &["json"],
        exact_filename: None,
    },
    SourceRule {
        source: "opencode",
        root_segments: &[".opencode", "sessions"],
        extensions: &["json"],
        exact_filename: None,
    },
    SourceRule {
        source: "cursor",
        root_segments: &[".cursor", "chats"],
        extensions: &["json", "md"],
        exact_filename: None,
    },
];

#[derive(Debug, Clone)]
pub struct ParsedSession {
    pub title: String,
    pub preview: String,
    pub messages: Vec<ChatMessage>,
    pub is_subagent: bool,
}

#[derive(Debug, Clone)]
struct CandidateFile {
    source: &'static str,
    path: PathBuf,
    path_hash: String,
    mtime_secs: u64,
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

fn hash_path_24(rel: &str) -> String {
    let digest = Sha256::digest(rel.as_bytes());
    let mut hex = String::with_capacity(24);
    for byte in &digest[..12] {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{:02x}", byte);
    }
    hex
}

fn matches_rule(rule: &SourceRule, file_name: &str, rel_to_root: &str) -> bool {
    if is_sensitive_filename(file_name) {
        return false;
    }
    if let Some(exact) = rule.exact_filename {
        if file_name != exact {
            return false;
        }
    }
    if rule.source == "antigravity"
        && !rel_to_root.ends_with("/.system_generated/logs/transcript.jsonl")
    {
        return false;
    }
    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    rule.extensions.contains(&ext.as_str())
}

fn format_relative_age(mtime_secs: u64, now_secs: u64) -> String {
    let delta = now_secs.saturating_sub(mtime_secs);
    if delta < 60 {
        "Just now".into()
    } else if delta < 3600 {
        format!("{}m ago", delta / 60)
    } else if delta < 86_400 {
        format!("{}h ago", delta / 3600)
    } else {
        format!("{}d ago", delta / 86_400)
    }
}

fn collect_candidates(home_dir: &Path) -> Vec<CandidateFile> {
    let Ok(real_home) = fs::canonicalize(home_dir) else {
        return Vec::new();
    };
    let mut candidates = Vec::new();
    let mut seen_paths = HashSet::new();

    for rule in &SOURCE_RULES {
        let mut root = real_home.clone();
        for seg in rule.root_segments {
            root.push(seg);
        }
        let Ok(real_root) = fs::canonicalize(&root) else {
            continue;
        };
        if !real_root.starts_with(&real_home) || !real_root.is_dir() {
            continue;
        }

        let mut stack = vec![(real_root.clone(), 0usize)];
        let mut visited_dirs = HashSet::new();
        visited_dirs.insert(real_root.clone());
        let mut scanned = 0usize;

        while let Some((dir, depth)) = stack.pop() {
            if scanned >= MAX_FILES_PER_SOURCE {
                break;
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                if scanned >= MAX_FILES_PER_SOURCE {
                    break;
                }
                let entry_path = entry.path();
                let Ok(meta) = fs::symlink_metadata(&entry_path) else {
                    continue;
                };
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_dir() {
                    if depth < MAX_DEPTH && visited_dirs.insert(entry_path.clone()) {
                        stack.push((entry_path, depth + 1));
                    }
                    continue;
                }
                if !meta.is_file() || meta.len() == 0 {
                    continue;
                }
                let Some(file_name) = entry_path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                let is_jsonl = entry_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("jsonl"));
                let size_cap = if is_jsonl {
                    MAX_JSONL_FILE_BYTES
                } else {
                    MAX_IMPORT_BYTES
                };
                if meta.len() > size_cap {
                    continue;
                }
                let rel_to_root = entry_path
                    .strip_prefix(&real_root)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                if !matches_rule(rule, file_name, &rel_to_root) {
                    continue;
                }
                scanned += 1;
                if !seen_paths.insert(entry_path.clone()) {
                    continue;
                }
                let rel_to_home = entry_path
                    .strip_prefix(&real_home)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|| entry_path.to_string_lossy().into_owned());
                let mtime_secs = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                candidates.push(CandidateFile {
                    source: rule.source,
                    path: entry_path,
                    path_hash: hash_path_24(&rel_to_home),
                    mtime_secs,
                });
            }
        }
    }

    candidates.sort_by_key(|a| std::cmp::Reverse(a.mtime_secs));
    candidates
}

fn read_bounded_utf8(path: &Path, max_bytes: u64) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut buf = Vec::new();
    file.take(max_bytes).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// Reads up to the most recent `max_bytes` tail of a JSONL file. When the file exceeds
/// `max_bytes`, seeks to `file_len - max_bytes` and skips through the first `\n` so parsing
/// always starts cleanly on a complete UTF-8 / JSONL line boundary.
pub fn read_tail_bounded_utf8(path: &Path, max_bytes: u64) -> Option<String> {
    if max_bytes == 0 {
        return Some(String::new());
    }
    let mut file = File::open(path).ok()?;
    let file_len = file.metadata().ok()?.len();
    if file_len <= max_bytes {
        let mut buf = Vec::with_capacity(file_len as usize);
        file.read_to_end(&mut buf).ok()?;
        return Some(String::from_utf8_lossy(&buf).into_owned());
    }
    let seek_pos = file_len.saturating_sub(max_bytes);
    file.seek(SeekFrom::Start(seek_pos)).ok()?;
    let mut buf = Vec::with_capacity(max_bytes as usize);
    file.take(max_bytes).read_to_end(&mut buf).ok()?;
    let slice = if let Some(first_nl) = buf.iter().position(|&b| b == b'\n') {
        &buf[first_nl + 1..]
    } else {
        &buf[..]
    };
    Some(String::from_utf8_lossy(slice).into_owned())
}

fn is_subagent_or_handoff_boilerplate(raw: &str) -> bool {
    let cleaned = raw
        .replace("<USER_REQUEST>", "")
        .replace("</USER_REQUEST>", "")
        .replace("<SYSTEM_MESSAGE>", "")
        .replace("</SYSTEM_MESSAGE>", "");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("<hc ")
        || lower.starts_with("[message] timestamp=")
        || lower.starts_with("mission:")
        || lower.starts_with("you are worker")
        || lower.starts_with("you are eigna bots")
        || lower.starts_with("waiting for the ")
        || lower.starts_with("i am compiling")
        || lower.contains("<hc from=")
}

fn truncate_single_line(raw: &str, max_chars: usize) -> String {
    let cleaned = raw
        .replace("<USER_REQUEST>", "")
        .replace("</USER_REQUEST>", "")
        .replace("<SYSTEM_MESSAGE>", "")
        .replace("</SYSTEM_MESSAGE>", "");
    let collapsed: String = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = collapsed.chars().count();
    if count <= max_chars {
        collapsed
    } else {
        let prefix: String = collapsed
            .chars()
            .take(max_chars.saturating_sub(1))
            .collect();
        format!("{}…", prefix.trim_end())
    }
}

fn normalize_role(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "user" | "human" | "you" | "user_input" => Some("user"),
        "assistant" | "model" | "ai" | "cursor" | "agent" | "bot" | "planner_response" => {
            Some("assistant")
        }
        _ => None,
    }
}

fn extract_text_from_value(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.trim().to_string(),
        serde_json::Value::Array(items) => {
            let mut parts = Vec::new();
            for item in items {
                match item {
                    serde_json::Value::String(s) if !s.trim().is_empty() => {
                        parts.push(s.trim().to_string());
                    }
                    serde_json::Value::Object(map) => {
                        let kind = map.get("type").and_then(|v| v.as_str()).unwrap_or("");
                        if matches!(kind, "tool_result" | "thinking" | "reasoning") {
                            continue;
                        }
                        if let Some(txt) = map
                            .get("text")
                            .or_else(|| map.get("content"))
                            .and_then(|v| v.as_str())
                        {
                            let clean = txt.trim();
                            if !clean.is_empty() {
                                parts.push(clean.to_string());
                            }
                        }
                    }
                    _ => {}
                }
            }
            parts.join("\n\n")
        }
        serde_json::Value::Object(map) => map
            .get("text")
            .or_else(|| map.get("content"))
            .map(extract_text_from_value)
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn parse_jsonl_session(source: &str, raw: &str, fallback_title: &str) -> ParsedSession {
    let mut title: Option<String> = None;
    let mut messages: Vec<ChatMessage> = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.starts_with('{') {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        let Some(obj) = val.as_object() else {
            continue;
        };

        let entry_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if entry_type == "summary" {
            if let Some(s) = obj.get("summary").and_then(|v| v.as_str()) {
                if !s.trim().is_empty() {
                    title = Some(s.trim().to_string());
                }
            }
            continue;
        }
        if entry_type == "custom-title" {
            if let Some(s) = obj.get("customTitle").and_then(|v| v.as_str()) {
                if !s.trim().is_empty() {
                    title = Some(s.trim().to_string());
                }
            }
            continue;
        }
        if obj.get("isMeta").and_then(|v| v.as_bool()) == Some(true) {
            continue;
        }

        let (role, text) = match source {
            "codex" => {
                if entry_type == "response_item" {
                    let payload = obj.get("payload").and_then(|v| v.as_object());
                    let r = payload
                        .and_then(|p| p.get("role"))
                        .and_then(|v| v.as_str())
                        .and_then(normalize_role);
                    let t = payload
                        .and_then(|p| p.get("content"))
                        .map(extract_text_from_value)
                        .unwrap_or_default();
                    (r, t)
                } else if entry_type == "event_msg" {
                    let payload = obj.get("payload").and_then(|v| v.as_object());
                    let et = payload
                        .and_then(|p| p.get("type"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let r = match et {
                        "user_message" => Some("user"),
                        "agent_message" => Some("assistant"),
                        _ => None,
                    };
                    let t = payload
                        .and_then(|p| {
                            p.get("message")
                                .or_else(|| p.get("content"))
                                .or_else(|| p.get("text"))
                        })
                        .map(extract_text_from_value)
                        .unwrap_or_default();
                    (r, t)
                } else {
                    let r = obj
                        .get("role")
                        .and_then(|v| v.as_str())
                        .and_then(normalize_role);
                    let t = obj
                        .get("content")
                        .or_else(|| obj.get("text"))
                        .map(extract_text_from_value)
                        .unwrap_or_default();
                    (r, t)
                }
            }
            "antigravity" => {
                if entry_type == "USER_INPUT" {
                    let t = obj
                        .get("content")
                        .map(extract_text_from_value)
                        .unwrap_or_default();
                    (Some("user"), t)
                } else if entry_type == "PLANNER_RESPONSE" {
                    let t = obj
                        .get("response")
                        .or_else(|| obj.get("content"))
                        .or_else(|| obj.get("text"))
                        .map(extract_text_from_value)
                        .unwrap_or_default();
                    (Some("assistant"), t)
                } else {
                    let nested = obj.get("message").and_then(|v| v.as_object());
                    let r = obj
                        .get("role")
                        .or_else(|| obj.get("author"))
                        .or_else(|| nested.and_then(|m| m.get("role")))
                        .and_then(|v| v.as_str())
                        .and_then(normalize_role);
                    let t = obj
                        .get("parts")
                        .or_else(|| obj.get("content"))
                        .or_else(|| {
                            nested.and_then(|m| m.get("parts").or_else(|| m.get("content")))
                        })
                        .map(extract_text_from_value)
                        .unwrap_or_default();
                    (r, t)
                }
            }
            _ => {
                // Claude Code & generic JSONL
                if matches!(
                    entry_type,
                    "system" | "file-history-snapshot" | "progress" | "queue-operation"
                ) {
                    (None, String::new())
                } else {
                    let nested = obj.get("message").and_then(|v| v.as_object());
                    let r = normalize_role(entry_type).or_else(|| {
                        nested
                            .and_then(|m| m.get("role"))
                            .or_else(|| obj.get("role"))
                            .and_then(|v| v.as_str())
                            .and_then(normalize_role)
                    });
                    let t = nested
                        .and_then(|m| m.get("content"))
                        .or_else(|| obj.get("content"))
                        .map(extract_text_from_value)
                        .unwrap_or_default();
                    (r, t)
                }
            }
        };

        let Some(role) = role else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        let ts = obj
            .get("timestamp")
            .or_else(|| obj.get("created_at"))
            .and_then(|v| v.as_str())
            .map(|s| s.chars().take(19).collect::<String>())
            .unwrap_or_else(|| "Imported".into());

        messages.push(ChatMessage {
            id: format!("imp-{}", messages.len() + 1),
            role: role.to_string(),
            content: text,
            timestamp: ts,
            engine_label: Some(source.to_string()),
            routing_receipt: None,
            reasoning_content: None,
            handoffs: Vec::new(),
            sender_bot_id: None,
            generated_media: None,
            attached_image_paths: Vec::new(),
            reply_to: None,
        });
    }

    finalize_parsed_session(source, title, messages, fallback_title)
}

fn parse_json_or_markdown_session(source: &str, raw: &str, fallback_title: &str) -> ParsedSession {
    let trimmed = raw.trim();
    let mut title: Option<String> = None;
    let mut messages: Vec<ChatMessage> = Vec::new();

    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let Some(t) = val
            .get("title")
            .or_else(|| val.get("info").and_then(|i| i.get("title")))
            .and_then(|v| v.as_str())
        {
            if !t.trim().is_empty() {
                title = Some(t.trim().to_string());
            }
        }
        let arr = val
            .get("messages")
            .or_else(|| val.get("conversation"))
            .or_else(|| val.get("bubbles"))
            .and_then(|v| v.as_array())
            .or_else(|| val.as_array());

        if let Some(list) = arr {
            for item in list {
                let Some(obj) = item.as_object() else {
                    continue;
                };
                let role = obj
                    .get("role")
                    .or_else(|| obj.get("type"))
                    .or_else(|| obj.get("info").and_then(|i| i.get("role")))
                    .and_then(|v| v.as_str())
                    .and_then(normalize_role);
                let text = obj
                    .get("content")
                    .or_else(|| obj.get("text"))
                    .or_else(|| obj.get("parts"))
                    .map(extract_text_from_value)
                    .unwrap_or_default();
                if let Some(r) = role {
                    if !text.is_empty() {
                        messages.push(ChatMessage {
                            id: format!("imp-{}", messages.len() + 1),
                            role: r.to_string(),
                            content: text,
                            timestamp: "Imported".into(),
                            engine_label: Some(source.to_string()),
                            routing_receipt: None,
                            reasoning_content: None,
                            handoffs: Vec::new(),
                            sender_bot_id: None,
                            generated_media: None,
                            attached_image_paths: Vec::new(),
                            reply_to: None,
                        });
                    }
                }
            }
        }
    } else {
        // Simple markdown User / Assistant transcript parser.
        let mut current_role: Option<&'static str> = None;
        let mut buffer = Vec::new();
        for line in trimmed.lines() {
            let l = line.trim();
            let lower = l.to_ascii_lowercase();
            let switched = if lower.starts_with("user:")
                || lower.starts_with("**user**")
                || lower.starts_with("## user")
            {
                Some(("user", l.split_once(':').map(|x| x.1.trim()).unwrap_or("")))
            } else if lower.starts_with("assistant:")
                || lower.starts_with("**assistant**")
                || lower.starts_with("**cursor**")
                || lower.starts_with("## assistant")
                || lower.starts_with("## cursor")
            {
                Some((
                    "assistant",
                    l.split_once(':').map(|x| x.1.trim()).unwrap_or(""),
                ))
            } else {
                None
            };
            if let Some((next_role, rest)) = switched {
                if let Some(prev_role) = current_role {
                    let body = buffer.join("\n").trim().to_string();
                    if !body.is_empty() {
                        messages.push(ChatMessage {
                            id: format!("imp-{}", messages.len() + 1),
                            role: prev_role.to_string(),
                            content: body,
                            timestamp: "Imported".into(),
                            engine_label: Some(source.to_string()),
                            routing_receipt: None,
                            reasoning_content: None,
                            handoffs: Vec::new(),
                            sender_bot_id: None,
                            generated_media: None,
                            attached_image_paths: Vec::new(),
                            reply_to: None,
                        });
                    }
                }
                buffer.clear();
                current_role = Some(next_role);
                if !rest.is_empty() {
                    buffer.push(rest.to_string());
                }
            } else if current_role.is_some() {
                buffer.push(line.to_string());
            }
        }
        if let Some(prev_role) = current_role {
            let body = buffer.join("\n").trim().to_string();
            if !body.is_empty() {
                messages.push(ChatMessage {
                    id: format!("imp-{}", messages.len() + 1),
                    role: prev_role.to_string(),
                    content: body,
                    timestamp: "Imported".into(),
                    engine_label: Some(source.to_string()),
                    routing_receipt: None,
                    reasoning_content: None,
                    handoffs: Vec::new(),
                    sender_bot_id: None,
                    generated_media: None,
                    attached_image_paths: Vec::new(),
                    reply_to: None,
                });
            }
        }
    }

    finalize_parsed_session(source, title, messages, fallback_title)
}

fn finalize_parsed_session(
    source: &str,
    explicit_title: Option<String>,
    messages: Vec<ChatMessage>,
    fallback_title: &str,
) -> ParsedSession {
    let first_user = messages
        .iter()
        .find(|m| m.role == "user")
        .or_else(|| messages.first())
        .map(|m| m.content.as_str())
        .unwrap_or("");

    let substantive_antigravity_user = if source == "antigravity" {
        messages
            .iter()
            .rev()
            .find(|m| m.role == "user" && !is_subagent_or_handoff_boilerplate(&m.content))
            .map(|m| m.content.as_str())
    } else {
        None
    };

    let is_subagent = source == "antigravity"
        && substantive_antigravity_user.is_none()
        && messages
            .iter()
            .any(|m| m.role == "user" && is_subagent_or_handoff_boilerplate(&m.content));

    let title_candidate = if let Some(recent_substantive) = substantive_antigravity_user {
        recent_substantive
    } else if !first_user.is_empty() {
        first_user
    } else {
        fallback_title
    };

    let title = explicit_title
        .filter(|t| !t.trim().is_empty())
        .map(|t| truncate_single_line(&t, MAX_TITLE_CHARS))
        .unwrap_or_else(|| truncate_single_line(title_candidate, MAX_TITLE_CHARS));

    let last_msg = messages
        .last()
        .map(|m| m.content.as_str())
        .unwrap_or(first_user);
    let preview = truncate_single_line(last_msg, MAX_PREVIEW_CHARS);

    ParsedSession {
        title,
        preview,
        messages,
        is_subagent,
    }
}

pub fn parse_session_file(source: &str, path: &Path, max_bytes: u64) -> Option<ParsedSession> {
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Local session");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let raw = if ext == "jsonl" {
        read_tail_bounded_utf8(path, max_bytes)?
    } else {
        read_bounded_utf8(path, max_bytes)?
    };

    let parsed = if ext == "jsonl" {
        parse_jsonl_session(source, &raw, fallback_title)
    } else {
        parse_json_or_markdown_session(source, &raw, fallback_title)
    };
    if parsed.messages.is_empty() {
        None
    } else {
        Some(parsed)
    }
}

/// Scans `home_dir` for real local AI session transcripts with bounded fast I/O.
pub fn scan_local_sessions_in_home(home_dir: &Path) -> LocalSessionsResponse {
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let candidates = collect_candidates(home_dir);
    let mut ranked: Vec<(bool, u64, LocalSessionSummary)> = Vec::new();

    for cand in candidates.into_iter().take(MAX_SUMMARY_SESSIONS * 3) {
        let Some(parsed) = parse_session_file(cand.source, &cand.path, MAX_SCAN_BYTES) else {
            continue;
        };
        ranked.push((
            parsed.is_subagent,
            cand.mtime_secs,
            LocalSessionSummary {
                id: format!("{}:{}", cand.source, cand.path_hash),
                source: cand.source.to_string(),
                title: parsed.title,
                path_hash: cand.path_hash,
                message_count: parsed.messages.len(),
                updated_at: format_relative_age(cand.mtime_secs, now_secs),
                preview: parsed.preview,
                file_path: Some(cand.path.to_string_lossy().into_owned()),
            },
        ));
    }

    // Prioritize interactive main sessions ahead of subagent runs, keeping newest first in each tier.
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));
    let sessions: Vec<LocalSessionSummary> = ranked
        .into_iter()
        .take(MAX_SUMMARY_SESSIONS)
        .map(|(_, _, summary)| summary)
        .collect();

    LocalSessionsResponse {
        available: true,
        sessions,
    }
}

pub fn scan_local_sessions() -> LocalSessionsResponse {
    let home = crate::storage::home_dir();
    scan_local_sessions_in_home(&home)
}

/// Loads full message history from a discovered local session file on disk.
pub fn load_session_messages(session: &LocalSessionSummary) -> Result<ParsedSession, String> {
    let Some(path_str) = session.file_path.as_deref() else {
        return Err("Session file path is unavailable.".into());
    };
    let path = Path::new(path_str);
    parse_session_file(&session.source, path, MAX_IMPORT_BYTES)
        .ok_or_else(|| format!("Could not read messages from {}.", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_home(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "eigna-bots-sessions-test-{}-{}-{}",
            tag,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scans_claude_codex_antigravity_and_ignores_secret_files() {
        let home = unique_home("scan");

        // Claude Code session + a sensitive file that MUST be ignored
        let claude_dir = home.join(".claude/projects/-Users-demo-app");
        fs::create_dir_all(&claude_dir).unwrap();
        fs::write(
            claude_dir.join("session-1.jsonl"),
            concat!(
                r#"{"type":"summary","summary":"Fix checkout retries"}"#, "\n",
                r#"{"type":"user","message":{"role":"user","content":"Why are retries failing?"}}"#, "\n",
                r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Backoff delay was zero."}]}}"#, "\n"
            ),
        )
        .unwrap();
        fs::write(
            claude_dir.join("auth-token.jsonl"),
            r#"{"type":"user","message":{"role":"user","content":"SHOULD NOT BE SCANNED"}}"#,
        )
        .unwrap();

        // Codex session
        let codex_dir = home.join(".codex/sessions/2026/12/01");
        fs::create_dir_all(&codex_dir).unwrap();
        fs::write(
            codex_dir.join("rollout-abc.jsonl"),
            concat!(
                r#"{"type":"session_meta","payload":{"id":"codex-1"}}"#, "\n",
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"Audit webhook HMAC"}}"#, "\n",
                r#"{"type":"event_msg","payload":{"type":"agent_message","message":"Signature check verified."}}"#, "\n"
            ),
        )
        .unwrap();

        // Antigravity transcript
        let agy_dir = home.join(".gemini/antigravity-cli/brain/conv-42/.system_generated/logs");
        fs::create_dir_all(&agy_dir).unwrap();
        fs::write(
            agy_dir.join("transcript.jsonl"),
            concat!(
                r#"{"type":"USER_INPUT","content":"Build native GPUI text input"}"#, "\n",
                r#"{"type":"PLANNER_RESPONSE","response":"Implemented FocusHandle + key handling."}"#, "\n"
            ),
        )
        .unwrap();

        let resp = scan_local_sessions_in_home(&home);
        assert!(resp.available);
        assert_eq!(resp.sessions.len(), 3);

        let claude = resp
            .sessions
            .iter()
            .find(|s| s.source == "claude-code")
            .expect("claude session found");
        assert_eq!(claude.title, "Fix checkout retries");
        assert_eq!(claude.message_count, 2);

        let loaded = load_session_messages(claude).unwrap();
        assert_eq!(loaded.messages.len(), 2);
        assert_eq!(loaded.messages[0].role, "user");
        assert_eq!(loaded.messages[1].content, "Backoff delay was zero.");

        let agy = resp
            .sessions
            .iter()
            .find(|s| s.source == "antigravity")
            .expect("antigravity session found");
        assert_eq!(agy.message_count, 2);
        assert!(agy.title.contains("Build native GPUI text input"));

        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn tail_bounded_jsonl_reads_most_recent_messages_and_prioritizes_interactive_sessions() {
        let home = unique_home("tail");

        // 1. Large Antigravity transcript exceeding max_bytes with multibyte UTF-8 chars across boundary.
        let main_dir = home.join(".gemini/antigravity-cli/brain/main-conv/.system_generated/logs");
        fs::create_dir_all(&main_dir).unwrap();
        let main_file = main_dir.join("transcript.jsonl");
        let mut big = String::new();
        for idx in 0..80 {
            big.push_str(&format!(
                r#"{{"type":"USER_INPUT","content":"Old turn {idx} — español 🚀 padding {}"}}"#,
                "x".repeat(120)
            ));
            big.push('\n');
        }
        big.push_str(
            r#"{"type":"USER_INPUT","content":"<hc from=lead>Internal handoff preamble</hc>"}"#,
        );
        big.push('\n');
        big.push_str(
            r#"{"type":"USER_INPUT","content":"Import my latest email reader automation thread"}"#,
        );
        big.push('\n');
        big.push_str(
            r#"{"type":"PLANNER_RESPONSE","response":"Ready to configure Email reader Bot with tail import."}"#,
        );
        big.push('\n');
        fs::write(&main_file, &big).unwrap();

        // Reading only the last 1024 bytes MUST skip partial UTF-8/JSONL lines cleanly and keep recent tail.
        let parsed_tail = parse_session_file("antigravity", &main_file, 1024)
            .expect("tail parse succeeds cleanly");
        assert!(!parsed_tail.is_subagent);
        assert_eq!(
            parsed_tail.title,
            "Import my latest email reader automation thread"
        );
        assert!(parsed_tail
            .messages
            .last()
            .unwrap()
            .content
            .contains("Email reader Bot"));
        assert!(!parsed_tail
            .messages
            .iter()
            .any(|m| m.content.contains("Old turn 0")));

        // 2. Subagent-only transcript with boilerplate MUST be ranked AFTER the main interactive session.
        let sub_dir = home.join(".gemini/antigravity-cli/brain/sub-conv/.system_generated/logs");
        fs::create_dir_all(&sub_dir).unwrap();
        fs::write(
            sub_dir.join("transcript.jsonl"),
            concat!(
                r#"{"type":"USER_INPUT","content":"MISSION: You are Worker C19 running audit"}"#,
                "\n",
                r#"{"type":"PLANNER_RESPONSE","response":"I am compiling the audit receipt now."}"#,
                "\n"
            ),
        )
        .unwrap();

        let resp = scan_local_sessions_in_home(&home);
        assert_eq!(resp.sessions.len(), 2);
        assert_eq!(
            resp.sessions[0].title,
            "Import my latest email reader automation thread"
        );
        assert!(resp.sessions[1].title.starts_with("MISSION:"));

        let _ = fs::remove_dir_all(&home);
    }
}
