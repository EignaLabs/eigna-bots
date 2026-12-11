use crate::api::{
    format_precision_badge, is_ncm_model, resolve_base_models, vram_usage_ratio, BaseModelFamily,
    EignaModelTier, ModelHardwareTelemetry, ModelItem,
};
use crate::state::Route;
use crate::theme::{ui_mono_font_family, EignaBotsTheme, EIGNA_MARK_ICON_PATH};
use crate::views::chat::ActionIconTooltip;
use crate::views::plan_badge::{
    metallic_spec_for_ncm, render_metallic_badge_static, PlanBadgeHoverState, PlanBadgeSize,
};
use crate::views::shell::EignaBotsShell;
use gpui::{
    div, prelude::*, px, relative, rgb, svg, AnyElement, Context, FontWeight, SharedString,
};

fn render_hardware_strip(hw: &ModelHardwareTelemetry, theme: &EignaBotsTheme) -> AnyElement {
    let precision_badge = format_precision_badge(hw);
    let ratio = vram_usage_ratio(hw);
    let vram_readout = match (hw.vram_used_gb, ratio) {
        (Some(used), Some(r)) => format!(
            "{used:.1} / {:.0} GB ({}%)",
            hw.vram_total_gb,
            (r * 100.0).round() as u32
        ),
        _ => format!("{:.0} GB capacity", hw.vram_total_gb),
    };
    let bar_color = match ratio {
        Some(r) if r >= 0.90 => rgb(0xef4444),
        Some(r) if r >= 0.70 => rgb(0xf59e0b),
        _ => rgb(0x22c55e),
    };

    div()
        .flex()
        .flex_col()
        .gap_2()
        .px_3()
        .py_2p5()
        .rounded_lg()
        .bg(theme.sunk)
        .border_1()
        .border_color(theme.hairline_subtle)
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .child(hw.gpu_name.clone()),
                )
                .when(!hw.machine_id.trim().is_empty(), |row| {
                    row.child(
                        div()
                            .px_1p5()
                            .py(px(1.5))
                            .rounded_sm()
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.hairline_subtle)
                            .font_family(ui_mono_font_family())
                            .text_size(px(11.0))
                            .text_color(theme.muted)
                            .child(hw.machine_id.clone()),
                    )
                })
                .child(
                    div()
                        .px_2()
                        .py(px(1.5))
                        .rounded_full()
                        .bg(theme.info_bg)
                        .text_color(theme.info_ink)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .child(precision_badge),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(11.5))
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .child("VRAM"),
                        )
                        .child(
                            div()
                                .font_family(ui_mono_font_family())
                                .text_color(theme.muted)
                                .child(vram_readout),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(6.0))
                        .rounded_full()
                        .bg(theme.line)
                        .overflow_hidden()
                        .when_some(ratio, |track, r| {
                            track.child(div().h_full().w(relative(r)).rounded_full().bg(bar_color))
                        }),
                ),
        )
        .into_any_element()
}

