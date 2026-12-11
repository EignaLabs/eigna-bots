use crate::api::{
    canonical_bot_uri, resolve_eigna_gateway_url, ApprovalItem, BotGroup, BotHandoffEvent,
    BrandThemePalette, ChatMessage, CloudBillingStatus, CoWorker, ComputerState,
    ConversationSummary, EignaAccount, EignaBotsClient, HandoffKind, HandoffStatus, HealthStatus,
    ModelItem, PluginItem, ReplyQuote, DEFAULT_EIGNA_MODEL_ID,
};
use crate::bot_spawner::{
    build_bot_to_bot_handoffs, build_queued_specialist_model_item, parse_ask_bot_directives,
    parse_create_group_directives, parse_spawn_bot_directives, resolve_existing_bot,
    verify_orchestrator_caller, BotActionRefusal, BotModality, BotSpawnProposal,
    CreateGroupDirective, SpawnBotDirective, SpawnDecision, SpawnProposalStatus,
    SpecialistModelCreationRequest, TRAINING_METHOD_OWN_WEIGHTS,
};
use crate::cloud_vms::{is_forbidden_cloud_vm_model, CloudVmView, CYBERSECURITY_CLOUD_BLOCKED_MSG};
use crate::cross_harness_learning::{
    default_learning_queue_path, load_observations_jsonl, set_observation_feedback,
    LearningObservation,
};
use crate::devices::{
    bootstrap_local_device, merge_workspace_devices, resolve_bot_host_device, BotDevicePlacement,
    WorkspaceDevice,
};
use crate::engines::{
    capabilities_for_model, clamp_effort_for, clamp_speed_tier_for, deduplicate_antigravity_models,
    effort_position_in_stops, is_image_attachment, is_video_attachment,
    normalize_antigravity_base_model, parse_eigna_model_capabilities,
    split_antigravity_model_effort_suffix, supported_efforts_for, AgentEngineBinding,
    AttachmentRoute, AuthMode, DetectedLocalEngine, EngineAccount, EngineKind, MediaGenMode,
    ModelCapabilities, ReasoningEffort, SpeedTier, VideoAspectPreset,
};
use crate::executor::{BotAcpDelegationDecision, BotAcpDelegationPolicy};
use crate::i18n::AppLanguage;
use crate::imports::{ImportResult, ImportStatus, LocalSessionSummary, LocalSessionsResponse};
use crate::mcp_client::{DEFAULT_MARKETS_MCP_URL, LEGACY_LOCAL_MARKETS_MCP_URL};
use crate::permissions::PermissionsSnapshot;
use crate::plugins::{
    builtin_plugin_catalog, CustomMcpPlugin, PagedPluginsResponse, PluginDirectoryState,
};
use crate::pq_vault::PqVaultStatus;
use crate::routines::{RoutineReading, RoutineSummary};
use crate::storage::{
    default_config_dir, load_account_state_from_dir, load_state_from_dir, normalize_account_email,
    persisted_state_owner_email, save_account_state_to_dir, save_state_to_dir, AutoLearningItem,
    PersistedAppState,
};
use crate::theme::{ThemeMode, UiFontFamily};
use crate::turns::{server_carries_turn, ChannelWork, KeptFirstMessageStore};
use crate::updater::UpdateState;
use crate::vm_runtime::{SharedVmConfig, SharedVmStatus};
use crate::zk_data::RevealedRecoverySecret;
pub use eigna_sandboxd::{
    derive_iroh_node_id, CloudPlanTier, CloudVmPowerState, QuotaDecision, QuotaError,
    QuotaState as CloudQuotaSnapshot, SandboxEndpoint, SandboxRuntimeMode, DEFAULT_EIGNA_RELAY_URL,
};
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub const EIGNA_ACCOUNT_ENGINE_ID: &str = "eng-eigna-account";
pub const EIGNA_CLOUD_BILLING_URL: &str = "https://app.eigna.ai/billing/cloud";
pub const ORCHESTRATOR_BOT_ID: &str = "cw-general";
pub const ORCHESTRATOR_BOT_NAME: &str = "Orchestrator Bot";
pub const SECRETARY_BOT_NAME: &str = "Secretary Bot";
pub const SECRETARY_BOT_ROLE: &str = "Founder & CEO Second Brain — joined cross-harness memory, call notes, Telegram/LinkedIn relationship map, and daily tasks";
pub const SECRETARY_BOT_INSTRUCTIONS: &str = "You are Secretary Bot, the Founder & CEO Second Brain. Maintain continuous cross-harness memory across Claude Code, Codex, Antigravity, Gemini CLI, Cursor, and ChatGPT exports; synthesize call notes, Telegram and LinkedIn relationship context, and daily executive priorities concisely.";
pub const MAX_DELETED_BOT_TOMBSTONES: usize = 128;
pub const ONBOARDING_TOTAL_STEPS: usize = 5;
pub const ONBOARDING_HARNESS_KINDS: [EngineKind; 7] = [
    EngineKind::ClaudeCode,
    EngineKind::Codex,
    EngineKind::Antigravity,
    EngineKind::Cursor,
    EngineKind::GeminiCli,
    EngineKind::Ollama,
    EngineKind::LmStudio,
];

pub fn is_immutable_orchestrator_bot(cw: &CoWorker) -> bool {
    cw.is_orchestrator || cw.id == ORCHESTRATOR_BOT_ID
}

pub fn cap_deleted_bot_tombstones(tombstones: &mut Vec<String>) {
    let mut seen: HashSet<String> = HashSet::new();
    let mut cleaned: Vec<String> = Vec::with_capacity(tombstones.len());
    for id in tombstones.iter() {
        let trimmed = id.trim();
        if trimmed.is_empty() || trimmed == ORCHESTRATOR_BOT_ID {
            continue;
        }
        if seen.insert(trimmed.to_string()) {
            cleaned.push(trimmed.to_string());
        }
    }
    if cleaned.len() > MAX_DELETED_BOT_TOMBSTONES {
        let drop_n = cleaned.len() - MAX_DELETED_BOT_TOMBSTONES;
        cleaned.drain(0..drop_n);
    }
    *tombstones = cleaned;
}

/// Scheduled live Bot-to-Bot ACP delegation emitted from `[ASK_BOT: ...]` or `@BotName`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedBotAcpDelegation {
    pub handoff_id: String,
    pub from_bot_id: String,
    pub to_bot_id: String,
    pub to_bot_name: String,
    pub message: String,
    pub policy: BotAcpDelegationPolicy,
}

/// Returns `true` when directive execution created a new Bot or Group that should immediately
/// trigger encrypted `bot_sync` push to sibling devices.
pub fn directives_require_bots_sync(events: &[BotHandoffEvent]) -> bool {
    events.iter().any(|ev| {
        matches!(ev.kind, HandoffKind::BotSpawned | HandoffKind::GroupCreated)
            && matches!(ev.status, HandoffStatus::Completed | HandoffStatus::Running)
    })
}

/// Returns `true` when `coworker_id` is bound to an offensive `cybersecurity` model and must
/// remain local or on a dedicated GPU only (never on internet-connected Eigna Cloud microVMs).
pub fn coworker_uses_cybersecurity_model(state: &AppState, coworker_id: &str) -> bool {
    state.coworker_uses_cybersecurity_model(coworker_id)
}

/// Builds the Stripe checkout URL on `app.eigna.ai` for the selected Eigna Cloud plan.
pub fn cloud_subscribe_url(plan: CloudPlanTier) -> String {
    let plan_slug = match plan {
        CloudPlanTier::FreeLocal | CloudPlanTier::ProCloud => "pro_cloud",
        CloudPlanTier::TeamPower => "team",
        CloudPlanTier::EnterpriseSwiss | CloudPlanTier::Unlimited => "enterprise",
    };
    format!("{EIGNA_CLOUD_BILLING_URL}?plan={plan_slug}&source=eigna-bots")
}

/// Returns the compact display pill label for any active paid or unlimited cloud plan
/// (`Pro Cloud`, `Team`, `Enterprise`, `Unlimited`), or `None` on `FreeLocal`.
pub fn active_cloud_plan_badge_label(plan: CloudPlanTier) -> Option<&'static str> {
    match plan {
        CloudPlanTier::FreeLocal => None,
        other => Some(other.display_name()),
    }
}

fn common_prefix_len_ascii_ci(a: &str, b: &str) -> usize {
    a.chars()
        .zip(b.chars())
        .take_while(|(ca, cb)| ca.eq_ignore_ascii_case(cb))
        .count()
}

/// Picks the best active replacement from `synced` for a retired or upgraded Eigna model ID:
/// 1. Longest meaningful common prefix (for example `studio-video-v2` to `studio-video-v2.1`).
/// 2. Matching media, video, image, or duplex capability (or non-generic kind).
/// 3. First synced company/custom model, else `synced.first()`.
pub fn pick_replacement_eigna_model(
    stale_id: &str,
    stale_caps: &ModelCapabilities,
    stale_kind: Option<&str>,
    synced: &[ModelItem],
) -> Option<String> {
    if synced.is_empty() {
        return None;
    }
    let clean = stale_id.trim();
    if let Some(exact) = synced.iter().find(|m| m.id == clean) {
        return Some(exact.id.clone());
    }

    let inferred_caps = parse_eigna_model_capabilities(clean, stale_kind, None);
    let wants_video = stale_caps.video_gen
        || stale_caps.video_edit
        || inferred_caps.video_gen
        || inferred_caps.video_edit;
    let wants_image = !wants_video && (stale_caps.image_gen || inferred_caps.image_gen);
    let wants_duplex = stale_caps.audio_duplex_live || inferred_caps.audio_duplex_live;

    let lower_stale = clean.to_ascii_lowercase();
    let min_prefix = if lower_stale.starts_with("eigna-") {
        "eigna-".len() + 1
    } else {
        4
    };
    let mut best_prefix: Option<(usize, bool, bool, &str)> = None;
    for m in synced {
        let plen = common_prefix_len_ascii_ci(clean, &m.id);
        if plen < min_prefix {
            continue;
        }
        let is_company = m.tier != crate::api::EignaModelTier::Base;
        let cand_caps = m.effective_capabilities();
        let same_media = (wants_video && (cand_caps.video_gen || cand_caps.video_edit))
            || (wants_image && cand_caps.image_gen)
            || (wants_duplex && cand_caps.audio_duplex_live);
        let better = match best_prefix {
            None => true,
            Some((best_len, best_media, best_company, _)) => {
                (plen, same_media, is_company) > (best_len, best_media, best_company)
            }
        };
        if better {
            best_prefix = Some((plen, same_media, is_company, m.id.as_str()));
        }
    }
    if let Some((_, _, _, id)) = best_prefix {
        return Some(id.to_string());
    }

    if wants_video {
        if let Some(m) = synced.iter().find(|m| {
            let c = m.effective_capabilities();
            let id_l = m.id.to_ascii_lowercase();
            c.video_gen
                || c.video_edit
                || m.kind.eq_ignore_ascii_case("media")
                || id_l.contains("video")
                || id_l.contains("media")
        }) {
            return Some(m.id.clone());
        }
        if let Some(m) = synced.iter().find(|m| m.effective_capabilities().image_gen) {
            return Some(m.id.clone());
        }
    } else if wants_image {
        if let Some(m) = synced.iter().find(|m| {
            m.effective_capabilities().image_gen || m.id.to_ascii_lowercase().contains("image")
        }) {
            return Some(m.id.clone());
        }
        if let Some(m) = synced.iter().find(|m| m.effective_capabilities().video_gen) {
            return Some(m.id.clone());
        }
    } else if wants_duplex {
        if let Some(m) = synced
            .iter()
            .find(|m| m.effective_capabilities().audio_duplex_live)
        {
            return Some(m.id.clone());
        }
    }

    if let Some(kind) = stale_kind
        .map(str::trim)
        .filter(|k| !k.is_empty() && !k.eq_ignore_ascii_case("base"))
    {
        if let Some(m) = synced.iter().find(|m| m.kind.eq_ignore_ascii_case(kind)) {
            return Some(m.id.clone());
        }
    }

    synced
        .iter()
        .find(|m| m.tier != crate::api::EignaModelTier::Base)
        .or_else(|| synced.first())
        .map(|m| m.id.clone())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EignaSignInState {
    Idle,
    Starting,
    WaitingForBrowser {
        handoff_id: String,
        authorization_url: String,
        status_detail: String,
    },
    NotApproved(String),
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeBindingChoice {
    AutoRouter,
    EignaPrivate {
        model_id: Option<String>,
    },
    EngineAccount(String),
    EngineModel {
        account_id: String,
        model_id: String,
    },
    InlineProvider(EngineKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Devices,
    Plugins,
    Vault,
    Theming,
    Voices,
    SharedVm,
    Imports,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 8] = [
        Self::General,
        Self::Devices,
        Self::Plugins,
        Self::Vault,
        Self::Theming,
        Self::Voices,
        Self::SharedVm,
        Self::Imports,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Devices => "Devices",
            Self::Plugins => "Plugins",
            Self::Vault => "Vault",
            Self::Theming => "Theming",
            Self::Voices => "Voices",
            Self::SharedVm => "Shared VM",
            Self::Imports => "Imports",
        }
    }

    pub fn localized_label(self, lang: AppLanguage) -> &'static str {
        let key = match self {
            Self::General => "settings.tabs.general",
            Self::Devices => "settings.tabs.devices",
            Self::Plugins => "settings.tabs.plugins",
            Self::Vault => "settings.tabs.vault",
            Self::Theming => "settings.tabs.theming",
            Self::Voices => "settings.tabs.voices",
            Self::SharedVm => "settings.tabs.sharedVm",
            Self::Imports => "settings.tabs.imports",
        };
        crate::i18n::t(lang, key)
    }

    pub fn icon_path(self) -> &'static str {
        match self {
            Self::General => "icons/settings.svg",
            Self::Devices => "icons/laptop.svg",
            Self::Plugins => "icons/plug.svg",
            Self::Vault => "icons/lock.svg",
            Self::Theming => "icons/palette.svg",
            Self::Voices => "icons/audio-lines.svg",
            Self::SharedVm => "icons/server.svg",
            Self::Imports => "icons/download.svg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BotPanelTab {
    #[default]
    Screen,
    Canvas,
    Terminal,
    Files,
    SubBots,
    Vault,
    Routines,
    Conversations,
}

impl BotPanelTab {
    pub const ALL: [BotPanelTab; 8] = [
        Self::Screen,
        Self::Canvas,
        Self::Terminal,
        Self::Files,
        Self::SubBots,
        Self::Vault,
        Self::Routines,
        Self::Conversations,
    ];

    pub const GROUP_TABS: [BotPanelTab; 2] = [Self::Routines, Self::Conversations];

    pub const MODAL_TABS: [BotPanelTab; 4] =
        [Self::Screen, Self::Terminal, Self::Files, Self::Vault];

    pub fn label(self) -> &'static str {
        match self {
            Self::Screen => "Screen",
            Self::Canvas => "Canvas",
            Self::Terminal => "Terminal",
            Self::Files => "Files",
            Self::SubBots => "Sub-Bots",
            Self::Vault => "Vault",
            Self::Routines => "Routines",
            Self::Conversations => "Chats",
        }
    }

    pub fn localized_label(self, lang: AppLanguage) -> &'static str {
        let key = match self {
            Self::Screen => "botPanel.tabs.screen",
            Self::Canvas => "botPanel.tabs.canvas",
            Self::Terminal => "botPanel.tabs.terminal",
            Self::Files => "botPanel.tabs.files",
            Self::SubBots => "botPanel.tabs.subBots",
            Self::Vault => "botPanel.tabs.vault",
            Self::Routines => "botPanel.tabs.routines",
            Self::Conversations => "botPanel.tabs.chats",
        };
        crate::i18n::t(lang, key)
    }

    pub fn icon_path(self) -> &'static str {
        match self {
            Self::Screen => "icons/monitor.svg",
            Self::Canvas => "icons/maximize-2.svg",
            Self::Terminal => "icons/terminal.svg",
            Self::Files => "icons/folder.svg",
            Self::SubBots => "icons/bot.svg",
            Self::Vault => "icons/key-round.svg",
            Self::Routines => "icons/refresh-cw.svg",
            Self::Conversations => "icons/message-square.svg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Home,
    Chat,
    CoWorkers,
    Approvals,
    Routines,
    Computer,
    Plugins,
    Engines,
    Imports,
    Models,
    Forge,
    Settings,
    Onboarding,
}

impl Route {
    pub const NAV: [Route; 1] = [Route::Models];

    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Chat => "Chat",
            Self::CoWorkers => "Bots",
            Self::Approvals => "Approvals",
            Self::Routines => "Routines",
            Self::Computer => "Shared VM",
            Self::Plugins => "Plugins",
            Self::Engines => "Harnesses",
            Self::Imports => "Imports",
            Self::Models => "Models",
            Self::Forge => "New Bot",
            Self::Settings => "Settings",
            Self::Onboarding => "Sign in",
        }
    }

    pub fn localized_label(self, lang: AppLanguage) -> &'static str {
        match self {
            Self::Home => crate::i18n::t(lang, "nav.home"),
            Self::Chat => crate::i18n::t(lang, "nav.chats"),
            Self::CoWorkers => crate::i18n::t(lang, "nav.bots"),
            Self::Approvals => crate::i18n::t(lang, "nav.needsYou"),
            Self::Routines => crate::i18n::t(lang, "nav.routines"),
            Self::Computer => crate::i18n::t(lang, "settings.tabs.sharedVm"),
            Self::Plugins => crate::i18n::t(lang, "nav.plugins"),
            Self::Engines => crate::i18n::t(lang, "nav.harnesses"),
            Self::Imports => crate::i18n::t(lang, "settings.tabs.imports"),
            Self::Models => crate::i18n::t(lang, "nav.models"),
            Self::Forge => crate::i18n::t(lang, "nav.newBot"),
            Self::Settings => crate::i18n::t(lang, "nav.settings"),
            Self::Onboarding => self.label(),
        }
    }
}

/// Detects the current OS user display name from environment (never hardcoded).
pub fn detect_system_username() -> String {
    let raw = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "User".into());
    let clean = raw.trim();
    if clean.is_empty() {
        return "User".into();
    }
    let mut chars = clean.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => "User".into(),
    }
}

/// Computes non-redundant `(title, optional_subtitle)` for the bottom sidebar user pill.
/// Renders only one clean line when display name is unset or equals the account email.
pub fn sidebar_profile_lines(
    account: Option<&EignaAccount>,
    user_name: &str,
    company: &str,
) -> (String, Option<String>) {
    if let Some(acc) = account {
        let name = acc.name.as_deref().map(str::trim).unwrap_or("");
        let email = acc.email.trim();
        if !name.is_empty() && !name.eq_ignore_ascii_case(email) {
            let sub = (!email.is_empty()).then(|| email.to_string());
            return (name.to_string(), sub);
        }
        let single = if !email.is_empty() {
            email.to_string()
        } else if !user_name.trim().is_empty() {
            user_name.trim().to_string()
        } else {
            "Account".to_string()
        };
        return (single, None);
    }
    let title = if user_name.trim().is_empty() {
        "User".to_string()
    } else {
        user_name.trim().to_string()
    };
    let sub = company.trim();
    let subtitle = (!sub.is_empty() && !sub.eq_ignore_ascii_case(&title)).then(|| sub.to_string());
    (title, subtitle)
}

/// Computes up to two uppercase initials for the sidebar profile badge.
pub fn initials_for_name(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return "U".into();
    }
    if parts.len() == 1 {
        return parts[0].chars().take(2).collect::<String>().to_uppercase();
    }
    let first = parts[0].chars().next().unwrap_or('U');
    let second = parts[parts.len() - 1].chars().next().unwrap_or(' ');
    format!("{first}{second}").trim().to_uppercase()
}

/// Asset skeleton visual variant shown inside the assistant chat bubble while generating media or voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetSkeletonKind {
    Video,
    Image,
    Audio,
}

/// Derives the asset-type shimmer skeleton kind for an in-flight turn.
/// Returns `None` for standard text turns so normal chat displays `Thinking…`.
pub fn asset_skeleton_kind_for(
    media_mode: Option<MediaGenMode>,
    is_voice_or_audio: bool,
) -> Option<AssetSkeletonKind> {
    match media_mode {
        Some(MediaGenMode::Video | MediaGenMode::Motion | MediaGenMode::Swap) => {
            Some(AssetSkeletonKind::Video)
        }
        Some(MediaGenMode::Image) => Some(AssetSkeletonKind::Image),
        None if is_voice_or_audio => Some(AssetSkeletonKind::Audio),
        None => None,
    }
}

/// Transient metadata describing an active media/voice generation turn for asset-type skeleton rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveMediaGeneration {
    pub conversation_id: String,
    pub skeleton_kind: AssetSkeletonKind,
    pub mode: Option<MediaGenMode>,
    pub size: String,
    pub seconds: Option<u32>,
    pub model_id: String,
    pub model_label: String,
}

/// Single executed command record inside an interactive Cloud microVM terminal session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudVmTerminalLogEntry {
    pub prompt_cwd: String,
    pub command: String,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub duration_ms: u64,
}

/// Transient interactive terminal session state for a Bot's isolated Cloud microVM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudVmTerminalSession {
    pub cwd: String,
    pub entries: Vec<CloudVmTerminalLogEntry>,
    pub history: Vec<String>,
    pub history_cursor: Option<usize>,
    pub running: bool,
}

impl Default for CloudVmTerminalSession {
    fn default() -> Self {
        Self {
            cwd: "/workspace".to_string(),
            entries: Vec::new(),
            history: Vec::new(),
            history_cursor: None,
            running: false,
        }
    }
}

impl CloudVmTerminalSession {
    pub fn record_command(&mut self, command: &str) {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.history.last().map(String::as_str) != Some(trimmed) {
            self.history.push(trimmed.to_string());
            if self.history.len() > 64 {
                self.history.remove(0);
            }
        }
        self.history_cursor = None;
    }

    pub fn navigate_history(&mut self, up: bool) -> Option<String> {
        if self.history.is_empty() {
            return None;
        }
        if up {
            let next = match self.history_cursor {
                None => self.history.len().saturating_sub(1),
                Some(idx) => idx.saturating_sub(1),
            };
            self.history_cursor = Some(next);
            self.history.get(next).cloned()
        } else {
            match self.history_cursor {
                None => None,
                Some(idx) if idx + 1 >= self.history.len() => {
                    self.history_cursor = None;
                    Some(String::new())
                }
                Some(idx) => {
                    let next = idx + 1;
                    self.history_cursor = Some(next);
                    self.history.get(next).cloned()
                }
            }
        }
    }

    pub fn push_result(
        &mut self,
        prompt_cwd: String,
        command: String,
        res: &crate::cloud_vms::CloudVmTerminalResponse,
    ) {
        if !res.cwd.trim().is_empty() {
            self.cwd = res.cwd.trim().to_string();
        }
        self.entries.push(CloudVmTerminalLogEntry {
            prompt_cwd,
            command,
            stdout: res.stdout.clone(),
            stderr: res.stderr.clone(),
            exit_code: res.exit_code,
            duration_ms: res.duration_ms,
        });
        if self.entries.len() > 40 {
            self.entries.remove(0);
        }
        self.running = false;
    }

    pub fn clear_output(&mut self) {
        self.entries.clear();
    }
}

/// Compact host placement tag displayed on each Bot row in the left sidebar.
/// Transient floating right-click context menu anchored to a sidebar Bot row.
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarBotContextMenu {
    pub bot_id: String,
    pub x: f32,
    pub y: f32,
}

/// Clamps floating sidebar context menu coordinates inside the window viewport.
pub fn clamp_context_menu_position(x: f32, y: f32, viewport_w: f32, viewport_h: f32) -> (f32, f32) {
    const MENU_W: f32 = 184.0;
    const MENU_H: f32 = 148.0;
    const MARGIN: f32 = 8.0;
    let max_x = (viewport_w - MENU_W - MARGIN).max(MARGIN);
    let max_y = (viewport_h - MENU_H - MARGIN).max(MARGIN);
    (x.clamp(MARGIN, max_x), y.clamp(MARGIN, max_y))
}

/// Sanitizes a sidebar conversation preview string so `<think>` / `<thinking>` blocks
/// (including truncated unclosed legacy tags) and control directives never leak into
/// the sidebar list. Returns `None` when the sanitized preview is empty or the default greeting.
pub fn sanitize_sidebar_preview(raw: &str) -> Option<String> {
    let (clean, _) = crate::bot_spawner::sanitize_assistant_turn_output(raw, None);
    let collapsed = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() || collapsed == "Ready when you are." {
        None
    } else {
        Some(collapsed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarBotHostTag {
    pub label: String,
    pub is_cloud: bool,
    pub is_peer: bool,
    pub is_online: bool,
}

/// Derives the compact sidebar host tag (`Eigna Cloud` with awake/asleep dot, peer device short name
/// like `MacBook Air`, or `Local`) from a Bot's resolved device placement.
pub fn sidebar_bot_host_tag(
    placement: &BotDevicePlacement,
    cloud_state: CloudVmPowerState,
) -> SidebarBotHostTag {
    if placement.is_cloud_vm {
        SidebarBotHostTag {
            label: "Eigna Cloud".to_string(),
            is_cloud: true,
            is_peer: false,
            is_online: cloud_state == CloudVmPowerState::Awake,
        }
    } else if !placement.is_current_device {
        let short = placement.label.trim();
        let label = if short.is_empty() {
            "Peer device".to_string()
        } else {
            short.to_string()
        };
        SidebarBotHostTag {
            label,
            is_cloud: false,
            is_peer: true,
            is_online: placement.online,
        }
    } else {
        SidebarBotHostTag {
            label: "Local".to_string(),
            is_cloud: false,
            is_peer: false,
            is_online: true,
        }
    }
}

/// Metadata for the file currently staged in the Chat/Home composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachedFileMeta {
    pub path: Option<String>,
    pub route: AttachmentRoute,
    pub reference_image_b64: Option<String>,
    pub is_image: bool,
    pub is_video: bool,
}

/// Rich inline attachment staged in the composer (image, video, audio, or document).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedComposerAttachment {
    pub id: String,
    pub filename: String,
    pub snippet: String,
    pub path: Option<String>,
    pub asset_kind: crate::clipboard_media::ClipboardAssetKind,
    pub byte_len: u64,
    pub duration_label: Option<String>,
    pub route: AttachmentRoute,
    pub reference_image_b64: Option<String>,
}

pub struct AppState {
    pub user_name: String,
    pub company: String,
    pub eigna_api_base: String,
    pub route: Route,
    pub theme_mode: ThemeMode,
    pub ui_font: UiFontFamily,
    pub client: EignaBotsClient,
    pub health: HealthStatus,
    pub coworkers: Vec<CoWorker>,
    pub selected_coworker_id: String,
    pub conversations: Vec<ConversationSummary>,
    pub selected_conversation_id: String,
    pub messages_by_conversation: HashMap<String, Vec<ChatMessage>>,
    pub composer_draft: String,
    pub pending_reply: Option<ReplyQuote>,
    pub copied_message_id: Option<String>,
    pub copied_message_seq: u64,
    pub attached_file: Option<(String, String)>, // (filename, content snippet)
    pub attached_file_meta: Option<AttachedFileMeta>,
    pub staged_attachments: Vec<StagedComposerAttachment>,
    pub ref_image_path: Option<std::path::PathBuf>,
    pub ref_image_name: Option<String>,
    pub ref_image_b64: Option<String>,
    pub ref_video_path: Option<String>,
    pub ref_video_name: Option<String>,
    pub ref_video_b64: Option<String>,
    pub performer_consent_confirmed: bool,
    pub keep_source_audio: bool,
    pub composer_notice: Option<String>,
    pub media_gen_mode: MediaGenMode,
    pub composer_media_mode_dismissed: bool,
    pub composer_plus_menu_open: bool,
    pub video_aspect_preset: VideoAspectPreset,
    pub video_duration_secs: u32,
    pub live_duplex_active: bool,
    pub voice_dictation_active: bool,
    pub media_gen_progress: Option<String>,
    pub active_media_gen: Option<ActiveMediaGeneration>,
    // Transient inline video preview playback state (never persisted)
    pub playing_video_msg_id: Option<String>,
    pub playing_video_frame_idx: usize,
    pub playing_video_seq: u64,
    pub extracting_video_msg_id: Option<String>,
    pub video_muted: bool,
    pub sidebar_search_query: String,
    pub approvals: Vec<ApprovalItem>,
    pub plugins: Vec<PluginItem>,
    pub models: Vec<ModelItem>,
    pub auto_learning_items: Vec<AutoLearningItem>,
    pub helpful_message_ids: HashSet<String>,
    pub saved_message_ids: HashSet<String>,
    pub computer: ComputerState,
    pub status_banner: Option<String>,
    pub inspected_coworker_id: Option<String>,
    pub confirm_delete_bot_id: Option<String>,
    pub show_plugins_notice: bool,
    pub bot_reaction_index: usize,
    pub forge_selected_outfit: String,
    pub forge_selected_engine_id: Option<String>,
    pub forge_binding_choice: ForgeBindingChoice,
    pub forge_runtime_mode: SandboxRuntimeMode,
    pub engine_form_kind: EngineKind,
    pub engine_picker_open: bool,
    pub scanning_engines: bool,
    pub scanning_sessions: bool,
    // v1 + v2 state parity
    pub thinking: bool,
    pub carried_work: Vec<ChannelWork>,
    pub kept_first_messages: KeptFirstMessageStore,
    pub selected_model_id: Option<String>,
    pub detected_local_engines: Vec<DetectedLocalEngine>,
    pub engine_accounts: Vec<EngineAccount>,
    pub coworker_engine_bindings: Vec<AgentEngineBinding>,
    pub local_sessions: Vec<LocalSessionSummary>,
    pub local_sessions_available: bool,
    pub import_status: ImportStatus,
    pub routines: Vec<RoutineSummary>,
    pub routine_draft_input: String,
    pub routine_reading: Option<RoutineReading>,
    pub routine_selected_bot_id: Option<String>,
    pub plugin_directory: PluginDirectoryState,
    pub custom_mcp_plugins: Vec<CustomMcpPlugin>,
    pub plugin_connect_modal_slug: Option<String>,
    pub plugin_connect_busy: bool,
    pub plugin_connect_status: Option<String>,
    pub plugin_connect_error: Option<String>,
    pub plugin_connect_advanced_open: bool,
    pub plugin_testing_slug: Option<String>,
    pub add_mcp_modal_open: bool,
    pub add_mcp_busy: bool,
    pub add_mcp_error: Option<String>,
    pub permissions: PermissionsSnapshot,
    // v0.3.0 PQ Vault, Privacy Shield, Auto Router, Eigna-Only Mode & Local MCP
    pub eigna_only_mode: bool,
    pub auto_router_enabled: bool,
    pub markets_mcp_url: String,
    pub markets_mcp_url_customized: bool,
    pub markets_mcp_status: Option<String>,
    pub pq_vault_status: PqVaultStatus,
    // v0.3.2 real Eigna account sign-in & web onboarding handoff
    pub eigna_account: Option<EignaAccount>,
    pub account_owner_email: Option<String>,
    pub force_switch_account_handoff: bool,
    pub eigna_sign_in_state: EignaSignInState,
    pub session_expired: bool,
    pub onboarding_completed: bool,
    pub settings_tab: SettingsTab,
    // v0.4.0 workspace approval gate, model warming fallback, org switcher, and reusable Shared VM
    pub hq_entitlement_verified: bool,
    pub has_live_eigna_session: bool,
    pub warming_model_id: Option<String>,
    pub warming_fallback_notes: HashMap<String, String>,
    pub cloud_vm_terminals: HashMap<String, CloudVmTerminalSession>,
    pub company_switcher_open: bool,
    pub shared_vm_config: SharedVmConfig,
    pub shared_vm_status: SharedVmStatus,
    pub shared_vm_busy: bool,
    // v0.4.1 transient UI state for collapsible thinking traces and post-login permissions chip
    pub expanded_thinking_ids: HashSet<String>,
    pub permissions_banner_dismissed: bool,
    // Cloud zero-knowledge vault public-key sync posture (private key stays strictly local)
    pub zk_vault_cloud_synced: bool,
    pub zk_vault_sync_detail: Option<String>,
    // Transient in-memory Passkey-gated recovery secret reveal (NEVER persisted to disk)
    pub revealed_pq_secret: Option<RevealedRecoverySecret>,
    pub revealed_pq_secret_secs_left: u64,
    pub revealing_pq_secret: bool,
    // Isolated cloud microVM subscription quota & non-blocking upgrade prompt
    pub cloud_quota: CloudQuotaSnapshot,
    pub cloud_upgrade_notice: Option<String>,
    pub cloud_subscribe_modal_open: bool,
    pub selected_cloud_plan: CloudPlanTier,
    pub cloud_subscribe_status: Option<String>,
    pub refreshing_cloud_plan: bool,
    // OpenBot provider connection & auto model discovery transient UI state
    pub connecting_provider: bool,
    pub syncing_engine_id: Option<String>,
    // Codex / GrokBot / Herdr-style auto-updater & bottom sidebar user dropdown state
    pub update_state: UpdateState,
    pub update_modal_open: bool,
    pub user_menu_open: bool,
    // Conversational Bot-Spawns-Bot proposals & Forge recommendation state
    pub spawn_proposals: Vec<BotSpawnProposal>,
    pub forge_specialist_request: Option<(String, String, BotModality)>,
    pub forge_recommendation_override: u8,
    // Cross-Harness Auto-Learning Capture (collector -> Bucket -> v(n+1))
    pub learn_from_external_harnesses: bool,
    pub learning_observations: Vec<LearningObservation>,
    pub syncing_learning_bucket: bool,
    // Per-Account Joined Cross-Harness Memory (Local RAG + Auto-Import)
    pub joined_memory_enabled: bool,
    pub joined_memory_store: crate::joined_memory::JoinedMemoryStore,
    pub scanning_joined_memory: bool,
    // Multi-Device Presence ("Devices") & Peer-to-Peer Device Mesh
    pub current_device: WorkspaceDevice,
    pub workspace_devices: Vec<WorkspaceDevice>,
    pub syncing_devices: bool,
    pub last_device_sync_detail: Option<String>,
    pub forge_host_device_id: Option<String>,
    // Transient UI animation state for the Model Picker's Reasoning Effort Bar (never persisted)
    pub effort_anim_from: Option<f32>,
    pub effort_anim_seq: u64,
    // First-class Bot Groups (composed strictly of existing created Bots)
    pub groups: Vec<BotGroup>,
    pub active_group_id: Option<String>,
    // Transient 3-column right-side Computer / Devices / Conversations panel & sidebar create UI
    pub right_panel_open: bool,
    pub right_panel_tab: BotPanelTab,
    pub right_panel_takeover: bool,
    pub expanded_sub_bot_ids: HashSet<String>,
    pub sidebar_create_menu_open: bool,
    pub sidebar_context_menu: Option<SidebarBotContextMenu>,
    pub create_group_modal_open: bool,
    pub create_group_selected_bot_ids: Vec<String>,
    pub create_group_error: Option<String>,
    // Live Eigna Cloud microVM runtime state (transient; reconciled via GET /v1/cloud-vms)
    pub cloud_vm_busy_action: Option<(String, String)>,
    pub cloud_vm_records: HashMap<String, CloudVmView>,
    pub cloud_vm_last_output_by_bot: HashMap<String, String>,
    // Zero-knowledge encrypted cross-device Bot sync state (/v1/bots/sync)
    pub bot_sync_revision: i64,
    pub syncing_bots: bool,
    pub bot_sync_status: Option<String>,
    pub deleted_bot_ids: Vec<String>,
    pub deleted_group_ids: Vec<String>,
    pub deleted_routine_ids: Vec<String>,
    // v0.15.0 New Bot decluttered Advanced dropdown + "Prompt yours" AI avatar generation
    pub forge_advanced_open: bool,
    pub forge_prompt_yours_open: bool,
    pub forge_custom_avatar_b64: Option<String>,
    pub forge_avatar_generating: bool,
    pub forge_avatar_error: Option<String>,
    pub forge_carousel_index: usize,
    // v0.15.0 Edit Bot Name & Icon modal (for ANY Bot, including Orchestrator Bot)
    pub edit_bot_modal_id: Option<String>,
    pub edit_bot_selected_outfit: String,
    pub edit_bot_custom_avatar_b64: Option<String>,
    pub edit_bot_prompt_yours_open: bool,
    pub edit_bot_avatar_generating: bool,
    pub edit_bot_avatar_error: Option<String>,
    pub edit_bot_error: Option<String>,
    pub edit_bot_carousel_index: usize,
    // v0.15.0 Expanded VM Workspace modal & Clear VM files confirmation modal
    pub vm_modal_expanded: bool,
    pub confirm_clear_vm_files_bot_id: Option<String>,
    pub clearing_vm_files_bot_id: Option<String>,
    // v0.15.0 Per-User Vault UI transient state & Local Bot interactive terminal sessions
    pub vault_new_value_revealed: bool,
    pub vault_revealed_keys: HashSet<String>,
    pub vault_error: Option<String>,
    pub vault_sync_status: Option<String>,
    pub local_vm_terminals: HashMap<String, CloudVmTerminalSession>,
    // v0.15.0 Organization Brand Theme (`GET`/`PUT /v1/settings/theme`, 1:1 with app.eigna.ai)
    pub org_brand_theme: Option<BrandThemePalette>,
    pub use_org_brand_theme: bool,
    pub theming_loading: bool,
    pub theming_saving: bool,
    pub theming_error: Option<String>,
    pub theming_notice: Option<String>,
    pub theming_draft: BrandThemePalette,
    // v0.16.0 Duplex Bot Voice, Owner Voice Cloning & Per-Bot Persistent Voice
    pub available_voices: Vec<crate::bot_voice::BotVoiceProfile>,
    pub voices_loading: bool,
    pub voices_error: Option<String>,
    pub voice_cloning: bool,
    pub voice_clone_recording: bool,
    pub voice_clone_sample_name: Option<String>,
    pub voice_clone_sample_bytes: Option<Vec<u8>>,
    pub voice_clone_notice: Option<String>,
    pub voice_loading_id: Option<String>,
    pub voice_previewing_id: Option<String>,
    pub speaking_message_loading_id: Option<String>,
    pub speaking_message_id: Option<String>,
    pub duplex_voice_active: bool,
    pub duplex_voice_muted: bool,
    pub forge_voice_id: Option<String>,
    pub edit_bot_voice_id: Option<String>,
    pub edit_bot_inherit_host_skills: bool,
    // v0.16.0 Per-Bot skills/ + commands/ inline creator & slash palette
    pub bot_skill_creator_open: bool,
    pub bot_skill_creator_is_command: bool,
    pub bot_skill_creator_error: Option<String>,
    pub bot_skills_revision: u64,
    pub slash_palette_selected_idx: usize,
    // v0.16.0 Minor/Major What's New Feature Spotlight Modal & Full Changelog Viewer
    pub last_seen_feature_modal_version: Option<String>,
    pub whats_new_modal_open: bool,
    pub changelog_modal_open: bool,
    // v0.16.1 Optional sidebar visibility toggle for non-deletable Orchestrator Bot & compact right Bot card
    pub hide_orchestrator_bot: bool,
    // v0.23.9 Ephemeral Orchestrator session flag: shown while actively creating a new Bot, hidden once Bots exist
    pub orchestrator_session_active: bool,
    pub remote_mobile_acp_enabled: bool,
    pub bot_panel_details_open: bool,
    // v0.18.0 24/7 Cloud Routines sync & overnight history, Zero-Card Trial + Stripe Portal, MCP presets
    pub routine_draft_run_when_offline: bool,
    pub cloud_routine_runs: Vec<crate::routines::CloudBotRoutineRun>,
    pub syncing_cloud_routines: bool,
    pub cloud_billing_status: Option<CloudBillingStatus>,
    pub opening_billing_portal: bool,
    pub add_mcp_selected_preset_id: Option<String>,
    // v0.19.0 Native QR Channel Pairing modal & 1-click Cloud microVM rebuild/speed upgrade
    pub channel_pairing_modal_bot_id: Option<String>,
    pub channel_pairing_selected_channel: String,
    pub channel_pairing_loading: bool,
    pub channel_pairing_busy: bool,
    pub channel_pairing_error: Option<String>,
    pub channel_pairing_advanced_open: bool,
    pub channel_pairing_states: HashMap<String, Vec<crate::cloud_vms::ChannelState>>,
    pub rebuilding_vm_bot_id: Option<String>,
    // v0.20.0 Multi-language i18n, calm hidden-by-default Bots sidebar & 5-step interactive onboarding
    pub language: AppLanguage,
    pub sidebar_open: bool,
    pub onboarding_modal_open: bool,
    pub onboarding_step: usize,
    pub onboarding_focus: Option<String>,
    pub onboarding_skipped_harnesses: HashSet<EngineKind>,
    pub onboarding_pending_plugin_slug: Option<String>,
    // v0.21.0 Inline Candle Bars & Interactive Change-Request Canvas
    pub active_canvas_artifact: Option<crate::canvas_artifacts::CanvasArtifact>,
    pub canvas_revision: u32,
    pub canvas_selected_candle: Option<usize>,
    pub canvas_selected_line: Option<usize>,
    pub canvas_show_bid_ask: bool,
    pub canvas_show_spread_guard: bool,
    pub canvas_show_forecast: bool,
    // Secretary Bot (Founder / CEO) Relationship Map, Telegram Scanner & Granola Call Notes
    pub secretary_graph: crate::secretary_graph::SecretaryGraph,
    pub secretary_selected_contact_id: Option<String>,
    pub secretary_selected_category: Option<crate::secretary_graph::ContactCategory>,
    pub secretary_telegram_scan: crate::secretary_graph::TelegramScanProgress,
    pub secretary_status_banner: Option<String>,
    pub secretary_call_recording: bool,
    pub secretary_call_summarizing: bool,
    pub secretary_detected_call_app: Option<String>,
    pub secretary_canvas_mode: bool,
}

impl AppState {
    /// Returns true ONLY when the user holds a verified workspace-approved Eigna account
    /// with a live, non-expired session credential. Any missing session cookie or
    /// `401 Unauthorized` expiration immediately locks the entire workspace back
    /// to the mandatory Sign-In screen.
    pub fn is_hq_approved(&self) -> bool {
        !self.session_expired
            && self.hq_entitlement_verified
            && self.has_live_eigna_session
            && self.eigna_account.as_ref().is_some_and(|acc| acc.approved)
    }

    /// Hydrates startup authentication state from persisted account metadata and the
    /// PQ-sealed vault. Offline use is permitted ONLY when both a live session cookie
    /// and a verified offline entitlement receipt exist. A cached account without a
    /// live session cookie immediately marks the session expired and locks on Sign-In.
    pub fn hydrate_startup_auth(&mut self, entitlement_verified: bool, has_session_cookie: bool) {
        if self.eigna_account.is_some() {
            if entitlement_verified && has_session_cookie {
                self.hq_entitlement_verified = true;
                self.has_live_eigna_session = true;
                self.session_expired = false;
            } else {
                self.hq_entitlement_verified = false;
                self.has_live_eigna_session = false;
                self.session_expired = true;
                self.route = Route::Onboarding;
            }
        } else {
            self.hq_entitlement_verified = false;
            self.has_live_eigna_session = false;
            self.session_expired = false;
            self.route = Route::Onboarding;
        }
    }

    /// Immediately locks the workspace back to the mandatory Sign-In gate when a
    /// gateway call returns `401 Unauthorized` or a stored session is missing/revoked,
    /// preserving local Bots and conversations so signing in again restores everything.
    pub fn mark_eigna_session_expired(&mut self, banner: Option<String>) {
        self.session_expired = true;
        self.hq_entitlement_verified = false;
        self.has_live_eigna_session = false;
        self.stop_inline_video_playback();
        self.close_all_popovers();
        self.route = Route::Onboarding;
        if let Some(msg) = banner {
            self.status_banner = Some(msg);
        }
    }

    /// Creates a clean, honest first-run state with zero mock company data,
    /// zero fake messages, zero fake engines, and zero fake sessions.
    pub fn bootstrap() -> Self {
        let user_name = detect_system_username();
        let company = format!("{user_name}'s Workspace");
        let client = EignaBotsClient::from_env();
        let health = HealthStatus {
            ok: false,
            server_url: client.base_url.clone(),
            detail: "Standalone desktop mode".into(),
        };

        let coworkers = default_coworkers();
        let mut current_device = bootstrap_local_device("This-Computer.local", "");
        current_device.hosted_bot_ids = coworkers
            .iter()
            .filter(|cw| cw.runtime_mode == SandboxRuntimeMode::LocalFree)
            .map(|cw| cw.id.clone())
            .collect();
        let workspace_devices = vec![current_device.clone()];
        let initial_conv = ConversationSummary {
            id: "conv-1".into(),
            title: "New conversation".into(),
            coworker_id: "cw-general".into(),
            preview: "Ready when you are.".into(),
            updated_at: "Now".into(),
            has_unread: false,
            engine_account_id: None,
            model_override: None,
            group_id: None,
        };
        let mut messages_by_conversation = HashMap::new();
        messages_by_conversation.insert(initial_conv.id.clone(), Vec::new());

        let mut state = Self {
            user_name,
            company,
            eigna_api_base: resolve_eigna_gateway_url(None),
            route: Route::Home,
            theme_mode: ThemeMode::Light,
            ui_font: UiFontFamily::default(),
            client,
            health,
            coworkers,
            selected_coworker_id: "cw-general".into(),
            conversations: vec![initial_conv],
            selected_conversation_id: "conv-1".into(),
            messages_by_conversation,
            composer_draft: String::new(),
            pending_reply: None,
            copied_message_id: None,
            copied_message_seq: 0,
            attached_file: None,
            attached_file_meta: None,
            staged_attachments: Vec::new(),
            ref_image_path: None,
            ref_image_name: None,
            ref_image_b64: None,
            ref_video_path: None,
            ref_video_name: None,
            ref_video_b64: None,
            performer_consent_confirmed: false,
            keep_source_audio: true,
            composer_notice: None,
            media_gen_mode: MediaGenMode::Video,
            composer_media_mode_dismissed: false,
            composer_plus_menu_open: false,
            video_aspect_preset: VideoAspectPreset::Portrait9x16,
            video_duration_secs: 3,
            live_duplex_active: false,
            voice_dictation_active: false,
            media_gen_progress: None,
            active_media_gen: None,
            playing_video_msg_id: None,
            playing_video_frame_idx: 0,
            playing_video_seq: 0,
            extracting_video_msg_id: None,
            video_muted: false,
            sidebar_search_query: String::new(),
            approvals: Vec::new(),
            plugins: Vec::new(),
            models: Vec::new(),
            auto_learning_items: Vec::new(),
            helpful_message_ids: HashSet::new(),
            saved_message_ids: HashSet::new(),
            computer: ComputerState {
                status: "awake".into(),
                active_coworker: ORCHESTRATOR_BOT_NAME.into(),
                uptime_label: "Local Mac runtime".into(),
                recent_events: vec!["Desktop app ready".into()],
            },
            status_banner: None,
            inspected_coworker_id: None,
            confirm_delete_bot_id: None,
            show_plugins_notice: true,
            bot_reaction_index: 0,
            forge_selected_outfit: "b01".into(),
            forge_selected_engine_id: None,
            forge_binding_choice: ForgeBindingChoice::AutoRouter,
            forge_runtime_mode: SandboxRuntimeMode::LocalFree,
            engine_form_kind: EngineKind::OpenAi,
            engine_picker_open: false,
            scanning_engines: false,
            scanning_sessions: false,
            thinking: false,
            carried_work: Vec::new(),
            kept_first_messages: KeptFirstMessageStore::new(),
            selected_model_id: None,
            detected_local_engines: Vec::new(),
            engine_accounts: Vec::new(),
            coworker_engine_bindings: Vec::new(),
            local_sessions: Vec::new(),
            local_sessions_available: true,
            import_status: ImportStatus::Idle,
            routines: Vec::new(),
            routine_draft_input: String::new(),
            routine_reading: None,
            routine_selected_bot_id: None,
            plugin_directory: default_plugin_catalog(),
            custom_mcp_plugins: Vec::new(),
            plugin_connect_modal_slug: None,
            plugin_connect_busy: false,
            plugin_connect_status: None,
            plugin_connect_error: None,
            plugin_connect_advanced_open: false,
            plugin_testing_slug: None,
            add_mcp_modal_open: false,
            add_mcp_busy: false,
            add_mcp_error: None,
            permissions: PermissionsSnapshot::default_unchecked(),
            eigna_only_mode: false,
            auto_router_enabled: true,
            markets_mcp_url: DEFAULT_MARKETS_MCP_URL.into(),
            markets_mcp_url_customized: false,
            markets_mcp_status: None,
            pq_vault_status: PqVaultStatus::default_pending(),
            eigna_account: None,
            account_owner_email: None,
            force_switch_account_handoff: false,
            eigna_sign_in_state: EignaSignInState::Idle,
            session_expired: false,
            onboarding_completed: false,
            settings_tab: SettingsTab::General,
            hq_entitlement_verified: false,
            has_live_eigna_session: false,
            warming_model_id: None,
            warming_fallback_notes: HashMap::new(),
            cloud_vm_terminals: HashMap::new(),
            company_switcher_open: false,
            shared_vm_config: SharedVmConfig::default(),
            shared_vm_status: SharedVmStatus::default(),
            shared_vm_busy: false,
            expanded_thinking_ids: HashSet::new(),
            permissions_banner_dismissed: false,
            zk_vault_cloud_synced: false,
            zk_vault_sync_detail: None,
            revealed_pq_secret: None,
            revealed_pq_secret_secs_left: 0,
            revealing_pq_secret: false,
            cloud_quota: CloudQuotaSnapshot::default(),
            cloud_upgrade_notice: None,
            cloud_subscribe_modal_open: false,
            selected_cloud_plan: CloudPlanTier::ProCloud,
            cloud_subscribe_status: None,
            refreshing_cloud_plan: false,
            connecting_provider: false,
            syncing_engine_id: None,
            update_state: UpdateState::Idle,
            update_modal_open: false,
            user_menu_open: false,
            spawn_proposals: Vec::new(),
            forge_specialist_request: None,
            forge_recommendation_override: 0,
            learn_from_external_harnesses: false,
            learning_observations: Vec::new(),
            syncing_learning_bucket: false,
            joined_memory_enabled: false,
            joined_memory_store: crate::joined_memory::JoinedMemoryStore::default(),
            scanning_joined_memory: false,
            current_device,
            workspace_devices,
            syncing_devices: false,
            last_device_sync_detail: None,
            forge_host_device_id: None,
            effort_anim_from: None,
            effort_anim_seq: 0,
            groups: Vec::new(),
            active_group_id: None,
            right_panel_open: true,
            right_panel_tab: BotPanelTab::Screen,
            right_panel_takeover: false,
            expanded_sub_bot_ids: HashSet::new(),
            sidebar_create_menu_open: false,
            sidebar_context_menu: None,
            create_group_modal_open: false,
            create_group_selected_bot_ids: Vec::new(),
            create_group_error: None,
            cloud_vm_busy_action: None,
            cloud_vm_records: HashMap::new(),
            cloud_vm_last_output_by_bot: HashMap::new(),
            bot_sync_revision: 0,
            syncing_bots: false,
            bot_sync_status: None,
            deleted_bot_ids: Vec::new(),
            deleted_group_ids: Vec::new(),
            deleted_routine_ids: Vec::new(),
            forge_advanced_open: false,
            forge_prompt_yours_open: false,
            forge_custom_avatar_b64: None,
            forge_avatar_generating: false,
            forge_avatar_error: None,
            forge_carousel_index: 0,
            edit_bot_modal_id: None,
            edit_bot_selected_outfit: "b01".into(),
            edit_bot_custom_avatar_b64: None,
            edit_bot_prompt_yours_open: false,
            edit_bot_avatar_generating: false,
            edit_bot_avatar_error: None,
            edit_bot_error: None,
            edit_bot_carousel_index: 0,
            vm_modal_expanded: false,
            confirm_clear_vm_files_bot_id: None,
            clearing_vm_files_bot_id: None,
            vault_new_value_revealed: false,
            vault_revealed_keys: HashSet::new(),
            vault_error: None,
            vault_sync_status: None,
            local_vm_terminals: HashMap::new(),
            org_brand_theme: None,
            use_org_brand_theme: true,
            theming_loading: false,
            theming_saving: false,
            theming_error: None,
            theming_notice: None,
            theming_draft: BrandThemePalette {
                primary: "#0d0e10".into(),
                accent: "#dfe3e6".into(),
                bg: "#ffffff".into(),
            },
            available_voices: crate::bot_voice::builtin_bot_voices(),
            voices_loading: false,
            voices_error: None,
            voice_cloning: false,
            voice_clone_recording: false,
            voice_clone_sample_name: None,
            voice_clone_sample_bytes: None,
            voice_clone_notice: None,
            voice_loading_id: None,
            voice_previewing_id: None,
            speaking_message_loading_id: None,
            speaking_message_id: None,
            duplex_voice_active: false,
            duplex_voice_muted: false,
            forge_voice_id: Some(crate::bot_voice::DEFAULT_BOT_VOICE_ID.into()),
            edit_bot_voice_id: None,
            edit_bot_inherit_host_skills: true,
            bot_skill_creator_open: false,
            bot_skill_creator_is_command: false,
            bot_skill_creator_error: None,
            bot_skills_revision: 0,
            slash_palette_selected_idx: 0,
            last_seen_feature_modal_version: None,
            whats_new_modal_open: false,
            changelog_modal_open: false,
            hide_orchestrator_bot: false,
            orchestrator_session_active: false,
            remote_mobile_acp_enabled: false,
            bot_panel_details_open: false,
            routine_draft_run_when_offline: true,
            cloud_routine_runs: Vec::new(),
            syncing_cloud_routines: false,
            cloud_billing_status: None,
            opening_billing_portal: false,
            add_mcp_selected_preset_id: None,
            channel_pairing_modal_bot_id: None,
            channel_pairing_selected_channel: "whatsapp".into(),
            channel_pairing_loading: false,
            channel_pairing_busy: false,
            channel_pairing_error: None,
            channel_pairing_advanced_open: false,
            channel_pairing_states: HashMap::new(),
            rebuilding_vm_bot_id: None,
            language: AppLanguage::En,
            sidebar_open: false,
            onboarding_modal_open: false,
            onboarding_step: 0,
            onboarding_focus: None,
            onboarding_skipped_harnesses: HashSet::new(),
            onboarding_pending_plugin_slug: None,
            active_canvas_artifact: None,
            canvas_revision: 0,
            canvas_selected_candle: None,
            canvas_selected_line: None,
            canvas_show_bid_ask: true,
            canvas_show_spread_guard: true,
            canvas_show_forecast: true,
            secretary_graph: crate::secretary_graph::SecretaryGraph::default(),
            secretary_selected_contact_id: None,
            secretary_selected_category: None,
            secretary_telegram_scan: crate::secretary_graph::TelegramScanProgress::default(),
            secretary_status_banner: None,
            secretary_call_recording: false,
            secretary_call_summarizing: false,
            secretary_detected_call_app: None,
            secretary_canvas_mode: false,
        };
        state.normalize_vm_topology();
        state
    }

    /// Returns the active organization brand theme when enabled (`use_org_brand_theme == true`).
    pub fn active_brand_theme(&self) -> Option<&BrandThemePalette> {
        if self.use_org_brand_theme {
            self.org_brand_theme.as_ref()
        } else {
            None
        }
    }

    /// Resolves the live [`crate::theme::EignaBotsTheme`] for the current light/dark mode and
    /// active organization brand palette.
    pub fn active_theme(&self) -> crate::theme::EignaBotsTheme {
        crate::theme::EignaBotsTheme::for_mode_and_brand(self.theme_mode, self.active_brand_theme())
    }

    /// Clears and zeroes any temporarily revealed recovery secret from memory immediately.
    pub fn clear_revealed_pq_secret(&mut self) {
        self.revealed_pq_secret = None;
        self.revealed_pq_secret_secs_left = 0;
        self.revealing_pq_secret = false;
    }

    /// Toggles the upward bottom-left sidebar user mini-dropdown menu cleanly.
    pub fn toggle_user_menu(&mut self) {
        let next = !self.user_menu_open;
        self.user_menu_open = next;
        if next {
            self.company_switcher_open = false;
            self.engine_picker_open = false;
            self.composer_plus_menu_open = false;
            self.effort_anim_from = None;
        }
    }

    /// Toggles the composer `+` popover menu and closes competing popovers.
    pub fn toggle_composer_plus_menu(&mut self) {
        let next = !self.composer_plus_menu_open;
        self.composer_plus_menu_open = next;
        if next {
            self.engine_picker_open = false;
            self.company_switcher_open = false;
            self.user_menu_open = false;
            self.sidebar_create_menu_open = false;
            self.sidebar_context_menu = None;
            self.effort_anim_from = None;
        }
    }

    /// Returns `true` whenever a full-screen modal overlay is open so underlying chat views never
    /// steal focus or start drag-to-select behind an active modal dialog.
    pub fn has_blocking_modal_open(&self) -> bool {
        self.edit_bot_modal_id.is_some()
            || self.confirm_delete_bot_id.is_some()
            || self.confirm_clear_vm_files_bot_id.is_some()
            || self.onboarding_modal_open
            || self.whats_new_modal_open
            || self.changelog_modal_open
            || self.vm_modal_expanded
            || self.create_group_modal_open
            || self.cloud_subscribe_modal_open
            || self.plugin_connect_modal_slug.is_some()
            || self.channel_pairing_modal_bot_id.is_some()
            || self.add_mcp_modal_open
            || self.update_modal_open
            || self.inspected_coworker_id.is_some()
    }

    /// Dismisses every open popover / modal (used on Escape and route changes).
    pub fn close_all_popovers(&mut self) -> bool {
        let any_open = self.engine_picker_open
            || self.composer_plus_menu_open
            || self.company_switcher_open
            || self.user_menu_open
            || self.update_modal_open
            || self.sidebar_create_menu_open
            || self.sidebar_context_menu.is_some()
            || self.create_group_modal_open
            || self.cloud_subscribe_modal_open
            || self.plugin_connect_modal_slug.is_some()
            || self.channel_pairing_modal_bot_id.is_some()
            || self.add_mcp_modal_open
            || self.inspected_coworker_id.is_some()
            || self.confirm_delete_bot_id.is_some()
            || self.edit_bot_modal_id.is_some()
            || self.vm_modal_expanded
            || self.confirm_clear_vm_files_bot_id.is_some();
        self.engine_picker_open = false;
        self.composer_plus_menu_open = false;
        self.effort_anim_from = None;
        self.company_switcher_open = false;
        self.user_menu_open = false;
        self.update_modal_open = false;
        self.sidebar_create_menu_open = false;
        self.sidebar_context_menu = None;
        self.create_group_modal_open = false;
        self.create_group_error = None;
        self.cloud_subscribe_modal_open = false;
        self.cloud_subscribe_status = None;
        self.plugin_connect_modal_slug = None;
        self.channel_pairing_modal_bot_id = None;
        self.channel_pairing_error = None;
        self.channel_pairing_advanced_open = false;
        self.plugin_connect_busy = false;
        self.plugin_connect_status = None;
        self.plugin_connect_error = None;
        self.plugin_connect_advanced_open = false;
        self.add_mcp_modal_open = false;
        self.add_mcp_busy = false;
        self.add_mcp_error = None;
        self.inspected_coworker_id = None;
        self.confirm_delete_bot_id = None;
        self.edit_bot_modal_id = None;
        self.edit_bot_prompt_yours_open = false;
        self.edit_bot_avatar_error = None;
        self.edit_bot_error = None;
        self.vm_modal_expanded = false;
        self.confirm_clear_vm_files_bot_id = None;
        any_open
    }

    /// Opens the full-screen Eigna Cloud subscription modal, closing any underlying popovers.
    pub fn open_cloud_subscribe_modal(&mut self) {
        self.close_all_popovers();
        if !matches!(
            self.selected_cloud_plan,
            CloudPlanTier::ProCloud | CloudPlanTier::TeamPower
        ) {
            self.selected_cloud_plan = CloudPlanTier::ProCloud;
        }
        self.cloud_subscribe_status = None;
        self.cloud_subscribe_modal_open = true;
    }

    /// Closes the full-screen Eigna Cloud subscription modal and clears transient status text.
    pub fn close_cloud_subscribe_modal(&mut self) {
        self.cloud_subscribe_modal_open = false;
        self.cloud_subscribe_status = None;
    }

    /// Selects a paid Eigna Cloud subscription tier inside the modal (`ProCloud` or `TeamPower`).
    pub fn select_cloud_plan(&mut self, plan: CloudPlanTier) {
        self.selected_cloud_plan = match plan {
            CloudPlanTier::TeamPower => CloudPlanTier::TeamPower,
            _ => CloudPlanTier::ProCloud,
        };
    }

    /// Applies a refreshed cloud plan tier from Eigna session sync, preserving VM counts.
    pub fn apply_synced_cloud_plan(&mut self, plan: CloudPlanTier) -> bool {
        if self.cloud_quota.plan != plan {
            self.cloud_quota = CloudQuotaSnapshot::for_plan(plan);
        }
        self.sync_cloud_quota_counts();
        if plan.allows_cloud() {
            self.cloud_upgrade_notice = None;
            self.close_cloud_subscribe_modal();
            true
        } else {
            false
        }
    }

    /// Synchronizes `cloud_quota.plan` from an authoritative gateway session response
    /// (`/auth/session`, `/auth/handoffs/exchange`, or `/auth/switch-org`).
    /// When the server omits `cloud_plan` (`None`), downgrades cleanly back to `FreeLocal`
    /// so expired or revoked grants never remain cached. Returns `true` when the tier changed.
    pub fn sync_cloud_plan_from_session(&mut self, maybe_plan: Option<CloudPlanTier>) -> bool {
        let effective = maybe_plan.unwrap_or(CloudPlanTier::FreeLocal);
        let changed = self.cloud_quota.plan != effective;
        self.apply_synced_cloud_plan(effective);
        changed
    }

    /// Applies an authoritative refreshed Eigna session + optional `cloud_plan` response,
    /// preserving any previously known `company_id` when omitted. Returns `(account_changed, plan_changed)`.
    pub fn apply_synced_eigna_session(
        &mut self,
        mut account: EignaAccount,
        maybe_plan: Option<CloudPlanTier>,
    ) -> (bool, bool) {
        if account.company_id.is_none() {
            account.company_id = self
                .eigna_account
                .as_ref()
                .and_then(|prev| prev.company_id.clone());
        }
        let approved = account.approved;
        let account_changed = self.eigna_account.as_ref() != Some(&account);
        self.eigna_account = Some(account);
        self.hq_entitlement_verified = approved;
        self.has_live_eigna_session = approved;
        self.session_expired = false;
        if !approved {
            self.stop_inline_video_playback();
            self.close_all_popovers();
            self.route = Route::Onboarding;
        }
        let plan_changed = self.sync_cloud_plan_from_session(maybe_plan);
        (account_changed, plan_changed)
    }

    /// Returns `true` when the workspace holds an active Eigna Cloud subscription
    /// (`Pro Cloud`, `Team`, `Enterprise`, or `Unlimited`).
    pub fn has_active_cloud_subscription(&self) -> bool {
        self.cloud_quota.plan.allows_cloud()
    }

    /// Unconditionally clears transient media generation progress & skeleton metadata.
    pub fn clear_media_gen_progress(&mut self) {
        self.media_gen_progress = None;
        self.active_media_gen = None;
    }

    /// Stops any active inline chat video frame-strip preview playback.
    pub fn stop_inline_video_playback(&mut self) {
        self.playing_video_msg_id = None;
        self.playing_video_frame_idx = 0;
        self.playing_video_seq = self.playing_video_seq.wrapping_add(1);
    }

    /// Returns the live action label for the Updates row inside the sidebar user dropdown.
    pub fn user_menu_update_label(&self) -> String {
        match &self.update_state {
            UpdateState::Checking => "Checking for updates…".into(),
            UpdateState::Available { version, .. } => format!("Download v{version}"),
            UpdateState::Downloading { percent, .. } => format!("Downloading update · {percent}%"),
            UpdateState::ReadyToRestart { .. } => "Restart to update".into(),
            UpdateState::Idle | UpdateState::UpToDate { .. } | UpdateState::Error(_) => {
                "Check for updates".into()
            }
        }
    }

    /// Opens Settings directly on `tab` and closes any open popovers.
    pub fn open_settings(&mut self, tab: SettingsTab) {
        if tab != SettingsTab::General {
            self.clear_revealed_pq_secret();
        }
        self.route = Route::Settings;
        self.settings_tab = tab;
        self.engine_picker_open = false;
        self.composer_plus_menu_open = false;
        self.company_switcher_open = false;
        self.user_menu_open = false;
        self.update_modal_open = false;
    }

    /// Opens Settings directly on the General tab (where Harnesses live) and closes any open picker popover.
    pub fn open_harnesses_settings(&mut self) {
        self.open_settings(SettingsTab::General);
    }

    /// Loads persisted state from `~/.config/eigna-bots/state.json`, or creates a clean first-run state.
    pub fn load_or_bootstrap() -> Self {
        let dir = default_config_dir();
        let mut state = Self::load_or_bootstrap_from(&dir);
        state.learning_observations = load_observations_jsonl(&default_learning_queue_path());
        state
    }

    pub fn load_or_bootstrap_from(dir: &Path) -> Self {
        let mut state = Self::bootstrap();
        if let Some(saved) = load_state_from_dir(dir) {
            state.apply_persisted(saved);
        }
        state
    }

    pub fn apply_persisted(&mut self, saved: PersistedAppState) {
        let resolved_owner = persisted_state_owner_email(&saved);
        if !saved.user_name.trim().is_empty() {
            self.user_name = saved.user_name;
        }
        if !saved.company.trim().is_empty() {
            self.company = saved.company;
        }
        if !saved.eigna_api_base.trim().is_empty() {
            self.eigna_api_base = saved.eigna_api_base;
        }
        self.theme_mode = saved.theme_mode;
        self.ui_font = saved.ui_font;
        if !saved.conversations.is_empty() {
            self.conversations = saved.conversations;
        }
        self.messages_by_conversation = saved.messages_by_conversation;
        for conv in &self.conversations {
            self.messages_by_conversation
                .entry(conv.id.clone())
                .or_default();
        }
        let mut pruned_legacy_ids = HashSet::new();
        if !saved.coworkers.is_empty() {
            self.coworkers = saved.coworkers;
            pruned_legacy_ids = prune_untouched_legacy_starter_bots(
                &mut self.coworkers,
                &self.conversations,
                &self.messages_by_conversation,
            );
            if !pruned_legacy_ids.is_empty() {
                self.conversations.retain(|conv| {
                    !pruned_legacy_ids.contains(&conv.coworker_id)
                        || conversation_has_user_messages(&conv.id, &self.messages_by_conversation)
                });
                let kept_conv_ids: HashSet<String> =
                    self.conversations.iter().map(|c| c.id.clone()).collect();
                self.messages_by_conversation
                    .retain(|cid, _| kept_conv_ids.contains(cid));
                if self.conversations.is_empty() {
                    let initial_conv = ConversationSummary {
                        id: "conv-1".into(),
                        title: "New conversation".into(),
                        coworker_id: self
                            .coworkers
                            .first()
                            .map(|c| c.id.clone())
                            .unwrap_or_else(|| "cw-general".into()),
                        preview: "Ready when you are.".into(),
                        updated_at: "Now".into(),
                        has_unread: false,
                        engine_account_id: None,
                        model_override: None,
                        group_id: None,
                    };
                    self.messages_by_conversation
                        .insert(initial_conv.id.clone(), Vec::new());
                    self.conversations.push(initial_conv);
                }
            }
            if self.coworkers.is_empty() {
                self.coworkers = default_coworkers();
            }
            refresh_legacy_builtin_coworker_copy(&mut self.coworkers);
            // Guarantee the mandatory immutable Orchestrator Bot exists and carries its canonical name.
            self.ensure_orchestrator_bot();
        }
        self.ensure_orchestrator_bot();
        self.engine_accounts = saved.engine_accounts;
        for acc in &mut self.engine_accounts {
            if acc.kind == EngineKind::Antigravity {
                if !acc.discovered_models.is_empty() {
                    acc.discovered_models = deduplicate_antigravity_models(&acc.discovered_models);
                }
                if let Some(mid) = acc.model_id.as_deref() {
                    let base = normalize_antigravity_base_model(mid);
                    acc.model_id = if base.is_empty() { None } else { Some(base) };
                }
            }
            if acc.kind.is_local_cli() && acc.discovered_models.is_empty() {
                acc.discovered_models = acc.kind.fallback_discovered_models();
                if acc
                    .model_id
                    .as_deref()
                    .map(str::trim)
                    .unwrap_or("")
                    .is_empty()
                {
                    acc.model_id = acc.discovered_models.first().cloned();
                }
            }
        }
        self.coworker_engine_bindings = saved.coworker_engine_bindings;
        if !pruned_legacy_ids.is_empty() {
            self.coworker_engine_bindings
                .retain(|b| !pruned_legacy_ids.contains(&b.agent_id));
        }
        self.routines = saved.routines;
        self.migrate_legacy_routines();
        self.approvals = saved.approvals;
        self.plugins = saved.plugins;
        self.custom_mcp_plugins = saved.custom_mcp_plugins;
        for p in &self.plugins {
            if let Some(dir_app) = self
                .plugin_directory
                .apps
                .iter_mut()
                .find(|a| a.slug == p.id || a.name.eq_ignore_ascii_case(&p.name))
            {
                dir_app.enabled = p.enabled;
            }
        }
        self.models = saved.models;
        self.auto_learning_items = saved.auto_learning_items;
        self.helpful_message_ids = saved.helpful_message_ids.into_iter().collect();

        if self
            .coworkers
            .iter()
            .any(|c| c.id == saved.selected_coworker_id)
        {
            self.selected_coworker_id = saved.selected_coworker_id;
        } else if let Some(first) = self.coworkers.first() {
            self.selected_coworker_id = first.id.clone();
        }

        if self
            .conversations
            .iter()
            .any(|c| c.id == saved.selected_conversation_id)
        {
            self.selected_conversation_id = saved.selected_conversation_id;
        } else if let Some(first) = self.conversations.first() {
            self.selected_conversation_id = first.id.clone();
        }

        self.selected_model_id = saved.selected_model_id.map(|m| {
            if m == "eigna-default" {
                DEFAULT_EIGNA_MODEL_ID.to_string()
            } else {
                m
            }
        });
        let agy_account_ids: HashSet<String> = self
            .engine_accounts
            .iter()
            .filter(|a| a.kind == EngineKind::Antigravity)
            .map(|a| a.id.clone())
            .collect();
        for binding in &mut self.coworker_engine_bindings {
            if binding.model_override.as_deref() == Some("eigna-default") {
                binding.model_override = Some(DEFAULT_EIGNA_MODEL_ID.to_string());
            }
            if binding
                .engine_account_id
                .as_deref()
                .is_some_and(|id| agy_account_ids.contains(id))
            {
                if let Some(mid) = binding.model_override.clone() {
                    let (base, suffix_effort) = split_antigravity_model_effort_suffix(&mid);
                    if let Some(eff) = suffix_effort {
                        if binding.reasoning_effort == ReasoningEffort::default() {
                            binding.reasoning_effort = eff;
                        }
                    }
                    binding.model_override = if base.is_empty() {
                        None
                    } else {
                        Some(base.to_string())
                    };
                }
            }
            if binding.reasoning_effort == ReasoningEffort::None {
                binding.reasoning_effort = ReasoningEffort::Low;
            }
        }
        for conv in &mut self.conversations {
            if conv.model_override.as_deref() == Some("eigna-default") {
                conv.model_override = Some(DEFAULT_EIGNA_MODEL_ID.to_string());
            }
            if conv
                .engine_account_id
                .as_deref()
                .is_some_and(|id| agy_account_ids.contains(id))
            {
                if let Some(mid) = conv.model_override.clone() {
                    let base = normalize_antigravity_base_model(&mid);
                    conv.model_override = if base.is_empty() { None } else { Some(base) };
                }
            }
        }
        // Keep per-Bot persisted model_id, harness_id, reasoning_effort, and speed_tier
        // synchronized with coworker_engine_bindings (backward-compatible with pre-v0.4.1 state.json).
        for cw in &mut self.coworkers {
            if cw.model_id.as_deref() == Some("eigna-default") {
                cw.model_id = Some(DEFAULT_EIGNA_MODEL_ID.to_string());
            }
            if cw
                .harness_id
                .as_deref()
                .is_some_and(|id| agy_account_ids.contains(id))
            {
                if let Some(mid) = cw.model_id.clone() {
                    let (base, suffix_effort) = split_antigravity_model_effort_suffix(&mid);
                    if let Some(eff) = suffix_effort {
                        if cw.reasoning_effort == ReasoningEffort::default() {
                            cw.reasoning_effort = eff;
                        }
                    }
                    cw.model_id = if base.is_empty() {
                        None
                    } else {
                        Some(base.to_string())
                    };
                }
            }
            if cw.reasoning_effort == ReasoningEffort::None {
                cw.reasoning_effort = ReasoningEffort::Low;
            }
            if let Some(binding) = self
                .coworker_engine_bindings
                .iter_mut()
                .find(|b| b.agent_id == cw.id)
            {
                if cw.model_id.is_none() && binding.model_override.is_some() {
                    cw.model_id = binding.model_override.clone();
                } else if binding.model_override.is_none() && cw.model_id.is_some() {
                    binding.model_override = cw.model_id.clone();
                }
                if cw.harness_id.is_none() && binding.engine_account_id.is_some() {
                    cw.harness_id = binding.engine_account_id.clone();
                } else if binding.engine_account_id.is_none() && cw.harness_id.is_some() {
                    binding.engine_account_id = cw.harness_id.clone();
                }
                if cw.reasoning_effort != ReasoningEffort::default()
                    && binding.reasoning_effort == ReasoningEffort::default()
                {
                    binding.reasoning_effort = cw.reasoning_effort;
                } else {
                    cw.reasoning_effort = binding.reasoning_effort;
                }
                if cw.speed_tier != SpeedTier::default()
                    && binding.speed_tier == SpeedTier::default()
                {
                    binding.speed_tier = cw.speed_tier;
                } else {
                    cw.speed_tier = binding.speed_tier;
                }
                if !cw.auto_approve_permissions && binding.auto_approve_permissions {
                    binding.auto_approve_permissions = cw.auto_approve_permissions;
                } else {
                    cw.auto_approve_permissions = binding.auto_approve_permissions;
                }
            } else if cw.model_id.is_some()
                || cw.harness_id.is_some()
                || cw.reasoning_effort != ReasoningEffort::default()
                || cw.speed_tier != SpeedTier::default()
                || !cw.auto_approve_permissions
            {
                self.coworker_engine_bindings.push(AgentEngineBinding {
                    agent_id: cw.id.clone(),
                    engine_account_id: cw.harness_id.clone(),
                    model_override: cw.model_id.clone(),
                    reasoning_effort: cw.reasoning_effort,
                    speed_tier: cw.speed_tier,
                    auto_approve_permissions: cw.auto_approve_permissions,
                    updated_at: None,
                });
            }
        }
        self.show_plugins_notice = saved.show_plugins_notice;
        // Always keep `eigna_only_mode` disabled on load so a previously toggled persisted flag
        // never silently blocks external harnesses (Claude Code / Codex / Antigravity).
        let _ = saved.eigna_only_mode;
        self.eigna_only_mode = false;
        self.auto_router_enabled = saved.auto_router_enabled;
        self.learn_from_external_harnesses = saved.learn_from_external_harnesses;
        self.joined_memory_enabled = saved.joined_memory_enabled;
        let saved_markets_url = saved.markets_mcp_url.trim().to_string();
        if !saved_markets_url.is_empty() {
            if !saved.markets_mcp_url_customized
                && saved_markets_url == LEGACY_LOCAL_MARKETS_MCP_URL
            {
                self.markets_mcp_url = DEFAULT_MARKETS_MCP_URL.into();
                self.markets_mcp_url_customized = false;
            } else {
                self.markets_mcp_url = saved_markets_url;
                self.markets_mcp_url_customized = saved.markets_mcp_url_customized
                    || self.markets_mcp_url != DEFAULT_MARKETS_MCP_URL;
            }
        }
        self.account_owner_email = resolved_owner;
        self.eigna_account = saved.eigna_account;
        self.onboarding_completed = saved.onboarding_completed;
        self.shared_vm_config = saved.shared_vm_config;
        self.cloud_quota = saved.cloud_quota;
        self.sync_cloud_quota_counts();
        self.refresh_local_device_hosted_bots();
        if !saved.known_devices.is_empty() {
            let offline_cached: Vec<WorkspaceDevice> = saved
                .known_devices
                .into_iter()
                .map(|mut d| {
                    d.online = false;
                    d.is_current_device = false;
                    d
                })
                .collect();
            self.workspace_devices = merge_workspace_devices(&self.current_device, offline_cached);
        }
        self.groups = saved.groups;
        self.active_group_id = saved
            .active_group_id
            .filter(|gid| self.groups.iter().any(|g| g.id == *gid));
        self.bot_sync_revision = saved.bot_sync_revision.max(0);
        self.deleted_bot_ids = saved.deleted_bot_ids;
        cap_deleted_bot_tombstones(&mut self.deleted_bot_ids);
        self.deleted_group_ids = saved.deleted_group_ids;
        self.deleted_routine_ids = saved.deleted_routine_ids;
        self.org_brand_theme = saved.org_brand_theme.and_then(|t| t.validated().ok());
        self.use_org_brand_theme = saved.use_org_brand_theme;
        self.last_seen_feature_modal_version = saved.last_seen_feature_modal_version;
        self.hide_orchestrator_bot = saved.hide_orchestrator_bot;
        self.remote_mobile_acp_enabled = saved.remote_mobile_acp_enabled;
        self.language = AppLanguage::from_code(&saved.language);
        self.sidebar_open = saved.sidebar_open;
        self.onboarding_focus = saved.onboarding_focus;
        if let Some(ref palette) = self.org_brand_theme {
            self.theming_draft = palette.clone();
        }
        self.ensure_orchestrator_bot();
        self.normalize_vm_topology();
        if self
            .coworker_by_id(&self.selected_coworker_id)
            .is_none_or(CoWorker::is_sub_bot)
        {
            self.selected_coworker_id = self.vm_owner_bot_id(&self.selected_coworker_id);
            if self.coworker_by_id(&self.selected_coworker_id).is_none() {
                self.selected_coworker_id = ORCHESTRATOR_BOT_ID.to_string();
            }
        }
        if let Some(cw) = self.coworker_by_id(&self.selected_coworker_id) {
            self.computer.active_coworker = cw.name.clone();
        }
    }

    pub fn to_persisted(&self) -> PersistedAppState {
        let plugins = self
            .plugin_directory
            .apps
            .iter()
            .map(|app| PluginItem {
                id: app.slug.clone(),
                name: app.name.clone(),
                description: app.description.clone(),
                enabled: app.enabled,
                scope: app
                    .categories
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "workspace".into()),
            })
            .collect();

        let mut helpful: Vec<String> = self.helpful_message_ids.iter().cloned().collect();
        helpful.sort();

        PersistedAppState {
            schema_version: 2,
            user_name: self.user_name.clone(),
            company: self.company.clone(),
            theme_mode: self.theme_mode,
            ui_font: self.ui_font,
            eigna_api_base: self.eigna_api_base.clone(),
            coworkers: self.coworkers.clone(),
            conversations: self.conversations.clone(),
            messages_by_conversation: self.messages_by_conversation.clone(),
            engine_accounts: self.engine_accounts.clone(),
            coworker_engine_bindings: self.coworker_engine_bindings.clone(),
            routines: self.routines.clone(),
            approvals: self.approvals.clone(),
            plugins,
            custom_mcp_plugins: self.custom_mcp_plugins.clone(),
            models: self.models.clone(),
            auto_learning_items: self.auto_learning_items.clone(),
            helpful_message_ids: helpful,
            selected_coworker_id: self.selected_coworker_id.clone(),
            selected_conversation_id: self.selected_conversation_id.clone(),
            selected_model_id: self.selected_model_id.clone(),
            show_plugins_notice: self.show_plugins_notice,
            eigna_only_mode: self.eigna_only_mode,
            auto_router_enabled: self.auto_router_enabled,
            learn_from_external_harnesses: self.learn_from_external_harnesses,
            joined_memory_enabled: self.joined_memory_enabled,
            markets_mcp_url: self.markets_mcp_url.clone(),
            markets_mcp_url_customized: self.markets_mcp_url_customized,
            eigna_account: self.eigna_account.clone(),
            account_owner_email: self.active_account_owner_email(),
            onboarding_completed: self.onboarding_completed,
            shared_vm_config: self.shared_vm_config.clone(),
            cloud_quota: self.cloud_quota.clone(),
            known_devices: self
                .workspace_devices
                .iter()
                .filter(|d| !d.is_current_device && d.device_id != self.current_device.device_id)
                .cloned()
                .collect(),
            groups: self.groups.clone(),
            active_group_id: self.active_group_id.clone(),
            bot_sync_revision: self.bot_sync_revision,
            deleted_bot_ids: self.deleted_bot_ids.clone(),
            deleted_group_ids: self.deleted_group_ids.clone(),
            deleted_routine_ids: self.deleted_routine_ids.clone(),
            org_brand_theme: self.org_brand_theme.clone(),
            use_org_brand_theme: self.use_org_brand_theme,
            last_seen_feature_modal_version: self.last_seen_feature_modal_version.clone(),
            hide_orchestrator_bot: self.hide_orchestrator_bot,
            remote_mobile_acp_enabled: self.remote_mobile_acp_enabled,
            language: self.language.code().to_string(),
            sidebar_open: self.sidebar_open,
            onboarding_focus: self.onboarding_focus.clone(),
        }
    }

    pub fn save_to_disk(&self) {
        let dir = default_config_dir();
        let _ = save_state_to_dir(&dir, &self.to_persisted());
    }

    pub fn save_to_dir(&self, dir: &Path) -> Result<(), String> {
        save_state_to_dir(dir, &self.to_persisted())
    }

    /// Returns the normalized account email used to isolate per-account Joined Memory on disk.
    pub fn joined_memory_account_email(&self) -> String {
        self.eigna_account
            .as_ref()
            .map(|a| a.email.trim().to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| "local-default@eigna.local".to_string())
    }

    /// Loads the per-account Joined Memory store for the currently signed-in email.
    pub fn load_account_joined_memory_from_dir(&mut self, dir: &Path) {
        let email = self.joined_memory_account_email();
        self.joined_memory_store = crate::joined_memory::load_joined_memory(dir, &email);
    }

    /// Creates (or selects an existing) `Secretary Bot` using the `Founder / CEO · Secretary Bot`
    /// preset, enables `joined_memory_enabled = true`, and opens its chat route.
    pub fn create_secretary_bot(&mut self) -> CoWorker {
        self.joined_memory_enabled = true;
        if let Some(existing) = self
            .coworkers
            .iter()
            .find(|c| !c.is_sub_bot() && c.name.eq_ignore_ascii_case(SECRETARY_BOT_NAME))
            .cloned()
        {
            self.open_bot_workspace(&existing.id);
            self.route = Route::Chat;
            self.status_banner =
                Some("Opened Secretary Bot · Joined cross-harness memory enabled.".into());
            return existing;
        }
        let created = crate::views::forge::forge_coworker_with_binding(
            self,
            SECRETARY_BOT_NAME,
            SECRETARY_BOT_ROLE,
            SECRETARY_BOT_INSTRUCTIONS,
        );
        self.open_bot_workspace(&created.id);
        self.route = Route::Chat;
        self.status_banner =
            Some("Created Secretary Bot · Scanning local harnesses for Joined Memory…".into());
        created
    }

    pub fn coworker_by_id(&self, id: &str) -> Option<&CoWorker> {
        self.coworkers.iter().find(|c| c.id == id)
    }

    pub fn active_messages(&self) -> &[ChatMessage] {
        self.messages_by_conversation
            .get(&self.selected_conversation_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn messages_for(&self, conv_id: &str) -> &[ChatMessage] {
        self.messages_by_conversation
            .get(conv_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn push_message(&mut self, conv_id: &str, msg: ChatMessage) {
        let should_refresh_canvas = msg.role == "assistant"
            && conv_id == self.selected_conversation_id
            && self.right_panel_open
            && self.right_panel_tab == BotPanelTab::Canvas;
        let maybe_canvas_update = if should_refresh_canvas {
            crate::canvas_artifacts::extract_chat_artifacts(&msg.content).primary_artifact()
        } else {
            None
        };
        self.messages_by_conversation
            .entry(conv_id.to_string())
            .or_default()
            .push(msg);
        if let Some(updated_artifact) = maybe_canvas_update {
            self.active_canvas_artifact = Some(updated_artifact);
            self.canvas_revision = self.canvas_revision.saturating_add(1).max(1);
            self.canvas_selected_candle = None;
            self.canvas_selected_line = None;
        }
    }

    pub fn open_in_canvas(&mut self, artifact: crate::canvas_artifacts::CanvasArtifact) {
        let same_target = self
            .active_canvas_artifact
            .as_ref()
            .is_some_and(|cur| cur.title() == artifact.title());
        self.active_canvas_artifact = Some(artifact);
        self.secretary_canvas_mode = false;
        self.canvas_revision = if same_target {
            self.canvas_revision.max(1)
        } else {
            1
        };
        self.canvas_selected_candle = None;
        self.canvas_selected_line = None;
        self.right_panel_open = true;
        self.right_panel_tab = BotPanelTab::Canvas;
    }

    pub fn active_account_email(&self) -> String {
        self.eigna_account
            .as_ref()
            .map(|a| a.email.clone())
            .unwrap_or_default()
    }

    pub fn is_telegram_paired(&self, bot_id: &str) -> bool {
        let owner_id = self.vm_owner_bot_id(bot_id);
        self.channel_pairing_states
            .get(&owner_id)
            .map(|channels| {
                channels.iter().any(|c| {
                    c.channel.eq_ignore_ascii_case("telegram")
                        && matches!(
                            c.status.trim().to_ascii_lowercase().as_str(),
                            "connected" | "paired"
                        )
                })
            })
            .unwrap_or(false)
    }

    pub fn is_active_bot_secretary(&self) -> bool {
        self.coworker_by_id(&self.selected_coworker_id)
            .map(|cw| {
                let name_low = cw.name.to_ascii_lowercase();
                let role_low = cw.role.to_ascii_lowercase();
                name_low.contains("secretary")
                    || role_low.contains("secretary")
                    || role_low.contains("founder")
                    || role_low.contains("chief of staff")
            })
            .unwrap_or(false)
    }

    pub fn close_canvas(&mut self) {
        self.active_canvas_artifact = None;
        self.canvas_selected_candle = None;
        self.canvas_selected_line = None;
        if self.right_panel_tab == BotPanelTab::Canvas {
            self.right_panel_tab = if self.active_group_id.is_some() {
                BotPanelTab::Routines
            } else {
                BotPanelTab::Screen
            };
        }
    }

    pub fn toggle_canvas_selected_candle(&mut self, idx: usize) {
        if self.canvas_selected_candle == Some(idx) {
            self.canvas_selected_candle = None;
        } else {
            self.canvas_selected_candle = Some(idx);
        }
    }

    pub fn toggle_canvas_selected_line(&mut self, idx: usize) {
        if self.canvas_selected_line == Some(idx) {
            self.canvas_selected_line = None;
        } else {
            self.canvas_selected_line = Some(idx);
        }
    }

    /// Creates a brand-new conversation for `coworker_id`, selects it, and returns its id.
    pub fn create_conversation(&mut self, coworker_id: &str, title: Option<String>) -> String {
        let slug: String = coworker_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(24)
            .collect();
        let prefix = if slug.is_empty() {
            "conv".to_string()
        } else {
            format!("conv-{slug}")
        };
        let mut num = self
            .conversations
            .iter()
            .filter(|c| c.coworker_id == coworker_id)
            .count()
            + 1;
        let mut id = format!("{prefix}-{num}");
        while self.conversations.iter().any(|c| c.id == id) {
            num += 1;
            id = format!("{prefix}-{num}");
        }
        let summary = ConversationSummary {
            id: id.clone(),
            title: title.unwrap_or_else(|| "New conversation".into()),
            coworker_id: coworker_id.to_string(),
            preview: "Ready when you are.".into(),
            updated_at: "Now".into(),
            has_unread: false,
            engine_account_id: None,
            model_override: None,
            group_id: None,
        };
        self.conversations.insert(0, summary);
        self.messages_by_conversation.insert(id.clone(), Vec::new());
        self.selected_conversation_id = id.clone();
        self.selected_coworker_id = coworker_id.to_string();
        self.active_group_id = None;
        self.clear_media_gen_progress();
        self.stop_inline_video_playback();
        self.composer_notice = None;
        self.pending_reply = None;
        if let Some(cw) = self.coworker_by_id(coworker_id) {
            self.computer.active_coworker = cw.name.clone();
        }
        let caps = self.active_capabilities_for_conversation(&id);
        self.sync_composer_for_capabilities(&caps);
        id
    }

    /// Guarantees `selected_coworker_id` and `selected_conversation_id` stay atomically aligned
    /// (for non-group chats) so the chat header, thread messages, composer placeholder, and right
    /// Devices panel never desync after Bot creation or background `bots_sync` reconciliation.
    pub fn ensure_active_conversation_matches_coworker(&mut self) {
        if !self
            .coworkers
            .iter()
            .any(|c| c.id == self.selected_coworker_id)
        {
            self.selected_coworker_id = ORCHESTRATOR_BOT_ID.to_string();
        }
        if let Some(ref active_gid) = self.active_group_id {
            if !self.groups.iter().any(|g| &g.id == active_gid) {
                self.active_group_id = None;
            }
        }
        if self.active_group_id.is_some() {
            return;
        }
        let active_matches = self.conversations.iter().any(|c| {
            c.id == self.selected_conversation_id
                && c.group_id.is_none()
                && c.coworker_id == self.selected_coworker_id
        });
        if !active_matches {
            let target_bot = self.selected_coworker_id.clone();
            if let Some(existing) = self
                .conversations
                .iter()
                .find(|c| c.coworker_id == target_bot && c.group_id.is_none())
                .map(|c| c.id.clone())
            {
                self.selected_conversation_id = existing;
            } else {
                let fresh = self.create_conversation(&target_bot, None);
                self.selected_conversation_id = fresh;
            }
        }
        if let Some(cw) = self.coworker_by_id(&self.selected_coworker_id) {
            self.computer.active_coworker = cw.name.clone();
        }
    }

    pub fn mark_conversation_unread(&mut self, conv_id: &str) {
        if let Some(conv) = self.conversations.iter_mut().find(|c| c.id == conv_id) {
            conv.has_unread = true;
        }
    }

    pub fn clear_conversation_unread(&mut self, conv_id: &str) {
        if let Some(conv) = self.conversations.iter_mut().find(|c| c.id == conv_id) {
            conv.has_unread = false;
        }
    }

    /// Pending approval cards belonging to `conv_id` (matching explicit `conversation_id`
    /// or falling back to approvals for the conversation's Bot when `conversation_id` is unset).
    pub fn pending_approvals_for_conversation(&self, conv_id: &str) -> Vec<&ApprovalItem> {
        let conv_cw = self
            .conversations
            .iter()
            .find(|c| c.id == conv_id)
            .map(|c| c.coworker_id.as_str());
        let first_conv_for_cw = conv_cw.and_then(|cw| {
            self.conversations
                .iter()
                .find(|c| c.coworker_id == cw)
                .map(|c| c.id.as_str())
        });
        self.approvals
            .iter()
            .filter(|a| {
                if a.status != "pending" {
                    return false;
                }
                match a.conversation_id.as_deref() {
                    Some(cid) => cid == conv_id,
                    None => {
                        conv_cw == Some(a.coworker_id.as_str())
                            && first_conv_for_cw == Some(conv_id)
                    }
                }
            })
            .collect()
    }

    pub fn pending_approval_count_for_conversation(&self, conv_id: &str) -> usize {
        self.pending_approvals_for_conversation(conv_id).len()
    }

    pub fn record_event(&mut self, text: impl Into<String>) {
        self.computer.recent_events.insert(0, text.into());
        self.computer.recent_events.truncate(20);
    }

    pub fn pending_approvals_count(&self) -> usize {
        self.approvals
            .iter()
            .filter(|a| a.status == "pending")
            .count()
    }

    /// Marks the app as immediately thinking and stashes the first message if this is a fresh thread.
    pub fn begin_user_turn(&mut self, channel_id: &str, text: &str, now_ms: u64) {
        if self.messages_for(channel_id).is_empty() {
            self.kept_first_messages.keep(channel_id, text, now_ms);
        }
        self.thinking = true;
    }

    /// Clears the stashed first message once the turn completes or is acknowledged.
    pub fn ack_turn_started(&mut self, channel_id: &str) {
        self.kept_first_messages.forget(channel_id);
    }

    /// Updates active channel work and keeps `thinking` true whenever a turn is in flight.
    pub fn set_carried_work(&mut self, work: Vec<ChannelWork>) {
        self.carried_work = work;
        if server_carries_turn(&self.carried_work) {
            self.thinking = true;
        }
    }

    /// Reflects a user-triggered stop or completion of an active turn.
    pub fn mark_turn_stopped(&mut self) {
        self.carried_work.retain(|entry| entry.kind != "turn");
        self.thinking = false;
        self.clear_media_gen_progress();
    }

    /// Switches the active model mid-conversation without resetting the thread.
    pub fn select_model(&mut self, model_id: Option<String>) {
        self.selected_model_id = model_id;
    }

    pub fn apply_detected_local_engines(&mut self, engines: Vec<DetectedLocalEngine>) {
        // Hydrate any already-connected local CLI/HTTP accounts with freshly discovered models
        // so model pickers immediately list real selectable models instead of a flat harness row.
        for det in &engines {
            // Auto-attach Eigna Local Node on startup when reachable on loopback so every Bot can
            // pick locally hosted models in one click without manual configuration.
            if det.kind == EngineKind::EignaLocal && det.installed {
                let already_connected = self.engine_accounts.iter().any(|acc| {
                    acc.kind == EngineKind::EignaLocal
                        && acc.auth_mode == Some(AuthMode::LocalSubscription)
                });
                if !already_connected {
                    let mut discovered = Vec::new();
                    for m in &det.discovered_models {
                        let clean = m.trim();
                        if !clean.is_empty() && !discovered.iter().any(|x| x == clean) {
                            discovered.push(clean.to_string());
                        }
                    }
                    let default_model = discovered.first().cloned();
                    self.upsert_engine_account(EngineAccount {
                        id: "eng-eigna-local".to_string(),
                        kind: EngineKind::EignaLocal,
                        label: det.suggested_label.clone(),
                        auth_mode: Some(AuthMode::LocalSubscription),
                        endpoint: det
                            .default_endpoint
                            .clone()
                            .or_else(|| det.kind.default_endpoint().map(str::to_string)),
                        model_id: default_model,
                        discovered_models: discovered,
                        has_secret: false,
                        created_at: "Just now".into(),
                        updated_at: "Just now".into(),
                    });
                    continue;
                }
            }
            if det.discovered_models.is_empty() {
                continue;
            }
            let matching_ids: Vec<String> = self
                .engine_accounts
                .iter()
                .filter(|acc| {
                    acc.kind == det.kind && acc.auth_mode == Some(AuthMode::LocalSubscription)
                })
                .map(|acc| acc.id.clone())
                .collect();
            for acc_id in matching_ids {
                if det.kind == EngineKind::EignaLocal {
                    if let Some(ep) = det.default_endpoint.as_ref() {
                        if let Some(acc) = self.engine_accounts.iter_mut().find(|a| a.id == acc_id)
                        {
                            acc.endpoint = Some(ep.clone());
                        }
                    }
                }
                self.update_account_discovered_models(&acc_id, det.discovered_models.clone());
            }
        }
        self.detected_local_engines = engines;
    }

    pub fn apply_engine_accounts(
        &mut self,
        accounts: Vec<EngineAccount>,
        bindings: Vec<AgentEngineBinding>,
    ) {
        self.engine_accounts = accounts;
        self.coworker_engine_bindings = bindings;
    }

    pub fn upsert_engine_account(&mut self, account: EngineAccount) {
        if let Some(existing) = self.engine_accounts.iter_mut().find(|a| a.id == account.id) {
            *existing = account;
        } else {
            self.engine_accounts.push(account);
        }
    }

    /// Persists freshly discovered models onto a connected engine account, setting its default
    /// `model_id` to the first discovered model if unset or no longer present.
    pub fn update_account_discovered_models(
        &mut self,
        account_id: &str,
        discovered: Vec<String>,
    ) -> bool {
        let Some(acc) = self.engine_accounts.iter_mut().find(|a| a.id == account_id) else {
            return false;
        };
        let mut deduped: Vec<String> = Vec::new();
        for m in discovered {
            let clean = m.trim();
            if !clean.is_empty() && !deduped.iter().any(|x| x == clean) {
                deduped.push(clean.to_string());
            }
        }
        if acc.kind == EngineKind::Antigravity {
            deduped = deduplicate_antigravity_models(&deduped);
            if let Some(mid) = acc.model_id.as_deref() {
                let base = normalize_antigravity_base_model(mid);
                acc.model_id = if base.is_empty() { None } else { Some(base) };
            }
        }
        if !deduped.is_empty() {
            let current_present = acc
                .model_id
                .as_deref()
                .is_some_and(|cur| deduped.iter().any(|m| m == cur));
            if !current_present {
                acc.model_id = deduped.first().cloned();
            }
            acc.discovered_models = deduped;
            acc.updated_at = "Just now".into();
        }
        true
    }

    pub fn remove_engine_account(&mut self, account_id: &str) {
        self.engine_accounts.retain(|a| a.id != account_id);
        for binding in &mut self.coworker_engine_bindings {
            if binding.engine_account_id.as_deref() == Some(account_id) {
                binding.engine_account_id = None;
                binding.model_override = None;
            }
        }
        for cw in &mut self.coworkers {
            if cw.harness_id.as_deref() == Some(account_id) {
                cw.harness_id = None;
                cw.model_id = None;
            }
        }
        for conv in &mut self.conversations {
            if conv.engine_account_id.as_deref() == Some(account_id) {
                conv.engine_account_id = None;
                conv.model_override = None;
            }
        }
    }

    pub fn upsert_coworker_engine_binding(&mut self, binding: AgentEngineBinding) {
        if let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == binding.agent_id) {
            cw.harness_id = binding.engine_account_id.clone();
            cw.model_id = binding.model_override.clone();
            cw.reasoning_effort = binding.reasoning_effort;
            cw.speed_tier = binding.speed_tier;
            cw.auto_approve_permissions = binding.auto_approve_permissions;
        }
        if let Some(existing) = self
            .coworker_engine_bindings
            .iter_mut()
            .find(|b| b.agent_id == binding.agent_id)
        {
            *existing = binding;
        } else {
            self.coworker_engine_bindings.push(binding);
        }
    }

    pub fn engine_binding_for(&self, agent_id: &str) -> Option<&AgentEngineBinding> {
        self.coworker_engine_bindings
            .iter()
            .find(|b| b.agent_id == agent_id)
    }

    pub fn conversation_by_id(&self, conv_id: &str) -> Option<&ConversationSummary> {
        self.conversations.iter().find(|c| c.id == conv_id)
    }

    /// Single source of truth for a conversation's effective `(engine_account_id, model_override)`.
    /// Uses the conversation's own override pair whenever either field is set, falling back to the
    /// Bot's (`coworker_id`) default binding ONLY when the conversation has no override set.
    pub fn effective_binding_for_conversation(
        &self,
        conv_id: &str,
    ) -> (Option<String>, Option<String>) {
        if let Some(conv) = self.conversation_by_id(conv_id) {
            if conv.engine_account_id.is_some() || conv.model_override.is_some() {
                return (conv.engine_account_id.clone(), conv.model_override.clone());
            }
            let acc_id = self
                .engine_binding_for(&conv.coworker_id)
                .and_then(|b| b.engine_account_id.clone());
            let model_ov = self
                .coworker_selected_model_id(&conv.coworker_id)
                .map(str::to_string);
            return (acc_id, model_ov);
        }
        let acc_id = self
            .engine_binding_for(&self.selected_coworker_id)
            .and_then(|b| b.engine_account_id.clone());
        let model_ov = self
            .coworker_selected_model_id(&self.selected_coworker_id)
            .map(str::to_string);
        (acc_id, model_ov)
    }

    /// Updates ONLY `conv_id`'s engine & model override without mutating the Bot's shared default
    /// binding or any sibling conversations, automatically normalizing legacy Antigravity model
    /// suffixes and clamping effort + speed tier to the new harness & model's supported scales.
    pub fn set_conversation_engine(
        &mut self,
        conv_id: &str,
        engine_account_id: Option<String>,
        model_override: Option<String>,
    ) -> bool {
        let Some(cw_id) = self
            .conversations
            .iter()
            .find(|c| c.id == conv_id)
            .map(|c| c.coworker_id.clone())
        else {
            return false;
        };
        let target_kind = engine_account_id
            .as_deref()
            .and_then(|id| self.engine_accounts.iter().find(|a| a.id == id))
            .map(|a| a.kind)
            .unwrap_or(EngineKind::Eigna);
        let (normalized_override, legacy_suffix_effort) = if target_kind == EngineKind::Antigravity
        {
            match model_override {
                Some(raw) => {
                    let (base, eff) = split_antigravity_model_effort_suffix(&raw);
                    let clean = if base.is_empty() {
                        None
                    } else {
                        Some(base.to_string())
                    };
                    (clean, eff)
                }
                None => (None, None),
            }
        } else {
            (model_override, None)
        };
        if let Some(conv) = self.conversations.iter_mut().find(|c| c.id == conv_id) {
            conv.engine_account_id = engine_account_id;
            conv.model_override = normalized_override;
        }

        let resolved_model = self.resolved_model_id_for_conversation(conv_id);
        let current_effort = self.raw_coworker_reasoning_effort(&cw_id);
        let desired_effort = legacy_suffix_effort.unwrap_or(current_effort);
        let clamped_effort = clamp_effort_for(desired_effort, target_kind, &resolved_model);
        let current_speed = self.raw_coworker_speed_tier(&cw_id);
        let clamped_speed = clamp_speed_tier_for(current_speed, target_kind, &resolved_model);
        if clamped_effort != current_effort || clamped_speed != current_speed {
            let existing = self.engine_binding_for(&cw_id).cloned();
            let binding = AgentEngineBinding {
                agent_id: cw_id.clone(),
                engine_account_id: existing.as_ref().and_then(|b| b.engine_account_id.clone()),
                model_override: existing.as_ref().and_then(|b| b.model_override.clone()),
                reasoning_effort: clamped_effort,
                speed_tier: clamped_speed,
                auto_approve_permissions: existing
                    .as_ref()
                    .map(|b| b.auto_approve_permissions)
                    .unwrap_or_else(|| self.raw_coworker_auto_approve_permissions(&cw_id)),
                updated_at: Some("Just now".into()),
            };
            self.upsert_coworker_engine_binding(binding);
        }
        if conv_id == self.selected_conversation_id {
            let caps = self.active_capabilities_for_conversation(conv_id);
            self.sync_composer_for_capabilities(&caps);
        }
        true
    }

    /// Resolves the bound `EngineAccount` for `conv_id` using its per-conversation override first,
    /// falling back to the Bot's default binding only when unset.
    pub fn resolved_engine_account_for_conversation(
        &self,
        conv_id: &str,
    ) -> Option<&EngineAccount> {
        let (acc_id, _) = self.effective_binding_for_conversation(conv_id);
        let id = acc_id.as_deref()?;
        self.engine_accounts.iter().find(|a| a.id == id)
    }

    /// Resolves the active [`EngineKind`] for `conv_id` so sidebar rows and Chat headers display
    /// each conversation's own harness mark independently.
    pub fn resolved_engine_kind_for_conversation(&self, conv_id: &str) -> EngineKind {
        if let Some(acc) = self.resolved_engine_account_for_conversation(conv_id) {
            return acc.kind;
        }
        EngineKind::Eigna
    }

    /// Resolves [`ModelCapabilities`] for an Eigna model ID using synced `/v1/models` metadata first.
    pub fn capabilities_for_eigna_id(&self, model_id: &str) -> ModelCapabilities {
        let clean = model_id.trim();
        if let Some(model) = self.models.iter().find(|m| m.id == clean) {
            return model.effective_capabilities();
        }
        parse_eigna_model_capabilities(clean, None, None)
    }

    /// Resolves dynamic [`ModelCapabilities`] for the active model/harness bound to `conv_id`.
    pub fn active_capabilities_for_conversation(&self, conv_id: &str) -> ModelCapabilities {
        let kind = self.resolved_engine_kind_for_conversation(conv_id);
        let model_id = self.resolved_model_id_for_conversation(conv_id);
        if kind == EngineKind::Eigna {
            self.capabilities_for_eigna_id(&model_id)
        } else {
            capabilities_for_model(kind, &model_id)
        }
    }

    /// Resolves dynamic [`ModelCapabilities`] for the active model/harness bound to Bot `cw_id`.
    pub fn active_capabilities_for_coworker(&self, cw_id: &str) -> ModelCapabilities {
        let kind = self.resolved_engine_kind_for(cw_id);
        let model_id = if kind == EngineKind::Eigna {
            self.coworker_selected_model_id(cw_id)
                .map(str::to_string)
                .or_else(|| self.selected_model_id.clone())
                .or_else(|| self.models.first().map(|m| m.id.clone()))
                .unwrap_or_else(|| DEFAULT_EIGNA_MODEL_ID.to_string())
        } else {
            let resolved_acc = self.resolved_engine_account_for(cw_id);
            self.coworker_selected_model_id(cw_id)
                .filter(|m| {
                    resolved_acc
                        .map(|a| a.accepts_explicit_model(m))
                        .unwrap_or_else(|| !m.starts_with("eigna-"))
                })
                .map(str::to_string)
                .or_else(|| resolved_acc.and_then(|a| a.model_id.clone()))
                .unwrap_or_else(|| kind.default_model().to_string())
        };
        if kind == EngineKind::Eigna {
            self.capabilities_for_eigna_id(&model_id)
        } else {
            capabilities_for_model(kind, &model_id)
        }
    }

    /// Resolves dynamic [`ModelCapabilities`] for whichever composer (Home or Chat) is active.
    pub fn active_composer_capabilities(&self) -> ModelCapabilities {
        if self.route == Route::Home {
            self.active_capabilities_for_coworker(&self.selected_coworker_id)
        } else {
            self.active_capabilities_for_conversation(&self.selected_conversation_id)
        }
    }

    /// Computes the active media generation mode for `caps` (defaulting to `Video` when `video_gen`).
    pub fn effective_media_mode(&self, caps: &ModelCapabilities) -> Option<MediaGenMode> {
        let modes = caps.available_media_modes();
        if modes.is_empty() || (self.composer_media_mode_dismissed && caps.text_out && caps.tools) {
            None
        } else if modes.contains(&self.media_gen_mode) {
            Some(self.media_gen_mode)
        } else {
            modes.first().copied()
        }
    }

    /// Computes the dynamic Chat composer placeholder matching the active model's media mode.
    pub fn composer_placeholder_for_conversation(&self, conv_id: &str) -> String {
        let caps = self.active_capabilities_for_conversation(conv_id);
        match self.effective_media_mode(&caps) {
            Some(MediaGenMode::Video) => "Describe the video you want to generate...".into(),
            Some(MediaGenMode::Motion) => {
                "Optional: describe scene or name a trained character (e.g. Maya)...".into()
            }
            Some(MediaGenMode::Swap) => {
                "Optional: describe lighting or name a trained character (e.g. Maya)...".into()
            }
            Some(MediaGenMode::Image) => "Describe the image you want to generate...".into(),
            None => {
                if let Some(group_name) = self
                    .active_group_id
                    .as_deref()
                    .and_then(|gid| self.group_by_id(gid))
                    .map(|g| g.name.clone())
                {
                    format!("Message {group_name} (use @Bot to direct)...")
                } else {
                    let cw_name = self
                        .coworker_by_id(&self.selected_coworker_id)
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| "Bot".into());
                    format!("Message {cw_name}...")
                }
            }
        }
    }

    /// Computes the dynamic Home composer placeholder matching the active model's media mode.
    pub fn composer_placeholder_for_home(&self) -> String {
        let caps = self.active_capabilities_for_coworker(&self.selected_coworker_id);
        match self.effective_media_mode(&caps) {
            Some(MediaGenMode::Video) => "Describe the video you want to generate...".into(),
            Some(MediaGenMode::Motion) => {
                "Optional: describe scene or name a trained character (e.g. Maya)...".into()
            }
            Some(MediaGenMode::Swap) => {
                "Optional: describe lighting or name a trained character (e.g. Maya)...".into()
            }
            Some(MediaGenMode::Image) => "Describe the image you want to generate...".into(),
            None => "Message...".into(),
        }
    }

    /// Clears the staged attachment, image preview, and capability/reference metadata.
    pub fn clear_attachment(&mut self) {
        self.attached_file = None;
        self.attached_file_meta = None;
        self.staged_attachments.clear();
        self.ref_image_path = None;
        self.ref_image_name = None;
        self.ref_image_b64 = None;
    }

    /// Removes a single staged attachment chip by `id` and syncs legacy single-attachment fields.
    pub fn remove_staged_attachment(&mut self, id: &str) {
        self.staged_attachments.retain(|a| a.id != id);
        if self.staged_attachments.is_empty() {
            self.clear_attachment();
            return;
        }
        // Sync primary image preview & legacy attached_file from remaining staged attachments.
        if let Some(img) = self
            .staged_attachments
            .iter()
            .rev()
            .find(|a| a.asset_kind == crate::clipboard_media::ClipboardAssetKind::Image)
        {
            self.ref_image_path = img.path.as_deref().map(std::path::PathBuf::from);
            self.ref_image_name = Some(img.filename.clone());
            self.ref_image_b64 = img.reference_image_b64.clone();
        } else {
            self.ref_image_path = None;
            self.ref_image_name = None;
            self.ref_image_b64 = None;
        }
        if let Some(last) = self.staged_attachments.last() {
            self.attached_file = Some((last.filename.clone(), last.snippet.clone()));
            self.attached_file_meta = Some(AttachedFileMeta {
                path: last.path.clone(),
                route: last.route,
                reference_image_b64: last.reference_image_b64.clone(),
                is_image: last.asset_kind == crate::clipboard_media::ClipboardAssetKind::Image,
                is_video: last.asset_kind == crate::clipboard_media::ClipboardAssetKind::Video,
            });
        }
    }

    fn push_staged_attachment(&mut self, item: StagedComposerAttachment) {
        if let Some(ref path) = item.path {
            if let Some(existing) = self
                .staged_attachments
                .iter_mut()
                .find(|a| a.path.as_deref() == Some(path.as_str()))
            {
                *existing = item;
                return;
            }
        }
        if self.staged_attachments.len() >= 8 {
            self.staged_attachments.remove(0);
        }
        self.staged_attachments.push(item);
    }

    /// Stages a message reply quote in the composer (transient, cleared on send/Esc/switch).
    pub fn set_pending_reply(&mut self, quote: ReplyQuote) {
        self.pending_reply = Some(quote);
    }

    /// Clears any pending reply quote from the composer, returning true if one was active.
    pub fn clear_pending_reply(&mut self) -> bool {
        self.pending_reply.take().is_some()
    }

    /// Returns true when any file or clipboard/reference image is staged in the composer.
    pub fn has_composer_attachment(&self) -> bool {
        !self.staged_attachments.is_empty()
            || self.attached_file.is_some()
            || self.ref_image_path.is_some()
            || self.ref_image_b64.is_some()
    }

    /// Stages a clipboard-pasted image into both preview (`ref_image_*`) and composer attachment
    /// state so the visual thumbnail card appears immediately across every model type (media,
    /// vision, and general chat), and automatically forwards as `reference_image_b64` on video,
    /// motion, swap, or image turns.
    pub fn stage_pasted_image(
        &mut self,
        prepared: crate::clipboard_media::PreparedPastedImage,
        caps: &ModelCapabilities,
    ) {
        let path_str = prepared.path.to_string_lossy().to_string();
        let next_idx = self.staged_attachments.len() + 1;
        self.ref_image_path = Some(prepared.path);
        self.ref_image_name = Some(prepared.filename.clone());
        self.ref_image_b64 = Some(prepared.reference_image_b64.clone());
        self.attached_file = Some((prepared.filename.clone(), prepared.snippet.clone()));
        self.attached_file_meta = Some(AttachedFileMeta {
            path: Some(path_str.clone()),
            route: AttachmentRoute::Direct,
            reference_image_b64: Some(prepared.reference_image_b64.clone()),
            is_image: true,
            is_video: false,
        });
        self.push_staged_attachment(StagedComposerAttachment {
            id: format!("att-img-{next_idx}-{}", prepared.byte_len),
            filename: prepared.filename,
            snippet: prepared.snippet,
            path: Some(path_str),
            asset_kind: crate::clipboard_media::ClipboardAssetKind::Image,
            byte_len: prepared.byte_len as u64,
            duration_label: None,
            route: AttachmentRoute::Direct,
            reference_image_b64: Some(prepared.reference_image_b64),
        });
        if caps.accepts_images() {
            self.composer_notice = None;
        } else {
            self.composer_notice = Some(
                "Image preview staged. Switch to a vision or media model to use it as visual input."
                    .into(),
            );
        }
    }

    /// Updates cached `poster_path` and `preview_frames` on a stored video message after lazy extraction.
    pub fn update_generated_video_preview(
        &mut self,
        msg_id: &str,
        poster_path: Option<String>,
        preview_frames: Vec<String>,
    ) -> bool {
        for messages in self.messages_by_conversation.values_mut() {
            if let Some(msg) = messages.iter_mut().find(|m| m.id == msg_id) {
                if let Some(asset) = msg.generated_media.as_mut() {
                    if poster_path.is_some() {
                        asset.poster_path = poster_path;
                    }
                    if !preview_frames.is_empty() {
                        asset.preview_frames = preview_frames;
                    }
                    return true;
                }
            }
        }
        false
    }

    /// Clears the staged driving reference video and resets performer consent (fail-closed).
    pub fn clear_reference_video(&mut self) {
        self.ref_video_path = None;
        self.ref_video_name = None;
        self.ref_video_b64 = None;
        self.performer_consent_confirmed = false;
    }

    /// Stages a validated driving reference video for Motion Transfer / Character Swap.
    /// Always resets performer consent to `false` so consent never carries across clips.
    pub fn stage_reference_video(&mut self, name: String, path: String, b64: String) {
        self.ref_video_name = Some(name);
        self.ref_video_path = Some(path);
        self.ref_video_b64 = Some(b64);
        self.performer_consent_confirmed = false;
        self.composer_notice = None;
    }

    /// Fail-closed validation before submitting a Motion Transfer or Character Swap turn.
    pub fn validate_video_edit_submission(&self, caps: &ModelCapabilities) -> Result<(), String> {
        let Some(mode) = self.effective_media_mode(caps) else {
            return Ok(());
        };
        if !mode.is_video_edit() {
            return Ok(());
        }
        let has_ref_video = self
            .ref_video_b64
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty());
        if !has_ref_video {
            return Err(format!(
                "Attach a driving reference video (.mp4, .mov, or .webm) before running {} mode.",
                mode.label()
            ));
        }
        if !self.performer_consent_confirmed {
            return Err(format!(
                "Confirm performer consent before running {} mode.",
                mode.label()
            ));
        }
        Ok(())
    }

    /// Validates an attachment against `caps` before staging it into the composer draft.
    pub fn stage_attachment_with_capabilities(
        &mut self,
        name: String,
        snippet: String,
        path: Option<String>,
        reference_image_b64: Option<String>,
        caps: &ModelCapabilities,
    ) -> Result<AttachmentRoute, String> {
        match caps.validate_attachment(&name) {
            Ok(route) => {
                let asset_kind = crate::clipboard_media::classify_clipboard_asset_extension(&name);
                let is_img = is_image_attachment(&name);
                let is_vid = is_video_attachment(&name);
                let ref_b64 = if is_img { reference_image_b64 } else { None };
                let byte_len = path
                    .as_deref()
                    .and_then(|p| std::fs::metadata(p).ok())
                    .map(|m| m.len())
                    .unwrap_or_else(|| snippet.len() as u64);
                if is_img {
                    self.ref_image_path = path.as_deref().map(std::path::PathBuf::from);
                    self.ref_image_name = Some(name.clone());
                    self.ref_image_b64 = ref_b64.clone();
                }
                self.attached_file = Some((name.clone(), snippet.clone()));
                self.attached_file_meta = Some(AttachedFileMeta {
                    path: path.clone(),
                    route,
                    reference_image_b64: ref_b64.clone(),
                    is_image: is_img,
                    is_video: is_vid,
                });
                let next_idx = self.staged_attachments.len() + 1;
                self.push_staged_attachment(StagedComposerAttachment {
                    id: format!("att-{next_idx}-{byte_len}"),
                    filename: name,
                    snippet,
                    path,
                    asset_kind,
                    byte_len,
                    duration_label: None,
                    route,
                    reference_image_b64: ref_b64,
                });
                self.composer_notice = None;
                Ok(route)
            }
            Err(err) => {
                self.composer_notice = Some(err.clone());
                self.status_banner = Some(err.clone());
                Err(err)
            }
        }
    }

    /// Synchronizes media mode, live duplex toggle, and staged attachment whenever the active model changes.
    pub fn sync_composer_for_capabilities(&mut self, caps: &ModelCapabilities) {
        self.composer_plus_menu_open = false;
        self.composer_media_mode_dismissed = false;
        if !caps.audio_duplex_live {
            self.live_duplex_active = false;
        }
        if let Some(default_mode) = caps.available_media_modes().first().copied() {
            self.media_gen_mode = default_mode;
        }
        if !caps.video_edit {
            self.clear_reference_video();
        }
        if let Some((fname, _)) = self.attached_file.clone() {
            match caps.validate_attachment(&fname) {
                Ok(route) => {
                    if let Some(meta) = self.attached_file_meta.as_mut() {
                        meta.route = route;
                    }
                    if is_image_attachment(&fname)
                        && self
                            .composer_notice
                            .as_deref()
                            .is_some_and(|n| n.contains("Image preview staged"))
                    {
                        self.composer_notice = None;
                    }
                }
                Err(reason) => {
                    self.clear_attachment();
                    self.composer_notice = Some(reason);
                }
            }
        }
    }

    /// Toggles real-time full-duplex audio strictly when `caps.audio_duplex_live == true`.
    pub fn toggle_live_duplex(&mut self, caps: &ModelCapabilities) -> Result<bool, String> {
        if let Err(err) = caps.validate_live_duplex() {
            self.live_duplex_active = false;
            self.composer_notice = Some(err.clone());
            return Err(err);
        }
        self.live_duplex_active = !self.live_duplex_active;
        if self.live_duplex_active {
            self.voice_dictation_active = false;
        }
        self.composer_notice = None;
        Ok(self.live_duplex_active)
    }

    /// Returns true when `conv_id` (or its Bot default) has an explicit engine or model pin.
    pub fn conversation_has_explicit_binding(&self, conv_id: &str) -> bool {
        let (acc_id, model_ov) = self.effective_binding_for_conversation(conv_id);
        let has_acc = acc_id
            .as_deref()
            .is_some_and(|id| self.engine_accounts.iter().any(|a| a.id == id));
        let has_model = model_ov
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty());
        has_acc || has_model
    }

    /// Concise model/harness label for `conv_id` (used in the sidebar row subtitle and Chat header pill).
    pub fn conversation_picker_model_label(&self, conv_id: &str) -> String {
        let (bound_acc_id, bound_model) = self.effective_binding_for_conversation(conv_id);
        let clean_model = bound_model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(acc) = bound_acc_id
            .as_deref()
            .and_then(|id| self.engine_accounts.iter().find(|a| a.id == id))
        {
            if acc.id != EIGNA_ACCOUNT_ENGINE_ID && acc.kind != EngineKind::Eigna {
                if let Some(mid) = clean_model.filter(|m| acc.accepts_explicit_model(m)) {
                    return if acc.kind == EngineKind::Antigravity {
                        normalize_antigravity_base_model(mid)
                    } else {
                        mid.to_string()
                    };
                }
                if let Some(default_mid) = acc
                    .model_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    return if acc.kind == EngineKind::Antigravity {
                        normalize_antigravity_base_model(default_mid)
                    } else {
                        default_mid.to_string()
                    };
                }
                return acc.label.clone();
            }
        }
        if let Some(mid) = clean_model {
            if let Some(m) = self.models.iter().find(|m| m.id == mid) {
                return m.name.clone();
            }
            if mid == DEFAULT_EIGNA_MODEL_ID || mid == "eigna-default" {
                return "Eigna Base".into();
            }
            return mid.to_string();
        }
        let agent_id = self
            .conversation_by_id(conv_id)
            .map(|c| c.coworker_id.as_str())
            .unwrap_or(&self.selected_coworker_id);
        if agent_id == "cw-markets" {
            return "Edel Markets".into();
        }
        if let Some(mid) = &self.selected_model_id {
            if let Some(m) = self.models.iter().find(|m| &m.id == mid) {
                return m.name.clone();
            }
            if mid == DEFAULT_EIGNA_MODEL_ID || mid == "eigna-default" {
                return "Eigna Base".into();
            }
            return mid.clone();
        }
        if let Some(first) = self.models.first() {
            return first.name.clone();
        }
        "Eigna Base".into()
    }

    /// Resolves the concise display badge for a conversation's effective engine or router mode.
    pub fn display_conversation_binding_label(
        &self,
        conv_id: &str,
        has_eigna_auth: bool,
    ) -> String {
        let (bound_acc_id, bound_model) = self.effective_binding_for_conversation(conv_id);
        let clean_model = bound_model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(acc) = bound_acc_id
            .as_deref()
            .and_then(|id| self.engine_accounts.iter().find(|a| a.id == id))
        {
            let chosen_model = clean_model
                .filter(|m| acc.accepts_explicit_model(m))
                .or_else(|| {
                    acc.model_id
                        .as_deref()
                        .map(str::trim)
                        .filter(|m| !m.is_empty())
                });
            if let Some(model) = chosen_model {
                if acc.label.contains(model) {
                    return acc.label.clone();
                }
                return format!("{} · {model}", acc.label);
            }
            return acc.label.clone();
        }
        if let Some(model_override) = clean_model {
            if let Some(m) = self.models.iter().find(|m| m.id == model_override) {
                return m.name.clone();
            }
            if model_override == "eigna-default" || model_override == DEFAULT_EIGNA_MODEL_ID {
                return "Eigna Base".into();
            }
            return format!("Eigna · {model_override}");
        }
        let agent_id = self
            .conversation_by_id(conv_id)
            .map(|c| c.coworker_id.as_str())
            .unwrap_or(&self.selected_coworker_id);
        if agent_id == "cw-markets" {
            return "Edel Markets".into();
        }
        if self.auto_router_enabled {
            return if self.eigna_only_mode {
                "Auto · Eigna".into()
            } else {
                "Auto".into()
            };
        }
        if has_eigna_auth {
            if let Some(mid) = &self.selected_model_id {
                if let Some(m) = self.models.iter().find(|m| &m.id == mid) {
                    return m.name.clone();
                }
                return format!("Eigna · {mid}");
            }
            if let Some(first) = self.models.first() {
                return first.name.clone();
            }
            return "Eigna".into();
        }
        if let Some(first) = self.engine_accounts.first() {
            return first.label.clone();
        }
        "No harness".into()
    }

    /// Ensures a connected `EngineAccount` exists for `kind` (auto-connecting from
    /// `detected_local_engines` when available) and returns it.
    pub fn ensure_local_engine_account(
        &mut self,
        kind: EngineKind,
        preferred_model: Option<String>,
    ) -> EngineAccount {
        if let Some(existing) = self
            .engine_accounts
            .iter()
            .find(|a| a.kind == kind)
            .cloned()
        {
            return existing;
        }
        let detected = self
            .detected_local_engines
            .iter()
            .find(|d| d.kind == kind)
            .cloned();
        let slug = match kind {
            EngineKind::ClaudeCode => "claude-code",
            EngineKind::Codex => "codex",
            EngineKind::Antigravity => "antigravity",
            EngineKind::GeminiCli => "gemini-cli",
            EngineKind::OpenCode => "opencode",
            EngineKind::Cursor => "cursor",
            EngineKind::Ollama => "ollama",
            EngineKind::LmStudio => "lmstudio",
            EngineKind::Anthropic => "anthropic",
            EngineKind::OpenAi => "openai",
            EngineKind::GoogleGemini => "google-gemini",
            EngineKind::OpenRouter => "openrouter",
            EngineKind::Privatemode => "privatemode",
            EngineKind::Eigna => "eigna",
            EngineKind::EignaLocal => "eigna-local",
            EngineKind::OpenAiCompatible => "openai-compatible",
            EngineKind::Custom => "custom",
        };
        let id = if kind == EngineKind::EignaLocal {
            "eng-eigna-local".to_string()
        } else if kind.is_local_cli() || kind.is_local_http() {
            format!("eng-{slug}-local")
        } else {
            format!("eng-{slug}")
        };
        let label = detected
            .as_ref()
            .map(|d| d.suggested_label.clone())
            .unwrap_or_else(|| {
                if kind.is_local_cli() {
                    format!("Local {}", kind.label())
                } else {
                    kind.label().to_string()
                }
            });
        let mut discovered = detected
            .as_ref()
            .map(|d| d.discovered_models.clone())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| kind.fallback_discovered_models());
        let clean_pref = preferred_model
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty());
        if let Some(ref m) = clean_pref {
            if !discovered.iter().any(|existing| existing == m) {
                discovered.insert(0, m.clone());
            }
        }
        let effective_model = clean_pref.or_else(|| discovered.first().cloned());
        let account = EngineAccount {
            id,
            kind,
            label,
            auth_mode: Some(if kind.is_local_cli() || kind.is_local_http() {
                AuthMode::LocalSubscription
            } else {
                AuthMode::ApiKey
            }),
            endpoint: detected
                .as_ref()
                .and_then(|d| d.default_endpoint.clone())
                .or_else(|| kind.default_endpoint().map(str::to_string)),
            model_id: effective_model,
            discovered_models: discovered,
            has_secret: false,
            created_at: "Just now".into(),
            updated_at: "Just now".into(),
        };
        self.upsert_engine_account(account.clone());
        account
    }

    /// Resolves the active model ID for a Bot (used for effort/speed capability lookup).
    pub fn resolved_model_id_for_coworker(&self, agent_id: &str) -> String {
        if let Some(acc) = self.resolved_engine_account_for(agent_id) {
            if acc.id != EIGNA_ACCOUNT_ENGINE_ID && acc.kind != EngineKind::Eigna {
                let raw = self
                    .coworker_selected_model_id(agent_id)
                    .filter(|m| acc.accepts_explicit_model(m))
                    .or_else(|| {
                        acc.model_id
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                    })
                    .map(str::to_string)
                    .or_else(|| acc.available_models().into_iter().next())
                    .unwrap_or_else(|| acc.kind.default_model().to_string());
                return if acc.kind == EngineKind::Antigravity {
                    normalize_antigravity_base_model(&raw)
                } else {
                    raw
                };
            }
        }
        self.coworker_selected_model_id(agent_id)
            .map(str::to_string)
            .or_else(|| self.selected_model_id.clone())
            .or_else(|| self.models.first().map(|m| m.id.clone()))
            .unwrap_or_else(|| DEFAULT_EIGNA_MODEL_ID.to_string())
    }

    /// Resolves the active model ID for `conv_id` using per-conversation overrides first.
    pub fn resolved_model_id_for_conversation(&self, conv_id: &str) -> String {
        let (bound_acc_id, bound_model) = self.effective_binding_for_conversation(conv_id);
        let clean_model = bound_model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(acc) = bound_acc_id
            .as_deref()
            .and_then(|id| self.engine_accounts.iter().find(|a| a.id == id))
        {
            if acc.id != EIGNA_ACCOUNT_ENGINE_ID && acc.kind != EngineKind::Eigna {
                let raw = clean_model
                    .filter(|m| acc.accepts_explicit_model(m))
                    .or_else(|| {
                        acc.model_id
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                    })
                    .map(str::to_string)
                    .or_else(|| acc.available_models().into_iter().next())
                    .unwrap_or_else(|| acc.kind.default_model().to_string());
                return if acc.kind == EngineKind::Antigravity {
                    normalize_antigravity_base_model(&raw)
                } else {
                    raw
                };
            }
        }
        clean_model
            .map(str::to_string)
            .or_else(|| self.selected_model_id.clone())
            .or_else(|| self.models.first().map(|m| m.id.clone()))
            .unwrap_or_else(|| DEFAULT_EIGNA_MODEL_ID.to_string())
    }

    fn raw_coworker_reasoning_effort(&self, agent_id: &str) -> ReasoningEffort {
        let raw = self
            .engine_binding_for(agent_id)
            .map(|b| b.reasoning_effort)
            .or_else(|| self.coworker_by_id(agent_id).map(|c| c.reasoning_effort))
            .unwrap_or_default();
        if raw == ReasoningEffort::None {
            ReasoningEffort::Low
        } else {
            raw
        }
    }

    fn raw_coworker_speed_tier(&self, agent_id: &str) -> SpeedTier {
        self.engine_binding_for(agent_id)
            .map(|b| b.speed_tier)
            .or_else(|| self.coworker_by_id(agent_id).map(|c| c.speed_tier))
            .unwrap_or_default()
    }

    fn raw_coworker_auto_approve_permissions(&self, agent_id: &str) -> bool {
        self.engine_binding_for(agent_id)
            .map(|b| b.auto_approve_permissions)
            .or_else(|| {
                self.coworker_by_id(agent_id)
                    .map(|c| c.auto_approve_permissions)
            })
            .unwrap_or(true)
    }

    /// Returns whether `agent_id` auto-approves external harness permissions (default `true`).
    pub fn coworker_auto_approve_permissions(&self, agent_id: &str) -> bool {
        self.raw_coworker_auto_approve_permissions(agent_id)
    }

    /// Returns whether the active conversation's Bot auto-approves external harness permissions (default `true`).
    pub fn coworker_auto_approve_permissions_for_conversation(&self, conv_id: &str) -> bool {
        let agent_id = self
            .conversation_by_id(conv_id)
            .map(|c| c.coworker_id.as_str())
            .unwrap_or(&self.selected_coworker_id);
        self.raw_coworker_auto_approve_permissions(agent_id)
    }

    /// Returns the persisted reasoning effort for `agent_id`, clamped to its active harness/model
    /// scale (never returning legacy `"Off"`).
    pub fn coworker_reasoning_effort(&self, agent_id: &str) -> ReasoningEffort {
        let raw = self.raw_coworker_reasoning_effort(agent_id);
        let kind = self.resolved_engine_kind_for(agent_id);
        let model_id = self.resolved_model_id_for_coworker(agent_id);
        clamp_effort_for(raw, kind, &model_id)
    }

    /// Returns the effective reasoning effort for `conv_id`, clamped to `conv_id`'s active
    /// harness & model scale.
    pub fn coworker_reasoning_effort_for_conversation(&self, conv_id: &str) -> ReasoningEffort {
        let agent_id = self
            .conversation_by_id(conv_id)
            .map(|c| c.coworker_id.as_str())
            .unwrap_or(&self.selected_coworker_id);
        let raw = self.raw_coworker_reasoning_effort(agent_id);
        let kind = self.resolved_engine_kind_for_conversation(conv_id);
        let model_id = self.resolved_model_id_for_conversation(conv_id);
        clamp_effort_for(raw, kind, &model_id)
    }

    /// Returns the persisted speed tier for `agent_id`, clamped to its active harness/model.
    pub fn coworker_speed_tier(&self, agent_id: &str) -> SpeedTier {
        let raw = self.raw_coworker_speed_tier(agent_id);
        let kind = self.resolved_engine_kind_for(agent_id);
        let model_id = self.resolved_model_id_for_coworker(agent_id);
        clamp_speed_tier_for(raw, kind, &model_id)
    }

    /// Returns the effective speed tier for `conv_id`, clamped to `conv_id`'s active harness/model.
    pub fn coworker_speed_tier_for_conversation(&self, conv_id: &str) -> SpeedTier {
        let agent_id = self
            .conversation_by_id(conv_id)
            .map(|c| c.coworker_id.as_str())
            .unwrap_or(&self.selected_coworker_id);
        let raw = self.raw_coworker_speed_tier(agent_id);
        let kind = self.resolved_engine_kind_for_conversation(conv_id);
        let model_id = self.resolved_model_id_for_conversation(conv_id);
        clamp_speed_tier_for(raw, kind, &model_id)
    }

    /// Updates ONLY `agent_id`'s reasoning effort without altering its model or other Bots,
    /// clamping to the Bot's active harness/model scale and recording the animated origin stop.
    pub fn set_coworker_reasoning_effort(
        &mut self,
        agent_id: &str,
        effort: ReasoningEffort,
    ) -> AgentEngineBinding {
        let kind = self.resolved_engine_kind_for(agent_id);
        let model_id = self.resolved_model_id_for_coworker(agent_id);
        let stops = supported_efforts_for(kind, &model_id);
        let previous = self.coworker_reasoning_effort(agent_id);
        let clamped = clamp_effort_for(effort, kind, &model_id);
        if previous != clamped {
            self.effort_anim_from = Some(effort_position_in_stops(previous, &stops));
            self.effort_anim_seq = self.effort_anim_seq.wrapping_add(1);
        }
        let existing = self.engine_binding_for(agent_id).cloned();
        let binding = AgentEngineBinding {
            agent_id: agent_id.to_string(),
            engine_account_id: existing.as_ref().and_then(|b| b.engine_account_id.clone()),
            model_override: existing.as_ref().and_then(|b| b.model_override.clone()),
            reasoning_effort: clamped,
            speed_tier: existing
                .as_ref()
                .map(|b| b.speed_tier)
                .unwrap_or_else(|| self.raw_coworker_speed_tier(agent_id)),
            auto_approve_permissions: existing
                .as_ref()
                .map(|b| b.auto_approve_permissions)
                .unwrap_or_else(|| self.raw_coworker_auto_approve_permissions(agent_id)),
            updated_at: Some("Just now".into()),
        };
        self.upsert_coworker_engine_binding(binding.clone());
        binding
    }

    /// Updates reasoning effort for the active conversation's Bot, clamping against `conv_id`'s
    /// active harness & model so per-conversation harness overrides retain their full effort scale.
    pub fn set_conversation_reasoning_effort(
        &mut self,
        conv_id: &str,
        effort: ReasoningEffort,
    ) -> AgentEngineBinding {
        let agent_id = self
            .conversation_by_id(conv_id)
            .map(|c| c.coworker_id.clone())
            .unwrap_or_else(|| self.selected_coworker_id.clone());
        let kind = self.resolved_engine_kind_for_conversation(conv_id);
        let model_id = self.resolved_model_id_for_conversation(conv_id);
        let stops = supported_efforts_for(kind, &model_id);
        let previous = self.coworker_reasoning_effort_for_conversation(conv_id);
        let clamped = clamp_effort_for(effort, kind, &model_id);
        if previous != clamped {
            self.effort_anim_from = Some(effort_position_in_stops(previous, &stops));
            self.effort_anim_seq = self.effort_anim_seq.wrapping_add(1);
        }
        let existing = self.engine_binding_for(&agent_id).cloned();
        let binding = AgentEngineBinding {
            agent_id: agent_id.clone(),
            engine_account_id: existing.as_ref().and_then(|b| b.engine_account_id.clone()),
            model_override: existing.as_ref().and_then(|b| b.model_override.clone()),
            reasoning_effort: clamped,
            speed_tier: existing
                .as_ref()
                .map(|b| b.speed_tier)
                .unwrap_or_else(|| self.raw_coworker_speed_tier(&agent_id)),
            auto_approve_permissions: existing
                .as_ref()
                .map(|b| b.auto_approve_permissions)
                .unwrap_or_else(|| self.raw_coworker_auto_approve_permissions(&agent_id)),
            updated_at: Some("Just now".into()),
        };
        self.upsert_coworker_engine_binding(binding.clone());
        binding
    }

    /// Updates `agent_id`'s inference speed tier, clamped to its active harness/model capabilities.
    pub fn set_coworker_speed_tier(
        &mut self,
        agent_id: &str,
        tier: SpeedTier,
    ) -> AgentEngineBinding {
        let kind = self.resolved_engine_kind_for(agent_id);
        let model_id = self.resolved_model_id_for_coworker(agent_id);
        let clamped = clamp_speed_tier_for(tier, kind, &model_id);
        let existing = self.engine_binding_for(agent_id).cloned();
        let binding = AgentEngineBinding {
            agent_id: agent_id.to_string(),
            engine_account_id: existing.as_ref().and_then(|b| b.engine_account_id.clone()),
            model_override: existing.as_ref().and_then(|b| b.model_override.clone()),
            reasoning_effort: existing
                .as_ref()
                .map(|b| b.reasoning_effort)
                .unwrap_or_else(|| self.raw_coworker_reasoning_effort(agent_id)),
            speed_tier: clamped,
            auto_approve_permissions: existing
                .as_ref()
                .map(|b| b.auto_approve_permissions)
                .unwrap_or_else(|| self.raw_coworker_auto_approve_permissions(agent_id)),
            updated_at: Some("Just now".into()),
        };
        self.upsert_coworker_engine_binding(binding.clone());
        binding
    }

    /// Updates speed tier for `conv_id`'s Bot, clamping against `conv_id`'s active harness & model.
    pub fn set_conversation_speed_tier(
        &mut self,
        conv_id: &str,
        tier: SpeedTier,
    ) -> AgentEngineBinding {
        let agent_id = self
            .conversation_by_id(conv_id)
            .map(|c| c.coworker_id.clone())
            .unwrap_or_else(|| self.selected_coworker_id.clone());
        let kind = self.resolved_engine_kind_for_conversation(conv_id);
        let model_id = self.resolved_model_id_for_conversation(conv_id);
        let clamped = clamp_speed_tier_for(tier, kind, &model_id);
        let existing = self.engine_binding_for(&agent_id).cloned();
        let binding = AgentEngineBinding {
            agent_id: agent_id.clone(),
            engine_account_id: existing.as_ref().and_then(|b| b.engine_account_id.clone()),
            model_override: existing.as_ref().and_then(|b| b.model_override.clone()),
            reasoning_effort: existing
                .as_ref()
                .map(|b| b.reasoning_effort)
                .unwrap_or_else(|| self.raw_coworker_reasoning_effort(&agent_id)),
            speed_tier: clamped,
            auto_approve_permissions: existing
                .as_ref()
                .map(|b| b.auto_approve_permissions)
                .unwrap_or_else(|| self.raw_coworker_auto_approve_permissions(&agent_id)),
            updated_at: Some("Just now".into()),
        };
        self.upsert_coworker_engine_binding(binding.clone());
        binding
    }

    /// Updates `agent_id`'s external harness auto-approve permissions toggle.
    pub fn set_coworker_auto_approve_permissions(
        &mut self,
        agent_id: &str,
        enabled: bool,
    ) -> AgentEngineBinding {
        let existing = self.engine_binding_for(agent_id).cloned();
        let binding = AgentEngineBinding {
            agent_id: agent_id.to_string(),
            engine_account_id: existing.as_ref().and_then(|b| b.engine_account_id.clone()),
            model_override: existing.as_ref().and_then(|b| b.model_override.clone()),
            reasoning_effort: existing
                .as_ref()
                .map(|b| b.reasoning_effort)
                .unwrap_or_else(|| self.raw_coworker_reasoning_effort(agent_id)),
            speed_tier: existing
                .as_ref()
                .map(|b| b.speed_tier)
                .unwrap_or_else(|| self.raw_coworker_speed_tier(agent_id)),
            auto_approve_permissions: enabled,
            updated_at: Some("Just now".into()),
        };
        self.upsert_coworker_engine_binding(binding.clone());
        binding
    }

    /// Updates external harness auto-approve permissions for `conv_id`'s active Bot.
    pub fn set_conversation_auto_approve_permissions(
        &mut self,
        conv_id: &str,
        enabled: bool,
    ) -> AgentEngineBinding {
        let agent_id = self
            .conversation_by_id(conv_id)
            .map(|c| c.coworker_id.clone())
            .unwrap_or_else(|| self.selected_coworker_id.clone());
        self.set_coworker_auto_approve_permissions(&agent_id, enabled)
    }

    /// Returns the explicit per-Bot model ID override if set.
    pub fn coworker_selected_model_id(&self, agent_id: &str) -> Option<&str> {
        self.engine_binding_for(agent_id)
            .and_then(|b| b.model_override.as_deref())
            .or_else(|| {
                self.coworker_by_id(agent_id)
                    .and_then(|c| c.model_id.as_deref())
            })
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// Returns true if `agent_id` is currently using an Eigna model (or default Eigna Base).
    pub fn coworker_uses_eigna_model(&self, agent_id: &str) -> bool {
        match self.resolved_engine_account_for(agent_id) {
            Some(acc) => acc.id == EIGNA_ACCOUNT_ENGINE_ID || acc.kind == EngineKind::Eigna,
            None => true,
        }
    }

    /// Concise display name for the active Bot's model/harness in the top-right chat pill.
    pub fn coworker_picker_model_label(&self, agent_id: &str) -> String {
        if let Some(acc) = self.resolved_engine_account_for(agent_id) {
            if acc.id != EIGNA_ACCOUNT_ENGINE_ID && acc.kind != EngineKind::Eigna {
                if let Some(mid) = self
                    .coworker_selected_model_id(agent_id)
                    .filter(|m| acc.accepts_explicit_model(m))
                {
                    return if acc.kind == EngineKind::Antigravity {
                        normalize_antigravity_base_model(mid)
                    } else {
                        mid.to_string()
                    };
                }
                if let Some(default_mid) = acc
                    .model_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    return if acc.kind == EngineKind::Antigravity {
                        normalize_antigravity_base_model(default_mid)
                    } else {
                        default_mid.to_string()
                    };
                }
                return acc.label.clone();
            }
        }
        if let Some(mid) = self.coworker_selected_model_id(agent_id) {
            if let Some(m) = self.models.iter().find(|m| m.id == mid) {
                return m.name.clone();
            }
            if mid == DEFAULT_EIGNA_MODEL_ID || mid == "eigna-default" {
                return "Eigna Base".into();
            }
            return mid.to_string();
        }
        if agent_id == "cw-markets" {
            return "Edel Markets".into();
        }
        if let Some(mid) = &self.selected_model_id {
            if let Some(m) = self.models.iter().find(|m| &m.id == mid) {
                return m.name.clone();
            }
            if mid == DEFAULT_EIGNA_MODEL_ID || mid == "eigna-default" {
                return "Eigna Base".into();
            }
            return mid.clone();
        }
        if let Some(first) = self.models.first() {
            return first.name.clone();
        }
        "Eigna Base".into()
    }

    pub fn toggle_thinking_expanded(&mut self, message_id: &str) -> bool {
        if self.expanded_thinking_ids.contains(message_id) {
            self.expanded_thinking_ids.remove(message_id);
            false
        } else {
            self.expanded_thinking_ids.insert(message_id.to_string());
            true
        }
    }

    /// Assigns (or clears back to Eigna default) the engine account bound to a Bot,
    /// normalizing legacy Antigravity suffixes and clamping `reasoning_effort` + `speed_tier`
    /// cleanly to the newly active harness & model's supported scales.
    pub fn set_coworker_engine(
        &mut self,
        agent_id: &str,
        engine_account_id: Option<String>,
        model_override: Option<String>,
    ) -> AgentEngineBinding {
        let target_kind = engine_account_id
            .as_deref()
            .and_then(|id| self.engine_accounts.iter().find(|a| a.id == id))
            .map(|a| a.kind)
            .unwrap_or(EngineKind::Eigna);
        let (normalized_override, legacy_suffix_effort) = if target_kind == EngineKind::Antigravity
        {
            match model_override {
                Some(raw) => {
                    let (base, eff) = split_antigravity_model_effort_suffix(&raw);
                    let clean = if base.is_empty() {
                        None
                    } else {
                        Some(base.to_string())
                    };
                    (clean, eff)
                }
                None => (None, None),
            }
        } else {
            (model_override, None)
        };

        let resolved_model = normalized_override
            .clone()
            .or_else(|| {
                engine_account_id
                    .as_deref()
                    .and_then(|id| self.engine_accounts.iter().find(|a| a.id == id))
                    .and_then(|a| a.model_id.clone())
            })
            .unwrap_or_else(|| target_kind.default_model().to_string());

        let desired_effort =
            legacy_suffix_effort.unwrap_or_else(|| self.raw_coworker_reasoning_effort(agent_id));
        let reasoning_effort = clamp_effort_for(desired_effort, target_kind, &resolved_model);
        let speed_tier = clamp_speed_tier_for(
            self.raw_coworker_speed_tier(agent_id),
            target_kind,
            &resolved_model,
        );
        let binding = AgentEngineBinding {
            agent_id: agent_id.to_string(),
            engine_account_id,
            model_override: normalized_override,
            reasoning_effort,
            speed_tier,
            auto_approve_permissions: self.raw_coworker_auto_approve_permissions(agent_id),
            updated_at: Some("Just now".into()),
        };
        self.upsert_coworker_engine_binding(binding.clone());
        if self.coworker_uses_cybersecurity_model(agent_id) {
            if let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == agent_id) {
                if cw.runtime_mode == SandboxRuntimeMode::EignaCloud {
                    cw.runtime_mode = SandboxRuntimeMode::LocalFree;
                    cw.cloud_vm_state = CloudVmPowerState::LocalOnly;
                    self.status_banner = Some(CYBERSECURITY_CLOUD_BLOCKED_MSG.into());
                }
            }
            self.sync_cloud_quota_counts();
            self.refresh_local_device_hosted_bots();
        }
        if agent_id == self.selected_coworker_id {
            let caps = self.active_capabilities_for_coworker(agent_id);
            self.sync_composer_for_capabilities(&caps);
        }
        binding
    }

    /// Resolves the bound EngineAccount for `agent_id` (falling back to the first connected engine
    /// if the Bot has no explicit binding and no Eigna models are synced yet).
    pub fn resolved_engine_account_for(&self, agent_id: &str) -> Option<&EngineAccount> {
        if let Some(account_id) = self
            .engine_binding_for(agent_id)
            .and_then(|b| b.engine_account_id.as_deref())
        {
            return self.engine_accounts.iter().find(|a| a.id == account_id);
        }
        None
    }

    /// Resolves the active [`EngineKind`] for `agent_id` so pickers and Bot rows can display the
    /// exact harness brand mark.
    pub fn resolved_engine_kind_for(&self, agent_id: &str) -> EngineKind {
        if agent_id == "cw-markets" {
            return EngineKind::Eigna;
        }
        if let Some(acc) = self.resolved_engine_account_for(agent_id) {
            return acc.kind;
        }
        EngineKind::Eigna
    }

    /// Resolves a human-readable label for the engine currently bound to `agent_id`.
    pub fn active_engine_label(&self, agent_id: &str) -> String {
        if let Some(acc) = self.resolved_engine_account_for(agent_id) {
            let chosen_model = self
                .coworker_selected_model_id(agent_id)
                .filter(|m| acc.accepts_explicit_model(m))
                .or_else(|| {
                    acc.model_id
                        .as_deref()
                        .map(str::trim)
                        .filter(|m| !m.is_empty())
                });
            if let Some(model) = chosen_model {
                return format!("{} ({model})", acc.label);
            }
            return acc.label.clone();
        }
        if let Some(model_id) = &self.selected_model_id {
            if let Some(m) = self.models.iter().find(|m| &m.id == model_id) {
                return m.name.clone();
            }
            return format!("Eigna API ({model_id})");
        }
        if !self.models.is_empty() {
            return self.models[0].name.clone();
        }
        "Choose harness".to_string()
    }

    pub fn delete_routine(&mut self, routine_id: &str) -> bool {
        let before = self.routines.len();
        self.routines.retain(|r| r.id != routine_id);
        let removed = self.routines.len() < before;
        if removed && !self.deleted_routine_ids.iter().any(|id| id == routine_id) {
            self.deleted_routine_ids.push(routine_id.to_string());
        }
        removed
    }

    pub fn routines_for_bot(&self, bot_id: &str) -> Vec<&RoutineSummary> {
        self.routines
            .iter()
            .filter(|r| r.belongs_to_bot(bot_id))
            .collect()
    }

    pub fn routines_for_group(&self, group_id: &str) -> Vec<&RoutineSummary> {
        self.routines
            .iter()
            .filter(|r| r.belongs_to_group(group_id))
            .collect()
    }

    pub fn migrate_legacy_routines(&mut self) -> usize {
        crate::routines::migrate_unscoped_routines(&mut self.routines)
    }

    pub fn toggle_routine_enabled(&mut self, routine_id: &str) -> Option<bool> {
        let rtn = self.routines.iter_mut().find(|r| r.id == routine_id)?;
        rtn.enabled = !rtn.enabled;
        Some(rtn.enabled)
    }

    pub fn toggle_routine_run_when_offline(&mut self, routine_id: &str) -> Option<bool> {
        let rtn = self.routines.iter_mut().find(|r| r.id == routine_id)?;
        rtn.run_when_offline = !rtn.run_when_offline;
        if !rtn.run_when_offline {
            rtn.cloud_synced = false;
        }
        Some(rtn.run_when_offline)
    }

    pub fn runs_for_bot(&self, bot_id: &str) -> Vec<&crate::routines::CloudBotRoutineRun> {
        self.cloud_routine_runs
            .iter()
            .filter(|run| {
                run.group_id
                    .as_deref()
                    .map(str::trim)
                    .is_none_or(str::is_empty)
                    && run.bot_id == bot_id
            })
            .collect()
    }

    pub fn runs_for_group(&self, group_id: &str) -> Vec<&crate::routines::CloudBotRoutineRun> {
        self.cloud_routine_runs
            .iter()
            .filter(|run| run.group_id.as_deref().map(str::trim) == Some(group_id))
            .collect()
    }

    /// Applies an authoritative `GET /v1/billing/cloud/status` payload, syncing plan tier,
    /// zero-card trial status, and Stripe Customer Portal eligibility.
    pub fn apply_cloud_billing_status(&mut self, status: CloudBillingStatus) {
        if let Some(tier) = status.effective_plan_tier() {
            self.apply_synced_cloud_plan(tier);
        }
        self.cloud_billing_status = Some(status);
    }

    /// Returns the calm trial badge text (for example `"Pro Trial · 30d left"`) when active.
    pub fn trial_badge_label(&self) -> Option<String> {
        self.cloud_billing_status
            .as_ref()
            .and_then(CloudBillingStatus::trial_pill_label)
    }

    /// Returns `true` when the workspace has a linked Stripe billing profile for self-serve portal.
    pub fn has_stripe_billing(&self) -> bool {
        self.cloud_billing_status
            .as_ref()
            .is_some_and(|s| s.has_stripe_billing)
    }

    pub fn toggle_helpful_message(&mut self, message_id: &str) -> bool {
        if self.helpful_message_ids.contains(message_id) {
            self.helpful_message_ids.remove(message_id);
            false
        } else {
            self.helpful_message_ids.insert(message_id.to_string());
            true
        }
    }

    pub fn add_to_auto_learning(
        &mut self,
        coworker_id: &str,
        prompt: String,
        response: String,
    ) -> AutoLearningItem {
        let cw_name = self
            .coworker_by_id(coworker_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Bot".into());
        let item = AutoLearningItem {
            id: format!("al-{}", self.auto_learning_items.len() + 1),
            coworker_id: coworker_id.to_string(),
            coworker_name: cw_name,
            prompt,
            response,
            created_at: "Just now".into(),
        };
        self.auto_learning_items.insert(0, item.clone());
        item
    }

    pub fn remove_auto_learning_item(&mut self, id: &str) -> bool {
        let before = self.auto_learning_items.len();
        self.auto_learning_items.retain(|i| i.id != id);
        self.auto_learning_items.len() < before
    }

    pub fn apply_local_sessions(&mut self, response: LocalSessionsResponse) {
        self.local_sessions = response.sessions;
        self.local_sessions_available = response.available;
    }

    pub fn start_local_import(&mut self, session_id: impl Into<String>) {
        self.import_status = ImportStatus::Importing {
            session_id: session_id.into(),
        };
    }

    pub fn finish_local_import(&mut self, result: ImportResult) {
        self.import_status = ImportStatus::Imported(result);
    }

    pub fn fail_local_import(&mut self, session_id: impl Into<String>, error: impl Into<String>) {
        self.import_status = ImportStatus::Failed {
            session_id: session_id.into(),
            error: error.into(),
        };
    }

    pub fn apply_routines(&mut self, routines: Vec<RoutineSummary>) {
        self.routines = routines;
        self.migrate_legacy_routines();
    }

    pub fn set_routine_reading(&mut self, reading: Option<RoutineReading>) {
        self.routine_reading = reading;
    }

    pub fn append_plugin_directory_page(&mut self, page: PagedPluginsResponse) {
        self.plugin_directory.append_page(page);
    }

    /// Reconciles built-in plugin `enabled` flags strictly against sealed PQ Vault credentials so
    /// no plugin ever appears enabled without real stored credentials.
    pub fn reconcile_plugins_with_secrets(&mut self, secrets: &crate::storage::SecretStore) {
        for app in &mut self.plugin_directory.apps {
            if !secrets.has_plugin_credentials(&app.slug) {
                app.enabled = false;
            }
        }
    }

    pub fn set_directory_plugin_enabled(&mut self, slug: &str, enabled: bool) {
        if let Some(app) = self
            .plugin_directory
            .apps
            .iter_mut()
            .find(|a| a.slug.eq_ignore_ascii_case(slug))
        {
            app.enabled = enabled;
        }
    }

    pub fn upsert_custom_mcp_plugin(&mut self, plugin: CustomMcpPlugin) {
        if let Some(existing) = self
            .custom_mcp_plugins
            .iter_mut()
            .find(|p| p.slug.eq_ignore_ascii_case(&plugin.slug))
        {
            *existing = plugin;
        } else {
            self.custom_mcp_plugins.push(plugin);
        }
    }

    pub fn remove_custom_mcp_plugin(&mut self, slug: &str) -> bool {
        let before = self.custom_mcp_plugins.len();
        self.custom_mcp_plugins
            .retain(|p| !p.slug.eq_ignore_ascii_case(slug));
        self.custom_mcp_plugins.len() < before
    }

    pub fn toggle_custom_mcp_plugin(&mut self, slug: &str) -> Option<bool> {
        let mcp = self
            .custom_mcp_plugins
            .iter_mut()
            .find(|p| p.slug.eq_ignore_ascii_case(slug))?;
        mcp.enabled = !mcp.enabled;
        Some(mcp.enabled)
    }

    /// Cycles the Bot assigned to a routine across all workspace Bots.
    pub fn cycle_routine_bot(&mut self, routine_id: &str) -> Option<String> {
        if self.coworkers.is_empty() {
            return None;
        }
        let rtn = self.routines.iter_mut().find(|r| r.id == routine_id)?;
        let current = rtn.effective_bot_id().to_string();
        let idx = self
            .coworkers
            .iter()
            .position(|c| c.id == current)
            .unwrap_or(0);
        let next = &self.coworkers[(idx + 1) % self.coworkers.len()];
        rtn.agent_id = next.id.clone();
        rtn.bot_id = Some(next.id.clone());
        rtn.channel.name = Some(next.name.clone());
        Some(next.name.clone())
    }

    fn is_eigna_engine_account_id(&self, engine_account_id: Option<&str>) -> bool {
        match engine_account_id.map(str::trim).filter(|s| !s.is_empty()) {
            None => true,
            Some(id) if id == EIGNA_ACCOUNT_ENGINE_ID => true,
            Some(id) => self
                .engine_accounts
                .iter()
                .find(|a| a.id == id)
                .is_some_and(|a| a.kind == EngineKind::Eigna),
        }
    }

    /// Applies freshly synced `/v1/models` from Eigna, automatically migrating any stale pinned
    /// Eigna model IDs across `selected_model_id`, Eigna Bots/bindings, Eigna conversations, and
    /// Eigna engine accounts to the best active replacement, then re-syncing composer capabilities.
    /// External harness Bots and conversations (Claude, Codex, Antigravity, etc.) are untouched.
    /// Returns the number of migrated pins.
    pub fn apply_synced_eigna_models(&mut self, synced: Vec<ModelItem>) -> usize {
        if synced.is_empty() {
            self.models = synced;
            return 0;
        }

        let prev_caps = self.active_composer_capabilities();
        let active_ids: HashSet<&str> = synced.iter().map(|m| m.id.as_str()).collect();
        let resolve_stale = |stale: &str, state: &AppState| -> Option<String> {
            let clean = stale.trim();
            if clean.is_empty() || active_ids.contains(clean) {
                return None;
            }
            let stale_caps = state.capabilities_for_eigna_id(clean);
            let stale_kind = state
                .models
                .iter()
                .find(|m| m.id == clean)
                .map(|m| m.kind.as_str());
            pick_replacement_eigna_model(clean, &stale_caps, stale_kind, &synced)
        };

        // Precompute each Bot's effective engine so external harness Bots are never modified.
        let mut bot_is_eigna: HashMap<String, bool> = HashMap::new();
        for cw in &self.coworkers {
            let eff_acc = self
                .engine_binding_for(&cw.id)
                .and_then(|b| b.engine_account_id.as_deref())
                .or(cw.harness_id.as_deref());
            bot_is_eigna.insert(cw.id.clone(), self.is_eigna_engine_account_id(eff_acc));
        }
        for binding in &self.coworker_engine_bindings {
            bot_is_eigna
                .entry(binding.agent_id.clone())
                .or_insert_with(|| {
                    self.is_eigna_engine_account_id(binding.engine_account_id.as_deref())
                });
        }

        let mut migrated = 0usize;
        let mut migrated_bots: HashSet<String> = HashSet::new();

        // 1. Workspace selected_model_id
        match self.selected_model_id.as_deref() {
            None => {
                self.selected_model_id = synced.first().map(|m| m.id.clone());
            }
            Some(curr) => {
                if let Some(replacement) = resolve_stale(curr, self) {
                    self.selected_model_id = Some(replacement);
                    migrated += 1;
                }
            }
        }

        // 2. Eigna Bot engine bindings
        let mut binding_updates: Vec<(usize, String, String)> = Vec::new();
        for (idx, binding) in self.coworker_engine_bindings.iter().enumerate() {
            let is_eigna = bot_is_eigna
                .get(&binding.agent_id)
                .copied()
                .unwrap_or_else(|| {
                    self.is_eigna_engine_account_id(binding.engine_account_id.as_deref())
                });
            if !is_eigna {
                continue;
            }
            if let Some(curr) = binding.model_override.as_deref() {
                if let Some(replacement) = resolve_stale(curr, self) {
                    binding_updates.push((idx, binding.agent_id.clone(), replacement));
                }
            }
        }
        for (idx, agent_id, replacement) in binding_updates {
            self.coworker_engine_bindings[idx].model_override = Some(replacement);
            if migrated_bots.insert(agent_id) {
                migrated += 1;
            }
        }

        // 3. Eigna Bots (`coworkers[].model_id`)
        let mut cw_updates: Vec<(usize, String, String)> = Vec::new();
        for (idx, cw) in self.coworkers.iter().enumerate() {
            let is_eigna = bot_is_eigna
                .get(&cw.id)
                .copied()
                .unwrap_or_else(|| self.is_eigna_engine_account_id(cw.harness_id.as_deref()));
            if !is_eigna {
                continue;
            }
            if let Some(curr) = cw.model_id.as_deref() {
                if let Some(replacement) = resolve_stale(curr, self) {
                    cw_updates.push((idx, cw.id.clone(), replacement));
                }
            }
        }
        for (idx, cw_id, replacement) in cw_updates {
            self.coworkers[idx].model_id = Some(replacement);
            if migrated_bots.insert(cw_id) {
                migrated += 1;
            }
        }

        // 4. Eigna conversations (`conversations[].model_override`)
        let mut conv_updates: Vec<(usize, String)> = Vec::new();
        for (idx, conv) in self.conversations.iter().enumerate() {
            if !self.is_eigna_engine_account_id(conv.engine_account_id.as_deref()) {
                continue;
            }
            if let Some(curr) = conv.model_override.as_deref() {
                if let Some(replacement) = resolve_stale(curr, self) {
                    conv_updates.push((idx, replacement));
                }
            }
        }
        for (idx, replacement) in conv_updates {
            self.conversations[idx].model_override = Some(replacement);
            migrated += 1;
        }

        // 5. Eigna engine accounts
        let discovered: Vec<String> = synced.iter().map(|m| m.id.clone()).collect();
        let mut acc_updates: Vec<(usize, Option<String>)> = Vec::new();
        for (idx, acc) in self.engine_accounts.iter().enumerate() {
            if acc.id != EIGNA_ACCOUNT_ENGINE_ID && acc.kind != EngineKind::Eigna {
                continue;
            }
            let next_model = match acc.model_id.as_deref() {
                Some(curr) => resolve_stale(curr, self),
                None => self.selected_model_id.clone(),
            };
            acc_updates.push((idx, next_model));
        }
        for (idx, next_model) in acc_updates {
            self.engine_accounts[idx].discovered_models = discovered.clone();
            if let Some(replacement) = next_model {
                self.engine_accounts[idx].model_id = Some(replacement);
            }
        }

        self.models = synced;
        let next_caps = self.active_composer_capabilities();
        if migrated > 0 || next_caps != prev_caps {
            self.sync_composer_for_capabilities(&next_caps);
        }

        migrated
    }

    /// Reconciles any stale cross-org or retired Eigna model pins across workspace selection,
    /// Eigna Bots/bindings, and Eigna conversations against the currently active org's `self.models`.
    pub fn reconcile_stale_eigna_model_pins(&mut self) -> usize {
        if self.models.is_empty() {
            return 0;
        }
        let synced = self.models.clone();
        self.apply_synced_eigna_models(synced)
    }

    /// Returns the canonical normalized email owning the currently loaded workspace state.
    pub fn active_account_owner_email(&self) -> Option<String> {
        self.account_owner_email
            .as_deref()
            .and_then(normalize_account_email)
            .or_else(|| {
                self.eigna_account
                    .as_ref()
                    .and_then(|acc| normalize_account_email(&acc.email))
            })
    }

    /// Resets all account-scoped workspace data (Bots, conversations, messages, groups, routines,
    /// approvals, models, bindings, sync state, VM caches, drafts, and org branding) to a clean
    /// default workspace with only the fresh `Orchestrator Bot`.
    pub fn reset_workspace_for_account_isolation(&mut self, keep_manual_api_models: bool) {
        self.stop_inline_video_playback();
        self.close_all_popovers();
        self.coworkers = default_coworkers();
        self.selected_coworker_id = ORCHESTRATOR_BOT_ID.to_string();
        let initial_conv = ConversationSummary {
            id: "conv-1".into(),
            title: "New conversation".into(),
            coworker_id: ORCHESTRATOR_BOT_ID.into(),
            preview: "Ready when you are.".into(),
            updated_at: "Now".into(),
            has_unread: false,
            engine_account_id: None,
            model_override: None,
            group_id: None,
        };
        self.conversations = vec![initial_conv];
        self.selected_conversation_id = "conv-1".into();
        self.messages_by_conversation = HashMap::from([("conv-1".to_string(), Vec::new())]);
        self.composer_draft.clear();
        self.pending_reply = None;
        self.attached_file = None;
        self.attached_file_meta = None;
        self.ref_image_path = None;
        self.ref_image_name = None;
        self.ref_image_b64 = None;
        self.ref_video_path = None;
        self.ref_video_name = None;
        self.ref_video_b64 = None;
        self.composer_notice = None;
        self.sidebar_search_query.clear();
        self.groups.clear();
        self.active_group_id = None;
        self.routines.clear();
        self.routine_draft_input.clear();
        self.routine_reading = None;
        self.routine_selected_bot_id = None;
        self.approvals.clear();
        self.auto_learning_items.clear();
        self.helpful_message_ids.clear();
        self.saved_message_ids.clear();
        self.coworker_engine_bindings.clear();
        self.deleted_bot_ids.clear();
        self.deleted_group_ids.clear();
        self.deleted_routine_ids.clear();
        self.spawn_proposals.clear();
        self.bot_sync_revision = 0;
        self.bot_sync_status = None;
        self.syncing_bots = false;
        self.cloud_vm_records.clear();
        self.cloud_vm_last_output_by_bot.clear();
        self.cloud_vm_terminals.clear();
        self.local_vm_terminals.clear();
        self.cloud_vm_busy_action = None;
        self.inspected_coworker_id = None;
        self.confirm_delete_bot_id = None;
        self.edit_bot_modal_id = None;
        self.expanded_thinking_ids.clear();
        self.expanded_sub_bot_ids.clear();
        self.org_brand_theme = None;
        self.theming_draft = BrandThemePalette::eigna_default();
        self.theming_error = None;
        self.theming_notice = None;
        self.hide_orchestrator_bot = false;
        self.orchestrator_session_active = false;
        self.vault_revealed_keys.clear();
        self.vault_error = None;
        self.vault_sync_status = None;
        self.zk_vault_cloud_synced = false;
        self.zk_vault_sync_detail = None;
        self.carried_work.clear();
        self.kept_first_messages = KeptFirstMessageStore::default();
        self.onboarding_focus = None;
        self.warming_model_id = None;
        self.warming_fallback_notes.clear();
        if !keep_manual_api_models {
            self.models.clear();
            self.selected_model_id = None;
        }
        self.refresh_local_device_hosted_bots();
    }

    /// Applies a completed workspace-approved Eigna sign-in with per-account disk persistence in `dir`:
    /// - Same person (`normalized email` unchanged, e.g. org switch): preserves all Bots and chats.
    /// - Different person (`prev_email != new_email`): flushes previous account's scoped file,
    ///   resets in-memory workspace cleanly, and loads ONLY the new account's scoped file (or a
    ///   clean default `Orchestrator Bot` if brand new).
    pub fn apply_eigna_sign_in_in_dir(
        &mut self,
        dir: &Path,
        account: EignaAccount,
        models: Vec<ModelItem>,
    ) {
        let prev_email = self.active_account_owner_email();
        let new_email = normalize_account_email(&account.email);
        if prev_email != new_email {
            if let Some(ref old_email) = prev_email {
                let _ = save_account_state_to_dir(dir, old_email, &self.to_persisted());
            }
            self.reset_workspace_for_account_isolation(false);
            if let Some(ref target_email) = new_email {
                if let Some(saved) = load_account_state_from_dir(dir, target_email) {
                    self.apply_persisted(saved);
                }
            }
            self.account_owner_email = new_email;
        }
        self.apply_eigna_sign_in_inner(account, models, false);
        let _ = self.save_to_dir(dir);
    }

    /// Applies a completed workspace-approved Eigna browser sign-in handoff: stores user/org metadata,
    /// populates synced Eigna models, and connects the `Eigna` engine account automatically.
    pub fn apply_eigna_sign_in(&mut self, account: EignaAccount, models: Vec<ModelItem>) {
        self.apply_eigna_sign_in_inner(account, models, true);
    }

    fn apply_eigna_sign_in_inner(
        &mut self,
        account: EignaAccount,
        models: Vec<ModelItem>,
        reset_if_switching_owner: bool,
    ) {
        let prev_email = self.active_account_owner_email();
        let new_email = normalize_account_email(&account.email);
        if reset_if_switching_owner && prev_email.is_some() && prev_email != new_email {
            self.reset_workspace_for_account_isolation(false);
        }
        self.user_name = account.display_name();
        if !account.org_name.trim().is_empty() {
            self.company = account.org_name.clone();
        }
        let default_model = models
            .iter()
            .find(|m| m.id == DEFAULT_EIGNA_MODEL_ID)
            .or_else(|| models.first())
            .map(|m| m.id.clone())
            .unwrap_or_else(|| DEFAULT_EIGNA_MODEL_ID.to_string());
        if !models.is_empty() {
            if self.selected_model_id.is_none() {
                self.selected_model_id = Some(default_model.clone());
            }
            self.apply_synced_eigna_models(models);
        } else if self.selected_model_id.is_none() {
            self.selected_model_id = Some(DEFAULT_EIGNA_MODEL_ID.to_string());
        }
        let api_base = self.eigna_api_base.trim_end_matches('/');
        let endpoint = if api_base.ends_with("/v1") {
            api_base.to_string()
        } else {
            format!("{api_base}/v1")
        };
        let label = if account.org_name.trim().is_empty() {
            "Eigna".into()
        } else {
            format!("Eigna ({})", account.org_name)
        };
        let discovered_models: Vec<String> = self.models.iter().map(|m| m.id.clone()).collect();
        self.upsert_engine_account(EngineAccount {
            id: EIGNA_ACCOUNT_ENGINE_ID.into(),
            kind: EngineKind::Eigna,
            label,
            auth_mode: Some(AuthMode::ApiKey),
            endpoint: Some(endpoint),
            model_id: self.selected_model_id.clone().or(Some(default_model)),
            discovered_models,
            has_secret: true,
            created_at: "Just now".into(),
            updated_at: "Just now".into(),
        });
        let prev_org_id = self.eigna_account.as_ref().map(|a| a.org_id.clone());
        let approved = account.approved;
        if prev_org_id.as_deref() != Some(account.org_id.as_str()) {
            self.bot_sync_revision = 0;
            self.cloud_vm_records.clear();
        }
        self.account_owner_email = new_email;
        self.eigna_account = Some(account);
        self.hq_entitlement_verified = approved;
        self.has_live_eigna_session = approved;
        self.eigna_sign_in_state = EignaSignInState::Idle;
        self.session_expired = false;
        self.force_switch_account_handoff = false;
        self.warming_model_id = None;
    }

    /// Flushes the signed-in account's scoped state file on disk first, then wipes in-memory
    /// workspace state cleanly and writes the signed-out state to `state.pqc.json`.
    pub fn clear_eigna_sign_in_in_dir(&mut self, dir: &Path, keep_manual_api_models: bool) {
        if let Some(prev_email) = self.active_account_owner_email() {
            let _ = save_account_state_to_dir(dir, &prev_email, &self.to_persisted());
        }
        self.clear_eigna_sign_in(keep_manual_api_models);
        let _ = self.save_to_dir(dir);
    }

    /// Signs out of the connected Eigna account, wipes workspace & approval state cleanly, and
    /// re-locks the app so a subsequent sign-in by another account can never inherit stale Bots.
    pub fn clear_eigna_sign_in(&mut self, keep_manual_api_models: bool) {
        self.clear_revealed_pq_secret();
        self.eigna_account = None;
        self.account_owner_email = None;
        self.hq_entitlement_verified = false;
        self.has_live_eigna_session = false;
        self.onboarding_completed = false;
        self.onboarding_modal_open = false;
        self.onboarding_step = 0;
        self.eigna_sign_in_state = EignaSignInState::Idle;
        self.session_expired = false;
        self.force_switch_account_handoff = true;
        self.company_switcher_open = false;
        self.user_menu_open = false;
        self.update_modal_open = false;
        self.route = Route::Onboarding;
        self.sync_cloud_plan_from_session(None);
        self.remove_engine_account(EIGNA_ACCOUNT_ENGINE_ID);
        self.reset_workspace_for_account_isolation(keep_manual_api_models);
        let local_user = detect_system_username();
        self.company = format!("{local_user}'s Workspace");
        self.user_name = local_user;
    }

    /// Returns true if `agent_id` has an explicit per-Bot engine or Eigna model pin.
    pub fn coworker_has_explicit_binding(&self, agent_id: &str) -> bool {
        self.resolved_engine_account_for(agent_id).is_some()
            || self
                .engine_binding_for(agent_id)
                .and_then(|b| b.model_override.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .is_some()
    }

    /// Resolves the concise display badge for a Bot's bound subscription or router mode.
    pub fn display_coworker_binding_label(&self, agent_id: &str, has_eigna_auth: bool) -> String {
        if agent_id == "cw-markets" {
            return "Edel Markets".into();
        }
        if let Some(acc) = self.resolved_engine_account_for(agent_id) {
            let chosen_model = self
                .coworker_selected_model_id(agent_id)
                .filter(|m| acc.accepts_explicit_model(m))
                .or_else(|| {
                    acc.model_id
                        .as_deref()
                        .map(str::trim)
                        .filter(|m| !m.is_empty())
                });
            if let Some(model) = chosen_model {
                if acc.label.contains(model) {
                    return acc.label.clone();
                }
                return format!("{} · {model}", acc.label);
            }
            return acc.label.clone();
        }
        if let Some(model_override) = self
            .engine_binding_for(agent_id)
            .and_then(|b| b.model_override.as_deref())
            .map(str::trim)
            .filter(|m| !m.is_empty())
        {
            if let Some(m) = self.models.iter().find(|m| m.id == model_override) {
                return m.name.clone();
            }
            if model_override == "eigna-default" || model_override == DEFAULT_EIGNA_MODEL_ID {
                return "Eigna Base".into();
            }
            return format!("Eigna · {model_override}");
        }
        if self.auto_router_enabled {
            return if self.eigna_only_mode {
                "Auto · Eigna".into()
            } else {
                "Auto".into()
            };
        }
        if has_eigna_auth {
            if let Some(mid) = &self.selected_model_id {
                if let Some(m) = self.models.iter().find(|m| &m.id == mid) {
                    return m.name.clone();
                }
                return format!("Eigna · {mid}");
            }
            if let Some(first) = self.models.first() {
                return first.name.clone();
            }
            return "Eigna".into();
        }
        if let Some(first) = self.engine_accounts.first() {
            return first.label.clone();
        }
        "No harness".into()
    }

    pub fn refresh_permissions(&mut self) {
        self.permissions = PermissionsSnapshot::check_live();
    }

    /// Returns all top-level Bots (`parent_bot_id.is_none()`), excluding Sub-Bots.
    pub fn top_level_coworkers(&self) -> Vec<&CoWorker> {
        self.coworkers.iter().filter(|c| !c.is_sub_bot()).collect()
    }

    /// Returns all Sub-Bots owned by `parent_bot_id` (resolved to its root top-level Bot).
    pub fn sub_bots_for(&self, parent_bot_id: &str) -> Vec<&CoWorker> {
        let root_parent_id = self.vm_owner_bot_id(parent_bot_id);
        self.coworkers
            .iter()
            .filter(|c| c.parent_bot_id.as_deref() == Some(root_parent_id.as_str()))
            .collect()
    }

    /// Resolves the single root top-level Bot ID that owns the VM for `bot_id`.
    /// Follows `parent_bot_id` links up to 8 hops (cycle-safe) so Sub-Bots always share
    /// their root parent Bot's exact VM.
    pub fn vm_owner_bot_id(&self, bot_id: &str) -> String {
        let mut current = bot_id.trim().to_string();
        if current.is_empty() {
            return ORCHESTRATOR_BOT_ID.to_string();
        }
        let mut visited = HashSet::new();
        for _ in 0..8 {
            if !visited.insert(current.clone()) {
                break;
            }
            let Some(cw) = self.coworker_by_id(&current) else {
                break;
            };
            let Some(parent) = cw
                .parent_bot_id
                .as_deref()
                .map(str::trim)
                .filter(|p| !p.is_empty() && *p != cw.id.as_str())
            else {
                break;
            };
            if self.coworker_by_id(parent).is_none() {
                break;
            }
            current = parent.to_string();
        }
        current
    }

    /// Resolves the shared workspace path (`/workspace/<vm_owner_bot_id>`) so Sub-Bots
    /// always share their root parent Bot's exact workspace and VM.
    pub fn coworker_workspace_path(&self, coworker_id: &str) -> Result<String, String> {
        let owner_id = self.vm_owner_bot_id(coworker_id);
        crate::vm_runtime::coworker_workspace_path(&owner_id)
    }

    /// Toggles inline transcript expansion for a Sub-Bot inside the right-hand `Sub-Bots` panel.
    pub fn toggle_sub_bot_expanded(&mut self, sub_bot_id: &str) {
        if !self.expanded_sub_bot_ids.remove(sub_bot_id) {
            self.expanded_sub_bot_ids.insert(sub_bot_id.to_string());
        }
    }

    /// Enforces the strict Eigna VM Ownership Canon across all persisted/synced Bots:
    /// - Only top-level Bots (`parent_bot_id = None`) own a VM (`1` VM per Bot).
    /// - Nested Sub-Bots flatten directly onto their root top-level parent Bot.
    /// - Sub-Bots always have `pinned = false`, `is_orchestrator = false`, and mirror their
    ///   root parent Bot's exact `runtime_mode`, `cloud_vm_state`, and `host_device_id`.
    /// - Orphaned Sub-Bots whose parent no longer exists are cleaned up.
    /// - Cloud VM quotas and local device hosted counts strictly count top-level Bots only.
    pub fn normalize_vm_topology(&mut self) {
        for cw in &mut self.coworkers {
            if is_immutable_orchestrator_bot(cw) {
                cw.parent_bot_id = None;
            } else if let Some(ref p) = cw.parent_bot_id {
                let trimmed = p.trim();
                if trimmed.is_empty() || trimmed == cw.id.as_str() {
                    cw.parent_bot_id = None;
                } else if trimmed != p.as_str() {
                    cw.parent_bot_id = Some(trimmed.to_string());
                }
            }
        }

        let parent_lookup: HashMap<String, Option<String>> = self
            .coworkers
            .iter()
            .map(|c| (c.id.clone(), c.parent_bot_id.clone()))
            .collect();

        let mut orphaned_sub_bot_ids: HashSet<String> = HashSet::new();
        let mut resolved_roots: HashMap<String, String> = HashMap::new();
        for cw in &self.coworkers {
            let Some(initial_parent) = cw.parent_bot_id.as_deref() else {
                continue;
            };
            let mut cursor = initial_parent.to_string();
            let mut visited: HashSet<String> = HashSet::from([cw.id.clone()]);
            let mut found_root: Option<String> = None;
            for _ in 0..8 {
                if !visited.insert(cursor.clone()) {
                    break;
                }
                match parent_lookup.get(&cursor) {
                    Some(Some(next_parent))
                        if !next_parent.trim().is_empty() && next_parent != &cursor =>
                    {
                        cursor = next_parent.clone();
                    }
                    Some(_) => {
                        found_root = Some(cursor.clone());
                        break;
                    }
                    None => {
                        break;
                    }
                }
            }
            if let Some(root_id) = found_root {
                resolved_roots.insert(cw.id.clone(), root_id);
            } else {
                orphaned_sub_bot_ids.insert(cw.id.clone());
            }
        }

        if !orphaned_sub_bot_ids.is_empty() {
            self.coworkers.retain(|c| {
                is_immutable_orchestrator_bot(c) || !orphaned_sub_bot_ids.contains(&c.id)
            });
            let removed_convs: HashSet<String> = self
                .conversations
                .iter()
                .filter(|c| c.group_id.is_none() && orphaned_sub_bot_ids.contains(&c.coworker_id))
                .map(|c| c.id.clone())
                .collect();
            self.conversations
                .retain(|c| !removed_convs.contains(&c.id));
            self.messages_by_conversation
                .retain(|cid, _| !removed_convs.contains(cid));
            self.coworker_engine_bindings
                .retain(|b| !orphaned_sub_bot_ids.contains(&b.agent_id));
        }

        for cw in &mut self.coworkers {
            if let Some(root_id) = resolved_roots.get(&cw.id) {
                cw.parent_bot_id = Some(root_id.clone());
            }
        }

        let parent_vm_states: HashMap<
            String,
            (SandboxRuntimeMode, CloudVmPowerState, Option<String>),
        > = self
            .coworkers
            .iter()
            .filter(|c| !c.is_sub_bot())
            .map(|c| {
                (
                    c.id.clone(),
                    (c.runtime_mode, c.cloud_vm_state, c.host_device_id.clone()),
                )
            })
            .collect();

        for cw in &mut self.coworkers {
            if let Some(ref root_id) = cw.parent_bot_id {
                cw.pinned = false;
                cw.is_orchestrator = false;
                if let Some((mode, power, host_dev)) = parent_vm_states.get(root_id) {
                    cw.runtime_mode = *mode;
                    cw.cloud_vm_state = *power;
                    cw.host_device_id = host_dev.clone();
                }
            }
        }

        self.sync_cloud_quota_counts();
        self.refresh_local_device_hosted_bots();
    }

    /// Returns the persisted execution runtime mode (`LocalFree` or `EignaCloud`) for `coworker_id`
    /// (resolved through its VM owner Bot when `coworker_id` is a Sub-Bot).
    pub fn coworker_runtime_mode(&self, coworker_id: &str) -> SandboxRuntimeMode {
        let owner_id = self.vm_owner_bot_id(coworker_id);
        self.coworker_by_id(&owner_id)
            .map(|cw| cw.runtime_mode)
            .unwrap_or(SandboxRuntimeMode::LocalFree)
    }

    /// Returns the live UI status chip for `coworker_id`, surfacing `UpgradeRequired`
    /// whenever a workspace is on `FreeLocal` and cloud mode is requested.
    pub fn coworker_cloud_status(&self, coworker_id: &str) -> CloudVmPowerState {
        let owner_id = self.vm_owner_bot_id(coworker_id);
        let Some(cw) = self.coworker_by_id(&owner_id) else {
            return CloudVmPowerState::LocalOnly;
        };
        match cw.runtime_mode {
            SandboxRuntimeMode::LocalFree => CloudVmPowerState::LocalOnly,
            SandboxRuntimeMode::EignaCloud => {
                if !self.cloud_quota.plan.allows_cloud() {
                    CloudVmPowerState::UpgradeRequired
                } else {
                    match cw.cloud_vm_state {
                        CloudVmPowerState::Awake => CloudVmPowerState::Awake,
                        _ => CloudVmPowerState::Sleeping,
                    }
                }
            }
        }
    }

    /// Synchronizes saved and active cloud VM counters strictly from top-level Bots
    /// (`parent_bot_id.is_none()`), because Sub-Bots share their parent Bot's single VM.
    pub fn sync_cloud_quota_counts(&mut self) {
        let saved = self
            .coworkers
            .iter()
            .filter(|cw| !cw.is_sub_bot() && cw.runtime_mode == SandboxRuntimeMode::EignaCloud)
            .count() as u32;
        let active = self
            .coworkers
            .iter()
            .filter(|cw| {
                !cw.is_sub_bot()
                    && cw.runtime_mode == SandboxRuntimeMode::EignaCloud
                    && cw.cloud_vm_state == CloudVmPowerState::Awake
            })
            .count() as u32;
        self.cloud_quota.saved_cloud_bots = saved;
        self.cloud_quota.active_cloud_vms = active;
    }

    /// Resolves `(model_kind, model_id)` pinned to `coworker_id` for Cloud microVM policy checks.
    pub fn coworker_model_kind_and_id(
        &self,
        coworker_id: &str,
    ) -> (Option<String>, Option<String>) {
        let bound_acc_is_external = self
            .resolved_engine_account_for(coworker_id)
            .is_some_and(|acc| acc.kind != EngineKind::Eigna);
        let pinned_model_id = self
            .coworker_selected_model_id(coworker_id)
            .map(str::to_string)
            .or_else(|| {
                self.coworker_by_id(coworker_id)
                    .and_then(|cw| cw.model_id.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .or_else(|| {
                if bound_acc_is_external {
                    None
                } else {
                    self.selected_model_id
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                }
            });

        let model_kind = pinned_model_id.as_deref().and_then(|mid| {
            self.models
                .iter()
                .find(|m| m.id == mid)
                .map(|m| {
                    let k = m.kind.trim();
                    if !k.is_empty() {
                        k.to_string()
                    } else {
                        m.pack_kind.clone().unwrap_or_default()
                    }
                })
                .filter(|k| !k.is_empty())
        });
        (model_kind, pinned_model_id)
    }

    /// Returns `true` when `coworker_id` uses an offensive `cybersecurity` model (defensive
    /// `security` and all other kinds return `false`).
    pub fn coworker_uses_cybersecurity_model(&self, coworker_id: &str) -> bool {
        let (model_kind, model_id) = self.coworker_model_kind_and_id(coworker_id);
        if is_forbidden_cloud_vm_model(model_kind.as_deref(), model_id.as_deref()) {
            return true;
        }
        if let Some(mid) = model_id.as_deref() {
            if let Some(m) = self.models.iter().find(|m| m.id == mid) {
                if is_forbidden_cloud_vm_model(m.pack_kind.as_deref(), Some(&m.id)) {
                    return true;
                }
            }
        }
        false
    }

    /// Returns `true` when the currently configured Forge draft pins an offensive `cybersecurity` model.
    pub fn forge_uses_cybersecurity_model(&self) -> bool {
        if let Some((ref kind, _, _)) = self.forge_specialist_request {
            if is_forbidden_cloud_vm_model(Some(kind), None) {
                return true;
            }
        }
        let candidate_model_id = match &self.forge_binding_choice {
            ForgeBindingChoice::EignaPrivate { model_id } => model_id
                .as_deref()
                .or(self.selected_model_id.as_deref())
                .or_else(|| self.models.first().map(|m| m.id.as_str())),
            ForgeBindingChoice::EngineModel { model_id, .. } => Some(model_id.as_str()),
            _ => None,
        };
        if let Some(mid) = candidate_model_id {
            if is_forbidden_cloud_vm_model(None, Some(mid)) {
                return true;
            }
            if let Some(m) = self.models.iter().find(|m| m.id == mid) {
                if is_forbidden_cloud_vm_model(Some(&m.kind), Some(&m.id))
                    || is_forbidden_cloud_vm_model(m.pack_kind.as_deref(), None)
                {
                    return true;
                }
            }
        }
        false
    }

    /// Reconciles live Cloud microVM records from `GET /v1/cloud-vms` into persisted Bot power state.
    pub fn apply_synced_cloud_vms(&mut self, vms: Vec<CloudVmView>) -> bool {
        let mut changed = false;
        let mut by_bot: HashMap<String, CloudVmView> = HashMap::with_capacity(vms.len());
        for vm in vms {
            by_bot.insert(vm.bot_id.clone(), vm);
        }
        for cw in &mut self.coworkers {
            if !cw.is_sub_bot() && cw.runtime_mode == SandboxRuntimeMode::EignaCloud {
                let next_state = by_bot
                    .get(&cw.id)
                    .map(|vm| vm.power_state.to_local_power_state())
                    .unwrap_or(CloudVmPowerState::Sleeping);
                if cw.cloud_vm_state != next_state {
                    cw.cloud_vm_state = next_state;
                    changed = true;
                }
            }
        }
        if self.cloud_vm_records != by_bot {
            self.cloud_vm_records = by_bot;
            changed = true;
        }
        self.normalize_vm_topology();
        changed
    }

    /// Applies one newly provisioned/woken/paused Cloud microVM record to local state.
    pub fn apply_single_cloud_vm(&mut self, vm: CloudVmView) {
        let owner_id = self.vm_owner_bot_id(&vm.bot_id);
        let next_state = vm.power_state.to_local_power_state();
        if let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == owner_id) {
            cw.cloud_vm_state = next_state;
        }
        self.cloud_vm_records.insert(owner_id, vm);
        self.normalize_vm_topology();
    }

    /// Guarantees the mandatory built-in `Orchestrator Bot` (`cw-general`, `is_orchestrator: true`)
    /// is always present, pinned, never tombstoned, and locked to its canonical name.
    pub fn ensure_orchestrator_bot(&mut self) -> bool {
        let mut changed = false;
        let before_tombstones = self.deleted_bot_ids.len();
        self.deleted_bot_ids.retain(|id| id != ORCHESTRATOR_BOT_ID);
        if self.deleted_bot_ids.len() != before_tombstones {
            changed = true;
        }

        let canonical = default_coworkers().into_iter().next().unwrap();
        let mut found_orchestrator = false;
        for cw in &mut self.coworkers {
            if cw.id == ORCHESTRATOR_BOT_ID || cw.is_orchestrator {
                found_orchestrator = true;
                if !cw.is_orchestrator {
                    cw.is_orchestrator = true;
                    changed = true;
                }
                if !cw.pinned {
                    cw.pinned = true;
                    changed = true;
                }
                let is_legacy_orch_name = cw.name.trim().is_empty()
                    || cw.name.eq_ignore_ascii_case("General Assistant")
                    || cw.name.eq_ignore_ascii_case("Eigna");
                if is_legacy_orch_name && cw.name != ORCHESTRATOR_BOT_NAME {
                    cw.name = ORCHESTRATOR_BOT_NAME.to_string();
                    changed = true;
                }
                if cw.system_prompt.as_deref().is_some_and(|p| {
                    p.starts_with("You are Eigna,")
                        || p.starts_with("You are General Assistant")
                        || p.to_ascii_lowercase().contains(concat!("co", "worker"))
                }) {
                    cw.system_prompt = canonical.system_prompt.clone();
                    changed = true;
                }
            }
        }
        if !found_orchestrator {
            self.coworkers.insert(0, canonical);
            changed = true;
        }
        changed
    }

    /// Updates a Bot's name/role/prompt (including `Orchestrator Bot`, which remains non-deletable).
    pub fn update_coworker(
        &mut self,
        coworker_id: &str,
        new_name: Option<&str>,
        new_role: Option<&str>,
        new_system_prompt: Option<Option<String>>,
    ) -> Result<bool, String> {
        let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == coworker_id) else {
            return Err("Bot not found.".into());
        };
        let mut changed = false;

        if let Some(raw_name) = new_name {
            let trimmed = raw_name.trim();
            if trimmed.is_empty() {
                return Err("Bot name cannot be empty.".into());
            }
            let clean: String = trimmed.chars().take(64).collect();
            if cw.name != clean {
                cw.name = clean;
                changed = true;
            }
        }
        if let Some(raw_role) = new_role {
            let clean = raw_role.trim();
            if !clean.is_empty() && cw.role != clean {
                cw.role = clean.to_string();
                changed = true;
            }
        }
        if let Some(prompt) = new_system_prompt {
            if cw.system_prompt != prompt {
                cw.system_prompt = prompt;
                changed = true;
            }
        }
        if changed && self.selected_coworker_id == coworker_id {
            if let Some(updated) = self.coworker_by_id(coworker_id) {
                self.computer.active_coworker = updated.name.clone();
            }
        }
        Ok(changed)
    }

    /// Updates a Bot's name, optional role, built-in look (`outfit_id`), and optional custom
    /// generated PNG avatar (`custom_avatar_b64`). Works for any Bot including `Orchestrator Bot`.
    pub fn update_coworker_identity(
        &mut self,
        coworker_id: &str,
        new_name: &str,
        new_role: Option<&str>,
        new_outfit_id: Option<String>,
        new_custom_avatar_b64: Option<String>,
    ) -> Result<bool, String> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err("Bot name cannot be empty.".into());
        }
        let clean_name: String = trimmed.chars().take(64).collect();
        let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == coworker_id) else {
            return Err("Bot not found.".into());
        };
        let mut changed = false;
        if cw.name != clean_name {
            cw.name = clean_name;
            changed = true;
        }
        if let Some(raw_role) = new_role {
            let clean_role: String = raw_role.trim().chars().take(64).collect();
            if !clean_role.is_empty() && cw.role != clean_role {
                cw.role = clean_role;
                changed = true;
            }
        }
        if let Some(oid) = new_outfit_id {
            let clean_oid = crate::avatar::outfit_by_id(&oid).id.clone();
            if cw.outfit_id.as_deref() != Some(clean_oid.as_str()) {
                cw.outfit_id = Some(clean_oid);
                changed = true;
            }
        }
        let clean_custom = new_custom_avatar_b64
            .map(|b| crate::avatar::strip_base64_data_uri(&b).to_string())
            .filter(|b| !b.is_empty());
        if cw.custom_avatar_b64 != clean_custom {
            cw.custom_avatar_b64 = clean_custom;
            changed = true;
        }
        if changed && self.selected_coworker_id == coworker_id {
            if let Some(updated) = self.coworker_by_id(coworker_id) {
                self.computer.active_coworker = updated.name.clone();
            }
        }
        Ok(changed)
    }

    /// Renames any Bot (including `Orchestrator Bot`).
    pub fn update_coworker_name(
        &mut self,
        coworker_id: &str,
        new_name: &str,
    ) -> Result<bool, String> {
        self.update_coworker(coworker_id, Some(new_name), None, None)
    }

    /// Persists a Bot's assigned Duplex Voice ID (`eigna-aria`, `eigna-atlas`, or org cloned voice).
    pub fn set_coworker_voice(&mut self, coworker_id: &str, voice_id: Option<String>) -> bool {
        let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == coworker_id) else {
            return false;
        };
        let clean = voice_id
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        if cw.voice_id != clean {
            cw.voice_id = clean;
            true
        } else {
            false
        }
    }

    /// Toggles whether a Bot inherits host and harness skills & slash commands alongside its own.
    pub fn set_coworker_inherit_host_skills(&mut self, coworker_id: &str, inherit: bool) -> bool {
        let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == coworker_id) else {
            return false;
        };
        if cw.inherit_host_skills != inherit {
            cw.inherit_host_skills = inherit;
            self.bot_skills_revision = self.bot_skills_revision.wrapping_add(1);
            true
        } else {
            false
        }
    }

    /// Resolves a Bot's permanent voice ID, falling back to `eigna-aria`.
    pub fn coworker_voice_id(&self, coworker_id: &str) -> &str {
        self.coworker_by_id(coworker_id)
            .map(CoWorker::effective_voice_id)
            .unwrap_or(crate::bot_voice::DEFAULT_BOT_VOICE_ID)
    }

    /// Human-readable voice name for a Bot (`Aria`, `Atlas`, or cloned name like `Alex`).
    pub fn coworker_voice_display_name(&self, coworker_id: &str) -> String {
        let vid = self.coworker_voice_id(coworker_id);
        crate::bot_voice::voice_display_name(Some(vid), &self.available_voices)
    }

    /// Inserts or updates a voice profile in `available_voices`, preserving built-ins first.
    pub fn upsert_voice_profile(&mut self, voice: crate::bot_voice::BotVoiceProfile) {
        if let Some(existing) = self.available_voices.iter_mut().find(|v| v.id == voice.id) {
            *existing = voice;
        } else {
            self.available_voices.push(voice);
        }
    }

    /// Toggles Live Duplex Voice mode for the currently active Bot (works for EVERY Bot).
    pub fn toggle_bot_duplex_voice(&mut self) -> bool {
        self.duplex_voice_active = !self.duplex_voice_active;
        if self.duplex_voice_active {
            self.voice_dictation_active = false;
            self.duplex_voice_muted = false;
        }
        self.duplex_voice_active
    }

    /// Derives a crisp suggested Bot `(Name, Role)` when clicking `Create Bot` on a `Models` card.
    pub fn suggested_bot_identity_for_model(model: &ModelItem) -> (String, String) {
        let kind_lc = model.kind.trim().to_ascii_lowercase();
        let name_lc = model.name.trim().to_ascii_lowercase();
        let id_lc = model.id.trim().to_ascii_lowercase();
        if kind_lc.contains("patholog")
            || name_lc.contains("patholog")
            || id_lc.contains("patholog")
        {
            return (
                "Pathology Specialist".into(),
                "Digital pathology triage & ROI analysis".into(),
            );
        }
        if kind_lc.contains("media")
            || kind_lc.contains("video")
            || name_lc.contains("video")
            || name_lc.contains("voice")
        {
            return (
                "Video & Voice Studio".into(),
                "Creative video, image, and studio voice production".into(),
            );
        }
        if kind_lc.contains("biomed")
            || kind_lc.contains("medicine")
            || kind_lc.contains("clinical")
            || name_lc.contains("xray")
        {
            return (
                "Medical Imaging Specialist".into(),
                "Clinical imaging & diagnostic review".into(),
            );
        }
        if kind_lc.contains("cyber") || kind_lc.contains("security") || name_lc.contains("crypto") {
            return (
                "Cryptography & Security".into(),
                "Security reviews, hardening & cryptography".into(),
            );
        }
        if kind_lc.contains("coding") || kind_lc.contains("code") {
            return (
                "Code Specialist".into(),
                "Engineering, architecture & code reviews".into(),
            );
        }
        if kind_lc.contains("finance") || kind_lc.contains("business") {
            return (
                "Finance Analyst".into(),
                "Financial modeling, reporting & strategy".into(),
            );
        }
        if kind_lc.contains("legal") {
            return (
                "Legal Counsel".into(),
                "Contract review, compliance & policy analysis".into(),
            );
        }
        let base_name = model.name.trim();
        let suggested_name = if base_name.is_empty() {
            "Specialist Bot".to_string()
        } else if base_name.to_ascii_lowercase().contains("bot")
            || base_name.to_ascii_lowercase().contains("specialist")
        {
            base_name.to_string()
        } else {
            format!("{base_name} Specialist")
        };
        let suggested_role = if model.kind.trim().is_empty() {
            format!("Dedicated specialist powered by {base_name}")
        } else {
            format!("{} specialist powered by {base_name}", model.kind.trim())
        };
        (suggested_name, suggested_role)
    }

    /// Returns all Bots currently bound to `model_id` (either via `coworker_engine_bindings` or `CoWorker.model_id`).
    pub fn bots_bound_to_model(&self, model_id: &str) -> Vec<&CoWorker> {
        let clean = model_id.trim();
        if clean.is_empty() {
            return Vec::new();
        }
        self.coworkers
            .iter()
            .filter(|cw| {
                let bound_override = self
                    .coworker_engine_bindings
                    .iter()
                    .find(|b| b.agent_id == cw.id)
                    .and_then(|b| b.model_override.as_deref());
                bound_override == Some(clean) || cw.model_id.as_deref() == Some(clean)
            })
            .collect()
    }

    /// Opens `New Bot` pre-bound to `model_id` and returns the suggested `(Name, Role)` to prefill.
    pub fn open_forge_for_model(&mut self, model_id: &str) -> Option<(String, String)> {
        let model = self.models.iter().find(|m| m.id == model_id)?.clone();
        let suggested = Self::suggested_bot_identity_for_model(&model);
        let eigna_acc_id = self
            .engine_accounts
            .iter()
            .find(|a| a.id == EIGNA_ACCOUNT_ENGINE_ID || a.kind == EngineKind::Eigna)
            .map(|a| a.id.clone());
        self.forge_selected_engine_id = eigna_acc_id;
        self.forge_binding_choice = ForgeBindingChoice::EignaPrivate {
            model_id: Some(model.id.clone()),
        };
        self.forge_specialist_request = None;
        self.forge_advanced_open = false;
        self.forge_prompt_yours_open = false;
        self.route = Route::Forge;
        Some(suggested)
    }

    /// Returns true when the bot is a Coding Bot (for Cloud VM Zed awareness).
    pub fn is_coding_bot(&self, bot_id: &str) -> bool {
        let Some(cw) = self.coworker_by_id(bot_id) else {
            return false;
        };
        let combined = format!(
            "{} {} {}",
            cw.name,
            cw.role,
            cw.model_id.as_deref().unwrap_or("")
        )
        .to_ascii_lowercase();
        if combined.contains("cod")
            || combined.contains("engineer")
            || combined.contains("dev")
            || combined.contains("software")
            || combined.contains("program")
            || combined.contains("rust")
            || combined.contains("python")
            || combined.contains("typescript")
        {
            return true;
        }
        let (kind, _) = self.coworker_model_kind_and_id(bot_id);
        if kind
            .as_deref()
            .is_some_and(|k| k.to_ascii_lowercase().contains("cod"))
        {
            return true;
        }
        self.coworker_engine_bindings
            .iter()
            .find(|b| b.agent_id == bot_id)
            .and_then(|b| b.engine_account_id.as_deref())
            .and_then(|aid| self.engine_accounts.iter().find(|a| a.id == aid))
            .is_some_and(|acc| {
                matches!(
                    acc.kind,
                    EngineKind::ClaudeCode
                        | EngineKind::Codex
                        | EngineKind::Antigravity
                        | EngineKind::Cursor
                        | EngineKind::OpenCode
                )
            })
    }

    /// Returns true ONLY when the current app version is an unseen Minor/Major feature release,
    /// the user is signed in, AND first-launch onboarding is already completed (never collides
    /// with onboarding on a fresh install and NEVER triggers behind the mandatory login gate or on patches).
    pub fn should_show_whats_new_modal(&self) -> bool {
        if !self.onboarding_completed || self.onboarding_modal_open {
            return false;
        }
        let ver = crate::updater::CURRENT_APP_VERSION;
        crate::whats_new::should_show_feature_modal(
            ver,
            self.last_seen_feature_modal_version.as_deref(),
            self.is_hq_approved(),
            crate::whats_new::active_spotlight_for(ver).is_some(),
        )
    }

    /// Dismisses the What's New spotlight modal and records the current version as seen.
    pub fn dismiss_whats_new_modal(&mut self) {
        self.whats_new_modal_open = false;
        self.last_seen_feature_modal_version =
            Some(crate::updater::CURRENT_APP_VERSION.to_string());
    }

    /// Switches the active interface language immediately.
    pub fn set_language(&mut self, language: AppLanguage) {
        self.language = language;
    }

    /// Toggles the left Bots sidebar open/collapsed state and returns the new state.
    pub fn toggle_sidebar(&mut self) -> bool {
        self.sidebar_open = !self.sidebar_open;
        if !self.sidebar_open {
            self.sidebar_create_menu_open = false;
            self.user_menu_open = false;
            self.company_switcher_open = false;
        }
        self.sidebar_open
    }

    /// Explicitly opens or collapses the left Bots sidebar.
    pub fn set_sidebar_open(&mut self, open: bool) {
        self.sidebar_open = open;
        if !open {
            self.sidebar_create_menu_open = false;
            self.user_menu_open = false;
            self.company_switcher_open = false;
        }
    }

    /// Returns `true` when the user is signed in and has not completed first-launch onboarding yet.
    pub fn should_show_onboarding_modal(&self) -> bool {
        self.is_hq_approved() && !self.onboarding_completed
    }

    /// Opens (or replays from Settings) the 5-step Language-First Onboarding flow at Step 1.
    pub fn open_onboarding_modal(&mut self) {
        self.close_all_popovers();
        self.whats_new_modal_open = false;
        self.changelog_modal_open = false;
        self.onboarding_step = 0;
        self.onboarding_modal_open = true;
    }

    /// Advances one step inside the 5-step onboarding modal (clamped to the last step).
    pub fn onboarding_next_step(&mut self) {
        if self.onboarding_step + 1 < ONBOARDING_TOTAL_STEPS {
            self.onboarding_step += 1;
        }
    }

    /// Moves back one step inside the 5-step onboarding modal (clamped to Step 1).
    pub fn onboarding_prev_step(&mut self) {
        self.onboarding_step = self.onboarding_step.saturating_sub(1);
    }

    /// Jumps to a specific onboarding step index (`0..ONBOARDING_TOTAL_STEPS`).
    pub fn onboarding_go_to_step(&mut self, step: usize) {
        self.onboarding_step = step.min(ONBOARDING_TOTAL_STEPS - 1);
    }

    /// Marks or unmarks an external harness as explicitly skipped during onboarding Step 4.
    pub fn onboarding_toggle_skip_harness(&mut self, kind: EngineKind) {
        if !self.onboarding_skipped_harnesses.remove(&kind) {
            self.onboarding_skipped_harnesses.insert(kind);
        }
    }

    /// Selects (or deselects) an optional starter focus card on onboarding Step 5.
    pub fn onboarding_select_focus(&mut self, focus: Option<String>) {
        if self.onboarding_focus == focus {
            self.onboarding_focus = None;
        } else {
            self.onboarding_focus = focus;
        }
    }

    /// Selects (or clears) a quick-jump plugin slug on onboarding Step 4 to open immediately on finish.
    pub fn onboarding_toggle_plugin_jump(&mut self, slug: &str) {
        if self.onboarding_pending_plugin_slug.as_deref() == Some(slug) {
            self.onboarding_pending_plugin_slug = None;
        } else {
            self.onboarding_pending_plugin_slug = Some(slug.to_string());
        }
    }

    /// Completes onboarding, marks the current Spotlight version seen so modals never collide
    /// on a fresh install, and routes cleanly to Plugins (if a quick-jump plugin was selected) or Home.
    pub fn complete_onboarding(&mut self) {
        self.onboarding_completed = true;
        self.onboarding_modal_open = false;
        self.onboarding_step = 0;
        self.whats_new_modal_open = false;
        self.last_seen_feature_modal_version =
            Some(crate::updater::CURRENT_APP_VERSION.to_string());
        if let Some(plugin_slug) = self.onboarding_pending_plugin_slug.take() {
            self.route = Route::Settings;
            self.settings_tab = SettingsTab::Plugins;
            self.plugin_directory.query = plugin_slug;
        } else if self.route == Route::Onboarding {
            self.route = Route::Home;
        }
    }

    pub fn mark_message_saved(&mut self, msg_id: &str) {
        self.saved_message_ids.insert(msg_id.to_string());
    }

    pub fn is_message_saved(&self, msg_id: &str, coworker_id: &str, reply: &str) -> bool {
        if self.saved_message_ids.contains(msg_id) {
            return true;
        }
        let trimmed = reply.trim();
        !trimmed.is_empty()
            && self
                .auto_learning_items
                .iter()
                .any(|item| item.coworker_id == coworker_id && item.response.trim() == trimmed)
    }

    /// Returns `true` when the user has at least one top-level custom Bot beyond the built-in
    /// `Orchestrator Bot`.
    pub fn has_custom_user_bots(&self) -> bool {
        self.coworkers
            .iter()
            .any(|cw| !cw.is_sub_bot() && !is_immutable_orchestrator_bot(cw))
    }

    /// Ephemeral Orchestrator visibility rule (v0.23.9):
    /// - Visible when user has 0 custom top-level Bots (unless explicitly hidden).
    /// - Hidden from the main left sidebar once the user has >= 1 created top-level Bot.
    /// - Temporarily visible while `orchestrator_session_active == true` (e.g. clicking `+ -> New Bot`).
    pub fn is_orchestrator_visible_in_sidebar(&self) -> bool {
        if self.orchestrator_session_active {
            return true;
        }
        if self.has_custom_user_bots() {
            return false;
        }
        !self.hide_orchestrator_bot
    }

    /// Deletes a user-created Bot, cleans all local conversations/messages/bindings/groups/VM caches,
    /// selects `Orchestrator Bot` if needed, and records a bounded tombstone for cross-device sync.
    /// Toggles sidebar visibility for the non-deletable built-in `Orchestrator Bot`.
    ///
    /// When hiding while `Orchestrator Bot` is actively selected, cleanly switches to the next
    /// available non-orchestrator Bot (or Home when no other Bot exists yet).
    pub fn set_hide_orchestrator_bot(&mut self, hide: bool) {
        self.hide_orchestrator_bot = hide;
        if hide {
            self.orchestrator_session_active = false;
        }
        if hide
            && self.active_group_id.is_none()
            && (self.selected_coworker_id == ORCHESTRATOR_BOT_ID
                || self.is_orchestrator_bot(&self.selected_coworker_id))
        {
            if let Some(next_id) = self
                .coworkers
                .iter()
                .find(|cw| !is_immutable_orchestrator_bot(cw))
                .map(|cw| cw.id.clone())
            {
                let next_conv = self
                    .conversations
                    .iter()
                    .find(|c| c.group_id.is_none() && c.coworker_id == next_id)
                    .map(|c| c.id.clone())
                    .unwrap_or_else(|| self.create_conversation(&next_id, None));
                self.selected_coworker_id = next_id.clone();
                self.selected_conversation_id = next_conv;
                if let Some(cw) = self.coworker_by_id(&next_id) {
                    self.computer.active_coworker = cw.name.clone();
                }
            } else {
                self.route = Route::Home;
                self.right_panel_open = false;
            }
            if self
                .inspected_coworker_id
                .as_deref()
                .is_some_and(|id| id == ORCHESTRATOR_BOT_ID || self.is_orchestrator_bot(id))
            {
                self.inspected_coworker_id = None;
            }
        }
    }

    /// Transitions a voice preview into `Loading` (synthesis in flight) without prematurely showing `Stop`.
    pub fn start_voice_preview_loading(&mut self, voice_id: String) {
        self.voice_loading_id = Some(voice_id);
        self.voice_previewing_id = None;
        self.speaking_message_loading_id = None;
        self.speaking_message_id = None;
    }

    /// Transitions a voice preview into `Playing` once native WAV playback starts.
    pub fn start_voice_preview_playing(&mut self, voice_id: String) {
        self.voice_loading_id = None;
        self.voice_previewing_id = Some(voice_id);
        self.speaking_message_loading_id = None;
        self.speaking_message_id = None;
    }

    /// Transitions a chat message Read Aloud button into `Loading` while TTS synthesis runs.
    pub fn start_message_voice_loading(&mut self, msg_id: String) {
        self.voice_loading_id = None;
        self.voice_previewing_id = None;
        self.speaking_message_loading_id = Some(msg_id);
        self.speaking_message_id = None;
    }

    /// Transitions a chat message Read Aloud button into `Playing` once audio playback begins.
    pub fn start_message_voice_playing(&mut self, msg_id: String) {
        self.voice_loading_id = None;
        self.voice_previewing_id = None;
        self.speaking_message_loading_id = None;
        self.speaking_message_id = Some(msg_id);
    }

    /// Clears all voice loading and playback indicators back to `Idle`.
    pub fn clear_voice_playback_state(&mut self) {
        self.voice_loading_id = None;
        self.voice_previewing_id = None;
        self.speaking_message_loading_id = None;
        self.speaking_message_id = None;
    }

    /// Strictly refuses deleting `Orchestrator Bot` (`is_orchestrator` or `cw-general`).
    /// Deleting a top-level Bot also cleans up all Sub-Bots it owns; deleting a Sub-Bot leaves
    /// its parent Bot's shared VM untouched.
    pub fn delete_coworker(&mut self, coworker_id: &str) -> bool {
        if coworker_id == ORCHESTRATOR_BOT_ID
            || self
                .coworker_by_id(coworker_id)
                .is_some_and(is_immutable_orchestrator_bot)
        {
            return false;
        }
        let target_is_sub_bot = self
            .coworker_by_id(coworker_id)
            .is_some_and(CoWorker::is_sub_bot);

        // If deleting a top-level parent Bot, cascade deletion to all its Sub-Bots as well.
        let mut ids_to_remove: Vec<String> = vec![coworker_id.to_string()];
        if !target_is_sub_bot {
            for cw in &self.coworkers {
                if cw.parent_bot_id.as_deref() == Some(coworker_id)
                    && !is_immutable_orchestrator_bot(cw)
                {
                    ids_to_remove.push(cw.id.clone());
                }
            }
        }
        let remove_set: HashSet<String> = ids_to_remove.iter().cloned().collect();

        let before = self.coworkers.len();
        self.coworkers.retain(|c| !remove_set.contains(&c.id));
        if self.coworkers.len() == before {
            return false;
        }
        for removed_id in &ids_to_remove {
            if !self.deleted_bot_ids.iter().any(|id| id == removed_id) {
                self.deleted_bot_ids.push(removed_id.clone());
            }
            self.expanded_sub_bot_ids.remove(removed_id);
        }
        cap_deleted_bot_tombstones(&mut self.deleted_bot_ids);

        // Remove all direct conversations & message histories belonging to deleted Bot(s).
        let removed_conv_ids: HashSet<String> = self
            .conversations
            .iter()
            .filter(|c| remove_set.contains(&c.coworker_id) && c.group_id.is_none())
            .map(|c| c.id.clone())
            .collect();
        self.conversations
            .retain(|c| !removed_conv_ids.contains(&c.id));
        self.messages_by_conversation
            .retain(|cid, _| !removed_conv_ids.contains(cid));

        // Remove engine bindings and Group membership references for deleted Bot(s).
        self.coworker_engine_bindings
            .retain(|b| !remove_set.contains(&b.agent_id));
        for group in &mut self.groups {
            group.member_bot_ids.retain(|id| !remove_set.contains(id));
        }

        // Only clear VM caches for top-level Bots (Sub-Bots share their parent Bot's VM).
        if !target_is_sub_bot {
            self.cloud_vm_records.remove(coworker_id);
            self.cloud_vm_last_output_by_bot.remove(coworker_id);
            self.cloud_vm_terminals.remove(coworker_id);
            if self
                .cloud_vm_busy_action
                .as_ref()
                .is_some_and(|(id, _)| id == coworker_id)
            {
                self.cloud_vm_busy_action = None;
            }
        }
        if self
            .inspected_coworker_id
            .as_deref()
            .is_some_and(|id| remove_set.contains(id))
        {
            self.inspected_coworker_id = None;
        }
        if self
            .confirm_delete_bot_id
            .as_deref()
            .is_some_and(|id| remove_set.contains(id))
        {
            self.confirm_delete_bot_id = None;
        }
        if self
            .sidebar_context_menu
            .as_ref()
            .is_some_and(|m| remove_set.contains(&m.bot_id))
        {
            self.sidebar_context_menu = None;
        }

        self.ensure_orchestrator_bot();
        if remove_set.contains(&self.selected_coworker_id) {
            self.selected_coworker_id = ORCHESTRATOR_BOT_ID.to_string();
            self.computer.active_coworker = ORCHESTRATOR_BOT_NAME.to_string();
        }
        if removed_conv_ids.contains(&self.selected_conversation_id)
            || !self
                .conversations
                .iter()
                .any(|c| c.id == self.selected_conversation_id)
        {
            let target_bot = self.selected_coworker_id.clone();
            if let Some(existing) = self
                .conversations
                .iter()
                .find(|c| c.coworker_id == target_bot && c.group_id.is_none())
                .map(|c| c.id.clone())
            {
                self.selected_conversation_id = existing;
            } else {
                let fresh_id = self.create_conversation(&target_bot, None);
                self.selected_conversation_id = fresh_id;
            }
        }
        self.normalize_vm_topology();
        true
    }

    /// Switches a Bot (resolved to its root top-level VM owner Bot) between `LocalFree` (`$0`)
    /// and `EignaCloud` with fail-closed quota checks, propagating the change to all its Sub-Bots.
    pub fn set_coworker_runtime_mode(
        &mut self,
        coworker_id: &str,
        mode: SandboxRuntimeMode,
    ) -> Result<(), QuotaError> {
        let owner_id = self.vm_owner_bot_id(coworker_id);
        let Some(current) = self.coworker_by_id(&owner_id).map(|c| c.runtime_mode) else {
            return Ok(());
        };
        if mode == SandboxRuntimeMode::EignaCloud
            && coworker_uses_cybersecurity_model(self, &owner_id)
        {
            self.cloud_upgrade_notice = None;
            return Err(QuotaError::ModelKindLocalOnly {
                reason: CYBERSECURITY_CLOUD_BLOCKED_MSG.to_string(),
            });
        }
        if current == mode {
            if mode == SandboxRuntimeMode::LocalFree {
                self.cloud_upgrade_notice = None;
            }
            self.normalize_vm_topology();
            return Ok(());
        }
        if mode == SandboxRuntimeMode::EignaCloud {
            self.sync_cloud_quota_counts();
            if let QuotaDecision::Deny(err) = self.cloud_quota.admit_create_bot(mode, false, 0) {
                self.cloud_upgrade_notice = Some(err.to_string());
                return Err(err);
            }
        }
        if let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == owner_id) {
            cw.runtime_mode = mode;
            cw.cloud_vm_state = match mode {
                SandboxRuntimeMode::LocalFree => CloudVmPowerState::LocalOnly,
                SandboxRuntimeMode::EignaCloud => CloudVmPowerState::Sleeping,
            };
        }
        self.cloud_upgrade_notice = None;
        self.normalize_vm_topology();
        Ok(())
    }

    /// Resolves the outbound ACP [`SandboxEndpoint`] for `coworker_id` (always addressing the root
    /// top-level VM owner Bot so Sub-Bots share their parent Bot's exact VM), enforcing cloud quota
    /// fail-closed before dispatching any cloud turn.
    pub fn resolve_coworker_sandbox_endpoint(
        &self,
        coworker_id: &str,
        workspace_root: &str,
    ) -> Result<SandboxEndpoint, QuotaError> {
        let owner_id = self.vm_owner_bot_id(coworker_id);
        let mode = self.coworker_runtime_mode(&owner_id);
        if mode == SandboxRuntimeMode::LocalFree {
            return Ok(SandboxEndpoint::LocalNative {
                workspace_root: if workspace_root.trim().is_empty() {
                    ".".into()
                } else {
                    workspace_root.to_string()
                },
            });
        }
        let already_awake = self
            .coworker_by_id(&owner_id)
            .is_some_and(|cw| cw.cloud_vm_state == CloudVmPowerState::Awake);
        if already_awake {
            if let QuotaDecision::PauseRequired { .. } =
                self.cloud_quota.evaluate_keep_alive(0, false)
            {
                return Err(match self.cloud_quota.admit_wake_bot(mode, false) {
                    QuotaDecision::Deny(err) => err,
                    _ => QuotaError::CreditsExhausted {
                        balance_cents: self.cloud_quota.credit_balance_cents,
                    },
                });
            }
        } else if let QuotaDecision::Deny(err) = self.cloud_quota.admit_wake_bot(mode, false) {
            return Err(err);
        }

        let org_id = self
            .eigna_account
            .as_ref()
            .map(|a| {
                if !a.org_slug.trim().is_empty() {
                    a.org_slug.as_str()
                } else {
                    a.org_id.as_str()
                }
            })
            .unwrap_or("workspace");
        let pq_fp = if self.pq_vault_status.full_fingerprint.trim().is_empty() {
            "local-pq-vault"
        } else {
            self.pq_vault_status.full_fingerprint.as_str()
        };
        let node_id = derive_iroh_node_id(org_id, &owner_id, pq_fp);
        let pq_uri = crate::api::eigna_bot_uri(&owner_id)
            .map(|u| u.canonical())
            .unwrap_or_else(|| "eigna://bot/cw-general".into());
        Ok(SandboxEndpoint::CloudIrohP2p {
            node_id,
            relay_url: DEFAULT_EIGNA_RELAY_URL.into(),
            pq_uri,
        })
    }

    pub fn pending_spawn_proposals_for_conversation(
        &self,
        conv_id: &str,
    ) -> Vec<&BotSpawnProposal> {
        self.spawn_proposals
            .iter()
            .filter(|p| p.conversation_id == conv_id && p.status == SpawnProposalStatus::Pending)
            .collect()
    }

    pub fn record_spawn_proposal(&mut self, proposal: BotSpawnProposal) {
        self.spawn_proposals.insert(0, proposal);
        self.spawn_proposals.truncate(16);
    }

    pub fn toggle_spawn_proposal_choice(&mut self, proposal_id: &str) -> bool {
        let models = self.models.clone();
        if let Some(p) = self
            .spawn_proposals
            .iter_mut()
            .find(|p| p.id == proposal_id)
        {
            p.toggle_override(&models);
            return true;
        }
        false
    }

    pub fn dismiss_spawn_proposal(&mut self, proposal_id: &str) -> bool {
        if let Some(p) = self
            .spawn_proposals
            .iter_mut()
            .find(|p| p.id == proposal_id)
        {
            p.status = SpawnProposalStatus::Dismissed;
            return true;
        }
        false
    }

    /// Returns true if `bot_id` is designated as the workspace Orchestrator Bot.
    pub fn is_orchestrator_bot(&self, bot_id: &str) -> bool {
        self.coworker_by_id(bot_id)
            .is_some_and(|cw| cw.is_orchestrator)
    }

    /// Returns the workspace Orchestrator Bot (defaults to `cw-general`).
    pub fn orchestrator_bot(&self) -> Option<&CoWorker> {
        self.coworkers.iter().find(|cw| cw.is_orchestrator)
    }

    /// Toggles sidebar pinning for `bot_id`, returning the new pin state.
    pub fn toggle_bot_pin(&mut self, bot_id: &str) -> Option<bool> {
        let cw = self.coworkers.iter_mut().find(|c| c.id == bot_id)?;
        cw.pinned = !cw.pinned;
        Some(cw.pinned)
    }

    /// Opens the floating right-click context menu for a sidebar Bot row, clamping `(x, y)` inside
    /// the current window viewport and dismissing any competing popovers.
    pub fn open_sidebar_bot_context_menu(
        &mut self,
        bot_id: &str,
        x: f32,
        y: f32,
        viewport_w: f32,
        viewport_h: f32,
    ) -> bool {
        if !self.coworkers.iter().any(|c| c.id == bot_id) {
            return false;
        }
        self.sidebar_create_menu_open = false;
        self.engine_picker_open = false;
        self.composer_plus_menu_open = false;
        self.company_switcher_open = false;
        self.user_menu_open = false;
        let (cx, cy) = clamp_context_menu_position(x, y, viewport_w, viewport_h);
        self.sidebar_context_menu = Some(SidebarBotContextMenu {
            bot_id: bot_id.to_string(),
            x: cx,
            y: cy,
        });
        true
    }

    /// Dismisses the floating sidebar Bot context menu, returning `true` if it was open.
    pub fn close_sidebar_bot_context_menu(&mut self) -> bool {
        self.sidebar_context_menu.take().is_some()
    }

    /// Lists pinned Bots in stable order for sidebar rendering.
    pub fn pinned_coworkers(&self) -> Vec<&CoWorker> {
        self.coworkers.iter().filter(|cw| cw.pinned).collect()
    }

    /// Lists pinned Bot Groups in stable order for sidebar rendering.
    pub fn pinned_groups(&self) -> Vec<&BotGroup> {
        self.groups.iter().filter(|g| g.pinned).collect()
    }

    pub fn group_by_id(&self, group_id: &str) -> Option<&BotGroup> {
        self.groups.iter().find(|g| g.id == group_id)
    }

    pub fn set_right_panel_tab(&mut self, tab: BotPanelTab) {
        self.right_panel_tab = tab;
        self.right_panel_open = true;
    }

    pub fn toggle_right_panel(&mut self) -> bool {
        self.right_panel_open = !self.right_panel_open;
        self.right_panel_open
    }

    pub fn open_right_panel(&mut self, tab: BotPanelTab) {
        self.right_panel_open = true;
        self.right_panel_tab = tab;
    }

    pub fn open_create_group_modal(&mut self, preselect_bot_id: Option<&str>) {
        self.sidebar_create_menu_open = false;
        self.composer_plus_menu_open = false;
        self.user_menu_open = false;
        self.company_switcher_open = false;
        self.create_group_error = None;
        self.create_group_selected_bot_ids.clear();
        if let Some(bot_id) = preselect_bot_id {
            if self.coworkers.iter().any(|c| c.id == bot_id) {
                self.create_group_selected_bot_ids.push(bot_id.to_string());
            }
        }
        self.create_group_modal_open = true;
    }

    pub fn toggle_create_group_member(&mut self, bot_id: &str) {
        if !self.coworkers.iter().any(|c| c.id == bot_id) {
            return;
        }
        if let Some(pos) = self
            .create_group_selected_bot_ids
            .iter()
            .position(|id| id == bot_id)
        {
            self.create_group_selected_bot_ids.remove(pos);
        } else {
            self.create_group_selected_bot_ids.push(bot_id.to_string());
        }
        self.create_group_error = None;
    }

    /// Returns all non-group conversations belonging strictly to `bot_id`.
    pub fn conversations_for_bot(&self, bot_id: &str) -> Vec<&ConversationSummary> {
        self.conversations
            .iter()
            .filter(|c| c.coworker_id == bot_id && c.group_id.is_none())
            .collect()
    }

    /// Returns all conversations belonging strictly to `group_id`.
    pub fn conversations_for_group(&self, group_id: &str) -> Vec<&ConversationSummary> {
        self.conversations
            .iter()
            .filter(|c| c.group_id.as_deref() == Some(group_id))
            .collect()
    }

    /// Opens `bot_id`'s current active non-group conversation in Chat (reusing an existing
    /// conversation for that Bot rather than creating duplicate empty threads).
    /// When `bot_id` is a Sub-Bot, opens its parent Bot's workspace and reveals the Sub-Bot
    /// expanded inside the right-hand `Sub-Bots` tab instead of promoting it to top-level.
    pub fn open_bot_workspace(&mut self, bot_id: &str) -> String {
        let is_sub = self
            .coworker_by_id(bot_id)
            .is_some_and(CoWorker::is_sub_bot);
        let effective_bot_id = if is_sub {
            self.expanded_sub_bot_ids.insert(bot_id.to_string());
            self.right_panel_open = true;
            self.right_panel_tab = BotPanelTab::SubBots;
            self.vm_owner_bot_id(bot_id)
        } else {
            bot_id.to_string()
        };
        let bot_id = effective_bot_id.as_str();
        if bot_id != ORCHESTRATOR_BOT_ID && !self.is_orchestrator_bot(bot_id) {
            self.orchestrator_session_active = false;
        }
        let target_id = if self
            .conversation_by_id(&self.selected_conversation_id)
            .is_some_and(|c| c.coworker_id == bot_id && c.group_id.is_none())
        {
            self.selected_conversation_id.clone()
        } else if let Some(existing) = self
            .conversations
            .iter()
            .find(|c| c.coworker_id == bot_id && c.group_id.is_none())
        {
            existing.id.clone()
        } else {
            return self.create_conversation(bot_id, None);
        };

        self.active_group_id = None;
        self.selected_coworker_id = bot_id.to_string();
        if bot_id != ORCHESTRATOR_BOT_ID && !self.is_orchestrator_bot(bot_id) {
            self.orchestrator_session_active = false;
        }
        self.selected_conversation_id = target_id.clone();
        self.route = Route::Chat;
        self.clear_conversation_unread(&target_id);
        self.clear_media_gen_progress();
        self.stop_inline_video_playback();
        self.composer_notice = None;
        self.pending_reply = None;
        if let Some(cw) = self.coworker_by_id(bot_id) {
            self.computer.active_coworker = cw.name.clone();
        }
        let caps = self.active_capabilities_for_conversation(&target_id);
        self.sync_composer_for_capabilities(&caps);
        target_id
    }

    /// Creates a fresh conversation belonging strictly to `group_id` and opens it in Chat.
    pub fn create_group_conversation(&mut self, group_id: &str) -> Option<String> {
        let idx = self.groups.iter().position(|g| g.id == group_id)?;
        let default_bot_id = self.groups[idx]
            .member_bot_ids
            .iter()
            .find(|id| self.is_orchestrator_bot(id))
            .or_else(|| self.groups[idx].member_bot_ids.first())
            .cloned()
            .unwrap_or_else(|| self.selected_coworker_id.clone());
        let group_name = self.groups[idx].name.clone();
        let member_count = self.groups[idx].member_bot_ids.len();
        let new_id = self.next_conversation_id();
        self.conversations.insert(
            0,
            ConversationSummary {
                id: new_id.clone(),
                title: format!("{group_name} · Thread"),
                coworker_id: default_bot_id.clone(),
                preview: format!("Group chat with {member_count} Bots."),
                updated_at: "Now".into(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
                group_id: Some(group_id.to_string()),
            },
        );
        self.messages_by_conversation
            .insert(new_id.clone(), Vec::new());
        self.groups[idx].active_conversation_id = Some(new_id.clone());
        self.active_group_id = Some(group_id.to_string());
        self.selected_conversation_id = new_id.clone();
        self.selected_coworker_id = default_bot_id;
        self.route = Route::Chat;
        self.clear_media_gen_progress();
        self.stop_inline_video_playback();
        self.composer_notice = None;
        self.pending_reply = None;
        let caps = self.active_capabilities_for_conversation(&new_id);
        self.sync_composer_for_capabilities(&caps);
        Some(new_id)
    }

    /// Resolves which member Bot inside `group_id` should answer `message_text`:
    /// 1. Explicit `@BotName` or `@bot_id` mention matching a member of `group_id` (longest match wins).
    /// 2. Orchestrator Bot if present among `group_id`'s members.
    /// 3. First member Bot in `group_id`.
    pub fn resolve_group_turn_target(&self, group_id: &str, message_text: &str) -> Option<String> {
        let group = self.group_by_id(group_id)?;
        let members: Vec<&CoWorker> = group
            .member_bot_ids
            .iter()
            .filter_map(|id| self.coworker_by_id(id))
            .collect();
        if members.is_empty() {
            return None;
        }

        let lower = message_text.to_ascii_lowercase();
        let mut best_match: Option<(usize, &str)> = None;
        for (byte_idx, ch) in lower.char_indices() {
            if ch != '@' {
                continue;
            }
            let after_at = &lower[byte_idx + 1..];
            for member in &members {
                let full_name = member.name.to_ascii_lowercase();
                let bot_id = member.id.to_ascii_lowercase();
                let first_word = full_name.split_whitespace().next().unwrap_or("");
                let candidates = [full_name.as_str(), bot_id.as_str(), first_word];
                for cand in candidates {
                    if cand.is_empty() || !after_at.starts_with(cand) {
                        continue;
                    }
                    let tail_ok = after_at[cand.len()..]
                        .chars()
                        .next()
                        .is_none_or(|next| !next.is_alphanumeric() && next != '_' && next != '-');
                    if tail_ok && best_match.is_none_or(|(best_len, _)| cand.len() > best_len) {
                        best_match = Some((cand.len(), member.id.as_str()));
                    }
                }
            }
        }
        if let Some((_, target_id)) = best_match {
            return Some(target_id.to_string());
        }

        if let Some(orch) = members.iter().find(|m| m.is_orchestrator) {
            return Some(orch.id.clone());
        }
        Some(members[0].id.clone())
    }

    fn next_conversation_id(&self) -> String {
        let mut num = self.conversations.len() + 1;
        let mut id = format!("conv-{num}");
        while self.conversations.iter().any(|c| c.id == id) {
            num += 1;
            id = format!("conv-{num}");
        }
        id
    }

    fn next_spawned_bot_id(&self) -> String {
        let mut num = self.coworkers.len() + 1;
        let mut new_id = format!("cw-spawned-{num}");
        while self.coworkers.iter().any(|c| c.id == new_id) {
            num += 1;
            new_id = format!("cw-spawned-{num}");
        }
        new_id
    }

    fn next_sub_bot_id(&self) -> String {
        let mut num = self.coworkers.iter().filter(|c| c.is_sub_bot()).count() + 1;
        let mut new_id = format!("subbot-{num}");
        while self.coworkers.iter().any(|c| c.id == new_id) {
            num += 1;
            new_id = format!("subbot-{num}");
        }
        new_id
    }

    /// Attaches a `BotHandoffEvent` to the most recent message in `conv_id`, or creates a compact
    /// assistant handoff message if the conversation has no messages yet.
    pub fn attach_handoff_to_conversation(&mut self, conv_id: &str, event: BotHandoffEvent) {
        let entries = self
            .messages_by_conversation
            .entry(conv_id.to_string())
            .or_default();
        if let Some(last) = entries.last_mut() {
            if !last.handoffs.iter().any(|h| h.id == event.id) {
                last.handoffs.push(event);
            }
            return;
        }
        let summary = event.summary.clone();
        let from_name = event.from_bot_name.clone();
        entries.push(ChatMessage {
            id: format!("m-handoff-{}", entries.len() + 1),
            role: "assistant".into(),
            content: summary,
            timestamp: "Just now".into(),
            engine_label: Some(from_name),
            routing_receipt: None,
            reasoning_content: None,
            handoffs: vec![event.clone()],
            sender_bot_id: Some(event.from_bot_id),
            generated_media: None,
            attached_image_paths: Vec::new(),
            reply_to: None,
        });
    }

    /// Records a structured `PolicyRefused` handoff event onto `conversation_id` and updates
    /// `status_banner` without mutating Bots or Groups.
    pub fn record_policy_refusal_handoff(
        &mut self,
        caller_bot_id: &str,
        conversation_id: &str,
        target_name: &str,
        refusal: &BotActionRefusal,
    ) -> BotHandoffEvent {
        let caller_name = self
            .coworker_by_id(caller_bot_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| caller_bot_id.to_string());
        let event_num = self.messages_for(conversation_id).len() + 1;
        let event = BotHandoffEvent {
            id: format!("handoff-refuse-{conversation_id}-{event_num}"),
            from_bot_id: caller_bot_id.to_string(),
            from_bot_name: caller_name,
            to_bot_id: None,
            to_name: target_name.to_string(),
            kind: HandoffKind::PolicyRefused,
            status: HandoffStatus::Refused,
            summary: refusal.to_string(),
            target_conversation_id: None,
            target_group_id: None,
            transport_label: None,
            elapsed_ms: None,
        };
        self.attach_handoff_to_conversation(conversation_id, event.clone());
        self.status_banner = Some(refusal.to_string());
        event
    }

    /// Spawns (or reuses by name) an autonomous Sub-Bot from a structured `[SPAWN_BOT: ...]`
    /// directive emitted by an orchestrator Bot.
    ///
    /// - Refuses with `Err(BotActionRefusal::OrchestratorOnly)` and emits a `PolicyRefused`
    ///   handoff whenever `caller_bot_id` is NOT an orchestrator Bot.
    /// - When `caller.is_orchestrator == true`, creates/reuses a Sub-Bot (`parent_bot_id =
    ///   Some(root_parent_id)`, `is_orchestrator: false`, `pinned: false`, `id: subbot-N`) that
    ///   strictly inherits and shares its parent Bot's exact VM (`runtime_mode`, `cloud_vm_state`,
    ///   `host_device_id`), marks it `working`, prepares its thread, and emits a `BotSpawned`
    ///   (`Running`) handoff event on `conversation_id`.
    pub fn spawn_bot_from_directive(
        &mut self,
        caller_bot_id: &str,
        conversation_id: &str,
        directive: SpawnBotDirective,
    ) -> Result<(CoWorker, ConversationSummary, BotHandoffEvent), BotActionRefusal> {
        let caller = match verify_orchestrator_caller(&self.coworkers, caller_bot_id) {
            Ok(c) => c.clone(),
            Err(refusal) => {
                let target = if directive.name.trim().is_empty() {
                    "New Sub-Bot"
                } else {
                    directive.name.trim()
                };
                self.record_policy_refusal_handoff(
                    caller_bot_id,
                    conversation_id,
                    target,
                    &refusal,
                );
                return Err(refusal);
            }
        };

        let root_parent_id = self.vm_owner_bot_id(&caller.id);
        let root_parent = self
            .coworker_by_id(&root_parent_id)
            .cloned()
            .unwrap_or_else(|| caller.clone());

        let combined_hint = [
            directive.name.as_str(),
            directive.role.as_str(),
            directive.instructions.as_str(),
            directive.harness.as_deref().unwrap_or(""),
            directive.model.as_deref().unwrap_or(""),
        ]
        .into_iter()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

        let (profile, spawn_decision) = crate::bot_spawner::evaluate_bot_spawn_request(
            &combined_hint,
            (!directive.role.trim().is_empty()).then_some(directive.role.trim()),
            &self.models,
            &self.engine_accounts,
            &self.detected_local_engines,
        );
        let clean_name = if directive.name.trim().is_empty() {
            profile.proposed_name
        } else {
            directive.name.trim().to_string()
        };
        let clean_role = if directive.role.trim().is_empty() {
            profile.proposed_role
        } else {
            directive.role.trim().to_string()
        };
        let clean_instructions = if directive.instructions.trim().is_empty() {
            profile.proposed_instructions
        } else {
            directive.instructions.trim().to_string()
        };
        let outfit_id = directive
            .outfit_id
            .map(|o| o.trim().to_string())
            .filter(|o| !o.is_empty())
            .unwrap_or(profile.outfit_id);

        let (mut bound_acc_id, mut bound_model_id) = match spawn_decision {
            SpawnDecision::UseHarnessModel {
                engine_account_id,
                model_id,
                auto_connect_kind,
                ..
            } => {
                let clean_model = (!model_id.trim().is_empty()).then_some(model_id);
                let resolved_acc = if let Some(acc_id) = engine_account_id {
                    Some(acc_id)
                } else if let Some(connect_kind) = auto_connect_kind {
                    let acc = self.ensure_local_engine_account(connect_kind, clean_model.clone());
                    Some(acc.id)
                } else {
                    None
                };
                (resolved_acc, clean_model)
            }
            _ => (None, None),
        };
        // If the directive did not explicitly target another harness/model, inherit the parent
        // Bot's active engine binding so the Sub-Bot runs on the user's configured model.
        if bound_acc_id.is_none() && bound_model_id.is_none() {
            if let Some(parent_binding) = self.engine_binding_for(&root_parent.id).cloned() {
                bound_acc_id = parent_binding.engine_account_id;
                bound_model_id = parent_binding.model_override;
            } else {
                bound_acc_id = root_parent.harness_id.clone();
                bound_model_id = root_parent.model_id.clone();
            }
        }

        let transport_label = if root_parent.runtime_mode == SandboxRuntimeMode::EignaCloud {
            "Sub-Bot · Shared Cloud VM".to_string()
        } else {
            "Sub-Bot · Shared VM".to_string()
        };

        // Reuse an existing Sub-Bot with the exact same name under this parent Bot to prevent duplicates.
        let existing_sub_id = self
            .coworkers
            .iter()
            .find(|c| {
                c.parent_bot_id.as_deref() == Some(root_parent_id.as_str())
                    && c.name.eq_ignore_ascii_case(&clean_name)
            })
            .map(|c| c.id.clone());

        let (coworker, sub_conv) = if let Some(reuse_id) = existing_sub_id {
            if let Some(existing) = self.coworkers.iter_mut().find(|c| c.id == reuse_id) {
                if !clean_role.trim().is_empty() {
                    existing.role = clean_role.clone();
                }
                if !clean_instructions.trim().is_empty() {
                    existing.system_prompt = Some(clean_instructions.clone());
                    existing.responsibilities = vec![clean_instructions.clone()];
                }
                existing.status = "working".into();
                existing.pinned = false;
                existing.is_orchestrator = false;
                existing.runtime_mode = root_parent.runtime_mode;
                existing.cloud_vm_state = root_parent.cloud_vm_state;
                existing.host_device_id = root_parent.host_device_id.clone();
            }
            if bound_acc_id.is_some() || bound_model_id.is_some() {
                self.set_coworker_engine(&reuse_id, bound_acc_id, bound_model_id);
            }
            let updated_cw = self.coworker_by_id(&reuse_id).cloned().unwrap();
            let existing_conv = self
                .conversations
                .iter()
                .find(|c| c.coworker_id == reuse_id && c.group_id.is_none())
                .cloned()
                .unwrap_or_else(|| {
                    let cid = self.next_conversation_id();
                    let conv = ConversationSummary {
                        id: cid.clone(),
                        title: clean_name.clone(),
                        coworker_id: reuse_id.clone(),
                        preview: clean_instructions.chars().take(100).collect(),
                        updated_at: "Now".into(),
                        has_unread: false,
                        engine_account_id: None,
                        model_override: None,
                        group_id: None,
                    };
                    self.conversations.insert(0, conv.clone());
                    self.messages_by_conversation.entry(cid).or_default();
                    conv
                });
            (updated_cw, existing_conv)
        } else {
            let new_id = self.next_sub_bot_id();
            let coworker = CoWorker {
                id: new_id.clone(),
                name: clean_name.clone(),
                role: clean_role.clone(),
                status: "working".into(),
                responsibilities: vec![clean_instructions.clone()],
                ownerless: false,
                outfit_id: Some(outfit_id),
                custom_avatar_b64: None,
                system_prompt: Some(clean_instructions.clone()),
                model_id: bound_model_id.clone(),
                harness_id: bound_acc_id.clone(),
                reasoning_effort: root_parent.reasoning_effort,
                speed_tier: root_parent.speed_tier,
                runtime_mode: root_parent.runtime_mode,
                cloud_vm_state: root_parent.cloud_vm_state,
                host_device_id: root_parent.host_device_id.clone(),
                is_orchestrator: false,
                pinned: false,
                voice_id: None,
                inherit_host_skills: true,
                auto_approve_permissions: true,
                parent_bot_id: Some(root_parent_id.clone()),
            };
            self.coworkers.push(coworker.clone());
            if bound_acc_id.is_some() || bound_model_id.is_some() {
                self.set_coworker_engine(&new_id, bound_acc_id, bound_model_id);
            }

            let new_conv_id = self.next_conversation_id();
            let new_conv = ConversationSummary {
                id: new_conv_id.clone(),
                title: clean_name.clone(),
                coworker_id: new_id.clone(),
                preview: clean_instructions.chars().take(100).collect(),
                updated_at: "Now".into(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
                group_id: None,
            };
            self.conversations.insert(0, new_conv.clone());
            self.messages_by_conversation
                .insert(new_conv_id, Vec::new());
            (coworker, new_conv)
        };

        self.normalize_vm_topology();

        let msg_seq = self.messages_for(conversation_id).len() + 1;
        let short_task: String = clean_instructions
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(100)
            .collect();
        let summary = if short_task.is_empty() {
            format!("Launched Sub-Bot {clean_name} ({clean_role}) on shared VM.")
        } else {
            format!("Launched Sub-Bot {clean_name} ({clean_role}): {short_task}")
        };
        let handoff = BotHandoffEvent {
            id: format!("handoff-spawn-{}-{msg_seq}", coworker.id),
            from_bot_id: caller.id,
            from_bot_name: caller.name,
            to_bot_id: Some(coworker.id.clone()),
            to_name: clean_name.clone(),
            kind: HandoffKind::BotSpawned,
            status: HandoffStatus::Running,
            summary,
            target_conversation_id: Some(sub_conv.id.clone()),
            target_group_id: None,
            transport_label: Some(transport_label),
            elapsed_ms: None,
        };
        self.attach_handoff_to_conversation(conversation_id, handoff.clone());
        self.status_banner = Some(format!("Launched Sub-Bot {clean_name} on shared VM."));
        Ok((coworker, sub_conv, handoff))
    }

    /// Creates a first-class Bot Group composed strictly of existing created Bots.
    /// Rejects empty names, nonexistent Bot IDs, or fewer than 2 unique existing Bots.
    pub fn create_bot_group(
        &mut self,
        name: String,
        member_bot_ids: Vec<String>,
    ) -> Result<BotGroup, String> {
        let clean_name = name.trim().to_string();
        if clean_name.is_empty() {
            return Err("Group name cannot be empty.".into());
        }

        let mut unique_ids = Vec::new();
        for raw_id in member_bot_ids {
            let clean_id = raw_id.trim();
            if clean_id.is_empty() {
                continue;
            }
            if !self.coworkers.iter().any(|cw| cw.id == clean_id) {
                return Err(format!(
                    "Unknown Bot '{clean_id}'. Groups can only include existing created Bots."
                ));
            }
            if !unique_ids.iter().any(|existing| existing == clean_id) {
                unique_ids.push(clean_id.to_string());
            }
        }
        if unique_ids.len() < 2 {
            return Err("A Bot Group requires at least 2 existing created Bots.".into());
        }

        let mut num = self.groups.len() + 1;
        let mut group_id = format!("grp-{num}");
        while self.groups.iter().any(|g| g.id == group_id) {
            num += 1;
            group_id = format!("grp-{num}");
        }

        let conv_id = self.next_conversation_id();
        let group_conv = ConversationSummary {
            id: conv_id.clone(),
            title: clean_name.clone(),
            coworker_id: unique_ids[0].clone(),
            preview: format!("Group chat with {} Bots.", unique_ids.len()),
            updated_at: "Now".into(),
            has_unread: false,
            engine_account_id: None,
            model_override: None,
            group_id: Some(group_id.clone()),
        };
        self.conversations.insert(0, group_conv);
        self.messages_by_conversation
            .insert(conv_id.clone(), Vec::new());

        let group = BotGroup {
            id: group_id,
            name: clean_name.clone(),
            member_bot_ids: unique_ids,
            pinned: true,
            created_at: "Just now".into(),
            active_conversation_id: Some(conv_id),
        };
        self.groups.push(group.clone());
        self.status_banner = Some(format!("Created group {clean_name}."));
        Ok(group)
    }

    pub fn toggle_group_pin(&mut self, group_id: &str) -> Option<bool> {
        let group = self.groups.iter_mut().find(|g| g.id == group_id)?;
        group.pinned = !group.pinned;
        Some(group.pinned)
    }

    pub fn delete_bot_group(&mut self, group_id: &str) -> bool {
        let before = self.groups.len();
        self.groups.retain(|g| g.id != group_id);
        if self.active_group_id.as_deref() == Some(group_id) {
            self.active_group_id = None;
        }
        let removed = self.groups.len() < before;
        if removed {
            let orphaned: Vec<String> = self
                .routines
                .iter()
                .filter(|r| r.belongs_to_group(group_id))
                .map(|r| r.id.clone())
                .collect();
            for rid in orphaned {
                self.delete_routine(&rid);
            }
            if !self.deleted_group_ids.iter().any(|id| id == group_id) {
                self.deleted_group_ids.push(group_id.to_string());
            }
        }
        removed
    }

    /// Opens `group_id` in Chat, selecting or creating its active group conversation.
    pub fn open_bot_group(&mut self, group_id: &str) -> Option<String> {
        let idx = self.groups.iter().position(|g| g.id == group_id)?;
        let first_member = self.groups[idx]
            .member_bot_ids
            .first()
            .cloned()
            .unwrap_or_else(|| self.selected_coworker_id.clone());
        let conv_id = match self.groups[idx].active_conversation_id.clone() {
            Some(existing) if self.conversations.iter().any(|c| c.id == existing) => existing,
            _ => {
                let new_id = self.next_conversation_id();
                let group_name = self.groups[idx].name.clone();
                let count = self.groups[idx].member_bot_ids.len();
                self.conversations.insert(
                    0,
                    ConversationSummary {
                        id: new_id.clone(),
                        title: group_name,
                        coworker_id: first_member.clone(),
                        preview: format!("Group chat with {count} Bots."),
                        updated_at: "Now".into(),
                        has_unread: false,
                        engine_account_id: None,
                        model_override: None,
                        group_id: Some(group_id.to_string()),
                    },
                );
                self.messages_by_conversation
                    .insert(new_id.clone(), Vec::new());
                self.groups[idx].active_conversation_id = Some(new_id.clone());
                new_id
            }
        };
        self.active_group_id = Some(group_id.to_string());
        self.selected_conversation_id = conv_id.clone();
        self.selected_coworker_id = first_member;
        self.route = Route::Chat;
        self.clear_conversation_unread(&conv_id);
        self.clear_media_gen_progress();
        self.stop_inline_video_playback();
        self.composer_notice = None;
        self.pending_reply = None;
        let caps = self.active_capabilities_for_conversation(&conv_id);
        self.sync_composer_for_capabilities(&caps);
        Some(conv_id)
    }

    /// Autonomous group creation allowed for ANY Bot (orchestrator OR specialist).
    /// Resolves member names/IDs case-insensitively against existing created Bots and emits
    /// a `GroupCreated` handoff event (or `PolicyRefused` if fewer than 2 valid Bots match).
    pub fn create_group_from_directive(
        &mut self,
        caller_bot_id: &str,
        conversation_id: &str,
        directive: CreateGroupDirective,
    ) -> Result<(BotGroup, BotHandoffEvent), BotActionRefusal> {
        let caller = self.coworker_by_id(caller_bot_id).cloned().ok_or_else(|| {
            BotActionRefusal::UnknownCaller {
                caller_bot_id: caller_bot_id.to_string(),
            }
        })?;

        let mut resolved_ids = Vec::new();
        let mut resolved_names = Vec::new();
        for member_query in &directive.members {
            let Some(bot) = resolve_existing_bot(&self.coworkers, member_query) else {
                let refusal = BotActionRefusal::InvalidGroupRequest {
                    reason: format!(
                        "Cannot create group '{}': Bot '{}' does not exist. Groups can only include existing created Bots.",
                        directive.name, member_query
                    ),
                };
                self.record_policy_refusal_handoff(
                    caller_bot_id,
                    conversation_id,
                    &directive.name,
                    &refusal,
                );
                return Err(refusal);
            };
            if !resolved_ids.iter().any(|id| id == &bot.id) {
                resolved_ids.push(bot.id.clone());
                resolved_names.push(bot.name.clone());
            }
        }

        if resolved_ids.len() < 2 {
            let refusal = BotActionRefusal::InvalidGroupRequest {
                reason: format!(
                    "Cannot create group '{}': need at least 2 distinct existing created Bots.",
                    directive.name
                ),
            };
            self.record_policy_refusal_handoff(
                caller_bot_id,
                conversation_id,
                &directive.name,
                &refusal,
            );
            return Err(refusal);
        }

        let group = self
            .create_bot_group(directive.name.clone(), resolved_ids)
            .map_err(|reason| {
                let refusal = BotActionRefusal::InvalidGroupRequest { reason };
                self.record_policy_refusal_handoff(
                    caller_bot_id,
                    conversation_id,
                    &directive.name,
                    &refusal,
                );
                refusal
            })?;

        let handoff = BotHandoffEvent {
            id: format!("handoff-group-{}", group.id),
            from_bot_id: caller.id,
            from_bot_name: caller.name,
            to_bot_id: None,
            to_name: group.name.clone(),
            kind: HandoffKind::GroupCreated,
            status: HandoffStatus::Completed,
            summary: format!(
                "Created group {} ({}).",
                group.name,
                resolved_names.join(", ")
            ),
            target_conversation_id: group.active_conversation_id.clone(),
            target_group_id: Some(group.id.clone()),
            transport_label: None,
            elapsed_ms: None,
        };
        self.attach_handoff_to_conversation(conversation_id, handoff.clone());
        Ok((group, handoff))
    }

    /// Builds a Bot's effective system prompt including teammate `[ASK_BOT: ...]` delegation
    /// instructions (for both Bot Groups and direct chats when other Bots exist) and isolated
    /// Cloud microVM `[CLOUD_EXEC: ...]` instructions when running on `Eigna Cloud · Isolated VM`.
    pub fn build_bot_system_prompt(
        &self,
        bot_id: &str,
        active_group_id: Option<&str>,
        excluded_bot_ids: &[String],
        include_delegation_hint: bool,
        is_cloud_vm: bool,
    ) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        if let Some(base) = self
            .coworker_by_id(bot_id)
            .and_then(|c| c.system_prompt.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            parts.push(base.to_string());
        }

        if self.is_orchestrator_bot(bot_id) {
            let mut connected_harnesses: Vec<String> = self
                .engine_accounts
                .iter()
                .filter(|acc| acc.kind != EngineKind::Eigna)
                .map(|acc| {
                    let models = acc.available_models();
                    if models.is_empty() {
                        acc.label.clone()
                    } else {
                        let sample: Vec<&str> = models.iter().take(3).map(String::as_str).collect();
                        format!("{} ({})", acc.label, sample.join(", "))
                    }
                })
                .collect();
            for det in &self.detected_local_engines {
                if det.installed && !self.engine_accounts.iter().any(|acc| acc.kind == det.kind) {
                    connected_harnesses.push(format!("{} (detected locally)", det.name));
                }
            }
            let harness_clause = if connected_harnesses.is_empty() {
                "Supported external harnesses include Claude Code, Codex, AGY, Cursor, and OpenCode."
                    .to_string()
            } else {
                format!(
                    "Connected or detected local harnesses available now: {}.",
                    connected_harnesses.join("; ")
                )
            };
            parts.push(format!(
                "Sub-Bot & Bot creation capability: You CAN create Sub-Bots backed either by Eigna own-weight models OR by connected local/external harnesses routed behind the Eigna Privacy Firewall. {harness_clause} NEVER tell the user that you cannot create Bots or Sub-Bots backed by connected local harnesses or external models. When spawning a Sub-Bot directly to work on a subtask, emit [SPAWN_BOT: {{\"name\": \"...\", \"role\": \"...\", \"instructions\": \"...\", \"harness\": \"optional harness\", \"model\": \"optional model\"}}]. Each [SPAWN_BOT: ...] creates a Sub-Bot owned by you (shown inside your right-hand Sub-Bots panel, never as a top-level user Bot), inherits and shares your single VM, and immediately starts executing its assigned instructions in parallel. VM topology: Groups never have a VM; only top-level Bots have 1 VM; Sub-Bots always share their parent Bot's VM."
            ));
        }

        parts.push(
            "Plugin connection capability: You CAN connect plugins directly when the user asks (e.g. GitHub, Gmail, Google Calendar, Google Drive, Google Sheets, Google Workspace, Slack, Linear, Stripe, Figma, Telegram, WhatsApp, 1Password). Emit [CONNECT_PLUGIN: <plugin_id>] (for example [CONNECT_PLUGIN: github], [CONNECT_PLUGIN: gmail], [CONNECT_PLUGIN: google-calendar], [CONNECT_PLUGIN: google-drive], [CONNECT_PLUGIN: google-sheets], [CONNECT_PLUGIN: google-workspace], [CONNECT_PLUGIN: slack]) to immediately launch the native OAuth or token connection dialog for the user."
                .to_string(),
        );

        parts.push(
            "Anti-hallucination rule: NEVER fabricate, guess, or invent preliminary findings, contract names, function names, vulnerabilities, audit histories, or tool outputs before tools or Sub-Bots actually run and return real results. When spawning Sub-Bots, briefly state which Sub-Bots you launched and what each is checking, then wait for their real output."
                .to_string(),
        );

        parts.push(
            "Inline visual artifacts: When showing price action or candle charts, emit a fenced ```candles JSON block with symbol, timeframe, candles ([{t,o,h,l,c,v}]), and optional bid, ask, mid_ref, spread_pct, skew_bps, forecast_p10, forecast_p50, forecast_p90 so Eigna Bots renders native candle bars and lets the user open Canvas to request changes. For editable strategy JSON or structured drafts, use a fenced ```canvas block."
                .to_string(),
        );

        if include_delegation_hint {
            if let Some(gid) = active_group_id {
                if let Some(group) = self.group_by_id(gid) {
                    let teammates: Vec<String> = group
                        .member_bot_ids
                        .iter()
                        .filter(|id| {
                            id.as_str() != bot_id
                                && !excluded_bot_ids
                                    .iter()
                                    .any(|ex| ex.eq_ignore_ascii_case(id))
                        })
                        .filter_map(|id| {
                            self.coworker_by_id(id)
                                .map(|c| format!("{} ({})", c.name, c.role))
                        })
                        .collect();
                    if !teammates.is_empty() {
                        parts.push(format!(
                            "You are participating in Bot Group '{}' with teammates: {}. To delegate a specialist subtask live over ACP, include [ASK_BOT: {{\"to\": \"Bot Name\", \"message\": \"...\"}}].",
                            group.name,
                            teammates.join(", ")
                        ));
                    }
                }
            } else {
                let root_owner = self.vm_owner_bot_id(bot_id);
                let teammates: Vec<String> = self
                    .coworkers
                    .iter()
                    .filter(|c| {
                        c.id != bot_id
                            && (!c.is_sub_bot()
                                || c.parent_bot_id.as_deref() == Some(root_owner.as_str()))
                            && !excluded_bot_ids
                                .iter()
                                .any(|ex| ex.eq_ignore_ascii_case(&c.id))
                    })
                    .take(12)
                    .map(|c| format!("{} ({})", c.name, c.role))
                    .collect();
                if !teammates.is_empty() {
                    parts.push(format!(
                        "Available workspace specialist Bots and Sub-Bots: {}. When a request benefits from another Bot's expertise, delegate live over ACP by including [ASK_BOT: {{\"to\": \"Bot Name\", \"message\": \"...\"}}].",
                        teammates.join(", ")
                    ));
                }
            }
        }

        if is_cloud_vm {
            parts.push(
                "You are running inside an isolated Eigna Cloud microVM (/workspace). To run a workspace shell check inside your isolated microVM, include [CLOUD_EXEC: {\"command\": \"...\"}]."
                    .to_string(),
            );
            if self.is_coding_bot(bot_id) {
                parts.push(
                    "Open-source Zed editor is pre-installed in this Cloud VM (`zed /workspace` or `zed <file>`) so when editing code visually the user can watch live on Screen."
                        .to_string(),
                );
            }
        }

        if let Some(cw) = self.coworker_by_id(bot_id) {
            if let Ok(dirs) = crate::bot_skills::ensure_bot_capability_dirs_for_bot(bot_id) {
                let bound_harness_kind = self
                    .coworker_engine_bindings
                    .iter()
                    .find(|b| b.agent_id == bot_id)
                    .and_then(|b| b.engine_account_id.as_deref())
                    .and_then(|aid| self.engine_accounts.iter().find(|a| a.id == aid))
                    .map(|acc| acc.kind);
                let cap_snap = crate::bot_skills::discover_bot_capabilities(
                    &dirs.workspace_dir,
                    bound_harness_kind,
                    cw.inherit_host_skills,
                );
                if let Some(cap_section) = crate::bot_skills::format_bot_capabilities_prompt_section(
                    &cap_snap,
                    &dirs.workspace_dir,
                ) {
                    parts.push(cap_section);
                }
            }
        }

        if parts.is_empty() {
            None
        } else {
            Some(parts.join("\n\n"))
        }
    }

    /// Updates an existing `BotHandoffEvent` by ID inside `conv_id` when a live Bot-to-Bot ACP
    /// delegation completes or fails.
    pub fn update_handoff_in_conversation(
        &mut self,
        conv_id: &str,
        handoff_id: &str,
        status: HandoffStatus,
        summary: Option<String>,
        transport_label: Option<String>,
        elapsed_ms: Option<u64>,
    ) -> bool {
        let Some(entries) = self.messages_by_conversation.get_mut(conv_id) else {
            return false;
        };
        for msg in entries.iter_mut().rev() {
            if let Some(ev) = msg.handoffs.iter_mut().find(|h| h.id == handoff_id) {
                ev.status = status;
                if let Some(text) = summary {
                    ev.summary = text;
                }
                if let Some(label) = transport_label {
                    ev.transport_label = Some(label);
                }
                if let Some(ms) = elapsed_ms {
                    ev.elapsed_ms = Some(ms);
                }
                return true;
            }
        }
        false
    }

    /// Processes `[SPAWN_BOT: ...]`, `[CREATE_GROUP: ...]`, `[ASK_BOT: ...]`, and `@BotName`
    /// directives emitted in a Bot response, returning both immediate handoff UI events (with
    /// `Running` status for admitted live Bot-to-Bot delegations and `PolicyRefused` for blocked
    /// cycles/hop limits) and the executable [`PlannedBotAcpDelegation`] queue.
    pub fn process_bot_response_directives_with_delegations(
        &mut self,
        caller_bot_id: &str,
        conversation_id: &str,
        response_text: &str,
        policy: &BotAcpDelegationPolicy,
    ) -> (Vec<BotHandoffEvent>, Vec<PlannedBotAcpDelegation>) {
        let mut events = Vec::new();
        let mut delegations = Vec::new();
        let mut auto_dispatched_sub_bot_ids: HashSet<String> = HashSet::new();

        for spawn_dir in parse_spawn_bot_directives(response_text) {
            let assigned_instructions = spawn_dir.instructions.trim().to_string();
            match self.spawn_bot_from_directive(caller_bot_id, conversation_id, spawn_dir) {
                Ok((sub_bot, _, handoff)) => {
                    if let Some(slot) = self.coworkers.iter_mut().find(|c| c.id == sub_bot.id) {
                        slot.status = "working".into();
                    }
                    let task_msg = if !assigned_instructions.is_empty() {
                        assigned_instructions
                    } else if let Some(prompt) = sub_bot
                        .system_prompt
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        prompt.to_string()
                    } else {
                        format!(
                            "Execute your assigned task as {} ({}).",
                            sub_bot.name, sub_bot.role
                        )
                    };
                    if auto_dispatched_sub_bot_ids.insert(sub_bot.id.clone()) {
                        delegations.push(PlannedBotAcpDelegation {
                            handoff_id: handoff.id.clone(),
                            from_bot_id: caller_bot_id.to_string(),
                            to_bot_id: sub_bot.id.clone(),
                            to_bot_name: sub_bot.name.clone(),
                            message: task_msg,
                            policy: policy.clone(),
                        });
                    }
                    events.push(handoff);
                }
                Err(_) => {
                    if let Some(last) = self
                        .messages_for(conversation_id)
                        .last()
                        .and_then(|m| m.handoffs.last())
                        .cloned()
                    {
                        events.push(last);
                    }
                }
            }
        }

        for group_dir in parse_create_group_directives(response_text) {
            match self.create_group_from_directive(caller_bot_id, conversation_id, group_dir) {
                Ok((_, handoff)) => events.push(handoff),
                Err(_) => {
                    if let Some(last) = self
                        .messages_for(conversation_id)
                        .last()
                        .and_then(|m| m.handoffs.last())
                        .cloned()
                    {
                        events.push(last);
                    }
                }
            }
        }

        if let Some(caller) = self.coworker_by_id(caller_bot_id).cloned() {
            let msg_count = self.messages_for(conversation_id).len() + 1;
            let id_prefix = format!(
                "handoff-{conversation_id}-{msg_count}-h{}",
                policy.current_hop
            );
            let directives = parse_ask_bot_directives(response_text, &self.coworkers, &caller.id);
            for (idx, directive) in directives.into_iter().enumerate() {
                let Some(target) = resolve_existing_bot(&self.coworkers, &directive.to).cloned()
                else {
                    continue;
                };
                // Avoid double-dispatching a Sub-Bot that was just spawned and auto-dispatched in this same turn.
                if auto_dispatched_sub_bot_ids.contains(&target.id) {
                    continue;
                }
                let handoff_id = format!("{id_prefix}-b2b-{}", idx + 1);
                let direct_conv_id = self
                    .conversations
                    .iter()
                    .find(|c| c.coworker_id == target.id && c.group_id.is_none())
                    .map(|c| c.id.clone());

                match policy.evaluate(&caller.id, &target.id, &target.name) {
                    BotAcpDelegationDecision::IgnoreSelf => {}
                    BotAcpDelegationDecision::RefuseCycle { reason }
                    | BotAcpDelegationDecision::RefuseHopLimit { reason } => {
                        events.push(BotHandoffEvent {
                            id: handoff_id,
                            from_bot_id: caller.id.clone(),
                            from_bot_name: caller.name.clone(),
                            to_bot_id: Some(target.id.clone()),
                            to_name: target.name.clone(),
                            kind: HandoffKind::PolicyRefused,
                            status: HandoffStatus::Refused,
                            summary: reason,
                            target_conversation_id: direct_conv_id,
                            target_group_id: None,
                            transport_label: Some("ACP · Guard".to_string()),
                            elapsed_ms: None,
                        });
                    }
                    BotAcpDelegationDecision::Allow { .. } => {
                        let is_cloud = self.coworker_runtime_mode(&target.id)
                            == SandboxRuntimeMode::EignaCloud;
                        let is_external_cli = self
                            .resolved_engine_account_for(&target.id)
                            .is_some_and(|acc| acc.kind.is_local_cli());
                        let uri = canonical_bot_uri(&target.id).canonical();
                        let transport_label = if is_cloud {
                            format!("ACP · Cloud microVM · {uri}")
                        } else if is_external_cli {
                            "ACP · stdio".to_string()
                        } else {
                            format!("ACP · {uri}")
                        };
                        let task_msg = if directive.message.trim().is_empty() {
                            format!("Delegated task to {}", target.name)
                        } else {
                            directive.message.clone()
                        };
                        let summary: String = task_msg.chars().take(120).collect();

                        events.push(BotHandoffEvent {
                            id: handoff_id.clone(),
                            from_bot_id: caller.id.clone(),
                            from_bot_name: caller.name.clone(),
                            to_bot_id: Some(target.id.clone()),
                            to_name: target.name.clone(),
                            kind: HandoffKind::BotToBot,
                            status: HandoffStatus::Running,
                            summary,
                            target_conversation_id: direct_conv_id,
                            target_group_id: None,
                            transport_label: Some(transport_label),
                            elapsed_ms: None,
                        });
                        delegations.push(PlannedBotAcpDelegation {
                            handoff_id,
                            from_bot_id: caller.id.clone(),
                            to_bot_id: target.id.clone(),
                            to_bot_name: target.name.clone(),
                            message: task_msg,
                            policy: policy.clone(),
                        });
                    }
                }
            }
        }

        (events, delegations)
    }

    /// Processes `[SPAWN_BOT: ...]`, `[CREATE_GROUP: ...]`, `[ASK_BOT: ...]`, and `@BotName`
    /// directives emitted in a Bot response, enforcing orchestrator-only spawning while allowing
    /// any Bot to create Groups or delegate to existing Bots.
    pub fn process_bot_response_directives(
        &mut self,
        caller_bot_id: &str,
        conversation_id: &str,
        response_text: &str,
    ) -> Vec<BotHandoffEvent> {
        let mut events = Vec::new();

        for spawn_dir in parse_spawn_bot_directives(response_text) {
            match self.spawn_bot_from_directive(caller_bot_id, conversation_id, spawn_dir) {
                Ok((_, _, handoff)) => events.push(handoff),
                Err(_) => {
                    if let Some(last) = self
                        .messages_for(conversation_id)
                        .last()
                        .and_then(|m| m.handoffs.last())
                        .cloned()
                    {
                        events.push(last);
                    }
                }
            }
        }

        for group_dir in parse_create_group_directives(response_text) {
            match self.create_group_from_directive(caller_bot_id, conversation_id, group_dir) {
                Ok((_, handoff)) => events.push(handoff),
                Err(_) => {
                    if let Some(last) = self
                        .messages_for(conversation_id)
                        .last()
                        .and_then(|m| m.handoffs.last())
                        .cloned()
                    {
                        events.push(last);
                    }
                }
            }
        }

        if let Some(caller) = self.coworker_by_id(caller_bot_id).cloned() {
            let id_prefix = format!(
                "handoff-{}-{}",
                conversation_id,
                self.messages_for(conversation_id).len() + 1
            );
            let mut b2b =
                build_bot_to_bot_handoffs(&caller, &self.coworkers, response_text, &id_prefix);
            for ev in &mut b2b {
                if let Some(ref target_id) = ev.to_bot_id {
                    ev.target_conversation_id = self
                        .conversations
                        .iter()
                        .find(|c| c.coworker_id == *target_id && c.group_id.is_none())
                        .map(|c| c.id.clone());
                }
            }
            events.extend(b2b);
        }

        events
    }

    /// Strict orchestrator-only Bot creation from a Bot-Spawns-Bot proposal card.
    pub fn create_bot_from_spawn_proposal_for_caller(
        &mut self,
        caller_bot_id: &str,
        proposal_id: &str,
    ) -> Result<
        (
            CoWorker,
            Option<SpecialistModelCreationRequest>,
            BotHandoffEvent,
        ),
        BotActionRefusal,
    > {
        let idx = self
            .spawn_proposals
            .iter()
            .position(|p| p.id == proposal_id)
            .ok_or_else(|| BotActionRefusal::InvalidGroupRequest {
                reason: format!("Spawn proposal '{proposal_id}' not found."),
            })?;
        let proposal = self.spawn_proposals[idx].clone();
        let caller = match verify_orchestrator_caller(&self.coworkers, caller_bot_id) {
            Ok(c) => c.clone(),
            Err(refusal) => {
                self.record_policy_refusal_handoff(
                    caller_bot_id,
                    &proposal.conversation_id,
                    &proposal.proposed_name,
                    &refusal,
                );
                return Err(refusal);
            }
        };

        let decision = proposal.effective_decision().clone();
        let new_id = self.next_spawned_bot_id();

        let eigna_acc_id = self
            .engine_accounts
            .iter()
            .find(|a| a.id == EIGNA_ACCOUNT_ENGINE_ID || a.kind == EngineKind::Eigna)
            .map(|a| a.id.clone());

        let (bound_acc_id, bound_model_id, specialist_req, note) = match decision {
            SpawnDecision::ReuseExistingModel {
                model_id,
                model_name,
                ..
            } => (
                eigna_acc_id,
                Some(model_id),
                None,
                format!(
                    "Spawned {} reusing {model_name} ($0 extra training).",
                    proposal.proposed_name
                ),
            ),
            SpawnDecision::CreateNewSpecialistModel {
                suggested_kind,
                suggested_name,
                modality,
                training_method,
                ..
            } => {
                let org_slug = self.eigna_account.as_ref().map(|a| {
                    if !a.org_slug.trim().is_empty() {
                        a.org_slug.as_str()
                    } else {
                        a.org_id.as_str()
                    }
                });
                let queued_model = build_queued_specialist_model_item(
                    &suggested_kind,
                    &suggested_name,
                    org_slug,
                    "warming",
                );
                let queued_id = queued_model.id.clone();
                if !self.models.iter().any(|m| m.id == queued_id) {
                    self.models.push(queued_model);
                }
                let org_id = self
                    .eigna_account
                    .as_ref()
                    .map(|a| a.org_id.clone())
                    .unwrap_or_else(|| "local-workspace".into());
                let req = SpecialistModelCreationRequest {
                    request_id: format!("req-{}", proposal.id),
                    bot_name: proposal.proposed_name.clone(),
                    suggested_kind: suggested_kind.clone(),
                    suggested_name: suggested_name.clone(),
                    modality,
                    training_method: if training_method.trim().is_empty() {
                        TRAINING_METHOD_OWN_WEIGHTS.to_string()
                    } else {
                        training_method
                    },
                    org_id,
                };
                (
                    eigna_acc_id,
                    Some(queued_id),
                    Some(req),
                    format!(
                        "Created {} and queued own-weight specialist model {suggested_name}.",
                        proposal.proposed_name
                    ),
                )
            }
            SpawnDecision::UseHarnessModel {
                engine_account_id,
                engine_label,
                model_id,
                model_label,
                auto_connect_kind,
                ..
            } => {
                let clean_model = (!model_id.trim().is_empty()).then(|| model_id.clone());
                let resolved_acc_id = if let Some(acc_id) = engine_account_id {
                    Some(acc_id)
                } else if let Some(connect_kind) = auto_connect_kind {
                    let acc = self.ensure_local_engine_account(connect_kind, clean_model.clone());
                    Some(acc.id)
                } else {
                    None
                };
                let label_tail = if model_label.trim().is_empty()
                    || engine_label.contains(model_label.as_str())
                {
                    engine_label
                } else {
                    format!("{engine_label} · {model_label}")
                };
                (
                    resolved_acc_id,
                    clean_model,
                    None,
                    format!("Spawned {} using {label_tail}.", proposal.proposed_name),
                )
            }
        };

        let coworker = CoWorker {
            id: new_id.clone(),
            name: proposal.proposed_name.clone(),
            role: proposal.proposed_role.clone(),
            status: "idle".into(),
            responsibilities: vec![proposal.proposed_instructions.clone()],
            ownerless: false,
            outfit_id: Some(proposal.outfit_id.clone()),
            custom_avatar_b64: None,
            system_prompt: Some(proposal.proposed_instructions.clone()),
            model_id: bound_model_id.clone(),
            harness_id: bound_acc_id.clone(),
            reasoning_effort: ReasoningEffort::default(),
            speed_tier: SpeedTier::default(),
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: Some(self.current_device.device_id.clone()),
            is_orchestrator: false,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        };
        self.coworkers.push(coworker.clone());
        self.orchestrator_session_active = false;
        self.refresh_local_device_hosted_bots();
        self.set_coworker_engine(&new_id, bound_acc_id, bound_model_id);

        let new_conv_id = self.next_conversation_id();
        self.conversations.insert(
            0,
            ConversationSummary {
                id: new_conv_id.clone(),
                title: coworker.name.clone(),
                coworker_id: new_id.clone(),
                preview: "Ready when you are.".into(),
                updated_at: "Now".into(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
                group_id: None,
            },
        );
        self.messages_by_conversation
            .insert(new_conv_id.clone(), Vec::new());

        let handoff = BotHandoffEvent {
            id: format!("handoff-spawn-{new_id}"),
            from_bot_id: caller.id,
            from_bot_name: caller.name,
            to_bot_id: Some(new_id),
            to_name: coworker.name.clone(),
            kind: HandoffKind::BotSpawned,
            status: HandoffStatus::Completed,
            summary: note.clone(),
            target_conversation_id: Some(new_conv_id),
            target_group_id: None,
            transport_label: None,
            elapsed_ms: None,
        };
        self.attach_handoff_to_conversation(&proposal.conversation_id, handoff.clone());

        if let Some(p) = self.spawn_proposals.get_mut(idx) {
            p.status = SpawnProposalStatus::Created;
            p.creation_note = Some(note.clone());
        }
        self.status_banner = Some(note);
        Ok((coworker, specialist_req, handoff))
    }

    /// Creates a real Bot from a Bot-Spawns-Bot proposal, enforcing orchestrator-only governance
    /// against the proposal's caller Bot (or the proposal conversation's Bot).
    pub fn create_bot_from_spawn_proposal(
        &mut self,
        proposal_id: &str,
    ) -> Option<(CoWorker, Option<SpecialistModelCreationRequest>)> {
        let proposal = self.spawn_proposals.iter().find(|p| p.id == proposal_id)?;
        let caller_bot_id = if !proposal.caller_bot_id.trim().is_empty() {
            proposal.caller_bot_id.clone()
        } else {
            self.conversation_by_id(&proposal.conversation_id)
                .map(|c| c.coworker_id.clone())
                .unwrap_or_else(|| self.selected_coworker_id.clone())
        };
        self.create_bot_from_spawn_proposal_for_caller(&caller_bot_id, proposal_id)
            .ok()
            .map(|(cw, req, _)| (cw, req))
    }

    pub fn observation_for_message(
        &self,
        conv_id: &str,
        msg_id: &str,
    ) -> Option<&LearningObservation> {
        let composite = format!("{conv_id}:{msg_id}");
        self.learning_observations.iter().find(|o| {
            o.message_id.as_deref() == Some(composite.as_str())
                || o.message_id.as_deref() == Some(msg_id)
        })
    }

    pub fn record_learning_observation(&mut self, obs: LearningObservation) {
        self.learning_observations.push(obs);
    }

    pub fn mark_observation_feedback(
        &mut self,
        obs_or_msg_id: &str,
        accepted: bool,
        skipped: bool,
    ) -> Option<LearningObservation> {
        set_observation_feedback(
            &mut self.learning_observations,
            obs_or_msg_id,
            accepted,
            skipped,
        )
    }

    pub fn apply_bucket_sync_ids(&mut self, synced_ids: &[String]) {
        for obs in &mut self.learning_observations {
            if synced_ids.iter().any(|id| id == &obs.id) {
                obs.synced = true;
            }
        }
    }

    pub fn clear_learning_observations(&mut self) {
        self.learning_observations.clear();
    }

    /// Number of currently online workspace devices (always at least 1 for this computer).
    pub fn online_device_count(&self) -> usize {
        self.workspace_devices
            .iter()
            .filter(|d| d.online || d.is_current_device)
            .count()
            .max(1)
    }

    /// Live status label for the Devices quick row in the bottom User mini-dropdown.
    pub fn user_menu_devices_label(&self) -> String {
        format!("Devices · {} online", self.online_device_count())
    }

    /// Resolves which Device (or Cloud VM) hosts `coworker_id` (always via its root VM owner Bot).
    pub fn bot_device_placement(&self, coworker_id: &str) -> BotDevicePlacement {
        let owner_id = self.vm_owner_bot_id(coworker_id);
        if let Some(cw) = self.coworker_by_id(&owner_id) {
            resolve_bot_host_device(cw, &self.current_device, &self.workspace_devices)
        } else {
            BotDevicePlacement {
                label: self.current_device.effective_name(),
                device_id: Some(self.current_device.device_id.clone()),
                online: true,
                is_cloud_vm: false,
                is_current_device: true,
                transport: crate::devices::DeviceTransport::Local,
            }
        }
    }

    /// Returns a human-friendly name for an Eigna model ID from the synced catalog.
    pub fn model_display_name(&self, model_id: &str) -> String {
        self.models
            .iter()
            .find(|m| m.id == model_id)
            .map(|m| m.name.trim())
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| model_id.to_string())
    }

    /// Returns `true` when `model_id` is reported `ready` (not warming/asleep) in the synced catalog.
    pub fn is_model_ready_in_catalog(&self, model_id: &str) -> bool {
        let Some(model) = self.models.iter().find(|m| m.id == model_id) else {
            return false;
        };
        let status = model.status.trim().to_ascii_lowercase();
        let serving = model
            .serving_state
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let readiness = model
            .readiness
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        status == "ready"
            && !matches!(serving.as_str(), "warming" | "asleep" | "starting" | "busy")
            && !matches!(readiness.as_str(), "warming" | "not_ready")
    }

    /// Lists all local top-level Bots hosted on `device_id` (Bots with `host_device_id: None`
    /// belong to `current_device`; Sub-Bots share their parent Bot's VM and are excluded).
    pub fn bots_hosted_on_device(&self, device_id: &str) -> Vec<&CoWorker> {
        let is_local = device_id == self.current_device.device_id;
        self.coworkers
            .iter()
            .filter(|cw| {
                if cw.is_sub_bot() || cw.runtime_mode != SandboxRuntimeMode::LocalFree {
                    return false;
                }
                match cw
                    .host_device_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    Some(pinned) => pinned == device_id,
                    None => is_local,
                }
            })
            .collect()
    }

    /// Recomputes `hosted_bot_ids` for `current_device` and synchronizes it into `workspace_devices`.
    pub fn refresh_local_device_hosted_bots(&mut self) {
        let local_id = self.current_device.device_id.clone();
        let hosted: Vec<String> = self
            .bots_hosted_on_device(&local_id)
            .into_iter()
            .map(|c| c.id.clone())
            .collect();
        self.current_device.hosted_bot_ids = hosted;
        self.current_device.online = true;
        self.current_device.is_current_device = true;
        let peers: Vec<WorkspaceDevice> = self
            .workspace_devices
            .iter()
            .filter(|d| !d.is_current_device && d.device_id != local_id)
            .cloned()
            .collect();
        self.workspace_devices = merge_workspace_devices(&self.current_device, peers);
    }

    /// Replaces `current_device` with the runtime-detected local device identity and re-merges peers.
    pub fn set_current_device(&mut self, mut device: WorkspaceDevice) {
        device.is_current_device = true;
        device.online = true;
        let old_id = self.current_device.device_id.clone();
        let new_id = device.device_id.clone();
        for cw in &mut self.coworkers {
            if cw.host_device_id.as_deref() == Some(old_id.as_str()) {
                cw.host_device_id = Some(new_id.clone());
            }
        }
        self.current_device = device;
        self.refresh_local_device_hosted_bots();
    }

    /// Merges devices returned by `GET /v1/devices` with the current local machine.
    pub fn merge_synced_devices(&mut self, remote_devices: Vec<WorkspaceDevice>) {
        self.refresh_local_device_hosted_bots();
        self.workspace_devices = merge_workspace_devices(&self.current_device, remote_devices);
    }

    /// Assigns `coworker_id` to run on `device_id` (`None` or current device ID = this computer).
    pub fn set_coworker_host_device(
        &mut self,
        coworker_id: &str,
        device_id: Option<String>,
    ) -> Result<String, String> {
        let normalized = device_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let target_label = match normalized.as_deref() {
            None => self.current_device.effective_name(),
            Some(id) if id == self.current_device.device_id => self.current_device.effective_name(),
            Some(id) => self
                .workspace_devices
                .iter()
                .find(|d| d.device_id == id)
                .map(WorkspaceDevice::effective_name)
                .ok_or_else(|| "Selected device was not found in this workspace.".to_string())?,
        };
        let owner_id = self.vm_owner_bot_id(coworker_id);
        let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == owner_id) else {
            return Err("Bot not found.".to_string());
        };
        cw.runtime_mode = SandboxRuntimeMode::LocalFree;
        cw.cloud_vm_state = CloudVmPowerState::LocalOnly;
        cw.host_device_id = normalized.or_else(|| Some(self.current_device.device_id.clone()));
        self.normalize_vm_topology();
        Ok(target_label)
    }
}

const LEGACY_STARTER_BOT_IDS: &[&str] = &["cw-markets", "cw-coding", "cw-research"];

fn conversation_has_user_messages(
    conv_id: &str,
    messages_by_conversation: &HashMap<String, Vec<ChatMessage>>,
) -> bool {
    messages_by_conversation.get(conv_id).is_some_and(|msgs| {
        msgs.iter()
            .any(|m| m.role == "user" && !m.content.trim().is_empty())
    })
}

fn bot_has_user_messages(
    bot_id: &str,
    conversations: &[ConversationSummary],
    messages_by_conversation: &HashMap<String, Vec<ChatMessage>>,
) -> bool {
    conversations.iter().any(|conv| {
        conv.coworker_id == bot_id
            && conversation_has_user_messages(&conv.id, messages_by_conversation)
    })
}

fn prune_untouched_legacy_starter_bots(
    coworkers: &mut Vec<CoWorker>,
    conversations: &[ConversationSummary],
    messages_by_conversation: &HashMap<String, Vec<ChatMessage>>,
) -> HashSet<String> {
    let mut pruned = HashSet::new();
    coworkers.retain(|cw| {
        let is_legacy_starter = LEGACY_STARTER_BOT_IDS.contains(&cw.id.as_str());
        if is_legacy_starter
            && !bot_has_user_messages(&cw.id, conversations, messages_by_conversation)
        {
            pruned.insert(cw.id.clone());
            false
        } else {
            true
        }
    });
    pruned
}

fn refresh_legacy_builtin_coworker_copy(coworkers: &mut [CoWorker]) {
    let defaults = default_coworkers();
    for cw in coworkers {
        if let Some(fresh) = defaults.iter().find(|d| d.id == cw.id) {
            if cw.id == ORCHESTRATOR_BOT_ID || cw.is_orchestrator {
                cw.is_orchestrator = true;
                cw.pinned = true;
                if cw.name.trim().is_empty()
                    || cw.name.eq_ignore_ascii_case("General Assistant")
                    || cw.name.eq_ignore_ascii_case("Eigna")
                {
                    cw.name = ORCHESTRATOR_BOT_NAME.into();
                }
                if cw.role.eq_ignore_ascii_case("Everyday work") || cw.role.trim().is_empty() {
                    cw.role = fresh.role.clone();
                }
                if cw.system_prompt.as_deref().is_some_and(|p| {
                    p.starts_with("You are General Assistant")
                        || p.starts_with("You are Eigna,")
                        || p.to_ascii_lowercase().contains(concat!("co", "worker"))
                }) {
                    cw.system_prompt = fresh.system_prompt.clone();
                }
            }
            let is_legacy_summary = cw.responsibilities.first().is_some_and(|s| {
                matches!(
                    s.as_str(),
                    "Helps with writing, synthesis, planning, and everyday decisions."
                        | "Writing, planning, and daily tasks."
                )
            });
            if is_legacy_summary {
                cw.responsibilities = fresh.responsibilities.clone();
            }
            continue;
        }

        // Migrate preserved legacy starter Bots (kept because they have real user messages).
        if cw.id == "cw-coding" {
            if cw.name.eq_ignore_ascii_case(concat!("Coding Co", "Worker")) {
                cw.name = "Coding Bot".into();
            }
            if cw
                .system_prompt
                .as_deref()
                .is_some_and(|p| p.to_ascii_lowercase().contains(concat!("co", "worker")))
            {
                cw.system_prompt = Some(
                    "You are Coding Bot, a senior software engineer. Keep answers direct, accurate, and actionable.".into(),
                );
            }
            if cw.responsibilities.first().is_some_and(|s| {
                s == "Reviews code, debugs issues, and writes clean, well-tested patches."
            }) {
                cw.responsibilities = vec!["Writes, reviews, and fixes code.".into()];
            }
        } else if cw.id == "cw-research"
            && cw
                .system_prompt
                .as_deref()
                .is_some_and(|p| p.to_ascii_lowercase().contains(concat!("co", "worker")))
        {
            cw.system_prompt = Some(
                "You are Research Scout, a clear analyst who structures findings and notes uncertainty.".into(),
            );
        }
    }
}

fn default_coworkers() -> Vec<CoWorker> {
    vec![CoWorker {
        id: ORCHESTRATOR_BOT_ID.into(),
        name: ORCHESTRATOR_BOT_NAME.into(),
        role: "Default orchestrator · runs tasks, spawns specialist Bots and Groups".into(),
        status: "idle".into(),
        responsibilities: vec!["Runs tasks, spawns specialist Bots and Groups.".into()],
        ownerless: false,
        outfit_id: Some("b01".into()),
        custom_avatar_b64: None,
        system_prompt: Some(
            "You are Orchestrator Bot, the default orchestrator Bot. Run tasks directly, or spawn specialist Bots (backed by Eigna own-weight models or connected local harnesses behind the Eigna Privacy Firewall) and Groups when helpful.".into(),
        ),
        model_id: None,
        harness_id: None,
        reasoning_effort: ReasoningEffort::default(),
        speed_tier: SpeedTier::default(),
        runtime_mode: SandboxRuntimeMode::LocalFree,
        cloud_vm_state: CloudVmPowerState::LocalOnly,
        host_device_id: None,
        is_orchestrator: true,
        pinned: true,
        voice_id: None,
        inherit_host_skills: true,
        auto_approve_permissions: true,
        parent_bot_id: None,
    }]
}

fn default_plugin_catalog() -> PluginDirectoryState {
    builtin_plugin_catalog()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::AuthMode;

    #[test]
    fn clean_bootstrap_has_zero_mock_company_or_order_data() {
        let state = AppState::bootstrap();
        assert_ne!(state.company, "Local Demo Co");
        assert!(state.active_messages().is_empty());
        assert!(state.approvals.is_empty());
        assert!(state.routines.is_empty());
        assert!(state.engine_accounts.is_empty());
        assert!(state.detected_local_engines.is_empty());
        assert!(state.local_sessions.is_empty());
        assert_eq!(state.coworkers.len(), 1);
        assert_eq!(state.coworkers[0].id, ORCHESTRATOR_BOT_ID);
        assert_eq!(state.coworkers[0].name, ORCHESTRATOR_BOT_NAME);
        assert!(state.coworkers[0].is_orchestrator);
        assert!(state.coworkers[0].pinned);
        assert_eq!(state.coworkers[0].outfit_id.as_deref(), Some("b01"));
        assert!(!state.coworkers.iter().any(|c| c.id == "cw-coding"));
        assert!(!state.coworkers.iter().any(|c| c.id == "cw-research"));
        assert!(!state.coworkers.iter().any(|c| c.id == "cw-markets"));
        assert!(!state.learn_from_external_harnesses);
        assert!(state.auto_router_enabled);
        assert!(!state.eigna_only_mode);
        assert_eq!(state.markets_mcp_url, DEFAULT_MARKETS_MCP_URL);
        assert!(!state.markets_mcp_url_customized);
    }

    #[test]
    fn migrates_untouched_legacy_localhost_markets_url_and_preserves_custom_override() {
        let mut legacy_state = AppState::bootstrap();
        let mut persisted = legacy_state.to_persisted();
        persisted.markets_mcp_url = crate::mcp_client::LEGACY_LOCAL_MARKETS_MCP_URL.into();
        persisted.markets_mcp_url_customized = false;
        legacy_state.apply_persisted(persisted);
        assert_eq!(
            legacy_state.markets_mcp_url,
            crate::mcp_client::DEFAULT_MARKETS_MCP_URL
        );
        assert!(!legacy_state.markets_mcp_url_customized);

        let mut custom_state = AppState::bootstrap();
        let mut custom_persisted = custom_state.to_persisted();
        custom_persisted.markets_mcp_url = crate::mcp_client::LEGACY_LOCAL_MARKETS_MCP_URL.into();
        custom_persisted.markets_mcp_url_customized = true;
        custom_state.apply_persisted(custom_persisted);
        assert_eq!(
            custom_state.markets_mcp_url,
            crate::mcp_client::LEGACY_LOCAL_MARKETS_MCP_URL
        );
        assert!(custom_state.markets_mcp_url_customized);

        let mut custom_remote_state = AppState::bootstrap();
        let mut custom_remote_persisted = custom_remote_state.to_persisted();
        custom_remote_persisted.markets_mcp_url = "https://custom.markets.example/mcp".into();
        custom_remote_persisted.markets_mcp_url_customized = false;
        custom_remote_state.apply_persisted(custom_remote_persisted);
        assert_eq!(
            custom_remote_state.markets_mcp_url,
            "https://custom.markets.example/mcp"
        );
        assert!(custom_remote_state.markets_mcp_url_customized);
    }

    #[test]
    fn supports_immediate_thinking_carried_turn_stop_and_mid_chat_model_switch() {
        let mut state = AppState::bootstrap();
        state.begin_user_turn("conv-1", "Summarize today's notes", 1_000);
        assert!(state.thinking);

        state.select_model(Some("mod-business".into()));
        assert_eq!(state.selected_model_id.as_deref(), Some("mod-business"));

        state.set_carried_work(vec![ChannelWork {
            kind: "turn".into(),
            run_id: Some("run-9".into()),
            agent_id: Some("cw-general".into()),
            label: Some("Working".into()),
        }]);
        assert!(state.thinking);

        state.mark_turn_stopped();
        assert!(!state.thinking);
        assert!(state.carried_work.is_empty());

        state.ack_turn_started("conv-1");
        state.kept_first_messages.forget_sending_here();
        assert_eq!(
            state.kept_first_messages.put_back("conv-1", false, 2_000),
            None
        );
    }

    #[test]
    fn set_coworker_engine_auto_learning_and_helpful_update_state() {
        let mut state = AppState::bootstrap();
        assert_eq!(state.active_engine_label("cw-general"), "Choose harness");
        assert!(!Route::NAV.contains(&Route::Engines));
        state.open_harnesses_settings();
        assert_eq!(state.route, Route::Settings);
        assert_eq!(state.settings_tab, SettingsTab::General);

        state.upsert_engine_account(EngineAccount {
            id: "eng-openai".into(),
            kind: EngineKind::OpenAi,
            label: "OpenAI".into(),
            auth_mode: Some(AuthMode::ApiKey),
            endpoint: Some("https://api.openai.com/v1".into()),
            model_id: Some("gpt-4o-mini".into()),
            discovered_models: vec!["gpt-4o-mini".into(), "gpt-4.1".into()],
            has_secret: true,
            created_at: "Now".into(),
            updated_at: "Now".into(),
        });

        state.set_coworker_engine("cw-general", Some("eng-openai".into()), None);
        assert_eq!(
            state.active_engine_label("cw-general"),
            "OpenAI (gpt-4o-mini)"
        );

        assert!(state.toggle_helpful_message("m-2"));
        assert!(state.helpful_message_ids.contains("m-2"));
        assert!(!state.toggle_helpful_message("m-2"));

        let item = state.add_to_auto_learning("cw-general", "Q?".into(), "A!".into());
        assert_eq!(state.auto_learning_items.len(), 1);
        assert!(state.remove_auto_learning_item(&item.id));
        assert!(state.auto_learning_items.is_empty());
    }

    #[test]
    fn bootstrap_initializes_unchecked_macos_permissions_snapshot() {
        let state = AppState::bootstrap();
        assert_eq!(state.permissions.items.len(), 5);
        assert_eq!(state.permissions.required_total_count(), 2);
        assert_eq!(state.permissions.required_granted_count(), 0);
        assert!(!state.permissions.all_required_granted());
    }

    #[test]
    fn sidebar_has_only_models_and_bot_panel_hosts_routines_and_settings_exposes_unified_tabs() {
        let nav_labels: Vec<&str> = Route::NAV.into_iter().map(Route::label).collect();
        assert_eq!(nav_labels, vec!["Models"]);
        assert!(!Route::NAV.contains(&Route::Routines));
        assert!(!Route::NAV.contains(&Route::CoWorkers));
        assert!(!Route::NAV.contains(&Route::Computer));
        assert!(!Route::NAV.contains(&Route::Plugins));
        assert!(!Route::NAV.contains(&Route::Imports));
        assert!(!Route::NAV.contains(&Route::Forge));

        let panel_labels: Vec<&str> = BotPanelTab::ALL
            .into_iter()
            .map(BotPanelTab::label)
            .collect();
        assert_eq!(
            panel_labels,
            vec!["Screen", "Canvas", "Terminal", "Files", "Sub-Bots", "Vault", "Routines", "Chats"]
        );
        let group_panel_labels: Vec<&str> = BotPanelTab::GROUP_TABS
            .into_iter()
            .map(BotPanelTab::label)
            .collect();
        assert_eq!(group_panel_labels, vec!["Routines", "Chats"]);

        let settings_labels: Vec<&str> = SettingsTab::ALL
            .into_iter()
            .map(SettingsTab::label)
            .collect();
        assert_eq!(
            settings_labels,
            vec![
                "General",
                "Devices",
                "Plugins",
                "Vault",
                "Theming",
                "Voices",
                "Shared VM",
                "Imports"
            ]
        );
        assert!(
            !settings_labels
                .iter()
                .any(|l| l.eq_ignore_ascii_case("transcribe")),
            "Settings must not expose a free local Transcribe tab"
        );

        let mut state = AppState::bootstrap();
        state.open_settings(SettingsTab::Devices);
        assert_eq!(state.route, Route::Settings);
        assert_eq!(state.settings_tab, SettingsTab::Devices);

        state.open_settings(SettingsTab::Imports);
        assert_eq!(state.route, Route::Settings);
        assert_eq!(state.settings_tab, SettingsTab::Imports);

        state.open_settings(SettingsTab::SharedVm);
        assert_eq!(state.route, Route::Settings);
        assert_eq!(state.settings_tab, SettingsTab::SharedVm);

        state.open_settings(SettingsTab::Plugins);
        assert_eq!(state.route, Route::Settings);
        assert_eq!(state.settings_tab, SettingsTab::Plugins);
    }

    #[test]
    fn sidebar_profile_lines_never_duplicate_email_when_display_name_matches_or_is_empty() {
        let no_name = EignaAccount {
            user_id: "usr-1".into(),
            email: "alex@acme.example".into(),
            name: None,
            role: "admin".into(),
            org_id: "org-1".into(),
            org_slug: "game-company".into(),
            org_name: "Game company".into(),
            org_logo_url: None,
            company_id: None,
            approved: true,
            memberships: Vec::new(),
        };
        assert_eq!(
            sidebar_profile_lines(Some(&no_name), "alex@acme.example", "Game company"),
            ("alex@acme.example".to_string(), None)
        );

        let email_as_name = EignaAccount {
            name: Some("alex@acme.example".into()),
            ..no_name.clone()
        };
        assert_eq!(
            sidebar_profile_lines(Some(&email_as_name), "alex@acme.example", "Game company"),
            ("alex@acme.example".to_string(), None)
        );

        let real_name = EignaAccount {
            name: Some("Alex Lane".into()),
            ..no_name
        };
        assert_eq!(
            sidebar_profile_lines(Some(&real_name), "Alex Lane", "Game company"),
            (
                "Alex Lane".to_string(),
                Some("alex@acme.example".to_string())
            )
        );
    }

    #[test]
    fn computes_initials_for_user_names() {
        assert_eq!(initials_for_name("Ada Lovelace"), "AL");
        assert_eq!(initials_for_name("alex"), "AL");
        assert_eq!(initials_for_name("Ada"), "AD");
        assert_eq!(initials_for_name(""), "U");
    }

    #[test]
    fn eigna_sign_in_and_sign_out_update_profile_models_and_auto_connected_engine() {
        let mut state = AppState::bootstrap();
        assert!(!state.eigna_only_mode);
        assert!(state.eigna_account.is_none());
        assert!(!state.is_hq_approved());
        assert!(!Route::NAV.contains(&Route::Approvals));
        assert!(!Route::NAV.contains(&Route::Computer));
        assert!(SettingsTab::ALL.contains(&SettingsTab::SharedVm));

        let account = EignaAccount {
            user_id: "usr-1".into(),
            email: "founder@eigna.ai".into(),
            name: Some("Alex".into()),
            role: "admin".into(),
            org_id: "org-eigna".into(),
            org_slug: "eigna-labs".into(),
            org_name: "Eigna Labs".into(),
            org_logo_url: None,
            company_id: Some("11111111-2222-3333-4444-555555555555".into()),
            approved: true,
            memberships: Vec::new(),
        };
        let models = vec![ModelItem {
            id: "mod-coding-v1".into(),
            name: "Eigna Labs's AI · Coding · v1".into(),
            kind: "coding".into(),
            status: "ready".into(),
            version: "v1".into(),
            auto_learning_units: 0,
            auto_learning_target: 100,
            tier: crate::api::EignaModelTier::Company,
            business: Some("coding".into()),
            variant: None,
            pack_kind: None,
            readiness: Some("ready".into()),
            missing: Vec::new(),
            serving_state: None,
            protocol_uri: Some("eigna://org/eigna-labs/model/mod-coding-v1".into()),
            capabilities: None,
            hardware: None,
            base_models: Vec::new(),
        }];

        state.apply_eigna_sign_in(account.clone(), models);
        assert!(state.is_hq_approved());
        assert_eq!(state.eigna_account, Some(account));
        assert_eq!(state.user_name, "Alex");
        assert_eq!(state.company, "Eigna Labs");
        assert!(!state.onboarding_completed);
        assert!(state.should_show_onboarding_modal());
        assert!(!state.should_show_whats_new_modal());
        state.complete_onboarding();
        assert!(state.onboarding_completed);
        assert_eq!(state.models.len(), 1);
        assert_eq!(state.selected_model_id.as_deref(), Some("mod-coding-v1"));
        assert!(state
            .engine_accounts
            .iter()
            .any(|a| a.id == EIGNA_ACCOUNT_ENGINE_ID && a.kind == EngineKind::Eigna));

        state.clear_eigna_sign_in(false);
        assert!(!state.is_hq_approved());
        assert_eq!(state.route, Route::Onboarding);
        assert!(state.eigna_account.is_none());
        assert!(state.models.is_empty());
        assert!(state.selected_model_id.is_none());
        assert!(!state
            .engine_accounts
            .iter()
            .any(|a| a.id == EIGNA_ACCOUNT_ENGINE_ID));
    }

    #[test]
    fn conversation_unread_and_inline_approvals_track_per_thread() {
        let mut state = AppState::bootstrap();
        let conv2 = state.create_conversation("cw-markets", Some("BTC Risk".into()));
        assert!(!state.conversations[0].has_unread);

        state.mark_conversation_unread(&conv2);
        assert!(
            state
                .conversations
                .iter()
                .find(|c| c.id == conv2)
                .unwrap()
                .has_unread
        );

        state.approvals.push(ApprovalItem {
            id: "apr-inline-1".into(),
            coworker_id: "cw-markets".into(),
            conversation_id: Some(conv2.clone()),
            title: "Buy BTC-USD".into(),
            detail: "Size: $5,000".into(),
            status: "pending".into(),
        });
        assert_eq!(state.pending_approval_count_for_conversation(&conv2), 1);
        assert_eq!(state.pending_approval_count_for_conversation("conv-1"), 0);

        state.clear_conversation_unread(&conv2);
        assert!(
            !state
                .conversations
                .iter()
                .find(|c| c.id == conv2)
                .unwrap()
                .has_unread
        );
    }

    #[test]
    fn eigna_only_mode_defaults_to_false_on_fresh_bootstrap_and_persisted_upgrade() {
        let fresh = AppState::bootstrap();
        assert!(!fresh.eigna_only_mode);

        // Minimal v0.2 persisted JSON omitting eignaOnlyMode must deserialize with eigna_only_mode = false.
        let minimal_json = r#"{
            "userName": "Alex",
            "company": "Alex's Workspace",
            "themeMode": "light",
            "coworkers": [],
            "conversations": [],
            "engineAccounts": [],
            "coworkerEngineBindings": [],
            "routines": [],
            "selectedCoworkerId": "cw-general",
            "selectedConversationId": "conv-1"
        }"#;
        let persisted: PersistedAppState = serde_json::from_str(minimal_json).unwrap();
        assert!(!persisted.eigna_only_mode);
        assert!(persisted.auto_router_enabled);
        assert!(persisted.eigna_account.is_none());
        assert!(!persisted.onboarding_completed);
    }

    #[test]
    fn per_coworker_model_and_reasoning_effort_persist_independently() {
        let mut state = AppState::bootstrap();
        state.models.push(ModelItem {
            id: DEFAULT_EIGNA_MODEL_ID.into(),
            name: "Eigna Base".into(),
            kind: "base".into(),
            status: "ready".into(),
            version: "v1".into(),
            auto_learning_units: 0,
            auto_learning_target: 100,
            tier: crate::api::EignaModelTier::Base,
            business: None,
            variant: Some("shared-base".into()),
            pack_kind: None,
            readiness: Some("ready".into()),
            missing: Vec::new(),
            serving_state: Some("ready".into()),
            protocol_uri: Some("eigna://base/eigna-base".into()),
            capabilities: None,
            hardware: None,
            base_models: Vec::new(),
        });
        state.models.push(ModelItem {
            id: "mod-game-co".into(),
            name: "Game company's AI".into(),
            kind: "coding".into(),
            status: "ready".into(),
            version: "v1".into(),
            auto_learning_units: 0,
            auto_learning_target: 100,
            tier: crate::api::EignaModelTier::Company,
            business: Some("coding".into()),
            variant: None,
            pack_kind: None,
            readiness: Some("ready".into()),
            missing: Vec::new(),
            serving_state: Some("ready".into()),
            protocol_uri: Some("eigna://org/game-co/model/mod-game-co".into()),
            capabilities: None,
            hardware: None,
            base_models: Vec::new(),
        });

        assert_eq!(
            state.coworker_reasoning_effort("cw-general"),
            ReasoningEffort::Medium
        );
        assert_eq!(
            state.coworker_picker_model_label("cw-general"),
            "Eigna Base"
        );

        // Configure Coding Bot independently with Game company's AI + High effort.
        state.set_coworker_engine("cw-coding", None, Some("mod-game-co".into()));
        state.set_coworker_reasoning_effort("cw-coding", ReasoningEffort::High);
        // Legacy None ("Off") clamps immediately to Low while leaving Coding Bot untouched.
        state.set_coworker_reasoning_effort("cw-general", ReasoningEffort::None);

        assert_eq!(
            state.coworker_picker_model_label("cw-coding"),
            "Game company's AI"
        );
        assert_eq!(
            state.coworker_reasoning_effort("cw-coding"),
            ReasoningEffort::High
        );
        assert_eq!(
            state.coworker_picker_model_label("cw-general"),
            "Eigna Base"
        );
        assert_eq!(
            state.coworker_reasoning_effort("cw-general"),
            ReasoningEffort::Low
        );

        // Re-switching model preserves the Bot's reasoning effort.
        state.set_coworker_engine("cw-coding", None, Some(DEFAULT_EIGNA_MODEL_ID.into()));
        assert_eq!(
            state.coworker_reasoning_effort("cw-coding"),
            ReasoningEffort::High
        );

        // Round-trip via PersistedAppState keeps both Bots' choices intact.
        let persisted = state.to_persisted();
        let mut reloaded = AppState::bootstrap();
        reloaded.apply_persisted(persisted);
        assert_eq!(
            reloaded.coworker_reasoning_effort("cw-coding"),
            ReasoningEffort::High
        );
        assert_eq!(
            reloaded.coworker_reasoning_effort("cw-general"),
            ReasoningEffort::Low
        );
        assert_eq!(
            reloaded.coworker_selected_model_id("cw-coding"),
            Some(DEFAULT_EIGNA_MODEL_ID)
        );
    }

    #[test]
    fn reasoning_effort_animation_state_tracks_transitions_and_ignores_noops() {
        let mut state = AppState::bootstrap();
        assert_eq!(state.effort_anim_from, None);
        assert_eq!(state.effort_anim_seq, 0);

        // Selecting the already-active default (Medium) is an animation no-op.
        state.set_coworker_reasoning_effort("cw-general", ReasoningEffort::Medium);
        assert_eq!(state.effort_anim_from, None);
        assert_eq!(state.effort_anim_seq, 0);

        // Eigna has 3 stops [Low(0.0), Medium(0.5), High(1.0)].
        // Changing Medium -> High records previous stop (0.5) and bumps sequence to 1.
        state.set_coworker_reasoning_effort("cw-general", ReasoningEffort::High);
        assert!((state.effort_anim_from.unwrap() - 0.5).abs() < 1e-6);
        assert_eq!(state.effort_anim_seq, 1);

        // Re-selecting High is a no-op for animation state.
        state.set_coworker_reasoning_effort("cw-general", ReasoningEffort::High);
        assert_eq!(state.effort_anim_seq, 1);
        assert!((state.effort_anim_from.unwrap() - 0.5).abs() < 1e-6);

        // Changing High -> Low records High (1.0) and bumps sequence to 2.
        state.set_coworker_reasoning_effort("cw-general", ReasoningEffort::Low);
        assert!((state.effort_anim_from.unwrap() - 1.0).abs() < 1e-6);
        assert_eq!(state.effort_anim_seq, 2);

        // Closing popovers clears stale animation origin so reopening starts settled.
        state.engine_picker_open = true;
        assert!(state.close_all_popovers());
        assert_eq!(state.effort_anim_from, None);
        assert_eq!(state.effort_anim_seq, 2);
    }

    #[test]
    fn harness_and_model_switches_clamp_effort_and_speed_tier_automatically() {
        let mut state = AppState::bootstrap();
        state.upsert_engine_account(EngineAccount {
            id: "eng-codex".into(),
            kind: EngineKind::Codex,
            label: "Codex".into(),
            auth_mode: Some(AuthMode::LocalSubscription),
            endpoint: None,
            model_id: Some("gpt-6.2-sol".into()),
            discovered_models: vec![
                "gpt-6.2-sol".into(),
                "gpt-6.2-astra".into(),
                "gpt-6-luna".into(),
            ],
            has_secret: false,
            created_at: "Now".into(),
            updated_at: "Now".into(),
        });
        state.upsert_engine_account(EngineAccount {
            id: "eng-agy".into(),
            kind: EngineKind::Antigravity,
            label: "AGY".into(),
            auth_mode: Some(AuthMode::LocalSubscription),
            endpoint: None,
            model_id: Some("gemini-4-neon".into()),
            discovered_models: vec!["gemini-4-neon".into(), "gemini-4-carbon".into()],
            has_secret: false,
            created_at: "Now".into(),
            updated_at: "Now".into(),
        });
        state.upsert_engine_account(EngineAccount {
            id: "eng-claude".into(),
            kind: EngineKind::ClaudeCode,
            label: "Claude Code".into(),
            auth_mode: Some(AuthMode::LocalSubscription),
            endpoint: None,
            model_id: Some("opus".into()),
            discovered_models: vec!["opus".into()],
            has_secret: false,
            created_at: "Now".into(),
            updated_at: "Now".into(),
        });

        // Start on Codex gpt-6.2-sol at Ultra + Ultrafast.
        state.set_coworker_engine(
            "cw-coding",
            Some("eng-codex".into()),
            Some("gpt-6.2-sol".into()),
        );
        state.set_coworker_reasoning_effort("cw-coding", ReasoningEffort::Ultra);
        state.set_coworker_speed_tier("cw-coding", SpeedTier::Ultrafast);
        assert_eq!(
            state.coworker_reasoning_effort("cw-coding"),
            ReasoningEffort::Ultra
        );
        assert_eq!(state.coworker_speed_tier("cw-coding"), SpeedTier::Ultrafast);

        // Switch Codex model to gpt-6.2-astra -> keeps Ultra, clamps Ultrafast -> Fast.
        state.set_coworker_engine(
            "cw-coding",
            Some("eng-codex".into()),
            Some("gpt-6.2-astra".into()),
        );
        assert_eq!(
            state.coworker_reasoning_effort("cw-coding"),
            ReasoningEffort::Ultra
        );
        assert_eq!(state.coworker_speed_tier("cw-coding"), SpeedTier::Fast);

        // Switch to Claude Code -> clamps Ultra -> Max, Fast -> Standard.
        state.set_coworker_engine("cw-coding", Some("eng-claude".into()), Some("opus".into()));
        assert_eq!(
            state.coworker_reasoning_effort("cw-coding"),
            ReasoningEffort::Max
        );
        assert_eq!(state.coworker_speed_tier("cw-coding"), SpeedTier::Standard);

        // Switch to Antigravity gemini-4-neon -> clamps Max -> XHigh.
        state.set_coworker_engine(
            "cw-coding",
            Some("eng-agy".into()),
            Some("gemini-4-neon".into()),
        );
        assert_eq!(
            state.coworker_reasoning_effort("cw-coding"),
            ReasoningEffort::XHigh
        );

        // Switch to Antigravity gemini-4-carbon -> clamps XHigh -> High.
        state.set_coworker_engine(
            "cw-coding",
            Some("eng-agy".into()),
            Some("gemini-4-carbon".into()),
        );
        assert_eq!(
            state.coworker_reasoning_effort("cw-coding"),
            ReasoningEffort::High
        );

        // Switch to Eigna -> stays High, speed automatically becomes Ultrafast (Dedicated GPU).
        state.set_coworker_engine("cw-coding", None, Some(DEFAULT_EIGNA_MODEL_ID.into()));
        assert_eq!(
            state.coworker_reasoning_effort("cw-coding"),
            ReasoningEffort::High
        );
        assert_eq!(state.coworker_speed_tier("cw-coding"), SpeedTier::Ultrafast);
    }

    #[test]
    fn settings_excludes_local_transcribe_and_hydrates_local_cli_models_for_connected_accounts() {
        let settings_src = include_str!("views/settings.rs");
        let forbidden_dl = concat!("Download ", "local weights");
        assert!(!settings_src.contains("settings-tab-transcribe"));
        assert!(!settings_src.contains(forbidden_dl));

        let mut state = AppState::bootstrap();
        state.upsert_engine_account(EngineAccount {
            id: "eng-antigravity-local".into(),
            kind: EngineKind::Antigravity,
            label: "Local Antigravity".into(),
            auth_mode: Some(AuthMode::LocalSubscription),
            endpoint: None,
            model_id: None,
            discovered_models: Vec::new(),
            has_secret: false,
            created_at: "Just now".into(),
            updated_at: "Just now".into(),
        });
        assert_eq!(
            state.resolved_engine_kind_for("cw-coding"),
            EngineKind::Eigna
        );

        state.apply_detected_local_engines(vec![DetectedLocalEngine {
            id: "antigravity".into(),
            kind: EngineKind::Antigravity,
            name: "AGY (Antigravity)".into(),
            command: "agy".into(),
            installed: true,
            version: Some("1.0.0".into()),
            transport: "cli".into(),
            default_endpoint: None,
            suggested_label: "Local Antigravity".into(),
            discovered_models: vec!["gemini-4-neon-medium".into(), "claude-opus-5-5-high".into()],
            resolved_path: Some("/usr/local/bin/agy".into()),
        }]);

        let acc = state
            .engine_accounts
            .iter()
            .find(|a| a.id == "eng-antigravity-local")
            .unwrap();
        assert_eq!(
            acc.available_models(),
            vec!["gemini-4-neon", "claude-opus-5-5"]
        );
        assert_eq!(acc.model_id.as_deref(), Some("gemini-4-neon"));

        state.set_coworker_engine(
            "cw-coding",
            Some("eng-antigravity-local".into()),
            Some("claude-opus-5-5-high".into()),
        );
        assert_eq!(
            state.resolved_engine_kind_for("cw-coding"),
            EngineKind::Antigravity
        );
        assert_eq!(
            state.coworker_picker_model_label("cw-coding"),
            "claude-opus-5-5"
        );
        assert_eq!(
            state.coworker_reasoning_effort("cw-coding"),
            ReasoningEffort::High
        );
    }

    #[test]
    fn coworker_runtime_mode_enforces_free_subscription_gate_and_persists_pro_cloud_endpoint() {
        let mut state = AppState::bootstrap();
        assert_eq!(
            state.coworker_runtime_mode("cw-general"),
            SandboxRuntimeMode::LocalFree
        );
        assert_eq!(
            state.coworker_cloud_status("cw-general"),
            CloudVmPowerState::LocalOnly
        );

        // Free Local rejects switching to Eigna Cloud fail-closed with a non-blocking upgrade hint.
        let free_err = state
            .set_coworker_runtime_mode("cw-general", SandboxRuntimeMode::EignaCloud)
            .unwrap_err();
        assert!(matches!(
            free_err,
            QuotaError::CloudRequiresSubscription { .. }
        ));
        assert!(state.cloud_upgrade_notice.is_some());
        assert_eq!(
            state.coworker_runtime_mode("cw-general"),
            SandboxRuntimeMode::LocalFree
        );

        // Local endpoint resolves free with zero cloud quota required.
        let local_ep = state
            .resolve_coworker_sandbox_endpoint("cw-general", "/tmp/work")
            .unwrap();
        assert!(!local_ep.is_cloud());

        // Pro Cloud admits cloud runtime and derives an iroh P2P eigna:// PQ endpoint.
        state.cloud_quota = CloudQuotaSnapshot::for_plan(CloudPlanTier::ProCloud);
        state
            .set_coworker_runtime_mode("cw-general", SandboxRuntimeMode::EignaCloud)
            .unwrap();
        assert_eq!(state.cloud_quota.saved_cloud_bots, 1);
        assert_eq!(
            state.coworker_cloud_status("cw-general"),
            CloudVmPowerState::Sleeping
        );

        let cloud_ep = state
            .resolve_coworker_sandbox_endpoint("cw-general", "/tmp/work")
            .unwrap();
        assert!(cloud_ep.is_cloud());
        assert_eq!(cloud_ep.pq_uri(), Some("eigna://bot/cw-general"));
        assert!(cloud_ep.validate().is_ok());

        // Round-trip persistence retains both per-Bot runtime mode and cloud quota tier.
        let persisted = state.to_persisted();
        let mut reloaded = AppState::bootstrap();
        reloaded.apply_persisted(persisted);
        assert_eq!(
            reloaded.coworker_runtime_mode("cw-general"),
            SandboxRuntimeMode::EignaCloud
        );
        assert_eq!(reloaded.cloud_quota.plan, CloudPlanTier::ProCloud);
        assert_eq!(reloaded.cloud_quota.saved_cloud_bots, 1);
    }

    #[test]
    fn bots_copy_compliance_forbids_user_facing_legacy_term_and_migrates_saved_state() {
        let forbidden_mixed = concat!("Co", "Worker");
        let forbidden_lower = concat!("co", "worker");

        // 1. Live route labels and built-in Bot defaults must use Bot / Bots.
        assert_eq!(Route::CoWorkers.label(), "Bots");
        assert_eq!(Route::Forge.label(), "New Bot");
        for route in Route::NAV {
            assert!(
                !route.label().to_ascii_lowercase().contains(forbidden_lower),
                "Route label leaked legacy term: {}",
                route.label()
            );
        }

        let state = AppState::bootstrap();
        assert_eq!(state.coworkers.len(), 1);
        assert_eq!(
            state.coworker_by_id("cw-general").map(|c| c.name.as_str()),
            Some(ORCHESTRATOR_BOT_NAME)
        );
        for bot in &state.coworkers {
            assert!(!bot.name.to_ascii_lowercase().contains(forbidden_lower));
            assert!(!bot.role.to_ascii_lowercase().contains(forbidden_lower));
            for r in &bot.responsibilities {
                assert!(!r.to_ascii_lowercase().contains(forbidden_lower));
            }
            if let Some(prompt) = &bot.system_prompt {
                assert!(!prompt.to_ascii_lowercase().contains(forbidden_lower));
            }
        }

        // 2. Persisted legacy state.json ("Coding Bot") with real user messages is preserved
        // and cleanly migrates to "Coding Bot".
        let mut persisted = state.to_persisted();
        persisted.coworkers.push(CoWorker {
            id: "cw-coding".into(),
            name: format!("Coding {forbidden_mixed}"),
            role: "Engineering".into(),
            status: "idle".into(),
            responsibilities: vec![
                "Reviews code, debugs issues, and writes clean, well-tested patches.".into(),
            ],
            ownerless: false,
            outfit_id: Some("b02".into()),
            custom_avatar_b64: None,
            system_prompt: Some(format!("You are Coding {forbidden_mixed}.")),
            model_id: None,
            harness_id: None,
            reasoning_effort: ReasoningEffort::default(),
            speed_tier: SpeedTier::default(),
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: None,
            is_orchestrator: false,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        });
        persisted.conversations.push(ConversationSummary {
            id: "conv-legacy-coding".into(),
            title: "Patch review".into(),
            coworker_id: "cw-coding".into(),
            preview: "Check this diff".into(),
            updated_at: "Yesterday".into(),
            has_unread: false,
            engine_account_id: None,
            model_override: None,
            group_id: None,
        });
        persisted.messages_by_conversation.insert(
            "conv-legacy-coding".into(),
            vec![ChatMessage {
                id: "m-u1".into(),
                role: "user".into(),
                content: "Check this diff".into(),
                timestamp: "Yesterday".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            }],
        );
        let mut migrated = AppState::bootstrap();
        migrated.apply_persisted(persisted);
        let coding = migrated.coworker_by_id("cw-coding").unwrap();
        assert_eq!(coding.name, "Coding Bot");
        assert!(coding
            .system_prompt
            .as_deref()
            .unwrap_or_default()
            .contains("Coding Bot"));

        // 2b. Desktop views must never render removed "Private · Eigna" / "Eigna models only" clutter.
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for rel in [
            "src/views/home.rs",
            "src/views/chat.rs",
            "src/views/settings.rs",
            "src/views/forge.rs",
        ] {
            let src = std::fs::read_to_string(manifest_dir.join(rel)).unwrap();
            let non_test = src.split("#[cfg(test)]").next().unwrap_or(&src);
            for phrase in [
                "Private · Eigna models only",
                "Private · Eigna",
                "Only your Eigna models run",
                "home-picker-eigna-only",
                "Hybrid · Sensitive data masked",
                "Hybrid · Private in Eigna",
            ] {
                assert!(
                    !non_test.contains(phrase),
                    "{rel} must not contain removed UI clutter '{phrase}'"
                );
            }
        }

        // 3. Static scan across desktop-gpui and sandboxd sources: forbid mixed-case user copy
        // "Bot"/"Bots" in every non-test string literal.
        let mut files = Vec::new();
        fn collect_rs(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    collect_rs(&path, out);
                } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                    out.push(path);
                }
            }
        }
        collect_rs(&manifest_dir.join("src"), &mut files);
        if let Some(repo_root) = manifest_dir.parent() {
            collect_rs(&repo_root.join("sandboxd/src"), &mut files);
            files.push(manifest_dir.join("scripts/package-macos-dmg.sh"));
        }

        for path in files {
            let src = std::fs::read_to_string(&path).unwrap();
            let is_shell_script = path.extension().and_then(|e| e.to_str()) == Some("sh");
            let non_test = src.split("#[cfg(test)]").next().unwrap_or(&src);
            for (line_idx, line) in non_test.lines().enumerate() {
                let trimmed = line.trim_start();
                if trimmed.starts_with("//") || (is_shell_script && trimmed.starts_with('#')) {
                    continue;
                }
                if is_shell_script {
                    assert!(
                        !line.contains(forbidden_mixed),
                        "{}:{} leaked forbidden user-facing term: {}",
                        path.display(),
                        line_idx + 1,
                        trimmed
                    );
                    continue;
                }
                // Check every double-quoted string literal on this line.
                let mut rest = line;
                while let Some(start) = rest.find('"') {
                    let after_start = &rest[start + 1..];
                    let mut end = None;
                    let mut escaped = false;
                    for (i, ch) in after_start.char_indices() {
                        if escaped {
                            escaped = false;
                        } else if ch == '\\' {
                            escaped = true;
                        } else if ch == '"' {
                            end = Some(i);
                            break;
                        }
                    }
                    let Some(end_idx) = end else { break };
                    let literal = &after_start[..end_idx];
                    assert!(
                        !literal.contains(forbidden_mixed),
                        "{}:{} leaked forbidden user-facing term in string literal: {:?}",
                        path.display(),
                        line_idx + 1,
                        literal
                    );
                    rest = &after_start[end_idx + 1..];
                }
            }
        }
    }

    #[test]
    fn user_menu_popover_and_updater_labels_transition_and_dismiss_cleanly() {
        let mut state = AppState::bootstrap();
        assert!(!state.user_menu_open);
        assert_eq!(state.user_menu_update_label(), "Check for updates");

        state.company_switcher_open = true;
        state.engine_picker_open = true;
        state.toggle_user_menu();
        assert!(state.user_menu_open);
        assert!(!state.company_switcher_open);
        assert!(!state.engine_picker_open);

        state.update_state = UpdateState::Available {
            version: "0.4.2".into(),
            notes: "Faster model discovery".into(),
            url: "https://eigna.ai/downloads/eigna-bots/Eigna-Bots-0.4.2-macos-arm64.dmg".into(),
            sha256: "a".repeat(64),
        };
        assert_eq!(state.user_menu_update_label(), "Download v0.4.2");

        state.update_state = UpdateState::Downloading {
            version: "0.4.2".into(),
            percent: 64,
        };
        assert_eq!(state.user_menu_update_label(), "Downloading update · 64%");

        state.update_state = UpdateState::ReadyToRestart {
            version: "0.4.2".into(),
            staged_app_path: std::path::PathBuf::from("/tmp/Eigna Bots.app"),
        };
        assert_eq!(state.user_menu_update_label(), "Restart to update");

        // Opening Settings dismisses user menu and update modal cleanly.
        state.update_modal_open = true;
        state.open_settings(SettingsTab::General);
        assert_eq!(state.route, Route::Settings);
        assert!(!state.user_menu_open);
        assert!(!state.update_modal_open);

        // Escape helper dismisses every popover at once.
        state.user_menu_open = true;
        state.update_modal_open = true;
        assert!(state.close_all_popovers());
        assert!(!state.user_menu_open);
        assert!(!state.update_modal_open);
        assert!(!state.close_all_popovers());
    }

    #[test]
    fn discovered_provider_models_update_account_and_resolve_per_bot_override() {
        let mut state = AppState::bootstrap();
        let mut secrets = crate::storage::SecretStore::default();
        secrets.set_engine_key("eng-openai", Some("sk-test-discovered".into()));
        state.upsert_engine_account(EngineAccount {
            id: "eng-openai".into(),
            kind: EngineKind::OpenAi,
            label: "OpenAI".into(),
            auth_mode: Some(AuthMode::ApiKey),
            endpoint: Some("https://api.openai.com/v1".into()),
            model_id: None,
            discovered_models: Vec::new(),
            has_secret: true,
            created_at: "Just now".into(),
            updated_at: "Just now".into(),
        });

        assert!(state.update_account_discovered_models(
            "eng-openai",
            vec!["gpt-4.1".into(), "gpt-4.1-mini".into(), "o4-mini".into()]
        ));
        let acc = state
            .engine_accounts
            .iter()
            .find(|a| a.id == "eng-openai")
            .unwrap();
        assert_eq!(acc.model_id.as_deref(), Some("gpt-4.1"));
        assert_eq!(
            acc.available_models(),
            vec!["gpt-4.1", "gpt-4.1-mini", "o4-mini"]
        );

        // Pin Coding Bot to a specific discovered model (`o4-mini`) from OpenAI.
        state.set_coworker_engine(
            "cw-coding",
            Some("eng-openai".into()),
            Some("o4-mini".into()),
        );
        assert_eq!(state.coworker_picker_model_label("cw-coding"), "o4-mini");
        assert_eq!(
            state.display_coworker_binding_label("cw-coding", false),
            "OpenAI · o4-mini"
        );
        let target = crate::executor::resolve_execution_target(
            state.resolved_engine_account_for("cw-coding"),
            &state.eigna_api_base,
            state.coworker_selected_model_id("cw-coding"),
            &secrets,
        );
        assert!(matches!(
            target,
            crate::executor::ExecutionTarget::OpenAiCompat { ref model_id, .. }
                if model_id == "o4-mini"
        ));
    }

    #[test]
    fn app_state_spawns_bots_for_reuse_and_new_own_weight_specialist() {
        let mut state = AppState::bootstrap();
        state.models.push(ModelItem {
            id: "acme-coding".into(),
            name: "Acme Coding".into(),
            kind: "coding".into(),
            status: "ready".into(),
            version: "v2.0.0".into(),
            auto_learning_units: 12,
            auto_learning_target: 100,
            tier: crate::api::EignaModelTier::Company,
            business: Some("coding".into()),
            variant: None,
            pack_kind: Some("coding".into()),
            readiness: Some("ready".into()),
            missing: Vec::new(),
            serving_state: Some("ready".into()),
            protocol_uri: None,
            capabilities: None,
            hardware: None,
            base_models: Vec::new(),
        });

        // 1. Same-domain reuse spawns instantly with zero new specialist request
        let reuse_prop = crate::bot_spawner::build_spawn_proposal(
            "conv-1",
            "Spin up a second Rust backend bot for billing",
            &state.models,
            "sp-reuse".into(),
        )
        .unwrap();
        state.record_spawn_proposal(reuse_prop);
        assert_eq!(
            state
                .pending_spawn_proposals_for_conversation("conv-1")
                .len(),
            1
        );
        let (reused_bot, specialist_req) =
            state.create_bot_from_spawn_proposal("sp-reuse").unwrap();
        assert!(specialist_req.is_none());
        assert_eq!(reused_bot.model_id.as_deref(), Some("acme-coding"));
        assert!(state
            .pending_spawn_proposals_for_conversation("conv-1")
            .is_empty());

        // 2. New medical imaging modality creates Bot + own-weight specialist request
        let mri_prop = crate::bot_spawner::build_spawn_proposal(
            "conv-1",
            "Make a German MRI/CT radiology reviewer bot",
            &state.models,
            "sp-mri".into(),
        )
        .unwrap();
        state.record_spawn_proposal(mri_prop);
        let (mri_bot, mri_req) = state.create_bot_from_spawn_proposal("sp-mri").unwrap();
        let req = mri_req.expect("should produce own-weight specialist request");
        assert_eq!(req.suggested_kind, "medicine");
        assert_eq!(req.training_method, TRAINING_METHOD_OWN_WEIGHTS);
        assert_eq!(
            mri_bot.model_id.as_deref(),
            Some("eigna-medicine-specialist")
        );
        assert!(state
            .models
            .iter()
            .any(|m| m.id == "eigna-medicine-specialist"));
    }

    #[test]
    fn app_state_tracks_cross_harness_observations_feedback_sync_and_clear() {
        let mut state = AppState::bootstrap();
        // Default MUST be opt-in (false): zero automatic capture while opted out.
        assert!(!state.learn_from_external_harnesses);
        assert!(
            crate::cross_harness_learning::capture_external_harness_turn(
                state.learn_from_external_harnesses,
                true,
                crate::cross_harness_learning::CaptureTurnInput {
                    org_id: "org_acme",
                    target_eigna_model_id: "eigna-base",
                    source_harness: "Codex",
                    raw_prompt: "Refactor billing webhook",
                    raw_response: "Extracted idempotent handler.",
                    message_id: Some("conv-1:m-1"),
                },
            )
            .is_none()
        );

        // Opting in enables scrubbed capture cleanly.
        state.learn_from_external_harnesses = true;
        let obs = crate::cross_harness_learning::capture_external_harness_turn(
            state.learn_from_external_harnesses,
            true,
            crate::cross_harness_learning::CaptureTurnInput {
                org_id: "org_acme",
                target_eigna_model_id: "eigna-base",
                source_harness: "Codex",
                raw_prompt: "Refactor billing webhook",
                raw_response: "Extracted idempotent handler.",
                message_id: Some("conv-1:m-2"),
            },
        )
        .unwrap();
        let obs_id = obs.id.clone();
        state.record_learning_observation(obs);
        assert!(state.observation_for_message("conv-1", "m-2").is_some());

        let marked = state
            .mark_observation_feedback(&obs_id, true, false)
            .unwrap();
        assert!(marked.accepted);
        assert!(!marked.skipped);

        state.apply_bucket_sync_ids(std::slice::from_ref(&obs_id));
        assert!(
            state
                .observation_for_message("conv-1", "m-2")
                .unwrap()
                .synced
        );

        state.clear_learning_observations();
        assert!(state.learning_observations.is_empty());
    }

    #[test]
    fn per_conversation_engine_override_isolates_sibling_conversations_under_same_bot() {
        let mut state = AppState::bootstrap();
        state.upsert_engine_account(EngineAccount {
            id: "eng-antigravity-local".into(),
            kind: EngineKind::Antigravity,
            label: "Local Antigravity".into(),
            auth_mode: Some(AuthMode::LocalSubscription),
            endpoint: None,
            model_id: Some("gemini-4-neon-medium".into()),
            discovered_models: vec![
                "gemini-4-neon-medium".into(),
                "gemini-4-neon-xhigh".into(),
                "claude-opus-5-5-high".into(),
            ],
            has_secret: false,
            created_at: "Now".into(),
            updated_at: "Now".into(),
        });

        let conv2 = state.create_conversation("cw-general", Some("Second chat".into()));
        assert_eq!(
            state.conversation_picker_model_label("conv-1"),
            "Eigna Base"
        );
        assert_eq!(state.conversation_picker_model_label(&conv2), "Eigna Base");
        assert_eq!(
            state.resolved_engine_kind_for_conversation("conv-1"),
            EngineKind::Eigna
        );
        assert_eq!(
            state.resolved_engine_kind_for_conversation(&conv2),
            EngineKind::Eigna
        );

        // Changing ONLY conv-1 to AGY · gemini-4-neon-xhigh normalizes to base `gemini-4-neon`
        // with matching `XHigh` effort and must NOT flip conv-2 or General Assistant's default.
        assert!(state.set_conversation_engine(
            "conv-1",
            Some("eng-antigravity-local".into()),
            Some("gemini-4-neon-xhigh".into()),
        ));

        assert_eq!(
            state.resolved_engine_kind_for_conversation("conv-1"),
            EngineKind::Antigravity
        );
        assert_eq!(
            state.conversation_picker_model_label("conv-1"),
            "gemini-4-neon"
        );
        assert_eq!(
            state.coworker_reasoning_effort_for_conversation("conv-1"),
            ReasoningEffort::XHigh
        );
        assert_eq!(
            state.effective_binding_for_conversation("conv-1"),
            (
                Some("eng-antigravity-local".into()),
                Some("gemini-4-neon".into())
            )
        );

        // Sibling conversation under the exact same Bot stays strictly on Eigna Base!
        assert_eq!(
            state.resolved_engine_kind_for_conversation(&conv2),
            EngineKind::Eigna
        );
        assert_eq!(state.conversation_picker_model_label(&conv2), "Eigna Base");
        assert_eq!(
            state.effective_binding_for_conversation(&conv2),
            (None, None)
        );
        assert_eq!(
            state.resolved_engine_kind_for("cw-general"),
            EngineKind::Eigna
        );

        // Round-trip through PersistedAppState preserves per-conversation overrides independently.
        let persisted = state.to_persisted();
        let mut reloaded = AppState::bootstrap();
        reloaded.apply_persisted(persisted);
        assert_eq!(
            reloaded.conversation_picker_model_label("conv-1"),
            "gemini-4-neon"
        );
        assert_eq!(
            reloaded.resolved_engine_kind_for_conversation("conv-1"),
            EngineKind::Antigravity
        );
        assert_eq!(
            reloaded.conversation_picker_model_label(&conv2),
            "Eigna Base"
        );
        assert_eq!(
            reloaded.resolved_engine_kind_for_conversation(&conv2),
            EngineKind::Eigna
        );

        // Switching conv-1 back to Eigna Base overrides cleanly even if Bot default is external.
        reloaded.set_coworker_engine(
            "cw-general",
            Some("eng-antigravity-local".into()),
            Some("gemini-4-neon-xhigh".into()),
        );
        assert!(reloaded.set_conversation_engine(
            "conv-1",
            None,
            Some(DEFAULT_EIGNA_MODEL_ID.into()),
        ));
        assert_eq!(
            reloaded.resolved_engine_kind_for_conversation("conv-1"),
            EngineKind::Eigna
        );
        assert_eq!(
            reloaded.conversation_picker_model_label("conv-1"),
            "Eigna Base"
        );
    }

    #[test]
    fn bot_spawns_bot_auto_connects_detected_local_claude_code_and_binds_opus_5_5() {
        let mut state = AppState::bootstrap();
        state.apply_detected_local_engines(vec![DetectedLocalEngine {
            id: "claude-code".into(),
            kind: EngineKind::ClaudeCode,
            name: "Claude Code".into(),
            command: "claude".into(),
            installed: true,
            version: Some("1.0.0".into()),
            transport: "cli".into(),
            default_endpoint: None,
            suggested_label: "Local Claude Code".into(),
            discovered_models: vec!["opus".into(), "sonnet".into()],
            resolved_path: Some("/usr/local/bin/claude".into()),
        }]);

        let proposal = crate::bot_spawner::build_bot_spawn_proposal(
            "conv-1",
            "Create a new bot con claude para opus 5.5",
            &state.models,
            &state.engine_accounts,
            &state.detected_local_engines,
            "sp-claude-opus".into(),
        )
        .expect("should build proposal");
        assert_eq!(proposal.proposed_name, "Claude Opus 5.5 Bot");
        state.record_spawn_proposal(proposal);

        let (bot, specialist_req) = state
            .create_bot_from_spawn_proposal("sp-claude-opus")
            .expect("should spawn bot");
        assert!(specialist_req.is_none());
        assert_eq!(bot.name, "Claude Opus 5.5 Bot");
        assert_eq!(bot.harness_id.as_deref(), Some("eng-claude-code-local"));
        assert_eq!(bot.model_id.as_deref(), Some("claude-opus-5-5"));
        assert!(state
            .engine_accounts
            .iter()
            .any(|a| a.id == "eng-claude-code-local" && a.kind == EngineKind::ClaudeCode));
        assert_eq!(
            state.resolved_engine_kind_for(&bot.id),
            EngineKind::ClaudeCode
        );
        assert_eq!(
            state.coworker_picker_model_label(&bot.id),
            "claude-opus-5-5"
        );
    }

    #[test]
    fn ui_font_defaults_to_system_and_persists_across_round_trip() {
        let mut state = AppState::bootstrap();
        assert_eq!(state.ui_font, UiFontFamily::System);

        for font in UiFontFamily::ALL {
            state.ui_font = font;
            let persisted = state.to_persisted();
            assert_eq!(persisted.ui_font, font);

            let mut restored = AppState::bootstrap();
            restored.apply_persisted(persisted);
            assert_eq!(restored.ui_font, font);
        }
    }

    #[test]
    fn legacy_persisted_state_prunes_untouched_starters_preserves_used_bots_and_resets_eigna_only_mode(
    ) {
        let make_bot = |id: &str, name: &str, role: &str| CoWorker {
            id: id.into(),
            name: name.into(),
            role: role.into(),
            status: "idle".into(),
            responsibilities: vec!["Writing, planning, and daily tasks.".into()],
            ownerless: false,
            outfit_id: Some("b01".into()),
            custom_avatar_b64: None,
            system_prompt: Some(format!("You are {name}, a clear Bot.")),
            model_id: None,
            harness_id: None,
            reasoning_effort: ReasoningEffort::default(),
            speed_tier: SpeedTier::default(),
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: None,
            is_orchestrator: false,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        };

        let mut persisted = AppState::bootstrap().to_persisted();
        persisted.eigna_only_mode = true;
        persisted.selected_coworker_id = "cw-coding".into();
        persisted.coworkers = vec![
            make_bot("cw-general", "General Assistant", "Everyday work"),
            make_bot("cw-markets", "Markets Specialist", "Markets"),
            make_bot("cw-coding", "Coding Bot", "Engineering"),
            make_bot("cw-research", "Research Scout", "Research"),
            make_bot("cw-custom-ops", "Ops Assistant", "Operations"),
        ];
        persisted.conversations = vec![
            ConversationSummary {
                id: "conv-1".into(),
                title: "Home".into(),
                coworker_id: "cw-general".into(),
                preview: String::new(),
                updated_at: "Now".into(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
                group_id: None,
            },
            ConversationSummary {
                id: "conv-markets-empty".into(),
                title: "Markets".into(),
                coworker_id: "cw-markets".into(),
                preview: String::new(),
                updated_at: "Old".into(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
                group_id: None,
            },
            ConversationSummary {
                id: "conv-coding-greeting-only".into(),
                title: "Coding".into(),
                coworker_id: "cw-coding".into(),
                preview: "Ready".into(),
                updated_at: "Old".into(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
                group_id: None,
            },
            ConversationSummary {
                id: "conv-research-used".into(),
                title: "Benchmarks".into(),
                coworker_id: "cw-research".into(),
                preview: "Compare latency".into(),
                updated_at: "1h".into(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
                group_id: None,
            },
        ];
        persisted.messages_by_conversation.clear();
        persisted
            .messages_by_conversation
            .insert("conv-1".into(), Vec::new());
        persisted
            .messages_by_conversation
            .insert("conv-markets-empty".into(), Vec::new());
        // Assistant-only greeting does NOT count as a real user message.
        persisted.messages_by_conversation.insert(
            "conv-coding-greeting-only".into(),
            vec![ChatMessage {
                id: "m-a1".into(),
                role: "assistant".into(),
                content: "How can I help?".into(),
                timestamp: "Old".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: Some("cw-coding".into()),
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            }],
        );
        // Real user message MUST preserve `cw-research`.
        persisted.messages_by_conversation.insert(
            "conv-research-used".into(),
            vec![ChatMessage {
                id: "m-u1".into(),
                role: "user".into(),
                content: "Compare latency across providers".into(),
                timestamp: "1h".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            }],
        );

        let mut state = AppState::bootstrap();
        state.apply_persisted(persisted);

        // Untouched legacy starters pruned; used Bot and custom Bot preserved.
        let ids: Vec<&str> = state.coworkers.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["cw-general", "cw-research", "cw-custom-ops"]);
        assert!(!state.coworkers.iter().any(|c| c.id == "cw-markets"));
        assert!(!state.coworkers.iter().any(|c| c.id == "cw-coding"));

        // Legacy "General Assistant" migrated cleanly to immutable "Orchestrator Bot".
        let general = state.coworker_by_id("cw-general").unwrap();
        assert_eq!(general.name, ORCHESTRATOR_BOT_NAME);
        assert!(general.role.contains("Default orchestrator"));
        assert!(state.is_orchestrator_bot("cw-general"));
        assert!(!state.is_orchestrator_bot("cw-research"));

        // Selected Bot falls back from pruned `cw-coding` to `cw-general`, and `eigna_only_mode` resets false.
        assert_eq!(state.selected_coworker_id, "cw-general");
        assert!(!state.eigna_only_mode);
        assert!(state.conversation_by_id("conv-markets-empty").is_none());
        assert!(state
            .conversation_by_id("conv-coding-greeting-only")
            .is_none());
        assert!(state.conversation_by_id("conv-research-used").is_some());

        // Persisted renames (including legacy "Eigna" or custom names) on `cw-general` always lock back to "Orchestrator Bot".
        let mut renamed_persisted = state.to_persisted();
        renamed_persisted
            .coworkers
            .iter_mut()
            .find(|c| c.id == "cw-general")
            .unwrap()
            .name = "Eigna".into();
        let mut renamed_state = AppState::bootstrap();
        renamed_state.apply_persisted(renamed_persisted);
        assert_eq!(
            renamed_state.coworker_by_id("cw-general").unwrap().name,
            ORCHESTRATOR_BOT_NAME
        );
    }

    #[test]
    fn enforces_orchestrator_only_bot_spawning_and_emits_handoffs() {
        let mut state = AppState::bootstrap();
        let initial_count = state.coworkers.len();
        assert_eq!(initial_count, 1);

        // Orchestrator (`cw-general`) creates a Sub-Bot (`parent_bot_id: Some("cw-general")`,
        // `is_orchestrator: false`, `pinned: false`, `id: subbot-N`), prepares its conversation,
        // and emits a `BotSpawned` (`Running`) handoff event.
        let (created_bot, created_conv, handoff) = state
            .spawn_bot_from_directive(
                "cw-general",
                "conv-1",
                SpawnBotDirective {
                    name: "Security Reviewer".into(),
                    role: "AppSec".into(),
                    instructions: "Audit auth and encryption boundaries.".into(),
                    outfit_id: Some("b07".into()),
                    harness: None,
                    model: None,
                },
            )
            .expect("orchestrator should be allowed to spawn");
        assert_eq!(state.coworkers.len(), initial_count + 1);
        assert_eq!(state.top_level_coworkers().len(), initial_count);
        assert!(created_bot.id.starts_with("subbot-"));
        assert_eq!(created_bot.parent_bot_id.as_deref(), Some("cw-general"));
        assert!(created_bot.is_sub_bot());
        assert!(!created_bot.is_orchestrator);
        assert!(!created_bot.pinned);
        assert_eq!(created_bot.status, "working");
        assert_eq!(created_conv.coworker_id, created_bot.id);
        assert_eq!(handoff.kind, HandoffKind::BotSpawned);
        assert_eq!(handoff.status, HandoffStatus::Running);
        assert_eq!(handoff.from_bot_id, "cw-general");
        assert_eq!(handoff.to_bot_id.as_deref(), Some(created_bot.id.as_str()));
        assert_eq!(
            handoff.target_conversation_id.as_deref(),
            Some(created_conv.id.as_str())
        );

        // Newly spawned non-orchestrator Bot MUST be refused and NEVER create a Bot.
        let count_before_refusal = state.coworkers.len();
        let refused = state.spawn_bot_from_directive(
            &created_bot.id,
            &created_conv.id,
            SpawnBotDirective {
                name: "Nested Bot".into(),
                role: String::new(),
                instructions: String::new(),
                outfit_id: None,
                harness: None,
                model: None,
            },
        );
        assert!(matches!(
            refused,
            Err(BotActionRefusal::OrchestratorOnly { ref caller_bot_id, .. })
                if caller_bot_id == &created_bot.id
        ));
        assert_eq!(state.coworkers.len(), count_before_refusal);
        let refusal_handoffs = &state
            .messages_for(&created_conv.id)
            .last()
            .unwrap()
            .handoffs;
        assert_eq!(refusal_handoffs.len(), 1);
        assert_eq!(refusal_handoffs[0].kind, HandoffKind::PolicyRefused);
        assert_eq!(refusal_handoffs[0].status, HandoffStatus::Refused);

        // Pin toggling on top-level orchestrator works cleanly (Sub-Bots stay unpinned).
        assert_eq!(state.toggle_bot_pin(&created_bot.id), Some(true));
        state.normalize_vm_topology();
        assert!(!state.coworker_by_id(&created_bot.id).unwrap().pinned);
    }

    #[test]
    fn bot_groups_validate_existing_bots_and_allow_autonomous_creation_by_any_bot() {
        let mut state = AppState::bootstrap();
        let (coding_bot, _, _) = state
            .spawn_bot_from_directive(
                "cw-general",
                "conv-1",
                SpawnBotDirective {
                    name: "Coding Bot".into(),
                    role: "Engineering".into(),
                    instructions: "Write and review code.".into(),
                    outfit_id: Some("b02".into()),
                    harness: None,
                    model: None,
                },
            )
            .expect("spawn coding bot");
        let (research_bot, _, _) = state
            .spawn_bot_from_directive(
                "cw-general",
                "conv-1",
                SpawnBotDirective {
                    name: "Research Scout".into(),
                    role: "Research".into(),
                    instructions: "Compare benchmarks.".into(),
                    outfit_id: Some("b06".into()),
                    harness: None,
                    model: None,
                },
            )
            .expect("spawn research bot");
        let coding_id = coding_bot.id;
        let research_id = research_bot.id;

        // Rejects empty name, < 2 Bots, and nonexistent Bot IDs.
        assert!(state
            .create_bot_group("   ".into(), vec![coding_id.clone(), research_id.clone()])
            .is_err());
        assert!(state
            .create_bot_group("Solo".into(), vec![coding_id.clone()])
            .is_err());
        assert!(state
            .create_bot_group(
                "Duplicate Solo".into(),
                vec![coding_id.clone(), coding_id.clone()],
            )
            .is_err());
        assert!(state
            .create_bot_group(
                "Ghost Group".into(),
                vec![coding_id.clone(), "cw-nonexistent".into()],
            )
            .is_err());
        assert!(state.groups.is_empty());

        // Valid creation deduplicates IDs, sets pinned = true, and creates its group conversation.
        let group = state
            .create_bot_group(
                "Release Crew".into(),
                vec![coding_id.clone(), research_id.clone(), coding_id.clone()],
            )
            .expect("valid existing bots should create group");
        assert_eq!(group.name, "Release Crew");
        assert_eq!(
            group.member_bot_ids,
            vec![coding_id.clone(), research_id.clone()]
        );
        assert!(group.pinned);
        let group_conv_id = group
            .active_conversation_id
            .clone()
            .expect("group must have initial conversation");
        assert_eq!(
            state
                .conversation_by_id(&group_conv_id)
                .unwrap()
                .group_id
                .as_deref(),
            Some(group.id.as_str())
        );

        // Open, pin toggle, persist round-trip, and delete group.
        assert_eq!(state.open_bot_group(&group.id), Some(group_conv_id.clone()));
        assert_eq!(state.active_group_id.as_deref(), Some(group.id.as_str()));
        assert_eq!(state.toggle_group_pin(&group.id), Some(false));

        let persisted = state.to_persisted();
        let mut restored = AppState::bootstrap();
        restored.apply_persisted(persisted);
        assert_eq!(restored.groups.len(), 1);
        assert_eq!(restored.groups[0].name, "Release Crew");
        assert!(!restored.groups[0].pinned);
        assert_eq!(restored.active_group_id.as_deref(), Some(group.id.as_str()));

        // Autonomous group creation by a non-orchestrator specialist SUCCEEDS!
        let coding_conv = state.create_conversation(&coding_id, Some("Eng".into()));
        let (auto_group, handoff) = state
            .create_group_from_directive(
                &coding_id,
                &coding_conv,
                CreateGroupDirective {
                    name: "Design & Code".into(),
                    members: vec!["coding bot".into(), "Research Scout".into()],
                },
            )
            .expect("ANY Bot must be allowed to create a Group of existing Bots");
        assert_eq!(auto_group.name, "Design & Code");
        assert_eq!(
            auto_group.member_bot_ids,
            vec![coding_id.clone(), research_id.clone()]
        );
        assert_eq!(handoff.kind, HandoffKind::GroupCreated);
        assert_eq!(
            handoff.target_group_id.as_deref(),
            Some(auto_group.id.as_str())
        );
        assert_eq!(
            handoff.target_conversation_id,
            auto_group.active_conversation_id
        );

        // Response directive processor handles group creation + bot-to-bot delegation cleanly.
        let events = state.process_bot_response_directives(
            &coding_id,
            &coding_conv,
            r#"[ASK_BOT: {"to": "Research Scout", "message": "Verify TLS cipher suite"}]"#,
        );
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, HandoffKind::BotToBot);
        assert_eq!(events[0].to_bot_id.as_deref(), Some(research_id.as_str()));

        assert!(state.delete_bot_group(&group.id));
        assert!(state.group_by_id(&group.id).is_none());
    }

    #[test]
    fn bot_panel_tabs_and_right_panel_per_bot_conversation_filtering() {
        let mut state = AppState::bootstrap();
        assert!(
            state.right_panel_open,
            "right panel defaults to open on desktop"
        );
        assert_eq!(state.right_panel_tab, BotPanelTab::Screen);
        assert_eq!(
            BotPanelTab::ALL
                .into_iter()
                .map(BotPanelTab::label)
                .collect::<Vec<_>>(),
            vec!["Screen", "Canvas", "Terminal", "Files", "Sub-Bots", "Vault", "Routines", "Chats"]
        );
        assert_eq!(
            BotPanelTab::MODAL_TABS
                .into_iter()
                .map(BotPanelTab::label)
                .collect::<Vec<_>>(),
            vec!["Screen", "Terminal", "Files", "Vault"]
        );
        assert_eq!(
            BotPanelTab::Conversations.icon_path(),
            "icons/message-square.svg"
        );
        for tab in BotPanelTab::ALL {
            assert!(
                tab.label().chars().count() <= 8,
                "BotPanelTab::{tab:?} label '{}' exceeds 8 chars and risks clipping in 400px sidebar",
                tab.label()
            );
        }

        assert!(!state.toggle_right_panel());
        assert!(!state.right_panel_open);
        state.set_right_panel_tab(BotPanelTab::Terminal);
        assert!(state.right_panel_open);
        assert_eq!(state.right_panel_tab, BotPanelTab::Terminal);
        state.open_right_panel(BotPanelTab::Conversations);
        assert_eq!(state.right_panel_tab, BotPanelTab::Conversations);

        // Opening an existing Bot workspace reuses its active conversation without duplicates.
        let initial_conv_count = state.conversations.len();
        let general_conv = state.open_bot_workspace("cw-general");
        assert_eq!(state.conversations.len(), initial_conv_count);
        assert_eq!(state.selected_conversation_id, general_conv);
        assert!(state.active_group_id.is_none());

        // Create a specialist Bot, extra conversations, and a Group.
        let (coding_bot, coding_initial_conv, _) = state
            .spawn_bot_from_directive(
                "cw-general",
                "conv-1",
                SpawnBotDirective {
                    name: "Coding Bot".into(),
                    role: "Engineering".into(),
                    instructions: "Write code.".into(),
                    outfit_id: Some("b02".into()),
                    harness: None,
                    model: None,
                },
            )
            .expect("spawn coding bot");
        let coding_id = coding_bot.id;
        let general_conv_2 = state.create_conversation("cw-general", Some("Release prep".into()));
        let coding_conv = state.create_conversation(&coding_id, Some("Fix auth bug".into()));
        let group = state
            .create_bot_group(
                "Core Team".into(),
                vec!["cw-general".into(), coding_id.clone()],
            )
            .expect("group creation should succeed");

        // Right-panel Conversations filter isolates strictly non-group conversations per Bot.
        let general_list: Vec<&str> = state
            .conversations_for_bot("cw-general")
            .into_iter()
            .map(|c| c.id.as_str())
            .collect();
        assert!(general_list.contains(&general_conv.as_str()));
        assert!(general_list.contains(&general_conv_2.as_str()));
        assert!(!general_list.contains(&coding_conv.as_str()));
        assert!(!general_list.contains(&group.active_conversation_id.as_deref().unwrap()));

        let coding_list: Vec<&str> = state
            .conversations_for_bot(&coding_id)
            .into_iter()
            .map(|c| c.id.as_str())
            .collect();
        assert!(coding_list.contains(&coding_initial_conv.id.as_str()));
        assert!(coding_list.contains(&coding_conv.as_str()));

        // Group conversations are scoped strictly to that group.
        let grp_list = state.conversations_for_group(&group.id);
        assert_eq!(grp_list.len(), 1);
        let grp_conv_2 = state
            .create_group_conversation(&group.id)
            .expect("second group thread");
        assert_eq!(state.conversations_for_group(&group.id).len(), 2);
        assert_eq!(state.selected_conversation_id, grp_conv_2);
        assert_eq!(state.active_group_id.as_deref(), Some(group.id.as_str()));
    }

    #[test]
    fn group_turn_target_routing_respects_mentions_orchestrator_and_member_order() {
        let mut state = AppState::bootstrap();
        let (coding_bot, _, _) = state
            .spawn_bot_from_directive(
                "cw-general",
                "conv-1",
                SpawnBotDirective {
                    name: "Coding Bot".into(),
                    role: "Engineering".into(),
                    instructions: "Review diffs.".into(),
                    outfit_id: Some("b02".into()),
                    harness: None,
                    model: None,
                },
            )
            .expect("spawn coding bot");
        let (research_bot, _, _) = state
            .spawn_bot_from_directive(
                "cw-general",
                "conv-1",
                SpawnBotDirective {
                    name: "Research Scout".into(),
                    role: "Research".into(),
                    instructions: "Compare options.".into(),
                    outfit_id: Some("b06".into()),
                    harness: None,
                    model: None,
                },
            )
            .expect("spawn research bot");
        let coding_id = coding_bot.id;
        let research_id = research_bot.id;

        let trio = state
            .create_bot_group(
                "Launch Squad".into(),
                vec![coding_id.clone(), "cw-general".into(), research_id.clone()],
            )
            .expect("trio group");

        // Explicit full-name mention routes directly to that member Bot.
        assert_eq!(
            state
                .resolve_group_turn_target(&trio.id, "@Coding Bot please review the diff")
                .as_deref(),
            Some(coding_id.as_str())
        );
        // Case-insensitive first-word mention also resolves cleanly.
        assert_eq!(
            state
                .resolve_group_turn_target(&trio.id, "Hey @research can you compare options?")
                .as_deref(),
            Some(research_id.as_str())
        );
        // No mention falls back to Orchestrator when present in the group.
        assert_eq!(
            state
                .resolve_group_turn_target(&trio.id, "Plan our sprint priorities")
                .as_deref(),
            Some("cw-general")
        );

        // Group without Orchestrator falls back to its first member Bot and ignores non-members.
        let duo = state
            .create_bot_group(
                "Eng & Research".into(),
                vec![coding_id.clone(), research_id.clone()],
            )
            .expect("duo group");
        assert_eq!(
            state
                .resolve_group_turn_target(&duo.id, "@Eigna should not hijack duo")
                .as_deref(),
            Some(coding_id.as_str())
        );
        assert_eq!(
            state
                .resolve_group_turn_target(&duo.id, &format!("Check @{research_id} findings"))
                .as_deref(),
            Some(research_id.as_str())
        );
    }

    #[test]
    fn cloud_subscribe_url_and_modal_state_transitions() {
        assert_eq!(
            EIGNA_CLOUD_BILLING_URL,
            "https://app.eigna.ai/billing/cloud"
        );
        assert_eq!(
            cloud_subscribe_url(CloudPlanTier::ProCloud),
            "https://app.eigna.ai/billing/cloud?plan=pro_cloud&source=eigna-bots"
        );
        assert_eq!(
            cloud_subscribe_url(CloudPlanTier::TeamPower),
            "https://app.eigna.ai/billing/cloud?plan=team&source=eigna-bots"
        );
        assert_eq!(
            cloud_subscribe_url(CloudPlanTier::FreeLocal),
            "https://app.eigna.ai/billing/cloud?plan=pro_cloud&source=eigna-bots"
        );

        let mut state = AppState::bootstrap();
        assert!(!state.cloud_subscribe_modal_open);
        assert_eq!(state.selected_cloud_plan, CloudPlanTier::ProCloud);
        assert!(state.cloud_subscribe_status.is_none());

        // Opening closes any other popovers and defaults to ProCloud.
        state.user_menu_open = true;
        state.open_cloud_subscribe_modal();
        assert!(state.cloud_subscribe_modal_open);
        assert!(!state.user_menu_open);
        assert_eq!(state.selected_cloud_plan, CloudPlanTier::ProCloud);

        // Plan toggle transitions between ProCloud and TeamPower.
        state.select_cloud_plan(CloudPlanTier::TeamPower);
        assert_eq!(state.selected_cloud_plan, CloudPlanTier::TeamPower);
        state.select_cloud_plan(CloudPlanTier::ProCloud);
        assert_eq!(state.selected_cloud_plan, CloudPlanTier::ProCloud);

        // Escape (`close_all_popovers`) closes the modal and clears transient status.
        state.cloud_subscribe_status =
            Some("Finish checkout in your browser, then click Refresh plan.".into());
        assert!(state.close_all_popovers());
        assert!(!state.cloud_subscribe_modal_open);
        assert!(state.cloud_subscribe_status.is_none());

        // Direct close and synced plan unlock transition cleanly.
        state.cloud_upgrade_notice = Some("Upgrade required".into());
        state.open_cloud_subscribe_modal();
        assert!(!state.apply_synced_cloud_plan(CloudPlanTier::FreeLocal));
        assert!(state.cloud_subscribe_modal_open);
        assert!(state.apply_synced_cloud_plan(CloudPlanTier::ProCloud));
        assert!(!state.cloud_subscribe_modal_open);
        assert!(state.cloud_upgrade_notice.is_none());
        assert_eq!(state.cloud_quota.plan, CloudPlanTier::ProCloud);

        // Explicit close clears open flag cleanly.
        state.open_cloud_subscribe_modal();
        state.close_cloud_subscribe_modal();
        assert!(!state.cloud_subscribe_modal_open);
    }

    #[test]
    fn sync_cloud_plan_from_session_upgrades_preserves_and_downgrades_cleanly() {
        let mut state = AppState::bootstrap();
        assert_eq!(state.cloud_quota.plan, CloudPlanTier::FreeLocal);
        assert!(!state.has_active_cloud_subscription());

        // Upgrade FreeLocal -> Unlimited unlocks Cloud VMs and clears modal/upgrade notice.
        state.cloud_upgrade_notice = Some("Upgrade required".into());
        state.open_cloud_subscribe_modal();
        assert!(state.sync_cloud_plan_from_session(Some(CloudPlanTier::Unlimited)));
        assert_eq!(state.cloud_quota.plan, CloudPlanTier::Unlimited);
        assert!(state.has_active_cloud_subscription());
        assert!(!state.cloud_subscribe_modal_open);
        assert!(state.cloud_upgrade_notice.is_none());

        // Re-syncing Unlimited preserves it without marking a redundant tier change.
        assert!(!state.sync_cloud_plan_from_session(Some(CloudPlanTier::Unlimited)));
        assert_eq!(state.cloud_quota.plan, CloudPlanTier::Unlimited);
        assert!(state.has_active_cloud_subscription());

        // Server omitting cloud_plan (expired or revoked grant) downgrades back to FreeLocal.
        assert!(state.sync_cloud_plan_from_session(None));
        assert_eq!(state.cloud_quota.plan, CloudPlanTier::FreeLocal);
        assert!(!state.has_active_cloud_subscription());

        // Subsequent None stays FreeLocal without redundant state churn.
        assert!(!state.sync_cloud_plan_from_session(None));
        assert_eq!(state.cloud_quota.plan, CloudPlanTier::FreeLocal);
    }

    #[test]
    fn composer_gates_attachments_live_duplex_and_adapts_for_video_models() {
        let mut state = AppState::bootstrap();
        let conv_id = state.selected_conversation_id.clone();

        // Populate Eigna Base (text-only), Eigna Media/Video, and Eigna Duplex Voice models.
        state.models = vec![
            ModelItem {
                hardware: None,
                base_models: Vec::new(),
                id: "eigna-base".into(),
                name: "Eigna Base".into(),
                kind: "base".into(),
                status: "ready".into(),
                version: "v1".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                tier: crate::api::EignaModelTier::Base,
                business: Some("base".into()),
                variant: Some("base".into()),
                pack_kind: None,
                readiness: Some("ready".into()),
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: Some(parse_eigna_model_capabilities(
                    "eigna-base",
                    Some("base"),
                    Some(&serde_json::json!({"image": false, "video": false})),
                )),
            },
            ModelItem {
                hardware: None,
                base_models: Vec::new(),
                id: "studio-video-v1".into(),
                name: "Acme Video".into(),
                kind: "media".into(),
                status: "ready".into(),
                version: "v1".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                tier: crate::api::EignaModelTier::Company,
                business: Some("media".into()),
                variant: None,
                pack_kind: None,
                readiness: Some("ready".into()),
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: None, // Auto-derived dynamically from business="media" & "-video"
            },
            ModelItem {
                id: "eigna-voice-duplex".into(),
                name: "Eigna Duplex".into(),
                kind: "voice".into(),
                status: "ready".into(),
                version: "v1".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                tier: crate::api::EignaModelTier::Company,
                business: Some("voice".into()),
                variant: None,
                pack_kind: None,
                readiness: Some("ready".into()),
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: None,
                hardware: None,
                base_models: Vec::new(),
            },
        ];
        state.engine_accounts.push(EngineAccount {
            id: "acc-claude".into(),
            kind: EngineKind::ClaudeCode,
            label: "Claude Code".into(),
            auth_mode: Some(AuthMode::LocalSubscription),
            endpoint: None,
            model_id: Some("opus".into()),
            discovered_models: vec!["opus".into()],
            has_secret: false,
            created_at: "2026-12-06T00:00:00Z".into(),
            updated_at: "2026-12-06T00:00:00Z".into(),
        });

        // 1. On Eigna Base (text-only), image attachment and live duplex are rejected cleanly.
        let base_caps = state.active_capabilities_for_conversation(&conv_id);
        let img_res = state.stage_attachment_with_capabilities(
            "shot.png".into(),
            "(Binary file)".into(),
            Some("/tmp/shot.png".into()),
            Some("iVBORw0KGgo=".into()),
            &base_caps,
        );
        assert!(img_res.is_err());
        assert!(state.attached_file.is_none());
        assert!(state
            .composer_notice
            .as_deref()
            .unwrap_or("")
            .contains("doesn't accept images"));
        assert!(state.toggle_live_duplex(&base_caps).is_err());
        assert!(!state.live_duplex_active);

        // 2. Switch to Claude Code -> `.mp4` attaches cleanly with AttachmentRoute::ViaTools.
        state.set_conversation_engine(&conv_id, Some("acc-claude".into()), Some("opus".into()));
        let claude_caps = state.active_capabilities_for_conversation(&conv_id);
        assert_eq!(
            state.stage_attachment_with_capabilities(
                "demo.mp4".into(),
                "(Binary file)".into(),
                Some("/tmp/demo.mp4".into()),
                None,
                &claude_caps,
            ),
            Ok(AttachmentRoute::ViaTools)
        );
        assert_eq!(
            state.attached_file_meta.as_ref().map(|m| m.route),
            Some(AttachmentRoute::ViaTools)
        );

        // 3. Switch back to text-only Eigna Base -> incompatible `.mp4` is cleared automatically!
        state.set_conversation_engine(&conv_id, None, Some("eigna-base".into()));
        assert!(state.attached_file.is_none());
        assert!(state.composer_notice.is_some());

        // 4. Switch to Acme Video -> defaults to Video mode, accepts reference PNG, updates placeholder!
        state.set_conversation_engine(&conv_id, None, Some("studio-video-v1".into()));
        let video_caps = state.active_capabilities_for_conversation(&conv_id);
        assert!(video_caps.video_gen && video_caps.image_gen && video_caps.image_in);
        assert_eq!(
            state.effective_media_mode(&video_caps),
            Some(MediaGenMode::Video)
        );
        assert_eq!(
            state.composer_placeholder_for_conversation(&conv_id),
            "Describe the video you want to generate..."
        );
        assert_eq!(
            state.stage_attachment_with_capabilities(
                "frame.png".into(),
                "(Binary)".into(),
                Some("/tmp/frame.png".into()),
                Some("iVBORw0KGgo=".into()),
                &video_caps,
            ),
            Ok(AttachmentRoute::Direct)
        );
        assert_eq!(
            state
                .attached_file_meta
                .as_ref()
                .and_then(|m| m.reference_image_b64.as_deref()),
            Some("iVBORw0KGgo=")
        );
        state.media_gen_mode = MediaGenMode::Image;
        assert_eq!(
            state.composer_placeholder_for_conversation(&conv_id),
            "Describe the image you want to generate..."
        );

        // 5. Switch to Eigna Duplex Voice -> Live Duplex toggle succeeds; switching away disables it.
        state.set_conversation_engine(&conv_id, None, Some("eigna-voice-duplex".into()));
        let duplex_caps = state.active_capabilities_for_conversation(&conv_id);
        assert_eq!(state.toggle_live_duplex(&duplex_caps), Ok(true));
        assert!(state.live_duplex_active);
        state.set_conversation_engine(&conv_id, Some("acc-claude".into()), Some("opus".into()));
        assert!(!state.live_duplex_active);
    }

    #[test]
    fn enforces_fail_closed_consent_and_reference_video_for_motion_and_swap_modes() {
        let mut state = AppState::bootstrap();
        let conv_id = state.selected_conversation_id.clone();
        assert!(!state.performer_consent_confirmed);
        assert!(state.keep_source_audio);

        state.models = vec![
            ModelItem {
                hardware: None,
                base_models: Vec::new(),
                id: "studio-media-v2".into(),
                name: "Studio Media Video".into(),
                kind: "media".into(),
                status: "ready".into(),
                version: "v2".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                tier: crate::api::EignaModelTier::Company,
                business: Some("media".into()),
                variant: None,
                pack_kind: None,
                readiness: Some("ready".into()),
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: Some(parse_eigna_model_capabilities(
                    "studio-media-v2",
                    Some("media"),
                    Some(&serde_json::json!({
                        "video_generation": true,
                        "image_generation": true,
                        "image_input": true,
                        "video_edit": true
                    })),
                )),
            },
            ModelItem {
                id: "eigna-base".into(),
                name: "Eigna Base".into(),
                kind: "base".into(),
                status: "ready".into(),
                version: "v1".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                tier: crate::api::EignaModelTier::Base,
                business: Some("base".into()),
                variant: Some("base".into()),
                pack_kind: None,
                readiness: Some("ready".into()),
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: Some(ModelCapabilities::text_only()),
                hardware: None,
                base_models: Vec::new(),
            },
        ];

        state.set_conversation_engine(&conv_id, None, Some("studio-media-v2".into()));
        let caps = state.active_capabilities_for_conversation(&conv_id);
        assert!(caps.video_edit);

        // Motion mode fails closed without a reference video.
        state.media_gen_mode = MediaGenMode::Motion;
        assert_eq!(
            state.effective_media_mode(&caps),
            Some(MediaGenMode::Motion)
        );
        assert!(state
            .composer_placeholder_for_conversation(&conv_id)
            .contains("Maya"));
        let err_missing_video = state.validate_video_edit_submission(&caps).unwrap_err();
        assert!(err_missing_video.contains("driving reference video"));

        // Attaching a reference video still fails closed until consent is explicitly confirmed.
        state.stage_reference_video(
            "take1.mp4".into(),
            "/tmp/take1.mp4".into(),
            "AAAAHGZ0eXBpc29t".into(),
        );
        assert!(!state.performer_consent_confirmed);
        let err_missing_consent = state.validate_video_edit_submission(&caps).unwrap_err();
        assert!(err_missing_consent.contains("performer consent"));

        // Confirming consent unlocks Motion and Swap modes.
        state.performer_consent_confirmed = true;
        assert!(state.validate_video_edit_submission(&caps).is_ok());
        state.media_gen_mode = MediaGenMode::Swap;
        assert_eq!(state.effective_media_mode(&caps), Some(MediaGenMode::Swap));
        assert!(state.validate_video_edit_submission(&caps).is_ok());

        // Staging a new clip resets performer consent (fail-closed across clips).
        state.stage_reference_video(
            "take2.webm".into(),
            "/tmp/take2.webm".into(),
            "GkXfoQ==".into(),
        );
        assert!(!state.performer_consent_confirmed);
        assert!(state.validate_video_edit_submission(&caps).is_err());

        // Switching to a text-only model clears the reference video and consent automatically.
        state.performer_consent_confirmed = true;
        state.set_conversation_engine(&conv_id, None, Some("eigna-base".into()));
        assert!(state.ref_video_b64.is_none());
        assert!(state.ref_video_name.is_none());
        assert!(state.ref_video_path.is_none());
        assert!(!state.performer_consent_confirmed);
    }

    #[test]
    fn clipboard_image_staging_clearing_user_message_compat_and_lazy_video_preview_update() {
        let mut state = AppState::bootstrap();
        let conv_id = state.selected_conversation_id.clone();
        state.models = vec![
            ModelItem {
                id: "eigna-base".into(),
                name: "Eigna Base".into(),
                kind: "general".into(),
                status: "ready".into(),
                version: "v1".into(),
                auto_learning_units: 0,
                auto_learning_target: 50,
                tier: crate::api::EignaModelTier::Base,
                business: None,
                variant: None,
                pack_kind: None,
                readiness: Some("ready".into()),
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: None,
                hardware: None,
                base_models: Vec::new(),
            },
            ModelItem {
                hardware: None,
                base_models: Vec::new(),
                id: "studio-video-v1".into(),
                name: "Studio Video".into(),
                kind: "media".into(),
                status: "ready".into(),
                version: "v1".into(),
                auto_learning_units: 0,
                auto_learning_target: 50,
                tier: crate::api::EignaModelTier::Company,
                business: Some("media".into()),
                variant: None,
                pack_kind: None,
                readiness: Some("ready".into()),
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: Some(crate::engines::parse_eigna_model_capabilities(
                    "studio-video-v1",
                    Some("media"),
                    None,
                )),
            },
        ];

        let tmp =
            std::env::temp_dir().join(format!("eigna-state-paste-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let img = image::RgbaImage::from_pixel(24, 24, image::Rgba([60, 140, 220, 255]));
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut png_bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        let prepared = crate::clipboard_media::prepare_and_save_pasted_image(
            &png_bytes,
            Some("image/png"),
            Some("portrait.png"),
            &tmp,
        )
        .unwrap();

        // 1. Pasting on a text-only model STILL populates visual preview immediately.
        let base_caps = state.active_capabilities_for_conversation(&conv_id);
        state.stage_pasted_image(prepared.clone(), &base_caps);
        assert!(state.has_composer_attachment());
        assert_eq!(state.ref_image_path.as_ref(), Some(&prepared.path));
        assert_eq!(state.ref_image_name.as_deref(), Some("portrait.png"));
        assert_eq!(
            state.ref_image_b64.as_deref(),
            Some(prepared.reference_image_b64.as_str())
        );
        assert!(state.composer_notice.is_some());

        // 2. Switching to Studio Video preserves the pasted photo and clears the text-only notice.
        state.set_conversation_engine(&conv_id, None, Some("studio-video-v1".into()));
        assert_eq!(state.ref_image_path.as_ref(), Some(&prepared.path));
        assert_eq!(
            state.ref_image_b64.as_deref(),
            Some(prepared.reference_image_b64.as_str())
        );
        assert!(state.composer_notice.is_none());

        // 3. Clearing the preview removes both `ref_image_*` and `attached_file*`.
        state.clear_attachment();
        assert!(!state.has_composer_attachment());
        assert!(state.ref_image_path.is_none());
        assert!(state.ref_image_name.is_none());
        assert!(state.ref_image_b64.is_none());
        assert!(state.attached_file.is_none());
        assert!(state.attached_file_meta.is_none());

        // 4. Re-stage and append a user message preserving `attached_image_paths`.
        let video_caps = state.active_capabilities_for_conversation(&conv_id);
        state.stage_pasted_image(prepared.clone(), &video_caps);
        let msg = crate::views::chat::append_user_message_with_images(
            &mut state,
            "Generate a 3s video of Maya",
            vec![prepared.path.to_string_lossy().to_string()],
        )
        .expect("user message appended");
        assert_eq!(
            msg.attached_image_paths,
            vec![prepared.path.to_string_lossy().to_string()]
        );

        // 5. Existing serialized ChatMessage JSON without `attached_image_paths` deserializes cleanly.
        let legacy_json = r#"{
            "id": "m-legacy",
            "role": "user",
            "content": "Hello from v0.8.1",
            "timestamp": "Yesterday"
        }"#;
        let legacy_msg: ChatMessage = serde_json::from_str(legacy_json).expect("legacy chat msg");
        assert!(legacy_msg.attached_image_paths.is_empty());

        // 6. Lazy video preview update populates poster and frames on an existing generated video message.
        state.push_message(
            &conv_id,
            ChatMessage {
                id: "m-vid-legacy".into(),
                role: "assistant".into(),
                content: "Generated 9:16 · 3s video.".into(),
                timestamp: "Now".into(),
                engine_label: Some("Studio Video".into()),
                routing_receipt: Some("Studio Video · Video".into()),
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: Some(crate::api::GeneratedMediaAsset {
                    kind: crate::api::GeneratedMediaKind::Video,
                    path: "/tmp/studio.mp4".into(),
                    size: "480x832".into(),
                    seconds: Some(3),
                    prompt: "Maya".into(),
                    model_id: "studio-video-v1".into(),
                    poster_path: None,
                    preview_frames: Vec::new(),
                }),
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        );
        assert!(state.update_generated_video_preview(
            "m-vid-legacy",
            Some("/tmp/studio-poster.jpg".into()),
            vec!["/tmp/f01.jpg".into(), "/tmp/f02.jpg".into()],
        ));
        let updated = state
            .messages_for(&conv_id)
            .iter()
            .find(|m| m.id == "m-vid-legacy")
            .unwrap();
        let asset = updated.generated_media.as_ref().unwrap();
        assert_eq!(asset.poster_path.as_deref(), Some("/tmp/studio-poster.jpg"));
        assert_eq!(asset.preview_frames.len(), 2);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn apply_synced_eigna_models_migrates_stale_pins_and_preserves_valid_and_external_harnesses() {
        let make_model = |id: &str,
                          name: &str,
                          tier: crate::api::EignaModelTier,
                          kind: &str,
                          caps: Option<ModelCapabilities>| ModelItem {
            id: id.into(),
            name: name.into(),
            version: "v2.1".into(),
            status: "ready".into(),
            auto_learning_units: 0,
            auto_learning_target: 100,
            tier,
            kind: kind.into(),
            variant: None,
            business: Some(kind.into()),
            pack_kind: Some(kind.into()),
            readiness: Some("ready".into()),
            missing: Vec::new(),
            serving_state: None,
            protocol_uri: None,
            capabilities: caps,
            hardware: None,
            base_models: Vec::new(),
        };

        let video_caps = ModelCapabilities {
            text_in: true,
            text_out: true,
            image_in: true,
            video_in_native: false,
            video_via_tools: false,
            audio_file_in: false,
            audio_duplex_live: false,
            image_gen: true,
            video_gen: true,
            video_edit: true,
            tools: false,
        };

        let mut state = AppState::bootstrap();
        state.models = vec![
            make_model(
                DEFAULT_EIGNA_MODEL_ID,
                "Eigna Base",
                crate::api::EignaModelTier::Base,
                "base",
                Some(ModelCapabilities::text_only()),
            ),
            make_model(
                "studio-video-v2",
                "Studio Video v2",
                crate::api::EignaModelTier::Company,
                "media",
                Some(video_caps.clone()),
            ),
        ];
        state.selected_model_id = Some("studio-video-v2".into());

        // Add external harness accounts (Claude Code, Codex, Antigravity) plus Eigna account.
        for (id, kind, model) in [
            (
                EIGNA_ACCOUNT_ENGINE_ID,
                EngineKind::Eigna,
                "studio-video-v2",
            ),
            ("acc-claude", EngineKind::ClaudeCode, "claude-opus-4-6"),
            ("acc-codex", EngineKind::Codex, "gpt-5.4"),
            ("acc-agy", EngineKind::Antigravity, "gemini-3-pro"),
        ] {
            state.upsert_engine_account(EngineAccount {
                id: id.into(),
                kind,
                label: id.into(),
                auth_mode: Some(AuthMode::ApiKey),
                endpoint: None,
                model_id: Some(model.into()),
                discovered_models: vec![model.into()],
                has_secret: true,
                created_at: "Now".into(),
                updated_at: "Now".into(),
            });
        }

        let add_bot = |st: &mut AppState, id: &str, name: &str| {
            let mut cw = st.coworkers[0].clone();
            cw.id = id.into();
            cw.name = name.into();
            cw.model_id = None;
            cw.harness_id = None;
            st.coworkers.push(cw);
            id.to_string()
        };

        // Bot 1: Eigna Bot pinned to retired `studio-video-v2` + conversation pinned to `studio-video-v2`.
        let video_bot_id = add_bot(&mut state, "cw-video-maker", "Video Maker");
        state.set_coworker_engine(&video_bot_id, None, Some("studio-video-v2".into()));
        let video_conv = state.create_conversation(&video_bot_id, Some("Launch Reel".into()));
        state.set_conversation_engine(&video_conv, None, Some("studio-video-v2".into()));

        // Bot 2: Eigna Bot pinned to valid `eigna-base` (must NOT be altered).
        let base_bot_id = add_bot(&mut state, "cw-writer", "Writer");
        state.set_coworker_engine(&base_bot_id, None, Some(DEFAULT_EIGNA_MODEL_ID.into()));
        let base_conv = state.create_conversation(&base_bot_id, Some("Spec".into()));
        state.set_conversation_engine(&base_conv, None, Some(DEFAULT_EIGNA_MODEL_ID.into()));

        // Bot 3: Eigna Bot pinned to renamed retired video model (no shared prefix -> capability fallback).
        let renamed_video_bot_id = add_bot(&mut state, "cw-legacy-reel", "Legacy Reel");
        state.set_coworker_engine(&renamed_video_bot_id, None, Some("legacy-video-v1".into()));

        // Bots 4-6: External harnesses (Claude Code, Codex, Antigravity) must NEVER be altered.
        let claude_bot_id = add_bot(&mut state, "cw-claude-dev", "Claude Dev");
        state.set_coworker_engine(
            &claude_bot_id,
            Some("acc-claude".into()),
            Some("claude-opus-4-6".into()),
        );
        let claude_conv = state.create_conversation(&claude_bot_id, Some("PR Review".into()));
        state.set_conversation_engine(
            &claude_conv,
            Some("acc-claude".into()),
            Some("claude-opus-4-6".into()),
        );

        let codex_bot_id = add_bot(&mut state, "cw-codex-dev", "Codex Dev");
        state.set_coworker_engine(
            &codex_bot_id,
            Some("acc-codex".into()),
            Some("gpt-5.4".into()),
        );

        let agy_bot_id = add_bot(&mut state, "cw-agy-dev", "AGY Dev");
        state.set_coworker_engine(
            &agy_bot_id,
            Some("acc-agy".into()),
            Some("gemini-3-pro".into()),
        );

        // Select the retired video conversation right before sync and force a stale composer state.
        state.route = Route::Chat;
        state.selected_coworker_id = video_bot_id.clone();
        state.selected_conversation_id = video_conv.clone();
        state.media_gen_mode = MediaGenMode::Image;
        state.composer_media_mode_dismissed = true;

        // Fresh `/v1/models` sync replaces `studio-video-v2` with `studio-video-v2.1`.
        let synced = vec![
            make_model(
                DEFAULT_EIGNA_MODEL_ID,
                "Eigna Base",
                crate::api::EignaModelTier::Base,
                "base",
                Some(ModelCapabilities::text_only()),
            ),
            make_model(
                "studio-video-v2.1",
                "Studio Video v2.1",
                crate::api::EignaModelTier::Company,
                "media",
                Some(video_caps.clone()),
            ),
        ];

        let migrated = state.apply_synced_eigna_models(synced.clone());
        assert!(
            migrated >= 4,
            "expected workspace, video bot, legacy video bot, and video conversation to migrate: {migrated}"
        );

        // 1. Stale `studio-video-v2` migrated to `studio-video-v2.1` everywhere.
        assert_eq!(
            state.selected_model_id.as_deref(),
            Some("studio-video-v2.1")
        );
        assert_eq!(
            state.coworker_selected_model_id(&video_bot_id),
            Some("studio-video-v2.1")
        );
        assert_eq!(
            state
                .coworker_by_id(&video_bot_id)
                .and_then(|c| c.model_id.as_deref()),
            Some("studio-video-v2.1")
        );
        assert_eq!(
            state
                .conversation_by_id(&video_conv)
                .and_then(|c| c.model_override.as_deref()),
            Some("studio-video-v2.1")
        );
        assert_eq!(
            state.resolved_model_id_for_conversation(&video_conv),
            "studio-video-v2.1"
        );
        assert_eq!(
            state
                .engine_accounts
                .iter()
                .find(|a| a.id == EIGNA_ACCOUNT_ENGINE_ID)
                .and_then(|a| a.model_id.as_deref()),
            Some("studio-video-v2.1")
        );

        // 2. Composer capabilities re-synced immediately after migration.
        assert_eq!(state.media_gen_mode, MediaGenMode::Video);
        assert!(!state.composer_media_mode_dismissed);

        // 3. Capability fallback migrated `legacy-video-v1` to video-capable `studio-video-v2.1`.
        assert_eq!(
            state.coworker_selected_model_id(&renamed_video_bot_id),
            Some("studio-video-v2.1")
        );

        // 4. Valid pinned models (`eigna-base` and already-upgraded `studio-video-v2.1`) stay untouched.
        assert_eq!(
            state.coworker_selected_model_id(&base_bot_id),
            Some(DEFAULT_EIGNA_MODEL_ID)
        );
        assert_eq!(
            state
                .conversation_by_id(&base_conv)
                .and_then(|c| c.model_override.as_deref()),
            Some(DEFAULT_EIGNA_MODEL_ID)
        );
        assert_eq!(
            state.apply_synced_eigna_models(synced),
            0,
            "re-syncing identical active models must be a no-op"
        );

        // 5. External harness bots & conversations are never modified.
        assert_eq!(
            state.coworker_selected_model_id(&claude_bot_id),
            Some("claude-opus-4-6")
        );
        assert_eq!(
            state
                .conversation_by_id(&claude_conv)
                .and_then(|c| c.model_override.as_deref()),
            Some("claude-opus-4-6")
        );
        assert_eq!(
            state.coworker_selected_model_id(&codex_bot_id),
            Some("gpt-5.4")
        );
        assert_eq!(
            state.coworker_selected_model_id(&agy_bot_id),
            Some("gemini-3-pro")
        );

        // 6. Empty synced model list never wipes existing pins.
        assert_eq!(state.apply_synced_eigna_models(Vec::new()), 0);
        assert_eq!(
            state.selected_model_id.as_deref(),
            Some("studio-video-v2.1")
        );
        assert_eq!(
            state.coworker_selected_model_id(&video_bot_id),
            Some("studio-video-v2.1")
        );
    }

    #[test]
    fn active_cloud_plan_badge_label_shows_paid_and_unlimited_tiers_and_hides_free_local() {
        assert_eq!(
            active_cloud_plan_badge_label(CloudPlanTier::FreeLocal),
            None
        );
        assert_eq!(
            active_cloud_plan_badge_label(CloudPlanTier::ProCloud),
            Some("Pro Cloud")
        );
        assert_eq!(
            active_cloud_plan_badge_label(CloudPlanTier::TeamPower),
            Some("Team")
        );
        assert_eq!(
            active_cloud_plan_badge_label(CloudPlanTier::EnterpriseSwiss),
            Some("Enterprise")
        );
        assert_eq!(
            active_cloud_plan_badge_label(CloudPlanTier::Unlimited),
            Some("Unlimited")
        );
    }

    #[test]
    fn apply_synced_eigna_session_refreshes_unlimited_plan_and_preserves_company_id() {
        let mut state = AppState::bootstrap();
        state.eigna_account = Some(EignaAccount {
            user_id: "usr-1".into(),
            email: "alex@example.com".into(),
            name: Some("Alex".into()),
            org_id: "org-1".into(),
            org_slug: "eigna".into(),
            org_name: "Eigna".into(),
            org_logo_url: None,
            role: "owner".into(),
            approved: true,
            company_id: Some("comp-99".into()),
            memberships: Vec::new(),
        });
        assert_eq!(state.cloud_quota.plan, CloudPlanTier::FreeLocal);

        let refreshed = EignaAccount {
            user_id: "usr-1".into(),
            email: "alex@example.com".into(),
            name: Some("Alex".into()),
            org_id: "org-1".into(),
            org_slug: "eigna".into(),
            org_name: "Eigna".into(),
            org_logo_url: None,
            role: "owner".into(),
            approved: true,
            company_id: None,
            memberships: Vec::new(),
        };
        let (acc_changed, plan_changed) =
            state.apply_synced_eigna_session(refreshed, Some(CloudPlanTier::Unlimited));
        assert!(!acc_changed);
        assert!(plan_changed);
        assert_eq!(state.cloud_quota.plan, CloudPlanTier::Unlimited);
        assert_eq!(
            state
                .eigna_account
                .as_ref()
                .and_then(|a| a.company_id.as_deref()),
            Some("comp-99")
        );
    }

    #[test]
    fn cybersecurity_model_blocks_cloud_vm_fail_closed_while_security_and_media_stay_allowed() {
        use crate::api::EignaModelTier;
        use crate::cloud_vms::{CloudVmRemotePowerState, CloudVmView};

        let mut state = AppState::bootstrap();
        state.cloud_quota = CloudQuotaSnapshot::for_plan(CloudPlanTier::Unlimited);
        state.models = vec![
            ModelItem {
                id: "mod-cyber".into(),
                name: "Red Team Offensive".into(),
                kind: "cybersecurity".into(),
                status: "ready".into(),
                version: "v1".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                tier: EignaModelTier::Company,
                business: None,
                variant: None,
                pack_kind: Some("cybersecurity".into()),
                readiness: None,
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: None,
                hardware: None,
                base_models: Vec::new(),
            },
            ModelItem {
                id: "mod-defense".into(),
                name: "Defensive Security".into(),
                kind: "security".into(),
                status: "ready".into(),
                version: "v1".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                tier: EignaModelTier::Company,
                business: None,
                variant: None,
                pack_kind: Some("security".into()),
                readiness: None,
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: None,
                hardware: None,
                base_models: Vec::new(),
            },
            ModelItem {
                id: "mod-media".into(),
                name: "Roman Video".into(),
                kind: "media".into(),
                status: "ready".into(),
                version: "v2".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                tier: EignaModelTier::Company,
                business: None,
                variant: None,
                pack_kind: Some("media".into()),
                readiness: None,
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: None,
                hardware: None,
                base_models: Vec::new(),
            },
        ];

        // Pin offensive cybersecurity model -> switching to Eigna Cloud fails closed!
        state.set_coworker_engine("cw-general", None, Some("mod-cyber".into()));
        assert!(coworker_uses_cybersecurity_model(&state, "cw-general"));
        let err = state
            .set_coworker_runtime_mode("cw-general", SandboxRuntimeMode::EignaCloud)
            .unwrap_err();
        assert!(matches!(err, QuotaError::ModelKindLocalOnly { .. }));
        assert_eq!(err.to_string(), CYBERSECURITY_CLOUD_BLOCKED_MSG);
        assert_eq!(
            state.coworker_runtime_mode("cw-general"),
            SandboxRuntimeMode::LocalFree
        );

        // Pin defensive security model -> Eigna Cloud IS allowed!
        state.set_coworker_engine("cw-general", None, Some("mod-defense".into()));
        assert!(!coworker_uses_cybersecurity_model(&state, "cw-general"));
        assert!(state
            .set_coworker_runtime_mode("cw-general", SandboxRuntimeMode::EignaCloud)
            .is_ok());
        assert_eq!(
            state.coworker_runtime_mode("cw-general"),
            SandboxRuntimeMode::EignaCloud
        );

        // Switching an already-Cloud Bot onto a cybersecurity model auto-demotes it to LocalFree!
        state.set_coworker_engine("cw-general", None, Some("mod-cyber".into()));
        assert_eq!(
            state.coworker_runtime_mode("cw-general"),
            SandboxRuntimeMode::LocalFree
        );

        // Pin media model -> Eigna Cloud IS allowed and reconciles live Cloud VM power state!
        state.set_coworker_engine("cw-general", None, Some("mod-media".into()));
        assert!(state
            .set_coworker_runtime_mode("cw-general", SandboxRuntimeMode::EignaCloud)
            .is_ok());
        let changed = state.apply_synced_cloud_vms(vec![CloudVmView {
            vm_id: "vm-1".into(),
            bot_id: "cw-general".into(),
            region: "eu".into(),
            runtime: "isolated_microvm".into(),
            power_state: CloudVmRemotePowerState::Awake,
            idle_auto_pause_secs: 300,
            last_activity_at: "2026-12-07T03:30:00Z".into(),
            created_at: "2026-12-07T03:20:00Z".into(),
            updated_at: "2026-12-07T03:30:00Z".into(),
        }]);
        assert!(changed);
        assert_eq!(
            state.coworker_cloud_status("cw-general"),
            CloudVmPowerState::Awake
        );
    }

    #[test]
    fn session_expired_flag_clears_on_sign_in_and_session_sync_without_losing_bots() {
        let mut state = AppState::bootstrap();
        assert!(!state.session_expired);
        state.coworkers.push(CoWorker {
            id: "cw-video".into(),
            name: "Video maker".into(),
            role: "Video".into(),
            status: "idle".into(),
            responsibilities: vec!["Make videos".into()],
            ownerless: false,
            outfit_id: Some("b04".into()),
            custom_avatar_b64: None,
            system_prompt: None,
            model_id: None,
            harness_id: None,
            reasoning_effort: ReasoningEffort::Medium,
            speed_tier: SpeedTier::Standard,
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: None,
            is_orchestrator: false,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        });

        let account = EignaAccount {
            user_id: "usr-1".into(),
            email: "alex@example.com".into(),
            name: Some("Alex".into()),
            org_id: "org-1".into(),
            org_slug: "eigna".into(),
            org_name: "Eigna".into(),
            org_logo_url: None,
            role: "owner".into(),
            approved: true,
            company_id: None,
            memberships: Vec::new(),
        };

        // Mark expired on 401 -> immediately locks workspace on mandatory Sign-In gate,
        // and in-place apply_eigna_sign_in clears flag, unlocks Home, and keeps all Bots!
        state.apply_eigna_sign_in(account.clone(), Vec::new());
        assert!(state.is_hq_approved());
        state.route = Route::Home;
        state.user_menu_open = true;
        state.playing_video_msg_id = Some("m-vid".into());

        state.mark_eigna_session_expired(None);
        assert!(state.session_expired);
        assert!(!state.is_hq_approved());
        assert_eq!(state.route, Route::Onboarding);
        assert!(!state.user_menu_open);
        assert!(state.playing_video_msg_id.is_none());

        state.apply_eigna_sign_in(account.clone(), Vec::new());
        assert!(!state.session_expired);
        assert!(state.is_hq_approved());
        assert!(state.coworker_by_id("cw-video").is_some());

        // Setting session_expired = true directly MUST also fail-closed is_hq_approved().
        state.session_expired = true;
        assert!(!state.is_hq_approved());
        state.apply_synced_eigna_session(account, Some(CloudPlanTier::Unlimited));
        assert!(!state.session_expired);
        assert!(state.is_hq_approved());
        assert_eq!(state.cloud_quota.plan, CloudPlanTier::Unlimited);
    }

    #[test]
    fn mandatory_login_gate_locks_fresh_missing_cookie_and_401_while_allowing_offline_valid_session(
    ) {
        // 1. Fresh state (eigna_account: None) -> strictly locked on Sign-In gate.
        let mut fresh = AppState::bootstrap();
        fresh.hydrate_startup_auth(false, false);
        assert!(!fresh.is_hq_approved());
        assert!(!fresh.session_expired);
        assert_eq!(fresh.route, Route::Onboarding);

        let approved_account = EignaAccount {
            user_id: "usr-alex".into(),
            email: "alex@acme.example".into(),
            name: Some("Alex".into()),
            org_id: "org-personal".into(),
            org_slug: "acme-studio".into(),
            org_name: "Acme Studio".into(),
            org_logo_url: None,
            role: "owner".into(),
            approved: true,
            company_id: Some("co-1".into()),
            memberships: Vec::new(),
        };

        // 2. Cached approved account + valid receipt + MISSING session_cookie -> LOCKS on Sign-In!
        let mut missing_cookie = AppState::bootstrap();
        missing_cookie.eigna_account = Some(approved_account.clone());
        missing_cookie.onboarding_completed = true;
        missing_cookie.route = Route::Home;
        missing_cookie.hydrate_startup_auth(true, false);
        assert!(!missing_cookie.is_hq_approved());
        assert!(missing_cookie.session_expired);
        assert_eq!(missing_cookie.route, Route::Onboarding);

        // 3. Cached approved account + live session_cookie + valid receipt -> unlocks for offline use.
        let mut offline_ok = AppState::bootstrap();
        offline_ok.eigna_account = Some(approved_account.clone());
        offline_ok.route = Route::Home;
        offline_ok.hydrate_startup_auth(true, true);
        assert!(offline_ok.is_hq_approved());
        assert!(!offline_ok.session_expired);
        assert_eq!(offline_ok.route, Route::Home);

        // 4. Genuine offline network error does NOT satisfy is_eigna_session_expired_error -> stays unlocked!
        assert!(!crate::api::is_eigna_session_expired_error(
            "dns error: failed to lookup address information"
        ));
        assert!(!crate::api::is_eigna_session_expired_error(
            "Eigna session returned an error (HTTP 503)."
        ));
        assert!(offline_ok.is_hq_approved());

        // 5. Receiving 401 Unauthorized -> immediately locks back to mandatory Sign-In gate.
        assert!(crate::api::is_eigna_session_expired_error(
            "GET /v1/bots/sync failed (HTTP 401)"
        ));
        offline_ok.mark_eigna_session_expired(None);
        assert!(!offline_ok.is_hq_approved());
        assert!(offline_ok.session_expired);
        assert_eq!(offline_ok.route, Route::Onboarding);

        // 6. Completing fresh Eigna sign-in handoff -> clears session_expired and unlocks Home.
        offline_ok.apply_eigna_sign_in(approved_account, Vec::new());
        assert!(offline_ok.is_hq_approved());
        assert!(!offline_ok.session_expired);
    }

    #[test]
    fn live_bot_directives_emit_running_delegations_enforce_cycles_and_flag_bot_sync() {
        let mut state = AppState::bootstrap();
        // Orchestrator spawns a new Bot via directive -> flags bot_sync!
        let orch_id = state.coworkers[0].id.clone();
        let orch_conv = state.conversations[0].id.clone();

        let root_policy = BotAcpDelegationPolicy::root(&orch_id);
        let (spawn_events, spawn_delegations) = state
            .process_bot_response_directives_with_delegations(
                &orch_id,
                &orch_conv,
                r#"Spawning a specialist now. [SPAWN_BOT: {"name": "Security Scout", "role": "Defensive Security", "instructions": "Audit TLS and headers."}]"#,
                &root_policy,
            );
        assert_eq!(spawn_delegations.len(), 1);
        assert_eq!(spawn_delegations[0].to_bot_name, "Security Scout");
        assert_eq!(spawn_delegations[0].message, "Audit TLS and headers.");
        assert!(directives_require_bots_sync(&spawn_events));
        assert!(spawn_events
            .iter()
            .any(|ev| ev.kind == HandoffKind::BotSpawned && ev.status == HandoffStatus::Running));

        let scout_id = state
            .coworkers
            .iter()
            .find(|c| c.name == "Security Scout")
            .unwrap()
            .id
            .clone();

        // Group creation via directive ALSO flags bot_sync!
        let (group_events, _) = state.process_bot_response_directives_with_delegations(
            &orch_id,
            &orch_conv,
            &format!(
                r#"[CREATE_GROUP: {{"name": "Security Squad", "members": ["{}", "Security Scout"]}}]"#,
                state.coworkers[0].name
            ),
            &root_policy,
        );
        assert!(directives_require_bots_sync(&group_events));
        assert!(group_events
            .iter()
            .any(|ev| ev.kind == HandoffKind::GroupCreated));

        // Direct chat system prompt includes workspace teammates and [ASK_BOT: ...] directive!
        let sys_prompt = state
            .build_bot_system_prompt(&orch_id, None, &[], true, true)
            .unwrap();
        assert!(sys_prompt.contains("Security Scout (Defensive Security)"));
        assert!(sys_prompt.contains("[ASK_BOT:"));
        assert!(sys_prompt.contains("[CLOUD_EXEC:"));

        // Live [ASK_BOT: ...] delegation emits Running handoff with ACP eigna:// transport badge.
        let (b2b_events, planned) = state.process_bot_response_directives_with_delegations(
            &orch_id,
            &orch_conv,
            r#"Asking Security Scout. [ASK_BOT: {"to": "Security Scout", "message": "Verify PQ-TLS"}]"#,
            &root_policy,
        );
        assert!(!directives_require_bots_sync(&b2b_events));
        assert_eq!(b2b_events.len(), 1);
        assert_eq!(b2b_events[0].kind, HandoffKind::BotToBot);
        assert_eq!(b2b_events[0].status, HandoffStatus::Running);
        assert_eq!(
            b2b_events[0].transport_label.as_deref(),
            Some(format!("ACP · eigna://bot/{scout_id}").as_str())
        );
        assert_eq!(planned.len(), 1);
        assert_eq!(planned[0].to_bot_id, scout_id);

        // Attach & update handoff to Completed with elapsed ms.
        state.attach_handoff_to_conversation(&orch_conv, b2b_events[0].clone());
        let updated = state.update_handoff_in_conversation(
            &orch_conv,
            &b2b_events[0].id,
            HandoffStatus::Completed,
            Some("PQ-TLS verified cleanly.".into()),
            Some(format!("ACP · eigna://bot/{scout_id}")),
            Some(240),
        );
        assert!(updated);
        let stored = state
            .messages_for(&orch_conv)
            .last()
            .unwrap()
            .handoffs
            .iter()
            .find(|h| h.id == b2b_events[0].id)
            .unwrap();
        assert_eq!(stored.status, HandoffStatus::Completed);
        assert_eq!(stored.elapsed_ms, Some(240));
        assert_eq!(stored.summary, "PQ-TLS verified cleanly.");

        // Cycle guard: Security Scout trying to delegate back to orchestrator emits PolicyRefused!
        let next_policy = match root_policy.evaluate(&orch_id, &scout_id, "Security Scout") {
            BotAcpDelegationDecision::Allow { next_policy } => next_policy,
            other => panic!("expected Allow, got {other:?}"),
        };
        let (cycle_events, cycle_planned) = state.process_bot_response_directives_with_delegations(
            &scout_id,
            &orch_conv,
            &format!(
                r#"[ASK_BOT: {{"to": "{}", "message": "Bounce back"}}]"#,
                state.coworkers[0].name
            ),
            &next_policy,
        );
        assert!(cycle_planned.is_empty());
        assert_eq!(cycle_events.len(), 1);
        assert_eq!(cycle_events[0].kind, HandoffKind::PolicyRefused);
        assert_eq!(cycle_events[0].status, HandoffStatus::Refused);
        assert_eq!(
            cycle_events[0].transport_label.as_deref(),
            Some("ACP · Guard")
        );
    }

    #[test]
    fn sidebar_bot_host_tag_and_terminal_history_work_cleanly() {
        let cloud_tag = sidebar_bot_host_tag(
            &BotDevicePlacement {
                label: "Eigna Cloud".into(),
                device_id: None,
                online: true,
                is_cloud_vm: true,
                is_current_device: false,
                transport: crate::devices::DeviceTransport::PqGatewayRelay,
            },
            CloudVmPowerState::Awake,
        );
        assert_eq!(cloud_tag.label, "Eigna Cloud");
        assert!(cloud_tag.is_cloud && cloud_tag.is_online);

        let sleeping_cloud = sidebar_bot_host_tag(
            &BotDevicePlacement {
                label: "Eigna Cloud".into(),
                device_id: None,
                online: false,
                is_cloud_vm: true,
                is_current_device: false,
                transport: crate::devices::DeviceTransport::PqGatewayRelay,
            },
            CloudVmPowerState::Sleeping,
        );
        assert_eq!(sleeping_cloud.label, "Eigna Cloud");
        assert!(sleeping_cloud.is_cloud && !sleeping_cloud.is_online);

        let peer_tag = sidebar_bot_host_tag(
            &BotDevicePlacement {
                label: "MacBook Air".into(),
                device_id: Some("dev-air".into()),
                online: true,
                is_cloud_vm: false,
                is_current_device: false,
                transport: crate::devices::DeviceTransport::IrohP2p,
            },
            CloudVmPowerState::LocalOnly,
        );
        assert_eq!(peer_tag.label, "MacBook Air");
        assert!(peer_tag.is_peer && peer_tag.is_online);

        let local_tag = sidebar_bot_host_tag(
            &BotDevicePlacement {
                label: "MacBook Pro".into(),
                device_id: Some("dev-pro".into()),
                online: true,
                is_cloud_vm: false,
                is_current_device: true,
                transport: crate::devices::DeviceTransport::Local,
            },
            CloudVmPowerState::LocalOnly,
        );
        assert_eq!(local_tag.label, "Local");
        assert!(!local_tag.is_cloud && !local_tag.is_peer);

        let mut term = CloudVmTerminalSession::default();
        term.record_command("ls -la");
        term.record_command("git status");
        assert_eq!(term.navigate_history(true).as_deref(), Some("git status"));
        assert_eq!(term.navigate_history(true).as_deref(), Some("ls -la"));
        assert_eq!(term.navigate_history(false).as_deref(), Some("git status"));
        assert_eq!(term.navigate_history(false).as_deref(), Some(""));
    }

    #[test]
    fn orchestrator_bot_is_non_deletable_but_supports_custom_name_and_icon_edits() {
        let mut state = AppState::bootstrap();
        assert_eq!(
            state.coworker_by_id(ORCHESTRATOR_BOT_ID).unwrap().name,
            ORCHESTRATOR_BOT_NAME
        );

        // Cannot delete Orchestrator Bot.
        assert!(!state.delete_coworker(ORCHESTRATOR_BOT_ID));
        assert!(!state
            .deleted_bot_ids
            .iter()
            .any(|id| id == ORCHESTRATOR_BOT_ID));

        // Can rename and update look / custom avatar of Orchestrator Bot (still non-deletable!).
        assert!(state
            .update_coworker_identity(
                ORCHESTRATOR_BOT_ID,
                "Chief Pilot",
                Some("Lead Coordinator"),
                Some("b03".into()),
                Some("iVBORw0KGgo=".into()),
            )
            .unwrap());
        let updated = state.coworker_by_id(ORCHESTRATOR_BOT_ID).unwrap();
        assert_eq!(updated.name, "Chief Pilot");
        assert_eq!(updated.role, "Lead Coordinator");
        assert_eq!(updated.outfit_id.as_deref(), Some("b03"));
        assert_eq!(updated.custom_avatar_b64.as_deref(), Some("iVBORw0KGgo="));
        assert!(updated.is_orchestrator);
        // ensure_orchestrator_bot preserves custom name while keeping it pinned.
        assert!(!state.ensure_orchestrator_bot());
        assert_eq!(
            state.coworker_by_id(ORCHESTRATOR_BOT_ID).unwrap().name,
            "Chief Pilot"
        );
        assert!(!state.delete_coworker(ORCHESTRATOR_BOT_ID));

        // Rejects empty name on edit.
        assert!(state
            .update_coworker_name(ORCHESTRATOR_BOT_ID, "   ")
            .is_err());

        // Even if state is missing cw-general, ensure_orchestrator_bot restores it automatically.
        state.coworkers.clear();
        assert!(state.ensure_orchestrator_bot());
        assert_eq!(state.coworkers.len(), 1);
        assert_eq!(state.coworkers[0].id, ORCHESTRATOR_BOT_ID);
        assert_eq!(state.coworkers[0].name, ORCHESTRATOR_BOT_NAME);
        assert!(state.coworkers[0].is_orchestrator);
    }

    #[test]
    fn delete_coworker_cleans_conversations_bindings_groups_vm_caches_and_caps_tombstones() {
        let mut state = AppState::bootstrap();
        let bot = CoWorker {
            id: "cw-forged-video".into(),
            name: "Video maker".into(),
            role: "Video producer".into(),
            status: "idle".into(),
            responsibilities: vec!["Generates clips".into()],
            ownerless: false,
            outfit_id: Some("b04".into()),
            custom_avatar_b64: None,
            system_prompt: None,
            model_id: Some("eigna-media-studio-video-v1".into()),
            harness_id: None,
            reasoning_effort: ReasoningEffort::Medium,
            speed_tier: SpeedTier::Standard,
            runtime_mode: SandboxRuntimeMode::EignaCloud,
            cloud_vm_state: CloudVmPowerState::Awake,
            host_device_id: None,
            is_orchestrator: false,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        };
        state.coworkers.push(bot);
        state.set_coworker_engine(
            "cw-forged-video",
            Some(EIGNA_ACCOUNT_ENGINE_ID.into()),
            Some("eigna-media-studio-video-v1".into()),
        );
        let conv_id = state.create_conversation("cw-forged-video", Some("Clips".into()));
        state.push_message(
            &conv_id,
            ChatMessage {
                id: "m-clip".into(),
                role: "user".into(),
                content: "Make a trailer".into(),
                timestamp: "Now".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        );
        state.groups.push(BotGroup {
            id: "grp-media".into(),
            name: "Studio".into(),
            member_bot_ids: vec![ORCHESTRATOR_BOT_ID.into(), "cw-forged-video".into()],
            pinned: true,
            created_at: "Now".into(),
            active_conversation_id: None,
        });
        state
            .cloud_vm_last_output_by_bot
            .insert("cw-forged-video".into(), "ok".into());
        state
            .cloud_vm_terminals
            .insert("cw-forged-video".into(), CloudVmTerminalSession::default());
        state.cloud_vm_busy_action = Some(("cw-forged-video".into(), "Waking".into()));
        state.selected_coworker_id = "cw-forged-video".into();
        state.selected_conversation_id = conv_id.clone();

        // Can rename non-orchestrator Bot before deletion.
        assert!(state
            .update_coworker_name("cw-forged-video", "Video Studio Bot")
            .unwrap());
        assert_eq!(
            state.coworker_by_id("cw-forged-video").unwrap().name,
            "Video Studio Bot"
        );

        assert!(state.delete_coworker("cw-forged-video"));
        assert!(state.coworker_by_id("cw-forged-video").is_none());
        assert!(state.conversation_by_id(&conv_id).is_none());
        assert!(!state.messages_by_conversation.contains_key(&conv_id));
        assert!(!state
            .coworker_engine_bindings
            .iter()
            .any(|b| b.agent_id == "cw-forged-video"));
        assert_eq!(
            state.groups[0].member_bot_ids,
            vec![ORCHESTRATOR_BOT_ID.to_string()]
        );
        assert!(!state.cloud_vm_records.contains_key("cw-forged-video"));
        assert!(!state
            .cloud_vm_last_output_by_bot
            .contains_key("cw-forged-video"));
        assert!(!state.cloud_vm_terminals.contains_key("cw-forged-video"));
        assert!(state.cloud_vm_busy_action.is_none());
        assert_eq!(state.selected_coworker_id, ORCHESTRATOR_BOT_ID);
        assert!(state
            .deleted_bot_ids
            .contains(&"cw-forged-video".to_string()));

        // Tombstone list caps cleanly at MAX_DELETED_BOT_TOMBSTONES (128).
        for idx in 0..160 {
            state.deleted_bot_ids.push(format!("cw-old-{idx}"));
        }
        cap_deleted_bot_tombstones(&mut state.deleted_bot_ids);
        assert_eq!(state.deleted_bot_ids.len(), MAX_DELETED_BOT_TOMBSTONES);
        assert_eq!(
            state.deleted_bot_ids.last().map(String::as_str),
            Some("cw-old-159")
        );
    }

    #[test]
    fn reconcile_stale_eigna_model_pins_migrates_cross_org_video_model_to_active_org_media_model() {
        let mut state = AppState::bootstrap();
        state.models = vec![
            ModelItem {
                hardware: None,
                base_models: Vec::new(),
                id: "eigna-base".into(),
                name: "Eigna Base".into(),
                kind: "base".into(),
                version: "v1".into(),
                tier: crate::api::EignaModelTier::Base,
                status: "ready".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                business: None,
                variant: None,
                pack_kind: None,
                readiness: None,
                missing: Vec::new(),
                serving_state: None,
                capabilities: None,
                protocol_uri: None,
            },
            ModelItem {
                hardware: None,
                base_models: Vec::new(),
                id: "eigna-media-studio-video-v1".into(),
                name: "Media Studio Video".into(),
                kind: "media".into(),
                version: "v1".into(),
                tier: crate::api::EignaModelTier::Company,
                status: "ready".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                business: Some("media".into()),
                variant: None,
                pack_kind: Some("media".into()),
                readiness: None,
                missing: Vec::new(),
                serving_state: None,
                capabilities: None,
                protocol_uri: None,
            },
        ];
        state.coworkers.push(CoWorker {
            id: "cw-video-maker".into(),
            name: "Video maker".into(),
            role: "Video Bot".into(),
            status: "idle".into(),
            responsibilities: vec!["Creates videos".into()],
            ownerless: false,
            outfit_id: Some("b04".into()),
            custom_avatar_b64: None,
            system_prompt: None,
            model_id: Some("wl-31-video-v2.1".into()),
            harness_id: None,
            reasoning_effort: ReasoningEffort::Medium,
            speed_tier: SpeedTier::Standard,
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: None,
            is_orchestrator: false,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        });
        state.set_coworker_engine(
            "cw-video-maker",
            Some(EIGNA_ACCOUNT_ENGINE_ID.into()),
            Some("wl-31-video-v2.1".into()),
        );
        let conv_id = state.create_conversation("cw-video-maker", Some("Promo".into()));
        state
            .conversations
            .iter_mut()
            .find(|c| c.id == conv_id)
            .unwrap()
            .model_override = Some("wl-31-video-v2.1".into());

        let migrated = state.reconcile_stale_eigna_model_pins();
        assert!(migrated >= 2);
        assert_eq!(
            state
                .coworker_by_id("cw-video-maker")
                .and_then(|c| c.model_id.as_deref()),
            Some("eigna-media-studio-video-v1")
        );
        assert_eq!(
            state
                .engine_binding_for("cw-video-maker")
                .and_then(|b| b.model_override.as_deref()),
            Some("eigna-media-studio-video-v1")
        );
        assert_eq!(
            state
                .conversation_by_id(&conv_id)
                .and_then(|c| c.model_override.as_deref()),
            Some("eigna-media-studio-video-v1")
        );
    }

    #[test]
    fn hide_and_show_orchestrator_bot_switches_selection_persists_and_stays_non_deletable() {
        let mut state = AppState::bootstrap();
        assert!(!state.hide_orchestrator_bot);
        assert_eq!(state.selected_coworker_id, ORCHESTRATOR_BOT_ID);

        // When Orchestrator Bot is the only Bot, hiding switches cleanly to Home.
        state.route = Route::Chat;
        state.set_hide_orchestrator_bot(true);
        assert!(state.hide_orchestrator_bot);
        assert_eq!(state.route, Route::Home);
        assert!(!state.delete_coworker(ORCHESTRATOR_BOT_ID));

        // Restore -> visible again.
        state.set_hide_orchestrator_bot(false);
        assert!(!state.hide_orchestrator_bot);

        // With another Bot present, hiding Orchestrator Bot switches cleanly to the next Bot.
        state.coworkers.push(CoWorker {
            id: "cw-specialist-1".into(),
            name: "Pathology Bot".into(),
            role: "Pathology triage".into(),
            status: "idle".into(),
            responsibilities: vec!["Triage biopsy slides.".into()],
            ownerless: false,
            outfit_id: Some("b02".into()),
            custom_avatar_b64: None,
            system_prompt: None,
            model_id: None,
            harness_id: None,
            reasoning_effort: ReasoningEffort::Medium,
            speed_tier: SpeedTier::Standard,
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: None,
            is_orchestrator: false,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        });
        state.route = Route::Chat;
        state.selected_coworker_id = ORCHESTRATOR_BOT_ID.into();
        state.set_hide_orchestrator_bot(true);
        assert!(state.hide_orchestrator_bot);
        assert_eq!(state.selected_coworker_id, "cw-specialist-1");
        assert_eq!(state.route, Route::Chat);

        // Persists cleanly through PersistedAppState round-trip.
        let persisted = state.to_persisted();
        assert!(persisted.hide_orchestrator_bot);
        let mut restored = AppState::bootstrap();
        restored.apply_persisted(persisted);
        assert!(restored.hide_orchestrator_bot);
        assert!(restored.coworker_by_id(ORCHESTRATOR_BOT_ID).is_some());
    }

    #[test]
    fn orchestrator_system_prompt_and_spawn_directive_support_connected_external_harnesses() {
        let mut state = AppState::bootstrap();
        state.upsert_engine_account(EngineAccount {
            id: "eng-claude-local".into(),
            kind: EngineKind::ClaudeCode,
            label: "Local Claude Code".into(),
            auth_mode: Some(AuthMode::LocalSubscription),
            endpoint: None,
            model_id: Some("claude-sonnet-4-6".into()),
            discovered_models: vec!["claude-opus-5-5".into(), "claude-sonnet-4-6".into()],
            has_secret: false,
            created_at: "Now".into(),
            updated_at: "Now".into(),
        });

        let prompt = state
            .build_bot_system_prompt(ORCHESTRATOR_BOT_ID, None, &[], true, false)
            .expect("orchestrator system prompt");
        assert!(prompt.contains("Local Claude Code"));
        assert!(prompt.contains("Privacy Firewall"));
        assert!(prompt.contains("NEVER tell the user"));

        let conv_id = state.selected_conversation_id.clone();
        let (spawned, _, _) = state
            .spawn_bot_from_directive(
                ORCHESTRATOR_BOT_ID,
                &conv_id,
                SpawnBotDirective {
                    name: "Opus Reviewer".into(),
                    role: "Code review".into(),
                    instructions: "Review Rust PRs using Claude Opus 5.5.".into(),
                    outfit_id: None,
                    harness: Some("claude-code".into()),
                    model: Some("claude-opus-5-5".into()),
                },
            )
            .expect("orchestrator directive spawn succeeds");
        assert_eq!(spawned.harness_id.as_deref(), Some("eng-claude-local"));
        assert_eq!(spawned.model_id.as_deref(), Some("claude-opus-5-5"));
        let binding = state.engine_binding_for(&spawned.id).expect("engine bound");
        assert_eq!(
            binding.engine_account_id.as_deref(),
            Some("eng-claude-local")
        );
        assert_eq!(binding.model_override.as_deref(), Some("claude-opus-5-5"));
    }

    #[test]
    fn voice_playback_state_transitions_loading_playing_idle_without_overlap() {
        let mut state = AppState::bootstrap();
        state.start_voice_preview_loading("eigna-aria".into());
        assert_eq!(state.voice_loading_id.as_deref(), Some("eigna-aria"));
        assert_eq!(state.voice_previewing_id, None);

        state.start_voice_preview_playing("eigna-aria".into());
        assert_eq!(state.voice_loading_id, None);
        assert_eq!(state.voice_previewing_id.as_deref(), Some("eigna-aria"));

        state.start_message_voice_loading("m-42".into());
        assert_eq!(state.voice_previewing_id, None);
        assert_eq!(state.speaking_message_loading_id.as_deref(), Some("m-42"));
        assert_eq!(state.speaking_message_id, None);

        state.start_message_voice_playing("m-42".into());
        assert_eq!(state.speaking_message_loading_id, None);
        assert_eq!(state.speaking_message_id.as_deref(), Some("m-42"));

        state.clear_voice_playback_state();
        assert_eq!(state.voice_loading_id, None);
        assert_eq!(state.voice_previewing_id, None);
        assert_eq!(state.speaking_message_loading_id, None);
        assert_eq!(state.speaking_message_id, None);
    }

    #[test]
    fn editing_cloud_bot_updates_identity_voice_skills_persists_and_survives_bot_sync_merge() {
        let mut state = AppState::bootstrap();
        state.coworkers.push(CoWorker {
            id: "cw-cloud-edit-1".into(),
            name: "Cloud Runner".into(),
            role: "Isolated VM QA".into(),
            status: "idle".into(),
            responsibilities: vec!["Run cloud workspace checks.".into()],
            ownerless: false,
            outfit_id: Some("b01".into()),
            custom_avatar_b64: None,
            system_prompt: Some("You are Cloud Runner.".into()),
            model_id: Some("eigna-base".into()),
            harness_id: None,
            reasoning_effort: ReasoningEffort::Medium,
            speed_tier: SpeedTier::Standard,
            runtime_mode: SandboxRuntimeMode::EignaCloud,
            cloud_vm_state: CloudVmPowerState::Sleeping,
            host_device_id: None,
            is_orchestrator: false,
            pinned: true,
            voice_id: Some("eigna-aria".into()),
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        });

        // Edit Cloud Bot identity, outfit/custom avatar, voice, and host skills inheritance.
        state
            .update_coworker_identity(
                "cw-cloud-edit-1",
                "Pathology Cloud Lead",
                Some("Digital Pathology Triage"),
                Some("b07".into()),
                Some("iVBORw0KGgo=".into()),
            )
            .expect("cloud bot identity update succeeds");
        assert!(state.set_coworker_voice("cw-cloud-edit-1", Some("eigna-org-abc-alex-01".into())));
        assert!(state.set_coworker_inherit_host_skills("cw-cloud-edit-1", false));

        // Persists cleanly through PersistedAppState round-trip.
        let persisted = state.to_persisted();
        let mut reloaded = AppState::bootstrap();
        reloaded.apply_persisted(persisted);
        let edited = reloaded
            .coworker_by_id("cw-cloud-edit-1")
            .expect("edited cloud bot persists");
        assert_eq!(edited.name, "Pathology Cloud Lead");
        assert_eq!(edited.role, "Digital Pathology Triage");
        assert_eq!(edited.runtime_mode, SandboxRuntimeMode::EignaCloud);
        assert_eq!(edited.outfit_id.as_deref(), Some("b07"));
        assert_eq!(edited.custom_avatar_b64.as_deref(), Some("iVBORw0KGgo="));
        assert_eq!(edited.voice_id.as_deref(), Some("eigna-org-abc-alex-01"));
        assert!(!edited.inherit_host_skills);

        // Survives cross-device bot_sync merge cleanly into a peer device.
        let snapshot = crate::bot_sync::BotSyncSnapshot::from_state(&reloaded);
        let mut peer = AppState::bootstrap();
        crate::bot_sync::merge_synced_bots_snapshot(&mut peer, &snapshot);
        let synced = peer
            .coworker_by_id("cw-cloud-edit-1")
            .expect("edited cloud bot syncs to peer");
        assert_eq!(synced.name, "Pathology Cloud Lead");
        assert_eq!(synced.role, "Digital Pathology Triage");
        assert_eq!(synced.runtime_mode, SandboxRuntimeMode::EignaCloud);
        assert_eq!(synced.outfit_id.as_deref(), Some("b07"));
        assert_eq!(synced.custom_avatar_b64.as_deref(), Some("iVBORw0KGgo="));
        assert_eq!(synced.voice_id.as_deref(), Some("eigna-org-abc-alex-01"));
        assert!(!synced.inherit_host_skills);

        // Blocking modal check covers Edit Bot modal and defaults to false.
        assert!(!state.has_blocking_modal_open());
        state.edit_bot_modal_id = Some("cw-cloud-edit-1".into());
        assert!(state.has_blocking_modal_open());
        assert!(!state.bot_panel_details_open);
    }

    #[test]
    fn sidebar_starts_hidden_by_default_and_persists_user_toggle() {
        let mut fresh = AppState::bootstrap();
        assert!(
            !fresh.sidebar_open,
            "fresh installs must hide the Bots sidebar by default to avoid visual noise"
        );
        assert_eq!(fresh.language, AppLanguage::En);

        // Legacy / unset persisted JSON without sidebarOpen or language must default to hidden + English.
        let legacy_json = r#"{
            "userName": "Maya",
            "company": "Studio",
            "themeMode": "dark",
            "coworkers": [],
            "conversations": [],
            "engineAccounts": [],
            "coworkerEngineBindings": [],
            "routines": [],
            "selectedCoworkerId": "cw-general",
            "selectedConversationId": "conv-1"
        }"#;
        let parsed: PersistedAppState = serde_json::from_str(legacy_json).unwrap();
        assert!(!parsed.sidebar_open);
        assert_eq!(parsed.language, "en");

        let mut loaded = AppState::bootstrap();
        loaded.apply_persisted(parsed);
        assert!(!loaded.sidebar_open);
        assert_eq!(loaded.language, AppLanguage::En);

        // Power user opens sidebar and switches language -> persists across reload.
        assert!(fresh.toggle_sidebar());
        assert!(fresh.sidebar_open);
        fresh.set_language(AppLanguage::Es);
        let persisted = fresh.to_persisted();
        assert!(persisted.sidebar_open);
        assert_eq!(persisted.language, "es");

        let mut reloaded = AppState::bootstrap();
        reloaded.apply_persisted(persisted);
        assert!(reloaded.sidebar_open);
        assert_eq!(reloaded.language, AppLanguage::Es);

        // Closing again also persists cleanly.
        reloaded.set_sidebar_open(false);
        assert!(!reloaded.sidebar_open);
        assert!(!reloaded.to_persisted().sidebar_open);
    }

    #[test]
    fn language_first_onboarding_steps_harness_connect_spotlight_gate_and_settings_replay() {
        let mut state = AppState::bootstrap();
        // Logged out: never show onboarding modal or spotlight behind login gate.
        assert!(!state.should_show_onboarding_modal());
        assert!(!state.should_show_whats_new_modal());

        let account = EignaAccount {
            user_id: "usr-onb".into(),
            email: "designer@studio.example".into(),
            name: Some("Clara".into()),
            role: "owner".into(),
            org_id: "org-studio".into(),
            org_slug: "studio".into(),
            org_name: "Studio".into(),
            org_logo_url: None,
            company_id: Some("co-studio".into()),
            approved: true,
            memberships: Vec::new(),
        };
        state.apply_eigna_sign_in(account, Vec::new());

        // Signed in for the first time -> Onboarding shows first, Spotlight stays suppressed.
        assert!(state.should_show_onboarding_modal());
        assert!(!state.should_show_whats_new_modal());
        state.open_onboarding_modal();
        assert!(state.onboarding_modal_open);
        assert!(state.has_blocking_modal_open());
        assert_eq!(state.onboarding_step, 0);

        // Step 1: Choose language -> switches immediately.
        state.set_language(AppLanguage::De);
        assert_eq!(state.language, AppLanguage::De);
        assert_eq!(
            crate::i18n::t(state.language, "onboarding.step1.title"),
            "Wähle deine Sprache"
        );

        // Step 2 & 3 transitions
        state.onboarding_next_step();
        assert_eq!(state.onboarding_step, 1);
        state.onboarding_next_step();
        assert_eq!(state.onboarding_step, 2);
        state.onboarding_prev_step();
        assert_eq!(state.onboarding_step, 1);
        state.onboarding_go_to_step(3);
        assert_eq!(state.onboarding_step, 3);

        // Step 4: Connect detected local harness & skip another harness & pick quick-jump plugin.
        let claude = DetectedLocalEngine {
            id: "claude-code".into(),
            kind: EngineKind::ClaudeCode,
            name: "Claude Code".into(),
            command: "claude".into(),
            installed: true,
            version: Some("2.1.0".into()),
            transport: "cli".into(),
            default_endpoint: None,
            suggested_label: "Local Claude Code".into(),
            discovered_models: vec!["sonnet".into()],
            resolved_path: Some("/usr/local/bin/claude".into()),
        };
        state.detected_local_engines.push(claude.clone());
        let acc = crate::views::engines::connect_local_engine_account(&mut state, &claude);
        assert_eq!(acc.kind, EngineKind::ClaudeCode);
        assert!(crate::views::engines::is_detected_engine_connected(
            &state, &claude
        ));

        state.onboarding_toggle_skip_harness(EngineKind::Cursor);
        assert!(state
            .onboarding_skipped_harnesses
            .contains(&EngineKind::Cursor));
        state.onboarding_toggle_skip_harness(EngineKind::Cursor);
        assert!(!state
            .onboarding_skipped_harnesses
            .contains(&EngineKind::Cursor));

        state.onboarding_toggle_plugin_jump("figma");
        assert_eq!(
            state.onboarding_pending_plugin_slug.as_deref(),
            Some("figma")
        );

        // Step 5: Pick starting focus & complete onboarding.
        state.onboarding_next_step();
        assert_eq!(state.onboarding_step, 4);
        state.onboarding_next_step(); // clamped
        assert_eq!(state.onboarding_step, 4);
        state.onboarding_select_focus(Some("designer".into()));
        assert_eq!(state.onboarding_focus.as_deref(), Some("designer"));

        state.complete_onboarding();
        assert!(state.onboarding_completed);
        assert!(!state.onboarding_modal_open);
        assert!(!state.sidebar_open);
        assert_eq!(state.route, Route::Settings);
        assert_eq!(state.settings_tab, SettingsTab::Plugins);
        assert_eq!(state.plugin_directory.query, "figma");
        assert_eq!(
            state.last_seen_feature_modal_version.as_deref(),
            Some(crate::updater::CURRENT_APP_VERSION)
        );
        // Spotlight does NOT collide right after fresh onboarding completes.
        assert!(!state.should_show_whats_new_modal());

        // Returning user upgrading from v0.19.0 who already completed onboarding sees Spotlight
        // strictly on Minor/Major releases (never on Patch releases such as v0.20.1).
        state.last_seen_feature_modal_version = Some("0.19.0".into());
        assert_eq!(
            state.should_show_whats_new_modal(),
            crate::whats_new::is_feature_release(crate::updater::CURRENT_APP_VERSION)
        );
        assert!(crate::whats_new::should_show_feature_modal(
            "0.20.0",
            Some("0.19.0"),
            true,
            true
        ));

        // Settings "Replay onboarding" reopens at Step 1 and hides Spotlight cleanly.
        state.whats_new_modal_open = true;
        state.open_onboarding_modal();
        assert!(state.onboarding_modal_open);
        assert!(!state.whats_new_modal_open);
        assert_eq!(state.onboarding_step, 0);
    }

    #[test]
    fn sub_bots_share_parent_vm_auto_dispatch_hide_from_top_level_and_never_inflate_vm_quota() {
        let mut state = AppState::bootstrap();
        state.cloud_quota.plan = CloudPlanTier::ProCloud;
        state.cloud_quota.credit_balance_cents = 5000;
        state
            .set_coworker_runtime_mode(ORCHESTRATOR_BOT_ID, SandboxRuntimeMode::EignaCloud)
            .expect("switch orchestrator to Cloud VM");
        if let Some(orch) = state
            .coworkers
            .iter_mut()
            .find(|c| c.id == ORCHESTRATOR_BOT_ID)
        {
            orch.cloud_vm_state = CloudVmPowerState::Awake;
        }
        state.normalize_vm_topology();
        assert_eq!(state.cloud_quota.saved_cloud_bots, 1);
        assert_eq!(state.cloud_quota.active_cloud_vms, 1);

        let conv_id = state.selected_conversation_id.clone();
        let policy = BotAcpDelegationPolicy::root(ORCHESTRATOR_BOT_ID);
        let raw_response = r#"<think>Split work into 3 Sub-Bots.</think>
Launching 3 Sub-Bots on our shared VM.
[SPAWN_BOT: {"name": "ContratoAnalista", "role": "Smart Contract Auditor", "instructions": "Inspect verified contracts."}]
[SPAWN_BOT: {"name": "AuditorHistorico", "role": "Audit Researcher", "instructions": "Check public audit reports."}]
[SPAWN_BOT: {"name": "XSSHunter", "role": "Web Security", "instructions": "Inspect CSP and headers."}]"#;

        let (events, delegations) = state.process_bot_response_directives_with_delegations(
            ORCHESTRATOR_BOT_ID,
            &conv_id,
            raw_response,
            &policy,
        );

        // 1. All 3 Sub-Bots are created as Sub-Bots, hidden from top-level sidebar, and auto-dispatched!
        assert_eq!(events.len(), 3);
        assert_eq!(delegations.len(), 3);
        assert_eq!(state.top_level_coworkers().len(), 1);
        let subs: Vec<CoWorker> = state
            .sub_bots_for(ORCHESTRATOR_BOT_ID)
            .into_iter()
            .cloned()
            .collect();
        assert_eq!(subs.len(), 3);
        for sub in &subs {
            assert!(sub.id.starts_with("subbot-"));
            assert_eq!(sub.parent_bot_id.as_deref(), Some(ORCHESTRATOR_BOT_ID));
            assert!(!sub.pinned);
            assert!(!sub.is_orchestrator);
            assert_eq!(sub.status, "working");
            assert_eq!(sub.runtime_mode, SandboxRuntimeMode::EignaCloud);
            assert_eq!(sub.cloud_vm_state, CloudVmPowerState::Awake);
            assert_eq!(state.vm_owner_bot_id(&sub.id), ORCHESTRATOR_BOT_ID);
            assert_eq!(
                state.coworker_workspace_path(&sub.id).unwrap(),
                state.coworker_workspace_path(ORCHESTRATOR_BOT_ID).unwrap()
            );
            let parent_ep = state
                .resolve_coworker_sandbox_endpoint(ORCHESTRATOR_BOT_ID, "/tmp/work")
                .unwrap();
            let sub_ep = state
                .resolve_coworker_sandbox_endpoint(&sub.id, "/tmp/work")
                .unwrap();
            assert_eq!(sub_ep, parent_ep);
        }

        // 2. Cloud VM quota MUST STILL count ONLY the 1 top-level parent Bot!
        assert_eq!(state.cloud_quota.saved_cloud_bots, 1);
        assert_eq!(state.cloud_quota.active_cloud_vms, 1);

        // 3. Re-spawning same Sub-Bot name under same parent reuses it without duplicating!
        let (_re_events, re_delegations) = state.process_bot_response_directives_with_delegations(
            ORCHESTRATOR_BOT_ID,
            &conv_id,
            r#"[SPAWN_BOT: {"name": "ContratoAnalista", "role": "Smart Contract Auditor", "instructions": "Re-check router."}]"#,
            &policy,
        );
        assert_eq!(state.sub_bots_for(ORCHESTRATOR_BOT_ID).len(), 3);
        assert_eq!(re_delegations.len(), 1);
        assert_eq!(re_delegations[0].message, "Re-check router.");

        // 4. Groups NEVER have VM tabs (`Screen`, `Terminal`, `Files`, `SubBots`, `Vault`).
        for forbidden_group_tab in [
            BotPanelTab::Screen,
            BotPanelTab::Terminal,
            BotPanelTab::Files,
            BotPanelTab::SubBots,
            BotPanelTab::Vault,
        ] {
            assert!(!BotPanelTab::GROUP_TABS.contains(&forbidden_group_tab));
        }

        // 5. Persisted round-trip preserves parent_bot_id and enforces shared VM topology.
        let persisted = state.to_persisted();
        let mut restored = AppState::bootstrap();
        restored.apply_persisted(persisted);
        assert_eq!(restored.top_level_coworkers().len(), 1);
        assert_eq!(restored.sub_bots_for(ORCHESTRATOR_BOT_ID).len(), 3);
        assert_eq!(restored.cloud_quota.active_cloud_vms, 1);

        // 6. Deleting one Sub-Bot leaves parent Bot & its other Sub-Bots untouched.
        let victim_id = subs[0].id.clone();
        assert!(state.delete_coworker(&victim_id));
        assert_eq!(state.sub_bots_for(ORCHESTRATOR_BOT_ID).len(), 2);
        assert_eq!(state.cloud_quota.active_cloud_vms, 1);

        // 7. System prompt includes anti-hallucination and Sub-Bot shared-VM rules.
        let sys_prompt = state
            .build_bot_system_prompt(ORCHESTRATOR_BOT_ID, None, &[], true, true)
            .unwrap();
        assert!(sys_prompt.contains("Anti-hallucination rule"));
        assert!(sys_prompt.contains("Groups never have a VM"));
        assert!(sys_prompt.contains("```candles"));
    }

    #[test]
    fn canvas_open_live_auto_refresh_and_close_preserve_zero_vm_group_invariant() {
        let mut state = AppState::bootstrap();
        let conv_id = state.selected_conversation_id.clone();

        let initial_doc = crate::canvas_artifacts::CanvasArtifact::Document {
            title: "Quoting Policy".into(),
            language: Some("json".into()),
            body: "{\n  \"spread_pct\": 3.71\n}".into(),
        };
        state.open_in_canvas(initial_doc);
        assert!(state.right_panel_open);
        assert_eq!(state.right_panel_tab, BotPanelTab::Canvas);
        assert_eq!(state.canvas_revision, 1);

        state.toggle_canvas_selected_line(1);
        assert_eq!(state.canvas_selected_line, Some(1));

        // Incoming assistant message with ```candles auto-refreshes the open Canvas to v2!
        state.push_message(
            &conv_id,
            ChatMessage {
                id: "m-canvas-v2".into(),
                role: "assistant".into(),
                content: r#"Tightened spread to 1.80%:
```candles
{"symbol":"NVDAe","timeframe":"15m","spread_pct":1.8,"candles":[{"t":"09:30","o":138,"h":139,"l":137.5,"c":138.8},{"t":"09:45","o":138.8,"h":140.2,"l":138.5,"c":139.9}]}
```"#
                    .into(),
                timestamp: "Now".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: Some(ORCHESTRATOR_BOT_ID.into()),
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        );
        assert_eq!(state.canvas_revision, 2);
        assert!(state.canvas_selected_line.is_none());
        let refreshed = state
            .active_canvas_artifact
            .as_ref()
            .and_then(|a| a.as_candles())
            .expect("canvas should auto-refresh to candles");
        assert_eq!(refreshed.symbol, "NVDAe");
        assert_eq!(refreshed.effective_spread_pct(), Some(1.8));

        state.close_canvas();
        assert!(state.active_canvas_artifact.is_none());
        assert_eq!(state.right_panel_tab, BotPanelTab::Screen);
        assert!(!BotPanelTab::GROUP_TABS.contains(&BotPanelTab::Canvas));
    }

    #[test]
    fn sidebar_bot_context_menu_open_clamp_dismiss_pin_rename_delete_and_orchestrator_guard() {
        let mut state = AppState::bootstrap();
        let target_id = "cw-ctx-test".to_string();
        let mut cw = state.coworker_by_id(ORCHESTRATOR_BOT_ID).unwrap().clone();
        cw.id = target_id.clone();
        cw.name = "Design Ops".into();
        cw.role = "Product Design".into();
        cw.pinned = false;
        cw.is_orchestrator = false;
        cw.parent_bot_id = None;
        state.coworkers.push(cw);

        // Unknown Bot ID does not open the menu.
        assert!(!state.open_sidebar_bot_context_menu("cw-missing", 50.0, 50.0, 1280.0, 800.0));
        assert!(state.sidebar_context_menu.is_none());

        // Right-clicking near bottom-right clamps cleanly inside the viewport and closes competing popovers.
        state.sidebar_create_menu_open = true;
        assert!(state.open_sidebar_bot_context_menu(&target_id, 1260.0, 790.0, 1280.0, 800.0));
        assert!(!state.sidebar_create_menu_open);
        let menu = state
            .sidebar_context_menu
            .as_ref()
            .expect("context menu should be open");
        assert_eq!(menu.bot_id, target_id);
        assert!(menu.x <= 1280.0 - 184.0 - 8.0 + f32::EPSILON);
        assert!(menu.y <= 800.0 - 148.0 - 8.0 + f32::EPSILON);

        // Escape / close_all_popovers dismisses the menu cleanly.
        assert!(state.close_all_popovers());
        assert!(state.sidebar_context_menu.is_none());
        assert!(!state.close_sidebar_bot_context_menu());

        // Pin/unpin toggles cleanly.
        assert_eq!(state.toggle_bot_pin(&target_id), Some(true));
        assert!(state.coworker_by_id(&target_id).unwrap().pinned);
        assert_eq!(state.toggle_bot_pin(&target_id), Some(false));
        assert!(!state.coworker_by_id(&target_id).unwrap().pinned);

        // Rename updates cleanly.
        assert_eq!(
            state.update_coworker_name(&target_id, "Brand Studio"),
            Ok(true)
        );
        assert_eq!(
            state.coworker_by_id(&target_id).unwrap().name,
            "Brand Studio"
        );

        // Deleting a Bot clears any open context menu targeting it.
        assert!(state.open_sidebar_bot_context_menu(&target_id, 100.0, 200.0, 1280.0, 800.0));
        assert!(state.delete_coworker(&target_id));
        assert!(state.sidebar_context_menu.is_none());
        assert!(state.coworker_by_id(&target_id).is_none());

        // Orchestrator Bot can be opened in context menu, pinned/unpinned, and renamed, but never deleted.
        let orch = state.coworker_by_id(ORCHESTRATOR_BOT_ID).unwrap();
        assert!(is_immutable_orchestrator_bot(orch));
        assert!(state.open_sidebar_bot_context_menu(
            ORCHESTRATOR_BOT_ID,
            120.0,
            180.0,
            1280.0,
            800.0
        ));
        assert!(!state.delete_coworker(ORCHESTRATOR_BOT_ID));
        assert!(state.coworker_by_id(ORCHESTRATOR_BOT_ID).is_some());
    }

    #[test]
    fn sanitize_sidebar_preview_strips_think_tags_and_directives() {
        assert_eq!(sanitize_sidebar_preview("<think> Okay, let's see."), None);
        assert_eq!(
            sanitize_sidebar_preview("<think>internal plan</think>\nShipped v0.21.1!\nNext step"),
            Some("Shipped v0.21.1! Next step".into())
        );
        assert_eq!(
            sanitize_sidebar_preview(
                "<thinking>check tools</thinking> [SPAWN_BOT: QA Bot] Ready to review."
            ),
            Some("Ready to review.".into())
        );
        assert_eq!(sanitize_sidebar_preview("Ready when you are."), None);
        assert_eq!(sanitize_sidebar_preview("   \n\t  "), None);
    }

    #[test]
    fn auto_approve_permissions_defaults_true_for_legacy_records_and_toggles_per_bot() {
        let legacy_cw: CoWorker = serde_json::from_str(
            r#"{
                "id": "cw-legacy",
                "name": "Legacy Bot",
                "role": "Engineer",
                "status": "idle",
                "responsibilities": []
            }"#,
        )
        .unwrap();
        assert!(legacy_cw.auto_approve_permissions);

        let legacy_binding: AgentEngineBinding = serde_json::from_str(
            r#"{
                "agentId": "cw-legacy"
            }"#,
        )
        .unwrap();
        assert!(legacy_binding.auto_approve_permissions);

        let mut state = AppState::bootstrap();
        let conv_id = state.selected_conversation_id.clone();
        assert!(state.coworker_auto_approve_permissions_for_conversation(&conv_id));
        state.set_conversation_auto_approve_permissions(&conv_id, false);
        assert!(!state.coworker_auto_approve_permissions_for_conversation(&conv_id));
        let agent_id = state
            .conversation_by_id(&conv_id)
            .map(|c| c.coworker_id.clone())
            .unwrap();
        assert!(
            !state
                .coworker_by_id(&agent_id)
                .unwrap()
                .auto_approve_permissions
        );
        assert!(
            !state
                .engine_binding_for(&agent_id)
                .unwrap()
                .auto_approve_permissions
        );
        state.set_conversation_auto_approve_permissions(&conv_id, true);
        assert!(state.coworker_auto_approve_permissions_for_conversation(&conv_id));
    }

    fn make_test_account(
        email: &str,
        org_id: &str,
        org_slug: &str,
        org_name: &str,
    ) -> EignaAccount {
        EignaAccount {
            user_id: format!("usr-{email}"),
            email: email.into(),
            name: Some(email.split('@').next().unwrap_or("User").into()),
            org_id: org_id.into(),
            org_slug: org_slug.into(),
            org_name: org_name.into(),
            org_logo_url: None,
            role: "owner".into(),
            approved: true,
            company_id: None,
            memberships: Vec::new(),
        }
    }

    fn make_test_bot(id: &str, name: &str, role: &str) -> CoWorker {
        let mut bot = default_coworkers().remove(0);
        bot.id = id.into();
        bot.name = name.into();
        bot.role = role.into();
        bot.is_orchestrator = false;
        bot.pinned = false;
        bot
    }

    fn make_test_msg(id: &str, content: &str) -> ChatMessage {
        ChatMessage {
            id: id.into(),
            role: "user".into(),
            content: content.into(),
            timestamp: "Now".into(),
            engine_label: None,
            routing_receipt: None,
            reasoning_content: None,
            handoffs: Vec::new(),
            sender_bot_id: None,
            generated_media: None,
            attached_image_paths: Vec::new(),
            reply_to: None,
        }
    }

    #[test]
    fn per_account_isolation_sign_out_and_sign_in_as_new_account_yields_clean_orchestrator_only() {
        let dir = std::env::temp_dir().join(format!(
            "eigna-acct-iso-1-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let alice = make_test_account("alice@example.com", "org-a", "acme", "Acme");
        let bob = make_test_account("bob@example.com", "org-b", "beta", "Beta Labs");

        let mut state = AppState::bootstrap();
        state.apply_eigna_sign_in_in_dir(&dir, alice, Vec::new());

        // Alice creates a custom Bot and writes a private conversation message.
        state.coworkers.push(make_test_bot(
            "cw-pathology",
            "Pathology expert",
            "Medical specialist",
        ));
        state
            .messages_by_conversation
            .entry("conv-1".into())
            .or_default()
            .push(make_test_msg(
                "m-alice-1",
                "Alice confidential pathology note",
            ));
        state.save_to_dir(&dir).unwrap();

        // Alice signs out -> workspace resets cleanly and marks switch_account handoff flag.
        state.clear_eigna_sign_in_in_dir(&dir, false);
        assert!(state.force_switch_account_handoff);
        assert_eq!(state.coworkers.len(), 1);
        assert_eq!(state.coworkers[0].id, ORCHESTRATOR_BOT_ID);
        assert!(state.messages_by_conversation["conv-1"].is_empty());

        // Brand-new account Bob signs in -> strictly clean Orchestrator Bot, zero data from Alice.
        state.apply_eigna_sign_in_in_dir(&dir, bob, Vec::new());
        assert!(!state.force_switch_account_handoff);
        assert_eq!(
            state.active_account_owner_email().as_deref(),
            Some("bob@example.com")
        );
        assert_eq!(state.coworkers.len(), 1);
        assert_eq!(state.coworkers[0].id, ORCHESTRATOR_BOT_ID);
        assert!(state.coworker_by_id("cw-pathology").is_none());
        assert!(state.messages_by_conversation["conv-1"].is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn per_account_isolation_switching_orgs_for_same_person_preserves_all_bots() {
        let dir = std::env::temp_dir().join(format!(
            "eigna-acct-iso-2-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let alice_org1 = make_test_account("Alice@Example.com", "org-1", "eigna", "Eigna");
        let alice_org2 = make_test_account("alice@example.com", "org-2", "labs", "0xE Labs");

        let mut state = AppState::bootstrap();
        state.apply_eigna_sign_in_in_dir(&dir, alice_org1, Vec::new());
        state
            .coworkers
            .push(make_test_bot("cw-email", "Email reader", "Inbox triage"));
        state
            .messages_by_conversation
            .entry("conv-1".into())
            .or_default()
            .push(make_test_msg("m-alice-org1", "Keep my bots across orgs"));

        // Switch org under the same person (case-insensitive normalized email).
        state.apply_eigna_sign_in_in_dir(&dir, alice_org2, Vec::new());
        assert_eq!(state.company, "0xE Labs");
        assert!(state.coworker_by_id("cw-email").is_some());
        assert_eq!(state.messages_by_conversation["conv-1"].len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn per_account_isolation_signing_back_in_as_alice_restores_alice_without_touching_bob() {
        let dir = std::env::temp_dir().join(format!(
            "eigna-acct-iso-3-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let alice = make_test_account("alice@example.com", "org-a", "acme", "Acme");
        let bob = make_test_account("bob@example.com", "org-b", "beta", "Beta Labs");

        // 1. Alice signs in and creates her bot + message.
        let mut state = AppState::bootstrap();
        state.apply_eigna_sign_in_in_dir(&dir, alice.clone(), Vec::new());
        state
            .coworkers
            .push(make_test_bot("cw-alice-bot", "Alice Bot", "Research"));
        state
            .messages_by_conversation
            .entry("conv-1".into())
            .or_default()
            .push(make_test_msg("m-a", "Alice thread"));
        state.save_to_dir(&dir).unwrap();

        // 2. Alice signs out, Bob signs in and creates Bob's own bot + message.
        state.clear_eigna_sign_in_in_dir(&dir, false);
        state.apply_eigna_sign_in_in_dir(&dir, bob.clone(), Vec::new());
        state
            .coworkers
            .push(make_test_bot("cw-bob-bot", "Bob Bot", "Ops"));
        state
            .messages_by_conversation
            .entry("conv-1".into())
            .or_default()
            .push(make_test_msg("m-b", "Bob thread"));
        state.save_to_dir(&dir).unwrap();

        // 3. Bob signs out, Alice signs back in -> Alice's state restored, zero Bob data!
        state.clear_eigna_sign_in_in_dir(&dir, false);
        state.apply_eigna_sign_in_in_dir(&dir, alice, Vec::new());
        assert!(state.coworker_by_id("cw-alice-bot").is_some());
        assert!(state.coworker_by_id("cw-bob-bot").is_none());
        assert_eq!(state.messages_by_conversation["conv-1"].len(), 1);
        assert_eq!(
            state.messages_by_conversation["conv-1"][0].content,
            "Alice thread"
        );

        // 4. Bob's scoped file on disk is still intact and contains only Bob's bot.
        let bob_saved = crate::storage::load_account_state_from_dir(&dir, "bob@example.com")
            .expect("Bob's scoped state file should remain intact");
        assert!(bob_saved.coworkers.iter().any(|c| c.id == "cw-bob-bot"));
        assert!(!bob_saved.coworkers.iter().any(|c| c.id == "cw-alice-bot"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ephemeral_orchestrator_hides_once_user_has_bots_and_reappears_on_new_bot_session() {
        let mut state = AppState::bootstrap();
        // Fresh account with 0 custom user Bots -> Orchestrator is visible.
        assert!(!state.has_custom_user_bots());
        assert!(state.is_orchestrator_visible_in_sidebar());

        // Add a custom top-level Bot -> Orchestrator disappears from sidebar automatically.
        state.coworkers.push(make_test_bot(
            "cw-coding",
            "Coding Bot",
            "Full-stack engineer",
        ));
        assert!(state.has_custom_user_bots());
        assert!(!state.is_orchestrator_visible_in_sidebar());
        // Orchestrator remains present internally for spawning/delegation.
        assert!(state.coworker_by_id(ORCHESTRATOR_BOT_ID).is_some());

        // Clicking `+ -> New Bot` activates ephemeral creation session -> Orchestrator reappears.
        state.orchestrator_session_active = true;
        state.open_bot_workspace(ORCHESTRATOR_BOT_ID);
        assert!(state.is_orchestrator_visible_in_sidebar());

        // Switching to an existing user Bot ends the ephemeral session -> Orchestrator hides again.
        state.open_bot_workspace("cw-coding");
        assert!(!state.orchestrator_session_active);
        assert!(!state.is_orchestrator_visible_in_sidebar());
    }
}
