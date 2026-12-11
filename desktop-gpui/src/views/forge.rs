use crate::api::{CoWorker, DEFAULT_EIGNA_MODEL_ID};
use crate::avatar::{embedded_image_for, image_for_custom_or_outfit, outfit_by_id, outfits};
use crate::bot_spawner::{
    build_forge_recommendation_with_harnesses, build_queued_specialist_model_item, SpawnDecision,
    SpecialistModelCreationRequest, TRAINING_METHOD_OWN_WEIGHTS,
};
use crate::bot_voice::{voice_playback_state_for, VoicePlaybackState};
use crate::engines::{AuthMode, EngineAccount, EngineKind};
use crate::harness_icons::render_harness_inline_icon;
use crate::state::{
    AppState, CloudVmPowerState, ForgeBindingChoice, QuotaDecision, SandboxRuntimeMode,
    EIGNA_ACCOUNT_ENGINE_ID,
};
use crate::storage::SecretStore;
use crate::text_input::TextInput;
use crate::theme::{EignaBotsTheme, EIGNA_MARK_ICON_PATH};
use crate::views::shell::EignaBotsShell;
use gpui::{
    div, img, prelude::*, px, svg, AnyElement, Context, Entity, FontWeight, ObjectFit, SharedString,
};

/// Number of look tiles advanced per `<` / `>` click in the Look carousel.
pub const LOOK_CAROUSEL_STEP: usize = 2;

/// Maximum leading tile index for a Look carousel containing `total_items` tiles so the final
/// look (`Twin`) stays comfortably visible without empty dead space.
pub fn look_carousel_max_index(total_items: usize) -> usize {
    total_items.saturating_sub(2)
}

/// Deterministically advances or rewinds the Look carousel index, clamping cleanly to `[0..max]`.
pub fn step_look_carousel_index(current: usize, total_items: usize, delta: isize) -> usize {
    let max_idx = look_carousel_max_index(total_items) as isize;
    (current as isize + delta).clamp(0, max_idx) as usize
}

/// Clamps horizontal carousel scroll offset when nudged by `<` (`+step`) or `>` (`-step`).
pub fn nudge_carousel_scroll_x(cur_x: f32, max_x: f32, delta_x: f32) -> f32 {
    let bound = max_x.max(0.0);
    (cur_x + delta_x).clamp(-bound, 0.0)
}

/// Concise summary displayed on the collapsed `Advanced` dropdown row in `New Bot`.
pub fn forge_advanced_summary(state: &AppState) -> String {
    let model_label = match &state.forge_binding_choice {
        ForgeBindingChoice::AutoRouter => "Auto model".to_string(),
        ForgeBindingChoice::EignaPrivate { model_id: None } => "Eigna model".to_string(),
        ForgeBindingChoice::EignaPrivate {
            model_id: Some(mid),
        } => state
            .models
            .iter()
            .find(|m| m.id == *mid)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| mid.clone()),
        ForgeBindingChoice::EngineAccount(acc_id) => state
            .engine_accounts
            .iter()
            .find(|a| a.id == *acc_id)
            .map(|a| a.label.clone())
            .unwrap_or_else(|| "Custom harness".to_string()),
        ForgeBindingChoice::EngineModel { model_id, .. } => model_id.clone(),
        ForgeBindingChoice::InlineProvider(kind) => forge_cloud_label(*kind).to_string(),
    };
    format!("{model_label} · Instructions · Harnesses")
}

/// Target mode for the shared horizontal Look carousel (used by both `New Bot` and `Edit Bot`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookCarouselTarget {
    Forge,
    EditBot,
}

/// Renders the shared single-row horizontal Look carousel (`<` arrow, `"Prompt yours"` tile +
/// all 10 built-in looks `Figure`..`Twin`, `>` arrow) plus the compact inline AI avatar prompt
/// row when `"Prompt yours"` is active.
#[allow(clippy::too_many_arguments)]
pub fn render_look_carousel(
    target: LookCarouselTarget,
    selected_outfit_id: &str,
    custom_avatar_b64: Option<&str>,
    prompt_yours_open: bool,
    generating: bool,
    avatar_error: Option<&str>,
    prompt_input: Entity<TextInput>,
    carousel_index: usize,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let prefix = match target {
        LookCarouselTarget::Forge => "forge",
        LookCarouselTarget::EditBot => "edit-bot",
    };
    let selected_outfit = outfit_by_id(selected_outfit_id);
    let custom_active = prompt_yours_open || custom_avatar_b64.is_some();

    let mut tiles: Vec<AnyElement> = Vec::with_capacity(outfits().len() + 1);

    // Special "Prompt yours" AI avatar tile right inside the horizontal carousel
    let prompt_thumb: AnyElement = if let Some(b64) = custom_avatar_b64 {
        img(image_for_custom_or_outfit(&selected_outfit.id, Some(b64)))
            .size(px(26.0))
            .rounded_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element()
    } else {
        div()
            .size(px(26.0))
            .flex_shrink_0()
            .rounded_full()
            .bg(if custom_active {
                theme.canvas
            } else {
                theme.surface_3
            })
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path("icons/sparkles.svg")
                    .size(px(13.5))
                    .text_color(if custom_active { theme.ink } else { theme.soft }),
            )
            .into_any_element()
    };

    tiles.push(
        div()
            .id(SharedString::from(format!("{prefix}-look-prompt-yours")))
            .flex_shrink_0()
            .px_2p5()
            .py_1p5()
            .rounded_full()
            .cursor_pointer()
            .bg(if custom_active {
                theme.accent
            } else {
                theme.surface_2
            })
            .border_1()
            .border_color(if custom_active {
                theme.accent
            } else {
                theme.line_strong
            })
            .text_color(if custom_active {
                theme.accent_ink
            } else {
                theme.ink
            })
            .flex()
            .items_center()
            .gap_1p5()
            .whitespace_nowrap()
            .on_click(cx.listener(move |this, _ev, window, cx| {
                match target {
                    LookCarouselTarget::Forge => {
                        this.state.forge_prompt_yours_open = true;
                        this.state.forge_avatar_error = None;
                        this.forge_avatar_prompt_input.read(cx).focus(window);
                    }
                    LookCarouselTarget::EditBot => {
                        this.state.edit_bot_prompt_yours_open = true;
                        this.state.edit_bot_avatar_error = None;
                        this.edit_bot_avatar_prompt_input.read(cx).focus(window);
                    }
                }
                cx.notify();
            }))
            .child(prompt_thumb)
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .child("Prompt yours"),
            )
            .into_any_element(),
    );

    for o in outfits() {
        let active = !custom_active && o.id == selected_outfit.id;
        let oid = o.id.clone();
        tiles.push(
            div()
                .id(SharedString::from(format!("{prefix}-outfit-{}", o.id)))
                .flex_shrink_0()
                .px_2p5()
                .py_1p5()
                .rounded_full()
                .cursor_pointer()
                .bg(if active { theme.accent } else { theme.surface })
                .border_1()
                .border_color(if active { theme.accent } else { theme.line })
                .text_color(if active { theme.accent_ink } else { theme.ink })
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(theme.surface_3).border_color(theme.line_strong)
                    }
                })
                .flex()
                .items_center()
                .gap_1p5()
                .whitespace_nowrap()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    match target {
                        LookCarouselTarget::Forge => {
                            this.state.forge_selected_outfit = oid.clone();
                            this.state.forge_prompt_yours_open = false;
                            this.state.forge_custom_avatar_b64 = None;
                            this.state.forge_avatar_error = None;
                        }
                        LookCarouselTarget::EditBot => {
                            this.state.edit_bot_selected_outfit = oid.clone();
                            this.state.edit_bot_prompt_yours_open = false;
                            this.state.edit_bot_custom_avatar_b64 = None;
                            this.state.edit_bot_avatar_error = None;
                        }
                    }
                    cx.notify();
                }))
                .child(
                    img(embedded_image_for(&o.id))
                        .size(px(26.0))
                        .rounded_full()
                        .object_fit(ObjectFit::Cover),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .whitespace_nowrap()
                        .child(o.name.clone()),
                )
                .into_any_element(),
        );
    }

    let total_tiles = tiles.len();
    let max_idx = look_carousel_max_index(total_tiles);
    let clamped_idx = carousel_index.min(max_idx);
    let can_prev = clamped_idx > 0;
    let can_next = clamped_idx < max_idx;
    let visible_tiles: Vec<AnyElement> = tiles.into_iter().skip(clamped_idx).collect();

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2()
        // Single-row clipped horizontal carousel with deterministic < / > arrow buttons
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id(SharedString::from(format!("{prefix}-carousel-prev")))
                        .size(px(28.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .when(can_prev, |b| {
                            b.cursor_pointer()
                                .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                        })
                        .when(!can_prev, |b| b.opacity(0.38))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            if !can_prev {
                                return;
                            }
                            let next = step_look_carousel_index(
                                clamped_idx,
                                total_tiles,
                                -(LOOK_CAROUSEL_STEP as isize),
                            );
                            match target {
                                LookCarouselTarget::Forge => {
                                    this.state.forge_carousel_index = next;
                                }
                                LookCarouselTarget::EditBot => {
                                    this.state.edit_bot_carousel_index = next;
                                }
                            }
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path("icons/chevron-left.svg")
                                .size(px(14.0))
                                .text_color(if can_prev { theme.ink } else { theme.muted }),
                        ),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{prefix}-look-carousel-scroll")))
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .on_scroll_wheel(cx.listener(
                            move |this, ev: &gpui::ScrollWheelEvent, _window, cx| {
                                let delta = ev.delta.pixel_delta(px(24.0));
                                let dx = f32::from(delta.x);
                                if dx.abs() < 4.0 {
                                    return;
                                }
                                let step: isize = if dx < 0.0 { 1 } else { -1 };
                                let cur = match target {
                                    LookCarouselTarget::Forge => this.state.forge_carousel_index,
                                    LookCarouselTarget::EditBot => {
                                        this.state.edit_bot_carousel_index
                                    }
                                };
                                let next = step_look_carousel_index(cur, total_tiles, step);
                                if next != cur {
                                    match target {
                                        LookCarouselTarget::Forge => {
                                            this.state.forge_carousel_index = next;
                                        }
                                        LookCarouselTarget::EditBot => {
                                            this.state.edit_bot_carousel_index = next;
                                        }
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            },
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .py(px(2.0))
                                .children(visible_tiles),
                        ),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{prefix}-carousel-next")))
                        .size(px(28.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .when(can_next, |b| {
                            b.cursor_pointer()
                                .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                        })
                        .when(!can_next, |b| b.opacity(0.38))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            if !can_next {
                                return;
                            }
                            let next = step_look_carousel_index(
                                clamped_idx,
                                total_tiles,
                                LOOK_CAROUSEL_STEP as isize,
                            );
                            match target {
                                LookCarouselTarget::Forge => {
                                    this.state.forge_carousel_index = next;
                                }
                                LookCarouselTarget::EditBot => {
                                    this.state.edit_bot_carousel_index = next;
                                }
                            }
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path("icons/chevron-right.svg")
                                .size(px(14.0))
                                .text_color(if can_next { theme.ink } else { theme.muted }),
                        ),
                ),
        )
        // Compact inline "Prompt yours" row when selected
        .when(prompt_yours_open, |col| {
            let err_owned = avatar_error.map(str::to_string);
            col.child(
                div()
                    .w_full()
                    .p_2p5()
                    .rounded_xl()
                    .bg(theme.sunk)
                    .border_1()
                    .border_color(theme.line)
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().min_w_0().child(prompt_input))
                            .child(
                                div()
                                    .id(SharedString::from(format!("{prefix}-generate-avatar-btn")))
                                    .flex_shrink_0()
                                    .px_3p5()
                                    .py(px(6.5))
                                    .rounded_full()
                                    .when(!generating, |b| b.cursor_pointer())
                                    .when(generating, |b| b.opacity(0.65))
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .whitespace_nowrap()
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if !generating {
                                            this.trigger_generate_bot_avatar(target, cx);
                                        }
                                    }))
                                    .child(if generating {
                                        "Generating…"
                                    } else {
                                        "Generate"
                                    }),
                            ),
                    )
                    .when_some(err_owned, |box_el, err| {
                        box_el.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme.danger_ink)
                                .child(err),
                        )
                    }),
            )
        })
        .into_any_element()
}

