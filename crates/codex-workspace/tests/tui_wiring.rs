//! T181 (ORD-177) TUI wiring A — the live bindings at the crate level: the three metric widgets
//! sample at their cadences inside the loop with no input, the idle deadline stays at 1 s, the
//! bars are computed from the real state, and the harness records prompt/eval/output steps into
//! the journal and the derived store.

use std::path::Path;
use std::time::{Duration, Instant};

use codex_journal::file::read_session;
use codex_workspace::app::App;
use codex_workspace::live::{Live, run_harness};
use codex_workspace::metrics::{Sample, Sampler, Want};
use tempfile::TempDir;

struct Scripted {
    step: usize,
    samples: usize,
}

impl Sampler for Scripted {
    fn sample(&mut self, want: Want) -> Sample {
        self.samples += 1;
        let value = 10.0 + (self.step as f32) * 7.0;
        self.step += 1;
        let mut sample = Sample::default();
        if want.cpu {
            sample.cpu_total = Some(value);
            sample.cpu_cores = vec![value, 100.0 - value];
        }
        if want.mem {
            sample.mem_used = Some(4 * 1024 * 1024 * 1024);
            sample.mem_total = Some(16 * 1024 * 1024 * 1024);
        }
        if want.disk {
            sample.disk_read = Some(1024 * 1024);
            sample.disk_written = Some(512 * 1024);
        }
        sample
    }

    fn name(&self) -> &'static str {
        "scripted"
    }
}

#[test]
fn live_metrics_sample_at_their_cadences_without_input_and_idle_wakes_stay_one_per_second() {
    let dir = TempDir::new().expect("tempdir");
    let cwd = dir.path().to_string_lossy().to_string();
    let mut app = App::new();
    let mut live = Live::start(cwd.clone(), Some(dir.path().join("sessions")), None)
        .with_sampler(Box::new(Scripted {
            step: 0,
            samples: 0,
        }))
        .with_clock(1_000_000);
    live.wire(&mut app);
    // the three metric widgets are attached; the bars carry the live values
    let kinds: Vec<_> = app
        .metrics
        .widgets
        .iter()
        .map(|widget| widget.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![
            codex_workspace::MetricKind::Cpu,
            codex_workspace::MetricKind::Mem,
            codex_workspace::MetricKind::DiskIo
        ]
    );
    assert_eq!(
        app.values.get("dir").map(String::as_str),
        Some(cwd.as_str())
    );
    // the location cursor's loc segment carries the fs notation glyph (T182)
    let loc_expected = format!("▸ {cwd}");
    assert_eq!(
        app.values.get("loc").map(String::as_str),
        Some(loc_expected.as_str())
    );
    assert!(!app.cursor.has_both());
    assert!(
        app.cursor
            .loc_segment(app.glyph_profile(), &app.home)
            .starts_with('▸')
    );
    let clock = app.values.get("clock").cloned().unwrap_or_default();
    assert_eq!(clock.len(), 5, "HH:MM clock: {clock:?}");
    assert!(clock.contains(':'), "{clock:?}");
    assert!(
        app.values
            .get("state")
            .is_some_and(|state| state.contains("idle")),
        "{:?}",
        app.values.get("state")
    );
    assert_eq!(app.values.get("fg").map(String::as_str), Some("prompt"));
    // no input: each 1 s tick samples cpu and mem; disk io joins every 5 s
    live.tick(&mut app, Instant::now());
    assert_eq!(app.metrics.widgets[0].samples, 1);
    assert_eq!(app.metrics.widgets[1].samples, 1);
    assert_eq!(app.metrics.widgets[2].samples, 1);
    let first_cpu = app.metrics.widgets[0].ring.last();
    live.set_clock(1_000_000 + 1_000);
    live.tick(&mut app, Instant::now());
    assert_eq!(app.metrics.widgets[0].samples, 2);
    assert_eq!(app.metrics.widgets[1].samples, 2);
    assert_eq!(
        app.metrics.widgets[2].samples, 1,
        "disk io is sampled every 5 s"
    );
    let second_cpu = app.metrics.widgets[0].ring.last();
    assert_ne!(first_cpu, second_cpu, "the value changed without input");
    live.set_clock(1_000_000 + 6_000);
    live.tick(&mut app, Instant::now());
    assert_eq!(app.metrics.widgets[2].samples, 2, "disk io due at 5 s");
    // the idle deadline is still one wake per second (and one second at most): paint once,
    // then nothing displayed changed
    let _ = codex_workspace::render_to_text(&mut app, 90, 28).expect("render");
    assert_eq!(
        app.next_deadline(Instant::now()),
        Some(Duration::from_secs(1)),
        "idle wake stays at 1/s"
    );
    assert!(codex_workspace::live::next_wait(&app, Instant::now()) <= Duration::from_secs(1));
    live.close("ok");
}

