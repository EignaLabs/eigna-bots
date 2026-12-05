//! Audited post-quantum hybrid cryptography for `eigna-v1`.
//!
//! Primitives are provided exclusively by `aws-lc-rs` and `rustls`:
//! - Hybrid KEM: `X25519 + ML-KEM-1024` (NIST FIPS 203 Level 5)
//! - Key derivation: `HKDF-SHA-384`
//! - Authenticated encryption: `AES-256-GCM`
//! - Composite hybrid signatures: `Ed25519 + ML-DSA-87` (NIST FIPS 204 Level 5)
//! - Transport TLS 1.3: `X25519MLKEM768` (RFC 10024) preferred

use std::fmt;

use aws_lc_rs::aead::{self, Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use aws_lc_rs::agreement::{self, EphemeralPrivateKey, UnparsedPublicKey as AgreementPublicKey};
use aws_lc_rs::hkdf;
use aws_lc_rs::kem::{Ciphertext, DecapsulationKey, EncapsulationKey, ML_KEM_1024};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use aws_lc_rs::signature::{
    Ed25519KeyPair, KeyPair, PqdsaKeyPair, UnparsedPublicKey as SigPublicKey, ED25519, ML_DSA_87,
    ML_DSA_87_SIGNING,
};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rustls::crypto::CryptoProvider;
use rustls::NamedGroup;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha384};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::uri::EignaUri;
use crate::{
    ProtocolError, AEAD_ALGORITHM_V1, ENVELOPE_SCHEMA_V1, KEM_ALGORITHM_V1, SIG_ALGORITHM_V1,
    SUITE_ID_V1,
};

/// X25519 raw key length in bytes.
pub const X25519_KEY_LEN: usize = 32;
/// ML-KEM-1024 encapsulation (public) key length in bytes (NIST FIPS 203).
pub const MLKEM_1024_PK_LEN: usize = 1568;
/// ML-KEM-1024 decapsulation (private) key length in bytes (NIST FIPS 203).
pub const MLKEM_1024_DK_LEN: usize = 3168;
/// ML-KEM-1024 ciphertext length in bytes (NIST FIPS 203).
pub const MLKEM_1024_CT_LEN: usize = 1568;
/// ML-KEM-1024 shared secret length in bytes.
pub const MLKEM_1024_SS_LEN: usize = 32;
/// Ed25519 seed length in bytes.
pub const ED25519_SEED_LEN: usize = 32;
/// Ed25519 raw public key length in bytes.
pub const ED25519_PK_LEN: usize = 32;
/// Ed25519 signature length in bytes.
pub const ED25519_SIG_LEN: usize = 64;
/// ML-DSA-87 seed length in bytes (NIST FIPS 204).
pub const MLDSA_87_SEED_LEN: usize = 32;
/// ML-DSA-87 raw public key length in bytes (NIST FIPS 204).
pub const MLDSA_87_PK_LEN: usize = 2592;
/// ML-DSA-87 signature length in bytes (NIST FIPS 204).
pub const MLDSA_87_SIG_LEN: usize = 4627;
/// AES-256-GCM key length in bytes.
pub const AES_256_GCM_KEY_LEN: usize = 32;
/// AES-256-GCM nonce length in bytes.
pub const AES_256_GCM_NONCE_LEN: usize = 12;
/// AES-256-GCM authentication tag length in bytes.
pub const AES_256_GCM_TAG_LEN: usize = 16;

const DOMAIN_IDENTITY_FP: &[u8] = b"eigna-v1/identity-fingerprint";
const DOMAIN_SIG_ED25519: &[u8] = b"eigna-v1/sig/ed25519\0";
const DOMAIN_SIG_MLDSA87: &[u8] = b"eigna-v1/sig/mldsa87\0";
const DOMAIN_ENVELOPE_TRANSCRIPT: &[u8] = b"eigna-v1/envelope-transcript";
const DOMAIN_ENVELOPE_SALT: &[u8] = b"eigna-v1/envelope-salt";
const DOMAIN_ENVELOPE_AEAD_KEY: &[u8] = b"eigna-v1/envelope/aead-key";
const DOMAIN_ENVELOPE_AAD: &[u8] = b"eigna-v1/envelope-aad";
const DOMAIN_ENVELOPE_SIG: &[u8] = b"eigna-v1/envelope-sig";

/// Composite hybrid signature containing both `Ed25519` and `ML-DSA-87` signatures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HybridSignature {
    /// Classical 64-byte `Ed25519` signature.
    pub ed25519: Vec<u8>,
    /// Post-quantum 4627-byte `ML-DSA-87` signature.
    pub mldsa87: Vec<u8>,
}

/// Serializable, zeroizing secret key bundle for persisting and restoring an [`EignaIdentity`].
///
/// `Debug` is manually redacted so secret material is never logged.
#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct EignaIdentitySecret {
    /// Suite identifier (`"eigna-v1"`).
    pub suite: String,
    /// Base64-encoded 32-byte `X25519` private scalar.
    pub x25519_sk: String,
    /// Base64-encoded 32-byte `Ed25519` private seed.
    pub ed25519_seed: String,
    /// Base64-encoded 32-byte `ML-DSA-87` private seed (FIPS 204).
    pub mldsa87_seed: String,
    /// Base64-encoded 3168-byte `ML-KEM-1024` decapsulation key (FIPS 203).
    pub mlkem1024_dk: String,
    /// Base64-encoded 1568-byte `ML-KEM-1024` encapsulation key (FIPS 203).
    pub mlkem1024_ek: String,
}

impl fmt::Debug for EignaIdentitySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EignaIdentitySecret([REDACTED])")
    }
}

/// Public identity bundle for an Eigna node, Bot, service, or user device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EignaPublicIdentity {
    /// Cryptographic suite identifier (`"eigna-v1"`).
    pub suite: String,
    /// Base64-encoded 32-byte `X25519` public key.
    pub x25519_pk: String,
    /// Base64-encoded 1568-byte `ML-KEM-1024` encapsulation key.
    pub mlkem1024_pk: String,
    /// Base64-encoded 32-byte `Ed25519` verifying key.
    pub ed25519_pk: String,
    /// Base64-encoded 2592-byte `ML-DSA-87` verifying key.
    pub mldsa87_pk: String,
}

