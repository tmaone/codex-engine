//! M5.7 surfaces in codex-tui: glyph/border tokens, `@hist` rings, metric widgets and their cost,
//! the sessions find section, the session echo view, and the ASCII profile across every screen.

use std::time::{Duration, Instant};

use codex_journal::catalog::{self};
use codex_journal::echo::{EchoGlyphs, EchoInput, render_echo};
use codex_journal::record::Kind;
use codex_journal::writer::{SessionMeta, SessionWriter};
use codex_redact::SecretScrubber;
use codex_workspace::app::App;
use codex_workspace::bars::default_segments;
use codex_workspace::find::Section;
use codex_workspace::glyphs::{BorderFamily, BorderToken, GlyphProfile};
use codex_workspace::hist::HistRing;
use codex_workspace::jobs::JobRow;
use codex_workspace::layout::{PaneKind, SplitDir};
use codex_workspace::metrics::{
    MetricKind, MetricSet, MetricView, Sample, Sampler, SysSampler, Want,
};
use codex_workspace::micro::Facts;
use codex_workspace::render_to_text;
use codex_workspace::session::{session_find_items, session_lines};
use codex_workspace::theme::{Theme, Themes};
use tempfile::TempDir;

fn app_with_ascii() -> App {
    let mut app = App::new();
    app.theme = Themes::catppuccin_mocha().with_ascii_glyphs();
    app.depth = codex_workspace::theme::ColorDepth::Mono;
    app
}

#[test]
fn glyph_and_border_tokens_follow_the_three_tier_table() {
    let unicode = GlyphProfile::Unicode;
    let ascii = GlyphProfile::Ascii;
    assert_eq!(unicode.focus(), "●");
    assert_eq!(ascii.focus(), "*");
    assert_eq!(unicode.select(), "▸");
    assert_eq!(ascii.select(), ">");
    assert_eq!(unicode.state_ok(), "✓");
    assert_eq!(ascii.state_warn(), "!");
    assert_eq!(unicode.state_err(), "✕");
    assert_eq!(ascii.state_err(), "x");
    assert_eq!(unicode.state_running(), "●");
    assert_eq!(unicode.state_skipped(), "◇");
    assert_eq!(ascii.state_skipped(), "o");
    // braille spinner has ten frames; the ascii tier has four and is pure ASCII
    assert_eq!(unicode.spinner(0), "⠋");
    assert_eq!(unicode.spinner(9), "⠏");
    assert_eq!(unicode.spinner(10), "⠋");
    for tick in 0..12 {
        assert!(ascii.spinner(tick).is_ascii());
    }
    // hairline ramp and block ramp
    assert_eq!(unicode.hairline().len(), 8);
    assert_eq!(unicode.hairline()[7], '█');
    assert_eq!(unicode.blocks().len(), 8);
    assert!(unicode.blocks().iter().all(|ch| !ch.is_ascii()));
    assert!(ascii.blocks().iter().all(|ch| ch.is_ascii()));
    // border families
    assert_eq!(BorderFamily::Rounded.set().top_left, "╭");
    assert_eq!(BorderFamily::RoundHeavy.set().horizontal_top, "━");
    assert_eq!(BorderFamily::Double.set().vertical_left, "║");
    assert_eq!(BorderFamily::Dashed.set().horizontal_top, "╌");
    assert_eq!(BorderFamily::Block.set().top_left, "▗");
    let ascii_set = BorderFamily::Ascii.set();
    assert_eq!(ascii_set.top_left, "+");
    assert_eq!(ascii_set.vertical_left, "|");
    // under the ASCII profile every family maps to ascii
    for family in [
        BorderFamily::Rounded,
        BorderFamily::RoundHeavy,
        BorderFamily::Double,
        BorderFamily::Plain,
        BorderFamily::Heavy,
        BorderFamily::Block,
        BorderFamily::Dashed,
    ] {
        let set = family.for_profile(GlyphProfile::Ascii).set();
        assert_eq!(set.top_left, "+");
        assert_eq!(set.horizontal_top, "-");
        assert_eq!(set.vertical_right, "|");
    }
    // tokens and their default families
    assert_eq!(BorderToken::Widget.default_family(), BorderFamily::Rounded);
    assert_eq!(
        BorderToken::Focus.default_family(),
        BorderFamily::RoundHeavy
    );
    assert_eq!(BorderToken::Modal.default_family(), BorderFamily::Double);
    assert_eq!(BorderToken::Notify.default_family(), BorderFamily::Rounded);
    assert_eq!(BorderToken::Dashed.default_family(), BorderFamily::Dashed);
    assert_eq!(BorderToken::Focus.name(), "border.focus");
    assert_eq!(BorderToken::Focus.set(GlyphProfile::Ascii).top_left, "+");
}

