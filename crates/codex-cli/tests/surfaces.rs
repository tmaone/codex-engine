//! T174 (ORD-170) — the CLI surfaces: `eval`/`e`, the eval REPL over a real pty, the stdin
//! program path, `script`/`s`, hidden `run`, path-as-command, the bare-`codex` default mode,
//! the `cli` config palette section and the short aliases.

use std::path::Path;
use std::process::{Command, Stdio};

fn codex(home: &Path, path: &str, args: &[&str]) -> (bool, i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_codex"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", path)
        .stdin(Stdio::null())
        .output()
        .expect("run codex");
    (
        output.status.success(),
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn codex_stdin(home: &Path, path: &str, args: &[&str], input: &str) -> (bool, String, String) {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_codex"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn codex");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn codex_mode(home: &Path, path: &str, mode: Option<&str>, args: &[&str]) -> (bool, i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
    command
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", path)
        .env_remove("CODEX_CLI_MODE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(mode) = mode {
        command.env("CODEX_CLI_MODE", mode);
    }
    let output = command.output().expect("run codex");
    (
        output.status.success(),
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
    )
}

fn path_env(home: &Path, bin: &Path) -> String {
    format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string())
    )
    .to_string()
        + &format!(":{}", home.display())
}

// ---------- acceptance 1: `codex e '<expr>'`

#[test]
fn eval_expression_prints_the_value_text_and_json_and_errors_exit_1() {
    let home = tempfile::tempdir().expect("tempdir");
    let path = path_env(home.path(), &home.path().join("bin"));
    let (ok, code, out, err) = codex(home.path(), &path, &["e", "1 + 1"]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "2");

    // the language's env read: `env.HOME` (and the bare ALL_CAPS form) evaluate the host value
    let (ok, _, out, err) = codex(home.path(), &path, &["e", "env.HOME"]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), home.path().to_string_lossy());
    let (ok, _, out, err) = codex(home.path(), &path, &["e", "HOME"]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), home.path().to_string_lossy());

    // --json prints the value as JSON
    let (ok, _, out, err) = codex(home.path(), &path, &["e", "1 + 1", "--json"]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), "2");
    let (ok, _, out, err) = codex(home.path(), &path, &["e", "env.HOME", "--json"]);
    assert!(ok, "{out}\n{err}");
    let parsed: serde_json::Value = serde_json::from_str(out.trim()).expect("json");
    assert_eq!(parsed, serde_json::json!(home.path().to_string_lossy()));

    // a bad expression: `CODE:` line on stderr, exit 1
    let (ok, code, out, err) = codex(home.path(), &path, &["e", "1 +"]);
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(out.is_empty(), "{out}");
    assert!(err.starts_with("E_PARSE:"), "{err}");
    assert!(err.contains("  at "), "{err}");
}

// ---------- acceptance 3: stdin not a TTY evaluates the piped program

#[test]
fn eval_reads_a_program_from_stdin_when_it_is_not_a_tty() {
    let home = tempfile::tempdir().expect("tempdir");
    let path = path_env(home.path(), &home.path().join("bin"));
    let (ok, out, err) = codex_stdin(home.path(), &path, &["e"], "1 + 1\n");
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), "2");
    let (ok, out, err) = codex_stdin(home.path(), &path, &["e", "--json"], "\"a\" + \"b\"\n");
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), "\"ab\"");
}

// ---------- acceptance 2: the REPL over a real pty

