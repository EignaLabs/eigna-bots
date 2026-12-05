//! Reference implementation of the Eigna communication and post-quantum hybrid
//! encryption protocol (`eigna://`).
//!
//! Suite `eigna-v1` combines audited classical and post-quantum primitives via
//! `aws-lc-rs` and `rustls`:
//! - Hybrid KEM: `X25519 + ML-KEM-1024` (NIST FIPS 203 Level 5)
//! - Key derivation: `HKDF-SHA-384` with length-prefixed domain separation
//! - Authenticated encryption: `AES-256-GCM`
//! - Composite hybrid signatures: `Ed25519 + ML-DSA-87` (NIST FIPS 204 Level 5)
//! - Post-quantum transport: TLS 1.3 preferring `X25519MLKEM768` (RFC 10024)

use std::fmt;

pub mod api_key;
pub mod crypto;
pub mod handshake;
pub mod uri;
pub mod wire;

pub use api_key::{
    generate_pop_nonce, key_id, key_id_from_fingerprint, normalize_http_method,
    normalize_request_path, open_api_payload, request_pop_digest, seal_api_payload, sha384_body,
    sign_request_pop, verify_request_pop, PqApiKey, PqApiKeyPublic, RequestAuthChallenge,
    SignedRequestAuth, VerifiedRequestAuth, DEFAULT_POP_MAX_SKEW_SECS, HEADER_PQ_AUTH,
    HEADER_PQ_ENVELOPE, HEADER_PQ_KEY_ID, HEADER_PQ_NONCE, HEADER_PQ_SIG, HEADER_PQ_TIMESTAMP,
    POP_NONCE_LEN, PQ_API_KEY_FORMAT_VERSION, PQ_API_KEY_PREFIX, PQ_AUTH_SCHEME_V1, PQ_KEY_ID_LEN,
};

pub use crypto::{
    install_pq_tls_provider, open_envelope, pq_tls_provider, preferred_tls_kx_group, seal_envelope,
    verify_envelope_signatures, EignaEnvelope, EignaIdentity, EignaIdentitySecret,
    EignaPublicIdentity, HybridSignature,
};
pub use handshake::{ClientHandshakeState, ClientHello, ServerHello, SessionCipher, SessionKeys};
pub use uri::{EignaUri, UriError};
pub use wire::{
    decode_frame, decode_frame_prefix, decrypt_frame, encode_frame, encrypt_frame, Frame,
    FrameKind, FLAG_ENCRYPTED, FRAME_HEADER_LEN, FRAME_MAGIC, MAX_FRAME_PAYLOAD_LEN,
};

/// Wire protocol version for `eigna-v1`.
pub const PROTOCOL_VERSION: u8 = 1;

/// Cryptographic suite identifier for `eigna-v1`.
pub const SUITE_ID_V1: &str = "eigna-v1";

/// Canonical JSON envelope schema identifier for v1.
pub const ENVELOPE_SCHEMA_V1: &str = "eigna-envelope-v1";

/// Hybrid KEM identifier in `eigna-v1`.
pub const KEM_ALGORITHM_V1: &str = "X25519+ML-KEM-1024";

/// AEAD algorithm identifier in `eigna-v1`.
pub const AEAD_ALGORITHM_V1: &str = "AES-256-GCM";

/// Composite hybrid signature algorithm identifier in `eigna-v1`.
pub const SIG_ALGORITHM_V1: &str = "Ed25519+ML-DSA-87";

/// KDF algorithm identifier in `eigna-v1`.
pub const KDF_ALGORITHM_V1: &str = "HKDF-SHA-384";

/// HTTP / transport header carrying the negotiated protocol suite version.
pub const HEADER_PROTOCOL: &str = "X-Eigna-Protocol";

/// HTTP / transport header carrying a base64-encoded `eigna-envelope-v1` payload or metadata.
pub const HEADER_ENVELOPE: &str = "X-Eigna-Envelope";

