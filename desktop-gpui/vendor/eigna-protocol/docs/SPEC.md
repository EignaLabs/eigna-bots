# Eigna Protocol Specification (`eigna://` v1)

This document defines the normative behavior of the `eigna://` communication protocol, suite `eigna-v1`.

The key words MUST, MUST NOT, REQUIRED, SHALL, SHALL NOT, SHOULD, SHOULD NOT, RECOMMENDED, MAY, and OPTIONAL in this document are to be interpreted as described in RFC 2119 and RFC 8179.

## 1. Scope and Versioning

- Wire protocol version: `PROTOCOL_VERSION = 1` (`0x01`).
- Cryptographic suite identifier: `SUITE_ID_V1 = "eigna-v1"`.
- Canonical JSON envelope schema: `ENVELOPE_SCHEMA_V1 = "eigna-envelope-v1"`.

Every wire artifact carries an explicit version or suite tag:

- Binary frames carry a 1-byte `version` field (`0x01`).
- JSON envelopes carry explicit `schema`, `suite`, `kem`, `aead`, and `sig` fields.
- Handshake messages (`ClientHello`, `ServerHello`) carry explicit `suite` fields.
- HTTP transport bindings carry `X-Eigna-Protocol: eigna-v1`.

## 2. Transport Binding

### 2.1 Post-Quantum TLS 1.3 (Mandatory Outer Transport)

All network traffic carrying `eigna://` frames or envelopes MUST run over TLS 1.3 (RFC 8446) configured with the post-quantum hybrid key exchange group `X25519MLKEM768` (RFC 10024) as the highest-priority group in `supported_groups`.

Implementations using `rustls` MUST install `eigna_protocol::install_pq_tls_provider()` before opening TLS sessions and SHOULD verify `preferred_tls_kx_group() == Some(NamedGroup::X25519MLKEM768)`.

### 2.2 HTTP Binding

When transported over HTTPS (for example gateway RPCs, vault sync, or desktop sign-in handoffs):

- Requests and responses MUST include `X-Eigna-Protocol: eigna-v1`.
- Signed encrypted envelopes MAY be carried as the HTTP body (`Content-Type: application/json`) or base64-encoded in the `X-Eigna-Envelope` header when the body carries binary streaming media.
- Servers MUST reject any request advertising an unsupported `X-Eigna-Protocol` value with HTTP `426 Upgrade Required` and error code `EIGNA_ERR_UNSUPPORTED_SUITE`.

### 2.3 Bidirectional Stream Binding

Over persistent streams (TLS sockets, WebSocket binary messages, or Unix domain sockets to local Eigna Bots or VMs):

- All messages MUST be encoded using the binary `EIGP` frame format defined in `docs/WIRE-FORMAT.md`.
- Every frame payload MUST NOT exceed 16 MiB (`16,777,216` bytes).
- A peer receiving a frame with unknown `version`, unknown `frame_type`, unsupported `flags`, or oversized `payload_len` MUST abort decoding immediately and close the transport session.

## 3. Session Lifecycle

An authenticated interactive session bound to a canonical `eigna://` target URI progresses through four states:

1. **INIT**: The client validates the target `EignaUri`, generates a 32-byte random nonce and single-use ephemeral `X25519` and `ML-KEM-1024` keypairs, and signs the `ClientHello` digest with both long-term `Ed25519` and `ML-DSA-87` keys. The client sends `FrameKind::ClientHello` (`sequence = 0`, `flags = 0`).
2. **RESPOND**: The server validates `suite == "eigna-v1"`, exact URI match, and `client_fingerprint == client_pub.fingerprint()`. The server MUST verify BOTH `Ed25519` and `ML-DSA-87` signatures BEFORE performing X25519 agreement or ML-KEM-1024 encapsulation. Upon verification, the server encapsulates against the client's ephemeral keys, computes the SHA-384 transcript hash, signs the transcript with both long-term `Ed25519` and `ML-DSA-87` keys, derives directional session ciphers (`tx = s2c`, `rx = c2s`), and sends `FrameKind::ServerHello` (`sequence = 0`, `flags = 0`).
3. **ESTABLISHED**: The client verifies `suite`, URI, `server_fingerprint`, and BOTH server signatures over the recomputed SHA-384 transcript hash BEFORE decapsulation. Upon verification, the client decapsulates the ephemeral secrets, drops ephemeral private keys immediately, and derives matching directional ciphers (`tx = c2s`, `rx = s2c`). Application payloads are exchanged as `FrameKind::Data` frames with `FLAG_ENCRYPTED` (`0x0001`) set and the 20-byte frame header bound as `AES-256-GCM` AAD.
4. **REKEY / CLOSE**:
   - Either peer MAY advance its outbound symmetric cipher ratchet by sending `FrameKind::Rekey` (encrypted under the current epoch) and then invoking `rekey()`, resetting the outbound sequence counter to `0` and incrementing `epoch`. The receiver MUST invoke `rekey()` on its corresponding inbound cipher immediately after authenticating and processing the `Rekey` frame.
   - A sender MUST rekey or establish a new session before the 64-bit sequence counter reaches `u64::MAX`.
   - Either peer terminates the session gracefully with `FrameKind::Close` or abnormally with `FrameKind::Error`.

## 4. Stateless Envelope Mode (`eigna-envelope-v1`)

