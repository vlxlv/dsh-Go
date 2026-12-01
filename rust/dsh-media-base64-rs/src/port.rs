//! The Rust port of `runtime/media/dsh-media/src/base64.js`.

#![forbid(unsafe_code)]

use serde_json::Value;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn err_code(code: &str) -> String {
    match code {
        "invalid_request" => "生成参数无效，请检查模型和参数。",
        "response" => "生成服务返回了无法识别的结果。",
        "too_large" => "生成结果超过大小上限。",
        _ => "生成服务未能完成请求。",
    }
    .to_string()
}

fn as_safe_positive_int(v: &Value) -> Option<usize> {
    if let Some(i) = v.as_i64() {
        (i >= 1).then_some(i as usize)
    } else if let Some(u) = v.as_u64() {
        (1..=9_007_199_254_740_991)
            .contains(&u)
            .then_some(u as usize)
    } else if let Some(f) = v.as_f64() {
        if f.is_finite() && f.fract() == 0.0 && (1.0..=9_007_199_254_740_991.0).contains(&f) {
            Some(f as usize)
        } else {
            None
        }
    } else {
        None
    }
}

/// Port of `base64DecodedLength` (`runtime/media/dsh-media/src/base64.js:5`).
pub fn base64_decoded_length(value: Value, limit: Value) -> Result<Value, String> {
    let Some(limit) = as_safe_positive_int(&limit) else {
        return Err(err_code("invalid_request"));
    };
    let Some(s) = value.as_str() else {
        return Err(err_code("response"));
    };
    let len = s.len();
    if len == 0 || !len.is_multiple_of(4) {
        return Err(err_code("response"));
    }
    let max_encoded = 4usize.saturating_mul(limit.div_ceil(3));
    if len > max_encoded {
        return Err(err_code("too_large"));
    }
    let padding = if s.ends_with("==") {
        2
    } else if s.ends_with('=') {
        1
    } else {
        0
    };
    let decoded_len = (len / 4) * 3 - padding;
    if decoded_len > limit {
        return Err(err_code("too_large"));
    }
    let end = len - padding;
    let bytes = s.as_bytes();
    if bytes[..end]
        .iter()
        .any(|b| !(b.is_ascii_alphanumeric() || *b == b'+' || *b == b'/'))
    {
        return Err(err_code("response"));
    }
    if padding > 0 {
        let last_byte = bytes[end - 1];
        let Some(pos) = ALPHABET.iter().position(|&c| c == last_byte) else {
            return Err(err_code("response"));
        };
        let mask = if padding == 2 { 15 } else { 3 };
        if (pos & mask) != 0 {
            return Err(err_code("response"));
        }
    }
    Ok(Value::Number((decoded_len as u64).into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn decoded_length_valid_and_invalid() {
        assert_eq!(
            base64_decoded_length(json!("AQID"), json!(10)).unwrap(),
            json!(3)
        );
        assert_eq!(
            base64_decoded_length(json!("AQI="), json!(10)).unwrap(),
            json!(2)
        );
        assert_eq!(
            base64_decoded_length(json!("AQ=="), json!(10)).unwrap(),
            json!(1)
        );
        assert!(base64_decoded_length(json!("AR=="), json!(10)).is_err());
        assert!(base64_decoded_length(json!("AQID"), json!(2)).is_err());
        assert!(base64_decoded_length(json!("AQID"), json!(0)).is_err());
    }
}
