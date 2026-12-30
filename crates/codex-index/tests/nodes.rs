//! T121 node-source tests: config files through codex-formats, fn.user registry, env/bin/fs
//! simple sources, secrets, diagnostics and caps.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_index::{
    BinSource, ConfigFileSource, EnvSource, FnSource, FsRootSource, IndexNode, NodeSource,
    SECRET_PREVIEW, VALUE_PREVIEW_MAX_CHARS, VALUE_TEXT_MAX_BYTES,
};

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "codex-index-nodes-{label}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/write")
        .join(name);
    fs::canonicalize(&path).expect("fixture exists")
}

fn prefix(path: &Path, segments: &str) -> String {
    format!("config.\"{}\".{segments}", path.display())
}

fn by_path<'a>(nodes: &'a [IndexNode], path: &str) -> &'a IndexNode {
    nodes
        .iter()
        .find(|node| node.cell_path == path)
        .unwrap_or_else(|| panic!("no node for {path}"))
}

fn paths(nodes: &[IndexNode]) -> BTreeSet<String> {
    nodes.iter().map(|node| node.cell_path.clone()).collect()
}

fn runtime_secret() -> String {
    // Assembled at runtime so no literal secret-shaped string appears in source.
    format!("sk-{}", "A1".repeat(12))
}

#[test]
fn fish_fixture_yields_expected_cells_sources_types_and_ops() {
    let file = fixture("config.fish");
    let source = ConfigFileSource::new(vec![file.clone()]);
    assert!(source.diagnostics().is_empty());
    let nodes = source.nodes();
    let expected: BTreeSet<String> = [
        "EDITOR",
        "LANG",
        "GREETING",
        "PATH",
        "LESS",
        "functions.codex-refresh",
        "abbreviations.g",
    ]
    .into_iter()
    .map(|segment| prefix(&file, segment))
    .collect();
    assert_eq!(paths(&nodes), expected);

    let path_node = by_path(&nodes, &prefix(&file, "PATH"));
    assert_eq!(
        path_node.tier, 1,
        "repo fixture is a project (git worktree)"
    );
    assert_eq!(path_node.kind, "block");
    assert_eq!(path_node.value_type, "List<Path>");
    assert_eq!(path_node.value_preview, "[/usr/local/bin, /usr/bin, /bin]");
    assert_eq!(path_node.value_text, path_node.value_preview);
    assert_eq!(
        path_node.ops,
        ["set", "append", "remove", "rollback"],
        "list cells have append/remove"
    );
    assert_eq!(path_node.desc, "PATH assignment; 3 entries");
    assert_eq!(path_node.desc_origin, "generated");
    assert!(
        path_node.source.ends_with("config.fish:11:1"),
        "{}",
        path_node.source
    );
    assert!(!path_node.secret);
    assert_eq!(path_node.hash.len(), 64);
    assert!(path_node.hash.chars().all(|c| c.is_ascii_hexdigit()));

    let editor = by_path(&nodes, &prefix(&file, "EDITOR"));
    assert_eq!(editor.value_type, "List<Str>");
    assert_eq!(editor.value_preview, "[vim]");
    assert!(
        editor.source.ends_with("config.fish:5:1"),
        "{}",
        editor.source
    );
    assert_eq!(editor.ops, ["set", "append", "remove", "rollback"]);

    let func = by_path(&nodes, &prefix(&file, "functions.codex-refresh"));
    assert_eq!(func.kind, "block");
    assert_eq!(func.value_type, "Str");
    assert_eq!(func.ops, ["set", "rollback"]);
    assert!(func.desc.contains("codex-refresh"));
    assert!(func.source.ends_with("config.fish:18:1"), "{}", func.source);
    assert!(func.value_text.contains("function codex-refresh"));

    let abbr = by_path(&nodes, &prefix(&file, "abbreviations.g"));
    assert_eq!(abbr.kind, "block");
    assert_eq!(abbr.ops, ["set", "rollback"]);
    assert!(abbr.source.ends_with("config.fish:15:5"), "{}", abbr.source);
    assert!(abbr.desc.contains("abbreviation g"));

    for node in &nodes {
        assert!(!node.desc.is_empty());
        assert_eq!(node.desc_origin, "generated");
        assert_eq!(node.hash.len(), 64);
        assert!(node.value_preview.chars().count() <= VALUE_PREVIEW_MAX_CHARS);
        assert!(node.value_text.len() <= VALUE_TEXT_MAX_BYTES);
    }
}