fn format_token_count(tokens: usize) -> String {
    if tokens >= 1_000_000 {
        format!("{:.1}M tokens", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{:.1}k tokens", tokens as f64 / 1_000.0)
    } else {
        format!("{tokens} tokens")
    }
}

fn render_own_model_vs_massive_context_card(
    state: &crate::state::AppState,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let stats = state.joined_memory_store.stats();
    let joined_enabled = state.joined_memory_enabled;
    let scanning = state.scanning_joined_memory;
    let massive_tokens = if stats.estimated_massive_context_tokens > 0 {
        format_token_count(stats.estimated_massive_context_tokens)
    } else {
        "~48.0k tokens".to_string()
    };
    let own_tokens = format!("~{} tokens", stats.own_model_prompt_tokens);
    let harness_summary = if stats.total_turns > 0 {
        format!(
            "{} turns joined across {} ({})",
            stats.total_turns,
            stats.total_harnesses_joined,
            stats.harnesses.join(", ")
        )
    } else {
        "Scan local Claude Code, Codex, Antigravity, Gemini CLI, Cursor & ChatGPT exports."
            .to_string()
    };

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
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child("Own Model vs. Massive Context"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.soft)
                                .child(harness_summary),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .id("models-joined-memory-toggle")
                                .px_2p5()
                                .py(px(4.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if joined_enabled {
                                    theme.ok_bg
                                } else {
                                    theme.sunk
                                })
                                .text_color(if joined_enabled {
                                    theme.ok_ink
                                } else {
                                    theme.muted
                                })
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.toggle_joined_memory(cx);
                                }))
                                .child(if joined_enabled {
                                    "Joined Memory ON"
                                } else {
                                    "Joined Memory OFF"
                                }),
                        )
                        .child(
                            div()
                                .id("models-joined-memory-scan")
                                .px_2p5()
                                .py(px(4.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .hover(|s| s.bg(theme.surface_3))
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.trigger_scan_joined_memory(cx);
                                }))
                                .child(if scanning { "Scanning…" } else { "Scan now" }),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(240.0))
                        .p_3()
                        .rounded_lg()
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.soft)
                                .child("Fresh Agent + Joined Context"),
                        )
                        .child(
                            div()
                                .font_family(ui_mono_font_family())
                                .text_size(px(18.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.warn_ink)
                                .child(massive_tokens),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(16.0))
                                .text_color(theme.muted)
                                .child("Stuffed into prompt every turn · higher token cost & context dilution."),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(240.0))
                        .p_3()
                        .rounded_lg()
                        .bg(theme.ok_bg)
                        .border_1()
                        .border_color(theme.line)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ok_ink)
                                .child("Your Own Trained Model"),
                        )
                        .child(
                            div()
                                .font_family(ui_mono_font_family())
                                .text_size(px(18.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ok_ink)
                                .child(own_tokens),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(16.0))
                                .text_color(theme.ink)
                                .child("Knowledge baked into weights via Fisher WSP + NCM · faster TTFT."),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.muted)
                        .child("Test personal recall from your Joined Memory against your active model."),
                )
                .child(
                    div()
                        .id("models-try-teach-own-model-btn")
                        .px_3p5()
                        .py_2()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(theme.accent)
                        .text_color(theme.accent_ink)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.start_joined_memory_recall_test(cx);
                        }))
                        .child("Try to teach your own model about you"),
                ),
        )
        .into_any_element()
}

pub fn auto_learning_ratio(units: u32, target: u32) -> f32 {
    if target == 0 {
        return 0.0;
    }
    (units as f32 / target as f32).clamp(0.0, 1.0)
}

pub fn auto_learning_percent(units: u32, target: u32) -> u32 {
    (auto_learning_ratio(units, target) * 100.0).round() as u32
}

fn render_base_models_row(base_models: &[String], theme: &EignaBotsTheme) -> AnyElement {
    let mut row = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_1p5()
        .mt(px(2.0))
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.muted)
                .child("Base:"),
        );

    for base_name in base_models {
        let family = BaseModelFamily::from_base_model_name(base_name);
        row = row.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .py(px(1.5))
                .rounded_full()
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.hairline_subtle)
                .child(
                    svg()
                        .path(family.icon_path())
                        .size(px(12.0))
                        .flex_shrink_0()
                        .text_color(rgb(family.accent_rgb())),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .child(base_name.clone()),
                ),
        );
    }

    row.into_any_element()
}

