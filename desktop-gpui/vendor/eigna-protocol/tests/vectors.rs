//! Unit tests verifying recorded `eigna-v1` test vectors and public crate contracts.

use std::collections::HashSet;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use eigna_protocol::crypto::{
    AES_256_GCM_KEY_LEN, AES_256_GCM_NONCE_LEN, AES_256_GCM_TAG_LEN, ED25519_PK_LEN,
    ED25519_SIG_LEN, MLDSA_87_PK_LEN, MLDSA_87_SIG_LEN, MLKEM_1024_CT_LEN, MLKEM_1024_DK_LEN,
    MLKEM_1024_PK_LEN, X25519_KEY_LEN,
};
use eigna_protocol::{
    decode_frame, decrypt_frame, encode_frame, encrypt_frame, open_envelope, seal_envelope,
    verify_envelope_signatures, ClientHandshakeState, ClientHello, EignaEnvelope, EignaIdentity,
    EignaPublicIdentity, EignaUri, Frame, FrameKind, ProtocolError, ServerHello, UriError,
    AEAD_ALGORITHM_V1, ENVELOPE_SCHEMA_V1, FRAME_HEADER_LEN, HEADER_ENVELOPE, HEADER_PROTOCOL,
    KDF_ALGORITHM_V1, KEM_ALGORITHM_V1, MAX_FRAME_PAYLOAD_LEN, PROTOCOL_VERSION, SIG_ALGORITHM_V1,
    SUITE_ID_V1,
};
use serde::Deserialize;

const VECTORS_JSON: &str = include_str!("../vectors/eigna-v1-vectors.json");

#[derive(Deserialize)]
struct VectorFile {
    vector_version: u8,
    suite_constants: SuiteConstants,
    valid_uris: Vec<ValidUriVector>,
    invalid_uris: Vec<InvalidUriVector>,
    binary_frames: Vec<BinaryFrameVector>,
    recorded_envelope_vector: RecordedEnvelopeVector,
}

#[derive(Deserialize)]
struct SuiteConstants {
    protocol_version: u8,
    suite_id: String,
    envelope_schema: String,
    kem_algorithm: String,
    aead_algorithm: String,
    sig_algorithm: String,
    kdf_algorithm: String,
    header_protocol: String,
    header_envelope: String,
    frame_magic_ascii: String,
    frame_header_len: usize,
    max_frame_payload_len: usize,
    sizes: SizeConstants,
}

#[derive(Deserialize)]
struct SizeConstants {
    x25519_pk: usize,
    mlkem1024_pk: usize,
    mlkem1024_dk: usize,
    mlkem1024_ct: usize,
    ed25519_pk: usize,
    ed25519_sig: usize,
    mldsa87_pk: usize,
    mldsa87_sig: usize,
    aes256_gcm_key: usize,
    aes256_gcm_nonce: usize,
    aes256_gcm_tag: usize,
}

#[derive(Deserialize)]
struct ValidUriVector {
    input: String,
    canonical: String,
    kind: String,
}

#[derive(Deserialize)]
struct InvalidUriVector {
    input: String,
    reason: String,
}

#[derive(Deserialize)]
struct BinaryFrameVector {
    description: String,
    version: u8,
    kind_byte: u8,
    flags: u16,
    sequence: u64,
    payload_utf8: String,
    wire_hex: String,
}

#[derive(Deserialize)]
struct RecordedEnvelopeVector {
    sender_public_identity: EignaPublicIdentity,
    sender_expected_fingerprint: String,
    recipient_public_identity: EignaPublicIdentity,
    recipient_expected_fingerprint: String,
    envelope: EignaEnvelope,
}

fn from_hex(hex: &str) -> Vec<u8> {
    assert_eq!(hex.len() % 2, 0, "hex length must be even");
    hex.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let s = std::str::from_utf8(pair).expect("ascii hex");
            u8::from_str_radix(s, 16).expect("valid hex byte")
        })
        .collect()
}

fn load_vectors() -> VectorFile {
    serde_json::from_str(VECTORS_JSON).expect("vectors JSON must deserialize")
}

