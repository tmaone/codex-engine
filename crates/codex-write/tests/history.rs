//! T106 tests: history, `@prev`, the ring, cell rollback (re-application, D20) and the three-way
//! `rollback --file path@hash` through the shared commit path.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use codex_formats::{Adapter, JsonAdapter, TomlAdapter, content_hash};
use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, parse_path};
use codex_write::{
    CommitOptions, CommitOutcome, CommitRecord, HistoryEntry, Op, PlanOptions, RING_DEPTH,
    StateDir, WriteTarget, commits_for, history, plan_write, prev, ring_history, rollback_cell,
    rollback_file,
};
use tempfile::TempDir;

const GOLDEN: &str = include_str!("fixtures/golden_config.fish");

fn list(items: &[&str]) -> DataValue {
    DataValue::List(
        items
            .iter()
            .map(|item| DataValue::Str((*item).to_string()))
            .collect(),
    )
}

fn hex(hash: &[u8; 32]) -> String {
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct Env {
    _dir: TempDir,
    root: PathBuf,
    state: StateDir,
}

impl Env {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().join("root");
        fs::create_dir(&root).expect("root dir");
        let root = fs::canonicalize(&root).expect("canonical root");
        let state = StateDir::at(dir.path().join("state")).expect("state dir");
        Self {
            _dir: dir,
            root,
            state,
        }
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, contents).expect("write");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("chmod");
        path
    }

    fn opts(&self) -> CommitOptions {
        CommitOptions::new(self.state.clone(), "test-agent", 1_700_000_000_000)
    }

    fn set(&self, path: &Path, cell: &str, v: DataValue) -> CommitRecord {
        let plan = plan_write(
            &WriteTarget::new(path, parse_path(cell).expect("cell")),
            Op::Set,
            &v,
            &PlanOptions::new(&self.root),
        )
        .expect("plan");
        committed(codex_write::commit_plan(&plan, &self.opts()).expect("commit"))
    }

    fn key_for(&self, file: &Path) -> String {
        let lock = codex_write::lock_path(&self.state, file).expect("lock path");
        lock.file_stem().unwrap().to_str().unwrap().to_string()
    }

    fn append_history_line(&self, file: &Path, epoch: u64, old: &[u8], new: &[u8]) {
        self.append_raw_history_line(
            file,
            epoch,
            &hex(&content_hash(old)),
            &hex(&content_hash(new)),
        );
    }

    fn append_raw_history_line(&self, file: &Path, epoch: u64, old_hex: &str, new_hex: &str) {
        let line = format!(
            "{{\"agent\":\"test-agent\",\"canonical_path\":\"{}\",\"epoch\":{epoch},\"new_hash\":\"{new_hex}\",\"old_hash\":\"{old_hex}\",\"op\":\"set\",\"snapshot_new\":\"\",\"snapshot_old\":\"\",\"ts\":1700000000000}}\n",
            file.display(),
        );
        let key = self.key_for(file);
        let path = self.state.history().join(format!("{key}.jsonl"));
        let mut existing = fs::read_to_string(&path).unwrap_or_default();
        existing.push_str(&line);
        fs::write(&path, existing).expect("history");
    }
}

fn committed(outcome: CommitOutcome) -> CommitRecord {
    match outcome {
        CommitOutcome::Committed(record) => record,
        CommitOutcome::Unchanged => panic!("expected a commit, got Unchanged"),
    }
}

fn cell(text: &str) -> CellPath {
    parse_path(text).expect("cell")
}

fn message(err: &CodexError) -> String {
    err.to_payload().message
}

fn hint(err: &CodexError) -> String {
    err.to_payload().hint.unwrap_or_default()
}

fn initial_path() -> DataValue {
    list(&["/usr/local/bin", "/usr/bin", "/bin"])
}

// ---------------------------------------------------------------------------
// history / @prev / ring
// ---------------------------------------------------------------------------

