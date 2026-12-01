//! The Rust port of `services/share-worker/src/ids.ts`.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

const ALPHABET: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const ID_LENGTH: usize = 10;

fn tier_json(ttl: &str) -> Option<Value> {
    match ttl {
        "7d" => Some(json!({ "ttl": "7d", "prefix": "7d/", "days": 7, "from": 0, "to": 20 })),
        "30d" => Some(json!({ "ttl": "30d", "prefix": "30d/", "days": 30, "from": 20, "to": 40 })),
        "forever" => Some(
            json!({ "ttl": "forever", "prefix": "keep/", "days": Value::Null, "from": 40, "to": 62 }),
        ),
        _ => None,
    }
}

/// Port of `parseTtl` (`services/share-worker/src/ids.ts:34`).
pub fn parse_ttl(value: Value) -> Result<Option<String>, String> {
    match value.as_str() {
        Some("") => Ok(Some("30d".into())),
        Some(s @ ("7d" | "30d" | "forever")) => Ok(Some(s.into())),
        None if value.is_null() => Ok(Some("30d".into())),
        _ => Ok(None),
    }
}

/// Port of `tierOfId` (`services/share-worker/src/ids.ts:44`).
pub fn tier_of_id(id: String) -> Result<Option<Value>, String> {
    if id.len() != ID_LENGTH || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Ok(None);
    }
    let first = id.as_bytes()[0] as char;
    let Some(at) = ALPHABET.find(first) else {
        return Ok(None);
    };
    let ttl = if at < 20 {
        "7d"
    } else if at < 40 {
        "30d"
    } else {
        "forever"
    };
    Ok(tier_json(ttl))
}

/// Port of `objectKey` (`services/share-worker/src/ids.ts:50`).
pub fn object_key(id: String) -> Result<Option<String>, String> {
    let Some(tier) = tier_of_id(id.clone())? else {
        return Ok(None);
    };
    let prefix = tier.get("prefix").and_then(Value::as_str).unwrap_or("");
    Ok(Some(format!("{prefix}{id}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ttl_and_id_tiers() {
        assert_eq!(parse_ttl(Value::Null).unwrap(), Some("30d".into()));
        assert_eq!(parse_ttl(json!("")).unwrap(), Some("30d".into()));
        assert_eq!(parse_ttl(json!("7d")).unwrap(), Some("7d".into()));
        assert_eq!(parse_ttl(json!("bad")).unwrap(), None);

        assert_eq!(
            object_key("0123456789".into()).unwrap(),
            Some("7d/0123456789".into())
        );
        assert_eq!(
            object_key("K123456789".into()).unwrap(),
            Some("30d/K123456789".into())
        );
        assert_eq!(
            object_key("e123456789".into()).unwrap(),
            Some("keep/e123456789".into())
        );
        assert_eq!(object_key("short".into()).unwrap(), None);
    }
}
