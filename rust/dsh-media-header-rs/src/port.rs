//! The Rust port of `runtime/media/dsh-media/src/header.js`.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

fn err_msg(code: &str) -> String {
    let msg = match code {
        "invalid_message" => "生成消息格式无效。",
        "missing_prompt" => "请在生成参数头下一行填写描述。",
        "invalid_header" => "生成参数头格式无效。",
        "invalid_order" => "生成参数的顺序或数量无效。",
        "invalid_aspect" => "图像比例格式无效。",
        "invalid_count" => "一次可生成 1 到 4 张图片。",
        "invalid_seconds" => "视频时长须为 1 到 60 的整数秒。",
        "invalid_quality" => "生成质量参数格式无效。",
        "invalid_model" => "模型名称或选择标记无效。",
        "too_long" => "生成消息超过长度上限。",
        _ => "生成参数头格式无效。",
    };
    msg.to_string()
}

/// Matches `[+-]?\d+(?:\.\d+)?` at the start of `s`, returning the rest of `s`.
fn consume_signed_decimal(s: &str) -> Option<&str> {
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let rest = &s[digits..];
    if let Some(after_dot) = rest.strip_prefix('.') {
        let frac = after_dot.bytes().take_while(|b| b.is_ascii_digit()).count();
        if frac == 0 {
            return None;
        }
        Some(&after_dot[frac..])
    } else {
        Some(rest)
    }
}

fn is_numeric_colon(s: &str) -> bool {
    let Some(rest) = consume_signed_decimal(s) else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(':') else {
        return false;
    };
    matches!(consume_signed_decimal(rest), Some(""))
}

fn is_numeric_unit(s: &str, unit: &str) -> bool {
    let Some(rest) = consume_signed_decimal(s) else {
        return false;
    };
    let rest = rest.trim_start_matches(char::is_whitespace);
    rest == unit
}

fn is_numeric_pk(s: &str) -> bool {
    let Some(rest) = consume_signed_decimal(s) else {
        return false;
    };
    matches!(rest, "p" | "P" | "k" | "K")
}

fn is_valid_aspect(s: &str) -> bool {
    let Some((a, b)) = s.split_once(':') else {
        return false;
    };
    is_1_to_99(a) && is_1_to_99(b)
}

fn is_1_to_99(s: &str) -> bool {
    let bytes = s.as_bytes();
    matches!(bytes.len(), 1 | 2)
        && matches!(bytes[0], b'1'..=b'9')
        && bytes.get(1).is_none_or(|b| b.is_ascii_digit())
}

fn is_valid_image_quality(s: &str) -> bool {
    let bytes = s.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 32
        && bytes[0].is_ascii_alphanumeric()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

fn is_valid_video_quality(s: &str) -> bool {
    let Some(digits) = s.strip_suffix('p') else {
        return false;
    };
    let bytes = digits.as_bytes();
    matches!(bytes.len(), 3 | 4)
        && matches!(bytes[0], b'1'..=b'9')
        && bytes[1..].iter().all(|b| b.is_ascii_digit())
}

fn is_valid_service_id(s: &str) -> bool {
    let bytes = s.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 32
        && bytes[0].is_ascii_lowercase()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

fn is_valid_model_id(s: &str) -> bool {
    let bytes = s.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 160
        && bytes[0].is_ascii_alphanumeric()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'/' | b'-'))
}

fn is_reserved_label_digits(s: &str) -> bool {
    let digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return false;
    }
    let rest = &s[digits..];
    if let Some(after_colon) = rest.strip_prefix(':') {
        return !after_colon.is_empty() && after_colon.bytes().all(|b| b.is_ascii_digit());
    }
    let rest = rest.trim_start_matches(char::is_whitespace);
    matches!(rest, "张" | "秒" | "p" | "P" | "k" | "K")
}

fn has_disallowed_label_char(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c, '〔' | '〕' | '·')
            || ('\u{0000}'..='\u{001f}').contains(&c)
            || ('\u{007f}'..='\u{009f}').contains(&c)
    })
}

struct ModelParts<'a> {
    label: &'a str,
    service_id: Option<&'a str>,
    id: Option<&'a str>,
}

