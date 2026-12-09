//! Streamable HTTP JSON-RPC 2.0 MCP client for Eigna Plugins (including the public
//! `Edel Markets` Finance & Trading endpoint at `https://mcp.edel-api.xyz/mcp`).
//!
//! Enforces Eigna's capital safety gate: any MCP tool advertising
//! `annotations.destructiveHint == true` (such as `markets_propose_trade`) NEVER
//! executes automatically. It emits a structured pending approval for `"Needs you"`.

use crate::api::ApprovalItem;
use crate::pq_vault::install_pq_tls_provider;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

pub const DEFAULT_MARKETS_MCP_URL: &str = "https://mcp.edel-api.xyz/mcp";
pub const LEGACY_LOCAL_MARKETS_MCP_URL: &str = "http://127.0.0.1:8765/mcp";
pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct McpToolAnnotations {
    #[serde(default)]
    pub read_only_hint: Option<bool>,
    #[serde(default)]
    pub destructive_hint: Option<bool>,
    #[serde(default)]
    pub idempotent_hint: Option<bool>,
    #[serde(default)]
    pub open_world_hint: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct McpToolDescriptor {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub input_schema: Value,
    #[serde(default)]
    pub annotations: McpToolAnnotations,
}

impl McpToolDescriptor {
    pub fn is_destructive(&self) -> bool {
        self.annotations.destructive_hint.unwrap_or(false)
            || is_capital_mutating_tool_name(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerInfo {
    pub name: String,
    pub version: String,
    pub protocol_version: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct McpCallResult {
    pub text: String,
    pub structured: Option<Value>,
    pub is_error: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingCapitalApproval {
    pub approval_id: String,
    pub tool_name: String,
    pub symbol: String,
    pub side: String,
    pub notional_usd: f64,
    pub order_type: String,
    pub stop_loss: Option<f64>,
    pub take_profit: Option<f64>,
    pub max_position_pct: f64,
    pub daily_loss_stop_pct: f64,
    pub drawdown_halt_pct: f64,
    pub rationale: String,
    pub endpoint: String,
}

impl PendingCapitalApproval {
    /// Converts a gated destructive capital action into a `"Needs you"` approval card.
    pub fn to_approval_item(&self) -> ApprovalItem {
        let side_upper = self.side.to_ascii_uppercase();
        let mut detail_parts = vec![
            format!("Symbol: {}", self.symbol),
            format!("Side: {side_upper}"),
            format!("Size: ${:.2} ({})", self.notional_usd, self.order_type),
        ];
        if let Some(sl) = self.stop_loss {
            detail_parts.push(format!("Stop-loss: ${sl:.2}"));
        }
        if let Some(tp) = self.take_profit {
            detail_parts.push(format!("Take-profit: ${tp:.2}"));
        }
        detail_parts.push(format!(
            "Risk bounds: max {:.0}% equity per market · 1.0x leverage cap · {:.0}% daily stop · {:.0}% drawdown halt",
            self.max_position_pct, self.daily_loss_stop_pct, self.drawdown_halt_pct
        ));
        detail_parts.push(format!(
            "Tool: {} (destructiveHint: true · endpoint {})",
            self.tool_name, self.endpoint
        ));
        detail_parts.push(format!("Rationale: {}", self.rationale));

        ApprovalItem {
            id: self.approval_id.clone(),
            coworker_id: "cw-markets".into(),
            conversation_id: None,
            title: format!(
                "Capital gate: {side_upper} {} (${:.2} {})",
                self.symbol, self.notional_usd, self.order_type
            ),
            detail: detail_parts.join(" · "),
            status: "pending".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GuardedToolOutcome {
    Executed(McpCallResult),
    RequiresHumanApproval(PendingCapitalApproval),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MarketsPromptAction {
    Forecast,
    RegimeAndRisk,
    PaperSimulate {
        side: String,
        notional_usd: f64,
    },
    ProposeTrade {
        side: String,
        notional_usd: f64,
        order_type: String,
        stop_loss: Option<f64>,
        take_profit: Option<f64>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedMarketsPrompt {
    pub symbol: String,
    pub horizon: u32,
    pub action: MarketsPromptAction,
    pub inline_bars: Option<Vec<Value>>,
    pub rationale: String,
}

#[derive(Debug, Clone)]
pub struct MarketsTurnOutput {
    pub reply: String,
    pub engine_label: String,
    pub pending_approval: Option<ApprovalItem>,
}

/// Returns true for tool names that propose or trigger capital / order mutations.
pub fn is_capital_mutating_tool_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "markets_propose_trade"
            | "place_order"
            | "execute_order"
            | "submit_order"
            | "transfer"
            | "withdraw"
    ) || lower.contains("propose_trade")
        || lower.contains("place_order")
        || lower.contains("execute_trade")
}

/// Evaluates whether invoking `tool` must halt and wait for explicit human approval in `"Needs you"`.
pub fn requires_human_approval(tool_name: &str, descriptor: Option<&McpToolDescriptor>) -> bool {
    if let Some(desc) = descriptor {
        if desc.is_destructive() {
            return true;
        }
    }
    is_capital_mutating_tool_name(tool_name)
}

pub fn build_initialize_request(request_id: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": request_id,
        "method": "initialize",
        "params": {
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {
                "name": "eigna-bots-desktop",
                "version": env!("CARGO_PKG_VERSION"),
            }
        }
    })
}

pub fn build_tools_list_request(request_id: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": request_id,
        "method": "tools/list",
        "params": {}
    })
}

pub fn build_tools_call_request(request_id: u64, tool_name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": request_id,
        "method": "tools/call",
        "params": {
            "name": tool_name,
            "arguments": arguments,
        }
    })
}

pub fn parse_initialize_response(raw: &str) -> Result<McpServerInfo, String> {
    let val: Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid MCP initialize JSON: {e}"))?;
    check_jsonrpc_error(&val)?;
    let result = val
        .get("result")
        .ok_or_else(|| "MCP initialize response missing result".to_string())?;
    let protocol_version = result
        .get("protocolVersion")
        .and_then(|v| v.as_str())
        .unwrap_or(MCP_PROTOCOL_VERSION)
        .to_string();
    let info = result.get("serverInfo");
    let name = info
        .and_then(|s| s.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("mcp-sidecar")
        .to_string();
    let version = info
        .and_then(|s| s.get("version"))
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    Ok(McpServerInfo {
        name,
        version,
        protocol_version,
    })
}

pub fn parse_tools_list_response(raw: &str) -> Result<Vec<McpToolDescriptor>, String> {
    let val: Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid MCP tools/list JSON: {e}"))?;
    check_jsonrpc_error(&val)?;
    let tools_val = val
        .get("result")
        .and_then(|r| r.get("tools"))
        .cloned()
        .ok_or_else(|| "MCP tools/list response missing result.tools".to_string())?;
    serde_json::from_value(tools_val).map_err(|e| format!("Invalid MCP tool schema: {e}"))
}

pub fn parse_tools_call_response(raw: &str) -> Result<McpCallResult, String> {
    let val: Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid MCP tools/call JSON: {e}"))?;
    check_jsonrpc_error(&val)?;
    let result = val
        .get("result")
        .ok_or_else(|| "MCP tools/call response missing result".to_string())?;
    let is_error = result
        .get("isError")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let text = result
        .get("content")
        .and_then(|c| c.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let structured = result.get("structuredContent").cloned().or_else(|| {
        if text.trim().starts_with('{') {
            serde_json::from_str::<Value>(&text).ok()
        } else {
            None
        }
    });
    Ok(McpCallResult {
        text,
        structured,
        is_error,
    })
}

fn check_jsonrpc_error(val: &Value) -> Result<(), String> {
    if let Some(err) = val.get("error") {
        let code = err.get("code").and_then(|c| c.as_i64()).unwrap_or(-32000);
        let msg = err
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("Unknown JSON-RPC error");
        return Err(format!("MCP error {code}: {msg}"));
    }
    Ok(())
}

/// Streamable HTTP MCP JSON-RPC 2.0 client backed by PQ-TLS `reqwest`.
#[derive(Debug, Clone)]
pub struct StreamableHttpMcpClient {
    pub endpoint: String,
    bearer_token: Option<String>,
    timeout: Duration,
}

impl StreamableHttpMcpClient {
    pub fn new(endpoint: impl Into<String>) -> Self {
        install_pq_tls_provider();
        let clean = endpoint.into().trim().to_string();
        Self {
            endpoint: if clean.is_empty() {
                DEFAULT_MARKETS_MCP_URL.to_string()
            } else {
                clean
            },
            bearer_token: None,
            timeout: Duration::from_secs(20),
        }
    }

    pub fn with_bearer_token(mut self, token: Option<String>) -> Self {
        self.bearer_token = token
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        self
    }

    fn post_jsonrpc(&self, payload: &Value) -> Result<String, String> {
        let client = reqwest::blocking::Client::builder()
            .timeout(self.timeout)
            .build()
            .map_err(|e| format!("MCP HTTP client error: {e}"))?;
        let mut req = client
            .post(&self.endpoint)
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json");
        if let Some(ref token) = self.bearer_token {
            req = req.header("Authorization", format!("Bearer {token}"));
        }
        let resp = req
            .json(payload)
            .send()
            .map_err(|e| format!("Could not reach MCP sidecar at {}: {e}", self.endpoint))?;
        let status = resp.status();
        let body = resp
            .text()
            .map_err(|e| format!("Failed reading MCP response: {e}"))?;
        if !status.is_success() {
            return Err(format!(
                "MCP sidecar at {} returned HTTP {}: {}",
                self.endpoint,
                status.as_u16(),
                body.chars().take(240).collect::<String>()
            ));
        }
        Ok(body)
    }

    pub fn initialize(&self) -> Result<McpServerInfo, String> {
        let raw = self.post_jsonrpc(&build_initialize_request(1))?;
        parse_initialize_response(&raw)
    }

    pub fn list_tools(&self) -> Result<Vec<McpToolDescriptor>, String> {
        let raw = self.post_jsonrpc(&build_tools_list_request(2))?;
        parse_tools_list_response(&raw)
    }

    pub fn call_tool(&self, name: &str, arguments: Value) -> Result<McpCallResult, String> {
        let raw = self.post_jsonrpc(&build_tools_call_request(3, name, arguments))?;
        parse_tools_call_response(&raw)
    }

    /// Calls an MCP tool ONLY if it is non-destructive. Any tool with `destructiveHint: true`
    /// is intercepted and returned as `GuardedToolOutcome::RequiresHumanApproval`.
    pub fn call_tool_guarded(
        &self,
        tool_name: &str,
        arguments: Value,
        catalog: &[McpToolDescriptor],
    ) -> Result<GuardedToolOutcome, String> {
        let descriptor = catalog.iter().find(|t| t.name == tool_name);
        if requires_human_approval(tool_name, descriptor) {
            let approval = build_pending_approval_from_args(tool_name, &arguments, &self.endpoint);
            return Ok(GuardedToolOutcome::RequiresHumanApproval(approval));
        }
        let res = self.call_tool(tool_name, arguments)?;
        Ok(GuardedToolOutcome::Executed(res))
    }
}

pub fn build_pending_approval_from_args(
    tool_name: &str,
    args: &Value,
    endpoint: &str,
) -> PendingCapitalApproval {
    let symbol = args
        .get("symbol")
        .and_then(|v| v.as_str())
        .unwrap_or("BTC-USD")
        .to_string();
    let side = args
        .get("side")
        .and_then(|v| v.as_str())
        .unwrap_or("buy")
        .to_string();
    let notional_usd = args
        .get("notional_usd")
        .and_then(|v| v.as_f64())
        .unwrap_or(2_500.0);
    let order_type = args
        .get("order_type")
        .and_then(|v| v.as_str())
        .unwrap_or("limit")
        .to_string();
    let stop_loss = args.get("stop_loss").and_then(|v| v.as_f64());
    let take_profit = args.get("take_profit").and_then(|v| v.as_f64());
    let rationale = args
        .get("rationale")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Proposed via Markets Specialist MCP; gated by Eigna capital safety policy.")
        .to_string();

    let fingerprint_src = format!("{tool_name}:{symbol}:{side}:{notional_usd:.2}:{order_type}");
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, fingerprint_src.as_bytes());
    let mut short = String::with_capacity(8);
    for b in digest.as_ref().iter().take(4) {
        use std::fmt::Write;
        let _ = write!(&mut short, "{:02x}", b);
    }

    PendingCapitalApproval {
        approval_id: format!("cap-{short}"),
        tool_name: tool_name.to_string(),
        symbol,
        side,
        notional_usd,
        order_type,
        stop_loss,
        take_profit,
        max_position_pct: 20.0,
        daily_loss_stop_pct: 3.0,
        drawdown_halt_pct: 20.0,
        rationale,
        endpoint: endpoint.to_string(),
    }
}

/// Parses a user prompt directed to `Markets Specialist` into a typed market action.
pub fn parse_markets_prompt(prompt: &str) -> ParsedMarketsPrompt {
    let lower = prompt.to_ascii_lowercase();
    let symbol = detect_symbol(prompt).unwrap_or_else(|| "BTC-USD".into());
    let horizon = extract_horizon_hours(&lower).unwrap_or(24);
    let inline_bars = extract_inline_ohlcv_bars(prompt);

    let wants_trade_proposal = [
        "propose",
        "place order",
        "place a ",
        "execute trade",
        "execute order",
        "submit order",
        "open a position",
        "open long",
        "open short",
        "buy $",
        "sell $",
        "trade proposal",
        "markets_propose_trade",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
        || ((lower.contains("buy ") || lower.contains("sell "))
            && (lower.contains('$') || lower.contains("usd") || lower.contains("limit")));

    let wants_paper = lower.contains("simulate")
        || lower.contains("paper trade")
        || lower.contains("paper order")
        || lower.contains("markets_paper_simulate");

    let wants_risk = lower.contains("regime")
        || lower.contains("risk")
        || lower.contains("kelly")
        || lower.contains("sizing")
        || lower.contains("drawdown");

    let side = if lower.contains("sell") || lower.contains("short") {
        "sell".to_string()
    } else {
        "buy".to_string()
    };
    let notional_usd = extract_usd_amount(prompt).unwrap_or(5_000.0);
    let order_type = if lower.contains("market order") {
        "market".to_string()
    } else {
        "limit".to_string()
    };

    let action = if wants_trade_proposal && !wants_paper {
        MarketsPromptAction::ProposeTrade {
            side,
            notional_usd,
            order_type,
            stop_loss: None,
            take_profit: None,
        }
    } else if wants_paper {
        MarketsPromptAction::PaperSimulate { side, notional_usd }
    } else if wants_risk && !lower.contains("forecast") && !lower.contains("quantile") {
        MarketsPromptAction::RegimeAndRisk
    } else {
        MarketsPromptAction::Forecast
    };

    let rationale: String = prompt
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(220)
        .collect();

    ParsedMarketsPrompt {
        symbol,
        horizon,
        action,
        inline_bars,
        rationale: if rationale.is_empty() {
            "User-requested trade proposal".into()
        } else {
            rationale
        },
    }
}

fn detect_symbol(prompt: &str) -> Option<String> {
    let upper = prompt.to_ascii_uppercase();
    let known = [
        ("BTC-USD", "BTC-USD"),
        ("BTC/USD", "BTC-USD"),
        ("BITCOIN", "BTC-USD"),
        ("BTC", "BTC-USD"),
        ("ETH-USD", "ETH-USD"),
        ("ETH/USD", "ETH-USD"),
        ("ETHEREUM", "ETH-USD"),
        ("ETH", "ETH-USD"),
        ("SOL-USD", "SOL-USD"),
        ("SOL/USD", "SOL-USD"),
        ("SOLANA", "SOL-USD"),
        ("SOL", "SOL-USD"),
        ("XRP-USD", "XRP-USD"),
        ("XRP", "XRP-USD"),
        ("BNB", "BNB-USD"),
        ("NVDA", "NVDA"),
        ("AAPL", "AAPL"),
        ("MSFT", "MSFT"),
        ("GOOGL", "GOOGL"),
        ("AMD", "AMD"),
        ("SPX", "SPX"),
        ("NDX", "NDX"),
        ("WTI", "WTI"),
    ];
    for (needle, canonical) in known {
        if has_word(&upper, needle) {
            return Some(canonical.to_string());
        }
    }
    None
}

fn has_word(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let mut offset = 0usize;
    while let Some(rel) = haystack[offset..].find(needle) {
        let start = offset + rel;
        let end = start + needle.len();
        let before_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        let after_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        offset = start + needle.len();
    }
    false
}

fn extract_usd_amount(prompt: &str) -> Option<f64> {
    let bytes = prompt.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'$' {
            let mut end = i + 1;
            let mut cleaned = String::new();
            while end < bytes.len() {
                let c = bytes[end] as char;
                if c.is_ascii_digit() || c == '.' {
                    cleaned.push(c);
                    end += 1;
                } else if c == ',' {
                    end += 1;
                } else {
                    break;
                }
            }
            if let Ok(mut amount) = cleaned.parse::<f64>() {
                if end < bytes.len() && matches!(bytes[end], b'k' | b'K') {
                    amount *= 1_000.0;
                }
                if amount.is_finite() && amount > 0.0 {
                    return Some(amount);
                }
            }
        }
    }
    None
}

fn extract_horizon_hours(lower: &str) -> Option<u32> {
    for token in lower.split_whitespace() {
        let clean = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        if let Some(num) = clean.strip_suffix('h') {
            if let Ok(h) = num.parse::<u32>() {
                if (1..=256).contains(&h) {
                    return Some(h);
                }
            }
        }
    }
    None
}

fn extract_inline_ohlcv_bars(prompt: &str) -> Option<Vec<Value>> {
    let start = prompt.find('[')?;
    let end = prompt.rfind(']')?;
    if end <= start {
        return None;
    }
    let slice = &prompt[start..=end];
    let parsed: Value = serde_json::from_str(slice).ok()?;
    let arr = parsed.as_array()?;
    let looks_like_bars = !arr.is_empty()
        && arr.iter().all(|item| {
            item.get("open").is_some()
                && item.get("high").is_some()
                && item.get("low").is_some()
                && item.get("close").is_some()
        });
    if looks_like_bars {
        Some(arr.clone())
    } else {
        None
    }
}

/// Formats a `markets_forecast` + optional `markets_regime_and_risk` payload cleanly for Chat.
pub fn format_forecast_report(forecast: &Value, risk: Option<&Value>) -> String {
    let symbol = forecast
        .get("symbol")
        .and_then(|v| v.as_str())
        .unwrap_or("BTC-USD");
    let horizon = forecast
        .get("horizon")
        .and_then(|v| v.as_u64())
        .unwrap_or(24);
    let last_close = forecast.get("last_close").and_then(|v| v.as_f64());
    let exp_ret = forecast
        .get("expected_return")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let med_ret = forecast
        .get("median_return")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let pred_vol = forecast
        .get("predicted_volatility")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let regime = forecast
        .get("regime")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    let direction = forecast
        .get("direction")
        .and_then(|v| v.as_str())
        .unwrap_or("neutral");
    let confidence = forecast
        .get("confidence")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let mut lines = vec![format!(
        "Markets Specialist Forecast ({symbol}, {horizon}h horizon)"
    )];
    if let Some(px) = last_close {
        lines.push(format!("Last closed bar: ${px:.2}"));
    }
    if let Some(tq) = forecast
        .get("terminal_quantiles")
        .and_then(|v| v.as_object())
    {
        let q = |k: &str| {
            tq.get(k)
                .and_then(|v| v.as_f64())
                .map(|v| format!("${v:.2}"))
                .unwrap_or_else(|| "n/a".into())
        };
        lines.push(format!(
            "Calibrated quantiles: q10 {} · q25 {} · q50 {} · q75 {} · q90 {}",
            q("q10"),
            q("q25"),
            q("q50"),
            q("q75"),
            q("q90")
        ));
    }
    lines.push(format!(
        "Expected return: {:+.2}% · Median return: {:+.2}% · Horizon vol: {:.2}%",
        exp_ret * 100.0,
        med_ret * 100.0,
        pred_vol * 100.0
    ));
    lines.push(format!(
        "Regime: {regime} · Direction: {direction} · Confidence: {:.0}%",
        confidence * 100.0
    ));

    if let Some(r) = risk {
        if let Some(bounds) = r.get("risk_bounds") {
            let max_frac = bounds
                .get("max_position_fraction")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.20);
            let rec_usd = bounds
                .get("recommended_notional_usd")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let halted = r
                .get("trading_halted")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            lines.push(format!(
                "Risk bounds: max {:.0}% per market · half-Kelly suggested notional ${rec_usd:.2} · halt status: {}",
                max_frac * 100.0,
                if halted { "HALTED" } else { "within limits" }
            ));
        }
    }
    lines.join("\n")
}

/// Formats a `markets_paper_simulate` payload cleanly for Chat.
pub fn format_paper_sim_report(sim: &Value) -> String {
    let symbol = sim
        .get("symbol")
        .and_then(|v| v.as_str())
        .unwrap_or("BTC-USD");
    let side = sim
        .get("side")
        .and_then(|v| v.as_str())
        .unwrap_or("buy")
        .to_ascii_uppercase();
    let notional = sim
        .get("notional_usd")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let exp_pnl = sim
        .get("expected_pnl_usd")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let verdict = sim
        .get("risk_verdict")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");

    let mut lines = vec![format!(
        "Paper Simulation ({side} {symbol} · ${notional:.2} · zero live funds mutated)"
    )];
    if let Some(pq) = sim.get("pnl_quantiles_usd").and_then(|v| v.as_object()) {
        let q = |k: &str| {
            pq.get(k)
                .and_then(|v| v.as_f64())
                .map(|v| format!("{v:+.2}"))
                .unwrap_or_else(|| "n/a".into())
        };
        lines.push(format!(
            "PnL quantiles (USD): q10 {} · q50 {} · q90 {} · Expected: {:+.2}",
            q("q10"),
            q("q50"),
            q("q90"),
            exp_pnl
        ));
    }
    lines.push(format!("Risk verdict: {verdict}"));
    lines.join("\n")
}

/// Executes a `Markets Specialist` turn against the local Streamable HTTP MCP sidecar,
/// enforcing the capital-safety `"Needs you"` gate for `markets_propose_trade` and returning
/// honest offline guidance (zero fake/synthetic numbers) when the local sidecar is not running.
pub fn execute_markets_turn(prompt: &str, endpoint: &str) -> MarketsTurnOutput {
    let parsed = parse_markets_prompt(prompt);
    let client = StreamableHttpMcpClient::new(endpoint);

    // 1. Capital Safety Gate: ANY trade proposal intercepts BEFORE calling a destructive MCP tool!
    if let MarketsPromptAction::ProposeTrade {
        ref side,
        notional_usd,
        ref order_type,
        stop_loss,
        take_profit,
    } = parsed.action
    {
        let args = json!({
            "symbol": parsed.symbol,
            "side": side,
            "notional_usd": notional_usd,
            "order_type": order_type,
            "stop_loss": stop_loss,
            "take_profit": take_profit,
            "rationale": parsed.rationale,
        });
        let pending =
            build_pending_approval_from_args("markets_propose_trade", &args, &client.endpoint);
        let approval_item = pending.to_approval_item();
        let reply = format!(
            "Capital Safety Gate triggered for `markets_propose_trade` (destructiveHint: true).\n\nNo order was submitted and zero funds moved. Review the approval card below in this conversation to inspect symbol ({}), side ({}), size (${:.2} {}), and risk bounds (max 20% per market, 1.0x leverage cap, 3% daily stop, 20% drawdown halt), then Approve or Hold.",
            pending.symbol,
            pending.side.to_ascii_uppercase(),
            pending.notional_usd,
            pending.order_type
        );
        return MarketsTurnOutput {
            reply,
            engine_label: "Markets Specialist · Capital Gate".into(),
            pending_approval: Some(approval_item),
        };
    }

    // 2. Probe local MCP sidecar (`initialize` + `tools/list`).
    let server_info = match client.initialize() {
        Ok(info) => info,
        Err(err) => {
            return MarketsTurnOutput {
                reply: format!(
                    "Edel Markets is not reachable at {}.\n\nDetails: {err}\n\nTo run real calibrated forecasts and risk bounds (with zero external LLM calls and zero synthetic numbers):\n1. Connect Edel Markets in Plugins (MainNet: https://mcp.edel-api.xyz/mcp).\n2. Configure your Bearer key or op:// reference in Plugins.\n3. Attach closed OHLCV bars with + and re-send your prompt.",
                    client.endpoint
                ),
                engine_label: "Markets Specialist · Local MCP offline".into(),
                pending_approval: None,
            };
        }
    };

    let tools = client.list_tools().unwrap_or_default();
    let Some(bars) = parsed.inline_bars else {
        let tool_list: String = if tools.is_empty() {
            "markets_forecast, markets_regime_and_risk, markets_paper_simulate, markets_propose_trade (gated)".into()
        } else {
            tools
                .iter()
                .map(|t| {
                    if t.is_destructive() {
                        format!("{} (destructiveHint: true · Approval required)", t.name)
                    } else {
                        format!("{} (read-only)", t.name)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        return MarketsTurnOutput {
            reply: format!(
                "Connected to local MCP sidecar `{}` v{} at {} (zero data sent to external LLMs).\n\nAvailable tools: {tool_list}.\n\nAttach a closed-bar OHLCV JSON array with + (or paste bars in JSON) to compute real calibrated {} quantiles, volatility regime, and half-Kelly risk bounds without synthetic numbers. To stage a human-gated order card inline in this chat, ask e.g. \"Propose a $5,000 limit buy on {}\".",
                server_info.name, server_info.version, client.endpoint, parsed.symbol, parsed.symbol
            ),
            engine_label: format!("Markets Specialist · Local MCP ({})", server_info.name),
            pending_approval: None,
        };
    };

    // 3. Execute read-only specialist tool(s) over Streamable HTTP MCP.
    match parsed.action {
        MarketsPromptAction::Forecast => {
            let f_args = json!({
                "symbol": parsed.symbol,
                "bars": bars,
                "horizon": parsed.horizon,
            });
            match client.call_tool_guarded("markets_forecast", f_args, &tools) {
                Ok(GuardedToolOutcome::Executed(res)) if !res.is_error => {
                    let forecast_val = res.structured.unwrap_or_else(|| json!({}));
                    let risk_args = json!({
                        "symbol": parsed.symbol,
                        "bars": bars,
                        "expected_return": forecast_val.get("expected_return"),
                        "predicted_volatility": forecast_val.get("predicted_volatility"),
                        "horizon": parsed.horizon,
                    });
                    let risk_val = client
                        .call_tool_guarded("markets_regime_and_risk", risk_args, &tools)
                        .ok()
                        .and_then(|out| match out {
                            GuardedToolOutcome::Executed(r) if !r.is_error => r.structured,
                            _ => None,
                        });
                    MarketsTurnOutput {
                        reply: format_forecast_report(&forecast_val, risk_val.as_ref()),
                        engine_label: format!(
                            "Markets Specialist · Local MCP ({})",
                            server_info.name
                        ),
                        pending_approval: None,
                    }
                }
                Ok(GuardedToolOutcome::Executed(res)) => MarketsTurnOutput {
                    reply: format!("MCP tool error: {}", res.text),
                    engine_label: "Markets Specialist · Local MCP error".into(),
                    pending_approval: None,
                },
                Ok(GuardedToolOutcome::RequiresHumanApproval(pending)) => MarketsTurnOutput {
                    reply: "Action requires your approval below in this chat.".into(),
                    engine_label: "Markets Specialist · Capital Gate".into(),
                    pending_approval: Some(pending.to_approval_item()),
                },
                Err(err) => MarketsTurnOutput {
                    reply: format!("Edel Markets call failed: {err}"),
                    engine_label: "Markets Specialist · Local MCP error".into(),
                    pending_approval: None,
                },
            }
        }
        MarketsPromptAction::RegimeAndRisk => {
            let r_args = json!({
                "symbol": parsed.symbol,
                "bars": bars,
                "horizon": parsed.horizon,
            });
            match client.call_tool_guarded("markets_regime_and_risk", r_args, &tools) {
                Ok(GuardedToolOutcome::Executed(res)) if !res.is_error => {
                    let val = res.structured.unwrap_or_else(|| json!({}));
                    let regime = val
                        .get("regime")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown");
                    let halt = val
                        .get("halt_reason")
                        .and_then(|v| v.as_str())
                        .unwrap_or("within_limits");
                    let max_notional = val
                        .get("risk_bounds")
                        .and_then(|b| b.get("max_notional_usd"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(20_000.0);
                    let rec_notional = val
                        .get("risk_bounds")
                        .and_then(|b| b.get("recommended_notional_usd"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    MarketsTurnOutput {
                        reply: format!(
                            "Markets Regime & Risk ({})\nVolatility regime: {regime}\nHalt status: {halt}\nMax per-market notional (20% cap): ${max_notional:.2}\nHalf-Kelly suggested notional: ${rec_notional:.2}",
                            parsed.symbol
                        ),
                        engine_label: format!("Markets Specialist · Local MCP ({})", server_info.name),
                        pending_approval: None,
                    }
                }
                Ok(GuardedToolOutcome::Executed(res)) => MarketsTurnOutput {
                    reply: format!("MCP tool error: {}", res.text),
                    engine_label: "Markets Specialist · Local MCP error".into(),
                    pending_approval: None,
                },
                Ok(GuardedToolOutcome::RequiresHumanApproval(pending)) => MarketsTurnOutput {
                    reply: "Action requires your approval below in this chat.".into(),
                    engine_label: "Markets Specialist · Capital Gate".into(),
                    pending_approval: Some(pending.to_approval_item()),
                },
                Err(err) => MarketsTurnOutput {
                    reply: format!("Edel Markets call failed: {err}"),
                    engine_label: "Markets Specialist · Local MCP error".into(),
                    pending_approval: None,
                },
            }
        }
        MarketsPromptAction::PaperSimulate { side, notional_usd } => {
            let s_args = json!({
                "symbol": parsed.symbol,
                "bars": bars,
                "side": side,
                "notional_usd": notional_usd,
                "horizon": parsed.horizon,
            });
            match client.call_tool_guarded("markets_paper_simulate", s_args, &tools) {
                Ok(GuardedToolOutcome::Executed(res)) if !res.is_error => {
                    let val = res.structured.unwrap_or_else(|| json!({}));
                    MarketsTurnOutput {
                        reply: format_paper_sim_report(&val),
                        engine_label: format!(
                            "Markets Specialist · Local MCP ({})",
                            server_info.name
                        ),
                        pending_approval: None,
                    }
                }
                Ok(GuardedToolOutcome::Executed(res)) => MarketsTurnOutput {
                    reply: format!("MCP tool error: {}", res.text),
                    engine_label: "Markets Specialist · Local MCP error".into(),
                    pending_approval: None,
                },
                Ok(GuardedToolOutcome::RequiresHumanApproval(pending)) => MarketsTurnOutput {
                    reply: "Action requires your approval below in this chat.".into(),
                    engine_label: "Markets Specialist · Capital Gate".into(),
                    pending_approval: Some(pending.to_approval_item()),
                },
                Err(err) => MarketsTurnOutput {
                    reply: format!("Edel Markets call failed: {err}"),
                    engine_label: "Markets Specialist · Local MCP error".into(),
                    pending_approval: None,
                },
            }
        }
        MarketsPromptAction::ProposeTrade { .. } => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOCK_INITIALIZE_RESP: &str = r#"{
        "jsonrpc": "2.0",
        "id": 1,
        "result": {
            "protocolVersion": "2025-03-26",
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "eigna-markets-sidecar", "version": "0.1.0" }
        }
    }"#;

    const MOCK_TOOLS_LIST_RESP: &str = r#"{
        "jsonrpc": "2.0",
        "id": 2,
        "result": {
            "tools": [
                {
                    "name": "markets_forecast",
                    "description": "Probabilistic quantile forecasting",
                    "inputSchema": { "type": "object" },
                    "annotations": { "readOnlyHint": true, "destructiveHint": false }
                },
                {
                    "name": "markets_regime_and_risk",
                    "description": "Volatility regime and half-Kelly risk limits",
                    "inputSchema": { "type": "object" },
                    "annotations": { "readOnlyHint": true, "destructiveHint": false }
                },
                {
                    "name": "markets_paper_simulate",
                    "description": "Simulate order PnL quantiles",
                    "inputSchema": { "type": "object" },
                    "annotations": { "readOnlyHint": true, "destructiveHint": false }
                },
                {
                    "name": "markets_propose_trade",
                    "description": "Prepare human-gated trade proposal",
                    "inputSchema": { "type": "object" },
                    "annotations": { "readOnlyHint": false, "destructiveHint": true }
                }
            ]
        }
    }"#;

    const MOCK_FORECAST_CALL_RESP: &str = r#"{
        "jsonrpc": "2.0",
        "id": 3,
        "result": {
            "isError": false,
            "content": [{ "type": "text", "text": "{\"symbol\":\"BTC-USD\"}" }],
            "structuredContent": {
                "symbol": "BTC-USD",
                "horizon": 24,
                "last_close": 92500.0,
                "terminal_quantiles": {
                    "q10": 89400.0,
                    "q25": 91100.0,
                    "q50": 93800.0,
                    "q75": 95600.0,
                    "q90": 97900.0
                },
                "expected_return": 0.0145,
                "median_return": 0.0141,
                "predicted_volatility": 0.031,
                "regime": "normal_vol",
                "direction": "bullish",
                "confidence": 0.68
            }
        }
    }"#;

    #[test]
    fn parses_recorded_mcp_initialize_tools_list_and_forecast_responses() {
        let info = parse_initialize_response(MOCK_INITIALIZE_RESP).unwrap();
        assert_eq!(info.name, "eigna-markets-sidecar");
        assert_eq!(info.protocol_version, "2025-03-26");

        let tools = parse_tools_list_response(MOCK_TOOLS_LIST_RESP).unwrap();
        assert_eq!(tools.len(), 4);
        assert!(!tools[0].is_destructive());
        assert!(!tools[1].is_destructive());
        assert!(!tools[2].is_destructive());
        assert!(tools[3].is_destructive());
        assert_eq!(tools[3].name, "markets_propose_trade");

        let call = parse_tools_call_response(MOCK_FORECAST_CALL_RESP).unwrap();
        assert!(!call.is_error);
        let formatted = format_forecast_report(call.structured.as_ref().unwrap(), None);
        assert!(formatted.contains("BTC-USD"));
        assert!(formatted.contains("q50 $93800.00"));
        assert!(formatted.contains("normal_vol"));
    }

    #[test]
    fn destructive_hint_tool_never_auto_executes_and_creates_needs_you_approval() {
        let tools = parse_tools_list_response(MOCK_TOOLS_LIST_RESP).unwrap();
        let client = StreamableHttpMcpClient::new(DEFAULT_MARKETS_MCP_URL);

        // Must intercept BEFORE making any network call!
        let outcome = client
            .call_tool_guarded(
                "markets_propose_trade",
                json!({
                    "symbol": "BTC-USD",
                    "side": "buy",
                    "notional_usd": 5000.0,
                    "order_type": "limit",
                    "stop_loss": 89000.0,
                    "take_profit": 98500.0,
                    "rationale": "Positive median edge inside volatility and drawdown bounds."
                }),
                &tools,
            )
            .unwrap();

        match outcome {
            GuardedToolOutcome::RequiresHumanApproval(pending) => {
                assert_eq!(pending.symbol, "BTC-USD");
                assert_eq!(pending.side, "buy");
                assert_eq!(pending.notional_usd, 5000.0);
                let item = pending.to_approval_item();
                assert_eq!(item.coworker_id, "cw-markets");
                assert_eq!(item.status, "pending");
                assert!(item.title.contains("BUY BTC-USD"));
                assert!(item.detail.contains("destructiveHint: true"));
                assert!(item.detail.contains("max 20% equity"));
            }
            GuardedToolOutcome::Executed(_) => {
                panic!("destructiveHint tool must never execute without human approval");
            }
        }
    }

    #[test]
    fn markets_prompt_parser_detects_trade_proposals_and_simulations() {
        let prop = parse_markets_prompt("Propose a $4,500 limit buy on ETH-USD with risk bounds");
        assert_eq!(prop.symbol, "ETH-USD");
        assert!(matches!(
            prop.action,
            MarketsPromptAction::ProposeTrade {
                ref side,
                notional_usd,
                ..
            } if side == "buy" && (notional_usd - 4500.0).abs() < 0.01
        ));

        let sim = parse_markets_prompt("Paper simulate short $2k SOL-USD over 12h");
        assert_eq!(sim.symbol, "SOL-USD");
        assert_eq!(sim.horizon, 12);
        assert!(matches!(
            sim.action,
            MarketsPromptAction::PaperSimulate {
                ref side,
                notional_usd
            } if side == "sell" && (notional_usd - 2000.0).abs() < 0.01
        ));

        // Trade proposal via execute_markets_turn creates a pending inline approval card without network.
        let turn = execute_markets_turn(
            "Propose a $5,000 limit buy on BTC-USD",
            DEFAULT_MARKETS_MCP_URL,
        );
        let card = turn
            .pending_approval
            .expect("expected pending approval card");
        assert_eq!(card.coworker_id, "cw-markets");
        assert_eq!(card.status, "pending");
        assert!(turn.reply.contains("approval card"));
    }
}
