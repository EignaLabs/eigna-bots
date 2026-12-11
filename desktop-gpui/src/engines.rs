use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
#[cfg(not(test))]
use std::sync::{Mutex, OnceLock};
#[cfg(not(test))]
use std::time::SystemTime;
use std::time::{Duration, Instant};

/// Supported AI engine kinds across Eigna Private Models, local subscriptions, and API providers.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum EngineKind {
    #[serde(rename = "eigna")]
    Eigna,
    #[serde(rename = "eigna-local")]
    EignaLocal,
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
    /// Exhaustive list of every supported engine kind (used for palette and test coverage).
    pub const ALL: [EngineKind; 17] = [
        EngineKind::Eigna,
        EngineKind::EignaLocal,
        EngineKind::OpenAi,
        EngineKind::Anthropic,
        EngineKind::GoogleGemini,
        EngineKind::OpenRouter,
        EngineKind::ClaudeCode,
        EngineKind::Codex,
        EngineKind::Antigravity,
        EngineKind::GeminiCli,
        EngineKind::OpenCode,
        EngineKind::Cursor,
        EngineKind::Privatemode,
        EngineKind::Ollama,
        EngineKind::LmStudio,
        EngineKind::OpenAiCompatible,
        EngineKind::Custom,
    ];

    /// OpenBot / OpenClaw 1-step provider picker order (logo tiles, zero manual model/name fields).
    pub const CONNECT_PROVIDERS: [EngineKind; 9] = [
        EngineKind::Eigna,
        EngineKind::EignaLocal,
        EngineKind::OpenAi,
        EngineKind::Anthropic,
        EngineKind::GoogleGemini,
        EngineKind::OpenRouter,
        EngineKind::Ollama,
        EngineKind::LmStudio,
        EngineKind::OpenAiCompatible,
    ];

    pub const API_PROVIDERS: [EngineKind; 10] = [
        EngineKind::OpenAi,
        EngineKind::Anthropic,
        EngineKind::GoogleGemini,
        EngineKind::OpenRouter,
        EngineKind::EignaLocal,
        EngineKind::Ollama,
        EngineKind::LmStudio,
        EngineKind::Privatemode,
        EngineKind::Eigna,
        EngineKind::OpenAiCompatible,
    ];

    pub fn auto_approve_flag_hint(self) -> &'static str {
        match self {
            Self::ClaudeCode => "--dangerously-skip-permissions",
            Self::Codex => "--yolo",
            Self::GeminiCli => "--yolo",
            Self::Antigravity => "--dangerously-skip-permissions",
            _ => "Skip tool permission prompts",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Eigna => "Eigna",
            Self::EignaLocal => "Eigna Local Node",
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
            Self::EignaLocal => Some("http://127.0.0.1:8400/v1"),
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
    /// Eigna Local Node, Ollama, LM Studio, and Custom OpenAI-compatible endpoints.
    pub fn needs_base_url_input(self) -> bool {
        matches!(
            self,
            Self::EignaLocal
                | Self::Ollama
                | Self::LmStudio
                | Self::OpenAiCompatible
                | Self::Custom
        )
    }

    pub fn base_url_placeholder(self) -> &'static str {
        match self {
            Self::EignaLocal => "http://127.0.0.1:8400/v1",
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
            Self::EignaLocal
            | Self::Ollama
            | Self::LmStudio
            | Self::OpenAiCompatible
            | Self::Custom => "API key (optional)",
            _ => "Paste API key",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Eigna => "eigna-base",
            Self::EignaLocal => "eigna-base",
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
            Self::Eigna | Self::EignaLocal => &["eigna-base"],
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
                "gemini-4-neon",
                "gemini-4-carbon",
                "gemini-4-hydrogen",
                "gemini-pro-orchestrator-neon",
                "claude-opus-5-5",
                "claude-sonnet-5-5",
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

    pub fn is_local_http(self) -> bool {
        matches!(self, Self::EignaLocal | Self::Ollama | Self::LmStudio)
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
        if self.kind == EngineKind::Antigravity {
            return deduplicate_antigravity_models(&out);
        }
        out
    }

    /// Returns true if `model_id` is a valid explicit model override for this account.
    /// Non-Eigna external accounts ignore cloud `"eigna-*"` fallbacks, whereas `EignaLocal`
    /// accepts locally hosted `"eigna-*"` models while skipping cloud default placeholders.
    pub fn accepts_explicit_model(&self, model_id: &str) -> bool {
        let clean = model_id.trim();
        if clean.is_empty() {
            return false;
        }
        match self.kind {
            EngineKind::Eigna => true,
            EngineKind::EignaLocal => {
                if clean == "eigna-default" {
                    return false;
                }
                if clean == "eigna-base" {
                    return self.discovered_models.iter().any(|m| m == clean);
                }
                true
            }
            _ => !clean.starts_with("eigna-"),
        }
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

/// Per-Bot reasoning effort level sent to `/v1/chat/completions` (`reasoning_effort`) and
/// translated to each local harness CLI's native reasoning parameter.
///
/// `None` is retained solely for backward-compatible deserialization of legacy saved state;
/// `clamp_effort_for` always clamps `None` -> `Low` because no harness exposes an "Off" stop.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    None,
    Low,
    #[default]
    Medium,
    High,
    XHigh,
    Max,
    Ultra,
}

impl ReasoningEffort {
    /// Canonical ordered selectable stops (NO "Off" stop on any harness).
    pub const ALL: [ReasoningEffort; 6] = [
        Self::Low,
        Self::Medium,
        Self::High,
        Self::XHigh,
        Self::Max,
        Self::Ultra,
    ];

    /// Canonical intensity rank (`None(0) < Low(1) < Medium(2) < High(3) < XHigh(4) < Max(5) < Ultra(6)`).
    pub const fn rank(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
            Self::XHigh => 4,
            Self::Max => 5,
            Self::Ultra => 6,
        }
    }

    pub fn wire_value(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::XHigh => "xhigh",
            Self::Max => "max",
            Self::Ultra => "ultra",
        }
    }

    pub fn from_wire(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" | "off" => Some(Self::None),
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            "xhigh" | "extra_high" | "extra-high" => Some(Self::XHigh),
            "max" => Some(Self::Max),
            "ultra" => Some(Self::Ultra),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Off",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::XHigh => "XHigh",
            Self::Max => "Max",
            Self::Ultra => "Ultra",
        }
    }

    /// Compact rail label (`"Med"` when 5+ stops share the 310px rail, `"Medium"` otherwise).
    pub fn short_label(self, stop_count: usize) -> &'static str {
        if self == Self::Medium && stop_count >= 5 {
            "Med"
        } else {
            self.label()
        }
    }

    /// Normalized stop position along the canonical 6-stop rail (`0.0` ..= `1.0`).
    pub fn normalized_position(self) -> f32 {
        effort_position_in_stops(self, &Self::ALL)
    }
}

/// Per-Bot inference speed tier (e.g. Codex `service_tier` `"priority"` / `"ultrafast"`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum SpeedTier {
    #[default]
    Standard,
    Fast,
    Ultrafast,
}

impl SpeedTier {
    pub const fn rank(self) -> u8 {
        match self {
            Self::Standard => 0,
            Self::Fast => 1,
            Self::Ultrafast => 2,
        }
    }

    pub fn wire_value(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Fast => "fast",
            Self::Ultrafast => "ultrafast",
        }
    }

    /// Returns the exact Codex CLI `-c service_tier="..."` value when non-standard.
    pub fn codex_service_tier(self) -> Option<&'static str> {
        match self {
            Self::Standard => None,
            Self::Fast => Some("priority"),
            Self::Ultrafast => Some("ultrafast"),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Fast => "Fast",
            Self::Ultrafast => "Ultrafast",
        }
    }

    /// Number of lightning bolts rendered for this speed tier (`0`, `1`, or `2`).
    pub const fn bolt_count(self) -> usize {
        match self {
            Self::Standard => 0,
            Self::Fast => 1,
            Self::Ultrafast => 2,
        }
    }
}

/// Speed tier capability exposed for a specific `(EngineKind, model_id)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpeedSupport {
    /// Harness/model has no speed tier selector.
    None,
    /// Harness/model supports selecting among the listed speed tiers (always starts with `Standard`).
    Selectable(Vec<SpeedTier>),
    /// Eigna models run on the client's dedicated GPU: always Ultra-fast by default.
    AlwaysUltrafastDedicated,
}

/// Parsed per-model metadata from `~/.codex/models_cache.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexModelCacheMeta {
    pub efforts: Vec<ReasoningEffort>,
    pub speed: SpeedSupport,
    pub input_modalities: Vec<String>,
}

/// Parses `models[]` from `~/.codex/models_cache.json` into per-slug effort, speed, and modality capabilities.
pub fn parse_codex_models_meta_cache_json(raw: &str) -> HashMap<String, CodexModelCacheMeta> {
    let mut map = HashMap::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return map;
    };
    let Some(list) = val.get("models").and_then(|v| v.as_array()) else {
        return map;
    };
    for item in list {
        let Some(slug) = item
            .get("slug")
            .or_else(|| item.get("id"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };

        let mut efforts: Vec<ReasoningEffort> = Vec::new();
        if let Some(levels) = item
            .get("supported_reasoning_levels")
            .and_then(|v| v.as_array())
        {
            for lvl in levels {
                let raw_effort = lvl
                    .as_str()
                    .or_else(|| lvl.get("effort").and_then(|e| e.as_str()));
                if let Some(eff) = raw_effort.and_then(ReasoningEffort::from_wire) {
                    if eff != ReasoningEffort::None && !efforts.contains(&eff) {
                        efforts.push(eff);
                    }
                }
            }
        }
        efforts.sort_by_key(|e| e.rank());

        let mut has_fast = false;
        let mut has_ultrafast = false;
        if let Some(tiers) = item
            .get("additional_speed_tiers")
            .and_then(|v| v.as_array())
        {
            for t in tiers {
                if let Some(s) = t.as_str().map(|s| s.trim().to_ascii_lowercase()) {
                    if s == "fast" || s == "priority" {
                        has_fast = true;
                    } else if s == "ultrafast" || s == "ultra-fast" {
                        has_ultrafast = true;
                    }
                }
            }
        }
        if let Some(tiers) = item.get("service_tiers").and_then(|v| v.as_array()) {
            for t in tiers {
                let id = t
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let name = t
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                if id == "priority" || id == "fast" || name == "fast" {
                    has_fast = true;
                } else if id == "ultrafast" || name == "ultrafast" || name == "ultra-fast" {
                    has_ultrafast = true;
                }
            }
        }
        let speed = if has_fast || has_ultrafast {
            let mut selectable = vec![SpeedTier::Standard];
            if has_fast {
                selectable.push(SpeedTier::Fast);
            }
            if has_ultrafast {
                selectable.push(SpeedTier::Ultrafast);
            }
            SpeedSupport::Selectable(selectable)
        } else {
            SpeedSupport::None
        };

        let mut input_modalities: Vec<String> = Vec::new();
        if let Some(mods) = item.get("input_modalities").and_then(|v| v.as_array()) {
            for m in mods {
                if let Some(s) = m
                    .as_str()
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                {
                    if !input_modalities.contains(&s) {
                        input_modalities.push(s);
                    }
                }
            }
        }

        map.insert(
            slug.to_ascii_lowercase(),
            CodexModelCacheMeta {
                efforts,
                speed,
                input_modalities,
            },
        );
    }
    map
}

