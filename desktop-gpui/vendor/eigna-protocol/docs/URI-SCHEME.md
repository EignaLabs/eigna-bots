# `eigna://` URI Scheme Specification

This document defines the syntax, formal ABNF grammar, canonicalization procedure, and security validation rules for `eigna://` resource URIs.

Because `eigna://` URIs are cryptographically bound into `HKDF-SHA-384` info strings, `AES-256-GCM` AAD, handshake transcripts, and composite signatures, every valid resource MUST have exactly one canonical ASCII string representation.

## 1. Resource Kinds

`eigna://` defines exactly seven resource kinds in v1:

| Resource Kind | Canonical Form | Purpose |
| --- | --- | --- |
| Base model | `eigna://base/<model_id>` | Eigna base model endpoints |
| Organization model | `eigna://org/<org_id>/model/<model_id>` | Company and custom model endpoints |
| Bot | `eigna://bot/<bot_id>` | Bot agent endpoints |
| Shared VM | `eigna://vm/<vm_id>` | Reusable shared VM endpoints |
| Desktop handoff | `eigna://handoff/<handoff_id>` | Desktop sign-in handoff callbacks |
| Encrypted vault | `eigna://vault/<vault_id>` | Post-quantum encrypted vault sync and backup |
| Plugin | `eigna://plugin/<slug>` | Plugin endpoints |

## 2. Formal ABNF Grammar (RFC 5234)

```abnf
eigna-uri      = scheme "://" resource-path

scheme         = %x65.69.67.6E.61               ; "eigna" (case-insensitive on parse, lowercase canonical)

resource-path  = base-path
               / org-model-path
               / bot-path
               / vm-path
               / handoff-path
               / vault-path
               / plugin-path

base-path      = "base"    "/" segment
org-model-path = "org"     "/" segment "/model/" segment
bot-path       = "bot"     "/" segment
vm-path        = "vm"      "/" segment
handoff-path   = "handoff" "/" segment
vault-path     = "vault"   "/" segment
plugin-path    = "plugin"  "/" segment

; 1 to 128 ASCII bytes; starts and ends with alnum; MUST NOT contain ".."
segment        = alnum
               / alnum 0*126seg-char alnum

alnum          = %x30-39 / %x61-7A              ; "0"-"9" / "a"-"z"
seg-char       = alnum / "-" / "_" / "."
```

On input parsing, ASCII uppercase letters `%x41-5A` (`A` through `Z`) are accepted in `scheme`, authority keywords (`base`, `org`, `model`, `bot`, `vm`, `handoff`, `vault`, `plugin`), and `segment`, and normalized to lowercase during canonicalization. On the wire inside signed envelopes and handshake transcripts, only the canonical lowercase form is valid.

## 3. Canonicalization Rules

Parsers MUST apply these steps in order:

1. Reject empty strings (`UriError::Empty`).
2. Reject any non-ASCII character, whitespace, or control character (`0x00` through `0x20`, `0x7F`, or Unicode whitespace/control) (`UriError::ContainsWhitespaceOrControl`).
3. Reject any backslash `\` (`UriError::ContainsBackslash`).
4. Reject any percent sign `%` (`UriError::PercentEncodingNotAllowed`).
5. Split once on `"://"`. Reject if absent or if the scheme is not ASCII case-insensitively equal to `"eigna"` (`UriError::InvalidScheme`).
6. Reject if `#` is present (`UriError::FragmentNotAllowed`) or `?` is present (`UriError::QueryNotAllowed`).
7. Split authority and path at the first `/`. Reject if absent (`UriError::InvalidPathStructure`).
8. Reject empty authority (`UriError::EmptySegment`), authority containing `@` (`UriError::UserinfoNotAllowed`), or authority containing `:` (`UriError::PortNotAllowed`).
9. Normalize authority to ASCII lowercase.
10. Split the path on `/`. For every segment:
    - Reject empty segments (`UriError::EmptySegment`), eliminating `//` and trailing `/`.
    - Reject `"."`, `".."`, and any segment containing `".."` (`UriError::PathTraversal`).
    - Reject segments longer than 128 bytes (`UriError::SegmentTooLong`).
    - Normalize ASCII letters to lowercase and verify first and last bytes are `[a-z0-9]` and all bytes are `[a-z0-9._-]` (`UriError::InvalidSegment`).
11. Match authority and exact segment count against the seven resource grammars; reject unknown authorities (`UriError::UnknownResourceKind`) and mismatched path shapes (`UriError::InvalidPathStructure`).

## 4. Security Rationale

- **Anti-Traversal**: Prohibiting `.`, `..`, embedded `..`, `\`, and `%` eliminates path traversal, double-decoding attacks (`%2e%2e`, `%2f`), and filesystem/proxy path confusion when Bots, VMs, or vaults map identifiers to routes or storage keys.
- **No Userinfo or Ports**: `eigna://` identifies logical Eigna resources, never host sockets or credentials. Rejecting `@` and `:` prevents authority spoofing (`eigna://evil@base/coding`).
- **No Query Strings or Fragments**: Query strings leak secrets into OS protocol-handler logs, crash reporters, and reverse-proxy logs, and create canonicalization ambiguity for cryptographic AAD binding. For desktop sign-in handoffs (`eigna://handoff/<handoff_id>`), `<handoff_id>` is an opaque single-use identifier; session credentials travel exclusively inside authenticated `eigna-v1` envelopes or sessions.
- **Single Canonical Form**: Case-folding ASCII letters to lowercase and rejecting non-canonical strings inside signed envelopes ensures every verifier hashes identical bytes for HKDF info, AEAD AAD, and signatures.
