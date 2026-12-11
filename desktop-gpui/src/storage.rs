use crate::api::{
    ApprovalItem, BotGroup, BrandThemePalette, ChatMessage, CoWorker, ConversationSummary,
    EignaAccount, ModelItem, PluginItem,
};
use crate::devices::WorkspaceDevice;
use crate::engines::{AgentEngineBinding, EngineAccount};
use crate::mcp_client::DEFAULT_MARKETS_MCP_URL;
use crate::plugins::CustomMcpPlugin;
use crate::pq_vault::{
    legacy_identity_file_path, open_legacy_v1_vault, secure_zero_and_remove_file, vault_file_path,
    write_private_file_0600, HqEntitlementReceipt, PqEnvelope, PqVaultIdentity, PqVaultStatus,
    VaultKeyStore, EIGNA_SESSION_COOKIE_KEY, PQ_BACKUP_AAD, PQ_LOCAL_STATE_AAD, PQ_VAULT_AAD,
};
use crate::routines::RoutineSummary;
use crate::theme::{ThemeMode, UiFontFamily};
use crate::vm_runtime::SharedVmConfig;
use eigna_sandboxd::QuotaState;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersistedAppState {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub user_name: String,
    pub company: String,
    pub theme_mode: ThemeMode,
    #[serde(default)]
    pub ui_font: UiFontFamily,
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
    pub custom_mcp_plugins: Vec<CustomMcpPlugin>,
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
    #[serde(default)]
    pub learn_from_external_harnesses: bool,
    #[serde(default)]
    pub joined_memory_enabled: bool,
    #[serde(default = "default_markets_mcp_url")]
    pub markets_mcp_url: String,
    #[serde(default)]
    pub markets_mcp_url_customized: bool,
    #[serde(default)]
    pub eigna_account: Option<EignaAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_owner_email: Option<String>,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default)]
    pub shared_vm_config: SharedVmConfig,
    #[serde(default)]
    pub cloud_quota: QuotaState,
    #[serde(default)]
    pub known_devices: Vec<WorkspaceDevice>,
    #[serde(default)]
    pub groups: Vec<BotGroup>,
    #[serde(default)]
    pub active_group_id: Option<String>,
    #[serde(default)]
    pub bot_sync_revision: i64,
    #[serde(default)]
    pub deleted_bot_ids: Vec<String>,
    #[serde(default)]
    pub deleted_group_ids: Vec<String>,
    #[serde(default)]
    pub deleted_routine_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org_brand_theme: Option<BrandThemePalette>,
    #[serde(default = "default_true")]
    pub use_org_brand_theme: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_feature_modal_version: Option<String>,
    #[serde(default)]
    pub hide_orchestrator_bot: bool,
    #[serde(default)]
    pub remote_mobile_acp_enabled: bool,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub sidebar_open: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onboarding_focus: Option<String>,
}

fn default_schema_version() -> u32 {
    2
}

fn default_language() -> String {
    "en".to_string()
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

/// Encrypted local local routing policy episodic memory item stored inside `vault.pqc.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PersonalMemoryRecord {
    pub id: String,
    pub note: String,
    pub sharing_label: String, // Always "non_shareable" for personal memory
    pub created_at: String,
}

/// Sealed per-plugin credentials (OAuth2 PKCE tokens or API keys/custom headers).
/// Stored strictly inside `~/.config/eigna-bots/vault.pqc.json` (mode `0600`), never in
/// `state.pqc.json` and never logged.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginSecretRecord {
    #[serde(default)]
    pub oauth_client_id: Option<String>,
    #[serde(default)]
    pub oauth_client_secret: Option<String>,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_at_epoch_secs: Option<i64>,
    #[serde(default)]
    pub account_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_email: Option<String>,
    #[serde(default)]
    pub api_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_source: Option<String>,
    #[serde(default)]
    pub custom_headers: HashMap<String, String>,
}

