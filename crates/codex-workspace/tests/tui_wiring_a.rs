//! T181 (ORD-177) TUI wiring A: the live workspace — the harness records into the journal and
//! the store, a real `codex tui` session is listed while it runs and a SIGKILL leaves a readable
//! prefix, the session store answers `graph get session."<id>"` and `session find` (full text),
//! `session reindex` rebuilds an equal store, and the interactive default draws the graph pane,
//! the live bars and takes prompt input.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use codex_workspace::pty::{PtySession, Screen};

/// The `codex` front beside this test binary (the test binaries live under
/// `target/debug/build/<crate>/<hash>/out/`, so walking up finds `target/debug/codex`): the
/// workspace tests drive the CLI's `codex i`/`codex tui` hand-off end to end and need both
/// workspace binaries built (`cargo test --workspace`).
fn codex_bin() -> String {
    let exe = std::env::current_exe().expect("test exe");
    for dir in exe.ancestors().skip(1) {
        let candidate = dir.join("codex");
        if candidate.is_file() {
            return candidate.display().to_string();
        }
    }
    panic!(
        "the codex binary is not built beside {} (run `cargo test --workspace`)",
        exe.display()
    );
}
use serde_json::Value;
use tempfile::TempDir;

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    work: PathBuf,
    state: PathBuf,
    config: PathBuf,
    sessions: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let work = home.join("work");
        let state = home.join("state");
        let config = home.join("config");
        let sessions = home.join("sessions");
        for path in [&work, &state, &config, &sessions] {
            fs::create_dir_all(path).expect("dir");
        }
        fs::write(work.join("note.txt"), "hello\n").expect("note");
        Self {
            _dir: dir,
            home,
            work,
            state,
            config,
            sessions,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(codex_bin());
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

    fn session_files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![self.sessions.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|ext| ext == "session") {
                    out.push(path);
                }
            }
        }
        out
    }

    fn session_id(&self) -> String {
        let files = self.session_files();
        let path = files.first().expect("a session file");
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .to_string();
        // <hhmm>-<ulid>.session
        name.trim_end_matches(".session")
            .split_once('-')
            .map(|(_, id)| id.to_string())
            .expect("id in name")
    }

    fn shell_env(&self) -> String {
        format!(
            "export HOME='{h}'; export XDG_CONFIG_HOME='{h}/config'; export CODEX_CONFIG_HOME='{h}/config/codex'; export CODEX_STATE_DIR='{h}/state'; export CODEX_SESSION_DIR='{h}/sessions'; export PATH='/usr/bin:/bin'; cd '{h}/work'; ",
            h = self.home.display()
        )
    }
}

fn wait_until(timeout: Duration, mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if check() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    check()
}

fn store_snapshot(sessions: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(entries) = fs::read_dir(sessions.join("store")) else {
        return out;
    };
    for entry in entries.flatten() {
        if entry.path().extension().is_some_and(|ext| ext == "json") {
            out.insert(
                entry.file_name().to_string_lossy().to_string(),
                fs::read_to_string(entry.path()).expect("store doc"),
            );
        }
    }
    out
}

