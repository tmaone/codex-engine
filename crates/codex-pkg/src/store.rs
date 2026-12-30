//! The per-manager cache store (`<cache>/pkg/<manager>.json`) and embedded seed fallback
//! (§13.1, §13.5, §13.9; M8.0-DoR D1/D5; ORD-143).

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde::{Deserialize, Serialize};

use crate::record::{CatalogueRecord, Manager, normalised};
use crate::seed::Seed;

/// Store schema version for `<cache>/pkg/<manager>.json`.
pub const SCHEMA_VERSION: u32 = 1;

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// One manager's live catalogue store document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManagerStore {
    /// Store schema version (`SCHEMA_VERSION`).
    pub schema_version: u32,
    /// Manager name (`brew`, `nix`, `debian`, `arch`, `alpine`).
    pub manager: String,
    /// Refresh timestamp in UTC ISO-8601, or null when no live refresh has written the store.
    pub refreshed_at: Option<String>,
    /// Where the records came from (`brew info --json=v2`, a host index path, or the seed).
    pub source: String,
    /// Number of records (sealed from `records`).
    pub count: usize,
    /// SHA-256 of the canonical records JSON (sealed from `records`).
    pub sha256: String,
    /// The normalised catalogue records, sorted by normalised name.
    pub records: Vec<CatalogueRecord>,
    /// Reason the store was written or left absent (optional; absent stores explain in the report).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl ManagerStore {
    /// Build a sealed store document from records (sorted by normalised name, sha computed).
    pub fn new(
        manager: Manager,
        refreshed_at: Option<String>,
        source: impl Into<String>,
        records: Vec<CatalogueRecord>,
    ) -> Self {
        let mut store = Self {
            schema_version: SCHEMA_VERSION,
            manager: manager.as_str().to_string(),
            refreshed_at,
            source: source.into(),
            count: 0,
            sha256: String::new(),
            records,
            reason: None,
        };
        store.seal();
        store
    }

    /// Attach a recorded reason (for an absent manager store).
    pub fn with_reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    /// Re-sort records and recompute `count`/`sha256`.
    pub fn seal(&mut self) {
        self.records.sort_by(|left, right| {
            left.normalised_name()
                .cmp(&right.normalised_name())
                .then_with(|| left.name.cmp(&right.name))
        });
        self.count = self.records.len();
        self.sha256 = records_sha256(&self.records);
    }

    /// Verify schema, count and sha; return the store after validation.
    pub fn verify(mut self) -> Result<Self, CodexError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(validation(format!(
                "package store schema_version {} is not supported (expected {SCHEMA_VERSION})",
                self.schema_version
            )));
        }
        self.records.sort_by(|left, right| {
            left.normalised_name()
                .cmp(&right.normalised_name())
                .then_with(|| left.name.cmp(&right.name))
        });
        let count = self.records.len();
        let sha = records_sha256(&self.records);
        if self.count != count || self.sha256 != sha {
            return Err(validation(format!(
                "package store `{}` failed its count/sha256 check (expected count {count} sha {sha})",
                self.manager
            )));
        }
        Ok(self)
    }

    /// Find one record by normalised name.
    pub fn find(&self, name: &str) -> Option<&CatalogueRecord> {
        let key = normalised(name);
        self.records
            .iter()
            .find(|record| record.normalised_name() == key)
    }
}

/// Resolve the codex cache root the same way the index and switches stores do:
/// `CODEX_CACHE_DIR` → absolute `XDG_CACHE_HOME/codex` → `$HOME/.cache/codex`.
pub fn cache_root_from_env() -> Result<PathBuf, CodexError> {
    if let Some(value) = std::env::var_os("CODEX_CACHE_DIR")
        && !value.is_empty()
    {
        return Ok(PathBuf::from(value));
    }
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME") {
        let path = PathBuf::from(xdg);
        if path.is_absolute() {
            return Ok(path.join("codex"));
        }
    }
    if let Some(home) = std::env::var_os("HOME")
        && !home.is_empty()
    {
        return Ok(PathBuf::from(home).join(".cache/codex"));
    }
    Err(validation(
        "cannot resolve the codex cache root (set CODEX_CACHE_DIR or HOME)",
    ))
}

/// A loaded catalogue: the live store when warmed, otherwise the embedded seed sample.
#[derive(Debug, Clone, PartialEq)]
pub struct Catalogue {
    /// Manager.
    pub manager: Manager,
    /// Records, sorted by normalised name.
    pub records: Vec<CatalogueRecord>,
    /// Provenance/source label.
    pub source: String,
    /// Refresh timestamp (store only; seed is null until refreshed).
    pub refreshed_at: Option<String>,
    /// Recorded reason when a store was written empty/absent.
    pub reason: Option<String>,
    /// True when the records came from `<cache>/pkg/<manager>.json`.
    pub from_store: bool,
}

impl Catalogue {
    /// Look up one record by normalised name.
    pub fn find(&self, name: &str) -> Option<&CatalogueRecord> {
        let key = normalised(name);
        self.records
            .iter()
            .find(|record| record.normalised_name() == key)
    }

    /// Number of records.
    pub fn count(&self) -> usize {
        self.records.len()
    }

