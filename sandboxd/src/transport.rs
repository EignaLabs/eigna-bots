//! Zero-VPN outbound `eigna://` post-quantum ACP transport endpoints.
//!
//! End-users never install a third-party VPN client. Bots connect seamlessly over either
//! direct local execution (`LocalNative`), embedded P2P QUIC node IDs with relay fallback
//! (`CloudIrohP2p`), or pure outbound HTTPS/QUIC relay tunnels (`CloudOutboundRelay`), with
//! every ACP JSON-RPC 2.0 frame sealed inside an `eigna-envelope-v1` PQ envelope.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use eigna_protocol::{
    open_envelope, seal_envelope, EignaEnvelope, EignaIdentity, EignaPublicIdentity, EignaUri,
    SUITE_ID_V1,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const SANDBOX_ACP_ENVELOPE_SCHEMA_V1: &str = "eigna-sandbox-acp-v1";
pub const SANDBOX_DIR_CLIENT_TO_VM: &str = "c2v";
pub const SANDBOX_DIR_VM_TO_CLIENT: &str = "v2c";
pub const DEFAULT_EIGNA_RELAY_URL: &str = "https://relay.eigna.ai";

/// Transport endpoint connecting `Eigna Bots` to a local runtime or an isolated cloud microVM.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SandboxEndpoint {
    /// Free native execution directly on the user's computer.
    LocalNative { workspace_root: String },
    /// Embedded P2P QUIC node identity (`iroh`-style) with automatic relay fallback and
    /// `eigna://` PQ envelope framing. Requires zero VPN installation on the client device.
    CloudIrohP2p {
        node_id: String,
        relay_url: String,
        pq_uri: String,
    },
    /// Pure outbound relay tunnel from the microVM to the Eigna relay (`eigna://` PQ framed).
    CloudOutboundRelay {
        relay_url: String,
        pq_uri: String,
        tunnel_token_id: String,
    },
}

impl SandboxEndpoint {
    pub fn is_cloud(&self) -> bool {
        !matches!(self, Self::LocalNative { .. })
    }

    pub fn pq_uri(&self) -> Option<&str> {
        match self {
            Self::LocalNative { .. } => None,
            Self::CloudIrohP2p { pq_uri, .. } | Self::CloudOutboundRelay { pq_uri, .. } => {
                Some(pq_uri.as_str())
            }
        }
    }

    /// Validates endpoint structure, canonical `eigna://` URI binding, and safe URL scheme.
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::LocalNative { workspace_root } => {
                if workspace_root.trim().is_empty() {
                    return Err("Local workspace root cannot be empty.".into());
                }
                Ok(())
            }
            Self::CloudIrohP2p {
                node_id,
                relay_url,
                pq_uri,
            } => {
                validate_iroh_node_id(node_id)?;
                validate_relay_url(relay_url)?;
                validate_eigna_uri_str(pq_uri)?;
                Ok(())
            }
            Self::CloudOutboundRelay {
                relay_url,
                pq_uri,
                tunnel_token_id,
            } => {
                validate_relay_url(relay_url)?;
                validate_eigna_uri_str(pq_uri)?;
                if tunnel_token_id.trim().is_empty()
                    || tunnel_token_id.len() > 128
                    || !tunnel_token_id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                {
                    return Err("Invalid outbound tunnel token identifier.".into());
                }
                Ok(())
            }
        }
    }
}