#[test]
fn hist_ring_is_bounded_mean_max_gauge_and_braille_sparkline() {
    let mut ring = HistRing::new(8, 1000);
    assert!(ring.is_empty());
    assert_eq!(ring.summary(), "sampling…");
    assert!(!ring.has_rate());
    ring.push(10.0, 1_000);
    assert!(!ring.has_rate(), "one sample is not yet a rate");
    ring.push(50.0, 2_000);
    assert!(ring.has_rate());
    ring.push(200.0, 3_000); // clamped to 100
    assert_eq!(ring.max(), Some(100));
    for step in 0..10 {
        ring.push(20.0, 4_000 + step * 1000);
    }
    assert_eq!(ring.len(), 8, "the ring holds its capacity (8)");
    assert_eq!(ring.last(), Some(20));
    assert_eq!(
        ring.max(),
        Some(20),
        "the old 100 was overwritten in the ring"
    );
    assert_eq!(ring.mean(2), Some(20.0));
    assert_eq!(ring.timing().1, 1000);
    // braille sparkline: cols cells, 2 samples per cell, braille codepoints, ASCII is ASCII
    let mut spike = HistRing::new(120, 1000);
    spike.push(100.0, 0);
    spike.push(0.0, 1000);
    spike.push(100.0, 2000);
    let line = spike.sparkline(3);
    assert_eq!(line.chars().count(), 3);
    assert!(
        line.chars()
            .all(|ch| ch == ' ' || ('\u{2800}'..='\u{28ff}').contains(&ch)),
        "{line:?}"
    );
    assert_ne!(line, "   ");
    let ascii_line = spike.sparkline_for(3, GlyphProfile::Ascii);
    assert_eq!(ascii_line.chars().count(), 3);
    assert!(ascii_line.is_ascii());
    // an empty ring is blank
    let empty = HistRing::new(120, 1000);
    assert_eq!(empty.sparkline(4), "    ");
    // gauge: hairline fill with a partial cell and the track after
    let mut gauge = HistRing::new(120, 1000);
    gauge.push(50.0, 0);
    let bar = gauge.gauge(8, GlyphProfile::Unicode);
    assert_eq!(bar.chars().count(), 8);
    assert!(bar.contains('█'), "{bar}");
    assert!(bar.contains('░'), "{bar}");
    assert!(!bar.is_ascii());
    assert!(gauge.gauge(8, GlyphProfile::Ascii).is_ascii());
    // summary text
    let mut values = HistRing::new(120, 1000);
    values.push(34.0, 0);
    values.push(71.0, 1000);
    values.push(34.0, 2000);
    assert_eq!(values.summary(), "34% · peak 71%");
    // a blocks-profile ring (one sample per column)
    let blocks = values.sparkline_blocks_for(2, GlyphProfile::Unicode);
    assert_eq!(blocks.chars().count(), 2);
    assert!(blocks.chars().all(|ch| "▁▂▃▄▅▆▇█".contains(ch)), "{blocks}");
}

#[derive(Default)]
struct ScriptedSampler {
    cpu: Vec<f32>,
    index: usize,
}

impl Sampler for ScriptedSampler {
    fn sample(&mut self, want: Want) -> Sample {
        let value = self.cpu.get(self.index).copied().unwrap_or(10.0);
        self.index += 1;
        let mut sample = Sample::default();
        if want.cpu {
            sample.cpu_total = Some(value);
            sample.cpu_cores = vec![value, 100.0 - value];
        }
        if want.mem {
            sample.mem_used = Some(8 * 1024 * 1024 * 1024);
            sample.mem_total = Some(16 * 1024 * 1024 * 1024);
        }
        if want.disk {
            sample.disk_read = Some(4 * 1024 * 1024);
            sample.disk_written = Some(1024 * 1024);
        }
        sample
    }

