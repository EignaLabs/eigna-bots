//! Zero-Knowledge Cloud Vault Sync Client (`/v1/vault/public-key` and `/v1/vault/records`).
//!
//! Connects `Eigna Bots` to the live Eigna gateway zero-knowledge vault contract:
//! - `PUT /v1/vault/public-key` and `GET /v1/vault/public-key`
//! - `PUT /v1/vault/records/{record_id}`
//! - `GET /v1/vault/records` (optional `?kind=...&limit=...`)
//! - `GET /v1/vault/records/{record_id}`
//! - `DELETE /v1/vault/records/{record_id}`
//!
//! Security invariants:
//! - Private key material (`x25519_sk`, `mlkem1024_dk`, `ed25519_seed`, `mldsa87_seed`)
//!   NEVER leaves the local device.
//! - Conversation messages, notes, images, and transcripts are sealed locally via
//!   `zk_data::seal_client_record` (`X25519 + ML-KEM-1024 + Ed25519 + ML-DSA-87 +
//!   HKDF-SHA-384 + AES-256-GCM`) BEFORE any HTTP payload is constructed.
//! - Fetched records are verified (fingerprint, ciphertext SHA-256, URI, AAD, composite
//!   signatures) and decrypted locally only with the client's private keypair.

use crate::api::{
    ChatMessage, EIGNA_ORIGIN_HEADER_VALUE, EIGNA_PROTOCOL_HEADER, EIGNA_PROTOCOL_HEADER_VALUE,
};
use crate::pq_vault::{install_pq_tls_provider, PqVaultIdentity};
use crate::zk_data::{
    compute_server_ciphertext_sha256, open_client_envelope, seal_client_record, ZkRecordKind,
};
use eigna_protocol::{EignaEnvelope, EignaIdentity, EignaPublicIdentity, SUITE_ID_V1};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

pub const VAULT_PUBLIC_KEY_PATH: &str = "/v1/vault/public-key";
pub const VAULT_RECORDS_PATH: &str = "/v1/vault/records";
pub const USER_VM_SECRETS_RECORD_ID: &str = "user-vm-secrets";
pub const MAX_VAULT_ENVELOPE_BYTES: usize = 256 * 1024;
pub const MAX_VAULT_LIST_LIMIT: usize = 100;

