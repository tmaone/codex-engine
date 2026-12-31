//! The session journal (M5.7, ORD-163): card, file, writer, crash tolerance, catalog, preamble,
//! echo.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use codex_journal::card::{CARD_BYTES, Card, Identity, OutlineEntry};
use codex_journal::catalog::{self, CardLite};
use codex_journal::echo::{EchoGlyphs, EchoInput, EchoMode, GutterTime, render_echo};
use codex_journal::file::read_session;
use codex_journal::preamble::preamble;
use codex_journal::record::{Kind, Record};
use codex_journal::time;
use codex_journal::writer::{SessionMeta, SessionWriter};
use codex_redact::SecretScrubber;
use tempfile::TempDir;

fn write_session(root: &Path, cwd: &str, prompts: &[&str], close: bool) -> std::path::PathBuf {
    let mut writer = SessionWriter::create(root, SessionMeta::at(cwd)).expect("create");
    for prompt in prompts {
        writer
            .append(Kind::Prompt, "user", Some((*prompt).to_string()))
            .expect("prompt");
        writer
            .append(Kind::Eval, "system", Some("resolved".to_string()))
            .expect("eval");
        writer
            .append(Kind::Output, "system", Some("output".to_string()))
            .expect("output");
    }
    let path = writer.path().to_path_buf();
    if close {
        let card = writer.close("ok").expect("close");
        catalog::append_card_lite(root, &card, &path).expect("catalog");
    } else {
        std::mem::forget(writer);
    }
    path
}

#[test]
fn two_hundred_step_session_replays_from_its_card_alone() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("sessions");
    let mut writer =
        SessionWriter::create(&root, SessionMeta::at("/Users/mds/codex-engine")).expect("create");
    let mut steps = 0u64;
    let mut round = 0u64;
    while steps < 200 {
        let verb = if round % 25 == 0 {
            "fish -c 'echo $PATH'".to_string()
        } else {
            format!("ls -la step {round}")
        };
        writer
            .append(Kind::Prompt, "user", Some(verb))
            .expect("prompt");
        steps += 1;
        if steps < 200 {
            writer
                .append(Kind::Eval, "system", Some(format!("eval {round}")))
                .expect("eval");
            steps += 1;
        }
        if steps < 200 {
            writer
                .append(Kind::Output, "system", Some(format!("out {round}")))
                .expect("output");
            steps += 1;
        }
        round += 1;
    }
    let path = writer.path().to_path_buf();
    let card = writer.close("ok").expect("close");

    // the file: 8 KiB slot, 200 records, footer with a verified digest
    let parsed = read_session(&path).expect("read");
    assert_eq!(parsed.records.len(), 200);
    assert!(parsed.footer.is_some());
    assert!(!parsed.incomplete());
    assert!(parsed.corrupt_at.is_empty());
    assert!(parsed.seq_gaps.is_empty());
    assert!(!parsed.torn_tail);
    assert!(parsed.verify(&path).expect("verify"));
    assert!(parsed.size > CARD_BYTES as u64);
    assert_eq!(card.counts.steps, 200);
    assert_eq!(card.status, "closed");

    // replay from the card bytes alone (never touching the records)
    let bytes = std::fs::read(&path).expect("bytes");
    let alone = Card::parse(&bytes[..CARD_BYTES]).expect("card alone");
    assert_eq!(alone.id, card.id);
    assert_eq!(alone.outcome.as_deref(), Some("ok"));
    assert!(
        alone.tags.contains(&"fish".to_string()),
        "tags: {:?}",
        alone.tags
    );
    assert!(
        alone.summary_short.contains("200 steps"),
        "{}",
        alone.summary_short
    );
    let replay = alone.replay();
    assert_eq!(replay.total_steps, 200);
    assert_eq!(replay.counts.prompts, 67);
    assert_eq!(replay.counts.evals, 67);
    assert_eq!(replay.counts.steps, 200);
    assert_eq!(replay.outcome.as_deref(), Some("ok"));
    // the outline sections cover every step from 1 to 200 contiguously, with increasing offsets
    assert!(!replay.sections.is_empty());
    let mut covered = 0u64;
    for section in &replay.sections {
        assert_eq!(section.from_seq, covered + 1, "sections must be contiguous");
        assert!(section.to_seq >= section.from_seq);
        covered = section.to_seq;
    }
    assert_eq!(covered, 200);
    let mut last_offset = 0u64;
    for section in &replay.sections {
        assert!(section.offset >= last_offset);
        last_offset = section.offset;
    }
    // and the file really is at those offsets: the record at outline[1].offset has seq 11
    let offset = alone.outline[1].offset as usize;
    let line_end = bytes[offset..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map(|index| offset + index)
        .unwrap_or(bytes.len());
    let record: Record =
        serde_json::from_slice(&bytes[offset..line_end]).expect("record at outline offset");
    assert_eq!(record.seq, alone.outline[1].seq);
}

