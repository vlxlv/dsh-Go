# DSH-Go Pure Rust CLI Migration Map

**Goal**: Standalone Rust CLI workspace (`dsh-client` + `dsh-cli`) replacing the Node/Dart client layers for headless CLI usage (see [DECISIONS.md](DECISIONS.md) ADR-007).
**Glossary**: See [GLOSSARY.md](GLOSSARY.md)

## Workspace Crates
- [x] `crates/dsh-client` — Launch-token login, `dsh-auth-*` cookie persistence, `DshRpc` wire envelope (`POST /api/<endpoint>`), `/api/remote.mux` WebSocket streaming (`$events` + `session/follow`), `$events/result` host approvals/questions, workspaces, directory listing, credentials, binary/RPC file uploads, offline `media` helpers, session/chat/history/model/provider/deletion APIs
- [x] `crates/dsh-cli` — `clap` CLI (`login`, `status`, `sessions` [`list`/`create`/`rename`/`fork`/`search`/`archive`/`unarchive`/`delete`], `history`, `watch`, `repl`, `chat [--stream] [--file] [--auto-approve]`, `cancel`, `models`, `use-model`, `providers`, `workspaces`, `credentials`, `upload`, `media`, `rpc`)

## Milestones & Remaining Enhancements
- [x] Interactive REPL chat mode (`dsh-cli repl`) with `$events/result` approval/question prompts (`--auto-approve`)
- [x] Workspace, credential, upload (`chat --file`), and local `media` (`parse-header`, `check-ip`) commands
- [x] End-to-end HTTP + WebSocket mock-server integration tests (`crates/dsh-client/tests/e2e_mock.rs`)
- [x] `packages/dsh_remote` protocol architecture audited and documented in [README.md](README.md) (encrypted `Noise_IK` + Relay/WebRTC crate deferred as optional future extension)

See [README.md](README.md) for build, quick-start, and full command reference.
