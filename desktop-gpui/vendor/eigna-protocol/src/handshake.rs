//! Authenticated two-message post-quantum hybrid session handshake and
//! directional `AES-256-GCM` session ciphers with strict monotonic counters.

use std::fmt;

use aws_lc_rs::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use aws_lc_rs::agreement::{self, EphemeralPrivateKey, UnparsedPublicKey as AgreementPublicKey};
use aws_lc_rs::hkdf;
use aws_lc_rs::kem::{Ciphertext, DecapsulationKey, EncapsulationKey, ML_KEM_1024};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha384};
use zeroize::Zeroizing;

use crate::crypto::{
    decode_exact_array, decode_exact_vec, hex_lower, hkdf_expand_into, update_lp_sha384,
    EignaIdentity, EignaPublicIdentity, AES_256_GCM_KEY_LEN, AES_256_GCM_NONCE_LEN,
    AES_256_GCM_TAG_LEN, ED25519_SIG_LEN, MLDSA_87_SIG_LEN, MLKEM_1024_CT_LEN, MLKEM_1024_PK_LEN,
    MLKEM_1024_SS_LEN, X25519_KEY_LEN,
};
use crate::uri::EignaUri;
use crate::{ProtocolError, SUITE_ID_V1};

/// Length of handshake random nonces in bytes.
pub const HANDSHAKE_NONCE_LEN: usize = 32;

const DOMAIN_CLIENT_HELLO: &[u8] = b"eigna-v1/handshake/client-hello";
const DOMAIN_TRANSCRIPT: &[u8] = b"eigna-v1/handshake/transcript";
const DOMAIN_SALT: &[u8] = b"eigna-v1/handshake/salt";
const DOMAIN_C2S_KEY: &[u8] = b"eigna-v1/session/c2s-key";
const DOMAIN_C2S_IV: &[u8] = b"eigna-v1/session/c2s-iv";
const DOMAIN_C2S_REKEY: &[u8] = b"eigna-v1/session/c2s-rekey";
const DOMAIN_S2C_KEY: &[u8] = b"eigna-v1/session/s2c-key";
const DOMAIN_S2C_IV: &[u8] = b"eigna-v1/session/s2c-iv";
const DOMAIN_S2C_REKEY: &[u8] = b"eigna-v1/session/s2c-rekey";
const DOMAIN_SESSION_ID: &[u8] = b"eigna-v1/session/id";
const DOMAIN_REKEY_SALT: &[u8] = b"eigna-v1/session/rekey-salt";
const DOMAIN_REKEY_KEY: &[u8] = b"eigna-v1/session/rekey-key";
const DOMAIN_REKEY_IV: &[u8] = b"eigna-v1/session/rekey-iv";
const DOMAIN_REKEY_NEXT: &[u8] = b"eigna-v1/session/rekey-next";

/// First handshake message sent by the initiator (`Client -> Server`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientHello {
    /// Cryptographic suite identifier (`"eigna-v1"`).
    pub suite: String,
    /// Canonical target `eigna://` URI for this session.
    pub uri: String,
    /// Lowercase 64-hex SHA-256 fingerprint of the client's long-term identity.
    pub client_fingerprint: String,
    /// Base64-encoded 32-byte client random nonce.
    pub client_nonce: String,
    /// Base64-encoded 32-byte ephemeral `X25519` public key.
    pub ephemeral_x25519_pk: String,
    /// Base64-encoded 1568-byte ephemeral `ML-KEM-1024` encapsulation key.
    pub ephemeral_mlkem_pk: String,
    /// Base64-encoded 64-byte `Ed25519` signature over the `ClientHello` digest.
    pub ed25519_sig: String,
    /// Base64-encoded 4627-byte `ML-DSA-87` signature over the `ClientHello` digest.
    pub mldsa_sig: String,
}

