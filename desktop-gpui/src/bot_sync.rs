//! Zero-Knowledge Encrypted Cross-Device Bot & Group Sync (`/v1/bots/sync`).
//!
//! Encrypts sanitized workspace Bots, Groups, non-secret Eigna model bindings, and scrubbed
//! conversation titles/summaries client-side into binary AEAD ciphertext (`EGS1 || nonce || ct`)
//! before touching `https://api.eigna.ai`. Never uploads API keys, session cookies, vault
//! secrets, raw message histories, or local filesystem paths.

use crate::api::{BotGroup, CoWorker, ConversationSummary};
use crate::cloud_vms::{
    build_cloud_gateway_headers, CloudGatewayAuth, CloudHttpRequest, CloudHttpTransport,
    ReqwestCloudTransport,
};
use crate::engines::AgentEngineBinding;
use crate::state::{AppState, EIGNA_ACCOUNT_ENGINE_ID};
use aws_lc_rs::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use aws_lc_rs::hkdf::{KeyType, Salt, HKDF_SHA384};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub const BOT_SYNC_PATH: &str = "/v1/bots/sync";
pub const BOT_SYNC_SCHEMA_V1: &str = "eigna_bots_sync_v1";
pub const BOT_SYNC_MAGIC: &[u8; 4] = b"EGS1";
pub const BOT_SYNC_NONCE_LEN: usize = 12;
pub const BOT_SYNC_KDF_SALT: &[u8] = b"eigna.bots.sync.v1.aead";
pub const BOT_SYNC_MAX_CONFLICT_RETRIES: usize = 2;

struct Aes256KeyLen;

impl KeyType for Aes256KeyLen {
    fn len(&self) -> usize {
        32
    }
}

/// Sanitized conversation header synced across devices (zero raw messages, secrets, or local paths).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncedConversationSummary {
    pub id: String,
    pub title: String,
    pub coworker_id: String,
    #[serde(default)]
    pub preview: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
}

/// Strictly sanitized cross-device Bot & Group snapshot sealed in AES-256-GCM before upload.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BotSyncSnapshot {
    pub schema_version: String,
    #[serde(default)]
    pub exported_at_epoch: u64,
    #[serde(default)]
    pub coworkers: Vec<CoWorker>,
    #[serde(default)]
    pub groups: Vec<BotGroup>,
    #[serde(default)]
    pub coworker_engine_bindings: Vec<AgentEngineBinding>,
    #[serde(default)]
    pub conversations: Vec<SyncedConversationSummary>,
    #[serde(default)]
    pub deleted_bot_ids: Vec<String>,
    #[serde(default)]
    pub deleted_group_ids: Vec<String>,
}

fn current_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Scrubs local disk paths (`/...`, `~/...`, `C:\...`) and caps length before syncing previews.
fn scrub_local_paths(raw: &str, max_chars: usize) -> String {
    let mut tokens: Vec<&str> = Vec::new();
    for tok in raw.split_whitespace() {
        let is_unix_path = tok.starts_with("/Users/")
            || tok.starts_with("/home/")
            || tok.starts_with("/var/")
            || tok.starts_with("/tmp/")
            || tok.starts_with("~/");
        let is_win_path = tok.len() >= 3
            && tok.as_bytes()[0].is_ascii_alphabetic()
            && tok.as_bytes()[1] == b':'
            && matches!(tok.as_bytes()[2], b'\\' | b'/');
        if is_unix_path || is_win_path {
            tokens.push("[local-file]");
        } else {
            tokens.push(tok);
        }
    }
    let joined = tokens.join(" ");
    if joined.chars().count() > max_chars {
        let head: String = joined.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    } else {
        joined
    }
}

fn sanitize_synced_binding(binding: &AgentEngineBinding) -> Option<AgentEngineBinding> {
    // Only sync non-secret Eigna model bindings (or pure reasoning/speed settings); never sync
    // device-local third-party engine account IDs or API keys.
    let eigna_engine_id = match binding.engine_account_id.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(id) if id == EIGNA_ACCOUNT_ENGINE_ID => Some(EIGNA_ACCOUNT_ENGINE_ID.to_string()),
        Some(_) => return None,
    };
    Some(AgentEngineBinding {
        agent_id: binding.agent_id.clone(),
        engine_account_id: eigna_engine_id,
        model_override: binding
            .model_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        reasoning_effort: binding.reasoning_effort,
        speed_tier: binding.speed_tier,
        updated_at: binding.updated_at.clone(),
    })
}

fn sanitize_synced_coworker(cw: &CoWorker) -> CoWorker {
    let mut clean = cw.clone();
    // Never carry transient "working" execution state across devices.
    if clean.status == "working" {
        clean.status = "idle".to_string();
    }
    clean
}

impl BotSyncSnapshot {
    /// Captures a strictly sanitized zero-secret snapshot of Bots, Groups, Eigna model pins,
    /// and conversation headers from local `AppState`.
    pub fn from_state(state: &AppState) -> Self {
        let coworkers = state
            .coworkers
            .iter()
            .map(sanitize_synced_coworker)
            .collect();
        let groups = state.groups.clone();
        let coworker_engine_bindings = state
            .coworker_engine_bindings
            .iter()
            .filter_map(sanitize_synced_binding)
            .collect();
        let conversations = state
            .conversations
            .iter()
            .take(64)
            .map(|c| SyncedConversationSummary {
                id: c.id.clone(),
                title: scrub_local_paths(&c.title, 120),
                coworker_id: c.coworker_id.clone(),
                preview: scrub_local_paths(&c.preview, 140),
                updated_at: c.updated_at.clone(),
                group_id: c.group_id.clone(),
            })
            .collect();
        let mut deleted_bot_ids: Vec<String> = state
            .deleted_bot_ids
            .iter()
            .filter(|id| id.as_str() != "cw-general")
            .cloned()
            .collect();
        deleted_bot_ids.sort();
        deleted_bot_ids.dedup();
        let mut deleted_group_ids: Vec<String> = state.deleted_group_ids.clone();
        deleted_group_ids.sort();
        deleted_group_ids.dedup();

        Self {
            schema_version: BOT_SYNC_SCHEMA_V1.to_string(),
            exported_at_epoch: current_epoch_secs(),
            coworkers,
            groups,
            coworker_engine_bindings,
            conversations,
            deleted_bot_ids,
            deleted_group_ids,
        }
    }

