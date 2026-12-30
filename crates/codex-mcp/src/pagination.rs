//! Children pagination cursor codec (§17.4): opaque base64 over the per-directory record
//! `(path, last_key, (dev, ino, mtime_ns, listing_hash))`.

use base64_small::{decode, encode};
use serde::{Deserialize, Serialize};

/// The decoded cursor record. The wire form is the base64 of its compact JSON encoding, so it
/// is opaque to clients while staying debuggable by the server and tests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CursorPayload {
    pub(crate) version: u8,
    pub(crate) path: String,
    pub(crate) last_key: String,
    pub(crate) dev: u64,
    pub(crate) ino: u64,
    pub(crate) mtime_ns: i64,
    pub(crate) listing_hash: String,
}

pub(crate) const CURSOR_VERSION: u8 = 1;

impl CursorPayload {
    pub(crate) fn encode(&self) -> String {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        encode(&bytes)
    }

    pub(crate) fn decode(text: &str) -> Option<Self> {
        let bytes = decode(text)?;
        let payload: CursorPayload = serde_json::from_slice(&bytes).ok()?;
        (payload.version == CURSOR_VERSION).then_some(payload)
    }
}

/// Standard base64 (RFC 4648 alphabet, with padding), kept local so the bridge adds no direct
/// base64 dependency beyond the SDK's own feature.
mod base64_small {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    pub(super) fn encode(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let b0 = u32::from(chunk[0]);
            let b1 = chunk.get(1).copied().map(u32::from).unwrap_or(0);
            let b2 = chunk.get(2).copied().map(u32::from).unwrap_or(0);
            let triple = (b0 << 16) | (b1 << 8) | b2;
            out.push(ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
            out.push(ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
            if chunk.len() > 1 {
                out.push(ALPHABET[((triple >> 6) & 0x3f) as usize] as char);
            } else {
                out.push('=');
            }
            if chunk.len() > 2 {
                out.push(ALPHABET[(triple & 0x3f) as usize] as char);
            } else {
                out.push('=');
            }
        }
        out
    }

    pub(super) fn decode(text: &str) -> Option<Vec<u8>> {
        let bytes = text.as_bytes();
        if bytes.len() % 4 != 0 {
            return None;
        }
        let value = |byte: u8| -> Option<u32> {
            match byte {
                b'A'..=b'Z' => Some(u32::from(byte - b'A')),
                b'a'..=b'z' => Some(u32::from(byte - b'a') + 26),
                b'0'..=b'9' => Some(u32::from(byte - b'0') + 52),
                b'+' => Some(62),
                b'/' => Some(63),
                _ => None,
            }
        };
        let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
        for chunk in bytes.chunks(4) {
            let padding = chunk.iter().filter(|&&b| b == b'=').count();
            if padding > 2 {
                return None;
            }
            let a = value(chunk[0])?;
            let b = value(chunk[1])?;
            let c = if chunk[2] == b'=' {
                0
            } else {
                value(chunk[2])?
            };
            let d = if chunk[3] == b'=' {
                0
            } else {
                value(chunk[3])?
            };
            let triple = (a << 18) | (b << 12) | (c << 6) | d;
            out.push(((triple >> 16) & 0xff) as u8);
            if padding < 2 {
                out.push(((triple >> 8) & 0xff) as u8);
            }
            if padding < 1 {
                out.push((triple & 0xff) as u8);
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trips_through_base64() {
        let cursor = CursorPayload {
            version: CURSOR_VERSION,
            path: "fs.\"tmp\"".to_string(),
            last_key: "a".to_string(),
            dev: 1,
            ino: 2,
            mtime_ns: 3,
            listing_hash: "abcd".to_string(),
        };
        let encoded = cursor.encode();
        assert_eq!(CursorPayload::decode(&encoded), Some(cursor));
        assert!(CursorPayload::decode("not base64!").is_none());
    }
}