fn parse_model_token(token: &str) -> Result<ModelParts<'_>, String> {
    let (label, marker): (&str, Option<(&str, &str)>) = if let Some(open) = token.find('〈') {
        let Some(inside) = token[open + '〈'.len_utf8()..].strip_suffix('〉') else {
            return Err(err_msg("invalid_model"));
        };
        let label = &token[..open];
        if label.contains('〉') || inside.contains(['〈', '〉']) {
            return Err(err_msg("invalid_model"));
        }
        let Some((service_id, id)) = inside.split_once('/') else {
            return Err(err_msg("invalid_model"));
        };
        if !is_valid_service_id(service_id) || !is_valid_model_id(id) {
            return Err(err_msg("invalid_model"));
        }
        (label, Some((service_id, id)))
    } else {
        if token.contains('〉') {
            return Err(err_msg("invalid_model"));
        }
        (token, None)
    };

    if label.is_empty()
        || label.trim() != label
        || label.len() > 160
        || has_disallowed_label_char(label)
        || is_reserved_label_digits(label)
        || (marker.is_some()
            && (is_numeric_colon(label)
                || is_numeric_unit(label, "张")
                || is_numeric_unit(label, "秒")
                || is_numeric_pk(label)))
        || label.starts_with("质量=")
    {
        return Err(err_msg("invalid_model"));
    }

    Ok(ModelParts {
        label,
        service_id: marker.map(|m| m.0),
        id: marker.map(|m| m.1),
    })
}

fn starts_with_generation_prefix(s: &str) -> bool {
    let rest = if let Some(r) = s.strip_prefix("〔生成图像") {
        r
    } else if let Some(r) = s.strip_prefix("〔生成视频") {
        r
    } else {
        return false;
    };
    match rest.chars().next() {
        None => true,
        Some('〕' | '·') => true,
        Some(c) if c.is_whitespace() => true,
        Some(_) => false,
    }
}

/// Port of `parseGenerationMessage` (`runtime/media/dsh-media/src/header.js:55`).
pub fn parse_generation_message(text: Value) -> Result<Value, String> {
    let Some(s) = text.as_str() else {
        return Err(err_msg("invalid_message"));
    };
    if !starts_with_generation_prefix(s) {
        return Ok(Value::Null);
    }
    let Some(newline) = s.find('\n') else {
        return Err(err_msg("missing_prompt"));
    };
    let header = s[..newline].strip_suffix('\r').unwrap_or(&s[..newline]);
    let prompt = &s[newline + 1..];
    if prompt.trim().is_empty() {
        return Err(err_msg("missing_prompt"));
    }
    if header.len() > 1024 || prompt.len() > 4096 {
        return Err(err_msg("too_long"));
    }
    if !header.ends_with('〕') || header.contains(['\r', '\n']) {
        return Err(err_msg("invalid_header"));
    }
    let inner = header
        .strip_prefix('〔')
        .and_then(|h| h.strip_suffix('〕'))
        .ok_or_else(|| err_msg("invalid_header"))?;
    let tokens: Vec<&str> = inner.split(" · ").collect();
    if !matches!(tokens.first().copied(), Some("生成图像" | "生成视频"))
        || tokens.len() > 5
        || tokens
            .iter()
            .any(|t| t.is_empty() || t.trim() != *t || t.contains(['〔', '〕', '·']))
    {
        return Err(err_msg("invalid_header"));
    }

    let kind = if tokens[0] == "生成图像" {
        "image"
    } else {
        "video"
    };
    let mut result = Map::new();
    result.insert("kind".into(), Value::String(kind.into()));
    result.insert("prompt".into(), Value::String(prompt.into()));

    let mut previous = 0u8;
    for &token in &tokens[1..] {
        let rank: u8;
        if is_numeric_colon(token) {
            if !is_valid_aspect(token) {
                return Err(err_msg("invalid_aspect"));
            }
            rank = 1;
            result.insert("aspect".into(), Value::String(token.into()));
        } else if is_numeric_unit(token, "张") {
            if kind != "image" {
                return Err(err_msg("invalid_count"));
            }
            let bytes = token.as_bytes();
            if bytes.len() != 2 + "张".len() || !matches!(bytes[0], b'1'..=b'4') || bytes[1] != b' '
            {
                return Err(err_msg("invalid_count"));
            }
            rank = 2;
            let n = (bytes[0] - b'0') as u64;
            result.insert("n".into(), Value::Number(n.into()));
        } else if is_numeric_unit(token, "秒") {
            if kind != "video" {
                return Err(err_msg("invalid_seconds"));
            }
            let Some(num_part) = token.strip_suffix(" 秒") else {
                return Err(err_msg("invalid_seconds"));
            };
            if !is_1_to_99(num_part) {
                return Err(err_msg("invalid_seconds"));
            }
            let secs: u64 = num_part.parse().map_err(|_| err_msg("invalid_seconds"))?;
            if secs > 60 {
                return Err(err_msg("invalid_seconds"));
            }
            rank = 2;
            result.insert("seconds".into(), Value::Number(secs.into()));
        } else if let Some(q) = token.strip_prefix("质量=") {
            if kind != "image" || !is_valid_image_quality(q) {
                return Err(err_msg("invalid_quality"));
            }
            rank = 3;
            result.insert("quality".into(), Value::String(q.into()));
        } else if is_numeric_pk(token) {
            if kind != "video" || !is_valid_video_quality(token) {
                return Err(err_msg("invalid_quality"));
            }
            rank = 3;
            result.insert("quality".into(), Value::String(token.into()));
        } else {
            rank = 4;
            let m = parse_model_token(token)?;
            let mut model_obj = Map::new();
            model_obj.insert("label".into(), Value::String(m.label.into()));
            if let (Some(sid), Some(mid)) = (m.service_id, m.id) {
                model_obj.insert("serviceId".into(), Value::String(sid.into()));
                model_obj.insert("id".into(), Value::String(mid.into()));
            }
            result.insert("model".into(), Value::Object(model_obj));
        }

        if rank <= previous {
            return Err(err_msg("invalid_order"));
        }
        previous = rank;
    }

    Ok(Value::Object(result))
}