pub(crate) struct DecodedPublicKeys {
    pub(crate) x25519: [u8; X25519_KEY_LEN],
    pub(crate) mlkem1024: Vec<u8>,
    pub(crate) ed25519: [u8; ED25519_PK_LEN],
    pub(crate) mldsa87: Vec<u8>,
}

impl EignaPublicIdentity {
    /// Validates suite identifier and exact byte lengths of all four public keys.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        let _ = self.decode_keys()?;
        Ok(())
    }

    pub(crate) fn decode_keys(&self) -> Result<DecodedPublicKeys, ProtocolError> {
        if self.suite != SUITE_ID_V1 {
            return Err(ProtocolError::UnsupportedSuite(self.suite.clone()));
        }
        let x25519 = decode_exact_array::<X25519_KEY_LEN>(&self.x25519_pk, "x25519_pk")?;
        let mlkem1024 = decode_exact_vec(&self.mlkem1024_pk, MLKEM_1024_PK_LEN, "mlkem1024_pk")?;
        let ed25519 = decode_exact_array::<ED25519_PK_LEN>(&self.ed25519_pk, "ed25519_pk")?;
        let mldsa87 = decode_exact_vec(&self.mldsa87_pk, MLDSA_87_PK_LEN, "mldsa87_pk")?;

        // Validate that the ML-KEM-1024 public key parses cleanly in aws-lc.
        let _ = EncapsulationKey::new(&ML_KEM_1024, &mlkem1024)
            .map_err(|_| ProtocolError::InvalidKeyMaterial("mlkem1024_pk"))?;

        Ok(DecodedPublicKeys {
            x25519,
            mlkem1024,
            ed25519,
            mldsa87,
        })
    }

    /// Computes the canonical lowercase 64-hex SHA-256 identity fingerprint bound to all four keys.
    pub fn fingerprint(&self) -> Result<String, ProtocolError> {
        let keys = self.decode_keys()?;
        Ok(compute_fingerprint(
            &keys.x25519,
            &keys.mlkem1024,
            &keys.ed25519,
            &keys.mldsa87,
        ))
    }

    /// Verifies BOTH `Ed25519` and `ML-DSA-87` composite signatures over `digest`.
    ///
    /// Fails closed if either signature is invalid or has an unexpected byte length.
    pub fn verify_hybrid(
        &self,
        digest: &[u8],
        ed25519_sig: &[u8],
        mldsa87_sig: &[u8],
    ) -> Result<(), ProtocolError> {
        let keys = self.decode_keys()?;
        if ed25519_sig.len() != ED25519_SIG_LEN {
            return Err(ProtocolError::SignatureVerificationFailed("ed25519"));
        }
        if mldsa87_sig.len() != MLDSA_87_SIG_LEN {
            return Err(ProtocolError::SignatureVerificationFailed("ml-dsa-87"));
        }

        let ed_msg = domain_prefixed(DOMAIN_SIG_ED25519, digest);
        SigPublicKey::new(&ED25519, &keys.ed25519)
            .verify(&ed_msg, ed25519_sig)
            .map_err(|_| ProtocolError::SignatureVerificationFailed("ed25519"))?;

        let pq_msg = domain_prefixed(DOMAIN_SIG_MLDSA87, digest);
        SigPublicKey::new(&ML_DSA_87, &keys.mldsa87)
            .verify(&pq_msg, mldsa87_sig)
            .map_err(|_| ProtocolError::SignatureVerificationFailed("ml-dsa-87"))?;

        Ok(())
    }
}

#[derive(Zeroize, ZeroizeOnDrop)]
pub(crate) struct RawIdentitySecret {
    pub(crate) x25519_sk: [u8; X25519_KEY_LEN],
    pub(crate) ed25519_seed: [u8; ED25519_SEED_LEN],
    pub(crate) mldsa87_seed: [u8; MLDSA_87_SEED_LEN],
    pub(crate) mlkem1024_dk: Vec<u8>,
    pub(crate) mlkem1024_ek: Vec<u8>,
}

/// Long-term post-quantum hybrid identity holding `X25519`, `ML-KEM-1024`, `Ed25519`, and `ML-DSA-87`.
pub struct EignaIdentity {
    x25519_seed: Zeroizing<[u8; X25519_KEY_LEN]>,
    x25519_sk: agreement::PrivateKey,
    x25519_pk: [u8; X25519_KEY_LEN],
    mlkem_dk: DecapsulationKey,
    mlkem_pk: Vec<u8>,
    ed25519_seed: Zeroizing<[u8; ED25519_SEED_LEN]>,
    ed25519_kp: Ed25519KeyPair,
    mldsa_seed: Zeroizing<[u8; MLDSA_87_SEED_LEN]>,
    mldsa_kp: PqdsaKeyPair,
    fingerprint: String,
}

impl fmt::Debug for EignaIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EignaIdentity")
            .field("suite", &SUITE_ID_V1)
            .field("fingerprint", &self.fingerprint)
            .finish_non_exhaustive()
    }
}

impl EignaIdentity {
    /// Generates a fresh `eigna-v1` hybrid identity using the OS CSPRNG.
    pub fn generate() -> Result<Self, ProtocolError> {
        let rng = SystemRandom::new();
        let mut x25519_seed = Zeroizing::new([0u8; X25519_KEY_LEN]);
        let mut ed25519_seed = Zeroizing::new([0u8; ED25519_SEED_LEN]);
        let mut mldsa_seed = Zeroizing::new([0u8; MLDSA_87_SEED_LEN]);

        rng.fill(x25519_seed.as_mut())
            .map_err(|_| ProtocolError::CryptoInternal("rng x25519"))?;
        rng.fill(ed25519_seed.as_mut())
            .map_err(|_| ProtocolError::CryptoInternal("rng ed25519"))?;
        rng.fill(mldsa_seed.as_mut())
            .map_err(|_| ProtocolError::CryptoInternal("rng mldsa87"))?;

        let mlkem_dk = DecapsulationKey::generate(&ML_KEM_1024)
            .map_err(|_| ProtocolError::CryptoInternal("ml-kem-1024 keygen"))?;
        let mlkem_ek = mlkem_dk
            .encapsulation_key()
            .map_err(|_| ProtocolError::CryptoInternal("ml-kem-1024 public key"))?;
        let mlkem_pk = mlkem_ek
            .key_bytes()
            .map_err(|_| ProtocolError::CryptoInternal("ml-kem-1024 public bytes"))?
            .as_ref()
            .to_vec();

        Self::from_parts(x25519_seed, ed25519_seed, mldsa_seed, mlkem_dk, mlkem_pk)
    }

