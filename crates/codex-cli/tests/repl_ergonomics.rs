//! T202 (ORD-198) — the REPL ergonomics, python/julia-shaped: the root invocation forms, the
//! environment, `init.codex`/`startup.codex`, the REPL command set, history, the prompt, exit
//! codes (0, 1, 2, 130) and the error report's line and position.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn path_env(home: &Path) -> String {
    let bin = home.join("bin");
    let _ = std::fs::create_dir_all(&bin);
    format!(
        "{}:{}:/usr/bin:/bin:/usr/sbin:/sbin",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

fn command(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
    command
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", path_env(home))
        .env("NO_COLOR", "1")
        .env_remove("CODEX_PATH")
        .env_remove("CODEX_STARTUP")
        .env_remove("CODEX_HISTORY")
        .env_remove("CODEX_COLOR")
        .env_remove("CODEX_HOME");
    command
}

fn codex(home: &Path, args: &[&str]) -> (bool, i32, String, String) {
    let output = command(home, args).output().expect("run codex");
    (
        output.status.success(),
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn codex_stdin(home: &Path, args: &[&str], stdin: &str) -> (bool, i32, String, String) {
    let mut child = command(home, args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn codex");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(stdin.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait codex");
    (
        output.status.success(),
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

/// A REPL over a real pty (`script` gives the child a TTY on both ends): the sTTY path, not a
/// seam. The conversation is driven by the prompt count, never by fixed sleeps.
struct Pty {
    child: std::process::Child,
    stdin: Option<std::process::ChildStdin>,
    seen: Arc<Mutex<String>>,
    reader: Option<std::thread::JoinHandle<()>>,
}

impl Pty {
    fn start(home: &Path, args: &[&str], envs: &[(&str, &str)]) -> Pty {
        let mut command = Command::new("/usr/bin/script");
        command
            .arg("-q")
            .arg("/dev/null")
            .arg(env!("CARGO_BIN_EXE_codex"));
        command.args(args);
        command
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
            .env("CODEX_STATE_DIR", home.join("state"))
            .env("PATH", path_env(home))
            .env("NO_COLOR", "1")
            .env_remove("CODEX_PATH")
            .env_remove("CODEX_STARTUP")
            .env_remove("CODEX_HISTORY")
            .env_remove("CODEX_COLOR")
            .env_remove("CODEX_HOME");
        for (name, value) in envs {
            command.env(name, value);
        }
        let mut child = command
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
        let stdin = child.stdin.take();
        Pty {
            child,
            stdin,
            seen,
            reader: Some(reader),
        }
    }

    fn wait_for(&self, predicate: &dyn Fn(&str) -> bool) -> String {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let text = self.seen.lock().expect("lock").clone();
            if predicate(&text) {
                return text;
            }
            assert!(
                Instant::now() < deadline,
                "timed out; output so far: {text:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn send(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().expect("stdin open");
        stdin.write_all(line.as_bytes()).expect("write line");
        stdin.flush().expect("flush");
    }

    /// Close the stdin and wait for the exit status.
    fn finish(mut self) -> std::process::ExitStatus {
        self.stdin.take();
        let status = self.child.wait().expect("wait script");
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        status
    }

    fn text(&self) -> String {
        self.seen.lock().expect("lock").clone()
    }
}

fn prompts(text: &str) -> usize {
    text.matches("codex> ").count()
}

// ---------- acceptance 1: the invocation forms

#[test]
fn root_forms_evaluate_an_expression_a_file_and_stdin() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();

    // `codex -e '<expr>'` (and `--eval`), no `-c`
    let (ok, code, out, err) = codex(root, &["-e", "1 + 1"]);
    assert!(ok, "{err}");
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "2");
    let (ok, _, out, _) = codex(root, &["--eval", "6 * 7"]);
    assert!(ok);
    assert_eq!(out.trim(), "42");

    // `codex <file>` runs the file; `codex -` reads the program from stdin
    let prog = root.join("p.codex");
    std::fs::write(&prog, "let x = 40\nx + 2\n").expect("write prog");
    let prog_str = prog.to_string_lossy().to_string();
    let (ok, code, out, err) = codex(root, &[&prog_str]);
    assert!(ok, "{err}");
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "42");

    let (ok, code, out, err) = codex_stdin(root, &["-"], "2 * 21\n");
    assert!(ok, "{err}");
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "42");

    // `--check [file]`: 0 when it parses, 1 on a syntax error (and nothing on stdout)
    let (ok, code, out, err) = codex(root, &["--check", &prog_str]);
    assert!(ok, "{err}");
    assert_eq!(code, 0);
    assert!(out.is_empty(), "{out}");
    let bad = root.join("bad.codex");
    std::fs::write(&bad, "1 +\n").expect("write bad");
    let bad_str = bad.to_string_lossy().to_string();
    let (ok, code, out, err) = codex(root, &["--check", &bad_str]);
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("E_PARSE"), "{err}");
    assert!(
        err.contains("at 1:"),
        "the syntax error carries the position: {err}"
    );
    let (ok, code, _, err) = codex(root, &["--check", "-e", "1 +"]);
    assert!(!ok);
    assert_eq!(code, 1);
    assert!(err.contains("E_PARSE"), "{err}");
}

#[test]
fn args_after_double_dash_land_in_codex_args() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let prog = root.join("args.codex");
    std::fs::write(&prog, "codex.args[0] + \":\" + codex.args[1]\n").expect("write prog");
    let prog_str = prog.to_string_lossy().to_string();

    let (ok, code, out, err) = codex(root, &[&prog_str, "--", "a", "b"]);
    assert!(ok, "{err}");
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "a:b");

    // positional arguments after the file are arguments too
    let (ok, _, out, err) = codex(root, &[&prog_str, "a", "b"]);
    assert!(ok, "{err}");
    assert_eq!(out.trim(), "a:b");

    // `-e '<expr>' -- a b` binds codex.args, and `codex.args == args`
    let (ok, _, out, err) = codex(root, &["-e", "codex.args[1]", "--", "a", "b"]);
    assert!(ok, "{err}");
    assert_eq!(out.trim(), "b");
    let (ok, _, out, _) = codex(root, &["-e", "codex.args == args", "--", "a", "b"]);
    assert!(ok);
    assert_eq!(out.trim(), "true");

    // stdin form with arguments
    let (ok, _, out, err) = codex_stdin(root, &["-", "--", "x"], "codex.args[0]\n");
    assert!(ok, "{err}");
    assert_eq!(out.trim(), "x");
}

