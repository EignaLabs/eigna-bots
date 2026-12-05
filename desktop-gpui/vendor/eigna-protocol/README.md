# Eigna Protocol (`eigna://`)

Normative specification and reference Rust crate (`eigna-protocol`) for Eigna's communication and post-quantum hybrid encryption protocol. Consumed by Eigna Bots (`eigna-bots`) and the Eigna gateway.

## Architecture Overview

`eigna://` provides three layers over any stream or request/response transport:

1. **Canonical Resource Addressing (`eigna://`)**: Strict URI grammar covering base models, organization models, Bots, shared VMs, desktop sign-in handoffs, encrypted vaults, and plugins.
2. **Post-Quantum Hybrid Cryptography (`eigna-v1`)**: Audited primitives from `aws-lc-rs` and `rustls` combining classical and NIST-standardized post-quantum algorithms so no single mathematical family is a single point of failure.
3. **Framing and Envelopes**: Length-bounded binary frames (`EIGP` magic, 20-byte header, 16 MiB cap) for interactive sessions, and self-contained canonical JSON envelopes (`eigna-envelope-v1`) for asynchronous transport, relays, and zero-knowledge vault storage.

## Cryptographic Suite Summary (`eigna-v1`)

| Role | Primitive | Standard / Notes |
| --- | --- | --- |
| Hybrid KEM | `X25519 + ML-KEM-1024` | RFC 7748 + NIST FIPS 203 (Level 5) |
| Key Derivation | `HKDF-SHA-384` | RFC 5869, length-prefixed domain separation |
| Authenticated Encryption | `AES-256-GCM` | NIST SP 800-38D, 96-bit nonce, 128-bit tag |
| Composite Hybrid Signatures | `Ed25519 + ML-DSA-87` | RFC 8032 + NIST FIPS 204 (Level 5); both MUST verify |
| Transport Security | TLS 1.3 (`X25519MLKEM768` preferred) | RFC 8446 + RFC 10024 via `rustls` + `aws-lc-rs` |
| Forward Secrecy | Ephemeral hybrid handshake + symmetric ratchet | Per-session `c2s`/`s2c` keys, monotonic 64-bit counters |

## `eigna://` URI Examples

| Resource | Canonical URI Example |
| --- | --- |
| Eigna base model | `eigna://base/coding-v1` |
| Company or custom model | `eigna://org/acme_01/model/finance-v2` |
| Bot endpoint | `eigna://bot/bot-ops-01` |
| Reusable shared VM | `eigna://vm/vm-shared-09` |
| Desktop sign-in handoff | `eigna://handoff/hf_01j9abc` |
| Encrypted vault sync/backup | `eigna://vault/vlt-org-primary` |
| Plugin endpoint | `eigna://plugin/github-issues` |

## Rust Crate Usage

Add `eigna-protocol` to `Cargo.toml`:

```toml
[dependencies]
eigna-protocol = { git = "https://github.com/EignaLabs/eigna-protocol.git", branch = "main" }
```

### Seal and Open a Signed Post-Quantum Hybrid Envelope

```rust
use eigna_protocol::{
    install_pq_tls_provider, open_envelope, seal_envelope, EignaIdentity, EignaUri,
};

fn example() -> Result<(), eigna_protocol::ProtocolError> {
    install_pq_tls_provider()?;

    let sender = EignaIdentity::generate()?;
    let recipient = EignaIdentity::generate()?;
    let uri: EignaUri = "eigna://vault/vlt-org-primary".parse()?;

    let envelope = seal_envelope(
        &sender,
        &recipient.public_identity(),
        &uri,
        b"tenant=acme",
        b"zero-knowledge vault item",
    )?;

    // Verifies BOTH Ed25519 and ML-DSA-87 BEFORE decapsulation or decryption.
    let plaintext = open_envelope(&recipient, &sender.public_identity(), &envelope)?;
    assert_eq!(plaintext, b"zero-knowledge vault item");
    Ok(())
}
```

### Authenticated Hybrid Session Handshake and Encrypted Binary Frames

```rust
use eigna_protocol::{
    decode_frame, decrypt_frame, encode_frame, encrypt_frame, ClientHandshakeState, EignaIdentity,
    EignaUri, FrameKind, ServerHello,
};

fn session_example() -> Result<(), eigna_protocol::ProtocolError> {
    let client = EignaIdentity::generate()?;
    let server = EignaIdentity::generate()?;
    let uri: EignaUri = "eigna://bot/bot-ops-01".parse()?;

    let (client_state, client_hello) = ClientHandshakeState::start(&client, &uri)?;
    let (server_hello, mut server_session) =
        ServerHello::respond(&server, &client_hello, &client.public_identity(), &uri)?;
    let mut client_session = client_state.finish(&server_hello, &server.public_identity())?;

    let frame = encrypt_frame(&mut client_session.tx, FrameKind::Data, 0, b"hello bot")?;
    let wire_bytes = encode_frame(&frame)?;
    let decoded = decode_frame(&wire_bytes)?;
    let plaintext = decrypt_frame(&mut server_session.rx, &decoded)?;
    assert_eq!(plaintext, b"hello bot");
    Ok(())
}
```

## Documentation

- [docs/SPEC.md](docs/SPEC.md): Normative protocol specification for `eigna://` v1.
- [docs/URI-SCHEME.md](docs/URI-SCHEME.md): Formal ABNF grammar, canonicalization, and anti-traversal rules.
- [docs/CRYPTO.md](docs/CRYPTO.md): Cryptographic suite `eigna-v1`, hybrid KEM combiner, composite signatures, and crypto-agility.
- [docs/API-KEYS.md](docs/API-KEYS.md): Post-quantum API keys (`eigna_pq1_...`), public-only server storage, replay-safe PoP headers, and E2E API payload encryption.
- [docs/WIRE-FORMAT.md](docs/WIRE-FORMAT.md): Exact binary frame layout (`EIGP`) and canonical JSON envelope (`eigna-envelope-v1`).
- [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md): Threat analysis, harvest-now-decrypt-later defenses, and key zeroization hygiene.
- [vectors/eigna-v1-vectors.json](vectors/eigna-v1-vectors.json): Recorded deterministic protocol test vectors verified by unit tests.
- [vectors/eigna-pq-api-key-v1-vectors.json](vectors/eigna-pq-api-key-v1-vectors.json): Recorded public-only PQ API key and PoP test vectors verified by unit tests.

## Quickstart Verification

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
