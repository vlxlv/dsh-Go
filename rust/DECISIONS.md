# Architecture Decision Records (ADR)

## ADR-001: Whole-app rewrite to pure Rust
Status: accepted (2026-12-01)
Context: `dsh-Go` is a multi-language repository containing Flutter/Dart (`app/`, `packages/dsh_client`, `packages/dsh_remote`), Node.js/TS (`runtime/`, `services/share-worker`, `sdk/plugin-kit`), and Python (`tooling/`). `rust-anything` supports TS/JS and Python, but not Dart.
Decision: Rewrite the entire application into a pure Rust Cargo workspace. Use `rust-anything` (`bridge` -> `record` -> `port` -> `diff` -> `gate`) for TS/JS and Python subsystems first, and manually design/rewrite the Dart client, remote transport, and UI layers in Rust.
Consequences: TS/JS units get automated characterization tests and gate verification; Dart layers are rewritten against protocol specs and unit tests.

## ADR-002: Target architecture & UI framework
Status: superseded by ADR-007 (2026-12-01)
Context: The original app targets mobile (Android/iOS/HarmonyOS) and desktop/web via Flutter + local/remote engine runtimes.
Decision: Structure the Rust port as a Cargo workspace: pure Rust core libraries (`dsh-media`, `dsh-bridge`, `dsh-client`, `dsh-remote`) + CLI/Daemon entry points + cross-platform Rust UI (Dioxus or Tauri) layered on top of the core libraries.
Consequences: Core logic and services can be built, tested, and verified headless before/independently of UI integration.

## ADR-003: Phased scope prioritization
Status: accepted (2026-12-01)
Context: `dsh-Go` includes peripheral features (Live2D/pet animations, Android accessibility phone control, PRoot Linux container, HarmonyOS ArkTS host, Tavern).
Decision: Prioritize P0/P1 core capabilities first: Wave 1 (`runtime/media/dsh-media`), Wave 2 (`runtime/bridge/dsh-go-bridge`), Wave 3 (`services/share-worker`), Wave 4 (`packages/dsh_client` & `packages/dsh_remote`), Wave 5 (`sdk/plugin-kit` & UI). Defer Live2D/pets, Android accessibility control, OHOS host, and Tavern to P2/P3.
Consequences: Delivers a working, verified Rust core and backend services early without blocking on platform-specific UI/OS hooks.

## ADR-004: Core Rust dependency stack
Status: accepted (2026-12-01)
Context: Need consistent async, HTTP, serialization, CLI, SSH, and WebRTC crates across the workspace.
Decision: Standardize on `tokio`, `axum`, `reqwest`, `serde` / `serde_json`, `clap`, `russh`, and `webrtc`.
Consequences: Aligns with `rust-anything` `app front-door` (`axum` + `clap`) scaffolding.

## ADR-005: Equivalence bar
Status: accepted (2026-12-01)
Context: Exact error message strings or non-contractual log formatting may differ naturally between Node/Dart and Rust.
Decision: Require exact equivalence on core semantics, HTTP routes/status codes, JSON schemas/fields, and error types/variants; allow minor wording differences in non-contractual error messages and logs. All `rust-anything` units must pass `diff` (N/N) and `gate`.
Consequences: Strict behavioral parity at API/unit boundaries without brittle string-matching on internal diagnostics.

## ADR-006: Checkpoint cadence
Status: accepted (2026-12-01)
Context: Whole-app migration spans multiple waves and sessions.
Decision: Pause and report after each wave (or major milestone) with `gate` / `diff` / `replay` results and wait for user go-ahead before starting the next wave.
Consequences: Clear progress visibility and controlled scope per wave.

## ADR-007: CLI-only target (supersedes ADR-002)
Status: accepted (2026-12-01)
Context: User requested to convert the project strictly into a CLI (`我只想改造为cli`).
Decision: Build a standalone Rust Cargo workspace (`rust/Cargo.toml`) with pure Rust core crates (`dsh-client`, `dsh-bridge`, `dsh-media`, etc.) and a `clap`-based CLI binary (`dsh-cli`). Drop GUI/mobile UI (Flutter/Dioxus/Tauri) and web/workshop-only modules.
Consequences: Focuses all remaining work on headless CLI commands (chat/session management, engine bridge, remote connection, media header/protocol helpers).
