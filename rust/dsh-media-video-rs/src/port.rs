//! The Rust port of `runtime/media/dsh-media/src/video.js`.

#![forbid(unsafe_code)]

use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom};
#[cfg(target_os = "linux")]
use std::os::unix::fs::OpenOptionsExt;

fn err_msg(code: &str) -> String {
    match code {
        "timeout" => "生成超时，请检查服务端状态后再试。",
        "cancelled" => "已取消生成。",
        _ => "生成服务返回了无法识别的结果。",
    }
    .to_string()
}

fn check_abort(signal: &Value) -> Result<(), String> {
    let aborted = signal
        .as_object()
        .and_then(|m| m.get("aborted"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !aborted {
        return Ok(());
    }
    let is_timeout = signal
        .as_object()
        .and_then(|m| m.get("reason"))
        .and_then(Value::as_object)
        .and_then(|r| r.get("name"))
        .and_then(Value::as_str)
        == Some("TimeoutError");
    Err(err_msg(if is_timeout { "timeout" } else { "cancelled" }))
}

type BoxSlice<'a> = (&'a [u8; 4], &'a [u8]);

fn boxes(bytes: &[u8]) -> Result<Vec<BoxSlice<'_>>, String> {
    let mut result = Vec::new();
    let end = bytes.len();
    let mut at = 0usize;
    while at < end {
        if at + 8 > end {
            return Err(err_msg("response"));
        }
        let mut size =
            u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as u64;
        let mut header = 8usize;
        if size == 1 {
            if at + 16 > end {
                return Err(err_msg("response"));
            }
            size = u64::from_be_bytes(
                bytes[at + 8..at + 16]
                    .try_into()
                    .map_err(|_| err_msg("response"))?,
            );
            header = 16;
        }
        if size == 0 {
            size = (end - at) as u64;
        }
        let size_usize = usize::try_from(size).map_err(|_| err_msg("response"))?;
        if size > 9_007_199_254_740_991 || size_usize < header || at + size_usize > end {
            return Err(err_msg("response"));
        }
        let typ: &[u8; 4] = bytes[at + 4..at + 8]
            .try_into()
            .map_err(|_| err_msg("response"))?;
        result.push((typ, &bytes[at + header..at + size_usize]));
        at += size_usize;
        if result.len() > 4096 {
            return Err(err_msg("response"));
        }
    }
    Ok(result)
}

fn child<'a>(bytes: &'a [u8], target: &[u8; 4]) -> Result<Option<&'a [u8]>, String> {
    Ok(boxes(bytes)?
        .into_iter()
        .find(|(t, _)| *t == target)
        .map(|(_, d)| d))
}

fn read_u32_be(b: &[u8], off: usize) -> Result<u32, String> {
    b.get(off..off + 4)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_be_bytes)
        .ok_or_else(|| err_msg("response"))
}

fn read_u64_be(b: &[u8], off: usize) -> Result<u64, String> {
    b.get(off..off + 8)
        .and_then(|s| s.try_into().ok())
        .map(u64::from_be_bytes)
        .ok_or_else(|| err_msg("response"))
}

