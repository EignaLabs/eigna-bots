//! Pure GPUI Candlestick Chart & Interactive Change-Request Canvas rendering
//! Interactive Change-Request Canvas view.

use crate::canvas_artifacts::{
    extract_chat_artifacts, format_price, CandleChartSpec, CanvasArtifact,
};
use crate::i18n::{t, t_fmt};
use crate::theme::{ui_mono_font_family, EignaBotsTheme, ThemeMode};
use crate::views::shell::EignaBotsShell;
use gpui::{
    div, prelude::*, px, rgb, rgba, svg, AnyElement, ClipboardItem, Context, FontWeight, Rgba,
    SharedString,
};

struct ChartPalette {
    well_bg: Rgba,
    grid_line: Rgba,
    bull_body: Rgba,
    bull_text: Rgba,
    bull_bg: Rgba,
    bear_body: Rgba,
    bear_text: Rgba,
    bear_bg: Rgba,
    bid_line: Rgba,
    ask_line: Rgba,
    guard_band: Rgba,
    guard_border: Rgba,
    forecast_band: Rgba,
    forecast_border: Rgba,
    forecast_mid: Rgba,
    selected_bg: Rgba,
    selected_border: Rgba,
    crosshair: Rgba,
}

fn chart_palette(theme: &EignaBotsTheme) -> ChartPalette {
    if theme.mode == ThemeMode::Dark {
        ChartPalette {
            well_bg: rgb(0x0b0e13),
            grid_line: rgba(0xffffff12),
            bull_body: rgb(0x22c55e),
            bull_text: rgb(0x4ade80),
            bull_bg: rgba(0x22c55e22),
            bear_body: rgb(0xef4444),
            bear_text: rgb(0xf87171),
            bear_bg: rgba(0xef444422),
            bid_line: rgba(0x22c55ea8),
            ask_line: rgba(0xef4444a8),
            guard_band: rgba(0x94a3b816),
            guard_border: rgba(0x94a3b838),
            forecast_band: rgba(0x10b98122),
            forecast_border: rgba(0x34d39955),
            forecast_mid: rgb(0x34d399),
            selected_bg: rgba(0x22c55e1c),
            selected_border: rgba(0x4ade809e),
            crosshair: rgba(0xe2e8f033),
        }
    } else {
        ChartPalette {
            well_bg: theme.canvas,
            grid_line: rgba(0x0f172a14),
            bull_body: rgb(0x16a34a),
            bull_text: rgb(0x15803d),
            bull_bg: rgba(0x16a34a18),
            bear_body: rgb(0xdc2626),
            bear_text: rgb(0xb91c1c),
            bear_bg: rgba(0xdc262618),
            bid_line: rgba(0x16a34a99),
            ask_line: rgba(0xdc262699),
            guard_band: rgba(0x47556912),
            guard_border: rgba(0x4755692e),
            forecast_band: rgba(0x05966918),
            forecast_border: rgba(0x05966948),
            forecast_mid: rgb(0x059669),
            selected_bg: rgba(0x16a34a14),
            selected_border: rgba(0x16a34a88),
            crosshair: rgba(0x0f172a26),
        }
    }
}

fn price_to_y(price: f64, min_p: f64, max_p: f64, plot_h: f32) -> f32 {
    let pad = 8.0_f32;
    let usable = (plot_h - pad * 2.0).max(16.0);
    let span = (max_p - min_p).abs().max(1e-9);
    let frac = ((max_p - price) / span).clamp(0.0, 1.0) as f32;
    pad + frac * usable
}

