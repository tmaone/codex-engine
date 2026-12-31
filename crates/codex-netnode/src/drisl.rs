//! DRISL — the deterministic CBOR profile of the codex network (§37.2, SR-15), plus the codex CID
//! (the content-addressed id over DRISL bytes) and base32 helpers.
//!
//! Encoding is canonical CBOR (RFC 8949 §4.2.1 deterministic encoding): definite lengths only,
//! shortest integer forms, map keys sorted by encoded-key length then bytewise, no floats, no tags.
//! Decoding rejects what the profile forbids (floats, tags, indefinite lengths, non-canonical map
//! order) so two encoders cannot agree on two different byte strings for the same value.

use serde_json::{Value as JsonValue, json};

use crate::error::{NetError, Result};

/// One DRISL value. Maps keep insertion order and are sorted at encode time (canonical).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Unsigned integer (major 0).
    Uint(u64),
    /// Signed integer (major 0/1; negatives use the shortest form).
    Int(i64),
    /// Byte string (major 2).
    Bytes(Vec<u8>),
    /// Text string (major 3).
    Text(String),
    /// Array (major 4), definite length.
    Array(Vec<Value>),
    /// Map (major 5), sorted by key at encode time.
    Map(Vec<(Value, Value)>),
    /// Boolean (simple 20/21).
    Bool(bool),
    /// Null (simple 22).
    Null,
}

impl Value {
    /// A text-string entry of a map.
    pub fn text(value: impl Into<String>) -> Self {
        Value::Text(value.into())
    }

    /// A `name → value` map helper.
    pub fn map(entries: Vec<(&str, Value)>) -> Self {
        Value::Map(
            entries
                .into_iter()
                .map(|(key, value)| (Value::Text(key.to_string()), value))
                .collect(),
        )
    }

    /// Look up a text key in a map.
    pub fn get(&self, key: &str) -> Option<&Value> {
        let Value::Map(entries) = self else {
            return None;
        };
        entries
            .iter()
            .find(|(k, _)| matches!(k, Value::Text(name) if name == key))
            .map(|(_, value)| value)
    }

    /// The text of a `Value::Text`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The bytes of a `Value::Bytes`.
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Value::Bytes(bytes) => Some(bytes),
            _ => None,
        }
    }

    /// The integer of a numeric value.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Uint(u) => i64::try_from(*u).ok(),
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    /// The JSON shape (for cell values and the CLI).
    pub fn to_json(&self) -> JsonValue {
        match self {
            Value::Uint(u) => json!(u),
            Value::Int(i) => json!(i),
            Value::Bytes(bytes) => json!({"$bytes": base32_encode(bytes)}),
            Value::Text(text) => json!(text),
            Value::Array(items) => json!(items.iter().map(Value::to_json).collect::<Vec<_>>()),
            Value::Map(entries) => {
                let mut map = serde_json::Map::new();
                for (key, value) in entries {
                    map.insert(
                        format!("{}", key.to_json()).trim_matches('"').to_string(),
                        value.to_json(),
                    );
                }
                JsonValue::Object(map)
            }
            Value::Bool(flag) => json!(flag),
            Value::Null => JsonValue::Null,
        }
    }

    /// From a JSON value (objects become maps with sorted keys for determinism).
    pub fn from_json(value: &JsonValue) -> Self {
        match value {
            JsonValue::Null => Value::Null,
            JsonValue::Bool(flag) => Value::Bool(*flag),
            JsonValue::Number(number) => match number.as_i64() {
                Some(i) if i >= 0 => Value::Uint(i as u64),
                Some(i) => Value::Int(i),
                None => Value::Text(number.to_string()),
            },
            JsonValue::String(text) => Value::Text(text.clone()),
            JsonValue::Array(items) => Value::Array(items.iter().map(Value::from_json).collect()),
            JsonValue::Object(map) => {
                let mut entries: Vec<(Value, Value)> = map
                    .iter()
                    .map(|(key, value)| (Value::Text(key.clone()), Value::from_json(value)))
                    .collect();
                entries.sort_by(|a, b| match (&a.0, &b.0) {
                    (Value::Text(x), Value::Text(y)) => x.cmp(y),
                    _ => std::cmp::Ordering::Equal,
                });
                Value::Map(entries)
            }
        }
    }
}

fn write_head(out: &mut Vec<u8>, major: u8, n: u64) {
    let m = major << 5;
    if n < 24 {
        out.push(m | n as u8);
    } else if n <= 0xff {
        out.push(m | 24);
        out.push(n as u8);
    } else if n <= 0xffff {
        out.push(m | 25);
        out.extend_from_slice(&(n as u16).to_be_bytes());
    } else if n <= 0xffff_ffff {
        out.push(m | 26);
        out.extend_from_slice(&(n as u32).to_be_bytes());
    } else {
        out.push(m | 27);
        out.extend_from_slice(&n.to_be_bytes());
    }
}

