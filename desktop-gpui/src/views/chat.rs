use crate::api::{ChatMessage, EignaModelTier, DEFAULT_EIGNA_MODEL_ID};
use crate::avatar::{derive_coworker_bot_dna, embedded_image_for};
use crate::bot_spawner::SpawnDecision;
use crate::engines::{EngineKind, ReasoningEffort, SetCoworkerEnginePayload};
use crate::harness_icons::{render_harness_avatar_badge, render_harness_inline_icon};
use crate::plugin_icons::plugin_icon_for;
use crate::state::{AppState, SettingsTab, EIGNA_ACCOUNT_ENGINE_ID};
use crate::theme::EignaBotsTheme;
use crate::turns::{extract_sent_files, sanitize_markdown_links, server_carries_turn, ChannelWork};
use crate::views::approvals::apply_approval_decision;
use crate::views::shell::EignaBotsShell;
use gpui::{
    div, img, prelude::*, px, AnyElement, ClipboardItem, Context, FontWeight, ObjectFit,
    SharedString,
};
use std::time::{SystemTime, UNIX_EPOCH};

/// Condenses a notable routing receipt into a quiet 2-3 word badge for Chat messages.
/// Routine private/local receipts return `None` so chat messages stay uncluttered.
pub fn compact_receipt_label(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("blocked") {
        return Some("Blocked · Private".into());
    }
    if lower.contains("redacted") {
        return Some("Shielded · Redacted".into());
    }
    if lower.contains("markets") {
        return Some("Private · Markets".into());
    }
    if lower.contains("eigna-only")
        || lower.contains("0 bytes")
        || lower.contains("private · local")
        || lower.contains("local model")
    {
        return None;
    }
    if let Some((_, tail)) = raw.rsplit_once(" · ") {
        let trimmed = tail.trim();
        if !trimmed.is_empty() && trimmed.len() <= 24 {
            return Some(format!("Shielded · {trimmed}"));
        }
    }
    Some("Shielded".into())
}

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Select a conversation by ID, clear its unread indicator, align the active Bot,
/// and restore any unacked first message.
pub fn select_conversation(state: &mut AppState, conversation_id: &str) -> bool {
    let Some(conv) = state.conversations.iter().find(|c| c.id == conversation_id) else {
        return false;
    };
    let conv_id = conv.id.clone();
    let cw_id = conv.coworker_id.clone();
    state.selected_conversation_id = conv_id.clone();
    state.selected_coworker_id = cw_id;
    state.clear_conversation_unread(&conv_id);
    if let Some(cw) = state.coworker_by_id(&state.selected_coworker_id) {
        state.computer.active_coworker = cw.name.clone();
    }

    let delivered = !state.messages_for(conversation_id).is_empty();
    if let Some(restored) =
        state
            .kept_first_messages
            .put_back(conversation_id, delivered, current_epoch_ms())
    {
        state.composer_draft = restored;
    }
    true
}

/// Append a trimmed user message to the active conversation, update title/preview,
/// and enter thinking state.
pub fn append_user_message(state: &mut AppState, raw_content: &str) -> Option<ChatMessage> {
    let content = raw_content.trim();
    if content.is_empty() {
        return None;
    }

    let channel_id = state.selected_conversation_id.clone();
    let agent_id = state.selected_coworker_id.clone();
    let is_first = state.messages_for(&channel_id).is_empty();
    state.begin_user_turn(&channel_id, content, current_epoch_ms());

    let next_num = state.messages_for(&channel_id).len() + 1;
    let message = ChatMessage {
        id: format!("m-{next_num}"),
        role: "user".into(),
        content: content.to_string(),
        timestamp: "Just now".into(),
        engine_label: None,
        routing_receipt: None,
        reasoning_content: None,
    };

    state.push_message(&channel_id, message.clone());
    state.composer_draft.clear();
    state.set_carried_work(vec![ChannelWork {
        kind: "turn".into(),
        run_id: Some(format!("run-{next_num}")),
        agent_id: Some(agent_id),
        label: Some("Thinking…".into()),
    }]);

    if let Some(conv) = state.conversations.iter_mut().find(|c| c.id == channel_id) {
        if is_first || conv.title == "New conversation" {
            let one_line: String = content.split_whitespace().collect::<Vec<_>>().join(" ");
            conv.title = one_line.chars().take(64).collect();
        }
        conv.preview = content.chars().take(110).collect();
        conv.updated_at = "Now".into();
    }

    Some(message)
}

/// Stops the currently running turn and clears thinking state.
pub fn stop_active_turn(state: &mut AppState) {
    let agent_id = state.selected_coworker_id.clone();
    let thread_id = state.selected_conversation_id.clone();
    if state.health.ok {
        let _ = state.client.stop_carried_turn(&agent_id, &thread_id);
    }
    state.ack_turn_started(&thread_id);
    state.mark_turn_stopped();
    state.status_banner = Some("Stopped active turn.".into());
}

/// Cycles the active Bot's bound engine between Eigna default and connected accounts.
pub fn cycle_coworker_engine(state: &mut AppState, agent_id: &str) -> String {
    let current_id = state
        .engine_binding_for(agent_id)
        .and_then(|b| b.engine_account_id.clone());

    let mut choices: Vec<Option<String>> = vec![None];
    for acc in &state.engine_accounts {
        choices.push(Some(acc.id.clone()));
    }

    let current_idx = choices.iter().position(|c| *c == current_id).unwrap_or(0);
    let next_account_id = choices[(current_idx + 1) % choices.len()].clone();

    if state.health.ok {
        let payload = SetCoworkerEnginePayload {
            engine_account_id: next_account_id.clone(),
            model_override: None,
        };
        let _ = state.client.set_coworker_engine(agent_id, &payload);
    }

    state.set_coworker_engine(agent_id, next_account_id, None);
    let label = state.active_engine_label(agent_id);
    state.status_banner = Some(format!("Switched Bot harness to {label}."));
    label
}

/// Count currently enabled workspace plugins.
pub fn active_plugins_count(state: &AppState) -> usize {
    state
        .plugin_directory
        .apps
        .iter()
        .filter(|p| p.enabled)
        .count()
}

