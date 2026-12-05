//! Post-quantum API key credentials (`eigna_pq1_...`), replay-safe composite
//! Proof-of-Possession (PoP) request authentication, and E2E encrypted API payload
//! helpers for `eigna-v1`.
//!
//! All cryptographic operations rely exclusively on audited `aws-lc-rs` primitives
//! (`X25519`, `ML-KEM-1024`, `Ed25519`, `ML-DSA-87`, `HKDF-SHA-384`, `SHA-256`,
//! `SHA-384`, `AES-256-GCM`). RSA is never used anywhere.

use std::fmt;

use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL};
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha384};
use zeroize::{Zeroize, Zeroizing};

use crate::crypto::{
    hex_lower, open_envelope, seal_envelope, update_lp_sha384, EignaEnvelope, EignaIdentity,
    EignaPublicIdentity, RawIdentitySecret, ED25519_SEED_LEN, ED25519_SIG_LEN, MLDSA_87_SEED_LEN,
    MLDSA_87_SIG_LEN, MLKEM_1024_DK_LEN, MLKEM_1024_PK_LEN, X25519_KEY_LEN,
};
use crate::uri::{validate_and_normalize_segment, EignaUri, MAX_SEGMENT_LEN};
use crate::{ProtocolError, SUITE_ID_V1};

/// Canonical prefix for portable post-quantum API key credentials.
pub const PQ_API_KEY_PREFIX: &str = "eigna_pq1_";

/// Binary credential payload format version for `eigna_pq1_...`.
pub const PQ_API_KEY_FORMAT_VERSION: u8 = 1;

/// Length in lowercase hex characters of a deterministic PQ API key identifier.
pub const PQ_KEY_ID_LEN: usize = 16;

/// Length in bytes of a Proof-of-Possession random replay nonce (128 bits).
pub const POP_NONCE_LEN: usize = 16;

/// Default maximum permitted clock skew in seconds for PoP verification (5 minutes).
pub const DEFAULT_POP_MAX_SKEW_SECS: u64 = 300;

/// Authentication scheme tag carried in [`HEADER_PQ_AUTH`].
pub const PQ_AUTH_SCHEME_V1: &str = "eigna-pq1";

/// HTTP header declaring the post-quantum Proof-of-Possession scheme (`eigna-pq1`).
pub const HEADER_PQ_AUTH: &str = "X-Eigna-PQ-Auth";

/// HTTP header carrying the 16-character lowercase hex PQ API key identifier.
pub const HEADER_PQ_KEY_ID: &str = "X-Eigna-PQ-Key-Id";

/// HTTP header carrying the unsigned decimal Unix timestamp in seconds (UTC).
pub const HEADER_PQ_TIMESTAMP: &str = "X-Eigna-PQ-Timestamp";

/// HTTP header carrying the 32-character lowercase hex 16-byte replay nonce.
pub const HEADER_PQ_NONCE: &str = "X-Eigna-PQ-Nonce";

/// HTTP header carrying the base64url-encoded composite signature (`Ed25519 || ML-DSA-87`).
pub const HEADER_PQ_SIG: &str = "X-Eigna-PQ-Sig";

/// HTTP header indicating or carrying an E2E `eigna-envelope-v1` encrypted API payload.
pub const HEADER_PQ_ENVELOPE: &str = "X-Eigna-PQ-Envelope";

const DOMAIN_API_KEY_POP: &[u8] = b"eigna-v1/api-key-pop";
const DOMAIN_API_PAYLOAD_AAD: &[u8] = b"eigna-v1/api-payload";
const FINGERPRINT_HEX_LEN: usize = 64;
const MAX_HTTP_METHOD_LEN: usize = 32;
const MAX_REQUEST_PATH_LEN: usize = 2048;
const MAX_REQUEST_ID_LEN: usize = 128;
const CREDENTIAL_HEADER_LEN: usize = 3; // 1-byte version + 2-byte big-endian org_id_len
const CREDENTIAL_KEYS_LEN: usize =
    X25519_KEY_LEN + ED25519_SEED_LEN + MLDSA_87_SEED_LEN + MLKEM_1024_DK_LEN + MLKEM_1024_PK_LEN;
const COMPOSITE_SIG_LEN: usize = ED25519_SIG_LEN + MLDSA_87_SIG_LEN;

/// Client-side post-quantum API key credential (`eigna_pq1_...`).
///
/// Wraps a scoped [`EignaIdentity`] (`X25519`, `ML-KEM-1024`, `Ed25519`, `ML-DSA-87`).
/// Secret material is zeroized on drop, `Debug` output is strictly redacted, and this type
/// intentionally does not implement `Serialize` so private keys are never persisted on servers.
pub struct PqApiKey {
    identity: EignaIdentity,
    key_id: String,
    org_id: Option<String>,
}

impl Drop for PqApiKey {
    fn drop(&mut self) {
        self.key_id.zeroize();
        if let Some(ref mut org) = self.org_id {
            org.zeroize();
        }
    }
}

impl fmt::Debug for PqApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PqApiKey")
            .field("suite", &SUITE_ID_V1)
            .field("key_id", &self.key_id)
            .field("fingerprint", &self.identity.fingerprint())
            .field("org_id", &self.org_id)
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

/// Server-stored public record for a post-quantum API key (`eigna_pq1_...`).
///
/// Contains ONLY public keys and derived identifiers; the server NEVER stores any
/// private key material.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PqApiKeyPublic {
    /// Cryptographic suite identifier (`"eigna-v1"`).
    pub suite: String,
    /// Deterministic 16-character lowercase hex key identifier (prefix of `fingerprint`).
    pub key_id: String,
    /// Full 64-character lowercase hex SHA-256 fingerprint of `public_identity`.
    pub fingerprint: String,
    /// Optional canonical organization identifier scoping this key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org_id: Option<String>,
    /// Public key bundle (`X25519`, `ML-KEM-1024`, `Ed25519`, `ML-DSA-87`).
    pub public_identity: EignaPublicIdentity,
}

impl PqApiKeyPublic {
    /// Builds a validated server-side public record from a public identity and optional org scope.
    pub fn from_public_identity(
        public_identity: EignaPublicIdentity,
        org_id: Option<&str>,
    ) -> Result<Self, ProtocolError> {
        let fingerprint = public_identity.fingerprint()?;
        let id = key_id_from_fingerprint(&fingerprint)?;
        let normalized_org = match org_id {
            Some(raw) => Some(normalize_org_id(raw)?),
            None => None,
        };
        Ok(Self {
            suite: SUITE_ID_V1.to_owned(),
            key_id: id,
            fingerprint,
            org_id: normalized_org,
            public_identity,
        })
    }

