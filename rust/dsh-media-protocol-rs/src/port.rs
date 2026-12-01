//! The Rust port of `runtime/media/dsh-media/src/provider-protocol.js`.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

struct ProviderSpec {
    model: &'static str,
    path: &'static str,
    is_video: bool,
}

fn provider_spec(name: &str) -> Result<ProviderSpec, String> {
    match name {
        "ark-image" => Ok(ProviderSpec {
            model: "doubao-seedream-5-0-lite-260128",
            path: "/api/v3/images/generations",
            is_video: false,
        }),
        "ali-qwen-image" => Ok(ProviderSpec {
            model: "qwen-image-3.0",
            path: "/compatible-mode/v1/images/generations",
            is_video: false,
        }),
        "ali-wan-image" => Ok(ProviderSpec {
            model: "wan2.7-image",
            path: "/api/v1/services/aigc/multimodal-generation/generation",
            is_video: false,
        }),
        "ark-video" => Ok(ProviderSpec {
            model: "doubao-seedance-2-5-260628",
            path: "/api/v3/contents/generations/tasks",
            is_video: true,
        }),
        "ali-video" => Ok(ProviderSpec {
            model: "wan2.7-t2v-2026-06-12",
            path: "/api/v1/services/aigc/video-generation/video-synthesis",
            is_video: true,
        }),
        _ => Err("生成参数无效，请检查模型和参数。".into()),
    }
}

fn err_req() -> String {
    "生成参数无效，请检查模型和参数。".into()
}

fn err_resp() -> String {
    "生成服务返回了无法识别的结果。".into()
}

fn is_truthy_err(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn no_error(v: &Value) -> Result<&Map<String, Value>, String> {
    let m = v.as_object().ok_or_else(err_resp)?;
    if m.get("error").is_some_and(is_truthy_err) || m.get("code").is_some_and(is_truthy_err) {
        return Err(err_resp());
    }
    Ok(m)
}

fn valid_task_id(v: Option<&Value>) -> Result<&str, String> {
    let s = v.and_then(Value::as_str).ok_or_else(err_resp)?;
    if s.is_empty()
        || s.len() > 200
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(err_resp());
    }
    Ok(s)
}

fn is_denied_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    let u = u32::from(ip);
    o[0] == 0
        || o[0] == 10
        || (o[0] == 100 && (o[1] & 0xc0) == 64)
        || o[0] == 127
        || (o[0] == 169 && o[1] == 254)
        || (o[0] == 172 && (o[1] & 0xf0) == 16)
        || (o[0] == 192 && o[1] == 0 && (o[2] == 0 || o[2] == 2))
        || (o[0] == 192 && o[1] == 88 && o[2] == 99)
        || (o[0] == 192 && o[1] == 168)
        || (o[0] == 198 && (o[1] & 0xfe) == 18)
        || (o[0] == 198 && o[1] == 51 && o[2] == 100)
        || (o[0] == 203 && o[1] == 0 && o[2] == 113)
        || (u >> 28) >= 14
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let in_2000_3 = (s[0] & 0xe000) == 0x2000;
    let in_64_ff9b = s[0] == 0x0064 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0];
    if !in_2000_3 && !in_64_ff9b {
        return false;
    }
    if in_64_ff9b {
        let v4 = Ipv4Addr::from(((s[6] as u32) << 16) | (s[7] as u32));
        return !is_denied_v4(v4);
    }
    if (s[0] == 0x2001 && s[1] < 0x0200)
        || (s[0] == 0x2001 && s[1] == 0x0db8)
        || s[0] == 0x2002
        || (s[0] == 0x3fff && s[1] < 0x1000)
    {
        return false;
    }
    true
}

