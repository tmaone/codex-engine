//! Debian `Packages` ingest (§13.5; M8.0-DoR D5). No licence field exists in the index.

use codex_proto::CodexError;

use super::dependency_list;
use crate::record::CatalogueRecord;

/// Parse Debian `Packages` stanzas (uncompressed text) into catalogue records.
pub fn parse(text: &str) -> Result<Vec<CatalogueRecord>, CodexError> {
    let stanzas = parse_stanzas(text);
    let mut records = Vec::new();
    for fields in stanzas {
        let Some(package) = first_value(&fields, "Package") else {
            continue;
        };
        let version = first_value(&fields, "Version").unwrap_or_default();
        let description_lines = values(&fields, "Description");
        let summary = description_lines.first().cloned().unwrap_or_default();
        let description = if description_lines.len() > 1 {
            Some(description_lines[1..].join("\n"))
        } else {
            None
        };
        let mut record = CatalogueRecord::new(package, version, summary);
        record.description = description.filter(|value| !value.trim().is_empty());
        record.homepage = first_value(&fields, "Homepage");
        // The Debian index carries no licence field: [] is data, never a guess.
        record.licence = Vec::new();
        record.deps = match values(&fields, "Depends").first() {
            Some(depends) => parse_depends(depends),
            None => Vec::new(),
        };
        record.tags = first_value(&fields, "Section")
            .map(|section| vec![section])
            .unwrap_or_default();
        records.push(record);
    }
    Ok(records)
}

fn parse_stanzas(text: &str) -> Vec<Vec<(String, Vec<String>)>> {
    let mut stanzas = Vec::new();
    let mut fields: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !fields.is_empty() {
                stanzas.push(std::mem::take(&mut fields));
            }
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some((_, values)) = fields.last_mut() {
                values.push(line.trim().to_string());
            }
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim().to_string();
            let value = value.trim();
            fields.push((
                key,
                if value.is_empty() {
                    Vec::new()
                } else {
                    vec![value.to_string()]
                },
            ));
        } else if fields.is_empty() {
            return Vec::new();
        }
    }
    if !fields.is_empty() {
        stanzas.push(fields);
    }
    stanzas
}

fn values<'a>(fields: &'a [(String, Vec<String>)], key: &str) -> &'a [String] {
    fields
        .iter()
        .find(|(field, _)| field == key)
        .map(|(_, values)| values.as_slice())
        .unwrap_or(&[])
}

fn first_value(fields: &[(String, Vec<String>)], key: &str) -> Option<String> {
    values(fields, key)
        .first()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn parse_depends(value: &str) -> Vec<String> {
    let mut names = Vec::new();
    for clause in value.split(',') {
        let first = clause.split('|').next().unwrap_or("").trim();
        if first.is_empty() {
            continue;
        }
        names.push(first);
    }
    dependency_list(names.iter().copied())
}
