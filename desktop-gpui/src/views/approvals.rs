use crate::avatar::{derive_coworker_bot_dna, image_for_coworker};
use crate::state::AppState;
use crate::theme::EignaBotsTheme;
use crate::views::shell::EignaBotsShell;
use gpui::{
    div, img, prelude::*, px, AnyElement, Context, FontWeight, ObjectFit, Rgba, SharedString,
};

fn approval_status_colors(status: &str, theme: &EignaBotsTheme) -> (Rgba, Rgba) {
    match status {
        "approved" => (theme.ok_bg, theme.ok_ink),
        "denied" => (theme.danger_bg, theme.danger_ink),
        _ => (theme.warn_bg, theme.warn_ink),
    }
}

pub fn apply_approval_decision(
    state: &mut AppState,
    approval_id: &str,
    approved: bool,
) -> Option<String> {
    let idx = state.approvals.iter().position(|a| a.id == approval_id)?;
    let next_status = if approved { "approved" } else { "denied" };
    let verb = if approved { "Approved" } else { "Denied" };

    let coworker_id = state.approvals[idx].coworker_id.clone();
    let title = state.approvals[idx].title.clone();
    let coworker_name = state
        .coworker_by_id(&coworker_id)
        .map(|cw| cw.name.clone())
        .unwrap_or(coworker_id);

    state.approvals[idx].status = next_status.to_string();
    let receipt =
        format!("Audit receipt: {verb} \"{title}\" ({approval_id}) requested by {coworker_name}.");
    state.status_banner = Some(receipt.clone());
    Some(receipt)
}

