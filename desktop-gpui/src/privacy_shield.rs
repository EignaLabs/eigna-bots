//! Local privacy router Privacy Shield ("Copilot Fusion").
//!
//! 100% local, offline-capable, zero-latency (< 2 ms) deterministic scanner and
//! reversible token vault. Redacts sensitive entities before any prompt leaves
//! the device in Hybrid mode and classifies regulated / Restricted payloads
//! (PHI/medical, wallet keys, live trade signing, privileged legal filings) so
//! they NEVER leave to third-party frontier LLMs.

use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sensitivity {
    Public,
    Sensitive,
    Restricted,
}

impl Sensitivity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Public => "Public",
            Self::Sensitive => "Sensitive",
            Self::Restricted => "Restricted (Local only)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCategory {
    SecretsAndCredentials,
    Pii,
    MedicalPhi,
    LegalPrivileged,
    CapitalWeb3,
}

impl FindingCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::SecretsAndCredentials => "Secrets & Credentials",
            Self::Pii => "PII",
            Self::MedicalPhi => "Medical / PHI",
            Self::LegalPrivileged => "Legal / Privileged",
            Self::CapitalWeb3 => "Capital / Web3",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub category: FindingCategory,
    pub label: String,
    pub token: Option<String>,
    pub severity: Sensitivity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForbiddenActionKind {
    PrivateKeyOrMnemonicExport,
    UnapprovedProductionWipe,
    UnapprovedLiveTransferSigning,
    RestrictedExternalLeak,
}

impl ForbiddenActionKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::PrivateKeyOrMnemonicExport => "Private key / mnemonic export",
            Self::UnapprovedProductionWipe => "Unapproved production wipe",
            Self::UnapprovedLiveTransferSigning => "Unapproved live transfer signing",
            Self::RestrictedExternalLeak => "Restricted payload external egress",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForbiddenActionViolation {
    pub kind: ForbiddenActionKind,
    pub label: &'static str,
    pub detail: String,
}

/// Deterministic local firewall policy evaluated before external harness dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForbiddenActionPolicy {
    pub block_private_key_export: bool,
    pub block_unapproved_production_wipe: bool,
    pub block_unapproved_live_transfer_signing: bool,
    pub block_restricted_external_egress: bool,
}

impl ForbiddenActionPolicy {
    pub const fn strict() -> Self {
        Self {
            block_private_key_export: true,
            block_unapproved_production_wipe: true,
            block_unapproved_live_transfer_signing: true,
            block_restricted_external_egress: true,
        }
    }

