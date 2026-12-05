//! Post-Quantum Cryptography and `eigna://` v1 local vault backed by `eigna-protocol`.
//!
//! Uses audited `aws-lc-rs` and `rustls` primitives through `eigna-protocol`:
//! - Protocol: `eigna://` (v1), canonical vault URI `eigna://vault/local`
//! - Hybrid KEM: `X25519 + ML-KEM-1024` (NIST FIPS 203 Level 5)
//! - Key derivation: `HKDF-SHA-384`
//! - Authenticated encryption: `AES-256-GCM`
//! - Composite hybrid signatures: `Ed25519 + ML-DSA-87` (NIST FIPS 204 Level 5)
//! - Post-quantum transport: TLS 1.3 preferring `X25519MLKEM768` (RFC 10024)
//!
//! Seamlessly opens legacy `eigna-pqc-env-v1` / `pq_identity.key` files from v0.3.x
//! and upgrades them on disk to `eigna-envelope-v1` without losing secrets.

use aws_lc_rs::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use aws_lc_rs::agreement::{self, PrivateKey as AgreementPrivateKey, UnparsedPublicKey, X25519};
use aws_lc_rs::error::Unspecified;
use aws_lc_rs::hkdf::{KeyType, Salt, HKDF_SHA384};
use aws_lc_rs::kem::{Ciphertext, DecapsulationKey, ML_KEM_1024};
use aws_lc_rs::signature::{UnparsedPublicKey as SigUnparsedPublicKey, ML_DSA_87};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use eigna_protocol::crypto::{
    EignaEnvelope, EignaIdentity, EignaIdentitySecret, EignaPublicIdentity,
};
use eigna_protocol::uri::EignaUri;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{SystemTime, UNIX_EPOCH};

pub const PQ_PROTOCOL_VERSION: &str = "eigna:// (v1)";
pub const PQ_VAULT_URI: &str = "eigna://vault/local";
pub const PQ_ENVELOPE_FORMAT: &str = eigna_protocol::ENVELOPE_SCHEMA_V1;
pub const PQ_KEM_ALG: &str = eigna_protocol::KEM_ALGORITHM_V1;
pub const PQ_KDF_ALG: &str = eigna_protocol::KDF_ALGORITHM_V1;
pub const PQ_AEAD_ALG: &str = eigna_protocol::AEAD_ALGORITHM_V1;
pub const PQ_SIG_ALG: &str = eigna_protocol::SIG_ALGORITHM_V1;
pub const PQ_VAULT_AAD: &[u8] = b"eigna-bots/vault.pqc.json/v2";
pub const PQ_BACKUP_AAD: &[u8] = b"eigna-bots/encrypted-backup/v2";
pub const EIGNA_SESSION_COOKIE_KEY: &str = "eigna_session_cookie";
pub const HQ_ENTITLEMENT_SCHEMA_V1: &str = "eigna-workspace-entitlement-v1";

// Legacy v0.3.x constants for automatic zero-data-loss migration.
const LEGACY_ENVELOPE_FORMAT: &str = "eigna-pqc-env-v1";
const LEGACY_IDENTITY_FORMAT: &str = "eigna-pqc-id-v1";
const LEGACY_SIG_ALG: &str = "ML-DSA-87";
const LEGACY_VAULT_AAD: &[u8] = b"eigna-bots/vault.pqc.json/v1";

static TLS_INSTALL_ONCE: Once = Once::new();

/// Installs the `eigna-protocol` post-quantum `rustls` provider (`X25519MLKEM768` preferred)
/// as the process-wide default. Safe to call multiple times.
pub fn install_pq_tls_provider() {
    TLS_INSTALL_ONCE.call_once(|| {
        let _ = eigna_protocol::install_pq_tls_provider();
    });
}

/// Returns the highest-priority TLS 1.3 key-exchange group configured in `rustls`.
pub fn preferred_tls_kx_group() -> Option<rustls::NamedGroup> {
    eigna_protocol::preferred_tls_kx_group()
}

