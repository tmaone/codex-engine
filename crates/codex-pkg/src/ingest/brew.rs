//! Homebrew v2 JSON ingest (§13.5; M8.0-DoR D5).
//!
//! Accepts either `brew info --json=v2 --formula`/`--cask` output (an object with
//! `formulae` and/or `casks` arrays) or the Homebrew API `formula.json`/`cask.json` array.

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::Value;

use super::{dependency_list, strings_from};
use crate::popularity;
use crate::record::CatalogueRecord;

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// Parse Homebrew JSON (`formula`/`cask` objects or API arrays) into catalogue records.
pub fn parse(text: &str) -> Result<Vec<CatalogueRecord>, CodexError> {
    parse_with_date(text, &popularity::provenance_date())
}

/// Parse Homebrew JSON, attaching analytics popularity with an explicit date.
pub fn parse_with_date(text: &str, date: &str) -> Result<Vec<CatalogueRecord>, CodexError> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| validation(format!("brew JSON: {error}")))?;
    let mut records = Vec::new();
    match &value {
        Value::Array(items) => {
            for item in items {
                records.push(parse_formula(item, date)?);
            }
        }
        Value::Object(map) => {
            if let Some(formulae) = map.get("formulae").and_then(Value::as_array) {
                for item in formulae {
                    records.push(parse_formula(item, date)?);
                }
            }
            if let Some(casks) = map.get("casks").and_then(Value::as_array) {
                for item in casks {
                    records.push(parse_cask(item)?);
                }
            }
            if map.get("formulae").is_none() && map.get("casks").is_none() {
                // A single formula/cask object is accepted for fixtures.
                if map.contains_key("versions") || map.contains_key("dependencies") {
                    records.push(parse_formula(&value, date)?);
                } else if map.contains_key("token") {
                    records.push(parse_cask(&value)?);
                } else {
                    return Err(validation("brew JSON has neither `formulae` nor `casks`"));
                }
            }
        }
        _ => return Err(validation("brew JSON must be an array or an object")),
    }
    Ok(records)
}

fn parse_formula(item: &Value, date: &str) -> Result<CatalogueRecord, CodexError> {
    let obj = item
        .as_object()
        .ok_or_else(|| validation("brew formula entry is not an object"))?;
    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .or_else(|| obj.get("full_name").and_then(Value::as_str))
        .ok_or_else(|| validation("brew formula has no `name`"))?;
    let version = obj
        .get("versions")
        .and_then(|versions| versions.get("stable"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let summary = obj.get("desc").and_then(Value::as_str).unwrap_or("");
    let mut record = CatalogueRecord::new(name, version, summary);
    record.homepage = obj
        .get("homepage")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string);
    record.licence = strings_from(obj.get("license"));
    let deps: Vec<&str> = obj
        .get("dependencies")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    record.deps = dependency_list(deps);
    record.deprecated = obj
        .get("deprecated")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || obj
            .get("deprecation_date")
            .and_then(Value::as_str)
            .is_some_and(|text| !text.trim().is_empty());
    let mut tags = strings_from(obj.get("aliases"));
    if obj
        .get("keg_only")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        tags.push("keg_only".to_string());
    }
    record.tags = tags;
    record.popularity = popularity::brew_popularity(item, name, date);
    Ok(record)
}

fn parse_cask(item: &Value) -> Result<CatalogueRecord, CodexError> {
    let obj = item
        .as_object()
        .ok_or_else(|| validation("brew cask entry is not an object"))?;
    let name = obj
        .get("token")
        .and_then(Value::as_str)
        .ok_or_else(|| validation("brew cask has no `token`"))?;
    let version = obj.get("version").and_then(Value::as_str).unwrap_or("");
    let summary = obj.get("desc").and_then(Value::as_str).unwrap_or("");
    let mut record = CatalogueRecord::new(name, version, summary);
    record.homepage = obj
        .get("homepage")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string);
    // Casks have no `license` key: data stays empty, never guessed.
    record.licence = strings_from(obj.get("license"));
    if let Some(depends_on) = obj.get("depends_on").and_then(Value::as_object) {
        let mut deps = Vec::new();
        if let Some(formulae) = depends_on.get("formula").and_then(Value::as_array) {
            deps.extend(formulae.iter().filter_map(Value::as_str));
        }
        if let Some(formula) = depends_on.get("formula").and_then(Value::as_str) {
            deps.push(formula);
        }
        record.deps = dependency_list(deps);
    }
    record.deprecated = obj
        .get("deprecated")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || obj
            .get("deprecation_date")
            .and_then(Value::as_str)
            .is_some_and(|text| !text.trim().is_empty());
    record.tags = strings_from(obj.get("aliases"));
    Ok(record)
}
