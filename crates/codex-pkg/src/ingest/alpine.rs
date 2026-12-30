//! Alpine `APKINDEX` ingest (§13.5; M8.0-DoR D5). No popularity signal exists in the index.

use codex_proto::CodexError;

use super::{dedupe, dependency_list};
use crate::record::CatalogueRecord;

/// Parse Alpine `APKINDEX` (and the same-shaped `installed` db) into catalogue records.
pub fn parse(text: &str) -> Result<Vec<CatalogueRecord>, CodexError> {
    let mut records = Vec::new();
    for stanza in text.replace("\r\n", "\n").split("\n\n") {
        let stanza = stanza.trim();
        if stanza.is_empty() {
            continue;
        }
        let mut fields = Vec::new();
        for line in stanza.lines() {
            if let Some((key, value)) = line.split_once(':') {
                fields.push((key.trim(), value.trim()));
            }
        }
        let get = |key: &str| -> Option<&str> {
            fields
                .iter()
                .find(|(field, _)| *field == key)
                .map(|(_, value)| *value)
        };
        let Some(name) = get("P") else {
            continue;
        };
        let version = get("V").unwrap_or("");
        let summary = get("T").unwrap_or("");
        let mut record = CatalogueRecord::new(name, version, summary);
        record.homepage = get("U")
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        record.licence = get("L")
            .map(|value| value.split_whitespace().map(str::to_string).collect())
            .unwrap_or_default();
        record.licence = dedupe(record.licence);
        record.deps = get("D")
            .map(|value| {
                let tokens: Vec<&str> = value.split_whitespace().collect();
                dependency_list(tokens)
            })
            .unwrap_or_default();
        record.tags = get("o")
            .filter(|origin| !origin.trim().is_empty())
            .map(|origin| vec![origin.to_string()])
            .unwrap_or_default();
        records.push(record);
    }
    Ok(records)
}
