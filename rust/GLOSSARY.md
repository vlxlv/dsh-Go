# DSH-Go Rust Port Glossary

| Original Term (TS/Dart) | Meaning | Rust Name (Module / Type / Fn) |
| :--- | :--- | :--- |
| `dsh-media` | Media processing, header parsing, budget ledger, and provider protocol | `dsh_media` crate |
| `dsh-go-bridge` | Local HTTP bridge (`/dsh-go/v1/*`) between App and DSH engine | `dsh_bridge` crate |
| `share-worker` | E2EE conversation replay & workshop share backend | `dsh_share_worker` crate |
| `dsh_client` | Client HTTP/SSE, mux, session & deletion API | `dsh_client` crate |
| `dsh_remote` | Remote transport (WebRTC / LAN / TURN / relay) | `dsh_remote` crate |
| `plugin-kit` | Native plugin SDK and validation/preview CLI | `dsh_plugin_kit` crate |
