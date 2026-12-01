//! Pure Rust media generation-header parser/formatter and public IP validator.

use serde_json::{Map, Value};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

fn err_msg(code: &str) -> String {
    match code {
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
    }
    .to_string()
}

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
    consume_signed_decimal(s)
        .and_then(|r| r.strip_prefix(':'))
        .is_some_and(|r| consume_signed_decimal(r) == Some(""))
}

fn is_numeric_unit(s: &str, unit: &str) -> bool {
    consume_signed_decimal(s).is_some_and(|r| r.trim_start_matches(char::is_whitespace) == unit)
}

fn is_numeric_pk(s: &str) -> bool {
    matches!(consume_signed_decimal(s), Some("p" | "P" | "k" | "K"))
}

fn is_1_to_99(s: &str) -> bool {
    let b = s.as_bytes();
    matches!(b.len(), 1 | 2)
        && matches!(b[0], b'1'..=b'9')
        && b.get(1).is_none_or(|c| c.is_ascii_digit())
}

fn is_valid_aspect(s: &str) -> bool {
    s.split_once(':')
        .is_some_and(|(a, b)| is_1_to_99(a) && is_1_to_99(b))
}

fn is_valid_image_quality(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 32
        && b[0].is_ascii_alphanumeric()
        && b[1..]
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

fn is_valid_video_quality(s: &str) -> bool {
    s.strip_suffix('p').is_some_and(|d| {
        let b = d.as_bytes();
        matches!(b.len(), 3 | 4)
            && matches!(b[0], b'1'..=b'9')
            && b[1..].iter().all(|c| c.is_ascii_digit())
    })
}

fn is_valid_service_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 32
        && b[0].is_ascii_lowercase()
        && b[1..]
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
}

fn is_valid_model_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 160
        && b[0].is_ascii_alphanumeric()
        && b[1..]
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':' | b'/' | b'-'))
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
    matches!(
        rest.trim_start_matches(char::is_whitespace),
        "张" | "秒" | "p" | "P" | "k" | "K"
    )
}

type ParsedModelToken<'a> = (&'a str, Option<(&'a str, &'a str)>);

fn parse_model_token(token: &str) -> Result<ParsedModelToken<'_>, String> {
    let (label, marker) = if let Some(open) = token.find('〈') {
        let Some(inside) = token[open + '〈'.len_utf8()..].strip_suffix('〉') else {
            return Err(err_msg("invalid_model"));
        };
        let label = &token[..open];
        if label.contains('〉') || inside.contains(['〈', '〉']) {
            return Err(err_msg("invalid_model"));
        }
        let Some((sid, mid)) = inside.split_once('/') else {
            return Err(err_msg("invalid_model"));
        };
        if !is_valid_service_id(sid) || !is_valid_model_id(mid) {
            return Err(err_msg("invalid_model"));
        }
        (label, Some((sid, mid)))
    } else if token.contains('〉') {
        return Err(err_msg("invalid_model"));
    } else {
        (token, None)
    };

    if label.is_empty()
        || label.trim() != label
        || label.len() > 160
        || label.chars().any(|c| {
            matches!(c, '〔' | '〕' | '·')
                || ('\u{0000}'..='\u{001f}').contains(&c)
                || ('\u{007f}'..='\u{009f}').contains(&c)
        })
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
    Ok((label, marker))
}

fn starts_with_generation_prefix(s: &str) -> bool {
    let rest = if let Some(r) = s.strip_prefix("〔生成图像") {
        r
    } else if let Some(r) = s.strip_prefix("〔生成视频") {
        r
    } else {
        return false;
    };
    matches!(rest.chars().next(), None | Some('〕' | '·'))
        || rest.chars().next().is_some_and(char::is_whitespace)
}

/// Parses a `〔生成图像/视频 ...〕\n<prompt>` message; returns `Ok(None)` for ordinary messages.
pub fn parse_generation_message(s: &str) -> Result<Option<Value>, String> {
    if !starts_with_generation_prefix(s) {
        return Ok(None);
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
            let b = token.as_bytes();
            if kind != "image"
                || b.len() != 2 + "张".len()
                || !matches!(b[0], b'1'..=b'4')
                || b[1] != b' '
            {
                return Err(err_msg("invalid_count"));
            }
            rank = 2;
            result.insert("n".into(), Value::Number(((b[0] - b'0') as u64).into()));
        } else if is_numeric_unit(token, "秒") {
            let Some(num_part) = (kind == "video")
                .then(|| token.strip_suffix(" 秒"))
                .flatten()
            else {
                return Err(err_msg("invalid_seconds"));
            };
            let secs: u64 = is_1_to_99(num_part)
                .then(|| num_part.parse::<u64>().ok())
                .flatten()
                .filter(|&v| v <= 60)
                .ok_or_else(|| err_msg("invalid_seconds"))?;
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
            let (label, marker) = parse_model_token(token)?;
            let mut m_obj = Map::new();
            m_obj.insert("label".into(), Value::String(label.into()));
            if let Some((sid, mid)) = marker {
                m_obj.insert("serviceId".into(), Value::String(sid.into()));
                m_obj.insert("id".into(), Value::String(mid.into()));
            }
            result.insert("model".into(), Value::Object(m_obj));
        }
        if rank <= previous {
            return Err(err_msg("invalid_order"));
        }
        previous = rank;
    }

    Ok(Some(Value::Object(result)))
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
        return !is_denied_v4(Ipv4Addr::from(((s[6] as u32) << 16) | (s[7] as u32)));
    }
    !((s[0] == 0x2001 && s[1] < 0x0200)
        || (s[0] == 0x2001 && s[1] == 0x0db8)
        || s[0] == 0x2002
        || (s[0] == 0x3fff && s[1] < 0x1000))
}

/// Returns true when `address` is a public routable IPv4/IPv6 address (matching `dsh-media/src/http.js`).
pub fn is_public_address(address: &str) -> bool {
    match address.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => !is_denied_v4(v4),
        Ok(IpAddr::V6(v6)) => is_public_v6(v6),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_generation_header_and_public_ip() {
        let parsed = parse_generation_message("〔生成图像 · 16:9 · 2 张 · 质量=high〕\na whale")
            .unwrap()
            .unwrap();
        assert_eq!(parsed["kind"], "image");
        assert_eq!(parsed["n"], 2);
        assert!(parse_generation_message("normal chat").unwrap().is_none());
        assert!(is_public_address("8.8.8.8"));
        assert!(!is_public_address("127.0.0.1"));
        assert!(!is_public_address("64:ff9b::10.0.0.1"));
    }
}
