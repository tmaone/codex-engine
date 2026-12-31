//! `codex session` and the M5.7 `codex tui` flags (ORD-163): the journal verbs end to end and the
//! headless widget/ASCII snapshot.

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
fn session_verbs_open_append_close_list_find_show_check_reindex_preamble_export() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("sessions");
    let root_str = root.display().to_string();

    // new: prints id= and path=
    let (ok, out, err) = run(&[
        "session",
        "new",
        "--root",
        &root_str,
        "--cwd",
        "/Users/mds/proj",
    ]);
    assert!(ok, "session new: {err}");
    let id = out
        .lines()
        .find_map(|line| line.strip_prefix("id="))
        .expect("id line")
        .to_string();
    let path = out
        .lines()
        .find_map(|line| line.strip_prefix("path="))
        .expect("path line")
        .to_string();
    assert!(path.ends_with(".session"));
    assert!(path.contains(&id));

    // append three steps, close
    for (kind, text) in [
        ("prompt", "fish -c 'set -x PATH $PATH'"),
        ("eval", "resolved ctx"),
        ("output", "ok"),
    ] {
        let (ok, out, err) = run(&["session", "append", &id, kind, text, "--root", &root_str]);
        assert!(ok, "append {kind}: {err}");
        assert!(out.starts_with("seq="), "{out}");
    }
    let (ok, _, err) = run(&["session", "close", &id, "--root", &root_str]);
    assert!(ok, "close: {err}");

    // list: one session, the summary mentions fish
    let (ok, out, _) = run(&["session", "list", "--root", &root_str]);
    assert!(ok);
    assert!(out.contains("closed"), "{out}");
    assert!(out.contains("fish"), "{out}");

    // find: fish matches; a missing term does not
    let (ok, out, _) = run(&["session", "find", "fish", "--root", &root_str]);
    assert!(ok);
    assert!(out.contains(&id[..8]), "{out}");
    let (_, none, _) = run(&["session", "find", "no-such-term", "--root", &root_str]);
    assert!(none.contains("no session matches"));

    // show: echo blocks with the prompt and the check glyph; --card prints the card JSON
    let (ok, out, _) = run(&["session", "show", &id, "--root", &root_str]);
    assert!(ok);
    assert!(out.contains("card · "), "{out}");
    assert!(out.contains("› fish -c"), "{out}");
    assert!(out.contains('✔'), "{out}");
    let (ok, card_json, _) = run(&["session", "show", &id, "--card", "--root", &root_str]);
    assert!(ok);
    let card: serde_json::Value = serde_json::from_str(&card_json).expect("card json");
    assert_eq!(card["status"], "closed");
    assert_eq!(card["format"], "codex-session/1");
    // an ascii show stays ascii
    let (ok, ascii_out, _) = run(&["session", "show", &id, "--ascii", "--root", &root_str]);
    assert!(ok);
    assert!(ascii_out.is_ascii(), "ascii show: {ascii_out}");

    // check: closed, footer present, digest ok
    let (ok, out, _) = run(&["session", "check", &id, "--root", &root_str]);
    assert!(ok);
    assert!(out.contains("closed"), "{out}");
    assert!(out.contains("footer present"), "{out}");
    assert!(out.contains("digest ok"), "{out}");

    // reindex rebuilds the catalog
    std::fs::remove_file(root.join("catalog.jsonl")).expect("remove catalog");
    let (ok, out, _) = run(&["session", "reindex", "--root", &root_str]);
    assert!(ok);
    assert!(out.contains("1 sessions"), "{out}");
    assert!(root.join("catalog.jsonl").exists());

    // preamble: the fish session ranks for this cwd and verb
    let (ok, out, _) = run(&[
        "session",
        "preamble",
        "--root",
        &root_str,
        "--cwd",
        "/Users/mds/proj",
        "--verb",
        "fish",
    ]);
    assert!(ok);
    assert!(out.contains("here:"), "{out}");
    assert!(out.contains("fish"), "{out}");

    // export: a re-scrubbed plain file
    let export = dir.path().join("export.jsonl");
    let (ok, out, _) = run(&[
        "session",
        "export",
        &id,
        export.to_str().expect("path"),
        "--root",
        &root_str,
    ]);
    assert!(ok, "export: {out}");
    let text = std::fs::read_to_string(&export).expect("export file");
    assert!(text.lines().count() >= 4);
    assert!(text.contains("fish"));
}

#[test]
fn append_to_a_closed_session_or_unknown_kind_fails_cleanly() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("sessions");
    let root_str = root.display().to_string();
    let (_, out, _) = run(&["session", "new", "--root", &root_str, "--cwd", "/w"]);
    let id = out
        .lines()
        .find_map(|line| line.strip_prefix("id="))
        .expect("id")
        .to_string();
    let (ok, _, err) = run(&[
        "session",
        "append",
        &id,
        "not_a_kind",
        "x",
        "--root",
        &root_str,
    ]);
    assert!(!ok);
    assert!(err.contains("unknown record kind"), "{err}");
    let (ok, _, _) = run(&["session", "close", &id, "--root", &root_str]);
    assert!(ok);
    let (ok, _, err) = run(&["session", "append", &id, "note", "x", "--root", &root_str]);
    assert!(!ok, "a closed session refuses appends");
    assert!(err.contains("closed"), "{err}");
    let (ok, _, err) = run(&["session", "check", "nosuchid", "--root", &root_str]);
    assert!(!ok);
    assert!(err.contains("no session matches"), "{err}");
}

#[test]
fn tui_snapshot_draws_metric_widgets_and_the_ascii_profile() {
    let (ok, out, _) = run(&[
        "tui",
        "--snapshot",
        "120x30",
        "--widgets",
        "cpu,mem,disk",
        "--ascii",
        "--theme",
        "catppuccin-mocha",
    ]);
    assert!(ok);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 30);
    assert!(out.is_ascii(), "snapshot is ascii:\n{out}");
    assert!(out.contains("cpu"), "cpu widget:\n{out}");
    assert!(out.contains("mem"), "mem widget");
    assert!(out.contains("disk io"), "disk widget");
    assert!(out.contains("%"), "widget values");
    assert!(out.contains("+") && out.contains("-"), "ascii borders");
    // an unknown widget name is a clean error (exit 2)
    let output = codex()
        .args(["tui", "--snapshot", "80x24", "--widgets", "nope"])
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(2));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("unknown widget"), "{err}");
}

#[test]
fn tui_snapshot_unicode_draws_braille_sparkline() {
    let (ok, out, _) = run(&["tui", "--snapshot", "120x30", "--widgets", "cpu"]);
    assert!(ok);
    assert!(out.contains("cpu"));
    assert!(
        out.chars()
            .any(|ch| ('\u{2800}'..='\u{28ff}').contains(&ch)),
        "the braille sparkline is drawn:\n{out}"
    );
    assert!(out.contains('╭') || out.contains('━'));
}