    fn name(&self) -> &'static str {
        "scripted"
    }
}

#[test]
fn metric_widgets_sample_only_while_open_and_draw_three_views() {
    let mut set = MetricSet::new();
    // no widget open → no sampling at all (NFR27)
    assert!(!set.sample_due(10_000, None));
    let mut sampler = ScriptedSampler {
        cpu: vec![30.0, 40.0, 50.0],
        index: 0,
    };
    set.sample(&mut sampler, 0);
    assert_eq!(set.samples, 0, "nothing to sample");

    assert!(set.attach(MetricKind::Cpu));
    assert!(!set.attach(MetricKind::Cpu), "a second attach is a no-op");
    assert!(set.attach(MetricKind::Mem));
    assert!(set.attach(MetricKind::DiskIo));
    assert_eq!(set.widgets.len(), 3);
    assert!(set.sample_due(0, None));
    set.sample(&mut sampler, 0);
    assert!(
        !set.sample_due(500, Some(0)),
        "1 Hz: not due after half a second"
    );
    assert!(set.sample_due(1_000, Some(0)));
    // the first second says sampling…
    assert!(set.widgets[0].lines(20, GlyphProfile::Unicode)[0].contains("sampling"));
    set.sample(&mut sampler, 1_000);
    set.sample(&mut sampler, 2_000);
    assert_eq!(set.samples, 3);
    let cpu = &set.widgets[0];
    assert!(cpu.ring.has_rate());
    assert_eq!(cpu.ring.last(), Some(50));
    assert!(cpu.header().contains("cpu"));
    assert!(cpu.header().contains("▸ 50%"), "header: {}", cpu.header());
    let hist_lines = cpu.lines(20, GlyphProfile::Unicode);
    assert_eq!(hist_lines.len(), 2);
    assert!(
        hist_lines[0]
            .chars()
            .all(|ch| ('\u{2800}'..='\u{28ff}').contains(&ch) || ch == ' ')
    );
    assert!(hist_lines[1].contains("50% · peak 50%"));
    // mem: 50% of 16G
    let mem = &set.widgets[1];
    assert!(mem.header().contains("50%"), "mem header: {}", mem.header());
    assert!(mem.lines(20, GlyphProfile::Unicode)[0].contains("8.0/16G"));
    // disk io is the 5 s class: a second sample 5 s after the first starts its series
    assert_eq!(set.widgets[2].interval_ms, 5000);
    set.sample(&mut sampler, 7_000);
    // disk io: two series with r/w
    let disk = &set.widgets[2];
    let disk_lines = disk.lines(20, GlyphProfile::Unicode);
    assert_eq!(disk_lines.len(), 2);
    assert!(disk_lines[0].starts_with("r ") && disk_lines[1].starts_with("w "));
    // views cycle on Space: hist → gauge → list → hist
    set.cycle_view(0);
    assert_eq!(set.widgets[0].view, MetricView::Gauge);
    let gauge_lines = set.widgets[0].lines(20, GlyphProfile::Unicode);
    assert!(gauge_lines[0].contains('█') || gauge_lines[0].contains('▉'));
    set.cycle_view(0);
    assert_eq!(set.widgets[0].view, MetricView::List);
    let list_lines = set.widgets[0].lines(20, GlyphProfile::Unicode);
    assert_eq!(list_lines.len(), 2, "one row per core");
    assert!(list_lines[0].starts_with("c0"));
    // closing a widget drops its ring
    set.close(2);
    assert_eq!(set.widgets.len(), 2);
    set.close(0);
    set.close(0);
    assert!(set.widgets.is_empty());
    assert!(!set.sample_due(9_999, Some(0)));
}