fn render_model_card(
    model: &ModelItem,
    bound_bots: &[&crate::api::CoWorker],
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let ratio = auto_learning_ratio(model.auto_learning_units, model.auto_learning_target);
    let percent = auto_learning_percent(model.auto_learning_units, model.auto_learning_target);
    let base_models = resolve_base_models(model);
    let mid = model.id.clone();
    let first_bound_bot_id = bound_bots.first().map(|b| b.id.clone());
    let bound_count = bound_bots.len();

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
        .border_color(if bound_count > 0 {
            theme.line_strong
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
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            svg()
                                                .path(EIGNA_MARK_ICON_PATH)
                                                .size(px(14.0))
                                                .flex_shrink_0()
                                                .text_color(theme.ink),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(14.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(model.name.clone()),
                                        ),
                                )
                                .when(is_ncm_model(model), |row| {
                                    row.child(render_metallic_badge_static(
                                        SharedString::from(format!("model-ncm-badge-{}", model.id)),
                                        metallic_spec_for_ncm(theme.mode),
                                        PlanBadgeSize::Compact,
                                        PlanBadgeHoverState::default(),
                                    ))
                                })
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
                        .when(!base_models.is_empty(), |el| {
                            el.child(render_base_models_row(&base_models, theme))
                        })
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
                        .when_some(first_bound_bot_id, |row, bot_id| {
                            let label = if bound_count == 1 {
                                "Open Bot".to_string()
                            } else {
                                format!("{bound_count} Bots")
                            };
                            row.child(
                                div()
                                    .id(SharedString::from(format!("open-model-bot-{}", model.id)))
                                    .px_2p5()
                                    .py(px(4.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(theme.sunk)
                                    .border_1()
                                    .border_color(theme.line_strong)
                                    .hover(|s| s.bg(theme.surface_3))
                                    .text_color(theme.ink)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.open_bot_workspace(&bot_id, cx);
                                    }))
                                    .child(label),
                            )
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!("create-bot-model-{}", model.id)))
                                .px_3()
                                .py(px(4.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(theme.accent)
                                .text_color(theme.accent_ink)
                                .hover(|s| s.opacity(0.92))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(move |this, _ev, window, cx| {
                                    this.open_new_bot_for_model(mid.clone(), window, cx);
                                }))
                                .child("Create Bot"),
                        ),
                ),
        )
        .when_some(model.hardware.as_ref(), |el, hw| {
            el.child(render_hardware_strip(hw, theme))
        })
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
                let bound = state.bots_bound_to_model(&m.id);
                render_model_card(m, &bound, theme, cx)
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
                    .px_2p5()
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
                    .flex()
                    .items_center()
                    .gap_1p5()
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
                    .child(crate::views::render_org_logo_badge(
                        m.logo_url(),
                        16.0,
                        if is_active {
                            theme.accent_ink
                        } else {
                            theme.ink
                        },
                        if is_active {
                            theme.accent
                        } else {
                            theme.surface
                        },
                        if is_active {
                            theme.accent_ink
                        } else {
                            theme.line
                        },
                    ))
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
                                .child(if has_eigna_auth {
                                    let syncing_models = state.status_banner.as_deref()
                                        == Some("Syncing workspace & models…");
                                    let tip_theme = *theme;
                                    let tip_label = if syncing_models {
                                        "Syncing…"
                                    } else {
                                        "Sync models"
                                    };
                                    div()
                                        .id("models-sync-eigna-btn")
                                        .w(px(34.0))
                                        .h(px(34.0))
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
                                        .into_any_element()
                                } else {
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
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.state.route = Route::Onboarding;
                                            cx.notify();
                                        }))
                                        .child("Sign in")
                                        .into_any_element()
                                })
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
                .child(render_own_model_vs_massive_context_card(state, theme, cx))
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

    #[test]
    fn create_bot_from_model_prebinds_new_bot_and_derives_specialist_identity() {
        use crate::api::EignaModelTier;
        use crate::state::{AppState, ForgeBindingChoice, Route};

        let mut state = AppState::bootstrap();
        state.models = vec![
            ModelItem {
                id: "eigna-pathology-v1".into(),
                name: "Pathology Triage v1".into(),
                kind: "pathology".into(),
                tier: EignaModelTier::Company,
                version: "v1.0".into(),
                status: "ready".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                business: None,
                variant: None,
                pack_kind: None,
                readiness: None,
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: None,
                hardware: None,
                base_models: Vec::new(),
            },
            ModelItem {
                id: "eigna-media-studio-video-v1".into(),
                name: "Video & Voice Studio".into(),
                kind: "media".into(),
                tier: EignaModelTier::Company,
                version: "v1.0".into(),
                status: "ready".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                business: None,
                variant: None,
                pack_kind: None,
                readiness: None,
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: None,
                hardware: None,
                base_models: Vec::new(),
            },
            ModelItem {
                id: "eigna-crypto-sec-v1".into(),
                name: "Crypto Guard".into(),
                kind: "security".into(),
                tier: EignaModelTier::Custom,
                version: "v1.0".into(),
                status: "ready".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                business: None,
                variant: None,
                pack_kind: None,
                readiness: None,
                missing: Vec::new(),
                serving_state: None,
                protocol_uri: None,
                capabilities: None,
                hardware: None,
                base_models: Vec::new(),
            },
        ];

        let (name, role) = state
            .open_forge_for_model("eigna-pathology-v1")
            .expect("must prebind existing model");
        assert_eq!(state.route, Route::Forge);
        assert_eq!(
            state.forge_binding_choice,
            ForgeBindingChoice::EignaPrivate {
                model_id: Some("eigna-pathology-v1".into())
            }
        );
        assert_eq!(name, "Pathology Specialist");
        assert!(role.to_ascii_lowercase().contains("pathology"));

        let (media_name, _) = AppState::suggested_bot_identity_for_model(&state.models[1]);
        assert_eq!(media_name, "Video & Voice Studio");

        let (sec_name, _) = AppState::suggested_bot_identity_for_model(&state.models[2]);
        assert_eq!(sec_name, "Cryptography & Security");

        // Creating the pre-bound Bot links it so Models shows an "Open Bot" chip.
        let created =
            crate::views::forge::forge_coworker_with_binding(&mut state, &name, &role, "");
        let bound = state.bots_bound_to_model("eigna-pathology-v1");
        assert_eq!(bound.len(), 1);
        assert_eq!(bound[0].id, created.id);
    }

    #[test]
    fn format_precision_badge_handles_fp32_bf16_fp4_and_sub_quant() {
        let mk = |precision: &str, bits: f64, quant: &str| ModelHardwareTelemetry {
            gpu_name: "NVIDIA GB10 (DGX Spark)".into(),
            machine_id: "eigna-node-spark-01".into(),
            vram_used_gb: Some(15.3),
            vram_total_gb: 128.0,
            precision: precision.into(),
            bits_per_weight: bits,
            quantization: quant.into(),
            base_models: Vec::new(),
        };

        assert_eq!(
            format_precision_badge(&mk("FP32", 32.0, "fp32")),
            "FP32 · 32-bit"
        );
        assert_eq!(
            format_precision_badge(&mk("BF16", 16.0, "bf16")),
            "BF16 · 16-bit"
        );
        assert_eq!(
            format_precision_badge(&mk("FP4", 4.0, "fp4")),
            "FP4 · 4-bit"
        );
        assert_eq!(
            format_precision_badge(&mk("Sub-Quant", 0.85, "sub-quant")),
            "Sub-Quant · 0.85-bit"
        );
        assert_eq!(
            format_precision_badge(&mk("Sub-Quant", 0.0, "sub-quant")),
            "Sub-Quant · <1-bit"
        );
    }

    #[test]
    fn vram_usage_ratio_clamps_and_handles_null_or_zero_capacity() {
        let mut hw = ModelHardwareTelemetry {
            gpu_name: "NVIDIA H200".into(),
            machine_id: "eigna-node-h200-04".into(),
            vram_used_gb: Some(42.0),
            vram_total_gb: 141.0,
            precision: "FP4".into(),
            bits_per_weight: 4.0,
            quantization: "fp4".into(),
            base_models: Vec::new(),
        };
        let ratio = vram_usage_ratio(&hw).expect("valid ratio");
        assert!((ratio - (42.0f32 / 141.0f32)).abs() < 1e-4);

        hw.vram_used_gb = Some(200.0);
        assert_eq!(vram_usage_ratio(&hw), Some(1.0));

        hw.vram_used_gb = Some(-5.0);
        assert_eq!(vram_usage_ratio(&hw), Some(0.0));

        hw.vram_used_gb = None;
        assert_eq!(vram_usage_ratio(&hw), None);

        hw.vram_used_gb = Some(10.0);
        hw.vram_total_gb = 0.0;
        assert_eq!(vram_usage_ratio(&hw), None);
    }

    #[test]
    fn parse_eigna_models_response_decodes_hardware_with_and_without_vram_used() {
        let raw = r#"{
            "object": "list",
            "data": [
                {
                    "id": "eigna-base",
                    "name": "Eigna Base",
                    "kind": "base",
                    "version": "v2.4",
                    "status": "ready",
                    "hardware": {
                        "gpu_name": "NVIDIA GB10 (DGX Spark)",
                        "machine_id": "eigna-node-spark-01",
                        "vram_used_gb": 15.3,
                        "vram_total_gb": 128.0,
                        "precision": "BF16",
                        "bits_per_weight": 16.0,
                        "quantization": "bf16"
                    }
                },
                {
                    "id": "eigna-coding-v1",
                    "name": "Eigna Coding Specialist",
                    "kind": "coding",
                    "version": "v3.1",
                    "status": "ready",
                    "hardware": {
                        "gpu_name": "NVIDIA L40S",
                        "machine_id": "eigna-pool-l40s",
                        "vram_used_gb": null,
                        "vram_total_gb": 48.0,
                        "precision": "Sub-Quant",
                        "bits_per_weight": 0.85,
                        "quantization": "sub-quant"
                    }
                }
            ]
        }"#;

        let models = crate::executor::parse_eigna_models_response(raw).expect("parse models");
        assert_eq!(models.len(), 2);

        let base_hw = models[0].hardware.as_ref().expect("base hardware");
        assert_eq!(base_hw.gpu_name, "NVIDIA GB10 (DGX Spark)");
        assert_eq!(base_hw.machine_id, "eigna-node-spark-01");
        assert_eq!(base_hw.vram_used_gb, Some(15.3));
        assert_eq!(base_hw.vram_total_gb, 128.0);
        assert_eq!(format_precision_badge(base_hw), "BF16 · 16-bit");

        let coding_hw = models[1].hardware.as_ref().expect("coding hardware");
        assert_eq!(coding_hw.gpu_name, "NVIDIA L40S");
        assert_eq!(coding_hw.vram_used_gb, None);
        assert_eq!(vram_usage_ratio(coding_hw), None);
        assert_eq!(format_precision_badge(coding_hw), "Sub-Quant · 0.85-bit");
    }
}
