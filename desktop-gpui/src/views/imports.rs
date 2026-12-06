use crate::api::ConversationSummary;
use crate::imports::{ImportResult, ImportStatus, LocalSessionSummary};
use crate::local_sessions::load_session_messages;
use crate::state::{AppState, Route};
use crate::theme::EignaBotsTheme;
use crate::views::shell::EignaBotsShell;
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString};

/// Formats a raw local session source slug into a display badge label.
pub fn format_session_source(source: &str) -> &'static str {
    match source.trim().to_ascii_lowercase().as_str() {
        "claude-code" | "claude_code" | "claude" => "Claude Code",
        "codex" => "Codex",
        "antigravity" | "agy" => "Antigravity",
        "opencode" => "OpenCode",
        "cursor" => "Cursor",
        _ => "Local Session",
    }
}

/// Formats a session message count with proper singular/plural grammar.
pub fn format_message_count(count: usize) -> String {
    if count == 1 {
        "1 message".to_string()
    } else {
        format!("{count} messages")
    }
}

/// Reads the real local session file on disk, imports all parsed messages into a new
/// Eigna Bots conversation, selects it, and returns the import summary.
pub fn run_local_session_import(
    state: &mut AppState,
    session: &LocalSessionSummary,
    agent_id: Option<&str>,
) -> Result<ImportResult, String> {
    let target_agent = agent_id
        .map(str::to_string)
        .unwrap_or_else(|| state.selected_coworker_id.clone());

    state.start_local_import(session.id.clone());

    let parsed = match load_session_messages(session) {
        Ok(p) => p,
        Err(err) => {
            state.fail_local_import(session.id.clone(), err.clone());
            state.status_banner = Some(format!("Import failed: {err}"));
            return Err(err);
        }
    };

    let mut num = state.conversations.len() + 1;
    let mut channel_id = format!("conv-imp-{num}");
    while state.conversations.iter().any(|c| c.id == channel_id) {
        num += 1;
        channel_id = format!("conv-imp-{num}");
    }

    let message_count = parsed.messages.len();
    let title = if parsed.title.trim().is_empty() {
        session.title.clone()
    } else {
        parsed.title.clone()
    };

    state.conversations.insert(
        0,
        ConversationSummary {
            id: channel_id.clone(),
            title: title.clone(),
            coworker_id: target_agent.clone(),
            preview: parsed.preview.clone(),
            updated_at: "Imported".into(),
            has_unread: false,
            engine_account_id: None,
            model_override: None,
            group_id: None,
        },
    );
    state
        .messages_by_conversation
        .insert(channel_id.clone(), parsed.messages);
    state.selected_conversation_id = channel_id.clone();
    state.selected_coworker_id = target_agent.clone();

    let imported = ImportResult {
        channel_id: channel_id.clone(),
        thread_id: channel_id,
        agent_id: target_agent,
        source: session.source.clone(),
        title: title.clone(),
        message_count,
        warnings: Vec::new(),
    };

    state.finish_local_import(imported.clone());
    state.status_banner = Some(format!(
        "Imported \"{}\" ({}) from {}.",
        imported.title,
        format_message_count(imported.message_count),
        format_session_source(&imported.source)
    ));
    Ok(imported)
}

