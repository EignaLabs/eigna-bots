use crate::plugin_runtime::active_connected_plugins_count;
use crate::routines::{
    format_schedule_label, CreateRoutinePayload, RoutineChannel, RoutineDraft, RoutineReading,
    RoutineSummary,
};
use crate::state::{AppState, ORCHESTRATOR_BOT_ID};
use crate::theme::EignaBotsTheme;
use crate::views::shell::EignaBotsShell;
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString};

/// 1-click cadence preset chips shown inside each Bot or Group's `Routines` tab.
/// `(chip_label, cadence_prefix, default_example_sentence)`
pub const PANEL_ROUTINE_CADENCE_PRESETS: [(&str, &str, &str); 4] = [
    (
        "Every 30m",
        "Every 30 minutes",
        "Every 30 minutes check Gmail and draft replies",
    ),
    (
        "Hourly",
        "Every hour",
        "Every hour summarize open updates and blockers",
    ),
    (
        "Daily 9:00",
        "Daily at 9:00",
        "Daily at 9:00 prepare a morning status brief",
    ),
    (
        "Weekdays 8:30",
        "Weekdays at 8:30",
        "Weekdays at 8:30 review priorities and open items",
    ),
];

/// Applies a cadence preset chip cleanly to `current_input`.
/// If empty, inserts `default_sentence`; otherwise replaces any existing cadence prefix while
/// preserving the user's task instruction.
pub fn apply_cadence_preset(current_input: &str, prefix: &str, default_sentence: &str) -> String {
    let trimmed = current_input.trim();
    if trimmed.is_empty() {
        return default_sentence.to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    let known_prefixes = [
        "every 30 minutes ",
        "every 30m ",
        "every 15 minutes ",
        "every 15m ",
        "every hour ",
        "hourly ",
        "daily at 9:00 ",
        "daily 9:00 ",
        "daily ",
        "weekdays at 8:30 ",
        "weekdays 8:30 ",
        "every weekday at 9am ",
        "weekdays at 9:00 ",
    ];
    for known in known_prefixes {
        if lower.starts_with(known) {
            let rest = trimmed[known.len()..].trim();
            if rest.is_empty() {
                return default_sentence.to_string();
            }
            return format!("{prefix} {rest}");
        }
    }
    format!("{prefix} {trimmed}")
}

/// Target scope for creating a routine directly inside a Bot or Group right panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutineTargetScope {
    Bot(String),
    Group(String),
}

const ROUTINE_PRESETS: [(&str, &str); 4] = [
    (
        "Credits & Inbox check",
        "Every 30 minutes check Gmail for Google Cloud, AWS, Scaleway, NVIDIA Inception, D&B, or client invites and create reply drafts",
    ),
    (
        "Weekday brief",
        "Every weekday at 9am summarize priorities and open items",
    ),
    ("Invoice check", "Tell me when invoices fail"),
    ("Every 5 min", "Every 5 minutes check production status"),
];

/// Pure local parser for natural-language routine sentences.
/// Covers `Ready`, `NeedsMore`, `Refused`, and `NotRoutine`.
pub fn read_routine_sentence_offline(sentence: &str) -> RoutineReading {
    let trimmed = sentence.trim();
    if trimmed.is_empty() {
        return RoutineReading::NotRoutine;
    }
    let lower = trimmed.to_ascii_lowercase();

    if lower.contains("every 1 minute")
        || lower.contains("every 5 minutes")
        || lower.contains("every 5m")
        || lower.contains("every minute")
        || lower.contains("every second")
    {
        return RoutineReading::Refused {
            detail: "Routines may run at most every 15 minutes.".into(),
            fix: Some("Try \"Every 15 minutes\" or \"Every hour\" instead.".into()),
        };
    }

    let has_schedule = lower.contains("weekday")
        || lower.contains("every day")
        || lower.contains("daily")
        || lower.contains("weekly")
        || lower.contains("friday")
        || lower.contains("monday")
        || lower.contains("morning")
        || lower.contains("at 9")
        || lower.contains("at 8")
        || lower.contains("8:30")
        || lower.contains("9:00")
        || lower.contains("every hour")
        || lower.contains("hourly")
        || lower.contains("every 15")
        || lower.contains("every 30");

    if has_schedule {
        let cron = if lower.contains("weekday") && lower.contains("8:30") {
            "30 8 * * 1-5"
        } else if lower.contains("weekday") {
            "0 9 * * 1-5"
        } else if lower.contains("friday") {
            "0 16 * * 5"
        } else if lower.contains("monday") {
            "0 9 * * 1"
        } else if lower.contains("every 15") {
            "*/15 * * * *"
        } else if lower.contains("every 30") {
            "*/30 * * * *"
        } else if lower.contains("hour") {
            "0 * * * *"
        } else {
            "0 9 * * *"
        };
        return RoutineReading::Ready {
            draft: RoutineDraft {
                does: "act".into(),
                instruction: trimmed.to_string(),
                title: trimmed.chars().take(52).collect(),
                starts: "schedule".into(),
                cron: Some(cron.into()),
                timezone: "Local".into(),
                done_when: String::new(),
                conversation_id: None,
                interval_minutes: None,
            },
        };
    }

    if lower.contains("tell me") || lower.contains("when ") || lower.contains("summarize") {
        return RoutineReading::NeedsMore {
            draft: RoutineDraft {
                does: "tell".into(),
                instruction: trimmed.to_string(),
                title: trimmed.chars().take(52).collect(),
                starts: "unsaid".into(),
                cron: None,
                timezone: "Local".into(),
                done_when: String::new(),
                conversation_id: None,
                interval_minutes: Some(60),
            },
            missing: "schedule or time (for example: \"every weekday at 9am\")".into(),
        };
    }

    RoutineReading::NotRoutine
}