pub fn render_approvals(
    state: &AppState,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let pending = state.pending_approvals_count();
    let (badge_bg, badge_ink) = if pending > 0 {
        (theme.warn_bg, theme.warn_ink)
    } else {
        (theme.ok_bg, theme.ok_ink)
    };
    let badge_label = if pending > 0 {
        format!("{pending} pending")
    } else {
        "All clear".into()
    };

    let cards: Vec<_> = state
        .approvals
        .iter()
        .map(|item| {
            let cw = state.coworker_by_id(&item.coworker_id);
            let bot = derive_coworker_bot_dna(
                &state.company,
                &item.coworker_id,
                cw.and_then(|c| c.outfit_id.as_deref()),
            );
            let bot_img = cw
                .map(|c| image_for_coworker(&state.company, c))
                .unwrap_or_else(|| bot.image());
            let coworker_name = cw
                .map(|c| c.name.clone())
                .unwrap_or_else(|| item.coworker_id.clone());
            let (pill_bg, pill_ink) = approval_status_colors(&item.status, theme);
            let is_pending = item.status == "pending";
            let is_capital_gate = item.coworker_id == "cw-markets"
                || item.title.starts_with("Capital gate:")
                || item.detail.contains("destructiveHint");
            let detail_segments: Vec<String> = item
                .detail
                .split(" · ")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();

            let approve_id = item.id.clone();
            let deny_id = item.id.clone();
            let approve_btn_id = SharedString::from(format!("approve-{}", item.id));
            let deny_btn_id = SharedString::from(format!("deny-{}", item.id));

            div()
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .rounded_xl()
                .bg(theme.surface)
                .border_1()
                .border_color(if is_capital_gate && is_pending {
                    theme.warn_ink
                } else {
                    theme.line
                })
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap_3()
                        .flex_wrap()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("inspect-apr-{}", item.id)))
                                        .size(px(48.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .border_2()
                                        .border_color(bot.accent_color())
                                        .bg(theme.sunk)
                                        .overflow_hidden()
                                        .cursor_pointer()
                                        .on_click({
                                            let inspect_id = item.coworker_id.clone();
                                            cx.listener(move |this, _ev, _window, cx| {
                                                this.open_bot_inspector(inspect_id.clone(), cx);
                                            })
                                        })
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
                                        .gap_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_size(px(14.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(item.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted)
                                                .child(coworker_name),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .when(is_capital_gate, |el| {
                                    el.child(
                                        div()
                                            .px_2p5()
                                            .py(px(2.0))
                                            .rounded_full()
                                            .bg(theme.danger_bg)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.danger_ink)
                                            .child("Trade review"),
                                    )
                                })
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(3.0))
                                        .rounded_full()
                                        .bg(pill_bg)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(pill_ink)
                                        .child(item.status.clone()),
                                ),
                        ),
                )
                .child(if is_capital_gate && detail_segments.len() > 2 {
                    let chip_count = detail_segments
                        .iter()
                        .take_while(|seg| {
                            seg.starts_with("Symbol:")
                                || seg.starts_with("Side:")
                                || seg.starts_with("Size:")
                                || seg.starts_with("Stop-loss:")
                                || seg.starts_with("Take-profit:")
                        })
                        .count()
                        .clamp(3.min(detail_segments.len()), detail_segments.len());
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().flex().flex_wrap().gap_1p5().children(
                            detail_segments[..chip_count].iter().cloned().map(|seg| {
                                div()
                                    .px_2p5()
                                    .py_1()
                                    .rounded_md()
                                    .bg(theme.sunk)
                                    .border_1()
                                    .border_color(theme.line)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .child(seg)
                            }),
                        ))
                        .when(chip_count < detail_segments.len(), |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .line_height(px(18.0))
                                    .text_color(theme.soft)
                                    .child(detail_segments[chip_count..].join(" · ")),
                            )
                        })
                        .into_any_element()
                } else {
                    div()
                        .text_sm()
                        .text_color(theme.soft)
                        .child(item.detail.clone())
                        .into_any_element()
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .pt_2()
                        .border_t_1()
                        .border_color(theme.line)
                        .child(
                            div()
                                .id(approve_btn_id)
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(if is_pending { theme.ok_bg } else { theme.sunk })
                                .border_1()
                                .border_color(if is_pending { theme.ok_ink } else { theme.line })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if is_pending {
                                    theme.ok_ink
                                } else {
                                    theme.muted
                                })
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    apply_approval_decision(&mut this.state, &approve_id, true);
                                    this.persist_state();
                                    cx.notify();
                                }))
                                .child("Approve"),
                        )
                        .child(
                            div()
                                .id(deny_btn_id)
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .cursor_pointer()
                                .bg(if is_pending {
                                    theme.danger_bg
                                } else {
                                    theme.sunk
                                })
                                .border_1()
                                .border_color(if is_pending {
                                    theme.danger_ink
                                } else {
                                    theme.line
                                })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if is_pending {
                                    theme.danger_ink
                                } else {
                                    theme.muted
                                })
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    apply_approval_decision(&mut this.state, &deny_id, false);
                                    this.persist_state();
                                    cx.notify();
                                }))
                                .child("Reject"),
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
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .flex_wrap()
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
                                        .child("Approvals"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(theme.soft)
                                        .child("Approve actions before they run."),
                                ),
                        )
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .rounded_full()
                                .bg(badge_bg)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(badge_ink)
                                .child(badge_label),
                        ),
                )
                .child(if cards.is_empty() {
                    div()
                        .p_5()
                        .rounded_xl()
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line)
                        .text_size(px(13.5))
                        .text_color(theme.soft)
                        .child("Nothing waiting for approval.")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .children(cards)
                        .into_any_element()
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ApprovalItem;

    fn state_with_approval() -> AppState {
        let mut state = AppState::bootstrap();
        state.approvals.push(ApprovalItem {
            id: "apr-1".into(),
            coworker_id: "cw-general".into(),
            conversation_id: None,
            title: "Publish release notes draft".into(),
            detail: "Post summary after review.".into(),
            status: "pending".into(),
        });
        state
    }

    #[test]
    fn approve_updates_status_and_sets_audited_receipt() {
        let mut state = state_with_approval();
        assert_eq!(state.pending_approvals_count(), 1);

        let receipt = apply_approval_decision(&mut state, "apr-1", true).unwrap();
        assert_eq!(state.approvals[0].status, "approved");
        assert_eq!(state.pending_approvals_count(), 0);
        assert!(receipt.contains("Approved"));
        assert!(receipt.contains("apr-1"));
        assert!(receipt.contains(crate::state::ORCHESTRATOR_BOT_NAME));
        assert_eq!(state.status_banner.as_deref(), Some(receipt.as_str()));
    }

    #[test]
    fn deny_updates_status_and_sets_audited_receipt() {
        let mut state = state_with_approval();
        let receipt = apply_approval_decision(&mut state, "apr-1", false).unwrap();

        assert_eq!(state.approvals[0].status, "denied");
        assert_eq!(state.pending_approvals_count(), 0);
        assert!(receipt.contains("Denied"));
        assert!(receipt.contains("apr-1"));
        assert_eq!(state.status_banner.as_deref(), Some(receipt.as_str()));
    }

    #[test]
    fn unknown_approval_id_returns_none() {
        let mut state = state_with_approval();
        assert!(apply_approval_decision(&mut state, "apr-missing", true).is_none());
        assert_eq!(state.pending_approvals_count(), 1);
    }
}
