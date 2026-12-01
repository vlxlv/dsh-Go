//! The Rust port of `services/share-worker/src/routes.ts`.

#![forbid(unsafe_code)]

use serde_json::Value;

const ROUTE_IDS: [&str; 3] = ["cn", "global", "github"];
const GITHUB_REPO: &str = "ccch1mneyyy/dsh-go";

fn encode_uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
            );
        if unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = (b >> 4) as usize;
            let lo = (b & 0x0f) as usize;
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push(HEX[hi] as char);
            out.push(HEX[lo] as char);
        }
    }
    out
}

/// Port of `parseRoutes` (`services/share-worker/src/routes.ts:51`).
pub fn parse_routes(value: Value) -> Result<Vec<String>, String> {
    let listed = value.as_array();
    Ok(ROUTE_IDS
        .iter()
        .copied()
        .filter(|&id| {
            id == "global" || listed.is_some_and(|arr| arr.iter().any(|x| x.as_str() == Some(id)))
        })
        .map(str::to_string)
        .collect())
}

/// Port of `githubUrl` (`services/share-worker/src/routes.ts:58`).
pub fn github_url(version: String, name: String) -> Result<String, String> {
    Ok(format!(
        "https://github.com/{GITHUB_REPO}/releases/download/v{}/{}",
        encode_uri_component(&version),
        encode_uri_component(&name)
    ))
}

/// Port of `countryOf` (`services/share-worker/src/routes.ts:83`).
pub fn country_of(request: Value) -> Result<Option<String>, String> {
    if request.is_null() {
        return Err("Cannot read properties of null (reading 'cf')".into());
    }
    let Some(country) = request
        .as_object()
        .and_then(|r| r.get("cf"))
        .and_then(Value::as_object)
        .and_then(|cf| cf.get("country"))
        .and_then(Value::as_str)
    else {
        return Ok(None);
    };
    if country.len() == 2 && country.bytes().all(|b| b.is_ascii_alphabetic()) {
        Ok(Some(country.to_ascii_uppercase()))
    } else {
        Ok(None)
    }
}

/// Port of `pickRoute` (`services/share-worker/src/routes.ts:90`).
pub fn pick_route(
    routes: Value,
    country: Option<String>,
    requested: Option<String>,
) -> Result<String, String> {
    let has = |id: &str| -> Result<bool, String> {
        if id.is_empty() {
            return Ok(false);
        }
        let arr = routes
            .as_array()
            .ok_or_else(|| "routes.some is not a function".to_string())?;
        Ok(arr
            .iter()
            .any(|r| r.get("id").and_then(Value::as_str) == Some(id)))
    };
    if let Some(req) = requested.as_deref()
        && has(req)?
    {
        return Ok(req.to_string());
    }
    if country.as_deref() == Some("CN") && has("cn")? {
        return Ok("cn".into());
    }
    Ok("global".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn routes_and_picking() {
        assert_eq!(
            parse_routes(json!(["cn", "bad", "github"])).unwrap(),
            vec!["cn", "global", "github"]
        );
        assert_eq!(parse_routes(Value::Null).unwrap(), vec!["global"]);
        assert_eq!(
            github_url("1.0.0+beta".into(), "dsh go.apk".into()).unwrap(),
            "https://github.com/ccch1mneyyy/dsh-go/releases/download/v1.0.0%2Bbeta/dsh%20go.apk"
        );
        assert_eq!(
            country_of(json!({"cf": {"country": "cn"}})).unwrap(),
            Some("CN".into())
        );
        assert_eq!(country_of(json!({})).unwrap(), None);

        let routes = json!([
            {"id": "cn", "url": "https://cn.example/a"},
            {"id": "global", "url": "https://dl.example/a"},
        ]);
        assert_eq!(
            pick_route(routes.clone(), Some("CN".into()), None).unwrap(),
            "cn"
        );
        assert_eq!(
            pick_route(routes.clone(), Some("US".into()), None).unwrap(),
            "global"
        );
        assert_eq!(
            pick_route(routes, Some("CN".into()), Some("global".into())).unwrap(),
            "global"
        );
    }
}
