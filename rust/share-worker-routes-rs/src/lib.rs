//! JS bindings for `services/share-worker/src/routes.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `parseRoutes`.
#[napi(js_name = "parseRoutes")]
pub fn parse_routes(value: String) -> napi::Result<Vec<String>> {
    run(move || {
        let value = crate::js::from_json(&value)?;
        let out = port::parse_routes(value)?;
        Ok(out)
    })
}

/// `githubUrl`.
#[napi(js_name = "githubUrl")]
pub fn github_url(version: String, name: String) -> napi::Result<String> {
    run(move || {
        let out = port::github_url(version, name)?;
        Ok(out)
    })
}

/// `countryOf`.
#[napi(js_name = "countryOf")]
pub fn country_of(request: String) -> napi::Result<napi::bindgen_prelude::Either<String, ()>> {
    run(move || {
        let request = crate::js::from_json(&request)?;
        let out = port::country_of(request)?;
        Ok(out.map_or(
            napi::bindgen_prelude::Either::B(()),
            napi::bindgen_prelude::Either::A,
        ))
    })
}

/// `pickRoute`.
#[napi(js_name = "pickRoute")]
pub fn pick_route(
    routes: String,
    country: Option<String>,
    requested: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let routes = crate::js::from_json(&routes)?;
        let out = port::pick_route(routes, country, requested)?;
        Ok(out)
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

static S_PARSE_ROUTES_0: wire::Schema = wire::Schema::Dyn;

/// `parseRoutes` over the binary wire.
#[napi(js_name = "parseRoutesWire")]
pub fn parse_routes_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Value = wire::read_value(r, &S_PARSE_ROUTES_0)?;
        let out = &port::parse_routes(value)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

/// `githubUrl` over the binary wire.
#[napi(js_name = "githubUrlWire")]
pub fn github_url_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let version: String = r.string16()?;
        let name: String = r.string16()?;
        let out = &port::github_url(version, name)?;
        w.string16(out);
        Ok(())
    })
}

static S_COUNTRY_OF_0: wire::Schema = wire::Schema::Dyn;

/// `countryOf` over the binary wire.
#[napi(js_name = "countryOfWire")]
pub fn country_of_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let request: Value = wire::read_value(r, &S_COUNTRY_OF_0)?;
        let out = &port::country_of(request)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_PICK_ROUTE_0: wire::Schema = wire::Schema::Dyn;

/// `pickRoute` over the binary wire.
#[napi(js_name = "pickRouteWire")]
pub fn pick_route_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let routes: Value = wire::read_value(r, &S_PICK_ROUTE_0)?;
        let country: Option<String> = r.opt_js(|r| r.string16())?;
        let requested: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::pick_route(routes, country, requested)?;
        w.string16(out);
        Ok(())
    })
}
