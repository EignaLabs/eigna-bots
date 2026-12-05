use crate::api::{
    ApprovalItem, ChatMessage, CoWorker, ConversationSummary, EignaAccount, ModelItem, PluginItem,
};
use crate::devices::WorkspaceDevice;
use crate::engines::{AgentEngineBinding, EngineAccount};
use crate::mcp_client::DEFAULT_MARKETS_MCP_URL;
use crate::pq_vault::{
    open_legacy_v1_vault, vault_file_path, write_private_file_0600, HqEntitlementReceipt,
    PqEnvelope, PqVaultIdentity, PqVaultStatus, EIGNA_SESSION_COOKIE_KEY, PQ_BACKUP_AAD,
    PQ_VAULT_AAD,
};
use crate::routines::RoutineSummary;
use crate::theme::ThemeMode;
use crate::vm_runtime::SharedVmConfig;
use eigna_sandboxd::QuotaState;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_EIGNA_API_BASE: &str = "https://api.eigna.ai";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AutoLearningItem {
    pub id: String,
    pub coworker_id: String,
    pub coworker_name: String,
    pub prompt: String,
    pub response: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PersistedAppState {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub user_name: String,
    pub company: String,
    pub theme_mode: ThemeMode,
    #[serde(default = "default_eigna_api_base")]
    pub eigna_api_base: String,
    pub coworkers: Vec<CoWorker>,
    pub conversations: Vec<ConversationSummary>,
    #[serde(default)]
    pub messages_by_conversation: HashMap<String, Vec<ChatMessage>>,
    pub engine_accounts: Vec<EngineAccount>,
    pub coworker_engine_bindings: Vec<AgentEngineBinding>,
    pub routines: Vec<RoutineSummary>,
    #[serde(default)]
    pub approvals: Vec<ApprovalItem>,
    #[serde(default)]
    pub plugins: Vec<PluginItem>,
    #[serde(default)]
    pub models: Vec<ModelItem>,
    #[serde(default)]
    pub auto_learning_items: Vec<AutoLearningItem>,
    #[serde(default)]
    pub helpful_message_ids: Vec<String>,
    pub selected_coworker_id: String,
    pub selected_conversation_id: String,
    #[serde(default)]
    pub selected_model_id: Option<String>,
    #[serde(default = "default_true")]
    pub show_plugins_notice: bool,
    #[serde(default)]
    pub eigna_only_mode: bool,
    #[serde(default = "default_true")]
    pub auto_router_enabled: bool,
    #[serde(default = "default_true")]
    pub learn_from_external_harnesses: bool,
    #[serde(default = "default_markets_mcp_url")]
    pub markets_mcp_url: String,
    #[serde(default)]
    pub eigna_account: Option<EignaAccount>,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default)]
    pub shared_vm_config: SharedVmConfig,
    #[serde(default)]
    pub cloud_quota: QuotaState,
    #[serde(default)]
    pub known_devices: Vec<WorkspaceDevice>,
}

fn default_schema_version() -> u32 {
    2
}

fn default_eigna_api_base() -> String {
    DEFAULT_EIGNA_API_BASE.to_string()
}

fn default_markets_mcp_url() -> String {
    DEFAULT_MARKETS_MCP_URL.to_string()
}

fn default_true() -> bool {
    true
}

/// Encrypted local routing policy episodic memory item stored inside `vault.pqc.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PersonalMemoryRecord {
    pub id: String,
    pub note: String,
    pub sharing_label: String, // Always "non_shareable" for personal memory
    pub created_at: String,
}

/// API keys, session credentials, offline workspace admin entitlement receipt, and local routing policy memory
/// sealed in `~/.config/eigna-bots/vault.pqc.json` (`eigna-envelope-v1`, mode `0600`).
/// Never serialized into `state.json` and never logged.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SecretStore {
    #[serde(default)]
    pub eigna_api_key: Option<String>,
    #[serde(default, rename = "eigna_session_cookie")]
    pub eigna_session_cookie: Option<String>,
    #[serde(default, rename = "eigna_delegation_token")]
    pub eigna_delegation_token: Option<String>,
    #[serde(default)]
    pub entitlement_receipt: Option<HqEntitlementReceipt>,
    #[serde(default)]
    pub engine_keys: HashMap<String, String>,
    #[serde(default)]
    pub local_memory: Vec<PersonalMemoryRecord>,
}