/// Strict record identifier validator matching the Eigna gateway vault contract.
pub fn valid_vault_record_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Converts an arbitrary local ID (conversation/message/transcript) into a valid vault record ID.
pub fn sanitize_vault_record_id(prefix: &str, raw_id: &str) -> String {
    let mut out = String::with_capacity(prefix.len() + raw_id.len() + 1);
    for ch in format!("{prefix}-{raw_id}").chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
            out.push(ch);
        } else {
            out.push('-');
        }
    }
    while out.contains("..") {
        out = out.replace("..", ".");
    }
    let trimmed = out
        .trim_matches(|c: char| !c.is_ascii_alphanumeric())
        .chars()
        .take(128)
        .collect::<String>();
    if valid_vault_record_id(&trimmed) {
        trimmed
    } else {
        "rec-0".to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultPublicKeyRecord {
    pub suite: String,
    pub fingerprint: String,
    pub public_identity: EignaPublicIdentity,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultRecordSummary {
    pub record_id: String,
    pub kind: String,
    pub uri: String,
    pub owner_fingerprint: String,
    pub ciphertext_sha256: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultRecordFull {
    pub record_id: String,
    pub kind: String,
    pub uri: String,
    pub owner_fingerprint: String,
    pub ciphertext_sha256: String,
    pub envelope: EignaEnvelope,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct VaultRecordListResponse {
    object: String,
    data: Vec<VaultRecordSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct VaultDeleteResponse {
    deleted: bool,
    record_id: String,
}

#[derive(Debug, Serialize)]
struct PutPublicKeyPayload<'a> {
    public_identity: &'a EignaPublicIdentity,
}

#[derive(Debug, Serialize)]
struct PutRecordPayload<'a> {
    kind: &'a str,
    envelope: &'a EignaEnvelope,
}

/// Locally decrypted vault record returned after verifying server metadata and opening locally.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecryptedVaultRecord {
    pub record_id: String,
    pub kind: ZkRecordKind,
    pub content_type: String,
    pub plaintext: Vec<u8>,
    pub uri: String,
    pub owner_fingerprint: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Outbound HTTP request description for `VaultHttpTransport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultHttpRequest {
    pub method: &'static str,
    pub path: String,
    pub query: Option<String>,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

/// Raw HTTP response returned by `VaultHttpTransport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultHttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Pluggable HTTP transport so unit tests exercise the full client with zero network calls.
pub trait VaultHttpTransport {
    fn send(&self, req: &VaultHttpRequest) -> Result<VaultHttpResponse, String>;
}

impl<T: VaultHttpTransport + ?Sized> VaultHttpTransport for &T {
    fn send(&self, req: &VaultHttpRequest) -> Result<VaultHttpResponse, String> {
        (**self).send(req)
    }
}

/// Production HTTP transport backed by `reqwest::blocking::Client` with PQ-TLS enabled.
#[derive(Debug, Clone)]
pub struct ReqwestVaultTransport {
    gateway_url: String,
    client: reqwest::blocking::Client,
}

impl ReqwestVaultTransport {
    pub fn new(gateway_url: impl Into<String>) -> Result<Self, String> {
        install_pq_tls_provider();
        let clean = gateway_url.into().trim().trim_end_matches('/').to_string();
        if clean.is_empty() {
            return Err("Gateway URL cannot be empty.".into());
        }
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        Ok(Self {
            gateway_url: clean,
            client,
        })
    }
}

impl VaultHttpTransport for ReqwestVaultTransport {
    fn send(&self, req: &VaultHttpRequest) -> Result<VaultHttpResponse, String> {
        let mut url = format!("{}{}", self.gateway_url, req.path);
        if let Some(q) = req.query.as_deref().filter(|s| !s.is_empty()) {
            url.push('?');
            url.push_str(q);
        }

        let mut builder = match req.method {
            "GET" => self.client.get(&url),
            "PUT" => self.client.put(&url),
            "DELETE" => self.client.delete(&url),
            other => return Err(format!("Unsupported vault HTTP method: {other}")),
        };
        for (name, value) in &req.headers {
            builder = builder.header(name.as_str(), value.as_str());
        }
        if let Some(body) = &req.body {
            builder = builder.body(body.clone());
        }

        let resp = builder
            .send()
            .map_err(|e| format!("Vault request {} {} failed: {e}", req.method, req.path))?;
        let status = resp.status().as_u16();
        let body = resp
            .bytes()
            .map_err(|e| format!("Failed reading vault response from {}: {e}", req.path))?
            .to_vec();
        Ok(VaultHttpResponse { status, body })
    }
}

/// Zero-knowledge vault sync client communicating with `/v1/vault/public-key` and `/v1/vault/records`.
#[derive(Debug, Clone)]
pub struct VaultSyncClient<T: VaultHttpTransport> {
    session_cookie: String,
    origin: String,
    transport: T,
}

impl VaultSyncClient<ReqwestVaultTransport> {
    /// Creates a live PQ-TLS vault sync client bound to `gateway_url` and the member `session_cookie`.
    pub fn live(gateway_url: &str, session_cookie: &str) -> Result<Self, String> {
        let transport = ReqwestVaultTransport::new(gateway_url)?;
        Self::with_transport(session_cookie, transport)
    }
}

impl<T: VaultHttpTransport> VaultSyncClient<T> {
    pub fn with_transport(session_cookie: &str, transport: T) -> Result<Self, String> {
        let cookie = session_cookie.trim();
        if cookie.is_empty() {
            return Err("Session cookie is required for zero-knowledge vault sync.".into());
        }
        Ok(Self {
            session_cookie: cookie.to_string(),
            origin: EIGNA_ORIGIN_HEADER_VALUE.to_string(),
            transport,
        })
    }

    fn base_headers(&self, include_json_content_type: bool) -> Vec<(String, String)> {
        let mut headers = vec![
            ("Accept".into(), "application/json".into()),
            ("Cookie".into(), self.session_cookie.clone()),
            ("Origin".into(), self.origin.clone()),
            (
                EIGNA_PROTOCOL_HEADER.into(),
                EIGNA_PROTOCOL_HEADER_VALUE.into(),
            ),
        ];
        if include_json_content_type {
            headers.push(("Content-Type".into(), "application/json".into()));
        }
        headers
    }

    /// Registers ONLY the user's PQ public key (`X25519 + ML-KEM-1024 + Ed25519 + ML-DSA-87`)
    /// with `PUT /v1/vault/public-key` and verifies the returned fingerprint matches locally.
    pub fn register_public_key(
        &self,
        identity: &EignaIdentity,
    ) -> Result<VaultPublicKeyRecord, String> {
        let public_identity = identity.public_identity();
        let expected_fp = identity.fingerprint();
        let body = serde_json::to_vec(&PutPublicKeyPayload {
            public_identity: &public_identity,
        })
        .map_err(|e| format!("Failed serializing public identity: {e}"))?;

        let resp = self.transport.send(&VaultHttpRequest {
            method: "PUT",
            path: VAULT_PUBLIC_KEY_PATH.into(),
            query: None,
            headers: self.base_headers(true),
            body: Some(body),
        })?;
        if resp.status != 200 {
            return Err(format!(
                "Vault public-key registration returned HTTP {}.",
                resp.status
            ));
        }
        let record: VaultPublicKeyRecord = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("Invalid vault public-key response: {e}"))?;
        if record.suite != SUITE_ID_V1
            || record.fingerprint != expected_fp
            || record.public_identity != public_identity
        {
            return Err(
                "Vault public-key response fingerprint or key mismatch (failed closed).".into(),
            );
        }
        Ok(record)
    }

    /// Fetches the registered public identity from `GET /v1/vault/public-key`.
    pub fn fetch_public_key(&self) -> Result<Option<VaultPublicKeyRecord>, String> {
        let resp = self.transport.send(&VaultHttpRequest {
            method: "GET",
            path: VAULT_PUBLIC_KEY_PATH.into(),
            query: None,
            headers: self.base_headers(false),
            body: None,
        })?;
        if resp.status == 404 {
            return Ok(None);
        }
        if resp.status != 200 {
            return Err(format!(
                "Vault public-key fetch returned HTTP {}.",
                resp.status
            ));
        }
        let record: VaultPublicKeyRecord = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("Invalid vault public-key response: {e}"))?;
        if record.suite != SUITE_ID_V1 {
            return Err(format!("Unsupported vault key suite: {}", record.suite));
        }
        let computed_fp = record
            .public_identity
            .fingerprint()
            .map_err(|e| format!("Invalid vault public identity: {e}"))?;
        if computed_fp != record.fingerprint {
            return Err("Vault public-key fingerprint verification failed.".into());
        }
        Ok(Some(record))
    }

    /// Seals plaintext locally with `zk_data::seal_client_record` BEFORE constructing the
    /// ciphertext-only `PUT /v1/vault/records/{record_id}` request.
    pub fn seal_and_put_record(
        &self,
        identity: &EignaIdentity,
        org_id: &str,
        record_id: &str,
        kind: ZkRecordKind,
        content_type: &str,
        plaintext: &[u8],
    ) -> Result<VaultRecordSummary, String> {
        let clean_id = record_id.trim();
        if !valid_vault_record_id(clean_id) {
            return Err(format!("Invalid vault record_id: {clean_id:?}"));
        }

        let sealed = seal_client_record(identity, org_id, clean_id, kind, content_type, plaintext)?;
        let expected_server_ct_sha = compute_server_ciphertext_sha256(&sealed.envelope)?;
        let envelope_bytes = serde_json::to_vec(&sealed.envelope)
            .map_err(|e| format!("Failed serializing encrypted envelope: {e}"))?;
        if envelope_bytes.len() > MAX_VAULT_ENVELOPE_BYTES {
            return Err(format!(
                "Encrypted record exceeds maximum vault envelope size ({} bytes).",
                MAX_VAULT_ENVELOPE_BYTES
            ));
        }

        let body = serde_json::to_vec(&PutRecordPayload {
            kind: kind.as_str(),
            envelope: &sealed.envelope,
        })
        .map_err(|e| format!("Failed serializing vault record payload: {e}"))?;

        let resp = self.transport.send(&VaultHttpRequest {
            method: "PUT",
            path: format!("{VAULT_RECORDS_PATH}/{clean_id}"),
            query: None,
            headers: self.base_headers(true),
            body: Some(body),
        })?;
        if resp.status != 200 {
            return Err(format!(
                "Vault record upload returned HTTP {} for {clean_id}.",
                resp.status
            ));
        }

        let summary: VaultRecordSummary = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("Invalid vault record summary response: {e}"))?;
        if summary.record_id != clean_id
            || summary.kind != kind.as_str()
            || summary.uri != sealed.uri
            || summary.owner_fingerprint != identity.fingerprint()
            || summary.ciphertext_sha256 != expected_server_ct_sha
        {
            return Err("Vault record upload receipt mismatch (failed closed).".into());
        }
        Ok(summary)
    }

    /// Seals and syncs a single conversation message as an encrypted `chat_text` record.
    pub fn seal_and_put_chat_message(
        &self,
        identity: &EignaIdentity,
        org_id: &str,
        conversation_id: &str,
        message: &ChatMessage,
    ) -> Result<VaultRecordSummary, String> {
        let record_id =
            sanitize_vault_record_id("chat", &format!("{conversation_id}-{}", message.id));
        let payload = serde_json::to_vec(&serde_json::json!({
            "conversation_id": conversation_id,
            "message": message,
        }))
        .map_err(|e| format!("Failed serializing chat message for sealing: {e}"))?;
        self.seal_and_put_record(
            identity,
            org_id,
            &record_id,
            ZkRecordKind::ChatText,
            "application/json",
            &payload,
        )
    }

    /// Seals and syncs a plain-text or Markdown note as an encrypted `note` record.
    pub fn seal_and_put_note(
        &self,
        identity: &EignaIdentity,
        org_id: &str,
        note_id: &str,
        markdown_text: &str,
    ) -> Result<VaultRecordSummary, String> {
        let record_id = sanitize_vault_record_id("note", note_id);
        self.seal_and_put_record(
            identity,
            org_id,
            &record_id,
            ZkRecordKind::Note,
            "text/markdown; charset=utf-8",
            markdown_text.as_bytes(),
        )
    }

    /// Seals and syncs raw image bytes as an encrypted `image` record.
    pub fn seal_and_put_image(
        &self,
        identity: &EignaIdentity,
        org_id: &str,
        image_id: &str,
        mime_type: &str,
        image_bytes: &[u8],
    ) -> Result<VaultRecordSummary, String> {
        let record_id = sanitize_vault_record_id("img", image_id);
        self.seal_and_put_record(
            identity,
            org_id,
            &record_id,
            ZkRecordKind::Image,
            mime_type,
            image_bytes,
        )
    }

    /// Seals and syncs the user's reusable VM Vault secrets under `/v1/vault/records/user-vm-secrets`.
    pub fn seal_and_put_user_vault_secrets(
        &self,
        identity: &EignaIdentity,
        org_id: &str,
        secrets: &std::collections::BTreeMap<String, String>,
    ) -> Result<VaultRecordSummary, String> {
        let payload = serde_json::to_vec(secrets)
            .map_err(|e| format!("Failed serializing user vault secrets for sealing: {e}"))?;
        self.seal_and_put_record(
            identity,
            org_id,
            USER_VM_SECRETS_RECORD_ID,
            ZkRecordKind::DocumentBlob,
            "application/json",
            &payload,
        )
    }

    /// Fetches and locally decrypts `/v1/vault/records/user-vm-secrets`.
    pub fn fetch_and_open_user_vault_secrets(
        &self,
        identity: &EignaIdentity,
        expected_org_id: &str,
    ) -> Result<Option<std::collections::BTreeMap<String, String>>, String> {
        let Some(rec) =
            self.fetch_and_open_record(identity, expected_org_id, USER_VM_SECRETS_RECORD_ID)?
        else {
            return Ok(None);
        };
        let map: std::collections::BTreeMap<String, String> =
            serde_json::from_slice(&rec.plaintext)
                .map_err(|e| format!("Invalid decrypted user vault secrets JSON: {e}"))?;
        Ok(Some(map))
    }

    /// Lists encrypted record summaries via `GET /v1/vault/records`.
    pub fn list_records(
        &self,
        kind: Option<ZkRecordKind>,
        limit: Option<usize>,
    ) -> Result<Vec<VaultRecordSummary>, String> {
        let mut params = Vec::new();
        if let Some(k) = kind {
            params.push(format!("kind={}", k.as_str()));
        }
        if let Some(l) = limit {
            params.push(format!("limit={}", l.clamp(1, MAX_VAULT_LIST_LIMIT)));
        }
        let query = if params.is_empty() {
            None
        } else {
            Some(params.join("&"))
        };
        let resp = self.transport.send(&VaultHttpRequest {
            method: "GET",
            path: VAULT_RECORDS_PATH.into(),
            query,
            headers: self.base_headers(false),
            body: None,
        })?;
        if resp.status != 200 {
            return Err(format!("Vault record list returned HTTP {}.", resp.status));
        }
        let parsed: VaultRecordListResponse = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("Invalid vault record list response: {e}"))?;
        if parsed.object != "list" {
            return Err(format!("Unexpected vault list object: {}", parsed.object));
        }
        Ok(parsed.data)
    }

    /// Fetches `GET /v1/vault/records/{record_id}`, verifies metadata and ciphertext digest,
    /// and decrypts the envelope strictly locally with `identity`.
    pub fn fetch_and_open_record(
        &self,
        identity: &EignaIdentity,
        expected_org_id: &str,
        record_id: &str,
    ) -> Result<Option<DecryptedVaultRecord>, String> {
        let clean_id = record_id.trim();
        if !valid_vault_record_id(clean_id) {
            return Err(format!("Invalid vault record_id: {clean_id:?}"));
        }
        let resp = self.transport.send(&VaultHttpRequest {
            method: "GET",
            path: format!("{VAULT_RECORDS_PATH}/{clean_id}"),
            query: None,
            headers: self.base_headers(false),
            body: None,
        })?;
        if resp.status == 404 {
            return Ok(None);
        }
        if resp.status != 200 {
            return Err(format!(
                "Vault record fetch returned HTTP {} for {clean_id}.",
                resp.status
            ));
        }
        let full: VaultRecordFull = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("Invalid vault record response: {e}"))?;
        if full.record_id != clean_id {
            return Err("Vault record_id mismatch in server response (failed closed).".into());
        }
        let kind = ZkRecordKind::from_wire(&full.kind)
            .ok_or_else(|| format!("Unsupported vault record kind: {}", full.kind))?;
        let computed_ct_sha = compute_server_ciphertext_sha256(&full.envelope)?;
        if full.ciphertext_sha256 != computed_ct_sha {
            return Err("Vault record ciphertext_sha256 mismatch (failed closed).".into());
        }
        if full.owner_fingerprint != identity.fingerprint() || full.uri != full.envelope.uri {
            return Err("Vault record owner or URI metadata mismatch (failed closed).".into());
        }

        let (content_type, plaintext) =
            open_client_envelope(identity, expected_org_id, clean_id, kind, &full.envelope)?;

        Ok(Some(DecryptedVaultRecord {
            record_id: full.record_id,
            kind,
            content_type,
            plaintext,
            uri: full.uri,
            owner_fingerprint: full.owner_fingerprint,
            created_at: full.created_at,
            updated_at: full.updated_at,
        }))
    }

    /// Deletes a record via `DELETE /v1/vault/records/{record_id}`.
    pub fn delete_record(&self, record_id: &str) -> Result<bool, String> {
        let clean_id = record_id.trim();
        if !valid_vault_record_id(clean_id) {
            return Err(format!("Invalid vault record_id: {clean_id:?}"));
        }
        let resp = self.transport.send(&VaultHttpRequest {
            method: "DELETE",
            path: format!("{VAULT_RECORDS_PATH}/{clean_id}"),
            query: None,
            headers: self.base_headers(false),
            body: None,
        })?;
        if resp.status == 404 {
            return Ok(false);
        }
        if resp.status != 200 {
            return Err(format!(
                "Vault record delete returned HTTP {} for {clean_id}.",
                resp.status
            ));
        }
        let parsed: VaultDeleteResponse = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("Invalid vault delete response: {e}"))?;
        Ok(parsed.deleted && parsed.record_id == clean_id)
    }
}

