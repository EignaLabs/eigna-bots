use crate::api::PluginItem;
use crate::cloud_vms::{render_qr_to_image, ChannelActionPayload, ChannelState};
use crate::plugin_icons::{plugin_fallback_monogram, plugin_icon_for, plugin_vector_icon_for};
use crate::plugin_runtime::{
    connected_plugins_count, plugin_connection_status, PluginConnectionStatus,
};
use crate::plugins::{
    builtin_plugin_auth_kind, builtin_plugin_spec, is_google_workspace_slug,
    oauth_provider_cta_label, oauth_provider_display, supports_broker_oauth,
    supports_multi_account, DirectoryPluginApp, PluginAuthKind, CUSTOM_MCP_PRESETS,
};
use crate::state::AppState;
use crate::storage::SecretStore;
use crate::theme::{ui_mono_font_family, EignaBotsTheme};
use crate::views::shell::EignaBotsShell;
use gpui::{
    div, img, prelude::*, px, rgb, svg, AnyElement, Context, FontWeight, MouseButton, ObjectFit,
    SharedString,
};

const FILTER_CHIPS: [(&str, &str); 9] = [
    ("All", ""),
    ("Channels", "channels"),
    ("Workspace", "workspace"),
    ("Communication", "communication"),
    ("Social", "social"),
    ("Creative", "creative"),
    ("Security", "security"),
    ("Developer", "developer"),
    ("Finance", "finance"),
];

pub fn supports_qr_channel_pairing(slug: &str) -> bool {
    matches!(
        slug.trim().to_ascii_lowercase().as_str(),
        "whatsapp" | "signal" | "telegram"
    )
}

pub fn enabled_plugins_count(plugins: &[PluginItem]) -> usize {
    plugins.iter().filter(|p| p.enabled).count()
}

pub fn toggle_plugin_by_id(plugins: &mut [PluginItem], plugin_id: &str) -> Option<String> {
    let plugin = plugins.iter_mut().find(|p| p.id == plugin_id)?;
    plugin.enabled = !plugin.enabled;
    let state_word = if plugin.enabled {
        "enabled"
    } else {
        "disabled"
    };
    Some(format!("{} plugin {}", plugin.name, state_word))
}

/// Formats the honest plugin count summary header.
pub fn format_plugin_directory_count(
    builtin_count: usize,
    custom_count: usize,
    connected_count: usize,
) -> String {
    let custom_part = if custom_count == 1 {
        "1 custom MCP".to_string()
    } else {
        format!("{custom_count} custom MCP")
    };
    format!("{builtin_count} built-in · {custom_part} · {connected_count} connected")
}

/// Filters directory plugins by case-insensitive substring match on name, description, or categories.
pub fn filter_directory_plugins<'a>(
    apps: &'a [DirectoryPluginApp],
    query: &str,
) -> Vec<&'a DirectoryPluginApp> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return apps.iter().collect();
    }
    if needle == "channels" {
        return apps
            .iter()
            .filter(|app| supports_qr_channel_pairing(&app.slug))
            .collect();
    }
    apps.iter()
        .filter(|app| {
            app.name.to_ascii_lowercase().contains(&needle)
                || app.description.to_ascii_lowercase().contains(&needle)
                || app
                    .categories
                    .iter()
                    .any(|cat| cat.to_ascii_lowercase().contains(&needle))
        })
        .collect()
}

/// Toggles enabled state of a directory plugin ONLY when real credentials are present in PQ Vault.
pub fn toggle_directory_plugin_by_slug(
    state: &mut AppState,
    secrets: &SecretStore,
    slug: &str,
) -> Option<String> {
    if !secrets.has_plugin_credentials(slug) {
        let msg = "Connect credentials first before enabling this plugin.".to_string();
        state.status_banner = Some(msg.clone());
        return Some(msg);
    }
    let app = state
        .plugin_directory
        .apps
        .iter_mut()
        .find(|a| a.slug == slug)?;
    app.enabled = !app.enabled;
    let state_word = if app.enabled { "enabled" } else { "paused" };
    let msg = format!("{} plugin {}", app.name, state_word);
    state.status_banner = Some(msg.clone());
    Some(msg)
}

fn render_plugin_brand_tile(slug: &str, name: &str, theme: &EignaBotsTheme) -> AnyElement {
    if let Some(icon) = plugin_icon_for(slug).or_else(|| plugin_icon_for(name)) {
        div()
            .size(px(32.0))
            .flex_shrink_0()
            .rounded(px(8.0))
            .overflow_hidden()
            .child(
                img(icon)
                    .size_full()
                    .rounded(px(8.0))
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element()
    } else if let Some(vec_icon) =
        plugin_vector_icon_for(slug).or_else(|| plugin_vector_icon_for(name))
    {
        div()
            .size(px(32.0))
            .flex_shrink_0()
            .rounded(px(8.0))
            .bg(rgb(vec_icon.bg_rgb))
            .border_1()
            .border_color(theme.hairline_subtle)
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(vec_icon.svg_path)
                    .size(px(17.0))
                    .text_color(rgb(vec_icon.fg_rgb)),
            )
            .into_any_element()
    } else {
        div()
            .size(px(32.0))
            .flex_shrink_0()
            .rounded(px(8.0))
            .bg(theme.sunk)
            .border_1()
            .border_color(theme.line_strong)
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.ink)
            .child(plugin_fallback_monogram(name))
            .into_any_element()
    }
}

