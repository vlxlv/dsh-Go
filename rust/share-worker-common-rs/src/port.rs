//! The Rust port of `services/share-worker/src/workshop-common.ts`.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};
use std::collections::HashSet;

const UPLOAD_CAP: f64 = 50.0 * 1024.0 * 1024.0;
const PREVIEW_MAX_WIDTH: f64 = 512.0;
const PREVIEW_MAX_HEIGHT: f64 = 512.0;
const PREVIEW_MAX_PIXELS: f64 = 262_144.0;
const PREVIEW_MAX_BYTES: f64 = 2_097_152.0;
const LICENSES: [&str; 8] = [
    "CC0-1.0",
    "CC-BY-4.0",
    "CC-BY-SA-4.0",
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "LicenseRef-Author-Permission",
];

fn is_truthy(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Object(m) if m.len() == 1 => {
            if m.get("$undefined") == Some(&Value::Bool(true)) {
                return false;
            }
            if let Some(s) = m.get("$num").and_then(Value::as_str) {
                return !matches!(s, "NaN" | "-0");
            }
            true
        }
        _ => true,
    }
}

fn as_js_number(v: &Value) -> Option<f64> {
    if let Some(f) = v.as_f64() {
        return Some(f);
    }
    if let Some(m) = v.as_object().filter(|m| m.len() == 1)
        && let Some(s) = m.get("$num").and_then(Value::as_str)
    {
        return match s {
            "-0" => Some(-0.0),
            "NaN" => Some(f64::NAN),
            "Infinity" => Some(f64::INFINITY),
            "-Infinity" => Some(f64::NEG_INFINITY),
            _ => None,
        };
    }
    None
}

fn as_safe_int_f64(v: &Value) -> Option<f64> {
    if let Some(i) = v.as_i64() {
        return Some(i as f64);
    }
    if let Some(u) = v.as_u64() {
        return (u <= 9_007_199_254_740_991).then_some(u as f64);
    }
    let f = as_js_number(v)?;
    (f.is_finite() && f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_991.0).then_some(f)
}

fn is_sem_num(s: &str) -> bool {
    s == "0"
        || (!s.is_empty()
            && matches!(s.as_bytes()[0], b'1'..=b'9')
            && s.bytes().all(|b| b.is_ascii_digit()))
}

fn is_sem_pre(s: &str) -> bool {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return false;
    }
    if s.bytes().all(|b| b.is_ascii_digit()) {
        return is_sem_num(s);
    }
    true
}

