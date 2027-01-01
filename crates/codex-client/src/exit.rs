//! The shared CLI exit contract: a command's output on stdout (exit 0) or its rendered error on
//! stderr (exit 1). Both `codex` and `codexd` render through here so the two binaries agree.

use std::io::Write;
use std::process::ExitCode;

/// Print a command's output on stdout (exit 0) or its rendered error on stderr (exit 1).
pub fn finish(result: Result<String, codex_proto::CodexError>) -> ExitCode {
    match result {
        Ok(output) => {
            let mut stdout = std::io::stdout().lock();
            if stdout.write_all(output.as_bytes()).is_err() {
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            let rendered = render_cli_error(&error);
            let mut stderr = std::io::stderr().lock();
            let _ = stderr.write_all(rendered.as_bytes());
            ExitCode::from(1)
        }
    }
}

/// CLI error rendering: script identifiers stay outside the session (Round-14 C87-21), so an
/// unbound identifier that names the session context (`ctx`) or a bound session/user alias
/// reports the spec's `E_UNBOUND_IDENT` wire code at the CLI boundary while `codex-lang`
/// remains unchanged. Plain unbound identifiers keep `E_NOT_FOUND` (the prior run tests).
pub fn render_cli_error(error: &codex_proto::CodexError) -> String {
    let rendered = crate::display::render_error(error);
    let payload = error.to_payload();
    for custom in [
        "E_UPGRADE_CHECK",
        "E_UPGRADE_ROLLED_BACK",
        "E_DAEMON_DOWN",
        "E_PROTOCOL_MISMATCH",
        "E_DAEMON_IO",
        "E_WORKSPACE_DOWN",
    ] {
        if let Some(rest) = payload.message.strip_prefix(&format!("{custom}: ")) {
            let mut out = format!("{custom}: {rest}\n");
            if let Some(hint) = &payload.hint {
                out.push_str(&format!("  hint: {hint}\n"));
            }
            return out;
        }
    }
    let unbound_name = payload
        .message
        .strip_prefix("unbound identifier `")
        .and_then(|rest| rest.strip_suffix('`'));
    let unbound = unbound_name.is_some_and(session_bound_identifier)
        && matches!(
            payload.code,
            codex_proto::ErrorCode::NotFound | codex_proto::ErrorCode::Validation
        );
    if unbound {
        if let Some(rest) = rendered.strip_prefix("E_NOT_FOUND: ") {
            return format!("E_UNBOUND_IDENT: {rest}");
        }
        if let Some(rest) = rendered.strip_prefix("E_VALIDATION: ") {
            return format!("E_UNBOUND_IDENT: {rest}");
        }
    }
    rendered
}

/// Whether an unbound script identifier names the session context or a bound alias — the
/// Round-14 case the CLI reports as `E_UNBOUND_IDENT`.
fn session_bound_identifier(name: &str) -> bool {
    if name == "ctx" || name.starts_with("ctx.") {
        return true;
    }
    let store = codex_graph::SessionStore::discover();
    let Ok(state) = store.load() else {
        return false;
    };
    if state.aliases.contains_key(name) || state.imports.contains_key(name) {
        return true;
    }
    let first = name.split('.').next().unwrap_or(name);
    if first != name && (state.aliases.contains_key(first) || state.imports.contains_key(first)) {
        return true;
    }
    store
        .user_aliases()
        .map(|aliases| aliases.contains_key(name) || aliases.contains_key(first))
        .unwrap_or(false)
}