/// Second handshake message sent by the responder (`Server -> Client`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerHello {
    /// Cryptographic suite identifier (`"eigna-v1"`).
    pub suite: String,
    /// Canonical target `eigna://` URI echoed and bound in the transcript.
    pub uri: String,
    /// Lowercase 64-hex SHA-256 fingerprint of the server's long-term identity.
    pub server_fingerprint: String,
    /// Base64-encoded 32-byte server random nonce.
    pub server_nonce: String,
    /// Base64-encoded 32-byte server ephemeral `X25519` public key.
    pub ephemeral_x25519_pk: String,
    /// Base64-encoded 1568-byte `ML-KEM-1024` ciphertext encapsulated to `ClientHello`.
    pub mlkem_ct: String,
    /// Base64-encoded 64-byte `Ed25519` signature over the full handshake transcript hash.
    pub ed25519_sig: String,
    /// Base64-encoded 4627-byte `ML-DSA-87` signature over the full handshake transcript hash.
    pub mldsa_sig: String,
}

/// Single-use client handshake state holding ephemeral `X25519` and `ML-KEM-1024` private keys.
pub struct ClientHandshakeState {
    uri: EignaUri,
    client_fingerprint: String,
    client_nonce: [u8; HANDSHAKE_NONCE_LEN],
    eph_x25519_sk: EphemeralPrivateKey,
    eph_x25519_pk: [u8; X25519_KEY_LEN],
    eph_mlkem_dk: DecapsulationKey,
    eph_mlkem_pk: Vec<u8>,
}

impl fmt::Debug for ClientHandshakeState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientHandshakeState")
            .field("uri", &self.uri)
            .field("client_fingerprint", &self.client_fingerprint)
            .finish_non_exhaustive()
    }
}

/// Directional `AES-256-GCM` cipher with strict monotonic 64-bit sequence counter and ratchet.
pub struct SessionCipher {
    key: LessSafeKey,
    base_iv: Zeroizing<[u8; AES_256_GCM_NONCE_LEN]>,
    rekey_secret: Zeroizing<[u8; 48]>,
    next_seq: u64,
    epoch: u64,
}

impl fmt::Debug for SessionCipher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SessionCipher")
            .field("epoch", &self.epoch)
            .field("next_seq", &self.next_seq)
            .finish_non_exhaustive()
    }
}

impl SessionCipher {
    fn new(
        key_bytes: &[u8; AES_256_GCM_KEY_LEN],
        base_iv: Zeroizing<[u8; AES_256_GCM_NONCE_LEN]>,
        rekey_secret: Zeroizing<[u8; 48]>,
        epoch: u64,
    ) -> Result<Self, ProtocolError> {
        let unbound = UnboundKey::new(&AES_256_GCM, key_bytes)
            .map_err(|_| ProtocolError::CryptoInternal("session aes-256-gcm init"))?;
        Ok(Self {
            key: LessSafeKey::new(unbound),
            base_iv,
            rekey_secret,
            next_seq: 0,
            epoch,
        })
    }

    /// Returns the next monotonic sequence number expected for sending or receiving.
    #[must_use]
    pub const fn next_sequence(&self) -> u64 {
        self.next_seq
    }

    /// Returns the current key ratchet epoch (`0` for initial handshake keys).
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Encrypts `plaintext` with `aad` using the next monotonic sequence number.
    pub fn seal_next(
        &mut self,
        aad: &[u8],
        plaintext: &[u8],
    ) -> Result<(u64, Vec<u8>), ProtocolError> {
        if self.next_seq == u64::MAX {
            return Err(ProtocolError::SequenceExhausted);
        }
        let seq = self.next_seq;
        let nonce = derive_nonce(&self.base_iv, seq);

        let mut buf = plaintext.to_vec();
        self.key
            .seal_in_place_append_tag(nonce, Aad::from(aad), &mut buf)
            .map_err(|_| ProtocolError::CryptoInternal("session aead seal"))?;

        self.next_seq += 1;
        Ok((seq, buf))
    }

    /// Verifies monotonic sequence order and decrypts `ciphertext` with `aad`.
    ///
    /// Rejects replays (`seq < expected`) and out-of-order frames (`seq > expected`).
    /// Does not advance the counter if AEAD authentication fails.
    pub fn open_at(
        &mut self,
        seq: u64,
        aad: &[u8],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        if seq < self.next_seq {
            return Err(ProtocolError::ReplayDetected {
                expected: self.next_seq,
                received: seq,
            });
        }
        if seq > self.next_seq {
            return Err(ProtocolError::OutOfOrderSequence {
                expected: self.next_seq,
                received: seq,
            });
        }
        if self.next_seq == u64::MAX {
            return Err(ProtocolError::SequenceExhausted);
        }
        if ciphertext.len() < AES_256_GCM_TAG_LEN {
            return Err(ProtocolError::DecryptionFailed);
        }

        let nonce = derive_nonce(&self.base_iv, seq);
        let mut buf = ciphertext.to_vec();
        let plaintext = self
            .key
            .open_in_place(nonce, Aad::from(aad), &mut buf)
            .map_err(|_| ProtocolError::DecryptionFailed)?;
        let out = plaintext.to_vec();

        self.next_seq += 1;
        Ok(out)
    }

