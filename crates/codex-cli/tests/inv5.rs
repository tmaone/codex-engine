//! ORD-108 Part B — INV5: two concurrent `codex set` processes on two keys of one file both land;
//! neither overwrites the other's key. Alignment: the two children are spawned back-to-back
//! (there is no hook inside the CLI to wait on a barrier); each child that exits with a CAS
//! `E_CONFLICT` or `E_BUSY` is retried, at most 5 attempts, with the same arguments.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_codex");

struct Env {
    _dir: TempDir,
    home: PathBuf,
    state: PathBuf,
}

impl Env {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let state = dir.path().join("state");
        fs::create_dir_all(&home).unwrap();
        let home = fs::canonicalize(&home).unwrap();
        Self {
            _dir: dir,
            home,
            state,
        }
    }

    fn command(&self, file: &Path, cell: &str, value: &str) -> Command {
        let addr = format!("config.\"{}\".{cell}", file.display());
        let mut cmd = Command::new(BIN);
        cmd.arg("set")
            .arg(addr)
            .arg("=")
            .arg(value)
            .arg("--json")
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_AGENT", "inv5")
            // Capture both streams: inherited stdio left `wait_with_output()` empty, hiding
            // the child's reason and misclassifying a retriable E_BUSY as a failure (CI
            // 52682324798, ORD-110d).
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }
}

fn wait(child: Child) -> Output {
    child.wait_with_output().expect("wait child")
}

#[test]
fn inv5_two_processes_on_two_keys_both_land() {
    let env = Env::new();
    let path = env.home.join("app.json");
    fs::write(&path, "{\n  \"k1\": 0,\n  \"k2\": 0\n}\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

    let mut done = [false, false];
    let specs: [(&str, &str); 2] = [("k1", "1"), ("k2", "2")];
    for attempt in 1..=6 {
        let mut children: Vec<Option<Child>> = Vec::new();
        for (index, (cell, value)) in specs.iter().enumerate() {
            if done[index] {
                children.push(None);
            } else {
                children.push(Some(
                    env.command(&path, cell, value).spawn().expect("spawn"),
                ));
            }
        }
        let mut outputs: Vec<Option<Output>> = Vec::new();
        for child in children {
            outputs.push(child.map(wait));
        }
        // A retry must be diagnosable from the CI log: print both children's streams whenever
        // either child failed, before classifying the output.
        if outputs.iter().flatten().any(|out| !out.status.success()) {
            eprintln!("attempt {attempt}: child diagnostics (both children):");
            for (index, out) in outputs.iter().enumerate() {
                if let Some(out) = out {
                    eprintln!(
                        "  {} ({}): status={} stdout={:?} stderr={:?}",
                        specs[index].0,
                        specs[index].1,
                        out.status,
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
            }
        }
        let mut retried = false;
        for (index, output) in outputs.into_iter().enumerate() {
            let Some(out) = output else { continue };
            if out.status.success() {
                done[index] = true;
                continue;
            }
            let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
            let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
            let retriable = stderr.starts_with("E_CONFLICT: ") || stderr.starts_with("E_BUSY: ");
            assert!(
                retriable,
                "attempt {attempt}: unexpected failure for {}: stderr={stderr:?} stdout={stdout:?}",
                specs[index].0
            );
            assert!(attempt < 6, "retries exhausted for {}", specs[index].0);
            retried = true;
        }
        if retried {
            // Let the other process release the lock before the retry.
            std::thread::sleep(Duration::from_millis(30));
        }
        if done.iter().all(|d| *d) {
            break;
        }
    }
    assert!(done.iter().all(|d| *d), "both processes must land");

    // Both keys are present and neither overwrote the other.
    let bytes = fs::read(&path).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("the file parses");
    assert_eq!(json["k1"], 1);
    assert_eq!(json["k2"], 2);
    // No stray temp file in the target's directory.
    for entry in fs::read_dir(&env.home).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(
            !(name.starts_with(".codex.") && name.ends_with(".tmp")),
            "leftover temp file: {name}"
        );
    }
    // Exactly two commits were published (a conflicted attempt publishes nothing).
    let state = codex_write::StateDir::at(&env.state).unwrap();
    assert_eq!(state.read_epoch().unwrap(), 2);
}
