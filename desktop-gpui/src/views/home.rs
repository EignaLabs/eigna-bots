use crate::avatar::derive_coworker_bot_dna;
use crate::engines::EngineKind;
use crate::harness_icons::render_harness_inline_icon;
use crate::state::{Route, SettingsTab};
use crate::theme::EignaBotsTheme;
use crate::views::shell::EignaBotsShell;
use gpui::{div, img, prelude::*, px, AnyElement, Context, FontWeight, ObjectFit, SharedString};

pub fn render_home(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let mode = state.theme_mode;
    let engine_label = shell.effective_engine_label(&state.selected_coworker_id);
    let active_engine_kind = state.resolved_engine_kind_for(&state.selected_coworker_id);
    let has_draft_or_file =
        !state.composer_draft.trim().is_empty() || state.attached_file.is_some();

    let home_engine_popover =
        if state.engine_picker_open {
            let mut items: Vec<AnyElement> = Vec::new();
            let auto_active = state.auto_router_enabled
                && !state.coworker_has_explicit_binding(&state.selected_coworker_id);

            items.push(
                div()
                    .id("home-picker-auto-router")
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .cursor_pointer()
                    .bg(if auto_active {
                        theme.ok_bg
                    } else {
                        theme.surface
                    })
                    .hover(|s| s.bg(theme.sunk))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        let cw_id = this.state.selected_coworker_id.clone();
                        this.state.set_coworker_engine(&cw_id, None, None);
                        this.state.engine_picker_open = false;
                        this.set_auto_router_enabled(true, cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child("Auto"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted)
                                    .child("Picks the best model"),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if auto_active {
                                theme.ok_ink
                            } else {
                                theme.muted
                            })
                            .child(if auto_active { "Active" } else { "Use" }),
                    )
                    .into_any_element(),
            );

            let eigna_only = state.eigna_only_mode;
            items.push(
                div()
                    .id("home-picker-eigna-only")
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .cursor_pointer()
                    .bg(if eigna_only {
                        theme.ok_bg
                    } else {
                        theme.surface
                    })
                    .hover(|s| s.bg(theme.sunk))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.toggle_eigna_only_mode(cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child("Private mode"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted)
                                    .child(if eigna_only {
                                        "Only your Eigna models run"
                                    } else {
                                        "External harnesses allowed"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if eigna_only {
                                theme.ok_ink
                            } else {
                                theme.muted
                            })
                            .child(if eigna_only { "ON" } else { "OFF" }),
                    )
                    .into_any_element(),
            );

            for model in &state.models {
                let model_id = model.id.clone();
                let model_name = model.name.clone();
                let cw_id = state.selected_coworker_id.clone();
                let is_active = state.selected_model_id.as_deref() == Some(model.id.as_str())
                    && state
                        .engine_binding_for(&cw_id)
                        .and_then(|b| b.model_override.as_deref())
                        == Some(model.id.as_str());
                items.push(
                    div()
                        .id(SharedString::from(format!(
                            "home-picker-model-{}",
                            model.id
                        )))
                        .px_3()
                        .py_2()
                        .rounded_lg()
                        .cursor_pointer()
                        .bg(if is_active {
                            theme.ok_bg
                        } else {
                            theme.surface
                        })
                        .hover(|s| s.bg(theme.sunk))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            let eigna_acc_id = this
                                .state
                                .engine_accounts
                                .iter()
                                .find(|a| {
                                    a.id == crate::state::EIGNA_ACCOUNT_ENGINE_ID
                                        || a.kind == crate::engines::EngineKind::Eigna
                                })
                                .map(|a| a.id.clone());
                            this.state.select_model(Some(model_id.clone()));
                            this.state.set_coworker_engine(
                                &cw_id,
                                eigna_acc_id,
                                Some(model_id.clone()),
                            );
                            this.state.engine_picker_open = false;
                            this.persist_state();
                            this.state.status_banner = Some(format!("Using {model_name}."));
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .child(render_harness_inline_icon(EngineKind::Eigna, mode, 18.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(model.name.clone()),
                                        )
                                        .child(div().text_xs().text_color(theme.muted).child(
                                            format!("{} · {}", model.tier.label(), model.status),
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if is_active { theme.ok_ink } else { theme.muted })
                                .child(if is_active { "Active" } else { "Use" }),
                        )
                        .into_any_element(),
                );
            }

            for acc in state
                .engine_accounts
                .iter()
                .filter(|a| a.id != crate::state::EIGNA_ACCOUNT_ENGINE_ID)
            {
                let cw_id = state.selected_coworker_id.clone();
                let account_bound = state
                    .engine_binding_for(&cw_id)
                    .and_then(|b| b.engine_account_id.as_deref())
                    == Some(acc.id.as_str());
                let active_override = state.coworker_selected_model_id(&cw_id);
                let discovered = acc.available_models();

                if discovered.is_empty() {
                    let acc_id = acc.id.clone();
                    let acc_label = acc.label.clone();
                    items.push(
                        div()
                            .id(SharedString::from(format!("home-picker-acc-{}", acc.id)))
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .cursor_pointer()
                            .bg(if account_bound {
                                theme.ok_bg
                            } else {
                                theme.surface
                            })
                            .hover(|s| s.bg(theme.sunk))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.state
                                    .set_coworker_engine(&cw_id, Some(acc_id.clone()), None);
                                this.state.engine_picker_open = false;
                                this.persist_state();
                                this.state.status_banner = Some(format!("Using {acc_label}."));
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(render_harness_inline_icon(acc.kind, mode, 18.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .child(acc.label.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if account_bound {
                                        theme.ok_ink
                                    } else {
                                        theme.muted
                                    })
                                    .child(if account_bound { "Active" } else { "Use" }),
                            )
                            .into_any_element(),
                    );
                    continue;
                }

                // Provider group header with official brand logo
                items.push(
                    div()
                        .pt_2()
                        .px_2()
                        .pb_0p5()
                        .border_t_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(render_harness_inline_icon(acc.kind, mode, 14.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.soft)
                                        .child(acc.label.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.muted)
                                .child(format!("{}", discovered.len())),
                        )
                        .into_any_element(),
                );

                for (midx, model_id) in discovered.into_iter().enumerate() {
                    let acc_id = acc.id.clone();
                    let acc_label = acc.label.clone();
                    let cw_id_click = cw_id.clone();
                    let click_model_id = model_id.clone();
                    let is_active = account_bound
                        && (active_override == Some(model_id.as_str())
                            || (active_override.is_none()
                                && acc.model_id.as_deref() == Some(model_id.as_str())));
                    items.push(
                        div()
                            .id(SharedString::from(format!(
                                "home-picker-acc-{}-m-{midx}",
                                acc.id
                            )))
                            .px_3()
                            .py_1p5()
                            .rounded_lg()
                            .cursor_pointer()
                            .bg(if is_active {
                                theme.ok_bg
                            } else {
                                theme.surface
                            })
                            .hover(|s| s.bg(theme.sunk))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.state.set_coworker_engine(
                                    &cw_id_click,
                                    Some(acc_id.clone()),
                                    Some(click_model_id.clone()),
                                );
                                this.state.engine_picker_open = false;
                                this.persist_state();
                                this.state.status_banner =
                                    Some(format!("Using {acc_label} · {click_model_id}."));
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(render_harness_inline_icon(acc.kind, mode, 15.0))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .child(model_id),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if is_active { theme.ok_ink } else { theme.muted })
                                    .child(if is_active { "Active" } else { "Use" }),
                            )
                            .into_any_element(),
                    );
                }
            }

            items.push(
                div()
                    .id("home-picker-open-harnesses")
                    .mt_1()
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .cursor_pointer()
                    .border_t_1()
                    .border_color(theme.line)
                    .hover(|s| s.bg(theme.sunk))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink)
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.state.open_harnesses_settings();
                        cx.notify();
                    }))
                    .child("+ Manage harnesses")
                    .into_any_element(),
            );

            Some(
                div()
                    .id("home-engine-popover-scroll")
                    .w_full()
                    .max_h(px(340.0))
                    .overflow_y_scroll()
                    .p_2p5()
                    .rounded(px(16.0))
                    .bg(theme.surface_2)
                    .border_1()
                    .border_color(theme.line_strong)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(items),
            )
        } else {
            None
        };

    let explore_cards: Vec<_> = state
        .coworkers
        .iter()
        .take(4)
        .map(|cw| {
            let bot = derive_coworker_bot_dna(&state.company, &cw.id, cw.outfit_id.as_deref());
            let cw_id_open = cw.id.clone();
            let cw_id_inspect = cw.id.clone();
            let summary = cw
                .responsibilities
                .first()
                .cloned()
                .unwrap_or_else(|| cw.role.clone());

            div()
                .id(SharedString::from(format!("explore-{}", cw.id)))
                .w(px(304.0))
                .p_3p5()
                .rounded(px(16.0))
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.hairline_subtle)
                .cursor_pointer()
                .hover(|s| s.bg(theme.surface_2).border_color(theme.line_strong))
                .flex()
                .items_center()
                .gap_3()
                .on_click(cx.listener(move |this, _ev, window, cx| {
                    this.state.selected_coworker_id = cw_id_open.clone();
                    if let Some(conv) = this
                        .state
                        .conversations
                        .iter()
                        .find(|c| c.coworker_id == cw_id_open)
                    {
                        this.state.selected_conversation_id = conv.id.clone();
                        this.state.route = Route::Chat;
                        this.update_composer_placeholder(cx);
                        let composer = this.chat_composer.clone();
                        composer.read(cx).focus(window);
                        cx.notify();
                    } else {
                        this.start_new_conversation(Some(cw_id_open.clone()), window, cx);
                    }
                }))
                .child(
                    div()
                        .id(SharedString::from(format!("explore-face-{}", cw.id)))
                        .size(px(44.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .overflow_hidden()
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            cx.stop_propagation();
                            this.state.inspected_coworker_id = Some(cw_id_inspect.clone());
                            cx.notify();
                        }))
                        .child(
                            img(bot.image())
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
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child(cw.name.clone()),
                        )
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .text_size(px(12.5))
                                .line_height(px(18.0))
                                .text_color(theme.soft)
                                .child(summary),
                        ),
                )
        })
        .collect();

    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .px_8()
        .py_6()
        .child(
            div()
                .w(px(624.0))
                .max_w_full()
                .flex()
                .flex_col()
                .gap_5()
                // Compact 1-line setup bar shown only until a model or account is connected
                .when(
                    state.show_plugins_notice
                        && state.engine_accounts.is_empty()
                        && !shell.secrets.has_eigna_auth(),
                    |el| {
                        let installed = state
                            .detected_local_engines
                            .iter()
                            .filter(|e| e.installed)
                            .count();
                        let notice_text = if installed == 1 {
                            "1 local harness found".to_string()
                        } else if installed > 1 {
                            format!("{installed} local harnesses found")
                        } else {
                            "Connect a harness to start".to_string()
                        };

                        el.child(
                            div()
                                .w_full()
                                .px_4()
                                .py_2p5()
                                .rounded(px(14.0))
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(theme.ink)
                                        .child(notice_text),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("home-notice-cta")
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
                                                .hover(|s| s.bg(theme.raised))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.open_harnesses_settings();
                                                    cx.notify();
                                                }))
                                                .child("Connect"),
                                        )
                                        .child(
                                            div()
                                                .id("dismiss-plugins-notice")
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.muted)
                                                .hover(|s| s.text_color(theme.ink))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.show_plugins_notice = false;
                                                    this.persist_state();
                                                    cx.notify();
                                                }))
                                                .child("×"),
                                        ),
                                ),
                        )
                    },
                )
                // Quiet privacy pill + crisp headline
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2p5()
                        .pt_2()
                        .child(
                            div()
                                .id("home-privacy-status-pill")
                                .px_3()
                                .py_1()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if state.eigna_only_mode {
                                    theme.ok_bg
                                } else {
                                    theme.sunk
                                })
                                .border_1()
                                .border_color(if state.eigna_only_mode {
                                    theme.ok_ink
                                } else {
                                    theme.line
                                })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if state.eigna_only_mode {
                                    theme.ok_ink
                                } else {
                                    theme.soft
                                })
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.open_settings(SettingsTab::General);
                                    cx.notify();
                                }))
                                .child(if state.eigna_only_mode {
                                    "Private · Eigna models only"
                                } else {
                                    "Hybrid · Sensitive data masked"
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(26.0))
                                .line_height(px(32.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("What are we working on?"),
                        ),
                )
                .when_some(home_engine_popover, |el, pop| el.child(pop))
                // Floating elevated Composer card with real TextInput
                .child(
                    div()
                        .w_full()
                        .p_4()
                        .rounded(px(20.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .hover(|s| s.border_color(theme.line_strong))
                        .flex()
                        .flex_col()
                        .gap_4()
                        .when_some(state.attached_file.as_ref(), |el, (fname, _)| {
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .bg(theme.sunk)
                                    .border_1()
                                    .border_color(theme.line)
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.ink)
                                            .child(format!("📎 {fname}")),
                                    )
                                    .child(
                                        div()
                                            .id("home-clear-attachment")
                                            .px_1p5()
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(theme.muted)
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.attached_file = None;
                                                cx.notify();
                                            }))
                                            .child("×"),
                                    ),
                            )
                        })
                        .child(shell.home_composer.clone())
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
                                                .id("home-attach-btn")
                                                .px_2p5()
                                                .py_1()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .text_sm()
                                                .text_color(theme.soft)
                                                .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.trigger_file_attach(cx);
                                                }))
                                                .child("+"),
                                        )
                                        .child(
                                            div()
                                                .id("home-import-shortcut")
                                                .px_2p5()
                                                .py_1()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.soft)
                                                .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.open_settings(SettingsTab::Imports);
                                                    cx.notify();
                                                }))
                                                .child("Import"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("home-engine-pill")
                                                .px_3()
                                                .py_1()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .bg(theme.sunk)
                                                .border_1()
                                                .border_color(theme.line)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .hover(|s| s.bg(theme.surface))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.engine_picker_open =
                                                        !this.state.engine_picker_open;
                                                    cx.notify();
                                                }))
                                                .child(render_harness_inline_icon(
                                                    active_engine_kind,
                                                    mode,
                                                    15.0,
                                                ))
                                                .child(format!("{engine_label} ▾")),
                                        )
                                        .child(
                                            div()
                                                .id("home-composer-send")
                                                .size(px(32.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(if has_draft_or_file {
                                                    theme.accent
                                                } else {
                                                    theme.sunk
                                                })
                                                .text_color(if has_draft_or_file {
                                                    theme.accent_ink
                                                } else {
                                                    theme.muted
                                                })
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    let draft = this
                                                        .home_composer
                                                        .read(cx)
                                                        .text()
                                                        .to_string();
                                                    this.submit_from_home(draft, cx);
                                                }))
                                                .child("↑"),
                                        ),
                                ),
                        ),
                )
                // Bots Grid
                .child(
                    div()
                        .pt_2()
                        .flex()
                        .flex_col()
                        .gap_3()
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
                                        .child("Bots"),
                                )
                                .child(
                                    div()
                                        .id("home-open-forge")
                                        .px_3()
                                        .py_1()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .hover(|s| {
                                            s.bg(theme.raised).border_color(theme.line_strong)
                                        })
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.route = Route::Forge;
                                            cx.notify();
                                        }))
                                        .child("+ New Bot"),
                                ),
                        )
                        .child(div().flex().flex_wrap().gap_3().children(explore_cards)),
                ),
        )
        .into_any_element()
}