impl PluginSecretRecord {
    pub fn is_eigna_oauth(&self) -> bool {
        self.auth_source.as_deref() == Some("eigna_oauth")
    }
    pub fn has_credentials(&self) -> bool {
        self.access_token
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty())
            || self
                .refresh_token
                .as_deref()
                .map(str::trim)
                .is_some_and(|s| !s.is_empty())
            || self
                .api_token
                .as_deref()
                .map(str::trim)
                .is_some_and(|s| !s.is_empty())
    }

    pub fn bearer_token(&self) -> Option<&str> {
        self.access_token
            .as_deref()
            .or(self.api_token.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn account_display(&self) -> Option<&str> {
        self.account_label
            .as_deref()
            .or(self.account_email.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    pub fn account_summary(&self) -> Option<String> {
        let label = self
            .account_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let email = self
            .account_email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        match (label, email) {
            (Some(l), Some(e)) if !l.eq_ignore_ascii_case(e) => Some(format!("{l} · {e}")),
            (Some(l), _) => Some(l.to_string()),
            (None, Some(e)) => Some(e.to_string()),
            (None, None) => None,
        }
    }
}

/// Normalizes a multi-account label suffix (`personal`, `eigna`, `studio`) for Vault keys.
pub fn normalize_plugin_account_label(label: &str) -> String {
    label
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@') {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

/// Builds the canonical PQ Vault map key for a plugin credential:
/// `slug` for default/single-account entries or `slug::label` for named multi-account entries.
pub fn plugin_account_vault_key(slug: &str, account_label: Option<&str>) -> String {
    let base = slug.trim().to_ascii_lowercase();
    match account_label
        .map(normalize_plugin_account_label)
        .filter(|l| !l.is_empty() && l != "default")
    {
        Some(lbl) => format!("{base}::{lbl}"),
        None => base,
    }
}

pub const MAX_USER_VAULT_SECRETS: usize = 64;
pub const MAX_USER_VAULT_VALUE_BYTES: usize = 8192;

/// Normalizes a typed User Vault secret key toward valid uppercase env format (`^[A-Z_][A-Z0-9_]{0,63}$`).
pub fn normalize_vault_secret_key(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ch.to_ascii_uppercase()
            } else if ch == '-' || ch.is_whitespace() {
                '_'
            } else {
                ch
            }
        })
        .collect()
}

/// Strictly validates a User Vault environment secret key (`^[A-Z_][A-Z0-9_]{0,63}$`).
pub fn validate_vault_secret_key(raw: &str) -> Result<String, String> {
    let key = normalize_vault_secret_key(raw);
    if key.is_empty() {
        return Err("Enter a secret key (for example STRIPE_API_KEY).".into());
    }
    if key.len() > 64 {
        return Err("Secret key must be at most 64 characters.".into());
    }
    let bytes = key.as_bytes();
    if !(bytes[0].is_ascii_uppercase() || bytes[0] == b'_') {
        return Err(
            "Secret key must start with an uppercase letter or underscore (A-Z, _).".into(),
        );
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
    {
        return Err("Secret key may only contain A-Z, 0-9, and underscore (_).".into());
    }
    Ok(key)
}

/// Validates a User Vault secret value (non-empty and <= 8192 bytes).
pub fn validate_vault_secret_value(value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err("Secret value cannot be empty.".into());
    }
    if value.len() > MAX_USER_VAULT_VALUE_BYTES {
        return Err(format!(
            "Secret value exceeds maximum size ({MAX_USER_VAULT_VALUE_BYTES} bytes)."
        ));
    }
    Ok(())
}

/// API keys, session credentials, offline workspace admin entitlement receipt, plugin tokens,
/// User Vault VM secrets, and local routing policy memory sealed in
/// `~/.config/eigna-bots/vault.pqc.json` (`eigna-envelope-v1`, mode `0600`).
/// Never serialized into `state.json` or `state.pqc.json` and never logged.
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
    #[serde(default)]
    pub plugin_secrets: HashMap<String, PluginSecretRecord>,
    #[serde(default)]
    pub user_vault_secrets: BTreeMap<String, String>,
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

    pub fn plugin_secret(&self, slug: &str) -> Option<&PluginSecretRecord> {
        let key = slug.trim().to_ascii_lowercase();
        self.plugin_secrets.get(&key).or_else(|| {
            let prefix = format!("{key}::");
            self.plugin_secrets
                .iter()
                .filter(|(k, _)| k.starts_with(&prefix))
                .min_by(|(a, _), (b, _)| a.cmp(b))
                .map(|(_, v)| v)
        })
    }

    /// Returns all stored account records for `slug` (both primary `slug` and multi-account
    /// `slug::<label>` keys) in deterministic key order.
    pub fn plugin_accounts(&self, slug: &str) -> Vec<(String, &PluginSecretRecord)> {
        let key = slug.trim().to_ascii_lowercase();
        let prefix = format!("{key}::");
        let mut out: Vec<(String, &PluginSecretRecord)> = self
            .plugin_secrets
            .iter()
            .filter(|(k, v)| v.has_credentials() && (**k == key || k.starts_with(&prefix)))
            .map(|(k, v)| (k.clone(), v))
            .collect();
        out.sort_by(|(a, _), (b, _)| a.cmp(b));
        out
    }

    /// Resolves a specific connected account for `slug` by optional `account` selector (matching
    /// label suffix, `account_label`, or `account_email` case-insensitively).
    pub fn resolve_plugin_account(
        &self,
        slug: &str,
        account: Option<&str>,
    ) -> Option<(String, &PluginSecretRecord)> {
        let accounts = self.plugin_accounts(slug);
        if accounts.is_empty() {
            return None;
        }
        let Some(query) = account.map(str::trim).filter(|s| !s.is_empty()) else {
            return accounts.into_iter().next();
        };
        let norm_q = normalize_plugin_account_label(query);
        let base = slug.trim().to_ascii_lowercase();
        let exact_key = format!("{base}::{norm_q}");
        accounts.into_iter().find(|(k, rec)| {
            k.eq_ignore_ascii_case(&exact_key)
                || k.eq_ignore_ascii_case(query)
                || rec.account_label.as_deref().is_some_and(|l| {
                    l.trim().eq_ignore_ascii_case(query)
                        || normalize_plugin_account_label(l) == norm_q
                })
                || rec
                    .account_email
                    .as_deref()
                    .is_some_and(|e| e.trim().eq_ignore_ascii_case(query))
        })
    }

    pub fn set_plugin_secret(&mut self, slug: impl Into<String>, record: PluginSecretRecord) {
        let key = slug.into().trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        if record.has_credentials()
            || record
                .oauth_client_id
                .as_deref()
                .map(str::trim)
                .is_some_and(|s| !s.is_empty())
        {
            self.plugin_secrets.insert(key, record);
        } else {
            self.plugin_secrets.remove(&key);
        }
    }

    pub fn set_plugin_account_secret(
        &mut self,
        slug: &str,
        account_label: Option<&str>,
        record: PluginSecretRecord,
    ) -> String {
        let key = plugin_account_vault_key(slug, account_label);
        self.set_plugin_secret(key.clone(), record);
        key
    }

    pub fn remove_plugin_secret(&mut self, slug: &str) {
        let key = slug.trim().to_ascii_lowercase();
        let prefix = format!("{key}::");
        self.plugin_secrets
            .retain(|k, _| *k != key && !k.starts_with(&prefix));
    }

    pub fn remove_plugin_account_key(&mut self, vault_key: &str) {
        let key = vault_key.trim().to_ascii_lowercase();
        self.plugin_secrets.remove(&key);
    }

    pub fn has_plugin_credentials(&self, slug: &str) -> bool {
        !self.plugin_accounts(slug).is_empty()
    }

    pub fn user_vault_secrets(&self) -> &BTreeMap<String, String> {
        &self.user_vault_secrets
    }

    pub fn set_user_vault_secret(
        &mut self,
        raw_key: &str,
        value: String,
    ) -> Result<String, String> {
        let key = validate_vault_secret_key(raw_key)?;
        validate_vault_secret_value(&value)?;
        if !self.user_vault_secrets.contains_key(&key)
            && self.user_vault_secrets.len() >= MAX_USER_VAULT_SECRETS
        {
            return Err(format!(
                "User Vault limit reached (maximum {MAX_USER_VAULT_SECRETS} secrets)."
            ));
        }
        self.user_vault_secrets.insert(key.clone(), value);
        Ok(key)
    }

    pub fn remove_user_vault_secret(&mut self, raw_key: &str) -> bool {
        let key = normalize_vault_secret_key(raw_key);
        self.user_vault_secrets.remove(&key).is_some()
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

/// Resolves a Bot's local workspace folder (`<home>/.config/eigna/workspaces/<bot-id>`).
pub fn bot_workspace_dir_in(home: &Path, bot_id: &str) -> Result<PathBuf, String> {
    let clean = crate::vm_runtime::sanitize_coworker_workspace_id(bot_id)?;
    Ok(home
        .join(".config")
        .join("eigna")
        .join("workspaces")
        .join(clean))
}

/// Resolves `~/.config/eigna/workspaces/<bot-id>` for the current user.
pub fn bot_workspace_dir(bot_id: &str) -> Result<PathBuf, String> {
    bot_workspace_dir_in(&home_dir(), bot_id)
}

fn remove_workspace_child_strict(workspaces_root: &Path, clean_id: &str) -> Result<bool, String> {
    if !workspaces_root.exists() {
        return Ok(false);
    }
    let target = workspaces_root.join(clean_id);
    let meta = match fs::symlink_metadata(&target) {
        Ok(m) => m,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(format!("Failed inspecting Bot workspace: {err}")),
    };
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return Err("Refusing to remove non-directory or symlink Bot workspace.".into());
    }
    let root_canon = fs::canonicalize(workspaces_root)
        .map_err(|err| format!("Failed resolving workspaces root: {err}"))?;
    let target_canon = fs::canonicalize(&target)
        .map_err(|err| format!("Failed resolving Bot workspace path: {err}"))?;
    if target_canon == root_canon || !target_canon.starts_with(&root_canon) {
        return Err("Refusing to remove path outside Bot workspaces directory.".into());
    }
    fs::remove_dir_all(&target_canon)
        .map_err(|err| format!("Failed removing Bot workspace directory: {err}"))?;
    Ok(true)
}

/// Safely removes a deleted Bot's local workspace folder(s) inside `<home>/.config/eigna/workspaces`
/// and `<home>/.config/eigna-bots/workspaces`, strictly verifying sanitized ID and canonical prefix.
pub fn remove_bot_workspace_dir_in(home: &Path, bot_id: &str) -> Result<bool, String> {
    if bot_id.trim() == "cw-general" {
        return Err("Cannot remove workspace for Orchestrator Bot.".into());
    }
    let clean = crate::vm_runtime::sanitize_coworker_workspace_id(bot_id)?;
    let mut removed = false;
    for root in [
        home.join(".config").join("eigna").join("workspaces"),
        home.join(".config").join("eigna-bots").join("workspaces"),
    ] {
        if remove_workspace_child_strict(&root, &clean)? {
            removed = true;
        }
    }
    Ok(removed)
}

/// Safely removes a deleted Bot's local workspace folder for the current user.
pub fn remove_bot_workspace_dir(bot_id: &str) -> Result<bool, String> {
    remove_bot_workspace_dir_in(&home_dir(), bot_id)
}

fn clear_workspace_children_strict(
    workspaces_root: &Path,
    clean_id: &str,
) -> Result<usize, String> {
    if !workspaces_root.exists() {
        return Ok(0);
    }
    let target = workspaces_root.join(clean_id);
    let meta = match fs::symlink_metadata(&target) {
        Ok(m) => m,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(err) => return Err(format!("Failed inspecting Bot workspace: {err}")),
    };
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return Err("Refusing to clear non-directory or symlink Bot workspace.".into());
    }
    let root_canon = fs::canonicalize(workspaces_root)
        .map_err(|err| format!("Failed resolving workspaces root: {err}"))?;
    let target_canon = fs::canonicalize(&target)
        .map_err(|err| format!("Failed resolving Bot workspace path: {err}"))?;
    if target_canon == root_canon || !target_canon.starts_with(&root_canon) {
        return Err("Refusing to clear path outside Bot workspaces directory.".into());
    }

    let entries = fs::read_dir(&target_canon)
        .map_err(|err| format!("Failed reading Bot workspace directory: {err}"))?;
    let mut removed_count = 0usize;
    for entry_res in entries {
        let entry =
            entry_res.map_err(|err| format!("Failed listing Bot workspace entry: {err}"))?;
        let child_path = entry.path();
        if child_path.parent() != Some(target_canon.as_path()) {
            return Err("Refusing to remove entry outside Bot workspace.".into());
        }
        let child_meta = fs::symlink_metadata(&child_path)
            .map_err(|err| format!("Failed inspecting workspace item: {err}"))?;
        if child_meta.file_type().is_dir() && !child_meta.file_type().is_symlink() {
            fs::remove_dir_all(&child_path)
                .map_err(|err| format!("Failed deleting workspace folder: {err}"))?;
        } else {
            fs::remove_file(&child_path)
                .map_err(|err| format!("Failed deleting workspace file: {err}"))?;
        }
        removed_count += 1;
    }
    Ok(removed_count)
}

