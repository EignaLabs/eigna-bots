use crate::avatar::derive_coworker_bot_dna;
use crate::harness_icons::{render_harness_avatar_badge, render_harness_inline_icon};
use crate::state::{
    is_immutable_orchestrator_bot, AppState, CloudVmPowerState, Route, SandboxRuntimeMode,
    SettingsTab,
};
use crate::theme::EignaBotsTheme;
use crate::views::shell::EignaBotsShell;
use gpui::{div, img, prelude::*, px, AnyElement, Context, FontWeight, ObjectFit, SharedString};

pub fn open_coworker_chat(state: &mut AppState, coworker_id: &str) -> bool {
    if !state.coworkers.iter().any(|cw| cw.id == coworker_id) {
        return false;
    }
    state.selected_coworker_id = coworker_id.to_string();
    if let Some(conv) = state
        .conversations
        .iter()
        .find(|c| c.coworker_id == coworker_id)
    {
        state.selected_conversation_id = conv.id.clone();
    } else {
        state.create_conversation(coworker_id, None);
    }
    state.route = Route::Chat;
    true
}

/// Returns the ownership badge shown for ownerless Workspace Bots.
pub fn coworker_ownership_badge(ownerless: bool) -> Option<&'static str> {
    if ownerless {
        Some("Workspace Bot · Admin managed")
    } else {
        None
    }
}

/// Returns the plugin grant policy note for ownerless Workspace Bots.
pub fn coworker_plugin_policy_note(ownerless: bool) -> Option<&'static str> {
    if ownerless {
        Some("Plugins granted by workspace admins only")
    } else {
        None
    }
}