#[test]
fn history_prev_and_ring_on_fish() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN);
    let v1 = list(&["/a"]);
    let v2 = list(&["/b", "/c"]);
    let v3 = list(&["/d"]);
    let c1 = env.set(&path, "root.PATH", v1.clone());
    let c2 = env.set(&path, "root.PATH", v2.clone());
    let c3 = env.set(&path, "root.PATH", v3.clone());
    assert_eq!((c1.epoch, c2.epoch, c3.epoch), (1, 2, 3));

    let entries: Vec<HistoryEntry> =
        history(&path, &cell("root.PATH"), &env.opts()).expect("history");
    assert_eq!(entries.len(), 3);
    // Newest first.
    assert_eq!(entries[0].epoch, 3);
    assert_eq!(entries[1].epoch, 2);
    assert_eq!(entries[2].epoch, 1);
    assert_eq!(entries[0].value, Some(v3.clone()));
    assert_eq!(entries[0].prev, Some(v2.clone()));
    assert_eq!(entries[1].value, Some(v2.clone()));
    assert_eq!(entries[1].prev, Some(v1.clone()));
    assert_eq!(entries[2].value, Some(v1.clone()));
    assert_eq!(entries[2].prev, Some(initial_path()));
    assert_eq!(entries[0].op, "set");
    assert_eq!(entries[0].agent, "test-agent");
    assert_eq!(entries[0].ts, 1_700_000_000_000);
    assert_eq!(entries[0].old_hash, c3.old_hash);
    assert_eq!(entries[0].new_hash, c3.new_hash);
    // Epochs strictly newest first overall.
    let log = commits_for(&path, &env.opts()).expect("commits");
    let log_epochs: Vec<u64> = log.iter().map(|entry| entry.epoch).collect();
    assert_eq!(log_epochs, vec![3, 2, 1]);

    // @prev: steps 1..3 walk back through the values; steps 4 has no history.
    assert_eq!(
        prev(&path, &cell("root.PATH"), 1, &env.opts()).unwrap(),
        Some(v2.clone())
    );
    assert_eq!(
        prev(&path, &cell("root.PATH"), 2, &env.opts()).unwrap(),
        Some(v1.clone())
    );
    assert_eq!(
        prev(&path, &cell("root.PATH"), 3, &env.opts()).unwrap(),
        Some(initial_path())
    );
    assert_eq!(
        prev(&path, &cell("root.PATH"), 4, &env.opts()).unwrap(),
        None
    );
    // A cell never touched has no history.
    assert_eq!(
        history(&path, &cell("root.NEVER_TOUCHED"), &env.opts())
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        prev(&path, &cell("root.NEVER_TOUCHED"), 1, &env.opts()).unwrap(),
        None
    );
    // The ring mirrors the newest entries (3 here, under the depth cap).
    let ring = ring_history(&path, &cell("root.PATH"));
    assert_eq!(ring.len(), 3);
    assert_eq!(ring[0].epoch, 3);
    assert_eq!(ring[0].value, Some(v3));
    // An unread cell has an empty ring.
    assert!(ring_history(&path, &cell("root.OTHER")).is_empty());
    assert_eq!(RING_DEPTH, 8);
}

