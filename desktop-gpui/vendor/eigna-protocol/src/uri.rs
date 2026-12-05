//! Parser, validator, and canonical formatter for `eigna://` resource URIs.

use std::fmt;
use std::str::FromStr;

use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

/// Maximum length in bytes of a single URI identifier segment.
pub const MAX_SEGMENT_LEN: usize = 128;

/// Errors returned when parsing or validating an `eigna://` URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UriError {
    /// Input string was empty.
    Empty,
    /// Scheme was missing or not `eigna://`.
    InvalidScheme,
    /// Input contained ASCII control characters or whitespace.
    ContainsWhitespaceOrControl,
    /// Input contained a backslash (`\`).
    ContainsBackslash,
    /// Input contained percent-encoding (`%`), forbidden to prevent double-decoding traversal.
    PercentEncodingNotAllowed,
    /// Authority contained userinfo (`@`).
    UserinfoNotAllowed,
    /// Authority contained a port (`:`).
    PortNotAllowed,
    /// URI contained a query string (`?`), forbidden in canonical resource URIs.
    QueryNotAllowed,
    /// URI contained a fragment (`#`), forbidden in canonical resource URIs.
    FragmentNotAllowed,
    /// Authority was not one of the seven defined Eigna resource kinds.
    UnknownResourceKind(String),
    /// Path segment count or literal keyword did not match the resource kind grammar.
    InvalidPathStructure,
    /// Path contained an empty segment (for example `//` or a trailing `/`).
    EmptySegment,
    /// Path contained `.`, `..`, or an embedded `..` sequence.
    PathTraversal,
    /// Segment exceeded [`MAX_SEGMENT_LEN`] bytes.
    SegmentTooLong {
        /// Observed length in bytes.
        len: usize,
        /// Maximum allowed length in bytes.
        max: usize,
    },
    /// Segment contained disallowed characters or invalid leading/trailing punctuation.
    InvalidSegment(String),
}

impl fmt::Display for UriError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("URI must not be empty"),
            Self::InvalidScheme => f.write_str("URI scheme must be eigna://"),
            Self::ContainsWhitespaceOrControl => {
                f.write_str("URI must not contain whitespace or control characters")
            }
            Self::ContainsBackslash => f.write_str("URI must not contain backslashes"),
            Self::PercentEncodingNotAllowed => {
                f.write_str("percent-encoding is not allowed in canonical eigna:// URIs")
            }
            Self::UserinfoNotAllowed => f.write_str("userinfo (@) is not allowed in eigna:// URIs"),
            Self::PortNotAllowed => f.write_str("port (:) is not allowed in eigna:// URIs"),
            Self::QueryNotAllowed => {
                f.write_str("query strings (?) are not allowed in canonical eigna:// URIs")
            }
            Self::FragmentNotAllowed => {
                f.write_str("fragments (#) are not allowed in canonical eigna:// URIs")
            }
            Self::UnknownResourceKind(kind) => write!(f, "unknown eigna:// resource kind: {kind}"),
            Self::InvalidPathStructure => f.write_str("invalid path structure for resource kind"),
            Self::EmptySegment => f.write_str("URI must not contain empty path segments"),
            Self::PathTraversal => f.write_str("path traversal sequence detected in URI"),
            Self::SegmentTooLong { len, max } => {
                write!(f, "URI segment length {len} exceeds maximum {max}")
            }
            Self::InvalidSegment(seg) => write!(f, "invalid URI segment: {seg}"),
        }
    }
}

impl std::error::Error for UriError {}

/// Canonical Eigna resource identifier using the `eigna://` URI scheme.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum EignaUri {
    /// Eigna base model endpoint: `eigna://base/<model_id>`.
    BaseModel {
        /// Canonical base model identifier.
        model_id: String,
    },
    /// Company or custom model endpoint: `eigna://org/<org_id>/model/<model_id>`.
    OrgModel {
        /// Canonical organization identifier.
        org_id: String,
        /// Canonical model identifier within the organization.
        model_id: String,
    },
    /// Bot endpoint: `eigna://bot/<bot_id>`.
    Bot {
        /// Canonical Bot identifier.
        coworker_id: String,
    },
    /// Reusable shared VM endpoint: `eigna://vm/<vm_id>`.
    Vm {
        /// Canonical VM identifier.
        vm_id: String,
    },
    /// Desktop sign-in handoff callback endpoint: `eigna://handoff/<handoff_id>`.
    Handoff {
        /// Canonical single-use handoff identifier.
        handoff_id: String,
    },
    /// Post-quantum encrypted vault endpoint: `eigna://vault/<vault_id>`.
    Vault {
        /// Canonical vault identifier.
        vault_id: String,
    },
    /// Plugin endpoint: `eigna://plugin/<slug>`.
    Plugin {
        /// Canonical plugin slug.
        slug: String,
    },
}

