//! T115 `codex run` end-to-end: value printing, `--json`, errors + spans, `args`, shebang,
//! `bin.*` argv-only external calls, L1 line pipelines, status chains, redirects, refusals,
//! `--dry-run`, and `E_BUDGET`.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};

use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    config_home: PathBuf,
    state_dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let config_home = home.join("config/codex");
        let state_dir = home.join("state");
        std::fs::create_dir_all(config_home.join("fn")).expect("fn dir");
        std::fs::create_dir_all(&state_dir).expect("state dir");
        Self {
            _dir: dir,
            home,
            config_home,
            state_dir,
        }
    }

    fn script(&self, name: &str, source: &str) -> PathBuf {
        let path = self.home.join(name);
        std::fs::write(&path, source).expect("write script");
        path
    }

    fn path(&self, name: &str) -> PathBuf {
        self.home.join(name)
    }

    fn codex(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .current_dir(&self.home)
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .env("HOME", &self.home)
            .env("PWD", &self.home)
            .env("CODEX_CONFIG_HOME", &self.config_home)
            .env("CODEX_STATE_DIR", &self.state_dir)
            .output()
            .expect("run codex")
    }

    fn run_script(&self, name: &str, source: &str, extra: &[&str]) -> Output {
        let path = self.script(name, source);
        let mut args: Vec<String> = vec!["run".into(), path.to_string_lossy().into_owned()];
        args.extend(extra.iter().map(|arg| (*arg).to_string()));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        self.codex(&refs)
    }
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("utf-8 stdout")
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("utf-8 stderr")
}

fn expect_ok(output: Output) -> String {
    assert!(
        output.status.success(),
        "codex failed: status {:?}, stderr: {}",
        output.status.code(),
        stderr_of(&output)
    );
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr: {}",
        stderr_of(&output)
    );
    stdout_of(&output)
}

fn expect_fail(output: Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout: {}",
        stdout_of(&output)
    );
    stderr_of(&output)
}

#[test]
fn prints_values_null_and_json() {
    let fixture = Fixture::new();
    assert_eq!(
        expect_ok(fixture.run_script("value.codex", "1 + 2\n", &[])),
        "3\n"
    );
    assert_eq!(
        expect_ok(fixture.run_script("str.codex", "\"hi\"\n", &[])),
        "hi\n"
    );
    assert_eq!(
        expect_ok(fixture.run_script("null.codex", "null\n", &[])),
        ""
    );
    let json =
        expect_ok(fixture.run_script("json.codex", "{a: 1, b: [true, null]}\n", &["--json"]));
    assert_eq!(json, "{\"a\":1,\"b\":[true,null]}\n");
    let units = expect_ok(fixture.run_script("units.codex", "[1KB, 2s]\n", &["--json"]));
    assert_eq!(units, "[\"1KB\",\"2s\"]\n");
}

#[test]
fn args_binding_and_shebang_stripping() {
    let fixture = Fixture::new();
    let output = fixture.run_script(
        "args.codex",
        "#!/usr/bin/env codex-run\nargs\n",
        &["one", "two", "--flag"],
    );
    assert_eq!(expect_ok(output), "one\ntwo\n--flag\n");
    let empty = fixture.run_script("empty.codex", "args\n", &[]);
    assert_eq!(expect_ok(empty), "[]\n");
    let empty_json = fixture.run_script("emptyj.codex", "args\n", &["--json"]);
    assert_eq!(expect_ok(empty_json), "[]\n");
    let error = expect_fail(fixture.run_script(
        "bad.codex",
        "#!/usr/bin/env codex-run\nundefined_name\n",
        &[],
    ));
    assert!(error.contains("E_NOT_FOUND"), "{error}");
    assert_span_line(&error, "at 2:1");
}

#[test]
fn errors_report_code_message_and_span_with_exit_one() {
    let fixture = Fixture::new();
    let error = expect_fail(fixture.run_script("err.codex", "let a = 1\nb\n", &[]));
    assert!(error.starts_with("E_NOT_FOUND: "), "{error}");
    assert_span_line(&error, "at 2:1");
    let budget = expect_fail(fixture.run_script("loop.codex", "while true { }\n", &[]));
    assert!(budget.starts_with("E_BUDGET: "), "{budget}");
    assert!(budget.contains("at 1:"), "{budget}");
}

fn assert_span_line(error: &str, span: &str) {
    let expected = format!("  {span}");
    assert!(
        error.lines().any(|line| line == expected),
        "expected exact span line {expected:?} in:\n{error}"
    );
}

#[test]
fn echo_printf_and_argv_without_shell_splitting() {
    let fixture = Fixture::new();
    let echo = fixture.run_script("echo.codex", "bin.echo(\"a; b\")\n", &[]);
    assert_eq!(expect_ok(echo), "a; b\n");
    let printf = fixture.run_script("printf.codex", "bin.printf(\"%s\\n\", \"a\")\n", &[]);
    assert_eq!(expect_ok(printf), "a\n");
    let no_newline = fixture.run_script("printf2.codex", "bin.printf(\"%s\", \"a\")\n", &[]);
    assert_eq!(expect_ok(no_newline), "a\n");
}

