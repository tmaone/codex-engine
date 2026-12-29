//! Fixture-based integration and golden tests (ORD-007, M0-DoR D7).
//!
//! The fixture home lives at `tests/fixtures/home` (repo root) and is described in
//! `tests/fixtures/README.md`; expected outputs are checked in under `tests/fixtures/golden/`.
//! Every test copies the fixture into a temp dir (symlinks preserved), pins the files' mtimes to
//! [`FIXED_MTIME`], and runs the real `codex` binary with a fixture environment
//! (`PATH=/fixture/bin:/usr/bin:/bin`, `HOME`/`PWD` = the copy).
//!
//! Regenerate the goldens after an intended output change:
//! `CODEX_UPDATE_GOLDEN=1 cargo test -p codex-cli --test fixtures_golden` then review the diff.
//!
//! Filesystem-dependent fields are masked before comparison: every `mtime` becomes `<mtime>`
//! (files are separately asserted equal to [`FIXED_MTIME`]; symlink mtimes cannot be set with
//! std) and a `directory` node's `size` becomes `<dir-size>` (APFS vs ext4). An absolute path is
//! masked as `<home>` in `get-dotenv-desc.json`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

use serde_json::Value;
use tempfile::TempDir;

/// 2023-11-14T22:13:20Z — the mtime every fixture file gets in its temp copy.
const FIXED_MTIME: u64 = 1_700_000_000;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_codex")
}

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn golden_path(name: &str) -> PathBuf {
    fixtures_dir().join("golden").join(name)
}

/// Copy the fixture home into a temp dir; regular files get [`FIXED_MTIME`].
fn copy_fixture_home() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = fixtures_dir().join("home");
    let dst = dir.path().join("home");
    copy_tree(&src, &dst).expect("copy fixture home");
    dir
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let metadata = std::fs::symlink_metadata(&from)?;
        if metadata.file_type().is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(&from)?, &to)?;
        } else if metadata.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            std::fs::copy(&from, &to)?;
            let fixed = SystemTime::UNIX_EPOCH + Duration::from_secs(FIXED_MTIME);
            std::fs::OpenOptions::new()
                .write(true)
                .open(&to)?
                .set_times(std::fs::FileTimes::new().set_modified(fixed))?;
        }
    }
    Ok(())
}

/// The fixture environment: a fixed `PATH`, and the fixture copy as `HOME`/`PWD`.
struct Fixture {
    _dir: TempDir,
    home: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = copy_fixture_home();
        let home = dir.path().join("home");
        Self { _dir: dir, home }
    }

    fn codex(&self, args: &[&str]) -> Output {
        Command::new(bin())
            .args(args)
            .env_clear()
            .env("PATH", "/fixture/bin:/usr/bin:/bin")
            .env("HOME", &self.home)
            .env("PWD", &self.home)
            .output()
            .expect("run codex")
    }

    fn ok(&self, args: &[&str]) -> String {
        let output = self.codex(args);
        assert!(
            output.status.success(),
            "codex {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.stderr.is_empty(),
            "codex {args:?} wrote stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("utf-8 stdout")
    }

    fn stderr_of_error(&self, args: &[&str]) -> String {
        let output = self.codex(args);
        assert_eq!(
            output.status.code(),
            Some(1),
            "codex {args:?} should exit 1, stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.stdout.is_empty(),
            "codex {args:?} wrote stdout on error: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        String::from_utf8(output.stderr).expect("utf-8 stderr")
    }
}

/// Compare `actual` with the golden file, or write it when `CODEX_UPDATE_GOLDEN` is set.
fn golden(name: &str, actual: &str) {
    let path = golden_path(name);
    if std::env::var_os("CODEX_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().expect("golden dir")).expect("create golden dir");
        std::fs::write(&path, actual).expect("write golden");
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing golden {}: {e}", path.display()));
    assert_eq!(
        actual,
        expected,
        "output differs from golden {} (regenerate with CODEX_UPDATE_GOLDEN=1 if intended)",
        path.display()
    );
}

/// Mask the filesystem-dependent fields of a `tree --json` document.
fn mask_tree(node: &mut Value) {
    let Some(object) = node.as_object_mut() else {
        return;
    };
    if object.contains_key("mtime") {
        object.insert("mtime".to_string(), Value::String("<mtime>".into()));
    }
    if object.get("kind") == Some(&Value::String("directory".into())) {
        object.insert("size".to_string(), Value::String("<dir-size>".into()));
    }
    if let Some(children) = object.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            mask_tree(child);
        }
    }
}

