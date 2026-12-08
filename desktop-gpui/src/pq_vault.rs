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
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PQ_PROTOCOL_VERSION: &str = "eigna:// (v1)";
pub const PQ_VAULT_URI: &str = "eigna://vault/local";
pub const PQ_ENVELOPE_FORMAT: &str = eigna_protocol::ENVELOPE_SCHEMA_V1;
pub const PQ_KEM_ALG: &str = eigna_protocol::KEM_ALGORITHM_V1;
pub const PQ_KDF_ALG: &str = eigna_protocol::KDF_ALGORITHM_V1;
pub const PQ_AEAD_ALG: &str = eigna_protocol::AEAD_ALGORITHM_V1;
pub const PQ_SIG_ALG: &str = eigna_protocol::SIG_ALGORITHM_V1;
pub const PQ_VAULT_AAD: &[u8] = b"eigna-bots/vault.pqc.json/v2";
pub const PQ_LOCAL_STATE_AAD: &[u8] = b"eigna-bots/local-state/v1";
pub const PQ_BACKUP_AAD: &[u8] = b"eigna-bots/encrypted-backup/v2";
pub const KEYCHAIN_SERVICE: &str = "ai.eigna.bots.vault";
pub const KEYCHAIN_ACCOUNT: &str = "pq-identity-v2";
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
    pub vault_key_in_keychain: bool,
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
            vault_key_in_keychain: false,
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

/// Alias for [`PqVaultIdentity`] providing `seal_json` / `open_json` ergonomics.
pub type PqVault = PqVaultIdentity;

/// Minimal OS keychain storage interface for the local PQ vault identity key.
pub trait VaultKeyStore {
    fn read(&self) -> Result<Option<Vec<u8>>, String>;
    fn write(&self, secret: &[u8]) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

/// In-memory [`VaultKeyStore`] for deterministic unit tests (zero real OS keychain calls).
#[derive(Debug, Default)]
pub struct MemoryKeyStore {
    slot: Mutex<Option<Vec<u8>>>,
    fail_all: bool,
}

impl MemoryKeyStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_bytes(secret: Vec<u8>) -> Self {
        Self {
            slot: Mutex::new(Some(secret)),
            fail_all: false,
        }
    }

    pub fn failing() -> Self {
        Self {
            slot: Mutex::new(None),
            fail_all: true,
        }
    }

    pub fn snapshot(&self) -> Option<Vec<u8>> {
        self.slot.lock().ok().and_then(|g| g.clone())
    }
}

impl VaultKeyStore for MemoryKeyStore {
    fn read(&self) -> Result<Option<Vec<u8>>, String> {
        if self.fail_all {
            return Err("Mock keychain unavailable.".into());
        }
        Ok(self.slot.lock().map_err(|_| "Lock poisoned")?.clone())
    }

    fn write(&self, secret: &[u8]) -> Result<(), String> {
        if self.fail_all {
            return Err("Mock keychain unavailable.".into());
        }
        *self.slot.lock().map_err(|_| "Lock poisoned")? = Some(secret.to_vec());
        Ok(())
    }

    fn delete(&self) -> Result<(), String> {
        if self.fail_all {
            return Err("Mock keychain unavailable.".into());
        }
        *self.slot.lock().map_err(|_| "Lock poisoned")? = None;
        Ok(())
    }
}

/// Cross-platform OS keychain store backed purely by OS-native tools via `std::process::Command`.
///
/// - macOS: `/usr/bin/security` generic password (`ai.eigna.bots.vault` / `pq-identity-v2`).
/// - Linux: `secret-tool` when a Secret Service keyring daemon is active.
/// - Windows: PowerShell DPAPI (`ProtectedData` with `CurrentUser` scope) bound to the Windows login.
#[derive(Debug, Clone)]
pub struct OsKeychainStore {
    pub service: String,
    pub account: String,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    dpapi_dir: PathBuf,
}