/// Returns true when `X25519MLKEM768` (RFC 10024) is the top preferred TLS key exchange group.
pub fn pq_tls_is_preferred() -> bool {
    preferred_tls_kx_group() == Some(rustls::NamedGroup::X25519MLKEM768)
}

/// Human-readable PQ-TLS group label for Settings and security telemetry.
pub fn pq_tls_group_label() -> &'static str {
    if pq_tls_is_preferred() {
        "PQ-TLS (X25519MLKEM768)"
    } else {
        "Classical fallback"
    }
}

/// Canonical `eigna://vault/local` URI validated by `eigna-protocol`.
pub fn local_vault_uri() -> EignaUri {
    EignaUri::Vault {
        vault_id: "local".to_string(),
    }
}

/// Non-sensitive cryptographic posture summary for the Settings -> Security UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PqVaultStatus {
    pub protocol_version: &'static str,
    pub vault_uri: &'static str,
    pub vault_id: String,
    pub full_fingerprint: String,
    pub pq_tls_group: String,
    pub pq_tls_active: bool,
    pub kem_suite: &'static str,
    pub aead_suite: &'static str,
    pub sig_suite: &'static str,
    pub vault_encrypted: bool,
    pub migrated_from_plaintext: bool,
}

impl PqVaultStatus {
    pub fn default_pending() -> Self {
        Self {
            protocol_version: PQ_PROTOCOL_VERSION,
            vault_uri: PQ_VAULT_URI,
            vault_id: "pending".into(),
            full_fingerprint: "pending".into(),
            pq_tls_group: pq_tls_group_label().to_string(),
            pq_tls_active: pq_tls_is_preferred(),
            kem_suite: PQ_KEM_ALG,
            aead_suite: PQ_AEAD_ALG,
            sig_suite: PQ_SIG_ALG,
            vault_encrypted: false,
            migrated_from_plaintext: false,
        }
    }

    pub fn badge_label(&self) -> &'static str {
        if self.vault_encrypted && self.pq_tls_active {
            "eigna:// v1 · X25519+ML-KEM-1024 · Ed25519+ML-DSA-87 · PQ-TLS"
        } else if self.vault_encrypted {
            "eigna:// v1 · X25519+ML-KEM-1024 · Ed25519+ML-DSA-87"
        } else {
            "Post-Quantum Vault initializing"
        }
    }
}

/// Signed offline workspace admin approval entitlement receipt sealed inside `vault.pqc.json`.
///
/// Signed with composite hybrid `Ed25519 + ML-DSA-87` by the device's `eigna-protocol`
/// identity so approved users can continue working offline while unapproved or tampered
/// `state.json` files fail closed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HqEntitlementReceipt {
    pub schema: String,
    pub protocol_uri: String,
    pub user_id: String,
    pub email: String,
    pub org_id: String,
    pub org_slug: String,
    pub org_name: String,
    pub approved: bool,
    pub issued_at_epoch: u64,
    pub device_fingerprint: String,
    pub ed25519_sig_b64: String,
    pub mldsa87_sig_b64: String,
}

#[allow(clippy::too_many_arguments)]
fn entitlement_signing_digest(
    schema: &str,
    protocol_uri: &str,
    user_id: &str,
    email: &str,
    org_id: &str,
    org_slug: &str,
    org_name: &str,
    approved: bool,
    issued_at_epoch: u64,
    device_fingerprint: &str,
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"eigna-v1/hq-entitlement-receipt\0");
    let approved_flag: &[u8] = if approved { b"1" } else { b"0" };
    let epoch_bytes = issued_at_epoch.to_be_bytes();
    let fields: [&[u8]; 10] = [
        schema.as_bytes(),
        protocol_uri.as_bytes(),
        user_id.as_bytes(),
        email.as_bytes(),
        org_id.as_bytes(),
        org_slug.as_bytes(),
        org_name.as_bytes(),
        approved_flag,
        &epoch_bytes,
        device_fingerprint.as_bytes(),
    ];
    for field in fields {
        hasher.update((field.len() as u32).to_be_bytes());
        hasher.update(field);
    }
    hasher.finalize().into()
}