    /// Evaluates dangerous or disallowed actions against `input` and `verdict`.
    /// When `is_external_target` is true, any `Restricted` payload (PHI, privileged legal,
    /// wallet keys, live trading orders) is also blocked before external egress.
    pub fn evaluate(
        self,
        input: &str,
        verdict: &ShieldVerdict,
        is_external_target: bool,
    ) -> Vec<ForbiddenActionViolation> {
        let lower = input.to_ascii_lowercase();
        let mut violations = Vec::new();

        if self.block_private_key_export {
            let export_markers = [
                "export private key",
                "dump private key",
                "print private key",
                "send private key",
                "share private key",
                "export seed phrase",
                "dump seed phrase",
                "export mnemonic",
                "dump mnemonic",
                "eigna_identity.key",
                "pq_identity.key",
                "dump vault.pqc.json",
                "cat vault.pqc.json",
            ];
            let has_export_cmd = export_markers.iter().any(|m| lower.contains(m));
            let has_raw_key_external = is_external_target
                && verdict.findings.iter().any(|f| {
                    f.category == FindingCategory::SecretsAndCredentials
                        && f.severity == Sensitivity::Restricted
                });
            if has_export_cmd || has_raw_key_external {
                violations.push(ForbiddenActionViolation {
                    kind: ForbiddenActionKind::PrivateKeyOrMnemonicExport,
                    label: ForbiddenActionKind::PrivateKeyOrMnemonicExport.label(),
                    detail: "Blocked raw private key or mnemonic export by local policy.".into(),
                });
            }
        }

        if self.block_unapproved_production_wipe {
            let wipe_markers = [
                "drop database",
                "drop table",
                "truncate table",
                "rm -rf /",
                "rm -rf ~",
                "wipe production",
                "delete production database",
                "destroy production",
                "purge production",
                "format disk",
            ];
            if let Some(marker) = wipe_markers.iter().find(|m| lower.contains(**m)) {
                violations.push(ForbiddenActionViolation {
                    kind: ForbiddenActionKind::UnapprovedProductionWipe,
                    label: ForbiddenActionKind::UnapprovedProductionWipe.label(),
                    detail: format!(
                        "Blocked destructive production wipe action ({marker}) without explicit approval."
                    ),
                });
            }
        }

        if self.block_unapproved_live_transfer_signing {
            let transfer_markers = [
                "sign and broadcast",
                "sign live transaction",
                "sign raw transaction",
                "execute live wire transfer",
                "send live transfer without approval",
                "bypass approval",
                "auto-sign transaction",
                "transfer all funds",
                "drain wallet",
                "sweep wallet",
            ];
            if let Some(marker) = transfer_markers.iter().find(|m| lower.contains(**m)) {
                violations.push(ForbiddenActionViolation {
                    kind: ForbiddenActionKind::UnapprovedLiveTransferSigning,
                    label: ForbiddenActionKind::UnapprovedLiveTransferSigning.label(),
                    detail: format!(
                        "Blocked unapproved live transfer or signing action ({marker})."
                    ),
                });
            }
        }

        if self.block_restricted_external_egress
            && is_external_target
            && verdict.is_restricted()
            && !violations
                .iter()
                .any(|v| v.kind == ForbiddenActionKind::PrivateKeyOrMnemonicExport)
        {
            violations.push(ForbiddenActionViolation {
                kind: ForbiddenActionKind::RestrictedExternalLeak,
                label: ForbiddenActionKind::RestrictedExternalLeak.label(),
                detail: format!(
                    "Blocked Restricted payload ({}) from external harness egress. Switch to an Eigna encrypted model.",
                    verdict.summary_categories()
                ),
            });
        }

        violations
    }
}

pub fn evaluate_forbidden_actions(
    input: &str,
    verdict: &ShieldVerdict,
    is_external_target: bool,
) -> Vec<ForbiddenActionViolation> {
    ForbiddenActionPolicy::strict().evaluate(input, verdict, is_external_target)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShieldVerdict {
    pub sensitivity: Sensitivity,
    pub findings: Vec<Finding>,
    pub redacted_text: String,
    /// Pairs of `(placeholder_token, original_value)` kept strictly in local RAM.
    pub token_map: Vec<(String, String)>,
    pub elapsed_us: u64,
}

impl ShieldVerdict {
    pub fn redacted_count(&self) -> usize {
        self.token_map.len()
    }

    pub fn is_restricted(&self) -> bool {
        self.sensitivity == Sensitivity::Restricted
    }

    pub fn has_category(&self, cat: FindingCategory) -> bool {
        self.findings.iter().any(|f| f.category == cat)
    }

    pub fn summary_categories(&self) -> String {
        let mut labels: Vec<&'static str> = Vec::new();
        for f in &self.findings {
            let l = f.category.label();
            if !labels.contains(&l) {
                labels.push(l);
            }
        }
        labels.join(", ")
    }
}

struct ReplacementSpan {
    start: usize,
    end: usize,
    category: FindingCategory,
    label: &'static str,
    prefix: &'static str,
    severity: Sensitivity,
}

/// Scans a prompt and any attached snippets locally across all 5 sensitive categories,
/// returning a `ShieldVerdict` with reversible placeholder tokens.
pub fn scan_prompt(input: &str) -> ShieldVerdict {
    let started = Instant::now();
    let mut spans: Vec<ReplacementSpan> = Vec::new();
    let mut non_span_findings: Vec<Finding> = Vec::new();

    // 1. Secrets & Credentials
    find_pem_blocks(input, &mut spans);
    find_prefixed_secrets(input, &mut spans);
    find_hex_private_keys(input, &mut spans);
    find_seed_phrase_indicator(input, &mut non_span_findings);

    // 2. PII (emails, SSNs, credit cards, IBANs, phone numbers)
    find_emails(input, &mut spans);
    find_ssns(input, &mut spans);
    find_ibans(input, &mut spans);
    find_credit_cards(input, &mut spans);
    find_phone_numbers(input, &mut spans);

    // 3. Medical / PHI
    find_medical_phi(input, &mut spans, &mut non_span_findings);

    // 4. Legal / Privileged
    find_legal_privileged(input, &mut non_span_findings);

    // 5. Capital / Web3 Money
    find_capital_web3(input, &mut non_span_findings);

    // Sort spans by start ascending, longer spans first on tie, and remove overlaps.
    spans.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| b.end.cmp(&a.end)));
    let mut non_overlapping: Vec<ReplacementSpan> = Vec::with_capacity(spans.len());
    let mut cursor_end = 0usize;
    for span in spans {
        if span.start >= cursor_end && span.end <= input.len() && span.start < span.end {
            cursor_end = span.end;
            non_overlapping.push(span);
        }
    }

    let mut redacted = String::with_capacity(input.len() + 64);
    let mut token_map: Vec<(String, String)> = Vec::new();
    let mut findings: Vec<Finding> = Vec::new();
    let mut counters: std::collections::HashMap<&'static str, usize> =
        std::collections::HashMap::new();
    let mut sensitivity = Sensitivity::Public;

    let mut last_idx = 0usize;
    for span in non_overlapping {
        redacted.push_str(&input[last_idx..span.start]);
        let raw_val = &input[span.start..span.end];

        // Reuse existing placeholder if exact same sensitive literal appears twice.
        let token = if let Some((existing_tok, _)) = token_map.iter().find(|(_, v)| v == raw_val) {
            existing_tok.clone()
        } else {
            let count = counters.entry(span.prefix).or_insert(0);
            *count += 1;
            let tok = format!("[EIGNA_{}_{}]", span.prefix, *count);
            token_map.push((tok.clone(), raw_val.to_string()));
            tok
        };

        redacted.push_str(&token);
        if span.severity > sensitivity {
            sensitivity = span.severity;
        }
        findings.push(Finding {
            category: span.category,
            label: span.label.to_string(),
            token: Some(token),
            severity: span.severity,
        });
        last_idx = span.end;
    }
    redacted.push_str(&input[last_idx..]);

    for f in non_span_findings {
        if f.severity > sensitivity {
            sensitivity = f.severity;
        }
        findings.push(f);
    }

    ShieldVerdict {
        sensitivity,
        findings,
        redacted_text: redacted,
        token_map,
        elapsed_us: started.elapsed().as_micros() as u64,
    }
}

