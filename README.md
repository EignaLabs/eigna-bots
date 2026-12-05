# Eigna Bots

Sovereign AI team workspace on macOS (`desktop-gpui`), iOS and Android (`mobile`), and hardware-isolated Cloud microVMs (`sandboxd`), secured end to end by the [`eigna://` post-quantum hybrid wire protocol](https://github.com/EignaLabs/eigna-protocol).

Documentation: [docs.eigna.ai](https://docs.eigna.ai)

## Architecture

- **Native Desktop (`desktop-gpui`)**: GPU-accelerated Rust + GPUI desktop client implementing local-first zero-knowledge custody (`X25519 + ML-KEM-1024`, `Ed25519 + ML-DSA-87`, `AES-256-GCM`, `PQ-TLS`), the deterministic local Privacy Firewall, Agent Client Protocol (ACP), `#plugins` over MCP, and per-Bot model and harness routing.
- **Mobile (`mobile`)**: React Native / Expo client for iOS, Android, and responsive web sharing the same zero-knowledge vault contract, approval gate, Bot management, and per-conversation model bindings.
- **Isolated Cloud Runtime (`sandboxd`)**: Rust daemon (`eigna-sandboxd`) orchestrating one dedicated Firecracker microVM and one AES-256-GCM encrypted OpenZFS Copy-on-Write volume per Cloud Bot, with scale-to-zero idle auto-pause and zero open inbound ports.
- **Post-Quantum Protocol (`eigna://`)**: Built on [`EignaLabs/eigna-protocol`](https://github.com/EignaLabs/eigna-protocol) for hybrid post-quantum handshakes, client-held vaults, and composite proof-of-possession authentication.

## Key Security Properties

- **Local-First Zero-Knowledge Vault**: Private identity keys (`Ed25519 + ML-DSA-87`, `X25519 + ML-KEM-1024`) are generated on device and never leave the client unencrypted.
- **Deterministic Local Privacy Firewall**: Classifies sensitive and restricted payloads locally in milliseconds, keeping private work inside Eigna while redacting secrets, tokens, emails, and local paths before public tasks run on optional external harnesses (Claude Code, Codex, AGY, Cursor, OpenCode, Ollama, LM Studio, OpenAI, Anthropic, Google Gemini, OpenRouter).
- **ACP + MCP Separation**: Internal Bots and external coding harnesses speak ACP under fail-closed client permission policies; MCP is reserved for scoped external `#plugins`.
- **Isolated Cloud Bots**: Paid Cloud Bots run in dedicated hardware-isolated Firecracker microVMs via `eigna-sandboxd` with turnkey Linux KVM + OpenZFS deployment manifests in [`sandboxd/deploy/`](sandboxd/deploy/README.md).

## Building and Testing

### Rust Workspace (`desktop-gpui` and `sandboxd`)

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Run the native desktop app:

```sh
cargo run -p eigna-bots-desktop
```

### Mobile (`mobile`)

Use `pnpm` only:

```sh
cd mobile
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
```

## Design System

Visual and interaction guidelines live in [`DESIGN.md`](DESIGN.md).

## Licensing and Attribution

See [`LICENSE`](LICENSE), [`NOTICE`](NOTICE), and [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md) for license terms and third-party notices.