#[allow(clippy::too_many_arguments)]
fn render_candlestick_plot(
    id_prefix: &str,
    spec: &CandleChartSpec,
    plot_h: f32,
    interactive: bool,
    selected_idx: Option<usize>,
    show_bid_ask: bool,
    show_spread_guard: bool,
    show_forecast: bool,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let pal = chart_palette(theme);
    let (min_p, max_p) = spec.price_bounds(show_bid_ask, show_forecast);
    let mid_p = (min_p + max_p) * 0.5;
    let has_forecast = show_forecast && spec.has_forecast();

    // Spread guard band centered around effective_mid() using guard_min..guard_max width
    let guard_band_coords: Option<(f32, f32)> = if show_spread_guard {
        let mid = spec.effective_mid();
        if mid > 1e-9 {
            let half_max = mid * (spec.guard_max_pct() / 200.0);
            let y_top = price_to_y(mid + half_max, min_p, max_p, plot_h);
            let y_bot = price_to_y(mid - half_max, min_p, max_p, plot_h);
            let band_h = (y_bot - y_top).max(4.0);
            Some((y_top, band_h))
        } else {
            None
        }
    } else {
        None
    };

    let bid_y = if show_bid_ask {
        spec.bid.map(|p| price_to_y(p, min_p, max_p, plot_h))
    } else {
        None
    };
    let ask_y = if show_bid_ask {
        spec.ask.map(|p| price_to_y(p, min_p, max_p, plot_h))
    } else {
        None
    };

    let candle_cols: Vec<AnyElement> = spec
        .candles
        .iter()
        .enumerate()
        .map(|(i, bar)| {
            let y_high = price_to_y(bar.high, min_p, max_p, plot_h);
            let y_low = price_to_y(bar.low, min_p, max_p, plot_h);
            let y_open = price_to_y(bar.open, min_p, max_p, plot_h);
            let y_close = price_to_y(bar.close, min_p, max_p, plot_h);
            let wick_top = y_high.min(y_low);
            let wick_h = (y_low - y_high).abs().max(2.0);
            let body_top = y_open.min(y_close);
            let body_h = (y_close - y_open).abs().max(2.5);
            let color = if bar.is_bullish() {
                pal.bull_body
            } else {
                pal.bear_body
            };
            let is_selected = interactive && selected_idx == Some(i);

            let mut col = div()
                .id(SharedString::from(format!("{id_prefix}-candle-{i}")))
                .relative()
                .flex_1()
                .min_w(px(5.0))
                .h_full()
                .when(interactive, |d| d.cursor_pointer());

            if is_selected {
                col = col
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px(0.5))
                            .right(px(0.5))
                            .rounded(px(4.0))
                            .bg(pal.selected_bg)
                            .border_1()
                            .border_color(pal.selected_border),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .justify_center()
                            .child(div().w(px(1.0)).h_full().bg(pal.crosshair)),
                    );
            }

            if interactive {
                col = col.on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.state.toggle_canvas_selected_candle(i);
                    cx.notify();
                }));
            }

            col.child(
                div().absolute().inset_0().flex().justify_center().child(
                    div()
                        .mt(px(wick_top))
                        .w(px(1.5))
                        .h(px(wick_h))
                        .rounded_full()
                        .bg(color),
                ),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .px(px(1.5))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .mt(px(body_top))
                            .w_full()
                            .max_w(px(13.0))
                            .min_w(px(3.0))
                            .h(px(body_h))
                            .rounded(px(2.0))
                            .bg(color),
                    ),
            )
            .into_any_element()
        })
        .collect();

    let forecast_rail: Option<AnyElement> = if has_forecast {
        let p90 = spec
            .forecast_p90
            .or(spec.forecast_p50)
            .unwrap_or_else(|| spec.last_close());
        let p10 = spec
            .forecast_p10
            .or(spec.forecast_p50)
            .unwrap_or_else(|| spec.last_close());
        let p50 = spec.forecast_p50.unwrap_or((p10 + p90) * 0.5);
        let y_top = price_to_y(p90.max(p10), min_p, max_p, plot_h);
        let y_bot = price_to_y(p10.min(p90), min_p, max_p, plot_h);
        let y_mid = price_to_y(p50, min_p, max_p, plot_h);
        let cone_h = (y_bot - y_top).max(4.0);
        Some(
            div()
                .relative()
                .w(px(36.0))
                .flex_shrink_0()
                .h_full()
                .border_l_1()
                .border_color(pal.grid_line)
                .child(
                    div()
                        .absolute()
                        .left(px(3.0))
                        .right(px(3.0))
                        .top(px(y_top))
                        .h(px(cone_h))
                        .rounded(px(4.0))
                        .bg(pal.forecast_band)
                        .border_1()
                        .border_color(pal.forecast_border),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(3.0))
                        .right(px(3.0))
                        .top(px(y_mid))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(pal.forecast_mid),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(4.0))
                        .top(px((y_mid - 13.0).max(2.0)))
                        .font_family(ui_mono_font_family())
                        .text_size(px(8.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(pal.forecast_mid)
                        .child("p50"),
                )
                .into_any_element(),
        )
    } else {
        None
    };

    // Time axis labels (first, middle, last)
    let first_t = spec
        .candles
        .first()
        .map(|c| c.label.clone())
        .unwrap_or_default();
    let mid_t = spec
        .candles
        .get(spec.candles.len() / 2)
        .map(|c| c.label.clone())
        .unwrap_or_default();
    let last_t = spec
        .candles
        .last()
        .map(|c| c.label.clone())
        .unwrap_or_default();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .w_full()
                .rounded(px(10.0))
                .bg(pal.well_bg)
                .border_1()
                .border_color(theme.hairline_subtle)
                .p(px(6.0))
                .flex()
                .gap_1()
                // Main plot canvas
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .h(px(plot_h))
                        .overflow_hidden()
                        // Subtle horizontal gridlines (top, mid, bottom)
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .top(px(8.0))
                                .h(px(1.0))
                                .bg(pal.grid_line),
                        )
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .top(px(plot_h * 0.5))
                                .h(px(1.0))
                                .bg(pal.grid_line),
                        )
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .top(px(plot_h - 8.0))
                                .h(px(1.0))
                                .bg(pal.grid_line),
                        )
                        // Spread Guard shaded corridor
                        .when_some(guard_band_coords, |el, (y_top, band_h)| {
                            el.child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .top(px(y_top))
                                    .h(px(band_h))
                                    .bg(pal.guard_band)
                                    .border_t_1()
                                    .border_b_1()
                                    .border_color(pal.guard_border),
                            )
                        })
                        // Ask hairline (zero text overlap over candles; exact values live in the summary strip)
                        .when_some(ask_y, |el, y| {
                            el.child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .top(px(y))
                                    .h(px(1.0))
                                    .bg(pal.ask_line),
                            )
                        })
                        // Bid hairline
                        .when_some(bid_y, |el, y| {
                            el.child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .top(px(y))
                                    .h(px(1.0))
                                    .bg(pal.bid_line),
                            )
                        })
                        // Candles + optional Forecast rail
                        .child(
                            div()
                                .relative()
                                .size_full()
                                .flex()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .h_full()
                                        .px(px(4.0))
                                        .flex()
                                        .gap(px(2.0))
                                        .children(candle_cols),
                                )
                                .when_some(forecast_rail, |row, rail| row.child(rail)),
                        ),
                )
                // Right-edge Y-axis price labels (High, Mid, Low)
                .child(
                    div()
                        .w(px(54.0))
                        .flex_shrink_0()
                        .h(px(plot_h))
                        .pl(px(4.0))
                        .border_l_1()
                        .border_color(pal.grid_line)
                        .flex()
                        .flex_col()
                        .justify_between()
                        .items_end()
                        .py(px(4.0))
                        .font_family(ui_mono_font_family())
                        .text_size(px(9.5))
                        .text_color(theme.ink_faint)
                        .child(format_price(max_p))
                        .child(format_price(mid_p))
                        .child(format_price(min_p)),
                ),
        )
        // Bottom X-axis time ticks
        .child(
            div()
                .w_full()
                .pr(px(62.0))
                .px_1()
                .flex()
                .items_center()
                .justify_between()
                .font_family(ui_mono_font_family())
                .text_size(px(9.5))
                .text_color(theme.ink_faint)
                .child(first_t)
                .child(mid_t)
                .child(last_t),
        )
        .into_any_element()
}