    /// Advances this directional cipher one symmetric ratchet step, resetting sequence to `0`.
    ///
    /// Old key material and base IV are replaced and zeroized on drop for forward secrecy.
    pub fn rekey(&mut self) -> Result<(), ProtocolError> {
        let next_epoch = self
            .epoch
            .checked_add(1)
            .ok_or(ProtocolError::SequenceExhausted)?;
        let epoch_be = next_epoch.to_be_bytes();

        let salt = hkdf::Salt::new(hkdf::HKDF_SHA384, DOMAIN_REKEY_SALT);
        let prk = salt.extract(&*self.rekey_secret);

        let mut next_key = Zeroizing::new([0u8; AES_256_GCM_KEY_LEN]);
        let mut next_iv = Zeroizing::new([0u8; AES_256_GCM_NONCE_LEN]);
        let mut next_secret = Zeroizing::new([0u8; 48]);

        hkdf_expand_into(&prk, &[DOMAIN_REKEY_KEY, &epoch_be], next_key.as_mut())?;
        hkdf_expand_into(&prk, &[DOMAIN_REKEY_IV, &epoch_be], next_iv.as_mut())?;
        hkdf_expand_into(&prk, &[DOMAIN_REKEY_NEXT, &epoch_be], next_secret.as_mut())?;

        let unbound = UnboundKey::new(&AES_256_GCM, &*next_key)
            .map_err(|_| ProtocolError::CryptoInternal("rekey aes-256-gcm init"))?;
        self.key = LessSafeKey::new(unbound);
        self.base_iv = next_iv;
        self.rekey_secret = next_secret;
        self.next_seq = 0;
        self.epoch = next_epoch;
        Ok(())
    }
}

/// Established directional session state produced by a completed `eigna-v1` handshake.
#[derive(Debug)]
pub struct SessionKeys {
    /// 32-byte unique session identifier derived from the hybrid shared secret and transcript.
    pub session_id: [u8; 32],
    /// 48-byte `SHA-384` hash of the authenticated handshake transcript.
    pub transcript_hash: [u8; 48],
    /// Target `eigna://` URI bound to this session.
    pub uri: EignaUri,
    /// Outbound cipher (`c2s` on client, `s2c` on server).
    pub tx: SessionCipher,
    /// Inbound cipher (`s2c` on client, `c2s` on server).
    pub rx: SessionCipher,
}

impl SessionKeys {
    /// Returns the 64-character lowercase hex encoding of `session_id`.
    #[must_use]
    pub fn session_id_hex(&self) -> String {
        hex_lower(&self.session_id)
    }
}