/// Evaluates `state.routine_draft_input` using the live server when online, or the local parser.
pub fn evaluate_routine_input(state: &mut AppState) -> RoutineReading {
    let sentence = state.routine_draft_input.clone();
    let reading = if state.health.ok {
        state
            .client
            .read_routine_sentence(&sentence, None)
            .unwrap_or_else(|_| read_routine_sentence_offline(&sentence))
    } else {
        read_routine_sentence_offline(&sentence)
    };
    state.set_routine_reading(Some(reading.clone()));
    reading
}

/// Creates a routine strictly scoped to an individual Bot OR a Bot Group and inserts it into `state.routines`.
pub fn create_routine_for_target(
    state: &mut AppState,
    draft: &RoutineDraft,
    target: RoutineTargetScope,
) -> RoutineSummary {
    let (agent_id, bot_id, group_id, channel_id, target_label) = match target {
        RoutineTargetScope::Group(gid) => {
            let grp = state.group_by_id(&gid);
            let lead_bot = grp
                .and_then(|g| g.member_bot_ids.first().cloned())
                .unwrap_or_else(|| ORCHESTRATOR_BOT_ID.to_string());
            let ch_id = grp
                .and_then(|g| g.active_conversation_id.clone())
                .unwrap_or_else(|| state.selected_conversation_id.clone());
            let label = grp.map(|g| g.name.clone()).unwrap_or_else(|| gid.clone());
            (lead_bot, None, Some(gid), ch_id, label)
        }
        RoutineTargetScope::Bot(bid) => {
            let resolved = if state.coworker_by_id(&bid).is_some() {
                bid
            } else {
                state.selected_coworker_id.clone()
            };
            let ch_id = state
                .conversations_for_bot(&resolved)
                .first()
                .map(|c| c.id.clone())
                .unwrap_or_else(|| state.selected_conversation_id.clone());
            let label = state
                .coworker_by_id(&resolved)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| resolved.clone());
            (resolved.clone(), Some(resolved), None, ch_id, label)
        }
    };
    let cron = draft
        .cron
        .clone()
        .unwrap_or_else(|| "0 9 * * 1-5".to_string());

    let payload = CreateRoutinePayload {
        agent_id: agent_id.clone(),
        instruction: draft.instruction.clone(),
        cron: cron.clone(),
        channel_id: channel_id.clone(),
        title: Some(draft.title.clone()),
        timezone: Some(draft.timezone.clone()),
    };

    let mut created = if state.health.ok {
        state.client.create_routine(&payload).unwrap_or_else(|_| {
            build_local_routine(
                state,
                draft,
                &agent_id,
                bot_id.clone(),
                group_id.clone(),
                &channel_id,
                Some(target_label.clone()),
                &cron,
            )
        })
    } else {
        build_local_routine(
            state,
            draft,
            &agent_id,
            bot_id.clone(),
            group_id.clone(),
            &channel_id,
            Some(target_label.clone()),
            &cron,
        )
    };
    created.bot_id = bot_id;
    created.group_id = group_id;
    if created.channel.name.is_none() {
        created.channel.name = Some(target_label.clone());
    }
    if created.cron.is_none() {
        created.cron = Some(cron);
    }
    if created.interval_minutes.is_none() {
        created.interval_minutes = draft.interval_minutes;
    }

    state.routines.insert(0, created.clone());
    state.set_routine_reading(None);
    state.routine_draft_input.clear();
    state.status_banner = Some(format!(
        "Added routine for {target_label}: \"{}\".",
        created
            .title
            .as_deref()
            .unwrap_or(created.instruction.as_str())
    ));
    created
}

