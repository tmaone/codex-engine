//! ORD-108 Part B: the INV1–INV4 / INV10 corpus over `tests/fixtures/write/` plus the injected
//! INV6 race at the library boundary (plan → external write → commit).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, parse_path};
use codex_write::{
    CommitOptions, CommitOutcome, Op, PlanOptions, StateDir, WriteTarget, adapter_for, commit_plan,
    plan_write, rollback_cell,
};
use tempfile::TempDir;

const FIXTURE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/write");

fn fixture(name: &str) -> Vec<u8> {
    fs::read(Path::new(FIXTURE_DIR).join(name)).expect("fixture")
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
        fs::create_dir(&root).expect("root");
        let root = fs::canonicalize(&root).expect("canonical root");
        let state = StateDir::at(dir.path().join("state")).expect("state");
        Self {
            _dir: dir,
            root,
            state,
        }
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, bytes).expect("write fixture");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("chmod");
        path
    }

    fn opts(&self) -> CommitOptions {
        CommitOptions::new(self.state.clone(), "inv-agent", 1_700_000_000_000)
    }
}

fn cell(text: &str) -> CellPath {
    parse_path(text).expect("cell")
}

fn do_plan(
    env: &Env,
    path: &Path,
    cell_text: &str,
    op: Op,
    value: &DataValue,
) -> Result<codex_write::WritePlan, CodexError> {
    plan_write(
        &WriteTarget::new(path, cell(cell_text)),
        op,
        value,
        &PlanOptions::new(&env.root),
    )
}

/// The cell's value in the file on disk (None when absent / unparseable).
fn value_at(path: &Path, cell_text: &str) -> Option<DataValue> {
    let bytes = fs::read(path).ok()?;
    let adapter = adapter_for(path, &bytes).ok()?;
    let doc = adapter.parse(&bytes).ok()?;
    let selector = cell_text.strip_prefix("root.")?;
    doc.value_at_selector(selector).ok().cloned()
}

fn parse_ok(path: &Path) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    let Ok(adapter) = adapter_for(path, &bytes) else {
        return false;
    };
    adapter.parse(&bytes).is_ok()
}

fn map_of(pairs: &[(&str, DataValue)]) -> DataValue {
    let mut map = codex_proto::Map::new();
    for (key, value) in pairs {
        map.insert(*key, value.clone());
    }
    DataValue::Map(map)
}

/// Type-compatible candidate values for a cell, derived from its current value.
fn candidates(current: &DataValue) -> Vec<DataValue> {
    match current {
        DataValue::Int(_) => vec![DataValue::Int(0), DataValue::Int(42), DataValue::Int(-7)],
        DataValue::Float(_) => vec![DataValue::Float(1.5), DataValue::Float(0.0)],
        DataValue::Bool(flag) => vec![DataValue::Bool(!flag), DataValue::Bool(*flag)],
        DataValue::Str(text) => vec![
            DataValue::Str("plain-word".into()),
            DataValue::Str("with \"quote\" and $dollar".into()),
            DataValue::Str("üñí — ok".into()),
            DataValue::Str(text.clone()),
        ],
        DataValue::List(items) => match items.first() {
            Some(DataValue::Int(_)) => vec![
                DataValue::List(vec![DataValue::Int(7)]),
                DataValue::List(vec![DataValue::Int(1), DataValue::Int(2)]),
            ],
            _ => vec![
                DataValue::List(vec![DataValue::Str("/opt/x".into())]),
                DataValue::List(vec![
                    DataValue::Str("/a b".into()),
                    DataValue::Str("/c".into()),
                ]),
            ],
        },
        DataValue::Map(_) => vec![
            map_of(&[("k", DataValue::Int(1))]),
            map_of(&[("a", DataValue::Int(1)), ("b", DataValue::Str("x".into()))]),
        ],
        DataValue::Null => vec![DataValue::Null],
        _ => Vec::new(),
    }
}