For asynchronous operations (zero-knowledge vault backup/sync, offline Bot messages, desktop sign-in handoff callbacks, and plugin message relays), senders use `seal_envelope` to produce a self-contained `EignaEnvelope`.

Recipients and zero-knowledge relays MUST enforce sign-then-verify fail-closed semantics:

1. Reject any envelope whose `schema`, `suite`, `kem`, `aead`, or `sig` differs from `eigna-v1` constants.
2. Parse `envelope.uri` and verify that it equals its canonical string form.
3. Verify `envelope.sender_fingerprint` matches the authenticated sender `EignaPublicIdentity`.
4. Verify BOTH `ed25519_sig` and `mldsa_sig` over the envelope digest (which binds the recipient's fingerprint) BEFORE performing X25519 agreement, ML-KEM-1024 decapsulation, or AES-256-GCM decryption.

## 5. Replay, Reordering, and Downgrade Refusal

- **Strict Monotonic Sequences**: Each directional `SessionCipher` starts at sequence `0` and increments by exactly `1` per frame. Receivers MUST reject any frame with `seq < expected` (`EIGNA_ERR_REPLAY_DETECTED`) and any frame with `seq > expected` (`EIGNA_ERR_OUT_OF_ORDER`).
- **No Counter Desynchronization**: If AEAD decryption fails on a frame carrying `seq == expected`, the receiver MUST NOT increment `expected`.
- **Downgrade Refusal**: Implementations MUST NOT accept classical-only suites, stripped post-quantum signatures, stripped classical signatures, non-canonical URIs, or unknown flag bits. Any mismatch fails closed with `EIGNA_ERR_DOWNGRADE_REFUSED` or `EIGNA_ERR_UNSUPPORTED_SUITE`.

## 6. Normative Error Codes

| Wire Code | Symbolic Code | Meaning |
| --- | --- | --- |
| `0x0001` | `EIGNA_ERR_INVALID_URI` | Invalid or non-canonical `eigna://` URI |
| `0x0002` | `EIGNA_ERR_UNSUPPORTED_VERSION` | Binary frame version is not `1` |
| `0x0003` | `EIGNA_ERR_UNSUPPORTED_SUITE` | Unknown or disabled cryptographic suite |
| `0x0004` | `EIGNA_ERR_DOWNGRADE_REFUSED` | Algorithm or schema downgrade attempted |
| `0x0005` | `EIGNA_ERR_INVALID_ENCODING` | Malformed base64, JSON, or field length |
| `0x0006` | `EIGNA_ERR_INVALID_KEY` | Malformed or inconsistent cryptographic key |
| `0x0007` | `EIGNA_ERR_IDENTITY_MISMATCH` | Fingerprint or target URI mismatch |
| `0x0008` | `EIGNA_ERR_SIG_VERIFY_FAILED` | `Ed25519` or `ML-DSA-87` signature failed |
| `0x0009` | `EIGNA_ERR_DECRYPTION_FAILED` | KEM decapsulation or AEAD tag verification failed |
| `0x000A` | `EIGNA_ERR_REPLAY_DETECTED` | Sequence number lower than expected counter |
| `0x000B` | `EIGNA_ERR_OUT_OF_ORDER` | Sequence number higher than expected counter |
| `0x000C` | `EIGNA_ERR_SEQUENCE_EXHAUSTED` | 64-bit sequence counter reached limit |
| `0x000D` | `EIGNA_ERR_FRAME_BAD_MAGIC` | Frame header did not start with `EIGP` |
| `0x000E` | `EIGNA_ERR_FRAME_TRUNCATED` | Frame buffer shorter than declared length |
| `0x000F` | `EIGNA_ERR_FRAME_TRAILING_BYTES` | Unexpected trailing bytes after exact frame |
| `0x0010` | `EIGNA_ERR_FRAME_OVERSIZED` | Frame payload exceeded 16 MiB maximum |
| `0x0011` | `EIGNA_ERR_FRAME_UNKNOWN_KIND` | Unrecognized frame type discriminator byte |
| `0x0012` | `EIGNA_ERR_FRAME_INVALID_FLAGS` | Reserved or missing required flag bit |
| `0x0013` | `EIGNA_ERR_TLS_PROVIDER` | Active TLS provider does not prefer `X25519MLKEM768` |
| `0x0014` | `EIGNA_ERR_CRYPTO_INTERNAL` | Internal audited crypto library error |
| `0x0015` | `EIGNA_ERR_TIMESTAMP_OUT_OF_WINDOW` | PoP request timestamp outside allowed clock-skew window |

## 7. Crypto-Agility and Future Suites

Every envelope, handshake message, and public identity bundle explicitly carries `suite` (`"eigna-v1"`). Introducing a future suite (for example `eigna-v2` adding NIST FIPS 205 `SLH-DSA` stateless hash-based signatures or an updated hybrid KEM) requires:

1. Assigning a new `suite` string (`"eigna-v2"`) and new domain-separation prefixes (`"eigna-v2/..."`).
2. Keeping `eigna-v1` parsing, constants, and recorded test vectors frozen so existing readers reject unknown suites cleanly via `EIGNA_ERR_UNSUPPORTED_SUITE` without misinterpreting key bytes.
3. Negotiating suite selection at the application or HTTP `X-Eigna-Protocol` layer with strict downgrade refusal.