    /// Validates suite, all four public keys, exact fingerprint and `key_id` binding, and `org_id`.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.suite != SUITE_ID_V1 {
            return Err(ProtocolError::UnsupportedSuite(self.suite.clone()));
        }
        let expected_fp = self.public_identity.fingerprint()?;
        if self.fingerprint != expected_fp {
            return Err(ProtocolError::IdentityMismatch);
        }
        let expected_key_id = key_id_from_fingerprint(&expected_fp)?;
        if self.key_id != expected_key_id {
            return Err(ProtocolError::IdentityMismatch);
        }
        if let Some(ref org) = self.org_id {
            validate_canonical_org_id(org)?;
        }
        Ok(())
    }
}

impl PqApiKey {
    /// Generates a fresh unscoped `eigna-v1` post-quantum API key using the OS CSPRNG.
    pub fn generate() -> Result<Self, ProtocolError> {
        let identity = EignaIdentity::generate()?;
        Self::from_identity(identity, None)
    }

    /// Generates a fresh organization-scoped `eigna-v1` post-quantum API key using the OS CSPRNG.
    pub fn generate_for_org(org_id: &str) -> Result<Self, ProtocolError> {
        let normalized_org = normalize_org_id(org_id)?;
        let identity = EignaIdentity::generate()?;
        Self::from_identity(identity, Some(&normalized_org))
    }

    /// Wraps an existing [`EignaIdentity`] with optional canonical organization scope.
    pub fn from_identity(
        identity: EignaIdentity,
        org_id: Option<&str>,
    ) -> Result<Self, ProtocolError> {
        let normalized_org = match org_id {
            Some(raw) => Some(normalize_org_id(raw)?),
            None => None,
        };
        let id = key_id_from_fingerprint(identity.fingerprint())?;
        Ok(Self {
            identity,
            key_id: id,
            org_id: normalized_org,
        })
    }

    /// Parses a portable `eigna_pq1_<base64url_nopad>` credential string and validates all keys.
    ///
    /// Fails closed on unknown prefix, unsupported version, trailing bytes, non-canonical `org_id`,
    /// malformed keys, or `ML-KEM-1024` encapsulation/decapsulation mismatch.
    pub fn parse(credential: &str) -> Result<Self, ProtocolError> {
        let Some(encoded) = credential.strip_prefix(PQ_API_KEY_PREFIX) else {
            return Err(ProtocolError::InvalidEncoding("pq api key prefix"));
        };
        if encoded.is_empty() {
            return Err(ProtocolError::InvalidEncoding("pq api key body"));
        }

        let raw = Zeroizing::new(
            B64URL
                .decode(encoded)
                .map_err(|_| ProtocolError::InvalidEncoding("pq api key base64url"))?,
        );
        if raw.len() < CREDENTIAL_HEADER_LEN {
            return Err(ProtocolError::InvalidEncoding("pq api key header"));
        }

        let version = raw[0];
        if version != PQ_API_KEY_FORMAT_VERSION {
            return Err(ProtocolError::UnsupportedVersion {
                expected: PQ_API_KEY_FORMAT_VERSION,
                received: version,
            });
        }

        let org_len = usize::from(u16::from_be_bytes([raw[1], raw[2]]));
        if org_len > MAX_SEGMENT_LEN {
            return Err(ProtocolError::InvalidEncoding("pq api key org_id length"));
        }

        let expected_len = CREDENTIAL_HEADER_LEN + org_len + CREDENTIAL_KEYS_LEN;
        if raw.len() != expected_len {
            return Err(ProtocolError::InvalidEncoding("pq api key length"));
        }

        let mut cursor = CREDENTIAL_HEADER_LEN;
        let org_id = if org_len == 0 {
            None
        } else {
            let org_str = std::str::from_utf8(&raw[cursor..cursor + org_len])
                .map_err(|_| ProtocolError::InvalidEncoding("pq api key org_id utf8"))?;
            validate_canonical_org_id(org_str)?;
            cursor += org_len;
            Some(org_str.to_owned())
        };

        let mut x25519_sk = [0u8; X25519_KEY_LEN];
        x25519_sk.copy_from_slice(&raw[cursor..cursor + X25519_KEY_LEN]);
        cursor += X25519_KEY_LEN;

        let mut ed25519_seed = [0u8; ED25519_SEED_LEN];
        ed25519_seed.copy_from_slice(&raw[cursor..cursor + ED25519_SEED_LEN]);
        cursor += ED25519_SEED_LEN;

        let mut mldsa87_seed = [0u8; MLDSA_87_SEED_LEN];
        mldsa87_seed.copy_from_slice(&raw[cursor..cursor + MLDSA_87_SEED_LEN]);
        cursor += MLDSA_87_SEED_LEN;

        let mlkem1024_dk = raw[cursor..cursor + MLKEM_1024_DK_LEN].to_vec();
        cursor += MLKEM_1024_DK_LEN;

        let mlkem1024_ek = raw[cursor..cursor + MLKEM_1024_PK_LEN].to_vec();

        let secret = RawIdentitySecret {
            x25519_sk,
            ed25519_seed,
            mldsa87_seed,
            mlkem1024_dk,
            mlkem1024_ek,
        };
        let identity = EignaIdentity::from_raw_secret(&secret)?;
        let id = key_id_from_fingerprint(identity.fingerprint())?;

        Ok(Self {
            identity,
            key_id: id,
            org_id,
        })
    }

    /// Serializes this credential into its canonical `eigna_pq1_<base64url_nopad>` string.
    ///
    /// Returned inside [`Zeroizing`] so heap secret bytes are overwritten automatically on drop.
    pub fn to_credential_string(&self) -> Result<Zeroizing<String>, ProtocolError> {
        let secret = self.identity.export_raw_secret()?;
        let org_bytes = self.org_id.as_deref().map_or(&[][..], str::as_bytes);
        let org_len = u16::try_from(org_bytes.len())
            .map_err(|_| ProtocolError::InvalidEncoding("pq api key org_id length"))?;

        let total_raw_len = CREDENTIAL_HEADER_LEN + org_bytes.len() + CREDENTIAL_KEYS_LEN;
        let mut raw = Zeroizing::new(Vec::with_capacity(total_raw_len));
        raw.push(PQ_API_KEY_FORMAT_VERSION);
        raw.extend_from_slice(&org_len.to_be_bytes());
        raw.extend_from_slice(org_bytes);
        raw.extend_from_slice(&secret.x25519_sk);
        raw.extend_from_slice(&secret.ed25519_seed);
        raw.extend_from_slice(&secret.mldsa87_seed);
        raw.extend_from_slice(&secret.mlkem1024_dk);
        raw.extend_from_slice(&secret.mlkem1024_ek);

        let b64_len = (total_raw_len * 4).div_ceil(3);
        let mut out = Zeroizing::new(String::with_capacity(PQ_API_KEY_PREFIX.len() + b64_len));
        out.push_str(PQ_API_KEY_PREFIX);
        B64URL.encode_string(&*raw, &mut out);
        Ok(out)
    }

