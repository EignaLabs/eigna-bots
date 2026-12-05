use crate::api::{EignaModelTier, ModelItem};
use crate::state::Route;
use crate::theme::EignaBotsTheme;
use crate::views::shell::EignaBotsShell;
use gpui::{div, prelude::*, px, relative, AnyElement, Context, FontWeight, SharedString};

pub fn auto_learning_ratio(units: u32, target: u32) -> f32 {
    if target == 0 {
        return 0.0;
    }
    (units as f32 / target as f32).clamp(0.0, 1.0)
}

pub fn auto_learning_percent(units: u32, target: u32) -> u32 {
    (auto_learning_ratio(units, target) * 100.0).round() as u32
}

fn render_model_card(
    model: &ModelItem,
    is_selected: bool,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let ratio = auto_learning_ratio(model.auto_learning_units, model.auto_learning_target);
    let percent = auto_learning_percent(model.auto_learning_units, model.auto_learning_target);
    let mid = model.id.clone();
    let mname = model.name.clone();

    let (status_label, status_bg, status_ink) = match model.status.as_str() {
        "ready" => ("Ready", theme.ok_bg, theme.ok_ink),
        "warming" => ("Warming", theme.warn_bg, theme.warn_ink),
        "learning" => ("Learning", theme.warn_bg, theme.warn_ink),
        _ => ("Asleep", theme.sunk, theme.muted),
    };

    div()
        .flex()
        .flex_col()
        .gap_2p5()
        .p_4()
        .rounded_xl()
        .bg(theme.surface)
        .border_1()
        .border_color(if is_selected {
            theme.accent
        } else {
            theme.line
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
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
                                        .text_size(px(14.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(model.name.clone()),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(1.5))
                                        .rounded_sm()
                                        .text_xs()
                                        .bg(theme.sunk)
                                        .text_color(theme.soft)
                                        .child(model.kind.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .child(model.version.clone()),
                                ),
                        )
                        .when_some(model.protocol_uri.as_ref(), |el, uri| {
                            el.child(div().text_xs().text_color(theme.muted).child(uri.clone()))
                        }),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .px_2p5()
                                .py(px(2.0))
                                .rounded_full()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .bg(status_bg)
                                .text_color(status_ink)
                                .child(status_label),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("select-model-{}", model.id)))
                                .px_3()
                                .py(px(4.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if is_selected {
                                    theme.ok_bg
                                } else {
                                    theme.accent
                                })
                                .text_color(if is_selected {
                                    theme.ok_ink
                                } else {
                                    theme.accent_ink
                                })
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.state.select_model(Some(mid.clone()));
                                    this.state.warming_model_id = None;
                                    this.persist_state();
                                    this.state.status_banner =
                                        Some(format!("Selected Eigna model {mname}."));
                                    cx.notify();
                                }))
                                .child(if is_selected { "Selected" } else { "Use" }),
                        ),
                ),
        )
        .when(model.auto_learning_units > 0, |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .text_color(theme.soft)
                            .child("Auto-learning")
                            .child(format!(
                                "{} / {} ({}%)",
                                model.auto_learning_units, model.auto_learning_target, percent
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(6.0))
                            .rounded_full()
                            .bg(theme.sunk)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(ratio))
                                    .rounded_full()
                                    .bg(theme.accent),
                            ),
                    ),
            )
        })
        .into_any_element()
}