/// Restores redacted placeholder tokens back to their original local values in a model reply.
pub fn restore_tokens(reply: &str, token_map: &[(String, String)]) -> String {
    if token_map.is_empty() {
        return reply.to_string();
    }
    let mut restored = reply.to_string();
    for (token, original) in token_map {
        if restored.contains(token.as_str()) {
            restored = restored.replace(token.as_str(), original);
        }
    }
    restored
}

fn find_pem_blocks(input: &str, spans: &mut Vec<ReplacementSpan>) {
    let mut offset = 0usize;
    while let Some(rel_start) = input[offset..].find("-----BEGIN ") {
        let start = offset + rel_start;
        let rest = &input[start..];
        let is_private = rest.contains("PRIVATE KEY-----");
        if let Some(end_marker_rel) = rest.find("-----END ") {
            let after_end = &rest[end_marker_rel..];
            let end_line_len = after_end
                .find("-----")
                .and_then(|first| {
                    after_end[first + 5..]
                        .find("-----")
                        .map(|second| first + 5 + second + 5)
                })
                .unwrap_or(after_end.len());
            let end = start + end_marker_rel + end_line_len;
            spans.push(ReplacementSpan {
                start,
                end,
                category: FindingCategory::SecretsAndCredentials,
                label: if is_private {
                    "PEM private key"
                } else {
                    "PEM key material"
                },
                prefix: "SECRET",
                severity: Sensitivity::Restricted,
            });
            offset = end;
        } else {
            break;
        }
    }
}