/// Normative error type for all `eigna://` protocol operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    /// Invalid or non-canonical `eigna://` URI.
    Uri(UriError),
    /// Binary frame or message declared an unsupported protocol version.
    UnsupportedVersion {
        /// Version required by this reader.
        expected: u8,
        /// Version received on the wire.
        received: u8,
    },
    /// Envelope or handshake declared an unrecognized or unsupported suite identifier.
    UnsupportedSuite(String),
    /// Peer attempted a downgrade to a weaker or mismatched algorithm identifier.
    DowngradeRefused(&'static str),
    /// Malformed base64, JSON, or field length in an envelope or handshake message.
    InvalidEncoding(&'static str),
    /// Cryptographic key material failed length, format, or consistency validation.
    InvalidKeyMaterial(&'static str),
    /// Peer fingerprint or target URI did not match expected identity or session binding.
    IdentityMismatch,
    /// One or both composite hybrid signatures (`Ed25519`, `ML-DSA-87`) failed verification.
    SignatureVerificationFailed(&'static str),
    /// AEAD authentication tag verification or KEM decapsulation failed.
    DecryptionFailed,
    /// Received sequence number was lower than the expected monotonic sequence counter.
    ReplayDetected {
        /// Next sequence number expected by the receiver.
        expected: u64,
        /// Replayed sequence number observed in the frame.
        received: u64,
    },
    /// Received sequence number skipped ahead of the expected monotonic sequence counter.
    OutOfOrderSequence {
        /// Next sequence number expected by the receiver.
        expected: u64,
        /// Future sequence number observed in the frame.
        received: u64,
    },
    /// 64-bit monotonic sequence counter reached its ceiling; session must rekey.
    SequenceExhausted,
    /// Binary frame did not start with the 4-byte `EIGP` magic header.
    FrameBadMagic,
    /// Binary frame buffer ended before header or declared payload length completed.
    FrameTruncated,
    /// Exact frame decode encountered unexpected trailing bytes after payload end.
    FrameTrailingBytes,
    /// Frame payload exceeded [`MAX_FRAME_PAYLOAD_LEN`] (16 MiB).
    FrameOversized {
        /// Observed or declared payload length in bytes.
        len: usize,
        /// Maximum permitted payload length in bytes.
        max: usize,
    },
    /// Binary frame declared an unknown `FrameKind` discriminator byte.
    FrameUnknownKind(u8),
    /// Binary frame set reserved or unsupported flag bits.
    FrameInvalidFlags(u16),
    /// Installed `rustls` default crypto provider does not prefer `X25519MLKEM768`.
    TlsProviderMismatch,
    /// Unexpected internal error returned by the underlying audited cryptographic library.
    CryptoInternal(&'static str),
    /// Request authentication timestamp fell outside the permitted clock-skew window.
    TimestampOutOfWindow {
        /// Request timestamp carried by the authentication challenge (Unix seconds).
        timestamp: u64,
        /// Verifier wall-clock reference timestamp (Unix seconds).
        now: u64,
        /// Maximum permitted clock skew in seconds.
        max_skew_secs: u64,
    },
}

impl ProtocolError {
    /// Returns the normative string error code defined in `docs/SPEC.md`.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Uri(_) => "EIGNA_ERR_INVALID_URI",
            Self::UnsupportedVersion { .. } => "EIGNA_ERR_UNSUPPORTED_VERSION",
            Self::UnsupportedSuite(_) => "EIGNA_ERR_UNSUPPORTED_SUITE",
            Self::DowngradeRefused(_) => "EIGNA_ERR_DOWNGRADE_REFUSED",
            Self::InvalidEncoding(_) => "EIGNA_ERR_INVALID_ENCODING",
            Self::InvalidKeyMaterial(_) => "EIGNA_ERR_INVALID_KEY",
            Self::IdentityMismatch => "EIGNA_ERR_IDENTITY_MISMATCH",
            Self::SignatureVerificationFailed(_) => "EIGNA_ERR_SIG_VERIFY_FAILED",
            Self::DecryptionFailed => "EIGNA_ERR_DECRYPTION_FAILED",
            Self::ReplayDetected { .. } => "EIGNA_ERR_REPLAY_DETECTED",
            Self::OutOfOrderSequence { .. } => "EIGNA_ERR_OUT_OF_ORDER",
            Self::SequenceExhausted => "EIGNA_ERR_SEQUENCE_EXHAUSTED",
            Self::FrameBadMagic => "EIGNA_ERR_FRAME_BAD_MAGIC",
            Self::FrameTruncated => "EIGNA_ERR_FRAME_TRUNCATED",
            Self::FrameTrailingBytes => "EIGNA_ERR_FRAME_TRAILING_BYTES",
            Self::FrameOversized { .. } => "EIGNA_ERR_FRAME_OVERSIZED",
            Self::FrameUnknownKind(_) => "EIGNA_ERR_FRAME_UNKNOWN_KIND",
            Self::FrameInvalidFlags(_) => "EIGNA_ERR_FRAME_INVALID_FLAGS",
            Self::TlsProviderMismatch => "EIGNA_ERR_TLS_PROVIDER",
            Self::CryptoInternal(_) => "EIGNA_ERR_CRYPTO_INTERNAL",
            Self::TimestampOutOfWindow { .. } => "EIGNA_ERR_TIMESTAMP_OUT_OF_WINDOW",
        }
    }

    /// Returns the numeric error code carried inside `FrameKind::Error` payloads.
    #[must_use]
    pub const fn wire_code(&self) -> u16 {
        match self {
            Self::Uri(_) => 0x0001,
            Self::UnsupportedVersion { .. } => 0x0002,
            Self::UnsupportedSuite(_) => 0x0003,
            Self::DowngradeRefused(_) => 0x0004,
            Self::InvalidEncoding(_) => 0x0005,
            Self::InvalidKeyMaterial(_) => 0x0006,
            Self::IdentityMismatch => 0x0007,
            Self::SignatureVerificationFailed(_) => 0x0008,
            Self::DecryptionFailed => 0x0009,
            Self::ReplayDetected { .. } => 0x000A,
            Self::OutOfOrderSequence { .. } => 0x000B,
            Self::SequenceExhausted => 0x000C,
            Self::FrameBadMagic => 0x000D,
            Self::FrameTruncated => 0x000E,
            Self::FrameTrailingBytes => 0x000F,
            Self::FrameOversized { .. } => 0x0010,
            Self::FrameUnknownKind(_) => 0x0011,
            Self::FrameInvalidFlags(_) => 0x0012,
            Self::TlsProviderMismatch => 0x0013,
            Self::CryptoInternal(_) => 0x0014,
            Self::TimestampOutOfWindow { .. } => 0x0015,
        }
    }
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Uri(err) => write!(f, "invalid eigna:// URI: {err}"),
            Self::UnsupportedVersion { expected, received } => {
                write!(
                    f,
                    "unsupported protocol version {received} (expected {expected})"
                )
            }
            Self::UnsupportedSuite(suite) => write!(f, "unsupported cryptographic suite: {suite}"),
            Self::DowngradeRefused(reason) => {
                write!(f, "cryptographic downgrade refused: {reason}")
            }
            Self::InvalidEncoding(field) => write!(f, "invalid encoding in field: {field}"),
            Self::InvalidKeyMaterial(reason) => {
                write!(f, "invalid cryptographic key material: {reason}")
            }
            Self::IdentityMismatch => f.write_str("peer identity or URI binding mismatch"),
            Self::SignatureVerificationFailed(alg) => {
                write!(f, "composite signature verification failed ({alg})")
            }
            Self::DecryptionFailed => f.write_str("authenticated decryption failed"),
            Self::ReplayDetected { expected, received } => {
                write!(
                    f,
                    "replay detected: received sequence {received}, expected {expected}"
                )
            }
            Self::OutOfOrderSequence { expected, received } => {
                write!(
                    f,
                    "out-of-order frame: received sequence {received}, expected {expected}"
                )
            }
            Self::SequenceExhausted => {
                f.write_str("session sequence counter exhausted; rekey required")
            }
            Self::FrameBadMagic => f.write_str("invalid binary frame magic header"),
            Self::FrameTruncated => f.write_str("binary frame is truncated"),
            Self::FrameTrailingBytes => f.write_str("unexpected trailing bytes after binary frame"),
            Self::FrameOversized { len, max } => {
                write!(f, "frame payload length {len} exceeds maximum {max} bytes")
            }
            Self::FrameUnknownKind(kind) => write!(f, "unknown binary frame kind: 0x{kind:02x}"),
            Self::FrameInvalidFlags(flags) => {
                write!(f, "invalid binary frame flags: 0x{flags:04x}")
            }
            Self::TlsProviderMismatch => {
                f.write_str("installed TLS provider does not prefer X25519MLKEM768")
            }
            Self::CryptoInternal(op) => write!(f, "cryptographic primitive error during {op}"),
            Self::TimestampOutOfWindow {
                timestamp,
                now,
                max_skew_secs,
            } => write!(
                f,
                "request timestamp {timestamp} outside allowed window (+/-{max_skew_secs}s around {now})"
            ),
        }
    }
}

impl std::error::Error for ProtocolError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Uri(err) => Some(err),
            _ => None,
        }
    }
}

impl From<UriError> for ProtocolError {
    fn from(value: UriError) -> Self {
        Self::Uri(value)
    }
}