fn masked_pretty(json: &str) -> String {
    let mut value: Value = serde_json::from_str(json).expect("valid json");
    mask_tree(&mut value);
    let mut text = serde_json::to_string_pretty(&value).expect("pretty");
    text.push('\n');
    text
}

fn find_node<'a>(node: &'a Value, cell: &str) -> Option<&'a Value> {
    if node.get("cell") == Some(&Value::String(cell.into())) {
        return Some(node);
    }
    for child in node.get("children")?.as_array()? {
        if let Some(found) = find_node(child, cell) {
            return Some(found);
        }
    }
    None
}

// ─────────────────────────────── golden: get ───────────────────────────────

#[test]
fn golden_get_env_path_json_compact() {
    let fixture = Fixture::new();
    let out = fixture.ok(&["get", "env.PATH", "--json"]);
    golden("get-env-path.compact.json", &out);
    let parsed: Value = serde_json::from_str(&out).expect("valid json");
    let items = parsed["value"].as_array().expect("value array");
    assert_eq!(items.len(), 3);
    assert_eq!(items[0]["$path"], "/fixture/bin");
    assert_eq!(parsed["type"], "List[Path]");
    assert_eq!(parsed["kind"], "env");
}

#[test]
fn golden_get_env_path_json_pretty() {
    let fixture = Fixture::new();
    let out = fixture.ok(&["get", "env.PATH", "--json", "--pretty"]);
    golden("get-env-path.pretty.json", &out);
}

#[test]
fn golden_get_env_path_type_text() {
    let fixture = Fixture::new();
    let out = fixture.ok(&["get", "env.PATH@type"]);
    golden("get-env-path-type.txt", &out);
    assert_eq!(out, "List[Path]\n");
}

#[test]
fn golden_get_env_path_facets_batch_json() {
    let fixture = Fixture::new();
    let out = fixture.ok(&["get", "env.PATH@type,@desc", "--json"]);
    golden("get-env-path-type-desc.json", &out);
    let parsed: Value = serde_json::from_str(&out).expect("valid json");
    assert_eq!(parsed["facets"]["type"], "List[Path]");
    assert_eq!(parsed["facets"]["desc"], "environment variable PATH");
    // Requested facets only.
    assert_eq!(parsed["facets"].as_object().expect("facets").len(), 2);
}

#[test]
fn golden_tree_env_depth1_json() {
    let fixture = Fixture::new();
    let out = fixture.ok(&["tree", "env", "--json"]);
    golden("tree-env-depth1.json", &out);
}

// ─────────────────────────────── golden: R1 absent domain ───────────────────────────────

#[test]
fn golden_absent_domain_is_a_cell_not_an_error() {
    // R1: a domain with no provider on this machine exists and reports absence, exit 0.
    let fixture = Fixture::new();
    let out = fixture.ok(&["get", "pkg", "--json"]);
    golden("get-pkg-absent.json", &out);
    let parsed: Value = serde_json::from_str(&out).expect("valid json");
    assert!(parsed["kind"].is_null());
    assert!(parsed["value"].is_null());
    assert!(
        parsed["facets"]["desc"]
            .as_str()
            .expect("desc")
            .contains("absent"),
        "{out}"
    );

    // A child under an absent domain reports absence the same way (never E_NOT_FOUND).
    let child = fixture.ok(&["get", "pkg.brew.installed.eza", "--json"]);
    let child: Value = serde_json::from_str(&child).expect("valid json");
    assert_eq!(child["cell"], "pkg.brew.installed.eza");
    assert!(child["kind"].is_null());
    assert!(
        child["facets"]["desc"]
            .as_str()
            .expect("desc")
            .contains("absent"),
        "{child}"
    );
}

// ─────────────────────────────── golden: errors ───────────────────────────────

