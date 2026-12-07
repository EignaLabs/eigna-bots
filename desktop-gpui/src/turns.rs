use crate::api::ChatMessage;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Request header advertising client capabilities to the Eigna Bots server.
pub const CAPABILITIES_HEADER: &str = "Eigna-Bots-Capabilities";

/// Query parameter name for WebSocket capability negotiation.
pub const CAPABILITIES_QUERY: &str = "capabilities";

/// Server may report already-taken computer steps.
pub const CAPABILITY_COMPUTER_STEP_TAKEN: &str = "computer-step-taken";

/// Server may report a conversation's active turn carried on without an open page (`kind: "turn"`).
pub const CAPABILITY_CONVERSATION_WORK_TURN: &str = "conversation-work-turn";

/// Capabilities advertised by this GPUI client on every API request.
pub const DEFAULT_CAPABILITIES: [&str; 2] = [
    CAPABILITY_COMPUTER_STEP_TAKEN,
    CAPABILITY_CONVERSATION_WORK_TURN,
];

/// Tool name used by Bots to send a workspace file into a conversation.
pub const SEND_FILE_TOOL: &str = "computer_send_file";

/// Maximum age for stashed first messages before automatic expiry (7 days).
pub const KEPT_FIRST_MESSAGE_MAX_AGE_MS: u64 = 7 * 24 * 60 * 60 * 1000;

const MAX_CAPABILITY_TOKENS: usize = 32;

/// Formats a list of capability tokens into the `Eigna-Bots-Capabilities` header value.
pub fn capabilities_header_value(tokens: &[&str]) -> String {
    tokens.join(" ")
}

/// Returns the default `Eigna-Bots-Capabilities` header value sent by this client.
pub fn default_capabilities_header_value() -> String {
    capabilities_header_value(&DEFAULT_CAPABILITIES)
}

fn is_valid_capability_token(token: &str) -> bool {
    let bytes = token.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes
        .iter()
        .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Parses a space-separated capability header or query value into deduplicated lowercase tokens.
pub fn parse_capabilities(value: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in value.split_whitespace().take(MAX_CAPABILITY_TOKENS) {
        let lower = raw.to_ascii_lowercase();
        if is_valid_capability_token(&lower) && seen.insert(lower.clone()) {
            out.push(lower);
        }
    }
    out
}

/// Returns whether a capability header or query value includes `token`.
pub fn has_capability(value: &str, token: &str) -> bool {
    let needle = token.to_ascii_lowercase();
    parse_capabilities(value).iter().any(|t| t == &needle)
}

/// Active work entry reported on a channel. `kind == "turn"` means the server is carrying
/// the user's turn on by itself across runs or reconnects.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChannelWork {
    pub kind: String,
    #[serde(default, rename = "runId", alias = "run_id")]
    pub run_id: Option<String>,
    #[serde(default, rename = "agentId", alias = "agent_id")]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

/// Whether a single work entry represents a server-carried user turn.
pub fn is_turn_work(entry: &ChannelWork) -> bool {
    entry.kind == "turn"
}

/// Whether the channel's active work includes a server-carried turn.
pub fn server_carries_turn(work: &[ChannelWork]) -> bool {
    work.iter().any(is_turn_work)
}

/// Whether the Bot has answered the user's latest message with words and no trailing tool step.
pub fn turn_answered(messages: &[ChatMessage]) -> bool {
    for message in messages.iter().rev() {
        match message.role.as_str() {
            "user" | "tool" => return false,
            "assistant" => return !message.content.trim().is_empty(),
            _ => continue,
        }
    }
    false
}

/// Whether the conversation's messages currently end on a tool step's answer.
pub fn ends_on_step(messages: &[ChatMessage]) -> bool {
    messages.last().map(|m| m.role == "tool").unwrap_or(false)
}

/// A new conversation's first message, stashed locally until the server acknowledges the run.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeptFirstMessage {
    pub text: String,
    #[serde(rename = "savedAt", alias = "saved_at")]
    pub saved_at: u64,
}

/// Crash-proof stash for first messages sent on newly created conversations.
#[derive(Debug, Default, Clone)]
pub struct KeptFirstMessageStore {
    entries: HashMap<String, KeptFirstMessage>,
    sending_here: HashSet<String>,
}

