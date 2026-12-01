//! JS bindings for `runtime/media/dsh-media/src/provider-protocol.js`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;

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

/// `buildProviderCreate`.
#[napi(js_name = "buildProviderCreate")]
pub fn build_provider_create(name: String, options: String) -> napi::Result<String> {
    run(move || {
        let name = crate::js::from_json(&name)?;
        let options = crate::js::from_json(&options)?;
        let out = port::build_provider_create(name, options)?;
        crate::js::to_json(&out)
    })
}

/// `buildProviderQuery`.
#[napi(js_name = "buildProviderQuery")]
pub fn build_provider_query(name: String, id: String) -> napi::Result<String> {
    run(move || {
        let name = crate::js::from_json(&name)?;
        let id = crate::js::from_json(&id)?;
        let out = port::build_provider_query(name, id)?;
        crate::js::to_json(&out)
    })
}

/// `normalizeProviderImage`.
#[napi(js_name = "normalizeProviderImage")]
pub fn normalize_provider_image(name: String, value: String) -> napi::Result<String> {
    run(move || {
        let name = crate::js::from_json(&name)?;
        let value = crate::js::from_json(&value)?;
        let out = port::normalize_provider_image(name, value)?;
        crate::js::to_json(&out)
    })
}

/// `normalizeProviderCreated`.
#[napi(js_name = "normalizeProviderCreated")]
pub fn normalize_provider_created(name: String, value: String) -> napi::Result<String> {
    run(move || {
        let name = crate::js::from_json(&name)?;
        let value = crate::js::from_json(&value)?;
        let out = port::normalize_provider_created(name, value)?;
        crate::js::to_json(&out)
    })
}

/// `normalizeProviderTask`.
#[napi(js_name = "normalizeProviderTask")]
pub fn normalize_provider_task(name: String, id: String, value: String) -> napi::Result<String> {
    run(move || {
        let name = crate::js::from_json(&name)?;
        let id = crate::js::from_json(&id)?;
        let value = crate::js::from_json(&value)?;
        let out = port::normalize_provider_task(name, id, value)?;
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

static S_BUILD_PROVIDER_CREATE_0: wire::Schema = wire::Schema::Dyn;
static S_BUILD_PROVIDER_CREATE_1: wire::Schema = wire::Schema::Dyn;
static S_BUILD_PROVIDER_CREATE_OUT: wire::Schema = wire::Schema::Dyn;

/// `buildProviderCreate` over the binary wire.
#[napi(js_name = "buildProviderCreateWire")]
pub fn build_provider_create_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: serde_json::Value = wire::read_value(r, &S_BUILD_PROVIDER_CREATE_0)?;
        let options: serde_json::Value = wire::read_value(r, &S_BUILD_PROVIDER_CREATE_1)?;
        let out = &port::build_provider_create(name, options)?;
        wire::write_value(w, out, &S_BUILD_PROVIDER_CREATE_OUT)?;
        Ok(())
    })
}

static S_BUILD_PROVIDER_QUERY_0: wire::Schema = wire::Schema::Dyn;
static S_BUILD_PROVIDER_QUERY_1: wire::Schema = wire::Schema::Dyn;
static S_BUILD_PROVIDER_QUERY_OUT: wire::Schema = wire::Schema::Dyn;

/// `buildProviderQuery` over the binary wire.
#[napi(js_name = "buildProviderQueryWire")]
pub fn build_provider_query_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: serde_json::Value = wire::read_value(r, &S_BUILD_PROVIDER_QUERY_0)?;
        let id: serde_json::Value = wire::read_value(r, &S_BUILD_PROVIDER_QUERY_1)?;
        let out = &port::build_provider_query(name, id)?;
        wire::write_value(w, out, &S_BUILD_PROVIDER_QUERY_OUT)?;
        Ok(())
    })
}

static S_NORMALIZE_PROVIDER_IMAGE_0: wire::Schema = wire::Schema::Dyn;
static S_NORMALIZE_PROVIDER_IMAGE_1: wire::Schema = wire::Schema::Dyn;
static S_NORMALIZE_PROVIDER_IMAGE_OUT: wire::Schema = wire::Schema::Dyn;

/// `normalizeProviderImage` over the binary wire.
#[napi(js_name = "normalizeProviderImageWire")]
pub fn normalize_provider_image_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: serde_json::Value = wire::read_value(r, &S_NORMALIZE_PROVIDER_IMAGE_0)?;
        let value: serde_json::Value = wire::read_value(r, &S_NORMALIZE_PROVIDER_IMAGE_1)?;
        let out = &port::normalize_provider_image(name, value)?;
        wire::write_value(w, out, &S_NORMALIZE_PROVIDER_IMAGE_OUT)?;
        Ok(())
    })
}

static S_NORMALIZE_PROVIDER_CREATED_0: wire::Schema = wire::Schema::Dyn;
static S_NORMALIZE_PROVIDER_CREATED_1: wire::Schema = wire::Schema::Dyn;
static S_NORMALIZE_PROVIDER_CREATED_OUT: wire::Schema = wire::Schema::Dyn;

/// `normalizeProviderCreated` over the binary wire.
#[napi(js_name = "normalizeProviderCreatedWire")]
pub fn normalize_provider_created_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: serde_json::Value = wire::read_value(r, &S_NORMALIZE_PROVIDER_CREATED_0)?;
        let value: serde_json::Value = wire::read_value(r, &S_NORMALIZE_PROVIDER_CREATED_1)?;
        let out = &port::normalize_provider_created(name, value)?;
        wire::write_value(w, out, &S_NORMALIZE_PROVIDER_CREATED_OUT)?;
        Ok(())
    })
}

static S_NORMALIZE_PROVIDER_TASK_0: wire::Schema = wire::Schema::Dyn;
static S_NORMALIZE_PROVIDER_TASK_1: wire::Schema = wire::Schema::Dyn;
static S_NORMALIZE_PROVIDER_TASK_2: wire::Schema = wire::Schema::Dyn;
static S_NORMALIZE_PROVIDER_TASK_OUT: wire::Schema = wire::Schema::Dyn;

/// `normalizeProviderTask` over the binary wire.
#[napi(js_name = "normalizeProviderTaskWire")]
pub fn normalize_provider_task_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let name: serde_json::Value = wire::read_value(r, &S_NORMALIZE_PROVIDER_TASK_0)?;
        let id: serde_json::Value = wire::read_value(r, &S_NORMALIZE_PROVIDER_TASK_1)?;
        let value: serde_json::Value = wire::read_value(r, &S_NORMALIZE_PROVIDER_TASK_2)?;
        let out = &port::normalize_provider_task(name, id, value)?;
        wire::write_value(w, out, &S_NORMALIZE_PROVIDER_TASK_OUT)?;
        Ok(())
    })
}