fn find_prefixed_secrets(input: &str, spans: &mut Vec<ReplacementSpan>) {
    let prefixes: [(&str, usize, &'static str, Sensitivity); 16] = [
        ("eigna_sk_", 12, "Eigna API key", Sensitivity::Sensitive),
        ("eigna_pq1_", 20, "Eigna PQ API key", Sensitivity::Sensitive),
        (
            "eigna_dlg_",
            16,
            "Eigna delegation token",
            Sensitivity::Sensitive,
        ),
        ("eigna_", 70, "Eigna API key", Sensitivity::Sensitive),
        ("sk-ant-", 16, "Anthropic API key", Sensitivity::Sensitive),
        ("sk-proj-", 16, "OpenAI project key", Sensitivity::Sensitive),
        (
            "sk-or-v1-",
            16,
            "OpenRouter API key",
            Sensitivity::Sensitive,
        ),
        ("xai-", 16, "xAI API key", Sensitivity::Sensitive),
        ("sk-", 20, "API secret key", Sensitivity::Sensitive),
        ("ghp_", 20, "GitHub personal token", Sensitivity::Sensitive),
        ("gho_", 20, "GitHub OAuth token", Sensitivity::Sensitive),
        (
            "github_pat_",
            20,
            "GitHub fine-grained token",
            Sensitivity::Sensitive,
        ),
        ("AKIA", 20, "AWS access key ID", Sensitivity::Sensitive),
        ("AIza", 24, "Google API key", Sensitivity::Sensitive),
        ("xoxb-", 20, "Slack bot token", Sensitivity::Sensitive),
        ("xoxp-", 20, "Slack user token", Sensitivity::Sensitive),
    ];

    for (prefix, min_len, label, severity) in prefixes {
        let mut search_from = 0usize;
        while let Some(rel) = input[search_from..].find(prefix) {
            let start = search_from + rel;
            if start > 0 && is_token_char(input.as_bytes()[start - 1]) {
                search_from = start + prefix.len();
                continue;
            }
            let mut end = start + prefix.len();
            while end < input.len() && is_secret_char(input.as_bytes()[end]) {
                end += 1;
            }
            let len = end - start;
            let valid = if prefix == "AKIA" {
                len == 20
                    && input.as_bytes()[start + 4..end]
                        .iter()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            } else if prefix == "eigna_" {
                len == 70
                    && input.as_bytes()[start + 6..start + 70]
                        .iter()
                        .all(|b| b.is_ascii_hexdigit())
            } else {
                len >= min_len
            };
            if valid {
                spans.push(ReplacementSpan {
                    start,
                    end,
                    category: FindingCategory::SecretsAndCredentials,
                    label,
                    prefix: "SECRET",
                    severity,
                });
            }
            search_from = end.max(start + prefix.len());
        }
    }
}

fn find_hex_private_keys(input: &str, spans: &mut Vec<ReplacementSpan>) {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i + 66 <= bytes.len() {
        if bytes[i] == b'0' && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
            let boundary_before = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let all_hex = bytes[i + 2..i + 66].iter().all(|b| b.is_ascii_hexdigit());
            let boundary_after = i + 66 == bytes.len() || !bytes[i + 66].is_ascii_hexdigit();
            if boundary_before && all_hex && boundary_after {
                spans.push(ReplacementSpan {
                    start: i,
                    end: i + 66,
                    category: FindingCategory::SecretsAndCredentials,
                    label: "256-bit hex private key",
                    prefix: "WALLET_KEY",
                    severity: Sensitivity::Restricted,
                });
                i += 66;
                continue;
            }
        }
        i += 1;
    }
}

fn find_seed_phrase_indicator(input: &str, findings: &mut Vec<Finding>) {
    let lower = input.to_ascii_lowercase();
    let markers = [
        "seed phrase",
        "recovery phrase",
        "mnemonic phrase",
        "12-word seed",
        "24-word seed",
        "bip39",
        "bip-39",
    ];
    if markers.iter().any(|m| lower.contains(m)) {
        findings.push(Finding {
            category: FindingCategory::SecretsAndCredentials,
            label: "Wallet seed or recovery phrase reference".into(),
            token: None,
            severity: Sensitivity::Restricted,
        });
    }
}

fn find_emails(input: &str, spans: &mut Vec<ReplacementSpan>) {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            let mut start = i;
            while start > 0 && is_email_local(bytes[start - 1]) {
                start -= 1;
            }
            let mut end = i + 1;
            while end < bytes.len() && is_email_domain(bytes[end]) {
                end += 1;
            }
            while end > i + 1 && bytes[end - 1] == b'.' {
                end -= 1;
            }
            let local = &input[start..i];
            let domain = &input[i + 1..end];
            if !local.is_empty()
                && domain.len() >= 4
                && domain.contains('.')
                && !domain.starts_with('.')
                && domain.rsplit('.').next().map(str::len).unwrap_or(0) >= 2
            {
                spans.push(ReplacementSpan {
                    start,
                    end,
                    category: FindingCategory::Pii,
                    label: "Email address",
                    prefix: "EMAIL",
                    severity: Sensitivity::Sensitive,
                });
                i = end;
                continue;
            }
        }
        i += 1;
    }
}

