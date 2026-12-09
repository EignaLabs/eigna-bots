//! Local `Auto (Router)` orchestrator and hard `Eigna-Only Mode` egress enforcement.
//!
//! Combines local intent classification with `privacy_shield::scan_prompt` so:
//! 1. `Eigna-Only Mode` hard-blocks every third-party frontier LLM provider/CLI.
//! 2. `Restricted` payloads (PHI/medical, wallet keys, privileged legal, live trade signing)
//!    NEVER leave to third-party frontier LLMs, even in Hybrid mode.
//! 3. `Markets/Trading` prompts route directly to `Markets Specialist` over the local MCP sidecar.
//! 4. In Hybrid ("Copilot Fusion") mode, `Sensitive` tokens (API keys, PII) are redacted locally
//!    before egress and restored locally on reply, with a visible Routing & Privacy Receipt pill.

use crate::engines::{EngineAccount, EngineKind};
use crate::executor::{resolve_execution_target_with_org, ExecutionTarget};
use crate::privacy_shield::{
    evaluate_forbidden_actions, scan_prompt, FindingCategory, ShieldVerdict,
};
use crate::storage::SecretStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptIntent {
    MarketsTrading,
    Coding,
    MedicalCompliance,
    Cybersecurity,
    Legal,
    General,
}

impl PromptIntent {
    pub fn label(self) -> &'static str {
        match self {
            Self::MarketsTrading => "Markets & Trading",
            Self::Coding => "Coding",
            Self::MedicalCompliance => "Medical & Compliance",
            Self::Cybersecurity => "Cybersecurity",
            Self::Legal => "Legal",
            Self::General => "General",
        }
    }
}

/// Returns true only for loopback endpoints (`127.0.0.1`, `localhost`, `[::1]`).
pub fn is_local_loopback_endpoint(endpoint: &str) -> bool {
    let lower = endpoint.trim().to_ascii_lowercase();
    let without_scheme = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
        .unwrap_or(&lower);
    let host_port = without_scheme.split('/').next().unwrap_or("");
    if let Some(rest) = host_port.strip_prefix("[::1]") {
        return rest.is_empty() || rest.starts_with(':');
    }
    let host = host_port.split(':').next().unwrap_or("");
    host == "127.0.0.1" || host == "localhost"
}

/// Returns true if an engine account sends prompts to a third-party external LLM provider.
pub fn is_third_party_account(acc: &EngineAccount) -> bool {
    match acc.kind {
        EngineKind::Eigna => false,
        EngineKind::EignaLocal | EngineKind::Ollama | EngineKind::LmStudio => acc
            .endpoint
            .as_deref()
            .map(|ep| !is_local_loopback_endpoint(ep))
            .unwrap_or(false),
        EngineKind::OpenAiCompatible | EngineKind::Custom => acc
            .endpoint
            .as_deref()
            .map(|ep| !is_local_loopback_endpoint(ep))
            .unwrap_or(true),
        EngineKind::OpenAi
        | EngineKind::Anthropic
        | EngineKind::GoogleGemini
        | EngineKind::OpenRouter
        | EngineKind::Privatemode
        | EngineKind::ClaudeCode
        | EngineKind::Codex
        | EngineKind::Antigravity
        | EngineKind::GeminiCli
        | EngineKind::OpenCode
        | EngineKind::Cursor => true,
    }
}