/// Extracts `input_modalities` for `model_id` from a `~/.codex/models_cache.json` payload.
pub fn parse_codex_model_input_modalities_from_cache_json(
    raw: &str,
    model_id: &str,
) -> Option<Vec<String>> {
    let key = model_id.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }
    let map = parse_codex_models_meta_cache_json(raw);
    map.get(&key)
        .filter(|m| !m.input_modalities.is_empty())
        .map(|m| m.input_modalities.clone())
}

/// Extracts `supported_reasoning_levels` for `model_id` from a `~/.codex/models_cache.json` payload.
pub fn parse_codex_model_efforts_from_cache_json(
    raw: &str,
    model_id: &str,
) -> Option<Vec<ReasoningEffort>> {
    let key = model_id.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }
    let map = parse_codex_models_meta_cache_json(raw);
    map.get(&key)
        .filter(|m| !m.efforts.is_empty())
        .map(|m| m.efforts.clone())
}

/// Extracts speed tier support for `model_id` from a `~/.codex/models_cache.json` payload.
pub fn parse_codex_model_speed_tiers_from_cache_json(
    raw: &str,
    model_id: &str,
) -> Option<SpeedSupport> {
    let key = model_id.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }
    let map = parse_codex_models_meta_cache_json(raw);
    map.get(&key).map(|m| m.speed.clone())
}

#[cfg(not(test))]
fn lookup_local_codex_cache_meta(model_id: &str) -> Option<CodexModelCacheMeta> {
    struct CachedCodexMeta {
        mtime: Option<SystemTime>,
        entries: HashMap<String, CodexModelCacheMeta>,
    }

    static CACHE: OnceLock<Mutex<CachedCodexMeta>> = OnceLock::new();
    let key = model_id.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }

    let path = crate::storage::home_dir().join(".codex/models_cache.json");
    let mtime = fs::metadata(&path).ok().and_then(|m| m.modified().ok());
    let lock = CACHE.get_or_init(|| {
        Mutex::new(CachedCodexMeta {
            mtime: None,
            entries: HashMap::new(),
        })
    });
    let Ok(mut guard) = lock.lock() else {
        return None;
    };
    if guard.mtime != mtime || (mtime.is_some() && guard.entries.is_empty()) {
        guard.mtime = mtime;
        guard.entries = fs::read_to_string(&path)
            .ok()
            .map(|raw| parse_codex_models_meta_cache_json(&raw))
            .unwrap_or_default();
    }
    guard.entries.get(&key).cloned()
}

/// Splits an Antigravity suffixed model ID such as `"gemini-4-neon-xhigh"` into
/// `("gemini-4-neon", Some(ReasoningEffort::XHigh))`. Non-suffixed IDs like
/// `"gemini-pro-orchestrator-neon"` return `(trimmed, None)`.
pub fn split_antigravity_model_effort_suffix(model_id: &str) -> (&str, Option<ReasoningEffort>) {
    let trimmed = model_id.trim();
    if trimmed.is_empty() {
        return ("", None);
    }
    let lower = trimmed.to_ascii_lowercase();
    const SUFFIXES: [(&str, ReasoningEffort); 6] = [
        ("-xhigh", ReasoningEffort::XHigh),
        ("-ultra", ReasoningEffort::Ultra),
        ("-medium", ReasoningEffort::Medium),
        ("-high", ReasoningEffort::High),
        ("-low", ReasoningEffort::Low),
        ("-max", ReasoningEffort::Max),
    ];
    for (suffix, effort) in SUFFIXES {
        if lower.ends_with(suffix) && trimmed.len() > suffix.len() {
            let base = &trimmed[..trimmed.len() - suffix.len()];
            if !base.is_empty() {
                return (base, Some(effort));
            }
        }
    }
    (trimmed, None)
}

/// Returns the clean Antigravity base model ID with any trailing effort suffix removed.
pub fn normalize_antigravity_base_model(model_id: &str) -> String {
    split_antigravity_model_effort_suffix(model_id)
        .0
        .to_string()
}

/// Collapses suffixed Antigravity variants (`gemini-4-neon-{low,medium,high,xhigh}` -> `gemini-4-neon`)
/// while preserving first-seen order and keeping non-suffixed orchestrator models intact.
pub fn deduplicate_antigravity_models(raw_models: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for raw in raw_models {
        let base = normalize_antigravity_base_model(raw);
        if !base.is_empty() && !out.iter().any(|existing| existing == &base) {
            out.push(base);
        }
    }
    out
}

/// Returns true for Antigravity model families whose CLI `--model` flag takes an effort suffix
/// (`gemini-4-neon-*`, `gemini-4-carbon-*`, `gemini-4-hydrogen-*`, `claude-*-*`).
pub fn antigravity_model_uses_effort_suffix(base_model: &str) -> bool {
    let m = base_model.trim().to_ascii_lowercase();
    if m.is_empty() || m.contains("orchestrator") {
        return false;
    }
    m.starts_with("gemini-4-neon")
        || m.starts_with("gemini-4-carbon")
        || m.starts_with("gemini-4-hydrogen")
        || m.starts_with("claude-")
}

/// Resolves `(base_model, effort)` back to the concrete `agy --model` argument, clamping `effort`
/// to the model's supported Antigravity stops and leaving non-suffixed orchestrators untouched.
pub fn resolve_antigravity_cli_model(base_model: &str, effort: ReasoningEffort) -> String {
    let (base, had_suffix) = split_antigravity_model_effort_suffix(base_model);
    let clean_base = base.trim();
    if clean_base.is_empty() {
        return String::new();
    }
    let effective = clamp_effort_for(effort, EngineKind::Antigravity, clean_base);
    if had_suffix.is_some() || antigravity_model_uses_effort_suffix(clean_base) {
        format!("{clean_base}-{}", effective.wire_value())
    } else {
        clean_base.to_string()
    }
}

fn static_codex_efforts(model_id: &str) -> Vec<ReasoningEffort> {
    let m = model_id.trim().to_ascii_lowercase();
    if m == "gpt-reserve" || m.contains("luna") || m == "codex-auto-review" {
        vec![
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
            ReasoningEffort::XHigh,
            ReasoningEffort::Max,
        ]
    } else {
        vec![
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
            ReasoningEffort::XHigh,
            ReasoningEffort::Max,
            ReasoningEffort::Ultra,
        ]
    }
}

fn static_codex_speed_tiers(model_id: &str) -> SpeedSupport {
    let m = model_id.trim().to_ascii_lowercase();
    if m.is_empty() || m == "gpt-6.2-sol" {
        SpeedSupport::Selectable(vec![
            SpeedTier::Standard,
            SpeedTier::Fast,
            SpeedTier::Ultrafast,
        ])
    } else if matches!(
        m.as_str(),
        "gpt-6.2-astra"
            | "gpt-6.1-terra"
            | "gpt-reserve"
            | "gpt-6.1-sol"
            | "gpt-6-astra"
            | "gpt-6-sol"
            | "gpt-5.6-sol"
            | "gpt-5.6-terra"
            | "codex-auto-review"
    ) {
        SpeedSupport::Selectable(vec![SpeedTier::Standard, SpeedTier::Fast])
    } else {
        SpeedSupport::None
    }
}

/// Pure resolver for supported reasoning effort stops given an optional `~/.codex/models_cache.json`
/// snapshot (used by unit tests with recorded mock JSON and by `supported_efforts_for`).
///
/// No harness exposes an `"Off"` (`ReasoningEffort::None`) stop: every harness begins at `Low`.
pub fn supported_efforts_for_with_codex_cache(
    kind: EngineKind,
    model_id: &str,
    codex_cache_json: Option<&str>,
) -> Vec<ReasoningEffort> {
    match kind {
        EngineKind::ClaudeCode => vec![
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
            ReasoningEffort::XHigh,
            ReasoningEffort::Max,
        ],
        EngineKind::Codex => {
            if let Some(raw) = codex_cache_json {
                if let Some(levels) = parse_codex_model_efforts_from_cache_json(raw, model_id) {
                    return levels;
                }
            }
            static_codex_efforts(model_id)
        }
        EngineKind::Antigravity => {
            let base = normalize_antigravity_base_model(model_id).to_ascii_lowercase();
            if base.starts_with("gemini-4-carbon") || base.starts_with("claude-") {
                vec![
                    ReasoningEffort::Low,
                    ReasoningEffort::Medium,
                    ReasoningEffort::High,
                ]
            } else {
                vec![
                    ReasoningEffort::Low,
                    ReasoningEffort::Medium,
                    ReasoningEffort::High,
                    ReasoningEffort::XHigh,
                ]
            }
        }
        EngineKind::OpenCode | EngineKind::Anthropic => vec![
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
            ReasoningEffort::Max,
        ],
        EngineKind::OpenAi => vec![
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
            ReasoningEffort::XHigh,
        ],
        EngineKind::Eigna
        | EngineKind::EignaLocal
        | EngineKind::GoogleGemini
        | EngineKind::GeminiCli
        | EngineKind::Cursor
        | EngineKind::OpenRouter
        | EngineKind::Ollama
        | EngineKind::LmStudio
        | EngineKind::Privatemode
        | EngineKind::OpenAiCompatible
        | EngineKind::Custom => vec![
            ReasoningEffort::Low,
            ReasoningEffort::Medium,
            ReasoningEffort::High,
        ],
    }
}

