//! T104 gate tests: happy paths for fish/toml/json (byte-exact plans, dry-run goldens, nothing
//! written), the §24.8 refusal rows (pure classification), W7 on real temp files, the request-level
//! W2, and the read-only guarantee.

use std::fs;
use std::path::PathBuf;

use codex_formats::{Adapter, content_hash, resolve_range};
use codex_proto::{CellPath, CodexError, DataValue, ErrorCode, parse_path};
use codex_write::{FileMeta, Op, PlanOptions, RefusalRequest, Refusals, WriteTarget, plan_write};
use tempfile::TempDir;

const GOLDEN: &str = include_str!("fixtures/golden_config.fish");

fn value(json: &str) -> DataValue {
    let parsed: serde_json::Value = serde_json::from_str(json).expect("test value is JSON");
    DataValue::from_json(parsed).expect("test value converts to DataValue")
}

fn cell(text: &str) -> CellPath {
    parse_path(text).expect("test cell path parses")
}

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

fn short(hash: &[u8; 32]) -> String {
    hex(hash).chars().take(16).collect()
}

struct Env {
    dir: TempDir,
    root: PathBuf,
}

impl Env {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().join("root");
        fs::create_dir(&root).expect("root dir");
        let root = fs::canonicalize(&root).expect("canonical root");
        Self { dir, root }
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.root.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(&path, contents).expect("write");
        path
    }

    fn opts(&self) -> PlanOptions {
        PlanOptions::new(&self.root)
    }
}

fn code(err: &CodexError) -> ErrorCode {
    err.code()
}

fn message(err: &CodexError) -> String {
    err.to_payload().message
}

fn hint(err: &CodexError) -> String {
    err.to_payload().hint.unwrap_or_default()
}

fn do_plan(
    adapter: &str,
    target: &WriteTarget,
    op: Op,
    v: DataValue,
    opts: &PlanOptions,
) -> Result<codex_write::WritePlan, CodexError> {
    let _ = adapter;
    plan_write(target, op, &v, opts)
}

// ---------------------------------------------------------------------------
// happy paths: fish, toml, json — nothing written, goldens pinned
// ---------------------------------------------------------------------------

#[test]
fn fish_happy_path_golden() {
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN);
    let before_meta = fs::metadata(&path).expect("stat");
    let target = WriteTarget::new(&path, cell("root.PATH"));
    let plan = do_plan(
        "fish",
        &target,
        Op::Set,
        list(&["/usr/local/bin", "/opt/bin", "/bin"]),
        &env.opts(),
    )
    .expect("plan");

    // Nothing was written: same bytes, same mtime.
    assert_eq!(fs::read(&path).unwrap(), GOLDEN.as_bytes());
    let after_meta = fs::metadata(&path).expect("stat");
    assert_eq!(
        before_meta.modified().unwrap(),
        after_meta.modified().unwrap()
    );
    assert_eq!(before_meta.len(), after_meta.len());

    let expected_new = GOLDEN.replace(
        "set -gx PATH /usr/local/bin /usr/bin /bin",
        "set -gx PATH /usr/local/bin /opt/bin /bin",
    );
    assert_eq!(plan.file, path);
    assert_eq!(plan.adapter, "fish");
    assert_eq!(plan.cell, "root.PATH");
    assert_eq!(plan.op, Op::Set);
    assert_eq!(plan.new_bytes, expected_new.as_bytes());
    assert_eq!(plan.old_bytes, GOLDEN.as_bytes());
    assert_eq!(plan.old_bytes_hash, content_hash(GOLDEN.as_bytes()));
    assert_eq!(plan.new_bytes_hash, content_hash(expected_new.as_bytes()));
    assert_eq!(plan.patch.base_hash, plan.old_bytes_hash);
    assert_eq!(plan.patch.result_hash, plan.new_bytes_hash);
    assert_eq!(plan.patch.anchor.kind.as_str(), "fish_set_values");
    assert_eq!(plan.patch.anchor.selector, "PATH");
    assert_eq!(plan.patch.replacement, " /usr/local/bin /opt/bin /bin");
    assert_eq!(plan.warnings.len(), 1);
    assert!(plan.meta.is_regular);

    let text = plan.render();
    let expected_text = format!(
        "dry-run: set root.PATH on {} (fish)\n  anchor: fish_set_values at line 9, col 1\n  - set -gx PATH /usr/local/bin /usr/bin /bin\n  + set -gx PATH /usr/local/bin /opt/bin /bin\n  warnings:\n    - multi-writer: PATH is also written at line 8, col 1\n  base blake3: {}  result blake3: {}  bytes {} -> {}\n  nothing written (dry-run)\n",
        plan.file.display(),
        short(&plan.old_bytes_hash),
        short(&plan.new_bytes_hash),
        GOLDEN.len(),
        expected_new.len()
    );
    assert_eq!(text, expected_text);
    assert_eq!(codex_write::render_plan(&plan), expected_text);

    let expected_json = format!(
        "{{\n  \"adapter\": \"fish\",\n  \"anchor\": {{\n    \"kind\": \"fish_set_values\",\n    \"selector\": \"PATH\"\n  }},\n  \"base_hash\": \"{}\",\n  \"cell\": \"root.PATH\",\n  \"file\": \"{}\",\n  \"new_bytes\": {},\n  \"old_bytes\": {},\n  \"replacement\": \" /usr/local/bin /opt/bin /bin\",\n  \"result_hash\": \"{}\",\n  \"status\": \"dry-run\",\n  \"warnings\": [\n    {{\n      \"kind\": \"multi-writer\",\n      \"message\": \"multi-writer: PATH is also written at line 8, col 1\"\n    }}\n  ]\n}}\n",
        hex(&plan.old_bytes_hash),
        plan.file.canonicalize().unwrap().display(),
        expected_new.len(),
        GOLDEN.len(),
        hex(&plan.new_bytes_hash)
    );
    assert_eq!(plan.to_json(), expected_json);
}

