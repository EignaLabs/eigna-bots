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