#[test]
fn cpu_widget_at_one_hertz_costs_under_one_percent() {
    // the cpu widget alone: a MetricSet with only Cpu attached asks the sampler for cpu only
    let mut sampler = SysSampler::new();
    let mut set = MetricSet::new();
    set.attach(MetricKind::Cpu);
    assert_eq!(
        set.want(),
        Want {
            cpu: true,
            mem: false,
            disk: false
        }
    );
    // warm up (the first cpu sample has no previous reading)
    set.sample(&mut sampler, 0);
    set.sample(&mut sampler, 1_000);
    let rounds = 20u64;
    let start = Instant::now();
    for step in 0..rounds {
        set.sample(&mut sampler, 2_000 + step * 1_000);
    }
    let elapsed = start.elapsed();
    let per_sample_us = elapsed.as_secs_f64() * 1_000_000.0 / rounds as f64;
    let share_percent = per_sample_us / 1_000_000.0 * 100.0;
    println!(
        "cpu widget sample: {:.1} µs per sample → {:.4}% of one core at 1 Hz",
        per_sample_us, share_percent
    );
    assert!(set.widgets[0].ring.has_rate());
    assert!(set.widgets[0].ring.len() >= 2);
    assert!(
        per_sample_us < 10_000.0,
        "one cpu sample must cost under 10 ms (1% at 1 Hz); measured {per_sample_us:.1} µs"
    );
    // the whole set (cpu + mem at 1 Hz, disk io at its 5 s class) also stays under the budget
    let mut full = MetricSet::new();
    full.attach(MetricKind::Cpu);
    full.attach(MetricKind::Mem);
    full.attach(MetricKind::DiskIo);
    for step in 0..2 {
        full.sample(&mut sampler, step * 2_000);
    }
    let start = Instant::now();
    for step in 0..20u64 {
        full.sample(&mut sampler, 4_000 + step * 1_000);
    }
    let per_second_us = start.elapsed().as_secs_f64() * 1_000_000.0 / 20.0;
    println!(
        "cpu+mem+disk set: {:.1} µs per second → {:.4}% of one core",
        per_second_us,
        per_second_us / 1_000_000.0 * 100.0
    );
    assert!(full.samples >= 20);
    // the disk widget was sampled at its own 5 s cadence, the cpu widget every second
    assert!(
        full.widgets[0].samples >= 20,
        "cpu samples: {}",
        full.widgets[0].samples
    );
    assert!(
        (3..=6).contains(&full.widgets[2].samples),
        "disk samples at 5 s: {}",
        full.widgets[2].samples
    );
    assert!(
        per_second_us < 10_000.0,
        "the full set must average under 10 ms per second (1%); measured {per_second_us:.1} µs/s"
    );
    // the sampling policy never samples for an empty set, and never faster than the interval
    let mut set = MetricSet::new();
    assert!(!set.sample_due(0, None));
    set.attach(MetricKind::Cpu);
    assert!(set.sample_due(0, None), "a fresh widget is due at once");
    let mut quick = ScriptedSampler::default();
    set.sample(&mut quick, 0);
    assert!(!set.sample_due(900, None), "not again before 1 s");
    assert!(set.sample_due(1_000, None), "due at 1 s");
    set.attach(MetricKind::DiskIo);
    assert!(set.sample_due(1_000, None));
    set.sample(&mut quick, 1_000);
    assert_eq!(set.widgets[1].samples, 1);
    set.sample(&mut quick, 2_500);
    assert_eq!(set.widgets[0].samples, 3, "cpu sampled at 1 Hz");
    assert_eq!(set.widgets[1].samples, 1, "disk waits for its 5 s class");
    set.sample(&mut quick, 6_000);
    assert_eq!(set.widgets[1].samples, 2, "disk sampled at 5 s");
    let _ = Duration::from_secs(1);
}

fn write_fixture_session(
    root: &std::path::Path,
    cwd: &str,
    prompts: &[&str],
) -> std::path::PathBuf {
    let mut writer = SessionWriter::create(root, SessionMeta::at(cwd)).expect("create");
    for prompt in prompts {
        let prompt_record = writer
            .append(Kind::Prompt, "user", Some((*prompt).to_string()))
            .expect("prompt");
        writer
            .append(Kind::Eval, "system", Some("resolved".to_string()))
            .expect("eval");
        let mut output =
            codex_journal::Record::new(prompt_record.seq + 2, "", "system", Kind::Output);
        output.text = Some("ok".to_string());
        output.dur_ms = Some(12);
        writer.append_record(output).expect("output");
    }
    let path = writer.path().to_path_buf();
    let card = writer.close("ok").expect("close");
    catalog::append_card_lite(root, &card, &path).expect("catalog");
    path
}