#[test]
fn verifies_suite_constants_vector() {
    let v = load_vectors();
    assert_eq!(v.vector_version, 1);
    let c = v.suite_constants;
    assert_eq!(c.protocol_version, PROTOCOL_VERSION);
    assert_eq!(c.suite_id, SUITE_ID_V1);
    assert_eq!(c.envelope_schema, ENVELOPE_SCHEMA_V1);
    assert_eq!(c.kem_algorithm, KEM_ALGORITHM_V1);
    assert_eq!(c.aead_algorithm, AEAD_ALGORITHM_V1);
    assert_eq!(c.sig_algorithm, SIG_ALGORITHM_V1);
    assert_eq!(c.kdf_algorithm, KDF_ALGORITHM_V1);
    assert_eq!(c.header_protocol, HEADER_PROTOCOL);
    assert_eq!(c.header_envelope, HEADER_ENVELOPE);
    assert_eq!(c.frame_magic_ascii, "EIGP");
    assert_eq!(c.frame_header_len, FRAME_HEADER_LEN);
    assert_eq!(c.max_frame_payload_len, MAX_FRAME_PAYLOAD_LEN);
    assert_eq!(c.sizes.x25519_pk, X25519_KEY_LEN);
    assert_eq!(c.sizes.mlkem1024_pk, MLKEM_1024_PK_LEN);
    assert_eq!(c.sizes.mlkem1024_dk, MLKEM_1024_DK_LEN);
    assert_eq!(c.sizes.mlkem1024_ct, MLKEM_1024_CT_LEN);
    assert_eq!(c.sizes.ed25519_pk, ED25519_PK_LEN);
    assert_eq!(c.sizes.ed25519_sig, ED25519_SIG_LEN);
    assert_eq!(c.sizes.mldsa87_pk, MLDSA_87_PK_LEN);
    assert_eq!(c.sizes.mldsa87_sig, MLDSA_87_SIG_LEN);
    assert_eq!(c.sizes.aes256_gcm_key, AES_256_GCM_KEY_LEN);
    assert_eq!(c.sizes.aes256_gcm_nonce, AES_256_GCM_NONCE_LEN);
    assert_eq!(c.sizes.aes256_gcm_tag, AES_256_GCM_TAG_LEN);
}

#[test]
fn verifies_valid_and_invalid_uri_vectors() {
    let v = load_vectors();
    for case in &v.valid_uris {
        let parsed = EignaUri::parse(&case.input)
            .unwrap_or_else(|e| panic!("expected valid URI {:?}, got {e}", case.input));
        assert_eq!(parsed.canonical(), case.canonical);
        assert_eq!(parsed.kind(), case.kind);
    }
    for case in &v.invalid_uris {
        assert!(
            EignaUri::parse(&case.input).is_err(),
            "expected invalid URI {:?} ({}) to fail",
            case.input,
            case.reason
        );
    }
}

#[test]
fn verifies_recorded_binary_frame_vectors() {
    let v = load_vectors();
    for fv in &v.binary_frames {
        let expected_wire = from_hex(&fv.wire_hex);
        let kind = FrameKind::from_u8(fv.kind_byte).expect("known kind");
        let frame = Frame {
            version: fv.version,
            kind,
            flags: fv.flags,
            sequence: fv.sequence,
            payload: fv.payload_utf8.as_bytes().to_vec(),
        };
        let encoded = encode_frame(&frame).expect("encode vector frame");
        assert_eq!(
            encoded, expected_wire,
            "encode mismatch for {}",
            fv.description
        );

        let decoded = decode_frame(&expected_wire).expect("decode vector frame");
        assert_eq!(decoded, frame, "decode mismatch for {}", fv.description);
    }
}

#[test]
fn verifies_recorded_envelope_schema_fingerprints_and_hybrid_signatures() {
    let v = load_vectors();
    let rec = v.recorded_envelope_vector;

    assert_eq!(
        rec.sender_public_identity.fingerprint().expect("sender fp"),
        rec.sender_expected_fingerprint
    );
    assert_eq!(
        rec.recipient_public_identity
            .fingerprint()
            .expect("recipient fp"),
        rec.recipient_expected_fingerprint
    );

    // Check required envelope JSON keys and field lengths
    let raw_val = serde_json::to_value(&rec.envelope).expect("to_value");
    let obj = raw_val.as_object().expect("envelope must be JSON object");
    for required in [
        "schema",
        "suite",
        "kem",
        "aead",
        "sig",
        "uri",
        "aad",
        "ephemeral_x25519_pk",
        "mlkem_ct",
        "nonce",
        "ciphertext",
        "ed25519_sig",
        "mldsa_sig",
        "sender_fingerprint",
    ] {
        assert!(obj.contains_key(required), "missing field {required}");
    }
    assert_eq!(
        B64.decode(&rec.envelope.ephemeral_x25519_pk).unwrap().len(),
        X25519_KEY_LEN
    );
    assert_eq!(
        B64.decode(&rec.envelope.mlkem_ct).unwrap().len(),
        MLKEM_1024_CT_LEN
    );
    assert_eq!(
        B64.decode(&rec.envelope.nonce).unwrap().len(),
        AES_256_GCM_NONCE_LEN
    );
    assert_eq!(
        B64.decode(&rec.envelope.ed25519_sig).unwrap().len(),
        ED25519_SIG_LEN
    );
    assert_eq!(
        B64.decode(&rec.envelope.mldsa_sig).unwrap().len(),
        MLDSA_87_SIG_LEN
    );

    // Both Ed25519 and ML-DSA-87 composite signatures on the recorded envelope MUST verify.
    verify_envelope_signatures(
        &rec.recipient_public_identity,
        &rec.sender_public_identity,
        &rec.envelope,
    )
    .expect("recorded composite signatures must verify");
}