/// fixture file → cells exercised by the INV corpus.
fn fixture_cells() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        (
            "config.fish",
            vec![
                "root.EDITOR",
                "root.LANG",
                "root.GREETING",
                "root.PATH",
                "root.LESS",
            ],
        ),
        (
            "config.toml",
            vec![
                "root.title",
                "root.daemon.port",
                "root.daemon.workers",
                "root.daemon.host",
                "root.daemon.enabled",
                "root.daemon.limits.tags",
                "root.ui.theme",
                "root.ui.window.width",
                "root.servers.alpha",
            ],
        ),
        (
            "pretty.json",
            vec![
                "root.name",
                "root.unicode",
                "root.log.level",
                "root.log.retain",
                "root.log.paths",
                "root.daemon.port",
                "root.daemon.enabled",
                "root.daemon.ratio",
                "root.daemon.flags.verbose",
                "root.daemon.flags.color",
            ],
        ),
        (
            "minified.json",
            vec!["root.a.b", "root.a.c", "root.s", "root.t", "root.f"],
        ),
        ("crlf.fish", vec!["root.EDITOR", "root.PATH"]),
        ("bom.fish", vec!["root.EDITOR", "root.PATH"]),
    ]
}

#[test]
fn inv1_setting_the_current_value_plans_equal_bytes_and_commits_unchanged() {
    for (name, cells) in fixture_cells() {
        for cell_text in cells {
            let env = Env::new();
            let path = env.write(name, &fixture(name));
            let current =
                value_at(&path, cell_text).unwrap_or_else(|| panic!("{name} {cell_text}"));
            let before = fs::read(&path).unwrap();
            let epoch_before = env.state.read_epoch().unwrap();
            let history_before = fs::read_dir(env.state.history()).unwrap().count();
            let snapshots_before = fs::read_dir(env.state.snapshots()).unwrap().count();
            let plan = do_plan(&env, &path, cell_text, Op::Set, &current)
                .unwrap_or_else(|err| panic!("{name} {cell_text}: {err:?}"));
            assert_eq!(plan.new_bytes, before, "{name} {cell_text}: equal bytes");
            let outcome = commit_plan(&plan, &env.opts()).unwrap();
            assert!(
                matches!(outcome, CommitOutcome::Unchanged),
                "{name} {cell_text}: expected Unchanged"
            );
            assert_eq!(
                fs::read(&path).unwrap(),
                before,
                "{name} {cell_text}: bytes"
            );
            assert_eq!(
                env.state.read_epoch().unwrap(),
                epoch_before,
                "{name} {cell_text}: epoch"
            );
            assert_eq!(
                fs::read_dir(env.state.history()).unwrap().count(),
                history_before,
                "{name} {cell_text}: history"
            );
            assert_eq!(
                fs::read_dir(env.state.snapshots()).unwrap().count(),
                snapshots_before,
                "{name} {cell_text}: snapshots"
            );
        }
    }
}

#[test]
fn inv2_inv3_inv4_inv10_over_the_fixture_corpus() {
    let mut successes = 0usize;
    for (name, cells) in fixture_cells() {
        for cell_text in cells {
            let source = fixture(name);
            let probe_env = Env::new();
            let probe_path = probe_env.write(name, &source);
            let Some(original) = value_at(&probe_path, cell_text) else {
                continue;
            };
            for candidate in candidates(&original) {
                if candidate == original {
                    continue; // INV1 covers the equal-value case
                }
                let env = Env::new();
                let path = env.write(name, &fixture(name));
                let Ok(plan) = do_plan(&env, &path, cell_text, Op::Set, &candidate) else {
                    continue;
                };
                successes += 1;
                // INV3: new == old with only the patch range replaced.
                let start = plan.range.start;
                let end = plan.range.end;
                let mut spliced = Vec::new();
                spliced.extend_from_slice(&plan.old_bytes[..start]);
                spliced.extend_from_slice(plan.patch.replacement.as_bytes());
                spliced.extend_from_slice(&plan.old_bytes[end..]);
                assert_eq!(
                    spliced, plan.new_bytes,
                    "{name} {cell_text} {candidate:?}: splice equals new_bytes"
                );
                let adapter = adapter_for(&path, &plan.old_bytes).unwrap();
                let _ = adapter.id();
                // Commit (INV1: a plan whose value already equals the cell is Unchanged).
                let _ = commit_plan(&plan, &env.opts()).unwrap();
                // INV2: type-strict round trip.
                assert!(
                    parse_ok(&path),
                    "{name} {cell_text} {candidate:?}: file re-parses"
                );
                assert_eq!(
                    value_at(&path, cell_text),
                    Some(candidate.clone()),
                    "{name} {cell_text} {candidate:?}: value round-trips"
                );
                let after_first = fs::read(&path).unwrap();
                let epoch_first = env.state.read_epoch().unwrap();
                // INV10: setting the same value twice equals once.
                let plan2 = do_plan(&env, &path, cell_text, Op::Set, &candidate).unwrap();
                assert_eq!(
                    plan2.new_bytes, after_first,
                    "{name} {cell_text}: idempotent plan"
                );
                let outcome2 = commit_plan(&plan2, &env.opts()).unwrap();
                assert!(
                    matches!(outcome2, CommitOutcome::Unchanged),
                    "{name} {cell_text} {candidate:?}: second set is Unchanged"
                );
                assert_eq!(fs::read(&path).unwrap(), after_first);
                assert_eq!(env.state.read_epoch().unwrap(), epoch_first);
                // INV4: rollback restores the prior value and the file still parses.
                let target = WriteTarget::new(&path, cell(cell_text));
                let _ = rollback_cell(&target, 1, &env.opts()).unwrap();
                assert!(parse_ok(&path), "{name} {cell_text}: parses after rollback");
                assert_eq!(
                    value_at(&path, cell_text),
                    Some(original.clone()),
                    "{name} {cell_text} {candidate:?}: rollback restores the prior value"
                );
            }
        }
    }
    assert!(successes > 50, "too few planned cases: {successes}");
}