impl ClientHandshakeState {
    /// Starts an authenticated post-quantum hybrid session handshake for `uri`.
    pub fn start(
        client: &EignaIdentity,
        uri: &EignaUri,
    ) -> Result<(Self, ClientHello), ProtocolError> {
        uri.validate()?;
        let uri_str = uri.canonical();
        let rng = SystemRandom::new();

        let mut client_nonce = [0u8; HANDSHAKE_NONCE_LEN];
        rng.fill(&mut client_nonce)
            .map_err(|_| ProtocolError::CryptoInternal("client handshake nonce"))?;

        let eph_x25519_sk = EphemeralPrivateKey::generate(&agreement::X25519, &rng)
            .map_err(|_| ProtocolError::CryptoInternal("client ephemeral x25519"))?;
        let eph_x25519_pub = eph_x25519_sk
            .compute_public_key()
            .map_err(|_| ProtocolError::CryptoInternal("client ephemeral x25519 pub"))?;
        let eph_x25519_pk: [u8; X25519_KEY_LEN] = eph_x25519_pub
            .as_ref()
            .try_into()
            .map_err(|_| ProtocolError::CryptoInternal("client ephemeral x25519 len"))?;

        let eph_mlkem_dk = DecapsulationKey::generate(&ML_KEM_1024)
            .map_err(|_| ProtocolError::CryptoInternal("client ephemeral ml-kem-1024"))?;
        let eph_mlkem_pk = eph_mlkem_dk
            .encapsulation_key()
            .map_err(|_| ProtocolError::CryptoInternal("client ephemeral ml-kem-1024 pub"))?
            .key_bytes()
            .map_err(|_| ProtocolError::CryptoInternal("client ephemeral ml-kem-1024 pub bytes"))?
            .as_ref()
            .to_vec();

        let digest = client_hello_digest(
            &uri_str,
            client.fingerprint(),
            &client_nonce,
            &eph_x25519_pk,
            &eph_mlkem_pk,
        );
        let sig = client.sign_hybrid(&digest)?;

        let hello = ClientHello {
            suite: SUITE_ID_V1.to_owned(),
            uri: uri_str,
            client_fingerprint: client.fingerprint().to_owned(),
            client_nonce: B64.encode(client_nonce),
            ephemeral_x25519_pk: B64.encode(eph_x25519_pk),
            ephemeral_mlkem_pk: B64.encode(&eph_mlkem_pk),
            ed25519_sig: B64.encode(&sig.ed25519),
            mldsa_sig: B64.encode(&sig.mldsa87),
        };

        let state = Self {
            uri: uri.clone(),
            client_fingerprint: client.fingerprint().to_owned(),
            client_nonce,
            eph_x25519_sk,
            eph_x25519_pk,
            eph_mlkem_dk,
            eph_mlkem_pk,
        };

        Ok((state, hello))
    }

    /// Verifies `server_hello` with BOTH `Ed25519` and `ML-DSA-87`, decapsulates the
    /// hybrid shared secret, and derives directional [`SessionKeys`].
    pub fn finish(
        self,
        server_hello: &ServerHello,
        server_pub: &EignaPublicIdentity,
    ) -> Result<SessionKeys, ProtocolError> {
        if server_hello.suite != SUITE_ID_V1 {
            return Err(ProtocolError::UnsupportedSuite(server_hello.suite.clone()));
        }
        let uri_str = self.uri.canonical();
        if server_hello.uri != uri_str {
            return Err(ProtocolError::IdentityMismatch);
        }

        let expected_server_fp = server_pub.fingerprint()?;
        if server_hello.server_fingerprint != expected_server_fp {
            return Err(ProtocolError::IdentityMismatch);
        }

        let server_nonce =
            decode_exact_array::<HANDSHAKE_NONCE_LEN>(&server_hello.server_nonce, "server_nonce")?;
        let server_eph_x25519_pk = decode_exact_array::<X25519_KEY_LEN>(
            &server_hello.ephemeral_x25519_pk,
            "server ephemeral_x25519_pk",
        )?;
        let mlkem_ct = decode_exact_vec(&server_hello.mlkem_ct, MLKEM_1024_CT_LEN, "mlkem_ct")?;
        let ed25519_sig =
            decode_exact_vec(&server_hello.ed25519_sig, ED25519_SIG_LEN, "ed25519_sig")?;
        let mldsa_sig = decode_exact_vec(&server_hello.mldsa_sig, MLDSA_87_SIG_LEN, "mldsa_sig")?;

        let transcript = handshake_transcript_hash(
            &uri_str,
            &self.client_fingerprint,
            &expected_server_fp,
            &self.client_nonce,
            &server_nonce,
            &self.eph_x25519_pk,
            &self.eph_mlkem_pk,
            &server_eph_x25519_pk,
            &mlkem_ct,
        );

        // Verify BOTH server signatures over the full transcript BEFORE decapsulation.
        server_pub.verify_hybrid(&transcript, &ed25519_sig, &mldsa_sig)?;

        let peer_eph = AgreementPublicKey::new(&agreement::X25519, &server_eph_x25519_pk);
        let ss_x25519 = agreement::agree_ephemeral(
            self.eph_x25519_sk,
            peer_eph,
            ProtocolError::DecryptionFailed,
            |secret| {
                if secret.len() != X25519_KEY_LEN {
                    return Err(ProtocolError::DecryptionFailed);
                }
                let mut out = Zeroizing::new([0u8; X25519_KEY_LEN]);
                out.copy_from_slice(secret);
                Ok(out)
            },
        )?;

        let ss_mlkem = self
            .eph_mlkem_dk
            .decapsulate(Ciphertext::from(mlkem_ct.as_slice()))
            .map_err(|_| ProtocolError::DecryptionFailed)?;

        let (session_id, c2s, s2c) =
            derive_session_ciphers(&ss_x25519, ss_mlkem.as_ref(), &transcript)?;

        Ok(SessionKeys {
            session_id,
            transcript_hash: transcript,
            uri: self.uri,
            tx: c2s,
            rx: s2c,
        })
    }
}