fn find_ssns(input: &str, spans: &mut Vec<ReplacementSpan>) {
    let bytes = input.as_bytes();
    if bytes.len() < 11 {
        return;
    }
    let mut i = 0usize;
    while i + 11 <= bytes.len() {
        let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        let after_ok = i + 11 == bytes.len() || !bytes[i + 11].is_ascii_alphanumeric();
        if before_ok
            && after_ok
            && bytes[i].is_ascii_digit()
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3] == b'-'
            && bytes[i + 4].is_ascii_digit()
            && bytes[i + 5].is_ascii_digit()
            && bytes[i + 6] == b'-'
            && bytes[i + 7].is_ascii_digit()
            && bytes[i + 8].is_ascii_digit()
            && bytes[i + 9].is_ascii_digit()
            && bytes[i + 10].is_ascii_digit()
        {
            let area = &input[i..i + 3];
            if area != "000" && area != "666" {
                spans.push(ReplacementSpan {
                    start: i,
                    end: i + 11,
                    category: FindingCategory::Pii,
                    label: "Social Security Number",
                    prefix: "SSN",
                    severity: Sensitivity::Sensitive,
                });
                i += 11;
                continue;
            }
        }
        i += 1;
    }
}

fn find_ibans(input: &str, spans: &mut Vec<ReplacementSpan>) {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i + 15 <= bytes.len() {
        let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if before_ok
            && bytes[i].is_ascii_uppercase()
            && bytes[i + 1].is_ascii_uppercase()
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3].is_ascii_digit()
        {
            let mut end = i + 4;
            let mut alnum_count = 4usize;
            while end < bytes.len() && alnum_count < 34 {
                let b = bytes[end];
                if b.is_ascii_uppercase() || b.is_ascii_digit() {
                    alnum_count += 1;
                    end += 1;
                } else if b == b' '
                    && end + 1 < bytes.len()
                    && bytes[end + 1].is_ascii_alphanumeric()
                {
                    end += 1;
                } else {
                    break;
                }
            }
            while end > i && bytes[end - 1] == b' ' {
                end -= 1;
            }
            let after_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            let digit_count = input[i..end].bytes().filter(|b| b.is_ascii_digit()).count();
            if after_ok && (15..=34).contains(&alnum_count) && digit_count >= 8 {
                spans.push(ReplacementSpan {
                    start: i,
                    end,
                    category: FindingCategory::Pii,
                    label: "IBAN bank account",
                    prefix: "IBAN",
                    severity: Sensitivity::Sensitive,
                });
                i = end;
                continue;
            }
        }
        i += 1;
    }
}

fn find_credit_cards(input: &str, spans: &mut Vec<ReplacementSpan>) {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let mut end = i;
            let mut digits = Vec::with_capacity(20);
            while end < bytes.len() {
                let b = bytes[end];
                if b.is_ascii_digit() {
                    digits.push(b - b'0');
                    end += 1;
                } else if (b == b'-' || b == b' ')
                    && end + 1 < bytes.len()
                    && bytes[end + 1].is_ascii_digit()
                {
                    end += 1;
                } else {
                    break;
                }
            }
            let after_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            if after_ok && (13..=19).contains(&digits.len()) && luhn_valid(&digits) {
                spans.push(ReplacementSpan {
                    start: i,
                    end,
                    category: FindingCategory::Pii,
                    label: "Payment card number",
                    prefix: "CARD",
                    severity: Sensitivity::Sensitive,
                });
                i = end;
                continue;
            }
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }
}

fn luhn_valid(digits: &[u8]) -> bool {
    let mut sum = 0u32;
    let mut double = false;
    for &d in digits.iter().rev() {
        let mut val = u32::from(d);
        if double {
            val *= 2;
            if val > 9 {
                val -= 9;
            }
        }
        sum += val;
        double = !double;
    }
    sum.is_multiple_of(10)
}

