use crate::avatar::embedded_image_for;
use crate::permissions::open_target;
use crate::state::{EignaSignInState, Route};
use crate::theme::EignaBotsTheme;
use crate::views::shell::EignaBotsShell;
use gpui::{div, img, prelude::*, px, AnyElement, Context, FontWeight, ObjectFit};

pub const APP_EIGNA_URL: &str = "https://app.eigna.ai";
pub const LOGIN_SUBTITLE: &str = "AI of your own, Bots of your own";

pub fn render_onboarding(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let is_approved = state.is_hq_approved();

    // Interactive action block below the subtitle (enforces strict P0 HQ Whitelist Gate).
    let action_block: AnyElement = if is_approved {
        if let Some(account) = &state.eigna_account {
            div()
                .w(px(380.0))
                .max_w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap_3p5()
                .child(
                    div()
                        .px_3p5()
                        .py_1p5()
                        .rounded_full()
                        .bg(theme.ok_bg)
                        .border_1()
                        .border_color(theme.ok_ink)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ok_ink)
                        .child(format!(
                            "{} · {} · HQ approved",
                            account.display_name(),
                            account.org_name
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_2p5()
                        .child(
                            div()
                                .id("onboarding-continue-signed-in")
                                .h(px(40.0))
                                .px_5()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.route = Route::Home;
                                    cx.notify();
                                }))
                                .child("Open workspace"),
                        )
                        .child(
                            div()
                                .id("onboarding-sign-out")
                                .h(px(40.0))
                                .px_4()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line)
                                .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                                .text_color(theme.ink)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.sign_out_eigna_account(cx);
                                }))
                                .child("Sign out"),
                        ),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        }
    } else {
        match &state.eigna_sign_in_state {
            EignaSignInState::WaitingForBrowser {
                authorization_url,
                status_detail,
                ..
            } => {
                let reopen_url = authorization_url.clone();
                let detail_text = if status_detail.trim().is_empty() {
                    crate::views::shell::SIGN_IN_INITIAL_STATUS_DETAIL.to_string()
                } else {
                    status_detail.clone()
                };
                let is_diagnostic = detail_text.starts_with("Sign-in check error:");
                div()
                    .w(px(380.0))
                    .max_w_full()
                    .p_4()
                    .rounded(px(16.0))
                    .bg(theme.surface_2)
                    .border_1()
                    .border_color(if is_diagnostic {
                        theme.warn_ink
                    } else {
                        theme.line
                    })
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .text_center()
                                    .child("Finish sign-in in your browser"),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .text_xs()
                                    .line_height(px(18.0))
                                    .text_color(if is_diagnostic {
                                        theme.warn_ink
                                    } else {
                                        theme.soft
                                    })
                                    .text_center()
                                    .child(detail_text),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("onboarding-reopen-signin-link")
                                    .px_4()
                                    .py_1p5()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if let Err(err) = open_target(&reopen_url) {
                                            this.state.status_banner = Some(err);
                                            cx.notify();
                                        }
                                    }))
                                    .child("Open again"),
                            )
                            .child(
                                div()
                                    .id("onboarding-cancel-signin")
                                    .px_4()
                                    .py_1p5()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.sunk)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .text_color(theme.ink)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.cancel_eigna_sign_in(cx);
                                    }))
                                    .child("Cancel"),
                            ),
                    )
                    .into_any_element()
            }
            EignaSignInState::NotApproved(msg) => div()
                .w(px(380.0))
                .max_w_full()
                .p_4()
                .rounded(px(16.0))
                .bg(theme.warn_bg)
                .border_1()
                .border_color(theme.warn_ink)
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.warn_ink)
                                .text_center()
                                .child("HQ approval required"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .line_height(px(18.0))
                                .text_color(theme.warn_ink)
                                .text_center()
                                .child(msg.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .id("onboarding-open-app-eigna-unapproved")
                                .px_4()
                                .py_1p5()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    if let Err(err) = open_target(APP_EIGNA_URL) {
                                        this.state.status_banner = Some(err);
                                        cx.notify();
                                    }
                                }))
                                .child("Request access"),
                        )
                        .child(
                            div()
                                .id("onboarding-sign-in-eigna-retry")
                                .px_4()
                                .py_1p5()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line)
                                .hover(|s| s.bg(theme.surface_3).border_color(theme.line_strong))
                                .text_color(theme.ink)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.trigger_eigna_browser_sign_in(cx);
                                }))
                                .child("Switch account"),
                        ),
                )
                .into_any_element(),
            other => {
                let is_starting = matches!(other, EignaSignInState::Starting);
                let err_msg = match other {
                    EignaSignInState::Error(msg) => Some(msg.clone()),
                    _ => None,
                };
                div()
                    .w(px(360.0))
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .when_some(err_msg, |el, msg| {
                        el.child(
                            div()
                                .w_full()
                                .px_3p5()
                                .py_2()
                                .rounded_xl()
                                .bg(theme.danger_bg)
                                .text_xs()
                                .line_height(px(17.0))
                                .text_color(theme.danger_ink)
                                .text_center()
                                .child(msg),
                        )
                    })
                    .child(
                        div()
                            .id("onboarding-sign-in-eigna")
                            .h(px(42.0))
                            .px_6()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.accent)
                            .text_color(theme.accent_ink)
                            .text_size(px(14.5))
                            .font_weight(FontWeight::MEDIUM)
                            .hover(|s| s.opacity(0.9))
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.trigger_eigna_browser_sign_in(cx);
                            }))
                            .child(if is_starting {
                                "Opening browser..."
                            } else {
                                "Sign in →"
                            }),
                    )
                    .into_any_element()
            }
        }
    };

    div()
        .w(px(460.0))
        .max_w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_5()
        // Brand emblem + "Eigna Bots"
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap_4()
                .child(
                    div()
                        .size(px(54.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .overflow_hidden()
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .child(
                            img(embedded_image_for("b01"))
                                .size_full()
                                .rounded_full()
                                .object_fit(ObjectFit::Cover),
                        ),
                )
                .child(
                    div()
                        .text_size(px(42.0))
                        .line_height(px(48.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child("Eigna Bots"),
                ),
        )
        // Calm login subtitle
        .child(
            div()
                .w(px(360.0))
                .max_w_full()
                .text_center()
                .text_size(px(16.0))
                .line_height(px(24.0))
                .text_color(theme.soft)
                .child(LOGIN_SUBTITLE),
        )
        // Primary sign-in action / inline browser wait / HQ approval gate
        .child(div().pt_3().flex().justify_center().child(action_block))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_subtitle_matches_brand_copy() {
        assert_eq!(LOGIN_SUBTITLE, "AI of your own, Bots of your own");
    }
}