impl KeptFirstMessageStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stashes a new conversation's first message until the server confirms the run started.
    pub fn keep(&mut self, channel_id: &str, text: &str, now_ms: u64) {
        self.sending_here.insert(channel_id.to_string());
        if text.trim().is_empty() {
            return;
        }
        self.entries.insert(
            channel_id.to_string(),
            KeptFirstMessage {
                text: text.to_string(),
                saved_at: now_ms,
            },
        );
    }

    /// Drops the stashed copy once the server acknowledges the turn.
    pub fn forget(&mut self, channel_id: &str) {
        self.entries.remove(channel_id);
    }

    /// Clears the in-process sending set (used on restart or in tests simulating a fresh window).
    pub fn forget_sending_here(&mut self) {
        self.sending_here.clear();
    }

    /// Settles a previously stashed first message after reading the channel's thread.
    /// Returns `Some(text)` only if this window did not originate the send, the server did not
    /// receive it (`delivered == false`), and the entry is younger than 7 days.
    pub fn put_back(&mut self, channel_id: &str, delivered: bool, now_ms: u64) -> Option<String> {
        if self.sending_here.contains(channel_id) {
            return None;
        }
        let entry = self.entries.remove(channel_id)?;
        if delivered {
            return None;
        }
        if entry.text.trim().is_empty()
            || now_ms.saturating_sub(entry.saved_at) > KEPT_FIRST_MESSAGE_MAX_AGE_MS
        {
            return None;
        }
        Some(entry.text)
    }

    /// Persists stashed entries to a JSON file so closing the app before ack preserves drafts.
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string(&self.entries)
            .map_err(|err| format!("Failed to serialize kept first messages: {}", err))?;
        std::fs::write(path, json)
            .map_err(|err| format!("Failed to write kept first messages to {:?}: {}", path, err))
    }

    /// Loads stashed entries from a JSON file into a fresh store (`sending_here` empty).
    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path).map_err(|err| {
            format!(
                "Failed to read kept first messages from {:?}: {}",
                path, err
            )
        })?;
        let entries: HashMap<String, KeptFirstMessage> = serde_json::from_str(&raw)
            .map_err(|err| format!("Failed to parse kept first messages: {}", err))?;
        Ok(Self {
            entries,
            sending_here: HashSet::new(),
        })
    }
}

/// Sanitized link to a file sent by a Bot via `computer_send_file`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SentFileLink {
    pub name: String,
    pub url: String,
}

/// Validates and sanitizes a sent-file URL, stripping `javascript:`, `data:`, `file:`,
/// `vbscript:`, `blob:` URIs and never admitting `[blocked]` placeholders.
pub fn sanitize_sent_file_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("[blocked]") {
        return None;
    }
    // Strip ASCII control characters before checking URI scheme to defeat obfuscation.
    let scheme_check: String = lower
        .chars()
        .filter(|c| !c.is_ascii_control() && !c.is_whitespace())
        .collect();
    for forbidden in ["javascript:", "data:", "file:", "vbscript:", "blob:"] {
        if scheme_check.starts_with(forbidden) {
            return None;
        }
    }
    if scheme_check.starts_with("https://")
        || scheme_check.starts_with("http://")
        || (trimmed.starts_with('/') && !trimmed.starts_with("//"))
    {
        return Some(trimmed.to_string());
    }
    None
}

/// Extracts a sanitized `SentFileLink` from a `computer_send_file` tool result value.
pub fn parse_sent_file_result(value: &serde_json::Value) -> Option<SentFileLink> {
    let owned;
    let record = match value {
        serde_json::Value::String(raw) => {
            owned = serde_json::from_str::<serde_json::Value>(raw).ok()?;
            owned.as_object()?
        }
        serde_json::Value::Object(map) => map,
        _ => return None,
    };

    let candidate = record
        .get("file")
        .and_then(|v| v.as_object())
        .unwrap_or(record);

    let raw_name = candidate
        .get("name")
        .and_then(|v| v.as_str())
        .or_else(|| candidate.get("filename").and_then(|v| v.as_str()))?
        .trim();
    let clean_name = raw_name.replace("[blocked]", "").trim().to_string();
    if clean_name.is_empty() {
        return None;
    }

    let raw_url = candidate.get("url").and_then(|v| v.as_str())?;
    let url = sanitize_sent_file_url(raw_url)?;
    Some(SentFileLink {
        name: clean_name,
        url,
    })
}

/// Parses a `computer_send_file` JSON payload string into a sanitized `SentFileLink`.
pub fn parse_sent_file_json(raw: &str) -> Option<SentFileLink> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    parse_sent_file_result(&value)
}