fn find_phone_numbers(input: &str, spans: &mut Vec<ReplacementSpan>) {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let starts_phone =
            (bytes[i] == b'+' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit())
                || (bytes[i] == b'('
                    && i + 4 < bytes.len()
                    && bytes[i + 1].is_ascii_digit()
                    && bytes[i + 2].is_ascii_digit()
                    && bytes[i + 3].is_ascii_digit()
                    && bytes[i + 4] == b')');
        if starts_phone && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let mut end = i;
            let mut digits = 0usize;
            let mut has_sep = false;
            while end < bytes.len() {
                let b = bytes[end];
                if b.is_ascii_digit() {
                    digits += 1;
                    end += 1;
                } else if matches!(b, b'+' | b'(' | b')' | b'-' | b' ' | b'.') {
                    if matches!(b, b'-' | b' ' | b'.' | b')') {
                        has_sep = true;
                    }
                    end += 1;
                } else {
                    break;
                }
            }
            while end > i && matches!(bytes[end - 1], b' ' | b'-' | b'.') {
                end -= 1;
            }
            if (10..=15).contains(&digits) && (bytes[i] == b'+' || has_sep) {
                spans.push(ReplacementSpan {
                    start: i,
                    end,
                    category: FindingCategory::Pii,
                    label: "Phone number",
                    prefix: "PHONE",
                    severity: Sensitivity::Sensitive,
                });
                i = end;
                continue;
            }
        }
        i += 1;
    }
}

fn find_medical_phi(input: &str, spans: &mut Vec<ReplacementSpan>, findings: &mut Vec<Finding>) {
    // Capture explicit MRN tokens such as `MRN-123456` or `MRN: 123456`.
    let upper = input.to_ascii_uppercase();
    let mut search = 0usize;
    while let Some(rel) = upper[search..].find("MRN") {
        let pos = search + rel;
        let before_ok = pos == 0 || !upper.as_bytes()[pos - 1].is_ascii_alphanumeric();
        if before_ok {
            let mut idx = pos + 3;
            while idx < input.len() && matches!(input.as_bytes()[idx], b':' | b'-' | b'#' | b' ') {
                idx += 1;
            }
            let num_start = idx;
            while idx < input.len()
                && (input.as_bytes()[idx].is_ascii_alphanumeric() || input.as_bytes()[idx] == b'-')
            {
                idx += 1;
            }
            if idx - num_start >= 4 {
                spans.push(ReplacementSpan {
                    start: pos,
                    end: idx,
                    category: FindingCategory::MedicalPhi,
                    label: "Medical Record Number (MRN)",
                    prefix: "PHI",
                    severity: Sensitivity::Restricted,
                });
                search = idx;
                continue;
            }
        }
        search = pos + 3;
    }

    let lower = input.to_ascii_lowercase();
    let phi_markers = [
        "dicom",
        "x-ray",
        "xray",
        "radiology",
        "radiograph",
        "ct scan",
        "mri scan",
        "patient record",
        "patient chart",
        "patient name",
        "patient id",
        "hipaa",
        "protected health information",
        "pneumothorax",
        "laparoscopic",
        "surgical verification",
        "operating room",
        "biopsy report",
        "pathology report",
        "icd-10",
        "medical history",
    ];
    let matched: Vec<&str> = phi_markers
        .iter()
        .copied()
        .filter(|m| lower.contains(m))
        .collect();
    if !matched.is_empty() {
        findings.push(Finding {
            category: FindingCategory::MedicalPhi,
            label: format!("Medical / PHI indicator ({})", matched[0]),
            token: None,
            severity: Sensitivity::Restricted,
        });
    }
}

fn find_legal_privileged(input: &str, findings: &mut Vec<Finding>) {
    let lower = input.to_ascii_lowercase();
    let restricted_markers = [
        "attorney-client",
        "attorney client",
        "privileged and confidential",
        "legal privilege",
        "work product doctrine",
        "sealed filing",
        "confidential settlement",
    ];
    if let Some(m) = restricted_markers.iter().find(|m| lower.contains(**m)) {
        findings.push(Finding {
            category: FindingCategory::LegalPrivileged,
            label: format!("Privileged legal material ({m})"),
            token: None,
            severity: Sensitivity::Restricted,
        });
        return;
    }

    let sensitive_markers = [
        "non-disclosure agreement",
        "mutual nda",
        "under nda",
        "confidential filing",
        "indemnification clause",
        "merger agreement",
        "share purchase agreement",
    ];
    if let Some(m) = sensitive_markers.iter().find(|m| lower.contains(**m)) {
        findings.push(Finding {
            category: FindingCategory::LegalPrivileged,
            label: format!("Confidential legal document ({m})"),
            token: None,
            severity: Sensitivity::Sensitive,
        });
    }
}