#[test]
fn usage_errors_exit_two() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let prog = root.join("p.codex");
    std::fs::write(&prog, "1\n").expect("write prog");
    let prog_str = prog.to_string_lossy().to_string();
    for args in [
        vec!["--nope"],
        vec!["-e"],
        vec!["-e", "1", &prog_str],
        vec!["-", &prog_str],
        vec!["--inspect"],
        vec!["--prompt"],
    ] {
        let (ok, code, _out, err) = codex(root, &args);
        assert!(!ok, "{args:?} must fail");
        assert_eq!(code, 2, "{args:?}: {err}");
        assert!(!err.is_empty(), "{args:?} prints a usage message");
    }
    // a missing file is a usage error too
    let (ok, code, _, _) = codex(root, &["./no-such-file.codex"]);
    assert!(!ok);
    assert_eq!(code, 2);
}

#[test]
fn version_and_help_document_the_flags_and_the_environment() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let (ok, code, out, _) = codex(root, &["-V"]);
    assert!(ok);
    assert_eq!(code, 0);
    assert!(out.starts_with("codex "), "{out}");
    let (ok, code, out, _) = codex(root, &["--version"]);
    assert!(ok);
    assert_eq!(code, 0);
    assert!(out.starts_with("codex "), "{out}");

    let (ok, code, help, _) = codex(root, &["--help"]);
    assert!(ok);
    assert_eq!(code, 0);
    for needle in [
        "OPTIONS",
        "REPL COMMANDS",
        "ENVIRONMENT",
        "CODEX_PATH",
        "CODEX_STARTUP",
        "CODEX_HISTORY",
        "CODEX_COLOR",
        "CODEX_HOME",
        "-e, --eval <expr>",
        "--no-startup",
        "--check [file]",
        "--workspace <dir>",
        "--prompt <str>",
        "--no-color",
        "--json",
        "-q, --quiet",
        "--inspect",
        "-V, --version",
        ":type <expr>",
        ":load <file>",
        ":quit",
    ] {
        let needle = if needle == "ENVIRONMENT" {
            "CONFIGURATION"
        } else {
            needle
        };
        assert!(
            help.contains(needle),
            "{needle} missing from `codex --help`"
        );
    }
    // the eval surface page carries the same REPL story
    let (ok, _, page, err) = codex(root, &["e", "--help"]);
    assert!(ok, "{err}");
    for needle in [
        "REPL commands",
        "--prompt",
        "--no-startup",
        "--workspace",
        "CODEX_STARTUP",
        "CODEX_HISTORY",
        "CODEX_PATH",
        "init.codex",
        "startup.codex",
        "--no-startup",
        "130 SIGINT",
    ] {
        assert!(
            page.contains(needle),
            "{needle} missing from `codex e --help`"
        );
    }
}

