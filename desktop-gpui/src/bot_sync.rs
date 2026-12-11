//! Zero-Knowledge Encrypted Cross-Device Bot, Group & Live Conversation Sync (`/v1/bots/sync`).
//!
//! Encrypts sanitized workspace Bots, Groups, non-secret Eigna model bindings, conversation
//! headers, and bounded scrubbed conversation messages client-side into binary AEAD ciphertext
//! (`EGS1 || nonce || ct`) before touching `https://api.eigna.ai`. Never uploads API keys,
//! session cookies, vault secrets, raw local media binaries, or local filesystem paths.

use crate::api::{
    BotGroup, BotHandoffEvent, ChatMessage, CoWorker, ConversationSummary, ReplyQuote,
};
use crate::cloud_vms::{
    build_cloud_gateway_headers, CloudGatewayAuth, CloudHttpRequest, CloudHttpTransport,
    ReqwestCloudTransport,
};
use crate::engines::AgentEngineBinding;
use crate::routines::RoutineSummary;
use crate::state::{
    cap_deleted_bot_tombstones, is_immutable_orchestrator_bot, AppState, EIGNA_ACCOUNT_ENGINE_ID,
    ORCHESTRATOR_BOT_ID, ORCHESTRATOR_BOT_NAME,
};
use aws_lc_rs::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use aws_lc_rs::hkdf::{KeyType, Salt, HKDF_SHA384};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub const BOT_SYNC_PATH: &str = "/v1/bots/sync";
pub const BOT_SYNC_SCHEMA_V1: &str = "eigna_bots_sync_v1";
pub const BOT_SYNC_MAGIC: &[u8; 4] = b"EGS1";
pub const BOT_SYNC_NONCE_LEN: usize = 12;
pub const BOT_SYNC_KDF_SALT: &[u8] = b"eigna.bots.sync.v1.aead";
pub const BOT_SYNC_MAX_CONFLICT_RETRIES: usize = 2;
/// Maximum active conversations carrying full synced message histories per snapshot.
pub const BOT_SYNC_MAX_CONVERSATIONS_WITH_MESSAGES: usize = 32;
/// Maximum recent messages synced per conversation (keeps snapshot well under the 4 MiB ceiling).
pub const BOT_SYNC_MAX_MESSAGES_PER_CONVERSATION: usize = 80;
/// Per-message content character bound for encrypted sync payloads.
const BOT_SYNC_MAX_MESSAGE_CONTENT_CHARS: usize = 16_000;
/// Per-message thinking trace character bound for encrypted sync payloads.
const BOT_SYNC_MAX_THINKING_CHARS: usize = 4_000;

struct Aes256KeyLen;

impl KeyType for Aes256KeyLen {
    fn len(&self) -> usize {
        32
    }
}

/// Sanitized conversation header synced across devices.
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

/// Sanitized, zero-local-path chat message synced inside client-encrypted `EGS1` snapshots.
///
/// Omits raw multi-MB local file bytes/paths (`generated_media`, `attached_image_paths`) so
/// media binaries remain device-local while full text conversations, replies, and ACP handoffs
/// synchronize cleanly across MacBook Pro, MacBook Air, and Mobile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncedChatMessage {
    pub id: String,
    pub role: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub timestamp: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender_bot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routing_receipt: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "engineLabel"
    )]
    pub engine_badge: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "reasoningContent"
    )]
    pub thinking_trace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<ReplyQuote>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handoffs: Vec<BotHandoffEvent>,
}

impl SyncedChatMessage {
    pub fn from_chat_message(msg: &ChatMessage) -> Self {
        Self {
            id: msg.id.clone(),
            role: msg.role.clone(),
            content: scrub_local_paths_preserving_lines(
                &msg.content,
                BOT_SYNC_MAX_MESSAGE_CONTENT_CHARS,
            ),
            timestamp: msg.timestamp.clone(),
            sender_bot_id: msg.sender_bot_id.clone(),
            routing_receipt: msg
                .routing_receipt
                .as_deref()
                .map(|r| scrub_local_paths(r, 240)),
            engine_badge: msg
                .engine_label
                .as_deref()
                .map(|e| scrub_local_paths(e, 160)),
            thinking_trace: msg
                .reasoning_content
                .as_deref()
                .map(|t| scrub_local_paths_preserving_lines(t, BOT_SYNC_MAX_THINKING_CHARS)),
            reply_to: msg.reply_to.as_ref().map(|q| ReplyQuote {
                message_id: q.message_id.clone(),
                sender_label: q.sender_label.clone(),
                preview: scrub_local_paths(&q.preview, 160),
            }),
            handoffs: msg
                .handoffs
                .iter()
                .map(|h| {
                    let mut clean = h.clone();
                    clean.summary = scrub_local_paths(&h.summary, 280);
                    clean
                })
                .collect(),
        }
    }

    pub fn to_chat_message(&self) -> ChatMessage {
        ChatMessage {
            id: self.id.clone(),
            role: self.role.clone(),
            content: self.content.clone(),
            timestamp: self.timestamp.clone(),
            engine_label: self.engine_badge.clone(),
            routing_receipt: self.routing_receipt.clone(),
            reasoning_content: self.thinking_trace.clone(),
            handoffs: self.handoffs.clone(),
            sender_bot_id: self.sender_bot_id.clone(),
            generated_media: None,
            attached_image_paths: Vec::new(),
            reply_to: self.reply_to.clone(),
        }
    }

    /// Richness score used to choose the more complete copy when both devices hold the same ID.
    fn richness_score(&self) -> usize {
        self.content.len()
            + self.handoffs.len() * 64
            + self.thinking_trace.as_ref().map_or(0, String::len)
            + usize::from(self.routing_receipt.is_some()) * 8
    }
}

/// Strictly sanitized cross-device Bot, Group & Conversation snapshot sealed in AES-256-GCM.
///
/// 100% backwards-compatible with `v0.11.0`/`v0.12.0` snapshots lacking `messages_by_conversation`.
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routines: Vec<RoutineSummary>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_routine_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub messages_by_conversation: BTreeMap<String, Vec<SyncedChatMessage>>,
}

fn sanitize_synced_routine(rtn: &RoutineSummary) -> RoutineSummary {
    let mut clean = rtn.clone();
    clean.instruction = scrub_local_paths(&clean.instruction, 1_000);
    clean.title = clean.title.as_deref().map(|t| scrub_local_paths(t, 120));
    clean.last_summary = clean
        .last_summary
        .as_deref()
        .map(|s| scrub_local_paths(s, 240));
    clean
}

fn current_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn is_local_fs_token(tok: &str) -> bool {
    let trimmed = tok.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '"' | '\'' | '`'));
    let is_unix_path = trimmed.starts_with("/Users/")
        || trimmed.starts_with("/home/")
        || trimmed.starts_with("/var/")
        || trimmed.starts_with("/tmp/")
        || trimmed.starts_with("~/");
    let is_win_path = trimmed.len() >= 3
        && trimmed.as_bytes()[0].is_ascii_alphabetic()
        && trimmed.as_bytes()[1] == b':'
        && matches!(trimmed.as_bytes()[2], b'\\' | b'/');
    is_unix_path || is_win_path
}