/// Loads the local device PQ identity from `config_dir` and registers ONLY its public key
/// with `PUT <gateway_url>/v1/vault/public-key`.
pub fn sync_local_public_key_to_gateway(
    config_dir: &Path,
    gateway_url: &str,
    session_cookie: &str,
) -> Result<VaultPublicKeyRecord, String> {
    let vault_id = PqVaultIdentity::load_or_create(config_dir)?;
    let client = VaultSyncClient::live(gateway_url, session_cookie)?;
    client.register_public_key(vault_id.inner_identity())
}

/// Loads the local device PQ identity from `config_dir`, seals a record locally, and uploads
/// only the ciphertext envelope to `PUT <gateway_url>/v1/vault/records/{record_id}`.
#[allow(clippy::too_many_arguments)]
pub fn sync_encrypted_record_to_gateway(
    config_dir: &Path,
    gateway_url: &str,
    session_cookie: &str,
    org_id: &str,
    record_id: &str,
    kind: ZkRecordKind,
    content_type: &str,
    plaintext: &[u8],
) -> Result<VaultRecordSummary, String> {
    let vault_id = PqVaultIdentity::load_or_create(config_dir)?;
    let client = VaultSyncClient::live(gateway_url, session_cookie)?;
    client.seal_and_put_record(
        vault_id.inner_identity(),
        org_id,
        record_id,
        kind,
        content_type,
        plaintext,
    )
}

