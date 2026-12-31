//! The semantic sidecar format (M3-DoR D2, D3; §25.4, §25.5).
//!
//! `vectors.bin` is a self-describing binary: an 20-byte header (magic, format version, dims,
//! count) followed by `count` fixed-size records, each `sign_bytes = ceil(dims / 8)` bytes of 1-bit
//! sign codes (a set bit means the float component is > 0) then `dims` int8 codes (`round(v * 127)`
//! clamped to `-127..=127`). For the shipped 384-dim contract a record is 48 + 384 = 432 bytes.
//! `vectors.meta.json` holds everything else: the contract and its hash, the index schema version
//! the units were taken from, the unit ids in record order, their text digests, a source digest
//! over (id, text digest) pairs (so a stale sidecar is detectable), epoch, counts and build
//! timings. Both files are immutable once the namespace is flipped.

use std::fs;
use std::path::Path;

use codex_models::{EmbedderContract, quantise_int8};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde::{Deserialize, Serialize};

use crate::layout::{io_error, write_private_file};

/// Directory under the index root that holds every semantic namespace.
pub const SEMANTIC_DIR_NAME: &str = "semantic";
/// The vectors file inside a namespace directory.
pub const VECTORS_FILE_NAME: &str = "vectors.bin";
/// The metadata file inside a namespace directory.
pub const VECTORS_META_FILE_NAME: &str = "vectors.meta.json";
/// The file magic (8 bytes): `CDXSEM01`.
pub const VECTOR_MAGIC: &[u8; 8] = b"CDXSEM01";
/// The semantic format version (bumped when the binary layout changes; gated like the schema).
pub const SEMANTIC_FORMAT_VERSION: u32 = 1;
/// The header length: magic (8) + format version (4) + dims (4) + count (4).
pub const VECTOR_HEADER_BYTES: usize = 20;

/// The 1-bit sign sidecar length for `dims` components, in bytes.
#[must_use]
pub fn sign_bytes(dims: usize) -> usize {
    dims.div_ceil(8)
}

/// The record length in `vectors.bin` for one unit: sign bytes then int8 codes.
#[must_use]
pub fn record_bytes(dims: usize) -> usize {
    sign_bytes(dims) + dims
}

/// The 1-bit sign code of a vector: bit `i` (byte `i / 8`, bit `i % 8`) is set when component `i`
/// is strictly positive; zero and negative components leave the bit clear.
#[must_use]
pub fn sign_code(vector: &[f32]) -> Vec<u8> {
    let mut bytes = vec![0u8; sign_bytes(vector.len())];
    for (index, value) in vector.iter().enumerate() {
        if *value > 0.0 {
            bytes[index / 8] |= 1 << (index % 8);
        }
    }
    bytes
}

/// The int8 code of a vector (`round(v * 127)`, clamped to `-127..=127`).
#[must_use]
pub fn int8_code(vector: &[f32]) -> Vec<i8> {
    quantise_int8(vector)
}

/// Decode a query vector to its two storage codes: the sign bytes and the int8 codes.
#[must_use]
pub fn codes_for(vector: &[f32]) -> (Vec<u8>, Vec<i8>) {
    (sign_code(vector), int8_code(vector))
}

/// The 20-byte file header.
#[must_use]
pub fn encode_header(dims: usize, count: usize, format_version: u32) -> [u8; VECTOR_HEADER_BYTES] {
    let mut header = [0u8; VECTOR_HEADER_BYTES];
    header[..8].copy_from_slice(VECTOR_MAGIC);
    header[8..12].copy_from_slice(&format_version.to_le_bytes());
    header[12..16].copy_from_slice(&(dims as u32).to_le_bytes());
    header[16..20].copy_from_slice(&(count as u32).to_le_bytes());
    header
}

fn io_err(action: &str, path: &Path, error: &std::io::Error) -> CodexError {
    io_error(action, path, error)
}

fn format_err(message: String) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// A fully loaded `vectors.bin`: the header fields plus the record bytes.
#[derive(Debug, Clone)]
pub struct VectorFile {
    /// The format version from the header.
    pub format_version: u32,
    /// The vector dimensions from the header.
    pub dims: usize,
    /// The number of records from the header.
    pub count: usize,
    /// Sign bytes per record (`ceil(dims / 8)`).
    pub sign_bytes: usize,
    /// Int8 bytes per record (`dims`).
    pub int8_bytes: usize,
    /// Record length in bytes.
    pub record_bytes: usize,
    bytes: Vec<u8>,
}