pub fn render_coworkers(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let can_delete = state.coworkers.len() > 1;

    let rows: Vec<_> = state
        .coworkers
        .iter()
        .map(|cw| {
            let bot = derive_coworker_bot_dna(&state.company, &cw.id, cw.outfit_id.as_deref());
            let cw_id_open = cw.id.clone();
            let cw_id_inspect = cw.id.clone();
            let cw_id_del = cw.id.clone();
            let cw_id_del_prompt = cw.id.clone();
            let is_immutable = is_immutable_orchestrator_bot(cw);
            let confirming_del = state.confirm_delete_bot_id.as_deref() == Some(cw.id.as_str());
            let ownership_badge = coworker_ownership_badge(cw.ownerless);
            let plugin_policy = coworker_plugin_policy_note(cw.ownerless);
            let engine_label = shell.effective_engine_label(&cw.id);
            let engine_kind = state.resolved_engine_kind_for(&cw.id);
            let runtime_mode = cw.runtime_mode;
            let cloud_status = state.coworker_cloud_status(&cw.id);
            let placement = state.bot_device_placement(&cw.id);
            let device_dot_color = if placement.online {
                theme.ok_ink
            } else {
                theme.muted
            };
            let device_chip_bg = if placement.is_cloud_vm {
                match cloud_status {
                    CloudVmPowerState::Awake => theme.info_bg,
                    CloudVmPowerState::UpgradeRequired => theme.warn_bg,
                    _ => theme.sunk,
                }
            } else if placement.online {
                theme.ok_bg
            } else {
                theme.sunk
            };
            let device_chip_ink = if placement.is_cloud_vm {
                match cloud_status {
                    CloudVmPowerState::Awake => theme.info_ink,
                    CloudVmPowerState::UpgradeRequired => theme.warn_ink,
                    _ => theme.muted,
                }
            } else if placement.online {
                theme.ok_ink
            } else {
                theme.muted
            };
            let device_chip_label = if placement.is_cloud_vm || placement.is_current_device {
                placement.label.clone()
            } else {
                format!(
                    "{} · {}",
                    placement.label,
                    placement.transport.short_label()
                )
            };
            let cw_id_local = cw.id.clone();
            let cw_id_cloud = cw.id.clone();
            let is_local = runtime_mode == SandboxRuntimeMode::LocalFree;
            let is_cloud = runtime_mode == SandboxRuntimeMode::EignaCloud;

            div()
                .id(SharedString::from(format!("cw-row-{}", cw.id)))
                .px_4()
                .py_3p5()
                .cursor_pointer()
                .border_b_1()
                .border_color(theme.line)
                .hover(|s| s.bg(theme.sunk))
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    if open_coworker_chat(&mut this.state, &cw_id_open) {
                        this.update_composer_placeholder(cx);
                        this.persist_state();
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3p5()
                        .min_w_0()
                        .child(
                            div()
                                .id(SharedString::from(format!("cw-face-{}", cw.id)))
                                .relative()
                                .size(px(46.0))
                                .flex_shrink_0()
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    cx.stop_propagation();
                                    this.open_bot_inspector(cw_id_inspect.clone(), cx);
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
                                            img(bot.image())
                                                .size_full()
                                                .rounded_full()
                                                .object_fit(ObjectFit::Cover),
                                        ),
                                )
                                .child(render_harness_avatar_badge(
                                    engine_kind,
                                    theme,
                                    state.theme_mode,
                                    theme.surface,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .flex_wrap()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(cw.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(2.0))
                                                .rounded_full()
                                                .bg(theme.sunk)
                                                .border_1()
                                                .border_color(theme.line)
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(render_harness_inline_icon(
                                                    engine_kind,
                                                    state.theme_mode,
                                                    13.0,
                                                ))
                                                .child(engine_label.clone()),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "cw-host-device-{}",
                                                    cw.id
                                                )))
                                                .px_2()
                                                .py(px(2.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(device_chip_bg)
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(device_chip_ink)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    cx.stop_propagation();
                                                    this.state.open_settings(SettingsTab::Devices);
                                                    cx.notify();
                                                }))
                                                .child(
                                                    div()
                                                        .size(px(6.0))
                                                        .rounded_full()
                                                        .bg(device_dot_color),
                                                )
                                                .child(device_chip_label),
                                        )
                                        .when_some(ownership_badge, |el, badge| {
                                            el.child(
                                                div()
                                                    .px_2()
                                                    .py(px(2.0))
                                                    .rounded_full()
                                                    .bg(theme.warn_bg)
                                                    .text_color(theme.warn_ink)
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(badge),
                                            )
                                        }),
                                )
                                .child(
                                    div().text_size(px(12.5)).text_color(theme.soft).child(
                                        cw.responsibilities
                                            .first()
                                            .cloned()
                                            .unwrap_or_else(|| cw.role.clone()),
                                    ),
                                )
                                .child(
                                    div()
                                        .mt_1()
                                        .flex()
                                        .items_center()
                                        .flex_wrap()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "cw-rt-local-{}",
                                                    cw.id
                                                )))
                                                .px_2p5()
                                                .py(px(2.5))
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
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if is_local {
                                                    theme.accent_ink
                                                } else {
                                                    theme.soft
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        cx.stop_propagation();
                                                        this.set_coworker_runtime_mode(
                                                            &cw_id_local,
                                                            SandboxRuntimeMode::LocalFree,
                                                            cx,
                                                        );
                                                    },
                                                ))
                                                .child(
                                                    SandboxRuntimeMode::LocalFree.segmented_label(),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "cw-rt-cloud-{}",
                                                    cw.id
                                                )))
                                                .px_2p5()
                                                .py(px(2.5))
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
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if is_cloud {
                                                    theme.accent_ink
                                                } else {
                                                    theme.soft
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        cx.stop_propagation();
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
                                        ),
                                )
                                .when_some(plugin_policy, |el, note| {
                                    el.child(div().text_xs().text_color(theme.muted).child(note))
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(is_immutable, |el| {
                            el.child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme.muted)
                                    .child("Built-in · locked"),
                            )
                        })
                        .when(can_delete && !is_immutable && !confirming_del, |el| {
                            el.child(
                                div()
                                    .id(SharedString::from(format!("cw-del-{}", cw.id)))
                                    .px_2p5()
                                    .py(px(4.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.danger_bg)
                                    .text_color(theme.danger_ink)
                                    .text_xs()
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        cx.stop_propagation();
                                        this.state.confirm_delete_bot_id =
                                            Some(cw_id_del_prompt.clone());
                                        cx.notify();
                                    }))
                                    .child("Delete Bot"),
                            )
                        })
                        .when(can_delete && !is_immutable && confirming_del, |el| {
                            el.child(
                                div()
                                    .id(SharedString::from(format!("cw-del-cancel-{}", cw.id)))
                                    .px_2()
                                    .py(px(4.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.sunk)
                                    .border_1()
                                    .border_color(theme.line)
                                    .text_color(theme.ink)
                                    .text_xs()
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        cx.stop_propagation();
                                        this.state.confirm_delete_bot_id = None;
                                        cx.notify();
                                    }))
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("cw-del-confirm-{}", cw.id)))
                                    .px_2p5()
                                    .py(px(4.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.danger_ink)
                                    .text_color(theme.canvas)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        cx.stop_propagation();
                                        this.delete_bot_and_cleanup(&cw_id_del, cx);
                                    }))
                                    .child("Confirm delete"),
                            )
                        })
                        .child(div().text_size(px(16.0)).text_color(theme.muted).child("›")),
                )
        })
        .collect();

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
                .gap_5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .text_size(px(22.0))
                                .line_height(px(28.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("Bots"),
                        )
                        .child(
                            div()
                                .id("new-coworker-forge-btn")
                                .px_4()
                                .py_2()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.route = Route::Forge;
                                    cx.notify();
                                }))
                                .child("+ New Bot"),
                        ),
                )
                .when_some(state.cloud_upgrade_notice.clone(), |el, notice| {
                    el.child(
                        div()
                            .px_4()
                            .py_3()
                            .rounded_xl()
                            .bg(theme.warn_bg)
                            .border_1()
                            .border_color(theme.warn_ink)
                            .flex()
                            .items_center()
                            .justify_between()
                            .flex_wrap()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(220.0))
                                    .text_xs()
                                    .line_height(px(18.0))
                                    .text_color(theme.warn_ink)
                                    .child(notice),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("cw-open-cloud-plans")
                                            .px_3()
                                            .py_1()
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.accent)
                                            .text_color(theme.accent_ink)
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.open_cloud_subscribe_modal();
                                                cx.notify();
                                            }))
                                            .child("Subscribe"),
                                    )
                                    .child(
                                        div()
                                            .id("cw-dismiss-cloud-notice")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.surface)
                                            .border_1()
                                            .border_color(theme.line)
                                            .text_xs()
                                            .text_color(theme.soft)
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.cloud_upgrade_notice = None;
                                                cx.notify();
                                            }))
                                            .child("Dismiss"),
                                    ),
                            ),
                    )
                })
                .child(
                    div()
                        .rounded(px(16.0))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .children(rows),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;

    #[test]
    fn open_coworker_chat_selects_coworker_and_routes_to_chat() {
        let mut state = AppState::bootstrap();
        assert!(open_coworker_chat(&mut state, "cw-general"));
        assert_eq!(state.selected_coworker_id, "cw-general");
        assert_eq!(state.route, Route::Chat);
    }

    #[test]
    fn open_coworker_chat_ignores_unknown_id() {
        let mut state = AppState::bootstrap();
        let prev = state.selected_coworker_id.clone();
        assert!(!open_coworker_chat(&mut state, "cw-missing"));
        assert_eq!(state.selected_coworker_id, prev);
    }

    #[test]
    fn ownerless_coworker_displays_workspace_badge_and_admin_plugin_policy() {
        assert_eq!(
            coworker_ownership_badge(true),
            Some("Workspace Bot · Admin managed")
        );
        assert_eq!(coworker_ownership_badge(false), None);
        assert_eq!(
            coworker_plugin_policy_note(true),
            Some("Plugins granted by workspace admins only")
        );
        assert_eq!(coworker_plugin_policy_note(false), None);
    }
}