    /// Extracts the public-only server record for registration and verification.
    #[must_use]
    pub fn public_record(&self) -> PqApiKeyPublic {
        PqApiKeyPublic {
            suite: SUITE_ID_V1.to_owned(),
            key_id: self.key_id.clone(),
            fingerprint: self.identity.fingerprint().to_owned(),
            org_id: self.org_id.clone(),
            public_identity: self.identity.public_identity(),
        }
    }

    /// Returns the deterministic 16-character lowercase hex key identifier.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// Returns the full 64-character lowercase hex SHA-256 identity fingerprint.
    #[must_use]
    pub fn fingerprint(&self) -> &str {
        self.identity.fingerprint()
    }

    /// Returns the optional canonical organization identifier scoping this key.
    #[must_use]
    pub fn org_id(&self) -> Option<&str> {
        self.org_id.as_deref()
    }

    /// Returns the cryptographic suite identifier (`"eigna-v1"`).
    #[must_use]
    pub const fn suite(&self) -> &'static str {
        SUITE_ID_V1
    }

    /// Borrows the underlying [`EignaIdentity`] for envelope or handshake operations.
    #[must_use]
    pub const fn identity(&self) -> &EignaIdentity {
        &self.identity
    }

    /// Signs a [`RequestAuthChallenge`] with BOTH `Ed25519` and `ML-DSA-87`.
    pub fn sign_request(
        &self,
        challenge: &RequestAuthChallenge,
    ) -> Result<SignedRequestAuth, ProtocolError> {
        sign_request_pop(self, challenge)
    }

    /// Seals an E2E encrypted API request payload addressed to `recipient_pub`.
    pub fn seal_request_payload(
        &self,
        recipient_pub: &EignaPublicIdentity,
        uri: &EignaUri,
        request_id: &str,
        plaintext: &[u8],
    ) -> Result<EignaEnvelope, ProtocolError> {
        seal_api_payload(
            &self.identity,
            recipient_pub,
            uri,
            &self.key_id,
            request_id,
            plaintext,
        )
    }

    /// Opens an E2E encrypted API response payload sent by `sender_pub` for this key.
    pub fn open_response_payload(
        &self,
        sender_pub: &EignaPublicIdentity,
        expected_uri: &EignaUri,
        expected_request_id: &str,
        envelope: &EignaEnvelope,
    ) -> Result<Vec<u8>, ProtocolError> {
        open_api_payload(
            &self.identity,
            sender_pub,
            expected_uri,
            &self.key_id,
            expected_request_id,
            envelope,
        )
    }
}

/// Derives the deterministic 16-character lowercase hex `key_id` for a public identity.
pub fn key_id(public_identity: &EignaPublicIdentity) -> Result<String, ProtocolError> {
    let fp = public_identity.fingerprint()?;
    key_id_from_fingerprint(&fp)
}

/// Derives the deterministic 16-character lowercase hex `key_id` from a 64-char SHA-256 fingerprint.
pub fn key_id_from_fingerprint(fingerprint: &str) -> Result<String, ProtocolError> {
    validate_fingerprint(fingerprint)?;
    Ok(fingerprint[..PQ_KEY_ID_LEN].to_owned())
}

/// Computes the 48-byte `SHA-384` digest of an HTTP request body.
#[must_use]
pub fn sha384_body(body: &[u8]) -> [u8; 48] {
    Sha384::digest(body).into()
}

/// Generates a fresh 16-byte OS CSPRNG replay nonce encoded as 32 lowercase hex characters.
pub fn generate_pop_nonce() -> Result<String, ProtocolError> {
    let rng = SystemRandom::new();
    let mut bytes = [0u8; POP_NONCE_LEN];
    rng.fill(&mut bytes)
        .map_err(|_| ProtocolError::CryptoInternal("rng pop nonce"))?;
    Ok(hex_lower(&bytes))
}

/// Normalizes an HTTP method into canonical uppercase ASCII letters (for example `"POST"`).
pub fn normalize_http_method(raw: &str) -> Result<String, ProtocolError> {
    if raw.is_empty() || raw.len() > MAX_HTTP_METHOD_LEN {
        return Err(ProtocolError::InvalidEncoding("http method"));
    }
    if !raw.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Err(ProtocolError::InvalidEncoding("http method"));
    }
    Ok(raw.to_ascii_uppercase())
}

/// Normalizes an absolute HTTP request path for canonical PoP signing and verification.
///
/// Enforces a leading `'/'`, collapses redundant slashes, trims trailing slashes (except `"/"`),
/// and strictly forbids query strings, fragments, percent-encoding, backslashes, whitespace,
/// control characters, and dot path-traversal segments.
pub fn normalize_request_path(raw: &str) -> Result<String, ProtocolError> {
    if raw.is_empty() || raw.len() > MAX_REQUEST_PATH_LEN || !raw.starts_with('/') {
        return Err(ProtocolError::InvalidEncoding("request path"));
    }
    if raw
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || !c.is_ascii())
    {
        return Err(ProtocolError::InvalidEncoding("request path control"));
    }
    if raw.contains('\\') {
        return Err(ProtocolError::InvalidEncoding("request path backslash"));
    }
    if raw.contains('%') {
        return Err(ProtocolError::InvalidEncoding(
            "request path percent-encoding",
        ));
    }
    if raw.contains('?') {
        return Err(ProtocolError::InvalidEncoding("request path query"));
    }
    if raw.contains('#') {
        return Err(ProtocolError::InvalidEncoding("request path fragment"));
    }

    let mut normalized = String::with_capacity(raw.len());
    for seg in raw.split('/') {
        if seg.is_empty() {
            continue;
        }
        if seg == "." || seg == ".." || seg.contains("..") {
            return Err(ProtocolError::InvalidEncoding("request path traversal"));
        }
        normalized.push('/');
        normalized.push_str(seg);
    }

    if normalized.is_empty() {
        normalized.push('/');
    }
    Ok(normalized)
}

/// Canonical HTTP/RPC request inputs bound into a composite Proof-of-Possession digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestAuthChallenge {
    /// Uppercase ASCII HTTP method (for example `"POST"`).
    pub method: String,
    /// Normalized absolute HTTP request path starting with `'/'`.
    pub path: String,
    /// Canonical target `eigna://` resource URI.
    pub uri: EignaUri,
    /// Request timestamp in Unix seconds (UTC).
    pub timestamp_unix_secs: u64,
    /// 16 random bytes encoded as 32 lowercase hex characters.
    pub nonce: String,
    /// 48-byte `SHA-384` digest of the exact request body bytes (serialized as 96-char hex).
    #[serde(with = "hex_sha384")]
    pub body_sha384: [u8; 48],
}

impl RequestAuthChallenge {
    /// Constructs a canonical challenge with a fresh 16-byte OS CSPRNG nonce.
    pub fn new(
        method: &str,
        path: &str,
        uri: EignaUri,
        timestamp_unix_secs: u64,
        body: &[u8],
    ) -> Result<Self, ProtocolError> {
        let nonce = generate_pop_nonce()?;
        Self::with_nonce(method, path, uri, timestamp_unix_secs, &nonce, body)
    }