/// Renders a crisp inline Candlestick Chart card inside an assistant chat bubble,
/// complete with Bid/Ask/Spread summary chips and an `Open in Canvas` trigger.
pub fn render_inline_candle_card(
    msg_id: &str,
    chart_idx: usize,
    spec: &CandleChartSpec,
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let lang = shell.state.language;
    let pal = chart_palette(theme);
    let last_price = format_price(spec.last_close());
    let delta_chip = spec.change_pct().map(|pct| {
        let up = pct >= 0.0;
        let label = format!("{pct:+.2}%");
        let (bg, ink) = if up {
            (pal.bull_bg, pal.bull_text)
        } else {
            (pal.bear_bg, pal.bear_text)
        };
        (label, bg, ink)
    });

    let spread_chip = spec.effective_spread_pct().map(|sp| {
        let in_guard = spec.is_within_spread_guard().unwrap_or(true);
        let (bg, ink) = if in_guard {
            (pal.bull_bg, pal.bull_text)
        } else {
            (theme.warn_bg, theme.warn_ink)
        };
        (format!("Spread {sp:.2}%"), bg, ink)
    });

    let artifact_for_open = CanvasArtifact::Candles(spec.clone());

    div()
        .id(SharedString::from(format!(
            "inline-candle-card-{msg_id}-{chart_idx}"
        )))
        .w_full()
        .max_w(px(600.0))
        .p_3()
        .rounded(px(14.0))
        .bg(theme.surface_2)
        .border_1()
        .border_color(theme.line)
        .flex()
        .flex_col()
        .gap_2p5()
        // Header: Symbol + Timeframe + Price + Delta + Open in Canvas
        .child(
            div()
                .w_full()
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
                        .gap_1p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(spec.symbol.clone()),
                        )
                        .child(
                            div()
                                .px_1p5()
                                .py(px(1.5))
                                .rounded(px(6.0))
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.hairline_subtle)
                                .font_family(ui_mono_font_family())
                                .text_size(px(10.0))
                                .text_color(theme.muted)
                                .child(spec.timeframe.clone()),
                        )
                        .child(
                            div()
                                .pl_1()
                                .font_family(ui_mono_font_family())
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(last_price),
                        )
                        .when_some(delta_chip, |row, (label, bg, ink)| {
                            row.child(
                                div()
                                    .px_1p5()
                                    .py(px(1.5))
                                    .rounded(px(6.0))
                                    .bg(bg)
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ink)
                                    .child(label),
                            )
                        }),
                )
                .child(
                    div()
                        .id(SharedString::from(format!(
                            "open-candle-canvas-{msg_id}-{chart_idx}"
                        )))
                        .px_2p5()
                        .py(px(4.5))
                        .rounded(px(8.0))
                        .cursor_pointer()
                        .bg(theme.surface_1)
                        .border_1()
                        .border_color(theme.line_strong)
                        .hover(|s| s.bg(theme.surface_3))
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.open_artifact_in_canvas(artifact_for_open.clone(), cx);
                        }))
                        .child(
                            svg()
                                .path("icons/maximize-2.svg")
                                .size(px(11.5))
                                .text_color(theme.ink),
                        )
                        .child(t(lang, "canvas.openInCanvas")),
                ),
        )
        // Optional Spread / Bid / Ask / Skew meta strip
        .when(
            spread_chip.is_some()
                || spec.bid.is_some()
                || spec.ask.is_some()
                || spec.skew_bps.is_some(),
            |card| {
                card.child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_1p5()
                        .when_some(spread_chip, |row, (label, bg, ink)| {
                            row.child(
                                div()
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .bg(bg)
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ink)
                                    .child(label),
                            )
                        })
                        .when_some(spec.bid, |row, bid| {
                            row.child(
                                div()
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .bg(theme.sunk)
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(10.0))
                                    .text_color(theme.soft)
                                    .child(format!("Bid {}", format_price(bid))),
                            )
                        })
                        .when_some(spec.ask, |row, ask| {
                            row.child(
                                div()
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .bg(theme.sunk)
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(10.0))
                                    .text_color(theme.soft)
                                    .child(format!("Ask {}", format_price(ask))),
                            )
                        })
                        .when_some(spec.skew_bps, |row, skew| {
                            row.child(
                                div()
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .bg(theme.sunk)
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(10.0))
                                    .text_color(theme.muted)
                                    .child(format!("Skew {skew:+.1} bps")),
                            )
                        }),
                )
            },
        )
        // Native GPUI candlestick plot
        .child(render_candlestick_plot(
            &format!("chat-{msg_id}-{chart_idx}"),
            spec,
            148.0,
            false,
            None,
            true,
            true,
            true,
            theme,
            cx,
        ))
        .into_any_element()
}

/// Renders compact `Open in Canvas` chips for strategy JSON, code, or document artifacts in chat.
pub fn render_inline_document_canvas_strip(
    msg_id: &str,
    docs: &[CanvasArtifact],
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let lang = shell.state.language;
    let chips: Vec<AnyElement> = docs
        .iter()
        .enumerate()
        .map(|(doc_idx, doc)| {
            let doc_clone = doc.clone();
            let title = doc.title();
            let lang_badge = match doc {
                CanvasArtifact::Document { language, .. } => language.clone(),
                CanvasArtifact::Candles(_) => None,
            };
            div()
                .id(SharedString::from(format!(
                    "open-doc-canvas-{msg_id}-{doc_idx}"
                )))
                .px_2p5()
                .py(px(5.0))
                .rounded(px(9.0))
                .cursor_pointer()
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.line)
                .hover(|s| s.border_color(theme.line_strong).bg(theme.surface_3))
                .flex()
                .items_center()
                .gap_2()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.open_artifact_in_canvas(doc_clone.clone(), cx);
                }))
                .child(
                    svg()
                        .path("icons/maximize-2.svg")
                        .size(px(12.0))
                        .text_color(theme.ink),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink)
                        .child(title),
                )
                .when_some(lang_badge, |row, l| {
                    row.child(
                        div()
                            .px_1p5()
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(theme.sunk)
                            .font_family(ui_mono_font_family())
                            .text_size(px(9.5))
                            .text_color(theme.muted)
                            .child(l),
                    )
                })
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.info_ink)
                        .child(t(lang, "canvas.openInCanvas")),
                )
                .into_any_element()
        })
        .collect();

    div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_2()
        .children(chips)
        .into_any_element()
}

fn render_toggle_chip(
    id: &str,
    label: &str,
    active: bool,
    theme: &EignaBotsTheme,
    on_click: impl Fn(&mut EignaBotsShell, &mut Context<EignaBotsShell>) + 'static,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    div()
        .id(SharedString::from(id.to_string()))
        .px_2p5()
        .py(px(4.0))
        .rounded_full()
        .cursor_pointer()
        .bg(if active {
            theme.accent
        } else {
            theme.surface_1
        })
        .border_1()
        .border_color(if active {
            theme.accent
        } else {
            theme.line_strong
        })
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active { theme.accent_ink } else { theme.soft })
        .hover(|s| if active { s } else { s.text_color(theme.ink) })
        .on_click(cx.listener(move |this, _ev, _window, cx| {
            on_click(this, cx);
        }))
        .child(label.to_string())
        .into_any_element()
}