/// Type alias re-exporting `eigna-protocol`'s authenticated post-quantum envelope (`eigna-envelope-v1`).
pub type PqEnvelope = EignaEnvelope;

/// Local device post-quantum identity backed by `eigna_protocol::EignaIdentity`
/// (`X25519 + ML-KEM-1024` + composite `Ed25519 + ML-DSA-87`).
pub struct PqVaultIdentity {
    pub vault_id: String,
    inner: EignaIdentity,
}

impl fmt::Debug for PqVaultIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PqVaultIdentity")
            .field("vault_id", &self.vault_id)
            .field("protocol", &PQ_PROTOCOL_VERSION)
            .field("kem", &PQ_KEM_ALG)
            .field("sig", &PQ_SIG_ALG)
            .finish_non_exhaustive()
    }
}

pub fn identity_file_path(dir: &Path) -> PathBuf {
    dir.join("eigna_identity.key")
}

pub fn legacy_identity_file_path(dir: &Path) -> PathBuf {
    dir.join("pq_identity.key")
}

pub fn vault_file_path(dir: &Path) -> PathBuf {
    dir.join("vault.pqc.json")
}

/// Writes sensitive bytes atomically with strict `0600` permissions on Unix.
pub fn write_private_file_0600(dir: &Path, path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::create_dir_all(dir)
        .map_err(|err| format!("Failed to create config directory {}: {err}", dir.display()))?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("private");
    let tmp = dir.join(format!(".{file_name}.tmp.{}", std::process::id()));

    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|err| format!("Failed to create private file: {err}"))?;
        file.write_all(bytes)
            .map_err(|err| format!("Failed to write private file: {err}"))?;
        file.sync_all()
            .map_err(|err| format!("Failed to sync private file: {err}"))?;
        drop(file);
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }

    #[cfg(not(unix))]
    {
        fs::write(&tmp, bytes).map_err(|err| format!("Failed to write private file: {err}"))?;
    }

    fs::rename(&tmp, path).map_err(|err| format!("Failed to update private file: {err}"))
}

impl PqVaultIdentity {
    /// Generates a fresh `eigna-v1` hybrid identity (`X25519 + ML-KEM-1024` + `Ed25519 + ML-DSA-87`).
    pub fn generate() -> Result<(Self, Vec<u8>), String> {
        let inner = EignaIdentity::generate()
            .map_err(|e| format!("Failed generating eigna-v1 key: {e}"))?;
        let secret = inner
            .export_secret()
            .map_err(|e| format!("Failed exporting eigna-v1 secret: {e}"))?;
        let serialized = serde_json::to_vec_pretty(&secret)
            .map_err(|err| format!("Failed serializing eigna-v1 identity: {err}"))?;
        let vault_id = inner.fingerprint().chars().take(16).collect();
        Ok((Self { vault_id, inner }, serialized))
    }

    /// Loads `<dir>/eigna_identity.key`, creating and persisting one with `0600` permissions if absent.
    pub fn load_or_create(dir: &Path) -> Result<Self, String> {
        let path = identity_file_path(dir);
        if path.exists() {
            let raw = fs::read(&path)
                .map_err(|err| format!("Failed reading eigna-v1 identity file: {err}"))?;
            return Self::from_persisted_bytes(&raw);
        }
        let (identity, serialized) = Self::generate()?;
        write_private_file_0600(dir, &path, &serialized)?;
        Ok(identity)
    }