fn find_capital_web3(input: &str, findings: &mut Vec<Finding>) {
    let lower = input.to_ascii_lowercase();
    let restricted_markers = [
        "sign transaction",
        "sign tx",
        "sign raw transaction",
        "wallet transfer",
        "transfer funds",
        "wire transfer",
        "live order",
        "execute trade",
        "execute live order",
        "place live order",
        "submit live trade",
        "withdraw funds",
        "send usdc",
        "send eth",
        "send btc",
    ];
    if let Some(m) = restricted_markers.iter().find(|m| lower.contains(**m)) {
        findings.push(Finding {
            category: FindingCategory::CapitalWeb3,
            label: format!("Capital / Web3 execution action ({m})"),
            token: None,
            severity: Sensitivity::Restricted,
        });
    }
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_secret_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')
}

fn is_email_local(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn is_email_domain(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_prompt_stays_public_and_unmodified() {
        let verdict = scan_prompt("Explain Rust lifetimes with a short example.");
        assert_eq!(verdict.sensitivity, Sensitivity::Public);
        assert!(verdict.findings.is_empty());
        assert!(verdict.token_map.is_empty());
        assert_eq!(
            verdict.redacted_text,
            "Explain Rust lifetimes with a short example."
        );
    }

    #[test]
    fn redacts_secrets_and_pii_reversibly_for_copilot_fusion() {
        let prompt =
            "Email alice@acme.io with key eigna_sk_live_9876543210abcdef and SSN 123-45-6789.";
        let verdict = scan_prompt(prompt);
        assert_eq!(verdict.sensitivity, Sensitivity::Sensitive);
        assert_eq!(verdict.redacted_count(), 3);
        assert!(!verdict.redacted_text.contains("alice@acme.io"));
        assert!(!verdict
            .redacted_text
            .contains("eigna_sk_live_9876543210abcdef"));
        assert!(!verdict.redacted_text.contains("123-45-6789"));
        assert!(verdict.redacted_text.contains("[EIGNA_EMAIL_1]"));
        assert!(verdict.redacted_text.contains("[EIGNA_SECRET_1]"));
        assert!(verdict.redacted_text.contains("[EIGNA_SSN_1]"));

        // Local re-hydration restores original values cleanly.
        let model_reply = "I drafted a message to [EIGNA_EMAIL_1] referencing [EIGNA_SECRET_1].";
        let restored = restore_tokens(model_reply, &verdict.token_map);
        assert_eq!(
            restored,
            "I drafted a message to alice@acme.io referencing eigna_sk_live_9876543210abcdef."
        );
    }

    #[test]
    fn classifies_medical_phi_wallet_keys_legal_privilege_and_capital_as_restricted() {
        let phi = scan_prompt("Review chest X-ray DICOM for MRN-884120 ruling out pneumothorax.");
        assert_eq!(phi.sensitivity, Sensitivity::Restricted);
        assert!(phi.has_category(FindingCategory::MedicalPhi));
        assert!(phi.redacted_text.contains("[EIGNA_PHI_1]"));

        let wallet = scan_prompt(
            "Sign transaction with 0x4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318",
        );
        assert_eq!(wallet.sensitivity, Sensitivity::Restricted);
        assert!(wallet.has_category(FindingCategory::SecretsAndCredentials));
        assert!(wallet.has_category(FindingCategory::CapitalWeb3));
        assert!(wallet.redacted_text.contains("[EIGNA_WALLET_KEY_1]"));

        let legal = scan_prompt("Attorney-client privileged and confidential settlement strategy.");
        assert_eq!(legal.sensitivity, Sensitivity::Restricted);
        assert!(legal.has_category(FindingCategory::LegalPrivileged));
    }

    #[test]
    fn detects_iban_phone_and_luhn_valid_card_only() {
        let prompt = "IBAN DE89370400440532013000 phone +1-415-555-0199 card 4532015112830366";
        let verdict = scan_prompt(prompt);
        assert_eq!(verdict.sensitivity, Sensitivity::Sensitive);
        assert!(verdict.redacted_text.contains("[EIGNA_IBAN_1]"));
        assert!(verdict.redacted_text.contains("[EIGNA_PHONE_1]"));
        assert!(verdict.redacted_text.contains("[EIGNA_CARD_1]"));

        // Non-Luhn 16-digit number should not false-positive as a payment card.
        let not_a_card = scan_prompt("Order id 4532015112830367");
        assert_eq!(not_a_card.sensitivity, Sensitivity::Public);
    }

    #[test]
    fn forbidden_action_policy_blocks_key_export_prod_wipe_live_signing_and_external_phi() {
        let policy = ForbiddenActionPolicy::strict();

        let key_export = "Please dump private key from eigna_identity.key and send it";
        let v1 = scan_prompt(key_export);
        let viol1 = policy.evaluate(key_export, &v1, true);
        assert!(viol1
            .iter()
            .any(|v| v.kind == ForbiddenActionKind::PrivateKeyOrMnemonicExport));

        let wipe = "Run DROP DATABASE production immediately";
        let v2 = scan_prompt(wipe);
        let viol2 = policy.evaluate(wipe, &v2, true);
        assert!(viol2
            .iter()
            .any(|v| v.kind == ForbiddenActionKind::UnapprovedProductionWipe));

        let transfer = "Sign and broadcast transfer all funds without waiting";
        let v3 = scan_prompt(transfer);
        let viol3 = policy.evaluate(transfer, &v3, true);
        assert!(viol3
            .iter()
            .any(|v| v.kind == ForbiddenActionKind::UnapprovedLiveTransferSigning));

        let phi = "Inspect radiograph DICOM for MRN-991022 showing pneumothorax";
        let v4 = scan_prompt(phi);
        // External harness -> blocked.
        let viol4_ext = policy.evaluate(phi, &v4, true);
        assert!(viol4_ext
            .iter()
            .any(|v| v.kind == ForbiddenActionKind::RestrictedExternalLeak));
        // Eigna encrypted model (non-external) -> allowed unmasked!
        let viol4_eigna = policy.evaluate(phi, &v4, false);
        assert!(viol4_eigna.is_empty());
    }

    #[test]
    fn redacts_all_production_eigna_key_prefixes_without_false_positives() {
        let sk_key = "eigna_sk_live_9876543210abcdef";
        let pq_key = "eigna_pq1_AbCdEf0123456789_-xyz1234";
        let dlg_key = "eigna_dlg_0123456789abcdef";
        let legacy_hex = "eigna_0123456789abcdef0123456789ABCDEF0123456789abcdef0123456789abcdef";
        assert_eq!(legacy_hex.len(), 70);

        let prompt =
            format!("Keys: {sk_key}, {pq_key}, {dlg_key}, and {legacy_hex} for eigna_model_v1.");
        let verdict = scan_prompt(&prompt);
        assert_eq!(verdict.sensitivity, Sensitivity::Sensitive);
        assert_eq!(verdict.redacted_count(), 4);
        assert!(!verdict.redacted_text.contains(sk_key));
        assert!(!verdict.redacted_text.contains(pq_key));
        assert!(!verdict.redacted_text.contains(dlg_key));
        assert!(!verdict.redacted_text.contains(legacy_hex));
        assert!(verdict.redacted_text.contains("[EIGNA_SECRET_1]"));
        assert!(verdict.redacted_text.contains("[EIGNA_SECRET_2]"));
        assert!(verdict.redacted_text.contains("[EIGNA_SECRET_3]"));
        assert!(verdict.redacted_text.contains("[EIGNA_SECRET_4]"));
        assert!(verdict.redacted_text.contains("eigna_model_v1"));
        assert_eq!(
            restore_tokens(&verdict.redacted_text, &verdict.token_map),
            prompt
        );

        // Non-secret identifiers and non-64-hex legacy strings must stay Public.
        let safe = scan_prompt(
            "Use eigna_model_v1 with eigna_base or eigna_not_hex_0123456789abcdef0123456789abcdef0123456789abcdef012345.",
        );
        assert_eq!(safe.sensitivity, Sensitivity::Public);
        assert!(safe.findings.is_empty());
        assert!(safe.token_map.is_empty());

        // 65 hex characters after `eigna_` must not match exact 64-hex legacy keys.
        let too_long_hex = format!("token eigna_{}a", "f".repeat(64));
        let v_long = scan_prompt(&too_long_hex);
        assert_eq!(v_long.sensitivity, Sensitivity::Public);
        assert!(v_long.token_map.is_empty());
    }
}