#[test]
fn harness_session_records_journal_footer_views_and_store() {
    let fixture = Fixture::new();
    let run = fixture.run(&[
        "tui",
        "--harness",
        "keys:echo hello world\\n; cmd:zzqqxx; cmd:view sessions; cmd:view work; tick:1000; tick:5000; quit",
        "--snapshot",
        "96x28",
    ]);
    assert!(
        run.status.success(),
        "harness: {}\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let screen = String::from_utf8_lossy(&run.stdout).to_string();
    // the live bars: the real cwd, a real clock, the idle state — no placeholder, no dash
    assert!(!screen.contains("--:--"), "clock is live:\n{screen}");
    assert!(screen.contains("idle"), "state is live:\n{screen}");
    assert!(screen.contains("work"), "dir/loc are live:\n{screen}");
    assert!(screen.contains("entries"), "tree is live:\n{screen}");
    // the graph pane body has real cells of the location, and the echoed prompt line
    assert!(screen.contains("note.txt"), "graph pane body:\n{screen}");
    assert!(
        screen.contains("› echo hello world"),
        "the prompt echo:\n{screen}"
    );
    // the journal on disk: one session, closed with a footer
    let files = fixture.session_files();
    assert_eq!(files.len(), 1, "one session: {files:?}");
    let id = fixture.session_id();
    let check = fixture.run(&["session", "check", &id]);
    let check_text = String::from_utf8_lossy(&check.stdout).to_string();
    assert!(
        check_text.contains("footer present") && check_text.contains("closed"),
        "check: {check_text}"
    );
    let list = fixture.run(&["session", "list"]);
    let list_text = String::from_utf8_lossy(&list.stdout).to_string();
    assert!(list_text.contains("closed"), "list: {list_text}");

    // full-text find over the derived store: the error record's text is not in the card
    let find = fixture.run(&["j", "session", "find", "zzqqxx"]);
    let find_text = String::from_utf8_lossy(&find.stdout).to_string();
    assert!(
        find_text.contains(&id[..8]),
        "session find full text: {find_text}"
    );
    let find_short = fixture.run(&["j", "find", "zzqqxx"]);
    assert!(
        String::from_utf8_lossy(&find_short.stdout).contains(&id[..8]),
        "`codex j find` resolves to the same verb"
    );
    let miss = fixture.run(&["j", "find", "no-such-term-xyzzy"]);
    assert!(
        String::from_utf8_lossy(&miss.stdout).contains("no session matches"),
        "{}",
        String::from_utf8_lossy(&miss.stdout)
    );

    // the session is a cell: session."<id>" with its card facets
    let cell = format!("session.\"{id}\"");
    let get = fixture.run(&[
        "graph",
        "get",
        &format!("{cell}@started,@steps,@path,@outcome,@cwd"),
        "--json",
    ]);
    assert!(
        get.status.success(),
        "graph get: {}",
        String::from_utf8_lossy(&get.stderr)
    );
    let json: Value = serde_json::from_slice(&get.stdout).expect("graph get --json");
    let facets = &json["facets"];
    assert!(facets["started"].is_string(), "{json}");
    assert!(facets["steps"].as_i64().unwrap_or(0) >= 4, "{json}");
    assert!(
        facets["path"]
            .as_str()
            .is_some_and(|path| path.ends_with(".session")),
        "{json}"
    );
    assert_eq!(facets["outcome"].as_str(), Some("ok"), "{json}");
    assert!(
        facets["cwd"]
            .as_str()
            .is_some_and(|cwd| cwd.ends_with("/work")),
        "{json}"
    );
    let children = fixture.run(&["graph", "get", "session", "--json"]);
    assert!(children.status.success());

    // the store is derived: drop it, reindex rebuilds an equal store from the journals
    let before = store_snapshot(&fixture.sessions);
    assert!(!before.is_empty(), "the store has a document");
    fs::remove_dir_all(fixture.sessions.join("store")).expect("drop store");
    let reindex = fixture.run(&["session", "reindex"]);
    let reindex_text = String::from_utf8_lossy(&reindex.stdout).to_string();
    assert!(
        reindex_text.contains("catalog rebuilt: 1 sessions")
            && reindex_text.contains("store rebuilt: 1 documents"),
        "reindex: {reindex_text}"
    );
    let after = store_snapshot(&fixture.sessions);
    assert_eq!(before, after, "reindex rebuilds an equal store");
}

#[test]
fn pty_tui_session_is_listed_while_running_and_sigkill_leaves_a_readable_prefix() {
    let fixture = Fixture::new();
    let script = format!("{}exec '{}' tui", fixture.shell_env(), codex_bin());
    let mut session = PtySession::spawn(&["/bin/sh", "-c", &script], 28, 100).expect("spawn tui");
    let mut screen = Screen::new(28, 100);
    assert!(
        wait_until(Duration::from_secs(60), || {
            session.pump_into(&mut screen, Duration::from_millis(50));
            !fixture.session_files().is_empty()
        }),
        "the running tui session wrote its journal; screen:\n{}",
        screen.contents()
    );
    // `session list` shows the running session while it runs (status open)
    let id = fixture.session_id();
    let list = fixture.run(&["session", "list"]);
    let list_text = String::from_utf8_lossy(&list.stdout).to_string();
    assert!(
        list_text.contains(&id[..8]) && list_text.contains("open"),
        "running session listed: {list_text}"
    );
    // type a line at the prompt and submit it: a prompt step lands in the journal
    session.write_input(b"pty step one\r").expect("input");
    session.pump_into(&mut screen, Duration::from_millis(600));
    // Ctrl+C at the prompt leaves cleanly: the footer is written
    session.write_input(b"\x03").expect("ctrl-c");
    let (code, _) = session.wait_with_screen(&mut screen, Duration::from_secs(30));
    assert_eq!(code, Some(0), "clean exit; screen:\n{}", screen.contents());
    let check = fixture.run(&["session", "check", &id]);
    let check_text = String::from_utf8_lossy(&check.stdout).to_string();
    assert!(
        check_text.contains("footer present") && check_text.contains("closed"),
        "after exit the footer is present: {check_text}"
    );
    let show = fixture.run(&["session", "show", &id, "--json"]);
    let json: Value = serde_json::from_slice(&show.stdout).expect("show --json");
    assert!(
        json["records"]
            .as_array()
            .expect("records")
            .iter()
            .any(|record| record["text"].as_str() == Some("pty step one")),
        "the submitted line is a journal record: {json}"
    );

    // SIGKILL mid-session: the file keeps a readable prefix (card, records, no footer)
    let fixture = Fixture::new();
    let script = format!("{}exec '{}' tui", fixture.shell_env(), codex_bin());
    let mut session = PtySession::spawn(&["/bin/sh", "-c", &script], 28, 100).expect("spawn tui");
    let mut screen = Screen::new(28, 100);
    assert!(
        wait_until(Duration::from_secs(60), || {
            session.pump_into(&mut screen, Duration::from_millis(50));
            !fixture.session_files().is_empty()
        }),
        "the second tui session wrote its journal"
    );
    session.write_input(b"before the kill\r").expect("input");
    session.pump_into(&mut screen, Duration::from_millis(400));
    let id = fixture.session_id();
    // the typed line reaches the journal through the session writer, not through the terminal:
    // poll the journal file itself (no `session show` fork per tick — a fork storm under the
    // full-suite load starved the writer), and re-send Enter while the line is still sitting in
    // the prompt: a carriage return at a freshly started prompt can be swallowed (seen in the
    // workspace suite run)
    let mut ticks = 0_u32;
    assert!(
        wait_until(Duration::from_secs(60), || {
            session.pump_into(&mut screen, Duration::from_millis(50));
            ticks += 1;
            let recorded = fixture.session_files().iter().any(|path| {
                fs::read_to_string(path)
                    .map(|text| text.contains("before the kill"))
                    .unwrap_or(false)
            });
            if !recorded && ticks % 30 == 0 {
                let _ = session.write_input(b"\r");
            }
            recorded
        }),
        "the typed line reached the journal before the kill; screen:\n{}",
        screen.contents()
    );
    session.kill();
    let deadline = Instant::now() + Duration::from_secs(20);
    while session.poll_exit().is_none() && Instant::now() < deadline {
        session.pump_into(&mut screen, Duration::from_millis(50));
    }
    let check = fixture.run(&["session", "check", &id]);
    let check_text = String::from_utf8_lossy(&check.stdout).to_string();
    assert!(
        check_text.contains("incomplete") && check_text.contains("footer absent"),
        "a SIGKILLed session is incomplete with no footer: {check_text}"
    );
    let show = fixture.run(&["session", "show", &id, "--json"]);
    let json: Value = serde_json::from_slice(&show.stdout).expect("show --json");
    assert_eq!(json["incomplete"].as_bool(), Some(true), "{json}");
    let records = json["records"].as_array().expect("records");
    assert!(
        records
            .iter()
            .any(|record| record["text"].as_str() == Some("before the kill")),
        "the readable prefix keeps the records: {json}"
    );
    for (index, record) in records.iter().enumerate() {
        assert_eq!(
            record["seq"].as_u64(),
            Some(index as u64 + 1),
            "the prefix is contiguous: {json}"
        );
    }
}

#[test]
fn interactive_default_wires_the_graph_pane_bar_values_and_prompt_input() {
    // the harness is the interactive loop's own state machine: wiring the default workspace
    // sets real bar values, a non-empty graph pane body and takes typed input
    let fixture = Fixture::new();
    let run = fixture.run(&["tui", "--harness", "keys:hello\\n", "--snapshot", "96x28"]);
    assert!(run.status.success());
    let screen = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(screen.contains("graph"), "{screen}");
    assert!(screen.contains("prompt"), "{screen}");
    assert!(screen.contains("note.txt"), "{screen}");
    assert!(screen.contains("› hello"), "{screen}");
    assert!(screen.contains("idle"), "{screen}");
    assert!(!screen.contains("--:--"), "{screen}");
    // snapshot mode keeps its deterministic values
    let snapshot = fixture.run(&["tui", "--snapshot", "90x24"]);
    assert!(snapshot.status.success());
    let text = String::from_utf8_lossy(&snapshot.stdout);
    assert!(text.contains("/Users/mds/codex-engine"), "{text}");
    assert!(text.contains("--:--"), "{text}");
    assert!(text.contains("● idle"), "{text}");
}