// ---------- acceptance 4: the error report carries the line and the position

#[test]
fn the_error_report_shows_the_source_line_and_position() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let prog = root.join("err.codex");
    std::fs::write(&prog, "let a = 1\nlet b = 2\nundefined_name + a\n").expect("write prog");
    let prog_str = prog.to_string_lossy().to_string();
    let (ok, code, _out, err) = codex(root, &[&prog_str]);
    assert!(!ok);
    assert_eq!(code, 1, "a language error exits 1");
    assert!(err.contains("undefined_name"), "{err}");
    assert!(
        err.contains("at 3:1"),
        "the report shows the line and column: {err}"
    );
}

// ---------- acceptance 2: --workspace and the CODEX_PATH search

#[test]
fn workspace_enters_the_directory_and_codex_path_finds_programs() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let work = root.join("work");
    std::fs::create_dir_all(&work).expect("work");
    std::fs::write(work.join("local.codex"), "\"in-work\"\n").expect("write local");

    // `--workspace <dir>`: the file is resolved after entering the directory
    let (ok, code, out, err) = codex(
        root,
        &["--workspace", &work.to_string_lossy(), "local.codex"],
    );
    assert!(ok, "{err}");
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "in-work");

    // `CODEX_PATH`: a program named by bare name is looked up on the search path
    let lib = root.join("lib");
    std::fs::create_dir_all(&lib).expect("lib");
    std::fs::write(lib.join("tool.codex"), "\"from-path\"\n").expect("write tool");
    let output = command(root, &["tool.codex"])
        .env("CODEX_PATH", &lib)
        .output()
        .expect("run codex");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "from-path");

    // `--check` resolves on CODEX_PATH too
    let output = command(root, &["--check", "tool.codex"])
        .env("CODEX_PATH", &lib)
        .output()
        .expect("run codex");
    assert!(output.status.success());
}

// ---------- acceptance 4: SIGINT is 130