/// Creates a routine from a `Ready` draft and inserts it into `state.routines`.
pub fn create_routine_from_draft(state: &mut AppState, draft: &RoutineDraft) -> RoutineSummary {
    let target = if let Some(gid) = state.active_group_id.clone() {
        RoutineTargetScope::Group(gid)
    } else {
        let agent_id = state
            .routine_selected_bot_id
            .clone()
            .filter(|id| state.coworker_by_id(id).is_some())
            .unwrap_or_else(|| state.selected_coworker_id.clone());
        RoutineTargetScope::Bot(agent_id)
    };
    create_routine_for_target(state, draft, target)
}

#[allow(clippy::too_many_arguments)]
fn build_local_routine(
    state: &AppState,
    draft: &RoutineDraft,
    agent_id: &str,
    bot_id: Option<String>,
    group_id: Option<String>,
    channel_id: &str,
    channel_name: Option<String>,
    cron: &str,
) -> RoutineSummary {
    let cw_name = channel_name.or_else(|| state.coworker_by_id(agent_id).map(|c| c.name.clone()));
    let mut num = state.routines.len() + 1;
    let mut id = format!("rtn-{num}");
    while state.routines.iter().any(|r| r.id == id) {
        num += 1;
        id = format!("rtn-{num}");
    }
    let schedule_label = format_schedule_label(cron);
    RoutineSummary {
        id,
        agent_id: agent_id.to_string(),
        bot_id,
        group_id,
        schedule: schedule_label,
        cron: Some(cron.to_string()),
        interval_minutes: draft.interval_minutes,
        timezone: draft.timezone.clone(),
        instruction: draft.instruction.clone(),
        title: Some(draft.title.clone()),
        channel: RoutineChannel {
            id: channel_id.to_string(),
            name: cw_name,
            title: Some("Routine thread".into()),
            gone: false,
        },
        enabled: true,
        run_when_offline: state.routine_draft_run_when_offline,
        cloud_synced: false,
        target_vm_id: None,
        next_run_at: "Next scheduled slot".into(),
        last_run: None,
        last_run_epoch_secs: None,
        last_summary: None,
    }
}

/// Deletes a routine by id.
pub fn delete_routine_by_id(state: &mut AppState, routine_id: &str) -> bool {
    if state.health.ok {
        let _ = state.client.delete_routine(routine_id);
    }
    let removed = state.delete_routine(routine_id);
    if removed {
        state.status_banner = Some(format!("Deleted routine {routine_id}."));
    }
    removed
}

