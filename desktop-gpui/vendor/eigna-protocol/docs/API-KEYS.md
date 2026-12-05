# Post-Quantum API Keys (`eigna_pq1_...`) and Request Authentication

This document specifies the canonical post-quantum API key credential format (`eigna_pq1_...`), server-side public-only key storage, replay-safe composite Proof-of-Possession (PoP) request authentication, and E2E encrypted model payload helpers for suite `eigna-v1`.

All primitives come exclusively from audited `aws-lc-rs` implementations already used in `eigna-v1`: `X25519`, `ML-KEM-1024` (NIST FIPS 203), `Ed25519`, `ML-DSA-87` (NIST FIPS 204), `HKDF-SHA-384`, `SHA-256`, `SHA-384`, and `AES-256-GCM`. RSA is never used anywhere.

## 1. Portable Credential Format (`eigna_pq1_...`)

A client credential is a single portable ASCII string:

```text
eigna_pq1_<base64url_nopad(payload)>
```

`base64url_nopad` uses RFC 4648 URL-safe alphabet (`A-Z`, `a-z`, `0-9`, `-`, `_`) with no `=` padding and no whitespace.

### 1.1 Binary Payload Layout (Format Version `0x01`)

| Byte Offset | Size (Bytes) | Field | Description |
| - | - | - | - |
| `0` | `1` | `format_version` | Fixed `0x01` (binds suite `eigna-v1`) |
| `1..3` | `2` | `org_id_len` | Big-endian `u16` byte length of `org_id` (`0` means unscoped, maximum `128`) |
| `3..3+L` | `L` | `org_id` | Canonical lowercase ASCII organization segment (same grammar as `eigna://` URI segments) |
| `3+L..35+L` | `32` | `x25519_sk` | `X25519` private scalar |
| `35+L..67+L` | `32` | `ed25519_seed` | `Ed25519` private seed |
| `67+L..99+L` | `32` | `mldsa87_seed` | `ML-DSA-87` private seed (expanded per NIST FIPS 204) |
| `99+L..3267+L` | `3168` | `mlkem1024_dk` | `ML-KEM-1024` decapsulation key (NIST FIPS 203) |
| `3267+L..4835+L` | `1568` | `mlkem1024_ek` | `ML-KEM-1024` encapsulation key (NIST FIPS 203) |

### 1.2 Parsing and Memory Hygiene Rules

1. Parsers MUST reject any string without the exact `eigna_pq1_` prefix, any non-canonical base64url input, any unknown `format_version`, any `org_id_len > 128`, any non-canonical `org_id`, and any truncated or trailing bytes (`len != 4835 + org_id_len`).
2. Parsers MUST execute an `ML-KEM-1024` encapsulate/decapsulate consistency check confirming that `mlkem1024_ek` and `mlkem1024_dk` belong to the same keypair.
3. In memory, `PqApiKey` stores secret seeds inside zeroizing buffers, returns serialized credentials inside `Zeroizing<String>`, redacts `Debug` output (`secret: "[REDACTED]"`), and deliberately omits `Serialize` so secret keys cannot be serialized into database rows or API responses.

## 2. Server-Side Public-Only Storage (`PqApiKeyPublic`)

Gateway servers NEVER receive or persist private keys or raw `eigna_pq1_...` strings. At key creation time, the client (or one-time minting flow) exports ONLY `PqApiKeyPublic`:

| Field | Format | Description |
| - | - | - |
| `suite` | `"eigna-v1"` | Explicit cryptographic suite identifier |
| `key_id` | 16 lowercase hex chars | First 16 characters of `fingerprint` (`key_id_from_fingerprint`) |
| `fingerprint` | 64 lowercase hex chars | Canonical `SHA-256` identity fingerprint binding all four public keys |
| `org_id` | Optional canonical string | Organization scope, omitted in JSON when unscoped |
| `public_identity` | `EignaPublicIdentity` | Base64 `x25519_pk`, `mlkem1024_pk`, `ed25519_pk`, and `mldsa87_pk` |

Before trusting any stored `PqApiKeyPublic` record, the verifier calls `PqApiKeyPublic::validate()`, which verifies `suite == "eigna-v1"`, validates all four public keys, recomputes `fingerprint` and `key_id` from `public_identity`, and fails closed on any mismatch (`EIGNA_ERR_IDENTITY_MISMATCH`).

## 3. Replay-Safe Composite Proof-of-Possession (`X-Eigna-PQ-Auth`)

Every authenticated HTTP request proves live possession of BOTH private signing keys (`Ed25519` and `ML-DSA-87`) without transmitting the credential string over the wire.

### 3.1 HTTP Headers

| Constant | Header Name | Value Format |
| - | - | - |
| `HEADER_PQ_AUTH` | `X-Eigna-PQ-Auth` | Fixed scheme tag `eigna-pq1` |
| `HEADER_PQ_KEY_ID` | `X-Eigna-PQ-Key-Id` | 16 lowercase hex characters |
| `HEADER_PQ_TIMESTAMP` | `X-Eigna-PQ-Timestamp` | Unsigned decimal Unix timestamp in seconds (UTC, no leading zeros) |
| `HEADER_PQ_NONCE` | `X-Eigna-PQ-Nonce` | 16 OS CSPRNG bytes encoded as 32 lowercase hex characters |
| `HEADER_PQ_SIG` | `X-Eigna-PQ-Sig` | `base64url_nopad(ed25519_sig[64] \|\| mldsa87_sig[4627])` (4691 raw bytes) |
| `HEADER_PQ_ENVELOPE` | `X-Eigna-PQ-Envelope` | Indicates or transports an E2E `eigna-envelope-v1` encrypted payload |

