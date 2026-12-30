//! Nix meta JSON ingest (§13.5; M8.0-DoR D5/D8; ORD-143).
//!
//! The sweep (T150) produces `{ attr: { description, license, mainProgram, platforms,
//! position } }` (optionally `version`, `homepage`, `broken`); this parser lands against a
//! fixture and is wired into refresh when `<cache>/nix/meta.json` exists.

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::Value;

use super::{dependency_list, strings_from};
use crate::record::CatalogueRecord;

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// Parse a Nix meta map into catalogue records (attr name → record).
pub fn parse(text: &str) -> Result<Vec<CatalogueRecord>, CodexError> {
    let value: Value = serde_json::from_str(text)
        .map_err(|error| validation(format!("nix meta JSON: {error}")))?;
    let map = value
        .as_object()
        .ok_or_else(|| validation("nix meta JSON must be an object keyed by attr"))?;
    let mut records = Vec::with_capacity(map.len());
    for (attr, meta) in map {
        let Some(obj) = meta.as_object() else {
            continue;
        };
        let summary = obj
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let version = obj
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let mut record = CatalogueRecord::new(attr, version, summary);
        record.homepage = obj
            .get("homepage")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        record.licence = license_strings(obj.get("license"));
        let deps: Vec<&str> = obj
            .get("dependencies")
            .or_else(|| obj.get("deps"))
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        record.deps = dependency_list(deps);
        record.main_program = obj
            .get("mainProgram")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        record.deprecated = obj.get("broken").and_then(Value::as_bool).unwrap_or(false);
        record.tags = strings_from(obj.get("platforms"));
        records.push(record);
    }
    Ok(records)
}

fn license_strings(value: Option<&Value>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_license(value, &mut out);
    super::dedupe(out)
}

fn collect_license(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_license(item, out);
            }
        }
        Value::Object(obj) => {
            // Nix license objects prefer the SPDX id, then the human name.
            for key in ["spdxId", "shortName", "fullName"] {
                if let Some(text) = obj.get(key).and_then(Value::as_str) {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        out.push(trimmed.to_string());
                        return;
                    }
                }
            }
        }
        _ => {}
    }
}
