//! `codex recall <query> [--json] [--limit N] [--route auto|fuzzy|lexical]` (T123).
//!
//! Human table columns: `#`, `match`, `cell_path`, `value` (preview cap 80), `source`.
//! `--json` prints the §25.1 cards array (`match`, `more` when present). Exit 0 with results;
//! no results prints nothing on stdout plus one `no matches` line on stderr (exit 0); errors
//! follow `CODE: message` and exit 1. `--route semantic` is `E_VALIDATION` ("semantic route is
//! not enabled", M3).

use std::io::Write;

use codex_index::{Card, IndexLayout, RecallOptions, RecallRoute, recall};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use crate::cli::RecallRouteArg;

/// Run `codex recall`.
pub(crate) fn run(
    query: &str,
    json: bool,
    limit: usize,
    route: RecallRouteArg,
) -> Result<String, CodexError> {
    let route = match route {
        RecallRouteArg::Auto => RecallRoute::Auto,
        RecallRouteArg::Fuzzy => RecallRoute::Fuzzy,
        RecallRouteArg::Lexical => RecallRoute::Lexical,
        RecallRouteArg::Semantic => {
            return Err(CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                "semantic route is not enabled (M3)",
            )));
        }
    };
    let layout = IndexLayout::require_from_env()?;
    let options = RecallOptions { limit, route };
    let result = recall(&layout, query, options)?;
    if result.cards.is_empty() {
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "no matches");
        return Ok(String::new());
    }
    if json {
        let mut out = serde_json::to_string(&result.cards).map_err(|error| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot serialise the recall cards: {error}"),
            ))
        })?;
        out.push('\n');
        return Ok(out);
    }
    Ok(render_table(&result.cards))
}

fn render_table(cards: &[Card]) -> String {
    let rows: Vec<[String; 5]> = cards
        .iter()
        .map(|card| {
            [
                card.rank.to_string(),
                card.match_kind.as_str().to_string(),
                card.cell_path.clone(),
                card.value_preview.clone(),
                card.source.clone(),
            ]
        })
        .collect();
    let headers = ["#", "match", "cell_path", "value", "source"];
    let mut widths = [0usize; 5];
    for (index, header) in headers.iter().enumerate() {
        widths[index] = header.chars().count();
    }
    for row in &rows {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(cell.chars().count());
        }
    }
    let mut out = String::new();
    let mut push_row = |cells: [&str; 5]| {
        let mut line = String::new();
        for (index, cell) in cells.iter().enumerate() {
            if index > 0 {
                line.push_str("  ");
            }
            line.push_str(cell);
            if index + 1 < 5 {
                let pad = widths[index].saturating_sub(cell.chars().count());
                line.extend(std::iter::repeat_n(' ', pad));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    };
    push_row(headers);
    for row in &rows {
        push_row([&row[0], &row[1], &row[2], &row[3], &row[4]]);
    }
    out
}
