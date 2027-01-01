//! Measured model caps — the `MODEL_CAPS` payload each kept model carries (T217 / ORD-213).
//!
//! One JSON file per model under `<state>/models/caps/<id>.json`. Every cap is a value plus its
//! provenance: the probe that produced it, the host fingerprint, the engine version, the model
//! hash (`m1:<16 hex>` — header + size, the tuner's caching key) and the measurement time.
//! The scheduler placement filter (ORD-205) reads the model ids held here; `codex models caps <id>`
//! prints one record. Nothing here invents a value: a cap is what was measured on this host.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tune;

/// The subdirectory of the models state dir that holds the caps records.
pub const CAPS_SUBDIR: &str = "caps";

/// The caps directory under the models state dir (`<state>/models/caps`).
pub fn caps_dir() -> PathBuf {
    crate::domain::state_dir().join("models").join(CAPS_SUBDIR)
}

/// One measured cap: the value plus how it was obtained.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapValue {
    /// The measured value (a string, bool, number or object).
    pub value: serde_json::Value,
    /// The probe that produced it (`grammar`, `json-schema`, `llama-cli ctx`, `llama-bench -p/-n`,
    /// `peak RSS`, `gate transcript`, `tuner --measure`, `roster`).
    pub probe: String,
    /// Who measured it: host fingerprint, engine version, model hash, time.
    #[serde(flatten)]
    pub provenance: Provenance,
    /// An optional qualification (a caveat, a limit, the raw datum).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The provenance shared by every cap in one record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    pub host: String,
    pub engine: String,
    pub model_hash: String,
    pub measured_at: String,
}

/// The measured caps record of one model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelCaps {
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    pub model_file: String,
    pub size_bytes: u64,
    pub quant: String,
    pub arch: String,
    #[serde(flatten)]
    pub provenance: Provenance,
    /// cap name → measured value with provenance (`ctx`, `grammar`, `json_schema`, `tools`,
    /// `structured_output`, `pp_tok_s`, `tg_tok_s`, `memory_rss_mb`, `quant`, `gate_overall`, …).
    pub caps: BTreeMap<String, CapValue>,
}

/// The file name of a model's caps record (`<id>.json`), refusing anything that could escape
/// the caps directory.
pub fn caps_file(id: &str) -> Result<PathBuf, String> {
    let ok = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if !ok {
        return Err(format!("invalid model id for a caps record: {id:?}"));
    }
    Ok(caps_dir().join(format!("{id}.json")))
}

/// Serialise a record as pretty JSON.
pub fn to_json(caps: &ModelCaps) -> Result<String, String> {
    serde_json::to_string_pretty(caps).map_err(|error| format!("cannot serialize caps: {error}"))
}

/// Write a record under the caps directory (atomic: write then rename).
pub fn save(caps: &ModelCaps) -> Result<PathBuf, String> {
    let path = caps_file(&caps.model)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, to_json(caps)?).map_err(|error| format!("{}: {error}", tmp.display()))?;
    fs::rename(&tmp, &path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path)
}

/// Load one record; `Ok(None)` when the model has not been measured yet.
pub fn load(id: &str) -> Result<Option<ModelCaps>, String> {
    let path = caps_file(id)?;
    load_path(&path)
}

fn load_path(path: &Path) -> Result<Option<ModelCaps>, String> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| format!("{}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// The ids of every model with a measured caps record, sorted.
pub fn list_ids() -> Vec<String> {
    list_ids_in(&caps_dir())
}

/// The ids of the `<id>.json` records in one caps directory, sorted.
pub fn list_ids_in(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .filter_map(|entry| {
            entry
                .path()
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
        })
        .collect();
    ids.sort();
    ids
}

/// Check a record's stored model hash against the file on disk (`m1:<16 hex>` of header + size).
/// Returns `Ok(true)` when it matches, `Ok(false)` when the file changed or is gone, and an error
/// when the GGUF cannot be read.
pub fn verify_hash(caps: &ModelCaps) -> Result<bool, String> {
    let path = Path::new(&caps.model_file);
    if !path.is_file() {
        return Ok(false);
    }
    let facts =
        tune::gguf_facts(path).map_err(|error| format!("{}: {}", error.code, error.message))?;
    Ok(facts.hash == caps.provenance.model_hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> ModelCaps {
        let provenance = Provenance {
            host: "h1:be394b0367d90825".to_string(),
            engine: "llama.cpp 1.3.0-dev (build 1, commit f1abd29)".to_string(),
            model_hash: "m1:0123456789abcdef".to_string(),
            measured_at: "2027-01-02T00:00:00Z".to_string(),
        };
        ModelCaps {
            model: "qwen3.5-2b".to_string(),
            variant: Some("Q4_K_M".to_string()),
            model_file: "/models/Qwen3.5-2B-Q4_K_M.gguf".to_string(),
            size_bytes: 2_200_000_000,
            quant: "Q4_K_M".to_string(),
            arch: "qwen3.5".to_string(),
            provenance: provenance.clone(),
            caps: BTreeMap::from([
                (
                    "ctx".to_string(),
                    CapValue {
                        value: json!(32768),
                        probe: "llama-cli ctx".to_string(),
                        provenance: provenance.clone(),
                        note: None,
                    },
                ),
                (
                    "grammar".to_string(),
                    CapValue {
                        value: json!(true),
                        probe: "llama-cli --grammar".to_string(),
                        provenance,
                        note: None,
                    },
                ),
            ]),
        }
    }

    #[test]
    fn round_trip_json_keeps_provenance_per_cap() {
        let text = to_json(&sample()).expect("serialise");
        let back: ModelCaps = serde_json::from_str(&text).expect("parse");
        assert_eq!(back, sample());
        let value: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert_eq!(value["caps"]["grammar"]["provenance"], json!(null));
        assert_eq!(
            value["caps"]["grammar"]["host"],
            json!("h1:be394b0367d90825")
        );
        assert_eq!(
            value["caps"]["grammar"]["model_hash"],
            json!("m1:0123456789abcdef")
        );
        assert_eq!(
            value["caps"]["grammar"]["engine"],
            json!("llama.cpp 1.3.0-dev (build 1, commit f1abd29)")
        );
    }

    #[test]
    fn ids_that_could_escape_the_dir_are_refused() {
        for bad in ["../x", "a/b", "", "x y"] {
            assert!(caps_file(bad).is_err(), "{bad:?}");
        }
        assert!(
            caps_file("qwen3.5-2b")
                .expect("ok")
                .ends_with("qwen3.5-2b.json")
        );
    }

    #[test]
    fn missing_file_is_none_not_an_error() {
        let path = std::env::temp_dir().join("codex-caps-none.json");
        let _ = fs::remove_file(&path);
        assert_eq!(load_path(&path).expect("load"), None);
    }

    #[test]
    fn list_ids_in_reads_only_json_records_sorted() {
        let dir = std::env::temp_dir().join(format!("codex-caps-list-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join("qwen3.5-4b.json"), "{}").expect("write");
        fs::write(dir.join("qwen3.5-2b.json"), "{}").expect("write");
        fs::write(dir.join("notes.txt"), "x").expect("write");
        assert_eq!(list_ids_in(&dir), vec!["qwen3.5-2b", "qwen3.5-4b"]);
        assert!(list_ids_in(&dir.join("absent")).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
