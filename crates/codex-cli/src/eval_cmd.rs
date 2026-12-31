//! The interactive family (T174; ORD-170): `codex eval` / `e`, `codex script` / `s`, the eval
//! REPL on a TTY, the stdin program path, path-as-command, and the bare-`codex` default mode.
//!
//! The REPL is a plain stdio loop (no TUI, no line editor; V26): prompt `codex> `, each line
//! parsed and evaluated by the same parser/evaluator and host `codex run` uses, the value printed
//! in the CLI's text form (`null` prints nothing), an empty line is a no-op, an error prints its
//! `CODE: message` line and the loop continues, `:quit` or EOF exits 0.

use std::io::{IsTerminal, Write};
use std::path::Path;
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

/// `codex eval` / `codex e`.
pub(crate) fn run_eval(
    expr: Option<String>,
    file: Option<String>,
    mut args: Vec<String>,
    mut json: bool,
    grant: bool,
) -> Result<String, CodexError> {
    take_json_flag(&mut args, &mut json);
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
        return run::evaluate_source_grant(&expr, &[], json, false, grant);
    }
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        return Ok(repl_loop(json));
    }
    // stdin is not a TTY (or stdout is not): read the program from stdin and evaluate it once
    let mut source = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut source)
        .map_err(|error| usage(format!("cannot read the program from stdin: {error}")))?;
    run::evaluate_source_grant(&source, &[], json, false, grant)
}

/// The eval REPL: a plain stdio loop. Reads `stdin`, writes the prompt and values to `stdout`.
pub(crate) fn repl_loop(json: bool) -> String {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    loop {
        let _ = write!(stdout, "codex> ");
        let _ = stdout.flush();
        let mut line = String::new();
        match stdin.read_line(&mut line) {
            Ok(0) => break, // EOF (Ctrl-D): exit 0
            Ok(_) => {}
            Err(_) => break,
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == ":quit" {
            break;
        }
        match run::evaluate_source(trimmed, &[], json, false) {
            Ok(output) => {
                let _ = write!(stdout, "{output}");
                let _ = stdout.flush();
            }
            Err(error) => {
                let rendered = crate::render_cli_error(&error);
                let _ = std::io::stderr().write_all(rendered.as_bytes());
            }
        }
    }
    String::new()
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

/// Path-as-command: a first positional that names a file (and is not a known command) runs it.
/// A `.codex` file or any file whose first line is a `#!…` shebang runs with script semantics
/// (shebang stripped, `args` bound); an extensionless file without a shebang is evaluated as a
/// program, non-interactively (the "fed into the eval loop" path).
pub(crate) fn run_path_command(path: &str, rest: &[String]) -> Result<String, CodexError> {
    let file = Path::new(path);
    if !file.is_file() {
        return Err(usage(format!("`{path}` is not a file")));
    }
    let source = std::fs::read_to_string(file)
        .map_err(|error| usage(format!("cannot read `{path}`: {error}")))?;
    let shebang = source.starts_with("#!");
    if shebang || path.ends_with(".codex") {
        run::run_script(path, rest, false, false)
    } else {
        run::evaluate_source(&source, &[], false, false)
    }
}

/// The bare `codex` default mode.
pub(crate) fn bare_default() -> ExitCode {
    match current_cli_mode() {
        "help" => {
            print!("{}", root_help());
            ExitCode::SUCCESS
        }
        "tui" => tui_default(),
        _ => {
            if std::io::stdout().is_terminal() && std::io::stdin().is_terminal() {
                let leftover = repl_loop(false);
                let _ = write!(std::io::stdout(), "{leftover}");
                ExitCode::SUCCESS
            } else {
                // never block a pipe or CI: the root help on stdout, exit 0
                print!("{}", root_help());
                ExitCode::SUCCESS
            }
        }
    }
}

/// Hand over to the workspace (`codex tui` with defaults).
fn tui_default() -> ExitCode {
    let code = crate::tui_cmd::run(crate::tui_cmd::TuiOptions {
        triggers: false,
        keys: false,
        theme_lint: false,
        snapshot: None,
        theme: None,
        preset: None,
        widgets: None,
        ascii: false,
        view: None,
        glyph_tier: None,
        glyphs_test: false,
        planes: None,
        cards: None,
        harness: None,
        bench_frames: None,
    });
    ExitCode::from(u8::try_from(code).unwrap_or(1))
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
