use crate::api::BrandThemePalette;
use crate::cross_harness_learning::{accepted_observation_count, queued_for_next_version_count};
use crate::i18n::{t, AppLanguage};
#[cfg(not(target_os = "macos"))]
use crate::permissions::open_config_directory;
use crate::permissions::open_target;
#[cfg(target_os = "macos")]
use crate::permissions::{
    open_system_settings, prompt_accessibility_access, reveal_app_in_finder, PermissionKind,
    PermissionStatus,
};
use crate::state::{
    active_cloud_plan_badge_label, CloudPlanTier, EignaSignInState, Route, SettingsTab,
};
#[cfg(not(target_os = "macos"))]
use crate::storage::default_config_dir;
use crate::theme::{
    best_contrast_ink, parse_hex_rgb, rgba_from_u8, wcag_contrast_ratio, EignaBotsTheme, ThemeMode,
    UiFontFamily,
};
use crate::updater::{UpdateState, CURRENT_APP_VERSION};
use crate::views::{
    bot_panel,
    chat::ActionIconTooltip,
    computer, devices,
    engines::render_harnesses_section,
    imports,
    plan_badge::{
        render_metallic_badge_static, render_plan_badge, render_trial_badge, spec_for_material,
        MetallicMaterial, PlanBadgeHoverState, PlanBadgeSize,
    },
    plugins,
    shell::EignaBotsShell,
};
use crate::zk_data::{ZK_SELF_CUSTODY_SUMMARY, ZK_WALLET_PASSKEY_NOTE};
use gpui::{div, prelude::*, px, rgba, svg, AnyElement, Context, FontWeight, Rgba, SharedString};

pub const MOBILE_IOS_DOWNLOAD_URL: &str = "https://bots.eigna.ai#mobile-ios";
pub const MOBILE_ANDROID_DOWNLOAD_URL: &str =
    "https://github.com/EignaLabs/eigna-bots/releases/latest";

#[cfg(target_os = "macos")]
fn status_badge_colors(status: PermissionStatus, theme: &EignaBotsTheme) -> (Rgba, Rgba) {
    match status {
        PermissionStatus::Granted => (theme.ok_bg, theme.ok_ink),
        PermissionStatus::ActionNeeded => (theme.warn_bg, theme.warn_ink),
        PermissionStatus::Optional => (theme.sunk, theme.muted),
    }
}

pub fn render_settings(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    render_settings_with_tab(shell, theme, shell.state.settings_tab, cx)
}