#[test]
fn find_modal_fourth_section_finds_a_session_from_fish() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("sessions");
    write_fixture_session(
        &root,
        "/Users/mds/codex-engine",
        &["fish -c 'set -x PATH $PATH'", "fish install path"],
    );
    write_fixture_session(
        &root,
        "/Users/mds/codex-engine",
        &["cargo test --workspace"],
    );
    let cards = catalog::find(&root, "");
    let items = session_find_items(&cards);
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|item| item.section == Section::Sessions));
    let mut modal = codex_workspace::FindModal::new();
    modal.open();
    for ch in "fish".chars() {
        modal.type_char(ch);
    }
    let rows = modal.rows(&items);
    let sessions = rows
        .iter()
        .find(|(section, _)| *section == Section::Sessions)
        .map(|(_, rows)| rows.clone())
        .unwrap_or_default();
    assert_eq!(sessions.len(), 1, "Ctrl+F `fish` finds the fish session");
    assert!(sessions[0].title.contains("fish"), "{}", sessions[0].title);
    assert!(sessions[0].dot.starts_with("session."));
    // Enter dots the session; Esc pops it, a second Esc closes
    modal.next_section();
    modal.prev_section();
    // select the sessions section explicitly
    while modal.active != Section::Sessions {
        modal.next_section();
    }
    let dotted = modal.enter(&items).expect("dot the session");
    assert!(dotted.starts_with("session."));
    assert!(!modal.escape());
    assert!(modal.escape() || !modal.open);
    // render the modal with the session rows in the fourth column
    let mut app = App::new();
    app.find_items = items;
    app.find.open();
    app.find.active = Section::Sessions;
    for ch in "fish".chars() {
        app.find.type_char(ch);
    }
    let lines = render_to_text(&mut app, 140, 40).expect("render");
    let text = lines.join("\n");
    assert!(text.contains("sessions"));
    assert!(
        text.contains("fish"),
        "the fish session row is drawn:\n{text}"
    );
}

#[test]
fn session_view_renders_echo_blocks_from_the_records() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("sessions");
    let path = write_fixture_session(&root, "/Users/mds/codex-engine", &["ls -la", "echo hi"]);
    let file = codex_journal::read_session(&path).expect("read");
    let scrubber = SecretScrubber::new();
    let lines = session_lines(&file, &scrubber, 78, false);
    let text = lines.join("\n");
    assert!(lines[0].starts_with("card · "), "{}", lines[0]);
    assert!(text.contains("› ls -la"), "{text}");
    assert!(text.contains("› echo hi"));
    assert!(text.contains("#1"));
    assert!(text.contains('✔'));
    // the ASCII tier stays ASCII
    for line in session_lines(&file, &scrubber, 78, true) {
        assert!(line.is_ascii(), "ascii session line: {line}");
    }
}