pub fn render_models(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let has_eigna_auth = shell.secrets.has_eigna_auth() || state.eigna_account.is_some();

    let mut tier_sections: Vec<AnyElement> = Vec::new();
    for (tier, title, subtitle) in [
        (
            EignaModelTier::Base,
            "Base",
            "Always ready shared Eigna model",
        ),
        (
            EignaModelTier::Company,
            "Company",
            "Models trained for your company workspace",
        ),
        (
            EignaModelTier::Custom,
            "Custom",
            "Custom domain packs for your team",
        ),
    ] {
        let group: Vec<&ModelItem> = state.models.iter().filter(|m| m.tier == tier).collect();
        if group.is_empty() {
            continue;
        }
        let cards: Vec<AnyElement> = group
            .iter()
            .map(|m| {
                let selected = state.selected_model_id.as_deref() == Some(m.id.as_str());
                render_model_card(m, selected, theme, cx)
            })
            .collect();
        tier_sections.push(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(title),
                                )
                                .child(div().text_xs().text_color(theme.muted).child(subtitle)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted)
                                .child(format!("{}", cards.len())),
                        ),
                )
                .child(div().flex().flex_col().gap_2().children(cards))
                .into_any_element(),
        );
    }

    // Company switcher bar when account belongs to multiple organizations.
    let company_switcher: Option<AnyElement> = state.eigna_account.as_ref().and_then(|acc| {
        if acc.memberships.len() <= 1 {
            return None;
        }
        let pills: Vec<_> = acc
            .memberships
            .iter()
            .map(|m| {
                let is_active = m.org_id == acc.org_id || m.org_slug == acc.org_slug;
                let slug = m.org_slug.clone();
                let name = m.org_display_name.clone();
                div()
                    .id(SharedString::from(format!("models-org-{}", m.org_slug)))
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(if is_active { theme.accent } else { theme.sunk })
                    .border_1()
                    .border_color(if is_active {
                        theme.accent
                    } else {
                        theme.line_strong
                    })
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_active {
                        theme.accent_ink
                    } else {
                        theme.ink
                    })
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.trigger_switch_eigna_org(slug.clone(), cx);
                    }))
                    .child(name)
            })
            .collect();
        Some(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_2()
                .p_3()
                .rounded_xl()
                .bg(theme.surface)
                .border_1()
                .border_color(theme.line)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.muted)
                        .child("Company:"),
                )
                .children(pills)
                .into_any_element(),
        )
    });

    let learning_cards: Vec<_> = state
        .auto_learning_items
        .iter()
        .map(|item| {
            let item_id = item.id.clone();
            div()
                .p_4()
                .rounded_xl()
                .bg(theme.surface)
                .border_1()
                .border_color(theme.line)
                .flex()
                .flex_col()
                .gap_2()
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
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(theme.sunk)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(item.coworker_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .child(item.created_at.clone()),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("remove-al-{}", item.id)))
                                .px_2p5()
                                .py(px(3.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.danger_bg)
                                .text_color(theme.danger_ink)
                                .text_xs()
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.state.remove_auto_learning_item(&item_id);
                                    this.persist_state();
                                    cx.notify();
                                }))
                                .child("Remove"),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .child(format!("Prompt: {}", item.prompt)),
                )
                .child(
                    div()
                        .text_xs()
                        .line_height(px(18.0))
                        .text_color(theme.soft)
                        .child(item.response.clone()),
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
                                        .text_size(px(22.0))
                                        .line_height(px(28.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child("Models"),
                                )
                                .child(div().text_size(px(13.0)).text_color(theme.soft).child(
                                    format!(
                                        "{} · Base, company, and custom models.",
                                        state.company
                                    ),
                                )),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id("models-sync-eigna-btn")
                                        .px_3p5()
                                        .py_2()
                                        .rounded_full()
                                        .cursor_pointer()
                                        .bg(theme.accent)
                                        .text_color(theme.accent_ink)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            if has_eigna_auth {
                                                this.trigger_sync_eigna_models(cx);
                                            } else {
                                                this.state.route = Route::Onboarding;
                                                cx.notify();
                                            }
                                        }))
                                        .child(if has_eigna_auth { "Sync" } else { "Sign in" }),
                                )
                                .child(
                                    div()
                                        .id("models-open-harnesses-btn")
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
                                            this.state.open_harnesses_settings();
                                            cx.notify();
                                        }))
                                        .child(format!(
                                            "Harnesses ({})",
                                            state.engine_accounts.len()
                                        )),
                                ),
                        ),
                )
                .when_some(company_switcher, |el, switcher| el.child(switcher))
                // Grouped Eigna Models (Base / Company / Custom)
                .child(if tier_sections.is_empty() {
                    div()
                        .p_4()
                        .rounded_xl()
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line)
                        .text_size(px(13.0))
                        .text_color(theme.soft)
                        .child("Click Sync to fetch Eigna Base, Company, and Custom models.")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .children(tier_sections)
                        .into_any_element()
                })
                // Saved examples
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
                                        .child("Saved examples"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted)
                                        .child(format!("{}", learning_cards.len())),
                                ),
                        )
                        .child(if learning_cards.is_empty() {
                            div()
                                .p_4()
                                .rounded_xl()
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line)
                                .text_size(px(13.0))
                                .text_color(theme.soft)
                                .child("Save any reply in Chat to train on it.")
                                .into_any_element()
                        } else {
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .children(learning_cards)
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
    fn auto_learning_ratio_computes_and_clamps() {
        assert!((auto_learning_ratio(72, 100) - 0.72).abs() < f32::EPSILON);
        assert_eq!(auto_learning_percent(72, 100), 72);

        assert_eq!(auto_learning_ratio(0, 100), 0.0);
        assert_eq!(auto_learning_percent(0, 100), 0);

        assert_eq!(auto_learning_ratio(150, 100), 1.0);
        assert_eq!(auto_learning_percent(150, 100), 100);

        assert_eq!(auto_learning_ratio(40, 0), 0.0);
        assert_eq!(auto_learning_percent(40, 0), 0);
    }
}