pub fn render_plugins(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let secrets = &shell.secrets;
    let filtered =
        filter_directory_plugins(&state.plugin_directory.apps, &state.plugin_directory.query);
    let builtin_total = state.plugin_directory.apps.len();
    let custom_total = state.custom_mcp_plugins.len();
    let connected =
        connected_plugins_count(&state.plugin_directory, &state.custom_mcp_plugins, secrets);

    let filter_pills: Vec<_> = FILTER_CHIPS
        .iter()
        .enumerate()
        .map(|(idx, (label, query_val))| {
            let active = state.plugin_directory.query.eq_ignore_ascii_case(query_val);
            let next_q = (*query_val).to_string();
            div()
                .id(SharedString::from(format!("plugin-filter-{idx}")))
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
                    this.state.plugin_directory.query = next_q.clone();
                    cx.notify();
                }))
                .child(*label)
        })
        .collect();

    let cards: Vec<_> = filtered
        .into_iter()
        .map(|app| {
            let status = plugin_connection_status(app, secrets);
            let status_pill = status.pill_label();
            let (pill_bg, pill_ink) = match &status {
                PluginConnectionStatus::Connected { enabled: true, .. } => {
                    (theme.ok_bg, theme.ok_ink)
                }
                PluginConnectionStatus::Connected { enabled: false, .. } => {
                    (theme.sunk, theme.soft)
                }
                PluginConnectionStatus::NeedsReconnect { .. } => (theme.warn_bg, theme.warn_ink),
                PluginConnectionStatus::NotConnected => (theme.sunk, theme.muted),
            };
            let account_meta = match &status {
                PluginConnectionStatus::Connected {
                    account_label: Some(acc),
                    ..
                } => {
                    if app.slug == "gmail" {
                        Some(format!("{acc} · Drafts only (sending asks in Needs you)"))
                    } else if is_google_workspace_slug(&app.slug) {
                        Some(format!("{acc} · Writes gated in Needs you"))
                    } else if app.slug == "onepassword" {
                        Some(format!("{acc} · Metadata & op:// refs only"))
                    } else if app.slug == "figma" {
                        Some(format!("{acc} · Comments gated in Needs you"))
                    } else if app.slug == "blender" {
                        Some(format!("{acc} · Scripts gated in Needs you"))
                    } else {
                        Some(format!("Connected: {acc}"))
                    }
                }
                PluginConnectionStatus::NeedsReconnect {
                    account_label: Some(acc),
                } => Some(format!("{acc} · Reconnect to refresh")),
                _ => None,
            };

            let connected_accounts: Vec<(String, String)> = if supports_multi_account(&app.slug) {
                secrets
                    .plugin_accounts(&app.slug)
                    .into_iter()
                    .map(|(k, rec)| {
                        let lbl = rec.account_summary().unwrap_or_else(|| k.clone());
                        (k, lbl)
                    })
                    .collect()
            } else {
                Vec::new()
            };

            let testing_this = state
                .plugin_testing_slug
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case(&app.slug));
            let category_label = if app.slug.eq_ignore_ascii_case("edel-markets") {
                "Finance & Trading".into()
            } else {
                app.categories
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "plugin".into())
            };
            let is_multi_acc = supports_multi_account(&app.slug);

            let slug_connect = app.slug.clone();
            let slug_pair = app.slug.clone();
            let slug_add_account = app.slug.clone();
            let slug_test = app.slug.clone();
            let slug_toggle = app.slug.clone();
            let slug_disconnect = app.slug.clone();
            let has_qr_pairing = supports_qr_channel_pairing(&app.slug);
            let pair_cta_label = if app.slug.eq_ignore_ascii_case("telegram") {
                "Configure Pairing"
            } else {
                "Link via QR"
            };

            let actions_el: AnyElement = match &status {
                PluginConnectionStatus::NotConnected => div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_1p5()
                    .flex_shrink_0()
                    .when(has_qr_pairing, |row| {
                        let pair_ch = slug_pair.clone();
                        row.child(
                            div()
                                .id(SharedString::from(format!("plugin-qr-pair-{}", app.slug)))
                                .flex_shrink_0()
                                .px_3()
                                .py(px(5.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    let bot_id = this.default_channel_pairing_bot_id();
                                    this.open_channel_pairing_modal(bot_id, pair_ch.clone(), cx);
                                }))
                                .child(pair_cta_label),
                        )
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!("plugin-connect-{}", app.slug)))
                            .flex_shrink_0()
                            .px_3()
                            .py(px(5.0))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(if has_qr_pairing {
                                theme.sunk
                            } else {
                                theme.accent
                            })
                            .border_1()
                            .border_color(if has_qr_pairing {
                                theme.line_strong
                            } else {
                                theme.accent
                            })
                            .text_color(if has_qr_pairing {
                                theme.ink
                            } else {
                                theme.accent_ink
                            })
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.open_plugin_connect_modal(slug_connect.clone(), cx);
                            }))
                            .child(if supports_broker_oauth(&app.slug) {
                                "1-Click Connect"
                            } else if has_qr_pairing {
                                "API Token"
                            } else {
                                "Connect"
                            }),
                    )
                    .into_any_element(),
                PluginConnectionStatus::NeedsReconnect { .. } => div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .flex_shrink_0()
                    .child(
                        div()
                            .id(SharedString::from(format!("plugin-reconnect-{}", app.slug)))
                            .px_2p5()
                            .py(px(4.5))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.accent)
                            .text_color(theme.accent_ink)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.open_plugin_connect_modal(slug_connect.clone(), cx);
                            }))
                            .child("Reconnect"),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "plugin-disconnect-{}",
                                app.slug
                            )))
                            .px_2p5()
                            .py(px(4.5))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.danger_bg)
                            .text_color(theme.danger_ink)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.disconnect_builtin_plugin(slug_disconnect.clone(), cx);
                            }))
                            .child("Disconnect"),
                    )
                    .into_any_element(),
                PluginConnectionStatus::Connected { enabled, .. } => {
                    let is_enabled = *enabled;
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_1()
                        .flex_shrink_0()
                        .when(has_qr_pairing, |row| {
                            let pair_ch = slug_pair.clone();
                            row.child(
                                div()
                                    .id(SharedString::from(format!(
                                        "plugin-qr-manage-{}",
                                        app.slug
                                    )))
                                    .px_2()
                                    .py(px(4.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.sunk)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        let bot_id = this.default_channel_pairing_bot_id();
                                        this.open_channel_pairing_modal(
                                            bot_id,
                                            pair_ch.clone(),
                                            cx,
                                        );
                                    }))
                                    .child(pair_cta_label),
                            )
                        })
                        .when(is_multi_acc, |row| {
                            row.child(
                                div()
                                    .id(SharedString::from(format!(
                                        "plugin-add-account-{}",
                                        app.slug
                                    )))
                                    .px_2()
                                    .py(px(4.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.sunk)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.open_plugin_connect_modal(
                                            slug_add_account.clone(),
                                            cx,
                                        );
                                    }))
                                    .child("+ Account"),
                            )
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!("plugin-test-{}", app.slug)))
                                .px_2()
                                .py(px(4.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line_strong)
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.trigger_test_builtin_plugin(slug_test.clone(), cx);
                                }))
                                .child(if testing_this { "Testing…" } else { "Test" }),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("plugin-toggle-{}", app.slug)))
                                .px_2()
                                .py(px(4.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if is_enabled { theme.ok_bg } else { theme.sunk })
                                .border_1()
                                .border_color(if is_enabled {
                                    theme.ok_ink
                                } else {
                                    theme.line_strong
                                })
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if is_enabled { theme.ok_ink } else { theme.soft })
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.toggle_connected_builtin_plugin(slug_toggle.clone(), cx);
                                }))
                                .child(if is_enabled { "Disable" } else { "Enable" }),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!(
                                    "plugin-disconnect-{}",
                                    app.slug
                                )))
                                .px_2()
                                .py(px(4.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.danger_bg)
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.danger_ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.disconnect_builtin_plugin(slug_disconnect.clone(), cx);
                                }))
                                .child("Disconnect"),
                        )
                        .into_any_element()
                }
            };

            let account_chips: Vec<AnyElement> = connected_accounts
                .into_iter()
                .enumerate()
                .map(|(acc_idx, (vault_key, label))| {
                    let slug_rm = app.slug.clone();
                    div()
                        .id(SharedString::from(format!(
                            "plugin-acc-rm-{}-{acc_idx}",
                            app.slug
                        )))
                        .px_2()
                        .py(px(1.5))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.canvas)
                        .border_1()
                        .border_color(theme.line)
                        .text_size(px(10.0))
                        .text_color(theme.soft)
                        .hover(|s| {
                            s.border_color(theme.danger_ink)
                                .text_color(theme.danger_ink)
                        })
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.disconnect_plugin_account(slug_rm.clone(), vault_key.clone(), cx);
                        }))
                        .child(format!("{label} ×"))
                        .into_any_element()
                })
                .collect();

            div()
                .w(px(364.0))
                .max_w_full()
                .flex_grow()
                .flex()
                .flex_col()
                .justify_between()
                .gap_1()
                .px_2p5()
                .py_2()
                .rounded_xl()
                .bg(theme.surface)
                .border_1()
                .border_color(if status.is_active() {
                    theme.line_strong
                } else {
                    theme.line
                })
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_2p5()
                        .min_w_0()
                        .child(render_plugin_brand_tile(&app.slug, &app.name, theme))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .flex_wrap()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(app.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py(px(1.0))
                                                .rounded_full()
                                                .text_size(px(10.0))
                                                .bg(theme.sunk)
                                                .text_color(theme.soft)
                                                .child(category_label),
                                        )
                                        .child(
                                            div()
                                                .px_1p5()
                                                .py(px(1.0))
                                                .rounded_full()
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .bg(pill_bg)
                                                .text_color(pill_ink)
                                                .child(status_pill),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .line_height(px(14.5))
                                        .text_color(theme.soft)
                                        .child(app.description.clone()),
                                )
                                .when_some(account_meta, |el, meta| {
                                    el.child(
                                        div()
                                            .text_size(px(10.5))
                                            .line_height(px(14.5))
                                            .text_color(theme.muted)
                                            .child(meta),
                                    )
                                })
                                .when(!account_chips.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .flex_wrap()
                                            .gap_1()
                                            .pt(px(2.0))
                                            .children(account_chips),
                                    )
                                }),
                        ),
                )
                .child(div().flex().items_center().justify_end().child(actions_el))
        })
        .collect();

    let custom_mcp_cards: Vec<_> = state
        .custom_mcp_plugins
        .iter()
        .map(|mcp| {
            let tool_count = mcp.discovered_tools.len();
            let noun = if tool_count == 1 { "tool" } else { "tools" };
            let pill = format!("Custom MCP · {tool_count} {noun}");
            let tools_preview: String = mcp
                .discovered_tools
                .iter()
                .take(4)
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let slug_test = mcp.slug.clone();
            let slug_toggle = mcp.slug.clone();
            let slug_remove = mcp.slug.clone();
            let is_enabled = mcp.enabled;
            let testing_this = state
                .plugin_testing_slug
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case(&mcp.slug));

            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .p_3p5()
                .rounded_xl()
                .bg(theme.surface)
                .border_1()
                .border_color(if is_enabled {
                    theme.line_strong
                } else {
                    theme.line
                })
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_3()
                        .flex_1()
                        .min_w_0()
                        .child(render_plugin_brand_tile(&mcp.slug, &mcp.name, theme))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(mcp.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(1.5))
                                                .rounded_full()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .bg(if is_enabled {
                                                    theme.ok_bg
                                                } else {
                                                    theme.sunk
                                                })
                                                .text_color(if is_enabled {
                                                    theme.ok_ink
                                                } else {
                                                    theme.soft
                                                })
                                                .child(pill),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.soft)
                                        .child(mcp.endpoint_url.clone()),
                                )
                                .when(!tools_preview.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(theme.muted)
                                            .child(format!("Tools: {tools_preview}")),
                                    )
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .flex_shrink_0()
                        .child(
                            div()
                                .id(SharedString::from(format!("mcp-test-{}", mcp.slug)))
                                .px_2p5()
                                .py(px(5.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line_strong)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.trigger_test_custom_mcp(slug_test.clone(), cx);
                                }))
                                .child(if testing_this { "Testing…" } else { "Test" }),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("mcp-toggle-{}", mcp.slug)))
                                .px_2p5()
                                .py(px(5.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if is_enabled { theme.ok_bg } else { theme.sunk })
                                .border_1()
                                .border_color(if is_enabled {
                                    theme.ok_ink
                                } else {
                                    theme.line_strong
                                })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if is_enabled { theme.ok_ink } else { theme.soft })
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.toggle_custom_mcp_plugin(slug_toggle.clone(), cx);
                                }))
                                .child(if is_enabled { "Disable" } else { "Enable" }),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("mcp-remove-{}", mcp.slug)))
                                .px_2p5()
                                .py(px(5.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.danger_bg)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.danger_ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.remove_custom_mcp_plugin(slug_remove.clone(), cx);
                                }))
                                .child("Remove"),
                        ),
                )
        })
        .collect();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_4()
        // Header + `+ Add MCP Plugin` CTA
        .child(
            div()
                .flex()
                .items_center()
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
                                .child("Plugins"),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(theme.soft)
                                .child(format_plugin_directory_count(
                                    builtin_total,
                                    custom_total,
                                    connected,
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("plugins-open-channel-pairing-btn")
                                .px_3()
                                .py(px(7.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.surface_2)
                                .border_1()
                                .border_color(theme.line_strong)
                                .hover(|s| s.bg(theme.surface_3).border_color(theme.accent))
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    let bot_id = this.default_channel_pairing_bot_id();
                                    this.open_channel_pairing_modal(
                                        bot_id,
                                        "whatsapp".into(),
                                        cx,
                                    );
                                }))
                                .child(
                                    svg()
                                        .path("icons/message-square.svg")
                                        .size(px(12.5))
                                        .text_color(theme.ok_ink),
                                )
                                .child("Channels (QR)"),
                        )
                        .child(
                            div()
                                .id("plugins-add-mcp-btn")
                                .px_3p5()
                                .py(px(7.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.open_add_mcp_modal(cx);
                                }))
                                .child("+ Add MCP Plugin"),
                        ),
                ),
        )
        // Category filter bar
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_1p5()
                .children(filter_pills),
        )
        // First-class Streamable HTTP MCP quick-fill presets bar
        .child(
            div()
                .px_3()
                .py_2()
                .rounded_xl()
                .bg(theme.surface)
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
                                .child("Streamable HTTP MCP Quick Presets"),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.muted)
                                .child("1-click fill · supports op:// secrets · Needs you gate"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_1()
                        .children(CUSTOM_MCP_PRESETS.iter().map(|preset| {
                            let preset_id = preset.id.to_string();
                            div()
                                .id(SharedString::from(format!("mcp-preset-pill-{}", preset.id)))
                                .px_2()
                                .py(px(3.5))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line_strong)
                                .hover(|s| s.bg(theme.surface_3).border_color(theme.accent))
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.open_add_mcp_modal_with_preset(preset_id.clone(), cx);
                                }))
                                .child(format!("+ {}", preset.label))
                        })),
                ),
        )
        // Built-in real plugins responsive 2-column grid
        .child(if cards.is_empty() {
            div()
                .p_5()
                .rounded_xl()
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.line)
                .text_size(px(13.0))
                .text_color(theme.soft)
                .child("No matching plugins.")
                .into_any_element()
        } else {
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .gap_2()
                .children(cards)
                .into_any_element()
        })
        // Custom MCP Plugins section
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .pt_1()
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child("Custom MCP Plugins"),
                )
                .child(if custom_mcp_cards.is_empty() {
                    div()
                        .p_3p5()
                        .rounded_xl()
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line)
                        .text_size(px(12.5))
                        .text_color(theme.soft)
                        .child("Add any Streamable HTTP MCP server to discover its tools and expose them to your Bots.")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(custom_mcp_cards)
                        .into_any_element()
                }),
        )
        .into_any_element()
}

