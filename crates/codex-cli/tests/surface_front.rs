//! ORD-196 (T200) — the `i` surface is the workspace front: `codex i`, `codex --interactive`
//! and the hidden alias `codex tui` exec the sibling `codex-workspace` binary and pass every
//! argument through; a missing workspace binary is the typed `E_WORKSPACE_DOWN` with the build
//! hint (2-R101 §9.3).

use std::path::PathBuf;
use std::process::{Command, Output};

fn codex() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

/// The `codex-workspace` binary beside the `codex` binary (`target/debug/`).
fn workspace_bin() -> PathBuf {
    let codex = PathBuf::from(codex());
    let sibling = codex.with_file_name("codex-workspace");
    assert!(
        sibling.is_file(),
        "the codex-workspace binary is not built at {} (run `cargo test --workspace`)",
        sibling.display()
    );
    sibling
}

fn run(home: &std::path::Path, program: &str, args: &[&str]) -> Output {
    Command::new(program)
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("CODEX_CONFIG_HOME", home.join("config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", "/usr/bin:/bin")
        .env("NO_COLOR", "1")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run")
}

#[test]
fn codex_i_and_interactive_exec_the_workspace_front() {
    let home = tempfile::tempdir().expect("tempdir");
    let workspace = workspace_bin();
    let workspace = workspace.display().to_string();
    for args in [
        vec!["i", "--snapshot", "40x8"],
        vec!["--interactive", "--snapshot", "40x8"],
        vec!["tui", "--snapshot", "40x8"],
    ] {
        let through = run(home.path(), codex(), &args);
        assert!(
            through.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&through.stderr)
        );
        let direct = run(home.path(), &workspace, &["--snapshot", "40x8"]);
        assert!(direct.status.success());
        assert_eq!(
            String::from_utf8_lossy(&through.stdout),
            String::from_utf8_lossy(&direct.stdout),
            "{args:?} must be the workspace binary's own output"
        );
    }
    // the pid is the workspace's own (exec, not spawn): `--version` is the workspace's version
    let version = run(home.path(), codex(), &["i", "--version"]);
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        format!("codex-workspace {}", env!("CARGO_PKG_VERSION"))
    );
    // the exit code passes through
    let bad = run(home.path(), codex(), &["i", "--no-such-flag"]);
    assert_eq!(bad.status.code(), Some(2));
    let err = String::from_utf8_lossy(&bad.stderr);
    assert!(err.contains("unknown option"), "{err}");
}

#[test]
fn a_missing_workspace_binary_is_workspace_down_with_the_build_hint() {
    let home = tempfile::tempdir().expect("tempdir");
    let output = Command::new(codex())
        .args(["i", "--snapshot", "40x8"])
        .env("HOME", home.path())
        .env("CODEX_WORKSPACE", "/nonexistent/codex-workspace-missing")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run codex i");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("E_WORKSPACE_DOWN: "), "{stderr}");
    assert!(stderr.contains("hint:"), "{stderr}");
    assert!(
        stderr.contains("cargo build -p codex-workspace"),
        "{stderr}"
    );
}
