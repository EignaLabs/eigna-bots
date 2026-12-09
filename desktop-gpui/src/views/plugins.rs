use crate::api::PluginItem;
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
use crate::theme::EignaBotsTheme;
use crate::views::shell::EignaBotsShell;
use gpui::{
    div, img, prelude::*, px, rgb, svg, AnyElement, Context, FontWeight, MouseButton, ObjectFit,
    SharedString,
};

const FILTER_CHIPS: [(&str, &str); 8] = [
    ("All", ""),
    ("Workspace", "workspace"),
    ("Communication", "communication"),
    ("Social", "social"),
    ("Creative", "creative"),
    ("Security", "security"),
    ("Developer", "developer"),
    ("Finance", "finance"),
];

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
            let category_label = app
                .categories
                .first()
                .cloned()
                .unwrap_or_else(|| "plugin".into());
            let is_multi_acc = supports_multi_account(&app.slug);

            let slug_connect = app.slug.clone();
            let slug_add_account = app.slug.clone();
            let slug_test = app.slug.clone();
            let slug_toggle = app.slug.clone();
            let slug_disconnect = app.slug.clone();

            let actions_el: AnyElement = match &status {
                PluginConnectionStatus::NotConnected => div()
                    .id(SharedString::from(format!("plugin-connect-{}", app.slug)))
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
                        this.open_plugin_connect_modal(slug_connect.clone(), cx);
                    }))
                    .child(if supports_broker_oauth(&app.slug) {
                        "1-Click Connect"
                    } else {
                        "Connect"
                    })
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

    let markets_badge = state
        .markets_mcp_status
        .clone()
        .unwrap_or_else(|| "Not tested".into());
    let markets_online = markets_badge.eq_ignore_ascii_case("online");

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
        // Edel Markets MCP (Finance & Trading) sidecar card
        .child(
            div()
                .p_4()
                .rounded_xl()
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
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(render_plugin_brand_tile(
                                    "eigna",
                                    "Edel Markets MCP",
                                    theme,
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .flex_wrap()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_size(px(14.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child("Edel Markets MCP"),
                                                )
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .py(px(1.5))
                                                        .rounded_full()
                                                        .bg(theme.sunk)
                                                        .border_1()
                                                        .border_color(theme.hairline_subtle)
                                                        .text_size(px(10.5))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.soft)
                                                        .child("Finance & Trading"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .text_color(theme.soft)
                                                .child("Finance & Trading MCP for forecasts, risk checks, and gated trade drafts."),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .px_2p5()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(if markets_online {
                                    theme.ok_bg
                                } else {
                                    theme.sunk
                                })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if markets_online {
                                    theme.ok_ink
                                } else {
                                    theme.muted
                                })
                                .child(markets_badge),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(shell.settings_markets_mcp_input.clone()))
                        .child(
                            div()
                                .id("plugins-test-markets-mcp")
                                .px_3p5()
                                .py(px(7.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.trigger_test_markets_mcp(cx);
                                }))
                                .child("Test"),
                        ),
                ),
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
                                        box_el.child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.ink)
                                                        .child(format!("{display_name} API Token")),
                                                )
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

        // Sixteen real built-in plugins, zero fake page 2, zero connected initially.
        assert_eq!(state.plugin_directory.apps.len(), BUILTIN_PLUGINS.len());
        assert_eq!(state.plugin_directory.apps.len(), 16);
        assert!(!state.plugin_directory.has_more());
        assert_eq!(
            format_plugin_directory_count(16, 0, 0),
            "16 built-in · 0 custom MCP · 0 connected"
        );
        assert_eq!(CUSTOM_MCP_PRESETS.len(), 5);
        assert_eq!(
            CUSTOM_MCP_PRESETS[0].endpoint_url,
            "https://mcp.facebook.com/whatsapp_business_tools"
        );
        assert_eq!(
            CUSTOM_MCP_PRESETS[1].endpoint_url,
            "https://hq.eigna.ai/api/mcp"
        );
        assert_eq!(
            CUSTOM_MCP_PRESETS[2].endpoint_url,
            "http://127.0.0.1:8765/mcp"
        );

        let dev_only = filter_directory_plugins(&state.plugin_directory.apps, "developer");
        assert_eq!(dev_only.len(), 2); // GitHub + Linear
        let ws_only = filter_directory_plugins(&state.plugin_directory.apps, "workspace");
        assert_eq!(ws_only.len(), 4); // Google Workspace + Calendar + Drive + Sheets
        let comms = filter_directory_plugins(&state.plugin_directory.apps, "communication");
        assert_eq!(comms.len(), 5); // Gmail + WhatsApp + Telegram + Signal + Slack
        let social = filter_directory_plugins(&state.plugin_directory.apps, "social");
        assert_eq!(social.len(), 2); // Zernio + X
        let creative = filter_directory_plugins(&state.plugin_directory.apps, "creative");
        assert_eq!(creative.len(), 1); // Higgsfield
        let security = filter_directory_plugins(&state.plugin_directory.apps, "security");
        assert_eq!(security.len(), 1); // 1Password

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