/// Port of `inspectVideo` (`runtime/media/dsh-media/src/video.js:25`).
pub async fn inspect_video(path: Value, signal: Value) -> Result<Value, String> {
    let Some(path_str) = path.as_str() else {
        return Err("TypeError: The \"path\" argument must be of type string.".into());
    };
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "linux")]
    opts.custom_flags(0o400000);
    let mut file = opts.open(path_str).map_err(|e| format!("fs error: {e}"))?;
    let info = file.metadata().map_err(|e| format!("fs error: {e}"))?;
    if !info.is_file() || info.len() < 32 {
        return Err(err_msg("response"));
    }
    let file_size = info.len();
    let mut at = 0u64;
    let mut moov: Option<Vec<u8>> = None;
    let mut ftyp = false;
    let mut mdat = false;
    let mut count = 0usize;

    while at < file_size {
        check_abort(&signal)?;
        count += 1;
        if count > 4096 || at + 8 > file_size {
            return Err(err_msg("response"));
        }
        let mut header = [0u8; 16];
        let to_read = (file_size - at).min(16) as usize;
        file.seek(SeekFrom::Start(at))
            .map_err(|e| format!("fs error: {e}"))?;
        let bytes_read = file
            .read(&mut header[..to_read])
            .map_err(|e| format!("fs error: {e}"))?;
        if bytes_read < 8 {
            return Err(err_msg("response"));
        }
        let mut size = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as u64;
        let mut offset = 8u64;
        if size == 1 {
            if bytes_read < 16 {
                return Err(err_msg("response"));
            }
            size = u64::from_be_bytes(header[8..16].try_into().map_err(|_| err_msg("response"))?);
            offset = 16;
        }
        if size == 0 {
            size = file_size - at;
        }
        if size > 9_007_199_254_740_991 || size < offset || at + size > file_size {
            return Err(err_msg("response"));
        }
        let typ = &header[4..8];
        if typ == b"ftyp" {
            ftyp = size >= 16;
        }
        if typ == b"mdat" {
            mdat = size > offset;
        }
        if typ == b"moov" {
            if moov.is_some() || size > 4 * 1024 * 1024 {
                return Err(err_msg("response"));
            }
            let body_len = (size - offset) as usize;
            let mut buf = vec![0u8; body_len];
            file.seek(SeekFrom::Start(at + offset))
                .map_err(|e| format!("fs error: {e}"))?;
            file.read_exact(&mut buf).map_err(|_| err_msg("response"))?;
            moov = Some(buf);
        }
        at += size;
    }

    let (true, true, Some(moov_bytes)) = (ftyp, mdat, moov) else {
        return Err(err_msg("response"));
    };

    for (typ, track_data) in boxes(&moov_bytes)? {
        if typ != b"trak" {
            continue;
        }
        let Some(mdia) = child(track_data, b"mdia")? else {
            continue;
        };
        let Some(hdlr) = child(mdia, b"hdlr")? else {
            continue;
        };
        if hdlr.len() < 12 || &hdlr[8..12] != b"vide" {
            continue;
        }
        let (Some(tkhd), Some(mdhd)) = (child(track_data, b"tkhd")?, child(mdia, b"mdhd")?) else {
            return Err(err_msg("response"));
        };
        if tkhd.len() < 84 || mdhd.len() < 24 {
            return Err(err_msg("response"));
        }
        let w_raw = read_u32_be(tkhd, tkhd.len() - 8)?;
        let h_raw = read_u32_be(tkhd, tkhd.len() - 4)?;
        if w_raw % 65536 != 0 || h_raw % 65536 != 0 {
            return Err(err_msg("response"));
        }
        let width = w_raw / 65536;
        let height = h_raw / 65536;
        if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
            return Err(err_msg("response"));
        }
        let long = mdhd[0] == 1;
        if long && mdhd.len() < 36 {
            return Err(err_msg("response"));
        }
        let timescale = read_u32_be(mdhd, if long { 20 } else { 12 })? as f64;
        let ticks = if long {
            read_u64_be(mdhd, 24)? as f64
        } else {
            read_u32_be(mdhd, 16)? as f64
        };
        let duration = ticks / timescale;
        if !duration.is_finite() || duration <= 0.0 || duration > 3600.0 {
            return Err(err_msg("response"));
        }
        let stsd = child(mdia, b"minf")?
            .and_then(|m| child(m, b"stbl").ok().flatten())
            .and_then(|s| child(s, b"stsd").ok().flatten());
        let Some(stsd) = stsd else {
            return Err(err_msg("response"));
        };
        if stsd.len() < 16 {
            return Err(err_msg("response"));
        }
        let codec = match &stsd[12..16] {
            b"avc1" | b"avc3" => "h264",
            b"hvc1" | b"hev1" => "hevc",
            b"av01" => "av1",
            b"vp09" => "vp9",
            _ => return Err(err_msg("response")),
        };
        return Ok(json!({
            "mime": "video/mp4",
            "extension": "mp4",
            "width": width,
            "height": height,
            "duration": duration,
            "codec": codec,
        }));
    }

    Err(err_msg("response"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_box(typ: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        out.extend_from_slice(typ);
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn parses_minimal_mp4() {
        let ftyp = mk_box(b"ftyp", b"isom\0\0\0\0isom");
        let mdat = mk_box(b"mdat", b"\0\0\0\0");
        let mut tkhd_body = vec![0u8; 84];
        tkhd_body[76..80].copy_from_slice(&(1280u32 << 16).to_be_bytes());
        tkhd_body[80..84].copy_from_slice(&(720u32 << 16).to_be_bytes());
        let mut mdhd_body = vec![0u8; 24];
        mdhd_body[12..16].copy_from_slice(&1000u32.to_be_bytes());
        mdhd_body[16..20].copy_from_slice(&5000u32.to_be_bytes());
        let mut hdlr_body = vec![0u8; 12];
        hdlr_body[8..12].copy_from_slice(b"vide");
        let mut stsd_body = vec![0u8; 16];
        stsd_body[12..16].copy_from_slice(b"avc1");
        let stbl = mk_box(b"stbl", &mk_box(b"stsd", &stsd_body));
        let minf = mk_box(b"minf", &stbl);
        let mut mdia_body = mk_box(b"mdhd", &mdhd_body);
        mdia_body.extend_from_slice(&mk_box(b"hdlr", &hdlr_body));
        mdia_body.extend_from_slice(&minf);
        let mut trak_body = mk_box(b"tkhd", &tkhd_body);
        trak_body.extend_from_slice(&mk_box(b"mdia", &mdia_body));
        let moov = mk_box(b"moov", &mk_box(b"trak", &trak_body));
        let mut mp4 = ftyp;
        mp4.extend_from_slice(&mdat);
        mp4.extend_from_slice(&moov);

        let tmp = std::env::temp_dir().join("dsh_media_video_test.mp4");
        std::fs::write(&tmp, &mp4).unwrap();
        let res =
            futures::executor::block_on(inspect_video(json!(tmp.to_string_lossy()), Value::Null))
                .unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(res["width"], 1280);
        assert_eq!(res["height"], 720);
        assert_eq!(res["duration"], 5.0);
        assert_eq!(res["codec"], "h264");
    }
}
