//! Zero-Knowledge Client-Held Post-Quantum Data Encryption (`eigna-zk-record-v1`).
//!
//! Every client record destined for cloud storage (chat texts, uploaded images, radiographs,
//! transcripts, document blobs) is sealed locally on the user's device with the user's own
//! local Post-Quantum Data Keypair (`X25519 + ML-KEM-1024 + Ed25519 + ML-DSA-87 +
//! HKDF-SHA-384 + AES-256-GCM`) BEFORE leaving the device. Neither Eigna nor any database
//! administrator can decrypt client records; only `Eigna Bots` holding the user's private
//! key on their own device can open them.
//!
//! Like a self-custody wallet, revealing or exporting the private recovery key is gated
//! behind mandatory OS Passkey / biometric verification (`PasskeyVerifier`, fail-closed).

use crate::pq_vault::{PqVaultIdentity, PQ_PROTOCOL_VERSION};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use eigna_protocol::{
    open_envelope, seal_envelope, EignaEnvelope, EignaIdentity, EignaPublicIdentity, EignaUri,
    SUITE_ID_V1,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;
use std::path::Path;

pub const ZK_RECORD_SCHEMA_V1: &str = "eigna-zk-record-v1";
pub const PASSKEY_REVEAL_REASON: &str = "Verify your passkey to reveal your Eigna secret key";
pub const REVEALED_SECRET_TTL_SECS: u64 = 30;
pub const ZK_SELF_CUSTODY_SUMMARY: &str = "Your private encryption key stays on this computer. Texts, images and files synced to Eigna are sealed with X25519 + ML-KEM-1024 + Ed25519 + ML-DSA-87 so only your device can decrypt them.";
pub const ZK_WALLET_PASSKEY_NOTE: &str =
    "You hold your own key, like a wallet. Passkey verification is required to reveal your secret.";

const MAX_CONTENT_TYPE_LEN: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZkRecordKind {
    ChatText,
    Note,
    Image,
    Radiograph,
    Transcript,
    DocumentBlob,
}

impl ZkRecordKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ChatText => "chat_text",
            Self::Note => "note",
            Self::Image => "image",
            Self::Radiograph => "radiograph",
            Self::Transcript => "transcript",
            Self::DocumentBlob => "document_blob",
        }
    }

    pub fn from_wire(raw: &str) -> Option<Self> {
        match raw.trim() {
            "chat_text" => Some(Self::ChatText),
            "note" => Some(Self::Note),
            "image" => Some(Self::Image),
            "radiograph" => Some(Self::Radiograph),
            "transcript" => Some(Self::Transcript),
            "document_blob" => Some(Self::DocumentBlob),
            _ => None,
        }
    }

    pub fn uri_slug(self) -> &'static str {
        match self {
            Self::ChatText => "chat",
            Self::Note => "note",
            Self::Image => "image",
            Self::Radiograph => "radiograph",
            Self::Transcript => "transcript",
            Self::DocumentBlob => "blob",
        }
    }
}

/// Zero-knowledge encrypted client record ready for cloud DB storage.
/// Contains ZERO plaintext fields; even content type and raw bytes live strictly inside `envelope`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZkEncryptedRecord {
    pub record_id: String,
    pub org_id: String,
    pub kind: ZkRecordKind,
    pub uri: String,
    pub owner_fingerprint: String,
    pub ciphertext_sha256: String,
    pub envelope: EignaEnvelope,
}

/// Public-only key bundle safe to register with Eigna's server (NEVER contains private keys).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicKeyBundle {
    pub protocol: String,
    pub fingerprint: String,
    pub public_identity: EignaPublicIdentity,
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn validate_id(label: &str, value: &str) -> Result<String, String> {
    let clean = value.trim();
    if clean.is_empty() {
        return Err(format!("{label} must not be empty."));
    }
    if clean.len() > 256 || clean.chars().any(char::is_control) {
        return Err(format!("{label} contains invalid characters."));
    }
    Ok(clean.to_string())
}

