//! Post-quantum hybrid Proof-of-Possession (`X-Eigna-PQ-Auth: eigna-pq1`) request signing.
//!
//! Matches the Eigna gateway's post-quantum auth contract verbatim:
//! - Detects `eigna_pq1_...` post-quantum API keys automatically.
//! - Signs a canonical `SHA-384` request digest (`method`, `path`, `eigna://` URI, timestamp,
//!   128-bit CSPRNG replay nonce, and `SHA-384(body)`) with composite `Ed25519 + ML-DSA-87`.
//! - Emits all five `X-Eigna-PQ-*` headers plus canonical `X-Eigna-Uri`, and NEVER sends an
//!   `Authorization` header alongside PQ PoP headers (gateway fails closed on mixed auth).

use crate::api::EIGNA_URI_HEADER;
use eigna_protocol::{
    normalize_request_path, verify_request_pop, EignaUri, PqApiKey, PqApiKeyPublic,
    RequestAuthChallenge, SignedRequestAuth, VerifiedRequestAuth, HEADER_PQ_AUTH, HEADER_PQ_KEY_ID,
    HEADER_PQ_NONCE, HEADER_PQ_SIG, HEADER_PQ_TIMESTAMP, PQ_API_KEY_PREFIX,
};
use std::time::{SystemTime, UNIX_EPOCH};

/// Returns `true` if `api_key` is a post-quantum `eigna_pq1_...` credential.
pub fn is_pq_api_key(api_key: &str) -> bool {
    api_key.trim().starts_with(PQ_API_KEY_PREFIX)
}

/// Extracts and normalizes the absolute HTTP path from a full URL or path string.
pub fn extract_canonical_path(url_or_path: &str) -> Result<String, String> {
    let trimmed = url_or_path.trim();
    let path_part = if let Some(after_scheme) = trimmed.split_once("://").map(|(_, rest)| rest) {
        match after_scheme.find('/') {
            Some(idx) => &after_scheme[idx..],
            None => "/",
        }
    } else {
        trimmed
    };
    normalize_request_path(path_part)
        .map_err(|e| format!("Invalid HTTP request path for PQ signing: {e}"))
}

fn resolve_signing_uri(key: &PqApiKey, explicit_uri: Option<&str>) -> Result<EignaUri, String> {
    if let Some(raw) = explicit_uri.map(str::trim).filter(|s| !s.is_empty()) {
        let parsed =
            EignaUri::parse(raw).map_err(|e| format!("Invalid X-Eigna-Uri for PQ signing: {e}"))?;
        let scoped = match parsed {
            EignaUri::OrgModel { org_id, model_id } => {
                if let Some(key_org) = key.org_id() {
                    if org_id != key_org {
                        EignaUri::OrgModel {
                            org_id: key_org.to_string(),
                            model_id,
                        }
                    } else {
                        EignaUri::OrgModel { org_id, model_id }
                    }
                } else {
                    EignaUri::OrgModel { org_id, model_id }
                }
            }
            other => other,
        };
        scoped
            .validate()
            .map_err(|e| format!("Invalid canonical X-Eigna-Uri: {e}"))?;
        return Ok(scoped);
    }

    if let Some(org_id) = key.org_id() {
        let uri = EignaUri::OrgModel {
            org_id: org_id.to_string(),
            model_id: "gateway".to_string(),
        };
        if uri.validate().is_ok() {
            return Ok(uri);
        }
    }
    Ok(EignaUri::BaseModel {
        model_id: "gateway".to_string(),
    })
}

/// Signed PQ Proof-of-Possession HTTP header bundle ready to attach to a gateway request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PqSignedRequest {
    pub uri: EignaUri,
    pub signed: SignedRequestAuth,
    pub headers: Vec<(String, String)>,
}

/// Signs an HTTP request using a portable `eigna_pq1_...` key and produces the exact
/// `X-Eigna-PQ-*` Proof-of-Possession headers + canonical `X-Eigna-Uri`.
pub fn sign_pq_request(
    credential: &str,
    method: &str,
    url_or_path: &str,
    body: &[u8],
    explicit_uri: Option<&str>,
    now_unix_secs: Option<u64>,
) -> Result<PqSignedRequest, String> {
    let key = PqApiKey::parse(credential.trim())
        .map_err(|e| format!("Invalid eigna_pq1_ API key (failed closed): {e}"))?;
    let path = extract_canonical_path(url_or_path)?;
    let uri = resolve_signing_uri(&key, explicit_uri)?;
    let ts = now_unix_secs.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    });
    let challenge = RequestAuthChallenge::new(method, &path, uri.clone(), ts, body)
        .map_err(|e| format!("Failed creating PQ request challenge: {e}"))?;
    let signed = key
        .sign_request(&challenge)
        .map_err(|e| format!("Failed signing PQ request: {e}"))?;
    let pop_headers = signed
        .to_headers()
        .map_err(|e| format!("Failed encoding PQ auth headers: {e}"))?;

    let mut headers = Vec::with_capacity(pop_headers.len() + 1);
    headers.push((EIGNA_URI_HEADER.to_string(), uri.canonical()));
    for (name, value) in pop_headers {
        headers.push((name.to_string(), value));
    }

    Ok(PqSignedRequest {
        uri,
        signed,
        headers,
    })
}