#[test]
fn golden_errors_are_stable_stderr_exit_1() {
    let fixture = Fixture::new();

    let stderr = fixture.stderr_of_error(&["get", "widget"]);
    golden("error-unknown-domain.txt", &stderr);

    let stderr = fixture.stderr_of_error(&["get", "env.PATH@descc"]);
    golden("error-no-facet.txt", &stderr);

    let stderr = fixture.stderr_of_error(&["get", "env.PATH."]);
    golden("error-parse.txt", &stderr);

    let stderr = fixture.stderr_of_error(&["get", "fs.~.missing"]);
    golden("error-not-found.txt", &stderr);
    assert!(stderr.contains("fs.~.missing"), "{stderr}");

    let stderr = fixture.stderr_of_error(&["tree", "widget"]);
    assert!(stderr.starts_with("E_UNKNOWN_DOMAIN: "), "{stderr}");
}

// ─────────────────────────────── golden: tree over the fixture home ───────────────────────────────

#[test]
fn golden_tree_home_depth2_is_the_fixture_tree() {
    let fixture = Fixture::new();
    let out = fixture.ok(&["tree", "fs.~", "--depth", "2", "--json", "--pretty"]);
    let parsed: Value = serde_json::from_str(&out).expect("valid json");

    // Exact file facts: sizes are the byte lengths of the fixture files; file mtimes are the
    // pinned FIXED_MTIME (2023-11-14T22:13:20Z).
    let notes = find_node(&parsed, "fs.~.\"notes.txt\"").expect("notes.txt");
    assert_eq!(notes["size"], 11);
    assert_eq!(notes["mtime"], FIXED_MTIME);
    assert_eq!(notes["kind"], "file");
    let dotenv = find_node(&parsed, "fs.~.\".env\"").expect(".env");
    assert_eq!(dotenv["size"], 35);
    assert_eq!(dotenv["mtime"], FIXED_MTIME);
    let settings = find_node(&parsed, "fs.~.\"settings.toml\"").expect("settings.toml");
    assert_eq!(settings["size"], 37);
    let spaced = find_node(&parsed, "fs.~.\"a b.txt\"").expect("a b.txt");
    assert_eq!(spaced["size"], 12);
    // `docs/deep/leaf.txt` is at depth 3 — not listed by a depth-2 tree; `get` reaches it (R2 test).
    assert!(find_node(&parsed, "fs.~.docs.deep.\"leaf.txt\"").is_none());

    // Symlinks are not followed: kind file, listed target length as size, no children, and the
    // directory symlink has no children even though its target has.
    let notes_link = find_node(&parsed, "fs.~.\"link-to-notes.txt\"").expect("link-to-notes.txt");
    assert_eq!(notes_link["kind"], "file");
    assert_eq!(notes_link["size"], 9); // "notes.txt"
    assert_eq!(
        notes_link["children"].as_array().expect("children").len(),
        0
    );
    let docs_link = find_node(&parsed, "fs.~.docs-link").expect("docs-link");
    assert_eq!(docs_link["kind"], "file");
    assert_eq!(docs_link["size"], 4); // "docs"
    assert_eq!(docs_link["children"].as_array().expect("children").len(), 0);

    // Depth 2 stops: docs/deep is a directory with no children listed.
    let deep = find_node(&parsed, "fs.~.docs.deep").expect("docs.deep");
    assert_eq!(deep["kind"], "directory");
    assert_eq!(deep["children"].as_array().expect("children").len(), 0);
    assert!(
        parsed.get("truncated").is_none(),
        "small fixture is not capped"
    );

    // Compare the masked document (mtime, directory size) with the checked-in golden.
    let masked = masked_pretty(&out);
    golden("tree-home-depth2.masked.json", &masked);
}

// ─────────────────────────────── R3: opaque files ───────────────────────────────

#[test]
fn golden_get_dotenv_desc_is_metadata_not_content() {
    let fixture = Fixture::new();
    let out = fixture.ok(&["get", "fs.~.\".env\"@desc", "--json"]);
    let masked = out.replace(&fixture.home.display().to_string(), "<home>");
    golden("get-dotenv-desc.json", &masked);
    let parsed: Value = serde_json::from_str(&out).expect("valid json");
    assert_eq!(parsed["kind"], "file");
    assert_eq!(parsed["facets"]["desc"], "file");
}