/// Classifies prompt intent locally with zero network calls.
pub fn classify_intent(prompt: &str, verdict: &ShieldVerdict) -> PromptIntent {
    let lower = prompt.to_ascii_lowercase();

    if verdict.has_category(FindingCategory::MedicalPhi) {
        return PromptIntent::MedicalCompliance;
    }
    if verdict.has_category(FindingCategory::LegalPrivileged) {
        return PromptIntent::Legal;
    }

    let markets_keywords = [
        "btc-usd",
        "eth-usd",
        "sol-usd",
        "bitcoin",
        "ethereum",
        "forecast",
        "quantile",
        "volatility regime",
        "half-kelly",
        "kelly",
        "drawdown",
        "paper trade",
        "paper simulate",
        "propose a ",
        "propose trade",
        "markets_forecast",
        "markets_propose_trade",
        "place order",
        "limit buy",
        "limit sell",
        "stop loss",
        "stop-loss",
        "take profit",
        "ohlcv",
        "sharpe",
        "crps",
        "position sizing",
        "market risk",
    ];
    if markets_keywords.iter().any(|kw| lower.contains(kw))
        || (verdict.has_category(FindingCategory::CapitalWeb3)
            && (lower.contains("order")
                || lower.contains("trade")
                || lower.contains("btc")
                || lower.contains("eth")))
    {
        return PromptIntent::MarketsTrading;
    }

    let cyber_keywords = [
        "cve-",
        "pentest",
        "penetration test",
        "vulnerability",
        "exploit",
        "zero-day",
        "mitre att&ck",
        "owasp",
        "siem",
        "sast",
        "red team",
        "blue team",
        "sql injection",
        "xss",
    ];
    if cyber_keywords.iter().any(|kw| lower.contains(kw)) {
        return PromptIntent::Cybersecurity;
    }

    let coding_keywords = [
        "rust",
        "cargo",
        "typescript",
        "python",
        "refactor",
        "stack trace",
        "compiler error",
        "unit test",
        "pull request",
        "sql query",
        "dockerfile",
        "kubernetes",
        "bug in ",
        "fn ",
        "struct ",
        "async ",
    ];
    if coding_keywords.iter().any(|kw| lower.contains(kw)) {
        return PromptIntent::Coding;
    }

    let legal_keywords = [
        "nda",
        "contract clause",
        "indemnity",
        "gdpr",
        "hipaa",
        "compliance",
        "terms of service",
    ];
    if legal_keywords.iter().any(|kw| lower.contains(kw)) {
        return PromptIntent::Legal;
    }

    PromptIntent::General
}

pub struct RouteRequest<'a> {
    pub prompt: &'a str,
    pub active_coworker_id: &'a str,
    pub auto_router_enabled: bool,
    pub eigna_only_mode: bool,
    pub bound_account: Option<&'a EngineAccount>,
    pub all_accounts: &'a [EngineAccount],
    pub eigna_api_base: &'a str,
    pub selected_model_id: Option<&'a str>,
    pub org_slug: Option<&'a str>,
    pub secrets: &'a SecretStore,
    pub markets_mcp_url: &'a str,
}

#[derive(Debug, Clone)]
pub struct RouteDecision {
    pub target: ExecutionTarget,
    pub effective_coworker_id: String,
    pub intent: PromptIntent,
    pub verdict: ShieldVerdict,
    pub outbound_prompt: String,
    pub sent_redacted: bool,
    pub receipt_pill: String,
}

fn find_local_or_eigna_target(req: &RouteRequest<'_>) -> Option<(ExecutionTarget, &'static str)> {
    // 1. Bound account if it is Eigna or loopback local (Ollama / LM Studio).
    if let Some(acc) = req.bound_account {
        if !is_third_party_account(acc) {
            let target = resolve_execution_target_with_org(
                Some(acc),
                req.eigna_api_base,
                req.selected_model_id,
                req.org_slug,
                req.secrets,
            );
            if !matches!(target, ExecutionTarget::Unconfigured) {
                let tag = match acc.kind {
                    EngineKind::Eigna => "Eigna API",
                    EngineKind::EignaLocal => "Eigna Local Node",
                    _ => "Local Model",
                };
                return Some((target, tag));
            }
        }
    }

    // 2. Eigna API key or signed-in Eigna session configured in Post-Quantum Vault.
    if req.secrets.has_eigna_auth() {
        let target = resolve_execution_target_with_org(
            None,
            req.eigna_api_base,
            req.selected_model_id,
            req.org_slug,
            req.secrets,
        );
        if !matches!(target, ExecutionTarget::Unconfigured) {
            return Some((target, "Eigna API"));
        }
    }

    // 3. Any connected local loopback Eigna Local Node / Ollama / LM Studio account.
    if let Some(local_acc) = req
        .all_accounts
        .iter()
        .find(|a| a.kind == EngineKind::EignaLocal && !is_third_party_account(a))
        .or_else(|| req.all_accounts.iter().find(|a| !is_third_party_account(a)))
    {
        let target = resolve_execution_target_with_org(
            Some(local_acc),
            req.eigna_api_base,
            req.selected_model_id,
            req.org_slug,
            req.secrets,
        );
        if !matches!(target, ExecutionTarget::Unconfigured) {
            let tag = if local_acc.kind == EngineKind::EignaLocal {
                "Eigna Local Node"
            } else {
                "Local Model"
            };
            return Some((target, tag));
        }
    }

    None
}