    /// Constructs a canonical challenge using an explicit 32-char lowercase hex nonce.
    pub fn with_nonce(
        method: &str,
        path: &str,
        uri: EignaUri,
        timestamp_unix_secs: u64,
        nonce: &str,
        body: &[u8],
    ) -> Result<Self, ProtocolError> {
        uri.validate()?;
        let method = normalize_http_method(method)?;
        let path = normalize_request_path(path)?;
        let _ = decode_pop_nonce(nonce)?;
        Ok(Self {
            method,
            path,
            uri,
            timestamp_unix_secs,
            nonce: nonce.to_owned(),
            body_sha384: sha384_body(body),
        })
    }

    /// Reconstructs a server-side challenge from incoming HTTP request fields and parsed auth.
    pub fn from_auth_and_request(
        auth: &SignedRequestAuth,
        method: &str,
        path: &str,
        uri: EignaUri,
        body: &[u8],
    ) -> Result<Self, ProtocolError> {
        Self::with_nonce(
            method,
            path,
            uri,
            auth.timestamp_unix_secs,
            &auth.nonce,
            body,
        )
    }

    /// Validates that every field of this challenge is strictly canonical.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.method != normalize_http_method(&self.method)? {
            return Err(ProtocolError::InvalidEncoding("non-canonical http method"));
        }
        if self.path != normalize_request_path(&self.path)? {
            return Err(ProtocolError::InvalidEncoding("non-canonical request path"));
        }
        self.uri.validate()?;
        let _ = decode_pop_nonce(&self.nonce)?;
        Ok(())
    }
}

/// Composite Proof-of-Possession authentication artifact attached to an API request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRequestAuth {
    /// Cryptographic suite identifier (`"eigna-v1"`).
    pub suite: String,
    /// Deterministic 16-character lowercase hex key identifier.
    pub key_id: String,
    /// Request timestamp in Unix seconds (UTC) covered by the signature.
    pub timestamp_unix_secs: u64,
    /// 16-byte random replay-prevention nonce encoded as 32 lowercase hex characters.
    pub nonce: String,
    /// Base64-encoded 64-byte `Ed25519` signature over the PoP digest.
    pub ed25519_sig: String,
    /// Base64-encoded 4627-byte `ML-DSA-87` signature over the PoP digest.
    pub mldsa_sig: String,
}

impl SignedRequestAuth {
    /// Encodes both signatures (`Ed25519 || ML-DSA-87`) as base64url-nopad for [`HEADER_PQ_SIG`].
    pub fn composite_sig_header(&self) -> Result<String, ProtocolError> {
        let ed = B64
            .decode(&self.ed25519_sig)
            .map_err(|_| ProtocolError::InvalidEncoding("ed25519_sig"))?;
        let pq = B64
            .decode(&self.mldsa_sig)
            .map_err(|_| ProtocolError::InvalidEncoding("mldsa_sig"))?;
        if ed.len() != ED25519_SIG_LEN {
            return Err(ProtocolError::SignatureVerificationFailed("ed25519"));
        }
        if pq.len() != MLDSA_87_SIG_LEN {
            return Err(ProtocolError::SignatureVerificationFailed("ml-dsa-87"));
        }
        let mut combined = Vec::with_capacity(COMPOSITE_SIG_LEN);
        combined.extend_from_slice(&ed);
        combined.extend_from_slice(&pq);
        Ok(B64URL.encode(combined))
    }

    /// Formats the five HTTP request authentication headers (`X-Eigna-PQ-*`).
    pub fn to_headers(&self) -> Result<[(&'static str, String); 5], ProtocolError> {
        if self.suite != SUITE_ID_V1 {
            return Err(ProtocolError::UnsupportedSuite(self.suite.clone()));
        }
        validate_key_id(&self.key_id)?;
        let _ = decode_pop_nonce(&self.nonce)?;
        let sig_header = self.composite_sig_header()?;
        Ok([
            (HEADER_PQ_AUTH, PQ_AUTH_SCHEME_V1.to_owned()),
            (HEADER_PQ_KEY_ID, self.key_id.clone()),
            (HEADER_PQ_TIMESTAMP, self.timestamp_unix_secs.to_string()),
            (HEADER_PQ_NONCE, self.nonce.clone()),
            (HEADER_PQ_SIG, sig_header),
        ])
    }

    /// Parses [`SignedRequestAuth`] from the five HTTP request authentication headers.
    ///
    /// Rejects unknown auth schemes, non-canonical timestamps or nonces, invalid key IDs,
    /// and composite signature headers whose decoded length is not exactly 4691 bytes.
    pub fn from_headers(
        auth_scheme: &str,
        key_id: &str,
        timestamp_header: &str,
        nonce: &str,
        sig_header: &str,
    ) -> Result<Self, ProtocolError> {
        if auth_scheme != PQ_AUTH_SCHEME_V1 {
            return Err(ProtocolError::UnsupportedSuite(auth_scheme.to_owned()));
        }
        validate_key_id(key_id)?;
        let timestamp_unix_secs = parse_strict_u64(timestamp_header)?;
        let _ = decode_pop_nonce(nonce)?;

        let combined = B64URL
            .decode(sig_header)
            .map_err(|_| ProtocolError::InvalidEncoding("pq composite signature"))?;
        if combined.len() != COMPOSITE_SIG_LEN {
            return Err(ProtocolError::InvalidEncoding("pq composite signature"));
        }
        let (ed, pq) = combined.split_at(ED25519_SIG_LEN);

        Ok(Self {
            suite: SUITE_ID_V1.to_owned(),
            key_id: key_id.to_owned(),
            timestamp_unix_secs,
            nonce: nonce.to_owned(),
            ed25519_sig: B64.encode(ed),
            mldsa_sig: B64.encode(pq),
        })
    }
}

/// Verified identity and replay-protection metadata returned by [`verify_request_pop`].
///
/// Callers MUST enforce single-use replay rejection on `(key_id, nonce)` for at least
/// `2 * max_skew_secs` (for example via a TTL replay cache).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedRequestAuth {
    /// Verified 16-character lowercase hex key identifier.
    pub key_id: String,
    /// Verified 64-character lowercase hex SHA-256 identity fingerprint.
    pub fingerprint: String,
    /// Optional canonical organization identifier recorded on the public key.
    pub org_id: Option<String>,
    /// Verified 32-character lowercase hex replay nonce (16 random bytes).
    pub nonce: String,
    /// Verified request timestamp in Unix seconds (UTC).
    pub timestamp_unix_secs: u64,
}

