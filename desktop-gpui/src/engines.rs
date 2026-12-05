use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Supported AI engine kinds across Eigna Private Models, local subscriptions, and API providers.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum EngineKind {
    #[serde(rename = "eigna")]
    Eigna,
    #[serde(rename = "openai")]
    OpenAi,
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "google-gemini")]
    GoogleGemini,
    #[serde(rename = "openrouter")]
    OpenRouter,
    #[serde(rename = "claude-code")]
    ClaudeCode,
    #[serde(rename = "codex")]
    Codex,
    #[serde(rename = "antigravity")]
    Antigravity,
    #[serde(rename = "gemini-cli")]
    GeminiCli,
    #[serde(rename = "opencode")]
    OpenCode,
    #[serde(rename = "cursor")]
    Cursor,
    #[serde(rename = "privatemode")]
    Privatemode,
    #[serde(rename = "ollama")]
    Ollama,
    #[serde(rename = "lmstudio")]
    LmStudio,
    #[serde(rename = "openai-compatible")]
    OpenAiCompatible,
    #[serde(rename = "custom")]
    Custom,
}

impl EngineKind {
    /// OpenBot / OpenClaw 1-step provider picker order (logo tiles, zero manual model/name fields).
    pub const CONNECT_PROVIDERS: [EngineKind; 8] = [
        EngineKind::Eigna,
        EngineKind::OpenAi,
        EngineKind::Anthropic,
        EngineKind::GoogleGemini,
        EngineKind::OpenRouter,
        EngineKind::Ollama,
        EngineKind::LmStudio,
        EngineKind::OpenAiCompatible,
    ];

    pub const API_PROVIDERS: [EngineKind; 9] = [
        EngineKind::OpenAi,
        EngineKind::Anthropic,
        EngineKind::GoogleGemini,
        EngineKind::OpenRouter,
        EngineKind::Ollama,
        EngineKind::LmStudio,
        EngineKind::Privatemode,
        EngineKind::Eigna,
        EngineKind::OpenAiCompatible,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Eigna => "Eigna",
            Self::OpenAi => "OpenAI",
            Self::Anthropic => "Anthropic",
            Self::GoogleGemini => "Google Gemini",
            Self::OpenRouter => "OpenRouter",
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Antigravity => "AGY (Antigravity)",
            Self::GeminiCli => "Gemini CLI",
            Self::OpenCode => "OpenCode",
            Self::Cursor => "Cursor",
            Self::Privatemode => "Privatemode",
            Self::Ollama => "Ollama",
            Self::LmStudio => "LM Studio",
            Self::OpenAiCompatible => "Custom OpenAI-compatible",
            Self::Custom => "Custom harness",
        }
    }

    pub fn default_endpoint(self) -> Option<&'static str> {
        match self {
            Self::Eigna => Some("https://api.eigna.ai/v1"),
            Self::OpenAi => Some("https://api.openai.com/v1"),
            Self::Anthropic => Some("https://api.anthropic.com/v1"),
            Self::GoogleGemini => Some("https://generativelanguage.googleapis.com/v1beta"),
            Self::OpenRouter => Some("https://openrouter.ai/api/v1"),
            Self::Privatemode => Some("https://api.privatemode.ai/v1"),
            Self::Ollama => Some("http://127.0.0.1:11434/v1"),
            Self::LmStudio => Some("http://127.0.0.1:1234/v1"),
            Self::OpenAiCompatible | Self::Custom => Some(""),
            Self::ClaudeCode
            | Self::Codex
            | Self::Antigravity
            | Self::GeminiCli
            | Self::OpenCode
            | Self::Cursor => None,
        }
    }

    /// Returns true ONLY for providers where the user may configure a custom Base URL:
    /// Ollama, LM Studio, and Custom OpenAI-compatible endpoints.
    pub fn needs_base_url_input(self) -> bool {
        matches!(
            self,
            Self::Ollama | Self::LmStudio | Self::OpenAiCompatible | Self::Custom
        )
    }

    pub fn base_url_placeholder(self) -> &'static str {
        match self {
            Self::Ollama => "http://127.0.0.1:11434/v1",
            Self::LmStudio => "http://127.0.0.1:1234/v1",
            _ => "https://api.example.com/v1",
        }
    }

    pub fn api_key_placeholder(self) -> &'static str {
        match self {
            Self::Eigna => "Paste Eigna API key",
            Self::OpenAi => "Paste API key",
            Self::Anthropic => "Paste API key",
            Self::GoogleGemini => "Paste API key",
            Self::OpenRouter => "Paste API key",
            Self::Ollama | Self::LmStudio | Self::OpenAiCompatible | Self::Custom => {
                "API key (optional)"
            }
            _ => "Paste API key",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Eigna => "eigna-base",
            Self::OpenAi => "gpt-4.1-mini",
            Self::Anthropic => "claude-sonnet-4-20250514",
            Self::GoogleGemini => "gemini-2.5-flash",
            Self::OpenRouter => "anthropic/claude-sonnet-4",
            Self::Privatemode => "privatemode-latest",
            Self::Ollama => "llama3.2",
            Self::LmStudio => "local-model",
            Self::OpenAiCompatible | Self::Custom => "default",
            Self::ClaudeCode
            | Self::Codex
            | Self::Antigravity
            | Self::GeminiCli
            | Self::OpenCode
            | Self::Cursor => "",
        }
    }

    /// Safe offline fallback model list used ONLY if a provider's live model-discovery endpoint
    /// cannot be reached while connecting.
    pub fn fallback_discovered_models(self) -> Vec<String> {
        let list: &[&str] = match self {
            Self::Eigna => &["eigna-base"],
            Self::OpenAi => &["gpt-4.1", "gpt-4.1-mini", "gpt-4o", "o4-mini"],
            Self::Anthropic => &[
                "claude-sonnet-4-20250514",
                "claude-3-7-sonnet-latest",
                "claude-3-5-haiku-latest",
            ],
            Self::GoogleGemini => &["gemini-2.5-pro", "gemini-2.5-flash", "gemini-2.0-flash"],
            Self::OpenRouter => &[
                "anthropic/claude-sonnet-4",
                "openai/gpt-4.1",
                "google/gemini-2.5-pro",
                "openai/o4-mini",
            ],
            Self::Ollama => &["llama3.2", "qwen2.5-coder", "deepseek-r1"],
            Self::LmStudio => &["local-model"],
            Self::Privatemode => &["privatemode-latest"],
            Self::OpenAiCompatible | Self::Custom => &["default"],
            Self::ClaudeCode => &[
                "opus",
                "sonnet",
                "haiku",
                "claude-opus-4-6",
                "claude-sonnet-4-6",
                "claude-haiku-4-5",
            ],
            Self::Codex => &[
                "gpt-6.2-sol",
                "gpt-6.2-astra",
                "gpt-6.1-sol",
                "gpt-6.1-terra",
                "gpt-5.4",
            ],
            Self::Antigravity => &[
                "gemini-4-neon-medium",
                "gemini-4-neon-high",
                "gemini-4-carbon-medium",
                "gemini-4-hydrogen-medium",
                "claude-opus-5-5-high",
                "claude-sonnet-5-5-medium",
            ],
            Self::GeminiCli => &[
                "gemini-2.5-pro",
                "gemini-2.5-flash",
                "gemini-2.5-flash-lite",
            ],
            Self::OpenCode => &[
                "opencode/claude-opus-5",
                "opencode/claude-sonnet-5",
                "opencode/gpt-5.4",
                "opencode/deepseek-v4-pro",
                "opencode/gemini-3.1-pro",
            ],
            Self::Cursor => &["auto", "sonnet-4", "sonnet-4-thinking", "gpt-5", "opus-4"],
        };
        list.iter().map(|s| (*s).to_string()).collect()
    }

    /// Interactive local CLI sign-in / OAuth command for supported local coding harnesses.
    pub fn cli_login_command(self) -> Option<(&'static str, &'static [&'static str])> {
        match self {
            Self::ClaudeCode => Some(("claude", &["login"])),
            Self::Codex => Some(("codex", &["login"])),
            Self::GeminiCli => Some(("gemini", &[])),
            Self::Antigravity => Some(("agy", &["login"])),
            Self::OpenCode => Some(("opencode", &["auth", "login"])),
            Self::Cursor => Some(("cursor-agent", &["login"])),
            _ => None,
        }
    }

    pub fn requires_api_key(self) -> bool {
        matches!(
            self,
            Self::Eigna
                | Self::OpenAi
                | Self::Anthropic
                | Self::GoogleGemini
                | Self::OpenRouter
                | Self::Privatemode
        )
    }

    pub fn is_local_cli(self) -> bool {
        matches!(
            self,
            Self::ClaudeCode
                | Self::Codex
                | Self::Antigravity
                | Self::GeminiCli
                | Self::OpenCode
                | Self::Cursor
        )
    }
}