/// Returns the ordered reasoning effort stops supported by `(kind, model_id)`.
/// For Codex in runtime builds, reads `supported_reasoning_levels` dynamically from
/// `~/.codex/models_cache.json` (cached by file mtime) with deterministic fallback.
pub fn supported_efforts_for(kind: EngineKind, model_id: &str) -> Vec<ReasoningEffort> {
    #[cfg(not(test))]
    if kind == EngineKind::Codex {
        if let Some(meta) = lookup_local_codex_cache_meta(model_id) {
            if !meta.efforts.is_empty() {
                return meta.efforts;
            }
        }
    }
    supported_efforts_for_with_codex_cache(kind, model_id, None)
}

/// Snaps `effort` cleanly to the nearest supported stop in canonical order
/// `None < Low < Medium < High < XHigh < Max < Ultra`.
pub fn clamp_effort_to_stops(
    effort: ReasoningEffort,
    stops: &[ReasoningEffort],
) -> ReasoningEffort {
    if stops.is_empty() {
        return ReasoningEffort::Medium;
    }
    if stops.contains(&effort) {
        return effort;
    }
    let target = effort.rank();
    stops
        .iter()
        .copied()
        .min_by_key(|stop| (stop.rank().abs_diff(target), stop.rank()))
        .unwrap_or(stops[0])
}

/// Clamps `effort` to the exact supported effort scale of `(kind, model_id)`.
/// Legacy `ReasoningEffort::None` always clamps immediately to `ReasoningEffort::Low`.
pub fn clamp_effort_for(
    effort: ReasoningEffort,
    kind: EngineKind,
    model_id: &str,
) -> ReasoningEffort {
    let stops = supported_efforts_for(kind, model_id);
    clamp_effort_to_stops(effort, &stops)
}

/// Maps `effort` inside `stops` (`len` >= 2) onto `0.0..=1.0` so 3, 4, 5, or 6 stops always span
/// cleanly from left detent `0.0` to right detent `1.0`.
pub fn effort_position_in_stops(effort: ReasoningEffort, stops: &[ReasoningEffort]) -> f32 {
    if stops.len() <= 1 {
        return 0.0;
    }
    let max_idx = (stops.len() - 1) as f32;
    let effective = clamp_effort_to_stops(effort, stops);
    stops
        .iter()
        .position(|&s| s == effective)
        .map(|idx| idx as f32 / max_idx)
        .unwrap_or(0.0)
}

/// Pure resolver for speed tier capabilities given an optional `~/.codex/models_cache.json` snapshot.
pub fn supported_speed_tiers_for_with_codex_cache(
    kind: EngineKind,
    model_id: &str,
    codex_cache_json: Option<&str>,
) -> SpeedSupport {
    match kind {
        EngineKind::Eigna => SpeedSupport::AlwaysUltrafastDedicated,
        EngineKind::Codex => {
            if let Some(raw) = codex_cache_json {
                if let Some(speed) = parse_codex_model_speed_tiers_from_cache_json(raw, model_id) {
                    return speed;
                }
            }
            static_codex_speed_tiers(model_id)
        }
        _ => SpeedSupport::None,
    }
}

/// Returns the speed tier capability for `(kind, model_id)`.
/// For Codex in runtime builds, reads `additional_speed_tiers` / `service_tiers` dynamically from
/// `~/.codex/models_cache.json` with deterministic built-in fallback.
pub fn supported_speed_tiers_for(kind: EngineKind, model_id: &str) -> SpeedSupport {
    #[cfg(not(test))]
    if kind == EngineKind::Codex {
        if let Some(meta) = lookup_local_codex_cache_meta(model_id) {
            return meta.speed;
        }
    }
    supported_speed_tiers_for_with_codex_cache(kind, model_id, None)
}

/// Clamps `tier` cleanly to a [`SpeedSupport`] capability.
pub fn clamp_speed_tier_to_support(tier: SpeedTier, support: &SpeedSupport) -> SpeedTier {
    match support {
        SpeedSupport::AlwaysUltrafastDedicated => SpeedTier::Ultrafast,
        SpeedSupport::None => SpeedTier::Standard,
        SpeedSupport::Selectable(tiers) => {
            if tiers.is_empty() {
                return SpeedTier::Standard;
            }
            if tiers.contains(&tier) {
                return tier;
            }
            let target = tier.rank();
            tiers
                .iter()
                .copied()
                .min_by_key(|t| (t.rank().abs_diff(target), t.rank()))
                .unwrap_or(SpeedTier::Standard)
        }
    }
}

/// Clamps `tier` cleanly to the supported speed tiers of `(kind, model_id)`.
pub fn clamp_speed_tier_for(tier: SpeedTier, kind: EngineKind, model_id: &str) -> SpeedTier {
    let support = supported_speed_tiers_for(kind, model_id);
    clamp_speed_tier_to_support(tier, &support)
}

/// Interpolates smoothly between two normalized effort positions (`0.0` ..= `1.0`)
/// for an eased animation progress `delta` clamped to `0.0..=1.0`.
pub fn interpolate_effort_position(from: f32, to: f32, delta: f32) -> f32 {
    let t = delta.clamp(0.0, 1.0);
    (from + (to - from) * t).clamp(0.0, 1.0)
}

/// How an attached file will be delivered to the selected model or local coding harness.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentRoute {
    Direct,
    ViaTools,
}

/// Composer generation mode when an active model supports media generation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum MediaGenMode {
    #[default]
    Video,
    Motion,
    Swap,
    Image,
}

impl MediaGenMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Motion => "Motion",
            Self::Swap => "Swap",
            Self::Image => "Image",
        }
    }

    pub fn is_video_edit(self) -> bool {
        matches!(self, Self::Motion | Self::Swap)
    }

    /// Wire `mode` parameter sent to `POST /v1/videos` for character video editing modes.
    pub fn video_wire_mode(self) -> Option<&'static str> {
        match self {
            Self::Motion => Some("animate"),
            Self::Swap => Some("replace"),
            Self::Video | Self::Image => None,
        }
    }
}

/// Social and HD video output aspect presets for `POST /v1/videos`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum VideoAspectPreset {
    #[default]
    Portrait9x16,
    Landscape16x9,
    Hd720p16x9,
    Hd720p9x16,
}

impl VideoAspectPreset {
    pub const ALL: [VideoAspectPreset; 4] = [
        Self::Portrait9x16,
        Self::Landscape16x9,
        Self::Hd720p16x9,
        Self::Hd720p9x16,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Portrait9x16 => "9:16",
            Self::Landscape16x9 => "16:9",
            Self::Hd720p16x9 => "720p",
            Self::Hd720p9x16 => "720p 9:16",
        }
    }

    pub fn wire_size(self) -> &'static str {
        match self {
            Self::Portrait9x16 => "480x832",
            Self::Landscape16x9 => "832x480",
            Self::Hd720p16x9 => "1280x720",
            Self::Hd720p9x16 => "720x1280",
        }
    }

    pub fn badge_for_size(size: &str) -> &str {
        match size.trim() {
            "480x832" => "9:16",
            "832x480" => "16:9",
            "1280x720" => "720p",
            "720x1280" => "720p 9:16",
            other => other,
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL
            .iter()
            .position(|preset| *preset == self)
            .unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }
}

pub const VIDEO_DURATION_OPTIONS: [u32; 2] = [3, 5];

/// Normalized file extension (lowercase without leading dot) from a file path, filename, or extension.
pub fn normalized_file_extension(path_or_ext: &str) -> String {
    let trimmed = path_or_ext.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let file_part = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    let ext = if let Some((_, after_dot)) = file_part.rsplit_once('.') {
        after_dot
    } else if !trimmed.contains(['/', '\\']) {
        file_part
    } else {
        ""
    };
    ext.trim().trim_start_matches('.').to_ascii_lowercase()
}

pub fn is_image_attachment(path_or_ext: &str) -> bool {
    matches!(
        normalized_file_extension(path_or_ext).as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "gif"
            | "bmp"
            | "heic"
            | "heif"
            | "tif"
            | "tiff"
            | "dcm"
            | "dicom"
    )
}

pub fn is_video_attachment(path_or_ext: &str) -> bool {
    matches!(
        normalized_file_extension(path_or_ext).as_str(),
        "mp4" | "mov" | "webm" | "mkv" | "m4v" | "avi"
    )
}

/// Supported driving reference video extensions for Motion Transfer and Character Swap.
pub fn is_supported_reference_video_extension(path_or_ext: &str) -> bool {
    matches!(
        normalized_file_extension(path_or_ext).as_str(),
        "mp4" | "mov" | "m4v" | "webm"
    )
}

pub fn is_audio_attachment(path_or_ext: &str) -> bool {
    matches!(
        normalized_file_extension(path_or_ext).as_str(),
        "wav" | "mp3" | "m4a" | "ogg" | "flac" | "aac"
    )
}

/// Dynamic per-model and per-harness capability matrix that drives composer gating,
/// model picker chips, media generation bars, and live duplex voice controls.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelCapabilities {
    pub text_in: bool,
    pub text_out: bool,
    pub image_in: bool,
    pub video_in_native: bool,
    pub video_via_tools: bool,
    pub audio_file_in: bool,
    pub audio_duplex_live: bool,
    pub image_gen: bool,
    pub video_gen: bool,
    #[serde(default)]
    pub video_edit: bool,
    pub tools: bool,
}

impl Default for ModelCapabilities {
    fn default() -> Self {
        Self::text_only()
    }
}

impl ModelCapabilities {
    pub const fn text_only() -> Self {
        Self {
            text_in: true,
            text_out: true,
            image_in: false,
            video_in_native: false,
            video_via_tools: false,
            audio_file_in: false,
            audio_duplex_live: false,
            image_gen: false,
            video_gen: false,
            video_edit: false,
            tools: false,
        }
    }

    pub fn supports_media_generation(&self) -> bool {
        self.video_gen || self.video_edit || self.image_gen
    }

    /// Returns true when the model accepts images directly (vision input or media reference frames).
    pub fn accepts_images(&self) -> bool {
        self.image_in || self.video_gen || self.video_edit || self.image_gen
    }

    /// Ordered composer media modes supported by this model (`Motion` and `Swap` appear only
    /// when `video_edit` is enabled).
    pub fn available_media_modes(&self) -> Vec<MediaGenMode> {
        let mut modes = Vec::new();
        if self.video_gen {
            modes.push(MediaGenMode::Video);
        }
        if self.video_edit {
            modes.push(MediaGenMode::Motion);
            modes.push(MediaGenMode::Swap);
        }
        if self.image_gen {
            modes.push(MediaGenMode::Image);
        }
        modes
    }