#[test]
fn fish_noop_dry_run_and_creation() {
    // += of an existing element: NoOp warning, no change, file untouched.
    let env = Env::new();
    let path = env.write("config.fish", GOLDEN);
    let target = WriteTarget::new(&path, cell("root.PATH"));
    let plan = do_plan(
        "fish",
        &target,
        Op::SetAppend,
        DataValue::Str("/usr/bin".into()),
        &env.opts(),
    )
    .expect("plan");
    assert_eq!(plan.new_bytes, GOLDEN.as_bytes());
    assert!(
        plan.warnings
            .iter()
            .any(|w| matches!(w, codex_write::Warning::NoOp { .. }))
    );
    let text = plan.render();
    assert!(text.contains("  (no change)\n"), "{text}");
    assert!(text.contains("  warnings:\n    - no-op: "), "{text}");
    assert!(text.ends_with("  nothing written (dry-run)\n"));

    // Creation at EOF: one + line, no - line.
    let env = Env::new();
    let path = env.write("config.fish", "# c\n");
    let target = WriteTarget::new(&path, cell("root.NEW"));
    let plan = do_plan("fish", &target, Op::Set, list(&["x", "y"]), &env.opts()).expect("plan");
    assert_eq!(plan.new_bytes, b"# c\nset -gx NEW x y\n");
    let text = plan.render();
    assert!(
        text.contains("  + set -gx NEW x y\n") && !text.contains("  - "),
        "{text}"
    );
}

