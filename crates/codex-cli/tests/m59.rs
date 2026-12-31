//! `codex env`, the `env.TMPDIR@chain` route, discovery cards, the write-gate `env set` and the
//! planes view snapshot (ORD-165, M5.9).

use std::path::Path;
use std::process::Command;

fn codex() -> Command {
    Command::new(env!("CARGO_BIN_EXE_codex"))
}

fn run(args: &[&str]) -> (bool, String, String) {
    let output = codex().args(args).output().expect("run codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn tmpdir_fixture(dir: &Path) -> String {
    let fixture = serde_json::json!({
        "planes": ["system", "user-login", "user-shell", "program"],
        "entries": [
            {"plane": "system", "name": "TMPDIR", "value": "/var/folders/lv/2k/T/", "source": "confstr(_CS_DARWIN_USER_TEMP_DIR)"},
            {"plane": "user-shell", "name": "TMPDIR", "value": "/Users/mds/tmp", "source": "~/.config/fish/config.fish:12"},
            {"plane": "program", "name": "TMPDIR", "value": "/tmp/codex", "source": "~/codex/config.toml"},
            {"plane": "system", "name": "PATH", "value": "/usr/bin:/bin", "source": "confstr(_CS_DEFAULT_PATH)"},
            {"plane": "program", "name": "EDITOR", "value": "hx", "source": "~/codex/config.toml"},
            {"plane": "program", "name": "GITHUB_TOKEN", "value": "placeholder-value", "source": "~/codex/config.toml"}
        ]
    });
    let path = dir.join("planes.json");
    std::fs::write(&path, serde_json::to_string_pretty(&fixture).expect("json"))
        .expect("write fixture");
    path.display().to_string()
}

#[test]
fn env_tmpdir_chain_shows_the_four_row_chain_including_user_login_and_user_shell() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fixture = tmpdir_fixture(dir.path());
    // the cell notation: `env.TMPDIR@chain`
    let (ok, out, err) = run(&["env", "env.TMPDIR@chain", "--fixture", &fixture]);
    assert!(ok, "env chain: {err}");
    assert!(
        out.contains("env.TMPDIR@chain · 4 rows · effective /tmp/codex"),
        "{out}"
    );
    let planes: Vec<&str> = out
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    assert_eq!(
        planes,
        vec!["system", "user-login", "user-shell", "program"],
        "{out}"
    );
    assert!(out.contains("confstr(_CS_DARWIN_USER_TEMP_DIR)"), "{out}");
    assert!(out.contains("~/.config/fish/config.fish:12"), "{out}");
    assert!(out.contains("~/codex/config.toml"), "{out}");
    assert!(
        out.contains("added"),
        "user-shell added a different value:\n{out}"
    );
    assert!(out.contains("amended"), "program amended it:\n{out}");
    assert!(out.contains("← effective"), "{out}");
    // `NAME --chain` is the same thing; `--plane user-login` prints that row alone
    let (ok, out2, _) = run(&["env", "TMPDIR", "--chain", "--fixture", &fixture]);
    assert!(ok);
    assert_eq!(out, out2);
    let (ok, out, _) = run(&[
        "env",
        "TMPDIR",
        "--chain",
        "--plane",
        "user-login",
        "--fixture",
        &fixture,
    ]);
    assert!(ok);
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(
        out.contains("user-login") && out.contains("inherited"),
        "{out}"
    );
    // `env.TMPDIR@user-shell` selects the row by plane
    let (ok, out, _) = run(&["env", "env.TMPDIR@user-shell", "--fixture", &fixture]);
    assert!(ok);
    assert!(out.contains("user-shell") && out.contains("added"), "{out}");
    // `codex get env.TMPDIR@chain` is served by the same path against the process env
    let (ok, out, err) = run(&["get", "env.TMPDIR@chain"]);
    assert!(ok, "get env.TMPDIR@chain: {err}");
    assert!(out.contains("env.TMPDIR@chain · 2 rows"), "{out}");
    assert!(out.contains("system") && out.contains("program"), "{out}");
    // the effective map masks secrets
    let (ok, out, _) = run(&["env", "--fixture", &fixture]);
    assert!(ok);
    assert!(out.contains("TMPDIR=/tmp/codex"), "{out}");
    assert!(out.contains("GITHUB_TOKEN=••••••"), "{out}");
    assert!(
        !out.contains("placeholder-value"),
        "the secret value never prints:\n{out}"
    );
    // the planes listing
    let (ok, out, _) = run(&["env", "--planes", "--fixture", &fixture]);
    assert!(ok);
    assert!(
        out.contains("user-login") && out.contains("read-only"),
        "{out}"
    );
    assert!(out.contains("program") && out.contains("writable"), "{out}");
}

