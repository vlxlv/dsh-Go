# dsh-cli (`rust` branch)

Pure Rust CLI (`dsh-cli`) and client library (`dsh-client`) for DeepSeek Harness (`dsh web`). The legacy Flutter/Dart/Node GUI & mobile app remains preserved on the `main` branch.

## Build & Verify

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p dsh-cli
```

The compiled binary is at `target/release/dsh-cli` (or install locally with `cargo install --path crates/dsh-cli`, or run directly via `cargo run -p dsh-cli -- <args>`).

## Quick Start

1. Launch `dsh web` on your host and copy either the launch URL or the full output line:

```bash
dsh-cli login "dsh web: http://127.0.0.1:3080/?token=..."
```

Credentials (`dsh-auth-*` session cookie, `base_url`, `authority`) are persisted to `~/.config/dsh-cli/auth.json` (mode `0600`, overridable via `--auth-file` or `DSH_CLI_AUTH`).

2. Verify connectivity and inspect sessions:

```bash
dsh-cli status
dsh-cli sessions list
```

3. Chat (one-shot, streaming, interactive REPL, or with uploaded files):

```bash
# Single headless one-shot turn (reuses latest active session or creates one)
dsh-cli run "Summarize this workspace" --auto-approve

# Single turn on an explicit session with live streaming and automatic tool approval
dsh-cli chat <session-id> "Summarize this workspace" --stream --auto-approve

# Upload a file receipt and attach it to a prompt
dsh-cli upload <session-id> ./notes.md
dsh-cli chat <session-id> "Review this note" --file <receipt-id>

# Interactive terminal REPL with approval/question prompts
dsh-cli repl <session-id>
```

Global flags:

- `--auth-file <PATH>` / `DSH_CLI_AUTH`: alternate auth JSON file path
- `--json`: emit raw JSON responses or NDJSON stream events

## Command Reference

| Command | Purpose |
| :--- | :--- |
| `login <url>` | Exchange a `dsh web` `?token=` launch URL for a `dsh-auth-*` cookie |
| `status` | Verify saved auth and print session count |
| `sessions list` | List sessions (`session/list`) |
| `sessions create [--cwd] [--workspace-id] [--agent-preset]` | Create a session |
| `sessions rename <id> <title>` | Rename a session |
| `sessions fork <id> [--at-seq]` | Fork a session |
| `sessions search <query>` | Search sessions |
| `sessions archive <id> [--stop-activity]` | Archive a session |
| `sessions unarchive <id>` | Unarchive a session |
| `sessions delete <id> --yes` | Permanently delete via `/dsh-go/v1/sessions/delete` |
| `history <id> [--through-seq] [--before-seq] [--limit]` | Paginated message history (`session/page`) |
| `watch <id>` | Stream live session events over `/api/remote.mux` |
| `repl <id> [--auto-approve]` | Interactive REPL with `$events/result` approvals/questions |
| `run <prompt> [--session-id] [--cwd] [--file <receipt>] [--auto-approve]` | Headless one-shot prompt (reuses active session or creates one) |
| `chat <id> <prompt> [--mode queue\|steer] [--file <receipt>] [--stream] [--auto-approve]` | Submit a prompt with optional uploaded files and live streaming |
| `cancel <id>` | Cancel an active turn |
| `models` / `use-model <id> <provider> <model> [--effort]` / `providers` | Inspect and switch models/providers |
| `workspaces create <path>` / `workspaces ls [path]` | Register workspaces and browse host directories |
| `credentials describe [refs...]` / `set <api-key> [--ref]` / `unset [--ref]` | Manage host credentials (`$DSH_HOME/.credentials.yaml`) |
| `upload <id> <path> [--name]` | Upload binary via `/api/session/uploadFileBinary` (404 fallback to `fileUploads/upload`) |
| `media parse-header <text>` / `media check-ip <address>` | Offline generation-header parser and public IPv4/IPv6 routability check |
| `rpc <endpoint> [--args JSON]` | Call any Typert Remote RPC endpoint (`POST /api/<endpoint>`) |

## Crates & Architecture

- [`crates/dsh-client`](crates/dsh-client): HTTP RPC client (`POST /api/<endpoint>`), launch-token cookie auth, `/api/remote.mux` WebSocket streaming (`$events` + `session/follow`), `$events/result` host approvals/questions, binary + base64 file uploads, offline media/network helpers, and in-process mock HTTP + WebSocket E2E tests (`tests/e2e_mock.rs`).
- [`crates/dsh-cli`](crates/dsh-cli): Thin `clap` CLI frontend over `dsh-client`.
- See [DECISIONS.md](DECISIONS.md), [GLOSSARY.md](GLOSSARY.md), and [MAP.md](MAP.md) for ADRs and migration notes.

## Encrypted Remote Relay (`dsh_remote`) Status

Direct `dsh web` LAN/loopback/tunneled URLs work out of the box with `dsh-cli login`.

The multi-hop encrypted remote relay/WebRTC transport in `packages/dsh_remote` layers:
1. `RemoteServerApi` (`/api/v1/*` QR/password login, device pairing, host directory)
2. `RelayTransport` (control WebSocket) and `WebRtcTransport` (P2P DataChannel fallback)
3. `NoiseIkSession` + `SecureChannel` (`Noise_IK_25519_ChaChaPoly_SHA256`, `DSHF` fragmentation)
4. `RemoteTunnelCarrier` (`harness.remote.call` / `harness.remote.stream.*`)

Because SSH port-forwarding or direct `dsh web` URLs already cover remote CLI access cleanly, `dsh_remote` is intentionally not bundled into `dsh-cli` yet; if needed later, protocol reference sources and test vectors are preserved on the `main` branch under `packages/dsh_remote/test/fixtures/`.

## Termux (Android 8+)

`dsh-cli` uses pure Rust + `rustls`/`ring` (no OpenSSL or Node native addons), so it runs directly inside [Termux](https://termux.com/) alongside [deepseek-harness-termux](https://github.com/Vengisk/deepseek-harness-termux):

```bash
# Option 1: install prebuilt aarch64-linux-android binary from GitHub Releases
curl -fsSL https://github.com/vlxlv/dsh-Go/releases/latest/download/dsh-cli-v0.0.1-aarch64-linux-android.tar.gz \
  | tar -xz -C "$PREFIX/bin" dsh-cli

# Option 2: build directly inside Termux
pkg install -y rust clang git
git clone -b rust https://github.com/vlxlv/dsh-Go.git
cargo install --path dsh-Go/crates/dsh-cli

# Pair with a local Termux `dsh web` host (http://127.0.0.1:3080)
dsh-cli login "dsh web: http://127.0.0.1:3080/?token=..."
dsh-cli run "hello" --auto-approve
```

## CI & Release

- **Continuous Integration** ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)): runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, cross-OS `cargo test --workspace` (Linux / Windows), and a release build smoke test on `rust` branch pushes/PRs.
- **Release Pipeline** ([`.github/workflows/release.yml`](.github/workflows/release.yml)): triggered by `v*` tags (matching `Cargo.toml` `version`) or `workflow_dispatch`; builds binaries for `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-gnu`, `aarch64-linux-android` (Termux / Android 8+, API 26+), and `x86_64-pc-windows-msvc`, generates `SHA256SUMS.txt`, and publishes the GitHub Release via `gh release create`:

```bash
git tag v0.0.1
git push origin v0.0.1
```

## License

See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