#[test]
fn toml_fixture_nested_keys_types_sources_and_stable_hashes() {
    let file = fixture("config.toml");
    let first = ConfigFileSource::new(vec![file.clone()]).nodes();
    let second = ConfigFileSource::new(vec![file.clone()]).nodes();
    assert_eq!(first, second, "hashes and node order must be stable");
    assert!(first.iter().all(|a| {
        second
            .iter()
            .any(|b| b.cell_path == a.cell_path && b.hash == a.hash)
    }));

    let expected: BTreeSet<String> = [
        "title",
        "daemon.port",
        "daemon.workers",
        "daemon.host",
        "daemon.enabled",
        "daemon.limits.max_open",
        "daemon.limits.tags",
        "daemon.limits.matrix",
        "ui.theme",
        "ui.window.width",
        "ui.window.height",
        "ui.greeting",
        "daemon.dotted.dotted.key",
        "servers.alpha",
        "servers.beta",
    ]
    .into_iter()
    .map(|segments| prefix(&file, segments))
    .collect();
    assert_eq!(paths(&first), expected);

    let title = by_path(&first, &prefix(&file, "title"));
    assert_eq!(title.kind, "key");
    assert_eq!(title.value_type, "Str");
    assert_eq!(title.value_preview, "Codex — café");
    assert_eq!(title.ops, ["set", "rollback"]);
    assert_eq!(title.source, format!("{}:2:1", file.display()));
    assert!(!title.secret);

    let port = by_path(&first, &prefix(&file, "daemon.port"));
    assert_eq!(port.value_type, "Int");
    assert_eq!(port.value_preview, "8080");
    assert_eq!(port.source, format!("{}:6:1", file.display()));

    let enabled = by_path(&first, &prefix(&file, "daemon.enabled"));
    assert_eq!(enabled.value_type, "Bool");
    assert_eq!(enabled.value_preview, "true");

    let tags = by_path(&first, &prefix(&file, "daemon.limits.tags"));
    assert_eq!(tags.value_type, "List<Str>");
    assert_eq!(tags.value_preview, "[a, b, c]");
    assert_eq!(tags.ops, ["set", "append", "remove", "rollback"]);
    assert!(tags.desc.contains("config key daemon.limits.tags"));

    let matrix = by_path(&first, &prefix(&file, "daemon.limits.matrix"));
    assert_eq!(matrix.value_type, "List<List<Int>>");
    assert_eq!(matrix.value_preview, "[[1, 2], [3, 4]]");

    let window_width = by_path(&first, &prefix(&file, "ui.window.width"));
    assert_eq!(window_width.value_type, "Int");
    assert_eq!(window_width.value_preview, "80");

    let dotted = by_path(&first, &prefix(&file, "daemon.dotted.dotted.key"));
    // T119's key rule treats the token `KEY` as a secret key name; T121 honours is_secret_key.
    assert!(dotted.secret);
    assert_eq!(dotted.value_preview, SECRET_PREVIEW);
    assert!(dotted.value_text.is_empty());

    let mut hashes: BTreeSet<String> = BTreeSet::new();
    for node in [title, port, enabled, tags, matrix, dotted] {
        assert!(hashes.insert(node.hash.clone()), "hashes must be distinct");
        assert_eq!(node.hash.len(), 64);
        assert_eq!(node.desc_origin, "generated");
        assert!(!node.desc.is_empty());
    }
}

#[test]
fn json_fixture_hashes_canonically_match_toml_values() {
    let toml_file = fixture("config.toml");
    let json_file = fixture("pretty.json");
    let toml_nodes = ConfigFileSource::new(vec![toml_file.clone()]).nodes();
    let json_nodes = ConfigFileSource::new(vec![json_file.clone()]).nodes();
    let expected: BTreeSet<String> = [
        "name",
        "unicode",
        "log.level",
        "log.retain",
        "log.paths",
        "daemon.port",
        "daemon.enabled",
        "daemon.ratio",
        "daemon.flags.verbose",
        "daemon.flags.color",
    ]
    .into_iter()
    .map(|segments| prefix(&json_file, segments))
    .collect();
    assert_eq!(paths(&json_nodes), expected);

    let name = by_path(&json_nodes, &prefix(&json_file, "name"));
    assert_eq!(name.kind, "key");
    assert_eq!(name.value_preview, "codex-fixture");
    assert_eq!(name.source, format!("{}:2:3", json_file.display()));

    let paths_node = by_path(&json_nodes, &prefix(&json_file, "log.paths"));
    assert_eq!(paths_node.value_type, "List<Path>");
    assert_eq!(paths_node.value_preview, "[/var/log, /tmp]");
    assert_eq!(paths_node.ops, ["set", "append", "remove", "rollback"]);

    let ratio = by_path(&json_nodes, &prefix(&json_file, "daemon.ratio"));
    assert_eq!(ratio.value_type, "Float");
    assert_eq!(ratio.value_preview, "0.75");

    let verbose = by_path(&json_nodes, &prefix(&json_file, "daemon.flags.verbose"));
    assert_eq!(verbose.value_type, "Bool");
    assert_eq!(verbose.value_preview, "false");
    assert_eq!(verbose.source, format!("{}:14:7", json_file.display()));

    // The same canonical value has the same hash across formats: TOML port 8080 and JSON port 8080.
    let toml_port = by_path(&toml_nodes, &prefix(&toml_file, "daemon.port"));
    let json_port = by_path(&json_nodes, &prefix(&json_file, "daemon.port"));
    assert_eq!(toml_port.hash, json_port.hash);
    assert_ne!(toml_port.hash, name.hash);
}

