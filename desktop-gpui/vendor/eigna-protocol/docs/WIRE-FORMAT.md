# Wire Format Specification (`EIGP` Binary Frames and `eigna-envelope-v1`)

This document defines the exact byte layout of `eigna://` binary frames and the canonical JSON structure of `eigna-envelope-v1` envelopes.

## 1. Binary Frame Format (`EIGP`)

All multi-byte integers are unsigned big-endian (network byte order).

### 1.1 Fixed 20-Byte Frame Header

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                   Magic = "EIGP" (0x45494750)                 |  bytes 0..4
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
| Version (u8)  | FrameKind(u8) |          Flags (u16)          |  bytes 4..8
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                                                               |
+                        Sequence (u64)                         +  bytes 8..16
|                                                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                       Payload Length (u32)                    |  bytes 16..20
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                                                               |
~                     Payload (0..16 MiB)                       ~  bytes 20..(20+len)
|                                                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

### 1.2 Header Field Definitions

| Offset | Length | Field | Validation Rules |
| --- | --- | --- | --- |
| `0` | 4 | `magic` | MUST equal ASCII `EIGP` (`0x45, 0x49, 0x47, 0x50`). Reject others with `EIGNA_ERR_FRAME_BAD_MAGIC`. |
| `4` | 1 | `version` | MUST equal `1` (`0x01`). Reject others with `EIGNA_ERR_UNSUPPORTED_VERSION`. |
| `5` | 1 | `frame_type` | MUST be a defined `FrameKind` discriminator. Reject others with `EIGNA_ERR_FRAME_UNKNOWN_KIND`. |
| `6` | 2 | `flags` | Bitmask (`u16`). Only `FLAG_ENCRYPTED = 0x0001` is defined in v1. Any other set bit MUST fail with `EIGNA_ERR_FRAME_INVALID_FLAGS`. |
| `8` | 8 | `sequence` | Monotonic 64-bit counter (`u64`). For encrypted session frames, MUST match the receiver's `SessionCipher::next_sequence()`. |
| `16` | 4 | `payload_len` | Payload byte length (`u32`). MUST be `<= 16,777,216` (16 MiB). Reject larger values with `EIGNA_ERR_FRAME_OVERSIZED`. |

### 1.3 `FrameKind` Discriminators

| Value | Name | Payload Contents |
| --- | --- | --- |
| `0x01` | `ClientHello` | UTF-8 JSON-encoded `ClientHello` handshake message (`flags = 0`) |
| `0x02` | `ServerHello` | UTF-8 JSON-encoded `ServerHello` handshake message (`flags = 0`) |
| `0x03` | `Data` | Encrypted application payload (`flags = FLAG_ENCRYPTED`) |
| `0x04` | `Envelope` | UTF-8 JSON-encoded `eigna-envelope-v1` object |
| `0x05` | `Ping` | Optional keepalive bytes |
| `0x06` | `Pong` | Echoed keepalive response bytes |
| `0x07` | `Rekey` | Encrypted symmetric ratchet signal (`flags = FLAG_ENCRYPTED`) |
| `0x08` | `Close` | Optional graceful close reason |
| `0x7F` | `Error` | Protocol error payload (wire error code and diagnostic message) |

### 1.4 Authenticated Encrypted Framing (AEAD AAD)

When `FLAG_ENCRYPTED` (`0x0001`) is set:

- `payload` contains `AES-256-GCM` ciphertext followed immediately by the 16-byte authentication tag (`payload_len = plaintext.len() + 16 <= 16,777,216`).
- The AEAD Associated Authenticated Data (`AAD`) MUST be the exact 20-byte serialized binary frame header (`magic || version || frame_type || flags || sequence || payload_len`).
- Any modification to `version`, `frame_type`, `flags`, `sequence`, or `payload_len` invalidates the `AES-256-GCM` tag and MUST fail with `EIGNA_ERR_DECRYPTION_FAILED` without advancing the receiver sequence counter.