/// Encode a value to canonical DRISL bytes.
pub fn encode(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    encode_into(value, &mut out);
    out
}

fn encode_into(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Uint(u) => write_head(out, 0, *u),
        Value::Int(i) => {
            if *i >= 0 {
                write_head(out, 0, *i as u64);
            } else {
                write_head(out, 1, (-1 - *i) as u64);
            }
        }
        Value::Bytes(bytes) => {
            write_head(out, 2, bytes.len() as u64);
            out.extend_from_slice(bytes);
        }
        Value::Text(text) => {
            write_head(out, 3, text.len() as u64);
            out.extend_from_slice(text.as_bytes());
        }
        Value::Array(items) => {
            write_head(out, 4, items.len() as u64);
            for item in items {
                encode_into(item, out);
            }
        }
        Value::Map(entries) => {
            let mut encoded: Vec<(Vec<u8>, Vec<u8>)> = entries
                .iter()
                .map(|(key, value)| (encode(key), encode(value)))
                .collect();
            // RFC 8949 deterministic order: shorter encoded key first, then bytewise lexicographic
            encoded.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(&b.0)));
            write_head(out, 5, encoded.len() as u64);
            for (key, value) in encoded {
                out.extend_from_slice(&key);
                out.extend_from_slice(&value);
            }
        }
        Value::Bool(flag) => out.push(if *flag { 0xf5 } else { 0xf4 }),
        Value::Null => out.push(0xf6),
    }
}

/// Decode DRISL bytes, rejecting what the profile forbids.
pub fn decode(bytes: &[u8]) -> Result<Value> {
    let mut reader = Reader {
        bytes,
        at: 0,
        depth: 0,
    };
    let value = reader.value()?;
    if reader.at != bytes.len() {
        return Err(NetError::Drisl(format!(
            "trailing bytes: {} of {} consumed",
            reader.at,
            bytes.len()
        )));
    }
    Ok(value)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    depth: usize,
}

/// The deepest nesting the decoder accepts; deeper input is refused (not a stack overflow).
pub const MAX_DEPTH: usize = 128;

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8> {
        let byte = *self
            .bytes
            .get(self.at)
            .ok_or_else(|| NetError::Drisl("unexpected end of input".to_string()))?;
        self.at += 1;
        Ok(byte)
    }

    fn take(&mut self, n: usize) -> Result<&[u8]> {
        if self.at + n > self.bytes.len() {
            return Err(NetError::Drisl("unexpected end of input".to_string()));
        }
        let slice = &self.bytes[self.at..self.at + n];
        self.at += n;
        Ok(slice)
    }

    fn argument(&mut self, info: u8) -> Result<u64> {
        match info {
            0..=23 => Ok(info as u64),
            24 => Ok(self.byte()? as u64),
            25 => {
                let bytes = self.take(2)?;
                Ok(u16::from_be_bytes([bytes[0], bytes[1]]) as u64)
            }
            26 => {
                let bytes = self.take(4)?;
                Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as u64)
            }
            27 => {
                let bytes = self.take(8)?;
                let mut array = [0u8; 8];
                array.copy_from_slice(bytes);
                Ok(u64::from_be_bytes(array))
            }
            _ => Err(NetError::Drisl(
                "indefinite lengths and reserved arguments are not in the profile".to_string(),
            )),
        }
    }

    fn value(&mut self) -> Result<Value> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(NetError::Drisl(format!(
                "nesting deeper than {MAX_DEPTH} is not in the profile"
            )));
        }
        let value = self.value_inner();
        self.depth -= 1;
        value
    }

    fn value_inner(&mut self) -> Result<Value> {
        let head = self.byte()?;
        let major = head >> 5;
        let info = head & 0x1f;
        match major {
            0 => Ok(Value::Uint(self.argument(info)?)),
            1 => {
                let n = self.argument(info)?;
                Ok(Value::Int(-1 - n as i64))
            }
            2 => {
                let len = self.argument(info)? as usize;
                Ok(Value::Bytes(self.take(len)?.to_vec()))
            }
            3 => {
                let len = self.argument(info)? as usize;
                let slice = self.take(len)?;
                let text = std::str::from_utf8(slice)
                    .map_err(|_| NetError::Drisl("text is not UTF-8".to_string()))?;
                Ok(Value::Text(text.to_string()))
            }
            4 => {
                let len = self.argument(info)? as usize;
                let mut items = Vec::with_capacity(len.min(1024));
                for _ in 0..len {
                    items.push(self.value()?);
                }
                Ok(Value::Array(items))
            }
            5 => {
                let len = self.argument(info)? as usize;
                let mut entries: Vec<(Value, Value)> = Vec::with_capacity(len.min(1024));
                let mut last_key: Option<Vec<u8>> = None;
                for _ in 0..len {
                    let key_start = self.at;
                    let key = self.value()?;
                    let key_bytes = self.bytes[key_start..self.at].to_vec();
                    if let Some(previous) = &last_key {
                        let ordered = previous.len() < key_bytes.len()
                            || (previous.len() == key_bytes.len() && previous < &key_bytes);
                        if !ordered {
                            return Err(NetError::Drisl(
                                "map keys are not in canonical order".to_string(),
                            ));
                        }
                    }
                    last_key = Some(key_bytes);
                    let value = self.value()?;
                    entries.push((key, value));
                }
                Ok(Value::Map(entries))
            }
            6 => Err(NetError::Drisl("tags are not in the profile".to_string())),
            7 => match info {
                20 => Ok(Value::Bool(false)),
                21 => Ok(Value::Bool(true)),
                22 => Ok(Value::Null),
                _ => Err(NetError::Drisl(
                    "floats and other simple values are not in the profile".to_string(),
                )),
            },
            _ => Err(NetError::Drisl("unsupported major type".to_string())),
        }
    }
}