#[test]
fn secret_key_whole_secret_and_embedded_secret_are_handled() {
    let dir = temp_dir("secrets");
    let file = dir.join("app.json");
    let secret = runtime_secret();
    let body = format!(
        "{{\n  \"OPENAI_API_KEY\": \"{secret}\",\n  \"some\": \"{secret}\",\n  \"note\": \"prefix {secret} suffix\",\n  \"plain\": \"hello\"\n}}\n"
    );
    fs::write(&file, body).expect("write secret fixture");
    let source = ConfigFileSource::new(vec![file.clone()]);
    assert!(source.diagnostics().is_empty());
    let nodes = source.nodes();

    let keyed = by_path(&nodes, &prefix(&file, "OPENAI_API_KEY"));
    assert!(keyed.secret, "secret key name makes the node secret");
    assert_eq!(keyed.value_preview, SECRET_PREVIEW);
    assert!(keyed.value_text.is_empty());
    assert!(!keyed.value_preview.contains(&secret));

    let whole = by_path(&nodes, &prefix(&file, "some"));
    assert!(
        whole.secret,
        "whole-value secret shape makes the node secret"
    );
    assert_eq!(whole.value_preview, SECRET_PREVIEW);
    assert!(whole.value_text.is_empty());

    let embedded = by_path(&nodes, &prefix(&file, "note"));
    assert!(!embedded.secret, "embedded secret keeps the node indexable");
    assert_eq!(embedded.value_preview, "prefix <REDACTED:secret> suffix");
    assert_eq!(embedded.value_text, "prefix <REDACTED:secret> suffix");
    assert!(!embedded.value_text.contains(&secret));

    let plain = by_path(&nodes, &prefix(&file, "plain"));
    assert!(!plain.secret);
    assert_eq!(plain.value_text, "hello");

    // No planted secret survives anywhere in the node records (preview/text/desc/path/hash).
    let dump = serde_json::to_string(&nodes).expect("serialise nodes");
    assert!(
        !dump.contains(&secret),
        "planted secret survived in node dump"
    );
    fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn denylisted_config_path_marks_all_nodes_secret() {
    let dir = temp_dir("denylist");
    let docker = dir.join(".docker");
    fs::create_dir_all(&docker).expect("mkdir .docker");
    let file = docker.join("config.json");
    fs::write(&file, "{\"auth\": \"ordinary-looking-value\"}\n").expect("write denylist file");
    let source = ConfigFileSource::new(vec![file.clone()]);
    let nodes = source.nodes();
    assert_eq!(nodes.len(), 1);
    let node = by_path(&nodes, &prefix(&file, "auth"));
    assert!(node.secret, "denylisted path forces secret nodes");
    assert_eq!(node.value_preview, SECRET_PREVIEW);
    assert!(node.value_text.is_empty());
    fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn corrupt_files_are_skipped_with_diagnostics_and_unknown_extensions_silently() {
    let dir = temp_dir("diagnostics");
    let good = dir.join("good.toml");
    let bad = dir.join("bad.json");
    let unknown = dir.join("notes.txt");
    fs::write(&good, "alpha = 1\n").expect("write good");
    fs::write(&bad, "{\"broken\": ").expect("write bad");
    fs::write(&unknown, "alpha = 1\n").expect("write unknown");

    let source = ConfigFileSource::new(vec![bad.clone(), unknown.clone(), good.clone()]);
    assert_eq!(source.diagnostics().len(), 1);
    assert_eq!(source.diagnostics()[0].file, bad);
    assert!(!source.diagnostics()[0].message.is_empty());
    let nodes = source.nodes();
    assert_eq!(paths(&nodes), BTreeSet::from([prefix(&good, "alpha")]));
    fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn caps_preview_and_text_and_big_values_are_empty_text() {
    let dir = temp_dir("caps");
    let file = dir.join("caps.toml");
    let long_text = "x".repeat(5000);
    let big_text = "y".repeat(65_536 + 10);
    let content = format!("long = \"{long_text}\"\nbig = \"{big_text}\"\n",);
    fs::write(&file, content).expect("write caps fixture");
    let source = ConfigFileSource::new(vec![file.clone()]);
    assert!(source.diagnostics().is_empty());
    let nodes = source.nodes();

    let long = by_path(&nodes, &prefix(&file, "long"));
    assert_eq!(long.value_preview.chars().count(), VALUE_PREVIEW_MAX_CHARS);
    assert!(long.value_preview.ends_with('…'));
    assert_eq!(long.value_text.len(), VALUE_TEXT_MAX_BYTES);
    assert!(long.value_text.chars().all(|c| c == 'x'));

    let big = by_path(&nodes, &prefix(&file, "big"));
    assert!(!big.secret);
    assert!(big.value_preview.chars().count() <= VALUE_PREVIEW_MAX_CHARS);
    assert!(
        big.value_text.is_empty(),
        "values above 64 KiB are not indexed as text"
    );
    fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn tier_mapping_system_project_user() {
    let dir = temp_dir("tiers");
    let project = dir.join("project");
    fs::create_dir_all(project.join(".git")).expect("mkdir project/.git");
    let project_file = project.join("config.toml");
    fs::write(&project_file, "x = 1\n").expect("write project config");
    let project_nodes = ConfigFileSource::new(vec![project_file]).nodes();
    assert_eq!(
        project_nodes[0].tier, 1,
        "inside a git worktree is project tier"
    );

    let plain = dir.join("plain.toml");
    fs::write(&plain, "x = 1\n").expect("write plain config");
    let plain_nodes = ConfigFileSource::new(vec![plain]).nodes();
    assert_eq!(
        plain_nodes[0].tier, 2,
        "temporary/other paths are user tier"
    );
    fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn from_roots_walks_bounded_and_skips_unknown_extensions() {
    let dir = temp_dir("roots");
    let nested = dir.join("nested");
    fs::create_dir_all(&nested).expect("mkdir nested");
    fs::write(dir.join("a.toml"), "a = 1\n").expect("write a");
    fs::write(nested.join("b.json"), "{\"b\": 2}\n").expect("write b");
    fs::write(nested.join("c.txt"), "ignored\n").expect("write c");
    let source = ConfigFileSource::from_roots(std::slice::from_ref(&dir));
    let nodes = source.nodes();
    let found = paths(&nodes);
    assert!(found.contains(&prefix(&dir.join("a.toml"), "a")));
    assert!(found.contains(&prefix(&nested.join("b.json"), "b")));
    assert_eq!(found.len(), 2);
    fs::remove_dir_all(&dir).expect("cleanup");
}

fn write_fn_registry(home: &Path) {
    let dir = home.join("fn").join("files");
    fs::create_dir_all(&dir).expect("mkdir fn/files");
    let source = "#: List markdown files\n#: in a directory\nexport fn files.markdowns(dir: ExistingPath{dir} = \".\", limit: Int = 10) {\n  dir\n}\n";
    fs::write(dir.join("markdowns.codex"), source).expect("write routine");
}

#[test]
fn fn_source_exposes_routines_with_signature_desc_source_and_call_op() {
    let dir = temp_dir("fn");
    write_fn_registry(&dir);
    let source = FnSource::new(&dir);
    assert!(source.diagnostics().is_empty());
    let nodes = source.nodes();
    assert_eq!(nodes.len(), 1);
    let node = &nodes[0];
    assert_eq!(node.cell_path, "fn.user.files.markdowns");
    assert_eq!(node.tier, 2);
    assert_eq!(node.kind, "routine");
    assert_eq!(node.value_type, "Fn");
    assert_eq!(
        node.value_preview,
        "fn files.markdowns(dir: ExistingPath{dir} = ..., limit: Int = ...)"
    );
    assert_eq!(node.desc, "List markdown files in a directory");
    assert_eq!(node.desc_origin, "authored");
    assert_eq!(node.ops, ["call"]);
    assert!(!node.secret);
    assert!(
        node.source.contains("markdowns.codex:3:1"),
        "{}",
        node.source
    );
    assert_eq!(node.hash.len(), 64);
    assert!(node.value_text.contains("files.markdowns"));
    fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn env_source_types_secret_masking_and_embedded_scrubbing() {
    let secret = runtime_secret();
    let pairs = vec![
        ("PATH".to_string(), "/usr/bin:/bin".to_string()),
        ("HOME".to_string(), "/home/tester".to_string()),
        ("OPENAI_API_KEY".to_string(), secret.clone()),
        ("NOTE".to_string(), format!("before {secret} after")),
    ];
    let nodes = EnvSource::from_map(&pairs).nodes();
    let path = by_path(&nodes, "env.PATH");
    assert_eq!(path.tier, 2);
    assert_eq!(path.kind, "env");
    assert_eq!(path.value_type, "List<Path>");
    assert_eq!(path.value_preview, "[/usr/bin, /bin]");
    assert_eq!(path.ops, ["set"]);
    assert_eq!(path.source, "env");
    assert!(!path.secret);

    let home = by_path(&nodes, "env.HOME");
    assert_eq!(home.value_type, "Str");
    assert_eq!(home.value_text, "/home/tester");

    let key_node = by_path(&nodes, "env.OPENAI_API_KEY");
    assert!(key_node.secret);
    assert_eq!(key_node.value_preview, SECRET_PREVIEW);
    assert!(key_node.value_text.is_empty());

    let note = by_path(&nodes, "env.NOTE");
    assert!(!note.secret);
    assert_eq!(note.value_text, "before <REDACTED:secret> after");
    assert!(!note.value_text.contains(&secret));
}

#[test]
fn bin_source_tiers_preview_and_empty_ops() {
    let nodes = BinSource::from_names(["git", "ls"]).nodes();
    let git = by_path(&nodes, "bin.git");
    assert_eq!(git.tier, 0);
    assert_eq!(git.kind, "binary");
    assert_eq!(git.value_type, "Path");
    assert_eq!(git.value_preview, "");
    assert!(git.ops.is_empty());
    assert_eq!(git.source, "bin");
    assert_eq!(by_path(&nodes, "bin.ls").kind, "binary");

    let versioned = BinSource::with_versions([("git", Some("2.51.0".to_string()))]).nodes();
    let git = by_path(&versioned, "bin.git");
    assert_eq!(git.value_preview, "2.51.0");
    assert!(git.desc.contains("2.51.0"));
}

#[test]
fn fs_root_source_is_shallow_and_reports_children() {
    let dir = temp_dir("fs");
    let sub = dir.join("sub");
    fs::create_dir_all(&sub).expect("mkdir sub");
    fs::write(dir.join("a.txt"), b"12345").expect("write a");
    fs::write(sub.join("nested.txt"), b"hidden").expect("write nested");
    fs::write(dir.join(".netrc"), b"machine x").expect("write netrc");

    let nodes = FsRootSource::new(&dir).nodes();
    let file_path = format!("fs.\"{}\"", dir.join("a.txt").display());
    let sub_path = format!("fs.\"{}\"", sub.display());
    let netrc_path = format!("fs.\"{}\"", dir.join(".netrc").display());
    let found = paths(&nodes);
    assert!(found.contains(&file_path), "missing file node: {found:?}");
    assert!(found.contains(&sub_path), "missing dir node: {found:?}");
    assert!(found.contains(&netrc_path));
    assert!(
        !found.iter().any(|path| path.contains("nested.txt")),
        "FsRootSource must stay depth 1"
    );

    let a = by_path(&nodes, &file_path);
    assert_eq!(a.kind, "file");
    assert_eq!(a.value_type, "File");
    assert!(a.value_preview.contains("a.txt"));
    assert!(a.value_preview.contains("5 B"));
    assert_eq!(a.tier, 2);
    assert!(a.ops.is_empty());

    let sub_node = by_path(&nodes, &sub_path);
    assert_eq!(sub_node.kind, "directory");
    assert_eq!(sub_node.value_type, "Directory");
    assert!(sub_node.value_preview.contains("directory"));

    let netrc = by_path(&nodes, &netrc_path);
    assert!(netrc.secret, "denylisted fs child is masked");
    assert_eq!(netrc.value_preview, SECRET_PREVIEW);
    assert!(netrc.value_text.is_empty());
    fs::remove_dir_all(&dir).expect("cleanup");
}
