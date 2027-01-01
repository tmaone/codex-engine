//! `codex type <ext|mime|path> [--json]` and the `seed@*` get-cell helper (§13.2–§13.4;
//! ORD-142/T147).

use std::collections::BTreeMap;

use codex_ground::{HostProbe, Seed, recognize};
use codex_proto::CodexError;
use serde_json::Value;

use codex_client::display::finish;

/// Map the CLI `seed@version|@built|@refreshed` spelling onto the graph's `seed.version`
/// cells; `None` for any other cell.
pub(crate) fn seed_cell_arg(cell: &str) -> Option<&'static str> {
    match cell.strip_prefix("seed@")? {
        "version" => Some("version"),
        "built" => Some("built"),
        "refreshed" => Some("refreshed"),
        _ => None,
    }
}

/// Rewrite an unquoted MIME after `type.mime.` into a quoted key so the path parser accepts the
/// slash (`type.mime.image/png` → `type.mime."image/png"`); other cells are unchanged.
pub(crate) fn normalize_get_cell(cell: &str) -> String {
    if let Some(rest) = cell.strip_prefix("type.mime.")
        && rest.contains('/')
        && !rest.contains('"')
        && !rest.contains('@')
    {
        return format!("type.mime.\"{rest}\"");
    }
    cell.to_string()
}

/// Render one `seed@version|@built|@refreshed` cell with the same envelope shape as `codex get`.
pub(crate) fn run_seed_cell(
    name: &str,
    original: &str,
    json_output: bool,
    pretty: bool,
) -> Result<String, CodexError> {
    let seed = Seed::embedded();
    let (value, type_name) = match name {
        "version" => (Value::String(seed.version().to_string()), "Str"),
        "built" => (Value::String(seed.built().to_string()), "Str"),
        "refreshed" => (
            seed.refreshed()
                .map(|text| Value::String(text.to_string()))
                .unwrap_or(Value::Null),
            if seed.refreshed().is_some() {
                "Str"
            } else {
                "Null"
            },
        ),
        other => {
            return Err(CodexError::NoFacet {
                facet: other.to_string(),
                path: Some("seed".to_string()),
                hint: Some("seed cells are version, built, refreshed".to_string()),
            });
        }
    };
    if !json_output {
        return Ok(match &value {
            Value::String(text) => format!("{text}\n"),
            _ => "null\n".to_string(),
        });
    }
    let mut facets = BTreeMap::new();
    facets.insert(name.to_string(), value.clone());
    let mut object = BTreeMap::new();
    object.insert("cell".to_string(), Value::String(original.to_string()));
    object.insert("epoch".to_string(), Value::from(0));
    object.insert(
        "facets".to_string(),
        Value::Object(facets.into_iter().collect()),
    );
    object.insert(
        "kind".to_string(),
        Value::String("configuration".to_string()),
    );
    object.insert("type".to_string(), Value::String(type_name.to_string()));
    object.insert("value".to_string(), value);
    Ok(finish(&Value::Object(object.into_iter().collect()), pretty))
}

fn looks_like_mime(text: &str) -> bool {
    let Some((left, right)) = text.split_once('/') else {
        return false;
    };
    !left.is_empty()
        && !right.is_empty()
        && !left.contains(char::is_whitespace)
        && !right.contains(char::is_whitespace)
        && left
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '+' || ch == '-')
        && right
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '+' || ch == '-')
}

fn looks_like_path(text: &str, seed: &Seed) -> bool {
    text.starts_with('/')
        || text.starts_with("./")
        || text.starts_with("../")
        || text.starts_with("~/")
        || text == "~"
        || (text.contains('/') && !looks_like_mime(text))
        || seed.filename_rule(text).is_some()
}

fn expand_tilde(text: &str) -> std::path::PathBuf {
    if (text == "~" || text.starts_with("~/"))
        && let Some(home) = std::env::var_os("HOME")
    {
        let home = std::path::PathBuf::from(home);
        return if text == "~" {
            home
        } else {
            home.join(&text[2..])
        };
    }
    std::path::PathBuf::from(text)
}

/// `codex type <ext|mime|path> [--json]`.
pub(crate) fn run(arg: &str, json_output: bool) -> Result<String, CodexError> {
    let seed = Seed::embedded();
    if looks_like_mime(arg) {
        let Some(record) = seed.record(arg) else {
            return Err(CodexError::NotFound {
                path: format!("type.mime.{arg}"),
                candidates: Vec::new(),
            });
        };
        return if json_output {
            let value = serde_json::to_value(record)
                .map_err(|error| validation(format!("cannot encode record: {error}")))?;
            Ok(finish(&value, false))
        } else {
            let value = serde_json::to_value(record)
                .map_err(|error| validation(format!("cannot encode record: {error}")))?;
            Ok(finish(&value, true))
        };
    }
    if looks_like_path(arg, seed) {
        let recognized = recognize(seed, &expand_tilde(arg), &HostProbe);
        let value = serde_json::to_value(&recognized)
            .map_err(|error| validation(format!("cannot encode recognition: {error}")))?;
        return if json_output {
            Ok(finish(&value, false))
        } else {
            let mut text = format!(
                "{} (by {}, confidence {:.2})",
                recognized.mime, recognized.by, recognized.confidence
            );
            if let Some(language) = &recognized.language {
                text.push_str(&format!(" language={language}"));
            }
            if let Some(uti) = &recognized.uti {
                text.push_str(&format!(" uti={uti}"));
            }
            if let Some(magic) = &recognized.magic {
                text.push_str(&format!(" magic={magic}"));
            }
            text.push('\n');
            for disagreement in &recognized.disagree {
                text.push_str(&format!(
                    "disagree: {} says {}\n",
                    disagreement.by, disagreement.mime
                ));
            }
            Ok(text)
        };
    }
    let candidates = seed.candidates(arg);
    let value = serde_json::to_value(candidates)
        .map_err(|error| validation(format!("cannot encode candidates: {error}")))?;
    if json_output {
        return Ok(finish(&value, false));
    }
    let mut text = String::new();
    for candidate in candidates {
        text.push_str(&candidate.mime);
        if let Some(language) = &candidate.language {
            text.push_str(&format!(" language={language}"));
        }
        text.push_str(&format!(
            " confidence={:.2} sources={}\n",
            candidate.confidence,
            candidate.sources.join(",")
        ));
    }
    if text.is_empty() {
        text.push_str("no candidates\n");
    }
    Ok(text)
}

fn validation(message: impl Into<String>) -> CodexError {
    use codex_proto::{ErrorCode, ErrorPayload};
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}
