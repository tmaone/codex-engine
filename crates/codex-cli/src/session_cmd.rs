//! `codex session` — the session journal verbs (M5.7, ORD-163; §22): new, append, close, list,
//! find, show, check, reindex, preamble, export.

use std::path::{Path, PathBuf};

use codex_journal::catalog::{self, CardLite};
use codex_journal::file::read_session;
use codex_journal::preamble::{self, preamble_lines};
use codex_journal::record::Kind;
use codex_journal::writer::{SessionMeta, SessionWriter};
use codex_redact::SecretScrubber;

use crate::cli::SessionCommand;

/// Resolve the session root: `--root`, `CODEX_SESSION_DIR`, `$CODEX_STATE_DIR/sessions`,
/// `~/.local/state/codex/sessions` (§22.3).
fn session_root(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(root) = explicit {
        return root;
    }
    if let Ok(dir) = std::env::var("CODEX_SESSION_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    if let Ok(state) = std::env::var("CODEX_STATE_DIR")
        && !state.is_empty()
    {
        return PathBuf::from(state).join("sessions");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local/state/codex/sessions")
}

/// Run a `codex session` subcommand.
pub(crate) fn run(command: &SessionCommand) -> i32 {
    match command {
        SessionCommand::New { cwd, root } => {
            let root = session_root(root.clone());
            let cwd = cwd.clone().unwrap_or_else(|| {
                std::env::current_dir()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| "/".to_string())
            });
            match SessionWriter::create(&root, SessionMeta::at(cwd)) {
                Ok(writer) => {
                    println!("id={}", writer.id());
                    println!("path={}", writer.path().display());
                    0
                }
                Err(error) => fail(&error),
            }
        }
        SessionCommand::Append {
            id,
            kind,
            text,
            root,
        } => {
            let root = session_root(root.clone());
            let Some(kind) = Kind::parse(kind) else {
                return fail(&format!("unknown record kind `{kind}`"));
            };
            let Some(lite) = catalog::get(&root, id) else {
                return fail(&format!("no session matches `{id}`"));
            };
            match SessionWriter::reopen(Path::new(&lite.path)).and_then(|mut writer| {
                let record = writer.append(kind, "user", text.clone())?;
                let seq = record.seq;
                let _ = codex_journal::store::write_from_writer(&root, &writer);
                Ok(seq)
            }) {
                Ok(seq) => {
                    println!("seq={seq}");
                    0
                }
                Err(error) => fail(&error),
            }
        }
        SessionCommand::Close { id, outcome, root } => {
            let root = session_root(root.clone());
            let Some(lite) = catalog::get(&root, id) else {
                return fail(&format!("no session matches `{id}`"));
            };
            let path = PathBuf::from(&lite.path);
            match SessionWriter::reopen(&path).and_then(|writer| writer.close(outcome)) {
                Ok(card) => {
                    if let Err(error) = catalog::append_card_lite(&root, &card, &path) {
                        return fail(&error);
                    }
                    if let Err(error) = codex_journal::store::write_from_path(&root, &path) {
                        return fail(&error);
                    }
                    println!("closed {} · {}", card.id, card.summary_short);
                    0
                }
                Err(error) => fail(&error),
            }
        }
        SessionCommand::List { json, root } => {
            let root = session_root(root.clone());
            let cards = catalog::list(&root);
            if *json {
                for card in &cards {
                    if let Ok(line) = serde_json::to_string(card) {
                        println!("{line}");
                    }
                }
            } else if cards.is_empty() {
                println!("no sessions in {}", root.display());
            } else {
                for card in &cards {
                    println!("{}", card_line(card));
                }
            }
            0
        }
        SessionCommand::Find { query, json, root } => {
            let root = session_root(root.clone());
            // full text over the derived store (records + card fields); falls back to the journals
            let cards = codex_journal::store::find(&root, query);
            if *json {
                for card in &cards {
                    if let Ok(line) = serde_json::to_string(card) {
                        println!("{line}");
                    }
                }
            } else if cards.is_empty() {
                println!("no session matches `{query}`");
            } else {
                for card in &cards {
                    println!("{}", card_line(card));
                }
            }
            0
        }
        SessionCommand::Show {
            id,
            json,
            card,
            ascii,
            root,
        } => {
            let root = session_root(root.clone());
            let Some(lite) = catalog::get(&root, id) else {
                return fail(&format!("no session matches `{id}`"));
            };
            let path = PathBuf::from(&lite.path);
            let parsed = match read_session(&path) {
                Ok(parsed) => parsed,
                Err(error) => return fail(&error),
            };
            if *json {
                if *card {
                    if let Ok(line) = serde_json::to_string_pretty(&parsed.card) {
                        println!("{line}");
                    }
                } else {
                    let value = serde_json::json!({
                        "card": parsed.card,
                        "records": parsed.records,
                        "footer": parsed.footer,
                        "incomplete": parsed.incomplete(),
                        "size": parsed.size,
                    });
                    if let Ok(line) = serde_json::to_string_pretty(&value) {
                        println!("{line}");
                    }
                }
                return 0;
            }
            if *card {
                match serde_json::to_string_pretty(&parsed.card) {
                    Ok(line) => println!("{line}"),
                    Err(error) => return fail(&error.to_string()),
                }
                return 0;
            }
            let scrubber = SecretScrubber::new();
            for line in codex_client::session::session_lines(&parsed, &scrubber, 78, *ascii) {
                println!("{line}");
            }
            0
        }
        SessionCommand::Check { id, root } => {
            let root = session_root(root.clone());
            let Some(lite) = catalog::get(&root, id) else {
                return fail(&format!("no session matches `{id}`"));
            };
            let path = PathBuf::from(&lite.path);
            let parsed = match read_session(&path) {
                Ok(parsed) => parsed,
                Err(error) => return fail(&error),
            };
            let digest_ok = parsed.verify(&path).unwrap_or(false);
            println!(
                "session {} · {} · {} records · footer {} · digest {} · corrupt {} · torn_tail {} · seq_gaps {} · unknown_kinds {} · size {}",
                parsed.card.id,
                if parsed.incomplete() {
                    "incomplete"
                } else {
                    "closed"
                },
                parsed.records.len(),
                if parsed.footer.is_some() {
                    "present"
                } else {
                    "absent"
                },
                if digest_ok { "ok" } else { "not verified" },
                parsed.corrupt_at.len(),
                parsed.torn_tail,
                parsed.seq_gaps.len(),
                parsed.unknown_kinds,
                parsed.size
            );
            if parsed.footer.is_some() && !digest_ok {
                return 1;
            }
            0
        }
        SessionCommand::Reindex { root } => {
            let root = session_root(root.clone());
            match catalog::reindex(&root) {
                Ok(count) => match codex_journal::store::rebuild(&root) {
                    Ok(stored) => {
                        println!(
                            "catalog rebuilt: {count} sessions · store rebuilt: {stored} documents"
                        );
                        0
                    }
                    Err(error) => fail(&error),
                },
                Err(error) => fail(&error),
            }
        }
        SessionCommand::Preamble { cwd, verb, root } => {
            let root = session_root(root.clone());
            let cwd = cwd.clone().unwrap_or_else(|| {
                std::env::current_dir()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| "/".to_string())
            });
            let pre = preamble::preamble(&root, &cwd, verb.as_deref().unwrap_or(""));
            for line in preamble_lines(&pre) {
                println!("{line}");
            }
            0
        }
        SessionCommand::Export { id, out, root } => {
            let root = session_root(root.clone());
            let Some(lite) = catalog::get(&root, id) else {
                return fail(&format!("no session matches `{id}`"));
            };
            let path = PathBuf::from(&lite.path);
            let parsed = match read_session(&path) {
                Ok(parsed) => parsed,
                Err(error) => return fail(&error),
            };
            // an export re-applies the scrubber: a second chance to leak is not inherited (§22.6)
            let scrubber = SecretScrubber::new();
            let mut lines = Vec::new();
            match serde_json::to_string(&parsed.card) {
                Ok(card_line) => lines.push(scrubber.scrub(&card_line).text),
                Err(error) => return fail(&error.to_string()),
            }
            for record in &parsed.records {
                match serde_json::to_string(record) {
                    Ok(line) => lines.push(scrubber.scrub(&line).text),
                    Err(error) => return fail(&error.to_string()),
                }
            }
            if let Err(error) = std::fs::write(out, lines.join("\n") + "\n") {
                return fail(&error.to_string());
            }
            println!(
                "exported {} records to {}",
                parsed.records.len(),
                out.display()
            );
            0
        }
    }
}

fn fail(message: &str) -> i32 {
    eprintln!("codex session: {message}");
    1
}

fn card_line(card: &CardLite) -> String {
    format!(
        "@{} {:<24} {} · {} steps · {} · {}",
        card.id.chars().take(8).collect::<String>(),
        card.created.chars().take(16).collect::<String>(),
        card.status,
        card.steps,
        card.outcome.clone().unwrap_or_else(|| "-".to_string()),
        card.summary_short
    )
}