/// Authentication mode for a connected engine account.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum AuthMode {
    #[serde(rename = "api_key")]
    ApiKey,
    #[serde(rename = "local_subscription")]
    LocalSubscription,
}

/// Connected engine account summary returned by `/api/engines/accounts` and persisted in `state.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EngineAccount {
    pub id: String,
    pub kind: EngineKind,
    pub label: String,
    #[serde(default)]
    pub auth_mode: Option<AuthMode>,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub discovered_models: Vec<String>,
    #[serde(default)]
    pub has_secret: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl EngineAccount {
    /// Returns deduplicated discovered models for this account, ensuring any explicitly selected
    /// default `model_id` is included without forcing users to type model IDs manually.
    pub fn available_models(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for model in &self.discovered_models {
            let clean = model.trim();
            if !clean.is_empty() && !out.iter().any(|existing| existing == clean) {
                out.push(clean.to_string());
            }
        }
        if let Some(primary) = self
            .model_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !out.iter().any(|existing| existing == primary) {
                out.insert(0, primary.to_string());
            }
        }
        out
    }
}

/// Local CLI or local HTTP engine detected locally or by `GET /api/engines/local/detect`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedLocalEngine {
    pub id: String,
    pub kind: EngineKind,
    pub name: String,
    pub command: String,
    pub installed: bool,
    #[serde(default)]
    pub version: Option<String>,
    pub transport: String,
    #[serde(default)]
    pub default_endpoint: Option<String>,
    pub suggested_label: String,
    #[serde(default)]
    pub discovered_models: Vec<String>,
    #[serde(default)]
    pub resolved_path: Option<String>,
}

/// Per-Bot reasoning effort level sent to `/v1/chat/completions` (`reasoning_effort`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    None,
    Low,
    #[default]
    Medium,
    High,
}

impl ReasoningEffort {
    pub const ALL: [ReasoningEffort; 4] = [Self::None, Self::Low, Self::Medium, Self::High];