/// Computes the canonical 48-byte `SHA-384` PoP digest with length-prefixed domain separation.
pub fn request_pop_digest(
    key_id: &str,
    signer_fingerprint: &str,
    challenge: &RequestAuthChallenge,
) -> Result<[u8; 48], ProtocolError> {
    validate_key_id(key_id)?;
    validate_fingerprint(signer_fingerprint)?;
    challenge.validate()?;
    let nonce_bytes = decode_pop_nonce(&challenge.nonce)?;
    let canonical_uri = challenge.uri.canonical();

    let mut h = Sha384::new();
    update_lp_sha384(&mut h, DOMAIN_API_KEY_POP);
    update_lp_sha384(&mut h, SUITE_ID_V1.as_bytes());
    update_lp_sha384(&mut h, key_id.as_bytes());
    update_lp_sha384(&mut h, signer_fingerprint.as_bytes());
    update_lp_sha384(&mut h, challenge.method.as_bytes());
    update_lp_sha384(&mut h, challenge.path.as_bytes());
    update_lp_sha384(&mut h, canonical_uri.as_bytes());
    update_lp_sha384(&mut h, &challenge.timestamp_unix_secs.to_be_bytes());
    update_lp_sha384(&mut h, &nonce_bytes);
    update_lp_sha384(&mut h, &challenge.body_sha384);
    Ok(h.finalize().into())
}

/// Signs `challenge` with BOTH `Ed25519` and `ML-DSA-87` using `api_key`.
pub fn sign_request_pop(
    api_key: &PqApiKey,
    challenge: &RequestAuthChallenge,
) -> Result<SignedRequestAuth, ProtocolError> {
    let digest = request_pop_digest(api_key.key_id(), api_key.fingerprint(), challenge)?;
    let sig = api_key.identity().sign_hybrid(&digest)?;

    Ok(SignedRequestAuth {
        suite: SUITE_ID_V1.to_owned(),
        key_id: api_key.key_id().to_owned(),
        timestamp_unix_secs: challenge.timestamp_unix_secs,
        nonce: challenge.nonce.clone(),
        ed25519_sig: B64.encode(&sig.ed25519),
        mldsa_sig: B64.encode(&sig.mldsa87),
    })
}

/// Verifies a composite Proof-of-Possession request signature fail-closed.
///
/// Validates the server-stored public record, suite, `key_id` binding, challenge canonicalization,
/// timestamp clock-skew window (defaults to [`DEFAULT_POP_MAX_SKEW_SECS`] when `None`), exact
/// signature lengths, and BOTH `Ed25519` and `ML-DSA-87` signatures.
pub fn verify_request_pop(
    public_key: &PqApiKeyPublic,
    challenge: &RequestAuthChallenge,
    auth: &SignedRequestAuth,
    now_unix_secs: u64,
    max_skew_secs: Option<u64>,
) -> Result<VerifiedRequestAuth, ProtocolError> {
    public_key.validate()?;
    if auth.suite != SUITE_ID_V1 {
        return Err(ProtocolError::UnsupportedSuite(auth.suite.clone()));
    }
    if auth.key_id != public_key.key_id {
        return Err(ProtocolError::IdentityMismatch);
    }
    challenge.validate()?;
    if auth.timestamp_unix_secs != challenge.timestamp_unix_secs || auth.nonce != challenge.nonce {
        return Err(ProtocolError::IdentityMismatch);
    }

    let max_skew = max_skew_secs.unwrap_or(DEFAULT_POP_MAX_SKEW_SECS);
    if now_unix_secs.abs_diff(auth.timestamp_unix_secs) > max_skew {
        return Err(ProtocolError::TimestampOutOfWindow {
            timestamp: auth.timestamp_unix_secs,
            now: now_unix_secs,
            max_skew_secs: max_skew,
        });
    }

    let ed25519_sig = B64
        .decode(&auth.ed25519_sig)
        .map_err(|_| ProtocolError::InvalidEncoding("ed25519_sig"))?;
    let mldsa_sig = B64
        .decode(&auth.mldsa_sig)
        .map_err(|_| ProtocolError::InvalidEncoding("mldsa_sig"))?;

    let digest = request_pop_digest(&public_key.key_id, &public_key.fingerprint, challenge)?;
    public_key
        .public_identity
        .verify_hybrid(&digest, &ed25519_sig, &mldsa_sig)?;

    Ok(VerifiedRequestAuth {
        key_id: public_key.key_id.clone(),
        fingerprint: public_key.fingerprint.clone(),
        org_id: public_key.org_id.clone(),
        nonce: auth.nonce.clone(),
        timestamp_unix_secs: auth.timestamp_unix_secs,
    })
}

/// Seals an arbitrary API payload (text, image, DICOM, or audio bytes) into a signed,
/// post-quantum hybrid encrypted [`EignaEnvelope`] bound to `uri`, `key_id`, and `request_id`.
pub fn seal_api_payload(
    sender: &EignaIdentity,
    recipient_pub: &EignaPublicIdentity,
    uri: &EignaUri,
    key_id: &str,
    request_id: &str,
    plaintext: &[u8],
) -> Result<EignaEnvelope, ProtocolError> {
    uri.validate()?;
    validate_key_id(key_id)?;
    validate_request_id(request_id)?;
    let aad = encode_api_payload_aad(&uri.canonical(), key_id, request_id);
    seal_envelope(sender, recipient_pub, uri, &aad, plaintext)
}

/// Verifies `uri`, `key_id`, `request_id`, and BOTH composite signatures BEFORE decrypting
/// an E2E encrypted API payload envelope.
pub fn open_api_payload(
    recipient: &EignaIdentity,
    sender_pub: &EignaPublicIdentity,
    expected_uri: &EignaUri,
    expected_key_id: &str,
    expected_request_id: &str,
    envelope: &EignaEnvelope,
) -> Result<Vec<u8>, ProtocolError> {
    expected_uri.validate()?;
    validate_key_id(expected_key_id)?;
    validate_request_id(expected_request_id)?;

    let canonical_uri = expected_uri.canonical();
    if envelope.uri != canonical_uri {
        return Err(ProtocolError::IdentityMismatch);
    }

    let expected_aad = encode_api_payload_aad(&canonical_uri, expected_key_id, expected_request_id);
    if envelope.aad != B64.encode(&expected_aad) {
        return Err(ProtocolError::IdentityMismatch);
    }

    open_envelope(recipient, sender_pub, envelope)
}

fn encode_api_payload_aad(canonical_uri: &str, key_id: &str, request_id: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(
        8 * 4
            + DOMAIN_API_PAYLOAD_AAD.len()
            + canonical_uri.len()
            + key_id.len()
            + request_id.len(),
    );
    push_lp(&mut out, DOMAIN_API_PAYLOAD_AAD);
    push_lp(&mut out, canonical_uri.as_bytes());
    push_lp(&mut out, key_id.as_bytes());
    push_lp(&mut out, request_id.as_bytes());
    out
}

fn push_lp(buf: &mut Vec<u8>, bytes: &[u8]) {
    buf.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
    buf.extend_from_slice(bytes);
}

fn normalize_org_id(raw: &str) -> Result<String, ProtocolError> {
    validate_and_normalize_segment(raw).map_err(|_| ProtocolError::InvalidEncoding("org_id"))
}

