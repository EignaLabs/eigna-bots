use crate::avatar::image_for_coworker;
use crate::state::{AppState, CloudVmPowerState, SandboxRuntimeMode};
use crate::theme::EignaBotsTheme;
use crate::views::shell::EignaBotsShell;
use crate::vm_runtime::{VmPowerState, SHARED_VM_CONTAINER_NAME, SHARED_VM_URI};
use gpui::{div, img, prelude::*, px, AnyElement, Context, FontWeight, ObjectFit, Rgba};

pub fn computer_status_label(status: &str) -> &'static str {
    match status {
        "awake" | "running" => "Running",
        "starting" => "Starting",
        _ => "Stopped",
    }
}

fn vm_power_colors(state: VmPowerState, theme: &EignaBotsTheme) -> (Rgba, Rgba) {
    match state {
        VmPowerState::Running => (theme.ok_bg, theme.ok_ink),
        VmPowerState::Stopped | VmPowerState::Absent => (theme.warn_bg, theme.warn_ink),
        VmPowerState::Unavailable => (theme.sunk, theme.muted),
    }
}

pub fn toggle_computer_power(state: &mut AppState) -> &'static str {
    let next = if state.computer.status == "awake" {
        "asleep"
    } else {
        "awake"
    };
    state.computer.status = next.to_string();

    if next == "awake" {
        state.computer.uptime_label = "Shared Linux VM active".to_string();
        state
            .computer
            .recent_events
            .insert(0, "Shared VM woken up".to_string());
        state.status_banner = Some("Shared VM is running.".to_string());
    } else {
        state.computer.uptime_label = "Shared Linux VM stopped".to_string();
        state
            .computer
            .recent_events
            .insert(0, "Shared VM put to sleep".to_string());
        state.status_banner = Some("Shared VM stopped.".to_string());
    }
    next
}

