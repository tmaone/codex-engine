//! The session view (§22; §21.15): a session file rendered as echo blocks, and the find modal's
//! fourth section (sessions) built from the catalog's cards.

use codex_journal::card::CARD_BYTES;
use codex_journal::echo::{EchoGlyphs, EchoInput, EchoMode, GutterTime, render_echo};
use codex_journal::file::SessionFile;
use codex_journal::record::{Kind, Record};
use codex_redact::SecretScrubber;

use crate::find::{FindItem, Section};
use crate::glyphs::fold_ascii;

/// Turn a session's records into echo blocks: a `prompt` opens a block, the following `eval`/
/// `output` rows become its output, and the next prompt (or the end) closes it.
pub fn session_lines(
    file: &SessionFile,
    scrubber: &SecretScrubber,
    width: usize,
    ascii: bool,
) -> Vec<String> {
    let glyphs = if ascii {
        EchoGlyphs::Ascii
    } else {
        EchoGlyphs::Unicode
    };
    let sep = if ascii { " | " } else { " · " };
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "card{sep}{}{sep}{}{sep}{} steps{sep}{}",
        file.card.id.chars().take(12).collect::<String>(),
        file.card.status,
        file.card.counts.steps,
        file.card.summary_short
    ));
    if file.footer.is_none() {
        lines.push("no footer: incomplete session (readable prefix)".to_string());
    }
    if !file.card.tags.is_empty() {
        lines.push(format!("tags{sep}{}", file.card.tags.join(" ")));
    }
    let mut open: Option<EchoInput> = None;
    let flush = |block: &mut Option<EchoInput>, lines: &mut Vec<String>| {
        if let Some(input) = block.take() {
            let rendered = render_echo(scrubber, &input);
            lines.extend(rendered.lines);
        }
    };
    for record in &file.records {
        match record.kind {
            Kind::Prompt => {
                flush(&mut open, &mut lines);
                let mut input = EchoInput::compact(
                    record.seq,
                    time_of(&record.ts).as_str(),
                    record.cwd.as_deref().unwrap_or("/"),
                    record.text.as_deref().unwrap_or(""),
                );
                input.mode = EchoMode::Compact;
                input.gutter = GutterTime::Duration;
                input.width = width;
                input.max_rows = 8;
                input.glyphs = glyphs;
                open = Some(input);
            }
            Kind::Eval | Kind::Output | Kind::Commit | Kind::Plan | Kind::Note | Kind::Error => {
                if let Some(input) = open.as_mut() {
                    if let Some(text) = &record.text {
                        let sep = if ascii { " | " } else { " · " };
                        input
                            .output
                            .push(format!("{}{sep}{}", record.kind.as_str(), text));
                    }
                    if record.kind == Kind::Error {
                        input.exit = Some(1);
                    }
                    if let Some(dur) = record.dur_ms {
                        input.dur_ms = dur;
                    }
                } else {
                    lines.push(format!(
                        "  {} #{} {}",
                        record.kind.as_str(),
                        record.seq,
                        record.text.clone().unwrap_or_default()
                    ));
                }
            }
            _ => {}
        }
    }
    flush(&mut open, &mut lines);
    if ascii {
        for line in lines.iter_mut().take(3) {
            *line = fold_ascii(line);
        }
    }
    // the records that carry no prompt block (notes, annotate) are shown as plain rows
    for record in &file.records {
        if matches!(record.kind, Kind::Annotate)
            && let Some(text) = &record.text
        {
            lines.push(format!("note #{} {text}", record.seq));
        }
    }
    lines
}

fn time_of(ts: &str) -> String {
    // `2026-12-31T12:04:31.412Z` → `12:04:31`
    match ts.split_once('T') {
        Some((_, rest)) => rest.chars().take(8).collect(),
        None => ts.chars().take(8).collect(),
    }
}

/// The find modal's fourth section: one row per session card (`@<id> · <summary>`), the dot
/// target `session.<id>`, the haystack carrying id, cwd, tags, topics, summary and outcome.
pub fn session_find_items(cards: &[codex_journal::CardLite]) -> Vec<FindItem> {
    cards
        .iter()
        .map(|card| {
            let title = format!(
                "@{} · {}",
                card.id.chars().take(8).collect::<String>(),
                card.summary_short
            );
            let detail = format!(
                "{} · {} · {} steps",
                card.created.chars().take(16).collect::<String>(),
                card.cwd,
                card.steps
            );
            let dot = format!("session.{}", card.id);
            FindItem::new(Section::Sessions, &title, &detail, &dot).with_haystack(&card.haystack())
        })
        .collect()
}

/// The card slot size re-exported for callers that read a session's card alone.
pub const CARD_SLOT: usize = CARD_BYTES;

/// Read only the card of a session file (the first 8 KiB) — the preamble-first contract.
pub fn card_only(path: &std::path::Path) -> Result<codex_journal::Card, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    if bytes.len() < CARD_BYTES {
        return Err(format!("{}: shorter than the card slot", path.display()));
    }
    codex_journal::Card::parse(&bytes[..CARD_BYTES])
}

/// A record's outcome as an echo exit code stand-in.
pub fn record_failed(record: &Record) -> bool {
    record.kind == Kind::Error
        || record
            .outcome
            .as_deref()
            .is_some_and(|outcome| outcome == "error" || outcome == "refused")
}
