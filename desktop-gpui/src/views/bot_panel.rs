use crate::api::{BotGroup, CoWorker, GeneratedMediaKind, HandoffStatus};
use crate::avatar::{derive_coworker_bot_dna, image_for_coworker};
use crate::cloud_vms::{
    format_vm_file_size, join_vm_path, map_gpui_key_to_vm_input, parent_vm_path,
    sanitize_cloud_vm_output, scale_screen_pointer_contain, CloudVmInputPayload,
};
use crate::engines::VideoAspectPreset;
use crate::permissions::open_target;
use crate::routines::RoutineReading;
use crate::state::{
    active_cloud_plan_badge_label, coworker_uses_cybersecurity_model,
    is_immutable_orchestrator_bot, AppState, BotPanelTab, CloudVmPowerState, SandboxRuntimeMode,
    ORCHESTRATOR_BOT_ID, ORCHESTRATOR_BOT_NAME,
};
use crate::storage::{bot_workspace_dir, MAX_USER_VAULT_SECRETS};
use crate::theme::{ui_mono_font_family, EignaBotsTheme};
use crate::turns::{extract_sent_files, server_carries_turn};
use crate::views::approvals::apply_approval_decision;
use crate::views::chat;
use crate::views::plan_badge::{render_plan_badge, PlanBadgeSize};
use crate::views::routines::{
    apply_cadence_preset, create_routine_for_target, delete_routine_by_id,
    read_routine_sentence_offline, RoutineTargetScope, PANEL_ROUTINE_CADENCE_PRESETS,
};
use crate::views::shell::EignaBotsShell;
use crate::vm_runtime::VmPowerState;
use gpui::{
    canvas, div, img, prelude::*, px, relative, rgb, rgba, svg, AnyElement, Context, FontWeight,
    KeyDownEvent, MouseButton, MouseDownEvent, ObjectFit, Rgba, ScrollDelta, ScrollWheelEvent,
    SharedString,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivityStepState {
    Running,
    Waiting,
    Recorded,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelActivityStep {
    pub state: ActivityStepState,
    pub title: String,
    pub detail: String,
    pub time: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelWorkspaceFile {
    pub name: String,
    pub note: String,
    pub target: Option<String>,
}

/// Derives the real-time Activity timeline (`Planned -> Running -> Recorded`) for the active
/// conversation from running turns, pending approvals, Bot/sub-agent handoffs, routing receipts,
/// and computer lifecycle events.
pub fn build_activity_timeline(state: &AppState, conv_id: &str) -> Vec<PanelActivityStep> {
    let mut steps = Vec::new();
    let is_carrying_turn = state.thinking || server_carries_turn(&state.carried_work);
    if is_carrying_turn {
        let label = state
            .carried_work
            .iter()
            .find(|w| w.kind == "turn")
            .and_then(|w| w.label.clone())
            .unwrap_or_else(|| "Running active turn".into());
        steps.push(PanelActivityStep {
            state: ActivityStepState::Running,
            title: label,
            detail: "Running now".into(),
            time: "now".into(),
        });
    }

    for approval in state.pending_approvals_for_conversation(conv_id) {
        steps.push(PanelActivityStep {
            state: ActivityStepState::Waiting,
            title: approval.title.clone(),
            detail: "Waiting for your approval".into(),
            time: "now".into(),
        });
    }

    for msg in state.messages_for(conv_id).iter().rev() {
        for handoff in msg.handoffs.iter().rev() {
            let step_state = match handoff.status {
                HandoffStatus::Running => ActivityStepState::Running,
                HandoffStatus::Completed => ActivityStepState::Recorded,
                HandoffStatus::Refused => ActivityStepState::Blocked,
            };
            let detail = match handoff.status {
                HandoffStatus::Running => format!("Running · {}", handoff.summary),
                HandoffStatus::Completed => format!("Recorded · {}", handoff.summary),
                HandoffStatus::Refused => format!("Blocked · {}", handoff.summary),
            };
            steps.push(PanelActivityStep {
                state: step_state,
                title: format!("{} -> {}", handoff.from_bot_name, handoff.to_name),
                detail,
                time: msg.timestamp.clone(),
            });
        }
        if msg.role == "assistant" {
            if let Some(receipt) = msg.routing_receipt.as_deref() {
                if let Some(compact) = chat::compact_receipt_label(receipt) {
                    steps.push(PanelActivityStep {
                        state: ActivityStepState::Recorded,
                        title: compact,
                        detail: "Recorded · Turn completed".into(),
                        time: msg.timestamp.clone(),
                    });
                }
            }
        }
        if steps.len() >= 8 {
            break;
        }
    }

    if steps.len() < 4 {
        for ev in state.computer.recent_events.iter().take(4 - steps.len()) {
            steps.push(PanelActivityStep {
                state: ActivityStepState::Recorded,
                title: ev.clone(),
                detail: "Recorded · Computer".into(),
                time: "session".into(),
            });
        }
    }

    steps.truncate(8);
    steps
}

/// Extracts workspace/attached/generated files referenced in `conv_id` or saved in `workspace_dir`.
pub fn extract_panel_files_with_workspace_dir(
    state: &AppState,
    conv_id: &str,
    workspace_dir: Option<&std::path::Path>,
) -> Vec<PanelWorkspaceFile> {
    let mut files = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Some((fname, snippet)) = &state.attached_file {
        if seen.insert(fname.to_ascii_lowercase()) {
            let target = state
                .attached_file_meta
                .as_ref()
                .and_then(|m| m.path.clone());
            files.push(PanelWorkspaceFile {
                name: fname.clone(),
                note: format!("Attached to draft · {} bytes", snippet.len()),
                target,
            });
        }
    }

    for msg in state.messages_for(conv_id).iter().rev() {
        if let Some(asset) = &msg.generated_media {
            let fname = std::path::Path::new(&asset.path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&asset.path)
                .to_string();
            if seen.insert(fname.to_ascii_lowercase()) {
                let note = match asset.kind {
                    GeneratedMediaKind::Video => {
                        let aspect = VideoAspectPreset::badge_for_size(&asset.size);
                        match asset.seconds {
                            Some(secs) => format!("Video · {aspect} · {secs}s · {}", msg.timestamp),
                            None => format!("Video · {aspect} · {}", msg.timestamp),
                        }
                    }
                    GeneratedMediaKind::Image => {
                        format!("Image · {} · {}", asset.size, msg.timestamp)
                    }
                };
                files.push(PanelWorkspaceFile {
                    name: fname,
                    note,
                    target: Some(asset.path.clone()),
                });
            }
        }
        for img_path in &msg.attached_image_paths {
            let fname = std::path::Path::new(img_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(img_path)
                .to_string();
            if seen.insert(fname.to_ascii_lowercase()) {
                files.push(PanelWorkspaceFile {
                    name: fname,
                    note: format!("Attached image · {}", msg.timestamp),
                    target: Some(img_path.clone()),
                });
            }
        }
        for sent in extract_sent_files(&msg.content) {
            if seen.insert(sent.name.to_ascii_lowercase()) {
                files.push(PanelWorkspaceFile {
                    name: sent.name,
                    note: format!("Shared in chat · {}", msg.timestamp),
                    target: Some(sent.url),
                });
            }
        }
        for line in msg.content.lines() {
            if let Some(start) = line.find("[Attached file:") {
                let after = &line[start + "[Attached file:".len()..];
                if let Some(end) = after.find(']') {
                    let clean = after[..end].trim();
                    if !clean.is_empty() && seen.insert(clean.to_ascii_lowercase()) {
                        files.push(PanelWorkspaceFile {
                            name: clean.to_string(),
                            note: format!("Attached in thread · {}", msg.timestamp),
                            target: None,
                        });
                    }
                }
            }
        }
    }

    if let Some(dir) = workspace_dir {
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut disk_files: Vec<(std::time::SystemTime, String, String, u64)> = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if fname.starts_with('.') || fname.ends_with("-poster.jpg") {
                    continue;
                }
                let meta = entry.metadata().ok();
                let mtime = meta
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .unwrap_or(std::time::UNIX_EPOCH);
                let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                disk_files.push((
                    mtime,
                    fname.to_string(),
                    path.to_string_lossy().to_string(),
                    len,
                ));
            }
            disk_files.sort_by_key(|a| std::cmp::Reverse(a.0));
            for (_, fname, full_path, len) in disk_files.into_iter().take(40) {
                if seen.insert(fname.to_ascii_lowercase()) {
                    let size_note = if len >= 1_048_576 {
                        format!("{:.1} MB", len as f64 / 1_048_576.0)
                    } else if len >= 1024 {
                        format!("{} KB", len / 1024)
                    } else {
                        format!("{len} B")
                    };
                    files.push(PanelWorkspaceFile {
                        name: fname,
                        note: format!("Workspace file · {size_note}"),
                        target: Some(full_path),
                    });
                }
            }
        }
    }

    files
}

/// Extracts workspace/attached files referenced in the active conversation or staged in the composer.
pub fn extract_panel_files(state: &AppState, conv_id: &str) -> Vec<PanelWorkspaceFile> {
    extract_panel_files_with_workspace_dir(state, conv_id, None)
}

/// Builds live monospace terminal lines from VM output, active turns, and conversation tool/handoff activity.
pub fn build_terminal_lines(
    state: &AppState,
    cw_id: &str,
    conv_id: &str,
    host_label: &str,
) -> Vec<(bool, String)> {
    let owner_id = state.vm_owner_bot_id(cw_id);
    let is_cloud = state.coworker_runtime_mode(&owner_id) == SandboxRuntimeMode::EignaCloud;
    let ws = if is_cloud {
        "/workspace".to_string()
    } else {
        state
            .coworker_workspace_path(&owner_id)
            .unwrap_or_else(|_| format!("/workspace/{owner_id}"))
    };
    let mut lines: Vec<(bool, String)> = Vec::new();
    if is_cloud {
        let region = state
            .cloud_vm_records
            .get(&owner_id)
            .map(|r| r.public_region_badge())
            .unwrap_or("EU");
        lines.push((true, format!("eigna-cloud ({region}):{ws} $")));
        if let Some(cloud_out) = state
            .cloud_vm_last_output_by_bot
            .get(&owner_id)
            .map(String::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            lines.push((
                true,
                "$ uname -a && id && hostname && ls -la /workspace 2>/dev/null || pwd".into(),
            ));
            for line in cloud_out.lines().take(24) {
                lines.push((false, line.to_string()));
            }
        }
    } else {
        lines.push((true, format!("{host_label}:{ws} $")));
        if let Some(check_out) = state
            .shared_vm_status
            .last_check_output
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            lines.push((true, "$ uname -a && ls -la /workspace".into()));
            for line in check_out.lines().take(12) {
                lines.push((false, line.to_string()));
            }
        }
    }

    let messages = state.messages_for(conv_id);
    for msg in messages.iter().rev().take(6).rev() {
        for handoff in &msg.handoffs {
            lines.push((
                true,
                format!(
                    "[handoff] {} -> {} ({:?})",
                    handoff.from_bot_name, handoff.to_name, handoff.status
                ),
            ));
            lines.push((false, handoff.summary.clone()));
        }
        if msg.role == "assistant" {
            // Pull compact fenced shell/code excerpts when present.
            let mut in_fence = false;
            let mut captured = 0usize;
            for line in msg.content.lines() {
                let t = line.trim();
                if t.starts_with("```") {
                    in_fence = !in_fence;
                    continue;
                }
                if in_fence && !t.is_empty() && captured < 4 {
                    lines.push((false, t.to_string()));
                    captured += 1;
                }
            }
        }
    }

    if state.thinking || server_carries_turn(&state.carried_work) {
        lines.push((true, "# Bot is running the current task...".into()));
    } else if lines.len() == 1 {
        let idle_hint = if is_test_vm_enabled(state) {
            "No commands executed in this session yet. Click Run VM check or ask the Bot to run a task."
        } else {
            "No commands executed in this session yet. Ask the Bot to run a task to see live output."
        };
        lines.push((false, idle_hint.into()));
    }

    lines
}

/// Returns `true` when `Test VM` / `Run VM check` is unlocked (active Eigna Cloud subscription).
/// Users on `FreeLocal` see a disabled locked button with a padlock icon and zero click handler.
pub fn is_test_vm_enabled(state: &AppState) -> bool {
    state.has_active_cloud_subscription()
}

#[allow(clippy::too_many_arguments)]
fn render_test_vm_button(
    id: &'static str,
    label: &'static str,
    compact: bool,
    enabled: bool,
    is_cloud: bool,
    cw_id: String,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let base = div()
        .id(id)
        .rounded_full()
        .bg(theme.surface_2)
        .border_1()
        .border_color(theme.line)
        .flex()
        .items_center()
        .gap_1()
        .font_weight(FontWeight::MEDIUM);

    let sized = if compact {
        base.px_2p5().py(px(2.5)).text_size(px(10.5))
    } else {
        base.px_3().py_1().text_xs()
    };

    if enabled {
        sized
            .cursor_pointer()
            .text_color(theme.ink)
            .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
            .on_click(cx.listener(move |this, _ev, _window, cx| {
                if is_cloud {
                    this.trigger_exec_cloud_vm_test(cw_id.clone(), cx);
                } else {
                    this.trigger_shared_vm_check(cx);
                }
            }))
            .child(label)
            .into_any_element()
    } else {
        sized
            .opacity(0.55)
            .cursor_not_allowed()
            .text_color(theme.muted)
            .child(
                svg()
                    .path("icons/lock.svg")
                    .size(px(if compact { 10.5 } else { 11.5 }))
                    .flex_shrink_0()
                    .text_color(theme.muted),
            )
            .child(label)
            .into_any_element()
    }
}

fn render_pause_cloud_vm_button(
    id: &'static str,
    compact: bool,
    cw_id: String,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let base = div()
        .id(id)
        .rounded_full()
        .cursor_pointer()
        .bg(theme.canvas)
        .border_1()
        .border_color(theme.line_strong)
        .hover(|s| s.bg(theme.surface_3))
        .flex()
        .items_center()
        .gap_1()
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.ink);
    let sized = if compact {
        base.px_2p5().py(px(2.5)).text_size(px(10.5))
    } else {
        base.px_3().py_1().text_xs()
    };
    sized
        .on_click(cx.listener(move |this, _ev, _window, cx| {
            this.trigger_pause_cloud_vm(cw_id.clone(), cx);
        }))
        .child("Pause")
        .into_any_element()
}

fn render_vm_fullscreen_pill(
    id: &'static str,
    compact: bool,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let base = div()
        .id(id)
        .flex_shrink_0()
        .whitespace_nowrap()
        .rounded_full()
        .cursor_pointer()
        .bg(theme.canvas)
        .border_1()
        .border_color(theme.line_strong)
        .hover(|s| s.bg(theme.surface_3).border_color(theme.accent))
        .flex()
        .items_center()
        .gap_1()
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.ink);
    let sized = if compact {
        base.px_2().py(px(2.5)).text_size(px(10.5))
    } else {
        base.px_2p5().py(px(3.5)).text_size(px(11.0))
    };
    sized
        .on_click(cx.listener(|this, _ev, window, cx| {
            this.state.right_panel_tab = BotPanelTab::Screen;
            this.state.vm_modal_expanded = true;
            this.state.right_panel_takeover = true;
            this.vm_screen_focus.focus(window);
            cx.notify();
        }))
        .child(
            svg()
                .path("icons/maximize-2.svg")
                .size(px(if compact { 10.5 } else { 11.5 }))
                .flex_shrink_0()
                .text_color(theme.ink),
        )
        .child("Fullscreen")
        .into_any_element()
}

fn render_floating_viewport_fullscreen_btn(
    id: &'static str,
    dark_overlay: bool,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    div()
        .id(id)
        .absolute()
        .top_2()
        .right_2()
        .size(px(28.0))
        .rounded_md()
        .cursor_pointer()
        .bg(if dark_overlay {
            rgba(0x10141ee0)
        } else {
            theme.canvas
        })
        .border_1()
        .border_color(if dark_overlay {
            rgba(0xffffff38)
        } else {
            theme.line_strong
        })
        .hover(|s| {
            if dark_overlay {
                s.bg(rgba(0x1c2333f2)).border_color(theme.accent)
            } else {
                s.bg(theme.surface_3).border_color(theme.accent)
            }
        })
        .flex()
        .items_center()
        .justify_center()
        // Prevent clicks on the overlay expand button from forwarding into the VM framebuffer.
        .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
            cx.stop_propagation();
        })
        .on_click(cx.listener(|this, _ev, window, cx| {
            cx.stop_propagation();
            this.state.right_panel_tab = BotPanelTab::Screen;
            this.state.vm_modal_expanded = true;
            this.state.right_panel_takeover = true;
            this.vm_screen_focus.focus(window);
            cx.notify();
        }))
        .child(
            svg()
                .path("icons/maximize-2.svg")
                .size(px(13.5))
                .text_color(if dark_overlay {
                    rgb(0xF1F5F9)
                } else {
                    theme.ink
                }),
        )
        .into_any_element()
}

/// Shared per-user encrypted Vault UI (`User Vault` · reusable secrets across all Bot VMs).
/// Rendered identically in the Bot panel `Vault` tab, Expanded VM Workspace modal, and `Settings -> Vault`.
pub fn render_user_vault_panel(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    id_prefix: &'static str,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let secrets = shell.secrets.user_vault_secrets();
    let count = secrets.len();
    let count_badge = match count {
        0 => "Empty".to_string(),
        1 => "1 secret".to_string(),
        n => format!("{n} / {MAX_USER_VAULT_SECRETS}"),
    };
    let new_revealed = shell.state.vault_new_value_revealed;
    let vault_err = shell.state.vault_error.clone();
    let sync_note = shell.state.vault_sync_status.clone();

    let secret_rows: Vec<AnyElement> = secrets
        .keys()
        .enumerate()
        .map(|(idx, key)| {
            let key_label = key.clone();
            let key_toggle = key.clone();
            let key_save = key.clone();
            let key_del = key.clone();
            let revealed = shell.state.vault_revealed_keys.contains(key);
            let row_input = shell.vault_row_inputs.get(key).cloned();

            div()
                .w_full()
                .p_2()
                .rounded(px(10.0))
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.hairline_subtle)
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(ui_mono_font_family())
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(key_label),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("{id_prefix}-reveal-{idx}")))
                                        .size(px(24.0))
                                        .rounded_md()
                                        .cursor_pointer()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.line)
                                        .hover(|s| {
                                            s.bg(theme.surface_3).border_color(theme.line_strong)
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.toggle_user_vault_secret_reveal(&key_toggle, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path(if revealed {
                                                    "icons/eye-off.svg"
                                                } else {
                                                    "icons/eye.svg"
                                                })
                                                .size(px(12.5))
                                                .text_color(theme.soft),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("{id_prefix}-save-{idx}")))
                                        .px_2p5()
                                        .py(px(3.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.save_existing_user_vault_secret(&key_save, cx);
                                        }))
                                        .child("Save"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("{id_prefix}-del-{idx}")))
                                        .size(px(24.0))
                                        .rounded_md()
                                        .cursor_pointer()
                                        .bg(theme.danger_bg)
                                        .hover(|s| s.opacity(0.85))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.delete_user_vault_secret(&key_del, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/trash-2.svg")
                                                .size(px(12.0))
                                                .text_color(theme.danger_ink),
                                        ),
                                ),
                        ),
                )
                .when_some(row_input, |card, input| {
                    card.child(div().w_full().flex().flex_col().child(input))
                })
                .into_any_element()
        })
        .collect();

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2p5()
        // Header: User Vault + badges
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_1p5()
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child("User Vault"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .px_2()
                                .py(px(1.5))
                                .rounded_full()
                                .bg(theme.ok_bg)
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ok_ink)
                                .child("PQ Encrypted"),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(1.5))
                                .rounded_full()
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line)
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .child(count_badge),
                        ),
                ),
        )
        .when_some(sync_note, |col, note| {
            col.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.muted)
                    .child(note),
            )
        })
        // + Add secret form card
        .child(
            div()
                .w_full()
                .p_2p5()
                .rounded(px(12.0))
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.line)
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
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("+ Add secret"),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.muted)
                                .child("Injected as env vars in Local & Cloud VMs"),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .child("Key"),
                        )
                        .child(shell.vault_new_key_input.clone()),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .child("Value"),
                        )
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
                                        .flex()
                                        .flex_col()
                                        .child(shell.vault_new_value_input.clone()),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "{id_prefix}-new-reveal"
                                        )))
                                        .size(px(30.0))
                                        .flex_shrink_0()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.line)
                                        .hover(|s| {
                                            s.bg(theme.surface_3).border_color(theme.line_strong)
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.toggle_new_vault_secret_reveal(cx);
                                        }))
                                        .child(
                                            svg()
                                                .path(if new_revealed {
                                                    "icons/eye-off.svg"
                                                } else {
                                                    "icons/eye.svg"
                                                })
                                                .size(px(13.5))
                                                .text_color(theme.soft),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("{id_prefix}-add-save")))
                                        .flex_shrink_0()
                                        .px_3p5()
                                        .py(px(6.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.save_new_user_vault_secret(cx);
                                        }))
                                        .child("Save"),
                                ),
                        ),
                )
                .when_some(vault_err, |card, err| {
                    card.child(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .bg(theme.danger_bg)
                            .text_size(px(11.0))
                            .text_color(theme.danger_ink)
                            .child(err),
                    )
                }),
        )
        // Saved secrets list
        .child(if secret_rows.is_empty() {
            div()
                .p_4()
                .rounded(px(12.0))
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.hairline_subtle)
                .text_xs()
                .line_height(px(18.0))
                .text_color(theme.muted)
                .child("No secrets saved yet. Add API keys or tokens above — they stay sealed in your PQ Vault and inject automatically into Local and Cloud Bot VMs.")
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(secret_rows)
                .into_any_element()
        })
        .into_any_element()
}