impl EignaUri {
    /// Parses and canonicalizes an `eigna://` URI string.
    pub fn parse(input: &str) -> Result<Self, UriError> {
        if input.is_empty() {
            return Err(UriError::Empty);
        }
        if input
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || !c.is_ascii())
        {
            return Err(UriError::ContainsWhitespaceOrControl);
        }
        if input.contains('\\') {
            return Err(UriError::ContainsBackslash);
        }
        if input.contains('%') {
            return Err(UriError::PercentEncodingNotAllowed);
        }

        let Some((scheme, rest)) = input.split_once("://") else {
            return Err(UriError::InvalidScheme);
        };
        if !scheme.eq_ignore_ascii_case("eigna") {
            return Err(UriError::InvalidScheme);
        }

        if rest.contains('#') {
            return Err(UriError::FragmentNotAllowed);
        }
        if rest.contains('?') {
            return Err(UriError::QueryNotAllowed);
        }

        let Some((authority_raw, path_raw)) = rest.split_once('/') else {
            return Err(UriError::InvalidPathStructure);
        };
        if authority_raw.is_empty() {
            return Err(UriError::EmptySegment);
        }
        if authority_raw.contains('@') {
            return Err(UriError::UserinfoNotAllowed);
        }
        if authority_raw.contains(':') {
            return Err(UriError::PortNotAllowed);
        }

        let authority = authority_raw.to_ascii_lowercase();
        let raw_segments: Vec<&str> = path_raw.split('/').collect();
        let mut segments = Vec::with_capacity(raw_segments.len());
        for seg in raw_segments {
            segments.push(validate_and_normalize_segment(seg)?);
        }

        match authority.as_str() {
            "base" => match segments.as_slice() {
                [model_id] => Ok(Self::BaseModel {
                    model_id: model_id.clone(),
                }),
                _ => Err(UriError::InvalidPathStructure),
            },
            "org" => match segments.as_slice() {
                [org_id, literal, model_id] if literal == "model" => Ok(Self::OrgModel {
                    org_id: org_id.clone(),
                    model_id: model_id.clone(),
                }),
                _ => Err(UriError::InvalidPathStructure),
            },
            "bot" => match segments.as_slice() {
                [coworker_id] => Ok(Self::Bot {
                    coworker_id: coworker_id.clone(),
                }),
                _ => Err(UriError::InvalidPathStructure),
            },
            "vm" => match segments.as_slice() {
                [vm_id] => Ok(Self::Vm {
                    vm_id: vm_id.clone(),
                }),
                _ => Err(UriError::InvalidPathStructure),
            },
            "handoff" => match segments.as_slice() {
                [handoff_id] => Ok(Self::Handoff {
                    handoff_id: handoff_id.clone(),
                }),
                _ => Err(UriError::InvalidPathStructure),
            },
            "vault" => match segments.as_slice() {
                [vault_id] => Ok(Self::Vault {
                    vault_id: vault_id.clone(),
                }),
                _ => Err(UriError::InvalidPathStructure),
            },
            "plugin" => match segments.as_slice() {
                [slug] => Ok(Self::Plugin { slug: slug.clone() }),
                _ => Err(UriError::InvalidPathStructure),
            },
            _ => Err(UriError::UnknownResourceKind(authority)),
        }
    }

    /// Returns the canonical resource kind authority string.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::BaseModel { .. } => "base",
            Self::OrgModel { .. } => "org",
            Self::Bot { .. } => "bot",
            Self::Vm { .. } => "vm",
            Self::Handoff { .. } => "handoff",
            Self::Vault { .. } => "vault",
            Self::Plugin { .. } => "plugin",
        }
    }

    /// Validates all identifier segments inside this URI and ensures canonical lowercase form.
    pub fn validate(&self) -> Result<(), UriError> {
        let check_canonical = |seg: &str| -> Result<(), UriError> {
            let normalized = validate_and_normalize_segment(seg)?;
            if normalized != seg {
                return Err(UriError::InvalidSegment(seg.to_owned()));
            }
            Ok(())
        };

        match self {
            Self::BaseModel { model_id } => check_canonical(model_id),
            Self::OrgModel { org_id, model_id } => {
                check_canonical(org_id)?;
                check_canonical(model_id)
            }
            Self::Bot { coworker_id } => check_canonical(coworker_id),
            Self::Vm { vm_id } => check_canonical(vm_id),
            Self::Handoff { handoff_id } => check_canonical(handoff_id),
            Self::Vault { vault_id } => check_canonical(vault_id),
            Self::Plugin { slug } => check_canonical(slug),
        }
    }

    /// Formats this URI in its canonical lowercase string representation.
    #[must_use]
    pub fn canonical(&self) -> String {
        self.to_string()
    }
}

