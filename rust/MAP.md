# DSH-Go Pure Rust CLI Migration Map

**Goal**: Standalone Rust CLI workspace (`dsh-client` + `dsh-cli`) replacing the Node/Dart client layers for headless CLI usage (see [DECISIONS.md](DECISIONS.md) ADR-007).
**Glossary**: See [GLOSSARY.md](GLOSSARY.md)

## Workspace Crates
- [x] `crates/dsh-client` — Launch-token login, `dsh-auth-*` cookie persistence, `DshRpc` wire envelope (`POST /api/<endpoint>`), `/api/remote.mux` WebSocket streaming (`$events` + `session/follow`), session/chat/history/model/provider/deletion APIs
- [x] `crates/dsh-cli` — `clap` CLI (`login`, `status`, `sessions` [`list`/`create`/`rename`/`fork`/`search`/`archive`/`unarchive`/`delete`], `history`, `watch`, `chat [--stream]`, `cancel`, `models`, `use-model`, `providers`, `rpc`)

## Next CLI Enhancements (Planned)
- [ ] Interactive REPL chat mode with `$events/result` approval/question prompts
- [ ] `dsh-remote` encrypted tunnel carrier (`russh` / `webrtc`)
- [ ] Local media header & URL/IP validation helpers (`dsh-cli media`)
