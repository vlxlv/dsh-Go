//! The Rust port of `runtime/media/dsh-media/src/generated-digests.js`.

#![forbid(unsafe_code)]

use serde_json::{Value, json};
use std::collections::HashSet;

fn unknown() -> Value {
    json!({ "status": "unknown" })
}

fn is_one(v: Option<&Value>) -> bool {
    v.is_some_and(|x| x.as_i64() == Some(1) || x.as_u64() == Some(1) || x.as_f64() == Some(1.0))
}

fn as_pos_int(v: Option<&Value>) -> Option<i64> {
    let v = v?;
    let n = v
        .as_i64()
        .or_else(|| v.as_u64().and_then(|u| i64::try_from(u).ok()))
        .or_else(|| {
            v.as_f64()
                .filter(|f| f.is_finite() && f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_991.0)
                .map(|f| f as i64)
        })?;
    (n > 0).then_some(n)
}

/// Port of `queryGeneratedDigest` (`runtime/media/dsh-media/src/generated-digests.js:12`).
pub fn query_generated_digest(index: Value, arg1: Value) -> Result<Value, String> {
    let selector = match arg1 {
        Value::Null => {
            return Err("Cannot destructure property 'sessionId' as it is null.".into());
        }
        Value::Object(m) => m,
        _ => return Ok(unknown()),
    };
    let (Some(sid), Some(rid), Some(path)) = (
        selector
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty()),
        selector.get("rid").and_then(Value::as_str).filter(|r| {
            r.strip_prefix("m_").is_some_and(|x| {
                x.len() == 36
                    && x.bytes()
                        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f' | b'-'))
            })
        }),
        selector
            .get("path")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty()),
    ) else {
        return Ok(unknown());
    };
    let Some(idx) = index.as_object().filter(|i| {
        is_one(i.get("schemaVersion"))
            && i.get("sessionId").and_then(Value::as_str) == Some(sid)
            && i.get("rid").and_then(Value::as_str) == Some(rid)
    }) else {
        return Ok(unknown());
    };
    let Some(media) = idx.get("media").and_then(Value::as_object).filter(|m| {
        is_one(m.get("v"))
            && m.get("rid").and_then(Value::as_str) == Some(rid)
            && m.get("kind").and_then(Value::as_str) == Some("image")
            && m.get("status").and_then(Value::as_str) == Some("done")
    }) else {
        return Ok(unknown());
    };
    let (Some(items), Some(digests)) = (
        media.get("items").and_then(Value::as_array),
        idx.get("contentDigests").and_then(Value::as_array),
    ) else {
        return Ok(unknown());
    };
    if items.is_empty() || items.len() > 4 || digests.len() != items.len() {
        return Ok(unknown());
    }
    let mut seen = HashSet::new();
    let mut matched = None;
    for (iv, ev) in items.iter().zip(digests.iter()) {
        let (Some(item), Some(e)) = (iv.as_object(), ev.as_object()) else {
            return Ok(unknown());
        };
        let (Some(ip), Some(ib), Some(eb), Some(sha)) = (
            item.get("path")
                .and_then(Value::as_str)
                .filter(|p| seen.insert(*p)),
            as_pos_int(item.get("bytes")),
            as_pos_int(e.get("bytes")),
            e.get("sha256").and_then(Value::as_str).filter(|s| {
                s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            }),
        ) else {
            return Ok(unknown());
        };
        if eb != ib {
            return Ok(unknown());
        }
        if ip == path && matched.is_none() {
            matched = Some((eb, sha));
        }
    }
    Ok(matched.map_or_else(
        unknown,
        |(bytes, sha256)| json!({ "status": "available", "bytes": bytes, "sha256": sha256 }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn query_available_and_unknown() {
        let rid = "m_01234567-89ab-cdef-0123-456789abcdef";
        let sha = "a".repeat(64);
        let idx = json!({"schemaVersion": 1, "sessionId": "s1", "rid": rid, "media": {"v": 1, "rid": rid, "kind": "image", "status": "done", "items": [{"path": "a.png", "bytes": 100}]}, "contentDigests": [{"bytes": 100, "sha256": sha}]});
        assert_eq!(
            query_generated_digest(
                idx.clone(),
                json!({"sessionId": "s1", "rid": rid, "path": "a.png"})
            )
            .unwrap()["status"],
            "available"
        );
        assert_eq!(
            query_generated_digest(idx, json!({"sessionId": "s1", "rid": rid, "path": "b.png"}))
                .unwrap(),
            json!({"status": "unknown"})
        );
    }
}