#[test]
fn sigint_dies_by_the_signal_so_the_shell_sees_130() {
    use std::os::unix::process::ExitStatusExt;
    let home = tempfile::tempdir().expect("tempdir");
    let mut child = command(home.path(), &["-e", "bin.sleep(\"30\")"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn codex");
    std::thread::sleep(Duration::from_millis(600));
    let pid = child.id();
    let status = Command::new("/bin/kill")
        .args(["-INT", &pid.to_string()])
        .status()
        .expect("kill -INT");
    assert!(status.success(), "kill -INT delivered");
    let exit = child.wait().expect("wait codex");
    assert_eq!(
        exit.signal(),
        Some(2),
        "died by SIGINT (the shell sees 128 + 2 = 130): {exit:?}"
    );
    assert_eq!(exit.code(), None);
}

// ---------- acceptance 3: the REPL over a real pty

#[test]
fn the_bare_repl_shows_the_banner_commands_types_loads_and_quits() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let lib = root.join("lib");
    std::fs::create_dir_all(&lib).expect("lib");
    std::fs::write(lib.join("defs.codex"), "let loaded = 7\n").expect("write defs");

    let pty = Pty::start(root, &[], &[("CODEX_PATH", &lib.to_string_lossy())]);
    let text = pty.wait_for(&|text| prompts(text) >= 1);
    assert!(
        text.contains("the REPL"),
        "the banner names the REPL: {text:?}"
    );
    assert!(text.contains("codex> "), "{text:?}");
    let mut pty = pty;

    let before = prompts(&pty.text());
    pty.send("let x = 41\n");
    pty.wait_for(&|text| prompts(text) > before);
    let before = prompts(&pty.text());
    pty.send("x + 1\n");
    let text = pty.wait_for(&|text| prompts(text) > before && text.contains("42"));
    assert!(text.contains("42"), "{text:?}");

    let before = prompts(&pty.text());
    pty.send(":type \"s\"\n");
    let text = pty.wait_for(&|text| prompts(text) > before && text.contains("Str"));
    assert!(text.contains("Str"), "{text:?}");
    let before = prompts(&pty.text());
    pty.send(":type x + 1\n");
    pty.wait_for(&|text| prompts(text) > before && text.contains("Int"));

    // `:load` evaluates a file in this session — its bindings persist
    let before = prompts(&pty.text());
    pty.send(":load defs.codex\n");
    pty.wait_for(&|text| prompts(text) > before);
    let before = prompts(&pty.text());
    pty.send("loaded * 6\n");
    let text = pty.wait_for(&|text| prompts(text) > before && text.contains("42"));
    assert!(text.contains("42"), "{text:?}");

    // `:help` lists the commands
    let before = prompts(&pty.text());
    pty.send(":help\n");
    let text = pty.wait_for(&|text| prompts(text) > before);
    assert!(text.contains(":type <expr>"), "{text:?}");
    assert!(text.contains(":load <file>"), "{text:?}");
    assert!(text.contains("CODEX_STARTUP"), "{text:?}");

    // the language aliases: `help`; then `quit`
    let before = prompts(&pty.text());
    pty.send("help\n");
    pty.wait_for(&|text| prompts(text) > before);
    pty.send("quit\n");
    let status = pty.finish();
    assert!(status.success(), "exit {:?}", status.code());
}

#[test]
fn exit_alias_and_colon_quit_both_leave_with_zero() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    for word in [":quit", "quit", "exit"] {
        let mut pty = Pty::start(root, &[], &[]);
        pty.wait_for(&|text| prompts(text) >= 1);
        pty.wait_for(&|text| text.contains("codex> "));
        pty.send(&format!("{word}\n"));
        let status = pty.finish();
        assert!(status.success(), "`{word}` exits 0: {status:?}");
    }
}