    /// Concise dynamic capability tags shown in the Model Picker and composer.
    pub fn tags(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.video_gen {
            out.push("Video Gen");
        }
        if self.video_edit {
            out.push("Motion / Swap");
        }
        if self.image_gen {
            out.push("Image Gen");
        }
        if self.audio_duplex_live {
            out.push("Duplex Live");
        }
        if self.video_in_native {
            out.push("Video");
        } else if self.video_via_tools {
            out.push("Video · Tools");
        }
        if self.image_in {
            out.push("Image");
        }
        if self.audio_file_in {
            out.push("Audio");
        }
        if self.tools {
            out.push("Tools");
        }
        out
    }

    /// Validates whether `path_or_ext` can be attached to the active model/harness.
    pub fn validate_attachment(&self, path_or_ext: &str) -> Result<AttachmentRoute, String> {
        if is_image_attachment(path_or_ext) {
            if self.accepts_images() {
                Ok(AttachmentRoute::Direct)
            } else {
                Err("This model doesn't accept images. Switch to a vision or media model.".into())
            }
        } else if is_video_attachment(path_or_ext) {
            if self.video_in_native {
                Ok(AttachmentRoute::Direct)
            } else if self.video_via_tools {
                Ok(AttachmentRoute::ViaTools)
            } else {
                Err(
                    "This model can't inspect video files. Switch to a multimodal model or local coding harness."
                        .into(),
                )
            }
        } else if is_audio_attachment(path_or_ext) {
            if self.audio_file_in {
                Ok(AttachmentRoute::Direct)
            } else {
                Err(
                    "This model doesn't accept audio files. Switch to an audio-capable model or use dictation."
                        .into(),
                )
            }
        } else if self.text_in {
            Ok(AttachmentRoute::Direct)
        } else {
            Err("This model doesn't accept text files.".into())
        }
    }

    /// Gates real-time full-duplex audio strictly to live duplex models.
    pub fn validate_live_duplex(&self) -> Result<(), String> {
        if self.audio_duplex_live {
            Ok(())
        } else {
            Err("Only live duplex models support real-time audio.".into())
        }
    }

    /// Quiet, human-readable labels for the non-invasive `Model Capabilities` footer beneath the composer.
    pub fn summary_labels(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.video_gen {
            out.push("Video");
        }
        if self.video_edit {
            out.push("Motion");
            out.push("Swap");
        }
        if self.image_gen {
            out.push("Image");
        }
        if self.audio_duplex_live {
            out.push("Duplex Voice");
        }
        if self.video_in_native && !self.video_gen {
            out.push("Video Input");
        } else if self.video_via_tools && !self.video_gen {
            out.push("Video Tools");
        }
        if self.image_in && !self.supports_media_generation() {
            out.push("Vision");
        }
        if self.audio_file_in && !self.audio_duplex_live {
            out.push("Audio");
        }
        if self.tools {
            out.push("Tools");
        }
        if out.is_empty() && self.text_in {
            out.push("Text");
        }
        out
    }

    /// Formats the quiet informational caption rendered below the composer card.
    pub fn capabilities_caption(&self) -> String {
        format!("Model Capabilities · {}", self.summary_labels().join(" · "))
    }
}

/// Action kinds offered inside the composer `+` popover menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposerPlusAction {
    AddPhotosAndFiles,
    AddReferenceImage,
    AddDrivingVideo,
    ImportSessions,
    NewGroup,
    SpawnBot,
    CreateVideo,
    MotionTransfer,
    CharacterSwap,
    CreateImage,
    TalkLive,
}

/// Static descriptor for a single row inside the composer `+` popover menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComposerPlusMenuItem {
    pub action: ComposerPlusAction,
    pub id_slug: &'static str,
    pub icon_path: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
}

/// Builds `(attach_and_workspace_actions, model_capability_actions)` strictly gated by `caps`.
pub fn composer_plus_menu_items(
    caps: &ModelCapabilities,
    include_spawn_bot: bool,
) -> (Vec<ComposerPlusMenuItem>, Vec<ComposerPlusMenuItem>) {
    let mut primary = vec![ComposerPlusMenuItem {
        action: ComposerPlusAction::AddPhotosAndFiles,
        id_slug: "add-files",
        icon_path: "icons/paperclip.svg",
        title: "Add photos & files",
        subtitle: "Upload from computer",
    }];

    if caps.image_in || caps.video_gen || caps.video_edit {
        primary.push(ComposerPlusMenuItem {
            action: ComposerPlusAction::AddReferenceImage,
            id_slug: "add-ref-image",
            icon_path: "icons/image.svg",
            title: "Add reference image",
            subtitle: "Character or first-frame image",
        });
    }

    if caps.video_edit {
        primary.push(ComposerPlusMenuItem {
            action: ComposerPlusAction::AddDrivingVideo,
            id_slug: "add-driving-video",
            icon_path: "icons/film.svg",
            title: "Add driving video",
            subtitle: "Performer video for Motion or Swap",
        });
    }

    primary.push(ComposerPlusMenuItem {
        action: ComposerPlusAction::ImportSessions,
        id_slug: "import-sessions",
        icon_path: "icons/folder.svg",
        title: "Import sessions",
        subtitle: "Bring chats from other tools",
    });

    primary.push(ComposerPlusMenuItem {
        action: ComposerPlusAction::NewGroup,
        id_slug: "new-group",
        icon_path: "icons/users.svg",
        title: "New Group",
        subtitle: "Collaborate with multiple Bots",
    });

    if include_spawn_bot {
        primary.push(ComposerPlusMenuItem {
            action: ComposerPlusAction::SpawnBot,
            id_slug: "spawn-bot",
            icon_path: "icons/bot.svg",
            title: "Spawn Bot",
            subtitle: "Create a specialist Bot",
        });
    }

    let mut capabilities = Vec::new();
    if caps.video_gen {
        capabilities.push(ComposerPlusMenuItem {
            action: ComposerPlusAction::CreateVideo,
            id_slug: "cap-video",
            icon_path: "icons/film.svg",
            title: "Create video",
            subtitle: "Generate a video clip",
        });
    }
    if caps.video_edit {
        capabilities.push(ComposerPlusMenuItem {
            action: ComposerPlusAction::MotionTransfer,
            id_slug: "cap-motion",
            icon_path: "icons/play.svg",
            title: "Motion transfer",
            subtitle: "Animate character from a video",
        });
        capabilities.push(ComposerPlusMenuItem {
            action: ComposerPlusAction::CharacterSwap,
            id_slug: "cap-swap",
            icon_path: "icons/users.svg",
            title: "Character swap",
            subtitle: "Swap character into a video",
        });
    }
    if caps.image_gen {
        capabilities.push(ComposerPlusMenuItem {
            action: ComposerPlusAction::CreateImage,
            id_slug: "cap-image",
            icon_path: "icons/image.svg",
            title: "Create image",
            subtitle: "Generate a still image",
        });
    }
    if caps.audio_duplex_live {
        capabilities.push(ComposerPlusMenuItem {
            action: ComposerPlusAction::TalkLive,
            id_slug: "cap-talk-live",
            icon_path: crate::theme::EIGNA_MARK_ICON_PATH,
            title: "Talk live",
            subtitle: "Real-time full-duplex voice",
        });
    }

    (primary, capabilities)
}

/// Returns true when a JSON `techniques` array includes a consented character motion or swap technique.
pub fn value_has_video_edit_technique(val: Option<&serde_json::Value>) -> bool {
    let Some(items) = val.and_then(|v| v.as_array()) else {
        return false;
    };
    items.iter().any(|entry| {
        entry.as_str().is_some_and(|raw| {
            matches!(
                raw.trim().to_ascii_lowercase().as_str(),
                "video_character_edit"
                    | "motion_transfer"
                    | "character_swap"
                    | "video_edit"
                    | "video_editing"
            )
        })
    })
}

/// Parses Eigna gateway `/v1/models` `capabilities` JSON together with model ID and business kind
/// so newly provisioned media/video, voice/duplex, and vision models adapt dynamically.
pub fn parse_eigna_model_capabilities(
    model_id: &str,
    business_or_kind: Option<&str>,
    caps_json: Option<&serde_json::Value>,
) -> ModelCapabilities {
    let mut caps = ModelCapabilities::text_only();
    let id = model_id.trim().to_ascii_lowercase();
    let biz = business_or_kind.unwrap_or("").trim().to_ascii_lowercase();

    let is_media_video = biz == "media"
        || biz == "video"
        || id == "media"
        || id.contains("-video")
        || id.contains("video-")
        || id.contains("_video")
        || id.ends_with("video")
        || id.contains("-media")
        || id.contains("media-")
        || id.contains("_media");
    let is_image_only = !is_media_video
        && (biz == "image"
            || id.contains("-image")
            || id.contains("image-")
            || id.contains("_image"));
    let is_duplex_voice = biz == "voice"
        || biz == "duplex"
        || biz == "realtime"
        || id.contains("duplex")
        || id.contains("realtime")
        || id.contains("-voice")
        || id.contains("voice-")
        || id.contains("_voice");
    let is_vision_vertical = biz == "healthcare"
        || biz == "medicine"
        || biz == "biomedicine"
        || biz == "vision"
        || id.contains("vision")
        || id.contains("radiology")
        || id.contains("xray")
        || id.contains("x-ray")
        || id.contains("vlm")
        || id.contains("multimodal")
        || id.contains("omni");

    if is_media_video {
        caps.video_gen = true;
        caps.image_gen = true;
        caps.image_in = true;
    } else if is_image_only {
        caps.image_gen = true;
        caps.image_in = true;
    }
    if is_duplex_voice {
        caps.audio_duplex_live = true;
        caps.audio_file_in = true;
    }
    if is_vision_vertical {
        caps.image_in = true;
        caps.tools = true;
    }
    if !is_media_video && !is_image_only && !is_duplex_voice {
        caps.tools = true;
    }

    if let Some(obj) = caps_json.and_then(|v| v.as_object()) {
        let bool_field = |key: &str| obj.get(key).and_then(|v| v.as_bool());

        if let Some(v) = bool_field("text_input") {
            caps.text_in = v;
        }
        if let Some(v) = bool_field("text_output") {
            caps.text_out = v;
        }

        let explicit_image_in = bool_field("image_input").or_else(|| bool_field("vision"));
        if let Some(v) = explicit_image_in {
            caps.image_in = v;
        }
        if let Some(v) = bool_field("video_input")
            .or_else(|| bool_field("video_in"))
            .or_else(|| bool_field("videoInNative"))
            .or_else(|| bool_field("videoIn"))
        {
            caps.video_in_native = v;
        }
        if let Some(v) = bool_field("video_via_tools") {
            caps.video_via_tools = v;
        }
        let explicit_audio_in = bool_field("audio_input");
        if let Some(v) = explicit_audio_in {
            caps.audio_file_in = v;
        }
        if let Some(v) = bool_field("audio_duplex")
            .or_else(|| bool_field("duplex_audio"))
            .or_else(|| bool_field("realtime_audio"))
        {
            caps.audio_duplex_live = v;
            if v && explicit_audio_in.is_none() {
                caps.audio_file_in = true;
            }
        }

        let explicit_image_gen = bool_field("image_generation");
        if let Some(v) = explicit_image_gen {
            caps.image_gen = v;
        }
        let explicit_video_gen = bool_field("video_generation");
        if let Some(v) = explicit_video_gen {
            caps.video_gen = v;
        }
        let explicit_video_edit = bool_field("video_edit")
            .or_else(|| bool_field("video_editing"))
            .or_else(|| bool_field("videoEdit"));
        let has_edit_technique = value_has_video_edit_technique(obj.get("techniques"))
            || bool_field("motion_transfer") == Some(true)
            || bool_field("character_swap") == Some(true);
        if let Some(v) = bool_field("tool_calling").or_else(|| bool_field("tools")) {
            caps.tools = v;
        }

        // Gateway fallback registry flags (`"image": bool`, `"video": bool`).
        if let Some(img) = bool_field("image") {
            if explicit_image_gen.is_none() {
                caps.image_gen = img;
            }
            if explicit_image_in.is_none() && img {
                caps.image_in = true;
            }
        }
        if let Some(vid) = bool_field("video") {
            if explicit_video_gen.is_none() {
                caps.video_gen = vid;
            }
            if explicit_image_in.is_none() && vid {
                caps.image_in = true;
            }
        }

        if let Some(v) = explicit_video_edit {
            caps.video_edit = v;
        } else if has_edit_technique || (caps.video_gen && caps.video_in_native) {
            caps.video_edit = true;
        }
        if caps.video_edit && explicit_image_in.is_none() {
            caps.image_in = true;
        }
    }

    caps
}