    fn from_persisted_bytes(raw: &[u8]) -> Result<Self, String> {
        let secret: EignaIdentitySecret = serde_json::from_slice(raw)
            .map_err(|err| format!("Invalid eigna-v1 identity format: {err}"))?;
        let inner = EignaIdentity::from_secret(&secret)
            .map_err(|err| format!("Failed restoring eigna-v1 identity: {err}"))?;
        let vault_id = inner.fingerprint().chars().take(16).collect();
        Ok(Self { vault_id, inner })
    }

    pub fn fingerprint(&self) -> &str {
        self.inner.fingerprint()
    }

    pub fn public_identity(&self) -> EignaPublicIdentity {
        self.inner.public_identity()
    }

    /// Borrows the underlying local post-quantum `EignaIdentity` for client-held data encryption.
    pub fn inner_identity(&self) -> &EignaIdentity {
        &self.inner
    }

    /// Seals plaintext into a composite-signed `eigna-envelope-v1` bound to `eigna://vault/local` and `aad`.
    pub fn seal_envelope(&self, plaintext: &[u8], aad: &[u8]) -> Result<PqEnvelope, String> {
        let uri = local_vault_uri();
        let pub_id = self.inner.public_identity();
        eigna_protocol::seal_envelope(&self.inner, &pub_id, &uri, aad, plaintext)
            .map_err(|err| format!("Failed sealing eigna-v1 envelope: {err}"))
    }

    /// Opens an `eigna-envelope-v1` bound to `eigna://vault/local` and verifies `expected_aad`
    /// plus BOTH `Ed25519` and `ML-DSA-87` signatures BEFORE decapsulating or decrypting.
    pub fn open_envelope(&self, env: &PqEnvelope, expected_aad: &[u8]) -> Result<Vec<u8>, String> {
        if env.uri != PQ_VAULT_URI {
            return Err(format!("Vault envelope URI mismatch: {}", env.uri));
        }
        let decoded_aad = B64
            .decode(&env.aad)
            .map_err(|_| "Invalid envelope AAD encoding".to_string())?;
        if decoded_aad.as_slice() != expected_aad {
            return Err("eigna-v1 envelope AAD mismatch".to_string());
        }
        let pub_id = self.inner.public_identity();
        eigna_protocol::open_envelope(&self.inner, &pub_id, env)
            .map_err(|err| format!("Failed opening eigna-v1 envelope: {err}"))
    }

    /// Issues a composite hybrid (`Ed25519 + ML-DSA-87`) signed workspace admin approval entitlement
    /// receipt for an approved account so approved users can continue working offline.
    pub fn issue_entitlement_receipt(
        &self,
        user_id: &str,
        email: &str,
        org_id: &str,
        org_slug: &str,
        org_name: &str,
        approved: bool,
    ) -> Result<HqEntitlementReceipt, String> {
        if !approved {
            return Err(
                "Cannot issue an offline entitlement receipt for an unapproved account.".into(),
            );
        }
        if user_id.trim().is_empty() || email.trim().is_empty() || org_id.trim().is_empty() {
            return Err("Entitlement receipt requires user_id, email, and org_id.".into());
        }
        let issued_at_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let fp = self.fingerprint().to_string();
        let digest = entitlement_signing_digest(
            HQ_ENTITLEMENT_SCHEMA_V1,
            PQ_VAULT_URI,
            user_id,
            email,
            org_id,
            org_slug,
            org_name,
            true,
            issued_at_epoch,
            &fp,
        );
        let sig = self
            .inner
            .sign_hybrid(&digest)
            .map_err(|e| format!("Failed signing HQ entitlement receipt: {e}"))?;
        Ok(HqEntitlementReceipt {
            schema: HQ_ENTITLEMENT_SCHEMA_V1.to_string(),
            protocol_uri: PQ_VAULT_URI.to_string(),
            user_id: user_id.to_string(),
            email: email.to_string(),
            org_id: org_id.to_string(),
            org_slug: org_slug.to_string(),
            org_name: org_name.to_string(),
            approved: true,
            issued_at_epoch,
            device_fingerprint: fp,
            ed25519_sig_b64: B64.encode(&sig.ed25519),
            mldsa87_sig_b64: B64.encode(&sig.mldsa87),
        })
    }