### 1.5 Exact Decoding vs. Stream Framing

- **Datagram / Message Mode (`decode_frame`)**: Expects exactly one complete frame. Trailing bytes MUST be rejected with `EIGNA_ERR_FRAME_TRAILING_BYTES`.
- **Stream Mode (`decode_frame_prefix`)**: Reads one complete frame from the start of a byte buffer and returns `(frame, bytes_consumed)`. Buffers shorter than 20 bytes or shorter than `20 + payload_len` return `EIGNA_ERR_FRAME_TRUNCATED`.

## 2. Canonical JSON Envelope (`eigna-envelope-v1`)

All binary fields inside JSON messages use standard RFC 4648 base64 (`A-Z`, `a-z`, `0-9`, `+`, `/`, with `=` padding).

```json
{
  "schema": "eigna-envelope-v1",
  "suite": "eigna-v1",
  "kem": "X25519+ML-KEM-1024",
  "aead": "AES-256-GCM",
  "sig": "Ed25519+ML-DSA-87",
  "uri": "eigna://vault/vlt-org-primary",
  "aad": "<base64 caller AAD>",
  "ephemeral_x25519_pk": "<base64 32 bytes>",
  "mlkem_ct": "<base64 1568 bytes>",
  "nonce": "<base64 12 bytes>",
  "ciphertext": "<base64 plaintext + 16-byte GCM tag>",
  "ed25519_sig": "<base64 64 bytes>",
  "mldsa_sig": "<base64 4627 bytes>",
  "sender_fingerprint": "<64 lowercase hex chars>"
}
```

### 2.1 Field Requirements

| Field | Type | Required Value / Decoded Length |
| --- | --- | --- |
| `schema` | string | Exact literal `"eigna-envelope-v1"` |
| `suite` | string | Exact literal `"eigna-v1"` |
| `kem` | string | Exact literal `"X25519+ML-KEM-1024"` |
| `aead` | string | Exact literal `"AES-256-GCM"` |
| `sig` | string | Exact literal `"Ed25519+ML-DSA-87"` |
| `uri` | string | Canonical lowercase `eigna://` URI |
| `aad` | base64 string | Arbitrary byte length (may be empty `""`) |
| `ephemeral_x25519_pk` | base64 string | Exact decoded length: `32` bytes |
| `mlkem_ct` | base64 string | Exact decoded length: `1568` bytes |
| `nonce` | base64 string | Exact decoded length: `12` bytes |
| `ciphertext` | base64 string | Minimum decoded length: `16` bytes (GCM tag) |
| `ed25519_sig` | base64 string | Exact decoded length: `64` bytes |
| `mldsa_sig` | base64 string | Exact decoded length: `4627` bytes |
| `sender_fingerprint` | hex string | 64 lowercase hex chars matching `SHA-256` sender identity fingerprint |

## 3. Handshake JSON Payloads

`ClientHello` (carried inside `FrameKind::ClientHello`):
- `suite` (`"eigna-v1"`), `uri`, `client_fingerprint`, `client_nonce` (base64, 32 B), `ephemeral_x25519_pk` (base64, 32 B), `ephemeral_mlkem_pk` (base64, 1568 B), `ed25519_sig` (base64, 64 B), `mldsa_sig` (base64, 4627 B).

`ServerHello` (carried inside `FrameKind::ServerHello`):
- `suite` (`"eigna-v1"`), `uri`, `server_fingerprint`, `server_nonce` (base64, 32 B), `ephemeral_x25519_pk` (base64, 32 B), `mlkem_ct` (base64, 1568 B), `ed25519_sig` (base64, 64 B), `mldsa_sig` (base64, 4627 B).

## 4. Recorded Test Vectors

Deterministic wire bytes for binary frames, valid and invalid URIs, and a public recorded `eigna-envelope-v1` object are maintained in `vectors/eigna-v1-vectors.json` and continuously verified by unit tests.
