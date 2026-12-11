use crate::engines::{
    AuthMode, CreateEngineAccountPayload, DetectedLocalEngine, EngineAccount, EngineKind,
};
use crate::harness_icons::render_harness_logo_tile;
use crate::state::{AppState, Route};
use crate::theme::EignaBotsTheme;
use crate::views::chat::ActionIconTooltip;
use crate::views::shell::EignaBotsShell;
use gpui::{div, prelude::*, px, svg, AnyElement, Context, FontWeight, SharedString};

/// Returns the human-readable badge label for an engine account's authentication mode.
pub fn auth_mode_badge_label(auth_mode: Option<AuthMode>) -> &'static str {
    match auth_mode {
        Some(AuthMode::LocalSubscription) => "Local",
        Some(AuthMode::ApiKey) | None => "API key",
    }
}

/// Checks whether a detected local engine is already connected.
pub fn is_detected_engine_connected(state: &AppState, detected: &DetectedLocalEngine) -> bool {
    state
        .engine_accounts
        .iter()
        .any(|acc| acc.kind == detected.kind && acc.auth_mode == Some(AuthMode::LocalSubscription))
}

/// Returns the names of Bots currently bound to `account_id`.
pub fn bound_coworkers_for_account(state: &AppState, account_id: &str) -> Vec<String> {
    state
        .coworker_engine_bindings
        .iter()
        .filter(|b| b.engine_account_id.as_deref() == Some(account_id))
        .map(|b| {
            state
                .coworkers
                .iter()
                .find(|cw| cw.id == b.agent_id)
                .map(|cw| cw.name.clone())
                .unwrap_or_else(|| b.agent_id.clone())
        })
        .collect()
}

/// Connects a detected local engine using its local CLI or local HTTP server (no API key required).
pub fn connect_local_engine_account(
    state: &mut AppState,
    detected: &DetectedLocalEngine,
) -> EngineAccount {
    connect_local_engine_with_model(state, detected, detected.discovered_models.first().cloned())
}

/// Connects a detected local engine with an optional specific local model name (e.g. an Ollama model).
pub fn connect_local_engine_with_model(
    state: &mut AppState,
    detected: &DetectedLocalEngine,
    model_id: Option<String>,
) -> EngineAccount {
    let label = match model_id.as_deref().filter(|m| !m.is_empty()) {
        Some(model) if matches!(detected.kind, EngineKind::Ollama | EngineKind::LmStudio) => {
            format!("{} · {}", detected.name, model)
        }
        _ => detected.suggested_label.clone(),
    };

    let payload = CreateEngineAccountPayload {
        kind: detected.kind,
        label: label.clone(),
        auth_mode: Some(AuthMode::LocalSubscription),
        endpoint: detected.default_endpoint.clone(),
        model_id: model_id.clone(),
        secret: None,
    };

    let account = if state.health.ok {
        state
            .client
            .create_engine_account(&payload)
            .unwrap_or_else(|_| build_local_account(detected, label.clone(), model_id.clone()))
    } else {
        build_local_account(detected, label, model_id)
    };

    state.upsert_engine_account(account.clone());
    state.status_banner = Some(format!("Connected {}.", account.label));
    account
}

fn build_local_account(
    detected: &DetectedLocalEngine,
    label: String,
    model_id: Option<String>,
) -> EngineAccount {
    let suffix = model_id
        .as_deref()
        .map(|m| {
            m.chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>()
        })
        .filter(|s| !s.is_empty());
    let id = match suffix {
        Some(s) if matches!(detected.kind, EngineKind::Ollama | EngineKind::LmStudio) => {
            format!("eng-{}-{}", detected.id, s)
        }
        _ if detected.kind == EngineKind::EignaLocal => "eng-eigna-local".to_string(),
        _ => format!("eng-{}-local", detected.id),
    };
    let discovered_models = if detected.discovered_models.is_empty() && detected.kind.is_local_cli()
    {
        detected.kind.fallback_discovered_models()
    } else {
        detected.discovered_models.clone()
    };
    let effective_model = model_id
        .filter(|m| !m.trim().is_empty())
        .or_else(|| discovered_models.first().cloned());
    EngineAccount {
        id,
        kind: detected.kind,
        label,
        auth_mode: Some(AuthMode::LocalSubscription),
        endpoint: detected.default_endpoint.clone(),
        model_id: effective_model,
        discovered_models,
        has_secret: false,
        created_at: "Just now".into(),
        updated_at: "Just now".into(),
    }
}