fn remote_url(v: Option<&Value>) -> Result<&str, String> {
    let s = v.and_then(Value::as_str).ok_or_else(err_resp)?;
    if s.len() > 8192 || s.contains('#') || !s.starts_with("https://") {
        return Err(err_resp());
    }
    let rest = &s["https://".len()..];
    let authority = rest.split(['/', '?']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(err_resp());
    }
    let host = if let Some(after_open) = authority.strip_prefix('[') {
        let Some((h, port_part)) = after_open.split_once(']') else {
            return Err(err_resp());
        };
        if !port_part.is_empty()
            && !port_part
                .strip_prefix(':')
                .is_some_and(|p| p.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(err_resp());
        }
        h
    } else if let Some((h, p)) = authority.split_once(':') {
        if !p.bytes().all(|b| b.is_ascii_digit()) {
            return Err(err_resp());
        }
        h
    } else {
        authority
    };
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Err(err_resp());
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        let ok = match ip {
            IpAddr::V4(v4) => !is_denied_v4(v4),
            IpAddr::V6(v6) => is_public_v6(v6),
        };
        if !ok {
            return Err(err_resp());
        }
    }
    Ok(s)
}

fn valid_b64_20mb(s: &str) -> bool {
    const ALPHA: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let limit: usize = 20 * 1024 * 1024;
    let len = s.len();
    if len == 0 || !len.is_multiple_of(4) || len > 4 * limit.div_ceil(3) {
        return false;
    }
    let pad = if s.ends_with("==") {
        2
    } else if s.ends_with('=') {
        1
    } else {
        0
    };
    if (len / 4) * 3 - pad > limit {
        return false;
    }
    let end = len - pad;
    let b = s.as_bytes();
    if b[..end]
        .iter()
        .any(|c| !(c.is_ascii_alphanumeric() || *c == b'+' || *c == b'/'))
    {
        return false;
    }
    if pad > 0 {
        let Some(pos) = ALPHA.iter().position(|&c| c == b[end - 1]) else {
            return false;
        };
        if (pos & if pad == 2 { 15 } else { 3 }) != 0 {
            return false;
        }
    }
    true
}

fn is_int_eq(v: Option<&Value>, expected: i64) -> bool {
    v.is_some_and(|x| {
        x.as_i64() == Some(expected)
            || x.as_u64() == u64::try_from(expected).ok()
            || x.as_f64() == Some(expected as f64)
    })
}

/// Port of `buildProviderCreate` (`runtime/media/dsh-media/src/provider-protocol.js:27`).
pub fn build_provider_create(name: Value, options: Value) -> Result<Value, String> {
    let name_str = name.as_str().ok_or_else(err_req)?;
    let spec = provider_spec(name_str)?;
    let opts = options.as_object().ok_or_else(err_req)?;
    let allowed: &[&str] = if spec.is_video {
        if name_str == "ark-video" {
            &[
                "model",
                "prompt",
                "duration",
                "resolution",
                "ratio",
                "generateAudio",
            ]
        } else {
            &[
                "model",
                "prompt",
                "duration",
                "resolution",
                "ratio",
                "promptExtend",
            ]
        }
    } else if name_str == "ark-image" {
        &["model", "prompt", "n", "size", "responseFormat"]
    } else {
        &["model", "prompt", "n", "size"]
    };
    if opts.keys().any(|k| !allowed.contains(&k.as_str()))
        || opts.get("model").and_then(Value::as_str) != Some(spec.model)
    {
        return Err(err_req());
    }
    let prompt = opts
        .get("prompt")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty() && s.len() <= 4096)
        .ok_or_else(err_req)?;

    let mut headers = json!({});
    let body = if !spec.is_video {
        let expected_size = if name_str == "ali-qwen-image" {
            "1024x1024"
        } else {
            "2048x2048"
        };
        if !is_int_eq(opts.get("n"), 1)
            || opts.get("size").and_then(Value::as_str) != Some(expected_size)
        {
            return Err(err_req());
        }
        match name_str {
            "ark-image" => {
                let rf = opts
                    .get("responseFormat")
                    .and_then(Value::as_str)
                    .ok_or_else(err_req)?;
                if !matches!(rf, "url" | "b64_json") {
                    return Err(err_req());
                }
                json!({ "model": spec.model, "prompt": prompt, "size": expected_size, "sequential_image_generation": "disabled", "response_format": rf })
            }
            "ali-qwen-image" => {
                json!({ "model": spec.model, "prompt": prompt, "n": 1, "size": expected_size })
            }
            _ => {
                json!({ "model": spec.model, "input": { "messages": [{ "role": "user", "content": [{ "text": prompt }] }] }, "parameters": { "n": 1, "size": "2048*2048", "enable_sequential": false } })
            }
        }
    } else {
        if !is_int_eq(opts.get("duration"), 5)
            || opts.get("resolution").and_then(Value::as_str) != Some("720p")
            || opts.get("ratio").and_then(Value::as_str) != Some("16:9")
        {
            return Err(err_req());
        }
        if name_str == "ark-video" {
            let gen_audio = opts
                .get("generateAudio")
                .and_then(Value::as_bool)
                .ok_or_else(err_req)?;
            json!({ "model": spec.model, "content": [{ "type": "text", "text": prompt }], "duration": 5, "resolution": "720p", "ratio": "16:9", "generate_audio": gen_audio })
        } else {
            if opts.get("promptExtend").and_then(Value::as_bool) != Some(false) {
                return Err(err_req());
            }
            headers = json!({ "X-DashScope-Async": "enable" });
            json!({ "model": spec.model, "input": { "prompt": prompt }, "parameters": { "duration": 5, "resolution": "720P", "ratio": "16:9", "prompt_extend": false } })
        }
    };
    Ok(json!({ "method": "POST", "path": spec.path, "headers": headers, "body": body }))
}

