//! The compiled seed: embedded bytes, version (SHA-256 of `seed/types.json`), `built` from
//! provenance and `refreshed` (null until the first refresh; §13.1; ORD-142).

use std::sync::LazyLock;

use crate::types::{
    ExtensionCandidate, FilenameRule, MagicRule, SeedDocument, SeedError, TypeRecord,
};

/// The committed merged seed, embedded at compile time; no fetch at build or run.
pub const EMBEDDED_SEED_JSON: &str = include_str!("../../../seed/types.json");

/// The compiled type-universe seed seen by resolvers and the CLI.
#[derive(Debug)]
pub struct Seed {
    pub(crate) document: SeedDocument,
    pub(crate) version: String,
}

impl Seed {
    /// Parse a seed JSON document (fixtures/tests). `built` must be present; `refreshed` is
    /// `null` until a refresh writes it.
    pub fn from_json(text: &str) -> Result<Self, SeedError> {
        let document: SeedDocument = serde_json::from_str(text)
            .map_err(|error| SeedError::new(format!("seed JSON: {error}")))?;
        if document.built.trim().is_empty() {
            return Err(SeedError::new("seed JSON has no `built` provenance date"));
        }
        let version = sha256_hex(text.as_bytes());
        Ok(Self { document, version })
    }

    /// The compiled seed embedded in the binary.
    pub fn embedded() -> &'static Seed {
        static EMBEDDED: LazyLock<Seed> = LazyLock::new(|| {
            Seed::from_json(EMBEDDED_SEED_JSON).unwrap_or_else(|_| Seed {
                document: SeedDocument {
                    built: "invalid".to_string(),
                    refreshed: None,
                    types: std::collections::BTreeMap::new(),
                    extensions: std::collections::BTreeMap::new(),
                    filename_rules: Vec::new(),
                    magic_rules: Vec::new(),
                    uti_mimes: std::collections::BTreeMap::new(),
                },
                version: sha256_hex(EMBEDDED_SEED_JSON.as_bytes()),
            })
        });
        &EMBEDDED
    }

    /// Content hash of the seed data (SHA-256 of `seed/types.json`).
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Provenance snapshot date (`seed@built`), never query-time wall time.
    pub fn built(&self) -> &str {
        &self.document.built
    }

    /// Refresh date (`seed@refreshed`); `None` (null) in M8.0/T147.
    pub fn refreshed(&self) -> Option<&str> {
        self.document.refreshed.as_deref()
    }

    /// The merged record for a MIME type.
    pub fn record(&self, mime: &str) -> Option<&TypeRecord> {
        self.document.types.get(&mime.to_ascii_lowercase())
    }

    /// Extension candidate list (`type."x.ts"`); the key is normalized without a leading dot.
    pub fn candidates(&self, ext: &str) -> &[ExtensionCandidate] {
        let key = crate::types::normalize_extension(ext);
        self.document
            .extensions
            .get(&key)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// All merged records in MIME order.
    pub fn records(&self) -> impl Iterator<Item = &TypeRecord> {
        self.document.types.values()
    }

    /// Number of extensions in the index.
    pub fn extension_count(&self) -> usize {
        self.document.extensions.len()
    }

    /// Filename rule (`Dockerfile`, linguist filenames).
    pub fn filename_rule(&self, filename: &str) -> Option<&FilenameRule> {
        let base = filename.rsplit('/').next().unwrap_or(filename);
        self.document
            .filename_rules
            .iter()
            .find(|rule| rule.filename == base)
    }

    /// The magic rules, in deterministic order.
    pub fn magic_rules(&self) -> &[MagicRule] {
        &self.document.magic_rules
    }

    /// Map a UTI id to the MIME the seed associates with it.
    pub fn uti_mime(&self, uti: &str) -> Option<&str> {
        self.document.uti_mimes.get(uti).map(String::as_str)
    }
}

/// SHA-256 of the embedded seed bytes (equals `sha256sum seed/types.json`).
pub fn seed_version() -> String {
    sha256_hex(EMBEDDED_SEED_JSON.as_bytes())
}

/// Small pure-Rust SHA-256 (no new dependency; used only for the seed content hash).
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in message.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (index, word) in w.iter_mut().take(16).enumerate() {
            let start = index * 4;
            *word = u32::from_be_bytes([
                chunk[start],
                chunk[start + 1],
                chunk[start + 2],
                chunk[start + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[index])
                .wrapping_add(w[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::sha256_hex;

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
