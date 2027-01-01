//! `codex recall <query> [--json] [--limit N] [--route auto|fuzzy|lexical] [--mode auto|lexical|hybrid|semantic]`
//! (T123; hybrid T144).
//!
//! Human table columns: `#`, `match`, `cell_path`, `value` (preview cap 80), `source`.
//! `--json` prints the §25.1 cards array (`match`, `more` when present) for the legacy route;
//! with `--mode`, or when the router sends a description query to the hybrid tier, `--json`
//! prints one object: `query`, `class`, `mode`, `requested`, `degraded`, `route_used`, `total`,
//! `results[]` (each a card plus `provenance` and `rrf`). Exit 0 with results; no results prints
//! nothing on stdout plus one `no matches` line on stderr (exit 0); errors follow `CODE: message`
//! and exit 1. `--route semantic` stays `E_VALIDATION` (the route flag is the M2 eval override;
//! the dense tier is reached through `--mode`).

use std::io::Write;

use codex_index::hybrid::{
    ChosenMode, HybridResult, RecallMode, hybrid_recall, route as route_query,
};
use codex_index::{Card, IndexLayout, RecallOptions, RecallRoute, recall};
use codex_models::{ModelRuntime, TinyEmbedder};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use codex_client::cli::{RecallModeArg, RecallRouteArg};

/// Run `codex recall`.
pub(crate) fn run(
    query: &str,
    json: bool,
    limit: usize,
    route: RecallRouteArg,
    mode: Option<RecallModeArg>,
) -> Result<String, CodexError> {
    let layout = IndexLayout::require_from_env()?;
    if let Some(mode) = mode {
        let mode = match mode {
            RecallModeArg::Auto => RecallMode::Auto,
            RecallModeArg::Lexical => RecallMode::Lexical,
            RecallModeArg::Hybrid => RecallMode::Hybrid,
            RecallModeArg::Semantic => RecallMode::Semantic,
        };
        return run_mode(&layout, query, json, limit, mode, true);
    }
    // no --mode: the router decides. A description query (natural_language class) goes to the
    // hybrid tier; every other class keeps the legacy M2 route below, byte for byte.
    if matches!(route, RecallRouteArg::Auto)
        && let Ok((_, chosen)) = route_query(&layout, query)
        && chosen == ChosenMode::Hybrid
    {
        return run_mode(&layout, query, json, limit, RecallMode::Auto, false);
    }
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

/// The hermetic embedder switch: `CODEX_EMBED_TINY=1` (or `true`) selects the `TinyEmbedder` for
/// the dense half — the env counterpart of `--tiny` on the semantic verbs, so tests and CI can
/// exercise the fusion without a model file. Unset: the ONNX embedder from the model directory.
fn runtime_override() -> Option<Box<dyn ModelRuntime>> {
    match std::env::var("CODEX_EMBED_TINY") {
        Ok(value) if value == "1" || value.eq_ignore_ascii_case("true") => {
            Some(Box::new(TinyEmbedder::new()))
        }
        _ => None,
    }
}

/// The hybrid / explicit-mode answer: one JSON object, or the same table the lexical path prints
/// (a degraded dense half adds one `degraded: semantic` line on stderr).
fn run_mode(
    layout: &IndexLayout,
    query: &str,
    json: bool,
    limit: usize,
    mode: RecallMode,
    explicit: bool,
) -> Result<String, CodexError> {
    let runtime = runtime_override();
    let result: HybridResult = hybrid_recall(layout, query, mode, limit, runtime.as_deref())?;
    if json {
        // `--mode` asks for the hybrid response object; without it the router's hybrid answer
        // keeps the legacy `--json` shape (the §25.1 cards array)
        let mut out = if explicit {
            serde_json::to_string(&result).map_err(|error| {
                CodexError::Coded(ErrorPayload::new(
                    ErrorCode::Validation,
                    format!("cannot serialise the hybrid recall result: {error}"),
                ))
            })?
        } else {
            let cards: Vec<Card> = result.results.iter().map(|row| row.card.clone()).collect();
            serde_json::to_string(&cards).map_err(|error| {
                CodexError::Coded(ErrorPayload::new(
                    ErrorCode::Validation,
                    format!("cannot serialise the recall cards: {error}"),
                ))
            })?
        };
        out.push('\n');
        return Ok(out);
    }
    if explicit && let Some(reason) = &result.degraded_reason {
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "degraded: semantic ({reason})");
    }
    if result.results.is_empty() {
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "no matches");
        return Ok(String::new());
    }
    let cards: Vec<Card> = result.results.iter().map(|row| row.card.clone()).collect();
    Ok(render_table(&cards))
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