#[test]
fn ring_depth_is_eight_newest_while_history_reads_ten() {
    let env = Env::new();
    let path = env.write("counter.json", "{\n  \"n\": 0\n}\n");
    for value in 1..=10 {
        env.set(&path, "root.n", DataValue::Int(value));
    }
    let entries = history(&path, &cell("root.n"), &env.opts()).expect("history");
    assert_eq!(entries.len(), 10);
    let epochs: Vec<u64> = entries.iter().map(|entry| entry.epoch).collect();
    assert_eq!(epochs, vec![10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
    let values: Vec<i64> = entries
        .iter()
        .map(|entry| match &entry.value {
            Some(DataValue::Int(v)) => *v,
            other => panic!("unexpected value {other:?}"),
        })
        .collect();
    assert_eq!(values, vec![10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
    // The in-memory ring holds the newest 8.
    let ring = ring_history(&path, &cell("root.n"));
    assert_eq!(ring.len(), 8);
    let ring_epochs: Vec<u64> = ring.iter().map(|entry| entry.epoch).collect();
    assert_eq!(ring_epochs, vec![10, 9, 8, 7, 6, 5, 4, 3]);
}

// ---------------------------------------------------------------------------
// INV4: cell rollback (re-application)
// ---------------------------------------------------------------------------

#[test]
fn inv4_rollback_cell_restores_the_prior_value_byte_identically() {
    // fish, toml, json: set then rollback_cell → the original bytes exactly (comments intact).
    let cases: [(&str, &str, &str, DataValue); 3] = [
        ("config.fish", GOLDEN, "root.PATH", list(&["/opt/bin"])),
        (
            "app.toml",
            "[daemon]\nport = 8080\nworkers = 4\n",
            "root.daemon.port",
            DataValue::Int(9090),
        ),
        (
            "settings.json",
            "{\n  \"log\": {\n    \"level\": \"info\"\n  }\n}\n",
            "root.log.level",
            DataValue::Str("debug".into()),
        ),
    ];
    for (name, original, cell_text, new_value) in cases {
        let env = Env::new();
        let path = env.write(name, original);
        let target = WriteTarget::new(&path, cell(cell_text));
        let set_record = env.set(&path, cell_text, new_value.clone());
        assert_eq!(set_record.epoch, 1);
        let after_set = fs::read_to_string(&path).unwrap();
        assert_ne!(after_set, original, "{name}");
        let outcome = rollback_cell(&target, 1, &env.opts()).expect("rollback");
        let record = committed(outcome);
        assert_eq!(record.op, "rollback", "{name}");
        assert_eq!(record.epoch, 2, "{name}");
        // Byte golden: the original file exactly.
        assert_eq!(fs::read_to_string(&path).unwrap(), original, "{name}");
        assert_eq!(record.new_hash, content_hash(original.as_bytes()), "{name}");
        assert_eq!(
            record.old_hash,
            content_hash(after_set.as_bytes()),
            "{name}: old hash is the set's result"
        );
        // History: the rollback is the newest entry, op = "rollback".
        let entries = history(&path, &cell(cell_text), &env.opts()).unwrap();
        assert_eq!(entries.len(), 2, "{name}");
        assert_eq!(entries[0].epoch, 2, "{name}");
        assert_eq!(entries[0].op, "rollback", "{name}");
        assert_eq!(entries[0].prev, entries[1].value, "{name}");
        assert_eq!(entries[0].value, entries[1].prev, "{name}");
        assert_eq!(env.state.read_epoch().unwrap(), 2, "{name}");
    }
}

#[test]
fn rollback_cell_twice_walks_back_two_values() {
    let env = Env::new();
    let path = env.write("counter.json", "{\n  \"n\": 0\n}\n");
    let target = WriteTarget::new(&path, cell("root.n"));
    env.set(&path, "root.n", DataValue::Int(1));
    env.set(&path, "root.n", DataValue::Int(2));
    env.set(&path, "root.n", DataValue::Int(3));
    // steps = 2: the value before the second-newest commit (n = 1).
    let record = committed(rollback_cell(&target, 2, &env.opts()).expect("rollback steps 2"));
    assert_eq!(record.op, "rollback");
    assert_eq!(record.epoch, 4);
    let doc = JsonAdapter::new()
        .parse(fs::read(&path).unwrap().as_slice())
        .unwrap();
    assert_eq!(doc.value_at_selector("n").unwrap(), &DataValue::Int(1));
    // Then a plain steps = 1 rollback: previous value of the rollback commit is 3.
    let record = committed(rollback_cell(&target, 1, &env.opts()).expect("rollback steps 1"));
    assert_eq!(record.epoch, 5);
    let doc = JsonAdapter::new()
        .parse(fs::read(&path).unwrap().as_slice())
        .unwrap();
    assert_eq!(doc.value_at_selector("n").unwrap(), &DataValue::Int(3));
}

#[test]
fn rollback_without_history_is_not_found() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN);
    let target = WriteTarget::new(&path, cell("root.PATH"));
    let err = rollback_cell(&target, 1, &env.opts()).expect_err("no history");
    assert_eq!(err.code(), ErrorCode::NotFound);
    assert!(
        message(&err).contains("no previous value"),
        "{}",
        message(&err)
    );
    assert!(hint(&err).contains("@history"));
    // A cell created by the only commit has no previous value either.
    env.set(&path, "root.NEW_VAR", list(&["x"]));
    let target = WriteTarget::new(&path, cell("root.NEW_VAR"));
    let err = rollback_cell(&target, 1, &env.opts()).expect_err("no prev");
    assert_eq!(err.code(), ErrorCode::NotFound);
    assert!(message(&err).contains("did not exist before epoch 1"));
    // steps past the history.
    let target = WriteTarget::new(&path, cell("root.PATH"));
    env.set(&path, "root.PATH", list(&["/x"]));
    let err = rollback_cell(&target, 5, &env.opts()).expect_err("steps past history");
    assert_eq!(err.code(), ErrorCode::NotFound);
}

#[test]
fn rollback_reapplies_over_a_third_party_edit() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN);
    let target = WriteTarget::new(&path, cell("root.PATH"));
    env.set(&path, "root.PATH", list(&["/opt/bin"]));
    // A third party edits a different line (the EDITOR line) after our commit.
    let current = fs::read_to_string(&path).unwrap();
    let edited = current.replace("set -gx EDITOR vim", "set -gx EDITOR emacs");
    fs::write(&path, &edited).unwrap();
    let record = committed(rollback_cell(&target, 1, &env.opts()).expect("rollback"));
    assert_eq!(record.op, "rollback");
    // The PATH line is the original one again and the third party's EDITOR edit is kept.
    let after = fs::read_to_string(&path).unwrap();
    let expected = GOLDEN.replace("set -gx EDITOR vim", "set -gx EDITOR emacs");
    assert_eq!(after, expected);
    assert!(after.contains("set -gx EDITOR emacs"));
    assert!(after.contains("set -gx PATH /usr/local/bin /usr/bin /bin"));
}

