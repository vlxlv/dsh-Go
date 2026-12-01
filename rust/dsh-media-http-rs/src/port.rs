//! The Rust port of `runtime/media/dsh-media/src/http.js`.

#![forbid(unsafe_code)]

use serde_json::Value;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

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

/// Port of `isPublicAddress` (`runtime/media/dsh-media/src/http.js:29`).
pub fn is_public_address(address: Value) -> Result<Value, String> {
    let Some(s) = address.as_str() else {
        return Ok(Value::Bool(false));
    };
    let ok = match s.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => !is_denied_v4(v4),
        Ok(IpAddr::V6(v6)) => is_public_v6(v6),
        Err(_) => false,
    };
    Ok(Value::Bool(ok))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn public_and_private_ips() {
        assert_eq!(is_public_address(json!("8.8.8.8")).unwrap(), json!(true));
        assert_eq!(is_public_address(json!("127.0.0.1")).unwrap(), json!(false));
        assert_eq!(is_public_address(json!("10.0.0.1")).unwrap(), json!(false));
        assert_eq!(
            is_public_address(json!("2606:4700:4700::1111")).unwrap(),
            json!(true)
        );
        assert_eq!(is_public_address(json!("::1")).unwrap(), json!(false));
        assert_eq!(
            is_public_address(json!("64:ff9b::8.8.8.8")).unwrap(),
            json!(true)
        );
        assert_eq!(
            is_public_address(json!("64:ff9b::127.0.0.1")).unwrap(),
            json!(false)
        );
    }
}