impl VectorFile {
    /// Parse a whole `vectors.bin` image: validates the magic, the format version and that the
    /// length matches the header's count exactly.
    pub fn parse(bytes: Vec<u8>, origin: &Path) -> Result<Self, CodexError> {
        if bytes.len() < VECTOR_HEADER_BYTES {
            return Err(format_err(format!(
                "semantic vectors file `{}` is truncated ({} bytes)",
                origin.display(),
                bytes.len()
            )));
        }
        if &bytes[..8] != VECTOR_MAGIC {
            return Err(format_err(format!(
                "semantic vectors file `{}` has a bad magic",
                origin.display()
            )));
        }
        let format_version = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let dims = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
        let count = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as usize;
        if dims == 0 {
            return Err(format_err(format!(
                "semantic vectors file `{}` declares zero dims",
                origin.display()
            )));
        }
        let sign = sign_bytes(dims);
        let record = record_bytes(dims);
        let expected = VECTOR_HEADER_BYTES + count.saturating_mul(record);
        if bytes.len() != expected {
            return Err(format_err(format!(
                "semantic vectors file `{}` is {} bytes, the header expects {expected} ({count} × {record} + {VECTOR_HEADER_BYTES})",
                origin.display(),
                bytes.len()
            )));
        }
        Ok(Self {
            format_version,
            dims,
            count,
            sign_bytes: sign,
            int8_bytes: dims,
            record_bytes: record,
            bytes,
        })
    }

    /// Open and parse `path`.
    pub fn open(path: &Path) -> Result<Self, CodexError> {
        let bytes = fs::read(path)
            .map_err(|error| io_err("cannot read the semantic vectors file", path, &error))?;
        Self::parse(bytes, path)
    }

    fn record_slice(&self, index: usize) -> Option<&[u8]> {
        if index >= self.count {
            return None;
        }
        let start = VECTOR_HEADER_BYTES + index * self.record_bytes;
        self.bytes.get(start..start + self.record_bytes)
    }

    /// The sign bytes of unit `index`.
    #[must_use]
    pub fn sign(&self, index: usize) -> Option<&[u8]> {
        self.record_slice(index)
            .map(|record| &record[..self.sign_bytes])
    }

    /// The int8 codes of unit `index` as stored bytes (cast each to `i8`).
    #[must_use]
    pub fn int8(&self, index: usize) -> Option<&[u8]> {
        self.record_slice(index)
            .map(|record| &record[self.sign_bytes..])
    }

    /// Whether the file holds no records.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// The descriptor written next to `vectors.bin`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VectorMeta {
    /// The semantic format version (`vectors.bin` layout).
    pub format_version: u32,
    /// The lexical index schema version the units were taken from (the other half of the gate).
    pub schema_version: u32,
    /// The embedder contract as data (D2).
    pub contract: EmbedderContract,
    /// The contract hash (blake3 of the canonical JSON): the namespace key.
    pub contract_hash: String,
    /// The vector dimensions.
    pub dims: usize,
    /// The sign sidecar length per unit, in bytes.
    pub sign_bytes: usize,
    /// The int8 vector length per unit, in bytes.
    pub int8_bytes: usize,
    /// The number of units.
    pub count: usize,
    /// The unit kind: `cards`, `programs` or `all`.
    pub unit_kind: String,
    /// The build epoch (unix seconds, the same second as `built_at`).
    pub epoch: u64,
    /// The unit ids in record order.
    pub ids: Vec<String>,
    /// The blake3 text digest of each unit, in record order.
    pub text_digests: Vec<String>,
    /// The blake3 digest over the (id, text digest) pairs: a changed corpus is detectable.
    pub source_digest: String,
    /// The build timestamp (RFC 3339, UTC).
    pub built_at: String,
    /// The total build time in milliseconds.
    pub build_ms: u64,
    /// The build time per unit in milliseconds.
    pub ms_per_unit: f64,
    /// The shadow self-check result, e.g. `8/8`.
    pub eval_self_recall_at_1: String,
}