#[test]
fn rollback_that_no_longer_fits_is_refused_and_the_file_untouched() {
    let env = Env::new();
    let path = env.write("app.toml", "[daemon]\nport = 8080\nworkers = 4\n");
    let target = WriteTarget::new(&path, cell("root.daemon.port"));
    env.set(&path, "root.daemon.port", DataValue::Int(9090));
    // An external edit turns the integer cell into a string.
    let edited = "[daemon]\nport = \"9090\"\nworkers = 4\n";
    fs::write(&path, edited).unwrap();
    let err = rollback_cell(&target, 1, &env.opts()).expect_err("shape changed");
    let code = err.code();
    assert!(
        code == ErrorCode::Validation || code == ErrorCode::Conflict,
        "unexpected code {code:?}: {}",
        message(&err)
    );
    let combined = format!("{} {}", message(&err), hint(&err));
    assert!(
        combined.contains("type-strict") || combined.contains("declared type"),
        "{combined}"
    );
    // The file was not modified.
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    assert_eq!(env.state.read_epoch().unwrap(), 1);
}

// ---------------------------------------------------------------------------
// three-way restore
// ---------------------------------------------------------------------------

#[test]
fn three_way_restore_keeps_the_third_party_hunk_and_reverts_ours() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN);
    let record = env.set(&path, "root.PATH", list(&["/opt/bin"]));
    let our_old = hex(&record.old_hash);
    // Third party edits a different line after our commit.
    let current = fs::read_to_string(&path).unwrap();
    let third_party = current.replace("set -gx EDITOR vim", "set -gx EDITOR emacs");
    fs::write(&path, &third_party).unwrap();

    let outcome = rollback_file(&path, &our_old, &env.opts()).expect("rollback --file");
    let rollback = committed(outcome);
    assert_eq!(rollback.op, "rollback");
    assert_eq!(rollback.epoch, 2);
    let after = fs::read_to_string(&path).unwrap();
    // Our PATH change is reverted (the original line), the EDITOR edit is kept.
    let expected = GOLDEN.replace("set -gx EDITOR vim", "set -gx EDITOR emacs");
    assert_eq!(after, expected);
    assert_eq!(rollback.old_hash, content_hash(third_party.as_bytes()));
    assert_eq!(rollback.new_hash, content_hash(expected.as_bytes()));
    // Snapshots and history shape identical to a normal set.
    assert_eq!(
        env.state
            .snapshot(&hex(&content_hash(third_party.as_bytes())))
            .unwrap(),
        third_party.as_bytes()
    );
    assert_eq!(
        env.state
            .snapshot(&hex(&content_hash(expected.as_bytes())))
            .unwrap(),
        expected.as_bytes()
    );
    let entries = commits_for(&path, &env.opts()).unwrap();
    let ops: Vec<&str> = entries.iter().map(|entry| entry.op.as_str()).collect();
    assert_eq!(ops, vec!["rollback", "set"]);
    assert_eq!(env.state.read_epoch().unwrap(), 2);
    assert!(fs::read_dir(&env.root).unwrap().flatten().all(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        !(name.starts_with(".codex.") && name.ends_with(".tmp"))
    }));

    // The same revert is reachable by the commit's new_hash (reverting that commit).
    let env2 = Env::new();
    let path2 = env2.write("config.fish", GOLDEN);
    let record = env2.set(&path2, "root.PATH", list(&["/opt/bin"]));
    let current = fs::read_to_string(&path2).unwrap();
    let third_party = current.replace("set -gx EDITOR vim", "set -gx EDITOR emacs");
    fs::write(&path2, &third_party).unwrap();
    let outcome = rollback_file(&path2, &hex(&record.new_hash), &env2.opts()).expect("by new_hash");
    assert!(matches!(outcome, CommitOutcome::Committed(_)));
    assert_eq!(
        fs::read_to_string(&path2).unwrap(),
        GOLDEN.replace("set -gx EDITOR vim", "set -gx EDITOR emacs")
    );
}