#[test]
#[cfg(target_os = "macos")]
fn eval_repl_on_a_tty_evaluates_lines_continues_after_errors_and_quits() {
    // `script` gives the child a real pty on both ends: the REPL path is the TTY path, not a seam.
    // The conversation is driven by the prompt count (no fixed sleeps), so it is stable under load.
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    let home = tempfile::tempdir().expect("tempdir");
    let path = path_env(home.path(), &home.path().join("bin"));
    let mut child = Command::new("/usr/bin/script")
        .args(["-q", "/dev/null", env!("CARGO_BIN_EXE_codex"), "e"])
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join(".config"))
        .env("CODEX_CONFIG_HOME", home.path().join(".config/codex"))
        .env("CODEX_STATE_DIR", home.path().join("state"))
        .env("PATH", &path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn script pty");
    let mut stdout = child.stdout.take().expect("stdout");
    let seen = Arc::new(Mutex::new(String::new()));
    let sink = Arc::clone(&seen);
    let reader = std::thread::spawn(move || {
        let mut buffer = [0u8; 1024];
        loop {
            match stdout.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    let mut guard = sink.lock().expect("lock");
                    guard.push_str(&String::from_utf8_lossy(&buffer[..count]));
                }
            }
        }
    });
    let wait_for = |predicate: &dyn Fn(&str) -> bool| -> String {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let text = seen.lock().expect("lock").clone();
            if predicate(&text) {
                return text;
            }
            assert!(
                Instant::now() < deadline,
                "timed out; output so far: {text:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let prompts = |text: &str| text.matches("codex> ").count();

    wait_for(&|text| prompts(text) >= 1);
    let mut stdin = child.stdin.take().expect("stdin");
    let mut send = |line: &str| {
        stdin.write_all(line.as_bytes()).expect("write line");
        stdin.flush().expect("flush");
    };
    send("1 + 1\n");
    let text = wait_for(&|text| prompts(text) >= 2 && text.contains("2"));
    assert!(text.contains("codex> "), "{text:?}");
    send("\n"); // empty line: no-op, the prompt comes back
    wait_for(&|text| prompts(text) >= 3);
    send("bad_expr(\n");
    let text = wait_for(&|text| prompts(text) >= 4 && text.contains("E_PARSE:"));
    assert!(text.contains("E_PARSE:"), "error printed in loop: {text:?}");
    send("2 * 21\n");
    wait_for(&|text| prompts(text) >= 5 && text.contains("42"));
    send(":quit\n");
    drop(stdin);
    let status = child.wait().expect("wait script");
    assert!(status.success(), "exit {:?}", status.code());
    let _ = reader.join();
}

// ---------- acceptance 4: script / s / e -f / run print the same result

#[test]
fn script_s_e_f_and_run_bind_args_and_agree() {
    let home = tempfile::tempdir().expect("tempdir");
    let path = path_env(home.path(), &home.path().join("bin"));
    let file = home.path().join("f.codex");
    std::fs::write(&file, "args[0] + \":\" + args[1]\n").expect("write script");
    let script = file.to_string_lossy().to_string();
    let runs: Vec<(bool, i32, String, String)> = vec![
        codex(home.path(), &path, &["script", &script, "a", "b"]),
        codex(home.path(), &path, &["s", &script, "a", "b"]),
        codex(home.path(), &path, &["e", "-f", &script, "a", "b"]),
        codex(home.path(), &path, &["run", &script, "a", "b"]),
    ];
    for (ok, code, out, err) in &runs {
        assert!(*ok, "{out}\n{err}");
        assert_eq!(*code, 0);
        assert_eq!(out.trim(), "a:b");
    }
    // `--json` is accepted by the new surfaces
    let (ok, _, out, err) = codex(home.path(), &path, &["s", &script, "a", "b", "--json"]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), "\"a:b\"");
    let (ok, _, out, err) = codex(
        home.path(),
        &path,
        &["e", "-f", &script, "a", "b", "--json"],
    );
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), "\"a:b\"");
    // `run` is hidden from the root help; `script` and `eval` are visible with their aliases
    let (_, _, help, _) = codex(home.path(), &path, &["--help"]);
    assert!(help.contains("e, eval"), "{help}");
    assert!(help.contains("s, script"), "{help}");
    let commands_line = help
        .lines()
        .find(|line| line.trim_start().starts_with("run "))
        .unwrap_or("");
    assert!(commands_line.is_empty(), "run must be hidden: {help}");
}

// ---------- acceptance 5: path-as-command

#[test]
fn path_as_command_runs_scripts_shebangs_and_plain_programs() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().expect("tempdir");
    let bin = home.path().join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    let path = path_env(home.path(), &bin);

    // an executable with `#!/usr/bin/env codex` runs via its shebang
    // `#!/usr/bin/env codex` finds the binary through a `codex` entry on PATH
    let _ = std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_codex"), bin.join("codex"));
    let prog = home.path().join("prog");
    std::fs::write(&prog, "#!/usr/bin/env codex\nargs[0] + \"!\"\n").expect("write prog");
    std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let shebang_path = format!("{}:{}", bin.display(), path);
    let output = Command::new(&prog)
        .arg("world")
        .env("PATH", &shebang_path)
        .env("HOME", home.path())
        .env("CODEX_CONFIG_HOME", home.path().join(".config/codex"))
        .env("CODEX_STATE_DIR", home.path().join("state"))
        .output()
        .expect("run prog");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "world!");

    let prog_str = prog.to_string_lossy().to_string();
    let (ok, _, out, err) = codex(home.path(), &path, &[&prog_str, "world"]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), "world!");

    // a `.codex` file runs as a script with args bound
    let notes = home.path().join("notes.codex");
    std::fs::write(&notes, "args[0]\n").expect("write notes");
    let notes_str = notes.to_string_lossy().to_string();
    let (ok, _, out, err) = codex(home.path(), &path, &[&notes_str, "hello"]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), "hello");

    // an extensionless file without a shebang is evaluated as a program
    let plain = home.path().join("plain");
    std::fs::write(&plain, "1 + 2\n").expect("write plain");
    let plain_str = plain.to_string_lossy().to_string();
    let (ok, _, out, err) = codex(home.path(), &path, &[&plain_str]);
    assert!(ok, "{out}\n{err}");
    assert_eq!(out.trim(), "3");

    // an unknown first argument that is not a file keeps clap's unknown-command error (exit 2)
    let (ok, code, _, err) = codex(home.path(), &path, &["./nope"]);
    assert!(!ok);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("unrecognized subcommand"), "{err}");
    let (ok, code, _, _) = codex(home.path(), &path, &["definitely-not-a-command"]);
    assert!(!ok);
    assert_eq!(code, 2);
}