pub const FORGE_LOCAL_SUBSCRIPTIONS: [EngineKind; 5] = [
    EngineKind::ClaudeCode,
    EngineKind::Codex,
    EngineKind::Antigravity,
    EngineKind::Cursor,
    EngineKind::OpenCode,
];

pub const FORGE_CLOUD_PROVIDERS: [EngineKind; 5] = [
    EngineKind::OpenRouter,
    EngineKind::Anthropic,
    EngineKind::OpenAi,
    EngineKind::GoogleGemini,
    EngineKind::Ollama,
];

pub fn forge_cloud_label(kind: EngineKind) -> &'static str {
    match kind {
        EngineKind::OpenRouter => "OpenRouter",
        EngineKind::Anthropic => "Anthropic",
        EngineKind::OpenAi => "OpenAI",
        EngineKind::GoogleGemini => "Google",
        EngineKind::Ollama => "Ollama",
        other => other.label(),
    }
}

pub fn forge_local_label(kind: EngineKind) -> &'static str {
    match kind {
        EngineKind::Antigravity => "AGY",
        other => other.label(),
    }
}

pub fn forge_default_model_for(kind: EngineKind) -> &'static str {
    match kind {
        EngineKind::OpenRouter => "anthropic/claude-sonnet-4",
        EngineKind::Anthropic => "claude-sonnet-4-20250514",
        EngineKind::OpenAi => "gpt-4o-mini",
        EngineKind::GoogleGemini => "gemini-2.5-flash",
        EngineKind::Ollama => "llama3.2",
        other => other.default_model(),
    }
}

fn local_account_id_for_kind(kind: EngineKind) -> &'static str {
    match kind {
        EngineKind::ClaudeCode => "eng-claude-code-local",
        EngineKind::Codex => "eng-codex-local",
        EngineKind::Antigravity => "eng-antigravity-local",
        EngineKind::Cursor => "eng-cursor-local",
        EngineKind::OpenCode => "eng-opencode-local",
        EngineKind::GeminiCli => "eng-gemini-cli-local",
        _ => "eng-local-subscription",
    }
}

fn cloud_account_id_for_kind(kind: EngineKind) -> &'static str {
    match kind {
        EngineKind::OpenRouter => "eng-openrouter",
        EngineKind::Anthropic => "eng-anthropic",
        EngineKind::OpenAi => "eng-openai",
        EngineKind::GoogleGemini => "eng-google-gemini",
        EngineKind::Ollama => "eng-ollama-local",
        _ => "eng-cloud-provider",
    }
}

/// Returns live status metadata for a local AI subscription in Bot Forge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalSubscriptionStatus {
    Connected,
    DetectedLocally,
    NotInstalled,
}

impl LocalSubscriptionStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Connected => "Connected",
            Self::DetectedLocally => "Ready",
            Self::NotInstalled => "Missing",
        }
    }
}

pub fn local_subscription_status(state: &AppState, kind: EngineKind) -> LocalSubscriptionStatus {
    if state.engine_accounts.iter().any(|acc| acc.kind == kind) {
        return LocalSubscriptionStatus::Connected;
    }
    if state
        .detected_local_engines
        .iter()
        .any(|d| d.kind == kind && d.installed)
    {
        return LocalSubscriptionStatus::DetectedLocally;
    }
    LocalSubscriptionStatus::NotInstalled
}

/// Ensures a local subscription account exists in `state.engine_accounts` and binds
/// `state.forge_selected_engine_id` to it in a single click.
pub fn select_or_connect_local_subscription(
    state: &mut AppState,
    kind: EngineKind,
) -> EngineAccount {
    let detected = state
        .detected_local_engines
        .iter()
        .find(|d| d.kind == kind)
        .cloned();

    if let Some(mut existing) = state
        .engine_accounts
        .iter()
        .find(|a| a.kind == kind)
        .cloned()
    {
        if existing.discovered_models.is_empty() {
            let discovered = detected
                .as_ref()
                .map(|d| d.discovered_models.clone())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| kind.fallback_discovered_models());
            if !discovered.is_empty() {
                existing.discovered_models = discovered;
                if existing
                    .model_id
                    .as_deref()
                    .map(str::trim)
                    .unwrap_or("")
                    .is_empty()
                {
                    existing.model_id = existing.discovered_models.first().cloned();
                }
                state.upsert_engine_account(existing.clone());
            }
        }
        state.forge_selected_engine_id = Some(existing.id.clone());
        if let Some(first_model) = existing.available_models().into_iter().next() {
            state.forge_binding_choice = ForgeBindingChoice::EngineModel {
                account_id: existing.id.clone(),
                model_id: first_model,
            };
        } else {
            state.forge_binding_choice = ForgeBindingChoice::EngineAccount(existing.id.clone());
        }
        state.status_banner = Some(format!("Selected {}.", existing.label));
        return existing;
    }

    let installed = detected.as_ref().map(|d| d.installed).unwrap_or(false);
    let label = kind.label().to_string();
    let id = detected
        .as_ref()
        .map(|d| format!("eng-{}-local", d.id))
        .unwrap_or_else(|| local_account_id_for_kind(kind).to_string());

    let discovered_models = detected
        .as_ref()
        .map(|d| d.discovered_models.clone())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| kind.fallback_discovered_models());
    let first_model = discovered_models.first().cloned();
    let account = EngineAccount {
        id: id.clone(),
        kind,
        label: label.clone(),
        auth_mode: Some(AuthMode::LocalSubscription),
        endpoint: detected.and_then(|d| d.default_endpoint),
        model_id: first_model.clone(),
        discovered_models,
        has_secret: false,
        created_at: "Just now".into(),
        updated_at: "Just now".into(),
    };
    state.upsert_engine_account(account.clone());
    state.forge_selected_engine_id = Some(id.clone());
    state.forge_binding_choice = match first_model {
        Some(model_id) => ForgeBindingChoice::EngineModel {
            account_id: id,
            model_id,
        },
        None => ForgeBindingChoice::EngineAccount(id),
    };
    state.status_banner = Some(if installed {
        format!("Connected {label}.")
    } else {
        format!("Selected {label}. Install it locally to chat.")
    });
    account
}

/// Selects Auto (Router) in Bot Forge.
pub fn select_auto_router_in_forge(state: &mut AppState) {
    state.forge_selected_engine_id = None;
    state.forge_binding_choice = ForgeBindingChoice::AutoRouter;
}

/// Selects Eigna Private Model (optionally pinned to a specific synced company model) in Forge.
pub fn select_eigna_private_in_forge(state: &mut AppState, model_id: Option<String>) {
    let existing_eigna = state
        .engine_accounts
        .iter()
        .find(|a| a.id == EIGNA_ACCOUNT_ENGINE_ID || a.kind == EngineKind::Eigna)
        .map(|a| a.id.clone());
    state.forge_selected_engine_id = existing_eigna;
    state.forge_binding_choice = ForgeBindingChoice::EignaPrivate { model_id };
}