pub fn render_settings_with_tab(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    active_tab: SettingsTab,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let lang = state.language;
    let is_light = state.theme_mode == ThemeMode::Light;
    let is_dark = state.theme_mode == ThemeMode::Dark;
    let eigna_key_set = shell.secrets.eigna_key().is_some();
    let eigna_pq_key_active = shell
        .secrets
        .eigna_key()
        .is_some_and(crate::pq_auth::is_pq_api_key);
    let has_session_cookie = shell.secrets.eigna_session_cookie().is_some();
    let zk_cloud_synced = state.zk_vault_cloud_synced;

    let (eigna_badge_label, eigna_badge_bg, eigna_badge_ink) = if eigna_pq_key_active {
        ("PQ-Auth active", theme.ok_bg, theme.ok_ink)
    } else if state.eigna_account.is_some() {
        ("Signed in", theme.ok_bg, theme.ok_ink)
    } else if !state.models.is_empty() {
        ("Synced", theme.ok_bg, theme.ok_ink)
    } else if eigna_key_set {
        ("Key saved", theme.warn_bg, theme.warn_ink)
    } else {
        ("Offline", theme.sunk, theme.muted)
    };

    let pq = &state.pq_vault_status;
    let auto_router = state.auto_router_enabled;
    let learn_external = state.learn_from_external_harnesses;
    let queued_obs_count = queued_for_next_version_count(&state.learning_observations);
    let accepted_obs_count = accepted_observation_count(&state.learning_observations);
    let total_obs_count = state.learning_observations.len();
    let syncing_bucket = state.syncing_learning_bucket;
    let full_fingerprint = pq.full_fingerprint.clone();
    let copy_fp = full_fingerprint.clone();
    let revealed_secret = state.revealed_pq_secret.clone();
    let revealed_secs_left = state.revealed_pq_secret_secs_left;
    let revealing_secret = state.revealing_pq_secret;

    let security_spec_row = |label: &'static str, value: String| {
        div()
            .flex_1()
            .min_w(px(260.0))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_2()
            .rounded_lg()
            .bg(theme.surface_2)
            .border_1()
            .border_color(theme.hairline_subtle)
            .child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(theme.muted)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_right()
                    .font_family(crate::theme::ui_mono_font_family())
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink)
                    .child(value),
            )
    };

    // Security card: compact 2-column specs + privacy toggles + backup
    let pq_security_card = div()
        .flex()
        .flex_col()
        .gap_3p5()
        .p_5()
        .rounded_xl()
        .bg(theme.surface_1)
        .border_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child("Security"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_1p5()
                        .when(pq.vault_key_in_keychain, |el| {
                            el.child(
                                div()
                                    .px_2p5()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .bg(theme.info_bg)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.info_ink)
                                    .child("OS Keychain vault key"),
                            )
                        })
                        .child(
                            div()
                                .px_2p5()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(theme.ok_bg)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ok_ink)
                                .child(if pq.vault_encrypted {
                                    "Protected"
                                } else {
                                    "Initializing"
                                }),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(security_spec_row(
                    "Local chats",
                    "Encrypted · state.pqc.json".into(),
                ))
                .child(security_spec_row(
                    "Vault key",
                    if pq.vault_key_in_keychain {
                        "OS Keychain vault key".into()
                    } else {
                        "Local 0600 key file".into()
                    },
                ))
                .child(security_spec_row(
                    "Protocol",
                    pq.protocol_version.to_string(),
                ))
                .child(security_spec_row("KEM", pq.kem_suite.replace('+', " + ")))
                .child(security_spec_row(
                    "Signatures",
                    pq.sig_suite.replace('+', " + "),
                ))
                .child(security_spec_row("Transport", pq.pq_tls_group.clone()))
                .child(security_spec_row("Vault URI", pq.vault_uri.to_string()))
                .child(security_spec_row("Vault ID", format!("#{}", pq.vault_id))),
        )
        // Zero-knowledge self-custody PQ data key + Passkey reveal gate
        .child(
            div()
                .p_3p5()
                .rounded_lg()
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.line)
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("Zero-knowledge data key"),
                        )
                        .child(
                            div()
                                .px_2()
                                .py(px(1.5))
                                .rounded_full()
                                .bg(theme.ok_bg)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ok_ink)
                                .child(if zk_cloud_synced {
                                    "Self-custody · Cloud key synced"
                                } else {
                                    "Self-custody · Local only"
                                }),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .line_height(px(18.0))
                        .text_color(theme.soft)
                        .child(ZK_SELF_CUSTODY_SUMMARY),
                )
                .child(
                    div()
                        .text_xs()
                        .line_height(px(17.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .child(ZK_WALLET_PASSKEY_NOTE),
                )
                .child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(theme.surface_3)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme.muted)
                                .child("Public SHA-256 fingerprint"),
                        )
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .truncate()
                                .font_family(crate::theme::ui_mono_font_family())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child(full_fingerprint),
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
                                .id("settings-copy-pq-fingerprint")
                                .px_3p5()
                                .py(px(6.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.line_strong)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .hover(|s| s.bg(theme.raised))
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.copy_local_text(
                                        copy_fp.clone(),
                                        "Copied public fingerprint.",
                                        cx,
                                    );
                                }))
                                .child("Copy public fingerprint"),
                        )
                        .when(has_session_cookie, |el| {
                            el.child(
                                div()
                                    .id("settings-sync-zk-public-key")
                                    .px_3p5()
                                    .py(px(6.0))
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
                                        this.trigger_register_zk_public_key(cx);
                                        this.state.status_banner =
                                            Some("Syncing public key to zero-knowledge vault…".into());
                                        cx.notify();
                                    }))
                                    .child(if zk_cloud_synced {
                                        "Re-sync public key"
                                    } else {
                                        "Sync public key"
                                    }),
                            )
                        })
                        .child(
                            div()
                                .id("settings-reveal-pq-secret")
                                .px_3p5()
                                .py(px(6.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if revealed_secret.is_some() {
                                    theme.warn_bg
                                } else {
                                    theme.accent
                                })
                                .border_1()
                                .border_color(if revealed_secret.is_some() {
                                    theme.warn_ink
                                } else {
                                    theme.accent
                                })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if revealed_secret.is_some() {
                                    theme.warn_ink
                                } else {
                                    theme.accent_ink
                                })
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.trigger_reveal_pq_secret_with_passkey(cx);
                                }))
                                .child(if revealing_secret {
                                    "Verifying passkey…".to_string()
                                } else if revealed_secret.is_some() {
                                    format!("Hide secret ({revealed_secs_left}s)")
                                } else {
                                    "Reveal secret (Passkey required)".to_string()
                                }),
                        ),
                )
                .when_some(revealed_secret, |el, secret| {
                    let copy_secret_json = secret.recovery_json.clone();
                    let preview: String = secret
                        .recovery_json
                        .lines()
                        .take(8)
                        .collect::<Vec<_>>()
                        .join("\n");
                    el.child(
                        div()
                            .p_3()
                            .rounded_md()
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
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.warn_ink)
                                            .child(format!(
                                                "Private recovery key (auto-hides in {revealed_secs_left}s)"
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .id("settings-copy-revealed-secret")
                                                    .px_2p5()
                                                    .py(px(3.0))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.raised)
                                                    .border_1()
                                                    .border_color(theme.warn_ink)
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.ink)
                                                    .on_click(cx.listener(
                                                        move |this, _ev, _window, cx| {
                                                            this.copy_local_text(
                                                                copy_secret_json.clone(),
                                                                "Copied recovery key bundle. Keep it offline.",
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                                    .child("Copy secret"),
                                            )
                                            .child(
                                                div()
                                                    .id("settings-hide-revealed-secret")
                                                    .px_2p5()
                                                    .py(px(3.0))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.surface)
                                                    .border_1()
                                                    .border_color(theme.line)
                                                    .text_xs()
                                                    .text_color(theme.soft)
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.hide_revealed_pq_secret(cx);
                                                        },
                                                    ))
                                                    .child("Hide now"),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .p_2()
                                    .rounded_md()
                                    .bg(theme.surface_1)
                                    .border_1()
                                    .border_color(theme.hairline_subtle)
                                    .font_family(crate::theme::ui_mono_font_family())
                                    .text_size(px(11.0))
                                    .line_height(px(16.0))
                                    .text_color(theme.ink)
                                    .child(preview),
                            ),
                    )
                }),
        )
        // Export PQ Backup
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_2p5()
                .child(
                    div()
                        .id("settings-export-pq-backup")
                        .px_3p5()
                        .py(px(7.0))
                        .rounded_full()
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .bg(theme.accent)
                        .text_color(theme.accent_ink)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.trigger_export_pq_backup(cx);
                        }))
                        .child("Export backup"),
                ),
        );

    // Privacy card (moved out of sidebar into Settings -> General -> Privacy with crystal-clear copy)
    let privacy_card = div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .rounded_xl()
        .bg(theme.surface_1)
        .border_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child("Privacy"),
                ),
        )
        .child(
            div()
                .text_xs()
                .line_height(px(18.0))
                .text_color(theme.soft)
                .child("Private work stays on Eigna. Public tasks can use external harnesses in one unified interface behind the Privacy Firewall."),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .px_3p5()
                        .py_2p5()
                        .rounded_lg()
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line)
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
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child("Auto routing"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(theme.soft)
                                        .child("Pick the best model and mask secrets automatically."),
                                ),
                        )
                        .child(
                            div()
                                .id("settings-auto-router-toggle")
                                .px_3p5()
                                .py(px(6.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if auto_router {
                                    theme.ok_bg
                                } else {
                                    theme.surface
                                })
                                .border_1()
                                .border_color(if auto_router {
                                    theme.ok_ink
                                } else {
                                    theme.line_strong
                                })
                                .text_color(if auto_router { theme.ok_ink } else { theme.ink })
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    let next = !this.state.auto_router_enabled;
                                    this.set_auto_router_enabled(next, cx);
                                }))
                                .child(if auto_router { "ON" } else { "OFF" }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .px_3p5()
                        .py_2p5()
                        .rounded_lg()
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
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
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child("Learn from external harness replies"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .line_height(px(17.0))
                                                .text_color(theme.soft)
                                                .child("Scrubbed answers from external harnesses feed your encrypted Bucket so your next Eigna model version learns them into its own weights."),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("settings-learn-external-toggle")
                                        .px_3p5()
                                        .py(px(6.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(if learn_external {
                                            theme.ok_bg
                                        } else {
                                            theme.surface
                                        })
                                        .border_1()
                                        .border_color(if learn_external {
                                            theme.ok_ink
                                        } else {
                                            theme.line_strong
                                        })
                                        .text_color(if learn_external {
                                            theme.ok_ink
                                        } else {
                                            theme.ink
                                        })
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.toggle_learn_from_external_harnesses(cx);
                                        }))
                                        .child(if learn_external { "ON" } else { "OFF" }),
                                ),
                        )
                        .child(
                            div()
                                .pt_1p5()
                                .border_t_1()
                                .border_color(theme.hairline_subtle)
                                .flex()
                                .items_center()
                                .justify_between()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .font_family(crate::theme::ui_mono_font_family())
                                        .text_size(px(11.5))
                                        .text_color(theme.soft)
                                        .child(if accepted_obs_count > 0 {
                                            format!(
                                                "{queued_obs_count} {} queued for next version ({accepted_obs_count} useful)",
                                                if queued_obs_count == 1 {
                                                    "observation"
                                                } else {
                                                    "observations"
                                                }
                                            )
                                        } else {
                                            format!(
                                                "{queued_obs_count} {} queued for next version",
                                                if queued_obs_count == 1 {
                                                    "observation"
                                                } else {
                                                    "observations"
                                                }
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .id("settings-sync-learning-bucket")
                                                .px_3()
                                                .py(px(4.5))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.accent)
                                                .text_color(theme.accent_ink)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.trigger_sync_learning_bucket(cx);
                                                }))
                                                .child(if syncing_bucket {
                                                    "Syncing…"
                                                } else {
                                                    "Sync to Bucket"
                                                }),
                                        )
                                        .when(total_obs_count > 0, |el| {
                                            el.child(
                                                div()
                                                    .id("settings-clear-learning-queue")
                                                    .px_3()
                                                    .py(px(4.5))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.surface)
                                                    .border_1()
                                                    .border_color(theme.line_strong)
                                                    .text_color(theme.ink)
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .hover(|s| s.bg(theme.raised))
                                                    .on_click(cx.listener(
                                                        |this, _ev, _window, cx| {
                                                            this.clear_learning_queue(cx);
                                                        },
                                                    ))
                                                    .child("Clear queue"),
                                            )
                                        }),
                                ),
                        ),
                ),
        );

    // Eigna browser sign-in status row + inline Organization switcher when multi-org
    let eigna_account_banner = if let Some(account) = &state.eigna_account {
        let display_name = account.display_name();
        let banner_heading = if display_name.eq_ignore_ascii_case(&account.email) {
            account.org_name.clone()
        } else {
            format!("{} · {}", display_name, account.org_name)
        };
        div()
            .w_full()
            .p_3p5()
            .rounded_lg()
            .bg(theme.ok_bg)
            .border_1()
            .border_color(theme.ok_ink)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.ok_ink)
                            .child(banner_heading),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.ok_ink)
                            .child(account.email.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child({
                        let syncing_models =
                            state.status_banner.as_deref() == Some("Syncing workspace & models…");
                        let tip_theme = *theme;
                        let tip_label = if syncing_models { "Syncing…" } else { "Sync" };
                        div()
                            .id("settings-account-sync-models")
                            .w(px(30.0))
                            .h(px(30.0))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.ok_ink)
                            .hover(|s| s.bg(theme.raised))
                            .when(syncing_models, |el| el.opacity(0.6))
                            .tooltip(move |_window, cx| {
                                cx.new(|_| ActionIconTooltip {
                                    label: SharedString::from(tip_label),
                                    theme: tip_theme,
                                })
                                .into()
                            })
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.trigger_sync_eigna_models(cx);
                            }))
                            .child(
                                svg()
                                    .path("icons/refresh-cw.svg")
                                    .size(px(15.0))
                                    .text_color(theme.ok_ink),
                            )
                    })
                    .child(
                        div()
                            .id("settings-account-sign-out")
                            .px_3()
                            .py(px(6.0))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.danger_bg)
                            .text_color(theme.danger_ink)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.sign_out_eigna_account(cx);
                            }))
                            .child("Sign out"),
                    ),
            )
            .into_any_element()
    } else if let EignaSignInState::WaitingForBrowser {
        authorization_url,
        status_detail,
        ..
    } = &state.eigna_sign_in_state
    {
        let reopen_url = authorization_url.clone();
        div()
            .w_full()
            .p_3p5()
            .rounded_lg()
            .bg(theme.sunk)
            .border_1()
            .border_color(theme.line_strong)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .child("Finish sign-in in your browser"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.soft)
                            .child(status_detail.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("settings-signin-reopen")
                            .px_3()
                            .py(px(6.0))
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
                            .id("settings-signin-cancel")
                            .px_3()
                            .py(px(6.0))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.line_strong)
                            .text_color(theme.ink)
                            .text_xs()
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.cancel_eigna_sign_in(cx);
                            }))
                            .child("Cancel"),
                    ),
            )
            .into_any_element()
    } else {
        let starting = matches!(state.eigna_sign_in_state, EignaSignInState::Starting);
        div()
            .w_full()
            .p_3p5()
            .rounded_lg()
            .bg(theme.sunk)
            .border_1()
            .border_color(theme.line)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .child("Eigna account"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.soft)
                            .child("Sync your workspace and private models."),
                    ),
            )
            .child(
                div()
                    .id("settings-sign-in-eigna")
                    .px_4()
                    .py(px(7.0))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(theme.accent)
                    .text_color(theme.accent_ink)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.trigger_eigna_browser_sign_in(cx);
                    }))
                    .child(if starting { "Opening..." } else { "Sign in" }),
            )
            .into_any_element()
    };

    let org_switcher_row = state.eigna_account.as_ref().and_then(|account| {
        if account.memberships.len() <= 1 {
            return None;
        }
        let active_org_id = account.org_id.clone();
        let pills: Vec<_> = account
            .memberships
            .iter()
            .map(|m| {
                let is_cur = m.org_id == active_org_id;
                let slug = m.org_slug.clone();
                div()
                    .id(SharedString::from(format!("settings-org-{}", m.org_slug)))
                    .px_2p5()
                    .py(px(5.0))
                    .rounded_full()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if is_cur { theme.ok_ink } else { theme.line })
                    .bg(if is_cur { theme.ok_bg } else { theme.surface_2 })
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_cur { theme.ok_ink } else { theme.ink })
                    .hover(|s| if is_cur { s } else { s.bg(theme.sunk) })
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        if !is_cur {
                            this.trigger_switch_eigna_org(slug.clone(), cx);
                        }
                    }))
                    .child(crate::views::render_org_logo_badge(
                        m.logo_url(),
                        16.0,
                        if is_cur { theme.ok_ink } else { theme.ink },
                        if is_cur { theme.surface } else { theme.sunk },
                        if is_cur { theme.ok_ink } else { theme.line },
                    ))
                    .child(m.org_display_name.clone())
            })
            .collect();

        Some(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(div().text_xs().text_color(theme.soft).child("Organization"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_1p5()
                        .children(pills),
                ),
        )
    });

    // Account & Profile card
    let account_and_eigna_card = div()
        .flex()
        .flex_col()
        .gap_3p5()
        .p_5()
        .rounded_xl()
        .bg(theme.surface_1)
        .border_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child("Account"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .when_some(state.trial_badge_label(), |el, trial_lbl| {
                            el.child(render_trial_badge(
                                "settings-account-trial-badge",
                                trial_lbl,
                                PlanBadgeSize::Regular,
                                theme,
                            ))
                        })
                        .when(
                            state.trial_badge_label().is_none()
                                && active_cloud_plan_badge_label(state.cloud_quota.plan).is_some(),
                            |el| {
                                el.child(render_plan_badge(
                                    "settings-account-plan-badge",
                                    state.cloud_quota.plan,
                                    PlanBadgeSize::Regular,
                                    shell,
                                    theme,
                                    cx,
                                ))
                            },
                        )
                        .child(
                            div()
                                .px_2p5()
                                .py(px(2.0))
                                .rounded_full()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .bg(eigna_badge_bg)
                                .text_color(eigna_badge_ink)
                                .child(eigna_badge_label),
                        ),
                ),
        )
        .child(eigna_account_banner)
        .when_some(org_switcher_row, |el, row| el.child(row))
        .child(
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(theme.soft).child("Name"))
                        .child(shell.settings_user_input.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(theme.soft).child("Workspace"))
                        .child(shell.settings_company_input.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(theme.soft).child("API URL"))
                        .child(shell.settings_eigna_url_input.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(theme.soft).child("API key"))
                        .child(shell.settings_eigna_key_input.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id("settings-save-profile")
                        .px_4()
                        .py(px(7.0))
                        .rounded_full()
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line_strong)
                        .text_color(theme.ink)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.save_profile_and_eigna_credentials(cx);
                        }))
                        .child("Save"),
                )
                .child({
                    let syncing_models =
                        state.status_banner.as_deref() == Some("Syncing workspace & models…");
                    let tip_theme = *theme;
                    let tip_label = if syncing_models {
                        "Syncing…"
                    } else {
                        "Sync models"
                    };
                    div()
                        .id("settings-sync-eigna-models")
                        .w(px(32.0))
                        .h(px(32.0))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(theme.accent)
                        .hover(|s| s.opacity(0.88))
                        .when(syncing_models, |el| el.opacity(0.6))
                        .tooltip(move |_window, cx| {
                            cx.new(|_| ActionIconTooltip {
                                label: SharedString::from(tip_label),
                                theme: tip_theme,
                            })
                            .into()
                        })
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.trigger_sync_eigna_models(cx);
                        }))
                        .child(
                            svg()
                                .path("icons/refresh-cw.svg")
                                .size(px(15.0))
                                .text_color(theme.accent_ink),
                        )
                }),
        );

    let active_font = state.ui_font;
    let font_cards: Vec<_> = UiFontFamily::ALL
        .into_iter()
        .map(|font| {
            let active = active_font == font;
            let card_id = SharedString::from(format!("settings-font-{}", font.id()));
            div()
                .id(card_id)
                .flex_1()
                .min_w(px(200.0))
                .flex()
                .flex_col()
                .gap_1()
                .px_3p5()
                .py_3()
                .rounded_lg()
                .cursor_pointer()
                .font_family(font.gpui_family())
                .border_1()
                .border_color(if active { theme.accent } else { theme.line })
                .bg(if active {
                    theme.raised
                } else {
                    theme.surface_2
                })
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(theme.surface_3).border_color(theme.line_strong)
                    }
                })
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.set_ui_font(font, cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(font.label()),
                        )
                        .when(active, |el| {
                            el.child(
                                div()
                                    .px_2()
                                    .py(px(1.5))
                                    .rounded_full()
                                    .bg(theme.accent)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.accent_ink)
                                    .child("Active"),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.soft)
                        .child("Aa · Clean workspace"),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.muted)
                        .child(font.subtitle()),
                )
        })
        .collect();

    let appearance_card = div()
        .flex()
        .flex_col()
        .gap_4()
        .p_5()
        .rounded_xl()
        .bg(theme.surface_1)
        .border_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_3()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child(t(lang, "settings.appearance.title")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("settings-theme-light")
                                .px_4()
                                .py(px(6.0))
                                .rounded_full()
                                .cursor_pointer()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .border_1()
                                .border_color(if is_light {
                                    theme.accent
                                } else {
                                    theme.line_strong
                                })
                                .bg(if is_light { theme.accent } else { theme.sunk })
                                .text_color(if is_light {
                                    theme.accent_ink
                                } else {
                                    theme.soft
                                })
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.set_theme_mode(ThemeMode::Light, cx);
                                }))
                                .child(t(lang, "settings.appearance.light")),
                        )
                        .child(
                            div()
                                .id("settings-theme-dark")
                                .px_4()
                                .py(px(6.0))
                                .rounded_full()
                                .cursor_pointer()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .border_1()
                                .border_color(if is_dark {
                                    theme.accent
                                } else {
                                    theme.line_strong
                                })
                                .bg(if is_dark { theme.accent } else { theme.sunk })
                                .text_color(if is_dark {
                                    theme.accent_ink
                                } else {
                                    theme.soft
                                })
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.set_theme_mode(ThemeMode::Dark, cx);
                                }))
                                .child(t(lang, "settings.appearance.dark")),
                        ),
                ),
        )
        .child(div().h(px(1.0)).w_full().bg(theme.hairline_subtle))
        // Language selector (1-JSON-per-language: EN / ES / DE)
        .child({
            let lang_buttons: Vec<AnyElement> = AppLanguage::ALL
                .into_iter()
                .map(|option| {
                    let active = lang == option;
                    div()
                        .id(SharedString::from(format!(
                            "settings-language-{}",
                            option.code()
                        )))
                        .px_3p5()
                        .py(px(6.0))
                        .rounded_full()
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .border_1()
                        .border_color(if active {
                            theme.accent
                        } else {
                            theme.line_strong
                        })
                        .bg(if active { theme.accent } else { theme.sunk })
                        .text_color(if active { theme.accent_ink } else { theme.soft })
                        .hover(|s| {
                            if active {
                                s
                            } else {
                                s.bg(theme.surface_3).text_color(theme.ink)
                            }
                        })
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.set_language(option, cx);
                        }))
                        .child(option.native_name())
                        .into_any_element()
                })
                .collect();

            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(200.0))
                        .flex()
                        .items_start()
                        .gap_2p5()
                        .child(
                            svg()
                                .path("icons/globe.svg")
                                .mt(px(2.0))
                                .size(px(15.0))
                                .text_color(theme.soft),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(t(lang, "settings.language.title")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .child(t(lang, "settings.language.subtitle")),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_1p5()
                        .children(lang_buttons),
                )
        })
        .child(div().h(px(1.0)).w_full().bg(theme.hairline_subtle))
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
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child(t(lang, "settings.appearance.font")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted)
                                .child(active_font.label()),
                        ),
                )
                .child(div().flex().flex_wrap().gap_2().children(font_cards)),
        )
        .child(div().h(px(1.0)).w_full().bg(theme.hairline_subtle))
        .child({
            let show_orchestrator = !state.hide_orchestrator_bot;
            div()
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
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child(t(lang, "settings.appearance.showOrchestratorTitle")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted)
                                .child(t(lang, "settings.appearance.showOrchestratorDesc")),
                        ),
                )
                .child(
                    div()
                        .id("settings-toggle-orchestrator-sidebar")
                        .flex_shrink_0()
                        .px_3p5()
                        .py(px(6.0))
                        .rounded_full()
                        .cursor_pointer()
                        .border_1()
                        .border_color(if show_orchestrator {
                            theme.accent
                        } else {
                            theme.line_strong
                        })
                        .bg(if show_orchestrator {
                            theme.accent
                        } else {
                            theme.sunk
                        })
                        .hover(|s| {
                            if show_orchestrator {
                                s.opacity(0.92)
                            } else {
                                s.bg(theme.surface_3)
                            }
                        })
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if show_orchestrator {
                            theme.accent_ink
                        } else {
                            theme.ink
                        })
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.set_hide_orchestrator_bot(show_orchestrator, cx);
                        }))
                        .child(
                            svg()
                                .path(if show_orchestrator {
                                    "icons/eye.svg"
                                } else {
                                    "icons/eye-off.svg"
                                })
                                .size(px(12.5))
                                .text_color(if show_orchestrator {
                                    theme.accent_ink
                                } else {
                                    theme.soft
                                }),
                        )
                        .child(if show_orchestrator { "Shown" } else { "Hidden" }),
                )
        })
        .child(div().h(px(1.0)).w_full().bg(theme.hairline_subtle))
        // Walkthrough / Replay onboarding button
        .child(
            div()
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
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child(t(lang, "settings.walkthrough.title")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted)
                                .child(t(lang, "settings.walkthrough.subtitle")),
                        ),
                )
                .child(
                    div()
                        .id("settings-replay-onboarding")
                        .flex_shrink_0()
                        .px_3p5()
                        .py(px(6.0))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line_strong)
                        .hover(|s| s.bg(theme.surface_3))
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.open_onboarding_walkthrough(cx);
                        }))
                        .child(
                            svg()
                                .path("icons/sparkles.svg")
                                .size(px(12.5))
                                .text_color(theme.soft),
                        )
                        .child(t(lang, "settings.walkthrough.replayButton")),
                ),
        );

    #[cfg(target_os = "macos")]
    let permissions_card = {
        let all_granted = state.permissions.all_required_granted();
        let (perm_summary_bg, perm_summary_ink) = if all_granted {
            (theme.ok_bg, theme.ok_ink)
        } else {
            (theme.warn_bg, theme.warn_ink)
        };
        let perm_summary_text = if all_granted {
            "All set".to_string()
        } else {
            format!(
                "{}/{} granted",
                state.permissions.required_granted_count(),
                state.permissions.required_total_count()
            )
        };

        let permission_rows: Vec<_> = state
            .permissions
            .items
            .iter()
            .map(|item| {
                let kind = item.kind;
                let title = item.title;
                let (badge_bg, badge_ink) = status_badge_colors(item.status, theme);
                let open_id = SharedString::from(format!("settings-perm-open-{}", kind.id()));
                let is_accessibility_action = kind == PermissionKind::Accessibility
                    && item.status == PermissionStatus::ActionNeeded;
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .bg(theme.sunk)
                    .border_1()
                    .border_color(if is_accessibility_action {
                        theme.warn_ink
                    } else {
                        theme.line
                    })
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .child(item.title),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .px_2()
                                    .py(px(1.5))
                                    .rounded_full()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .bg(badge_bg)
                                    .text_color(badge_ink)
                                    .child(item.status.label()),
                            )
                            .when(is_accessibility_action, |el| {
                                el.child(
                                    div()
                                        .id("settings-perm-prompt-accessibility")
                                        .px_2p5()
                                        .py(px(4.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            let trusted = prompt_accessibility_access();
                                            this.state.refresh_permissions();
                                            this.state.status_banner = Some(if trusted {
                                                "Accessibility granted.".into()
                                            } else {
                                                "Enable Eigna Bots in Accessibility, then Re-check."
                                                    .into()
                                            });
                                            cx.notify();
                                        }))
                                        .child("Allow"),
                                )
                            })
                            .child(
                                div()
                                    .id(open_id)
                                    .px_2p5()
                                    .py(px(4.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .bg(theme.surface)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .text_color(theme.ink)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        match open_system_settings(kind) {
                                            Ok(()) => {
                                                this.state.status_banner =
                                                    Some(format!("Opened {title} settings."));
                                            }
                                            Err(err) => {
                                                this.state.status_banner = Some(err);
                                            }
                                        }
                                        cx.notify();
                                    }))
                                    .child("Open"),
                            ),
                    )
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded_xl()
            .bg(theme.surface_1)
            .border_1()
            .border_color(theme.line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.ink)
                            .child("Mac permissions"),
                    )
                    .child(
                        div()
                            .px_2p5()
                            .py(px(2.0))
                            .rounded_full()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .bg(perm_summary_bg)
                            .text_color(perm_summary_ink)
                            .child(perm_summary_text),
                    ),
            )
            .child(div().flex().flex_col().gap_1p5().children(permission_rows))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .id("settings-recheck-permissions")
                            .px_3p5()
                            .py(px(6.0))
                            .rounded_full()
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .bg(theme.accent)
                            .text_color(theme.accent_ink)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.recheck_permissions_with_prompt(cx);
                            }))
                            .child("Re-check"),
                    )
                    .child(
                        div()
                            .id("settings-reveal-in-finder")
                            .px_3p5()
                            .py(px(6.0))
                            .rounded_full()
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .border_1()
                            .border_color(theme.line_strong)
                            .bg(theme.sunk)
                            .text_color(theme.ink)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                match reveal_app_in_finder() {
                                    Ok(_) => {
                                        this.state.status_banner =
                                            Some("Revealed app in Finder.".into());
                                    }
                                    Err(err) => {
                                        this.state.status_banner = Some(err);
                                    }
                                }
                                cx.notify();
                            }))
                            .child("Reveal app"),
                    ),
            )
    };

    #[cfg(not(target_os = "macos"))]
    let permissions_card = {
        let config_dir_label = default_config_dir().display().to_string();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded_xl()
            .bg(theme.surface_1)
            .border_1()
            .border_color(theme.line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.ink)
                            .child("Workspace storage"),
                    )
                    .child(
                        div()
                            .px_2p5()
                            .py(px(2.0))
                            .rounded_full()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .bg(theme.ok_bg)
                            .text_color(theme.ok_ink)
                            .child("Ready"),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.soft)
                    .child(config_dir_label),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("settings-open-vault-folder")
                            .px_3p5()
                            .py(px(6.0))
                            .rounded_full()
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .bg(theme.accent)
                            .text_color(theme.accent_ink)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                let dir = default_config_dir();
                                match open_config_directory(&dir) {
                                    Ok(_) => {
                                        this.state.status_banner =
                                            Some("Opened workspace folder.".into());
                                    }
                                    Err(err) => {
                                        this.state.status_banner = Some(err);
                                    }
                                }
                                cx.notify();
                            }))
                            .child("Open folder"),
                    )
                    .child(
                        div()
                            .id("settings-open-permissions-setup")
                            .px_3p5()
                            .py(px(6.0))
                            .rounded_full()
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .border_1()
                            .border_color(theme.line_strong)
                            .bg(theme.sunk)
                            .text_color(theme.ink)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.state.route = Route::Onboarding;
                                cx.notify();
                            }))
                            .child("Setup"),
                    ),
            )
    };

    let imports_count = state.local_sessions.len();
    let imports_label = SettingsTab::Imports.localized_label(lang);
    let imports_tab_label = if imports_count > 0 {
        format!("{imports_label} · {imports_count}")
    } else {
        imports_label.to_string()
    };

    let tab_button =
        |id: &'static str, label: String, tab: SettingsTab, cx: &mut Context<EignaBotsShell>| {
            let active = active_tab == tab;
            let icon_color = if active { theme.accent_ink } else { theme.soft };
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_1p5()
                .flex_shrink_0()
                .whitespace_nowrap()
                .px_2p5()
                .py(px(6.0))
                .rounded_full()
                .cursor_pointer()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .border_1()
                .border_color(if active { theme.accent } else { theme.line })
                .bg(if active { theme.accent } else { theme.surface })
                .text_color(icon_color)
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(theme.sunk).text_color(theme.ink)
                    }
                })
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    if tab != SettingsTab::General {
                        this.hide_revealed_pq_secret(cx);
                    }
                    this.state.route = Route::Settings;
                    this.state.settings_tab = tab;
                    if tab == SettingsTab::Vault {
                        this.sync_vault_row_inputs(cx);
                    } else if tab == SettingsTab::Theming {
                        this.sync_theming_inputs(cx);
                    } else if tab == SettingsTab::Voices {
                        this.trigger_refresh_bot_voices(cx);
                    }
                    cx.notify();
                }))
                .child(
                    svg()
                        .path(tab.icon_path())
                        .size(px(14.0))
                        .flex_shrink_0()
                        .text_color(icon_color),
                )
                .child(label)
        };

    let tab_bar = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_1p5()
        .child(tab_button(
            "settings-tab-general",
            SettingsTab::General.localized_label(lang).into(),
            SettingsTab::General,
            cx,
        ))
        .child(tab_button(
            "settings-tab-devices",
            SettingsTab::Devices.localized_label(lang).into(),
            SettingsTab::Devices,
            cx,
        ))
        .child(tab_button(
            "settings-tab-plugins",
            SettingsTab::Plugins.localized_label(lang).into(),
            SettingsTab::Plugins,
            cx,
        ))
        .child(tab_button(
            "settings-tab-vault",
            SettingsTab::Vault.localized_label(lang).into(),
            SettingsTab::Vault,
            cx,
        ))
        .child(tab_button(
            "settings-tab-theming",
            SettingsTab::Theming.localized_label(lang).into(),
            SettingsTab::Theming,
            cx,
        ))
        .child(tab_button(
            "settings-tab-voices",
            SettingsTab::Voices.localized_label(lang).into(),
            SettingsTab::Voices,
            cx,
        ))
        .child(tab_button(
            "settings-tab-shared-vm",
            SettingsTab::SharedVm.localized_label(lang).into(),
            SettingsTab::SharedVm,
            cx,
        ))
        .child(tab_button(
            "settings-tab-imports",
            imports_tab_label,
            SettingsTab::Imports,
            cx,
        ));

    let cloud_credits_card = {
        let quota = &state.cloud_quota;
        let is_free = quota.plan == CloudPlanTier::FreeLocal;
        let hard_cutoff = !is_free && quota.is_hard_cutoff();
        let (plan_badge_bg, plan_badge_ink) = if hard_cutoff {
            (theme.danger_bg, theme.danger_ink)
        } else if is_free {
            (theme.ok_bg, theme.ok_ink)
        } else {
            (theme.info_bg, theme.info_ink)
        };
        let plan_badge_text = if hard_cutoff {
            "Credits paused".to_string()
        } else {
            format!(
                "{} · {}",
                quota.plan.display_name(),
                quota.plan.price_label()
            )
        };
        let cloud_spec_tile = |label: &'static str, value: String| {
            div()
                .flex_1()
                .min_w(px(200.0))
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.hairline_subtle)
                .child(div().text_xs().text_color(theme.muted).child(label))
                .child(
                    div()
                        .font_family(crate::theme::ui_mono_font_family())
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .child(value),
                )
        };

        div()
            .flex()
            .flex_col()
            .gap_3p5()
            .p_5()
            .rounded_xl()
            .bg(theme.surface_1)
            .border_1()
            .border_color(theme.line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child("Cloud & credits"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(theme.soft)
                                    .child("Run Bots free on this computer or in isolated Eigna Cloud VMs."),
                            ),
                    )
                    .child(if hard_cutoff {
                        div()
                            .px_2p5()
                            .py(px(2.0))
                            .rounded_full()
                            .bg(plan_badge_bg)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(plan_badge_ink)
                            .child(plan_badge_text)
                            .into_any_element()
                    } else {
                        let trial_badge = state.trial_badge_label();
                        let has_stripe = state.has_stripe_billing();
                        let opening_portal = state.opening_billing_portal;
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .when_some(trial_badge.clone(), |row, lbl| {
                                row.child(render_trial_badge(
                                    "settings-cloud-trial-badge",
                                    lbl,
                                    PlanBadgeSize::Regular,
                                    theme,
                                ))
                            })
                            .when(trial_badge.is_none(), |row| {
                                row.child(render_plan_badge(
                                    "settings-cloud-plan-badge",
                                    quota.plan,
                                    PlanBadgeSize::Regular,
                                    shell,
                                    theme,
                                    cx,
                                ))
                                .when(quota.plan != CloudPlanTier::Unlimited, |r| {
                                    r.child(
                                        div()
                                            .font_family(crate::theme::ui_mono_font_family())
                                            .text_xs()
                                            .text_color(theme.muted)
                                            .child(quota.plan.price_label()),
                                    )
                                })
                            })
                            .when(has_stripe, |row| {
                                row.child(
                                    div()
                                        .id("settings-manage-billing-btn")
                                        .px_3p5()
                                        .py(px(5.5))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .hover(|s| s.bg(theme.raised))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            if !this.state.opening_billing_portal {
                                                this.trigger_open_billing_portal(cx);
                                            }
                                        }))
                                        .child(if opening_portal {
                                            "Opening billing…"
                                        } else {
                                            "Manage billing"
                                        }),
                                )
                            })
                            .into_any_element()
                    }),
            )
            .when_some(
                state
                    .cloud_billing_status
                    .as_ref()
                    .filter(|s| s.is_trial)
                    .cloned(),
                |card, billing| {
                    let expiry_copy = match billing.trial_end_date_short() {
                        Some(date) => format!(
                            "Zero-card trial active through {date}. Upgrade anytime to keep isolated Cloud VMs and 24/7 routines running."
                        ),
                        None => "Zero-card trial active. Upgrade anytime to keep isolated Cloud VMs and 24/7 routines running.".to_string(),
                    };
                    let (strip_bg, strip_border, strip_ink) = match theme.mode {
                        ThemeMode::Dark => (rgba(0x38bdf814), rgba(0x7dd3fc38), theme.ink),
                        ThemeMode::Light => (rgba(0x0284c710), rgba(0x0284c733), theme.ink),
                    };
                    card.child(
                        div()
                            .p_3()
                            .rounded_lg()
                            .bg(strip_bg)
                            .border_1()
                            .border_color(strip_border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .flex_wrap()
                            .gap_2p5()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(220.0))
                                    .text_xs()
                                    .line_height(px(17.5))
                                    .text_color(strip_ink)
                                    .child(expiry_copy),
                            )
                            .child(
                                div()
                                    .id("settings-trial-upgrade-link")
                                    .px_3()
                                    .py(px(5.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .hover(|s| s.bg(theme.surface_3))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.state.open_cloud_subscribe_modal();
                                        cx.notify();
                                    }))
                                    .child("Upgrade"),
                            ),
                    )
                },
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(cloud_spec_tile(
                        "Plan",
                        quota.plan.display_name().to_string(),
                    ))
                    .child(cloud_spec_tile(
                        "Saved cloud bots",
                        quota.saved_bots_summary(),
                    ))
                    .child(cloud_spec_tile("Active VMs", quota.active_vms_summary()))
                    .child(cloud_spec_tile(
                        "VM hours left",
                        quota.vm_hours_remaining_summary(),
                    ))
                    .child(cloud_spec_tile("Credits", quota.credits_summary()))
                    .child(cloud_spec_tile("Auto-pause", quota.auto_pause_summary())),
            )
            .when(
                cfg!(debug_assertions)
                    && std::env::var("EIGNA_BOTS_FIXTURE_SCENARIO").as_deref()
                        == Ok("badges-showcase"),
                |card| {
                    let rest = PlanBadgeHoverState::default();
                    let hovered = PlanBadgeHoverState {
                        hovered: true,
                        hover_x: 0.62,
                        hover_y: 0.35,
                        phase: 0.42,
                    };
                    let materials = [
                        (MetallicMaterial::MatteSlate, "Free"),
                        (MetallicMaterial::BrushedGraphite, "Starter"),
                        (MetallicMaterial::BrushedSilverTitanium, "Pro"),
                        (MetallicMaterial::AnodizedCobalt, "Team"),
                        (MetallicMaterial::AnodizedRoyalViolet, "Enterprise"),
                        (MetallicMaterial::IridescentObsidianPlatinum, "Unlimited"),
                    ];
                    card.child(
                        div()
                            .w_full()
                            .p_3()
                            .rounded_lg()
                            .bg(theme.canvas)
                            .border_1()
                            .border_color(theme.line)
                            .flex()
                            .flex_col()
                            .gap_2p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted)
                                    .child("Metallic Tier Ladder (Rest vs Hover)"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .gap_2p5()
                                    .children(materials.into_iter().enumerate().map(
                                        |(idx, (mat, lbl))| {
                                            render_metallic_badge_static(
                                                format!("badge-showcase-rest-{idx}"),
                                                spec_for_material(mat, lbl, theme.mode),
                                                PlanBadgeSize::Regular,
                                                rest,
                                            )
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .gap_2p5()
                                    .children(materials.into_iter().enumerate().map(
                                        |(idx, (mat, lbl))| {
                                            render_metallic_badge_static(
                                                format!("badge-showcase-hover-{idx}"),
                                                spec_for_material(mat, lbl, theme.mode),
                                                PlanBadgeSize::Regular,
                                                hovered,
                                            )
                                        },
                                    )),
                            ),
                    )
                },
            )
            .when(is_free || hard_cutoff, |el| {
                el.child(
                    div()
                        .p_3p5()
                        .rounded_lg()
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
                                .child(if is_free {
                                    "Upgrade to Pro Cloud ($29/mo) for 15 saved isolated VMs, 2 active at once, 120 h/mo compute, 5 min idle auto-pause, and $8 in credits."
                                } else {
                                    "Cloud runs are paused at $0.00 credits or exhausted VM hours. Add prepaid credits to resume cloud VMs; local Bots remain free."
                                }),
                        )
                        .child(
                            div()
                                .id("settings-open-cloud-billing")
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
                                .child(if is_free { "Subscribe" } else { "Add credits" }),
                        ),
                )
            })
    };

    let mobile_apps_card = {
        let store_btn = |id: &'static str,
                         icon_path: &'static str,
                         title: &'static str,
                         subtitle: &'static str,
                         url: &'static str| {
            div()
                .id(id)
                .flex_1()
                .min_w(px(230.0))
                .px_4()
                .py_3()
                .rounded_xl()
                .cursor_pointer()
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.line_strong)
                .hover(|s| s.bg(theme.surface_3).border_color(theme.accent))
                .flex()
                .items_center()
                .gap_3()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    let _ = open_target(url);
                    this.state.status_banner = Some(format!("Opened {title} download page."));
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(36.0))
                        .rounded(px(10.0))
                        .bg(theme.canvas)
                        .border_1()
                        .border_color(theme.line)
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .child(svg().path(icon_path).size(px(19.0)).text_color(theme.ink)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.5))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(theme.soft)
                                .child(subtitle),
                        ),
                )
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded_xl()
            .bg(theme.surface_1)
            .border_1()
            .border_color(theme.line)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.ink)
                            .child("Get Eigna Bots on Mobile"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.soft)
                            .child("Run your Bots, 24/7 Cloud Routines, voice mode, and PQ Vault on native iOS and Android."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_3()
                    .child(store_btn(
                        "settings-download-ios-btn",
                        "icons/apple-store.svg",
                        "Download for iOS",
                        "App Store & TestFlight · Native SwiftUI",
                        MOBILE_IOS_DOWNLOAD_URL,
                    ))
                    .child(store_btn(
                        "settings-download-android-btn",
                        "icons/google-play.svg",
                        "Download for Android",
                        "Google Play & APK · Native Kotlin",
                        MOBILE_ANDROID_DOWNLOAD_URL,
                    )),
            )
            .child({
                let (remote_active, remote_endpoint, remote_token) =
                    shell.mobile_tailscale_pairing_info();
                let enabled = state.remote_mobile_acp_enabled || remote_active;
                let endpoint_display = remote_endpoint
                    .clone()
                    .unwrap_or_else(|| "Enable to expose Tailscale IP:17945".into());
                let token_masked = remote_token
                    .as_deref()
                    .map(|t| {
                        let head: String = t.chars().take(8).collect();
                        let tail: String = t.chars().rev().take(6).collect::<String>().chars().rev().collect();
                        format!("{head}…{tail}")
                    })
                    .unwrap_or_else(|| "Generating on launch".into());
                let endpoint_for_copy = remote_endpoint.clone();
                let token_for_copy = remote_token.clone();

                div()
                    .mt_2()
                    .pt_3()
                    .border_t_1()
                    .border_color(theme.hairline_subtle)
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.ink)
                                                    .child("Connect Mobile (Tailscale)"),
                                            )
                                            .child(
                                                div()
                                                    .px_2()
                                                    .py(px(1.5))
                                                    .rounded_full()
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .bg(if enabled { theme.ok_bg } else { theme.sunk })
                                                    .text_color(if enabled { theme.ok_ink } else { theme.muted })
                                                    .child(if enabled { "Active" } else { "Off" }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted)
                                            .child("Opt-in Herdr-style TCP bridge so Eigna Bots on iPhone or Android can control this computer's local Bots over Tailscale with your 256-bit ACP token."),
                                    ),
                            )
                            .child(
                                div()
                                    .id("settings-toggle-remote-mobile-acp")
                                    .flex_shrink_0()
                                    .px_3()
                                    .py_1p5()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .bg(if enabled { theme.surface_2 } else { theme.accent })
                                    .text_color(if enabled { theme.ink } else { theme.accent_ink })
                                    .border_1()
                                    .border_color(if enabled { theme.line_strong } else { theme.accent })
                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                        this.set_remote_mobile_acp_enabled(!enabled, cx);
                                    }))
                                    .child(if enabled { "Disable" } else { "Enable" }),
                            ),
                    )
                    .when(enabled, |box_el| {
                        box_el.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(220.0))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .px_3()
                                        .py_2()
                                        .rounded_lg()
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.hairline_subtle)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_size(px(10.5))
                                                        .text_color(theme.muted)
                                                        .child("TAILSCALE HOST:PORT"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(crate::theme::ui_mono_font_family())
                                                        .text_color(theme.ink)
                                                        .child(endpoint_display),
                                                ),
                                        )
                                        .when_some(endpoint_for_copy, |el, ep| {
                                            el.child(
                                                div()
                                                    .id("settings-copy-tailscale-endpoint")
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_md()
                                                    .bg(theme.surface)
                                                    .border_1()
                                                    .border_color(theme.line)
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .text_color(theme.ink)
                                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(ep.clone()));
                                                        this.state.status_banner = Some("Copied Tailscale host:port.".into());
                                                        cx.notify();
                                                    }))
                                                    .child("Copy"),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(220.0))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .px_3()
                                        .py_2()
                                        .rounded_lg()
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.hairline_subtle)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_size(px(10.5))
                                                        .text_color(theme.muted)
                                                        .child("256-BIT ACP TOKEN"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(crate::theme::ui_mono_font_family())
                                                        .text_color(theme.ink)
                                                        .child(token_masked),
                                                ),
                                        )
                                        .when_some(token_for_copy, |el, tok| {
                                            el.child(
                                                div()
                                                    .id("settings-copy-tailscale-token")
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_md()
                                                    .bg(theme.surface)
                                                    .border_1()
                                                    .border_color(theme.line)
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .text_color(theme.ink)
                                                    .on_click(cx.listener(move |this, _ev, _w, cx| {
                                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(tok.clone()));
                                                        this.state.status_banner = Some("Copied 256-bit ACP pairing token.".into());
                                                        cx.notify();
                                                    }))
                                                    .child("Copy token"),
                                            )
                                        }),
                                ),
                        )
                    })
            })
    };

    let updates_card = {
        let (upd_badge_label, upd_badge_bg, upd_badge_ink, upd_summary) = match &state.update_state
        {
            UpdateState::Idle => (
                format!("v{CURRENT_APP_VERSION}"),
                theme.sunk,
                theme.soft,
                "Automatic checks run in the background on startup.".to_string(),
            ),
            UpdateState::Checking => (
                "Checking…".into(),
                theme.info_bg,
                theme.info_ink,
                "Checking for a newer version of Eigna Bots…".to_string(),
            ),
            UpdateState::UpToDate { current } => (
                format!("v{current} · Up to date"),
                theme.ok_bg,
                theme.ok_ink,
                "You are running the latest version.".to_string(),
            ),
            UpdateState::Available { version, notes, .. } => (
                format!("v{version} available"),
                theme.info_bg,
                theme.info_ink,
                if notes.is_empty() {
                    format!("Version {version} is ready to download.")
                } else {
                    notes.clone()
                },
            ),
            UpdateState::Downloading { version, percent } => (
                format!("Downloading · {percent}%"),
                theme.info_bg,
                theme.info_ink,
                format!("Streaming v{version} and verifying SHA-256 checksum…"),
            ),
            UpdateState::ReadyToRestart { version, .. } => (
                format!("v{version} ready"),
                theme.ok_bg,
                theme.ok_ink,
                format!("Verified v{version} is staged and signed. Restart to apply."),
            ),
            UpdateState::Error(err) => (
                "Check failed".into(),
                theme.danger_bg,
                theme.danger_ink,
                err.clone(),
            ),
        };

        let action_btn = match &state.update_state {
            UpdateState::Available { version, .. } => div()
                .id("settings-update-download")
                .px_4()
                .py(px(6.0))
                .rounded_full()
                .cursor_pointer()
                .bg(theme.accent)
                .text_color(theme.accent_ink)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.trigger_download_update(cx);
                }))
                .child(format!("Download v{version}"))
                .into_any_element(),
            UpdateState::ReadyToRestart { .. } => div()
                .id("settings-update-restart")
                .px_4()
                .py(px(6.0))
                .rounded_full()
                .cursor_pointer()
                .bg(theme.accent)
                .text_color(theme.accent_ink)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.trigger_restart_to_update(cx);
                }))
                .child("Restart to update")
                .into_any_element(),
            UpdateState::Downloading { percent, .. } => div()
                .px_3p5()
                .py(px(6.0))
                .rounded_full()
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.line)
                .font_family(crate::theme::ui_mono_font_family())
                .text_xs()
                .text_color(theme.ink)
                .child(format!("{percent}%"))
                .into_any_element(),
            UpdateState::Checking => div()
                .px_3p5()
                .py(px(6.0))
                .rounded_full()
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.line)
                .text_xs()
                .text_color(theme.muted)
                .child("Checking…")
                .into_any_element(),
            UpdateState::Idle | UpdateState::UpToDate { .. } | UpdateState::Error(_) => div()
                .id("settings-check-updates")
                .px_4()
                .py(px(6.0))
                .rounded_full()
                .cursor_pointer()
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.line_strong)
                .text_color(theme.ink)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .hover(|s| s.bg(theme.raised))
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.trigger_check_for_updates(true, cx);
                }))
                .child(t(lang, "settings.updates.checkForUpdates"))
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded_xl()
            .bg(theme.surface_1)
            .border_1()
            .border_color(theme.line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child(t(lang, "settings.updates.title")),
                            )
                            .child(
                                div()
                                    .px_2p5()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .bg(upd_badge_bg)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(upd_badge_ink)
                                    .child(upd_badge_label),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("settings-open-release-notes")
                                    .px_3p5()
                                    .py(px(6.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .hover(|s| s.bg(theme.surface_3))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.state.changelog_modal_open = true;
                                        cx.notify();
                                    }))
                                    .child(t(lang, "settings.updates.releaseNotes")),
                            )
                            .child(action_btn),
                    ),
            )
            .child(div().text_xs().text_color(theme.soft).child(upd_summary))
    };

    let tab_body: AnyElement = match active_tab {
        SettingsTab::General => {
            #[cfg(debug_assertions)]
            if std::env::var("EIGNA_BOTS_FIXTURE_SCENARIO").as_deref() == Ok("settings-security") {
                return div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w(px(740.0))
                            .max_w_full()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(pq_security_card)
                            .child(permissions_card),
                    )
                    .into_any_element();
            }
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(account_and_eigna_card)
                .child(cloud_credits_card)
                .child(mobile_apps_card)
                .child(privacy_card)
                .child(appearance_card)
                .child(updates_card)
                .child(render_harnesses_section(shell, theme, cx))
                .child(pq_security_card)
                .child(permissions_card)
                .into_any_element()
        }
        SettingsTab::Devices => devices::render_devices(shell, theme, cx),
        SettingsTab::Plugins => plugins::render_plugins(shell, theme, cx),
        SettingsTab::Vault => div()
            .p_5()
            .rounded_xl()
            .bg(theme.surface_1)
            .border_1()
            .border_color(theme.line)
            .child(bot_panel::render_user_vault_panel(
                shell,
                theme,
                "settings-vault",
                cx,
            ))
            .into_any_element(),
        SettingsTab::Theming => render_theming_tab(shell, theme, cx),
        SettingsTab::Voices => render_voices_tab(shell, theme, cx),
        SettingsTab::SharedVm => computer::render_computer(shell, theme, cx),
        SettingsTab::Imports => imports::render_imports(&shell.state, theme, cx),
    };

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
                .gap_4()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            div()
                                .text_size(px(22.0))
                                .line_height(px(28.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(t(lang, "settings.title")),
                        )
                        .child(tab_bar),
                )
                .child(tab_body),
        )
        .into_any_element()
}