#[test]
fn hash_prefix_resolves_and_unknown_or_ambiguous_is_refused() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN);
    let record = env.set(&path, "root.PATH", list(&["/opt/bin"]));
    let old_hex = hex(&record.old_hash);
    // A 16-hex prefix is accepted.
    let prefix = &old_hex[..16];
    let outcome = rollback_file(&path, prefix, &env.opts()).expect("prefix");
    assert!(matches!(outcome, CommitOutcome::Committed(_)));
    assert_eq!(fs::read_to_string(&path).unwrap(), GOLDEN);

    // Unknown hash: E_NOT_FOUND with the snapshots listed in the hint.
    let missing = "0".repeat(16);
    let err = rollback_file(&path, &missing, &env.opts()).expect_err("unknown");
    assert_eq!(err.code(), ErrorCode::NotFound);
    let h = hint(&err);
    assert!(h.contains("snapshots in the history"), "{h}");
    assert!(h.contains(&old_hex[..16]), "{h}");

    // Ambiguous prefix: two fabricated history entries whose hashes share the prefix "abab".
    let fake_one = {
        let mut bytes = [0xab_u8; 32];
        bytes[1] = 0xab;
        bytes
    };
    let fake_two = {
        let mut bytes = [0xab_u8; 32];
        bytes[1] = 0xab;
        bytes[31] = 0xcd;
        bytes
    };
    let env_entries = Env::new();
    let path3 = env_entries.write("ambig.fish", GOLDEN);
    env_entries.set(&path3, "root.PATH", list(&["/opt/bin"]));
    env_entries.append_raw_history_line(&path3, 50, &hex(&fake_one), &hex(&fake_one));
    env_entries.append_raw_history_line(&path3, 51, &hex(&fake_two), &hex(&fake_two));
    let err = rollback_file(&path3, "abab", &env_entries.opts()).expect_err("ambiguous");
    assert_eq!(err.code(), ErrorCode::Ambiguous);
    let candidates = err.to_payload().candidates;
    assert_eq!(candidates.len(), 2, "candidates: {candidates:?}");
    assert!(
        candidates.iter().any(|c| c.contains("epoch 51")),
        "{candidates:?}"
    );
    let _ = (path3, fake_one, fake_two);
}

#[test]
fn hunk_conflict_shows_both_sides_and_leaves_the_file_alone() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN);
    let record = env.set(&path, "root.PATH", list(&["/opt/bin"]));
    let old_hex = hex(&record.old_hash);
    // The third party edits the same PATH line we changed.
    let current = fs::read_to_string(&path).unwrap();
    let theirs = current.replace("set -gx PATH /opt/bin", "set -gx PATH /usr/local/bin");
    assert_ne!(theirs, current);
    fs::write(&path, &theirs).unwrap();
    let err = rollback_file(&path, &old_hex, &env.opts()).expect_err("conflict");
    assert_eq!(err.code(), ErrorCode::Conflict);
    let h = hint(&err);
    assert!(h.contains("conflicting hunk"), "{h}");
    assert!(h.contains("<<<<<<<"), "{h}");
    assert!(h.contains("======="), "{h}");
    assert!(h.contains(">>>>>>>"), "{h}");
    // Both sides are shown: ours (the pre-commit PATH line) and theirs (the third party's line).
    assert!(
        h.contains("set -gx PATH /usr/local/bin /usr/bin /bin"),
        "{h}"
    );
    assert!(h.contains("set -gx PATH /usr/local/bin"), "{h}");
    assert!(h.lines().count() <= 16, "hunk too long: {h}");
    // File untouched, no temp, nothing published, lock released.
    assert_eq!(fs::read_to_string(&path).unwrap(), theirs);
    assert_eq!(env.state.read_epoch().unwrap(), 1);
    assert!(fs::read_dir(&env.root).unwrap().flatten().all(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        !(name.starts_with(".codex.") && name.ends_with(".tmp"))
    }));
    let lock = codex_write::lock_path(&env.state, &path).unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock)
        .expect("open lock");
    rustix::fs::flock(&held, rustix::fs::FlockOperation::NonBlockingLockExclusive)
        .expect("lock is released");
}