fn is_known_text_only_model_id(slug: &str) -> bool {
    let m = slug.trim().to_ascii_lowercase();
    m.starts_with("text-")
        || m.starts_with("o1-mini")
        || m.starts_with("gpt-3.5")
        || m.starts_with("deepseek")
        || m.starts_with("babbage")
        || m.starts_with("davinci")
        || (m.contains("coder") && !m.contains("vl") && !m.contains("vision"))
        || (m.starts_with("llama")
            && !m.contains("vision")
            && !m.contains("scout")
            && !m.contains("maverick"))
        || (m.starts_with("qwen")
            && !m.contains("vl")
            && !m.contains("omni")
            && !m.contains("vision"))
        || (m.starts_with("mistral") && !m.contains("pixtral") && !m.contains("vision"))
}

fn is_known_vision_model_id(slug: &str) -> bool {
    let m = slug.trim().to_ascii_lowercase();
    m.contains("vision")
        || m.contains("-vl")
        || m.contains("vl-")
        || m.contains("llava")
        || m.contains("bakllava")
        || m.contains("pixtral")
        || m.contains("moondream")
        || m.contains("minicpm-v")
        || m.contains("gemma3")
        || m.contains("gemma-3")
        || m.contains("omni")
}

fn apply_slug_capabilities(caps: &mut ModelCapabilities, raw_slug: &str) {
    let clean = raw_slug.trim().to_ascii_lowercase();
    let slug = clean.rsplit('/').next().unwrap_or(&clean);

    if slug.contains("realtime") || slug.contains("duplex") {
        caps.audio_duplex_live = true;
        caps.audio_file_in = true;
        caps.tools = true;
        return;
    }
    if slug.starts_with("sora") || slug.starts_with("veo") {
        caps.video_gen = true;
        caps.image_in = true;
        return;
    }
    if slug.starts_with("gpt-image") || slug.starts_with("dall-e") || slug.starts_with("imagen") {
        caps.image_gen = true;
        return;
    }
    if slug.starts_with("gemini") {
        caps.image_in = true;
        caps.video_in_native = true;
        caps.audio_file_in = true;
        caps.audio_duplex_live = slug.contains("live") || slug.contains("realtime");
        caps.tools = true;
        return;
    }
    if slug.starts_with("claude")
        || matches!(slug, "opus" | "sonnet" | "haiku" | "auto")
        || slug.starts_with("sonnet-")
        || slug.starts_with("opus-")
        || slug.starts_with("haiku-")
    {
        caps.image_in = true;
        caps.tools = true;
        return;
    }
    if is_known_text_only_model_id(slug) {
        caps.image_in = false;
        caps.video_in_native = false;
        caps.audio_file_in = false;
        caps.audio_duplex_live = false;
        return;
    }
    if slug.starts_with("gpt-4o")
        || slug.starts_with("gpt-4.1")
        || slug.starts_with("gpt-4-turbo")
        || slug.starts_with("gpt-4-vision")
        || slug.starts_with("gpt-5")
        || slug.starts_with("gpt-6")
        || slug.starts_with("o3")
        || slug.starts_with("o4")
        || is_known_vision_model_id(slug)
    {
        caps.image_in = true;
        caps.audio_file_in = slug.contains("audio") || slug.contains("omni");
        caps.tools = true;
    }
}

/// Pure capability resolver accepting an optional `~/.codex/models_cache.json` snapshot
/// (used directly in unit tests with recorded mock JSON and by `capabilities_for_model`).
pub fn capabilities_for_model_with_codex_cache(
    kind: EngineKind,
    model_id: &str,
    codex_cache_json: Option<&str>,
) -> ModelCapabilities {
    let mut caps = ModelCapabilities::text_only();
    match kind {
        EngineKind::Eigna | EngineKind::EignaLocal => {
            parse_eigna_model_capabilities(model_id, None, None)
        }
        EngineKind::Codex => {
            caps.video_via_tools = true;
            caps.tools = true;
            if let Some(mods) = codex_cache_json
                .and_then(|raw| parse_codex_model_input_modalities_from_cache_json(raw, model_id))
            {
                caps.text_in = mods.is_empty() || mods.iter().any(|m| m == "text");
                caps.image_in = mods.iter().any(|m| m == "image");
                caps.video_in_native = mods.iter().any(|m| m == "video");
                caps.audio_file_in = mods.iter().any(|m| m == "audio");
            } else {
                caps.image_in = !is_known_text_only_model_id(model_id);
            }
            caps
        }
        EngineKind::ClaudeCode => {
            caps.image_in = true;
            caps.video_via_tools = true;
            caps.tools = true;
            caps
        }
        EngineKind::GeminiCli => {
            caps.image_in = true;
            caps.video_in_native = true;
            caps.video_via_tools = true;
            caps.audio_file_in = true;
            caps.tools = true;
            caps
        }
        EngineKind::Antigravity => {
            let base = normalize_antigravity_base_model(model_id);
            caps.video_via_tools = true;
            caps.tools = true;
            apply_slug_capabilities(&mut caps, &base);
            caps.audio_duplex_live = false;
            caps
        }
        EngineKind::OpenCode | EngineKind::Cursor => {
            caps.video_via_tools = true;
            caps.tools = true;
            apply_slug_capabilities(&mut caps, model_id);
            caps.audio_duplex_live = false;
            caps
        }
        EngineKind::GoogleGemini => {
            apply_slug_capabilities(&mut caps, model_id);
            if model_id.trim().is_empty() {
                caps.image_in = true;
                caps.video_in_native = true;
                caps.audio_file_in = true;
                caps.tools = true;
            }
            caps
        }
        EngineKind::Anthropic => {
            caps.image_in = true;
            caps.tools = true;
            caps
        }
        EngineKind::OpenAi => {
            apply_slug_capabilities(&mut caps, model_id);
            caps.tools = !caps.image_gen && !caps.video_gen;
            caps
        }
        EngineKind::OpenRouter => {
            apply_slug_capabilities(&mut caps, model_id);
            caps
        }
        EngineKind::Ollama
        | EngineKind::LmStudio
        | EngineKind::Privatemode
        | EngineKind::OpenAiCompatible
        | EngineKind::Custom => {
            let m = model_id.trim().to_ascii_lowercase();
            if is_known_vision_model_id(&m) {
                caps.image_in = true;
            }
            if m.contains("duplex") || m.contains("realtime") {
                caps.audio_duplex_live = true;
                caps.audio_file_in = true;
            }
            caps
        }
    }
}

/// Resolves dynamic [`ModelCapabilities`] for `(kind, model_id)`.
/// For Codex in runtime builds, reads `input_modalities` dynamically from
/// `~/.codex/models_cache.json` (cached by file mtime).
pub fn capabilities_for_model(kind: EngineKind, model_id: &str) -> ModelCapabilities {
    #[cfg(not(test))]
    if kind == EngineKind::Codex {
        if let Some(meta) = lookup_local_codex_cache_meta(model_id) {
            if !meta.input_modalities.is_empty() {
                let mut caps = ModelCapabilities::text_only();
                caps.text_in = meta.input_modalities.iter().any(|m| m == "text");
                caps.image_in = meta.input_modalities.iter().any(|m| m == "image");
                caps.video_in_native = meta.input_modalities.iter().any(|m| m == "video");
                caps.audio_file_in = meta.input_modalities.iter().any(|m| m == "audio");
                caps.video_via_tools = true;
                caps.tools = true;
                return caps;
            }
        }
    }
    capabilities_for_model_with_codex_cache(kind, model_id, None)
}