fn validate_canonical_org_id(org_id: &str) -> Result<(), ProtocolError> {
    let normalized = normalize_org_id(org_id)?;
    if normalized != org_id {
        return Err(ProtocolError::InvalidEncoding("non-canonical org_id"));
    }
    Ok(())
}

fn validate_key_id(id: &str) -> Result<(), ProtocolError> {
    if id.len() != PQ_KEY_ID_LEN || !id.bytes().all(is_lower_hex) {
        return Err(ProtocolError::InvalidEncoding("pq key_id"));
    }
    Ok(())
}

fn validate_fingerprint(fp: &str) -> Result<(), ProtocolError> {
    if fp.len() != FINGERPRINT_HEX_LEN || !fp.bytes().all(is_lower_hex) {
        return Err(ProtocolError::InvalidEncoding("fingerprint"));
    }
    Ok(())
}

fn validate_request_id(request_id: &str) -> Result<(), ProtocolError> {
    if request_id.is_empty()
        || request_id.len() > MAX_REQUEST_ID_LEN
        || !request_id
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'\\')
    {
        return Err(ProtocolError::InvalidEncoding("request_id"));
    }
    Ok(())
}

fn parse_strict_u64(raw: &str) -> Result<u64, ProtocolError> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ProtocolError::InvalidEncoding("pq timestamp"));
    }
    if raw.len() > 1 && raw.starts_with('0') {
        return Err(ProtocolError::InvalidEncoding("pq timestamp"));
    }
    raw.parse::<u64>()
        .map_err(|_| ProtocolError::InvalidEncoding("pq timestamp"))
}

fn decode_pop_nonce(nonce: &str) -> Result<[u8; POP_NONCE_LEN], ProtocolError> {
    decode_lower_hex_exact::<POP_NONCE_LEN>(nonce, "pop nonce")
}