#[test]
fn harness_records_prompt_and_command_steps_into_the_journal_and_the_store() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("sessions");
    let mut app = App::new();
    let mut live = Live::start(
        dir.path().to_string_lossy().to_string(),
        Some(root.clone()),
        None,
    )
    .with_sampler(Box::new(Scripted {
        step: 0,
        samples: 0,
    }))
    .with_clock(1_000_000);
    live.wire(&mut app);
    let path = live.session_path().expect("session path").to_path_buf();
    let id = live.session_id().expect("session id").to_string();
    run_harness(
        &mut app,
        &mut live,
        "keys:ls -la\\n; cmd:view metrics; tick:1000; tick:2000; cmd:view sessions",
    );
    // while running the journal file already holds the records (no footer yet)
    let open = read_session(&path).expect("read open session");
    assert!(open.footer.is_none(), "no footer while running");
    assert_eq!(open.card.status, "open");
    assert_eq!(
        open.records
            .iter()
            .map(|record| record.kind.as_str())
            .collect::<Vec<_>>(),
        vec!["prompt", "eval", "output", "eval", "output"]
    );
    assert_eq!(open.records[0].text.as_deref(), Some("ls -la"));
    assert_eq!(open.records[1].text.as_deref(), Some(":view metrics"));
    assert_eq!(open.records[2].text.as_deref(), Some("view: metrics"));
    // the derived store is updated while running and the session is listed as open
    let store = codex_journal::store::load(&dir.path().join("sessions"));
    assert_eq!(store.len(), 1, "store has the open session");
    assert_eq!(store[0].card.status, "open");
    assert!(
        store[0]
            .records
            .iter()
            .any(|record| record.text.as_deref() == Some(":view sessions")),
        "{:?}",
        store[0].records
    );
    let found = codex_journal::store::find(&root, "ls -la");
    assert_eq!(found.len(), 1);
    // the views were filled from the live state
    let metrics_view = app
        .view_bodies
        .get(&codex_workspace::ViewId::Metrics)
        .cloned()
        .unwrap_or_default()
        .join("\n");
    assert!(metrics_view.contains("cpu"), "{metrics_view}");
    let sessions_view = app
        .view_bodies
        .get(&codex_workspace::ViewId::Sessions)
        .cloned()
        .unwrap_or_default()
        .join("\n");
    assert!(
        sessions_view.contains(&id[..8]),
        "running session in the view: {sessions_view}"
    );
    // the graph pane body carries the location's cells and the session id
    let pane = app
        .pane_bodies
        .get(&1)
        .cloned()
        .unwrap_or_default()
        .join("\n");
    assert!(pane.contains("session "), "pane: {pane}");
    assert!(pane.contains(&id), "pane: {pane}");
    // closing writes the footer, the catalog line and the final store document
    live.close("ok");
    let closed = read_session(&path).expect("read closed session");
    assert!(closed.footer.is_some(), "footer on close");
    assert_eq!(closed.card.status, "closed");
    let listed = codex_journal::catalog::list(&root);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].status, "closed");
    assert!(Path::new(&listed[0].path).is_file());
    let store = codex_journal::store::load(&root);
    assert!(
        store
            .first()
            .is_some_and(|doc| doc.has_footer && doc.card.status == "closed"),
        "{store:?}"
    );
}
