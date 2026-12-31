//! T182 (ORD-178) TUI wiring B — CLI surface: the live lazygit pane through the PTY relay (a
//! fake `lazygit` on PATH) and the clean report when it is absent, the location cursor in the
//! harness screen (prompt and bars), the nerd-font tier offered by `config fonts install`, and
//! the frame-budget bench mode.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    work: PathBuf,
    state: PathBuf,
    config: PathBuf,
    sessions: PathBuf,
    bin: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        // canonicalize so the fixture HOME matches the resolved work path (`~` abbreviation)
        let home = fs::canonicalize(dir.path()).expect("canonical");
        let work = home.join("work");
        let state = home.join("state");
        let config = home.join("config");
        let sessions = home.join("sessions");
        let bin = home.join("bin");
        for path in [&work, &state, &config, &sessions, &bin] {
            fs::create_dir_all(path).expect("dir");
        }
        Self {
            _dir: dir,
            home,
            work,
            state,
            config,
            sessions,
            bin,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
        command
            .args(args)
            .current_dir(&self.work)
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("CODEX_CONFIG_HOME", self.config.join("codex"))
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_SESSION_DIR", &self.sessions)
            .env("PATH", "/usr/bin:/bin");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("run codex")
    }

    /// Put an executable script on the fake PATH.
    fn fake_program(&self, name: &str, body: &str) -> PathBuf {
        let path = self.bin.join(name);
        fs::write(&path, body).expect("script");
        let mut perms = fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).expect("chmod");
        path
    }
}

#[test]
fn lazygit_runs_in_the_pane_through_the_pty_relay_and_absent_reports_cleanly() {
    // with a fake lazygit on PATH the trigger spawns it in the pane and the pane shows its output
    let fixture = Fixture::new();
    fixture.fake_program(
        "lazygit",
        "#!/bin/sh\nprintf 'lazygit fake ready\\n'\nsleep 0.3\nprintf 'lazygit fake done\\n'\n",
    );
    let path = format!("{}:/usr/bin:/bin", fixture.bin.display());
    let run = fixture
        .command(&[
            "tui",
            "--harness",
            "cmd:git; tick:400; tick:600; tick:600",
            "--snapshot",
            "96x28",
        ])
        .env("PATH", &path)
        .output()
        .expect("run tui harness");
    assert!(
        run.status.success(),
        "harness: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let screen = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(
        screen.contains("lazygit fake ready") || screen.contains("lazygit fake done"),
        "the pane shows lazygit's output:\n{screen}"
    );
    assert!(
        screen.contains("lazygit") && !screen.contains("not found on PATH"),
        "the program ran:\n{screen}"
    );

    // absent: the trigger reports it cleanly, no panic, the workspace still runs
    let fixture = Fixture::new();
    let run = fixture.run(&[
        "tui",
        "--harness",
        "cmd:git; tick:200; quit",
        "--snapshot",
        "96x28",
    ]);
    assert!(run.status.success(), "no panic without lazygit");
    let screen = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(
        screen.contains("lazygit not found on PATH"),
        "the absent report:\n{screen}"
    );
}

#[test]
fn the_location_cursor_shows_in_the_harness_prompt_and_bars() {
    let fixture = Fixture::new();
    let run = fixture.run(&["tui", "--harness", "keys:ls\\n", "--snapshot", "100x28"]);
    assert!(run.status.success());
    let screen = String::from_utf8_lossy(&run.stdout).to_string();
    // the prompt carries the location cursor's fs notation (with the home abbreviation)
    assert!(
        screen.contains("▸ ~/work"),
        "location cursor in the prompt:\n{screen}"
    );
    // the bars carry the loc segment and the abbreviated dir
    assert!(screen.contains("~/work"), "abbreviated dir:\n{screen}");
    assert!(screen.contains("entries"), "tree segment:\n{screen}");
    // snapshot mode keeps the deterministic placeholder values
    let snapshot = fixture.run(&["tui", "--snapshot", "90x24"]);
    let text = String::from_utf8_lossy(&snapshot.stdout);
    assert!(text.contains("/Users/mds/codex-engine"), "{text}");
    assert!(!text.contains("▸ ~/work"), "{text}");
}

#[test]
fn config_fonts_install_offers_the_nerd_tier_with_an_external_fetch() {
    let fixture = Fixture::new();
    // the offer: metadata only, consent required, no payload bundled
    let offer = fixture.run(&[
        "config",
        "fonts",
        "install",
        "--family",
        "JetBrains Mono",
        "--nerd-tier",
    ]);
    let text = String::from_utf8_lossy(&offer.stdout).to_string();
    assert!(text.contains("nerd tier"), "offer:\n{text}");
    assert!(text.contains("nerd-fonts/releases"), "source:\n{text}");
    assert!(
        text.contains("payload bundled in this build: false"),
        "{text}"
    );
    assert!(text.contains("consent: required"), "{text}");
    // consent without a payload: the external fetch is reported, nothing is installed
    let yes = fixture.run(&[
        "config",
        "fonts",
        "install",
        "--family",
        "JetBrains Mono",
        "--nerd-tier",
        "--yes",
    ]);
    assert_eq!(yes.status.code(), Some(1));
    let err = String::from_utf8_lossy(&yes.stderr).to_string();
    assert!(
        err.contains("external fetch from https://github.com/ryanoasis/nerd-fonts/releases"),
        "stderr: {err}"
    );
    // the dry run through the stub installer still works and echoes the offer
    let stub = fixture.home.join("stub");
    let dry = fixture.run(&[
        "config",
        "fonts",
        "install",
        "--family",
        "JetBrains Mono",
        "--nerd-tier",
        "--yes",
        "--stub-root",
        stub.to_str().unwrap_or("."),
    ]);
    let dry_text = String::from_utf8_lossy(&dry.stdout).to_string();
    assert!(dry.status.success(), "dry run: {dry_text}");
    assert!(dry_text.contains("nerd tier"), "{dry_text}");
    assert!(stub.is_dir(), "the stub installer wrote its root");
    // the theme lint is unchanged: every builtin theme still passes the AA check
    let check = fixture.run(&["config", "theme", "check"]);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stdout)
    );
    let check_text = String::from_utf8_lossy(&check.stdout).to_string();
    let aa_ok = check_text
        .lines()
        .filter(|line| line.ends_with(": AA ok"))
        .count();
    assert_eq!(
        aa_ok, 25,
        "every builtin theme still passes AA: {check_text}"
    );
    let passthrough = check_text
        .lines()
        .filter(|line| line.contains("passthrough"))
        .count();
    assert_eq!(passthrough, 2, "{check_text}");
}

#[test]
fn the_frame_budget_bench_renders_the_wired_workspace_and_reports_milliseconds() {
    let fixture = Fixture::new();
    let run = fixture.run(&["tui", "--bench-frames", "30", "--snapshot", "120x40"]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(text.contains("frame budget: 30 frames at 120x40"), "{text}");
    assert!(text.contains("avg"), "{text}");
    assert!(text.contains("p95"), "{text}");
    assert!(text.contains("budget 16.7 ms"), "{text}");
    // the bench did not leave a session behind (no session root recording)
    let sessions: Vec<_> = fs::read_dir(&fixture.sessions)
        .expect("sessions")
        .flatten()
        .collect();
    assert!(
        sessions.is_empty(),
        "no session from the bench: {sessions:?}"
    );
    let _ = Path::new(".");
}