impl SecretStore {
    pub fn eigna_key(&self) -> Option<&str> {
        self.eigna_api_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn set_eigna_key(&mut self, key: Option<String>) {
        self.eigna_api_key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
    }

    pub fn eigna_session_cookie(&self) -> Option<&str> {
        self.eigna_session_cookie
            .as_deref()
            .or_else(|| {
                self.engine_keys
                    .get(EIGNA_SESSION_COOKIE_KEY)
                    .map(String::as_str)
            })
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn set_eigna_session_cookie(&mut self, cookie: Option<String>) {
        self.engine_keys.remove(EIGNA_SESSION_COOKIE_KEY);
        self.eigna_session_cookie = cookie
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());
    }

    pub fn eigna_delegation_token(&self) -> Option<&str> {
        self.eigna_delegation_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn set_eigna_delegation_token(&mut self, token: Option<String>) {
        self.eigna_delegation_token = token
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
    }

    pub fn entitlement_receipt(&self) -> Option<&HqEntitlementReceipt> {
        self.entitlement_receipt.as_ref()
    }

    pub fn set_entitlement_receipt(&mut self, receipt: Option<HqEntitlementReceipt>) {
        self.entitlement_receipt = receipt;
    }

    pub fn clear_eigna_session(&mut self) {
        self.set_eigna_session_cookie(None);
        self.set_eigna_delegation_token(None);
        self.set_entitlement_receipt(None);
    }

    pub fn has_eigna_auth(&self) -> bool {
        self.eigna_key().is_some()
            || self.eigna_delegation_token().is_some()
            || self.eigna_session_cookie().is_some()
    }

    pub fn engine_key(&self, account_id: &str) -> Option<&str> {
        self.engine_keys
            .get(account_id)
            .map(String::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn set_engine_key(&mut self, account_id: impl Into<String>, key: Option<String>) {
        let id = account_id.into();
        match key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) {
            Some(clean) => {
                self.engine_keys.insert(id, clean);
            }
            None => {
                self.engine_keys.remove(&id);
            }
        }
    }

    pub fn remove_engine_key(&mut self, account_id: &str) {
        self.engine_keys.remove(account_id);
    }
}

/// Resolves the user home directory from explicit environment values in cross-platform
/// precedence order: `HOME` -> `USERPROFILE` -> `HOMEDRIVE` + `HOMEPATH` -> `"."`.
pub fn resolve_home_dir_from(
    home: Option<&str>,
    userprofile: Option<&str>,
    homedrive: Option<&str>,
    homepath: Option<&str>,
) -> PathBuf {
    if let Some(val) = home.map(str::trim).filter(|s| !s.is_empty()) {
        return PathBuf::from(val);
    }
    if let Some(val) = userprofile.map(str::trim).filter(|s| !s.is_empty()) {
        return PathBuf::from(val);
    }
    if let Some(path) = homepath.map(str::trim).filter(|s| !s.is_empty()) {
        let drive = homedrive.map(str::trim).unwrap_or("");
        return PathBuf::from(format!("{drive}{path}"));
    }
    PathBuf::from(".")
}

/// Resolves the current user's home directory across macOS, Linux, and Windows.
pub fn home_dir() -> PathBuf {
    resolve_home_dir_from(
        std::env::var("HOME").ok().as_deref(),
        std::env::var("USERPROFILE").ok().as_deref(),
        std::env::var("HOMEDRIVE").ok().as_deref(),
        std::env::var("HOMEPATH").ok().as_deref(),
    )
}

/// Resolves `~/.config/eigna-bots` (or override via `EIGNA_BOTS_CONFIG_DIR`).
pub fn default_config_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("EIGNA_BOTS_CONFIG_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    home_dir().join(".config").join("eigna-bots")
}

pub fn state_file_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

/// Legacy v0.2.0 plaintext secrets path (automatically migrated into `vault.pqc.json`).
pub fn secrets_file_path(dir: &Path) -> PathBuf {
    dir.join("secrets.json")
}

pub fn pq_vault_file_path(dir: &Path) -> PathBuf {
    vault_file_path(dir)
}

pub fn load_state_from_dir(dir: &Path) -> Option<PersistedAppState> {
    let raw = fs::read_to_string(state_file_path(dir)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_state_to_dir(dir: &Path, state: &PersistedAppState) -> Result<(), String> {
    fs::create_dir_all(dir)
        .map_err(|err| format!("Failed to create config directory {}: {err}", dir.display()))?;
    let json = serde_json::to_string_pretty(state)
        .map_err(|err| format!("Failed to serialize state: {err}"))?;
    let path = state_file_path(dir);
    let tmp = dir.join(format!(".state.json.tmp.{}", std::process::id()));
    fs::write(&tmp, json).map_err(|err| format!("Failed to write {}: {err}", tmp.display()))?;
    fs::rename(&tmp, &path).map_err(|err| format!("Failed to replace {}: {err}", path.display()))
}

/// Loads secrets from the post-quantum encrypted vault (`vault.pqc.json`), seamlessly
/// migrating from legacy v0.3.x `eigna-pqc-env-v1` or plaintext `secrets.json` if present,
/// and returns live vault status.
pub fn load_secrets_with_status(dir: &Path) -> (SecretStore, PqVaultStatus) {
    let identity = match PqVaultIdentity::load_or_create(dir) {
        Ok(id) => id,
        Err(_) => {
            let mut st = PqVaultStatus::default_pending();
            st.vault_id = "uninitialized".into();
            st.full_fingerprint = "uninitialized".into();
            return (SecretStore::default(), st);
        }
    };

    let pqc_path = pq_vault_file_path(dir);
    if pqc_path.exists() {
        if let Ok(raw) = fs::read_to_string(&pqc_path) {
            if let Ok(envelope) = serde_json::from_str::<PqEnvelope>(&raw) {
                if let Ok(plaintext) = identity.open_envelope(&envelope, PQ_VAULT_AAD) {
                    if let Ok(store) = serde_json::from_slice::<SecretStore>(&plaintext) {
                        return (store, identity.status(true, false));
                    }
                }
            }
            // Backward-compatible upgrade from v0.3.x `eigna-pqc-env-v1` -> `eigna-envelope-v1`.
            if let Ok(legacy_plaintext) = open_legacy_v1_vault(dir, &raw) {
                if let Ok(store) = serde_json::from_slice::<SecretStore>(&legacy_plaintext) {
                    let _ = seal_store_with_identity(dir, &identity, &store);
                    return (store, identity.status(true, false));
                }
            }
        }
        return (SecretStore::default(), identity.status(true, false));
    }

    // Seamless migration from legacy v0.2.0 plaintext secrets.json -> vault.pqc.json.
    let legacy_path = secrets_file_path(dir);
    if legacy_path.exists() {
        if let Ok(raw) = fs::read_to_string(&legacy_path) {
            if let Ok(legacy_store) = serde_json::from_str::<SecretStore>(&raw) {
                if seal_store_with_identity(dir, &identity, &legacy_store).is_ok() {
                    let _ = fs::remove_file(&legacy_path);
                    return (legacy_store, identity.status(true, true));
                }
            }
        }
    }

    // Fresh install: initialize an empty sealed vault.pqc.json immediately so vault is active.
    let empty = SecretStore::default();
    let sealed_ok = seal_store_with_identity(dir, &identity, &empty).is_ok();
    (empty, identity.status(sealed_ok, false))
}

/// Seals a composite-signed offline HQ entitlement receipt into `secrets` using the device identity.
pub fn issue_and_store_hq_entitlement(
    dir: &Path,
    secrets: &mut SecretStore,
    account: &EignaAccount,
) -> Result<HqEntitlementReceipt, String> {
    let identity = PqVaultIdentity::load_or_create(dir)?;
    let receipt = identity.issue_entitlement_receipt(
        &account.user_id,
        &account.email,
        &account.org_id,
        &account.org_slug,
        &account.org_name,
        account.approved,
    )?;
    secrets.set_entitlement_receipt(Some(receipt.clone()));
    Ok(receipt)
}

/// Verifies that `secrets` holds a valid composite-signed (`Ed25519 + ML-DSA-87`) HQ entitlement
/// receipt matching `account` for offline use. Fails closed on any missing or tampered receipt.
pub fn verify_stored_hq_entitlement(
    dir: &Path,
    secrets: &SecretStore,
    account: &EignaAccount,
) -> bool {
    if !account.approved {
        return false;
    }
    let Some(receipt) = secrets.entitlement_receipt() else {
        return false;
    };
    let Ok(identity) = PqVaultIdentity::load_or_create(dir) else {
        return false;
    };
    identity
        .verify_entitlement_receipt(receipt, &account.user_id, &account.email, &account.org_id)
        .is_ok()
}

pub fn load_secrets_from_dir(dir: &Path) -> SecretStore {
    load_secrets_with_status(dir).0
}

fn seal_store_with_identity(
    dir: &Path,
    identity: &PqVaultIdentity,
    secrets: &SecretStore,
) -> Result<(), String> {
    let plaintext = serde_json::to_vec(secrets)
        .map_err(|err| format!("Failed to serialize vault payload: {err}"))?;
    let envelope = identity.seal_envelope(&plaintext, PQ_VAULT_AAD)?;
    let envelope_json = serde_json::to_vec_pretty(&envelope)
        .map_err(|err| format!("Failed to encode PQ vault envelope: {err}"))?;
    let path = pq_vault_file_path(dir);
    write_private_file_0600(dir, &path, &envelope_json)
}

/// Seals `secrets` into `~/.config/eigna-bots/vault.pqc.json` with `0600` permissions
/// (`X25519 + ML-KEM-1024` + `HKDF-SHA-384` + `AES-256-GCM` + `ML-DSA-87`).
pub fn save_secrets_to_dir(dir: &Path, secrets: &SecretStore) -> Result<(), String> {
    let identity = PqVaultIdentity::load_or_create(dir)?;
    seal_store_with_identity(dir, &identity, secrets)?;
    let legacy_path = secrets_file_path(dir);
    if legacy_path.exists() {
        let _ = fs::remove_file(legacy_path);
    }
    Ok(())
}

/// Exports a signed, post-quantum encrypted backup envelope (`eigna-pqc-env-v1`)
/// containing zero plaintext secrets and zero private key bytes.
pub fn export_encrypted_backup(dir: &Path, secrets: &SecretStore) -> Result<PathBuf, String> {
    let identity = PqVaultIdentity::load_or_create(dir)?;
    let plaintext = serde_json::to_vec(secrets)
        .map_err(|err| format!("Failed to serialize backup payload: {err}"))?;
    let envelope = identity.seal_envelope(&plaintext, PQ_BACKUP_AAD)?;
    let envelope_json = serde_json::to_vec_pretty(&envelope)
        .map_err(|err| format!("Failed to serialize backup envelope: {err}"))?;

    let backup_dir = dir.join("backups");
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dest = backup_dir.join(format!(
        "eigna-bots-vault-{}-{ts}.pqc.json",
        identity.vault_id
    ));
    write_private_file_0600(&backup_dir, &dest, &envelope_json)?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pq_vault::identity_file_path;
    use eigna_sandboxd::{CloudVmPowerState, SandboxRuntimeMode};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "eigna-bots-storage-test-{}-{}-{}",
            label,
            std::process::id(),
            nanos
        ));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn round_trips_state_and_pq_sealed_vault_with_0600_permissions() {
        let dir = unique_temp_dir("roundtrip");
        let persisted = PersistedAppState {
            schema_version: 2,
            user_name: "Alex".into(),
            company: "Alex's Workspace".into(),
            theme_mode: ThemeMode::Dark,
            eigna_api_base: DEFAULT_EIGNA_API_BASE.into(),
            coworkers: vec![CoWorker {
                id: "cw-general".into(),
                name: "General Assistant".into(),
                role: "Everyday work".into(),
                status: "idle".into(),
                responsibilities: vec!["Clear, direct answers.".into()],
                ownerless: false,
                outfit_id: Some("b01".into()),
                system_prompt: Some("Be helpful and concise.".into()),
                model_id: Some("eigna-base".into()),
                harness_id: None,
                reasoning_effort: crate::engines::ReasoningEffort::High,
                runtime_mode: SandboxRuntimeMode::LocalFree,
                cloud_vm_state: CloudVmPowerState::LocalOnly,
                host_device_id: None,
            }],
            conversations: vec![ConversationSummary {
                id: "conv-1".into(),
                title: "First chat".into(),
                coworker_id: "cw-general".into(),
                preview: "Hello".into(),
                updated_at: "Now".into(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
            }],
            messages_by_conversation: HashMap::from([(
                "conv-1".into(),
                vec![ChatMessage {
                    id: "m-1".into(),
                    role: "user".into(),
                    content: "Hello".into(),
                    timestamp: "Now".into(),
                    engine_label: None,
                    routing_receipt: None,
                    reasoning_content: Some("Weighing greeting options.".into()),
                }],
            )]),
            engine_accounts: Vec::new(),
            coworker_engine_bindings: Vec::new(),
            routines: Vec::new(),
            approvals: Vec::new(),
            plugins: Vec::new(),
            models: Vec::new(),
            auto_learning_items: vec![AutoLearningItem {
                id: "al-1".into(),
                coworker_id: "cw-general".into(),
                coworker_name: "General Assistant".into(),
                prompt: "How do we deploy?".into(),
                response: "Push to main.".into(),
                created_at: "Just now".into(),
            }],
            helpful_message_ids: vec!["m-1".into()],
            selected_coworker_id: "cw-general".into(),
            selected_conversation_id: "conv-1".into(),
            selected_model_id: None,
            show_plugins_notice: false,
            eigna_only_mode: true,
            auto_router_enabled: true,
            learn_from_external_harnesses: true,
            markets_mcp_url: DEFAULT_MARKETS_MCP_URL.into(),
            eigna_account: Some(EignaAccount {
                user_id: "usr-1".into(),
                email: "alex@acme.example".into(),
                name: Some("Alex".into()),
                role: "admin".into(),
                org_id: "org-acme".into(),
                org_slug: "acme".into(),
                org_name: "Acme Corp".into(),
                company_id: Some("11111111-2222-3333-4444-555555555555".into()),
                approved: true,
                memberships: Vec::new(),
            }),
            onboarding_completed: true,
            shared_vm_config: SharedVmConfig::default(),
            cloud_quota: QuotaState::default(),
            known_devices: Vec::new(),
        };

        save_state_to_dir(&dir, &persisted).unwrap();
        let loaded = load_state_from_dir(&dir).unwrap();
        assert_eq!(loaded, persisted);

        let mut secrets = SecretStore::default();
        secrets.set_eigna_key(Some("  eigna_test_key_123  ".into()));
        secrets.set_eigna_session_cookie(Some(
            "__Host-eigna=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
        ));
        secrets.set_engine_key("eng-openai", Some("sk-test-456".into()));
        let acc_ref = persisted.eigna_account.as_ref().unwrap();
        issue_and_store_hq_entitlement(&dir, &mut secrets, acc_ref).unwrap();
        save_secrets_to_dir(&dir, &secrets).unwrap();

        // Plaintext API keys and session cookies must NEVER appear in the PQ-encrypted vault file!
        let vault_raw = fs::read_to_string(pq_vault_file_path(&dir)).unwrap();
        assert!(vault_raw.contains("eigna-envelope-v1"));
        assert!(vault_raw.contains("eigna://vault/local"));
        assert!(vault_raw.contains("X25519+ML-KEM-1024"));
        assert!(vault_raw.contains("Ed25519+ML-DSA-87"));
        assert!(!vault_raw.contains("eigna_test_key_123"));
        assert!(!vault_raw.contains("__Host-eigna="));
        assert!(!vault_raw.contains("sk-test-456"));

        let (mut loaded_secrets, status) = load_secrets_with_status(&dir);
        assert!(status.vault_encrypted);
        assert!(verify_stored_hq_entitlement(&dir, &loaded_secrets, acc_ref));
        assert_eq!(loaded_secrets.eigna_key(), Some("eigna_test_key_123"));
        assert_eq!(
            loaded_secrets.eigna_session_cookie(),
            Some("__Host-eigna=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(loaded_secrets.engine_key("eng-openai"), Some("sk-test-456"));

        loaded_secrets.clear_eigna_session();
        assert_eq!(loaded_secrets.eigna_session_cookie(), None);
        assert_eq!(loaded_secrets.eigna_delegation_token(), None);
        assert!(!verify_stored_hq_entitlement(
            &dir,
            &loaded_secrets,
            acc_ref
        ));
        assert!(loaded_secrets.has_eigna_auth()); // API key still present
        loaded_secrets.set_eigna_key(None);
        assert!(!loaded_secrets.has_eigna_auth());
        loaded_secrets.set_eigna_key(Some("eigna_test_key_123".into()));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let vault_meta = fs::metadata(pq_vault_file_path(&dir)).unwrap();
            assert_eq!(vault_meta.permissions().mode() & 0o777, 0o600);
            let id_meta = fs::metadata(identity_file_path(&dir)).unwrap();
            assert_eq!(id_meta.permissions().mode() & 0o777, 0o600);
        }

        // Exported backup must be valid PQ ciphertext containing zero plaintext secrets.
        let backup_path = export_encrypted_backup(&dir, &loaded_secrets).unwrap();
        let backup_raw = fs::read_to_string(&backup_path).unwrap();
        assert!(backup_raw.contains("eigna-envelope-v1"));
        assert!(!backup_raw.contains("eigna_test_key_123"));
        let env: PqEnvelope = serde_json::from_str(&backup_raw).unwrap();
        let identity = PqVaultIdentity::load_or_create(&dir).unwrap();
        let opened = identity.open_envelope(&env, PQ_BACKUP_AAD).unwrap();
        let backup_store: SecretStore = serde_json::from_slice(&opened).unwrap();
        assert_eq!(backup_store.eigna_key(), Some("eigna_test_key_123"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_legacy_plaintext_secrets_json_to_pq_vault_and_removes_plaintext() {
        let dir = unique_temp_dir("migrate");
        let legacy_json = r#"{
            "eignaApiKey": "eigna_sk_legacy_migrate_99",
            "engineKeys": { "eng-1": "sk-legacy-abc" }
        }"#;
        fs::write(secrets_file_path(&dir), legacy_json).unwrap();
        assert!(secrets_file_path(&dir).exists());
        assert!(!pq_vault_file_path(&dir).exists());

        let (loaded, status) = load_secrets_with_status(&dir);
        assert!(status.vault_encrypted);
        assert!(status.migrated_from_plaintext);
        assert_eq!(loaded.eigna_key(), Some("eigna_sk_legacy_migrate_99"));
        assert_eq!(loaded.engine_key("eng-1"), Some("sk-legacy-abc"));

        // Plaintext secrets.json removed, encrypted vault.pqc.json created.
        assert!(!secrets_file_path(&dir).exists());
        assert!(pq_vault_file_path(&dir).exists());
        let vault_raw = fs::read_to_string(pq_vault_file_path(&dir)).unwrap();
        assert!(!vault_raw.contains("eigna_sk_legacy_migrate_99"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_home_dir_follows_cross_platform_precedence() {
        assert_eq!(
            resolve_home_dir_from(
                Some("/home/alex"),
                Some("C:\\Users\\alex"),
                Some("C:"),
                Some("\\Users\\alex"),
            ),
            PathBuf::from("/home/alex")
        );
        assert_eq!(
            resolve_home_dir_from(
                Some("   "),
                Some("C:\\Users\\alex"),
                Some("C:"),
                Some("\\Users\\fallback"),
            ),
            PathBuf::from("C:\\Users\\alex")
        );
        assert_eq!(
            resolve_home_dir_from(None, None, Some("D:"), Some("\\Users\\alex")),
            PathBuf::from("D:\\Users\\alex")
        );
        assert_eq!(
            resolve_home_dir_from(None, Some(""), None, Some("")),
            PathBuf::from(".")
        );
    }
}