#[test]
fn toml_happy_path_golden() {
    let env = Env::new();
    let contents = "[daemon]\nport = 8080\nworkers = 4\n";
    let path = env.write("app.toml", contents);
    let target = WriteTarget::new(&path, cell("root.daemon.port"));
    let plan = do_plan("toml", &target, Op::Set, DataValue::Int(9090), &env.opts()).expect("plan");
    assert_eq!(fs::read_to_string(&path).unwrap(), contents);
    assert_eq!(plan.adapter, "toml");
    assert_eq!(
        String::from_utf8(plan.new_bytes.clone()).unwrap(),
        "[daemon]\nport = 9090\nworkers = 4\n"
    );
    assert_eq!(plan.patch.anchor.selector, "daemon.port");
    let expected_text = format!(
        "dry-run: set root.daemon.port on {} (toml)\n  anchor: object_member at line 2, col 1\n  - port = 8080\n  + port = 9090\n  base blake3: {}  result blake3: {}  bytes 33 -> 33\n  nothing written (dry-run)\n",
        plan.file.display(),
        short(&content_hash(contents.as_bytes())),
        short(&content_hash(b"[daemon]\nport = 9090\nworkers = 4\n"))
    );
    assert_eq!(plan.render(), expected_text);
    let expected_json = format!(
        "{{\n  \"adapter\": \"toml\",\n  \"anchor\": {{\n    \"kind\": \"object_member\",\n    \"selector\": \"daemon.port\"\n  }},\n  \"base_hash\": \"{}\",\n  \"cell\": \"root.daemon.port\",\n  \"file\": \"{}\",\n  \"new_bytes\": 33,\n  \"old_bytes\": 33,\n  \"replacement\": \"9090\",\n  \"result_hash\": \"{}\",\n  \"status\": \"dry-run\",\n  \"warnings\": []\n}}\n",
        hex(&content_hash(contents.as_bytes())),
        plan.file.display(),
        hex(&content_hash(b"[daemon]\nport = 9090\nworkers = 4\n"))
    );
    assert_eq!(plan.to_json(), expected_json);
}

#[test]
fn json_happy_path_golden() {
    let env = Env::new();
    let contents = "{\n  \"log\": {\n    \"level\": \"info\"\n  }\n}\n";
    let path = env.write("settings.json", contents);
    let target = WriteTarget::new(&path, cell("root.log.level"));
    let plan = do_plan(
        "json",
        &target,
        Op::Set,
        DataValue::Str("debug".into()),
        &env.opts(),
    )
    .expect("plan");
    assert_eq!(fs::read_to_string(&path).unwrap(), contents);
    assert_eq!(plan.adapter, "json");
    let new_contents = "{\n  \"log\": {\n    \"level\": \"debug\"\n  }\n}\n";
    assert_eq!(
        String::from_utf8(plan.new_bytes.clone()).unwrap(),
        new_contents
    );
    let expected_text = format!(
        "dry-run: set root.log.level on {} (json)\n  anchor: object_member at line 3, col 5\n  -     \"level\": \"info\"\n  +     \"level\": \"debug\"\n  base blake3: {}  result blake3: {}  bytes 39 -> 40\n  nothing written (dry-run)\n",
        plan.file.display(),
        short(&content_hash(contents.as_bytes())),
        short(&content_hash(new_contents.as_bytes()))
    );
    assert_eq!(plan.render(), expected_text);
    let expected_json = format!(
        "{{\n  \"adapter\": \"json\",\n  \"anchor\": {{\n    \"kind\": \"object_member\",\n    \"selector\": \"log.level\"\n  }},\n  \"base_hash\": \"{}\",\n  \"cell\": \"root.log.level\",\n  \"file\": \"{}\",\n  \"new_bytes\": 40,\n  \"old_bytes\": 39,\n  \"replacement\": \"\\\"debug\\\"\",\n  \"result_hash\": \"{}\",\n  \"status\": \"dry-run\",\n  \"warnings\": []\n}}\n",
        hex(&content_hash(contents.as_bytes())),
        plan.file.display(),
        hex(&content_hash(new_contents.as_bytes()))
    );
    assert_eq!(plan.to_json(), expected_json);
}

#[test]
fn unknown_extension_json_is_picked_by_strong_sniff() {
    let env = Env::new();
    let path = env.write("settings.txt", "{\"a\": 1}\n");
    let target = WriteTarget::new(&path, cell("root.a"));
    let plan = do_plan("json", &target, Op::Set, DataValue::Int(2), &env.opts()).expect("plan");
    assert_eq!(plan.adapter, "json");
    assert_eq!(plan.new_bytes, b"{\"a\": 2}\n");
}

// ---------------------------------------------------------------------------
// the §24.8 refusal table, pure classification
// ---------------------------------------------------------------------------

