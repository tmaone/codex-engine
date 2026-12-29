//! T105 committer tests: the §24.5 sequence on real temp files — lock, CAS, temp, metadata,
//! durability, snapshots, rename, verify, publish — plus INV1/INV5/INV6 and the error paths.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use codex_formats::{Adapter, TomlAdapter, content_hash};
use codex_proto::{CodexError, DataValue, ErrorCode, parse_path};
use codex_write::{
    CommitOptions, CommitOutcome, CommitRecord, Op, PlanOptions, StateDir, WritePlan, WriteTarget,
    commit_plan, lock_key, lock_path, plan_write, sweep_stale_tmp,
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

    fn write(&self, name: &str, contents: &str, mode: u32) -> PathBuf {
        let path = self.root.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(&path, contents).expect("write");
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("chmod");
        path
    }

    fn opts(&self) -> CommitOptions {
        CommitOptions::new(self.state.clone(), "test-agent", 1_700_000_000_000)
    }

    fn plan(&self, path: &Path, cell: &str, op: Op, v: DataValue) -> WritePlan {
        plan_write(
            &WriteTarget::new(path, parse_path(cell).expect("cell")),
            op,
            &v,
            &PlanOptions::new(&self.root),
        )
        .expect("plan")
    }

    fn commit(&self, plan: &WritePlan) -> Result<CommitOutcome, CodexError> {
        commit_plan(plan, &self.opts())
    }

    fn tmp_files(&self) -> Vec<String> {
        fs::read_dir(&self.root)
            .expect("read root")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(".codex.") && name.ends_with(".tmp"))
            .collect()
    }

    fn key_for(&self, file: &Path) -> String {
        let lock = lock_path(&self.state, file).expect("lock path");
        lock.file_stem().unwrap().to_str().unwrap().to_string()
    }
}

fn committed(outcome: CommitOutcome) -> CommitRecord {
    match outcome {
        CommitOutcome::Committed(record) => record,
        CommitOutcome::Unchanged => panic!("expected a commit, got Unchanged"),
    }
}

fn message(err: &CodexError) -> String {
    err.to_payload().message
}

fn hint(err: &CodexError) -> String {
    err.to_payload().hint.unwrap_or_default()
}

// ---------------------------------------------------------------------------
// happy paths: fish, toml, json — bytes, mode, snapshots, epoch, history
// ---------------------------------------------------------------------------

struct Case {
    name: &'static str,
    contents: &'static str,
    cell: &'static str,
    op: Op,
    first: DataValue,
    second: DataValue,
}

