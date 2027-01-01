//! The plane view model (§10.6; R96–R99, R103, R104): the secret mask, the staged edit and its
//! save through the write gate. Shared by the CLI's `env` verb and the workspace's plane view
//! (2-R101 §9.3: views are read models; every mutation is the client → engine → gate path).

use std::path::{Path, PathBuf};

use codex_proto::DataValue;

/// Whether a variable name is a credential (R103: masked everywhere: view, echo, journal).
pub fn is_secret_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.ends_with("_TOKEN")
        || upper.ends_with("_SECRET")
        || upper.ends_with("_PASSWORD")
        || upper.ends_with("_PASSWD")
        || upper.ends_with("_KEY")
        || upper.ends_with("_API_KEY")
        || upper.contains("SECRET")
        || upper == "GITHUB_TOKEN"
        || upper == "OPENAI_API_KEY"
        || upper == "AWS_SECRET_ACCESS_KEY"
}

/// The masked stand-in a secret value shows in the view (R103).
pub const MASK: &str = "••••••";

/// One staged plane edit: the value and the gate cell (`root.env.<VAR>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedPlaneEdit {
    /// The variable name.
    pub var: String,
    /// The plane.
    pub plane: String,
    /// The file to edit.
    pub file: PathBuf,
    /// The gate cell inside the file (`root.env.TMPDIR`).
    pub cell: String,
    /// The value to write (`(unset)` stages the gate's remove op).
    pub value: String,
    /// The value before the edit: the removed word for an unset (the shell adapters remove the
    /// value's own word), `None` when unknown.
    pub before: Option<String>,
}

/// Commit the staged plane edits through the write gate (§10.6; M1 gate only): `plan_write` then
/// `commit_request`. `root` is the allowed tree; `allow_outside` is the consent for a target
/// outside it (the refusal `E_UNSAFE_PATH` is what asks for it).
pub fn save_staged(
    root: &Path,
    staged: &[StagedPlaneEdit],
    allow_outside: bool,
    who: &str,
) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    for edit in staged {
        let cell = codex_proto::parse_path(&edit.cell).map_err(|error| format!("{error:?}"))?;
        let target = codex_write::WriteTarget::new(edit.file.clone(), cell);
        let options = codex_write::PlanOptions::new(root).with_allow_outside_state(allow_outside);
        // `(unset)` stages the gate's remove op (T179 `Op::SetRemove`), not an empty string
        let unset = edit.value == "(unset)";
        let (op, value, verb) = if unset {
            // the gate's remove op takes one string word: the shell adapters remove that word
            // (the variable's current value), so the unset carries the `before` value
            (
                codex_write::Op::SetRemove,
                DataValue::Str(edit.before.clone().unwrap_or_default()),
                "unset",
            )
        } else {
            (
                codex_write::Op::Set,
                DataValue::Str(edit.value.clone()),
                "set",
            )
        };
        let plan = codex_write::plan_write(&target, op, &value, &options)
            .map_err(|error| describe(&error))?;
        let request = codex_write::CommitRequest::from_plan(&plan, verb);
        let state =
            codex_write::StateDir::at(root.join(".codex-state")).map_err(|e| describe(&e))?;
        let commit_options = codex_write::CommitOptions::new(state, who, 0);
        codex_write::commit_request(&request, &commit_options).map_err(|error| describe(&error))?;
        written.push(edit.file.clone());
    }
    Ok(written)
}

/// A one-line description of a gate error: its code and message.
pub fn describe(error: &codex_proto::CodexError) -> String {
    let payload = error.to_payload();
    format!("{:?}: {}", payload.code, payload.message)
}
