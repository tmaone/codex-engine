//! UTC timestamp formatting without a calendar crate: RFC 3339 with milliseconds, the
//! `YYYY/MM/DD` path parts and the `hhmm` file prefix (§22.3).

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since the Unix epoch, now.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// The civil UTC date and time parts of `ms`.
pub fn parts(ms: u64) -> (i64, u32, u32, u32, u32, u32, u32) {
    let secs = (ms / 1000) as i64;
    let millis = (ms % 1000) as u32;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = (rem / 3600) as u32;
    let minute = ((rem % 3600) / 60) as u32;
    let second = (rem % 60) as u32;
    (year, month, day, hour, minute, second, millis)
}

/// RFC 3339 UTC with milliseconds: `2026-12-31T12:04:31.412Z`.
pub fn format_rfc3339(ms: u64) -> String {
    let (year, month, day, hour, minute, second, millis) = parts(ms);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// Parse `YYYY-MM-DDTHH:MM:SS[.mmm]Z` back to milliseconds since the epoch.
pub fn parse_rfc3339(text: &str) -> Option<u64> {
    let text = text.trim().trim_end_matches('Z');
    let (date, time) = text.split_once('T')?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: u32 = date_parts.next()?.parse().ok()?;
    let day: u32 = date_parts.next()?.parse().ok()?;
    let mut time_parts = time.split(':');
    let hour: u32 = time_parts.next()?.parse().ok()?;
    let minute: u32 = time_parts.next()?.parse().ok()?;
    let second_part = time_parts.next()?;
    let (second, millis) = match second_part.split_once('.') {
        Some((sec, frac)) => {
            let sec: u32 = sec.parse().ok()?;
            let mut frac = frac.to_string();
            while frac.len() < 3 {
                frac.push('0');
            }
            frac.truncate(3);
            (sec, frac.parse::<u32>().ok()?)
        }
        None => (second_part.parse().ok()?, 0),
    };
    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second);
    u64::try_from(secs)
        .ok()
        .map(|s| s * 1000 + u64::from(millis))
}

/// `YYYY/MM/DD` for the file tree.
pub fn date_path(ms: u64) -> String {
    let (year, month, day, ..) = parts(ms);
    format!("{year:04}/{month:02}/{day:02}")
}

/// `hhmm` for the file name.
pub fn hhmm(ms: u64) -> String {
    let (_, _, _, hour, minute, ..) = parts(ms);
    format!("{hour:02}{minute:02}")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A Crockford base32 ULID: 48 bits of time and 80 bits derived from `seed`.
pub fn ulid(ms: u64, seed: &str) -> String {
    const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let mut bytes = [0u8; 16];
    let time = ms & 0xFFFF_FFFF_FFFF;
    bytes[0] = (time >> 40) as u8;
    bytes[1] = (time >> 32) as u8;
    bytes[2] = (time >> 24) as u8;
    bytes[3] = (time >> 16) as u8;
    bytes[4] = (time >> 8) as u8;
    bytes[5] = time as u8;
    let digest = blake3::hash(seed.as_bytes());
    bytes[6..16].copy_from_slice(&digest.as_bytes()[..10]);
    // 128 bits → 26 characters (the first char carries only 2 bits)
    let mut out = String::with_capacity(26);
    let mut buffer: u128 = 0;
    for byte in bytes {
        buffer = (buffer << 8) | u128::from(byte);
    }
    for index in (0..26).rev() {
        let slot = ((buffer >> (index * 5)) & 0x1F) as usize;
        out.push(ALPHABET[slot] as char);
    }
    out
}