impl OsKeychainStore {
    pub fn new(dir: &Path) -> Self {
        Self {
            service: KEYCHAIN_SERVICE.to_string(),
            account: KEYCHAIN_ACCOUNT.to_string(),
            dpapi_dir: dir.to_path_buf(),
        }
    }
}

/// Decodes base64 secret output from OS keychain tools, transparently unwrapping macOS
/// `/usr/bin/security` hex-encoded strings if encountered.
pub(crate) fn decode_keychain_secret_output(raw: &str) -> Result<Vec<u8>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Keychain returned empty secret.".into());
    }
    if let Some(unhexed) = try_decode_hex_ascii(trimmed) {
        if let Ok(decoded) = B64.decode(unhexed.trim()) {
            return Ok(decoded);
        }
    }
    B64.decode(trimmed)
        .map_err(|e| format!("Invalid base64 key payload from OS keychain: {e}"))
}

fn try_decode_hex_ascii(s: &str) -> Option<String> {
    if s.len() < 8 || !s.len().is_multiple_of(2) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = Vec::with_capacity(s.len() / 2);
    for chunk in s.as_bytes().as_chunks::<2>().0 {
        let pair = std::str::from_utf8(chunk).ok()?;
        let val = u8::from_str_radix(pair, 16).ok()?;
        bytes.push(val);
    }
    let text = String::from_utf8(bytes).ok()?;
    if text
        .trim()
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
    {
        Some(text)
    } else {
        None
    }
}