/// Renders the approved 3rd-column right sidebar (`aside.comp`, `400px`) inside every Bot or Group view.
pub fn render_bot_right_panel(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    active_cw: Option<&CoWorker>,
    active_group: Option<&BotGroup>,
    conv_id: &str,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let (cw_id, cw_name, cw_outfit, runtime_mode, cw_is_immutable) = match active_cw {
        Some(cw) => (
            cw.id.clone(),
            cw.name.clone(),
            cw.outfit_id.as_deref(),
            cw.runtime_mode,
            is_immutable_orchestrator_bot(cw),
        ),
        None => (
            ORCHESTRATOR_BOT_ID.to_string(),
            ORCHESTRATOR_BOT_NAME.to_string(),
            Some("b01"),
            SandboxRuntimeMode::LocalFree,
            true,
        ),
    };
    let bot_avatar_img = match active_cw {
        Some(cw) => image_for_coworker(&state.company, cw),
        None => derive_coworker_bot_dna(&state.company, &cw_id, cw_outfit).image(),
    };
    let placement = state.bot_device_placement(&cw_id);
    let is_carrying_turn = state.thinking || server_carries_turn(&state.carried_work);
    let is_local = runtime_mode == SandboxRuntimeMode::LocalFree;
    let is_cloud = runtime_mode == SandboxRuntimeMode::EignaCloud;
    let is_cybersecurity = coworker_uses_cybersecurity_model(state, &cw_id);
    let cloud_awake = is_cloud && state.coworker_cloud_status(&cw_id) == CloudVmPowerState::Awake;
    let cloud_region = state
        .cloud_vm_records
        .get(&cw_id)
        .map(|r| r.public_region_badge())
        .unwrap_or("EU");
    let cloud_busy_label = state
        .cloud_vm_busy_action
        .as_ref()
        .filter(|(id, _)| id == &cw_id)
        .map(|(_, action)| action.clone());
    let vm_running = if is_cloud {
        cloud_awake
    } else {
        state.shared_vm_status.power_state == VmPowerState::Running
    };
    let vm_busy = if is_cloud {
        cloud_busy_label.is_some()
    } else {
        state.shared_vm_busy
    };
    let test_vm_enabled = is_test_vm_enabled(state);

    let (status_label, status_bg, status_ink, show_live_dot) = if is_carrying_turn {
        ("Running".to_string(), theme.ok_bg, theme.ok_ink, true)
    } else if let Some(busy_lbl) = cloud_busy_label {
        (busy_lbl, theme.info_bg, theme.info_ink, true)
    } else if vm_busy {
        ("Waking".to_string(), theme.info_bg, theme.info_ink, true)
    } else if is_cloud {
        if cloud_awake {
            ("Awake".to_string(), theme.ok_bg, theme.ok_ink, true)
        } else {
            ("Asleep".to_string(), theme.sunk, theme.muted, false)
        }
    } else if vm_running || placement.online {
        ("Ready".to_string(), theme.ok_bg, theme.ok_ink, false)
    } else {
        ("Asleep".to_string(), theme.sunk, theme.muted, false)
    };

    let header_title = if active_group.is_some() {
        "Group"
    } else {
        "Devices"
    };
    let (status_label, status_bg, status_ink, show_live_dot) = if active_group.is_some() {
        ("No VM".to_string(), theme.sunk, theme.muted, false)
    } else {
        (status_label, status_bg, status_ink, show_live_dot)
    };

    // Top Strip: Group Members (in Group chat) OR Bot's Device/Cloud VM placement selector
    let top_strip: AnyElement = if let Some(group) = active_group {
        let member_rows: Vec<_> = group
            .member_bot_ids
            .iter()
            .filter_map(|id| state.coworker_by_id(id))
            .map(|member| {
                let member_img = image_for_coworker(&state.company, member);
                let mem_place = state.bot_device_placement(&member.id);
                let member_id_open = member.id.clone();
                let member_mention = format!("@{} ", member.name);
                div()
                    .w_full()
                    .px_2p5()
                    .py_1p5()
                    .rounded(px(10.0))
                    .bg(theme.canvas)
                    .border_1()
                    .border_color(theme.hairline_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "panel-group-member-open-{}",
                                member.id
                            )))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_2()
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.open_bot_workspace(&member_id_open, cx);
                            }))
                            .child(
                                div()
                                    .size(px(24.0))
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
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .child(member.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(10.5))
                                            .text_color(theme.muted)
                                            .child(mem_place.label),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "panel-group-member-mention-{}",
                                member.id
                            )))
                            .px_2()
                            .py(px(2.0))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.surface_2)
                            .border_1()
                            .border_color(theme.line)
                            .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                            .text_size(px(10.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.soft)
                            .on_click(cx.listener(move |this, _ev, window, cx| {
                                this.insert_group_mention(&member_mention, window, cx);
                            }))
                            .child("@Ask"),
                    )
            })
            .collect();

        div()
            .p_3()
            .rounded(px(14.0))
            .bg(theme.surface_2)
            .border_1()
            .border_color(theme.line)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.ink)
                            .child(format!("{} · Members", group.name)),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.muted)
                            .child(format!("{} bots", member_rows.len())),
                    ),
            )
            .child(div().flex().flex_col().gap_1p5().children(member_rows))
            .child(
                div()
                    .pt_1()
                    .text_size(px(10.5))
                    .line_height(px(15.0))
                    .text_color(theme.muted)
                    .child(crate::i18n::t(
                        state.language,
                        "botPanel.subBots.groupNoVmNote",
                    )),
            )
            .into_any_element()
    } else {
        let cw_id_local = cw_id.clone();
        let cw_id_cloud = cw_id.clone();
        let device_chips: Vec<_> = state
            .workspace_devices
            .iter()
            .map(|dev| {
                let dev_id = dev.device_id.clone();
                let dev_name = dev.effective_name();
                let dev_online = dev.online || dev.is_current_device;
                let selected_dev =
                    is_local && placement.device_id.as_deref() == Some(dev_id.as_str());
                let target_bot = cw_id.clone();
                let target_dev = dev_id.clone();

                div()
                    .id(SharedString::from(format!("bot-panel-dev-{dev_id}")))
                    .px_2p5()
                    .py(px(3.5))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(if selected_dev {
                        theme.accent
                    } else {
                        theme.canvas
                    })
                    .border_1()
                    .border_color(if selected_dev {
                        theme.accent
                    } else {
                        theme.line
                    })
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if selected_dev {
                        theme.accent_ink
                    } else {
                        theme.ink
                    })
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.assign_coworker_host_device(&target_bot, Some(target_dev.clone()), cx);
                    }))
                    .child(div().size(px(5.5)).rounded_full().bg(if selected_dev {
                        theme.accent_ink
                    } else if dev_online {
                        theme.ok_ink
                    } else {
                        theme.muted
                    }))
                    .child(dev_name)
            })
            .collect();

        let header_place_label = if is_cloud {
            if cloud_awake {
                format!("Eigna Cloud · {cloud_region} · running")
            } else {
                "Eigna Cloud · asleep ($0/sec)".to_string()
            }
        } else {
            placement.label.clone()
        };
        let header_place_online = if is_cloud {
            cloud_awake
        } else {
            placement.online
        };
        let upgrade_note = state.cloud_upgrade_notice.clone();

        let active_voice = active_cw
            .map(CoWorker::effective_voice_id)
            .unwrap_or(crate::bot_voice::DEFAULT_BOT_VOICE_ID);
        let active_voice_label =
            crate::bot_voice::voice_display_name(Some(active_voice), &state.available_voices);
        let inherit_host = active_cw.map(|c| c.inherit_host_skills).unwrap_or(true);
        let bound_harness_kind = state
            .coworker_engine_bindings
            .iter()
            .find(|b| b.agent_id == cw_id)
            .and_then(|b| b.engine_account_id.as_deref())
            .and_then(|aid| state.engine_accounts.iter().find(|a| a.id == aid))
            .map(|acc| acc.kind);
        let cap_snap = crate::bot_skills::ensure_bot_capability_dirs_for_bot(&cw_id)
            .ok()
            .map(|dirs| {
                crate::bot_skills::discover_bot_capabilities(
                    &dirs.workspace_dir,
                    bound_harness_kind,
                    inherit_host,
                )
            })
            .unwrap_or_default();
        let bot_skill_count = cap_snap.bot_owned_count();
        let inherited_count = cap_snap.inherited_count();
        let total_skills = bot_skill_count + inherited_count;
        let details_summary = if total_skills == 1 {
            format!("{active_voice_label} · 1 skill")
        } else {
            format!("{active_voice_label} · {total_skills} skills")
        };
        let details_open = state.bot_panel_details_open;

        let cw_id_edit_btn = cw_id.clone();
        div()
            .p_3()
            .rounded(px(14.0))
            .bg(theme.surface_2)
            .border_1()
            .border_color(theme.line)
            .flex()
            .flex_col()
            .gap_2()
            // Compact Bot identity row: Avatar + Name + single-line status + Edit pill
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .size(px(28.0))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .overflow_hidden()
                                    .border_1()
                                    .border_color(theme.line)
                                    .child(
                                        img(bot_avatar_img.clone())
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
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child(cw_name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .min_w_0()
                                            .child(div().size(px(5.5)).flex_shrink_0().rounded_full().bg(
                                                if header_place_online {
                                                    theme.ok_ink
                                                } else {
                                                    theme.muted
                                                },
                                            ))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(10.5))
                                                    .text_color(theme.soft)
                                                    .child(header_place_label),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("bot-panel-edit-bot")
                            .flex_shrink_0()
                            .px_2()
                            .py(px(3.5))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.canvas)
                            .border_1()
                            .border_color(theme.line)
                            .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.soft)
                            .on_click(cx.listener(move |this, _ev, window, cx| {
                                this.open_edit_bot_modal(cw_id_edit_btn.clone(), window, cx);
                            }))
                            .child(
                                svg()
                                    .path("icons/pencil.svg")
                                    .size(px(11.5))
                                    .text_color(theme.soft),
                            )
                            .child("Edit"),
                    ),
            )
            // Segmented switch: This computer · Free vs Eigna Cloud · Isolated VM
            .child(
                div()
                    .w_full()
                    .p(px(2.5))
                    .rounded(px(10.0))
                    .bg(theme.surface_3)
                    .flex()
                    .items_center()
                    .gap(px(3.0))
                    .child(
                        div()
                            .id("bot-panel-where-local")
                            .flex_1()
                            .py(px(5.0))
                            .px_2()
                            .rounded(px(8.0))
                            .cursor_pointer()
                            .bg(if is_local {
                                theme.canvas
                            } else {
                                rgba(0x00000000)
                            })
                            .border_1()
                            .border_color(if is_local {
                                theme.line
                            } else {
                                rgba(0x00000000)
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.0))
                            .font_weight(if is_local {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_local { theme.ink } else { theme.soft })
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.set_coworker_runtime_mode(
                                    &cw_id_local,
                                    SandboxRuntimeMode::LocalFree,
                                    cx,
                                );
                            }))
                            .child("This computer · Free"),
                    )
                    .child(
                        div()
                            .id("bot-panel-where-cloud")
                            .flex_1()
                            .py(px(5.0))
                            .px_2()
                            .rounded(px(8.0))
                            .cursor_pointer()
                            .bg(if is_cloud {
                                theme.canvas
                            } else {
                                rgba(0x00000000)
                            })
                            .border_1()
                            .border_color(if is_cloud {
                                theme.line
                            } else {
                                rgba(0x00000000)
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_1()
                            .when(is_cybersecurity, |el| el.opacity(0.6))
                            .text_size(px(11.0))
                            .font_weight(if is_cloud {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_cloud { theme.ink } else { theme.soft })
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.set_coworker_runtime_mode(
                                    &cw_id_cloud,
                                    SandboxRuntimeMode::EignaCloud,
                                    cx,
                                );
                            }))
                            .when(is_cybersecurity, |el| {
                                el.child(
                                    svg()
                                        .path("icons/lock.svg")
                                        .size(px(10.5))
                                        .flex_shrink_0()
                                        .text_color(theme.muted),
                                )
                            })
                            .child("Eigna Cloud · Isolated VM"),
                    ),
            )
            // Local host device chips (shown ONLY when running locally; hidden on Eigna Cloud)
            .when(is_local && !device_chips.is_empty(), |card| {
                card.child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_1p5()
                        .children(device_chips),
                )
            })
            .when_some(upgrade_note, |el, note| {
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
                                .id("bot-panel-cloud-subscribe")
                                .flex_shrink_0()
                                .px_2p5()
                                .py(px(4.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .whitespace_nowrap()
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.open_cloud_subscribe_modal();
                                    cx.notify();
                                }))
                                .child("Subscribe"),
                        ),
                )
            })
            // Compact collapsible summary toggle row (collapsed by default to maximize workspace space)
            .child(
                div()
                    .pt_1p5()
                    .border_t_1()
                    .border_color(theme.hairline_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.0))
                            .text_color(theme.muted)
                            .child(details_summary),
                    )
                    .child(
                        div()
                            .id("bot-panel-toggle-details")
                            .flex_shrink_0()
                            .px_2()
                            .py(px(2.5))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.canvas)
                            .border_1()
                            .border_color(theme.line)
                            .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                            .text_size(px(10.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.soft)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.state.bot_panel_details_open =
                                    !this.state.bot_panel_details_open;
                                cx.notify();
                            }))
                            .child(if details_open {
                                "Hide ▴"
                            } else {
                                "Configure ▾"
                            }),
                    ),
            )
            // Expanded Bot configuration: Voice, Skills & Commands, Clear VM files, Delete/Hide Bot
            .when(details_open, |card| {
                let cw_id_toggle = cw_id.clone();
                let cw_id_open = cw_id.clone();
                let cw_id_save = cw_id.clone();
                let creator_open = state.bot_skill_creator_open;
                let creator_is_cmd = state.bot_skill_creator_is_command;
                let creator_err = state.bot_skill_creator_error.clone();
                card
                    // Bot Voice selector (Aria, Atlas, + org cloned voices with Preview & + Clone voice)
                    .child(
                        div()
                            .pt_2()
                            .border_t_1()
                            .border_color(theme.hairline_subtle)
                            .child(crate::views::forge::render_voice_picker_row(
                                crate::views::forge::VoicePickerTarget::BotPanel(cw_id.clone()),
                                active_voice,
                                &state.available_voices,
                                state.voice_loading_id.as_deref(),
                                state.voice_previewing_id.as_deref(),
                                theme,
                                cx,
                            )),
                    )
                    // Bot Skills & Commands section (counts, Inherit toggle, + New skill / + New command, Open folder)
                    .child(
                        div()
                            .pt_2()
                            .border_t_1()
                            .border_color(theme.hairline_subtle)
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
                                            .flex_col()
                                            .gap(px(1.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.soft)
                                            .child("Skills & Commands"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(theme.muted)
                                            .child(format!(
                                                "{bot_skill_count} Bot skills · {inherited_count} host/harness skills"
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("bot-panel-open-skills-dir-{cw_id}")))
                                    .flex_shrink_0()
                                    .px_2()
                                    .py(px(3.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.canvas)
                                    .border_1()
                                    .border_color(theme.line)
                                    .hover(|s| s.bg(theme.surface_3))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.open_bot_skills_folder(cw_id_open.clone(), cx);
                                    }))
                                    .child(
                                        svg()
                                            .path("icons/folder.svg")
                                            .size(px(11.0))
                                            .text_color(theme.soft),
                                    )
                                    .child("Open folder"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .flex_wrap()
                            .gap_1p5()
                            .child(
                                div()
                                    .id(SharedString::from(format!("bot-panel-inherit-skills-{cw_id}")))
                                    .px_2()
                                    .py(px(3.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(if inherit_host {
                                        theme.ok_bg
                                    } else {
                                        theme.surface_1
                                    })
                                    .border_1()
                                    .border_color(if inherit_host {
                                        theme.ok_ink
                                    } else {
                                        theme.line
                                    })
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if inherit_host {
                                        theme.ok_ink
                                    } else {
                                        theme.muted
                                    })
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if this
                                            .state
                                            .set_coworker_inherit_host_skills(&cw_id_toggle, !inherit_host)
                                        {
                                            this.persist_state();
                                            this.trigger_push_bots_sync(cx);
                                            cx.notify();
                                        }
                                    }))
                                    .child(if inherit_host {
                                        "Inherit host & harness skills: On"
                                    } else {
                                        "Inherit host & harness skills: Off"
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("bot-panel-new-skill-{cw_id}")))
                                            .px_2()
                                            .py(px(3.0))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.canvas)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| s.bg(theme.surface_3))
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.bot_skill_creator_open = true;
                                                this.state.bot_skill_creator_is_command = false;
                                                this.state.bot_skill_creator_error = None;
                                                cx.notify();
                                            }))
                                            .child("+ New skill"),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("bot-panel-new-cmd-{cw_id}")))
                                            .px_2()
                                            .py(px(3.0))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.canvas)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| s.bg(theme.surface_3))
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.bot_skill_creator_open = true;
                                                this.state.bot_skill_creator_is_command = true;
                                                this.state.bot_skill_creator_error = None;
                                                cx.notify();
                                            }))
                                            .child("+ New command"),
                                    ),
                            ),
                    )
                    .when(creator_open, |el| {
                        el.child(
                            div()
                                .p_2p5()
                                .rounded_lg()
                                .bg(theme.canvas)
                                .border_1()
                                .border_color(theme.line_strong)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(if creator_is_cmd {
                                            "New Bot command (commands/<name>.md)"
                                        } else {
                                            "New Bot skill (skills/<name>/SKILL.md)"
                                        }),
                                )
                                .child(shell.bot_skill_name_input.clone())
                                .child(shell.bot_skill_body_input.clone())
                                .when_some(creator_err, |inner, err| {
                                    inner.child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(theme.danger_ink)
                                            .child(err),
                                    )
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .id("bot-panel-skill-cancel")
                                                .px_2p5()
                                                .py(px(3.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.surface_2)
                                                .text_size(px(10.5))
                                                .text_color(theme.soft)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.bot_skill_creator_open = false;
                                                    this.state.bot_skill_creator_error = None;
                                                    cx.notify();
                                                }))
                                                .child("Cancel"),
                                        )
                                        .child(
                                            div()
                                                .id("bot-panel-skill-save")
                                                .px_3()
                                                .py(px(3.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.accent)
                                                .text_color(theme.accent_ink)
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                    this.save_inline_bot_capability(
                                                        cw_id_save.clone(),
                                                        cx,
                                                    );
                                                }))
                                                .child("Save"),
                                        ),
                                ),
                        )
                    }),
                    )
                    .child({
                let cw_id_clear_files = cw_id.clone();
                let cw_id_rebuild = cw_id.clone();
                let cw_id_prompt = cw_id.clone();
                let clearing_now =
                    state.clearing_vm_files_bot_id.as_deref() == Some(cw_id.as_str());
                let rebuilding_now =
                    state.rebuilding_vm_bot_id.as_deref() == Some(cw_id.as_str());
                div()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme.hairline_subtle)
                    .flex()
                    .flex_col()
                    .gap_2()
                    // Rebuild & upgrade Cloud microVM row (upgrades older 2GB VMs to fast 4GB performance VM in 1 click)
                    .when(is_cloud, |col| {
                        col.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(theme.muted)
                                        .child("Upgrade older VMs to high-speed performance"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "bot-panel-rebuild-vm-{cw_id}"
                                        )))
                                        .flex_shrink_0()
                                        .px_2p5()
                                        .py(px(3.5))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .hover(|s| s.bg(theme.surface_3).border_color(theme.accent))
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            if !rebuilding_now {
                                                this.trigger_rebuild_cloud_vm(
                                                    cw_id_rebuild.clone(),
                                                    cx,
                                                );
                                            }
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/zap.svg")
                                                .size(px(11.0))
                                                .text_color(theme.accent),
                                        )
                                        .child(if rebuilding_now {
                                            "Upgrading…"
                                        } else {
                                            "Rebuild & upgrade VM"
                                        }),
                                ),
                        )
                    })
                    // Clear VM files row (available for all Bots)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.muted)
                                    .child("Permanently empties this Bot's workspace files"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!(
                                        "bot-panel-clear-files-{cw_id}"
                                    )))
                                    .flex_shrink_0()
                                    .px_2p5()
                                    .py(px(3.5))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.canvas)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .hover(|s| s.bg(theme.surface_3))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if !clearing_now {
                                            this.state.confirm_clear_vm_files_bot_id =
                                                Some(cw_id_clear_files.clone());
                                            cx.notify();
                                        }
                                    }))
                                    .child(
                                        svg()
                                            .path("icons/trash-2.svg")
                                            .size(px(11.0))
                                            .text_color(theme.soft),
                                    )
                                    .child(if clearing_now {
                                        "Clearing…"
                                    } else {
                                        "Clear VM files"
                                    }),
                            ),
                    )
                    // Delete Bot row (triggers confirmation modal; Orchestrator Bot stays non-deletable)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .when(cw_is_immutable, |row| {
                                let orch_hidden = state.hide_orchestrator_bot;
                                row.child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(theme.muted)
                                        .child("Orchestrator Bot cannot be deleted"),
                                )
                                .child(
                                    div()
                                        .id("bot-panel-toggle-hide-orchestrator")
                                        .flex_shrink_0()
                                        .px_2p5()
                                        .py(px(3.5))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.surface_1)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .hover(|s| s.bg(theme.surface_3))
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.set_hide_orchestrator_bot(!orch_hidden, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path(if orch_hidden {
                                                    "icons/eye.svg"
                                                } else {
                                                    "icons/eye-off.svg"
                                                })
                                                .size(px(11.0))
                                                .text_color(theme.soft),
                                        )
                                        .child(if orch_hidden {
                                            "Show in sidebar"
                                        } else {
                                            "Hide from sidebar"
                                        }),
                                )
                            })
                            .when(!cw_is_immutable, |row| {
                                row.child(div().text_size(px(10.5)).text_color(theme.muted).child(
                                    if is_cloud {
                                        "Removes Bot and destroys its Cloud microVM"
                                    } else {
                                        "Removes Bot and its local workspace"
                                    },
                                ))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("bot-panel-del-{cw_id}")))
                                        .flex_shrink_0()
                                        .px_2p5()
                                        .py(px(3.5))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.danger_bg)
                                        .text_color(theme.danger_ink)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.state.confirm_delete_bot_id =
                                                Some(cw_id_prompt.clone());
                                            cx.notify();
                                        }))
                                        .child("Delete Bot"),
                                )
                            }),
                    )
                    })
            })
            .into_any_element()
    };

    // Segmented Tabs:
    // - Individual Bot: Screen | Canvas | Terminal | Files | Sub-Bots | Vault | Routines | Chats
    // - Bot Group: Routines | Chats (0 VMs; Members live in the card directly above)
    let lang = state.language;
    let is_group_view = active_group.is_some();
    let visible_tabs: &[BotPanelTab] = if is_group_view {
        &BotPanelTab::GROUP_TABS
    } else {
        &BotPanelTab::ALL
    };
    let effective_tab = if visible_tabs.contains(&state.right_panel_tab)
        || (state.right_panel_tab == BotPanelTab::Canvas && state.active_canvas_artifact.is_some())
    {
        state.right_panel_tab
    } else if is_group_view {
        BotPanelTab::Routines
    } else {
        BotPanelTab::Screen
    };
    let sub_bots_list = if is_group_view {
        Vec::new()
    } else {
        state.sub_bots_for(&cw_id)
    };
    let sub_bots_count = sub_bots_list.len();
    let any_sub_bot_working = sub_bots_list.iter().any(|s| s.status == "working");

    let tab_bar = div()
        .w_full()
        .p(px(3.5))
        .rounded(px(12.0))
        .bg(theme.surface_2)
        .border_1()
        .border_color(theme.hairline_subtle)
        .flex()
        .when(!is_group_view, |el| el.flex_wrap())
        .items_center()
        .gap(px(3.5))
        .children(visible_tabs.iter().copied().map(|tab| {
            let active = effective_tab == tab;
            let cw_id_tab = cw_id.clone();
            let show_sub_badge = tab == BotPanelTab::SubBots && sub_bots_count > 0;
            div()
                .id(SharedString::from(format!(
                    "bot-panel-tab-{}",
                    tab.label().to_ascii_lowercase()
                )))
                .when(is_group_view, |el| el.flex_1())
                .py(px(5.0))
                .px_2()
                .rounded(px(8.0))
                .cursor_pointer()
                .bg(if active {
                    theme.canvas
                } else {
                    rgba(0x00000000)
                })
                .border_1()
                .border_color(if active { theme.line } else { rgba(0x00000000) })
                .flex()
                .items_center()
                .justify_center()
                .gap(px(4.0))
                .whitespace_nowrap()
                .text_size(px(10.5))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if active { theme.ink } else { theme.soft })
                .hover(|s| if active { s } else { s.text_color(theme.ink) })
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.state.set_right_panel_tab(tab);
                    if tab == BotPanelTab::Vault {
                        this.sync_vault_row_inputs(cx);
                    }
                    if is_cloud && cloud_awake {
                        match tab {
                            BotPanelTab::Screen => {
                                this.trigger_fetch_cloud_vm_screen(cw_id_tab.clone(), true, cx);
                                this.ensure_cloud_vm_screen_poll(cw_id_tab.clone(), cx);
                            }
                            BotPanelTab::Files => {
                                this.trigger_list_cloud_vm_files(cw_id_tab.clone(), None, cx);
                            }
                            _ => {}
                        }
                    }
                    cx.notify();
                }))
                .child(
                    svg()
                        .path(tab.icon_path())
                        .size(px(11.0))
                        .flex_shrink_0()
                        .text_color(if active { theme.ink } else { theme.muted }),
                )
                .child(div().whitespace_nowrap().child(tab.localized_label(lang)))
                .when(show_sub_badge, |el| {
                    let (badge_bg, badge_ink) = if any_sub_bot_working {
                        (theme.warn_bg, theme.warn_ink)
                    } else {
                        (theme.info_bg, theme.info_ink)
                    };
                    el.child(
                        div()
                            .px(px(5.0))
                            .py(px(0.5))
                            .rounded_full()
                            .bg(badge_bg)
                            .text_size(px(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(badge_ink)
                            .child(sub_bots_count.to_string()),
                    )
                })
        }));

    // Active tab body
    let tab_body: AnyElement = match effective_tab {
        BotPanelTab::Screen => {
            let ws_path = if is_cloud {
                "/workspace".to_string()
            } else {
                state
                    .coworker_workspace_path(&cw_id)
                    .unwrap_or_else(|_| format!("/workspace/{cw_id}"))
            };
            let latest_handoff = state
                .messages_for(conv_id)
                .iter()
                .rev()
                .flat_map(|m| m.handoffs.iter().rev())
                .next()
                .cloned();
            let latest_reply_snippet = state
                .messages_for(conv_id)
                .iter()
                .rev()
                .find(|m| m.role == "assistant")
                .map(|m| {
                    m.content
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(180)
                        .collect::<String>()
                });
            let vm_out_snippet = if is_cloud {
                state
                    .cloud_vm_last_output_by_bot
                    .get(&cw_id)
                    .map(String::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| {
                        sanitize_cloud_vm_output(s)
                            .lines()
                            .take(8)
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
            } else {
                state
                    .shared_vm_status
                    .last_check_output
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| s.lines().take(5).collect::<Vec<_>>().join("\n"))
            };

            let live_screen = if is_cloud {
                shell.vm_screens.get(&cw_id)
            } else {
                None
            };
            let has_live_surface = if is_cloud {
                is_carrying_turn || cloud_awake || latest_handoff.is_some()
            } else {
                is_carrying_turn
                    || vm_running
                    || latest_handoff.is_some()
                    || vm_out_snippet.is_some()
            };
            let takeover = state.right_panel_takeover;
            let addr_text = if is_cloud {
                if let Some(scr) = live_screen.filter(|s| !s.url.trim().is_empty()) {
                    scr.url.clone()
                } else if is_carrying_turn {
                    format!("Eigna Cloud ({cloud_region}) · running")
                } else if cloud_awake {
                    format!("Eigna Cloud ({cloud_region}) · /workspace")
                } else {
                    "Eigna Cloud · asleep ($0/sec)".to_string()
                }
            } else if is_carrying_turn {
                format!("{} · running", placement.label)
            } else if vm_running {
                format!("{} · {ws_path}", placement.label)
            } else {
                format!("{} · standby", placement.label)
            };

            let cw_id_wake_idle = cw_id.clone();
            let cw_id_wake_ctl = cw_id.clone();

            let viewport: AnyElement = if is_cloud && cloud_awake {
                let cw_id_browser = cw_id.clone();
                let cw_id_term_open = cw_id.clone();
                let cw_id_refresh = cw_id.clone();
                let cw_id_click = cw_id.clone();
                let cw_id_rclick = cw_id.clone();
                let cw_id_scroll = cw_id.clone();
                let cw_id_key = cw_id.clone();
                let cw_id_load_btn = cw_id.clone();
                let cw_id_upgrade = cw_id.clone();

                let vm_w = live_screen
                    .map(|s| s.width)
                    .filter(|&w| w > 0)
                    .unwrap_or(1280);
                let vm_h = live_screen
                    .map(|s| s.height)
                    .filter(|&h| h > 0)
                    .unwrap_or(800);
                let frame_opt = live_screen.and_then(|s| s.frame.clone());
                let screen_loading = live_screen.is_some_and(|s| s.loading);
                let screen_err = live_screen.and_then(|s| s.last_error.clone());
                let screen_title = live_screen
                    .map(|s| s.title.trim())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let in_flight_label = live_screen.and_then(|s| s.in_flight_label.clone());
                let click_ring = live_screen
                    .and_then(|s| s.click_indicator)
                    .filter(|(_, _, is_modal, ts)| !*is_modal && ts.elapsed().as_millis() < 460)
                    .map(|(x, y, _, _)| (x, y));
                let rebuilding_now = state.rebuilding_vm_bot_id.as_deref() == Some(cw_id.as_str());
                let bounds_slot = shell.vm_screen_bounds.clone();
                let bounds_for_click = shell.vm_screen_bounds.clone();
                let bounds_for_rclick = shell.vm_screen_bounds.clone();
                let bounds_for_scroll = shell.vm_screen_bounds.clone();

                let quick_pill = |id: &'static str, label: &'static str| {
                    div()
                        .id(id)
                        .px_2()
                        .py(px(2.5))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.canvas)
                        .border_1()
                        .border_color(theme.line)
                        .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .child(label)
                };

                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .bg(theme.surface_1)
                    // Quick action pills strip: Browser | Terminal | Refresh | Pause
                    .child(
                        div()
                            .w_full()
                            .px_2p5()
                            .py_1p5()
                            .bg(theme.surface_2)
                            .border_b_1()
                            .border_color(theme.hairline_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_1p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .gap_1()
                                    .child(quick_pill("bot-panel-vm-browser", "Browser").on_click(
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.trigger_send_cloud_vm_input(
                                                cw_id_browser.clone(),
                                                CloudVmInputPayload::open_browser(),
                                                cx,
                                            );
                                        }),
                                    ))
                                    .child(
                                        quick_pill("bot-panel-vm-terminal", "Terminal").on_click(
                                            cx.listener(move |this, _ev, _window, cx| {
                                                this.trigger_send_cloud_vm_input(
                                                    cw_id_term_open.clone(),
                                                    CloudVmInputPayload::open_terminal(),
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                                    .child({
                                        let cw_id_zed = cw_id.clone();
                                        div()
                                            .id("bot-panel-vm-zed")
                                            .px_2()
                                            .py(px(2.5))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.canvas)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| {
                                                s.bg(theme.surface_3)
                                                    .border_color(theme.line_strong)
                                            })
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.trigger_open_zed_in_cloud_vm(
                                                    cw_id_zed.clone(),
                                                    cx,
                                                );
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/code.svg")
                                                    .size(px(11.0))
                                                    .text_color(theme.soft),
                                            )
                                            .child("Open Zed")
                                    })
                                    .child({
                                        let cw_id_ch = cw_id.clone();
                                        div()
                                            .id("bot-panel-vm-channels")
                                            .px_2()
                                            .py(px(2.5))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.canvas)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| {
                                                s.bg(theme.surface_3)
                                                    .border_color(theme.line_strong)
                                            })
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.open_channel_pairing_modal(
                                                    cw_id_ch.clone(),
                                                    "whatsapp".into(),
                                                    cx,
                                                );
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/message-square.svg")
                                                    .size(px(11.0))
                                                    .text_color(theme.ok_ink),
                                            )
                                            .child("Channels")
                                    })
                                    .child(quick_pill("bot-panel-vm-refresh", "Refresh").on_click(
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.trigger_fetch_cloud_vm_screen(
                                                cw_id_refresh.clone(),
                                                false,
                                                cx,
                                            );
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .id("bot-panel-vm-upgrade")
                                            .px_2()
                                            .py(px(2.5))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.canvas)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| {
                                                s.bg(theme.surface_3).border_color(theme.accent)
                                            })
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                if !rebuilding_now {
                                                    this.trigger_rebuild_cloud_vm(
                                                        cw_id_upgrade.clone(),
                                                        cx,
                                                    );
                                                }
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/zap.svg")
                                                    .size(px(10.5))
                                                    .text_color(theme.accent),
                                            )
                                            .child(if rebuilding_now {
                                                "Upgrading…"
                                            } else {
                                                "Upgrade speed"
                                            }),
                                    )
                                    .child(render_vm_fullscreen_pill(
                                        "bot-panel-vm-toolbar-fullscreen",
                                        true,
                                        theme,
                                        cx,
                                    )),
                            )
                            .child(render_pause_cloud_vm_button(
                                "bot-panel-cloud-pause-btn",
                                true,
                                cw_id.clone(),
                                theme,
                                cx,
                            )),
                    )
                    // Live Chromium / Linux desktop framebuffer viewport (16:9 aspect ratio)
                    .child(
                        div()
                            .id("bot-panel-live-screen-viewport")
                            .relative()
                            .w_full()
                            .h(px(210.0))
                            .overflow_hidden()
                            .bg(rgb(0x0b0e14))
                            .track_focus(&shell.vm_screen_focus)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                    this.state.right_panel_takeover = true;
                                    this.vm_screen_focus.focus(window);
                                    if let Some(bounds) = *bounds_for_click.borrow() {
                                        let local_x = f32::from(ev.position.x - bounds.left());
                                        let local_y = f32::from(ev.position.y - bounds.top());
                                        if let Some((vx, vy)) = scale_screen_pointer_contain(
                                            local_x,
                                            local_y,
                                            f32::from(bounds.size.width),
                                            f32::from(bounds.size.height),
                                            vm_w,
                                            vm_h,
                                        ) {
                                            this.record_vm_click_indicator(
                                                cw_id_click.clone(),
                                                local_x,
                                                local_y,
                                                false,
                                                cx,
                                            );
                                            this.trigger_send_cloud_vm_input(
                                                cw_id_click.clone(),
                                                CloudVmInputPayload::click(
                                                    vx,
                                                    vy,
                                                    ev.click_count >= 2,
                                                ),
                                                cx,
                                            );
                                        }
                                    }
                                    cx.notify();
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                    this.state.right_panel_takeover = true;
                                    this.vm_screen_focus.focus(window);
                                    if let Some(bounds) = *bounds_for_rclick.borrow() {
                                        let local_x = f32::from(ev.position.x - bounds.left());
                                        let local_y = f32::from(ev.position.y - bounds.top());
                                        if let Some((vx, vy)) = scale_screen_pointer_contain(
                                            local_x,
                                            local_y,
                                            f32::from(bounds.size.width),
                                            f32::from(bounds.size.height),
                                            vm_w,
                                            vm_h,
                                        ) {
                                            this.record_vm_click_indicator(
                                                cw_id_rclick.clone(),
                                                local_x,
                                                local_y,
                                                false,
                                                cx,
                                            );
                                            this.trigger_send_cloud_vm_input(
                                                cw_id_rclick.clone(),
                                                CloudVmInputPayload::right_click(vx, vy),
                                                cx,
                                            );
                                        }
                                    }
                                    cx.notify();
                                }),
                            )
                            .on_scroll_wheel(cx.listener(
                                move |this, ev: &ScrollWheelEvent, _window, cx| {
                                    this.state.right_panel_takeover = true;
                                    if let Some(bounds) = *bounds_for_scroll.borrow() {
                                        let local_x = f32::from(ev.position.x - bounds.left());
                                        let local_y = f32::from(ev.position.y - bounds.top());
                                        let dy = match ev.delta {
                                            ScrollDelta::Lines(pt) => {
                                                (-pt.y * 3.0).round().clamp(-30.0, 30.0) as i32
                                            }
                                            ScrollDelta::Pixels(pt) => (-f32::from(pt.y) / 15.0)
                                                .round()
                                                .clamp(-30.0, 30.0)
                                                as i32,
                                        };
                                        if dy != 0 {
                                            if let Some((vx, vy)) = scale_screen_pointer_contain(
                                                local_x,
                                                local_y,
                                                f32::from(bounds.size.width),
                                                f32::from(bounds.size.height),
                                                vm_w,
                                                vm_h,
                                            ) {
                                                this.trigger_send_cloud_vm_input(
                                                    cw_id_scroll.clone(),
                                                    CloudVmInputPayload::scroll(vx, vy, dy),
                                                    cx,
                                                );
                                            }
                                        }
                                    }
                                },
                            ))
                            .on_key_down(cx.listener(
                                move |this, ev: &KeyDownEvent, _window, cx| {
                                    if !this.state.right_panel_takeover {
                                        return;
                                    }
                                    let ks = &ev.keystroke;
                                    if let Some(payload) = map_gpui_key_to_vm_input(
                                        &ks.key,
                                        ks.key_char.as_deref(),
                                        ks.modifiers.control,
                                        ks.modifiers.platform,
                                    ) {
                                        cx.stop_propagation();
                                        this.trigger_send_cloud_vm_input(
                                            cw_id_key.clone(),
                                            payload,
                                            cx,
                                        );
                                    }
                                },
                            ))
                            .child(if let Some(frame) = frame_opt {
                                img(frame)
                                    .size_full()
                                    .object_fit(ObjectFit::Contain)
                                    .into_any_element()
                            } else {
                                div()
                                    .size_full()
                                    .p_4()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(0xE6EEF9))
                                            .text_center()
                                            .child(if screen_loading {
                                                "Connecting to live Chromium display…".to_string()
                                            } else if let Some(err) = screen_err {
                                                err
                                            } else {
                                                format!(
                                                    "Isolated microVM awake ({cloud_region}). Ready to display Chromium or terminal."
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("bot-panel-load-screen-btn")
                                            .px_3()
                                            .py_1()
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.accent)
                                            .text_color(theme.accent_ink)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.trigger_fetch_cloud_vm_screen(
                                                    cw_id_load_btn.clone(),
                                                    false,
                                                    cx,
                                                );
                                                this.ensure_cloud_vm_screen_poll(
                                                    cw_id_load_btn.clone(),
                                                    cx,
                                                );
                                            }))
                                            .child("Load live screen"),
                                    )
                                    .into_any_element()
                            })
                            // Invisible bounds tracker for pixel-exact Take over click/scroll mapping
                            .child(
                                canvas(
                                    move |bounds, _window, _cx| {
                                        *bounds_slot.borrow_mut() = Some(bounds);
                                    },
                                    |_bounds, _, _window, _cx| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .when_some(click_ring, |el, (cx_px, cy_px)| {
                                el.child(
                                    div()
                                        .absolute()
                                        .left(px((cx_px - 10.0).max(0.0)))
                                        .top(px((cy_px - 10.0).max(0.0)))
                                        .size(px(20.0))
                                        .rounded_full()
                                        .border_2()
                                        .border_color(rgb(0x10B981))
                                        .bg(rgba(0x10B98133)),
                                )
                            })
                            .when_some(in_flight_label, |el, label| {
                                el.child(
                                    div()
                                        .absolute()
                                        .bottom_1p5()
                                        .right_2()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(rgba(0x10141ee0))
                                        .border_1()
                                        .border_color(rgb(0x10B981))
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(0xA7F3D0))
                                        .child(label),
                                )
                            })
                            .when(takeover, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .top_2()
                                        .left_2()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(rgba(0x10141ed8))
                                        .border_1()
                                        .border_color(theme.accent)
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xE6EEF9))
                                        .child("Take over · Click & type"),
                                )
                            })
                            .child(render_floating_viewport_fullscreen_btn(
                                "bot-panel-viewport-fullscreen",
                                true,
                                theme,
                                cx,
                            ))
                            .when_some(screen_title, |el, title| {
                                el.child(
                                    div()
                                        .absolute()
                                        .bottom_1p5()
                                        .left_2()
                                        .max_w(px(260.0))
                                        .truncate()
                                        .px_2()
                                        .py(px(1.5))
                                        .rounded_md()
                                        .bg(rgba(0x0b0e14c8))
                                        .text_size(px(10.0))
                                        .text_color(rgb(0xCFD8E8))
                                        .child(title),
                                )
                            }),
                    )
                    .into_any_element()
            } else if has_live_surface {
                let active_headline = if is_carrying_turn {
                    format!("{cw_name} is executing the current turn")
                } else if let Some(ref h) = latest_handoff {
                    format!("{} -> {}", h.from_bot_name, h.to_name)
                } else if is_cloud && cloud_awake {
                    format!("Isolated microVM awake ({cloud_region})")
                } else if vm_running {
                    format!("VM active on {}", placement.label)
                } else {
                    format!("Recent activity on {}", placement.label)
                };
                let active_detail = if is_carrying_turn {
                    state
                        .carried_work
                        .iter()
                        .find(|w| w.kind == "turn")
                        .and_then(|w| w.label.clone())
                        .unwrap_or_else(|| "Running tools and reasoning...".into())
                } else if let Some(ref h) = latest_handoff {
                    h.summary.clone()
                } else if let Some(ref out) = vm_out_snippet {
                    out.clone()
                } else if is_cloud && cloud_awake {
                    format!(
                        "Isolated Linux microVM running in Eigna Cloud ({cloud_region}). Click Test VM to run a live check or Pause to sleep at $0/sec."
                    )
                } else if let Some(ref snip) = latest_reply_snippet {
                    snip.clone()
                } else {
                    format!("Isolated workspace ready at {ws_path}")
                };

                div()
                    .w_full()
                    .min_h(px(176.0))
                    .p_3p5()
                    .bg(theme.surface_1)
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().size(px(8.0)).rounded_full().bg(
                                        if is_carrying_turn || vm_running {
                                            theme.ok_ink
                                        } else {
                                            theme.info_ink
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child(active_headline),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(1.5))
                                            .rounded_full()
                                            .bg(if takeover {
                                                theme.info_bg
                                            } else if is_cloud && cloud_awake {
                                                theme.ok_bg
                                            } else {
                                                theme.surface_2
                                            })
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if takeover {
                                                theme.info_ink
                                            } else if is_cloud && cloud_awake {
                                                theme.ok_ink
                                            } else {
                                                theme.muted
                                            })
                                            .child(if takeover {
                                                "Manual control"
                                            } else if is_carrying_turn {
                                                "Live"
                                            } else if is_cloud && cloud_awake {
                                                "Awake"
                                            } else {
                                                "Synced"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("bot-panel-preview-viewport-fullscreen")
                                            .size(px(24.0))
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.canvas)
                                            .border_1()
                                            .border_color(theme.line_strong)
                                            .hover(|s| {
                                                s.bg(theme.surface_3).border_color(theme.accent)
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .on_click(cx.listener(|this, _ev, window, cx| {
                                                this.state.right_panel_tab = BotPanelTab::Screen;
                                                this.state.vm_modal_expanded = true;
                                                this.state.right_panel_takeover = true;
                                                this.vm_screen_focus.focus(window);
                                                cx.notify();
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/maximize-2.svg")
                                                    .size(px(12.5))
                                                    .text_color(theme.ink),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .p_2p5()
                            .rounded(px(10.0))
                            .bg(theme.canvas)
                            .border_1()
                            .border_color(theme.hairline_subtle)
                            .font_family(ui_mono_font_family())
                            .text_size(px(11.0))
                            .line_height(px(16.0))
                            .text_color(theme.soft)
                            .child(active_detail),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(10.5))
                                    .text_color(theme.muted)
                                    .child(ws_path.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .when(is_cloud && cloud_awake, |el| {
                                        el.child(render_pause_cloud_vm_button(
                                            "bot-panel-cloud-pause-btn",
                                            true,
                                            cw_id.clone(),
                                            theme,
                                            cx,
                                        ))
                                    })
                                    .child(render_test_vm_button(
                                        "bot-panel-screen-check-btn",
                                        "Test VM",
                                        true,
                                        test_vm_enabled,
                                        is_cloud,
                                        cw_id.clone(),
                                        theme,
                                        cx,
                                    )),
                            ),
                    )
                    .into_any_element()
            } else {
                div()
                    .relative()
                    .w_full()
                    .min_h(px(184.0))
                    .p_5()
                    .bg(theme.surface_1)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2p5()
                    .child(render_floating_viewport_fullscreen_btn(
                        "bot-panel-idle-viewport-fullscreen",
                        false,
                        theme,
                        cx,
                    ))
                    .child(
                        div()
                            .size(px(56.0))
                            .rounded_full()
                            .overflow_hidden()
                            .border_1()
                            .border_color(theme.line)
                            .child(
                                img(bot_avatar_img.clone())
                                    .size_full()
                                    .rounded_full()
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.ink)
                            .text_center()
                            .child(if is_cloud {
                                "Asleep in Eigna Cloud ($0/sec)".to_string()
                            } else {
                                format!("Ready on {}", placement.label)
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .line_height(px(17.0))
                            .text_color(theme.muted)
                            .text_center()
                            .child(if is_cloud {
                                format!(
                                    "{cw_name}'s isolated Cloud microVM is scaled to zero ($0/sec). Click Wake now or Test VM to boot it on demand."
                                )
                            } else {
                                format!(
                                    "When a task needs a browser, terminal or files, {cw_name} works here and you can watch every step."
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
                                    .id("bot-panel-idle-wake-btn")
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if is_cloud {
                                            this.trigger_wake_cloud_vm(cw_id_wake_idle.clone(), cx);
                                        } else {
                                            this.trigger_wake_shared_vm(cx);
                                        }
                                    }))
                                    .child("Wake now"),
                            )
                            .child(render_test_vm_button(
                                "bot-panel-idle-test-btn",
                                "Test VM",
                                false,
                                test_vm_enabled,
                                is_cloud,
                                cw_id.clone(),
                                theme,
                                cx,
                            )),
                    )
                    .into_any_element()
            };

            let control_strip = div()
                .w_full()
                .px_3()
                .py_2()
                .bg(theme.surface_2)
                .border_t_1()
                .border_color(theme.hairline_subtle)
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.5))
                        .text_color(theme.soft)
                        .child(if is_cloud && !cloud_awake {
                            "Standing by in Eigna Cloud ($0/sec).".to_string()
                        } else if !has_live_surface {
                            format!("Standing by on {}.", placement.label)
                        } else if takeover {
                            "You have control.".to_string()
                        } else if is_cloud && cloud_awake {
                            format!("Awake in Eigna Cloud ({cloud_region}) · auto-pauses idle.")
                        } else {
                            format!("{cw_name} has control.")
                        }),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(render_vm_fullscreen_pill(
                            "bot-panel-ctl-fullscreen-btn",
                            false,
                            theme,
                            cx,
                        ))
                        .child(if has_live_surface {
                            div()
                                .id("bot-panel-takeover-btn")
                                .flex_shrink_0()
                                .px_2p5()
                                .py(px(3.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if takeover { theme.accent } else { theme.canvas })
                                .border_1()
                                .border_color(if takeover {
                                    theme.accent
                                } else {
                                    theme.line_strong
                                })
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if takeover {
                                    theme.accent_ink
                                } else {
                                    theme.ink
                                })
                                .on_click(cx.listener(|this, _ev, window, cx| {
                                    this.state.right_panel_takeover =
                                        !this.state.right_panel_takeover;
                                    if this.state.right_panel_takeover {
                                        this.vm_screen_focus.focus(window);
                                    }
                                    this.state.status_banner = Some(
                                        if this.state.right_panel_takeover {
                                            "You have control. Click or type directly on the live microVM screen."
                                                .into()
                                        } else {
                                            "Returned control to the Bot.".into()
                                        },
                                    );
                                    cx.notify();
                                }))
                                .child(if takeover { "Give back" } else { "Take over" })
                                .into_any_element()
                        } else {
                            div()
                                .id("bot-panel-ctl-wake-btn")
                                .flex_shrink_0()
                                .px_2p5()
                                .py(px(3.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.canvas)
                                .border_1()
                                .border_color(theme.line_strong)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    if is_cloud {
                                        this.trigger_wake_cloud_vm(cw_id_wake_ctl.clone(), cx);
                                    } else {
                                        this.trigger_wake_shared_vm(cx);
                                    }
                                }))
                                .child("Wake now")
                                .into_any_element()
                        }),
                );

            let pending_approvals = state.pending_approvals_for_conversation(conv_id);
            let approval_cards: Vec<_> = pending_approvals
                .into_iter()
                .map(|item| {
                    let approve_id = item.id.clone();
                    let deny_id = item.id.clone();
                    div()
                        .p_3()
                        .rounded(px(12.0))
                        .bg(theme.warn_bg)
                        .border_1()
                        .border_color(theme.warn_ink)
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
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(item.title.clone()),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(1.5))
                                        .rounded_full()
                                        .bg(theme.canvas)
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.warn_ink)
                                        .child("Approval"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .line_height(px(16.0))
                                .text_color(theme.soft)
                                .child(item.detail.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "panel-approve-{}",
                                            item.id
                                        )))
                                        .px_3()
                                        .py(px(4.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            apply_approval_decision(
                                                &mut this.state,
                                                &approve_id,
                                                true,
                                            );
                                            this.persist_state();
                                            cx.notify();
                                        }))
                                        .child("Allow once"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("panel-deny-{}", item.id)))
                                        .px_3()
                                        .py(px(4.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .text_color(theme.ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            apply_approval_decision(
                                                &mut this.state,
                                                &deny_id,
                                                false,
                                            );
                                            this.persist_state();
                                            cx.notify();
                                        }))
                                        .child("Deny"),
                                ),
                        )
                })
                .collect();

            let activity_steps = build_activity_timeline(state, conv_id);
            let activity_rows: Vec<_> = activity_steps
                .into_iter()
                .map(|step| {
                    let dot_color: Rgba = match step.state {
                        ActivityStepState::Running => theme.info_ink,
                        ActivityStepState::Waiting => theme.warn_ink,
                        ActivityStepState::Recorded => theme.ok_ink,
                        ActivityStepState::Blocked => theme.danger_ink,
                    };
                    div()
                        .w_full()
                        .py_1p5()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_start()
                                .gap_2()
                                .child(
                                    div()
                                        .mt(px(5.0))
                                        .size(px(6.5))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(dot_color),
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
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(step.title),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(theme.muted)
                                                .child(step.detail),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .font_family(ui_mono_font_family())
                                .text_size(px(10.5))
                                .text_color(theme.ink_faint)
                                .child(step.time),
                        )
                })
                .collect();

            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3p5()
                // Live screen frame
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .rounded(px(14.0))
                        .overflow_hidden()
                        .bg(theme.canvas)
                        .border_1()
                        .border_color(if takeover { theme.accent } else { theme.line })
                        .flex()
                        .flex_col()
                        // Window chrome bar (full-width editable Chromium URL bar when Cloud VM is awake)
                        .child(if is_cloud && cloud_awake {
                            let cw_id_go = cw_id.clone();
                            div()
                                .w_full()
                                .min_w_0()
                                .px_2()
                                .py_1p5()
                                .bg(theme.surface_2)
                                .border_b_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .pl_1p5()
                                        .pr_1()
                                        .py(px(2.0))
                                        .rounded_md()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.line)
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .size(px(18.0))
                                                .flex_shrink_0()
                                                .rounded_full()
                                                .overflow_hidden()
                                                .border_1()
                                                .border_color(theme.line)
                                                .child(
                                                    img(bot_avatar_img.clone())
                                                        .size_full()
                                                        .rounded_full()
                                                        .object_fit(ObjectFit::Cover),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .font_family(ui_mono_font_family())
                                                .text_xs()
                                                .child(shell.vm_url_input.clone()),
                                        )
                                        .child(
                                            div()
                                                .id("bot-panel-vm-url-go")
                                                .flex_shrink_0()
                                                .px_2p5()
                                                .py(px(3.5))
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(theme.accent)
                                                .text_color(theme.accent_ink)
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.trigger_navigate_cloud_vm_url(
                                                            cw_id_go.clone(),
                                                            cx,
                                                        );
                                                    },
                                                ))
                                                .child("Go"),
                                        ),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .w_full()
                                .px_3()
                                .py_2()
                                .bg(theme.surface_2)
                                .border_b_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .size(px(20.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .overflow_hidden()
                                        .border_1()
                                        .border_color(theme.line)
                                        .child(
                                            img(bot_avatar_img.clone())
                                                .size_full()
                                                .rounded_full()
                                                .object_fit(ObjectFit::Cover),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(cw_name.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_md()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.hairline_subtle)
                                        .truncate()
                                        .font_family(ui_mono_font_family())
                                        .text_size(px(10.5))
                                        .text_color(theme.muted)
                                        .child(addr_text),
                                )
                                .into_any_element()
                        })
                        .child(viewport)
                        .child(control_strip),
                )
                .children(approval_cards)
                // Activity timeline (Planned -> Running -> Recorded)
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
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child("Activity"),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(theme.muted)
                                        .child("Planned, then recorded"),
                                ),
                        )
                        .child(if activity_rows.is_empty() {
                            div()
                                .py_2()
                                .text_xs()
                                .text_color(theme.muted)
                                .child("No recorded steps in this session yet.")
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .children(activity_rows)
                                .into_any_element()
                        }),
                )
                .into_any_element()
        }
        BotPanelTab::Canvas => crate::views::canvas::render_canvas_panel(shell, theme, cx),
        BotPanelTab::Terminal => {
            if is_cloud {
                let term_session = state
                    .cloud_vm_terminals
                    .get(&cw_id)
                    .cloned()
                    .unwrap_or_default();
                let current_cwd = if term_session.cwd.trim().is_empty() {
                    "/workspace".to_string()
                } else {
                    term_session.cwd.clone()
                };
                let cw_id_term_wake = cw_id.clone();
                let cw_id_clear = cw_id.clone();
                let cw_id_run = cw_id.clone();
                let legacy_snippet = state
                    .cloud_vm_last_output_by_bot
                    .get(&cw_id)
                    .map(|s| sanitize_cloud_vm_output(s.trim()))
                    .filter(|s| !s.is_empty());

                let starter_cmds = ["ls -la", "pwd && python3 --version", "git status"];

                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child("Live terminal"),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .font_family(ui_mono_font_family())
                                            .text_size(px(10.0))
                                            .text_color(theme.muted)
                                            .child(current_cwd.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .when(!term_session.entries.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .id("bot-panel-term-clear")
                                                .px_2()
                                                .py(px(2.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.surface_2)
                                                .border_1()
                                                .border_color(theme.line)
                                                .text_size(px(10.5))
                                                .text_color(theme.soft)
                                                .hover(|s| s.text_color(theme.ink))
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        if let Some(sess) = this
                                                            .state
                                                            .cloud_vm_terminals
                                                            .get_mut(&cw_id_clear)
                                                        {
                                                            sess.clear_output();
                                                        }
                                                        cx.notify();
                                                    },
                                                ))
                                                .child("Clear"),
                                        )
                                    })
                                    .when(cloud_awake, |el| {
                                        el.child(render_pause_cloud_vm_button(
                                            "bot-panel-term-pause-btn",
                                            true,
                                            cw_id.clone(),
                                            theme,
                                            cx,
                                        ))
                                    })
                                    .when(!cloud_awake, |el| {
                                        el.child(
                                            div()
                                                .id("bot-panel-term-wake-btn")
                                                .px_2p5()
                                                .py(px(2.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.accent)
                                                .text_color(theme.accent_ink)
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.trigger_wake_cloud_vm(
                                                            cw_id_term_wake.clone(),
                                                            cx,
                                                        );
                                                    },
                                                ))
                                                .child("Wake now"),
                                        )
                                    }),
                            ),
                    )
                    // Scrollable real monospace terminal output log
                    .child(
                        div()
                            .id("bot-panel-cloud-terminal-log")
                            .w_full()
                            .min_h(px(220.0))
                            .max_h(px(340.0))
                            .overflow_y_scroll()
                            .p_3()
                            .rounded(px(12.0))
                            .bg(theme.sunk)
                            .border_1()
                            .border_color(theme.line)
                            .font_family(ui_mono_font_family())
                            .text_size(px(11.0))
                            .line_height(px(16.5))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when(term_session.entries.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_color(theme.muted)
                                                .child(if cloud_awake {
                                                    format!(
                                                        "eigna:{current_cwd}$ ready. Run a command below or pick a quick check:"
                                                    )
                                                } else {
                                                    "Cloud microVM is asleep ($0/sec). Running a command wakes it automatically."
                                                        .to_string()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .children(starter_cmds.into_iter().enumerate().map(
                                                    |(idx, cmd_str)| {
                                                        let cw_chip = cw_id.clone();
                                                        let cmd_owned = cmd_str.to_string();
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "bot-panel-term-starter-{idx}"
                                                            )))
                                                            .px_2()
                                                            .py(px(3.0))
                                                            .rounded_md()
                                                            .cursor_pointer()
                                                            .bg(theme.canvas)
                                                            .border_1()
                                                            .border_color(theme.line)
                                                            .hover(|s| {
                                                                s.border_color(theme.line_strong)
                                                                    .bg(theme.surface_2)
                                                            })
                                                            .text_size(px(10.5))
                                                            .text_color(theme.ink)
                                                            .on_click(cx.listener(
                                                                move |this, _ev, _window, cx| {
                                                                    this.trigger_run_cloud_vm_terminal_command(
                                                                        cw_chip.clone(),
                                                                        cmd_owned.clone(),
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .child(cmd_str)
                                                    },
                                                )),
                                        )
                                        .when_some(legacy_snippet, |col, snip| {
                                            col.child(
                                                div()
                                                    .pt_1()
                                                    .border_t_1()
                                                    .border_color(theme.hairline_subtle)
                                                    .text_color(theme.soft)
                                                    .child(snip),
                                            )
                                        }),
                                )
                            })
                            .children(term_session.entries.into_iter().map(|entry| {
                                let ok = entry.exit_code == 0;
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child(format!(
                                                "eigna:{}$ {}",
                                                entry.prompt_cwd, entry.command
                                            )),
                                    )
                                    .when(!entry.stdout.trim_end().is_empty(), |col| {
                                        col.child(
                                            div()
                                                .text_color(theme.soft)
                                                .child(entry.stdout.trim_end().to_string()),
                                        )
                                    })
                                    .when(!entry.stderr.trim_end().is_empty(), |col| {
                                        col.child(
                                            div()
                                                .text_color(theme.warn_ink)
                                                .child(entry.stderr.trim_end().to_string()),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(if ok {
                                                theme.ink_faint
                                            } else {
                                                theme.danger_ink
                                            })
                                            .child(format!(
                                                "[exit {} · {} ms]",
                                                entry.exit_code, entry.duration_ms
                                            )),
                                    )
                            }))
                            .when(term_session.running, |el| {
                                el.child(
                                    div()
                                        .text_color(theme.info_ink)
                                        .child("Running in isolated microVM…"),
                                )
                            }),
                    )
                    // Interactive command input bar (Enter executes, Up/Down navigates history)
                    .child(
                        div()
                            .w_full()
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(10.0))
                            .bg(theme.canvas)
                            .border_1()
                            .border_color(theme.line_strong)
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .font_family(ui_mono_font_family())
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted)
                                    .child("$"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(ui_mono_font_family())
                                    .text_xs()
                                    .child(shell.vm_terminal_input.clone()),
                            )
                            .child(
                                div()
                                    .id("bot-panel-term-run-cmd")
                                    .flex_shrink_0()
                                    .px_2p5()
                                    .py(px(3.5))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        let cmd = this.vm_terminal_input.read(cx).text().to_string();
                                        if !cmd.trim().is_empty() {
                                            this.vm_terminal_input.update(cx, |i, cx| i.clear(cx));
                                            this.trigger_run_cloud_vm_terminal_command(
                                                cw_id_run.clone(),
                                                cmd,
                                                cx,
                                            );
                                        }
                                    }))
                                    .child("Run"),
                            ),
                    )
                    .into_any_element()
            } else {
                let term_lines = build_terminal_lines(state, &cw_id, conv_id, &placement.label);
                let local_sess = state
                    .local_vm_terminals
                    .get(&cw_id)
                    .cloned()
                    .unwrap_or_default();
                let cw_id_local_run = cw_id.clone();
                let cw_id_local_clear = cw_id.clone();
                let vault_count = shell.secrets.user_vault_secrets().len();
                div()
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
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child("Live terminal"),
                                    )
                                    .when(vault_count > 0, |el| {
                                        el.child(
                                            div()
                                                .px_2()
                                                .py(px(1.5))
                                                .rounded_full()
                                                .bg(theme.ok_bg)
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ok_ink)
                                                .child(format!("{vault_count} Vault env")),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .when(!local_sess.entries.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .id("bot-panel-local-term-clear")
                                                .px_2()
                                                .py(px(2.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.surface_2)
                                                .border_1()
                                                .border_color(theme.line)
                                                .text_size(px(10.5))
                                                .text_color(theme.soft)
                                                .hover(|s| s.text_color(theme.ink))
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        if let Some(sess) = this
                                                            .state
                                                            .local_vm_terminals
                                                            .get_mut(&cw_id_local_clear)
                                                        {
                                                            sess.clear_output();
                                                        }
                                                        cx.notify();
                                                    },
                                                ))
                                                .child("Clear"),
                                        )
                                    })
                                    .child(render_test_vm_button(
                                        "bot-panel-term-run-check",
                                        "Run VM check",
                                        true,
                                        test_vm_enabled,
                                        false,
                                        cw_id.clone(),
                                        theme,
                                        cx,
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .id("bot-panel-local-terminal-log")
                            .w_full()
                            .min_h(px(220.0))
                            .max_h(px(340.0))
                            .overflow_y_scroll()
                            .p_3()
                            .rounded(px(12.0))
                            .bg(theme.sunk)
                            .border_1()
                            .border_color(theme.line)
                            .font_family(ui_mono_font_family())
                            .text_size(px(11.0))
                            .line_height(px(16.5))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when(local_sess.entries.is_empty(), |el| {
                                el.children(term_lines.into_iter().map(|(is_cmd, text)| {
                                    div()
                                        .text_color(if is_cmd { theme.ink } else { theme.soft })
                                        .font_weight(if is_cmd {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .child(text)
                                }))
                            })
                            .children(local_sess.entries.into_iter().map(|entry| {
                                let ok = entry.exit_code == 0;
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child(format!("$ {}", entry.command)),
                                    )
                                    .when(!entry.stdout.trim_end().is_empty(), |col| {
                                        col.child(
                                            div()
                                                .text_color(theme.soft)
                                                .child(entry.stdout.trim_end().to_string()),
                                        )
                                    })
                                    .when(!entry.stderr.trim_end().is_empty(), |col| {
                                        col.child(
                                            div()
                                                .text_color(theme.warn_ink)
                                                .child(entry.stderr.trim_end().to_string()),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(if ok {
                                                theme.ink_faint
                                            } else {
                                                theme.danger_ink
                                            })
                                            .child(format!(
                                                "[exit {} · {} ms]",
                                                entry.exit_code, entry.duration_ms
                                            )),
                                    )
                            }))
                            .when(local_sess.running, |el| {
                                el.child(
                                    div()
                                        .text_color(theme.info_ink)
                                        .child("Running in Bot workspace…"),
                                )
                            }),
                    )
                    // Local interactive workspace terminal bar (injects User Vault env vars)
                    .child(
                        div()
                            .w_full()
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(10.0))
                            .bg(theme.canvas)
                            .border_1()
                            .border_color(theme.line_strong)
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .font_family(ui_mono_font_family())
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted)
                                    .child("$"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(ui_mono_font_family())
                                    .text_xs()
                                    .child(shell.vm_terminal_input.clone()),
                            )
                            .child(
                                div()
                                    .id("bot-panel-local-term-run-cmd")
                                    .flex_shrink_0()
                                    .px_2p5()
                                    .py(px(3.5))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        let cmd =
                                            this.vm_terminal_input.read(cx).text().to_string();
                                        if !cmd.trim().is_empty() {
                                            this.vm_terminal_input.update(cx, |i, cx| i.clear(cx));
                                            this.trigger_run_local_bot_terminal_command(
                                                cw_id_local_run.clone(),
                                                cmd,
                                                cx,
                                            );
                                        }
                                    }))
                                    .child("Run"),
                            ),
                    )
                    .into_any_element()
            }
        }
        BotPanelTab::Files => {
            if is_cloud {
                let remote_files = shell.vm_files.get(&cw_id);
                let cur_path = remote_files
                    .map(|f| f.path.as_str())
                    .filter(|p| !p.trim().is_empty())
                    .unwrap_or("/workspace")
                    .to_string();
                let parent_path = parent_vm_path(&cur_path);
                let can_go_up = cur_path != "/workspace" && cur_path != "/";
                let cw_id_up = cw_id.clone();
                let cw_id_refresh = cw_id.clone();
                let cw_id_wake_files = cw_id.clone();
                let cur_path_refresh = cur_path.clone();

                let mut entries = remote_files.map(|f| f.entries.clone()).unwrap_or_default();
                entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
                let loading = remote_files.is_some_and(|f| f.loading);
                let files_err = remote_files.and_then(|f| f.last_error.clone());

                let rows: Vec<_> = entries
                    .into_iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let cw_drill = cw_id.clone();
                        let next_path = join_vm_path(&cur_path, &entry.name);
                        let is_dir = entry.is_dir;
                        let meta_label = if is_dir {
                            "Folder".to_string()
                        } else {
                            format_vm_file_size(entry.size)
                        };
                        let row = div()
                            .id(SharedString::from(format!("bot-panel-vm-file-{idx}")))
                            .w_full()
                            .px_3()
                            .py_2()
                            .rounded(px(10.0))
                            .bg(theme.surface_2)
                            .border_1()
                            .border_color(theme.hairline_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .when(is_dir, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.bg(theme.surface_3).border_color(theme.line))
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.trigger_list_cloud_vm_files(
                                            cw_drill.clone(),
                                            Some(next_path.clone()),
                                            cx,
                                        );
                                    }))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        svg()
                                            .path(if is_dir {
                                                "icons/folder.svg"
                                            } else {
                                                "icons/paperclip.svg"
                                            })
                                            .size(px(13.5))
                                            .flex_shrink_0()
                                            .text_color(if is_dir {
                                                theme.info_ink
                                            } else {
                                                theme.muted
                                            }),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .font_weight(if is_dir {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(theme.ink)
                                            .child(entry.name),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(10.5))
                                    .text_color(theme.muted)
                                    .child(meta_label),
                            );
                        row
                    })
                    .collect();

                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child("Files"),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .font_family(ui_mono_font_family())
                                            .text_size(px(10.5))
                                            .text_color(theme.muted)
                                            .child(cur_path.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .when(can_go_up && cloud_awake, |el| {
                                        el.child(
                                            div()
                                                .id("bot-panel-vm-files-up")
                                                .px_2()
                                                .py(px(2.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.surface_2)
                                                .border_1()
                                                .border_color(theme.line)
                                                .hover(|s| s.border_color(theme.line_strong))
                                                .font_family(ui_mono_font_family())
                                                .text_size(px(10.5))
                                                .text_color(theme.ink)
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.trigger_list_cloud_vm_files(
                                                            cw_id_up.clone(),
                                                            Some(parent_path.clone()),
                                                            cx,
                                                        );
                                                    },
                                                ))
                                                .child(".."),
                                        )
                                    })
                                    .when(cloud_awake, |el| {
                                        let cw_id_clear_cloud = cw_id.clone();
                                        el.child(
                                            div()
                                                .id("bot-panel-vm-files-refresh")
                                                .px_2()
                                                .py(px(2.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.surface_2)
                                                .border_1()
                                                .border_color(theme.line)
                                                .hover(|s| s.border_color(theme.line_strong))
                                                .text_size(px(10.5))
                                                .text_color(theme.ink)
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.trigger_list_cloud_vm_files(
                                                            cw_id_refresh.clone(),
                                                            Some(cur_path_refresh.clone()),
                                                            cx,
                                                        );
                                                    },
                                                ))
                                                .child("Refresh"),
                                        )
                                        .child(
                                            div()
                                                .id("bot-panel-vm-files-clear-cloud")
                                                .px_2()
                                                .py(px(2.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.danger_bg)
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.danger_ink)
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.state.confirm_clear_vm_files_bot_id =
                                                            Some(cw_id_clear_cloud.clone());
                                                        cx.notify();
                                                    },
                                                ))
                                                .child("Clear VM files"),
                                        )
                                    }),
                            ),
                    )
                    .child(if !cloud_awake {
                        div()
                            .p_4()
                            .rounded(px(12.0))
                            .bg(theme.surface_2)
                            .border_1()
                            .border_color(theme.hairline_subtle)
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .line_height(px(17.0))
                                    .text_color(theme.muted)
                                    .child("Cloud microVM is asleep ($0/sec). Wake it to browse /workspace files."),
                            )
                            .child(
                                div()
                                    .id("bot-panel-files-wake-btn")
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.trigger_wake_cloud_vm(cw_id_wake_files.clone(), cx);
                                    }))
                                    .child("Wake now"),
                            )
                            .into_any_element()
                    } else if let Some(err) = files_err {
                        div()
                            .p_3()
                            .rounded(px(12.0))
                            .bg(theme.warn_bg)
                            .text_xs()
                            .text_color(theme.warn_ink)
                            .child(err)
                            .into_any_element()
                    } else if loading && rows.is_empty() {
                        div()
                            .p_4()
                            .rounded(px(12.0))
                            .bg(theme.surface_2)
                            .text_xs()
                            .text_color(theme.muted)
                            .child("Loading /workspace files…")
                            .into_any_element()
                    } else if rows.is_empty() {
                        div()
                            .p_4()
                            .rounded(px(12.0))
                            .bg(theme.surface_2)
                            .border_1()
                            .border_color(theme.hairline_subtle)
                            .text_xs()
                            .text_color(theme.muted)
                            .child("This directory is empty.")
                            .into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .children(rows)
                            .into_any_element()
                    })
                    .into_any_element()
            } else {
                let local_ws_dir = bot_workspace_dir(&cw_id).ok();
                let files =
                    extract_panel_files_with_workspace_dir(state, conv_id, local_ws_dir.as_deref());
                let ws_path = state
                    .coworker_workspace_path(&cw_id)
                    .unwrap_or_else(|_| format!("/workspace/{cw_id}"));
                let file_rows: Vec<_> = files
                    .into_iter()
                    .enumerate()
                    .map(|(idx, f)| {
                        let open_url = f.target.clone();
                        let fname_status = f.name.clone();
                        div()
                            .w_full()
                            .px_3()
                            .py_2()
                            .rounded(px(10.0))
                            .bg(theme.surface_2)
                            .border_1()
                            .border_color(theme.hairline_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        svg()
                                            .path("icons/folder.svg")
                                            .size(px(14.0))
                                            .text_color(theme.muted),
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
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.ink)
                                                    .child(f.name),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(10.5))
                                                    .text_color(theme.muted)
                                                    .child(f.note),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("bot-panel-file-open-{idx}")))
                                    .flex_shrink_0()
                                    .px_2()
                                    .py(px(2.5))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.canvas)
                                    .border_1()
                                    .border_color(theme.line)
                                    .hover(|s| s.border_color(theme.line_strong))
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if let Some(ref target) = open_url {
                                            if let Err(err) = open_target(target) {
                                                this.state.status_banner = Some(err);
                                            }
                                        } else {
                                            this.state.status_banner =
                                                Some(format!("File in session: {fname_status}"));
                                        }
                                        cx.notify();
                                    }))
                                    .child("Open"),
                            )
                    })
                    .collect();

                let cw_id_clear_local = cw_id.clone();
                div()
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
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.ink)
                                            .child("Workspace files"),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .font_family(ui_mono_font_family())
                                            .text_size(px(10.0))
                                            .text_color(theme.muted)
                                            .child(ws_path),
                                    ),
                            )
                            .child(
                                div()
                                    .id("bot-panel-vm-files-clear-local")
                                    .flex_shrink_0()
                                    .px_2()
                                    .py(px(2.5))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.danger_bg)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.danger_ink)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.state.confirm_clear_vm_files_bot_id =
                                            Some(cw_id_clear_local.clone());
                                        cx.notify();
                                    }))
                                    .child("Clear VM files"),
                            ),
                    )
                    .child(if file_rows.is_empty() {
                        div()
                            .p_4()
                            .rounded(px(12.0))
                            .bg(theme.surface_2)
                            .border_1()
                            .border_color(theme.hairline_subtle)
                            .text_xs()
                            .line_height(px(18.0))
                            .text_color(theme.muted)
                            .child(format!(
                                "Files created, modified, or attached in {cw_name}'s session appear here."
                            ))
                            .into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .children(file_rows)
                            .into_any_element()
                    })
                    .into_any_element()
            }
        }
        BotPanelTab::SubBots => {
            let vm_kind_label = if is_cloud { "Cloud VM" } else { "Local VM" };
            let shared_banner_text = crate::i18n::t_fmt(
                lang,
                "botPanel.subBots.sharedVmBanner",
                &[("bot", &cw_name), ("vm", vm_kind_label)],
            );
            let shared_vm_chip = crate::i18n::t(lang, "botPanel.subBots.sharedVmChip");
            let inspect_label = crate::i18n::t(lang, "botPanel.subBots.inspect");
            let hide_label = crate::i18n::t(lang, "botPanel.subBots.hideTranscript");
            let remove_label = crate::i18n::t(lang, "common.remove");
            let no_msgs_label = crate::i18n::t(lang, "botPanel.subBots.noMessagesYet");

            let sub_cards: Vec<AnyElement> = sub_bots_list
                .iter()
                .map(|sub| {
                    let sub_id = sub.id.clone();
                    let sub_id_inspect = sub.id.clone();
                    let sub_id_remove = sub.id.clone();
                    let sub_img = image_for_coworker(&state.company, sub);
                    let model_label = state.coworker_picker_model_label(&sub.id);
                    let is_expanded = state.expanded_sub_bot_ids.contains(&sub.id);
                    let (st_label, st_bg, st_ink, st_dot) = match sub.status.as_str() {
                        "working" => (
                            crate::i18n::t(lang, "botPanel.subBots.working"),
                            theme.warn_bg,
                            theme.warn_ink,
                            true,
                        ),
                        "error" => (
                            crate::i18n::t(lang, "botPanel.subBots.error"),
                            theme.danger_bg,
                            theme.danger_ink,
                            false,
                        ),
                        _ => (
                            crate::i18n::t(lang, "botPanel.subBots.idle"),
                            theme.ok_bg,
                            theme.ok_ink,
                            false,
                        ),
                    };

                    let task_snippet = sub
                        .system_prompt
                        .as_deref()
                        .or_else(|| sub.responsibilities.first().map(String::as_str))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| {
                            let flat: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
                            if flat.chars().count() > 140 {
                                format!("{}…", flat.chars().take(139).collect::<String>())
                            } else {
                                flat
                            }
                        });

                    let sub_conv = state
                        .conversations
                        .iter()
                        .find(|c| c.coworker_id == sub.id && c.group_id.is_none());
                    let sub_messages: Vec<&crate::api::ChatMessage> = sub_conv
                        .map(|c| state.messages_for(&c.id).iter().collect())
                        .unwrap_or_default();
                    let latest_reply_snippet = sub_messages
                        .iter()
                        .rev()
                        .find(|m| m.role == "assistant")
                        .and_then(|m| {
                            let (clean, _) = crate::bot_spawner::sanitize_assistant_turn_output(
                                &m.content,
                                m.reasoning_content.clone(),
                            );
                            let flat: String =
                                clean.split_whitespace().collect::<Vec<_>>().join(" ");
                            if flat.is_empty() {
                                None
                            } else if flat.chars().count() > 160 {
                                Some(format!("{}…", flat.chars().take(159).collect::<String>()))
                            } else {
                                Some(flat)
                            }
                        });

                    let transcript_rows: Vec<AnyElement> = if is_expanded {
                        if sub_messages.is_empty() {
                            vec![div()
                                .text_size(px(11.0))
                                .text_color(theme.muted)
                                .child(no_msgs_label)
                                .into_any_element()]
                        } else {
                            sub_messages
                                .iter()
                                .rev()
                                .take(6)
                                .rev()
                                .map(|m| {
                                    let is_task = m.role == "user";
                                    let (clean_body, _) = if is_task {
                                        (m.content.trim().to_string(), None)
                                    } else {
                                        crate::bot_spawner::sanitize_assistant_turn_output(
                                            &m.content,
                                            m.reasoning_content.clone(),
                                        )
                                    };
                                    let shown: String = if clean_body.chars().count() > 420 {
                                        format!(
                                            "{}…",
                                            clean_body.chars().take(419).collect::<String>()
                                        )
                                    } else {
                                        clean_body
                                    };
                                    div()
                                        .w_full()
                                        .p_2()
                                        .rounded(px(8.0))
                                        .bg(if is_task {
                                            theme.surface_1
                                        } else {
                                            theme.canvas
                                        })
                                        .border_1()
                                        .border_color(theme.hairline_subtle)
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_size(px(10.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(if is_task {
                                                            theme.info_ink
                                                        } else {
                                                            theme.ink
                                                        })
                                                        .child(if is_task {
                                                            "Assigned task".to_string()
                                                        } else {
                                                            sub.name.clone()
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(9.5))
                                                        .text_color(theme.muted)
                                                        .child(m.timestamp.clone()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .line_height(px(16.0))
                                                .text_color(theme.soft)
                                                .child(shown),
                                        )
                                        .into_any_element()
                                })
                                .collect()
                        }
                    } else {
                        Vec::new()
                    };

                    div()
                        .id(SharedString::from(format!("sub-bot-card-{sub_id}")))
                        .w_full()
                        .p_3()
                        .rounded(px(12.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .flex()
                        .flex_col()
                        .gap_2()
                        // Row 1: Avatar + Name + Role + Live Status
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .size(px(30.0))
                                                .flex_shrink_0()
                                                .rounded_full()
                                                .overflow_hidden()
                                                .bg(theme.sunk)
                                                .border_1()
                                                .border_color(theme.line)
                                                .child(
                                                    img(sub_img)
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
                                                        .child(sub.name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_size(px(10.5))
                                                        .text_color(theme.muted)
                                                        .child(sub.role.clone()),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(st_bg)
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(st_ink)
                                        .when(st_dot, |el| {
                                            el.child(div().size(px(5.0)).rounded_full().bg(st_ink))
                                        })
                                        .child(st_label),
                                ),
                        )
                        // Row 2: Model/Harness badge + Shared VM chip
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1p5()
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(1.5))
                                        .rounded_full()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.hairline_subtle)
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.soft)
                                        .child(model_label),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(1.5))
                                        .rounded_full()
                                        .bg(theme.info_bg)
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.info_ink)
                                        .child(shared_vm_chip),
                                ),
                        )
                        // Row 3: Assigned task & latest cleaned response snippet
                        .when_some(task_snippet, |el, task| {
                            el.child(
                                div()
                                    .text_size(px(11.0))
                                    .line_height(px(16.0))
                                    .text_color(theme.soft)
                                    .child(task),
                            )
                        })
                        .when_some(latest_reply_snippet, |el, snippet| {
                            el.child(
                                div()
                                    .w_full()
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded(px(8.0))
                                    .bg(theme.canvas)
                                    .border_1()
                                    .border_color(theme.hairline_subtle)
                                    .text_size(px(11.0))
                                    .line_height(px(16.0))
                                    .text_color(theme.ink)
                                    .child(snippet),
                            )
                        })
                        // Row 4: Inspect + Remove actions
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .pt_1()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("sub-bot-inspect-{sub_id}")))
                                        .px_2p5()
                                        .py(px(3.5))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .hover(|s| s.bg(theme.surface_3))
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.state.toggle_sub_bot_expanded(&sub_id_inspect);
                                            cx.notify();
                                        }))
                                        .child(if is_expanded {
                                            hide_label
                                        } else {
                                            inspect_label
                                        }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("sub-bot-remove-{sub_id}")))
                                        .px_2p5()
                                        .py(px(3.5))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.danger_bg)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.danger_ink)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.delete_bot_and_cleanup(&sub_id_remove, cx);
                                        }))
                                        .child(remove_label),
                                ),
                        )
                        // Inline transcript drawer when Inspect is toggled open
                        .when(is_expanded, |el| {
                            el.child(
                                div()
                                    .w_full()
                                    .pt_1()
                                    .border_t_1()
                                    .border_color(theme.hairline_subtle)
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .children(transcript_rows),
                            )
                        })
                        .into_any_element()
                })
                .collect();

            div()
                .flex()
                .flex_col()
                .gap_3()
                // Shared VM Banner card
                .child(
                    div()
                        .w_full()
                        .p_3()
                        .rounded(px(12.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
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
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            svg()
                                                .path("icons/bot.svg")
                                                .size(px(13.5))
                                                .text_color(theme.ink),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(crate::i18n::t(
                                                    lang,
                                                    "botPanel.subBots.title",
                                                )),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py(px(1.0))
                                                .rounded_full()
                                                .bg(theme.canvas)
                                                .border_1()
                                                .border_color(theme.line)
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.soft)
                                                .child(sub_bots_count.to_string()),
                                        ),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(1.5))
                                        .rounded_full()
                                        .bg(theme.info_bg)
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.info_ink)
                                        .child(shared_vm_chip),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .line_height(px(16.0))
                                .text_color(theme.muted)
                                .child(shared_banner_text),
                        ),
                )
                .child(if sub_cards.is_empty() {
                    div()
                        .w_full()
                        .p_4()
                        .rounded(px(12.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(crate::i18n::t(lang, "botPanel.subBots.emptyTitle")),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .line_height(px(16.5))
                                .text_color(theme.muted)
                                .child(crate::i18n::t(lang, "botPanel.subBots.emptyBody")),
                        )
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .children(sub_cards)
                        .into_any_element()
                })
                .into_any_element()
        }
        BotPanelTab::Vault => render_user_vault_panel(shell, theme, "bot-panel-vault", cx),
        BotPanelTab::Routines => {
            let (target_name, target_scope, scoped_routines, scoped_runs) =
                if let Some(group) = active_group {
                    (
                        group.name.clone(),
                        RoutineTargetScope::Group(group.id.clone()),
                        state.routines_for_group(&group.id),
                        state.runs_for_group(&group.id),
                    )
                } else {
                    (
                        cw_name.clone(),
                        RoutineTargetScope::Bot(cw_id.clone()),
                        state.routines_for_bot(&cw_id),
                        state.runs_for_bot(&cw_id),
                    )
                };
            let count = scoped_routines.len();
            let scope_for_add = target_scope.clone();
            let draft_cloud_on = state.routine_draft_run_when_offline;

            let preset_chips: Vec<_> = PANEL_ROUTINE_CADENCE_PRESETS
                .iter()
                .enumerate()
                .map(|(idx, (chip_label, prefix, default_sentence))| {
                    let prefix_str = (*prefix).to_string();
                    let default_str = (*default_sentence).to_string();
                    let current_lc = state.routine_draft_input.to_ascii_lowercase();
                    let active_chip = current_lc.starts_with(&prefix_str.to_ascii_lowercase());
                    div()
                        .id(SharedString::from(format!("panel-routine-preset-{idx}")))
                        .px_2()
                        .py(px(3.0))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(if active_chip {
                            theme.accent
                        } else {
                            theme.canvas
                        })
                        .border_1()
                        .border_color(if active_chip {
                            theme.accent
                        } else {
                            theme.line
                        })
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if active_chip {
                            theme.accent_ink
                        } else {
                            theme.soft
                        })
                        .hover(|s| {
                            if active_chip {
                                s
                            } else {
                                s.bg(theme.surface_3).text_color(theme.ink)
                            }
                        })
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            let cur = this.routine_input.read(cx).text().to_string();
                            let next = apply_cadence_preset(&cur, &prefix_str, &default_str);
                            this.state.routine_draft_input = next.clone();
                            this.state.set_routine_reading(None);
                            this.routine_input
                                .update(cx, |i, cx| i.set_text(next.clone(), cx));
                            cx.notify();
                        }))
                        .child(*chip_label)
                })
                .collect();

            let inline_feedback: Option<AnyElement> =
                state.routine_reading.as_ref().and_then(|reading| match reading {
                    RoutineReading::NeedsMore { missing, .. } => Some(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(8.0))
                            .bg(theme.warn_bg)
                            .text_size(px(11.0))
                            .text_color(theme.warn_ink)
                            .child(format!("Add a schedule: {missing}"))
                            .into_any_element(),
                    ),
                    RoutineReading::Refused { detail, fix } => Some(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(8.0))
                            .bg(theme.danger_bg)
                            .text_size(px(11.0))
                            .text_color(theme.danger_ink)
                            .child(match fix {
                                Some(hint) => format!("{detail} {hint}"),
                                None => detail.clone(),
                            })
                            .into_any_element(),
                    ),
                    RoutineReading::NotRoutine => Some(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(8.0))
                            .bg(theme.sunk)
                            .text_size(px(11.0))
                            .text_color(theme.soft)
                            .child("Include a schedule like \"Every 30 minutes\" or pick a preset above.")
                            .into_any_element(),
                    ),
                    RoutineReading::Ready { .. } => None,
                });

            let routine_cards: Vec<_> = scoped_routines
                .into_iter()
                .map(|rtn| {
                    let title = rtn.title.clone().unwrap_or_else(|| rtn.instruction.clone());
                    let enabled = rtn.enabled;
                    let cloud_247 = rtn.run_when_offline;
                    let rtn_id_run = rtn.id.clone();
                    let rtn_id_toggle = rtn.id.clone();
                    let rtn_id_cloud = rtn.id.clone();
                    let rtn_id_del = rtn.id.clone();
                    let last_run_line = match rtn.last_run.as_ref() {
                        Some(lr) => {
                            let status = lr.status.as_deref().unwrap_or("ran");
                            let at = lr.at.as_deref().unwrap_or("recently");
                            format!("Last run: {at} ({status})")
                        }
                        None => "Not run yet".into(),
                    };
                    let last_summary = rtn
                        .last_summary
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                    let show_instruction =
                        !rtn.instruction.trim().eq_ignore_ascii_case(title.trim());

                    div()
                        .w_full()
                        .p_3()
                        .rounded(px(12.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(if enabled {
                            theme.line
                        } else {
                            theme.hairline_subtle
                        })
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .flex_shrink_0()
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "panel-cloud-routine-{}",
                                                    rtn.id
                                                )))
                                                .px_2()
                                                .py(px(1.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(if cloud_247 {
                                                    theme.info_bg
                                                } else {
                                                    theme.sunk
                                                })
                                                .border_1()
                                                .border_color(if cloud_247 {
                                                    theme.info_ink
                                                } else {
                                                    theme.hairline_subtle
                                                })
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if cloud_247 {
                                                    theme.info_ink
                                                } else {
                                                    theme.muted
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _ev, _window, cx| {
                                                        this.toggle_routine_cloud_sync(
                                                            rtn_id_cloud.clone(),
                                                            cx,
                                                        );
                                                    },
                                                ))
                                                .child(if cloud_247 {
                                                    "24/7 Cloud"
                                                } else {
                                                    "Local only"
                                                }),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(1.5))
                                                .rounded_full()
                                                .bg(if enabled { theme.ok_bg } else { theme.sunk })
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if enabled {
                                                    theme.ok_ink
                                                } else {
                                                    theme.muted
                                                })
                                                .child(if enabled { "Active" } else { "Paused" }),
                                        ),
                                ),
                        )
                        .when(show_instruction, |el| {
                            el.child(
                                div()
                                    .text_size(px(11.0))
                                    .line_height(px(15.5))
                                    .text_color(theme.soft)
                                    .child(rtn.instruction.clone()),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1p5()
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.hairline_subtle)
                                        .font_family(ui_mono_font_family())
                                        .text_size(px(10.0))
                                        .text_color(theme.soft)
                                        .child(rtn.schedule.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(theme.muted)
                                        .child(last_run_line),
                                ),
                        )
                        .when_some(last_summary, |el, summary| {
                            el.child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded(px(7.0))
                                    .bg(theme.canvas)
                                    .text_size(px(10.5))
                                    .line_height(px(14.5))
                                    .text_color(theme.soft)
                                    .child(summary),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .pt_0p5()
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "panel-run-routine-{}",
                                            rtn.id
                                        )))
                                        .px_2p5()
                                        .py(px(4.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.run_routine_now(rtn_id_run.clone(), cx);
                                        }))
                                        .child("Run now"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "panel-toggle-routine-{}",
                                            rtn.id
                                        )))
                                        .px_2p5()
                                        .py(px(4.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.line)
                                        .hover(|s| s.bg(theme.surface_3))
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            if let Some(now_on) =
                                                this.state.toggle_routine_enabled(&rtn_id_toggle)
                                            {
                                                this.persist_state();
                                                this.trigger_sync_single_cloud_routine(
                                                    rtn_id_toggle.clone(),
                                                    cx,
                                                );
                                                this.trigger_push_bots_sync(cx);
                                                this.state.status_banner = Some(if now_on {
                                                    "Routine enabled.".into()
                                                } else {
                                                    "Routine paused.".into()
                                                });
                                                cx.notify();
                                            }
                                        }))
                                        .child(if enabled { "Pause" } else { "Enable" }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "panel-delete-routine-{}",
                                            rtn.id
                                        )))
                                        .px_2p5()
                                        .py(px(4.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.danger_bg)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.danger_ink)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            delete_routine_by_id(&mut this.state, &rtn_id_del);
                                            this.persist_state();
                                            this.trigger_delete_cloud_routine(
                                                rtn_id_del.clone(),
                                                cx,
                                            );
                                            this.trigger_push_bots_sync(cx);
                                            cx.notify();
                                        }))
                                        .child("Delete"),
                                ),
                        )
                })
                .collect();

            div()
                .flex()
                .flex_col()
                .gap_3()
                // Header: Routines for {Bot or Group name} + count pill
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(format!("Routines for {target_name}")),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .px_2()
                                .py(px(1.5))
                                .rounded_full()
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line)
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .child(format!(
                                    "{count} {}",
                                    if count == 1 { "routine" } else { "routines" }
                                )),
                        ),
                )
                // Quick creator card
                .child(
                    div()
                        .p_3()
                        .rounded(px(12.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(shell.routine_input.clone())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1p5()
                                .children(preset_chips),
                        )
                        .when_some(inline_feedback, |el, banner| el.child(banner))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .pt_0p5()
                                .child(
                                    div()
                                        .id("bot-panel-routine-cloud-toggle")
                                        .px_2p5()
                                        .py(px(4.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(if draft_cloud_on {
                                            theme.info_bg
                                        } else {
                                            theme.canvas
                                        })
                                        .border_1()
                                        .border_color(if draft_cloud_on {
                                            theme.info_ink
                                        } else {
                                            theme.line
                                        })
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if draft_cloud_on {
                                            theme.info_ink
                                        } else {
                                            theme.soft
                                        })
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.routine_draft_run_when_offline =
                                                !this.state.routine_draft_run_when_offline;
                                            cx.notify();
                                        }))
                                        .child(if draft_cloud_on {
                                            "24/7 Cloud: On"
                                        } else {
                                            "24/7 Cloud: Off"
                                        }),
                                )
                                .child(
                                    div()
                                        .id("bot-panel-add-routine-btn")
                                        .px_3()
                                        .py(px(5.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            let raw = this.routine_input.read(cx).text().to_string();
                                            this.state.routine_draft_input = raw.clone();
                                            let reading = read_routine_sentence_offline(&raw);
                                            match reading {
                                                RoutineReading::Ready { draft } => {
                                                    let created = create_routine_for_target(
                                                        &mut this.state,
                                                        &draft,
                                                        scope_for_add.clone(),
                                                    );
                                                    this.routine_input
                                                        .update(cx, |i, cx| i.clear(cx));
                                                    this.persist_state();
                                                    if created.run_when_offline {
                                                        this.trigger_sync_single_cloud_routine(
                                                            created.id,
                                                            cx,
                                                        );
                                                    }
                                                    this.trigger_push_bots_sync(cx);
                                                }
                                                other => {
                                                    this.state.set_routine_reading(Some(other));
                                                }
                                            }
                                            cx.notify();
                                        }))
                                        .child("Add routine"),
                                ),
                        ),
                )
                // Scoped routine list
                .child(if routine_cards.is_empty() {
                    div()
                        .p_3p5()
                        .rounded(px(12.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .text_xs()
                        .text_color(theme.muted)
                        .child(format!(
                            "No routines for {target_name} yet. Pick a cadence preset above to add one."
                        ))
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(routine_cards)
                        .into_any_element()
                })
                // Overnight & recent 24/7 Cloud routine run history
                .child({
                    let run_rows: Vec<AnyElement> = scoped_runs
                        .into_iter()
                        .take(8)
                        .map(|run| {
                            let ok = run.status.eq_ignore_ascii_case("succeeded");
                            let dur = if run.duration_ms >= 1000 {
                                format!("{:.1}s", run.duration_ms as f64 / 1000.0)
                            } else {
                                format!("{}ms", run.duration_ms.max(0))
                            };
                            let when_short: String = run.ran_at.chars().take(16).collect();
                            div()
                                .p_2p5()
                                .rounded(px(10.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .flex_col()
                                .gap_1()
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
                                                .truncate()
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(run.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py(px(1.0))
                                                .rounded_full()
                                                .bg(if ok {
                                                    theme.ok_bg
                                                } else {
                                                    theme.danger_bg
                                                })
                                                .text_size(px(9.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if ok {
                                                    theme.ok_ink
                                                } else {
                                                    theme.danger_ink
                                                })
                                                .child(run.status.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(theme.muted)
                                        .child(format!(
                                            "{} · {} · {}",
                                            when_short.replace('T', " "),
                                            if run.trigger.is_empty() {
                                                "scheduled"
                                            } else {
                                                run.trigger.as_str()
                                            },
                                            dur
                                        )),
                                )
                                .when(!run.output_preview.trim().is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_size(px(10.5))
                                            .line_height(px(14.5))
                                            .text_color(theme.soft)
                                            .child(run.output_preview.clone()),
                                    )
                                })
                                .into_any_element()
                        })
                        .collect();

                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .pt_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.soft)
                                        .child("Overnight & Cloud History"),
                                )
                                .child(
                                    div()
                                        .id("bot-panel-refresh-cloud-routines")
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.line)
                                        .text_size(px(10.0))
                                        .text_color(theme.soft)
                                        .hover(|s| s.text_color(theme.ink))
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.trigger_refresh_cloud_routines(cx);
                                        }))
                                        .child(if state.syncing_cloud_routines {
                                            "Syncing…"
                                        } else {
                                            "Refresh"
                                        }),
                                ),
                        )
                        .child(if run_rows.is_empty() {
                            div()
                                .p_2p5()
                                .rounded(px(10.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.hairline_subtle)
                                .text_size(px(10.5))
                                .text_color(theme.muted)
                                .child("Overnight 24/7 Cloud runs will appear here when you reconnect.")
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .children(run_rows)
                                .into_any_element()
                        })
                })
                .into_any_element()
        }
        BotPanelTab::Conversations => {
            let scoped_convs = if let Some(group) = active_group {
                state.conversations_for_group(&group.id)
            } else {
                state.conversations_for_bot(&cw_id)
            };
            let new_group_id = active_group.map(|g| g.id.clone());
            let new_bot_id = cw_id.clone();

            let conv_rows: Vec<_> = scoped_convs
                .iter()
                .map(|c| {
                    let is_active_conv = c.id == conv_id;
                    let target_conv_id = c.id.clone();
                    let msg_count = state.messages_for(&c.id).len();
                    let count_label = if msg_count == 1 {
                        "1 msg".to_string()
                    } else {
                        format!("{msg_count} msgs")
                    };

                    div()
                        .id(SharedString::from(format!("bot-panel-conv-{}", c.id)))
                        .w_full()
                        .px_3()
                        .py_2()
                        .rounded(px(10.0))
                        .cursor_pointer()
                        .bg(if is_active_conv {
                            theme.surface_3
                        } else {
                            theme.surface_2
                        })
                        .border_1()
                        .border_color(if is_active_conv {
                            theme.line_strong
                        } else {
                            theme.hairline_subtle
                        })
                        .hover(|s| {
                            if is_active_conv {
                                s
                            } else {
                                s.bg(theme.surface_3)
                            }
                        })
                        .flex()
                        .flex_col()
                        .gap_1()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            chat::select_conversation(&mut this.state, &target_conv_id);
                            this.state.route = crate::state::Route::Chat;
                            this.update_composer_placeholder(cx);
                            this.persist_state();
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
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(c.title.clone()),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .font_family(ui_mono_font_family())
                                        .text_size(px(10.5))
                                        .text_color(theme.muted)
                                        .child(c.updated_at.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(11.0))
                                        .text_color(theme.muted)
                                        .child(c.preview.clone()),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .px_1p5()
                                        .py(px(1.0))
                                        .rounded_full()
                                        .bg(theme.canvas)
                                        .text_size(px(10.0))
                                        .text_color(theme.soft)
                                        .child(count_label),
                                ),
                        )
                })
                .collect();

            div()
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
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(format!("Conversations ({})", conv_rows.len())),
                        )
                        .child(
                            div()
                                .id("bot-panel-new-conv")
                                .px_2p5()
                                .py(px(4.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(move |this, _ev, window, cx| {
                                    if let Some(ref gid) = new_group_id {
                                        this.start_new_group_conversation(gid, window, cx);
                                    } else {
                                        this.start_new_conversation(
                                            Some(new_bot_id.clone()),
                                            window,
                                            cx,
                                        );
                                    }
                                }))
                                .child(
                                    svg()
                                        .path("icons/plus.svg")
                                        .size(px(11.5))
                                        .text_color(theme.accent_ink),
                                )
                                .child("New conversation"),
                        ),
                )
                .child(if conv_rows.is_empty() {
                    div()
                        .p_3()
                        .rounded(px(10.0))
                        .bg(theme.surface_2)
                        .text_xs()
                        .text_color(theme.muted)
                        .child("No conversations yet.")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .children(conv_rows)
                        .into_any_element()
                })
                .into_any_element()
        }
    };

    // Root right panel container (`aside.comp`, ~420px so all 6 Bot tabs fit cleanly)
    div()
        .id("bot-right-panel")
        .w(px(420.0))
        .h_full()
        .flex_shrink_0()
        .bg(theme.surface_1)
        .border_l_1()
        .border_color(theme.hairline_subtle)
        .flex()
        .flex_col()
        // Header row (`Computer & Devices` + live status chip + close)
        .child(
            div()
                .h(px(52.0))
                .px_4()
                .flex_shrink_0()
                .border_b_1()
                .border_color(theme.hairline_subtle)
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
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(header_title),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(status_bg)
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(status_ink)
                                .when(show_live_dot, |el| {
                                    el.child(div().size(px(5.5)).rounded_full().bg(status_ink))
                                })
                                .child(status_label),
                        )
                        .when(
                            active_cloud_plan_badge_label(state.cloud_quota.plan).is_some(),
                            |el| {
                                el.child(render_plan_badge(
                                    "bot-panel-plan-badge",
                                    state.cloud_quota.plan,
                                    PlanBadgeSize::Compact,
                                    shell,
                                    theme,
                                    cx,
                                ))
                            },
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .when(active_group.is_none(), |el| {
                            el.child(
                                div()
                                    .id("bot-panel-vm-expand")
                                    .size(px(28.0))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line)
                                    .hover(|s| s.bg(theme.surface_3).border_color(theme.accent))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _ev, window, cx| {
                                        if matches!(
                                            this.state.right_panel_tab,
                                            BotPanelTab::Canvas
                                                | BotPanelTab::SubBots
                                                | BotPanelTab::Conversations
                                                | BotPanelTab::Routines
                                        ) {
                                            this.state.right_panel_tab = BotPanelTab::Screen;
                                        }
                                        if this.state.right_panel_tab == BotPanelTab::Vault {
                                            this.sync_vault_row_inputs(cx);
                                        }
                                        this.state.vm_modal_expanded = true;
                                        this.state.right_panel_takeover = true;
                                        this.vm_screen_focus.focus(window);
                                        cx.notify();
                                    }))
                                    .child(
                                        svg()
                                            .path("icons/maximize-2.svg")
                                            .size(px(14.0))
                                            .text_color(theme.ink),
                                    ),
                            )
                        })
                        .child(
                            div()
                                .id("bot-panel-close")
                                .size(px(26.0))
                                .rounded_md()
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.surface_2))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_sm()
                                .text_color(theme.muted)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.right_panel_open = false;
                                    cx.notify();
                                }))
                                .child("×"),
                        ),
                ),
        )
        // Scrollable panel body
        .child(
            div()
                .id("bot-right-panel-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_4()
                .flex()
                .flex_col()
                .gap_3p5()
                .child(top_strip)
                .child(tab_bar)
                .child(tab_body),
        )
        .into_any_element()
}

