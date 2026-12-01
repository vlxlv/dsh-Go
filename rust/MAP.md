# DSH-Go Whole-App Rust Migration Map

**Goal**: Rewrite `dsh-Go` into a pure Rust Cargo workspace (core libraries + CLI/daemon + cross-platform UI), keeping the original as reference until cutover.
**ADRs**: See [DECISIONS.md](DECISIONS.md)
**Glossary**: See [GLOSSARY.md](GLOSSARY.md)

## Wave 1: `runtime/media/dsh-media` (TS/JS, `rust-anything` guided)
- [x] `runtime/media/dsh-media/src/header.js` (`start_here`, done — `dsh-media-header-rs`, gate passed 46/46)
- [x] `runtime/media/dsh-media/src/errors.js` (done — `dsh-media-errors-rs`, gate passed 31/31)
- [x] `runtime/media/dsh-media/src/base64.js` (done — `dsh-media-base64-rs`, gate passed 101/101)
- [ ] `runtime/media/dsh-media/src/config.js` (open)
- [x] `runtime/media/dsh-media/src/generated-digests.js` (done — `dsh-media-digests-rs`, gate passed 107/107)
- [ ] `runtime/media/dsh-media/src/budget.js` (deferred — JS callback `authorizeWorkspace` + returned object with async methods)
- [ ] `runtime/media/dsh-media/src/budget-ledger.js` (open)
- [ ] `runtime/media/dsh-media/src/core.js` (open)
- [ ] `runtime/media/dsh-media/src/storage.js` (open)
- [ ] `runtime/media/dsh-media/src/stream-staging.js` (open)
- [x] `runtime/media/dsh-media/src/http.js` (done — `dsh-media-http-rs`, `isPublicAddress` gate passed 22/22; `parseMediaUrl`/`createHttpTransport` kept in JS shadow)
- [x] `runtime/media/dsh-media/src/provider-protocol.js` (done — `dsh-media-protocol-rs`, gate passed 586/586)
- [ ] `runtime/media/dsh-media/src/provider-client.js` (open)
- [ ] `runtime/media/dsh-media/src/adapters.js` (open)
- [x] `runtime/media/dsh-media/src/video.js` (done — `dsh-media-video-rs`, gate passed 91/91)
- [ ] `runtime/media/dsh-media/src/media-engine.js` (open)
- [ ] `runtime/media/dsh-media/src/index.js` (open)

## Wave 2: `runtime/bridge/dsh-go-bridge` (TS/JS, `rust-anything` + `axum` front-door)
- [ ] `runtime/bridge/dsh-go-bridge/lib/` (open)

## Wave 3: `services/share-worker` (TS/JS, `rust-anything`)
- [x] `services/share-worker/src/ids.ts` (`start_here`, done — `share-worker-ids-rs`, gate passed 671/671)
- [x] `services/share-worker/src/routes.ts` (done — `share-worker-routes-rs`, gate passed 525/525)
- [x] `services/share-worker/src/workshop-common.ts` (done — `share-worker-common-rs`, gate passed 2293/2293)
- [ ] `services/share-worker/src/workshop-archive.ts` (`start_here`, open)
- [ ] `services/share-worker/src/workshop-preview.ts` (`start_here`, open)
- [ ] `services/share-worker/src/workshop-png.ts` (`start_here`, deferred — `Uint8Array.buffer` / `DataView` binary boundary)
- [ ] `services/share-worker/src/workshop-image.ts` (`start_here`, deferred — `Uint8Array.buffer` / `DataView` binary boundary)
- [ ] Remaining `services/share-worker` units (open)

## Wave 4: Core Client & Remote Transport (Manual Rust rewrite from Dart)
- [ ] `packages/dsh_client` -> `dsh-client` crate (open)
- [ ] `packages/dsh_remote` + `packages/dartssh2` -> `dsh-remote` crate (open)

## Wave 5: Plugin Kit & Cross-Platform UI (P1)
- [ ] `sdk/plugin-kit` (open)
- [ ] `dsh-ui` (Dioxus / Tauri) (open)

## Out of Scope / Deferred (P2/P3)
- Live2D / pet animations (`app/assets/companion/`, `dsh_tavern`)
- Android accessibility phone control & PRoot Linux container
- HarmonyOS ArkTS host (`app/ohos/`, `runtime/ohos/`)