    pub fn wire_value(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Off",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }
}

/// Per-Bot engine binding returned by `/api/engines/accounts` and `/api/engines/bindings/:agentId`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentEngineBinding {
    pub agent_id: String,
    #[serde(default)]
    pub engine_account_id: Option<String>,
    #[serde(default)]
    pub model_override: Option<String>,
    #[serde(default)]
    pub reasoning_effort: ReasoningEffort,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalEnginesDetectResponse {
    pub engines: Vec<DetectedLocalEngine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EngineAccountsResponse {
    #[serde(default)]
    pub catalog: Vec<serde_json::Value>,
    pub accounts: Vec<EngineAccount>,
    pub bindings: Vec<AgentEngineBinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CreateEngineAccountPayload {
    pub kind: EngineKind,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_mode: Option<AuthMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CreateEngineAccountResponse {
    pub account: EngineAccount,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeleteEngineAccountResponse {
    pub deleted: bool,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetCoworkerEnginePayload {
    pub engine_account_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_override: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SetCoworkerEngineResponse {
    pub binding: AgentEngineBinding,
}

pub fn parse_local_engines_response(
    raw: &str,
) -> Result<Vec<DetectedLocalEngine>, serde_json::Error> {
    let parsed: LocalEnginesDetectResponse = serde_json::from_str(raw)?;
    Ok(parsed.engines)
}

pub fn parse_engine_accounts_response(
    raw: &str,
) -> Result<EngineAccountsResponse, serde_json::Error> {
    serde_json::from_str(raw)
}

pub fn parse_create_engine_account_response(raw: &str) -> Result<EngineAccount, serde_json::Error> {
    let parsed: CreateEngineAccountResponse = serde_json::from_str(raw)?;
    Ok(parsed.account)
}

pub fn parse_set_coworker_engine_response(
    raw: &str,
) -> Result<AgentEngineBinding, serde_json::Error> {
    let parsed: SetCoworkerEngineResponse = serde_json::from_str(raw)?;
    Ok(parsed.binding)
}

/// Result of automatic provider model discovery (`discover_provider_models`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDiscoveryOutcome {
    pub models: Vec<String>,
    pub from_live_endpoint: bool,
    pub detail: String,
}

/// Builds the canonical model-listing URL for a given provider and optional custom base URL.
pub fn provider_models_url(kind: EngineKind, endpoint: Option<&str>) -> String {
    let raw = endpoint
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| kind.default_endpoint())
        .unwrap_or("https://api.openai.com/v1");
    let clean = raw.trim_end_matches('/');
    if clean.ends_with("/models") {
        return clean.to_string();
    }
    match kind {
        EngineKind::GoogleGemini => {
            if clean.ends_with("/v1beta") || clean.ends_with("/v1") {
                format!("{clean}/models")
            } else {
                format!("{clean}/v1beta/models")
            }
        }
        EngineKind::Anthropic => {
            if clean.ends_with("/v1") {
                format!("{clean}/models")
            } else {
                format!("{clean}/v1/models")
            }
        }
        _ => {
            if clean.ends_with("/v1") || clean.ends_with("/api/v1") {
                format!("{clean}/models")
            } else {
                format!("{clean}/v1/models")
            }
        }
    }
}

fn ollama_tags_url(endpoint: Option<&str>) -> String {
    let raw = endpoint
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("http://127.0.0.1:11434/v1");
    let clean = raw.trim_end_matches('/');
    let root = clean.strip_suffix("/v1").unwrap_or(clean);
    format!("{root}/api/tags")
}

fn is_openai_non_chat_model(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    lower.starts_with("text-embedding")
        || lower.starts_with("embedding")
        || lower.starts_with("whisper")
        || lower.starts_with("tts-")
        || lower.starts_with("dall-e")
        || lower.starts_with("gpt-image")
        || lower.starts_with("omni-moderation")
        || lower.starts_with("text-moderation")
        || lower.starts_with("babbage")
        || lower.starts_with("davinci")
        || lower.starts_with("sora")
        || lower.contains("realtime")
        || lower.contains("transcribe")
        || lower.contains("audio-preview")
}

/// Parses a provider's model listing JSON response into a deduplicated, ordered list of model IDs.
pub fn parse_provider_models_response(kind: EngineKind, raw: &str) -> Result<Vec<String>, String> {
    let val: serde_json::Value = serde_json::from_str(raw)
        .map_err(|err| format!("Invalid model catalog JSON from {}: {err}", kind.label()))?;

    let mut ids: Vec<String> = Vec::new();
    let mut push_unique = |candidate: &str| {
        let clean = candidate.trim();
        if !clean.is_empty() && !ids.iter().any(|existing| existing == clean) {
            ids.push(clean.to_string());
        }
    };

    match kind {
        EngineKind::GoogleGemini => {
            let list = val
                .get("models")
                .and_then(|v| v.as_array())
                .ok_or_else(|| "Unexpected Google Gemini /v1beta/models response.".to_string())?;
            for item in list {
                let supports_generate = item
                    .get("supportedGenerationMethods")
                    .and_then(|v| v.as_array())
                    .map(|methods| {
                        methods
                            .iter()
                            .any(|m| m.as_str() == Some("generateContent"))
                    })
                    .unwrap_or(true);
                if !supports_generate {
                    continue;
                }
                if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                    let stripped = name.trim().trim_start_matches("models/");
                    if !stripped.to_ascii_lowercase().contains("embedding")
                        && !stripped.to_ascii_lowercase().contains("aqa")
                    {
                        push_unique(stripped);
                    }
                }
            }
        }
        _ => {
            if let Some(arr) = val.get("data").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(id) = item
                        .get("id")
                        .or_else(|| item.get("name"))
                        .and_then(|v| v.as_str())
                    {
                        push_unique(id);
                    }
                }
            } else if let Some(arr) = val.get("models").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(id) = item
                        .get("name")
                        .or_else(|| item.get("model"))
                        .or_else(|| item.get("id"))
                        .and_then(|v| v.as_str())
                    {
                        push_unique(id);
                    }
                }
            } else if let Some(arr) = val.as_array() {
                for item in arr {
                    if let Some(id) = item
                        .as_str()
                        .or_else(|| item.get("id").and_then(|v| v.as_str()))
                        .or_else(|| item.get("name").and_then(|v| v.as_str()))
                    {
                        push_unique(id);
                    }
                }
            } else {
                return Err(format!(
                    "Unexpected models response format from {}.",
                    kind.label()
                ));
            }
        }
    }

