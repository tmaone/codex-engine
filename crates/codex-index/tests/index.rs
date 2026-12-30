//! T122 index tests: schema/build/meta/dict/blue-green swap, attempted secret search and stored
//! field inspection, schema mismatch, absent index, failed build preserving the old index.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_index::{
    BinSource, ConfigFileSource, EnvSource, IndexLayout, IndexNode, MatchKind, NodeSource,
    PathDictionary, SCHEMA_VERSION, build_index, lexical_search,
};
use codex_proto::ErrorCode;
use tantivy::collector::TopDocs;
use tantivy::query::AllQuery;
use tantivy::{Document, Index, TantivyDocument};

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "codex-index-t122-{label}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    dir
}

/// Remove a temp dir tolerating tantivy's background threads (the reader's reload thread and
/// writer flush threads) that can still touch the directory for a moment after the test body
/// ends — the teardown race that showed up as `DirectoryNotEmpty` (kind 66) three times.
fn cleanup(dir: &Path) {
    for _ in 0..40 {
        match fs::remove_dir_all(dir) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(25)),
        }
    }
    // Last attempt: leave the directory in place rather than fail a passing test on teardown.
    let _ = fs::remove_dir_all(dir);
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

fn fixture_nodes() -> Vec<IndexNode> {
    let mut nodes = ConfigFileSource::new(vec![
        fixture("config.fish"),
        fixture("config.toml"),
        fixture("pretty.json"),
    ])
    .nodes();
    nodes.extend(
        EnvSource::from_map(&[
            ("PATH".to_string(), "/usr/bin:/bin".to_string()),
            ("CODEX_TEST".to_string(), "cobalt-heron".to_string()),
        ])
        .nodes(),
    );
    nodes.extend(BinSource::from_names(["git", "ls"]).nodes());
    nodes
}

fn runtime_secret() -> String {
    format!("sk-{}", "A1".repeat(12))
}

#[test]
fn build_writes_meta_dict_and_index_with_exact_counts() {
    let dir = temp_dir("build");
    let layout = IndexLayout::at_cache_root(&dir);
    let nodes = fixture_nodes();
    let stats = build_index(&layout, &nodes).expect("build");
    assert_eq!(stats.nodes, nodes.len());
    assert_eq!(
        stats.secret_nodes, 1,
        "TOML dotted.key is a secret node (KEY token)"
    );
    let expected_domains: BTreeSet<String> = nodes
        .iter()
        .map(|node| codex_index::schema::domain_of(&node.cell_path))
        .collect();
    assert_eq!(stats.domains, expected_domains.len());
    let expected_paths: Vec<String> = {
        let mut paths: Vec<String> = nodes.iter().map(|node| node.cell_path.clone()).collect();
        paths.sort();
        paths.dedup();
        paths
    };
    assert_eq!(stats.dict_len, expected_paths.len());
    assert!(layout.index_root().is_dir());
    assert!(layout.tantivy_dir().is_dir());
    assert!(layout.meta_path().is_file());
    assert!(layout.dict_path().is_file());
    assert!(!layout.build_dir(std::process::id()).exists());
    assert!(!layout.old_dir(std::process::id()).exists());

    let meta = layout.read_meta().expect("meta");
    assert_eq!(meta.schema_version, SCHEMA_VERSION);
    assert_eq!(meta.chunker_version, 1);
    assert_eq!(meta.embed_model, None);
    assert_eq!(meta.tantivy_version, "0.27.0");
    assert_eq!(meta.built_at.len(), 20);
    assert!(meta.built_at.ends_with('Z'));
    assert_eq!(meta.counts, stats);

    let raw_meta: serde_json::Value =
        serde_json::from_slice(&fs::read(layout.meta_path()).expect("read meta")).expect("json");
    let keys: BTreeSet<&str> = raw_meta
        .as_object()
        .expect("meta object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        BTreeSet::from([
            "schema_version",
            "chunker_version",
            "embed_model",
            "built_at",
            "counts",
            "tantivy_version"
        ])
    );
    assert!(raw_meta["embed_model"].is_null());
    let count_keys: BTreeSet<&str> = raw_meta["counts"]
        .as_object()
        .expect("counts object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        count_keys,
        BTreeSet::from(["nodes", "secret_nodes", "domains", "dict_len"])
    );

    let dict = PathDictionary::read(&layout.dict_path()).expect("dict read");
    let dict_paths: Vec<String> = dict.as_slice().to_vec();
    assert_eq!(dict_paths, expected_paths);
    let dict_text = fs::read_to_string(layout.dict_path()).expect("dict text");
    assert!(dict_text.ends_with('\n'));
    assert_eq!(
        dict_text.lines().collect::<Vec<_>>(),
        expected_paths
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
    );
    cleanup(&dir);
}