pub(crate) fn validate_and_normalize_segment(raw: &str) -> Result<String, UriError> {
    if raw.is_empty() {
        return Err(UriError::EmptySegment);
    }
    if raw == "." || raw == ".." || raw.contains("..") {
        return Err(UriError::PathTraversal);
    }
    if raw.len() > MAX_SEGMENT_LEN {
        return Err(UriError::SegmentTooLong {
            len: raw.len(),
            max: MAX_SEGMENT_LEN,
        });
    }

    let normalized = raw.to_ascii_lowercase();
    let bytes = normalized.as_bytes();
    let is_alnum = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    let is_allowed = |b: u8| is_alnum(b) || b == b'-' || b == b'_' || b == b'.';

    if !is_alnum(bytes[0])
        || !is_alnum(bytes[bytes.len() - 1])
        || !bytes.iter().copied().all(is_allowed)
    {
        return Err(UriError::InvalidSegment(raw.to_owned()));
    }

    Ok(normalized)
}

impl fmt::Display for EignaUri {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BaseModel { model_id } => write!(f, "eigna://base/{model_id}"),
            Self::OrgModel { org_id, model_id } => {
                write!(f, "eigna://org/{org_id}/model/{model_id}")
            }
            Self::Bot { coworker_id } => write!(f, "eigna://bot/{coworker_id}"),
            Self::Vm { vm_id } => write!(f, "eigna://vm/{vm_id}"),
            Self::Handoff { handoff_id } => write!(f, "eigna://handoff/{handoff_id}"),
            Self::Vault { vault_id } => write!(f, "eigna://vault/{vault_id}"),
            Self::Plugin { slug } => write!(f, "eigna://plugin/{slug}"),
        }
    }
}

impl FromStr for EignaUri {
    type Err = UriError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Serialize for EignaUri {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.validate().map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&self.canonical())
    }
}

impl<'de> Deserialize<'de> for EignaUri {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_seven_resource_kinds_and_roundtrips() {
        let cases = [
            (
                "eigna://base/coding-v1",
                EignaUri::BaseModel {
                    model_id: "coding-v1".into(),
                },
                "base",
            ),
            (
                "eigna://org/org_01hxyz/model/legal.2026",
                EignaUri::OrgModel {
                    org_id: "org_01hxyz".into(),
                    model_id: "legal.2026".into(),
                },
                "org",
            ),
            (
                "eigna://bot/cw_ops_01",
                EignaUri::Bot {
                    coworker_id: "cw_ops_01".into(),
                },
                "bot",
            ),
            (
                "eigna://vm/vm-eu-09",
                EignaUri::Vm {
                    vm_id: "vm-eu-09".into(),
                },
                "vm",
            ),
            (
                "eigna://handoff/hf_9f8e7d6c",
                EignaUri::Handoff {
                    handoff_id: "hf_9f8e7d6c".into(),
                },
                "handoff",
            ),
            (
                "eigna://vault/vlt-primary-01",
                EignaUri::Vault {
                    vault_id: "vlt-primary-01".into(),
                },
                "vault",
            ),
            (
                "eigna://plugin/github-issues",
                EignaUri::Plugin {
                    slug: "github-issues".into(),
                },
                "plugin",
            ),
        ];