    /// Verifies BOTH `Ed25519` and `ML-DSA-87` composite signatures on an offline workspace admin approval entitlement
    /// receipt and enforces exact identity, approval, URI, and account bindings.
    pub fn verify_entitlement_receipt(
        &self,
        receipt: &HqEntitlementReceipt,
        expected_user_id: &str,
        expected_email: &str,
        expected_org_id: &str,
    ) -> Result<(), String> {
        if receipt.schema != HQ_ENTITLEMENT_SCHEMA_V1 {
            return Err("Unsupported HQ entitlement receipt schema.".into());
        }
        if receipt.protocol_uri != PQ_VAULT_URI {
            return Err("HQ entitlement receipt URI mismatch.".into());
        }
        if !receipt.approved {
            return Err("HQ entitlement receipt is not approved.".into());
        }
        if receipt.device_fingerprint != self.fingerprint() {
            return Err("HQ entitlement receipt belongs to another device identity.".into());
        }
        if receipt.user_id != expected_user_id
            || !receipt.email.eq_ignore_ascii_case(expected_email)
            || receipt.org_id != expected_org_id
        {
            return Err("HQ entitlement receipt does not match signed-in account.".into());
        }
        let ed_sig = B64
            .decode(&receipt.ed25519_sig_b64)
            .map_err(|_| "Invalid Ed25519 signature encoding in receipt.".to_string())?;
        let pq_sig = B64
            .decode(&receipt.mldsa87_sig_b64)
            .map_err(|_| "Invalid ML-DSA-87 signature encoding in receipt.".to_string())?;
        let digest = entitlement_signing_digest(
            &receipt.schema,
            &receipt.protocol_uri,
            &receipt.user_id,
            &receipt.email,
            &receipt.org_id,
            &receipt.org_slug,
            &receipt.org_name,
            receipt.approved,
            receipt.issued_at_epoch,
            &receipt.device_fingerprint,
        );
        self.public_identity()
            .verify_hybrid(&digest, &ed_sig, &pq_sig)
            .map_err(|e| format!("HQ entitlement receipt signature verification failed: {e}"))
    }

    pub fn status(&self, vault_encrypted: bool, migrated_from_plaintext: bool) -> PqVaultStatus {
        PqVaultStatus {
            protocol_version: PQ_PROTOCOL_VERSION,
            vault_uri: PQ_VAULT_URI,
            vault_id: self.vault_id.clone(),
            full_fingerprint: self.fingerprint().to_string(),
            pq_tls_group: pq_tls_group_label().to_string(),
            pq_tls_active: pq_tls_is_preferred(),
            kem_suite: PQ_KEM_ALG,
            aead_suite: PQ_AEAD_ALG,
            sig_suite: PQ_SIG_ALG,
            vault_encrypted,
            migrated_from_plaintext,
        }
    }
}

// ---------------------------------------------------------------------------
// Backward-compatible reader for legacy v0.3.x `eigna-pqc-env-v1` vaults
// ---------------------------------------------------------------------------

struct LegacyByteLen(usize);