pub fn render_routines(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;

    let preset_chips: Vec<_> = ROUTINE_PRESETS
        .iter()
        .enumerate()
        .map(|(idx, (label, sentence))| {
            let active = state.routine_draft_input == *sentence;
            let text = (*sentence).to_string();
            div()
                .id(SharedString::from(format!("routine-preset-{idx}")))
                .px_3()
                .py_1()
                .rounded_full()
                .cursor_pointer()
                .bg(if active { theme.accent } else { theme.sunk })
                .border_1()
                .border_color(if active { theme.accent } else { theme.line })
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active { theme.accent_ink } else { theme.soft })
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.state.routine_draft_input = text.clone();
                    this.routine_input
                        .update(cx, |i, cx| i.set_text(text.clone(), cx));
                    evaluate_routine_input(&mut this.state);
                    cx.notify();
                }))
                .child(*label)
        })
        .collect();

    let reading_card = state.routine_reading.as_ref().map(|reading| match reading {
        RoutineReading::Ready { draft } => {
            let draft_clone = draft.clone();
            div()
                .p_4()
                .rounded_xl()
                .bg(theme.ok_bg)
                .border_1()
                .border_color(theme.line)
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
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
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ok_ink)
                                        .child("Ready"),
                                )
                                .child(div().text_xs().text_color(theme.ok_ink).child(format!(
                                    "{} · {}",
                                    draft.cron.as_deref().unwrap_or("Scheduled"),
                                    draft.timezone
                                ))),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ok_ink)
                                .child(draft.instruction.clone()),
                        ),
                )
                .child(
                    div()
                        .id("routine-create-btn")
                        .px_3p5()
                        .py_2()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.accent)
                        .text_color(theme.accent_ink)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            create_routine_from_draft(&mut this.state, &draft_clone);
                            this.routine_input.update(cx, |i, cx| i.clear(cx));
                            this.persist_state();
                            cx.notify();
                        }))
                        .child("Create routine"),
                )
                .into_any_element()
        }
        RoutineReading::NeedsMore { draft, missing } => div()
            .p_4()
            .rounded_xl()
            .bg(theme.warn_bg)
            .border_1()
            .border_color(theme.line)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.warn_ink)
                    .child("Needs more info"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.warn_ink)
                    .child(format!("Missing: {missing}")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.warn_ink)
                    .child(format!("Draft: \"{}\"", draft.instruction)),
            )
            .into_any_element(),
        RoutineReading::Refused { detail, fix } => div()
            .p_4()
            .rounded_xl()
            .bg(theme.danger_bg)
            .border_1()
            .border_color(theme.line)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.danger_ink)
                    .child("Refused"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.danger_ink)
                    .child(detail.clone()),
            )
            .when_some(fix.clone(), |el, hint| {
                el.child(div().text_xs().text_color(theme.danger_ink).child(hint))
            })
            .into_any_element(),
        RoutineReading::NotRoutine => div()
            .p_3p5()
            .rounded_xl()
            .bg(theme.sunk)
            .border_1()
            .border_color(theme.line)
            .text_xs()
            .text_color(theme.soft)
            .child("Add a schedule, like \"Every weekday at 9am\".")
            .into_any_element(),
    });

    let selected_bot_id = state
        .routine_selected_bot_id
        .as_deref()
        .filter(|id| state.coworker_by_id(id).is_some())
        .unwrap_or(&state.selected_coworker_id)
        .to_string();
    let bot_picker_pills: Vec<_> = state
        .coworkers
        .iter()
        .map(|cw| {
            let active = cw.id == selected_bot_id;
            let bot_id = cw.id.clone();
            div()
                .id(SharedString::from(format!("routine-bot-pick-{}", cw.id)))
                .px_2p5()
                .py(px(3.5))
                .rounded_full()
                .cursor_pointer()
                .bg(if active { theme.accent } else { theme.sunk })
                .border_1()
                .border_color(if active { theme.accent } else { theme.line })
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active { theme.accent_ink } else { theme.soft })
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.state.routine_selected_bot_id = Some(bot_id.clone());
                    cx.notify();
                }))
                .child(cw.name.clone())
        })
        .collect();

    let active_plugins = active_connected_plugins_count(
        &state.plugin_directory,
        &state.custom_mcp_plugins,
        &shell.secrets,
    );

    let routine_rows: Vec<_> = state
        .routines
        .iter()
        .map(|rtn| {
            let bound_bot_id = rtn.effective_bot_id();
            let cw_name = state
                .coworker_by_id(bound_bot_id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| bound_bot_id.to_string());
            let title = rtn.title.clone().unwrap_or_else(|| rtn.instruction.clone());
            let rtn_id_run = rtn.id.clone();
            let rtn_id_toggle = rtn.id.clone();
            let rtn_id_cloud = rtn.id.clone();
            let rtn_id_del = rtn.id.clone();
            let rtn_id_bot = rtn.id.clone();
            let enabled = rtn.enabled;
            let cloud_247 = rtn.run_when_offline;
            let can_switch_bot = state.coworkers.len() > 1;
            let last_run_label = rtn
                .last_run
                .as_ref()
                .and_then(|lr| lr.at.as_ref())
                .map(|at| format!("Last run: {at}"))
                .unwrap_or_else(|| "Not run yet".into());
            let last_summary = rtn
                .last_summary
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_3()
                .p_4()
                .rounded_xl()
                .bg(theme.surface)
                .border_1()
                .border_color(theme.line)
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
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("routine-cloud-{}", rtn.id)))
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(if cloud_247 { theme.info_bg } else { theme.sunk })
                                        .border_1()
                                        .border_color(if cloud_247 {
                                            theme.info_ink
                                        } else {
                                            theme.line
                                        })
                                        .text_color(if cloud_247 {
                                            theme.info_ink
                                        } else {
                                            theme.muted
                                        })
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.toggle_routine_cloud_sync(
                                                rtn_id_cloud.clone(),
                                                cx,
                                            );
                                        }))
                                        .child(if cloud_247 {
                                            "24/7 Cloud"
                                        } else {
                                            "Local only"
                                        }),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(if enabled { theme.ok_bg } else { theme.sunk })
                                        .text_color(if enabled {
                                            theme.ok_ink
                                        } else {
                                            theme.muted
                                        })
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(if enabled { "Active" } else { "Paused" }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("routine-bot-{}", rtn.id)))
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line)
                                        .text_xs()
                                        .text_color(theme.soft)
                                        .when(can_switch_bot, |el| {
                                            el.cursor_pointer().on_click(cx.listener(
                                                move |this, _ev, _window, cx| {
                                                    if let Some(new_bot) =
                                                        this.state.cycle_routine_bot(&rtn_id_bot)
                                                    {
                                                        this.persist_state();
                                                        this.state.status_banner = Some(format!(
                                                            "Assigned routine to {new_bot}."
                                                        ));
                                                        cx.notify();
                                                    }
                                                },
                                            ))
                                        })
                                        .child(if can_switch_bot {
                                            format!("Bot: {cw_name} ↻")
                                        } else {
                                            format!("Bot: {cw_name}")
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.soft)
                                .child(rtn.instruction.clone()),
                        )
                        .child(div().text_xs().text_color(theme.muted).child(format!(
                            "{} ({}) · {}",
                            rtn.schedule, rtn.timezone, last_run_label
                        )))
                        .when_some(last_summary, |el, summary| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.soft)
                                    .child(format!("Last output: {summary}")),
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
                                .id(SharedString::from(format!("run-routine-{}", rtn.id)))
                                .px_3()
                                .py(px(6.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.run_routine_now(rtn_id_run.clone(), cx);
                                }))
                                .child("Run now"),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("toggle-routine-{}", rtn.id)))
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
                                    if let Some(now_on) =
                                        this.state.toggle_routine_enabled(&rtn_id_toggle)
                                    {
                                        this.persist_state();
                                        this.state.status_banner = Some(if now_on {
                                            "Routine resumed.".into()
                                        } else {
                                            "Routine paused.".into()
                                        });
                                        cx.notify();
                                    }
                                }))
                                .child(if enabled { "Pause" } else { "Resume" }),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("delete-routine-{}", rtn.id)))
                                .px_3()
                                .py(px(6.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.danger_bg)
                                .text_color(theme.danger_ink)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    delete_routine_by_id(&mut this.state, &rtn_id_del);
                                    this.persist_state();
                                    cx.notify();
                                }))
                                .child("Delete"),
                        ),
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
                        .items_end()
                        .justify_between()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(22.0))
                                        .line_height(px(28.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child("Routines"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(theme.soft)
                                        .child("Schedule autonomous Bot checks in plain English."),
                                ),
                        )
                        .child(
                            div()
                                .px_3()
                                .py(px(4.5))
                                .rounded_full()
                                .bg(theme.ok_bg)
                                .border_1()
                                .border_color(theme.line)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ok_ink)
                                .child(format!(
                                    "24/7 scheduler active · {} plugin{} ready",
                                    active_plugins,
                                    if active_plugins == 1 { "" } else { "s" }
                                )),
                        ),
                )
                // One-box routine input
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
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(div().flex_1().min_w_0().child(shell.routine_input.clone()))
                                .child(
                                    div()
                                        .id("routine-read-btn")
                                        .px_4()
                                        .py_2()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.routine_draft_input =
                                                this.routine_input.read(cx).text().to_string();
                                            evaluate_routine_input(&mut this.state);
                                            cx.notify();
                                        }))
                                        .child("Preview"),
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
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.muted)
                                        .child("Run with Bot:"),
                                )
                                .children(bot_picker_pills),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .children(preset_chips),
                        ),
                )
                .when_some(reading_card, |el, card| el.child(card))
                // Saved routines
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
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.soft)
                                        .child("Saved"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .child(format!("{}", state.routines.len())),
                                ),
                        )
                        .child(if routine_rows.is_empty() {
                            div()
                                .p_4()
                                .rounded_xl()
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line)
                                .text_size(px(13.0))
                                .text_color(theme.soft)
                                .child("No routines yet.")
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .children(routine_rows)
                                .into_any_element()
                        }),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;

    #[test]
    fn offline_routine_reader_produces_ready_needs_more_refused_and_not_routine() {
        assert!(matches!(
            read_routine_sentence_offline("Every weekday at 9am summarize open PRs"),
            RoutineReading::Ready { .. }
        ));
        assert!(matches!(
            read_routine_sentence_offline("Tell me when invoices fail"),
            RoutineReading::NeedsMore { .. }
        ));
        assert!(matches!(
            read_routine_sentence_offline("Every 5 minutes check production status"),
            RoutineReading::Refused { .. }
        ));
        assert_eq!(
            read_routine_sentence_offline("hello world"),
            RoutineReading::NotRoutine
        );
    }

    #[test]
    fn creates_toggles_and_deletes_routine_in_app_state() {
        let mut state = AppState::bootstrap();
        let initial = state.routines.len();
        state.routine_draft_input = "Every weekday at 9am summarize open PRs".into();
        let reading = evaluate_routine_input(&mut state);
        let RoutineReading::Ready { draft } = reading else {
            panic!("expected Ready reading");
        };

        let created = create_routine_from_draft(&mut state, &draft);
        assert_eq!(state.routines.len(), initial + 1);
        assert!(state.routine_reading.is_none());

        assert_eq!(state.toggle_routine_enabled(&created.id), Some(false));
        assert_eq!(state.toggle_routine_enabled(&created.id), Some(true));

        assert!(delete_routine_by_id(&mut state, &created.id));
        assert_eq!(state.routines.len(), initial);
    }

    #[test]
    fn creates_strictly_scoped_bot_and_group_routines_and_applies_cadence_presets() {
        assert_eq!(
            apply_cadence_preset(
                "",
                "Every 30 minutes",
                "Every 30 minutes check Gmail and draft replies"
            ),
            "Every 30 minutes check Gmail and draft replies"
        );
        assert_eq!(
            apply_cadence_preset(
                "check GitHub PRs",
                "Weekdays at 8:30",
                "Weekdays at 8:30 review priorities"
            ),
            "Weekdays at 8:30 check GitHub PRs"
        );
        assert_eq!(
            apply_cadence_preset(
                "Every 30 minutes check GitHub PRs",
                "Every hour",
                "Every hour summarize"
            ),
            "Every hour check GitHub PRs"
        );

        let mut state = AppState::bootstrap();
        let mut coding = state.coworkers[0].clone();
        coding.id = "cw-coding".into();
        coding.name = "Code Specialist".into();
        coding.is_orchestrator = false;
        state.coworkers.push(coding);
        let group = state
            .create_bot_group(
                "Launch Squad".into(),
                vec![ORCHESTRATOR_BOT_ID.into(), "cw-coding".into()],
            )
            .unwrap();

        let RoutineReading::Ready { draft: bot_draft } =
            read_routine_sentence_offline("Every 30 minutes check Gmail and draft replies")
        else {
            panic!("expected ready bot draft");
        };
        let bot_rtn = create_routine_for_target(
            &mut state,
            &bot_draft,
            RoutineTargetScope::Bot(ORCHESTRATOR_BOT_ID.into()),
        );
        assert!(bot_rtn.belongs_to_bot(ORCHESTRATOR_BOT_ID));
        assert!(!bot_rtn.is_group_routine());

        let RoutineReading::Ready { draft: grp_draft } =
            read_routine_sentence_offline("Weekdays at 8:30 run team standup")
        else {
            panic!("expected ready group draft");
        };
        assert_eq!(grp_draft.cron.as_deref(), Some("30 8 * * 1-5"));
        let grp_rtn = create_routine_for_target(
            &mut state,
            &grp_draft,
            RoutineTargetScope::Group(group.id.clone()),
        );
        assert!(grp_rtn.belongs_to_group(&group.id));
        assert!(!grp_rtn.belongs_to_bot(ORCHESTRATOR_BOT_ID));
        assert_eq!(state.routines_for_bot(ORCHESTRATOR_BOT_ID).len(), 1);
        assert_eq!(state.routines_for_group(&group.id).len(), 1);
    }
}