// ---------- acceptance 6: the default mode

#[test]
fn bare_codex_on_a_pipe_prints_the_root_help_and_the_env_overrides() {
    let home = tempfile::tempdir().expect("tempdir");
    let path = path_env(home.path(), &home.path().join("bin"));
    // stdout is a pipe in the test harness: never blocks, prints the root help, exit 0
    let (ok, code, out) = codex_mode(home.path(), &path, None, &[]);
    assert!(ok);
    assert_eq!(code, 0);
    assert!(out.contains("codex <domain> <verb>"), "{out}");
    // env override: CODEX_CLI_MODE=help prints the root help
    let (ok, code, out) = codex_mode(home.path(), &path, Some("help"), &[]);
    assert!(ok);
    assert_eq!(code, 0);
    assert!(out.contains("codex <domain> <verb>"), "{out}");
    // an unknown env value falls back to the default: on a pipe, the help
    let (ok, code, out) = codex_mode(home.path(), &path, Some("bogus"), &[]);
    assert!(ok);
    assert_eq!(code, 0);
    assert!(out.contains("codex <domain> <verb>"), "{out}");
    // env beats the config file
    let (ok, _, _, err) = codex(home.path(), &path, &["config", "set", "cli.mode", "tui"]);
    assert!(ok, "{err}");
    let (ok, code, out) = codex_mode(home.path(), &path, Some("help"), &[]);
    assert!(ok);
    assert_eq!(code, 0);
    assert!(
        out.contains("codex <domain> <verb>"),
        "env must beat config.toml: {out}"
    );
}

// ---------- acceptance 7: the short aliases

#[test]
fn short_aliases_resolve_to_their_surfaces() {
    let home = tempfile::tempdir().expect("tempdir");
    let path = path_env(home.path(), &home.path().join("bin"));
    for (alias, surface) in [
        ("i", "workspace"),
        ("e", "eval"),
        ("s", "script"),
        ("j", "session"),
        ("m", "mcp"),
    ] {
        let (ok, code, out, err) = codex(home.path(), &path, &[alias, "--help"]);
        assert!(ok, "{alias}: {out}\n{err}");
        assert_eq!(code, 0);
        let lower = out.to_lowercase();
        assert!(
            lower.contains(surface) || out.contains(&format!("codex {alias}")),
            "{alias} --help should name {surface}: {out}"
        );
    }
    // visible in the root help (T175: the designed page lists the short name beside each surface)
    let (_, _, help, _) = codex(home.path(), &path, &["--help"]);
    for line in ["i, tui", "j, session", "m, mcp", "e, eval", "s, script"] {
        assert!(help.contains(line), "{line} missing from root help: {help}");
    }
}

// ---------- acceptance 8: the `cli` palette section

#[test]
fn cli_mode_is_a_config_palette_key_and_round_trips() {
    let home = tempfile::tempdir().expect("tempdir");
    let path = path_env(home.path(), &home.path().join("bin"));
    let (ok, _, out, err) = codex(home.path(), &path, &["config", "list", "--all"]);
    assert!(ok, "{out}\n{err}");
    assert!(
        out.contains("cli.mode = \"repl\""),
        "cli.mode default in config list --all: {out}"
    );
    let (ok, _, out, err) = codex(home.path(), &path, &["config", "set", "cli.mode", "tui"]);
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("cli.mode = \"tui\""), "{out}");
    let (ok, _, out, err) = codex(home.path(), &path, &["config", "get", "cli.mode"]);
    assert!(ok, "{out}\n{err}");
    assert!(out.starts_with("cli.mode = \"tui\""), "{out}");
    // an invalid value is refused and leaves the file alone
    let (ok, code, _, err) = codex(home.path(), &path, &["config", "set", "cli.mode", "nope"]);
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(
        err.lines().any(|line| line.starts_with("E_VALIDATION:")),
        "{err}"
    );
    let (ok, _, out, _) = codex(home.path(), &path, &["config", "get", "cli.mode"]);
    assert!(ok);
    assert!(out.starts_with("cli.mode = \"tui\""), "{out}");
    // round-trips back to repl
    let (ok, _, out, err) = codex(home.path(), &path, &["config", "set", "cli.mode", "repl"]);
    assert!(ok, "{out}\n{err}");
    assert!(out.contains("cli.mode = \"repl\""), "{out}");
}