/// Computes the canonical `eigna://vault/zk-<kind>-<digest24>` URI binding `(org_id, record_id, kind)`.
pub fn zk_record_uri(
    org_id: &str,
    record_id: &str,
    kind: ZkRecordKind,
) -> Result<EignaUri, String> {
    let org = validate_id("org_id", org_id)?;
    let rec = validate_id("record_id", record_id)?;
    let mut hasher = Sha256::new();
    hasher.update(ZK_RECORD_SCHEMA_V1.as_bytes());
    hasher.update(b"\0uri\0");
    hasher.update(org.as_bytes());
    hasher.update(b"\0");
    hasher.update(rec.as_bytes());
    hasher.update(b"\0");
    hasher.update(kind.as_str().as_bytes());
    let digest = hex_lower(&hasher.finalize());
    let vault_id = format!("zk-{}-{}", kind.uri_slug(), &digest[..24]);
    let uri = EignaUri::Vault { vault_id };
    uri.validate()
        .map_err(|e| format!("Invalid zero-knowledge record URI: {e}"))?;
    Ok(uri)
}

fn zk_record_aad(org_id: &str, record_id: &str, kind: ZkRecordKind) -> Vec<u8> {
    let mut aad = Vec::with_capacity(
        ZK_RECORD_SCHEMA_V1.len() + org_id.len() + record_id.len() + kind.as_str().len() + 3,
    );
    aad.extend_from_slice(ZK_RECORD_SCHEMA_V1.as_bytes());
    aad.push(0);
    aad.extend_from_slice(org_id.as_bytes());
    aad.push(0);
    aad.extend_from_slice(record_id.as_bytes());
    aad.push(0);
    aad.extend_from_slice(kind.as_str().as_bytes());
    aad
}

fn compute_ciphertext_sha256(envelope: &EignaEnvelope) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"eigna-zk-ct-v1\0");
    hasher.update(envelope.uri.as_bytes());
    hasher.update(b"\0");
    hasher.update(envelope.ephemeral_x25519_pk.as_bytes());
    hasher.update(b"\0");
    hasher.update(envelope.mlkem_ct.as_bytes());
    hasher.update(b"\0");
    hasher.update(envelope.nonce.as_bytes());
    hasher.update(b"\0");
    hasher.update(envelope.ciphertext.as_bytes());
    hex_lower(&hasher.finalize())
}

/// Computes the canonical SHA-256 digest of decoded `envelope.ciphertext` bytes matching
/// the Eigna gateway's `/v1/vault/records` integrity checksum.
pub fn compute_server_ciphertext_sha256(envelope: &EignaEnvelope) -> Result<String, String> {
    let decoded = B64
        .decode(&envelope.ciphertext)
        .map_err(|_| "Zero-knowledge envelope ciphertext base64 is invalid.".to_string())?;
    Ok(hex_lower(&Sha256::digest(&decoded)))
}