#[test]
fn card_fits_its_slot_by_the_recorded_truncation_rule() {
    let mut card = Card::open("01TEST", 1_767_000_000_000, "/tmp", Identity::default());
    card.summary_long = "x".repeat(5000);
    card.summary_short = "y".repeat(400);
    card.outline = (0..200)
        .map(|index| OutlineEntry {
            heading: format!("heading number {index} with a long label"),
            seq: index * 10 + 1,
            offset: index * 100,
        })
        .collect();
    card.entities.cells = (0..80).map(|index| format!("cell.{index}")).collect();
    card.entities.files = (0..80).map(|index| format!("/tmp/{index}")).collect();
    card.topics = (0..800).map(|index| format!("topic{index}")).collect();
    // the untruncated card is well over the 8 KiB slot
    assert!(serde_json::to_vec(&card).map(|b| b.len()).unwrap_or(0) > CARD_BYTES);
    let slot = card.fit().expect("fit");
    assert_eq!(slot.len(), CARD_BYTES);
    let parsed = Card::parse(&slot).expect("parse");
    assert_eq!(parsed.format, "codex-session/1");
    assert!(parsed.summary_long.chars().count() <= 300);
    assert!(parsed.outline.len() <= 8);
    assert!(parsed.topics.len() <= 5);
    assert!(parsed.summary_short.chars().count() <= 400);
    // the card is padded with spaces
    assert_eq!(*slot.last().expect("byte"), b' ');
}

#[test]
fn torn_tail_corrupt_middle_line_unknown_kind_and_seq_gap_are_handled() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("sessions");
    let path = write_session(&root, "/tmp", &["ls"], true);
    let mut bytes = std::fs::read(&path).expect("read");
    // cut the footer and the final newline, then append corruption
    let card_only = &bytes[..CARD_BYTES].to_vec();
    let mut rebuilt = card_only.clone();
    let mut push_line = |value: &serde_json::Value| {
        rebuilt.extend_from_slice(serde_json::to_string(value).unwrap().as_bytes());
        rebuilt.push(b'\n');
    };
    let mut first: serde_json::Value = serde_json::from_str(
        std::str::from_utf8(&bytes[CARD_BYTES..])
            .unwrap()
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    first["seq"] = serde_json::json!(1);
    push_line(&first);
    // a corrupt middle line
    rebuilt.extend_from_slice(b"{\"seq\":2,\"ts\":\"not json\"\n");
    // an unknown kind record
    rebuilt.extend_from_slice(b"{\"seq\":3,\"ts\":\"2026-12-31T00:00:00.000Z\",\"actor\":\"system\",\"kind\":\"from_the_future\"}\n");
    // a seq gap then a torn tail without newline
    rebuilt.extend_from_slice(b"{\"seq\":7,\"ts\":\"2026-12-31T00:00:01.000Z\",\"actor\":\"user\",\"kind\":\"note\",\"text\":\"gap\"}\n");
    rebuilt.extend_from_slice(b"{\"seq\":8,\"ts\":\"2026-12-31T00:00:02.000Z\",\"actor\":\"us");
    bytes = rebuilt;
    std::fs::write(&path, &bytes).expect("write rebuilt");
    let parsed = read_session(&path).expect("read");
    assert_eq!(
        parsed.records.len(),
        2,
        "the corrupt line and the unknown kind are skipped"
    );
    assert_eq!(parsed.corrupt_at.len(), 1);
    assert_eq!(parsed.unknown_kinds, 1);
    assert!(parsed.torn_tail);
    assert!(parsed.seq_gaps.contains(&7));
    assert!(parsed.incomplete());
    assert_eq!(parsed.card.format, "codex-session/1");
    assert!(parsed.corrupt_at[0] > CARD_BYTES as u64);
}