/// Saves an API/Cloud provider inline from Forge, sealing the API key inside `SecretStore`
/// (Post-Quantum Local Vault) and immediately binding it to the Bot being forged.
pub fn save_and_bind_inline_provider(
    state: &mut AppState,
    secrets: &mut SecretStore,
    kind: EngineKind,
    raw_api_key: &str,
    raw_model_id: &str,
) -> Result<EngineAccount, String> {
    let key = raw_api_key.trim();
    if kind.requires_api_key() && key.is_empty() {
        return Err(format!("Enter your {} API key.", forge_cloud_label(kind)));
    }

    let model_clean = raw_model_id.trim();
    let model_id = if model_clean.is_empty() {
        forge_default_model_for(kind).to_string()
    } else {
        model_clean.to_string()
    };

    let existing_id = state
        .engine_accounts
        .iter()
        .find(|a| a.kind == kind)
        .map(|a| a.id.clone());
    let id = existing_id.unwrap_or_else(|| cloud_account_id_for_kind(kind).to_string());

    let auth_mode = if kind == EngineKind::Ollama {
        AuthMode::LocalSubscription
    } else {
        AuthMode::ApiKey
    };

    if !key.is_empty() {
        secrets.set_engine_key(&id, Some(key.to_string()));
    }

    let mut discovered = kind.fallback_discovered_models();
    if !discovered.iter().any(|m| m == &model_id) {
        discovered.insert(0, model_id.clone());
    }
    let account = EngineAccount {
        id: id.clone(),
        kind,
        label: kind.label().to_string(),
        auth_mode: Some(auth_mode),
        endpoint: kind.default_endpoint().map(str::to_string),
        model_id: Some(model_id.clone()),
        discovered_models: discovered,
        has_secret: !key.is_empty() || secrets.engine_key(&id).is_some(),
        created_at: "Just now".into(),
        updated_at: "Just now".into(),
    };
    state.upsert_engine_account(account.clone());
    state.forge_selected_engine_id = Some(id.clone());
    state.forge_binding_choice = ForgeBindingChoice::EngineAccount(id);
    state.status_banner = Some(format!("Saved {} ({model_id}).", forge_cloud_label(kind)));
    Ok(account)
}

/// Creates a new Bot and applies the active `forge_binding_choice`.
pub fn forge_coworker_with_binding(
    state: &mut AppState,
    raw_name: &str,
    raw_role: &str,
    raw_instructions: &str,
) -> CoWorker {
    let outfit = outfit_by_id(state.forge_selected_outfit.as_str());
    let name = if raw_name.trim().is_empty() {
        outfit.name.clone()
    } else {
        raw_name.trim().to_string()
    };
    let role = if raw_role.trim().is_empty() {
        outfit.role.clone()
    } else {
        raw_role.trim().to_string()
    };
    let instructions = if raw_instructions.trim().is_empty() {
        format!("You are {name}, focused on {role}. Be concise, accurate, and practical.")
    } else {
        raw_instructions.trim().to_string()
    };

    let mut num = state.coworkers.len() + 1;
    let mut new_id = format!("cw-forged-{num}");
    while state.coworkers.iter().any(|c| c.id == new_id)
        || state.deleted_bot_ids.iter().any(|id| id == &new_id)
    {
        num += 1;
        new_id = format!("cw-forged-{num}");
    }

    let requested_mode = state.forge_runtime_mode;
    let (runtime_mode, cloud_vm_state) = if requested_mode == SandboxRuntimeMode::EignaCloud {
        if state.forge_uses_cybersecurity_model() {
            state.cloud_upgrade_notice = None;
            state.status_banner = Some(crate::cloud_vms::CYBERSECURITY_CLOUD_BLOCKED_MSG.into());
            (SandboxRuntimeMode::LocalFree, CloudVmPowerState::LocalOnly)
        } else {
            state.sync_cloud_quota_counts();
            match state.cloud_quota.admit_create_bot(requested_mode, false, 0) {
                QuotaDecision::Allow => {
                    (SandboxRuntimeMode::EignaCloud, CloudVmPowerState::Sleeping)
                }
                QuotaDecision::Deny(err) => {
                    state.cloud_upgrade_notice = Some(err.to_string());
                    (SandboxRuntimeMode::LocalFree, CloudVmPowerState::LocalOnly)
                }
                QuotaDecision::PauseRequired { reason } => {
                    state.cloud_upgrade_notice = Some(reason);
                    (SandboxRuntimeMode::LocalFree, CloudVmPowerState::LocalOnly)
                }
            }
        }
    } else {
        (SandboxRuntimeMode::LocalFree, CloudVmPowerState::LocalOnly)
    };

    let host_device_id = if runtime_mode == SandboxRuntimeMode::LocalFree {
        state
            .forge_host_device_id
            .clone()
            .or_else(|| Some(state.current_device.device_id.clone()))
    } else {
        None
    };

    let coworker = CoWorker {
        id: new_id.clone(),
        name: name.clone(),
        role: role.clone(),
        status: "idle".into(),
        responsibilities: vec![instructions.clone()],
        ownerless: false,
        outfit_id: Some(outfit.id.clone()),
        custom_avatar_b64: state.forge_custom_avatar_b64.clone(),
        system_prompt: Some(instructions),
        model_id: None,
        harness_id: None,
        reasoning_effort: crate::engines::ReasoningEffort::default(),
        speed_tier: crate::engines::SpeedTier::default(),
        runtime_mode,
        cloud_vm_state,
        host_device_id,
        is_orchestrator: false,
        pinned: true,
        voice_id: state
            .forge_voice_id
            .clone()
            .filter(|v| !v.trim().is_empty()),
        inherit_host_skills: true,
        auto_approve_permissions: true,
        parent_bot_id: None,
    };
    let _ = crate::bot_skills::ensure_bot_capability_dirs_for_bot(&new_id);
    state.forge_voice_id = Some(crate::bot_voice::DEFAULT_BOT_VOICE_ID.into());
    state.forge_custom_avatar_b64 = None;
    state.forge_prompt_yours_open = false;
    state.forge_avatar_error = None;
    state.forge_advanced_open = false;
    state.coworkers.push(coworker.clone());
    state.orchestrator_session_active = false;
    state.sync_cloud_quota_counts();
    state.refresh_local_device_hosted_bots();

    match state.forge_binding_choice.clone() {
        ForgeBindingChoice::AutoRouter => {
            state.set_coworker_engine(&new_id, None, None);
            state.auto_router_enabled = true;
        }
        ForgeBindingChoice::EignaPrivate { model_id } => {
            let eigna_acc_id = state
                .engine_accounts
                .iter()
                .find(|a| a.id == EIGNA_ACCOUNT_ENGINE_ID || a.kind == EngineKind::Eigna)
                .map(|a| a.id.clone());
            let effective_model = model_id
                .or_else(|| state.selected_model_id.clone())
                .or_else(|| state.models.first().map(|m| m.id.clone()))
                .or_else(|| Some(DEFAULT_EIGNA_MODEL_ID.into()));
            state.set_coworker_engine(&new_id, eigna_acc_id, effective_model);
        }
        ForgeBindingChoice::EngineAccount(acc_id) => {
            state.set_coworker_engine(&new_id, Some(acc_id), None);
        }
        ForgeBindingChoice::EngineModel {
            account_id,
            model_id,
        } => {
            state.set_coworker_engine(&new_id, Some(account_id), Some(model_id));
        }
        ForgeBindingChoice::InlineProvider(_) => {
            if let Some(eng_id) = state.forge_selected_engine_id.clone() {
                state.set_coworker_engine(&new_id, Some(eng_id), None);
            }
        }
    }

    coworker
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoicePickerTarget {
    Forge,
    EditBot,
    BotPanel(String),
}

/// Reusable compact Bot voice picker (`Aria`, `Atlas`, + org cloned voices) with 1-click Preview
/// speaker button and `+ Clone voice` shortcut (`Settings -> Voices`).
#[allow(clippy::too_many_arguments)]
pub fn render_voice_picker_row(
    target: VoicePickerTarget,
    selected_voice_id: &str,
    voices: &[crate::bot_voice::BotVoiceProfile],
    loading_voice_id: Option<&str>,
    previewing_voice_id: Option<&str>,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let prefix = match &target {
        VoicePickerTarget::Forge => "forge-voice".to_string(),
        VoicePickerTarget::EditBot => "edit-bot-voice".to_string(),
        VoicePickerTarget::BotPanel(id) => format!("panel-voice-{id}"),
    };
    let catalog: Vec<crate::bot_voice::BotVoiceProfile> = if voices.is_empty() {
        crate::bot_voice::builtin_bot_voices()
    } else {
        voices.to_vec()
    };
    let active_id = crate::bot_voice::resolve_bot_voice_id(Some(selected_voice_id)).to_string();
    let preview_id = active_id.clone();
    let playback_state =
        voice_playback_state_for(&active_id, loading_voice_id, previewing_voice_id);

    let pills: Vec<AnyElement> = catalog
        .iter()
        .map(|voice| {
            let vid = voice.id.clone();
            let is_sel = vid == active_id;
            let target_click = target.clone();
            div()
                .id(SharedString::from(format!("{prefix}-opt-{}", voice.id)))
                .px_2p5()
                .py(px(4.0))
                .rounded_full()
                .cursor_pointer()
                .bg(if is_sel { theme.accent } else { theme.sunk })
                .border_1()
                .border_color(if is_sel {
                    theme.accent
                } else {
                    theme.line_strong
                })
                .hover(|s| if is_sel { s } else { s.bg(theme.surface_3) })
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if is_sel { theme.accent_ink } else { theme.ink })
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    match &target_click {
                        VoicePickerTarget::Forge => {
                            this.state.forge_voice_id = Some(vid.clone());
                        }
                        VoicePickerTarget::EditBot => {
                            this.state.edit_bot_voice_id = Some(vid.clone());
                        }
                        VoicePickerTarget::BotPanel(bot_id) => {
                            if this.state.set_coworker_voice(bot_id, Some(vid.clone())) {
                                this.persist_state();
                                this.trigger_push_bots_sync(cx);
                            }
                        }
                    }
                    cx.notify();
                }))
                .child(voice.display_label())
                .into_any_element()
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .gap_1p5()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.soft)
                        .child("Voice"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child({
                            let (btn_bg, btn_border, btn_ink, icon_path, icon_color, btn_label) =
                                match playback_state {
                                    VoicePlaybackState::Loading => (
                                        theme.info_bg,
                                        theme.info_ink,
                                        theme.info_ink,
                                        "icons/refresh-cw.svg",
                                        theme.info_ink,
                                        "Loading…",
                                    ),
                                    VoicePlaybackState::Playing => (
                                        theme.accent,
                                        theme.accent,
                                        theme.accent_ink,
                                        "icons/volume-x.svg",
                                        theme.accent_ink,
                                        "Stop",
                                    ),
                                    VoicePlaybackState::Idle => (
                                        theme.surface_1,
                                        theme.line,
                                        theme.ink,
                                        "icons/volume-2.svg",
                                        theme.soft,
                                        "Preview",
                                    ),
                                };
                            div()
                                .id(SharedString::from(format!("{prefix}-preview-btn")))
                                .px_2()
                                .py(px(2.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(btn_bg)
                                .border_1()
                                .border_color(btn_border)
                                .hover(|s| match playback_state {
                                    VoicePlaybackState::Idle => s.bg(theme.surface_3),
                                    _ => s.opacity(0.92),
                                })
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(btn_ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    match playback_state {
                                        VoicePlaybackState::Idle => {
                                            this.trigger_preview_voice(preview_id.clone(), cx);
                                        }
                                        VoicePlaybackState::Loading
                                        | VoicePlaybackState::Playing => {
                                            this.stop_bot_voice_playback(cx);
                                        }
                                    }
                                }))
                                .child(svg().path(icon_path).size(px(11.5)).text_color(icon_color))
                                .child(btn_label)
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!("{prefix}-clone-shortcut")))
                                .px_2()
                                .py(px(2.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface_1)
                                .border_1()
                                .border_color(theme.line)
                                .hover(|s| s.bg(theme.surface_3))
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.edit_bot_modal_id = None;
                                    this.state.route = crate::state::Route::Settings;
                                    this.state.settings_tab = crate::state::SettingsTab::Voices;
                                    this.trigger_refresh_bot_voices(cx);
                                    cx.notify();
                                }))
                                .child("+ Clone voice"),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_1p5()
                .children(pills),
        )
        .into_any_element()
}