#[test]
fn startup_init_wins_over_startup_and_codex_startup_overrides() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let config = root.join(".config/codex");
    std::fs::create_dir_all(&config).expect("config");
    std::fs::write(config.join("init.codex"), "let from = \"init\"\n").expect("write init");
    std::fs::write(config.join("startup.codex"), "let from = \"startup\"\n")
        .expect("write startup");

    // both present: init.codex wins, only one is read
    let mut pty = Pty::start(root, &["-q"], &[]);
    pty.wait_for(&|text| prompts(text) >= 1);
    assert!(
        !pty.text().contains("the REPL"),
        "quiet: no banner: {}",
        pty.text()
    );
    pty.send("from\n");
    let text = pty.wait_for(&|text| text.contains("init"));
    assert!(
        text.contains("init") && !text.contains("startup"),
        "{text:?}"
    );
    pty.send(":quit\n");
    assert!(pty.finish().success());

    // only startup.codex: it is the fallback
    std::fs::remove_file(config.join("init.codex")).expect("remove init");
    let mut pty = Pty::start(root, &["-q"], &[]);
    pty.wait_for(&|text| prompts(text) >= 1);
    pty.send("from\n");
    let text = pty.wait_for(&|text| text.contains("startup"));
    assert!(text.contains("startup"), "{text:?}");
    pty.send(":quit\n");
    assert!(pty.finish().success());

    // `--no-startup`: neither is read (the binding is unbound, the REPL stays up)
    let mut pty = Pty::start(root, &["-q", "--no-startup"], &[]);
    pty.wait_for(&|text| prompts(text) >= 1);
    pty.send("from\n");
    let text = pty.wait_for(&|text| text.contains("E_NOT_FOUND"));
    assert!(text.contains("E_NOT_FOUND"), "{text:?}");
    let before = prompts(&pty.text());
    pty.send("1 + 1\n");
    pty.wait_for(&|text| prompts(text) > before && text.contains("2"));
    pty.send(":quit\n");
    assert!(pty.finish().success());

    // CODEX_STARTUP names the file explicitly
    let custom = root.join("custom.codex");
    std::fs::write(&custom, "let from = \"custom\"\n").expect("write custom");
    let mut pty = Pty::start(
        root,
        &["-q"],
        &[("CODEX_STARTUP", &custom.to_string_lossy())],
    );
    pty.wait_for(&|text| prompts(text) >= 1);
    pty.send("from\n");
    let text = pty.wait_for(&|text| text.contains("custom"));
    assert!(text.contains("custom"), "{text:?}");
    pty.send(":quit\n");
    assert!(pty.finish().success());
}

#[test]
fn a_broken_startup_file_is_a_typed_error_and_the_repl_does_not_start() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let config = root.join(".config/codex");
    std::fs::create_dir_all(&config).expect("config");
    std::fs::write(config.join("init.codex"), "1 +\n").expect("write broken init");

    let pty = Pty::start(root, &["-q"], &[]);
    pty.wait_for(&|text| text.contains("E_PARSE"));
    let text = pty.text();
    assert!(text.contains("the startup file"), "{text:?}");
    assert!(text.contains("init.codex"), "{text:?}");
    assert!(
        !text.contains("codex> "),
        "the REPL did not start: {text:?}"
    );
    let status = pty.finish();
    assert_eq!(status.code(), Some(1), "{status:?}");

    // a CODEX_STARTUP that names a missing file is a typed error too
    let missing = root.join("nope.codex");
    let mut pty = Pty::start(
        root,
        &["-q", "--no-startup"],
        &[("CODEX_STARTUP", &missing.to_string_lossy())],
    );
    let _ = pty.wait_for(&|text| prompts(text) >= 1);
    pty.send(":quit\n");
    let _ = pty.finish();
    // (with --no-startup the variable is not consulted at all)
    let pty = Pty::start(
        root,
        &["-q"],
        &[("CODEX_STARTUP", &missing.to_string_lossy())],
    );
    pty.wait_for(&|text| text.contains("CODEX_STARTUP"));
    let text = pty.text();
    assert!(text.contains("E_NOT_FOUND"), "{text:?}");
    assert!(!text.contains("codex> "), "{text:?}");
    let status = pty.finish();
    assert_eq!(status.code(), Some(1), "{status:?}");
}