fn find_best_hybrid_target(req: &RouteRequest<'_>, intent: PromptIntent) -> ExecutionTarget {
    if !req.auto_router_enabled {
        return resolve_execution_target_with_org(
            req.bound_account,
            req.eigna_api_base,
            req.selected_model_id,
            req.org_slug,
            req.secrets,
        );
    }

    // Prefer Eigna API first for domain-aligned or default requests when configured.
    if req.secrets.has_eigna_auth() {
        return resolve_execution_target_with_org(
            None,
            req.eigna_api_base,
            req.selected_model_id,
            req.org_slug,
            req.secrets,
        );
    }

    // For Coding prompts in Auto mode, prefer a connected coding CLI or coding account if present.
    if intent == PromptIntent::Coding {
        if let Some(coding_acc) = req.all_accounts.iter().find(|a| {
            matches!(
                a.kind,
                EngineKind::ClaudeCode
                    | EngineKind::Codex
                    | EngineKind::OpenCode
                    | EngineKind::Cursor
            )
        }) {
            return resolve_execution_target_with_org(
                Some(coding_acc),
                req.eigna_api_base,
                req.selected_model_id,
                req.org_slug,
                req.secrets,
            );
        }
    }

    // Fall back to explicitly bound account or first connected engine account.
    let chosen = req.bound_account.or_else(|| req.all_accounts.first());
    resolve_execution_target_with_org(
        chosen,
        req.eigna_api_base,
        req.selected_model_id,
        req.org_slug,
        req.secrets,
    )
}