    /// Up to `limit` name candidates containing the lookup text (for error suggestions).
    pub fn candidates(&self, text: &str, limit: usize) -> Vec<String> {
        let needle = normalised(text);
        self.records
            .iter()
            .filter(|record| record.normalised_name().contains(&needle))
            .take(limit)
            .map(|record| record.name.clone())
            .collect()
    }
}

/// The cache-backed store at `<cache>/pkg/<manager>.json`.
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// Store at an explicit cache root (the same root as `<cache>/index`).
    pub fn at(cache_root: impl Into<PathBuf>) -> Self {
        Self {
            root: cache_root.into(),
        }
    }

    /// Store at the cache root resolved from the environment.
    pub fn from_env() -> Result<Self, CodexError> {
        Ok(Self::at(cache_root_from_env()?))
    }

    /// The cache root.
    pub fn cache_root(&self) -> &Path {
        &self.root
    }

    /// `<cache>/pkg`.
    pub fn pkg_dir(&self) -> PathBuf {
        self.root.join("pkg")
    }

    /// `<cache>/pkg/<manager>.json`.
    pub fn manager_path(&self, manager: Manager) -> PathBuf {
        self.pkg_dir().join(format!("{}.json", manager.as_str()))
    }

    /// Read a manager store; `Ok(None)` when no live store exists.
    pub fn read_manager(&self, manager: Manager) -> Result<Option<ManagerStore>, CodexError> {
        let path = self.manager_path(manager);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(validation(format!(
                    "cannot read package store `{}`: {error}",
                    path.display()
                )));
            }
        };
        let raw: ManagerStore = serde_json::from_str(&text).map_err(|error| {
            validation(format!(
                "package store `{}` is not valid JSON: {error}",
                path.display()
            ))
        })?;
        if raw.manager != manager.as_str() {
            return Err(validation(format!(
                "package store `{}` names manager `{}` (expected `{}`)",
                path.display(),
                raw.manager,
                manager.as_str()
            )));
        }
        raw.verify().map(Some)
    }

    /// Atomically write a manager store (directory 0700, file 0600, temp + rename).
    pub fn write_manager(&self, store: &ManagerStore) -> Result<ManagerStore, CodexError> {
        let manager = Manager::parse(&store.manager)
            .ok_or_else(|| validation(format!("unknown package manager `{}`", store.manager)))?;
        let mut sealed = store.clone();
        sealed.manager = manager.as_str().to_string();
        sealed.schema_version = SCHEMA_VERSION;
        sealed.seal();
        let dir = self.pkg_dir();
        fs::create_dir_all(&dir).map_err(|error| {
            validation(format!(
                "cannot create package store directory `{}`: {error}",
                dir.display()
            ))
        })?;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
        let path = self.manager_path(manager);
        let temp = dir.join(format!(
            ".{}.json.{}.tmp",
            manager.as_str(),
            std::process::id()
        ));
        let text = serde_json::to_string_pretty(&sealed)
            .map_err(|error| validation(format!("cannot encode package store: {error}")))?;
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|error| {
                validation(format!(
                    "cannot write package store temp `{}`: {error}",
                    temp.display()
                ))
            })?;
        file.write_all(text.as_bytes())
            .and_then(|_| file.write_all(b"\n"))
            .and_then(|_| file.sync_all())
            .map_err(|error| {
                let _ = fs::remove_file(&temp);
                validation(format!(
                    "cannot write package store temp `{}`: {error}",
                    temp.display()
                ))
            })?;
        drop(file);
        let _ = fs::set_permissions(&temp, fs::Permissions::from_mode(0o600));
        fs::rename(&temp, &path).map_err(|error| {
            let _ = fs::remove_file(&temp);
            validation(format!(
                "cannot move package store into `{}`: {error}",
                path.display()
            ))
        })?;
        Ok(sealed)
    }

    /// Load the live store when present, else the embedded seed sample for the manager.
    pub fn catalogue(&self, manager: Manager) -> Result<Catalogue, CodexError> {
        if let Some(store) = self.read_manager(manager)? {
            let mut records = store.records;
            for record in &mut records {
                let _ = crate::classify::apply_categories(record);
            }
            return Ok(Catalogue {
                manager,
                records,
                source: store.source,
                refreshed_at: store.refreshed_at,
                reason: store.reason,
                from_store: true,
            });
        }
        let seed = Seed::embedded();
        let mut records = seed.records(manager).to_vec();
        for record in &mut records {
            let _ = crate::classify::apply_categories(record);
        }
        Ok(Catalogue {
            manager,
            records,
            source: seed.source(manager).to_string(),
            refreshed_at: None,
            reason: None,
            from_store: false,
        })
    }
}

fn records_sha256(records: &[CatalogueRecord]) -> String {
    match serde_json::to_vec(records) {
        Ok(bytes) => sha256_hex(&bytes),
        Err(_) => String::new(),
    }
}

/// Small pure-Rust SHA-256 (no extra dependency; store integrity + seed digests).
pub fn sha256_hex(data: &[u8]) -> String {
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

/// Distinct normalised package names in a record list (used by tests/diagnostics).
pub fn normalised_names<'a>(
    records: impl IntoIterator<Item = &'a CatalogueRecord>,
) -> BTreeSet<String> {
    records
        .into_iter()
        .map(CatalogueRecord::normalised_name)
        .collect()
}