#[test]
fn happy_paths_fish_toml_json() {
    let cases = [
        Case {
            name: "config.fish",
            contents: GOLDEN,
            cell: "root.PATH",
            op: Op::Set,
            first: list(&["/usr/bin", "/bin"]),
            second: list(&["/usr/bin", "/bin", "/opt/homebrew/bin"]),
        },
        Case {
            name: "app.toml",
            contents: "[daemon]\nport = 8080\nworkers = 4\n",
            cell: "root.daemon.port",
            op: Op::Set,
            first: DataValue::Int(9090),
            second: DataValue::Int(9191),
        },
        Case {
            name: "settings.json",
            contents: "{\n  \"log\": {\n    \"level\": \"info\"\n  }\n}\n",
            cell: "root.log.level",
            op: Op::Set,
            first: DataValue::Str("debug".into()),
            second: DataValue::Str("trace".into()),
        },
    ];
    for case in cases {
        let env = Env::new();
        let path = env.write(case.name, case.contents, 0o644);
        // First commit.
        let plan1 = env.plan(&path, case.cell, case.op, case.first.clone());
        let old_bytes = plan1.old_bytes.clone();
        let new_bytes = plan1.new_bytes.clone();
        assert_ne!(old_bytes, new_bytes, "{}", case.name);
        let record1 = committed(env.commit(&plan1).expect("commit 1"));
        assert_eq!(fs::read(&path).expect("read"), new_bytes, "{}", case.name);
        assert_eq!(record1.epoch, 1, "{}", case.name);
        assert_eq!(record1.file, path);
        assert_eq!(record1.canonical_path, fs::canonicalize(&path).unwrap());
        assert_eq!(record1.op, "set");
        assert_eq!(record1.agent, "test-agent");
        assert_eq!(record1.ts, 1_700_000_000_000);
        assert_eq!(record1.old_hash, content_hash(&old_bytes));
        assert_eq!(record1.new_hash, content_hash(&new_bytes));
        // Mode preserved.
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o644, "{}", case.name);
        // Snapshots: old and new bytes, content-addressed.
        assert_eq!(
            record1.snapshot_old,
            env.state.snapshot_path(&content_hash(&old_bytes))
        );
        assert_eq!(
            record1.snapshot_new,
            env.state.snapshot_path(&content_hash(&new_bytes))
        );
        assert_eq!(
            env.state.snapshot(&hex(&content_hash(&old_bytes))).unwrap(),
            old_bytes
        );
        assert_eq!(
            env.state.snapshot(&hex(&content_hash(&new_bytes))).unwrap(),
            new_bytes
        );
        let snap_mode = fs::metadata(&record1.snapshot_old)
            .unwrap()
            .permissions()
            .mode()
            & 0o7777;
        assert_eq!(snap_mode, 0o600);
        // No temp files left behind.
        assert!(
            env.tmp_files().is_empty(),
            "{}: {:?}",
            case.name,
            env.tmp_files()
        );
        // Epoch 1, one history line.
        assert_eq!(env.state.read_epoch().unwrap(), 1);
        let key = env.key_for(&path);
        let history_path = env.state.history().join(format!("{key}.jsonl"));
        let lines: Vec<String> = fs::read_to_string(&history_path)
            .expect("history")
            .lines()
            .map(str::to_string)
            .collect();
        assert_eq!(lines.len(), 1, "{}", case.name);
        let entry: serde_json::Value = serde_json::from_str(&lines[0]).expect("json line");
        assert_eq!(entry["epoch"], 1);
        assert_eq!(entry["op"], "set");
        assert_eq!(entry["agent"], "test-agent");
        assert_eq!(entry["ts"], 1_700_000_000_000u64);
        assert_eq!(entry["old_hash"], hex(&content_hash(&old_bytes)));
        assert_eq!(entry["new_hash"], hex(&content_hash(&new_bytes)));
        assert_eq!(
            entry["canonical_path"],
            fs::canonicalize(&path).unwrap().display().to_string()
        );
        assert_eq!(
            entry["snapshot_old"],
            record1.snapshot_old.display().to_string()
        );
        assert_eq!(
            entry["snapshot_new"],
            record1.snapshot_new.display().to_string()
        );

        // Second commit on the same file: epoch 2, two history lines.
        let plan2 = env.plan(&path, case.cell, case.op, case.second);
        let record2 = committed(env.commit(&plan2).expect("commit 2"));
        assert_eq!(record2.epoch, 2, "{}", case.name);
        assert_eq!(fs::read(&path).expect("read"), plan2.new_bytes);
        assert_eq!(env.state.read_epoch().unwrap(), 2);
        let lines: Vec<String> = fs::read_to_string(&history_path)
            .expect("history")
            .lines()
            .map(str::to_string)
            .collect();
        assert_eq!(lines.len(), 2, "{}", case.name);
        let second: serde_json::Value = serde_json::from_str(&lines[1]).expect("json line");
        assert_eq!(second["epoch"], 2);
        assert_eq!(second["old_hash"], hex(&content_hash(&plan2.old_bytes)));
        assert_eq!(second["new_hash"], hex(&content_hash(&plan2.new_bytes)));
        assert_eq!(
            fs::read_to_string(&path).map(|s| s.len()).unwrap(),
            plan2.new_bytes.len()
        );
    }
}

#[test]
fn lockfile_is_created_0600_and_survives() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN, 0o644);
    let plan = env.plan(&path, "root.PATH", Op::Set, list(&["/usr/bin"]));
    let lock = lock_path(&env.state, &path).unwrap();
    assert!(!lock.exists());
    committed(env.commit(&plan).expect("commit"));
    let mode = fs::metadata(&lock).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode, 0o600);
    // A second commit re-uses the same file: still present.
    let plan2 = env.plan(&path, "root.PATH", Op::Set, list(&["/bin"]));
    committed(env.commit(&plan2).expect("commit 2"));
    assert!(lock.exists());
}