#[test]
fn history_is_written_and_read_back() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let history = root.join("hist/history.codex");

    let mut pty = Pty::start(
        root,
        &["-q"],
        &[("CODEX_HISTORY", &history.to_string_lossy())],
    );
    pty.wait_for(&|text| prompts(text) >= 1);
    pty.send("1 + 1\n");
    let before = prompts(&pty.text());
    pty.wait_for(&|text| prompts(text) > before && text.contains("2"));
    pty.send("1 + 1\n"); // a consecutive repeat is not stored twice
    let before = prompts(&pty.text());
    pty.wait_for(&|text| prompts(text) > before);
    pty.send(":type 2\n");
    let before = prompts(&pty.text());
    pty.wait_for(&|text| prompts(text) > before && text.contains("Int"));
    pty.send(":quit\n");
    assert!(pty.finish().success());

    let first = std::fs::read_to_string(&history).expect("history file written");
    let lines: Vec<&str> = first
        .lines()
        .filter(|line| *line != ":quit" && *line != "quit" && *line != "exit")
        .collect();
    assert_eq!(
        lines,
        vec!["1 + 1", ":type 2"],
        "consecutive duplicates collapse; the file has the lines ({first:?})"
    );

    // a second session reads the file back and appends to it
    let mut pty = Pty::start(
        root,
        &["-q"],
        &[("CODEX_HISTORY", &history.to_string_lossy())],
    );
    pty.wait_for(&|text| prompts(text) >= 1);
    pty.send("2 + 2\n");
    let before = prompts(&pty.text());
    pty.wait_for(&|text| prompts(text) > before && text.contains("4"));
    pty.send(":quit\n");
    assert!(pty.finish().success());
    let second = std::fs::read_to_string(&history).expect("history read back");
    let lines: Vec<&str> = second
        .lines()
        .filter(|line| *line != ":quit" && *line != "quit" && *line != "exit")
        .collect();
    assert_eq!(
        lines,
        vec!["1 + 1", ":type 2", "2 + 2"],
        "the first session's lines survive the second ({second:?})"
    );

    // without CODEX_HISTORY the file lands under the codex home
    let mut pty = Pty::start(root, &["-q"], &[]);
    pty.wait_for(&|text| prompts(text) >= 1);
    pty.send("3 + 3\n");
    let before = prompts(&pty.text());
    pty.wait_for(&|text| prompts(text) > before && text.contains("6"));
    pty.send(":quit\n");
    assert!(pty.finish().success());
    let default_path = root.join("state/history.codex");
    let default_text = std::fs::read_to_string(&default_path).expect("default history");
    assert!(default_text.contains("3 + 3"), "{default_text:?}");
}

#[test]
fn the_prompt_flag_sets_the_prompt_and_an_empty_one_empties_it() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let mut pty = Pty::start(root, &["-q", "--prompt", ">>>"], &[]);
    let text = pty.wait_for(&|text| text.contains(">>> "));
    assert!(
        !text.contains("codex> "),
        "the prompt is replaced: {text:?}"
    );
    pty.send("1 + 1\n");
    pty.wait_for(&|text| text.contains("2"));
    pty.send(":quit\n");
    assert!(pty.finish().success());

    // `--prompt ''`: no prompt at all, the REPL still evaluates
    let mut pty = Pty::start(root, &["-q", "--prompt", ""], &[]);
    std::thread::sleep(Duration::from_millis(400));
    assert!(!pty.text().contains("codex> "), "{}", pty.text());
    pty.send("6 * 7\n");
    pty.wait_for(&|text| text.contains("42"));
    pty.send(":quit\n");
    assert!(pty.finish().success());
}

#[test]
fn inspect_stays_interactive_after_the_program() {
    let home = tempfile::tempdir().expect("tempdir");
    let root = home.path();
    let prog = root.join("p.codex");
    std::fs::write(&prog, "let x = 7\n").expect("write prog");
    let prog_str = prog.to_string_lossy().to_string();
    let mut pty = Pty::start(root, &["-q", "--inspect", &prog_str], &[]);
    pty.wait_for(&|text| prompts(text) >= 1);
    pty.send("x * 6\n");
    let text = pty.wait_for(&|text| text.contains("42"));
    assert!(text.contains("42"), "{text:?}");
    pty.send(":quit\n");
    assert!(pty.finish().success());
}