    /// Structural equivalence ignoring `exported_at_epoch`, used to avoid redundant uploads.
    pub fn semantically_equal(&self, other: &Self) -> bool {
        self.coworkers == other.coworkers
            && self.groups == other.groups
            && self.coworker_engine_bindings == other.coworker_engine_bindings
            && self.deleted_bot_ids == other.deleted_bot_ids
            && self.deleted_group_ids == other.deleted_group_ids
    }
}

fn normalize_sync_identity(org_id: &str, email: &str) -> Result<(String, String), String> {
    let org_norm = org_id.trim().to_ascii_lowercase();
    let email_norm = email.trim().to_ascii_lowercase();
    if org_norm.is_empty() || email_norm.is_empty() {
        return Err("Bot sync requires both signed-in org_id and account email.".to_string());
    }
    Ok((org_norm, email_norm))
}

fn bot_sync_aad(org_norm: &str, email_norm: &str) -> Vec<u8> {
    format!("eigna-bots-sync-v1:{org_norm}:{email_norm}").into_bytes()
}

/// Deterministically derives the 32-byte AES-256-GCM key via HKDF-SHA384 over
/// `(org_id.to_lowercase(), email.to_lowercase())` with fixed domain salt
/// `b"eigna.bots.sync.v1.aead"`.
// ponytail: deterministic account-scoped HKDF key for zero-friction cross-device symmetry;
// upgrade to WebAuthn Passkey PRF / iCloud Keychain hardware root once Passkey sync ships.
pub fn derive_bot_sync_key(org_id: &str, email: &str) -> Result<[u8; 32], String> {
    let (org_norm, email_norm) = normalize_sync_identity(org_id, email)?;
    let salt = Salt::new(HKDF_SHA384, BOT_SYNC_KDF_SALT);
    let mut ikm = Vec::with_capacity(org_norm.len() + 1 + email_norm.len());
    ikm.extend_from_slice(org_norm.as_bytes());
    ikm.push(0x00);
    ikm.extend_from_slice(email_norm.as_bytes());
    let prk = salt.extract(&ikm);
    let info: [&[u8]; 3] = [
        b"eigna.bots.sync.v1.key",
        org_norm.as_bytes(),
        email_norm.as_bytes(),
    ];
    let okm = prk
        .expand(&info, Aes256KeyLen)
        .map_err(|_| "HKDF-SHA384 key derivation failed.".to_string())?;
    let mut key = [0u8; 32];
    okm.fill(&mut key)
        .map_err(|_| "HKDF-SHA384 key fill failed.".to_string())?;
    Ok(key)
}

/// Seals `snapshot` into base64-encoded binary AEAD ciphertext
/// (`b"EGS1" || nonce[12] || aes_256_gcm_ciphertext_with_tag`).
pub fn seal_bot_sync_snapshot(
    org_id: &str,
    email: &str,
    snapshot: &BotSyncSnapshot,
) -> Result<String, String> {
    let (org_norm, email_norm) = normalize_sync_identity(org_id, email)?;
    let key_bytes = derive_bot_sync_key(&org_norm, &email_norm)?;
    let aad_bytes = bot_sync_aad(&org_norm, &email_norm);

    let mut plaintext = serde_json::to_vec(snapshot)
        .map_err(|e| format!("Failed serializing bot sync snapshot: {e}"))?;

    let rng = SystemRandom::new();
    let mut nonce_bytes = [0u8; BOT_SYNC_NONCE_LEN];
    rng.fill(&mut nonce_bytes)
        .map_err(|_| "OS CSPRNG failed generating bot sync nonce.".to_string())?;

    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| "Failed initializing AES-256-GCM key.".to_string())?;
    let key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    key.seal_in_place_append_tag(nonce, Aad::from(&aad_bytes), &mut plaintext)
        .map_err(|_| "AES-256-GCM encryption failed.".to_string())?;

    let mut wire = Vec::with_capacity(BOT_SYNC_MAGIC.len() + BOT_SYNC_NONCE_LEN + plaintext.len());
    wire.extend_from_slice(BOT_SYNC_MAGIC);
    wire.extend_from_slice(&nonce_bytes);
    wire.extend_from_slice(&plaintext);
    Ok(B64.encode(wire))
}