// ---------------------------------------------------------------------------
// INV1: identical bytes → Unchanged, nothing touched
// ---------------------------------------------------------------------------

#[test]
fn inv1_unchanged_plan_writes_nothing() {
    let env = Env::new();
    let contents = "{\n  \"a\": 1\n}\n";
    let path = env.write("unchanged.json", contents, 0o644);
    let before = fs::metadata(&path).unwrap().modified().unwrap();
    // Setting the same value yields identical bytes.
    let plan = env.plan(&path, "root.a", Op::Set, DataValue::Int(1));
    assert_eq!(plan.new_bytes, plan.old_bytes);
    let outcome = env.commit(&plan).expect("commit");
    assert_eq!(outcome, CommitOutcome::Unchanged);
    assert_eq!(fs::read_to_string(&path).unwrap(), contents);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
    assert_eq!(env.state.read_epoch().unwrap(), 0);
    assert!(env.tmp_files().is_empty());
    assert!(
        fs::read_dir(env.state.snapshots())
            .unwrap()
            .next()
            .is_none()
    );
    // Nothing written to history either.
    let history_files: Vec<_> = fs::read_dir(env.state.history())
        .unwrap()
        .flatten()
        .collect();
    assert!(history_files.is_empty());
}

// ---------------------------------------------------------------------------
// INV6: external edit between plan and commit → E_CONFLICT, no retry, lock released
// ---------------------------------------------------------------------------

#[test]
fn inv6_external_edit_is_a_conflict() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN, 0o644);
    let plan = env.plan(&path, "root.PATH", Op::Set, list(&["/opt/bin"]));
    // Someone else edits the file between plan and commit.
    let external = GOLDEN.replace("set -gx EDITOR vim", "set -gx EDITOR nano");
    fs::write(&path, &external).unwrap();
    let err = env.commit(&plan).expect_err("conflict");
    assert_eq!(err.code(), ErrorCode::Conflict);
    let msg = message(&err);
    assert!(msg.contains("planned base blake3"), "{msg}");
    assert!(
        msg.contains(&hex(&content_hash(GOLDEN.as_bytes()))[..16]),
        "{msg}"
    );
    assert!(
        msg.contains(&hex(&content_hash(external.as_bytes()))[..16]),
        "{msg}"
    );
    assert!(hint(&err).contains("re-plan"));
    // The file on disk is the third party's bytes; no temp left.
    assert_eq!(fs::read_to_string(&path).unwrap(), external);
    assert!(env.tmp_files().is_empty());
    assert_eq!(env.state.read_epoch().unwrap(), 0);
    // The lock was released: a fresh plan and commit succeed.
    let plan2 = env.plan(&path, "root.PATH", Op::Set, list(&["/opt/bin"]));
    let record = committed(env.commit(&plan2).expect("commit after re-plan"));
    assert_eq!(record.epoch, 1);
    assert_eq!(record.old_hash, content_hash(external.as_bytes()));
}

#[test]
fn inv6_file_vanished_and_symlink_appeared() {
    let env = Env::new();
    let path = env.write("gone.fish", GOLDEN, 0o644);
    let plan = env.plan(&path, "root.PATH", Op::Set, list(&["/opt/bin"]));
    fs::remove_file(&path).unwrap();
    let err = env.commit(&plan).expect_err("vanished");
    assert_eq!(err.code(), ErrorCode::Conflict);
    assert!(message(&err).contains("vanished"));
    assert!(env.tmp_files().is_empty());

    // Symlink that appeared after the plan → E_UNSAFE_PATH.
    let path = env.write("swap.fish", GOLDEN, 0o644);
    let plan = env.plan(&path, "root.PATH", Op::Set, list(&["/opt/bin"]));
    let decoy = env.write("decoy.fish", GOLDEN, 0o644);
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&decoy, &path).unwrap();
    let err = env.commit(&plan).expect_err("symlink");
    assert_eq!(err.code(), ErrorCode::UnsafePath);
    assert!(message(&err).contains("symlink"));
    assert!(env.tmp_files().is_empty());
}

