//! T116 `codex run` with `set` statements: the language write path through the same address
//! parser, plan/commit gate and one-re-plan rule as `codex set`; fish views, append/remove,
//! computed values, refusals, rollback and `--dry-run`.

use std::path::PathBuf;
use std::process::{Command, Output};

use tempfile::TempDir;

const ORIGINAL: &str = "# top comment
set -gx PATH /usr/local/bin /usr/bin /bin
# trailing comment
set -gx EDITOR vim
";

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    fish_config: PathBuf,
    config_home: PathBuf,
    state_dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let fish_config = home.join(".config/fish/config.fish");
        std::fs::create_dir_all(fish_config.parent().expect("parent")).expect("fish dir");
        std::fs::write(&fish_config, ORIGINAL).expect("fish config");
        let config_home = home.join("config/codex");
        std::fs::create_dir_all(config_home.join("fn")).expect("fn dir");
        let state_dir = home.join("state");
        Self {
            _dir: dir,
            home,
            fish_config,
            config_home,
            state_dir,
        }
    }

    fn fish_address(&self) -> String {
        format!("config.\"{}\".PATH", self.fish_config.display())
    }

    fn codex(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .current_dir(&self.home)
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .env("HOME", &self.home)
            .env("PWD", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("CODEX_CONFIG_HOME", &self.config_home)
            .env("CODEX_STATE_DIR", &self.state_dir)
            .output()
            .expect("run codex")
    }

    fn run_script(&self, name: &str, source: &str, extra: &[&str]) -> Output {
        let path = self.home.join(name);
        std::fs::write(&path, source).expect("write script");
        let mut args: Vec<String> = vec!["run".into(), path.to_string_lossy().into_owned()];
        args.extend(extra.iter().map(|arg| (*arg).to_string()));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        self.codex(&refs)
    }

    fn fish_text(&self) -> String {
        std::fs::read_to_string(&self.fish_config).expect("read fish config")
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
fn fish_append_remove_and_computed_value_through_the_gate() {
    let fixture = Fixture::new();
    let append = "set shell.fish.config.paths += \"/opt/bin\"\n\"one\"\n";
    assert_eq!(
        expect_ok(fixture.run_script("append.codex", append, &[])),
        "one\n"
    );
    let text = fixture.fish_text();
    assert!(text.contains("# top comment\n"), "{text}");
    assert!(text.contains("# trailing comment\n"), "{text}");
    assert!(
        text.contains("set -gx PATH /usr/local/bin /usr/bin /bin /opt/bin\n"),
        "{text}"
    );
    assert!(fixture.state_dir.join("epoch").exists(), "a commit exists");

    let remove = "set shell.fish.config.paths -= \"/usr/bin\"\n";
    assert_eq!(
        expect_ok(fixture.run_script("remove.codex", remove, &[])),
        ""
    );
    let text = fixture.fish_text();
    assert!(
        text.contains("set -gx PATH /usr/local/bin /bin /opt/bin\n"),
        "{text}"
    );
    assert!(text.contains("# trailing comment\n"), "{text}");

    let computed = format!(
        "set {} = \"b:a:c\".split(\":\") |> filter(x => x != \"b\") |> sort()\n",
        fixture.fish_address()
    );
    assert_eq!(
        expect_ok(fixture.run_script("computed.codex", &computed, &[])),
        ""
    );
    let text = fixture.fish_text();
    assert!(text.contains("set -gx PATH a c\n"), "{text}");
    assert!(text.contains("# top comment\n"), "{text}");
    assert!(text.contains("# trailing comment\n"), "{text}");
}

#[test]
fn rollback_cli_reverts_a_script_commit() {
    let fixture = Fixture::new();
    let address = fixture.fish_address();
    let script = format!("set {address} += \"/opt/bin\"\n");
    assert_eq!(
        expect_ok(fixture.run_script("append.codex", &script, &[])),
        ""
    );
    assert_ne!(fixture.fish_text(), ORIGINAL);
    let output = fixture.codex(&["rollback", &address]);
    let stdout = expect_ok(output);
    assert!(stdout.starts_with("rollback: "), "{stdout}");
    assert_eq!(fixture.fish_text(), ORIGINAL);
}

#[test]
fn refusals_and_failing_values_stop_the_script_with_span() {
    let fixture = Fixture::new();
    let nix = "set config.\"/nix/store/abc-config.fish\".PATH = [\"/opt/bin\"]\n";
    let error = expect_fail(fixture.run_script("nix.codex", nix, &[]));
    assert!(error.starts_with("E_MANAGED: "), "{error}");
    assert_span_line(&error, "at 1:1");

    let missing_path = fixture.home.join("missing.fish");
    let missing = format!("set config.\"{}\".PATH = \"/x\"\n", missing_path.display());
    let error = expect_fail(fixture.run_script("missing.codex", &missing, &[]));
    assert!(error.starts_with("E_NOT_FOUND: "), "{error}");
    assert_span_line(&error, "at 1:1");
    assert!(!missing_path.exists(), "M1 never creates files");

    let error = expect_fail(fixture.run_script("bare.codex", "set x = 1\n", &[]));
    assert!(error.starts_with("E_VALIDATION: "), "{error}");
    assert!(error.contains("local binding"), "{error}");
    assert_span_line(&error, "at 1:5");

    let failing_value = format!("set {} = missing_name\n", fixture.fish_address());
    let error = expect_fail(fixture.run_script("value.codex", &failing_value, &[]));
    assert!(error.starts_with("E_NOT_FOUND: "), "{error}");
    let col = failing_value
        .find("missing_name")
        .expect("missing_name in the failing script")
        + 1;
    assert_span_line(&error, &format!("at 1:{col}"));
    assert_eq!(fixture.fish_text(), ORIGINAL);
    assert!(
        !fixture.state_dir.join("epoch").exists(),
        "no write plan/commit for a failing value expression"
    );
}

fn assert_span_line(error: &str, span: &str) {
    let expected = format!("  {span}");
    assert!(
        error.lines().any(|line| line == expected),
        "expected exact span line {expected:?} in:\n{error}"
    );
}

#[test]
fn dry_run_prints_the_set_plan_and_does_not_write() {
    let fixture = Fixture::new();
    let script = format!(
        "set {} += \"/opt/bin\"\n\"after\"\n",
        fixture.fish_address()
    );
    let output = fixture.run_script("dry.codex", &script, &["--dry-run"]);
    let stdout = expect_ok(output);
    assert!(stdout.contains("dry-run: append root.PATH on "), "{stdout}");
    assert!(stdout.contains(" (fish)\n"), "{stdout}");
    assert!(stdout.contains("  anchor: "), "{stdout}");
    assert!(stdout.contains("  + set -gx PATH "), "{stdout}");
    assert!(stdout.contains("  nothing written (dry-run)\n"), "{stdout}");
    assert!(stdout.ends_with("after\n"), "{stdout}");
    assert_eq!(fixture.fish_text(), ORIGINAL);
    assert!(
        !fixture.state_dir.join("epoch").exists(),
        "dry-run must not commit"
    );
}