#[test]
fn lexical_search_answers_value_and_key_words_with_card_fields() {
    let dir = temp_dir("search");
    let layout = IndexLayout::at_cache_root(&dir);
    let nodes = fixture_nodes();
    build_index(&layout, &nodes).expect("build");

    let toml_file = fixture("config.toml");
    let host_path = prefix(&toml_file, "daemon.host");
    let hits = lexical_search(&layout, "localhost", 10).expect("search");
    assert!(!hits.is_empty(), "localhost must match daemon.host");
    let host = hits
        .iter()
        .find(|card| card.cell_path == host_path)
        .unwrap_or_else(|| panic!("missing host hit in {hits:?}"));
    assert_eq!(host.match_kind, MatchKind::Lexical);
    assert!(host.rank >= 1);
    assert_eq!(host.kind, "key");
    assert_eq!(host.value_preview, "localhost");
    assert_eq!(host.value_type, "Str");
    assert_eq!(host.desc_origin, "generated");
    assert_eq!(host.ops, ["set", "rollback"]);
    assert_eq!(host.hash.len(), 16);
    assert_eq!(host.tier, 1, "repo fixture project tier");
    assert_eq!(host.epoch, 0);
    assert!(host.source.ends_with("config.toml:8:1"), "{}", host.source);
    assert!(host.hint.is_empty());
    assert!(!host.stale);
    assert_eq!(host.more, None);

    let port_hits = lexical_search(&layout, "8080", 10).expect("port search");
    let port_paths: BTreeSet<String> = port_hits
        .iter()
        .map(|card| card.cell_path.clone())
        .collect();
    assert!(port_paths.contains(&prefix(&toml_file, "daemon.port")));
    assert!(port_paths.contains(&prefix(&fixture("pretty.json"), "daemon.port")));

    let limited = lexical_search(&layout, "8080", 1).expect("limited search");
    assert_eq!(limited.len(), 1);
    assert_eq!(limited[0].rank, 1);

    // Key-name and path tokens also resolve through the weighted parser.
    let port_key = lexical_search(&layout, "port", 10).expect("key search");
    assert!(
        port_key
            .iter()
            .any(|card| card.cell_path == prefix(&toml_file, "daemon.port"))
    );
    let fish_file = fixture("config.fish");
    let vim_hits = lexical_search(&layout, "vim", 10).expect("fish value search");
    assert!(
        vim_hits
            .iter()
            .any(|card| card.cell_path == prefix(&fish_file, "EDITOR"))
    );
    assert!(
        lexical_search(&layout, "   ", 10)
            .expect("empty")
            .is_empty()
    );
    assert!(
        lexical_search(&layout, "localhost", 0)
            .expect("zero limit")
            .is_empty()
    );
    cleanup(&dir);
}

#[test]
fn planted_secret_is_not_searchable_or_stored() {
    let dir = temp_dir("secret");
    let layout = IndexLayout::at_cache_root(&dir);
    let app = dir.join("app.json");
    let secret = runtime_secret();
    let body = format!(
        "{{\n  \"OPENAI_API_KEY\": \"{secret}\",\n  \"some\": \"{secret}\",\n  \"note\": \"prefix {secret} suffix\",\n  \"plain\": \"hello\"\n}}\n"
    );
    fs::write(&app, body).expect("write secret fixture");
    let nodes = ConfigFileSource::new(vec![app.clone()]).nodes();
    let stats = build_index(&layout, &nodes).expect("build");
    assert_eq!(
        stats.secret_nodes, 2,
        "OPENAI_API_KEY and some are secret nodes"
    );

    let hits = lexical_search(&layout, &secret, 10).expect("secret search");
    assert!(
        hits.is_empty(),
        "planted secret must not be searchable: {hits:?}"
    );
    // The non-secret embedded-secret note is still indexable, with the secret replaced.
    let note_hits = lexical_search(&layout, "prefix", 10).expect("note search");
    let note = note_hits
        .iter()
        .find(|card| card.cell_path == prefix(&app, "note"))
        .unwrap_or_else(|| panic!("missing note hit: {note_hits:?}"));
    assert_eq!(note.value_preview, "prefix <REDACTED:secret> suffix");
    assert!(!note.value_preview.contains(&secret));

    // Inspect every stored field through tantivy: the secret is absent and value_text is not
    // stored at all.
    let index = Index::open_in_dir(layout.tantivy_dir()).expect("open index");
    let schema = index.schema();
    assert!(schema.get_field("value_text").is_ok());
    let fields = codex_index::fields_of(&schema).expect("fields");
    let value_entry = schema.get_field_entry(fields.value_text);
    assert!(!value_entry.is_stored());
    let reader = index.reader().expect("reader");
    let searcher = reader.searcher();
    let top = searcher
        .search(&AllQuery, &TopDocs::with_limit(100).order_by_score())
        .expect("all docs");
    assert_eq!(top.len(), nodes.len());
    let mut found_secret_doc = false;
    for (_score, address) in top {
        let document: TantivyDocument = searcher.doc(address).expect("doc");
        let json = document.to_json(&schema);
        assert!(
            !json.contains(&secret),
            "secret survived in a stored field: {json}"
        );
        assert!(
            !json.contains("\"value_text\""),
            "value_text must not be stored: {json}"
        );
        if json.contains("OPENAI_API_KEY") {
            found_secret_doc = true;
        }
    }
    assert!(found_secret_doc);
    drop(searcher);
    drop(reader);
    drop(index);
    cleanup(&dir);
}

