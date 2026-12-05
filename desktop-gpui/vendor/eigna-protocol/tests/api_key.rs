//! Unit tests verifying post-quantum API keys (`eigna_pq1_...`), recorded
//! Proof-of-Possession vectors, replay-safe request authentication, and E2E
//! encrypted model payloads across text, image, DICOM, and audio modalities.

use std::collections::HashSet;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use eigna_protocol::{
    key_id, key_id_from_fingerprint, normalize_request_path, open_api_payload, request_pop_digest,
    seal_api_payload, sha384_body, sign_request_pop, verify_request_pop, EignaIdentity, EignaUri,
    PqApiKey, PqApiKeyPublic, ProtocolError, RequestAuthChallenge, SignedRequestAuth,
    DEFAULT_POP_MAX_SKEW_SECS, HEADER_PQ_AUTH, HEADER_PQ_ENVELOPE, HEADER_PQ_KEY_ID,
    HEADER_PQ_NONCE, HEADER_PQ_SIG, HEADER_PQ_TIMESTAMP, POP_NONCE_LEN, PQ_API_KEY_FORMAT_VERSION,
    PQ_API_KEY_PREFIX, PQ_AUTH_SCHEME_V1, PQ_KEY_ID_LEN, SUITE_ID_V1,
};
use serde::Deserialize;

const API_KEY_VECTORS_JSON: &str = include_str!("../vectors/eigna-pq-api-key-v1-vectors.json");

#[derive(Deserialize)]
struct ApiKeyVectorFile {
    vector_version: u8,
    constants: ApiKeyConstantsVector,
    valid_paths: Vec<ValidPathVector>,
    invalid_paths: Vec<InvalidPathVector>,
    recorded_pop_vector: RecordedPopVector,
}

#[derive(Deserialize)]
struct ApiKeyConstantsVector {
    prefix: String,
    format_version: u8,
    key_id_len: usize,
    pop_nonce_len: usize,
    default_pop_max_skew_secs: u64,
    auth_scheme: String,
    header_pq_auth: String,
    header_pq_key_id: String,
    header_pq_timestamp: String,
    header_pq_nonce: String,
    header_pq_sig: String,
    header_pq_envelope: String,
}

#[derive(Deserialize)]
struct ValidPathVector {
    input: String,
    normalized: String,
}

#[derive(Deserialize)]
struct InvalidPathVector {
    input: String,
    reason: String,
}