    /// Deterministically reconstructs an identity from an exported [`EignaIdentitySecret`].
    ///
    /// Validates every key size and verifies `ML-KEM-1024` encapsulation/decapsulation consistency.
    pub fn from_secret(secret: &EignaIdentitySecret) -> Result<Self, ProtocolError> {
        if secret.suite != SUITE_ID_V1 {
            return Err(ProtocolError::UnsupportedSuite(secret.suite.clone()));
        }

        let raw = RawIdentitySecret {
            x25519_sk: decode_exact_array::<X25519_KEY_LEN>(&secret.x25519_sk, "x25519_sk")?,
            ed25519_seed: decode_exact_array::<ED25519_SEED_LEN>(
                &secret.ed25519_seed,
                "ed25519_seed",
            )?,
            mldsa87_seed: decode_exact_array::<MLDSA_87_SEED_LEN>(
                &secret.mldsa87_seed,
                "mldsa87_seed",
            )?,
            mlkem1024_dk: decode_exact_vec(
                &secret.mlkem1024_dk,
                MLKEM_1024_DK_LEN,
                "mlkem1024_dk",
            )?,
            mlkem1024_ek: decode_exact_vec(
                &secret.mlkem1024_ek,
                MLKEM_1024_PK_LEN,
                "mlkem1024_ek",
            )?,
        };

        Self::from_raw_secret(&raw)
    }

    pub(crate) fn from_raw_secret(raw: &RawIdentitySecret) -> Result<Self, ProtocolError> {
        if raw.mlkem1024_dk.len() != MLKEM_1024_DK_LEN {
            return Err(ProtocolError::InvalidEncoding("mlkem1024_dk"));
        }
        if raw.mlkem1024_ek.len() != MLKEM_1024_PK_LEN {
            return Err(ProtocolError::InvalidEncoding("mlkem1024_ek"));
        }

        let x25519_seed = Zeroizing::new(raw.x25519_sk);
        let ed25519_seed = Zeroizing::new(raw.ed25519_seed);
        let mldsa_seed = Zeroizing::new(raw.mldsa87_seed);

        let mlkem_dk = DecapsulationKey::new(&ML_KEM_1024, &raw.mlkem1024_dk)
            .map_err(|_| ProtocolError::InvalidKeyMaterial("mlkem1024_dk"))?;
        let mlkem_ek = EncapsulationKey::new(&ML_KEM_1024, &raw.mlkem1024_ek)
            .map_err(|_| ProtocolError::InvalidKeyMaterial("mlkem1024_ek"))?;

        // Consistency self-check: ensure restored ML-KEM encapsulation and decapsulation keys match.
        let (ct, ss_enc) = mlkem_ek
            .encapsulate()
            .map_err(|_| ProtocolError::InvalidKeyMaterial("mlkem1024_ek encapsulate"))?;
        let ss_dec = mlkem_dk
            .decapsulate(ct)
            .map_err(|_| ProtocolError::InvalidKeyMaterial("mlkem1024_dk decapsulate"))?;
        if ss_enc.as_ref() != ss_dec.as_ref() {
            return Err(ProtocolError::InvalidKeyMaterial(
                "mlkem1024 keypair mismatch",
            ));
        }

        Self::from_parts(
            x25519_seed,
            ed25519_seed,
            mldsa_seed,
            mlkem_dk,
            raw.mlkem1024_ek.clone(),
        )
    }

    fn from_parts(
        x25519_seed: Zeroizing<[u8; X25519_KEY_LEN]>,
        ed25519_seed: Zeroizing<[u8; ED25519_SEED_LEN]>,
        mldsa_seed: Zeroizing<[u8; MLDSA_87_SEED_LEN]>,
        mlkem_dk: DecapsulationKey,
        mlkem_pk: Vec<u8>,
    ) -> Result<Self, ProtocolError> {
        let x25519_sk = agreement::PrivateKey::from_private_key(&agreement::X25519, &*x25519_seed)
            .map_err(|_| ProtocolError::InvalidKeyMaterial("x25519_sk"))?;
        let x25519_pub = x25519_sk
            .compute_public_key()
            .map_err(|_| ProtocolError::CryptoInternal("x25519 public key"))?;
        let x25519_pk: [u8; X25519_KEY_LEN] = x25519_pub
            .as_ref()
            .try_into()
            .map_err(|_| ProtocolError::CryptoInternal("x25519 public key length"))?;

        let ed25519_kp = Ed25519KeyPair::from_seed_unchecked(&*ed25519_seed)
            .map_err(|_| ProtocolError::InvalidKeyMaterial("ed25519_seed"))?;
        let mldsa_kp = PqdsaKeyPair::from_seed(&ML_DSA_87_SIGNING, &*mldsa_seed)
            .map_err(|_| ProtocolError::InvalidKeyMaterial("mldsa87_seed"))?;

        let fingerprint = compute_fingerprint(
            &x25519_pk,
            &mlkem_pk,
            ed25519_kp.public_key().as_ref(),
            mldsa_kp.public_key().as_ref(),
        );

        Ok(Self {
            x25519_seed,
            x25519_sk,
            x25519_pk,
            mlkem_dk,
            mlkem_pk,
            ed25519_seed,
            ed25519_kp,
            mldsa_seed,
            mldsa_kp,
            fingerprint,
        })
    }

    pub(crate) fn export_raw_secret(&self) -> Result<RawIdentitySecret, ProtocolError> {
        let mlkem_dk_bytes = self
            .mlkem_dk
            .key_bytes()
            .map_err(|_| ProtocolError::CryptoInternal("ml-kem-1024 export"))?;
        Ok(RawIdentitySecret {
            x25519_sk: *self.x25519_seed,
            ed25519_seed: *self.ed25519_seed,
            mldsa87_seed: *self.mldsa_seed,
            mlkem1024_dk: mlkem_dk_bytes.as_ref().to_vec(),
            mlkem1024_ek: self.mlkem_pk.clone(),
        })
    }

