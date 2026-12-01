//! JS bindings for `services/share-worker/src/workshop-common.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;
pub mod utf16;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `requireWorkshop`.
#[napi(js_name = "requireWorkshop")]
pub fn require_workshop(condition: String, code: String, status: Option<f64>) -> napi::Result<()> {
    run(move || {
        let condition = crate::js::from_json(&condition)?;
        port::require_workshop(condition, code, status)?;
        Ok(())
    })
}

/// `hash`.
#[napi(js_name = "hash")]
pub fn hash(value: String) -> napi::Result<bool> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::hash(value)?;
        Ok(out)
    })
}

/// `validVersion`.
#[napi(js_name = "validVersion")]
pub fn valid_version(value: String) -> napi::Result<bool> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::valid_version(value)?;
        Ok(out)
    })
}

/// `kind`.
#[napi(js_name = "kind")]
pub fn kind(value: String) -> napi::Result<bool> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::kind(value)?;
        Ok(out)
    })
}

/// `id`.
#[napi(js_name = "id")]
pub fn id(value: String) -> napi::Result<bool> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::id(value)?;
        Ok(out)
    })
}

/// `text`.
#[napi(js_name = "text")]
pub fn text(value: String, cap: f64) -> napi::Result<bool> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::text(value, cap)?;
        Ok(out)
    })
}

/// `whole`.
#[napi(js_name = "whole")]
pub fn whole(value: String, min: f64, max: f64) -> napi::Result<bool> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::whole(value, min, max)?;
        Ok(out)
    })
}

/// `finite`.
#[napi(js_name = "finite")]
pub fn finite(value: String) -> napi::Result<bool> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::finite(value)?;
        Ok(out)
    })
}

/// `validMeta`.
#[napi(js_name = "validMeta")]
pub fn valid_meta(value: String) -> napi::Result<bool> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::valid_meta(value)?;
        Ok(out)
    })
}

/// `metadata`.
#[napi(js_name = "metadata")]
pub fn metadata(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::metadata(value)?;
        crate::js::to_json(&out)
    })
}

/// `blobKey`.
#[napi(js_name = "blobKey")]
pub fn blob_key(sha: String) -> napi::Result<String> {
    run(move || {
        let out = port::blob_key(sha)?;
        Ok(out)
    })
}

/// `assetUrl`.
#[napi(js_name = "assetUrl")]
pub fn asset_url(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::asset_url(value)?;
        Ok(out)
    })
}

/// `previewKey`.
#[napi(js_name = "previewKey")]
pub fn preview_key(sha: String) -> napi::Result<String> {
    run(move || {
        let out = port::preview_key(sha)?;
        Ok(out)
    })
}

/// `previewUrl`.
#[napi(js_name = "previewUrl")]
pub fn preview_url(value: String, sha: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::preview_url(value, sha)?;
        Ok(out)
    })
}

/// `previewDimensions`.
#[napi(js_name = "previewDimensions")]
pub fn preview_dimensions(width: String, height: String) -> napi::Result<bool> {
    run(move || {
        let width = crate::js::from_json(&width)?;
        let height = crate::js::from_json(&height)?;
        let out = port::preview_dimensions(width, height)?;
        Ok(out)
    })
}

/// `validPreview`.
#[napi(js_name = "validPreview")]
pub fn valid_preview(value: String, meta: String) -> napi::Result<bool> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let meta = crate::js::from_json(&meta)?;
        let out = port::valid_preview(value, meta)?;
        Ok(out)
    })
}

/// `identity`.
#[napi(js_name = "identity")]
pub fn identity(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::identity(value)?;
        crate::js::to_json(&out)
    })
}

/// `releaseId`.
#[napi(js_name = "releaseId")]
pub fn release_id(value: String) -> napi::Result<String> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::release_id(value)?;
        crate::js::to_json(&out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| *w.borrow_mut() = Some((input, output, len)));
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

static S_REQUIRE_WORKSHOP_0: wire::Schema = wire::Schema::Dyn;

/// `requireWorkshop` over the binary wire.
#[napi(js_name = "requireWorkshopWire")]
pub fn require_workshop_wire() -> napi::Result<f64> {
    wire_io(|r, _w| {
        let condition: serde_json::Value = wire::read_value(r, &S_REQUIRE_WORKSHOP_0)?;
        let code: String = r.string16()?;
        let status: Option<f64> = r.opt_js(|r| r.f64())?;
        let () = port::require_workshop(condition, code, status)?;
        Ok(())
    })
}

static S_HASH_0: wire::Schema = wire::Schema::Dyn;

/// `hash` over the binary wire.
#[napi(js_name = "hashWire")]
pub fn hash_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_HASH_0)?;
        let out = &port::hash(value)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_VALID_VERSION_0: wire::Schema = wire::Schema::Dyn;

/// `validVersion` over the binary wire.
#[napi(js_name = "validVersionWire")]
pub fn valid_version_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_VALID_VERSION_0)?;
        let out = &port::valid_version(value)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_KIND_0: wire::Schema = wire::Schema::Dyn;

/// `kind` over the binary wire.
#[napi(js_name = "kindWire")]
pub fn kind_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_KIND_0)?;
        let out = &port::kind(value)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_ID_0: wire::Schema = wire::Schema::Dyn;

/// `id` over the binary wire.
#[napi(js_name = "idWire")]
pub fn id_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_ID_0)?;
        let out = &port::id(value)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_TEXT_0: wire::Schema = wire::Schema::Dyn;