#[derive(Deserialize)]
struct RecordedPopVector {
    public_record: PqApiKeyPublic,
    request_method: String,
    request_path: String,
    request_uri: String,
    request_body_utf8: String,
    challenge: RequestAuthChallenge,
    expected_pop_digest_hex: String,
    signed_auth: SignedRequestAuth,
    expected_sig_header: String,
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn flip_b64_bit(encoded: &str) -> String {
    let mut raw = B64.decode(encoded).expect("valid base64");
    raw[0] ^= 0x01;
    B64.encode(raw)
}

fn load_vectors() -> ApiKeyVectorFile {
    serde_json::from_str(API_KEY_VECTORS_JSON).expect("api key vectors must deserialize")
}

#[test]
fn verifies_recorded_api_key_constants_and_path_vectors() {
    let v = load_vectors();
    assert_eq!(v.vector_version, 1);
    assert_eq!(v.constants.prefix, PQ_API_KEY_PREFIX);
    assert_eq!(v.constants.format_version, PQ_API_KEY_FORMAT_VERSION);
    assert_eq!(v.constants.key_id_len, PQ_KEY_ID_LEN);
    assert_eq!(v.constants.pop_nonce_len, POP_NONCE_LEN);
    assert_eq!(
        v.constants.default_pop_max_skew_secs,
        DEFAULT_POP_MAX_SKEW_SECS
    );
    assert_eq!(v.constants.auth_scheme, PQ_AUTH_SCHEME_V1);
    assert_eq!(v.constants.header_pq_auth, HEADER_PQ_AUTH);
    assert_eq!(v.constants.header_pq_key_id, HEADER_PQ_KEY_ID);
    assert_eq!(v.constants.header_pq_timestamp, HEADER_PQ_TIMESTAMP);
    assert_eq!(v.constants.header_pq_nonce, HEADER_PQ_NONCE);
    assert_eq!(v.constants.header_pq_sig, HEADER_PQ_SIG);
    assert_eq!(v.constants.header_pq_envelope, HEADER_PQ_ENVELOPE);

    for case in &v.valid_paths {
        assert_eq!(
            normalize_request_path(&case.input).expect("valid path"),
            case.normalized
        );
    }
    for case in &v.invalid_paths {
        assert!(
            normalize_request_path(&case.input).is_err(),
            "expected invalid path {:?} ({}) to fail",
            case.input,
            case.reason
        );
    }
}

#[test]
fn verifies_recorded_public_only_pop_vector_and_rejects_single_bit_tamper() {
    let rec = load_vectors().recorded_pop_vector;

    rec.public_record
        .validate()
        .expect("recorded public record valid");
    assert_eq!(rec.public_record.suite, SUITE_ID_V1);
    assert_eq!(
        key_id(&rec.public_record.public_identity).expect("key_id"),
        rec.public_record.key_id
    );
    assert_eq!(
        key_id_from_fingerprint(&rec.public_record.fingerprint).expect("key_id from fp"),
        rec.public_record.key_id
    );

    let uri: EignaUri = rec.request_uri.parse().expect("uri");
    let rebuilt = RequestAuthChallenge::from_auth_and_request(
        &rec.signed_auth,
        &rec.request_method,
        &rec.request_path,
        uri,
        rec.request_body_utf8.as_bytes(),
    )
    .expect("rebuilt challenge");
    assert_eq!(rebuilt, rec.challenge);
    assert_eq!(
        rebuilt.body_sha384,
        sha384_body(rec.request_body_utf8.as_bytes())
    );

    let digest = request_pop_digest(
        &rec.public_record.key_id,
        &rec.public_record.fingerprint,
        &rebuilt,
    )
    .expect("digest");
    assert_eq!(to_hex(&digest), rec.expected_pop_digest_hex);

    let headers = rec.signed_auth.to_headers().expect("to headers");
    assert_eq!(headers[4].1, rec.expected_sig_header);
    let reparsed = SignedRequestAuth::from_headers(
        &headers[0].1,
        &headers[1].1,
        &headers[2].1,
        &headers[3].1,
        &headers[4].1,
    )
    .expect("from headers");
    assert_eq!(reparsed, rec.signed_auth);

    let ts = rec.challenge.timestamp_unix_secs;
    let verified =
        verify_request_pop(&rec.public_record, &rebuilt, &reparsed, ts, None).expect("verify");
    assert_eq!(verified.key_id, rec.public_record.key_id);
    assert_eq!(verified.fingerprint, rec.public_record.fingerprint);
    assert_eq!(verified.nonce, rec.challenge.nonce);

    // Single-bit tamper in Ed25519 rejected
    let mut bad_ed = rec.signed_auth.clone();
    bad_ed.ed25519_sig = flip_b64_bit(&bad_ed.ed25519_sig);
    assert_eq!(
        verify_request_pop(&rec.public_record, &rebuilt, &bad_ed, ts, None).unwrap_err(),
        ProtocolError::SignatureVerificationFailed("ed25519")
    );

    // Single-bit tamper in ML-DSA-87 rejected
    let mut bad_pq = rec.signed_auth;
    bad_pq.mldsa_sig = flip_b64_bit(&bad_pq.mldsa_sig);
    assert_eq!(
        verify_request_pop(&rec.public_record, &rebuilt, &bad_pq, ts, None).unwrap_err(),
        ProtocolError::SignatureVerificationFailed("ml-dsa-87")
    );
}

#[test]
fn verifies_credential_roundtrip_debug_redaction_and_replay_cache_contract() {
    let key = PqApiKey::generate_for_org("acme-corp").expect("generate key");
    let credential = key.to_credential_string().expect("credential string");
    let restored = PqApiKey::parse(&credential).expect("parse credential");

    assert_eq!(restored.key_id(), key.key_id());
    assert_eq!(restored.fingerprint(), key.fingerprint());
    assert_eq!(restored.org_id(), Some("acme-corp"));

    // Public-only server record serializes cleanly with zero private fields
    let pub_json = serde_json::to_string(&restored.public_record()).expect("serialize public");
    assert!(!pub_json.contains("x25519_sk"));
    assert!(!pub_json.contains("ed25519_seed"));
    assert!(!pub_json.contains("mldsa87_seed"));
    assert!(!pub_json.contains("mlkem1024_dk"));
    let server_pub: PqApiKeyPublic = serde_json::from_str(&pub_json).expect("deserialize public");
    server_pub.validate().expect("server public record valid");

    // Debug output never leaks credential string or secret seeds
    let debug_text = format!("{restored:#?}");
    assert!(debug_text.contains("[REDACTED]"));
    assert!(!debug_text.contains(credential.as_str()));

    // Simulated caller replay-cache enforcement on verified (key_id, nonce)
    let uri: EignaUri = "eigna://org/acme-corp/model/acme-coding-v1"
        .parse()
        .expect("uri");
    let ts = 1_765_010_000_u64;
    let challenge = RequestAuthChallenge::new("POST", "/v1/chat/completions", uri, ts, b"{}")
        .expect("challenge");
    let signed = sign_request_pop(&restored, &challenge).expect("sign");

    let mut seen_nonces: HashSet<(String, String)> = HashSet::new();
    let v1 = verify_request_pop(&server_pub, &challenge, &signed, ts + 5, None).expect("verify 1");
    assert!(seen_nonces.insert((v1.key_id.clone(), v1.nonce.clone())));

    let v2 = verify_request_pop(&server_pub, &challenge, &signed, ts + 6, None).expect("verify 2");
    assert!(!seen_nonces.insert((v2.key_id, v2.nonce)));

    // Expired and future timestamps rejected
    assert!(matches!(
        verify_request_pop(&server_pub, &challenge, &signed, ts + 301, None).unwrap_err(),
        ProtocolError::TimestampOutOfWindow { .. }
    ));
    assert!(matches!(
        verify_request_pop(&server_pub, &challenge, &signed, ts - 301, None).unwrap_err(),
        ProtocolError::TimestampOutOfWindow { .. }
    ));
}

#[test]
fn verifies_e2e_encrypted_payloads_across_text_image_dicom_and_audio_modalities() {
    let client_key = PqApiKey::generate_for_org("acme-labs").expect("client key");
    let client_pub = client_key.public_record();
    let gateway_id = EignaIdentity::generate().expect("gateway identity");

    let mut dicom_16bit = b"DICM".to_vec();
    dicom_16bit.extend_from_slice(&[0x00, 0x02, 0x10, 0x00, 0xff, 0x7f, 0x12, 0x34]);

    let png_magic: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x01];
    let pcm_audio: Vec<u8> = (0u8..128).collect();
    let text_json: Vec<u8> = br#"{"prompt":"Summarize audit findings","temperature":0.1}"#.to_vec();