/// Scrubs local disk paths (`/...`, `~/...`, `C:\...`) and caps length before syncing single-line fields.
fn scrub_local_paths(raw: &str, max_chars: usize) -> String {
    let mut tokens: Vec<&str> = Vec::new();
    for tok in raw.split_whitespace() {
        if is_local_fs_token(tok) {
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

/// Scrubs local disk paths line-by-line while preserving newlines and Markdown structure.
fn scrub_local_paths_preserving_lines(raw: &str, max_chars: usize) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    for line in raw.split('\n') {
        if line.is_empty() {
            out_lines.push(String::new());
            continue;
        }
        let mut rebuilt = String::with_capacity(line.len());
        let mut first = true;
        for part in line.split(' ') {
            if !first {
                rebuilt.push(' ');
            }
            first = false;
            if is_local_fs_token(part) {
                rebuilt.push_str("[local-file]");
            } else {
                rebuilt.push_str(part);
            }
        }
        out_lines.push(rebuilt);
    }
    let joined = out_lines.join("\n");
    if joined.chars().count() > max_chars {
        let head: String = joined.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    } else {
        joined
    }
}

/// Deterministic short suffix for resolving rare legacy ID collisions across concurrent devices.
fn deterministic_collision_suffix(msg: &SyncedChatMessage) -> String {
    let mut hasher = Sha256::new();
    hasher.update(msg.role.as_bytes());
    hasher.update(b":");
    hasher.update(msg.content.as_bytes());
    hasher.update(b":");
    hasher.update(msg.timestamp.as_bytes());
    let digest = hasher.finalize();
    format!(
        "{:02x}{:02x}{:02x}{:02x}",
        digest[0], digest[1], digest[2], digest[3]
    )
}

/// Returns `true` when two messages with the same ID represent the same logical message
/// (same role and equal or prefix-updated content) rather than two unrelated concurrent turns.
fn is_same_logical_message(a: &SyncedChatMessage, b: &SyncedChatMessage) -> bool {
    if a.role != b.role {
        return false;
    }
    if a.content == b.content {
        return true;
    }
    let a_trim = a.content.trim();
    let b_trim = b.content.trim();
    a_trim.is_empty()
        || b_trim.is_empty()
        || a_trim.starts_with(b_trim)
        || b_trim.starts_with(a_trim)
}

/// Deterministically merges two per-conversation synced message lists without losing messages
/// written concurrently on separate devices, capped to [`BOT_SYNC_MAX_MESSAGES_PER_CONVERSATION`].
fn merge_synced_message_lists(
    primary: &[SyncedChatMessage],
    secondary: &[SyncedChatMessage],
    prefer_primary_on_conflict: bool,
) -> Vec<SyncedChatMessage> {
    let mut merged: Vec<SyncedChatMessage> = primary.to_vec();
    let mut id_to_idx: HashMap<String, usize> = merged
        .iter()
        .enumerate()
        .map(|(i, m)| (m.id.clone(), i))
        .collect();

    for incoming in secondary {
        if let Some(&idx) = id_to_idx.get(&incoming.id) {
            let existing = &merged[idx];
            if is_same_logical_message(existing, incoming) {
                let incoming_richer = incoming.richness_score() > existing.richness_score();
                let incoming_wins = incoming_richer
                    || (!prefer_primary_on_conflict
                        && incoming.richness_score() == existing.richness_score()
                        && existing != incoming);
                if incoming_wins {
                    merged[idx] = incoming.clone();
                }
            } else {
                // Concurrent devices reused the same sequential ID for distinct messages: preserve both.
                let mut distinct = incoming.clone();
                let suffix = deterministic_collision_suffix(incoming);
                distinct.id = format!("{}-sync-{suffix}", incoming.id);
                if !id_to_idx.contains_key(&distinct.id) {
                    id_to_idx.insert(distinct.id.clone(), merged.len());
                    merged.push(distinct);
                }
            }
        } else {
            id_to_idx.insert(incoming.id.clone(), merged.len());
            merged.push(incoming.clone());
        }
    }

    if merged.len() > BOT_SYNC_MAX_MESSAGES_PER_CONVERSATION {
        let drop_count = merged.len() - BOT_SYNC_MAX_MESSAGES_PER_CONVERSATION;
        merged.drain(0..drop_count);
    }
    merged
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
        auto_approve_permissions: binding.auto_approve_permissions,
        updated_at: binding.updated_at.clone(),
    })
}