#[test]
fn structural_corruption_after_a_clean_merge_is_validation_with_span() {
    let env = Env::new();
    // Fabricate the three versions of a JSON object whose clean text merge leaves a dangling
    // comma: ancestor has `"b": 2`, ours drops that line and keeps the comma after `"a": 1`.
    let ancestor = "{\n  \"a\": 1,\n  \"b\": 2\n}\n";
    let ours = "{\n  \"a\": 1,\n}\n";
    let path = env.write("broken.json", ancestor);
    env.state.store_snapshot(ours.as_bytes()).unwrap();
    env.state.store_snapshot(ancestor.as_bytes()).unwrap();
    env.append_history_line(&path, 1, ours.as_bytes(), ancestor.as_bytes());
    let err = rollback_file(&path, &hex(&content_hash(ours.as_bytes())), &env.opts())
        .expect_err("structural corruption");
    assert_eq!(err.code(), ErrorCode::Validation);
    let payload = err.to_payload();
    assert!(
        payload.message.contains("structural corruption"),
        "{}",
        payload.message
    );
    assert!(payload.span.is_some(), "expected the adapter's span");
    // Untouched and nothing published.
    assert_eq!(fs::read_to_string(&path).unwrap(), ancestor);
    assert_eq!(env.state.read_epoch().unwrap(), 0);
}

#[test]
fn nothing_to_revert_is_unchanged() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN);
    let record = env.set(&path, "root.PATH", list(&["/opt/bin"]));
    let old_hex = hex(&record.old_hash);
    // The third party already reverted the file to the pre-commit bytes (theirs == ours).
    fs::write(&path, GOLDEN).unwrap();
    let outcome = rollback_file(&path, &old_hex, &env.opts()).expect("rollback");
    assert_eq!(outcome, CommitOutcome::Unchanged);
    assert_eq!(fs::read_to_string(&path).unwrap(), GOLDEN);
    assert_eq!(env.state.read_epoch().unwrap(), 1);
    // No new history line, no snapshot for the unchanged outcome.
    let log = commits_for(&path, &env.opts()).unwrap();
    assert_eq!(log.len(), 1);
}

#[test]
fn history_line_for_a_rollback_records_the_rollback_op_and_snapshots() {
    let env = Env::new();
    let path = env.write("app.toml", "[daemon]\nport = 8080\nworkers = 4\n");
    let target = WriteTarget::new(&path, cell("root.daemon.port"));
    env.set(&path, "root.daemon.port", DataValue::Int(9090));
    let record = committed(rollback_cell(&target, 1, &env.opts()).expect("rollback"));
    let key = env.key_for(&path);
    let history_path = env.state.history().join(format!("{key}.jsonl"));
    let lines: Vec<String> = fs::read_to_string(&history_path)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(lines.len(), 2);
    let last: serde_json::Value = serde_json::from_str(&lines[1]).unwrap();
    assert_eq!(last["op"], "rollback");
    assert_eq!(last["epoch"], 2);
    assert_eq!(last["old_hash"], hex(&record.old_hash));
    assert_eq!(last["new_hash"], hex(&record.new_hash));
    assert_eq!(
        last["snapshot_old"],
        record.snapshot_old.display().to_string()
    );
    assert_eq!(
        last["snapshot_new"],
        record.snapshot_new.display().to_string()
    );
    // The snapshots hold the pre- and post-rollback bytes; the file parses.
    assert_eq!(
        env.state.snapshot(&hex(&record.new_hash)).unwrap(),
        b"[daemon]\nport = 8080\nworkers = 4\n"
    );
    let doc = TomlAdapter::new()
        .parse(fs::read(&path).unwrap().as_slice())
        .unwrap();
    assert_eq!(
        doc.value_at_selector("daemon.port").unwrap(),
        &DataValue::Int(8080)
    );
}

// ---------------------------------------------------------------------------
// inverse-delta rollback (ORD-108 Part A)
// ---------------------------------------------------------------------------

fn map_of(pairs: &[(&str, DataValue)]) -> DataValue {
    let mut map = codex_proto::Map::new();
    for (key, value) in pairs {
        map.insert(*key, value.clone());
    }
    DataValue::Map(map)
}

fn cell_value(path: &Path, cell_text: &str) -> DataValue {
    let bytes = fs::read(path).unwrap();
    let adapter = codex_write::adapter_for(path, &bytes).unwrap();
    let doc = adapter.parse(&bytes).unwrap();
    let selector = cell_text.strip_prefix("root.").unwrap();
    doc.value_at_selector(selector).unwrap().clone()
}