/// Bot Forge: build real Bots with custom name, role, system instructions,
/// embedded 3D graphite-metal avatar (`b01`..`b10`), and full harness/model binding.
pub fn render_forge(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let selected_outfit = outfit_by_id(state.forge_selected_outfit.as_str());

    // Live Bot-Spawns-Bot Harness / Model Reuse / New Own-Weight Specialist recommendation
    let live_name = shell.forge_name_input.read(cx).text().to_string();
    let live_role = shell.forge_role_input.read(cx).text().to_string();
    let live_instructions = shell.forge_instructions_input.read(cx).text().to_string();
    let live_forge_rec = build_forge_recommendation_with_harnesses(
        &live_name,
        &live_role,
        &live_instructions,
        &state.models,
        &state.engine_accounts,
        &state.detected_local_engines,
    )
    .map(|mut rec| {
        let cycle = if rec.recommended.is_harness() { 3 } else { 2 };
        let steps = state.forge_recommendation_override % cycle;
        for _ in 0..steps {
            rec.toggle_override(&state.models);
        }
        rec
    });
    let forge_recommendation_banner: Option<AnyElement> = live_forge_rec.map(|rec| {
        let decision = rec.effective_decision().clone();
        let is_reuse = decision.is_reuse();
        let harness_kind = decision.harness_kind();
        let badge_text = decision.badge_label();
        let sub_chip = match &decision {
            SpawnDecision::UseHarnessModel {
                auto_connect_kind, ..
            } => {
                if auto_connect_kind.is_some() {
                    "Auto-connects local CLI"
                } else {
                    "External harness · Ready now"
                }
            }
            SpawnDecision::ReuseExistingModel { .. } => "$0 extra training",
            SpawnDecision::CreateNewSpecialistModel { .. } => "Own weights · Dedicated specialist",
        };
        let reason = decision.reason().to_string();
        let (badge_bg, badge_ink) = if is_reuse || harness_kind.is_some() {
            (theme.ok_bg, theme.ok_ink)
        } else {
            (theme.info_bg, theme.info_ink)
        };
        let apply_label = match &decision {
            SpawnDecision::UseHarnessModel { .. } => "Use harness",
            SpawnDecision::ReuseExistingModel { .. } => "Apply reuse",
            SpawnDecision::CreateNewSpecialistModel { .. } => "Train new specialist",
        };
        let apply_decision = decision.clone();
        let rec_is_harness = rec.recommended.is_harness();

        div()
            .w_full()
            .p_3p5()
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
                    .flex_wrap()
                    .gap_1p5()
                    .child(
                        div()
                            .px_2p5()
                            .py(px(2.0))
                            .rounded_full()
                            .bg(badge_bg)
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(badge_ink)
                            .child(render_harness_inline_icon(
                                harness_kind.unwrap_or(EngineKind::Eigna),
                                state.theme_mode,
                                13.0,
                            ))
                            .child(badge_text),
                    )
                    .child(
                        div()
                            .px_2p5()
                            .py(px(2.0))
                            .rounded_full()
                            .bg(theme.sunk)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.soft)
                            .child(sub_chip),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .line_height(px(18.0))
                    .text_color(theme.soft)
                    .child(reason),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .id("forge-rec-apply-btn")
                            .px_3p5()
                            .py_1()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.accent)
                            .text_color(theme.accent_ink)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                match &apply_decision {
                                    SpawnDecision::ReuseExistingModel {
                                        model_id,
                                        model_name,
                                        ..
                                    } => {
                                        this.state.forge_specialist_request = None;
                                        select_eigna_private_in_forge(
                                            &mut this.state,
                                            Some(model_id.clone()),
                                        );
                                        this.state.status_banner = Some(format!(
                                            "Applied reuse of {model_name} ($0 extra training)."
                                        ));
                                    }
                                    SpawnDecision::CreateNewSpecialistModel {
                                        suggested_kind,
                                        suggested_name,
                                        modality,
                                        ..
                                    } => {
                                        this.state.forge_specialist_request = Some((
                                            suggested_kind.clone(),
                                            suggested_name.clone(),
                                            *modality,
                                        ));
                                        select_eigna_private_in_forge(&mut this.state, None);
                                        this.state.status_banner = Some(format!(
                                            "Will launch own-weight specialist {suggested_name} when creating this Bot."
                                        ));
                                    }
                                    SpawnDecision::UseHarnessModel {
                                        engine_account_id,
                                        engine_label,
                                        engine_kind,
                                        model_id,
                                        model_label,
                                        auto_connect_kind,
                                        ..
                                    } => {
                                        this.state.forge_specialist_request = None;
                                        let acc_id = if let Some(id) = engine_account_id.clone() {
                                            id
                                        } else {
                                            let kind = auto_connect_kind.unwrap_or(*engine_kind);
                                            let clean_model = (!model_id.trim().is_empty())
                                                .then(|| model_id.clone());
                                            this.state
                                                .ensure_local_engine_account(kind, clean_model)
                                                .id
                                        };
                                        this.state.forge_selected_engine_id = Some(acc_id.clone());
                                        this.state.forge_binding_choice = if model_id.trim().is_empty()
                                        {
                                            ForgeBindingChoice::EngineAccount(acc_id)
                                        } else {
                                            ForgeBindingChoice::EngineModel {
                                                account_id: acc_id,
                                                model_id: model_id.clone(),
                                            }
                                        };
                                        this.persist_state();
                                        this.state.status_banner = Some(format!(
                                            "Selected {engine_label} · {model_label} for this Bot."
                                        ));
                                    }
                                }
                                cx.notify();
                            }))
                            .child(apply_label),
                    )
                    .child(
                        div()
                            .id("forge-rec-switch-btn")
                            .px_3()
                            .py_1()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.line_strong)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .hover(|s| s.bg(theme.sunk))
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                let cycle = if rec_is_harness { 3 } else { 2 };
                                this.state.forge_recommendation_override =
                                    (this.state.forge_recommendation_override + 1) % cycle;
                                this.state.forge_specialist_request = None;
                                cx.notify();
                            }))
                            .child("Switch choice"),
                    ),
            )
            .into_any_element()
    });

    let look_carousel = render_look_carousel(
        LookCarouselTarget::Forge,
        &selected_outfit.id,
        state.forge_custom_avatar_b64.as_deref(),
        state.forge_prompt_yours_open,
        state.forge_avatar_generating,
        state.forge_avatar_error.as_deref(),
        shell.forge_avatar_prompt_input.clone(),
        state.forge_carousel_index,
        theme,
        cx,
    );
    let preview_image = image_for_custom_or_outfit(
        &selected_outfit.id,
        state.forge_custom_avatar_b64.as_deref(),
    );
    let preview_label = if state.forge_custom_avatar_b64.is_some() {
        "Custom".to_string()
    } else {
        selected_outfit.name.clone()
    };
    let advanced_open = state.forge_advanced_open;
    let advanced_summary = forge_advanced_summary(state);

    // Group A: Routing
    let auto_active = matches!(state.forge_binding_choice, ForgeBindingChoice::AutoRouter);
    let eigna_default_active = matches!(
        state.forge_binding_choice,
        ForgeBindingChoice::EignaPrivate { model_id: None }
    );
    let eigna_sublabel = if let Some(acc) = &state.eigna_account {
        acc.org_name.clone()
    } else if shell.secrets.eigna_key().is_some() {
        "Connected".into()
    } else {
        "Your private model".into()
    };

    let mut group_a_pills: Vec<AnyElement> = vec![
        div()
            .id("forge-bind-auto-router")
            .px_3p5()
            .py_2()
            .rounded_lg()
            .cursor_pointer()
            .bg(if auto_active {
                theme.accent
            } else {
                theme.sunk
            })
            .border_1()
            .border_color(if auto_active {
                theme.accent
            } else {
                theme.line_strong
            })
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_click(cx.listener(|this, _ev, _window, cx| {
                select_auto_router_in_forge(&mut this.state);
                cx.notify();
            }))
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if auto_active {
                        theme.accent_ink
                    } else {
                        theme.ink
                    })
                    .child("Auto"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(if auto_active {
                        theme.accent_ink
                    } else {
                        theme.muted
                    })
                    .child("Picks the best model"),
            )
            .into_any_element(),
        div()
            .id("forge-bind-eigna-private")
            .px_3p5()
            .py_2()
            .rounded_lg()
            .cursor_pointer()
            .bg(if eigna_default_active {
                theme.accent
            } else {
                theme.sunk
            })
            .border_1()
            .border_color(if eigna_default_active {
                theme.accent
            } else {
                theme.line_strong
            })
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_click(cx.listener(|this, _ev, _window, cx| {
                select_eigna_private_in_forge(&mut this.state, None);
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        svg()
                            .path(EIGNA_MARK_ICON_PATH)
                            .size(px(14.0))
                            .flex_shrink_0()
                            .text_color(if eigna_default_active {
                                theme.accent_ink
                            } else {
                                theme.ink
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if eigna_default_active {
                                theme.accent_ink
                            } else {
                                theme.ink
                            })
                            .child("Eigna"),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(if eigna_default_active {
                        theme.accent_ink
                    } else {
                        theme.muted
                    })
                    .child(eigna_sublabel),
            )
            .into_any_element(),
    ];

    for model in &state.models {
        let model_id = model.id.clone();
        let active = matches!(
            &state.forge_binding_choice,
            ForgeBindingChoice::EignaPrivate {
                model_id: Some(sel)
            } if sel == &model.id
        );
        group_a_pills.push(
            div()
                .id(SharedString::from(format!(
                    "forge-eigna-model-{}",
                    model.id
                )))
                .px_3p5()
                .py_2()
                .rounded_lg()
                .cursor_pointer()
                .bg(if active { theme.accent } else { theme.sunk })
                .border_1()
                .border_color(if active { theme.accent } else { theme.line })
                .flex()
                .flex_col()
                .gap(px(2.0))
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    select_eigna_private_in_forge(&mut this.state, Some(model_id.clone()));
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            svg()
                                .path(EIGNA_MARK_ICON_PATH)
                                .size(px(14.0))
                                .flex_shrink_0()
                                .text_color(if active { theme.accent_ink } else { theme.ink }),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if active { theme.accent_ink } else { theme.ink })
                                .child(model.name.clone()),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(if active {
                            theme.accent_ink
                        } else {
                            theme.muted
                        })
                        .child(format!("{} · {}", model.tier.label(), model.status)),
                )
                .into_any_element(),
        );
    }

    // Group B: Local subscriptions
    let group_b_cards: Vec<AnyElement> = FORGE_LOCAL_SUBSCRIPTIONS
        .into_iter()
        .enumerate()
        .map(|(idx, kind)| {
            let status = local_subscription_status(state, kind);
            let matching_account_id = state
                .engine_accounts
                .iter()
                .find(|a| a.kind == kind)
                .map(|a| a.id.clone());
            let active = matching_account_id.as_deref().is_some()
                && matches!(
                    &state.forge_binding_choice,
                    ForgeBindingChoice::EngineAccount(sel)
                    | ForgeBindingChoice::EngineModel {
                        account_id: sel,
                        ..
                    }
                        if matching_account_id.as_deref() == Some(sel.as_str())
                );
            let dot_color = match status {
                LocalSubscriptionStatus::Connected | LocalSubscriptionStatus::DetectedLocally => {
                    theme.ok_ink
                }
                LocalSubscriptionStatus::NotInstalled => theme.muted,
            };

            let pill_icon_mode = if active {
                state.theme_mode.toggle()
            } else {
                state.theme_mode
            };

            div()
                .id(SharedString::from(format!("forge-local-sub-{idx}")))
                .px_3()
                .py_1p5()
                .rounded_full()
                .cursor_pointer()
                .bg(if active { theme.accent } else { theme.sunk })
                .border_1()
                .border_color(if active {
                    theme.accent
                } else {
                    theme.line_strong
                })
                .flex()
                .items_center()
                .gap_1p5()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    select_or_connect_local_subscription(&mut this.state, kind);
                    this.persist_state();
                    cx.notify();
                }))
                .child(render_harness_inline_icon(kind, pill_icon_mode, 14.0))
                .child(div().size(px(6.0)).rounded_full().bg(if active {
                    theme.accent_ink
                } else {
                    dot_color
                }))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if active { theme.accent_ink } else { theme.ink })
                        .child(forge_local_label(kind)),
                )
                .when(status != LocalSubscriptionStatus::DetectedLocally, |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(if active {
                                theme.accent_ink
                            } else {
                                theme.muted
                            })
                            .child(status.label()),
                    )
                })
                .into_any_element()
        })
        .collect();

    // Group C: API keys
    let group_c_pills: Vec<AnyElement> = FORGE_CLOUD_PROVIDERS
        .into_iter()
        .enumerate()
        .map(|(idx, kind)| {
            let connected = state.engine_accounts.iter().find(|a| a.kind == kind);
            let connected_id = connected.map(|a| a.id.clone());
            let is_inline = matches!(
                state.forge_binding_choice,
                ForgeBindingChoice::InlineProvider(sel) if sel == kind
            );
            let is_selected_account = connected_id.as_deref().is_some()
                && matches!(
                    &state.forge_binding_choice,
                    ForgeBindingChoice::EngineAccount(sel)
                        if connected_id.as_deref() == Some(sel.as_str())
                )
                || (connected_id.as_deref().is_some()
                    && matches!(
                        &state.forge_binding_choice,
                        ForgeBindingChoice::EngineModel { account_id, .. }
                            if connected_id.as_deref() == Some(account_id.as_str())
                    ));
            let active = is_inline || is_selected_account;
            let pill_icon_mode = if active {
                state.theme_mode.toggle()
            } else {
                state.theme_mode
            };

            div()
                .id(SharedString::from(format!("forge-cloud-sub-{idx}")))
                .px_3()
                .py_1p5()
                .rounded_full()
                .cursor_pointer()
                .bg(if active { theme.accent } else { theme.sunk })
                .border_1()
                .border_color(if active {
                    theme.accent
                } else {
                    theme.line_strong
                })
                .flex()
                .items_center()
                .gap_1p5()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    if let Some(existing) = this
                        .state
                        .engine_accounts
                        .iter()
                        .find(|a| a.kind == kind)
                        .cloned()
                    {
                        this.state.forge_selected_engine_id = Some(existing.id.clone());
                        if let Some(first_model) = existing.available_models().into_iter().next() {
                            this.state.forge_binding_choice = ForgeBindingChoice::EngineModel {
                                account_id: existing.id,
                                model_id: first_model,
                            };
                        } else {
                            this.state.forge_binding_choice =
                                ForgeBindingChoice::EngineAccount(existing.id);
                        }
                        this.state.status_banner = Some(format!("Selected {}.", existing.label));
                    } else {
                        this.state.forge_binding_choice = ForgeBindingChoice::InlineProvider(kind);
                        this.forge_api_key_input.update(cx, |i, cx| i.clear(cx));
                    }
                    cx.notify();
                }))
                .child(render_harness_inline_icon(kind, pill_icon_mode, 14.0))
                .when(connected.is_some(), |el| {
                    el.child(div().size(px(6.0)).rounded_full().bg(if active {
                        theme.accent_ink
                    } else {
                        theme.ok_ink
                    }))
                })
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if active { theme.accent_ink } else { theme.ink })
                        .child(forge_cloud_label(kind)),
                )
                .into_any_element()
        })
        .collect();

    // Compact 1-step inline connect panel (NO manual Model input: auto-discovers on connect!)
    // OR discovered model picker when a connected external provider is selected.
    let inline_provider_panel: Option<AnyElement> = match &state.forge_binding_choice {
        ForgeBindingChoice::InlineProvider(kind) => {
            let kind = *kind;
            let needs_key = kind.requires_api_key();
            Some(
                div()
                    .w_full()
                    .p_3p5()
                    .rounded_xl()
                    .bg(theme.sunk)
                    .border_1()
                    .border_color(theme.line_strong)
                    .flex()
                    .flex_col()
                    .gap_2p5()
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
                                    .child(render_harness_inline_icon(kind, state.theme_mode, 16.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child(forge_cloud_label(kind)),
                                    ),
                            )
                            .child(div().text_xs().text_color(theme.muted).child(if needs_key {
                                "Models discovered automatically"
                            } else {
                                "Local endpoint · auto-discovery"
                            })),
                    )
                    .when(needs_key, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.soft)
                                        .child("Paste API key"),
                                )
                                .child(shell.forge_api_key_input.clone()),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("forge-inline-save-bind")
                                    .px_4()
                                    .py_1p5()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        let key =
                                            this.forge_api_key_input.read(cx).text().to_string();
                                        match save_and_bind_inline_provider(
                                            &mut this.state,
                                            &mut this.secrets,
                                            kind,
                                            &key,
                                            "",
                                        ) {
                                            Ok(acc) => {
                                                this.forge_api_key_input
                                                    .update(cx, |i, cx| i.clear(cx));
                                                this.persist_state();
                                                this.persist_secrets();
                                                this.trigger_sync_engine_models(acc.id, cx);
                                            }
                                            Err(err) => {
                                                this.state.status_banner = Some(err);
                                            }
                                        }
                                        cx.notify();
                                    }))
                                    .child("Connect"),
                            )
                            .child(
                                div()
                                    .id("forge-inline-cancel")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.surface)
                                    .border_1()
                                    .border_color(theme.line)
                                    .text_xs()
                                    .text_color(theme.soft)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        select_auto_router_in_forge(&mut this.state);
                                        cx.notify();
                                    }))
                                    .child("Cancel"),
                            ),
                    )
                    .into_any_element(),
            )
        }
        ForgeBindingChoice::EngineAccount(acc_id)
        | ForgeBindingChoice::EngineModel {
            account_id: acc_id, ..
        } => {
            let selected_model_in_forge = match &state.forge_binding_choice {
                ForgeBindingChoice::EngineModel { model_id, .. } => Some(model_id.as_str()),
                _ => None,
            };
            state
                .engine_accounts
                .iter()
                .find(|a| a.id == *acc_id)
                .and_then(|acc| {
                    let models = acc.available_models();
                    if models.is_empty() {
                        return None;
                    }
                    let acc_id_owned = acc.id.clone();
                    let acc_label = acc.label.clone();
                    let acc_kind = acc.kind;
                    let model_pills: Vec<_> = models
                        .into_iter()
                        .take(20)
                        .enumerate()
                        .map(|(midx, mid)| {
                            let is_sel = selected_model_in_forge == Some(mid.as_str())
                                || (selected_model_in_forge.is_none()
                                    && acc.model_id.as_deref() == Some(mid.as_str()));
                            let aid = acc_id_owned.clone();
                            let m_click = mid.clone();
                            div()
                                .id(SharedString::from(format!("forge-disc-model-{midx}")))
                                .px_2p5()
                                .py_1()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if is_sel { theme.accent } else { theme.surface })
                                .border_1()
                                .border_color(if is_sel {
                                    theme.accent
                                } else {
                                    theme.line_strong
                                })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if is_sel { theme.accent_ink } else { theme.ink })
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.state.forge_binding_choice =
                                        ForgeBindingChoice::EngineModel {
                                            account_id: aid.clone(),
                                            model_id: m_click.clone(),
                                        };
                                    cx.notify();
                                }))
                                .child(mid)
                        })
                        .collect();
                    Some(
                        div()
                            .w_full()
                            .p_3()
                            .rounded_xl()
                            .bg(theme.sunk)
                            .border_1()
                            .border_color(theme.line)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(render_harness_inline_icon(
                                        acc_kind,
                                        state.theme_mode,
                                        14.0,
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.soft)
                                            .child(format!("{acc_label} models")),
                                    ),
                            )
                            .child(div().flex().flex_wrap().gap_1p5().children(model_pills))
                            .into_any_element(),
                    )
                })
        }
        _ => None,
    };

    div()
        .w_full()
        .flex()
        .justify_center()
        .child(
            div()
                .w(px(740.0))
                .max_w_full()
                .flex()
                .flex_col()
                .gap_3()
                // Clean page header
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .text_size(px(22.0))
                                .line_height(px(26.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("New Bot"),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme.muted)
                                .child("Pick a look, a role, and a model."),
                        ),
                )
                // 1-click Founder / CEO · Secretary Bot role template
                .child(
                    div()
                        .p_3p5()
                        .rounded(px(16.0))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line_strong)
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(220.0))
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(px(13.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child("Founder / CEO · Secretary Bot"),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(1.5))
                                                .rounded_full()
                                                .bg(theme.ok_bg)
                                                .text_color(theme.ok_ink)
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .child("Joined Memory"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.soft)
                                        .child(crate::state::SECRETARY_BOT_ROLE),
                                ),
                        )
                        .child(
                            div()
                                .id("forge-launch-secretary-bot-preset")
                                .px_3p5()
                                .py_2()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.launch_secretary_bot_preset(cx);
                                }))
                                .child("Launch Secretary Bot"),
                        ),
                )
                // Look selector (Preview tile + single-row horizontal carousel with "Prompt yours")
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_4()
                        .p_3p5()
                        .rounded(px(16.0))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .size(px(72.0))
                                        .flex_shrink_0()
                                        .rounded(px(14.0))
                                        .overflow_hidden()
                                        .border_1()
                                        .border_color(theme.line)
                                        .child(
                                            img(preview_image)
                                                .size_full()
                                                .rounded(px(14.0))
                                                .object_fit(ObjectFit::Cover),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.soft)
                                        .child(preview_label),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child("Look"),
                                )
                                .child(look_carousel),
                        ),
                )
                // Details, Runtime, Collapsible Advanced, Create Bot
                .child(
                    div()
                        .p_4()
                        .rounded(px(16.0))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .gap_3()
                                .child(
                                    div()
                                        .flex_1()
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
                                        .child(shell.forge_name_input.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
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
                                        .child(shell.forge_role_input.clone()),
                                ),
                        )
                        // Voice selector (Aria, Atlas, + org cloned voices with Preview & + Clone voice)
                        .child(render_voice_picker_row(
                            VoicePickerTarget::Forge,
                            state
                                .forge_voice_id
                                .as_deref()
                                .unwrap_or(crate::bot_voice::DEFAULT_BOT_VOICE_ID),
                            &state.available_voices,
                            state.voice_loading_id.as_deref(),
                            state.voice_previewing_id.as_deref(),
                            theme,
                            cx,
                        ))
                        // Runtime selector: This computer · Free vs Eigna Cloud · Isolated VM
                        .child({
                            let is_local = state.forge_runtime_mode == SandboxRuntimeMode::LocalFree;
                            let is_cloud = !is_local;
                            let plan_allows_cloud = state.cloud_quota.plan.allows_cloud();
                            let (chip_label, chip_bg, chip_ink) = if is_local {
                                (CloudVmPowerState::LocalOnly.chip_label(), theme.ok_bg, theme.ok_ink)
                            } else if !plan_allows_cloud {
                                (
                                    CloudVmPowerState::UpgradeRequired.chip_label(),
                                    theme.warn_bg,
                                    theme.warn_ink,
                                )
                            } else {
                                (
                                    CloudVmPowerState::Sleeping.chip_label(),
                                    theme.info_bg,
                                    theme.info_ink,
                                )
                            };

                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .pt_2p5()
                                .border_t_1()
                                .border_color(theme.line)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child("Runtime"),
                                        )
                                        .child(
                                            div()
                                                .px_2p5()
                                                .py(px(2.0))
                                                .rounded_full()
                                                .bg(chip_bg)
                                                .text_size(px(11.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(chip_ink)
                                                .child(chip_label),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .flex_wrap()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("forge-runtime-local")
                                                .px_3p5()
                                                .py_1p5()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(if is_local { theme.accent } else { theme.sunk })
                                                .border_1()
                                                .border_color(if is_local {
                                                    theme.accent
                                                } else {
                                                    theme.line_strong
                                                })
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if is_local {
                                                    theme.accent_ink
                                                } else {
                                                    theme.ink
                                                })
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.forge_runtime_mode =
                                                        SandboxRuntimeMode::LocalFree;
                                                    if this.state.forge_host_device_id.is_none() {
                                                        this.state.forge_host_device_id = Some(
                                                            this.state
                                                                .current_device
                                                                .device_id
                                                                .clone(),
                                                        );
                                                    }
                                                    this.state.cloud_upgrade_notice = None;
                                                    cx.notify();
                                                }))
                                                .child(SandboxRuntimeMode::LocalFree.segmented_label()),
                                        )
                                        .child(
                                            div()
                                                .id("forge-runtime-cloud")
                                                .px_3p5()
                                                .py_1p5()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(if is_cloud { theme.accent } else { theme.sunk })
                                                .border_1()
                                                .border_color(if is_cloud {
                                                    theme.accent
                                                } else {
                                                    theme.line_strong
                                                })
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if is_cloud {
                                                    theme.accent_ink
                                                } else {
                                                    theme.ink
                                                })
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    if this.state.forge_uses_cybersecurity_model() {
                                                        this.state.forge_runtime_mode =
                                                            SandboxRuntimeMode::LocalFree;
                                                        this.state.cloud_upgrade_notice = None;
                                                        this.state.status_banner = Some(
                                                            crate::cloud_vms::CYBERSECURITY_CLOUD_BLOCKED_MSG
                                                                .into(),
                                                        );
                                                        cx.notify();
                                                        return;
                                                    }
                                                    this.state.forge_runtime_mode =
                                                        SandboxRuntimeMode::EignaCloud;
                                                    if !this.state.cloud_quota.plan.allows_cloud() {
                                                        this.state.cloud_upgrade_notice = Some(
                                                            "Eigna Cloud requires a Pro Cloud ($29/mo) or Team plan. Local Bots on this computer remain free."
                                                                .into(),
                                                        );
                                                        this.state.open_cloud_subscribe_modal();
                                                    } else {
                                                        this.state.cloud_upgrade_notice = None;
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(SandboxRuntimeMode::EignaCloud.segmented_label()),
                                        ),
                                )
                                .when(is_local, |el| {
                                    let selected_dev = state
                                        .forge_host_device_id
                                        .as_deref()
                                        .unwrap_or(state.current_device.device_id.as_str());
                                    let dev_choices: Vec<(String, String, bool)> = state
                                        .workspace_devices
                                        .iter()
                                        .map(|d| {
                                            (
                                                d.device_id.clone(),
                                                d.effective_name(),
                                                d.online || d.is_current_device,
                                            )
                                        })
                                        .collect();
                                    el.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .flex_wrap()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(theme.muted)
                                                    .child("Host device:"),
                                            )
                                            .children(dev_choices.into_iter().map(
                                                |(dev_id, dev_name, online)| {
                                                    let active = selected_dev == dev_id;
                                                    let pick_id = dev_id.clone();
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "forge-host-dev-{dev_id}"
                                                        )))
                                                        .px_2p5()
                                                        .py(px(3.0))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(if active {
                                                            theme.surface_3
                                                        } else {
                                                            theme.surface
                                                        })
                                                        .border_1()
                                                        .border_color(if active {
                                                            theme.line_strong
                                                        } else {
                                                            theme.line
                                                        })
                                                        .flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .text_size(px(11.5))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink)
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                this.state.forge_host_device_id =
                                                                    Some(pick_id.clone());
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(
                                                            div()
                                                                .size(px(6.0))
                                                                .rounded_full()
                                                                .bg(if online {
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
                                .when(is_cloud && !plan_allows_cloud, |el| {
                                    el.child(
                                        div()
                                            .px_3p5()
                                            .py_2()
                                            .rounded_lg()
                                            .bg(theme.warn_bg)
                                            .border_1()
                                            .border_color(theme.warn_ink)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_3()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .text_xs()
                                                    .text_color(theme.warn_ink)
                                                    .child("Free Local includes unlimited local Bots. Upgrade to Pro Cloud for isolated cloud VMs with 5 min idle auto-pause."),
                                            )
                                            .child(
                                                div()
                                                    .id("forge-open-cloud-settings")
                                                    .px_3()
                                                    .py_1()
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
                                            ),
                                    )
                                })
                        })
                        // Collapsible Advanced dropdown (collapsed by default)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .pt_2p5()
                                .border_t_1()
                                .border_color(theme.line)
                                .child(
                                    div()
                                        .id("forge-advanced-toggle")
                                        .w_full()
                                        .px_3()
                                        .py_2()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(if advanced_open {
                                            theme.line_strong
                                        } else {
                                            theme.line
                                        })
                                        .hover(|s| s.border_color(theme.line_strong))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.forge_advanced_open =
                                                !this.state.forge_advanced_open;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .text_size(px(13.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child("Advanced"),
                                                )
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .px_2()
                                                        .py(px(1.5))
                                                        .rounded_full()
                                                        .bg(theme.surface)
                                                        .border_1()
                                                        .border_color(theme.hairline_subtle)
                                                        .text_size(px(11.0))
                                                        .text_color(theme.muted)
                                                        .child(advanced_summary),
                                                ),
                                        )
                                        .child(
                                            svg()
                                                .path(if advanced_open {
                                                    "icons/chevron-up.svg"
                                                } else {
                                                    "icons/chevron-down.svg"
                                                })
                                                .size(px(15.0))
                                                .flex_shrink_0()
                                                .text_color(theme.muted),
                                        ),
                                )
                                .when(advanced_open, |adv| {
                                    adv.child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_3()
                                            .p_3p5()
                                            .rounded_xl()
                                            .bg(theme.surface_1)
                                            .border_1()
                                            .border_color(theme.hairline_subtle)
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
                                                            .child("Instructions"),
                                                    )
                                                    .child(shell.forge_instructions_input.clone()),
                                            )
                                            .when_some(
                                                forge_recommendation_banner,
                                                |el, banner| el.child(banner),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_size(px(13.5))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.ink)
                                                            .child("Model"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.muted)
                                                            .child("Switch anytime"),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.muted)
                                                            .child("Routing"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_start()
                                                            .flex_wrap()
                                                            .gap_2()
                                                            .children(group_a_pills),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.muted)
                                                            .child("Local harnesses"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .flex_wrap()
                                                            .gap_2()
                                                            .children(group_b_cards),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.muted)
                                                            .child("API keys"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .flex_wrap()
                                                            .gap_2()
                                                            .children(group_c_pills),
                                                    ),
                                            )
                                            .when_some(
                                                inline_provider_panel,
                                                |el, panel| el.child(panel),
                                            )
                                            .child(
                                                div()
                                                    .pt_1()
                                                    .flex()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .id("forge-open-harnesses-btn")
                                                            .px_3p5()
                                                            .py_1p5()
                                                            .rounded_full()
                                                            .cursor_pointer()
                                                            .bg(theme.sunk)
                                                            .border_1()
                                                            .border_color(theme.line)
                                                            .text_xs()
                                                            .text_color(theme.soft)
                                                            .hover(|s| s.text_color(theme.ink))
                                                            .on_click(cx.listener(
                                                                |this, _ev, _window, cx| {
                                                                    this.state
                                                                        .open_harnesses_settings();
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child("Harnesses in Settings"),
                                                    ),
                                            ),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .pt_1()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id("forge-create-btn")
                                        .px_5()
                                        .py_2()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(|this, _ev, window, cx| {
                                            if let ForgeBindingChoice::InlineProvider(kind) =
                                                this.state.forge_binding_choice
                                            {
                                                let key = this
                                                    .forge_api_key_input
                                                    .read(cx)
                                                    .text()
                                                    .to_string();
                                                match save_and_bind_inline_provider(
                                                    &mut this.state,
                                                    &mut this.secrets,
                                                    kind,
                                                    &key,
                                                    "",
                                                ) {
                                                    Ok(acc) => {
                                                        this.forge_api_key_input
                                                            .update(cx, |i, cx| i.clear(cx));
                                                        this.persist_secrets();
                                                        this.trigger_sync_engine_models(acc.id, cx);
                                                    }
                                                    Err(err) => {
                                                        this.state.status_banner = Some(err);
                                                        cx.notify();
                                                        return;
                                                    }
                                                }
                                            }

                                            let raw_name =
                                                this.forge_name_input.read(cx).text().to_string();
                                            let raw_role =
                                                this.forge_role_input.read(cx).text().to_string();
                                            let raw_instructions = this
                                                .forge_instructions_input
                                                .read(cx)
                                                .text()
                                                .to_string();

                                            let created = forge_coworker_with_binding(
                                                &mut this.state,
                                                &raw_name,
                                                &raw_role,
                                                &raw_instructions,
                                            );
                                            let queued_specialist =
                                                this.state.forge_specialist_request.take();
                                            this.state.forge_recommendation_override = 0;

                                            if let Some((suggested_kind, suggested_name, modality)) =
                                                queued_specialist
                                            {
                                                let org_slug = this.state.eigna_account.as_ref().map(|a| {
                                                    if !a.org_slug.trim().is_empty() {
                                                        a.org_slug.as_str()
                                                    } else {
                                                        a.org_id.as_str()
                                                    }
                                                });
                                                let queued_model =
                                                    build_queued_specialist_model_item(
                                                        &suggested_kind,
                                                        &suggested_name,
                                                        org_slug,
                                                        "warming",
                                                    );
                                                let queued_id = queued_model.id.clone();
                                                if !this
                                                    .state
                                                    .models
                                                    .iter()
                                                    .any(|m| m.id == queued_id)
                                                {
                                                    this.state.models.push(queued_model);
                                                }
                                                let eigna_acc_id = this
                                                    .state
                                                    .engine_accounts
                                                    .iter()
                                                    .find(|a| {
                                                        a.id == EIGNA_ACCOUNT_ENGINE_ID
                                                            || a.kind == EngineKind::Eigna
                                                    })
                                                    .map(|a| a.id.clone());
                                                this.state.set_coworker_engine(
                                                    &created.id,
                                                    eigna_acc_id,
                                                    Some(queued_id),
                                                );
                                                let org_id = this
                                                    .state
                                                    .eigna_account
                                                    .as_ref()
                                                    .map(|a| a.org_id.clone())
                                                    .unwrap_or_else(|| "local-workspace".into());
                                                this.trigger_specialist_model_creation(
                                                    SpecialistModelCreationRequest {
                                                        request_id: format!("req-{}", created.id),
                                                        bot_name: created.name.clone(),
                                                        suggested_kind,
                                                        suggested_name,
                                                        modality,
                                                        training_method: TRAINING_METHOD_OWN_WEIGHTS
                                                            .to_string(),
                                                        org_id,
                                                    },
                                                    cx,
                                                );
                                            }

                                            this.forge_name_input.update(cx, |i, cx| i.clear(cx));
                                            this.forge_role_input.update(cx, |i, cx| i.clear(cx));
                                            this.forge_instructions_input
                                                .update(cx, |i, cx| i.clear(cx));
                                            this.forge_avatar_prompt_input
                                                .update(cx, |i, cx| i.clear(cx));

                                            this.state.status_banner =
                                                Some(format!("Created {}.", created.name));
                                            this.start_new_conversation(
                                                Some(created.id),
                                                window,
                                                cx,
                                            );
                                            this.trigger_push_bots_sync(cx);
                                        }))
                                        .child("Create Bot"),
                                ),
                        ),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::DetectedLocalEngine;
    use crate::executor::{resolve_execution_target, ExecutionTarget};
    use crate::storage::{load_secrets_with_status, save_secrets_to_dir};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fake_detected(kind: EngineKind, id: &str, name: &str, cmd: &str) -> DetectedLocalEngine {
        DetectedLocalEngine {
            id: id.into(),
            kind,
            name: name.into(),
            command: cmd.into(),
            installed: true,
            version: Some("1.0.0".into()),
            transport: "cli".into(),
            default_endpoint: None,
            suggested_label: format!("Local {name}"),
            discovered_models: Vec::new(),
            resolved_path: Some(format!("/usr/local/bin/{cmd}")),
        }
    }

    #[test]
    fn forge_one_click_connects_and_binds_local_subscriptions_and_resolves_targets() {
        let mut state = AppState::bootstrap();
        let secrets = SecretStore::default();
        state.apply_detected_local_engines(vec![
            fake_detected(
                EngineKind::ClaudeCode,
                "claude-code",
                "Claude Code",
                "claude",
            ),
            fake_detected(EngineKind::Codex, "codex", "Codex", "codex"),
            fake_detected(
                EngineKind::Antigravity,
                "antigravity",
                "AGY (Antigravity)",
                "agy",
            ),
            fake_detected(EngineKind::Cursor, "cursor", "Cursor", "cursor-agent"),
        ]);

        for (kind, expected_cmd, bot_name) in [
            (EngineKind::ClaudeCode, "claude", "Claude Bot"),
            (EngineKind::Codex, "codex", "Codex Bot"),
            (EngineKind::Antigravity, "agy", "AGY Bot"),
            (EngineKind::Cursor, "cursor-agent", "Cursor Bot"),
        ] {
            assert_eq!(
                local_subscription_status(&state, kind),
                LocalSubscriptionStatus::DetectedLocally
            );
            let acc = select_or_connect_local_subscription(&mut state, kind);
            assert_eq!(acc.kind, kind);
            assert_eq!(
                local_subscription_status(&state, kind),
                LocalSubscriptionStatus::Connected
            );
            assert_eq!(
                state.forge_selected_engine_id.as_deref(),
                Some(acc.id.as_str())
            );

            let cw = forge_coworker_with_binding(&mut state, bot_name, "Builder", "");
            assert!(state.coworker_has_explicit_binding(&cw.id));
            let bound = state.resolved_engine_account_for(&cw.id).unwrap();
            assert_eq!(bound.kind, kind);

            let target = resolve_execution_target(
                Some(bound),
                &state.eigna_api_base,
                state.selected_model_id.as_deref(),
                &secrets,
            );
            match target {
                ExecutionTarget::LocalCli {
                    kind: resolved_kind,
                    command,
                    ..
                } => {
                    assert_eq!(resolved_kind, kind);
                    assert_eq!(command, expected_cmd);
                }
                other => panic!("expected LocalCli for {kind:?}, got {other:?}"),
            }
        }
    }

    #[test]
    fn forge_inline_openrouter_seals_api_key_in_pq_vault_and_auto_router_binds_cleanly() {
        let mut state = AppState::bootstrap();
        let mut secrets = SecretStore::default();

        // Missing API key for OpenRouter must return validation error.
        assert!(save_and_bind_inline_provider(
            &mut state,
            &mut secrets,
            EngineKind::OpenRouter,
            "   ",
            "anthropic/claude-sonnet-4"
        )
        .is_err());

        // Valid inline OpenRouter key -> saved into SecretStore + PQ vault + bound to forged Bot.
        let acc = save_and_bind_inline_provider(
            &mut state,
            &mut secrets,
            EngineKind::OpenRouter,
            "sk-or-v1-test-key-999",
            "anthropic/claude-sonnet-4",
        )
        .unwrap();
        assert_eq!(acc.kind, EngineKind::OpenRouter);
        assert_eq!(acc.model_id.as_deref(), Some("anthropic/claude-sonnet-4"));
        assert_eq!(secrets.engine_key(&acc.id), Some("sk-or-v1-test-key-999"));

        // Verify PQ vault seals the inline key with zero plaintext leakage.
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "eigna-bots-forge-pq-test-{}-{}",
            std::process::id(),
            nanos
        ));
        save_secrets_to_dir(&dir, &secrets).unwrap();
        let raw_vault = std::fs::read_to_string(crate::storage::pq_vault_file_path(&dir)).unwrap();
        assert!(!raw_vault.contains("sk-or-v1-test-key-999"));
        let (reloaded, _) = load_secrets_with_status(&dir);
        assert_eq!(reloaded.engine_key(&acc.id), Some("sk-or-v1-test-key-999"));
        let _ = std::fs::remove_dir_all(&dir);

        let cw_or = forge_coworker_with_binding(&mut state, "OpenRouter Analyst", "Research", "");
        assert_eq!(
            state.display_coworker_binding_label(&cw_or.id, false),
            "OpenRouter · anthropic/claude-sonnet-4"
        );
        let target = resolve_execution_target(
            state.resolved_engine_account_for(&cw_or.id),
            &state.eigna_api_base,
            None,
            &secrets,
        );
        assert!(matches!(
            target,
            ExecutionTarget::OpenAiCompat {
                ref endpoint,
                ref model_id,
                ..
            } if endpoint == "https://openrouter.ai/api/v1" && model_id == "anthropic/claude-sonnet-4"
        ));

        // Forging a Bot with Auto leaves no explicit account pin and displays Auto.
        select_auto_router_in_forge(&mut state);
        let cw_auto = forge_coworker_with_binding(&mut state, "Auto Pilot", "General", "");
        assert!(!state.coworker_has_explicit_binding(&cw_auto.id));
        assert_eq!(
            state.display_coworker_binding_label(&cw_auto.id, false),
            "Auto"
        );
    }

    #[test]
    fn forge_advanced_collapsed_by_default_carousel_clamps_and_custom_avatar_persists_on_created_bot(
    ) {
        let mut state = AppState::bootstrap();
        assert!(!state.forge_advanced_open);
        assert_eq!(
            forge_advanced_summary(&state),
            "Auto model · Instructions · Harnesses"
        );

        // Horizontal carousel scroll clamping works cleanly at both ends.
        assert_eq!(nudge_carousel_scroll_x(0.0, 500.0, 220.0), 0.0);
        assert_eq!(nudge_carousel_scroll_x(0.0, 500.0, -220.0), -220.0);
        assert_eq!(nudge_carousel_scroll_x(-400.0, 500.0, -220.0), -500.0);
        assert_eq!(nudge_carousel_scroll_x(-220.0, 500.0, 220.0), 0.0);

        // Generated custom avatar carries into the created Bot and clears forge draft afterwards.
        state.forge_advanced_open = true;
        state.forge_prompt_yours_open = true;
        state.forge_custom_avatar_b64 = Some("iVBORw0KGgo=".into());
        let cw = forge_coworker_with_binding(&mut state, "Fox Architect", "Design", "");
        assert_eq!(cw.custom_avatar_b64.as_deref(), Some("iVBORw0KGgo="));
        assert_eq!(state.forge_custom_avatar_b64, None);
        assert!(!state.forge_prompt_yours_open);
        assert!(!state.forge_advanced_open);
    }

    #[test]
    fn look_carousel_steps_deterministically_through_all_11_items_and_returns_to_zero() {
        // 1 ("Prompt yours") + 10 built-in outfits ("Figure".."Twin") = 11 carousel items.
        let total = outfits().len() + 1;
        assert_eq!(total, 11);
        let max_idx = look_carousel_max_index(total);
        assert_eq!(max_idx, 9);

        // Cannot step below 0.
        assert_eq!(
            step_look_carousel_index(0, total, -(LOOK_CAROUSEL_STEP as isize)),
            0
        );

        // Stepping right by 2 advances cleanly across all items until clamping at max_idx (showing final items).
        let mut idx = 0usize;
        let mut forward_path = vec![idx];
        for _ in 0..8 {
            idx = step_look_carousel_index(idx, total, LOOK_CAROUSEL_STEP as isize);
            forward_path.push(idx);
        }
        assert_eq!(forward_path, vec![0, 2, 4, 6, 8, 9, 9, 9, 9]);
        // At max_idx=9, remaining slice covers items 9 & 10 (indices up to the 11th item, "Twin").
        assert!(idx + 1 < total);
        assert_eq!(outfits().last().unwrap().name, "Twin");

        // Stepping left returns cleanly to 0 and clamps.
        let mut back_path = vec![idx];
        for _ in 0..7 {
            idx = step_look_carousel_index(idx, total, -(LOOK_CAROUSEL_STEP as isize));
            back_path.push(idx);
        }
        assert_eq!(back_path, vec![9, 7, 5, 3, 1, 0, 0, 0]);
        assert_eq!(idx, 0);
    }

    #[test]
    fn create_bot_from_model_and_bots_sync_keeps_active_thread_and_coworker_in_sync() {
        let mut state = AppState::bootstrap();
        // Simulate a previously deleted forged bot ID that would have collided with cw-forged-N.
        let next_num = state.coworkers.len() + 1;
        state.deleted_bot_ids.push(format!("cw-forged-{next_num}"));

        // Snapshot remote state before the new Bot is created (simulating an in-flight pull / 409 merge).
        let remote_before = crate::bot_sync::BotSyncSnapshot::from_state(&state);

        let test_model = build_queued_specialist_model_item(
            "finance",
            "Finance Specialist",
            Some("eigna"),
            "ready",
        );
        let model_id = test_model.id.clone();
        state.models.push(test_model);
        let (suggested_name, suggested_role) = state
            .open_forge_for_model(&model_id)
            .expect("open_forge_for_model returns prefill");

        let created = forge_coworker_with_binding(&mut state, &suggested_name, &suggested_role, "");
        assert_ne!(
            created.id,
            format!("cw-forged-{next_num}"),
            "forged bot must skip tombstoned deleted_bot_ids"
        );

        let conv_id = state.create_conversation(&created.id, None);
        assert_eq!(state.selected_coworker_id, created.id);
        assert_eq!(state.selected_conversation_id, conv_id);
        assert_eq!(state.computer.active_coworker, created.name);
        assert!(state
            .composer_placeholder_for_conversation(&conv_id)
            .contains(&created.name));

        // Even after merging an older remote snapshot that only knows about Orchestrator Bot,
        // active selection must stay pinned to the newly created Bot and its empty thread.
        let _ = crate::bot_sync::merge_synced_bots_snapshot(&mut state, &remote_before);
        assert_eq!(state.selected_coworker_id, created.id);
        assert_eq!(state.selected_conversation_id, conv_id);
        let active_conv = state
            .conversations
            .iter()
            .find(|c| c.id == state.selected_conversation_id)
            .expect("active conversation exists");
        assert_eq!(active_conv.coworker_id, created.id);
        assert_eq!(state.computer.active_coworker, created.name);
        assert!(state
            .messages_by_conversation
            .get(&conv_id)
            .is_some_and(Vec::is_empty));

        // Also verify ensure_active_conversation_matches_coworker repairs an intentional desync.
        state.selected_conversation_id = state
            .conversations
            .iter()
            .find(|c| c.coworker_id == crate::state::ORCHESTRATOR_BOT_ID)
            .expect("orchestrator conv")
            .id
            .clone();
        state.ensure_active_conversation_matches_coworker();
        assert_eq!(state.selected_coworker_id, created.id);
        let repaired = state
            .conversations
            .iter()
            .find(|c| c.id == state.selected_conversation_id)
            .expect("repaired conv");
        assert_eq!(repaired.coworker_id, created.id);
    }
}