    /// Exports the zeroizing secret bundle for secure persistence in a keychain or vault.
    pub fn export_secret(&self) -> Result<EignaIdentitySecret, ProtocolError> {
        let raw = self.export_raw_secret()?;
        Ok(EignaIdentitySecret {
            suite: SUITE_ID_V1.to_owned(),
            x25519_sk: B64.encode(raw.x25519_sk),
            ed25519_seed: B64.encode(raw.ed25519_seed),
            mldsa87_seed: B64.encode(raw.mldsa87_seed),
            mlkem1024_dk: B64.encode(&raw.mlkem1024_dk),
            mlkem1024_ek: B64.encode(&raw.mlkem1024_ek),
        })
    }

    /// Returns the public key bundle safe to publish or exchange on the wire.
    #[must_use]
    pub fn public_identity(&self) -> EignaPublicIdentity {
        EignaPublicIdentity {
            suite: SUITE_ID_V1.to_owned(),
            x25519_pk: B64.encode(self.x25519_pk),
            mlkem1024_pk: B64.encode(&self.mlkem_pk),
            ed25519_pk: B64.encode(self.ed25519_kp.public_key().as_ref()),
            mldsa87_pk: B64.encode(self.mldsa_kp.public_key().as_ref()),
        }
    }

    /// Returns the canonical 64-hex SHA-256 identity fingerprint.
    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// Signs `digest` using BOTH `Ed25519` and `ML-DSA-87` with distinct domain prefixes.
    pub fn sign_hybrid(&self, digest: &[u8]) -> Result<HybridSignature, ProtocolError> {
        let ed_msg = domain_prefixed(DOMAIN_SIG_ED25519, digest);
        let ed25519 = self
            .ed25519_kp
            .try_sign(&ed_msg)
            .map_err(|_| ProtocolError::CryptoInternal("ed25519 sign"))?
            .as_ref()
            .to_vec();

        let pq_msg = domain_prefixed(DOMAIN_SIG_MLDSA87, digest);
        let mut mldsa87 = vec![0u8; MLDSA_87_SIG_LEN];
        let written = self
            .mldsa_kp
            .sign(&pq_msg, &mut mldsa87)
            .map_err(|_| ProtocolError::CryptoInternal("ml-dsa-87 sign"))?;
        if written != MLDSA_87_SIG_LEN {
            return Err(ProtocolError::CryptoInternal("ml-dsa-87 sig length"));
        }

        Ok(HybridSignature { ed25519, mldsa87 })
    }
}

/// Self-contained authenticated post-quantum hybrid encrypted envelope (`eigna-envelope-v1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EignaEnvelope {
    /// Envelope JSON schema identifier (`"eigna-envelope-v1"`).
    pub schema: String,
    /// Cryptographic suite identifier (`"eigna-v1"`).
    pub suite: String,
    /// Hybrid KEM identifier (`"X25519+ML-KEM-1024"`).
    pub kem: String,
    /// AEAD identifier (`"AES-256-GCM"`).
    pub aead: String,
    /// Composite hybrid signature identifier (`"Ed25519+ML-DSA-87"`).
    pub sig: String,
    /// Canonical target `eigna://` URI bound into KDF, AAD, and signatures.
    pub uri: String,
    /// Base64-encoded caller-supplied associated authenticated data.
    pub aad: String,
    /// Base64-encoded 32-byte ephemeral `X25519` public key.
    pub ephemeral_x25519_pk: String,
    /// Base64-encoded 1568-byte `ML-KEM-1024` ciphertext.
    pub mlkem_ct: String,
    /// Base64-encoded 12-byte `AES-256-GCM` nonce.
    pub nonce: String,
    /// Base64-encoded `AES-256-GCM` ciphertext with appended 16-byte authentication tag.
    pub ciphertext: String,
    /// Base64-encoded 64-byte `Ed25519` signature.
    pub ed25519_sig: String,
    /// Base64-encoded 4627-byte `ML-DSA-87` signature.
    pub mldsa_sig: String,
    /// Lowercase 64-hex SHA-256 fingerprint of the sender's [`EignaPublicIdentity`].
    pub sender_fingerprint: String,
}