    if kind == EngineKind::OpenAi {
        let chat_only: Vec<String> = ids
            .iter()
            .filter(|id| !is_openai_non_chat_model(id))
            .cloned()
            .collect();
        if !chat_only.is_empty() {
            ids = chat_only;
        }
    }

    // Keep dropdown fast and scannable while preserving full provider diversity.
    ids.truncate(80);
    Ok(ids)
}

fn push_unique_model(out: &mut Vec<String>, candidate: &str) {
    let clean = candidate.trim();
    if !clean.is_empty() && !out.iter().any(|existing| existing == clean) {
        out.push(clean.to_string());
    }
}

fn is_valid_cli_model_token(token: &str) -> bool {
    !token.is_empty()
        && !token.contains(' ')
        && !token.ends_with("...")
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':'))
}

/// Parses stdout from `agy models` (skipping status lines like `Fetching available models...`
/// and extracting `<id>` from `<id>\t<Display Name>` rows).
pub fn parse_agy_models_output(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Fetching")
            || trimmed.starts_with("Available")
            || trimmed.starts_with("Error")
        {
            continue;
        }
        let id = trimmed
            .split('\t')
            .next()
            .map(str::trim)
            .unwrap_or_default();
        if is_valid_cli_model_token(id) && (id.contains('-') || id.contains('/')) {
            push_unique_model(&mut out, id);
        }
    }
    out.truncate(80);
    out
}

/// Parses stdout from `opencode models` (one `<provider>/<model>` ID per line).
pub fn parse_opencode_models_output(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let clean = crate::executor::strip_ansi_codes(line);
        let token = clean.split_whitespace().next().unwrap_or_default();
        if token.contains('/') && is_valid_cli_model_token(token) {
            push_unique_model(&mut out, token);
        }
    }
    out.truncate(80);
    out
}

/// Parses `~/.codex/models_cache.json` (`models[].slug`), preferring entries whose `visibility`
/// is `"list"` (or unspecified).
pub fn parse_codex_models_cache_json(raw: &str) -> Vec<String> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let Some(list) = val.get("models").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut listed = Vec::new();
    let mut all = Vec::new();
    for item in list {
        let Some(slug) = item
            .get("slug")
            .or_else(|| item.get("id"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| is_valid_cli_model_token(s))
        else {
            continue;
        };
        push_unique_model(&mut all, slug);
        let vis = item.get("visibility").and_then(|v| v.as_str());
        if vis.is_none() || vis == Some("list") {
            push_unique_model(&mut listed, slug);
        }
    }
    let mut chosen = if listed.is_empty() { all } else { listed };
    chosen.truncate(80);
    chosen
}

/// Extracts the top-level `model = "..."` setting from `~/.codex/config.toml`.
pub fn parse_codex_config_toml_model(raw: &str) -> Option<String> {
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("model") {
            let rest = rest.trim_start();
            if let Some(val_part) = rest.strip_prefix('=') {
                let cleaned = val_part
                    .split('#')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .trim();
                if is_valid_cli_model_token(cleaned) {
                    return Some(cleaned.to_string());
                }
            }
        }
    }
    None
}

/// Extracts a configured `"model": "..."` string from local CLI JSON settings
/// (such as `~/.claude/settings.json` or `~/.gemini/settings.json`).
pub fn parse_json_configured_model(raw: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let candidate = val
        .get("model")
        .and_then(|v| {
            v.as_str()
                .or_else(|| v.get("name").and_then(|n| n.as_str()))
        })?
        .trim();
    if is_valid_cli_model_token(candidate) {
        Some(candidate.to_string())
    } else {
        None
    }
}

fn probe_cli_stdout(
    binary: &Path,
    args: &[&str],
    enriched_path: &str,
    timeout: Duration,
) -> Option<String> {
    let mut child = Command::new(binary)
        .args(args)
        .env("PATH", enriched_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;

    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return None,
        }
    }

    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Discovers real selectable models for a local CLI harness via its non-interactive model command