/// Derives a deterministic 64-hex-character P2P QUIC node ID for `(org_id, bot_id, pq_key_fp)`.
pub fn derive_iroh_node_id(org_id: &str, bot_id: &str, pq_key_fingerprint: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"eigna-iroh-node-v1|");
    hasher.update(org_id.as_bytes());
    hasher.update(b"|");
    hasher.update(bot_id.as_bytes());
    hasher.update(b"|");
    hasher.update(pq_key_fingerprint.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub fn validate_iroh_node_id(node_id: &str) -> Result<(), String> {
    if node_id.len() < 32
        || node_id.len() > 64
        || !node_id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    {
        return Err("P2P node_id must be 32 to 64 lowercase alphanumeric characters.".into());
    }
    Ok(())
}

pub fn validate_relay_url(relay_url: &str) -> Result<(), String> {
    let clean = relay_url.trim();
    if !(clean.starts_with("https://")
        || clean.starts_with("quic://")
        || clean.starts_with("wss://"))
    {
        return Err("Cloud relay URL must use https://, quic://, or wss://.".into());
    }
    if clean.contains(char::is_whitespace) || clean.len() > 256 {
        return Err("Cloud relay URL is malformed.".into());
    }
    Ok(())
}

pub fn validate_eigna_uri_str(raw: &str) -> Result<EignaUri, String> {
    let parsed = EignaUri::parse(raw).map_err(|e| format!("Invalid eigna:// URI: {e}"))?;
    parsed
        .validate()
        .map_err(|e| format!("Invalid eigna:// URI: {e}"))?;
    Ok(parsed)
}

fn sandbox_acp_aad(uri: &EignaUri, direction: &str, seq: u64) -> Vec<u8> {
    format!(
        "{SANDBOX_ACP_ENVELOPE_SCHEMA_V1}|{SUITE_ID_V1}|{}|{direction}|{seq}",
        uri.canonical()
    )
    .into_bytes()
}

/// Wire frame carrying one ACP JSON-RPC 2.0 message sealed in an `eigna://` PQ envelope.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SandboxAcpEnvelope {
    pub schema: String,
    pub seq: u64,
    pub direction: String,
    pub uri: String,
    pub envelope: EignaEnvelope,
}

/// Seals one ACP JSON-RPC 2.0 frame inside `eigna-envelope-v1` (`X25519+ML-KEM-1024 + AES-256-GCM + Ed25519+ML-DSA-87`).
pub fn seal_sandbox_acp_frame(
    sender: &EignaIdentity,
    recipient: &EignaPublicIdentity,
    uri: &EignaUri,
    direction: &str,
    seq: u64,
    acp_frame: &Value,
) -> Result<SandboxAcpEnvelope, String> {
    uri.validate()
        .map_err(|e| format!("Invalid eigna:// URI: {e}"))?;
    if direction != SANDBOX_DIR_CLIENT_TO_VM && direction != SANDBOX_DIR_VM_TO_CLIENT {
        return Err(format!("Unsupported sandbox direction: {direction:?}"));
    }
    let plaintext =
        serde_json::to_vec(acp_frame).map_err(|e| format!("Failed serializing ACP frame: {e}"))?;
    let aad = sandbox_acp_aad(uri, direction, seq);
    let envelope = seal_envelope(sender, recipient, uri, &aad, &plaintext)
        .map_err(|e| format!("Failed sealing sandbox PQ envelope: {e}"))?;
    Ok(SandboxAcpEnvelope {
        schema: SANDBOX_ACP_ENVELOPE_SCHEMA_V1.into(),
        seq,
        direction: direction.into(),
        uri: uri.canonical(),
        envelope,
    })
}

