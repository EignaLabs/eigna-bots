use crate::acp::plugin_mcp_servers_from_enabled;
use crate::api::{
    build_handoff_url, build_provider_handoff_url, exchange_eigna_handoff,
    fetch_eigna_models_with_session, fetch_eigna_session_with_plan, fetch_org_brand_theme,
    generate_pkce_s256, is_eigna_session_expired_error, put_org_brand_theme,
    resolve_eigna_gateway_url, start_eigna_handoff, switch_eigna_org, BrandThemePalette,
    ChatMessage, GeneratedMediaKind, HandoffExchangeOutcome, HandoffStatus, OrgThemeError,
};
use crate::avatar::{
    derive_coworker_bot_dna, image_for_coworker, image_for_custom_or_outfit,
    persist_custom_avatar_png,
};
use crate::bot_spawner::{
    build_bot_spawn_proposal_for_caller, detect_create_group_intent,
    submit_specialist_model_creation, ReqwestSpecialistTransport, SpecialistModelCreationOutcome,
    SpecialistModelCreationRequest,
};
use crate::bot_sync::{
    merge_synced_bots_snapshot, pull_and_reconcile_bot_sync, pull_bot_sync_if_newer,
    push_bot_sync_with_retry, BotSyncSnapshot,
};
use crate::chat_selection::{
    extract_selected_conversation_text, hit_test_chat_text_position,
    sanitize_conversation_message_text, select_all_conversation_bounds,
    should_copy_conversation_selection, should_select_all_conversation, ChatSelectionState,
    ChatTextLayoutRegistry, ClearConversationSelection, CopyConversationSelection,
    SelectAllConversation,
};
use crate::cloud_vms::{
    clear_cloud_vm_files, decode_screen_base64_to_render_image, delete_cloud_vm_if_exists,
    exec_cloud_vm, fetch_cloud_vm_channels, fetch_cloud_vm_screen, format_cloud_vm_exec_output,
    generate_bot_avatar, is_forbidden_cloud_vm_model, list_cloud_vm_files, list_cloud_vms,
    normalize_browser_url, pause_cloud_vm, provision_cloud_vm, render_qr_to_image,
    run_cloud_vm_terminal, send_cloud_vm_channel_action, send_cloud_vm_input,
    should_apply_screen_frame, start_cloud_vm_channel_pair, sync_cloud_vm_vault,
    valid_cloud_bot_id, wake_cloud_vm, ChannelActionPayload, ChannelPairingRequest, ChannelState,
    CloudGatewayAuth, CloudVmError, CloudVmFileEntry, CloudVmInputPayload, CloudVmRemotePowerState,
    CloudVmScreenResponse, CreateCloudVmPayload, StartChannelPairPayload,
    CYBERSECURITY_CLOUD_BLOCKED_MSG, DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS, DEFAULT_CLOUD_VM_TEST_CMD,
};
use crate::cross_harness_learning::{
    append_observation_jsonl, capture_external_harness_turn, clear_observations_jsonl,
    default_learning_queue_path, save_observations_jsonl, sync_observations_to_bucket_if_opted_in,
    CaptureTurnInput, ReqwestBucketTransport,
};
use crate::devices::{
    default_eigna_device_dir, detect_and_persist_local_device, dispatch_to_remote_device,
    fetch_workspace_devices, send_device_heartbeat, DeviceHeartbeatPayload, DeviceMeshAuth,
    RemoteBotPromptPayload, ReqwestDeviceMeshTransport,
};
use crate::engines::{
    discover_provider_models, is_image_attachment, is_supported_reference_video_extension,
    AttachmentRoute, AuthMode, EngineAccount, EngineKind, MediaGenMode, VideoAspectPreset,
};
use crate::executor::{
    execute_chat, execute_media_via_pq_acp, generate_eigna_image, generate_eigna_video,
    humanize_acp_turn_error, resolve_execution_target, sync_eigna_models, test_engine_target,
    validate_reference_video_bytes, BotAcpBroker, BotAcpDelegationOutcome, BotAcpDelegationPolicy,
    BotAcpDelegationRequest, ChatExecutionRequest, CloudVmAcpContext, EignaImageGenerationRequest,
    EignaVideoGenerationRequest, ExecutionTarget, MAX_REFERENCE_VIDEO_BYTES,
};
use crate::handoff_callback::{
    plan_a_initial_wait_ms, wait_for_callback_or_cancel, CallbackWaitOutcome,
    LoopbackCallbackListener, DEFAULT_CALLBACK_ADDR, PLAN_B_POLL_INTERVAL_MS,
};
use crate::harness_icons::{render_harness_avatar_badge, render_harness_logo_tile};
use crate::i18n::{t, AppLanguage};
use crate::local_detect::detect_all_local_engines;
use crate::local_sessions::scan_local_sessions;
use crate::mcp_client::DEFAULT_MARKETS_MCP_URL;
use crate::permissions::open_target;
#[cfg(target_os = "macos")]
use crate::permissions::{prompt_accessibility_access, PermissionKind, PermissionStatus};
use crate::plugin_oauth_client::{run_one_click_plugin_oauth_flow_with_account, PluginOAuthError};
use crate::plugin_runtime::{
    discover_custom_mcp_plugin, now_epoch_secs, parse_edel_markets_config,
    run_gmail_oauth_pkce_flow, test_connected_plugin_with_gateway, verify_api_token_plugin,
    PluginApiEndpoints, PluginToolRuntimeSnapshot,
};
use crate::plugins::{
    builtin_plugin_auth_kind, builtin_plugin_spec, custom_mcp_preset_by_id, oauth_provider_display,
    slugify_custom_mcp_name, supports_broker_oauth, supports_multi_account, CustomMcpPlugin,
    PluginAuthKind,
};
use crate::pq_vault::PqVaultIdentity;
use crate::router::{route_turn, RouteRequest};
use crate::routines::{
    current_local_wall_clock, is_routine_due, merge_cloud_routines, RoutineLastRun,
};
use crate::state::{
    active_cloud_plan_badge_label, asset_skeleton_kind_for, cloud_subscribe_url,
    coworker_uses_cybersecurity_model, directives_require_bots_sync, initials_for_name,
    is_immutable_orchestrator_bot, sanitize_sidebar_preview, sidebar_bot_host_tag,
    sidebar_profile_lines, ActiveMediaGeneration, AppState, AssetSkeletonKind, BotPanelTab,
    CloudPlanTier, CloudVmPowerState, EignaSignInState, PlannedBotAcpDelegation, QuotaError, Route,
    SandboxRuntimeMode, SettingsTab, SidebarBotContextMenu, ORCHESTRATOR_BOT_NAME,
};
use crate::storage::{
    clear_bot_workspace_files, default_config_dir, export_encrypted_backup,
    issue_and_store_hq_entitlement, load_secrets_with_status, normalize_account_email,
    remove_bot_workspace_dir, save_secrets_to_dir, verify_stored_hq_entitlement,
    PluginSecretRecord, SecretStore,
};
use crate::text_input::{TextInput, TextInputEvent};
use crate::theme::{ActiveBrandTheme, ThemeMode, UiFontFamily};
use crate::updater::{
    check_for_updates, download_and_stage_update, resolve_current_macos_app_bundle,
    resolve_manifest_url, spawn_swap_and_relaunch_helper, UpdateState, CURRENT_APP_VERSION,
};
use crate::vault_sync::{
    pull_user_vault_secrets_from_gateway, sanitize_vault_record_id,
    sync_encrypted_record_to_gateway, sync_local_public_key_to_gateway,
    sync_user_vault_secrets_to_gateway,
};
use crate::views::{
    approvals, bot_panel, chat, coworkers,
    forge::{self, LookCarouselTarget},
    home, models, onboarding,
    plan_badge::{render_plan_badge, render_trial_badge, PlanBadgeHoverState, PlanBadgeSize},
    plugins, routines, settings,
};
use crate::vm_runtime::{
    exec_in_shared_vm_with_env, humanize_vm_runtime_error, inspect_shared_vm, reset_shared_vm,
    run_local_bot_command_with_env, sleep_shared_vm, validate_remote_ssh_host, wake_shared_vm,
    VmPowerState,
};
use crate::zk_data::{
    reveal_recovery_secret_from_dir, SystemPasskeyVerifier, ZkRecordKind, REVEALED_SECRET_TTL_SECS,
};
use base64::Engine as _;
use gpui::{
    div, img, prelude::*, px, rgba, svg, AnyElement, Bounds, ClipboardItem, Context, Entity,
    FocusHandle, Focusable, FontWeight, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent,
    MouseUpEvent, ObjectFit, PathPromptOptions, Pixels, Render, RenderImage, Rgba, ScrollHandle,
    SharedString, Subscription, Window,
};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const MAX_CACHED_INLINE_VIDEOS: usize = 3;
const MAX_CACHED_VIDEO_POSTERS: usize = 12;

/// Bounded in-memory LRU cache of pre-decoded BGRA `RenderImage` frames and posters so inline
/// video playback paints synchronously on every tick with zero blank flash frames.
#[derive(Default)]
pub(crate) struct InlineVideoFrameCache {
    frames: HashMap<String, Vec<Arc<RenderImage>>>,
    frame_order: VecDeque<String>,
    posters: HashMap<String, Arc<RenderImage>>,
    poster_order: VecDeque<String>,
}

impl InlineVideoFrameCache {
    pub(crate) fn get_frames(&self, msg_id: &str) -> Option<&[Arc<RenderImage>]> {
        self.frames.get(msg_id).map(Vec::as_slice)
    }

    pub(crate) fn insert_frames(&mut self, msg_id: String, frames: Vec<Arc<RenderImage>>) {
        if frames.is_empty() {
            return;
        }
        self.frame_order.retain(|id| id != &msg_id);
        self.frame_order.push_back(msg_id.clone());
        self.frames.insert(msg_id, frames);
        while self.frame_order.len() > MAX_CACHED_INLINE_VIDEOS {
            if let Some(evicted) = self.frame_order.pop_front() {
                self.frames.remove(&evicted);
            }
        }
    }

    pub(crate) fn get_poster(&self, msg_id: &str) -> Option<Arc<RenderImage>> {
        self.posters.get(msg_id).cloned()
    }

    pub(crate) fn insert_poster(&mut self, msg_id: String, poster: Arc<RenderImage>) {
        self.poster_order.retain(|id| id != &msg_id);
        self.poster_order.push_back(msg_id.clone());
        self.posters.insert(msg_id, poster);
        while self.poster_order.len() > MAX_CACHED_VIDEO_POSTERS {
            if let Some(evicted) = self.poster_order.pop_front() {
                self.posters.remove(&evicted);
            }
        }
    }
}

/// Ephemeral GPU-ready live framebuffer state for a Bot's isolated Cloud microVM screen.
#[derive(Default)]
pub struct CloudVmLiveScreenState {
    pub frame: Option<Arc<RenderImage>>,
    pub width: u32,
    pub height: u32,
    pub url: String,
    pub title: String,
    pub cwd: String,
    pub has_browser: bool,
    pub has_terminal: bool,
    pub loading: bool,
    pub last_error: Option<String>,
    pub screen_seq: u64,
    pub last_applied_seq: u64,
    pub input_in_flight: u32,
    pub in_flight_label: Option<String>,
    pub click_indicator: Option<(f32, f32, bool, std::time::Instant)>,
}

/// Ephemeral remote directory listing for a Bot's isolated Cloud microVM `Files` tab.
#[derive(Clone, Default)]
pub struct CloudVmLiveFilesState {
    pub path: String,
    pub entries: Vec<CloudVmFileEntry>,
    pub loading: bool,
    pub last_error: Option<String>,
}

pub struct EignaBotsShell {
    pub state: AppState,
    pub secrets: SecretStore,
    pub root_focus: FocusHandle,
    // Reusable real TextInput entities across every view
    pub search_input: Entity<TextInput>,
    pub chat_composer: Entity<TextInput>,
    pub home_composer: Entity<TextInput>,
    pub engine_endpoint_input: Entity<TextInput>,
    pub engine_key_input: Entity<TextInput>,
    pub forge_name_input: Entity<TextInput>,
    pub forge_role_input: Entity<TextInput>,
    pub forge_instructions_input: Entity<TextInput>,
    pub forge_api_key_input: Entity<TextInput>,
    pub forge_avatar_prompt_input: Entity<TextInput>,
    pub edit_bot_name_input: Entity<TextInput>,
    pub edit_bot_role_input: Entity<TextInput>,
    pub edit_bot_avatar_prompt_input: Entity<TextInput>,
    pub routine_input: Entity<TextInput>,
    pub settings_user_input: Entity<TextInput>,
    pub settings_company_input: Entity<TextInput>,
    pub settings_eigna_url_input: Entity<TextInput>,
    pub settings_eigna_key_input: Entity<TextInput>,
    pub settings_markets_mcp_input: Entity<TextInput>,
    pub plugin_oauth_client_id_input: Entity<TextInput>,
    pub plugin_oauth_client_secret_input: Entity<TextInput>,
    pub plugin_account_label_input: Entity<TextInput>,
    pub plugin_api_token_input: Entity<TextInput>,
    pub custom_mcp_name_input: Entity<TextInput>,
    pub custom_mcp_url_input: Entity<TextInput>,
    pub custom_mcp_token_input: Entity<TextInput>,
    pub vm_ssh_host_input: Entity<TextInput>,
    pub create_group_name_input: Entity<TextInput>,
    pub bot_rename_input: Entity<TextInput>,
    // Live Cloud microVM desktop controls (`Screen` URL bar, `Terminal` input, `Take over` focus & framebuffers)
    pub vm_url_input: Entity<TextInput>,
    pub vm_terminal_input: Entity<TextInput>,
    pub vm_screen_focus: FocusHandle,
    pub vm_screen_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    pub vm_modal_screen_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    pub vm_screens: HashMap<String, CloudVmLiveScreenState>,
    pub vm_files: HashMap<String, CloudVmLiveFilesState>,
    pub channel_qr_cache: HashMap<String, Arc<RenderImage>>,
    // Per-user Vault secret inputs (always masked by default)
    pub vault_new_key_input: Entity<TextInput>,
    pub vault_new_value_input: Entity<TextInput>,
    pub vault_row_inputs: HashMap<String, Entity<TextInput>>,
    // Organization Brand Theming hex inputs (1:1 with app.eigna.ai)
    pub theming_primary_input: Entity<TextInput>,
    pub theming_accent_input: Entity<TextInput>,
    pub theming_bg_input: Entity<TextInput>,
    // v0.16.0 Voice Cloning & Per-Bot Skills/Commands inputs + native WAV playback controller
    pub voice_clone_name_input: Entity<TextInput>,
    pub voice_clone_ref_text_input: Entity<TextInput>,
    pub bot_skill_name_input: Entity<TextInput>,
    pub bot_skill_body_input: Entity<TextInput>,
    pub canvas_change_input: Entity<TextInput>,
    pub(crate) bot_voice_player: crate::bot_voice::BotVoicePlayer,
    pub(crate) voice_recorder: crate::voice_recorder::VoiceRecorder,
    voice_play_run_id: u64,
    // Full-conversation drag-to-select state & per-frame painted text layout registry
    pub chat_selection: ChatSelectionState,
    pub chat_selection_focus: FocusHandle,
    pub chat_text_layouts: ChatTextLayoutRegistry,
    // Chat message feed scroll handle & auto-scroll-to-bottom state
    pub chat_scroll_handle: ScrollHandle,
    pub chat_auto_scroll: chat::ChatAutoScrollState,
    // Metallic plan badge hover/pointer sheen tracking (0% idle CPU)
    plan_badge_hovers: HashMap<String, PlanBadgeHoverState>,
    plan_badge_anim_running: bool,
    // Pre-decoded BGRA GPU frame cache for zero-flicker inline video playback
    pub(crate) inline_video_cache: InlineVideoFrameCache,
    // Synchronized native audio player with RAII Drop cleanup for inline MP4 playback
    pub(crate) video_audio: crate::video_audio::VideoAudioController,
    // Active execution, live Bot-to-Bot ACP delegations, auto-updater, warming poll & live sync tracking
    active_run_cancel: Option<Arc<AtomicBool>>,
    active_run_id: u64,
    active_delegation_cancels: Vec<Arc<AtomicBool>>,
    sign_in_cancel: Option<Arc<AtomicBool>>,
    sign_in_run_id: u64,
    update_download_cancel: Option<Arc<AtomicBool>>,
    update_download_run_id: u64,
    revealed_secret_run_id: u64,
    vm_screen_poll_run_id: u64,
    channel_pairing_poll_run_id: u64,
    warming_poll_run_id: u64,
    live_bot_sync_loop_started: bool,
    plugin_connect_cancel: Option<Arc<AtomicBool>>,
    plugin_connect_run_id: u64,
    routine_scheduler_started: bool,
    running_routine_ids: std::collections::HashSet<String>,
    _local_acp_listener: Option<crate::acp_server::LocalAcpListener>,
    remote_acp_listener: Option<crate::acp_server::RemoteAcpTcpListener>,
    acp_request_tx: Option<std::sync::mpsc::Sender<crate::acp_server::LiveAcpBridgeRequest>>,
    detected_tailscale_ip: Option<String>,
    acp_bridge: crate::acp_server::LiveAcpBridgeState,
    _subscriptions: Vec<Subscription>,
}

pub const SIGN_IN_INITIAL_STATUS_DETAIL: &str =
    "Opened app.eigna.ai in your browser. Finish signing in to unlock Eigna Bots.";
/// 15 * 200ms = 3s interval (max 20 req/min, safely under the gateway's 30 req/min limit).
pub const SIGN_IN_POLL_TICKS_200MS: usize = 15;
/// Extra 3s backoff when the gateway returns HTTP 429.
pub const SIGN_IN_RATE_LIMIT_BACKOFF_TICKS_200MS: usize = 15;

/// Decides backoff ticks (in 200ms increments) and optional `WaitingForBrowser.status_detail`
/// update when a sign-in handoff exchange poll fails.
pub fn handoff_poll_error_decision(err: &str, consecutive_errors: u32) -> (usize, Option<String>) {
    let trimmed = err.trim();
    if trimmed.contains("HTTP 429") || trimmed.to_ascii_lowercase().contains("too many requests") {
        return (
            SIGN_IN_RATE_LIMIT_BACKOFF_TICKS_200MS,
            Some("Checking sign-in again in a few seconds…".to_string()),
        );
    }
    if consecutive_errors >= 2 {
        let detail = if trimmed.is_empty() {
            "Sign-in check failed. Click Open again or retry.".to_string()
        } else {
            format!("Sign-in check error: {trimmed}")
        };
        return (0, Some(detail));
    }
    (0, None)
}

fn copy_to_system_clipboard(text: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = Command::new("/usr/bin/pbcopy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| format!("Could not launch pbcopy: {err}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(text.as_bytes())
                .map_err(|err| format!("Could not write to pbcopy: {err}"))?;
        }
        let status = child
            .wait()
            .map_err(|err| format!("pbcopy wait failed: {err}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("pbcopy exited with a non-zero status.".into())
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = text;
        Ok(())
    }
}

fn parse_start_route() -> Option<(Route, Option<SettingsTab>)> {
    let raw = std::env::var("EIGNA_BOTS_START_ROUTE").ok()?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "home" => Some((Route::Home, None)),
        "chat" => Some((Route::Chat, None)),
        "bots" | "coworkers" => Some((Route::CoWorkers, None)),
        "approvals" => Some((Route::Approvals, None)),
        "routines" => Some((Route::Routines, None)),
        "computer" | "vm" | "shared-vm" | "settings:shared-vm" => {
            Some((Route::Settings, Some(SettingsTab::SharedVm)))
        }
        "plugins" | "settings:plugins" => Some((Route::Settings, Some(SettingsTab::Plugins))),
        "vault" | "settings:vault" => Some((Route::Settings, Some(SettingsTab::Vault))),
        "theming" | "theme" | "settings:theming" => {
            Some((Route::Settings, Some(SettingsTab::Theming)))
        }
        "devices" | "settings:devices" => Some((Route::Settings, Some(SettingsTab::Devices))),
        "engines" | "harnesses" | "settings:harnesses" | "settings:security" | "settings" => {
            Some((Route::Settings, Some(SettingsTab::General)))
        }
        "imports" | "settings:imports" => Some((Route::Settings, Some(SettingsTab::Imports))),
        "models" => Some((Route::Models, None)),
        "forge" => Some((Route::Forge, None)),
        "onboarding" => Some((Route::Onboarding, None)),
        _ => None,
    }
}

fn parse_start_theme() -> Option<ThemeMode> {
    let raw = std::env::var("EIGNA_BOTS_START_THEME").ok()?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "light" => Some(ThemeMode::Light),
        "dark" => Some(ThemeMode::Dark),
        _ => None,
    }
}

#[cfg(test)]
const LIVE_DUPLEX_SELECTED_BANNER: &str = "Live Duplex voice mode selected. Attach an audio clip or use text while real-time mic streaming finishes connecting.";
#[cfg(test)]
const LIVE_DUPLEX_OFF_BANNER: &str = "Live Duplex voice mode turned off.";
#[cfg(test)]
const DICTATION_SELECTED_BANNER: &str =
    "Audio transcription uses /v1/audio/transcriptions. Attach a .wav or .mp3 clip.";
#[cfg(test)]
const DICTATION_OFF_BANNER: &str = "Audio transcription mode turned off.";

impl EignaBotsShell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        crate::pq_vault::install_pq_tls_provider();
        let config_dir = default_config_dir();
        let mut state = AppState::load_or_bootstrap_from(&config_dir);
        let (secrets, vault_status) = load_secrets_with_status(&config_dir);
        state.reconcile_plugins_with_secrets(&secrets);
        if vault_status.migrated_from_plaintext {
            state.status_banner = Some("Moved saved keys to encrypted vault.".into());
        }
        state.pq_vault_status = vault_status;
        let device_dir = default_eigna_device_dir();
        let local_bot_ids: Vec<String> = state
            .coworkers
            .iter()
            .filter(|cw| {
                cw.runtime_mode == SandboxRuntimeMode::LocalFree && cw.host_device_id.is_none()
            })
            .map(|cw| cw.id.clone())
            .collect();
        let detected_device = detect_and_persist_local_device(
            &device_dir,
            &state.pq_vault_status.full_fingerprint,
            local_bot_ids,
        );
        state.set_current_device(detected_device);
        let has_session_cookie = secrets.eigna_session_cookie().is_some();
        let entitlement_verified = state
            .eigna_account
            .as_ref()
            .is_some_and(|account| verify_stored_hq_entitlement(&config_dir, &secrets, account));
        state.hydrate_startup_auth(entitlement_verified, has_session_cookie);
        // Strict Mandatory Sign-In & Workspace Approval Gate: lock the entire workspace until signed in.
        if !state.is_hq_approved() {
            state.route = Route::Onboarding;
        } else {
            if state.should_show_onboarding_modal() {
                state.onboarding_modal_open = true;
                state.whats_new_modal_open = false;
            } else if state.should_show_whats_new_modal() {
                state.whats_new_modal_open = true;
            }
            if let Some((route, settings_tab)) = parse_start_route() {
                state.route = route;
                if let Some(tab) = settings_tab {
                    state.settings_tab = tab;
                }
            }
        }
        if let Some(theme) = parse_start_theme() {
            state.theme_mode = theme;
        }
        state.refresh_permissions();
        cx.set_global(state.theme_mode);
        cx.set_global(ActiveBrandTheme(state.active_brand_theme().cloned()));

        let root_focus = cx.focus_handle();

        let search_placeholder = t(state.language, "nav.search");
        let search_input = cx.new(|cx| {
            TextInput::new("sidebar-search-input", search_placeholder, cx)
                .borderless(true)
                .compact(true)
                .min_height(22.0)
        });

        let active_cw_name = state
            .coworker_by_id(&state.selected_coworker_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Bot".into());

        let chat_composer = cx.new(|cx| {
            TextInput::new(
                "chat-composer-input",
                format!("Message {active_cw_name}..."),
                cx,
            )
            .multiline(true)
            .borderless(true)
            .min_height(32.0)
            .accepts_image_paste(true)
        });

        let home_composer = cx.new(|cx| {
            TextInput::new("home-composer-text", "Message...", cx)
                .multiline(true)
                .borderless(true)
                .min_height(40.0)
                .accepts_image_paste(true)
        });

        let default_kind = state.engine_form_kind;
        let engine_endpoint_input = cx.new(|cx| {
            TextInput::new(
                "engine-endpoint-input",
                default_kind.base_url_placeholder(),
                cx,
            )
            .with_initial(default_kind.default_endpoint().unwrap_or(""))
            .compact(true)
        });
        let engine_key_input = cx.new(|cx| {
            TextInput::new("engine-key-input", default_kind.api_key_placeholder(), cx)
                .masked(true)
                .compact(true)
        });

        let forge_name_input =
            cx.new(|cx| TextInput::new("forge-name-input", "Release Engineer", cx).compact(true));
        let forge_role_input =
            cx.new(|cx| TextInput::new("forge-role-input", "Code review", cx).compact(true));
        let forge_instructions_input = cx.new(|cx| {
            TextInput::new("forge-instructions-input", "Be concise and direct", cx)
                .multiline(true)
                .compact(true)
                .min_height(36.0)
        });
        let forge_api_key_input = cx.new(|cx| {
            TextInput::new("forge-api-key-input", "Paste API key", cx)
                .masked(true)
                .compact(true)
        });

        let routine_input = cx.new(|cx| {
            TextInput::new(
                "routine-sentence-input",
                "Every 30 minutes check Gmail and draft replies",
                cx,
            )
            .compact(true)
            .min_height(32.0)
        });

        let initial_user = state.user_name.clone();
        let initial_company = state.company.clone();
        let initial_eigna_url = state.eigna_api_base.clone();
        let initial_eigna_key = secrets.eigna_key().unwrap_or("").to_string();
        let initial_markets_mcp = state.markets_mcp_url.clone();
        let initial_vm_ssh_host = state
            .shared_vm_config
            .remote_ssh_host
            .clone()
            .unwrap_or_default();

        let settings_user_input = cx.new(|cx| {
            TextInput::new("settings-user-input", "Your name", cx)
                .with_initial(initial_user)
                .compact(true)
        });
        let settings_company_input = cx.new(|cx| {
            TextInput::new("settings-company-input", "Workspace", cx)
                .with_initial(initial_company)
                .compact(true)
        });
        let settings_eigna_url_input = cx.new(|cx| {
            TextInput::new("settings-eigna-url-input", "https://api.eigna.ai", cx)
                .with_initial(initial_eigna_url)
                .compact(true)
        });
        let settings_eigna_key_input = cx.new(|cx| {
            TextInput::new("settings-eigna-key-input", "eigna_sk_...", cx)
                .with_initial(initial_eigna_key)
                .masked(true)
                .compact(true)
        });
        let settings_markets_mcp_input = cx.new(|cx| {
            TextInput::new("settings-markets-mcp-input", DEFAULT_MARKETS_MCP_URL, cx)
                .with_initial(initial_markets_mcp)
                .compact(true)
        });
        let plugin_oauth_client_id_input = cx.new(|cx| {
            TextInput::new(
                "plugin-oauth-client-id-input",
                "1234567890-abc.apps.googleusercontent.com",
                cx,
            )
            .compact(true)
        });
        let plugin_oauth_client_secret_input = cx.new(|cx| {
            TextInput::new("plugin-oauth-client-secret-input", "GOCSPX-...", cx)
                .masked(true)
                .compact(true)
        });
        let plugin_account_label_input = cx.new(|cx| {
            TextInput::new(
                "plugin-account-label-input",
                "personal, work, studio (optional)",
                cx,
            )
            .compact(true)
        });
        let plugin_api_token_input = cx.new(|cx| {
            TextInput::new(
                "plugin-api-token-input",
                "Paste API token or op:// reference",
                cx,
            )
            .masked(true)
            .compact(true)
        });
        let custom_mcp_name_input = cx.new(|cx| {
            TextInput::new("custom-mcp-name-input", "e.g. Scaleway Ops MCP", cx).compact(true)
        });
        let custom_mcp_url_input = cx.new(|cx| {
            TextInput::new("custom-mcp-url-input", "https://mcp.example.com/mcp", cx).compact(true)
        });
        let custom_mcp_token_input = cx.new(|cx| {
            TextInput::new("custom-mcp-token-input", "Optional bearer token", cx)
                .masked(true)
                .compact(true)
        });
        let vm_ssh_host_input = cx.new(|cx| {
            TextInput::new("vm-ssh-host-input", "dev@workstation.local", cx)
                .with_initial(initial_vm_ssh_host)
                .compact(true)
        });
        let create_group_name_input = cx.new(|cx| {
            TextInput::new("create-group-name-input", "e.g. Launch Squad", cx).compact(true)
        });
        let canvas_placeholder = t(state.language, "canvas.askPlaceholder");
        let canvas_change_input = cx.new(|cx| {
            TextInput::new("canvas-change-input", canvas_placeholder, cx)
                .compact(true)
                .min_height(30.0)
        });

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe(
            &canvas_change_input,
            |this, _entity, event: &TextInputEvent, cx| {
                if matches!(event, TextInputEvent::Submit(_)) {
                    this.submit_canvas_change_request(cx);
                }
            },
        ));

        subscriptions.push(cx.subscribe(&search_input, |this, _, event, cx| {
            if let TextInputEvent::Changed(query) = event {
                this.state.sidebar_search_query = query.clone();
                cx.notify();
            }
        }));

        subscriptions.push(
            cx.subscribe(&chat_composer, |this, _, event, cx| match event {
                TextInputEvent::Changed(text) => {
                    this.state.composer_draft = text.clone();
                    this.state.slash_palette_selected_idx = 0;
                    cx.notify();
                }
                TextInputEvent::Submit(text) => {
                    if this.try_apply_slash_palette_selection(text, cx) {
                        return;
                    }
                    this.send_chat_message(text.clone(), cx);
                }
                TextInputEvent::ImagePasted(payload) => {
                    this.handle_composer_image_pasted(payload.clone(), cx);
                }
                TextInputEvent::FilesPasted(paths) => {
                    this.handle_pasted_paths(paths.clone(), cx);
                }
                TextInputEvent::HistoryUp => {
                    if this.state.composer_draft.trim_start().starts_with('/') {
                        this.state.slash_palette_selected_idx =
                            this.state.slash_palette_selected_idx.saturating_sub(1);
                        cx.notify();
                    }
                }
                TextInputEvent::HistoryDown => {
                    if this.state.composer_draft.trim_start().starts_with('/') {
                        this.state.slash_palette_selected_idx =
                            this.state.slash_palette_selected_idx.saturating_add(1);
                        cx.notify();
                    }
                }
                TextInputEvent::Blur => {}
            }),
        );

        subscriptions.push(
            cx.subscribe(&home_composer, |this, _, event, cx| match event {
                TextInputEvent::Changed(text) => {
                    this.state.composer_draft = text.clone();
                    cx.notify();
                }
                TextInputEvent::Submit(text) => {
                    this.submit_from_home(text.clone(), cx);
                }
                TextInputEvent::ImagePasted(payload) => {
                    this.handle_composer_image_pasted(payload.clone(), cx);
                }
                TextInputEvent::FilesPasted(paths) => {
                    this.handle_pasted_paths(paths.clone(), cx);
                }
                TextInputEvent::Blur | TextInputEvent::HistoryUp | TextInputEvent::HistoryDown => {}
            }),
        );

        subscriptions.push(
            cx.subscribe(&routine_input, |this, _, event, cx| match event {
                TextInputEvent::Changed(text) => {
                    this.state.routine_draft_input = text.clone();
                    cx.notify();
                }
                TextInputEvent::Submit(text) => {
                    this.state.routine_draft_input = text.clone();
                    let reading = routines::read_routine_sentence_offline(text);
                    match reading {
                        crate::routines::RoutineReading::Ready { draft } => {
                            let scope = if let Some(gid) = this.state.active_group_id.clone() {
                                routines::RoutineTargetScope::Group(gid)
                            } else {
                                routines::RoutineTargetScope::Bot(
                                    this.state.selected_coworker_id.clone(),
                                )
                            };
                            routines::create_routine_for_target(&mut this.state, &draft, scope);
                            this.routine_input.update(cx, |i, cx| i.clear(cx));
                            this.persist_state();
                            this.trigger_push_bots_sync(cx);
                        }
                        other => {
                            this.state.set_routine_reading(Some(other));
                        }
                    }
                    cx.notify();
                }
                TextInputEvent::Blur
                | TextInputEvent::ImagePasted(_)
                | TextInputEvent::FilesPasted(_)
                | TextInputEvent::HistoryUp
                | TextInputEvent::HistoryDown => {}
            }),
        );

        subscriptions.push(cx.subscribe(&engine_key_input, |this, _, event, cx| {
            if let TextInputEvent::Submit(_) = event {
                this.trigger_connect_provider(cx);
            }
        }));

        subscriptions.push(
            cx.subscribe(&create_group_name_input, |this, _, event, cx| {
                if let TextInputEvent::Submit(_) = event {
                    this.submit_create_group_modal(cx);
                }
            }),
        );

        let bot_rename_input = cx.new(|cx| {
            TextInput::new("bot-rename-input", "Bot name", cx)
                .compact(true)
                .min_height(30.0)
        });
        subscriptions.push(cx.subscribe(&bot_rename_input, |this, _, event, cx| {
            if let TextInputEvent::Submit(_) = event {
                this.save_inspected_bot_name(cx);
            }
        }));

        let vm_url_input = cx.new(|cx| {
            TextInput::new("vm-url-input", "https://...", cx)
                .borderless(true)
                .compact(true)
                .min_height(24.0)
        });
        let vm_terminal_input = cx.new(|cx| {
            TextInput::new("vm-terminal-input", "Run a command in /workspace...", cx)
                .borderless(true)
                .compact(true)
                .min_height(26.0)
        });
        let forge_avatar_prompt_input = cx.new(|cx| {
            TextInput::new(
                "forge-avatar-prompt-input",
                "Describe your Bot's look...",
                cx,
            )
            .compact(true)
            .min_height(30.0)
        });
        let edit_bot_name_input = cx.new(|cx| {
            TextInput::new("edit-bot-name-input", "Bot name", cx)
                .compact(true)
                .min_height(32.0)
        });
        let edit_bot_role_input = cx.new(|cx| {
            TextInput::new("edit-bot-role-input", "Role (optional)", cx)
                .compact(true)
                .min_height(32.0)
        });
        let edit_bot_avatar_prompt_input = cx.new(|cx| {
            TextInput::new(
                "edit-bot-avatar-prompt-input",
                "Describe your Bot's look...",
                cx,
            )
            .compact(true)
            .min_height(30.0)
        });
        let vault_new_key_input = cx.new(|cx| {
            TextInput::new("vault-new-key-input", "STRIPE_API_KEY", cx)
                .compact(true)
                .min_height(30.0)
        });
        let vault_new_value_input = cx.new(|cx| {
            TextInput::new("vault-new-value-input", "Secret value", cx)
                .masked(true)
                .compact(true)
                .min_height(30.0)
        });
        let mut vault_row_inputs: HashMap<String, Entity<TextInput>> = HashMap::new();
        for (k, v) in secrets.user_vault_secrets() {
            let input_id = format!("vault-row-val-{k}");
            let initial = v.clone();
            let ent = cx.new(|cx| {
                TextInput::new(input_id, "Secret value", cx)
                    .with_initial(initial)
                    .masked(true)
                    .compact(true)
                    .min_height(28.0)
            });
            vault_row_inputs.insert(k.clone(), ent);
        }
        let draft_primary = state.theming_draft.primary.clone();
        let draft_accent = state.theming_draft.accent.clone();
        let draft_bg = state.theming_draft.bg.clone();
        let theming_primary_input = cx.new(|cx| {
            TextInput::new("theming-primary-input", "#041914", cx)
                .with_initial(draft_primary)
                .compact(true)
                .min_height(30.0)
        });
        let theming_accent_input = cx.new(|cx| {
            TextInput::new("theming-accent-input", "#a8fad1", cx)
                .with_initial(draft_accent)
                .compact(true)
                .min_height(30.0)
        });
        let theming_bg_input = cx.new(|cx| {
            TextInput::new("theming-bg-input", "#ffffff", cx)
                .with_initial(draft_bg)
                .compact(true)
                .min_height(30.0)
        });
        let voice_clone_name_input = cx.new(|cx| {
            TextInput::new("settings-voice-clone-name", "Alex", cx)
                .compact(true)
                .min_height(30.0)
        });
        let voice_clone_ref_text_input = cx.new(|cx| {
            TextInput::new(
                "settings-voice-clone-ref-text",
                "Optional transcript of what you said in the clip",
                cx,
            )
            .compact(true)
            .min_height(30.0)
        });
        let bot_skill_name_input = cx.new(|cx| {
            TextInput::new("bot-skill-name-input", "deploy-check", cx)
                .compact(true)
                .min_height(28.0)
        });
        let bot_skill_body_input = cx.new(|cx| {
            TextInput::new(
                "bot-skill-body-input",
                "Short instructions or checklist for this Bot",
                cx,
            )
            .multiline(true)
            .compact(true)
            .min_height(46.0)
        });
        let vm_screen_focus = cx.focus_handle();
        let chat_selection_focus = cx.focus_handle();

        subscriptions.push(cx.subscribe(&theming_primary_input, |this, _, event, cx| {
            if let TextInputEvent::Changed(val) = event {
                this.state.theming_draft.primary = val.trim().to_string();
                this.state.theming_error = None;
                this.state.theming_notice = None;
                cx.notify();
            }
        }));
        subscriptions.push(cx.subscribe(&theming_accent_input, |this, _, event, cx| {
            if let TextInputEvent::Changed(val) = event {
                this.state.theming_draft.accent = val.trim().to_string();
                this.state.theming_error = None;
                this.state.theming_notice = None;
                cx.notify();
            }
        }));
        subscriptions.push(cx.subscribe(&theming_bg_input, |this, _, event, cx| {
            if let TextInputEvent::Changed(val) = event {
                this.state.theming_draft.bg = val.trim().to_string();
                this.state.theming_error = None;
                this.state.theming_notice = None;
                cx.notify();
            }
        }));

        subscriptions.push(cx.subscribe(&vm_url_input, |this, _, event, cx| {
            if let TextInputEvent::Submit(_) = event {
                let bot_id = this.active_bot_id_for_panel();
                this.trigger_navigate_cloud_vm_url(bot_id, cx);
            }
        }));

        subscriptions.push(cx.subscribe(&vm_terminal_input, |this, _, event, cx| {
            let bot_id = this.active_bot_id_for_panel();
            let is_cloud = this
                .state
                .coworker_by_id(&bot_id)
                .is_some_and(|c| c.runtime_mode == SandboxRuntimeMode::EignaCloud);
            match event {
                TextInputEvent::Submit(cmd) => {
                    let trimmed = cmd.trim().to_string();
                    if !trimmed.is_empty() {
                        this.vm_terminal_input.update(cx, |i, cx| i.clear(cx));
                        if is_cloud {
                            this.trigger_run_cloud_vm_terminal_command(bot_id, trimmed, cx);
                        } else {
                            this.trigger_run_local_bot_terminal_command(bot_id, trimmed, cx);
                        }
                    }
                }
                TextInputEvent::HistoryUp => {
                    let term_map = if is_cloud {
                        &mut this.state.cloud_vm_terminals
                    } else {
                        &mut this.state.local_vm_terminals
                    };
                    if let Some(prev) = term_map.entry(bot_id).or_default().navigate_history(true) {
                        this.vm_terminal_input
                            .update(cx, |i, cx| i.set_text(prev, cx));
                    }
                }
                TextInputEvent::HistoryDown => {
                    let term_map = if is_cloud {
                        &mut this.state.cloud_vm_terminals
                    } else {
                        &mut this.state.local_vm_terminals
                    };
                    if let Some(next) = term_map.entry(bot_id).or_default().navigate_history(false)
                    {
                        this.vm_terminal_input
                            .update(cx, |i, cx| i.set_text(next, cx));
                    }
                }
                TextInputEvent::Changed(_)
                | TextInputEvent::ImagePasted(_)
                | TextInputEvent::FilesPasted(_)
                | TextInputEvent::Blur => {}
            }
        }));

        subscriptions.push(cx.subscribe(
            &edit_bot_name_input,
            |this, _entity, event: &TextInputEvent, cx| {
                if matches!(event, TextInputEvent::Submit(_)) {
                    this.save_edit_bot_modal(cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe(
            &edit_bot_role_input,
            |this, _entity, event: &TextInputEvent, cx| {
                if matches!(event, TextInputEvent::Submit(_)) {
                    this.save_edit_bot_modal(cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe(
            &edit_bot_avatar_prompt_input,
            |this, _entity, event: &TextInputEvent, cx| {
                if matches!(event, TextInputEvent::Submit(_)) {
                    this.trigger_generate_bot_avatar(LookCarouselTarget::EditBot, cx);
                }
            },
        ));

        let mut shell = Self {
            state,
            secrets,
            root_focus,
            search_input,
            chat_composer,
            home_composer,
            engine_endpoint_input,
            engine_key_input,
            forge_name_input,
            forge_role_input,
            forge_instructions_input,
            forge_api_key_input,
            forge_avatar_prompt_input,
            edit_bot_name_input,
            edit_bot_role_input,
            edit_bot_avatar_prompt_input,
            routine_input,
            settings_user_input,
            settings_company_input,
            settings_eigna_url_input,
            settings_eigna_key_input,
            settings_markets_mcp_input,
            plugin_oauth_client_id_input,
            plugin_oauth_client_secret_input,
            plugin_account_label_input,
            plugin_api_token_input,
            custom_mcp_name_input,
            custom_mcp_url_input,
            custom_mcp_token_input,
            vm_ssh_host_input,
            create_group_name_input,
            bot_rename_input,
            vm_url_input,
            vm_terminal_input,
            vm_screen_focus,
            vm_screen_bounds: Rc::new(RefCell::new(None)),
            vm_modal_screen_bounds: Rc::new(RefCell::new(None)),
            vm_screens: HashMap::new(),
            vm_files: HashMap::new(),
            channel_qr_cache: HashMap::new(),
            vault_new_key_input,
            vault_new_value_input,
            vault_row_inputs,
            theming_primary_input,
            theming_accent_input,
            theming_bg_input,
            voice_clone_name_input,
            voice_clone_ref_text_input,
            bot_skill_name_input,
            bot_skill_body_input,
            canvas_change_input,
            bot_voice_player: crate::bot_voice::BotVoicePlayer::default(),
            voice_recorder: crate::voice_recorder::VoiceRecorder::new(),
            voice_play_run_id: 0,
            chat_selection: ChatSelectionState::default(),
            chat_selection_focus,
            chat_text_layouts: Rc::new(RefCell::new(Vec::new())),
            chat_scroll_handle: ScrollHandle::new(),
            chat_auto_scroll: chat::ChatAutoScrollState::default(),
            plan_badge_hovers: HashMap::new(),
            plan_badge_anim_running: false,
            inline_video_cache: InlineVideoFrameCache::default(),
            video_audio: crate::video_audio::VideoAudioController::new(),
            active_run_cancel: None,
            active_run_id: 0,
            active_delegation_cancels: Vec::new(),
            sign_in_cancel: None,
            sign_in_run_id: 0,
            update_download_cancel: None,
            update_download_run_id: 0,
            revealed_secret_run_id: 0,
            vm_screen_poll_run_id: 0,
            channel_pairing_poll_run_id: 0,
            warming_poll_run_id: 0,
            live_bot_sync_loop_started: false,
            plugin_connect_cancel: None,
            plugin_connect_run_id: 0,
            routine_scheduler_started: false,
            running_routine_ids: std::collections::HashSet::new(),
            _local_acp_listener: None,
            remote_acp_listener: None,
            acp_request_tx: None,
            detected_tailscale_ip: None,
            acp_bridge: crate::acp_server::LiveAcpBridgeState::default(),
            _subscriptions: subscriptions,
        };

        // Kick off real background discovery, silent update check, 24/7 routine scheduler, local ACP bridge, and live sync loop.
        shell.start_local_acp_bridge(cx);
        shell.trigger_local_engine_scan(cx);
        shell.trigger_local_session_scan(cx);
        shell.trigger_server_health_check(cx);
        shell.trigger_check_for_updates(false, cx);
        shell.start_routine_scheduler_loop(cx);
        if shell.state.is_hq_approved() {
            shell.trigger_sync_eigna_session_on_startup(cx);
            shell.trigger_fetch_org_brand_theme(cx);
            shell.trigger_refresh_bot_voices(cx);
            shell.trigger_pull_user_vault_secrets(cx);
            shell.trigger_inspect_shared_vm(cx);
            shell.trigger_register_zk_public_key(cx);
            shell.trigger_sync_devices(false, cx);
            shell.trigger_refresh_cloud_billing_status(cx);
            shell.trigger_refresh_cloud_routines(cx);
            shell.start_live_bot_sync_loop(cx);
        }

        shell
    }

    /// Debug-only synthetic fixture shell for non-focus-stealing visual verification of ACP v1
    /// Bot-to-Bot handoff cards and live Group/chat replies. Never touches user config, vault,
    /// secrets, or network endpoints, and is compiled out in `--release` builds.
    #[cfg(debug_assertions)]
    pub fn new_acp_fixture(cx: &mut Context<Self>) -> Self {
        use crate::api::{BotHandoffEvent, CoWorker, EignaAccount, HandoffKind};
        use crate::engines::{ReasoningEffort, SpeedTier};

        let mut state = AppState::bootstrap();
        state.company = "Acme Studio".into();
        state.user_name = "Alex Rivera".into();
        state.eigna_account = Some(EignaAccount {
            user_id: "usr-fixture".into(),
            email: "alex@acme.example".into(),
            name: Some("Alex Rivera".into()),
            role: "owner".into(),
            org_id: "org-fixture".into(),
            org_slug: "acme".into(),
            org_name: "Acme Studio".into(),
            org_logo_url: None,
            company_id: Some("co-fixture".into()),
            approved: true,
            memberships: Vec::new(),
        });
        state.hq_entitlement_verified = true;
        state.has_live_eigna_session = true;
        state.onboarding_completed = true;
        state.sidebar_open = true;
        state.sync_cloud_plan_from_session(Some(CloudPlanTier::Unlimited));
        if let Some(theme) = parse_start_theme() {
            state.theme_mode = theme;
        }
        cx.set_global(state.theme_mode);

        let scenario = std::env::var("EIGNA_BOTS_FIXTURE_SCENARIO")
            .or_else(|_| std::env::var("EIGNA_FIXTURE_SCENARIO"))
            .unwrap_or_else(|_| "default".into())
            .to_ascii_lowercase();
        if scenario == "org-switcher" {
            if let Some(account) = state.eigna_account.as_mut() {
                account.org_id = "org-eigna".into();
                account.org_slug = "eigna".into();
                account.org_name = "Eigna".into();
                account.memberships = vec![
                    crate::api::EignaMembership {
                        org_id: "org-eigna".into(),
                        org_slug: "eigna".into(),
                        org_display_name: "Eigna".into(),
                        org_sector: "technology".into(),
                        role: "owner".into(),
                        org_logo_url: None,
                    },
                    crate::api::EignaMembership {
                        org_id: "org-eigna-recursive".into(),
                        org_slug: "eigna-recursive".into(),
                        org_display_name: "Eigna Recursive".into(),
                        org_sector: "research".into(),
                        role: "admin".into(),
                        org_logo_url: None,
                    },
                    crate::api::EignaMembership {
                        org_id: "org-acme".into(),
                        org_slug: "acme".into(),
                        org_display_name: "Acme Studio".into(),
                        org_sector: "design".into(),
                        role: "member".into(),
                        org_logo_url: None,
                    },
                ];
            }
            state.company = "Eigna".into();
            state.company_switcher_open = true;
        }

        // Add a peer device (`MacBook Air`) so sidebar Bot host tags demonstrate Local, Peer, and Cloud VM.
        state
            .workspace_devices
            .push(crate::devices::WorkspaceDevice {
                device_id: "dev-macbook-air-fx".into(),
                hostname: "macbook-air.local".into(),
                display_name: "MacBook Air".into(),
                os: "macos".into(),
                arch: "aarch64".into(),
                device_kind: crate::devices::DeviceKind::Mac,
                iroh_node_id: "iroh-air-fx".into(),
                tailscale_ip: Some("100.64.0.12".into()),
                lan_ip: Some("192.168.1.44".into()),
                pq_pubkey_fingerprint: "pqfp-air-fx".into(),
                hosted_bot_ids: vec!["cw-coding-fixture".into()],
                online: true,
                last_seen_at: "Just now".into(),
                is_current_device: false,
            });

        let lead_id = state.coworkers[0].id.clone();
        let lead_name = state.coworkers[0].name.clone();
        state.coworkers[0].responsibilities =
            vec!["Runs tasks, spawns specialist Bots and Groups".into()];
        state.coworkers.push(CoWorker {
            id: "cw-coding-fixture".into(),
            name: "Coding Bot".into(),
            role: "Rust Systems".into(),
            status: "idle".into(),
            responsibilities: vec!["Review Rust and ACP transport code.".into()],
            ownerless: false,
            outfit_id: Some("coding".into()),
            custom_avatar_b64: None,
            system_prompt: Some("You are Coding Bot.".into()),
            model_id: Some("eigna-coding-v1".into()),
            harness_id: None,
            reasoning_effort: ReasoningEffort::High,
            speed_tier: SpeedTier::Standard,
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: Some("dev-macbook-air-fx".into()),
            is_orchestrator: false,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        });
        state.coworkers.push(CoWorker {
            id: "cw-cloud-fixture".into(),
            name: "Cloud Runner".into(),
            role: "Isolated VM QA".into(),
            status: "working".into(),
            responsibilities: vec!["Run workspace checks inside isolated Cloud microVM.".into()],
            ownerless: false,
            outfit_id: Some("security".into()),
            custom_avatar_b64: None,
            system_prompt: Some("You are Cloud Runner.".into()),
            model_id: Some("eigna-base".into()),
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
        });

        let mut vm_screens: HashMap<String, CloudVmLiveScreenState> = HashMap::new();
        let mut vm_files: HashMap<String, CloudVmLiveFilesState> = HashMap::new();
        let mut channel_qr_cache: HashMap<String, Arc<RenderImage>> = HashMap::new();
        let mut plan_badge_hovers: HashMap<String, PlanBadgeHoverState> = HashMap::new();
        let mut chat_selection = ChatSelectionState::default();

        // Synthesize a crisp 640x360 Chromium browser desktop preview image (BGRA RenderImage) for fixture mode.
        let synthetic_browser_frame = {
            let mut img_buf = image::RgbaImage::new(640, 360);
            for (x, y, px_rgba) in img_buf.enumerate_pixels_mut() {
                if y < 34 {
                    // Dark browser chrome bar
                    *px_rgba = image::Rgba([0x18, 0x1D, 0x28, 0xFF]);
                } else if y < 36 {
                    // Hairline divider
                    *px_rgba = image::Rgba([0x33, 0x41, 0x55, 0xFF]);
                } else if y > 82 && y < 148 && x > 48 && x < 592 {
                    // Hero banner card with Eigna purple -> blue gradient
                    let t = (x - 48) as f32 / 544.0;
                    let r = (0x2B as f32 * (1.0 - t) + 0x1A as f32 * t) as u8;
                    let g = (0x22 as f32 * (1.0 - t) + 0x3A as f32 * t) as u8;
                    let b = (0x5C as f32 * (1.0 - t) + 0x6E as f32 * t) as u8;
                    *px_rgba = image::Rgba([r, g, b, 0xFF]);
                } else if y > 170 && y < 316 && ((x > 48 && x < 308) || (x > 332 && x < 592)) {
                    // Two crisp dashboard content cards
                    *px_rgba = image::Rgba([0x16, 0x1B, 0x26, 0xFF]);
                } else {
                    *px_rgba = image::Rgba([0x0D, 0x11, 0x19, 0xFF]);
                }
            }
            // Traffic-light dots in browser chrome
            for (cx_dot, col) in [
                (18u32, [0xEF, 0x44, 0x44, 0xFF]),
                (34u32, [0xF5, 0x9E, 0x0B, 0xFF]),
                (50u32, [0x22, 0xC5, 0x5E, 0xFF]),
            ] {
                for dy in 12..22 {
                    for dx in (cx_dot - 5)..(cx_dot + 5) {
                        img_buf.put_pixel(dx, dy, image::Rgba(col));
                    }
                }
            }
            // Convert RGBA -> BGRA for GPUI RenderImage
            for px_c in img_buf.pixels_mut() {
                px_c.0.swap(0, 2);
            }
            Arc::new(RenderImage::new(vec![image::Frame::new(img_buf)]))
        };

        vm_screens.insert(
            "cw-cloud-fixture".into(),
            CloudVmLiveScreenState {
                frame: Some(synthetic_browser_frame),
                width: 1280,
                height: 720,
                url: "https://app.eigna.ai/models".into(),
                title: "Eigna Control Plane · Chromium".into(),
                cwd: "/workspace".into(),
                has_browser: true,
                has_terminal: true,
                loading: false,
                last_error: None,
                ..Default::default()
            },
        );
        vm_files.insert(
            "cw-cloud-fixture".into(),
            CloudVmLiveFilesState {
                path: "/workspace".into(),
                entries: vec![
                    CloudVmFileEntry {
                        name: "src".into(),
                        is_dir: true,
                        size: 0,
                    },
                    CloudVmFileEntry {
                        name: "Cargo.toml".into(),
                        is_dir: false,
                        size: 1_842,
                    },
                    CloudVmFileEntry {
                        name: "launch_notes.md".into(),
                        is_dir: false,
                        size: 4_620,
                    },
                ],
                loading: false,
                last_error: None,
            },
        );
        state.cloud_vm_terminals.insert(
            "cw-cloud-fixture".into(),
            crate::state::CloudVmTerminalSession {
                cwd: "/workspace".into(),
                entries: vec![
                    crate::state::CloudVmTerminalLogEntry {
                        prompt_cwd: "/workspace".into(),
                        command: "ls -la && python3 --version".into(),
                        stdout: "drwxr-xr-x src\n-rw-r--r-- Cargo.toml\n-rw-r--r-- launch_notes.md\nPython 3.12.7".into(),
                        stderr: String::new(),
                        exit_code: 0,
                        duration_ms: 34,
                    },
                    crate::state::CloudVmTerminalLogEntry {
                        prompt_cwd: "/workspace".into(),
                        command: "git status -s".into(),
                        stdout: " M src/main.rs\n?? launch_notes.md".into(),
                        stderr: String::new(),
                        exit_code: 0,
                        duration_ms: 19,
                    },
                ],
                history: vec![
                    "ls -la && python3 --version".into(),
                    "git status -s".into(),
                ],
                history_cursor: None,
                running: false,
            },
        );

        let conv_id = if scenario == "bot-narrow"
            || scenario == "orchestrator-chat"
            || scenario == "orchestrator-inspector"
            || scenario == "v0161-orchestrator-hide"
            || scenario == "bot-delete-inspector"
            || scenario == "cloud-screen"
            || scenario == "cloud-terminal"
            || scenario == "cloud-files"
            || scenario == "edit-bot-modal"
            || scenario == "vm-expanded-modal"
            || scenario == "clear-vm-files-modal"
            || scenario == "user-vault-tab"
            || scenario == "hover-unlimited"
            || scenario == "subbots-panel"
        {
            if scenario == "cloud-screen"
                || scenario == "cloud-terminal"
                || scenario == "cloud-files"
                || scenario == "bot-delete-inspector"
                || scenario == "edit-bot-modal"
                || scenario == "vm-expanded-modal"
                || scenario == "clear-vm-files-modal"
                || scenario == "user-vault-tab"
            {
                state.selected_coworker_id = "cw-cloud-fixture".into();
                state.active_group_id = None;
                state.right_panel_open = true;
                state.right_panel_tab = match scenario.as_str() {
                    "cloud-terminal" => BotPanelTab::Terminal,
                    "cloud-files" | "clear-vm-files-modal" => BotPanelTab::Files,
                    "user-vault-tab" => BotPanelTab::Vault,
                    _ => BotPanelTab::Screen,
                };
                if scenario == "cloud-screen" || scenario == "vm-expanded-modal" {
                    state.right_panel_takeover = true;
                }
                if scenario == "vm-expanded-modal" {
                    state.vm_modal_expanded = true;
                }
                if scenario == "clear-vm-files-modal" {
                    state.confirm_clear_vm_files_bot_id = Some("cw-cloud-fixture".into());
                }
                if scenario == "edit-bot-modal" {
                    state.edit_bot_modal_id = Some("cw-cloud-fixture".into());
                    state.edit_bot_selected_outfit = derive_coworker_bot_dna(
                        &state.company,
                        "cw-cloud-fixture",
                        Some("security"),
                    )
                    .outfit
                    .id
                    .to_string();
                }
                if scenario == "bot-delete-inspector" {
                    state.inspected_coworker_id = Some("cw-cloud-fixture".into());
                    state.confirm_delete_bot_id = Some("cw-cloud-fixture".into());
                }
                state.create_conversation("cw-cloud-fixture", Some("Cloud Runner".into()))
            } else {
                state.selected_coworker_id = lead_id.clone();
                state.active_group_id = None;
                state.right_panel_open = true;
                state.right_panel_tab = BotPanelTab::Screen;
                if scenario == "orchestrator-inspector" {
                    state.inspected_coworker_id = Some(lead_id.clone());
                }
                if scenario == "orchestrator-chat" {
                    state.helpful_message_ids.insert("fx-2".into());
                    state.saved_message_ids.insert("fx-3".into());
                }
                state.selected_conversation_id.clone()
            }
        } else {
            let group_res = state.create_bot_group(
                "ACP Release Crew".into(),
                vec![
                    lead_id.clone(),
                    "cw-coding-fixture".into(),
                    "cw-cloud-fixture".into(),
                ],
            );
            group_res
                .ok()
                .and_then(|g| g.active_conversation_id)
                .unwrap_or_else(|| state.selected_conversation_id.clone())
        };

        if std::env::var("EIGNA_BOTS_FIXTURE_PANEL").as_deref() == Ok("0") {
            state.right_panel_open = false;
        }
        state.selected_conversation_id = conv_id.clone();
        let mut fixture_secrets = SecretStore::default();
        if scenario == "locked-fresh" || scenario == "auth-gate" {
            state.eigna_account = None;
            state.hq_entitlement_verified = false;
            state.has_live_eigna_session = false;
            state.session_expired = false;
            state.route = Route::Onboarding;
        } else if scenario == "locked-expired" {
            state.mark_eigna_session_expired(None);
        } else if scenario == "home" {
            state.route = Route::Home;
            state.right_panel_open = false;
            state.upsert_engine_account(crate::engines::EngineAccount {
                id: crate::state::EIGNA_ACCOUNT_ENGINE_ID.into(),
                kind: crate::engines::EngineKind::Eigna,
                label: "Eigna (Acme Studio)".into(),
                auth_mode: Some(crate::engines::AuthMode::ApiKey),
                endpoint: Some("https://api.eigna.ai".into()),
                model_id: Some("eigna-base".into()),
                discovered_models: vec!["eigna-base".into()],
                has_secret: true,
                created_at: "Just now".into(),
                updated_at: "Just now".into(),
            });
            let _ = state.set_coworker_engine(
                &lead_id,
                Some(crate::state::EIGNA_ACCOUNT_ENGINE_ID.into()),
                Some("eigna-base".into()),
            );
        } else if scenario == "models-popover" {
            state.route = Route::Chat;
            state.right_panel_open = false;
            let claude_acc_id = "eng-claude-fx".to_string();
            state.upsert_engine_account(crate::engines::EngineAccount {
                id: claude_acc_id.clone(),
                kind: crate::engines::EngineKind::ClaudeCode,
                label: "Claude Code".into(),
                auth_mode: Some(crate::engines::AuthMode::LocalSubscription),
                endpoint: None,
                model_id: Some("claude-sonnet-4-6".into()),
                discovered_models: vec!["claude-sonnet-4-6".into(), "claude-opus-5-5".into()],
                has_secret: false,
                created_at: "Now".into(),
                updated_at: "Now".into(),
            });
            let _ = state.set_coworker_engine(
                &lead_id,
                Some(claude_acc_id),
                Some("claude-sonnet-4-6".into()),
            );
            state.engine_picker_open = true;
        } else if scenario == "plugins" || scenario == "plugins-gmail-modal" {
            state.route = Route::Settings;
            state.settings_tab = SettingsTab::Plugins;
            state.right_panel_open = false;
            fixture_secrets.set_plugin_secret(
                "gmail",
                PluginSecretRecord {
                    oauth_client_id: Some("841293740112-eigna.apps.googleusercontent.com".into()),
                    access_token: Some("ya29.fixture".into()),
                    refresh_token: Some("1//fixture".into()),
                    expires_at_epoch_secs: Some(i64::MAX / 2),
                    account_label: Some("alex@acme.example".into()),
                    ..Default::default()
                },
            );
            fixture_secrets.set_plugin_secret(
                "github",
                PluginSecretRecord {
                    api_token: Some("ghp_fixture".into()),
                    account_label: Some("@alexrivera".into()),
                    ..Default::default()
                },
            );
            state.set_directory_plugin_enabled("gmail", true);
            state.set_directory_plugin_enabled("github", true);
            state.upsert_custom_mcp_plugin(CustomMcpPlugin {
                slug: "mcp-scaleway-ops".into(),
                name: "Scaleway Ops MCP".into(),
                description: "Cloud billing and credit quotas".into(),
                endpoint_url: "https://mcp.acme.example/scaleway".into(),
                enabled: true,
                discovered_tools: vec![
                    crate::mcp_client::McpToolDescriptor {
                        name: "list_credits".into(),
                        description: "Inspect active cloud credits".into(),
                        input_schema: serde_json::json!({ "type": "object" }),
                        annotations: Default::default(),
                    },
                    crate::mcp_client::McpToolDescriptor {
                        name: "list_instances".into(),
                        description: "List running instances".into(),
                        input_schema: serde_json::json!({ "type": "object" }),
                        annotations: Default::default(),
                    },
                ],
                last_checked: Some("Just now".into()),
            });
            if scenario == "plugins-gmail-modal" {
                state.plugin_connect_modal_slug = Some("gmail".into());
            }
        } else if scenario == "routines" {
            state.route = Route::Routines;
            state.right_panel_open = false;
            fixture_secrets.set_plugin_secret(
                "gmail",
                PluginSecretRecord {
                    oauth_client_id: Some("841293740112-eigna.apps.googleusercontent.com".into()),
                    access_token: Some("ya29.fixture".into()),
                    refresh_token: Some("1//fixture".into()),
                    expires_at_epoch_secs: Some(i64::MAX / 2),
                    account_label: Some("alex@acme.example".into()),
                    ..Default::default()
                },
            );
            state.set_directory_plugin_enabled("gmail", true);
            state.routines = vec![
                crate::routines::RoutineSummary {
                    id: "rtn-credits-inbox".into(),
                    agent_id: "cw-coding-fixture".into(),
                    bot_id: Some("cw-coding-fixture".into()),
                    group_id: None,
                    schedule: "Every 30 minutes (*/30 * * * *)".into(),
                    cron: Some("*/30 * * * *".into()),
                    interval_minutes: None,
                    timezone: "Local".into(),
                    instruction: "Every 30 minutes check Gmail for Google Cloud, AWS, Scaleway, NVIDIA Inception, D&B, or client invites and create reply drafts".into(),
                    title: Some("Credits & Inbox check".into()),
                    channel: crate::routines::RoutineChannel {
                        id: conv_id.clone(),
                        name: Some("Code Specialist".into()),
                        title: Some("Credits & Inbox".into()),
                        gone: false,
                    },
                    enabled: true,
                    run_when_offline: true,
                    cloud_synced: true,
                    target_vm_id: None,
                    next_run_at: "Every 30 minutes".into(),
                    last_run: Some(RoutineLastRun {
                        status: Some("succeeded".into()),
                        at: Some("14:30".into()),
                    }),
                    last_run_epoch_secs: Some(now_epoch_secs() - 900),
                    last_summary: Some("Checked Gmail (2 new Scaleway & D&B emails) and prepared 2 reply drafts ready in Gmail.".into()),
                },
                crate::routines::RoutineSummary {
                    id: "rtn-weekday-brief".into(),
                    agent_id: lead_id.clone(),
                    bot_id: Some(lead_id.clone()),
                    group_id: None,
                    schedule: "Weekdays at 9:00 AM (0 9 * * 1-5)".into(),
                    cron: Some("0 9 * * 1-5".into()),
                    interval_minutes: None,
                    timezone: "Local".into(),
                    instruction: "Every weekday at 9am summarize priorities and open items".into(),
                    title: Some("Weekday morning brief".into()),
                    channel: crate::routines::RoutineChannel {
                        id: conv_id.clone(),
                        name: Some(ORCHESTRATOR_BOT_NAME.into()),
                        title: Some("Weekday brief".into()),
                        gone: false,
                    },
                    enabled: false,
                    run_when_offline: false,
                    cloud_synced: false,
                    target_vm_id: None,
                    next_run_at: "Weekdays 09:00".into(),
                    last_run: None,
                    last_run_epoch_secs: None,
                    last_summary: None,
                },
            ];
        } else if scenario == "new-bot-collapsed" {
            state.route = Route::Forge;
            state.right_panel_open = false;
            state.forge_advanced_open = false;
            state.forge_prompt_yours_open = false;
            state.status_banner = None;
        } else if scenario == "new-bot-advanced" {
            state.route = Route::Forge;
            state.right_panel_open = false;
            state.forge_advanced_open = true;
            state.forge_prompt_yours_open = true;
            state.status_banner = None;
        } else if scenario == "user-vault-tab" {
            state.route = Route::Chat;
            state.right_panel_open = true;
            state.right_panel_tab = BotPanelTab::Vault;
            fixture_secrets
                .set_user_vault_secret("STRIPE_API_KEY", "sk_test_fixture_masked_12345678".into())
                .ok();
            fixture_secrets
                .set_user_vault_secret("GITHUB_TOKEN", "ghp_fixture_masked_87654321".into())
                .ok();
            state.vault_sync_status = Some("Encrypted in PQ Vault · Synced to Cloud VMs".into());
        } else if scenario == "theming-brand" || scenario == "theming-helvetia" {
            let brand = BrandThemePalette {
                primary: "#041914".into(),
                accent: "#a8fad1".into(),
                bg: "#ffffff".into(),
            };
            state.company = "Helvetia Lab".into();
            if let Some(acc) = state.eigna_account.as_mut() {
                acc.org_name = "Helvetia Lab".into();
                acc.org_slug = "helvetia".into();
            }
            state.org_brand_theme = Some(brand.clone());
            state.theming_draft = brand;
            state.use_org_brand_theme = true;
            state.route = Route::Settings;
            state.settings_tab = SettingsTab::Theming;
            state.right_panel_open = false;
            state.status_banner = None;
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "whats-new-modal"
            || scenario == "v0170-whats-new"
            || scenario == "v0180-spotlight-modal"
            || scenario == "v0190-spotlight-modal"
            || scenario == "v0200-spotlight-modal"
            || scenario == "v0210-spotlight-modal"
            || scenario == "v0230-spotlight-modal"
        {
            state.route = Route::Chat;
            state.right_panel_open = false;
            state.status_banner = None;
            state.last_seen_feature_modal_version = None;
            state.whats_new_modal_open = true;
            state.changelog_modal_open = false;
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0230-clipboard-assets" {
            state.route = Route::Chat;
            state.sidebar_open = true;
            state.right_panel_open = false;
            state.status_banner = Some("Pasted 4 clipboard assets ready to send.".into());
            state.onboarding_completed = true;
            state.onboarding_modal_open = false;
            state.last_seen_feature_modal_version = Some(env!("CARGO_PKG_VERSION").into());
            state.whats_new_modal_open = false;
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
            let thumb_path = std::env::temp_dir().join("eigna-v0230-fixture-thumb.jpg");
            let _ = std::fs::write(
                &thumb_path,
                include_bytes!("../../assets/whats-new/v0230-clipboard-assets-hero.jpg"),
            );
            let thumb_str = thumb_path.to_string_lossy().to_string();
            state.staged_attachments = vec![
                crate::state::StagedComposerAttachment {
                    id: "fx-img-1".into(),
                    filename: "product-hero.jpg".into(),
                    snippet: "(Image 1280x720)".into(),
                    path: Some(thumb_str.clone()),
                    asset_kind: crate::clipboard_media::ClipboardAssetKind::Image,
                    byte_len: 115_840,
                    duration_label: None,
                    route: AttachmentRoute::Direct,
                    reference_image_b64: None,
                },
                crate::state::StagedComposerAttachment {
                    id: "fx-vid-2".into(),
                    filename: "demo-walkthrough.mp4".into(),
                    snippet: "(Video clip)".into(),
                    path: None,
                    asset_kind: crate::clipboard_media::ClipboardAssetKind::Video,
                    byte_len: 6_420_000,
                    duration_label: Some("0:18".into()),
                    route: AttachmentRoute::Direct,
                    reference_image_b64: None,
                },
                crate::state::StagedComposerAttachment {
                    id: "fx-aud-3".into(),
                    filename: "voice-briefing.mp3".into(),
                    snippet: "(Audio clip)".into(),
                    path: None,
                    asset_kind: crate::clipboard_media::ClipboardAssetKind::Audio,
                    byte_len: 1_280_000,
                    duration_label: Some("0:42".into()),
                    route: AttachmentRoute::Direct,
                    reference_image_b64: None,
                },
                crate::state::StagedComposerAttachment {
                    id: "fx-doc-4".into(),
                    filename: "Q4-Launch-Plan.pdf".into(),
                    snippet: "(PDF document)".into(),
                    path: None,
                    asset_kind: crate::clipboard_media::ClipboardAssetKind::Document,
                    byte_len: 482_500,
                    duration_label: None,
                    route: AttachmentRoute::Direct,
                    reference_image_b64: None,
                },
            ];
            state.ref_image_path = Some(thumb_path);
            state.ref_image_name = Some("product-hero.jpg".into());
            state.attached_file = Some(("Q4-Launch-Plan.pdf".into(), "(PDF document)".into()));
        } else if scenario == "v0200-onboarding" {
            state.route = Route::Home;
            state.right_panel_open = false;
            state.sidebar_open = false;
            state.status_banner = None;
            state.onboarding_completed = false;
            state.onboarding_modal_open = true;
            state.onboarding_step = 0;
            state.whats_new_modal_open = false;
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0200-calm-workspace" {
            state.route = Route::Home;
            state.right_panel_open = false;
            state.sidebar_open = false;
            state.status_banner = None;
            state.onboarding_completed = true;
            state.onboarding_modal_open = false;
            state.whats_new_modal_open = false;
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "sidebar-context-menu" {
            state.route = Route::Chat;
            state.sidebar_open = true;
            state.right_panel_open = false;
            state.status_banner = None;
            state.onboarding_completed = true;
            state.onboarding_modal_open = false;
            state.last_seen_feature_modal_version = Some(env!("CARGO_PKG_VERSION").into());
            state.whats_new_modal_open = false;
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
            // Inject a legacy unclosed `<think>` preview on a conversation to verify sidebar sanitization.
            if let Some(conv) = state.conversations.first_mut() {
                conv.preview = "<think> Okay, let's see what tools we need...".into();
            }
            let target_bot_id = state
                .coworkers
                .iter()
                .find(|c| !c.is_sub_bot() && !is_immutable_orchestrator_bot(c))
                .or_else(|| state.coworkers.first())
                .map(|c| c.id.clone())
                .unwrap_or_else(|| "cw-general".into());
            state.sidebar_context_menu = Some(SidebarBotContextMenu {
                bot_id: target_bot_id,
                x: 156.0,
                y: 238.0,
            });
        } else if scenario == "channel-pairing-modal" || scenario == "v0190-channel-pairing" {
            let demo_qr =
                "2@EignaV0190NativeQRPairingPayload9f4a8b2c7d1e6f3a0b5c8d2e,eigna-demo-device,1";
            if let Ok(qr_img) = render_qr_to_image(demo_qr, 8) {
                channel_qr_cache.insert(demo_qr.to_string(), qr_img);
            }
            state.route = Route::Settings;
            state.settings_tab = SettingsTab::Plugins;
            state.right_panel_open = false;
            state.status_banner = None;
            state.last_seen_feature_modal_version = Some(env!("CARGO_PKG_VERSION").into());
            state.whats_new_modal_open = false;
            state.channel_pairing_modal_bot_id = Some("cw-cloud-fixture".into());
            state.channel_pairing_selected_channel = "whatsapp".into();
            state.channel_pairing_states.insert(
                "cw-cloud-fixture".into(),
                vec![
                    ChannelState {
                        channel: "whatsapp".into(),
                        status: "awaiting_scan".into(),
                        qr: Some(demo_qr.into()),
                        qr_version: 2,
                        linked_identity: None,
                        dm_policy: "pairing".into(),
                        allow_from: vec!["+34 600 112 233".into(), "+41 78 555 0190".into()],
                        pairing_requests: vec![
                            ChannelPairingRequest {
                                code: "K7M4P2".into(),
                                sender_id: "+34 612 001 442".into(),
                                sender_label: "Elena Navarro".into(),
                                requested_at: "2026-12-09T02:30:00Z".into(),
                            },
                            ChannelPairingRequest {
                                code: "R9T2W8".into(),
                                sender_id: "+41 79 310 8821".into(),
                                sender_label: "Marco Silva".into(),
                                requested_at: "2026-12-09T02:31:15Z".into(),
                            },
                        ],
                        last_error: None,
                        updated_at: "2026-12-09T02:31:30Z".into(),
                    },
                    ChannelState {
                        channel: "signal".into(),
                        status: "connected".into(),
                        qr: None,
                        qr_version: 1,
                        linked_identity: Some("+41 79 555 0142".into()),
                        dm_policy: "pairing".into(),
                        allow_from: vec!["+41 79 555 0142".into()],
                        pairing_requests: Vec::new(),
                        last_error: None,
                        updated_at: "2026-12-09T02:28:00Z".into(),
                    },
                    ChannelState {
                        channel: "telegram".into(),
                        status: "connected".into(),
                        qr: None,
                        qr_version: 0,
                        linked_identity: Some("@eigna_ops_bot".into()),
                        dm_policy: "allowlist".into(),
                        allow_from: vec!["@alex_ops".into()],
                        pairing_requests: Vec::new(),
                        last_error: None,
                        updated_at: "2026-12-09T02:25:00Z".into(),
                    },
                ],
            );
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0190-plugins-catalog" || scenario == "v0190-plugins-finance" {
            state.route = Route::Settings;
            state.settings_tab = SettingsTab::Plugins;
            state.right_panel_open = false;
            state.status_banner = None;
            state.last_seen_feature_modal_version = Some(env!("CARGO_PKG_VERSION").into());
            state.whats_new_modal_open = false;
            if scenario == "v0190-plugins-finance" {
                state.plugin_directory.query = "finance".into();
            } else {
                state.plugin_directory.query.clear();
            }
            fixture_secrets.set_plugin_secret(
                "edel-markets",
                PluginSecretRecord {
                    api_token: Some("op://vault/edel/mainnet_key".into()),
                    account_label: Some("Edel Markets MainNet (8 tools)".into()),
                    auth_source: Some("onepassword_ref".into()),
                    ..Default::default()
                },
            );
            state.set_directory_plugin_enabled("edel-markets", true);
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0180-plugins-workspace-comms-mcp" {
            state.route = Route::Settings;
            state.settings_tab = SettingsTab::Plugins;
            state.right_panel_open = false;
            state.status_banner = None;
            fixture_secrets.set_plugin_account_secret(
                "gmail",
                Some("personal"),
                PluginSecretRecord {
                    access_token: Some("ya29.fixture_personal".into()),
                    refresh_token: Some("1//fixture_personal".into()),
                    account_label: Some("personal".into()),
                    account_email: Some("alex@gmail.com".into()),
                    auth_source: Some("eigna_oauth".into()),
                    ..Default::default()
                },
            );
            fixture_secrets.set_plugin_account_secret(
                "gmail",
                Some("eigna"),
                PluginSecretRecord {
                    access_token: Some("ya29.fixture_eigna".into()),
                    refresh_token: Some("1//fixture_eigna".into()),
                    account_label: Some("eigna".into()),
                    account_email: Some("alex@acme.example".into()),
                    auth_source: Some("eigna_oauth".into()),
                    ..Default::default()
                },
            );
            state.set_directory_plugin_enabled("gmail", true);
            fixture_secrets.set_plugin_secret(
                "google-workspace",
                PluginSecretRecord {
                    access_token: Some("ya29.fixture_ws".into()),
                    refresh_token: Some("1//fixture_ws".into()),
                    account_label: Some("eigna".into()),
                    account_email: Some("alex@acme.example".into()),
                    auth_source: Some("eigna_oauth".into()),
                    ..Default::default()
                },
            );
            state.set_directory_plugin_enabled("google-workspace", true);
            fixture_secrets.set_plugin_secret(
                "onepassword",
                PluginSecretRecord {
                    api_token: Some("local".into()),
                    account_label: Some("1Password (3 vaults)".into()),
                    auth_source: Some("manual_token".into()),
                    ..Default::default()
                },
            );
            state.set_directory_plugin_enabled("onepassword", true);
            fixture_secrets.set_plugin_secret(
                "whatsapp",
                PluginSecretRecord {
                    api_token: Some("op://Work/WhatsApp/business_token".into()),
                    account_label: Some("Acme Support".into()),
                    auth_source: Some("onepassword_ref".into()),
                    ..Default::default()
                },
            );
            state.set_directory_plugin_enabled("whatsapp", true);
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0180-settings-mobile-trial-billing" {
            state.route = Route::Settings;
            state.settings_tab = SettingsTab::General;
            state.right_panel_open = false;
            state.status_banner = None;
            state.apply_cloud_billing_status(crate::api::CloudBillingStatus {
                org_id: "org-fixture".into(),
                plan: "pro".into(),
                display_name: "Pro Cloud".into(),
                is_unlimited: false,
                is_trial: true,
                grant_source: Some("trial".into()),
                trial_ends_at: Some("2027-01-08T00:00:00Z".into()),
                trial_days_remaining: Some(30),
                has_stripe_billing: true,
            });
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0170-bot-routines" {
            state.route = Route::Chat;
            state.selected_coworker_id = "cw-coding-fixture".into();
            state.active_group_id = None;
            state.right_panel_open = true;
            state.right_panel_tab = BotPanelTab::Routines;
            state.status_banner = None;
            let bot_conv =
                state.create_conversation("cw-coding-fixture", Some("Inbox & PR Monitor".into()));
            state.selected_conversation_id = bot_conv.clone();
            state.routines = vec![
                crate::routines::RoutineSummary {
                    id: "rtn-bot-gmail-triage".into(),
                    agent_id: "cw-coding-fixture".into(),
                    bot_id: Some("cw-coding-fixture".into()),
                    group_id: None,
                    schedule: "Every 30m (*/30 * * * *)".into(),
                    cron: Some("*/30 * * * *".into()),
                    interval_minutes: None,
                    timezone: "Local".into(),
                    instruction: "Every 30 minutes check Gmail for cloud credits and draft replies"
                        .into(),
                    title: Some("Gmail credits & replies".into()),
                    channel: crate::routines::RoutineChannel {
                        id: bot_conv.clone(),
                        name: Some("Code Specialist".into()),
                        title: Some("Gmail credits & replies".into()),
                        gone: false,
                    },
                    enabled: true,
                    run_when_offline: true,
                    cloud_synced: true,
                    target_vm_id: None,
                    next_run_at: "Every 30 minutes".into(),
                    last_run: Some(RoutineLastRun {
                        status: Some("succeeded".into()),
                        at: Some("18:30".into()),
                    }),
                    last_run_epoch_secs: Some(now_epoch_secs() - 900),
                    last_summary: Some(
                        "Checked Gmail (2 new cloud credit threads) and created 2 reply drafts."
                            .into(),
                    ),
                },
                crate::routines::RoutineSummary {
                    id: "rtn-bot-pr-digest".into(),
                    agent_id: "cw-coding-fixture".into(),
                    bot_id: Some("cw-coding-fixture".into()),
                    group_id: None,
                    schedule: "Weekdays 8:30 (30 8 * * 1-5)".into(),
                    cron: Some("30 8 * * 1-5".into()),
                    interval_minutes: None,
                    timezone: "Local".into(),
                    instruction: "Weekdays at 8:30 summarize open GitHub pull requests".into(),
                    title: Some("Morning PR review digest".into()),
                    channel: crate::routines::RoutineChannel {
                        id: bot_conv,
                        name: Some("Code Specialist".into()),
                        title: Some("Morning PR review digest".into()),
                        gone: false,
                    },
                    enabled: false,
                    run_when_offline: false,
                    cloud_synced: false,
                    target_vm_id: None,
                    next_run_at: "Weekdays 08:30".into(),
                    last_run: None,
                    last_run_epoch_secs: None,
                    last_summary: None,
                },
            ];
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0170-group-routines" {
            state.route = Route::Chat;
            state.right_panel_open = true;
            state.right_panel_tab = BotPanelTab::Routines;
            state.status_banner = None;
            let grp = state
                .create_bot_group(
                    "Launch Squad".into(),
                    vec![
                        lead_id.clone(),
                        "cw-coding-fixture".into(),
                        "cw-cloud-fixture".into(),
                    ],
                )
                .expect("fixture group");
            let grp_conv = state
                .open_bot_group(&grp.id)
                .unwrap_or_else(|| conv_id.clone());
            state.status_banner = None;
            state.routines = vec![
                crate::routines::RoutineSummary {
                    id: "rtn-grp-standup".into(),
                    agent_id: lead_id.clone(),
                    bot_id: None,
                    group_id: Some(grp.id.clone()),
                    schedule: "Weekdays 8:30 (30 8 * * 1-5)".into(),
                    cron: Some("30 8 * * 1-5".into()),
                    interval_minutes: None,
                    timezone: "Local".into(),
                    instruction:
                        "Weekdays at 8:30 run Launch Squad standup across GitHub, Linear, and Gmail"
                            .into(),
                    title: Some("Launch Squad daily standup".into()),
                    channel: crate::routines::RoutineChannel {
                        id: grp_conv.clone(),
                        name: Some("Launch Squad".into()),
                        title: Some("Launch Squad daily standup".into()),
                        gone: false,
                    },
                    enabled: true,
                    run_when_offline: true,
                    cloud_synced: true,
                    target_vm_id: None,
                    next_run_at: "Weekdays 08:30".into(),
                    last_run: Some(RoutineLastRun {
                        status: Some("succeeded".into()),
                        at: Some("08:30".into()),
                    }),
                    last_run_epoch_secs: Some(now_epoch_secs() - 3600),
                    last_summary: Some(
                        "All 3 Launch Squad Bots reported green checks; 1 PR awaiting owner review."
                            .into(),
                    ),
                },
                crate::routines::RoutineSummary {
                    id: "rtn-grp-release-watch".into(),
                    agent_id: lead_id.clone(),
                    bot_id: None,
                    group_id: Some(grp.id),
                    schedule: "Hourly (0 * * * *)".into(),
                    cron: Some("0 * * * *".into()),
                    interval_minutes: None,
                    timezone: "Local".into(),
                    instruction: "Every hour verify release health and open blockers".into(),
                    title: Some("Hourly release watch".into()),
                    channel: crate::routines::RoutineChannel {
                        id: grp_conv,
                        name: Some("Launch Squad".into()),
                        title: Some("Hourly release watch".into()),
                        gone: false,
                    },
                    enabled: true,
                    run_when_offline: true,
                    cloud_synced: true,
                    target_vm_id: None,
                    next_run_at: "Top of every hour".into(),
                    last_run: None,
                    last_run_epoch_secs: None,
                    last_summary: None,
                },
            ];
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0170-plugins-oneclick-oauth" {
            state.route = Route::Settings;
            state.settings_tab = SettingsTab::Plugins;
            state.right_panel_open = false;
            state.status_banner = None;
            state.plugin_connect_modal_slug = Some("gmail".into());
            state.plugin_connect_advanced_open = false;
            state.plugin_connect_busy = false;
            state.plugin_connect_status = None;
            state.plugin_connect_error = None;
            fixture_secrets.set_plugin_secret(
                "github",
                PluginSecretRecord {
                    access_token: Some("gho_fixture_oauth".into()),
                    account_label: Some("@alex".into()),
                    auth_source: Some("eigna_oauth".into()),
                    ..Default::default()
                },
            );
            state.set_directory_plugin_enabled("github", true);
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "changelog-modal" {
            state.route = Route::Chat;
            state.right_panel_open = false;
            state.status_banner = None;
            state.whats_new_modal_open = false;
            state.changelog_modal_open = true;
        } else if scenario == "settings-voices" {
            state.route = Route::Settings;
            state.settings_tab = SettingsTab::Voices;
            state.right_panel_open = false;
            state.status_banner = None;
            state.available_voices = vec![
                crate::bot_voice::BotVoiceProfile {
                    id: crate::bot_voice::BUILTIN_VOICE_ARIA.into(),
                    name: "Aria".into(),
                    origin: "builtin".into(),
                    language: "Multilingual".into(),
                    description: "Warm, articulate studio voice".into(),
                },
                crate::bot_voice::BotVoiceProfile {
                    id: crate::bot_voice::BUILTIN_VOICE_ATLAS.into(),
                    name: "Atlas".into(),
                    origin: "builtin".into(),
                    language: "Multilingual".into(),
                    description: "Calm, grounded studio baritone".into(),
                },
                crate::bot_voice::BotVoiceProfile {
                    id: "eigna-org-a1b2c3d4e5f6-alex-fx01".into(),
                    name: "Alex".into(),
                    origin: "cloned".into(),
                    language: "Multilingual".into(),
                    description: "Custom organization voice".into(),
                },
            ];
            state.voice_clone_sample_name = Some("alex-voice-8s.wav".into());
            state.voice_clone_sample_bytes = Some(vec![0x52u8; 256 * 1024]);
        } else if scenario == "chat-duplex-slash" {
            state.route = Route::Chat;
            state.selected_coworker_id = "cw-coding-fixture".into();
            state.active_group_id = None;
            state.right_panel_open = false;
            state.status_banner = None;
            let alex_voice_id = "eigna-org-a1b2c3d4e5f6-alex-fx01".to_string();
            state.available_voices = vec![
                crate::bot_voice::BotVoiceProfile {
                    id: crate::bot_voice::BUILTIN_VOICE_ARIA.into(),
                    name: "Aria".into(),
                    origin: "builtin".into(),
                    language: "Multilingual".into(),
                    description: "Warm, articulate studio voice".into(),
                },
                crate::bot_voice::BotVoiceProfile {
                    id: crate::bot_voice::BUILTIN_VOICE_ATLAS.into(),
                    name: "Atlas".into(),
                    origin: "builtin".into(),
                    language: "Multilingual".into(),
                    description: "Calm, grounded studio baritone".into(),
                },
                crate::bot_voice::BotVoiceProfile {
                    id: alex_voice_id.clone(),
                    name: "Alex".into(),
                    origin: "cloned".into(),
                    language: "Multilingual".into(),
                    description: "Custom organization voice".into(),
                },
            ];
            state.set_coworker_voice("cw-coding-fixture", Some(alex_voice_id));
            state.duplex_voice_active = true;
            state.composer_draft = "/".into();
            if let Ok(dirs) =
                crate::bot_skills::ensure_bot_capability_dirs_for_bot("cw-coding-fixture")
            {
                let _ = crate::bot_skills::create_bot_command(
                    &dirs.workspace_dir,
                    "release-check",
                    "Verify checksums, notarization, and manifests before release",
                    "Check release artifacts and manifests.",
                );
                let _ = crate::bot_skills::create_bot_skill(
                    &dirs.workspace_dir,
                    "rust-audit",
                    "Audit Rust crates for clippy warnings and offline test hygiene",
                    "Inspect unsafe blocks and offline mocks.",
                );
            }
            let duplex_conv = state.create_conversation(
                "cw-coding-fixture",
                Some("Duplex Voice & Slash Commands".into()),
            );
            state.selected_conversation_id = duplex_conv.clone();
            state.messages_by_conversation.insert(
                duplex_conv,
                vec![
                    ChatMessage {
                        id: "fx-dv-1".into(),
                        role: "user".into(),
                        content: "Give me a quick spoken update on the v0.16.0 release checklist."
                            .into(),
                        timestamp: "17:10".into(),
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
                        id: "fx-dv-2".into(),
                        role: "assistant".into(),
                        content: "All unit suites are green, voice cloning is live in Settings, and the Cloud VM screen toolbar now opens Zed directly."
                            .into(),
                        timestamp: "17:10".into(),
                        engine_label: Some("Duplex Voice · Alex".into()),
                        routing_receipt: Some("kata-voice-duplex-v1".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some("cw-coding-fixture".into()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                ],
            );
        } else if scenario == "models" || scenario == "models-create-bot" {
            state.route = Route::Models;
            state.right_panel_open = false;
            state.status_banner = None;
            state.models = vec![
                crate::api::ModelItem {
                    id: "eigna-base".into(),
                    name: "Eigna Base".into(),
                    kind: "general".into(),
                    tier: crate::api::EignaModelTier::Base,
                    version: "v2.4".into(),
                    status: "ready".into(),
                    auto_learning_units: 0,
                    auto_learning_target: 100,
                    business: None,
                    variant: None,
                    pack_kind: None,
                    readiness: None,
                    missing: Vec::new(),
                    serving_state: None,
                    protocol_uri: Some("eigna://base".into()),
                    capabilities: None,
                    hardware: Some(crate::api::ModelHardwareTelemetry {
                        gpu_name: "NVIDIA GB10 (DGX Spark)".into(),
                        machine_id: "eigna-node-spark-01".into(),
                        vram_used_gb: Some(15.3),
                        vram_total_gb: 128.0,
                        precision: "BF16".into(),
                        bits_per_weight: 16.0,
                        quantization: "bf16".into(),
                        base_models: Vec::new(),
                    }),
                    base_models: vec!["Qwen4-35B-A3B".into()],
                },
                crate::api::ModelItem {
                    id: "eigna-pathology-v1".into(),
                    name: "Pathology Triage v1".into(),
                    kind: "pathology".into(),
                    tier: crate::api::EignaModelTier::Company,
                    version: "v1.2".into(),
                    status: "ready".into(),
                    auto_learning_units: 64,
                    auto_learning_target: 100,
                    business: None,
                    variant: None,
                    pack_kind: None,
                    readiness: None,
                    missing: Vec::new(),
                    serving_state: None,
                    protocol_uri: Some("eigna://acme/pathology-v1".into()),
                    capabilities: None,
                    hardware: Some(crate::api::ModelHardwareTelemetry {
                        gpu_name: "NVIDIA H200".into(),
                        machine_id: "eigna-node-h200-04".into(),
                        vram_used_gb: Some(42.0),
                        vram_total_gb: 141.0,
                        precision: "FP4".into(),
                        bits_per_weight: 4.0,
                        quantization: "fp4".into(),
                        base_models: Vec::new(),
                    }),
                    base_models: vec!["Gemma-4-E4B".into(), "TimesFM-2.5".into()],
                },
                crate::api::ModelItem {
                    id: "eigna-coding-v1".into(),
                    name: "Eigna Coding Specialist".into(),
                    kind: "coding".into(),
                    tier: crate::api::EignaModelTier::Company,
                    version: "v3.1".into(),
                    status: "ready".into(),
                    auto_learning_units: 88,
                    auto_learning_target: 100,
                    business: None,
                    variant: None,
                    pack_kind: None,
                    readiness: None,
                    missing: Vec::new(),
                    serving_state: None,
                    protocol_uri: Some("eigna://acme/coding-v1".into()),
                    capabilities: None,
                    hardware: Some(crate::api::ModelHardwareTelemetry {
                        gpu_name: "NVIDIA L40S".into(),
                        machine_id: "eigna-node-l40s-07".into(),
                        vram_used_gb: Some(6.4),
                        vram_total_gb: 48.0,
                        precision: "Sub-Quant".into(),
                        bits_per_weight: 0.85,
                        quantization: "sub-quant".into(),
                        base_models: Vec::new(),
                    }),
                    base_models: vec!["DeepSeek-V3".into()],
                },
                crate::api::ModelItem {
                    id: "eigna-media-studio-video-v1".into(),
                    name: "Video & Voice Studio".into(),
                    kind: "media".into(),
                    tier: crate::api::EignaModelTier::Custom,
                    version: "v1.0".into(),
                    status: "ready".into(),
                    auto_learning_units: 0,
                    auto_learning_target: 100,
                    business: None,
                    variant: None,
                    pack_kind: None,
                    readiness: None,
                    missing: Vec::new(),
                    serving_state: None,
                    protocol_uri: Some("eigna://acme/media-studio-v1".into()),
                    capabilities: None,
                    hardware: Some(crate::api::ModelHardwareTelemetry {
                        gpu_name: "NVIDIA H100".into(),
                        machine_id: "eigna-node-h100-02".into(),
                        vram_used_gb: Some(62.4),
                        vram_total_gb: 80.0,
                        precision: "FP32".into(),
                        bits_per_weight: 32.0,
                        quantization: "fp32".into(),
                        base_models: Vec::new(),
                    }),
                    base_models: vec!["Kimi-K2".into()],
                },
            ];
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "chat-long-wrap" {
            state.route = Route::Chat;
            state.selected_coworker_id = "cw-cloud-fixture".into();
            state.active_group_id = None;
            state.right_panel_open = true;
            state.right_panel_tab = BotPanelTab::Screen;
            state.status_banner = None;
            let wrap_conv =
                state.create_conversation("cw-cloud-fixture", Some("Pathology Triage".into()));
            state.selected_conversation_id = wrap_conv.clone();
            state.messages_by_conversation.insert(
                wrap_conv,
                vec![
                    ChatMessage {
                        id: "fx-wrap-1".into(),
                        role: "user".into(),
                        content: "Triage slide test_001 from this morning's pathology batch. Give me the urgency tier, QC status, top attention ROIs with micrometer coordinates, and the recommended pathologist review action."
                            .into(),
                        timestamp: "16:12".into(),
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
                        id: "fx-wrap-2".into(),
                        role: "assistant".into(),
                        content: "Slide test_001 is triaged as High Urgency (Tier 1) with QC Status: Passed (usable tissue area 94.2%, zero out-of-focus regions).\n\nTop Attention ROIs:\n1. ROI #1 (x: 14,820 um, y: 22,410 um, 512x512 um) hyperchromatic nuclear crowding (0.94).\n2. ROI #2 (x: 15,340 um, y: 21,980 um, 512x512 um) infiltrating margin with desmoplastic stroma (0.89).\n3. ROI #3 (x: 16,110 um, y: 23,040 um, 512x512 um) focal cribriform nests near inked margin (0.84).\n\nThe recommended pathologist review action is to prioritize the case at the top of the review worklist and inspect ROI #1 through ROI #3 at 20x/40x magnification to confirm architectural grading, assess margin proximity, and order confirmatory immunohistochemistry if indicated."
                            .into(),
                        timestamp: "16:12".into(),
                        engine_label: Some("Pathology Triage v1".into()),
                        routing_receipt: Some("Eigna Private · eigna-pathology-v1".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some("cw-cloud-fixture".into()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                ],
            );
        } else if scenario == "v0161-forge-carousel" {
            state.route = Route::Forge;
            state.right_panel_open = false;
            state.forge_advanced_open = true;
            state.forge_prompt_yours_open = false;
            state.forge_carousel_index = 2;
            state.status_banner = None;
            state.models = vec![
                crate::api::ModelItem {
                    id: "eigna-base".into(),
                    name: "Eigna Base".into(),
                    kind: "general".into(),
                    tier: crate::api::EignaModelTier::Base,
                    version: "v2.4".into(),
                    status: "ready".into(),
                    auto_learning_units: 0,
                    auto_learning_target: 100,
                    business: None,
                    variant: None,
                    pack_kind: None,
                    readiness: None,
                    missing: Vec::new(),
                    serving_state: None,
                    protocol_uri: Some("eigna://base".into()),
                    capabilities: None,
                    hardware: None,
                    base_models: Vec::new(),
                },
                crate::api::ModelItem {
                    id: "eigna-pathology-v1".into(),
                    name: "Pathology Triage v1".into(),
                    kind: "pathology".into(),
                    tier: crate::api::EignaModelTier::Company,
                    version: "v1.2".into(),
                    status: "ready".into(),
                    auto_learning_units: 64,
                    auto_learning_target: 100,
                    business: None,
                    variant: None,
                    pack_kind: None,
                    readiness: None,
                    missing: Vec::new(),
                    serving_state: None,
                    protocol_uri: Some("eigna://acme/pathology-v1".into()),
                    capabilities: None,
                    hardware: None,
                    base_models: Vec::new(),
                },
                crate::api::ModelItem {
                    id: "eigna-coding-v1".into(),
                    name: "Eigna Coding Specialist".into(),
                    kind: "coding".into(),
                    tier: crate::api::EignaModelTier::Company,
                    version: "v3.1".into(),
                    status: "ready".into(),
                    auto_learning_units: 88,
                    auto_learning_target: 100,
                    business: None,
                    variant: None,
                    pack_kind: None,
                    readiness: None,
                    missing: Vec::new(),
                    serving_state: None,
                    protocol_uri: Some("eigna://acme/coding-v1".into()),
                    capabilities: None,
                    hardware: None,
                    base_models: Vec::new(),
                },
                crate::api::ModelItem {
                    id: "eigna-media-studio-video-v1".into(),
                    name: "Video & Voice Studio".into(),
                    kind: "media".into(),
                    tier: crate::api::EignaModelTier::Custom,
                    version: "v1.0".into(),
                    status: "ready".into(),
                    auto_learning_units: 0,
                    auto_learning_target: 100,
                    business: None,
                    variant: None,
                    pack_kind: None,
                    readiness: None,
                    missing: Vec::new(),
                    serving_state: None,
                    protocol_uri: Some("eigna://acme/media-studio-v1".into()),
                    capabilities: None,
                    hardware: None,
                    base_models: Vec::new(),
                },
            ];
            state.upsert_engine_account(crate::engines::EngineAccount {
                id: "eng-claude-fx".into(),
                kind: crate::engines::EngineKind::ClaudeCode,
                label: "Local Claude Code".into(),
                auth_mode: Some(crate::engines::AuthMode::LocalSubscription),
                endpoint: None,
                model_id: Some("claude-opus-5-5".into()),
                discovered_models: vec!["claude-opus-5-5".into(), "claude-sonnet-4-6".into()],
                has_secret: false,
                created_at: "Now".into(),
                updated_at: "Now".into(),
            });
            state.upsert_engine_account(crate::engines::EngineAccount {
                id: "eng-codex-fx".into(),
                kind: crate::engines::EngineKind::Codex,
                label: "Local Codex".into(),
                auth_mode: Some(crate::engines::AuthMode::LocalSubscription),
                endpoint: None,
                model_id: Some("gpt-5-codex".into()),
                discovered_models: vec!["gpt-5-codex".into()],
                has_secret: false,
                created_at: "Now".into(),
                updated_at: "Now".into(),
            });
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0161-chat-table-image" {
            state.route = Route::Chat;
            state.selected_coworker_id = "cw-cloud-fixture".into();
            state.active_group_id = None;
            state.right_panel_open = false;
            state.status_banner = None;
            // Synthesize a realistic 320x320 H&E stained histology biopsy patch PNG on disk for QA.
            let he_path = std::env::temp_dir().join("eigna-v0161-he-biopsy.png");
            {
                let mut he_img = image::RgbImage::new(320, 320);
                for (x, y, px_rgb) in he_img.enumerate_pixels_mut() {
                    let xf = x as f32 / 320.0;
                    let yf = y as f32 / 320.0;
                    let wave = ((xf * 19.0).sin() * (yf * 17.0).cos() + 1.0) * 0.5;
                    let nuclei = ((x.wrapping_mul(37) ^ y.wrapping_mul(53)) % 29) < 4;
                    let (r, g, b) = if nuclei {
                        (96u8, 42u8, 134u8) // Hematoxylin purple nuclei
                    } else {
                        let r = (212.0 + wave * 34.0) as u8;
                        let g = (138.0 + wave * 42.0) as u8;
                        let b = (176.0 + wave * 36.0) as u8;
                        (r, g, b) // Eosin pink stroma
                    };
                    *px_rgb = image::Rgb([r, g, b]);
                }
                let _ = he_img.save(&he_path);
            }
            let table_conv =
                state.create_conversation("cw-cloud-fixture", Some("Pathology Worklist".into()));
            state.selected_conversation_id = table_conv.clone();
            state.messages_by_conversation.insert(
                table_conv,
                vec![
                    ChatMessage {
                        id: "fx-v0161-u1".into(),
                        role: "user".into(),
                        content: "Analyze this 20x H&E biopsy patch. Give me the top tissue class probabilities, QC check, and recommended pathologist review action."
                            .into(),
                        timestamp: "17:42".into(),
                        engine_label: None,
                        routing_receipt: None,
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: None,
                        generated_media: None,
                        attached_image_paths: vec![he_path.to_string_lossy().into_owned()],
                        reply_to: None,
                    },
                    ChatMessage {
                        id: "fx-v0161-a1".into(),
                        role: "assistant".into(),
                        content: "### Pathology Triage Worklist\n\nSlide patch `HE-20X-041` passed automated QC (**96.4%** usable tissue area, zero out-of-focus regions, crisp hematoxylin-eosin contrast).\n\n| Case / ROI | Tissue Class | Probability | QC Status | Pathologist Action |\n| :--- | :--- | :---: | :---: | ---: |\n| **ROI #1** | Invasive ductal carcinoma | `94.2%` | Passed | Priority 40x review |\n| **ROI #2** | Desmoplastic stroma | `86.8%` | Passed | Assess inked margin |\n| **ROI #3** | Focal cribriform nests | `78.5%` | Passed | Order `ER/PR/HER2` IHC |\n| **ROI #4** | Benign adipose rim | `11.3%` | Passed | Standard archive |\n\nRecommended action: place this specimen at the top of the digital pathology sign-out queue and verify architectural grading plus margin clearance at 40x magnification."
                            .into(),
                        timestamp: "17:42".into(),
                        engine_label: Some("Pathology Triage v1".into()),
                        routing_receipt: Some("Eigna Private · eigna-pathology-v1".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some("cw-cloud-fixture".into()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                ],
            );
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0161-orchestrator-hide" {
            state.route = Route::Chat;
            state.selected_coworker_id = lead_id.clone();
            state.active_group_id = None;
            state.right_panel_open = true;
            state.right_panel_tab = BotPanelTab::Screen;
            state.bot_panel_details_open = true;
            state.status_banner = None;
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "v0161-bot-panel-compact" {
            state.route = Route::Chat;
            state.selected_coworker_id = "cw-cloud-fixture".into();
            state.active_group_id = None;
            state.right_panel_open = true;
            state.right_panel_tab = BotPanelTab::Screen;
            state.bot_panel_details_open = false;
            state.status_banner = None;
            if let Some(cw) = state
                .coworkers
                .iter_mut()
                .find(|c| c.id == "cw-cloud-fixture")
            {
                cw.cloud_vm_state = CloudVmPowerState::Sleeping;
            }
            let compact_conv =
                state.create_conversation("cw-cloud-fixture", Some("Cloud Runner".into()));
            state.selected_conversation_id = compact_conv;
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "subbots-panel" {
            state.route = Route::Chat;
            state.sidebar_open = true;
            state.right_panel_open = true;
            state.right_panel_tab = BotPanelTab::SubBots;
            state.selected_coworker_id = lead_id.clone();
            state.selected_conversation_id = conv_id.clone();
            state.active_group_id = None;
            state.status_banner = None;
            state.coworkers.push(CoWorker {
                id: "subbot-1".into(),
                name: "ContratoAnalista".into(),
                role: "Smart Contract Auditor".into(),
                status: "working".into(),
                responsibilities: vec![
                    "Inspect verified swaps.edel.finance contracts and router invariants.".into(),
                ],
                ownerless: false,
                outfit_id: Some("security".into()),
                custom_avatar_b64: None,
                system_prompt: Some(
                    "Inspect verified swaps.edel.finance contracts and router invariants.".into(),
                ),
                model_id: Some("eigna-base".into()),
                harness_id: None,
                reasoning_effort: ReasoningEffort::High,
                speed_tier: SpeedTier::Standard,
                runtime_mode: SandboxRuntimeMode::LocalFree,
                cloud_vm_state: CloudVmPowerState::LocalOnly,
                host_device_id: None,
                is_orchestrator: false,
                pinned: false,
                voice_id: None,
                inherit_host_skills: true,
                auto_approve_permissions: true,
                parent_bot_id: Some(lead_id.clone()),
            });
            state.coworkers.push(CoWorker {
                id: "subbot-2".into(),
                name: "AuditorHistorico".into(),
                role: "Audit Researcher".into(),
                status: "idle".into(),
                responsibilities: vec![
                    "Check public security disclosures and audit reports for Edel.".into(),
                ],
                ownerless: false,
                outfit_id: Some("b06".into()),
                custom_avatar_b64: None,
                system_prompt: Some(
                    "Check public security disclosures and audit reports for Edel.".into(),
                ),
                model_id: Some("eigna-base".into()),
                harness_id: None,
                reasoning_effort: ReasoningEffort::Medium,
                speed_tier: SpeedTier::Standard,
                runtime_mode: SandboxRuntimeMode::LocalFree,
                cloud_vm_state: CloudVmPowerState::LocalOnly,
                host_device_id: None,
                is_orchestrator: false,
                pinned: false,
                voice_id: None,
                inherit_host_skills: true,
                auto_approve_permissions: true,
                parent_bot_id: Some(lead_id.clone()),
            });
            state.coworkers.push(CoWorker {
                id: "subbot-3".into(),
                name: "XSSHunter".into(),
                role: "Web App Security".into(),
                status: "working".into(),
                responsibilities: vec![
                    "Inspect swaps.edel.finance CSP headers, CORS, and frontend bundle.".into(),
                ],
                ownerless: false,
                outfit_id: Some("b07".into()),
                custom_avatar_b64: None,
                system_prompt: Some(
                    "Inspect swaps.edel.finance CSP headers, CORS, and frontend bundle.".into(),
                ),
                model_id: Some("eigna-base".into()),
                harness_id: None,
                reasoning_effort: ReasoningEffort::Medium,
                speed_tier: SpeedTier::Standard,
                runtime_mode: SandboxRuntimeMode::LocalFree,
                cloud_vm_state: CloudVmPowerState::LocalOnly,
                host_device_id: None,
                is_orchestrator: false,
                pinned: false,
                voice_id: None,
                inherit_host_skills: true,
                auto_approve_permissions: true,
                parent_bot_id: Some(lead_id.clone()),
            });
            state.conversations.push(crate::api::ConversationSummary {
                id: "conv-subbot-2".into(),
                title: "AuditorHistorico".into(),
                coworker_id: "subbot-2".into(),
                preview: "Checked public repository docs and security.txt.".into(),
                updated_at: "Now".into(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
                group_id: None,
            });
            state.messages_by_conversation.insert(
                "conv-subbot-2".into(),
                vec![
                    ChatMessage {
                        id: "sub-m-1".into(),
                        role: "user".into(),
                        content: "Check public security disclosures and audit reports for Edel."
                            .into(),
                        timestamp: "21:10".into(),
                        engine_label: None,
                        routing_receipt: None,
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some(lead_id.clone()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                    ChatMessage {
                        id: "sub-m-2".into(),
                        role: "assistant".into(),
                        content: "Checked public docs and security headers on swaps.edel.finance. No unverified claims; waiting for contract source verification."
                            .into(),
                        timestamp: "21:11".into(),
                        engine_label: Some("Eigna API · eigna-base".into()),
                        routing_receipt: Some("Sub-Bot · Shared VM".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some("subbot-2".into()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                ],
            );
            state.expanded_sub_bot_ids.insert("subbot-2".into());
            state.normalize_vm_topology();
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "candles-canvas" {
            let bot_conv_id = state.open_bot_workspace(&lead_id);
            state.route = Route::Chat;
            state.sidebar_open = false;
            state.right_panel_open = true;
            state.right_panel_tab = BotPanelTab::Canvas;
            state.selected_coworker_id = lead_id.clone();
            state.selected_conversation_id = bot_conv_id.clone();
            state.active_group_id = None;
            state.bot_panel_details_open = false;
            state.status_banner = None;
            let fixture_candle_msg = r#"Here is the live NVDAe 15m candle tape with Bid/Ask and Spread Guard overlays:

```candles
{
  "symbol": "NVDAe",
  "timeframe": "15m",
  "bid": 137.40,
  "ask": 142.60,
  "mid_ref": 140.00,
  "spread_pct": 3.71,
  "skew_bps": -12.5,
  "forecast_p10": 136.40,
  "forecast_p50": 140.90,
  "forecast_p90": 144.60,
  "spread_guard_min_pct": 1.0,
  "spread_guard_max_pct": 5.0,
  "candles": [
    {"t": "09:30", "o": 136.40, "h": 137.20, "l": 135.80, "c": 136.10, "v": 14200},
    {"t": "09:45", "o": 136.10, "h": 136.85, "l": 135.50, "c": 135.75, "v": 15900},
    {"t": "10:00", "o": 135.75, "h": 137.10, "l": 135.60, "c": 136.95, "v": 16800},
    {"t": "10:15", "o": 136.95, "h": 138.10, "l": 136.70, "c": 137.80, "v": 18200},
    {"t": "10:30", "o": 137.80, "h": 138.40, "l": 136.90, "c": 137.20, "v": 14900},
    {"t": "10:45", "o": 137.20, "h": 137.90, "l": 136.60, "c": 137.75, "v": 13500},
    {"t": "11:00", "o": 137.75, "h": 138.95, "l": 137.50, "c": 138.70, "v": 19400},
    {"t": "11:15", "o": 138.70, "h": 139.60, "l": 138.30, "c": 139.35, "v": 21100},
    {"t": "11:30", "o": 139.35, "h": 139.80, "l": 138.45, "c": 138.60, "v": 17300},
    {"t": "11:45", "o": 138.60, "h": 139.90, "l": 138.40, "c": 139.65, "v": 18900},
    {"t": "12:00", "o": 139.65, "h": 141.10, "l": 139.50, "c": 140.85, "v": 24600},
    {"t": "12:15", "o": 140.85, "h": 141.60, "l": 139.90, "c": 140.20, "v": 20300},
    {"t": "12:30", "o": 140.20, "h": 141.80, "l": 139.95, "c": 141.45, "v": 22900},
    {"t": "12:45", "o": 141.45, "h": 142.30, "l": 140.60, "c": 140.85, "v": 19500},
    {"t": "13:00", "o": 140.85, "h": 141.95, "l": 140.30, "c": 141.70, "v": 21700},
    {"t": "13:15", "o": 141.70, "h": 142.50, "l": 141.20, "c": 142.15, "v": 23800}
  ]
}
```

Spread sits inside the 1.0%–5.0% guard band. Click **Open in Canvas** to inspect bars or request parameter changes."#;
            state.messages_by_conversation.insert(
                bot_conv_id,
                vec![
                    ChatMessage {
                        id: "fx-candle-u1".into(),
                        role: "user".into(),
                        content:
                            "Show NVDAe 15m candles with current Bid/Ask spread guard and forecast."
                                .into(),
                        timestamp: "13:16".into(),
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
                        id: "fx-candle-a1".into(),
                        role: "assistant".into(),
                        content: fixture_candle_msg.into(),
                        timestamp: "13:16".into(),
                        engine_label: Some("Eigna API · edel-mm".into()),
                        routing_receipt: Some("Eigna Model · Private".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some(lead_id.clone()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                ],
            );
            if let Some(art) = crate::canvas_artifacts::extract_chat_artifacts(fixture_candle_msg)
                .primary_artifact()
            {
                state.open_in_canvas(art);
                state.canvas_selected_candle = Some(12);
            }
            fixture_secrets.set_eigna_session_cookie(Some("__Host-eigna=fixture".into()));
        } else if scenario == "badges-showcase" || scenario == "settings-security" {
            state.route = Route::Settings;
            state.settings_tab = SettingsTab::General;
        } else {
            state.route = Route::Chat;
        }
        cx.set_global(ActiveBrandTheme(state.active_brand_theme().cloned()));

        if scenario == "hover-unlimited" {
            plan_badge_hovers.insert(
                "sidebar-plan-badge".into(),
                PlanBadgeHoverState {
                    hovered: true,
                    hover_x: 0.62,
                    hover_y: 0.35,
                    phase: 0.38,
                },
            );
            plan_badge_hovers.insert(
                "bot-panel-plan-badge".into(),
                PlanBadgeHoverState {
                    hovered: true,
                    hover_x: 0.58,
                    hover_y: 0.40,
                    phase: 0.42,
                },
            );
        }

        if scenario == "bot-narrow" {
            state.warming_model_id = Some("acme-company-v3".into());
            state.warming_fallback_notes.insert(
                "fx-n-2".into(),
                "Answered with Eigna Base while acme-company-v3 wakes up in the background. Switching back automatically once ready.".into(),
            );
            state.messages_by_conversation.insert(
                conv_id.clone(),
                vec![
                    ChatMessage {
                        id: "fx-n-1".into(),
                        role: "user".into(),
                        content: "Verify that a very long user prompt wraps cleanly inside the bubble with zero left-edge clipping when the right Devices panel is open and after switching models.".into(),
                        timestamp: "15:10".into(),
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
                        id: "fx-n-2".into(),
                        role: "assistant".into(),
                        content: "### Verified\nAll **hero headers** stay full-width with *zero overlap*, inline `SelectableMessageText` supports drag-to-select across multiple turns, and **Eigna Base** answered immediately while your company model warms in the background.".into(),
                        timestamp: "15:10".into(),
                        engine_label: Some("Eigna Base · acme-company-v3 waking".into()),
                        routing_receipt: Some("ACP · eigna://".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some(lead_id.clone()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                ],
            );
            // Demonstrate multi-message drag selection highlight across User msg 0 -> Bot msg 1!
            chat_selection.select_range(
                &conv_id,
                crate::chat_selection::ChatTextPos {
                    msg_idx: 0,
                    char_offset: 68,
                },
                crate::chat_selection::ChatTextPos {
                    msg_idx: 1,
                    char_offset: 92,
                },
            );
        } else if scenario == "orchestrator-chat" {
            state.messages_by_conversation.insert(
                conv_id.clone(),
                vec![
                    ChatMessage {
                        id: "fx-1".into(),
                        role: "user".into(),
                        content: "Audit the PQ envelope transport and verify the Cloud microVM workspace check.".into(),
                        timestamp: "14:20".into(),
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
                        id: "fx-2".into(),
                        role: "assistant".into(),
                        content: "Verified **X25519+ML-KEM-1024** envelope sealing and isolated Cloud microVM workspace checks across devices.".into(),
                        timestamp: "14:20".into(),
                        engine_label: Some("Eigna API · eigna-base".into()),
                        routing_receipt: Some("ACP · eigna://".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some(lead_id.clone()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                    ChatMessage {
                        id: "fx-3".into(),
                        role: "assistant".into(),
                        content: "Ready to spawn specialist Bots or coordinate Groups whenever you need.".into(),
                        timestamp: "14:21".into(),
                        engine_label: Some("Eigna API · eigna-base".into()),
                        routing_receipt: Some("ACP · eigna://".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some(lead_id),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                ],
            );
        } else if scenario == "subbots-panel" {
            state.messages_by_conversation.insert(
                conv_id.clone(),
                vec![
                    ChatMessage {
                        id: "fx-sb-1".into(),
                        role: "user".into(),
                        content: "Puedes hacer review de swaps.edel.finance y ver si consigues algun finding de csecurity o crypto ?".into(),
                        timestamp: "21:10".into(),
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
                        id: "fx-sb-2".into(),
                        role: "assistant".into(),
                        content: "<think>Break this security review into 3 parallel Sub-Bots sharing our VM without inventing any findings beforehand.</think>\nLaunching 3 parallel Sub-Bots on our shared VM (`ContratoAnalista`, `AuditorHistorico`, `XSSHunter`) to inspect `swaps.edel.finance`. Waiting for their real outputs before reporting findings.\n[SPAWN_BOT: {\"name\": \"ContratoAnalista\", \"role\": \"Smart Contract Auditor\", \"instructions\": \"Inspect verified contracts\"}]\n[SPAWN_BOT: {\"name\": \"AuditorHistorico\", \"role\": \"Audit Researcher\", \"instructions\": \"Check public audits\"}]".into(),
                        timestamp: "21:10".into(),
                        engine_label: Some("Eigna API · eigna-base".into()),
                        routing_receipt: Some("ACP · eigna://".into()),
                        reasoning_content: None,
                        handoffs: vec![
                            BotHandoffEvent {
                                id: "fx-sb-h1".into(),
                                from_bot_id: lead_id.clone(),
                                from_bot_name: lead_name.clone(),
                                to_bot_id: Some("subbot-1".into()),
                                to_name: "ContratoAnalista".into(),
                                kind: HandoffKind::BotSpawned,
                                status: HandoffStatus::Running,
                                summary: "Inspect verified swaps.edel.finance contracts and router invariants.".into(),
                                target_conversation_id: None,
                                target_group_id: None,
                                transport_label: Some("Sub-Bot · Shared VM".into()),
                                elapsed_ms: None,
                            },
                            BotHandoffEvent {
                                id: "fx-sb-h2".into(),
                                from_bot_id: lead_id.clone(),
                                from_bot_name: lead_name.clone(),
                                to_bot_id: Some("subbot-2".into()),
                                to_name: "AuditorHistorico".into(),
                                kind: HandoffKind::BotSpawned,
                                status: HandoffStatus::Completed,
                                summary: "Checked public docs and security headers on swaps.edel.finance.".into(),
                                target_conversation_id: Some("conv-subbot-2".into()),
                                target_group_id: None,
                                transport_label: Some("Sub-Bot · Shared VM".into()),
                                elapsed_ms: Some(420),
                            },
                            BotHandoffEvent {
                                id: "fx-sb-h3".into(),
                                from_bot_id: lead_id.clone(),
                                from_bot_name: lead_name.clone(),
                                to_bot_id: Some("subbot-3".into()),
                                to_name: "XSSHunter".into(),
                                kind: HandoffKind::BotSpawned,
                                status: HandoffStatus::Running,
                                summary: "Inspect swaps.edel.finance CSP headers, CORS, and frontend bundle.".into(),
                                target_conversation_id: None,
                                target_group_id: None,
                                transport_label: Some("Sub-Bot · Shared VM".into()),
                                elapsed_ms: None,
                            },
                        ],
                        sender_bot_id: Some(lead_id),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                ],
            );
        } else if scenario == "candles-canvas" {
            // Conversation messages and active Canvas artifact already populated above.
        } else {
            state.messages_by_conversation.insert(
                conv_id.clone(),
                vec![
                    ChatMessage {
                        id: "fx-1".into(),
                        role: "user".into(),
                        content: "Audit the PQ envelope transport and verify the Cloud microVM workspace check across MacBook Pro and MacBook Air.".into(),
                        timestamp: "14:20".into(),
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
                        id: "fx-2".into(),
                        role: "assistant".into(),
                        content: "Delegating the **PQ-TLS transport audit** to *Coding Bot* and workspace microVM check to **Cloud Runner** live over `ACP v1`.".into(),
                        timestamp: "14:20".into(),
                        engine_label: Some("Eigna API · eigna-base".into()),
                        routing_receipt: Some("ACP (eigna-pq-acp) -> Eigna PQ channel".into()),
                        reasoning_content: None,
                        handoffs: vec![
                            BotHandoffEvent {
                                id: "fx-h-1".into(),
                                from_bot_id: lead_id.clone(),
                                from_bot_name: lead_name.clone(),
                                to_bot_id: Some("cw-coding-fixture".into()),
                                to_name: "Coding Bot".into(),
                                kind: HandoffKind::BotToBot,
                                status: HandoffStatus::Completed,
                                summary: "Verified monotonic seq=1..8 and X25519+ML-KEM-1024 envelope sealing.".into(),
                                target_conversation_id: None,
                                target_group_id: None,
                                transport_label: Some("ACP · eigna://bot/cw-coding-fixture".into()),
                                elapsed_ms: Some(318),
                            },
                            BotHandoffEvent {
                                id: "fx-h-2".into(),
                                from_bot_id: lead_id.clone(),
                                from_bot_name: lead_name.clone(),
                                to_bot_id: Some("cw-cloud-fixture".into()),
                                to_name: "Cloud Runner".into(),
                                kind: HandoffKind::BotToBot,
                                status: HandoffStatus::Running,
                                summary: "Running cargo test inside isolated Cloud microVM (/workspace)".into(),
                                target_conversation_id: None,
                                target_group_id: None,
                                transport_label: Some("ACP · Cloud microVM · eigna://bot/cw-cloud-fixture".into()),
                                elapsed_ms: None,
                            },
                        ],
                        sender_bot_id: Some(lead_id),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                    ChatMessage {
                        id: "fx-3".into(),
                        role: "assistant".into(),
                        content: "Confirmed `PqEnvelopeAcpTransport<EignaBotAcpTransport>` seals every JSON-RPC 2.0 frame with **X25519+ML-KEM-1024** and **Ed25519+ML-DSA-87**, enforces monotonic sequence numbers, and rejects replays fail-closed.".into(),
                        timestamp: "14:20".into(),
                        engine_label: Some("Eigna API · eigna-coding-v1".into()),
                        routing_receipt: Some("ACP · eigna://bot/cw-coding-fixture · 318 ms".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some("cw-coding-fixture".into()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                ],
            );
        }

        if std::env::var("EIGNA_BOTS_FIXTURE_SELECT_ALL").as_deref() == Ok("1") {
            let active_conv = state.selected_conversation_id.clone();
            let active_msgs: Vec<(String, String)> = state
                .active_messages()
                .iter()
                .map(|msg| {
                    (
                        if msg.role == "user" {
                            "You".to_string()
                        } else {
                            ORCHESTRATOR_BOT_NAME.to_string()
                        },
                        sanitize_conversation_message_text(
                            &msg.role,
                            &msg.content,
                            msg.reasoning_content.clone(),
                        ),
                    )
                })
                .collect();
            if let Some((start, end)) = select_all_conversation_bounds(&active_msgs) {
                chat_selection.select_range(&active_conv, start, end);
            }
        }

        let root_focus = cx.focus_handle();
        let vm_screen_focus = cx.focus_handle();
        let chat_selection_focus = cx.focus_handle();
        let make_input = |id: &'static str, ph: &'static str, cx: &mut Context<Self>| {
            cx.new(|cx| TextInput::new(id, ph, cx).borderless(true).compact(true))
        };

        let mut fx_vault_row_inputs: HashMap<String, Entity<TextInput>> = HashMap::new();
        for (k, v) in fixture_secrets.user_vault_secrets() {
            let input_id = format!("fx-vault-row-{k}");
            let initial = v.clone();
            let ent = cx.new(|cx| {
                TextInput::new(input_id, "Secret value", cx)
                    .with_initial(initial)
                    .masked(true)
                    .compact(true)
                    .min_height(28.0)
            });
            fx_vault_row_inputs.insert(k.clone(), ent);
        }
        let fx_theming_primary = state.theming_draft.primary.clone();
        let fx_theming_accent = state.theming_draft.accent.clone();
        let fx_theming_bg = state.theming_draft.bg.clone();
        let fx_forge_prompt_initial = if scenario == "new-bot-advanced" {
            "Minimalist obsidian robot silhouette with soft mint rim light"
        } else {
            ""
        };

        let composer_placeholder = if let Some(grp) = state
            .active_group_id
            .as_deref()
            .and_then(|gid| state.groups.iter().find(|g| g.id == gid))
        {
            format!("Message {}...", grp.name)
        } else {
            format!(
                "Message {}...",
                state
                    .coworker_by_id(&state.selected_coworker_id)
                    .map(|c| c.name.as_str())
                    .unwrap_or("Eigna Bot")
            )
        };

        Self {
            state,
            secrets: fixture_secrets,
            root_focus,
            search_input: make_input("fx-search", "Search", cx),
            chat_composer: cx.new(|cx| {
                let mut input = TextInput::new("fx-chat-composer", composer_placeholder, cx)
                    .multiline(true)
                    .borderless(true)
                    .min_height(32.0);
                if scenario == "chat-duplex-slash" {
                    input = input.with_initial("/");
                }
                input
            }),
            home_composer: make_input("fx-home", "Message...", cx),
            engine_endpoint_input: make_input("fx-ep", "Endpoint", cx),
            engine_key_input: make_input("fx-key", "Key", cx),
            forge_name_input: cx.new(|cx| {
                TextInput::new("fx-fn", "Name", cx)
                    .compact(true)
                    .min_height(32.0)
            }),
            forge_role_input: cx.new(|cx| {
                TextInput::new("fx-fr", "Role", cx)
                    .compact(true)
                    .min_height(32.0)
            }),
            forge_instructions_input: make_input("fx-fi", "Instructions", cx),
            forge_api_key_input: make_input("fx-fak", "API Key", cx),
            forge_avatar_prompt_input: cx.new(|cx| {
                TextInput::new("fx-forge-avatar-prompt", "Describe your Bot's look...", cx)
                    .with_initial(fx_forge_prompt_initial)
                    .compact(true)
                    .min_height(30.0)
            }),
            edit_bot_name_input: cx.new(|cx| {
                TextInput::new("fx-edit-bot-name", "Bot name", cx)
                    .with_initial("Cloud Runner")
                    .compact(true)
                    .min_height(32.0)
            }),
            edit_bot_role_input: cx.new(|cx| {
                TextInput::new("fx-edit-bot-role", "Role (optional)", cx)
                    .with_initial("Isolated VM QA")
                    .compact(true)
                    .min_height(32.0)
            }),
            edit_bot_avatar_prompt_input: cx.new(|cx| {
                TextInput::new(
                    "fx-edit-bot-avatar-prompt",
                    "Describe your Bot's look...",
                    cx,
                )
                .compact(true)
                .min_height(30.0)
            }),
            routine_input: cx.new(|cx| {
                TextInput::new(
                    "fx-rt",
                    "Every 30 minutes check Gmail and draft replies",
                    cx,
                )
                .compact(true)
                .min_height(32.0)
            }),
            settings_user_input: make_input("fx-su", "User", cx),
            settings_company_input: make_input("fx-sc", "Company", cx),
            settings_eigna_url_input: make_input("fx-surl", "URL", cx),
            settings_eigna_key_input: make_input("fx-skey", "Key", cx),
            settings_markets_mcp_input: make_input("fx-smcp", "MCP", cx),
            plugin_oauth_client_id_input: cx.new(|cx| {
                TextInput::new(
                    "fx-plg-cid",
                    "1234567890-abc.apps.googleusercontent.com",
                    cx,
                )
                .with_initial("841293740112-eigna.apps.googleusercontent.com")
                .compact(true)
            }),
            plugin_oauth_client_secret_input: cx.new(|cx| {
                TextInput::new("fx-plg-csec", "GOCSPX-...", cx)
                    .masked(true)
                    .compact(true)
            }),
            plugin_account_label_input: make_input(
                "fx-plg-acc-lbl",
                "personal, work, studio (optional)",
                cx,
            ),
            plugin_api_token_input: make_input("fx-plg-tok", "Paste API token or op://", cx),
            custom_mcp_name_input: make_input("fx-mcp-name", "Plugin name", cx),
            custom_mcp_url_input: make_input("fx-mcp-url", "https://mcp.example.com/mcp", cx),
            custom_mcp_token_input: make_input("fx-mcp-tok", "Bearer token", cx),
            vm_ssh_host_input: make_input("fx-vm", "Host", cx),
            create_group_name_input: make_input("fx-grp", "Group", cx),
            bot_rename_input: cx.new(|cx| {
                TextInput::new("fx-rename", "Bot name", cx)
                    .with_initial("Cloud Runner")
                    .compact(true)
                    .min_height(30.0)
            }),
            vm_url_input: cx.new(|cx| {
                TextInput::new("fx-vm-url", "https://...", cx)
                    .with_initial("https://app.eigna.ai/models")
                    .borderless(true)
                    .compact(true)
                    .min_height(24.0)
            }),
            vm_terminal_input: cx.new(|cx| {
                TextInput::new("fx-vm-term", "Run a command in /workspace...", cx)
                    .borderless(true)
                    .compact(true)
                    .min_height(26.0)
            }),
            vm_screen_focus,
            vm_screen_bounds: Rc::new(RefCell::new(None)),
            vm_modal_screen_bounds: Rc::new(RefCell::new(None)),
            vm_screens,
            vm_files,
            channel_qr_cache,
            vault_new_key_input: cx.new(|cx| {
                TextInput::new("fx-vault-new-key", "STRIPE_API_KEY", cx)
                    .compact(true)
                    .min_height(30.0)
            }),
            vault_new_value_input: cx.new(|cx| {
                TextInput::new("fx-vault-new-val", "Secret value", cx)
                    .masked(true)
                    .compact(true)
                    .min_height(30.0)
            }),
            vault_row_inputs: fx_vault_row_inputs,
            theming_primary_input: cx.new(|cx| {
                TextInput::new("fx-theming-primary", "#041914", cx)
                    .with_initial(fx_theming_primary)
                    .compact(true)
                    .min_height(30.0)
            }),
            theming_accent_input: cx.new(|cx| {
                TextInput::new("fx-theming-accent", "#a8fad1", cx)
                    .with_initial(fx_theming_accent)
                    .compact(true)
                    .min_height(30.0)
            }),
            theming_bg_input: cx.new(|cx| {
                TextInput::new("fx-theming-bg", "#ffffff", cx)
                    .with_initial(fx_theming_bg)
                    .compact(true)
                    .min_height(30.0)
            }),
            voice_clone_name_input: cx.new(|cx| {
                let mut input = TextInput::new("fx-voice-clone-name", "Alex", cx)
                    .compact(true)
                    .min_height(30.0);
                if scenario == "settings-voices" {
                    input = input.with_initial("Alex Studio");
                }
                input
            }),
            voice_clone_ref_text_input: cx.new(|cx| {
                TextInput::new(
                    "fx-voice-clone-ref-text",
                    "Optional transcript of what you said in the clip",
                    cx,
                )
                .compact(true)
                .min_height(30.0)
            }),
            bot_skill_name_input: cx.new(|cx| {
                TextInput::new("fx-bot-skill-name", "deploy-check", cx)
                    .compact(true)
                    .min_height(28.0)
            }),
            bot_skill_body_input: cx.new(|cx| {
                TextInput::new(
                    "fx-bot-skill-body",
                    "Short instructions or checklist for this Bot",
                    cx,
                )
                .multiline(true)
                .compact(true)
                .min_height(46.0)
            }),
            canvas_change_input: cx.new(|cx| {
                TextInput::new(
                    "fx-canvas-change-input",
                    t(AppLanguage::En, "canvas.askPlaceholder"),
                    cx,
                )
                .compact(true)
                .min_height(30.0)
            }),
            bot_voice_player: crate::bot_voice::BotVoicePlayer::default(),
            voice_recorder: crate::voice_recorder::VoiceRecorder::new(),
            voice_play_run_id: 0,
            chat_selection,
            chat_selection_focus,
            chat_text_layouts: Rc::new(RefCell::new(Vec::new())),
            chat_scroll_handle: ScrollHandle::new(),
            chat_auto_scroll: chat::ChatAutoScrollState::default(),
            plan_badge_hovers,
            plan_badge_anim_running: false,
            inline_video_cache: InlineVideoFrameCache::default(),
            video_audio: crate::video_audio::VideoAudioController::new(),
            active_run_cancel: None,
            active_run_id: 0,
            active_delegation_cancels: Vec::new(),
            sign_in_cancel: None,
            sign_in_run_id: 0,
            update_download_cancel: None,
            update_download_run_id: 0,
            revealed_secret_run_id: 0,
            vm_screen_poll_run_id: 0,
            channel_pairing_poll_run_id: 0,
            warming_poll_run_id: 0,
            live_bot_sync_loop_started: false,
            plugin_connect_cancel: None,
            plugin_connect_run_id: 0,
            routine_scheduler_started: false,
            running_routine_ids: std::collections::HashSet::new(),
            _local_acp_listener: None,
            remote_acp_listener: None,
            acp_request_tx: None,
            detected_tailscale_ip: None,
            acp_bridge: crate::acp_server::LiveAcpBridgeState::default(),
            _subscriptions: Vec::new(),
        }
    }

    fn start_local_acp_bridge(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) || std::env::var("EIGNA_BOTS_FIXTURE_MODE").as_deref() == Ok("1") {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let Ok(listener) = crate::acp_server::LocalAcpListener::start_in(
            crate::acp_server::default_acp_dir(),
            tx.clone(),
        ) else {
            return;
        };
        let token = listener.descriptor().token.clone();
        self._local_acp_listener = Some(listener);
        self.acp_request_tx = Some(tx);
        self.detected_tailscale_ip = crate::acp_server::detect_tailscale_ipv4();
        if let Some(bind_addr) =
            crate::acp_server::resolve_remote_acp_bind(self.state.remote_mobile_acp_enabled)
        {
            if let Some(tx_ref) = self.acp_request_tx.clone() {
                if let Ok(remote) =
                    crate::acp_server::RemoteAcpTcpListener::start(&bind_addr, token, tx_ref)
                {
                    self.remote_acp_listener = Some(remote);
                }
            }
        }
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(40))
                .await;
            let mut batch = Vec::new();
            while let Ok(req) = rx.try_recv() {
                batch.push(req);
            }
            if batch.is_empty() {
                continue;
            }
            let alive = this.update(cx, |shell, cx| {
                for req in batch {
                    shell.handle_live_acp_request(req, cx);
                }
            });
            if alive.is_err() {
                break;
            }
        })
        .detach();
    }

    fn handle_live_acp_request(
        &mut self,
        req: crate::acp_server::LiveAcpBridgeRequest,
        cx: &mut Context<Self>,
    ) {
        use crate::acp_server::{
            build_approvals_value, build_bots_value, build_canvas_value, build_initialize_result,
            build_plugins_value, build_prompt_notifications, build_status_value,
            collect_canvas_artifacts_json, extract_prompt_text, make_error, make_response,
            resolve_session_new, LiveAcpBridgeEvent, JSONRPC_INVALID_PARAMS,
            JSONRPC_METHOD_NOT_FOUND,
        };
        use serde_json::{json, Value};

        let send_resp = |tx: &std::sync::mpsc::Sender<LiveAcpBridgeEvent>, val: Value| {
            let _ = tx.send(LiveAcpBridgeEvent::Response(val));
        };

        match req.method.as_str() {
            "initialize" => send_resp(
                &req.event_tx,
                make_response(req.id, build_initialize_result(true)),
            ),
            "session/new" => {
                let seq = self.acp_bridge.next_seq();
                match resolve_session_new(&self.state, &req.params, seq) {
                    Ok(rec) => {
                        let val = serde_json::to_value(&rec).unwrap_or_else(|_| json!({}));
                        self.acp_bridge.sessions.insert(rec.session_id.clone(), rec);
                        send_resp(&req.event_tx, make_response(req.id, val));
                    }
                    Err(err) => send_resp(
                        &req.event_tx,
                        make_error(req.id, JSONRPC_INVALID_PARAMS, err),
                    ),
                }
            }
            "session/cancel" => {
                self.stop_running_turn(cx);
                send_resp(
                    &req.event_tx,
                    make_response(req.id, json!({ "cancelled": true })),
                );
            }
            "eigna/status" | "app.state" => send_resp(
                &req.event_tx,
                make_response(req.id, build_status_value(&self.state, true)),
            ),
            "eigna/bots" | "bots.list" => send_resp(
                &req.event_tx,
                make_response(req.id, build_bots_value(&self.state)),
            ),
            "bots.messages" => send_resp(
                &req.event_tx,
                make_response(
                    req.id,
                    crate::acp_server::build_bot_messages_value(&self.state, &req.params),
                ),
            ),
            "eigna/plugins" => send_resp(
                &req.event_tx,
                make_response(req.id, build_plugins_value(&self.state, &self.secrets)),
            ),
            "eigna/canvas" => send_resp(
                &req.event_tx,
                make_response(req.id, build_canvas_value(&self.state)),
            ),
            "eigna/approvals" => send_resp(
                &req.event_tx,
                make_response(req.id, build_approvals_value(&self.state)),
            ),
            "session/prompt" | "chat.send" | "eigna/canvas/requestChange" => {
                let (prompt_text, prompt_echo) = if req.method == "eigna/canvas/requestChange" {
                    let Some(instruction) = req
                        .params
                        .get("instruction")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    else {
                        send_resp(
                            &req.event_tx,
                            make_error(req.id, JSONRPC_INVALID_PARAMS, "instruction is required."),
                        );
                        return;
                    };
                    let Some(artifact) = self.state.active_canvas_artifact.clone() else {
                        send_resp(
                            &req.event_tx,
                            make_error(
                                req.id,
                                JSONRPC_INVALID_PARAMS,
                                "No active Canvas artifact is open.",
                            ),
                        );
                        return;
                    };
                    if let Some(idx) = req
                        .params
                        .get("selectedCandleIndex")
                        .and_then(Value::as_u64)
                    {
                        self.state.canvas_selected_candle = Some(idx as usize);
                    }
                    let built = crate::canvas_artifacts::build_canvas_change_prompt(
                        &artifact,
                        self.state.canvas_selected_candle,
                        self.state.canvas_selected_line,
                        self.state.canvas_show_bid_ask,
                        self.state.canvas_show_spread_guard,
                        self.state.canvas_show_forecast,
                        instruction,
                    );
                    (built.clone(), Some(built))
                } else {
                    let Some(text) = extract_prompt_text(&req.params) else {
                        send_resp(
                            &req.event_tx,
                            make_error(req.id, JSONRPC_INVALID_PARAMS, "prompt text is required."),
                        );
                        return;
                    };
                    (text, None)
                };

                let session = if let Some(sid) = req
                    .params
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    match self.acp_bridge.sessions.get(sid).cloned() {
                        Some(s) => s,
                        None => {
                            send_resp(
                                &req.event_tx,
                                make_error(
                                    req.id,
                                    JSONRPC_INVALID_PARAMS,
                                    format!("Unknown sessionId '{sid}'."),
                                ),
                            );
                            return;
                        }
                    }
                } else {
                    let seq = self.acp_bridge.next_seq();
                    match resolve_session_new(&self.state, &req.params, seq) {
                        Ok(rec) => {
                            self.acp_bridge
                                .sessions
                                .insert(rec.session_id.clone(), rec.clone());
                            rec
                        }
                        Err(err) => {
                            send_resp(
                                &req.event_tx,
                                make_error(req.id, JSONRPC_INVALID_PARAMS, err),
                            );
                            return;
                        }
                    }
                };

                let conv_id = if let Some(gid) = session.group_id.as_deref() {
                    self.state
                        .open_bot_group(gid)
                        .unwrap_or_else(|| self.state.open_bot_workspace(&session.bot_id))
                } else {
                    self.state.open_bot_workspace(&session.bot_id)
                };
                if let Some(mid) = session.model_id.clone() {
                    self.state.select_model(Some(mid));
                }
                if self.state.is_hq_approved() {
                    self.state.route = Route::Chat;
                }
                let before_len = self.state.messages_for(&conv_id).len();
                let before_sub_ids: std::collections::HashSet<String> = self
                    .state
                    .coworkers
                    .iter()
                    .filter(|c| c.is_sub_bot())
                    .map(|c| c.id.clone())
                    .collect();

                self.send_chat_message(prompt_text, cx);
                let run_id = self.active_run_id;
                let req_id = req.id;
                let event_tx = req.event_tx;
                let session_id = session.session_id.clone();
                let model_id = session.model_id.clone();

                cx.spawn(async move |this, cx| {
                    for _ in 0..3000 {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(100))
                            .await;
                        let done = this.update(cx, |shell, _| {
                            let still_running =
                                shell.active_run_cancel.is_some() && shell.active_run_id == run_id;
                            if still_running {
                                return false;
                            }
                            let msgs = shell.state.messages_for(&conv_id);
                            let asst = msgs[before_len.min(msgs.len())..]
                                .iter()
                                .rev()
                                .find(|m| m.role == "assistant")
                                .cloned();
                            let reply = asst.as_ref().map(|m| m.content.clone()).unwrap_or_default();
                            let thinking = asst.as_ref().and_then(|m| m.reasoning_content.clone());
                            let routing_receipt = asst.as_ref().and_then(|m| m.routing_receipt.clone());
                            let canvas_artifacts = collect_canvas_artifacts_json(&reply);
                            let bots_json = build_bots_value(&shell.state);
                            let all_sub_bots = bots_json["subBots"].as_array().cloned().unwrap_or_default();
                            let spawned_sub_bots: Vec<Value> = all_sub_bots
                                .iter()
                                .filter(|b| {
                                    b.get("id")
                                        .and_then(Value::as_str)
                                        .is_some_and(|id| !before_sub_ids.contains(id))
                                })
                                .cloned()
                                .collect();
                            for notif in build_prompt_notifications(
                                &session_id,
                                thinking.as_deref(),
                                &reply,
                                &spawned_sub_bots,
                                &canvas_artifacts,
                            ) {
                                let _ = event_tx.send(LiveAcpBridgeEvent::Notification(notif));
                            }
                            let approvals = build_approvals_value(&shell.state)["approvals"].clone();
                            let mut result = json!({
                                "stopReason": if shell.active_run_id != run_id && asst.is_none() { "cancelled" } else { "end_turn" },
                                "sessionId": session_id,
                                "reply": reply,
                                "thinking": thinking,
                                "modelId": model_id,
                                "routingReceipt": routing_receipt,
                                "subBots": all_sub_bots,
                                "canvasArtifacts": canvas_artifacts,
                                "pendingApprovals": approvals,
                            });
                            if let Some(echo) = prompt_echo.clone() {
                                if let Some(obj) = result.as_object_mut() {
                                    obj.insert("prompt".into(), Value::String(echo));
                                }
                            }
                            let _ = event_tx.send(LiveAcpBridgeEvent::Response(make_response(
                                req_id.clone(),
                                result,
                            )));
                            true
                        });
                        match done {
                            Ok(true) | Err(_) => break,
                            Ok(false) => {}
                        }
                    }
                })
                .detach();
            }
            other => send_resp(
                &req.event_tx,
                make_error(
                    req.id,
                    JSONRPC_METHOD_NOT_FOUND,
                    format!("Method not found: {other}"),
                ),
            ),
        }
    }

    pub fn persist_state(&self) {
        self.state.save_to_disk();
    }

    pub fn persist_secrets(&self) {
        let dir = default_config_dir();
        let _ = save_secrets_to_dir(&dir, &self.secrets);
    }

    pub fn sync_brand_theme_global(&self, cx: &mut Context<Self>) {
        cx.set_global(ActiveBrandTheme(self.state.active_brand_theme().cloned()));
    }

    pub fn set_theme_mode(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.state.theme_mode = mode;
        cx.set_global(mode);
        self.sync_brand_theme_global(cx);
        self.persist_state();
        cx.notify();
    }

    pub fn set_ui_font(&mut self, font: UiFontFamily, cx: &mut Context<Self>) {
        self.state.ui_font = font;
        self.persist_state();
        cx.notify();
    }

    pub fn set_language(&mut self, language: AppLanguage, cx: &mut Context<Self>) {
        self.state.set_language(language);
        let search_placeholder = t(language, "nav.search");
        self.search_input.update(cx, |input, cx| {
            input.set_placeholder(search_placeholder, cx)
        });
        let canvas_placeholder = t(language, "canvas.askPlaceholder");
        self.canvas_change_input.update(cx, |input, cx| {
            input.set_placeholder(canvas_placeholder, cx)
        });
        self.persist_state();
        cx.notify();
    }

    pub fn open_artifact_in_canvas(
        &mut self,
        artifact: crate::canvas_artifacts::CanvasArtifact,
        cx: &mut Context<Self>,
    ) {
        self.state.open_in_canvas(artifact);
        cx.notify();
    }

    pub fn submit_canvas_change_request(&mut self, cx: &mut Context<Self>) {
        let instruction = self.canvas_change_input.read(cx).text().trim().to_string();
        if instruction.is_empty() {
            return;
        }
        self.canvas_change_input
            .update(cx, |input, cx| input.clear(cx));
        self.submit_canvas_change_with_instruction(instruction, cx);
    }

    pub fn submit_canvas_change_with_instruction(
        &mut self,
        instruction: String,
        cx: &mut Context<Self>,
    ) {
        let clean = instruction.trim();
        if clean.is_empty() {
            return;
        }
        let Some(artifact) = self.state.active_canvas_artifact.clone() else {
            return;
        };
        let prompt = crate::canvas_artifacts::build_canvas_change_prompt(
            &artifact,
            self.state.canvas_selected_candle,
            self.state.canvas_selected_line,
            self.state.canvas_show_bid_ask,
            self.state.canvas_show_spread_guard,
            self.state.canvas_show_forecast,
            clean,
        );
        self.send_chat_message(prompt, cx);
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.state.toggle_sidebar();
        self.persist_state();
        cx.notify();
    }

    pub fn set_sidebar_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.state.set_sidebar_open(open);
        self.persist_state();
        cx.notify();
    }

    pub fn open_onboarding_walkthrough(&mut self, cx: &mut Context<Self>) {
        self.state.open_onboarding_modal();
        self.trigger_local_engine_scan(cx);
        cx.notify();
    }

    pub fn set_auto_router_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.state.auto_router_enabled = enabled;
        self.persist_state();
        self.state.status_banner = Some(if enabled {
            "Auto routing on.".into()
        } else {
            "Manual model selection on.".into()
        });
        cx.notify();
    }

    pub fn trigger_export_pq_backup(&mut self, cx: &mut Context<Self>) {
        let dir = default_config_dir();
        match export_encrypted_backup(&dir, &self.secrets) {
            Ok(path) => {
                self.state.status_banner = Some(format!("Saved backup to {}.", path.display()));
                self.state
                    .record_event(format!("Exported backup {}", path.display()));
            }
            Err(err) => {
                self.state.status_banner = Some(format!("Backup failed: {err}"));
            }
        }
        cx.notify();
    }

    pub fn hide_revealed_pq_secret(&mut self, cx: &mut Context<Self>) {
        self.revealed_secret_run_id = self.revealed_secret_run_id.wrapping_add(1);
        self.state.clear_revealed_pq_secret();
        cx.notify();
    }

    pub fn trigger_reveal_pq_secret_with_passkey(&mut self, cx: &mut Context<Self>) {
        if self.state.revealed_pq_secret.is_some() {
            self.hide_revealed_pq_secret(cx);
            return;
        }
        if self.state.revealing_pq_secret {
            return;
        }
        self.revealed_secret_run_id = self.revealed_secret_run_id.wrapping_add(1);
        let run_id = self.revealed_secret_run_id;
        self.state.revealing_pq_secret = true;
        self.state.status_banner = Some("Waiting for OS passkey verification…".into());
        cx.notify();

        let dir = default_config_dir();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let verifier = SystemPasskeyVerifier;
                    reveal_recovery_secret_from_dir(&dir, &verifier)
                })
                .await;

            let revealed_ok = this
                .update(cx, |shell, cx| {
                    if shell.revealed_secret_run_id != run_id {
                        return false;
                    }
                    shell.state.revealing_pq_secret = false;
                    match outcome {
                        Ok(secret) => {
                            shell.state.revealed_pq_secret = Some(secret);
                            shell.state.revealed_pq_secret_secs_left = REVEALED_SECRET_TTL_SECS;
                            shell.state.status_banner = Some(format!(
                                "Passkey verified. Recovery secret auto-hides in {REVEALED_SECRET_TTL_SECS}s."
                            ));
                            shell
                                .state
                                .record_event("Verified passkey for local recovery secret");
                            cx.notify();
                            true
                        }
                        Err(err) => {
                            shell.state.clear_revealed_pq_secret();
                            shell.state.status_banner = Some(err);
                            cx.notify();
                            false
                        }
                    }
                })
                .unwrap_or(false);

            if !revealed_ok {
                return;
            }

            // Auto-clear revealed recovery secret after 30 seconds (or immediately on hide / nav).
            for remaining in (0..REVEALED_SECRET_TTL_SECS).rev() {
                cx.background_executor()
                    .spawn(async move {
                        std::thread::sleep(std::time::Duration::from_secs(1));
                    })
                    .await;
                let keep_going = this
                    .update(cx, |shell, cx| {
                        if shell.revealed_secret_run_id != run_id
                            || shell.state.revealed_pq_secret.is_none()
                            || shell.state.route != Route::Settings
                            || shell.state.settings_tab != SettingsTab::General
                        {
                            shell.state.clear_revealed_pq_secret();
                            cx.notify();
                            return false;
                        }
                        if remaining == 0 {
                            shell.state.clear_revealed_pq_secret();
                            shell.state.status_banner =
                                Some("Recovery secret hidden automatically.".into());
                            cx.notify();
                            return false;
                        }
                        shell.state.revealed_pq_secret_secs_left = remaining;
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    return;
                }
            }
        })
        .detach();
    }

    pub fn trigger_test_markets_mcp(&mut self, cx: &mut Context<Self>) {
        let raw = self
            .settings_markets_mcp_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        if !raw.is_empty() {
            self.state.markets_mcp_url_customized = raw != DEFAULT_MARKETS_MCP_URL;
            self.state.markets_mcp_url = raw;
            self.persist_state();
        }
        let endpoint = self.state.markets_mcp_url.clone();
        self.state.status_banner = Some(format!("Checking {endpoint}…"));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let target = ExecutionTarget::MarketsMcp {
                endpoint: endpoint.clone(),
            };
            let res = cx
                .background_executor()
                .spawn(async move { test_engine_target(&target) })
                .await;
            this.update(cx, |shell, cx| {
                match res {
                    Ok(msg) => {
                        shell.state.markets_mcp_status = Some("Online".into());
                        shell.state.status_banner = Some(msg);
                    }
                    Err(err) => {
                        shell.state.markets_mcp_status = Some("Offline".into());
                        shell.state.status_banner =
                            Some(format!("Edel Markets offline at {endpoint}: {err}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn recheck_permissions_with_prompt(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_os = "macos")]
        {
            let needs_ax = self.state.permissions.items.iter().any(|item| {
                item.kind == PermissionKind::Accessibility
                    && item.status == PermissionStatus::ActionNeeded
            });
            if needs_ax {
                let _ = prompt_accessibility_access();
            }
        }
        self.state.refresh_permissions();
        self.state.status_banner = Some(if self.state.permissions.all_required_granted() {
            "Permissions all set.".into()
        } else {
            self.state.permissions.summary_label()
        });
        cx.notify();
    }

    pub fn cancel_eigna_sign_in(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.sign_in_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.sign_in_run_id = self.sign_in_run_id.wrapping_add(1);
        self.state.eigna_sign_in_state = EignaSignInState::Idle;
        self.state.status_banner = Some("Sign-in cancelled.".into());
        cx.notify();
    }

    pub fn sign_out_eigna_account(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.sign_in_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.sign_in_run_id = self.sign_in_run_id.wrapping_add(1);
        self.video_audio.stop();
        self.secrets.clear_eigna_session();
        let keep_manual_models = self.secrets.eigna_key().is_some();
        let dir = default_config_dir();
        self.state
            .clear_eigna_sign_in_in_dir(&dir, keep_manual_models);
        let new_user = self.state.user_name.clone();
        let new_company = self.state.company.clone();
        self.settings_user_input
            .update(cx, |i, cx| i.set_text(new_user, cx));
        self.settings_company_input
            .update(cx, |i, cx| i.set_text(new_company, cx));
        self.sync_brand_theme_global(cx);
        self.sync_theming_inputs(cx);
        self.persist_secrets();
        self.state.status_banner = Some("Signed out.".into());
        cx.notify();
    }

    /// Signs out of the current account cleanly and immediately opens browser sign-in
    /// with `switch_account=1` so `app.eigna.ai` clears any stale browser session.
    pub fn switch_eigna_account(&mut self, cx: &mut Context<Self>) {
        self.sign_out_eigna_account(cx);
        self.state.force_switch_account_handoff = true;
        self.trigger_eigna_browser_sign_in(cx);
    }

    /// Immediately locks the workspace back to the mandatory Sign-In screen when an
    /// Eigna session expires (`401 Unauthorized`), clearing dead session credentials
    /// from the vault while keeping local Bots and conversations intact.
    pub fn expire_eigna_session(&mut self, cx: &mut Context<Self>) {
        self.video_audio.stop();
        self.secrets.clear_eigna_session();
        self.persist_secrets();
        self.state.mark_eigna_session_expired(None);
        cx.notify();
    }

    /// Re-authenticates the signed-in Eigna account in-place via browser handoff without signing
    /// out or discarding any local Bots or conversations.
    pub fn trigger_eigna_sign_in(&mut self, cx: &mut Context<Self>) {
        self.trigger_eigna_browser_sign_in(cx);
    }

    pub fn trigger_eigna_browser_sign_in(&mut self, cx: &mut Context<Self>) {
        self.trigger_eigna_browser_sign_in_with_provider(None, cx);
    }

    pub fn trigger_eigna_browser_sign_in_with_provider(
        &mut self,
        provider: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let provider_owned = provider
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());
        if let Some(ref slug) = provider_owned {
            if let Err(err) = build_provider_handoff_url("https://app.eigna.ai/app", Some(slug)) {
                self.state.eigna_sign_in_state = EignaSignInState::Error(err.clone());
                self.state.status_banner = Some(err);
                cx.notify();
                return;
            }
        }

        if let Some(prev) = self.sign_in_cancel.take() {
            prev.store(true, Ordering::Relaxed);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.sign_in_cancel = Some(Arc::clone(&cancel));
        self.sign_in_run_id = self.sign_in_run_id.wrapping_add(1);
        let run_id = self.sign_in_run_id;

        let pkce = match generate_pkce_s256() {
            Ok(p) => p,
            Err(err) => {
                self.state.eigna_sign_in_state = EignaSignInState::Error(err.clone());
                self.state.status_banner = Some(err);
                cx.notify();
                return;
            }
        };

        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let switch_account = self.state.force_switch_account_handoff;
        self.state.eigna_sign_in_state = EignaSignInState::Starting;
        cx.notify();

        cx.spawn(async move |this, cx| {
            struct CancelOnDrop(Arc<AtomicBool>);
            impl Drop for CancelOnDrop {
                fn drop(&mut self) {
                    self.0.store(true, Ordering::Relaxed);
                }
            }
            let _cancel_guard = CancelOnDrop(Arc::clone(&cancel));

            let gw_start = gateway_url.clone();
            let challenge = pkce.challenge.clone();
            let started = cx
                .background_executor()
                .spawn(async move { start_eigna_handoff(&gw_start, &challenge) })
                .await;

            let started = match started {
                Ok(s) => s,
                Err(err) => {
                    let _ = this.update(cx, |shell, cx| {
                        if shell.sign_in_run_id != run_id {
                            return;
                        }
                        shell.sign_in_cancel = None;
                        shell.state.eigna_sign_in_state = EignaSignInState::Error(err.clone());
                        shell.state.status_banner = Some(err);
                        cx.notify();
                    });
                    return;
                }
            };

            let handoff_id = started.handoff_id.clone();
            let auth_url = match build_handoff_url(
                &started.authorization_url,
                provider_owned.as_deref(),
                switch_account,
            ) {
                Ok(u) => u,
                Err(err) => {
                    let _ = this.update(cx, |shell, cx| {
                        if shell.sign_in_run_id != run_id {
                            return;
                        }
                        shell.sign_in_cancel = None;
                        shell.state.eigna_sign_in_state = EignaSignInState::Error(err.clone());
                        shell.state.status_banner = Some(err);
                        cx.notify();
                    });
                    return;
                }
            };

            // Plan A: start instant loopback callback listener BEFORE opening the browser.
            // If port 4950 is already in use, gracefully returns None so Plan B takes over.
            let mut callback_rx = LoopbackCallbackListener::bind(
                DEFAULT_CALLBACK_ADDR,
                handoff_id.clone(),
                Arc::clone(&cancel),
            );
            let listener_bound = callback_rx.is_some();

            let open_err = open_target(&auth_url).err();

            let still_active = this
                .update(cx, |shell, cx| {
                    if shell.sign_in_run_id != run_id || cancel.load(Ordering::Relaxed) {
                        return false;
                    }
                    let status_detail = match open_err {
                        Some(err) => format!(
                            "Could not open browser automatically ({err}). Click Open browser again."
                        ),
                        None => SIGN_IN_INITIAL_STATUS_DETAIL.into(),
                    };
                    shell.state.eigna_sign_in_state = EignaSignInState::WaitingForBrowser {
                        handoff_id: handoff_id.clone(),
                        authorization_url: auth_url.clone(),
                        status_detail,
                    };
                    cx.notify();
                    true
                })
                .unwrap_or(false);

            if !still_active {
                return;
            }

            // Phase 1 (Plan A, first 10 seconds): wait for instant loopback webhook with zero polling.
            let plan_a_ms = plan_a_initial_wait_ms(listener_bound);
            if plan_a_ms > 0 {
                let cancel_wait = Arc::clone(&cancel);
                let rx_in = callback_rx.take();
                let (wait_outcome, rx_out) = cx
                    .background_executor()
                    .spawn(async move {
                        let outcome =
                            wait_for_callback_or_cancel(&cancel_wait, rx_in.as_ref(), plan_a_ms);
                        (outcome, rx_in)
                    })
                    .await;
                callback_rx = rx_out;
                if wait_outcome == CallbackWaitOutcome::Cancelled {
                    return;
                }
            }

            // Phase 2 (Plan B fallback polling every 3s, up to 10 min; max 20 req/min < 30 req/min).
            // When Plan A already waited (or received an instant callback), iter 0 exchanges right away.
            // Late callbacks still wake any 3s sleep immediately (< 100ms).
            let mut consecutive_errors: u32 = 0;
            for iter in 0..200 {
                let should_wait_before_poll = iter > 0 || !listener_bound;
                if should_wait_before_poll {
                    let cancel_sleep = Arc::clone(&cancel);
                    let rx_in = callback_rx.take();
                    let (wait_outcome, rx_out) = cx
                        .background_executor()
                        .spawn(async move {
                            let outcome = wait_for_callback_or_cancel(
                                &cancel_sleep,
                                rx_in.as_ref(),
                                PLAN_B_POLL_INTERVAL_MS,
                            );
                            (outcome, rx_in)
                        })
                        .await;
                    callback_rx = rx_out;
                    if wait_outcome == CallbackWaitOutcome::Cancelled {
                        return;
                    }
                }

                let gw_poll = gateway_url.clone();
                let hid = handoff_id.clone();
                let verifier = pkce.verifier.clone();
                let outcome = cx
                    .background_executor()
                    .spawn(async move { exchange_eigna_handoff(&gw_poll, &hid, &verifier) })
                    .await;

                if cancel.load(Ordering::Relaxed) {
                    return;
                }

                match outcome {
                    Ok(HandoffExchangeOutcome::Pending { status, .. }) => {
                        consecutive_errors = 0;
                        let detail = match status.as_str() {
                            "onboarding_required" => {
                                "Complete web onboarding at app.eigna.ai to finish signing in."
                                    .to_string()
                            }
                            "company_preparing" => {
                                "Your company workspace is preparing at app.eigna.ai...".to_string()
                            }
                            _ => SIGN_IN_INITIAL_STATUS_DETAIL.to_string(),
                        };
                        let keep_going = this
                            .update(cx, |shell, cx| {
                                if shell.sign_in_run_id != run_id {
                                    return false;
                                }
                                if let EignaSignInState::WaitingForBrowser {
                                    status_detail, ..
                                } = &mut shell.state.eigna_sign_in_state
                                {
                                    *status_detail = detail;
                                    cx.notify();
                                }
                                true
                            })
                            .unwrap_or(false);
                        if !keep_going {
                            return;
                        }
                    }
                    Ok(HandoffExchangeOutcome::Refused { code, message }) => {
                        let _ = this.update(cx, |shell, cx| {
                            if shell.sign_in_run_id != run_id {
                                return;
                            }
                            shell.sign_in_cancel = None;
                            if matches!(code.as_str(), "company_not_approved" | "denied") {
                                shell.state.eigna_sign_in_state =
                                    EignaSignInState::NotApproved(message.clone());
                            } else {
                                shell.state.eigna_sign_in_state =
                                    EignaSignInState::Error(message.clone());
                            }
                            shell.state.status_banner = Some(message);
                            cx.notify();
                        });
                        return;
                    }
                    Ok(HandoffExchangeOutcome::Complete {
                        account,
                        session_cookie,
                        mut cloud_plan,
                    }) => {
                        let mut account = *account;
                        let (models, delegation_token) = if let Some(ref cookie) = session_cookie {
                            let gw_session = gateway_url.clone();
                            let cookie_session = cookie.clone();
                            if account.memberships.len() <= 1 || cloud_plan.is_none() {
                                if let Ok((full_sess, sess_plan)) = cx
                                    .background_executor()
                                    .spawn(async move {
                                        fetch_eigna_session_with_plan(&gw_session, &cookie_session)
                                    })
                                    .await
                                {
                                    if !full_sess.memberships.is_empty() {
                                        account.memberships = full_sess.memberships;
                                    }
                                    if account.org_slug.is_empty() {
                                        account.org_slug = full_sess.org_slug;
                                    }
                                    if sess_plan.is_some() {
                                        cloud_plan = sess_plan;
                                    }
                                }
                            }
                            let gw_models = gateway_url.clone();
                            let cookie_clone = cookie.clone();
                            cx.background_executor()
                                .spawn(async move {
                                    fetch_eigna_models_with_session(&gw_models, &cookie_clone, None)
                                        .unwrap_or_else(|_| (Vec::new(), None))
                                })
                                .await
                        } else {
                            (Vec::new(), None)
                        };

                        let _ = this.update(cx, |shell, cx| {
                            if shell.sign_in_run_id != run_id {
                                return;
                            }
                            shell.sign_in_cancel = None;
                            let Some(cookie) = session_cookie
                                .map(|c| c.trim().to_string())
                                .filter(|c| !c.is_empty())
                            else {
                                let msg = "Sign-in completed without an active session. Click Sign in with Eigna to try again.".to_string();
                                shell.state.eigna_sign_in_state =
                                    EignaSignInState::Error(msg.clone());
                                shell.state.status_banner = Some(msg);
                                cx.notify();
                                return;
                            };
                            shell.secrets.set_eigna_session_cookie(Some(cookie));
                            shell.secrets.set_eigna_delegation_token(delegation_token);
                            let dir = default_config_dir();
                            let _ =
                                issue_and_store_hq_entitlement(&dir, &mut shell.secrets, &account);
                            let model_count = models.len();
                            let email = account.email.clone();
                            let org = account.org_name.clone();
                            shell.state.apply_eigna_sign_in_in_dir(&dir, account, models);
                            shell.state.sync_cloud_plan_from_session(cloud_plan);
                            let user_display = shell.state.user_name.clone();
                            let org_display = shell.state.company.clone();
                            shell
                                .settings_user_input
                                .update(cx, |i, cx| i.set_text(user_display, cx));
                            shell
                                .settings_company_input
                                .update(cx, |i, cx| i.set_text(org_display, cx));
                            shell.persist_secrets();
                            shell.persist_state();
                            shell
                                .state
                                .record_event(format!("Signed in to Eigna as {email} ({org})"));
                            shell.state.status_banner = Some(format!(
                                "Signed in as {email} ({model_count} {}).",
                                if model_count == 1 { "model" } else { "models" }
                            ));
                            if shell.state.route == Route::Onboarding {
                                shell.state.route = Route::Home;
                            }
                            shell.state.org_brand_theme = None;
                            shell.state.theming_draft = BrandThemePalette::eigna_default();
                            shell.sync_brand_theme_global(cx);
                            shell.sync_theming_inputs(cx);
                            shell.trigger_fetch_org_brand_theme(cx);
                            shell.trigger_refresh_bot_voices(cx);
                            if shell.state.should_show_onboarding_modal() {
                                shell.state.open_onboarding_modal();
                                shell.trigger_local_engine_scan(cx);
                            } else if shell.state.should_show_whats_new_modal() {
                                shell.state.whats_new_modal_open = true;
                            }
                            shell.trigger_pull_user_vault_secrets(cx);
                            shell.trigger_inspect_shared_vm(cx);
                            shell.trigger_register_zk_public_key(cx);
                            shell.trigger_pull_and_reconcile_bots_sync(false, cx);
                            shell.trigger_sync_cloud_vms(cx);
                            cx.activate(true);
                            cx.notify();
                        });
                        return;
                    }
                    Err(err) => {
                        consecutive_errors = consecutive_errors.saturating_add(1);
                        let (extra_backoff_ticks, next_detail) =
                            handoff_poll_error_decision(&err, consecutive_errors);
                        if let Some(detail) = next_detail {
                            let keep_going = this
                                .update(cx, |shell, cx| {
                                    if shell.sign_in_run_id != run_id {
                                        return false;
                                    }
                                    if let EignaSignInState::WaitingForBrowser {
                                        status_detail,
                                        ..
                                    } = &mut shell.state.eigna_sign_in_state
                                    {
                                        *status_detail = detail;
                                        cx.notify();
                                    }
                                    true
                                })
                                .unwrap_or(false);
                            if !keep_going {
                                return;
                            }
                        }
                        if extra_backoff_ticks > 0 {
                            let cancel_backoff = Arc::clone(&cancel);
                            let rx_in = callback_rx.take();
                            let backoff_ms = (extra_backoff_ticks as u64) * 200;
                            let (wait_outcome, rx_out) = cx
                                .background_executor()
                                .spawn(async move {
                                    let outcome = wait_for_callback_or_cancel(
                                        &cancel_backoff,
                                        rx_in.as_ref(),
                                        backoff_ms,
                                    );
                                    (outcome, rx_in)
                                })
                                .await;
                            callback_rx = rx_out;
                            if wait_outcome == CallbackWaitOutcome::Cancelled {
                                return;
                            }
                        }
                    }
                }
            }

            let _ = this.update(cx, |shell, cx| {
                if shell.sign_in_run_id != run_id {
                    return;
                }
                shell.sign_in_cancel = None;
                let msg =
                    "Browser sign-in timed out. Click Sign in with Eigna to try again.".to_string();
                shell.state.eigna_sign_in_state = EignaSignInState::Error(msg.clone());
                shell.state.status_banner = Some(msg);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn mobile_tailscale_pairing_info(&self) -> (bool, Option<String>, Option<String>) {
        let active = self.remote_acp_listener.is_some();
        let endpoint = self.remote_acp_listener.as_ref().map(|r| {
            crate::acp_server::format_mobile_pairing_endpoint(
                r.bound_addr(),
                self.detected_tailscale_ip.as_deref(),
            )
        });
        let token = self
            ._local_acp_listener
            .as_ref()
            .map(|l| l.descriptor().token.clone());
        (active, endpoint, token)
    }

    pub fn set_remote_mobile_acp_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.state.remote_mobile_acp_enabled = enabled;
        self.detected_tailscale_ip = crate::acp_server::detect_tailscale_ipv4();
        if enabled {
            if self.remote_acp_listener.is_none() {
                if let (Some(tx), Some(local)) = (
                    self.acp_request_tx.clone(),
                    self._local_acp_listener.as_ref(),
                ) {
                    let bind =
                        crate::acp_server::resolve_remote_acp_bind(true).unwrap_or_else(|| {
                            format!("0.0.0.0:{}", crate::acp_server::DEFAULT_REMOTE_ACP_PORT)
                        });
                    match crate::acp_server::RemoteAcpTcpListener::start(
                        &bind,
                        local.descriptor().token.clone(),
                        tx,
                    ) {
                        Ok(remote) => {
                            let endpoint = crate::acp_server::format_mobile_pairing_endpoint(
                                remote.bound_addr(),
                                self.detected_tailscale_ip.as_deref(),
                            );
                            self.remote_acp_listener = Some(remote);
                            self.state.status_banner = Some(format!(
                                "Remote Mobile Access (Tailscale) enabled at {endpoint}."
                            ));
                        }
                        Err(err) => {
                            self.state.remote_mobile_acp_enabled = false;
                            self.state.status_banner = Some(err);
                        }
                    }
                }
            }
        } else {
            self.remote_acp_listener = None;
            self.state.status_banner = Some("Remote Mobile Access (Tailscale) disabled.".into());
        }
        self.persist_state();
        cx.notify();
    }

    pub fn trigger_switch_eigna_org(&mut self, org_slug: String, cx: &mut Context<Self>) {
        let Some(cookie) = self.secrets.eigna_session_cookie().map(str::to_string) else {
            self.state.status_banner = Some("Sign in with Eigna to switch companies.".into());
            cx.notify();
            return;
        };
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.company_switcher_open = false;
        self.state.status_banner = Some(format!("Switching to {org_slug}…"));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let gw = gateway_url.clone();
            let slug = org_slug.clone();
            let switched = cx
                .background_executor()
                .spawn(async move { switch_eigna_org(&gw, &cookie, &slug) })
                .await;

            match switched {
                Ok((account, rotated_cookie, cloud_plan)) => {
                    let models = if let Some(ref c) = rotated_cookie {
                        let gw2 = gateway_url.clone();
                        let c2 = c.clone();
                        cx.background_executor()
                            .spawn(async move {
                                fetch_eigna_models_with_session(&gw2, &c2, None)
                                    .map(|(m, _)| m)
                                    .unwrap_or_default()
                            })
                            .await
                    } else {
                        Vec::new()
                    };

                    let _ = this.update(cx, |shell, cx| {
                        let mut account = account;
                        if account.memberships.len() <= 1 {
                            if let Some(prev) = shell.state.eigna_account.as_ref() {
                                if prev.memberships.len() > account.memberships.len() {
                                    account.memberships = prev.memberships.clone();
                                }
                            }
                        }
                        if let Some(c) = rotated_cookie {
                            shell.secrets.set_eigna_session_cookie(Some(c));
                        }
                        shell.secrets.set_eigna_delegation_token(None);
                        let dir = default_config_dir();
                        let _ = issue_and_store_hq_entitlement(&dir, &mut shell.secrets, &account);
                        let org_name = account.org_name.clone();
                        let model_count = models.len();
                        shell.state.selected_model_id = None;
                        shell
                            .state
                            .apply_eigna_sign_in_in_dir(&dir, account, models);
                        shell.state.sync_cloud_plan_from_session(cloud_plan);
                        let company_display = shell.state.company.clone();
                        shell
                            .settings_company_input
                            .update(cx, |i, cx| i.set_text(company_display, cx));
                        shell.state.org_brand_theme = None;
                        shell.state.theming_draft = BrandThemePalette::eigna_default();
                        shell.state.theming_error = None;
                        shell.state.theming_notice = None;
                        shell.sync_brand_theme_global(cx);
                        shell.sync_theming_inputs(cx);
                        shell.persist_secrets();
                        shell.persist_state();
                        shell.state.status_banner = Some(format!(
                            "Switched to {org_name} ({model_count} {}).",
                            if model_count == 1 { "model" } else { "models" }
                        ));
                        shell.trigger_fetch_org_brand_theme(cx);
                        shell.trigger_refresh_bot_voices(cx);
                        shell.trigger_register_zk_public_key(cx);
                        shell.trigger_pull_and_reconcile_bots_sync(false, cx);
                        shell.trigger_sync_cloud_vms(cx);
                        cx.notify();
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |shell, cx| {
                        if is_eigna_session_expired_error(&err) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.status_banner = Some(err);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn trigger_inspect_shared_vm(&mut self, cx: &mut Context<Self>) {
        let cfg = self.state.shared_vm_config.clone();
        self.state.shared_vm_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let status = cx
                .background_executor()
                .spawn(async move { inspect_shared_vm(&cfg) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                let prev_check = shell.state.shared_vm_status.last_check_output.clone();
                shell.state.shared_vm_status = status;
                if shell.state.shared_vm_status.last_check_output.is_none() {
                    shell.state.shared_vm_status.last_check_output = prev_check;
                }
                shell.state.computer.status = match shell.state.shared_vm_status.power_state {
                    VmPowerState::Running => "awake".into(),
                    _ => "asleep".into(),
                };
                shell.state.shared_vm_busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_wake_shared_vm(&mut self, cx: &mut Context<Self>) {
        let cfg = self.state.shared_vm_config.clone();
        let cw_ids: Vec<String> = self
            .state
            .top_level_coworkers()
            .into_iter()
            .map(|c| c.id.clone())
            .collect();
        self.state.shared_vm_busy = true;
        self.state.status_banner = Some("Waking shared VM…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { wake_shared_vm(&cfg, &cw_ids) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.shared_vm_busy = false;
                match res {
                    Ok(status) => {
                        let cid = status
                            .container_id
                            .clone()
                            .unwrap_or_else(|| "shared".into());
                        shell.state.shared_vm_status = status;
                        shell.state.computer.status = "awake".into();
                        shell
                            .state
                            .record_event(format!("Shared VM running ({cid})"));
                        shell.state.status_banner =
                            Some(format!("Shared VM ready ({cid}) for all Bots."));
                    }
                    Err(err) => {
                        shell.state.status_banner = Some(humanize_vm_runtime_error(&err));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_sleep_shared_vm(&mut self, cx: &mut Context<Self>) {
        let cfg = self.state.shared_vm_config.clone();
        self.state.shared_vm_busy = true;
        self.state.status_banner = Some("Stopping shared VM…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { sleep_shared_vm(&cfg) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.shared_vm_busy = false;
                match res {
                    Ok(status) => {
                        shell.state.shared_vm_status = status;
                        shell.state.computer.status = "asleep".into();
                        shell.state.record_event("Shared VM put to sleep");
                        shell.state.status_banner = Some("Shared VM stopped.".into());
                    }
                    Err(err) => {
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_reset_shared_vm(&mut self, cx: &mut Context<Self>) {
        let cfg = self.state.shared_vm_config.clone();
        self.state.shared_vm_busy = true;
        self.state.status_banner = Some("Resetting shared VM…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { reset_shared_vm(&cfg) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.shared_vm_busy = false;
                match res {
                    Ok(status) => {
                        shell.state.shared_vm_status = status;
                        shell.state.computer.status = "asleep".into();
                        shell.state.record_event("Shared VM reset");
                        shell.state.status_banner = Some("Shared VM container removed.".into());
                    }
                    Err(err) => {
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_shared_vm_check(&mut self, cx: &mut Context<Self>) {
        let cfg = self.state.shared_vm_config.clone();
        let cw_id = self.state.vm_owner_bot_id(&self.state.selected_coworker_id);
        let cw_ids: Vec<String> = self
            .state
            .top_level_coworkers()
            .into_iter()
            .map(|c| c.id.clone())
            .collect();
        let vault_env = self.secrets.user_vault_secrets().clone();
        self.state.shared_vm_busy = true;
        self.state.status_banner = Some("Running shared VM check…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let mut st = wake_shared_vm(&cfg, &cw_ids)?;
                    let out = exec_in_shared_vm_with_env(
                        &cfg,
                        &cw_id,
                        "uname -a && ls -la /workspace",
                        &vault_env,
                    )?;
                    st.last_check_output = Some(out);
                    Ok::<_, String>(st)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.shared_vm_busy = false;
                match res {
                    Ok(status) => {
                        shell.state.shared_vm_status = status;
                        shell.state.computer.status = "awake".into();
                        shell.state.record_event("Shared VM health check succeeded");
                        shell.state.status_banner = Some("Shared VM check passed.".into());
                    }
                    Err(err) => {
                        shell.state.status_banner = Some(humanize_vm_runtime_error(&err));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_shared_vm_host(&mut self, cx: &mut Context<Self>) {
        let raw = self.vm_ssh_host_input.read(cx).text().trim().to_string();
        if raw.is_empty() {
            self.clear_shared_vm_host(cx);
            return;
        }
        match validate_remote_ssh_host(&raw) {
            Ok(valid) => {
                self.state.shared_vm_config.remote_ssh_host = Some(valid.clone());
                self.persist_state();
                self.state.status_banner = Some(format!("Shared VM host set to {valid}."));
                self.trigger_inspect_shared_vm(cx);
            }
            Err(err) => {
                self.state.status_banner = Some(err);
                cx.notify();
            }
        }
    }

    pub fn clear_shared_vm_host(&mut self, cx: &mut Context<Self>) {
        self.state.shared_vm_config.remote_ssh_host = None;
        self.vm_ssh_host_input.update(cx, |i, cx| i.clear(cx));
        self.persist_state();
        self.state.status_banner = Some("Switched Shared VM to local container runtime.".into());
        self.trigger_inspect_shared_vm(cx);
    }

    fn cloud_gateway_auth(&self) -> CloudGatewayAuth {
        CloudGatewayAuth {
            session_cookie: self.secrets.eigna_session_cookie().map(str::to_string),
            api_key: self.secrets.eigna_key().map(str::to_string),
            delegation_token: self.secrets.eigna_delegation_token().map(str::to_string),
        }
    }

    fn bot_sync_identity(&self) -> Option<(String, String)> {
        let acc = self.state.eigna_account.as_ref()?;
        let org_id = acc.org_id.trim();
        let email = acc.email.trim();
        if org_id.is_empty() || email.is_empty() {
            None
        } else {
            Some((org_id.to_string(), email.to_string()))
        }
    }

    /// Reconciles live isolated Cloud microVM power state from `GET /v1/cloud-vms`.
    pub fn trigger_sync_cloud_vms(&mut self, cx: &mut Context<Self>) {
        if !self.state.cloud_quota.plan.allows_cloud() {
            return;
        }
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { list_cloud_vms(&gateway_url, &auth) })
                .await;
            let _ = this.update(cx, |shell, cx| match res {
                Ok(vms) => {
                    if shell.state.apply_synced_cloud_vms(vms) {
                        shell.persist_state();
                        cx.notify();
                    }
                }
                Err(CloudVmError::Unauthorized) => {
                    shell.expire_eigna_session(cx);
                }
                Err(_) => {}
            });
        })
        .detach();
    }

    /// Provisions (idempotently) and wakes the isolated Eigna Cloud microVM for `coworker_id`
    /// (resolved to its root top-level VM owner Bot; Groups never own a VM).
    pub fn trigger_wake_cloud_vm(&mut self, coworker_id: String, cx: &mut Context<Self>) {
        if self.state.group_by_id(&coworker_id).is_some() {
            return;
        }
        let coworker_id = self.state.vm_owner_bot_id(&coworker_id);
        if coworker_uses_cybersecurity_model(&self.state, &coworker_id) {
            self.state.status_banner = Some(CYBERSECURITY_CLOUD_BLOCKED_MSG.into());
            cx.notify();
            return;
        }
        if !self.state.cloud_quota.plan.allows_cloud() {
            self.state.status_banner = Some(
                "Eigna Cloud requires an active paid Cloud plan. Local Bots on this computer remain free."
                    .into(),
            );
            self.state.open_cloud_subscribe_modal();
            cx.notify();
            return;
        }
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.status_banner =
                Some("Sign in with your Eigna account to wake isolated Cloud microVMs.".into());
            cx.notify();
            return;
        }
        let bot_name = self
            .state
            .coworker_by_id(&coworker_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Bot".into());
        let (model_kind, model_id) = self.state.coworker_model_kind_and_id(&coworker_id);
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let bot_id_for_req = coworker_id.clone();
        let bot_name_for_req = bot_name.clone();
        let vault_secrets_for_wake = self.secrets.user_vault_secrets().clone();

        self.state.cloud_vm_busy_action = Some((coworker_id.clone(), "Waking".into()));
        self.state.status_banner = Some(format!("Waking {bot_name} Cloud microVM…"));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let created = provision_cloud_vm(
                        &gateway_url,
                        &auth,
                        &CreateCloudVmPayload {
                            bot_id: bot_id_for_req.clone(),
                            bot_name: Some(bot_name_for_req),
                            idle_auto_pause_secs: None,
                            model_kind,
                            model_id,
                        },
                    )?;
                    let vm = if created.power_state == CloudVmRemotePowerState::Awake {
                        created
                    } else {
                        wake_cloud_vm(&gateway_url, &auth, &bot_id_for_req)?
                    };
                    if !vault_secrets_for_wake.is_empty() {
                        let _ = sync_cloud_vm_vault(
                            &gateway_url,
                            &auth,
                            &bot_id_for_req,
                            &vault_secrets_for_wake,
                        );
                    }
                    Ok(vm)
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.state.cloud_vm_busy_action = None;
                match res {
                    Ok(vm) => {
                        let region = vm.public_region_badge();
                        shell.state.apply_single_cloud_vm(vm);
                        shell
                            .state
                            .record_event(format!("{bot_name} Cloud microVM awake ({region})"));
                        shell.state.status_banner = Some(format!(
                            "{bot_name} isolated Cloud microVM is awake ({region})."
                        ));
                        shell.persist_state();
                        if shell.state.right_panel_open
                            && shell.state.right_panel_tab == BotPanelTab::Screen
                        {
                            shell.trigger_fetch_cloud_vm_screen(coworker_id.clone(), true, cx);
                            shell.ensure_cloud_vm_screen_poll(coworker_id.clone(), cx);
                        } else if shell.state.right_panel_open
                            && shell.state.right_panel_tab == BotPanelTab::Files
                        {
                            shell.trigger_list_cloud_vm_files(coworker_id.clone(), None, cx);
                        }
                    }
                    Err(err) => {
                        match &err {
                            CloudVmError::PlanRequired => {
                                shell.state.open_cloud_subscribe_modal();
                            }
                            CloudVmError::Unauthorized => {
                                shell.expire_eigna_session(cx);
                                return;
                            }
                            CloudVmError::ForbiddenModelKind(_) => {
                                let _ = shell.state.set_coworker_runtime_mode(
                                    &coworker_id,
                                    SandboxRuntimeMode::LocalFree,
                                );
                                shell.persist_state();
                            }
                            _ => {}
                        }
                        shell.state.status_banner = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Pauses an awake Eigna Cloud microVM so it scales to zero (`$0/sec`, `Asleep`).
    pub fn trigger_pause_cloud_vm(&mut self, coworker_id: String, cx: &mut Context<Self>) {
        if self.state.group_by_id(&coworker_id).is_some() {
            return;
        }
        let coworker_id = self.state.vm_owner_bot_id(&coworker_id);
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.status_banner =
                Some("Sign in with your Eigna account to pause Cloud microVMs.".into());
            cx.notify();
            return;
        }
        let bot_name = self
            .state
            .coworker_by_id(&coworker_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Bot".into());
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let bot_id_for_req = coworker_id.clone();

        self.state.cloud_vm_busy_action = Some((coworker_id.clone(), "Pausing".into()));
        self.state.status_banner = Some(format!("Pausing {bot_name} Cloud microVM…"));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { pause_cloud_vm(&gateway_url, &auth, &bot_id_for_req) })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.state.cloud_vm_busy_action = None;
                match res {
                    Ok(vm) => {
                        shell.state.apply_single_cloud_vm(vm);
                        shell.state.record_event(format!(
                            "{bot_name} Cloud microVM paused (asleep · $0/sec)"
                        ));
                        shell.state.status_banner =
                            Some(format!("{bot_name} Cloud microVM paused ($0/sec)."));
                        shell.persist_state();
                    }
                    Err(CloudVmError::NotFound) => {
                        if let Some(cw) = shell
                            .state
                            .coworkers
                            .iter_mut()
                            .find(|c| c.id == coworker_id)
                        {
                            cw.cloud_vm_state = CloudVmPowerState::Sleeping;
                        }
                        shell.state.sync_cloud_quota_counts();
                        shell.state.status_banner = Some(format!(
                            "{bot_name} Cloud microVM is already asleep ($0/sec)."
                        ));
                        shell.persist_state();
                    }
                    Err(err) => {
                        if matches!(err, CloudVmError::Unauthorized) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.status_banner = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs a live bounded check command (`uname -a && id && hostname && ls -la /workspace ...`)
    /// inside `coworker_id`'s isolated Eigna Cloud microVM (auto-provisioning/waking if needed).
    pub fn trigger_exec_cloud_vm_test(&mut self, coworker_id: String, cx: &mut Context<Self>) {
        if self.state.group_by_id(&coworker_id).is_some() {
            return;
        }
        let coworker_id = self.state.vm_owner_bot_id(&coworker_id);
        if coworker_uses_cybersecurity_model(&self.state, &coworker_id) {
            self.state.status_banner = Some(CYBERSECURITY_CLOUD_BLOCKED_MSG.into());
            cx.notify();
            return;
        }
        if !self.state.cloud_quota.plan.allows_cloud() {
            self.state.status_banner = Some(
                "Eigna Cloud requires an active paid Cloud plan. Local Bots on this computer remain free."
                    .into(),
            );
            self.state.open_cloud_subscribe_modal();
            cx.notify();
            return;
        }
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.status_banner =
                Some("Sign in with your Eigna account to run Cloud microVM checks.".into());
            cx.notify();
            return;
        }
        let bot_name = self
            .state
            .coworker_by_id(&coworker_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Bot".into());
        let (model_kind, model_id) = self.state.coworker_model_kind_and_id(&coworker_id);
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let bot_id_for_req = coworker_id.clone();
        let bot_name_for_req = bot_name.clone();

        self.state.cloud_vm_busy_action = Some((coworker_id.clone(), "Testing VM".into()));
        self.state.status_banner = Some(format!(
            "Running VM check in {bot_name} isolated Cloud microVM…"
        ));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let mut vm = provision_cloud_vm(
                        &gateway_url,
                        &auth,
                        &CreateCloudVmPayload {
                            bot_id: bot_id_for_req.clone(),
                            bot_name: Some(bot_name_for_req),
                            idle_auto_pause_secs: None,
                            model_kind,
                            model_id,
                        },
                    )?;
                    if vm.power_state != CloudVmRemotePowerState::Awake {
                        vm = wake_cloud_vm(&gateway_url, &auth, &bot_id_for_req)?;
                    }
                    let exec_out = exec_cloud_vm(
                        &gateway_url,
                        &auth,
                        &bot_id_for_req,
                        DEFAULT_CLOUD_VM_TEST_CMD,
                        Some(DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS),
                    )?;
                    vm.power_state = CloudVmRemotePowerState::Awake;
                    Ok::<_, CloudVmError>((vm, exec_out))
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.state.cloud_vm_busy_action = None;
                match res {
                    Ok((vm, exec_out)) => {
                        let region = vm.public_region_badge();
                        let duration_ms = exec_out.duration_ms;
                        let exit_code = exec_out.exit_code;
                        let formatted = format_cloud_vm_exec_output(&exec_out);
                        shell.state.apply_single_cloud_vm(vm);
                        shell
                            .state
                            .cloud_vm_last_output_by_bot
                            .insert(coworker_id.clone(), formatted);
                        shell.state.record_event(format!(
                            "{bot_name} Cloud microVM check exit {exit_code} ({duration_ms} ms · {region})"
                        ));
                        shell.state.status_banner = Some(format!(
                            "{bot_name} Cloud microVM check passed in {duration_ms} ms ({region})."
                        ));
                        shell.persist_state();
                    }
                    Err(err) => {
                        match &err {
                            CloudVmError::PlanRequired => {
                                shell.state.open_cloud_subscribe_modal();
                            }
                            CloudVmError::Unauthorized => {
                                shell.expire_eigna_session(cx);
                                return;
                            }
                            CloudVmError::ForbiddenModelKind(_) => {
                                let _ = shell.state.set_coworker_runtime_mode(
                                    &coworker_id,
                                    SandboxRuntimeMode::LocalFree,
                                );
                                shell.persist_state();
                            }
                            _ => {}
                        }
                        shell.state.status_banner = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Pulls and reconciles the zero-knowledge encrypted cross-device Bot snapshot (`/v1/bots/sync`).
    pub fn trigger_pull_and_reconcile_bots_sync(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.state.syncing_bots {
            return;
        }
        let Some((org_id, email)) = self.bot_sync_identity() else {
            return;
        };
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let device_id = self.state.current_device.device_id.clone();
        let local_snapshot = BotSyncSnapshot::from_state(&self.state);
        self.state.syncing_bots = true;

        let expected_owner = normalize_account_email(&email);
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    pull_and_reconcile_bot_sync(
                        &gateway_url,
                        &auth,
                        &org_id,
                        &email,
                        Some(&device_id),
                        &local_snapshot,
                    )
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.state.syncing_bots = false;
                if shell.state.active_account_owner_email() != expected_owner {
                    return;
                }
                match res {
                    Ok(outcome) => {
                        let prev_rev = shell.state.bot_sync_revision;
                        shell.state.bot_sync_revision = outcome.revision.max(prev_rev);
                        shell.state.bot_sync_status =
                            Some(format!("Encrypted Bot sync rev {}", outcome.revision));
                        let mut state_changed = outcome.revision != prev_rev;
                        if let Some(ref remote_snap) = outcome.remote_snapshot {
                            let report = merge_synced_bots_snapshot(&mut shell.state, remote_snap);
                            if report.any_local_state_change() {
                                state_changed = true;
                                shell.state.record_event(format!(
                                    "Synced Bots across devices (+{} bots, +{} groups · rev {})",
                                    report.added_bots, report.added_groups, outcome.revision
                                ));
                            }
                        }
                        if outcome.pushed && manual {
                            shell.state.record_event(format!(
                                "Uploaded encrypted Bot snapshot (rev {})",
                                outcome.revision
                            ));
                        }
                        if state_changed {
                            shell.persist_state();
                            cx.notify();
                        }
                    }
                    Err(ref err) if is_eigna_session_expired_error(err) => {
                        shell.expire_eigna_session(cx);
                    }
                    Err(_) => {}
                }
            });
        })
        .detach();
    }

    /// Encrypts and pushes the current sanitized Bot/Group snapshot to `PUT /v1/bots/sync`
    /// on a background thread with automatic `409 Conflict` merge + retry.
    pub fn trigger_push_bots_sync(&mut self, cx: &mut Context<Self>) {
        let Some((org_id, email)) = self.bot_sync_identity() else {
            return;
        };
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let device_id = self.state.current_device.device_id.clone();
        let snapshot = BotSyncSnapshot::from_state(&self.state);
        let expected_rev = self.state.bot_sync_revision;

        let expected_owner = normalize_account_email(&email);
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    push_bot_sync_with_retry(
                        &gateway_url,
                        &auth,
                        &org_id,
                        &email,
                        Some(&device_id),
                        &snapshot,
                        expected_rev,
                    )
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                if shell.state.active_account_owner_email() != expected_owner {
                    return;
                }
                match res {
                    Ok((new_rev, merged_snap)) => {
                        shell.state.bot_sync_revision = new_rev.max(shell.state.bot_sync_revision);
                        shell.state.bot_sync_status =
                            Some(format!("Encrypted Bot sync rev {new_rev}"));
                        let report = merge_synced_bots_snapshot(&mut shell.state, &merged_snap);
                        shell.persist_state();
                        if report.any_local_state_change() {
                            cx.notify();
                        }
                    }
                    Err(ref err) if is_eigna_session_expired_error(err) => {
                        shell.expire_eigna_session(cx);
                    }
                    Err(_) => {}
                }
            });
        })
        .detach();
    }

    /// Lightweight 4-second live cross-device continuity loop: pulls `/v1/bots/sync` while signed
    /// in, fast-pathing to a zero-allocation no-op whenever the server revision matches local state,
    /// and live-merging new messages, Bots, Groups, and Cloud VM state when another device writes.
    pub fn start_live_bot_sync_loop(&mut self, cx: &mut Context<Self>) {
        if self.live_bot_sync_loop_started {
            return;
        }
        self.live_bot_sync_loop_started = true;

        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(4))
                .await;

            let maybe_req = this
                .update(cx, |shell, _cx| {
                    if shell.state.syncing_bots || !shell.state.is_hq_approved() {
                        return None;
                    }
                    let (org_id, email) = shell.bot_sync_identity()?;
                    let auth = shell.cloud_gateway_auth();
                    if !auth.has_credentials() {
                        return None;
                    }
                    let gateway_url = resolve_eigna_gateway_url(Some(&shell.state.eigna_api_base));
                    let known_rev = shell.state.bot_sync_revision;
                    shell.state.syncing_bots = true;
                    Some((gateway_url, auth, org_id, email, known_rev))
                })
                .ok()
                .flatten();

            let Some((gateway_url, auth, org_id, email, known_rev)) = maybe_req else {
                // Stop gracefully if entity was dropped.
                if this.upgrade().is_none() {
                    break;
                }
                continue;
            };

            let expected_owner = normalize_account_email(&email);
            let res = cx
                .background_executor()
                .spawn(async move {
                    pull_bot_sync_if_newer(&gateway_url, &auth, &org_id, &email, known_rev)
                })
                .await;

            let updated = this.update(cx, |shell, cx| {
                shell.state.syncing_bots = false;
                if shell.state.active_account_owner_email() != expected_owner {
                    return;
                }
                match res {
                    Ok(Some((new_rev, remote_snap))) => {
                        shell.state.bot_sync_revision = new_rev.max(shell.state.bot_sync_revision);
                        shell.state.bot_sync_status = Some(format!("Live synced rev {new_rev}"));
                        let report = merge_synced_bots_snapshot(&mut shell.state, &remote_snap);
                        if report.any_local_state_change() || new_rev > known_rev {
                            shell.persist_state();
                            cx.notify();
                        }
                    }
                    Err(ref err) if is_eigna_session_expired_error(err) => {
                        shell.expire_eigna_session(cx);
                    }
                    _ => {}
                }
            });
            if updated.is_err() {
                break;
            }
        })
        .detach();
    }

    // ── Metallic plan badge hover & zero-idle-CPU iridescence drift ──────────────────────────

    pub fn plan_badge_hover_state(&self, id: &str) -> PlanBadgeHoverState {
        self.plan_badge_hovers.get(id).copied().unwrap_or_default()
    }

    pub fn set_plan_badge_hovered(&mut self, id: &str, hovered: bool, cx: &mut Context<Self>) {
        let entry = self.plan_badge_hovers.entry(id.to_string()).or_default();
        if entry.hovered == hovered {
            return;
        }
        entry.hovered = hovered;
        if hovered {
            self.ensure_plan_badge_hover_anim(cx);
        }
        cx.notify();
    }

    pub fn update_plan_badge_pointer(
        &mut self,
        id: &str,
        nx: f32,
        ny: f32,
        cx: &mut Context<Self>,
    ) {
        let entry = self.plan_badge_hovers.entry(id.to_string()).or_default();
        if !entry.hovered {
            return;
        }
        if (entry.hover_x - nx).abs() > 0.008 || (entry.hover_y - ny).abs() > 0.008 {
            entry.hover_x = nx;
            entry.hover_y = ny;
            cx.notify();
        }
    }

    fn ensure_plan_badge_hover_anim(&mut self, cx: &mut Context<Self>) {
        if self.plan_badge_anim_running {
            return;
        }
        self.plan_badge_anim_running = true;
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(33))
                .await;
            let keep_going = this
                .update(cx, |shell, cx| {
                    let mut any_hovered = false;
                    for state in shell.plan_badge_hovers.values_mut() {
                        if state.hovered {
                            state.phase = (state.phase + 0.011).rem_euclid(1.0);
                            any_hovered = true;
                        }
                    }
                    if any_hovered {
                        cx.notify();
                    } else {
                        shell.plan_badge_anim_running = false;
                    }
                    any_hovered
                })
                .unwrap_or(false);
            if !keep_going {
                break;
            }
        })
        .detach();
    }

    // ── Full-conversation text selection & clipboard shortcuts ───────────────────────────────

    fn any_focused_text_input_matching(
        &self,
        window: &Window,
        cx: &Context<Self>,
        pred: impl Fn(&TextInput) -> bool,
    ) -> bool {
        let matches = |input: &Entity<TextInput>| {
            let guard = input.read(cx);
            guard.is_focused(window) && pred(guard)
        };
        [
            &self.search_input,
            &self.chat_composer,
            &self.home_composer,
            &self.engine_endpoint_input,
            &self.engine_key_input,
            &self.forge_name_input,
            &self.forge_role_input,
            &self.forge_instructions_input,
            &self.forge_api_key_input,
            &self.routine_input,
            &self.settings_user_input,
            &self.settings_company_input,
            &self.settings_eigna_url_input,
            &self.settings_eigna_key_input,
            &self.settings_markets_mcp_input,
            &self.plugin_oauth_client_id_input,
            &self.plugin_oauth_client_secret_input,
            &self.plugin_account_label_input,
            &self.plugin_api_token_input,
            &self.custom_mcp_name_input,
            &self.custom_mcp_url_input,
            &self.custom_mcp_token_input,
            &self.vm_ssh_host_input,
            &self.create_group_name_input,
            &self.bot_rename_input,
            &self.forge_avatar_prompt_input,
            &self.edit_bot_name_input,
            &self.edit_bot_role_input,
            &self.edit_bot_avatar_prompt_input,
            &self.vault_new_key_input,
            &self.vault_new_value_input,
            &self.theming_primary_input,
            &self.theming_accent_input,
            &self.theming_bg_input,
            &self.voice_clone_name_input,
            &self.voice_clone_ref_text_input,
            &self.bot_skill_name_input,
            &self.bot_skill_body_input,
            &self.canvas_change_input,
            &self.vm_url_input,
            &self.vm_terminal_input,
        ]
        .iter()
        .any(|input| matches(input))
            || self.vault_row_inputs.values().any(matches)
    }

    pub fn any_text_input_focused(&self, window: &Window, cx: &Context<Self>) -> bool {
        self.any_focused_text_input_matching(window, cx, |_| true)
    }

    pub fn any_non_empty_text_input_focused(&self, window: &Window, cx: &Context<Self>) -> bool {
        self.any_focused_text_input_matching(window, cx, TextInput::has_non_empty_text)
    }

    pub fn any_text_input_with_selection_focused(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> bool {
        self.any_focused_text_input_matching(window, cx, TextInput::has_active_selection)
    }

    pub fn open_bot_inspector(&mut self, coworker_id: String, cx: &mut Context<Self>) {
        self.state.confirm_delete_bot_id = None;
        self.state.inspected_coworker_id = Some(coworker_id.clone());
        let initial_name = self
            .state
            .coworker_by_id(&coworker_id)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        self.bot_rename_input
            .update(cx, |input, cx| input.set_text(initial_name, cx));
        cx.notify();
    }

    pub fn save_inspected_bot_name(&mut self, cx: &mut Context<Self>) {
        let Some(bot_id) = self.state.inspected_coworker_id.clone() else {
            return;
        };
        let next_name = self.bot_rename_input.read(cx).text().to_string();
        match self.state.update_coworker_name(&bot_id, &next_name) {
            Ok(true) => {
                self.persist_state();
                self.trigger_push_bots_sync(cx);
                let clean = next_name.trim().to_string();
                self.state.status_banner = Some(format!("Renamed Bot to {clean}."));
            }
            Ok(false) => {}
            Err(err) => {
                self.state.status_banner = Some(err);
            }
        }
        cx.notify();
    }

    /// Deletes a non-orchestrator Bot, destroys its isolated Cloud microVM via `DELETE /v1/cloud-vms/{bot_id}`
    /// (treating `404` as already-clean success), removes all local state/VM caches/workspace folder,
    /// records a cross-device tombstone, and immediately pushes encrypted Bot sync.
    pub fn delete_bot_and_cleanup(&mut self, coworker_id: &str, cx: &mut Context<Self>) -> bool {
        let Some(cw) = self.state.coworker_by_id(coworker_id).cloned() else {
            return false;
        };
        if is_immutable_orchestrator_bot(&cw) {
            self.state.confirm_delete_bot_id = None;
            self.state.status_banner = Some(format!("{ORCHESTRATOR_BOT_NAME} cannot be deleted."));
            cx.notify();
            return false;
        }

        let bot_id = cw.id.clone();
        let bot_name = cw.name.clone();
        let is_sub_bot = cw.is_sub_bot();
        let had_cloud_vm = !is_sub_bot
            && (cw.runtime_mode == SandboxRuntimeMode::EignaCloud
                || cw.cloud_vm_state != CloudVmPowerState::LocalOnly
                || self.state.cloud_vm_records.contains_key(&bot_id)
                || self.vm_screens.contains_key(&bot_id)
                || self.vm_files.contains_key(&bot_id));
        let auth = self.cloud_gateway_auth();
        let should_destroy_cloud_vm = !is_sub_bot
            && auth.has_credentials()
            && valid_cloud_bot_id(&bot_id)
            && (had_cloud_vm || self.state.cloud_quota.plan != CloudPlanTier::FreeLocal);
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));

        // Clear Shell-level Cloud VM live screen/files caches ONLY for top-level Bots.
        if !is_sub_bot {
            self.vm_screens.remove(&bot_id);
            self.vm_files.remove(&bot_id);
        }

        if !self.state.delete_coworker(&bot_id) {
            return false;
        }
        self.persist_state();
        self.trigger_push_bots_sync(cx);
        self.state.status_banner = Some(if is_sub_bot {
            format!("Removed Sub-Bot {bot_name}.")
        } else if had_cloud_vm {
            format!("Deleted {bot_name} · cleaning up Cloud microVM…")
        } else {
            format!("Deleted {bot_name}.")
        });
        cx.notify();

        if is_sub_bot {
            return true;
        }

        let bot_id_bg = bot_id.clone();
        let bot_name_bg = bot_name.clone();
        cx.spawn(async move |this, cx| {
            let cloud_res = cx
                .background_executor()
                .spawn(async move {
                    let _ = remove_bot_workspace_dir(&bot_id_bg);
                    if should_destroy_cloud_vm {
                        Some(delete_cloud_vm_if_exists(&gateway_url, &auth, &bot_id_bg))
                    } else {
                        None
                    }
                })
                .await;

            if let Some(res) = cloud_res {
                let _ = this.update(cx, |shell, cx| {
                    match res {
                        Ok(Some(_)) => {
                            shell.state.status_banner = Some(format!(
                                "Deleted {bot_name_bg} and destroyed its Cloud microVM."
                            ));
                        }
                        Ok(None) => {
                            if had_cloud_vm {
                                shell.state.status_banner = Some(format!("Deleted {bot_name_bg}."));
                            }
                        }
                        Err(CloudVmError::Unauthorized) => {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        Err(err) => {
                            if had_cloud_vm {
                                shell.state.status_banner = Some(format!(
                                    "Deleted {bot_name_bg} locally; Cloud microVM cleanup deferred: {err}"
                                ));
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        true
    }

    pub fn set_hide_orchestrator_bot(&mut self, hide: bool, cx: &mut Context<Self>) {
        self.state.set_hide_orchestrator_bot(hide);
        self.update_composer_placeholder(cx);
        self.persist_state();
        self.state.status_banner = Some(if hide {
            format!(
                "{ORCHESTRATOR_BOT_NAME} hidden from sidebar. Restore anytime via + or Settings -> General."
            )
        } else {
            format!("{ORCHESTRATOR_BOT_NAME} shown in sidebar.")
        });
        cx.notify();
    }

    pub fn open_edit_bot_modal(
        &mut self,
        coworker_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cw) = self.state.coworker_by_id(&coworker_id).cloned() else {
            return;
        };
        self.state.inspected_coworker_id = None;
        self.state.confirm_delete_bot_id = None;
        self.state.edit_bot_modal_id = Some(cw.id.clone());
        self.state.edit_bot_carousel_index = 0;
        self.state.edit_bot_selected_outfit =
            derive_coworker_bot_dna(&self.state.company, &cw.id, cw.outfit_id.as_deref())
                .outfit
                .id
                .to_string();
        self.state.edit_bot_voice_id = Some(cw.effective_voice_id().to_string());
        self.state.edit_bot_inherit_host_skills = cw.inherit_host_skills;
        self.state.edit_bot_custom_avatar_b64 = cw.custom_avatar_b64;
        self.state.edit_bot_prompt_yours_open = false;
        self.state.edit_bot_avatar_generating = false;
        self.state.edit_bot_avatar_error = None;
        self.edit_bot_name_input
            .update(cx, |i, cx| i.set_text(cw.name, cx));
        self.edit_bot_role_input
            .update(cx, |i, cx| i.set_text(cw.role, cx));
        self.edit_bot_avatar_prompt_input
            .update(cx, |i, cx| i.clear(cx));
        let name_input = self.edit_bot_name_input.clone();
        name_input.read(cx).focus(window);
        cx.notify();
    }

    pub fn save_edit_bot_modal(&mut self, cx: &mut Context<Self>) {
        let Some(bot_id) = self.state.edit_bot_modal_id.clone() else {
            return;
        };
        let next_name = self.edit_bot_name_input.read(cx).text().to_string();
        let next_role = self.edit_bot_role_input.read(cx).text().to_string();
        let next_outfit = if self.state.edit_bot_selected_outfit.trim().is_empty() {
            None
        } else {
            Some(self.state.edit_bot_selected_outfit.clone())
        };
        let next_custom = self.state.edit_bot_custom_avatar_b64.clone();
        match self.state.update_coworker_identity(
            &bot_id,
            &next_name,
            Some(&next_role),
            next_outfit,
            next_custom,
        ) {
            Ok(_) => {
                let clean = next_name.trim().to_string();
                let next_voice = self.state.edit_bot_voice_id.clone();
                let next_inherit = self.state.edit_bot_inherit_host_skills;
                self.state.set_coworker_voice(&bot_id, next_voice);
                self.state
                    .set_coworker_inherit_host_skills(&bot_id, next_inherit);
                self.state.edit_bot_modal_id = None;
                self.state.edit_bot_prompt_yours_open = false;
                self.state.edit_bot_avatar_error = None;
                self.update_composer_placeholder(cx);
                self.persist_state();
                self.trigger_push_bots_sync(cx);
                self.state.status_banner = Some(format!("Updated Bot \"{clean}\"."));
            }
            Err(err) => {
                self.state.edit_bot_avatar_error = Some(err);
            }
        }
        cx.notify();
    }

    pub fn trigger_generate_bot_avatar(
        &mut self,
        target: LookCarouselTarget,
        cx: &mut Context<Self>,
    ) {
        let prompt = match target {
            LookCarouselTarget::Forge => self
                .forge_avatar_prompt_input
                .read(cx)
                .text()
                .trim()
                .to_string(),
            LookCarouselTarget::EditBot => self
                .edit_bot_avatar_prompt_input
                .read(cx)
                .text()
                .trim()
                .to_string(),
        };
        if prompt.is_empty() {
            let msg = Some("Describe the Bot look you want to generate.".to_string());
            match target {
                LookCarouselTarget::Forge => self.state.forge_avatar_error = msg,
                LookCarouselTarget::EditBot => self.state.edit_bot_avatar_error = msg,
            }
            cx.notify();
            return;
        }
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            let msg = Some("Sign in to your Eigna account to generate a custom Bot avatar.".into());
            match target {
                LookCarouselTarget::Forge => self.state.forge_avatar_error = msg,
                LookCarouselTarget::EditBot => self.state.edit_bot_avatar_error = msg,
            }
            cx.notify();
            return;
        }
        match target {
            LookCarouselTarget::Forge => {
                self.state.forge_avatar_generating = true;
                self.state.forge_avatar_error = None;
            }
            LookCarouselTarget::EditBot => {
                self.state.edit_bot_avatar_generating = true;
                self.state.edit_bot_avatar_error = None;
            }
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let generated = generate_bot_avatar(&gateway_url, &auth, &prompt)?;
                    let config_dir = default_config_dir();
                    let (_saved_path, compact_b64) =
                        persist_custom_avatar_png(&config_dir, &generated.image_b64)
                            .map_err(CloudVmError::Other)?;
                    Ok::<_, CloudVmError>(compact_b64)
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                match target {
                    LookCarouselTarget::Forge => shell.state.forge_avatar_generating = false,
                    LookCarouselTarget::EditBot => shell.state.edit_bot_avatar_generating = false,
                }
                match res {
                    Ok(compact_b64) => {
                        match target {
                            LookCarouselTarget::Forge => {
                                shell.state.forge_custom_avatar_b64 = Some(compact_b64);
                                shell.state.forge_avatar_error = None;
                            }
                            LookCarouselTarget::EditBot => {
                                shell.state.edit_bot_custom_avatar_b64 = Some(compact_b64);
                                shell.state.edit_bot_avatar_error = None;
                            }
                        }
                        shell.state.status_banner = Some("Generated custom Bot avatar.".into());
                    }
                    Err(CloudVmError::Unauthorized) => {
                        shell.expire_eigna_session(cx);
                        return;
                    }
                    Err(err) => {
                        let msg = Some(err.to_string());
                        match target {
                            LookCarouselTarget::Forge => shell.state.forge_avatar_error = msg,
                            LookCarouselTarget::EditBot => shell.state.edit_bot_avatar_error = msg,
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_clear_vm_files(&mut self, bot_id: String, cx: &mut Context<Self>) {
        self.state.confirm_clear_vm_files_bot_id = None;
        let Some(cw) = self.state.coworker_by_id(&bot_id).cloned() else {
            cx.notify();
            return;
        };
        let bot_name = cw.name.clone();
        let is_cloud = cw.runtime_mode == SandboxRuntimeMode::EignaCloud;
        self.state.clearing_vm_files_bot_id = Some(bot_id.clone());
        cx.notify();

        if !is_cloud {
            let bot_id_bg = bot_id.clone();
            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move { clear_bot_workspace_files(&bot_id_bg) })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    shell.state.clearing_vm_files_bot_id = None;
                    match res {
                        Ok(removed) => {
                            shell.state.record_event(format!(
                                "Cleared {removed} workspace item(s) for {bot_name}"
                            ));
                            shell.state.status_banner =
                                Some(format!("Cleared workspace files for {bot_name}."));
                        }
                        Err(err) => {
                            shell.state.status_banner = Some(err);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
            return;
        }

        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.clearing_vm_files_bot_id = None;
            self.state.status_banner =
                Some("Sign in to your Eigna account to clear Cloud VM files.".into());
            cx.notify();
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let bot_id_bg = bot_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { clear_cloud_vm_files(&gateway_url, &auth, &bot_id_bg) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.clearing_vm_files_bot_id = None;
                match res {
                    Ok(_) => {
                        shell.vm_files.remove(&bot_id);
                        shell.state.record_event(format!(
                            "Cleared Cloud VM workspace files for {bot_name}"
                        ));
                        shell.state.status_banner =
                            Some(format!("Cleared workspace files for {bot_name}."));
                        shell.trigger_list_cloud_vm_files(bot_id.clone(), None, cx);
                    }
                    Err(CloudVmError::Unauthorized) => {
                        shell.expire_eigna_session(cx);
                        return;
                    }
                    Err(err) => {
                        shell.state.status_banner = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn sync_vault_row_inputs(&mut self, cx: &mut Context<Self>) {
        let keys: Vec<(String, String)> = self
            .secrets
            .user_vault_secrets()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        self.vault_row_inputs
            .retain(|k, _| self.secrets.user_vault_secrets().contains_key(k));
        self.state
            .vault_revealed_keys
            .retain(|k| self.secrets.user_vault_secrets().contains_key(k));
        for (k, v) in keys {
            let revealed = self.state.vault_revealed_keys.contains(&k);
            if let Some(existing) = self.vault_row_inputs.get(&k) {
                existing.update(cx, |input, cx| {
                    input.set_masked(!revealed, cx);
                });
            } else {
                let input_id = format!("vault-row-val-{k}");
                let ent = cx.new(|cx| {
                    TextInput::new(input_id, "Secret value", cx)
                        .with_initial(v)
                        .masked(!revealed)
                        .compact(true)
                        .min_height(28.0)
                });
                self.vault_row_inputs.insert(k, ent);
            }
        }
    }

    pub fn toggle_new_vault_secret_reveal(&mut self, cx: &mut Context<Self>) {
        self.state.vault_new_value_revealed = !self.state.vault_new_value_revealed;
        let masked = !self.state.vault_new_value_revealed;
        self.vault_new_value_input
            .update(cx, |i, cx| i.set_masked(masked, cx));
        cx.notify();
    }

    pub fn toggle_user_vault_secret_reveal(&mut self, key: &str, cx: &mut Context<Self>) {
        let now_revealed = if self.state.vault_revealed_keys.contains(key) {
            self.state.vault_revealed_keys.remove(key);
            false
        } else {
            self.state.vault_revealed_keys.insert(key.to_string());
            true
        };
        if let Some(input) = self.vault_row_inputs.get(key) {
            input.update(cx, |i, cx| i.set_masked(!now_revealed, cx));
        }
        cx.notify();
    }

    pub fn save_new_user_vault_secret(&mut self, cx: &mut Context<Self>) {
        let raw_key = self.vault_new_key_input.read(cx).text().to_string();
        let raw_val = self.vault_new_value_input.read(cx).text().to_string();
        match self
            .secrets
            .set_user_vault_secret(&raw_key, raw_val.clone())
        {
            Ok(canonical_key) => {
                self.state.vault_error = None;
                self.state.vault_new_value_revealed = false;
                self.vault_new_key_input.update(cx, |i, cx| i.clear(cx));
                self.vault_new_value_input.update(cx, |i, cx| {
                    i.clear(cx);
                    i.set_masked(true, cx);
                });
                let input_id = format!("vault-row-val-{canonical_key}");
                let ent = cx.new(|cx| {
                    TextInput::new(input_id, "Secret value", cx)
                        .with_initial(raw_val)
                        .masked(true)
                        .compact(true)
                        .min_height(28.0)
                });
                self.vault_row_inputs.insert(canonical_key.clone(), ent);
                self.state.vault_revealed_keys.remove(&canonical_key);
                self.persist_secrets();
                self.state.status_banner =
                    Some(format!("Saved {canonical_key} in encrypted PQ Vault."));
                self.trigger_sync_user_vault_everywhere(cx);
            }
            Err(err) => {
                self.state.vault_error = Some(err);
            }
        }
        cx.notify();
    }

    pub fn save_existing_user_vault_secret(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(input) = self.vault_row_inputs.get(key) else {
            return;
        };
        let next_val = input.read(cx).text().to_string();
        match self.secrets.set_user_vault_secret(key, next_val) {
            Ok(canonical_key) => {
                self.state.vault_error = None;
                self.state.vault_revealed_keys.remove(&canonical_key);
                if let Some(ent) = self.vault_row_inputs.get(&canonical_key) {
                    ent.update(cx, |i, cx| i.set_masked(true, cx));
                }
                self.persist_secrets();
                self.state.status_banner =
                    Some(format!("Updated {canonical_key} in encrypted PQ Vault."));
                self.trigger_sync_user_vault_everywhere(cx);
            }
            Err(err) => {
                self.state.vault_error = Some(err);
            }
        }
        cx.notify();
    }

    pub fn delete_user_vault_secret(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.secrets.remove_user_vault_secret(key) {
            self.vault_row_inputs.remove(key);
            self.state.vault_revealed_keys.remove(key);
            self.state.vault_error = None;
            self.persist_secrets();
            self.state.status_banner = Some(format!("Removed {key} from Vault."));
            self.trigger_sync_user_vault_everywhere(cx);
            cx.notify();
        }
    }

    pub fn trigger_sync_user_vault_everywhere(&mut self, cx: &mut Context<Self>) {
        let secrets_map = self.secrets.user_vault_secrets().clone();
        let auth = self.cloud_gateway_auth();
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let org_id = self
            .state
            .eigna_account
            .as_ref()
            .map(|a| a.org_id.clone())
            .filter(|s| !s.trim().is_empty());
        let session_cookie = self.secrets.eigna_session_cookie().map(str::to_string);
        let cloud_bot_ids: Vec<String> = self
            .state
            .coworkers
            .iter()
            .filter(|cw| {
                cw.runtime_mode == SandboxRuntimeMode::EignaCloud
                    && self.state.coworker_cloud_status(&cw.id) == CloudVmPowerState::Awake
                    && valid_cloud_bot_id(&cw.id)
            })
            .map(|cw| cw.id.clone())
            .collect();

        if session_cookie.is_none() && (cloud_bot_ids.is_empty() || !auth.has_credentials()) {
            self.state.vault_sync_status = Some("Saved locally in encrypted PQ Vault.".into());
            cx.notify();
            return;
        }
        self.state.vault_sync_status = Some("Syncing encrypted Vault…".into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (vault_synced, cloud_synced_count) = cx
                .background_executor()
                .spawn(async move {
                    let mut vault_ok = false;
                    if let (Some(cookie), Some(oid)) =
                        (session_cookie.as_deref(), org_id.as_deref())
                    {
                        let config_dir = default_config_dir();
                        if sync_user_vault_secrets_to_gateway(
                            &config_dir,
                            &gateway_url,
                            cookie,
                            oid,
                            &secrets_map,
                        )
                        .is_ok()
                        {
                            vault_ok = true;
                        }
                    }
                    let mut cloud_ok = 0usize;
                    if auth.has_credentials() {
                        for bot_id in &cloud_bot_ids {
                            if sync_cloud_vm_vault(&gateway_url, &auth, bot_id, &secrets_map)
                                .is_ok()
                            {
                                cloud_ok += 1;
                            }
                        }
                    }
                    (vault_ok, cloud_ok)
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.state.vault_sync_status = Some(match (vault_synced, cloud_synced_count) {
                    (true, n) if n > 0 => format!(
                        "Encrypted in PQ Vault · Synced to cloud & {n} active Cloud VM{}",
                        if n == 1 { "" } else { "s" }
                    ),
                    (true, _) => "Encrypted in PQ Vault · Synced across devices".into(),
                    (false, n) if n > 0 => format!(
                        "Encrypted locally · Synced to {n} active Cloud VM{}",
                        if n == 1 { "" } else { "s" }
                    ),
                    (false, _) => "Encrypted locally in PQ Vault".into(),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_pull_user_vault_secrets(&mut self, cx: &mut Context<Self>) {
        let Some(cookie) = self.secrets.eigna_session_cookie().map(str::to_string) else {
            return;
        };
        let Some(org_id) = self
            .state
            .eigna_account
            .as_ref()
            .map(|a| a.org_id.clone())
            .filter(|s| !s.trim().is_empty())
        else {
            return;
        };
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let config_dir = default_config_dir();
                    pull_user_vault_secrets_from_gateway(
                        &config_dir,
                        &gateway_url,
                        &cookie,
                        &org_id,
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if let Ok(Some(remote_secrets)) = res {
                    let mut changed = false;
                    for (k, v) in remote_secrets {
                        if !shell.secrets.user_vault_secrets().contains_key(&k)
                            && shell.secrets.set_user_vault_secret(&k, v).is_ok()
                        {
                            changed = true;
                        }
                    }
                    if changed {
                        shell.persist_secrets();
                        shell.sync_vault_row_inputs(cx);
                        shell.state.vault_sync_status =
                            Some("Encrypted in PQ Vault · Synced across devices".into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn trigger_run_local_bot_terminal_command(
        &mut self,
        bot_id: String,
        command: String,
        cx: &mut Context<Self>,
    ) {
        let trimmed = command.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let prompt_cwd = {
            let sess = self
                .state
                .local_vm_terminals
                .entry(bot_id.clone())
                .or_default();
            sess.record_command(&trimmed);
            sess.running = true;
            if sess.cwd.is_empty() || sess.cwd == "/workspace" {
                sess.cwd = "~/workspace".into();
            }
            sess.cwd.clone()
        };
        let vault_env = self.secrets.user_vault_secrets().clone();
        let bot_id_bg = bot_id.clone();
        let cmd_bg = trimmed.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let started = std::time::Instant::now();
            let res = cx
                .background_executor()
                .spawn(
                    async move { run_local_bot_command_with_env(&bot_id_bg, &cmd_bg, &vault_env) },
                )
                .await;
            let elapsed_ms = started.elapsed().as_millis() as u64;

            let _ = this.update(cx, |shell, cx| {
                let sess = shell
                    .state
                    .local_vm_terminals
                    .entry(bot_id.clone())
                    .or_default();
                sess.running = false;
                match res {
                    Ok(resp) => {
                        sess.push_result(prompt_cwd, trimmed, &resp);
                    }
                    Err(err) => {
                        let err_resp = crate::cloud_vms::CloudVmTerminalResponse {
                            vm: None,
                            cwd: sess.cwd.clone(),
                            stdout: String::new(),
                            stderr: err,
                            exit_code: -1,
                            duration_ms: elapsed_ms,
                        };
                        sess.push_result(prompt_cwd, trimmed, &err_resp);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn sync_theming_inputs(&mut self, cx: &mut Context<Self>) {
        let primary = self.state.theming_draft.primary.clone();
        let accent = self.state.theming_draft.accent.clone();
        let bg = self.state.theming_draft.bg.clone();
        self.theming_primary_input
            .update(cx, |i, cx| i.set_text(primary, cx));
        self.theming_accent_input
            .update(cx, |i, cx| i.set_text(accent, cx));
        self.theming_bg_input.update(cx, |i, cx| i.set_text(bg, cx));
    }

    pub fn trigger_fetch_org_brand_theme(&mut self, cx: &mut Context<Self>) {
        let Some(cookie) = self.secrets.eigna_session_cookie().map(str::to_string) else {
            return;
        };
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.theming_loading = true;
        self.state.theming_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { fetch_org_brand_theme(&gateway_url, &cookie) })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.state.theming_loading = false;
                match res {
                    Ok(theme_state) => {
                        shell.state.org_brand_theme = theme_state.theme.clone();
                        shell.state.theming_draft = theme_state
                            .theme
                            .unwrap_or_else(BrandThemePalette::eigna_default);
                        shell.state.theming_error = None;
                        shell.sync_theming_inputs(cx);
                        shell.sync_brand_theme_global(cx);
                        shell.persist_state();
                    }
                    Err(OrgThemeError::Unauthorized) => {
                        shell.expire_eigna_session(cx);
                        return;
                    }
                    Err(err) => {
                        shell.state.theming_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_save_org_brand_theme(&mut self, cx: &mut Context<Self>) {
        let Some(cookie) = self.secrets.eigna_session_cookie().map(str::to_string) else {
            self.state.theming_error =
                Some("Sign in to your Eigna account to save organization theming.".into());
            cx.notify();
            return;
        };
        let normalized = match self.state.theming_draft.validated() {
            Ok(p) => p,
            Err(err) => {
                self.state.theming_error = Some(err);
                cx.notify();
                return;
            }
        };
        let expected = self.state.org_brand_theme.clone();
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.theming_saving = true;
        self.state.theming_error = None;
        self.state.theming_notice = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    put_org_brand_theme(
                        &gateway_url,
                        &cookie,
                        Some(&normalized),
                        expected.as_ref(),
                    )
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.state.theming_saving = false;
                match res {
                    Ok(saved) => {
                        shell.state.org_brand_theme = saved.theme.clone();
                        shell.state.theming_draft = saved
                            .theme
                            .unwrap_or_else(BrandThemePalette::eigna_default);
                        shell.state.use_org_brand_theme = true;
                        shell.state.theming_error = None;
                        shell.state.theming_notice =
                            Some("Saved organization theme and synced with app.eigna.ai.".into());
                        shell.sync_theming_inputs(cx);
                        shell.sync_brand_theme_global(cx);
                        shell.persist_state();
                        shell.state.status_banner = Some("Saved organization brand theme.".into());
                    }
                    Err(OrgThemeError::Conflict) => {
                        shell.state.theming_error = Some(
                            "Organization theme was updated elsewhere. Refreshed to latest palette."
                                .into(),
                        );
                        shell.trigger_fetch_org_brand_theme(cx);
                    }
                    Err(OrgThemeError::Forbidden) => {
                        shell.state.theming_error = Some(
                            "Only workspace admins can edit the organization theme. Viewing in read-only mode."
                                .into(),
                        );
                    }
                    Err(OrgThemeError::Unauthorized) => {
                        shell.expire_eigna_session(cx);
                        return;
                    }
                    Err(err) => {
                        shell.state.theming_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_reset_org_brand_theme(&mut self, cx: &mut Context<Self>) {
        let Some(cookie) = self.secrets.eigna_session_cookie().map(str::to_string) else {
            self.state.org_brand_theme = None;
            self.state.theming_draft = BrandThemePalette::eigna_default();
            self.sync_theming_inputs(cx);
            self.sync_brand_theme_global(cx);
            self.persist_state();
            self.state.theming_notice = Some("Reset local preview to Eigna default.".into());
            cx.notify();
            return;
        };
        let expected = self.state.org_brand_theme.clone();
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.theming_saving = true;
        self.state.theming_error = None;
        self.state.theming_notice = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    put_org_brand_theme(&gateway_url, &cookie, None, expected.as_ref())
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.state.theming_saving = false;
                match res {
                    Ok(_) => {
                        shell.state.org_brand_theme = None;
                        shell.state.theming_draft = BrandThemePalette::eigna_default();
                        shell.state.theming_error = None;
                        shell.state.theming_notice =
                            Some("Reset organization theme to Eigna default.".into());
                        shell.sync_theming_inputs(cx);
                        shell.sync_brand_theme_global(cx);
                        shell.persist_state();
                        shell.state.status_banner =
                            Some("Reset organization theme to Eigna default.".into());
                    }
                    Err(OrgThemeError::Conflict) => {
                        shell.state.theming_error = Some(
                            "Organization theme was updated elsewhere. Refreshed to latest palette."
                                .into(),
                        );
                        shell.trigger_fetch_org_brand_theme(cx);
                    }
                    Err(OrgThemeError::Forbidden) => {
                        shell.state.theming_error =
                            Some("Only workspace admins can reset the organization theme.".into());
                    }
                    Err(OrgThemeError::Unauthorized) => {
                        shell.expire_eigna_session(cx);
                        return;
                    }
                    Err(err) => {
                        shell.state.theming_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn active_conversation_speaker_messages(&self) -> Vec<(String, String)> {
        let active_cw_name = self
            .state
            .coworker_by_id(&self.state.selected_coworker_id)
            .map(|c| c.name.as_str())
            .unwrap_or(ORCHESTRATOR_BOT_NAME);
        self.state
            .active_messages()
            .iter()
            .map(|msg| {
                let text = sanitize_conversation_message_text(
                    &msg.role,
                    &msg.content,
                    msg.reasoning_content.clone(),
                );
                if msg.role == "user" {
                    ("You".to_string(), text)
                } else {
                    let speaker = msg
                        .sender_bot_id
                        .as_deref()
                        .and_then(|sid| self.state.coworker_by_id(sid).map(|b| b.name.as_str()))
                        .unwrap_or(active_cw_name)
                        .to_string();
                    (speaker, text)
                }
            })
            .collect()
    }

    pub fn copy_active_chat_selection(&mut self, cx: &mut Context<Self>) -> bool {
        let conv_id = self.state.selected_conversation_id.clone();
        if !self.chat_selection.has_selection_for(&conv_id) {
            return false;
        }
        let messages = self.active_conversation_speaker_messages();
        let Some(selected) =
            extract_selected_conversation_text(&messages, &self.chat_selection, &conv_id)
        else {
            return false;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(selected.clone()));
        let _ = copy_to_system_clipboard(&selected);
        self.state.status_banner = Some("Copied conversation to clipboard.".into());
        cx.notify();
        true
    }

    pub fn select_all_active_chat(&mut self, cx: &mut Context<Self>) -> bool {
        let conv_id = self.state.selected_conversation_id.clone();
        let messages = self.active_conversation_speaker_messages();
        let Some((start, end)) = select_all_conversation_bounds(&messages) else {
            return false;
        };
        self.chat_selection.select_range(&conv_id, start, end);
        self.state.status_banner =
            Some("Selected entire conversation — press Cmd+C / Ctrl+C to copy.".into());
        cx.notify();
        true
    }

    pub fn handle_select_all_conversation(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !should_select_all_conversation(
            self.state.is_hq_approved(),
            self.state.route == Route::Chat,
            self.state.has_blocking_modal_open(),
            self.any_non_empty_text_input_focused(window, cx),
        ) {
            return false;
        }
        if self.select_all_active_chat(cx) {
            self.chat_selection_focus.focus(window);
            true
        } else {
            false
        }
    }

    pub fn handle_copy_conversation_selection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let conv_id = self.state.selected_conversation_id.clone();
        if !should_copy_conversation_selection(
            self.state.is_hq_approved(),
            self.state.route == Route::Chat,
            self.state.has_blocking_modal_open(),
            self.any_text_input_with_selection_focused(window, cx),
            self.chat_selection.has_selection_for(&conv_id),
        ) {
            return false;
        }
        self.copy_active_chat_selection(cx)
    }

    pub fn handle_clear_conversation_selection(&mut self, cx: &mut Context<Self>) -> bool {
        if self
            .chat_selection
            .has_selection_for(&self.state.selected_conversation_id)
            || self.chat_selection.dragging
        {
            self.chat_selection.clear();
            cx.notify();
            return true;
        }
        false
    }

    // ── Background company model readiness polling (after transparent Eigna Base fallback) ──

    pub fn start_warming_model_poll(&mut self, warming_model_id: String, cx: &mut Context<Self>) {
        self.warming_poll_run_id = self.warming_poll_run_id.wrapping_add(1);
        let run_id = self.warming_poll_run_id;

        cx.spawn(async move |this, cx| {
            // Poll every ~20s up to 30 attempts (10 min cap), stopping automatically once ready.
            for _attempt in 0..30u32 {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(20))
                    .await;

                let maybe_req = this
                    .update(cx, |shell, _cx| {
                        if shell.warming_poll_run_id != run_id {
                            return None;
                        }
                        if shell.state.warming_model_id.as_deref()
                            != Some(warming_model_id.as_str())
                        {
                            return None;
                        }
                        let base_url = resolve_eigna_gateway_url(Some(&shell.state.eigna_api_base));
                        let api_key = shell.secrets.eigna_key().map(str::to_string);
                        let session_cookie =
                            shell.secrets.eigna_session_cookie().map(str::to_string);
                        let delegation_token =
                            shell.secrets.eigna_delegation_token().map(str::to_string);
                        if api_key.is_none() && session_cookie.is_none() {
                            return None;
                        }
                        Some((base_url, api_key, session_cookie, delegation_token))
                    })
                    .ok()
                    .flatten();

                let Some((base_url, api_key, session_cookie, delegation_token)) = maybe_req else {
                    break;
                };

                let res = cx
                    .background_executor()
                    .spawn(async move {
                        if let Some(cookie) = session_cookie.as_deref() {
                            fetch_eigna_models_with_session(
                                &base_url,
                                cookie,
                                delegation_token.as_deref(),
                            )
                        } else {
                            let key = api_key.unwrap_or_default();
                            sync_eigna_models(&base_url, &key).map(|m| (m, None))
                        }
                    })
                    .await;

                let is_done = this
                    .update(cx, |shell, cx| {
                        if shell.warming_poll_run_id != run_id {
                            return true;
                        }
                        if let Ok((synced, new_delegation)) = res {
                            if let Some(tok) = new_delegation {
                                shell.secrets.set_eigna_delegation_token(Some(tok));
                                shell.persist_secrets();
                            }
                            shell.state.apply_synced_eigna_models(synced);
                            if shell.state.is_model_ready_in_catalog(&warming_model_id) {
                                let name = shell.state.model_display_name(&warming_model_id);
                                shell.state.warming_model_id = None;
                                shell.state.status_banner = Some(format!(
                                    "{name} is ready. Next turn will use it automatically."
                                ));
                                shell.persist_state();
                                cx.notify();
                                return true;
                            }
                        }
                        false
                    })
                    .unwrap_or(true);

                if is_done {
                    break;
                }
            }
        })
        .detach();
    }

    // ── Live Interactive Cloud MicroVM Screen, Input, Terminal & Files ───────────────────────

    pub fn active_bot_id_for_panel(&self) -> String {
        self.state
            .conversations
            .iter()
            .find(|c| c.id == self.state.selected_conversation_id)
            .map(|c| c.coworker_id.clone())
            .unwrap_or_else(|| self.state.selected_coworker_id.clone())
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_cloud_vm_screen_response(
        &mut self,
        bot_id: &str,
        resp: CloudVmScreenResponse,
        decoded: Option<Arc<RenderImage>>,
        sync_url_input: bool,
        req_seq: u64,
        is_input_response: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(vm) = resp.vm {
            self.state.apply_single_cloud_vm(vm);
        }
        let next_url = resp.url.clone();
        let entry = self.vm_screens.entry(bot_id.to_string()).or_default();
        if !should_apply_screen_frame(
            entry.screen_seq,
            entry.last_applied_seq,
            entry.input_in_flight,
            req_seq,
            is_input_response,
        ) {
            entry.loading = false;
            cx.notify();
            return;
        }
        entry.last_applied_seq = req_seq.max(entry.last_applied_seq);
        if let Some(frame) = decoded {
            entry.frame = Some(frame);
        }
        if resp.width > 0 {
            entry.width = resp.width;
        }
        if resp.height > 0 {
            entry.height = resp.height;
        }
        if !resp.url.trim().is_empty() {
            entry.url = resp.url;
        }
        entry.title = resp.title;
        if !resp.cwd.trim().is_empty() {
            entry.cwd = resp.cwd.clone();
            self.state
                .cloud_vm_terminals
                .entry(bot_id.to_string())
                .or_default()
                .cwd = resp.cwd;
        }
        entry.has_browser = resp.has_browser;
        entry.has_terminal = resp.has_terminal;
        entry.loading = false;
        entry.last_error = None;

        if sync_url_input && !next_url.trim().is_empty() && self.active_bot_id_for_panel() == bot_id
        {
            self.vm_url_input
                .update(cx, |input, cx| input.set_text(next_url, cx));
        }
        cx.notify();
    }

    pub fn record_vm_click_indicator(
        &mut self,
        bot_id: String,
        local_x: f32,
        local_y: f32,
        is_modal: bool,
        cx: &mut Context<Self>,
    ) {
        let now = std::time::Instant::now();
        let entry = self.vm_screens.entry(bot_id.clone()).or_default();
        entry.click_indicator = Some((local_x, local_y, is_modal, now));
        cx.notify();

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(450))
                .await;
            let _ = this.update(cx, |shell, cx| {
                if let Some(entry) = shell.vm_screens.get_mut(&bot_id) {
                    if entry.click_indicator.is_some_and(|(_, _, _, ts)| ts == now) {
                        entry.click_indicator = None;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn trigger_fetch_cloud_vm_screen(
        &mut self,
        bot_id: String,
        sync_url_input: bool,
        cx: &mut Context<Self>,
    ) {
        if self.state.group_by_id(&bot_id).is_some() {
            return;
        }
        let bot_id = self.state.vm_owner_bot_id(&bot_id);
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let entry = self.vm_screens.entry(bot_id.clone()).or_default();
        if entry.loading || entry.input_in_flight > 0 {
            return;
        }
        let req_seq = entry.screen_seq;
        entry.loading = true;
        cx.notify();

        let bot_id_req = bot_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let screen = fetch_cloud_vm_screen(&gateway_url, &auth, &bot_id_req)?;
                    let decoded = if screen.image_b64.trim().is_empty() {
                        None
                    } else {
                        decode_screen_base64_to_render_image(&screen.image_b64).ok()
                    };
                    Ok::<_, CloudVmError>((screen, decoded))
                })
                .await;

            let _ = this.update(cx, |shell, cx| match res {
                Ok((screen, decoded)) => {
                    let should_sync =
                        sync_url_input || shell.vm_url_input.read(cx).text().trim().is_empty();
                    shell.apply_cloud_vm_screen_response(
                        &bot_id,
                        screen,
                        decoded,
                        should_sync,
                        req_seq,
                        false,
                        cx,
                    );
                }
                Err(err) => {
                    let entry = shell.vm_screens.entry(bot_id.clone()).or_default();
                    entry.loading = false;
                    entry.last_error = Some(err.to_string());
                    if matches!(err, CloudVmError::Unauthorized) {
                        shell.expire_eigna_session(cx);
                        return;
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Starts the ~1.5s auto-refresh loop ONLY while the `Screen` tab is open and `bot_id`'s
    /// Cloud microVM is `Awake`. Exits immediately when switching tabs, closing panel, or pausing.
    pub fn ensure_cloud_vm_screen_poll(&mut self, bot_id: String, cx: &mut Context<Self>) {
        self.vm_screen_poll_run_id = self.vm_screen_poll_run_id.wrapping_add(1);
        let run_id = self.vm_screen_poll_run_id;

        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1500))
                .await;

            let should_continue = this
                .update(cx, |shell, cx| {
                    if shell.vm_screen_poll_run_id != run_id {
                        return false;
                    }
                    let visible = (shell.state.route == Route::Chat
                        && shell.state.right_panel_open
                        && shell.state.right_panel_tab == BotPanelTab::Screen)
                        || (shell.state.vm_modal_expanded
                            && shell.state.right_panel_tab == BotPanelTab::Screen);
                    if !visible || shell.active_bot_id_for_panel() != bot_id {
                        return false;
                    }
                    let is_cloud = shell.state.coworker_runtime_mode(&bot_id)
                        == SandboxRuntimeMode::EignaCloud;
                    let is_awake =
                        shell.state.coworker_cloud_status(&bot_id) == CloudVmPowerState::Awake;
                    if !is_cloud || !is_awake {
                        return false;
                    }
                    let busy = shell
                        .vm_screens
                        .get(&bot_id)
                        .is_some_and(|s| s.input_in_flight > 0);
                    if !busy {
                        shell.trigger_fetch_cloud_vm_screen(bot_id.clone(), false, cx);
                    }
                    true
                })
                .unwrap_or(false);

            if !should_continue {
                break;
            }
        })
        .detach();
    }

    pub fn trigger_send_cloud_vm_input(
        &mut self,
        bot_id: String,
        payload: CloudVmInputPayload,
        cx: &mut Context<Self>,
    ) {
        if self.state.group_by_id(&bot_id).is_some() {
            return;
        }
        let bot_id = self.state.vm_owner_bot_id(&bot_id);
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.status_banner =
                Some("Sign in with your Eigna account to control Cloud microVMs.".into());
            cx.notify();
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let is_nav = payload.action == "navigate" || payload.action == "open_browser";
        let action_label = match payload.action.as_str() {
            "click" | "double_click" => "Sending click…",
            "scroll" => "Scrolling…",
            "type" | "key" => "Sending input…",
            _ => "Updating…",
        };
        let entry = self.vm_screens.entry(bot_id.clone()).or_default();
        entry.screen_seq = entry.screen_seq.saturating_add(1);
        let req_seq = entry.screen_seq;
        entry.input_in_flight = entry.input_in_flight.saturating_add(1);
        entry.in_flight_label = Some(action_label.to_string());
        cx.notify();

        let bot_id_req = bot_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let screen = send_cloud_vm_input(&gateway_url, &auth, &bot_id_req, &payload)?;
                    let decoded = if screen.image_b64.trim().is_empty() {
                        None
                    } else {
                        decode_screen_base64_to_render_image(&screen.image_b64).ok()
                    };
                    Ok::<_, CloudVmError>((screen, decoded))
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                if let Some(entry) = shell.vm_screens.get_mut(&bot_id) {
                    entry.input_in_flight = entry.input_in_flight.saturating_sub(1);
                    if entry.input_in_flight == 0 {
                        entry.in_flight_label = None;
                    }
                }
                match res {
                    Ok((screen, decoded)) => {
                        shell.apply_cloud_vm_screen_response(
                            &bot_id, screen, decoded, is_nav, req_seq, true, cx,
                        );
                    }
                    Err(err) => {
                        if matches!(err, CloudVmError::Unauthorized) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.status_banner = Some(err.to_string());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// Destroys and freshly re-provisions a Bot's isolated Cloud microVM so older VMs can
    /// upgrade to the fast 4GB performance profile in one click.
    pub fn trigger_rebuild_cloud_vm(&mut self, bot_id: String, cx: &mut Context<Self>) {
        if self.state.group_by_id(&bot_id).is_some() {
            return;
        }
        let bot_id = self.state.vm_owner_bot_id(&bot_id);
        if self.state.rebuilding_vm_bot_id.is_some() {
            return;
        }
        if coworker_uses_cybersecurity_model(&self.state, &bot_id) {
            self.state.status_banner = Some(CYBERSECURITY_CLOUD_BLOCKED_MSG.into());
            cx.notify();
            return;
        }
        if !self.state.cloud_quota.plan.allows_cloud() {
            self.state.open_cloud_subscribe_modal();
            cx.notify();
            return;
        }
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.status_banner =
                Some("Sign in with your Eigna account to upgrade this Cloud microVM.".into());
            cx.notify();
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let bot_name = self
            .state
            .coworker_by_id(&bot_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| bot_id.clone());
        let (model_kind, model_id) = self.state.coworker_model_kind_and_id(&bot_id);
        let payload = CreateCloudVmPayload {
            bot_id: bot_id.clone(),
            bot_name: Some(bot_name.clone()),
            idle_auto_pause_secs: None,
            model_kind,
            model_id,
        };
        self.state.rebuilding_vm_bot_id = Some(bot_id.clone());
        self.vm_screens.remove(&bot_id);
        self.state.status_banner = Some(format!(
            "Rebuilding & upgrading {bot_name}'s Cloud microVM…"
        ));
        cx.notify();

        let bot_id_req = bot_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let _ = delete_cloud_vm_if_exists(&gateway_url, &auth, &bot_id_req)?;
                    let vm = provision_cloud_vm(&gateway_url, &auth, &payload)?;
                    if vm.power_state != CloudVmRemotePowerState::Awake {
                        wake_cloud_vm(&gateway_url, &auth, &bot_id_req)
                    } else {
                        Ok(vm)
                    }
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.state.rebuilding_vm_bot_id = None;
                match res {
                    Ok(vm) => {
                        shell.state.apply_single_cloud_vm(vm);
                        shell.state.status_banner = Some(format!(
                            "Upgraded {bot_name}'s isolated Cloud microVM to high-speed performance."
                        ));
                        shell.trigger_fetch_cloud_vm_screen(bot_id.clone(), true, cx);
                        shell.ensure_cloud_vm_screen_poll(bot_id, cx);
                    }
                    Err(err) => {
                        if matches!(err, CloudVmError::Unauthorized) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.status_banner = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ── Native QR Channel Pairing (`/v1/cloud-vms/{bot_id}/channels/*`) ──────────────────────

    pub fn default_channel_pairing_bot_id(&self) -> String {
        let active = self.active_bot_id_for_panel();
        self.state.vm_owner_bot_id(&active)
    }

    fn is_cloud_vm_bot(&self, bot_id: &str) -> bool {
        let owner_id = self.state.vm_owner_bot_id(bot_id);
        self.state.coworker_runtime_mode(&owner_id) == SandboxRuntimeMode::EignaCloud
    }

    fn cache_channel_qr_images(&mut self, channels: &[ChannelState]) {
        for ch in channels {
            if let Some(qr) = ch.qr.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                if !self.channel_qr_cache.contains_key(qr) {
                    if let Ok(img) = render_qr_to_image(qr, 8) {
                        self.channel_qr_cache.insert(qr.to_string(), img);
                    }
                }
            }
        }
    }

    fn upsert_channel_state_for_bot(&mut self, bot_id: &str, updated: ChannelState) {
        self.cache_channel_qr_images(std::slice::from_ref(&updated));
        let list = self
            .state
            .channel_pairing_states
            .entry(bot_id.to_string())
            .or_default();
        if let Some(existing) = list
            .iter_mut()
            .find(|c| c.channel.eq_ignore_ascii_case(&updated.channel))
        {
            *existing = updated;
        } else {
            list.push(updated);
        }
    }

    fn channel_needs_auto_qr(&self, bot_id: &str, channel: &str) -> bool {
        let existing = self
            .state
            .channel_pairing_states
            .get(bot_id)
            .and_then(|chs| chs.iter().find(|c| c.channel.eq_ignore_ascii_case(channel)));
        match existing {
            None => true,
            Some(ch) => {
                ch.status != "connected"
                    && ch
                        .qr
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .is_none()
            }
        }
    }

    pub fn open_channel_pairing_modal(
        &mut self,
        bot_id: String,
        initial_channel: String,
        cx: &mut Context<Self>,
    ) {
        let owner_id = self.state.vm_owner_bot_id(&bot_id);
        let norm_channel = match initial_channel.trim().to_ascii_lowercase().as_str() {
            "signal" => "signal",
            "telegram" => "telegram",
            _ => "whatsapp",
        };
        self.state.channel_pairing_modal_bot_id = Some(owner_id.clone());
        self.state.channel_pairing_selected_channel = norm_channel.to_string();
        self.state.channel_pairing_error = None;
        self.state.channel_pairing_advanced_open = false;
        cx.notify();
        self.trigger_fetch_vm_channels_inner(owner_id.clone(), true, cx);
        self.ensure_channel_pairing_poll(owner_id, cx);
    }

    pub fn close_channel_pairing_modal(&mut self, cx: &mut Context<Self>) {
        self.state.channel_pairing_modal_bot_id = None;
        self.state.channel_pairing_error = None;
        self.state.channel_pairing_advanced_open = false;
        self.channel_pairing_poll_run_id = self.channel_pairing_poll_run_id.wrapping_add(1);
        cx.notify();
    }

    pub fn toggle_channel_pairing_advanced(&mut self, cx: &mut Context<Self>) {
        self.state.channel_pairing_advanced_open = !self.state.channel_pairing_advanced_open;
        cx.notify();
    }

    pub fn select_channel_pairing_tab(&mut self, channel: String, cx: &mut Context<Self>) {
        let norm = match channel.trim().to_ascii_lowercase().as_str() {
            "signal" => "signal",
            "telegram" => "telegram",
            _ => "whatsapp",
        };
        self.state.channel_pairing_selected_channel = norm.to_string();
        self.state.channel_pairing_error = None;
        if let Some(bot_id) = self.state.channel_pairing_modal_bot_id.clone() {
            if self.channel_needs_auto_qr(&bot_id, norm) && !self.state.channel_pairing_busy {
                self.trigger_start_channel_pair(bot_id.clone(), norm.to_string(), false, cx);
            }
            self.ensure_channel_pairing_poll(bot_id, cx);
        }
        cx.notify();
    }

    pub fn trigger_fetch_vm_channels(&mut self, bot_id: String, cx: &mut Context<Self>) {
        self.trigger_fetch_vm_channels_inner(bot_id, false, cx);
    }

    fn trigger_fetch_vm_channels_inner(
        &mut self,
        bot_id: String,
        auto_pair_if_disconnected: bool,
        cx: &mut Context<Self>,
    ) {
        let owner_id = self.state.vm_owner_bot_id(&bot_id);
        let is_cloud = self.is_cloud_vm_bot(&owner_id);
        if !is_cloud {
            self.state.channel_pairing_loading = true;
            cx.notify();
            let owner_req = owner_id.clone();
            cx.spawn(async move |this, cx| {
                let channels = cx
                    .background_executor()
                    .spawn(async move { crate::local_channels::list_local_channels(&owner_req) })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    shell.state.channel_pairing_loading = false;
                    shell.cache_channel_qr_images(&channels);
                    shell
                        .state
                        .channel_pairing_states
                        .insert(owner_id.clone(), channels);
                    if auto_pair_if_disconnected
                        && shell.state.channel_pairing_modal_bot_id.as_deref()
                            == Some(owner_id.as_str())
                        && !shell.state.channel_pairing_busy
                    {
                        let selected = shell.state.channel_pairing_selected_channel.clone();
                        if shell.channel_needs_auto_qr(&owner_id, &selected) {
                            shell.trigger_start_channel_pair(owner_id.clone(), selected, false, cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
            return;
        }

        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.channel_pairing_loading = true;
        cx.notify();

        let bot_id_req = owner_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { fetch_cloud_vm_channels(&gateway_url, &auth, &bot_id_req) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.channel_pairing_loading = false;
                match res {
                    Ok(resp) => {
                        shell.cache_channel_qr_images(&resp.channels);
                        shell
                            .state
                            .channel_pairing_states
                            .insert(owner_id.clone(), resp.channels);
                        shell.state.channel_pairing_error = None;
                        if auto_pair_if_disconnected
                            && shell.state.channel_pairing_modal_bot_id.as_deref()
                                == Some(owner_id.as_str())
                            && !shell.state.channel_pairing_busy
                        {
                            let selected = shell.state.channel_pairing_selected_channel.clone();
                            if shell.channel_needs_auto_qr(&owner_id, &selected) {
                                shell.trigger_start_channel_pair(
                                    owner_id.clone(),
                                    selected,
                                    false,
                                    cx,
                                );
                            }
                        }
                    }
                    Err(err) => {
                        if matches!(err, CloudVmError::Unauthorized) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.channel_pairing_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn ensure_channel_pairing_poll(&mut self, bot_id: String, cx: &mut Context<Self>) {
        self.channel_pairing_poll_run_id = self.channel_pairing_poll_run_id.wrapping_add(1);
        let run_id = self.channel_pairing_poll_run_id;

        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(3))
                .await;

            let should_continue = this
                .update(cx, |shell, cx| {
                    if shell.channel_pairing_poll_run_id != run_id {
                        return false;
                    }
                    if shell.state.channel_pairing_modal_bot_id.as_deref() != Some(bot_id.as_str())
                    {
                        return false;
                    }
                    let selected = shell.state.channel_pairing_selected_channel.clone();
                    let awaiting_scan = shell
                        .state
                        .channel_pairing_states
                        .get(&bot_id)
                        .and_then(|chs| {
                            chs.iter()
                                .find(|c| c.channel.eq_ignore_ascii_case(&selected))
                        })
                        .is_some_and(|c| c.status == "awaiting_scan");
                    if awaiting_scan && !shell.state.channel_pairing_loading {
                        shell.trigger_fetch_vm_channels(bot_id.clone(), cx);
                    }
                    true
                })
                .unwrap_or(false);

            if !should_continue {
                break;
            }
        })
        .detach();
    }

    pub fn trigger_start_channel_pair(
        &mut self,
        bot_id: String,
        channel: String,
        force_refresh: bool,
        cx: &mut Context<Self>,
    ) {
        let owner_id = self.state.vm_owner_bot_id(&bot_id);
        let is_cloud = self.is_cloud_vm_bot(&owner_id);
        if !is_cloud {
            self.state.channel_pairing_busy = true;
            self.state.channel_pairing_error = None;
            cx.notify();

            let owner_req = owner_id.clone();
            let channel_req = channel.clone();
            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        crate::local_channels::start_local_channel_pair(
                            &owner_req,
                            &channel_req,
                            force_refresh,
                            "Eigna Bots Desktop",
                        )
                    })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    shell.state.channel_pairing_busy = false;
                    match res {
                        Ok(state) => {
                            shell.upsert_channel_state_for_bot(&owner_id, state);
                            shell.state.channel_pairing_error = None;
                            shell.ensure_channel_pairing_poll(owner_id.clone(), cx);
                        }
                        Err(err) => {
                            shell.state.channel_pairing_error = Some(err);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
            return;
        }

        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.channel_pairing_error =
                Some("Sign in with your Eigna account to pair channels.".into());
            cx.notify();
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.channel_pairing_busy = true;
        self.state.channel_pairing_error = None;
        cx.notify();

        let bot_id_req = owner_id.clone();
        let channel_req = channel.clone();
        let payload = StartChannelPairPayload {
            force_refresh,
            device_name: "Eigna Bots Desktop".to_string(),
        };
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    start_cloud_vm_channel_pair(
                        &gateway_url,
                        &auth,
                        &bot_id_req,
                        &channel_req,
                        &payload,
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.channel_pairing_busy = false;
                match res {
                    Ok(state) => {
                        shell.upsert_channel_state_for_bot(&owner_id, state);
                        shell.state.channel_pairing_error = None;
                        shell.ensure_channel_pairing_poll(owner_id.clone(), cx);
                    }
                    Err(err) => {
                        if matches!(err, CloudVmError::Unauthorized) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.channel_pairing_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_channel_action(
        &mut self,
        bot_id: String,
        channel: String,
        payload: ChannelActionPayload,
        cx: &mut Context<Self>,
    ) {
        let owner_id = self.state.vm_owner_bot_id(&bot_id);
        let is_cloud = self.is_cloud_vm_bot(&owner_id);
        if !is_cloud {
            self.state.channel_pairing_busy = true;
            self.state.channel_pairing_error = None;
            cx.notify();

            let owner_req = owner_id.clone();
            let channel_req = channel.clone();
            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        crate::local_channels::apply_local_channel_action(
                            &owner_req,
                            &channel_req,
                            &payload,
                        )
                    })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    shell.state.channel_pairing_busy = false;
                    match res {
                        Ok(state) => {
                            shell.upsert_channel_state_for_bot(&owner_id, state);
                            shell.state.channel_pairing_error = None;
                        }
                        Err(err) => {
                            shell.state.channel_pairing_error = Some(err);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
            return;
        }

        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.channel_pairing_error =
                Some("Sign in with your Eigna account to update channel settings.".into());
            cx.notify();
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.channel_pairing_busy = true;
        self.state.channel_pairing_error = None;
        cx.notify();

        let bot_id_req = owner_id.clone();
        let channel_req = channel.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    send_cloud_vm_channel_action(
                        &gateway_url,
                        &auth,
                        &bot_id_req,
                        &channel_req,
                        &payload,
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.channel_pairing_busy = false;
                match res {
                    Ok(state) => {
                        shell.upsert_channel_state_for_bot(&owner_id, state);
                        shell.state.channel_pairing_error = None;
                    }
                    Err(err) => {
                        if matches!(err, CloudVmError::Unauthorized) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.channel_pairing_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_navigate_cloud_vm_url(&mut self, bot_id: String, cx: &mut Context<Self>) {
        let raw = self.vm_url_input.read(cx).text().to_string();
        let Some(url) = normalize_browser_url(&raw) else {
            return;
        };
        self.vm_url_input
            .update(cx, |input, cx| input.set_text(url.clone(), cx));
        self.trigger_send_cloud_vm_input(bot_id, CloudVmInputPayload::navigate(url), cx);
    }

    pub fn trigger_run_cloud_vm_terminal_command(
        &mut self,
        bot_id: String,
        command: String,
        cx: &mut Context<Self>,
    ) {
        if self.state.group_by_id(&bot_id).is_some() {
            return;
        }
        let bot_id = self.state.vm_owner_bot_id(&bot_id);
        let trimmed = command.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if coworker_uses_cybersecurity_model(&self.state, &bot_id) {
            self.state.status_banner = Some(CYBERSECURITY_CLOUD_BLOCKED_MSG.into());
            cx.notify();
            return;
        }
        if !self.state.cloud_quota.plan.allows_cloud() {
            self.state.open_cloud_subscribe_modal();
            cx.notify();
            return;
        }
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.status_banner =
                Some("Sign in with your Eigna account to use the Cloud microVM terminal.".into());
            cx.notify();
            return;
        }

        let prompt_cwd = {
            let sess = self
                .state
                .cloud_vm_terminals
                .entry(bot_id.clone())
                .or_default();
            sess.record_command(&trimmed);
            sess.running = true;
            sess.cwd.clone()
        };
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let bot_name = self
            .state
            .coworker_by_id(&bot_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Bot".into());
        let (model_kind, model_id) = self.state.coworker_model_kind_and_id(&bot_id);
        let need_wake = self.state.coworker_cloud_status(&bot_id) != CloudVmPowerState::Awake;
        let bot_id_req = bot_id.clone();
        let cmd_req = trimmed.clone();
        let vault_secrets_for_wake = self.secrets.user_vault_secrets().clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    if need_wake {
                        let vm = provision_cloud_vm(
                            &gateway_url,
                            &auth,
                            &CreateCloudVmPayload {
                                bot_id: bot_id_req.clone(),
                                bot_name: Some(bot_name),
                                idle_auto_pause_secs: None,
                                model_kind,
                                model_id,
                            },
                        )?;
                        if vm.power_state != CloudVmRemotePowerState::Awake {
                            let _ = wake_cloud_vm(&gateway_url, &auth, &bot_id_req)?;
                        }
                        if !vault_secrets_for_wake.is_empty() {
                            let _ = sync_cloud_vm_vault(
                                &gateway_url,
                                &auth,
                                &bot_id_req,
                                &vault_secrets_for_wake,
                            );
                        }
                    }
                    run_cloud_vm_terminal(
                        &gateway_url,
                        &auth,
                        &bot_id_req,
                        &cmd_req,
                        Some(DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS),
                    )
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(term_res) => {
                        if let Some(vm) = term_res.vm.clone() {
                            shell.state.apply_single_cloud_vm(vm);
                        }
                        shell
                            .state
                            .cloud_vm_terminals
                            .entry(bot_id.clone())
                            .or_default()
                            .push_result(prompt_cwd, trimmed, &term_res);
                    }
                    Err(err) => {
                        let sess = shell
                            .state
                            .cloud_vm_terminals
                            .entry(bot_id.clone())
                            .or_default();
                        sess.running = false;
                        sess.entries.push(crate::state::CloudVmTerminalLogEntry {
                            prompt_cwd,
                            command: trimmed,
                            stdout: String::new(),
                            stderr: err.to_string(),
                            exit_code: 1,
                            duration_ms: 0,
                        });
                        if matches!(err, CloudVmError::Unauthorized) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_list_cloud_vm_files(
        &mut self,
        bot_id: String,
        path: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.state.group_by_id(&bot_id).is_some() {
            return;
        }
        let bot_id = self.state.vm_owner_bot_id(&bot_id);
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let target_path = path.unwrap_or_else(|| {
            self.vm_files
                .get(&bot_id)
                .map(|f| f.path.clone())
                .filter(|p| !p.trim().is_empty())
                .unwrap_or_else(|| "/workspace".to_string())
        });
        let entry = self.vm_files.entry(bot_id.clone()).or_default();
        entry.loading = true;
        entry.last_error = None;
        cx.notify();

        let bot_id_req = bot_id.clone();
        let path_req = target_path.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    list_cloud_vm_files(&gateway_url, &auth, &bot_id_req, Some(&path_req))
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(files_res) => {
                        if let Some(vm) = files_res.vm {
                            shell.state.apply_single_cloud_vm(vm);
                        }
                        let slot = shell.vm_files.entry(bot_id.clone()).or_default();
                        slot.path = if files_res.path.trim().is_empty() {
                            target_path
                        } else {
                            files_res.path
                        };
                        slot.entries = files_res.entries;
                        slot.loading = false;
                        slot.last_error = None;
                    }
                    Err(err) => {
                        let slot = shell.vm_files.entry(bot_id.clone()).or_default();
                        slot.loading = false;
                        slot.last_error = Some(err.to_string());
                        if matches!(err, CloudVmError::Unauthorized) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_coworker_runtime_mode(
        &mut self,
        coworker_id: &str,
        mode: SandboxRuntimeMode,
        cx: &mut Context<Self>,
    ) {
        let cw_name = self
            .state
            .coworker_by_id(coworker_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Bot".into());
        if mode == SandboxRuntimeMode::EignaCloud
            && coworker_uses_cybersecurity_model(&self.state, coworker_id)
        {
            self.state.cloud_upgrade_notice = None;
            self.state.status_banner = Some(CYBERSECURITY_CLOUD_BLOCKED_MSG.into());
            cx.notify();
            return;
        }
        match self.state.set_coworker_runtime_mode(coworker_id, mode) {
            Ok(()) => {
                self.persist_state();
                self.state.status_banner = Some(format!(
                    "{cw_name} runtime set to {}.",
                    mode.segmented_label()
                ));
                self.trigger_sync_devices(false, cx);
                self.trigger_push_bots_sync(cx);
            }
            Err(err) => {
                let is_cyber_block = matches!(err, QuotaError::ModelKindLocalOnly { .. });
                let needs_subscription = !is_cyber_block
                    && (matches!(err, QuotaError::CloudRequiresSubscription { .. })
                        || !self.state.cloud_quota.plan.allows_cloud());
                self.state.status_banner = Some(err.to_string());
                if mode == SandboxRuntimeMode::EignaCloud && needs_subscription {
                    self.state.open_cloud_subscribe_modal();
                }
            }
        }
        cx.notify();
    }

    /// Silently refreshes the signed-in Eigna session, cloud plan tier, and active org models on
    /// app startup so paid/unlimited tiers unlock Cloud VMs and upgraded company models migrate
    /// stale Bot/conversation pins automatically before the user sends a turn.
    pub fn trigger_sync_eigna_session_on_startup(&mut self, cx: &mut Context<Self>) {
        let cookie = self.secrets.eigna_session_cookie().map(str::to_string);
        let api_key = self.secrets.eigna_key().map(str::to_string);
        let delegation_token = self.secrets.eigna_delegation_token().map(str::to_string);
        if cookie.is_none() && api_key.is_none() {
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));

        cx.spawn(async move |this, cx| {
            let (session_res, models_res) = cx
                .background_executor()
                .spawn(async move {
                    let session_res = cookie
                        .as_deref()
                        .map(|c| fetch_eigna_session_with_plan(&gateway_url, c));
                    let models_res = if let Some(c) = cookie.as_deref() {
                        fetch_eigna_models_with_session(
                            &gateway_url,
                            c,
                            delegation_token.as_deref(),
                        )
                    } else if let Some(key) = api_key.as_deref() {
                        sync_eigna_models(&gateway_url, key).map(|m| (m, None))
                    } else {
                        Ok((Vec::new(), None))
                    };
                    (session_res, models_res)
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                let mut changed = false;
                let mut saw_expired = false;

                match session_res {
                    Some(Ok((account, maybe_plan))) => {
                        let email = account.email.clone();
                        let org = account.org_name.clone();
                        let (account_changed, plan_changed) =
                            shell.state.apply_synced_eigna_session(account, maybe_plan);
                        if plan_changed {
                            let active_plan = shell.state.cloud_quota.plan;
                            shell.state.record_event(format!(
                                "Synced {} cloud plan for {email} ({org})",
                                active_plan.display_name()
                            ));
                        }
                        changed = changed || plan_changed || account_changed;
                    }
                    Some(Err(ref err)) if is_eigna_session_expired_error(err) => {
                        saw_expired = true;
                    }
                    _ => {}
                }

                match models_res {
                    Ok((synced, new_delegation)) => {
                        shell.state.session_expired = false;
                        if let Some(tok) = new_delegation {
                            shell.secrets.set_eigna_delegation_token(Some(tok));
                            shell.persist_secrets();
                        }
                        if !synced.is_empty() {
                            let models_changed = shell.state.models != synced;
                            let migrated = shell.state.apply_synced_eigna_models(synced);
                            if migrated > 0 {
                                shell.state.record_event(format!(
                                    "Migrated {migrated} upgraded Eigna model pin{} after startup sync",
                                    if migrated == 1 { "" } else { "s" }
                                ));
                            }
                            changed = changed || models_changed || migrated > 0;
                        }
                    }
                    Err(ref err) if is_eigna_session_expired_error(err) => {
                        saw_expired = true;
                    }
                    Err(_) => {}
                }

                if saw_expired {
                    shell.expire_eigna_session(cx);
                    return;
                }

                if !shell.state.is_hq_approved() {
                    shell.secrets.clear_eigna_session();
                    shell.persist_secrets();
                    shell.persist_state();
                    cx.notify();
                    return;
                }

                if changed {
                    shell.persist_state();
                    cx.notify();
                }
                shell.trigger_pull_and_reconcile_bots_sync(false, cx);
                shell.trigger_sync_cloud_vms(cx);
            });
        })
        .detach();
    }

    /// Refreshes the signed-in Eigna workspace session and cloud plan tier after checkout on `app.eigna.ai`.
    pub fn trigger_refresh_cloud_plan(&mut self, cx: &mut Context<Self>) {
        if self.state.refreshing_cloud_plan {
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let session_cookie = self.secrets.eigna_session_cookie().map(str::to_string);
        let has_api_key = self.secrets.eigna_key().is_some();

        let Some(cookie) = session_cookie else {
            if has_api_key {
                self.trigger_sync_eigna_models(cx);
                self.trigger_sync_devices(false, cx);
                self.state.cloud_subscribe_status = Some(
                    "Workspace synced. Sign in with your Eigna account to sync plan billing."
                        .into(),
                );
            } else {
                self.state.cloud_subscribe_status = Some(
                    "Sign in with your Eigna account first, then click Refresh plan after checkout."
                        .into(),
                );
            }
            cx.notify();
            return;
        };

        self.state.refreshing_cloud_plan = true;
        self.state.cloud_subscribe_status = Some("Checking your Eigna Cloud plan…".into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { fetch_eigna_session_with_plan(&gateway_url, &cookie) })
                .await;

            this.update(cx, |shell, cx| {
                shell.state.refreshing_cloud_plan = false;
                match res {
                    Ok((account, maybe_plan)) => {
                        let email = account.email.clone();
                        let org = account.org_name.clone();
                        let _ = shell
                            .state
                            .apply_synced_eigna_session(account, maybe_plan);
                        if !shell.state.is_hq_approved() {
                            shell.secrets.clear_eigna_session();
                            shell.persist_secrets();
                            shell.persist_state();
                            cx.notify();
                            return;
                        }
                        shell.trigger_sync_eigna_models(cx);
                        shell.trigger_sync_devices(false, cx);
                        if shell.state.has_active_cloud_subscription() {
                            let plan = shell.state.cloud_quota.plan;
                            shell.persist_state();
                            shell.state.record_event(format!(
                                "Activated {} cloud plan for {email} ({org})",
                                plan.display_name()
                            ));
                            shell.state.status_banner = Some(format!(
                                "{} plan active. Isolated Cloud VMs unlocked.",
                                plan.display_name()
                            ));
                            cx.notify();
                            return;
                        }

                        shell.persist_state();
                        shell.state.cloud_subscribe_status = Some(
                            "Workspace synced. Plan is still Free Local. Finish Stripe checkout on app.eigna.ai, then click Refresh plan again.".into(),
                        );
                    }
                    Err(err) => {
                        if is_eigna_session_expired_error(&err) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.cloud_subscribe_status = Some(format!(
                            "Could not refresh plan right now ({err}). Try again after checkout."
                        ));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn assign_coworker_host_device(
        &mut self,
        coworker_id: &str,
        device_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let cw_name = self
            .state
            .coworker_by_id(coworker_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Bot".into());
        match self.state.set_coworker_host_device(coworker_id, device_id) {
            Ok(dev_label) => {
                self.persist_state();
                self.state.status_banner = Some(format!("{cw_name} assigned to {dev_label}."));
                self.trigger_sync_devices(false, cx);
            }
            Err(err) => {
                self.state.status_banner = Some(err);
            }
        }
        cx.notify();
    }

    /// Refreshes local network interfaces (Tailscale/LAN), sends `POST /v1/devices/heartbeat`,
    /// and pulls `GET /v1/devices` on a background thread. Gracefully degrades offline without
    /// blocking local usage.
    pub fn trigger_sync_devices(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.state.syncing_devices {
            return;
        }
        self.state.syncing_devices = true;
        if manual {
            self.state.status_banner = Some("Syncing workspace devices…".into());
        }
        cx.notify();

        let device_dir = default_eigna_device_dir();
        let pq_fp = self.state.pq_vault_status.full_fingerprint.clone();
        let local_id = self.state.current_device.device_id.clone();
        let hosted_bot_ids: Vec<String> = self
            .state
            .bots_hosted_on_device(&local_id)
            .into_iter()
            .map(|cw| cw.id.clone())
            .collect();
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let auth = DeviceMeshAuth {
            session_cookie: self.secrets.eigna_session_cookie().map(str::to_string),
            api_key: self.secrets.eigna_key().map(str::to_string),
        };

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let local_device =
                        detect_and_persist_local_device(&device_dir, &pq_fp, hosted_bot_ids);
                    if !auth.has_credentials() {
                        return (
                            local_device,
                            Err("Offline local mode (sign in to sync peer devices).".to_string()),
                        );
                    }
                    let transport = match ReqwestDeviceMeshTransport::new() {
                        Ok(t) => t,
                        Err(err) => return (local_device, Err(err)),
                    };
                    let hb = DeviceHeartbeatPayload::from_device(&local_device);
                    let _ = send_device_heartbeat(&gateway_url, &auth, &hb, &transport);
                    let synced =
                        fetch_workspace_devices(&gateway_url, &auth, &local_device, &transport);
                    (local_device, synced)
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.state.syncing_devices = false;
                let (local_device, synced_res) = outcome;
                shell.state.set_current_device(local_device);
                match synced_res {
                    Ok(devices) => {
                        let count = devices.len();
                        let online = devices
                            .iter()
                            .filter(|d| d.online || d.is_current_device)
                            .count();
                        shell.state.workspace_devices = devices;
                        shell.state.last_device_sync_detail = Some(format!(
                            "Synced {count} workspace devices ({online} online)."
                        ));
                        shell.persist_state();
                        if manual {
                            shell.state.status_banner = Some(format!(
                                "Synced {count} workspace devices ({online} online)."
                            ));
                        }
                        shell.trigger_sync_cloud_vms(cx);
                    }
                    Err(err) => {
                        shell.state.last_device_sync_detail = Some(format!(
                            "Local device ready · {}",
                            shell.state.current_device.effective_name()
                        ));
                        if manual {
                            shell.state.status_banner =
                                Some(format!("Local device ready (peer sync offline: {err})."));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn effective_engine_account(&self, agent_id: &str) -> Option<&EngineAccount> {
        if let Some(bound) = self.state.resolved_engine_account_for(agent_id) {
            return Some(bound);
        }
        if !self.secrets.has_eigna_auth() {
            return self.state.engine_accounts.first();
        }
        None
    }

    pub fn effective_engine_label(&self, agent_id: &str) -> String {
        self.state.display_coworker_binding_label(
            agent_id,
            self.secrets.has_eigna_auth() || self.state.eigna_account.is_some(),
        )
    }

    pub fn effective_engine_account_for_conversation(
        &self,
        conv_id: &str,
    ) -> Option<&EngineAccount> {
        let (bound_acc_id, bound_model) = self.state.effective_binding_for_conversation(conv_id);
        if let Some(acc_id) = bound_acc_id.as_deref() {
            if let Some(bound) = self.state.engine_accounts.iter().find(|a| a.id == acc_id) {
                return Some(bound);
            }
        }
        if bound_model.as_deref().is_some_and(|m| !m.trim().is_empty()) {
            return None;
        }
        if !self.secrets.has_eigna_auth() {
            return self.state.engine_accounts.first();
        }
        None
    }

    pub fn effective_engine_label_for_conversation(&self, conv_id: &str) -> String {
        self.state.display_conversation_binding_label(
            conv_id,
            self.secrets.has_eigna_auth() || self.state.eigna_account.is_some(),
        )
    }

    pub fn update_composer_placeholder(&mut self, cx: &mut Context<Self>) {
        let chat_placeholder = self
            .state
            .composer_placeholder_for_conversation(&self.state.selected_conversation_id);
        let home_placeholder = self.state.composer_placeholder_for_home();
        self.chat_composer.update(cx, |input, cx| {
            input.set_placeholder(chat_placeholder, cx);
        });
        self.home_composer.update(cx, |input, cx| {
            input.set_placeholder(home_placeholder, cx);
        });
    }

    pub fn set_media_gen_mode(&mut self, mode: MediaGenMode, cx: &mut Context<Self>) {
        self.state.media_gen_mode = mode;
        self.state.composer_media_mode_dismissed = false;
        self.state.composer_plus_menu_open = false;
        self.state.composer_notice = None;
        self.update_composer_placeholder(cx);
        cx.notify();
    }

    pub fn dismiss_media_gen_mode(&mut self, cx: &mut Context<Self>) {
        self.state.composer_media_mode_dismissed = true;
        self.state.composer_plus_menu_open = false;
        self.state.composer_notice = None;
        self.update_composer_placeholder(cx);
        cx.notify();
    }

    pub fn set_video_aspect_preset(&mut self, preset: VideoAspectPreset, cx: &mut Context<Self>) {
        self.state.video_aspect_preset = preset;
        cx.notify();
    }

    pub fn cycle_video_aspect_preset(&mut self, cx: &mut Context<Self>) {
        self.state.video_aspect_preset = self.state.video_aspect_preset.next();
        cx.notify();
    }

    pub fn set_video_duration_secs(&mut self, seconds: u32, cx: &mut Context<Self>) {
        self.state.video_duration_secs = if seconds == 5 { 5 } else { 3 };
        cx.notify();
    }

    pub fn toggle_video_duration_secs(&mut self, cx: &mut Context<Self>) {
        self.state.video_duration_secs = if self.state.video_duration_secs == 5 {
            3
        } else {
            5
        };
        cx.notify();
    }

    pub fn toggle_performer_consent_action(&mut self, cx: &mut Context<Self>) {
        self.state.performer_consent_confirmed = !self.state.performer_consent_confirmed;
        if self.state.performer_consent_confirmed {
            self.state.composer_notice = None;
        }
        cx.notify();
    }

    pub fn toggle_keep_source_audio_action(&mut self, cx: &mut Context<Self>) {
        self.state.keep_source_audio = !self.state.keep_source_audio;
        cx.notify();
    }

    pub fn clear_ref_video_action(&mut self, cx: &mut Context<Self>) {
        self.state.clear_reference_video();
        self.state.composer_notice = None;
        cx.notify();
    }

    pub fn toggle_live_duplex_action(&mut self, cx: &mut Context<Self>) {
        let bot_id = self.state.selected_coworker_id.clone();
        let voice_name = self.state.coworker_voice_display_name(&bot_id);

        if !self.state.duplex_voice_active {
            let auth = self.cloud_gateway_auth();
            if !auth.has_credentials() {
                self.state.status_banner = Some("Sign in to use Duplex Voice.".into());
                cx.notify();
                return;
            }
            self.state.voice_dictation_active = false;
            self.voice_recorder.cancel();
            self.bot_voice_player.stop();
            self.state.speaking_message_id = None;
            self.state.duplex_voice_active = true;
            match self.voice_recorder.start() {
                Ok(()) => {
                    self.state.live_duplex_active = true;
                    self.state.status_banner = Some(format!(
                        "Duplex Voice listening ({voice_name})… click again to send."
                    ));
                }
                Err(err) => {
                    self.state.live_duplex_active = false;
                    self.state.status_banner = Some(format!(
                        "Duplex Voice active · {voice_name} ({err}). You can still type."
                    ));
                }
            }
            cx.notify();
            return;
        }

        if self.voice_recorder.is_recording() {
            self.state.live_duplex_active = false;
            let wav_bytes = match self.voice_recorder.stop() {
                Ok(bytes) => bytes,
                Err(err) => {
                    self.state.status_banner = Some(err);
                    cx.notify();
                    return;
                }
            };
            let auth = self.cloud_gateway_auth();
            if !auth.has_credentials() {
                self.state.status_banner = Some("Sign in to use Duplex Voice.".into());
                cx.notify();
                return;
            }
            let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
            self.state.status_banner = Some("Transcribing Duplex Voice…".into());
            cx.notify();

            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        crate::bot_voice::transcribe_voice_wav(&gateway_url, &auth, &wav_bytes)
                    })
                    .await;
                let _ = this.update(cx, |shell, cx| match res {
                    Ok(transcript) => {
                        if shell.state.route == Route::Home {
                            shell.submit_from_home(transcript, cx);
                        } else {
                            shell.send_chat_message(transcript, cx);
                        }
                    }
                    Err(err) => {
                        if is_eigna_session_expired_error(&err) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.status_banner = Some(err);
                        cx.notify();
                    }
                });
            })
            .detach();
            return;
        }

        // Duplex Voice is active and idle: start listening for the next spoken turn.
        // If no microphone is available, turn Duplex Voice off cleanly.
        self.bot_voice_player.stop();
        self.state.speaking_message_id = None;
        match self.voice_recorder.start() {
            Ok(()) => {
                self.state.live_duplex_active = true;
                self.state.status_banner = Some(format!(
                    "Duplex Voice listening ({voice_name})… click again to send."
                ));
                cx.notify();
            }
            Err(_) => {
                self.stop_duplex_voice_mode(cx);
            }
        }
    }

    pub fn stop_duplex_voice_mode(&mut self, cx: &mut Context<Self>) {
        self.state.duplex_voice_active = false;
        self.state.live_duplex_active = false;
        self.state.duplex_voice_muted = false;
        self.voice_recorder.cancel();
        self.bot_voice_player.stop();
        self.state.clear_voice_playback_state();
        self.state.status_banner = Some("Duplex Voice stopped.".into());
        cx.notify();
    }

    pub fn stop_bot_voice_playback(&mut self, cx: &mut Context<Self>) {
        self.voice_play_run_id = self.voice_play_run_id.wrapping_add(1);
        self.bot_voice_player.stop();
        self.state.clear_voice_playback_state();
        cx.notify();
    }

    pub fn trigger_refresh_bot_voices(&mut self, cx: &mut Context<Self>) {
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.voices_loading = true;
        self.state.voices_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { crate::bot_voice::fetch_bot_voices(&gateway_url, &auth) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.voices_loading = false;
                match res {
                    Ok(voices) => {
                        shell.state.available_voices = voices;
                        shell.state.voices_error = None;
                    }
                    Err(err) => {
                        if is_eigna_session_expired_error(&err) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.voices_error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_preview_voice(&mut self, voice_id: String, cx: &mut Context<Self>) {
        self.voice_play_run_id = self.voice_play_run_id.wrapping_add(1);
        let run_id = self.voice_play_run_id;
        self.bot_voice_player.stop();
        self.state.voices_error = None;
        let label =
            crate::bot_voice::voice_display_name(Some(&voice_id), &self.state.available_voices);

        // Instant 0 ms local disk cache replay when previously synthesized on this device.
        if let Some(cached_wav) = crate::bot_voice::load_cached_voice_preview(&voice_id) {
            if let Err(err) = self.bot_voice_player.play_wav_bytes(&cached_wav) {
                self.state.clear_voice_playback_state();
                self.state.voices_error = Some(err);
            } else {
                self.state.start_voice_preview_playing(voice_id);
                self.state.status_banner = Some(format!("Playing voice preview: {label}."));
                self.schedule_voice_playback_watch(run_id, cx);
            }
            cx.notify();
            return;
        }

        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.clear_voice_playback_state();
            self.state.status_banner = Some("Sign in to preview Bot voices.".into());
            cx.notify();
            return;
        }
        self.state.start_voice_preview_loading(voice_id.clone());
        self.state.status_banner = Some(format!("Synthesizing voice preview: {label}…"));
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        cx.notify();

        let voice_id_for_state = voice_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let speech = crate::bot_voice::synthesize_bot_speech(
                        &gateway_url,
                        &auth,
                        crate::bot_voice::DEFAULT_VOICE_PREVIEW_LINE,
                        Some(&voice_id),
                        None,
                        None,
                    )?;
                    let wav_bytes = crate::bot_voice::decode_audio_b64(&speech.audio_b64)?;
                    let _ = crate::bot_voice::save_cached_voice_preview(&voice_id, &wav_bytes);
                    Ok::<(crate::bot_voice::BotSpeechResponse, Vec<u8>), String>((
                        speech, wav_bytes,
                    ))
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.voice_play_run_id != run_id {
                    return;
                }
                match res {
                    Ok((speech, wav_bytes)) => {
                        if let Err(err) = shell.bot_voice_player.play_wav_bytes(&wav_bytes) {
                            shell.state.clear_voice_playback_state();
                            shell.state.voices_error = Some(err);
                        } else {
                            let spoken_label = crate::bot_voice::voice_display_name(
                                Some(&speech.voice_id),
                                &shell.state.available_voices,
                            );
                            shell
                                .state
                                .start_voice_preview_playing(voice_id_for_state.clone());
                            shell.state.status_banner =
                                Some(format!("Playing voice preview: {spoken_label}."));
                            shell.schedule_voice_playback_watch(run_id, cx);
                        }
                    }
                    Err(err) => {
                        shell.state.clear_voice_playback_state();
                        if is_eigna_session_expired_error(&err) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.voices_error = Some(err.clone());
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_speak_assistant_message(
        &mut self,
        msg_id: String,
        bot_id: String,
        text: String,
        cx: &mut Context<Self>,
    ) {
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.status_banner = Some("Sign in to play Bot voice replies.".into());
            cx.notify();
            return;
        }
        let voice_id = self.state.coworker_voice_id(&bot_id).to_string();
        let voice_label = self.state.coworker_voice_display_name(&bot_id);
        self.voice_play_run_id = self.voice_play_run_id.wrapping_add(1);
        let run_id = self.voice_play_run_id;
        self.bot_voice_player.stop();
        self.state.start_message_voice_loading(msg_id.clone());
        self.state.status_banner = Some(format!("Synthesizing reply in {voice_label}'s voice…"));
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        cx.notify();

        let msg_id_play = msg_id;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    crate::bot_voice::synthesize_bot_speech(
                        &gateway_url,
                        &auth,
                        &text,
                        Some(&voice_id),
                        None,
                        None,
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.voice_play_run_id != run_id {
                    return;
                }
                match res {
                    Ok(speech) => {
                        if let Err(err) = shell.bot_voice_player.play_b64_wav(&speech.audio_b64) {
                            shell.state.clear_voice_playback_state();
                            shell.state.status_banner = Some(err);
                        } else {
                            shell.state.start_message_voice_playing(msg_id_play.clone());
                            shell.state.status_banner =
                                Some(format!("Speaking reply as {voice_label}."));
                            shell.schedule_voice_playback_watch(run_id, cx);
                        }
                    }
                    Err(err) => {
                        shell.state.clear_voice_playback_state();
                        if is_eigna_session_expired_error(&err) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn schedule_voice_playback_watch(&self, run_id: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(250))
                .await;
            let keep = this
                .update(cx, |shell, cx| {
                    if shell.voice_play_run_id != run_id {
                        return false;
                    }
                    if !shell.bot_voice_player.is_playing() {
                        shell.state.clear_voice_playback_state();
                        cx.notify();
                        return false;
                    }
                    true
                })
                .unwrap_or(false);
            if !keep {
                break;
            }
        })
        .detach();
    }

    pub fn trigger_record_voice_sample(&mut self, cx: &mut Context<Self>) {
        self.state.voice_clone_recording = true;
        self.state.voices_error = None;
        self.state.voice_clone_notice = None;
        self.state.status_banner = Some("Recording 8-second microphone sample…".into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { crate::bot_voice::record_mic_wav_clip(8) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.voice_clone_recording = false;
                match res {
                    Ok((fname, bytes)) => {
                        let kb = (bytes.len() / 1024).max(1);
                        shell.state.voice_clone_sample_name = Some(fname.clone());
                        shell.state.voice_clone_sample_bytes = Some(bytes);
                        shell.state.voice_clone_notice = Some(format!(
                            "Recorded {fname} ({kb} KB). Enter a voice name and click Clone voice."
                        ));
                        shell.state.status_banner = Some("Voice clip recorded.".into());
                    }
                    Err(err) => {
                        shell.state.voices_error = Some(err.clone());
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_pick_voice_sample_file(&mut self, cx: &mut Context<Self>) {
        self.state.voices_error = None;
        self.state.voice_clone_notice = None;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let Some(path) = crate::bot_voice::pick_audio_file_native()? else {
                        return Ok(None);
                    };
                    crate::bot_voice::load_voice_sample_from_path(&path).map(Some)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(Some((fname, bytes))) => {
                        let kb = (bytes.len() / 1024).max(1);
                        shell.state.voice_clone_sample_name = Some(fname.clone());
                        shell.state.voice_clone_sample_bytes = Some(bytes);
                        shell.state.voice_clone_notice = Some(format!(
                            "Loaded {fname} ({kb} KB). Click Clone voice to register it."
                        ));
                    }
                    Ok(None) => {}
                    Err(err) => {
                        shell.state.voices_error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_clone_owner_voice(&mut self, cx: &mut Context<Self>) {
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.voices_error = Some("Sign in with your Eigna account first.".into());
            cx.notify();
            return;
        }
        let name = self
            .voice_clone_name_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        if name.is_empty() {
            self.state.voices_error = Some("Enter a voice name (for example Alex).".into());
            cx.notify();
            return;
        }
        let Some(sample_bytes) = self.state.voice_clone_sample_bytes.clone() else {
            self.state.voices_error =
                Some("Record a microphone clip or upload an audio file first.".into());
            cx.notify();
            return;
        };
        let ref_text = {
            let t = self
                .voice_clone_ref_text_input
                .read(cx)
                .text()
                .trim()
                .to_string();
            (!t.is_empty()).then_some(t)
        };
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.voice_cloning = true;
        self.state.voices_error = None;
        self.state.voice_clone_notice = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    crate::bot_voice::clone_owner_voice(
                        &gateway_url,
                        &auth,
                        &name,
                        &sample_bytes,
                        ref_text.as_deref(),
                        None,
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.voice_cloning = false;
                match res {
                    Ok(profile) => {
                        let cloned_name = profile.name.clone();
                        shell.state.upsert_voice_profile(profile);
                        shell.state.voice_clone_sample_name = None;
                        shell.state.voice_clone_sample_bytes = None;
                        shell
                            .voice_clone_name_input
                            .update(cx, |i, cx| i.clear(cx));
                        shell
                            .voice_clone_ref_text_input
                            .update(cx, |i, cx| i.clear(cx));
                        shell.state.voice_clone_notice = Some(format!(
                            "Cloned voice \"{cloned_name}\" is now available to every Bot in your workspace."
                        ));
                        shell.state.status_banner =
                            Some(format!("Cloned voice \"{cloned_name}\" ready."));
                    }
                    Err(err) => {
                        if is_eigna_session_expired_error(&err) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.voices_error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_new_bot_for_model(
        &mut self,
        model_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((suggested_name, suggested_role)) = self.state.open_forge_for_model(&model_id) {
            self.forge_name_input
                .update(cx, |i, cx| i.set_text(suggested_name, cx));
            self.forge_role_input
                .update(cx, |i, cx| i.set_text(suggested_role, cx));
            self.forge_instructions_input
                .update(cx, |i, cx| i.clear(cx));
            let name_input = self.forge_name_input.clone();
            name_input.read(cx).focus(window);
            cx.notify();
        }
    }

    pub fn trigger_open_zed_in_cloud_vm(&mut self, bot_id: String, cx: &mut Context<Self>) {
        if self.state.group_by_id(&bot_id).is_some() {
            return;
        }
        let bot_id = self.state.vm_owner_bot_id(&bot_id);
        if coworker_uses_cybersecurity_model(&self.state, &bot_id) {
            self.state.status_banner = Some(CYBERSECURITY_CLOUD_BLOCKED_MSG.into());
            cx.notify();
            return;
        }
        if !self.state.cloud_quota.plan.allows_cloud() {
            self.state.open_cloud_subscribe_modal();
            cx.notify();
            return;
        }
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.status_banner =
                Some("Sign in with your Eigna account to open Zed in this Cloud microVM.".into());
            cx.notify();
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let bot_id_req = bot_id.clone();
        self.state.status_banner = Some("Opening Zed editor inside Cloud VM…".into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    run_cloud_vm_terminal(
                        &gateway_url,
                        &auth,
                        &bot_id_req,
                        "eigna-vm-ctl zed",
                        Some(DEFAULT_CLOUD_VM_EXEC_TIMEOUT_SECS),
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(term_res) => {
                        if let Some(vm) = term_res.vm {
                            shell.state.apply_single_cloud_vm(vm);
                        }
                        shell.state.status_banner =
                            Some("Launched Zed inside Cloud microVM.".into());
                        shell.trigger_fetch_cloud_vm_screen(bot_id.clone(), false, cx);
                    }
                    Err(err) => {
                        let err_str = err.to_string();
                        if is_eigna_session_expired_error(&err_str) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.status_banner = Some(format!("Open Zed failed: {err_str}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_bot_skills_folder(&mut self, bot_id: String, cx: &mut Context<Self>) {
        match crate::bot_skills::ensure_bot_capability_dirs_for_bot(&bot_id) {
            Ok(dirs) => {
                let target = dirs.workspace_dir.to_string_lossy().to_string();
                let _ = crate::permissions::open_target(&target);
                self.state.status_banner = Some(format!("Opened Bot workspace folder ({target})."));
            }
            Err(err) => {
                self.state.status_banner = Some(err);
            }
        }
        cx.notify();
    }

    pub fn save_inline_bot_capability(&mut self, bot_id: String, cx: &mut Context<Self>) {
        let raw_name = self.bot_skill_name_input.read(cx).text().to_string();
        let raw_body = self.bot_skill_body_input.read(cx).text().to_string();
        let is_cmd = self.state.bot_skill_creator_is_command;
        let ws = match crate::bot_skills::ensure_bot_capability_dirs_for_bot(&bot_id) {
            Ok(dirs) => dirs.workspace_dir,
            Err(err) => {
                self.state.bot_skill_creator_error = Some(err);
                cx.notify();
                return;
            }
        };
        let created = if is_cmd {
            crate::bot_skills::create_bot_command(&ws, &raw_name, "", &raw_body)
        } else {
            crate::bot_skills::create_bot_skill(&ws, &raw_name, "", &raw_body)
        };
        match created {
            Ok(path) => {
                self.bot_skill_name_input.update(cx, |i, cx| i.clear(cx));
                self.bot_skill_body_input.update(cx, |i, cx| i.clear(cx));
                self.state.bot_skill_creator_open = false;
                self.state.bot_skill_creator_error = None;
                self.state.bot_skills_revision = self.state.bot_skills_revision.wrapping_add(1);
                let kind_word = if is_cmd { "command" } else { "skill" };
                self.state.status_banner =
                    Some(format!("Saved Bot {kind_word} at {}.", path.display()));
            }
            Err(err) => {
                self.state.bot_skill_creator_error = Some(err);
            }
        }
        cx.notify();
    }

    fn try_apply_slash_palette_selection(
        &mut self,
        submitted: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let trimmed = submitted.trim_start();
        if !trimmed.starts_with('/') || trimmed.contains(' ') || trimmed.contains('\n') {
            return false;
        }
        let cw_id = self.state.selected_coworker_id.clone();
        let inherit_host = self
            .state
            .coworker_by_id(&cw_id)
            .map(|c| c.inherit_host_skills)
            .unwrap_or(true);
        let bound_harness_kind = self
            .state
            .coworker_engine_bindings
            .iter()
            .find(|b| b.agent_id == cw_id)
            .and_then(|b| b.engine_account_id.as_deref())
            .and_then(|aid| self.state.engine_accounts.iter().find(|a| a.id == aid))
            .map(|acc| acc.kind);
        let Ok(dirs) = crate::bot_skills::ensure_bot_capability_dirs_for_bot(&cw_id) else {
            return false;
        };
        let snap = crate::bot_skills::discover_bot_capabilities(
            &dirs.workspace_dir,
            bound_harness_kind,
            inherit_host,
        );
        let matches = crate::bot_skills::filter_slash_capabilities(&snap, trimmed, 7);
        if matches.is_empty() {
            return false;
        }
        let idx = self
            .state
            .slash_palette_selected_idx
            .min(matches.len().saturating_sub(1));
        let chosen = &matches[idx];
        // If user already typed the exact slash command, let Enter send it directly.
        if trimmed.eq_ignore_ascii_case(&chosen.slash_trigger) {
            return false;
        }
        let insert_text = format!("{} ", chosen.slash_trigger);
        self.chat_composer
            .update(cx, |input, cx| input.set_text(insert_text, cx));
        self.state.slash_palette_selected_idx = 0;
        cx.notify();
        true
    }

    pub fn toggle_dictation_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.state.voice_dictation_active {
            let auth = self.cloud_gateway_auth();
            if !auth.has_credentials() {
                self.state.status_banner = Some("Sign in to use voice dictation.".into());
                cx.notify();
                return;
            }
            self.state.live_duplex_active = false;
            self.voice_recorder.cancel();
            self.bot_voice_player.stop();
            match self.voice_recorder.start() {
                Ok(()) => {
                    self.state.voice_dictation_active = true;
                    self.state.status_banner =
                        Some("Listening… click mic again to transcribe.".into());
                }
                Err(err) => {
                    self.state.voice_dictation_active = false;
                    self.state.status_banner = Some(err);
                }
            }
            cx.notify();
            return;
        }

        self.state.voice_dictation_active = false;
        let is_home = self.state.route == Route::Home;
        let active_composer = if is_home {
            self.home_composer.clone()
        } else {
            self.chat_composer.clone()
        };
        active_composer.read(cx).focus(window);

        let wav_bytes = match self.voice_recorder.stop() {
            Ok(bytes) => bytes,
            Err(err) => {
                self.state.status_banner = Some(err);
                cx.notify();
                return;
            }
        };
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.status_banner = Some("Sign in to use voice dictation.".into());
            cx.notify();
            return;
        }
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.status_banner = Some("Transcribing voice…".into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    crate::bot_voice::transcribe_voice_wav(&gateway_url, &auth, &wav_bytes)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(transcript) => {
                        let composer = if is_home && shell.state.route == Route::Home {
                            shell.home_composer.clone()
                        } else {
                            shell.chat_composer.clone()
                        };
                        composer.update(cx, |input, cx| {
                            let existing = input.text().trim_end().to_string();
                            let merged = if existing.is_empty() {
                                transcript.clone()
                            } else {
                                format!("{existing} {transcript}")
                            };
                            input.set_text(merged, cx);
                        });
                        shell.state.status_banner = Some("Transcribed voice into composer.".into());
                    }
                    Err(err) => {
                        if is_eigna_session_expired_error(&err) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens the ephemeral Orchestrator creation session when the user clicks `+ -> New Bot`
    /// or `Create Bot`. Orchestrator remains visible in the sidebar only while this session is
    /// active and disappears again as soon as a Bot is created or the user switches to another Bot.
    pub fn start_ephemeral_orchestrator_creation(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.sidebar_create_menu_open = false;
        self.state.orchestrator_session_active = true;
        self.open_bot_workspace(crate::state::ORCHESTRATOR_BOT_ID, cx);
        let conv_id = self.state.selected_conversation_id.clone();
        let prompt_line = "What Bot would you like to create? Tell me its name, role, or what you want it to do (or ask me to connect a plugin like GitHub, Gmail, or Google Calendar). You can also click **Manual Forge** above to configure it directly.";
        let already_prompted = self
            .state
            .messages_for(&conv_id)
            .last()
            .is_some_and(|m| m.role == "assistant" && m.content == prompt_line);
        if !already_prompted {
            let next_num = self.state.messages_for(&conv_id).len() + 1;
            self.state.push_message(
                &conv_id,
                ChatMessage {
                    id: format!("m-{next_num}"),
                    role: "assistant".into(),
                    content: prompt_line.into(),
                    timestamp: "Just now".into(),
                    engine_label: Some(ORCHESTRATOR_BOT_NAME.into()),
                    routing_receipt: None,
                    reasoning_content: None,
                    handoffs: Vec::new(),
                    sender_bot_id: Some(crate::state::ORCHESTRATOR_BOT_ID.into()),
                    generated_media: None,
                    attached_image_paths: Vec::new(),
                    reply_to: None,
                },
            );
        }
        self.arm_chat_scroll_to_bottom();
        let composer = self.chat_composer.clone();
        composer.read(cx).focus(window);
        cx.notify();
    }

    pub fn arm_chat_scroll_to_bottom(&mut self) {
        self.chat_auto_scroll.arm();
    }

    fn sync_chat_auto_scroll_before_render(&mut self) {
        if !matches!(self.state.route, Route::Chat | Route::Routines) {
            self.chat_auto_scroll.note_left_chat_route();
            return;
        }
        let active_conv = self
            .state
            .conversations
            .iter()
            .find(|c| c.id == self.state.selected_conversation_id)
            .or_else(|| self.state.conversations.first());
        let conv_id = active_conv.map(|c| c.id.as_str()).or_else(|| {
            let s = self.state.selected_conversation_id.as_str();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        });
        let messages = self.state.active_messages();
        let last_msg_len = messages
            .last()
            .map(|m| m.content.len() + m.reasoning_content.as_deref().map_or(0, str::len))
            .unwrap_or(0);
        let offset_y = f32::from(self.chat_scroll_handle.offset().y);
        let max_offset_y = f32::from(self.chat_scroll_handle.max_offset().height);
        let is_near_bottom = chat::is_chat_offset_near_bottom(offset_y, max_offset_y);
        if self.chat_auto_scroll.should_scroll_to_bottom_on_render(
            conv_id,
            messages.len(),
            last_msg_len,
            is_near_bottom,
        ) {
            self.chat_scroll_handle.scroll_to_bottom();
        }
    }

    pub fn open_bot_workspace(&mut self, bot_id: &str, cx: &mut Context<Self>) {
        self.state.open_bot_workspace(bot_id);
        self.arm_chat_scroll_to_bottom();
        self.state.engine_picker_open = false;
        self.state.composer_plus_menu_open = false;
        self.state.sidebar_create_menu_open = false;
        self.state.user_menu_open = false;
        self.update_composer_placeholder(cx);
        self.persist_state();
        cx.notify();
    }

    pub fn open_bot_group(&mut self, group_id: &str, cx: &mut Context<Self>) {
        if self.state.open_bot_group(group_id).is_some() {
            self.arm_chat_scroll_to_bottom();
            self.state.engine_picker_open = false;
            self.state.composer_plus_menu_open = false;
            self.state.sidebar_create_menu_open = false;
            self.state.user_menu_open = false;
            self.update_composer_placeholder(cx);
            self.persist_state();
            cx.notify();
        }
    }

    pub fn start_new_group_conversation(
        &mut self,
        group_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.create_group_conversation(group_id).is_some() {
            self.arm_chat_scroll_to_bottom();
            self.state.engine_picker_open = false;
            self.state.composer_plus_menu_open = false;
            self.state.clear_attachment();
            self.state.clear_reference_video();
            self.chat_composer.update(cx, |input, cx| input.clear(cx));
            self.update_composer_placeholder(cx);
            let composer = self.chat_composer.clone();
            composer.read(cx).focus(window);
            self.persist_state();
            cx.notify();
        }
    }

    pub fn open_create_group_modal(
        &mut self,
        preselect_bot_id: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.open_create_group_modal(preselect_bot_id);
        self.create_group_name_input
            .update(cx, |input, cx| input.clear(cx));
        let name_input = self.create_group_name_input.clone();
        name_input.read(cx).focus(window);
        cx.notify();
    }

    pub fn submit_create_group_modal(&mut self, cx: &mut Context<Self>) {
        let name = self.create_group_name_input.read(cx).text().to_string();
        let members = self.state.create_group_selected_bot_ids.clone();
        match self.state.create_bot_group(name, members) {
            Ok(group) => {
                self.state.create_group_modal_open = false;
                self.state.create_group_error = None;
                self.state.create_group_selected_bot_ids.clear();
                self.create_group_name_input
                    .update(cx, |input, cx| input.clear(cx));
                self.state.open_bot_group(&group.id);
                self.arm_chat_scroll_to_bottom();
                self.update_composer_placeholder(cx);
                self.persist_state();
                self.trigger_push_bots_sync(cx);
                cx.notify();
            }
            Err(err) => {
                self.state.create_group_error = Some(err);
                cx.notify();
            }
        }
    }

    pub fn insert_group_mention(
        &mut self,
        mention: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self.chat_composer.read(cx).text().to_string();
        let next = if current.trim().is_empty() {
            mention.to_string()
        } else if current.contains(mention.trim()) {
            current
        } else {
            format!("{mention}{current}")
        };
        self.chat_composer
            .update(cx, |input, cx| input.set_text(next.clone(), cx));
        self.state.composer_draft = next;
        let composer = self.chat_composer.clone();
        composer.read(cx).focus(window);
        cx.notify();
    }

    pub fn start_new_conversation(
        &mut self,
        coworker_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cw_id = coworker_id.unwrap_or_else(|| self.state.selected_coworker_id.clone());
        self.state.create_conversation(&cw_id, None);
        self.state.route = Route::Chat;
        self.arm_chat_scroll_to_bottom();
        self.state.engine_picker_open = false;
        self.state.composer_plus_menu_open = false;
        self.state.clear_attachment();
        self.state.clear_reference_video();
        self.chat_composer.update(cx, |input, cx| input.clear(cx));
        self.update_composer_placeholder(cx);
        let composer = self.chat_composer.clone();
        composer.read(cx).focus(window);
        self.persist_state();
        cx.notify();
    }

    pub fn submit_from_home(&mut self, raw_text: String, cx: &mut Context<Self>) {
        let trimmed = raw_text.trim().to_string();
        let active_caps = self
            .state
            .active_capabilities_for_coworker(&self.state.selected_coworker_id);
        let active_media_mode = self.state.effective_media_mode(&active_caps);
        let is_video_edit = active_media_mode.is_some_and(MediaGenMode::is_video_edit);
        if is_video_edit {
            if let Err(err) = self.state.validate_video_edit_submission(&active_caps) {
                self.state.composer_notice = Some(err);
                cx.notify();
                return;
            }
        } else if trimmed.is_empty() && !self.state.has_composer_attachment() {
            return;
        }
        let cw_id = self.state.selected_coworker_id.clone();
        self.state.create_conversation(&cw_id, None);
        self.state.route = Route::Chat;
        self.home_composer.update(cx, |input, cx| input.clear(cx));
        self.update_composer_placeholder(cx);
        self.send_chat_message(trimmed, cx);
    }

    pub fn send_chat_message(&mut self, raw_text: String, cx: &mut Context<Self>) {
        let raw_prompt = raw_text.trim().to_string();
        let conv_id = self.state.selected_conversation_id.clone();
        let pre_caps = self.state.active_capabilities_for_conversation(&conv_id);
        let pre_media_mode = self.state.effective_media_mode(&pre_caps);
        let is_video_edit = pre_media_mode.is_some_and(MediaGenMode::is_video_edit);
        if is_video_edit {
            if let Err(err) = self.state.validate_video_edit_submission(&pre_caps) {
                self.state.composer_notice = Some(err);
                cx.notify();
                return;
            }
        }

        let staged_attachments = std::mem::take(&mut self.state.staged_attachments);
        let attached_meta = self.state.attached_file_meta.take();
        let staged_ref_image_path = self.state.ref_image_path.take();
        let staged_ref_image_name = self.state.ref_image_name.take();
        let staged_ref_image_b64 = self.state.ref_image_b64.take();
        let effective_ref_image_b64 = staged_ref_image_b64
            .or_else(|| {
                staged_attachments
                    .iter()
                    .rev()
                    .find_map(|a| a.reference_image_b64.clone())
            })
            .or_else(|| {
                attached_meta
                    .as_ref()
                    .and_then(|m| m.reference_image_b64.clone())
            });
        let mut attached_image_paths = Vec::new();
        for att in &staged_attachments {
            if att.asset_kind == crate::clipboard_media::ClipboardAssetKind::Image {
                if let Some(ref p) = att.path {
                    if !p.trim().is_empty() && !attached_image_paths.contains(p) {
                        attached_image_paths.push(p.clone());
                    }
                }
            }
        }
        if let Some(p) = staged_ref_image_path
            .as_ref()
            .map(|pb| pb.to_string_lossy().to_string())
            .or_else(|| {
                attached_meta
                    .as_ref()
                    .filter(|m| m.is_image)
                    .and_then(|m| m.path.clone())
            })
        {
            if !p.trim().is_empty() && !attached_image_paths.contains(&p) {
                attached_image_paths.push(p);
            }
        }
        let ref_video_name = if is_video_edit {
            self.state.ref_video_name.take()
        } else {
            None
        };
        let ref_video_b64 = if is_video_edit {
            self.state.ref_video_b64.take()
        } else {
            None
        };
        if is_video_edit {
            self.state.ref_video_path = None;
        }
        let consent_confirmed = if is_video_edit {
            let confirmed = self.state.performer_consent_confirmed;
            self.state.performer_consent_confirmed = false;
            confirmed
        } else {
            false
        };
        let keep_audio = self.state.keep_source_audio;

        let attached_is_image =
            attached_meta.as_ref().is_some_and(|m| m.is_image) || !attached_image_paths.is_empty();
        let mut combined = raw_prompt.clone();
        let mut bubble_content = raw_prompt.clone();
        let legacy_attached_file = self.state.attached_file.take();
        if !staged_attachments.is_empty() {
            let mut non_image_blocks = Vec::new();
            let mut image_notes = Vec::new();
            for att in &staged_attachments {
                if att.asset_kind == crate::clipboard_media::ClipboardAssetKind::Image {
                    let note = att
                        .path
                        .as_deref()
                        .map(|p| format!("[Attached image: {} ({p})]", att.filename))
                        .unwrap_or_else(|| format!("[Attached image: {}]", att.filename));
                    image_notes.push(note);
                } else {
                    non_image_blocks.push(format!(
                        "[Attached file: {}]\n{}",
                        att.filename, att.snippet
                    ));
                }
            }
            for note in &image_notes {
                if combined.is_empty() {
                    combined = note.clone();
                } else {
                    combined = format!("{combined}\n\n{note}");
                }
            }
            for block in &non_image_blocks {
                if combined.is_empty() {
                    combined = block.clone();
                } else {
                    combined = format!("{combined}\n\n{block}");
                }
                if bubble_content.is_empty() {
                    bubble_content = block.clone();
                } else {
                    bubble_content = format!("{bubble_content}\n\n{block}");
                }
            }
            if bubble_content.is_empty() && !attached_image_paths.is_empty() {
                let first_img_name = staged_attachments
                    .iter()
                    .find(|a| a.asset_kind == crate::clipboard_media::ClipboardAssetKind::Image)
                    .map(|a| a.filename.as_str())
                    .unwrap_or("pasted.png");
                bubble_content = if pre_media_mode.is_some() {
                    "Reference image".to_string()
                } else {
                    crate::clipboard_media::composer_image_display_label(first_img_name)
                };
            }
        } else if let Some((filename, snippet)) = legacy_attached_file {
            if attached_is_image {
                let path_note = attached_image_paths
                    .first()
                    .map(|p| format!("[Attached image: {filename} ({p})]"))
                    .unwrap_or_else(|| format!("[Attached image: {filename}]"));
                if combined.is_empty() {
                    combined = path_note;
                } else {
                    combined = format!("{combined}\n\n{path_note}");
                }
                if bubble_content.is_empty() {
                    bubble_content = if pre_media_mode.is_some() {
                        "Reference image".to_string()
                    } else {
                        crate::clipboard_media::composer_image_display_label(&filename)
                    };
                }
            } else {
                let attachment_block = format!("[Attached file: {filename}]\n{snippet}");
                if combined.is_empty() {
                    combined = attachment_block.clone();
                } else {
                    combined = format!("{combined}\n\n{attachment_block}");
                }
                bubble_content = combined.clone();
            }
        } else if !attached_image_paths.is_empty() {
            let img_label = staged_ref_image_name
                .as_deref()
                .map(crate::clipboard_media::composer_image_display_label)
                .unwrap_or_else(|| "Reference image".to_string());
            if combined.is_empty() {
                combined = format!("[Attached image: {img_label}]");
            }
            if bubble_content.is_empty() {
                bubble_content = img_label;
            }
        }
        if let Some(ref vname) = ref_video_name {
            let mode_prefix = match pre_media_mode {
                Some(MediaGenMode::Motion) => "Motion transfer",
                Some(MediaGenMode::Swap) => "Character swap",
                _ => "Video",
            };
            let video_tag = format!("[Ref video: {vname}]");
            if combined.is_empty() {
                combined = format!("{mode_prefix} · {video_tag}");
            } else {
                combined = format!("{combined}\n\n{video_tag}");
            }
            if bubble_content.is_empty() {
                bubble_content = format!("{mode_prefix} · {video_tag}");
            } else {
                bubble_content = format!("{bubble_content}\n\n{video_tag}");
            }
        }
        if combined.is_empty() && bubble_content.is_empty() {
            return;
        }
        self.state.composer_notice = None;
        self.arm_chat_scroll_to_bottom();

        // Cancel any previous in-flight run before starting a new one.
        if let Some(prev_cancel) = self.active_run_cancel.take() {
            prev_cancel.store(true, Ordering::Relaxed);
        }
        self.active_run_id = self.active_run_id.wrapping_add(1);
        self.state.clear_media_gen_progress();
        let active_group_ctx = self.state.active_group_id.clone().or_else(|| {
            self.state
                .conversation_by_id(&conv_id)
                .and_then(|c| c.group_id.clone())
        });
        let cw_id = if let Some(ref gid) = active_group_ctx {
            let target = self
                .state
                .resolve_group_turn_target(gid, &combined)
                .unwrap_or_else(|| self.state.selected_coworker_id.clone());
            self.state.selected_coworker_id = target.clone();
            if let Some(conv) = self
                .state
                .conversations
                .iter_mut()
                .find(|c| c.id == conv_id)
            {
                conv.coworker_id = target.clone();
            }
            target
        } else {
            self.state.selected_coworker_id.clone()
        };

        let active_reply = self.state.pending_reply.take();
        let dispatched_prompt =
            crate::api::format_prompt_with_reply(&combined, active_reply.as_ref());

        if chat::append_user_message_with_reply(
            &mut self.state,
            &bubble_content,
            attached_image_paths,
            active_reply.clone(),
        )
        .is_none()
        {
            return;
        }
        // Conversational Bot-Spawns-Bot (strictly orchestrator-only!) and autonomous Group creation (ANY Bot).
        let mut handled_spawn_proposal = false;
        let proposal_id = format!("sp-{}-{}", conv_id, self.state.spawn_proposals.len() + 1);
        match build_bot_spawn_proposal_for_caller(
            &cw_id,
            &self.state.coworkers,
            &conv_id,
            &combined,
            &self.state.models,
            &self.state.engine_accounts,
            &self.state.detected_local_engines,
            proposal_id,
        ) {
            Ok(Some(proposal)) => {
                let reply_text =
                    crate::bot_spawner::format_spawn_proposal_reply(&proposal, &combined);
                let next_num = self.state.messages_for(&conv_id).len() + 1;
                let badge_label = proposal.effective_decision().badge_label();
                self.state.record_spawn_proposal(proposal);
                self.state.push_message(
                    &conv_id,
                    ChatMessage {
                        id: format!("m-{next_num}"),
                        role: "assistant".into(),
                        content: reply_text,
                        timestamp: "Just now".into(),
                        engine_label: Some(ORCHESTRATOR_BOT_NAME.into()),
                        routing_receipt: Some(badge_label),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some(cw_id.clone()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                );
                handled_spawn_proposal = true;
            }
            Ok(None) => {}
            Err(refusal) => {
                self.state
                    .record_policy_refusal_handoff(&cw_id, &conv_id, "New Bot", &refusal);
            }
        }
        if !handled_spawn_proposal {
            if let Some(plugin_slug) =
                crate::bot_spawner::detect_connect_plugin_intent(&combined, &self.state.plugins)
            {
                let display_name = self.trigger_connect_plugin(plugin_slug.clone(), cx);
                let bot_label = self
                    .state
                    .coworker_by_id(&cw_id)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| ORCHESTRATOR_BOT_NAME.to_string());
                let reply_text = if supports_broker_oauth(&plugin_slug)
                    && self.cloud_gateway_auth().has_credentials()
                {
                    format!(
                        "I've opened the **{display_name}** sign-in flow in your browser. Complete authorization there and your Bots will be able to use {display_name} right away."
                    )
                } else {
                    format!(
                        "I've opened the **{display_name}** connection dialog so you can connect it right now."
                    )
                };
                let next_num = self.state.messages_for(&conv_id).len() + 1;
                self.state.push_message(
                    &conv_id,
                    ChatMessage {
                        id: format!("m-{next_num}"),
                        role: "assistant".into(),
                        content: reply_text,
                        timestamp: "Just now".into(),
                        engine_label: Some(bot_label),
                        routing_receipt: Some("Plugin Connect".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some(cw_id.clone()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                );
                handled_spawn_proposal = true;
            }
        }
        if let Some(group_dir) = detect_create_group_intent(&combined, &self.state.coworkers) {
            if self
                .state
                .create_group_from_directive(&cw_id, &conv_id, group_dir)
                .is_ok()
            {
                self.trigger_push_bots_sync(cx);
            }
        }
        if let Some(last_msg) = self.state.messages_for(&conv_id).last().cloned() {
            if let Ok(payload) = serde_json::to_vec(&serde_json::json!({
                "conversation_id": conv_id,
                "message": last_msg,
            })) {
                let rec_id =
                    sanitize_vault_record_id("chat", &format!("{conv_id}-{}", last_msg.id));
                self.trigger_seal_and_sync_record(
                    rec_id,
                    ZkRecordKind::ChatText,
                    "application/json",
                    payload,
                    cx,
                );
            }
        }
        self.chat_composer.update(cx, |input, cx| input.clear(cx));
        self.state.engine_picker_open = false;
        self.state.composer_plus_menu_open = false;
        self.persist_state();
        self.trigger_push_bots_sync(cx);

        if handled_spawn_proposal {
            cx.notify();
            return;
        }

        // Live Duplex Bot Voice dispatch (`POST /v1/bots/voice/duplex`) using this Bot's permanent
        // assigned `voice_id` and automatically playing the synthesized WAV reply.
        if self.state.duplex_voice_active && !raw_prompt.starts_with('/') {
            let auth = self.cloud_gateway_auth();
            if auth.has_credentials() {
                let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
                let bot_name = self
                    .state
                    .coworker_by_id(&cw_id)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "Eigna Bot".into());
                let voice_id = self.state.coworker_voice_id(&cw_id).to_string();
                let voice_label = self.state.coworker_voice_display_name(&cw_id);
                let instructions = self
                    .state
                    .coworker_by_id(&cw_id)
                    .and_then(|c| c.system_prompt.clone());
                let history = self.state.messages_for(&conv_id).to_vec();
                if let Ok(duplex_req) = crate::bot_voice::build_duplex_voice_request(
                    &bot_name,
                    instructions.as_deref(),
                    Some(&voice_id),
                    None,
                    &history,
                ) {
                    let run_id = self.active_run_id;
                    let conv_id_bg = conv_id.clone();
                    let sender_bot_bg = cw_id.clone();
                    self.state.thinking = true;
                    self.state.status_banner = Some(format!(
                        "Duplex Voice turn with {bot_name} ({voice_label})…"
                    ));
                    cx.notify();

                    cx.spawn(async move |this, cx| {
                        let outcome = cx
                            .background_executor()
                            .spawn(async move {
                                crate::bot_voice::run_duplex_voice_turn(
                                    &gateway_url,
                                    &auth,
                                    &duplex_req,
                                )
                            })
                            .await;
                        let _ = this.update(cx, |shell, cx| {
                            if shell.active_run_id != run_id {
                                return;
                            }
                            shell.state.ack_turn_started(&conv_id_bg);
                            shell.state.mark_turn_stopped();
                            let next_num = shell.state.messages_for(&conv_id_bg).len() + 1;
                            match outcome {
                                Ok(res) => {
                                    let spoken_voice = crate::bot_voice::voice_display_name(
                                        Some(&res.voice_id),
                                        &shell.state.available_voices,
                                    );
                                    let msg = ChatMessage {
                                        id: format!("m-{next_num}"),
                                        role: "assistant".into(),
                                        content: res.text.clone(),
                                        timestamp: "Just now".into(),
                                        engine_label: Some(format!(
                                            "Duplex Voice · {spoken_voice}"
                                        )),
                                        routing_receipt: Some(res.model.clone()),
                                        reasoning_content: None,
                                        handoffs: Vec::new(),
                                        sender_bot_id: Some(sender_bot_bg),
                                        generated_media: None,
                                        attached_image_paths: Vec::new(),
                                        reply_to: None,
                                    };
                                    let msg_id_play = msg.id.clone();
                                    shell.state.push_message(&conv_id_bg, msg);
                                    let mut playback_err: Option<String> = None;
                                    if !shell.state.duplex_voice_muted
                                        && !res.audio_b64.trim().is_empty()
                                    {
                                        shell.voice_play_run_id =
                                            shell.voice_play_run_id.wrapping_add(1);
                                        let play_run_id = shell.voice_play_run_id;
                                        match shell.bot_voice_player.play_b64_wav(&res.audio_b64) {
                                            Ok(()) => {
                                                shell.state.speaking_message_id = Some(msg_id_play);
                                                shell
                                                    .schedule_voice_playback_watch(play_run_id, cx);
                                            }
                                            Err(err) => {
                                                playback_err = Some(err);
                                            }
                                        }
                                    }
                                    shell.state.status_banner = Some(match playback_err {
                                        Some(err) => {
                                            format!(
                                                "Reply received, but audio playback failed: {err}"
                                            )
                                        }
                                        None => format!("Spoke reply as {spoken_voice}."),
                                    });
                                }
                                Err(err) => {
                                    if is_eigna_session_expired_error(&err) {
                                        shell.expire_eigna_session(cx);
                                        return;
                                    }
                                    shell.state.status_banner = Some(err.clone());
                                    shell.state.push_message(
                                        &conv_id_bg,
                                        ChatMessage {
                                            id: format!("m-{next_num}"),
                                            role: "assistant".into(),
                                            content: format!("Voice error: {err}"),
                                            timestamp: "Just now".into(),
                                            engine_label: Some("Duplex Voice".into()),
                                            routing_receipt: None,
                                            reasoning_content: None,
                                            handoffs: Vec::new(),
                                            sender_bot_id: Some(sender_bot_bg),
                                            generated_media: None,
                                            attached_image_paths: Vec::new(),
                                            reply_to: None,
                                        },
                                    );
                                }
                            }
                            shell.persist_state();
                            shell.trigger_push_bots_sync(cx);
                            cx.notify();
                        });
                    })
                    .detach();
                    return;
                }
            }
        }

        let account = self
            .effective_engine_account_for_conversation(&conv_id)
            .cloned();
        let has_explicit_binding = self.state.conversation_has_explicit_binding(&conv_id);
        let (_, model_override) = self.state.effective_binding_for_conversation(&conv_id);
        let is_eigna_acc = account
            .as_ref()
            .map(|a| a.kind == EngineKind::Eigna)
            .unwrap_or(true);
        let selected_model = if is_eigna_acc {
            model_override
                .as_deref()
                .or(self.state.selected_model_id.as_deref())
                .or_else(|| self.state.models.first().map(|m| m.id.as_str()))
        } else {
            model_override.as_deref()
        };
        let org_slug = self.state.eigna_account.as_ref().map(|a| {
            if !a.org_slug.trim().is_empty() {
                a.org_slug.as_str()
            } else {
                a.org_id.as_str()
            }
        });
        let decision = route_turn(&RouteRequest {
            prompt: &dispatched_prompt,
            active_coworker_id: &cw_id,
            auto_router_enabled: self.state.auto_router_enabled && !has_explicit_binding,
            eigna_only_mode: self.state.eigna_only_mode,
            bound_account: account.as_ref(),
            all_accounts: &self.state.engine_accounts,
            eigna_api_base: &self.state.eigna_api_base,
            selected_model_id: selected_model,
            org_slug,
            secrets: &self.secrets,
            markets_mcp_url: &self.state.markets_mcp_url,
        });

        let effective_cw_id = if matches!(decision.target, ExecutionTarget::MarketsMcp { .. })
            || self
                .state
                .coworker_by_id(&decision.effective_coworker_id)
                .is_some()
        {
            decision.effective_coworker_id.clone()
        } else {
            cw_id.clone()
        };

        // Direct Media Generation dispatch (`POST /v1/videos` + polling or `POST /v1/images/generations`)
        // when the selected Eigna model supports `video_gen` or `image_gen`.
        let active_caps = self.state.active_capabilities_for_conversation(&conv_id);
        if let (
            ExecutionTarget::EignaApi {
                base_url,
                api_key,
                session_cookie,
                delegation_token,
                model_id,
                eigna_uri,
            },
            Some(media_mode),
        ) = (
            &decision.target,
            self.state.effective_media_mode(&active_caps),
        ) {
            let base_media_prompt = if media_mode.is_video_edit() {
                raw_prompt.clone()
            } else if raw_prompt.is_empty() {
                combined.clone()
            } else {
                raw_prompt.clone()
            };
            let media_prompt =
                crate::api::format_prompt_with_reply(&base_media_prompt, active_reply.as_ref());
            let cancel = Arc::new(AtomicBool::new(false));
            self.active_run_cancel = Some(Arc::clone(&cancel));
            self.active_run_id = self.active_run_id.wrapping_add(1);
            let run_id = self.active_run_id;
            let initial_progress = match media_mode {
                MediaGenMode::Video => "Generating video...".to_string(),
                MediaGenMode::Motion => "Transferring motion...".to_string(),
                MediaGenMode::Swap => "Swapping character...".to_string(),
                MediaGenMode::Image => "Generating image...".to_string(),
            };
            let shared_progress = Arc::new(Mutex::new(Some(initial_progress.clone())));
            let finished = Arc::new(AtomicBool::new(false));
            let gateway_url = base_url.clone();
            let model_id_bg = model_id.clone();
            let model_label = self
                .state
                .models
                .iter()
                .find(|m| m.id == *model_id)
                .map(|m| m.name.clone())
                .unwrap_or_else(|| model_id.clone());
            let video_size = self.state.video_aspect_preset.wire_size().to_string();
            let video_seconds = self.state.video_duration_secs;
            let skeleton_kind = asset_skeleton_kind_for(Some(media_mode), false)
                .unwrap_or(AssetSkeletonKind::Video);
            let active_size = if media_mode == MediaGenMode::Image {
                "1024x1024".to_string()
            } else {
                video_size.clone()
            };
            self.state.media_gen_progress = Some(initial_progress);
            self.state.active_media_gen = Some(ActiveMediaGeneration {
                conversation_id: conv_id.clone(),
                skeleton_kind,
                mode: Some(media_mode),
                size: active_size,
                seconds: if media_mode == MediaGenMode::Image {
                    None
                } else {
                    Some(video_seconds)
                },
                model_id: model_id.clone(),
                model_label: model_label.clone(),
            });
            cx.notify();

            let api_key_bg = api_key.clone();
            let cookie_bg = session_cookie.clone();
            let delegation_bg = delegation_token.clone();
            let uri_bg = eigna_uri.clone();
            let bot_id_bg = effective_cw_id.clone();
            let ref_image_b64 = effective_ref_image_b64;

            let worker_progress = Arc::clone(&shared_progress);
            let worker_done = Arc::clone(&finished);
            let worker_cancel = Arc::clone(&cancel);
            let model_label_for_acp = model_label.clone();
            let media_task = cx.background_executor().spawn(async move {
                let tool_kind_label = match media_mode {
                    MediaGenMode::Video => "video",
                    MediaGenMode::Motion => "motion video",
                    MediaGenMode::Swap => "character swap video",
                    MediaGenMode::Image => "image",
                };
                let bot_id_for_acp = bot_id_bg.clone();
                let model_id_for_acp = model_id_bg.clone();
                let prompt_for_acp = media_prompt.clone();
                let model_label_in_closure = model_label_for_acp.clone();
                let progress_in_closure = Arc::clone(&worker_progress);
                let res = execute_media_via_pq_acp(
                    &bot_id_for_acp,
                    &model_id_for_acp,
                    &model_label_for_acp,
                    &prompt_for_acp,
                    tool_kind_label,
                    Arc::clone(&worker_cancel),
                    move |cancel_flag| {
                        let asset = match media_mode {
                            MediaGenMode::Video | MediaGenMode::Motion | MediaGenMode::Swap => {
                                let req = EignaVideoGenerationRequest {
                                    gateway_url: gateway_url.clone(),
                                    model_id: model_id_bg.clone(),
                                    prompt: media_prompt.clone(),
                                    size: video_size.clone(),
                                    seconds: video_seconds,
                                    mode: media_mode.video_wire_mode().map(str::to_string),
                                    reference_image_b64: ref_image_b64.clone(),
                                    reference_video_b64: ref_video_b64.clone(),
                                    consent_confirmed,
                                    keep_audio,
                                    bot_id: bot_id_bg.clone(),
                                    workspace_dir: None,
                                    api_key: api_key_bg.clone(),
                                    session_cookie: cookie_bg.clone(),
                                    delegation_token: delegation_bg.clone(),
                                    eigna_uri: uri_bg.clone(),
                                    cancel: Arc::clone(&worker_cancel),
                                };
                                let _ = cancel_flag;
                                generate_eigna_video(&req, |status_line| {
                                    if let Ok(mut guard) = progress_in_closure.lock() {
                                        *guard = Some(status_line);
                                    }
                                })?
                            }
                            MediaGenMode::Image => {
                                let req = EignaImageGenerationRequest {
                                    gateway_url: gateway_url.clone(),
                                    model_id: model_id_bg.clone(),
                                    prompt: media_prompt.clone(),
                                    size: "1024x1024".into(),
                                    reference_image_b64: ref_image_b64.clone(),
                                    bot_id: bot_id_bg.clone(),
                                    workspace_dir: None,
                                    api_key: api_key_bg.clone(),
                                    session_cookie: cookie_bg.clone(),
                                    delegation_token: delegation_bg.clone(),
                                    eigna_uri: uri_bg.clone(),
                                    cancel: Arc::clone(&worker_cancel),
                                };
                                let _ = cancel_flag;
                                generate_eigna_image(&req)?
                            }
                        };
                        let summary = match (asset.kind, media_mode) {
                            (GeneratedMediaKind::Video, MediaGenMode::Motion) => {
                                let aspect = VideoAspectPreset::badge_for_size(&asset.size);
                                let secs = asset.seconds.unwrap_or(3);
                                format!("Generated {aspect} · {secs}s motion video.")
                            }
                            (GeneratedMediaKind::Video, MediaGenMode::Swap) => {
                                let aspect = VideoAspectPreset::badge_for_size(&asset.size);
                                let secs = asset.seconds.unwrap_or(3);
                                format!("Generated {aspect} · {secs}s character swap video.")
                            }
                            (GeneratedMediaKind::Video, _) => {
                                let aspect = VideoAspectPreset::badge_for_size(&asset.size);
                                let secs = asset.seconds.unwrap_or(3);
                                format!("Generated {aspect} · {secs}s video.")
                            }
                            (GeneratedMediaKind::Image, _) => {
                                format!("Generated {} image.", asset.size)
                            }
                        };
                        let receipt = match (asset.kind, media_mode) {
                            (GeneratedMediaKind::Video, MediaGenMode::Motion) => {
                                format!("{model_label_in_closure} · Motion")
                            }
                            (GeneratedMediaKind::Video, MediaGenMode::Swap) => {
                                format!("{model_label_in_closure} · Swap")
                            }
                            (GeneratedMediaKind::Video, _) => {
                                format!("{model_label_in_closure} · Video")
                            }
                            (GeneratedMediaKind::Image, _) => {
                                format!("{model_label_in_closure} · Image")
                            }
                        };
                        Ok((asset, summary, receipt))
                    },
                );
                if let Ok(mut guard) = worker_progress.lock() {
                    *guard = None;
                }
                worker_done.store(true, Ordering::Release);
                res
            });

            // Live progress ticker updating UI while video generation polls `/v1/videos/{id}`.
            let poll_progress = Arc::clone(&shared_progress);
            let poll_done = Arc::clone(&finished);
            cx.spawn(async move |this, cx| loop {
                cx.background_executor()
                    .spawn(async move {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                    })
                    .await;
                let is_done = poll_done.load(Ordering::Acquire);
                let latest = if is_done {
                    None
                } else {
                    poll_progress.lock().ok().and_then(|g| g.clone())
                };
                let keep = this
                    .update(cx, |shell, cx| {
                        if shell.active_run_id != run_id || is_done || !shell.state.thinking {
                            if shell.active_run_id == run_id
                                && (shell.state.media_gen_progress.is_some()
                                    || shell.state.active_media_gen.is_some())
                            {
                                shell.state.clear_media_gen_progress();
                                cx.notify();
                            }
                            return false;
                        }
                        if shell.state.media_gen_progress != latest {
                            shell.state.media_gen_progress = latest;
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            })
            .detach();

            let conv_id_bg = conv_id.clone();
            let sender_bot_bg = effective_cw_id.clone();
            cx.spawn(async move |this, cx| {
                let outcome = media_task.await;
                let _ = this.update(cx, |shell, cx| {
                    if shell.active_run_id != run_id {
                        return;
                    }
                    shell.active_run_cancel = None;
                    shell.state.clear_media_gen_progress();
                    shell.state.ack_turn_started(&conv_id_bg);
                    shell.state.mark_turn_stopped();

                    let next_num = shell.state.messages_for(&conv_id_bg).len() + 1;
                    let assistant_msg = match outcome {
                        Ok(res) => {
                            let summary = res.reply;
                            shell.state.status_banner = Some(summary.clone());
                            ChatMessage {
                                id: format!("m-{next_num}"),
                                role: "assistant".into(),
                                content: summary,
                                timestamp: "Just now".into(),
                                engine_label: Some(res.engine_label),
                                routing_receipt: res.routing_receipt,
                                reasoning_content: res.reasoning_content,
                                handoffs: res.handoffs,
                                sender_bot_id: Some(sender_bot_bg),
                                generated_media: res.generated_media,
                                attached_image_paths: Vec::new(),
                                reply_to: None,
                            }
                        }
                        Err(err) => {
                            let clean_err = humanize_acp_turn_error(&err);
                            if is_eigna_session_expired_error(&err)
                                || is_eigna_session_expired_error(&clean_err)
                            {
                                shell.expire_eigna_session(cx);
                            } else {
                                shell.state.status_banner = Some(clean_err.clone());
                            }
                            ChatMessage {
                                id: format!("m-{next_num}"),
                                role: "assistant".into(),
                                content: format!("Error: {clean_err}"),
                                timestamp: "Just now".into(),
                                engine_label: Some("Error".into()),
                                routing_receipt: None,
                                reasoning_content: None,
                                handoffs: Vec::new(),
                                sender_bot_id: Some(sender_bot_bg),
                                generated_media: None,
                                attached_image_paths: Vec::new(),
                                reply_to: None,
                            }
                        }
                    };
                    let msg_for_sync = assistant_msg.clone();
                    shell.state.push_message(&conv_id_bg, assistant_msg);
                    if let Ok(payload) = serde_json::to_vec(&serde_json::json!({
                        "conversation_id": conv_id_bg,
                        "message": msg_for_sync,
                    })) {
                        let rec_id = sanitize_vault_record_id(
                            "chat",
                            &format!("{conv_id_bg}-{}", msg_for_sync.id),
                        );
                        shell.trigger_seal_and_sync_record(
                            rec_id,
                            ZkRecordKind::ChatText,
                            "application/json",
                            payload,
                            cx,
                        );
                    }
                    shell.persist_state();
                    cx.notify();
                });
            })
            .detach();
            return;
        }

        // If this Bot is pinned to a remote peer device (e.g. Mac Studio / DGX Spark), seal the
        // prompt in an `eigna://` PQ envelope and dispatch over TailscaleDirect / LanDirect /
        // IrohP2p / PqGatewayRelay before falling back gracefully if the peer is offline.
        let host_placement = self.state.bot_device_placement(&effective_cw_id);
        if !host_placement.is_cloud_vm && !host_placement.is_current_device {
            if let Some(target_device) = host_placement.device_id.as_deref().and_then(|id| {
                self.state
                    .workspace_devices
                    .iter()
                    .find(|d| d.device_id == id)
                    .cloned()
            }) {
                let local_device = self.state.current_device.clone();
                let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
                let auth = DeviceMeshAuth {
                    session_cookie: self.secrets.eigna_session_cookie().map(str::to_string),
                    api_key: self.secrets.eigna_key().map(str::to_string),
                };
                let config_dir = default_config_dir();
                let msg_id = format!(
                    "relay-{}-{}",
                    conv_id,
                    self.state.messages_for(&conv_id).len() + 1
                );
                let prompt_payload = RemoteBotPromptPayload {
                    message_id: msg_id,
                    conversation_id: conv_id.clone(),
                    coworker_id: effective_cw_id.clone(),
                    prompt: dispatched_prompt.clone(),
                    sender_device_id: local_device.device_id.clone(),
                    target_device_id: target_device.device_id.clone(),
                    created_at: format!(
                        "{}",
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0)
                    ),
                };
                self.active_run_id = self.active_run_id.wrapping_add(1);
                let run_id = self.active_run_id;
                let conv_id_bg = conv_id.clone();
                let remote_sender_id = effective_cw_id.clone();
                cx.notify();

                cx.spawn(async move |this, cx| {
                    let dispatch_res = cx
                        .background_executor()
                        .spawn(async move {
                            let identity = PqVaultIdentity::load_or_create(&config_dir)?;
                            let transport = ReqwestDeviceMeshTransport::new()?;
                            // Seal with this device's PQ identity (recipient uses workspace PQ identity).
                            let recipient_pub = identity.public_identity();
                            dispatch_to_remote_device(
                                identity.inner_identity(),
                                &recipient_pub,
                                &local_device,
                                &target_device,
                                &prompt_payload,
                                &gateway_url,
                                &auth,
                                &transport,
                            )
                        })
                        .await;

                    let _ = this.update(cx, |shell, cx| {
                        if shell.active_run_id != run_id {
                            return;
                        }
                        shell.state.ack_turn_started(&conv_id_bg);
                        shell.state.mark_turn_stopped();
                        let next_num = shell.state.messages_for(&conv_id_bg).len() + 1;
                        let (content, receipt) = match dispatch_res {
                            Ok(out) => (
                                format!(
                                    "Sent sealed eigna:// PQ request to {} via {}. Waiting for peer reply.",
                                    out.target_device_name,
                                    out.delivered_via.badge_label()
                                ),
                                Some(out.receipt_label),
                            ),
                            Err(err) => (
                                format!(
                                    "Could not reach {} ({}). Ensure the peer computer is online or reassign this Bot to {} in Settings > Devices.",
                                    host_placement.label,
                                    err,
                                    shell.state.current_device.effective_name()
                                ),
                                Some(format!("{} · Offline", host_placement.label)),
                            ),
                        };
                        shell.state.push_message(
                            &conv_id_bg,
                            ChatMessage {
                                id: format!("m-{next_num}"),
                                role: "assistant".into(),
                                content,
                                timestamp: "Just now".into(),
                                engine_label: Some(host_placement.label.clone()),
                                routing_receipt: receipt,
                                reasoning_content: None,
                                handoffs: Vec::new(),
                                sender_bot_id: Some(remote_sender_id),
                                generated_media: None,
                                attached_image_paths: Vec::new(),
                                reply_to: None,
                            },
                        );
                        shell.persist_state();
                        cx.notify();
                    });
                })
                .detach();
                return;
            }
        }

        let system_prompt = self.state.build_bot_system_prompt(
            &effective_cw_id,
            active_group_ctx.as_deref(),
            &[],
            true,
            host_placement.is_cloud_vm,
        );

        let mut outbound_history = self.state.messages_for(&conv_id).to_vec();
        if let Some(last_user) = outbound_history.iter_mut().rev().find(|m| m.role == "user") {
            if decision.sent_redacted {
                last_user.content = decision.outbound_prompt.clone();
            } else if active_reply.is_some() || combined != bubble_content {
                last_user.content = dispatched_prompt.clone();
            }
        }

        let cancel = Arc::new(AtomicBool::new(false));
        self.active_run_cancel = Some(Arc::clone(&cancel));
        self.active_run_id = self.active_run_id.wrapping_add(1);
        let run_id = self.active_run_id;

        let reasoning_effort = self
            .state
            .coworker_reasoning_effort_for_conversation(&conv_id);
        let speed_tier = self.state.coworker_speed_tier_for_conversation(&conv_id);

        let workspace_cwd = std::env::current_dir()
            .ok()
            .map(|p| p.to_string_lossy().to_string());
        let sandbox_mode = self.state.coworker_runtime_mode(&effective_cw_id);
        let sandbox_endpoint = match self.state.resolve_coworker_sandbox_endpoint(
            &effective_cw_id,
            workspace_cwd.as_deref().unwrap_or("."),
        ) {
            Ok(ep) => ep,
            Err(err) => {
                self.active_run_cancel = None;
                self.state.ack_turn_started(&conv_id);
                self.state.mark_turn_stopped();
                let msg = err.to_string();
                self.state.cloud_upgrade_notice = Some(msg.clone());
                self.state.status_banner = Some(msg.clone());
                let next_num = self.state.messages_for(&conv_id).len() + 1;
                self.state.push_message(
                    &conv_id,
                    ChatMessage {
                        id: format!("m-{next_num}"),
                        role: "assistant".into(),
                        content: msg,
                        timestamp: "Just now".into(),
                        engine_label: Some("Eigna Cloud".into()),
                        routing_receipt: Some("Cloud quota · Upgrade required".into()),
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some(effective_cw_id.clone()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                );
                self.persist_state();
                cx.notify();
                return;
            }
        };
        let plugin_mcp_servers =
            plugin_mcp_servers_from_enabled(&self.state.plugins, &self.state.eigna_api_base);

        let target_is_external_harness = decision.target.is_third_party_external();
        let source_harness_label = decision.target.display_label();
        let raw_prompt_for_learning = combined.clone();
        let target_eigna_model_id = self
            .state
            .selected_model_id
            .clone()
            .or_else(|| self.state.models.first().map(|m| m.id.clone()))
            .unwrap_or_else(|| crate::api::DEFAULT_EIGNA_MODEL_ID.to_string());

        let cloud_vm_context = if host_placement.is_cloud_vm {
            self.build_cloud_vm_acp_context(&effective_cw_id, selected_model)
        } else {
            None
        };
        let active_bot_id_for_handoffs = effective_cw_id.clone();
        let plugin_runtime = PluginToolRuntimeSnapshot::from_app_with_gateway(
            &self.state.plugin_directory,
            &self.state.custom_mcp_plugins,
            &self.secrets,
            Some(resolve_eigna_gateway_url(Some(&self.state.eigna_api_base))),
            Some(self.cloud_gateway_auth()),
        );
        let req = ChatExecutionRequest {
            target: decision.target,
            system_prompt,
            history: outbound_history,
            cancel,
            eigna_only_mode: self.state.eigna_only_mode,
            restore_token_map: decision.verdict.token_map,
            routing_receipt: Some(decision.receipt_pill),
            reasoning_effort,
            speed_tier,
            auto_approve_permissions: self
                .state
                .coworker_auto_approve_permissions_for_conversation(&conv_id),
            coworker_id: Some(effective_cw_id),
            workspace_cwd,
            plugin_mcp_servers,
            sandbox_mode,
            cloud_quota: Some(self.state.cloud_quota.clone()),
            sandbox_endpoint: Some(sandbox_endpoint),
            cloud_vm_context,
            plugin_runtime: Some(plugin_runtime),
            user_vault_secrets: self.secrets.user_vault_secrets().clone(),
        };

        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { execute_chat(req) })
                .await;

            this.update(cx, |shell, cx| {
                if shell.active_run_id != run_id {
                    return;
                }
                shell.active_run_cancel = None;
                shell.state.ack_turn_started(&conv_id);
                shell.state.mark_turn_stopped();

                let (
                    content,
                    reasoning_content,
                    engine_label,
                    routing_receipt,
                    pending_approval,
                    mut turn_handoffs,
                    warming_fallback_note,
                    succeeded,
                ) = match outcome {
                    Ok(res) => {
                        let mut secrets_changed = false;
                        if res.clear_stale_delegation {
                            shell.secrets.set_eigna_delegation_token(None);
                            secrets_changed = true;
                        }
                        for (slug, updated_rec) in res.refreshed_plugin_secrets {
                            shell.secrets.set_plugin_secret(slug, updated_rec);
                            secrets_changed = true;
                        }
                        if secrets_changed {
                            shell.persist_secrets();
                        }
                        for trace in &res.plugin_trace_lines {
                            shell.state.record_event(trace.clone());
                        }
                        let warming_id = res.warming_model_id.clone();
                        let note = match (warming_id.as_deref(), res.warming_fallback_note) {
                            (Some(wid), Some(_)) => {
                                let display = shell.state.model_display_name(wid);
                                Some(crate::executor::format_warming_fallback_note(&display))
                            }
                            (_, other) => other,
                        };
                        shell.state.warming_model_id = warming_id.clone();
                        if let Some(wid) = warming_id {
                            shell.start_warming_model_poll(wid, cx);
                        }
                        (
                            res.reply,
                            res.reasoning_content,
                            Some(res.engine_label),
                            res.routing_receipt,
                            res.pending_approval,
                            res.handoffs,
                            note,
                            true,
                        )
                    }
                    Err(err) => {
                        let clean_err = humanize_acp_turn_error(&err);
                        if is_eigna_session_expired_error(&err)
                            || is_eigna_session_expired_error(&clean_err)
                        {
                            shell.expire_eigna_session(cx);
                        }
                        (
                            format!("Error: {clean_err}"),
                            None,
                            Some("Error".into()),
                            None,
                            None,
                            Vec::new(),
                            None,
                            false,
                        )
                    }
                };

                if let Some(active_bot) = shell
                    .state
                    .coworker_by_id(&active_bot_id_for_handoffs)
                    .cloned()
                {
                    for ev in &mut turn_handoffs {
                        ev.from_bot_id = active_bot.id.clone();
                        ev.from_bot_name = active_bot.name.clone();
                    }
                }

                let has_pending_card = pending_approval.is_some();
                if let Some(mut card) = pending_approval {
                    card.conversation_id = Some(conv_id.clone());
                    let card_title = card.title.clone();
                    if let Some(existing) =
                        shell.state.approvals.iter_mut().find(|a| a.id == card.id)
                    {
                        *existing = card;
                    } else {
                        shell.state.approvals.insert(0, card);
                    }
                    shell.state.status_banner =
                        Some(format!("{card_title} needs approval in this chat."));
                }

                let raw_content = content;
                let (mut clean_content, clean_reasoning) = if succeeded {
                    crate::bot_spawner::sanitize_assistant_turn_output(
                        &raw_content,
                        reasoning_content,
                    )
                } else {
                    (raw_content.clone(), reasoning_content)
                };

                let next_num = shell.state.messages_for(&conv_id).len() + 1;
                let assistant_msg_id = format!("m-{next_num}");
                let assistant_msg = ChatMessage {
                    id: assistant_msg_id.clone(),
                    role: "assistant".into(),
                    content: clean_content.clone(),
                    timestamp: "Just now".into(),
                    engine_label,
                    routing_receipt,
                    reasoning_content: clean_reasoning,
                    handoffs: turn_handoffs,
                    sender_bot_id: Some(active_bot_id_for_handoffs.clone()),
                    generated_media: None,
                    attached_image_paths: Vec::new(),
                    reply_to: None,
                };
                if let Some(note) = warming_fallback_note {
                    shell
                        .state
                        .warming_fallback_notes
                        .insert(assistant_msg_id.clone(), note);
                }
                shell.state.push_message(&conv_id, assistant_msg);
                if succeeded {
                    let root_policy = BotAcpDelegationPolicy::root(&active_bot_id_for_handoffs);
                    let (directive_events, planned_delegations) = shell
                        .state
                        .process_bot_response_directives_with_delegations(
                            &active_bot_id_for_handoffs,
                            &conv_id,
                            &raw_content,
                            &root_policy,
                        );
                    let _ = directives_require_bots_sync(&directive_events);
                    let connect_plugin_ids =
                        crate::bot_spawner::parse_connect_plugin_directives(&raw_content);
                    let mut triggered_plugins: Vec<String> = Vec::new();
                    for plugin_id in connect_plugin_ids {
                        let display = shell.trigger_connect_plugin(plugin_id, cx);
                        triggered_plugins.push(display);
                    }
                    if clean_content.trim().is_empty()
                        && (!directive_events.is_empty() || !triggered_plugins.is_empty())
                    {
                        let spawned_names: Vec<String> = directive_events
                            .iter()
                            .filter(|ev| ev.kind == crate::api::HandoffKind::BotSpawned)
                            .map(|ev| ev.to_name.clone())
                            .collect();
                        let fallback_line = if !spawned_names.is_empty() {
                            format!(
                                "Launched Sub-Bots on shared VM: {}. Waiting for their results.",
                                spawned_names.join(", ")
                            )
                        } else if !triggered_plugins.is_empty() {
                            format!(
                                "Opened the connection flow for {}.",
                                triggered_plugins.join(", ")
                            )
                        } else {
                            directive_events[0].summary.clone()
                        };
                        clean_content = fallback_line.clone();
                        if let Some(last_msg) = shell
                            .state
                            .messages_by_conversation
                            .get_mut(&conv_id)
                            .and_then(|v| v.last_mut())
                        {
                            last_msg.content = fallback_line;
                        }
                    }
                    for ev in directive_events {
                        shell.state.attach_handoff_to_conversation(&conv_id, ev);
                    }
                    for plan in planned_delegations {
                        shell.dispatch_bot_to_bot_acp_delegation(
                            conv_id.clone(),
                            raw_prompt_for_learning.clone(),
                            plan,
                            cx,
                        );
                    }
                }
                if succeeded
                    && target_is_external_harness
                    && shell.state.learn_from_external_harnesses
                {
                    let org_id = shell
                        .state
                        .eigna_account
                        .as_ref()
                        .map(|a| a.org_id.as_str())
                        .unwrap_or("local-workspace");
                    let composite_msg_id = format!("{conv_id}:{assistant_msg_id}");
                    if let Some(obs) = capture_external_harness_turn(
                        shell.state.learn_from_external_harnesses,
                        true,
                        CaptureTurnInput {
                            org_id,
                            target_eigna_model_id: &target_eigna_model_id,
                            source_harness: &source_harness_label,
                            raw_prompt: &raw_prompt_for_learning,
                            raw_response: &clean_content,
                            message_id: Some(&composite_msg_id),
                        },
                    ) {
                        shell.state.record_learning_observation(obs.clone());
                        let queue_path = default_learning_queue_path();
                        let obs_for_disk = obs.clone();
                        cx.background_executor()
                            .spawn(async move {
                                let _ = append_observation_jsonl(&queue_path, &obs_for_disk);
                            })
                            .detach();
                        if shell.secrets.has_eigna_auth() {
                            shell.trigger_sync_learning_bucket(cx);
                        }
                    }
                }
                if let Some(final_msg) = shell
                    .state
                    .messages_for(&conv_id)
                    .last()
                    .filter(|m| m.id == assistant_msg_id)
                    .cloned()
                {
                    if let Ok(payload) = serde_json::to_vec(&serde_json::json!({
                        "conversation_id": conv_id,
                        "message": &final_msg,
                    })) {
                        let rec_id = sanitize_vault_record_id(
                            "chat",
                            &format!("{conv_id}-{}", final_msg.id),
                        );
                        shell.trigger_seal_and_sync_record(
                            rec_id,
                            ZkRecordKind::ChatText,
                            "application/json",
                            payload,
                            cx,
                        );
                    }
                }
                shell.trigger_push_bots_sync(cx);

                let viewing_this_conv = shell.state.route == Route::Chat
                    && shell.state.selected_conversation_id == conv_id;
                if let Some(conv) = shell
                    .state
                    .conversations
                    .iter_mut()
                    .find(|c| c.id == conv_id)
                {
                    let preview: String = clean_content
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    conv.preview = preview.chars().take(110).collect();
                    conv.updated_at = "Now".into();
                    if !viewing_this_conv || has_pending_card {
                        conv.has_unread = !viewing_this_conv;
                    }
                }

                shell.persist_state();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn build_cloud_vm_acp_context(
        &self,
        bot_id: &str,
        selected_model_id: Option<&str>,
    ) -> Option<CloudVmAcpContext> {
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return None;
        }
        let vm_owner_id = self.state.vm_owner_bot_id(bot_id);
        let cw = self.state.coworker_by_id(&vm_owner_id);
        let bot_name = cw
            .map(|c| c.name.clone())
            .unwrap_or_else(|| vm_owner_id.clone());
        let resolved_model_id = selected_model_id
            .map(str::to_string)
            .or_else(|| cw.and_then(|c| c.model_id.clone()));
        let model_kind = resolved_model_id
            .as_deref()
            .and_then(|mid| {
                self.state
                    .models
                    .iter()
                    .find(|m| m.id == mid)
                    .map(|m| m.kind.clone())
            })
            .or_else(|| cw.map(|c| c.role.clone()));
        Some(CloudVmAcpContext {
            gateway_url: resolve_eigna_gateway_url(Some(&self.state.eigna_api_base)),
            auth,
            bot_id: vm_owner_id,
            bot_name,
            model_kind,
            model_id: resolved_model_id,
        })
    }

    /// Dispatches a real background Bot-to-Bot ACP turn for `plan` using target Bot B's own
    /// configured model, system instructions, plugins, and execution placement (local Eigna model
    /// over `PqEnvelopeAcpTransport`, external harness over `StdioAcpTransport` behind Privacy
    /// Firewall, or `Eigna Cloud · Isolated VM`), updating the live handoff card and appending
    /// Bot B's real response directly into `conv_id`.
    fn dispatch_bot_to_bot_acp_delegation(
        &mut self,
        conv_id: String,
        original_user_intent: String,
        plan: PlannedBotAcpDelegation,
        cx: &mut Context<Self>,
    ) {
        let Some(target_bot) = self.state.coworker_by_id(&plan.to_bot_id).cloned() else {
            return;
        };
        if let Some(slot) = self
            .state
            .coworkers
            .iter_mut()
            .find(|c| c.id == target_bot.id)
        {
            slot.status = "working".into();
        }
        let target_direct_conv_id = self
            .state
            .conversations
            .iter()
            .find(|c| c.coworker_id == target_bot.id && c.group_id.is_none())
            .map(|c| c.id.clone());
        if let Some(ref sub_cid) = target_direct_conv_id {
            if sub_cid != &conv_id {
                let sub_next = self.state.messages_for(sub_cid).len() + 1;
                self.state.push_message(
                    sub_cid,
                    ChatMessage {
                        id: format!("m-sub-task-{sub_next}"),
                        role: "user".into(),
                        content: plan.message.clone(),
                        timestamp: "Just now".into(),
                        engine_label: None,
                        routing_receipt: None,
                        reasoning_content: None,
                        handoffs: Vec::new(),
                        sender_bot_id: Some(plan.from_bot_id.clone()),
                        generated_media: None,
                        attached_image_paths: Vec::new(),
                        reply_to: None,
                    },
                );
            }
        }
        let caller_bot = self.state.coworker_by_id(&plan.from_bot_id).cloned();
        let from_bot_name = caller_bot
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| plan.from_bot_id.clone());
        let from_bot_role = caller_bot
            .as_ref()
            .map(|c| c.role.clone())
            .unwrap_or_default();

        let target_placement = self.state.bot_device_placement(&target_bot.id);
        let workspace_cwd = std::env::current_dir()
            .ok()
            .map(|p| p.to_string_lossy().to_string());
        let sandbox_mode = self.state.coworker_runtime_mode(&target_bot.id);
        let sandbox_endpoint = match self.state.resolve_coworker_sandbox_endpoint(
            &target_bot.id,
            workspace_cwd.as_deref().unwrap_or("."),
        ) {
            Ok(ep) => ep,
            Err(err) => {
                if let Some(slot) = self
                    .state
                    .coworkers
                    .iter_mut()
                    .find(|c| c.id == target_bot.id)
                {
                    slot.status = "error".into();
                }
                self.state.update_handoff_in_conversation(
                    &conv_id,
                    &plan.handoff_id,
                    HandoffStatus::Refused,
                    Some(err.to_string()),
                    None,
                    None,
                );
                self.persist_state();
                cx.notify();
                return;
            }
        };

        let target_account = self.effective_engine_account(&target_bot.id).cloned();
        let target_is_eigna = target_account
            .as_ref()
            .map(|a| a.kind == EngineKind::Eigna)
            .unwrap_or(true);
        let target_model_override = self
            .state
            .coworker_selected_model_id(&target_bot.id)
            .map(str::to_string);
        let target_selected_model = if target_is_eigna {
            target_model_override
                .as_deref()
                .or(self.state.selected_model_id.as_deref())
                .or_else(|| self.state.models.first().map(|m| m.id.as_str()))
        } else {
            target_model_override.as_deref()
        };

        let cloud_vm_context = if target_placement.is_cloud_vm {
            let ctx = self.build_cloud_vm_acp_context(&target_bot.id, target_selected_model);
            let model_kind = ctx.as_ref().and_then(|c| c.model_kind.as_deref());
            let model_id = ctx
                .as_ref()
                .and_then(|c| c.model_id.as_deref())
                .or(target_selected_model);
            if is_forbidden_cloud_vm_model(model_kind, model_id)
                || coworker_uses_cybersecurity_model(&self.state, &target_bot.id)
            {
                self.state.update_handoff_in_conversation(
                    &conv_id,
                    &plan.handoff_id,
                    HandoffStatus::Refused,
                    Some(CYBERSECURITY_CLOUD_BLOCKED_MSG.to_string()),
                    Some("ACP · Guard".to_string()),
                    None,
                );
                self.persist_state();
                cx.notify();
                return;
            }
            ctx
        } else {
            None
        };

        let delegated_prompt = BotAcpBroker::build_delegated_prompt(
            &from_bot_name,
            &from_bot_role,
            &original_user_intent,
            &plan.message,
        );
        let org_slug = self.state.eigna_account.as_ref().map(|a| {
            if !a.org_slug.trim().is_empty() {
                a.org_slug.as_str()
            } else {
                a.org_id.as_str()
            }
        });
        let decision = route_turn(&RouteRequest {
            prompt: &delegated_prompt,
            active_coworker_id: &target_bot.id,
            auto_router_enabled: false,
            eigna_only_mode: self.state.eigna_only_mode,
            bound_account: target_account.as_ref(),
            all_accounts: &self.state.engine_accounts,
            eigna_api_base: &self.state.eigna_api_base,
            selected_model_id: target_selected_model,
            org_slug,
            secrets: &self.secrets,
            markets_mcp_url: &self.state.markets_mcp_url,
        });

        let active_group_id = self
            .state
            .conversation_by_id(&conv_id)
            .and_then(|c| c.group_id.clone());
        let can_chain_further = plan.policy.current_hop.saturating_add(1) < plan.policy.max_hops;
        let system_prompt = self.state.build_bot_system_prompt(
            &target_bot.id,
            active_group_id.as_deref(),
            &plan.policy.visited_bot_ids,
            can_chain_further,
            target_placement.is_cloud_vm,
        );

        let outbound_prompt = if decision.sent_redacted {
            decision.outbound_prompt.clone()
        } else {
            delegated_prompt.clone()
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.active_delegation_cancels.push(Arc::clone(&cancel));

        let plugin_mcp_servers =
            plugin_mcp_servers_from_enabled(&self.state.plugins, &self.state.eigna_api_base);
        let target_is_external = decision.target.is_third_party_external();
        let source_harness_label = decision.target.display_label();
        let target_eigna_model_id = self
            .state
            .selected_model_id
            .clone()
            .or_else(|| self.state.models.first().map(|m| m.id.clone()))
            .unwrap_or_else(|| crate::api::DEFAULT_EIGNA_MODEL_ID.to_string());

        let target_media_mode =
            if let ExecutionTarget::EignaApi { ref model_id, .. } = decision.target {
                self.state
                    .models
                    .iter()
                    .find(|m| m.id == *model_id)
                    .map(|m| m.effective_capabilities())
                    .filter(|caps| !caps.text_out)
                    .and_then(|caps| caps.available_media_modes().into_iter().next())
            } else {
                None
            };
        let target_media_model_label = target_selected_model
            .and_then(|mid| {
                self.state
                    .models
                    .iter()
                    .find(|m| m.id == mid)
                    .map(|m| m.name.clone())
            })
            .unwrap_or_else(|| target_bot.name.clone());
        let video_size = self.state.video_aspect_preset.wire_size().to_string();
        let video_seconds = self.state.video_duration_secs;

        let plugin_runtime_b2b = PluginToolRuntimeSnapshot::from_app_with_gateway(
            &self.state.plugin_directory,
            &self.state.custom_mcp_plugins,
            &self.secrets,
            Some(resolve_eigna_gateway_url(Some(&self.state.eigna_api_base))),
            Some(self.cloud_gateway_auth()),
        );
        let target_request = ChatExecutionRequest {
            target: decision.target,
            system_prompt,
            history: vec![ChatMessage {
                id: format!("b2b-prompt-{}", plan.handoff_id),
                role: "user".into(),
                content: outbound_prompt,
                timestamp: "Just now".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: Some(plan.from_bot_id.clone()),
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            }],
            cancel: Arc::clone(&cancel),
            eigna_only_mode: self.state.eigna_only_mode,
            restore_token_map: decision.verdict.token_map,
            routing_receipt: None,
            reasoning_effort: target_bot.reasoning_effort,
            speed_tier: target_bot.speed_tier,
            auto_approve_permissions: target_bot.auto_approve_permissions,
            coworker_id: Some(target_bot.id.clone()),
            workspace_cwd,
            plugin_mcp_servers,
            sandbox_mode,
            cloud_quota: Some(self.state.cloud_quota.clone()),
            sandbox_endpoint: Some(sandbox_endpoint),
            cloud_vm_context,
            plugin_runtime: Some(plugin_runtime_b2b),
            user_vault_secrets: self.secrets.user_vault_secrets().clone(),
        };

        let delegation_req = BotAcpDelegationRequest {
            handoff_id: plan.handoff_id.clone(),
            from_bot_id: plan.from_bot_id.clone(),
            from_bot_name,
            from_bot_role,
            to_bot_id: target_bot.id.clone(),
            to_bot_name: target_bot.name.clone(),
            to_bot_role: target_bot.role.clone(),
            original_user_intent: original_user_intent.clone(),
            delegated_message: plan.message.clone(),
            target_request,
            policy: plan.policy.clone(),
        };

        let handoff_id_bg = plan.handoff_id.clone();
        let to_bot_id_bg = target_bot.id.clone();
        let to_bot_name_bg = target_bot.name.clone();
        let target_is_sub_bot_bg = target_bot.is_sub_bot();
        let target_direct_conv_bg = target_direct_conv_id;
        let delegated_msg_bg = plan.message.clone();
        let conv_id_bg = conv_id.clone();
        let intent_bg = original_user_intent;

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    if let Some(media_mode) = target_media_mode {
                        BotAcpBroker::execute_delegation_with(delegation_req, move |req| {
                            let ExecutionTarget::EignaApi {
                                base_url,
                                api_key,
                                session_cookie,
                                delegation_token,
                                model_id,
                                eigna_uri,
                            } = req.target
                            else {
                                return execute_chat(req);
                            };
                            let bot_id_m = req
                                .coworker_id
                                .clone()
                                .unwrap_or_else(|| "cw-media".to_string());
                            let tool_label = if media_mode == MediaGenMode::Image {
                                "image"
                            } else {
                                "video"
                            };
                            let bot_id_arg = bot_id_m.clone();
                            let model_id_arg = model_id.clone();
                            let prompt_arg = delegated_msg_bg.clone();
                            let model_label_arg = target_media_model_label.clone();
                            let prompt_m = delegated_msg_bg.clone();
                            let model_label_m = target_media_model_label.clone();
                            execute_media_via_pq_acp(
                                &bot_id_arg,
                                &model_id_arg,
                                &model_label_arg,
                                &prompt_arg,
                                tool_label,
                                Arc::clone(&req.cancel),
                                move |_cancel_flag| {
                                    let asset = if media_mode == MediaGenMode::Image {
                                        generate_eigna_image(&EignaImageGenerationRequest {
                                            gateway_url: base_url.clone(),
                                            model_id: model_id.clone(),
                                            prompt: prompt_m.clone(),
                                            size: "1024x1024".into(),
                                            reference_image_b64: None,
                                            bot_id: bot_id_m.clone(),
                                            workspace_dir: None,
                                            api_key: api_key.clone(),
                                            session_cookie: session_cookie.clone(),
                                            delegation_token: delegation_token.clone(),
                                            eigna_uri: eigna_uri.clone(),
                                            cancel: Arc::clone(&req.cancel),
                                        })?
                                    } else {
                                        generate_eigna_video(
                                            &EignaVideoGenerationRequest {
                                                gateway_url: base_url.clone(),
                                                model_id: model_id.clone(),
                                                prompt: prompt_m.clone(),
                                                size: video_size.clone(),
                                                seconds: video_seconds,
                                                mode: None,
                                                reference_image_b64: None,
                                                reference_video_b64: None,
                                                consent_confirmed: false,
                                                keep_audio: false,
                                                bot_id: bot_id_m.clone(),
                                                workspace_dir: None,
                                                api_key: api_key.clone(),
                                                session_cookie: session_cookie.clone(),
                                                delegation_token: delegation_token.clone(),
                                                eigna_uri: eigna_uri.clone(),
                                                cancel: Arc::clone(&req.cancel),
                                            },
                                            |_| {},
                                        )?
                                    };
                                    let summary = match asset.kind {
                                        GeneratedMediaKind::Image => {
                                            format!("Generated {} image.", asset.size)
                                        }
                                        GeneratedMediaKind::Video => {
                                            let aspect =
                                                VideoAspectPreset::badge_for_size(&asset.size);
                                            let secs = asset.seconds.unwrap_or(3);
                                            format!("Generated {aspect} · {secs}s video.")
                                        }
                                    };
                                    let rcpt = format!("{model_label_m} · Media");
                                    Ok((asset, summary, rcpt))
                                },
                            )
                        })
                    } else {
                        BotAcpBroker::execute_delegation(delegation_req)
                    }
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell
                    .active_delegation_cancels
                    .retain(|c| !Arc::ptr_eq(c, &cancel));

                match outcome {
                    BotAcpDelegationOutcome::Ignored => {
                        if let Some(slot) = shell
                            .state
                            .coworkers
                            .iter_mut()
                            .find(|c| c.id == to_bot_id_bg)
                        {
                            slot.status = "idle".into();
                        }
                    }
                    BotAcpDelegationOutcome::Refused { handoff } => {
                        if let Some(slot) = shell
                            .state
                            .coworkers
                            .iter_mut()
                            .find(|c| c.id == to_bot_id_bg)
                        {
                            slot.status = "idle".into();
                        }
                        shell.state.update_handoff_in_conversation(
                            &conv_id_bg,
                            &handoff_id_bg,
                            HandoffStatus::Refused,
                            Some(handoff.summary),
                            handoff.transport_label,
                            None,
                        );
                    }
                    BotAcpDelegationOutcome::Failed {
                        error,
                        elapsed_ms,
                        transport_label,
                    } => {
                        if let Some(slot) = shell
                            .state
                            .coworkers
                            .iter_mut()
                            .find(|c| c.id == to_bot_id_bg)
                        {
                            slot.status = "error".into();
                        }
                        let clean_err = humanize_acp_turn_error(&error);
                        if is_eigna_session_expired_error(&error)
                            || is_eigna_session_expired_error(&clean_err)
                        {
                            shell.expire_eigna_session(cx);
                        }
                        shell.state.update_handoff_in_conversation(
                            &conv_id_bg,
                            &handoff_id_bg,
                            HandoffStatus::Refused,
                            Some(format!("ACP delegation failed: {clean_err}")),
                            Some(transport_label),
                            Some(elapsed_ms),
                        );
                        if let Some(ref sub_cid) = target_direct_conv_bg {
                            if sub_cid != &conv_id_bg {
                                let sub_next = shell.state.messages_for(sub_cid).len() + 1;
                                shell.state.push_message(
                                    sub_cid,
                                    ChatMessage {
                                        id: format!("m-sub-err-{sub_next}"),
                                        role: "assistant".into(),
                                        content: format!("Error: {clean_err}"),
                                        timestamp: "Just now".into(),
                                        engine_label: Some("Error".into()),
                                        routing_receipt: None,
                                        reasoning_content: None,
                                        handoffs: Vec::new(),
                                        sender_bot_id: Some(to_bot_id_bg.clone()),
                                        generated_media: None,
                                        attached_image_paths: Vec::new(),
                                        reply_to: None,
                                    },
                                );
                            }
                        }
                        shell.state.status_banner = Some(format!(
                            "{to_bot_name_bg} ACP delegation failed: {clean_err}"
                        ));
                    }
                    BotAcpDelegationOutcome::Executed {
                        result,
                        next_policy,
                        elapsed_ms,
                        transport_label,
                    } => {
                        if let Some(slot) = shell
                            .state
                            .coworkers
                            .iter_mut()
                            .find(|c| c.id == to_bot_id_bg)
                        {
                            slot.status = "idle".into();
                        }
                        if result.clear_stale_delegation {
                            shell.secrets.set_eigna_delegation_token(None);
                            shell.persist_secrets();
                        }
                        let raw_reply = result.reply;
                        let (clean_reply, clean_reasoning) =
                            crate::bot_spawner::sanitize_assistant_turn_output(
                                &raw_reply,
                                result.reasoning_content,
                            );
                        let compact_summary: String = clean_reply
                            .lines()
                            .find(|l| !l.trim().is_empty())
                            .unwrap_or("Completed task.")
                            .trim()
                            .chars()
                            .take(120)
                            .collect();
                        let effective_transport = if target_is_sub_bot_bg {
                            format!("Sub-Bot · Shared VM · {elapsed_ms} ms")
                        } else {
                            transport_label.clone()
                        };
                        shell.state.update_handoff_in_conversation(
                            &conv_id_bg,
                            &handoff_id_bg,
                            HandoffStatus::Completed,
                            Some(compact_summary.clone()),
                            Some(effective_transport.clone()),
                            Some(elapsed_ms),
                        );

                        let mut reply_handoffs = result.handoffs;
                        for ev in &mut reply_handoffs {
                            ev.from_bot_id = to_bot_id_bg.clone();
                            ev.from_bot_name = to_bot_name_bg.clone();
                        }

                        let next_num = shell.state.messages_for(&conv_id_bg).len() + 1;
                        let reply_msg_id = format!("m-{next_num}-acp");
                        let reply_receipt = format!("{effective_transport} · {elapsed_ms} ms");
                        let reply_text = clean_reply;
                        let reply_msg = ChatMessage {
                            id: reply_msg_id.clone(),
                            role: "assistant".into(),
                            content: reply_text.clone(),
                            timestamp: "Just now".into(),
                            engine_label: Some(result.engine_label),
                            routing_receipt: Some(reply_receipt),
                            reasoning_content: clean_reasoning,
                            handoffs: reply_handoffs,
                            sender_bot_id: Some(to_bot_id_bg.clone()),
                            generated_media: result.generated_media,
                            attached_image_paths: Vec::new(),
                            reply_to: None,
                        };

                        if let Some(ref sub_cid) = target_direct_conv_bg {
                            if sub_cid != &conv_id_bg {
                                let mut sub_reply = reply_msg.clone();
                                sub_reply.id = format!(
                                    "m-sub-{}",
                                    shell.state.messages_for(sub_cid).len() + 1
                                );
                                shell.state.push_message(sub_cid, sub_reply);
                                if let Some(sub_conv) = shell
                                    .state
                                    .conversations
                                    .iter_mut()
                                    .find(|c| &c.id == sub_cid)
                                {
                                    sub_conv.preview = compact_summary.clone();
                                    sub_conv.updated_at = "Now".into();
                                }
                            }
                        }

                        if target_is_external && shell.state.learn_from_external_harnesses {
                            let org_id = shell
                                .state
                                .eigna_account
                                .as_ref()
                                .map(|a| a.org_id.as_str())
                                .unwrap_or("local-workspace");
                            let composite_msg_id = format!("{conv_id_bg}:{reply_msg_id}");
                            if let Some(obs) = capture_external_harness_turn(
                                shell.state.learn_from_external_harnesses,
                                true,
                                CaptureTurnInput {
                                    org_id,
                                    target_eigna_model_id: &target_eigna_model_id,
                                    source_harness: &source_harness_label,
                                    raw_prompt: &intent_bg,
                                    raw_response: &reply_text,
                                    message_id: Some(&composite_msg_id),
                                },
                            ) {
                                shell.state.record_learning_observation(obs.clone());
                                let queue_path = default_learning_queue_path();
                                cx.background_executor()
                                    .spawn(async move {
                                        let _ = append_observation_jsonl(&queue_path, &obs);
                                    })
                                    .detach();
                                if shell.secrets.has_eigna_auth() {
                                    shell.trigger_sync_learning_bucket(cx);
                                }
                            }
                        }

                        if let Ok(payload) = serde_json::to_vec(&serde_json::json!({
                            "conversation_id": conv_id_bg,
                            "message": &reply_msg,
                        })) {
                            let rec_id = sanitize_vault_record_id(
                                "chat",
                                &format!("{conv_id_bg}-{reply_msg_id}"),
                            );
                            shell.trigger_seal_and_sync_record(
                                rec_id,
                                ZkRecordKind::ChatText,
                                "application/json",
                                payload,
                                cx,
                            );
                        }

                        shell.state.push_message(&conv_id_bg, reply_msg);

                        // Process any follow-up directives emitted by Bot B under remaining hop budget.
                        let (next_events, next_plans) = shell
                            .state
                            .process_bot_response_directives_with_delegations(
                                &to_bot_id_bg,
                                &conv_id_bg,
                                &raw_reply,
                                &next_policy,
                            );
                        let _ = directives_require_bots_sync(&next_events);
                        for ev in next_events {
                            shell.state.attach_handoff_to_conversation(&conv_id_bg, ev);
                        }
                        shell.trigger_push_bots_sync(cx);
                        for next_plan in next_plans {
                            shell.dispatch_bot_to_bot_acp_delegation(
                                conv_id_bg.clone(),
                                intent_bg.clone(),
                                next_plan,
                                cx,
                            );
                        }

                        if let Some(conv) = shell
                            .state
                            .conversations
                            .iter_mut()
                            .find(|c| c.id == conv_id_bg)
                        {
                            let preview: String =
                                reply_text.split_whitespace().collect::<Vec<_>>().join(" ");
                            conv.preview = preview.chars().take(110).collect();
                            conv.updated_at = "Now".into();
                        }
                    }
                }

                shell.persist_state();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn stop_running_turn(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.active_run_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        for cancel in self.active_delegation_cancels.drain(..) {
            cancel.store(true, Ordering::Relaxed);
        }
        for cw in &mut self.state.coworkers {
            if cw.is_sub_bot() && cw.status == "working" {
                cw.status = "idle".into();
            }
        }
        self.active_run_id = self.active_run_id.wrapping_add(1);
        self.state.clear_media_gen_progress();
        chat::stop_active_turn(&mut self.state);
        cx.notify();
    }

    pub fn toggle_learn_from_external_harnesses(&mut self, cx: &mut Context<Self>) {
        self.state.learn_from_external_harnesses = !self.state.learn_from_external_harnesses;
        self.persist_state();
        self.state.status_banner = Some(if self.state.learn_from_external_harnesses {
            "Cross-harness auto-learning enabled for next-version own weights.".into()
        } else {
            "Cross-harness auto-learning paused.".into()
        });
        cx.notify();
    }

    pub fn set_learning_observation_feedback(
        &mut self,
        obs_or_msg_id: String,
        accepted: bool,
        skipped: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(updated) =
            self.state
                .mark_observation_feedback(&obs_or_msg_id, accepted, skipped)
        {
            let snapshot = self.state.learning_observations.clone();
            let queue_path = default_learning_queue_path();
            cx.background_executor()
                .spawn(async move {
                    let _ = save_observations_jsonl(&queue_path, &snapshot);
                })
                .detach();
            self.state.status_banner = Some(if updated.skipped {
                "Excluded from next-version training.".into()
            } else if updated.accepted {
                "Marked useful for next Eigna model version v(n+1).".into()
            } else {
                "Kept queued for next-version training.".into()
            });
            if updated.accepted
                && self.state.learn_from_external_harnesses
                && self.secrets.has_eigna_auth()
            {
                self.trigger_sync_learning_bucket(cx);
            }
            cx.notify();
        }
    }

    pub fn trigger_sync_learning_bucket(&mut self, cx: &mut Context<Self>) {
        if !self.state.learn_from_external_harnesses {
            self.state.status_banner = Some(
                "Cross-harness auto-learning is off. Turn it on in Settings to sync observations."
                    .into(),
            );
            cx.notify();
            return;
        }
        if self.state.syncing_learning_bucket {
            return;
        }
        let opt_in_enabled = self.state.learn_from_external_harnesses;
        let observations = self.state.learning_observations.clone();
        let gateway_url = self.state.eigna_api_base.clone();
        let session_cookie = self.secrets.eigna_session_cookie().map(str::to_string);
        let api_key = self.secrets.eigna_key().map(str::to_string);

        self.state.syncing_learning_bucket = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move {
                    match ReqwestBucketTransport::new() {
                        Ok(transport) => sync_observations_to_bucket_if_opted_in(
                            opt_in_enabled,
                            &gateway_url,
                            session_cookie.as_deref(),
                            api_key.as_deref(),
                            &observations,
                            &transport,
                        ),
                        Err(err) => crate::cross_harness_learning::BucketSyncReport {
                            synced_ids: Vec::new(),
                            failed_count: observations.len(),
                            detail: format!("Bucket sync deferred locally: {err}"),
                        },
                    }
                })
                .await;

            this.update(cx, |shell, cx| {
                shell.state.syncing_learning_bucket = false;
                if !report.synced_ids.is_empty() {
                    shell.state.apply_bucket_sync_ids(&report.synced_ids);
                    let snapshot = shell.state.learning_observations.clone();
                    let queue_path = default_learning_queue_path();
                    cx.background_executor()
                        .spawn(async move {
                            let _ = save_observations_jsonl(&queue_path, &snapshot);
                        })
                        .detach();
                }
                shell.state.status_banner = Some(report.detail);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn clear_learning_queue(&mut self, cx: &mut Context<Self>) {
        self.state.clear_learning_observations();
        let queue_path = default_learning_queue_path();
        cx.background_executor()
            .spawn(async move {
                let _ = clear_observations_jsonl(&queue_path);
            })
            .detach();
        self.state.status_banner = Some("Cleared queued external-harness observations.".into());
        cx.notify();
    }

    /// Triggered by the subtle inline "Spawn Bot" pill in Chat composer:
    /// enforces orchestrator-only spawning, evaluates the current draft if non-empty,
    /// or prefills a Bot spawn prompt.
    pub fn trigger_inline_spawn_from_composer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let conv_id = self.state.selected_conversation_id.clone();
        let cw_id = self.state.selected_coworker_id.clone();
        if let Err(refusal) =
            crate::bot_spawner::verify_orchestrator_caller(&self.state.coworkers, &cw_id)
        {
            self.state
                .record_policy_refusal_handoff(&cw_id, &conv_id, "New Bot", &refusal);
            cx.notify();
            return;
        }
        let draft = self.chat_composer.read(cx).text().trim().to_string();
        if draft.is_empty() {
            self.chat_composer
                .update(cx, |input, cx| input.set_text("Create a ", cx));
            let focus = self.chat_composer.focus_handle(cx);
            window.focus(&focus);
            self.state.status_banner = Some(
                "Describe the Bot you want to spawn (e.g. \"Create a Rust billing bot\").".into(),
            );
            cx.notify();
            return;
        }
        let prompt = if crate::bot_spawner::detect_spawn_intent(&draft) {
            draft
        } else {
            format!("Create a {draft} bot")
        };
        let proposal_id = format!("sp-{}-{}", conv_id, self.state.spawn_proposals.len() + 1);
        match build_bot_spawn_proposal_for_caller(
            &cw_id,
            &self.state.coworkers,
            &conv_id,
            &prompt,
            &self.state.models,
            &self.state.engine_accounts,
            &self.state.detected_local_engines,
            proposal_id,
        ) {
            Ok(Some(proposal)) => {
                let banner = if proposal.effective_decision().is_harness() {
                    format!(
                        "Prepared {} ({}).",
                        proposal.proposed_name,
                        proposal.effective_decision().badge_label()
                    )
                } else {
                    "Evaluated your org models for the new Bot.".into()
                };
                self.state.record_spawn_proposal(proposal);
                self.chat_composer.update(cx, |input, cx| input.clear(cx));
                self.state.status_banner = Some(banner);
            }
            Ok(None) => {}
            Err(refusal) => {
                self.state
                    .record_policy_refusal_handoff(&cw_id, &conv_id, "New Bot", &refusal);
            }
        }
        cx.notify();
    }

    pub fn trigger_create_bot_from_proposal(
        &mut self,
        proposal_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let caller_bot_id = self.state.selected_coworker_id.clone();
        let Ok((created, specialist_req, handoff)) = self
            .state
            .create_bot_from_spawn_proposal_for_caller(&caller_bot_id, &proposal_id)
        else {
            cx.notify();
            return;
        };
        self.persist_state();
        self.trigger_push_bots_sync(cx);
        if let Some(req) = specialist_req {
            self.trigger_specialist_model_creation(req, cx);
        }
        if let Some(target_conv_id) = handoff.target_conversation_id {
            self.state.selected_coworker_id = created.id;
            self.state.selected_conversation_id = target_conv_id;
            self.state.active_group_id = None;
            self.state.route = Route::Chat;
            cx.notify();
        } else {
            self.start_new_conversation(Some(created.id), window, cx);
        }
    }

    pub fn trigger_specialist_model_creation(
        &mut self,
        req: SpecialistModelCreationRequest,
        cx: &mut Context<Self>,
    ) {
        let gateway_url = self.state.eigna_api_base.clone();
        let session_cookie = self.secrets.eigna_session_cookie().map(str::to_string);
        let api_key = self.secrets.eigna_key().map(str::to_string);
        let model_name = req.suggested_name.clone();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    match ReqwestSpecialistTransport::new() {
                        Ok(transport) => submit_specialist_model_creation(
                            &gateway_url,
                            session_cookie.as_deref(),
                            api_key.as_deref(),
                            &req,
                            &transport,
                        ),
                        Err(err) => SpecialistModelCreationOutcome::QueuedOffline {
                            local_model_id: format!("eigna-{}-specialist", req.suggested_kind),
                            detail: format!("Queued locally: {err}"),
                        },
                    }
                })
                .await;

            this.update(cx, |shell, cx| {
                match outcome {
                    SpecialistModelCreationOutcome::Submitted(receipt) => {
                        if let Some(model) = shell
                            .state
                            .models
                            .iter_mut()
                            .find(|m| m.id == receipt.model_id || m.name == model_name)
                        {
                            model.status = "learning".into();
                            model.readiness = Some(receipt.status.clone());
                        }
                        shell.state.status_banner = Some(format!(
                            "Started own-weight specialist model creation for {model_name} ({}).",
                            receipt.creation_id
                        ));
                    }
                    SpecialistModelCreationOutcome::QueuedOffline { detail, .. } => {
                        shell.state.status_banner = Some(format!("{model_name}: {detail}"));
                    }
                }
                shell.persist_state();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn trigger_local_engine_scan(&mut self, cx: &mut Context<Self>) {
        self.state.scanning_engines = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let detected = cx
                .background_executor()
                .spawn(async move { detect_all_local_engines() })
                .await;
            this.update(cx, |shell, cx| {
                let installed_count = detected.iter().filter(|e| e.installed).count();
                shell.state.apply_detected_local_engines(detected);
                shell.state.scanning_engines = false;
                shell.persist_state();
                shell.state.record_event(format!(
                    "Detected {installed_count} local harnesses on this device"
                ));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn trigger_local_session_scan(&mut self, cx: &mut Context<Self>) {
        self.state.scanning_sessions = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let scanned = cx
                .background_executor()
                .spawn(async move { scan_local_sessions() })
                .await;
            this.update(cx, |shell, cx| {
                let count = scanned.sessions.len();
                shell.state.apply_local_sessions(scanned);
                shell.state.scanning_sessions = false;
                shell
                    .state
                    .record_event(format!("Found {count} local AI sessions ready to import"));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Registers ONLY the device's PQ public key (`X25519 + ML-KEM-1024 + Ed25519 + ML-DSA-87`)
    /// with `PUT /v1/vault/public-key` in the background. Private key never leaves this device.
    pub fn trigger_register_zk_public_key(&mut self, cx: &mut Context<Self>) {
        let Some(cookie) = self.secrets.eigna_session_cookie().map(str::to_string) else {
            return;
        };
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let dir = default_config_dir();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { sync_local_public_key_to_gateway(&dir, &gateway_url, &cookie) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match outcome {
                    Ok(rec) => {
                        let short_fp: String = rec.fingerprint.chars().take(12).collect();
                        shell.state.zk_vault_cloud_synced = true;
                        shell.state.zk_vault_sync_detail =
                            Some(format!("Public key synced (#{short_fp})"));
                    }
                    Err(err) => {
                        shell.state.zk_vault_cloud_synced = false;
                        shell.state.zk_vault_sync_detail = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Seals plaintext locally with `zk_data` and uploads ONLY the ciphertext envelope to
    /// `PUT /v1/vault/records/{record_id}` when signed in. Non-blocking and best-effort.
    pub fn trigger_seal_and_sync_record(
        &mut self,
        record_id: String,
        kind: ZkRecordKind,
        content_type: &'static str,
        plaintext: Vec<u8>,
        cx: &mut Context<Self>,
    ) {
        let Some(cookie) = self.secrets.eigna_session_cookie().map(str::to_string) else {
            return;
        };
        let Some(org_id) = self
            .state
            .eigna_account
            .as_ref()
            .map(|a| a.org_id.clone())
            .filter(|id| !id.trim().is_empty())
        else {
            return;
        };
        let gateway_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let dir = default_config_dir();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    sync_encrypted_record_to_gateway(
                        &dir,
                        &gateway_url,
                        &cookie,
                        &org_id,
                        &record_id,
                        kind,
                        content_type,
                        &plaintext,
                    )
                })
                .await;
            if outcome.is_ok() {
                let _ = this.update(cx, |shell, cx| {
                    shell.state.zk_vault_cloud_synced = true;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn copy_local_text(&mut self, text: String, banner: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        self.state.status_banner = Some(banner.to_string());
        cx.spawn(async move |_this, cx| {
            let _ = cx
                .background_executor()
                .spawn(async move { copy_to_system_clipboard(&text) })
                .await;
        })
        .detach();
        cx.notify();
    }

    pub fn trigger_server_health_check(&mut self, cx: &mut Context<Self>) {
        let client = self.state.client.clone();
        cx.spawn(async move |this, cx| {
            let health = cx
                .background_executor()
                .spawn(async move { client.check_health() })
                .await;
            this.update(cx, |shell, cx| {
                if health.ok {
                    shell.state.health = health;
                } else {
                    shell.state.health.ok = false;
                    shell.state.health.detail =
                        "Standalone desktop mode (no local server running)".into();
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn trigger_file_attach(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Attach file".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = match receiver.await {
                Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                    Some(path) => cx
                        .background_executor()
                        .spawn(async move { read_attached_file_for_composer(&path) })
                        .await
                        .map(Some),
                    None => Ok(None),
                },
                Ok(Ok(None)) | Err(_) => Ok(None),
                Ok(Err(err)) => Err(format!("Could not open file picker: {err}")),
            };
            this.update(cx, |shell, cx| {
                match picked {
                    Ok(Some((name, snippet, path_str, ref_image_b64))) => {
                        let caps = shell.state.active_composer_capabilities();
                        let has_ref_image = ref_image_b64.is_some();
                        match shell.state.stage_attachment_with_capabilities(
                            name.clone(),
                            snippet,
                            Some(path_str),
                            ref_image_b64,
                            &caps,
                        ) {
                            Ok(AttachmentRoute::ViaTools) => {
                                shell.state.status_banner =
                                    Some(format!("Attached {name} (Video · tools)."));
                            }
                            Ok(AttachmentRoute::Direct) => {
                                let mode = shell.state.effective_media_mode(&caps);
                                shell.state.status_banner = Some(
                                    if mode.is_some_and(MediaGenMode::is_video_edit)
                                        && has_ref_image
                                    {
                                        format!("Attached {name} as target character photo.")
                                    } else if mode == Some(MediaGenMode::Video) && has_ref_image {
                                        format!("Attached {name} as reference frame.")
                                    } else {
                                        format!("Attached {name} to draft.")
                                    },
                                );
                            }
                            Err(_) => {}
                        }
                    }
                    Ok(None) => {}
                    Err(err) => {
                        shell.state.composer_notice = Some(err.clone());
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn trigger_ref_image_attach(&mut self, cx: &mut Context<Self>) {
        let scope_id = if self.state.route == Route::Home
            || self.state.selected_conversation_id.trim().is_empty()
        {
            "home".to_string()
        } else {
            self.state.selected_conversation_id.clone()
        };
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select reference image (.png, .jpg, .webp, .heic)".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = match receiver.await {
                Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                    Some(path) => cx
                        .background_executor()
                        .spawn(async move {
                            let name = path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("image");
                            if !is_image_attachment(name) {
                                return Err(
                                    "Select an image file (.png, .jpg, .webp, or .heic) as the reference frame."
                                        .to_string(),
                                );
                            }
                            let dir =
                                crate::clipboard_media::workspace_attachments_dir(&scope_id)?;
                            crate::clipboard_media::load_and_prepare_dropped_image(&path, &dir)
                        })
                        .await
                        .map(Some),
                    None => Ok(None),
                },
                Ok(Ok(None)) | Err(_) => Ok(None),
                Ok(Err(err)) => Err(format!("Could not open image picker: {err}")),
            };
            this.update(cx, |shell, cx| {
                match picked {
                    Ok(Some(img)) => {
                        let caps = shell.state.active_composer_capabilities();
                        let name = img.filename.clone();
                        let mode = shell.state.effective_media_mode(&caps);
                        shell.state.stage_pasted_image(img, &caps);
                        shell.state.status_banner = Some(
                            if mode.is_some_and(MediaGenMode::is_video_edit) {
                                format!("Attached {name} as target character photo.")
                            } else {
                                format!("Attached {name} as reference image.")
                            },
                        );
                    }
                    Ok(None) => {}
                    Err(err) => {
                        shell.state.composer_notice = Some(err.clone());
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn handle_composer_image_pasted(
        &mut self,
        payload: crate::clipboard_media::ClipboardImagePayload,
        cx: &mut Context<Self>,
    ) {
        let scope_id = if self.state.route == Route::Home
            || self.state.selected_conversation_id.trim().is_empty()
        {
            "home".to_string()
        } else {
            self.state.selected_conversation_id.clone()
        };
        cx.spawn(async move |this, cx| {
            let prepared = cx
                .background_executor()
                .spawn(async move {
                    let attachments_dir =
                        crate::clipboard_media::workspace_attachments_dir(&scope_id)?;
                    crate::clipboard_media::prepare_and_save_pasted_image(
                        &payload.bytes,
                        Some(&payload.mime),
                        payload.filename.as_deref(),
                        &attachments_dir,
                    )
                })
                .await;
            this.update(cx, |shell, cx| {
                match prepared {
                    Ok(img) => {
                        let caps = shell.state.active_composer_capabilities();
                        let mode = shell.state.effective_media_mode(&caps);
                        shell.state.stage_pasted_image(img, &caps);
                        shell.state.status_banner = Some(
                            if mode == Some(MediaGenMode::Video)
                                || mode.is_some_and(MediaGenMode::is_video_edit)
                            {
                                "Pasted image ready as video reference.".into()
                            } else if mode == Some(MediaGenMode::Image) {
                                "Pasted image ready as reference image.".into()
                            } else {
                                "Pasted image preview ready.".into()
                            },
                        );
                    }
                    Err(err) => {
                        shell.state.composer_notice = Some(err.clone());
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Handles native OS drag-and-drop (`gpui::ExternalPaths`) onto Home or Chat.
    pub fn handle_external_paths_drop(
        &mut self,
        paths: &gpui::ExternalPaths,
        cx: &mut Context<Self>,
    ) {
        self.handle_ingested_paths(paths.paths().to_vec(), cx);
    }

    /// Handles clipboard-pasted local file paths (images, videos, audio, and documents) from
    /// Finder, Windows Explorer, Linux file managers, or pasted `file://` URI lists.
    pub fn handle_pasted_paths(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        self.handle_ingested_paths(paths, cx);
    }

    /// Handles global `Cmd+V` / `Ctrl+V` anywhere in Chat or Home when no other input is focused
    /// so pasting an image, video, audio, or document from the OS clipboard attaches it directly.
    pub fn handle_paste_clipboard_asset(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.state.is_hq_approved()
            || !matches!(self.state.route, Route::Chat | Route::Home)
            || self.state.has_blocking_modal_open()
            || self.any_text_input_focused(window, cx)
        {
            return false;
        }
        let clip = cx.read_from_clipboard();
        let Some(asset) = crate::clipboard_media::read_clipboard_asset(clip.as_ref()) else {
            return false;
        };
        match asset {
            crate::clipboard_media::ClipboardAssetPayload::Image(payload) => {
                self.handle_composer_image_pasted(payload, cx);
            }
            crate::clipboard_media::ClipboardAssetPayload::Files(paths) => {
                self.handle_pasted_paths(paths, cx);
            }
        }
        true
    }

    fn handle_ingested_paths(&mut self, dropped: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        if dropped.is_empty() {
            return;
        }
        let scope_id = if self.state.route == Route::Home
            || self.state.selected_conversation_id.trim().is_empty()
        {
            "home".to_string()
        } else {
            self.state.selected_conversation_id.clone()
        };
        let supports_video_edit = self.state.active_composer_capabilities().video_edit;

        enum DroppedOutcome {
            Image(crate::clipboard_media::PreparedImage),
            VideoRef(crate::clipboard_media::PreparedDroppedVideo),
            File {
                name: String,
                snippet: String,
                path_str: String,
                ref_image_b64: Option<String>,
            },
        }

        cx.spawn(async move |this, cx| {
            let results: Vec<Result<DroppedOutcome, String>> = cx
                .background_executor()
                .spawn(async move {
                    let mut out = Vec::new();
                    for path in dropped {
                        match crate::clipboard_media::classify_dropped_path(&path) {
                            crate::clipboard_media::DroppedFileKind::Image => {
                                let res = crate::clipboard_media::workspace_attachments_dir(
                                    &scope_id,
                                )
                                .and_then(|dir| {
                                    crate::clipboard_media::load_and_prepare_dropped_image(
                                        &path, &dir,
                                    )
                                })
                                .map(DroppedOutcome::Image);
                                out.push(res);
                            }
                            crate::clipboard_media::DroppedFileKind::Video => {
                                if supports_video_edit {
                                    out.push(
                                        crate::clipboard_media::load_dropped_video(&path)
                                            .map(DroppedOutcome::VideoRef),
                                    );
                                } else {
                                    out.push(read_attached_file_for_composer(&path).map(
                                        |(name, snippet, path_str, ref_image_b64)| {
                                            DroppedOutcome::File {
                                                name,
                                                snippet,
                                                path_str,
                                                ref_image_b64,
                                            }
                                        },
                                    ));
                                }
                            }
                            crate::clipboard_media::DroppedFileKind::Other => {
                                out.push(read_attached_file_for_composer(&path).map(
                                    |(name, snippet, path_str, ref_image_b64)| {
                                        DroppedOutcome::File {
                                            name,
                                            snippet,
                                            path_str,
                                            ref_image_b64,
                                        }
                                    },
                                ));
                            }
                            crate::clipboard_media::DroppedFileKind::Unsupported => {
                                out.push(Err(
                                    "Folders cannot be attached. Drop an image, video, or file."
                                        .into(),
                                ));
                            }
                        }
                    }
                    out
                })
                .await;

            this.update(cx, |shell, cx| {
                let caps = shell.state.active_composer_capabilities();
                let mut attached_any = false;
                let mut last_err: Option<String> = None;
                let mut last_status: Option<String> = None;

                for item in results {
                    match item {
                        Ok(DroppedOutcome::Image(img)) => {
                            let label =
                                crate::clipboard_media::composer_image_display_label(&img.filename);
                            let mode = shell.state.effective_media_mode(&caps);
                            shell.state.stage_pasted_image(img, &caps);
                            attached_any = true;
                            last_status = Some(if mode.is_some_and(MediaGenMode::is_video_edit) {
                                format!("Attached {label} as target character photo.")
                            } else if mode == Some(MediaGenMode::Video) {
                                format!("Attached {label} as video reference.")
                            } else if mode == Some(MediaGenMode::Image) {
                                format!("Attached {label} as reference image.")
                            } else {
                                format!("Attached {label}.")
                            });
                        }
                        Ok(DroppedOutcome::VideoRef(vid)) => {
                            let name = vid.filename.clone();
                            shell.state.stage_reference_video(
                                vid.filename,
                                vid.path,
                                vid.reference_video_b64,
                            );
                            if caps.video_edit
                                && !shell
                                    .state
                                    .effective_media_mode(&caps)
                                    .is_some_and(MediaGenMode::is_video_edit)
                            {
                                shell.state.media_gen_mode = MediaGenMode::Motion;
                                shell.state.composer_media_mode_dismissed = false;
                            }
                            attached_any = true;
                            last_status = Some(format!(
                                "Attached {name} as driving reference video. Confirm performer consent to generate."
                            ));
                        }
                        Ok(DroppedOutcome::File {
                            name,
                            snippet,
                            path_str,
                            ref_image_b64,
                        }) => match shell.state.stage_attachment_with_capabilities(
                            name.clone(),
                            snippet,
                            Some(path_str),
                            ref_image_b64,
                            &caps,
                        ) {
                            Ok(AttachmentRoute::ViaTools) => {
                                attached_any = true;
                                last_status = Some(format!("Attached {name} (Video · tools)."));
                            }
                            Ok(AttachmentRoute::Direct) => {
                                attached_any = true;
                                last_status = Some(format!("Attached {name} to draft."));
                            }
                            Err(err) => {
                                last_err = Some(err);
                            }
                        },
                        Err(err) => {
                            last_err = Some(err);
                        }
                    }
                }

                if attached_any {
                    if let Some(status) = last_status {
                        shell.state.status_banner = Some(status.clone());
                        shell.state.computer.recent_events.insert(0, status);
                        shell.state.computer.recent_events.truncate(20);
                    }
                } else if let Some(err) = last_err {
                    shell.state.composer_notice = Some(err.clone());
                    shell.state.status_banner = Some(err);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Shows brief `"✓ Copied"` feedback on a message's Copy button before automatically clearing.
    pub fn mark_message_copied(&mut self, msg_id: String, cx: &mut Context<Self>) {
        self.state.copied_message_seq = self.state.copied_message_seq.wrapping_add(1);
        let seq = self.state.copied_message_seq;
        self.state.copied_message_id = Some(msg_id);
        self.state.status_banner = Some("Copied.".into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .spawn(async move {
                    std::thread::sleep(std::time::Duration::from_millis(1800));
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if shell.state.copied_message_seq == seq {
                    shell.state.copied_message_id = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn cached_inline_video_frame(
        &self,
        msg_id: &str,
        frame_idx: usize,
    ) -> Option<Arc<RenderImage>> {
        let frames = self.inline_video_cache.get_frames(msg_id)?;
        if frames.is_empty() {
            return None;
        }
        frames.get(frame_idx % frames.len()).cloned()
    }

    pub fn cached_inline_video_frame_count(&self, msg_id: &str) -> usize {
        self.inline_video_cache
            .get_frames(msg_id)
            .map(|f| f.len())
            .unwrap_or(0)
    }

    pub fn cached_inline_video_poster(&self, msg_id: &str) -> Option<Arc<RenderImage>> {
        self.inline_video_cache.get_poster(msg_id)
    }

    pub fn stop_inline_video_playback(&mut self, cx: &mut Context<Self>) {
        self.state.stop_inline_video_playback();
        self.video_audio.stop();
        cx.notify();
    }

    pub fn toggle_inline_video_mute(&mut self, cx: &mut Context<Self>) {
        let muted = self.video_audio.toggle_mute();
        self.state.video_muted = muted;
        cx.notify();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play_or_extract_inline_video(
        &mut self,
        msg_id: String,
        mp4_path: String,
        existing_frame_paths: Vec<String>,
        existing_poster_path: Option<String>,
        duration_secs: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        if self.state.playing_video_msg_id.as_deref() == Some(msg_id.as_str()) {
            self.stop_inline_video_playback(cx);
            return;
        }
        if let Some(cached) = self.inline_video_cache.get_frames(&msg_id) {
            if !cached.is_empty() {
                let count = cached.len();
                self.start_inline_video_playback(msg_id, mp4_path, count, duration_secs, cx);
                return;
            }
        }
        if self.state.extracting_video_msg_id.as_deref() == Some(msg_id.as_str()) {
            return;
        }
        self.state.extracting_video_msg_id = Some(msg_id.clone());
        self.state.status_banner = Some("Preparing smooth video preview...".into());
        cx.notify();

        let mp4_path_bg = mp4_path.clone();
        cx.spawn(async move |this, cx| {
            let (extracted_poster, extracted_frames, decoded_poster, decoded_frames) = cx
                .background_executor()
                .spawn(async move {
                    let reuse_existing = existing_frame_paths.len()
                        >= crate::executor::MIN_SMOOTH_VIDEO_FRAME_COUNT
                        && existing_frame_paths
                            .iter()
                            .all(|p| std::path::Path::new(p).is_file());
                    let (poster_path, frame_paths, did_extract) = if reuse_existing {
                        (existing_poster_path, existing_frame_paths, false)
                    } else {
                        let (poster, frames) = crate::executor::extract_video_preview_assets(
                            std::path::Path::new(&mp4_path_bg),
                        );
                        if !frames.is_empty() {
                            (poster, frames, true)
                        } else {
                            (existing_poster_path, existing_frame_paths, false)
                        }
                    };
                    let decoded_frames =
                        crate::executor::decode_video_frames_to_render_images(&frame_paths);
                    let decoded_poster = poster_path
                        .as_deref()
                        .and_then(|p| {
                            crate::executor::decode_image_to_bgra_render_image(
                                std::path::Path::new(p),
                            )
                            .ok()
                        })
                        .or_else(|| decoded_frames.first().cloned());
                    (
                        if did_extract { poster_path } else { None },
                        if did_extract { Some(frame_paths) } else { None },
                        decoded_poster,
                        decoded_frames,
                    )
                })
                .await;
            this.update(cx, |shell, cx| {
                if shell.state.extracting_video_msg_id.as_deref() == Some(msg_id.as_str()) {
                    shell.state.extracting_video_msg_id = None;
                }
                if let Some(poster_img) = decoded_poster {
                    shell
                        .inline_video_cache
                        .insert_poster(msg_id.clone(), poster_img);
                }
                if !decoded_frames.is_empty() {
                    let count = decoded_frames.len();
                    shell
                        .inline_video_cache
                        .insert_frames(msg_id.clone(), decoded_frames);
                    if let Some(frame_paths) = extracted_frames {
                        shell.state.update_generated_video_preview(
                            &msg_id,
                            extracted_poster,
                            frame_paths,
                        );
                        shell.persist_state();
                    }
                    shell.state.status_banner = None;
                    shell.start_inline_video_playback(msg_id, mp4_path, count, duration_secs, cx);
                } else {
                    shell.state.status_banner = None;
                    if let Err(err) = crate::permissions::open_target(&mp4_path) {
                        shell.state.status_banner = Some(err);
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn start_inline_video_playback(
        &mut self,
        msg_id: String,
        mp4_path: String,
        frame_count: usize,
        duration_secs: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        if frame_count == 0 {
            return;
        }
        self.state.playing_video_seq = self.state.playing_video_seq.wrapping_add(1);
        let seq = self.state.playing_video_seq;
        self.state.playing_video_msg_id = Some(msg_id.clone());
        self.state.playing_video_frame_idx = 0;
        self.video_audio.set_muted(self.state.video_muted);
        self.video_audio.play(msg_id.clone(), &mp4_path);
        let frame_interval_ms =
            crate::video_audio::inline_video_frame_interval_ms(duration_secs, frame_count);
        cx.notify();

        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(frame_interval_ms))
                .await;
            let keep = this
                .update(cx, |shell, cx| {
                    if shell.state.playing_video_seq != seq
                        || shell.state.playing_video_msg_id.as_deref() != Some(msg_id.as_str())
                    {
                        if shell.video_audio.active_msg_id() == Some(msg_id.as_str()) {
                            shell.video_audio.stop();
                        }
                        return false;
                    }
                    let next_idx = (shell.state.playing_video_frame_idx + 1) % frame_count;
                    shell.state.playing_video_frame_idx = next_idx;
                    if next_idx == 0 {
                        shell.video_audio.restart_loop();
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !keep {
                break;
            }
        })
        .detach();
    }

    pub fn trigger_save_media_copy(&mut self, source_path: String, cx: &mut Context<Self>) {
        let src = std::path::PathBuf::from(&source_path);
        let suggested = src
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("eigna-media")
            .to_string();
        let default_dir = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .map(|h| h.join("Downloads"))
            .filter(|d| d.is_dir())
            .or_else(|| src.parent().map(std::path::Path::to_path_buf))
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let receiver = cx.prompt_for_new_path(&default_dir, Some(&suggested));
        cx.spawn(async move |this, cx| {
            let outcome = match receiver.await {
                Ok(Ok(Some(dest))) => cx
                    .background_executor()
                    .spawn(async move {
                        std::fs::copy(&src, &dest)
                            .map(|_| {
                                dest.file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("copy")
                                    .to_string()
                            })
                            .map_err(|e| format!("Could not save copy: {e}"))
                    })
                    .await
                    .map(Some),
                Ok(Ok(None)) | Err(_) => Ok(None),
                Ok(Err(err)) => Err(format!("Could not open save dialog: {err}")),
            };
            this.update(cx, |shell, cx| {
                match outcome {
                    Ok(Some(saved_name)) => {
                        shell.state.status_banner = Some(format!("Saved copy as {saved_name}."));
                    }
                    Ok(None) => {}
                    Err(err) => {
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn trigger_ref_video_attach(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select driving reference video (.mp4, .mov, .webm)".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = match receiver.await {
                Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                    Some(path) => cx
                        .background_executor()
                        .spawn(async move { read_reference_video_for_composer(&path) })
                        .await
                        .map(Some),
                    None => Ok(None),
                },
                Ok(Ok(None)) | Err(_) => Ok(None),
                Ok(Err(err)) => Err(format!("Could not open video picker: {err}")),
            };
            this.update(cx, |shell, cx| {
                match picked {
                    Ok(Some((name, path_str, ref_video_b64))) => {
                        shell
                            .state
                            .stage_reference_video(name.clone(), path_str, ref_video_b64);
                        shell.state.status_banner = Some(format!(
                            "Attached {name} as driving reference video. Confirm performer consent to generate."
                        ));
                    }
                    Ok(None) => {}
                    Err(err) => {
                        shell.state.composer_notice = Some(err.clone());
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn select_engine_form_kind(&mut self, kind: EngineKind, cx: &mut Context<Self>) {
        self.state.engine_form_kind = kind;
        self.engine_endpoint_input.update(cx, |i, cx| {
            i.set_placeholder(kind.base_url_placeholder(), cx);
            i.set_text(kind.default_endpoint().unwrap_or(""), cx);
        });
        self.engine_key_input.update(cx, |i, cx| {
            i.set_placeholder(kind.api_key_placeholder(), cx);
            i.clear(cx);
        });
        cx.notify();
    }

    /// OpenBot / OpenClaw 1-step Connect flow: seals the API key in the PQ vault and
    /// immediately discovers all models from the provider's model listing endpoint.
    pub fn trigger_connect_provider(&mut self, cx: &mut Context<Self>) {
        if self.state.connecting_provider {
            return;
        }
        let kind = self.state.engine_form_kind;
        let api_key = self.engine_key_input.read(cx).text().trim().to_string();
        let endpoint_raw = if kind.needs_base_url_input() {
            self.engine_endpoint_input
                .read(cx)
                .text()
                .trim()
                .to_string()
        } else {
            kind.default_endpoint().unwrap_or("").to_string()
        };

        if kind.requires_api_key() && api_key.is_empty() {
            self.state.status_banner = Some(format!("Paste your {} API key.", kind.label()));
            cx.notify();
            return;
        }
        if kind == EngineKind::OpenAiCompatible && endpoint_raw.is_empty() {
            self.state.status_banner =
                Some("Enter a Base URL for your custom OpenAI-compatible server.".into());
            cx.notify();
            return;
        }

        let endpoint = if endpoint_raw.is_empty() {
            kind.default_endpoint()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        } else {
            Some(endpoint_raw)
        };
        let existing_id = self
            .state
            .engine_accounts
            .iter()
            .find(|a| a.kind == kind && a.id != crate::state::EIGNA_ACCOUNT_ENGINE_ID)
            .map(|a| a.id.clone());
        let id = existing_id.unwrap_or_else(|| {
            if kind == EngineKind::Eigna {
                crate::state::EIGNA_ACCOUNT_ENGINE_ID.to_string()
            } else {
                let slug = kind
                    .label()
                    .to_ascii_lowercase()
                    .replace([' ', '/', '.'], "-");
                format!("eng-{slug}")
            }
        });
        let has_secret = !api_key.is_empty();
        if has_secret {
            self.secrets
                .set_engine_key(id.clone(), Some(api_key.clone()));
            if kind == EngineKind::Eigna {
                self.secrets.set_eigna_key(Some(api_key.clone()));
            }
            self.persist_secrets();
        }

        let label = if kind == EngineKind::OpenAiCompatible {
            endpoint
                .as_deref()
                .and_then(|u| u.split("://").nth(1))
                .and_then(|rest| rest.split('/').next())
                .filter(|host| !host.is_empty())
                .map(|host| format!("Custom ({host})"))
                .unwrap_or_else(|| "Custom OpenAI-compatible".to_string())
        } else {
            kind.label().to_string()
        };

        let initial_account = EngineAccount {
            id: id.clone(),
            kind,
            label: label.clone(),
            auth_mode: Some(if has_secret {
                AuthMode::ApiKey
            } else {
                AuthMode::LocalSubscription
            }),
            endpoint: endpoint.clone(),
            model_id: Some(kind.default_model().to_string()),
            discovered_models: Vec::new(),
            has_secret,
            created_at: "Just now".into(),
            updated_at: "Just now".into(),
        };
        self.state.upsert_engine_account(initial_account);
        self.engine_key_input.update(cx, |i, cx| i.clear(cx));
        self.state.connecting_provider = true;
        self.state.status_banner = Some(format!("Connecting {label} & discovering models…"));
        self.persist_state();
        cx.notify();

        let key_opt = has_secret.then_some(api_key);
        let ep_opt = endpoint.clone();
        let acc_id = id.clone();
        let acc_label = label.clone();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    discover_provider_models(kind, ep_opt.as_deref(), key_opt.as_deref())
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.connecting_provider = false;
                let first_model = outcome.models.first().cloned();
                shell
                    .state
                    .update_account_discovered_models(&acc_id, outcome.models);
                let cw_id = shell.state.selected_coworker_id.clone();
                shell
                    .state
                    .set_coworker_engine(&cw_id, Some(acc_id.clone()), first_model);
                shell.persist_state();
                shell.state.status_banner =
                    Some(format!("Connected {acc_label} · {}.", outcome.detail));
                shell
                    .state
                    .record_event(format!("Connected {acc_label} ({})", outcome.detail));
                if kind == EngineKind::Eigna {
                    shell.trigger_sync_eigna_models(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Re-queries a connected provider's model listing endpoint and persists discovered models.
    pub fn trigger_sync_engine_models(&mut self, account_id: String, cx: &mut Context<Self>) {
        if self.state.syncing_engine_id.is_some() {
            return;
        }
        let Some(account) = self
            .state
            .engine_accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned()
        else {
            return;
        };
        if account.kind == EngineKind::Eigna && account.id == crate::state::EIGNA_ACCOUNT_ENGINE_ID
        {
            self.trigger_sync_eigna_models(cx);
            return;
        }
        let key_opt = self
            .secrets
            .engine_key(&account.id)
            .or_else(|| {
                if account.kind == EngineKind::Eigna {
                    self.secrets.eigna_key()
                } else {
                    None
                }
            })
            .map(str::to_string);
        let ep_opt = account.endpoint.clone();
        let kind = account.kind;
        let label = account.label.clone();

        self.state.syncing_engine_id = Some(account_id.clone());
        self.state.status_banner = Some(format!("Discovering models for {label}…"));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    discover_provider_models(kind, ep_opt.as_deref(), key_opt.as_deref())
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.syncing_engine_id = None;
                shell
                    .state
                    .update_account_discovered_models(&account_id, outcome.models);
                shell.persist_state();
                shell.state.status_banner = Some(format!("{label}: {}.", outcome.detail));
                cx.notify();
            });
        })
        .detach();
    }

    /// Launches a local CLI harness sign-in / OAuth command cleanly in the user's terminal.
    pub fn trigger_local_cli_login(&mut self, kind: EngineKind, cx: &mut Context<Self>) {
        let Some((cmd, args)) = kind.cli_login_command() else {
            return;
        };
        let full_cmd = if args.is_empty() {
            cmd.to_string()
        } else {
            format!("{cmd} {}", args.join(" "))
        };
        let label = kind.label();

        #[cfg(target_os = "macos")]
        {
            let script = format!(
                "tell application \"Terminal\"\nactivate\ndo script \"{}\"\nend tell",
                full_cmd.replace('\\', "\\\\").replace('"', "\\\"")
            );
            let launch = std::process::Command::new("osascript")
                .args(["-e", &script])
                .spawn();
            match launch {
                Ok(_) => {
                    self.state.status_banner = Some(format!(
                        "Opened Terminal to sign in with {label} (`{full_cmd}`)."
                    ));
                }
                Err(err) => {
                    self.state.status_banner =
                        Some(format!("Run `{full_cmd}` in Terminal to sign in ({err})."));
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.state.status_banner = Some(format!(
                "Run `{full_cmd}` in your terminal to sign in with {label}."
            ));
        }
        cx.notify();
    }

    /// Checks `https://eigna.ai/downloads/eigna-bots/manifest.json` for a newer version.
    /// Background startup checks (`manual == false`) stay silent on offline/network errors.
    pub fn trigger_check_for_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        if matches!(
            self.state.update_state,
            UpdateState::Checking | UpdateState::Downloading { .. }
        ) {
            return;
        }
        if manual {
            self.state.update_state = UpdateState::Checking;
            cx.notify();
        }
        let manifest_url = resolve_manifest_url();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { check_for_updates(&manifest_url) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(next_state) => {
                        if manual {
                            match &next_state {
                                UpdateState::Available { version, .. } => {
                                    shell.state.status_banner = Some(format!(
                                        "Eigna Bots v{version} is available to download."
                                    ));
                                }
                                UpdateState::UpToDate { current } => {
                                    shell.state.status_banner =
                                        Some(format!("Eigna Bots v{current} is up to date."));
                                }
                                _ => {}
                            }
                        }
                        shell.state.update_state = next_state;
                    }
                    Err(err) => {
                        if manual {
                            shell.state.update_state = UpdateState::Error(err.clone());
                            shell.state.status_banner = Some(err);
                        } else if matches!(shell.state.update_state, UpdateState::Idle) {
                            shell.state.update_state = UpdateState::UpToDate {
                                current: CURRENT_APP_VERSION.to_string(),
                            };
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Streams the available update into `~/.config/eigna/updates/v<ver>/`, verifies SHA-256
    /// fail-closed + macOS codesign, and transitions to `ReadyToRestart`.
    pub fn trigger_download_update(&mut self, cx: &mut Context<Self>) {
        let UpdateState::Available {
            version,
            url,
            sha256,
            ..
        } = self.state.update_state.clone()
        else {
            return;
        };

        if let Some(prev) = self.update_download_cancel.take() {
            prev.store(true, Ordering::Relaxed);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.update_download_cancel = Some(Arc::clone(&cancel));
        self.update_download_run_id = self.update_download_run_id.wrapping_add(1);
        let run_id = self.update_download_run_id;

        let shared_pct = Arc::new(Mutex::new(0u8));
        let finished = Arc::new(AtomicBool::new(false));

        self.state.update_state = UpdateState::Downloading {
            version: version.clone(),
            percent: 0,
        };
        self.state.status_banner = Some(format!("Downloading Eigna Bots v{version}…"));
        cx.notify();

        let worker_pct = Arc::clone(&shared_pct);
        let worker_done = Arc::clone(&finished);
        let worker_cancel = Arc::clone(&cancel);
        let ver_for_dl = version.clone();
        let download_task = cx.background_executor().spawn(async move {
            let outcome =
                download_and_stage_update(&ver_for_dl, &url, &sha256, &worker_cancel, |pct| {
                    if let Ok(mut guard) = worker_pct.lock() {
                        *guard = pct;
                    }
                });
            worker_done.store(true, Ordering::Release);
            outcome
        });

        let poll_pct = Arc::clone(&shared_pct);
        let poll_done = Arc::clone(&finished);
        let ver_for_poll = version.clone();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .spawn(async move {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                })
                .await;
            let pct = poll_pct.lock().ok().map(|g| *g).unwrap_or(0);
            let is_done = poll_done.load(Ordering::Acquire);
            let keep = this
                .update(cx, |shell, cx| {
                    if shell.update_download_run_id != run_id {
                        return false;
                    }
                    if matches!(shell.state.update_state, UpdateState::Downloading { .. }) {
                        shell.state.update_state = UpdateState::Downloading {
                            version: ver_for_poll.clone(),
                            percent: pct,
                        };
                        cx.notify();
                    }
                    !is_done
                })
                .unwrap_or(false);
            if !keep {
                break;
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            let outcome = download_task.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.update_download_run_id != run_id {
                    return;
                }
                shell.update_download_cancel = None;
                match outcome {
                    Ok(staged_app_path) => {
                        shell.state.update_state = UpdateState::ReadyToRestart {
                            version: version.clone(),
                            staged_app_path,
                        };
                        shell.state.status_banner = Some(format!(
                            "Verified Eigna Bots v{version} ready. Click Restart to update."
                        ));
                        shell
                            .state
                            .record_event(format!("Staged verified update v{version}"));
                    }
                    Err(err) => {
                        shell.state.update_state = UpdateState::Error(err.clone());
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Spawns the atomic swap-and-relaunch helper and exits cleanly so the update installs.
    pub fn trigger_restart_to_update(&mut self, cx: &mut Context<Self>) {
        let UpdateState::ReadyToRestart {
            staged_app_path, ..
        } = self.state.update_state.clone()
        else {
            return;
        };
        let target_bundle = resolve_current_macos_app_bundle();
        match spawn_swap_and_relaunch_helper(&staged_app_path, &target_bundle, std::process::id()) {
            Ok(()) => {
                self.persist_state();
                cx.quit();
            }
            Err(err) => {
                self.state.update_state = UpdateState::Error(err.clone());
                self.state.status_banner = Some(err);
                cx.notify();
            }
        }
    }

    pub fn save_profile_and_eigna_credentials(&mut self, cx: &mut Context<Self>) {
        let user_name = self.settings_user_input.read(cx).text().trim().to_string();
        let company = self
            .settings_company_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let base_url = self
            .settings_eigna_url_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let api_key = self
            .settings_eigna_key_input
            .read(cx)
            .text()
            .trim()
            .to_string();

        if !user_name.is_empty() {
            self.state.user_name = user_name;
        }
        if !company.is_empty() {
            self.state.company = company;
        }
        if !base_url.is_empty() {
            self.state.eigna_api_base = base_url;
        }
        self.secrets.set_eigna_key(if api_key.is_empty() {
            None
        } else {
            Some(api_key)
        });

        self.persist_state();
        self.persist_secrets();
        self.state.status_banner = Some("Settings saved.".into());
        cx.notify();
    }

    pub fn trigger_sync_eigna_models(&mut self, cx: &mut Context<Self>) {
        self.save_profile_and_eigna_credentials(cx);
        let base_url = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let api_key = self.secrets.eigna_key().map(str::to_string);
        let session_cookie = self.secrets.eigna_session_cookie().map(str::to_string);
        let delegation_token = self.secrets.eigna_delegation_token().map(str::to_string);

        if api_key.is_none() && session_cookie.is_none() {
            self.state.status_banner = Some("Sign in or add an Eigna API key first.".into());
            cx.notify();
            return;
        }

        self.state.status_banner = Some("Syncing workspace & models…".into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (session_res, res) = cx
                .background_executor()
                .spawn(async move {
                    let session_res = session_cookie
                        .as_deref()
                        .map(|cookie| fetch_eigna_session_with_plan(&base_url, cookie));
                    let models_res = if let Some(cookie) = session_cookie.as_deref() {
                        fetch_eigna_models_with_session(
                            &base_url,
                            cookie,
                            delegation_token.as_deref(),
                        )
                    } else {
                        let key = api_key.unwrap_or_default();
                        sync_eigna_models(&base_url, &key).map(|m| (m, None))
                    };
                    (session_res, models_res)
                })
                .await;
            this.update(cx, |shell, cx| {
                let mut session_synced = false;
                let mut session_expired_err = false;
                match session_res {
                    Some(Ok((account, maybe_plan))) => {
                        let email = account.email.clone();
                        let org = account.org_name.clone();
                        let (_, plan_changed) =
                            shell.state.apply_synced_eigna_session(account, maybe_plan);
                        if plan_changed {
                            let active_plan = shell.state.cloud_quota.plan;
                            shell.state.record_event(format!(
                                "Synced {} cloud plan for {email} ({org})",
                                active_plan.display_name()
                            ));
                        }
                        session_synced = true;
                    }
                    Some(Err(ref err)) if is_eigna_session_expired_error(err) => {
                        session_expired_err = true;
                    }
                    _ => {}
                }
                if session_expired_err {
                    shell.expire_eigna_session(cx);
                    return;
                }
                match res {
                    Ok((synced, new_delegation)) => {
                        shell.state.session_expired = false;
                        let count = synced.len();
                        if let Some(tok) = new_delegation {
                            shell.secrets.set_eigna_delegation_token(Some(tok));
                            shell.persist_secrets();
                        }
                        let migrated = shell.state.apply_synced_eigna_models(synced);
                        shell.persist_state();
                        let plan_suffix = active_cloud_plan_badge_label(shell.state.cloud_quota.plan)
                            .map(|label| format!(" ({label} plan)"))
                            .unwrap_or_default();
                        shell.state.status_banner = Some(if migrated > 0 {
                            format!(
                                "Connected to Eigna{plan_suffix}, synced {count} models, and updated {migrated} upgraded model pin{}.",
                                if migrated == 1 { "" } else { "s" }
                            )
                        } else {
                            format!("Connected to Eigna{plan_suffix} and synced {count} models.")
                        });
                        shell.trigger_pull_and_reconcile_bots_sync(true, cx);
                        shell.trigger_sync_cloud_vms(cx);
                    }
                    Err(err) => {
                        if session_expired_err || is_eigna_session_expired_error(&err) {
                            shell.expire_eigna_session(cx);
                            return;
                        }
                        if session_synced {
                            shell.persist_state();
                        }
                        shell.state.status_banner = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn trigger_test_engine(&mut self, account_id: String, cx: &mut Context<Self>) {
        let account = self
            .state
            .engine_accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned();
        let target = resolve_execution_target(
            account.as_ref(),
            &self.state.eigna_api_base,
            self.state.selected_model_id.as_deref(),
            &self.secrets,
        );
        self.state.status_banner = Some(format!("Testing {}…", target.display_label()));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { test_engine_target(&target) })
                .await;
            this.update(cx, |shell, cx| {
                shell.state.status_banner = Some(match res {
                    Ok(msg) => msg,
                    Err(err) => format!("Connection test failed: {err}"),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // ── Real Plugins (Native Gmail OAuth2 PKCE, API Tokens & Custom MCP) ────────────────────

    pub fn open_plugin_connect_modal(&mut self, slug: String, cx: &mut Context<Self>) {
        if let Some(cancel) = self.plugin_connect_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.state.plugin_connect_modal_slug = Some(slug.clone());
        self.state.plugin_connect_busy = false;
        self.state.plugin_connect_status = None;
        self.state.plugin_connect_error = None;
        self.state.plugin_connect_advanced_open = false;

        self.plugin_account_label_input
            .update(cx, |i, cx| i.clear(cx));
        if builtin_plugin_auth_kind(&slug) == PluginAuthKind::OAuth2Pkce {
            let existing_cid = self
                .secrets
                .plugin_secret(&slug)
                .and_then(|r| r.oauth_client_id.clone())
                .unwrap_or_default();
            let existing_csec = self
                .secrets
                .plugin_secret(&slug)
                .and_then(|r| r.oauth_client_secret.clone())
                .unwrap_or_default();
            self.plugin_oauth_client_id_input
                .update(cx, |i, cx| i.set_text(existing_cid, cx));
            self.plugin_oauth_client_secret_input
                .update(cx, |i, cx| i.set_text(existing_csec, cx));
        } else {
            self.plugin_api_token_input.update(cx, |i, cx| i.clear(cx));
        }
        cx.notify();
    }

    /// Launches the native plugin connection flow for `plugin_id` (1-click browser OAuth when
    /// supported by the gateway broker, or the native token/connect dialog otherwise) and returns
    /// the human-facing plugin name.
    pub fn trigger_connect_plugin(&mut self, plugin_id: String, cx: &mut Context<Self>) -> String {
        let slug = crate::bot_spawner::normalize_plugin_slug_alias(&plugin_id, &self.state.plugins)
            .unwrap_or_else(|| plugin_id.trim().to_ascii_lowercase());
        let display_name = builtin_plugin_spec(&slug)
            .map(|s| s.name.to_string())
            .or_else(|| {
                self.state
                    .plugins
                    .iter()
                    .find(|p| p.id.eq_ignore_ascii_case(&slug))
                    .map(|p| p.name.clone())
            })
            .unwrap_or_else(|| slug.clone());
        self.open_plugin_connect_modal(slug.clone(), cx);
        if supports_broker_oauth(&slug) && self.cloud_gateway_auth().has_credentials() {
            self.start_plugin_one_click_oauth(slug, cx);
        }
        display_name
    }

    pub fn close_plugin_connect_modal(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.plugin_connect_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.plugin_connect_run_id = self.plugin_connect_run_id.wrapping_add(1);
        self.state.plugin_connect_modal_slug = None;
        self.state.plugin_connect_busy = false;
        self.state.plugin_connect_status = None;
        self.state.plugin_connect_error = None;
        self.state.plugin_connect_advanced_open = false;
        cx.notify();
    }

    pub fn cancel_plugin_connect_attempt(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.plugin_connect_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.plugin_connect_run_id = self.plugin_connect_run_id.wrapping_add(1);
        self.state.plugin_connect_busy = false;
        self.state.plugin_connect_status = None;
        cx.notify();
    }

    /// Launches the 1-click browser OAuth flow via Eigna's `/v1/plugins/oauth/*` broker for any
    /// built-in plugin (`gmail`, `github`, `slack`, `linear`, `stripe`).
    pub fn start_plugin_one_click_oauth(&mut self, slug: String, cx: &mut Context<Self>) {
        if let Some(cancel) = self.plugin_connect_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.plugin_connect_run_id = self.plugin_connect_run_id.wrapping_add(1);
        let run_id = self.plugin_connect_run_id;

        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.plugin_connect_error =
                Some("Sign in with your Eigna account first to connect plugins.".into());
            cx.notify();
            return;
        }
        let gateway_base = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let display_name = builtin_plugin_spec(&slug)
            .map(|s| s.name.to_string())
            .unwrap_or_else(|| slug.clone());
        let provider_display = oauth_provider_display(&slug);

        let cancel = Arc::new(AtomicBool::new(false));
        self.plugin_connect_cancel = Some(Arc::clone(&cancel));
        self.state.plugin_connect_busy = true;
        self.state.plugin_connect_error = None;
        self.state.plugin_connect_status = Some(format!(
            "Waiting for {provider_display} sign-in in your browser…"
        ));
        cx.notify();

        let account_label = if supports_multi_account(&slug) {
            let raw = self
                .plugin_account_label_input
                .read(cx)
                .text()
                .trim()
                .to_string();
            (!raw.is_empty()).then_some(raw)
        } else {
            None
        };
        let account_label_bg = account_label.clone();

        let slug_bg = slug.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    run_one_click_plugin_oauth_flow_with_account(
                        &gateway_base,
                        &auth,
                        &slug_bg,
                        account_label_bg.as_deref(),
                        cancel,
                    )
                })
                .await;
            this.update(cx, |shell, cx| {
                if shell.plugin_connect_run_id != run_id {
                    return;
                }
                shell.plugin_connect_cancel = None;
                shell.state.plugin_connect_busy = false;
                shell.state.plugin_connect_status = None;
                match res {
                    Ok(record) => {
                        let label = record
                            .account_summary()
                            .unwrap_or_else(|| display_name.clone());
                        if supports_multi_account(&slug) {
                            let store_lbl = account_label
                                .clone()
                                .or_else(|| record.account_label.clone())
                                .or_else(|| record.account_email.clone());
                            shell.secrets.set_plugin_account_secret(
                                &slug,
                                store_lbl.as_deref(),
                                record,
                            );
                        } else {
                            shell.secrets.set_plugin_secret(&slug, record);
                        }
                        shell.persist_secrets();
                        shell.state.set_directory_plugin_enabled(&slug, true);
                        shell.state.plugin_connect_modal_slug = None;
                        shell.state.plugin_connect_error = None;
                        shell.state.plugin_connect_advanced_open = false;
                        shell
                            .plugin_account_label_input
                            .update(cx, |i, cx| i.clear(cx));
                        shell.state.status_banner =
                            Some(format!("{display_name} connected as {label}."));
                        shell
                            .state
                            .record_event(format!("Plugin · {display_name} connected ({label})"));
                        shell.persist_state();
                    }
                    Err(PluginOAuthError::ProviderNotConfigured { .. }) => {
                        shell.state.plugin_connect_advanced_open = true;
                        shell.state.plugin_connect_error = Some(format!(
                            "1-click browser connect for {provider_display} is not enabled on this server yet. Use Advanced below to connect manually."
                        ));
                    }
                    Err(PluginOAuthError::Cancelled) => {
                        shell.state.plugin_connect_error = None;
                    }
                    Err(err) => {
                        shell.state.plugin_connect_error = Some(err.user_message());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn submit_plugin_connect_modal(&mut self, slug: String, cx: &mut Context<Self>) {
        if let Some(cancel) = self.plugin_connect_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.plugin_connect_run_id = self.plugin_connect_run_id.wrapping_add(1);
        let run_id = self.plugin_connect_run_id;
        let auth_kind = builtin_plugin_auth_kind(&slug);

        if auth_kind == PluginAuthKind::OAuth2Pkce {
            let client_id = self
                .plugin_oauth_client_id_input
                .read(cx)
                .text()
                .trim()
                .to_string();
            let client_secret = {
                let s = self
                    .plugin_oauth_client_secret_input
                    .read(cx)
                    .text()
                    .trim()
                    .to_string();
                if s.is_empty() {
                    None
                } else {
                    Some(s)
                }
            };
            if client_id.is_empty() {
                self.state.plugin_connect_error =
                    Some("Enter your Google OAuth Client ID first.".into());
                cx.notify();
                return;
            }
            let cancel = Arc::new(AtomicBool::new(false));
            self.plugin_connect_cancel = Some(Arc::clone(&cancel));
            self.state.plugin_connect_busy = true;
            self.state.plugin_connect_error = None;
            self.state.plugin_connect_status =
                Some("Waiting for Google sign-in in your browser…".into());
            cx.notify();

            let slug_bg = slug.clone();
            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        run_gmail_oauth_pkce_flow(&client_id, client_secret.as_deref(), cancel)
                    })
                    .await;
                this.update(cx, |shell, cx| {
                    if shell.plugin_connect_run_id != run_id {
                        return;
                    }
                    shell.plugin_connect_cancel = None;
                    shell.state.plugin_connect_busy = false;
                    shell.state.plugin_connect_status = None;
                    match res {
                        Ok(record) => {
                            let label = record
                                .account_display()
                                .unwrap_or("connected account")
                                .to_string();
                            shell.secrets.set_plugin_secret(&slug_bg, record);
                            shell.persist_secrets();
                            shell.state.set_directory_plugin_enabled(&slug_bg, true);
                            shell.state.plugin_connect_modal_slug = None;
                            shell.state.plugin_connect_error = None;
                            shell.state.status_banner =
                                Some(format!("Gmail connected as {label} (3 tools ready)."));
                            shell
                                .state
                                .record_event(format!("Plugin · Gmail connected ({label})"));
                            shell.persist_state();
                        }
                        Err(err) => {
                            shell.state.plugin_connect_error = Some(err);
                        }
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
            return;
        }

        let token = self
            .plugin_api_token_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        if token.is_empty() {
            self.state.plugin_connect_error = Some("Paste an API token first.".into());
            cx.notify();
            return;
        }
        self.state.plugin_connect_busy = true;
        self.state.plugin_connect_error = None;
        self.state.plugin_connect_status = Some("Verifying credentials live…".into());
        cx.notify();

        let slug_bg = slug.clone();
        let token_for_sync = token.clone();
        let display_name = builtin_plugin_spec(&slug)
            .map(|s| s.name.to_string())
            .unwrap_or_else(|| slug.clone());
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    verify_api_token_plugin(&PluginApiEndpoints::default(), &slug_bg, &token)
                })
                .await;
            this.update(cx, |shell, cx| {
                if shell.plugin_connect_run_id != run_id {
                    return;
                }
                shell.state.plugin_connect_busy = false;
                shell.state.plugin_connect_status = None;
                match res {
                    Ok(record) => {
                        let label = record
                            .account_display()
                            .unwrap_or(&display_name)
                            .to_string();
                        if slug.eq_ignore_ascii_case("edel-markets") {
                            let (endpoint, _) = parse_edel_markets_config(&token_for_sync);
                            shell.state.markets_mcp_url = endpoint.clone();
                            shell.state.markets_mcp_url_customized =
                                endpoint != DEFAULT_MARKETS_MCP_URL;
                            shell.state.markets_mcp_status = Some("Online".into());
                        }
                        shell.secrets.set_plugin_secret(&slug, record);
                        shell.persist_secrets();
                        shell.state.set_directory_plugin_enabled(&slug, true);
                        shell.state.plugin_connect_modal_slug = None;
                        shell.state.plugin_connect_error = None;
                        shell.plugin_api_token_input.update(cx, |i, cx| i.clear(cx));
                        shell.state.status_banner =
                            Some(format!("{display_name} connected ({label})."));
                        shell
                            .state
                            .record_event(format!("Plugin · {display_name} connected ({label})"));
                        shell.persist_state();
                    }
                    Err(err) => {
                        shell.state.plugin_connect_error = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn trigger_test_builtin_plugin(&mut self, slug: String, cx: &mut Context<Self>) {
        let Some(record) = self.secrets.plugin_secret(&slug).cloned() else {
            self.state.status_banner = Some("Connect this plugin before testing.".into());
            cx.notify();
            return;
        };
        self.state.plugin_testing_slug = Some(slug.clone());
        self.state.status_banner = Some(format!("Testing {slug} plugin…"));
        cx.notify();

        let slug_bg = slug.clone();
        let gateway_base = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let gateway_auth = self.cloud_gateway_auth();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    test_connected_plugin_with_gateway(
                        &PluginApiEndpoints::default(),
                        Some(&gateway_base),
                        Some(&gateway_auth),
                        &slug_bg,
                        &record,
                    )
                })
                .await;
            this.update(cx, |shell, cx| {
                shell.state.plugin_testing_slug = None;
                match res {
                    Ok((msg, updated_record)) => {
                        if let Some(rec) = updated_record {
                            shell.secrets.set_plugin_secret(&slug, rec);
                            shell.persist_secrets();
                        }
                        shell.state.status_banner = Some(msg);
                    }
                    Err(err) => {
                        shell.state.status_banner = Some(format!("Plugin test failed: {err}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn toggle_connected_builtin_plugin(&mut self, slug: String, cx: &mut Context<Self>) {
        plugins::toggle_directory_plugin_by_slug(&mut self.state, &self.secrets, &slug);
        self.persist_state();
        cx.notify();
    }

    pub fn disconnect_builtin_plugin(&mut self, slug: String, cx: &mut Context<Self>) {
        self.secrets.remove_plugin_secret(&slug);
        self.persist_secrets();
        self.state.set_directory_plugin_enabled(&slug, false);
        let display = builtin_plugin_spec(&slug)
            .map(|s| s.name.to_string())
            .unwrap_or_else(|| slug.clone());
        self.state.status_banner = Some(format!(
            "Disconnected {display} and wiped credentials from PQ Vault."
        ));
        self.state
            .record_event(format!("Plugin · {display} disconnected"));
        self.persist_state();
        cx.notify();
    }

    pub fn disconnect_plugin_account(
        &mut self,
        slug: String,
        vault_key: String,
        cx: &mut Context<Self>,
    ) {
        self.secrets.remove_plugin_account_key(&vault_key);
        self.persist_secrets();
        if !self.secrets.has_plugin_credentials(&slug) {
            self.state.set_directory_plugin_enabled(&slug, false);
        }
        let display = builtin_plugin_spec(&slug)
            .map(|s| s.name.to_string())
            .unwrap_or_else(|| slug.clone());
        self.state.status_banner = Some(format!(
            "Removed account `{vault_key}` from {display} in PQ Vault."
        ));
        self.persist_state();
        cx.notify();
    }

    pub fn open_add_mcp_modal(&mut self, cx: &mut Context<Self>) {
        self.state.add_mcp_modal_open = true;
        self.state.add_mcp_busy = false;
        self.state.add_mcp_error = None;
        self.state.add_mcp_selected_preset_id = Some("custom-http-mcp".into());
        self.custom_mcp_name_input.update(cx, |i, cx| i.clear(cx));
        self.custom_mcp_url_input.update(cx, |i, cx| i.clear(cx));
        self.custom_mcp_token_input.update(cx, |i, cx| i.clear(cx));
        cx.notify();
    }

    pub fn open_add_mcp_modal_with_preset(&mut self, preset_id: String, cx: &mut Context<Self>) {
        self.state.add_mcp_modal_open = true;
        self.state.add_mcp_busy = false;
        self.state.add_mcp_error = None;
        self.apply_custom_mcp_preset(preset_id, cx);
    }

    pub fn apply_custom_mcp_preset(&mut self, preset_id: String, cx: &mut Context<Self>) {
        self.state.add_mcp_selected_preset_id = Some(preset_id.clone());
        self.state.add_mcp_error = None;
        if let Some(preset) = custom_mcp_preset_by_id(&preset_id) {
            let name_val = preset.name.to_string();
            let url_val = if preset.endpoint_url == "https://" {
                String::new()
            } else {
                preset.endpoint_url.to_string()
            };
            self.custom_mcp_name_input
                .update(cx, |i, cx| i.set_text(name_val, cx));
            self.custom_mcp_url_input
                .update(cx, |i, cx| i.set_text(url_val, cx));
            self.custom_mcp_token_input.update(cx, |i, cx| i.clear(cx));
        }
        cx.notify();
    }

    pub fn close_add_mcp_modal(&mut self, cx: &mut Context<Self>) {
        self.state.add_mcp_modal_open = false;
        self.state.add_mcp_busy = false;
        self.state.add_mcp_error = None;
        cx.notify();
    }

    pub fn submit_add_mcp_modal(&mut self, cx: &mut Context<Self>) {
        let name = self
            .custom_mcp_name_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let url = self.custom_mcp_url_input.read(cx).text().trim().to_string();
        let token = {
            let t = self
                .custom_mcp_token_input
                .read(cx)
                .text()
                .trim()
                .to_string();
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        };
        if name.is_empty() {
            self.state.add_mcp_error = Some("Enter a plugin name.".into());
            cx.notify();
            return;
        }
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            self.state.add_mcp_error =
                Some("MCP endpoint URL must start with http:// or https://.".into());
            cx.notify();
            return;
        }
        self.state.add_mcp_busy = true;
        self.state.add_mcp_error = None;
        cx.notify();

        let url_bg = url.clone();
        let token_bg = token.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { discover_custom_mcp_plugin(&url_bg, token_bg) })
                .await;
            this.update(cx, |shell, cx| {
                shell.state.add_mcp_busy = false;
                match res {
                    Ok((info, tools)) => {
                        let slug = slugify_custom_mcp_name(&name);
                        let desc = info
                            .map(|i| format!("{} v{}", i.name, i.version))
                            .unwrap_or_else(|| "Custom Streamable HTTP MCP".into());
                        let tool_count = tools.len();
                        let plugin = CustomMcpPlugin {
                            slug: slug.clone(),
                            name: name.clone(),
                            description: desc,
                            endpoint_url: url,
                            enabled: true,
                            discovered_tools: tools,
                            last_checked: Some("Just now".into()),
                        };
                        if let Some(bearer) = token {
                            shell.secrets.set_plugin_secret(
                                &slug,
                                PluginSecretRecord {
                                    api_token: Some(bearer),
                                    account_label: Some(name.clone()),
                                    ..Default::default()
                                },
                            );
                            shell.persist_secrets();
                        }
                        shell.state.upsert_custom_mcp_plugin(plugin);
                        shell.state.add_mcp_modal_open = false;
                        shell.state.add_mcp_error = None;
                        shell.state.status_banner = Some(format!(
                            "Added {name} ({tool_count} tool{} discovered).",
                            if tool_count == 1 { "" } else { "s" }
                        ));
                        shell.state.record_event(format!(
                            "Plugin · Added custom MCP {name} ({tool_count} tools)"
                        ));
                        shell.persist_state();
                    }
                    Err(err) => {
                        shell.state.add_mcp_error = Some(err);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn trigger_test_custom_mcp(&mut self, slug: String, cx: &mut Context<Self>) {
        let Some(mcp) = self
            .state
            .custom_mcp_plugins
            .iter()
            .find(|p| p.slug.eq_ignore_ascii_case(&slug))
            .cloned()
        else {
            return;
        };
        let bearer = self
            .secrets
            .plugin_secret(&slug)
            .and_then(|s| s.bearer_token().map(str::to_string));
        self.state.plugin_testing_slug = Some(slug.clone());
        self.state.status_banner = Some(format!("Discovering tools from {}…", mcp.name));
        cx.notify();

        let endpoint = mcp.endpoint_url.clone();
        let name = mcp.name.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { discover_custom_mcp_plugin(&endpoint, bearer) })
                .await;
            this.update(cx, |shell, cx| {
                shell.state.plugin_testing_slug = None;
                match res {
                    Ok((_, tools)) => {
                        let count = tools.len();
                        if let Some(slot) = shell
                            .state
                            .custom_mcp_plugins
                            .iter_mut()
                            .find(|p| p.slug.eq_ignore_ascii_case(&slug))
                        {
                            slot.discovered_tools = tools;
                            slot.last_checked = Some("Just now".into());
                        }
                        shell.persist_state();
                        shell.state.status_banner = Some(format!(
                            "{name} reachable ({count} tool{}).",
                            if count == 1 { "" } else { "s" }
                        ));
                    }
                    Err(err) => {
                        shell.state.status_banner = Some(format!("{name} test failed: {err}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn toggle_custom_mcp_plugin(&mut self, slug: String, cx: &mut Context<Self>) {
        if let Some(now_on) = self.state.toggle_custom_mcp_plugin(&slug) {
            self.persist_state();
            self.state.status_banner = Some(if now_on {
                "Custom MCP plugin enabled.".into()
            } else {
                "Custom MCP plugin paused.".into()
            });
            cx.notify();
        }
    }

    pub fn remove_custom_mcp_plugin(&mut self, slug: String, cx: &mut Context<Self>) {
        if self.state.remove_custom_mcp_plugin(&slug) {
            self.secrets.remove_plugin_secret(&slug);
            self.persist_secrets();
            self.persist_state();
            self.state.status_banner = Some("Removed custom MCP plugin.".into());
            cx.notify();
        }
    }

    // ── 24/7 Background Routine Scheduler ───────────────────────────────────────────────────

    /// Lightweight 30-second background timer that evaluates all enabled routines while signed
    /// in (`state.is_hq_approved()`) and dispatches due routines to their assigned Bots with all
    /// connected plugins active (zero double-firing per window).
    pub fn start_routine_scheduler_loop(&mut self, cx: &mut Context<Self>) {
        if self.routine_scheduler_started {
            return;
        }
        self.routine_scheduler_started = true;

        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(30))
                .await;

            let due_ids = this
                .update(cx, |shell, _cx| {
                    if !shell.state.is_hq_approved() {
                        return Vec::new();
                    }
                    let now = current_local_wall_clock();
                    shell
                        .state
                        .routines
                        .iter()
                        .filter(|rtn| {
                            !shell.running_routine_ids.contains(&rtn.id) && is_routine_due(rtn, now)
                        })
                        .map(|rtn| rtn.id.clone())
                        .collect::<Vec<_>>()
                })
                .ok();

            let Some(ids) = due_ids else {
                break;
            };
            for routine_id in ids {
                let _ = this.update(cx, |shell, cx| {
                    shell.execute_routine_in_background(routine_id, cx);
                });
            }
        })
        .detach();
    }

    fn execute_routine_in_background(&mut self, routine_id: String, cx: &mut Context<Self>) {
        if !self.state.is_hq_approved() || self.running_routine_ids.contains(&routine_id) {
            return;
        }
        let Some(rtn) = self
            .state
            .routines
            .iter()
            .find(|r| r.id == routine_id)
            .cloned()
        else {
            return;
        };

        let now = current_local_wall_clock();
        self.running_routine_ids.insert(routine_id.clone());

        let active_group_id = rtn
            .group_id
            .as_deref()
            .map(str::trim)
            .filter(|gid| !gid.is_empty() && self.state.group_by_id(gid).is_some())
            .map(str::to_string);

        let target_bot_id = if let Some(ref gid) = active_group_id {
            self.state
                .resolve_group_turn_target(gid, &rtn.instruction)
                .filter(|id| self.state.coworker_by_id(id).is_some())
                .unwrap_or_else(|| crate::state::ORCHESTRATOR_BOT_ID.to_string())
        } else {
            let bot_id = rtn.effective_bot_id().to_string();
            if self.state.coworker_by_id(&bot_id).is_some() {
                bot_id
            } else {
                crate::state::ORCHESTRATOR_BOT_ID.to_string()
            }
        };

        // Reuse existing routine thread conversation if valid, otherwise create a quiet thread
        // without changing the user's currently open route or selected conversation.
        let prev_route = self.state.route;
        let prev_conv = self.state.selected_conversation_id.clone();
        let prev_cw = self.state.selected_coworker_id.clone();
        let prev_group = self.state.active_group_id.clone();
        let conv_id = if let Some(ref gid) = active_group_id {
            if self
                .state
                .conversations
                .iter()
                .any(|c| c.id == rtn.channel.id && c.group_id.as_deref() == Some(gid.as_str()))
            {
                rtn.channel.id.clone()
            } else if let Some(existing_grp_conv) = self
                .state
                .group_by_id(gid)
                .and_then(|g| g.active_conversation_id.clone())
                .filter(|cid| self.state.conversations.iter().any(|c| c.id == *cid))
            {
                existing_grp_conv
            } else {
                let new_id = self
                    .state
                    .create_group_conversation(gid)
                    .unwrap_or_else(|| prev_conv.clone());
                self.state.route = prev_route;
                self.state.selected_conversation_id = prev_conv.clone();
                self.state.selected_coworker_id = prev_cw;
                self.state.active_group_id = prev_group;
                new_id
            }
        } else if self.state.conversations.iter().any(|c| {
            c.id == rtn.channel.id && c.coworker_id == target_bot_id && c.group_id.is_none()
        }) {
            rtn.channel.id.clone()
        } else {
            let title = rtn
                .title
                .clone()
                .unwrap_or_else(|| rtn.instruction.chars().take(48).collect());
            let new_id = self.state.create_conversation(&target_bot_id, Some(title));
            self.state.route = prev_route;
            self.state.selected_conversation_id = prev_conv.clone();
            self.state.selected_coworker_id = prev_cw;
            self.state.active_group_id = prev_group;
            new_id
        };

        if let Some(slot) = self.state.routines.iter_mut().find(|r| r.id == routine_id) {
            slot.channel.id = conv_id.clone();
            slot.last_run_epoch_secs = Some(now.epoch_secs);
            slot.last_run = Some(RoutineLastRun {
                status: Some("running".into()),
                at: Some(now.format_hhmm()),
            });
        }

        let user_msg_num = self.state.messages_for(&conv_id).len() + 1;
        self.state.push_message(
            &conv_id,
            ChatMessage {
                id: format!("m-{user_msg_num}"),
                role: "user".into(),
                content: rtn.instruction.clone(),
                timestamp: now.format_hhmm(),
                engine_label: None,
                routing_receipt: Some("Scheduled routine".into()),
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        );
        self.persist_state();

        let account = self
            .effective_engine_account_for_conversation(&conv_id)
            .cloned();
        let (_, model_override) = self.state.effective_binding_for_conversation(&conv_id);
        let is_eigna_acc = account
            .as_ref()
            .map(|a| a.kind == EngineKind::Eigna)
            .unwrap_or(true);
        let selected_model = if is_eigna_acc {
            model_override
                .as_deref()
                .or(self.state.selected_model_id.as_deref())
                .or_else(|| self.state.models.first().map(|m| m.id.as_str()))
        } else {
            model_override.as_deref()
        };
        let org_slug = self.state.eigna_account.as_ref().map(|a| {
            if !a.org_slug.trim().is_empty() {
                a.org_slug.as_str()
            } else {
                a.org_id.as_str()
            }
        });
        let decision = route_turn(&RouteRequest {
            prompt: &rtn.instruction,
            active_coworker_id: &target_bot_id,
            auto_router_enabled: false,
            eigna_only_mode: self.state.eigna_only_mode,
            bound_account: account.as_ref(),
            all_accounts: &self.state.engine_accounts,
            eigna_api_base: &self.state.eigna_api_base,
            selected_model_id: selected_model,
            org_slug,
            secrets: &self.secrets,
            markets_mcp_url: &self.state.markets_mcp_url,
        });

        let workspace_cwd = std::env::current_dir()
            .ok()
            .map(|p| p.to_string_lossy().to_string());
        let sandbox_mode = self.state.coworker_runtime_mode(&target_bot_id);
        let sandbox_endpoint = self
            .state
            .resolve_coworker_sandbox_endpoint(
                &target_bot_id,
                workspace_cwd.as_deref().unwrap_or("."),
            )
            .ok();
        let system_prompt = self.state.build_bot_system_prompt(
            &target_bot_id,
            active_group_id.as_deref(),
            &[],
            active_group_id.is_some(),
            sandbox_mode == SandboxRuntimeMode::EignaCloud,
        );
        let history = self.state.messages_for(&conv_id).to_vec();
        let plugin_mcp_servers =
            plugin_mcp_servers_from_enabled(&self.state.plugins, &self.state.eigna_api_base);
        let plugin_runtime = PluginToolRuntimeSnapshot::from_app_with_gateway(
            &self.state.plugin_directory,
            &self.state.custom_mcp_plugins,
            &self.secrets,
            Some(resolve_eigna_gateway_url(Some(&self.state.eigna_api_base))),
            Some(self.cloud_gateway_auth()),
        );
        let req = ChatExecutionRequest {
            target: decision.target,
            system_prompt,
            history,
            cancel: Arc::new(AtomicBool::new(false)),
            eigna_only_mode: self.state.eigna_only_mode,
            restore_token_map: decision.verdict.token_map,
            routing_receipt: Some(decision.receipt_pill),
            reasoning_effort: self
                .state
                .coworker_reasoning_effort_for_conversation(&conv_id),
            speed_tier: self.state.coworker_speed_tier_for_conversation(&conv_id),
            auto_approve_permissions: self
                .state
                .coworker_auto_approve_permissions_for_conversation(&conv_id),
            coworker_id: Some(target_bot_id.clone()),
            workspace_cwd,
            plugin_mcp_servers,
            sandbox_mode,
            cloud_quota: Some(self.state.cloud_quota.clone()),
            sandbox_endpoint,
            cloud_vm_context: None,
            plugin_runtime: Some(plugin_runtime),
            user_vault_secrets: self.secrets.user_vault_secrets().clone(),
        };

        let routine_title = rtn
            .title
            .clone()
            .unwrap_or_else(|| rtn.instruction.chars().take(48).collect());
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { execute_chat(req) })
                .await;
            this.update(cx, |shell, cx| {
                shell.running_routine_ids.remove(&routine_id);
                let done_clock = current_local_wall_clock();
                match outcome {
                    Ok(res) => {
                        let mut secrets_changed = false;
                        for (slug, updated_rec) in res.refreshed_plugin_secrets {
                            shell.secrets.set_plugin_secret(slug, updated_rec);
                            secrets_changed = true;
                        }
                        if secrets_changed {
                            shell.persist_secrets();
                        }
                        for trace in &res.plugin_trace_lines {
                            shell.state.record_event(trace.clone());
                        }
                        if let Some(mut card) = res.pending_approval {
                            card.conversation_id = Some(conv_id.clone());
                            if let Some(existing) =
                                shell.state.approvals.iter_mut().find(|a| a.id == card.id)
                            {
                                *existing = card;
                            } else {
                                shell.state.approvals.insert(0, card);
                            }
                        }
                        let (clean_reply, clean_reasoning) =
                            crate::bot_spawner::sanitize_assistant_turn_output(
                                &res.reply,
                                res.reasoning_content,
                            );
                        let summary: String = clean_reply
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .chars()
                            .take(160)
                            .collect();
                        if let Some(slot) =
                            shell.state.routines.iter_mut().find(|r| r.id == routine_id)
                        {
                            slot.last_run = Some(RoutineLastRun {
                                status: Some("succeeded".into()),
                                at: Some(done_clock.format_hhmm()),
                            });
                            slot.last_run_epoch_secs = Some(done_clock.epoch_secs);
                            slot.last_summary = Some(summary.clone());
                        }
                        let next_num = shell.state.messages_for(&conv_id).len() + 1;
                        shell.state.push_message(
                            &conv_id,
                            ChatMessage {
                                id: format!("m-{next_num}"),
                                role: "assistant".into(),
                                content: clean_reply,
                                timestamp: done_clock.format_hhmm(),
                                engine_label: Some(res.engine_label),
                                routing_receipt: res.routing_receipt,
                                reasoning_content: clean_reasoning,
                                handoffs: res.handoffs,
                                sender_bot_id: Some(target_bot_id.clone()),
                                generated_media: None,
                                attached_image_paths: Vec::new(),
                                reply_to: None,
                            },
                        );
                        if shell.state.selected_conversation_id != conv_id {
                            if let Some(c) = shell
                                .state
                                .conversations
                                .iter_mut()
                                .find(|c| c.id == conv_id)
                            {
                                c.has_unread = true;
                            }
                        }
                        shell.state.record_event(format!(
                            "Routine · {routine_title} completed at {}",
                            done_clock.format_hhmm()
                        ));
                    }
                    Err(err) => {
                        let clean = humanize_acp_turn_error(&err);
                        if is_eigna_session_expired_error(&err)
                            || is_eigna_session_expired_error(&clean)
                        {
                            shell.expire_eigna_session(cx);
                        }
                        if let Some(slot) =
                            shell.state.routines.iter_mut().find(|r| r.id == routine_id)
                        {
                            slot.last_run = Some(RoutineLastRun {
                                status: Some("error".into()),
                                at: Some(done_clock.format_hhmm()),
                            });
                            slot.last_run_epoch_secs = Some(done_clock.epoch_secs);
                            slot.last_summary = Some(format!("Error: {clean}"));
                        }
                    }
                }
                shell.persist_state();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn toggle_routine_cloud_sync(&mut self, routine_id: String, cx: &mut Context<Self>) {
        let Some(now_cloud) = self.state.toggle_routine_run_when_offline(&routine_id) else {
            return;
        };
        self.persist_state();
        if now_cloud {
            self.state.status_banner = Some("24/7 Cloud sync enabled for routine.".into());
            self.trigger_sync_single_cloud_routine(routine_id, cx);
        } else {
            self.state.status_banner = Some("Switched routine to Local only.".into());
            self.trigger_delete_cloud_routine(routine_id, cx);
        }
        self.trigger_push_bots_sync(cx);
        cx.notify();
    }

    pub fn trigger_sync_single_cloud_routine(
        &mut self,
        routine_id: String,
        cx: &mut Context<Self>,
    ) {
        let Some(rtn) = self
            .state
            .routines
            .iter()
            .find(|r| r.id == routine_id)
            .cloned()
        else {
            return;
        };
        if !rtn.run_when_offline {
            return;
        }
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_base = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        let bot_id = rtn.effective_bot_id().to_string();
        let bot_name = self
            .state
            .coworker_by_id(&bot_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| bot_id.clone());
        let payload = rtn.to_cloud_upsert(&bot_name, crate::api::DEFAULT_EIGNA_MODEL_ID);
        let rid = routine_id.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    crate::api::upsert_cloud_bot_routine(&gateway_base, &auth, &rid, &payload)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if let Ok(cloud_rtn) = res {
                    if let Some(slot) = shell.state.routines.iter_mut().find(|r| r.id == routine_id)
                    {
                        slot.cloud_synced = true;
                        if let Some(next_at) = cloud_rtn.next_run_at {
                            slot.next_run_at = next_at;
                        }
                    }
                    shell.persist_state();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn trigger_delete_cloud_routine(&mut self, routine_id: String, cx: &mut Context<Self>) {
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_base = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        cx.spawn(async move |_this, cx| {
            let _ = cx
                .background_executor()
                .spawn(async move {
                    crate::api::delete_cloud_bot_routine(&gateway_base, &auth, &routine_id)
                })
                .await;
        })
        .detach();
    }

    pub fn trigger_refresh_cloud_routines(&mut self, cx: &mut Context<Self>) {
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_base = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.syncing_cloud_routines = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let routines = crate::api::list_cloud_bot_routines(&gateway_base, &auth)?;
                    let runs = crate::api::list_cloud_bot_routine_runs(
                        &gateway_base,
                        &auth,
                        None,
                        Some(30),
                    )
                    .unwrap_or_default();
                    Ok::<_, String>((routines, runs))
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.syncing_cloud_routines = false;
                if let Ok((remote_routines, runs)) = res {
                    merge_cloud_routines(
                        &mut shell.state.routines,
                        remote_routines,
                        &shell.state.deleted_routine_ids,
                    );
                    shell.state.cloud_routine_runs = runs;
                    shell.persist_state();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_refresh_cloud_billing_status(&mut self, cx: &mut Context<Self>) {
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            return;
        }
        let gateway_base = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { crate::api::fetch_cloud_billing_status(&gateway_base, &auth) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if let Ok(status) = res {
                    shell.state.apply_cloud_billing_status(status);
                    shell.persist_state();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn trigger_open_billing_portal(&mut self, cx: &mut Context<Self>) {
        let auth = self.cloud_gateway_auth();
        if !auth.has_credentials() {
            self.state.status_banner =
                Some("Sign in with your Eigna account to manage billing.".into());
            cx.notify();
            return;
        }
        let gateway_base = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
        self.state.opening_billing_portal = true;
        self.state.status_banner = Some("Opening Stripe billing portal…".into());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    crate::api::create_cloud_billing_portal(
                        &gateway_base,
                        &auth,
                        Some("https://bots.eigna.ai"),
                    )
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.state.opening_billing_portal = false;
                match res {
                    Ok(resp) => {
                        let _ = open_target(&resp.portal_url);
                        shell.state.status_banner =
                            Some("Opened Stripe Customer Billing Portal in your browser.".into());
                    }
                    Err(err) => {
                        shell.state.status_banner = Some(format!("Billing portal error: {err}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_routine_now(&mut self, routine_id: String, cx: &mut Context<Self>) {
        let Some(rtn) = self
            .state
            .routines
            .iter()
            .find(|r| r.id == routine_id)
            .cloned()
        else {
            return;
        };
        let now = current_local_wall_clock();
        if let Some(slot) = self.state.routines.iter_mut().find(|r| r.id == routine_id) {
            slot.last_run = Some(RoutineLastRun {
                status: Some("ran".into()),
                at: Some(now.format_hhmm()),
            });
            slot.last_run_epoch_secs = Some(now.epoch_secs);
            slot.last_summary = Some("Triggered manually via Run now.".into());
        }

        if let Some(group_id) = rtn
            .group_id
            .as_deref()
            .map(str::trim)
            .filter(|gid| !gid.is_empty() && self.state.group_by_id(gid).is_some())
            .map(str::to_string)
        {
            if let Some(conv_id) = self.state.open_bot_group(&group_id) {
                if let Some(slot) = self.state.routines.iter_mut().find(|r| r.id == routine_id) {
                    slot.channel.id = conv_id;
                }
            }
        } else {
            let bound_bot_id = rtn.effective_bot_id().to_string();
            let target_bot_id = if self.state.coworker_by_id(&bound_bot_id).is_some() {
                bound_bot_id
            } else {
                crate::state::ORCHESTRATOR_BOT_ID.to_string()
            };
            let title = rtn
                .title
                .clone()
                .unwrap_or_else(|| rtn.instruction.chars().take(48).collect());
            self.state.active_group_id = None;
            let conv_id = self.state.create_conversation(&target_bot_id, Some(title));
            if let Some(slot) = self.state.routines.iter_mut().find(|r| r.id == routine_id) {
                slot.channel.id = conv_id;
            }
        }
        if rtn.run_when_offline && rtn.cloud_synced && self.cloud_gateway_auth().has_credentials() {
            let gateway_base = resolve_eigna_gateway_url(Some(&self.state.eigna_api_base));
            let auth = self.cloud_gateway_auth();
            let rid = routine_id.clone();
            cx.spawn(async move |this, cx| {
                let res =
                    cx.background_executor()
                        .spawn(async move {
                            crate::api::run_cloud_bot_routine(&gateway_base, &auth, &rid)
                        })
                        .await;
                let _ = this.update(cx, |shell, cx| {
                    if let Ok(run) = res {
                        if let Some(slot) = shell
                            .state
                            .routines
                            .iter_mut()
                            .find(|r| r.id == run.routine_id)
                        {
                            slot.last_summary = Some(run.output_preview.clone());
                            slot.last_run = Some(RoutineLastRun {
                                status: Some(run.status.clone()),
                                at: Some(run.ran_at.clone()),
                            });
                        }
                        shell.state.cloud_routine_runs.insert(0, run);
                        shell.persist_state();
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        self.state.route = Route::Chat;
        self.update_composer_placeholder(cx);
        self.send_chat_message(rtn.instruction, cx);
    }

    fn on_global_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.state.is_hq_approved() {
            return;
        }
        let ks = &event.keystroke;
        let cmd_or_ctrl = ks.modifiers.secondary() || ks.modifiers.control;
        if cmd_or_ctrl && ks.key.eq_ignore_ascii_case("b") {
            self.toggle_sidebar(cx);
            cx.stop_propagation();
        } else if ks.modifiers.secondary() && ks.key.eq_ignore_ascii_case("k") {
            if !self.state.sidebar_open {
                self.set_sidebar_open(true, cx);
            }
            let search = self.search_input.clone();
            search.read(cx).focus(window);
            cx.notify();
        } else if ks.modifiers.secondary() && ks.key.eq_ignore_ascii_case("n") {
            self.start_new_conversation(None, window, cx);
        } else if ks.modifiers.secondary() && ks.key == "," {
            self.state.open_settings(SettingsTab::General);
            cx.notify();
        } else if cmd_or_ctrl
            && ((ks.key.eq_ignore_ascii_case("c")
                && self.handle_copy_conversation_selection(window, cx))
                || (ks.key.eq_ignore_ascii_case("a")
                    && self.handle_select_all_conversation(window, cx))
                || (ks.key.eq_ignore_ascii_case("v")
                    && self.handle_paste_clipboard_asset(window, cx)))
        {
            cx.stop_propagation();
        } else if ks.key.eq_ignore_ascii_case("escape") {
            let mut dismissed = self.state.close_all_popovers() || self.state.clear_pending_reply();
            if self.handle_clear_conversation_selection(cx) {
                dismissed = true;
            }
            if dismissed {
                cx.notify();
            }
        }
    }
}

impl Focusable for EignaBotsShell {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.root_focus.clone()
    }
}

/// Reads an attached file into `(filename, snippet)` with bounded UTF-8 truncation (8 KiB)
/// and binary fallback, shared across macOS, Windows, and Linux file pickers.
pub fn read_attached_file_snippet(path: &Path) -> Result<(String, String), String> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file")
        .to_string();
    let bytes = std::fs::read(path).map_err(|err| format!("Could not read {name}: {err}"))?;
    let snippet = if bytes.len() <= 8192 {
        match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(e) => format!("(Binary file, {} bytes)", e.into_bytes().len()),
        }
    } else {
        let prefix = String::from_utf8_lossy(&bytes[..8192]);
        format!("{prefix}\n… (truncated; total {} bytes)", bytes.len())
    };
    Ok((name, snippet))
}

/// Reads an attached file for the composer, encoding raster image files to base64
/// (downscaling images over 5 MB client-side) for Image-to-Video reference frames.
pub fn read_attached_file_for_composer(
    path: &Path,
) -> Result<(String, String, String, Option<String>), String> {
    let (name, snippet) = read_attached_file_snippet(path)?;
    let path_str = path.to_string_lossy().to_string();
    let is_dicom = matches!(
        crate::engines::normalized_file_extension(&name).as_str(),
        "dcm" | "dicom"
    );
    let ref_b64 = if is_image_attachment(&name) && !is_dicom {
        let bytes = std::fs::read(path).map_err(|err| format!("Could not read {name}: {err}"))?;
        Some(crate::executor::encode_reference_image_b64(&bytes)?)
    } else {
        None
    };
    Ok((name, snippet, path_str, ref_b64))
}

/// Validates and base64-encodes a driving reference video (`.mp4`, `.mov`, `.webm`, <= 28 MiB)
/// for Motion Transfer and Character Swap.
pub fn read_reference_video_for_composer(path: &Path) -> Result<(String, String, String), String> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("video.mp4")
        .to_string();
    if !is_supported_reference_video_extension(&name) {
        return Err("Reference video must be an .mp4, .mov, or .webm file.".into());
    }
    let meta = std::fs::metadata(path)
        .map_err(|err| format!("Could not read metadata for {name}: {err}"))?;
    if meta.len() > MAX_REFERENCE_VIDEO_BYTES as u64 {
        return Err(format!(
            "Reference video ({:.1} MiB) exceeds the 28 MiB limit.",
            meta.len() as f64 / (1024.0 * 1024.0)
        ));
    }
    let bytes = std::fs::read(path).map_err(|err| format!("Could not read {name}: {err}"))?;
    validate_reference_video_bytes(&bytes)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let path_str = path.to_string_lossy().to_string();
    Ok((name, path_str, b64))
}

impl Render for EignaBotsShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if (!self.state.is_hq_approved() || self.state.route != Route::Chat)
            && self.state.playing_video_msg_id.is_some()
        {
            self.state.stop_inline_video_playback();
        }
        if self.video_audio.is_active()
            && self.state.playing_video_msg_id.as_deref() != self.video_audio.active_msg_id()
        {
            self.video_audio.stop();
        }
        if self.state.revealed_pq_secret.is_some()
            && (self.state.route != Route::Settings
                || self.state.settings_tab != SettingsTab::General)
        {
            self.revealed_secret_run_id = self.revealed_secret_run_id.wrapping_add(1);
            self.state.clear_revealed_pq_secret();
        }
        // If any internal link or persisted state targets legacy `Route::Routines`, cleanly route
        // directly to the active Bot/Group workspace with its right-panel `Routines` tab open.
        if self.state.route == Route::Routines {
            self.state.route = Route::Chat;
            self.state.right_panel_open = true;
            self.state.right_panel_tab = BotPanelTab::Routines;
        }
        let theme = self.state.active_theme();

        // Strict Mandatory Sign-In & Workspace Approval Gate: lock the entire workspace until signed in!
        if !self.state.is_hq_approved() {
            #[cfg(target_os = "macos")]
            let top_pad = px(38.0);
            #[cfg(not(target_os = "macos"))]
            let top_pad = px(16.0);

            return div()
                .id("eigna-bots-locked-gate")
                .track_focus(&self.root_focus)
                .font_family(self.state.ui_font.gpui_family())
                .size_full()
                .bg(theme.canvas)
                .text_color(theme.ink)
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .pt(top_pad)
                        .px_6()
                        .pb_2()
                        .flex()
                        .items_center()
                        .justify_end()
                        .child(
                            div()
                                .id("locked-theme-toggle")
                                .px_3()
                                .py_1()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.line)
                                .text_xs()
                                .text_color(theme.soft)
                                .hover(|s| s.text_color(theme.ink))
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    let next = this.state.theme_mode.toggle();
                                    this.set_theme_mode(next, cx);
                                }))
                                .child(self.state.theme_mode.label()),
                        ),
                )
                .child(
                    div()
                        .id("locked-gate-scroll")
                        .flex_1()
                        .min_h_0()
                        .px_6()
                        .pb_10()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(onboarding::render_onboarding(self, &theme, cx)),
                );
        }

        let active_route = self.state.route;
        let query = self.state.sidebar_search_query.trim().to_ascii_lowercase();
        let unread_dot_color = theme.info_ink;
        let amber_dot_color = theme.warn_ink;

        // Build Bots & Groups ONLY roster: pinned items first, then unpinned items.
        // Each Bot and each Group renders as EXACTLY ONE clean row (zero duplicate threads).
        let build_group_row = |group: &crate::api::BotGroup, cx: &mut Context<Self>| {
            let is_selected = active_route == Route::Chat
                && self.state.active_group_id.as_deref() == Some(group.id.as_str());
            let ring_bg = if is_selected {
                theme.surface_3
            } else {
                theme.surface_1
            };
            let members: Vec<&crate::api::CoWorker> = group
                .member_bot_ids
                .iter()
                .filter_map(|id| self.state.coworker_by_id(id))
                .collect();
            let first_img = members
                .first()
                .map(|m| image_for_coworker(&self.state.company, m));
            let second_img = members
                .get(1)
                .map(|m| image_for_coworker(&self.state.company, m));
            let latest_conv = group
                .active_conversation_id
                .as_deref()
                .and_then(|cid| self.state.conversation_by_id(cid))
                .or_else(|| {
                    self.state
                        .conversations_for_group(&group.id)
                        .into_iter()
                        .next()
                });
            let preview_line = latest_conv
                .and_then(|c| sanitize_sidebar_preview(&c.preview))
                .unwrap_or_else(|| {
                    members
                        .iter()
                        .map(|m| m.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" · ")
                });
            let has_unread = latest_conv.is_some_and(|c| c.has_unread);
            let group_id_open = group.id.clone();
            let group_id_pin = group.id.clone();
            let is_pinned = group.pinned;
            let member_count = group.member_bot_ids.len();

            div()
                .id(SharedString::from(format!("rail-group-{}", group.id)))
                .w_full()
                .px_2p5()
                .py_2()
                .rounded(px(10.0))
                .cursor_pointer()
                .bg(if is_selected {
                    theme.surface_3
                } else {
                    rgba(0x00000000)
                })
                .border_1()
                .border_color(if is_selected {
                    theme.hairline_subtle
                } else {
                    rgba(0x00000000)
                })
                .hover(|s| {
                    if is_selected {
                        s
                    } else {
                        s.bg(theme.surface_2)
                    }
                })
                .flex()
                .items_center()
                .gap_2p5()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.open_bot_group(&group_id_open, cx);
                }))
                // Dual stacked mini-avatar cluster (first 2 member Bots)
                .child(
                    div()
                        .relative()
                        .size(px(34.0))
                        .flex_shrink_0()
                        .when_some(first_img, |el, src| {
                            el.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size(px(23.0))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .bg(theme.sunk)
                                    .border_2()
                                    .border_color(ring_bg)
                                    .child(
                                        img(src)
                                            .size_full()
                                            .rounded_full()
                                            .object_fit(ObjectFit::Cover),
                                    ),
                            )
                        })
                        .when_some(second_img, |el, src| {
                            el.child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .right_0()
                                    .size(px(23.0))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .bg(theme.sunk)
                                    .border_2()
                                    .border_color(ring_bg)
                                    .child(
                                        img(src)
                                            .size_full()
                                            .rounded_full()
                                            .object_fit(ObjectFit::Cover),
                                    ),
                            )
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.5))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_1p5()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(group.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .px_1p5()
                                                .py(px(1.0))
                                                .rounded_full()
                                                .bg(theme.surface_2)
                                                .border_1()
                                                .border_color(theme.hairline_subtle)
                                                .text_size(px(9.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.muted)
                                                .child(format!("{member_count} bots")),
                                        ),
                                )
                                .when(has_unread, |el| {
                                    el.child(
                                        div()
                                            .size(px(7.0))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(unread_dot_color),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(theme.muted)
                                .child(preview_line),
                        ),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("rail-pin-group-{}", group.id)))
                        .size(px(22.0))
                        .flex_shrink_0()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.surface_3))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            cx.stop_propagation();
                            this.state.toggle_group_pin(&group_id_pin);
                            this.persist_state();
                            this.trigger_push_bots_sync(cx);
                            cx.notify();
                        }))
                        .child(svg().path("icons/pin.svg").size(px(12.0)).text_color(
                            if is_pinned {
                                theme.soft
                            } else {
                                theme.ink_faint
                            },
                        )),
                )
                .into_any_element()
        };

        let build_bot_row = |cw: &crate::api::CoWorker, cx: &mut Context<Self>| {
            let is_selected = active_route == Route::Chat
                && self.state.active_group_id.is_none()
                && self.state.selected_coworker_id == cw.id;
            let ring_bg = if is_selected {
                theme.surface_3
            } else {
                theme.surface_1
            };
            let bot_img = image_for_coworker(&self.state.company, cw);
            let bot_convs = self.state.conversations_for_bot(&cw.id);
            let latest_conv = bot_convs
                .iter()
                .copied()
                .find(|c| c.id == self.state.selected_conversation_id)
                .or_else(|| bot_convs.first().copied());
            let harness_kind = latest_conv
                .map(|c| self.state.resolved_engine_kind_for_conversation(&c.id))
                .unwrap_or_else(|| self.state.resolved_engine_kind_for(&cw.id));
            let active_model_label = latest_conv
                .map(|c| self.state.conversation_picker_model_label(&c.id))
                .unwrap_or_else(|| self.state.coworker_picker_model_label(&cw.id));
            let conv_pending: usize = bot_convs
                .iter()
                .map(|c| self.state.pending_approval_count_for_conversation(&c.id))
                .sum();
            let has_unread = bot_convs.iter().any(|c| c.has_unread);
            let role_fallback = cw
                .responsibilities
                .first()
                .cloned()
                .unwrap_or_else(|| cw.role.clone());
            let preview_line = latest_conv
                .and_then(|c| sanitize_sidebar_preview(&c.preview))
                .unwrap_or(role_fallback);

            let bot_id_open = cw.id.clone();
            let bot_id_ctx = cw.id.clone();
            let bot_id_subbots = cw.id.clone();
            let inspect_cw_id = cw.id.clone();
            let bot_id_pin = cw.id.clone();
            let is_pinned = cw.pinned;
            let is_orchestrator = cw.is_orchestrator;
            let owned_sub_bots = self.state.sub_bots_for(&cw.id);
            let sub_bots_count = owned_sub_bots.len();
            let any_sub_bot_working = owned_sub_bots.iter().any(|s| s.status == "working");

            div()
                .id(SharedString::from(format!("rail-bot-{}", cw.id)))
                .w_full()
                .px_2p5()
                .py_2()
                .rounded(px(10.0))
                .cursor_pointer()
                .bg(if is_selected {
                    theme.surface_3
                } else {
                    rgba(0x00000000)
                })
                .border_1()
                .border_color(if is_selected {
                    theme.hairline_subtle
                } else {
                    rgba(0x00000000)
                })
                .hover(|s| {
                    if is_selected {
                        s
                    } else {
                        s.bg(theme.surface_2)
                    }
                })
                .flex()
                .items_center()
                .gap_2p5()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.state.close_sidebar_bot_context_menu();
                    this.open_bot_workspace(&bot_id_open, cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &gpui::MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        let vp = window.viewport_size();
                        this.state.open_sidebar_bot_context_menu(
                            &bot_id_ctx,
                            f32::from(ev.position.x),
                            f32::from(ev.position.y),
                            f32::from(vp.width),
                            f32::from(vp.height),
                        );
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("rail-face-{}", cw.id)))
                        .relative()
                        .size(px(34.0))
                        .flex_shrink_0()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            cx.stop_propagation();
                            this.open_bot_inspector(inspect_cw_id.clone(), cx);
                        }))
                        .child(
                            div()
                                .size_full()
                                .rounded_full()
                                .overflow_hidden()
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line)
                                .child(
                                    img(bot_img)
                                        .size_full()
                                        .rounded_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                        )
                        .child(render_harness_avatar_badge(
                            harness_kind,
                            &theme,
                            self.state.theme_mode,
                            ring_bg,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_1p5()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_xs()
                                                .font_weight(if has_unread || conv_pending > 0 {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::MEDIUM
                                                })
                                                .text_color(theme.ink)
                                                .child(cw.name.clone()),
                                        )
                                        .when(
                                            is_orchestrator
                                                && !cw
                                                    .name
                                                    .to_ascii_lowercase()
                                                    .contains("orchestrator"),
                                            |el| {
                                                el.child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .px_1p5()
                                                        .py(px(0.5))
                                                        .rounded_full()
                                                        .bg(theme.info_bg)
                                                        .text_size(px(9.5))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.info_ink)
                                                        .child("Orchestrator"),
                                                )
                                            },
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .when(conv_pending > 0, |el| {
                                            el.child(
                                                div()
                                                    .px_1p5()
                                                    .py(px(1.0))
                                                    .rounded_full()
                                                    .bg(theme.warn_bg)
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .size(px(5.5))
                                                            .rounded_full()
                                                            .bg(amber_dot_color),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(10.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.warn_ink)
                                                            .child(conv_pending.to_string()),
                                                    ),
                                            )
                                        })
                                        .when(conv_pending == 0 && has_unread, |el| {
                                            el.child(
                                                div()
                                                    .size(px(7.0))
                                                    .rounded_full()
                                                    .bg(unread_dot_color),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(theme.soft)
                                .child(preview_line),
                        )
                        .child({
                            let placement = self.state.bot_device_placement(&cw.id);
                            let host_tag = sidebar_bot_host_tag(&placement, cw.cloud_vm_state);
                            let show_dot = host_tag.is_cloud || host_tag.is_peer;
                            let dot_color = if host_tag.is_online {
                                theme.ok_ink
                            } else {
                                theme.muted
                            };
                            div()
                                .w_full()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_1p5()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(10.5))
                                        .text_color(theme.muted)
                                        .child(active_model_label),
                                )
                                .when(sub_bots_count > 0, |el| {
                                    let (sb_bg, sb_ink) = if any_sub_bot_working {
                                        (theme.warn_bg, theme.warn_ink)
                                    } else {
                                        (theme.info_bg, theme.info_ink)
                                    };
                                    el.child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "rail-bot-subbots-{}",
                                                cw.id
                                            )))
                                            .flex_shrink_0()
                                            .px_1p5()
                                            .py(px(0.5))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(sb_bg)
                                            .flex()
                                            .items_center()
                                            .gap(px(3.0))
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(sb_ink)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                cx.stop_propagation();
                                                this.open_bot_workspace(&bot_id_subbots, cx);
                                                this.state.open_right_panel(BotPanelTab::SubBots);
                                                cx.notify();
                                            }))
                                            .when(any_sub_bot_working, |pill| {
                                                pill.child(
                                                    div().size(px(4.5)).rounded_full().bg(sb_ink),
                                                )
                                            })
                                            .child(format!(
                                                "{sub_bots_count} sub-{}",
                                                if sub_bots_count == 1 { "bot" } else { "bots" }
                                            )),
                                    )
                                })
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .max_w(px(86.0))
                                        .px_1p5()
                                        .py(px(0.5))
                                        .rounded_full()
                                        .bg(if host_tag.is_cloud && host_tag.is_online {
                                            theme.ok_bg
                                        } else {
                                            theme.surface_2
                                        })
                                        .border_1()
                                        .border_color(theme.hairline_subtle)
                                        .flex()
                                        .items_center()
                                        .gap(px(3.5))
                                        .when(show_dot, |tag| {
                                            tag.child(
                                                div()
                                                    .size(px(4.5))
                                                    .flex_shrink_0()
                                                    .rounded_full()
                                                    .bg(dot_color),
                                            )
                                        })
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(9.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(
                                                    if host_tag.is_cloud && host_tag.is_online {
                                                        theme.ok_ink
                                                    } else {
                                                        theme.muted
                                                    },
                                                )
                                                .child(host_tag.label),
                                        ),
                                )
                        }),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("rail-pin-bot-{}", cw.id)))
                        .size(px(22.0))
                        .flex_shrink_0()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.surface_3))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            cx.stop_propagation();
                            this.state.toggle_bot_pin(&bot_id_pin);
                            this.persist_state();
                            this.trigger_push_bots_sync(cx);
                            cx.notify();
                        }))
                        .child(svg().path("icons/pin.svg").size(px(12.0)).text_color(
                            if is_pinned {
                                theme.soft
                            } else {
                                theme.ink_faint
                            },
                        )),
                )
                .into_any_element()
        };

        let mut pinned_roster_rows: Vec<AnyElement> = Vec::new();
        let mut unpinned_roster_rows: Vec<AnyElement> = Vec::new();

        for group in &self.state.groups {
            let matches = query.is_empty()
                || group.name.to_ascii_lowercase().contains(&query)
                || group.member_bot_ids.iter().any(|id| {
                    self.state
                        .coworker_by_id(id)
                        .is_some_and(|c| c.name.to_ascii_lowercase().contains(&query))
                });
            if !matches {
                continue;
            }
            let row = build_group_row(group, cx);
            if group.pinned {
                pinned_roster_rows.push(row);
            } else {
                unpinned_roster_rows.push(row);
            }
        }

        for cw in &self.state.coworkers {
            if cw.is_sub_bot() {
                continue;
            }
            if !self.state.is_orchestrator_visible_in_sidebar() && is_immutable_orchestrator_bot(cw)
            {
                continue;
            }
            let matches = query.is_empty()
                || cw.name.to_ascii_lowercase().contains(&query)
                || cw.role.to_ascii_lowercase().contains(&query)
                || self.state.sub_bots_for(&cw.id).iter().any(|sb| {
                    sb.name.to_ascii_lowercase().contains(&query)
                        || sb.role.to_ascii_lowercase().contains(&query)
                })
                || self.state.conversations_for_bot(&cw.id).iter().any(|c| {
                    c.title.to_ascii_lowercase().contains(&query)
                        || c.preview.to_ascii_lowercase().contains(&query)
                });
            if !matches {
                continue;
            }
            let row = build_bot_row(cw, cx);
            if cw.pinned {
                pinned_roster_rows.push(row);
            } else {
                unpinned_roster_rows.push(row);
            }
        }

        let has_both_pin_sections =
            !pinned_roster_rows.is_empty() && !unpinned_roster_rows.is_empty();
        let roster_empty = pinned_roster_rows.is_empty() && unpinned_roster_rows.is_empty();

        let lang = self.state.language;
        let models_count = self.state.models.len();

        let nav_items: Vec<_> = Route::NAV
            .into_iter()
            .map(|route| {
                let is_active = route == active_route;
                let badge = match route {
                    Route::Models if models_count > 0 => Some((models_count.to_string(), false)),
                    _ => None,
                };

                div()
                    .id(route.label())
                    .px_3()
                    .py_1p5()
                    .rounded(px(9.0))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_sm()
                    .font_weight(if is_active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .bg(if is_active {
                        theme.surface_3
                    } else {
                        rgba(0x00000000)
                    })
                    .border_1()
                    .border_color(if is_active {
                        theme.hairline_subtle
                    } else {
                        rgba(0x00000000)
                    })
                    .text_color(if is_active { theme.ink } else { theme.soft })
                    .hover(|s| {
                        if is_active {
                            s
                        } else {
                            s.bg(theme.surface_2).text_color(theme.ink)
                        }
                    })
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.state.route = route;
                        this.state.engine_picker_open = false;
                        this.state.composer_plus_menu_open = false;
                        this.state.user_menu_open = false;
                        cx.notify();
                    }))
                    .child(route.localized_label(lang))
                    .when_some(badge, |el, (count, warm)| {
                        el.child(
                            div()
                                .px_2()
                                .py(px(1.0))
                                .rounded_full()
                                .bg(if warm {
                                    theme.warn_bg
                                } else {
                                    rgba(0x00000000)
                                })
                                .text_color(if warm { theme.warn_ink } else { theme.muted })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .child(count),
                        )
                    })
            })
            .collect();

        self.sync_chat_auto_scroll_before_render();

        let main_view = match self.state.route {
            Route::Home => home::render_home(self, &theme, cx),
            Route::Chat => chat::render_chat(self, &theme, cx),
            Route::CoWorkers => coworkers::render_coworkers(self, &theme, cx),
            Route::Approvals => approvals::render_approvals(&self.state, &theme, cx),
            Route::Routines => chat::render_chat(self, &theme, cx),
            Route::Computer => {
                settings::render_settings_with_tab(self, &theme, SettingsTab::SharedVm, cx)
            }
            Route::Plugins => {
                settings::render_settings_with_tab(self, &theme, SettingsTab::Plugins, cx)
            }
            Route::Engines => {
                settings::render_settings_with_tab(self, &theme, SettingsTab::General, cx)
            }
            Route::Imports => {
                settings::render_settings_with_tab(self, &theme, SettingsTab::Imports, cx)
            }
            Route::Models => models::render_models(self, &theme, cx),
            Route::Forge => forge::render_forge(self, &theme, cx),
            Route::Settings => settings::render_settings(self, &theme, cx),
            Route::Onboarding => onboarding::render_onboarding(self, &theme, cx),
        };

        let status_banner = self.state.status_banner.clone();

        let main_body = if matches!(self.state.route, Route::Home | Route::Chat) {
            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .overflow_hidden()
                .child(main_view)
                .into_any_element()
        } else {
            div()
                .id("main-scroll-area")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_8()
                .child(main_view)
                .into_any_element()
        };

        #[cfg(target_os = "macos")]
        let sidebar_top_pad = px(34.0);
        #[cfg(not(target_os = "macos"))]
        let sidebar_top_pad = px(12.0);

        #[cfg(target_os = "macos")]
        let sidebar_shortcut_hint = "⌘B";
        #[cfg(not(target_os = "macos"))]
        let sidebar_shortcut_hint = "Ctrl+B";

        #[cfg(target_os = "macos")]
        let search_shortcut_hint = "⌘K";
        #[cfg(not(target_os = "macos"))]
        let search_shortcut_hint = "Ctrl+K";

        let show_sidebar = self.state.sidebar_open
            && !(cfg!(debug_assertions)
                && std::env::var("EIGNA_BOTS_FIXTURE_SIDEBAR").as_deref() == Ok("0"));

        #[cfg(target_os = "macos")]
        let show_permissions_chip = !self.state.permissions.all_required_granted()
            && !self.state.permissions_banner_dismissed
            && self.state.route != Route::Settings;
        #[cfg(not(target_os = "macos"))]
        let show_permissions_chip = false;

        div()
            .id("eigna-bots-shell-root")
            .track_focus(&self.root_focus)
            .on_action(cx.listener(|this, _: &SelectAllConversation, window, cx| {
                this.handle_select_all_conversation(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CopyConversationSelection, window, cx| {
                this.handle_copy_conversation_selection(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ClearConversationSelection, _window, cx| {
                this.handle_clear_conversation_selection(cx);
            }))
            .on_key_down(cx.listener(Self::on_global_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev: &gpui::MouseDownEvent, _window, cx| {
                    if !this.chat_selection.dragging {
                        this.handle_clear_conversation_selection(cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                if !this.chat_selection.dragging {
                    return;
                }
                if ev.pressed_button != Some(MouseButton::Left) {
                    this.chat_selection.end_drag();
                    cx.notify();
                    return;
                }
                let entries = this.chat_text_layouts.borrow().clone();
                if let Some(pos) = hit_test_chat_text_position(&entries, ev.position, true) {
                    if this.chat_selection.head != Some(pos) {
                        this.chat_selection.update_drag(pos);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev: &MouseUpEvent, _window, cx| {
                    if this.chat_selection.dragging {
                        this.chat_selection.end_drag();
                        cx.notify();
                    }
                }),
            )
            .font_family(self.state.ui_font.gpui_family())
            .relative()
            .flex()
            .size_full()
            .bg(theme.canvas)
            .text_color(theme.ink)
            // Quiet sidebar (surface_1) separated by a crisp 1px hairline right border
            .when(show_sidebar, |root_el| {
                root_el.child(
                    div()
                        .w(px(280.0))
                        .h_full()
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .px_3()
                        .pb_3()
                        .pt(sidebar_top_pad)
                        .bg(theme.surface_1)
                        .border_r_1()
                        .border_color(theme.hairline_subtle)
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .gap_3()
                                // Brand header + crisp collapse button & `+` trigger (New Bot / New Group)
                                .child(
                                    div()
                                        .px_2()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("brand-home-btn")
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.route = Route::Home;
                                                    this.state.engine_picker_open = false;
                                                    this.state.composer_plus_menu_open = false;
                                                    this.state.sidebar_create_menu_open = false;
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child("Eigna Bots"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .id("sidebar-collapse-btn")
                                                        .size(px(28.0))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.surface_2)
                                                        .border_1()
                                                        .border_color(theme.line)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .hover(|s| {
                                                            s.bg(theme.surface_3)
                                                                .border_color(theme.line_strong)
                                                        })
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.set_sidebar_open(false, cx);
                                                            },
                                                        ))
                                                        .child(
                                                            svg()
                                                                .path("icons/panel-left.svg")
                                                                .size(px(14.0))
                                                                .text_color(theme.soft),
                                                        ),
                                                )
                                                .child({
                                                    let create_open =
                                                        self.state.sidebar_create_menu_open;
                                                    div()
                                                        .id("sidebar-create-trigger")
                                                        .size(px(28.0))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(if create_open {
                                                            theme.surface_3
                                                        } else {
                                                            theme.surface_2
                                                        })
                                                        .border_1()
                                                        .border_color(if create_open {
                                                            theme.line_strong
                                                        } else {
                                                            theme.line
                                                        })
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .hover(|s| {
                                                            s.bg(theme.surface_3)
                                                                .border_color(theme.line_strong)
                                                        })
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                let next = !this
                                                                    .state
                                                                    .sidebar_create_menu_open;
                                                                this.state.user_menu_open = false;
                                                                this.state.company_switcher_open =
                                                                    false;
                                                                this.state
                                                                    .sidebar_create_menu_open =
                                                                    next;
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(
                                                            svg()
                                                                .path("icons/plus.svg")
                                                                .size(px(15.0))
                                                                .text_color(theme.ink),
                                                        )
                                                }),
                                        ),
                                )
                            // Live interactive Search... ⌘K input
                            .child(
                                div()
                                    .px_3()
                                    .py_1p5()
                                    .rounded(px(10.0))
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.hairline_subtle)
                                    .hover(|s| s.border_color(theme.line))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div().flex_1().min_w_0().child(self.search_input.clone()),
                                    )
                                    .child(if self.state.sidebar_search_query.is_empty() {
                                        div()
                                            .px_1p5()
                                            .py(px(1.0))
                                            .rounded_md()
                                            .bg(theme.surface_3)
                                            .font_family(crate::theme::ui_mono_font_family())
                                            .text_size(px(11.0))
                                            .text_color(theme.ink_faint)
                                            .child(search_shortcut_hint)
                                            .into_any_element()
                                    } else {
                                        div()
                                            .id("sidebar-search-clear")
                                            .px_1p5()
                                            .py(px(1.0))
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.surface_3)
                                            .text_xs()
                                            .text_color(theme.soft)
                                            .hover(|s| s.text_color(theme.ink))
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.search_input.update(cx, |i, cx| i.clear(cx));
                                                this.state.sidebar_search_query.clear();
                                                cx.notify();
                                            }))
                                            .child("×")
                                            .into_any_element()
                                    }),
                            )
                            // Scrollable Bots & Groups roster (pinned first, zero duplicate threads)
                            .child(
                                div()
                                    .id("rail-conv-scroll")
                                    .w_full()
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(if roster_empty {
                                        div()
                                            .w_full()
                                            .px_2p5()
                                            .py_3()
                                            .text_xs()
                                            .text_color(theme.muted)
                                            .child(t(lang, "sidebar.noMatches"))
                                            .into_any_element()
                                    } else {
                                        div()
                                            .w_full()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .children(pinned_roster_rows)
                                            .when(has_both_pin_sections, |el| {
                                                el.child(
                                                    div()
                                                        .px_2p5()
                                                        .pt_2()
                                                        .pb_1()
                                                        .text_size(px(10.5))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink_faint)
                                                        .child(t(lang, "sidebar.other")),
                                                )
                                            })
                                            .children(unpinned_roster_rows)
                                            .into_any_element()
                                    }),
                            ),
                    )
                    // Bottom navigation (Routines, Models) + Org switcher + User pill
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .pt_2()
                            .children(nav_items)
                            .child({
                                let signed_in = self.state.eigna_account.clone();
                                let (profile_title, profile_sub) = sidebar_profile_lines(
                                    signed_in.as_ref(),
                                    &self.state.user_name,
                                    &self.state.company,
                                );
                                let initials = initials_for_name(&profile_title);
                                let memberships = signed_in
                                    .as_ref()
                                    .map(|a| a.memberships.clone())
                                    .unwrap_or_default();
                                let active_org_name = signed_in
                                    .as_ref()
                                    .map(|a| a.org_name.clone())
                                    .unwrap_or_else(|| self.state.company.clone());
                                let active_org_id = signed_in
                                    .as_ref()
                                    .map(|a| a.org_id.clone())
                                    .unwrap_or_default();
                                let active_org_logo = signed_in
                                    .as_ref()
                                    .and_then(|a| a.active_org_logo_url().map(str::to_string));
                                let can_switch_org = memberships.len() > 1;
                                let switcher_open =
                                    can_switch_org && self.state.company_switcher_open;

                                div()
                                    .mt_2()
                                    .pt_2()
                                    .border_t_1()
                                    .border_color(theme.line)
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    // Active company workspace + multi-company switcher
                                    .when(signed_in.is_some(), |el| {
                                        el.child(
                                            div()
                                                .id("sidebar-company-pill")
                                                .px_2p5()
                                                .py_1p5()
                                                .rounded_lg()
                                                .bg(theme.surface)
                                                .border_1()
                                                .border_color(if switcher_open {
                                                    theme.line_strong
                                                } else {
                                                    theme.line
                                                })
                                                .when(can_switch_org, |s| {
                                                    s.cursor_pointer()
                                                        .hover(|h| h.bg(theme.raised))
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.state.user_menu_open = false;
                                                                this.state.company_switcher_open =
                                                                    !this.state
                                                                        .company_switcher_open;
                                                                cx.notify();
                                                            },
                                                        ))
                                                })
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .flex()
                                                        .items_center()
                                                        .gap_2()
                                                        .child(crate::views::render_org_logo_badge(
                                                            active_org_logo.as_deref(),
                                                            18.0,
                                                            theme.ink,
                                                            theme.sunk,
                                                            theme.line,
                                                        ))
                                                        .child(
                                                            div()
                                                                .truncate()
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(theme.ink)
                                                                .child(active_org_name),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .text_xs()
                                                        .text_color(theme.muted)
                                                        .child(if can_switch_org {
                                                            "Switch ▾"
                                                        } else {
                                                            "Org"
                                                        }),
                                                ),
                                        )
                                        .when(switcher_open, |el| {
                                            el.child(
                                                div()
                                                    .p_1p5()
                                                    .rounded_lg()
                                                    .bg(theme.raised)
                                                    .border_1()
                                                    .border_color(theme.line_strong)
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1()
                                                    .children(memberships.into_iter().map(|m| {
                                                        let is_cur = m.org_id == active_org_id;
                                                        let slug = if m.org_slug.is_empty() {
                                                            m.org_id.clone()
                                                        } else {
                                                            m.org_slug.clone()
                                                        };
                                                        let row_logo =
                                                            crate::views::render_org_logo_badge(
                                                                m.logo_url(),
                                                                16.0,
                                                                if is_cur {
                                                                    theme.ok_ink
                                                                } else {
                                                                    theme.ink
                                                                },
                                                                if is_cur {
                                                                    theme.surface
                                                                } else {
                                                                    theme.sunk
                                                                },
                                                                if is_cur {
                                                                    theme.ok_ink
                                                                } else {
                                                                    theme.line
                                                                },
                                                            );
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "sidebar-org-{}",
                                                                slug
                                                            )))
                                                            .px_2p5()
                                                            .py_1()
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(if is_cur {
                                                                theme.ok_bg
                                                            } else {
                                                                rgba(0x00000000)
                                                            })
                                                            .hover(|s| s.bg(theme.sunk))
                                                            .flex()
                                                            .items_center()
                                                            .justify_between()
                                                            .gap_2()
                                                            .on_click(cx.listener(
                                                                move |this, _ev, _window, cx| {
                                                                    if !is_cur {
                                                                        this.trigger_switch_eigna_org(
                                                                            slug.clone(),
                                                                            cx,
                                                                        );
                                                                    } else {
                                                                        this.state
                                                                            .company_switcher_open =
                                                                            false;
                                                                        cx.notify();
                                                                    }
                                                                },
                                                            ))
                                                            .child(
                                                                div()
                                                                    .min_w_0()
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap_2()
                                                                    .child(row_logo)
                                                                    .child(
                                                                        div()
                                                                            .truncate()
                                                                            .text_xs()
                                                                            .font_weight(
                                                                                FontWeight::MEDIUM,
                                                                            )
                                                                            .text_color(if is_cur {
                                                                                theme.ok_ink
                                                                            } else {
                                                                                theme.ink
                                                                            })
                                                                            .child(
                                                                                m.org_display_name,
                                                                            ),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex_shrink_0()
                                                                    .text_size(px(10.5))
                                                                    .text_color(theme.muted)
                                                                    .child(if is_cur {
                                                                        "Active"
                                                                    } else {
                                                                        ""
                                                                    }),
                                                            )
                                                    })),
                                            )
                                        })
                                    })
                                    // Codex / GrokBot / Herdr-style Update control directly ABOVE the User row
                                    .child(match &self.state.update_state {
                                        UpdateState::Available { version, .. } => {
                                            let ver_label = version.clone();
                                            div()
                                                .p_2p5()
                                                .rounded_xl()
                                                .bg(theme.surface_2)
                                                .border_1()
                                                .border_color(theme.line_strong)
                                                .flex()
                                                .flex_col()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1p5()
                                                                .child(
                                                                    div()
                                                                        .size(px(6.0))
                                                                        .rounded_full()
                                                                        .bg(theme.info_ink),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(
                                                                            FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(theme.ink)
                                                                        .child(format!(
                                                                            "Update v{ver_label}"
                                                                        )),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("sidebar-update-notes-btn")
                                                                .cursor_pointer()
                                                                .text_size(px(11.0))
                                                                .text_color(theme.muted)
                                                                .hover(|s| s.text_color(theme.ink))
                                                                .on_click(cx.listener(
                                                                    |this, _ev, _window, cx| {
                                                                        this.state
                                                                            .update_modal_open =
                                                                            true;
                                                                        this.state.user_menu_open =
                                                                            false;
                                                                        cx.notify();
                                                                    },
                                                                ))
                                                                .child("Details"),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .id("sidebar-update-download-btn")
                                                        .w_full()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.trigger_download_update(cx);
                                                            },
                                                        ))
                                                        .child("Download"),
                                                )
                                                .into_any_element()
                                        }
                                        UpdateState::Downloading { version, percent } => {
                                            let pct = (*percent).min(100);
                                            let bar_w = (228.0 * (pct as f32 / 100.0)).max(6.0);
                                            div()
                                                .id("sidebar-update-downloading-card")
                                                .cursor_pointer()
                                                .p_2p5()
                                                .rounded_xl()
                                                .bg(theme.surface_2)
                                                .border_1()
                                                .border_color(theme.line)
                                                .flex()
                                                .flex_col()
                                                .gap_1p5()
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.update_modal_open = true;
                                                    this.state.user_menu_open = false;
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(theme.ink)
                                                                .child(format!(
                                                                    "Downloading v{version}"
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .font_family(
                                                                    crate::theme::ui_mono_font_family(),
                                                                )
                                                                .text_size(px(11.0))
                                                                .text_color(theme.soft)
                                                                .child(format!("{pct}%")),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .w_full()
                                                        .h(px(4.0))
                                                        .rounded_full()
                                                        .bg(theme.surface_3)
                                                        .overflow_hidden()
                                                        .child(
                                                            div()
                                                                .w(px(bar_w))
                                                                .h_full()
                                                                .rounded_full()
                                                                .bg(theme.accent),
                                                        ),
                                                )
                                                .into_any_element()
                                        }
                                        UpdateState::ReadyToRestart { version, .. } => div()
                                            .p_2p5()
                                            .rounded_xl()
                                            .bg(theme.ok_bg)
                                            .border_1()
                                            .border_color(theme.ok_ink)
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .size(px(6.0))
                                                            .rounded_full()
                                                            .bg(theme.ok_ink),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.ok_ink)
                                                            .child(format!("v{version} ready")),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .id("sidebar-update-restart-btn")
                                                    .w_full()
                                                    .py_1p5()
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.accent)
                                                    .text_color(theme.accent_ink)
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.trigger_restart_to_update(cx);
                                                        },
                                                    ))
                                                    .child("Restart to update"),
                                            )
                                            .into_any_element(),
                                        UpdateState::Checking => div()
                                            .px_2p5()
                                            .py_1()
                                            .rounded_lg()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .text_size(px(11.0))
                                            .text_color(theme.muted)
                                            .child(format!("v{CURRENT_APP_VERSION}"))
                                            .child("Checking…")
                                            .into_any_element(),
                                        UpdateState::Error(_) => div()
                                            .id("sidebar-update-error-btn")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_lg()
                                            .cursor_pointer()
                                            .bg(theme.danger_bg)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .text_size(px(11.0))
                                            .text_color(theme.danger_ink)
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.update_modal_open = true;
                                                this.state.user_menu_open = false;
                                                cx.notify();
                                            }))
                                            .child("Update check failed")
                                            .child("Retry")
                                            .into_any_element(),
                                        UpdateState::Idle | UpdateState::UpToDate { .. } => div()
                                            .px_2()
                                            .py_1()
                                            .rounded_lg()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_1()
                                            .text_size(px(11.0))
                                            .text_color(theme.muted)
                                            .child(
                                                div()
                                                    .id("sidebar-version-changelog-btn")
                                                    .px_1p5()
                                                    .py(px(1.5))
                                                    .rounded_md()
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.bg(theme.surface_2).text_color(theme.ink)
                                                    })
                                                    .font_family(
                                                        crate::theme::ui_mono_font_family(),
                                                    )
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.state.changelog_modal_open = true;
                                                            this.state.user_menu_open = false;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child(format!("v{CURRENT_APP_VERSION}")),
                                            )
                                            .child(
                                                div()
                                                    .id("sidebar-update-trigger-btn")
                                                    .px_1p5()
                                                    .py(px(1.5))
                                                    .rounded_md()
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.bg(theme.surface_2).text_color(theme.ink)
                                                    })
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.state.update_modal_open = true;
                                                            this.state.user_menu_open = false;
                                                            this.trigger_check_for_updates(true, cx);
                                                        },
                                                    ))
                                                    .child("Check updates"),
                                            )
                                            .into_any_element(),
                                    })
                                    // Bottom User row: opens upward mini dropdown menu (Settings, Updates, Appearance, Sign out)
                                    .child({
                                        let menu_open = self.state.user_menu_open;
                                        let is_signed_in = signed_in.is_some();
                                        div()
                                            .id("sidebar-user-menu-trigger")
                                            .w_full()
                                            .px_2()
                                            .py_1p5()
                                            .rounded_lg()
                                            .cursor_pointer()
                                            .bg(if menu_open {
                                                theme.surface_3
                                            } else {
                                                rgba(0x00000000)
                                            })
                                            .border_1()
                                            .border_color(if menu_open {
                                                theme.line
                                            } else {
                                                rgba(0x00000000)
                                            })
                                            .hover(|s| s.bg(theme.surface_2))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.toggle_user_menu();
                                                cx.notify();
                                            }))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2p5()
                                                    .child(
                                                        div()
                                                            .relative()
                                                            .size(px(28.0))
                                                            .flex_shrink_0()
                                                            .rounded_full()
                                                            .bg(if is_signed_in {
                                                                theme.ok_bg
                                                            } else {
                                                                theme.sunk
                                                            })
                                                            .border_1()
                                                            .border_color(if is_signed_in {
                                                                theme.ok_ink
                                                            } else {
                                                                theme.line
                                                            })
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(if is_signed_in {
                                                                theme.ok_ink
                                                            } else {
                                                                theme.soft
                                                            })
                                                            .child(initials)
                                                            .when(is_signed_in, |badge| {
                                                                badge.child(
                                                                    div()
                                                                        .absolute()
                                                                        .bottom(px(-1.0))
                                                                        .right(px(-1.0))
                                                                        .size(px(8.0))
                                                                        .rounded_full()
                                                                        .bg(theme.ok_ink)
                                                                        .border_1()
                                                                        .border_color(
                                                                            theme.surface_1,
                                                                        ),
                                                                )
                                                            }),
                                                    )
                                                    .child({
                                                        let active_plan =
                                                            self.state.cloud_quota.plan;
                                                        let trial_label =
                                                            self.state.trial_badge_label();
                                                        let show_plan_badge = trial_label.is_some()
                                                            || active_cloud_plan_badge_label(
                                                                active_plan,
                                                            )
                                                            .is_some();
                                                        let has_sub = profile_sub.is_some();
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(2.0))
                                                            .child(
                                                                div()
                                                                    .min_w_0()
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap_1p5()
                                                                    .child(
                                                                        div()
                                                                            .min_w_0()
                                                                            .truncate()
                                                                            .text_xs()
                                                                            .font_weight(
                                                                                FontWeight::MEDIUM,
                                                                            )
                                                                            .text_color(theme.ink)
                                                                            .child(profile_title),
                                                                    )
                                                                    .when(
                                                                        has_sub && show_plan_badge,
                                                                        |row| {
                                                                            if let Some(ref t_lbl) =
                                                                                trial_label
                                                                            {
                                                                                row.child(
                                                                                    render_trial_badge(
                                                                                        "sidebar-trial-badge",
                                                                                        t_lbl.clone(),
                                                                                        PlanBadgeSize::Compact,
                                                                                        &theme,
                                                                                    ),
                                                                                )
                                                                            } else {
                                                                                row.child(
                                                                                    render_plan_badge(
                                                                                        "sidebar-plan-badge",
                                                                                        active_plan,
                                                                                        PlanBadgeSize::Compact,
                                                                                        self,
                                                                                        &theme,
                                                                                        cx,
                                                                                    ),
                                                                                )
                                                                            }
                                                                        },
                                                                    ),
                                                            )
                                                            .when_some(profile_sub, |el, sub| {
                                                                el.child(
                                                                    div()
                                                                        .truncate()
                                                                        .text_size(px(11.0))
                                                                        .text_color(theme.muted)
                                                                        .child(sub),
                                                                )
                                                            })
                                                            .when(
                                                                !has_sub && show_plan_badge,
                                                                |el| {
                                                                    el.child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .child(if let Some(ref t_lbl) =
                                                                                trial_label
                                                                            {
                                                                                render_trial_badge(
                                                                                    "sidebar-trial-badge",
                                                                                    t_lbl.clone(),
                                                                                    PlanBadgeSize::Compact,
                                                                                    &theme,
                                                                                )
                                                                            } else {
                                                                                render_plan_badge(
                                                                                    "sidebar-plan-badge",
                                                                                    active_plan,
                                                                                    PlanBadgeSize::Compact,
                                                                                    self,
                                                                                    &theme,
                                                                                    cx,
                                                                                )
                                                                            }),
                                                                    )
                                                                },
                                                            )
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_xs()
                                                    .text_color(theme.muted)
                                                    .child(if menu_open { "⌄" } else { "⌃" }),
                                            )
                                    })
                            }),
                    ),
            )
                },
            )
            // Main stage (canvas) with zero muddy shadows
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(theme.canvas)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    // Calm collapsed-sidebar top bar: accessible top-left Show Bots button (Cmd/Ctrl+B) + quick nav
                    .when(!show_sidebar, |el| {
                        #[cfg(target_os = "macos")]
                        let bar_left_pad = px(82.0);
                        #[cfg(not(target_os = "macos"))]
                        let bar_left_pad = px(16.0);

                        el.child(
                            div()
                                .w_full()
                                .flex_shrink_0()
                                .pl(bar_left_pad)
                                .pr_4()
                                .py_2()
                                .bg(theme.canvas)
                                .border_b_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .id("sidebar-expand-btn")
                                        .px_2p5()
                                        .py(px(5.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.surface_1)
                                        .border_1()
                                        .border_color(theme.line)
                                        .hover(|s| {
                                            s.bg(theme.surface_2)
                                                .border_color(theme.line_strong)
                                        })
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.set_sidebar_open(true, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/panel-left.svg")
                                                .size(px(14.0))
                                                .text_color(theme.ink),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(t(lang, "sidebar.showBots")),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py(px(0.5))
                                                .rounded_md()
                                                .bg(theme.surface_3)
                                                .font_family(crate::theme::ui_mono_font_family())
                                                .text_size(px(10.0))
                                                .text_color(theme.muted)
                                                .child(sidebar_shortcut_hint),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .when(self.state.route != Route::Home, |row| {
                                            row.child(
                                                div()
                                                    .id("collapsed-nav-home")
                                                    .px_2p5()
                                                    .py(px(5.0))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.surface_1)
                                                    .border_1()
                                                    .border_color(theme.line)
                                                    .hover(|s| s.bg(theme.surface_2))
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.soft)
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.state.route = Route::Home;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child(t(lang, "nav.home")),
                                            )
                                        })
                                        .child(
                                            div()
                                                .id("collapsed-nav-models")
                                                .px_2p5()
                                                .py(px(5.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(if self.state.route == Route::Models {
                                                    theme.surface_3
                                                } else {
                                                    theme.surface_1
                                                })
                                                .border_1()
                                                .border_color(theme.line)
                                                .hover(|s| s.bg(theme.surface_2))
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.route = Route::Models;
                                                    cx.notify();
                                                }))
                                                .child(t(lang, "nav.models")),
                                        )
                                        .child(
                                            div()
                                                .id("collapsed-nav-settings")
                                                .px_2p5()
                                                .py(px(5.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(if self.state.route == Route::Settings {
                                                    theme.surface_3
                                                } else {
                                                    theme.surface_1
                                                })
                                                .border_1()
                                                .border_color(theme.line)
                                                .hover(|s| s.bg(theme.surface_2))
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.open_settings(SettingsTab::General);
                                                    cx.notify();
                                                }))
                                                .child(
                                                    svg()
                                                        .path("icons/settings.svg")
                                                        .size(px(13.0))
                                                        .text_color(theme.soft),
                                                )
                                                .child(t(lang, "nav.settings")),
                                        ),
                                ),
                        )
                    })
                    .when_some(status_banner, |el, message| {
                        let show_subscribe_cta = self.state.cloud_upgrade_notice.is_some()
                            && !self.state.cloud_quota.plan.allows_cloud();
                        el.child(
                            div()
                                .px_5()
                                .py_2()
                                .bg(theme.surface_1)
                                .border_b_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(theme.ink)
                                        .child(message),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .flex_shrink_0()
                                        .when(show_subscribe_cta, |row| {
                                            row.child(
                                                div()
                                                    .id("banner-cloud-subscribe")
                                                    .px_3()
                                                    .py(px(3.5))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.accent)
                                                    .text_color(theme.accent_ink)
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.state.open_cloud_subscribe_modal();
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child("Subscribe"),
                                            )
                                        })
                                        .child(
                                            div()
                                                .id("dismiss-banner")
                                                .px_2()
                                                .py_1()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.muted)
                                                .hover(|s| s.text_color(theme.ink))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.status_banner = None;
                                                    cx.notify();
                                                }))
                                                .child("Dismiss"),
                                        ),
                                ),
                        )
                    })
                    .when(show_permissions_chip, |el| {
                        el.child(
                            div()
                                .px_5()
                                .py_2()
                                .bg(theme.warn_bg)
                                .border_b_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.warn_ink)
                                        .child("Mac permissions needed for screen and input."),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("post-login-open-perm-settings")
                                                .px_2p5()
                                                .py(px(3.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.surface_2)
                                                .border_1()
                                                .border_color(theme.line_strong)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .on_click(cx.listener(
                                                    |this, _ev, _window, cx| {
                                                        this.state.route = Route::Settings;
                                                        this.state.settings_tab =
                                                            SettingsTab::General;
                                                        cx.notify();
                                                    },
                                                ))
                                                .child("Settings"),
                                        )
                                        .child(
                                            div()
                                                .id("post-login-dismiss-perm-chip")
                                                .px_1p5()
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.warn_ink)
                                                .on_click(cx.listener(
                                                    |this, _ev, _window, cx| {
                                                        this.state.permissions_banner_dismissed =
                                                            true;
                                                        cx.notify();
                                                    },
                                                ))
                                                .child("×"),
                                        ),
                                ),
                        )
                    })
                    .child(main_body),
            )
            // Click-to-inspect full-body 3D Eigna Bot Liquid Glass modal
            .when_some(
                self.state.inspected_coworker_id.clone(),
                |el, inspect_id| {
                    let cw = self
                        .state
                        .coworker_by_id(&inspect_id)
                        .or_else(|| self.state.coworkers.first());
                    let (cw_target_id, _name, role, outfit_override, runtime_mode, is_immutable) = match cw {
                        Some(c) => (
                            c.id.clone(),
                            c.name.clone(),
                            c.role.clone(),
                            c.outfit_id.as_deref(),
                            c.runtime_mode,
                            is_immutable_orchestrator_bot(c),
                        ),
                        None => (
                            inspect_id.clone(),
                            "Bot".to_string(),
                            "Assistant".to_string(),
                            None,
                            SandboxRuntimeMode::LocalFree,
                            false,
                        ),
                    };
                    let cloud_status = self.state.coworker_cloud_status(&cw_target_id);
                    let inspector_placement = self.state.bot_device_placement(&cw_target_id);
                    let (chip_bg, chip_ink) = match cloud_status {
                        CloudVmPowerState::LocalOnly => (theme.ok_bg, theme.ok_ink),
                        CloudVmPowerState::Awake => (theme.info_bg, theme.info_ink),
                        CloudVmPowerState::Sleeping => (theme.sunk, theme.muted),
                        CloudVmPowerState::UpgradeRequired => (theme.warn_bg, theme.warn_ink),
                    };
                    let is_local = runtime_mode == SandboxRuntimeMode::LocalFree;
                    let is_cloud = runtime_mode == SandboxRuntimeMode::EignaCloud;
                    let cw_id_local = cw_target_id.clone();
                    let cw_id_cloud = cw_target_id.clone();
                    let cw_id_del_prompt = cw_target_id.clone();
                    let cw_id_del_confirm = cw_target_id.clone();
                    let confirm_del_active = self.state.confirm_delete_bot_id.as_deref()
                        == Some(cw_target_id.as_str());
                    let inspector_devices: Vec<(String, String, bool)> = self
                        .state
                        .workspace_devices
                        .iter()
                        .map(|d| (d.device_id.clone(), d.effective_name(), d.online || d.is_current_device))
                        .collect();
                    let inspector_bot_id = cw_target_id;
                    let inspector_upgrade = self.state.cloud_upgrade_notice.clone();
                    let dna =
                        derive_coworker_bot_dna(&self.state.company, &inspect_id, outfit_override);
                    let inspect_img = cw
                        .map(|c| image_for_coworker(&self.state.company, c))
                        .unwrap_or_else(|| dna.image());
                    el.child(
                        div()
                            .id("bot-inspector-backdrop")
                            .absolute()
                            .inset_0()
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                                cx.stop_propagation();
                            })
                            .bg(rgba(0x0b0c0e66))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.state.inspected_coworker_id = None;
                                this.state.confirm_delete_bot_id = None;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .id("bot-inspector-card")
                                    .w(px(396.0))
                                    .p_6()
                                    .rounded(px(20.0))
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap_4()
                                    .on_click(|_ev, _window, cx| {
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        div()
                                            .size(px(220.0))
                                            .rounded(px(20.0))
                                            .overflow_hidden()
                                            .border_1()
                                            .border_color(theme.line)
                                            .child(
                                                img(inspect_img)
                                                    .size_full()
                                                    .rounded(px(20.0))
                                                    .object_fit(ObjectFit::Cover),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .child(self.bot_rename_input.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("inspector-save-bot-name")
                                                            .flex_shrink_0()
                                                            .px_3()
                                                            .py(px(6.0))
                                                            .rounded(px(8.0))
                                                            .cursor_pointer()
                                                            .bg(theme.sunk)
                                                            .border_1()
                                                            .border_color(theme.line)
                                                            .hover(|s| s.border_color(theme.line_strong))
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.ink)
                                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                                this.save_inspected_bot_name(cx);
                                                            }))
                                                            .child("Rename"),
                                                    ),
                                            )
                                            .when(is_immutable, |el| {
                                                el.child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .text_color(theme.muted)
                                                        .child("Built-in Bot · cannot be deleted"),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .text_color(theme.soft)
                                                    .child(format!("{role} · {}", dna.outfit.name)),
                                            )
                                            .child(
                                                div()
                                                    .mt_1()
                                                    .px_2p5()
                                                    .py(px(2.0))
                                                    .rounded_full()
                                                    .bg(chip_bg)
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(chip_ink)
                                                    .child(
                                                        div()
                                                            .size(px(6.0))
                                                            .rounded_full()
                                                            .bg(if inspector_placement.online {
                                                                theme.ok_ink
                                                            } else {
                                                                theme.muted
                                                            }),
                                                    )
                                                    .child(inspector_placement.label.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .p_2()
                                            .rounded_xl()
                                            .bg(theme.surface_1)
                                            .border_1()
                                            .border_color(theme.line)
                                            .flex()
                                            .flex_col()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .id("inspector-rt-local")
                                                    .w_full()
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(if is_local {
                                                        theme.accent
                                                    } else {
                                                        theme.surface_2
                                                    })
                                                    .border_1()
                                                    .border_color(if is_local {
                                                        theme.accent
                                                    } else {
                                                        theme.line
                                                    })
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if is_local {
                                                        theme.accent_ink
                                                    } else {
                                                        theme.ink
                                                    })
                                                    .flex()
                                                    .justify_center()
                                                    .on_click(cx.listener(
                                                        move |this, _ev, _window, cx| {
                                                            this.set_coworker_runtime_mode(
                                                                &cw_id_local,
                                                                SandboxRuntimeMode::LocalFree,
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                                    .child(
                                                        SandboxRuntimeMode::LocalFree
                                                            .segmented_label(),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .id("inspector-rt-cloud")
                                                    .w_full()
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(if is_cloud {
                                                        theme.accent
                                                    } else {
                                                        theme.surface_2
                                                    })
                                                    .border_1()
                                                    .border_color(if is_cloud {
                                                        theme.accent
                                                    } else {
                                                        theme.line
                                                    })
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if is_cloud {
                                                        theme.accent_ink
                                                    } else {
                                                        theme.ink
                                                    })
                                                    .flex()
                                                    .justify_center()
                                                    .on_click(cx.listener(
                                                        move |this, _ev, _window, cx| {
                                                            this.set_coworker_runtime_mode(
                                                                &cw_id_cloud,
                                                                SandboxRuntimeMode::EignaCloud,
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                                    .child(
                                                        SandboxRuntimeMode::EignaCloud
                                                            .segmented_label(),
                                                    ),
                                            )
                                            .when(inspector_devices.len() > 1, |el| {
                                                el.child(
                                                    div()
                                                        .pt_1()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .flex_wrap()
                                                        .gap_1()
                                                        .children(inspector_devices.into_iter().map(
                                                            |(dev_id, dev_name, dev_online)| {
                                                                let active = !is_cloud
                                                                    && inspector_placement
                                                                        .device_id
                                                                        .as_deref()
                                                                        == Some(dev_id.as_str());
                                                                let bot_id = inspector_bot_id.clone();
                                                                let target_id = dev_id.clone();
                                                                div()
                                                                    .id(SharedString::from(format!(
                                                                        "inspector-dev-{dev_id}"
                                                                    )))
                                                                    .px_2p5()
                                                                    .py(px(3.0))
                                                                    .rounded_full()
                                                                    .cursor_pointer()
                                                                    .bg(if active {
                                                                        theme.accent
                                                                    } else {
                                                                        theme.surface_2
                                                                    })
                                                                    .border_1()
                                                                    .border_color(if active {
                                                                        theme.accent
                                                                    } else {
                                                                        theme.line
                                                                    })
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap_1()
                                                                    .text_size(px(11.0))
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(if active {
                                                                        theme.accent_ink
                                                                    } else {
                                                                        theme.ink
                                                                    })
                                                                    .on_click(cx.listener(
                                                                        move |this, _ev, _window, cx| {
                                                                            this.assign_coworker_host_device(
                                                                                &bot_id,
                                                                                Some(target_id.clone()),
                                                                                cx,
                                                                            );
                                                                        },
                                                                    ))
                                                                    .child(
                                                                        div()
                                                                            .size(px(5.5))
                                                                            .rounded_full()
                                                                            .bg(if active {
                                                                                theme.accent_ink
                                                                            } else if dev_online {
                                                                                theme.ok_ink
                                                                            } else {
                                                                                theme.muted
                                                                            }),
                                                                    )
                                                                    .child(dev_name)
                                                            },
                                                        )),
                                                )
                                            })
                                            .when_some(inspector_upgrade, |el, note| {
                                                el.child(
                                                    div()
                                                        .px_2p5()
                                                        .py_2()
                                                        .rounded_lg()
                                                        .bg(theme.warn_bg)
                                                        .border_1()
                                                        .border_color(theme.warn_ink)
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .text_size(px(11.0))
                                                                .line_height(px(15.0))
                                                                .text_color(theme.warn_ink)
                                                                .child(note),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("inspector-cloud-subscribe")
                                                                .flex_shrink_0()
                                                                .px_2p5()
                                                                .py(px(4.5))
                                                                .rounded_full()
                                                                .cursor_pointer()
                                                                .bg(theme.accent)
                                                                .text_color(theme.accent_ink)
                                                                .text_size(px(11.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .on_click(cx.listener(
                                                                    |this, _ev, _window, cx| {
                                                                        this.state
                                                                            .open_cloud_subscribe_modal();
                                                                        cx.notify();
                                                                    },
                                                                ))
                                                                .child("Subscribe"),
                                                        ),
                                                )
                                            }),
                                    )
                                    .when(!is_immutable && confirm_del_active, |el| {
                                        let cw_del_ok = cw_id_del_confirm.clone();
                                        el.child(
                                            div()
                                                .w_full()
                                                .p_2p5()
                                                .rounded_xl()
                                                .bg(theme.danger_bg)
                                                .border_1()
                                                .border_color(theme.danger_ink)
                                                .flex()
                                                .flex_col()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.danger_ink)
                                                        .child(if is_cloud {
                                                            "Delete this Bot, destroy its Cloud microVM, and remove its local workspace?"
                                                        } else {
                                                            "Delete this Bot, its conversations, and its local workspace?"
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_end()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .id("inspector-cancel-delete-bot")
                                                                .px_3()
                                                                .py_1()
                                                                .rounded_full()
                                                                .cursor_pointer()
                                                                .bg(theme.surface_2)
                                                                .border_1()
                                                                .border_color(theme.line)
                                                                .text_xs()
                                                                .text_color(theme.ink)
                                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                                    this.state.confirm_delete_bot_id = None;
                                                                    cx.notify();
                                                                }))
                                                                .child("Cancel"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("inspector-confirm-delete-bot")
                                                                .px_3()
                                                                .py_1()
                                                                .rounded_full()
                                                                .cursor_pointer()
                                                                .bg(theme.danger_ink)
                                                                .text_xs()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(theme.canvas)
                                                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                                    this.delete_bot_and_cleanup(&cw_del_ok, cx);
                                                                }))
                                                                .child("Confirm delete"),
                                                        ),
                                                ),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w_full()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .when(!is_immutable && !confirm_del_active, |el| {
                                                        let cw_del_btn = cw_id_del_prompt.clone();
                                                        el.child(
                                                            div()
                                                                .id("inspector-delete-bot-btn")
                                                                .px_3()
                                                                .py_2()
                                                                .rounded_full()
                                                                .cursor_pointer()
                                                                .bg(theme.danger_bg)
                                                                .text_color(theme.danger_ink)
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                                    this.state.confirm_delete_bot_id =
                                                                        Some(cw_del_btn.clone());
                                                                    cx.notify();
                                                                }))
                                                                .child("Delete Bot"),
                                                        )
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .id("customize-bot-btn")
                                                            .px_4()
                                                            .py_2()
                                                            .rounded_full()
                                                            .cursor_pointer()
                                                            .bg(theme.sunk)
                                                            .border_1()
                                                            .border_color(theme.line)
                                                            .text_color(theme.ink)
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .on_click(cx.listener(
                                                                |this, _ev, _window, cx| {
                                                                    this.state.inspected_coworker_id = None;
                                                                    this.state.confirm_delete_bot_id = None;
                                                                    this.state.route = Route::Forge;
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child("Edit look"),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("close-bot-inspector")
                                                            .px_4()
                                                            .py_2()
                                                            .rounded_full()
                                                            .cursor_pointer()
                                                            .bg(theme.accent)
                                                            .text_color(theme.accent_ink)
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .on_click(cx.listener(
                                                                |this, _ev, _window, cx| {
                                                                    this.state.inspected_coworker_id = None;
                                                                    this.state.confirm_delete_bot_id = None;
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child("Close"),
                                                    ),
                                            ),
                                    ),
                            ),
                    )
                },
            )
            // Floating upward mini-dropdown above bottom-left User row (never clipped by sidebar overflow)
            .when(self.state.user_menu_open, |el| {
                let is_signed_in = self.state.eigna_account.is_some();
                let active_account_email = self
                    .state
                    .eigna_account
                    .as_ref()
                    .map(|a| a.email.clone())
                    .unwrap_or_default();
                let active_org_id = self
                    .state
                    .eigna_account
                    .as_ref()
                    .map(|a| a.org_id.clone())
                    .unwrap_or_default();
                let account_memberships = self
                    .state
                    .eigna_account
                    .as_ref()
                    .map(|a| a.memberships.clone())
                    .unwrap_or_default();
                let (next_theme_label, theme_icon_path) = match self.state.theme_mode {
                    ThemeMode::Light => ("Switch to Dark", "icons/moon.svg"),
                    ThemeMode::Dark => ("Switch to Light", "icons/sun.svg"),
                };
                let update_menu_label = self.state.user_menu_update_label();
                let update_has_badge = self.state.update_state.has_actionable_update();
                let devices_menu_label = self.state.user_menu_devices_label();
                let current_device_short = self.state.current_device.effective_name();
                #[cfg(target_os = "macos")]
                let settings_hint = "⌘,";
                #[cfg(not(target_os = "macos"))]
                let settings_hint = "Ctrl+,";

                let menu_icon_slot = |icon_path: &'static str, color: Rgba| {
                    div()
                        .w(px(16.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .child(svg().path(icon_path).size(px(14.5)).text_color(color))
                };

                el.child(
                    div()
                        .id("user-menu-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.user_menu_open = false;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("sidebar-user-menu-popover")
                                .absolute()
                                .bottom(px(58.0))
                                .left(px(12.0))
                                .w(px(276.0))
                                .p_1p5()
                                .rounded(px(14.0))
                                .bg(theme.raised)
                                .border_1()
                                .border_color(theme.line_strong)
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .on_click(|_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                .when(is_signed_in && !active_account_email.is_empty(), |menu| {
                                    menu.child(
                                        div()
                                            .px_2p5()
                                            .pt_1p5()
                                            .pb_1()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_size(px(10.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.muted)
                                                    .child("ACCOUNT"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.ink)
                                                    .truncate()
                                                    .child(active_account_email.clone()),
                                            ),
                                    )
                                    .when(account_memberships.len() > 1, |m| {
                                        m.child(
                                            div()
                                                .px_2p5()
                                                .pt_1()
                                                .pb(px(2.0))
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.muted)
                                                .child("COMPANIES"),
                                        )
                                        .children(account_memberships.iter().map(|org| {
                                            let is_current = org.org_id == active_org_id;
                                            let slug = org.org_slug.clone();
                                            let label = org.org_display_name.clone();
                                            div()
                                                .id(SharedString::from(format!(
                                                    "user-menu-org-{}",
                                                    org.org_id
                                                )))
                                                .pl_4()
                                                .pr_2p5()
                                                .py_1p5()
                                                .rounded_lg()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(theme.sunk))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.state.user_menu_open = false;
                                                        if !is_current {
                                                            this.trigger_switch_eigna_org(
                                                                slug.clone(),
                                                                cx,
                                                            );
                                                        } else {
                                                            cx.notify();
                                                        }
                                                    },
                                                ))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(if is_current {
                                                            FontWeight::SEMIBOLD
                                                        } else {
                                                            FontWeight::NORMAL
                                                        })
                                                        .text_color(if is_current {
                                                            theme.ink
                                                        } else {
                                                            theme.soft
                                                        })
                                                        .truncate()
                                                        .child(label),
                                                )
                                                .when(is_current, |row| {
                                                    row.child(
                                                        div()
                                                            .size(px(6.0))
                                                            .rounded_full()
                                                            .bg(theme.ok_ink)
                                                            .flex_shrink_0(),
                                                    )
                                                })
                                        }))
                                    })
                                    .child(div().h(px(1.0)).my_1().bg(theme.hairline_subtle))
                                })
                                .child(
                                    div()
                                        .id("user-menu-settings")
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.sunk))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.open_settings(SettingsTab::General);
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2p5()
                                                .min_w_0()
                                                .child(menu_icon_slot(
                                                    "icons/settings.svg",
                                                    theme.soft,
                                                ))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink)
                                                        .child(t(lang, "nav.settings")),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .font_family(crate::theme::ui_mono_font_family())
                                                .text_size(px(11.0))
                                                .text_color(theme.muted)
                                                .child(settings_hint),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("user-menu-devices")
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.sunk))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.open_settings(SettingsTab::Devices);
                                            this.trigger_sync_devices(false, cx);
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2p5()
                                                .flex_shrink_0()
                                                .child(menu_icon_slot(
                                                    "icons/laptop.svg",
                                                    theme.soft,
                                                ))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(theme.ink)
                                                                .child(devices_menu_label),
                                                        )
                                                        .child(
                                                            div()
                                                                .size(px(6.0))
                                                                .rounded_full()
                                                                .bg(theme.ok_ink)
                                                                .flex_shrink_0(),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_right()
                                                .truncate()
                                                .text_size(px(10.5))
                                                .text_color(theme.muted)
                                                .child(current_device_short),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("user-menu-updates")
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.sunk))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.user_menu_open = false;
                                            match this.state.update_state {
                                                UpdateState::Available { .. } => {
                                                    this.trigger_download_update(cx);
                                                }
                                                UpdateState::ReadyToRestart { .. } => {
                                                    this.trigger_restart_to_update(cx);
                                                }
                                                UpdateState::Downloading { .. } => {
                                                    this.state.update_modal_open = true;
                                                    cx.notify();
                                                }
                                                _ => {
                                                    this.state.update_modal_open = true;
                                                    this.trigger_check_for_updates(true, cx);
                                                }
                                            }
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2p5()
                                                .min_w_0()
                                                .child(menu_icon_slot(
                                                    "icons/refresh-cw.svg",
                                                    theme.soft,
                                                ))
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(if update_has_badge {
                                                            theme.info_ink
                                                        } else {
                                                            theme.ink
                                                        })
                                                        .child(update_menu_label),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .font_family(crate::theme::ui_mono_font_family())
                                                .text_size(px(10.5))
                                                .text_color(theme.muted)
                                                .child(format!("v{CURRENT_APP_VERSION}")),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("user-menu-theme")
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.sunk))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            let next = this.state.theme_mode.toggle();
                                            this.state.user_menu_open = false;
                                            this.set_theme_mode(next, cx);
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2p5()
                                                .min_w_0()
                                                .child(menu_icon_slot(theme_icon_path, theme.soft))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink)
                                                        .child(next_theme_label),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_size(px(11.0))
                                                .text_color(theme.muted)
                                                .child(self.state.theme_mode.label()),
                                        ),
                                )
                                .child(div().h(px(1.0)).my_1().bg(theme.hairline_subtle))
                                .when(is_signed_in, |menu| {
                                    menu.child(
                                        div()
                                            .id("user-menu-switch-account")
                                            .px_2p5()
                                            .py_2()
                                            .rounded_lg()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(theme.sunk))
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.user_menu_open = false;
                                                this.switch_eigna_account(cx);
                                            }))
                                            .child(menu_icon_slot(
                                                "icons/refresh-cw.svg",
                                                theme.soft,
                                            ))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.ink)
                                                    .child("Switch account"),
                                            ),
                                    )
                                })
                                .child(if is_signed_in {
                                    div()
                                        .id("user-menu-sign-out")
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.danger_bg))
                                        .flex()
                                        .items_center()
                                        .gap_2p5()
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.user_menu_open = false;
                                            this.sign_out_eigna_account(cx);
                                        }))
                                        .child(menu_icon_slot(
                                            "icons/log-out.svg",
                                            theme.danger_ink,
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.danger_ink)
                                                .child(t(lang, "common.signOut")),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .id("user-menu-sign-in")
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.sunk))
                                        .flex()
                                        .items_center()
                                        .gap_2p5()
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.user_menu_open = false;
                                            this.state.route = Route::Onboarding;
                                            cx.notify();
                                        }))
                                        .child(menu_icon_slot("icons/log-in.svg", theme.soft))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child("Sign in"),
                                        )
                                        .into_any_element()
                                }),
                        ),
                )
            })
            // Software Update modal (current version, available version, release notes, Download / Restart)
            .when(self.state.update_modal_open, |el| {
                let (status_title, status_detail, notes_opt, dl_percent) =
                    match &self.state.update_state {
                        UpdateState::Idle => (
                            "Check for updates".to_string(),
                            format!("Currently running Eigna Bots v{CURRENT_APP_VERSION}."),
                            None,
                            None,
                        ),
                        UpdateState::Checking => (
                            "Checking for updates…".to_string(),
                            format!("Current version: v{CURRENT_APP_VERSION}."),
                            None,
                            None,
                        ),
                        UpdateState::UpToDate { current } => (
                            "You are up to date".to_string(),
                            format!("Eigna Bots v{current} is the latest version."),
                            None,
                            None,
                        ),
                        UpdateState::Available { version, notes, .. } => (
                            format!("Eigna Bots v{version} is available"),
                            format!("Current version: v{CURRENT_APP_VERSION}."),
                            (!notes.trim().is_empty()).then(|| notes.clone()),
                            None,
                        ),
                        UpdateState::Downloading { version, percent } => (
                            format!("Downloading v{version}…"),
                            format!("Verifying SHA-256 checksum and signature ({percent}%)."),
                            None,
                            Some(*percent),
                        ),
                        UpdateState::ReadyToRestart { version, .. } => (
                            format!("Eigna Bots v{version} is ready"),
                            "Verified checksum and macOS signature. Restart to finish updating."
                                .to_string(),
                            None,
                            None,
                        ),
                        UpdateState::Error(err) => (
                            "Update check failed".to_string(),
                            err.clone(),
                            None,
                            None,
                        ),
                    };

                let primary_action = match &self.state.update_state {
                    UpdateState::Available { version, .. } => Some(
                        div()
                            .id("update-modal-download-btn")
                            .px_4()
                            .py_2()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.accent)
                            .text_color(theme.accent_ink)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.trigger_download_update(cx);
                            }))
                            .child(format!("Download v{version}"))
                            .into_any_element(),
                    ),
                    UpdateState::ReadyToRestart { .. } => Some(
                        div()
                            .id("update-modal-restart-btn")
                            .px_4()
                            .py_2()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.accent)
                            .text_color(theme.accent_ink)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.trigger_restart_to_update(cx);
                            }))
                            .child("Restart to update")
                            .into_any_element(),
                    ),
                    UpdateState::Checking | UpdateState::Downloading { .. } => None,
                    UpdateState::Idle | UpdateState::UpToDate { .. } | UpdateState::Error(_) => {
                        Some(
                            div()
                                .id("update-modal-check-btn")
                                .px_4()
                                .py_2()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.trigger_check_for_updates(true, cx);
                                }))
                                .child("Check again")
                                .into_any_element(),
                        )
                    }
                };

                el.child(
                    div()
                        .id("update-modal-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                            cx.stop_propagation();
                        })
                        .bg(rgba(0x0b0c0e66))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.update_modal_open = false;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("update-modal-card")
                                .w(px(420.0))
                                .max_w_full()
                                .p_5()
                                .rounded(px(18.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line_strong)
                                .flex()
                                .flex_col()
                                .gap_3p5()
                                .on_click(|_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_size(px(15.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child("Updates"),
                                                )
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py(px(2.0))
                                                        .rounded_full()
                                                        .bg(theme.sunk)
                                                        .font_family(
                                                            crate::theme::ui_mono_font_family(),
                                                        )
                                                        .text_size(px(11.0))
                                                        .text_color(theme.soft)
                                                        .child(format!("v{CURRENT_APP_VERSION}")),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("update-modal-close-x")
                                                .px_1p5()
                                                .cursor_pointer()
                                                .text_sm()
                                                .text_color(theme.muted)
                                                .hover(|s| s.text_color(theme.ink))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.update_modal_open = false;
                                                    cx.notify();
                                                }))
                                                .child("×"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(status_title),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .line_height(px(18.0))
                                                .text_color(theme.soft)
                                                .child(status_detail),
                                        ),
                                )
                                .when_some(notes_opt, |card, notes| {
                                    card.child(
                                        div()
                                            .p_3()
                                            .rounded_lg()
                                            .bg(theme.surface_1)
                                            .border_1()
                                            .border_color(theme.line)
                                            .text_xs()
                                            .line_height(px(18.0))
                                            .text_color(theme.ink)
                                            .child(notes),
                                    )
                                })
                                .when_some(dl_percent, |card, pct| {
                                    let bar_w = (376.0 * (pct.min(100) as f32 / 100.0)).max(8.0);
                                    card.child(
                                        div()
                                            .w_full()
                                            .h(px(6.0))
                                            .rounded_full()
                                            .bg(theme.surface_3)
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .w(px(bar_w))
                                                    .h_full()
                                                    .rounded_full()
                                                    .bg(theme.accent),
                                            ),
                                    )
                                })
                                .child(
                                    div()
                                        .pt_1()
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .gap_2()
                                        .when_some(primary_action, |row, btn| row.child(btn))
                                        .child(
                                            div()
                                                .id("update-modal-close-btn")
                                                .px_4()
                                                .py_2()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.sunk)
                                                .border_1()
                                                .border_color(theme.line)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.update_modal_open = false;
                                                    cx.notify();
                                                }))
                                                .child("Close"),
                                        ),
                                ),
                        ),
                )
            })
            // Floating `+` popover below top-left header (New Bot / New Group)
            .when(self.state.sidebar_create_menu_open, |el| {
                #[cfg(target_os = "macos")]
                let menu_top = px(68.0);
                #[cfg(not(target_os = "macos"))]
                let menu_top = px(46.0);

                el.child(
                    div()
                        .id("sidebar-create-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.sidebar_create_menu_open = false;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("sidebar-create-menu")
                                .absolute()
                                .top(menu_top)
                                .left(px(96.0))
                                .w(px(210.0))
                                .p_1p5()
                                .rounded(px(14.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line_strong)
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(|_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                .child(
                                    div()
                                        .id("sidebar-create-new-bot")
                                        .w_full()
                                        .px_2p5()
                                        .py_2()
                                        .rounded(px(9.0))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.surface_3))
                                        .flex()
                                        .items_center()
                                        .gap_2p5()
                                        .on_click(cx.listener(|this, _ev, window, cx| {
                                            this.start_ephemeral_orchestrator_creation(window, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/bot.svg")
                                                .size(px(15.0))
                                                .text_color(theme.ink),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child(t(lang, "nav.newBot")),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(10.5))
                                                        .text_color(theme.muted)
                                                        .child("Create and pin a Bot"),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("sidebar-create-new-group")
                                        .w_full()
                                        .px_2p5()
                                        .py_2()
                                        .rounded(px(9.0))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.surface_3))
                                        .flex()
                                        .items_center()
                                        .gap_2p5()
                                        .on_click(cx.listener(|this, _ev, window, cx| {
                                            this.open_create_group_modal(None, window, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/users.svg")
                                                .size(px(15.0))
                                                .text_color(theme.ink),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child(t(lang, "nav.newGroup")),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(10.5))
                                                        .text_color(theme.muted)
                                                        .child("Combine existing Bots"),
                                                ),
                                        ),
                                )
                                .when(self.state.hide_orchestrator_bot, |menu| {
                                    menu.child(
                                        div()
                                            .id("sidebar-create-show-orchestrator")
                                            .w_full()
                                            .px_2p5()
                                            .py_2()
                                            .rounded(px(9.0))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(theme.surface_3))
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.sidebar_create_menu_open = false;
                                                this.set_hide_orchestrator_bot(false, cx);
                                                this.open_bot_workspace(
                                                    crate::state::ORCHESTRATOR_BOT_ID,
                                                    cx,
                                                );
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/eye.svg")
                                                    .size(px(15.0))
                                                    .text_color(theme.ink),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.ink)
                                                            .child("Show Orchestrator Bot"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(10.5))
                                                            .text_color(theme.muted)
                                                            .child(t(
                                                                lang,
                                                                "sidebar.restoreOrchestrator",
                                                            )),
                                                    ),
                                            ),
                                    )
                                }),
                        ),
                )
            })
            // Floating right-click context menu for sidebar Bot rows (Pin / Rename / Delete)
            .when_some(self.state.sidebar_context_menu.clone(), |el, ctx_menu| {
                let Some(target_bot) = self.state.coworker_by_id(&ctx_menu.bot_id) else {
                    return el;
                };
                let bot_id_pin = target_bot.id.clone();
                let bot_id_rename = target_bot.id.clone();
                let bot_id_delete = target_bot.id.clone();
                let is_pinned = target_bot.pinned;
                let is_immutable = is_immutable_orchestrator_bot(target_bot);
                let pin_label = t(
                    lang,
                    if is_pinned {
                        "botMenu.unpin"
                    } else {
                        "botMenu.pin"
                    },
                );
                let rename_label = t(lang, "botMenu.rename");
                let delete_label = t(lang, "botMenu.delete");

                el.child(
                    div()
                        .id("sidebar-bot-context-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.close_sidebar_bot_context_menu();
                            cx.notify();
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(|this, _ev, _window, cx| {
                                this.state.close_sidebar_bot_context_menu();
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .id("sidebar-bot-context-menu")
                                .absolute()
                                .left(px(ctx_menu.x))
                                .top(px(ctx_menu.y))
                                .w(px(184.0))
                                .p_1p5()
                                .rounded_lg()
                                .bg(theme.surface_1)
                                .border_1()
                                .border_color(theme.line)
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                .on_mouse_down(MouseButton::Right, |_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(|_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                .child(
                                    div()
                                        .id("sidebar-bot-ctx-pin")
                                        .w_full()
                                        .px_2p5()
                                        .py_1p5()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.surface_2))
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.state.close_sidebar_bot_context_menu();
                                            this.state.toggle_bot_pin(&bot_id_pin);
                                            this.persist_state();
                                            this.trigger_push_bots_sync(cx);
                                            cx.notify();
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/pin.svg")
                                                .size(px(14.0))
                                                .text_color(if is_pinned {
                                                    theme.ink
                                                } else {
                                                    theme.soft
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(pin_label),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("sidebar-bot-ctx-rename")
                                        .w_full()
                                        .px_2p5()
                                        .py_1p5()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.surface_2))
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .on_click(cx.listener(move |this, _ev, window, cx| {
                                            this.state.close_sidebar_bot_context_menu();
                                            this.open_bot_workspace(&bot_id_rename, cx);
                                            this.open_edit_bot_modal(
                                                bot_id_rename.clone(),
                                                window,
                                                cx,
                                            );
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/pencil.svg")
                                                .size(px(14.0))
                                                .text_color(theme.soft),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(rename_label),
                                        ),
                                )
                                .when(!is_immutable, |menu| {
                                    menu.child(
                                        div()
                                            .my_1()
                                            .h(px(1.0))
                                            .w_full()
                                            .bg(theme.hairline_subtle),
                                    )
                                    .child(
                                        div()
                                            .id("sidebar-bot-ctx-delete")
                                            .w_full()
                                            .px_2p5()
                                            .py_1p5()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(theme.danger_bg))
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .on_click(cx.listener(
                                                move |this, _ev, _window, cx| {
                                                    this.state.close_sidebar_bot_context_menu();
                                                    this.delete_bot_and_cleanup(
                                                        &bot_id_delete,
                                                        cx,
                                                    );
                                                },
                                            ))
                                            .child(
                                                svg()
                                                    .path("icons/trash-2.svg")
                                                    .size(px(14.0))
                                                    .text_color(theme.danger_ink),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.danger_ink)
                                                    .child(delete_label),
                                            ),
                                    )
                                }),
                        ),
                )
            })
            // Create Bot Group modal (strictly selects from existing created Bots)
            .when(self.state.create_group_modal_open, |el| {
                let selected_ids = self.state.create_group_selected_bot_ids.clone();
                let selected_count = selected_ids.len();
                let group_error = self.state.create_group_error.clone();
                let bot_choices: Vec<_> = self
                    .state
                    .top_level_coworkers()
                    .into_iter()
                    .map(|cw| {
                        let is_checked = selected_ids.iter().any(|id| id == &cw.id);
                        let member_img = image_for_coworker(&self.state.company, cw);
                        let toggle_id = cw.id.clone();

                        div()
                            .id(SharedString::from(format!("group-member-pick-{}", cw.id)))
                            .w_full()
                            .px_3()
                            .py_2()
                            .rounded(px(11.0))
                            .cursor_pointer()
                            .bg(if is_checked {
                                theme.surface_3
                            } else {
                                theme.surface_1
                            })
                            .border_1()
                            .border_color(if is_checked {
                                theme.accent
                            } else {
                                theme.line
                            })
                            .hover(|s| s.border_color(theme.line_strong))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2p5()
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.state.toggle_create_group_member(&toggle_id);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(
                                        div()
                                            .size(px(28.0))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .overflow_hidden()
                                            .border_1()
                                            .border_color(theme.line)
                                            .child(
                                                img(member_img)
                                                    .size_full()
                                                    .rounded_full()
                                                    .object_fit(ObjectFit::Cover),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.ink)
                                                    .child(cw.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(11.0))
                                                    .text_color(theme.muted)
                                                    .child(cw.role.clone()),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .size(px(18.0))
                                    .flex_shrink_0()
                                    .rounded(px(5.0))
                                    .bg(if is_checked {
                                        theme.accent
                                    } else {
                                        theme.canvas
                                    })
                                    .border_1()
                                    .border_color(if is_checked {
                                        theme.accent
                                    } else {
                                        theme.line_strong
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.accent_ink)
                                    .child(if is_checked { "✓" } else { "" }),
                            )
                    })
                    .collect();

                el.child(
                    div()
                        .id("create-group-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                            cx.stop_propagation();
                        })
                        .bg(rgba(0x0b0c0e66))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.create_group_modal_open = false;
                            this.state.create_group_error = None;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("create-group-modal")
                                .w(px(420.0))
                                .max_w_full()
                                .p_5()
                                .rounded(px(18.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line_strong)
                                .flex()
                                .flex_col()
                                .gap_3p5()
                                .on_click(|_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    svg()
                                                        .path("icons/users.svg")
                                                        .size(px(16.0))
                                                        .text_color(theme.ink),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(15.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child("Create Bot Group"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("create-group-close-x")
                                                .px_1p5()
                                                .cursor_pointer()
                                                .text_sm()
                                                .text_color(theme.muted)
                                                .hover(|s| s.text_color(theme.ink))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.create_group_modal_open = false;
                                                    this.state.create_group_error = None;
                                                    cx.notify();
                                                }))
                                                .child("×"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.soft)
                                                .child("Group name"),
                                        )
                                        .child(self.create_group_name_input.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.soft)
                                                        .child("Select existing Bots (at least 2)"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .text_color(theme.muted)
                                                        .child(format!("{selected_count} selected")),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("create-group-bots-list")
                                                .max_h(px(240.0))
                                                .overflow_y_scroll()
                                                .flex()
                                                .flex_col()
                                                .gap_1p5()
                                                .children(bot_choices),
                                        ),
                                )
                                .when_some(group_error, |card, err| {
                                    card.child(
                                        div()
                                            .px_3()
                                            .py_2()
                                            .rounded_lg()
                                            .bg(theme.danger_bg)
                                            .text_xs()
                                            .text_color(theme.danger_ink)
                                            .child(err),
                                    )
                                })
                                .child(
                                    div()
                                        .pt_1()
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("create-group-cancel-btn")
                                                .px_4()
                                                .py_2()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.sunk)
                                                .border_1()
                                                .border_color(theme.line)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.create_group_modal_open = false;
                                                    this.state.create_group_error = None;
                                                    cx.notify();
                                                }))
                                                .child("Cancel"),
                                        )
                                        .child(
                                            div()
                                                .id("create-group-submit-btn")
                                                .px_4()
                                                .py_2()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.accent)
                                                .text_color(theme.accent_ink)
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.submit_create_group_modal(cx);
                                                }))
                                                .child("Create group"),
                                        ),
                                ),
                        ),
                )
            })
            // Plugin Connect Modal (Gmail OAuth2 PKCE & API Token Plugins)
            .when_some(self.state.plugin_connect_modal_slug.clone(), |el, slug| {
                el.child(plugins::render_plugin_connect_modal(self, &slug, &theme, cx))
            })
            // Add Custom MCP Plugin Modal
            .when(self.state.add_mcp_modal_open, |el| {
                el.child(plugins::render_add_mcp_modal(self, &theme, cx))
            })
            // Full-Screen Eigna Cloud Subscription Modal (Stripe checkout on app.eigna.ai)
            .when(self.state.cloud_subscribe_modal_open, |el| {
                let selected_plan = self.state.selected_cloud_plan;
                let is_pro = selected_plan != CloudPlanTier::TeamPower;
                let is_team = selected_plan == CloudPlanTier::TeamPower;
                let subscribe_status = self.state.cloud_subscribe_status.clone();
                let refreshing_plan = self.state.refreshing_cloud_plan;

                let plan_card = |id: &'static str,
                                 tier: CloudPlanTier,
                                 selected: bool,
                                 title: &'static str,
                                 badge: Option<&'static str>,
                                 price: &'static str,
                                 cadence: &'static str,
                                 features: &'static [&'static str],
                                 cx: &mut Context<EignaBotsShell>| {
                    div()
                        .id(id)
                        .flex_1()
                        .min_w(px(260.0))
                        .p_5()
                        .rounded(px(16.0))
                        .cursor_pointer()
                        .bg(if selected {
                            theme.surface_2
                        } else {
                            theme.surface_1
                        })
                        .border_1()
                        .border_color(if selected {
                            theme.accent
                        } else {
                            theme.line
                        })
                        .hover(|s| {
                            if selected {
                                s
                            } else {
                                s.border_color(theme.line_strong)
                            }
                        })
                        .flex()
                        .flex_col()
                        .gap_3p5()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.state.select_cloud_plan(tier);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(px(15.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(title),
                                        )
                                        .when_some(badge, |row, pill| {
                                            row.child(
                                                div()
                                                    .px_2()
                                                    .py(px(2.0))
                                                    .rounded_full()
                                                    .bg(theme.info_bg)
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.info_ink)
                                                    .child(pill),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .size(px(18.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(if selected {
                                            theme.accent
                                        } else {
                                            theme.canvas
                                        })
                                        .border_1()
                                        .border_color(if selected {
                                            theme.accent
                                        } else {
                                            theme.line_strong
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.accent_ink)
                                        .child(if selected { "✓" } else { "" }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(24.0))
                                        .line_height(px(28.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.ink)
                                        .child(price),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .child(cadence),
                                ),
                        )
                        .child(
                            div()
                                .pt_1()
                                .border_t_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .children(features.iter().map(|feat| {
                                    div()
                                        .flex()
                                        .items_start()
                                        .gap_2()
                                        .child(
                                            div()
                                                .mt(px(1.0))
                                                .flex_shrink_0()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ok_ink)
                                                .child("✓"),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_xs()
                                                .line_height(px(17.0))
                                                .text_color(theme.soft)
                                                .child(*feat),
                                        )
                                })),
                        )
                };

                let pro_card = plan_card(
                    "cloud-plan-pro",
                    CloudPlanTier::ProCloud,
                    is_pro,
                    "Pro Cloud",
                    Some("Recommended"),
                    "$29",
                    "/ month",
                    &[
                        "1 isolated microVM per Bot",
                        "Always-on routines",
                        "Zero-knowledge encrypted disk",
                        "Auto-pause + hard $0 spend cutoff",
                    ],
                    cx,
                );
                let team_card = plan_card(
                    "cloud-plan-team",
                    CloudPlanTier::TeamPower,
                    is_team,
                    "Team",
                    None,
                    "$79",
                    "/ seat / month",
                    &[
                        "Everything in Pro Cloud",
                        "Shared org Bots",
                        "Team permissions",
                        "Audit log",
                    ],
                    cx,
                );

                el.child(
                    div()
                        .id("cloud-subscribe-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                            cx.stop_propagation();
                        })
                        .p_6()
                        .bg(rgba(0x0b0c0e88))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.close_cloud_subscribe_modal();
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("cloud-subscribe-modal")
                                .w_full()
                                .max_w(px(680.0))
                                .p_6()
                                .rounded(px(20.0))
                                .bg(theme.raised)
                                .border_1()
                                .border_color(theme.line_strong)
                                .flex()
                                .flex_col()
                                .gap_5()
                                .on_click(|_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                // Modal header: Eigna mark + title + subtitle + close button
                                .child(
                                    div()
                                        .flex()
                                        .items_start()
                                        .justify_between()
                                        .gap_4()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .items_start()
                                                .gap_3()
                                                .child(render_harness_logo_tile(
                                                    EngineKind::Eigna,
                                                    &theme,
                                                    theme.mode,
                                                ))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1()
                                                        .child(
                                                            div()
                                                                .text_size(px(18.0))
                                                                .line_height(px(23.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(theme.ink)
                                                                .child("Upgrade to Eigna Cloud"),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .line_height(px(18.0))
                                                                .text_color(theme.soft)
                                                                .child("Run isolated Firecracker microVMs for always-on Bots while your computer sleeps. Checkout is handled securely by Stripe on app.eigna.ai."),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("cloud-subscribe-close-x")
                                                .size(px(28.0))
                                                .flex_shrink_0()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(theme.surface_2))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_sm()
                                                .text_color(theme.muted)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.close_cloud_subscribe_modal();
                                                    cx.notify();
                                                }))
                                                .child("×"),
                                        ),
                                )
                                // Two selectable plan cards side by side
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .flex_wrap()
                                        .gap_3p5()
                                        .child(pro_card)
                                        .child(team_card),
                                )
                                // Checkout/sync status banner inside modal
                                .when_some(subscribe_status, |card, status_msg| {
                                    card.child(
                                        div()
                                            .px_3p5()
                                            .py_2p5()
                                            .rounded_lg()
                                            .bg(theme.info_bg)
                                            .border_1()
                                            .border_color(theme.line)
                                            .text_xs()
                                            .line_height(px(17.0))
                                            .text_color(theme.info_ink)
                                            .child(status_msg),
                                    )
                                })
                                // Bottom action bar
                                .child(
                                    div()
                                        .pt_1()
                                        .border_t_1()
                                        .border_color(theme.hairline_subtle)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .flex_wrap()
                                        .gap_2p5()
                                        .child(
                                            div()
                                                .id("cloud-subscribe-continue-free")
                                                .px_3p5()
                                                .py_2()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.sunk)
                                                .border_1()
                                                .border_color(theme.line)
                                                .hover(|s| s.border_color(theme.line_strong))
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.close_cloud_subscribe_modal();
                                                    cx.notify();
                                                }))
                                                .child("Continue free (Local Bots)"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .id("cloud-subscribe-refresh-plan")
                                                        .px_3p5()
                                                        .py_2()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.surface_2)
                                                        .border_1()
                                                        .border_color(theme.line)
                                                        .hover(|s| s.border_color(theme.line_strong))
                                                        .flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink)
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.trigger_refresh_cloud_plan(cx);
                                                            },
                                                        ))
                                                        .child(
                                                            svg()
                                                                .path("icons/refresh-cw.svg")
                                                                .size(px(12.5))
                                                                .flex_shrink_0()
                                                                .text_color(theme.soft),
                                                        )
                                                        .child(if refreshing_plan {
                                                            "Refreshing…"
                                                        } else {
                                                            "Refresh plan"
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .id("cloud-subscribe-checkout-btn")
                                                        .px_4()
                                                        .py_2()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                let url = cloud_subscribe_url(
                                                                    this.state.selected_cloud_plan,
                                                                );
                                                                match open_target(&url) {
                                                                    Ok(()) => {
                                                                        this.state
                                                                            .cloud_subscribe_status =
                                                                            Some(
                                                                                "Finish checkout in your browser, then click Refresh plan."
                                                                                    .into(),
                                                                            );
                                                                        this.state.status_banner =
                                                                            Some(
                                                                                "Opened Eigna Cloud checkout on app.eigna.ai."
                                                                                    .into(),
                                                                            );
                                                                    }
                                                                    Err(err) => {
                                                                        this.state
                                                                            .cloud_subscribe_status =
                                                                            Some(err);
                                                                    }
                                                                }
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Subscribe with Stripe on app.eigna.ai")
                                                        .child(
                                                            svg()
                                                                .path("icons/arrow-right.svg")
                                                                .size(px(13.0))
                                                                .flex_shrink_0()
                                                                .text_color(theme.accent_ink),
                                                        ),
                                                ),
                                        ),
                                ),
                        ),
                )
            })
            // Expanded VM Workspace Modal (Screen | Terminal | Files | Vault)
            .when(self.state.vm_modal_expanded, |el| {
                let active_cw = self
                    .state
                    .coworker_by_id(&self.state.selected_coworker_id);
                let conv_id = self.state.selected_conversation_id.clone();
                el.child(bot_panel::render_vm_expanded_modal(
                    self,
                    &theme,
                    active_cw,
                    &conv_id,
                    cx,
                ))
            })
            // Native QR Channel Pairing Modal (WhatsApp, Signal, Telegram + OpenClaw Pairing Security)
            .when_some(
                self.state.channel_pairing_modal_bot_id.clone(),
                |el, bot_id| {
                    el.child(plugins::render_channel_pairing_modal(
                        self, &theme, &bot_id, cx,
                    ))
                },
            )
            // Edit Bot Modal (Name, Role, Horizontal Look Carousel with Prompt yours, bottom-left Delete Bot)
            .when_some(self.state.edit_bot_modal_id.clone(), |el, edit_bot_id| {
                let target_cw = self.state.coworker_by_id(&edit_bot_id);
                let is_immutable = target_cw.is_some_and(is_immutable_orchestrator_bot);
                let can_delete = !is_immutable && self.state.coworkers.len() > 1;
                let preview_img = image_for_custom_or_outfit(
                    &self.state.edit_bot_selected_outfit,
                    self.state.edit_bot_custom_avatar_b64.as_deref(),
                );
                let look_carousel = forge::render_look_carousel(
                    LookCarouselTarget::EditBot,
                    &self.state.edit_bot_selected_outfit,
                    self.state.edit_bot_custom_avatar_b64.as_deref(),
                    self.state.edit_bot_prompt_yours_open,
                    self.state.edit_bot_avatar_generating,
                    self.state.edit_bot_avatar_error.as_deref(),
                    self.edit_bot_avatar_prompt_input.clone(),
                    self.state.edit_bot_carousel_index,
                    &theme,
                    cx,
                );
                let delete_id = edit_bot_id.clone();
                el.child(
                    div()
                        .id("edit-bot-modal-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(rgba(0x0b0c0e88))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.edit_bot_modal_id = None;
                            this.state.edit_bot_prompt_yours_open = false;
                            this.state.edit_bot_avatar_error = None;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("edit-bot-modal-card")
                                .w(px(580.0))
                                .max_w_full()
                                .p_5()
                                .rounded(px(20.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line_strong)
                                .flex()
                                .flex_col()
                                .gap_4()
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(|_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                // Modal Header
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    div()
                                                        .size(px(44.0))
                                                        .flex_shrink_0()
                                                        .rounded_full()
                                                        .overflow_hidden()
                                                        .bg(theme.sunk)
                                                        .border_1()
                                                        .border_color(theme.line_strong)
                                                        .child(
                                                            img(preview_img)
                                                                .size_full()
                                                                .rounded_full()
                                                                .object_fit(ObjectFit::Cover),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(1.0))
                                                        .child(
                                                            div()
                                                                .text_size(px(16.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(theme.ink)
                                                                .child("Edit Bot"),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(theme.muted)
                                                                .child("Update name, role, or icon across desktop and mobile."),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("edit-bot-modal-close")
                                                .size(px(28.0))
                                                .rounded_md()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .hover(|s| s.bg(theme.surface_3))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.edit_bot_modal_id = None;
                                                    this.state.edit_bot_prompt_yours_open = false;
                                                    this.state.edit_bot_avatar_error = None;
                                                    cx.notify();
                                                }))
                                                .child(
                                                    svg()
                                                        .path("icons/x.svg")
                                                        .size(px(14.0))
                                                        .text_color(theme.muted),
                                                ),
                                        ),
                                )
                                // Look Carousel + Prompt yours
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.soft)
                                                .child("Look"),
                                        )
                                        .child(look_carousel),
                                )
                                // Name & Role inputs side-by-side
                                .child(
                                    div()
                                        .flex()
                                        .items_start()
                                        .flex_wrap()
                                        .gap_3()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(210.0))
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.soft)
                                                        .child("Name"),
                                                )
                                                .child(self.edit_bot_name_input.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(210.0))
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.soft)
                                                        .child("Role"),
                                                )
                                                .child(self.edit_bot_role_input.clone()),
                                        ),
                                )
                                // Voice selector (Aria, Atlas, + org cloned voices with Preview & + Clone voice)
                                .child(forge::render_voice_picker_row(
                                    forge::VoicePickerTarget::EditBot,
                                    self.state
                                        .edit_bot_voice_id
                                        .as_deref()
                                        .unwrap_or(crate::bot_voice::DEFAULT_BOT_VOICE_ID),
                                    &self.state.available_voices,
                                    self.state.voice_loading_id.as_deref(),
                                    self.state.voice_previewing_id.as_deref(),
                                    &theme,
                                    cx,
                                ))
                                // Skills & Commands inheritance toggle + Open folder shortcut
                                .child({
                                    let inherit_now = self.state.edit_bot_inherit_host_skills;
                                    let open_skills_id = edit_bot_id.clone();
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .flex_wrap()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("edit-bot-inherit-skills-toggle")
                                                .px_2p5()
                                                .py(px(4.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(if inherit_now {
                                                    theme.ok_bg
                                                } else {
                                                    theme.surface_1
                                                })
                                                .border_1()
                                                .border_color(if inherit_now {
                                                    theme.ok_ink
                                                } else {
                                                    theme.line_strong
                                                })
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if inherit_now {
                                                    theme.ok_ink
                                                } else {
                                                    theme.muted
                                                })
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.edit_bot_inherit_host_skills =
                                                        !this.state.edit_bot_inherit_host_skills;
                                                    cx.notify();
                                                }))
                                                .child(if inherit_now {
                                                    "Inherit host & harness skills: On"
                                                } else {
                                                    "Inherit host & harness skills: Off"
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id("edit-bot-open-skills-folder")
                                                .px_2p5()
                                                .py(px(4.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.surface_1)
                                                .border_1()
                                                .border_color(theme.line_strong)
                                                .hover(|s| s.bg(theme.surface_3))
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.open_bot_skills_folder(
                                                            open_skills_id.clone(),
                                                            cx,
                                                        );
                                                    },
                                                ))
                                                .child(
                                                    svg()
                                                        .path("icons/folder.svg")
                                                        .size(px(12.0))
                                                        .text_color(theme.soft),
                                                )
                                                .child("Skills folder"),
                                        )
                                })
                                // Footer: bottom-left Delete Bot (disabled for Orchestrator), right Cancel + Save
                                .child(
                                    div()
                                        .pt_3()
                                        .border_t_1()
                                        .border_color(theme.hairline_subtle)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .flex_wrap()
                                        .gap_2()
                                        .child(if is_immutable {
                                            let orch_hidden = self.state.hide_orchestrator_bot;
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .px_3()
                                                        .py(px(6.0))
                                                        .rounded_full()
                                                        .bg(theme.surface_1)
                                                        .border_1()
                                                        .border_color(theme.line)
                                                        .text_size(px(11.0))
                                                        .text_color(theme.muted)
                                                        .child("Orchestrator Bot cannot be deleted"),
                                                )
                                                .child(
                                                    div()
                                                        .id("edit-bot-toggle-hide-orchestrator")
                                                        .px_3()
                                                        .py(px(6.0))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.surface_1)
                                                        .border_1()
                                                        .border_color(theme.line_strong)
                                                        .hover(|s| s.bg(theme.surface_3))
                                                        .flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink)
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                let next_hide = !orch_hidden;
                                                                if next_hide {
                                                                    this.state.edit_bot_modal_id =
                                                                        None;
                                                                }
                                                                this.set_hide_orchestrator_bot(
                                                                    next_hide, cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(
                                                            svg()
                                                                .path(if orch_hidden {
                                                                    "icons/eye.svg"
                                                                } else {
                                                                    "icons/eye-off.svg"
                                                                })
                                                                .size(px(12.0))
                                                                .text_color(theme.soft),
                                                        )
                                                        .child(if orch_hidden {
                                                            "Show in sidebar"
                                                        } else {
                                                            "Hide from sidebar"
                                                        }),
                                                )
                                                .into_any_element()
                                        } else if can_delete {
                                            div()
                                                .id("edit-bot-delete-btn")
                                                .px_3()
                                                .py(px(6.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.danger_bg)
                                                .border_1()
                                                .border_color(theme.danger_ink)
                                                .hover(|s| s.opacity(0.9))
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.danger_ink)
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.state.edit_bot_modal_id = None;
                                                        this.state.confirm_delete_bot_id =
                                                            Some(delete_id.clone());
                                                        cx.notify();
                                                    },
                                                ))
                                                .child(
                                                    svg()
                                                        .path("icons/trash-2.svg")
                                                        .size(px(12.5))
                                                        .text_color(theme.danger_ink),
                                                )
                                                .child("Delete Bot")
                                                .into_any_element()
                                        } else {
                                            div().into_any_element()
                                        })
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .id("edit-bot-cancel-btn")
                                                        .px_3p5()
                                                        .py(px(6.0))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.surface_1)
                                                        .border_1()
                                                        .border_color(theme.line_strong)
                                                        .hover(|s| s.bg(theme.surface_3))
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink)
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.state.edit_bot_modal_id = None;
                                                                this.state
                                                                    .edit_bot_prompt_yours_open =
                                                                    false;
                                                                this.state.edit_bot_avatar_error =
                                                                    None;
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Cancel"),
                                                )
                                                .child(
                                                    div()
                                                        .id("edit-bot-save-btn")
                                                        .px_4()
                                                        .py(px(6.0))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.save_edit_bot_modal(cx);
                                                            },
                                                        ))
                                                        .child("Save"),
                                                ),
                                        ),
                                ),
                        ),
                )
            })
            // Clear VM Files Confirmation Modal
            .when_some(
                self.state.confirm_clear_vm_files_bot_id.clone(),
                |el, clear_bot_id| {
                    let bot_name = self
                        .state
                        .coworker_by_id(&clear_bot_id)
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| "this Bot".into());
                    let confirm_id = clear_bot_id.clone();
                    el.child(
                        div()
                            .id("clear-vm-files-modal-backdrop")
                            .absolute()
                            .inset_0()
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                                cx.stop_propagation();
                            })
                            .bg(rgba(0x0b0c0e88))
                            .flex()
                            .items_center()
                            .justify_center()
                            .p_6()
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.state.confirm_clear_vm_files_bot_id = None;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .id("clear-vm-files-modal-card")
                                    .w(px(430.0))
                                    .max_w_full()
                                    .p_5()
                                    .rounded(px(18.0))
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .flex()
                                    .flex_col()
                                    .gap_3p5()
                                    .on_click(|_ev, _window, cx| {
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .child(
                                                div()
                                                    .size(px(32.0))
                                                    .rounded_full()
                                                    .bg(theme.danger_bg)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(
                                                        svg()
                                                            .path("icons/trash-2.svg")
                                                            .size(px(15.0))
                                                            .text_color(theme.danger_ink),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(15.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.ink)
                                                    .child("Clear VM files?"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .line_height(px(18.5))
                                            .text_color(theme.soft)
                                            .child(format!(
                                                "This permanently deletes all workspace files inside {bot_name}'s workspace. Your Bot, chat history, and Vault secrets will stay safe."
                                            )),
                                    )
                                    .child(
                                        div()
                                            .pt_2()
                                            .flex()
                                            .items_center()
                                            .justify_end()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .id("clear-vm-files-cancel")
                                                    .px_3p5()
                                                    .py(px(6.0))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.surface_1)
                                                    .border_1()
                                                    .border_color(theme.line_strong)
                                                    .hover(|s| s.bg(theme.surface_3))
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.ink)
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.state
                                                                .confirm_clear_vm_files_bot_id =
                                                                None;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child("Cancel"),
                                            )
                                            .child(
                                                div()
                                                    .id("clear-vm-files-confirm")
                                                    .px_4()
                                                    .py(px(6.0))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.danger_ink)
                                                    .text_color(theme.canvas)
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .on_click(cx.listener(
                                                        move |this, _ev, _window, cx| {
                                                            this.trigger_clear_vm_files(
                                                                confirm_id.clone(),
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                                    .child("Clear files"),
                                            ),
                                    ),
                            ),
                    )
                },
            )
            // Safe Delete Bot Confirmation Modal (for Edit Bot modal, Bot right-hand panel, and Bots list)
            .when_some(
                if self.state.inspected_coworker_id.is_none() {
                    self.state.confirm_delete_bot_id.clone()
                } else {
                    None
                },
                |el, del_bot_id| {
                    let bot_name = self
                        .state
                        .coworker_by_id(&del_bot_id)
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| "Bot".into());
                    let confirm_id = del_bot_id.clone();
                    el.child(
                        div()
                            .id("delete-bot-modal-backdrop")
                            .absolute()
                            .inset_0()
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                                cx.stop_propagation();
                            })
                            .bg(rgba(0x0b0c0e88))
                            .flex()
                            .items_center()
                            .justify_center()
                            .p_6()
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.state.confirm_delete_bot_id = None;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .id("delete-bot-modal-card")
                                    .w(px(430.0))
                                    .max_w_full()
                                    .p_5()
                                    .rounded(px(18.0))
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .flex()
                                    .flex_col()
                                    .gap_3p5()
                                    .on_click(|_ev, _window, cx| {
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .child(
                                                div()
                                                    .size(px(32.0))
                                                    .rounded_full()
                                                    .bg(theme.danger_bg)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(
                                                        svg()
                                                            .path("icons/trash-2.svg")
                                                            .size(px(15.0))
                                                            .text_color(theme.danger_ink),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(15.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.ink)
                                                    .child(format!("Delete \"{bot_name}\"?")),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .line_height(px(18.5))
                                            .text_color(theme.soft)
                                            .child("This removes the Bot, its chats, and its workspace / Cloud VM."),
                                    )
                                    .child(
                                        div()
                                            .pt_2()
                                            .flex()
                                            .items_center()
                                            .justify_end()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .id("delete-bot-modal-cancel")
                                                    .px_3p5()
                                                    .py(px(6.0))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.surface_1)
                                                    .border_1()
                                                    .border_color(theme.line_strong)
                                                    .hover(|s| s.bg(theme.surface_3))
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.ink)
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.state.confirm_delete_bot_id = None;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child("Cancel"),
                                            )
                                            .child(
                                                div()
                                                    .id("delete-bot-modal-confirm")
                                                    .px_4()
                                                    .py(px(6.0))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.danger_ink)
                                                    .text_color(theme.canvas)
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .on_click(cx.listener(
                                                        move |this, _ev, _window, cx| {
                                                            this.delete_bot_and_cleanup(
                                                                &confirm_id,
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                                    .child("Delete Bot"),
                                            ),
                                    ),
                            ),
                    )
                },
            )
            // 5-step Language-First Interactive Onboarding Modal (shown after sign-in, never collides with Spotlight)
            .when(
                self.state.onboarding_modal_open && self.state.is_hq_approved(),
                |el| el.child(onboarding::render_interactive_onboarding_modal(self, &theme, cx)),
            )
            // Compact "What's New" Feature Spotlight Modal (Minor/Major ONLY, NEVER behind login gate or onboarding)
            .when_some(
                if self.state.whats_new_modal_open
                    && !self.state.onboarding_modal_open
                    && self.state.is_hq_approved()
                {
                    crate::whats_new::active_spotlight_for(CURRENT_APP_VERSION)
                } else {
                    None
                },
                |el, spotlight| {
                    let hero_img = crate::theme::embedded_media_image(spotlight.hero_asset_path);
                    let is_v021 = spotlight.version == "0.21.0";
                    let eyebrow_text = if is_v021 {
                        t(lang, "spotlight.eyebrow")
                    } else {
                        spotlight.eyebrow
                    };
                    let headline_text = if is_v021 {
                        t(lang, "spotlight.headline")
                    } else {
                        spotlight.headline
                    };
                    let cta_text = if is_v021 {
                        t(lang, "spotlight.gotIt")
                    } else {
                        spotlight.primary_cta_label
                    };
                    let highlight_rows: Vec<AnyElement> = spotlight
                        .highlights
                        .iter()
                        .enumerate()
                        .map(|(idx, h)| {
                            let (h_title, h_detail) = if is_v021 {
                                match idx {
                                    0 => (t(lang, "spotlight.h1Title"), t(lang, "spotlight.h1Detail")),
                                    1 => (t(lang, "spotlight.h2Title"), t(lang, "spotlight.h2Detail")),
                                    2 => (t(lang, "spotlight.h3Title"), t(lang, "spotlight.h3Detail")),
                                    3 => (t(lang, "spotlight.h4Title"), t(lang, "spotlight.h4Detail")),
                                    _ => (h.title, h.detail),
                                }
                            } else {
                                (h.title, h.detail)
                            };
                            div()
                                .flex()
                                .items_start()
                                .gap_2p5()
                                .child(
                                    div()
                                        .mt(px(1.5))
                                        .size(px(24.0))
                                        .flex_shrink_0()
                                        .rounded(px(7.0))
                                        .bg(theme.surface_1)
                                        .border_1()
                                        .border_color(theme.hairline_subtle)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path(h.icon_path)
                                                .size(px(13.0))
                                                .text_color(theme.ink),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(h_title),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .line_height(px(16.0))
                                                .text_color(theme.soft)
                                                .child(h_detail),
                                        ),
                                )
                                .into_any_element()
                        })
                        .collect();

                    el.child(
                        div()
                            .id("whats-new-modal-backdrop")
                            .absolute()
                            .inset_0()
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                                cx.stop_propagation();
                            })
                            .bg(rgba(0x0b0c0e88))
                            .flex()
                            .items_center()
                            .justify_center()
                            .p_6()
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.state.dismiss_whats_new_modal();
                                this.persist_state();
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .id("whats-new-modal-card")
                                    .w(px(470.0))
                                    .max_w_full()
                                    .p_4()
                                    .rounded(px(20.0))
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .shadow_lg()
                                    .flex()
                                    .flex_col()
                                    .gap_3p5()
                                    .on_click(|_ev, _window, cx| {
                                        cx.stop_propagation();
                                    })
                                    // Rounded Hero Visual Banner
                                    .when_some(hero_img, |card, img_arc| {
                                        card.child(
                                            div()
                                                .relative()
                                                .w_full()
                                                .h(px(206.0))
                                                .rounded(px(14.0))
                                                .overflow_hidden()
                                                .bg(gpui::rgb(0x090b0d))
                                                .border_1()
                                                .border_color(theme.hairline_subtle)
                                                .child(
                                                    img(img_arc)
                                                        .size_full()
                                                        .object_fit(ObjectFit::Cover),
                                                )
                                                .child(
                                                    div()
                                                        .id("whats-new-modal-close")
                                                        .absolute()
                                                        .top(px(10.0))
                                                        .right(px(10.0))
                                                        .size(px(26.0))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(rgba(0x0b0c0eb8))
                                                        .border_1()
                                                        .border_color(rgba(0xffffff24))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.state
                                                                    .dismiss_whats_new_modal();
                                                                this.persist_state();
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(
                                                            svg()
                                                                .path("icons/x.svg")
                                                                .size(px(13.0))
                                                                .text_color(gpui::rgb(0xf4f5f6)),
                                                        ),
                                                ),
                                        )
                                    })
                                    // Version Pill & Concise Headline
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .px_2p5()
                                                            .py(px(2.5))
                                                            .rounded_full()
                                                            .bg(theme.info_bg)
                                                            .text_size(px(11.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.info_ink)
                                                            .child(eyebrow_text),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(17.5))
                                                    .line_height(px(23.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.ink)
                                                    .child(headline_text),
                                            ),
                                    )
                                    // 4 Crisp 1-line Feature Highlights
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_2p5()
                                            .children(highlight_rows),
                                    )
                                    // Footer: View changelog | Try Voices + Got it
                                    .child(
                                        div()
                                            .pt_3()
                                            .border_t_1()
                                            .border_color(theme.hairline_subtle)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .flex_wrap()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .id("whats-new-view-changelog")
                                                    .px_3()
                                                    .py(px(6.0))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.surface_1)
                                                    .border_1()
                                                    .border_color(theme.line_strong)
                                                    .hover(|s| s.bg(theme.surface_3))
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.ink)
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.state.dismiss_whats_new_modal();
                                                            this.state.changelog_modal_open = true;
                                                            this.persist_state();
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child(t(lang, "spotlight.viewChangelog")),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .id("whats-new-connect-plugins")
                                                            .px_3()
                                                            .py(px(6.0))
                                                            .rounded_full()
                                                            .cursor_pointer()
                                                            .bg(theme.surface_1)
                                                            .border_1()
                                                            .border_color(theme.line_strong)
                                                            .hover(|s| s.bg(theme.surface_3))
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.ink)
                                                            .on_click(cx.listener(
                                                                |this, _ev, _window, cx| {
                                                                    this.state
                                                                        .dismiss_whats_new_modal();
                                                                    this.state.route =
                                                                        Route::Settings;
                                                                    this.state.settings_tab =
                                                                        SettingsTab::Plugins;
                                                                    this.persist_state();
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child(t(lang, "spotlight.connectPlugins")),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("whats-new-got-it")
                                                            .px_4()
                                                            .py(px(6.0))
                                                            .rounded_full()
                                                            .cursor_pointer()
                                                            .bg(theme.accent)
                                                            .text_color(theme.accent_ink)
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .on_click(cx.listener(
                                                                |this, _ev, _window, cx| {
                                                                    this.state
                                                                        .dismiss_whats_new_modal();
                                                                    this.persist_state();
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child(cta_text),
                                                    ),
                                            ),
                                    ),
                            ),
                    )
                },
            )
            // Full Release Changelog Modal (Features + Patch Hotfixes in chronological order)
            .when(self.state.changelog_modal_open, |el| {
                let entries: Vec<AnyElement> = crate::whats_new::RELEASE_CHANGELOG
                    .iter()
                    .map(|entry| {
                        let is_feature = entry.kind == crate::whats_new::ReleaseKind::Feature;
                        let (badge_bg, badge_ink) = if is_feature {
                            (theme.info_bg, theme.info_ink)
                        } else {
                            (theme.sunk, theme.soft)
                        };
                        let bullets: Vec<AnyElement> = entry
                            .bullets
                            .iter()
                            .map(|b| {
                                div()
                                    .flex()
                                    .items_start()
                                    .gap_2()
                                    .child(
                                        div()
                                            .mt(px(6.0))
                                            .size(px(4.0))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(theme.muted),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .line_height(px(18.0))
                                            .text_color(theme.soft)
                                            .child(*b),
                                    )
                                    .into_any_element()
                            })
                            .collect();

                        div()
                            .p_3p5()
                            .rounded_xl()
                            .bg(theme.surface_1)
                            .border_1()
                            .border_color(theme.hairline_subtle)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .font_family(
                                                        crate::theme::ui_mono_font_family(),
                                                    )
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.ink)
                                                    .child(format!("v{}", entry.version)),
                                            )
                                            .child(
                                                div()
                                                    .px_2()
                                                    .py(px(1.5))
                                                    .rounded_full()
                                                    .bg(badge_bg)
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(badge_ink)
                                                    .child(entry.kind.badge_label()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted)
                                            .child(entry.date),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child(entry.title),
                            )
                            .child(div().flex().flex_col().gap_1().children(bullets))
                            .into_any_element()
                    })
                    .collect();

                el.child(
                    div()
                        .id("changelog-modal-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
                            cx.stop_propagation();
                        })
                        .bg(rgba(0x0b0c0e88))
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.changelog_modal_open = false;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("changelog-modal-card")
                                .w(px(540.0))
                                .max_w_full()
                                .max_h(px(640.0))
                                .p_5()
                                .rounded(px(20.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line_strong)
                                .shadow_lg()
                                .flex()
                                .flex_col()
                                .gap_3p5()
                                .on_click(|_ev, _window, cx| {
                                    cx.stop_propagation();
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.0))
                                                .child(
                                                    div()
                                                        .text_size(px(16.5))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child("Release Changelog"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.muted)
                                                        .child(format!(
                                                            "Eigna Bots v{CURRENT_APP_VERSION} · Feature releases and patch fixes"
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("changelog-modal-close")
                                                .size(px(28.0))
                                                .rounded_md()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(theme.surface_3))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.changelog_modal_open = false;
                                                    cx.notify();
                                                }))
                                                .child(
                                                    svg()
                                                        .path("icons/x.svg")
                                                        .size(px(14.0))
                                                        .text_color(theme.muted),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("changelog-modal-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap_2p5()
                                        .children(entries),
                                )
                                .child(
                                    div()
                                        .pt_2p5()
                                        .border_t_1()
                                        .border_color(theme.hairline_subtle)
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .child(
                                            div()
                                                .id("changelog-modal-done")
                                                .px_4()
                                                .py(px(6.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.accent)
                                                .text_color(theme.accent_ink)
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.changelog_modal_open = false;
                                                    cx.notify();
                                                }))
                                                .child("Done"),
                                        ),
                                ),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn read_attached_file_snippet_handles_utf8_truncation_and_binary() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "eigna-bots-attach-test-{}-{}",
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let small = dir.join("notes.txt");
        std::fs::write(&small, "hello cross-platform").unwrap();
        let (name, text) = read_attached_file_snippet(&small).unwrap();
        assert_eq!(name, "notes.txt");
        assert_eq!(text, "hello cross-platform");

        let large = dir.join("large.log");
        std::fs::write(&large, "a".repeat(9000)).unwrap();
        let (lname, ltext) = read_attached_file_snippet(&large).unwrap();
        assert_eq!(lname, "large.log");
        assert!(ltext.contains("truncated; total 9000 bytes"));

        let bin = dir.join("blob.bin");
        std::fs::write(&bin, [0xffu8, 0xfe, 0x00, 0x01]).unwrap();
        let (bname, btext) = read_attached_file_snippet(&bin).unwrap();
        assert_eq!(bname, "blob.bin");
        assert_eq!(btext, "(Binary file, 4 bytes)");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sign_in_poll_stays_below_gateway_rate_limit_and_surfaces_errors_cleanly() {
        // 3s cadence = 20 req/min max, safely below the gateway's 30 req/min ACTION_LIMITS cap.
        let poll_ms = SIGN_IN_POLL_TICKS_200MS * 200;
        assert_eq!(poll_ms, 3_000);
        assert!(60_000 / poll_ms < 30);
        assert_eq!(
            SIGN_IN_INITIAL_STATUS_DETAIL,
            "Opened app.eigna.ai in your browser. Finish signing in to unlock Eigna Bots."
        );

        // HTTP 429 triggers an extra 3s backoff and calm status copy.
        let (backoff_429, detail_429) = handoff_poll_error_decision(
            "Sign-in check returned HTTP 429. Try again in a moment.",
            1,
        );
        assert_eq!(backoff_429, SIGN_IN_RATE_LIMIT_BACKOFF_TICKS_200MS);
        assert!(detail_429.is_some());

        // Single non-429 blip stays quiet; 2nd consecutive error surfaces real diagnostics.
        assert_eq!(
            handoff_poll_error_decision("Sign-in check returned HTTP 500.", 1),
            (0, None)
        );
        let (backoff_500, detail_500) =
            handoff_poll_error_decision("Sign-in check returned HTTP 500.", 2);
        assert_eq!(backoff_500, 0);
        assert!(detail_500.unwrap_or_default().contains("HTTP 500"));
    }

    #[test]
    fn read_attached_file_for_composer_resizes_large_images_errors_on_corrupt_and_allows_dicom() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "eigna-bots-ref-img-test-{}-{}",
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&dir).unwrap();

        // Small PNG encodes directly.
        let small_path = dir.join("small.png");
        let small_img = image::RgbImage::from_pixel(8, 8, image::Rgb([10, 20, 30]));
        let mut small_png = Vec::new();
        image::DynamicImage::ImageRgb8(small_img)
            .write_to(
                &mut std::io::Cursor::new(&mut small_png),
                image::ImageFormat::Png,
            )
            .unwrap();
        std::fs::write(&small_path, &small_png).unwrap();
        let (name, _snippet, _p, ref_b64) = read_attached_file_for_composer(&small_path).unwrap();
        assert_eq!(name, "small.png");
        assert!(ref_b64.is_some());

        // Oversized (> 5 MB) corrupt PNG surfaces a clear error instead of silently dropping.
        let bad_path = dir.join("corrupt.png");
        std::fs::write(&bad_path, vec![0x99u8; 5_100_000]).unwrap();
        let err = read_attached_file_for_composer(&bad_path).unwrap_err();
        assert!(err.contains("could not be decoded"));

        // Medical DICOM scan does not fail raster reference-frame encoding.
        let dicom_path = dir.join("chest.dcm");
        std::fs::write(&dicom_path, b"DICM_STUDY_HEADER").unwrap();
        let (dname, _dsnippet, _dp, dref) = read_attached_file_for_composer(&dicom_path).unwrap();
        assert_eq!(dname, "chest.dcm");
        assert!(dref.is_none());

        // Honest voice toggle banners never claim active live mic streaming or use double dashes.
        for banner in [
            LIVE_DUPLEX_SELECTED_BANNER,
            LIVE_DUPLEX_OFF_BANNER,
            DICTATION_SELECTED_BANNER,
            DICTATION_OFF_BANNER,
        ] {
            assert!(!banner.contains("--"));
            assert!(!banner.contains('\u{2014}'));
            assert!(!banner.to_ascii_lowercase().contains("session active"));
        }
        assert!(LIVE_DUPLEX_SELECTED_BANNER.contains("real-time mic streaming finishes connecting"));
        assert!(DICTATION_SELECTED_BANNER.contains("/v1/audio/transcriptions"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_reference_video_for_composer_validates_extension_magic_bytes_and_encodes_b64() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "eigna-bots-ref-vid-test-{}-{}",
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&dir).unwrap();

        // Valid MP4 passes and encodes base64.
        let mp4_path = dir.join("clip.mp4");
        let mp4_bytes = b"\x00\x00\x00\x1cftypisom\x00\x00\x02\x00isommp41";
        std::fs::write(&mp4_path, mp4_bytes).unwrap();
        let (name, _path, b64) = read_reference_video_for_composer(&mp4_path).unwrap();
        assert_eq!(name, "clip.mp4");
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(&b64)
                .unwrap(),
            mp4_bytes
        );

        // Valid WebM passes.
        let webm_path = dir.join("motion.webm");
        let webm_bytes = b"\x1A\x45\xDF\xA3\x9F\x42\x86\x81\x01";
        std::fs::write(&webm_path, webm_bytes).unwrap();
        assert!(read_reference_video_for_composer(&webm_path).is_ok());

        // Unsupported extension rejected cleanly.
        let txt_path = dir.join("notes.txt");
        std::fs::write(&txt_path, b"not a video").unwrap();
        let ext_err = read_reference_video_for_composer(&txt_path).unwrap_err();
        assert!(ext_err.contains(".mp4"));

        // Fake `.mp4` containing text rejected by magic byte check.
        let fake_mp4 = dir.join("fake.mp4");
        std::fs::write(&fake_mp4, b"plain text pretending to be mp4").unwrap();
        let magic_err = read_reference_video_for_composer(&fake_mp4).unwrap_err();
        assert!(magic_err.contains("Unsupported reference video format"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inline_video_frame_cache_enforces_bounded_lru_caps_for_videos_and_posters() {
        fn dummy_frame(b: u8) -> Arc<RenderImage> {
            let buf = image::RgbaImage::from_pixel(1, 1, image::Rgba([b, 0, 0, 255]));
            Arc::new(RenderImage::new(vec![image::Frame::new(buf)]))
        }

        let mut cache = InlineVideoFrameCache::default();
        cache.insert_frames("v1".into(), vec![dummy_frame(1)]);
        cache.insert_frames("v2".into(), vec![dummy_frame(2)]);
        cache.insert_frames("v3".into(), vec![dummy_frame(3)]);
        assert_eq!(cache.frames.len(), MAX_CACHED_INLINE_VIDEOS);

        // Refreshing v1 moves it to the back so v2 becomes oldest and gets evicted on v4.
        cache.insert_frames("v1".into(), vec![dummy_frame(11), dummy_frame(12)]);
        cache.insert_frames("v4".into(), vec![dummy_frame(4)]);
        assert_eq!(cache.frames.len(), MAX_CACHED_INLINE_VIDEOS);
        assert!(cache.get_frames("v2").is_none());
        assert_eq!(cache.get_frames("v1").unwrap().len(), 2);
        assert!(cache.get_frames("v3").is_some());
        assert!(cache.get_frames("v4").is_some());

        // Posters cap cleanly at MAX_CACHED_VIDEO_POSTERS.
        for i in 0..(MAX_CACHED_VIDEO_POSTERS + 3) {
            cache.insert_poster(format!("p{i}"), dummy_frame(i as u8));
        }
        assert_eq!(cache.posters.len(), MAX_CACHED_VIDEO_POSTERS);
        assert!(cache.get_poster("p0").is_none());
        assert!(cache.get_poster("p2").is_none());
        assert!(cache.get_poster("p3").is_some());
        assert!(cache.get_poster("p14").is_some());
    }
}