/// or local config files, always falling back safely to curated defaults.
pub fn discover_local_cli_models(
    kind: EngineKind,
    resolved_binary: Option<&Path>,
    enriched_path: &str,
    home: &Path,
) -> ModelDiscoveryOutcome {
    let fallback = |reason: String| -> ModelDiscoveryOutcome {
        let models = kind.fallback_discovered_models();
        let count = models.len();
        ModelDiscoveryOutcome {
            models,
            from_live_endpoint: false,
            detail: format!("{reason} ({count} selectable models)"),
        }
    };

    match kind {
        EngineKind::Antigravity => {
            if let Some(bin) = resolved_binary {
                if let Some(stdout) =
                    probe_cli_stdout(bin, &["models"], enriched_path, Duration::from_secs(4))
                {
                    let models = parse_agy_models_output(&stdout);
                    if !models.is_empty() {
                        let count = models.len();
                        return ModelDiscoveryOutcome {
                            models,
                            from_live_endpoint: true,
                            detail: format!("Discovered {count} AGY models"),
                        };
                    }
                }
            }
            fallback("Using default AGY models".into())
        }
        EngineKind::OpenCode => {
            if let Some(bin) = resolved_binary {
                if let Some(stdout) =
                    probe_cli_stdout(bin, &["models"], enriched_path, Duration::from_secs(4))
                {
                    let models = parse_opencode_models_output(&stdout);
                    if !models.is_empty() {
                        let count = models.len();
                        return ModelDiscoveryOutcome {
                            models,
                            from_live_endpoint: true,
                            detail: format!("Discovered {count} OpenCode models"),
                        };
                    }
                }
            }
            fallback("Using default OpenCode models".into())
        }
        EngineKind::Codex => {
            let mut models = Vec::new();
            if let Ok(cfg) = fs::read_to_string(home.join(".codex/config.toml")) {
                if let Some(configured) = parse_codex_config_toml_model(&cfg) {
                    push_unique_model(&mut models, &configured);
                }
            }
            if let Ok(cache) = fs::read_to_string(home.join(".codex/models_cache.json")) {
                for slug in parse_codex_models_cache_json(&cache) {
                    push_unique_model(&mut models, &slug);
                }
            }
            if !models.is_empty() {
                models.truncate(80);
                let count = models.len();
                return ModelDiscoveryOutcome {
                    models,
                    from_live_endpoint: true,
                    detail: format!("Discovered {count} local Codex models"),
                };
            }
            fallback("Using default Codex models".into())
        }
        EngineKind::ClaudeCode => {
            let mut models = Vec::new();
            let mut from_config = false;
            if let Ok(cfg) = fs::read_to_string(home.join(".claude/settings.json")) {
                if let Some(configured) = parse_json_configured_model(&cfg) {
                    push_unique_model(&mut models, &configured);
                    from_config = true;
                }
            }
            for m in kind.fallback_discovered_models() {
                push_unique_model(&mut models, &m);
            }
            let count = models.len();
            ModelDiscoveryOutcome {
                models,
                from_live_endpoint: from_config,
                detail: format!("{count} Claude Code models ready"),
            }
        }
        EngineKind::GeminiCli => {
            let mut models = Vec::new();
            let mut from_config = false;
            if let Ok(cfg) = fs::read_to_string(home.join(".gemini/settings.json")) {
                if let Some(configured) = parse_json_configured_model(&cfg) {
                    push_unique_model(&mut models, &configured);
                    from_config = true;
                }
            }
            for m in kind.fallback_discovered_models() {
                push_unique_model(&mut models, &m);
            }
            let count = models.len();
            ModelDiscoveryOutcome {
                models,
                from_live_endpoint: from_config,
                detail: format!("{count} Gemini CLI models ready"),
            }
        }
        EngineKind::Cursor => fallback("Cursor CLI models ready".into()),
        _ => fallback(format!("No local CLI discovery for {}", kind.label())),
    }
}