fn meta_normal() -> FileMeta {
    FileMeta::new(0o644, 501, 1, true)
}

fn classify(
    requested: &str,
    resolved: &str,
    meta: &FileMeta,
    cell: &str,
    op: Op,
    v: &DataValue,
    break_link: bool,
) -> Option<CodexError> {
    let cell = parse_path(cell).unwrap();
    let requested = PathBuf::from(requested);
    let resolved = PathBuf::from(resolved);
    Refusals::classify(&RefusalRequest {
        requested: &requested,
        resolved: &resolved,
        meta,
        cell: &cell,
        op,
        value: v,
        break_link,
    })
}

#[test]
fn refusal_nix_store_via_link_or_resolved() {
    let meta = meta_normal();
    let v = list(&["x"]);
    // Resolved into the store, requested path in the user's tree.
    let err = classify(
        "/Users/u/.config/fish/config.fish",
        "/nix/store/abc123-source/home/.config/fish/config.fish",
        &meta,
        "root.PATH",
        Op::Set,
        &v,
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::Managed);
    assert!(message(&err).contains("home-manager"));
    let h = hint(&err);
    assert!(
        h.contains("the value comes from /nix/store/abc123-source"),
        "{h}"
    );
    assert!(h.contains("edit the module"), "{h}");
    assert!(h.contains("set --detach"), "{h}");
    // Requested path itself in the store.
    let err = classify(
        "/nix/store/zzz-tool/etc/tool.conf",
        "/nix/store/zzz-tool/etc/tool.conf",
        &meta,
        "root.a",
        Op::Set,
        &value("1"),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::Managed);
}

#[test]
fn refusal_macos_preferences_domain() {
    let meta = meta_normal();
    let v = DataValue::Bool(true);
    let err = classify(
        "/Users/u/Library/Preferences/com.example.app.plist",
        "/Users/u/Library/Preferences/com.example.app.plist",
        &meta,
        "root.tls",
        Op::Set,
        &v,
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::Managed);
    assert!(message(&err).contains("cfprefsd"));
    assert_eq!(
        hint(&err),
        "owned by cfprefsd; use `defaults write com.example.app tls -bool true`"
    );
    // A string and an array value.
    let err = classify(
        "/Library/Preferences/com.example.app.plist",
        "/Library/Preferences/com.example.app.plist",
        &meta,
        "root.log.level",
        Op::Set,
        &DataValue::Str("debug".into()),
        false,
    )
    .expect("refused");
    assert_eq!(
        hint(&err),
        "owned by cfprefsd; use `defaults write com.example.app level -string debug`"
    );
    let err = classify(
        "/Library/Preferences/com.example.app.plist",
        "/Library/Preferences/com.example.app.plist",
        &meta,
        "root.paths",
        Op::Set,
        &list(&["/a", "/b"]),
        false,
    )
    .expect("refused");
    assert_eq!(
        hint(&err),
        "owned by cfprefsd; use `defaults write com.example.app paths -array (/a, /b)`"
    );
}

#[test]
fn refusal_sip_forbidden() {
    let err = classify(
        "/usr/bin/true",
        "/usr/bin/true",
        &meta_normal(),
        "root.a",
        Op::Set,
        &value("1"),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::Forbidden);
    assert_eq!(hint(&err), "protected by SIP; not writable even as root");
    let err = classify(
        "/System/Library/x.plist",
        "/System/Library/x.plist",
        &meta_normal(),
        "root.a",
        Op::Set,
        &value("1"),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::Forbidden);
}

#[test]
fn refusal_elevation_renders_the_command_line() {
    let v = DataValue::Int(4);
    let err = classify(
        "/etc/app.conf",
        "/etc/app.conf",
        &meta_normal(),
        "root.k",
        Op::Set,
        &v,
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::NeedsElevation);
    assert_eq!(
        hint(&err),
        "sudo codex-elevated set --file /etc/app.conf root.k = 4"
    );
    let err = classify(
        "/usr/local/etc/app.conf",
        "/usr/local/etc/app.conf",
        &meta_normal(),
        "root.k",
        Op::SetAppend,
        &DataValue::Str("x".into()),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::NeedsElevation);
    assert_eq!(
        hint(&err),
        "sudo codex-elevated set --file /usr/local/etc/app.conf root.k += \"x\""
    );
    // /Library (not Preferences) needs elevation too.
    let err = classify(
        "/Library/foo.conf",
        "/Library/foo.conf",
        &meta_normal(),
        "root.k",
        Op::Set,
        &v,
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::NeedsElevation);
}