/// Renders the large centered Expanded VM Workspace modal (`96% x 94%` viewport) with full
/// interactive `Screen`, `Terminal`, `Files` (including `Clear VM files`), and `Vault` tabs.
pub fn render_vm_expanded_modal(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    active_cw: Option<&CoWorker>,
    conv_id: &str,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let (cw_id, cw_name, cw_outfit, runtime_mode) = match active_cw {
        Some(cw) => (
            cw.id.clone(),
            cw.name.clone(),
            cw.outfit_id.as_deref(),
            cw.runtime_mode,
        ),
        None => (
            ORCHESTRATOR_BOT_ID.to_string(),
            ORCHESTRATOR_BOT_NAME.to_string(),
            Some("b01"),
            SandboxRuntimeMode::LocalFree,
        ),
    };
    let bot_avatar_img = match active_cw {
        Some(cw) => image_for_coworker(&state.company, cw),
        None => derive_coworker_bot_dna(&state.company, &cw_id, cw_outfit).image(),
    };
    let placement = state.bot_device_placement(&cw_id);
    let is_cloud = runtime_mode == SandboxRuntimeMode::EignaCloud;
    let cloud_awake = is_cloud && state.coworker_cloud_status(&cw_id) == CloudVmPowerState::Awake;
    let cloud_region = state
        .cloud_vm_records
        .get(&cw_id)
        .map(|r| r.public_region_badge())
        .unwrap_or("EU");
    let vm_running = if is_cloud {
        cloud_awake
    } else {
        state.shared_vm_status.power_state == VmPowerState::Running
    };
    let test_vm_enabled = is_test_vm_enabled(state);
    let active_tab = match state.right_panel_tab {
        BotPanelTab::Canvas
        | BotPanelTab::SubBots
        | BotPanelTab::Conversations
        | BotPanelTab::Routines => BotPanelTab::Screen,
        other => other,
    };

    let (status_label, status_bg, status_ink, show_dot) = if is_cloud {
        if cloud_awake {
            (
                format!("Awake · {cloud_region}"),
                theme.ok_bg,
                theme.ok_ink,
                true,
            )
        } else {
            (
                "Asleep · $0/sec".to_string(),
                theme.sunk,
                theme.muted,
                false,
            )
        }
    } else if vm_running || placement.online {
        (
            format!("Ready · {}", placement.label),
            theme.ok_bg,
            theme.ok_ink,
            false,
        )
    } else {
        ("Standby".to_string(), theme.sunk, theme.muted, false)
    };

    let modal_tab_bar = div()
        .p(px(3.0))
        .rounded(px(11.0))
        .bg(theme.surface_2)
        .border_1()
        .border_color(theme.hairline_subtle)
        .flex()
        .items_center()
        .gap(px(2.0))
        .children(BotPanelTab::MODAL_TABS.into_iter().map(|tab| {
            let active = active_tab == tab;
            let cw_tab = cw_id.clone();
            div()
                .id(SharedString::from(format!(
                    "vm-modal-tab-{}",
                    tab.label().to_ascii_lowercase()
                )))
                .px_3()
                .py(px(5.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .bg(if active {
                    theme.canvas
                } else {
                    rgba(0x00000000)
                })
                .border_1()
                .border_color(if active { theme.line } else { rgba(0x00000000) })
                .flex()
                .items_center()
                .gap_1p5()
                .text_xs()
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if active { theme.ink } else { theme.soft })
                .hover(|s| if active { s } else { s.text_color(theme.ink) })
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.state.set_right_panel_tab(tab);
                    if tab == BotPanelTab::Vault {
                        this.sync_vault_row_inputs(cx);
                    }
                    if is_cloud && cloud_awake {
                        match tab {
                            BotPanelTab::Screen => {
                                this.trigger_fetch_cloud_vm_screen(cw_tab.clone(), true, cx);
                                this.ensure_cloud_vm_screen_poll(cw_tab.clone(), cx);
                            }
                            BotPanelTab::Files => {
                                this.trigger_list_cloud_vm_files(cw_tab.clone(), None, cx);
                            }
                            _ => {}
                        }
                    }
                    cx.notify();
                }))
                .child(
                    svg()
                        .path(tab.icon_path())
                        .size(px(13.0))
                        .text_color(if active { theme.ink } else { theme.muted }),
                )
                .child(tab.label())
        }));

    let modal_body: AnyElement = match active_tab {
        BotPanelTab::Screen => {
            let live_screen = if is_cloud {
                shell.vm_screens.get(&cw_id)
            } else {
                None
            };
            let takeover = state.right_panel_takeover;
            let cw_id_wake = cw_id.clone();

            if is_cloud && cloud_awake {
                let cw_id_go = cw_id.clone();
                let cw_id_browser = cw_id.clone();
                let cw_id_term_open = cw_id.clone();
                let cw_id_refresh = cw_id.clone();
                let cw_id_click = cw_id.clone();
                let cw_id_rclick = cw_id.clone();
                let cw_id_scroll = cw_id.clone();
                let cw_id_key = cw_id.clone();
                let cw_id_load = cw_id.clone();
                let cw_id_upgrade = cw_id.clone();
                let vm_w = live_screen
                    .map(|s| s.width)
                    .filter(|&w| w > 0)
                    .unwrap_or(1280);
                let vm_h = live_screen
                    .map(|s| s.height)
                    .filter(|&h| h > 0)
                    .unwrap_or(800);
                let frame_opt = live_screen.and_then(|s| s.frame.clone());
                let screen_loading = live_screen.is_some_and(|s| s.loading);
                let screen_err = live_screen.and_then(|s| s.last_error.clone());
                let in_flight_label = live_screen.and_then(|s| s.in_flight_label.clone());
                let click_ring = live_screen
                    .and_then(|s| s.click_indicator)
                    .filter(|(_, _, is_modal, ts)| *is_modal && ts.elapsed().as_millis() < 460)
                    .map(|(x, y, _, _)| (x, y));
                let rebuilding_now = state.rebuilding_vm_bot_id.as_deref() == Some(cw_id.as_str());
                let bounds_slot = shell.vm_modal_screen_bounds.clone();
                let bounds_click = shell.vm_modal_screen_bounds.clone();
                let bounds_rclick = shell.vm_modal_screen_bounds.clone();
                let bounds_scroll = shell.vm_modal_screen_bounds.clone();

                let quick_pill = |id: &'static str, label: &'static str| {
                    div()
                        .id(id)
                        .px_2p5()
                        .py(px(3.0))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.canvas)
                        .border_1()
                        .border_color(theme.line)
                        .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .child(label)
                };

                div()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .rounded(px(12.0))
                    .overflow_hidden()
                    .bg(theme.canvas)
                    .border_1()
                    .border_color(if takeover { theme.accent } else { theme.line })
                    .flex()
                    .flex_col()
                    // Compact URL + quick action strip
                    .child(
                        div()
                            .w_full()
                            .px_2p5()
                            .py_1p5()
                            .flex_shrink_0()
                            .bg(theme.surface_2)
                            .border_b_1()
                            .border_color(theme.hairline_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .pl_2()
                                    .pr_1()
                                    .py(px(2.0))
                                    .rounded_md()
                                    .bg(theme.canvas)
                                    .border_1()
                                    .border_color(theme.line)
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .font_family(ui_mono_font_family())
                                            .text_xs()
                                            .child(shell.vm_url_input.clone()),
                                    )
                                    .child(
                                        div()
                                            .id("vm-modal-url-go")
                                            .px_2p5()
                                            .py(px(3.5))
                                            .rounded_md()
                                            .cursor_pointer()
                                            .bg(theme.accent)
                                            .text_color(theme.accent_ink)
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.trigger_navigate_cloud_vm_url(
                                                    cw_id_go.clone(),
                                                    cx,
                                                );
                                            }))
                                            .child("Go"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(quick_pill("vm-modal-open-browser", "Browser").on_click(
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.trigger_send_cloud_vm_input(
                                                cw_id_browser.clone(),
                                                CloudVmInputPayload::open_browser(),
                                                cx,
                                            );
                                        }),
                                    ))
                                    .child(quick_pill("vm-modal-open-term", "Terminal").on_click(
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.trigger_send_cloud_vm_input(
                                                cw_id_term_open.clone(),
                                                CloudVmInputPayload::open_terminal(),
                                                cx,
                                            );
                                        }),
                                    ))
                                    .child({
                                        let cw_id_zed = cw_id.clone();
                                        div()
                                            .id("vm-modal-open-zed")
                                            .px_2()
                                            .py(px(2.5))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.canvas)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| {
                                                s.bg(theme.surface_3)
                                                    .border_color(theme.line_strong)
                                            })
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.trigger_open_zed_in_cloud_vm(
                                                    cw_id_zed.clone(),
                                                    cx,
                                                );
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/code.svg")
                                                    .size(px(11.5))
                                                    .text_color(theme.soft),
                                            )
                                            .child("Open Zed")
                                    })
                                    .child({
                                        let cw_id_ch = cw_id.clone();
                                        div()
                                            .id("vm-modal-channels")
                                            .px_2()
                                            .py(px(2.5))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.canvas)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| {
                                                s.bg(theme.surface_3)
                                                    .border_color(theme.line_strong)
                                            })
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.open_channel_pairing_modal(
                                                    cw_id_ch.clone(),
                                                    "whatsapp".into(),
                                                    cx,
                                                );
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/message-square.svg")
                                                    .size(px(11.5))
                                                    .text_color(theme.ok_ink),
                                            )
                                            .child("Channels")
                                    })
                                    .child(quick_pill("vm-modal-refresh", "Refresh").on_click(
                                        cx.listener(move |this, _ev, _window, cx| {
                                            this.trigger_fetch_cloud_vm_screen(
                                                cw_id_refresh.clone(),
                                                false,
                                                cx,
                                            );
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .id("vm-modal-upgrade")
                                            .px_2()
                                            .py(px(2.5))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.canvas)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| {
                                                s.bg(theme.surface_3).border_color(theme.accent)
                                            })
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.ink)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                if !rebuilding_now {
                                                    this.trigger_rebuild_cloud_vm(
                                                        cw_id_upgrade.clone(),
                                                        cx,
                                                    );
                                                }
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/zap.svg")
                                                    .size(px(11.0))
                                                    .text_color(theme.accent),
                                            )
                                            .child(if rebuilding_now {
                                                "Upgrading…"
                                            } else {
                                                "Upgrade speed"
                                            }),
                                    )
                                    .child(render_pause_cloud_vm_button(
                                        "vm-modal-pause-btn",
                                        false,
                                        cw_id.clone(),
                                        theme,
                                        cx,
                                    )),
                            ),
                    )
                    // Large interactive live VM framebuffer viewport
                    .child(
                        div()
                            .id("vm-modal-live-screen-viewport")
                            .relative()
                            .w_full()
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .bg(rgb(0x0b0e14))
                            .track_focus(&shell.vm_screen_focus)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                    this.state.right_panel_takeover = true;
                                    this.vm_screen_focus.focus(window);
                                    if let Some(bounds) = *bounds_click.borrow() {
                                        let local_x = f32::from(ev.position.x - bounds.left());
                                        let local_y = f32::from(ev.position.y - bounds.top());
                                        if let Some((vx, vy)) = scale_screen_pointer_contain(
                                            local_x,
                                            local_y,
                                            f32::from(bounds.size.width),
                                            f32::from(bounds.size.height),
                                            vm_w,
                                            vm_h,
                                        ) {
                                            this.record_vm_click_indicator(
                                                cw_id_click.clone(),
                                                local_x,
                                                local_y,
                                                true,
                                                cx,
                                            );
                                            this.trigger_send_cloud_vm_input(
                                                cw_id_click.clone(),
                                                CloudVmInputPayload::click(
                                                    vx,
                                                    vy,
                                                    ev.click_count >= 2,
                                                ),
                                                cx,
                                            );
                                        }
                                    }
                                    cx.notify();
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                    this.state.right_panel_takeover = true;
                                    this.vm_screen_focus.focus(window);
                                    if let Some(bounds) = *bounds_rclick.borrow() {
                                        let local_x = f32::from(ev.position.x - bounds.left());
                                        let local_y = f32::from(ev.position.y - bounds.top());
                                        if let Some((vx, vy)) = scale_screen_pointer_contain(
                                            local_x,
                                            local_y,
                                            f32::from(bounds.size.width),
                                            f32::from(bounds.size.height),
                                            vm_w,
                                            vm_h,
                                        ) {
                                            this.record_vm_click_indicator(
                                                cw_id_rclick.clone(),
                                                local_x,
                                                local_y,
                                                true,
                                                cx,
                                            );
                                            this.trigger_send_cloud_vm_input(
                                                cw_id_rclick.clone(),
                                                CloudVmInputPayload::right_click(vx, vy),
                                                cx,
                                            );
                                        }
                                    }
                                    cx.notify();
                                }),
                            )
                            .on_scroll_wheel(cx.listener(
                                move |this, ev: &ScrollWheelEvent, _window, cx| {
                                    this.state.right_panel_takeover = true;
                                    if let Some(bounds) = *bounds_scroll.borrow() {
                                        let local_x = f32::from(ev.position.x - bounds.left());
                                        let local_y = f32::from(ev.position.y - bounds.top());
                                        let dy = match ev.delta {
                                            ScrollDelta::Lines(pt) => {
                                                (-pt.y * 3.0).round().clamp(-30.0, 30.0) as i32
                                            }
                                            ScrollDelta::Pixels(pt) => (-f32::from(pt.y) / 15.0)
                                                .round()
                                                .clamp(-30.0, 30.0)
                                                as i32,
                                        };
                                        if dy != 0 {
                                            if let Some((vx, vy)) = scale_screen_pointer_contain(
                                                local_x,
                                                local_y,
                                                f32::from(bounds.size.width),
                                                f32::from(bounds.size.height),
                                                vm_w,
                                                vm_h,
                                            ) {
                                                this.trigger_send_cloud_vm_input(
                                                    cw_id_scroll.clone(),
                                                    CloudVmInputPayload::scroll(vx, vy, dy),
                                                    cx,
                                                );
                                            }
                                        }
                                    }
                                },
                            ))
                            .on_key_down(cx.listener(
                                move |this, ev: &KeyDownEvent, _window, cx| {
                                    if !this.state.right_panel_takeover {
                                        return;
                                    }
                                    let ks = &ev.keystroke;
                                    if let Some(payload) = map_gpui_key_to_vm_input(
                                        &ks.key,
                                        ks.key_char.as_deref(),
                                        ks.modifiers.control,
                                        ks.modifiers.platform,
                                    ) {
                                        cx.stop_propagation();
                                        this.trigger_send_cloud_vm_input(
                                            cw_id_key.clone(),
                                            payload,
                                            cx,
                                        );
                                    }
                                },
                            ))
                            .child(if let Some(frame) = frame_opt {
                                img(frame)
                                    .size_full()
                                    .object_fit(ObjectFit::Contain)
                                    .into_any_element()
                            } else {
                                div()
                                    .size_full()
                                    .p_6()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(0xE6EEF9))
                                            .child(if screen_loading {
                                                "Connecting to live Chromium display…".to_string()
                                            } else if let Some(err) = screen_err {
                                                err
                                            } else {
                                                format!(
                                                    "Isolated microVM awake ({cloud_region}). Ready to display Chromium or terminal."
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("vm-modal-load-screen-btn")
                                            .px_4()
                                            .py_1p5()
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.accent)
                                            .text_color(theme.accent_ink)
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.trigger_fetch_cloud_vm_screen(
                                                    cw_id_load.clone(),
                                                    false,
                                                    cx,
                                                );
                                                this.ensure_cloud_vm_screen_poll(
                                                    cw_id_load.clone(),
                                                    cx,
                                                );
                                            }))
                                            .child("Load live screen"),
                                    )
                                    .into_any_element()
                            })
                            .child(
                                canvas(
                                    move |bounds, _window, _cx| {
                                        *bounds_slot.borrow_mut() = Some(bounds);
                                    },
                                    |_bounds, _, _window, _cx| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .when_some(click_ring, |el, (cx_px, cy_px)| {
                                el.child(
                                    div()
                                        .absolute()
                                        .left(px((cx_px - 10.0).max(0.0)))
                                        .top(px((cy_px - 10.0).max(0.0)))
                                        .size(px(20.0))
                                        .rounded_full()
                                        .border_2()
                                        .border_color(rgb(0x10B981))
                                        .bg(rgba(0x10B98133)),
                                )
                            })
                            .when_some(in_flight_label, |el, label| {
                                el.child(
                                    div()
                                        .absolute()
                                        .top_3()
                                        .right_3()
                                        .px_2p5()
                                        .py(px(3.0))
                                        .rounded_full()
                                        .bg(rgba(0x10141ee0))
                                        .border_1()
                                        .border_color(rgb(0x10B981))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(0xA7F3D0))
                                        .child(label),
                                )
                            }),
                    )
                    // Compact bottom control strip (keeps 100% of the VM framebuffer unobstructed)
                    .child(
                        div()
                            .w_full()
                            .px_3()
                            .py_1p5()
                            .flex_shrink_0()
                            .bg(theme.surface_2)
                            .border_t_1()
                            .border_color(theme.hairline_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .when(takeover, |row| {
                                        row.child(
                                            div()
                                                .flex_shrink_0()
                                                .px_2()
                                                .py(px(1.5))
                                                .rounded_full()
                                                .bg(theme.ok_bg)
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ok_ink)
                                                .child("Take over · Click & type"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_xs()
                                            .text_color(theme.soft)
                                            .child(if takeover {
                                                format!("You have control ({vm_w}×{vm_h}). Click, scroll, or type directly inside the VM display.")
                                            } else {
                                                format!("Live Chromium & Linux desktop ({vm_w}×{vm_h}) · Click Take over to interact directly.")
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .id("vm-modal-takeover-btn")
                                    .flex_shrink_0()
                                    .px_3()
                                    .py(px(3.5))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(if takeover { theme.accent } else { theme.canvas })
                                    .border_1()
                                    .border_color(if takeover {
                                        theme.accent
                                    } else {
                                        theme.line_strong
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if takeover {
                                        theme.accent_ink
                                    } else {
                                        theme.ink
                                    })
                                    .on_click(cx.listener(|this, _ev, window, cx| {
                                        this.state.right_panel_takeover =
                                            !this.state.right_panel_takeover;
                                        if this.state.right_panel_takeover {
                                            this.vm_screen_focus.focus(window);
                                        }
                                        cx.notify();
                                    }))
                                    .child(if takeover { "Give back" } else { "Take over" }),
                            ),
                    )
                    .into_any_element()
            } else {
                div()
                    .w_full()
                    .flex_1()
                    .min_h(px(420.0))
                    .rounded(px(14.0))
                    .bg(theme.surface_2)
                    .border_1()
                    .border_color(theme.line)
                    .p_8()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(
                        div()
                            .size(px(64.0))
                            .rounded_full()
                            .overflow_hidden()
                            .border_1()
                            .border_color(theme.line)
                            .child(
                                img(bot_avatar_img.clone())
                                    .size_full()
                                    .rounded_full()
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.ink)
                            .child(if is_cloud {
                                format!("{cw_name} · Asleep in Eigna Cloud ($0/sec)")
                            } else {
                                format!("{cw_name} · Ready on {}", placement.label)
                            }),
                    )
                    .child(
                        div()
                            .max_w(px(480.0))
                            .text_center()
                            .text_xs()
                            .line_height(px(18.0))
                            .text_color(theme.muted)
                            .child(if is_cloud {
                                "Wake this Bot's isolated Cloud microVM to launch its live Chromium display, terminal, and workspace files."
                            } else {
                                "Switch to Terminal, Files, or Vault above to inspect this Bot's local workspace and injected Vault secrets."
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("vm-modal-wake-btn")
                                    .px_4()
                                    .py_1p5()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if is_cloud {
                                            this.trigger_wake_cloud_vm(cw_id_wake.clone(), cx);
                                        } else {
                                            this.trigger_wake_shared_vm(cx);
                                        }
                                    }))
                                    .child("Wake now"),
                            )
                            .child(render_test_vm_button(
                                "vm-modal-test-vm-btn",
                                "Test VM",
                                false,
                                test_vm_enabled,
                                is_cloud,
                                cw_id.clone(),
                                theme,
                                cx,
                            )),
                    )
                    .into_any_element()
            }
        }
        BotPanelTab::Terminal => {
            let sess = if is_cloud {
                state
                    .cloud_vm_terminals
                    .get(&cw_id)
                    .cloned()
                    .unwrap_or_default()
            } else {
                state
                    .local_vm_terminals
                    .get(&cw_id)
                    .cloned()
                    .unwrap_or_default()
            };
            let cw_id_run = cw_id.clone();
            let cw_id_clear = cw_id.clone();
            div()
                .w_full()
                .flex_1()
                .min_h_0()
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
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(if is_cloud {
                                    format!("Cloud microVM Terminal · {}", sess.cwd)
                                } else {
                                    format!("Local Bot Workspace Terminal · {}", placement.label)
                                }),
                        )
                        .when(!sess.entries.is_empty(), |row| {
                            row.child(
                                div()
                                    .id("vm-modal-term-clear")
                                    .px_2p5()
                                    .py(px(3.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line)
                                    .text_xs()
                                    .text_color(theme.soft)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        let map = if is_cloud {
                                            &mut this.state.cloud_vm_terminals
                                        } else {
                                            &mut this.state.local_vm_terminals
                                        };
                                        if let Some(s) = map.get_mut(&cw_id_clear) {
                                            s.clear_output();
                                        }
                                        cx.notify();
                                    }))
                                    .child("Clear output"),
                            )
                        }),
                )
                .child(
                    div()
                        .id("vm-modal-terminal-log")
                        .w_full()
                        .flex_1()
                        .min_h(px(380.0))
                        .overflow_y_scroll()
                        .p_4()
                        .rounded(px(12.0))
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line)
                        .font_family(ui_mono_font_family())
                        .text_xs()
                        .line_height(px(18.0))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .when(sess.entries.is_empty(), |col| {
                            col.child(
                                div()
                                    .text_color(theme.muted)
                                    .child("Ready. Type a command below and press Enter (User Vault secrets are automatically available as environment variables)."),
                            )
                        })
                        .children(sess.entries.into_iter().map(|entry| {
                            let ok = entry.exit_code == 0;
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(format!("{}$ {}", entry.prompt_cwd, entry.command)),
                                )
                                .when(!entry.stdout.trim_end().is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_color(theme.soft)
                                            .child(entry.stdout.trim_end().to_string()),
                                    )
                                })
                                .when(!entry.stderr.trim_end().is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_color(theme.warn_ink)
                                            .child(entry.stderr.trim_end().to_string()),
                                    )
                                })
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(if ok {
                                            theme.ink_faint
                                        } else {
                                            theme.danger_ink
                                        })
                                        .child(format!(
                                            "[exit {} · {} ms]",
                                            entry.exit_code, entry.duration_ms
                                        )),
                                )
                        })),
                )
                .child(
                    div()
                        .w_full()
                        .px_3()
                        .py_2()
                        .rounded(px(10.0))
                        .bg(theme.canvas)
                        .border_1()
                        .border_color(theme.line_strong)
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .font_family(ui_mono_font_family())
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted)
                                .child("$"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_family(ui_mono_font_family())
                                .child(shell.vm_terminal_input.clone()),
                        )
                        .child(
                            div()
                                .id("vm-modal-term-run")
                                .px_3p5()
                                .py_1()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    let cmd = this.vm_terminal_input.read(cx).text().to_string();
                                    if !cmd.trim().is_empty() {
                                        this.vm_terminal_input.update(cx, |i, cx| i.clear(cx));
                                        if is_cloud {
                                            this.trigger_run_cloud_vm_terminal_command(
                                                cw_id_run.clone(),
                                                cmd,
                                                cx,
                                            );
                                        } else {
                                            this.trigger_run_local_bot_terminal_command(
                                                cw_id_run.clone(),
                                                cmd,
                                                cx,
                                            );
                                        }
                                    }
                                }))
                                .child("Run"),
                        ),
                )
                .into_any_element()
        }
        BotPanelTab::Files => {
            let cw_id_clear = cw_id.clone();
            let cw_id_refresh = cw_id.clone();
            let list_content: AnyElement = if is_cloud {
                let remote_files = shell.vm_files.get(&cw_id);
                let entries = remote_files.map(|f| f.entries.clone()).unwrap_or_default();
                if entries.is_empty() {
                    div()
                        .p_5()
                        .rounded(px(12.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .text_xs()
                        .text_color(theme.muted)
                        .child("Workspace is empty.")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .children(entries.into_iter().map(|entry| {
                            div()
                                .px_3()
                                .py_2()
                                .rounded(px(10.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(entry.name),
                                )
                                .child(
                                    div()
                                        .font_family(ui_mono_font_family())
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .child(if entry.is_dir {
                                            "Folder".to_string()
                                        } else {
                                            format_vm_file_size(entry.size)
                                        }),
                                )
                        }))
                        .into_any_element()
                }
            } else {
                let local_ws = bot_workspace_dir(&cw_id).ok();
                let files =
                    extract_panel_files_with_workspace_dir(state, conv_id, local_ws.as_deref());
                if files.is_empty() {
                    div()
                        .p_5()
                        .rounded(px(12.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .text_xs()
                        .text_color(theme.muted)
                        .child("Workspace is empty.")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .children(files.into_iter().map(|f| {
                            div()
                                .px_3()
                                .py_2()
                                .rounded(px(10.0))
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(f.name),
                                )
                                .child(div().text_xs().text_color(theme.muted).child(f.note))
                        }))
                        .into_any_element()
                }
            };

            div()
                .w_full()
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
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(format!("{cw_name} · Workspace files")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .when(is_cloud && cloud_awake, |row| {
                                    row.child(
                                        div()
                                            .id("vm-modal-files-refresh")
                                            .px_3()
                                            .py_1()
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.surface_2)
                                            .border_1()
                                            .border_color(theme.line)
                                            .text_xs()
                                            .text_color(theme.ink)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.trigger_list_cloud_vm_files(
                                                    cw_id_refresh.clone(),
                                                    None,
                                                    cx,
                                                );
                                            }))
                                            .child("Refresh"),
                                    )
                                })
                                .child(
                                    div()
                                        .id("vm-modal-clear-vm-files")
                                        .px_3()
                                        .py_1()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.danger_bg)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.danger_ink)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.state.confirm_clear_vm_files_bot_id =
                                                Some(cw_id_clear.clone());
                                            cx.notify();
                                        }))
                                        .child("Clear VM files"),
                                ),
                        ),
                )
                .child(list_content)
                .into_any_element()
        }
        BotPanelTab::Vault => render_user_vault_panel(shell, theme, "vm-modal-vault", cx),
        BotPanelTab::Canvas
        | BotPanelTab::SubBots
        | BotPanelTab::Routines
        | BotPanelTab::Conversations => div().into_any_element(),
    };

    div()
        .id("vm-expanded-modal-backdrop")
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
        .on_click(cx.listener(|this, _ev, _window, cx| {
            this.state.vm_modal_expanded = false;
            cx.notify();
        }))
        .child(
            div()
                .id("vm-expanded-modal-card")
                .w(relative(0.96))
                .h(relative(0.94))
                .rounded(px(16.0))
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.line_strong)
                .shadow_lg()
                .overflow_hidden()
                .flex()
                .flex_col()
                .on_click(|_ev, _window, cx| {
                    cx.stop_propagation();
                })
                // Compact single-row header: Bot identity + status | Tabs | Exit fullscreen & Close
                .child(
                    div()
                        .h(px(46.0))
                        .px_3p5()
                        .flex_shrink_0()
                        .bg(theme.surface_2)
                        .border_b_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(
                                    div()
                                        .size(px(24.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .overflow_hidden()
                                        .border_1()
                                        .border_color(theme.line)
                                        .child(
                                            img(bot_avatar_img)
                                                .size_full()
                                                .rounded_full()
                                                .object_fit(ObjectFit::Cover),
                                        ),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(cw_name),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .px_2()
                                        .py(px(1.5))
                                        .rounded_full()
                                        .bg(status_bg)
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(status_ink)
                                        .when(show_dot, |el| {
                                            el.child(
                                                div().size(px(5.0)).rounded_full().bg(status_ink),
                                            )
                                        })
                                        .child(status_label),
                                ),
                        )
                        .child(modal_tab_bar)
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .id("vm-expanded-modal-collapse")
                                        .px_2p5()
                                        .py(px(3.5))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.canvas)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .hover(|s| s.bg(theme.surface_3).border_color(theme.accent))
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.vm_modal_expanded = false;
                                            cx.notify();
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/minimize-2.svg")
                                                .size(px(12.0))
                                                .text_color(theme.ink),
                                        )
                                        .child("Exit fullscreen"),
                                )
                                .child(
                                    div()
                                        .id("vm-expanded-modal-close")
                                        .size(px(26.0))
                                        .rounded_md()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_sm()
                                        .text_color(theme.muted)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.vm_modal_expanded = false;
                                            cx.notify();
                                        }))
                                        .child("×"),
                                ),
                        ),
                )
                // Modal body (non-scrolling flex-1 for Screen so live VM canvas fills 100% height)
                .child(if active_tab == BotPanelTab::Screen {
                    div()
                        .id("vm-expanded-modal-body")
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .p_2()
                        .flex()
                        .flex_col()
                        .child(modal_body)
                        .into_any_element()
                } else {
                    div()
                        .id("vm-expanded-modal-body")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p_4()
                        .flex()
                        .flex_col()
                        .child(modal_body)
                        .into_any_element()
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{BotHandoffEvent, ChatMessage, HandoffKind};

    #[test]
    fn activity_timeline_and_files_derive_from_real_conversation_state() {
        let mut state = AppState::bootstrap();
        let conv_id = state.selected_conversation_id.clone();

        state.push_message(
            &conv_id,
            ChatMessage {
                id: "m-1".into(),
                role: "user".into(),
                content: "Check [Attached file: notes.md]\nSummary".into(),
                timestamp: "10:01".into(),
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
        state.push_message(
            &conv_id,
            ChatMessage {
                id: "m-2".into(),
                role: "assistant".into(),
                content: "Done! Saved [report.pdf](https://eigna.ai/files/report.pdf).".into(),
                timestamp: "10:02".into(),
                engine_label: Some("Eigna Base".into()),
                routing_receipt: Some("Eigna Base · Private".into()),
                reasoning_content: None,
                handoffs: vec![BotHandoffEvent {
                    id: "h-1".into(),
                    from_bot_id: "cw-general".into(),
                    from_bot_name: "General Assistant".into(),
                    to_bot_id: Some("cw-coding".into()),
                    to_name: "Coding Bot".into(),
                    kind: HandoffKind::BotToBot,
                    status: HandoffStatus::Completed,
                    summary: "Reviewed diff cleanly.".into(),
                    target_conversation_id: None,
                    target_group_id: None,
                    transport_label: Some("ACP · eigna://bot/cw-coding".into()),
                    elapsed_ms: Some(215),
                }],
                sender_bot_id: Some("cw-general".into()),
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        );

        let steps = build_activity_timeline(&state, &conv_id);
        assert!(steps
            .iter()
            .any(|s| s.title == "General Assistant -> Coding Bot"
                && s.state == ActivityStepState::Recorded));

        let files = extract_panel_files(&state, &conv_id);
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert!(names.contains(&"notes.md"));
        assert!(names.contains(&"report.pdf"));

        let term = build_terminal_lines(&state, "cw-general", &conv_id, "MacBook Pro");
        assert!(term
            .iter()
            .any(|(_, l)| l.contains("[handoff] General Assistant -> Coding Bot")));
    }

    #[test]
    fn panel_files_surface_generated_media_assets_and_bot_workspace_files() {
        let tmp = std::env::temp_dir().join(format!(
            "eigna-panel-files-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let disk_png = tmp.join("image-123.png");
        std::fs::write(&disk_png, b"\x89PNG\r\n\x1a\n").unwrap();

        let mut state = AppState::bootstrap();
        let conv_id = state.selected_conversation_id.clone();
        let video_path = tmp.join("video-vid_7.mp4").to_string_lossy().to_string();
        state.push_message(
            &conv_id,
            ChatMessage {
                id: "m-vid".into(),
                role: "assistant".into(),
                content: "Generated 9:16 · 3s video.".into(),
                timestamp: "Just now".into(),
                engine_label: Some("Acme Video".into()),
                routing_receipt: Some("Acme Video · Video".into()),
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: Some("cw-general".into()),
                generated_media: Some(crate::api::GeneratedMediaAsset {
                    kind: GeneratedMediaKind::Video,
                    path: video_path.clone(),
                    size: "480x832".into(),
                    seconds: Some(3),
                    prompt: "Sunset reel".into(),
                    model_id: "studio-video-v1".into(),
                    poster_path: None,
                    preview_frames: Vec::new(),
                }),
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        );
        std::fs::write(tmp.join("video-vid_7-poster.jpg"), b"poster").unwrap();

        let files = extract_panel_files_with_workspace_dir(&state, &conv_id, Some(&tmp));
        assert!(files.iter().any(|f| {
            f.name == "video-vid_7.mp4"
                && f.target.as_deref() == Some(video_path.as_str())
                && f.note.contains("9:16")
                && f.note.contains("3s")
        }));
        assert!(files.iter().any(|f| f.name == "image-123.png"));
        assert!(!files.iter().any(|f| f.name.ends_with("-poster.jpg")));

        // Verify platform reveal command specs.
        assert_eq!(
            crate::permissions::reveal_path_command_spec("/tmp/video.mp4", "macos"),
            ("open", vec!["-R".into(), "/tmp/video.mp4".into()])
        );
        assert_eq!(
            crate::permissions::reveal_path_command_spec("/tmp/video.mp4", "linux"),
            ("xdg-open", vec!["/tmp".into()])
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn locks_test_vm_without_cloud_subscription_and_unlocks_on_paid_or_unlimited_plans() {
        use crate::state::{CloudPlanTier, CloudQuotaSnapshot};

        let mut state = AppState::bootstrap();
        assert_eq!(state.cloud_quota.plan, CloudPlanTier::FreeLocal);
        assert!(!is_test_vm_enabled(&state));

        for active_plan in [
            CloudPlanTier::ProCloud,
            CloudPlanTier::TeamPower,
            CloudPlanTier::EnterpriseSwiss,
            CloudPlanTier::Unlimited,
        ] {
            state.cloud_quota = CloudQuotaSnapshot::for_plan(active_plan);
            assert!(
                is_test_vm_enabled(&state),
                "expected Test VM unlocked for {active_plan:?}"
            );
        }
    }
}
