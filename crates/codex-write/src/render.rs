//! The `--dry-run` renderings of a [`WritePlan`]: [`render_plan`] (text) and the sorted-key JSON
//! (`WritePlan::to_json`). Both are pinned by goldens in `tests/gate.rs`.

use std::collections::BTreeMap;

use codex_formats::Warning;
use serde_json::Value;

use crate::Op;
use crate::gate::WritePlan;

/// The dry-run text for a plan:
///
/// ```text
/// dry-run: set shell.fish.config.paths on /abs/config.fish (fish)
///   anchor: fish_set_values at line 9, col 1
///   - set -gx PATH /usr/local/bin /usr/bin /bin
///   + set -gx PATH /usr/local/bin /opt/bin /bin
///   warnings:
///     - multi-writer: PATH is also written at line 8, col 1
///   base blake3: <16 hex>  result blake3: <16 hex>  bytes 1234 -> 1256
///   nothing written (dry-run)
/// ```
///
/// The `-`/`+` lines are the old line(s) overlapping the anchored byte range and the same line(s)
/// with the replacement spliced in. The anchor position is the `line, col` of the first
/// non-whitespace byte on the line where the anchored range starts.
pub fn render_plan(plan: &WritePlan) -> String {
    let mut out = String::new();
    let (line, col) = anchor_position(&plan.old_bytes, plan.range.start);
    out.push_str(&format!(
        "dry-run: {} {} on {} ({})\n",
        op_verb(plan.op),
        plan.cell,
        plan.file.display(),
        plan.adapter
    ));
    out.push_str(&format!(
        "  anchor: {} at line {line}, col {col}\n",
        plan.patch.anchor.kind.as_str()
    ));
    let (old_lines, new_lines) = segment_lines(plan);
    if old_lines.is_empty() && new_lines.is_empty() {
        out.push_str("  (no change)\n");
    } else {
        for old_line in &old_lines {
            out.push_str(&format!("  - {old_line}\n"));
        }
        for new_line in &new_lines {
            out.push_str(&format!("  + {new_line}\n"));
        }
    }
    if !plan.warnings.is_empty() {
        out.push_str("  warnings:\n");
        for warning in &plan.warnings {
            out.push_str(&format!(
                "    - {}\n",
                warning_message(warning, &plan.patch.anchor.selector)
            ));
        }
    }
    out.push_str(&format!(
        "  base blake3: {}  result blake3: {}  bytes {} -> {}\n",
        short_hex(&plan.old_bytes_hash),
        short_hex(&plan.new_bytes_hash),
        plan.old_bytes.len(),
        plan.new_bytes.len()
    ));
    out.push_str("  nothing written (dry-run)\n");
    out
}

/// The dry-run JSON (sorted keys, two-space pretty, trailing newline):
///
/// `{adapter, anchor: {kind, selector}, base_hash, cell, file, new_bytes, old_bytes, replacement,
/// result_hash, status, warnings: [{kind, message}]}` — hashes in full 64-hex, byte counts as
/// integers.
pub(crate) fn plan_json(plan: &WritePlan) -> String {
    let mut anchor = BTreeMap::new();
    anchor.insert(
        "kind".to_string(),
        Value::String(plan.patch.anchor.kind.as_str().to_string()),
    );
    anchor.insert(
        "selector".to_string(),
        Value::String(plan.patch.anchor.selector.clone()),
    );
    let warnings: Vec<Value> = plan
        .warnings
        .iter()
        .map(|warning| {
            let mut entry = BTreeMap::new();
            entry.insert(
                "kind".to_string(),
                Value::String(warning_kind(warning).to_string()),
            );
            entry.insert(
                "message".to_string(),
                Value::String(warning_message(warning, &plan.patch.anchor.selector)),
            );
            Value::Object(entry.into_iter().collect())
        })
        .collect();
    let mut map = BTreeMap::new();
    map.insert(
        "adapter".to_string(),
        Value::String(plan.adapter.to_string()),
    );
    map.insert(
        "anchor".to_string(),
        Value::Object(anchor.into_iter().collect()),
    );
    map.insert(
        "base_hash".to_string(),
        Value::String(full_hex(&plan.old_bytes_hash)),
    );
    map.insert("cell".to_string(), Value::String(plan.cell.clone()));
    map.insert(
        "file".to_string(),
        Value::String(plan.file.display().to_string()),
    );
    map.insert(
        "new_bytes".to_string(),
        Value::Number(plan.new_bytes.len().into()),
    );
    map.insert(
        "old_bytes".to_string(),
        Value::Number(plan.old_bytes.len().into()),
    );
    map.insert(
        "replacement".to_string(),
        Value::String(plan.patch.replacement.clone()),
    );
    map.insert(
        "result_hash".to_string(),
        Value::String(full_hex(&plan.new_bytes_hash)),
    );
    map.insert("status".to_string(), Value::String("dry-run".to_string()));
    map.insert("warnings".to_string(), Value::Array(warnings));
    let mut text = serde_json::to_string_pretty(&map).unwrap_or_else(|_| "{}".to_string());
    text.push('\n');
    text
}