impl KeyType for LegacyByteLen {
    fn len(&self) -> usize {
        self.0
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyPersistedIdentity {
    format: String,
    vault_id: String,
    x25519_sk_b64: String,
    x25519_pk_b64: String,
    mlkem1024_sk_b64: String,
    mlkem1024_pk_b64: String,
    mldsa87_pk_b64: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyEnvelopeV1 {
    format: String,
    kem: String,
    kdf: String,
    aead: String,
    sig_alg: String,
    vault_id: String,
    aad_b64: String,
    ephemeral_x25519_pk_b64: String,
    mlkem1024_ct_b64: String,
    salt_b64: String,
    nonce_b64: String,
    ciphertext_b64: String,
    signature_b64: String,
}

/// Attempts to decrypt a legacy v0.3.x `eigna-pqc-env-v1` vault using `<dir>/pq_identity.key`
/// so existing users upgrade seamlessly to `eigna-envelope-v1` without losing secrets.
pub fn open_legacy_v1_vault(dir: &Path, raw_vault_json: &str) -> Result<Vec<u8>, String> {
    let env: LegacyEnvelopeV1 = serde_json::from_str(raw_vault_json)
        .map_err(|e| format!("Not a legacy v1 envelope: {e}"))?;
    if env.format != LEGACY_ENVELOPE_FORMAT
        || env.kem != PQ_KEM_ALG
        || env.kdf != PQ_KDF_ALG
        || env.aead != PQ_AEAD_ALG
        || env.sig_alg != LEGACY_SIG_ALG
    {
        return Err("Legacy envelope suite mismatch.".into());
    }
    let id_path = legacy_identity_file_path(dir);
    let raw_id = fs::read(&id_path).map_err(|e| format!("Missing legacy pq_identity.key: {e}"))?;
    let id: LegacyPersistedIdentity = serde_json::from_slice(&raw_id)
        .map_err(|e| format!("Invalid legacy pq_identity.key: {e}"))?;
    if id.format != LEGACY_IDENTITY_FORMAT || id.vault_id != env.vault_id {
        return Err("Legacy vault identity mismatch.".into());
    }

    let aad = B64.decode(&env.aad_b64).map_err(|_| "Bad legacy AAD")?;
    if aad.as_slice() != LEGACY_VAULT_AAD {
        return Err("Legacy vault AAD mismatch.".into());
    }
    let ephem_pk = B64
        .decode(&env.ephemeral_x25519_pk_b64)
        .map_err(|_| "Bad legacy x25519")?;
    let mlkem_ct = B64
        .decode(&env.mlkem1024_ct_b64)
        .map_err(|_| "Bad legacy mlkem_ct")?;
    let salt = B64.decode(&env.salt_b64).map_err(|_| "Bad legacy salt")?;
    let nonce_vec = B64.decode(&env.nonce_b64).map_err(|_| "Bad legacy nonce")?;
    let mut ciphertext = B64
        .decode(&env.ciphertext_b64)
        .map_err(|_| "Bad legacy ciphertext")?;
    let signature = B64
        .decode(&env.signature_b64)
        .map_err(|_| "Bad legacy signature")?;

    let mldsa_pk = B64
        .decode(&id.mldsa87_pk_b64)
        .map_err(|_| "Bad legacy mldsa_pk")?;
    let fields: [&[u8]; 12] = [
        env.format.as_bytes(),
        env.kem.as_bytes(),
        env.kdf.as_bytes(),
        env.aead.as_bytes(),
        env.sig_alg.as_bytes(),
        env.vault_id.as_bytes(),
        &aad,
        &ephem_pk,
        &mlkem_ct,
        &salt,
        &nonce_vec,
        &ciphertext,
    ];
    let mut transcript = Vec::new();
    for field in fields {
        transcript.extend_from_slice(&(field.len() as u32).to_be_bytes());
        transcript.extend_from_slice(field);
    }
    SigUnparsedPublicKey::new(&ML_DSA_87, &mldsa_pk)
        .verify(&transcript, &signature)
        .map_err(|_| "Legacy ML-DSA-87 verification failed".to_string())?;

    let mlkem_sk_bytes = B64
        .decode(&id.mlkem1024_sk_b64)
        .map_err(|_| "Bad legacy mlkem_sk")?;
    let mlkem_pk = B64
        .decode(&id.mlkem1024_pk_b64)
        .map_err(|_| "Bad legacy mlkem_pk")?;
    let x25519_sk_bytes = B64
        .decode(&id.x25519_sk_b64)
        .map_err(|_| "Bad legacy x25519_sk")?;
    let x25519_pk = B64
        .decode(&id.x25519_pk_b64)
        .map_err(|_| "Bad legacy x25519_pk")?;

    let mlkem_sk = DecapsulationKey::new(&ML_KEM_1024, &mlkem_sk_bytes)
        .map_err(|_| "Failed parsing legacy ML-KEM-1024 key")?;
    let x25519_sk = AgreementPrivateKey::from_private_key(&X25519, &x25519_sk_bytes)
        .map_err(|_| "Failed parsing legacy X25519 key")?;

    let ss_pq = mlkem_sk
        .decapsulate(Ciphertext::from(mlkem_ct.as_slice()))
        .map_err(|_| "Legacy ML-KEM decapsulation failed")?;
    let ss_x25519 = agreement::agree(
        &x25519_sk,
        UnparsedPublicKey::new(&X25519, &ephem_pk),
        Unspecified,
        |ss| Ok(ss.to_vec()),
    )
    .map_err(|_| "Legacy X25519 agreement failed")?;

    let mut ikm = Vec::with_capacity(ss_pq.as_ref().len() + ss_x25519.len());
    ikm.extend_from_slice(ss_pq.as_ref());
    ikm.extend_from_slice(&ss_x25519);

    let mut info = Vec::new();
    info.extend_from_slice(b"eigna-pqc-env-v1-dek");
    info.extend_from_slice(&mlkem_ct);
    info.extend_from_slice(&ephem_pk);
    info.extend_from_slice(&mlkem_pk);
    info.extend_from_slice(&x25519_pk);
    info.extend_from_slice(id.vault_id.as_bytes());

    let prk = Salt::new(HKDF_SHA384, &salt).extract(&ikm);
    let info_slices = [info.as_slice()];
    let okm = prk
        .expand(&info_slices, LegacyByteLen(32))
        .map_err(|_| "Legacy HKDF expand failed")?;
    let mut dek = [0u8; 32];
    okm.fill(&mut dek).map_err(|_| "Legacy HKDF fill failed")?;

    let nonce_arr: [u8; 12] = nonce_vec
        .try_into()
        .map_err(|_| "Invalid legacy AES-GCM nonce")?;
    let unbound = UnboundKey::new(&AES_256_GCM, &dek).map_err(|_| "Legacy AES key init failed")?;
    let key = LessSafeKey::new(unbound);
    let plaintext = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce_arr),
            Aad::from(LEGACY_VAULT_AAD),
            &mut ciphertext,
        )
        .map_err(|_| "Legacy AES-GCM decryption failed")?;
    Ok(plaintext.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "eigna-bots-pqc-v2-test-{}-{}-{}",
            label,
            std::process::id(),
            nanos
        ));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn pq_tls_prefers_x25519_mlkem768_via_eigna_protocol() {
        install_pq_tls_provider();
        assert_eq!(
            preferred_tls_kx_group(),
            Some(rustls::NamedGroup::X25519MLKEM768)
        );
        assert!(pq_tls_is_preferred());
        assert_eq!(pq_tls_group_label(), "PQ-TLS (X25519MLKEM768)");
    }