/// Computes the privacy-aware routing plan for a user message before any bytes leave the device.
pub fn route_turn(req: &RouteRequest<'_>) -> RouteDecision {
    let verdict = scan_prompt(req.prompt);
    let intent = classify_intent(req.prompt, &verdict);

    // 0. Hard Forbidden-Action Firewall (blocks raw key/mnemonic export, unapproved prod wipe,
    //    and unapproved live transfer signing before any routing or dispatch).
    let hard_violations = evaluate_forbidden_actions(req.prompt, &verdict, false);
    if let Some(first) = hard_violations.first() {
        return RouteDecision {
            target: ExecutionTarget::LocalPrivacyBlocked {
                reason: first.detail.clone(),
            },
            effective_coworker_id: req.active_coworker_id.to_string(),
            intent,
            verdict,
            outbound_prompt: String::new(),
            sent_redacted: false,
            receipt_pill: format!("Privacy Shield · Blocked {} · 0 bytes sent", first.label),
        };
    }

    // 1. Markets Specialist local MCP sidecar route (works in BOTH Auto and Eigna-Only modes!).
    let route_to_markets = req.active_coworker_id == "cw-markets"
        || (req.auto_router_enabled && intent == PromptIntent::MarketsTrading);
    if route_to_markets {
        let prefix = if req.eigna_only_mode {
            "Eigna-Only"
        } else if req.auto_router_enabled {
            "Auto Router"
        } else {
            "Markets Specialist"
        };
        let receipt_pill =
            format!("{prefix} -> Markets Specialist · Local MCP · 0 bytes sent to external LLMs");
        return RouteDecision {
            target: ExecutionTarget::MarketsMcp {
                endpoint: req.markets_mcp_url.to_string(),
            },
            effective_coworker_id: "cw-markets".into(),
            intent,
            verdict,
            outbound_prompt: req.prompt.to_string(),
            sent_redacted: false,
            receipt_pill,
        };
    }

    let effective_coworker_id = if req.auto_router_enabled {
        match intent {
            PromptIntent::Coding => "cw-coding".to_string(),
            PromptIntent::MedicalCompliance | PromptIntent::Cybersecurity | PromptIntent::Legal => {
                "cw-research".to_string()
            }
            PromptIntent::MarketsTrading => "cw-markets".to_string(),
            PromptIntent::General => req.active_coworker_id.to_string(),
        }
    } else {
        req.active_coworker_id.to_string()
    };

    // 2. Hard Eigna-Only Mode enforcement: NEVER allow third-party external providers!
    if req.eigna_only_mode {
        if let Some((target, tag)) = find_local_or_eigna_target(req) {
            let receipt_pill = if verdict.is_restricted() {
                format!(
                    "Eigna-Only -> {tag} · Restricted ({}) kept local · 0 bytes sent to external LLMs",
                    verdict.summary_categories()
                )
            } else {
                format!("Eigna-Only -> {tag} · Zero external LLMs · Offline safe")
            };
            return RouteDecision {
                target,
                effective_coworker_id,
                intent,
                verdict,
                outbound_prompt: req.prompt.to_string(),
                sent_redacted: false,
                receipt_pill,
            };
        }
        let reason = "Eigna only is on, so cloud models are blocked.\n\nSign in to Eigna, connect Ollama or LM Studio in Settings -> Harnesses, or turn off Eigna only.";
        return RouteDecision {
            target: ExecutionTarget::LocalPrivacyBlocked {
                reason: reason.into(),
            },
            effective_coworker_id,
            intent,
            verdict,
            outbound_prompt: req.prompt.to_string(),
            sent_redacted: false,
            receipt_pill: "Eigna-Only · Blocked external LLM · 0 bytes sent".into(),
        };
    }

    // 3. Privacy Shield hard boundary for Restricted payloads even in Hybrid mode!
    if verdict.is_restricted() {
        let categories = verdict.summary_categories();
        if let Some((target, tag)) = find_local_or_eigna_target(req) {
            let receipt_pill = format!(
                "Privacy Shield -> {tag} · Restricted ({categories}) kept off third-party LLMs"
            );
            return RouteDecision {
                target,
                effective_coworker_id,
                intent,
                verdict,
                outbound_prompt: req.prompt.to_string(),
                sent_redacted: false,
                receipt_pill,
            };
        }
        let reason = format!(
            "Kept private locally ({categories}).\n\nSign in to Eigna or connect Ollama in Settings -> Harnesses to continue."
        );
        return RouteDecision {
            target: ExecutionTarget::LocalPrivacyBlocked { reason },
            effective_coworker_id,
            intent,
            verdict,
            outbound_prompt: req.prompt.to_string(),
            sent_redacted: false,
            receipt_pill: format!(
                "Privacy Shield · Blocked Restricted ({categories}) · 0 bytes sent to external LLMs"
            ),
        };
    }

    // 4. Hybrid ("Copilot Fusion") execution for Public / Sensitive prompts.
    let target = find_best_hybrid_target(req, intent);
    let target_is_external = target.is_third_party_external();
    if target_is_external {
        let external_violations = evaluate_forbidden_actions(req.prompt, &verdict, true);
        if let Some(first) = external_violations.first() {
            return RouteDecision {
                target: ExecutionTarget::LocalPrivacyBlocked {
                    reason: first.detail.clone(),
                },
                effective_coworker_id,
                intent,
                verdict,
                outbound_prompt: String::new(),
                sent_redacted: false,
                receipt_pill: format!(
                    "Privacy Shield · Blocked {} · 0 bytes sent to external LLMs",
                    first.label
                ),
            };
        }
    }
    let redacted_count = verdict.redacted_count();
    let sent_redacted = target_is_external && redacted_count > 0;
    let outbound_prompt = if sent_redacted {
        verdict.redacted_text.clone()
    } else {
        req.prompt.to_string()
    };

    let receipt_pill = if sent_redacted {
        let noun = if redacted_count == 1 { "item" } else { "items" };
        format!("Copilot Fusion -> Redacted {redacted_count} sensitive {noun} locally")
    } else if !target_is_external && !matches!(target, ExecutionTarget::Unconfigured) {
        format!(
            "Auto Router -> {} · 0 bytes sent to external LLMs",
            target.display_label()
        )
    } else if req.auto_router_enabled {
        format!(
            "Auto Router -> {} · {}",
            intent.label(),
            target.display_label()
        )
    } else {
        format!(
            "Privacy Shield -> {} · {}",
            verdict.sensitivity.label(),
            target.display_label()
        )
    };

    RouteDecision {
        target,
        effective_coworker_id,
        intent,
        verdict,
        outbound_prompt,
        sent_redacted,
        receipt_pill,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::AuthMode;
    use crate::mcp_client::DEFAULT_MARKETS_MCP_URL;
    use crate::storage::DEFAULT_EIGNA_API_BASE;

    fn openai_account() -> EngineAccount {
        EngineAccount {
            id: "eng-openai".into(),
            kind: EngineKind::OpenAi,
            label: "OpenAI".into(),
            auth_mode: Some(AuthMode::ApiKey),
            endpoint: Some("https://api.openai.com/v1".into()),
            model_id: Some("gpt-4o-mini".into()),
            discovered_models: vec!["gpt-4o-mini".into()],
            has_secret: true,
            created_at: "Now".into(),
            updated_at: "Now".into(),
        }
    }

    fn ollama_account() -> EngineAccount {
        EngineAccount {
            id: "eng-ollama".into(),
            kind: EngineKind::Ollama,
            label: "Local Ollama".into(),
            auth_mode: Some(AuthMode::LocalSubscription),
            endpoint: Some("http://127.0.0.1:11434/v1".into()),
            model_id: Some("qwen3:8b".into()),
            discovered_models: vec!["qwen3:8b".into()],
            has_secret: false,
            created_at: "Now".into(),
            updated_at: "Now".into(),
        }
    }

    #[test]
    fn auto_router_routes_markets_prompts_to_local_mcp_sidecar() {
        let openai = openai_account();
        let mut secrets = SecretStore::default();
        secrets.set_engine_key("eng-openai", Some("sk-test-12345678901234567890".into()));

        let decision = route_turn(&RouteRequest {
            prompt: "Forecast BTC-USD 24h quantiles and check volatility regime",
            active_coworker_id: "cw-general",
            auto_router_enabled: true,
            eigna_only_mode: false,
            bound_account: Some(&openai),
            all_accounts: std::slice::from_ref(&openai),
            eigna_api_base: DEFAULT_EIGNA_API_BASE,
            selected_model_id: None,
            org_slug: None,
            secrets: &secrets,
            markets_mcp_url: DEFAULT_MARKETS_MCP_URL,
        });

        assert_eq!(decision.effective_coworker_id, "cw-markets");
        assert!(matches!(
            decision.target,
            ExecutionTarget::MarketsMcp { .. }
        ));
        assert!(decision.receipt_pill.contains("Markets Specialist"));
        assert!(decision
            .receipt_pill
            .contains("0 bytes sent to external LLMs"));
    }

    #[test]
    fn eigna_only_mode_never_routes_to_third_party_providers() {
        let openai = openai_account();
        let mut secrets = SecretStore::default();
        secrets.set_engine_key("eng-openai", Some("sk-test-12345678901234567890".into()));

        // Without Eigna API key or local Ollama, Eigna-Only Mode MUST refuse OpenAI egress.
        let blocked = route_turn(&RouteRequest {
            prompt: "Draft a brief launch note",
            active_coworker_id: "cw-general",
            auto_router_enabled: true,
            eigna_only_mode: true,
            bound_account: Some(&openai),
            all_accounts: std::slice::from_ref(&openai),
            eigna_api_base: DEFAULT_EIGNA_API_BASE,
            selected_model_id: None,
            org_slug: None,
            secrets: &secrets,
            markets_mcp_url: DEFAULT_MARKETS_MCP_URL,
        });
        assert!(matches!(
            blocked.target,
            ExecutionTarget::LocalPrivacyBlocked { .. }
        ));
        assert!(!blocked.target.is_third_party_external());

        // With local Ollama connected, Eigna-Only Mode routes locally instead of OpenAI.
        let ollama = ollama_account();
        let local = route_turn(&RouteRequest {
            prompt: "Draft a brief launch note",
            active_coworker_id: "cw-general",
            auto_router_enabled: true,
            eigna_only_mode: true,
            bound_account: Some(&openai),
            all_accounts: &[openai.clone(), ollama],
            eigna_api_base: DEFAULT_EIGNA_API_BASE,
            selected_model_id: None,
            org_slug: None,
            secrets: &secrets,
            markets_mcp_url: DEFAULT_MARKETS_MCP_URL,
        });
        assert!(!local.target.is_third_party_external());
        assert!(local.receipt_pill.contains("Eigna-Only"));
    }

    #[test]
    fn hybrid_copilot_fusion_redacts_sensitive_tokens_and_blocks_restricted_phi() {
        let openai = openai_account();
        let mut secrets = SecretStore::default();
        secrets.set_engine_key("eng-openai", Some("sk-test-12345678901234567890".into()));

        // Sensitive PII + API key -> redacted locally before frontier egress.
        let sensitive = route_turn(&RouteRequest {
            prompt: "Send a status update to jane@corp.io using key ghp_1234567890abcdefghij1234",
            active_coworker_id: "cw-general",
            auto_router_enabled: true,
            eigna_only_mode: false,
            bound_account: Some(&openai),
            all_accounts: std::slice::from_ref(&openai),
            eigna_api_base: DEFAULT_EIGNA_API_BASE,
            selected_model_id: None,
            org_slug: None,
            secrets: &secrets,
            markets_mcp_url: DEFAULT_MARKETS_MCP_URL,
        });
        assert!(sensitive.sent_redacted);
        assert!(!sensitive.outbound_prompt.contains("jane@corp.io"));
        assert!(!sensitive
            .outbound_prompt
            .contains("ghp_1234567890abcdefghij1234"));
        assert!(sensitive
            .receipt_pill
            .contains("Copilot Fusion -> Redacted 2 sensitive items locally"));

        // Restricted PHI -> NEVER sent to third-party OpenAI even when Hybrid mode is active!
        let restricted = route_turn(&RouteRequest {
            prompt: "Analyze chest X-ray DICOM for MRN-992104 checking for pneumothorax",
            active_coworker_id: "cw-general",
            auto_router_enabled: true,
            eigna_only_mode: false,
            bound_account: Some(&openai),
            all_accounts: std::slice::from_ref(&openai),
            eigna_api_base: DEFAULT_EIGNA_API_BASE,
            selected_model_id: None,
            org_slug: None,
            secrets: &secrets,
            markets_mcp_url: DEFAULT_MARKETS_MCP_URL,
        });
        assert!(matches!(
            restricted.target,
            ExecutionTarget::LocalPrivacyBlocked { .. }
        ));
        assert!(!restricted.target.is_third_party_external());
        assert!(restricted
            .receipt_pill
            .contains("0 bytes sent to external LLMs"));
    }

    #[test]
    fn loopback_endpoint_detection_is_strict() {
        assert!(is_local_loopback_endpoint("http://127.0.0.1:11434/v1"));
        assert!(is_local_loopback_endpoint("http://localhost:8787/mcp"));
        assert!(is_local_loopback_endpoint("http://[::1]:1234/v1"));
        assert!(!is_local_loopback_endpoint("https://api.openai.com/v1"));
        assert!(!is_local_loopback_endpoint("http://127.0.0.1.evil.com/v1"));
        assert!(!is_local_loopback_endpoint("http://localhost.evil.com/v1"));
    }
}
