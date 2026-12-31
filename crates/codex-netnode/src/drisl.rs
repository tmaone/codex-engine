//! DRISL — the deterministic CBOR profile of the codex network (§37.2, SR-15), plus the codex CID
//! (the content-addressed id over DRISL bytes) and base32 helpers.
//!
//! Encoding is canonical CBOR (RFC 8949 §4.2.1 deterministic encoding): definite lengths,
//! shortest integer forms, map keys sorted by encoded-key length then bytewise, **restricted
//! floats** (§37.2), no tags. Decoding rejects what the profile forbids (NaN/±Inf, non-shortest
//! float widths, tags, indefinite lengths, non-canonical map order) so two encoders cannot agree
//! on two different byte strings for the same value.
//!
//! **Restricted floats (T192, D335).** A `Value::Float` is a [`RestrictedFloat`]: finite only
//! (NaN and ±Inf cannot be constructed; decoding them is an error) and always written in the
//! shortest of binary16/binary32/binary64 that preserves the value. Negative zero is canonicalised
//! to `+0.0` on construction and refused on decode, so zero has one encoding (`0xf9 0x00 0x00`). A
//! JSON float therefore crosses DRISL as a float, not as its text: `Value::from_json` keeps every
//! JSON number a number, and `MODEL_EMBED` vectors arrive as numbers on the client.

use serde_json::{Value as JsonValue, json};

use crate::error::{NetError, Result};

/// A finite IEEE-754 binary64 value in the DRISL profile (T192, §37.2 "restricted floats").
///
/// Constructed only through [`RestrictedFloat::new`]: NaN and ±Inf are refused (`None`), and
/// negative zero becomes `+0.0`. Equality is over the bit pattern, so it is total (`Eq`) — no NaN
/// exists to break reflexivity.
#[derive(Debug, Clone, Copy)]
pub struct RestrictedFloat(f64);

impl RestrictedFloat {
    /// The restricted float for `value`: `None` for NaN and ±Inf; negative zero is canonicalised
    /// to `+0.0`.
    pub fn new(value: f64) -> Option<Self> {
        if !value.is_finite() {
            return None;
        }
        if value == 0.0 {
            return Some(Self(0.0));
        }
        Some(Self(value))
    }

    /// The value.
    pub fn get(self) -> f64 {
        self.0
    }
}

impl PartialEq for RestrictedFloat {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for RestrictedFloat {}

/// One DRISL value. Maps keep insertion order and are sorted at encode time (canonical).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Unsigned integer (major 0).
    Uint(u64),
    /// Signed integer (major 0/1; negatives use the shortest form).
    Int(i64),
    /// Restricted float (major 7; binary16/32/64, shortest form, finite only).
    Float(RestrictedFloat),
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