### 3.2 Canonical Request Normalization

- **`method`**: ASCII alphabetic letters normalized to uppercase (for example `POST`, `GET`).
- **`path`**: Absolute path starting with `/`, redundant slashes collapsed, trailing slash trimmed (except root `/`). Whitespace, control characters, non-ASCII bytes, `?`, `#`, `%`, `\`, `.`, `..`, and embedded `..` segments are strictly forbidden.
- **`uri`**: Canonical lowercase `EignaUri` (`eigna://...`).
- **`nonce`**: Strictly 32 lowercase hexadecimal characters (16 random bytes). Uppercase hex is rejected to prevent casing-based replay-cache bypasses.
- **`body_sha384`**: 48-byte `SHA-384` hash of the exact raw HTTP request body bytes (empty slice for bodyless requests).

### 3.3 Length-Prefixed PoP Digest and Composite Signature

Using `lp(x) = u64_be(len(x)) || x`, the 48-byte PoP digest is:

```text
pop_digest = SHA-384(
    lp("eigna-v1/api-key-pop")
 || lp("eigna-v1")
 || lp(key_id)
 || lp(signer_fingerprint)
 || lp(method)
 || lp(path)
 || lp(canonical_uri)
 || lp(u64_be(timestamp_unix_secs))
 || lp(nonce_bytes_16)
 || lp(body_sha384_48)
)
```

The client signs `pop_digest` with `EignaIdentity::sign_hybrid(&pop_digest)`:

```text
ed25519_sig = Ed25519.Sign(   "eigna-v1/sig/ed25519\0" || pop_digest )
mldsa_sig   = ML-DSA-87.Sign( "eigna-v1/sig/mldsa87\0" || pop_digest )
```

### 3.4 Fail-Closed Verification and Replay Cache Contract

`verify_request_pop` executes checks in strict fail-closed order:

1. Validate `PqApiKeyPublic` (`suite`, all 4 public keys, `fingerprint`, `key_id`, `org_id`).
2. Verify `auth.suite == "eigna-v1"` and `auth.key_id == public_key.key_id`.
3. Validate canonical `RequestAuthChallenge` and exact match of `timestamp_unix_secs` and `nonce`.
4. Enforce clock-skew window `|now_unix_secs - timestamp_unix_secs| <= max_skew_secs` (default `300` seconds). Requests outside the window fail with `EIGNA_ERR_TIMESTAMP_OUT_OF_WINDOW` (`0x0015`).
5. Enforce exact byte lengths (`64` bytes for `Ed25519`, `4627` bytes for `ML-DSA-87`) and verify BOTH signatures. Any single-algorithm tamper fails immediately with `EIGNA_ERR_SIG_VERIFY_FAILED`.
6. Return `VerifiedRequestAuth { key_id, fingerprint, org_id, nonce, timestamp_unix_secs }`.

The calling gateway MUST insert `(key_id, nonce)` into a single-use replay store (for example Redis `SET NX` or in-memory TTL map) with TTL at least `2 * max_skew_secs` and reject duplicate tuples before executing the request.

## 4. E2E Encrypted Model Payloads (`seal_api_payload` / `open_api_payload`)

Model requests and responses carrying text prompts, images, 12-bit or 16-bit DICOM medical radiographs, or PCM/Opus audio buffers use `seal_api_payload` and `open_api_payload` layered directly on `eigna-envelope-v1` (`X25519 + ML-KEM-1024 + HKDF-SHA-384 + AES-256-GCM + Ed25519 + ML-DSA-87`).

Every API payload envelope binds canonical associated data:

```text
api_payload_aad = lp("eigna-v1/api-payload")
               || lp(canonical_uri)
               || lp(key_id)
               || lp(request_id)
```

Before invoking `open_envelope` (which itself verifies both composite signatures prior to KEM decapsulation or AEAD decryption), `open_api_payload` verifies exact equality of `envelope.uri == expected_uri.canonical()` and `envelope.aad == base64(api_payload_aad)`. Splicing an encrypted payload from a different model URI, API key, or request ID fails closed with `EIGNA_ERR_IDENTITY_MISMATCH`.

### 4.1 Bidirectional Usage

- **Client to Gateway (Request)**: Client calls `api_key.seal_request_payload(&gateway_pub, &uri, request_id, payload_bytes)`. Gateway authenticates PoP headers, resolves `PqApiKeyPublic`, and calls `open_api_payload(&gateway_id, &client_pub.public_identity, &uri, &client_pub.key_id, request_id, &envelope)`.
- **Gateway to Client (Response)**: Gateway calls `seal_api_payload(&gateway_id, &client_pub.public_identity, &uri, &client_pub.key_id, request_id, response_bytes)`. Client calls `api_key.open_response_payload(&gateway_pub, &uri, request_id, &response_envelope)`.

## 5. Recorded Test Vectors

Deterministic public-only test vectors locking down all constants, path normalization rules, `key_id` derivation, SHA-384 PoP digests, header encoding, and composite `Ed25519 + ML-DSA-87` verification live in [vectors/eigna-pq-api-key-v1-vectors.json](../vectors/eigna-pq-api-key-v1-vectors.json) and are verified by `tests/api_key.rs`.