impl VectorMeta {
    /// The source digest over `(id, text_digest)` pairs in unit order: `blake3` of
    /// `id + "\0" + digest + "\n"` for each unit.
    #[must_use]
    pub fn compute_source_digest(ids: &[String], text_digests: &[String]) -> String {
        let mut hasher = blake3::Hasher::new();
        for (id, digest) in ids.iter().zip(text_digests) {
            hasher.update(id.as_bytes());
            hasher.update(b"\0");
            hasher.update(digest.as_bytes());
            hasher.update(b"\n");
        }
        hasher.finalize().to_hex().to_string()
    }

    /// Whether `count`, `ids` and the code lengths agree inside this descriptor.
    #[must_use]
    pub fn is_consistent(&self) -> bool {
        self.count == self.ids.len()
            && self.count == self.text_digests.len()
            && self.sign_bytes == sign_bytes(self.dims)
            && self.int8_bytes == self.dims
            && self.contract.dims == self.dims
    }
}

/// Write `meta` to `<dir>/vectors.meta.json` atomically (0600).
pub fn write_meta(dir: &Path, meta: &VectorMeta) -> Result<(), CodexError> {
    let path = dir.join(VECTORS_META_FILE_NAME);
    let json = serde_json::to_string_pretty(meta).map_err(|error| {
        format_err(format!(
            "cannot serialise the semantic metadata `{}`: {error}",
            path.display()
        ))
    })?;
    let mut bytes = json.into_bytes();
    bytes.push(b'\n');
    write_private_file(&path, &bytes)
        .map_err(|error| io_err("cannot write the semantic metadata", &path, &error))
}

/// Read `<dir>/vectors.meta.json`.
pub fn read_meta(dir: &Path) -> Result<VectorMeta, CodexError> {
    let path = dir.join(VECTORS_META_FILE_NAME);
    if !path.is_file() {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::NotFound,
            format!("no semantic namespace metadata at `{}`", path.display()),
        )));
    }
    let bytes = fs::read(&path)
        .map_err(|error| io_err("cannot read the semantic metadata", &path, &error))?;
    serde_json::from_slice(&bytes).map_err(|error| {
        format_err(format!(
            "cannot parse the semantic metadata `{}`: {error}",
            path.display()
        ))
    })
}

/// Write the `vectors.bin` bytes for a build: header then each record (sign bytes + int8 bytes).
pub fn encode_vectors(dims: usize, records: &[(Vec<u8>, Vec<i8>)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(VECTOR_HEADER_BYTES + records.len() * record_bytes(dims));
    out.extend_from_slice(&encode_header(dims, records.len(), SEMANTIC_FORMAT_VERSION));
    for (sign, codes) in records {
        out.extend_from_slice(sign);
        for code in codes {
            out.push(*code as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_int8_codes_follow_the_layout() {
        let mut vector = vec![0.0f32; 384];
        vector[0] = 0.5;
        vector[1] = -0.25;
        vector[9] = 0.125;
        let sign = sign_code(&vector);
        assert_eq!(sign.len(), 48);
        assert_eq!(sign[0] & 1, 1, "bit 0 set");
        assert_eq!(sign[0] & 2, 0, "negative leaves the bit clear");
        assert_eq!(sign[1] & 2, 2, "bit 9 set");
        let codes = int8_code(&vector);
        assert_eq!(codes.len(), 384);
        assert_eq!(codes[0], 64);
        assert_eq!(codes[9], 16);

        let records = vec![(sign, codes)];
        let bytes = encode_vectors(384, &records);
        assert_eq!(bytes.len(), VECTOR_HEADER_BYTES + 432);
        let file = VectorFile::parse(bytes, Path::new("memory")).expect("parses");
        assert_eq!(file.dims, 384);
        assert_eq!(file.count, 1);
        assert_eq!(file.sign_bytes, 48);
        assert_eq!(file.int8_bytes, 384);
        assert_eq!(file.sign(0).expect("sign").len(), 48);
        assert_eq!(file.int8(0).expect("int8").len(), 384);
        assert!(file.sign(1).is_none());

        // a truncated image is refused
        let mut short = encode_vectors(384, &records);
        short.pop();
        assert!(VectorFile::parse(short, Path::new("memory")).is_err());
    }
}