#[test]
fn opaque_files_are_not_parsed_or_echoed() {
    // R3: files are opaque until a field is requested; the skeleton never reads content, and
    // nothing in M0 surfaces a config file's bytes.
    let fixture = Fixture::new();
    let markers = [
        "TOKEN=",
        "fixture-not-a-secret",
        "DEBUG=1",
        "name = \"fixture\"",
        "[section]",
        "value = 7",
    ];
    let outputs = [
        fixture.ok(&["get", "fs.~.\".env\"", "--json"]),
        fixture.ok(&["get", "fs.~.\".env\"@desc", "--json"]),
        fixture.ok(&["get", "fs.~.\".env\"@size", "--json"]),
        fixture.ok(&["get", "fs.~.\".env\"@value", "--json"]),
        fixture.ok(&["get", "fs.~.\"settings.toml\"", "--json"]),
        fixture.ok(&["get", "fs.~.\"settings.toml\"@desc", "--json"]),
        fixture.ok(&["tree", "fs.~", "--depth", "2", "--json"]),
        fixture.ok(&["tree", "fs.~", "--depth", "2"]),
    ];
    for output in &outputs {
        for marker in markers {
            assert!(
                !output.contains(marker),
                "file content marker {marker:?} leaked into output: {output}"
            );
        }
    }

    // Metadata that IS asked for: the size is the file's byte length...
    let size = fixture.ok(&["get", "fs.~.\".env\"@size"]);
    assert_eq!(size, "35\n");
    // ...and @hash reads the bytes only when explicitly requested (blake3, first 16 hex).
    let hash = fixture.ok(&["get", "fs.~.\".env\"@hash", "--json"]);
    let hash: Value = serde_json::from_str(&hash).expect("valid json");
    let expected: String = blake3::hash(b"TOKEN=fixture-not-a-secret\nDEBUG=1\n")
        .to_hex()
        .as_str()
        .chars()
        .take(16)
        .collect();
    assert_eq!(hash["facets"]["hash"], expected);

    // Without @hash the skeleton carries a null hash with its reason (R10), and no content.
    let plain: Value =
        serde_json::from_str(&fixture.ok(&["get", "fs.~.\".env\"@hash", "--json"])).expect("json");
    assert_eq!(plain["facets"]["hash"], expected);
    let value = fixture.ok(&["get", "fs.~.\"settings.toml\"", "--json"]);
    let value: Value = serde_json::from_str(&value).expect("valid json");
    assert!(
        value["value"]["$path"]
            .as_str()
            .expect("path value")
            .ends_with("/settings.toml")
    );
}

// ─────────────────────────────── R2: the address is the same string ───────────────────────────────

#[test]
fn r2_cell_path_string_is_identical_across_outputs() {
    let fixture = Fixture::new();
    for cell in [
        "env.PATH",
        "fs.~.\".env\"",
        "fs.~.docs",
        "fs.~.docs.deep",
        "fs.~.docs.\"readme.md\"",
        "fs.~.docs.deep.\"leaf.txt\"",
        "fs.~.\"a b.txt\"",
    ] {
        let out = fixture.ok(&["get", cell, "--json"]);
        let parsed: Value = serde_json::from_str(&out).expect("valid json");
        assert_eq!(
            parsed["cell"], cell,
            "cell field must echo the address string"
        );
    }
    // The error message carries the same string.
    let stderr = fixture.stderr_of_error(&["get", "fs.~.nope"]);
    assert!(stderr.contains("`fs.~.nope`"), "{stderr}");
    // And a tree child's cell is its parent's address plus the segment.
    let tree: Value =
        serde_json::from_str(&fixture.ok(&["tree", "fs.~", "--depth", "1", "--json"]))
            .expect("json");
    let names: Vec<&str> = tree["children"]
        .as_array()
        .expect("children")
        .iter()
        .map(|child| child["cell"].as_str().expect("cell"))
        .collect();
    assert_eq!(
        names,
        vec![
            "fs.~.\".env\"",
            "fs.~.\"a b.txt\"",
            "fs.~.\"link-to-notes.txt\"",
            "fs.~.\"notes.txt\"",
            "fs.~.\"settings.toml\"",
            "fs.~.docs",
            "fs.~.docs-link",
        ]
    );
}
