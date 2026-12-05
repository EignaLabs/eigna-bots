# Cryptographic Specification (`eigna-v1`)

This document specifies all cryptographic primitives, key formats, hybrid combiners, domain-separated KDF constructions, composite signature verification rules, and crypto-agility guarantees for suite `eigna-v1`.

## 1. Audited Implementation Requirement

`eigna-v1` uses ONLY audited cryptographic libraries:

- **`aws-lc-rs` 1.19+**: `X25519`, `ML-KEM-1024`, `Ed25519`, `ML-DSA-87`, `HKDF-SHA-384`, `AES-256-GCM`, and OS CSPRNG (`SystemRandom`).
- **`rustls` 0.23+**: TLS 1.3 with `aws_lc_rs` and `prefer-post-quantum` (`X25519MLKEM768` preferred).

Custom or un-audited implementations of lattice arithmetic, elliptic curve arithmetic, AEAD ciphers, or KDFs are FORBIDDEN.

## 2. Algorithm Suite (`eigna-v1`)

| Component | Algorithm | Standard | Artifact Sizes (Bytes) |
| --- | --- | --- | --- |
| Classical KEM / DH | `X25519` | RFC 7748 | `sk = 32`, `pk = 32`, `ss = 32` |
| Post-Quantum KEM | `ML-KEM-1024` | NIST FIPS 203 (Level 5) | `dk = 3168`, `ek = 1568`, `ct = 1568`, `ss = 32` |
| KDF | `HKDF-SHA-384` | RFC 5869 | PRK = 48 |
| AEAD | `AES-256-GCM` | NIST SP 800-38D | `key = 32`, `nonce = 12`, `tag = 16` |
| Classical Signature | `Ed25519` | RFC 8032 | `seed = 32`, `pk = 32`, `sig = 64` |
| Post-Quantum Signature | `ML-DSA-87` | NIST FIPS 204 (Level 5) | `seed = 32`, `pk = 2592`, `sig = 4627` |
| Transport Key Exchange | `X25519MLKEM768` | RFC 10024 / TLS 1.3 | Preferred first group |

## 3. Length-Prefixed Encoding (`lp`)

To eliminate ambiguous concatenation in transcripts, AADs, and HKDF inputs, variable-length fields are encoded with an 8-byte big-endian unsigned byte length prefix:

```text
lp(x) = u64_be(len(x)) || x
```

## 4. Identity Keypairs and Fingerprint

Each `EignaIdentity` holds four distinct keypairs: `X25519`, `ML-KEM-1024`, `Ed25519`, and `ML-DSA-87`.

### 4.1 Deterministic Seed Persistence

`EignaIdentitySecret` stores:
- 32-byte `X25519` scalar (`x25519_sk`)
- 32-byte `Ed25519` seed (`ed25519_seed`)
- 32-byte `ML-DSA-87` seed (`mldsa87_seed`, expanded via FIPS 204 `PqdsaKeyPair::from_seed`)
- 3168-byte `ML-KEM-1024` decapsulation key (`mlkem1024_dk`) and 1568-byte encapsulation key (`mlkem1024_ek`)

Upon restoration (`EignaIdentity::from_secret`), the crate MUST check all exact byte lengths and execute a one-shot `ML-KEM-1024` encapsulate/decapsulate consistency check to ensure `mlkem1024_ek` and `mlkem1024_dk` belong to the same keypair.

### 4.2 Public Identity Fingerprint

The canonical identity fingerprint is a 64-character lowercase hexadecimal `SHA-256` digest binding all four public keys:

```text
fingerprint = hex_lower(SHA-256(
    lp("eigna-v1/identity-fingerprint")
 || lp(x25519_pk)
 || lp(mlkem1024_pk)
 || lp(ed25519_pk)
 || lp(mldsa87_pk)
))
```

## 5. Composite Hybrid Signatures (`Ed25519 + ML-DSA-87`)

To prevent any single mathematical assumption (elliptic-curve discrete logarithm OR module-lattice SIS/LWE) from becoming a single point of failure, EVERY signed artifact carries BOTH an `Ed25519` signature and an `ML-DSA-87` signature over domain-separated messages:

```text
ed25519_sig = Ed25519.Sign(   "eigna-v1/sig/ed25519\0" || digest )
mldsa_sig   = ML-DSA-87.Sign( "eigna-v1/sig/mldsa87\0" || digest )
```