#[test]
fn absent_index_and_schema_mismatch_have_the_required_codes() {
    let dir = temp_dir("errors");
    let layout = IndexLayout::at_cache_root(&dir);

    let absent = layout.read_meta().expect_err("absent meta");
    assert_eq!(absent.code(), ErrorCode::NotFound);
    assert!(absent.to_payload().message.contains("codex index rebuild"));
    assert!(
        absent
            .to_payload()
            .hint
            .as_deref()
            .is_some_and(|hint| hint.contains("codex index rebuild"))
    );
    let absent_search = lexical_search(&layout, "anything", 5).expect_err("absent search");
    assert_eq!(absent_search.code(), ErrorCode::NotFound);

    let nodes = fixture_nodes();
    build_index(&layout, &nodes).expect("build");
    let meta = layout.read_meta().expect("meta");
    assert!(layout.check_schema(&meta).is_ok());

    let mut bad = meta.clone();
    bad.schema_version = 999;
    let error = layout.check_schema(&bad).expect_err("schema mismatch");
    assert_eq!(error.code(), ErrorCode::IndexVersion);
    let message = error.to_payload().message;
    assert!(message.contains("999"), "{message}");
    assert!(
        message.contains(&SCHEMA_VERSION.to_string()),
        "message must contain both versions: {message}"
    );

    // Persist the mismatched meta and prove the search seam refuses it too.
    let mut raw = serde_json::to_value(&meta).expect("meta json");
    raw["schema_version"] = serde_json::json!(999);
    fs::write(
        layout.meta_path(),
        serde_json::to_vec(&raw).expect("meta bytes"),
    )
    .expect("write bad meta");
    let bad_meta = layout.read_meta().expect("read bad meta");
    assert_eq!(bad_meta.schema_version, 999);
    let search_error = lexical_search(&layout, "localhost", 5).expect_err("schema mismatch search");
    assert_eq!(search_error.code(), ErrorCode::IndexVersion);
    cleanup(&dir);
}

#[test]
fn failed_build_leaves_the_previous_index_intact_and_swap_replaces_old() {
    let dir = temp_dir("bluegreen");
    let layout = IndexLayout::at_cache_root(&dir);
    let nodes = fixture_nodes();
    let first = build_index(&layout, &nodes).expect("first build");
    let first_meta = fs::read(layout.meta_path()).expect("first meta bytes");
    let first_dict = fs::read(layout.dict_path()).expect("first dict bytes");
    assert!(lexical_search(&layout, "localhost", 5).is_ok());

    // A read-only cache root makes the next build fail before the swap.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).expect("chmod ro");
        let failed = build_index(&layout, &nodes);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).expect("chmod rw");
        assert!(failed.is_err(), "read-only cache root must fail the build");
        assert_eq!(
            fs::read(layout.meta_path()).expect("meta intact"),
            first_meta
        );
        assert_eq!(
            fs::read(layout.dict_path()).expect("dict intact"),
            first_dict
        );
        let hits = lexical_search(&layout, "localhost", 5).expect("old index still searches");
        assert!(
            hits.iter()
                .any(|card| card.cell_path == prefix(&fixture("config.toml"), "daemon.host"))
        );
        assert!(!layout.build_dir(std::process::id()).exists());
        assert!(!layout.old_dir(std::process::id()).exists());
    }

    // A second successful build swaps the old tree out and replaces it.
    let mut updated = nodes.clone();
    updated.extend(
        EnvSource::from_map(&[("CODEX_FRESH".to_string(), "new-value".to_string())]).nodes(),
    );
    let second = build_index(&layout, &updated).expect("second build");
    assert_eq!(second.nodes, first.nodes + 1);
    assert_ne!(
        fs::read(layout.meta_path()).expect("second meta"),
        first_meta
    );
    assert!(!layout.old_dir(std::process::id()).exists());
    let fresh = lexical_search(&layout, "CODEX_FRESH", 5).expect("fresh search");
    assert!(fresh.iter().any(|card| card.cell_path == "env.CODEX_FRESH"));
    let fresh_value = lexical_search(&layout, "new-value", 5).expect("fresh value search");
    assert!(
        fresh_value
            .iter()
            .any(|card| card.cell_path == "env.CODEX_FRESH")
    );
    cleanup(&dir);
}