#[test]
fn inv4_delta_direction_for_list_appends_is_byte_identical() {
    // For list cells, an append is rolled back by a removal: the pre-append bytes return exactly.
    let cases = [
        (
            "config.fish",
            "root.PATH",
            DataValue::Str("/opt/homebrew/bin".into()),
        ),
        ("config.fish", "root.LESS", DataValue::Str("-F".into())),
        (
            "config.toml",
            "root.daemon.limits.tags",
            DataValue::Str("d".into()),
        ),
        (
            "pretty.json",
            "root.log.paths",
            DataValue::Str("/opt/new".into()),
        ),
    ];
    for (name, cell_text, value) in cases {
        let env = Env::new();
        let path = env.write(name, &fixture(name));
        let original = fs::read(&path).unwrap();
        let plan = do_plan(&env, &path, cell_text, Op::SetAppend, &value)
            .unwrap_or_else(|err| panic!("{name} {cell_text}: {err:?}"));
        let _ = commit_plan(&plan, &env.opts()).unwrap();
        assert_ne!(fs::read(&path).unwrap(), original, "{name} {cell_text}");
        let target = WriteTarget::new(&path, cell(cell_text));
        let _ = rollback_cell(&target, 1, &env.opts()).unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            original,
            "{name} {cell_text}: append rollback is byte-identical"
        );
    }
}

// ---------------------------------------------------------------------------
// adversarial paths (INV7-shaped corpus rows built at test time)
// ---------------------------------------------------------------------------

#[test]
fn adversarial_targets_are_refused() {
    let env = Env::new();
    // Hardlink → E_UNSAFE_PATH (nlink > 1).
    let path = env.write("one.json", b"{\n  \"a\": 1\n}\n");
    let hard = env.root.join("hard.json");
    fs::hard_link(&path, &hard).unwrap();
    let err = do_plan(&env, &hard, "root.a", Op::Set, &DataValue::Int(2)).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnsafePath, "hardlink");
    assert_eq!(fs::read(&path).unwrap(), b"{\n  \"a\": 1\n}\n");

    // Symlink escaping the root → E_UNSAFE_PATH.
    let outside = env.root.parent().unwrap().join("outside.json");
    fs::write(&outside, b"{\n  \"a\": 1\n}\n").unwrap();
    let link = env.root.join("link.json");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    let err = do_plan(&env, &link, "root.a", Op::Set, &DataValue::Int(2)).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnsafePath, "symlink out of root");

    // /nix/store-shaped path (no real file) → E_MANAGED.
    let nix = PathBuf::from("/nix/store/0123456789abcdef-source/etc/tool.toml");
    let err = do_plan(&env, &nix, "root.a", Op::Set, &DataValue::Int(2)).unwrap_err();
    assert_eq!(err.code(), ErrorCode::Managed, "nix store");

    // .env → E_UNSUPPORTED_FORMAT.
    let dotenv = env.write("x.env", b"KEY=1\n");
    let err = do_plan(
        &env,
        &dotenv,
        "root.KEY",
        Op::Set,
        &DataValue::Str("2".into()),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnsupportedFormat, ".env");
    assert_eq!(fs::read(&dotenv).unwrap(), b"KEY=1\n");

    // Over-cap file (> 4 MiB) → E_TOO_LARGE.
    let big = env.root.join("big.json");
    let mut contents = String::from("{\n  \"a\": \"");
    contents.push_str(&"x".repeat(4 * 1024 * 1024 + 16));
    contents.push_str("\"\n}\n");
    fs::write(&big, contents).unwrap();
    fs::set_permissions(&big, fs::Permissions::from_mode(0o644)).unwrap();
    let err = do_plan(&env, &big, "root.a", Op::Set, &DataValue::Str("y".into())).unwrap_err();
    assert_eq!(err.code(), ErrorCode::TooLarge, "over-cap");
}

