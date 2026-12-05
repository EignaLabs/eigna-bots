# Eigna Bots Desktop (GPUI)

Native GPU-accelerated desktop client for Eigna Bots built with Rust and GPUI.

## Run

From the repository root:

```sh
cargo run -p eigna-bots-desktop
```

Or invoke the crate manifest directly:

```sh
cargo run --manifest-path desktop-gpui/Cargo.toml
```

To reuse a shared Cargo target directory across worktrees and keep incremental builds fast:

```sh
CARGO_TARGET_DIR=/path/to/.cargo-target-gpui cargo run --manifest-path desktop-gpui/Cargo.toml
```

## Configuration

Set `EIGNA_BOTS_SERVER_URL` to point Eigna Bots Desktop at an Eigna Bots server instance. When unset, the client defaults to `http://127.0.0.1:3021`.

```sh
EIGNA_BOTS_SERVER_URL=http://127.0.0.1:3021 cargo run --manifest-path desktop-gpui/Cargo.toml
```

Endpoints used by `EignaBotsClient`:

- `GET /health` for server connectivity status
- `GET /api/coworkers` for Bots
- `GET /api/approvals` and `POST /api/approvals/:id/decide` for approval requests
- `GET /api/plugins` and `PATCH /api/plugins/:id` for company plugins
- `GET /api/models` for available Eigna models

## Test

Run the unit test suite (uses recorded mock JSON payloads and makes no live network calls):

```sh
cargo test --manifest-path desktop-gpui/Cargo.toml
```