#[test]
fn ascii_profile_renders_every_screen() {
    // the full workspace and its overlays in the ASCII profile: every character is ASCII
    let mut app = app_with_ascii();
    // segment values in the ascii tier use the ascii state glyphs
    let idle = GlyphProfile::Ascii.focus();
    for (id, value) in [
        ("state", format!("{idle} idle")),
        ("dir", "/Users/mds/codex-engine".to_string()),
        ("git", "main +1".to_string()),
        ("clock", "14:31".to_string()),
        ("daemon", format!("{idle} 3% 1 job")),
        ("alerts", format!("{idle}1")),
    ] {
        app.set_value(id, &value);
    }
    assert_eq!(app.segments.len(), default_segments().len());
    // a host pane body and the prompt
    let host = app
        .workspace
        .split_focused(SplitDir::Vertical, PaneKind::Host, "host");
    app.pane_bodies.insert(
        host,
        vec!["$ git status".to_string(), "on branch main".to_string()],
    );
    app.prompt.set_input("rip");
    app.prompt.offer(vec![codex_workspace::Candidate::new(
        "ripgrep",
        "executable",
        "installed",
        "",
    )]);
    // a micro pane
    let facts = Facts::new()
        .set("listener", "true")
        .set("has_listen_socket", "true")
        .set("pid", "77")
        .set("name", "node")
        .set("port", "3000");
    app.micro.on_event(&facts, Instant::now());
    // metric widgets with samples
    app.metrics.attach(MetricKind::Cpu);
    app.metrics.attach(MetricKind::Mem);
    app.metrics.attach(MetricKind::DiskIo);
    let mut sampler = ScriptedSampler {
        cpu: vec![30.0, 40.0, 50.0],
        index: 0,
    };
    for step in 0..4u64 {
        app.metrics.sample(&mut sampler, step * 1000);
    }
    let lines = render_to_text(&mut app, 140, 40).expect("render workspace");
    for line in &lines {
        assert!(line.is_ascii(), "ascii workspace line: {line:?}");
    }
    let text = lines.join("\n");
    assert!(
        text.contains("+") && text.contains("-"),
        "ascii borders drawn"
    );
    assert!(text.contains("cpu"), "metric widget drawn");
    assert!(
        text.contains("sampling") || text.contains("%"),
        "widget content"
    );
    assert!(
        text.contains("0000") || text.contains(':'),
        "echo/gutter content or clock"
    );

    // find modal + jobs sheet in the ASCII profile
    app.find_items = session_find_items(&[codex_journal::CardLite {
        id: "01JGFISH0000000000000000A".to_string(),
        created: "2026-12-31T12:00:00.000Z".to_string(),
        closed: None,
        cwd: "/Users/mds/codex-engine".to_string(),
        project_root: None,
        steps: 12,
        outcome: Some("ok".to_string()),
        tags: vec!["fish".to_string()],
        topics: vec!["fish".to_string(), "path".to_string()],
        summary_short: "fish path repair · ok · 12 steps".to_string(),
        path: "/tmp/x.session".to_string(),
        status: "closed".to_string(),
    }]);
    app.find.open();
    for ch in "fish".chars() {
        app.find.type_char(ch);
    }
    let lines = render_to_text(&mut app, 140, 40).expect("render find");
    for line in &lines {
        assert!(line.is_ascii(), "ascii find line: {line:?}");
    }
    assert!(lines.join("\n").contains("sessions"));
    app.find.open = false;
    app.sheet_open = true;
    app.jobs = vec![JobRow {
        name: "harvest".to_string(),
        schedule: "0 3 * * *".to_string(),
        status: "ok".to_string(),
        last_run: None,
        next_run: Some("2027-01-01T03:00:00Z".to_string()),
        enabled: true,
    }];
    let lines = render_to_text(&mut app, 140, 40).expect("render sheet");
    for line in &lines {
        assert!(line.is_ascii(), "ascii sheet line: {line:?}");
    }
    // a small terminal too (top bar dropped under 12 rows)
    let lines = render_to_text(&mut app, 80, 10).expect("render small");
    for line in &lines {
        assert!(line.is_ascii(), "ascii small line: {line:?}");
    }
    // the unicode profile still draws the same screens with the unicode borders
    let mut app = App::new();
    app.set_value("state", "● idle");
    let lines = render_to_text(&mut app, 100, 30).expect("render unicode");
    let text = lines.join("\n");
    assert!(
        text.contains('╭') || text.contains('━'),
        "unicode borders drawn:\n{text}"
    );
    let _ = Theme::builtin("catppuccin-mocha").expect("theme");
}

#[test]
fn metric_widget_dock_draws_inside_the_grid_in_unicode() {
    let mut app = App::new();
    app.set_value("state", "● idle");
    app.metrics.attach(MetricKind::Cpu);
    let mut sampler = ScriptedSampler {
        cpu: vec![10.0, 20.0, 30.0],
        index: 0,
    };
    for step in 0..4u64 {
        app.metrics.sample(&mut sampler, step * 1000);
    }
    let lines = render_to_text(&mut app, 120, 30).expect("render");
    let text = lines.join("\n");
    assert!(text.contains("cpu"), "widget title:\n{text}");
    assert!(text.contains("▸"), "widget header headline");
    assert!(text.contains("peak"), "gauge summary");
    // a narrow grid turns the dock into a full-width strip (still rendered, still ASCII-safe in ascii)
    let lines = render_to_text(&mut app, 90, 24).expect("render narrow");
    assert!(lines.join("\n").contains("cpu"));
    // the echo with the ascii glyphs from the journal crate is ASCII too
    let scrubber = SecretScrubber::new();
    let mut input = EchoInput::compact(1, "12:04:31", "/w", "ls");
    input.glyphs = EchoGlyphs::Ascii;
    for line in render_echo(&scrubber, &input).lines {
        assert!(line.is_ascii());
    }
}