/// `text` over the binary wire.
#[napi(js_name = "textWire")]
pub fn text_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_TEXT_0)?;
        let cap: f64 = r.f64()?;
        let out = &port::text(value, cap)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_WHOLE_0: wire::Schema = wire::Schema::Dyn;

/// `whole` over the binary wire.
#[napi(js_name = "wholeWire")]
pub fn whole_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_WHOLE_0)?;
        let min: f64 = r.f64()?;
        let max: f64 = r.f64()?;
        let out = &port::whole(value, min, max)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_FINITE_0: wire::Schema = wire::Schema::Dyn;

/// `finite` over the binary wire.
#[napi(js_name = "finiteWire")]
pub fn finite_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_FINITE_0)?;
        let out = &port::finite(value)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_VALID_META_0: wire::Schema = wire::Schema::Dyn;

/// `validMeta` over the binary wire.
#[napi(js_name = "validMetaWire")]
pub fn valid_meta_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_VALID_META_0)?;
        let out = &port::valid_meta(value)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_METADATA_0: wire::Schema = wire::Schema::Dyn;
static S_METADATA_OUT: wire::Schema = wire::Schema::Obj(&[
    ("kind", wire::Schema::Dyn),
    ("id", wire::Schema::Str16),
    ("version", wire::Schema::Str16),
    ("minApp", wire::Schema::Str16),
    (
        "title",
        wire::Schema::Obj(&[("zh", wire::Schema::Str16), ("en", wire::Schema::Str16)]),
    ),
    ("author", wire::Schema::Str16),
    ("license", wire::Schema::Str16),
    ("source", wire::Schema::Str16),
    ("description", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "tags",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Str16)),
    ),
    ("previewSource", wire::Schema::Dyn),
    ("sha256", wire::Schema::Str16),
    ("size", wire::Schema::Num),
    ("rightsConfirmed", wire::Schema::Bool),
]);

/// `metadata` over the binary wire.
#[napi(js_name = "metadataWire")]
pub fn metadata_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_METADATA_0)?;
        let out = &port::metadata(value)?;
        wire::write_value(w, out, &S_METADATA_OUT)?;
        Ok(())
    })
}

/// `blobKey` over the binary wire.
#[napi(js_name = "blobKeyWire")]
pub fn blob_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let sha: String = r.string16()?;
        let out = &port::blob_key(sha)?;
        w.string16(out);
        Ok(())
    })
}

static S_ASSET_URL_0: wire::Schema = wire::Schema::Dyn;

/// `assetUrl` over the binary wire.
#[napi(js_name = "assetUrlWire")]
pub fn asset_url_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_ASSET_URL_0)?;
        let out = &port::asset_url(value)?;
        w.string16(out);
        Ok(())
    })
}

/// `previewKey` over the binary wire.
#[napi(js_name = "previewKeyWire")]
pub fn preview_key_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let sha: String = r.string16()?;
        let out = &port::preview_key(sha)?;
        w.string16(out);
        Ok(())
    })
}

static S_PREVIEW_URL_0: wire::Schema = wire::Schema::Dyn;

/// `previewUrl` over the binary wire.
#[napi(js_name = "previewUrlWire")]
pub fn preview_url_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_PREVIEW_URL_0)?;
        let sha: String = r.string16()?;
        let out = &port::preview_url(value, sha)?;
        w.string16(out);
        Ok(())
    })
}

static S_PREVIEW_DIMENSIONS_0: wire::Schema = wire::Schema::Dyn;
static S_PREVIEW_DIMENSIONS_1: wire::Schema = wire::Schema::Dyn;

/// `previewDimensions` over the binary wire.
#[napi(js_name = "previewDimensionsWire")]
pub fn preview_dimensions_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let width: serde_json::Value = wire::read_value(r, &S_PREVIEW_DIMENSIONS_0)?;
        let height: serde_json::Value = wire::read_value(r, &S_PREVIEW_DIMENSIONS_1)?;
        let out = &port::preview_dimensions(width, height)?;
        w.bool(*out);
        Ok(())
    })
}

static S_VALID_PREVIEW_0: wire::Schema = wire::Schema::Dyn;
static S_VALID_PREVIEW_1: wire::Schema = wire::Schema::Dyn;

/// `validPreview` over the binary wire.
#[napi(js_name = "validPreviewWire")]
pub fn valid_preview_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_VALID_PREVIEW_0)?;
        let meta: serde_json::Value = wire::read_value(r, &S_VALID_PREVIEW_1)?;
        let out = &port::valid_preview(value, meta)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_IDENTITY_0: wire::Schema = wire::Schema::Dyn;
static S_IDENTITY_OUT: wire::Schema = wire::Schema::Dyn;

/// `identity` over the binary wire.
#[napi(js_name = "identityWire")]
pub fn identity_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_IDENTITY_0)?;
        let out = &port::identity(value)?;
        wire::write_value(w, out, &S_IDENTITY_OUT)?;
        Ok(())
    })
}

static S_RELEASE_ID_0: wire::Schema = wire::Schema::Dyn;
static S_RELEASE_ID_OUT: wire::Schema = wire::Schema::Dyn;

/// `releaseId` over the binary wire.
#[napi(js_name = "releaseIdWire")]
pub fn release_id_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: serde_json::Value = wire::read_value(r, &S_RELEASE_ID_0)?;
        let out = &port::release_id(value)?;
        wire::write_value(w, out, &S_RELEASE_ID_OUT)?;
        Ok(())
    })
}