fn encode_framed_payload(content_type: &str, plaintext_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let ct = content_type.trim();
    if ct.is_empty() || ct.len() > MAX_CONTENT_TYPE_LEN || ct.chars().any(char::is_control) {
        return Err("Invalid content_type for encrypted client record.".into());
    }
    let ct_bytes = ct.as_bytes();
    let mut out = Vec::with_capacity(4 + ct_bytes.len() + plaintext_bytes.len());
    out.extend_from_slice(&(ct_bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(ct_bytes);
    out.extend_from_slice(plaintext_bytes);
    Ok(out)
}

fn decode_framed_payload(framed: &[u8]) -> Result<(String, Vec<u8>), String> {
    if framed.len() < 4 {
        return Err("Decrypted record payload is truncated.".into());
    }
    let ct_len = u32::from_be_bytes([framed[0], framed[1], framed[2], framed[3]]) as usize;
    if ct_len == 0 || ct_len > MAX_CONTENT_TYPE_LEN || framed.len() < 4 + ct_len {
        return Err("Decrypted record header is invalid.".into());
    }
    let ct = std::str::from_utf8(&framed[4..4 + ct_len])
        .map_err(|_| "Decrypted record content_type is not valid UTF-8.".to_string())?
        .to_string();
    Ok((ct, framed[4 + ct_len..].to_vec()))
}

/// Seals a client record locally using the user's own Post-Quantum Data Keypair
/// (`X25519 + ML-KEM-1024 + Ed25519 + ML-DSA-87 + HKDF-SHA-384 + AES-256-GCM`).
pub fn seal_client_record(
    identity: &EignaIdentity,
    org_id: &str,
    record_id: &str,
    kind: ZkRecordKind,
    content_type: &str,
    plaintext_bytes: &[u8],
) -> Result<ZkEncryptedRecord, String> {
    let org = validate_id("org_id", org_id)?;
    let rec = validate_id("record_id", record_id)?;
    let uri = zk_record_uri(&org, &rec, kind)?;
    let aad = zk_record_aad(&org, &rec, kind);
    let framed = encode_framed_payload(content_type, plaintext_bytes)?;
    let pub_id = identity.public_identity();
    let envelope = seal_envelope(identity, &pub_id, &uri, &aad, &framed)
        .map_err(|e| format!("Failed sealing client record: {e}"))?;
    let ciphertext_sha256 = compute_ciphertext_sha256(&envelope);

    Ok(ZkEncryptedRecord {
        record_id: rec,
        org_id: org,
        kind,
        uri: uri.canonical(),
        owner_fingerprint: identity.fingerprint().to_string(),
        ciphertext_sha256,
        envelope,
    })
}

/// Decrypts and authenticates a remote `EignaEnvelope` locally using the owner's private PQ
/// keypair. Fails closed on org mismatch, key mismatch, URI/AAD tampering, or bad signatures.
pub fn open_client_envelope(
    identity: &EignaIdentity,
    expected_org_id: &str,
    record_id: &str,
    kind: ZkRecordKind,
    envelope: &EignaEnvelope,
) -> Result<(String, Vec<u8>), String> {
    let expected_org = validate_id("expected_org_id", expected_org_id)?;
    let rec_id = validate_id("record_id", record_id)?;
    if envelope.sender_fingerprint != identity.fingerprint() {
        return Err("Zero-knowledge record belongs to a different local encryption key.".into());
    }
    let expected_uri = zk_record_uri(&expected_org, &rec_id, kind)?.canonical();
    if envelope.uri != expected_uri {
        return Err("Zero-knowledge record URI binding mismatch.".into());
    }
    let expected_aad = zk_record_aad(&expected_org, &rec_id, kind);
    let decoded_aad = B64
        .decode(&envelope.aad)
        .map_err(|_| "Zero-knowledge record AAD encoding is invalid.".to_string())?;
    if decoded_aad != expected_aad {
        return Err("Zero-knowledge record AAD binding mismatch.".into());
    }

    let pub_id = identity.public_identity();
    let framed = open_envelope(identity, &pub_id, envelope)
        .map_err(|e| format!("Failed opening zero-knowledge record: {e}"))?;
    decode_framed_payload(&framed)
}

/// Decrypts and authenticates a `ZkEncryptedRecord` locally using the owner's private PQ keypair.
/// Fails closed on org mismatch, key mismatch, URI/AAD tampering, digest tampering, or bad signatures.
pub fn open_client_record(
    identity: &EignaIdentity,
    expected_org_id: &str,
    record: &ZkEncryptedRecord,
) -> Result<(String, Vec<u8>), String> {
    let expected_org = validate_id("expected_org_id", expected_org_id)?;
    if record.org_id != expected_org {
        return Err("Zero-knowledge record org_id mismatch.".into());
    }
    if record.owner_fingerprint != identity.fingerprint() {
        return Err("Zero-knowledge record belongs to a different local encryption key.".into());
    }
    let expected_uri = zk_record_uri(&record.org_id, &record.record_id, record.kind)?.canonical();
    if record.uri != expected_uri {
        return Err("Zero-knowledge record URI binding mismatch.".into());
    }
    let expected_ct_sha = compute_ciphertext_sha256(&record.envelope);
    if record.ciphertext_sha256 != expected_ct_sha {
        return Err("Zero-knowledge record ciphertext digest mismatch.".into());
    }
    open_client_envelope(
        identity,
        &expected_org,
        &record.record_id,
        record.kind,
        &record.envelope,
    )
}

/// Exports ONLY the public identity and SHA-256 fingerprint for server registration.
/// NEVER includes private key material.
pub fn export_public_key_bundle(identity: &EignaIdentity) -> PublicKeyBundle {
    PublicKeyBundle {
        protocol: PQ_PROTOCOL_VERSION.to_string(),
        fingerprint: identity.fingerprint().to_string(),
        public_identity: identity.public_identity(),
    }
}

/// Mandatory OS Passkey / biometric verification gate (fail-closed) for revealing recovery secrets.
pub trait PasskeyVerifier {
    fn verify(&self, reason: &str) -> Result<(), String>;
}

/// OS-native Passkey / Touch ID verifier using Apple `LocalAuthentication` on macOS.
/// Fails closed on cancel, biometric failure, unavailable hardware, or unsupported OS.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemPasskeyVerifier;

impl PasskeyVerifier for SystemPasskeyVerifier {
    fn verify(&self, reason: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            const SWIFT_LA_SCRIPT: &str = r#"
import Foundation
import LocalAuthentication

let reason = ProcessInfo.processInfo.environment["EIGNA_PASSKEY_REASON"]
    ?? "Verify your passkey to reveal your Eigna secret key"
let ctx = LAContext()
var authErr: NSError?
guard ctx.canEvaluatePolicy(.deviceOwnerAuthentication, error: &authErr) else {
    fputs("PASSKEY_UNAVAILABLE: \(authErr?.localizedDescription ?? "unavailable")\n", stderr)
    exit(2)
}
let sem = DispatchSemaphore(value: 0)
var verified = false
var detail = "cancelled"
ctx.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason) { ok, err in
    verified = ok
    if let err = err {
        detail = err.localizedDescription
    }
    sem.signal()
}
sem.wait()
if verified {
    print("PASSKEY_OK")
    exit(0)
} else {
    fputs("PASSKEY_DENIED: \(detail)\n", stderr)
    exit(1)
}
"#;
            let output = std::process::Command::new("/usr/bin/swift")
                .args(["-e", SWIFT_LA_SCRIPT])
                .env("EIGNA_PASSKEY_REASON", reason)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .output()
                .map_err(|err| {
                    format!("Passkey verification unavailable (failed closed): {err}")
                })?;

            let stdout = String::from_utf8_lossy(&output.stdout);
            if output.status.success() && stdout.trim() == "PASSKEY_OK" {
                return Ok(());
            }
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = stderr
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("Passkey verification was cancelled or failed.");
            Err(format!("Passkey verification failed: {detail}"))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = reason;
            Err("OS passkey verification is required to reveal the recovery secret.".into())
        }
    }
}