/// Opens and authenticates one [`SandboxAcpEnvelope`], failing closed on replay, direction swap,
/// URI mismatch, or signature/AEAD tampering.
pub fn open_sandbox_acp_frame(
    recipient: &EignaIdentity,
    expected_sender: &EignaPublicIdentity,
    expected_uri: &EignaUri,
    expected_direction: &str,
    expected_seq: u64,
    frame: &SandboxAcpEnvelope,
) -> Result<Value, String> {
    if frame.schema != SANDBOX_ACP_ENVELOPE_SCHEMA_V1 {
        return Err(format!(
            "Refused unsupported sandbox schema '{}'.",
            frame.schema
        ));
    }
    if frame.seq != expected_seq {
        return Err(format!(
            "Sandbox PQ replay or out-of-order frame (got seq {}, expected {expected_seq}).",
            frame.seq
        ));
    }
    if frame.direction != expected_direction {
        return Err(format!(
            "Sandbox PQ direction mismatch (got '{}', expected '{expected_direction}').",
            frame.direction
        ));
    }
    let canonical = expected_uri.canonical();
    if frame.uri != canonical || frame.envelope.uri != canonical {
        return Err("Sandbox PQ URI binding mismatch.".into());
    }
    let expected_aad = sandbox_acp_aad(expected_uri, expected_direction, expected_seq);
    let actual_aad = STANDARD
        .decode(&frame.envelope.aad)
        .map_err(|_| "Sandbox PQ envelope AAD encoding is invalid.".to_string())?;
    if actual_aad != expected_aad {
        return Err("Sandbox PQ envelope AAD binding mismatch.".into());
    }
    let plaintext = open_envelope(recipient, expected_sender, &frame.envelope)
        .map_err(|e| format!("Failed opening sandbox PQ envelope: {e}"))?;
    serde_json::from_slice(&plaintext)
        .map_err(|e| format!("Invalid ACP JSON inside sandbox PQ envelope: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn seals_and_opens_acp_frame_inside_pq_envelope_and_rejects_replay_or_swap() {
        let client_id = EignaIdentity::generate().unwrap();
        let vm_id = EignaIdentity::generate().unwrap();
        let uri = EignaUri::Bot {
            coworker_id: "cw-coding".into(),
        };
        let acp_prompt = json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "session/prompt",
            "params": { "sessionId": "sess-1", "prompt": [{"type": "text", "text": "Run unit tests"}] }
        });

        let sealed = seal_sandbox_acp_frame(
            &client_id,
            &vm_id.public_identity(),
            &uri,
            SANDBOX_DIR_CLIENT_TO_VM,
            1,
            &acp_prompt,
        )
        .unwrap();

        let wire = serde_json::to_string(&sealed).unwrap();
        assert!(!wire.contains("Run unit tests"));
        assert!(wire.contains("X25519+ML-KEM-1024"));

        let opened = open_sandbox_acp_frame(
            &vm_id,
            &client_id.public_identity(),
            &uri,
            SANDBOX_DIR_CLIENT_TO_VM,
            1,
            &sealed,
        )
        .unwrap();
        assert_eq!(opened, acp_prompt);

        // Replay sequence rejected.
        assert!(open_sandbox_acp_frame(
            &vm_id,
            &client_id.public_identity(),
            &uri,
            SANDBOX_DIR_CLIENT_TO_VM,
            2,
            &sealed,
        )
        .is_err());

        // Direction swap rejected.
        assert!(open_sandbox_acp_frame(
            &vm_id,
            &client_id.public_identity(),
            &uri,
            SANDBOX_DIR_VM_TO_CLIENT,
            1,
            &sealed,
        )
        .is_err());
    }

    #[test]
    fn validates_local_iroh_p2p_and_outbound_relay_endpoints() {
        let local = SandboxEndpoint::LocalNative {
            workspace_root: "/Users/dev/project".into(),
        };
        assert!(!local.is_cloud());
        assert!(local.validate().is_ok());

        let node_id = derive_iroh_node_id("acme", "cw-coding", "pqfp_1234");
        let iroh = SandboxEndpoint::CloudIrohP2p {
            node_id,
            relay_url: DEFAULT_EIGNA_RELAY_URL.into(),
            pq_uri: "eigna://bot/cw-coding".into(),
        };
        assert!(iroh.is_cloud());
        assert!(iroh.validate().is_ok());

        let bad_relay = SandboxEndpoint::CloudOutboundRelay {
            relay_url: "http://insecure.example".into(),
            pq_uri: "eigna://bot/cw-coding".into(),
            tunnel_token_id: "tok_123".into(),
        };
        assert!(bad_relay.validate().is_err());
    }
}
