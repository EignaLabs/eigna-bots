use crate::avatar::embedded_image_for;
use crate::engines::{DetectedLocalEngine, EngineKind};
use crate::harness_icons::render_harness_inline_icon;
use crate::i18n::{t, t_fmt, AppLanguage};
use crate::permissions::open_target;
use crate::state::{EignaSignInState, Route, ONBOARDING_HARNESS_KINDS, ONBOARDING_TOTAL_STEPS};
use crate::theme::EignaBotsTheme;
use crate::views::engines::{
    connect_local_engine_account, disconnect_engine_account, is_detected_engine_connected,
};
use crate::views::shell::EignaBotsShell;
use gpui::{
    div, img, prelude::*, px, rgba, svg, AnyElement, Context, FontWeight, Image, ImageFormat,
    MouseButton, ObjectFit, SharedString,
};
use std::sync::{Arc, OnceLock};

const OAUTH_GOOGLE_PNG: &[u8] = include_bytes!("../../assets/icons/oauth-google.png");
const OAUTH_MICROSOFT_PNG: &[u8] = include_bytes!("../../assets/icons/oauth-microsoft.png");

static OAUTH_GOOGLE_IMG: OnceLock<Arc<Image>> = OnceLock::new();
static OAUTH_MICROSOFT_IMG: OnceLock<Arc<Image>> = OnceLock::new();

fn oauth_google_image() -> Arc<Image> {
    Arc::clone(OAUTH_GOOGLE_IMG.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            OAUTH_GOOGLE_PNG.to_vec(),
        ))
    }))
}

fn oauth_microsoft_image() -> Arc<Image> {
    Arc::clone(OAUTH_MICROSOFT_IMG.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            OAUTH_MICROSOFT_PNG.to_vec(),
        ))
    }))
}

#[derive(Clone, Copy)]
struct OAuthProviderButtonSpec {
    slug: &'static str,
    id: &'static str,
    label: &'static str,
}

const OAUTH_PROVIDER_BUTTONS: [OAuthProviderButtonSpec; 4] = [
    OAuthProviderButtonSpec {
        slug: "google",
        id: "onboarding-sign-in-google",
        label: "Continue with Google",
    },
    OAuthProviderButtonSpec {
        slug: "apple",
        id: "onboarding-sign-in-apple",
        label: "Continue with Apple",
    },
    OAuthProviderButtonSpec {
        slug: "microsoft",
        id: "onboarding-sign-in-microsoft",
        label: "Continue with Microsoft",
    },
    OAuthProviderButtonSpec {
        slug: "github",
        id: "onboarding-sign-in-github",
        label: "Continue with GitHub",
    },
];

fn render_oauth_provider_icon(slug: &str, theme: &EignaBotsTheme) -> AnyElement {
    match slug {
        "google" => img(oauth_google_image())
            .size(px(18.0))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        "microsoft" => img(oauth_microsoft_image())
            .size(px(18.0))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        "apple" => svg()
            .path("icons/apple-store.svg")
            .size(px(18.0))
            .text_color(theme.ink)
            .into_any_element(),
        _ => svg()
            .path("icons/oauth-github.svg")
            .size(px(18.0))
            .text_color(theme.ink)
            .into_any_element(),
    }
}

pub const APP_EIGNA_URL: &str = "https://app.eigna.ai";
pub const EIGNA_WAITLIST_URL: &str = "https://eigna.ai/waitlist";
pub const ACCESS_DENIED_TITLE: &str = "Access Denied";
pub const ACCESS_DENIED_DEFAULT_BODY: &str =
    "This account does not have access yet. Join the waitlist to request early access.";
pub const LOGIN_SUBTITLE: &str = "AI of your own, Bots of your own";
pub const SESSION_EXPIRED_NOTICE: &str =
    "Your Eigna session expired. Sign in with Eigna to continue.";