// ---------------------------------------------------------------------------
// INV6 — injected external edit between plan and commit
// ---------------------------------------------------------------------------

#[test]
fn inv6_external_edit_between_plan_and_commit_is_conflict_and_one_replan_commits() {
    let env = Env::new();
    let path = env.write("app.json", b"{\n  \"a\": 1,\n  \"b\": 2\n}\n");
    let plan = do_plan(&env, &path, "root.a", Op::Set, &DataValue::Int(10)).unwrap();
    // Third party replaces the file between plan and commit.
    let third_party = b"{\n  \"a\": 1,\n  \"b\": 2,\n  \"c\": 3\n}\n";
    fs::write(&path, third_party).unwrap();
    let err = commit_plan(&plan, &env.opts()).unwrap_err();
    assert_eq!(err.code(), ErrorCode::Conflict, "CAS conflict expected");
    assert!(err.to_payload().message.contains("conflict:"), "{err:?}");
    // The file still holds the third party's bytes; the lock is released.
    assert_eq!(fs::read(&path).unwrap(), third_party);
    let lock = codex_write::lock_path(&env.state, &path).unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock)
        .unwrap();
    rustix::fs::flock(&held, rustix::fs::FlockOperation::NonBlockingLockExclusive)
        .expect("lock released after the conflict");
    assert_eq!(env.state.read_epoch().unwrap(), 0, "nothing published");
    // §9.4: one re-plan against the new bytes succeeds.
    drop(held);
    let replanned = do_plan(&env, &path, "root.a", Op::Set, &DataValue::Int(10)).unwrap();
    let outcome = commit_plan(&replanned, &env.opts()).unwrap();
    assert!(matches!(outcome, CommitOutcome::Committed(_)));
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["a"], 10);
    assert_eq!(json["c"], 3, "the third party's key is kept");
    assert_eq!(env.state.read_epoch().unwrap(), 1);
}

// ---------------------------------------------------------------------------
// proptest: generated files per format, random cells and values
// ---------------------------------------------------------------------------

use proptest::prelude::*;

#[derive(Debug, Clone)]
enum GenValue {
    Int(i64),
    Str(String),
    Bool(bool),
    List(Vec<String>),
}

fn gen_value() -> impl Strategy<Value = GenValue> {
    prop_oneof![
        (-50i64..50).prop_map(GenValue::Int),
        "[a-z][a-z0-9 ]{0,8}".prop_map(GenValue::Str),
        any::<bool>().prop_map(GenValue::Bool),
        prop::collection::vec("[a-z][a-z0-9]{0,5}", 1..4).prop_map(GenValue::List),
    ]
}

fn as_data(value: &GenValue) -> DataValue {
    match value {
        GenValue::Int(n) => DataValue::Int(*n),
        GenValue::Str(s) => DataValue::Str(s.clone()),
        GenValue::Bool(b) => DataValue::Bool(*b),
        GenValue::List(items) => {
            DataValue::List(items.iter().map(|s| DataValue::Str(s.clone())).collect())
        }
    }
}

#[derive(Debug, Clone)]
enum Format {
    Json,
    Toml,
    Fish,
}

fn format() -> impl Strategy<Value = Format> {
    prop_oneof![Just(Format::Json), Just(Format::Toml), Just(Format::Fish)]
}