fn as_safe_integer(v: &Value) -> Option<i64> {
    if let Some(i) = v.as_i64() {
        Some(i)
    } else if let Some(u) = v.as_u64() {
        i64::try_from(u).ok()
    } else if let Some(f) = v.as_f64() {
        if f.is_finite() && f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_991.0 {
            Some(f as i64)
        } else {
            None
        }
    } else {
        None
    }
}

/// Port of `formatGenerationMessage` (`runtime/media/dsh-media/src/header.js:107`).
pub fn format_generation_message(value: Value) -> Result<Value, String> {
    let Some(map) = value.as_object() else {
        return Err(err_msg("invalid_message"));
    };
    const ALLOWED_KEYS: &[&str] = &[
        "kind", "prompt", "aspect", "n", "seconds", "quality", "model",
    ];
    if map.keys().any(|k| !ALLOWED_KEYS.contains(&k.as_str())) {
        return Err(err_msg("invalid_message"));
    }
    let Some(kind) = map.get("kind").and_then(Value::as_str) else {
        return Err(err_msg("invalid_message"));
    };
    if !matches!(kind, "image" | "video") {
        return Err(err_msg("invalid_message"));
    }
    let Some(prompt) = map.get("prompt").and_then(Value::as_str) else {
        return Err(err_msg("invalid_message"));
    };

    if (kind == "image" && map.contains_key("seconds"))
        || (kind == "video" && map.contains_key("n"))
    {
        return Err(err_msg("invalid_order"));
    }

    let mut parts: Vec<String> = vec![if kind == "image" {
        "生成图像".into()
    } else {
        "生成视频".into()
    }];

    if let Some(aspect_val) = map.get("aspect") {
        let Some(aspect) = aspect_val.as_str() else {
            return Err(err_msg("invalid_aspect"));
        };
        if !is_valid_aspect(aspect) {
            return Err(err_msg("invalid_aspect"));
        }
        parts.push(aspect.into());
    }

    if let Some(n_val) = map.get("n") {
        let Some(n) = as_safe_integer(n_val) else {
            return Err(err_msg("invalid_count"));
        };
        if !(1..=4).contains(&n) {
            return Err(err_msg("invalid_count"));
        }
        parts.push(format!("{n} 张"));
    }

    if let Some(sec_val) = map.get("seconds") {
        let Some(secs) = as_safe_integer(sec_val) else {
            return Err(err_msg("invalid_seconds"));
        };
        if !(1..=60).contains(&secs) {
            return Err(err_msg("invalid_seconds"));
        }
        parts.push(format!("{secs} 秒"));
    }

    if let Some(q_val) = map.get("quality") {
        let Some(q) = q_val.as_str() else {
            return Err(err_msg("invalid_quality"));
        };
        let valid = if kind == "image" {
            is_valid_image_quality(q)
        } else {
            is_valid_video_quality(q)
        };
        if !valid {
            return Err(err_msg("invalid_quality"));
        }
        parts.push(if kind == "image" {
            format!("质量={q}")
        } else {
            q.into()
        });
    }

    if let Some(model_val) = map.get("model") {
        let Some(m_map) = model_val.as_object() else {
            return Err(err_msg("invalid_model"));
        };
        if m_map
            .keys()
            .any(|k| !matches!(k.as_str(), "label" | "serviceId" | "id"))
        {
            return Err(err_msg("invalid_model"));
        }
        let Some(label) = m_map.get("label").and_then(Value::as_str) else {
            return Err(err_msg("invalid_model"));
        };
        let label_only = parse_model_token(label)?;
        if label_only.service_id.is_some() || label_only.label != label {
            return Err(err_msg("invalid_model"));
        }
        let service_id_val = m_map.get("serviceId");
        let id_val = m_map.get("id");
        if service_id_val.is_some() != id_val.is_some() {
            return Err(err_msg("invalid_model"));
        }
        if let (Some(sid_v), Some(id_v)) = (service_id_val, id_val) {
            let (Some(sid), Some(mid)) = (sid_v.as_str(), id_v.as_str()) else {
                return Err(err_msg("invalid_model"));
            };
            if !is_valid_service_id(sid) || !is_valid_model_id(mid) {
                return Err(err_msg("invalid_model"));
            }
            parts.push(format!("{label}〈{sid}/{mid}〉"));
        } else {
            parts.push(label.into());
        }
    }

    let text = format!("〔{}〕\n{}", parts.join(" · "), prompt);
    let parsed = parse_generation_message(Value::String(text.clone()))?;
    let Some(parsed_map) = parsed.as_object() else {
        return Err(err_msg("invalid_header"));
    };

    for key in ["kind", "prompt", "aspect", "n", "seconds", "quality"] {
        if parsed_map.get(key) != map.get(key) {
            return Err(err_msg("invalid_header"));
        }
    }
    if parsed_map.contains_key("model") != map.contains_key("model") {
        return Err(err_msg("invalid_model"));
    }
    if let Some(m_map) = map.get("model").and_then(Value::as_object) {
        let Some(p_model) = parsed_map.get("model").and_then(Value::as_object) else {
            return Err(err_msg("invalid_model"));
        };
        for key in ["label", "serviceId", "id"] {
            if p_model.get(key) != m_map.get(key) {
                return Err(err_msg("invalid_model"));
            }
        }
    }

    Ok(Value::String(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn roundtrip_image_and_video() {
        let img = json!({
            "kind": "image",
            "prompt": "a cute whale",
            "aspect": "16:9",
            "n": 2,
            "quality": "high",
            "model": { "label": "Flux", "serviceId": "fal", "id": "flux-pro/v1.1" }
        });
        let formatted = format_generation_message(img.clone()).unwrap();
        assert_eq!(
            formatted,
            json!(
                "〔生成图像 · 16:9 · 2 张 · 质量=high · Flux〈fal/flux-pro/v1.1〉〕\na cute whale"
            )
        );
        let parsed = parse_generation_message(formatted).unwrap();
        assert_eq!(parsed, img);

        let vid = json!({
            "kind": "video",
            "prompt": "ocean waves",
            "aspect": "9:16",
            "seconds": 10,
            "quality": "1080p"
        });
        let formatted_v = format_generation_message(vid.clone()).unwrap();
        assert_eq!(
            formatted_v,
            json!("〔生成视频 · 9:16 · 10 秒 · 1080p〕\nocean waves")
        );
        assert_eq!(parse_generation_message(formatted_v).unwrap(), vid);
    }

    #[test]
    fn plain_and_error_cases() {
        assert_eq!(
            parse_generation_message(json!("hello")).unwrap(),
            Value::Null
        );
        assert!(parse_generation_message(json!("〔生成图像〕")).is_err());
        assert!(parse_generation_message(json!("〔生成图像〕\n   ")).is_err());
        assert!(parse_generation_message(json!("〔生成图像 · 0:1〕\nhi")).is_err());
        assert!(parse_generation_message(json!("〔生成图像 · 5 张〕\nhi")).is_err());
        assert!(parse_generation_message(json!("〔生成视频 · 61 秒〕\nhi")).is_err());
        assert!(parse_generation_message(json!("〔生成图像 · 2 张 · 1:1〕\nhi")).is_err());
    }
}