/// Seals `plaintext` into a signed, hybrid-encrypted [`EignaEnvelope`] bound to `uri` and `aad`.
pub fn seal_envelope(
    sender: &EignaIdentity,
    recipient_pub: &EignaPublicIdentity,
    uri: &EignaUri,
    aad: &[u8],
    plaintext: &[u8],
) -> Result<EignaEnvelope, ProtocolError> {
    uri.validate()?;
    let uri_str = uri.canonical();
    let recipient_keys = recipient_pub.decode_keys()?;
    let recipient_fp = compute_fingerprint(
        &recipient_keys.x25519,
        &recipient_keys.mlkem1024,
        &recipient_keys.ed25519,
        &recipient_keys.mldsa87,
    );

    let rng = SystemRandom::new();

    // 1. Ephemeral X25519 agreement
    let eph_sk = EphemeralPrivateKey::generate(&agreement::X25519, &rng)
        .map_err(|_| ProtocolError::CryptoInternal("ephemeral x25519 keygen"))?;
    let eph_pk = eph_sk
        .compute_public_key()
        .map_err(|_| ProtocolError::CryptoInternal("ephemeral x25519 pubkey"))?;
    let eph_pk_bytes: [u8; X25519_KEY_LEN] = eph_pk
        .as_ref()
        .try_into()
        .map_err(|_| ProtocolError::CryptoInternal("ephemeral x25519 pubkey length"))?;

    let peer_x25519 = AgreementPublicKey::new(&agreement::X25519, &recipient_keys.x25519);
    let ss_x25519 = agreement::agree_ephemeral(
        eph_sk,
        peer_x25519,
        ProtocolError::CryptoInternal("x25519 agreement"),
        |secret| {
            let mut out = Zeroizing::new([0u8; X25519_KEY_LEN]);
            if secret.len() != X25519_KEY_LEN {
                return Err(ProtocolError::CryptoInternal("x25519 shared secret length"));
            }
            out.copy_from_slice(secret);
            Ok(out)
        },
    )?;

    // 2. ML-KEM-1024 encapsulation
    let recipient_ek = EncapsulationKey::new(&ML_KEM_1024, &recipient_keys.mlkem1024)
        .map_err(|_| ProtocolError::InvalidKeyMaterial("recipient mlkem1024_pk"))?;
    let (mlkem_ct, ss_mlkem) = recipient_ek
        .encapsulate()
        .map_err(|_| ProtocolError::CryptoInternal("ml-kem-1024 encapsulate"))?;

    // 3. Random 96-bit AES-GCM nonce
    let mut nonce_bytes = [0u8; AES_256_GCM_NONCE_LEN];
    rng.fill(&mut nonce_bytes)
        .map_err(|_| ProtocolError::CryptoInternal("rng nonce"))?;

    // 4. Hybrid KDF (HKDF-SHA-384) bound to URI, identities, ephemeral KEM values, and AAD
    let transcript = envelope_transcript_hash(
        &uri_str,
        sender.fingerprint(),
        &recipient_fp,
        &eph_pk_bytes,
        &recipient_keys.x25519,
        mlkem_ct.as_ref(),
        &recipient_keys.mlkem1024,
        aad,
    );
    let aead_key = derive_envelope_aead_key(&ss_x25519, ss_mlkem.as_ref(), &uri_str, &transcript)?;

    // 5. AES-256-GCM encryption
    let gcm_aad = envelope_gcm_aad(
        &uri_str,
        sender.fingerprint(),
        &recipient_fp,
        &eph_pk_bytes,
        mlkem_ct.as_ref(),
        &nonce_bytes,
        aad,
    );
    let unbound = UnboundKey::new(&AES_256_GCM, &*aead_key)
        .map_err(|_| ProtocolError::CryptoInternal("aes-256-gcm key init"))?;
    let key = LessSafeKey::new(unbound);
    let mut ciphertext = plaintext.to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce_bytes),
        Aad::from(gcm_aad.as_slice()),
        &mut ciphertext,
    )
    .map_err(|_| ProtocolError::CryptoInternal("aes-256-gcm seal"))?;

    // 6. Composite hybrid signature (Ed25519 + ML-DSA-87) over full envelope digest
    let sig_digest = envelope_sig_digest(
        &uri_str,
        sender.fingerprint(),
        &recipient_fp,
        aad,
        &eph_pk_bytes,
        mlkem_ct.as_ref(),
        &nonce_bytes,
        &ciphertext,
    );
    let sig = sender.sign_hybrid(&sig_digest)?;

    Ok(EignaEnvelope {
        schema: ENVELOPE_SCHEMA_V1.to_owned(),
        suite: SUITE_ID_V1.to_owned(),
        kem: KEM_ALGORITHM_V1.to_owned(),
        aead: AEAD_ALGORITHM_V1.to_owned(),
        sig: SIG_ALGORITHM_V1.to_owned(),
        uri: uri_str,
        aad: B64.encode(aad),
        ephemeral_x25519_pk: B64.encode(eph_pk_bytes),
        mlkem_ct: B64.encode(mlkem_ct.as_ref()),
        nonce: B64.encode(nonce_bytes),
        ciphertext: B64.encode(&ciphertext),
        ed25519_sig: B64.encode(&sig.ed25519),
        mldsa_sig: B64.encode(&sig.mldsa87),
        sender_fingerprint: sender.fingerprint().to_owned(),
    })
}

struct VerifiedEnvelopeParts {
    sender_fp: String,
    aad: Vec<u8>,
    eph_pk: [u8; X25519_KEY_LEN],
    mlkem_ct: Vec<u8>,
    nonce: [u8; AES_256_GCM_NONCE_LEN],
    ciphertext: Vec<u8>,
}

fn validate_and_verify_envelope(
    recipient_fp: &str,
    sender_pub: &EignaPublicIdentity,
    envelope: &EignaEnvelope,
) -> Result<VerifiedEnvelopeParts, ProtocolError> {
    if envelope.schema != ENVELOPE_SCHEMA_V1 {
        return Err(ProtocolError::DowngradeRefused("envelope schema"));
    }
    if envelope.suite != SUITE_ID_V1 {
        return Err(ProtocolError::UnsupportedSuite(envelope.suite.clone()));
    }
    if envelope.kem != KEM_ALGORITHM_V1 {
        return Err(ProtocolError::DowngradeRefused("kem algorithm"));
    }
    if envelope.aead != AEAD_ALGORITHM_V1 {
        return Err(ProtocolError::DowngradeRefused("aead algorithm"));
    }
    if envelope.sig != SIG_ALGORITHM_V1 {
        return Err(ProtocolError::DowngradeRefused("signature algorithm"));
    }

    let parsed_uri = EignaUri::parse(&envelope.uri)?;
    if parsed_uri.canonical() != envelope.uri {
        return Err(ProtocolError::InvalidEncoding("non-canonical uri"));
    }

    let sender_fp = sender_pub.fingerprint()?;
    if envelope.sender_fingerprint != sender_fp {
        return Err(ProtocolError::IdentityMismatch);
    }

    let aad = B64
        .decode(&envelope.aad)
        .map_err(|_| ProtocolError::InvalidEncoding("aad"))?;
    let eph_pk =
        decode_exact_array::<X25519_KEY_LEN>(&envelope.ephemeral_x25519_pk, "ephemeral_x25519_pk")?;
    let mlkem_ct = decode_exact_vec(&envelope.mlkem_ct, MLKEM_1024_CT_LEN, "mlkem_ct")?;
    let nonce = decode_exact_array::<AES_256_GCM_NONCE_LEN>(&envelope.nonce, "nonce")?;
    let ciphertext = B64
        .decode(&envelope.ciphertext)
        .map_err(|_| ProtocolError::InvalidEncoding("ciphertext"))?;
    if ciphertext.len() < AES_256_GCM_TAG_LEN {
        return Err(ProtocolError::InvalidEncoding("ciphertext too short"));
    }
    let ed25519_sig = decode_exact_vec(&envelope.ed25519_sig, ED25519_SIG_LEN, "ed25519_sig")?;
    let mldsa_sig = decode_exact_vec(&envelope.mldsa_sig, MLDSA_87_SIG_LEN, "mldsa_sig")?;

    // Verify BOTH Ed25519 and ML-DSA-87 BEFORE touching any private KEM/AEAD keys.
    let sig_digest = envelope_sig_digest(
        &envelope.uri,
        &sender_fp,
        recipient_fp,
        &aad,
        &eph_pk,
        &mlkem_ct,
        &nonce,
        &ciphertext,
    );
    sender_pub.verify_hybrid(&sig_digest, &ed25519_sig, &mldsa_sig)?;

    Ok(VerifiedEnvelopeParts {
        sender_fp,
        aad,
        eph_pk,
        mlkem_ct,
        nonce,
        ciphertext,
    })
}

