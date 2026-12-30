//! Verification (§15.6): postconditions evaluated against the graph or the authority — a Photos
//! library's own count from `Photos.sqlite`, never a directory listing.

use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use crate::enumerate::count_files;
use crate::model::Postcondition;
use crate::plan::Plan;

/// The outcome of one postcondition check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckOutcome {
    /// The check as described.
    pub check: String,
    /// Whether it holds.
    pub ok: bool,
    /// The observed detail (`count(~/Pictures/archive) = 3 (expected 3)`).
    pub detail: String,
}

/// The verification result of a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verification {
    /// One outcome per postcondition.
    pub checks: Vec<CheckOutcome>,
    /// Whether every check passed.
    pub ok: bool,
}

/// The Photos library count from the library's own database (`ZASSET`).
pub fn photos_library_count(library: &Path) -> Result<i64, CodexError> {
    let output = Command::new("sqlite3")
        .arg(library)
        .arg("SELECT COUNT(*) FROM ZASSET;")
        .output()
        .map_err(|error| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("cannot query the photos library: {error}"),
            ))
        })?;
    if !output.status.success() {
        return Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            format!(
                "photos library query failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        )));
    }
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<i64>()
        .map_err(|error| {
            CodexError::Coded(ErrorPayload::new(
                ErrorCode::Validation,
                format!("photos library count is not a number: {error}"),
            ))
        })
}

/// Evaluate one postcondition.
pub fn evaluate(postcondition: &Postcondition) -> CheckOutcome {
    let check = postcondition.describe();
    match postcondition {
        Postcondition::CountDelta { path, from, delta } => {
            let observed = count_files(Path::new(path));
            let expected = from + delta;
            CheckOutcome {
                check,
                ok: observed == expected,
                detail: format!("count({path}) = {observed} (expected {expected})"),
            }
        }
        Postcondition::Gone { paths } => {
            let left: Vec<&String> = paths
                .iter()
                .filter(|path| Path::new(path.as_str()).exists())
                .collect();
            CheckOutcome {
                check,
                ok: left.is_empty(),
                detail: if left.is_empty() {
                    format!("{} source file(s) gone", paths.len())
                } else {
                    format!("{} source file(s) remain: {:?}", left.len(), left)
                },
            }
        }
        Postcondition::JsonValid { paths } => {
            let mut bad = Vec::new();
            for path in paths {
                match std::fs::read_to_string(path) {
                    Ok(text) if serde_json::from_str::<serde_json::Value>(&text).is_ok() => {}
                    _ => bad.push(path.clone()),
                }
            }
            CheckOutcome {
                check,
                ok: bad.is_empty(),
                detail: if bad.is_empty() {
                    format!("{} output file(s) valid json", paths.len())
                } else {
                    format!("invalid json: {:?}", bad)
                },
            }
        }
        Postcondition::PhotosLibraryCount {
            library,
            before,
            delta,
        } => match photos_library_count(Path::new(library)) {
            Ok(observed) => {
                let expected = before + delta;
                CheckOutcome {
                    check,
                    ok: observed == expected,
                    detail: format!("library count = {observed} (expected {expected})"),
                }
            }
            Err(error) => CheckOutcome {
                check,
                ok: false,
                detail: error.to_string(),
            },
        },
    }
}

/// Evaluate every postcondition of a plan.
pub fn verify_plan(plan: &Plan) -> Verification {
    let checks: Vec<CheckOutcome> = plan
        .steps
        .iter()
        .flat_map(|step| step.post.iter().map(evaluate))
        .collect();
    let ok = checks.iter().all(|check| check.ok);
    Verification { checks, ok }
}