/// Temporarily revealed recovery secret kept only in transient RAM and zeroed on drop.
#[derive(Clone, PartialEq, Eq)]
pub struct RevealedRecoverySecret {
    pub fingerprint: String,
    pub suite: String,
    pub recovery_json: String,
}

impl fmt::Debug for RevealedRecoverySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RevealedRecoverySecret")
            .field("fingerprint", &self.fingerprint)
            .field("suite", &self.suite)
            .field("recovery_json", &"[REDACTED]")
            .finish()
    }
}

impl Drop for RevealedRecoverySecret {
    fn drop(&mut self) {
        // SAFETY: zeroing UTF-8 string bytes with 0x00 keeps valid UTF-8 (all NULs) before clear.
        unsafe {
            for b in self.recovery_json.as_bytes_mut() {
                std::ptr::write_volatile(b, 0);
            }
        }
        self.recovery_json.clear();
    }
}

/// Reveals the user's recovery key bundle ONLY after `verifier.verify(reason)` returns `Ok(())`.
/// Fails closed if Passkey verification is denied, cancelled, or unavailable.
pub fn reveal_recovery_secret_with_passkey(
    identity: &EignaIdentity,
    verifier: &dyn PasskeyVerifier,
    reason: &str,
) -> Result<RevealedRecoverySecret, String> {
    verifier.verify(reason)?;
    let secret = identity
        .export_secret()
        .map_err(|e| format!("Could not export local recovery secret: {e}"))?;
    let recovery_json = serde_json::to_string_pretty(&secret)
        .map_err(|e| format!("Could not serialize local recovery secret: {e}"))?;
    Ok(RevealedRecoverySecret {
        fingerprint: identity.fingerprint().to_string(),
        suite: SUITE_ID_V1.to_string(),
        recovery_json,
    })
}