fn default_true_auto_approve() -> bool {
    true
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
    pub speed_tier: SpeedTier,
    #[serde(default = "default_true_auto_approve")]
    pub auto_approve_permissions: bool,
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

/// Parses stdout from `agy models` (handling both tab-separated and space-aligned columns plus
/// spinner carriage-return prefixes), deduplicating suffixed effort variants into clean base IDs.
pub fn parse_agy_models_output(raw: &str) -> Vec<String> {
    let mut raw_ids = Vec::new();
    for line in raw.lines() {
        let after_cr = line.rsplit('\r').next().unwrap_or(line);
        let clean = crate::executor::strip_ansi_codes(after_cr);
        let trimmed = clean.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Fetching")
            || trimmed.starts_with("Available")
            || trimmed.starts_with("Error")
        {
            continue;
        }
        let id = trimmed.split_whitespace().next().unwrap_or_default().trim();
        if is_valid_cli_model_token(id) && (id.contains('-') || id.contains('/')) {
            push_unique_model(&mut raw_ids, id);
        }
    }
    let mut out = deduplicate_antigravity_models(&raw_ids);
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
    let mut cmd = Command::new(binary);
    crate::permissions::configure_background_command(&mut cmd);
    let mut child = cmd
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
            ("eigna-local", EngineKind::EignaLocal),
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
            speed_tier: SpeedTier::Standard,
            auto_approve_permissions: true,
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
    fn reasoning_effort_and_speed_tier_roundtrip_wire_values_and_defaults() {
        assert_eq!(ReasoningEffort::default(), ReasoningEffort::Medium);
        assert_eq!(SpeedTier::default(), SpeedTier::Standard);
        for (effort, wire, label) in [
            (ReasoningEffort::None, "none", "Off"),
            (ReasoningEffort::Low, "low", "Low"),
            (ReasoningEffort::Medium, "medium", "Medium"),
            (ReasoningEffort::High, "high", "High"),
            (ReasoningEffort::XHigh, "xhigh", "XHigh"),
            (ReasoningEffort::Max, "max", "Max"),
            (ReasoningEffort::Ultra, "ultra", "Ultra"),
        ] {
            assert_eq!(effort.wire_value(), wire);
            assert_eq!(effort.label(), label);
            assert_eq!(ReasoningEffort::from_wire(wire), Some(effort));
            let encoded = serde_json::to_string(&effort).unwrap();
            assert_eq!(encoded, format!("\"{wire}\""));
            let decoded: ReasoningEffort = serde_json::from_str(&encoded).unwrap();
            assert_eq!(decoded, effort);
        }
        assert_eq!(ReasoningEffort::Medium.short_label(3), "Medium");
        assert_eq!(ReasoningEffort::Medium.short_label(4), "Medium");
        assert_eq!(ReasoningEffort::Medium.short_label(5), "Med");
        assert_eq!(ReasoningEffort::Medium.short_label(6), "Med");
        assert_eq!(ReasoningEffort::XHigh.short_label(6), "XHigh");

        for (tier, wire, label, codex_tier, bolts) in [
            (SpeedTier::Standard, "standard", "Standard", None, 0),
            (SpeedTier::Fast, "fast", "Fast", Some("priority"), 1),
            (
                SpeedTier::Ultrafast,
                "ultrafast",
                "Ultrafast",
                Some("ultrafast"),
                2,
            ),
        ] {
            assert_eq!(tier.wire_value(), wire);
            assert_eq!(tier.label(), label);
            assert_eq!(tier.codex_service_tier(), codex_tier);
            assert_eq!(tier.bolt_count(), bolts);
            let encoded = serde_json::to_string(&tier).unwrap();
            assert_eq!(encoded, format!("\"{wire}\""));
            let decoded: SpeedTier = serde_json::from_str(&encoded).unwrap();
            assert_eq!(decoded, tier);
        }

        // Backward-compatible deserialization when reasoningEffort and speedTier are omitted.
        let legacy: AgentEngineBinding =
            serde_json::from_str(r#"{"agentId":"cw-general","modelOverride":"eigna-base"}"#)
                .unwrap();
        assert_eq!(legacy.reasoning_effort, ReasoningEffort::Medium);
        assert_eq!(legacy.speed_tier, SpeedTier::Standard);
    }

    #[test]
    fn reasoning_effort_normalized_positions_and_monotonic_interpolation() {
        // 3, 4, 5, and 6 stops always span cleanly from 0.0 to 1.0.
        let stops_3 = supported_efforts_for(EngineKind::Eigna, "eigna-base");
        assert!((effort_position_in_stops(ReasoningEffort::Low, &stops_3) - 0.0).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::Medium, &stops_3) - 0.5).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::High, &stops_3) - 1.0).abs() < 1e-6);

        let stops_4 = supported_efforts_for(EngineKind::Antigravity, "gemini-4-neon");
        assert!((effort_position_in_stops(ReasoningEffort::Low, &stops_4) - 0.0).abs() < 1e-6);
        assert!(
            (effort_position_in_stops(ReasoningEffort::Medium, &stops_4) - (1.0 / 3.0)).abs()
                < 1e-6
        );
        assert!(
            (effort_position_in_stops(ReasoningEffort::High, &stops_4) - (2.0 / 3.0)).abs() < 1e-6
        );
        assert!((effort_position_in_stops(ReasoningEffort::XHigh, &stops_4) - 1.0).abs() < 1e-6);

        let stops_5 = supported_efforts_for(EngineKind::ClaudeCode, "opus");
        assert!((effort_position_in_stops(ReasoningEffort::Low, &stops_5) - 0.0).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::Medium, &stops_5) - 0.25).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::High, &stops_5) - 0.5).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::XHigh, &stops_5) - 0.75).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::Max, &stops_5) - 1.0).abs() < 1e-6);

        let stops_6 = supported_efforts_for(EngineKind::Codex, "gpt-6.2-sol");
        assert!((effort_position_in_stops(ReasoningEffort::Low, &stops_6) - 0.0).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::Medium, &stops_6) - 0.2).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::High, &stops_6) - 0.4).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::XHigh, &stops_6) - 0.6).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::Max, &stops_6) - 0.8).abs() < 1e-6);
        assert!((effort_position_in_stops(ReasoningEffort::Ultra, &stops_6) - 1.0).abs() < 1e-6);

        // Endpoint and clamping invariants.
        assert!((interpolate_effort_position(0.0, 1.0, 0.0) - 0.0).abs() < 1e-6);
        assert!((interpolate_effort_position(0.0, 1.0, 1.0) - 1.0).abs() < 1e-6);
        assert!((interpolate_effort_position(0.0, 1.0, -0.5) - 0.0).abs() < 1e-6);
        assert!((interpolate_effort_position(0.0, 1.0, 1.5) - 1.0).abs() < 1e-6);

        // Ascending glide with ease_out_quint is strictly monotonic and reaches target.
        let ease = gpui::ease_out_quint();
        let mut prev = interpolate_effort_position(0.0, 1.0, ease(0.0));
        for step in 1..=10 {
            let t = step as f32 / 10.0;
            let cur = interpolate_effort_position(0.0, 1.0, ease(t));
            assert!(
                cur > prev,
                "expected ascending glide at t={t}: {cur} <= {prev}"
            );
            prev = cur;
        }
        assert!((prev - 1.0).abs() < 1e-6);

        // Descending glide with ease_out_quint is strictly monotonic and reaches target.
        let mut prev_desc = interpolate_effort_position(1.0, 0.2, ease(0.0));
        for step in 1..=10 {
            let t = step as f32 / 10.0;
            let cur = interpolate_effort_position(1.0, 0.2, ease(t));
            assert!(
                cur < prev_desc,
                "expected descending glide at t={t}: {cur} >= {prev_desc}"
            );
            prev_desc = cur;
        }
        assert!((prev_desc - 0.2).abs() < 1e-6);
    }

    #[test]
    fn supported_efforts_and_speed_tiers_match_measured_cli_scales_with_zero_off_stops() {
        // ZERO harnesses expose ReasoningEffort::None ("Off") and legacy None always clamps -> Low.
        for kind in EngineKind::ALL {
            let stops = supported_efforts_for(kind, "");
            assert!(!stops.is_empty(), "{kind:?} must expose effort stops");
            assert!(
                !stops.contains(&ReasoningEffort::None),
                "{kind:?} must never expose Off stop"
            );
            assert_eq!(stops[0], ReasoningEffort::Low);
            assert_eq!(
                clamp_effort_for(ReasoningEffort::None, kind, ""),
                ReasoningEffort::Low
            );
        }

        // Claude Code: 5 stops Low..Max (no Off, no Ultra).
        assert_eq!(
            supported_efforts_for(EngineKind::ClaudeCode, "opus"),
            vec![
                ReasoningEffort::Low,
                ReasoningEffort::Medium,
                ReasoningEffort::High,
                ReasoningEffort::XHigh,
                ReasoningEffort::Max,
            ]
        );

        // Codex flagships: 6 stops Low..Ultra vs gpt-6-luna / gpt-reserve: 5 stops Low..Max.
        for flagship in [
            "gpt-6.2-sol",
            "gpt-6.2-astra",
            "gpt-6.1-terra",
            "gpt-6.1-sol",
            "gpt-6-astra",
            "gpt-6-sol",
        ] {
            assert_eq!(
                supported_efforts_for(EngineKind::Codex, flagship),
                vec![
                    ReasoningEffort::Low,
                    ReasoningEffort::Medium,
                    ReasoningEffort::High,
                    ReasoningEffort::XHigh,
                    ReasoningEffort::Max,
                    ReasoningEffort::Ultra,
                ],
                "flagship Codex model {flagship}"
            );
        }
        for five_stop in ["gpt-6-luna", "gpt-reserve"] {
            assert_eq!(
                supported_efforts_for(EngineKind::Codex, five_stop),
                vec![
                    ReasoningEffort::Low,
                    ReasoningEffort::Medium,
                    ReasoningEffort::High,
                    ReasoningEffort::XHigh,
                    ReasoningEffort::Max,
                ],
                "5-stop Codex model {five_stop}"
            );
        }

        // Dynamic Codex cache JSON parsing for efforts and speed tiers.
        let mock_codex_cache = r#"{
            "models": [
                {
                    "slug": "gpt-6.2-sol",
                    "supported_reasoning_levels": [
                        {"effort": "low"}, {"effort": "medium"}, {"effort": "high"},
                        {"effort": "xhigh"}, {"effort": "max"}, {"effort": "ultra"}
                    ],
                    "additional_speed_tiers": ["fast", "ultrafast"],
                    "service_tiers": [
                        {"id": "priority", "name": "Fast"},
                        {"id": "ultrafast", "name": "Ultrafast"}
                    ]
                },
                {
                    "slug": "gpt-6.2-astra",
                    "supported_reasoning_levels": [
                        {"effort": "low"}, {"effort": "medium"}, {"effort": "high"},
                        {"effort": "xhigh"}, {"effort": "max"}, {"effort": "ultra"}
                    ],
                    "additional_speed_tiers": ["fast"],
                    "service_tiers": [{"id": "priority", "name": "Fast"}]
                },
                {
                    "slug": "gpt-7-custom",
                    "supported_reasoning_levels": [
                        {"effort": "low"}, {"effort": "high"}, {"effort": "max"}
                    ],
                    "additional_speed_tiers": [],
                    "service_tiers": []
                }
            ]
        }"#;
        assert_eq!(
            supported_efforts_for_with_codex_cache(
                EngineKind::Codex,
                "gpt-7-custom",
                Some(mock_codex_cache)
            ),
            vec![
                ReasoningEffort::Low,
                ReasoningEffort::High,
                ReasoningEffort::Max
            ]
        );
        assert_eq!(
            supported_speed_tiers_for_with_codex_cache(
                EngineKind::Codex,
                "gpt-6.2-sol",
                Some(mock_codex_cache)
            ),
            SpeedSupport::Selectable(vec![
                SpeedTier::Standard,
                SpeedTier::Fast,
                SpeedTier::Ultrafast
            ])
        );
        assert_eq!(
            supported_speed_tiers_for_with_codex_cache(
                EngineKind::Codex,
                "gpt-6.2-astra",
                Some(mock_codex_cache)
            ),
            SpeedSupport::Selectable(vec![SpeedTier::Standard, SpeedTier::Fast])
        );
        assert_eq!(
            supported_speed_tiers_for_with_codex_cache(
                EngineKind::Codex,
                "gpt-7-custom",
                Some(mock_codex_cache)
            ),
            SpeedSupport::None
        );

        // Antigravity: 4 stops for neon/hydrogen/orchestrators (NO Max/Ultra), 3 stops for carbon/claude.
        for four_stop in [
            "gemini-4-neon",
            "gemini-4-neon-low",
            "gemini-4-hydrogen",
            "gemini-pro-orchestrator-neon",
            "gemini-pro-orchestrator",
        ] {
            assert_eq!(
                supported_efforts_for(EngineKind::Antigravity, four_stop),
                vec![
                    ReasoningEffort::Low,
                    ReasoningEffort::Medium,
                    ReasoningEffort::High,
                    ReasoningEffort::XHigh,
                ]
            );
        }
        for three_stop in [
            "gemini-4-carbon",
            "gemini-4-carbon-high",
            "claude-opus-5-5",
            "claude-sonnet-5-5",
        ] {
            assert_eq!(
                supported_efforts_for(EngineKind::Antigravity, three_stop),
                vec![
                    ReasoningEffort::Low,
                    ReasoningEffort::Medium,
                    ReasoningEffort::High,
                ]
            );
        }

        // Eigna, OpenCode, Anthropic, OpenAI, and other engines.
        assert_eq!(
            supported_efforts_for(EngineKind::Eigna, "eigna-base"),
            vec![
                ReasoningEffort::Low,
                ReasoningEffort::Medium,
                ReasoningEffort::High,
            ]
        );
        assert_eq!(
            supported_speed_tiers_for(EngineKind::Eigna, "eigna-base"),
            SpeedSupport::AlwaysUltrafastDedicated
        );
        assert_eq!(
            supported_efforts_for(EngineKind::OpenCode, "opencode/claude-opus-5"),
            vec![
                ReasoningEffort::Low,
                ReasoningEffort::Medium,
                ReasoningEffort::High,
                ReasoningEffort::Max,
            ]
        );
        assert_eq!(
            supported_efforts_for(EngineKind::Anthropic, "claude-sonnet-4"),
            vec![
                ReasoningEffort::Low,
                ReasoningEffort::Medium,
                ReasoningEffort::High,
                ReasoningEffort::Max,
            ]
        );
        assert_eq!(
            supported_efforts_for(EngineKind::OpenAi, "gpt-4.1"),
            vec![
                ReasoningEffort::Low,
                ReasoningEffort::Medium,
                ReasoningEffort::High,
                ReasoningEffort::XHigh,
            ]
        );
        assert_eq!(
            supported_efforts_for(EngineKind::Ollama, "llama3.2"),
            vec![
                ReasoningEffort::Low,
                ReasoningEffort::Medium,
                ReasoningEffort::High,
            ]
        );

        // Cross-harness clamping (effort + speed tier).
        assert_eq!(
            clamp_effort_for(
                ReasoningEffort::Ultra,
                EngineKind::Antigravity,
                "gemini-4-neon"
            ),
            ReasoningEffort::XHigh
        );
        assert_eq!(
            clamp_effort_for(ReasoningEffort::Ultra, EngineKind::ClaudeCode, "opus"),
            ReasoningEffort::Max
        );
        assert_eq!(
            clamp_effort_for(ReasoningEffort::Ultra, EngineKind::Eigna, "eigna-base"),
            ReasoningEffort::High
        );
        assert_eq!(
            clamp_effort_for(
                ReasoningEffort::XHigh,
                EngineKind::Antigravity,
                "gemini-4-carbon"
            ),
            ReasoningEffort::High
        );
        assert_eq!(
            clamp_speed_tier_for(SpeedTier::Ultrafast, EngineKind::Codex, "gpt-6.2-sol"),
            SpeedTier::Ultrafast
        );
        assert_eq!(
            clamp_speed_tier_for(SpeedTier::Ultrafast, EngineKind::Codex, "gpt-6.2-astra"),
            SpeedTier::Fast
        );
        assert_eq!(
            clamp_speed_tier_for(SpeedTier::Ultrafast, EngineKind::Codex, "gpt-6-luna"),
            SpeedTier::Standard
        );
        assert_eq!(
            clamp_speed_tier_for(SpeedTier::Standard, EngineKind::Eigna, "eigna-base"),
            SpeedTier::Ultrafast
        );
        assert_eq!(
            clamp_speed_tier_for(SpeedTier::Fast, EngineKind::Antigravity, "gemini-4-neon"),
            SpeedTier::Standard
        );
    }

    #[test]
    fn antigravity_model_deduplication_and_cli_resolution() {
        let raw = vec![
            "gemini-4-neon-high".into(),
            "gemini-4-neon-xhigh".into(),
            "gemini-4-neon-medium".into(),
            "gemini-4-neon-low".into(),
            "gemini-4-carbon-medium".into(),
            "gemini-4-carbon-high".into(),
            "gemini-4-hydrogen-high".into(),
            "gemini-4-hydrogen-low".into(),
            "gemini-pro-orchestrator-neon".into(),
            "gemini-pro-orchestrator".into(),
            "claude-opus-5-5-low".into(),
            "claude-opus-5-5-high".into(),
            "claude-sonnet-5-5-medium".into(),
        ];
        assert_eq!(
            deduplicate_antigravity_models(&raw),
            vec![
                "gemini-4-neon",
                "gemini-4-carbon",
                "gemini-4-hydrogen",
                "gemini-pro-orchestrator-neon",
                "gemini-pro-orchestrator",
                "claude-opus-5-5",
                "claude-sonnet-5-5",
            ]
        );

        assert_eq!(
            resolve_antigravity_cli_model("gemini-4-neon", ReasoningEffort::XHigh),
            "gemini-4-neon-xhigh"
        );
        assert_eq!(
            resolve_antigravity_cli_model("gemini-4-neon", ReasoningEffort::Ultra),
            "gemini-4-neon-xhigh"
        );
        assert_eq!(
            resolve_antigravity_cli_model("gemini-4-neon-low", ReasoningEffort::High),
            "gemini-4-neon-high"
        );
        assert_eq!(
            resolve_antigravity_cli_model("gemini-4-carbon", ReasoningEffort::XHigh),
            "gemini-4-carbon-high"
        );
        assert_eq!(
            resolve_antigravity_cli_model("claude-opus-5-5", ReasoningEffort::Medium),
            "claude-opus-5-5-medium"
        );
        assert_eq!(
            resolve_antigravity_cli_model("gemini-pro-orchestrator-neon", ReasoningEffort::XHigh),
            "gemini-pro-orchestrator-neon"
        );
        assert_eq!(
            resolve_antigravity_cli_model("gemini-pro-orchestrator", ReasoningEffort::High),
            "gemini-pro-orchestrator"
        );
    }

    #[test]
    fn openbot_provider_picker_shows_base_url_only_for_local_or_custom_providers() {
        assert_eq!(EngineKind::CONNECT_PROVIDERS.len(), 9);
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
            EngineKind::EignaLocal,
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
            EngineKind::EignaLocal.default_endpoint(),
            Some("http://127.0.0.1:8400/v1")
        );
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
        // Recorded stdout from `agy models` (both space-aligned with spinner \r and tab-separated)
        let agy_stdout = "\
\r⠋ Fetching available models...\rgemini-4-neon-high             Gemini 4 Neon (High)\n\
gemini-4-neon-xhigh            Gemini 4 Neon (XHigh)\n\
gemini-4-neon-medium\tGemini 4 Neon (Medium)\n\
gemini-4-carbon-medium\tGemini 4 Carbon (Medium)\n\
gemini-pro-orchestrator-neon   Orchestrator (Neon)\n\
claude-opus-5-5-high\tClaude Opus 5.5 (High)\n\
claude-opus-5-5-low\tClaude Opus 5.5 (Low)\n";
        assert_eq!(
            parse_agy_models_output(agy_stdout),
            vec![
                "gemini-4-neon",
                "gemini-4-carbon",
                "gemini-pro-orchestrator-neon",
                "claude-opus-5-5",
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

    #[test]
    fn resolves_dynamic_model_capabilities_across_eigna_codex_claude_gemini_and_text_only() {
        // 1. Eigna Media / Video from explicit capabilities JSON and from fallback flags / naming.
        let explicit_media = serde_json::json!({
            "text_input": true,
            "text_output": true,
            "image_input": true,
            "video_input": false,
            "video_via_tools": false,
            "audio_input": false,
            "audio_duplex": false,
            "image_generation": true,
            "video_generation": true,
            "tool_calling": false
        });
        let media_caps =
            parse_eigna_model_capabilities("acme-studio-v1", Some("media"), Some(&explicit_media));
        assert!(media_caps.video_gen);
        assert!(media_caps.image_gen);
        assert!(media_caps.image_in);
        assert!(!media_caps.audio_duplex_live);
        assert!(media_caps.tags().contains(&"Video Gen"));
        assert!(media_caps.tags().contains(&"Image Gen"));
        assert!(media_caps.tags().contains(&"Image"));

        // Newly provisioned org video model with zero capabilities JSON auto-detects video/image gen.
        let auto_org_video = parse_eigna_model_capabilities("acme-video-v2", Some("media"), None);
        assert!(auto_org_video.video_gen);
        assert!(auto_org_video.image_gen);
        assert!(auto_org_video.image_in);

        // Fallback gateway flags `{"image": true, "video": true}` map cleanly.
        let fallback_flags = serde_json::json!({"image": true, "video": true});
        let fallback_media =
            parse_eigna_model_capabilities("org-custom-1", None, Some(&fallback_flags));
        assert!(fallback_media.video_gen);
        assert!(fallback_media.image_gen);
        assert!(fallback_media.image_in);

        // Eigna Duplex Voice enables audio_duplex_live + audio_file_in.
        let duplex_caps = parse_eigna_model_capabilities("eigna-voice-duplex", Some("voice"), None);
        assert!(duplex_caps.audio_duplex_live);
        assert!(duplex_caps.audio_file_in);
        assert!(!duplex_caps.video_gen);
        assert!(duplex_caps.tags().contains(&"Duplex Live"));
        assert!(duplex_caps.validate_live_duplex().is_ok());

        // Eigna Healthcare vision model accepts images without exposing duplex or video gen.
        let health_caps = parse_eigna_model_capabilities(
            "clinic-radiology-v1",
            Some("healthcare"),
            Some(&serde_json::json!({"image": false, "video": false})),
        );
        assert!(health_caps.image_in);
        assert!(!health_caps.video_gen);
        assert!(!health_caps.image_gen);
        assert!(!health_caps.audio_duplex_live);

        // Eigna Base with gateway `{"image": false, "video": false}` is text + tools only.
        let base_caps = parse_eigna_model_capabilities(
            "eigna-base",
            Some("base"),
            Some(&serde_json::json!({"image": false, "video": false})),
        );
        assert!(base_caps.text_in && base_caps.text_out && base_caps.tools);
        assert!(!base_caps.image_in);
        assert!(!base_caps.video_gen);
        assert!(!base_caps.audio_duplex_live);

        // 2. Codex CLI parses `input_modalities` dynamically from `~/.codex/models_cache.json`.
        let codex_cache = r#"{
            "models": [
                {
                    "slug": "gpt-6.2-sol",
                    "input_modalities": ["text", "image"]
                },
                {
                    "slug": "gpt-text-only",
                    "input_modalities": ["text"]
                }
            ]
        }"#;
        let codex_vision = capabilities_for_model_with_codex_cache(
            EngineKind::Codex,
            "gpt-6.2-sol",
            Some(codex_cache),
        );
        assert!(codex_vision.image_in);
        assert!(codex_vision.video_via_tools);
        assert!(!codex_vision.video_in_native);
        assert!(codex_vision.tools);
        assert!(!codex_vision.audio_duplex_live);
        assert!(codex_vision.tags().contains(&"Video · Tools"));

        let codex_text = capabilities_for_model_with_codex_cache(
            EngineKind::Codex,
            "gpt-text-only",
            Some(codex_cache),
        );
        assert!(!codex_text.image_in);
        assert!(codex_text.video_via_tools);
        assert!(codex_text.tools);

        // 3. Claude Code supports images + video via tools, never live duplex.
        let claude = capabilities_for_model(EngineKind::ClaudeCode, "claude-opus-4-6");
        assert!(claude.image_in);
        assert!(!claude.video_in_native);
        assert!(claude.video_via_tools);
        assert!(!claude.audio_duplex_live);
        assert!(claude.tools);
        assert!(claude.tags().contains(&"Video · Tools"));

        // 4. Gemini multimodal supports native video + image + audio input.
        let gemini = capabilities_for_model(EngineKind::GoogleGemini, "gemini-2.5-pro");
        assert!(gemini.image_in);
        assert!(gemini.video_in_native);
        assert!(gemini.audio_file_in);
        assert!(!gemini.video_via_tools);
        assert!(!gemini.audio_duplex_live);
        assert!(gemini.tags().contains(&"Video"));

        // 5. Text-only local model rejects image, video, audio, and duplex.
        let text_only = capabilities_for_model(EngineKind::Ollama, "llama3.2");
        assert!(!text_only.image_in);
        assert!(!text_only.video_in_native);
        assert!(!text_only.video_via_tools);
        assert!(!text_only.audio_file_in);
        assert!(!text_only.audio_duplex_live);
    }

    #[test]
    fn enforces_attachment_and_duplex_gating_rules() {
        let text_only = ModelCapabilities::text_only();
        assert_eq!(
            text_only.validate_attachment("notes.md"),
            Ok(AttachmentRoute::Direct)
        );
        let img_err = text_only.validate_attachment("/tmp/photo.png").unwrap_err();
        assert!(img_err.contains("doesn't accept images"));
        let vid_err = text_only.validate_attachment("demo.mp4").unwrap_err();
        assert!(vid_err.contains("video"));
        let aud_err = text_only.validate_attachment("clip.wav").unwrap_err();
        assert!(aud_err.contains("audio"));
        let dup_err = text_only.validate_live_duplex().unwrap_err();
        assert_eq!(dup_err, "Only live duplex models support real-time audio.");

        // Claude Code routes video via local shell/ffmpeg tools, images directly.
        let claude = capabilities_for_model(EngineKind::ClaudeCode, "sonnet");
        assert_eq!(
            claude.validate_attachment("frame.webp"),
            Ok(AttachmentRoute::Direct)
        );
        assert_eq!(
            claude.validate_attachment("recording.MOV"),
            Ok(AttachmentRoute::ViaTools)
        );
        assert!(claude.validate_live_duplex().is_err());

        // Gemini accepts video and audio directly.
        let gemini = capabilities_for_model(EngineKind::GoogleGemini, "gemini-2.5-flash");
        assert_eq!(
            gemini.validate_attachment("reel.mp4"),
            Ok(AttachmentRoute::Direct)
        );
        assert_eq!(
            gemini.validate_attachment("memo.m4a"),
            Ok(AttachmentRoute::Direct)
        );

        // Video aspect preset mapping.
        assert_eq!(VideoAspectPreset::Portrait9x16.wire_size(), "480x832");
        assert_eq!(VideoAspectPreset::Landscape16x9.wire_size(), "832x480");
        assert_eq!(VideoAspectPreset::Hd720p16x9.wire_size(), "1280x720");
        assert_eq!(VideoAspectPreset::Hd720p9x16.wire_size(), "720x1280");
        assert_eq!(VideoAspectPreset::badge_for_size("480x832"), "9:16");

        // Radiology DICOM attachments (.dcm / .dicom) are accepted by vision/radiology models
        // and blocked cleanly on text-only models.
        assert!(is_image_attachment("chest_pa.dcm"));
        assert!(is_image_attachment("/studies/scan_001.DICOM"));
        let xray_caps = parse_eigna_model_capabilities("xray-demo", None, None);
        assert!(xray_caps.image_in);
        assert_eq!(
            xray_caps.validate_attachment("chest_pa.dcm"),
            Ok(AttachmentRoute::Direct)
        );
        assert_eq!(
            xray_caps.validate_attachment("/studies/scan_001.dicom"),
            Ok(AttachmentRoute::Direct)
        );
        assert!(text_only
            .validate_attachment("chest_pa.dcm")
            .unwrap_err()
            .contains("doesn't accept images"));
        assert!(text_only
            .validate_attachment("study.dicom")
            .unwrap_err()
            .contains("doesn't accept images"));
    }

    #[test]
    fn parses_video_edit_capabilities_and_gates_motion_and_swap_modes() {
        // Explicit `video_edit: true` exposes Video, Motion, Swap, and Image.
        let explicit = parse_eigna_model_capabilities(
            "studio-media-v2",
            Some("media"),
            Some(&serde_json::json!({
                "video_generation": true,
                "image_generation": true,
                "image_input": true,
                "video_edit": true
            })),
        );
        assert!(explicit.video_edit);
        assert!(explicit.supports_media_generation());
        assert!(explicit.tags().contains(&"Motion / Swap"));
        assert_eq!(
            explicit.available_media_modes(),
            vec![
                MediaGenMode::Video,
                MediaGenMode::Motion,
                MediaGenMode::Swap,
                MediaGenMode::Image
            ]
        );

        // Inferred `video_edit` when `video_gen && video_in` (supporting both `video_input` and `video_in`).
        let inferred_from_video_in = parse_eigna_model_capabilities(
            "org-studio-edit",
            None,
            Some(&serde_json::json!({
                "video_generation": true,
                "video_in": true
            })),
        );
        assert!(inferred_from_video_in.video_gen);
        assert!(inferred_from_video_in.video_in_native);
        assert!(inferred_from_video_in.video_edit);
        assert!(inferred_from_video_in.image_in);
        assert_eq!(
            inferred_from_video_in.available_media_modes(),
            vec![
                MediaGenMode::Video,
                MediaGenMode::Motion,
                MediaGenMode::Swap
            ]
        );

        // Inferred `video_edit` from `techniques` list (`video_character_edit`, `motion_transfer`, `character_swap`).
        for tech in ["video_character_edit", "motion_transfer", "character_swap"] {
            let tech_caps = parse_eigna_model_capabilities(
                "org-char-v1",
                None,
                Some(&serde_json::json!({
                    "techniques": [tech]
                })),
            );
            assert!(tech_caps.video_edit, "expected video_edit for {tech}");
            assert_eq!(
                tech_caps.available_media_modes(),
                vec![MediaGenMode::Motion, MediaGenMode::Swap]
            );
        }

        // Explicit `video_edit: false` overrides `video_gen && video_input` and `techniques`.
        let disabled = parse_eigna_model_capabilities(
            "studio-video-only",
            Some("media"),
            Some(&serde_json::json!({
                "video_generation": true,
                "video_input": true,
                "video_edit": false,
                "techniques": ["motion_transfer"]
            })),
        );
        assert!(!disabled.video_edit);
        assert_eq!(
            disabled.available_media_modes(),
            vec![MediaGenMode::Video, MediaGenMode::Image]
        );

        // Standard text/code models stay 100% clean (no Motion/Swap pills).
        let text_caps = parse_eigna_model_capabilities("eigna-base", Some("base"), None);
        assert!(!text_caps.video_edit);
        assert!(text_caps.available_media_modes().is_empty());

        // Wire mode mapping & supported reference video extensions.
        assert_eq!(MediaGenMode::Video.video_wire_mode(), None);
        assert_eq!(MediaGenMode::Motion.video_wire_mode(), Some("animate"));
        assert_eq!(MediaGenMode::Swap.video_wire_mode(), Some("replace"));
        assert_eq!(MediaGenMode::Image.video_wire_mode(), None);
        assert!(is_supported_reference_video_extension("dance.MP4"));
        assert!(is_supported_reference_video_extension("/tmp/clip.mov"));
        assert!(is_supported_reference_video_extension("take.webm"));
        assert!(!is_supported_reference_video_extension("notes.txt"));
        assert!(!is_supported_reference_video_extension("movie.avi"));
    }
}