/// Safely deletes all files and subdirectories inside a Bot's local workspace folder(s)
/// while preserving the Bot workspace root directory itself and guaranteeing canonical containment
/// so sibling folders outside the workspace can never be modified.
pub fn clear_bot_workspace_files_in(home: &Path, bot_id: &str) -> Result<usize, String> {
    let clean = crate::vm_runtime::sanitize_coworker_workspace_id(bot_id)?;
    let mut removed = 0usize;
    for root in [
        home.join(".config").join("eigna").join("workspaces"),
        home.join(".config").join("eigna-bots").join("workspaces"),
        home.join(".config")
            .join("eigna-bots")
            .join("shared-vm-workspaces"),
    ] {
        removed += clear_workspace_children_strict(&root, &clean)?;
    }
    Ok(removed)
}

/// Safely deletes all workspace files for `bot_id` on this computer while preserving the workspace root.
pub fn clear_bot_workspace_files(bot_id: &str) -> Result<usize, String> {
    clear_bot_workspace_files_in(&home_dir(), bot_id)
}

/// Normalizes an account email for per-person isolation keys (trimmed, lowercase).
pub fn normalize_account_email(email: &str) -> Option<String> {
    let clean = email.trim().to_ascii_lowercase();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

/// Returns the deterministic 16-char lowercase SHA-256 hex prefix for a normalized email.
pub fn account_email_hash_prefix(email: &str) -> Option<String> {
    let normalized = normalize_account_email(email)?;
    let digest = Sha256::digest(normalized.as_bytes());
    let mut hex = String::with_capacity(16);
    for byte in &digest[..8] {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    Some(hex)
}

/// Resolves the canonical owner email recorded in a [`PersistedAppState`].
pub fn persisted_state_owner_email(state: &PersistedAppState) -> Option<String> {
    state
        .account_owner_email
        .as_deref()
        .and_then(normalize_account_email)
        .or_else(|| {
            state
                .eigna_account
                .as_ref()
                .and_then(|acc| normalize_account_email(&acc.email))
        })
}

/// Legacy plaintext state path (automatically migrated into encrypted `state.pqc.json`).
pub fn state_file_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

/// Post-quantum encrypted local app & chat state path (`eigna-envelope-v1`, mode `0600`).
pub fn state_pqc_file_path(dir: &Path) -> PathBuf {
    dir.join("state.pqc.json")
}

/// Per-account post-quantum encrypted local state path (`state-<sha256_16>.pqc.json`).
pub fn account_state_pqc_file_path(dir: &Path, email: &str) -> Option<PathBuf> {
    let prefix = account_email_hash_prefix(email)?;
    Some(dir.join(format!("state-{prefix}.pqc.json")))
}

/// Legacy v0.2.0 plaintext secrets path (automatically migrated into `vault.pqc.json`).
pub fn secrets_file_path(dir: &Path) -> PathBuf {
    dir.join("secrets.json")
}

pub fn pq_vault_file_path(dir: &Path) -> PathBuf {
    vault_file_path(dir)
}

fn save_state_to_path_with_identity(
    dir: &Path,
    path: &Path,
    identity: &PqVaultIdentity,
    state: &PersistedAppState,
) -> Result<(), String> {
    let envelope = identity.seal_json(state, PQ_LOCAL_STATE_AAD)?;
    let envelope_json = serde_json::to_vec_pretty(&envelope)
        .map_err(|err| format!("Failed to encode PQ state envelope: {err}"))?;
    write_private_file_0600(dir, path, &envelope_json)
}

fn load_state_from_pqc_path_with_identity(
    path: &Path,
    identity: &PqVaultIdentity,
) -> Option<PersistedAppState> {
    if !path.exists() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    let envelope: PqEnvelope = serde_json::from_str(&raw).ok()?;
    identity.open_json(&envelope, PQ_LOCAL_STATE_AAD).ok()
}

fn save_state_with_identity(
    dir: &Path,
    identity: &PqVaultIdentity,
    state: &PersistedAppState,
) -> Result<(), String> {
    let mut normalized_state = state.clone();
    let owner = persisted_state_owner_email(&normalized_state);
    normalized_state.account_owner_email = owner.clone();
    let active_path = state_pqc_file_path(dir);
    save_state_to_path_with_identity(dir, &active_path, identity, &normalized_state)?;
    if let Some(ref owner_email) = owner {
        if let Some(scoped_path) = account_state_pqc_file_path(dir, owner_email) {
            save_state_to_path_with_identity(dir, &scoped_path, identity, &normalized_state)?;
        }
    }
    Ok(())
}

fn load_state_with_identity(dir: &Path, identity: &PqVaultIdentity) -> Option<PersistedAppState> {
    let pqc_path = state_pqc_file_path(dir);
    if let Some(state) = load_state_from_pqc_path_with_identity(&pqc_path, identity) {
        let legacy_path = state_file_path(dir);
        if legacy_path.exists() {
            let _ = fs::remove_file(legacy_path);
        }
        return Some(state);
    }

    // Seamless migration from legacy plaintext state.json -> encrypted state.pqc.json.
    let legacy_path = state_file_path(dir);
    if legacy_path.exists() {
        let raw = fs::read_to_string(&legacy_path).ok()?;
        let state: PersistedAppState = serde_json::from_str(&raw).ok()?;
        if save_state_with_identity(dir, identity, &state).is_ok() {
            // Verify decryption from disk before removing the legacy plaintext file.
            if let Ok(written_raw) = fs::read_to_string(&pqc_path) {
                if let Ok(env) = serde_json::from_str::<PqEnvelope>(&written_raw) {
                    if identity
                        .open_json::<PersistedAppState>(&env, PQ_LOCAL_STATE_AAD)
                        .is_ok()
                    {
                        let _ = fs::remove_file(&legacy_path);
                    }
                }
            }
        }
        return Some(state);
    }

    None
}

/// Saves a snapshot strictly to the per-account scoped file (`state-<sha256_16>.pqc.json`)
/// without altering the active `state.pqc.json` pointer.
pub fn save_account_state_to_dir(
    dir: &Path,
    email: &str,
    state: &PersistedAppState,
) -> Result<(), String> {
    let Some(normalized) = normalize_account_email(email) else {
        return Ok(());
    };
    let Some(scoped_path) = account_state_pqc_file_path(dir, &normalized) else {
        return Ok(());
    };
    let identity = PqVaultIdentity::load_or_create(dir)?;
    let mut scoped_state = state.clone();
    scoped_state.account_owner_email = Some(normalized);
    save_state_to_path_with_identity(dir, &scoped_path, &identity, &scoped_state)
}

/// Loads persisted state strictly belonging to `email`:
/// 1. Checks `state-<sha256_16>.pqc.json` and verifies its owner email matches `email`.
/// 2. Falls back to legacy `state.pqc.json`/`state.json` ONLY when its recorded owner email
///    strictly matches `email` (never bleeding another account's state into a new sign-in).
pub fn load_account_state_from_dir(dir: &Path, email: &str) -> Option<PersistedAppState> {
    let normalized = normalize_account_email(email)?;
    let scoped_path = account_state_pqc_file_path(dir, &normalized)?;
    let identity = PqVaultIdentity::load_or_create(dir).ok()?;

    if let Some(mut state) = load_state_from_pqc_path_with_identity(&scoped_path, &identity) {
        if persisted_state_owner_email(&state).as_deref() == Some(normalized.as_str()) {
            state.account_owner_email = Some(normalized);
            return Some(state);
        }
        // Owner mismatch on scoped file: fail closed.
        return None;
    }

    // Legacy migration: ONLY if the legacy file belongs to this exact account email.
    if let Some(mut legacy) = load_state_with_identity(dir, &identity) {
        if persisted_state_owner_email(&legacy).as_deref() == Some(normalized.as_str()) {
            legacy.account_owner_email = Some(normalized);
            let _ = save_state_to_path_with_identity(dir, &scoped_path, &identity, &legacy);
            return Some(legacy);
        }
    }

    None
}

pub fn load_state_from_dir(dir: &Path) -> Option<PersistedAppState> {
    let identity = PqVaultIdentity::load_or_create(dir).ok()?;
    load_state_with_identity(dir, &identity)
}

pub fn load_state_from_dir_with_store(
    dir: &Path,
    store: &dyn VaultKeyStore,
) -> Option<PersistedAppState> {
    let identity = PqVaultIdentity::load_or_create_with_store(dir, store).ok()?;
    load_state_with_identity(dir, &identity)
}

pub fn save_state_to_dir(dir: &Path, state: &PersistedAppState) -> Result<(), String> {
    let identity = PqVaultIdentity::load_or_create(dir)?;
    save_state_with_identity(dir, &identity, state)
}

pub fn save_state_to_dir_with_store(
    dir: &Path,
    state: &PersistedAppState,
    store: &dyn VaultKeyStore,
) -> Result<(), String> {
    let identity = PqVaultIdentity::load_or_create_with_store(dir, store)?;
    save_state_with_identity(dir, &identity, state)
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
                    if seal_store_with_identity(dir, &identity, &store).is_ok() {
                        secure_zero_and_remove_file(&legacy_identity_file_path(dir));
                    }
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

/// Seals a composite-signed offline workspace admin entitlement receipt into `secrets` using the device identity.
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

/// Verifies that `secrets` holds a live session cookie and a valid composite-signed
/// (`Ed25519 + ML-DSA-87`) workspace admin entitlement receipt matching `account` for offline use.
/// Fails closed on any missing session cookie, missing receipt, or tampered receipt.
pub fn verify_stored_hq_entitlement(
    dir: &Path,
    secrets: &SecretStore,
    account: &EignaAccount,
) -> bool {
    if !account.approved {
        return false;
    }
    if secrets.eigna_session_cookie().is_none() {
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
    use crate::pq_vault::{identity_file_path, MemoryKeyStore};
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
    fn round_trips_encrypted_state_pqc_and_pq_sealed_vault_with_0600_permissions() {
        let dir = unique_temp_dir("roundtrip");
        let secret_chat_line = "TOP_SECRET_LOCAL_CHAT_PHRASE_94812";
        let persisted = PersistedAppState {
            schema_version: 2,
            user_name: "Alex".into(),
            company: "Alex's Workspace".into(),
            theme_mode: ThemeMode::Dark,
            ui_font: UiFontFamily::Geist,
            eigna_api_base: DEFAULT_EIGNA_API_BASE.into(),
            coworkers: vec![CoWorker {
                id: "cw-general".into(),
                name: "General Assistant".into(),
                role: "Everyday work".into(),
                status: "idle".into(),
                responsibilities: vec!["Clear, direct answers.".into()],
                ownerless: false,
                outfit_id: Some("b01".into()),
                custom_avatar_b64: None,
                system_prompt: Some("Be helpful and concise.".into()),
                model_id: Some("eigna-base".into()),
                harness_id: None,
                reasoning_effort: crate::engines::ReasoningEffort::High,
                speed_tier: crate::engines::SpeedTier::Standard,
                runtime_mode: SandboxRuntimeMode::LocalFree,
                cloud_vm_state: CloudVmPowerState::LocalOnly,
                host_device_id: None,
                is_orchestrator: true,
                pinned: true,
                voice_id: None,
                inherit_host_skills: true,
                auto_approve_permissions: true,
                parent_bot_id: None,
            }],
            conversations: vec![ConversationSummary {
                id: "conv-1".into(),
                title: "First chat".into(),
                coworker_id: "cw-general".into(),
                preview: secret_chat_line.into(),
                updated_at: "Now".into(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
                group_id: None,
            }],
            messages_by_conversation: HashMap::from([(
                "conv-1".into(),
                vec![ChatMessage {
                    id: "m-1".into(),
                    role: "user".into(),
                    content: secret_chat_line.into(),
                    timestamp: "Now".into(),
                    engine_label: None,
                    routing_receipt: None,
                    reasoning_content: Some("Weighing greeting options.".into()),
                    handoffs: Vec::new(),
                    sender_bot_id: None,
                    generated_media: None,
                    attached_image_paths: Vec::new(),
                    reply_to: None,
                }],
            )]),
            engine_accounts: Vec::new(),
            coworker_engine_bindings: Vec::new(),
            routines: Vec::new(),
            approvals: Vec::new(),
            plugins: Vec::new(),
            custom_mcp_plugins: Vec::new(),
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
            learn_from_external_harnesses: false,
            joined_memory_enabled: false,
            markets_mcp_url: DEFAULT_MARKETS_MCP_URL.into(),
            markets_mcp_url_customized: false,
            eigna_account: Some(EignaAccount {
                user_id: "usr-1".into(),
                email: "alex@acme.example".into(),
                name: Some("Alex".into()),
                role: "admin".into(),
                org_id: "org-acme".into(),
                org_slug: "acme".into(),
                org_name: "Acme Corp".into(),
                org_logo_url: None,
                company_id: Some("11111111-2222-3333-4444-555555555555".into()),
                approved: true,
                memberships: Vec::new(),
            }),
            account_owner_email: Some("alex@acme.example".into()),
            onboarding_completed: true,
            shared_vm_config: SharedVmConfig::default(),
            cloud_quota: QuotaState::default(),
            known_devices: Vec::new(),
            groups: Vec::new(),
            active_group_id: None,
            bot_sync_revision: 0,
            deleted_bot_ids: Vec::new(),
            deleted_group_ids: Vec::new(),
            deleted_routine_ids: Vec::new(),
            org_brand_theme: None,
            use_org_brand_theme: true,
            last_seen_feature_modal_version: None,
            hide_orchestrator_bot: false,
            remote_mobile_acp_enabled: false,
            language: "en".into(),
            sidebar_open: false,
            onboarding_focus: None,
        };

        save_state_to_dir(&dir, &persisted).unwrap();

        // Plaintext state.json must NOT be written; chat text must NEVER appear in state.pqc.json!
        assert!(!state_file_path(&dir).exists());
        assert!(state_pqc_file_path(&dir).exists());
        let state_pqc_raw = fs::read_to_string(state_pqc_file_path(&dir)).unwrap();
        assert!(state_pqc_raw.contains("eigna-envelope-v1"));
        assert!(!state_pqc_raw.contains(secret_chat_line));
        assert!(!state_pqc_raw.contains("alex@acme.example"));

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
        assert!(status.vault_key_in_keychain);
        assert!(!identity_file_path(&dir).exists());
        assert!(verify_stored_hq_entitlement(&dir, &loaded_secrets, acc_ref));
        assert_eq!(loaded_secrets.eigna_key(), Some("eigna_test_key_123"));
        assert_eq!(
            loaded_secrets.eigna_session_cookie(),
            Some("__Host-eigna=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(loaded_secrets.engine_key("eng-openai"), Some("sk-test-456"));

        // Even with an intact offline receipt, removing the session cookie MUST fail closed!
        let mut receipt_only_secrets = loaded_secrets.clone();
        receipt_only_secrets.set_eigna_session_cookie(None);
        assert!(receipt_only_secrets.entitlement_receipt().is_some());
        assert!(!verify_stored_hq_entitlement(
            &dir,
            &receipt_only_secrets,
            acc_ref
        ));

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
            let state_meta = fs::metadata(state_pqc_file_path(&dir)).unwrap();
            assert_eq!(state_meta.permissions().mode() & 0o777, 0o600);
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
        assert!(status.vault_key_in_keychain);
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
    fn migrates_legacy_plaintext_state_json_to_encrypted_state_pqc_and_deletes_plaintext() {
        let dir = unique_temp_dir("migrate-state-pqc");
        let legacy_secret_msg = "CONFIDENTIAL_BOARD_NOTES_XYZZY";
        let legacy_state = format!(
            r#"{{
                "schemaVersion": 2,
                "userName": "Alex",
                "company": "Eigna",
                "themeMode": "dark",
                "coworkers": [],
                "conversations": [{{
                    "id": "conv-1",
                    "title": "Board review",
                    "coworker_id": "cw-general",
                    "preview": "{legacy_secret_msg}",
                    "updated_at": "Now"
                }}],
                "messagesByConversation": {{
                    "conv-1": [{{
                        "id": "m-1",
                        "role": "user",
                        "content": "{legacy_secret_msg}",
                        "timestamp": "Now"
                    }}]
                }},
                "engineAccounts": [],
                "coworkerEngineBindings": [],
                "routines": [],
                "selectedCoworkerId": "cw-general",
                "selectedConversationId": "conv-1"
            }}"#
        );
        fs::write(state_file_path(&dir), &legacy_state).unwrap();
        assert!(state_file_path(&dir).exists());
        assert!(!state_pqc_file_path(&dir).exists());

        let store = MemoryKeyStore::new();
        let loaded = load_state_from_dir_with_store(&dir, &store)
            .expect("legacy state.json should migrate cleanly");
        assert_eq!(loaded.ui_font, UiFontFamily::System);
        // Opt-in default: legacy state without learnFromExternalHarnesses MUST default to false.
        assert!(!loaded.learn_from_external_harnesses);
        assert_eq!(
            loaded.messages_by_conversation["conv-1"][0].content,
            legacy_secret_msg
        );

        // Plaintext state.json must be deleted and state.pqc.json must contain zero plaintext chat.
        assert!(!state_file_path(&dir).exists());
        assert!(state_pqc_file_path(&dir).exists());
        let pqc_raw = fs::read_to_string(state_pqc_file_path(&dir)).unwrap();
        assert!(pqc_raw.contains("eigna-envelope-v1"));
        assert!(!pqc_raw.contains(legacy_secret_msg));

        // Re-reading from encrypted state.pqc.json with the same keychain store restores exact chat.
        let reloaded = load_state_from_dir_with_store(&dir, &store).unwrap();
        assert_eq!(
            reloaded.messages_by_conversation["conv-1"][0].content,
            legacy_secret_msg
        );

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

    #[test]
    fn legacy_state_json_without_ui_font_defaults_to_system_and_opt_in_learning_false() {
        let dir = unique_temp_dir("legacy-font");
        let legacy_state = r#"{
            "schemaVersion": 2,
            "userName": "Alex",
            "company": "Eigna",
            "themeMode": "dark",
            "coworkers": [],
            "conversations": [],
            "engineAccounts": [],
            "coworkerEngineBindings": [],
            "routines": [],
            "selectedCoworkerId": "cw-general",
            "selectedConversationId": "conv-1"
        }"#;
        fs::write(state_file_path(&dir), legacy_state).unwrap();
        let loaded = load_state_from_dir(&dir).expect("legacy state.json should deserialize");
        assert_eq!(loaded.ui_font, UiFontFamily::System);
        assert!(!loaded.learn_from_external_harnesses);
        assert!(state_pqc_file_path(&dir).exists());
        assert!(!state_file_path(&dir).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_bot_workspace_dir_deletes_bot_folder_and_blocks_traversal_and_orchestrator() {
        let fake_home = unique_temp_dir("bot-ws-cleanup");
        let ws = bot_workspace_dir_in(&fake_home, "cw-forged-video").unwrap();
        fs::create_dir_all(&ws).unwrap();
        fs::write(ws.join("draft.txt"), b"hello").unwrap();

        let alt_ws = fake_home
            .join(".config")
            .join("eigna-bots")
            .join("workspaces")
            .join("cw-forged-video");
        fs::create_dir_all(&alt_ws).unwrap();
        fs::write(alt_ws.join("clip.mp4"), b"data").unwrap();

        // Unrelated sibling state file must remain untouched.
        let pqc_marker = fake_home
            .join(".config")
            .join("eigna-bots")
            .join("state.pqc.json");
        fs::write(&pqc_marker, b"keep-me").unwrap();

        assert!(remove_bot_workspace_dir_in(&fake_home, "cw-forged-video").unwrap());
        assert!(!ws.exists());
        assert!(!alt_ws.exists());
        assert!(pqc_marker.exists());

        // Idempotent when already absent.
        assert!(!remove_bot_workspace_dir_in(&fake_home, "cw-forged-video").unwrap());

        // Refuses path traversal and Orchestrator Bot.
        assert!(remove_bot_workspace_dir_in(&fake_home, "../eigna-bots").is_err());
        assert!(remove_bot_workspace_dir_in(&fake_home, "cw-general").is_err());

        let _ = fs::remove_dir_all(&fake_home);
    }

    #[test]
    fn pq_vault_round_trips_plugin_secrets_with_zero_plaintext_leakage() {
        let dir = unique_temp_dir("plugin-secrets-vault");
        let mut secrets = SecretStore::default();
        secrets.set_plugin_secret(
            "gmail",
            PluginSecretRecord {
                oauth_client_id: Some("12345.apps.googleusercontent.com".into()),
                oauth_client_secret: Some("GOCSPX-top-secret-client".into()),
                access_token: Some("ya29.a0AfB_real_access_token_xyz".into()),
                refresh_token: Some("1//0g_real_refresh_token_abc".into()),
                expires_at_epoch_secs: Some(1_900_000_000),
                account_label: Some("alex@acme.example".into()),
                account_email: Some("alex@acme.example".into()),
                api_token: None,
                scope: None,
                auth_source: None,
                custom_headers: HashMap::new(),
            },
        );
        secrets.set_plugin_secret(
            "github",
            PluginSecretRecord {
                api_token: Some("ghp_secret_github_token_999".into()),
                account_label: Some("alexrivera".into()),
                ..Default::default()
            },
        );

        save_secrets_to_dir(&dir, &secrets).unwrap();

        let vault_raw = fs::read_to_string(pq_vault_file_path(&dir)).unwrap();
        assert!(vault_raw.contains("eigna-envelope-v1"));
        assert!(!vault_raw.contains("GOCSPX-top-secret-client"));
        assert!(!vault_raw.contains("ya29.a0AfB_real_access_token_xyz"));
        assert!(!vault_raw.contains("1//0g_real_refresh_token_abc"));
        assert!(!vault_raw.contains("ghp_secret_github_token_999"));

        let loaded = load_secrets_from_dir(&dir);
        assert!(loaded.has_plugin_credentials("gmail"));
        assert!(loaded.has_plugin_credentials("github"));
        assert!(!loaded.has_plugin_credentials("stripe"));
        let gmail = loaded.plugin_secret("gmail").unwrap();
        assert_eq!(gmail.account_display(), Some("alex@acme.example"));
        assert_eq!(
            gmail.refresh_token.as_deref(),
            Some("1//0g_real_refresh_token_abc")
        );

        // Removing credentials wipes plugin secret cleanly.
        let mut wiped = loaded;
        wiped.remove_plugin_secret("gmail");
        save_secrets_to_dir(&dir, &wiped).unwrap();
        let reloaded = load_secrets_from_dir(&dir);
        assert!(!reloaded.has_plugin_credentials("gmail"));
        assert!(reloaded.has_plugin_credentials("github"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn user_vault_secrets_validate_keys_round_trip_in_pq_vault_and_never_leak_into_state_pqc() {
        assert_eq!(
            validate_vault_secret_key(" stripe-api key ").unwrap(),
            "STRIPE_API_KEY"
        );
        assert_eq!(validate_vault_secret_key("_FOO_2").unwrap(), "_FOO_2");
        assert!(validate_vault_secret_key("").is_err());
        assert!(validate_vault_secret_key("9BAD").is_err());
        assert!(validate_vault_secret_key("BAD$KEY").is_err());
        assert!(validate_vault_secret_key(&"A".repeat(65)).is_err());
        assert!(validate_vault_secret_value("").is_err());
        assert!(validate_vault_secret_value(&"x".repeat(MAX_USER_VAULT_VALUE_BYTES + 1)).is_err());

        let dir = unique_temp_dir("user-vault-secrets");
        let mut secrets = SecretStore::default();
        let stripe_val = "sk_live_SUPER_SECRET_VAULT_VALUE_8812";
        assert_eq!(
            secrets
                .set_user_vault_secret("stripe_api_key", stripe_val.into())
                .unwrap(),
            "STRIPE_API_KEY"
        );
        assert_eq!(
            secrets
                .set_user_vault_secret("GITHUB_TOKEN", "ghp_vault_secret_9921".into())
                .unwrap(),
            "GITHUB_TOKEN"
        );
        save_secrets_to_dir(&dir, &secrets).unwrap();

        let vault_raw = fs::read_to_string(pq_vault_file_path(&dir)).unwrap();
        assert!(vault_raw.contains("eigna-envelope-v1"));
        assert!(!vault_raw.contains(stripe_val));
        assert!(!vault_raw.contains("ghp_vault_secret_9921"));

        let loaded = load_secrets_from_dir(&dir);
        assert_eq!(loaded.user_vault_secrets().len(), 2);
        assert_eq!(
            loaded
                .user_vault_secrets()
                .get("STRIPE_API_KEY")
                .map(String::as_str),
            Some(stripe_val)
        );

        // Enforce 64-secret cap on fresh inserts while allowing updating an existing key.
        let mut capped = SecretStore::default();
        for i in 0..MAX_USER_VAULT_SECRETS {
            capped
                .set_user_vault_secret(&format!("KEY_{i}"), "val".into())
                .unwrap();
        }
        assert!(capped
            .set_user_vault_secret("KEY_OVERFLOW", "val".into())
            .is_err());
        assert!(capped
            .set_user_vault_secret("KEY_0", "updated".into())
            .is_ok());

        // PersistedAppState has zero user_vault_secrets fields.
        let state_json = serde_json::to_string(&PersistedAppState {
            schema_version: 2,
            user_name: "Alex".into(),
            company: "Acme".into(),
            theme_mode: ThemeMode::Dark,
            ui_font: UiFontFamily::System,
            eigna_api_base: DEFAULT_EIGNA_API_BASE.into(),
            coworkers: Vec::new(),
            conversations: Vec::new(),
            messages_by_conversation: HashMap::new(),
            engine_accounts: Vec::new(),
            coworker_engine_bindings: Vec::new(),
            routines: Vec::new(),
            approvals: Vec::new(),
            plugins: Vec::new(),
            custom_mcp_plugins: Vec::new(),
            models: Vec::new(),
            auto_learning_items: Vec::new(),
            helpful_message_ids: Vec::new(),
            selected_coworker_id: "cw-general".into(),
            selected_conversation_id: "conv-1".into(),
            selected_model_id: None,
            show_plugins_notice: false,
            eigna_only_mode: false,
            auto_router_enabled: true,
            learn_from_external_harnesses: false,
            joined_memory_enabled: false,
            markets_mcp_url: DEFAULT_MARKETS_MCP_URL.into(),
            markets_mcp_url_customized: false,
            eigna_account: None,
            account_owner_email: None,
            onboarding_completed: true,
            shared_vm_config: SharedVmConfig::default(),
            cloud_quota: QuotaState::default(),
            known_devices: Vec::new(),
            groups: Vec::new(),
            active_group_id: None,
            bot_sync_revision: 0,
            deleted_bot_ids: Vec::new(),
            deleted_group_ids: Vec::new(),
            deleted_routine_ids: Vec::new(),
            org_brand_theme: None,
            use_org_brand_theme: true,
            last_seen_feature_modal_version: None,
            hide_orchestrator_bot: false,
            remote_mobile_acp_enabled: false,
            language: "en".into(),
            sidebar_open: false,
            onboarding_focus: None,
        })
        .unwrap();
        assert!(!state_json.contains("userVaultSecrets"));
        assert!(!state_json.contains(stripe_val));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_bot_workspace_files_deletes_contents_preserves_root_and_never_touches_siblings() {
        let fake_home = unique_temp_dir("clear-ws-files");
        let ws = bot_workspace_dir_in(&fake_home, "cw-forged-alpha").unwrap();
        let nested = ws.join("sub").join("deep");
        fs::create_dir_all(&nested).unwrap();
        fs::write(ws.join("draft.txt"), b"hello").unwrap();
        fs::write(nested.join("artifact.json"), b"{}").unwrap();

        let sibling_ws = bot_workspace_dir_in(&fake_home, "cw-forged-beta").unwrap();
        fs::create_dir_all(&sibling_ws).unwrap();
        let sibling_file = sibling_ws.join("keep.txt");
        fs::write(&sibling_file, b"untouched").unwrap();

        let removed = clear_bot_workspace_files_in(&fake_home, "cw-forged-alpha").unwrap();
        assert_eq!(removed, 2);
        // Workspace root itself MUST still exist and be empty.
        assert!(ws.exists() && ws.is_dir());
        assert_eq!(fs::read_dir(&ws).unwrap().count(), 0);
        // Sibling bot workspace MUST remain 100% untouched.
        assert_eq!(fs::read(&sibling_file).unwrap(), b"untouched");

        // Orchestrator Bot workspace files can also be cleared safely.
        let orch_ws = bot_workspace_dir_in(&fake_home, "cw-general").unwrap();
        fs::create_dir_all(&orch_ws).unwrap();
        fs::write(orch_ws.join("temp.log"), b"log").unwrap();
        assert_eq!(
            clear_bot_workspace_files_in(&fake_home, "cw-general").unwrap(),
            1
        );
        assert!(orch_ws.exists());

        // Path traversal is strictly refused.
        assert!(clear_bot_workspace_files_in(&fake_home, "../eigna-bots").is_err());

        let _ = fs::remove_dir_all(&fake_home);
    }

    #[test]
    fn pq_vault_stores_and_resolves_multiple_labeled_gmail_accounts_independently() {
        let dir = unique_temp_dir("multi-account-gmail-vault");
        let mut secrets = SecretStore::default();
        let k1 = secrets.set_plugin_account_secret(
            "gmail",
            Some("personal"),
            PluginSecretRecord {
                access_token: Some("ya29.personal_secret_token".into()),
                refresh_token: Some("1//personal_ref".into()),
                account_label: Some("personal".into()),
                account_email: Some("alex@gmail.example".into()),
                auth_source: Some("eigna_oauth".into()),
                ..Default::default()
            },
        );
        let k2 = secrets.set_plugin_account_secret(
            "gmail",
            Some("eigna"),
            PluginSecretRecord {
                access_token: Some("ya29.eigna_secret_token".into()),
                refresh_token: Some("1//eigna_ref".into()),
                account_label: Some("eigna".into()),
                account_email: Some("alex@acme.example".into()),
                auth_source: Some("eigna_oauth".into()),
                ..Default::default()
            },
        );
        let k3 = secrets.set_plugin_account_secret(
            "gmail",
            Some("studio"),
            PluginSecretRecord {
                access_token: Some("ya29.studio_secret_token".into()),
                refresh_token: Some("1//0x_ref".into()),
                account_label: Some("studio".into()),
                account_email: Some("studio@acme.example".into()),
                auth_source: Some("eigna_oauth".into()),
                ..Default::default()
            },
        );
        assert_eq!(k1, "gmail::personal");
        assert_eq!(k2, "gmail::eigna");
        assert_eq!(k3, "gmail::studio");

        save_secrets_to_dir(&dir, &secrets).unwrap();
        let loaded = load_secrets_from_dir(&dir);
        assert!(loaded.has_plugin_credentials("gmail"));
        assert_eq!(loaded.plugin_accounts("gmail").len(), 3);

        let (rk, rec) = loaded
            .resolve_plugin_account("gmail", Some("eigna"))
            .unwrap();
        assert_eq!(rk, "gmail::eigna");
        assert_eq!(rec.access_token.as_deref(), Some("ya29.eigna_secret_token"));

        let (_, by_email) = loaded
            .resolve_plugin_account("gmail", Some("studio@acme.example"))
            .unwrap();
        assert_eq!(
            by_email.access_token.as_deref(),
            Some("ya29.studio_secret_token")
        );

        let mut removed = loaded.clone();
        removed.remove_plugin_account_key(&k2);
        assert_eq!(removed.plugin_accounts("gmail").len(), 2);
        assert!(removed
            .resolve_plugin_account("gmail", Some("eigna"))
            .is_none());
        assert!(removed
            .resolve_plugin_account("gmail", Some("personal"))
            .is_some());

        let _ = fs::remove_dir_all(&dir);
    }
}