fn decode_lower_hex_exact<const N: usize>(
    hex: &str,
    field: &'static str,
) -> Result<[u8; N], ProtocolError> {
    if hex.len() != N * 2 || !hex.bytes().all(is_lower_hex) {
        return Err(ProtocolError::InvalidEncoding(field));
    }
    let mut out = [0u8; N];
    let bytes = hex.as_bytes();
    for i in 0..N {
        let hi = hex_nibble(bytes[2 * i])?;
        let lo = hex_nibble(bytes[2 * i + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

const fn is_lower_hex(b: u8) -> bool {
    matches!(b, b'0'..=b'9' | b'a'..=b'f')
}

const fn hex_nibble(b: u8) -> Result<u8, ProtocolError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        _ => Err(ProtocolError::InvalidEncoding("hex")),
    }
}

mod hex_sha384 {
    use serde::{de, Deserialize, Deserializer, Serializer};

    use super::{decode_lower_hex_exact, hex_lower};

    pub(super) fn serialize<S>(bytes: &[u8; 48], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&hex_lower(bytes))
    }

    pub(super) fn deserialize<'de, D>(deserializer: D) -> Result<[u8; 48], D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        decode_lower_hex_exact::<48>(&s, "body_sha384").map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flip_b64_byte(encoded: &str) -> String {
        let mut raw = B64.decode(encoded).expect("valid base64");
        raw[0] ^= 0x01;
        B64.encode(raw)
    }

    #[test]
    fn credential_roundtrip_unscoped_and_org_scoped_and_redacted_debug() {
        let unscoped = PqApiKey::generate().expect("generate unscoped key");
        assert_eq!(unscoped.suite(), SUITE_ID_V1);
        assert_eq!(unscoped.key_id().len(), PQ_KEY_ID_LEN);
        assert_eq!(unscoped.key_id(), &unscoped.fingerprint()[..PQ_KEY_ID_LEN]);
        assert_eq!(unscoped.org_id(), None);
        assert_eq!(
            key_id(&unscoped.public_record().public_identity).expect("key_id"),
            unscoped.key_id()
        );

        let cred = unscoped
            .to_credential_string()
            .expect("serialize unscoped credential");
        assert!(cred.starts_with(PQ_API_KEY_PREFIX));
        assert!(!cred.contains('+'));
        assert!(!cred.contains('/'));
        assert!(!cred.contains('='));

        let parsed = PqApiKey::parse(&cred).expect("parse unscoped credential");
        assert_eq!(parsed.key_id(), unscoped.key_id());
        assert_eq!(parsed.fingerprint(), unscoped.fingerprint());
        assert_eq!(parsed.org_id(), None);
        assert_eq!(parsed.public_record(), unscoped.public_record());
        assert_eq!(
            parsed
                .to_credential_string()
                .expect("re-serialize")
                .as_str(),
            cred.as_str()
        );

        let scoped = PqApiKey::generate_for_org("Acme-Finance").expect("generate org key");
        assert_eq!(scoped.org_id(), Some("acme-finance"));
        let scoped_cred = scoped
            .to_credential_string()
            .expect("serialize scoped credential");
        let scoped_parsed = PqApiKey::parse(&scoped_cred).expect("parse scoped credential");
        assert_eq!(scoped_parsed.org_id(), Some("acme-finance"));
        assert_eq!(scoped_parsed.public_record(), scoped.public_record());
        scoped_parsed
            .public_record()
            .validate()
            .expect("public record valid");

        // Debug redaction: zero secret bytes or credential slices may appear in Debug output.
        let dbg_out = format!("{scoped:?}");
        assert!(dbg_out.contains("[REDACTED]"));
        assert!(dbg_out.contains(scoped.key_id()));
        assert!(!dbg_out.contains(PQ_API_KEY_PREFIX));
        let cred_body = scoped_cred
            .strip_prefix(PQ_API_KEY_PREFIX)
            .expect("strip prefix");
        assert!(!dbg_out.contains(&cred_body[..32]));
        let raw_secret = scoped.identity().export_secret().expect("export secret");
        assert!(!dbg_out.contains(&raw_secret.x25519_sk));
        assert!(!dbg_out.contains(&raw_secret.ed25519_seed));
        assert!(!dbg_out.contains(&raw_secret.mldsa87_seed));
    }

    #[test]
    fn rejects_malformed_truncated_wrong_version_and_corrupted_credentials() {
        assert_eq!(
            PqApiKey::parse("eigna_deadbeef").unwrap_err(),
            ProtocolError::InvalidEncoding("pq api key prefix")
        );
        assert_eq!(
            PqApiKey::parse(PQ_API_KEY_PREFIX).unwrap_err(),
            ProtocolError::InvalidEncoding("pq api key body")
        );
        assert_eq!(
            PqApiKey::parse("eigna_pq1_not!base64").unwrap_err(),
            ProtocolError::InvalidEncoding("pq api key base64url")
        );

        let key = PqApiKey::generate_for_org("acme").expect("generate");
        let cred = key.to_credential_string().expect("serialize");
        let mut raw = B64URL
            .decode(cred.strip_prefix(PQ_API_KEY_PREFIX).expect("prefix"))
            .expect("decode");

        // Unsupported format version
        let mut bad_ver = raw.clone();
        bad_ver[0] = 2;
        assert_eq!(
            PqApiKey::parse(&format!("{PQ_API_KEY_PREFIX}{}", B64URL.encode(&bad_ver)))
                .unwrap_err(),
            ProtocolError::UnsupportedVersion {
                expected: 1,
                received: 2,
            }
        );

        // Trailing byte
        let mut trailing = raw.clone();
        trailing.push(0x00);
        assert_eq!(
            PqApiKey::parse(&format!("{PQ_API_KEY_PREFIX}{}", B64URL.encode(&trailing)))
                .unwrap_err(),
            ProtocolError::InvalidEncoding("pq api key length")
        );

        // Non-canonical uppercase org_id inside binary payload
        let mut upper_org = raw.clone();
        upper_org[3] = b'A';
        assert_eq!(
            PqApiKey::parse(&format!("{PQ_API_KEY_PREFIX}{}", B64URL.encode(&upper_org)))
                .unwrap_err(),
            ProtocolError::InvalidEncoding("non-canonical org_id")
        );

        // Corrupted ML-KEM-1024 encapsulation key -> consistency check fails
        let last_idx = raw.len() - 1;
        raw[last_idx] ^= 0xff;
        assert!(matches!(
            PqApiKey::parse(&format!("{PQ_API_KEY_PREFIX}{}", B64URL.encode(&raw))).unwrap_err(),
            ProtocolError::InvalidKeyMaterial(_)
        ));
    }

    #[test]
    fn pop_sign_verify_headers_and_clock_skew_boundaries() {
        let api_key = PqApiKey::generate_for_org("acme-labs").expect("key");
        let pub_rec = api_key.public_record();
        let uri: EignaUri = "eigna://org/acme-labs/model/vision-v1"
            .parse()
            .expect("uri");
        let body = br#"{"study_id":"ct-001","modality":"CR"}"#;
        let ts = 1_765_000_000_u64;

        let challenge =
            RequestAuthChallenge::new("post", "/v1//models/vision-v1/infer/", uri, ts, body)
                .expect("challenge");
        assert_eq!(challenge.method, "POST");
        assert_eq!(challenge.path, "/v1/models/vision-v1/infer");

        let auth = sign_request_pop(&api_key, &challenge).expect("sign pop");

        let headers = auth.to_headers().expect("to headers");
        assert_eq!(headers[0], (HEADER_PQ_AUTH, PQ_AUTH_SCHEME_V1.to_owned()));
        assert_eq!(headers[1], (HEADER_PQ_KEY_ID, api_key.key_id().to_owned()));
        assert_eq!(headers[2], (HEADER_PQ_TIMESTAMP, ts.to_string()));
        assert_eq!(headers[3], (HEADER_PQ_NONCE, challenge.nonce.clone()));
        assert_eq!(headers[4].0, HEADER_PQ_SIG);

        let parsed_auth = SignedRequestAuth::from_headers(
            &headers[0].1,
            &headers[1].1,
            &headers[2].1,
            &headers[3].1,
            &headers[4].1,
        )
        .expect("from headers");
        assert_eq!(parsed_auth, auth);

        let verified =
            verify_request_pop(&pub_rec, &challenge, &parsed_auth, ts, None).expect("verify exact");
        assert_eq!(verified.key_id, api_key.key_id());
        assert_eq!(verified.fingerprint, api_key.fingerprint());
        assert_eq!(verified.org_id.as_deref(), Some("acme-labs"));
        assert_eq!(verified.nonce, challenge.nonce);
        assert_eq!(verified.timestamp_unix_secs, ts);

        verify_request_pop(
            &pub_rec,
            &challenge,
            &auth,
            ts + DEFAULT_POP_MAX_SKEW_SECS,
            None,
        )
        .expect("exact upper skew boundary accepted");
        verify_request_pop(
            &pub_rec,
            &challenge,
            &auth,
            ts - DEFAULT_POP_MAX_SKEW_SECS,
            None,
        )
        .expect("exact lower skew boundary accepted");

        assert_eq!(
            verify_request_pop(
                &pub_rec,
                &challenge,
                &auth,
                ts + DEFAULT_POP_MAX_SKEW_SECS + 1,
                None,
            )
            .unwrap_err(),
            ProtocolError::TimestampOutOfWindow {
                timestamp: ts,
                now: ts + DEFAULT_POP_MAX_SKEW_SECS + 1,
                max_skew_secs: DEFAULT_POP_MAX_SKEW_SECS,
            }
        );
        assert_eq!(
            verify_request_pop(
                &pub_rec,
                &challenge,
                &auth,
                ts - DEFAULT_POP_MAX_SKEW_SECS - 1,
                None,
            )
            .unwrap_err(),
            ProtocolError::TimestampOutOfWindow {
                timestamp: ts,
                now: ts - DEFAULT_POP_MAX_SKEW_SECS - 1,
                max_skew_secs: DEFAULT_POP_MAX_SKEW_SECS,
            }
        );
        assert!(matches!(
            verify_request_pop(&pub_rec, &challenge, &auth, ts + 31, Some(30)).unwrap_err(),
            ProtocolError::TimestampOutOfWindow {
                max_skew_secs: 30,
                ..
            }
        ));
    }

    #[test]
    fn pop_rejects_single_algorithm_tamper_wrong_lengths_and_request_mismatches() {
        let api_key = PqApiKey::generate().expect("key");
        let pub_rec = api_key.public_record();
        let uri: EignaUri = "eigna://base/coding-v1".parse().expect("uri");
        let body = br#"{"messages":[{"role":"user","content":"ping"}]}"#;
        let ts = 1_765_000_500_u64;

        let challenge =
            RequestAuthChallenge::new("POST", "/v1/chat/completions", uri.clone(), ts, body)
                .expect("challenge");
        let auth = api_key.sign_request(&challenge).expect("sign");

        // Single-bit tamper in Ed25519 signature -> rejected
        let mut bad_ed = auth.clone();
        bad_ed.ed25519_sig = flip_b64_byte(&bad_ed.ed25519_sig);
        assert_eq!(
            verify_request_pop(&pub_rec, &challenge, &bad_ed, ts, None).unwrap_err(),
            ProtocolError::SignatureVerificationFailed("ed25519")
        );

        // Single-bit tamper in ML-DSA-87 signature -> rejected
        let mut bad_pq = auth.clone();
        bad_pq.mldsa_sig = flip_b64_byte(&bad_pq.mldsa_sig);
        assert_eq!(
            verify_request_pop(&pub_rec, &challenge, &bad_pq, ts, None).unwrap_err(),
            ProtocolError::SignatureVerificationFailed("ml-dsa-87")
        );

        // Truncated Ed25519 and ML-DSA-87 signatures -> rejected
        let mut short_ed = auth.clone();
        short_ed.ed25519_sig = B64.encode([0u8; ED25519_SIG_LEN - 1]);
        assert_eq!(
            verify_request_pop(&pub_rec, &challenge, &short_ed, ts, None).unwrap_err(),
            ProtocolError::SignatureVerificationFailed("ed25519")
        );
        let mut short_pq = auth.clone();
        short_pq.mldsa_sig = B64.encode([0u8; 64]);
        assert_eq!(
            verify_request_pop(&pub_rec, &challenge, &short_pq, ts, None).unwrap_err(),
            ProtocolError::SignatureVerificationFailed("ml-dsa-87")
        );

        // Body, method, path, and URI mismatches -> rejected
        let bad_body = RequestAuthChallenge::from_auth_and_request(
            &auth,
            "POST",
            "/v1/chat/completions",
            uri.clone(),
            b"{}",
        )
        .expect("bad body");
        assert!(matches!(
            verify_request_pop(&pub_rec, &bad_body, &auth, ts, None).unwrap_err(),
            ProtocolError::SignatureVerificationFailed(_)
        ));

        let bad_method = RequestAuthChallenge::from_auth_and_request(
            &auth,
            "PUT",
            "/v1/chat/completions",
            uri.clone(),
            body,
        )
        .expect("bad method");
        assert!(matches!(
            verify_request_pop(&pub_rec, &bad_method, &auth, ts, None).unwrap_err(),
            ProtocolError::SignatureVerificationFailed(_)
        ));

        let bad_path =
            RequestAuthChallenge::from_auth_and_request(&auth, "POST", "/v1/chat/other", uri, body)
                .expect("bad path");
        assert!(matches!(
            verify_request_pop(&pub_rec, &bad_path, &auth, ts, None).unwrap_err(),
            ProtocolError::SignatureVerificationFailed(_)
        ));

        let other_uri: EignaUri = "eigna://base/legal-v1".parse().expect("other uri");
        let bad_uri = RequestAuthChallenge::from_auth_and_request(
            &auth,
            "POST",
            "/v1/chat/completions",
            other_uri,
            body,
        )
        .expect("bad uri");
        assert!(matches!(
            verify_request_pop(&pub_rec, &bad_uri, &auth, ts, None).unwrap_err(),
            ProtocolError::SignatureVerificationFailed(_)
        ));
    }

    #[test]
    fn rejects_adversarial_paths_methods_nonces_headers_and_tampered_public_records() {
        for bad_path in [
            "",
            "v1/chat",
            "/v1/../admin",
            "/v1/./chat",
            "/v1/a..b",
            "/v1/chat?x=1",
            "/v1/chat#frag",
            "/v1/%2e%2e/admin",
            "/v1/chat\\evil",
            "/v1/chat\r\n",
        ] {
            assert!(
                normalize_request_path(bad_path).is_err(),
                "expected invalid path {bad_path:?}"
            );
        }
        assert_eq!(normalize_request_path("/").expect("root"), "/");
        assert_eq!(normalize_request_path("///").expect("slashes"), "/");

        for bad_method in ["", "GET POST", "PO5T", "POST\n"] {
            assert!(normalize_http_method(bad_method).is_err());
        }

        // Uppercase hex nonce rejected to prevent replay-cache casing bypass
        let uri: EignaUri = "eigna://base/coding-v1".parse().expect("uri");
        assert!(RequestAuthChallenge::with_nonce(
            "POST",
            "/v1/chat/completions",
            uri,
            1_765_000_000,
            "0123456789ABCDEF0123456789abcdef",
            b"",
        )
        .is_err());

        // Tampered public record key_id or fingerprint rejected before verification
        let key = PqApiKey::generate().expect("key");
        let mut bad_pub = key.public_record();
        bad_pub.key_id = "0000000000000000".to_owned();
        assert_eq!(
            bad_pub.validate().unwrap_err(),
            ProtocolError::IdentityMismatch
        );

        // Header parser rejects unknown auth scheme, non-canonical timestamp, wrong sig length
        assert!(SignedRequestAuth::from_headers(
            "bearer",
            key.key_id(),
            "1765000000",
            "0123456789abcdef0123456789abcdef",
            &B64URL.encode([0u8; COMPOSITE_SIG_LEN]),
        )
        .is_err());
        assert!(SignedRequestAuth::from_headers(
            PQ_AUTH_SCHEME_V1,
            key.key_id(),
            "01765000000",
            "0123456789abcdef0123456789abcdef",
            &B64URL.encode([0u8; COMPOSITE_SIG_LEN]),
        )
        .is_err());
        assert!(SignedRequestAuth::from_headers(
            PQ_AUTH_SCHEME_V1,
            key.key_id(),
            "1765000000",
            "0123456789abcdef0123456789abcdef",
            &B64URL.encode([0u8; 64]),
        )
        .is_err());
    }

    #[test]
    fn e2e_api_payload_roundtrip_and_context_binding_enforcement() {
        let client_key = PqApiKey::generate_for_org("acme-finance").expect("client key");
        let client_pub = client_key.public_record();
        let gateway_id = EignaIdentity::generate().expect("gateway");
        let uri: EignaUri = "eigna://org/acme-finance/model/acme-finance-coding-v1"
            .parse()
            .expect("uri");
        let req_id = "req_01j9abc123";

        // Client -> Gateway encrypted request payload
        let req_payload = b"confidential smart contract review prompt";
        let req_env = client_key
            .seal_request_payload(&gateway_id.public_identity(), &uri, req_id, req_payload)
            .expect("seal request");

        let decrypted_req = open_api_payload(
            &gateway_id,
            &client_pub.public_identity,
            &uri,
            &client_pub.key_id,
            req_id,
            &req_env,
        )
        .expect("open request");
        assert_eq!(decrypted_req, req_payload);

        // Wrong request_id splice -> IdentityMismatch before decryption
        assert_eq!(
            open_api_payload(
                &gateway_id,
                &client_pub.public_identity,
                &uri,
                &client_pub.key_id,
                "req_01j9other999",
                &req_env,
            )
            .unwrap_err(),
            ProtocolError::IdentityMismatch
        );

        // Wrong URI splice -> IdentityMismatch before decryption
        let wrong_uri: EignaUri = "eigna://base/coding-v1".parse().expect("wrong uri");
        assert_eq!(
            open_api_payload(
                &gateway_id,
                &client_pub.public_identity,
                &wrong_uri,
                &client_pub.key_id,
                req_id,
                &req_env,
            )
            .unwrap_err(),
            ProtocolError::IdentityMismatch
        );

        // Gateway -> Client encrypted response payload
        let resp_payload = b"verified contract invariants and patch";
        let resp_env = seal_api_payload(
            &gateway_id,
            &client_pub.public_identity,
            &uri,
            &client_pub.key_id,
            req_id,
            resp_payload,
        )
        .expect("seal response");

        let decrypted_resp = client_key
            .open_response_payload(&gateway_id.public_identity(), &uri, req_id, &resp_env)
            .expect("open response");
        assert_eq!(decrypted_resp, resp_payload);
    }
}