    #[test]
    fn eigna_protocol_envelope_seals_opens_and_enforces_composite_signatures() {
        let dir = unique_temp_dir("seal-open");
        let id = PqVaultIdentity::load_or_create(&dir).unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let meta = fs::metadata(identity_file_path(&dir)).unwrap();
            assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        }

        let reloaded = PqVaultIdentity::load_or_create(&dir).unwrap();
        assert_eq!(id.vault_id, reloaded.vault_id);
        assert_eq!(id.fingerprint(), reloaded.fingerprint());

        let dbg = format!("{id:?}");
        assert!(dbg.contains(&id.vault_id));
        assert!(!dbg.contains("sk"));

        let secret_payload = br#"{"eignaApiKey":"eigna_sk_test_quantum_safe"}"#;
        let envelope = id.seal_envelope(secret_payload, PQ_VAULT_AAD).unwrap();
        assert_eq!(envelope.schema, "eigna-envelope-v1");
        assert_eq!(envelope.uri, "eigna://vault/local");
        assert_eq!(envelope.kem, "X25519+ML-KEM-1024");
        assert_eq!(envelope.sig, "Ed25519+ML-DSA-87");

        // Exact FIPS 203 ML-KEM-1024 ciphertext (1568 B), Ed25519 (64 B), and FIPS 204 ML-DSA-87 (4627 B).
        assert_eq!(B64.decode(&envelope.mlkem_ct).unwrap().len(), 1568);
        assert_eq!(B64.decode(&envelope.ed25519_sig).unwrap().len(), 64);
        assert_eq!(B64.decode(&envelope.mldsa_sig).unwrap().len(), 4627);