/// Renders the interactive Change-Request Canvas panel inside the right-hand Bot inspector.
pub fn render_canvas_panel(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let lang = state.language;
    let pal = chart_palette(theme);

    let show_second_brain = state.secretary_canvas_mode
        || (state.active_canvas_artifact.is_none()
            && (state.is_active_bot_secretary() || !state.secretary_graph.is_empty()));
    if show_second_brain {
        return render_secretary_second_brain_canvas(shell, theme, cx);
    }

    let Some(artifact) = state.active_canvas_artifact.as_ref() else {
        let conv_id = state.selected_conversation_id.clone();
        let latest_in_chat = state
            .messages_for(&conv_id)
            .iter()
            .rev()
            .filter(|m| m.role == "assistant")
            .find_map(|m| extract_chat_artifacts(&m.content).primary_artifact());

        return div()
            .w_full()
            .p_4()
            .rounded(px(14.0))
            .bg(theme.surface_2)
            .border_1()
            .border_color(theme.hairline_subtle)
            .flex()
            .flex_col()
            .items_start()
            .gap_2p5()
            .child(
                div()
                    .size(px(30.0))
                    .rounded(px(9.0))
                    .bg(theme.surface_1)
                    .border_1()
                    .border_color(theme.line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .path("icons/maximize-2.svg")
                            .size(px(14.0))
                            .text_color(theme.ink),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.ink)
                    .child(t(lang, "canvas.emptyTitle")),
            )
            .child(
                div()
                    .text_xs()
                    .line_height(px(17.5))
                    .text_color(theme.soft)
                    .child(t(lang, "canvas.emptyBody")),
            )
            .when_some(latest_in_chat, |card, latest_art| {
                card.child(
                    div()
                        .id("canvas-load-latest")
                        .mt_1()
                        .px_3()
                        .py(px(6.0))
                        .rounded(px(9.0))
                        .cursor_pointer()
                        .bg(theme.accent)
                        .text_color(theme.accent_ink)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.open_artifact_in_canvas(latest_art.clone(), cx);
                        }))
                        .child(t(lang, "canvas.loadLatest")),
                )
            })
            .child(
                div()
                    .id("canvas-open-second-brain")
                    .mt_1()
                    .px_3()
                    .py(px(6.0))
                    .rounded(px(9.0))
                    .cursor_pointer()
                    .bg(theme.surface_1)
                    .border_1()
                    .border_color(theme.line)
                    .text_color(theme.ink)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.state.secretary_canvas_mode = true;
                        cx.notify();
                    }))
                    .child("Open Second-Brain & Relationship Map"),
            )
            .into_any_element();
    };

    let title = artifact.title();
    let rev_label = t_fmt(
        lang,
        "canvas.revision",
        &[("rev", &state.canvas_revision.max(1).to_string())],
    );

    let header = div()
        .w_full()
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
                .gap_1p5()
                .child(
                    svg()
                        .path("icons/maximize-2.svg")
                        .size(px(13.0))
                        .flex_shrink_0()
                        .text_color(theme.ink),
                )
                .child(
                    div()
                        .truncate()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child(title),
                )
                .child(
                    div()
                        .px_1p5()
                        .py(px(1.5))
                        .rounded_full()
                        .bg(theme.info_bg)
                        .font_family(ui_mono_font_family())
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.info_ink)
                        .child(rev_label),
                ),
        )
        .child(
            div()
                .id("canvas-panel-close")
                .size(px(24.0))
                .rounded(px(7.0))
                .cursor_pointer()
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.line)
                .hover(|s| s.bg(theme.surface_3))
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.state.close_canvas();
                    cx.notify();
                }))
                .child(
                    svg()
                        .path("icons/x.svg")
                        .size(px(12.0))
                        .text_color(theme.muted),
                ),
        );

    let body_section: AnyElement = match artifact {
        CanvasArtifact::Candles(spec) => {
            let show_bid_ask = state.canvas_show_bid_ask;
            let show_spread_guard = state.canvas_show_spread_guard;
            let show_forecast = state.canvas_show_forecast;
            let selected_candle = state
                .canvas_selected_candle
                .filter(|&idx| idx < spec.candles.len());

            let toggles = div()
                .w_full()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_1p5()
                .child(render_toggle_chip(
                    "canvas-toggle-guard",
                    t(lang, "canvas.spreadGuard"),
                    show_spread_guard,
                    theme,
                    |this, cx| {
                        this.state.canvas_show_spread_guard = !this.state.canvas_show_spread_guard;
                        cx.notify();
                    },
                    cx,
                ))
                .child(render_toggle_chip(
                    "canvas-toggle-forecast",
                    t(lang, "canvas.forecast"),
                    show_forecast,
                    theme,
                    |this, cx| {
                        this.state.canvas_show_forecast = !this.state.canvas_show_forecast;
                        cx.notify();
                    },
                    cx,
                ))
                .child(render_toggle_chip(
                    "canvas-toggle-bid-ask",
                    t(lang, "canvas.bidAsk"),
                    show_bid_ask,
                    theme,
                    |this, cx| {
                        this.state.canvas_show_bid_ask = !this.state.canvas_show_bid_ask;
                        cx.notify();
                    },
                    cx,
                ));

            let delta_badge = spec.change_pct().map(|pct| {
                let (bg, ink) = if pct >= 0.0 {
                    (pal.bull_bg, pal.bull_text)
                } else {
                    (pal.bear_bg, pal.bear_text)
                };
                (format!("{pct:+.2}%"), bg, ink)
            });

            let spread_badge = spec.effective_spread_pct().map(|sp| {
                let in_guard = spec.is_within_spread_guard().unwrap_or(true);
                let (bg, ink, status) = if in_guard {
                    (pal.bull_bg, pal.bull_text, t(lang, "canvas.inGuard"))
                } else {
                    (theme.warn_bg, theme.warn_ink, t(lang, "canvas.outOfGuard"))
                };
                (
                    format!(
                        "{sp:.2}% · {:.1}%–{:.1}% · {status}",
                        spec.guard_min_pct(),
                        spec.guard_max_pct()
                    ),
                    bg,
                    ink,
                )
            });

            let active_bar = selected_candle
                .and_then(|i| spec.candles.get(i))
                .or_else(|| spec.candles.last());

            let readout_bar = div()
                .w_full()
                .px_2p5()
                .py(px(6.0))
                .rounded(px(9.0))
                .bg(theme.surface_1)
                .border_1()
                .border_color(if selected_candle.is_some() {
                    pal.selected_border
                } else {
                    theme.hairline_subtle
                })
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .when_some(active_bar, |row, bar| {
                    let bar_color = if bar.is_bullish() {
                        pal.bull_text
                    } else {
                        pal.bear_text
                    };
                    row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_x_2()
                            .gap_y_0p5()
                            .font_family(ui_mono_font_family())
                            .text_size(px(10.0))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child(bar.label.clone()),
                            )
                            .child(
                                div()
                                    .text_color(theme.soft)
                                    .child(format!("O {}", format_price(bar.open))),
                            )
                            .child(
                                div()
                                    .text_color(theme.soft)
                                    .child(format!("H {}", format_price(bar.high))),
                            )
                            .child(
                                div()
                                    .text_color(theme.soft)
                                    .child(format!("L {}", format_price(bar.low))),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(bar_color)
                                    .child(format!("C {}", format_price(bar.close))),
                            ),
                    )
                })
                .child(if selected_candle.is_some() {
                    div()
                        .id("canvas-clear-candle-focus")
                        .px_1p5()
                        .py(px(1.0))
                        .rounded(px(5.0))
                        .cursor_pointer()
                        .bg(theme.sunk)
                        .text_size(px(9.5))
                        .text_color(theme.muted)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.state.canvas_selected_candle = None;
                            cx.notify();
                        }))
                        .child("×")
                        .into_any_element()
                } else {
                    div()
                        .text_size(px(9.5))
                        .text_color(theme.ink_faint)
                        .child(t(lang, "canvas.tapCandleHint"))
                        .into_any_element()
                });

            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(toggles)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_1()
                        .child(
                            div()
                                .font_family(ui_mono_font_family())
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(format_price(spec.last_close())),
                        )
                        .when_some(delta_badge, |row, (label, bg, ink)| {
                            row.child(
                                div()
                                    .px_1p5()
                                    .py(px(1.0))
                                    .rounded(px(5.0))
                                    .bg(bg)
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ink)
                                    .child(label),
                            )
                        })
                        .when_some(spread_badge, |row, (label, bg, ink)| {
                            row.child(
                                div()
                                    .px_1p5()
                                    .py(px(1.0))
                                    .rounded_full()
                                    .bg(bg)
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(9.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ink)
                                    .child(label),
                            )
                        })
                        .when_some(spec.bid, |row, bid| {
                            row.child(
                                div()
                                    .px_1p5()
                                    .py(px(1.0))
                                    .rounded_full()
                                    .bg(pal.bull_bg)
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(9.0))
                                    .text_color(pal.bull_text)
                                    .child(format!("B {}", format_price(bid))),
                            )
                        })
                        .when_some(spec.ask, |row, ask| {
                            row.child(
                                div()
                                    .px_1p5()
                                    .py(px(1.0))
                                    .rounded_full()
                                    .bg(pal.bear_bg)
                                    .font_family(ui_mono_font_family())
                                    .text_size(px(9.0))
                                    .text_color(pal.bear_text)
                                    .child(format!("A {}", format_price(ask))),
                            )
                        }),
                )
                .child(render_candlestick_plot(
                    "panel-canvas",
                    spec,
                    128.0,
                    true,
                    selected_candle,
                    show_bid_ask,
                    show_spread_guard,
                    show_forecast,
                    theme,
                    cx,
                ))
                .child(readout_bar)
                .into_any_element()
        }
        CanvasArtifact::Document { language, body, .. } => {
            let body_for_copy = body.clone();
            let selected_line = state.canvas_selected_line;
            let lines_rows: Vec<AnyElement> = body
                .lines()
                .enumerate()
                .take(160)
                .map(|(line_idx, line_text)| {
                    let focused = selected_line == Some(line_idx);
                    div()
                        .id(SharedString::from(format!("canvas-doc-line-{line_idx}")))
                        .w_full()
                        .px_2()
                        .py(px(2.0))
                        .rounded(px(5.0))
                        .cursor_pointer()
                        .bg(if focused {
                            theme.info_bg
                        } else {
                            rgba(0x00000000)
                        })
                        .hover(|s| if focused { s } else { s.bg(theme.surface_1) })
                        .flex()
                        .items_start()
                        .gap_2()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.state.toggle_canvas_selected_line(line_idx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(24.0))
                                .flex_shrink_0()
                                .font_family(ui_mono_font_family())
                                .text_size(px(10.0))
                                .text_color(theme.ink_faint)
                                .child(format!("{:>2}", line_idx + 1)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_family(ui_mono_font_family())
                                .text_size(px(11.0))
                                .line_height(px(16.0))
                                .text_color(if focused { theme.info_ink } else { theme.ink })
                                .child(if line_text.is_empty() {
                                    " ".to_string()
                                } else {
                                    line_text.to_string()
                                }),
                        )
                        .into_any_element()
                })
                .collect();

            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .when_some(language.as_ref(), |row, l| {
                                    row.child(
                                        div()
                                            .px_2()
                                            .py(px(2.0))
                                            .rounded(px(6.0))
                                            .bg(theme.sunk)
                                            .font_family(ui_mono_font_family())
                                            .text_size(px(10.0))
                                            .text_color(theme.muted)
                                            .child(l.clone()),
                                    )
                                })
                                .child(
                                    div().text_size(px(10.0)).text_color(theme.ink_faint).child(
                                        if let Some(l) = selected_line {
                                            t_fmt(
                                                lang,
                                                "canvas.focusedLine",
                                                &[("line", &(l + 1).to_string())],
                                            )
                                        } else {
                                            t(lang, "canvas.tapLineHint").to_string()
                                        },
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .id("canvas-copy-doc")
                                .px_2()
                                .py(px(3.0))
                                .rounded(px(7.0))
                                .cursor_pointer()
                                .bg(theme.surface_1)
                                .border_1()
                                .border_color(theme.line)
                                .hover(|s| s.bg(theme.surface_3))
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        body_for_copy.clone(),
                                    ));
                                    this.state.status_banner =
                                        Some(t(lang, "canvas.copied").to_string());
                                    cx.notify();
                                }))
                                .child(t(lang, "canvas.copy")),
                        ),
                )
                .child(
                    div()
                        .id("canvas-doc-scroll")
                        .w_full()
                        .max_h(px(290.0))
                        .overflow_y_scroll()
                        .p_2()
                        .rounded(px(10.0))
                        .bg(pal.well_bg)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .children(lines_rows),
                )
                .into_any_element()
        }
    };

    // Quick 1-click change chips tailored to artifact kind
    let quick_chips: Vec<(&str, &str)> = if artifact.is_candles() {
        vec![
            (
                t(lang, "canvas.chipTightenSpread"),
                "Tighten spread toward 1.8% inside the 1.0%–5.0% Spread Guard.",
            ),
            (
                t(lang, "canvas.chipWidenOffHours"),
                "Widen off-hours spread and risk buffer while staying within the guard.",
            ),
            (
                t(lang, "canvas.chipAdjustSkew"),
                "Adjust inventory skew based on recent momentum and mid reference.",
            ),
            (
                t(lang, "canvas.chipSwitchTimeframe"),
                "Switch timeframe to 1h candles and refresh the forecast cone.",
            ),
        ]
    } else {
        vec![
            (
                t(lang, "canvas.chipSimplify"),
                "Simplify this configuration while preserving all essential fields.",
            ),
            (
                t(lang, "canvas.chipAddRiskChecks"),
                "Add explicit spread guard and risk limit checks.",
            ),
            (
                t(lang, "canvas.chipExplainDiff"),
                "Summarize the key parameters and highlight any risk edge cases.",
            ),
        ]
    };

    let quick_chip_elements: Vec<AnyElement> = quick_chips
        .into_iter()
        .enumerate()
        .map(|(idx, (chip_label, prompt_text))| {
            let prompt_owned = prompt_text.to_string();
            div()
                .id(SharedString::from(format!("canvas-quick-chip-{idx}")))
                .px_2()
                .py(px(3.5))
                .rounded_full()
                .cursor_pointer()
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.line)
                .hover(|s| s.border_color(theme.line_strong).bg(theme.surface_3))
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.soft)
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.submit_canvas_change_with_instruction(prompt_owned.clone(), cx);
                }))
                .child(chip_label.to_string())
                .into_any_element()
        })
        .collect();

    // Change-request footer
    let change_footer = div()
        .w_full()
        .pt_2()
        .border_t_1()
        .border_color(theme.hairline_subtle)
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_1p5()
                .children(quick_chip_elements),
        )
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(shell.canvas_change_input.clone()),
                )
                .child(
                    div()
                        .id("canvas-request-change-btn")
                        .flex_shrink_0()
                        .px_2p5()
                        .py(px(6.5))
                        .rounded(px(9.0))
                        .cursor_pointer()
                        .bg(theme.accent)
                        .text_color(theme.accent_ink)
                        .flex()
                        .items_center()
                        .gap_1()
                        .whitespace_nowrap()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.submit_canvas_change_request(cx);
                        }))
                        .child(t(lang, "canvas.requestChange")),
                ),
        );

    div()
        .w_full()
        .p_2p5()
        .rounded(px(14.0))
        .bg(theme.surface_2)
        .border_1()
        .border_color(theme.line)
        .flex()
        .flex_col()
        .gap_2()
        .child(header)
        .child(body_section)
        .child(change_footer)
        .into_any_element()
}

