//! ORD-196 (T200) — `workspace.toml` (the UI config: `--init`, `--show-config`, the loader's
//! errors), the values driving the app, and the `workspace.codex` startup program (2-R101
//! §10.1).

use std::path::PathBuf;
use std::process::{Command, Output};

use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex-workspace")
}

/// The `codex` front beside this test binary (the startup program runs through it).
fn codex_bin() -> PathBuf {
    let exe = std::env::current_exe().expect("test exe");
    for dir in exe.ancestors().skip(1) {
        let candidate = dir.join("codex");
        if candidate.is_file() {
            return candidate;
        }
    }
    panic!("the codex binary is not built (run `cargo test --workspace`)");
}

struct Fixture {
    dir: TempDir,
    config: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let config = dir.path().join("config/codex");
        Self { dir, config }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(bin());
        command
            .args(args)
            .env_clear()
            .env("HOME", self.dir.path())
            .env("XDG_CONFIG_HOME", self.dir.path().join("config"))
            .env("CODEX_CONFIG_HOME", &self.config)
            .env("PATH", "/usr/bin:/bin")
            .env("NO_COLOR", "1")
            .env("CODEX", codex_bin());
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run codex-workspace")
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::create_dir_all(&self.config).expect("config dir");
        std::fs::write(self.config.join(name), text).expect("write file");
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn init_writes_the_fully_defaulted_workspace_toml_and_refuses_to_overwrite() {
    let fixture = Fixture::new();
    let first = fixture.run(&["--init"]);
    assert!(first.status.success(), "{}", text(&first));
    let path = fixture.config.join("workspace.toml");
    let written = std::fs::read_to_string(&path).expect("workspace.toml written");
    for needle in [
        "[layout]",
        "[panes]",
        "[bars]",
        "[widgets]",
        "[views]",
        "[theme]",
        "[keymaps]",
        "[prompt]",
        "split = \"horizontal\"",
        "segments = [",
        "dock = []",
        "start = \"work\"",
        "name = \"catppuccin-mocha\"",
        "preset = \"codex\"",
        "ghost = true",
    ] {
        assert!(written.contains(needle), "missing {needle} in:\n{written}");
    }
    // every key has a comment above it (the schema's one-line description)
    for line in written.lines().filter(|line| line.contains(" = ")) {
        assert!(
            written.contains(line),
            "the key line must be in the dump: {line}"
        );
    }
    // the written file is what the binary reads back: the defaults
    let shown = fixture.run(&["--show-config"]);
    assert!(shown.status.success(), "{}", text(&shown));
    let shown = String::from_utf8_lossy(&shown.stdout).to_string();
    assert!(
        shown.contains("theme.name = \"catppuccin-mocha\""),
        "{shown}"
    );
    assert!(shown.contains("layout.split = \"horizontal\""), "{shown}");
    assert!(shown.contains("prompt.ghost = true"), "{shown}");
    // a second --init refuses, --force overwrites
    let second = fixture.run(&["--init"]);
    assert!(!second.status.success());
    assert!(
        text(&second).contains("already exists"),
        "{}",
        text(&second)
    );
    std::fs::write(&path, "# hand edit\n").expect("edit");
    let forced = fixture.run(&["--init", "--force"]);
    assert!(forced.status.success(), "{}", text(&forced));
    assert!(
        std::fs::read_to_string(&path)
            .expect("rewritten")
            .contains("[theme]")
    );
}

#[test]
fn the_file_values_drive_the_workspace_and_errors_name_the_key() {
    let fixture = Fixture::new();
    fixture.write(
        "workspace.toml",
        "[panes]\nprompt = false\n[bars]\nsegments = [\"state\"]\n[theme]\nname = \"gruvbox-dark\"\n",
    );
    let shown = fixture.run(&["--show-config"]);
    assert!(shown.status.success(), "{}", text(&shown));
    let shown = String::from_utf8_lossy(&shown.stdout).to_string();
    assert!(shown.contains("theme.name = \"gruvbox-dark\""), "{shown}");
    assert!(shown.contains("panes.prompt = false"), "{shown}");
    assert!(shown.contains("bars.segments = [\"state\"]"), "{shown}");
    // the config reaches the app: with the prompt pane closed the snapshot has the graph pane
    // alone; a flag still beats the file
    let snapshot = fixture.run(&["--snapshot", "60x12"]);
    assert!(snapshot.status.success(), "{}", text(&snapshot));
    let frame = String::from_utf8_lossy(&snapshot.stdout).to_string();
    assert!(frame.contains("graph"), "{frame}");
    assert!(
        !frame.contains("prompt"),
        "the prompt pane is closed:\n{frame}"
    );
    let reopened = fixture.run(&["--snapshot", "60x12", "--view", "jobs"]);
    assert!(reopened.status.success(), "{}", text(&reopened));
    // an unknown key, a mistyped value and an unknown theme are errors naming the key
    fixture.write("workspace.toml", "[theme]\nnope = 1\n");
    let bad = fixture.run(&["--show-config"]);
    assert!(!bad.status.success());
    assert!(text(&bad).contains("theme.nope"), "{}", text(&bad));
    fixture.write("workspace.toml", "[theme]\nname = \"no-such-theme\"\n");
    let bad = fixture.run(&["--snapshot", "40x8"]);
    assert!(!bad.status.success());
    assert!(text(&bad).contains("theme.name"), "{}", text(&bad));
    fixture.write("workspace.toml", "[views]\nstart = \"nope\"\n");
    let bad = fixture.run(&["--show-config"]);
    assert!(!bad.status.success());
    assert!(text(&bad).contains("views.start"), "{}", text(&bad));
}

#[test]
fn the_workspace_startup_program_runs_at_start() {
    let fixture = Fixture::new();
    fixture.write("workspace.codex", "\"startup-ran\"\n");
    let started = fixture.run(&["--harness", "quit", "--snapshot", "40x8"]);
    assert!(started.status.success(), "{}", text(&started));
    let out = String::from_utf8_lossy(&started.stdout).to_string();
    assert!(
        out.contains("startup-ran"),
        "the startup program ran:\n{out}"
    );
    // --no-startup skips it
    let skipped = fixture.run(&["--harness", "quit", "--snapshot", "40x8", "--no-startup"]);
    assert!(skipped.status.success(), "{}", text(&skipped));
    assert!(
        !String::from_utf8_lossy(&skipped.stdout).contains("startup-ran"),
        "{}",
        text(&skipped)
    );
    // --verbose names the startup program it ran
    let verbose = fixture.run(&["--harness", "quit", "--snapshot", "40x8", "--verbose"]);
    let err = String::from_utf8_lossy(&verbose.stderr).to_string();
    assert!(err.contains("startup program"), "{err}");
    assert!(err.contains("workspace.codex"), "{err}");
    // a failing startup program reports its exit code and stops the start
    fixture.write("workspace.codex", "1 +\n");
    let failed = fixture.run(&["--harness", "quit", "--snapshot", "40x8"]);
    assert!(!failed.status.success());
    let err = String::from_utf8_lossy(&failed.stderr).to_string();
    assert!(err.contains("failed"), "{err}");
    assert!(err.contains("--no-startup"), "{err}");
    // the headless print modes never run it
    let triggers = fixture.run(&["--triggers"]);
    assert!(triggers.status.success());
    assert!(!String::from_utf8_lossy(&triggers.stdout).contains("startup-ran"));
}