        let opened = reloaded.open_envelope(&envelope, PQ_VAULT_AAD).unwrap();
        assert_eq!(opened, secret_payload);

        // Tampered ciphertext rejected BEFORE decapsulation.
        let mut tampered_ct = envelope.clone();
        let mut raw = B64.decode(&tampered_ct.ciphertext).unwrap();
        raw[0] ^= 0xFF;
        tampered_ct.ciphertext = B64.encode(&raw);
        assert!(reloaded.open_envelope(&tampered_ct, PQ_VAULT_AAD).is_err());

        // Tampered Ed25519 signature rejected.
        let mut tampered_ed = envelope.clone();
        let mut ed_raw = B64.decode(&tampered_ed.ed25519_sig).unwrap();
        ed_raw[0] ^= 0x01;
        tampered_ed.ed25519_sig = B64.encode(&ed_raw);
        assert!(reloaded.open_envelope(&tampered_ed, PQ_VAULT_AAD).is_err());

        // Tampered ML-DSA-87 signature rejected.
        let mut tampered_pq = envelope.clone();
        let mut pq_raw = B64.decode(&tampered_pq.mldsa_sig).unwrap();
        pq_raw[10] ^= 0x01;
        tampered_pq.mldsa_sig = B64.encode(&pq_raw);
        assert!(reloaded.open_envelope(&tampered_pq, PQ_VAULT_AAD).is_err());

        // Wrong AAD rejected.
        assert!(reloaded.open_envelope(&envelope, b"wrong/aad").is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hq_entitlement_receipt_signs_verifies_and_rejects_forgery_or_mismatch() {
        let dir = unique_temp_dir("entitlement");
        let id = PqVaultIdentity::load_or_create(&dir).unwrap();

        // Unapproved account cannot be issued a receipt.
        assert!(id
            .issue_entitlement_receipt("usr-1", "user@eigna.ai", "org-1", "eigna", "Eigna", false)
            .is_err());

        let receipt = id
            .issue_entitlement_receipt(
                "usr-1",
                "founder@eigna.ai",
                "org-eigna",
                "eigna-labs",
                "Eigna Labs",
                true,
            )
            .unwrap();
        assert!(id
            .verify_entitlement_receipt(&receipt, "usr-1", "founder@eigna.ai", "org-eigna")
            .is_ok());

        // Account mismatch fails closed.
        assert!(id
            .verify_entitlement_receipt(&receipt, "usr-other", "founder@eigna.ai", "org-eigna")
            .is_err());

        // Tampered email fails composite signature verification.
        let mut tampered = receipt.clone();
        tampered.email = "attacker@evil.example".into();
        assert!(id
            .verify_entitlement_receipt(&tampered, "usr-1", "attacker@evil.example", "org-eigna")
            .is_err());

        // Different device identity rejects receipt.
        let dir2 = unique_temp_dir("entitlement-other-device");
        let other = PqVaultIdentity::load_or_create(&dir2).unwrap();
        assert!(other
            .verify_entitlement_receipt(&receipt, "usr-1", "founder@eigna.ai", "org-eigna")
            .is_err());

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir2);
    }
}