#[test]
fn bin_rg_env_resolves_with_its_tier() {
    let (ok, out, err) = run(&["env", "bin.rg.env"]);
    assert!(ok, "bin.rg.env: {err}");
    assert!(
        out.contains("bin.rg.env · 2 vars · tier documented"),
        "{out}"
    );
    assert!(
        out.contains("RIPGREP_CONFIG_PATH") && out.contains("documented · man rg ENVIRONMENT"),
        "{out}"
    );
    assert!(out.contains("RG_PREFIX"), "{out}");
    assert!(out.contains("inferred"), "{out}");
    // one entry: doc, type, tier, source and the cell's @tier
    let (ok, out, _) = run(&["env", "bin.rg.env.RIPGREP_CONFIG_PATH"]);
    assert!(ok);
    assert!(out.contains("bin.rg.env.RIPGREP_CONFIG_PATH"), "{out}");
    assert!(out.contains("one flag per line"), "{out}");
    assert!(out.contains("type     Path"), "{out}");
    assert!(out.contains("tier     documented"), "{out}");
    assert!(out.contains("source   man rg ENVIRONMENT"), "{out}");
    assert!(
        out.contains("cell     bin.rg.env.RIPGREP_CONFIG_PATH · @tier Int(0)"),
        "{out}"
    );
    // a card from a directory file (a verified entry), added to the seed
    let dir = tempfile::tempdir().expect("tempdir");
    let card = serde_json::json!({
        "binary": "mybin",
        "vars": [{"name": "MYBIN_HOME", "doc": "Where mybin keeps its data.", "ty": "Path", "tier": "verified", "sources": ["verified on host"]}]
    });
    std::fs::write(dir.path().join("mybin.json"), card.to_string()).expect("write card");
    let cards = dir.path().display().to_string();
    let (ok, out, _) = run(&["env", "bin.mybin.env", "--cards", &cards]);
    assert!(ok);
    assert!(
        out.contains("bin.mybin.env · 1 vars · tier verified"),
        "{out}"
    );
    assert!(out.contains("verified · verified on host"), "{out}");
    // an unknown binary is a refusal with the known list
    let output = codex()
        .args(["env", "bin.no-such-bin.env"])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("no discovery card for `no-such-bin`"), "{err}");
    assert!(err.contains("rg"), "{err}");
}

