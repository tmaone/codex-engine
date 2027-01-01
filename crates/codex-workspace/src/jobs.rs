//! The jobs sheet (§21.11): the rows come from `codex-client`'s jobs read model (the job store's
//! files, parsed tolerantly); this module holds the sheet lines the view draws.

pub use codex_client::jobs::{JobRow, rows as job_rows};

/// The jobs sheet lines: a header and one line per job (or a placeholder when empty).
pub fn sheet_lines(rows: &[JobRow]) -> Vec<String> {
    let mut lines = vec!["jobs · status · last run · next run".to_string()];
    if rows.is_empty() {
        lines.push("no jobs".to_string());
        return lines;
    }
    for row in rows {
        lines.push(row.line());
    }
    lines
}