impl ServerHello {
    /// Verifies `client_hello` (BOTH `Ed25519` and `ML-DSA-87`), performs hybrid ephemeral
    /// encapsulation, signs the full transcript, and returns `(ServerHello, SessionKeys)`.
    pub fn respond(
        server: &EignaIdentity,
        client_hello: &ClientHello,
        client_pub: &EignaPublicIdentity,
        expected_uri: &EignaUri,
    ) -> Result<(Self, SessionKeys), ProtocolError> {
        expected_uri.validate()?;
        if client_hello.suite != SUITE_ID_V1 {
            return Err(ProtocolError::UnsupportedSuite(client_hello.suite.clone()));
        }

        let uri_str = expected_uri.canonical();
        if client_hello.uri != uri_str {
            return Err(ProtocolError::IdentityMismatch);
        }

        let expected_client_fp = client_pub.fingerprint()?;
        if client_hello.client_fingerprint != expected_client_fp {
            return Err(ProtocolError::IdentityMismatch);
        }

        let client_nonce =
            decode_exact_array::<HANDSHAKE_NONCE_LEN>(&client_hello.client_nonce, "client_nonce")?;
        let client_eph_x25519_pk = decode_exact_array::<X25519_KEY_LEN>(
            &client_hello.ephemeral_x25519_pk,
            "client ephemeral_x25519_pk",
        )?;
        let client_eph_mlkem_pk = decode_exact_vec(
            &client_hello.ephemeral_mlkem_pk,
            MLKEM_1024_PK_LEN,
            "client ephemeral_mlkem_pk",
        )?;
        let ed25519_sig =
            decode_exact_vec(&client_hello.ed25519_sig, ED25519_SIG_LEN, "ed25519_sig")?;
        let mldsa_sig = decode_exact_vec(&client_hello.mldsa_sig, MLDSA_87_SIG_LEN, "mldsa_sig")?;

        let ch_digest = client_hello_digest(
            &uri_str,
            &expected_client_fp,
            &client_nonce,
            &client_eph_x25519_pk,
            &client_eph_mlkem_pk,
        );

        // Fail closed before performing any KEM/ECDH computation.
        client_pub.verify_hybrid(&ch_digest, &ed25519_sig, &mldsa_sig)?;

        let rng = SystemRandom::new();
        let mut server_nonce = [0u8; HANDSHAKE_NONCE_LEN];
        rng.fill(&mut server_nonce)
            .map_err(|_| ProtocolError::CryptoInternal("server handshake nonce"))?;

        let server_eph_sk = EphemeralPrivateKey::generate(&agreement::X25519, &rng)
            .map_err(|_| ProtocolError::CryptoInternal("server ephemeral x25519"))?;
        let server_eph_pub = server_eph_sk
            .compute_public_key()
            .map_err(|_| ProtocolError::CryptoInternal("server ephemeral x25519 pub"))?;
        let server_eph_x25519_pk: [u8; X25519_KEY_LEN] = server_eph_pub
            .as_ref()
            .try_into()
            .map_err(|_| ProtocolError::CryptoInternal("server ephemeral x25519 len"))?;

        let peer_x25519 = AgreementPublicKey::new(&agreement::X25519, &client_eph_x25519_pk);
        let ss_x25519 = agreement::agree_ephemeral(
            server_eph_sk,
            peer_x25519,
            ProtocolError::CryptoInternal("server x25519 agree"),
            |secret| {
                if secret.len() != X25519_KEY_LEN {
                    return Err(ProtocolError::CryptoInternal("x25519 ss len"));
                }
                let mut out = Zeroizing::new([0u8; X25519_KEY_LEN]);
                out.copy_from_slice(secret);
                Ok(out)
            },
        )?;

        let client_ek = EncapsulationKey::new(&ML_KEM_1024, &client_eph_mlkem_pk)
            .map_err(|_| ProtocolError::InvalidKeyMaterial("client ephemeral_mlkem_pk"))?;
        let (mlkem_ct, ss_mlkem) = client_ek
            .encapsulate()
            .map_err(|_| ProtocolError::CryptoInternal("server ml-kem-1024 encapsulate"))?;

        let transcript = handshake_transcript_hash(
            &uri_str,
            &expected_client_fp,
            server.fingerprint(),
            &client_nonce,
            &server_nonce,
            &client_eph_x25519_pk,
            &client_eph_mlkem_pk,
            &server_eph_x25519_pk,
            mlkem_ct.as_ref(),
        );
        let sig = server.sign_hybrid(&transcript)?;

        let (session_id, c2s, s2c) =
            derive_session_ciphers(&ss_x25519, ss_mlkem.as_ref(), &transcript)?;

        let server_hello = Self {
            suite: SUITE_ID_V1.to_owned(),
            uri: uri_str,
            server_fingerprint: server.fingerprint().to_owned(),
            server_nonce: B64.encode(server_nonce),
            ephemeral_x25519_pk: B64.encode(server_eph_x25519_pk),
            mlkem_ct: B64.encode(mlkem_ct.as_ref()),
            ed25519_sig: B64.encode(&sig.ed25519),
            mldsa_sig: B64.encode(&sig.mldsa87),
        };

        let session = SessionKeys {
            session_id,
            transcript_hash: transcript,
            uri: expected_uri.clone(),
            tx: s2c,
            rx: c2s,
        };

        Ok((server_hello, session))
    }
}