/// Queries the provider's model listing endpoint (`GET /v1/models` for OpenAI/OpenRouter/Eigna/
/// Ollama/LM Studio/Custom, `GET /v1/models` with `x-api-key` + `anthropic-version: 2023-06-01`
/// for Anthropic, `GET /v1beta/models` for Google Gemini), or probes local CLI models for local
/// harnesses. Falls back safely to curated defaults if offline or unreachable.
pub fn discover_provider_models(
    kind: EngineKind,
    endpoint: Option<&str>,
    api_key: Option<&str>,
) -> ModelDiscoveryOutcome {
    if kind.is_local_cli() {
        let home = crate::storage::home_dir();
        let enriched_path = crate::local_detect::enriched_path_env();
        let cmd_name = crate::executor::cli_command_for_kind(kind);
        let resolved = crate::local_detect::resolve_command_path(cmd_name);
        return discover_local_cli_models(kind, resolved.as_deref(), &enriched_path, &home);
    }
    let fallback = |reason: String| -> ModelDiscoveryOutcome {
        let models = kind.fallback_discovered_models();
        let count = models.len();
        ModelDiscoveryOutcome {
            models,
            from_live_endpoint: false,
            detail: format!("{reason} (using {count} default models)"),
        }
    };

    let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
    else {
        return fallback("Could not create HTTP client".into());
    };

    let url = provider_models_url(kind, endpoint);
    let clean_key = api_key.map(str::trim).filter(|s| !s.is_empty());

    let mut req = client.get(&url).header("Accept", "application/json");
    match kind {
        EngineKind::Anthropic => {
            req = req.header("anthropic-version", "2023-06-01");
            if let Some(key) = clean_key {
                req = req.header("x-api-key", key);
            }
        }
        EngineKind::GoogleGemini => {
            if let Some(key) = clean_key {
                req = req.header("x-goog-api-key", key);
            }
        }
        _ => {
            if let Some(key) = clean_key {
                req = req.header("Authorization", format!("Bearer {key}"));
            }
        }
    }

    match req.send() {
        Ok(resp) if resp.status().is_success() => {
            let body = resp.text().unwrap_or_default();
            if let Ok(models) = parse_provider_models_response(kind, &body) {
                if !models.is_empty() {
                    let count = models.len();
                    return ModelDiscoveryOutcome {
                        models,
                        from_live_endpoint: true,
                        detail: format!("Discovered {count} models"),
                    };
                }
            }
        }
        Ok(resp) => {
            let status = resp.status();
            if kind != EngineKind::Ollama {
                return fallback(format!("{} returned HTTP {status}", kind.label()));
            }
        }
        Err(_) => {
            if kind != EngineKind::Ollama {
                return fallback(format!("{} unreachable offline", kind.label()));
            }
        }
    }

    // Ollama fallback: query `/api/tags` if `/v1/models` did not return models.
    if kind == EngineKind::Ollama {
        let tags_url = ollama_tags_url(endpoint);
        if let Ok(resp) = client.get(&tags_url).send() {
            if resp.status().is_success() {
                let body = resp.text().unwrap_or_default();
                if let Ok(models) = parse_provider_models_response(EngineKind::Ollama, &body) {
                    if !models.is_empty() {
                        let count = models.len();
                        return ModelDiscoveryOutcome {
                            models,
                            from_live_endpoint: true,
                            detail: format!("Discovered {count} local Ollama models"),
                        };
                    }
                }
            }
        }
        return fallback("Ollama not running locally".into());
    }

    fallback(format!("No models returned by {}", kind.label()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;

    const MOCK_DETECT_LOCAL_JSON: &str = r#"{
        "engines": [
            {
                "id": "claude-code",
                "kind": "claude-code",
                "name": "Claude Code",
                "command": "claude",
                "installed": true,
                "version": "1.0.24",
                "transport": "cli",
                "defaultEndpoint": null,
                "suggestedLabel": "Local Claude Code"
            },
            {
                "id": "ollama",
                "kind": "ollama",
                "name": "Ollama",
                "command": "ollama",
                "installed": true,
                "version": "running",
                "transport": "http",
                "defaultEndpoint": "http://127.0.0.1:11434/v1",
                "suggestedLabel": "Local Ollama"
            }
        ]
    }"#;

    const MOCK_ENGINE_ACCOUNTS_JSON: &str = r#"{
        "catalog": [],
        "accounts": [
            {
                "id": "eng-claude-local",
                "kind": "claude-code",
                "label": "Local Claude Code",
                "authMode": "local_subscription",
                "endpoint": null,
                "modelId": "claude-sonnet",
                "hasSecret": false,
                "createdAt": "2026-11-28T10:00:00Z",
                "updatedAt": "2026-11-28T10:00:00Z"
            },
            {
                "id": "eng-privatemode",
                "kind": "privatemode",
                "label": "Privatemode Confidential",
                "authMode": "api_key",
                "endpoint": "https://api.privatemode.ai/v1",
                "modelId": "pm-large",
                "hasSecret": true,
                "createdAt": "2026-11-28T10:05:00Z",
                "updatedAt": "2026-11-28T10:05:00Z"
            }
        ],
        "bindings": [
            {
                "agentId": "cw-engineering",
                "engineAccountId": "eng-claude-local",
                "modelOverride": null,
                "updatedAt": "2026-11-28T10:06:00Z"
            }
        ]
    }"#;

    #[test]
    fn deserializes_detected_local_engines_and_privatemode_accounts() {
        let detected = parse_local_engines_response(MOCK_DETECT_LOCAL_JSON).unwrap();
        assert_eq!(detected.len(), 2);
        assert_eq!(detected[0].kind, EngineKind::ClaudeCode);
        assert!(detected[0].installed);
        assert_eq!(detected[1].kind, EngineKind::Ollama);
        assert_eq!(
            detected[1].default_endpoint.as_deref(),
            Some("http://127.0.0.1:11434/v1")
        );

        let accounts_resp = parse_engine_accounts_response(MOCK_ENGINE_ACCOUNTS_JSON).unwrap();
        assert_eq!(accounts_resp.accounts.len(), 2);
        assert_eq!(
            accounts_resp.accounts[0].auth_mode,
            Some(AuthMode::LocalSubscription)
        );
        assert_eq!(accounts_resp.accounts[1].kind, EngineKind::Privatemode);
        assert_eq!(accounts_resp.accounts[1].auth_mode, Some(AuthMode::ApiKey));
        assert_eq!(accounts_resp.bindings.len(), 1);
        assert_eq!(accounts_resp.bindings[0].agent_id, "cw-engineering");
    }

    #[test]
    fn rejects_unbiased_engine_kind_and_supports_all_v2_kinds() {
        let unbiased: Result<EngineKind, _> = serde_json::from_str(r#""unbiased""#);
        assert!(unbiased.is_err());

        for (wire, expected) in [
            ("eigna", EngineKind::Eigna),
            ("claude-code", EngineKind::ClaudeCode),
            ("codex", EngineKind::Codex),
            ("antigravity", EngineKind::Antigravity),
            ("opencode", EngineKind::OpenCode),
            ("cursor", EngineKind::Cursor),
            ("privatemode", EngineKind::Privatemode),
            ("ollama", EngineKind::Ollama),
            ("lmstudio", EngineKind::LmStudio),
            ("openai-compatible", EngineKind::OpenAiCompatible),
            ("custom", EngineKind::Custom),
        ] {
            let quoted = format!("\"{}\"", wire);
            let parsed: EngineKind = serde_json::from_str(&quoted).unwrap();
            assert_eq!(parsed, expected);
            assert_eq!(serde_json::to_string(&parsed).unwrap(), quoted);
        }
    }

    #[test]
    fn app_state_engine_binding_transitions_and_account_removal() {
        let mut state = AppState::bootstrap();
        let detected = parse_local_engines_response(MOCK_DETECT_LOCAL_JSON).unwrap();
        let accounts_resp = parse_engine_accounts_response(MOCK_ENGINE_ACCOUNTS_JSON).unwrap();

        state.apply_detected_local_engines(detected);
        assert_eq!(state.detected_local_engines.len(), 2);

        state.apply_engine_accounts(accounts_resp.accounts, accounts_resp.bindings);
        assert_eq!(state.engine_accounts.len(), 2);
        assert_eq!(
            state
                .engine_binding_for("cw-engineering")
                .and_then(|b| b.engine_account_id.as_deref()),
            Some("eng-claude-local")
        );

        // Rebind Bot to Privatemode account with a model override.
        state.upsert_coworker_engine_binding(AgentEngineBinding {
            agent_id: "cw-engineering".into(),
            engine_account_id: Some("eng-privatemode".into()),
            model_override: Some("pm-xl".into()),
            reasoning_effort: ReasoningEffort::High,
            updated_at: Some("2026-11-28T11:00:00Z".into()),
        });
        let updated = state.engine_binding_for("cw-engineering").unwrap();
        assert_eq!(
            updated.engine_account_id.as_deref(),
            Some("eng-privatemode")
        );
        assert_eq!(updated.model_override.as_deref(), Some("pm-xl"));
        assert_eq!(updated.reasoning_effort, ReasoningEffort::High);

        // Deleting a bound account clears the Bot's binding back to Eigna default.
        state.remove_engine_account("eng-privatemode");
        assert_eq!(state.engine_accounts.len(), 1);
        let cleared = state.engine_binding_for("cw-engineering").unwrap();
        assert_eq!(cleared.engine_account_id, None);
        assert_eq!(cleared.model_override, None);
    }

    #[test]
    fn reasoning_effort_roundtrips_wire_values_and_defaults_to_medium() {
        assert_eq!(ReasoningEffort::default(), ReasoningEffort::Medium);
        for (effort, wire, label) in [
            (ReasoningEffort::None, "none", "Off"),
            (ReasoningEffort::Low, "low", "Low"),
            (ReasoningEffort::Medium, "medium", "Medium"),
            (ReasoningEffort::High, "high", "High"),
        ] {
            assert_eq!(effort.wire_value(), wire);
            assert_eq!(effort.label(), label);
            let encoded = serde_json::to_string(&effort).unwrap();
            assert_eq!(encoded, format!("\"{wire}\""));
            let decoded: ReasoningEffort = serde_json::from_str(&encoded).unwrap();
            assert_eq!(decoded, effort);
        }

        // Backward-compatible deserialization when reasoningEffort is omitted.
        let legacy: AgentEngineBinding =
            serde_json::from_str(r#"{"agentId":"cw-general","modelOverride":"eigna-base"}"#)
                .unwrap();
        assert_eq!(legacy.reasoning_effort, ReasoningEffort::Medium);
    }

    #[test]
    fn openbot_provider_picker_shows_base_url_only_for_local_or_custom_providers() {
        assert_eq!(EngineKind::CONNECT_PROVIDERS.len(), 8);
        for known in [
            EngineKind::Eigna,
            EngineKind::OpenAi,
            EngineKind::Anthropic,
            EngineKind::GoogleGemini,
            EngineKind::OpenRouter,
        ] {
            assert!(
                !known.needs_base_url_input(),
                "{known:?} should not show a Base URL field"
            );
            assert!(known.requires_api_key());
        }
        for url_provider in [
            EngineKind::Ollama,
            EngineKind::LmStudio,
            EngineKind::OpenAiCompatible,
        ] {
            assert!(
                url_provider.needs_base_url_input(),
                "{url_provider:?} must show a Base URL field"
            );
            assert!(!url_provider.requires_api_key());
        }
        assert_eq!(
            EngineKind::Ollama.default_endpoint(),
            Some("http://127.0.0.1:11434/v1")
        );
        assert_eq!(
            EngineKind::LmStudio.default_endpoint(),
            Some("http://127.0.0.1:1234/v1")
        );
    }

    #[test]
    fn parses_recorded_model_discovery_payloads_across_all_providers() {
        assert_eq!(
            provider_models_url(EngineKind::OpenAi, None),
            "https://api.openai.com/v1/models"
        );
        assert_eq!(
            provider_models_url(EngineKind::Anthropic, None),
            "https://api.anthropic.com/v1/models"
        );
        assert_eq!(
            provider_models_url(EngineKind::GoogleGemini, None),
            "https://generativelanguage.googleapis.com/v1beta/models"
        );
        assert_eq!(
            provider_models_url(EngineKind::OpenRouter, None),
            "https://openrouter.ai/api/v1/models"
        );
        assert_eq!(
            provider_models_url(EngineKind::Ollama, Some("http://127.0.0.1:11434/v1")),
            "http://127.0.0.1:11434/v1/models"
        );

        // Recorded OpenAI /v1/models response filters out embedding/whisper/tts noise.
        let openai_json = r#"{
            "object": "list",
            "data": [
                {"id": "gpt-4.1", "object": "model"},
                {"id": "gpt-4.1-mini", "object": "model"},
                {"id": "text-embedding-3-large", "object": "model"},
                {"id": "whisper-1", "object": "model"},
                {"id": "o4-mini", "object": "model"},
                {"id": "gpt-4.1", "object": "model"}
            ]
        }"#;
        assert_eq!(
            parse_provider_models_response(EngineKind::OpenAi, openai_json).unwrap(),
            vec!["gpt-4.1", "gpt-4.1-mini", "o4-mini"]
        );

        // Recorded Anthropic /v1/models response.
        let anthropic_json = r#"{
            "data": [
                {"id": "claude-sonnet-4-20250514", "type": "model"},
                {"id": "claude-3-7-sonnet-20250219", "type": "model"}
            ]
        }"#;
        assert_eq!(
            parse_provider_models_response(EngineKind::Anthropic, anthropic_json).unwrap(),
            vec!["claude-sonnet-4-20250514", "claude-3-7-sonnet-20250219"]
        );

        // Recorded Google Gemini /v1beta/models response strips `models/` and filters embeddings.
        let gemini_json = r#"{
            "models": [
                {
                    "name": "models/gemini-2.5-pro",
                    "supportedGenerationMethods": ["generateContent", "countTokens"]
                },
                {
                    "name": "models/text-embedding-004",
                    "supportedGenerationMethods": ["embedContent"]
                },
                {
                    "name": "models/gemini-2.5-flash",
                    "supportedGenerationMethods": ["generateContent"]
                }
            ]
        }"#;
        assert_eq!(
            parse_provider_models_response(EngineKind::GoogleGemini, gemini_json).unwrap(),
            vec!["gemini-2.5-pro", "gemini-2.5-flash"]
        );

        // Recorded Ollama /api/tags response.
        let ollama_tags = r#"{
            "models": [
                {"name": "qwen2.5-coder:14b"},
                {"name": "llama3.2:latest"}
            ]
        }"#;
        assert_eq!(
            parse_provider_models_response(EngineKind::Ollama, ollama_tags).unwrap(),
            vec!["qwen2.5-coder:14b", "llama3.2:latest"]
        );
    }

    #[test]
    fn engine_account_discovered_models_roundtrips_and_is_backward_compatible() {
        let legacy_json = r#"{
            "id": "eng-openai-1",
            "kind": "openai",
            "label": "OpenAI",
            "authMode": "api_key",
            "endpoint": "https://api.openai.com/v1",
            "modelId": "gpt-4.1",
            "hasSecret": true,
            "createdAt": "Just now",
            "updatedAt": "Just now"
        }"#;
        let legacy: EngineAccount = serde_json::from_str(legacy_json).unwrap();
        assert!(legacy.discovered_models.is_empty());
        assert_eq!(legacy.available_models(), vec!["gpt-4.1"]);

        let mut modern = legacy;
        modern.discovered_models = vec!["gpt-4.1".into(), "gpt-4.1-mini".into(), "o4-mini".into()];
        let encoded = serde_json::to_string(&modern).unwrap();
        let decoded: EngineAccount = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.available_models(),
            vec!["gpt-4.1", "gpt-4.1-mini", "o4-mini"]
        );
    }

    #[test]
    fn parses_recorded_local_cli_model_outputs_and_configs_without_subprocesses() {
        // Recorded stdout from `agy models`
        let agy_stdout = "\
Fetching available models...\n\
gemini-4-neon-high\tGemini 4 Neon (High)\n\
gemini-4-neon-medium\tGemini 4 Neon (Medium)\n\
gemini-4-carbon-medium\tGemini 4 Carbon (Medium)\n\
claude-opus-5-5-high\tClaude Opus 5.5 (High)\n\
gemini-4-neon-medium\tGemini 4 Neon (Medium)\n";
        assert_eq!(
            parse_agy_models_output(agy_stdout),
            vec![
                "gemini-4-neon-high",
                "gemini-4-neon-medium",
                "gemini-4-carbon-medium",
                "claude-opus-5-5-high",
            ]
        );

        // Recorded stdout from `opencode models`
        let opencode_stdout = "\
opencode/claude-opus-5\n\
opencode/claude-sonnet-5\n\
opencode/deepseek-v4-flash\n\
opencode/claude-opus-5\n\
\n";
        assert_eq!(
            parse_opencode_models_output(opencode_stdout),
            vec![
                "opencode/claude-opus-5",
                "opencode/claude-sonnet-5",
                "opencode/deepseek-v4-flash",
            ]
        );

        // Recorded ~/.codex/config.toml & ~/.codex/models_cache.json
        let codex_toml = r#"
approval_policy = "never"
model = "gpt-6.1-sol"
model_reasoning_effort = "medium"

[desktop]
model = "ignored-section-model"
"#;
        assert_eq!(
            parse_codex_config_toml_model(codex_toml).as_deref(),
            Some("gpt-6.1-sol")
        );

        let codex_cache = r#"{
            "models": [
                {"slug": "gpt-6.2-sol", "display_name": "GPT-6.2-Sol", "visibility": "list"},
                {"slug": "gpt-reserve", "display_name": "GPT-Reserve", "visibility": "hide"},
                {"slug": "gpt-6.2-astra", "display_name": "GPT-6.2-Astra", "visibility": "list"}
            ]
        }"#;
        assert_eq!(
            parse_codex_models_cache_json(codex_cache),
            vec!["gpt-6.2-sol", "gpt-6.2-astra"]
        );

        // Recorded ~/.claude/settings.json and ~/.gemini/settings.json
        assert_eq!(
            parse_json_configured_model(r#"{"model": "claude-opus-4-6"}"#).as_deref(),
            Some("claude-opus-4-6")
        );
        assert_eq!(
            parse_json_configured_model(r#"{"model": {"name": "gemini-2.5-pro"}}"#).as_deref(),
            Some("gemini-2.5-pro")
        );

        // Every local CLI harness ships with non-empty selectable fallback models.
        for kind in [
            EngineKind::Antigravity,
            EngineKind::OpenCode,
            EngineKind::Codex,
            EngineKind::ClaudeCode,
            EngineKind::GeminiCli,
            EngineKind::Cursor,
        ] {
            assert!(
                !kind.fallback_discovered_models().is_empty(),
                "{kind:?} must expose selectable fallback models"
            );
        }
    }
}