/// Verifies envelope schema, algorithm downgrade rules, canonical URI, and BOTH composite
/// hybrid signatures (`Ed25519` and `ML-DSA-87`) without requiring the recipient's private key.
///
/// Useful for zero-knowledge relays and vault gateways that authenticate traffic in transit.
pub fn verify_envelope_signatures(
    recipient_pub: &EignaPublicIdentity,
    sender_pub: &EignaPublicIdentity,
    envelope: &EignaEnvelope,
) -> Result<(), ProtocolError> {
    let recipient_fp = recipient_pub.fingerprint()?;
    let _ = validate_and_verify_envelope(&recipient_fp, sender_pub, envelope)?;
    Ok(())
}

/// Verifies BOTH `Ed25519` and `ML-DSA-87` signatures BEFORE decapsulating and decrypting.
///
/// Fails closed on any downgrade, URI mismatch, identity mismatch, or signature failure.
pub fn open_envelope(
    recipient: &EignaIdentity,
    sender_pub: &EignaPublicIdentity,
    envelope: &EignaEnvelope,
) -> Result<Vec<u8>, ProtocolError> {
    let mut parts = validate_and_verify_envelope(recipient.fingerprint(), sender_pub, envelope)?;

    // Decapsulate X25519 + ML-KEM-1024
    let peer_eph = AgreementPublicKey::new(&agreement::X25519, &parts.eph_pk);
    let ss_x25519 = agreement::agree(
        &recipient.x25519_sk,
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

    let ss_mlkem = recipient
        .mlkem_dk
        .decapsulate(Ciphertext::from(parts.mlkem_ct.as_slice()))
        .map_err(|_| ProtocolError::DecryptionFailed)?;

    let transcript = envelope_transcript_hash(
        &envelope.uri,
        &parts.sender_fp,
        recipient.fingerprint(),
        &parts.eph_pk,
        &recipient.x25519_pk,
        &parts.mlkem_ct,
        &recipient.mlkem_pk,
        &parts.aad,
    );
    let aead_key =
        derive_envelope_aead_key(&ss_x25519, ss_mlkem.as_ref(), &envelope.uri, &transcript)?;

    let gcm_aad = envelope_gcm_aad(
        &envelope.uri,
        &parts.sender_fp,
        recipient.fingerprint(),
        &parts.eph_pk,
        &parts.mlkem_ct,
        &parts.nonce,
        &parts.aad,
    );
    let unbound = UnboundKey::new(&AES_256_GCM, &*aead_key)
        .map_err(|_| ProtocolError::CryptoInternal("aes-256-gcm key init"))?;
    let key = LessSafeKey::new(unbound);
    let plaintext = key
        .open_in_place(
            Nonce::assume_unique_for_key(parts.nonce),
            Aad::from(gcm_aad.as_slice()),
            &mut parts.ciphertext,
        )
        .map_err(|_| ProtocolError::DecryptionFailed)?;

    Ok(plaintext.to_vec())
}

/// Builds a `rustls` [`CryptoProvider`] backed by `aws-lc-rs` with `X25519MLKEM768` first.
#[must_use]
pub fn pq_tls_provider() -> CryptoProvider {
    let mut provider = rustls::crypto::aws_lc_rs::default_provider();
    let pq_group = rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768;
    let first_is_pq = provider
        .kx_groups
        .first()
        .is_some_and(|g| g.name() == NamedGroup::X25519MLKEM768);
    if !first_is_pq {
        provider
            .kx_groups
            .retain(|g| g.name() != NamedGroup::X25519MLKEM768);
        provider.kx_groups.insert(0, pq_group);
    }
    provider
}

/// Installs the post-quantum `rustls` provider (`X25519MLKEM768` preferred) as process default.
///
/// Idempotent if an already-installed default provider also prefers `X25519MLKEM768`.
pub fn install_pq_tls_provider() -> Result<(), ProtocolError> {
    if let Some(existing) = CryptoProvider::get_default() {
        if existing
            .kx_groups
            .first()
            .is_some_and(|g| g.name() == NamedGroup::X25519MLKEM768)
        {
            return Ok(());
        }
        return Err(ProtocolError::TlsProviderMismatch);
    }

    match pq_tls_provider().install_default() {
        Ok(()) => Ok(()),
        Err(_) => {
            // Handle concurrent installation race by verifying the winning provider.
            if CryptoProvider::get_default().is_some_and(|p| {
                p.kx_groups
                    .first()
                    .is_some_and(|g| g.name() == NamedGroup::X25519MLKEM768)
            }) {
                Ok(())
            } else {
                Err(ProtocolError::TlsProviderMismatch)
            }
        }
    }
}

/// Returns the highest-priority TLS 1.3 key-exchange group offered by the active provider.
#[must_use]
pub fn preferred_tls_kx_group() -> Option<NamedGroup> {
    if let Some(installed) = CryptoProvider::get_default() {
        installed.kx_groups.first().map(|g| g.name())
    } else {
        pq_tls_provider().kx_groups.first().map(|g| g.name())
    }
}

pub(crate) struct HkdfLen(pub(crate) usize);

impl hkdf::KeyType for HkdfLen {
    fn len(&self) -> usize {
        self.0
    }
}

pub(crate) fn hkdf_expand_into(
    prk: &hkdf::Prk,
    info: &[&[u8]],
    out: &mut [u8],
) -> Result<(), ProtocolError> {
    let okm = prk
        .expand(info, HkdfLen(out.len()))
        .map_err(|_| ProtocolError::CryptoInternal("hkdf-sha384 expand"))?;
    okm.fill(out)
        .map_err(|_| ProtocolError::CryptoInternal("hkdf-sha384 fill"))
}

pub(crate) fn update_lp_sha384(hasher: &mut Sha384, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
}

pub(crate) fn update_lp_sha256(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
}

pub(crate) fn compute_fingerprint(
    x25519_pk: &[u8],
    mlkem1024_pk: &[u8],
    ed25519_pk: &[u8],
    mldsa87_pk: &[u8],
) -> String {
    let mut hasher = Sha256::new();
    update_lp_sha256(&mut hasher, DOMAIN_IDENTITY_FP);
    update_lp_sha256(&mut hasher, x25519_pk);
    update_lp_sha256(&mut hasher, mlkem1024_pk);
    update_lp_sha256(&mut hasher, ed25519_pk);
    update_lp_sha256(&mut hasher, mldsa87_pk);
    hex_lower(&hasher.finalize())
}

pub(crate) fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub(crate) fn decode_exact_array<const N: usize>(
    b64: &str,
    field: &'static str,
) -> Result<[u8; N], ProtocolError> {
    let raw = B64
        .decode(b64)
        .map_err(|_| ProtocolError::InvalidEncoding(field))?;
    raw.try_into()
        .map_err(|_| ProtocolError::InvalidEncoding(field))
}

pub(crate) fn decode_exact_vec(
    b64: &str,
    expected_len: usize,
    field: &'static str,
) -> Result<Vec<u8>, ProtocolError> {
    let raw = B64
        .decode(b64)
        .map_err(|_| ProtocolError::InvalidEncoding(field))?;
    if raw.len() != expected_len {
        return Err(ProtocolError::InvalidEncoding(field));
    }
    Ok(raw)
}

fn domain_prefixed(prefix: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(prefix.len() + payload.len());
    out.extend_from_slice(prefix);
    out.extend_from_slice(payload);
    out
}

#[allow(clippy::too_many_arguments)]
fn envelope_transcript_hash(
    uri: &str,
    sender_fp: &str,
    recipient_fp: &str,
    eph_x25519_pk: &[u8],
    recipient_x25519_pk: &[u8],
    mlkem_ct: &[u8],
    recipient_mlkem_pk: &[u8],
    aad: &[u8],
) -> [u8; 48] {
    let mut h = Sha384::new();
    update_lp_sha384(&mut h, DOMAIN_ENVELOPE_TRANSCRIPT);
    update_lp_sha384(&mut h, SUITE_ID_V1.as_bytes());
    update_lp_sha384(&mut h, uri.as_bytes());
    update_lp_sha384(&mut h, sender_fp.as_bytes());
    update_lp_sha384(&mut h, recipient_fp.as_bytes());
    update_lp_sha384(&mut h, eph_x25519_pk);
    update_lp_sha384(&mut h, recipient_x25519_pk);
    update_lp_sha384(&mut h, mlkem_ct);
    update_lp_sha384(&mut h, recipient_mlkem_pk);
    update_lp_sha384(&mut h, aad);
    h.finalize().into()
}

fn derive_envelope_aead_key(
    ss_x25519: &[u8; X25519_KEY_LEN],
    ss_mlkem: &[u8],
    uri: &str,
    transcript: &[u8; 48],
) -> Result<Zeroizing<[u8; AES_256_GCM_KEY_LEN]>, ProtocolError> {
    if ss_mlkem.len() != MLKEM_1024_SS_LEN {
        return Err(ProtocolError::CryptoInternal("mlkem shared secret length"));
    }
    let mut ikm = Zeroizing::new([0u8; X25519_KEY_LEN + MLKEM_1024_SS_LEN]);
    ikm[..X25519_KEY_LEN].copy_from_slice(ss_x25519);
    ikm[X25519_KEY_LEN..].copy_from_slice(ss_mlkem);

    let mut salt_hasher = Sha384::new();
    update_lp_sha384(&mut salt_hasher, DOMAIN_ENVELOPE_SALT);
    update_lp_sha384(&mut salt_hasher, transcript);
    let salt_bytes = salt_hasher.finalize();

    let salt = hkdf::Salt::new(hkdf::HKDF_SHA384, &salt_bytes);
    let prk = salt.extract(&*ikm);

    let uri_len = (uri.len() as u64).to_be_bytes();
    let mut aead_key = Zeroizing::new([0u8; AES_256_GCM_KEY_LEN]);
    hkdf_expand_into(
        &prk,
        &[
            DOMAIN_ENVELOPE_AEAD_KEY,
            &uri_len,
            uri.as_bytes(),
            transcript,
        ],
        aead_key.as_mut(),
    )?;
    Ok(aead_key)
}

fn envelope_gcm_aad(
    uri: &str,
    sender_fp: &str,
    recipient_fp: &str,
    eph_x25519_pk: &[u8],
    mlkem_ct: &[u8],
    nonce: &[u8],
    aad: &[u8],
) -> [u8; 48] {
    let mut h = Sha384::new();
    update_lp_sha384(&mut h, DOMAIN_ENVELOPE_AAD);
    update_lp_sha384(&mut h, ENVELOPE_SCHEMA_V1.as_bytes());
    update_lp_sha384(&mut h, SUITE_ID_V1.as_bytes());
    update_lp_sha384(&mut h, KEM_ALGORITHM_V1.as_bytes());
    update_lp_sha384(&mut h, AEAD_ALGORITHM_V1.as_bytes());
    update_lp_sha384(&mut h, SIG_ALGORITHM_V1.as_bytes());
    update_lp_sha384(&mut h, uri.as_bytes());
    update_lp_sha384(&mut h, sender_fp.as_bytes());
    update_lp_sha384(&mut h, recipient_fp.as_bytes());
    update_lp_sha384(&mut h, eph_x25519_pk);
    update_lp_sha384(&mut h, mlkem_ct);
    update_lp_sha384(&mut h, nonce);
    update_lp_sha384(&mut h, aad);
    h.finalize().into()
}

#[allow(clippy::too_many_arguments)]
fn envelope_sig_digest(
    uri: &str,
    sender_fp: &str,
    recipient_fp: &str,
    aad: &[u8],
    eph_x25519_pk: &[u8],
    mlkem_ct: &[u8],
    nonce: &[u8],
    ciphertext: &[u8],
) -> [u8; 48] {
    let mut h = Sha384::new();
    update_lp_sha384(&mut h, DOMAIN_ENVELOPE_SIG);
    update_lp_sha384(&mut h, ENVELOPE_SCHEMA_V1.as_bytes());
    update_lp_sha384(&mut h, SUITE_ID_V1.as_bytes());
    update_lp_sha384(&mut h, KEM_ALGORITHM_V1.as_bytes());
    update_lp_sha384(&mut h, AEAD_ALGORITHM_V1.as_bytes());
    update_lp_sha384(&mut h, SIG_ALGORITHM_V1.as_bytes());
    update_lp_sha384(&mut h, uri.as_bytes());
    update_lp_sha384(&mut h, sender_fp.as_bytes());
    update_lp_sha384(&mut h, recipient_fp.as_bytes());
    update_lp_sha384(&mut h, aad);
    update_lp_sha384(&mut h, eph_x25519_pk);
    update_lp_sha384(&mut h, mlkem_ct);
    update_lp_sha384(&mut h, nonce);
    update_lp_sha384(&mut h, ciphertext);
    h.finalize().into()
}

pub(crate) fn aead_tag_len() -> usize {
    aead::AES_256_GCM.tag_len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flip_b64_byte(encoded: &str) -> String {
        let mut raw = B64.decode(encoded).expect("valid base64");
        raw[0] ^= 0x01;
        B64.encode(raw)
    }

    #[test]
    fn identity_secret_roundtrip_preserves_keys_and_fingerprint() {
        let id1 = EignaIdentity::generate().expect("generate identity");
        let pub1 = id1.public_identity();
        assert_eq!(pub1.fingerprint().expect("fp"), id1.fingerprint());
        assert_eq!(id1.fingerprint().len(), 64);

        let secret = id1.export_secret().expect("export secret");
        assert_eq!(format!("{secret:?}"), "EignaIdentitySecret([REDACTED])");

        let id2 = EignaIdentity::from_secret(&secret).expect("restore identity");
        assert_eq!(id2.fingerprint(), id1.fingerprint());
        assert_eq!(id2.public_identity(), pub1);
    }

    #[test]
    fn envelope_roundtrip_and_tamper_detection() {
        let sender = EignaIdentity::generate().expect("sender");
        let recipient = EignaIdentity::generate().expect("recipient");
        let other = EignaIdentity::generate().expect("other");
        let uri: EignaUri = "eigna://vault/org-vault-01".parse().expect("uri");
        let aad = b"tenant=acme;op=sync";
        let plaintext = b"post-quantum secret payload for Eigna Bots";

        let envelope = seal_envelope(&sender, &recipient.public_identity(), &uri, aad, plaintext)
            .expect("seal");
        assert_eq!(envelope.schema, ENVELOPE_SCHEMA_V1);
        assert_eq!(envelope.suite, SUITE_ID_V1);
        assert_eq!(envelope.kem, KEM_ALGORITHM_V1);
        assert_eq!(envelope.aead, AEAD_ALGORITHM_V1);
        assert_eq!(envelope.sig, SIG_ALGORITHM_V1);
        assert_eq!(envelope.sender_fingerprint, sender.fingerprint());

        let opened = open_envelope(&recipient, &sender.public_identity(), &envelope).expect("open");
        assert_eq!(opened, plaintext);

        // Tamper Ed25519 signature alone -> MUST fail
        let mut bad_ed = envelope.clone();
        bad_ed.ed25519_sig = flip_b64_byte(&bad_ed.ed25519_sig);
        assert_eq!(
            open_envelope(&recipient, &sender.public_identity(), &bad_ed).unwrap_err(),
            ProtocolError::SignatureVerificationFailed("ed25519")
        );

        // Tamper ML-DSA-87 signature alone -> MUST fail
        let mut bad_pq = envelope.clone();
        bad_pq.mldsa_sig = flip_b64_byte(&bad_pq.mldsa_sig);
        assert_eq!(
            open_envelope(&recipient, &sender.public_identity(), &bad_pq).unwrap_err(),
            ProtocolError::SignatureVerificationFailed("ml-dsa-87")
        );

        // Tamper ciphertext -> fails signature check before decryption
        let mut bad_ct = envelope.clone();
        bad_ct.ciphertext = flip_b64_byte(&bad_ct.ciphertext);
        assert!(matches!(
            open_envelope(&recipient, &sender.public_identity(), &bad_ct).unwrap_err(),
            ProtocolError::SignatureVerificationFailed(_)
        ));

        // Tamper AAD -> fails signature check
        let mut bad_aad = envelope.clone();
        bad_aad.aad = B64.encode(b"tenant=evil;op=sync");
        assert!(matches!(
            open_envelope(&recipient, &sender.public_identity(), &bad_aad).unwrap_err(),
            ProtocolError::SignatureVerificationFailed(_)
        ));

        // Tamper URI -> fails signature check
        let mut bad_uri = envelope.clone();
        bad_uri.uri = "eigna://vault/other-vault".into();
        assert!(matches!(
            open_envelope(&recipient, &sender.public_identity(), &bad_uri).unwrap_err(),
            ProtocolError::SignatureVerificationFailed(_)
        ));

        // Wrong recipient (recipient redirection attack) -> fails signature check
        assert!(matches!(
            open_envelope(&other, &sender.public_identity(), &envelope).unwrap_err(),
            ProtocolError::SignatureVerificationFailed(_)
        ));

        // Wrong sender public identity -> IdentityMismatch
        assert_eq!(
            open_envelope(&recipient, &other.public_identity(), &envelope).unwrap_err(),
            ProtocolError::IdentityMismatch
        );

        // Downgrade attempts -> DowngradeRefused / UnsupportedSuite
        let mut downgraded = envelope.clone();
        downgraded.kem = "X25519".into();
        assert_eq!(
            open_envelope(&recipient, &sender.public_identity(), &downgraded).unwrap_err(),
            ProtocolError::DowngradeRefused("kem algorithm")
        );

        let mut bad_suite = envelope;
        bad_suite.suite = "eigna-v0".into();
        assert_eq!(
            open_envelope(&recipient, &sender.public_identity(), &bad_suite).unwrap_err(),
            ProtocolError::UnsupportedSuite("eigna-v0".into())
        );
    }

    #[test]
    fn pq_tls_provider_prefers_x25519_mlkem768() {
        install_pq_tls_provider().expect("install pq tls provider");
        install_pq_tls_provider().expect("idempotent re-install");
        assert_eq!(preferred_tls_kx_group(), Some(NamedGroup::X25519MLKEM768));
        assert_eq!(
            pq_tls_provider().kx_groups[0].name(),
            NamedGroup::X25519MLKEM768
        );
    }
}
