//! T117 M1.5 exit script: `examples/m15-exit.codex` runs end-to-end in a temp HOME —
//! `bin.ls -l` lines parsed, sorted by size, filtered by regex, the largest matching name
//! written through the write gate; comments stay intact and `codex rollback` restores the file.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

const FISH_ORIGINAL: &str = "# top comment
set -gx PATH /usr/local/bin /usr/bin /bin
# trailing comment
set -gx EDITOR vim
";

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

fn exit_script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/m15-exit.codex")
        .canonicalize()
        .expect("examples/m15-exit.codex exists")
}

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    listing: PathBuf,
    fish_config: PathBuf,
    config_home: PathBuf,
    state_dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let listing = home.join("listing");
        std::fs::create_dir_all(&listing).expect("listing dir");
        for (name, size) in [
            ("small.log", 10usize),
            ("spaced name.log", 30),
            ("large.log", 60),
            ("biggest.log", 100),
            ("tiny.txt", 5),
            ("medium.txt", 200),
        ] {
            std::fs::write(listing.join(name), vec![b'x'; size]).expect("fixture file");
        }
        let fish_config = home.join(".config/fish/config.fish");
        std::fs::create_dir_all(fish_config.parent().expect("parent")).expect("fish dir");
        std::fs::write(&fish_config, FISH_ORIGINAL).expect("fish config");
        let config_home = home.join("config/codex");
        std::fs::create_dir_all(config_home.join("fn")).expect("fn dir");
        let state_dir = home.join("state");
        Self {
            _dir: dir,
            home,
            listing,
            fish_config,
            config_home,
            state_dir,
        }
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

#[test]
fn m15_exit_script_lists_sorts_filters_writes_and_rolls_back() {
    let fixture = Fixture::new();
    let script = exit_script();
    let output = fixture.codex(&[
        "run",
        script.to_string_lossy().as_ref(),
        fixture.listing.to_string_lossy().as_ref(),
    ]);
    assert_eq!(
        expect_ok(output),
        "small.log\nspaced name.log\nlarge.log\nbiggest.log\n"
    );

    let fish = std::fs::read_to_string(&fixture.fish_config).expect("read fish config");
    assert!(fish.contains("# top comment\n"), "{fish}");
    assert!(fish.contains("# trailing comment\n"), "{fish}");
    assert!(
        fish.contains("set -gx PATH /usr/local/bin /usr/bin /bin biggest.log\n"),
        "{fish}"
    );
    assert!(fish.contains("set -gx EDITOR vim\n"), "{fish}");

    assert!(
        fixture.state_dir.join("epoch").exists(),
        "a commit epoch exists under the state dir"
    );
    let snapshots = fixture.state_dir.join("snapshots");
    let snapshot_count = std::fs::read_dir(&snapshots)
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert!(snapshot_count >= 1, "at least one snapshot was written");

    let rollback = fixture.codex(&["rollback", "shell.fish.config.paths"]);
    let rollback_out = expect_ok(rollback);
    assert!(rollback_out.starts_with("rollback: "), "{rollback_out}");
    let restored = std::fs::read_to_string(&fixture.fish_config).expect("read restored fish");
    assert_eq!(restored, FISH_ORIGINAL);
}