    /// The float of a `Value::Float`.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Float(f) => Some(f.get()),
            _ => None,
        }
    }

    /// The JSON shape (for cell values and the CLI).
    pub fn to_json(&self) -> JsonValue {
        match self {
            Value::Uint(u) => json!(u),
            Value::Int(i) => json!(i),
            Value::Float(f) => JsonValue::from(f.get()),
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

    /// From a JSON value (objects become maps with sorted keys for determinism). Every JSON number
    /// stays a number: u64/i64 → `Uint`/`Int`, a fractional number → `Float` (serde_json numbers
    /// are always finite, so `RestrictedFloat` accepts them).
    pub fn from_json(value: &JsonValue) -> Self {
        match value {
            JsonValue::Null => Value::Null,
            JsonValue::Bool(flag) => Value::Bool(*flag),
            JsonValue::Number(number) => {
                if let Some(i) = number.as_i64() {
                    if i >= 0 {
                        Value::Uint(i as u64)
                    } else {
                        Value::Int(i)
                    }
                } else if let Some(u) = number.as_u64() {
                    Value::Uint(u)
                } else {
                    match number.as_f64().and_then(RestrictedFloat::new) {
                        Some(float) => Value::Float(float),
                        None => Value::Null,
                    }
                }
            }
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

/// The binary16 bits of `value` when it is exactly representable (zero, normal or subnormal
/// half), `None` otherwise. A finite value is never encoded as a half NaN/Inf.
fn f16_lossless(value: f64) -> Option<u16> {
    let bits = value.to_bits();
    let sign = ((bits >> 63) as u16) << 15;
    let exponent = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mantissa = bits & 0x000f_ffff_ffff_ffff;
    if value == 0.0 {
        return Some(sign); // ±0.0; the constructor keeps +0.0, a caller-built −0.0 is still exact
    }
    if value.is_nan() || value.is_infinite() {
        return None;
    }
    if exponent >= -14 {
        if exponent > 15 {
            return None;
        }
        if mantissa & ((1u64 << 42) - 1) != 0 {
            return None;
        }
        let half_exponent = (exponent + 15) as u16;
        let half_mantissa = (mantissa >> 42) as u16;
        Some(sign | (half_exponent << 10) | half_mantissa)
    } else if exponent >= -24 {
        // subnormal half: the implicit leading 1 plus the mantissa, shifted down by (52 + 42 + shift)
        let shift = (-14 - exponent) as u32; // 1..=10
        let full = (1u64 << 52) | mantissa;
        let total = 42 + shift;
        if full & ((1u64 << total) - 1) != 0 {
            return None;
        }
        let half_mantissa = (full >> total) as u16;
        if half_mantissa == 0 || half_mantissa > 0x3ff {
            return None;
        }
        Some(sign | half_mantissa)
    } else {
        None
    }
}

/// The binary16 bits to the exact f64; a half NaN or ±Inf (exponent 31) comes back as a
/// non-finite f64 so the caller refuses it.
fn f16_to_f64(bits: u16) -> f64 {
    let negative = bits >> 15 == 1;
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f64::from(bits & 0x03ff);
    if exponent == 0x1f {
        let value = if mantissa == 0.0 {
            f64::INFINITY
        } else {
            f64::NAN
        };
        return if negative { -value } else { value };
    }
    let magnitude = if exponent == 0 {
        mantissa * 2f64.powi(-24)
    } else {
        (1.0 + mantissa / 1024.0) * 2f64.powi(exponent - 15)
    };
    if negative { -magnitude } else { magnitude }
}

/// The binary32 bits of `value` when it is exactly representable, `None` otherwise.
fn f32_lossless(value: f64) -> Option<u32> {
    let single = value as f32;
    if !single.is_finite() {
        return None;
    }
    if f64::from(single).to_bits() == value.to_bits() {
        Some(single.to_bits())
    } else {
        None
    }
}

/// Write a finite float in its shortest DRISL form: binary16 if exact, else binary32 if exact,
/// else binary64 (RFC 8949 §4.2.1 preferred serialization).
fn write_float(out: &mut Vec<u8>, value: f64) {
    if let Some(bits) = f16_lossless(value) {
        out.push(0xf9);
        out.extend_from_slice(&bits.to_be_bytes());
    } else if let Some(bits) = f32_lossless(value) {
        out.push(0xfa);
        out.extend_from_slice(&bits.to_be_bytes());
    } else {
        out.push(0xfb);
        out.extend_from_slice(&value.to_bits().to_be_bytes());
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
        Value::Float(f) => write_float(out, f.get()),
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
        let (value, shortest) = match info {
            0..=23 => return Ok(info as u64),
            24 => {
                let value = self.byte()? as u64;
                (value, value >= 24)
            }
            25 => {
                let bytes = self.take(2)?;
                let value = u16::from_be_bytes([bytes[0], bytes[1]]) as u64;
                (value, value > 0xff)
            }
            26 => {
                let bytes = self.take(4)?;
                let value = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as u64;
                (value, value > 0xffff)
            }
            27 => {
                let bytes = self.take(8)?;
                let mut array = [0u8; 8];
                array.copy_from_slice(bytes);
                let value = u64::from_be_bytes(array);
                (value, value > 0xffff_ffff)
            }
            _ => {
                return Err(NetError::Drisl(
                    "indefinite lengths and reserved arguments are not in the profile".to_string(),
                ));
            }
        };
        if !shortest {
            return Err(NetError::Drisl(format!(
                "argument {value} is not in the shortest form"
            )));
        }
        Ok(value)
    }

    /// A decoded float: refused when not finite, when it is negative zero (zero has one
    /// encoding), or when its width is not the shortest that preserves the value.
    fn float(&self, value: f64, width: u8) -> Result<Value> {
        if !value.is_finite() {
            return Err(NetError::Drisl(
                "NaN and infinity are not in the profile".to_string(),
            ));
        }
        if value == 0.0 && value.is_sign_negative() {
            return Err(NetError::Drisl(
                "negative zero is not in the profile (+0.0 is the canonical zero)".to_string(),
            ));
        }
        if width > 16 && f16_lossless(value).is_some() {
            return Err(NetError::Drisl(
                "float is not in the shortest form (binary16 preserves it)".to_string(),
            ));
        }
        if width > 32 && f32_lossless(value).is_some() {
            return Err(NetError::Drisl(
                "float is not in the shortest form (binary32 preserves it)".to_string(),
            ));
        }
        match RestrictedFloat::new(value) {
            Some(float) => Ok(Value::Float(float)),
            None => Err(NetError::Drisl("float is not finite".to_string())),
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
                // the negative range stops at i64::MIN: -1 - n with n > i64::MAX is not representable
                if n > i64::MAX as u64 {
                    return Err(NetError::Drisl(
                        "negative integer below i64::MIN is not representable".to_string(),
                    ));
                }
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
                25 => {
                    let bytes = self.take(2)?;
                    let bits = u16::from_be_bytes([bytes[0], bytes[1]]);
                    self.float(f16_to_f64(bits), 16)
                }
                26 => {
                    let bytes = self.take(4)?;
                    let bits = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                    self.float(f64::from(f32::from_bits(bits)), 32)
                }
                27 => {
                    let bytes = self.take(8)?;
                    let mut array = [0u8; 8];
                    array.copy_from_slice(bytes);
                    self.float(f64::from_bits(u64::from_be_bytes(array)), 64)
                }
                _ => Err(NetError::Drisl(
                    "reserved simple values are not in the profile".to_string(),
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
        // 1.5 as a CBOR double is major 7 info 27 — refused (binary16 preserves it: not shortest)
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

    #[test]
    fn a_negative_integer_below_i64_min_is_refused_not_wrapped() {
        // fuzz finding (T192): major 1 with n = 0xa3ace93c6f0724a8 > i64::MAX used to decode as a
        // *positive* Int (the cast wrapped); the value is below i64::MIN, so it is refused
        assert!(
            decode(&[0x3b, 0xa3, 0xac, 0xe9, 0x3c, 0x6f, 0x07, 0x24, 0xa8]).is_err(),
            "an integer below i64::MIN is not representable"
        );
        // the boundary: n = i64::MAX is exactly i64::MIN and round-trips
        let min = encode(&Value::Int(i64::MIN));
        assert_eq!(min.len(), 9);
        assert_eq!(min[0], 0x3b);
        assert_eq!(
            decode(&min).expect("i64::MIN decodes"),
            Value::Int(i64::MIN)
        );
        assert_eq!(encode(&decode(&min).expect("decode")), min);
        // one past the boundary is refused
        let n = 0x7fff_ffff_ffff_ffffu64 + 1; // = 2^63, the first unrepresentable negative
        let mut bytes = vec![0x3b];
        bytes.extend_from_slice(&n.to_be_bytes());
        assert!(decode(&bytes).is_err(), "n = 2^63 is below i64::MIN");
    }

    fn float(value: f64) -> Value {
        Value::Float(RestrictedFloat::new(value).expect("finite"))
    }

    #[test]
    fn restricted_float_golden_vectors_use_the_shortest_width() {
        // binary16 (0xf9 + 2 bytes)
        assert_eq!(encode(&float(0.0)), vec![0xf9, 0x00, 0x00]);
        assert_eq!(encode(&float(1.0)), vec![0xf9, 0x3c, 0x00]);
        assert_eq!(encode(&float(1.5)), vec![0xf9, 0x3e, 0x00]);
        assert_eq!(encode(&float(-1.0)), vec![0xf9, 0xbc, 0x00]);
        assert_eq!(encode(&float(65504.0)), vec![0xf9, 0x7b, 0xff]); // the largest half
        assert_eq!(encode(&float(2f64.powi(-24))), vec![0xf9, 0x00, 0x01]); // smallest subnormal half
        // binary32 (0xfa + 4 bytes): exact in single, not in half (65504 is the half max)
        assert_eq!(encode(&float(65536.0)), vec![0xfa, 0x47, 0x80, 0x00, 0x00]);
        assert_eq!(encode(&float(100000.0)), vec![0xfa, 0x47, 0xc3, 0x50, 0x00]);
        // binary64 (0xfb + 8 bytes): not exact in either narrower width
        assert_eq!(
            encode(&float(0.1)),
            vec![0xfb, 0x3f, 0xb9, 0x99, 0x99, 0x99, 0x99, 0x99, 0x9a]
        );
        assert_eq!(
            encode(&float(f64::MAX)),
            vec![0xfb, 0x7f, 0xef, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]
        );
        // every vector decodes back to the same value and the same bytes
        for value in [
            0.0,
            1.0,
            1.5,
            -1.0,
            65504.0,
            2f64.powi(-24),
            65536.0,
            100000.0,
            0.1,
            f64::MAX,
        ] {
            let encoded = encode(&float(value));
            let decoded = decode(&encoded).expect("decode");
            assert_eq!(decoded, float(value));
            assert_eq!(decoded.as_f64(), Some(value));
            assert_eq!(encode(&decoded), encoded);
        }
    }

    #[test]
    fn restricted_float_refuses_nan_infinity_negative_zero_and_wider_forms() {
        assert!(RestrictedFloat::new(f64::NAN).is_none());
        assert!(RestrictedFloat::new(f64::INFINITY).is_none());
        assert!(RestrictedFloat::new(f64::NEG_INFINITY).is_none());
        // -0.0 is canonicalised to +0.0, not kept as a second zero
        let zero = RestrictedFloat::new(-0.0).expect("zero is finite");
        assert_eq!(zero.get().to_bits(), 0.0f64.to_bits());
        assert_eq!(encode(&Value::Float(zero)), vec![0xf9, 0x00, 0x00]);
        // a half NaN / +-Inf is refused on decode
        assert!(decode(&[0xf9, 0x7c, 0x00]).is_err()); // +Inf
        assert!(decode(&[0xf9, 0xfc, 0x00]).is_err()); // -Inf
        assert!(decode(&[0xf9, 0x7e, 0x00]).is_err()); // NaN
        assert!(decode(&[0xfa, 0x7f, 0x80, 0x00, 0x00]).is_err()); // +Inf f32
        assert!(decode(&[0xfb, 0x7f, 0xf0, 0, 0, 0, 0, 0, 0]).is_err()); // +Inf f64
        // negative zero is not a profile value
        assert!(decode(&[0xf9, 0x80, 0x00]).is_err());
        // non-shortest widths: 1.0 as f32 / f64, 100000.0 (f32-exact) as f64
        assert!(decode(&[0xfa, 0x3f, 0x80, 0x00, 0x00]).is_err());
        assert!(decode(&[0xfb, 0x3f, 0xf0, 0, 0, 0, 0, 0, 0]).is_err());
        assert!(decode(&[0xfb, 0x40, 0xf8, 0x6a, 0, 0, 0, 0, 0]).is_err());
    }

    #[test]
    fn json_floats_stay_numbers_through_drisl() {
        let value: JsonValue = serde_json::json!({
            "vector": [0.5, -0.25, 1.2345678901234567, 1e300],
            "n": 7,
            "big": 18446744073709551615u64
        });
        let encoded = encode(&Value::from_json(&value));
        let decoded = Value::from_json(&value);
        assert_eq!(encode(&decoded), encoded);
        let round_tripped = decode(&encoded).expect("decode").to_json();
        assert_eq!(
            round_tripped, value,
            "every JSON float comes back as a number"
        );
        // 0.5 is half-exact: the encoded form is a two-byte float
        assert_eq!(
            encode(&Value::from_json(&serde_json::json!(0.5))),
            vec![0xf9, 0x38, 0x00]
        );
    }
}