    let modalities: [(&str, &str, Vec<u8>); 4] = [
        ("eigna://base/coding-v1", "req-text-01", text_json),
        (
            "eigna://org/acme-labs/model/media-v1",
            "req-image-02",
            png_magic,
        ),
        (
            "eigna://org/acme-labs/model/vision-v1",
            "req-dicom-03",
            dicom_16bit,
        ),
        (
            "eigna://org/acme-labs/model/audio-v1",
            "req-audio-04",
            pcm_audio,
        ),
    ];

    for (raw_uri, request_id, payload) in modalities {
        let uri: EignaUri = raw_uri.parse().expect("valid uri");
        let sealed = seal_api_payload(
            client_key.identity(),
            &gateway_id.public_identity(),
            &uri,
            client_key.key_id(),
            request_id,
            &payload,
        )
        .expect("seal payload");

        let opened = open_api_payload(
            &gateway_id,
            &client_pub.public_identity,
            &uri,
            &client_pub.key_id,
            request_id,
            &sealed,
        )
        .expect("open payload");
        assert_eq!(opened, payload);

        // Single-bit tamper in ML-DSA-87 fails closed before decryption
        let mut bad_pq = sealed.clone();
        bad_pq.mldsa_sig = flip_b64_bit(&bad_pq.mldsa_sig);
        assert_eq!(
            open_api_payload(
                &gateway_id,
                &client_pub.public_identity,
                &uri,
                &client_pub.key_id,
                request_id,
                &bad_pq,
            )
            .unwrap_err(),
            ProtocolError::SignatureVerificationFailed("ml-dsa-87")
        );

        // Wrong key_id context rejected fail-closed
        assert_eq!(
            open_api_payload(
                &gateway_id,
                &client_pub.public_identity,
                &uri,
                "ffffffffffffffff",
                request_id,
                &sealed,
            )
            .unwrap_err(),
            ProtocolError::IdentityMismatch
        );
    }
}