fn rgba_to_u8(c: Rgba) -> (u8, u8, u8) {
    (
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn render_theming_tab(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let is_light = state.theme_mode == ThemeMode::Light;
    let is_dark = state.theme_mode == ThemeMode::Dark;
    let has_session_cookie = shell.secrets.eigna_session_cookie().is_some();
    let has_live_org_theme = state.org_brand_theme.is_some();
    let use_brand = state.use_org_brand_theme;
    let org_name = if state.company.trim().is_empty() {
        "Workspace".to_string()
    } else {
        state.company.clone()
    };

    let primary_rgb = parse_hex_rgb(&state.theming_draft.primary);
    let accent_rgb = parse_hex_rgb(&state.theming_draft.accent);
    let bg_rgb = parse_hex_rgb(&state.theming_draft.bg);
    let all_valid = primary_rgb.is_some() && accent_rgb.is_some() && bg_rgb.is_some();

    let live_palette = if all_valid {
        Some(BrandThemePalette {
            primary: state.theming_draft.primary.clone(),
            accent: state.theming_draft.accent.clone(),
            bg: state.theming_draft.bg.clone(),
        })
    } else {
        state.org_brand_theme.clone()
    };
    let preview_theme = EignaBotsTheme::for_mode_and_brand(
        state.theme_mode,
        if use_brand {
            live_palette.as_ref()
        } else {
            None
        },
    );

    let cta_ratio = wcag_contrast_ratio(
        rgba_to_u8(preview_theme.accent),
        rgba_to_u8(preview_theme.accent_ink),
    );
    let text_ratio = wcag_contrast_ratio(
        rgba_to_u8(preview_theme.canvas),
        rgba_to_u8(preview_theme.ink),
    );
    let wcag_pass = cta_ratio >= 4.5 && text_ratio >= 4.5;

    let swatch_tile = |label: &'static str, hex: &str, parsed: Option<(u8, u8, u8)>| {
        let fill = parsed
            .map(|(r, g, b)| rgba_from_u8(r, g, b))
            .unwrap_or(theme.surface_3);
        let ink = parsed
            .map(|rgb| {
                let (r, g, b) = best_contrast_ink(rgb);
                rgba_from_u8(r, g, b)
            })
            .unwrap_or(theme.muted);
        div()
            .flex_1()
            .min_w(px(140.0))
            .h(px(56.0))
            .px_3()
            .py_2()
            .rounded_lg()
            .bg(fill)
            .border_1()
            .border_color(theme.line_strong)
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child(label),
            )
            .child(
                div()
                    .font_family(crate::theme::ui_mono_font_family())
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink)
                    .child(hex.to_string()),
            )
    };

    let hex_input_col =
        |label: &'static str,
         hint: &'static str,
         parsed: Option<(u8, u8, u8)>,
         input: gpui::Entity<crate::text_input::TextInput>| {
            let swatch = parsed
                .map(|(r, g, b)| rgba_from_u8(r, g, b))
                .unwrap_or(theme.danger_bg);
            div()
                .flex_1()
                .min_w(px(180.0))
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
                                .child(label),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(if parsed.is_some() {
                                    theme.muted
                                } else {
                                    theme.danger_ink
                                })
                                .child(if parsed.is_some() {
                                    hint
                                } else {
                                    "Use #RRGGBB"
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(30.0))
                                .flex_shrink_0()
                                .rounded_md()
                                .bg(swatch)
                                .border_1()
                                .border_color(if parsed.is_some() {
                                    theme.line_strong
                                } else {
                                    theme.danger_ink
                                }),
                        )
                        .child(div().flex_1().min_w_0().child(input)),
                )
        };

    let (status_label, status_bg, status_ink) = if state.theming_loading {
        ("Syncing…", theme.info_bg, theme.info_ink)
    } else if has_live_org_theme {
        ("Live org theme", theme.ok_bg, theme.ok_ink)
    } else {
        ("Default Eigna theme", theme.sunk, theme.soft)
    };

    div()
        .flex()
        .flex_col()
        .gap_4()
        // Header + appearance controls card
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3p5()
                .p_5()
                .rounded_xl()
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.line)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child("Theming"),
                                )
                                .child(
                                    div()
                                        .px_2p5()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.line)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(org_name.clone()),
                                )
                                .child(
                                    div()
                                        .px_2p5()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(status_bg)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(status_ink)
                                        .child(status_label),
                                ),
                        )
                        .when(has_session_cookie, |el| {
                            el.child(
                                div()
                                    .id("theming-refresh-btn")
                                    .px_3()
                                    .py(px(5.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .hover(|s| s.bg(theme.surface_3))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.trigger_fetch_org_brand_theme(cx);
                                    }))
                                    .child(if state.theming_loading {
                                        "Syncing…"
                                    } else {
                                        "Refresh"
                                    }),
                            )
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .line_height(px(18.0))
                        .text_color(theme.soft)
                        .child("Match Eigna Bots to your organization's brand palette. Changes save directly to your workspace and stay in sync with app.eigna.ai."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_3()
                        .pt_2p5()
                        .border_t_1()
                        .border_color(theme.hairline_subtle)
                        // Light / Dark appearance toggle
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.soft)
                                        .child("Appearance"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .p(px(2.0))
                                        .rounded_full()
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.line)
                                        .child(
                                            div()
                                                .id("theming-mode-light")
                                                .px_3()
                                                .py(px(4.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(if is_light {
                                                    theme.accent
                                                } else {
                                                    theme.surface_2
                                                })
                                                .text_color(if is_light {
                                                    theme.accent_ink
                                                } else {
                                                    theme.soft
                                                })
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.set_theme_mode(ThemeMode::Light, cx);
                                                }))
                                                .child("Light"),
                                        )
                                        .child(
                                            div()
                                                .id("theming-mode-dark")
                                                .px_3()
                                                .py(px(4.0))
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(if is_dark {
                                                    theme.accent
                                                } else {
                                                    theme.surface_2
                                                })
                                                .text_color(if is_dark {
                                                    theme.accent_ink
                                                } else {
                                                    theme.soft
                                                })
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.set_theme_mode(ThemeMode::Dark, cx);
                                                }))
                                                .child("Dark"),
                                        ),
                                ),
                        )
                        // Apply company brand theme toggle
                        .child(
                            div()
                                .id("theming-toggle-brand")
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_3()
                                .py(px(5.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if use_brand {
                                    theme.info_bg
                                } else {
                                    theme.surface_2
                                })
                                .border_1()
                                .border_color(if use_brand {
                                    theme.info_ink
                                } else {
                                    theme.line
                                })
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.state.use_org_brand_theme =
                                        !this.state.use_org_brand_theme;
                                    this.sync_brand_theme_global(cx);
                                    this.persist_state();
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .size(px(8.0))
                                        .rounded_full()
                                        .bg(if use_brand {
                                            theme.info_ink
                                        } else {
                                            theme.muted
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if use_brand {
                                            theme.info_ink
                                        } else {
                                            theme.soft
                                        })
                                        .child(if use_brand {
                                            "Apply company brand theme · On"
                                        } else {
                                            "Apply company brand theme · Off"
                                        }),
                                ),
                        ),
                ),
        )
        // Brand palette editor + live preview card
        .child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .p_5()
                .rounded_xl()
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.line)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("Brand palette"),
                        )
                        .child(
                            div()
                                .px_2p5()
                                .py(px(2.5))
                                .rounded_full()
                                .bg(if wcag_pass {
                                    theme.ok_bg
                                } else {
                                    theme.warn_bg
                                })
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if wcag_pass {
                                    theme.ok_ink
                                } else {
                                    theme.warn_ink
                                })
                                .child(format!(
                                    "WCAG {} · CTA {:.1}:1 · Text {:.1}:1",
                                    if wcag_pass { "AA" } else { "Check" },
                                    cta_ratio,
                                    text_ratio
                                )),
                        ),
                )
                // 3-color live swatch preview strip
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2p5()
                        .child(swatch_tile(
                            "Primary",
                            &state.theming_draft.primary,
                            primary_rgb,
                        ))
                        .child(swatch_tile(
                            "Accent",
                            &state.theming_draft.accent,
                            accent_rgb,
                        ))
                        .child(swatch_tile(
                            "Background",
                            &state.theming_draft.bg,
                            bg_rgb,
                        )),
                )
                // Mini live UI preview card
                .child(
                    div()
                        .p_3p5()
                        .rounded_xl()
                        .bg(preview_theme.canvas)
                        .border_1()
                        .border_color(preview_theme.line_strong)
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .size(px(22.0))
                                                .rounded_full()
                                                .bg(preview_theme.accent)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    svg()
                                                        .path("icons/sparkles.svg")
                                                        .size(px(12.0))
                                                        .text_color(preview_theme.accent_ink),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(preview_theme.ink)
                                                .child(format!("{org_name} · Live preview")),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(1.5))
                                                .rounded_full()
                                                .bg(preview_theme.info_bg)
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(preview_theme.info_ink)
                                                .child("Active Bot"),
                                        ),
                                )
                                .child(
                                    div()
                                        .px_3()
                                        .py(px(4.5))
                                        .rounded_full()
                                        .bg(preview_theme.accent)
                                        .text_color(preview_theme.accent_ink)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Create Bot"),
                                ),
                        )
                        .child(
                            div()
                                .px_3()
                                .py_2()
                                .rounded_lg()
                                .bg(preview_theme.surface_1)
                                .border_1()
                                .border_color(preview_theme.line)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(preview_theme.soft)
                                        .child("Surfaces, borders, active chips, and primary actions adapt with automatic AA text contrast."),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_md()
                                        .bg(preview_theme.surface_2)
                                        .border_1()
                                        .border_color(preview_theme.line_strong)
                                        .font_family(crate::theme::ui_mono_font_family())
                                        .text_size(px(10.5))
                                        .text_color(preview_theme.ink)
                                        .child(if is_dark { "Dark" } else { "Light" }),
                                ),
                        ),
                )
                // 3 editable #RRGGBB hex inputs
                .child(
                    div()
                        .flex()
                        .items_start()
                        .flex_wrap()
                        .gap_3()
                        .child(hex_input_col(
                            "Primary",
                            "Brand surface tint",
                            primary_rgb,
                            shell.theming_primary_input.clone(),
                        ))
                        .child(hex_input_col(
                            "Accent",
                            "Actions & focus",
                            accent_rgb,
                            shell.theming_accent_input.clone(),
                        ))
                        .child(hex_input_col(
                            "Background",
                            "Light mode canvas",
                            bg_rgb,
                            shell.theming_bg_input.clone(),
                        )),
                )
                // Status / error banners
                .when_some(state.theming_error.clone(), |el, err| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .bg(theme.danger_bg)
                            .border_1()
                            .border_color(theme.danger_ink)
                            .text_xs()
                            .text_color(theme.danger_ink)
                            .child(err),
                    )
                })
                .when_some(state.theming_notice.clone(), |el, msg| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .bg(theme.ok_bg)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ok_ink)
                            .child(msg),
                    )
                })
                // Footer actions
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme.muted)
                                .child(if has_session_cookie {
                                    "Workspace admins can save or reset the organization theme."
                                } else {
                                    "Sign in to Eigna to save or sync organization theming."
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id("theming-reset-default")
                                        .px_3p5()
                                        .py(px(6.0))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .hover(|s| s.bg(theme.surface_3))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.trigger_reset_org_brand_theme(cx);
                                        }))
                                        .child("Reset to Eigna default"),
                                )
                                .child(
                                    div()
                                        .id("theming-save-btn")
                                        .px_4()
                                        .py(px(6.0))
                                        .rounded_full()
                                        .when(
                                            all_valid && !state.theming_saving,
                                            |b| b.cursor_pointer(),
                                        )
                                        .bg(if all_valid && !state.theming_saving {
                                            theme.accent
                                        } else {
                                            theme.surface_2
                                        })
                                        .text_color(if all_valid && !state.theming_saving {
                                            theme.accent_ink
                                        } else {
                                            theme.muted
                                        })
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            if all_valid && !this.state.theming_saving {
                                                this.trigger_save_org_brand_theme(cx);
                                            }
                                        }))
                                        .child(if state.theming_saving {
                                            "Saving…"
                                        } else {
                                            "Save theme"
                                        }),
                                ),
                        ),
                ),
        )
        .into_any_element()
}