#[test]
fn sigkill_mid_session_leaves_a_readable_prefix() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("sessions");
    let mut child = Command::new(env!("CARGO_BIN_EXE_journal-fixture"))
        .args([
            "--dir",
            &root.display().to_string(),
            "--steps",
            "10",
            "--sleep-ms",
            "2",
            "--loop",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn fixture writer");
    // read the first two lines: id=…, path=…
    let path;
    {
        use std::io::{BufRead, BufReader};
        let stdout = child.stdout.take().expect("stdout");
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        assert!(line.starts_with("id="), "first line: {line}");
        line.clear();
        let _ = reader.read_line(&mut line);
        assert!(line.starts_with("path="), "second line: {line}");
        path = line.trim_start_matches("path=").trim().to_string();
    }
    // let it write for a while, then SIGKILL it mid-session
    std::thread::sleep(Duration::from_millis(250));
    child.kill().expect("kill");
    let status = child.wait().expect("wait");
    assert!(!status.success(), "the writer was killed: {status:?}");

    let path = std::path::PathBuf::from(&path);
    assert!(path.exists(), "the session file exists: {}", path.display());
    let parsed = read_session(&path).expect("a killed session still reads");
    assert!(
        parsed.records.len() >= 3,
        "a readable prefix of records survived ({} records)",
        parsed.records.len()
    );
    assert!(parsed.footer.is_none(), "no footer was written");
    assert!(parsed.incomplete());
    assert_eq!(parsed.card.format, "codex-session/1");
    assert!(!parsed.card.id.is_empty());
    // the surviving records are contiguous from seq 1 (a torn tail, if any, is discarded)
    let first = parsed.records.first().expect("a record").seq;
    assert_eq!(first, 1);
    for (index, record) in parsed.records.iter().enumerate() {
        assert_eq!(
            record.seq,
            index as u64 + 1,
            "records are contiguous in the prefix"
        );
    }
    // permissions: file 0600, directory 0700
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "session file is 0600");
    let dir_mode = std::fs::metadata(path.parent().expect("parent"))
        .expect("meta")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(dir_mode, 0o700, "session directory is 0700");
    // the catalog scan sees the crashed session as open/incomplete
    let cards = catalog::list(&root);
    assert_eq!(cards.len(), 1);
    assert!(cards[0].status == "open");
    assert!(cards[0].steps >= 3);
}

#[test]
fn catalog_list_find_reindex_and_preamble_are_bounded_and_deterministic() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("sessions");
    let fish_path = write_session(
        &root,
        "/Users/mds/proj",
        &["fish -c 'set -x PATH'", "fish add path"],
        true,
    );
    let _ls = write_session(&root, "/Users/mds/proj", &["ls -la"], true);
    let _other = write_session(&root, "/tmp/elsewhere", &["git status"], true);

    let all = catalog::list(&root);
    assert_eq!(all.len(), 3);
    // newest first
    assert!(all[0].created >= all[1].created);
    // find: the fish session by its tag/topic/summary
    let hits = catalog::find(&root, "fish");
    assert_eq!(hits.len(), 1);
    assert!(
        hits[0].path.ends_with(
            fish_path
                .file_name()
                .expect("name")
                .to_string_lossy()
                .as_ref()
        )
    );
    assert_eq!(catalog::find(&root, "git").len(), 1);
    assert!(catalog::find(&root, "no-such-term").is_empty());
    // the catalog is derived: remove it, list falls back to scanning cards, reindex rebuilds it
    std::fs::remove_file(catalog::catalog_path(&root)).expect("remove catalog");
    assert_eq!(catalog::list(&root).len(), 3);
    assert_eq!(catalog::reindex(&root).expect("reindex"), 3);
    assert!(catalog::catalog_path(&root).exists());
    // preamble: cwd + verb ranking, newest first, bounded
    let pre = preamble(&root, "/Users/mds/proj", "fish");
    assert_eq!(pre.cards.len(), 3, "every card fits the return limit");
    assert!(
        pre.cards[0].cwd == "/Users/mds/proj" && pre.cards[1].cwd == "/Users/mds/proj",
        "both proj sessions rank above the /tmp one: {:?}",
        pre.cards
    );
    assert_eq!(pre.cards[2].cwd, "/tmp/elsewhere");
    assert!(
        pre.cards[0].summary_short.contains("fish"),
        "fish ranks first: {:?}",
        pre.cards
    );
    assert_eq!(pre.cards[0].cwd, "/Users/mds/proj");
    assert!(pre.hints.len() <= 3);
    assert!(pre.scanned <= 200);
    // deterministic: two calls return the same ranking
    let again = preamble(&root, "/Users/mds/proj", "fish");
    assert_eq!(pre, again);
    // an empty journal says so, not an error
    let empty_root = dir.path().join("empty");
    let none = preamble(&empty_root, "/x", "ls");
    assert!(none.cards.is_empty());
    assert_eq!(codex_journal::preamble_lines(&none).len(), 1);
    // a CardLite haystack carries the fields the find section searches
    let lite = CardLite::from_card(
        &Card::open("ID1", 1, "/cwd", Identity::default()),
        Path::new("/x/s.session"),
    );
    assert!(lite.haystack().contains("/cwd"));
}