#[test]
fn refusal_brew_keg_and_xattr() {
    let err = classify(
        "/opt/homebrew/Cellar/demo/1.2/etc/demo.conf",
        "/opt/homebrew/Cellar/demo/1.2/etc/demo.conf",
        &meta_normal(),
        "root.k",
        Op::Set,
        &value("1"),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::Managed);
    let h = hint(&err);
    assert!(h.contains("package-owned"), "{h}");
    assert!(h.contains("/opt/homebrew/etc/demo/demo.conf"), "{h}");
    assert!(h.contains("replaced on upgrade"), "{h}");
    // The @managed_by=brew xattr on any path.
    let meta = meta_normal().with_brew_managed(true);
    let err = classify(
        "/tmp/demo.conf",
        "/tmp/demo.conf",
        &meta,
        "root.k",
        Op::Set,
        &value("1"),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::Managed);
    assert!(hint(&err).contains("/opt/homebrew/etc/demo.conf"));
}

#[test]
fn refusal_t0_root_0444() {
    let meta = FileMeta::new(0o444, 0, 1, true);
    let err = classify(
        "/var/db/app.conf",
        "/var/db/app.conf",
        &meta,
        "root.k",
        Op::Set,
        &value("4"),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::NotWritable);
    assert!(message(&err).contains("T0"));
    let h = hint(&err);
    assert!(h.contains("owner root (uid 0), mode 0444"), "{h}");
    assert!(
        h.contains("sudo codex-elevated set --file /var/db/app.conf root.k = 4"),
        "{h}"
    );
    // A user-owned 0444 file is not the T0 row (the OS refuses the write instead).
    let meta = FileMeta::new(0o444, 501, 1, true);
    assert!(
        classify(
            "/var/db/app.conf",
            "/var/db/app.conf",
            &meta,
            "root.k",
            Op::Set,
            &value("4"),
            false
        )
        .is_none()
    );
}

#[test]
fn refusal_regular_and_hardlink() {
    // Not a regular file (fifo/device/socket/directory).
    let meta = FileMeta::new(0o600, 501, 1, false);
    let err = classify(
        "/tmp/pipe",
        "/tmp/pipe",
        &meta,
        "root.k",
        Op::Set,
        &value("1"),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::UnsafePath);
    assert!(message(&err).contains("not a regular file"));
    // A hard link is refused with the --break-link hint, and allowed with break_link.
    let meta = FileMeta::new(0o644, 501, 2, true);
    let err = classify(
        "/tmp/x.conf",
        "/tmp/x.conf",
        &meta,
        "root.k",
        Op::Set,
        &value("1"),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::UnsafePath);
    assert_eq!(
        hint(&err),
        "nlink=2; replacing breaks the link; pass --break-link to proceed"
    );
    assert!(
        classify(
            "/tmp/x.conf",
            "/tmp/x.conf",
            &meta,
            "root.k",
            Op::Set,
            &value("1"),
            true
        )
        .is_none()
    );
}

#[test]
fn refusal_precedence_prefers_the_earlier_row() {
    // /etc plus root-0444: elevation wins (the earlier row).
    let meta = FileMeta::new(0o444, 0, 1, true);
    let err = classify(
        "/etc/app.conf",
        "/etc/app.conf",
        &meta,
        "root.k",
        Op::Set,
        &value("4"),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::NeedsElevation);
    // /Library/Preferences is a preferences domain, not elevation.
    let err = classify(
        "/Library/Preferences/x.plist",
        "/Library/Preferences/x.plist",
        &meta_normal(),
        "root.k",
        Op::Set,
        &value("1"),
        false,
    )
    .expect("refused");
    assert_eq!(code(&err), ErrorCode::Managed);
}