impl VaultKeyStore for OsKeychainStore {
    fn read(&self) -> Result<Option<Vec<u8>>, String> {
        #[cfg(target_os = "macos")]
        {
            let output = std::process::Command::new("/usr/bin/security")
                .args([
                    "find-generic-password",
                    "-s",
                    &self.service,
                    "-a",
                    &self.account,
                    "-w",
                ])
                .output()
                .map_err(|e| format!("Failed invoking macOS Keychain: {e}"))?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr).to_lowercase();
                if output.status.code() == Some(44)
                    || stderr.contains("could not be found")
                    || stderr.contains("secitemnotfound")
                {
                    return Ok(None);
                }
                return Err(format!("macOS Keychain lookup failed: {}", stderr.trim()));
            }
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.trim().is_empty() {
                return Ok(None);
            }
            Ok(Some(decode_keychain_secret_output(&stdout)?))
        }

        #[cfg(target_os = "linux")]
        {
            let output = std::process::Command::new("secret-tool")
                .args(["lookup", "service", &self.service, "account", &self.account])
                .output()
                .map_err(|e| format!("Linux secret-tool unavailable: {e}"))?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                if output.status.code() == Some(1) && stderr.trim().is_empty() {
                    return Ok(None);
                }
                return Err(format!("Linux keyring lookup failed: {}", stderr.trim()));
            }
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.trim().is_empty() {
                return Ok(None);
            }
            Ok(Some(decode_keychain_secret_output(&stdout)?))
        }

        #[cfg(target_os = "windows")]
        {
            let dpapi_path = self.dpapi_dir.join("eigna_identity.dpapi");
            if !dpapi_path.exists() {
                return Ok(None);
            }
            let protected_b64 = fs::read_to_string(&dpapi_path)
                .map_err(|e| format!("Failed reading DPAPI vault blob: {e}"))?;
            let mut cmd = std::process::Command::new("powershell");
            crate::permissions::configure_background_command(&mut cmd);
            let mut child = cmd
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "Add-Type -AssemblyName System.Security; \
                     $b64 = [Console]::In.ReadToEnd().Trim(); \
                     $enc = [Convert]::FromBase64String($b64); \
                     $raw = [System.Security.Cryptography.ProtectedData]::Unprotect($enc, $null, [System.Security.Cryptography.DataProtectionScope]::CurrentUser); \
                     [Console]::Out.Write([Convert]::ToBase64String($raw))",
                ])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .map_err(|e| format!("Failed launching PowerShell DPAPI: {e}"))?;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(protected_b64.trim().as_bytes())
                    .map_err(|e| format!("Failed writing DPAPI input: {e}"))?;
            }
            let output = child
                .wait_with_output()
                .map_err(|e| format!("PowerShell DPAPI failed: {e}"))?;
            if !output.status.success() {
                return Err(format!(
                    "Windows DPAPI unprotect failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            let stdout = String::from_utf8_lossy(&output.stdout);
            Ok(Some(decode_keychain_secret_output(&stdout)?))
        }

        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        {
            Err("OS keychain is not supported on this platform.".into())
        }
    }

    fn write(&self, secret: &[u8]) -> Result<(), String> {
        let encoded = B64.encode(secret);

        #[cfg(target_os = "macos")]
        {
            let output = std::process::Command::new("/usr/bin/security")
                .args([
                    "add-generic-password",
                    "-U",
                    "-s",
                    &self.service,
                    "-a",
                    &self.account,
                    "-w",
                    &encoded,
                ])
                .output()
                .map_err(|e| format!("Failed invoking macOS Keychain: {e}"))?;
            if !output.status.success() {
                return Err(format!(
                    "macOS Keychain write failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            Ok(())
        }

        #[cfg(target_os = "linux")]
        {
            let mut child = std::process::Command::new("secret-tool")
                .args([
                    "store",
                    "--label=Eigna Bots Vault Identity",
                    "service",
                    &self.service,
                    "account",
                    &self.account,
                ])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .map_err(|e| format!("Linux secret-tool unavailable: {e}"))?;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(encoded.as_bytes())
                    .map_err(|e| format!("Failed writing secret to secret-tool: {e}"))?;
            }
            let output = child
                .wait_with_output()
                .map_err(|e| format!("Linux secret-tool failed: {e}"))?;
            if !output.status.success() {
                return Err(format!(
                    "Linux keyring write failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            Ok(())
        }

        #[cfg(target_os = "windows")]
        {
            let mut cmd = std::process::Command::new("powershell");
            crate::permissions::configure_background_command(&mut cmd);
            let mut child = cmd
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "Add-Type -AssemblyName System.Security; \
                     $b64 = [Console]::In.ReadToEnd().Trim(); \
                     $raw = [Convert]::FromBase64String($b64); \
                     $enc = [System.Security.Cryptography.ProtectedData]::Protect($raw, $null, [System.Security.Cryptography.DataProtectionScope]::CurrentUser); \
                     [Console]::Out.Write([Convert]::ToBase64String($enc))",
                ])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .map_err(|e| format!("Failed launching PowerShell DPAPI: {e}"))?;
            if let Some(mut stdin) = child.stdin.take() {
                stdin
                    .write_all(encoded.as_bytes())
                    .map_err(|e| format!("Failed writing DPAPI plaintext: {e}"))?;
            }
            let output = child
                .wait_with_output()
                .map_err(|e| format!("PowerShell DPAPI failed: {e}"))?;
            if !output.status.success() {
                return Err(format!(
                    "Windows DPAPI protect failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            let dpapi_path = self.dpapi_dir.join("eigna_identity.dpapi");
            write_private_file_0600(&self.dpapi_dir, &dpapi_path, &output.stdout)
        }

        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        {
            let _ = encoded;
            Err("OS keychain is not supported on this platform.".into())
        }
    }

    fn delete(&self) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            let output = std::process::Command::new("/usr/bin/security")
                .args([
                    "delete-generic-password",
                    "-s",
                    &self.service,
                    "-a",
                    &self.account,
                ])
                .output()
                .map_err(|e| format!("Failed invoking macOS Keychain: {e}"))?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr).to_lowercase();
                if output.status.code() == Some(44)
                    || stderr.contains("could not be found")
                    || stderr.contains("secitemnotfound")
                {
                    return Ok(());
                }
                return Err(format!("macOS Keychain delete failed: {}", stderr.trim()));
            }
            Ok(())
        }

        #[cfg(target_os = "linux")]
        {
            let output = std::process::Command::new("secret-tool")
                .args(["clear", "service", &self.service, "account", &self.account])
                .output()
                .map_err(|e| format!("Linux secret-tool unavailable: {e}"))?;
            if !output.status.success() {
                return Err(format!(
                    "Linux keyring delete failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            Ok(())
        }

        #[cfg(target_os = "windows")]
        {
            let dpapi_path = self.dpapi_dir.join("eigna_identity.dpapi");
            secure_zero_and_remove_file(&dpapi_path);
            Ok(())
        }

        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        {
            Ok(())
        }
    }
}

/// Overwrites an on-disk sensitive file with zero bytes, fsyncs, and removes it.
pub fn secure_zero_and_remove_file(path: &Path) {
    if !path.exists() {
        return;
    }
    if let Ok(meta) = fs::metadata(path) {
        let len = meta.len().min(4 * 1024 * 1024) as usize;
        if len > 0 {
            if let Ok(mut file) = fs::OpenOptions::new().write(true).open(path) {
                let zeros = vec![0u8; len];
                let _ = file.write_all(&zeros);
                let _ = file.sync_all();
            }
        }
    }
    let _ = fs::remove_file(path);
}

#[cfg(test)]
struct TestDirKeyStore {
    dir: PathBuf,
}

#[cfg(test)]
impl TestDirKeyStore {
    fn registry() -> &'static Mutex<std::collections::HashMap<PathBuf, Vec<u8>>> {
        static REGISTRY: std::sync::OnceLock<Mutex<std::collections::HashMap<PathBuf, Vec<u8>>>> =
            std::sync::OnceLock::new();
        REGISTRY.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
    }
}

#[cfg(test)]
impl VaultKeyStore for TestDirKeyStore {
    fn read(&self) -> Result<Option<Vec<u8>>, String> {
        let map = Self::registry().lock().map_err(|_| "Lock poisoned")?;
        Ok(map.get(&self.dir).cloned())
    }

    fn write(&self, secret: &[u8]) -> Result<(), String> {
        let mut map = Self::registry().lock().map_err(|_| "Lock poisoned")?;
        map.insert(self.dir.clone(), secret.to_vec());
        Ok(())
    }

    fn delete(&self) -> Result<(), String> {
        let mut map = Self::registry().lock().map_err(|_| "Lock poisoned")?;
        map.remove(&self.dir);
        Ok(())
    }
}

/// Local device post-quantum identity backed by `eigna_protocol::EignaIdentity`
/// (`X25519 + ML-KEM-1024` + composite `Ed25519 + ML-DSA-87`).
pub struct PqVaultIdentity {
    pub vault_id: String,
    inner: EignaIdentity,
    keychain_backed: bool,
}

impl fmt::Debug for PqVaultIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PqVaultIdentity")
            .field("vault_id", &self.vault_id)
            .field("protocol", &PQ_PROTOCOL_VERSION)
            .field("kem", &PQ_KEM_ALG)
            .field("sig", &PQ_SIG_ALG)
            .field("keychain_backed", &self.keychain_backed)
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
        let serialized = serde_json::to_vec(&secret)
            .map_err(|err| format!("Failed serializing eigna-v1 identity: {err}"))?;
        let vault_id = inner.fingerprint().chars().take(16).collect();
        Ok((
            Self {
                vault_id,
                inner,
                keychain_backed: false,
            },
            serialized,
        ))
    }

    fn export_compact_secret_bytes(&self) -> Result<Vec<u8>, String> {
        let secret = self
            .inner
            .export_secret()
            .map_err(|e| format!("Failed exporting eigna-v1 secret: {e}"))?;
        serde_json::to_vec(&secret)
            .map_err(|err| format!("Failed serializing eigna-v1 identity: {err}"))
    }

    /// Loads or creates the device PQ identity using the platform OS keychain (or isolated
    /// in-memory mock store under `#[cfg(test)]`), seamlessly migrating legacy plaintext key files.
    pub fn load_or_create(dir: &Path) -> Result<Self, String> {
        #[cfg(test)]
        {
            let store = TestDirKeyStore {
                dir: dir.to_path_buf(),
            };
            Self::load_or_create_with_store(dir, &store)
        }
        #[cfg(not(test))]
        {
            let store = OsKeychainStore::new(dir);
            Self::load_or_create_with_store(dir, &store)
        }
    }

    /// Loads or creates the device PQ identity backed by `store`.
    ///
    /// Migration order:
    /// 1. Check `store.read()` first.
    /// 2. If absent and a legacy plaintext `eigna_identity.key` (or `pq_identity.key` in v1 schema)
    ///    exists in `dir`, load it, store into `store`, verify read-back fingerprint, and securely
    ///    zero + remove the plaintext key file from disk.
    /// 3. On fresh install, generate a key, store into `store` and verify read-back; if `store`
    ///    is unavailable (e.g. headless Linux without keyring daemon), degrade cleanly to `0600`
    ///    disk storage with `is_keychain_backed() == false`.
    pub fn load_or_create_with_store(
        dir: &Path,
        store: &dyn VaultKeyStore,
    ) -> Result<Self, String> {
        let primary_path = identity_file_path(dir);
        let legacy_pq_path = legacy_identity_file_path(dir);

        match store.read() {
            Ok(Some(raw)) => {
                let mut id = Self::from_persisted_bytes(&raw)?;
                id.keychain_backed = true;
                for stray in [&primary_path, &legacy_pq_path] {
                    if stray.exists() {
                        if let Ok(disk_raw) = fs::read(stray) {
                            if let Ok(disk_id) = Self::from_persisted_bytes(&disk_raw) {
                                if disk_id.fingerprint() == id.fingerprint() {
                                    secure_zero_and_remove_file(stray);
                                }
                            }
                        }
                    }
                }
                Ok(id)
            }
            Ok(None) => {
                // Check for a legacy plaintext identity key file beside vault.pqc.json.
                let legacy_candidate = [(&primary_path, true), (&legacy_pq_path, false)]
                    .into_iter()
                    .find_map(|(path, required_if_present)| {
                        if !path.exists() {
                            return None;
                        }
                        match fs::read(path).ok().and_then(|raw| {
                            Self::from_persisted_bytes(&raw)
                                .ok()
                                .map(|id| (path.to_path_buf(), id))
                        }) {
                            Some(found) => Some(Ok(found)),
                            None if required_if_present => Some(Err(format!(
                                "Invalid eigna-v1 identity file at {}",
                                path.display()
                            ))),
                            None => None,
                        }
                    });

                if let Some(candidate) = legacy_candidate {
                    let (disk_path, mut id) = candidate?;
                    let compact = id.export_compact_secret_bytes()?;
                    if store.write(&compact).is_ok()
                        && matches!(
                            store.read(),
                            Ok(Some(verified))
                                if Self::from_persisted_bytes(&verified)
                                    .map(|v| v.fingerprint() == id.fingerprint())
                                    .unwrap_or(false)
                        )
                    {
                        secure_zero_and_remove_file(&disk_path);
                        id.keychain_backed = true;
                    } else {
                        id.keychain_backed = false;
                    }
                    return Ok(id);
                }

                // Fresh install: generate and persist into OS keychain, verifying read-back.
                let (mut id, serialized) = Self::generate()?;
                if store.write(&serialized).is_ok()
                    && matches!(
                        store.read(),
                        Ok(Some(verified))
                            if Self::from_persisted_bytes(&verified)
                                .map(|v| v.fingerprint() == id.fingerprint())
                                .unwrap_or(false)
                    )
                {
                    id.keychain_backed = true;
                    return Ok(id);
                }

                // Keychain unavailable: cleanly degrade to 0600 local file with keychain_backed = false.
                write_private_file_0600(dir, &primary_path, &serialized)?;
                id.keychain_backed = false;
                Ok(id)
            }
            Err(_) => {
                // Keychain daemon unreachable or errored: never overwrite an existing disk key.
                if primary_path.exists() {
                    let raw = fs::read(&primary_path)
                        .map_err(|err| format!("Failed reading eigna-v1 identity file: {err}"))?;
                    let mut id = Self::from_persisted_bytes(&raw)?;
                    id.keychain_backed = false;
                    return Ok(id);
                }
                let (mut id, serialized) = Self::generate()?;
                write_private_file_0600(dir, &primary_path, &serialized)?;
                id.keychain_backed = false;
                Ok(id)
            }
        }
    }

    pub fn is_keychain_backed(&self) -> bool {
        self.keychain_backed
    }

    fn from_persisted_bytes(raw: &[u8]) -> Result<Self, String> {
        let secret: EignaIdentitySecret = serde_json::from_slice(raw)
            .map_err(|err| format!("Invalid eigna-v1 identity format: {err}"))?;
        let inner = EignaIdentity::from_secret(&secret)
            .map_err(|err| format!("Failed restoring eigna-v1 identity: {err}"))?;
        let vault_id = inner.fingerprint().chars().take(16).collect();
        Ok(Self {
            vault_id,
            inner,
            keychain_backed: false,
        })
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

    /// Serializes `value` as JSON and seals it into a signed post-quantum envelope bound to `aad`.
    pub fn seal_json<T: Serialize>(&self, value: &T, aad: &[u8]) -> Result<PqEnvelope, String> {
        let plaintext = serde_json::to_vec(value)
            .map_err(|err| format!("Failed serializing JSON payload for vault: {err}"))?;
        self.seal_envelope(&plaintext, aad)
    }

    /// Verifies and decrypts an envelope bound to `expected_aad` and deserializes its JSON payload.
    pub fn open_json<T: DeserializeOwned>(
        &self,
        env: &PqEnvelope,
        expected_aad: &[u8],
    ) -> Result<T, String> {
        let plaintext = self.open_envelope(env, expected_aad)?;
        serde_json::from_slice(&plaintext)
            .map_err(|err| format!("Failed decoding decrypted vault JSON payload: {err}"))
    }

    /// Issues a composite hybrid (`Ed25519 + ML-DSA-87`) signed workspace admin approval entitlement receipt
    /// for an workspace-approved account so approved users can continue working offline.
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
            .map_err(|e| format!("Failed signing workspace entitlement receipt: {e}"))?;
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

    /// Verifies BOTH `Ed25519` and `ML-DSA-87` composite signatures on an offline workspace admin entitlement
    /// receipt and enforces exact identity, approval, URI, and account bindings.
    pub fn verify_entitlement_receipt(
        &self,
        receipt: &HqEntitlementReceipt,
        expected_user_id: &str,
        expected_email: &str,
        expected_org_id: &str,
    ) -> Result<(), String> {
        if receipt.schema != HQ_ENTITLEMENT_SCHEMA_V1 {
            return Err("Unsupported workspace entitlement receipt schema.".into());
        }
        if receipt.protocol_uri != PQ_VAULT_URI {
            return Err("workspace entitlement receipt URI mismatch.".into());
        }
        if !receipt.approved {
            return Err("workspace entitlement receipt is not approved.".into());
        }
        if receipt.device_fingerprint != self.fingerprint() {
            return Err("workspace entitlement receipt belongs to another device identity.".into());
        }
        if receipt.user_id != expected_user_id
            || !receipt.email.eq_ignore_ascii_case(expected_email)
            || receipt.org_id != expected_org_id
        {
            return Err("workspace entitlement receipt does not match signed-in account.".into());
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
            .map_err(|e| {
                format!("workspace entitlement receipt signature verification failed: {e}")
            })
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
            vault_key_in_keychain: self.keychain_backed,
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
        assert!(id.is_keychain_backed());
        assert!(!identity_file_path(&dir).exists());

        let reloaded = PqVaultIdentity::load_or_create(&dir).unwrap();
        assert_eq!(id.vault_id, reloaded.vault_id);
        assert_eq!(id.fingerprint(), reloaded.fingerprint());
        assert!(reloaded.status(true, false).vault_key_in_keychain);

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

        // seal_json / open_json round-trip and AAD enforcement.
        let sample = serde_json::json!({"chat": "confidential local history"});
        let json_env = id.seal_json(&sample, PQ_LOCAL_STATE_AAD).unwrap();
        let reopened: serde_json::Value =
            reloaded.open_json(&json_env, PQ_LOCAL_STATE_AAD).unwrap();
        assert_eq!(reopened, sample);
        assert!(reloaded
            .open_json::<serde_json::Value>(&json_env, PQ_VAULT_AAD)
            .is_err());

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
    fn migrates_legacy_plaintext_key_file_to_keychain_and_deletes_disk_file() {
        let dir = unique_temp_dir("keychain-migrate");
        let (orig_id, raw_secret) = PqVaultIdentity::generate().unwrap();
        let key_path = identity_file_path(&dir);
        write_private_file_0600(&dir, &key_path, &raw_secret).unwrap();
        assert!(key_path.exists());

        // Migrate into injected MemoryKeyStore (zero real OS Keychain calls).
        let store = MemoryKeyStore::new();
        let migrated = PqVaultIdentity::load_or_create_with_store(&dir, &store).unwrap();
        assert_eq!(migrated.fingerprint(), orig_id.fingerprint());
        assert!(migrated.is_keychain_backed());
        assert!(migrated.status(true, false).vault_key_in_keychain);
        assert!(store.snapshot().is_some());
        assert!(
            !key_path.exists(),
            "plaintext identity key file must be zeroed and removed after keychain migration"
        );

        // Reloading reads strictly from keychain without recreating any plaintext key file.
        let reloaded = PqVaultIdentity::load_or_create_with_store(&dir, &store).unwrap();
        assert_eq!(reloaded.fingerprint(), orig_id.fingerprint());
        assert!(reloaded.is_keychain_backed());
        assert!(!key_path.exists());

        // Also test migration when legacy file is named `pq_identity.key` beside vault.pqc.json.
        let dir_pq = unique_temp_dir("keychain-migrate-pq-name");
        let pq_path = legacy_identity_file_path(&dir_pq);
        write_private_file_0600(&dir_pq, &pq_path, &raw_secret).unwrap();
        let store2 = MemoryKeyStore::new();
        let migrated_pq = PqVaultIdentity::load_or_create_with_store(&dir_pq, &store2).unwrap();
        assert_eq!(migrated_pq.fingerprint(), orig_id.fingerprint());
        assert!(migrated_pq.is_keychain_backed());
        assert!(!pq_path.exists());

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir_pq);
    }

    #[test]
    fn degrades_gracefully_when_keychain_is_unavailable_and_sets_flag_false() {
        let dir = unique_temp_dir("keychain-fallback");
        let failing = MemoryKeyStore::failing();
        let id = PqVaultIdentity::load_or_create_with_store(&dir, &failing).unwrap();
        assert!(!id.is_keychain_backed());
        assert!(!id.status(true, false).vault_key_in_keychain);
        assert!(identity_file_path(&dir).exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let meta = fs::metadata(identity_file_path(&dir)).unwrap();
            assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        }

        // Subsequent load with failing store preserves the exact existing key.
        let reloaded = PqVaultIdentity::load_or_create_with_store(&dir, &failing).unwrap();
        assert_eq!(reloaded.fingerprint(), id.fingerprint());
        assert!(!reloaded.is_keychain_backed());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn decodes_standard_and_hex_wrapped_keychain_secret_outputs() {
        let payload = br#"{"suite":"eigna-v1","test":"secret"}"#;
        let b64 = B64.encode(payload);
        assert_eq!(decode_keychain_secret_output(&b64).unwrap(), payload);

        let hex_wrapped: String = b64.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            decode_keychain_secret_output(&hex_wrapped).unwrap(),
            payload
        );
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