// ---------------------------------------------------------------------------
// lock: E_BUSY with the retry hint, release, never-unlinked
// ---------------------------------------------------------------------------

#[test]
fn lock_held_is_busy_with_the_retry_hint() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN, 0o644);
    let plan = env.plan(&path, "root.PATH", Op::Set, list(&["/opt/bin"]));
    let lock_file = lock_path(&env.state, &path).unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_file)
        .expect("open lock");
    rustix::fs::flock(&held, rustix::fs::FlockOperation::NonBlockingLockExclusive).expect("flock");
    let opts = env.opts().with_lock_wait_ms(60);
    let start = Instant::now();
    let err = commit_plan(&plan, &opts).expect_err("busy");
    let elapsed = start.elapsed();
    assert_eq!(err.code(), ErrorCode::Busy);
    assert!(
        hint(&err).contains("retry after 60 ms"),
        "hint: {}",
        hint(&err)
    );
    assert!(elapsed >= Duration::from_millis(55), "{elapsed:?}");
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
    // Nothing happened to the file.
    assert_eq!(fs::read_to_string(&path).unwrap(), GOLDEN);
    assert!(env.tmp_files().is_empty());
    // Release: the commit now succeeds and the lockfile stays on disk.
    drop(held);
    let record = committed(commit_plan(&plan, &env.opts()).expect("commit after release"));
    assert_eq!(record.epoch, 1);
    assert!(lock_file.exists());
}

#[test]
fn lock_key_is_stable_nfc_folded_and_per_file() {
    let a = lock_key(1, 2, "config.fish");
    assert_eq!(a.len(), 64);
    assert_eq!(a, lock_key(1, 2, "config.fish"));
    // NFC folding: precomposed and decomposed é give the same key.
    assert_eq!(
        lock_key(1, 2, "caf\u{00e9}.fish"),
        lock_key(1, 2, "cafe\u{0301}.fish")
    );
    assert_ne!(a, lock_key(1, 2, "other.fish"));
    assert_ne!(a, lock_key(9, 2, "config.fish"));
    assert_ne!(a, lock_key(1, 9, "config.fish"));
    // Two files in one directory get different lock names, and the same file is stable.
    let env = Env::new();
    let one = env.write("one.fish", GOLDEN, 0o644);
    let two = env.write("two.fish", GOLDEN, 0o644);
    assert_eq!(
        lock_path(&env.state, &one).unwrap(),
        lock_path(&env.state, &one).unwrap()
    );
    assert_ne!(
        lock_path(&env.state, &one).unwrap(),
        lock_path(&env.state, &two).unwrap()
    );
}

// ---------------------------------------------------------------------------
// INV5: two plans on one file — second conflicts, re-plan then commit
// ---------------------------------------------------------------------------

#[test]
fn inv5_second_plan_conflicts_until_replanned() {
    let env = Env::new();
    let contents = "[a]\nx = 1\ny = 2\n";
    let path = env.write("two.toml", contents, 0o644);
    let plan_a = env.plan(&path, "root.a.x", Op::Set, DataValue::Int(10));
    let plan_b = env.plan(&path, "root.a.y", Op::Set, DataValue::Int(20));
    let record_a = committed(env.commit(&plan_a).expect("commit A"));
    assert_eq!(record_a.epoch, 1);
    let err = env.commit(&plan_b).expect_err("B conflicts");
    assert_eq!(err.code(), ErrorCode::Conflict);
    // File has only A's change.
    assert_eq!(fs::read_to_string(&path).unwrap(), "[a]\nx = 10\ny = 2\n");
    // Re-plan B against the new bytes, commit.
    let plan_b = env.plan(&path, "root.a.y", Op::Set, DataValue::Int(20));
    let record_b = committed(env.commit(&plan_b).expect("commit B re-planned"));
    assert_eq!(record_b.epoch, 2);
    let final_text = fs::read_to_string(&path).unwrap();
    assert_eq!(final_text, "[a]\nx = 10\ny = 20\n");
    // The file parses and holds both values.
    let doc = TomlAdapter::new()
        .parse(final_text.as_bytes())
        .expect("parses");
    assert_eq!(doc.value_at_selector("a.x").unwrap(), &DataValue::Int(10));
    assert_eq!(doc.value_at_selector("a.y").unwrap(), &DataValue::Int(20));
}

