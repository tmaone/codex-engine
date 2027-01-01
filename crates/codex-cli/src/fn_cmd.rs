//! `codex fn list [--json]` — list the mounted functions in the config tree (T113, §8.13).
//!
//! Decisions (ORD-113 RESULT): the table has a header row and columns `name  params  source
//! desc`, rows sorted by name; an empty registry prints `no mounted functions` and exits 0; a
//! skipped bad file prints `warning: skipped <path>: <message>` on stderr while the command
//! still exits 0 listing the valid functions; exit 1 only when the config home cannot be
//! resolved, exit 2 for clap usage errors.

use std::io::Write;

use codex_lang::{FnNode, FnRegistry};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

/// Run `codex fn list`; returns stdout text (stderr diagnostics are written directly).
pub(crate) fn run_list(json: bool) -> Result<String, CodexError> {
    let Some(home) =
        codex_proto::home::config_root(&codex_proto::home::env_lookup).map(|resolved| resolved.dir)
    else {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            "cannot locate the codex config home (CODEX_HOME or HOME)",
        )));
    };
    let registry = FnRegistry::load(&home);
    if !registry.diagnostics().is_empty() {
        let mut stderr = std::io::stderr().lock();
        for diagnostic in registry.diagnostics() {
            let _ = writeln!(
                stderr,
                "warning: skipped {}: {}",
                diagnostic.file.display(),
                diagnostic.message
            );
        }
    }
    let nodes = registry.nodes();
    if nodes.is_empty() {
        return Ok("no mounted functions\n".to_string());
    }
    if json {
        let mut out = serde_json::to_string(&nodes).map_err(|error| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot serialise the fn list: {error}"),
            ))
        })?;
        out.push('\n');
        return Ok(out);
    }
    Ok(render_table(&nodes))
}

fn params_column(node: &FnNode) -> String {
    if node.switches.is_empty() {
        return String::new();
    }
    node.switches
        .iter()
        .map(|switch| {
            let mut item = format!("{}: {}", switch.name, switch.ty);
            if switch.default {
                item.push_str(" = …");
            }
            item
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn render_table(nodes: &[&FnNode]) -> String {
    let rows: Vec<[String; 4]> = nodes
        .iter()
        .map(|node| {
            [
                node.name().to_string(),
                params_column(node),
                node.source.clone(),
                node.desc.clone(),
            ]
        })
        .collect();
    let headers = ["name", "params", "source", "desc"];
    let mut widths = [0usize; 4];
    for (index, header) in headers.iter().enumerate() {
        widths[index] = header.len();
    }
    for row in &rows {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(cell.len());
        }
    }
    let mut out = String::new();
    let mut push_row = |cells: [&str; 4]| {
        let mut line = String::new();
        for (index, cell) in cells.iter().enumerate() {
            if index > 0 {
                line.push_str("  ");
            }
            line.push_str(cell);
            if index + 1 < 4 {
                let pad = widths[index].saturating_sub(cell.len());
                line.extend(std::iter::repeat_n(' ', pad));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    };
    push_row(headers);
    for row in &rows {
        push_row([&row[0], &row[1], &row[2], &row[3]]);
    }
    out
}