fn single_header_value<'a>(
    headers: &'a [(String, String)],
    name: &str,
) -> Result<Option<&'a str>, String> {
    let mut found: Option<&'a str> = None;
    for (k, v) in headers {
        if k.eq_ignore_ascii_case(name) {
            if found.is_some() {
                return Err(format!("Duplicate header: {name}"));
            }
            if v.is_empty() {
                return Err(format!("Empty header: {name}"));
            }
            found = Some(v.as_str());
        }
    }
    Ok(found)
}

/// Verifies `X-Eigna-PQ-*` headers fail-closed against `public_key`, matching the Eigna gateway.
pub fn verify_pq_request_headers(
    public_key: &PqApiKeyPublic,
    method: &str,
    url_or_path: &str,
    body: &[u8],
    headers: &[(String, String)],
    now_unix_secs: u64,
) -> Result<VerifiedRequestAuth, String> {
    if headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("authorization"))
    {
        return Err("Authorization header cannot be combined with X-Eigna-PQ-Auth.".into());
    }

    let scheme = single_header_value(headers, HEADER_PQ_AUTH)?
        .ok_or_else(|| "Missing x-eigna-pq-auth header.".to_string())?;
    let key_id = single_header_value(headers, HEADER_PQ_KEY_ID)?
        .ok_or_else(|| "Missing x-eigna-pq-key-id header.".to_string())?;
    let timestamp = single_header_value(headers, HEADER_PQ_TIMESTAMP)?
        .ok_or_else(|| "Missing x-eigna-pq-timestamp header.".to_string())?;
    let nonce = single_header_value(headers, HEADER_PQ_NONCE)?
        .ok_or_else(|| "Missing x-eigna-pq-nonce header.".to_string())?;
    let sig = single_header_value(headers, HEADER_PQ_SIG)?
        .ok_or_else(|| "Missing x-eigna-pq-sig header.".to_string())?;

    let signed = SignedRequestAuth::from_headers(scheme, key_id, timestamp, nonce, sig)
        .map_err(|e| format!("Invalid PQ PoP headers: {e}"))?;

    let uri = if let Some(raw_uri) = single_header_value(headers, EIGNA_URI_HEADER)? {
        let parsed = EignaUri::parse(raw_uri).map_err(|e| format!("Invalid x-eigna-uri: {e}"))?;
        if parsed.canonical() != raw_uri {
            return Err("Non-canonical x-eigna-uri header.".into());
        }
        if let (EignaUri::OrgModel { org_id, .. }, Some(scoped_org)) =
            (&parsed, public_key.org_id.as_deref())
        {
            if org_id != scoped_org {
                return Err("X-Eigna-Uri organization does not match PQ key scope.".into());
            }
        }
        parsed
    } else if let Some(org_id) = public_key.org_id.as_deref() {
        EignaUri::parse(&format!("eigna://org/{org_id}/model/gateway"))
            .or_else(|_| EignaUri::parse("eigna://base/gateway"))
            .map_err(|e| format!("Invalid fallback URI: {e}"))?
    } else {
        EignaUri::BaseModel {
            model_id: "gateway".into(),
        }
    };

    let path = extract_canonical_path(url_or_path)?;
    let challenge = RequestAuthChallenge::from_auth_and_request(&signed, method, &path, uri, body)
        .map_err(|e| format!("Invalid PQ challenge: {e}"))?;
    verify_request_pop(public_key, &challenge, &signed, now_unix_secs, None)
        .map_err(|e| format!("PQ PoP verification failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eigna_protocol::PQ_AUTH_SCHEME_V1;

    #[test]
    fn signs_post_and_get_requests_and_verifies_exact_headers_with_zero_authorization_header() {
        let key = PqApiKey::generate_for_org("wl-30").unwrap();
        let cred = key.to_credential_string().unwrap();
        let pub_rec = key.public_record();
        assert!(is_pq_api_key(&cred));
        assert!(!is_pq_api_key("eigna_legacy_1234"));

        let now = 1_765_000_000_u64;
        let body = br#"{"model":"eigna-base","messages":[{"role":"user","content":"hi"}]}"#;

        // 1. POST /v1/chat/completions with full gateway URL + explicit base URI.
        let signed_post = sign_pq_request(
            &cred,
            "POST",
            "https://api.eigna.ai/v1/chat/completions",
            body,
            Some("eigna://base/eigna-base"),
            Some(now),
        )
        .unwrap();

        assert_eq!(signed_post.uri.canonical(), "eigna://base/eigna-base");
        assert!(signed_post
            .headers
            .iter()
            .all(|(k, _)| !k.eq_ignore_ascii_case("authorization")));
        assert_eq!(
            single_header_value(&signed_post.headers, HEADER_PQ_AUTH).unwrap(),
            Some(PQ_AUTH_SCHEME_V1)
        );
        assert_eq!(
            single_header_value(&signed_post.headers, HEADER_PQ_KEY_ID).unwrap(),
            Some(pub_rec.key_id.as_str())
        );
        assert_eq!(
            single_header_value(&signed_post.headers, HEADER_PQ_TIMESTAMP).unwrap(),
            Some("1765000000")
        );
        assert_eq!(
            single_header_value(&signed_post.headers, HEADER_PQ_NONCE)
                .unwrap()
                .unwrap()
                .len(),
            32
        );

        let verified = verify_pq_request_headers(
            &pub_rec,
            "POST",
            "/v1/chat/completions",
            body,
            &signed_post.headers,
            now,
        )
        .unwrap();
        assert_eq!(verified.key_id, pub_rec.key_id);
        assert_eq!(verified.org_id.as_deref(), Some("wl-30"));

        // 2. GET /v1/models with default gateway URI.
        let signed_get = sign_pq_request(
            &cred,
            "GET",
            "https://api.eigna.ai/v1/models",
            b"",
            None,
            Some(now),
        )
        .unwrap();
        assert_eq!(
            signed_get.uri.canonical(),
            "eigna://org/wl-30/model/gateway"
        );
        assert!(verify_pq_request_headers(
            &pub_rec,
            "GET",
            "/v1/models",
            b"",
            &signed_get.headers,
            now,
        )
        .is_ok());

        // 3. Slug mismatch in explicit OrgModel URI is re-scoped cleanly to key.org_id().
        let rescoped = sign_pq_request(
            &cred,
            "POST",
            "/v1/chat/completions",
            body,
            Some("eigna://org/eigna-labs/model/coding-v2"),
            Some(now),
        )
        .unwrap();
        assert_eq!(
            rescoped.uri.canonical(),
            "eigna://org/wl-30/model/coding-v2"
        );
        assert!(verify_pq_request_headers(
            &pub_rec,
            "POST",
            "/v1/chat/completions",
            body,
            &rescoped.headers,
            now,
        )
        .is_ok());
    }

    #[test]
    fn fails_closed_on_body_path_method_sig_tamper_skew_mixed_auth_and_bad_credential() {
        let key = PqApiKey::generate_for_org("org-eigna").unwrap();
        let other = PqApiKey::generate_for_org("org-eigna").unwrap();
        let cred = key.to_credential_string().unwrap();
        let pub_rec = key.public_record();
        let now = 1_765_000_000_u64;
        let body = br#"{"model":"eigna-base","messages":[]}"#;

        let signed = sign_pq_request(
            &cred,
            "POST",
            "/v1/chat/completions",
            body,
            Some("eigna://base/eigna-base"),
            Some(now),
        )
        .unwrap();

        // Tampered body fails closed.
        assert!(verify_pq_request_headers(
            &pub_rec,
            "POST",
            "/v1/chat/completions",
            br#"{"model":"eigna-base","messages":[{"role":"user","content":"tampered"}]}"#,
            &signed.headers,
            now,
        )
        .is_err());

        // Tampered method or path fails closed.
        assert!(verify_pq_request_headers(
            &pub_rec,
            "GET",
            "/v1/chat/completions",
            body,
            &signed.headers,
            now,
        )
        .is_err());
        assert!(verify_pq_request_headers(
            &pub_rec,
            "POST",
            "/v1/models",
            body,
            &signed.headers,
            now,
        )
        .is_err());

        // Wrong public key fails closed.
        assert!(verify_pq_request_headers(
            &other.public_record(),
            "POST",
            "/v1/chat/completions",
            body,
            &signed.headers,
            now,
        )
        .is_err());

        // Expired timestamp (>300s skew) fails closed.
        assert!(verify_pq_request_headers(
            &pub_rec,
            "POST",
            "/v1/chat/completions",
            body,
            &signed.headers,
            now + 301,
        )
        .is_err());

        // Tampered signature fails closed.
        let mut bad_sig = signed.headers.clone();
        if let Some((_, val)) = bad_sig
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(HEADER_PQ_SIG))
        {
            let mut bytes = val.as_bytes().to_vec();
            bytes[10] = if bytes[10] == b'A' { b'B' } else { b'A' };
            *val = String::from_utf8(bytes).unwrap();
        }
        assert!(verify_pq_request_headers(
            &pub_rec,
            "POST",
            "/v1/chat/completions",
            body,
            &bad_sig,
            now,
        )
        .is_err());

        // Co-present Authorization header fails closed.
        let mut mixed = signed.headers.clone();
        mixed.push(("Authorization".into(), "Bearer something".into()));
        assert!(verify_pq_request_headers(
            &pub_rec,
            "POST",
            "/v1/chat/completions",
            body,
            &mixed,
            now,
        )
        .is_err());

        // Partial headers fail closed.
        let partial = vec![(HEADER_PQ_AUTH.into(), "eigna-pq1".into())];
        assert!(verify_pq_request_headers(
            &pub_rec,
            "POST",
            "/v1/chat/completions",
            body,
            &partial,
            now,
        )
        .is_err());

        // Corrupted eigna_pq1_ credential fails closed at sign time.
        assert!(sign_pq_request(
            "eigna_pq1_notvalid",
            "GET",
            "/v1/models",
            b"",
            None,
            Some(now)
        )
        .is_err());
    }
}