fn render_voices_tab(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let voices = if state.available_voices.is_empty() {
        crate::bot_voice::builtin_bot_voices()
    } else {
        state.available_voices.clone()
    };
    let loading_voice = state.voice_loading_id.as_deref();
    let previewing = state.voice_previewing_id.as_deref();
    let sample_bytes_len = state.voice_clone_sample_bytes.as_ref().map(Vec::len);
    let can_clone = !state.voice_cloning
        && !state.voice_clone_recording
        && sample_bytes_len.is_some_and(|n| n >= crate::bot_voice::MIN_CLONE_AUDIO_BYTES);

    let voice_rows: Vec<AnyElement> = voices
        .iter()
        .map(|voice| {
            let vid = voice.id.clone();
            let playback_state =
                crate::bot_voice::voice_playback_state_for(&voice.id, loading_voice, previewing);
            let is_active = playback_state != crate::bot_voice::VoicePlaybackState::Idle;
            let is_cloned = voice.is_cloned();
            let (origin_bg, origin_ink, origin_label) = if is_cloned {
                (theme.info_bg, theme.info_ink, "Cloned")
            } else {
                (theme.sunk, theme.soft, "Built-in")
            };
            div()
                .p_3p5()
                .rounded_xl()
                .bg(theme.surface_2)
                .border_1()
                .border_color(if is_active {
                    theme.accent
                } else {
                    theme.hairline_subtle
                })
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .size(px(36.0))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(if is_cloned { theme.info_bg } else { theme.sunk })
                                .border_1()
                                .border_color(theme.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .path("icons/audio-lines.svg")
                                        .size(px(16.0))
                                        .text_color(if is_cloned {
                                            theme.info_ink
                                        } else {
                                            theme.ink
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .min_w_0()
                                .flex_1()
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
                                                .child(voice.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(1.5))
                                                .rounded_full()
                                                .bg(origin_bg)
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(origin_ink)
                                                .child(origin_label),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted)
                                                .child(voice.language.clone()),
                                        ),
                                )
                                .child(div().text_xs().text_color(theme.soft).child(
                                    if voice.description.is_empty() {
                                        "Studio Bot voice".to_string()
                                    } else {
                                        voice.description.clone()
                                    },
                                )),
                        ),
                )
                .child({
                    let (btn_bg, btn_border, btn_ink, icon_path, icon_color, btn_label) =
                        match playback_state {
                            crate::bot_voice::VoicePlaybackState::Loading => (
                                theme.info_bg,
                                theme.info_ink,
                                theme.info_ink,
                                "icons/refresh-cw.svg",
                                theme.info_ink,
                                "Loading…",
                            ),
                            crate::bot_voice::VoicePlaybackState::Playing => (
                                theme.accent,
                                theme.accent,
                                theme.accent_ink,
                                "icons/volume-x.svg",
                                theme.accent_ink,
                                "Stop",
                            ),
                            crate::bot_voice::VoicePlaybackState::Idle => (
                                theme.surface_1,
                                theme.line_strong,
                                theme.ink,
                                "icons/volume-2.svg",
                                theme.soft,
                                "Preview",
                            ),
                        };
                    div()
                        .id(SharedString::from(format!(
                            "settings-voice-preview-{}",
                            voice.id
                        )))
                        .flex_shrink_0()
                        .px_3()
                        .py(px(5.5))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(btn_bg)
                        .border_1()
                        .border_color(btn_border)
                        .hover(|s| match playback_state {
                            crate::bot_voice::VoicePlaybackState::Idle => s.bg(theme.surface_3),
                            _ => s.opacity(0.92),
                        })
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(btn_ink)
                        .on_click(
                            cx.listener(move |this, _ev, _window, cx| match playback_state {
                                crate::bot_voice::VoicePlaybackState::Idle => {
                                    this.trigger_preview_voice(vid.clone(), cx);
                                }
                                crate::bot_voice::VoicePlaybackState::Loading
                                | crate::bot_voice::VoicePlaybackState::Playing => {
                                    this.stop_bot_voice_playback(cx);
                                }
                            }),
                        )
                        .child(svg().path(icon_path).size(px(13.0)).text_color(icon_color))
                        .child(btn_label)
                })
                .into_any_element()
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .gap_4()
        // Available Voices Catalog
        .child(
            div()
                .p_5()
                .rounded_xl()
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.line)
                .flex()
                .flex_col()
                .gap_3p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child("Bot Voices"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.soft)
                                        .child("Built-in studio voices and private cloned voices available to every Bot in your workspace."),
                                ),
                        )
                        .child(
                            div()
                                .id("settings-voices-refresh")
                                .px_3()
                                .py(px(5.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line_strong)
                                .hover(|s| s.bg(theme.surface_3))
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.trigger_refresh_bot_voices(cx);
                                }))
                                .child(
                                    svg()
                                        .path("icons/refresh-cw.svg")
                                        .size(px(12.0))
                                        .text_color(theme.soft),
                                )
                                .child(if state.voices_loading {
                                    "Refreshing…"
                                } else {
                                    "Refresh"
                                }),
                        ),
                )
                .when_some(state.voices_error.as_ref(), |el, err| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .bg(theme.danger_bg)
                            .text_xs()
                            .text_color(theme.danger_ink)
                            .child(err.clone()),
                    )
                })
                .child(div().flex().flex_col().gap_2().children(voice_rows)),
        )
        // Clone Your Voice Studio Card
        .child(
            div()
                .p_5()
                .rounded_xl()
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.line)
                .flex()
                .flex_col()
                .gap_3p5()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("Clone your voice"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.soft)
                                .child("Record 8 seconds on your microphone or upload a clean .wav, .m4a, or .mp3 sample to assign to any Bot."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_start()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(210.0))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.soft)
                                        .child("Voice name"),
                                )
                                .child(shell.voice_clone_name_input.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(260.0))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.soft)
                                        .child("Reference transcript (optional)"),
                                )
                                .child(shell.voice_clone_ref_text_input.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_2p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .id("settings-voice-record-mic")
                                        .px_3p5()
                                        .py(px(6.5))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(if state.voice_clone_recording {
                                            theme.danger_bg
                                        } else {
                                            theme.surface_2
                                        })
                                        .border_1()
                                        .border_color(if state.voice_clone_recording {
                                            theme.danger_ink
                                        } else {
                                            theme.line_strong
                                        })
                                        .hover(|s| s.bg(theme.surface_3))
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if state.voice_clone_recording {
                                            theme.danger_ink
                                        } else {
                                            theme.ink
                                        })
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            if !this.state.voice_clone_recording {
                                                this.trigger_record_voice_sample(cx);
                                            }
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/mic.svg")
                                                .size(px(13.0))
                                                .text_color(if state.voice_clone_recording {
                                                    theme.danger_ink
                                                } else {
                                                    theme.soft
                                                }),
                                        )
                                        .child(if state.voice_clone_recording {
                                            "Recording (8s)…"
                                        } else {
                                            "Record mic (8s)"
                                        }),
                                )
                                .child(
                                    div()
                                        .id("settings-voice-upload-file")
                                        .px_3p5()
                                        .py(px(6.5))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.surface_2)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .hover(|s| s.bg(theme.surface_3))
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.trigger_pick_voice_sample_file(cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/paperclip.svg")
                                                .size(px(13.0))
                                                .text_color(theme.soft),
                                        )
                                        .child("Upload audio file"),
                                )
                                .when_some(
                                    state.voice_clone_sample_name.as_ref().zip(sample_bytes_len),
                                    |row, (fname, byte_len)| {
                                        let kb = (byte_len / 1024).max(1);
                                        row.child(
                                            div()
                                                .px_2p5()
                                                .py(px(3.5))
                                                .rounded_full()
                                                .bg(theme.ok_bg)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ok_ink)
                                                .child(format!("{fname} · {kb} KB ready")),
                                        )
                                    },
                                ),
                        )
                        .child(
                            div()
                                .id("settings-voice-clone-submit")
                                .px_4()
                                .py(px(7.0))
                                .rounded_full()
                                .when(can_clone, |b| b.cursor_pointer())
                                .bg(if can_clone {
                                    theme.accent
                                } else {
                                    theme.surface_2
                                })
                                .text_color(if can_clone {
                                    theme.accent_ink
                                } else {
                                    theme.muted
                                })
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    if can_clone {
                                        this.trigger_clone_owner_voice(cx);
                                    }
                                }))
                                .child(if state.voice_cloning {
                                    "Cloning…"
                                } else {
                                    "Clone voice"
                                }),
                        ),
                )
                .when_some(state.voice_clone_notice.as_ref(), |el, note| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .bg(theme.ok_bg)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ok_ink)
                            .child(note.clone()),
                    )
                }),
        )
        .into_any_element()
}