fn apply(env: &Env, path: &Path, cell_text: &str, op: Op, value: &DataValue) -> CommitRecord {
    let plan = plan_write(
        &WriteTarget::new(path, cell(cell_text)),
        op,
        value,
        &PlanOptions::new(&env.root),
    )
    .expect("plan");
    committed(codex_write::commit_plan(&plan, &env.opts()).expect("commit"))
}

#[test]
fn fish_add_path_append_rollback_is_byte_identical() {
    // The T107 smoke: the effective writer is the `fish_add_path` line (append-only). Setting the
    // old value with `Op::Set` would double the words (W2 refusal); the inverse delta removes
    // exactly the appended path.
    let env = Env::new();
    let original = "# path only\nfish_add_path ~/.local/bin\n";
    let path = env.write("config.fish", original);
    let target = WriteTarget::new(&path, cell("root.PATH"));
    let set = env.set(&path, "root.PATH", list(&["/opt/homebrew/bin"]));
    let _ = set;
    // Recreate the exact smoke: start over from the original, `+=` one path, rollback.
    fs::write(&path, original).unwrap();
    let env2 = Env::new();
    let path2 = env2.write("config.fish", original);
    let target2 = WriteTarget::new(&path2, cell("root.PATH"));
    let record = apply(
        &env2,
        &path2,
        "root.PATH",
        Op::SetAppend,
        &DataValue::Str("/opt/homebrew/bin".into()),
    );
    assert_eq!(record.op, "append");
    assert_eq!(record.epoch, 1);
    assert_eq!(
        fs::read_to_string(&path2).unwrap(),
        "# path only\nfish_add_path ~/.local/bin /opt/homebrew/bin\n"
    );
    let rolled = committed(rollback_cell(&target2, 1, &env2.opts()).expect("rollback"));
    assert_eq!(rolled.op, "rollback");
    assert_eq!(rolled.epoch, 2);
    assert_eq!(fs::read_to_string(&path2).unwrap(), original, "byte golden");
    let entries = history(&path2, &cell("root.PATH"), &env2.opts()).unwrap();
    assert_eq!(entries[0].op, "rollback");
    assert_eq!(entries[0].value, Some(list(&["~/.local/bin"])));
    // The rollback commit's inverse op was a removal: the history's old value is the appended
    // state and the new value is the original list.
    assert_eq!(
        entries[0].prev,
        Some(list(&["~/.local/bin", "/opt/homebrew/bin"]))
    );
    let _ = target;
}

#[test]
fn fish_remove_then_rollback_re_adds_byte_identically() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN);
    let target = WriteTarget::new(&path, cell("root.PATH"));
    let record = apply(
        &env,
        &path,
        "root.PATH",
        Op::SetRemove,
        &DataValue::Str("/bin".into()),
    );
    assert_eq!(record.op, "remove");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        GOLDEN.replace(
            "set -gx PATH /usr/local/bin /usr/bin /bin",
            "set -gx PATH /usr/local/bin /usr/bin"
        )
    );
    let rolled = committed(rollback_cell(&target, 1, &env.opts()).expect("rollback"));
    assert_eq!(rolled.op, "rollback");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        GOLDEN,
        "re-added at the end"
    );
}

#[test]
fn json_list_remove_then_rollback_re_adds_the_value() {
    let env = Env::new();
    let path = env.write("app.json", "{\n  \"l\": [1, 2, 3]\n}\n");
    let target = WriteTarget::new(&path, cell("root.l"));
    apply(&env, &path, "root.l", Op::SetRemove, &DataValue::Int(3));
    assert_eq!(
        cell_value(&path, "root.l"),
        DataValue::List(vec![DataValue::Int(1), DataValue::Int(2)])
    );
    let rolled = committed(rollback_cell(&target, 1, &env.opts()).expect("rollback"));
    assert_eq!(rolled.op, "rollback");
    assert_eq!(
        cell_value(&path, "root.l"),
        DataValue::List(vec![
            DataValue::Int(1),
            DataValue::Int(2),
            DataValue::Int(3)
        ])
    );
}