fn is_valid_version_str(s: &str) -> bool {
    if s.len() > 80 {
        return false;
    }
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let mut parts = core.split('.');
    let (Some(a), Some(b), Some(c), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    if !is_sem_num(a) || !is_sem_num(b) || !is_sem_num(c) {
        return false;
    }
    if let Some(p) = pre {
        return !p.is_empty() && p.split('.').all(is_sem_pre);
    }
    true
}

fn is_valid_id_str(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.split('-').all(|seg| {
            !seg.is_empty() && seg.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9'))
        })
}

fn is_valid_text_str(s: &str, cap: f64) -> bool {
    let non_blank = s.chars().any(|c| !c.is_whitespace() && c != '\u{0085}');
    non_blank
        && (s.chars().count() as f64) <= cap
        && !s.chars().any(|c| ('\u{0000}'..='\u{001f}').contains(&c))
}

fn is_https_source_url(s: &str) -> bool {
    if s.trim() != s || s.chars().any(char::is_whitespace) {
        return false;
    }
    let Some(rest) = s.strip_prefix("https://") else {
        return false;
    };
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    !auth.is_empty() && !auth.contains('@')
}

fn js_val_to_string(val: &Value) -> String {
    match val {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(arr) => arr
            .iter()
            .map(|el| match el {
                Value::Null => String::new(),
                Value::Object(m)
                    if m.len() == 1 && m.get("$undefined") == Some(&Value::Bool(true)) =>
                {
                    String::new()
                }
                other => js_val_to_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(m) if m.len() == 1 && m.get("$undefined") == Some(&Value::Bool(true)) => {
            "undefined".into()
        }
        Value::Object(m) if m.len() == 1 && m.get("$num").and_then(Value::as_str).is_some() => {
            let s = m["$num"].as_str().unwrap_or("");
            if s == "-0" { "0".into() } else { s.into() }
        }
        Value::Object(_) => "[object Object]".into(),
    }
}

fn prop_str(v: &Value, key: &str) -> Result<String, String> {
    if v.is_null()
        || v.as_object()
            .is_some_and(|m| m.len() == 1 && m.get("$undefined") == Some(&Value::Bool(true)))
    {
        return Err(format!("Cannot read properties of null (reading '{key}')"));
    }
    let Some(val) = v.as_object().and_then(|m| m.get(key)) else {
        return Ok("undefined".into());
    };
    Ok(js_val_to_string(val))
}

/// Port of `requireWorkshop` (`services/share-worker/src/workshop-common.ts:19`).
pub fn require_workshop(
    condition: Value,
    code: String,
    _status: Option<f64>,
) -> Result<(), String> {
    if !is_truthy(&condition) {
        return Err(code);
    }
    Ok(())
}

/// Port of `hash` (`services/share-worker/src/workshop-common.ts:23`).
pub fn hash(value: Value) -> Result<bool, String> {
    Ok(value.as_str().is_some_and(|s| {
        s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }))
}

/// Port of `validVersion` (`services/share-worker/src/workshop-common.ts:24`).
pub fn valid_version(value: Value) -> Result<bool, String> {
    Ok(value.as_str().is_some_and(is_valid_version_str))
}

/// Port of `kind` (`services/share-worker/src/workshop-common.ts:25`).
pub fn kind(value: Value) -> Result<bool, String> {
    Ok(matches!(
        value.as_str(),
        Some("pet" | "companion" | "theme")
    ))
}

/// Port of `id` (`services/share-worker/src/workshop-common.ts:26`).
pub fn id(value: Value) -> Result<bool, String> {
    Ok(value.as_str().is_some_and(is_valid_id_str))
}

/// Port of `text` (`services/share-worker/src/workshop-common.ts:30`).
pub fn text(value: Value, cap: f64) -> Result<bool, String> {
    Ok(value.as_str().is_some_and(|s| is_valid_text_str(s, cap)))
}

/// Port of `whole` (`services/share-worker/src/workshop-common.ts:31`).
pub fn whole(value: Value, min: f64, max: f64) -> Result<bool, String> {
    Ok(as_safe_int_f64(&value).is_some_and(|n| n >= min && n <= max))
}

/// Port of `finite` (`services/share-worker/src/workshop-common.ts:32`).
pub fn finite(value: Value) -> Result<bool, String> {
    Ok(as_js_number(&value).is_some_and(f64::is_finite))
}

fn is_valid_meta_inner(v: &Value) -> bool {
    let Some(m) = v.as_object() else {
        return false;
    };
    let Some(k) = m.get("kind").and_then(Value::as_str) else {
        return false;
    };
    if !matches!(k, "pet" | "companion" | "theme") {
        return false;
    }
    if !m
        .get("id")
        .and_then(Value::as_str)
        .is_some_and(is_valid_id_str)
        || !m
            .get("version")
            .and_then(Value::as_str)
            .is_some_and(is_valid_version_str)
        || !m
            .get("minApp")
            .and_then(Value::as_str)
            .is_some_and(is_valid_version_str)
    {
        return false;
    }
    let Some(title) = m.get("title").and_then(Value::as_object) else {
        return false;
    };
    if !title
        .get("zh")
        .and_then(Value::as_str)
        .is_some_and(|s| is_valid_text_str(s, 120.0))
        || !title
            .get("en")
            .and_then(Value::as_str)
            .is_some_and(|s| is_valid_text_str(s, 120.0))
        || !m
            .get("author")
            .and_then(Value::as_str)
            .is_some_and(|s| is_valid_text_str(s, 256.0))
        || !m
            .get("license")
            .and_then(Value::as_str)
            .is_some_and(|l| LICENSES.contains(&l))
    {
        return false;
    }
    let Some(source) = m.get("source").and_then(Value::as_str) else {
        return false;
    };
    if !is_valid_text_str(source, 2048.0) || !is_https_source_url(source) {
        return false;
    }
    if !m
        .get("sha256")
        .and_then(Value::as_str)
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        || !m
            .get("size")
            .and_then(as_safe_int_f64)
            .is_some_and(|n| (1.0..=UPLOAD_CAP).contains(&n))
        || m.get("rightsConfirmed") != Some(&Value::Bool(true))
    {
        return false;
    }
    if let Some(desc) = m.get("description")
        && desc != &json!({"$undefined": true})
        && !desc
            .as_str()
            .is_some_and(|s| s.is_empty() || is_valid_text_str(s, 512.0))
    {
        return false;
    }
    let expected_ps = match k {
        "pet" => "pet-idle",
        "theme" => "theme-preview",
        _ => "companion-preview",
    };
    if let Some(ps) = m.get("previewSource")
        && ps != &json!({"$undefined": true})
        && ps.as_str() != Some(expected_ps)
    {
        return false;
    }
    if let Some(tags) = m.get("tags")
        && tags != &json!({"$undefined": true})
    {
        let Some(arr) = tags.as_array() else {
            return false;
        };
        if arr.len() > 8 {
            return false;
        }
        let mut seen = HashSet::new();
        for t in arr {
            let Some(ts) = t.as_str() else {
                return false;
            };
            if !is_valid_text_str(ts, 32.0) || !seen.insert(ts) {
                return false;
            }
        }
    }
    true
}

/// Port of `validMeta` (`services/share-worker/src/workshop-common.ts:43`).
pub fn valid_meta(value: Value) -> Result<bool, String> {
    Ok(is_valid_meta_inner(&value))
}

/// Port of `metadata` (`services/share-worker/src/workshop-common.ts:57`).
pub fn metadata(value: Value) -> Result<Value, String> {
    if !is_valid_meta_inner(&value) {
        return Err("bad_metadata".into());
    }
    let m = value
        .as_object()
        .ok_or_else(|| "bad_metadata".to_string())?;
    let mut out = Map::new();
    for k in ["kind", "id", "version", "minApp"] {
        out.insert(k.into(), m[k].clone());
    }
    let t = m["title"]
        .as_object()
        .ok_or_else(|| "bad_metadata".to_string())?;
    out.insert("title".into(), json!({ "zh": t["zh"], "en": t["en"] }));
    for k in [
        "author",
        "license",
        "source",
        "sha256",
        "size",
        "rightsConfirmed",
    ] {
        out.insert(k.into(), m[k].clone());
    }
    if let Some(desc) = m.get("description").and_then(Value::as_str)
        && !desc.is_empty()
    {
        out.insert("description".into(), Value::String(desc.into()));
    }
    if let Some(tags) = m.get("tags").and_then(Value::as_array)
        && !tags.is_empty()
    {
        out.insert("tags".into(), Value::Array(tags.clone()));
    }
    if let Some(ps) = m.get("previewSource")
        && ps != &json!({"$undefined": true})
    {
        out.insert("previewSource".into(), ps.clone());
    }
    Ok(Value::Object(out))
}

/// Port of `blobKey` (`services/share-worker/src/workshop-common.ts:65`).
pub fn blob_key(sha: String) -> Result<String, String> {
    Ok(format!("workshop/blobs/{sha}.zip"))
}

/// Port of `assetUrl` (`services/share-worker/src/workshop-common.ts:66`).
pub fn asset_url(value: Value) -> Result<String, String> {
    Ok(format!(
        "/market/workshop/{}/{}/{}/{}.zip",
        prop_str(&value, "kind")?,
        prop_str(&value, "id")?,
        prop_str(&value, "version")?,
        prop_str(&value, "sha256")?
    ))
}

/// Port of `previewKey` (`services/share-worker/src/workshop-common.ts:67`).
pub fn preview_key(sha: String) -> Result<String, String> {
    Ok(format!("workshop/previews/{sha}.png"))
}

/// Port of `previewUrl` (`services/share-worker/src/workshop-common.ts:68`).
pub fn preview_url(value: Value, sha: String) -> Result<String, String> {
    Ok(format!(
        "/market/workshop/{}/{}/{}/{}/preview/{sha}.png",
        prop_str(&value, "kind")?,
        prop_str(&value, "id")?,
        prop_str(&value, "version")?,
        prop_str(&value, "sha256")?
    ))
}

/// Port of `previewDimensions` (`services/share-worker/src/workshop-common.ts:71`).
pub fn preview_dimensions(width: Value, height: Value) -> Result<bool, String> {
    let Some(w) = as_safe_int_f64(&width).filter(|&w| (1.0..=PREVIEW_MAX_WIDTH).contains(&w))
    else {
        return Ok(false);
    };
    let Some(h) = as_safe_int_f64(&height).filter(|&h| (1.0..=PREVIEW_MAX_HEIGHT).contains(&h))
    else {
        return Ok(false);
    };
    Ok(w * h <= PREVIEW_MAX_PIXELS)
}

/// Port of `validPreview` (`services/share-worker/src/workshop-common.ts:74`).
pub fn valid_preview(value: Value, meta: Value) -> Result<bool, String> {
    let Some(v) = value.as_object() else {
        return Ok(false);
    };
    let Some(m) = meta.as_object() else {
        return Ok(false);
    };
    if m.get("previewSource")
        .is_none_or(|p| p == &json!({"$undefined": true}))
    {
        return Ok(false);
    }
    let Some(sha) = v
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|s| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
    else {
        return Ok(false);
    };
    if !v
        .get("size")
        .and_then(as_safe_int_f64)
        .is_some_and(|n| (1.0..=PREVIEW_MAX_BYTES).contains(&n))
    {
        return Ok(false);
    }
    let (Some(w), Some(h)) = (v.get("width"), v.get("height")) else {
        return Ok(false);
    };
    if !preview_dimensions(w.clone(), h.clone())? {
        return Ok(false);
    }
    let expected_url = preview_url(meta, sha.into())?;
    if v.get("path").and_then(Value::as_str) != Some(expected_url.as_str()) {
        return Ok(false);
    }
    Ok(v.keys()
        .all(|k| matches!(k.as_str(), "path" | "sha256" | "size" | "width" | "height")))
}

/// Port of `identity` (`services/share-worker/src/workshop-common.ts:79`).
pub fn identity(value: Value) -> Result<Value, String> {
    Ok(Value::String(format!(
        "{}/{}",
        prop_str(&value, "kind")?,
        prop_str(&value, "id")?
    )))
}

/// Port of `releaseId` (`services/share-worker/src/workshop-common.ts:80`).
pub fn release_id(value: Value) -> Result<Value, String> {
    Ok(Value::String(format!(
        "{}/{}/{}",
        prop_str(&value, "kind")?,
        prop_str(&value, "id")?,
        prop_str(&value, "version")?
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_validators_work() {
        assert!(hash(json!("a".repeat(64))).unwrap());
        assert!(!hash(json!("bad")).unwrap());
        assert!(valid_version(json!("1.2.3-beta.1")).unwrap());
        assert!(!valid_version(json!("01.2.3")).unwrap());
        assert!(id(json!("my-pet-1")).unwrap());
        assert!(!id(json!("MyPet")).unwrap());
        assert!(preview_dimensions(json!(512), json!(512)).unwrap());
        assert!(!preview_dimensions(json!(513), json!(100)).unwrap());
        assert_eq!(blob_key("abc".into()).unwrap(), "workshop/blobs/abc.zip");
    }
}
