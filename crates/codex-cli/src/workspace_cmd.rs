//! `codex i` / `codex --interactive` (hidden alias `codex tui`) — the workspace front, exec'd
//! (2-R101 §9.3; ORD-196): the workspace UI is its own binary, `codex-workspace`, a client of
//! `codex-client`. The `codex` front never links `ratatui`; it replaces itself with the workspace
//! binary and passes every argument through, so the pid, the terminal, the signals and the exit
//! code are the workspace's own.
//!
//! Where the binary lives: `$CODEX_WORKSPACE` overrides; the default is the sibling
//! `codex-workspace` beside `codex` (the `bin/` + `libexec/codex/` layout of §9.2, or the build
//! directory), else `codex-workspace` on `PATH`.

use std::path::PathBuf;
use std::process::Command;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

/// Where the workspace binary lives: `$CODEX_WORKSPACE`, the sibling of this binary, else the
/// name on `PATH`.
fn workspace_binary() -> PathBuf {
    if let Some(explicit) = std::env::var_os("CODEX_WORKSPACE")
        && !explicit.is_empty()
    {
        return PathBuf::from(explicit);
    }
    if let Ok(exe) = std::env::current_exe() {
        let sibling = exe.with_file_name("codex-workspace");
        if sibling.is_file() {
            return sibling;
        }
    }
    PathBuf::from("codex-workspace")
}

/// Replace this process with `codex-workspace <args…>`. Only returns on failure, as the typed
/// `E_WORKSPACE_DOWN` naming the binary and the build hint.
pub(crate) fn exec(args: &[String]) -> Result<String, CodexError> {
    use std::os::unix::process::CommandExt;
    let binary = workspace_binary();
    let mut command = Command::new(&binary);
    command.args(args);
    let error = command.exec();
    Err(CodexError::Coded(
        ErrorPayload::new(
            ErrorCode::Validation,
            format!(
                "E_WORKSPACE_DOWN: the workspace front `codex-workspace` was not found at {}: {error}",
                binary.display()
            ),
        )
        .with_hint(
            "build the workspace front: `cargo build -p codex-workspace` (it is installed beside `codex`)"
                .to_string(),
        ),
    ))
}