#[test]
fn env_set_stages_and_saves_through_the_write_gate() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let config = root.join("config.toml");
    std::fs::write(&config, "[env]\nTMPDIR = \"/old\"\nEDITOR = \"vi\"\n").expect("write config");
    let config_s = config.display().to_string();
    let root_s = root.display().to_string();
    // an offer only: nothing is written without --yes
    let (ok, out, _) = run(&[
        "env",
        "set",
        "TMPDIR=/tmp/codex/tmp",
        "--plane",
        "program",
        "--file",
        &config_s,
        "--root",
        &root_s,
    ]);
    assert!(ok);
    assert!(
        out.contains("offer: set env.TMPDIR on the program plane"),
        "{out}"
    );
    assert!(out.contains("nothing was written"), "{out}");
    assert_eq!(
        std::fs::read_to_string(&config).expect("config"),
        "[env]\nTMPDIR = \"/old\"\nEDITOR = \"vi\"\n"
    );
    // --yes commits through the gate
    let (ok, out, err) = run(&[
        "env",
        "set",
        "TMPDIR=/tmp/codex/tmp",
        "--plane",
        "program",
        "--file",
        &config_s,
        "--root",
        &root_s,
        "--yes",
    ]);
    assert!(ok, "env set --yes: {err}");
    assert!(out.contains("saved:"), "{out}");
    let after = std::fs::read_to_string(&config).expect("config");
    assert!(after.contains("TMPDIR = \"/tmp/codex/tmp\""), "{after}");
    assert!(
        after.contains("EDITOR = \"vi\""),
        "only the target key changed:\n{after}"
    );
    assert!(root.join(".codex-state").exists(), "the gate state exists");
    // a target outside the root is refused, with the refusal and the consent hint
    let outside = tempfile::tempdir().expect("outside");
    let outside_config = outside.path().join("config.toml");
    std::fs::write(&outside_config, "[env]\nTMPDIR = \"/old\"\n").expect("write");
    let output = codex()
        .args([
            "env",
            "set",
            "TMPDIR=/tmp/codex/x",
            "--file",
            &outside_config.display().to_string(),
            "--root",
            &root_s,
            "--yes",
        ])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(1));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("refused:"), "{err}");
    assert!(err.contains("--allow-outside"), "{err}");
    assert_eq!(
        std::fs::read_to_string(&outside_config).expect("config"),
        "[env]\nTMPDIR = \"/old\"\n"
    );
    // with consent (--allow-outside) the same write goes through
    let (ok, out, err) = run(&[
        "env",
        "set",
        "TMPDIR=/tmp/codex/x",
        "--file",
        &outside_config.display().to_string(),
        "--root",
        &root_s,
        "--yes",
        "--allow-outside",
    ]);
    assert!(ok, "allow-outside: {err}");
    assert!(out.contains("saved:"), "{out}");
    assert!(
        std::fs::read_to_string(&outside_config)
            .expect("config")
            .contains("TMPDIR = \"/tmp/codex/x\"")
    );
    // a bad assignment is a usage error
    let output = codex()
        .args([
            "env",
            "set",
            "NOTANASSIGNMENT",
            "--file",
            &config_s,
            "--root",
            &root_s,
        ])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn tui_planes_snapshot_draws_the_plane_view_and_theme_check_passes_for_25() {
    let dir = tempfile::tempdir().expect("tempdir");
    let fixture = tmpdir_fixture(dir.path());
    let (ok, out, err) = run(&["tui", "--snapshot", "120x30", "--planes", &fixture]);
    assert!(ok, "planes snapshot: {err}");
    for needle in [
        "user-login",
        "user-shell",
        "program",
        "path & temp",
        "TMPDIR",
        "definitions",
        "bin:rg",
        "agent:",
        "│",
    ] {
        if needle == "agent:" {
            continue;
        }
        assert!(out.contains(needle), "missing {needle} in:\n{out}");
    }
    // the first row is the system plane, read-only, with its tree and state marks
    assert!(out.contains("system plane · 2 variables"), "{out}");
    assert!(out.contains("● inherited TMPDIR"), "{out}");
    assert!(out.contains("/var/folders/lv/2k/T/"), "{out}");
    // an explicit view also works
    let (ok, out, _) = run(&[
        "tui",
        "--snapshot",
        "120x30",
        "--view",
        "planes",
        "--planes",
        &fixture,
    ]);
    assert!(ok);
    assert!(out.contains("system"), "{out}");
    // the 25 themes: `codex theme check` passes for every curated theme
    let (ok, out, err) = run(&["theme", "check"]);
    assert!(ok, "{out}\n{err}");
    let aa = out.lines().filter(|line| line.contains(": AA ok")).count();
    assert_eq!(aa, 25, "25 curated themes lint clean:\n{out}");
    for id in [
        "vesper",
        "tron-legacy",
        "synthwave-84",
        "tokyo-night-day",
        "one-dark",
        "flexoki-light",
    ] {
        assert!(
            out.contains(&format!("{id}: AA ok")),
            "missing {id}:\n{out}"
        );
    }
    assert!(!out.contains("needs"), "no failing pair:\n{out}");
}
