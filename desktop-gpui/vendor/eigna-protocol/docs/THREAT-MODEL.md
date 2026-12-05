# Threat Model (`eigna://` v1)

This document analyzes the primary adversarial threats addressed by `eigna-v1` and specifies the controls enforced by the reference implementation.

## 1. Security Goals

1. **Post-Quantum Confidentiality**: Recorded ciphertexts and network traffic remain confidential against a future cryptanalytically relevant quantum computer (CRQC).
2. **Defense-in-Depth Authenticity**: Forging an identity, session handshake, or envelope requires breaking BOTH `Ed25519` AND `ML-DSA-87`.
3. **Strict Resource Binding**: Messages sealed or negotiated for one `eigna://` resource (for example a specific Bot, vault, or plugin) cannot be replayed or redirected to another resource or recipient.
4. **Zero-Knowledge Cloud Storage**: Vault objects (`eigna://vault/<vault_id>`) stored in cloud infrastructure reveal no plaintext to storage operators or relay gateways.
5. **Fail-Closed Parsing**: Malformed URIs, unknown protocol versions, unknown flags, oversized frames, and downgrade attempts terminate immediately without exposing decryption oracles.

## 2. Adversary Capabilities

We assume a Dolev-Yao network adversary with additional long-term quantum capability:
- Full passive recording of all TLS traffic and encrypted vault ciphertexts today, with future CRQC decryption capability (Harvest-Now-Decrypt-Later).
- Active MITM capability: injecting, dropping, replaying, reordering, reflecting, or truncating wire frames and HTTP headers.
- Potential future mathematical break of EITHER elliptic-curve cryptography (`X25519`/`Ed25519`) OR module-lattice cryptography (`ML-KEM`/`ML-DSA`), though not simultaneously.
- Compromised cloud storage or relay host attempting to read vault payloads or substitute envelopes.

## 3. Threat Matrix and Mitigations

### 3.1 Harvest-Now-Decrypt-Later (HNDL)

- **Threat**: An adversary records encrypted traffic or stored vault backups today and decrypts them years later using Shor's algorithm against classical ECDH/RSA.
- **Mitigation**:
  - Outer transport prefers PQ-TLS 1.3 `X25519MLKEM768` (RFC 10024).
  - Application envelopes and interactive sessions combine `X25519` with NIST FIPS 203 Level 5 `ML-KEM-1024` via `HKDF-SHA-384` into `AES-256-GCM` (providing 256-bit symmetric security against Grover's algorithm).
  - Interactive sessions use single-use ephemeral `X25519` + `ML-KEM-1024` keys, so compromising long-term identity keys later does NOT decrypt past recorded sessions (forward secrecy).

### 3.2 Lattice-Only or Classical-Only Cryptographic Breakthrough

- **Threat**: A classical algebraic breakthrough weakens module lattices (`ML-KEM`/`ML-DSA`), or a quantum breakthrough breaks Curve25519 (`X25519`/`Ed25519`).
- **Mitigation**:
  - **Hybrid KEM**: `IKM = ss_x25519 || ss_mlkem` feeds `HKDF-SHA-384` bound to both public keys and ciphertexts. Confidentiality holds as long as at least ONE KEM remains secure.
  - **Composite Hybrid Signatures**: Every envelope and handshake message requires BOTH `Ed25519` AND `ML-DSA-87` to verify (`verify_hybrid` fails closed if either fails). Forgery requires breaking BOTH mathematical families simultaneously.
  - **Crypto-Agility**: Explicit `suite` versioning (`eigna-v1`) allows clean migration to stateless hash-based signatures (such as NIST FIPS 205 `SLH-DSA`) in future suites.

### 3.3 MITM, Downgrade, and Recipient Redirection

- **Threat**: An active attacker strips post-quantum algorithms, downgrades suite identifiers, forwards a signed envelope to a different recipient, or swaps target `eigna://` URIs.
- **Mitigation**:
  - Every `EignaEnvelope` validates exact `schema`, `suite`, `kem`, `aead`, and `sig` literals before verification (`EIGNA_ERR_DOWNGRADE_REFUSED`).
  - `sig_digest` binds BOTH `sender_fingerprint` and `recipient_fingerprint` alongside `canonical_uri`, `aad`, ephemeral KEM values, `nonce`, and `ciphertext`. Forwarding an envelope to a different recipient invalidates both signatures.
  - Handshake `ServerHello` signs the full `SHA-384` `transcript_hash` covering both nonces, both identities, the target `eigna://` URI, and all ephemeral KEM keys and ciphertexts.

### 3.4 Replay, Reordering, Reflection, and Chosen-Ciphertext Oracles

- **Threat**: Replaying past encrypted frames, skipping frames, reflecting client ciphertexts back to the client, or submitting forged ciphertexts to probe KEM decapsulation.
- **Mitigation**:
  - **Sign-Then-Verify Fail-Closed**: `open_envelope`, `ServerHello::respond`, and `ClientHandshakeState::finish` verify BOTH `Ed25519` and `ML-DSA-87` signatures BEFORE executing X25519 agreement, ML-KEM-1024 decapsulation, or AES-256-GCM decryption.
  - **Monotonic Counters**: `SessionCipher` enforces `seq == expected` strictly, rejecting `seq < expected` (`EIGNA_ERR_REPLAY_DETECTED`) and `seq > expected` (`EIGNA_ERR_OUT_OF_ORDER`), and never advances `expected` on AEAD failure.
  - **Directional Key Separation**: `c2s` and `s2c` derive independent AES-256 keys, base IVs, and rekey secrets with distinct HKDF labels, preventing reflection attacks.
  - **Header Authentication**: Encrypted frames bind the entire 20-byte `EIGP` binary header as `AES-256-GCM` AAD.

### 3.5 Zero-Knowledge Cloud Vault Storage

- **Threat**: Compromise of cloud object storage or the Eigna gateway exposes tenant vault secrets or allows silent ciphertext substitution.
- **Mitigation**:
  - Vault payloads (`eigna://vault/<vault_id>`) are sealed client-side with `seal_envelope` before upload.
  - Relays and gateways can call `verify_envelope_signatures(&recipient_pub, &sender_pub, &envelope)` to authenticate provenance and reject spam or tampered uploads without ever holding decryption keys.

### 3.6 URI Path Traversal and Memory / Secret Hygiene

- **Threat**: Path traversal (`../`, `%2e%2e`, `\`) in resource identifiers escapes storage prefixes; secret keys linger in heap memory or leak via debug logs.
- **Mitigation**:
  - `EignaUri::parse` strictly forbids `.`, `..`, embedded `..`, `%`, `\`, whitespace, control characters, userinfo, ports, queries, and fragments.
  - `EignaIdentitySecret` derives `Zeroize` and `ZeroizeOnDrop` and redacts `Debug` output (`EignaIdentitySecret([REDACTED])`).
  - Shared secrets (`ss_x25519`, `ss_mlkem`), combined HKDF `ikm`, derived AEAD keys, base IVs, and rekey secrets are wrapped in `zeroize::Zeroizing` (and `aws-lc-rs::kem::SharedSecret` zeroizes on drop).
  - The crate sets `unsafe_code = "forbid"` in `Cargo.toml`.

## 4. Out-of-Scope Threats

- Compromise of the endpoint OS kernel or physical memory while plaintext is actively processed in user space.
- Side-channel resistance of low-level cryptographic primitives is delegated to the audited `aws-lc` C/assembly implementation behind `aws-lc-rs`.
- Public key distribution and trust-on-first-use / PKI pinning policies are managed by the consuming applications (the Eigna gateway and `eigna-bots`).