pub fn sanitize_access_denied_copy(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word.eq_ignore_ascii_case("hq"))
    {
        ACCESS_DENIED_DEFAULT_BODY.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn render_onboarding(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let is_approved = state.is_hq_approved();

    // Interactive action block below the subtitle (enforces strict Workspace Admin Approval Gate).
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
                            "{} · {} · Approved",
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
                                    .child("Waiting for browser sign-in..."),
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
                                            this.state.eigna_sign_in_state =
                                                EignaSignInState::Error(err);
                                            cx.notify();
                                        }
                                    }))
                                    .child("Open browser again"),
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
            EignaSignInState::NotApproved(msg) => {
                let clean_body = sanitize_access_denied_copy(msg);
                div()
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
                                    .child(ACCESS_DENIED_TITLE),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .line_height(px(18.0))
                                    .text_color(theme.warn_ink)
                                    .text_center()
                                    .child(clean_body),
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
                                    .id("onboarding-open-waitlist-unapproved")
                                    .px_4()
                                    .py_1p5()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        if let Err(err) = open_target(EIGNA_WAITLIST_URL) {
                                            this.state.status_banner = Some(err);
                                            cx.notify();
                                        }
                                    }))
                                    .child("Join waitlist"),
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
                                    .hover(|s| {
                                        s.bg(theme.surface_3).border_color(theme.line_strong)
                                    })
                                    .text_color(theme.ink)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.trigger_eigna_browser_sign_in(cx);
                                    }))
                                    .child("Sign in with another account"),
                            ),
                    )
                    .into_any_element()
            }
            other => {
                let is_starting = matches!(other, EignaSignInState::Starting);
                let err_msg = match other {
                    EignaSignInState::Error(msg) => Some(msg.clone()),
                    _ => None,
                };
                let show_expired_notice = state.session_expired && err_msg.is_none();
                div()
                    .w(px(360.0))
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .when(show_expired_notice, |el| {
                        el.child(
                            div()
                                .id("onboarding-session-expired-notice")
                                .w_full()
                                .px_4()
                                .py_2p5()
                                .rounded_xl()
                                .bg(theme.warn_bg)
                                .border_1()
                                .border_color(theme.warn_ink)
                                .text_xs()
                                .line_height(px(18.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.warn_ink)
                                .text_center()
                                .child(SESSION_EXPIRED_NOTICE),
                        )
                    })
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
                    // Native 4-provider OAuth buttons matching iOS, Android, and app.eigna.ai
                    .child(div().w_full().flex().flex_col().gap_2().children(
                        OAUTH_PROVIDER_BUTTONS.iter().map(|spec| {
                            let slug = spec.slug;
                            div()
                                .id(spec.id)
                                .w_full()
                                .h(px(42.0))
                                .px_4()
                                .rounded(px(12.0))
                                .cursor_pointer()
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.line)
                                .hover(|s| s.bg(theme.surface_2).border_color(theme.line_strong))
                                .when(is_starting, |s| s.opacity(0.65))
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_2p5()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.trigger_eigna_browser_sign_in_with_provider(
                                        Some(slug),
                                        cx,
                                    );
                                }))
                                .child(render_oauth_provider_icon(slug, theme))
                                .child(spec.label)
                        }),
                    ))
                    // Clean divider before email verification code option
                    .child(
                        div()
                            .w_full()
                            .py_0p5()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().flex_1().h(px(1.0)).bg(theme.line))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.soft)
                                    .child("or sign in with email"),
                            )
                            .child(div().flex_1().h(px(1.0)).bg(theme.line)),
                    )
                    // Email verification code sign-in via Eigna handoff
                    .child(
                        div()
                            .id("onboarding-sign-in-eigna")
                            .w_full()
                            .h(px(42.0))
                            .px_4()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(12.0))
                            .cursor_pointer()
                            .bg(theme.accent)
                            .text_color(theme.accent_ink)
                            .text_size(px(14.0))
                            .font_weight(FontWeight::MEDIUM)
                            .hover(|s| s.opacity(0.9))
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.trigger_eigna_browser_sign_in_with_provider(None, cx);
                            }))
                            .child(if is_starting {
                                "Opening browser..."
                            } else {
                                "Continue with email"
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
        // Primary sign-in action / inline browser wait / workspace approval gate
        .child(div().pt_3().flex().justify_center().child(action_block))
        .into_any_element()
}

pub const ONBOARDING_QUICK_PLUGINS: [(&str, &str); 4] = [
    ("gmail", "Gmail"),
    ("figma", "Figma"),
    ("blender", "Blender"),
    ("whatsapp-business", "WhatsApp / Telegram"),
];

pub const ONBOARDING_FOCUS_CARDS: [(&str, &str, &str, &str); 4] = [
    (
        "designer",
        "icons/pencil.svg",
        "onboarding.step5.focusDesignerTitle",
        "onboarding.step5.focusDesignerBody",
    ),
    (
        "founder",
        "icons/zap.svg",
        "onboarding.step5.focusFounderTitle",
        "onboarding.step5.focusFounderBody",
    ),
    (
        "developer",
        "icons/code.svg",
        "onboarding.step5.focusDeveloperTitle",
        "onboarding.step5.focusDeveloperBody",
    ),
    (
        "personal",
        "icons/sparkles.svg",
        "onboarding.step5.focusPersonalTitle",
        "onboarding.step5.focusPersonalBody",
    ),
];

/// Builds a baseline [`DetectedLocalEngine`] descriptor for any external harness kind so
/// onboarding Step 4 can display and enable all supported harnesses even before a scan finishes.
pub fn fallback_detected_engine_for(kind: EngineKind) -> DetectedLocalEngine {
    let (id, command, transport, suggested_label) = match kind {
        EngineKind::ClaudeCode => ("claude-code", "claude", "cli", "Local Claude Code"),
        EngineKind::Codex => ("codex", "codex", "cli", "Local Codex"),
        EngineKind::Antigravity => ("antigravity", "agy", "cli", "Local Antigravity"),
        EngineKind::Cursor => ("cursor", "cursor-agent", "cli", "Local Cursor"),
        EngineKind::GeminiCli => ("gemini-cli", "gemini", "cli", "Local Gemini CLI"),
        EngineKind::Ollama => ("ollama", "ollama", "http", "Local Ollama"),
        EngineKind::LmStudio => ("lmstudio", "lms", "http", "Local LM Studio"),
        _ => ("custom", "custom", "http", "Local harness"),
    };
    DetectedLocalEngine {
        id: id.to_string(),
        kind,
        name: kind.label().to_string(),
        command: command.to_string(),
        installed: false,
        version: None,
        transport: transport.to_string(),
        default_endpoint: kind.default_endpoint().map(str::to_string),
        suggested_label: suggested_label.to_string(),
        discovered_models: Vec::new(),
        resolved_path: None,
    }
}

/// Renders the 5-step Language-First Interactive Eigna Bots Onboarding modal after sign-in.
pub fn render_interactive_onboarding_modal(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let lang = state.language;
    let step = state.onboarding_step.min(ONBOARDING_TOTAL_STEPS - 1);
    let step_label = t_fmt(
        lang,
        "onboarding.stepProgress",
        &[
            ("step", &(step + 1).to_string()),
            ("total", &ONBOARDING_TOTAL_STEPS.to_string()),
        ],
    );

    let progress_bars: Vec<AnyElement> = (0..ONBOARDING_TOTAL_STEPS)
        .map(|idx| {
            let active = idx <= step;
            div()
                .flex_1()
                .h(px(3.5))
                .rounded_full()
                .bg(if active {
                    theme.accent
                } else {
                    theme.surface_3
                })
                .into_any_element()
        })
        .collect();

    let step_body: AnyElement = match step {
        // Step 1: Choose your language (FIRST!)
        0 => {
            let lang_cards: Vec<AnyElement> = AppLanguage::ALL
                .into_iter()
                .map(|option| {
                    let selected = lang == option;
                    let desc_key = match option {
                        AppLanguage::En => "onboarding.step1.enDesc",
                        AppLanguage::Es => "onboarding.step1.esDesc",
                        AppLanguage::De => "onboarding.step1.deDesc",
                    };
                    div()
                        .id(SharedString::from(format!(
                            "onboarding-lang-{}",
                            option.code()
                        )))
                        .w_full()
                        .px_4()
                        .py_3p5()
                        .rounded_xl()
                        .cursor_pointer()
                        .bg(if selected {
                            theme.raised
                        } else {
                            theme.surface_1
                        })
                        .border_1()
                        .border_color(if selected { theme.accent } else { theme.line })
                        .hover(|s| {
                            if selected {
                                s
                            } else {
                                s.bg(theme.surface_3).border_color(theme.line_strong)
                            }
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.set_language(option, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .w(px(36.0))
                                        .h(px(36.0))
                                        .rounded_lg()
                                        .bg(if selected {
                                            theme.accent
                                        } else {
                                            theme.surface_2
                                        })
                                        .border_1()
                                        .border_color(if selected {
                                            theme.accent
                                        } else {
                                            theme.hairline_subtle
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .font_family(crate::theme::ui_mono_font_family())
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if selected {
                                            theme.accent_ink
                                        } else {
                                            theme.ink
                                        })
                                        .child(option.short_badge()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(14.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(option.native_name()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.soft)
                                                .child(t(lang, desc_key)),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .size(px(18.0))
                                .rounded_full()
                                .border_1()
                                .border_color(if selected {
                                    theme.accent
                                } else {
                                    theme.line_strong
                                })
                                .bg(if selected {
                                    theme.accent
                                } else {
                                    rgba(0x00000000)
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(selected, |dot| {
                                    dot.child(
                                        div().size(px(6.0)).rounded_full().bg(theme.accent_ink),
                                    )
                                }),
                        )
                        .into_any_element()
                })
                .collect();

            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    svg()
                                        .path("icons/globe.svg")
                                        .size(px(14.0))
                                        .text_color(theme.info_ink),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.info_ink)
                                        .child(t(lang, "onboarding.step1.badge")),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(22.0))
                                .line_height(px(28.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(t(lang, "onboarding.step1.title")),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .line_height(px(19.0))
                                .text_color(theme.soft)
                                .child(t(lang, "onboarding.step1.subtitle")),
                        ),
                )
                .child(div().flex().flex_col().gap_2p5().children(lang_cards))
                .into_any_element()
        }

        // Step 2: Meet Eigna Bots
        1 => {
            let points = [
                (
                    "icons/monitor.svg",
                    t(lang, "onboarding.step2.point1Title"),
                    t(lang, "onboarding.step2.point1Body"),
                ),
                (
                    "icons/sparkles.svg",
                    t(lang, "onboarding.step2.point2Title"),
                    t(lang, "onboarding.step2.point2Body"),
                ),
                (
                    "icons/lock.svg",
                    t(lang, "onboarding.step2.point3Title"),
                    t(lang, "onboarding.step2.point3Body"),
                ),
            ];
            let point_cards: Vec<AnyElement> = points
                .into_iter()
                .map(|(icon, title, body)| {
                    div()
                        .p_3p5()
                        .rounded_xl()
                        .bg(theme.surface_1)
                        .border_1()
                        .border_color(theme.line)
                        .flex()
                        .items_start()
                        .gap_3()
                        .child(
                            div()
                                .mt(px(1.0))
                                .size(px(30.0))
                                .flex_shrink_0()
                                .rounded_lg()
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(svg().path(icon).size(px(15.0)).text_color(theme.ink)),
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
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .line_height(px(18.0))
                                        .text_color(theme.soft)
                                        .child(body),
                                ),
                        )
                        .into_any_element()
                })
                .collect();

            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .size(px(46.0))
                                .flex_shrink_0()
                                .rounded_full()
                                .overflow_hidden()
                                .bg(theme.surface_1)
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
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.info_ink)
                                        .child(t(lang, "onboarding.step2.badge")),
                                )
                                .child(
                                    div()
                                        .text_size(px(20.0))
                                        .line_height(px(26.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(t(lang, "onboarding.step2.title")),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(19.5))
                        .text_color(theme.soft)
                        .child(t(lang, "onboarding.step2.subtitle")),
                )
                .child(div().flex().flex_col().gap_2p5().children(point_cards))
                .child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_lg()
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            svg()
                                .path("icons/bot.svg")
                                .size(px(13.0))
                                .flex_shrink_0()
                                .text_color(theme.info_ink),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .line_height(px(17.0))
                                .text_color(theme.soft)
                                .child(t(lang, "onboarding.step2.vmTopologyNote")),
                        ),
                )
                .into_any_element()
        }

        // Step 3: You Stay in Control (`Needs you`)
        2 => div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div().flex().items_center().child(
                            div()
                                .px_2p5()
                                .py(px(2.5))
                                .rounded_full()
                                .bg(theme.warn_bg)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.warn_ink)
                                .child(t(lang, "onboarding.step3.badge")),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(21.0))
                            .line_height(px(27.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.ink)
                            .child(t(lang, "onboarding.step3.title")),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(px(19.5))
                            .text_color(theme.soft)
                            .child(t(lang, "onboarding.step3.subtitle")),
                    ),
            )
            // Visual approval card example
            .child(
                div()
                    .p_4()
                    .rounded_xl()
                    .bg(theme.surface_1)
                    .border_1()
                    .border_color(theme.warn_ink)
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
                                    .child(div().size(px(8.0)).rounded_full().bg(theme.warn_ink))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.warn_ink)
                                            .child(t(lang, "onboarding.step3.exampleHeader")),
                                    ),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py(px(1.5))
                                    .rounded_full()
                                    .bg(theme.warn_bg)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.warn_ink)
                                    .child(t(lang, "nav.needsYou")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child(t(lang, "onboarding.step3.exampleTitle")),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .line_height(px(18.0))
                                    .text_color(theme.soft)
                                    .child(t(lang, "onboarding.step3.exampleDetail")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .px_3p5()
                                    .py(px(5.0))
                                    .rounded_full()
                                    .bg(theme.accent)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.accent_ink)
                                    .child(t(lang, "common.approve")),
                            )
                            .child(
                                div()
                                    .px_3p5()
                                    .py(px(5.0))
                                    .rounded_full()
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.soft)
                                    .child(t(lang, "common.hold")),
                            ),
                    ),
            )
            .child(
                div()
                    .px_3p5()
                    .py_2p5()
                    .rounded_lg()
                    .bg(theme.surface_1)
                    .border_1()
                    .border_color(theme.hairline_subtle)
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        svg()
                            .path("icons/lock.svg")
                            .size(px(14.0))
                            .text_color(theme.ok_ink),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .line_height(px(17.5))
                            .text_color(theme.soft)
                            .child(t(lang, "onboarding.step3.guardNote")),
                    ),
            )
            .into_any_element(),

        // Step 4: Connect Your Harnesses & Tools
        3 => {
            let mode = state.theme_mode;
            let scanning = state.scanning_engines;
            let harness_rows: Vec<AnyElement> = ONBOARDING_HARNESS_KINDS
                .into_iter()
                .map(|kind| {
                    let detected = state
                        .detected_local_engines
                        .iter()
                        .find(|e| e.kind == kind)
                        .cloned()
                        .unwrap_or_else(|| fallback_detected_engine_for(kind));
                    let connected_account_id = state
                        .engine_accounts
                        .iter()
                        .find(|a| a.kind == kind)
                        .map(|a| a.id.clone());
                    let is_connected = is_detected_engine_connected(state, &detected)
                        || connected_account_id.is_some();
                    let is_skipped = state.onboarding_skipped_harnesses.contains(&kind);

                    let (badge_text, badge_bg, badge_ink) = if is_connected {
                        (t(lang, "common.connected"), theme.ok_bg, theme.ok_ink)
                    } else if is_skipped {
                        (t(lang, "onboarding.step4.skipped"), theme.sunk, theme.muted)
                    } else if detected.installed {
                        (t(lang, "common.detected"), theme.info_bg, theme.info_ink)
                    } else if scanning {
                        (t(lang, "common.scanning"), theme.sunk, theme.muted)
                    } else {
                        (t(lang, "common.notDetected"), theme.sunk, theme.muted)
                    };

                    let det_for_enable = detected.clone();
                    let remove_id = connected_account_id.clone();

                    div()
                        .px_3()
                        .py_2()
                        .rounded_lg()
                        .bg(theme.surface_1)
                        .border_1()
                        .border_color(if is_connected {
                            theme.ok_ink
                        } else {
                            theme.hairline_subtle
                        })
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
                                .gap_2p5()
                                .child(render_harness_inline_icon(kind, mode, 18.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .flex_wrap()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(kind.label()),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(1.0))
                                                .rounded_full()
                                                .bg(badge_bg)
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(badge_ink)
                                                .child(badge_text),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .when(!is_connected, |row| {
                                    let skip_id = SharedString::from(format!(
                                        "onboarding-harness-skip-{}",
                                        detected.id
                                    ));
                                    row.child(
                                        div()
                                            .id(skip_id)
                                            .px_2p5()
                                            .py(px(4.0))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(theme.surface_2)
                                            .border_1()
                                            .border_color(theme.line)
                                            .hover(|s| s.bg(theme.surface_3))
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.soft)
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.state.onboarding_toggle_skip_harness(kind);
                                                cx.notify();
                                            }))
                                            .child(t(lang, "common.skip")),
                                    )
                                })
                                .child(if is_connected {
                                    let btn_id = SharedString::from(format!(
                                        "onboarding-harness-remove-{}",
                                        detected.id
                                    ));
                                    div()
                                        .id(btn_id)
                                        .px_2p5()
                                        .py(px(4.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .hover(|s| s.bg(theme.surface_3))
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            if let Some(id) = &remove_id {
                                                disconnect_engine_account(&mut this.state, id);
                                                this.persist_state();
                                                cx.notify();
                                            }
                                        }))
                                        .child(t(lang, "common.remove"))
                                        .into_any_element()
                                } else {
                                    let btn_id = SharedString::from(format!(
                                        "onboarding-harness-enable-{}",
                                        detected.id
                                    ));
                                    div()
                                        .id(btn_id)
                                        .px_3()
                                        .py(px(4.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(if detected.installed {
                                            theme.accent
                                        } else {
                                            theme.surface_2
                                        })
                                        .border_1()
                                        .border_color(if detected.installed {
                                            theme.accent
                                        } else {
                                            theme.line_strong
                                        })
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if detected.installed {
                                            theme.accent_ink
                                        } else {
                                            theme.ink
                                        })
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.state.onboarding_skipped_harnesses.remove(&kind);
                                            connect_local_engine_account(
                                                &mut this.state,
                                                &det_for_enable,
                                            );
                                            this.persist_state();
                                            cx.notify();
                                        }))
                                        .child(t(lang, "common.enable"))
                                        .into_any_element()
                                }),
                        )
                        .into_any_element()
                })
                .collect();

            let plugin_pills: Vec<AnyElement> = ONBOARDING_QUICK_PLUGINS
                .into_iter()
                .map(|(slug, label)| {
                    let selected = state.onboarding_pending_plugin_slug.as_deref() == Some(slug);
                    div()
                        .id(SharedString::from(format!("onboarding-plugin-pill-{slug}")))
                        .px_3()
                        .py(px(5.0))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(if selected {
                            theme.accent
                        } else {
                            theme.surface_1
                        })
                        .border_1()
                        .border_color(if selected {
                            theme.accent
                        } else {
                            theme.line_strong
                        })
                        .hover(|s| if selected { s } else { s.bg(theme.surface_3) })
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if selected {
                            theme.accent_ink
                        } else {
                            theme.ink
                        })
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.state.onboarding_toggle_plugin_jump(slug);
                            cx.notify();
                        }))
                        .child(label)
                        .into_any_element()
                })
                .collect();

            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.info_ink)
                                .child(t(lang, "onboarding.step4.badge")),
                        )
                        .child(
                            div()
                                .text_size(px(20.0))
                                .line_height(px(26.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(t(lang, "onboarding.step4.title")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .line_height(px(18.0))
                                .text_color(theme.soft)
                                .child(t(lang, "onboarding.step4.subtitle")),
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
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted)
                                .child(t(lang, "onboarding.step4.harnessesHeading")),
                        )
                        .child(
                            div()
                                .id("onboarding-rescan-harnesses")
                                .px_2p5()
                                .py(px(3.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface_1)
                                .border_1()
                                .border_color(theme.line)
                                .hover(|s| s.bg(theme.surface_3))
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.trigger_local_engine_scan(cx);
                                }))
                                .child(if scanning {
                                    t(lang, "common.scanning")
                                } else {
                                    t(lang, "common.scanAgain")
                                }),
                        ),
                )
                .child(
                    div()
                        .id("onboarding-harness-list")
                        .max_h(px(230.0))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .children(harness_rows),
                )
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(theme.hairline_subtle)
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
                                        .text_color(theme.muted)
                                        .child(t(lang, "onboarding.step4.pluginsHeading")),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(theme.muted)
                                        .child(t(lang, "onboarding.step4.pluginsHint")),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1p5()
                                .children(plugin_pills),
                        ),
                )
                .into_any_element()
        }

        // Step 5: Pick a Starting Focus & Go
        _ => {
            let focus_cards: Vec<AnyElement> = ONBOARDING_FOCUS_CARDS
                .into_iter()
                .map(|(focus_id, icon_path, title_key, body_key)| {
                    let selected = state.onboarding_focus.as_deref() == Some(focus_id);
                    div()
                        .id(SharedString::from(format!("onboarding-focus-{focus_id}")))
                        .flex_1()
                        .min_w(px(200.0))
                        .p_3p5()
                        .rounded_xl()
                        .cursor_pointer()
                        .bg(if selected {
                            theme.raised
                        } else {
                            theme.surface_1
                        })
                        .border_1()
                        .border_color(if selected { theme.accent } else { theme.line })
                        .hover(|s| {
                            if selected {
                                s
                            } else {
                                s.bg(theme.surface_3).border_color(theme.line_strong)
                            }
                        })
                        .flex()
                        .flex_col()
                        .gap_2()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.state
                                .onboarding_select_focus(Some(focus_id.to_string()));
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
                                        .size(px(28.0))
                                        .rounded_lg()
                                        .bg(if selected {
                                            theme.accent
                                        } else {
                                            theme.surface_2
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(svg().path(icon_path).size(px(14.0)).text_color(
                                            if selected {
                                                theme.accent_ink
                                            } else {
                                                theme.ink
                                            },
                                        )),
                                )
                                .when(selected, |row| {
                                    row.child(div().size(px(8.0)).rounded_full().bg(theme.accent))
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(t(lang, title_key)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .line_height(px(17.0))
                                .text_color(theme.soft)
                                .child(t(lang, body_key)),
                        )
                        .into_any_element()
                })
                .collect();

            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ok_ink)
                                .child(t(lang, "onboarding.step5.badge")),
                        )
                        .child(
                            div()
                                .text_size(px(21.0))
                                .line_height(px(27.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(t(lang, "onboarding.step5.title")),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .line_height(px(19.0))
                                .text_color(theme.soft)
                                .child(t(lang, "onboarding.step5.subtitle")),
                        ),
                )
                .child(div().flex().flex_wrap().gap_2p5().children(focus_cards))
                .child(
                    div()
                        .px_3p5()
                        .py_2()
                        .rounded_lg()
                        .bg(theme.surface_1)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            svg()
                                .path("icons/panel-left.svg")
                                .size(px(13.5))
                                .text_color(theme.muted),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(theme.soft)
                                .child(t(lang, "onboarding.step5.calmWorkspaceNote")),
                        ),
                )
                .into_any_element()
        }
    };

    let is_first = step == 0;
    let is_last = step + 1 >= ONBOARDING_TOTAL_STEPS;

    div()
        .id("interactive-onboarding-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
            cx.stop_propagation();
        })
        .bg(rgba(0x0b0c0e96))
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .child(
            div()
                .id("interactive-onboarding-card")
                .w(px(540.0))
                .max_w_full()
                .p_5()
                .rounded(px(20.0))
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.line_strong)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap_4()
                .on_click(|_ev, _window, cx| {
                    cx.stop_propagation();
                })
                // Top progress bar & step pill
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
                                .gap_2()
                                .child(
                                    div()
                                        .px_2p5()
                                        .py(px(2.5))
                                        .rounded_full()
                                        .bg(theme.surface_1)
                                        .border_1()
                                        .border_color(theme.hairline_subtle)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.soft)
                                        .child(step_label),
                                )
                                .child(
                                    div()
                                        .id("onboarding-skip-all")
                                        .px_2p5()
                                        .py(px(3.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .hover(|s| s.bg(theme.surface_3).text_color(theme.ink))
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.complete_onboarding();
                                            this.persist_state();
                                            cx.notify();
                                        }))
                                        .child(t(lang, "common.skipForNow")),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .children(progress_bars),
                        ),
                )
                // Active step body
                .child(step_body)
                // Footer navigation
                .child(
                    div()
                        .pt_3()
                        .border_t_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(if is_first {
                            div().into_any_element()
                        } else {
                            div()
                                .id("onboarding-prev-step")
                                .px_4()
                                .py(px(7.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface_1)
                                .border_1()
                                .border_color(theme.line_strong)
                                .hover(|s| s.bg(theme.surface_3))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.onboarding_prev_step();
                                    cx.notify();
                                }))
                                .child(t(lang, "common.back"))
                                .into_any_element()
                        })
                        .child(if is_last {
                            div()
                                .id("onboarding-finish-cta")
                                .px_5()
                                .py(px(8.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .hover(|s| s.opacity(0.92))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.accent_ink)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    let launch_secretary =
                                        this.state.onboarding_focus.as_deref() == Some("founder");
                                    this.state.complete_onboarding();
                                    if launch_secretary {
                                        this.launch_secretary_bot_preset(cx);
                                    } else {
                                        this.persist_state();
                                        cx.notify();
                                    }
                                }))
                                .child(t(lang, "onboarding.step5.startCta"))
                                .into_any_element()
                        } else {
                            div()
                                .id("onboarding-next-step")
                                .px_5()
                                .py(px(8.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .hover(|s| s.opacity(0.92))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.accent_ink)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.onboarding_next_step();
                                    cx.notify();
                                }))
                                .child(t(lang, "common.continue"))
                                .into_any_element()
                        }),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_subtitle_and_access_denied_waitlist_gate_match_brand_copy() {
        assert_eq!(LOGIN_SUBTITLE, "AI of your own, Bots of your own");
        assert_eq!(ACCESS_DENIED_TITLE, "Access Denied");
        assert_eq!(EIGNA_WAITLIST_URL, "https://eigna.ai/waitlist");
        assert!(!ACCESS_DENIED_TITLE.contains("HQ"));
        assert!(!ACCESS_DENIED_DEFAULT_BODY.contains("HQ"));

        let cleaned = sanitize_access_denied_copy("Not approved in HQ yet.");
        assert_eq!(cleaned, ACCESS_DENIED_DEFAULT_BODY);
        assert!(!cleaned.contains("HQ"));

        let custom = sanitize_access_denied_copy("Invite pending review.");
        assert_eq!(custom, "Invite pending review.");
    }

    #[test]
    fn onboarding_fallback_harnesses_and_focus_cards_cover_all_required_entries() {
        assert_eq!(ONBOARDING_TOTAL_STEPS, 5);
        assert_eq!(ONBOARDING_FOCUS_CARDS.len(), 4);
        assert_eq!(ONBOARDING_QUICK_PLUGINS.len(), 4);

        for kind in ONBOARDING_HARNESS_KINDS {
            let det = fallback_detected_engine_for(kind);
            assert_eq!(det.kind, kind);
            assert!(!det.id.is_empty());
            assert!(!det.name.is_empty());
        }
    }
}