/// Port of `buildProviderQuery` (`runtime/media/dsh-media/src/provider-protocol.js:58`).
pub fn build_provider_query(name: Value, id: Value) -> Result<Value, String> {
    let name_str = name.as_str().ok_or_else(err_req)?;
    let spec = provider_spec(name_str)?;
    if !spec.is_video {
        return Err(err_req());
    }
    let tid = valid_task_id(Some(&id))?;
    let base = if name_str == "ark-video" {
        spec.path
    } else {
        "/api/v1/tasks"
    };
    Ok(json!({ "method": "GET", "path": format!("{base}/{tid}"), "headers": {} }))
}

/// Port of `normalizeProviderImage` (`runtime/media/dsh-media/src/provider-protocol.js:69`).
pub fn normalize_provider_image(name: Value, value: Value) -> Result<Value, String> {
    let name_str = name.as_str().ok_or_else(err_req)?;
    if provider_spec(name_str)?.is_video {
        return Err(err_req());
    }
    let m = no_error(&value)?;
    if name_str == "ali-wan-image" {
        let choices = m
            .get("output")
            .and_then(Value::as_object)
            .and_then(|o| o.get("choices"))
            .and_then(Value::as_array)
            .filter(|c| c.len() == 1)
            .ok_or_else(err_resp)?;
        let choice = no_error(&choices[0])?;
        let items = choice
            .get("message")
            .and_then(Value::as_object)
            .and_then(|msg| msg.get("content"))
            .and_then(Value::as_array)
            .filter(|c| c.len() == 1)
            .ok_or_else(err_resp)?;
        let item = no_error(&items[0])?;
        return Ok(
            json!({ "kind": "image", "source": { "type": "url", "value": remote_url(item.get("image"))? } }),
        );
    }
    let items = m
        .get("data")
        .and_then(Value::as_array)
        .filter(|d| d.len() == 1)
        .ok_or_else(err_resp)?;
    let item = no_error(&items[0])?;
    if item.get("url").and_then(Value::as_str).is_some() && !item.contains_key("b64_json") {
        return Ok(
            json!({ "kind": "image", "source": { "type": "url", "value": remote_url(item.get("url"))? } }),
        );
    }
    if name_str == "ark-image"
        && let Some(b64) = item.get("b64_json").and_then(Value::as_str)
        && !item.contains_key("url")
    {
        if !valid_b64_20mb(b64) {
            return Err("生成服务返回了无法识别的结果。".into());
        }
        return Ok(json!({ "kind": "image", "source": { "type": "base64", "value": b64 } }));
    }
    Err(err_resp())
}