        for (raw, expected, kind) in cases {
            let parsed: EignaUri = raw.parse().expect("valid URI must parse");
            assert_eq!(parsed, expected);
            assert_eq!(parsed.kind(), kind);
            assert_eq!(parsed.to_string(), raw);
            assert!(parsed.validate().is_ok());

            let json = serde_json::to_string(&parsed).expect("serialize");
            let from_json: EignaUri = serde_json::from_str(&json).expect("deserialize");
            assert_eq!(from_json, parsed);
        }
    }

    #[test]
    fn normalizes_uppercase_scheme_authority_and_segments() {
        let parsed = EignaUri::parse("EIGNA://ORG/Acme_Corp/MODEL/Finance-V2")
            .expect("uppercase ASCII URI should normalize");
        assert_eq!(
            parsed,
            EignaUri::OrgModel {
                org_id: "acme_corp".into(),
                model_id: "finance-v2".into(),
            }
        );
        assert_eq!(parsed.canonical(), "eigna://org/acme_corp/model/finance-v2");
    }

    #[test]
    fn rejects_adversarial_uris() {
        let cases: &[(&str, UriError)] = &[
            ("", UriError::Empty),
            ("https://base/coding", UriError::InvalidScheme),
            ("eigna:base/coding", UriError::InvalidScheme),
            (
                "eigna://base/coding v1",
                UriError::ContainsWhitespaceOrControl,
            ),
            (
                "eigna://base/coding\n",
                UriError::ContainsWhitespaceOrControl,
            ),
            ("eigna://base/coding\\evil", UriError::ContainsBackslash),
            ("eigna://base/%2e%2e", UriError::PercentEncodingNotAllowed),
            ("eigna://user@base/coding", UriError::UserinfoNotAllowed),
            ("eigna://base:443/coding", UriError::PortNotAllowed),
            (
                "eigna://handoff/hf1?token=secret",
                UriError::QueryNotAllowed,
            ),
            ("eigna://base/coding#frag", UriError::FragmentNotAllowed),
            (
                "eigna://unknown/abc",
                UriError::UnknownResourceKind("unknown".into()),
            ),
            ("eigna://base/", UriError::EmptySegment),
            ("eigna://base/a/", UriError::EmptySegment),
            ("eigna://base//a", UriError::EmptySegment),
            ("eigna:///coding", UriError::EmptySegment),
            ("eigna://base/..", UriError::PathTraversal),
            ("eigna://base/.", UriError::PathTraversal),
            ("eigna://org/acme/model/a..b", UriError::PathTraversal),
            (
                "eigna://org/acme/notmodel/m1",
                UriError::InvalidPathStructure,
            ),
            (
                "eigna://org/acme/model/m1/extra",
                UriError::InvalidPathStructure,
            ),
            ("eigna://bot/a/b", UriError::InvalidPathStructure),
            ("eigna://bot", UriError::InvalidPathStructure),
            (
                "eigna://bot/-leading",
                UriError::InvalidSegment("-leading".into()),
            ),
            (
                "eigna://bot/trailing.",
                UriError::InvalidSegment("trailing.".into()),
            ),
            (
                "eigna://bot/bad$char",
                UriError::InvalidSegment("bad$char".into()),
            ),
        ];

        for (raw, expected_err) in cases {
            assert_eq!(
                EignaUri::parse(raw).unwrap_err(),
                *expected_err,
                "unexpected error for {raw:?}"
            );
        }
    }

    #[test]
    fn rejects_overlong_segment_and_non_canonical_manual_struct() {
        let long_id = "a".repeat(MAX_SEGMENT_LEN + 1);
        let uri_str = format!("eigna://bot/{long_id}");
        assert_eq!(
            EignaUri::parse(&uri_str).unwrap_err(),
            UriError::SegmentTooLong {
                len: MAX_SEGMENT_LEN + 1,
                max: MAX_SEGMENT_LEN,
            }
        );

        let manual = EignaUri::Bot {
            coworker_id: "UPPER".into(),
        };
        assert!(manual.validate().is_err());
    }
}