#[test]
fn l1_line_stream_pipeline_grep_and_wc() {
    let fixture = Fixture::new();
    let source = "let lines = \"x1\\ny\\nx2\\n\".lines()\nlines |> bin.grep(\"x\") |> bin.wc(-l)\n";
    let out = expect_ok(fixture.run_script("pipe.codex", source, &[]));
    assert_eq!(out.trim(), "2", "{out:?}");
}

#[test]
fn nonzero_exit_missing_binary_and_status_chains() {
    let fixture = Fixture::new();
    let error = expect_fail(fixture.run_script("false.codex", "bin.false\n", &[]));
    assert!(
        error.starts_with("E_VALIDATION: command `false` exited with status 1"),
        "{error}"
    );
    assert_span_line(&error, "at 1:1");

    let stderr_tail = expect_fail(fixture.run_script(
        "stderr.codex",
        "bin.sh(\"-c\", \"printf oops >&2; exit 3\")\n",
        &[],
    ));
    assert!(stderr_tail.contains("status 3"), "{stderr_tail}");
    assert!(stderr_tail.contains("oops"), "{stderr_tail}");

    let missing = expect_fail(fixture.run_script(
        "missing.codex",
        "bin.definitely_missing_binary_xyz()\n",
        &[],
    ));
    assert!(missing.starts_with("E_NOT_FOUND: "), "{missing}");
    assert!(
        missing.contains("definitely_missing_binary_xyz"),
        "{missing}"
    );

    let and = fixture.run_script("and.codex", "bin.false && bin.true\n", &[]);
    assert_eq!(expect_ok(and), "false\n");
    let or = fixture.run_script("or.codex", "bin.true || bin.false\n", &[]);
    assert_eq!(expect_ok(or), "true\n");
    let not = fixture.run_script("not.codex", "!bin.false\n", &[]);
    assert_eq!(expect_ok(not), "true\n");

    let marker = fixture.path("touched.txt");
    let marker_str = marker.to_string_lossy().into_owned();
    let chain =
        format!("bin.false && bin.touch({marker_str:?})\nbin.true || bin.touch({marker_str:?})\n");
    let short = fixture.run_script("short.codex", &chain, &[]);
    assert_eq!(expect_ok(short), "true\n");
    assert!(!marker.exists(), "short-circuit must not execute touch");
}

#[test]
fn redirects_in_out_append_and_refusals() {
    let fixture = Fixture::new();
    let target = fixture.path("out.txt");
    let target_str = target.to_string_lossy().into_owned();
    let write = format!("bin.printf(\"hello\\n\") > {target_str:?}\n");
    let out = fixture.run_script("write.codex", &write, &[]);
    assert_eq!(expect_ok(out), "");
    assert_eq!(std::fs::read_to_string(&target).expect("read"), "hello\n");
    let mode = std::fs::metadata(&target)
        .expect("stat")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "redirect creates 0600, got {mode:o}");

    let append = format!("bin.printf(\"world\\n\") >> {target_str:?}\n");
    let out = fixture.run_script("append.codex", &append, &[]);
    assert_eq!(expect_ok(out), "");
    assert_eq!(
        std::fs::read_to_string(&target).expect("read"),
        "hello\nworld\n"
    );

    let read = format!("bin.cat() < {target_str:?}\n");
    let out = fixture.run_script("read.codex", &read, &[]);
    assert_eq!(expect_ok(out), "hello\nworld\n");

    let cmd_target = fixture.path("cmd.txt");
    let cmd_str = cmd_target.to_string_lossy().into_owned();
    let cmd_script = format!("printf \"cmd\\n\" > {cmd_str:?}\n");
    let out = fixture.run_script("cmdwrite.codex", &cmd_script, &[]);
    assert_eq!(expect_ok(out), "true\n");
    assert_eq!(std::fs::read_to_string(&cmd_target).expect("read"), "cmd\n");

    let refusal = fixture.run_script(
        "nix.codex",
        "bin.echo(\"no\") > \"/nix/store/abc123-source/file\"\n",
        &[],
    );
    let error = expect_fail(refusal);
    assert!(error.contains("nix/store"), "{error}");
    assert!(
        error.starts_with("E_MANAGED: ") || error.starts_with("E_FORBIDDEN: "),
        "{error}"
    );
}

#[test]
fn dry_run_prints_argv_cwd_and_redirect_plans_without_executing() {
    let fixture = Fixture::new();
    let target = fixture.path("dry-out.txt");
    let target_str = target.to_string_lossy().into_owned();
    let source = format!("bin.echo(\"hello\") > {target_str:?}\n42\n");
    let path = fixture.script("dry.codex", &source);
    let out = fixture.codex(&["run", "--dry-run", path.to_string_lossy().as_ref()]);
    let stdout = expect_ok(out);
    assert!(stdout.contains("dry-run: bin.echo"), "{stdout}");
    assert!(stdout.contains("\"hello\""), "{stdout}");
    assert!(stdout.contains("cwd="), "{stdout}");
    assert!(stdout.contains("stdout >"), "{stdout}");
    assert!(stdout.contains("42\n"), "{stdout}");
    assert!(
        !target.exists(),
        "dry-run must not create the redirect target"
    );
}

#[test]
fn stdlib_and_builtins_run_through_codex_run() {
    let fixture = Fixture::new();
    let out = fixture.run_script(
        "stdlib.codex",
        "[1, 2, 3] |> map(x => x * 2) |> sum()\n",
        &[],
    );
    assert_eq!(expect_ok(out), "12\n");
}