#[test]
fn verifies_handshake_over_binary_frames_and_all_seven_uri_kinds_in_envelopes() {
    let client = EignaIdentity::generate().expect("client");
    let server = EignaIdentity::generate().expect("server");

    // Verify secret consistency check catches mismatched ML-KEM keypair
    let mut bad_secret = client.export_secret().expect("export");
    bad_secret.mlkem1024_ek = server.public_identity().mlkem1024_pk;
    assert_eq!(
        EignaIdentity::from_secret(&bad_secret).unwrap_err(),
        ProtocolError::InvalidKeyMaterial("mlkem1024 keypair mismatch")
    );

    // Full ClientHello -> Frame -> ServerHello -> Frame -> Encrypted Data Frame round-trip
    let uri: EignaUri = "eigna://plugin/github-issues".parse().expect("uri");
    let (state, ch) = ClientHandshakeState::start(&client, &uri).expect("start");
    let ch_wire = encode_frame(&Frame::new(
        FrameKind::ClientHello,
        0,
        0,
        serde_json::to_vec(&ch).expect("ch json"),
    ))
    .expect("encode ch");
    let ch_frame = decode_frame(&ch_wire).expect("decode ch");
    assert_eq!(ch_frame.kind, FrameKind::ClientHello);
    let ch_parsed: ClientHello = serde_json::from_slice(&ch_frame.payload).expect("parse ch");

    let (sh, mut server_sess) =
        ServerHello::respond(&server, &ch_parsed, &client.public_identity(), &uri)
            .expect("server respond");
    let sh_wire = encode_frame(&Frame::new(
        FrameKind::ServerHello,
        0,
        0,
        serde_json::to_vec(&sh).expect("sh json"),
    ))
    .expect("encode sh");
    let sh_frame = decode_frame(&sh_wire).expect("decode sh");
    assert_eq!(sh_frame.kind, FrameKind::ServerHello);
    let sh_parsed: ServerHello = serde_json::from_slice(&sh_frame.payload).expect("parse sh");

    let mut client_sess = state
        .finish(&sh_parsed, &server.public_identity())
        .expect("client finish");

    let enc = encrypt_frame(&mut client_sess.tx, FrameKind::Data, 0, b"hello wire")
        .expect("encrypt frame");
    let wire = encode_frame(&enc).expect("encode data");
    let dec_frame = decode_frame(&wire).expect("decode data");
    let pt = decrypt_frame(&mut server_sess.rx, &dec_frame).expect("decrypt frame");
    assert_eq!(pt, b"hello wire");

    // Envelope round-trip across all 7 canonical URI kinds
    for raw_uri in [
        "eigna://base/coding-v1",
        "eigna://org/acme/model/custom-1",
        "eigna://bot/cw-01",
        "eigna://vm/vm-01",
        "eigna://handoff/hf-01",
        "eigna://vault/vlt-01",
        "eigna://plugin/slack-alerts",
    ] {
        let u: EignaUri = raw_uri.parse().expect("valid uri");
        let env =
            seal_envelope(&client, &server.public_identity(), &u, b"ctx", b"body").expect("seal");
        let opened = open_envelope(&server, &client.public_identity(), &env).expect("open");
        assert_eq!(opened, b"body");
    }
}

#[test]
fn verifies_protocol_error_codes_are_unique_and_non_empty() {
    let all_errors = [
        ProtocolError::Uri(UriError::Empty),
        ProtocolError::UnsupportedVersion {
            expected: 1,
            received: 9,
        },
        ProtocolError::UnsupportedSuite("bad".into()),
        ProtocolError::DowngradeRefused("kem"),
        ProtocolError::InvalidEncoding("aad"),
        ProtocolError::InvalidKeyMaterial("pk"),
        ProtocolError::IdentityMismatch,
        ProtocolError::SignatureVerificationFailed("ed25519"),
        ProtocolError::DecryptionFailed,
        ProtocolError::ReplayDetected {
            expected: 1,
            received: 0,
        },
        ProtocolError::OutOfOrderSequence {
            expected: 1,
            received: 2,
        },
        ProtocolError::SequenceExhausted,
        ProtocolError::FrameBadMagic,
        ProtocolError::FrameTruncated,
        ProtocolError::FrameTrailingBytes,
        ProtocolError::FrameOversized { len: 1, max: 0 },
        ProtocolError::FrameUnknownKind(0x99),
        ProtocolError::FrameInvalidFlags(0x8000),
        ProtocolError::TlsProviderMismatch,
        ProtocolError::CryptoInternal("test"),
        ProtocolError::TimestampOutOfWindow {
            timestamp: 100,
            now: 500,
            max_skew_secs: 300,
        },
    ];

    let mut string_codes = HashSet::new();
    let mut wire_codes = HashSet::new();
    for err in &all_errors {
        assert!(err.code().starts_with("EIGNA_ERR_"));
        assert_ne!(err.to_string(), "");
        assert!(
            string_codes.insert(err.code()),
            "duplicate code {}",
            err.code()
        );
        assert!(
            wire_codes.insert(err.wire_code()),
            "duplicate wire_code 0x{:04x}",
            err.wire_code()
        );
    }
}
