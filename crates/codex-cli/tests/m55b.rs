//! `codex theme`, `codex fonts` and the M5.5b `codex tui` flags (ORD-164): the six themes + the
//! WCAG check, the font offer that never installs silently, and the headless glyphs test, view
//! and tier flags.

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

#[test]
fn theme_list_has_the_25_curated_and_theme_check_passes_wcag() {
    let (ok, out, err) = run(&["theme", "list"]);
    assert!(ok, "theme list: {err}");
    for id in [
        "catppuccin-mocha",
        "gruvbox-dark",
        "nord",
        "tokyo-night-night",
        "rose-pine",
        "solarized-dark",
        "terminal",
        "mono",
    ] {
        assert!(out.contains(id), "missing {id} in:\n{out}");
    }
    assert_eq!(
        out.lines().filter(|line| line.contains("curated")).count(),
        25
    );
    let (ok, json, _) = run(&["theme", "list", "--json"]);
    assert!(ok);
    let rows: serde_json::Value = serde_json::from_str(&json).expect("json");
    assert_eq!(rows.as_array().map(|rows| rows.len()), Some(27));
    // the WCAG check passes for every built-in
    let (ok, out, err) = run(&["theme", "check"]);
    assert!(ok, "theme check failed:\n{out}\n{err}");
    for id in [
        "nord",
        "tokyo-night-night",
        "rose-pine",
        "solarized-dark",
        "catppuccin-mocha",
        "gruvbox-dark",
    ] {
        assert!(out.contains(&format!("{id}: AA ok")), "{out}");
    }
    assert!(out.contains("terminal: passthrough"), "{out}");
    assert!(!out.contains("needs 4.5:1"), "no failing pair:\n{out}");
    // one named theme; an unknown name is exit 2
    let (ok, out, _) = run(&["theme", "check", "--name", "nord"]);
    assert!(ok);
    assert_eq!(out.trim(), "nord: AA ok");
    let output = codex()
        .args(["theme", "check", "--name", "nope"])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2));
    // `codex tui --theme-lint` covers the whole set too
    let (ok, out, _) = run(&["tui", "--theme-lint"]);
    assert!(ok, "tui --theme-lint: {out}");
    assert!(out.contains("nord: AA ok"), "{out}");
    assert!(out.contains("solarized-dark: AA ok"), "{out}");
}

#[test]
fn fonts_list_and_install_offer_without_installing() {
    let (ok, out, err) = run(&["fonts", "list"]);
    assert!(ok, "fonts list: {err}");
    assert!(out.contains("15 families + 1 symbols face"), "{out}");
    assert!(out.contains("JetBrains Mono"), "{out}");
    assert!(out.contains("OFL-1.1"), "{out}");
    assert!(out.contains("Symbols Nerd Font Mono"), "{out}");
    assert!(out.contains("SF Mono") && out.contains("Apple"), "{out}");
    assert!(
        out.contains("Berkeley Mono") && out.contains("commercial"),
        "{out}"
    );
    assert!(out.contains("Monoid") && out.contains("unknown"), "{out}");
    // the offer: printed, consent required, nothing written (no --yes)
    let dir = tempfile::tempdir().expect("tempdir");
    let stub = dir.path().join("stub");
    let stub_str = stub.display().to_string();
    let (ok, out, _) = run(&[
        "fonts",
        "install",
        "--family",
        "JetBrains Mono",
        "--terminal",
        "kitty",
        "--stub-root",
        &stub_str,
    ]);
    assert!(ok);
    assert!(out.contains("nothing is copied without consent"), "{out}");
    assert!(
        out.contains("consent required: nothing was copied"),
        "{out}"
    );
    assert!(out.contains("symbol_map"), "{out}");
    assert!(!stub.exists(), "no consent → nothing written");
    // --yes with the stub root installs into that root only
    let (ok, out, err) = run(&[
        "fonts",
        "install",
        "--family",
        "JetBrains Mono",
        "--terminal",
        "kitty",
        "--yes",
        "--stub-root",
        &stub_str,
    ]);
    assert!(ok, "stub install: {err}");
    assert!(out.contains("installed via stub: 4 faces"), "{out}");
    assert!(out.contains("config block written"), "{out}");
    let entries: Vec<String> = std::fs::read_dir(&stub)
        .expect("stub dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .to_string()
        })
        .collect();
    assert!(
        entries
            .iter()
            .any(|name| name.contains("JetBrains_Mono_Regular")),
        "{entries:?}"
    );
    assert!(
        entries.iter().any(|name| name.starts_with("config-")),
        "{entries:?}"
    );
    // --yes without a stub root: no payload is bundled, nothing installed, exit 1
    let output = codex()
        .args(["fonts", "install", "--terminal", "kitty", "--yes"])
        .env("HOME", dir.path())
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(1));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("no font payload is bundled"), "{err}");
    // an unknown terminal name is exit 2
    let output = codex()
        .args(["fonts", "install", "--terminal", "nope"])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn tui_snapshot_draws_the_view_strip_and_the_glyphs_test() {
    // the default snapshot has the strip with the five tabs and marks `work` active
    let (ok, out, _) = run(&["tui", "--snapshot", "110x30"]);
    assert!(ok);
    let top = out.lines().next().unwrap_or_default();
    assert!(top.contains("● 1 work"), "{top}");
    assert!(
        top.contains("2 sessions") && top.contains("5 planes"),
        "{top}"
    );
    // a non-work view draws its own body
    let (ok, out, _) = run(&["tui", "--snapshot", "100x24", "--view", "sessions"]);
    assert!(ok);
    assert!(out.contains("sessions"), "{out}");
    assert!(out.contains("╭") || out.contains('┌') || out.contains('+'));
    // `:glyphs test` switches the tier and draws the table + the question
    let (ok, out, _) = run(&["tui", "--snapshot", "100x34", "--glyphs-test"]);
    assert!(ok);
    assert!(out.contains("glyphs test · ascii"), "{out}");
    assert!(out.contains("do you see icons or boxes?"), "{out}");
    // the switched tier is visible in the chrome: the focus marker is `*`, not `●`
    assert!(out.contains("* 1 work"), "ascii tier in the strip: {out}");
    // an explicit tier works too, and an unknown one is exit 2
    let (ok, out, _) = run(&["tui", "--snapshot", "100x24", "--glyph-tier", "ascii"]);
    assert!(ok);
    assert!(out.is_ascii(), "ascii tier snapshot is ASCII:\n{out}");
    let output = codex()
        .args(["tui", "--snapshot", "80x24", "--glyph-tier", "nope"])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2));
    let output = codex()
        .args(["tui", "--snapshot", "80x24", "--view", "nope"])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2));
    // a theme from the curated set renders
    let (ok, out, _) = run(&["tui", "--snapshot", "100x24", "--theme", "nord"]);
    assert!(ok);
    assert!(out.contains("1 work"));
}