pub fn render_imports(
    state: &AppState,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let target_cw_name = state
        .coworker_by_id(&state.selected_coworker_id)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "Bot".into());

    let status_card = match &state.import_status {
        ImportStatus::Idle => None,
        ImportStatus::Importing { session_id } => Some(
            div()
                .p_3p5()
                .rounded_xl()
                .bg(theme.warn_bg)
                .border_1()
                .border_color(theme.line)
                .text_xs()
                .text_color(theme.warn_ink)
                .child(format!("Importing session {session_id}…"))
                .into_any_element(),
        ),
        ImportStatus::Imported(res) => {
            let chan_id = res.channel_id.clone();
            let cw_id = res.agent_id.clone();
            Some(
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
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ok_ink)
                                    .child(format!(
                                        "Imported \"{}\" ({})",
                                        res.title,
                                        format_message_count(res.message_count)
                                    )),
                            )
                            .child(div().text_xs().text_color(theme.ok_ink).child(format!(
                                "Source: {} · Channel: {}",
                                format_session_source(&res.source),
                                res.channel_id
                            ))),
                    )
                    .child(
                        div()
                            .id("import-open-chat-btn")
                            .px_3()
                            .py(px(6.0))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.accent)
                            .text_color(theme.accent_ink)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.state.selected_conversation_id = chan_id.clone();
                                this.state.selected_coworker_id = cw_id.clone();
                                this.state.route = Route::Chat;
                                this.update_composer_placeholder(cx);
                                cx.notify();
                            }))
                            .child("Open conversation"),
                    )
                    .into_any_element(),
            )
        }
        ImportStatus::Failed { session_id, error } => Some(
            div()
                .p_3p5()
                .rounded_xl()
                .bg(theme.danger_bg)
                .border_1()
                .border_color(theme.line)
                .text_xs()
                .text_color(theme.danger_ink)
                .child(format!("Failed to import {session_id}: {error}"))
                .into_any_element(),
        ),
    };

    let session_cards: Vec<_> = state
        .local_sessions
        .iter()
        .map(|session| {
            let source_label = format_session_source(&session.source);
            let is_importing = matches!(
                &state.import_status,
                ImportStatus::Importing { session_id } if session_id == &session.id
            );
            let session_clone = session.clone();
            let btn_id = SharedString::from(format!("import-session-{}", session.path_hash));

            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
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
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(source_label),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(session.title.clone()),
                                )
                                .child(div().text_xs().text_color(theme.muted).child(format!(
                                    "{} · {}",
                                    format_message_count(session.message_count),
                                    session.updated_at
                                ))),
                        )
                        .child(
                            div()
                                .text_xs()
                                .line_height(px(18.0))
                                .text_color(theme.soft)
                                .child(session.preview.clone()),
                        ),
                )
                .child(
                    div()
                        .id(btn_id)
                        .px_3p5()
                        .py(px(6.0))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.accent)
                        .text_color(theme.accent_ink)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            let target = this.state.selected_coworker_id.clone();
                            if run_local_session_import(
                                &mut this.state,
                                &session_clone,
                                Some(&target),
                            )
                            .is_ok()
                            {
                                this.persist_state();
                                this.state.route = Route::Chat;
                                this.update_composer_placeholder(cx);
                            }
                            cx.notify();
                        }))
                        .child(if is_importing {
                            "Importing…"
                        } else {
                            "Import"
                        }),
                )
        })
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .w_full()
                .flex()
                .items_end()
                .justify_between()
                .gap_4()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_size(px(16.0))
                                .line_height(px(22.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("Imports"),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(theme.soft)
                                .child("Bring chats from your local coding tools."),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("import-cycle-coworker")
                                .px_3()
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
                                    if !this.state.coworkers.is_empty() {
                                        let cur = this
                                            .state
                                            .coworkers
                                            .iter()
                                            .position(|c| c.id == this.state.selected_coworker_id)
                                            .unwrap_or(0);
                                        let next = (cur + 1) % this.state.coworkers.len();
                                        this.state.selected_coworker_id =
                                            this.state.coworkers[next].id.clone();
                                        cx.notify();
                                    }
                                }))
                                .child(format!("Into: {target_cw_name} ▾")),
                        )
                        .child(
                            div()
                                .id("import-refresh-btn")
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
                                    this.trigger_local_session_scan(cx);
                                }))
                                .child(if state.scanning_sessions {
                                    "Scanning…"
                                } else {
                                    "Refresh"
                                }),
                        ),
                ),
        )
        .when_some(status_card, |el, card| el.child(card))
        .child(if state.scanning_sessions && session_cards.is_empty() {
            div()
                .p_5()
                .rounded_xl()
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.line)
                .text_size(px(13.0))
                .text_color(theme.soft)
                .child("Scanning local tools…")
                .into_any_element()
        } else if session_cards.is_empty() {
            div()
                .p_5()
                .rounded_xl()
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.line)
                .text_size(px(13.0))
                .text_color(theme.soft)
                .child("No local sessions found.")
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(session_cards)
                .into_any_element()
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn formats_session_sources_and_message_counts() {
        assert_eq!(format_session_source("claude-code"), "Claude Code");
        assert_eq!(format_session_source("codex"), "Codex");
        assert_eq!(format_session_source("antigravity"), "Antigravity");
        assert_eq!(format_session_source("opencode"), "OpenCode");
        assert_eq!(format_session_source("cursor"), "Cursor");
        assert_eq!(format_session_source("other"), "Local Session");

        assert_eq!(format_message_count(1), "1 message");
        assert_eq!(format_message_count(14), "14 messages");
    }

    #[test]
    fn imports_real_local_session_file_and_loads_messages() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp = std::env::temp_dir().join(format!(
            "eigna-bots-import-view-{}-{}.jsonl",
            std::process::id(),
            nanos
        ));
        fs::write(
            &tmp,
            concat!(
                r#"{"type":"user","message":{"role":"user","content":"Review retry logic"}}"#,
                "\n",
                r#"{"type":"assistant","message":{"role":"assistant","content":"Looks solid."}}"#,
                "\n"
            ),
        )
        .unwrap();

        let session = LocalSessionSummary {
            id: "claude-code:00112233445566778899aabb".into(),
            source: "claude-code".into(),
            title: "Review retry logic".into(),
            path_hash: "00112233445566778899aabb".into(),
            message_count: 2,
            updated_at: "Just now".into(),
            preview: "Looks solid.".into(),
            file_path: Some(tmp.to_string_lossy().into_owned()),
        };

        let mut state = AppState::bootstrap();
        let before = state.conversations.len();
        let imported = run_local_session_import(&mut state, &session, Some("cw-coding"))
            .expect("real file import should succeed");
        assert_eq!(imported.message_count, 2);
        assert_eq!(state.conversations.len(), before + 1);
        assert_eq!(state.messages_for(&imported.channel_id).len(), 2);
        assert_eq!(
            state.messages_for(&imported.channel_id)[1].content,
            "Looks solid."
        );

        let _ = fs::remove_file(&tmp);
    }
}