fn op_verb(op: Op) -> &'static str {
    match op {
        Op::Set => "set",
        Op::SetAppend => "append",
        Op::SetRemove => "remove",
        Op::Rollback => "rollback",
    }
}

fn warning_kind(warning: &Warning) -> &'static str {
    match warning {
        Warning::MultiWriter { .. } => "multi-writer",
        Warning::NoOp { .. } => "no-op",
        _ => "warning",
    }
}

fn warning_message(warning: &Warning, selector: &str) -> String {
    match warning {
        Warning::MultiWriter { others } => {
            format!(
                "multi-writer: {selector} is also written at {}",
                others.join(", ")
            )
        }
        Warning::NoOp { reason } => format!("no-op: {reason}"),
        other => other.to_string(),
    }
}

/// The anchor position for the dry-run header: the line of `offset` and the column of the first
/// non-whitespace byte on that line (both 1-based).
fn anchor_position(old: &[u8], offset: usize) -> (u32, u32) {
    let text = String::from_utf8_lossy(old);
    let clamped = offset.min(text.len());
    let mut start = clamped;
    while start > 0 && !text.is_char_boundary(start) {
        start -= 1;
    }
    let (line, _) = codex_proto::span::line_col(&text, start);
    let bytes = text.as_bytes();
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[line_start..]
        .find('\n')
        .map(|i| line_start + i)
        .unwrap_or(bytes.len());
    let line_text = &text[line_start..line_end];
    let indent = line_text.chars().take_while(|c| c.is_whitespace()).count();
    (line, indent as u32 + 1)
}

/// The old lines overlapping the anchored range and the new lines of the same span with the
/// replacement spliced in.
fn segment_lines(plan: &WritePlan) -> (Vec<String>, Vec<String>) {
    let text = String::from_utf8_lossy(&plan.old_bytes);
    let bytes = text.as_bytes();
    let start = plan.range.start.min(bytes.len());
    let end = plan.range.end.min(bytes.len()).max(start);
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[end..]
        .find('\n')
        .map(|i| end + i)
        .unwrap_or(bytes.len());
    let old_segment = &text[line_start..line_end];
    let before = &text[line_start..start];
    let after = &text[end..line_end];
    let new_segment = format!("{before}{}{after}", plan.patch.replacement);
    (split_lines(old_segment), split_lines(&new_segment))
}

fn split_lines(segment: &str) -> Vec<String> {
    if segment.is_empty() {
        return Vec::new();
    }
    let trimmed = segment.strip_suffix('\n').unwrap_or(segment);
    trimmed
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
        .collect()
}

/// The first 16 hex digits of a hash (the §17.3 display prefix).
fn short_hex(hash: &[u8; 32]) -> String {
    full_hex(hash).chars().take(16).collect()
}

fn full_hex(hash: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in hash {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_position_counts_the_first_non_whitespace_column() {
        assert_eq!(anchor_position(b"set -gx A 1\n", 9), (1, 1));
        assert_eq!(anchor_position(b"  set -gx A 1\n", 12), (1, 3));
        assert_eq!(anchor_position(b"a\nset -gx B 2\n", 12), (2, 1));
        assert_eq!(anchor_position(b"", 0), (1, 1));
    }

    #[test]
    fn hex_prefixes() {
        let hash = [0x0f_u8; 32];
        assert_eq!(short_hex(&hash), "0f0f0f0f0f0f0f0f");
        assert_eq!(full_hex(&hash).len(), 64);
    }
}
