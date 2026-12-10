//! Structured chat artifact extraction for inline Candlestick Charts and the Interactive
//! Change-Request Canvas.
//!
//! Parses:
//! - Fenced ```` ```candles ````, ```` ```ohlcv ````, ```` ```candlestick ```` blocks
//! - Fenced ```` ```json ```` or standalone raw JSON objects carrying a valid `candles` /
//!   `ohlcv` / `bars` array (`>= 2` finite OHLC bars)
//! - Fenced ```` ```canvas ```` blocks and rich multi-line (`>= 3` lines) code, JSON,
//!   strategy, or markdown blocks so users can open any artifact in Canvas and request
//!   targeted edits directly from the active Bot.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const DEFAULT_SPREAD_GUARD_MIN_PCT: f64 = 1.0;
pub const DEFAULT_SPREAD_GUARD_MAX_PCT: f64 = 5.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandleBar {
    pub label: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: Option<f64>,
}

impl CandleBar {
    pub fn is_bullish(&self) -> bool {
        self.close >= self.open
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandleChartSpec {
    pub symbol: String,
    pub timeframe: String,
    pub candles: Vec<CandleBar>,
    pub bid: Option<f64>,
    pub ask: Option<f64>,
    pub mid_ref: Option<f64>,
    pub spread_pct: Option<f64>,
    pub skew_bps: Option<f64>,
    pub forecast_p10: Option<f64>,
    pub forecast_p50: Option<f64>,
    pub forecast_p90: Option<f64>,
    pub spread_guard_min_pct: Option<f64>,
    pub spread_guard_max_pct: Option<f64>,
    pub title: Option<String>,
}

impl CandleChartSpec {
    pub fn display_title(&self) -> String {
        self.title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("{} · {}", self.symbol, self.timeframe))
    }

    pub fn first_open(&self) -> f64 {
        self.candles.first().map(|c| c.open).unwrap_or(0.0)
    }

    pub fn last_close(&self) -> f64 {
        self.candles.last().map(|c| c.close).unwrap_or(0.0)
    }

    pub fn change_pct(&self) -> Option<f64> {
        let open = self.first_open();
        if open.abs() <= 1e-12 {
            return None;
        }
        let pct = ((self.last_close() - open) / open) * 100.0;
        pct.is_finite().then_some(pct)
    }

    pub fn effective_mid(&self) -> f64 {
        if let Some(m) = self.mid_ref.filter(|v| v.is_finite() && *v > 0.0) {
            return m;
        }
        if let (Some(b), Some(a)) = (
            self.bid.filter(|v| v.is_finite() && *v > 0.0),
            self.ask.filter(|v| v.is_finite() && *v > 0.0),
        ) {
            return (b + a) * 0.5;
        }
        self.last_close()
    }

    pub fn effective_spread_pct(&self) -> Option<f64> {
        if let Some(sp) = self.spread_pct.filter(|v| v.is_finite() && *v >= 0.0) {
            return Some(sp);
        }
        if let (Some(b), Some(a)) = (
            self.bid.filter(|v| v.is_finite() && *v > 0.0),
            self.ask.filter(|v| v.is_finite() && *v > 0.0),
        ) {
            let mid = self.effective_mid();
            if mid > 1e-12 && a >= b {
                return Some(((a - b) / mid) * 100.0);
            }
        }
        None
    }

    pub fn guard_min_pct(&self) -> f64 {
        self.spread_guard_min_pct
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(DEFAULT_SPREAD_GUARD_MIN_PCT)
    }

    pub fn guard_max_pct(&self) -> f64 {
        let min = self.guard_min_pct();
        self.spread_guard_max_pct
            .filter(|v| v.is_finite() && *v >= min)
            .unwrap_or(DEFAULT_SPREAD_GUARD_MAX_PCT.max(min))
    }

    pub fn is_within_spread_guard(&self) -> Option<bool> {
        let sp = self.effective_spread_pct()?;
        Some(sp >= self.guard_min_pct() && sp <= self.guard_max_pct())
    }

    pub fn has_forecast(&self) -> bool {
        self.forecast_p10.is_some() || self.forecast_p50.is_some() || self.forecast_p90.is_some()
    }

    pub fn has_bid_ask(&self) -> bool {
        self.bid.is_some() || self.ask.is_some()
    }

    /// Computes padded `(min_price, max_price)` covering all candles and active overlays.
    pub fn price_bounds(&self, show_bid_ask: bool, show_forecast: bool) -> (f64, f64) {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for c in &self.candles {
            lo = lo.min(c.low);
            hi = hi.max(c.high);
        }
        if show_bid_ask {
            if let Some(b) = self.bid {
                lo = lo.min(b);
                hi = hi.max(b);
            }
            if let Some(a) = self.ask {
                lo = lo.min(a);
                hi = hi.max(a);
            }
            if let Some(m) = self.mid_ref {
                lo = lo.min(m);
                hi = hi.max(m);
            }
        }
        if show_forecast {
            for v in [self.forecast_p10, self.forecast_p50, self.forecast_p90]
                .into_iter()
                .flatten()
            {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        if !lo.is_finite() || !hi.is_finite() {
            return (0.0, 1.0);
        }
        let span = (hi - lo).abs();
        let pad = if span < 1e-9 {
            (hi.abs() * 0.02).max(0.5)
        } else {
            span * 0.08
        };
        (lo - pad, hi + pad)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CanvasArtifact {
    Candles(CandleChartSpec),
    Document {
        title: String,
        language: Option<String>,
        body: String,
    },
}

impl CanvasArtifact {
    pub fn title(&self) -> String {
        match self {
            Self::Candles(spec) => spec.display_title(),
            Self::Document { title, .. } => title.clone(),
        }
    }

    pub fn is_candles(&self) -> bool {
        matches!(self, Self::Candles(_))
    }

    pub fn as_candles(&self) -> Option<&CandleChartSpec> {
        match self {
            Self::Candles(spec) => Some(spec),
            Self::Document { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedChatArtifacts {
    pub display_text: String,
    pub candles: Vec<CandleChartSpec>,
    pub documents: Vec<CanvasArtifact>,
}

impl ExtractedChatArtifacts {
    pub fn is_empty(&self) -> bool {
        self.candles.is_empty() && self.documents.is_empty()
    }

    pub fn primary_artifact(&self) -> Option<CanvasArtifact> {
        if let Some(spec) = self.candles.last() {
            return Some(CanvasArtifact::Candles(spec.clone()));
        }
        self.documents.first().cloned()
    }
}

/// Formats prices cleanly across equities (`138.90`), indices (`592.40`), and sub-dollar tokens (`0.1482`).
pub fn format_price(value: f64) -> String {
    if !value.is_finite() {
        return "0.00".into();
    }
    let abs = value.abs();
    if abs >= 1000.0 {
        format!("{value:.1}")
    } else if abs >= 1.0 || abs == 0.0 {
        format!("{value:.2}")
    } else if abs >= 0.01 {
        format!("{value:.4}")
    } else {
        format!("{value:.6}")
    }
}

fn finite_f64(val: &Value) -> Option<f64> {
    match val {
        Value::Number(n) => n.as_f64().filter(|f| f.is_finite()),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|f| f.is_finite()),
        _ => None,
    }
}

fn opt_f64_keys(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<f64> {
    for k in keys {
        if let Some(v) = obj.get(*k).and_then(finite_f64) {
            return Some(v);
        }
    }
    None
}

fn opt_str_keys(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(v) = obj.get(*k) {
            match v {
                Value::String(s) if !s.trim().is_empty() => return Some(s.trim().to_string()),
                Value::Number(n) => return Some(n.to_string()),
                _ => {}
            }
        }
    }
    None
}

fn parse_single_candle(val: &Value, index: usize) -> Option<CandleBar> {
    match val {
        Value::Object(map) => {
            let open = opt_f64_keys(map, &["o", "open"])?;
            let close = opt_f64_keys(map, &["c", "close"])?;
            let raw_high = opt_f64_keys(map, &["h", "high"])?;
            let raw_low = opt_f64_keys(map, &["l", "low"])?;
            let high = raw_high.max(open).max(close);
            let low = raw_low.min(open).min(close);
            let volume = opt_f64_keys(map, &["v", "vol", "volume"]).filter(|v| *v >= 0.0);
            let label = opt_str_keys(map, &["t", "time", "timestamp", "label", "date"])
                .unwrap_or_else(|| format!("#{}", index + 1));
            Some(CandleBar {
                label,
                open,
                high,
                low,
                close,
                volume,
            })
        }
        Value::Array(arr) if arr.len() >= 5 => {
            let label = match &arr[0] {
                Value::String(s) if !s.trim().is_empty() => s.trim().to_string(),
                Value::Number(n) => n.to_string(),
                _ => format!("#{}", index + 1),
            };
            let open = finite_f64(&arr[1])?;
            let raw_high = finite_f64(&arr[2])?;
            let raw_low = finite_f64(&arr[3])?;
            let close = finite_f64(&arr[4])?;
            let high = raw_high.max(open).max(close);
            let low = raw_low.min(open).min(close);
            let volume = arr.get(5).and_then(finite_f64).filter(|v| *v >= 0.0);
            Some(CandleBar {
                label,
                open,
                high,
                low,
                close,
                volume,
            })
        }
        _ => None,
    }
}

/// Parses a JSON string representing a candlestick specification (accepting short keys `t/o/h/l/c/v`
/// or full keys `time/timestamp/open/high/low/close/volume`, plus optional bid/ask/spread/forecast).
pub fn parse_candle_chart_json(raw: &str) -> Option<CandleChartSpec> {
    let parsed: Value = serde_json::from_str(raw.trim()).ok()?;
    let obj = parsed.as_object()?;
    let arr = obj
        .get("candles")
        .or_else(|| obj.get("ohlcv"))
        .or_else(|| obj.get("bars"))
        .and_then(Value::as_array)?;
    if arr.len() < 2 {
        return None;
    }
    let mut candles = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        candles.push(parse_single_candle(item, idx)?);
    }
    if candles.len() < 2 {
        return None;
    }

    let symbol = opt_str_keys(obj, &["symbol", "ticker", "pair", "market", "asset"])
        .unwrap_or_else(|| "MARKET".into());
    let timeframe =
        opt_str_keys(obj, &["timeframe", "tf", "interval"]).unwrap_or_else(|| "15m".into());

    let nested_forecast = obj.get("forecast").and_then(Value::as_object);
    let forecast_p10 = opt_f64_keys(obj, &["forecast_p10", "forecastP10", "p10"])
        .or_else(|| nested_forecast.and_then(|f| opt_f64_keys(f, &["p10", "low"])));
    let forecast_p50 = opt_f64_keys(obj, &["forecast_p50", "forecastP50", "p50"])
        .or_else(|| nested_forecast.and_then(|f| opt_f64_keys(f, &["p50", "mid", "median"])));
    let forecast_p90 = opt_f64_keys(obj, &["forecast_p90", "forecastP90", "p90"])
        .or_else(|| nested_forecast.and_then(|f| opt_f64_keys(f, &["p90", "high"])));

    let spread_guard_min_pct = Some(
        opt_f64_keys(obj, &["spread_guard_min_pct", "spreadGuardMinPct"])
            .filter(|v| *v >= 0.0)
            .unwrap_or(DEFAULT_SPREAD_GUARD_MIN_PCT),
    );
    let spread_guard_max_pct = Some(
        opt_f64_keys(obj, &["spread_guard_max_pct", "spreadGuardMaxPct"])
            .filter(|v| *v >= 0.0)
            .unwrap_or(DEFAULT_SPREAD_GUARD_MAX_PCT),
    );

    Some(CandleChartSpec {
        symbol,
        timeframe,
        candles,
        bid: opt_f64_keys(obj, &["bid"]),
        ask: opt_f64_keys(obj, &["ask"]),
        mid_ref: opt_f64_keys(obj, &["mid_ref", "midRef", "mid"]),
        spread_pct: opt_f64_keys(obj, &["spread_pct", "spreadPct", "spread"]),
        skew_bps: opt_f64_keys(obj, &["skew_bps", "skewBps", "skew"]),
        forecast_p10,
        forecast_p50,
        forecast_p90,
        spread_guard_min_pct,
        spread_guard_max_pct,
        title: opt_str_keys(obj, &["title", "name"]),
    })
}

fn parse_fence_header(info: &str) -> (String, Option<String>) {
    let trimmed = info.trim();
    if trimmed.is_empty() {
        return (String::new(), None);
    }
    if let Some((lang_part, rest)) = trimmed.split_once(':') {
        let lang = lang_part.trim().to_ascii_lowercase();
        let title = rest.trim().trim_matches('"').trim().to_string();
        return (lang, (!title.is_empty()).then_some(title));
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let lang = parts.next().unwrap_or("").trim().to_ascii_lowercase();
    let rest = parts.next().unwrap_or("").trim();
    let title = if let Some(after_eq) = rest.strip_prefix("title=") {
        let cleaned = after_eq.trim().trim_matches('"').trim();
        (!cleaned.is_empty()).then_some(cleaned.to_string())
    } else if !rest.is_empty() {
        Some(rest.trim_matches('"').to_string())
    } else {
        None
    };
    (lang, title)
}

fn infer_document_title(lang: &str, custom_title: Option<String>, body: &str) -> String {
    if let Some(title) = custom_title.filter(|t| !t.trim().is_empty()) {
        return title;
    }
    if lang == "json" {
        if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(body.trim()) {
            if let Some(t) = opt_str_keys(&map, &["title", "name", "strategy", "symbol"]) {
                return format!("{t} (JSON)");
            }
            if map.contains_key("spread_pct")
                || map.contains_key("bid")
                || map.contains_key("skew_bps")
                || map.contains_key("spread_guard_min_pct")
            {
                return "Quoting Policy (JSON)".into();
            }
        }
        return "JSON Config".into();
    }
    for line in body.lines().take(3) {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("# ") {
            let clean = heading.trim();
            if !clean.is_empty() {
                return clean.to_string();
            }
        }
    }
    match lang {
        "canvas" | "md" | "markdown" => "Canvas Draft".into(),
        "rs" | "rust" => "Rust Snippet".into(),
        "ts" | "tsx" | "typescript" => "TypeScript Snippet".into(),
        "js" | "jsx" | "javascript" => "JavaScript Snippet".into(),
        "py" | "python" => "Python Script".into(),
        "sql" => "SQL Query".into(),
        "yaml" | "yml" => "YAML Config".into(),
        "toml" => "TOML Config".into(),
        "sh" | "bash" | "zsh" => "Shell Script".into(),
        "" => "Canvas Block".into(),
        other => format!("{} Block", other.to_ascii_uppercase()),
    }
}

/// Scans prose outside fenced code blocks for standalone raw JSON objects containing a valid
/// `candles` / `ohlcv` / `bars` chart spec, stripping matched JSON from display prose.
fn extract_raw_candle_json_objects(text: &str, candles_out: &mut Vec<CandleChartSpec>) -> String {
    if !text.contains('{')
        || (!text.contains("\"candles\"")
            && !text.contains("\"ohlcv\"")
            && !text.contains("\"bars\""))
    {
        return text.to_string();
    }

    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'{' {
            let mut depth = 0usize;
            let mut in_str = false;
            let mut escaped = false;
            let mut end = None;
            let mut j = i;
            while j < bytes.len() {
                let b = bytes[j];
                if in_str {
                    if escaped {
                        escaped = false;
                    } else if b == b'\\' {
                        escaped = true;
                    } else if b == b'"' {
                        in_str = false;
                    }
                } else {
                    match b {
                        b'"' => in_str = true,
                        b'{' => depth += 1,
                        b'}' => {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                end = Some(j + 1);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                j += 1;
            }
            if let Some(end_idx) = end {
                let candidate = &text[i..end_idx];
                if let Some(spec) = parse_candle_chart_json(candidate) {
                    out.push_str(&text[cursor..i]);
                    candles_out.push(spec);
                    cursor = end_idx;
                    i = end_idx;
                    continue;
                }
            }
        }
        i += 1;
    }
    out.push_str(&text[cursor..]);
    out
}

fn collapse_blank_lines(raw: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let mut prev_blank = false;
    for line in raw.lines() {
        let blank = line.trim().is_empty();
        if blank {
            if !prev_blank && !lines.is_empty() {
                lines.push("");
            }
            prev_blank = true;
        } else {
            lines.push(line);
            prev_blank = false;
        }
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

/// Extracts inline candlestick charts and openable Canvas documents from an assistant message.
///
/// Valid candlestick blocks (fenced or raw JSON) are extracted into `candles` and stripped from
/// `display_text` so chat renders the native chart cleanly without walls of raw OHLCV JSON.
/// Non-candle ```` ```canvas ```` blocks and rich (`>= 3` lines) code/JSON/strategy blocks are
/// collected in `documents` without hiding the user's normal prose.
pub fn extract_chat_artifacts(content: &str) -> ExtractedChatArtifacts {
    let mut candles: Vec<CandleChartSpec> = Vec::new();
    let mut documents: Vec<CanvasArtifact> = Vec::new();
    let mut prose_segments: Vec<String> = Vec::new();
    let mut current_prose = String::new();

    let mut in_fence = false;
    let mut fence_lang = String::new();
    let mut fence_title: Option<String> = None;
    let mut fence_open_line = String::new();
    let mut fence_body = String::new();

    for line in content.lines() {
        let trimmed = line.trim_start();
        if !in_fence {
            if let Some(after_ticks) = trimmed.strip_prefix("```") {
                if !current_prose.is_empty() {
                    prose_segments.push(extract_raw_candle_json_objects(
                        &current_prose,
                        &mut candles,
                    ));
                    current_prose.clear();
                }
                let (lang, title) = parse_fence_header(after_ticks);
                fence_lang = lang;
                fence_title = title;
                fence_open_line = line.to_string();
                fence_body.clear();
                in_fence = true;
                continue;
            }
            if !current_prose.is_empty() {
                current_prose.push('\n');
            }
            current_prose.push_str(line);
        } else if trimmed.starts_with("```") {
            let body_trimmed = fence_body.trim();
            let is_candle_fence = matches!(
                fence_lang.as_str(),
                "candles" | "ohlcv" | "candlestick" | "json" | ""
            );
            let parsed_candle = if is_candle_fence {
                parse_candle_chart_json(body_trimmed)
            } else {
                None
            };

            if let Some(spec) = parsed_candle {
                candles.push(spec);
            } else {
                let non_empty_lines = body_trimmed
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .count();
                let is_explicit_canvas = fence_lang == "canvas";
                if !body_trimmed.is_empty() && (is_explicit_canvas || non_empty_lines >= 3) {
                    let title = infer_document_title(&fence_lang, fence_title.take(), body_trimmed);
                    let language = (!fence_lang.is_empty() && fence_lang != "canvas")
                        .then(|| fence_lang.clone());
                    documents.push(CanvasArtifact::Document {
                        title,
                        language,
                        body: body_trimmed.to_string(),
                    });
                }
                // Preserve non-candle fenced block cleanly inside display_text.
                if is_explicit_canvas {
                    if !body_trimmed.is_empty() {
                        prose_segments.push(body_trimmed.to_string());
                    }
                } else {
                    let mut reconstructed = String::new();
                    reconstructed.push_str(&fence_open_line);
                    reconstructed.push('\n');
                    reconstructed.push_str(&fence_body);
                    if !fence_body.ends_with('\n') && !fence_body.is_empty() {
                        reconstructed.push('\n');
                    }
                    reconstructed.push_str("```");
                    prose_segments.push(reconstructed);
                }
            }
            in_fence = false;
            fence_lang.clear();
            fence_title = None;
            fence_open_line.clear();
            fence_body.clear();
        } else {
            if !fence_body.is_empty() {
                fence_body.push('\n');
            }
            fence_body.push_str(line);
        }
    }

    if in_fence {
        // Unclosed fence while streaming: keep raw text safe without crashing.
        let mut partial = String::new();
        partial.push_str(&fence_open_line);
        if !fence_body.is_empty() {
            partial.push('\n');
            partial.push_str(&fence_body);
        }
        prose_segments.push(partial);
    } else if !current_prose.is_empty() {
        prose_segments.push(extract_raw_candle_json_objects(
            &current_prose,
            &mut candles,
        ));
    }

    let joined = prose_segments
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");

    ExtractedChatArtifacts {
        display_text: collapse_blank_lines(&joined),
        candles,
        documents,
    }
}

/// Builds a contextual change-request prompt for the active Bot from the open Canvas artifact,
/// optional focused candle bar or line, active chart overlays, and the user's change instruction.
pub fn build_canvas_change_prompt(
    artifact: &CanvasArtifact,
    selected_candle: Option<usize>,
    selected_line: Option<usize>,
    show_bid_ask: bool,
    show_spread_guard: bool,
    show_forecast: bool,
    instruction: &str,
) -> String {
    let clean_instruction = instruction.trim();
    match artifact {
        CanvasArtifact::Candles(spec) => {
            let mut lines = Vec::new();
            lines.push(format!(
                "[Canvas change request for {} ({})]",
                spec.symbol, spec.timeframe
            ));
            let mut summary_parts = vec![format!("Last close {}", format_price(spec.last_close()))];
            if let Some(b) = spec.bid {
                summary_parts.push(format!("Bid {}", format_price(b)));
            }
            if let Some(a) = spec.ask {
                summary_parts.push(format!("Ask {}", format_price(a)));
            }
            if let Some(sp) = spec.effective_spread_pct() {
                summary_parts.push(format!("Spread {sp:.2}%"));
            }
            if let Some(sk) = spec.skew_bps {
                summary_parts.push(format!("Skew {sk:+.1} bps"));
            }
            lines.push(format!("Current state: {}", summary_parts.join(" · ")));

            if let Some(idx) = selected_candle {
                if let Some(bar) = spec.candles.get(idx) {
                    let vol_part = bar
                        .volume
                        .map(|v| format!(" · Vol {v:.0}"))
                        .unwrap_or_default();
                    lines.push(format!(
                        "Focused candle #{} ({}): O {} · H {} · L {} · C {}{}",
                        idx + 1,
                        bar.label,
                        format_price(bar.open),
                        format_price(bar.high),
                        format_price(bar.low),
                        format_price(bar.close),
                        vol_part
                    ));
                }
            }

            let mut overlays = Vec::new();
            if show_bid_ask {
                overlays.push("Bid/Ask".to_string());
            }
            if show_spread_guard {
                overlays.push(format!(
                    "Spread Guard ({:.1}%–{:.1}%)",
                    spec.guard_min_pct(),
                    spec.guard_max_pct()
                ));
            }
            if show_forecast {
                overlays.push("Forecast (p10–p90)".to_string());
            }
            if !overlays.is_empty() {
                lines.push(format!("Active overlays: {}", overlays.join(", ")));
            }

            lines.push(format!("Requested change: {clean_instruction}"));
            lines.push(
                "Apply this change and return an updated ```candles JSON block (keeping symbol, timeframe, candles, and updated bid, ask, spread_pct, skew_bps, and forecast fields) so the Canvas updates automatically."
                    .into(),
            );
            lines.join("\n")
        }
        CanvasArtifact::Document {
            title,
            language,
            body,
        } => {
            let mut lines = Vec::new();
            let lang_tag = language
                .as_deref()
                .map(|l| format!(" ({l})"))
                .unwrap_or_default();
            lines.push(format!("[Canvas change request for {title}{lang_tag}]"));
            if let Some(idx) = selected_line {
                if let Some(focused) = body.lines().nth(idx) {
                    lines.push(format!("Focused line {}: {}", idx + 1, focused.trim()));
                }
            }
            let snippet: String = body.chars().take(2400).collect();
            lines.push(format!("Current content:\n```\n{snippet}\n```"));
            lines.push(format!("Requested change: {clean_instruction}"));
            lines.push(
                "Apply this change and return the complete updated content inside a fenced ```canvas block so the Canvas refreshes automatically."
                    .into(),
            );
            lines.join("\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fenced_candles_with_short_and_full_keys_and_strips_raw_json() {
        let msg = r#"Here is the current NVDAe 15m tape with live spread guard:

```candles
{
  "symbol": "NVDAe",
  "timeframe": "15m",
  "bid": 137.40,
  "ask": 142.60,
  "mid_ref": 140.00,
  "spread_pct": 3.71,
  "skew_bps": -12.5,
  "forecast_p10": 136.2,
  "forecast_p50": 140.8,
  "forecast_p90": 144.9,
  "candles": [
    {"t": "09:30", "o": 138.0, "h": 139.2, "l": 137.5, "c": 138.9, "v": 14200},
    {"time": "09:45", "open": 138.9, "high": 140.5, "low": 138.6, "close": 140.1, "volume": 18400},
    {"timestamp": "10:00", "open": 140.1, "high": 139.0, "low": 141.0, "close": 139.4}
  ]
}
```

Spread sits inside the 1.0%–5.0% guard band."#;

        let extracted = extract_chat_artifacts(msg);
        assert_eq!(extracted.candles.len(), 1);
        assert!(extracted.documents.is_empty());
        assert!(!extracted.display_text.contains("\"candles\""));
        assert!(extracted.display_text.contains("current NVDAe 15m tape"));
        assert!(extracted.display_text.contains("1.0%–5.0% guard band"));

        let spec = &extracted.candles[0];
        assert_eq!(spec.symbol, "NVDAe");
        assert_eq!(spec.timeframe, "15m");
        assert_eq!(spec.candles.len(), 3);
        // Noisy bar #3 normalized so high >= max(o,c) and low <= min(o,c)
        assert!((spec.candles[2].high - 140.1).abs() < 1e-9);
        assert!((spec.candles[2].low - 139.4).abs() < 1e-9);
        assert_eq!(spec.is_within_spread_guard(), Some(true));
        assert!(spec.has_forecast());
        assert!(spec.has_bid_ask());
    }

    #[test]
    fn parses_ohlcv_json_fence_and_standalone_raw_json_candles() {
        let fenced_json = r#"Latest CC quotes:
```json
{
  "ticker": "CC",
  "tf": "5m",
  "bid": 0.1460,
  "ask": 0.1510,
  "ohlcv": [
    ["10:00", 0.1450, 0.1490, 0.1440, 0.1480, 95000],
    ["10:05", 0.1480, 0.1505, 0.1470, 0.1495, 112000]
  ]
}
```"#;
        let ex1 = extract_chat_artifacts(fenced_json);
        assert_eq!(ex1.candles.len(), 1);
        assert!(ex1.documents.is_empty());
        assert_eq!(ex1.candles[0].symbol, "CC");
        assert_eq!(ex1.candles[0].timeframe, "5m");
        let computed_spread = ex1.candles[0].effective_spread_pct().unwrap();
        assert!(computed_spread > 3.0 && computed_spread < 4.0);

        let raw_msg = r#"Snapshot {"symbol":"SPYe","bars":[{"t":"11:00","o":590,"h":592,"l":589,"c":591.5},{"t":"11:15","o":591.5,"h":593,"l":591,"c":592.4}]} ready."#;
        let ex2 = extract_chat_artifacts(raw_msg);
        assert_eq!(ex2.candles.len(), 1);
        assert_eq!(ex2.candles[0].symbol, "SPYe");
        assert_eq!(ex2.candles[0].timeframe, "15m");
        assert!(!ex2.display_text.contains("\"bars\""));
        assert!(ex2.display_text.contains("Snapshot"));
        assert!(ex2.display_text.contains("ready."));
    }

    #[test]
    fn rejects_invalid_or_single_bar_candle_payloads() {
        let single_bar = r#"```candles
{"symbol":"NVDAe","candles":[{"t":"09:30","o":138,"h":139,"l":137,"c":138.5}]}
```"#;
        let ex = extract_chat_artifacts(single_bar);
        assert!(ex.candles.is_empty());

        let non_finite = r#"```candles
{"symbol":"NVDAe","candles":[{"t":"1","o":"NaN","h":2,"l":1,"c":2},{"t":"2","o":1,"h":2,"l":1,"c":2}]}
```"#;
        assert!(parse_candle_chart_json(non_finite).is_none());
    }

    #[test]
    fn extracts_canvas_and_multiline_code_documents_without_hiding_prose() {
        let msg = r#"Proposed quoting config:

```canvas:Quoting Policy
{
  "symbol": "NVDAe",
  "spread_pct": 2.4,
  "off_hours_multiplier": 1.6
}
```

Let me know if you want tighter bands."#;

        let extracted = extract_chat_artifacts(msg);
        assert!(extracted.candles.is_empty());
        assert_eq!(extracted.documents.len(), 1);
        assert_eq!(extracted.documents[0].title(), "Quoting Policy");
        assert!(extracted.display_text.contains("Proposed quoting config:"));
        assert!(extracted.display_text.contains("tighter bands"));
    }

    #[test]
    fn builds_contextual_change_prompts_for_candles_and_documents_without_double_dash() {
        let spec = CandleChartSpec {
            symbol: "NVDAe".into(),
            timeframe: "15m".into(),
            candles: vec![
                CandleBar {
                    label: "09:30".into(),
                    open: 138.0,
                    high: 139.2,
                    low: 137.5,
                    close: 138.9,
                    volume: Some(12000.0),
                },
                CandleBar {
                    label: "09:45".into(),
                    open: 138.9,
                    high: 140.4,
                    low: 138.4,
                    close: 139.8,
                    volume: None,
                },
            ],
            bid: Some(137.4),
            ask: Some(142.6),
            mid_ref: Some(140.0),
            spread_pct: Some(3.71),
            skew_bps: Some(-10.0),
            forecast_p10: Some(136.5),
            forecast_p50: Some(140.5),
            forecast_p90: Some(144.0),
            spread_guard_min_pct: Some(1.0),
            spread_guard_max_pct: Some(5.0),
            title: None,
        };

        let candle_prompt = build_canvas_change_prompt(
            &CanvasArtifact::Candles(spec),
            Some(0),
            None,
            true,
            true,
            true,
            "Tighten spread to 1.8% and widen off-hours skew",
        );
        assert!(candle_prompt.contains("NVDAe (15m)"));
        assert!(candle_prompt.contains("Focused candle #1 (09:30)"));
        assert!(candle_prompt.contains("O 138.00 · H 139.20 · L 137.50 · C 138.90"));
        assert!(candle_prompt.contains("Tighten spread to 1.8%"));
        assert!(candle_prompt.contains("```candles"));
        assert!(!candle_prompt.contains("--"));

        let doc_prompt = build_canvas_change_prompt(
            &CanvasArtifact::Document {
                title: "Quoting Policy (JSON)".into(),
                language: Some("json".into()),
                body: "{\n  \"spread_pct\": 3.71,\n  \"skew_bps\": -10\n}".into(),
            },
            None,
            Some(1),
            false,
            false,
            false,
            "Add max inventory guard",
        );
        assert!(doc_prompt.contains("Quoting Policy (JSON)"));
        assert!(doc_prompt.contains("Focused line 2: \"spread_pct\": 3.71,"));
        assert!(doc_prompt.contains("Add max inventory guard"));
        assert!(doc_prompt.contains("```canvas"));
        assert!(!doc_prompt.contains("--"));
    }
}