fn category_accent(cat: crate::secretary_graph::ContactCategory, theme: &EignaBotsTheme) -> Rgba {
    let dark = theme.mode == ThemeMode::Dark;
    match cat {
        crate::secretary_graph::ContactCategory::Investor => {
            if dark {
                rgb(0x60a5fa)
            } else {
                rgb(0x2563eb)
            }
        }
        crate::secretary_graph::ContactCategory::Client => {
            if dark {
                rgb(0x34d399)
            } else {
                rgb(0x059669)
            }
        }
        crate::secretary_graph::ContactCategory::Team => {
            if dark {
                rgb(0xc084fc)
            } else {
                rgb(0x7c3aed)
            }
        }
        crate::secretary_graph::ContactCategory::Partner => {
            if dark {
                rgb(0xfbbf24)
            } else {
                rgb(0xd97706)
            }
        }
        crate::secretary_graph::ContactCategory::Other => theme.soft,
    }
}

/// Renders the Secretary Bot Visual Contact & Relationship Map, Mandatory Telegram Full-History
/// Scanner (with live progress bar), LinkedIn `Connections.csv` Cross-Mapper, Granola-style
/// Call Listener & Notetaker, and Second-Brain Tasks Dashboard.
pub fn render_secretary_second_brain_canvas(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    use crate::secretary_graph::ContactCategory;

    let state = &shell.state;
    let graph = &state.secretary_graph;
    let telegram_paired = state.is_telegram_paired(&state.selected_coworker_id);
    let scan = &state.secretary_telegram_scan;
    let dark = theme.mode == ThemeMode::Dark;
    let well_bg = if dark { rgb(0x0b0e13) } else { theme.canvas };
    let rec_red = if dark { rgb(0xf87171) } else { rgb(0xdc2626) };
    let rec_bg = if dark {
        rgba(0xef444424)
    } else {
        rgba(0xdc262616)
    };
    let amber = if dark { rgb(0xfbbf24) } else { rgb(0xb45309) };
    let amber_bg = if dark {
        rgba(0xf59e0b22)
    } else {
        rgba(0xd9770616)
    };
    let green = if dark { rgb(0x4ade80) } else { rgb(0x15803d) };
    let green_bg = if dark {
        rgba(0x22c55e22)
    } else {
        rgba(0x16a34a16)
    };

    // 1. Header + Granola-style Call Listener button
    let call_btn_label = if state.secretary_call_summarizing {
        "Summarizing..."
    } else if state.secretary_call_recording {
        "Stop & Summarize"
    } else {
        "Listen to call"
    };

    let header =
        div()
            .w_full()
            .flex()
            .flex_wrap()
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
                            .size(px(26.0))
                            .rounded(px(8.0))
                            .bg(theme.surface_1)
                            .border_1()
                            .border_color(theme.line)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path("icons/sparkles.svg")
                                    .size(px(13.0))
                                    .text_color(theme.ink),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.ink)
                                    .child("Second Brain · Relationship Map"),
                            )
                            .child(div().text_size(px(10.5)).text_color(theme.soft).child(
                                format!(
                                    "{} contacts · {} open tasks · {} call notes",
                                    graph.contacts.len(),
                                    graph.open_task_count(),
                                    graph.call_notes.len()
                                ),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .when_some(
                        state.secretary_detected_call_app.clone(),
                        |row, app_name| {
                            row.child(
                                div()
                                    .px_2()
                                    .py(px(3.0))
                                    .rounded_full()
                                    .bg(green_bg)
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(green)
                                    .child(format!("● {app_name}")),
                            )
                        },
                    )
                    .child(
                        div()
                            .id("secretary-call-listen-btn")
                            .px_2p5()
                            .py(px(5.0))
                            .rounded(px(8.0))
                            .cursor_pointer()
                            .bg(if state.secretary_call_recording {
                                rec_bg
                            } else {
                                theme.accent
                            })
                            .border_1()
                            .border_color(if state.secretary_call_recording {
                                rec_red
                            } else {
                                theme.accent
                            })
                            .text_color(if state.secretary_call_recording {
                                rec_red
                            } else {
                                theme.accent_ink
                            })
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.trigger_secretary_call_listen(cx);
                            }))
                            .child(
                                svg()
                                    .path(if state.secretary_call_recording {
                                        "icons/audio-lines.svg"
                                    } else {
                                        "icons/mic.svg"
                                    })
                                    .size(px(12.0))
                                    .text_color(if state.secretary_call_recording {
                                        rec_red
                                    } else {
                                        theme.accent_ink
                                    }),
                            )
                            .child(call_btn_label),
                    ),
            );

    // 2. Telegram Gate + Full-History Scanner & LinkedIn Connections.csv Bar
    let telegram_btn_label = if !telegram_paired {
        "Pair Telegram to Scan History"
    } else if scan.running {
        "Scanning Telegram..."
    } else {
        "Scan Full Telegram History"
    };

    let actions_bar = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_1p5()
        .child(
            div()
                .id("secretary-telegram-scan-btn")
                .px_2p5()
                .py(px(5.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .bg(theme.surface_1)
                .border_1()
                .border_color(if telegram_paired { theme.line } else { amber })
                .flex()
                .items_center()
                .gap_1p5()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.ink)
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.trigger_secretary_telegram_scan(cx);
                }))
                .child(
                    svg()
                        .path(if telegram_paired {
                            "icons/plugin-telegram.svg"
                        } else {
                            "icons/lock.svg"
                        })
                        .size(px(12.0))
                        .text_color(if telegram_paired { theme.ink } else { amber }),
                )
                .child(telegram_btn_label),
        )
        .child(
            div()
                .id("secretary-linkedin-import-btn")
                .px_2p5()
                .py(px(5.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.line)
                .flex()
                .items_center()
                .gap_1p5()
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.ink)
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.trigger_secretary_linkedin_import(cx);
                }))
                .child(
                    svg()
                        .path("icons/globe.svg")
                        .size(px(12.0))
                        .text_color(theme.soft),
                )
                .child("Import LinkedIn Connections.csv"),
        );

    // Live Telegram scan progress bar
    let progress_bar = if scan.running || scan.scanned_chats > 0 {
        let pct = scan.progress_percent();
        let frac = scan.progress_fraction();
        Some(
            div()
                .w_full()
                .p_2()
                .rounded(px(10.0))
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.hairline_subtle)
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .text_size(px(10.5))
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child(if scan.running {
                                    "Telegram History Scan"
                                } else {
                                    "Telegram History Synced"
                                }),
                        )
                        .child(
                            div()
                                .font_family(ui_mono_font_family())
                                .text_size(px(10.0))
                                .text_color(theme.soft)
                                .child(format!(
                                    "{}/{} · {} msgs · {}%",
                                    scan.scanned_chats,
                                    scan.total_chats.max(scan.scanned_chats),
                                    scan.scanned_messages,
                                    pct
                                )),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(6.0))
                        .rounded_full()
                        .bg(well_bg)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative(frac))
                                .rounded_full()
                                .bg(theme.accent),
                        ),
                ),
        )
    } else {
        None
    };

    // 3. Visual Contact & Relationship Map (Clustered Node Map)
    let filter_pills = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .child({
            let active = state.secretary_selected_category.is_none();
            div()
                .id("sec-filter-all")
                .px_2()
                .py(px(3.0))
                .rounded_full()
                .cursor_pointer()
                .bg(if active {
                    theme.accent
                } else {
                    theme.surface_1
                })
                .text_color(if active { theme.accent_ink } else { theme.soft })
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.select_secretary_category(None, cx);
                }))
                .child(format!("All ({})", graph.contacts.len()))
        })
        .children(ContactCategory::CLUSTERS.iter().copied().map(|cat| {
            let count = graph.contacts.iter().filter(|c| c.category == cat).count();
            let active = state.secretary_selected_category == Some(cat);
            let dot_col = category_accent(cat, theme);
            div()
                .id(SharedString::from(format!("sec-filter-{}", cat.label())))
                .px_2()
                .py(px(3.0))
                .rounded_full()
                .cursor_pointer()
                .bg(if active {
                    theme.accent
                } else {
                    theme.surface_1
                })
                .text_color(if active { theme.accent_ink } else { theme.soft })
                .flex()
                .items_center()
                .gap_1()
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.select_secretary_category(Some(cat), cx);
                }))
                .child(div().size(px(6.0)).rounded_full().bg(dot_col))
                .child(format!("{} ({count})", cat.label()))
        }));

    let visible_clusters: Vec<ContactCategory> = match state.secretary_selected_category {
        Some(cat) => vec![cat],
        None => ContactCategory::CLUSTERS.to_vec(),
    };

    let cluster_cards: Vec<AnyElement> = visible_clusters
        .into_iter()
        .map(|cat| {
            let accent = category_accent(cat, theme);
            let nodes: Vec<&crate::secretary_graph::ContactNode> = graph
                .contacts
                .iter()
                .filter(|c| c.category == cat)
                .collect();

            div()
                .flex_1()
                .min_w(px(210.0))
                .p_2p5()
                .rounded(px(11.0))
                .bg(well_bg)
                .border_1()
                .border_color(theme.hairline_subtle)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(div().size(px(7.0)).rounded_full().bg(accent))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(cat.label()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_family(ui_mono_font_family())
                                .text_color(theme.soft)
                                .child(format!("{} nodes", nodes.len())),
                        ),
                )
                .child(if nodes.is_empty() {
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.soft)
                        .child("No contacts in this cluster yet.")
                        .into_any_element()
                } else {
                    div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .gap_1p5()
                        .children(nodes.into_iter().map(|node| {
                            let selected = state.secretary_selected_contact_id.as_deref()
                                == Some(node.id.as_str());
                            let node_id = node.id.clone();
                            let company_sub = node.company.clone().unwrap_or_default();
                            div()
                                .id(SharedString::from(format!("sec-node-{}", node.id)))
                                .px_2()
                                .py(px(5.0))
                                .rounded(px(9.0))
                                .cursor_pointer()
                                .bg(if selected {
                                    theme.surface_2
                                } else {
                                    theme.surface_1
                                })
                                .border_1()
                                .border_color(if selected { accent } else { theme.line })
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    let next =
                                        if this.state.secretary_selected_contact_id.as_deref()
                                            == Some(node_id.as_str())
                                        {
                                            None
                                        } else {
                                            Some(node_id.clone())
                                        };
                                    this.select_secretary_contact(next, cx);
                                }))
                                .child(
                                    div()
                                        .size(px(22.0))
                                        .rounded_full()
                                        .bg(accent)
                                        .text_color(rgb(0xffffff))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::BOLD)
                                        .child(node.initials()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.ink)
                                                        .child(node.name.clone()),
                                                )
                                                .when(node.career_changed, |r| {
                                                    r.child(
                                                        div()
                                                            .px_1()
                                                            .rounded_full()
                                                            .bg(amber_bg)
                                                            .text_size(px(8.5))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(amber)
                                                            .child("NEW ROLE"),
                                                    )
                                                }),
                                        )
                                        .when(!company_sub.is_empty(), |col| {
                                            col.child(
                                                div()
                                                    .text_size(px(9.5))
                                                    .text_color(theme.soft)
                                                    .child(format!(
                                                        "{company_sub} · {} msgs",
                                                        node.message_count
                                                    )),
                                            )
                                        }),
                                )
                        }))
                        .into_any_element()
                })
                .into_any_element()
        })
        .collect();

    // Selected contact detail card
    let selected_contact_card = state
        .secretary_selected_contact_id
        .as_deref()
        .and_then(|cid| graph.contacts.iter().find(|c| c.id == cid))
        .map(|contact| {
            let accent = category_accent(contact.category, theme);
            div()
                .w_full()
                .p_3()
                .rounded(px(11.0))
                .bg(theme.surface_1)
                .border_1()
                .border_color(accent)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .w_full()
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
                                        .size(px(28.0))
                                        .rounded_full()
                                        .bg(accent)
                                        .text_color(rgb(0xffffff))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .child(contact.initials()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(contact.name.clone()),
                                        )
                                        .child(
                                            div().text_size(px(10.5)).text_color(theme.soft).child(
                                                format!(
                                                    "{} @ {}",
                                                    contact.role.as_deref().unwrap_or("Contact"),
                                                    contact
                                                        .company
                                                        .as_deref()
                                                        .unwrap_or("Independent")
                                                ),
                                            ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .when_some(contact.telegram_handle.clone(), |r, handle| {
                                    r.child(
                                        div()
                                            .px_1p5()
                                            .py(px(2.0))
                                            .rounded(px(6.0))
                                            .bg(theme.surface_2)
                                            .font_family(ui_mono_font_family())
                                            .text_size(px(10.0))
                                            .text_color(theme.soft)
                                            .child(handle),
                                    )
                                })
                                .when_some(contact.last_contact_iso.clone(), |r, date| {
                                    r.child(div().text_size(px(10.0)).text_color(theme.soft).child(
                                        format!(
                                            "{} · {date}",
                                            contact.last_channel.as_deref().unwrap_or("Telegram")
                                        ),
                                    ))
                                }),
                        ),
                )
                .when_some(contact.previous_company.clone(), |card, prev_co| {
                    card.child(
                        div()
                            .px_2()
                            .py(px(4.0))
                            .rounded(px(7.0))
                            .bg(amber_bg)
                            .text_size(px(10.5))
                            .text_color(amber)
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!(
                                "Career move detected via LinkedIn: {prev_co} → {}",
                                contact.company.as_deref().unwrap_or("Current")
                            )),
                    )
                })
                .when(!contact.summary.is_empty(), |card| {
                    card.child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(16.0))
                            .text_color(theme.ink)
                            .child(contact.summary.clone()),
                    )
                })
                .when(!contact.open_followups.is_empty(), |card| {
                    card.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.soft)
                                    .child("FORGOTTEN FOLLOW-UPS"),
                            )
                            .children(contact.open_followups.iter().map(|fu| {
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme.ink)
                                    .child(format!("• {fu}"))
                            })),
                    )
                })
        });

    // 4. Second-Brain Tasks & Ideas Dashboard
    let tasks_section = div()
        .w_full()
        .p_2p5()
        .rounded(px(11.0))
        .bg(theme.surface_1)
        .border_1()
        .border_color(theme.hairline_subtle)
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child("Second-Brain Tasks & Follow-Ups"),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_family(ui_mono_font_family())
                        .text_color(theme.soft)
                        .child(format!("{} open", graph.open_task_count())),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px_2()
                        .py(px(2.0))
                        .rounded(px(8.0))
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .child(shell.secretary_task_input.clone()),
                )
                .child(
                    div()
                        .id("secretary-add-task-btn")
                        .px_2p5()
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .cursor_pointer()
                        .bg(theme.accent)
                        .text_color(theme.accent_ink)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.add_secretary_quick_task(cx);
                        }))
                        .child("Add"),
                ),
        )
        .children(graph.tasks.iter().take(8).map(|task| {
            let tid = task.id.clone();
            let done = task.done;
            div()
                .id(SharedString::from(format!("sec-task-{}", task.id)))
                .w_full()
                .px_2()
                .py(px(5.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .bg(well_bg)
                .border_1()
                .border_color(theme.hairline_subtle)
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.toggle_secretary_task(tid.clone(), cx);
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(15.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(if done { green } else { theme.line })
                                .bg(if done { green_bg } else { theme.surface_1 })
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(10.0))
                                .text_color(green)
                                .child(if done { "✓" } else { "" }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(if done { theme.soft } else { theme.ink })
                                .child(task.title.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .when_some(task.contact_name.clone(), |r, who| {
                            r.child(
                                div()
                                    .px_1p5()
                                    .py(px(1.5))
                                    .rounded(px(5.0))
                                    .bg(theme.surface_2)
                                    .text_size(px(9.5))
                                    .text_color(theme.soft)
                                    .child(who),
                            )
                        })
                        .child(
                            div()
                                .px_1p5()
                                .py(px(1.5))
                                .rounded(px(5.0))
                                .bg(theme.surface_2)
                                .font_family(ui_mono_font_family())
                                .text_size(px(9.0))
                                .text_color(theme.soft)
                                .child(task.source.clone()),
                        ),
                )
        }));

    // 5. Recent Granola-style Call Notes
    let call_notes_section = if !graph.call_notes.is_empty() {
        Some(
            div()
                .w_full()
                .p_2p5()
                .rounded(px(11.0))
                .bg(theme.surface_1)
                .border_1()
                .border_color(theme.hairline_subtle)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child("Call Notes (Granola-Style)"),
                )
                .children(graph.call_notes.iter().take(3).map(|note| {
                    div()
                        .w_full()
                        .p_2()
                        .rounded(px(9.0))
                        .bg(well_bg)
                        .border_1()
                        .border_color(theme.hairline_subtle)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink)
                                        .child(note.title.clone()),
                                )
                                .child(
                                    div()
                                        .px_1p5()
                                        .py(px(1.5))
                                        .rounded_full()
                                        .bg(green_bg)
                                        .text_size(px(9.5))
                                        .text_color(green)
                                        .child(format!(
                                            "{} · {}",
                                            note.app_source, note.started_at
                                        )),
                                ),
                        )
                        .children(note.key_points.iter().take(2).map(|kp| {
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.soft)
                                .child(format!("• {kp}"))
                        }))
                        .children(note.decisions.iter().take(1).map(|d| {
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink)
                                .child(format!("Decision: {d}"))
                        }))
                })),
        )
    } else {
        None
    };

    div()
        .w_full()
        .p_3()
        .rounded(px(14.0))
        .bg(theme.surface_2)
        .border_1()
        .border_color(theme.line)
        .flex()
        .flex_col()
        .gap_2p5()
        .child(header)
        .child(actions_bar)
        .when_some(state.secretary_status_banner.clone(), |root, msg| {
            root.child(
                div()
                    .w_full()
                    .px_2p5()
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .bg(amber_bg)
                    .text_size(px(10.5))
                    .text_color(amber)
                    .child(msg),
            )
        })
        .when_some(progress_bar, |root, pb| root.child(pb))
        .child(filter_pills)
        .child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .gap_2()
                .children(cluster_cards),
        )
        .when_some(selected_contact_card, |root, card| root.child(card))
        .child(tasks_section)
        .when_some(call_notes_section, |root, notes| root.child(notes))
        .into_any_element()
}