// ---------------------------------------------------------------------------
// the gate on real temp files: W7, path rules, formats, parse errors, W2
// ---------------------------------------------------------------------------

#[test]
fn target_path_rules() {
    let env = Env::new();
    let fixture = env.write("config.fish", GOLDEN);
    let cell = cell("root.PATH");
    let v = list(&["x"]);

    // Missing file: M1 never creates files.
    let target = WriteTarget::new(env.root.join("missing.fish"), cell.clone());
    let err = plan_write(&target, Op::Set, &v, &env.opts()).expect_err("missing");
    assert_eq!(code(&err), ErrorCode::NotFound);

    // `..` component.
    let target = WriteTarget::new(env.root.join("..").join("escape.fish"), cell.clone());
    let err = plan_write(&target, Op::Set, &v, &env.opts()).expect_err("dotdot");
    assert_eq!(code(&err), ErrorCode::UnsafePath);
    assert!(message(&err).contains(".."));

    // Relative path.
    let target = WriteTarget::new(PathBuf::from("config.fish"), cell.clone());
    let err = plan_write(&target, Op::Set, &v, &env.opts()).expect_err("relative");
    assert_eq!(code(&err), ErrorCode::UnsafePath);

    // Outside the root.
    let outside = env.dir.path().join("outside.fish");
    fs::write(&outside, GOLDEN).expect("outside");
    let target = WriteTarget::new(&outside, cell.clone());
    let err = plan_write(&target, Op::Set, &v, &env.opts()).expect_err("outside root");
    assert_eq!(code(&err), ErrorCode::UnsafePath);
    let msg = message(&err);
    assert!(msg.contains("resolved target"), "{msg}");
    assert!(msg.contains(&env.root.display().to_string()), "{msg}");
    // --allow-outside-state lets it through.
    let opts = env.opts().with_allow_outside_state(true);
    let plan = plan_write(&target, Op::Set, &v, &opts).expect("allowed outside");
    assert_eq!(plan.file, fs::canonicalize(&outside).unwrap());

    // A configured root that does not exist.
    let target = WriteTarget::new(&fixture, cell.clone());
    let bad_opts = PlanOptions::new(env.dir.path().join("no-such-root"));
    let err = plan_write(&target, Op::Set, &v, &bad_opts).expect_err("bad root");
    assert_eq!(code(&err), ErrorCode::UnsafePath);

    // `@secret` stub.
    let target = WriteTarget::new(&fixture, cell.clone()).with_secret(true);
    let err = plan_write(&target, Op::Set, &v, &env.opts()).expect_err("secret");
    assert_eq!(code(&err), ErrorCode::SecretMasked);
    assert!(message(&err).contains("credential"));
    assert!(message(&err).contains("--reveal"));
    let opts = env.opts().with_allow_secret(true);
    assert!(plan_write(&target, Op::Set, &v, &opts).is_ok());
}

#[test]
fn symlinks_inside_the_root_are_followed_and_escapes_refused() {
    let env = Env::new();
    let real = env.write("real.fish", GOLDEN);
    let alias = env.root.join("alias.fish");
    std::os::unix::fs::symlink(&real, &alias).expect("symlink");
    let target = WriteTarget::new(&alias, cell("root.PATH"));
    let plan = plan_write(&target, Op::Set, &list(&["/opt/bin"]), &env.opts()).expect("plan");
    assert_eq!(plan.file, real);
    assert_eq!(
        String::from_utf8(plan.new_bytes.clone()).unwrap(),
        GOLDEN.replace(
            "set -gx PATH /usr/local/bin /usr/bin /bin",
            "set -gx PATH /opt/bin"
        )
    );

    // A symlink pointing outside the root is an escape (V45).
    let outside = env.dir.path().join("outside.fish");
    fs::write(&outside, GOLDEN).expect("outside");
    let escape = env.root.join("escape.fish");
    std::os::unix::fs::symlink(&outside, &escape).expect("symlink");
    let target = WriteTarget::new(&escape, cell("root.PATH"));
    let err = plan_write(&target, Op::Set, &list(&["/x"]), &env.opts()).expect_err("escape");
    assert_eq!(code(&err), ErrorCode::UnsafePath);
    let msg = message(&err);
    assert!(
        msg.contains(&fs::canonicalize(&outside).unwrap().display().to_string()),
        "{msg}"
    );
    assert!(msg.contains(&env.root.display().to_string()), "{msg}");
    // --allow-outside-state allows it explicitly.
    let opts = env.opts().with_allow_outside_state(true);
    let plan = plan_write(&target, Op::Set, &list(&["/x"]), &opts).expect("allowed");
    assert_eq!(plan.file, fs::canonicalize(&outside).unwrap());
}