fn map_state(is_ark: bool, raw: &str) -> Option<&'static str> {
    if is_ark {
        match raw {
            "queued" => Some("queued"),
            "running" => Some("running"),
            "cancelled" => Some("cancelled"),
            "succeeded" => Some("succeeded"),
            "failed" => Some("failed"),
            "expired" => Some("expired"),
            _ => None,
        }
    } else {
        match raw {
            "PENDING" => Some("queued"),
            "RUNNING" => Some("running"),
            "SUCCEEDED" => Some("succeeded"),
            "FAILED" => Some("failed"),
            "CANCELED" => Some("cancelled"),
            "UNKNOWN" => Some("unknown"),
            _ => None,
        }
    }
}

/// Port of `normalizeProviderCreated` (`runtime/media/dsh-media/src/provider-protocol.js:94`).
pub fn normalize_provider_created(name: Value, value: Value) -> Result<Value, String> {
    let name_str = name.as_str().ok_or_else(err_req)?;
    if !provider_spec(name_str)?.is_video {
        return Err(err_req());
    }
    let m = no_error(&value)?;
    if name_str == "ark-video" {
        return Ok(json!({ "kind": "video-task", "taskId": valid_task_id(m.get("id"))? }));
    }
    let output = m
        .get("output")
        .and_then(Value::as_object)
        .ok_or_else(err_resp)?;
    let raw = output
        .get("task_status")
        .and_then(Value::as_str)
        .ok_or_else(err_resp)?;
    let state = map_state(false, raw).ok_or_else(err_resp)?;
    Ok(
        json!({ "kind": "video-task", "taskId": valid_task_id(output.get("task_id"))?, "state": state }),
    )
}

/// Port of `normalizeProviderTask` (`runtime/media/dsh-media/src/provider-protocol.js:103`).
pub fn normalize_provider_task(name: Value, id: Value, value: Value) -> Result<Value, String> {
    let name_str = name.as_str().ok_or_else(err_req)?;
    if !provider_spec(name_str)?.is_video {
        return Err(err_req());
    }
    let tid = valid_task_id(Some(&id))?;
    let m = value.as_object().ok_or_else(err_resp)?;
    let is_ark = name_str == "ark-video";
    let output = if is_ark {
        m
    } else {
        m.get("output")
            .and_then(Value::as_object)
            .ok_or_else(err_resp)?
    };
    let actual = valid_task_id(output.get(if is_ark { "id" } else { "task_id" }))?;
    if actual != tid {
        return Err(err_resp());
    }
    let raw = output
        .get(if is_ark { "status" } else { "task_status" })
        .and_then(Value::as_str)
        .ok_or_else(err_resp)?;
    let state = map_state(is_ark, raw).ok_or_else(err_resp)?;
    let mut out = json!({ "kind": "video-task", "taskId": tid, "state": state });
    if state == "succeeded" {
        let url_val = if is_ark {
            output
                .get("content")
                .and_then(Value::as_object)
                .and_then(|c| c.get("video_url"))
        } else {
            output.get("video_url")
        };
        out["source"] = json!({ "type": "url", "value": remote_url(url_val)? });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_create_and_normalize_roundtrip() {
        let req = build_provider_create(
            json!("ark-image"),
            json!({"model":"doubao-seedream-5-0-lite-260128","prompt":"whale","n":1,"size":"2048x2048","responseFormat":"url"}),
        )
        .unwrap();
        assert_eq!(req["method"], "POST");
        assert_eq!(req["path"], "/api/v3/images/generations");

        let img = normalize_provider_image(
            json!("ark-image"),
            json!({"data":[{"url":"https://example.com/a.png"}]}),
        )
        .unwrap();
        assert_eq!(img["source"]["type"], "url");

        let task = normalize_provider_task(
            json!("ark-video"),
            json!("t1"),
            json!({"id":"t1","status":"succeeded","content":{"video_url":"https://example.com/v.mp4"}}),
        )
        .unwrap();
        assert_eq!(task["state"], "succeeded");
    }
}