/// Build a small file of the format with `n` cells named c0..c{n-1}.
fn render_file(format: &Format, cells: &[GenValue]) -> (String, String, Vec<String>) {
    match format {
        Format::Json => {
            let mut body = String::from("{");
            for (index, value) in cells.iter().enumerate() {
                if index > 0 {
                    body.push(',');
                }
                let text = match value {
                    GenValue::Int(n) => n.to_string(),
                    GenValue::Str(s) => format!("\"{s}\""),
                    GenValue::Bool(b) => b.to_string(),
                    GenValue::List(items) => format!(
                        "[{}]",
                        items
                            .iter()
                            .map(|s| format!("\"{s}\""))
                            .collect::<Vec<_>>()
                            .join(",")
                    ),
                };
                body.push_str(&format!("\n  \"c{index}\": {text}"));
            }
            body.push_str("\n}\n");
            let names = (0..cells.len()).map(|i| format!("root.c{i}")).collect();
            (body, "app.json".to_string(), names)
        }
        Format::Toml => {
            let mut body = String::from("# generated\n[main]\n");
            for (index, value) in cells.iter().enumerate() {
                let text = match value {
                    GenValue::Int(n) => n.to_string(),
                    GenValue::Str(s) => format!("\"{s}\""),
                    GenValue::Bool(b) => b.to_string(),
                    GenValue::List(items) => format!(
                        "[{}]",
                        items
                            .iter()
                            .map(|s| format!("\"{s}\""))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                };
                body.push_str(&format!("c{index} = {text}\n"));
            }
            let names = (0..cells.len())
                .map(|i| format!("root.main.c{i}"))
                .collect();
            (body, "app.toml".to_string(), names)
        }
        Format::Fish => {
            let mut body = String::from("# generated\n");
            for (index, value) in cells.iter().enumerate() {
                let text = match value {
                    GenValue::Int(n) => format!("set -gx C{index} {n}"),
                    GenValue::Str(s) => format!("set -gx C{index} \"{s}\""),
                    GenValue::Bool(b) => {
                        let word = if *b { "yes" } else { "no" };
                        format!("set -gx C{index} {word}")
                    }
                    GenValue::List(items) => {
                        let words: Vec<String> = items.iter().map(|s| format!("\"{s}\"")).collect();
                        format!("set -gx C{index} {}", words.join(" "))
                    }
                };
                body.push_str(&text);
                body.push('\n');
            }
            let names = (0..cells.len()).map(|i| format!("root.C{i}")).collect();
            (body, "app.fish".to_string(), names)
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn property_set_roundtrip_idempotent_and_rollback(
        format in format(),
        cells in prop::collection::vec(gen_value(), 1..4),
        pick in 0usize..4,
        replacement in gen_value(),
    ) {
        let (body, filename, names) = render_file(&format, &cells);
        let env = Env::new();
        let path = env.write(&filename, body.as_bytes());
        let index = pick % names.len();
        let cell_text = &names[index];
        // Only replace with a value of the same cell type class (type-strict gate).
        let original = value_at(&path, cell_text);
        prop_assume!(original.is_some());
        let replacement_data = as_data(&replacement);
        prop_assume!(replacement_data != *original.as_ref().unwrap());
        let Ok(plan) = do_plan(&env, &path, cell_text, Op::Set, &replacement_data) else {
            return Ok(());
        };
        // INV3: the planned bytes are exactly the old bytes with the range spliced.
        let start = plan.range.start;
        let end = plan.range.end;
        let mut spliced = Vec::new();
        spliced.extend_from_slice(&plan.old_bytes[..start]);
        spliced.extend_from_slice(plan.patch.replacement.as_bytes());
        spliced.extend_from_slice(&plan.old_bytes[end..]);
        prop_assert_eq!(&spliced, &plan.new_bytes);
        let _ = commit_plan(&plan, &env.opts()).unwrap();
        // INV2: the cell reads back as the requested value.
        prop_assert_eq!(value_at(&path, cell_text), Some(replacement_data.clone()));
        // INV10: the same set again is Unchanged with identical bytes.
        let bytes_after = fs::read(&path).unwrap();
        let plan2 = do_plan(&env, &path, cell_text, Op::Set, &replacement_data).unwrap();
        prop_assert_eq!(&plan2.new_bytes, &bytes_after);
        let outcome = commit_plan(&plan2, &env.opts()).unwrap();
        prop_assert!(matches!(outcome, CommitOutcome::Unchanged));
        prop_assert_eq!(&fs::read(&path).unwrap(), &bytes_after);
        // INV4: rollback brings the previous value back and the file still parses.
        let target = WriteTarget::new(&path, cell(cell_text));
        let _ = rollback_cell(&target, 1, &env.opts()).unwrap();
        prop_assert!(parse_ok(&path));
        prop_assert_eq!(value_at(&path, cell_text), original);
    }
}