**Verification Rule (Fail-Closed)**: A verifier MUST check exact lengths (`64` bytes for `Ed25519`, `4627` bytes for `ML-DSA-87`) and MUST verify BOTH signatures. If EITHER signature fails, verification fails immediately and NO KEM decapsulation or AEAD decryption may proceed.

## 6. Stateless Hybrid Envelope (`seal_envelope` / `open_envelope`)

### 6.1 Key Encapsulation and Hybrid Combiner

1. Generate ephemeral `X25519` keypair `(eph_sk, eph_pk)` and compute `ss_x25519 = X25519(eph_sk, recipient.x25519_pk)` (rejecting all-zero shared secrets per RFC 7748).
2. Encapsulate `(mlkem_ct, ss_mlkem) = ML-KEM-1024.Encapsulate(recipient.mlkem1024_pk)`.
3. Generate a fresh 12-byte random `nonce` from OS CSPRNG.
4. Compute the 48-byte envelope transcript hash binding URI, identities, ephemeral KEM values, recipient public keys, and caller AAD:

```text
transcript = SHA-384(
    lp("eigna-v1/envelope-transcript")
 || lp("eigna-v1")
 || lp(canonical_uri)
 || lp(sender_fingerprint)
 || lp(recipient_fingerprint)
 || lp(eph_x25519_pk)
 || lp(recipient_x25519_pk)
 || lp(mlkem_ct)
 || lp(recipient_mlkem1024_pk)
 || lp(caller_aad)
)
```

5. Derive the 32-byte `AES-256-GCM` key via `HKDF-SHA-384`:

```text
ikm      = ss_x25519 || ss_mlkem                                  ; 64 bytes
salt     = SHA-384(lp("eigna-v1/envelope-salt") || lp(transcript)) ; 48 bytes
prk      = HKDF-Extract(salt, ikm)
aead_key = HKDF-Expand(prk, "eigna-v1/envelope/aead-key" || lp(canonical_uri) || transcript, 32)
```

### 6.2 AEAD Encryption and Composite Signing

1. Compute the 48-byte GCM associated data digest:

```text
gcm_aad = SHA-384(
    lp("eigna-v1/envelope-aad")
 || lp("eigna-envelope-v1") || lp("eigna-v1")
 || lp("X25519+ML-KEM-1024") || lp("AES-256-GCM") || lp("Ed25519+ML-DSA-87")
 || lp(canonical_uri)
 || lp(sender_fingerprint) || lp(recipient_fingerprint)
 || lp(eph_x25519_pk) || lp(mlkem_ct) || lp(nonce) || lp(caller_aad)
)
```

2. Encrypt `ciphertext = AES-256-GCM.Seal(aead_key, nonce, gcm_aad, plaintext)` (ciphertext includes trailing 16-byte GCM tag).
3. Compute the 48-byte signature digest covering every envelope header, identity binding, KEM output, nonce, and ciphertext:

```text
sig_digest = SHA-384(
    lp("eigna-v1/envelope-sig")
 || lp("eigna-envelope-v1") || lp("eigna-v1")
 || lp("X25519+ML-KEM-1024") || lp("AES-256-GCM") || lp("Ed25519+ML-DSA-87")
 || lp(canonical_uri)
 || lp(sender_fingerprint) || lp(recipient_fingerprint)
 || lp(caller_aad) || lp(eph_x25519_pk) || lp(mlkem_ct) || lp(nonce) || lp(ciphertext)
)
```

4. Sign `sig_digest` with BOTH `Ed25519` and `ML-DSA-87`.

On `open_envelope`, the recipient validates suite/algorithm fields, canonical URI, sender fingerprint, and BOTH signatures BEFORE decapsulating `ss_x25519` and `ss_mlkem` or running `AES-256-GCM.Open`.

## 7. Interactive Session Handshake and Ratchet

### 7.1 Ephemeral Forward-Secret Handshake

1. **`ClientHello`**: Client generates 32-byte `client_nonce`, ephemeral `X25519` keypair, and ephemeral `ML-KEM-1024` keypair. Client signs `client_hello_digest` with `Ed25519 + ML-DSA-87`:

```text
client_hello_digest = SHA-384(
    lp("eigna-v1/handshake/client-hello")
 || lp("eigna-v1")
 || lp(canonical_uri)
 || lp(client_fingerprint)
 || lp(client_nonce)
 || lp(client_eph_x25519_pk)
 || lp(client_eph_mlkem_pk)
)
```

2. **`ServerHello`**: Server verifies BOTH client signatures, generates 32-byte `server_nonce` and ephemeral `X25519` keypair, computes `ss_x25519`, encapsulates `(mlkem_ct, ss_mlkem)` against `client_eph_mlkem_pk`, and computes the full 48-byte `transcript_hash`:

```text
transcript_hash = SHA-384(
    lp("eigna-v1/handshake/transcript")
 || lp("eigna-v1")
 || lp(canonical_uri)
 || lp(client_fingerprint) || lp(server_fingerprint)
 || lp(client_nonce) || lp(server_nonce)
 || lp(client_eph_x25519_pk) || lp(client_eph_mlkem_pk)
 || lp(server_eph_x25519_pk) || lp(mlkem_ct)
)
```

Server signs `transcript_hash` with BOTH `Ed25519` and `ML-DSA-87`.

3. **Directional Session Key Derivation (`HKDF-SHA-384`)**:

```text
ikm        = ss_x25519 || ss_mlkem
salt       = SHA-384(lp("eigna-v1/handshake/salt") || lp(transcript_hash))
prk        = HKDF-Extract(salt, ikm)

c2s_key    = HKDF-Expand(prk, "eigna-v1/session/c2s-key"   || transcript_hash, 32)
c2s_iv     = HKDF-Expand(prk, "eigna-v1/session/c2s-iv"    || transcript_hash, 12)
c2s_rekey  = HKDF-Expand(prk, "eigna-v1/session/c2s-rekey" || transcript_hash, 48)

s2c_key    = HKDF-Expand(prk, "eigna-v1/session/s2c-key"   || transcript_hash, 32)
s2c_iv     = HKDF-Expand(prk, "eigna-v1/session/s2c-iv"    || transcript_hash, 12)
s2c_rekey  = HKDF-Expand(prk, "eigna-v1/session/s2c-rekey" || transcript_hash, 48)

session_id = HKDF-Expand(prk, "eigna-v1/session/id"        || transcript_hash, 32)
```

All ephemeral private keys (`eph_x25519_sk`, `eph_mlkem_dk`) and intermediate shared secrets are zeroized and dropped immediately on handshake completion.

### 7.2 Per-Frame Nonce and Monotonic Counter

Following RFC 8446 Section 5.3, each directional `SessionCipher` computes its 96-bit `AES-256-GCM` nonce from its 12-byte `base_iv` and 64-bit big-endian sequence counter `seq`:

```text
nonce = base_iv XOR (0x00000000 || u64_be(seq))
```

`seq` starts at `0` and increments by `1` per authenticated frame. Wrap-around at `u64::MAX` is forbidden (`EIGNA_ERR_SEQUENCE_EXHAUSTED`).

### 7.3 Symmetric Forward-Secrecy Ratchet (`rekey`)

Advancing from `epoch` to `next_epoch = epoch + 1` replaces key, IV, and rekey secret via `HKDF-SHA-384`, zeroizes the prior secret and IV, and resets `seq = 0`:

```text
prk              = HKDF-Extract("eigna-v1/session/rekey-salt", rekey_secret)
next_key         = HKDF-Expand(prk, "eigna-v1/session/rekey-key"  || u64_be(next_epoch), 32)
next_iv          = HKDF-Expand(prk, "eigna-v1/session/rekey-iv"   || u64_be(next_epoch), 12)
next_rekey_secret= HKDF-Expand(prk, "eigna-v1/session/rekey-next" || u64_be(next_epoch), 48)
```

## 8. Crypto-Agility Roadmap

Because every wire identity, envelope, and handshake explicitly declares `suite: "eigna-v1"`, future suites can be deployed cleanly alongside v1 without breaking v1 readers:

- Future suite `eigna-v2` can introduce NIST FIPS 205 (`SLH-DSA` stateless hash-based signatures) as a lattice-independent backup signature family or adopt updated hybrid KEM parameters.
- All KDF and signature domain labels start with `"eigna-v1/"`, guaranteeing strict cross-suite key separation.