/// Sanitizes markdown text so unsafe link URIs (`javascript:`, `data:`, `file:`) are unwrapped
/// to their plain label and `[blocked]` markers are never shown to the user.
pub fn sanitize_markdown_links(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(open_bracket) = rest.find('[') {
        out.push_str(&rest[..open_bracket]);
        let after_open = &rest[open_bracket + 1..];
        let Some(close_bracket) = after_open.find("](") else {
            out.push('[');
            rest = after_open;
            continue;
        };
        let label = &after_open[..close_bracket];
        let after_mid = &after_open[close_bracket + 2..];
        let Some(close_paren) = after_mid.find(')') else {
            out.push('[');
            rest = after_open;
            continue;
        };
        let url = &after_mid[..close_paren];
        if let Some(safe_url) = sanitize_sent_file_url(url) {
            out.push('[');
            out.push_str(&label.replace("[blocked]", ""));
            out.push_str("](");
            out.push_str(&safe_url);
            out.push(')');
        } else {
            out.push_str(label.replace("[blocked]", "").trim());
        }
        rest = &after_mid[close_paren + 1..];
    }
    out.push_str(rest);
    out.replace("[blocked]", "").replace("[BLOCKED]", "")
}

/// Extracts all safe file attachment links from a message body (both markdown links
/// `[filename](url)` and raw `computer_send_file` JSON payloads), skipping unsafe URIs
/// and `[blocked]` markers.
pub fn extract_sent_files(input: &str) -> Vec<SentFileLink> {
    let mut files = Vec::new();
    let mut seen_urls = HashSet::new();

    if let Some(json_link) = parse_sent_file_json(input) {
        if seen_urls.insert(json_link.url.clone()) {
            files.push(json_link);
        }
    }

    let mut rest = input;
    while let Some(open_bracket) = rest.find('[') {
        let after_open = &rest[open_bracket + 1..];
        let Some(close_bracket) = after_open.find("](") else {
            rest = after_open;
            continue;
        };
        let raw_label = &after_open[..close_bracket];
        let after_mid = &after_open[close_bracket + 2..];
        let Some(close_paren) = after_mid.find(')') else {
            rest = after_open;
            continue;
        };
        let raw_url = &after_mid[..close_paren];
        let clean_label = raw_label
            .replace("[blocked]", "")
            .replace("[BLOCKED]", "")
            .trim()
            .to_string();
        if !clean_label.is_empty() {
            if let Some(safe_url) = sanitize_sent_file_url(raw_url) {
                if seen_urls.insert(safe_url.clone()) {
                    files.push(SentFileLink {
                        name: clean_label,
                        url: safe_url,
                    });
                }
            }
        }
        rest = &after_mid[close_paren + 1..];
    }

    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_and_parses_eigna_bots_capabilities_header() {
        let value = default_capabilities_header_value();
        assert_eq!(value, "computer-step-taken conversation-work-turn");
        assert!(has_capability(&value, CAPABILITY_COMPUTER_STEP_TAKEN));
        assert!(has_capability(&value, CAPABILITY_CONVERSATION_WORK_TURN));
        assert!(!has_capability(&value, "unknown-cap"));

        let parsed = parse_capabilities(
            "  Computer-Step-Taken  bad!token  computer-step-taken  conversation-work-turn ",
        );
        assert_eq!(
            parsed,
            vec![
                "computer-step-taken".to_string(),
                "conversation-work-turn".to_string()
            ]
        );
    }

    #[test]
    fn detects_server_carried_turn_and_turn_completion() {
        let work_json = r#"[
            {"kind": "routine", "runId": "run-1"},
            {"kind": "turn", "runId": "run-2", "agentId": "cw-support", "label": "Working"}
        ]"#;
        let work: Vec<ChannelWork> = serde_json::from_str(work_json).unwrap();
        assert_eq!(work.len(), 2);
        assert!(!is_turn_work(&work[0]));
        assert!(is_turn_work(&work[1]));
        assert!(server_carries_turn(&work));
        assert!(!server_carries_turn(&work[..1]));

        let pending_tool = vec![
            ChatMessage {
                id: "1".into(),
                role: "user".into(),
                content: "Check status".into(),
                timestamp: "1m".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
            ChatMessage {
                id: "2".into(),
                role: "tool".into(),
                content: "ok".into(),
                timestamp: "1m".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        ];
        assert!(ends_on_step(&pending_tool));
        assert!(!turn_answered(&pending_tool));

        let mut answered = pending_tool;
        answered.push(ChatMessage {
            id: "3".into(),
            role: "assistant".into(),
            content: "All systems healthy.".into(),
            timestamp: "now".into(),
            engine_label: None,
            routing_receipt: None,
            reasoning_content: None,
            handoffs: Vec::new(),
            sender_bot_id: None,
            generated_media: None,
            attached_image_paths: Vec::new(),
            reply_to: None,
        });
        assert!(!ends_on_step(&answered));
        assert!(turn_answered(&answered));
    }

    #[test]
    fn kept_first_message_stashes_restores_and_expires() {
        let mut store = KeptFirstMessageStore::new();
        let t0 = 1_700_000_000_000u64;
        store.keep("chan-1", "Draft Q4 refund policy", t0);

        // Same window that initiated send never restores it back into the composer.
        assert_eq!(store.put_back("chan-1", false, t0 + 1000), None);

        // Simulate crash + reopen on a temp file.
        let tmp =
            std::env::temp_dir().join(format!("eigna-kept-first-msg-{}.json", std::process::id()));
        store.save_to_path(&tmp).unwrap();
        let mut reopened = KeptFirstMessageStore::load_from_path(&tmp).unwrap();
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(
            reopened.put_back("chan-1", false, t0 + 5_000),
            Some("Draft Q4 refund policy".to_string())
        );
        // Consumed once restored.
        assert_eq!(reopened.put_back("chan-1", false, t0 + 6_000), None);

        // Delivered messages are dropped instead of put back.
        reopened.keep("chan-2", "Already delivered", t0);
        reopened.forget_sending_here();
        assert_eq!(reopened.put_back("chan-2", true, t0 + 1_000), None);

        // Expired entries (> 7 days) are dropped.
        reopened.keep("chan-3", "Old draft", t0);
        reopened.forget_sending_here();
        assert_eq!(
            reopened.put_back("chan-3", false, t0 + KEPT_FIRST_MESSAGE_MAX_AGE_MS + 1),
            None
        );

        // Acked messages are forgotten immediately.
        reopened.keep("chan-4", "Acked message", t0);
        reopened.forget("chan-4");
        reopened.forget_sending_here();
        assert_eq!(reopened.put_back("chan-4", false, t0 + 500), None);
    }

    #[test]
    fn parses_sent_file_links_and_strips_unsafe_uris_and_blocked_markers() {
        let nested =
            r#"{"file":{"name":"august-report.pdf","url":"https://files.eigna.ai/r/123"}}"#;
        let parsed = parse_sent_file_json(nested).unwrap();
        assert_eq!(parsed.name, "august-report.pdf");
        assert_eq!(parsed.url, "https://files.eigna.ai/r/123");

        let relative = r#"{"filename":"summary.csv","url":"/api/files/summary.csv"}"#;
        let parsed_rel = parse_sent_file_json(relative).unwrap();
        assert_eq!(parsed_rel.name, "summary.csv");
        assert_eq!(parsed_rel.url, "/api/files/summary.csv");

        // Unsafe URI schemes and [blocked] placeholders are rejected.
        assert!(parse_sent_file_json(r#"{"name":"x.html","url":"javascript:alert(1)"}"#).is_none());
        assert!(
            parse_sent_file_json(r#"{"name":"x.png","url":"data:text/html,<script>"}"#).is_none()
        );
        assert!(parse_sent_file_json(r#"{"name":"etc","url":"file:///etc/passwd"}"#).is_none());
        assert!(parse_sent_file_json(r#"{"name":"x","url":"[blocked]"}"#).is_none());
        assert!(parse_sent_file_json(r#"{"name":"x","url":"//evil.example/a"}"#).is_none());

        let md = "See [Report](https://files.eigna.ai/a.pdf), [Bad](javascript:alert(1)), [Local](file:///tmp/a), [Data](data:text/plain,hi) [blocked]";
        let clean = sanitize_markdown_links(md);
        assert!(clean.contains("[Report](https://files.eigna.ai/a.pdf)"));
        assert!(!clean.contains("javascript:"));
        assert!(!clean.contains("file:///"));
        assert!(!clean.contains("data:"));
        assert!(!clean.contains("[blocked]"));
        assert!(clean.contains("Bad"));
        assert!(clean.contains("Local"));
        assert!(clean.contains("Data"));
    }

    #[test]
    fn extracts_only_safe_sent_files_from_markdown_and_json() {
        let md = "Attached [refund-policy-2026.pdf](https://files.eigna.ai/docs/refund-policy-2026.pdf) and [Bad](javascript:alert(1)) and [summary.csv](/api/files/summary.csv) [blocked].";
        let files = extract_sent_files(md);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].name, "refund-policy-2026.pdf");
        assert_eq!(
            files[0].url,
            "https://files.eigna.ai/docs/refund-policy-2026.pdf"
        );
        assert_eq!(files[1].name, "summary.csv");
        assert_eq!(files[1].url, "/api/files/summary.csv");

        let json_msg =
            r#"{"file":{"name":"invoice.pdf","url":"https://files.eigna.ai/invoice.pdf"}}"#;
        let json_files = extract_sent_files(json_msg);
        assert_eq!(json_files.len(), 1);
        assert_eq!(json_files[0].name, "invoice.pdf");
    }
}