// ---------------------------------------------------------------------------
// metadata: mode, owner, xattrs, ACLs (macOS), mtime choice
// ---------------------------------------------------------------------------

#[test]
fn metadata_mode_owner_xattr_and_mtime() {
    let env = Env::new();
    let path = env.write("meta.fish", GOLDEN, 0o640);
    let old_uid = fs::metadata(&path).unwrap().uid();
    // Old mtime far in the past, so the commit's mtime is clearly newer.
    let past = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(past))
        .unwrap();
    // A user xattr, when the filesystem supports one.
    let xattr_name = "com.example.codex-test";
    let xattr_ok = xattr::set(&path, xattr_name, b"kept").is_ok();
    let plan = env.plan(&path, "root.PATH", Op::Set, list(&["/bin"]));
    committed(env.commit(&plan).expect("commit"));
    let meta = fs::metadata(&path).unwrap();
    assert_eq!(meta.permissions().mode() & 0o7777, 0o640);
    assert_eq!(meta.uid(), old_uid);
    let new_mtime = meta.modified().unwrap();
    assert!(
        new_mtime > past,
        "mtime must advance: {new_mtime:?} <= {past:?}"
    );
    let now = SystemTime::now();
    let ahead = new_mtime.duration_since(now).unwrap_or(Duration::ZERO);
    let behind = now.duration_since(new_mtime).unwrap_or(Duration::ZERO);
    assert!(ahead < Duration::from_secs(60) && behind < Duration::from_secs(60));
    if xattr_ok {
        assert_eq!(
            xattr::get(&path, xattr_name).unwrap().as_deref(),
            Some(&b"kept"[..])
        );
    }
}

#[test]
fn acl_survives_on_macos_when_available() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let env = Env::new();
    let path = env.write("acl.fish", GOLDEN, 0o644);
    let status = std::process::Command::new("chmod")
        .arg("+a")
        .arg("everyone allow read")
        .arg(&path)
        .status();
    let Ok(status) = status else { return };
    if !status.success() {
        return; // chmod +a unavailable in this environment: skip with the recorded note
    }
    let plan = env.plan(&path, "root.PATH", Op::Set, list(&["/bin"]));
    committed(env.commit(&plan).expect("commit"));
    let listing = std::process::Command::new("ls")
        .arg("-le")
        .arg(&path)
        .output();
    let Ok(listing) = listing else { return };
    if !listing.status.success() {
        return;
    }
    let text = String::from_utf8_lossy(&listing.stdout);
    assert!(text.contains("allow read"), "ACL entry lost: {text}");
}

#[test]
fn immutable_flag_is_refused_with_the_chflags_hint() {
    if !cfg!(target_os = "macos") {
        return; // the flag check is a macOS row (st_flags); Linux has no UF_IMMUTABLE
    }
    let env = Env::new();
    let path = env.write("immutable.fish", GOLDEN, 0o644);
    let plan = env.plan(&path, "root.PATH", Op::Set, list(&["/bin"]));
    let status = std::process::Command::new("chflags")
        .arg("uchg")
        .arg(&path)
        .status();
    let Ok(status) = status else { return };
    if !status.success() {
        return;
    }
    let err = env.commit(&plan).expect_err("immutable");
    // The temp file was cleaned up even though the error happened after its creation.
    assert!(
        env.tmp_files().is_empty(),
        "temps left: {:?}",
        env.tmp_files()
    );
    // Whether the flag is caught at the plan or the commit: either way E_FORBIDDEN with the hint.
    assert_eq!(err.code(), ErrorCode::Forbidden);
    assert!(hint(&err).contains("chflags nouchg"), "{}", hint(&err));
    let _ = std::process::Command::new("chflags")
        .arg("nouchg")
        .arg(&path)
        .status();
    assert_eq!(fs::read_to_string(&path).unwrap(), GOLDEN);
}

// ---------------------------------------------------------------------------
// stale sweep: dead PID removed, live PID kept
// ---------------------------------------------------------------------------