/// Loads the device PQ identity from `dir` and reveals the recovery secret ONLY after
/// mandatory OS Passkey verification succeeds (fail-closed before reading key bytes).
pub fn reveal_recovery_secret_from_dir(
    dir: &Path,
    verifier: &dyn PasskeyVerifier,
) -> Result<RevealedRecoverySecret, String> {
    verifier.verify(PASSKEY_REVEAL_REASON)?;
    let vault_id = PqVaultIdentity::load_or_create(dir)?;
    let secret = vault_id
        .inner_identity()
        .export_secret()
        .map_err(|e| format!("Could not export local recovery secret: {e}"))?;
    let recovery_json = serde_json::to_string_pretty(&secret)
        .map_err(|e| format!("Could not serialize local recovery secret: {e}"))?;
    Ok(RevealedRecoverySecret {
        fingerprint: vault_id.fingerprint().to_string(),
        suite: SUITE_ID_V1.to_string(),
        recovery_json,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockPasskeyVerifier {
        approve: bool,
    }

    impl PasskeyVerifier for MockPasskeyVerifier {
        fn verify(&self, reason: &str) -> Result<(), String> {
            assert!(!reason.trim().is_empty());
            if self.approve {
                Ok(())
            } else {
                Err("Passkey verification cancelled by user.".into())
            }
        }
    }

    #[test]
    fn seals_and_opens_text_and_binary_radiograph_with_zero_plaintext_leakage() {
        let owner = EignaIdentity::generate().unwrap();
        let attacker = EignaIdentity::generate().unwrap();

        // 1. Text record (chat text / transcript)
        let secret_note = b"Patient Jane Doe chest radiograph shows right apical pneumothorax.";
        let text_rec = seal_client_record(
            &owner,
            "org-hospital-1",
            "msg-42",
            ZkRecordKind::ChatText,
            "text/plain; charset=utf-8",
            secret_note,
        )
        .unwrap();

        let text_json = serde_json::to_string(&text_rec).unwrap();
        assert!(!text_json.contains("Jane Doe"));
        assert!(!text_json.contains("pneumothorax"));
        assert!(!text_json.contains("text/plain"));
        assert!(text_json.contains("eigna-envelope-v1"));
        assert!(text_json.contains("X25519+ML-KEM-1024"));
        assert!(text_json.contains("Ed25519+ML-DSA-87"));

        let (ct, opened) = open_client_record(&owner, "org-hospital-1", &text_rec).unwrap();
        assert_eq!(ct, "text/plain; charset=utf-8");
        assert_eq!(opened, secret_note);

        // 2. Binary image / radiograph payload (PNG magic + arbitrary binary bytes)
        let mut fake_png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        fake_png.extend_from_slice(b"RADIOGRAPH_PIXEL_MARKER_992104");
        fake_png.extend((0u8..=255).cycle().take(512));

        let img_rec = seal_client_record(
            &owner,
            "org-hospital-1",
            "rad-992104",
            ZkRecordKind::Radiograph,
            "image/png",
            &fake_png,
        )
        .unwrap();
        let img_json = serde_json::to_string(&img_rec).unwrap();
        assert!(!img_json.contains("RADIOGRAPH_PIXEL_MARKER_992104"));
        assert!(!img_json.contains("image/png"));
        assert!(!img_json.contains(&B64.encode(&fake_png)));

        let (img_ct, img_opened) = open_client_record(&owner, "org-hospital-1", &img_rec).unwrap();
        assert_eq!(img_ct, "image/png");
        assert_eq!(img_opened, fake_png);

        // 3. Different key (e.g. database admin / Eigna server) MUST fail closed.
        assert!(open_client_record(&attacker, "org-hospital-1", &img_rec).is_err());

        // 4. Cross-org replay MUST fail closed.
        assert!(open_client_record(&owner, "org-other", &img_rec).is_err());

        // 5. Tampered ciphertext or kind MUST fail closed.
        let mut tampered_ct = img_rec.clone();
        tampered_ct.envelope.ciphertext.push('A');
        assert!(open_client_record(&owner, "org-hospital-1", &tampered_ct).is_err());

        let mut tampered_kind = img_rec.clone();
        tampered_kind.kind = ZkRecordKind::Image;
        assert!(open_client_record(&owner, "org-hospital-1", &tampered_kind).is_err());
    }

    #[test]
    fn public_key_bundle_exports_only_public_keys_and_passkey_gate_fails_closed() {
        let owner = EignaIdentity::generate().unwrap();
        let bundle = export_public_key_bundle(&owner);
        assert_eq!(bundle.fingerprint, owner.fingerprint());
        assert_eq!(bundle.fingerprint.len(), 64);
        let bundle_json = serde_json::to_string(&bundle).unwrap();
        assert!(!bundle_json.contains("x25519_sk"));
        assert!(!bundle_json.contains("ed25519_seed"));
        assert!(!bundle_json.contains("mldsa87_seed"));
        assert!(!bundle_json.contains("mlkem1024_dk"));

        // Denied / cancelled passkey MUST fail closed and never return secret bytes.
        let denied = reveal_recovery_secret_with_passkey(
            &owner,
            &MockPasskeyVerifier { approve: false },
            PASSKEY_REVEAL_REASON,
        );
        assert!(denied.is_err());

        // Approved passkey succeeds and redacts its own Debug representation.
        let revealed = reveal_recovery_secret_with_passkey(
            &owner,
            &MockPasskeyVerifier { approve: true },
            PASSKEY_REVEAL_REASON,
        )
        .unwrap();
        assert_eq!(revealed.fingerprint, owner.fingerprint());
        assert!(revealed.recovery_json.contains("mlkem1024_dk"));
        let debug_repr = format!("{revealed:?}");
        assert!(debug_repr.contains("[REDACTED]"));
        assert!(!debug_repr.contains("mlkem1024_dk"));

        // Disk-backed passkey reveal also fails closed before reading or creating key files.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "eigna-zk-passkey-test-{}-{nanos}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        assert!(
            reveal_recovery_secret_from_dir(&dir, &MockPasskeyVerifier { approve: false }).is_err()
        );
        assert!(!crate::pq_vault::identity_file_path(&dir).exists());

        let disk_revealed =
            reveal_recovery_secret_from_dir(&dir, &MockPasskeyVerifier { approve: true }).unwrap();
        assert_eq!(disk_revealed.fingerprint.len(), 64);
        assert!(disk_revealed.recovery_json.contains("ed25519_seed"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