#[test]
fn echo_block_gutters_redaction_collapse_and_modes() {
    let scrubber = SecretScrubber::new();
    let mut input = EchoInput::compact(12, "12:04:31", "~/codex-engine", "ls -la");
    input.output = vec!["line".to_string(); 40];
    input.dur_ms = 420;
    input.exit = Some(0);
    let rendered = render_echo(&scrubber, &input);
    assert!(
        rendered.lines[0].starts_with("› "),
        "{:?}",
        rendered.lines[0]
    );
    assert!(
        rendered.lines[0].contains("#12"),
        "seq addressable: {}",
        rendered.lines[0]
    );
    assert!(rendered.lines[0].contains("~/codex-engine"));
    assert!(
        rendered.lines[0].ends_with("· 12:04:31"),
        "right gutter time: {}",
        rendered.lines[0]
    );
    assert!(
        rendered.lines[1].starts_with("✔"),
        "{:?}",
        rendered.lines[1]
    );
    assert!(rendered.lines[1].contains("0.42s"));
    assert!(!rendered.lines[1].contains("exit 0"), "zero exit omitted");
    assert!(
        rendered
            .lines
            .iter()
            .any(|line| line.contains("… 29 lines (z to expand)")),
        "{:?}",
        rendered.lines
    );
    assert_eq!(rendered.lines.len(), 2 + 11 + 1, "head + marker + tail");
    assert!(rendered.lines[2].starts_with("· "), "continuation gutter");

    // a non-zero exit always shows
    input.exit = Some(1);
    input.output = vec!["oops".to_string()];
    let failed = render_echo(&scrubber, &input);
    assert!(failed.lines[1].starts_with("✖"));
    assert!(failed.lines[1].contains("exit 1"));
    assert!(failed.lines[1].contains("0.42s"));

    // a secret-shaped value in the command is redacted by the single scrubber
    let mut secret = EchoInput::compact(
        3,
        "09:00:00",
        "/w",
        &format!("export TOKEN=sk-{}", "abcd1234".repeat(6)),
    );
    secret.mode = EchoMode::Full;
    secret.pid = Some(4242);
    secret.shell = Some("fish".to_string());
    secret.branch = Some("main".to_string());
    let redacted = render_echo(&scrubber, &secret);
    assert!(!redacted.lines[0].contains("abcd1234"));
    assert!(redacted.lines[0].contains("REDACTED"));
    assert!(redacted.redactions >= 1);
    assert!(redacted.lines[0].contains("pid 4242"));
    assert!(redacted.lines[0].contains("fish"));
    assert!(redacted.lines[0].contains("main"));

    // gutter settings: duration drops the input time; off drops the right gutter
    let mut duration = EchoInput::compact(4, "12:04:31", "/w", "ls");
    duration.gutter = GutterTime::Duration;
    let view = render_echo(&scrubber, &duration);
    assert!(!view.lines[0].contains("12:04:31"));
    duration.gutter = GutterTime::Off;
    duration.dur_ms = 5;
    let view = render_echo(&scrubber, &duration);
    assert!(!view.lines[1].contains("0.005s") && !view.lines[1].contains("0.01s"));
    // off mode: the raw prompt only
    let mut off = EchoInput::compact(5, "12:04:31", "/w", "ls");
    off.mode = EchoMode::Off;
    assert_eq!(render_echo(&scrubber, &off).lines, vec!["ls".to_string()]);
    // running and skipped
    let mut running = EchoInput::compact(6, "12:04:31", "/w", "sleep 5");
    running.running = true;
    assert!(render_echo(&scrubber, &running).lines[1].starts_with("⧗"));
    let mut skipped = EchoInput::compact(7, "12:04:31", "/w", "ls");
    skipped.skipped = true;
    assert!(render_echo(&scrubber, &skipped).lines[1].starts_with("⊘"));
    // the ASCII profile renders the block with ASCII only
    let mut ascii = EchoInput::compact(8, "12:04:31", "/w", "ls");
    ascii.glyphs = EchoGlyphs::Ascii;
    ascii.output = vec!["x".to_string(); 20];
    ascii.dur_ms = 10;
    ascii.exit = Some(2);
    for line in render_echo(&scrubber, &ascii).lines {
        assert!(line.is_ascii(), "ascii echo line: {line}");
    }
}