#[test]
fn stale_sweep_removes_dead_pids_only() {
    let env = Env::new();
    let mut child = std::process::Command::new("/usr/bin/true")
        .spawn()
        .expect("spawn");
    let dead_pid = child.id();
    let _ = child.wait();
    let dead = env.root.join(format!(".codex.{dead_pid}.deadbeef.tmp"));
    let live = env
        .root
        .join(format!(".codex.{}.cafe.tmp", std::process::id()));
    let unrelated = env.root.join("keep.txt");
    fs::write(&dead, b"stale").unwrap();
    fs::write(&live, b"live").unwrap();
    fs::write(&unrelated, b"x").unwrap();
    // Direct sweep.
    sweep_stale_tmp(&env.root);
    assert!(!dead.exists());
    assert!(live.exists());
    assert!(unrelated.exists());

    // Sweep at commit start removes a dead temp; the current process's temp is never touched.
    let path = env.write("config.fish", GOLDEN, 0o644);
    fs::write(&dead, b"stale again").unwrap();
    let plan = env.plan(&path, "root.PATH", Op::Set, list(&["/opt/bin"]));
    committed(env.commit(&plan).expect("commit"));
    assert!(!dead.exists());
    assert!(live.exists());
    fs::remove_file(&live).unwrap();
}

// ---------------------------------------------------------------------------
// verify step: a doctored result_hash reports overwritten_by_other, never restores
// ---------------------------------------------------------------------------

#[test]
fn verify_failure_is_overwritten_by_other_with_snapshot_hint() {
    let env = Env::new();
    let path = env.write("verify.fish", GOLDEN, 0o644);
    let mut plan = env.plan(&path, "root.PATH", Op::Set, list(&["/opt/bin"]));
    let old_hash = plan.old_bytes_hash;
    let new_bytes = plan.new_bytes.clone();
    // Doctor the plan's result hash so the post-rename verification mismatches.
    plan.patch.result_hash = [0u8; 32];
    let err = env.commit(&plan).expect_err("verify mismatch");
    assert_eq!(err.code(), ErrorCode::Conflict);
    let msg = message(&err);
    assert!(msg.starts_with("overwritten_by_other:"), "{msg}");
    let snapshot_hint = format!("state/snapshots/{}", hex(&old_hash));
    assert!(
        hint(&err).contains(&snapshot_hint) || hint(&err).contains("snapshots"),
        "hint: {}",
        hint(&err)
    );
    assert!(hint(&err).contains(&hex(&old_hash)), "hint: {}", hint(&err));
    // The written bytes stayed on disk (never auto-restored) and nothing was published.
    assert_eq!(fs::read(&path).unwrap(), new_bytes);
    assert_eq!(env.state.read_epoch().unwrap(), 0);
    assert!(env.tmp_files().is_empty());
    let _ = snapshot_hint;
}

// ---------------------------------------------------------------------------
// state dir hardening (integration view)
// ---------------------------------------------------------------------------

#[test]
fn state_dirs_are_0700_and_snapshots_0600() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN, 0o644);
    let mode = fs::metadata(env.state.root()).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode, 0o700);
    for dir in [
        env.state.snapshots(),
        env.state.locks(),
        env.state.history(),
    ] {
        let mode = fs::metadata(&dir).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode, 0o700, "{}", dir.display());
    }
    let plan = env.plan(&path, "root.PATH", Op::Set, list(&["/opt/bin"]));
    let record = committed(env.commit(&plan).expect("commit"));
    let mode = fs::metadata(&record.snapshot_new)
        .unwrap()
        .permissions()
        .mode()
        & 0o7777;
    assert_eq!(mode, 0o600);
    let history_mode = fs::metadata(
        env.state
            .history()
            .join(format!("{}.jsonl", env.key_for(&path))),
    )
    .unwrap()
    .permissions()
    .mode()
        & 0o7777;
    assert_eq!(history_mode, 0o600);
    let epoch_mode = fs::metadata(env.state.epoch_path())
        .unwrap()
        .permissions()
        .mode()
        & 0o7777;
    assert_eq!(epoch_mode, 0o600);
}
