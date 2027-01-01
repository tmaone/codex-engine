//! The interactive family (T174; ORD-170): `codex eval` / `e`, `codex script` / `s`, the eval
//! REPL on a TTY, the stdin program path, path-as-command, and the bare-`codex` default mode.
//!
//! The REPL is a plain stdio loop (no TUI, no line editor; V26): prompt `codex> `, each line
//! parsed and evaluated by the same parser/evaluator and host `codex run` uses, the value printed
//! in the CLI's text form (`null` prints nothing), an empty line is a no-op, an error prints its
//! `CODE: message` line and the loop continues, `:quit` or EOF exits 0.

use std::io::{IsTerminal, Write};
use std::process::ExitCode;

use codex_proto::{CodexError, ErrorCode, ErrorPayload};

use crate::run;

/// The default-mode values accepted by `cli.mode` / `CODEX_CLI_MODE`.
pub(crate) const CLI_MODES: [&str; 3] = ["repl", "tui", "help"];

/// Resolve the bare-`codex` mode: env `CODEX_CLI_MODE` > config `cli.mode` > `repl`. An unknown
/// value falls back to `repl` (the default).
pub(crate) fn resolve_cli_mode(
    env_value: Option<&str>,
    config_value: Option<&str>,
) -> &'static str {
    let pick = |value: &str| -> Option<&'static str> {
        CLI_MODES.iter().copied().find(|mode| *mode == value.trim())
    };
    env_value
        .and_then(pick)
        .or_else(|| config_value.and_then(pick))
        .unwrap_or("repl")
}

/// The effective mode from the live environment and the config palette (`cli.mode`).
pub(crate) fn current_cli_mode() -> &'static str {
    let env_value = std::env::var("CODEX_CLI_MODE").ok();
    let config_value = crate::config_cmd::palette_string("cli", "mode");
    resolve_cli_mode(env_value.as_deref(), config_value.as_deref())
}

/// The root help: the designed root page (T175; the same page as `codex --help`).
fn root_help() -> String {
    let on = crate::help::color_enabled(crate::help::ColorMode::Auto);
    crate::help::render_root(on)
}

fn usage(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message.into()))
}

/// Take a `--json` that landed after the trailing script arguments (`trailing_var_arg` swallows
/// every later word into `args`, so `codex s f.codex a b --json` arrives with `--json` in `args`).
fn take_json_flag(args: &mut Vec<String>, json: &mut bool) {
    if args.iter().any(|arg| arg == "--json") {
        args.retain(|arg| arg != "--json");
        *json = true;
    }
}

/// `codex eval` / `codex e` (and the root forms through `repl_cmd`).
pub(crate) fn run_eval(
    expr: Option<String>,
    file: Option<String>,
    mut args: Vec<String>,
    mut json: bool,
    grant: bool,
    repl: crate::repl_cmd::ReplOptions,
) -> Result<String, CodexError> {
    take_json_flag(&mut args, &mut json);
    let mut repl = repl;
    if json {
        repl.json = true;
    }
    if let Some(dir) = &repl.workspace
        && let Err(error) = std::env::set_current_dir(dir)
    {
        return Err(usage(format!(
            "`--workspace {dir}`: cannot enter the directory: {error}"
        )));
    }
    if let Some(file) = file {
        // `codex e -f file.codex [args…]`: the first positional slot may hold the first arg
        let mut all: Vec<String> = Vec::with_capacity(args.len() + 1);
        if let Some(first) = expr {
            all.push(first);
        }
        all.extend(args);
        return run::run_script_grant(&file, &all, json, false, grant);
    }
    if let Some(expr) = expr {
        return run::evaluate_source_grant(&expr, &args, json, false, grant);
    }
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        return crate::repl_cmd::run_repl(&repl, &args);
    }
    // stdin is not a TTY (or stdout is not): read the program from stdin and evaluate it once
    let mut source = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut source)
        .map_err(|error| usage(format!("cannot read the program from stdin: {error}")))?;
    run::evaluate_source_grant(&source, &args, json, false, grant)
}

/// `codex script` / `codex s` (and the hidden `codex run`).
pub(crate) fn run_script_cmd(
    script: &str,
    args: &[String],
    mut json: bool,
) -> Result<String, CodexError> {
    let mut args = args.to_vec();
    take_json_flag(&mut args, &mut json);
    run::run_script(script, &args, json, false)
}

/// The bare `codex` default mode (`cli.mode`): repl (a TTY) | tui | help.
pub(crate) fn bare_default() -> ExitCode {
    bare_default_with(&crate::repl_cmd::ReplOptions::default())
}

/// As [`bare_default`], with the REPL options the root invocation parsed.
pub(crate) fn bare_default_with(opts: &crate::repl_cmd::ReplOptions) -> ExitCode {
    match current_cli_mode() {
        "help" => {
            print!("{}", root_help());
            ExitCode::SUCCESS
        }
        "tui" => tui_default(),
        _ => {
            if std::io::stdout().is_terminal() && std::io::stdin().is_terminal() {
                match crate::repl_cmd::run_repl(opts, &[]) {
                    Ok(leftover) => {
                        let _ = write!(std::io::stdout(), "{leftover}");
                        ExitCode::SUCCESS
                    }
                    Err(error) => {
                        let rendered = crate::render_cli_error(&error);
                        let _ = std::io::stderr().write_all(rendered.as_bytes());
                        ExitCode::from(1)
                    }
                }
            } else {
                // never block a pipe or CI: the root help on stdout, exit 0
                print!("{}", root_help());
                ExitCode::SUCCESS
            }
        }
    }
}

/// Hand over to the workspace front (`codex-workspace`, no arguments; ORD-196).
fn tui_default() -> ExitCode {
    match crate::workspace_cmd::exec(&[]) {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            let rendered = crate::render_cli_error(&error);
            let _ = std::io::stderr().write_all(rendered.as_bytes());
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_resolution_is_env_over_config_over_default() {
        assert_eq!(resolve_cli_mode(None, None), "repl");
        assert_eq!(resolve_cli_mode(None, Some("help")), "help");
        assert_eq!(resolve_cli_mode(None, Some("tui")), "tui");
        assert_eq!(resolve_cli_mode(None, Some("repl")), "repl");
        // env beats config
        assert_eq!(resolve_cli_mode(Some("help"), Some("tui")), "help");
        assert_eq!(resolve_cli_mode(Some("tui"), None), "tui");
        assert_eq!(resolve_cli_mode(Some("repl"), Some("help")), "repl");
        // an unknown env value falls through to the config, an unknown config to the default
        assert_eq!(resolve_cli_mode(Some("bogus"), Some("help")), "help");
        assert_eq!(resolve_cli_mode(Some("bogus"), Some("nope")), "repl");
        assert_eq!(resolve_cli_mode(Some(" help "), None), "help");
    }
}