pub fn render_computer(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let vm = &state.shared_vm_status;
    let is_running = vm.power_state == VmPowerState::Running;
    let busy = state.shared_vm_busy;
    let (pill_bg, pill_ink) = vm_power_colors(vm.power_state, theme);

    let backend_label = match &vm.remote_host {
        Some(host) => format!("Remote SSH ({host})"),
        None => vm.backend.label().to_string(),
    };

    let spec_tile = |label: &'static str, value: String| {
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_2()
            .rounded_lg()
            .bg(theme.sunk)
            .border_1()
            .border_color(theme.line)
            .child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(theme.muted)
                    .child(label),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink)
                    .child(value),
            )
    };

    let coworker_rows: Vec<_> = state
        .top_level_coworkers()
        .into_iter()
        .map(|cw| {
            let bot_img = image_for_coworker(&state.company, cw);
            let sub_count = state.sub_bots_for(&cw.id).len();
            let role_line = if sub_count > 0 {
                format!(
                    "{} · {} sub-{} sharing VM",
                    cw.role,
                    sub_count,
                    if sub_count == 1 { "bot" } else { "bots" }
                )
            } else {
                cw.role.clone()
            };
            let ws_path = state
                .coworker_workspace_path(&cw.id)
                .unwrap_or_else(|_| format!("/workspace/{}", cw.id));
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.line)
                .child(
                    div()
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
                                    img(bot_img)
                                        .size_full()
                                        .rounded_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(cw.name.clone()),
                                )
                                .child(div().text_xs().text_color(theme.muted).child(role_line)),
                        ),
                )
                .child(
                    div()
                        .px_2p5()
                        .py(px(2.0))
                        .rounded_md()
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.soft)
                        .child(ws_path),
                )
        })
        .collect();

    let cloud_vm_rows: Vec<_> = state
        .top_level_coworkers()
        .into_iter()
        .filter(|cw| cw.runtime_mode == SandboxRuntimeMode::EignaCloud)
        .map(|cw| {
            let bot_img = image_for_coworker(&state.company, cw);
            let awake = state.coworker_cloud_status(&cw.id) == CloudVmPowerState::Awake;
            let region = state
                .cloud_vm_records
                .get(&cw.id)
                .map(|r| r.public_region_badge())
                .unwrap_or("EU");
            let id_wake = cw.id.clone();
            let id_pause = cw.id.clone();
            let id_test = cw.id.clone();
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.line)
                .child(
                    div()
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
                                    img(bot_img)
                                        .size_full()
                                        .rounded_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(cw.name.clone()),
                                )
                                .child(div().text_xs().text_color(theme.muted).child(if awake {
                                    format!("Isolated microVM · {region} · Awake")
                                } else {
                                    "Isolated microVM · Asleep ($0/sec)".to_string()
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(if awake {
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "comp-cloud-pause-{}",
                                    cw.id
                                )))
                                .px_2p5()
                                .py(px(3.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.line_strong)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.trigger_pause_cloud_vm(id_pause.clone(), cx);
                                }))
                                .child("Pause")
                        } else {
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "comp-cloud-wake-{}",
                                    cw.id
                                )))
                                .px_2p5()
                                .py(px(3.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.accent_ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.trigger_wake_cloud_vm(id_wake.clone(), cx);
                                }))
                                .child("Wake now")
                        })
                        .child(
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "comp-cloud-test-{}",
                                    cw.id
                                )))
                                .px_2p5()
                                .py(px(3.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.line)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.trigger_exec_cloud_vm_test(id_test.clone(), cx);
                                }))
                                .child("Test VM"),
                        ),
                )
        })
        .collect();

    let timeline_rows: Vec<_> = state
        .computer
        .recent_events
        .iter()
        .take(8)
        .enumerate()
        .map(|(idx, event)| {
            div()
                .flex()
                .items_start()
                .gap_3()
                .py_2()
                .border_t_1()
                .border_color(if idx == 0 { theme.surface } else { theme.line })
                .child(
                    div()
                        .mt(px(6.0))
                        .size(px(6.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(if idx == 0 && is_running {
                            theme.ok_ink
                        } else {
                            theme.muted
                        }),
                )
                .child(div().text_xs().text_color(theme.soft).child(event.clone()))
        })
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_4()
        // Header
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .flex_wrap()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_size(px(16.0))
                                .line_height(px(22.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("Shared VM"),
                        )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(theme.soft)
                                        .child("One warm Linux container shared across all Bots with isolated folders."),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .px_2p5()
                                        .py_1()
                                        .rounded_full()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.soft)
                                        .child(SHARED_VM_URI),
                                )
                                .child(
                                    div()
                                        .px_3()
                                        .py_1()
                                        .rounded_full()
                                        .bg(pill_bg)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(pill_ink)
                                        .child(if busy {
                                            "Working..."
                                        } else {
                                            vm.power_state.label()
                                        }),
                                ),
                        ),
                )
                .when(!state.cloud_quota.plan.allows_cloud(), |el| {
                    el.child(
                        div()
                            .p_4()
                            .rounded_xl()
                            .bg(theme.surface_2)
                            .border_1()
                            .border_color(theme.line)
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
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child("Eigna Cloud · Isolated VM"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .line_height(px(17.0))
                                            .text_color(theme.soft)
                                            .child("Run isolated Firecracker microVMs for always-on Bots while your computer sleeps. Local Bots stay free."),
                                    ),
                            )
                            .child(
                                div()
                                    .id("shared-vm-cloud-subscribe")
                                    .px_3p5()
                                    .py(px(6.0))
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
                            ),
                    )
                })
                .when(!cloud_vm_rows.is_empty(), |el| {
                    let count = cloud_vm_rows.len();
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2p5()
                            .p_5()
                            .rounded_xl()
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.line_strong)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child("Eigna Cloud · Isolated MicroVMs"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted)
                                            .child(format!(
                                                "{count} {}",
                                                if count == 1 { "VM" } else { "VMs" }
                                            )),
                                    ),
                            )
                            .child(div().flex().flex_col().gap_1p5().children(cloud_vm_rows)),
                    )
                })
                // Primary Shared VM lifecycle card
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .p_5()
                        .rounded_xl()
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line_strong)
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .gap_2()
                                        .child(spec_tile("Backend", backend_label))
                                        .child(spec_tile(
                                            "Container",
                                            SHARED_VM_CONTAINER_NAME.to_string(),
                                        )),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .gap_2()
                                        .child(spec_tile(
                                            "Container ID",
                                            vm.container_id
                                                .clone()
                                                .unwrap_or_else(|| "Not created".into()),
                                        ))
                                        .child(spec_tile(
                                            "Uptime",
                                            vm.uptime.clone().unwrap_or_else(|| "Standby".into()),
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.soft)
                                .child(vm.detail.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .id("vm-wake-btn")
                                        .px_4()
                                        .py_2()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(if is_running {
                                            theme.ok_bg
                                        } else {
                                            theme.accent
                                        })
                                        .border_1()
                                        .border_color(if is_running {
                                            theme.ok_ink
                                        } else {
                                            theme.accent
                                        })
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if is_running {
                                            theme.ok_ink
                                        } else {
                                            theme.accent_ink
                                        })
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.trigger_wake_shared_vm(cx);
                                        }))
                                        .child(if is_running { "Reuse / Sync" } else { "Wake" }),
                                )
                                .child(
                                    div()
                                        .id("vm-sleep-btn")
                                        .px_3p5()
                                        .py_2()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.trigger_sleep_shared_vm(cx);
                                        }))
                                        .child("Sleep"),
                                )
                                .child(
                                    div()
                                        .id("vm-run-check-btn")
                                        .px_3p5()
                                        .py_2()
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
                                            this.trigger_shared_vm_check(cx);
                                        }))
                                        .child("Run check"),
                                )
                                .child(
                                    div()
                                        .id("vm-reset-btn")
                                        .px_3p5()
                                        .py_2()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.danger_bg)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.danger_ink)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.trigger_reset_shared_vm(cx);
                                        }))
                                        .child("Reset"),
                                )
                                .child(
                                    div()
                                        .id("vm-refresh-btn")
                                        .px_3()
                                        .py_2()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line)
                                        .text_xs()
                                        .text_color(theme.soft)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.trigger_inspect_shared_vm(cx);
                                        }))
                                        .child("Refresh"),
                                ),
                        )
                        .when_some(vm.last_check_output.as_ref(), |el, output| {
                            el.child(
                                div()
                                    .p_3()
                                    .rounded_lg()
                                    .bg(theme.sunk)
                                    .border_1()
                                    .border_color(theme.line)
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.muted)
                                            .child("Check output (uname -a && ls -la /workspace)"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .line_height(px(17.0))
                                            .text_color(theme.ink)
                                            .child(output.clone()),
                                    ),
                            )
                        }),
                )
                // Optional remote SSH Docker host
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_5()
                        .rounded_xl()
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child("Remote SSH host (optional)"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.soft)
                                        .child("Leave blank to use local Docker or Podman, or point to an owned Linux workstation over SSH."),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().child(shell.vm_ssh_host_input.clone()))
                                .child(
                                    div()
                                        .id("vm-save-ssh-host")
                                        .px_3p5()
                                        .py(px(7.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.save_shared_vm_host(cx);
                                        }))
                                        .child("Save host"),
                                )
                                .when(state.shared_vm_config.remote_ssh_host.is_some(), |el| {
                                    el.child(
                                        div()
                                            .id("vm-use-local-btn")
                                            .px_3()
                                            .py(px(7.0))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.sunk)
                                            .border_1()
                                            .border_color(theme.line_strong)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.clear_shared_vm_host(cx);
                                            }))
                                            .child("Use local"),
                                    )
                                }),
                        ),
                )
                // Bots sharing this VM
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .p_5()
                        .rounded_xl()
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child("Bots sharing this VM"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .child(format!("{} workspaces", coworker_rows.len())),
                                ),
                        )
                        .child(div().flex().flex_col().gap_1p5().children(coworker_rows)),
                )
                // Activity log
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_5()
                        .rounded_xl()
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line)
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("Activity"),
                        )
                        .child(div().flex().flex_col().children(timeline_rows)),
                )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_computer_power_switches_between_awake_and_asleep() {
        let mut state = AppState::bootstrap();
        assert_eq!(state.computer.status, "awake");
        assert_eq!(computer_status_label(&state.computer.status), "Running");
        let initial_events = state.computer.recent_events.len();

        let after_sleep = toggle_computer_power(&mut state);
        assert_eq!(after_sleep, "asleep");
        assert_eq!(state.computer.status, "asleep");
        assert_eq!(computer_status_label(&state.computer.status), "Stopped");
        assert_eq!(state.computer.recent_events.len(), initial_events + 1);
        assert!(state.computer.recent_events[0].contains("sleep"));

        let after_wake = toggle_computer_power(&mut state);
        assert_eq!(after_wake, "awake");
        assert_eq!(state.computer.status, "awake");
        assert_eq!(computer_status_label(&state.computer.status), "Running");
        assert_eq!(state.computer.recent_events.len(), initial_events + 2);
        assert!(state.computer.recent_events[0].contains("woken"));
    }
}