#[test]
fn hardlink_requires_break_link() {
    let env = Env::new();
    let path = env.write("a.fish", GOLDEN);
    let second = env.root.join("b.fish");
    fs::hard_link(&path, &second).expect("hard link");
    let target = WriteTarget::new(&path, cell("root.PATH"));
    let err = plan_write(&target, Op::Set, &list(&["/x"]), &env.opts()).expect_err("hardlink");
    assert_eq!(code(&err), ErrorCode::UnsafePath);
    assert_eq!(
        hint(&err),
        "nlink=2; replacing breaks the link; pass --break-link to proceed"
    );
    let opts = env.opts().with_break_link(true);
    let plan = plan_write(&target, Op::Set, &list(&["/x"]), &opts).expect("break-link");
    assert_eq!(plan.meta.nlink, 2);
}

#[test]
fn unsupported_formats_name_the_format_and_read_only_status() {
    let env = Env::new();
    let v = list(&["x"]);
    for (name, contents, expect) in [
        ("config.yaml", "a: 1\n", "YAML"),
        ("config.yml", "a: 1\n", "YAML"),
        ("prefs.plist", "<plist/>\n", "plist"),
        ("data.csv", "a,b\n", "CSV/TSV"),
        (".env", "NAME=1\n", ".env"),
        ("config.ini", "[a]\nb=1\n", "INI/conf"),
        ("conf", "set -gx A 1\n", "extension-less"),
    ] {
        let path = env.write(name, contents);
        let target = WriteTarget::new(&path, cell("root.a"));
        let err = plan_write(&target, Op::Set, &v, &env.opts()).expect_err(name);
        assert_eq!(code(&err), ErrorCode::UnsupportedFormat, "{name}");
        let msg = message(&err);
        assert!(msg.contains(expect), "{name}: {msg}");
        assert!(msg.contains("read-only"), "{name}: {msg}");
    }
}

#[test]
fn pre_existing_parse_error_is_refused_with_span_and_hint() {
    let env = Env::new();
    let v = DataValue::Int(1);
    for (name, contents) in [
        ("bad.toml", "a = \n"),
        ("bad.json", "{\"a\": }\n"),
        ("bad.fish", "))) not fish at all (( (\n"),
    ] {
        let path = env.write(name, contents);
        let target = WriteTarget::new(&path, cell("root.a"));
        let err = plan_write(&target, Op::Set, &v, &env.opts()).expect_err(name);
        assert_eq!(code(&err), ErrorCode::Parse, "{name}");
        let payload = err.to_payload();
        assert!(payload.span.is_some(), "{name}: no span");
        let h = payload.hint.unwrap_or_default();
        assert!(
            h.contains("refusing to edit a file that does not parse"),
            "{name}: {h}"
        );
        assert!(h.contains("V56"), "{name}: {h}");
    }
}