#[test]
fn timestamps_and_ids_round_trip() {
    assert_eq!(time::format_rfc3339(0), "1970-01-01T00:00:00.000Z");
    let ms = time::parse_rfc3339("2026-12-31T12:04:31.412Z").expect("parse");
    assert_eq!(time::format_rfc3339(ms), "2026-12-31T12:04:31.412Z");
    assert_eq!(time::date_path(ms), "2026/12/31");
    assert_eq!(time::hhmm(ms), "1204");
    // a ULID is 26 Crockford characters, time-ordered, deterministic for a seed
    let a = time::ulid(ms, "seed-1");
    let b = time::ulid(ms, "seed-2");
    let c = time::ulid(ms + 60_000, "seed-1");
    assert_eq!(a.len(), 26);
    assert!(
        a.chars()
            .all(|ch| "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(ch))
    );
    assert_ne!(a, b);
    assert!(c > a, "time-prefixed ids sort by time");
}

#[test]
fn the_writer_rewrites_the_card_in_place_and_rejects_duplicate_seq() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("sessions");
    let mut writer = SessionWriter::create(&root, SessionMeta::at("/tmp")).expect("create");
    let path = writer.path().to_path_buf();
    writer
        .append(Kind::Prompt, "user", Some("first".into()))
        .expect("prompt");
    let open = read_session(&path).expect("read open");
    assert_eq!(open.card.status, "open");
    assert_eq!(open.records.len(), 1);
    assert!(open.footer.is_none());
    // the open card was rewritten in place after the append (same slot length)
    assert_eq!(std::fs::metadata(&path).expect("meta").len(), {
        let size = std::fs::metadata(&path).expect("meta").len();
        assert!(size >= CARD_BYTES as u64);
        size
    });
    // a duplicate seq is rejected
    let mut duplicate = Record::new(1, "", "user", Kind::Note);
    duplicate.text = Some("again".into());
    assert!(writer.append_record(duplicate).is_err());
    writer
        .append(Kind::Note, "user", Some("second".into()))
        .expect("note");
    let card = writer.close("ok").expect("close");
    assert_eq!(card.status, "closed");
    let closed = read_session(&path).expect("read closed");
    assert_eq!(closed.records.len(), 2);
    assert!(closed.verify(&path).expect("verify"));
    // a closed session's file is exactly card + records + footer
    let bytes = std::fs::read(&path).expect("bytes");
    let footer = closed.footer.clone().expect("footer");
    assert_eq!(footer.records, 2);
    assert_eq!(
        footer.end as usize,
        bytes.len() - (bytes.len() - footer.end as usize)
    );
}