fn derive_nonce(base_iv: &[u8; AES_256_GCM_NONCE_LEN], seq: u64) -> Nonce {
    let mut nonce = *base_iv;
    let seq_bytes = seq.to_be_bytes();
    for i in 0..8 {
        nonce[4 + i] ^= seq_bytes[i];
    }
    Nonce::assume_unique_for_key(nonce)
}

fn client_hello_digest(
    uri: &str,
    client_fp: &str,
    client_nonce: &[u8],
    eph_x25519_pk: &[u8],
    eph_mlkem_pk: &[u8],
) -> [u8; 48] {
    let mut h = Sha384::new();
    update_lp_sha384(&mut h, DOMAIN_CLIENT_HELLO);
    update_lp_sha384(&mut h, SUITE_ID_V1.as_bytes());
    update_lp_sha384(&mut h, uri.as_bytes());
    update_lp_sha384(&mut h, client_fp.as_bytes());
    update_lp_sha384(&mut h, client_nonce);
    update_lp_sha384(&mut h, eph_x25519_pk);
    update_lp_sha384(&mut h, eph_mlkem_pk);
    h.finalize().into()
}

#[allow(clippy::too_many_arguments)]
fn handshake_transcript_hash(
    uri: &str,
    client_fp: &str,
    server_fp: &str,
    client_nonce: &[u8],
    server_nonce: &[u8],
    client_eph_x25519_pk: &[u8],
    client_eph_mlkem_pk: &[u8],
    server_eph_x25519_pk: &[u8],
    mlkem_ct: &[u8],
) -> [u8; 48] {
    let mut h = Sha384::new();
    update_lp_sha384(&mut h, DOMAIN_TRANSCRIPT);
    update_lp_sha384(&mut h, SUITE_ID_V1.as_bytes());
    update_lp_sha384(&mut h, uri.as_bytes());
    update_lp_sha384(&mut h, client_fp.as_bytes());
    update_lp_sha384(&mut h, server_fp.as_bytes());
    update_lp_sha384(&mut h, client_nonce);
    update_lp_sha384(&mut h, server_nonce);
    update_lp_sha384(&mut h, client_eph_x25519_pk);
    update_lp_sha384(&mut h, client_eph_mlkem_pk);
    update_lp_sha384(&mut h, server_eph_x25519_pk);
    update_lp_sha384(&mut h, mlkem_ct);
    h.finalize().into()
}