#[test]
fn request_level_w2_is_type_strict() {
    // JSON: a string for an integer cell is E_VALIDATION.
    let env = Env::new();
    let path = env.write("n.json", "{\n  \"n\": 1\n}\n");
    let target = WriteTarget::new(&path, cell("root.n"));
    let err = plan_write(&target, Op::Set, &DataValue::Str("4".into()), &env.opts())
        .expect_err("type-strict");
    assert_eq!(code(&err), ErrorCode::Validation);
    let msg = message(&err);
    assert!(msg.contains("type-strict"), "{msg}");
    assert!(msg.contains("integer"), "{msg}");
    assert!(msg.contains("string"), "{msg}");
    // The same type goes through.
    let plan = plan_write(&target, Op::Set, &DataValue::Int(2), &env.opts()).expect("plan");
    assert_eq!(plan.new_bytes, b"{\n  \"n\": 2\n}\n");

    // TOML: a string for an integer cell is E_VALIDATION.
    let path = env.write("app.toml", "port = 8080\n");
    let target = WriteTarget::new(&path, cell("root.port"));
    let err = plan_write(
        &target,
        Op::Set,
        &DataValue::Str("9090".into()),
        &env.opts(),
    )
    .expect_err("type-strict");
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("integer"));

    // Fish: a scalar for a list cell is the adapter's E_TYPE remapped to E_VALIDATION.
    let path = env.write("config.fish", "set -gx A 1\n");
    let target = WriteTarget::new(&path, cell("root.A"));
    let err = plan_write(&target, Op::Set, &DataValue::Int(2), &env.opts()).expect_err("type");
    assert_eq!(code(&err), ErrorCode::Validation);
    assert!(message(&err).contains("declared type"));
}

#[test]
fn over_cap_file_is_too_large() {
    let env = Env::new();
    let path = env.root.join("big.fish");
    let bytes = vec![b'#'; 4 * 1024 * 1024 + 1];
    fs::write(&path, &bytes).expect("write big");
    let target = WriteTarget::new(&path, cell("root.A"));
    let err = plan_write(&target, Op::Set, &list(&["x"]), &env.opts()).expect_err("too large");
    assert_eq!(code(&err), ErrorCode::TooLarge);
    let msg = message(&err);
    assert!(msg.contains("4194304"), "{msg}");
    assert!(msg.contains("4194305"), "{msg}");
    assert!(hint(&err).contains("actual 4194305 bytes"));
}

#[test]
fn unwritable_directory_is_dir_not_writable() {
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new();
    let dir = env.root.join("ro");
    fs::create_dir(&dir).expect("dir");
    let file = dir.join("config.fish");
    fs::write(&file, GOLDEN).expect("write");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).expect("chmod");
    let target = WriteTarget::new(&file, cell("root.PATH"));
    let err = plan_write(&target, Op::Set, &list(&["/x"]), &env.opts()).expect_err("dir ro");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).expect("restore");
    assert_eq!(code(&err), ErrorCode::DirNotWritable);
    assert!(message(&err).contains("0555"));
}

#[test]
fn anchor_gone_is_what_the_commit_time_resolution_reports() {
    // The gate plans against a file; if the file changes before the commit resolves the anchor,
    // `resolve_range` on a fresh parse reports E_ANCHOR_GONE (the commit's re-plan is T105).
    let env = Env::new();
    let path = env.write("config.fish", "set -gx A 1\n");
    let target = WriteTarget::new(&path, cell("root.A"));
    let plan = plan_write(&target, Op::Set, &list(&["2"]), &env.opts()).expect("plan");
    let adapter = codex_formats::FishAdapter::new();
    let changed = adapter.parse(b"set -gx B 1\n").expect("parse");
    let err = resolve_range(&changed, &plan.patch.anchor).expect_err("gone");
    assert_eq!(code(&err), ErrorCode::AnchorGone);
}

#[test]
fn refused_files_are_never_modified() {
    let env = Env::new();
    let path = env.write("bad.json", "{\"a\": }\n");
    let before = fs::read(&path).unwrap();
    let target = WriteTarget::new(&path, cell("root.a"));
    let _ = plan_write(&target, Op::Set, &DataValue::Int(1), &env.opts()).expect_err("refused");
    assert_eq!(fs::read(&path).unwrap(), before);
    // And a planned write leaves the file alone too.
    let path = env.write("ok.json", "{\"a\": 1}\n");
    let before = fs::read(&path).unwrap();
    let target = WriteTarget::new(&path, cell("root.a"));
    let _ = plan_write(&target, Op::Set, &DataValue::Int(2), &env.opts()).expect("plan");
    assert_eq!(fs::read(&path).unwrap(), before);
}