/// Resolve the display label for the active Eigna model (if any synced).
pub fn active_model_label(state: &AppState) -> String {
    if let Some(selected) = &state.selected_model_id {
        if let Some(m) = state.models.iter().find(|m| &m.id == selected) {
            return format!("{} · {}", m.name, m.version);
        }
        return selected.clone();
    }
    match state.models.first() {
        Some(m) => format!("{} · {}", m.name, m.version),
        None => "Standalone".into(),
    }
}

pub fn render_chat(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let active_conv = state
        .conversations
        .iter()
        .find(|c| c.id == state.selected_conversation_id)
        .or_else(|| state.conversations.first());

    let active_cw_id = active_conv
        .map(|c| c.coworker_id.as_str())
        .unwrap_or(state.selected_coworker_id.as_str());

    let active_cw = state
        .coworker_by_id(active_cw_id)
        .or_else(|| state.coworkers.first());

    let (cw_id, cw_name, cw_desc, cw_outfit) = match active_cw {
        Some(cw) => (
            cw.id.as_str(),
            cw.name.as_str(),
            cw.responsibilities
                .first()
                .map(|s| s.as_str())
                .unwrap_or(cw.role.as_str()),
            cw.outfit_id.as_deref(),
        ),
        None => (
            "cw-general",
            "General Assistant",
            "Ready to help.",
            Some("b01"),
        ),
    };

    let conv_id = active_conv
        .map(|c| c.id.as_str())
        .unwrap_or(state.selected_conversation_id.as_str());
    let active_bot = derive_coworker_bot_dna(&state.company, cw_id, cw_outfit);
    let active_engine_label = shell.effective_engine_label_for_conversation(conv_id);
    let picker_model_label = state.conversation_picker_model_label(conv_id);
    let active_effort = state.coworker_reasoning_effort(cw_id);
    let active_engine_kind = state.resolved_engine_kind_for_conversation(conv_id);
    let active_placement = state.bot_device_placement(cw_id);
    let chat_device_dot = if active_placement.online {
        theme.ok_ink
    } else {
        theme.muted
    };
    let chat_device_label = if active_placement.is_cloud_vm || active_placement.is_current_device {
        active_placement.label.clone()
    } else {
        format!(
            "{} · {}",
            active_placement.label,
            active_placement.transport.short_label()
        )
    };
    let is_carrying_turn = state.thinking || server_carries_turn(&state.carried_work);
    let carried_turn_label = state
        .carried_work
        .iter()
        .find(|w| w.kind == "turn")
        .and_then(|w| w.label.clone())
        .unwrap_or_else(|| "Thinking…".into());

    let messages = state.active_messages();
    let has_draft_or_file =
        !state.composer_draft.trim().is_empty() || state.attached_file.is_some();

    let message_rows: Vec<_> = messages
        .iter()
        .enumerate()
        .map(|(idx, msg)| {
            let is_user = msg.role == "user";
            let safe_text = sanitize_markdown_links(&msg.content);
            let sent_files = extract_sent_files(&msg.content);

            let file_chips: Vec<_> = sent_files
                .into_iter()
                .enumerate()
                .map(|(fidx, file)| {
                    let file_name = file.name.clone();
                    let file_url = file.url.clone();
                    div()
                        .id(SharedString::from(format!("sent-file-{}-{}", msg.id, fidx)))
                        .px_3()
                        .py_1p5()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line_strong)
                        .hover(|s| s.bg(theme.sunk))
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.state.status_banner =
                                Some(format!("Attachment: {file_name} ({file_url})"));
                            cx.notify();
                        }))
                        .child("📎")
                        .child(file.name)
                })
                .collect();

            if is_user {
                div()
                    .w_full()
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .max_w(px(480.0))
                            .px_4()
                            .py_3()
                            .rounded(px(16.0))
                            .bg(theme.surface_2)
                            .border_1()
                            .border_color(theme.hairline_subtle)
                            .text_color(theme.ink)
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .text_sm()
                                    .line_height(px(21.0))
                                    .child(safe_text),
                            ),
                    )
                    .into_any_element()
            } else {
                let copy_text = msg.content.clone();
                let msg_id_helpful = msg.id.clone();
                let is_helpful = state.helpful_message_ids.contains(&msg.id);
                let prev_prompt = messages[..idx]
                    .iter()
                    .rev()
                    .find(|m| m.role == "user")
                    .map(|m| m.content.clone())
                    .unwrap_or_else(|| "Conversation prompt".into());
                let learn_reply = msg.content.clone();
                let learn_cw_id = cw_id.to_string();
                let engine_badge = msg.engine_label.clone();
                let routing_receipt = msg.routing_receipt.clone();
                let thinking_trace = msg
                    .reasoning_content
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(sanitize_markdown_links);
                let thinking_expanded = state.expanded_thinking_ids.contains(&msg.id);
                let msg_id_thinking = msg.id.clone();
                let learning_obs = state
                    .observation_for_message(&state.selected_conversation_id, &msg.id)
                    .cloned();
                let obs_status_chip: Option<(&'static str, gpui::Rgba, gpui::Rgba)> =
                    learning_obs.as_ref().map(|obs| {
                        if obs.skipped {
                            ("Skipped", theme.sunk, theme.muted)
                        } else if obs.accepted {
                            ("Useful · v(n+1)", theme.ok_bg, theme.ok_ink)
                        } else if obs.synced {
                            ("Synced · v(n+1)", theme.info_bg, theme.info_ink)
                        } else {
                            ("Queued for v(n+1)", theme.info_bg, theme.info_ink)
                        }
                    });

                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when(
                        routing_receipt.is_some()
                            || engine_badge.is_some()
                            || obs_status_chip.is_some(),
                        |el| {
                            let meta_pill = if let Some(receipt) = routing_receipt {
                                let is_redacted = receipt.contains("Redacted");
                                let (pill_bg, pill_ink) = if is_redacted {
                                    (theme.warn_bg, theme.warn_ink)
                                } else {
                                    (theme.ok_bg, theme.ok_ink)
                                };
                                compact_receipt_label(&receipt)
                                    .map(|label| (label, pill_bg, pill_ink))
                            } else {
                                engine_badge.map(|badge| (badge, theme.sunk, theme.muted))
                            };
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .gap_2()
                                    .when_some(meta_pill, |row, (label, pill_bg, pill_ink)| {
                                        row.child(
                                            div()
                                                .px_2p5()
                                                .py(px(2.0))
                                                .rounded_full()
                                                .bg(pill_bg)
                                                .text_size(px(11.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(pill_ink)
                                                .child(label),
                                        )
                                    })
                                    .when_some(
                                        obs_status_chip,
                                        |row, (obs_label, obs_bg, obs_ink)| {
                                            row.child(
                                                div()
                                                    .px_2p5()
                                                    .py(px(2.0))
                                                    .rounded_full()
                                                    .bg(obs_bg)
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(obs_ink)
                                                    .child(obs_label),
                                            )
                                        },
                                    )
                                    .child(
                                        div()
                                            .font_family(crate::theme::ui_mono_font_family())
                                            .text_size(px(11.0))
                                            .text_color(theme.ink_faint)
                                            .child(msg.timestamp.clone()),
                                    ),
                            )
                        },
                    )
                    // Collapsible "Thinking" reasoning trace when present
                    .when_some(thinking_trace, |el, reasoning| {
                        el.child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div().flex().items_center().child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "msg-thinking-toggle-{}",
                                                msg_id_thinking
                                            )))
                                            .px_2p5()
                                            .py(px(3.0))
                                            .rounded_lg()
                                            .cursor_pointer()
                                            .bg(theme.sunk)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| {
                                                s.border_color(theme.line_strong)
                                                    .text_color(theme.ink)
                                            })
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.soft)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.state
                                                    .toggle_thinking_expanded(&msg_id_thinking);
                                                cx.notify();
                                            }))
                                            .child(if thinking_expanded {
                                                "▾ Thinking"
                                            } else {
                                                "▸ Thinking"
                                            }),
                                    ),
                                )
                                .when(thinking_expanded, |box_el| {
                                    box_el.child(
                                        div()
                                            .w_full()
                                            .px_3p5()
                                            .py_2p5()
                                            .rounded_lg()
                                            .bg(theme.sunk)
                                            .border_l_2()
                                            .border_color(theme.line_strong)
                                            .text_xs()
                                            .line_height(px(18.0))
                                            .text_color(theme.soft)
                                            .child(reasoning),
                                    )
                                }),
                        )
                    })
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_sm()
                            .line_height(px(22.0))
                            .text_color(theme.ink)
                            .child(safe_text),
                    )
                    .when(!file_chips.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .children(file_chips),
                        )
                    })
                    // Live wired action buttons: Copy, Helpful, Add to auto-learning
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .text_xs()
                            .child(
                                div()
                                    .id(SharedString::from(format!("msg-copy-{}", msg.id)))
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_color(theme.muted)
                                    .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy_text.clone(),
                                        ));
                                        this.state.status_banner = Some("Copied.".into());
                                        cx.notify();
                                    }))
                                    .child("Copy"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("msg-helpful-{}", msg.id)))
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(if is_helpful {
                                        theme.ok_bg
                                    } else {
                                        gpui::rgba(0x00000000)
                                    })
                                    .text_color(if is_helpful {
                                        theme.ok_ink
                                    } else {
                                        theme.muted
                                    })
                                    .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        let marked =
                                            this.state.toggle_helpful_message(&msg_id_helpful);
                                        this.persist_state();
                                        this.state.status_banner = Some(if marked {
                                            "Marked helpful.".into()
                                        } else {
                                            "Cleared mark.".into()
                                        });
                                        cx.notify();
                                    }))
                                    .child(if is_helpful { "✓ Helpful" } else { "Helpful" }),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("msg-learn-{}", msg.id)))
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_color(theme.muted)
                                    .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.state.add_to_auto_learning(
                                            &learn_cw_id,
                                            prev_prompt.clone(),
                                            learn_reply.clone(),
                                        );
                                        this.persist_state();
                                        this.state.status_banner = Some("Saved to Models.".into());
                                        cx.notify();
                                    }))
                                    .child("Save"),
                            )
                            .when_some(learning_obs, |row, obs| {
                                let obs_id_useful = obs.id.clone();
                                let obs_id_skip = obs.id.clone();
                                let obs_accepted = obs.accepted && !obs.skipped;
                                let obs_skipped = obs.skipped;
                                row.child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "msg-vnext-useful-{}",
                                            msg.id
                                        )))
                                        .px_2p5()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(if obs_accepted {
                                            theme.ok_bg
                                        } else {
                                            theme.sunk
                                        })
                                        .border_1()
                                        .border_color(if obs_accepted {
                                            theme.ok_ink
                                        } else {
                                            theme.line
                                        })
                                        .text_color(if obs_accepted {
                                            theme.ok_ink
                                        } else {
                                            theme.soft
                                        })
                                        .font_weight(FontWeight::MEDIUM)
                                        .hover(|s| s.text_color(theme.ink))
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.set_learning_observation_feedback(
                                                obs_id_useful.clone(),
                                                !obs_accepted,
                                                false,
                                                cx,
                                            );
                                        }))
                                        .child(if obs_accepted {
                                            "✓ Useful for v(n+1)"
                                        } else {
                                            "Useful for v(n+1)"
                                        }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "msg-vnext-skip-{}",
                                            msg.id
                                        )))
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(if obs_skipped {
                                            theme.sunk
                                        } else {
                                            gpui::rgba(0x00000000)
                                        })
                                        .text_color(if obs_skipped {
                                            theme.ink
                                        } else {
                                            theme.muted
                                        })
                                        .hover(|s| s.bg(theme.sunk).text_color(theme.ink))
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.set_learning_observation_feedback(
                                                obs_id_skip.clone(),
                                                false,
                                                !obs_skipped,
                                                cx,
                                            );
                                        }))
                                        .child(if obs_skipped {
                                            "Skipped"
                                        } else {
                                            "Skip learning"
                                        }),
                                )
                            }),
                    )
                    .into_any_element()
            }
        })
        .collect();

    // Build anchored top-right Model + Reasoning Effort dropdown popover when open (per conversation).
    let anchored_picker_overlay: Option<AnyElement> = if state.engine_picker_open {
        let mut model_rows: Vec<AnyElement> = Vec::new();
        let (current_bound_id, current_model_override) =
            state.effective_binding_for_conversation(conv_id);
        let bound_to_external_harness = current_bound_id
            .as_deref()
            .is_some_and(|id| id != EIGNA_ACCOUNT_ENGINE_ID);

        // Build canonical Eigna model list: Eigna Base first, then all synced Company & Custom models.
        let mut eigna_entries: Vec<(String, String, EignaModelTier, String)> = Vec::new();
        let has_base_in_synced = state.models.iter().any(|m| m.id == DEFAULT_EIGNA_MODEL_ID);
        if !has_base_in_synced {
            eigna_entries.push((
                DEFAULT_EIGNA_MODEL_ID.to_string(),
                "Eigna Base".to_string(),
                EignaModelTier::Base,
                "ready".to_string(),
            ));
        }
        for m in &state.models {
            eigna_entries.push((m.id.clone(), m.name.clone(), m.tier, m.status.clone()));
        }

        let effective_eigna_id = current_model_override
            .as_deref()
            .or(state.selected_model_id.as_deref())
            .or_else(|| state.models.first().map(|m| m.id.as_str()))
            .unwrap_or(DEFAULT_EIGNA_MODEL_ID);

        for (model_id, model_name, tier, status) in eigna_entries {
            let is_active = !bound_to_external_harness && effective_eigna_id == model_id.as_str();
            let click_model_id = model_id.clone();
            let click_model_name = model_name.clone();
            let conv_for_model = conv_id.to_string();
            let tier_label = tier.label();
            let status_note = if status != "ready" {
                Some(status)
            } else {
                None
            };
            let icon_el: AnyElement = match plugin_icon_for("eigna") {
                Some(icon) => img(icon)
                    .size(px(16.0))
                    .rounded(px(4.0))
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                None => div()
                    .size(px(16.0))
                    .rounded_full()
                    .bg(theme.sunk)
                    .into_any_element(),
            };

            model_rows.push(
                div()
                    .id(SharedString::from(format!("picker-eigna-model-{model_id}")))
                    .px_2p5()
                    .py_2()
                    .rounded_lg()
                    .cursor_pointer()
                    .bg(if is_active {
                        theme.ok_bg
                    } else {
                        gpui::rgba(0x00000000)
                    })
                    .hover(|s| if is_active { s } else { s.bg(theme.sunk) })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2p5()
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        let eigna_acc_id = this
                            .state
                            .engine_accounts
                            .iter()
                            .find(|a| {
                                a.id == EIGNA_ACCOUNT_ENGINE_ID || a.kind == EngineKind::Eigna
                            })
                            .map(|a| a.id.clone());
                        this.state.set_conversation_engine(
                            &conv_for_model,
                            eigna_acc_id,
                            Some(click_model_id.clone()),
                        );
                        this.state.warming_model_id = None;
                        this.state.engine_picker_open = false;
                        this.persist_state();
                        this.state.status_banner = Some(format!("Using {click_model_name}."));
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_shrink_0().child(icon_el))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.5))
                                    .font_weight(if is_active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(theme.ink)
                                    .child(model_name),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .when_some(status_note, |el, st| {
                                el.child(
                                    div()
                                        .px_1p5()
                                        .py(px(1.0))
                                        .rounded_full()
                                        .bg(theme.warn_bg)
                                        .text_size(px(10.5))
                                        .text_color(theme.warn_ink)
                                        .child(st),
                                )
                            })
                            .child(
                                div()
                                    .px_1p5()
                                    .py(px(1.0))
                                    .rounded_full()
                                    .bg(theme.sunk)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.soft)
                                    .child(tier_label),
                            )
                            .when(is_active, |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ok_ink)
                                        .child("✓"),
                                )
                            }),
                    )
                    .into_any_element(),
            );
        }

        // Configured external providers grouped by connected account with official brand logo
        // and 1-click selection of ANY discovered model.
        let external_harnesses: Vec<_> = state
            .engine_accounts
            .iter()
            .filter(|a| a.id != EIGNA_ACCOUNT_ENGINE_ID)
            .collect();
        let mut harness_rows: Vec<AnyElement> = Vec::new();
        for acc in external_harnesses {
            let models = acc.available_models();
            let account_is_bound = current_bound_id.as_deref() == Some(acc.id.as_str());

            if models.is_empty() {
                let acc_id = acc.id.clone();
                let acc_label = acc.label.clone();
                let conv_for_acc = conv_id.to_string();
                let sub = acc.kind.label().to_string();

                harness_rows.push(
                    div()
                        .id(SharedString::from(format!("picker-acc-{}", acc.id)))
                        .px_2p5()
                        .py_2()
                        .rounded_lg()
                        .cursor_pointer()
                        .bg(if account_is_bound {
                            theme.ok_bg
                        } else {
                            gpui::rgba(0x00000000)
                        })
                        .hover(|s| {
                            if account_is_bound {
                                s
                            } else {
                                s.bg(theme.sunk)
                            }
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.state.set_conversation_engine(
                                &conv_for_acc,
                                Some(acc_id.clone()),
                                None,
                            );
                            this.state.engine_picker_open = false;
                            this.persist_state();
                            this.state.status_banner = Some(format!("Using {acc_label}."));
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .size(px(22.0))
                                        .flex_shrink_0()
                                        .rounded(px(6.0))
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.line)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(render_harness_inline_icon(
                                            acc.kind,
                                            state.theme_mode,
                                            13.0,
                                        )),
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
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(acc.label.clone()),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(11.0))
                                                .text_color(theme.muted)
                                                .child(sub),
                                        ),
                                ),
                        )
                        .when(account_is_bound, |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ok_ink)
                                    .child("✓"),
                            )
                        })
                        .into_any_element(),
                );
                continue;
            }

            // Provider group header with official brand logo + model count
            let model_count = models.len();
            harness_rows.push(
                div()
                    .pt_2()
                    .px_2()
                    .pb_1()
                    .border_t_1()
                    .border_color(theme.hairline_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(render_harness_inline_icon(acc.kind, state.theme_mode, 13.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.soft)
                                    .child(acc.label.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.muted)
                            .child(format!("{model_count}")),
                    )
                    .into_any_element(),
            );

            for (midx, model_id) in models.into_iter().enumerate() {
                let acc_id = acc.id.clone();
                let acc_label = acc.label.clone();
                let conv_for_model = conv_id.to_string();
                let click_model_id = model_id.clone();
                let is_active = account_is_bound
                    && (current_model_override.as_deref() == Some(model_id.as_str())
                        || (current_model_override.is_none()
                            && acc.model_id.as_deref() == Some(model_id.as_str())));

                harness_rows.push(
                    div()
                        .id(SharedString::from(format!(
                            "picker-acc-{}-m-{midx}",
                            acc.id
                        )))
                        .px_2p5()
                        .py_1p5()
                        .rounded_lg()
                        .cursor_pointer()
                        .bg(if is_active {
                            theme.ok_bg
                        } else {
                            gpui::rgba(0x00000000)
                        })
                        .hover(|s| if is_active { s } else { s.bg(theme.sunk) })
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.state.set_conversation_engine(
                                &conv_for_model,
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
                                .child(render_harness_inline_icon(acc.kind, state.theme_mode, 14.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(12.5))
                                        .font_weight(if is_active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .text_color(theme.ink)
                                        .child(model_id),
                                ),
                        )
                        .when(is_active, |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ok_ink)
                                    .child("✓"),
                            )
                        })
                        .into_any_element(),
                );
            }
        }

        // Reasoning effort 4-pill segmented row: Off | Low | Medium | High
        let effort_pills: Vec<AnyElement> = ReasoningEffort::ALL
            .into_iter()
            .map(|effort| {
                let is_selected = active_effort == effort;
                let agent_for_effort = cw_id.to_string();
                div()
                    .id(SharedString::from(format!(
                        "picker-effort-{}",
                        effort.wire_value()
                    )))
                    .flex_1()
                    .py_1p5()
                    .rounded_full()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .bg(if is_selected {
                        theme.accent
                    } else {
                        theme.sunk
                    })
                    .border_1()
                    .border_color(if is_selected {
                        theme.accent
                    } else {
                        theme.line
                    })
                    .text_color(if is_selected {
                        theme.accent_ink
                    } else {
                        theme.soft
                    })
                    .hover(|s| {
                        if is_selected {
                            s
                        } else {
                            s.text_color(theme.ink).border_color(theme.line_strong)
                        }
                    })
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.state
                            .set_coworker_reasoning_effort(&agent_for_effort, effort);
                        this.persist_state();
                        cx.notify();
                    }))
                    .child(effort.label())
                    .into_any_element()
            })
            .collect();

        let has_external_harnesses = !harness_rows.is_empty();

        Some(
            div()
                .id("chat-picker-backdrop")
                .absolute()
                .inset_0()
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.state.engine_picker_open = false;
                    cx.notify();
                }))
                .child(
                    div()
                        .id("chat-model-effort-popover")
                        .absolute()
                        .top(px(52.0))
                        .right(px(20.0))
                        .w(px(336.0))
                        .max_w_full()
                        .p_3()
                        .rounded(px(16.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line_strong)
                        .flex()
                        .flex_col()
                        .gap_3()
                        .on_click(|_ev, _window, cx| {
                            cx.stop_propagation();
                        })
                        // Models section
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .px_2()
                                        .pb_1()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.soft)
                                                .child("Models"),
                                        )
                                        .child(
                                            div()
                                                .id("picker-close-btn")
                                                .px_1p5()
                                                .cursor_pointer()
                                                .text_xs()
                                                .text_color(theme.muted)
                                                .hover(|s| s.text_color(theme.ink))
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.state.engine_picker_open = false;
                                                    cx.notify();
                                                }))
                                                .child("×"),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("picker-models-scroll")
                                        .max_h(px(360.0))
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .children(model_rows)
                                        .when(has_external_harnesses, |el| {
                                            el.child(
                                                div()
                                                    .pt_2()
                                                    .px_2()
                                                    .pb_1()
                                                    .border_t_1()
                                                    .border_color(theme.line)
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.muted)
                                                    .child("Harnesses"),
                                            )
                                            .children(harness_rows)
                                        }),
                                ),
                        )
                        // Reasoning effort row: Off | Low | Medium | High
                        .child(
                            div()
                                .pt_2p5()
                                .border_t_1()
                                .border_color(theme.line)
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .px_1()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.soft)
                                        .child("Reasoning effort"),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .children(effort_pills),
                                ),
                        )
                        // Manage Harnesses link
                        .child(
                            div()
                                .id("picker-manage-harnesses")
                                .pt_2()
                                .px_2()
                                .border_t_1()
                                .border_color(theme.line)
                                .cursor_pointer()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .hover(|s| s.text_color(theme.ink))
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.open_harnesses_settings();
                                    cx.notify();
                                }))
                                .child("+ Manage harnesses"),
                        ),
                )
                .into_any_element(),
        )
    } else {
        None
    };

    let header_pill_icon: AnyElement =
        render_harness_inline_icon(active_engine_kind, state.theme_mode, 15.0);

    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        // Top conversation header bar
        .child(
            div()
                .w_full()
                .px_5()
                .py_2p5()
                .border_b_1()
                .border_color(theme.hairline_subtle)
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .id("chat-top-face")
                                .size(px(28.0))
                                .flex_shrink_0()
                                .rounded_full()
                                .overflow_hidden()
                                .cursor_pointer()
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line)
                                .on_click({
                                    let id = cw_id.to_string();
                                    cx.listener(move |this, _ev, _window, cx| {
                                        this.state.inspected_coworker_id = Some(id.clone());
                                        cx.notify();
                                    })
                                })
                                .child(
                                    img(active_bot.image())
                                        .size_full()
                                        .rounded_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child(cw_name.to_string()),
                        )
                        .child(
                            div()
                                .id("chat-host-device-pill")
                                .flex_shrink_0()
                                .px_2()
                                .py(px(2.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line)
                                .hover(|s| s.bg(theme.raised))
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.open_settings(SettingsTab::Devices);
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .size(px(6.0))
                                        .rounded_full()
                                        .bg(chat_device_dot),
                                )
                                .child(chat_device_label),
                        )
                        .when(is_carrying_turn, |el| {
                            el.child(
                                div()
                                    .flex_shrink_0()
                                    .px_2p5()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .bg(theme.warn_bg)
                                    .text_color(theme.warn_ink)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Thinking"),
                            )
                        })
                        .child(
                            div()
                                .id("chat-eigna-only-pill")
                                .flex_shrink_0()
                                .px_2p5()
                                .py(px(2.0))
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
                                .text_color(if state.eigna_only_mode {
                                    theme.ok_ink
                                } else {
                                    theme.soft
                                })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.open_settings(SettingsTab::General);
                                    cx.notify();
                                }))
                                .child(if state.eigna_only_mode {
                                    "Private · Eigna"
                                } else {
                                    "Hybrid · Private in Eigna"
                                }),
                        ),
                )
                // Top-right OpenBot-style [icon] <Model Name> · <Effort> ⌄ pill + compact + New
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("chat-engine-selector-pill")
                                .h(px(30.0))
                                .px_3()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if state.engine_picker_open {
                                    theme.surface_3
                                } else {
                                    theme.surface_2
                                })
                                .border_1()
                                .border_color(if state.engine_picker_open {
                                    theme.line_strong
                                } else {
                                    theme.line
                                })
                                .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.engine_picker_open = !this.state.engine_picker_open;
                                    cx.notify();
                                }))
                                .child(div().flex_shrink_0().child(header_pill_icon))
                                .child(
                                    div()
                                        .max_w(px(190.0))
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(picker_model_label),
                                )
                                .child(div().text_xs().text_color(theme.ink_faint).child("·"))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.soft)
                                        .child(active_effort.label()),
                                )
                                .child(div().text_xs().text_color(theme.muted).child("▾")),
                        )
                        .child(
                            div()
                                .id("chat-new-thread-btn")
                                .h(px(30.0))
                                .px_2p5()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                                .on_click({
                                    let id = cw_id.to_string();
                                    cx.listener(move |this, _ev, window, cx| {
                                        this.start_new_conversation(Some(id.clone()), window, cx);
                                    })
                                })
                                .child("New chat"),
                        ),
                ),
        )
        // Live running turn banner with real Stop button
        .when(is_carrying_turn, |el| {
            el.child(
                div()
                    .w_full()
                    .px_5()
                    .py_2()
                    .bg(theme.warn_bg)
                    .border_b_1()
                    .border_color(theme.line)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.warn_ink)
                            .child(format!(
                                "●  {} · {} ({})",
                                cw_name, carried_turn_label, active_engine_label
                            )),
                    )
                    .child(
                        div()
                            .id("chat-stop-turn-btn")
                            .px_3()
                            .py_1()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.danger_bg)
                            .text_color(theme.danger_ink)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.stop_running_turn(cx);
                            }))
                            .child("Stop"),
                    ),
            )
        })
        // Centered thread column (max 640px)
        .child(
            div()
                .id("chat-thread-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .items_center()
                .px_6()
                .py_6()
                .child(
                    div()
                        .w(px(640.0))
                        .max_w_full()
                        .flex()
                        .flex_col()
                        .gap_6()
                        // Minimal Bot intro
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_4()
                                .child(
                                    div()
                                        .id("chat-hero-bot")
                                        .size(px(64.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .overflow_hidden()
                                        .cursor_pointer()
                                        .bg(theme.sunk)
                                        .border_2()
                                        .border_color(active_bot.accent_color())
                                        .on_click({
                                            let id = cw_id.to_string();
                                            cx.listener(move |this, _ev, _window, cx| {
                                                this.state.inspected_coworker_id = Some(id.clone());
                                                cx.notify();
                                            })
                                        })
                                        .child(
                                            img(active_bot.image())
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
                                                .text_size(px(18.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(cw_name.to_string()),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .text_size(px(13.0))
                                                .line_height(px(19.0))
                                                .text_color(theme.soft)
                                                .child(cw_desc.to_string()),
                                        ),
                                ),
                        )
                        // Thread messages (only show setup prompt if no model connected)
                        .when(
                            message_rows.is_empty()
                                && !is_carrying_turn
                                && active_engine_label == "No harness",
                            |el| {
                                el.child(
                                    div()
                                        .p_4()
                                        .rounded(px(16.0))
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
                                                .text_color(theme.soft)
                                                .child("Connect a harness to start."),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .id("chat-empty-open-harnesses")
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.state
                                                                    .open_harnesses_settings();
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Harnesses"),
                                                )
                                                .child(
                                                    div()
                                                        .id("chat-empty-open-settings")
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.surface)
                                                        .border_1()
                                                        .border_color(theme.line_strong)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink)
                                                        .on_click(cx.listener(
                                                            |this, _ev, _window, cx| {
                                                                this.state.open_settings(
                                                                    SettingsTab::General,
                                                                );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Settings"),
                                                ),
                                        ),
                                )
                            },
                        )
                        .when(!message_rows.is_empty() || is_carrying_turn, |el| {
                            el.child(div().flex().flex_col().gap_5().children(message_rows).when(
                                is_carrying_turn,
                                |el| {
                                    el.child(
                                        div()
                                            .px_4()
                                            .py_3()
                                            .rounded(px(14.0))
                                            .bg(theme.sunk)
                                            .border_1()
                                            .border_color(theme.line)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.soft)
                                                    .child("Thinking…"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.muted)
                                                    .child(active_engine_label.clone()),
                                            ),
                                    )
                                },
                            ))
                        })
                        // Inline Bot-Spawns-Bot proposals directly inside this conversation thread
                        .children(
                            state
                                .pending_spawn_proposals_for_conversation(
                                    &state.selected_conversation_id,
                                )
                                .into_iter()
                                .map(|proposal| {
                                    let decision = proposal.effective_decision();
                                    let is_reuse = decision.is_reuse();
                                    let harness_kind = decision.harness_kind();
                                    let badge_text = decision.badge_label();
                                    let sub_chip = match decision {
                                        SpawnDecision::UseHarnessModel {
                                            auto_connect_kind,
                                            ..
                                        } => {
                                            if auto_connect_kind.is_some() {
                                                "Auto-connects local CLI".to_string()
                                            } else {
                                                "External harness · Ready now".to_string()
                                            }
                                        }
                                        SpawnDecision::ReuseExistingModel { .. } => {
                                            "$0 extra training".to_string()
                                        }
                                        SpawnDecision::CreateNewSpecialistModel { .. } => {
                                            "Own weights · Dedicated specialist".to_string()
                                        }
                                    };
                                    let reason_text = decision.reason().to_string();
                                    let (badge_bg, badge_ink) = if is_reuse || harness_kind.is_some()
                                    {
                                        (theme.ok_bg, theme.ok_ink)
                                    } else {
                                        (theme.info_bg, theme.info_ink)
                                    };
                                    let pid_create = proposal.id.clone();
                                    let pid_switch = proposal.id.clone();
                                    let pid_dismiss = proposal.id.clone();
                                    let bot_name = proposal.proposed_name.clone();
                                    let bot_role = proposal.proposed_role.clone();
                                    let look_img = embedded_image_for(&proposal.outfit_id);

                                    div()
                                        .p_4()
                                        .rounded(px(16.0))
                                        .bg(theme.surface_1)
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
                                                        .gap_2p5()
                                                        .min_w_0()
                                                        .child(
                                                            div()
                                                                .relative()
                                                                .size(px(34.0))
                                                                .flex_shrink_0()
                                                                .child(
                                                                    img(look_img)
                                                                        .size_full()
                                                                        .rounded_full()
                                                                        .object_fit(
                                                                            ObjectFit::Cover,
                                                                        ),
                                                                )
                                                                .child(render_harness_avatar_badge(
                                                                    harness_kind
                                                                        .unwrap_or(EngineKind::Eigna),
                                                                    theme,
                                                                    state.theme_mode,
                                                                    theme.surface_1,
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .min_w_0()
                                                                .child(
                                                                    div()
                                                                        .text_size(px(14.0))
                                                                        .font_weight(
                                                                            FontWeight::SEMIBOLD,
                                                                        )
                                                                        .text_color(theme.ink)
                                                                        .child(bot_name),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(theme.muted)
                                                                        .child(bot_role),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "chat-spawn-dismiss-{}",
                                                            proposal.id
                                                        )))
                                                        .px_2()
                                                        .py(px(2.0))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .text_xs()
                                                        .text_color(theme.muted)
                                                        .hover(|s| {
                                                            s.bg(theme.sunk).text_color(theme.ink)
                                                        })
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                this.state.dismiss_spawn_proposal(
                                                                    &pid_dismiss,
                                                                );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("×"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .px_2p5()
                                                        .py(px(2.5))
                                                        .rounded_full()
                                                        .bg(badge_bg)
                                                        .flex()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(badge_ink)
                                                        .child(render_harness_inline_icon(
                                                            harness_kind
                                                                .unwrap_or(EngineKind::Eigna),
                                                            state.theme_mode,
                                                            13.0,
                                                        ))
                                                        .child(badge_text),
                                                )
                                                .child(
                                                    div()
                                                        .px_2p5()
                                                        .py(px(2.5))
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
                                                .child(reason_text),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_2()
                                                .pt_1()
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "chat-spawn-create-{}",
                                                            proposal.id
                                                        )))
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .on_click(cx.listener(
                                                            move |this, _ev, window, cx| {
                                                                this.trigger_create_bot_from_proposal(
                                                                    pid_create.clone(),
                                                                    window,
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child("Create Bot"),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "chat-spawn-switch-{}",
                                                            proposal.id
                                                        )))
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.surface_2)
                                                        .border_1()
                                                        .border_color(theme.line_strong)
                                                        .text_color(theme.ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .hover(|s| s.bg(theme.sunk))
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                this.state
                                                                    .toggle_spawn_proposal_choice(
                                                                        &pid_switch,
                                                                    );
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Switch choice"),
                                                ),
                                        )
                                }),
                        )
                        // Inline pending approvals directly inside this conversation thread (UX.3)
                        .children(
                            state
                                .pending_approvals_for_conversation(&state.selected_conversation_id)
                                .into_iter()
                                .map(|item| {
                                    let approve_id = item.id.clone();
                                    let hold_id = item.id.clone();
                                    div()
                                        .p_4()
                                        .rounded(px(16.0))
                                        .bg(theme.warn_bg)
                                        .border_1()
                                        .border_color(theme.warn_ink)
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
                                                        .child(
                                                            div()
                                                                .size(px(8.0))
                                                                .rounded_full()
                                                                .bg(theme.warn_ink),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(13.5))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(theme.ink)
                                                                .child(item.title.clone()),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py(px(1.5))
                                                        .rounded_full()
                                                        .bg(theme.raised)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.warn_ink)
                                                        .child("Approval needed"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .line_height(px(18.0))
                                                .text_color(theme.soft)
                                                .child(item.detail.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .pt_1()
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "chat-inline-approve-{}",
                                                            item.id
                                                        )))
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                apply_approval_decision(
                                                                    &mut this.state,
                                                                    &approve_id,
                                                                    true,
                                                                );
                                                                this.persist_state();
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Approve"),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "chat-inline-hold-{}",
                                                            item.id
                                                        )))
                                                        .px_3p5()
                                                        .py_1p5()
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.raised)
                                                        .border_1()
                                                        .border_color(theme.line_strong)
                                                        .text_color(theme.ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                apply_approval_decision(
                                                                    &mut this.state,
                                                                    &hold_id,
                                                                    false,
                                                                );
                                                                this.persist_state();
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child("Hold"),
                                                ),
                                        )
                                }),
                        ),
                ),
        )
        // Floating bottom Composer pill + optional warming fallback banner + Engine Picker Popover
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .px_6()
                .pb_5()
                .when_some(state.warming_model_id.clone(), |el, _warming_id| {
                    let conv_for_fallback = conv_id.to_string();
                    el.child(
                        div()
                            .w(px(640.0))
                            .max_w_full()
                            .mb_2()
                            .px_4()
                            .py_2p5()
                            .rounded(px(14.0))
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
                                    .min_w_0()
                                    .text_xs()
                                    .line_height(px(17.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.warn_ink)
                                    .child("Your company model is waking up (~12 min). Switch to Eigna Base to keep working now."),
                            )
                            .child(
                                div()
                                    .id("chat-fallback-eigna-base")
                                    .flex_shrink_0()
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        let eigna_acc_id = this
                                            .state
                                            .engine_accounts
                                            .iter()
                                            .find(|a| {
                                                a.id == EIGNA_ACCOUNT_ENGINE_ID
                                                    || a.kind == EngineKind::Eigna
                                            })
                                            .map(|a| a.id.clone());
                                        this.state.set_conversation_engine(
                                            &conv_for_fallback,
                                            eigna_acc_id,
                                            Some(DEFAULT_EIGNA_MODEL_ID.into()),
                                        );
                                        this.state.warming_model_id = None;
                                        this.persist_state();
                                        this.state.status_banner =
                                            Some("Switched to Eigna Base.".into());
                                        cx.notify();
                                    }))
                                    .child("Use Eigna Base"),
                            ),
                    )
                })
                .child(
                    div()
                        .w(px(640.0))
                        .max_w_full()
                        .p_3p5()
                        .rounded(px(20.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .hover(|s| s.border_color(theme.line_strong))
                        .flex()
                        .flex_col()
                        .gap_3()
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
                                            .id("chat-clear-attachment")
                                            .px_1p5()
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(theme.muted)
                                            .hover(|s| s.text_color(theme.ink))
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.state.attached_file = None;
                                                cx.notify();
                                            }))
                                            .child("×"),
                                    ),
                            )
                        })
                        .child(shell.chat_composer.clone())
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
                                                .id("chat-attach-file-btn")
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
                                                .id("chat-spawn-bot-btn")
                                                .px_2p5()
                                                .py_1()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .border_1()
                                                .border_color(theme.line)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.soft)
                                                .hover(|s| {
                                                    s.bg(theme.sunk)
                                                        .border_color(theme.line_strong)
                                                        .text_color(theme.ink)
                                                })
                                                .on_click(cx.listener(
                                                    |this, _ev, window, cx| {
                                                        this.trigger_inline_spawn_from_composer(
                                                            window, cx,
                                                        );
                                                    },
                                                ))
                                                .child("Spawn Bot"),
                                        ),
                                )
                                .child(div().flex().items_center().gap_2().child(
                                    if is_carrying_turn {
                                        div()
                                            .id("chat-composer-stop")
                                            .px_3()
                                            .py_1p5()
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.danger_bg)
                                            .text_color(theme.danger_ink)
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                                this.stop_running_turn(cx);
                                            }))
                                            .child("Stop")
                                            .into_any_element()
                                    } else {
                                        div()
                                            .id("chat-send-circle")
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
                                                let draft =
                                                    this.chat_composer.read(cx).text().to_string();
                                                this.send_chat_message(draft, cx);
                                            }))
                                            .child("↑")
                                            .into_any_element()
                                    },
                                )),
                        ),
                ),
        )
        // Floating anchored top-right Model + Effort dropdown popover
        .when_some(anchored_picker_overlay, |el, overlay| el.child(overlay))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ModelItem;
    use crate::state::AppState;

    #[test]
    fn select_conversation_updates_selection_and_coworker() {
        let mut state = AppState::bootstrap();
        let conv2 = state.create_conversation("cw-coding", Some("Debug build".into()));
        assert!(select_conversation(&mut state, &conv2));
        assert_eq!(state.selected_conversation_id, conv2);
        assert_eq!(state.selected_coworker_id, "cw-coding");
        assert!(!select_conversation(&mut state, "does-not-exist"));
    }

    #[test]
    fn append_user_message_adds_message_and_updates_conversation_title() {
        let mut state = AppState::bootstrap();
        assert!(append_user_message(&mut state, "   ").is_none());
        let added = append_user_message(&mut state, "  Check release readiness  ").unwrap();
        assert_eq!(added.role, "user");
        assert_eq!(added.content, "Check release readiness");
        assert_eq!(state.active_messages().len(), 1);
        assert_eq!(state.conversations[0].title, "Check release readiness");
    }

    #[test]
    fn composer_metadata_counts_enabled_plugins_and_resolves_synced_model() {
        let mut state = AppState::bootstrap();
        assert_eq!(active_plugins_count(&state), 0);
        assert_eq!(active_model_label(&state), "Standalone");

        state.models.push(ModelItem {
            id: "mod-coding".into(),
            name: "Eigna Coding".into(),
            kind: "coding".into(),
            status: "ready".into(),
            version: "v2.0.0".into(),
            auto_learning_units: 0,
            auto_learning_target: 100,
            tier: crate::api::EignaModelTier::Company,
            business: Some("coding".into()),
            variant: None,
            pack_kind: None,
            readiness: Some("ready".into()),
            missing: Vec::new(),
            serving_state: None,
            protocol_uri: None,
        });
        assert_eq!(active_model_label(&state), "Eigna Coding · v2.0.0");
    }

    #[test]
    fn sending_starts_thinking_and_stop_active_turn_clears_it() {
        let mut state = AppState::bootstrap();
        append_user_message(&mut state, "Summarize status").unwrap();
        assert!(state.thinking);
        assert!(server_carries_turn(&state.carried_work));

        stop_active_turn(&mut state);
        assert!(!state.thinking);
        assert!(state.carried_work.is_empty());
    }

    #[test]
    fn compact_receipt_label_condenses_verbose_routing_receipts() {
        assert_eq!(
            compact_receipt_label(
                "Auto Router -> Markets Specialist · Local MCP · 0 bytes sent to external LLMs"
            ),
            Some("Private · Markets".into())
        );
        assert_eq!(
            compact_receipt_label("Copilot Fusion -> Redacted 2 sensitive items locally"),
            Some("Shielded · Redacted".into())
        );
        assert_eq!(
            compact_receipt_label("Eigna-Only -> Local Model · Zero external LLMs · Offline safe"),
            None
        );
        assert_eq!(compact_receipt_label("Private · Local"), None);
        assert_eq!(
            compact_receipt_label("Privacy Shield · Blocked Restricted (PHI) · 0 bytes sent"),
            Some("Blocked · Private".into())
        );
    }
}