#[test]
fn map_key_add_and_remove_inverse_in_json_and_toml() {
    // JSON: adding a key with `+=` is reverted by removing it.
    let env = Env::new();
    let path = env.write("app.json", "{\n  \"m\": {\n    \"a\": 1\n  }\n}\n");
    let original = fs::read_to_string(&path).unwrap();
    let target = WriteTarget::new(&path, cell("root.m"));
    let record = apply(
        &env,
        &path,
        "root.m",
        Op::SetAppend,
        &map_of(&[("b", DataValue::Int(2))]),
    );
    assert_eq!(record.op, "append");
    let after_add = fs::read_to_string(&path).unwrap();
    assert_eq!(
        cell_value(&path, "root.m"),
        map_of(&[("a", DataValue::Int(1)), ("b", DataValue::Int(2))])
    );
    let rolled = committed(rollback_cell(&target, 1, &env.opts()).expect("rollback"));
    assert_eq!(rolled.op, "rollback");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        original,
        "key removed, bytes golden"
    );

    // JSON: removing a key with `-=` is reverted by appending it back.
    let env2 = Env::new();
    let path2 = env2.write("app.json", after_add.as_str());
    let target2 = WriteTarget::new(&path2, cell("root.m"));
    let record = apply(
        &env2,
        &path2,
        "root.m",
        Op::SetRemove,
        &DataValue::Str("b".into()),
    );
    assert_eq!(record.op, "remove");
    assert_eq!(
        cell_value(&path2, "root.m"),
        map_of(&[("a", DataValue::Int(1))])
    );
    let rolled = committed(rollback_cell(&target2, 1, &env2.opts()).expect("rollback"));
    assert_eq!(rolled.op, "rollback");
    assert_eq!(
        cell_value(&path2, "root.m"),
        map_of(&[("a", DataValue::Int(1)), ("b", DataValue::Int(2))])
    );

    // TOML: the same two directions on a table.
    let env3 = Env::new();
    let path3 = env3.write("app.toml", "[m]\na = 1\n");
    let original3 = fs::read_to_string(&path3).unwrap();
    let target3 = WriteTarget::new(&path3, cell("root.m"));
    apply(
        &env3,
        &path3,
        "root.m",
        Op::SetAppend,
        &map_of(&[("b", DataValue::Int(2))]),
    );
    assert_eq!(
        cell_value(&path3, "root.m"),
        map_of(&[("a", DataValue::Int(1)), ("b", DataValue::Int(2))])
    );
    let rolled = committed(rollback_cell(&target3, 1, &env3.opts()).expect("rollback"));
    assert_eq!(rolled.op, "rollback");
    assert_eq!(
        fs::read_to_string(&path3).unwrap(),
        original3,
        "toml key removed, bytes golden"
    );
}

#[test]
fn mixed_change_still_uses_set_of_the_previous_value() {
    // steps > 1: target [1, 2], current [3, 4, 5, 6] — elements both removed and added, so the
    // rule falls back to `Op::Set(target)`.
    let env = Env::new();
    let path = env.write("app.json", "{\n  \"l\": [1, 2]\n}\n");
    let target = WriteTarget::new(&path, cell("root.l"));
    env.set(
        &path,
        "root.l",
        DataValue::List(vec![
            DataValue::Int(3),
            DataValue::Int(4),
            DataValue::Int(5),
        ]),
    );
    apply(&env, &path, "root.l", Op::SetAppend, &DataValue::Int(6));
    let rolled = committed(rollback_cell(&target, 2, &env.opts()).expect("rollback"));
    assert_eq!(rolled.op, "rollback");
    assert_eq!(rolled.epoch, 3, "one Set commit");
    assert_eq!(
        cell_value(&path, "root.l"),
        DataValue::List(vec![DataValue::Int(1), DataValue::Int(2)])
    );
}

#[test]
fn steps_two_uses_a_delta_inverse_with_one_commit_per_element() {
    let env = Env::new();
    let path = env.write("app.json", "{\n  \"l\": [1]\n}\n");
    let target = WriteTarget::new(&path, cell("root.l"));
    apply(&env, &path, "root.l", Op::SetAppend, &DataValue::Int(2));
    apply(&env, &path, "root.l", Op::SetAppend, &DataValue::Int(3));
    assert_eq!(
        cell_value(&path, "root.l"),
        DataValue::List(vec![
            DataValue::Int(1),
            DataValue::Int(2),
            DataValue::Int(3)
        ])
    );
    // -n 2 → the value before epoch 1 is [1]; current [1, 2, 3] → two SetRemove ops, two commits.
    let rolled = committed(rollback_cell(&target, 2, &env.opts()).expect("rollback"));
    assert_eq!(rolled.op, "rollback");
    assert_eq!(rolled.epoch, 4);
    assert_eq!(
        cell_value(&path, "root.l"),
        DataValue::List(vec![DataValue::Int(1)])
    );
    let entries = history(&path, &cell("root.l"), &env.opts()).unwrap();
    assert_eq!(entries[0].op, "rollback");
    assert_eq!(entries[1].op, "rollback");
}