/// RFC 4648 base32, lowercase, no padding.
pub fn base32_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits = 0u32;
    for &byte in bytes {
        buffer = (buffer << 8) | byte as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let index = ((buffer >> bits) & 0x1f) as usize;
            out.push(ALPHABET[index] as char);
        }
    }
    if bits > 0 {
        let index = ((buffer << (5 - bits)) & 0x1f) as usize;
        out.push(ALPHABET[index] as char);
    }
    out
}

/// The codex CID of some DRISL bytes: `codex:` + base32(blake3-256).
pub fn cid_of_bytes(bytes: &[u8]) -> String {
    format!("codex:{}", base32_encode(blake3::hash(bytes).as_bytes()))
}

/// The codex CID of a value (CID of its canonical DRISL bytes).
pub fn cid(value: &Value) -> String {
    cid_of_bytes(&encode(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_is_canonical_and_round_trips() {
        let value = Value::map(vec![
            ("b", Value::Uint(2)),
            ("a", Value::Text("x".to_string())),
            (
                "nested",
                Value::Array(vec![Value::Int(-3), Value::Bool(true), Value::Null]),
            ),
            ("bytes", Value::Bytes(vec![1, 2, 3])),
        ]);
        let encoded = encode(&value);
        // the decoded map is in canonical key order: compare the canonical bytes
        assert_eq!(encode(&decode(&encoded).expect("decode")), encoded);
        // key order: "a" (2 bytes encoded) < "b" < "bytes" < "nested" — canonical, stable
        let again = encode(&value);
        assert_eq!(encoded, again);
        let reencoded = encode(&decode(&encoded).expect("decode"));
        assert_eq!(encoded, reencoded);
        // same value built with a different insertion order has the same bytes and the same cid
        let other = Value::map(vec![
            (
                "nested",
                Value::Array(vec![Value::Int(-3), Value::Bool(true), Value::Null]),
            ),
            ("bytes", Value::Bytes(vec![1, 2, 3])),
            ("a", Value::Text("x".to_string())),
            ("b", Value::Uint(2)),
        ]);
        assert_eq!(encode(&other), encoded);
        assert_eq!(cid(&other), cid(&value));
        assert!(cid(&value).starts_with("codex:"));
    }

    #[test]
    fn the_profile_rejects_floats_indefinite_and_unsorted_maps() {
        // 1.5 as a CBOR double is major 7 info 27 — rejected
        assert!(decode(&[0xfb, 0x3f, 0xf8, 0, 0, 0, 0, 0, 0]).is_err());
        // indefinite-length array 0x9f ... 0xff — rejected
        assert!(decode(&[0x9f, 0x01, 0xff]).is_err());
        // a two-entry map with keys "b" then "a" is out of canonical order
        assert!(decode(&[0xa2, 0x61, b'b', 0x01, 0x61, b'a', 0x02]).is_err());
        // trailing bytes are rejected
        assert!(decode(&[0x01, 0x01]).is_err());
        // integers use the shortest form: 23 fits in the head, 24 needs the one-byte argument
        assert_eq!(encode(&Value::Uint(23)), vec![0x17]);
        assert_eq!(encode(&Value::Uint(24)), vec![0x18, 0x18]);
        assert_eq!(encode(&Value::Int(-1)), vec![0x20]);
        assert_eq!(encode(&Value::Int(-25)), vec![0x38, 0x18]);
    }
}
