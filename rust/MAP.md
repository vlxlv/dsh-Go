# DSH-Go Pure Rust CLI Migration Map

**Goal**: Standalone Rust CLI workspace (`dsh-client` + `dsh-cli`) replacing the Node/Dart client layers for headless CLI usage (see [DECISIONS.md](DECISIONS.md) ADR-007).
**Glossary**: See [GLOSSARY.md](GLOSSARY.md)

## Workspace Crates
- [x] `crates/dsh-client` — Launch-token login, `dsh-auth-*` cookie persistence, `DshRpc` wire envelope (`POST /api/<endpoint>`), session/chat/model/provider APIs
- [x] `crates/dsh-cli` — `clap` CLI (`login`, `status`, `sessions`, `chat`, `cancel`, `models`, `providers`, `rpc`)

## Next CLI Enhancements (Planned)
- [ ] `/api/remote.mux` WebSocket live streaming (`watch` / `chat --stream`)
- [ ] `dsh-remote` encrypted tunnel carrier (`russh` / `webrtc`)
- [ ] Local media header & URL/IP validation helpers (`dsh-cli media`)