fn sanitize_synced_coworker(cw: &CoWorker) -> CoWorker {
    let mut clean = cw.clone();
    // Never carry transient "working" execution state across devices.
    if clean.status == "working" {
        clean.status = "idle".to_string();
    }
    if is_immutable_orchestrator_bot(&clean) {
        clean.is_orchestrator = true;
        clean.pinned = true;
        clean.parent_bot_id = None;
        if clean.name.trim().is_empty()
            || clean.name.eq_ignore_ascii_case("General Assistant")
            || clean.name.eq_ignore_ascii_case("Eigna")
        {
            clean.name = ORCHESTRATOR_BOT_NAME.to_string();
        }
    } else if clean.is_sub_bot() {
        clean.is_orchestrator = false;
        clean.pinned = false;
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
        let conversations: Vec<SyncedConversationSummary> = state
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
        let mut deleted_bot_ids = state.deleted_bot_ids.clone();
        cap_deleted_bot_tombstones(&mut deleted_bot_ids);
        deleted_bot_ids.sort();
        deleted_bot_ids.dedup();
        let mut deleted_group_ids: Vec<String> = state.deleted_group_ids.clone();
        deleted_group_ids.sort();
        deleted_group_ids.dedup();
        let routines: Vec<RoutineSummary> = state
            .routines
            .iter()
            .take(64)
            .map(sanitize_synced_routine)
            .collect();
        let mut deleted_routine_ids: Vec<String> = state.deleted_routine_ids.clone();
        deleted_routine_ids.sort();
        deleted_routine_ids.dedup();
        if deleted_routine_ids.len() > 128 {
            let drain = deleted_routine_ids.len() - 128;
            deleted_routine_ids.drain(..drain);
        }

        // Capture latest bounded, scrubbed message histories for up to 32 active conversations.
        let mut messages_by_conversation: BTreeMap<String, Vec<SyncedChatMessage>> =
            BTreeMap::new();
        for conv in conversations
            .iter()
            .take(BOT_SYNC_MAX_CONVERSATIONS_WITH_MESSAGES)
        {
            if let Some(msgs) = state.messages_by_conversation.get(&conv.id) {
                if msgs.is_empty() {
                    continue;
                }
                let start = msgs
                    .len()
                    .saturating_sub(BOT_SYNC_MAX_MESSAGES_PER_CONVERSATION);
                let synced: Vec<SyncedChatMessage> = msgs[start..]
                    .iter()
                    .map(SyncedChatMessage::from_chat_message)
                    .collect();
                if !synced.is_empty() {
                    messages_by_conversation.insert(conv.id.clone(), synced);
                }
            }
        }

        Self {
            schema_version: BOT_SYNC_SCHEMA_V1.to_string(),
            exported_at_epoch: current_epoch_secs(),
            coworkers,
            groups,
            coworker_engine_bindings,
            conversations,
            deleted_bot_ids,
            deleted_group_ids,
            routines,
            deleted_routine_ids,
            messages_by_conversation,
        }
    }

    /// Structural equivalence ignoring `exported_at_epoch`, used to avoid redundant uploads.
    pub fn semantically_equal(&self, other: &Self) -> bool {
        self.coworkers == other.coworkers
            && self.groups == other.groups
            && self.coworker_engine_bindings == other.coworker_engine_bindings
            && self.conversations == other.conversations
            && self.deleted_bot_ids == other.deleted_bot_ids
            && self.deleted_group_ids == other.deleted_group_ids
            && self.routines == other.routines
            && self.deleted_routine_ids == other.deleted_routine_ids
            && self.messages_by_conversation == other.messages_by_conversation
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

/// Seals `snapshot` using an explicit 12-byte nonce (used by production CSPRNG sealing and
/// deterministic `EGS1` cross-platform golden vector tests shared with Mobile).
pub fn seal_bot_sync_snapshot_with_nonce(
    org_id: &str,
    email: &str,
    snapshot: &BotSyncSnapshot,
    nonce_bytes: [u8; BOT_SYNC_NONCE_LEN],
) -> Result<String, String> {
    let (org_norm, email_norm) = normalize_sync_identity(org_id, email)?;
    let key_bytes = derive_bot_sync_key(&org_norm, &email_norm)?;
    let aad_bytes = bot_sync_aad(&org_norm, &email_norm);

    let mut plaintext = serde_json::to_vec(snapshot)
        .map_err(|e| format!("Failed serializing bot sync snapshot: {e}"))?;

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

/// Seals `snapshot` into base64-encoded binary AEAD ciphertext
/// (`b"EGS1" || nonce[12] || aes_256_gcm_ciphertext_with_tag`).
pub fn seal_bot_sync_snapshot(
    org_id: &str,
    email: &str,
    snapshot: &BotSyncSnapshot,
) -> Result<String, String> {
    let rng = SystemRandom::new();
    let mut nonce_bytes = [0u8; BOT_SYNC_NONCE_LEN];
    rng.fill(&mut nonce_bytes)
        .map_err(|_| "OS CSPRNG failed generating bot sync nonce.".to_string())?;
    seal_bot_sync_snapshot_with_nonce(org_id, email, snapshot, nonce_bytes)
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

/// Opens a person's `EGS1` bot sync snapshot by trying `primary_org_id` first, then each
/// fallback organization ID from their memberships, then `"person"`. This keeps a user's
/// personal Bots seamlessly readable across organization switches without breaking existing
/// single-org `EGS1` ciphertexts.
pub fn open_bot_sync_snapshot_for_candidates(
    primary_org_id: &str,
    fallback_org_ids: &[String],
    email: &str,
    ciphertext_b64: &str,
) -> Result<BotSyncSnapshot, String> {
    let mut tried: HashSet<String> = HashSet::new();
    let mut candidates: Vec<&str> = Vec::with_capacity(fallback_org_ids.len() + 2);
    if !primary_org_id.trim().is_empty() {
        candidates.push(primary_org_id);
    }
    for org in fallback_org_ids {
        if !org.trim().is_empty() {
            candidates.push(org.as_str());
        }
    }
    candidates.push("person");

    let mut last_err = String::from("Failed authenticating/decrypting bot sync snapshot.");
    for org in candidates {
        let norm = org.trim().to_ascii_lowercase();
        if !tried.insert(norm) {
            continue;
        }
        match open_bot_sync_snapshot(org, email, ciphertext_b64) {
            Ok(snap) => return Ok(snap),
            Err(err) => last_err = err,
        }
    }
    Err(last_err)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BotSyncMergeReport {
    pub added_bots: usize,
    pub updated_bots: usize,
    pub removed_bots: usize,
    pub added_groups: usize,
    pub updated_groups: usize,
    pub removed_groups: usize,
    pub added_routines: usize,
    pub updated_routines: usize,
    pub removed_routines: usize,
    pub added_messages: usize,
    pub updated_messages: usize,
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
            || self.added_routines > 0
            || self.updated_routines > 0
            || self.removed_routines > 0
            || self.added_messages > 0
            || self.updated_messages > 0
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
    let deleted_routines: HashSet<String> = primary
        .deleted_routine_ids
        .iter()
        .chain(secondary.deleted_routine_ids.iter())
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
    for g in &mut merged_groups {
        g.member_bot_ids.retain(|id| !deleted_bots.contains(id));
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
    let mut conv_index: HashMap<String, usize> = HashMap::new();
    for c in &primary.conversations {
        if deleted_bots.contains(&c.coworker_id) {
            continue;
        }
        if let Some(ref gid) = c.group_id {
            if deleted_groups.contains(gid) {
                continue;
            }
        }
        if !conv_index.contains_key(&c.id) && merged_convs.len() < 64 {
            conv_index.insert(c.id.clone(), merged_convs.len());
            merged_convs.push(c.clone());
        }
    }
    for c in &secondary.conversations {
        if deleted_bots.contains(&c.coworker_id) {
            continue;
        }
        if let Some(ref gid) = c.group_id {
            if deleted_groups.contains(gid) {
                continue;
            }
        }
        if let Some(&idx) = conv_index.get(&c.id) {
            if !prefer_primary_on_conflict {
                merged_convs[idx] = c.clone();
            }
        } else if merged_convs.len() < 64 {
            conv_index.insert(c.id.clone(), merged_convs.len());
            merged_convs.push(c.clone());
        }
    }

    // Union-merge per-conversation messages cleanly across devices (zero dropped turns).
    let active_conv_ids: HashSet<&str> = merged_convs
        .iter()
        .take(BOT_SYNC_MAX_CONVERSATIONS_WITH_MESSAGES)
        .map(|c| c.id.as_str())
        .collect();
    let mut all_msg_conv_ids: Vec<String> = primary
        .messages_by_conversation
        .keys()
        .chain(secondary.messages_by_conversation.keys())
        .cloned()
        .collect();
    all_msg_conv_ids.sort();
    all_msg_conv_ids.dedup();

    let mut merged_messages: BTreeMap<String, Vec<SyncedChatMessage>> = BTreeMap::new();
    for conv_id in all_msg_conv_ids {
        if !active_conv_ids.is_empty() && !active_conv_ids.contains(conv_id.as_str()) {
            continue;
        }
        if merged_messages.len() >= BOT_SYNC_MAX_CONVERSATIONS_WITH_MESSAGES {
            break;
        }
        let left = primary
            .messages_by_conversation
            .get(&conv_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let right = secondary
            .messages_by_conversation
            .get(&conv_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let combined = merge_synced_message_lists(left, right, prefer_primary_on_conflict);
        if !combined.is_empty() {
            merged_messages.insert(conv_id, combined);
        }
    }

    let mut merged_routines: Vec<RoutineSummary> = Vec::new();
    let mut routine_index: HashMap<String, usize> = HashMap::new();
    for rtn in &primary.routines {
        if deleted_routines.contains(&rtn.id) {
            continue;
        }
        if let Some(ref gid) = rtn.group_id {
            if deleted_groups.contains(gid) {
                continue;
            }
        } else if deleted_bots.contains(rtn.effective_bot_id()) {
            continue;
        }
        routine_index.insert(rtn.id.clone(), merged_routines.len());
        merged_routines.push(sanitize_synced_routine(rtn));
    }
    for rtn in &secondary.routines {
        if deleted_routines.contains(&rtn.id) {
            continue;
        }
        if let Some(ref gid) = rtn.group_id {
            if deleted_groups.contains(gid) {
                continue;
            }
        } else if deleted_bots.contains(rtn.effective_bot_id()) {
            continue;
        }
        if let Some(&idx) = routine_index.get(&rtn.id) {
            let incoming_newer = rtn.last_run_epoch_secs.unwrap_or(0)
                > merged_routines[idx].last_run_epoch_secs.unwrap_or(0);
            if !prefer_primary_on_conflict || incoming_newer {
                merged_routines[idx] = sanitize_synced_routine(rtn);
            }
        } else if merged_routines.len() < 64 {
            routine_index.insert(rtn.id.clone(), merged_routines.len());
            merged_routines.push(sanitize_synced_routine(rtn));
        }
    }

    let mut del_bots_vec: Vec<String> = deleted_bots.into_iter().collect();
    cap_deleted_bot_tombstones(&mut del_bots_vec);
    del_bots_vec.sort();
    let mut del_groups_vec: Vec<String> = deleted_groups.into_iter().collect();
    del_groups_vec.sort();
    let mut del_routines_vec: Vec<String> = deleted_routines.into_iter().collect();
    del_routines_vec.sort();
    if del_routines_vec.len() > 128 {
        let drain = del_routines_vec.len() - 128;
        del_routines_vec.drain(..drain);
    }

    BotSyncSnapshot {
        schema_version: BOT_SYNC_SCHEMA_V1.to_string(),
        exported_at_epoch: current_epoch_secs(),
        coworkers: merged_bots,
        groups: merged_groups,
        coworker_engine_bindings: merged_bindings,
        conversations: merged_convs,
        deleted_bot_ids: del_bots_vec,
        deleted_group_ids: del_groups_vec,
        routines: merged_routines,
        deleted_routine_ids: del_routines_vec,
        messages_by_conversation: merged_messages,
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
    let remote_deleted_routines: HashSet<&str> = remote
        .deleted_routine_ids
        .iter()
        .map(String::as_str)
        .collect();
    let local_deleted_routines: HashSet<String> =
        state.deleted_routine_ids.iter().cloned().collect();

    // Propagate remote tombstones onto local Bots/Groups (never removing Orchestrator Bot).
    let before_bot_len = state.coworkers.len();
    let removed_bot_ids: HashSet<String> = state
        .coworkers
        .iter()
        .filter(|cw| {
            !is_immutable_orchestrator_bot(cw) && remote_deleted_bots.contains(cw.id.as_str())
        })
        .map(|cw| cw.id.clone())
        .collect();
    state.coworkers.retain(|cw| {
        is_immutable_orchestrator_bot(cw) || !remote_deleted_bots.contains(cw.id.as_str())
    });
    report.removed_bots = before_bot_len.saturating_sub(state.coworkers.len());

    // Remove direct conversations, messages, bindings, group memberships, and VM caches for tombstoned Bots.
    let all_deleted_bots: HashSet<String> = remote_deleted_bots
        .iter()
        .map(|id| (*id).to_string())
        .chain(local_deleted_bots.iter().cloned())
        .chain(removed_bot_ids.iter().cloned())
        .filter(|id| id != ORCHESTRATOR_BOT_ID)
        .collect();
    if !all_deleted_bots.is_empty() {
        let removed_conv_ids: HashSet<String> = state
            .conversations
            .iter()
            .filter(|c| c.group_id.is_none() && all_deleted_bots.contains(&c.coworker_id))
            .map(|c| c.id.clone())
            .collect();
        state
            .conversations
            .retain(|c| !removed_conv_ids.contains(&c.id));
        state
            .messages_by_conversation
            .retain(|cid, _| !removed_conv_ids.contains(cid));
        state
            .coworker_engine_bindings
            .retain(|b| !all_deleted_bots.contains(&b.agent_id));
        for group in &mut state.groups {
            group
                .member_bot_ids
                .retain(|id| !all_deleted_bots.contains(id));
        }
        for deleted_id in &all_deleted_bots {
            state.cloud_vm_records.remove(deleted_id);
            state.cloud_vm_last_output_by_bot.remove(deleted_id);
            state.cloud_vm_terminals.remove(deleted_id);
        }
    }

    let before_group_len = state.groups.len();
    state
        .groups
        .retain(|g| !remote_deleted_groups.contains(g.id.as_str()));
    report.removed_groups = before_group_len.saturating_sub(state.groups.len());

    for id in &remote.deleted_bot_ids {
        if id != ORCHESTRATOR_BOT_ID && !state.deleted_bot_ids.contains(id) {
            state.deleted_bot_ids.push(id.clone());
        }
    }
    cap_deleted_bot_tombstones(&mut state.deleted_bot_ids);
    for id in &remote.deleted_group_ids {
        if !state.deleted_group_ids.contains(id) {
            state.deleted_group_ids.push(id.clone());
        }
    }

    // Union-merge Bots by id.
    for remote_cw in &remote.coworkers {
        if !is_immutable_orchestrator_bot(remote_cw)
            && (local_deleted_bots.contains(&remote_cw.id)
                || remote_deleted_bots.contains(remote_cw.id.as_str()))
        {
            continue;
        }
        if let Some(local_cw) = state.coworkers.iter_mut().find(|c| c.id == remote_cw.id) {
            let mut changed = false;
            if is_immutable_orchestrator_bot(local_cw) {
                if !local_cw.is_orchestrator {
                    local_cw.is_orchestrator = true;
                    changed = true;
                }
                let remote_trimmed = remote_cw.name.trim();
                let remote_is_legacy = remote_trimmed.is_empty()
                    || remote_trimmed.eq_ignore_ascii_case("General Assistant")
                    || remote_trimmed.eq_ignore_ascii_case("Eigna");
                if !remote_is_legacy && local_cw.name != remote_cw.name {
                    local_cw.name = remote_cw.name.clone();
                    changed = true;
                } else if local_cw.name.trim().is_empty() {
                    local_cw.name = ORCHESTRATOR_BOT_NAME.to_string();
                    changed = true;
                }
            } else if local_cw.name != remote_cw.name {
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
            if local_cw.custom_avatar_b64 != remote_cw.custom_avatar_b64 {
                local_cw.custom_avatar_b64 = remote_cw.custom_avatar_b64.clone();
                changed = true;
            }
            if local_cw.voice_id != remote_cw.voice_id {
                local_cw.voice_id = remote_cw.voice_id.clone();
                changed = true;
            }
            if local_cw.inherit_host_skills != remote_cw.inherit_host_skills {
                local_cw.inherit_host_skills = remote_cw.inherit_host_skills;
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
            if local_cw.auto_approve_permissions != remote_cw.auto_approve_permissions {
                local_cw.auto_approve_permissions = remote_cw.auto_approve_permissions;
                changed = true;
            }
            if local_cw.runtime_mode != remote_cw.runtime_mode {
                local_cw.runtime_mode = remote_cw.runtime_mode;
                local_cw.cloud_vm_state = remote_cw.cloud_vm_state;
                changed = true;
            } else if local_cw.cloud_vm_state != remote_cw.cloud_vm_state {
                local_cw.cloud_vm_state = remote_cw.cloud_vm_state;
                changed = true;
            }
            if local_cw.host_device_id != remote_cw.host_device_id {
                local_cw.host_device_id = remote_cw.host_device_id.clone();
                changed = true;
            }
            if local_cw.pinned != remote_cw.pinned {
                local_cw.pinned = remote_cw.pinned;
                changed = true;
            }
            if !is_immutable_orchestrator_bot(local_cw)
                && local_cw.parent_bot_id != remote_cw.parent_bot_id
            {
                local_cw.parent_bot_id = remote_cw.parent_bot_id.clone();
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
                existing.auto_approve_permissions = clean.auto_approve_permissions;
                existing.updated_at = clean.updated_at;
            }
        } else {
            state.coworker_engine_bindings.push(clean);
        }
    }

    // Union-merge remote conversations so threads created on another device appear immediately.
    for rc in &remote.conversations {
        if local_deleted_bots.contains(&rc.coworker_id)
            || remote_deleted_bots.contains(rc.coworker_id.as_str())
        {
            continue;
        }
        if let Some(ref gid) = rc.group_id {
            if local_deleted_groups.contains(gid) || remote_deleted_groups.contains(gid.as_str()) {
                continue;
            }
        }
        if !state.coworkers.iter().any(|c| c.id == rc.coworker_id) {
            continue;
        }
        if let Some(existing) = state.conversations.iter_mut().find(|c| c.id == rc.id) {
            if existing.coworker_id != rc.coworker_id || existing.group_id != rc.group_id {
                // Never merge a colliding conversation ID that belongs to a different Bot/Group.
                continue;
            }
            if existing.title == "New conversation" && rc.title != "New conversation" {
                existing.title = rc.title.clone();
            }
            if !rc.preview.trim().is_empty()
                && (existing.preview.trim().is_empty()
                    || existing.preview == "Synced across your devices.")
            {
                existing.preview = rc.preview.clone();
            }
        } else {
            state.conversations.push(ConversationSummary {
                id: rc.id.clone(),
                title: rc.title.clone(),
                coworker_id: rc.coworker_id.clone(),
                preview: rc.preview.clone(),
                updated_at: rc.updated_at.clone(),
                has_unread: false,
                engine_account_id: None,
                model_override: None,
                group_id: rc.group_id.clone(),
            });
            state
                .messages_by_conversation
                .entry(rc.id.clone())
                .or_default();
        }
    }

    // Deterministically merge live encrypted messages per conversation without dropping local turns.
    for (conv_id, remote_msgs) in &remote.messages_by_conversation {
        if remote_msgs.is_empty() {
            continue;
        }
        if let Some(rc) = remote.conversations.iter().find(|c| &c.id == conv_id) {
            if local_deleted_bots.contains(&rc.coworker_id)
                || remote_deleted_bots.contains(rc.coworker_id.as_str())
            {
                continue;
            }
            if let Some(ref gid) = rc.group_id {
                if local_deleted_groups.contains(gid)
                    || remote_deleted_groups.contains(gid.as_str())
                {
                    continue;
                }
            }
            if let Some(local_conv) = state.conversations.iter().find(|c| &c.id == conv_id) {
                if local_conv.coworker_id != rc.coworker_id || local_conv.group_id != rc.group_id {
                    continue;
                }
            }
        }

        let local_list = state
            .messages_by_conversation
            .entry(conv_id.clone())
            .or_default();

        let mut local_id_to_idx: HashMap<String, usize> = local_list
            .iter()
            .enumerate()
            .map(|(i, m)| (m.id.clone(), i))
            .collect();

        let mut conv_changed = false;
        for incoming in remote_msgs {
            if let Some(&idx) = local_id_to_idx.get(&incoming.id) {
                let local_as_synced = SyncedChatMessage::from_chat_message(&local_list[idx]);
                if is_same_logical_message(&local_as_synced, incoming) {
                    if incoming.richness_score() > local_as_synced.richness_score() {
                        // Preserve any device-local generated media or attachment paths.
                        let preserved_media = local_list[idx].generated_media.clone();
                        let preserved_imgs = local_list[idx].attached_image_paths.clone();
                        let mut updated = incoming.to_chat_message();
                        updated.generated_media = preserved_media;
                        updated.attached_image_paths = preserved_imgs;
                        local_list[idx] = updated;
                        report.updated_messages += 1;
                        conv_changed = true;
                    }
                } else {
                    let mut distinct = incoming.to_chat_message();
                    let suffix = deterministic_collision_suffix(incoming);
                    distinct.id = format!("{}-sync-{suffix}", incoming.id);
                    if !local_id_to_idx.contains_key(&distinct.id) {
                        local_id_to_idx.insert(distinct.id.clone(), local_list.len());
                        local_list.push(distinct);
                        report.added_messages += 1;
                        conv_changed = true;
                    }
                }
            } else {
                local_id_to_idx.insert(incoming.id.clone(), local_list.len());
                local_list.push(incoming.to_chat_message());
                report.added_messages += 1;
                conv_changed = true;
            }
        }

        if conv_changed {
            if let Some(last_msg) = local_list.last() {
                let snippet = scrub_local_paths(&last_msg.content, 100);
                if let Some(conv) = state.conversations.iter_mut().find(|c| &c.id == conv_id) {
                    if !snippet.is_empty() {
                        conv.preview = snippet;
                    }
                    conv.updated_at = last_msg.timestamp.clone();
                    if state.selected_conversation_id != *conv_id {
                        conv.has_unread = true;
                    }
                }
            }
        }
    }

    // Merge synced Bot & Group routines (honoring tombstones + migrating any unscoped legacy rows).
    for id in &remote.deleted_routine_ids {
        if !state.deleted_routine_ids.contains(id) {
            state.deleted_routine_ids.push(id.clone());
        }
    }
    let before_rtn_len = state.routines.len();
    state.routines.retain(|r| {
        if remote_deleted_routines.contains(r.id.as_str()) {
            return false;
        }
        if let Some(ref gid) = r.group_id {
            !remote_deleted_groups.contains(gid.as_str())
        } else {
            !remote_deleted_bots.contains(r.effective_bot_id())
        }
    });
    report.removed_routines = before_rtn_len.saturating_sub(state.routines.len());

    for incoming in &remote.routines {
        if local_deleted_routines.contains(&incoming.id)
            || remote_deleted_routines.contains(incoming.id.as_str())
        {
            continue;
        }
        if let Some(ref gid) = incoming.group_id {
            if local_deleted_groups.contains(gid) || remote_deleted_groups.contains(gid.as_str()) {
                continue;
            }
        } else {
            let bid = incoming.effective_bot_id();
            if local_deleted_bots.contains(bid) || remote_deleted_bots.contains(bid) {
                continue;
            }
        }
        let clean = sanitize_synced_routine(incoming);
        if let Some(existing) = state.routines.iter_mut().find(|r| r.id == clean.id) {
            if *existing != clean {
                let keep_local_run = existing.last_run_epoch_secs.unwrap_or(0)
                    > clean.last_run_epoch_secs.unwrap_or(0);
                let prev_last_run = existing.last_run.clone();
                let prev_last_epoch = existing.last_run_epoch_secs;
                let prev_last_summary = existing.last_summary.clone();
                *existing = clean;
                if keep_local_run {
                    existing.last_run = prev_last_run;
                    existing.last_run_epoch_secs = prev_last_epoch;
                    existing.last_summary = prev_last_summary;
                }
                report.updated_routines += 1;
            }
        } else {
            state.routines.push(clean);
            report.added_routines += 1;
        }
    }
    state.migrate_legacy_routines();

    // Guarantee the mandatory Orchestrator Bot is always present & canonically named.
    if state.ensure_orchestrator_bot() {
        report.updated_bots += 1;
    }

    // Enforce strict Sub-Bot / shared parent VM topology across synced Bots.
    state.normalize_vm_topology();

    // Reconcile any cross-org or retired Eigna model pins pulled from another device/org.
    let migrated_pins = state.reconcile_stale_eigna_model_pins();
    if migrated_pins > 0 {
        report.updated_bots += migrated_pins;
    }

    // Ensure selected Bot & conversation remain valid and aligned if a remote tombstone or
    // sync reconciliation touched them.
    state.ensure_active_conversation_matches_coworker();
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

/// Fast-path live poll for cross-device continuity: returns `Ok(None)` immediately when the
/// server revision matches `known_revision` (zero decryption / zero allocation when idle).
pub fn pull_bot_sync_if_newer_with_transport(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    org_id: &str,
    email: &str,
    known_revision: i64,
    transport: &dyn CloudHttpTransport,
) -> Result<Option<(i64, BotSyncSnapshot)>, String> {
    let fetched = get_bot_sync_with_transport(gateway_url, auth, transport)?;
    if !fetched.exists || fetched.revision <= known_revision {
        return Ok(None);
    }
    let ct = fetched
        .ciphertext_b64
        .as_deref()
        .ok_or_else(|| "Server reported bot sync exists without ciphertext_b64.".to_string())?;
    let remote_snap = open_bot_sync_snapshot(org_id, email, ct)?;
    Ok(Some((fetched.revision, remote_snap)))
}

pub fn pull_bot_sync_if_newer(
    gateway_url: &str,
    auth: &CloudGatewayAuth,
    org_id: &str,
    email: &str,
    known_revision: i64,
) -> Result<Option<(i64, BotSyncSnapshot)>, String> {
    let transport = ReqwestCloudTransport::new()?;
    pull_bot_sync_if_newer_with_transport(
        gateway_url,
        auth,
        org_id,
        email,
        known_revision,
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
            custom_avatar_b64: None,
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
            voice_id: Some("eigna-atlas".into()),
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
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
            custom_avatar_b64: None,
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
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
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

    #[test]
    fn live_message_sync_reproduces_macbook_air_conversation_and_placement_on_macbook_pro() {
        // MacBook Air sends a prompt and receives an assistant turn with local path scrubbed,
        // plus configures a Cloud VM Bot and a peer-hosted Bot.
        let mut mba = AppState::bootstrap();
        let mut cloud_bot = sample_video_maker_bot();
        cloud_bot.cloud_vm_state = CloudVmPowerState::Awake;
        mba.coworkers.push(cloud_bot);
        mba.coworkers.push(CoWorker {
            id: "cw-peer-1".into(),
            name: "Air Research".into(),
            role: "Field Notes".into(),
            status: "idle".into(),
            responsibilities: vec!["Draft specs".into()],
            ownerless: false,
            outfit_id: Some("b03".into()),
            custom_avatar_b64: None,
            system_prompt: None,
            model_id: Some("eigna-base".into()),
            harness_id: None,
            reasoning_effort: ReasoningEffort::Medium,
            speed_tier: SpeedTier::Standard,
            runtime_mode: SandboxRuntimeMode::LocalFree,
            cloud_vm_state: CloudVmPowerState::LocalOnly,
            host_device_id: Some("dev-macbook-air".into()),
            is_orchestrator: false,
            pinned: true,
            voice_id: None,
            inherit_host_skills: true,
            auto_approve_permissions: true,
            parent_bot_id: None,
        });
        let group_res = mba
            .create_bot_group(
                "Release Ops".into(),
                vec!["cw-general".into(), "cw-forged-1".into()],
            )
            .unwrap();
        let shared_conv_id = group_res.active_conversation_id.unwrap();
        mba.push_message(
            &shared_conv_id,
            ChatMessage {
                id: "m-air-1".into(),
                role: "user".into(),
                content: "Review /Users/alex/secret/draft.md\nand prepare launch notes.".into(),
                timestamp: "15:01".into(),
                engine_label: None,
                routing_receipt: None,
                reasoning_content: None,
                handoffs: Vec::new(),
                sender_bot_id: None,
                generated_media: None,
                attached_image_paths: vec!["/Users/alex/Desktop/shot.png".into()],
                reply_to: None,
            },
        );
        mba.push_message(
            &shared_conv_id,
            ChatMessage {
                id: "m-air-2".into(),
                role: "assistant".into(),
                content: "Launch notes drafted cleanly with zero leaks.".into(),
                timestamp: "15:02".into(),
                engine_label: Some("Eigna Base".into()),
                routing_receipt: Some("ACP · eigna://".into()),
                reasoning_content: Some("Checked release checklist.".into()),
                handoffs: Vec::new(),
                sender_bot_id: Some("cw-forged-1".into()),
                generated_media: None,
                attached_image_paths: Vec::new(),
                reply_to: None,
            },
        );

        let mba_snap = BotSyncSnapshot::from_state(&mba);
        let auth = CloudGatewayAuth {
            session_cookie: Some("eigna_session=test".into()),
            api_key: None,
            delegation_token: None,
        };

        // 1. MacBook Air PUTs encrypted snapshot (rev 1).
        let put_transport = RecordedMockTransport::new(vec![CloudHttpResponse {
            status: 200,
            body: serde_json::json!({
                "object": "eigna.bots.sync",
                "exists": true,
                "revision": 1,
                "schema_version": "eigna_bots_sync_v1",
                "ciphertext_sha256": "1111",
                "updated_by_device_id": "dev-mba",
                "updated_at": "2026-12-07T15:02:00Z"
            })
            .to_string(),
        }]);
        let (rev, _) = push_bot_sync_with_retry_transport(
            "https://api.eigna.ai",
            &auth,
            "org-eigna-1",
            "alex@example.com",
            Some("dev-mba"),
            &mba_snap,
            0,
            &put_transport,
        )
        .unwrap();
        assert_eq!(rev, 1);
        let put_payload: PutBotSyncPayload =
            serde_json::from_slice(put_transport.recorded_requests()[0].body.as_ref().unwrap())
                .unwrap();

        // 2. MacBook Pro GETs encrypted snapshot at rev 1 (skipping if already at rev 1).
        let get_transport = RecordedMockTransport::new(vec![
            CloudHttpResponse {
                status: 200,
                body: serde_json::json!({
                    "object": "eigna.bots.sync",
                    "exists": true,
                    "revision": 1,
                    "schema_version": "eigna_bots_sync_v1",
                    "ciphertext_b64": put_payload.ciphertext_b64,
                })
                .to_string(),
            },
            CloudHttpResponse {
                status: 200,
                body: serde_json::json!({
                    "object": "eigna.bots.sync",
                    "exists": true,
                    "revision": 1,
                    "schema_version": "eigna_bots_sync_v1",
                    "ciphertext_b64": put_payload.ciphertext_b64,
                })
                .to_string(),
            },
        ]);

        let pulled = pull_bot_sync_if_newer_with_transport(
            "https://api.eigna.ai",
            &auth,
            "org-eigna-1",
            "alex@example.com",
            0,
            &get_transport,
        )
        .unwrap()
        .expect("should pull newer rev 1");
        assert_eq!(pulled.0, 1);

        // Same revision fast-paths cleanly to Ok(None).
        assert_eq!(
            pull_bot_sync_if_newer_with_transport(
                "https://api.eigna.ai",
                &auth,
                "org-eigna-1",
                "alex@example.com",
                1,
                &get_transport,
            )
            .unwrap(),
            None
        );

        let mut mbp = AppState::bootstrap();
        let report = merge_synced_bots_snapshot(&mut mbp, &pulled.1);
        assert_eq!(report.added_bots, 2);
        assert_eq!(report.added_groups, 1);
        assert_eq!(report.added_messages, 2);
        assert!(report.any_local_state_change());

        // Host placement preserved across devices (`Cloud VM · Awake` + peer `dev-macbook-air`).
        assert_eq!(
            mbp.coworker_by_id("cw-forged-1").unwrap().cloud_vm_state,
            CloudVmPowerState::Awake
        );
        assert_eq!(
            mbp.coworker_by_id("cw-peer-1")
                .unwrap()
                .host_device_id
                .as_deref(),
            Some("dev-macbook-air")
        );

        // Messages match identically with local paths scrubbed and newlines preserved.
        let mbp_msgs = mbp.messages_for(&shared_conv_id);
        assert_eq!(mbp_msgs.len(), 2);
        assert_eq!(
            mbp_msgs[0].content,
            "Review [local-file]\nand prepare launch notes."
        );
        assert!(mbp_msgs[0].attached_image_paths.is_empty());
        assert_eq!(
            mbp_msgs[1].content,
            "Launch notes drafted cleanly with zero leaks."
        );
        assert_eq!(mbp_msgs[1].engine_label.as_deref(), Some("Eigna Base"));
        assert_eq!(
            mbp_msgs[1].reasoning_content.as_deref(),
            Some("Checked release checklist.")
        );
    }

    #[test]
    fn concurrent_messages_from_two_devices_merge_with_zero_loss_on_409_conflict() {
        let mut dev_a = AppState::bootstrap();
        let conv_id = dev_a.selected_conversation_id.clone();
        dev_a.push_message(
            &conv_id,
            ChatMessage {
                id: "m-1".into(),
                role: "user".into(),
                content: "Message from MacBook Pro".into(),
                timestamp: "15:10".into(),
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
        let server_snap = BotSyncSnapshot::from_state(&dev_a);
        let server_ct =
            seal_bot_sync_snapshot("org-eigna-1", "alex@example.com", &server_snap).unwrap();

        let mut dev_b = AppState::bootstrap();
        dev_b.push_message(
            &conv_id,
            ChatMessage {
                id: "m-1".into(), // Same sequential ID written concurrently on MacBook Air!
                role: "user".into(),
                content: "Message from MacBook Air".into(),
                timestamp: "15:10".into(),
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
        let dev_b_snap = BotSyncSnapshot::from_state(&dev_b);

        let transport = RecordedMockTransport::new(vec![
            CloudHttpResponse {
                status: 409,
                body: serde_json::json!({
                    "exists": true,
                    "revision": 4,
                    "ciphertext_b64": server_ct
                })
                .to_string(),
            },
            CloudHttpResponse {
                status: 200,
                body: serde_json::json!({
                    "revision": 5,
                    "schema_version": "eigna_bots_sync_v1"
                })
                .to_string(),
            },
        ]);
        let auth = CloudGatewayAuth {
            session_cookie: Some("eigna_session=test".into()),
            api_key: None,
            delegation_token: None,
        };

        let (new_rev, merged_snap) = push_bot_sync_with_retry_transport(
            "https://api.eigna.ai",
            &auth,
            "org-eigna-1",
            "alex@example.com",
            Some("dev-mba"),
            &dev_b_snap,
            3,
            &transport,
        )
        .unwrap();
        assert_eq!(new_rev, 5);
        let merged_msgs = merged_snap.messages_by_conversation.get(&conv_id).unwrap();
        assert_eq!(merged_msgs.len(), 2);
        assert!(merged_msgs
            .iter()
            .any(|m| m.content == "Message from MacBook Pro"));
        assert!(merged_msgs
            .iter()
            .any(|m| m.content == "Message from MacBook Air"));
    }

    #[test]
    fn legacy_v0_11_v0_12_snapshot_without_messages_field_opens_cleanly() {
        let legacy_json = serde_json::json!({
            "schemaVersion": "eigna_bots_sync_v1",
            "exportedAtEpoch": 1765000000u64,
            "coworkers": [],
            "groups": [],
            "coworkerEngineBindings": [],
            "conversations": [],
            "deletedBotIds": [],
            "deletedGroupIds": []
        });
        let snap: BotSyncSnapshot = serde_json::from_value(legacy_json).unwrap();
        assert!(snap.messages_by_conversation.is_empty());

        let ct = seal_bot_sync_snapshot("org-eigna-1", "alex@example.com", &snap).unwrap();
        let opened = open_bot_sync_snapshot("org-eigna-1", "alex@example.com", &ct).unwrap();
        assert!(opened.messages_by_conversation.is_empty());
    }

    #[test]
    fn egs1_deterministic_golden_vector_matches_mobile_kdf_and_aead_contract() {
        // Fixed identity + fixed 12-byte nonce golden vector for cross-platform parity with Mobile.
        let key = derive_bot_sync_key("org-eigna-1", "alex@example.com").unwrap();
        let key_hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            key_hex,
            "b4ea6c4ca006a1201a43fbadc4af270e49d163891b10871e8947a1ec6877924f"
        );
        // Case-insensitive identity normalization produces byte-identical HKDF-SHA384 key.
        assert_eq!(
            derive_bot_sync_key("ORG-EIGNA-1", "Alex@Example.COM").unwrap(),
            key
        );

        let mut msgs = BTreeMap::new();
        msgs.insert(
            "conv-1".to_string(),
            vec![SyncedChatMessage {
                id: "m-golden-1".into(),
                role: "user".into(),
                content: "Hello across devices".into(),
                timestamp: "12:00".into(),
                sender_bot_id: None,
                routing_receipt: None,
                engine_badge: None,
                thinking_trace: None,
                reply_to: None,
                handoffs: Vec::new(),
            }],
        );
        let golden_snap = BotSyncSnapshot {
            schema_version: BOT_SYNC_SCHEMA_V1.to_string(),
            exported_at_epoch: 1_765_100_000,
            coworkers: Vec::new(),
            groups: Vec::new(),
            coworker_engine_bindings: Vec::new(),
            conversations: vec![SyncedConversationSummary {
                id: "conv-1".into(),
                title: "Eigna".into(),
                coworker_id: "cw-general".into(),
                preview: "Hello across devices".into(),
                updated_at: "12:00".into(),
                group_id: None,
            }],
            deleted_bot_ids: Vec::new(),
            deleted_group_ids: Vec::new(),
            routines: Vec::new(),
            deleted_routine_ids: Vec::new(),
            messages_by_conversation: msgs,
        };
        let fixed_nonce = [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c,
        ];
        let wire_b64 = seal_bot_sync_snapshot_with_nonce(
            "org-eigna-1",
            "alex@example.com",
            &golden_snap,
            fixed_nonce,
        )
        .unwrap();
        // Deterministic re-sealing produces identical base64 ciphertext.
        let wire_b64_repeat = seal_bot_sync_snapshot_with_nonce(
            "ORG-EIGNA-1",
            "Alex@Example.com",
            &golden_snap,
            fixed_nonce,
        )
        .unwrap();
        assert_eq!(wire_b64, wire_b64_repeat);
        let raw = B64.decode(&wire_b64).unwrap();
        assert_eq!(&raw[0..4], b"EGS1");
        assert_eq!(&raw[4..16], &fixed_nonce);
        let reopened =
            open_bot_sync_snapshot("org-eigna-1", "alex@example.com", &wire_b64).unwrap();
        assert_eq!(reopened, golden_snap);
    }

    #[test]
    fn merge_synced_bots_reconciles_cross_org_video_model_locks_orchestrator_and_enforces_delete_tombstones(
    ) {
        use crate::api::{EignaModelTier, ModelItem};
        use crate::engines::{ReasoningEffort, SpeedTier};
        use crate::state::{CloudVmPowerState, SandboxRuntimeMode};

        // Device B is signed into `eigna-recursive` with active media model `eigna-media-studio-video-v1`.
        let mut device_b = AppState::bootstrap();
        device_b.models = vec![
            ModelItem {
                id: "eigna-base".into(),
                name: "Eigna Base".into(),
                kind: "base".into(),
                version: "v1".into(),
                tier: EignaModelTier::Base,
                status: "ready".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                business: None,
                variant: None,
                pack_kind: None,
                readiness: None,
                missing: Vec::new(),
                serving_state: None,
                capabilities: None,
                protocol_uri: None,
                hardware: None,
                base_models: Vec::new(),
            },
            ModelItem {
                id: "eigna-media-studio-video-v1".into(),
                name: "Media Studio Video".into(),
                kind: "media".into(),
                version: "v1".into(),
                tier: EignaModelTier::Company,
                status: "ready".into(),
                auto_learning_units: 0,
                auto_learning_target: 100,
                business: Some("media".into()),
                variant: None,
                pack_kind: Some("media".into()),
                readiness: None,
                missing: Vec::new(),
                serving_state: None,
                capabilities: None,
                protocol_uri: None,
                hardware: None,
                base_models: Vec::new(),
            },
        ];

        // Remote snapshot from an older device carries legacy name `"Eigna"` on cw-general and
        // stale cross-org video pin `wl-31-video-v2.1` on `Video maker`, plus an attempted tombstone on cw-general.
        let remote_with_stale_model = BotSyncSnapshot {
            schema_version: BOT_SYNC_SCHEMA_V1.into(),
            exported_at_epoch: 100,
            coworkers: vec![
                CoWorker {
                    id: ORCHESTRATOR_BOT_ID.into(),
                    name: "Eigna".into(),
                    role: "Default orchestrator".into(),
                    status: "idle".into(),
                    responsibilities: vec!["Runs tasks".into()],
                    ownerless: false,
                    outfit_id: Some("b01".into()),
                    custom_avatar_b64: None,
                    system_prompt: None,
                    model_id: None,
                    harness_id: None,
                    reasoning_effort: ReasoningEffort::Medium,
                    speed_tier: SpeedTier::Standard,
                    runtime_mode: SandboxRuntimeMode::LocalFree,
                    cloud_vm_state: CloudVmPowerState::LocalOnly,
                    host_device_id: None,
                    is_orchestrator: true,
                    pinned: true,
                    voice_id: None,
                    inherit_host_skills: true,
                    auto_approve_permissions: true,
                    parent_bot_id: None,
                },
                CoWorker {
                    id: "cw-video-maker".into(),
                    name: "Video maker".into(),
                    role: "Video producer".into(),
                    status: "idle".into(),
                    responsibilities: vec!["Generates videos".into()],
                    ownerless: false,
                    outfit_id: Some("b04".into()),
                    custom_avatar_b64: None,
                    system_prompt: None,
                    model_id: Some("wl-31-video-v2.1".into()),
                    harness_id: None,
                    reasoning_effort: ReasoningEffort::Medium,
                    speed_tier: SpeedTier::Standard,
                    runtime_mode: SandboxRuntimeMode::EignaCloud,
                    cloud_vm_state: CloudVmPowerState::Awake,
                    host_device_id: None,
                    is_orchestrator: false,
                    pinned: true,
                    voice_id: Some("eigna-atlas".into()),
                    inherit_host_skills: true,
                    auto_approve_permissions: true,
                    parent_bot_id: None,
                },
            ],
            groups: Vec::new(),
            coworker_engine_bindings: vec![AgentEngineBinding {
                agent_id: "cw-video-maker".into(),
                engine_account_id: Some(EIGNA_ACCOUNT_ENGINE_ID.into()),
                model_override: Some("wl-31-video-v2.1".into()),
                reasoning_effort: ReasoningEffort::Medium,
                speed_tier: SpeedTier::Standard,
                auto_approve_permissions: true,
                updated_at: Some("Now".into()),
            }],
            conversations: vec![SyncedConversationSummary {
                id: "conv-video-1".into(),
                title: "Video clips".into(),
                coworker_id: "cw-video-maker".into(),
                preview: "Ready".into(),
                updated_at: "Now".into(),
                group_id: None,
            }],
            deleted_bot_ids: vec![ORCHESTRATOR_BOT_ID.into()],
            deleted_group_ids: Vec::new(),
            routines: Vec::new(),
            deleted_routine_ids: Vec::new(),
            messages_by_conversation: BTreeMap::new(),
        };

        let report = merge_synced_bots_snapshot(&mut device_b, &remote_with_stale_model);
        assert!(report.any_local_state_change());
        // Orchestrator Bot cannot be tombstoned and always locks to "Orchestrator Bot".
        assert_eq!(
            device_b
                .coworker_by_id(ORCHESTRATOR_BOT_ID)
                .map(|c| c.name.as_str()),
            Some(ORCHESTRATOR_BOT_NAME)
        );
        assert!(!device_b
            .deleted_bot_ids
            .iter()
            .any(|id| id == ORCHESTRATOR_BOT_ID));
        // Stale cross-org video model pin automatically migrated to active org's video model!
        assert_eq!(
            device_b
                .coworker_by_id("cw-video-maker")
                .and_then(|c| c.model_id.as_deref()),
            Some("eigna-media-studio-video-v1")
        );
        assert_eq!(
            device_b
                .engine_binding_for("cw-video-maker")
                .and_then(|b| b.model_override.as_deref()),
            Some("eigna-media-studio-video-v1")
        );

        // Now delete `cw-video-maker` on Device B and merge the stale remote snapshot again:
        // tombstone MUST prevent resurrection across devices!
        assert!(device_b.delete_coworker("cw-video-maker"));
        let _report_after_del = merge_synced_bots_snapshot(&mut device_b, &remote_with_stale_model);
        assert!(device_b.coworker_by_id("cw-video-maker").is_none());
        assert!(device_b.conversation_by_id("conv-video-1").is_none());
        assert!(!device_b
            .coworker_engine_bindings
            .iter()
            .any(|b| b.agent_id == "cw-video-maker"));
        assert!(device_b
            .deleted_bot_ids
            .contains(&"cw-video-maker".to_string()));
    }

    #[test]
    fn bot_and_group_routines_roundtrip_encrypted_bot_sync_and_honor_tombstones() {
        let mut device_a = AppState::bootstrap();
        let mut coding = device_a.coworkers[0].clone();
        coding.id = "cw-coding".into();
        coding.name = "Code Specialist".into();
        coding.is_orchestrator = false;
        device_a.coworkers.push(coding);
        let group = device_a
            .create_bot_group(
                "Launch Squad".into(),
                vec![ORCHESTRATOR_BOT_ID.to_string(), "cw-coding".into()],
            )
            .unwrap();
        device_a.routines.push(RoutineSummary {
            id: "rtn-bot-inbox".into(),
            agent_id: ORCHESTRATOR_BOT_ID.into(),
            bot_id: Some(ORCHESTRATOR_BOT_ID.into()),
            group_id: None,
            schedule: "Every 30m (*/30 * * * *)".into(),
            cron: Some("*/30 * * * *".into()),
            interval_minutes: None,
            timezone: "Local".into(),
            instruction: "Every 30 minutes check Gmail and draft replies".into(),
            title: Some("Inbox check".into()),
            channel: crate::routines::RoutineChannel {
                id: "conv-1".into(),
                name: Some(ORCHESTRATOR_BOT_NAME.into()),
                title: Some("Inbox check".into()),
                gone: false,
            },
            enabled: true,
            run_when_offline: true,
            cloud_synced: false,
            target_vm_id: None,
            next_run_at: "Every 30 minutes".into(),
            last_run: None,
            last_run_epoch_secs: Some(1_796_720_400),
            last_summary: Some("Drafted 2 replies".into()),
        });
        device_a.routines.push(RoutineSummary {
            id: "rtn-group-standup".into(),
            agent_id: ORCHESTRATOR_BOT_ID.into(),
            bot_id: None,
            group_id: Some(group.id.clone()),
            schedule: "Weekdays 8:30 (30 8 * * 1-5)".into(),
            cron: Some("30 8 * * 1-5".into()),
            interval_minutes: None,
            timezone: "Local".into(),
            instruction: "Weekdays at 8:30 run Launch Squad standup summary".into(),
            title: Some("Launch standup".into()),
            channel: crate::routines::RoutineChannel {
                id: group.active_conversation_id.clone().unwrap_or_default(),
                name: Some(group.name.clone()),
                title: Some("Launch standup".into()),
                gone: false,
            },
            enabled: true,
            run_when_offline: true,
            cloud_synced: false,
            target_vm_id: None,
            next_run_at: "Weekdays 08:30".into(),
            last_run: None,
            last_run_epoch_secs: None,
            last_summary: None,
        });

        let snap = BotSyncSnapshot::from_state(&device_a);
        assert_eq!(snap.routines.len(), 2);
        let sealed = seal_bot_sync_snapshot("org-eigna-1", "alex@acme.example", &snap).unwrap();
        let opened = open_bot_sync_snapshot("org-eigna-1", "alex@acme.example", &sealed).unwrap();
        assert_eq!(opened.routines.len(), 2);

        let mut device_b = AppState::bootstrap();
        let report = merge_synced_bots_snapshot(&mut device_b, &opened);
        assert_eq!(report.added_routines, 2);
        assert_eq!(device_b.routines_for_bot(ORCHESTRATOR_BOT_ID).len(), 1);
        assert_eq!(device_b.routines_for_group(&group.id).len(), 1);

        // Deleting a routine on Device B tombstones it and prevents resurrection from stale snapshot.
        assert!(device_b.delete_routine("rtn-bot-inbox"));
        let _ = merge_synced_bots_snapshot(&mut device_b, &opened);
        assert!(device_b.routines_for_bot(ORCHESTRATOR_BOT_ID).is_empty());
        assert_eq!(device_b.routines_for_group(&group.id).len(), 1);
        assert!(device_b
            .deleted_routine_ids
            .contains(&"rtn-bot-inbox".to_string()));

        // Backwards compatibility: old snapshot JSON lacking `routines` / `deletedRoutineIds` decodes cleanly.
        let legacy_json = r#"{
            "schemaVersion": "eigna_bots_sync_v1",
            "exportedAtEpoch": 1765100000,
            "coworkers": [],
            "groups": [],
            "coworkerEngineBindings": [],
            "conversations": [],
            "deletedBotIds": [],
            "deletedGroupIds": []
        }"#;
        let legacy_snap: BotSyncSnapshot = serde_json::from_str(legacy_json).unwrap();
        assert!(legacy_snap.routines.is_empty());
        assert!(legacy_snap.deleted_routine_ids.is_empty());
    }

    #[test]
    fn bot_sync_round_trip_preserves_sub_bot_parent_and_normalizes_shared_vm_topology() {
        let mut device_a = AppState::bootstrap();
        device_a.cloud_quota.plan = crate::state::CloudPlanTier::ProCloud;
        device_a.cloud_quota.credit_balance_cents = 5000;
        device_a
            .set_coworker_runtime_mode(ORCHESTRATOR_BOT_ID, SandboxRuntimeMode::EignaCloud)
            .unwrap();
        if let Some(orch) = device_a
            .coworkers
            .iter_mut()
            .find(|c| c.id == ORCHESTRATOR_BOT_ID)
        {
            orch.cloud_vm_state = CloudVmPowerState::Awake;
        }
        let conv_id = device_a.selected_conversation_id.clone();
        let (sub_bot, _, _) = device_a
            .spawn_bot_from_directive(
                ORCHESTRATOR_BOT_ID,
                &conv_id,
                crate::bot_spawner::SpawnBotDirective {
                    name: "ContratoAnalista".into(),
                    role: "Smart Contract Auditor".into(),
                    instructions: "Inspect router invariants.".into(),
                    outfit_id: None,
                    harness: None,
                    model: None,
                },
            )
            .unwrap();

        let snap = BotSyncSnapshot::from_state(&device_a);
        let sealed = seal_bot_sync_snapshot("org-eigna-1", "alex@example.com", &snap).unwrap();
        let opened = open_bot_sync_snapshot("org-eigna-1", "alex@example.com", &sealed).unwrap();

        let mut device_b = AppState::bootstrap();
        device_b.cloud_quota.plan = crate::state::CloudPlanTier::ProCloud;
        let _ = merge_synced_bots_snapshot(&mut device_b, &opened);

        assert_eq!(device_b.top_level_coworkers().len(), 1);
        let synced_sub = device_b
            .coworker_by_id(&sub_bot.id)
            .expect("Sub-Bot must sync across devices");
        assert_eq!(
            synced_sub.parent_bot_id.as_deref(),
            Some(ORCHESTRATOR_BOT_ID)
        );
        assert!(!synced_sub.pinned);
        assert_eq!(synced_sub.runtime_mode, SandboxRuntimeMode::EignaCloud);
        assert_eq!(synced_sub.cloud_vm_state, CloudVmPowerState::Awake);
        assert_eq!(device_b.cloud_quota.active_cloud_vms, 1);
    }

    #[test]
    fn open_bot_sync_snapshot_for_candidates_decrypts_across_org_switch() {
        let state = AppState::bootstrap();
        let snap = BotSyncSnapshot::from_state(&state);
        let sealed = seal_bot_sync_snapshot("org-a", "alex@acme.example", &snap).unwrap();
        let opened = open_bot_sync_snapshot_for_candidates(
            "org-b",
            &["org-a".to_string(), "org-c".to_string()],
            "alex@acme.example",
            &sealed,
        )
        .expect("switching active org must still decrypt the person's synced Bots");
        assert_eq!(opened.coworkers.len(), snap.coworkers.len());
    }
}