/// Seals and uploads the user's reusable VM Vault secrets to
/// `PUT <gateway_url>/v1/vault/records/user-vm-secrets`.
pub fn sync_user_vault_secrets_to_gateway(
    config_dir: &Path,
    gateway_url: &str,
    session_cookie: &str,
    org_id: &str,
    secrets: &std::collections::BTreeMap<String, String>,
) -> Result<VaultRecordSummary, String> {
    let vault_id = PqVaultIdentity::load_or_create(config_dir)?;
    let client = VaultSyncClient::live(gateway_url, session_cookie)?;
    client.seal_and_put_user_vault_secrets(vault_id.inner_identity(), org_id, secrets)
}

/// Fetches and locally decrypts `GET <gateway_url>/v1/vault/records/user-vm-secrets`.
pub fn pull_user_vault_secrets_from_gateway(
    config_dir: &Path,
    gateway_url: &str,
    session_cookie: &str,
    expected_org_id: &str,
) -> Result<Option<std::collections::BTreeMap<String, String>>, String> {
    let vault_id = PqVaultIdentity::load_or_create(config_dir)?;
    let client = VaultSyncClient::live(gateway_url, session_cookie)?;
    client.fetch_and_open_user_vault_secrets(vault_id.inner_identity(), expected_org_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD as B64;
    use base64::Engine;
    use eigna_protocol::verify_envelope_signatures;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    const MOCK_COOKIE: &str = "__Host-eigna=deadbeef0123456789deadbeef0123456789";

    #[derive(Default)]
    struct MockVaultServer {
        public_key: RefCell<Option<VaultPublicKeyRecord>>,
        records: RefCell<BTreeMap<String, VaultRecordFull>>,
        recorded_requests: RefCell<Vec<VaultHttpRequest>>,
        tamper_fetched_ciphertext: RefCell<bool>,
        tamper_fetched_sha256: RefCell<bool>,
    }

    impl MockVaultServer {
        fn header_value<'a>(req: &'a VaultHttpRequest, name: &str) -> Option<&'a str> {
            req.headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        }
    }

    impl VaultHttpTransport for MockVaultServer {
        fn send(&self, req: &VaultHttpRequest) -> Result<VaultHttpResponse, String> {
            self.recorded_requests.borrow_mut().push(req.clone());

            // Mirror gateway browser identity state: reject Authorization header.
            if Self::header_value(req, "Authorization").is_some() {
                return Ok(VaultHttpResponse {
                    status: 401,
                    body: br#"{"error":{"code":"unauthenticated"}}"#.to_vec(),
                });
            }
            if Self::header_value(req, "Cookie") != Some(MOCK_COOKIE) {
                return Ok(VaultHttpResponse {
                    status: 401,
                    body: br#"{"error":{"code":"unauthenticated"}}"#.to_vec(),
                });
            }
            if matches!(req.method, "PUT" | "DELETE")
                && Self::header_value(req, "Origin") != Some(EIGNA_ORIGIN_HEADER_VALUE)
            {
                return Ok(VaultHttpResponse {
                    status: 403,
                    body: br#"{"error":{"code":"forbidden"}}"#.to_vec(),
                });
            }

            match (req.method, req.path.as_str()) {
                ("PUT", VAULT_PUBLIC_KEY_PATH) => {
                    assert_eq!(
                        Self::header_value(req, "Content-Type"),
                        Some("application/json")
                    );
                    let raw: serde_json::Value =
                        serde_json::from_slice(req.body.as_deref().unwrap_or(&[]))
                            .map_err(|e| e.to_string())?;
                    let obj = raw.as_object().expect("json object");
                    assert_eq!(obj.len(), 1);
                    let pub_val = obj.get("public_identity").expect("public_identity field");
                    let pub_obj = pub_val.as_object().expect("public_identity object");
                    assert_eq!(pub_obj.len(), 5, "only 5 public identity fields permitted");
                    let public_identity: EignaPublicIdentity =
                        serde_json::from_value(pub_val.clone()).map_err(|e| e.to_string())?;
                    let fingerprint = public_identity.fingerprint().map_err(|e| e.to_string())?;
                    let rec = VaultPublicKeyRecord {
                        suite: SUITE_ID_V1.into(),
                        fingerprint,
                        public_identity,
                        updated_at: "2026-12-04T15:30:00.000000Z".into(),
                    };
                    *self.public_key.borrow_mut() = Some(rec.clone());
                    Ok(VaultHttpResponse {
                        status: 200,
                        body: serde_json::to_vec(&rec).unwrap(),
                    })
                }
                ("GET", VAULT_PUBLIC_KEY_PATH) => match self.public_key.borrow().as_ref() {
                    Some(rec) => Ok(VaultHttpResponse {
                        status: 200,
                        body: serde_json::to_vec(rec).unwrap(),
                    }),
                    None => Ok(VaultHttpResponse {
                        status: 404,
                        body: br#"{"error":{"code":"not_found"}}"#.to_vec(),
                    }),
                },
                ("GET", VAULT_RECORDS_PATH) => {
                    let mut filter_kind: Option<String> = None;
                    let mut limit: usize = 50;
                    if let Some(q) = &req.query {
                        for pair in q.split('&') {
                            if let Some((k, v)) = pair.split_once('=') {
                                if k == "kind" {
                                    filter_kind = Some(v.to_string());
                                } else if k == "limit" {
                                    limit = v.parse().unwrap_or(50);
                                }
                            }
                        }
                    }
                    let data: Vec<VaultRecordSummary> = self
                        .records
                        .borrow()
                        .values()
                        .filter(|r| filter_kind.as_deref().is_none_or(|fk| r.kind == fk))
                        .take(limit)
                        .map(|r| VaultRecordSummary {
                            record_id: r.record_id.clone(),
                            kind: r.kind.clone(),
                            uri: r.uri.clone(),
                            owner_fingerprint: r.owner_fingerprint.clone(),
                            ciphertext_sha256: r.ciphertext_sha256.clone(),
                            created_at: r.created_at.clone(),
                            updated_at: r.updated_at.clone(),
                        })
                        .collect();
                    Ok(VaultHttpResponse {
                        status: 200,
                        body: serde_json::to_vec(&serde_json::json!({
                            "object": "list",
                            "data": data,
                        }))
                        .unwrap(),
                    })
                }
                ("PUT", path) if path.starts_with("/v1/vault/records/") => {
                    let record_id = &path["/v1/vault/records/".len()..];
                    assert!(valid_vault_record_id(record_id));
                    assert_eq!(
                        Self::header_value(req, "Content-Type"),
                        Some("application/json")
                    );
                    let raw: serde_json::Value =
                        serde_json::from_slice(req.body.as_deref().unwrap_or(&[]))
                            .map_err(|e| e.to_string())?;
                    let obj = raw.as_object().expect("record payload object");
                    assert_eq!(obj.len(), 2, "must contain ONLY kind and envelope");
                    let kind = obj
                        .get("kind")
                        .and_then(|v| v.as_str())
                        .expect("kind string")
                        .to_string();
                    let envelope: EignaEnvelope =
                        serde_json::from_value(obj.get("envelope").unwrap().clone())
                            .map_err(|e| e.to_string())?;
                    if let Some(owner) = self.public_key.borrow().as_ref() {
                        assert_eq!(envelope.sender_fingerprint, owner.fingerprint);
                        verify_envelope_signatures(
                            &owner.public_identity,
                            &owner.public_identity,
                            &envelope,
                        )
                        .expect("server verifies Ed25519 + ML-DSA-87 envelope signatures");
                    }
                    let ciphertext_sha256 = compute_server_ciphertext_sha256(&envelope)?;
                    let full = VaultRecordFull {
                        record_id: record_id.to_string(),
                        kind: kind.clone(),
                        uri: envelope.uri.clone(),
                        owner_fingerprint: envelope.sender_fingerprint.clone(),
                        ciphertext_sha256: ciphertext_sha256.clone(),
                        envelope,
                        created_at: "2026-12-04T15:30:01.000000Z".into(),
                        updated_at: "2026-12-04T15:30:01.000000Z".into(),
                    };
                    let summary = VaultRecordSummary {
                        record_id: full.record_id.clone(),
                        kind: full.kind.clone(),
                        uri: full.uri.clone(),
                        owner_fingerprint: full.owner_fingerprint.clone(),
                        ciphertext_sha256: full.ciphertext_sha256.clone(),
                        created_at: full.created_at.clone(),
                        updated_at: full.updated_at.clone(),
                    };
                    self.records
                        .borrow_mut()
                        .insert(record_id.to_string(), full);
                    Ok(VaultHttpResponse {
                        status: 200,
                        body: serde_json::to_vec(&summary).unwrap(),
                    })
                }
                ("GET", path) if path.starts_with("/v1/vault/records/") => {
                    let record_id = &path["/v1/vault/records/".len()..];
                    let Some(mut full) = self.records.borrow().get(record_id).cloned() else {
                        return Ok(VaultHttpResponse {
                            status: 404,
                            body: br#"{"error":{"code":"not_found"}}"#.to_vec(),
                        });
                    };
                    if *self.tamper_fetched_ciphertext.borrow() {
                        let mut bytes = B64.decode(&full.envelope.ciphertext).unwrap();
                        bytes[0] ^= 0xff;
                        full.envelope.ciphertext = B64.encode(&bytes);
                        full.ciphertext_sha256 = compute_server_ciphertext_sha256(&full.envelope)?;
                    }
                    if *self.tamper_fetched_sha256.borrow() {
                        full.ciphertext_sha256 = "0".repeat(64);
                    }
                    Ok(VaultHttpResponse {
                        status: 200,
                        body: serde_json::to_vec(&full).unwrap(),
                    })
                }
                ("DELETE", path) if path.starts_with("/v1/vault/records/") => {
                    let record_id = &path["/v1/vault/records/".len()..];
                    assert!(req.body.is_none());
                    let removed = self.records.borrow_mut().remove(record_id).is_some();
                    if removed {
                        Ok(VaultHttpResponse {
                            status: 200,
                            body: serde_json::to_vec(&serde_json::json!({
                                "deleted": true,
                                "record_id": record_id,
                            }))
                            .unwrap(),
                        })
                    } else {
                        Ok(VaultHttpResponse {
                            status: 404,
                            body: br#"{"error":{"code":"not_found"}}"#.to_vec(),
                        })
                    }
                }
                _ => Ok(VaultHttpResponse {
                    status: 404,
                    body: br#"{"error":{"code":"not_found"}}"#.to_vec(),
                }),
            }
        }
    }

    #[test]
    fn registers_only_public_key_and_seals_messages_notes_images_and_transcripts_with_zero_plaintext(
    ) {
        let owner = EignaIdentity::generate().unwrap();
        let attacker = EignaIdentity::generate().unwrap();
        let server = MockVaultServer::default();
        let client = VaultSyncClient::with_transport(MOCK_COOKIE, &server).unwrap();

        // 1. Register public key (zero private material in outbound body).
        assert_eq!(client.fetch_public_key().unwrap(), None);
        let registered = client.register_public_key(&owner).unwrap();
        assert_eq!(registered.fingerprint, owner.fingerprint());
        assert_eq!(registered.public_identity, owner.public_identity());
        assert_eq!(client.fetch_public_key().unwrap(), Some(registered));

        let reg_body =
            String::from_utf8(server.recorded_requests.borrow()[1].body.clone().unwrap()).unwrap();
        for forbidden_secret_field in ["x25519_sk", "ed25519_seed", "mldsa87_seed", "mlkem1024_dk"]
        {
            assert!(
                !reg_body.contains(forbidden_secret_field),
                "private key field leaked: {forbidden_secret_field}"
            );
        }

        // 2. Seal & upload conversation message, note, binary image, and transcript.
        let chat_msg = ChatMessage {
            id: "msg-1".into(),
            role: "user".into(),
            content: "Confidential M&A term sheet for Project Aurora".into(),
            timestamp: "15:30".into(),
            engine_label: Some("Eigna Base".into()),
            routing_receipt: None,
            reasoning_content: None,
            handoffs: Vec::new(),
            sender_bot_id: None,
            generated_media: None,
            attached_image_paths: Vec::new(),
            reply_to: None,
        };
        let chat_sum = client
            .seal_and_put_chat_message(&owner, "org-eigna-1", "conv-42", &chat_msg)
            .unwrap();
        assert_eq!(chat_sum.kind, "chat_text");

        let note_text = "# Board Meeting Notes\nApprove Q1 treasury settlement limits.";
        let note_sum = client
            .seal_and_put_note(&owner, "org-eigna-1", "board-q1", note_text)
            .unwrap();
        assert_eq!(note_sum.kind, "note");

        let mut png_bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        png_bytes.extend_from_slice(b"SENSITIVE_SCAN_PAYLOAD_88421");
        let img_sum = client
            .seal_and_put_image(&owner, "org-eigna-1", "scan-88421", "image/png", &png_bytes)
            .unwrap();
        assert_eq!(img_sum.kind, "image");

        let transcript_payload = br#"{"id":"tr-77","title":"Treasury sync","text":"Private treasury allocation stays encrypted."}"#;
        let tr_sum = client
            .seal_and_put_record(
                &owner,
                "org-eigna-1",
                &sanitize_vault_record_id("tr", "tr-77"),
                ZkRecordKind::Transcript,
                "application/json",
                transcript_payload,
            )
            .unwrap();
        assert_eq!(tr_sum.kind, "transcript");

        // Verify ZERO plaintext or raw image bytes appeared in ANY outbound HTTP body.
        let b64_png = B64.encode(&png_bytes);
        for req in server.recorded_requests.borrow().iter() {
            if let Some(body) = &req.body {
                let text = String::from_utf8_lossy(body);
                assert!(!text.contains("Project Aurora"));
                assert!(!text.contains("Board Meeting Notes"));
                assert!(!text.contains("treasury settlement"));
                assert!(!text.contains("SENSITIVE_SCAN_PAYLOAD_88421"));
                assert!(!text.contains(&b64_png));
                assert!(!text.contains("Private treasury allocation"));
                assert!(!text.contains("image/png"));
            }
        }

        // 3. List & filter records.
        let all = client.list_records(None, Some(20)).unwrap();
        assert_eq!(all.len(), 4);
        let notes_only = client.list_records(Some(ZkRecordKind::Note), None).unwrap();
        assert_eq!(notes_only.len(), 1);
        assert_eq!(notes_only[0].record_id, note_sum.record_id);

        // 4. Fetch & decrypt all 4 records locally with owner's keypair.
        let opened_chat = client
            .fetch_and_open_record(&owner, "org-eigna-1", &chat_sum.record_id)
            .unwrap()
            .unwrap();
        assert_eq!(opened_chat.content_type, "application/json");
        assert!(String::from_utf8(opened_chat.plaintext)
            .unwrap()
            .contains("Project Aurora"));

        let opened_note = client
            .fetch_and_open_record(&owner, "org-eigna-1", &note_sum.record_id)
            .unwrap()
            .unwrap();
        assert_eq!(opened_note.content_type, "text/markdown; charset=utf-8");
        assert_eq!(opened_note.plaintext, note_text.as_bytes());

        let opened_img = client
            .fetch_and_open_record(&owner, "org-eigna-1", &img_sum.record_id)
            .unwrap()
            .unwrap();
        assert_eq!(opened_img.content_type, "image/png");
        assert_eq!(opened_img.plaintext, png_bytes);

        let opened_tr = client
            .fetch_and_open_record(&owner, "org-eigna-1", &tr_sum.record_id)
            .unwrap()
            .unwrap();
        assert_eq!(opened_tr.plaintext, transcript_payload);

        // 5. Fail-closed checks: attacker key, wrong org, tampered ciphertext, tampered sha256.
        assert!(client
            .fetch_and_open_record(&attacker, "org-eigna-1", &note_sum.record_id)
            .is_err());
        assert!(client
            .fetch_and_open_record(&owner, "org-other", &note_sum.record_id)
            .is_err());

        *server.tamper_fetched_ciphertext.borrow_mut() = true;
        assert!(client
            .fetch_and_open_record(&owner, "org-eigna-1", &note_sum.record_id)
            .is_err());
        *server.tamper_fetched_ciphertext.borrow_mut() = false;

        *server.tamper_fetched_sha256.borrow_mut() = true;
        assert!(client
            .fetch_and_open_record(&owner, "org-eigna-1", &note_sum.record_id)
            .is_err());
        *server.tamper_fetched_sha256.borrow_mut() = false;

        // 6. Delete record and verify 404 on subsequent fetch.
        assert!(client.delete_record(&note_sum.record_id).unwrap());
        assert_eq!(
            client
                .fetch_and_open_record(&owner, "org-eigna-1", &note_sum.record_id)
                .unwrap(),
            None
        );
    }

    #[test]
    fn rejects_invalid_record_ids_and_empty_cookie_before_transport() {
        let server = MockVaultServer::default();
        assert!(VaultSyncClient::with_transport("   ", &server).is_err());
        let client = VaultSyncClient::with_transport(MOCK_COOKIE, &server).unwrap();
        let owner = EignaIdentity::generate().unwrap();

        for bad_id in ["", "../escape", "bad/id", "-leading-dash", "space id"] {
            assert!(
                client
                    .seal_and_put_record(
                        &owner,
                        "org-1",
                        bad_id,
                        ZkRecordKind::Note,
                        "text/plain",
                        b"hi",
                    )
                    .is_err(),
                "must reject {bad_id:?}"
            );
        }
        assert!(
            server.recorded_requests.borrow().is_empty(),
            "invalid ids must fail before touching transport"
        );
    }

    #[test]
    fn user_vm_secrets_round_trip_encrypted_under_user_vm_secrets_record_id() {
        let server = MockVaultServer::default();
        let client = VaultSyncClient::with_transport(MOCK_COOKIE, &server).unwrap();
        let owner = EignaIdentity::generate().unwrap();
        client.register_public_key(&owner).unwrap();

        let mut secrets = BTreeMap::new();
        secrets.insert("STRIPE_API_KEY".into(), "sk_live_encrypted_only_999".into());
        secrets.insert("DATABASE_URL".into(), "postgres://vault-only".into());

        let summary = client
            .seal_and_put_user_vault_secrets(&owner, "org-acme", &secrets)
            .unwrap();
        assert_eq!(summary.record_id, USER_VM_SECRETS_RECORD_ID);

        // Ciphertext on wire MUST never contain plaintext secret strings.
        let last_req = server.recorded_requests.borrow().last().unwrap().clone();
        assert_eq!(last_req.path, "/v1/vault/records/user-vm-secrets");
        let wire_str = String::from_utf8_lossy(last_req.body.as_deref().unwrap());
        assert!(!wire_str.contains("sk_live_encrypted_only_999"));
        assert!(!wire_str.contains("postgres://vault-only"));

        let opened = client
            .fetch_and_open_user_vault_secrets(&owner, "org-acme")
            .unwrap()
            .unwrap();
        assert_eq!(opened, secrets);
    }
}