/// Decrypts and authenticates a base64-encoded `EGS1` bot sync ciphertext blob.
pub fn open_bot_sync_snapshot(
    org_id: &str,
    email: &str,
    ciphertext_b64: &str,
) -> Result<BotSyncSnapshot, String> {
    let (org_norm, email_norm) = normalize_sync_identity(org_id, email)?;
    let wire = B64
        .decode(ciphertext_b64.trim())
        .map_err(|e| format!("Invalid base64 bot sync ciphertext: {e}"))?;
    let min_len = BOT_SYNC_MAGIC.len() + BOT_SYNC_NONCE_LEN + AES_256_GCM.tag_len();
    if wire.len() < min_len {
        return Err("Bot sync ciphertext is truncated.".to_string());
    }
    if &wire[..BOT_SYNC_MAGIC.len()] != BOT_SYNC_MAGIC {
        return Err("Unsupported bot sync ciphertext header.".to_string());
    }

    let key_bytes = derive_bot_sync_key(&org_norm, &email_norm)?;
    let aad_bytes = bot_sync_aad(&org_norm, &email_norm);
    let mut nonce_bytes = [0u8; BOT_SYNC_NONCE_LEN];
    nonce_bytes
        .copy_from_slice(&wire[BOT_SYNC_MAGIC.len()..BOT_SYNC_MAGIC.len() + BOT_SYNC_NONCE_LEN]);

    let mut ciphertext = wire[BOT_SYNC_MAGIC.len() + BOT_SYNC_NONCE_LEN..].to_vec();
    let unbound = UnboundKey::new(&AES_256_GCM, &key_bytes)
        .map_err(|_| "Failed initializing AES-256-GCM key.".to_string())?;
    let key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let plaintext = key
        .open_in_place(nonce, Aad::from(&aad_bytes), &mut ciphertext)
        .map_err(|_| "Failed authenticating/decrypting bot sync snapshot.".to_string())?;

    serde_json::from_slice(plaintext)
        .map_err(|e| format!("Invalid JSON inside decrypted bot sync snapshot: {e}"))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BotSyncMergeReport {
    pub added_bots: usize,
    pub updated_bots: usize,
    pub removed_bots: usize,
    pub added_groups: usize,
    pub updated_groups: usize,
    pub removed_groups: usize,
    pub local_has_extra_changes: bool,
}

impl BotSyncMergeReport {
    pub fn any_local_state_change(&self) -> bool {
        self.added_bots > 0
            || self.updated_bots > 0
            || self.removed_bots > 0
            || self.added_groups > 0
            || self.updated_groups > 0
            || self.removed_groups > 0
    }
}

/// Union-merges two `BotSyncSnapshot`s cleanly without dropping Bots/Groups from either device.
/// When `prefer_primary_on_conflict` is `true`, `primary` metadata wins on matching IDs (used
/// when resolving a `409 Conflict` after a local edit); when `false`, `secondary` metadata wins
/// on matching IDs (used when pulling newer remote updates onto a quieter device).
pub fn merge_bot_sync_snapshots(
    primary: &BotSyncSnapshot,
    secondary: &BotSyncSnapshot,
    prefer_primary_on_conflict: bool,
) -> BotSyncSnapshot {
    let mut deleted_bots: HashSet<String> = primary
        .deleted_bot_ids
        .iter()
        .chain(secondary.deleted_bot_ids.iter())
        .filter(|id| id.as_str() != "cw-general")
        .cloned()
        .collect();
    let deleted_groups: HashSet<String> = primary
        .deleted_group_ids
        .iter()
        .chain(secondary.deleted_group_ids.iter())
        .cloned()
        .collect();
    // Never delete the built-in primary orchestrator Bot.
    deleted_bots.remove("cw-general");

    let mut merged_bots: Vec<CoWorker> = Vec::new();
    let mut bot_index: HashMap<String, usize> = HashMap::new();

    for cw in &primary.coworkers {
        if deleted_bots.contains(&cw.id) {
            continue;
        }
        bot_index.insert(cw.id.clone(), merged_bots.len());
        merged_bots.push(sanitize_synced_coworker(cw));
    }
    for cw in &secondary.coworkers {
        if deleted_bots.contains(&cw.id) {
            continue;
        }
        if let Some(&idx) = bot_index.get(&cw.id) {
            if !prefer_primary_on_conflict {
                merged_bots[idx] = sanitize_synced_coworker(cw);
            }
        } else {
            bot_index.insert(cw.id.clone(), merged_bots.len());
            merged_bots.push(sanitize_synced_coworker(cw));
        }
    }

    let mut merged_groups: Vec<BotGroup> = Vec::new();
    let mut group_index: HashMap<String, usize> = HashMap::new();
    for g in &primary.groups {
        if deleted_groups.contains(&g.id) {
            continue;
        }
        group_index.insert(g.id.clone(), merged_groups.len());
        merged_groups.push(g.clone());
    }
    for g in &secondary.groups {
        if deleted_groups.contains(&g.id) {
            continue;
        }
        if let Some(&idx) = group_index.get(&g.id) {
            if !prefer_primary_on_conflict {
                merged_groups[idx] = g.clone();
            }
        } else {
            group_index.insert(g.id.clone(), merged_groups.len());
            merged_groups.push(g.clone());
        }
    }

    let mut merged_bindings: Vec<AgentEngineBinding> = Vec::new();
    let mut binding_index: HashMap<String, usize> = HashMap::new();
    for b in &primary.coworker_engine_bindings {
        if deleted_bots.contains(&b.agent_id) {
            continue;
        }
        if let Some(clean) = sanitize_synced_binding(b) {
            binding_index.insert(clean.agent_id.clone(), merged_bindings.len());
            merged_bindings.push(clean);
        }
    }
    for b in &secondary.coworker_engine_bindings {
        if deleted_bots.contains(&b.agent_id) {
            continue;
        }
        if let Some(clean) = sanitize_synced_binding(b) {
            if let Some(&idx) = binding_index.get(&clean.agent_id) {
                if !prefer_primary_on_conflict {
                    merged_bindings[idx] = clean;
                }
            } else {
                binding_index.insert(clean.agent_id.clone(), merged_bindings.len());
                merged_bindings.push(clean);
            }
        }
    }

    let mut merged_convs: Vec<SyncedConversationSummary> = Vec::new();
    let mut conv_ids: HashSet<String> = HashSet::new();
    for c in primary
        .conversations
        .iter()
        .chain(secondary.conversations.iter())
    {
        if deleted_bots.contains(&c.coworker_id) {
            continue;
        }
        if let Some(ref gid) = c.group_id {
            if deleted_groups.contains(gid) {
                continue;
            }
        }
        if conv_ids.insert(c.id.clone()) {
            merged_convs.push(c.clone());
        }
        if merged_convs.len() >= 64 {
            break;
        }
    }

    let mut del_bots_vec: Vec<String> = deleted_bots.into_iter().collect();
    del_bots_vec.sort();
    let mut del_groups_vec: Vec<String> = deleted_groups.into_iter().collect();
    del_groups_vec.sort();

    BotSyncSnapshot {
        schema_version: BOT_SYNC_SCHEMA_V1.to_string(),
        exported_at_epoch: current_epoch_secs(),
        coworkers: merged_bots,
        groups: merged_groups,
        coworker_engine_bindings: merged_bindings,
        conversations: merged_convs,
        deleted_bot_ids: del_bots_vec,
        deleted_group_ids: del_groups_vec,
    }
}

/// Deterministically merges a decrypted remote [`BotSyncSnapshot`] into local [`AppState`].
///
/// Guarantees:
/// - Union of local + remote Bots and Groups (for example MacBook Air with only `Eigna` gains
///   MacBook Pro's `Video maker` automatically).
/// - Preserves ALL local conversations and message histories on existing Bots.
/// - Updates metadata (`name`, `role`, `responsibilities`, `system_prompt`, `pinned`,
///   `runtime_mode`, `model_id`, Eigna model bindings) on existing Bots cleanly.
pub fn merge_synced_bots_snapshot(
    state: &mut AppState,
    remote: &BotSyncSnapshot,
) -> BotSyncMergeReport {
    let mut report = BotSyncMergeReport::default();

    let local_before = BotSyncSnapshot::from_state(state);
    let remote_deleted_bots: HashSet<&str> = remote
        .deleted_bot_ids
        .iter()
        .map(String::as_str)
        .filter(|id| *id != "cw-general")
        .collect();
    let local_deleted_bots: HashSet<String> = state
        .deleted_bot_ids
        .iter()
        .filter(|id| id.as_str() != "cw-general")
        .cloned()
        .collect();
    let remote_deleted_groups: HashSet<&str> = remote
        .deleted_group_ids
        .iter()
        .map(String::as_str)
        .collect();
    let local_deleted_groups: HashSet<String> = state.deleted_group_ids.iter().cloned().collect();

    // Propagate remote tombstones onto local Bots/Groups (never removing cw-general).
    let before_bot_len = state.coworkers.len();
    state
        .coworkers
        .retain(|cw| cw.id == "cw-general" || !remote_deleted_bots.contains(cw.id.as_str()));
    report.removed_bots = before_bot_len.saturating_sub(state.coworkers.len());

    let before_group_len = state.groups.len();
    state
        .groups
        .retain(|g| !remote_deleted_groups.contains(g.id.as_str()));
    report.removed_groups = before_group_len.saturating_sub(state.groups.len());

    for id in &remote.deleted_bot_ids {
        if id != "cw-general" && !state.deleted_bot_ids.contains(id) {
            state.deleted_bot_ids.push(id.clone());
        }
    }
    for id in &remote.deleted_group_ids {
        if !state.deleted_group_ids.contains(id) {
            state.deleted_group_ids.push(id.clone());
        }
    }

    // Union-merge Bots by id.
    for remote_cw in &remote.coworkers {
        if local_deleted_bots.contains(&remote_cw.id)
            || remote_deleted_bots.contains(remote_cw.id.as_str())
        {
            continue;
        }
        if let Some(local_cw) = state.coworkers.iter_mut().find(|c| c.id == remote_cw.id) {
            let mut changed = false;
            if local_cw.name != remote_cw.name {
                local_cw.name = remote_cw.name.clone();
                changed = true;
            }
            if local_cw.role != remote_cw.role {
                local_cw.role = remote_cw.role.clone();
                changed = true;
            }
            if local_cw.responsibilities != remote_cw.responsibilities {
                local_cw.responsibilities = remote_cw.responsibilities.clone();
                changed = true;
            }
            if local_cw.outfit_id != remote_cw.outfit_id {
                local_cw.outfit_id = remote_cw.outfit_id.clone();
                changed = true;
            }
            if local_cw.system_prompt != remote_cw.system_prompt {
                local_cw.system_prompt = remote_cw.system_prompt.clone();
                changed = true;
            }
            if local_cw.model_id != remote_cw.model_id {
                local_cw.model_id = remote_cw.model_id.clone();
                changed = true;
            }
            if local_cw.harness_id != remote_cw.harness_id {
                local_cw.harness_id = remote_cw.harness_id.clone();
                changed = true;
            }
            if local_cw.reasoning_effort != remote_cw.reasoning_effort {
                local_cw.reasoning_effort = remote_cw.reasoning_effort;
                changed = true;
            }
            if local_cw.speed_tier != remote_cw.speed_tier {
                local_cw.speed_tier = remote_cw.speed_tier;
                changed = true;
            }
            if local_cw.runtime_mode != remote_cw.runtime_mode {
                local_cw.runtime_mode = remote_cw.runtime_mode;
                local_cw.cloud_vm_state = remote_cw.cloud_vm_state;
                changed = true;
            }
            if local_cw.pinned != remote_cw.pinned {
                local_cw.pinned = remote_cw.pinned;
                changed = true;
            }
            if changed {
                report.updated_bots += 1;
            }
        } else {
            let new_cw = sanitize_synced_coworker(remote_cw);
            let new_bot_id = new_cw.id.clone();
            state.coworkers.push(new_cw);
            report.added_bots += 1;

            // Ensure newly synced Bot has at least one conversation entry so clicking it opens cleanly.
            let has_conv = state
                .conversations
                .iter()
                .any(|c| c.coworker_id == new_bot_id && c.group_id.is_none());
            if !has_conv {
                if let Some(rc) = remote
                    .conversations
                    .iter()
                    .find(|c| c.coworker_id == new_bot_id && c.group_id.is_none())
                {
                    let conv_id = if state.conversations.iter().any(|c| c.id == rc.id) {
                        format!("{}-synced", rc.id)
                    } else {
                        rc.id.clone()
                    };
                    state.conversations.push(ConversationSummary {
                        id: conv_id.clone(),
                        title: rc.title.clone(),
                        coworker_id: new_bot_id,
                        preview: rc.preview.clone(),
                        updated_at: rc.updated_at.clone(),
                        has_unread: false,
                        engine_account_id: None,
                        model_override: None,
                        group_id: None,
                    });
                    state.messages_by_conversation.entry(conv_id).or_default();
                } else {
                    let conv_id = format!("conv-sync-{new_bot_id}");
                    state.conversations.push(ConversationSummary {
                        id: conv_id.clone(),
                        title: "New conversation".into(),
                        coworker_id: new_bot_id,
                        preview: "Synced across your devices.".into(),
                        updated_at: "Now".into(),
                        has_unread: false,
                        engine_account_id: None,
                        model_override: None,
                        group_id: None,
                    });
                    state.messages_by_conversation.entry(conv_id).or_default();
                }
            }
        }
    }

    // Union-merge Bot Groups by id.
    for remote_group in &remote.groups {
        if local_deleted_groups.contains(&remote_group.id)
            || remote_deleted_groups.contains(remote_group.id.as_str())
        {
            continue;
        }
        if let Some(local_group) = state.groups.iter_mut().find(|g| g.id == remote_group.id) {
            if local_group.name != remote_group.name
                || local_group.member_bot_ids != remote_group.member_bot_ids
                || local_group.pinned != remote_group.pinned
            {
                local_group.name = remote_group.name.clone();
                local_group.member_bot_ids = remote_group.member_bot_ids.clone();
                local_group.pinned = remote_group.pinned;
                report.updated_groups += 1;
            }
        } else {
            state.groups.push(remote_group.clone());
            report.added_groups += 1;
        }
    }

    // Merge sanitized non-secret Eigna model bindings.
    for remote_binding in &remote.coworker_engine_bindings {
        if local_deleted_bots.contains(&remote_binding.agent_id)
            || remote_deleted_bots.contains(remote_binding.agent_id.as_str())
        {
            continue;
        }
        let Some(clean) = sanitize_synced_binding(remote_binding) else {
            continue;
        };
        if let Some(existing) = state
            .coworker_engine_bindings
            .iter_mut()
            .find(|b| b.agent_id == clean.agent_id)
        {
            let existing_is_non_eigna = existing
                .engine_account_id
                .as_deref()
                .is_some_and(|id| !id.is_empty() && id != EIGNA_ACCOUNT_ENGINE_ID);
            if !existing_is_non_eigna {
                existing.engine_account_id = clean.engine_account_id;
                existing.model_override = clean.model_override;
                existing.reasoning_effort = clean.reasoning_effort;
                existing.speed_tier = clean.speed_tier;
                existing.updated_at = clean.updated_at;
            }
        } else {
            state.coworker_engine_bindings.push(clean);
        }
    }

    // Ensure selected Bot remains valid if a remote tombstone removed it.
    if !state
        .coworkers
        .iter()
        .any(|c| c.id == state.selected_coworker_id)
    {
        if let Some(first) = state.coworkers.first() {
            state.selected_coworker_id = first.id.clone();
        }
    }
    if let Some(ref active_gid) = state.active_group_id {
        if !state.groups.iter().any(|g| &g.id == active_gid) {
            state.active_group_id = None;
        }
    }
    state.sync_cloud_quota_counts();
    state.refresh_local_device_hosted_bots();

    let after_snapshot = BotSyncSnapshot::from_state(state);
    report.local_has_extra_changes = !after_snapshot.semantically_equal(remote)
        || !local_before
            .coworkers
            .iter()
            .all(|cw| remote.coworkers.iter().any(|r| r.id == cw.id));
    report
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GetBotSyncResponse {
    #[serde(default)]
    pub object: String,
    pub exists: bool,
    pub revision: i64,
    #[serde(default)]
    pub schema_version: Option<String>,
    #[serde(default)]
    pub ciphertext_b64: Option<String>,
    #[serde(default)]
    pub ciphertext_sha256: Option<String>,
    #[serde(default)]
    pub updated_by_device_id: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PutBotSyncPayload {
    pub expected_revision: i64,
    pub schema_version: String,
    pub ciphertext_b64: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PutBotSyncSaved {
    pub revision: i64,
    #[serde(default)]
    pub schema_version: String,
    #[serde(default)]
    pub ciphertext_sha256: String,
    #[serde(default)]
    pub updated_by_device_id: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PutBotSyncOutcome {
    Saved(PutBotSyncSaved),
    Conflict {
        exists: bool,
        revision: i64,
        ciphertext_b64: Option<String>,
    },
}

#[derive(Debug, Deserialize)]
struct ConflictSyncWire {
    #[serde(default)]
    exists: bool,
    #[serde(default)]
    revision: i64,
    #[serde(default)]
    ciphertext_b64: Option<String>,
}

fn gateway_base(gateway_url: &str) -> String {
    let trimmed = gateway_url.trim().trim_end_matches('/');
    trimmed.strip_suffix("/v1").unwrap_or(trimmed).to_string()
}

pub fn get_bot_sync_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    transport: &dyn CloudHttpTransport,
) -> Result<GetBotSyncResponse, String> {
    let url = format!("{}{BOT_SYNC_PATH}", gateway_base(gateway_url));
    let headers = build_cloud_gateway_headers("GET", &url, &[], auth, false)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "GET",
        url,
        headers,
        body: None,
        timeout_secs: 15,
    })?;
    if !(200..300).contains(&resp.status) {
        return Err(format!("GET /v1/bots/sync failed (HTTP {})", resp.status));
    }
    serde_json::from_str(&resp.body)
        .map_err(|e| format!("Invalid GET /v1/bots/sync JSON response: {e}"))
}

pub fn put_bot_sync_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    payload: &PutBotSyncPayload,
    transport: &dyn CloudHttpTransport,
) -> Result<PutBotSyncOutcome, String> {
    let url = format!("{}{BOT_SYNC_PATH}", gateway_base(gateway_url));
    let body = serde_json::to_vec(payload)
        .map_err(|e| format!("Failed serializing PUT /v1/bots/sync payload: {e}"))?;
    let headers = build_cloud_gateway_headers("PUT", &url, &body, auth, true)?;
    let resp = transport.send(&CloudHttpRequest {
        method: "PUT",
        url,
        headers,
        body: Some(body),
        timeout_secs: 15,
    })?;
    if (200..300).contains(&resp.status) {
        let saved: PutBotSyncSaved = serde_json::from_str(&resp.body)
            .map_err(|e| format!("Invalid PUT /v1/bots/sync response: {e}"))?;
        return Ok(PutBotSyncOutcome::Saved(saved));
    }
    if resp.status == 409 {
        let conflict: ConflictSyncWire = serde_json::from_str(&resp.body)
            .map_err(|e| format!("Invalid 409 /v1/bots/sync conflict response: {e}"))?;
        return Ok(PutBotSyncOutcome::Conflict {
            exists: conflict.exists,
            revision: conflict.revision,
            ciphertext_b64: conflict.ciphertext_b64,
        });
    }
    Err(format!("PUT /v1/bots/sync failed (HTTP {})", resp.status))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotSyncReconcileOutcome {
    pub revision: i64,
    pub remote_snapshot: Option<BotSyncSnapshot>,
    pub pushed: bool,
}

/// Pushes a locally mutated [`BotSyncSnapshot`] with automatic `409 Conflict` decryption,
/// non-destructive union merge, re-encryption, and retry (up to [`BOT_SYNC_MAX_CONFLICT_RETRIES`]).
#[allow(clippy::too_many_arguments)]
pub fn push_bot_sync_with_retry_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    org_id: &str,
    email: &str,
    device_id: Option<&str>,
    initial_snapshot: &BotSyncSnapshot,
    initial_expected_revision: i64,
    transport: &dyn CloudHttpTransport,
) -> Result<(i64, BotSyncSnapshot), String> {
    let mut current_snapshot = initial_snapshot.clone();
    let mut expected_revision = initial_expected_revision.max(0);
    let clean_device_id = device_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    for attempt in 0..=BOT_SYNC_MAX_CONFLICT_RETRIES {
        let ciphertext_b64 = seal_bot_sync_snapshot(org_id, email, &current_snapshot)?;
        let payload = PutBotSyncPayload {
            expected_revision,
            schema_version: BOT_SYNC_SCHEMA_V1.to_string(),
            ciphertext_b64,
            device_id: clean_device_id.clone(),
        };
        match put_bot_sync_with_transport(gateway_url, auth, &payload, transport)? {
            PutBotSyncOutcome::Saved(saved) => {
                return Ok((saved.revision, current_snapshot));
            }
            PutBotSyncOutcome::Conflict {
                exists,
                revision,
                ciphertext_b64: server_ct,
            } => {
                if attempt == BOT_SYNC_MAX_CONFLICT_RETRIES {
                    return Err(format!(
                        "Bot sync revision conflict persisted at rev {revision} after retries."
                    ));
                }
                if exists {
                    if let Some(ct) = server_ct {
                        if let Ok(server_snap) = open_bot_sync_snapshot(org_id, email, &ct) {
                            current_snapshot =
                                merge_bot_sync_snapshots(&current_snapshot, &server_snap, true);
                        }
                    }
                }
                expected_revision = revision.max(0);
            }
        }
    }
    Err("Bot sync retry loop exited unexpectedly.".to_string())
}

/// Pulls `GET /v1/bots/sync`, decrypts any existing remote blob, reconciles local extra Bots,
/// and uploads an encrypted snapshot whenever the server has no blob yet or local has Bots/Groups
/// not present on the server.
pub fn pull_and_reconcile_bot_sync_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    org_id: &str,
    email: &str,
    device_id: Option<&str>,
    local_snapshot: &BotSyncSnapshot,
    transport: &dyn CloudHttpTransport,
) -> Result<BotSyncReconcileOutcome, String> {
    let fetched = get_bot_sync_with_transport(gateway_url, auth, transport)?;
    if !fetched.exists {
        let (new_rev, pushed_snap) = push_bot_sync_with_retry_transport(
            gateway_url,
            auth,
            org_id,
            email,
            device_id,
            local_snapshot,
            0,
            transport,
        )?;
        return Ok(BotSyncReconcileOutcome {
            revision: new_rev,
            remote_snapshot: Some(pushed_snap),
            pushed: true,
        });
    }

    let ct = fetched
        .ciphertext_b64
        .as_deref()
        .ok_or_else(|| "Server reported bot sync exists without ciphertext_b64.".to_string())?;
    let remote_snap = open_bot_sync_snapshot(org_id, email, ct)?;

    let merged = merge_bot_sync_snapshots(local_snapshot, &remote_snap, false);
    if !merged.semantically_equal(&remote_snap) {
        let (new_rev, saved_snap) = push_bot_sync_with_retry_transport(
            gateway_url,
            auth,
            org_id,
            email,
            device_id,
            &merged,
            fetched.revision,
            transport,
        )?;
        return Ok(BotSyncReconcileOutcome {
            revision: new_rev,
            remote_snapshot: Some(saved_snap),
            pushed: true,
        });
    }

    Ok(BotSyncReconcileOutcome {
        revision: fetched.revision,
        remote_snapshot: Some(remote_snap),
        pushed: false,
    })
}

