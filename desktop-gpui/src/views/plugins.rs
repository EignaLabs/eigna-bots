use crate::api::PluginItem;
use crate::plugin_icons::{plugin_fallback_monogram, plugin_icon_for};
use crate::plugins::{DirectoryPluginApp, PagedPluginsResponse};
use crate::state::AppState;
use crate::theme::EignaBotsTheme;
use crate::views::shell::EignaBotsShell;
use gpui::{div, img, prelude::*, px, AnyElement, Context, FontWeight, ObjectFit, SharedString};

const FILTER_CHIPS: [(&str, &str); 5] = [
    ("All", ""),
    ("Developer", "developer"),
    ("Productivity", "productivity"),
    ("Communication", "communication"),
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

/// Formats the paged plugin directory count header (`"{shown} of {total} plugins"`).
pub fn format_plugin_directory_count(shown: usize, total: usize) -> String {
    format!("{shown} of {total} plugins")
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

/// Toggles enabled state of a directory plugin by slug and updates `state.status_banner`.
pub fn toggle_directory_plugin_by_slug(state: &mut AppState, slug: &str) -> Option<String> {
    let app = state
        .plugin_directory
        .apps
        .iter_mut()
        .find(|a| a.slug == slug)?;
    app.enabled = !app.enabled;
    let state_word = if app.enabled { "enabled" } else { "disabled" };
    let msg = format!("{} plugin {}", app.name, state_word);
    state.status_banner = Some(msg.clone());
    Some(msg)
}

/// Offline fixture page 2 for pagination when no live server is attached.
fn offline_second_page() -> PagedPluginsResponse {
    PagedPluginsResponse {
        apps: vec![
            DirectoryPluginApp {
                slug: "jira".into(),
                name: "Jira".into(),
                description: "Engineering tickets, boards and releases".into(),
                logo: None,
                categories: vec!["developer".into(), "productivity".into()],
                action_count: 30,
                permission_count: Some(3),
                scoped_action_count: Some(30),
                enabled: false,
            },
            DirectoryPluginApp {
                slug: "hubspot".into(),
                name: "HubSpot".into(),
                description: "CRM accounts, contacts and deal pipeline".into(),
                logo: None,
                categories: vec!["communication".into(), "finance".into()],
                action_count: 26,
                permission_count: Some(3),
                scoped_action_count: Some(26),
                enabled: false,
            },
            DirectoryPluginApp {
                slug: "stripe".into(),
                name: "Stripe".into(),
                description: "Invoices, refunds and subscription billing".into(),
                logo: None,
                categories: vec!["finance".into()],
                action_count: 34,
                permission_count: Some(3),
                scoped_action_count: Some(34),
                enabled: false,
            },
            DirectoryPluginApp {
                slug: "figma".into(),
                name: "Figma".into(),
                description: "Design frames, tokens and comments".into(),
                logo: None,
                categories: vec!["productivity".into(), "developer".into()],
                action_count: 16,
                permission_count: Some(2),
                scoped_action_count: Some(16),
                enabled: false,
            },
            DirectoryPluginApp {
                slug: "discord".into(),
                name: "Discord".into(),
                description: "Community channels, alerts and threads".into(),
                logo: None,
                categories: vec!["communication".into()],
                action_count: 19,
                permission_count: Some(2),
                scoped_action_count: Some(19),
                enabled: false,
            },
            DirectoryPluginApp {
                slug: "postgres".into(),
                name: "Postgres".into(),
                description: "Read-only schema inspection and SQL queries".into(),
                logo: None,
                categories: vec!["developer".into(), "finance".into()],
                action_count: 14,
                permission_count: Some(2),
                scoped_action_count: Some(14),
                enabled: false,
            },
        ],
        total: 12,
        next_cursor: None,
    }
}

/// Loads the next page of directory plugins using `GET /composio/apps?limit=...&cursor=...`
/// when online, or appends the offline fixture page otherwise.
pub fn load_more_plugins(state: &mut AppState) -> usize {
    let Some(cursor) = state.plugin_directory.next_cursor.clone() else {
        return 0;
    };
    let before = state.plugin_directory.apps.len();
    let query_opt = if state.plugin_directory.query.trim().is_empty() {
        None
    } else {
        Some(state.plugin_directory.query.as_str())
    };

    if state.health.ok {
        match state.client.list_plugins_page(25, Some(&cursor), query_opt) {
            Ok(page) => {
                state.append_plugin_directory_page(page);
            }
            Err(err) => {
                state.status_banner = Some(err);
                return 0;
            }
        }
    } else {
        state.append_plugin_directory_page(offline_second_page());
    }

    let added = state.plugin_directory.apps.len().saturating_sub(before);
    state.status_banner = Some(format!(
        "Loaded {} more plugins ({}).",
        added,
        format_plugin_directory_count(
            state.plugin_directory.apps.len(),
            state.plugin_directory.total
        )
    ));
    added
}

fn render_plugin_brand_tile(slug: &str, name: &str, theme: &EignaBotsTheme) -> AnyElement {
    if let Some(icon) = plugin_icon_for(slug).or_else(|| plugin_icon_for(name)) {
        div()
            .size(px(36.0))
            .flex_shrink_0()
            .rounded(px(9.0))
            .overflow_hidden()
            .child(
                img(icon)
                    .size_full()
                    .rounded(px(9.0))
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element()
    } else {
        div()
            .size(px(36.0))
            .flex_shrink_0()
            .rounded(px(9.0))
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
    let filtered =
        filter_directory_plugins(&state.plugin_directory.apps, &state.plugin_directory.query);
    let shown = filtered.len();
    let total = state
        .plugin_directory
        .total
        .max(state.plugin_directory.apps.len());
    let enabled = state
        .plugin_directory
        .apps
        .iter()
        .filter(|a| a.enabled)
        .count();
    let has_more = state.plugin_directory.has_more();

    let filter_pills: Vec<_> = FILTER_CHIPS
        .iter()
        .enumerate()
        .map(|(idx, (label, query_val))| {
            let active = state.plugin_directory.query.eq_ignore_ascii_case(query_val);
            let next_q = (*query_val).to_string();
            div()
                .id(SharedString::from(format!("plugin-filter-{}", idx)))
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
            let slug = app.slug.clone();
            let toggle_id = SharedString::from(format!("plugin-toggle-{}", app.slug));
            let is_enabled = app.enabled;
            let category_label = app
                .categories
                .first()
                .cloned()
                .unwrap_or_else(|| "company".into());

            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .p_3p5()
                .rounded_xl()
                .bg(theme.surface)
                .border_1()
                .border_color(theme.line)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .flex_1()
                        .min_w_0()
                        .child(render_plugin_brand_tile(&app.slug, &app.name, theme))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .flex_wrap()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ink)
                                                .child(app.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(1.5))
                                                .rounded_full()
                                                .text_xs()
                                                .bg(theme.sunk)
                                                .text_color(theme.soft)
                                                .child(category_label),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(theme.soft)
                                        .child(app.description.clone()),
                                ),
                        ),
                )
                .child(
                    div()
                        .id(toggle_id)
                        .flex_shrink_0()
                        .px_3()
                        .py(px(6.0))
                        .rounded_full()
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .border_1()
                        .border_color(if is_enabled {
                            theme.ok_ink
                        } else {
                            theme.line_strong
                        })
                        .bg(if is_enabled { theme.ok_bg } else { theme.sunk })
                        .text_color(if is_enabled { theme.ok_ink } else { theme.soft })
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            toggle_directory_plugin_by_slug(&mut this.state, &slug);
                            this.persist_state();
                            cx.notify();
                        }))
                        .child(if is_enabled { "Enabled" } else { "Enable" }),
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
                .flex()
                .items_end()
                .justify_between()
                .gap_4()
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
                                .child(format!(
                                    "{} · {} enabled",
                                    format_plugin_directory_count(shown, total),
                                    enabled
                                )),
                        ),
                )
                .when(!state.plugin_directory.query.is_empty(), |el| {
                    el.child(
                        div()
                            .id("plugin-clear-filter")
                            .px_3()
                            .py_1p5()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.sunk)
                            .border_1()
                            .border_color(theme.line)
                            .text_xs()
                            .text_color(theme.soft)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.state.plugin_directory.query.clear();
                                cx.notify();
                            }))
                            .child("Clear"),
                    )
                }),
        )
        // Local Markets MCP card with Eigna brand icon
        .child(
            div()
                .p_4()
                .rounded_xl()
                .bg(theme.surface)
                .border_1()
                .border_color(theme.line_strong)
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
                                .child(render_plugin_brand_tile("eigna", "Markets MCP", theme))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child("Markets MCP"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .text_color(theme.soft)
                                                .child("Forecasts, risk checks, and trade drafts."),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .px_2p5()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(theme.ok_bg)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ok_ink)
                                .child(
                                    state
                                        .markets_mcp_status
                                        .clone()
                                        .unwrap_or_else(|| "Local".into()),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .child(shell.settings_markets_mcp_input.clone()),
                        )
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
        // Category filter bar
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_2()
                .children(filter_pills),
        )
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
                .flex()
                .flex_col()
                .gap_2()
                .children(cards)
                .into_any_element()
        })
        // Load more
        .when(has_more, |el| {
            el.child(
                div().w_full().flex().justify_center().pt_1().child(
                    div()
                        .id("plugins-load-more-btn")
                        .px_5()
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
                            load_more_plugins(&mut this.state);
                            cx.notify();
                        }))
                        .child("Load more"),
                ),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;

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
    fn toggle_unknown_plugin_returns_none() {
        let mut plugins = sample_plugins();
        assert_eq!(toggle_plugin_by_id(&mut plugins, "plg-missing"), None);
        assert_eq!(enabled_plugins_count(&plugins), 1);
    }

    #[test]
    fn directory_pagination_count_and_filtering_work() {
        let mut state = AppState::bootstrap();
        assert_eq!(
            format_plugin_directory_count(
                state.plugin_directory.apps.len(),
                state.plugin_directory.total
            ),
            "6 of 12 plugins"
        );
        assert!(state.plugin_directory.has_more());

        let dev_only = filter_directory_plugins(&state.plugin_directory.apps, "developer");
        assert_eq!(dev_only.len(), 2);

        let added = load_more_plugins(&mut state);
        assert_eq!(added, 6);
        assert_eq!(state.plugin_directory.apps.len(), 12);
        assert!(!state.plugin_directory.has_more());

        let msg = toggle_directory_plugin_by_slug(&mut state, "stripe");
        assert_eq!(msg.as_deref(), Some("Stripe plugin enabled"));
    }
}