/// Disconnects and removes an engine account, clearing any Bot bindings.
pub fn disconnect_engine_account(state: &mut AppState, account_id: &str) -> bool {
    let Some(label) = state
        .engine_accounts
        .iter()
        .find(|a| a.id == account_id)
        .map(|a| a.label.clone())
    else {
        return false;
    };

    if state.health.ok {
        let _ = state.client.delete_engine_account(account_id);
    }
    state.remove_engine_account(account_id);
    state.status_banner = Some(format!("Removed {label}."));
    true
}

/// Renders the Harnesses configuration pane embedded inside Settings.
pub fn render_harnesses_section(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let mode = state.theme_mode;
    let installed_count = state
        .detected_local_engines
        .iter()
        .filter(|e| e.installed)
        .count();

    let detected_cards: Vec<_> = state
        .detected_local_engines
        .iter()
        .map(|engine| {
            let connected = is_detected_engine_connected(state, engine);
            let engine_clone = engine.clone();
            let btn_id = SharedString::from(format!("connect-local-{}", engine.id));

            let (status_label, status_bg, status_ink) = if connected {
                ("Connected", theme.ok_bg, theme.ok_ink)
            } else if engine.installed {
                ("Ready", theme.ok_bg, theme.ok_ink)
            } else {
                ("Missing", theme.sunk, theme.muted)
            };

            let mut detail_parts = vec![engine.command.clone()];
            if let Some(v) = &engine.version {
                detail_parts.push(v.clone());
            } else if let Some(ep) = &engine.default_endpoint {
                detail_parts.push(ep.clone());
            }

            let model_chips: Vec<_> = engine
                .discovered_models
                .iter()
                .take(6)
                .enumerate()
                .map(|(midx, model_name)| {
                    let eng = engine.clone();
                    let mname = model_name.clone();
                    div()
                        .id(SharedString::from(format!(
                            "local-model-{}-{}",
                            engine.id, midx
                        )))
                        .px_2p5()
                        .py(px(3.0))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line_strong)
                        .text_xs()
                        .text_color(theme.ink)
                        .hover(|s| s.bg(theme.raised))
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            let acc = connect_local_engine_with_model(
                                &mut this.state,
                                &eng,
                                Some(mname.clone()),
                            );
                            let cw_id = this.state.selected_coworker_id.clone();
                            this.state.set_coworker_engine(
                                &cw_id,
                                Some(acc.id),
                                Some(mname.clone()),
                            );
                            this.persist_state();
                            cx.notify();
                        }))
                        .child(format!("+ {model_name}"))
                })
                .collect();

            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .p_4()
                .rounded_xl()
                .bg(theme.surface)
                .border_1()
                .border_color(theme.line)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(render_harness_logo_tile(engine.kind, theme, mode))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child(engine.name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py(px(2.0))
                                                        .rounded_full()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .bg(status_bg)
                                                        .text_color(status_ink)
                                                        .child(status_label),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_xs()
                                                .text_color(theme.soft)
                                                .child(detail_parts.join(" · ")),
                                        ),
                                ),
                        )
                        .child({
                            let cli_login_kind = engine.kind;
                            let supports_cli_oauth = engine.kind.cli_login_command().is_some();
                            let login_btn_id =
                                SharedString::from(format!("cli-login-{}", engine.id));
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .when(engine.installed && supports_cli_oauth, |el| {
                                    el.child(
                                        div()
                                            .id(login_btn_id)
                                            .px_3()
                                            .py(px(6.0))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.sunk)
                                            .border_1()
                                            .border_color(theme.line_strong)
                                            .text_color(theme.ink)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .hover(|s| s.bg(theme.raised))
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.trigger_local_cli_login(cli_login_kind, cx);
                                            }))
                                            .child("Sign in CLI"),
                                    )
                                })
                                .child(if connected {
                                    div()
                                        .px_3()
                                        .py(px(6.0))
                                        .rounded_full()
                                        .bg(theme.ok_bg)
                                        .text_color(theme.ok_ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child("Connected")
                                        .into_any_element()
                                } else if engine.installed {
                                    div()
                                        .id(btn_id)
                                        .px_3()
                                        .py(px(6.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            let acc = connect_local_engine_account(
                                                &mut this.state,
                                                &engine_clone,
                                            );
                                            if this.state.engine_accounts.len() == 1 {
                                                let cw_id = this.state.selected_coworker_id.clone();
                                                this.state.set_coworker_engine(
                                                    &cw_id,
                                                    Some(acc.id),
                                                    None,
                                                );
                                            }
                                            this.persist_state();
                                            cx.notify();
                                        }))
                                        .child("Connect")
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                        }),
                )
                .when(!model_chips.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted)
                                    .child("Local models:"),
                            )
                            .children(model_chips),
                    )
                })
        })
        .collect();

    // OpenBot / OpenClaw 1-step Provider Picker with official brand logo tiles.
    let selected_kind = state.engine_form_kind;
    let show_base_url = selected_kind.needs_base_url_input();
    let connecting_provider = state.connecting_provider;
    let provider_tiles: Vec<_> = EngineKind::CONNECT_PROVIDERS
        .into_iter()
        .enumerate()
        .map(|(idx, kind)| {
            let active = kind == selected_kind;
            let already_connected = state.engine_accounts.iter().any(|a| a.kind == kind);
            div()
                .id(SharedString::from(format!("provider-tile-{idx}")))
                .w(px(156.0))
                .px_2p5()
                .py_2()
                .rounded_xl()
                .cursor_pointer()
                .flex()
                .items_center()
                .gap_2p5()
                .bg(if active {
                    theme.surface_3
                } else {
                    theme.surface_2
                })
                .border_1()
                .border_color(if active { theme.accent } else { theme.line })
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(theme.surface_3).border_color(theme.line_strong)
                    }
                })
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.select_engine_form_kind(kind, cx);
                }))
                .child(render_harness_logo_tile(kind, theme, mode))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(theme.ink)
                                .child(if kind == EngineKind::OpenAiCompatible {
                                    "Custom"
                                } else {
                                    kind.label()
                                }),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(10.5))
                                .text_color(if already_connected {
                                    theme.ok_ink
                                } else {
                                    theme.muted
                                })
                                .child(if already_connected {
                                    "Connected"
                                } else if kind.needs_base_url_input() {
                                    "Base URL"
                                } else {
                                    "API key"
                                }),
                        ),
                )
        })
        .collect();

    let account_cards: Vec<_> = state
        .engine_accounts
        .iter()
        .map(|account| {
            let is_local = account.auth_mode == Some(AuthMode::LocalSubscription);
            let is_privatemode = account.kind == EngineKind::Privatemode;
            let can_sync_models = true;
            let is_syncing = state.syncing_engine_id.as_deref() == Some(account.id.as_str());
            let bound = bound_coworkers_for_account(state, &account.id);
            let available_models = account.available_models();
            let discovered_count = available_models.len();
            let account_id_use = account.id.clone();
            let account_id_sync = account.id.clone();
            let account_id_test = account.id.clone();
            let account_id_del = account.id.clone();
            let account_label = account.label.clone();

            let mut meta_parts = vec![account.kind.label().to_string()];
            if let Some(ep) = &account.endpoint {
                if !ep.trim().is_empty() {
                    meta_parts.push(ep.clone());
                }
            }
            if !bound.is_empty() {
                meta_parts.push(format!("Bound to: {}", bound.join(", ")));
            }

            let active_cw_id = state.selected_coworker_id.clone();
            let active_bound_matches = state
                .engine_binding_for(&active_cw_id)
                .and_then(|b| b.engine_account_id.as_deref())
                == Some(account.id.as_str());
            let active_override = state.coworker_selected_model_id(&active_cw_id);

            let discovered_chips: Vec<_> = available_models
                .iter()
                .take(10)
                .enumerate()
                .map(|(midx, model_id)| {
                    let acc_id_chip = account.id.clone();
                    let mid = model_id.clone();
                    let is_selected = active_bound_matches
                        && (active_override == Some(model_id.as_str())
                            || (active_override.is_none()
                                && account.model_id.as_deref() == Some(model_id.as_str())));
                    div()
                        .id(SharedString::from(format!(
                            "acc-model-chip-{}-{}",
                            account.id, midx
                        )))
                        .px_2p5()
                        .py(px(3.0))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(if is_selected { theme.ok_bg } else { theme.sunk })
                        .border_1()
                        .border_color(if is_selected {
                            theme.ok_ink
                        } else {
                            theme.line
                        })
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if is_selected { theme.ok_ink } else { theme.ink })
                        .hover(|s| if is_selected { s } else { s.bg(theme.raised) })
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            let cw_id = this.state.selected_coworker_id.clone();
                            this.state.set_coworker_engine(
                                &cw_id,
                                Some(acc_id_chip.clone()),
                                Some(mid.clone()),
                            );
                            this.persist_state();
                            this.state.status_banner = Some(format!("Using {mid}."));
                            cx.notify();
                        }))
                        .child(model_id.clone())
                })
                .collect();

            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .p_4()
                .rounded_xl()
                .bg(theme.surface)
                .border_1()
                .border_color(theme.line)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(render_harness_logo_tile(account.kind, theme, mode))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child(account.label.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py(px(2.0))
                                                        .rounded_full()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .bg(if is_local {
                                                            theme.ok_bg
                                                        } else {
                                                            theme.sunk
                                                        })
                                                        .text_color(if is_local {
                                                            theme.ok_ink
                                                        } else {
                                                            theme.soft
                                                        })
                                                        .child(auth_mode_badge_label(
                                                            account.auth_mode,
                                                        )),
                                                )
                                                .when(discovered_count > 0, |el| {
                                                    el.child(
                                                        div()
                                                            .px_2()
                                                            .py(px(2.0))
                                                            .rounded_full()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .bg(theme.info_bg)
                                                            .text_color(theme.info_ink)
                                                            .child(if discovered_count == 1 {
                                                                "1 model".to_string()
                                                            } else {
                                                                format!("{discovered_count} models")
                                                            }),
                                                    )
                                                })
                                                .when(is_privatemode, |el| {
                                                    el.child(
                                                        div()
                                                            .px_2()
                                                            .py(px(2.0))
                                                            .rounded_full()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .bg(theme.warn_bg)
                                                            .text_color(theme.warn_ink)
                                                            .child("Confidential AI"),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_xs()
                                                .text_color(theme.soft)
                                                .child(meta_parts.join(" · ")),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1p5()
                                .when(can_sync_models, |el| {
                                    let tip_theme = *theme;
                                    let tip_label = if is_syncing {
                                        "Syncing…"
                                    } else {
                                        "Sync models"
                                    };
                                    el.child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "sync-engine-{}",
                                                account.id
                                            )))
                                            .w(px(30.0))
                                            .h(px(30.0))
                                            .rounded_full()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .bg(if is_syncing {
                                                theme.surface_2
                                            } else {
                                                theme.sunk
                                            })
                                            .border_1()
                                            .border_color(theme.line_strong)
                                            .hover(|s| s.bg(theme.raised))
                                            .when(is_syncing, |btn| btn.opacity(0.55))
                                            .tooltip(move |_window, cx| {
                                                cx.new(|_| ActionIconTooltip {
                                                    label: SharedString::from(tip_label),
                                                    theme: tip_theme,
                                                })
                                                .into()
                                            })
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.trigger_sync_engine_models(
                                                    account_id_sync.clone(),
                                                    cx,
                                                );
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/refresh-cw.svg")
                                                    .size(px(15.0))
                                                    .text_color(if is_syncing {
                                                        theme.muted
                                                    } else {
                                                        theme.ink
                                                    }),
                                            ),
                                    )
                                })
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "use-engine-{}",
                                            account.id
                                        )))
                                        .px_3()
                                        .py(px(6.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            let cw_id = this.state.selected_coworker_id.clone();
                                            this.state.set_coworker_engine(
                                                &cw_id,
                                                Some(account_id_use.clone()),
                                                None,
                                            );
                                            this.persist_state();
                                            this.state.status_banner =
                                                Some(format!("Using {account_label}."));
                                            this.state.route = Route::Chat;
                                            cx.notify();
                                        }))
                                        .child("Use"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "test-engine-{}",
                                            account.id
                                        )))
                                        .px_3()
                                        .py(px(6.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .text_color(theme.ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.trigger_test_engine(account_id_test.clone(), cx);
                                        }))
                                        .child("Test"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "disconnect-engine-{}",
                                            account.id
                                        )))
                                        .px_3()
                                        .py(px(6.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.danger_bg)
                                        .text_color(theme.danger_ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            disconnect_engine_account(
                                                &mut this.state,
                                                &account_id_del,
                                            );
                                            this.secrets.remove_engine_key(&account_id_del);
                                            this.persist_state();
                                            this.persist_secrets();
                                            cx.notify();
                                        }))
                                        .child("Remove"),
                                ),
                        ),
                )
                .when(!discovered_chips.is_empty(), |el| {
                    let overflow = discovered_count.saturating_sub(10);
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_1p5()
                            .children(discovered_chips)
                            .when(overflow > 0, |row| {
                                row.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(theme.muted)
                                        .child(format!("+{overflow} more in model picker")),
                                )
                            }),
                    )
                })
        })
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_5()
        // Connected harnesses (shown at top once connected)
        .when(!account_cards.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.soft)
                                    .child("Connected harnesses"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted)
                                    .child(format!("{}", state.engine_accounts.len())),
                            ),
                    )
                    .child(div().flex().flex_col().gap_2().children(account_cards)),
            )
        })
        // Local harnesses (Claude Code, Codex, AGY, Cursor, OpenCode, Ollama, LM Studio)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2p5()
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
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.soft)
                                        .child("Local harnesses"),
                                )
                                .child(div().text_xs().text_color(theme.muted).child(
                                    if state.scanning_engines {
                                        "Scanning…".into()
                                    } else {
                                        format!("{installed_count} ready")
                                    },
                                )),
                        )
                        .child(
                            div()
                                .id("engines-rescan-btn")
                                .flex_shrink_0()
                                .px_3p5()
                                .py(px(5.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.line_strong)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .hover(|s| s.bg(theme.sunk))
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.trigger_local_engine_scan(cx);
                                }))
                                .child(if state.scanning_engines {
                                    "Scanning…"
                                } else {
                                    "Rescan"
                                }),
                        ),
                )
                .child(div().flex().flex_col().gap_2().children(detected_cards)),
        )
        // OpenBot / OpenClaw 1-step Connect provider flow (logo tiles, zero manual model/name fields)
        .child(
            div()
                .p_5()
                .rounded(px(16.0))
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.line)
                .flex()
                .flex_col()
                .gap_3p5()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("Connect provider"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.soft)
                                .child("Pick a provider and paste your API key. Models are discovered automatically."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .children(provider_tiles),
                )
                .child(
                    div()
                        .p_3p5()
                        .rounded_xl()
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .flex()
                        .flex_col()
                        .gap_3()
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
                                        .child(render_harness_logo_tile(selected_kind, theme, mode))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(1.0))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child(selected_kind.label()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.muted)
                                                        .child(if show_base_url {
                                                            "Local or custom OpenAI-compatible server"
                                                        } else {
                                                            "Sealed locally in your encrypted vault"
                                                        }),
                                                ),
                                        ),
                                ),
                        )
                        .when(show_base_url, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(div().text_xs().text_color(theme.soft).child("Base URL"))
                                    .child(shell.engine_endpoint_input.clone()),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_end()
                                .gap_2p5()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(div().text_xs().text_color(theme.soft).child(
                                            if selected_kind.requires_api_key() {
                                                "Paste API key"
                                            } else {
                                                "API key (optional)"
                                            },
                                        ))
                                        .child(shell.engine_key_input.clone()),
                                )
                                .child(
                                    div()
                                        .id("connect-provider-btn")
                                        .flex_shrink_0()
                                        .px_4()
                                        .py_2()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.trigger_connect_provider(cx);
                                        }))
                                        .child(if connecting_provider {
                                            "Connecting…"
                                        } else {
                                            "Connect"
                                        }),
                                ),
                        ),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;

    #[test]
    fn connects_local_subscription_without_api_key_and_disconnects_cleanly() {
        let mut state = AppState::bootstrap();
        let codex = DetectedLocalEngine {
            id: "codex".into(),
            kind: EngineKind::Codex,
            name: "Codex".into(),
            command: "codex".into(),
            installed: true,
            version: Some("0.18.0".into()),
            transport: "cli".into(),
            default_endpoint: None,
            suggested_label: "Local Codex".into(),
            discovered_models: Vec::new(),
            resolved_path: Some("/usr/local/bin/codex".into()),
        };
        assert!(!is_detected_engine_connected(&state, &codex));

        let created = connect_local_engine_account(&mut state, &codex);
        assert_eq!(created.auth_mode, Some(AuthMode::LocalSubscription));
        assert!(!created.has_secret);
        assert!(is_detected_engine_connected(&state, &codex));
        assert_eq!(auth_mode_badge_label(created.auth_mode), "Local");
        assert_eq!(auth_mode_badge_label(Some(AuthMode::ApiKey)), "API key");

        state.set_coworker_engine("cw-general", Some(created.id.clone()), None);
        assert_eq!(
            bound_coworkers_for_account(&state, &created.id),
            vec![crate::state::ORCHESTRATOR_BOT_NAME.to_string()]
        );

        assert!(disconnect_engine_account(&mut state, &created.id));
        assert!(!is_detected_engine_connected(&state, &codex));
        assert!(bound_coworkers_for_account(&state, &created.id).is_empty());
        assert!(!disconnect_engine_account(&mut state, "eng-missing"));
    }
}