pub fn pull_and_reconcile_bot_sync(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    org_id: &str,
    email: &str,
    device_id: Option<&str>,
    local_snapshot: &BotSyncSnapshot,
) -> Result<BotSyncReconcileOutcome, String> {
    let transport = ReqwestCloudTransport::new()?;
    pull_and_reconcile_bot_sync_with_transport(
        gateway_url,
        auth,
        org_id,
        email,
        device_id,
        local_snapshot,
        &transport,
    )
}

pub fn push_bot_sync_with_retry(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    org_id: &str,
    email: &str,
    device_id: Option<&str>,
    snapshot: &BotSyncSnapshot,
    expected_revision: i64,
) -> Result<(i64, BotSyncSnapshot), String> {
    let transport = ReqwestCloudTransport::new()?;
    push_bot_sync_with_retry_transport(
        gateway_url,
        auth,
        org_id,
        email,
        device_id,
        snapshot,
        expected_revision,
        &transport,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ChatMessage;
    use crate::cloud_vms::CloudHttpResponse;
    use crate::engines::{ReasoningEffort, SpeedTier};
    use eigna_sandboxd::{CloudVmPowerState, SandboxRuntimeMode};
    use std::collections::VecDeque;
    use std::sync::Mutex;

    struct RecordedMockTransport {
        responses: Mutex<VecDeque<CloudHttpResponse>>,
        recorded: Mutex<Vec<CloudHttpRequest>>,
    }

    impl RecordedMockTransport {
        fn new(responses: Vec<CloudHttpResponse>) -> Self {
            Self {
                responses: Mutex::new(VecDeque::from(responses)),
                recorded: Mutex::new(Vec::new()),
            }
        }

        fn recorded_requests(&self) -> Vec<CloudHttpRequest> {
            self.recorded.lock().unwrap().clone()
        }
    }

    impl CloudHttpTransport for RecordedMockTransport {
        fn send(&self, req: &CloudHttpRequest) -> Result<CloudHttpResponse, String> {
            self.recorded.lock().unwrap().push(req.clone());
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .ok_or_else(|| "Unexpected extra request in RecordedMockTransport".to_string())
        }
    }

    fn sample_video_maker_bot() -> CoWorker {
        CoWorker {
            id: "cw-forged-1".into(),
            name: "Video maker".into(),
            role: "Short-form video director".into(),
            status: "idle".into(),
            responsibilities: vec!["Generate 9:16 vertical videos with Roman Video.".into()],
            ownerless: false,
            outfit_id: Some("b04".into()),
            system_prompt: Some("You are Video maker, a top secret brand video director.".into()),
            model_id: Some("roman-video-v2".into()),
            harness_id: None,
            reasoning_effort: ReasoningEffort::Medium,
            speed_tier: SpeedTier::Standard,
            runtime_mode: SandboxRuntimeMode::EignaCloud,
            cloud_vm_state: CloudVmPowerState::Sleeping,
            host_device_id: None,
            is_orchestrator: false,
            pinned: true,
        }
    }

    #[test]
    fn round_trip_aead_encrypt_decrypt_is_zero_knowledge_and_rejects_wrong_identity() {
        let mut mbp = AppState::bootstrap();
        mbp.coworkers.push(sample_video_maker_bot());
        let snapshot = BotSyncSnapshot::from_state(&mbp);

        let ct_b64 = seal_bot_sync_snapshot("org-eigna-1", "Alex@Example.com", &snapshot).unwrap();
        let raw_bytes = B64.decode(&ct_b64).unwrap();
        assert!(raw_bytes.starts_with(BOT_SYNC_MAGIC));
        assert_ne!(raw_bytes[0], b'{');
        assert_ne!(raw_bytes[0], b'[');

        // Zero plaintext bot name or instructions appear anywhere in ciphertext bytes.
        let raw_lossy = String::from_utf8_lossy(&raw_bytes);
        assert!(!raw_lossy.contains("Video maker"));
        assert!(!raw_lossy.contains("top secret brand video director"));
        assert!(!raw_lossy.contains("roman-video-v2"));

        // Second independent device (MacBook Air) with case-normalized same (org_id, email) decrypts cleanly.
        let opened = open_bot_sync_snapshot("ORG-EIGNA-1", "alex@example.com", &ct_b64).unwrap();
        assert_eq!(opened, snapshot);

        // Wrong org_id or wrong email fails closed on AEAD authentication.
        assert!(open_bot_sync_snapshot("org-other-2", "alex@example.com", &ct_b64).is_err());
        assert!(open_bot_sync_snapshot("org-eigna-1", "other@eigna.ai", &ct_b64).is_err());
    }

    #[test]
    fn union_merge_syncs_video_maker_onto_macbook_air_without_losing_local_chats() {
        // MacBook Pro has Eigna + Video maker + Eigna model pin.
        let mut mbp = AppState::bootstrap();
        mbp.coworkers.push(sample_video_maker_bot());
        mbp.set_coworker_engine(
            "cw-forged-1",
            Some(EIGNA_ACCOUNT_ENGINE_ID.into()),
            Some("roman-video-v2".into()),
        );
        let mbp_snapshot = BotSyncSnapshot::from_state(&mbp);

        // MacBook Air only has Eigna with an active local conversation and messages.
        let mut mba = AppState::bootstrap();
        let air_conv_id = mba.selected_conversation_id.clone();
        mba.push_message(
            &air_conv_id,
            ChatMessage {
                id: "air-msg-1".into(),
                role: "user".into(),
                content: "Keep my local MacBook Air thread safe!".into(),
                timestamp: "11:00".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        );
        assert_eq!(mba.coworkers.len(), 1);

        let report = merge_synced_bots_snapshot(&mut mba, &mbp_snapshot);
        assert_eq!(report.added_bots, 1);
        assert!(mba.coworker_by_id("cw-forged-1").is_some());
        assert_eq!(
            mba.coworker_by_id("cw-forged-1").unwrap().name,
            "Video maker"
        );
        assert_eq!(
            mba.coworker_selected_model_id("cw-forged-1"),
            Some("roman-video-v2")
        );
        // MacBook Air's local messages stay 100% intact.
        assert_eq!(mba.messages_for(&air_conv_id).len(), 1);
        assert_eq!(
            mba.messages_for(&air_conv_id)[0].content,
            "Keep my local MacBook Air thread safe!"
        );
        // Newly added Video maker has a conversation ready to open.
        assert!(mba
            .conversations
            .iter()
            .any(|c| c.coworker_id == "cw-forged-1"));
    }

    #[test]
    fn conflict_409_decrypts_server_snapshot_merges_and_retries_put_cleanly() {
        // Server already holds rev 1 from MacBook Pro (`Eigna` + `Video maker`).
        let mut mbp = AppState::bootstrap();
        mbp.coworkers.push(sample_video_maker_bot());
        let server_snap = BotSyncSnapshot::from_state(&mbp);
        let server_ct =
            seal_bot_sync_snapshot("org-eigna-1", "alex@example.com", &server_snap).unwrap();

        // MacBook Air creates `Code Reviewer` while stale at expected_revision = 0.
        let mut mba = AppState::bootstrap();
        mba.coworkers.push(CoWorker {
            id: "cw-forged-2".into(),
            name: "Code Reviewer".into(),
            role: "Rust code reviewer".into(),
            status: "idle".into(),
            responsibilities: vec!["Review PRs".into()],
            ownerless: false,
            outfit_id: Some("b02".into()),
            system_prompt: Some("Review Rust diffs.".into()),
            model_id: None,
            harness_id: None,
            reasoning_effort: ReasoningEffort::High,
            speed_tier: SpeedTier::Standard,
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: None,
            is_orchestrator: false,
            pinned: true,
        });
        let mba_snap = BotSyncSnapshot::from_state(&mba);

        let conflict_body = serde_json::json!({
            "error": { "code": "revision_conflict", "message": "revision_conflict", "type": "gateway_error" },
            "object": "eigna.bots.sync",
            "exists": true,
            "revision": 1,
            "schema_version": "eigna_bots_sync_v1",
            "ciphertext_b64": server_ct,
            "ciphertext_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "updated_by_device_id": "dev-mbp",
            "updated_at": "2026-12-07T03:20:00Z"
        })
        .to_string();

        let saved_body = serde_json::json!({
            "object": "eigna.bots.sync",
            "exists": true,
            "revision": 2,
            "schema_version": "eigna_bots_sync_v1",
            "ciphertext_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "updated_by_device_id": "dev-mba",
            "updated_at": "2026-12-07T03:21:00Z"
        })
        .to_string();

        let transport = RecordedMockTransport::new(vec![
            CloudHttpResponse {
                status: 409,
                body: conflict_body,
            },
            CloudHttpResponse {
                status: 200,
                body: saved_body,
            },
        ]);
        let auth = CloudGatewayAuth {
            session_cookie: Some("eigna_session=test".into()),
            api_key: None,
            delegation_token: None,
        };

        let (rev, merged) = push_bot_sync_with_retry_transport(
            "https://api.eigna.ai",
            &auth,
            "org-eigna-1",
            "alex@example.com",
            Some("dev-mba"),
            &mba_snap,
            0,
            &transport,
        )
        .unwrap();

        assert_eq!(rev, 2);
        // Merged snapshot retains BOTH MacBook Pro's `Video maker` AND MacBook Air's `Code Reviewer`!
        assert!(merged.coworkers.iter().any(|c| c.id == "cw-forged-1"));
        assert!(merged.coworkers.iter().any(|c| c.id == "cw-forged-2"));

        let reqs = transport.recorded_requests();
        assert_eq!(reqs.len(), 2);
        let req1: PutBotSyncPayload =
            serde_json::from_slice(reqs[0].body.as_ref().unwrap()).unwrap();
        let req2: PutBotSyncPayload =
            serde_json::from_slice(reqs[1].body.as_ref().unwrap()).unwrap();
        assert_eq!(req1.expected_revision, 0);
        assert_eq!(req2.expected_revision, 1);
        // Verify uploaded ciphertext on retry decrypts to the merged snapshot and starts with EGS1.
        let decoded2 = B64.decode(&req2.ciphertext_b64).unwrap();
        assert!(decoded2.starts_with(BOT_SYNC_MAGIC));
        let opened2 =
            open_bot_sync_snapshot("org-eigna-1", "alex@example.com", &req2.ciphertext_b64)
                .unwrap();
        assert!(opened2.coworkers.iter().any(|c| c.id == "cw-forged-1"));
        assert!(opened2.coworkers.iter().any(|c| c.id == "cw-forged-2"));
    }
}
