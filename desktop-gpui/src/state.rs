use crate::api::{
    resolve_eigna_gateway_url, ApprovalItem, ChatMessage, CoWorker, ComputerState,
    ConversationSummary, EignaAccount, EignaBotsClient, HealthStatus, ModelItem, PluginItem,
    DEFAULT_EIGNA_MODEL_ID,
};
use crate::bot_spawner::{
    build_queued_specialist_model_item, BotModality, BotSpawnProposal, SpawnDecision,
    SpawnProposalStatus, SpecialistModelCreationRequest, TRAINING_METHOD_OWN_WEIGHTS,
};
use crate::cross_harness_learning::{
    default_learning_queue_path, load_observations_jsonl, set_observation_feedback,
    LearningObservation,
};
use crate::devices::{
    bootstrap_local_device, merge_workspace_devices, resolve_bot_host_device, BotDevicePlacement,
    WorkspaceDevice,
};
use crate::engines::{
    AgentEngineBinding, AuthMode, DetectedLocalEngine, EngineAccount, EngineKind, ReasoningEffort,
};
use crate::imports::{ImportResult, ImportStatus, LocalSessionSummary, LocalSessionsResponse};
use crate::mcp_client::DEFAULT_MARKETS_MCP_URL;
use crate::permissions::PermissionsSnapshot;
use crate::plugins::{DirectoryPluginApp, PagedPluginsResponse, PluginDirectoryState};
use crate::pq_vault::PqVaultStatus;
use crate::routines::{RoutineReading, RoutineSummary};
use crate::storage::{
    default_config_dir, load_state_from_dir, save_state_to_dir, AutoLearningItem, PersistedAppState,
};
use crate::theme::ThemeMode;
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
    SharedVm,
    Imports,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 5] = [
        Self::General,
        Self::Devices,
        Self::Plugins,
        Self::SharedVm,
        Self::Imports,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Devices => "Devices",
            Self::Plugins => "Plugins",
            Self::SharedVm => "Shared VM",
            Self::Imports => "Imports",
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
    pub const NAV: [Route; 3] = [Route::CoWorkers, Route::Routines, Route::Models];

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

pub struct AppState {
    pub user_name: String,
    pub company: String,
    pub eigna_api_base: String,
    pub route: Route,
    pub theme_mode: ThemeMode,
    pub client: EignaBotsClient,
    pub health: HealthStatus,
    pub coworkers: Vec<CoWorker>,
    pub selected_coworker_id: String,
    pub conversations: Vec<ConversationSummary>,
    pub selected_conversation_id: String,
    pub messages_by_conversation: HashMap<String, Vec<ChatMessage>>,
    pub composer_draft: String,
    pub attached_file: Option<(String, String)>, // (filename, content snippet)
    pub sidebar_search_query: String,
    pub approvals: Vec<ApprovalItem>,
    pub plugins: Vec<PluginItem>,
    pub models: Vec<ModelItem>,
    pub auto_learning_items: Vec<AutoLearningItem>,
    pub helpful_message_ids: HashSet<String>,
    pub computer: ComputerState,
    pub status_banner: Option<String>,
    pub inspected_coworker_id: Option<String>,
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
    pub plugin_directory: PluginDirectoryState,
    pub permissions: PermissionsSnapshot,
    // v0.3.0 PQ Vault, Privacy Shield, Auto Router, Eigna-Only Mode & Local MCP
    pub eigna_only_mode: bool,
    pub auto_router_enabled: bool,
    pub markets_mcp_url: String,
    pub markets_mcp_status: Option<String>,
    pub pq_vault_status: PqVaultStatus,
    // v0.3.2 real Eigna account sign-in & web onboarding handoff
    pub eigna_account: Option<EignaAccount>,
    pub eigna_sign_in_state: EignaSignInState,
    pub onboarding_completed: bool,
    pub settings_tab: SettingsTab,
    // v0.4.0 HQ whitelist gate, model warming fallback, org switcher, and reusable Shared VM
    pub hq_entitlement_verified: bool,
    pub warming_model_id: Option<String>,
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
    // Multi-Device Presence ("Devices") & Peer-to-Peer Device Mesh
    pub current_device: WorkspaceDevice,
    pub workspace_devices: Vec<WorkspaceDevice>,
    pub syncing_devices: bool,
    pub last_device_sync_detail: Option<String>,
    pub forge_host_device_id: Option<String>,
}

impl AppState {
    /// Returns true ONLY when the user holds a verified HQ-approved Eigna account
    /// (live 200 handoff exchange or cryptographically verified `eigna-protocol` offline receipt).
    pub fn is_hq_approved(&self) -> bool {
        self.hq_entitlement_verified && self.eigna_account.as_ref().is_some_and(|acc| acc.approved)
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
        };
        let mut messages_by_conversation = HashMap::new();
        messages_by_conversation.insert(initial_conv.id.clone(), Vec::new());

        Self {
            user_name,
            company,
            eigna_api_base: resolve_eigna_gateway_url(None),
            route: Route::Home,
            theme_mode: ThemeMode::Light,
            client,
            health,
            coworkers,
            selected_coworker_id: "cw-general".into(),
            conversations: vec![initial_conv],
            selected_conversation_id: "conv-1".into(),
            messages_by_conversation,
            composer_draft: String::new(),
            attached_file: None,
            sidebar_search_query: String::new(),
            approvals: Vec::new(),
            plugins: Vec::new(),
            models: Vec::new(),
            auto_learning_items: Vec::new(),
            helpful_message_ids: HashSet::new(),
            computer: ComputerState {
                status: "awake".into(),
                active_coworker: "General Assistant".into(),
                uptime_label: "Local Mac runtime".into(),
                recent_events: vec!["Desktop app ready".into()],
            },
            status_banner: None,
            inspected_coworker_id: None,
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
            plugin_directory: default_plugin_catalog(),
            permissions: PermissionsSnapshot::default_unchecked(),
            eigna_only_mode: false,
            auto_router_enabled: true,
            markets_mcp_url: DEFAULT_MARKETS_MCP_URL.into(),
            markets_mcp_status: None,
            pq_vault_status: PqVaultStatus::default_pending(),
            eigna_account: None,
            eigna_sign_in_state: EignaSignInState::Idle,
            onboarding_completed: false,
            settings_tab: SettingsTab::General,
            hq_entitlement_verified: false,
            warming_model_id: None,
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
            connecting_provider: false,
            syncing_engine_id: None,
            update_state: UpdateState::Idle,
            update_modal_open: false,
            user_menu_open: false,
            spawn_proposals: Vec::new(),
            forge_specialist_request: None,
            forge_recommendation_override: 0,
            learn_from_external_harnesses: true,
            learning_observations: Vec::new(),
            syncing_learning_bucket: false,
            current_device,
            workspace_devices,
            syncing_devices: false,
            last_device_sync_detail: None,
            forge_host_device_id: None,
        }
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
        }
    }

    /// Dismisses every open popover / modal (used on Escape and route changes).
    pub fn close_all_popovers(&mut self) -> bool {
        let any_open = self.engine_picker_open
            || self.company_switcher_open
            || self.user_menu_open
            || self.update_modal_open
            || self.inspected_coworker_id.is_some();
        self.engine_picker_open = false;
        self.company_switcher_open = false;
        self.user_menu_open = false;
        self.update_modal_open = false;
        self.inspected_coworker_id = None;
        any_open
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
        if !saved.coworkers.is_empty() {
            self.coworkers = saved.coworkers;
            // Seamlessly add Markets Specialist when upgrading from v0.2.0 state.json.
            if !self.coworkers.iter().any(|c| c.id == "cw-markets") {
                self.coworkers.push(markets_specialist_coworker());
            }
            refresh_legacy_builtin_coworker_copy(&mut self.coworkers);
        }
        if !saved.conversations.is_empty() {
            self.conversations = saved.conversations;
        }
        self.messages_by_conversation = saved.messages_by_conversation;
        for conv in &self.conversations {
            self.messages_by_conversation
                .entry(conv.id.clone())
                .or_default();
        }
        self.engine_accounts = saved.engine_accounts;
        for acc in &mut self.engine_accounts {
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
        self.routines = saved.routines;
        self.approvals = saved.approvals;
        self.plugins = saved.plugins;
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
        for binding in &mut self.coworker_engine_bindings {
            if binding.model_override.as_deref() == Some("eigna-default") {
                binding.model_override = Some(DEFAULT_EIGNA_MODEL_ID.to_string());
            }
        }
        for conv in &mut self.conversations {
            if conv.model_override.as_deref() == Some("eigna-default") {
                conv.model_override = Some(DEFAULT_EIGNA_MODEL_ID.to_string());
            }
        }
        // Keep per-Bot persisted model_id, harness_id, and reasoning_effort synchronized
        // with coworker_engine_bindings (backward-compatible with pre-v0.4.1 state.json).
        for cw in &mut self.coworkers {
            if cw.model_id.as_deref() == Some("eigna-default") {
                cw.model_id = Some(DEFAULT_EIGNA_MODEL_ID.to_string());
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
            } else if cw.model_id.is_some()
                || cw.harness_id.is_some()
                || cw.reasoning_effort != ReasoningEffort::default()
            {
                self.coworker_engine_bindings.push(AgentEngineBinding {
                    agent_id: cw.id.clone(),
                    engine_account_id: cw.harness_id.clone(),
                    model_override: cw.model_id.clone(),
                    reasoning_effort: cw.reasoning_effort,
                    updated_at: None,
                });
            }
        }
        self.show_plugins_notice = saved.show_plugins_notice;
        self.eigna_only_mode = saved.eigna_only_mode;
        self.auto_router_enabled = saved.auto_router_enabled;
        self.learn_from_external_harnesses = saved.learn_from_external_harnesses;
        if !saved.markets_mcp_url.trim().is_empty() {
            self.markets_mcp_url = saved.markets_mcp_url;
        }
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
            eigna_api_base: self.eigna_api_base.clone(),
            coworkers: self.coworkers.clone(),
            conversations: self.conversations.clone(),
            messages_by_conversation: self.messages_by_conversation.clone(),
            engine_accounts: self.engine_accounts.clone(),
            coworker_engine_bindings: self.coworker_engine_bindings.clone(),
            routines: self.routines.clone(),
            approvals: self.approvals.clone(),
            plugins,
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
            markets_mcp_url: self.markets_mcp_url.clone(),
            eigna_account: self.eigna_account.clone(),
            onboarding_completed: self.onboarding_completed,
            shared_vm_config: self.shared_vm_config.clone(),
            cloud_quota: self.cloud_quota.clone(),
            known_devices: self
                .workspace_devices
                .iter()
                .filter(|d| !d.is_current_device && d.device_id != self.current_device.device_id)
                .cloned()
                .collect(),
        }
    }

    pub fn save_to_disk(&self) {
        let dir = default_config_dir();
        let _ = save_state_to_dir(&dir, &self.to_persisted());
    }

    pub fn save_to_dir(&self, dir: &Path) -> Result<(), String> {
        save_state_to_dir(dir, &self.to_persisted())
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
        self.messages_by_conversation
            .entry(conv_id.to_string())
            .or_default()
            .push(msg);
    }

    /// Creates a brand-new conversation for `coworker_id`, selects it, and returns its id.
    pub fn create_conversation(&mut self, coworker_id: &str, title: Option<String>) -> String {
        let mut num = self.conversations.len() + 1;
        let mut id = format!("conv-{num}");
        while self.conversations.iter().any(|c| c.id == id) {
            num += 1;
            id = format!("conv-{num}");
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
        };
        self.conversations.insert(0, summary);
        self.messages_by_conversation.insert(id.clone(), Vec::new());
        self.selected_conversation_id = id.clone();
        self.selected_coworker_id = coworker_id.to_string();
        if let Some(cw) = self.coworker_by_id(coworker_id) {
            self.computer.active_coworker = cw.name.clone();
        }
        id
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
    }

    /// Switches the active model mid-conversation without resetting the thread.
    pub fn select_model(&mut self, model_id: Option<String>) {
        self.selected_model_id = model_id;
    }

    pub fn apply_detected_local_engines(&mut self, engines: Vec<DetectedLocalEngine>) {
        // Hydrate any already-connected local CLI/HTTP accounts with freshly discovered models
        // so model pickers immediately list real selectable models instead of a flat harness row.
        for det in &engines {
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
    /// binding or any sibling conversations.
    pub fn set_conversation_engine(
        &mut self,
        conv_id: &str,
        engine_account_id: Option<String>,
        model_override: Option<String>,
    ) -> bool {
        let Some(conv) = self.conversations.iter_mut().find(|c| c.id == conv_id) else {
            return false;
        };
        conv.engine_account_id = engine_account_id;
        conv.model_override = model_override;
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
                if let Some(mid) = clean_model.filter(|m| !m.starts_with("eigna-")) {
                    return mid.to_string();
                }
                if let Some(default_mid) = acc
                    .model_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    return default_mid.to_string();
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
            return "Markets MCP".into();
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
                .filter(|m| acc.kind == EngineKind::Eigna || !m.starts_with("eigna-"))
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
            return "Markets MCP".into();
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
            EngineKind::OpenAiCompatible => "openai-compatible",
            EngineKind::Custom => "custom",
        };
        let id = if kind.is_local_cli() || matches!(kind, EngineKind::Ollama | EngineKind::LmStudio)
        {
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
            auth_mode: Some(
                if kind.is_local_cli() || matches!(kind, EngineKind::Ollama | EngineKind::LmStudio)
                {
                    AuthMode::LocalSubscription
                } else {
                    AuthMode::ApiKey
                },
            ),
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

    /// Returns the persisted reasoning effort for `agent_id` (defaults to `Medium`).
    pub fn coworker_reasoning_effort(&self, agent_id: &str) -> ReasoningEffort {
        self.engine_binding_for(agent_id)
            .map(|b| b.reasoning_effort)
            .or_else(|| self.coworker_by_id(agent_id).map(|c| c.reasoning_effort))
            .unwrap_or_default()
    }

    /// Updates ONLY `agent_id`'s reasoning effort without altering its model or other Bots.
    pub fn set_coworker_reasoning_effort(
        &mut self,
        agent_id: &str,
        effort: ReasoningEffort,
    ) -> AgentEngineBinding {
        let existing = self.engine_binding_for(agent_id).cloned();
        let binding = AgentEngineBinding {
            agent_id: agent_id.to_string(),
            engine_account_id: existing.as_ref().and_then(|b| b.engine_account_id.clone()),
            model_override: existing.as_ref().and_then(|b| b.model_override.clone()),
            reasoning_effort: effort,
            updated_at: Some("Just now".into()),
        };
        self.upsert_coworker_engine_binding(binding.clone());
        binding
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
                    .filter(|m| !m.starts_with("eigna-"))
                {
                    return mid.to_string();
                }
                if let Some(default_mid) = acc
                    .model_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    return default_mid.to_string();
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
            return "Markets MCP".into();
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
    /// preserving that Bot's configured `reasoning_effort`.
    pub fn set_coworker_engine(
        &mut self,
        agent_id: &str,
        engine_account_id: Option<String>,
        model_override: Option<String>,
    ) -> AgentEngineBinding {
        let reasoning_effort = self.coworker_reasoning_effort(agent_id);
        let binding = AgentEngineBinding {
            agent_id: agent_id.to_string(),
            engine_account_id,
            model_override,
            reasoning_effort,
            updated_at: Some("Just now".into()),
        };
        self.upsert_coworker_engine_binding(binding.clone());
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
                .filter(|m| acc.kind == EngineKind::Eigna || !m.starts_with("eigna-"))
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
        self.routines.len() < before
    }

    pub fn toggle_routine_enabled(&mut self, routine_id: &str) -> Option<bool> {
        let rtn = self.routines.iter_mut().find(|r| r.id == routine_id)?;
        rtn.enabled = !rtn.enabled;
        Some(rtn.enabled)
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
    }

    pub fn set_routine_reading(&mut self, reading: Option<RoutineReading>) {
        self.routine_reading = reading;
    }

    pub fn append_plugin_directory_page(&mut self, page: PagedPluginsResponse) {
        self.plugin_directory.append_page(page);
    }

    /// Applies a completed HQ-approved Eigna browser sign-in handoff: stores user/org metadata,
    /// populates synced Eigna models, and connects the `Eigna` engine account automatically.
    pub fn apply_eigna_sign_in(&mut self, account: EignaAccount, models: Vec<ModelItem>) {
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
            let current_valid = self
                .selected_model_id
                .as_deref()
                .is_some_and(|sel| models.iter().any(|m| m.id == sel));
            if !current_valid {
                self.selected_model_id = Some(default_model.clone());
            }
            self.models = models;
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
        let approved = account.approved;
        self.eigna_account = Some(account);
        self.hq_entitlement_verified = approved;
        self.eigna_sign_in_state = EignaSignInState::Idle;
        self.onboarding_completed = approved;
        self.warming_model_id = None;
    }

    /// Signs out of the connected Eigna account, wipes approval state, and re-locks the app.
    pub fn clear_eigna_sign_in(&mut self, keep_manual_api_models: bool) {
        self.clear_revealed_pq_secret();
        self.eigna_account = None;
        self.hq_entitlement_verified = false;
        self.onboarding_completed = false;
        self.eigna_sign_in_state = EignaSignInState::Idle;
        self.warming_model_id = None;
        self.company_switcher_open = false;
        self.user_menu_open = false;
        self.update_modal_open = false;
        self.route = Route::Onboarding;
        self.remove_engine_account(EIGNA_ACCOUNT_ENGINE_ID);
        if !keep_manual_api_models {
            self.models.clear();
            self.selected_model_id = None;
        }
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
            return "Markets MCP".into();
        }
        if let Some(acc) = self.resolved_engine_account_for(agent_id) {
            let chosen_model = self
                .coworker_selected_model_id(agent_id)
                .filter(|m| acc.kind == EngineKind::Eigna || !m.starts_with("eigna-"))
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

    /// Returns the persisted execution runtime mode (`LocalFree` or `EignaCloud`) for `coworker_id`.
    pub fn coworker_runtime_mode(&self, coworker_id: &str) -> SandboxRuntimeMode {
        self.coworker_by_id(coworker_id)
            .map(|cw| cw.runtime_mode)
            .unwrap_or(SandboxRuntimeMode::LocalFree)
    }

    /// Returns the live UI status chip for `coworker_id`, surfacing `UpgradeRequired`
    /// whenever a workspace is on `FreeLocal` and cloud mode is requested.
    pub fn coworker_cloud_status(&self, coworker_id: &str) -> CloudVmPowerState {
        let Some(cw) = self.coworker_by_id(coworker_id) else {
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

    /// Synchronizes saved and active cloud VM counters from persisted Bots.
    pub fn sync_cloud_quota_counts(&mut self) {
        let saved = self
            .coworkers
            .iter()
            .filter(|cw| cw.runtime_mode == SandboxRuntimeMode::EignaCloud)
            .count() as u32;
        let active = self
            .coworkers
            .iter()
            .filter(|cw| {
                cw.runtime_mode == SandboxRuntimeMode::EignaCloud
                    && cw.cloud_vm_state == CloudVmPowerState::Awake
            })
            .count() as u32;
        self.cloud_quota.saved_cloud_bots = saved;
        self.cloud_quota.active_cloud_vms = active;
    }

    /// Switches a Bot between `LocalFree` (`$0`) and `EignaCloud` with fail-closed quota checks.
    pub fn set_coworker_runtime_mode(
        &mut self,
        coworker_id: &str,
        mode: SandboxRuntimeMode,
    ) -> Result<(), QuotaError> {
        let Some(current) = self.coworker_by_id(coworker_id).map(|c| c.runtime_mode) else {
            return Ok(());
        };
        if current == mode {
            if mode == SandboxRuntimeMode::LocalFree {
                self.cloud_upgrade_notice = None;
            }
            return Ok(());
        }
        if mode == SandboxRuntimeMode::EignaCloud {
            self.sync_cloud_quota_counts();
            if let QuotaDecision::Deny(err) = self.cloud_quota.admit_create_bot(mode, false, 0) {
                self.cloud_upgrade_notice = Some(err.to_string());
                return Err(err);
            }
        }
        if let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == coworker_id) {
            cw.runtime_mode = mode;
            cw.cloud_vm_state = match mode {
                SandboxRuntimeMode::LocalFree => CloudVmPowerState::LocalOnly,
                SandboxRuntimeMode::EignaCloud => CloudVmPowerState::Sleeping,
            };
        }
        self.cloud_upgrade_notice = None;
        self.sync_cloud_quota_counts();
        self.refresh_local_device_hosted_bots();
        Ok(())
    }

    /// Resolves the outbound ACP [`SandboxEndpoint`] for `coworker_id`, enforcing cloud quota
    /// fail-closed before dispatching any cloud turn.
    pub fn resolve_coworker_sandbox_endpoint(
        &self,
        coworker_id: &str,
        workspace_root: &str,
    ) -> Result<SandboxEndpoint, QuotaError> {
        let mode = self.coworker_runtime_mode(coworker_id);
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
            .coworker_by_id(coworker_id)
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
        let node_id = derive_iroh_node_id(org_id, coworker_id, pq_fp);
        let pq_uri = crate::api::eigna_bot_uri(coworker_id)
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

    /// Creates a real Bot from a Bot-Spawns-Bot proposal, either reusing an existing own-weight
    /// model immediately ($0 extra training) or creating the Bot + queueing a new own-weight
    /// specialist model creation request.
    pub fn create_bot_from_spawn_proposal(
        &mut self,
        proposal_id: &str,
    ) -> Option<(CoWorker, Option<SpecialistModelCreationRequest>)> {
        let idx = self
            .spawn_proposals
            .iter()
            .position(|p| p.id == proposal_id)?;
        let proposal = self.spawn_proposals[idx].clone();
        let decision = proposal.effective_decision().clone();

        let mut num = self.coworkers.len() + 1;
        let mut new_id = format!("cw-spawned-{num}");
        while self.coworkers.iter().any(|c| c.id == new_id) {
            num += 1;
            new_id = format!("cw-spawned-{num}");
        }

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
            system_prompt: Some(proposal.proposed_instructions.clone()),
            model_id: bound_model_id.clone(),
            harness_id: bound_acc_id.clone(),
            reasoning_effort: ReasoningEffort::default(),
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: Some(self.current_device.device_id.clone()),
        };
        self.coworkers.push(coworker.clone());
        self.refresh_local_device_hosted_bots();
        self.set_coworker_engine(&new_id, bound_acc_id, bound_model_id);

        if let Some(p) = self.spawn_proposals.get_mut(idx) {
            p.status = SpawnProposalStatus::Created;
            p.creation_note = Some(note.clone());
        }
        self.status_banner = Some(note);
        Some((coworker, specialist_req))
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

    /// Resolves which Device (or Cloud VM) hosts `coworker_id`.
    pub fn bot_device_placement(&self, coworker_id: &str) -> BotDevicePlacement {
        if let Some(cw) = self.coworker_by_id(coworker_id) {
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

    /// Lists all local Bots hosted on `device_id` (Bots with `host_device_id: None` belong to `current_device`).
    pub fn bots_hosted_on_device(&self, device_id: &str) -> Vec<&CoWorker> {
        let is_local = device_id == self.current_device.device_id;
        self.coworkers
            .iter()
            .filter(|cw| {
                if cw.runtime_mode != SandboxRuntimeMode::LocalFree {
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
        let Some(cw) = self.coworkers.iter_mut().find(|c| c.id == coworker_id) else {
            return Err("Bot not found.".to_string());
        };
        cw.runtime_mode = SandboxRuntimeMode::LocalFree;
        cw.cloud_vm_state = CloudVmPowerState::LocalOnly;
        cw.host_device_id = normalized.or_else(|| Some(self.current_device.device_id.clone()));
        self.sync_cloud_quota_counts();
        self.refresh_local_device_hosted_bots();
        Ok(target_label)
    }
}

fn refresh_legacy_builtin_coworker_copy(coworkers: &mut [CoWorker]) {
    let defaults = default_coworkers();
    for cw in coworkers {
        let Some(fresh) = defaults.iter().find(|d| d.id == cw.id) else {
            continue;
        };
        if cw.id == "cw-coding" && cw.name.eq_ignore_ascii_case(concat!("Coding Co", "Worker")) {
            cw.name = fresh.name.clone();
        }
        if cw
            .system_prompt
            .as_deref()
            .is_some_and(|p| p.to_ascii_lowercase().contains(concat!("co", "worker")))
        {
            cw.system_prompt = fresh.system_prompt.clone();
        }
        let is_legacy_summary = cw.responsibilities.first().is_some_and(|s| {
            matches!(
                s.as_str(),
                "Helps with writing, synthesis, planning, and everyday decisions."
                    | "Reviews code, debugs issues, and writes clean, well-tested patches."
                    | "Breaks down complex questions, compares options, and highlights trade-offs."
                    | "Compares options and summarizes sources."
                    | "Calibrated quantile forecasts, volatility regimes, paper simulations, and human-gated trade proposals via local MCP."
                    | "Forecasts, risk checks, and trade drafts."
            )
        });
        if is_legacy_summary {
            cw.responsibilities = fresh.responsibilities.clone();
        }
    }
}

pub fn markets_specialist_coworker() -> CoWorker {
    CoWorker {
        id: "cw-markets".into(),
        name: "Markets Specialist".into(),
        role: "Markets & risk".into(),
        status: "idle".into(),
        responsibilities: vec!["Forecasts, risk, and trade drafts.".into()],
        ownerless: false,
        outfit_id: Some("b03".into()),
        system_prompt: Some(
            "You are Markets Specialist. Report forecasts, volatility, and risk bounds clearly, and pause any trade proposal for inline approval in the chat.".into(),
        ),
        model_id: None,
        harness_id: None,
        reasoning_effort: ReasoningEffort::default(),
        runtime_mode: SandboxRuntimeMode::LocalFree,
        cloud_vm_state: CloudVmPowerState::LocalOnly,
        host_device_id: None,
    }
}

fn default_coworkers() -> Vec<CoWorker> {
    vec![
        CoWorker {
            id: "cw-general".into(),
            name: "General Assistant".into(),
            role: "Everyday work".into(),
            status: "idle".into(),
            responsibilities: vec!["Writing, planning, and daily tasks.".into()],
            ownerless: false,
            outfit_id: Some("b01".into()),
            system_prompt: Some(
                "You are General Assistant, a clear, concise, practical Bot.".into(),
            ),
            model_id: None,
            harness_id: None,
            reasoning_effort: ReasoningEffort::default(),
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: None,
        },
        CoWorker {
            id: "cw-coding".into(),
            name: "Coding Bot".into(),
            role: "Engineering".into(),
            status: "idle".into(),
            responsibilities: vec!["Writes, reviews, and fixes code.".into()],
            ownerless: false,
            outfit_id: Some("b02".into()),
            system_prompt: Some(
                "You are Coding Bot, a senior software engineer. Keep answers direct, accurate, and actionable.".into(),
            ),
            model_id: None,
            harness_id: None,
            reasoning_effort: ReasoningEffort::default(),
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: None,
        },
        CoWorker {
            id: "cw-research".into(),
            name: "Research Scout".into(),
            role: "Research".into(),
            status: "idle".into(),
            responsibilities: vec!["Compares options and sources.".into()],
            ownerless: false,
            outfit_id: Some("b06".into()),
            system_prompt: Some(
                "You are Research Scout, a clear analyst who structures findings and notes uncertainty.".into(),
            ),
            model_id: None,
            harness_id: None,
            reasoning_effort: ReasoningEffort::default(),
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: None,
        },
        markets_specialist_coworker(),
    ]
}

fn default_plugin_catalog() -> PluginDirectoryState {
    PluginDirectoryState {
        apps: vec![
            DirectoryPluginApp {
                slug: "github".into(),
                name: "GitHub".into(),
                description: "Repositories, issues and pull requests".into(),
                logo: None,
                categories: vec!["developer".into()],
                action_count: 42,
                permission_count: Some(3),
                scoped_action_count: Some(42),
                enabled: false,
            },
            DirectoryPluginApp {
                slug: "slack".into(),
                name: "Slack".into(),
                description: "Team channels, digests and status updates".into(),
                logo: None,
                categories: vec!["communication".into()],
                action_count: 25,
                permission_count: Some(4),
                scoped_action_count: Some(25),
                enabled: false,
            },
            DirectoryPluginApp {
                slug: "linear".into(),
                name: "Linear".into(),
                description: "Issue tracking, sprints and roadmap cycles".into(),
                logo: None,
                categories: vec!["productivity".into(), "developer".into()],
                action_count: 18,
                permission_count: Some(2),
                scoped_action_count: Some(18),
                enabled: false,
            },
            DirectoryPluginApp {
                slug: "notion".into(),
                name: "Notion".into(),
                description: "Company wiki, specs and meeting notes".into(),
                logo: None,
                categories: vec!["productivity".into()],
                action_count: 22,
                permission_count: Some(2),
                scoped_action_count: Some(22),
                enabled: false,
            },
            DirectoryPluginApp {
                slug: "google-drive".into(),
                name: "Google Drive".into(),
                description: "Shared company documents, policies and decks".into(),
                logo: None,
                categories: vec!["productivity".into()],
                action_count: 28,
                permission_count: Some(2),
                scoped_action_count: Some(28),
                enabled: false,
            },
            DirectoryPluginApp {
                slug: "gmail".into(),
                name: "Gmail".into(),
                description: "Inbox triage, thread summaries and drafts".into(),
                logo: None,
                categories: vec!["communication".into()],
                action_count: 20,
                permission_count: Some(2),
                scoped_action_count: Some(20),
                enabled: false,
            },
        ],
        total: 12,
        next_cursor: Some("6".into()),
        query: String::new(),
    }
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
        assert_eq!(state.coworkers.len(), 4);
        assert_eq!(state.coworkers[0].outfit_id.as_deref(), Some("b01"));
        assert_eq!(state.coworkers[1].outfit_id.as_deref(), Some("b02"));
        assert_eq!(state.coworkers[2].outfit_id.as_deref(), Some("b06"));
        assert_eq!(state.coworkers[3].id, "cw-markets");
        assert_eq!(state.coworkers[3].name, "Markets Specialist");
        assert_eq!(state.coworkers[3].outfit_id.as_deref(), Some("b03"));
        assert!(state.auto_router_enabled);
        assert!(!state.eigna_only_mode);
        assert_eq!(state.markets_mcp_url, DEFAULT_MARKETS_MCP_URL);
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
    fn sidebar_has_only_bots_routines_models_and_settings_exposes_unified_tabs() {
        let nav_labels: Vec<&str> = Route::NAV.into_iter().map(Route::label).collect();
        assert_eq!(nav_labels, vec!["Bots", "Routines", "Models"]);
        assert!(!Route::NAV.contains(&Route::Computer));
        assert!(!Route::NAV.contains(&Route::Plugins));
        assert!(!Route::NAV.contains(&Route::Imports));
        assert!(!Route::NAV.contains(&Route::Forge));

        let settings_labels: Vec<&str> = SettingsTab::ALL
            .into_iter()
            .map(SettingsTab::label)
            .collect();
        assert_eq!(
            settings_labels,
            vec!["General", "Devices", "Plugins", "Shared VM", "Imports"]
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
            name: Some("Omar".into()),
            role: "admin".into(),
            org_id: "org-eigna".into(),
            org_slug: "eigna-labs".into(),
            org_name: "Eigna Labs".into(),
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
        }];

        state.apply_eigna_sign_in(account.clone(), models);
        assert!(state.is_hq_approved());
        assert_eq!(state.eigna_account, Some(account));
        assert_eq!(state.user_name, "Omar");
        assert_eq!(state.company, "Eigna Labs");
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
        // Changing General Assistant's effort to None ("Off") leaves Coding Bot untouched.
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
            ReasoningEffort::None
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
            ReasoningEffort::None
        );
        assert_eq!(
            reloaded.coworker_selected_model_id("cw-coding"),
            Some(DEFAULT_EIGNA_MODEL_ID)
        );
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
            vec!["gemini-4-neon-medium", "claude-opus-5-5-high"]
        );
        assert_eq!(acc.model_id.as_deref(), Some("gemini-4-neon-medium"));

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
            "claude-opus-5-5-high"
        );
    }

    #[test]
    fn coworker_runtime_mode_enforces_free_subscription_gate_and_persists_pro_cloud_endpoint() {
        let mut state = AppState::bootstrap();
        assert_eq!(
            state.coworker_runtime_mode("cw-coding"),
            SandboxRuntimeMode::LocalFree
        );
        assert_eq!(
            state.coworker_cloud_status("cw-coding"),
            CloudVmPowerState::LocalOnly
        );

        // Free Local rejects switching to Eigna Cloud fail-closed with a non-blocking upgrade hint.
        let free_err = state
            .set_coworker_runtime_mode("cw-coding", SandboxRuntimeMode::EignaCloud)
            .unwrap_err();
        assert!(matches!(
            free_err,
            QuotaError::CloudRequiresSubscription { .. }
        ));
        assert!(state.cloud_upgrade_notice.is_some());
        assert_eq!(
            state.coworker_runtime_mode("cw-coding"),
            SandboxRuntimeMode::LocalFree
        );

        // Local endpoint resolves free with zero cloud quota required.
        let local_ep = state
            .resolve_coworker_sandbox_endpoint("cw-coding", "/tmp/work")
            .unwrap();
        assert!(!local_ep.is_cloud());

        // Pro Cloud admits cloud runtime and derives an iroh P2P eigna:// PQ endpoint.
        state.cloud_quota = CloudQuotaSnapshot::for_plan(CloudPlanTier::ProCloud);
        state
            .set_coworker_runtime_mode("cw-coding", SandboxRuntimeMode::EignaCloud)
            .unwrap();
        assert_eq!(state.cloud_quota.saved_cloud_bots, 1);
        assert_eq!(
            state.coworker_cloud_status("cw-coding"),
            CloudVmPowerState::Sleeping
        );

        let cloud_ep = state
            .resolve_coworker_sandbox_endpoint("cw-coding", "/tmp/work")
            .unwrap();
        assert!(cloud_ep.is_cloud());
        assert_eq!(cloud_ep.pq_uri(), Some("eigna://bot/cw-coding"));
        assert!(cloud_ep.validate().is_ok());

        // Round-trip persistence retains both per-Bot runtime mode and cloud quota tier.
        let persisted = state.to_persisted();
        let mut reloaded = AppState::bootstrap();
        reloaded.apply_persisted(persisted);
        assert_eq!(
            reloaded.coworker_runtime_mode("cw-coding"),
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
        assert_eq!(
            state.coworker_by_id("cw-coding").map(|c| c.name.as_str()),
            Some("Coding Bot")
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

        // 2. Persisted legacy state.json ("Coding CoWorker") cleanly migrates to "Coding Bot"
        // while keeping internal JSON persistence keys backward-compatible.
        let mut persisted = state.to_persisted();
        if let Some(coding) = persisted.coworkers.iter_mut().find(|c| c.id == "cw-coding") {
            coding.name = format!("Coding {forbidden_mixed}");
            coding.system_prompt = Some(format!("You are Coding {forbidden_mixed}."));
        }
        let mut migrated = AppState::bootstrap();
        migrated.apply_persisted(persisted);
        let coding = migrated.coworker_by_id("cw-coding").unwrap();
        assert_eq!(coding.name, "Coding Bot");
        assert!(coding
            .system_prompt
            .as_deref()
            .unwrap_or_default()
            .contains("Coding Bot"));

        // 3. Static scan across desktop-gpui and sandboxd sources: forbid mixed-case user copy
        // "CoWorker"/"CoWorkers" in every non-test string literal.
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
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
        assert!(state.learn_from_external_harnesses);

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

        // Changing ONLY conv-1 to AGY · gemini-4-neon-xhigh must NOT flip conv-2 or General Assistant's default.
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
            "gemini-4-neon-xhigh"
        );
        assert_eq!(
            state.effective_binding_for_conversation("conv-1"),
            (
                Some("eng-antigravity-local".into()),
                Some("gemini-4-neon-xhigh".into())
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
            "gemini-4-neon-xhigh"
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
}