fn derive_session_ciphers(
    ss_x25519: &[u8; X25519_KEY_LEN],
    ss_mlkem: &[u8],
    transcript: &[u8; 48],
) -> Result<([u8; 32], SessionCipher, SessionCipher), ProtocolError> {
    if ss_mlkem.len() != MLKEM_1024_SS_LEN {
        return Err(ProtocolError::CryptoInternal("mlkem shared secret len"));
    }
    let mut ikm = Zeroizing::new([0u8; X25519_KEY_LEN + MLKEM_1024_SS_LEN]);
    ikm[..X25519_KEY_LEN].copy_from_slice(ss_x25519);
    ikm[X25519_KEY_LEN..].copy_from_slice(ss_mlkem);

    let mut salt_h = Sha384::new();
    update_lp_sha384(&mut salt_h, DOMAIN_SALT);
    update_lp_sha384(&mut salt_h, transcript);
    let salt_bytes = salt_h.finalize();

    let salt = hkdf::Salt::new(hkdf::HKDF_SHA384, &salt_bytes);
    let prk = salt.extract(&*ikm);

    let mut c2s_key = Zeroizing::new([0u8; AES_256_GCM_KEY_LEN]);
    let mut c2s_iv = Zeroizing::new([0u8; AES_256_GCM_NONCE_LEN]);
    let mut c2s_rekey = Zeroizing::new([0u8; 48]);
    let mut s2c_key = Zeroizing::new([0u8; AES_256_GCM_KEY_LEN]);
    let mut s2c_iv = Zeroizing::new([0u8; AES_256_GCM_NONCE_LEN]);
    let mut s2c_rekey = Zeroizing::new([0u8; 48]);
    let mut session_id = [0u8; 32];

    hkdf_expand_into(&prk, &[DOMAIN_C2S_KEY, transcript], c2s_key.as_mut())?;
    hkdf_expand_into(&prk, &[DOMAIN_C2S_IV, transcript], c2s_iv.as_mut())?;
    hkdf_expand_into(&prk, &[DOMAIN_C2S_REKEY, transcript], c2s_rekey.as_mut())?;
    hkdf_expand_into(&prk, &[DOMAIN_S2C_KEY, transcript], s2c_key.as_mut())?;
    hkdf_expand_into(&prk, &[DOMAIN_S2C_IV, transcript], s2c_iv.as_mut())?;
    hkdf_expand_into(&prk, &[DOMAIN_S2C_REKEY, transcript], s2c_rekey.as_mut())?;
    hkdf_expand_into(&prk, &[DOMAIN_SESSION_ID, transcript], &mut session_id)?;

    let c2s = SessionCipher::new(&c2s_key, c2s_iv, c2s_rekey, 0)?;
    let s2c = SessionCipher::new(&s2c_key, s2c_iv, s2c_rekey, 0)?;
    Ok((session_id, c2s, s2c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flip_b64(encoded: &str) -> String {
        let mut raw = B64.decode(encoded).expect("b64");
        raw[0] ^= 0x80;
        B64.encode(raw)
    }

    #[test]
    fn full_handshake_bidirectional_replay_order_direction_and_rekey() {
        let client_id = EignaIdentity::generate().expect("client");
        let server_id = EignaIdentity::generate().expect("server");
        let uri: EignaUri = "eigna://bot/cw-primary".parse().expect("uri");

        let (state, client_hello) = ClientHandshakeState::start(&client_id, &uri).expect("start");
        let (server_hello, mut server_session) = ServerHello::respond(
            &server_id,
            &client_hello,
            &client_id.public_identity(),
            &uri,
        )
        .expect("server respond");
        let mut client_session = state
            .finish(&server_hello, &server_id.public_identity())
            .expect("client finish");

        assert_eq!(client_session.session_id, server_session.session_id);
        assert_eq!(
            client_session.transcript_hash,
            server_session.transcript_hash
        );
        assert_eq!(client_session.session_id_hex().len(), 64);

        // Bidirectional messages
        let (seq0, ct0) = client_session
            .tx
            .seal_next(b"hdr0", b"hello bot")
            .expect("c2s seal 0");
        assert_eq!(seq0, 0);
        let pt0 = server_session
            .rx
            .open_at(seq0, b"hdr0", &ct0)
            .expect("s rx 0");
        assert_eq!(pt0, b"hello bot");

        let (s_seq0, s_ct0) = server_session
            .tx
            .seal_next(b"shdr0", b"ack from bot")
            .expect("s2c seal 0");
        assert_eq!(s_seq0, 0);
        let s_pt0 = client_session
            .rx
            .open_at(s_seq0, b"shdr0", &s_ct0)
            .expect("c rx 0");
        assert_eq!(s_pt0, b"ack from bot");

        // Replay rejection
        assert_eq!(
            server_session.rx.open_at(0, b"hdr0", &ct0).unwrap_err(),
            ProtocolError::ReplayDetected {
                expected: 1,
                received: 0,
            }
        );

        // Out-of-order rejection
        let (seq1, ct1) = client_session
            .tx
            .seal_next(b"hdr1", b"msg 1")
            .expect("seal 1");
        let (seq2, ct2) = client_session
            .tx
            .seal_next(b"hdr2", b"msg 2")
            .expect("seal 2");
        assert_eq!(seq1, 1);
        assert_eq!(seq2, 2);
        assert_eq!(
            server_session.rx.open_at(seq2, b"hdr2", &ct2).unwrap_err(),
            ProtocolError::OutOfOrderSequence {
                expected: 1,
                received: 2,
            }
        );

        // Wrong-direction reflection attack: feeding client's ciphertext into client's rx fails
        assert_eq!(
            client_session.rx.open_at(1, b"hdr1", &ct1).unwrap_err(),
            ProtocolError::DecryptionFailed
        );
        // Counter MUST NOT have advanced after failed decryption
        assert_eq!(client_session.rx.next_sequence(), 1);

        // Now deliver seq1 and seq2 in order
        assert_eq!(
            server_session
                .rx
                .open_at(seq1, b"hdr1", &ct1)
                .expect("rx 1"),
            b"msg 1"
        );
        assert_eq!(
            server_session
                .rx
                .open_at(seq2, b"hdr2", &ct2)
                .expect("rx 2"),
            b"msg 2"
        );

        // Symmetric ratchet rekey
        client_session.tx.rekey().expect("client tx rekey");
        server_session.rx.rekey().expect("server rx rekey");
        assert_eq!(client_session.tx.epoch(), 1);
        assert_eq!(client_session.tx.next_sequence(), 0);
        let (r_seq, r_ct) = client_session
            .tx
            .seal_next(b"rekey-hdr", b"post-rekey payload")
            .expect("post-rekey seal");
        assert_eq!(r_seq, 0);
        assert_eq!(
            server_session
                .rx
                .open_at(r_seq, b"rekey-hdr", &r_ct)
                .expect("post-rekey open"),
            b"post-rekey payload"
        );
    }

    #[test]
    fn handshake_rejects_tampered_client_or_server_signatures() {
        let client_id = EignaIdentity::generate().expect("client");
        let server_id = EignaIdentity::generate().expect("server");
        let uri: EignaUri = "eigna://vm/vm-shared-01".parse().expect("uri");

        let (_state, ch) = ClientHandshakeState::start(&client_id, &uri).expect("start");

        // Tamper ClientHello ML-DSA-87 alone
        let mut bad_ch_pq = ch.clone();
        bad_ch_pq.mldsa_sig = flip_b64(&bad_ch_pq.mldsa_sig);
        assert_eq!(
            ServerHello::respond(&server_id, &bad_ch_pq, &client_id.public_identity(), &uri)
                .unwrap_err(),
            ProtocolError::SignatureVerificationFailed("ml-dsa-87")
        );

        // Tamper ClientHello Ed25519 alone
        let mut bad_ch_ed = ch;
        bad_ch_ed.ed25519_sig = flip_b64(&bad_ch_ed.ed25519_sig);
        assert_eq!(
            ServerHello::respond(&server_id, &bad_ch_ed, &client_id.public_identity(), &uri)
                .unwrap_err(),
            ProtocolError::SignatureVerificationFailed("ed25519")
        );

        // Tamper ServerHello ML-DSA-87 alone
        let (state2, ch2) = ClientHandshakeState::start(&client_id, &uri).expect("start 2");
        let (mut sh2, _srv) =
            ServerHello::respond(&server_id, &ch2, &client_id.public_identity(), &uri)
                .expect("respond 2");
        sh2.mldsa_sig = flip_b64(&sh2.mldsa_sig);
        assert_eq!(
            state2
                .finish(&sh2, &server_id.public_identity())
                .unwrap_err(),
            ProtocolError::SignatureVerificationFailed("ml-dsa-87")
        );
    }
}