/// Renders the 1-click browser OAuth connect modal for Gmail, GitHub,
/// Slack, Linear, and Stripe, with a discreet collapsed `Advanced: connect manually` toggle for
/// power users or self-hosted deployments. All credentials are sealed strictly in PQ Vault (`0600`).
pub fn render_plugin_connect_modal(
    shell: &EignaBotsShell,
    slug: &str,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let spec = builtin_plugin_spec(slug);
    let display_name = spec.map(|s| s.name).unwrap_or(slug);
    let provider_display = oauth_provider_display(slug);
    let cta_label = oauth_provider_cta_label(slug);
    let hint = spec
        .map(|s| s.token_hint)
        .unwrap_or("Credentials are sealed locally in your post-quantum vault.");
    let auth_kind = builtin_plugin_auth_kind(slug);
    let has_broker_oauth = supports_broker_oauth(slug);
    let is_multi_account = supports_multi_account(slug);
    let is_google_ws = is_google_workspace_slug(slug);
    let busy = shell.state.plugin_connect_busy;
    let advanced_open = shell.state.plugin_connect_advanced_open || !has_broker_oauth;
    let status_text = shell.state.plugin_connect_status.clone();
    let err_text = shell.state.plugin_connect_error.clone();
    let slug_oauth = slug.to_string();
    let slug_manual = slug.to_string();

    div()
        .id("plugin-connect-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .bg(gpui::rgba(0x0b0c0eaa))
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _ev, _window, cx| {
                this.close_plugin_connect_modal(cx);
            }),
        )
        .child(
            div()
                .id("plugin-connect-card")
                .w(px(448.0))
                .max_w_full()
                .p_5()
                .rounded(px(18.0))
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.line_strong)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap_4()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // Header
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(render_plugin_brand_tile(slug, display_name, theme))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(16.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(format!("Connect {display_name}")),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(theme.soft)
                                                .child(if has_broker_oauth {
                                                    "Browser sign-in · Sealed in PQ Vault"
                                                } else {
                                                    "API key or op:// reference · Sealed in PQ Vault"
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("plugin-connect-close")
                                .px_2p5()
                                .py_1()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.sunk)
                                .text_xs()
                                .text_color(theme.soft)
                                .hover(|s| s.bg(theme.surface_3).text_color(theme.ink))
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.close_plugin_connect_modal(cx);
                                }))
                                .child("Close"),
                        ),
                )
                // Safe-scopes / Needs-you reassurance pill
                .when(is_google_ws, |el| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(px(10.0))
                            .bg(theme.ok_bg)
                            .border_1()
                            .border_color(theme.line)
                            .text_size(px(12.0))
                            .line_height(px(16.5))
                            .text_color(theme.ok_ink)
                            .child("Safe scopes: inbox reads and drafts run directly; sending email, creating calendar events, and editing sheets always ask in Needs you."),
                    )
                })
                .when(!has_broker_oauth, |el| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(px(10.0))
                            .bg(theme.ok_bg)
                            .border_1()
                            .border_color(theme.line)
                            .text_size(px(12.0))
                            .line_height(px(16.5))
                            .text_color(theme.ok_ink)
                            .child(if slug.eq_ignore_ascii_case("onepassword") {
                                "Metadata-only access: Bots see vault names, item titles, field labels, and op:// URIs only. Raw secret values are never exposed."
                            } else if slug.eq_ignore_ascii_case("figma") {
                                "Design inspection guard: reading files, components, tokens, exports, and comments runs directly; posting Figma comments always asks in Needs you."
                            } else if slug.eq_ignore_ascii_case("blender") {
                                "3D studio safety guard: inspecting scenes, objects, materials, and viewport previews runs directly; running Blender Python (bpy) scripts always asks in Needs you."
                            } else {
                                "Human approval guard: outbound sends, social posts, and video jobs always ask in Needs you. Supports 1Password op://vault/item/field references."
                            }),
                    )
                })
                // Optional multi-account label input for Google Workspace / Gmail
                .when(is_multi_account, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .child("Account label (optional, e.g. personal, work, studio)"),
                            )
                            .child(shell.plugin_account_label_input.clone()),
                    )
                })
                // Primary 1-Click Browser OAuth CTA (only for broker OAuth providers)
                .when(has_broker_oauth, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2p5()
                            .child(
                                div()
                                    .id("plugin-connect-oauth-btn")
                                    .w_full()
                                    .py(px(11.0))
                                    .px_4()
                                    .rounded(px(12.0))
                                    .cursor_pointer()
                                    .bg(theme.accent)
                                    .text_color(theme.accent_ink)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap_2()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if !this.state.plugin_connect_busy {
                                            this.start_plugin_one_click_oauth(
                                                slug_oauth.clone(),
                                                cx,
                                            );
                                        }
                                    }))
                                    .child(if busy {
                                        format!(
                                            "Waiting for {provider_display} sign-in in your browser…"
                                        )
                                    } else {
                                        cta_label
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(16.0))
                                    .text_color(theme.muted)
                                    .text_center()
                                    .child("Opens your browser to sign in securely. Credentials are sealed in your PQ Vault."),
                            )
                            .when(busy, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .justify_center()
                                        .child(
                                            div()
                                                .id("plugin-connect-cancel-wait")
                                                .px_3p5()
                                                .py_1p5()
                                                .rounded_full()
                                                .cursor_pointer()
                                                .bg(theme.sunk)
                                                .border_1()
                                                .border_color(theme.line)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.soft)
                                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                                    this.cancel_plugin_connect_attempt(cx);
                                                }))
                                                .child("Cancel"),
                                        ),
                                )
                            }),
                    )
                })
                .when_some(status_text, |el, msg| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(px(10.0))
                            .bg(theme.info_bg)
                            .text_xs()
                            .text_color(theme.info_ink)
                            .child(msg),
                    )
                })
                .when_some(err_text, |el, msg| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(px(10.0))
                            .bg(theme.danger_bg)
                            .text_xs()
                            .line_height(px(16.0))
                            .text_color(theme.danger_ink)
                            .child(msg),
                    )
                })
                // Discreet collapsed `Advanced: connect manually` toggle
                .child(
                    div()
                        .pt_2()
                        .border_t_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .when(has_broker_oauth, |row| {
                            row.child(
                                div()
                                    .id("plugin-connect-advanced-toggle")
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .py_1()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.muted)
                                    .hover(|s| s.text_color(theme.ink))
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.state.plugin_connect_advanced_open =
                                            !this.state.plugin_connect_advanced_open;
                                        cx.notify();
                                    }))
                                    .child(if advanced_open {
                                        "Advanced: connect manually ▴"
                                    } else {
                                        "Advanced: connect manually ▾"
                                    }),
                            )
                        })
                        .when(advanced_open, |el| {
                            el.child(
                                div()
                                    .p_3()
                                    .rounded(px(12.0))
                                    .bg(theme.surface_2)
                                    .border_1()
                                    .border_color(theme.line)
                                    .flex()
                                    .flex_col()
                                    .gap_2p5()
                                    .when(auth_kind == PluginAuthKind::OAuth2Pkce, |box_el| {
                                        box_el
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.ink)
                                                            .child("Custom Google OAuth Client ID"),
                                                    )
                                                    .child(
                                                        shell.plugin_oauth_client_id_input.clone(),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme.ink)
                                                            .child("Client Secret (optional)"),
                                                    )
                                                    .child(
                                                        shell
                                                            .plugin_oauth_client_secret_input
                                                            .clone(),
                                                    ),
                                            )
                                    })
                                    .when(auth_kind == PluginAuthKind::ApiToken, |box_el| {
                                        let is_edel_markets =
                                            slug.eq_ignore_ascii_case("edel-markets");
                                        let is_figma = slug.eq_ignore_ascii_case("figma");
                                        let is_blender = slug.eq_ignore_ascii_case("blender");
                                        box_el.child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink)
                                                        .child(if is_edel_markets {
                                                            "Edel Markets Bearer Key or Endpoint|Key".into()
                                                        } else if is_figma {
                                                            "Figma Token, op:// Reference, or MCP Mode".into()
                                                        } else if is_blender {
                                                            "Blender Socket Address or MCP URL".into()
                                                        } else {
                                                            format!("{display_name} API Token")
                                                        }),
                                                )
                                                .when(is_edel_markets, |col| {
                                                    col.child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .flex_wrap()
                                                            .gap_1()
                                                            .child(
                                                                div()
                                                                    .id("edel-markets-preset-mainnet")
                                                                    .px_2()
                                                                    .py(px(3.0))
                                                                    .rounded_full()
                                                                    .cursor_pointer()
                                                                    .bg(theme.sunk)
                                                                    .border_1()
                                                                    .border_color(theme.line_strong)
                                                                    .hover(|s| {
                                                                        s.bg(theme.surface_3)
                                                                            .border_color(
                                                                                theme.accent,
                                                                            )
                                                                    })
                                                                    .text_size(px(10.5))
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(theme.ink)
                                                                    .on_click(cx.listener(
                                                                        |this, _ev, _window, cx| {
                                                                            this.plugin_api_token_input
                                                                                .update(cx, |i, cx| {
                                                                                    i.set_text(
                                                                                        "https://mcp.edel-api.xyz/mcp|",
                                                                                        cx,
                                                                                    );
                                                                                });
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .child("MainNet (mcp.edel-api.xyz)"),
                                                            ),
                                                    )
                                                })
                                                .when(is_figma, |col| {
                                                    col.child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .flex_wrap()
                                                            .gap_1()
                                                            .child(
                                                                div()
                                                                    .id("figma-preset-desktop-mcp")
                                                                    .px_2()
                                                                    .py(px(3.0))
                                                                    .rounded_full()
                                                                    .cursor_pointer()
                                                                    .bg(theme.sunk)
                                                                    .border_1()
                                                                    .border_color(theme.line_strong)
                                                                    .hover(|s| {
                                                                        s.bg(theme.surface_3)
                                                                            .border_color(
                                                                                theme.accent,
                                                                            )
                                                                    })
                                                                    .text_size(px(10.5))
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(theme.ink)
                                                                    .on_click(cx.listener(
                                                                        |this, _ev, _window, cx| {
                                                                            this.plugin_api_token_input
                                                                                .update(cx, |i, cx| {
                                                                                    i.set_text(
                                                                                        "desktop",
                                                                                        cx,
                                                                                    );
                                                                                });
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .child("Figma Desktop MCP (127.0.0.1:3845)"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id("figma-preset-remote-mcp")
                                                                    .px_2()
                                                                    .py(px(3.0))
                                                                    .rounded_full()
                                                                    .cursor_pointer()
                                                                    .bg(theme.sunk)
                                                                    .border_1()
                                                                    .border_color(theme.line_strong)
                                                                    .hover(|s| {
                                                                        s.bg(theme.surface_3)
                                                                            .border_color(
                                                                                theme.accent,
                                                                            )
                                                                    })
                                                                    .text_size(px(10.5))
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(theme.ink)
                                                                    .on_click(cx.listener(
                                                                        |this, _ev, _window, cx| {
                                                                            this.plugin_api_token_input
                                                                                .update(cx, |i, cx| {
                                                                                    i.set_text(
                                                                                        "https://mcp.figma.com/mcp|",
                                                                                        cx,
                                                                                    );
                                                                                });
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .child("Figma Remote MCP"),
                                                            ),
                                                    )
                                                })
                                                .when(is_blender, |col| {
                                                    col.child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .flex_wrap()
                                                            .gap_1()
                                                            .child(
                                                                div()
                                                                    .id("blender-preset-local-socket")
                                                                    .px_2()
                                                                    .py(px(3.0))
                                                                    .rounded_full()
                                                                    .cursor_pointer()
                                                                    .bg(theme.sunk)
                                                                    .border_1()
                                                                    .border_color(theme.line_strong)
                                                                    .hover(|s| {
                                                                        s.bg(theme.surface_3)
                                                                            .border_color(
                                                                                theme.accent,
                                                                            )
                                                                    })
                                                                    .text_size(px(10.5))
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(theme.ink)
                                                                    .on_click(cx.listener(
                                                                        |this, _ev, _window, cx| {
                                                                            this.plugin_api_token_input
                                                                                .update(cx, |i, cx| {
                                                                                    i.set_text(
                                                                                        "local",
                                                                                        cx,
                                                                                    );
                                                                                });
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .child("Local Addon (127.0.0.1:9876)"),
                                                            ),
                                                    )
                                                })
                                                .child(shell.plugin_api_token_input.clone()),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .line_height(px(15.5))
                                            .text_color(theme.muted)
                                            .child(hint),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .justify_end()
                                            .child(
                                                div()
                                                    .id("plugin-connect-manual-submit")
                                                    .px_3p5()
                                                    .py_1p5()
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.sunk)
                                                    .border_1()
                                                    .border_color(theme.line_strong)
                                                    .hover(|s| s.bg(theme.surface_3))
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.ink)
                                                    .on_click(cx.listener(
                                                        move |this, _ev, _window, cx| {
                                                            if !this.state.plugin_connect_busy {
                                                                this.submit_plugin_connect_modal(
                                                                    slug_manual.clone(),
                                                                    cx,
                                                                );
                                                            }
                                                        },
                                                    ))
                                                    .child(if busy {
                                                        "Connecting…"
                                                    } else if auth_kind
                                                        == PluginAuthKind::OAuth2Pkce
                                                    {
                                                        "Connect with custom OAuth"
                                                    } else {
                                                        "Connect with API token"
                                                    }),
                                            ),
                                    ),
                            )
                        }),
                ),
        )
        .into_any_element()
}

/// Renders the modal for adding a real Streamable-HTTP Custom MCP Plugin (`tools/list` discovery).
pub fn render_add_mcp_modal(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let busy = shell.state.add_mcp_busy;
    let err_text = shell.state.add_mcp_error.clone();

    div()
        .id("add-mcp-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .bg(gpui::rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _ev, _window, cx| {
                this.close_add_mcp_modal(cx);
            }),
        )
        .child(
            div()
                .id("add-mcp-card")
                .w(px(450.0))
                .max_w_full()
                .p_5()
                .rounded(px(18.0))
                .bg(theme.surface)
                .border_1()
                .border_color(theme.line_strong)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap_3p5()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(16.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child("Add MCP Plugin"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme.soft)
                                        .child("Discovers tools via Streamable HTTP JSON-RPC 2.0"),
                                ),
                        )
                        .child(
                            div()
                                .id("add-mcp-close")
                                .px_2p5()
                                .py_1()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.sunk)
                                .text_xs()
                                .text_color(theme.soft)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.close_add_mcp_modal(cx);
                                }))
                                .child("Close"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .child("Quick presets"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1()
                                .children(CUSTOM_MCP_PRESETS.iter().map(|preset| {
                                    let active = shell
                                        .state
                                        .add_mcp_selected_preset_id
                                        .as_deref()
                                        .is_some_and(|id| id.eq_ignore_ascii_case(preset.id));
                                    let pid = preset.id.to_string();
                                    div()
                                        .id(SharedString::from(format!(
                                            "add-mcp-preset-{}",
                                            preset.id
                                        )))
                                        .px_2p5()
                                        .py(px(3.5))
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(if active { theme.accent } else { theme.sunk })
                                        .border_1()
                                        .border_color(if active { theme.accent } else { theme.line })
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if active {
                                            theme.accent_ink
                                        } else {
                                            theme.soft
                                        })
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.apply_custom_mcp_preset(pid.clone(), cx);
                                        }))
                                        .child(preset.label)
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child("Plugin name"),
                        )
                        .child(shell.custom_mcp_name_input.clone()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child("MCP endpoint URL"),
                        )
                        .child(shell.custom_mcp_url_input.clone()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child("Bearer token or op://vault/item/field (optional, sealed in PQ Vault)"),
                        )
                        .child(shell.custom_mcp_token_input.clone()),
                )
                .when_some(err_text, |el, msg| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded(px(10.0))
                            .bg(theme.danger_bg)
                            .text_xs()
                            .text_color(theme.danger_ink)
                            .child(msg),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .pt_1()
                        .child(
                            div()
                                .id("add-mcp-cancel")
                                .px_3p5()
                                .py_2()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.close_add_mcp_modal(cx);
                                }))
                                .child("Cancel"),
                        )
                        .child(
                            div()
                                .id("add-mcp-submit")
                                .px_4()
                                .py_2()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    if !this.state.add_mcp_busy {
                                        this.submit_add_mcp_modal(cx);
                                    }
                                }))
                                .child(if busy { "Discovering…" } else { "Test & Add" }),
                        ),
                ),
        )
        .into_any_element()
}

