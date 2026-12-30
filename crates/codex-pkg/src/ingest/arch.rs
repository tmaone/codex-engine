//! Arch sync-db `desc` ingest (§13.5; M8.0-DoR D5).
//!
//! A sync db is a tar.gz of `<pkg>/desc` entries; a single `desc` file is a sequence of
//! `%FIELD%` blocks. Concatenated records are split at `%FILENAME%` (or the next `%NAME%`
//! when a fixture has no FILENAME).

use std::io::Read;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use flate2::read::GzDecoder;

use super::{dedupe, dependency_list};
use crate::record::CatalogueRecord;

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

/// Parse Arch `desc` text (one or more records) into catalogue records.
pub fn parse(text: &str) -> Result<Vec<CatalogueRecord>, CodexError> {
    let records = split_records(text);
    let mut out = Vec::new();
    for record in records {
        let fields = record_fields(&record);
        let name = field(&fields, "NAME")
            .or_else(|| field(&fields, "PKGNAME"))
            .or_else(|| field(&fields, "BASE"));
        let Some(name) = name else {
            continue;
        };
        let version = field(&fields, "VERSION").unwrap_or_default();
        let desc_lines = field_values(&fields, "DESC");
        let summary = desc_lines.first().cloned().unwrap_or_default();
        let description = if desc_lines.len() > 1 {
            Some(desc_lines[1..].join("\n"))
        } else {
            None
        };
        let mut item = CatalogueRecord::new(name, version, summary);
        item.description = description.filter(|value| !value.trim().is_empty());
        item.homepage = field(&fields, "URL");
        item.licence = dedupe(field_values(&fields, "LICENSE"));
        let deps: Vec<String> = field_values(&fields, "DEPENDS");
        item.deps = dependency_list(deps.iter().map(String::as_str));
        item.tags = dedupe(field_values(&fields, "GROUPS"));
        out.push(item);
    }
    Ok(out)
}

/// Parse an Arch `.db` tar.gz (`<pkg>/desc` members) into catalogue records.
pub fn parse_sync_db(bytes: &[u8]) -> Result<Vec<CatalogueRecord>, CodexError> {
    let mut decoder = GzDecoder::new(bytes);
    let mut tar = Vec::new();
    decoder
        .read_to_end(&mut tar)
        .map_err(|error| validation(format!("arch sync db gzip: {error}")))?;
    let mut descs = Vec::new();
    for entry in tar_entries(&tar)? {
        if entry.name.ends_with("/desc") || entry.name == "desc" {
            let text = std::str::from_utf8(&entry.data)
                .map_err(|error| validation(format!("arch desc is not UTF-8: {error}")))?;
            descs.push(text.to_string());
        }
    }
    let mut records = Vec::new();
    for desc in descs {
        records.extend(parse(&desc)?);
    }
    Ok(records)
}

struct TarEntry {
    name: String,
    data: Vec<u8>,
}

fn tar_entries(bytes: &[u8]) -> Result<Vec<TarEntry>, CodexError> {
    let mut entries = Vec::new();
    let mut offset = 0usize;
    while offset + 512 <= bytes.len() {
        let header = &bytes[offset..offset + 512];
        if header.iter().all(|byte| *byte == 0) {
            break;
        }
        let name_end = header[..100]
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(100);
        let name = String::from_utf8_lossy(&header[..name_end]).into_owned();
        let size_text = String::from_utf8_lossy(&header[124..136]);
        let size_text = size_text.trim_matches(|ch: char| ch == '\0' || ch.is_whitespace());
        let size = usize::from_str_radix(size_text, 8)
            .map_err(|error| validation(format!("arch tar size `{size_text}`: {error}")))?;
        let typeflag = header[156];
        let data_start = offset + 512;
        let data_end = data_start
            .checked_add(size)
            .ok_or_else(|| validation("arch tar entry size overflow"))?;
        if data_end > bytes.len() {
            return Err(validation("truncated arch sync db tar entry"));
        }
        if typeflag == b'0' || typeflag == 0 {
            entries.push(TarEntry {
                name,
                data: bytes[data_start..data_end].to_vec(),
            });
        }
        let padded = size.div_ceil(512) * 512;
        offset = data_start
            .checked_add(padded)
            .ok_or_else(|| validation("arch tar offset overflow"))?;
    }
    Ok(entries)
}

fn split_records(text: &str) -> Vec<String> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut records = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    let mut has_name = false;
    for line in normalized.lines() {
        let trimmed = line.trim();
        let is_header = trimmed.len() >= 3
            && trimmed.starts_with('%')
            && trimmed.ends_with('%')
            && trimmed[1..trimmed.len() - 1]
                .chars()
                .all(|ch| ch.is_ascii_uppercase() || ch == '_');
        if is_header {
            let key = &trimmed[1..trimmed.len() - 1];
            let starts_record =
                (key == "FILENAME" && !current.is_empty()) || (key == "NAME" && has_name);
            if starts_record {
                records.push(current.join("\n").trim().to_string());
                current.clear();
                has_name = false;
            }
            if key == "NAME" {
                has_name = true;
            }
        }
        if !current.is_empty() || is_header {
            current.push(line);
        }
    }
    if !current.is_empty() {
        let record = current.join("\n").trim().to_string();
        if !record.is_empty() {
            records.push(record);
        }
    }
    records
}

fn record_fields(record: &str) -> Vec<(String, Vec<String>)> {
    let mut fields: Vec<(String, Vec<String>)> = Vec::new();
    for line in record.lines() {
        let trimmed = line.trim();
        if trimmed.len() >= 3
            && trimmed.starts_with('%')
            && trimmed.ends_with('%')
            && trimmed[1..trimmed.len() - 1]
                .chars()
                .all(|ch| ch.is_ascii_uppercase() || ch == '_')
        {
            fields.push((trimmed[1..trimmed.len() - 1].to_string(), Vec::new()));
        } else if !trimmed.is_empty()
            && let Some((_, values)) = fields.last_mut()
        {
            values.push(trimmed.to_string());
        }
    }
    fields
}

fn field_values(fields: &[(String, Vec<String>)], key: &str) -> Vec<String> {
    fields
        .iter()
        .find(|(field, _)| field == key)
        .map(|(_, values)| values.clone())
        .unwrap_or_default()
}

fn field(fields: &[(String, Vec<String>)], key: &str) -> Option<String> {
    field_values(fields, key).into_iter().next()
}