/// Renders the OpenClaw-style Native QR Channel Pairing modal for WhatsApp (Linked Device QR),
/// Signal (Linked Device QR), and Telegram (Bot Pairing), including DM Policy selector, pending
/// 6-character sender pairing requests (Approve/Dismiss), approved allowlist chips, and mandatory
/// `Needs you` outbound approval guard.
pub fn render_channel_pairing_modal(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    bot_id: &str,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let selected = shell.state.channel_pairing_selected_channel.clone();
    let bot_name = shell
        .state
        .coworker_by_id(bot_id)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "Cloud Bot".to_string());
    let channels = shell
        .state
        .channel_pairing_states
        .get(bot_id)
        .cloned()
        .unwrap_or_default();
    let current = channels
        .iter()
        .find(|c| c.channel.eq_ignore_ascii_case(&selected))
        .cloned()
        .unwrap_or_else(|| ChannelState {
            channel: selected.clone(),
            status: "disconnected".into(),
            qr: None,
            qr_version: 0,
            linked_identity: None,
            dm_policy: "pairing".into(),
            allow_from: Vec::new(),
            pairing_requests: Vec::new(),
            last_error: None,
            updated_at: String::new(),
        });

    let loading = shell.state.channel_pairing_loading;
    let busy = shell.state.channel_pairing_busy;
    let modal_err = shell
        .state
        .channel_pairing_error
        .clone()
        .or_else(|| current.last_error.clone());

    let (status_label, status_bg, status_ink) = match current.status.as_str() {
        "connected" => (
            match current.linked_identity.as_deref() {
                Some(id) if !id.trim().is_empty() => format!("Linked · {id}"),
                _ => "Linked".to_string(),
            },
            theme.ok_bg,
            theme.ok_ink,
        ),
        "awaiting_scan" => (
            if current.qr_version > 0 {
                format!("Awaiting scan · QR v{}", current.qr_version)
            } else {
                "Awaiting scan".to_string()
            },
            theme.warn_bg,
            theme.warn_ink,
        ),
        "error" => ("Error".to_string(), theme.danger_bg, theme.danger_ink),
        _ => ("Disconnected".to_string(), theme.sunk, theme.muted),
    };

    let channel_tabs: [(&str, &str, &str, &str); 3] = [
        (
            "whatsapp",
            "WhatsApp",
            "Linked Device QR",
            "icons/plugin-whatsapp.svg",
        ),
        (
            "signal",
            "Signal",
            "Linked Device QR",
            "icons/plugin-signal.svg",
        ),
        (
            "telegram",
            "Telegram",
            "Bot Pairing",
            "icons/plugin-telegram.svg",
        ),
    ];

    let tab_pills: Vec<AnyElement> = channel_tabs
        .iter()
        .map(|(slug, title, subtitle, icon_path)| {
            let active = selected.eq_ignore_ascii_case(slug);
            let ch_status = channels
                .iter()
                .find(|c| c.channel.eq_ignore_ascii_case(slug))
                .map(|c| c.status.as_str())
                .unwrap_or("disconnected");
            let dot_color = match ch_status {
                "connected" => theme.ok_ink,
                "awaiting_scan" => theme.warn_ink,
                "error" => theme.danger_ink,
                _ => theme.muted,
            };
            let slug_owned = (*slug).to_string();
            div()
                .id(SharedString::from(format!("channel-pair-tab-{slug}")))
                .flex_1()
                .min_w(px(150.0))
                .px_3()
                .py_2()
                .rounded(px(12.0))
                .cursor_pointer()
                .bg(if active { theme.surface_1 } else { theme.sunk })
                .border_1()
                .border_color(if active { theme.accent } else { theme.line })
                .hover(|s| s.border_color(theme.line_strong))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.select_channel_pairing_tab(slug_owned.clone(), cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(svg().path(*icon_path).size(px(16.0)).text_color(if active {
                            theme.ink
                        } else {
                            theme.soft
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(*title),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(theme.muted)
                                        .child(*subtitle),
                                ),
                        ),
                )
                .child(div().size(px(7.0)).rounded_full().bg(dot_color))
                .into_any_element()
        })
        .collect();

    let qr_img = current
        .qr
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|qr_raw| {
            shell
                .channel_qr_cache
                .get(qr_raw)
                .cloned()
                .or_else(|| render_qr_to_image(qr_raw, 8).ok())
        });

    let is_qr_channel = selected == "whatsapp" || selected == "signal";
    let bot_id_refresh = bot_id.to_string();
    let bot_id_pair = bot_id.to_string();
    let bot_id_logout = bot_id.to_string();
    let selected_pair = selected.clone();
    let selected_logout = selected.clone();

    let instructions_text = match selected.as_str() {
        "signal" => "1. Open Signal on your phone -> 2. Settings -> Linked Devices -> 3. Tap Link New Device and scan.",
        "telegram" => "Connect your BotFather token in Plugins, then manage sender pairing requests and allowlists here.",
        _ => "1. Open WhatsApp on your phone -> 2. Settings -> Linked Devices -> 3. Tap Link a Device and scan.",
    };

    let policy_options: [(&str, &str); 3] = [
        ("pairing", "Pairing (Recommended)"),
        ("allowlist", "Allowlist only"),
        ("disabled", "Disabled"),
    ];
    let policy_pills: Vec<AnyElement> = policy_options
        .iter()
        .map(|(val, label)| {
            let active = current.dm_policy.eq_ignore_ascii_case(val);
            let bot_id_p = bot_id.to_string();
            let ch_p = selected.clone();
            let val_s = (*val).to_string();
            let allow_cur = current.allow_from.clone();
            div()
                .id(SharedString::from(format!("channel-policy-{val}")))
                .px_2p5()
                .py(px(5.0))
                .rounded_full()
                .cursor_pointer()
                .bg(if active { theme.accent } else { theme.sunk })
                .border_1()
                .border_color(if active { theme.accent } else { theme.line })
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active { theme.accent_ink } else { theme.soft })
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.trigger_channel_action(
                        bot_id_p.clone(),
                        ch_p.clone(),
                        ChannelActionPayload::set_policy(val_s.clone(), Some(allow_cur.clone())),
                        cx,
                    );
                }))
                .child(*label)
                .into_any_element()
        })
        .collect();

    let pending_rows: Vec<AnyElement> = current
        .pairing_requests
        .iter()
        .enumerate()
        .map(|(idx, req)| {
            let bot_id_ok = bot_id.to_string();
            let bot_id_no = bot_id.to_string();
            let ch_ok = selected.clone();
            let ch_no = selected.clone();
            let code_ok = req.code.clone();
            let code_no = req.code.clone();
            let display_sender = if req.sender_label.trim().is_empty() {
                req.sender_id.clone()
            } else {
                req.sender_label.clone()
            };
            div()
                .w_full()
                .px_2p5()
                .py_2()
                .rounded(px(10.0))
                .bg(theme.canvas)
                .border_1()
                .border_color(theme.line)
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .px_2()
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .bg(theme.info_bg)
                                .font_family(ui_mono_font_family())
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.info_ink)
                                .child(req.code.clone()),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(display_sender),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .font_family(ui_mono_font_family())
                                        .text_size(px(10.0))
                                        .text_color(theme.muted)
                                        .child(req.sender_id.clone()),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .flex_shrink_0()
                        .child(
                            div()
                                .id(SharedString::from(format!("channel-req-approve-{idx}")))
                                .px_2p5()
                                .py(px(4.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.ok_bg)
                                .border_1()
                                .border_color(theme.ok_ink)
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ok_ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.trigger_channel_action(
                                        bot_id_ok.clone(),
                                        ch_ok.clone(),
                                        ChannelActionPayload::approve(code_ok.clone()),
                                        cx,
                                    );
                                }))
                                .child("Approve"),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("channel-req-dismiss-{idx}")))
                                .px_2()
                                .py(px(4.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.danger_bg)
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.danger_ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.trigger_channel_action(
                                        bot_id_no.clone(),
                                        ch_no.clone(),
                                        ChannelActionPayload::dismiss(code_no.clone()),
                                        cx,
                                    );
                                }))
                                .child("Dismiss"),
                        ),
                )
                .into_any_element()
        })
        .collect();

    let allowlist_chips: Vec<AnyElement> = current
        .allow_from
        .iter()
        .enumerate()
        .map(|(idx, sender)| {
            let bot_id_rm = bot_id.to_string();
            let ch_rm = selected.clone();
            let policy_rm = current.dm_policy.clone();
            let next_allow: Vec<String> = current
                .allow_from
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != idx)
                .map(|(_, s)| s.clone())
                .collect();
            div()
                .id(SharedString::from(format!("channel-allow-rm-{idx}")))
                .px_2()
                .py(px(2.5))
                .rounded_full()
                .cursor_pointer()
                .bg(theme.canvas)
                .border_1()
                .border_color(theme.line)
                .hover(|s| {
                    s.border_color(theme.danger_ink)
                        .text_color(theme.danger_ink)
                })
                .font_family(ui_mono_font_family())
                .text_size(px(10.5))
                .text_color(theme.soft)
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.trigger_channel_action(
                        bot_id_rm.clone(),
                        ch_rm.clone(),
                        ChannelActionPayload::set_policy(
                            policy_rm.clone(),
                            Some(next_allow.clone()),
                        ),
                        cx,
                    );
                }))
                .child(format!("{sender} ×"))
                .into_any_element()
        })
        .collect();

    let pending_count = current.pairing_requests.len();

    div()
        .id("channel-pairing-modal-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .bg(gpui::rgba(0x0b0c0eb0))
        .flex()
        .items_center()
        .justify_center()
        .p_5()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _ev, _window, cx| {
                this.close_channel_pairing_modal(cx);
            }),
        )
        .child(
            div()
                .id("channel-pairing-modal-card")
                .w(px(760.0))
                .max_w_full()
                .max_h(gpui::relative(0.92))
                .p_5()
                .rounded(px(18.0))
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.line_strong)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap_4()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // Header
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .child(
                                    div()
                                        .size(px(34.0))
                                        .rounded(px(10.0))
                                        .bg(theme.surface_1)
                                        .border_1()
                                        .border_color(theme.line_strong)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path("icons/message-square.svg")
                                                .size(px(16.0))
                                                .text_color(theme.ok_ink),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.5))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_size(px(16.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child("Channel Pairing"),
                                                )
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py(px(1.5))
                                                        .rounded_full()
                                                        .bg(theme.sunk)
                                                        .border_1()
                                                        .border_color(theme.line)
                                                        .text_size(px(10.5))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.soft)
                                                        .child(format!("{bot_name} · Isolated microVM")),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(theme.muted)
                                                .child("Native QR linked-device pairing & sender approval"),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .id("channel-pairing-refresh-state")
                                        .px_2p5()
                                        .py_1()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line)
                                        .hover(|s| s.bg(theme.surface_3))
                                        .text_xs()
                                        .text_color(theme.ink)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            this.trigger_fetch_vm_channels(
                                                bot_id_refresh.clone(),
                                                cx,
                                            );
                                        }))
                                        .child(if loading { "Syncing…" } else { "Sync" }),
                                )
                                .child(
                                    div()
                                        .id("channel-pairing-close")
                                        .px_2p5()
                                        .py_1()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.sunk)
                                        .text_xs()
                                        .text_color(theme.soft)
                                        .hover(|s| s.bg(theme.surface_3).text_color(theme.ink))
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.close_channel_pairing_modal(cx);
                                        }))
                                        .child("Close"),
                                ),
                        ),
                )
                // Channel selector pills (WhatsApp | Signal | Telegram)
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .children(tab_pills),
                )
                // Optional error banner
                .when_some(modal_err, |el, err| {
                    el.child(
                        div()
                            .w_full()
                            .px_3()
                            .py_2()
                            .rounded(px(10.0))
                            .bg(theme.danger_bg)
                            .border_1()
                            .border_color(theme.danger_ink)
                            .text_xs()
                            .text_color(theme.danger_ink)
                            .child(err),
                    )
                })
                // Main 2-column responsive body: Left = QR / Connection | Right = Security & Pairing Requests
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_start()
                        .flex_wrap()
                        .gap_4()
                        // Left column: Live QR & connection status
                        .child(
                            div()
                                .w(px(300.0))
                                .flex_grow()
                                .p_3p5()
                                .rounded(px(14.0))
                                .bg(theme.surface_1)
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
                                        .gap_2()
                                        .child(
                                            div()
                                                .px_2p5()
                                                .py(px(2.5))
                                                .rounded_full()
                                                .bg(status_bg)
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(status_ink)
                                                .child(status_label),
                                        )
                                        .when(current.status == "connected", |row| {
                                            row.child(
                                                div()
                                                    .id("channel-pairing-unlink-btn")
                                                    .px_2p5()
                                                    .py(px(3.0))
                                                    .rounded_full()
                                                    .cursor_pointer()
                                                    .bg(theme.danger_bg)
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme.danger_ink)
                                                    .on_click(cx.listener(
                                                        move |this, _ev, _window, cx| {
                                                            this.trigger_channel_action(
                                                                bot_id_logout.clone(),
                                                                selected_logout.clone(),
                                                                ChannelActionPayload::logout(),
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                                    .child("Unlink device"),
                                            )
                                        }),
                                )
                                // Native QR Code Card (WhatsApp & Signal) or Telegram Bot Pairing Card
                                .child(if is_qr_channel {
                                    div()
                                        .w_full()
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .gap_2p5()
                                        .child(if let Some(qr_render) = qr_img {
                                            div()
                                                .size(px(212.0))
                                                .p_2p5()
                                                .rounded(px(14.0))
                                                .bg(rgb(0xFFFFFF))
                                                .border_1()
                                                .border_color(theme.line_strong)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    img(qr_render)
                                                        .size_full()
                                                        .object_fit(ObjectFit::Contain),
                                                )
                                                .into_any_element()
                                        } else {
                                            div()
                                                .size(px(212.0))
                                                .p_4()
                                                .rounded(px(14.0))
                                                .bg(theme.canvas)
                                                .border_1()
                                                .border_color(theme.line)
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .justify_center()
                                                .gap_2()
                                                .child(
                                                    svg()
                                                        .path(if selected == "signal" {
                                                            "icons/plugin-signal.svg"
                                                        } else {
                                                            "icons/plugin-whatsapp.svg"
                                                        })
                                                        .size(px(28.0))
                                                        .text_color(theme.soft),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_center()
                                                        .text_color(theme.soft)
                                                        .child(if current.status == "connected" {
                                                            "Device linked and active inside your Bot's microVM."
                                                        } else {
                                                            "Generate a fresh QR code to pair your device directly."
                                                        }),
                                                )
                                                .into_any_element()
                                        })
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .id("channel-pairing-refresh-qr-btn")
                                                        .px_3p5()
                                                        .py(px(6.0))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .on_click(cx.listener(
                                                            move |this, _ev, _window, cx| {
                                                                if !this.state.channel_pairing_busy
                                                                {
                                                                    this.trigger_start_channel_pair(
                                                                        bot_id_pair.clone(),
                                                                        selected_pair.clone(),
                                                                        true,
                                                                        cx,
                                                                    );
                                                                }
                                                            },
                                                        ))
                                                        .child(if busy {
                                                            "Generating…"
                                                        } else if current.status == "awaiting_scan"
                                                        {
                                                            "Refresh QR"
                                                        } else {
                                                            "Generate QR Code"
                                                        }),
                                                )
                                                .when(current.status == "awaiting_scan", |row| {
                                                    row.child(
                                                        div()
                                                            .text_size(px(10.5))
                                                            .text_color(theme.muted)
                                                            .child("Auto-syncs every 3s"),
                                                    )
                                                }),
                                        )
                                        .into_any_element()
                                } else {
                                    div()
                                        .w_full()
                                        .p_3p5()
                                        .rounded(px(12.0))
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
                                                .text_color(theme.ink)
                                                .child("Telegram Bot Pairing"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .line_height(px(16.0))
                                                .text_color(theme.soft)
                                                .child("Telegram uses a BotFather token stored in your encrypted PQ Vault. Incoming DMs follow the pairing policy on the right."),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .id("channel-pairing-telegram-token-btn")
                                                        .px_3()
                                                        .py(px(5.5))
                                                        .rounded_full()
                                                        .cursor_pointer()
                                                        .bg(theme.accent)
                                                        .text_color(theme.accent_ink)
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                                            this.close_channel_pairing_modal(cx);
                                                            this.open_plugin_connect_modal(
                                                                "telegram".into(),
                                                                cx,
                                                            );
                                                        }))
                                                        .child("Configure Bot Token"),
                                                ),
                                        )
                                        .into_any_element()
                                })
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .line_height(px(15.5))
                                        .text_color(theme.soft)
                                        .child(instructions_text),
                                )
                                .when(selected == "whatsapp", |col| {
                                    col.child(
                                        div()
                                            .px_2p5()
                                            .py_1p5()
                                            .rounded(px(8.0))
                                            .bg(theme.sunk)
                                            .border_1()
                                            .border_color(theme.hairline_subtle)
                                            .text_size(px(10.5))
                                            .line_height(px(14.5))
                                            .text_color(theme.muted)
                                            .child("Enterprise WhatsApp accounts can also use WhatsApp Business Tools MCP & Cloud API in Plugins."),
                                    )
                                }),
                        )
                        // Right column: OpenClaw-style Pairing Security Panel
                        .child(
                            div()
                                .w(px(360.0))
                                .flex_grow()
                                .p_3p5()
                                .rounded(px(14.0))
                                .bg(theme.surface_1)
                                .border_1()
                                .border_color(theme.line)
                                .flex()
                                .flex_col()
                                .gap_3()
                                // Mandatory Needs you badge
                                .child(
                                    div()
                                        .px_2p5()
                                        .py_2()
                                        .rounded(px(10.0))
                                        .bg(theme.ok_bg)
                                        .border_1()
                                        .border_color(theme.line)
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            svg()
                                                .path("icons/lock.svg")
                                                .size(px(13.0))
                                                .text_color(theme.ok_ink),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ok_ink)
                                                .child("Needs you enforced · Outbound sends always ask you first"),
                                        ),
                                )
                                // DM Policy selector
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child("DM Policy"),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_1p5()
                                                .children(policy_pills),
                                        ),
                                )
                                // Pending Pairing Requests Queue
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
                                                        .child("Pending Pairing Requests"),
                                                )
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py(px(1.5))
                                                        .rounded_full()
                                                        .bg(if pending_count > 0 {
                                                            theme.warn_bg
                                                        } else {
                                                            theme.sunk
                                                        })
                                                        .text_size(px(10.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(if pending_count > 0 {
                                                            theme.warn_ink
                                                        } else {
                                                            theme.muted
                                                        })
                                                        .child(format!("{pending_count} pending")),
                                                ),
                                        )
                                        .child(if pending_rows.is_empty() {
                                            div()
                                                .px_3()
                                                .py_2p5()
                                                .rounded(px(10.0))
                                                .bg(theme.canvas)
                                                .border_1()
                                                .border_color(theme.hairline_subtle)
                                                .text_size(px(11.0))
                                                .text_color(theme.muted)
                                                .child("No pending requests. New senders receive a 6-character code to approve here.")
                                                .into_any_element()
                                        } else {
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1p5()
                                                .children(pending_rows)
                                                .into_any_element()
                                        }),
                                )
                                // Approved Allowlist chips
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(format!(
                                                    "Approved Allowlist ({})",
                                                    allowlist_chips.len()
                                                )),
                                        )
                                        .child(if allowlist_chips.is_empty() {
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(theme.muted)
                                                .child("No approved senders yet.")
                                                .into_any_element()
                                        } else {
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_1()
                                                .children(allowlist_chips)
                                                .into_any_element()
                                        }),
                                ),
                        ),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::BUILTIN_PLUGINS;
    use crate::state::AppState;
    use crate::storage::PluginSecretRecord;

    fn sample_plugins() -> Vec<PluginItem> {
        vec![
            PluginItem {
                id: "plg-github".into(),
                name: "GitHub".into(),
                description: "Repositories and pull requests".into(),
                enabled: true,
                scope: "company".into(),
            },
            PluginItem {
                id: "plg-slack".into(),
                name: "Slack".into(),
                description: "Team channels".into(),
                enabled: false,
                scope: "company".into(),
            },
        ]
    }

    #[test]
    fn toggle_plugin_flips_state_and_returns_banner() {
        let mut plugins = sample_plugins();
        assert_eq!(enabled_plugins_count(&plugins), 1);

        let msg = toggle_plugin_by_id(&mut plugins, "plg-github");
        assert_eq!(msg.as_deref(), Some("GitHub plugin disabled"));
        assert!(!plugins[0].enabled);
        assert_eq!(enabled_plugins_count(&plugins), 0);

        let msg = toggle_plugin_by_id(&mut plugins, "plg-slack");
        assert_eq!(msg.as_deref(), Some("Slack plugin enabled"));
        assert!(plugins[1].enabled);
        assert_eq!(enabled_plugins_count(&plugins), 1);
    }

    #[test]
    fn honest_plugin_directory_refuses_enabling_without_real_credentials() {
        let mut state = AppState::bootstrap();
        let mut secrets = SecretStore::default();

        // Nineteen real built-in plugins (including Figma, Blender, and Edel Markets), zero fake page 2, zero connected initially.
        assert_eq!(state.plugin_directory.apps.len(), BUILTIN_PLUGINS.len());
        assert_eq!(state.plugin_directory.apps.len(), 19);
        assert!(!state.plugin_directory.has_more());
        assert_eq!(
            format_plugin_directory_count(19, 0, 0),
            "19 built-in · 0 custom MCP · 0 connected"
        );
        assert_eq!(CUSTOM_MCP_PRESETS.len(), 6);
        assert_eq!(
            CUSTOM_MCP_PRESETS[0].endpoint_url,
            "https://mcp.facebook.com/whatsapp_business_tools"
        );
        assert_eq!(
            CUSTOM_MCP_PRESETS[1].endpoint_url,
            "https://hq.eigna.ai/api/mcp"
        );
        assert_eq!(CUSTOM_MCP_PRESETS[2].label, "Edel Markets");
        assert_eq!(
            CUSTOM_MCP_PRESETS[2].endpoint_url,
            "https://mcp.edel-api.xyz/mcp"
        );
        assert!(CUSTOM_MCP_PRESETS
            .iter()
            .any(|p| p.id == "figma-mcp" && p.endpoint_url == "https://mcp.figma.com/mcp"));
        for spec in &BUILTIN_PLUGINS {
            assert!(
                !spec.name.to_ascii_lowercase().contains("edel markets mcp"),
                "builtin plugin name must never say Edel Markets MCP: {}",
                spec.name
            );
            assert!(
                !spec.description.to_ascii_lowercase().contains("testnet")
                    && !spec.token_hint.to_ascii_lowercase().contains("testnet")
                    && !spec
                        .token_placeholder
                        .to_ascii_lowercase()
                        .contains("testnet"),
                "builtin plugin must never mention TestNet: {}",
                spec.slug
            );
        }
        for preset in &CUSTOM_MCP_PRESETS {
            assert!(
                !preset
                    .label
                    .to_ascii_lowercase()
                    .contains("edel markets mcp")
                    && !preset
                        .name
                        .to_ascii_lowercase()
                        .contains("edel markets mcp"),
                "preset must never say Edel Markets MCP: {}",
                preset.label
            );
            assert!(
                !preset.label.to_ascii_lowercase().contains("testnet")
                    && !preset.endpoint_url.to_ascii_lowercase().contains("testnet")
                    && !preset.description.to_ascii_lowercase().contains("testnet"),
                "preset must never mention TestNet: {}",
                preset.label
            );
        }

        let dev_only = filter_directory_plugins(&state.plugin_directory.apps, "developer");
        assert_eq!(dev_only.len(), 2); // GitHub + Linear
        let ws_only = filter_directory_plugins(&state.plugin_directory.apps, "workspace");
        assert_eq!(ws_only.len(), 4); // Google Workspace + Calendar + Drive + Sheets
        let comms = filter_directory_plugins(&state.plugin_directory.apps, "communication");
        assert_eq!(comms.len(), 5); // Gmail + WhatsApp + Telegram + Signal + Slack
        let social = filter_directory_plugins(&state.plugin_directory.apps, "social");
        assert_eq!(social.len(), 2); // Zernio + X
        let creative = filter_directory_plugins(&state.plugin_directory.apps, "creative");
        assert_eq!(creative.len(), 3); // Higgsfield + Figma + Blender
        assert!(creative
            .iter()
            .any(|p| p.slug == "figma" && p.name == "Figma"));
        assert!(creative
            .iter()
            .any(|p| p.slug == "blender" && p.name == "Blender"));
        let security = filter_directory_plugins(&state.plugin_directory.apps, "security");
        assert_eq!(security.len(), 1); // 1Password
        let finance = filter_directory_plugins(&state.plugin_directory.apps, "finance");
        assert_eq!(finance.len(), 2); // Stripe + Edel Markets
        assert!(finance
            .iter()
            .any(|p| p.slug == "edel-markets" && p.name == "Edel Markets"));
        let channels = filter_directory_plugins(&state.plugin_directory.apps, "channels");
        assert_eq!(channels.len(), 3); // WhatsApp, Telegram, Signal
        assert!(supports_qr_channel_pairing("whatsapp"));
        assert!(supports_qr_channel_pairing("signal"));
        assert!(supports_qr_channel_pairing("telegram"));
        assert!(!supports_qr_channel_pairing("github"));

        // Cannot toggle Gmail on without credentials in PQ Vault.
        let refused = toggle_directory_plugin_by_slug(&mut state, &secrets, "gmail").unwrap();
        assert!(refused.contains("Connect credentials"));
        assert!(
            !state
                .plugin_directory
                .apps
                .iter()
                .find(|a| a.slug == "gmail")
                .unwrap()
                .enabled
        );

        // Once sealed in PQ Vault, Gmail can be toggled cleanly.
        secrets.set_plugin_secret(
            "gmail",
            PluginSecretRecord {
                access_token: Some("ya29.test".into()),
                refresh_token: Some("1//ref".into()),
                account_label: Some("alex@acme.example".into()),
                ..Default::default()
            },
        );
        let toggled = toggle_directory_plugin_by_slug(&mut state, &secrets, "gmail").unwrap();
        assert_eq!(toggled, "Gmail plugin enabled");
        assert!(
            state
                .plugin_directory
                .apps
                .iter()
                .find(|a| a.slug == "gmail")
                .unwrap()
                .enabled
        );
    }
}
