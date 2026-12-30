//! In-process T126 tests over the `Server::call` seam.

use std::fs;
use std::path::{Path, PathBuf};

use codex_index::{ConfigFileSource, IndexLayout, NodeSource, build_index};
use codex_mcp::{RECALL_LIMIT_MAX, Server, ServerOptions, Session};
use serde_json::{Value, json};

fn fish_fixture() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("home");
    let fish = home.join(".config").join("fish");
    fs::create_dir_all(&fish).expect("mkdir fish");
    fs::write(
        fish.join("config.fish"),
        "set -gx EDITOR vim\nset -gx WORKER_PROCESSES 4\nset -gx ALPHA one two\n",
    )
    .expect("write config.fish");
    (dir, home)
}

fn server_for(home: &Path) -> Server {
    Server::new(
        Session::for_home(home, None),
        ServerOptions {
            read_only: false,
            agent: None,
        },
    )
}

struct RecallFixture {
    _dir: tempfile::TempDir,
    server: Server,
    file_ab: PathBuf,
    toml_file: PathBuf,
}

fn recall_fixture() -> RecallFixture {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("home");
    let fish_ab = home.join("ab");
    let fish_abc = home.join("abc");
    fs::create_dir_all(&fish_ab).expect("mkdir ab");
    fs::create_dir_all(&fish_abc).expect("mkdir abc");
    let file_ab = fish_ab.join("config.fish");
    let file_abc = fish_abc.join("config.fish");
    fs::write(
        &file_ab,
        "set -gx WORKER_PROCESSES 4\nset -gx BACKUP_DIR /backup\n",
    )
    .expect("write file_ab");
    fs::write(&file_abc, "set -gx WORKER_PROCESSES 8\n").expect("write file_abc");
    let src = home.join("src");
    fs::create_dir_all(&src).expect("mkdir src");
    let toml_file = src.join("config.toml");
    fs::write(
        &toml_file,
        "worker_processes = 4\nworker_processes_extra = 5\n",
    )
    .expect("write toml");
    let mut files = vec![file_ab.clone(), file_abc.clone(), toml_file.clone()];
    for file_index in 0..20 {
        let path = src.join(format!("probe_{file_index:02}.json"));
        fs::write(
            &path,
            format!(
                "{{\"probe_a_{file_index:02}\": 1, \"probe_b_{file_index:02}\": 2, \"probe_c_{file_index:02}\": 3}}\n"
            ),
        )
        .expect("write probe json");
        files.push(path);
    }
    let nodes = ConfigFileSource::new(files).nodes();
    let cache = home.join("cache");
    let layout = IndexLayout::at_cache_root(&cache);
    build_index(&layout, &nodes).expect("build index");
    let server = Server::new(
        Session::for_home(&home, Some(cache)),
        ServerOptions {
            read_only: false,
            agent: None,
        },
    );
    RecallFixture {
        _dir: dir,
        server,
        file_ab,
        toml_file,
    }
}

fn config_cell(config_file: &Path, key: &str) -> String {
    format!("config.\"{}\".{key}", config_file.display())
}

fn data_dir_fixture(home: &Path) -> PathBuf {
    let fixture = home.join("fixture");
    fs::create_dir_all(fixture.join("a_dir")).expect("mkdir a_dir");
    fs::create_dir_all(fixture.join("b_dir")).expect("mkdir b_dir");
    fs::write(fixture.join("a_file.txt"), "a").expect("write a");
    fs::write(fixture.join("b_file.txt"), "bb").expect("write b");
    fs::write(fixture.join("c_file.txt"), "ccc").expect("write c");
    fixture
}

#[test]
fn tools_list_has_eleven_tools_with_annotations_and_schemas() {
    let (_dir, home) = fish_fixture();
    let server = server_for(&home);
    let tools = server.tools();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        vec![
            "resolve",
            "children",
            "recall",
            "mutate",
            "exec",
            "status",
            "jobs",
            "intent.plan",
            "intent.run",
            "intent.verify",
            "intent.report"
        ]
    );
    for tool in &tools {
        assert!(tool.description.is_some(), "{} description", tool.name);
        assert!(tool.output_schema.is_some(), "{} output schema", tool.name);
        assert!(tool.annotations.is_some(), "{} annotations", tool.name);
    }
    let resolve = tools
        .iter()
        .find(|tool| tool.name == "resolve")
        .expect("resolve");
    let annotations = resolve.annotations.as_ref().expect("annotations");
    assert_eq!(annotations.read_only_hint, Some(true));
    assert_eq!(annotations.idempotent_hint, Some(true));
    assert_eq!(annotations.destructive_hint, Some(false));
    let mutate = tools
        .iter()
        .find(|tool| tool.name == "mutate")
        .expect("mutate");
    let annotations = mutate.annotations.as_ref().expect("annotations");
    assert_eq!(annotations.read_only_hint, Some(false));
    assert_eq!(annotations.destructive_hint, Some(true));
    let exec = tools.iter().find(|tool| tool.name == "exec").expect("exec");
    let annotations = exec.annotations.as_ref().expect("annotations");
    assert_eq!(annotations.open_world_hint, Some(true));
}

#[test]
fn resolve_known_fish_cell_returns_value_facets_and_mirror() {
    let (_dir, home) = fish_fixture();
    let config_file = home.join(".config").join("fish").join("config.fish");
    let path = config_cell(&config_file, "EDITOR");
    let server = server_for(&home);
    let result = server.call(
        "resolve",
        &json!({
            "path": path,
            "facets": ["@value", "@type", "@value_type", "@meta", "@origin", "@prev", "@history"]
        }),
    );
    assert!(!result.is_error, "error: {}", result.text);
    let structured = result.structured.as_object().expect("object");
    assert_eq!(structured["cell"], json!(path));
    assert_eq!(structured["kind"], json!("block"));
    assert_eq!(structured["epoch"], json!(0));
    assert_eq!(structured["value"], json!(["vim"]));
    assert_eq!(structured["type"], json!("List<Str>"));
    assert_eq!(structured["facets"]["value"], json!(["vim"]));
    assert_eq!(structured["facets"]["value_type"], json!("List<Str>"));
    assert_eq!(
        structured["facets"]["meta"]["source"],
        json!(format!("{}:1:1", config_file.display()))
    );
    assert_eq!(structured["facets"]["meta"]["secret"], json!(false));
    assert_eq!(structured["facets"]["origin"], json!("generated"));
    assert_eq!(structured["facets"]["prev"], Value::Null);
    assert_eq!(structured["facets"]["history"], json!([]));
    assert_eq!(structured["ttlMs"], json!(1000));
    assert_eq!(structured["cacheScope"], json!("private"));
    assert!(result.text.contains(&path));
    assert!(result.text.contains("vim"));
    assert!(result.text.contains("ttlMs=1000"));
}

#[test]
fn resolve_depth_one_expands_fish_file_children() {
    let (_dir, home) = fish_fixture();
    let config_file = home.join(".config").join("fish").join("config.fish");
    let path = format!("config.\"{}\"", config_file.display());
    let server = server_for(&home);
    let result = server.call("resolve", &json!({"path": path, "depth": 1}));
    assert!(!result.is_error, "error: {}", result.text);
    let children = result.structured["children"].as_array().expect("children");
    assert!(children.len() >= 3);
    assert!(children.iter().any(|child| {
        child["cell"]
            .as_str()
            .is_some_and(|cell| cell.ends_with(".EDITOR"))
    }));
    assert!(children.iter().all(|child| child.get("facets").is_some()));
    assert!(result.text.contains("children: "));
}

#[test]
fn resolve_shell_alias_maps_to_fish_config() {
    let (_dir, home) = fish_fixture();
    let server = server_for(&home);
    let result = server.call("resolve", &json!({"path": "shell.fish.config.EDITOR"}));
    assert!(!result.is_error, "error: {}", result.text);
    assert_eq!(result.structured["value"], json!(["vim"]));
}

#[test]
fn resolve_unknown_path_is_not_found_and_unknown_facet_is_validation() {
    let (_dir, home) = fish_fixture();
    let config_file = home.join(".config").join("fish").join("config.fish");
    let server = server_for(&home);
    let missing = server.call(
        "resolve",
        &json!({"path": config_cell(&config_file, "DOES_NOT_EXIST")}),
    );
    assert!(missing.is_error);
    assert_eq!(missing.structured["code"], json!("E_NOT_FOUND"));
    let bad_facet = server.call(
        "resolve",
        &json!({"path": config_cell(&config_file, "EDITOR"), "facets": ["@colour"]}),
    );
    assert!(bad_facet.is_error);
    assert_eq!(bad_facet.structured["code"], json!("E_VALIDATION"));
    assert!(
        bad_facet.structured["message"]
            .as_str()
            .is_some_and(|message| message.contains("@colour"))
    );
    assert!(bad_facet.text.contains("E_VALIDATION"));
}

#[test]
fn children_paginate_over_a_fixture_dir_and_filter_kinds() {
    let (_dir, home) = fish_fixture();
    let fixture = data_dir_fixture(&home);
    let path = format!("fs.\"{}\"", fixture.display());
    let server = server_for(&home);
    let first = server.call("children", &json!({"path": path, "limit": 2}));
    assert!(!first.is_error, "error: {}", first.text);
    assert_eq!(first.structured["items"].as_array().map(Vec::len), Some(2));
    assert_eq!(first.structured["truncated"], json!(true));
    assert_eq!(first.structured["total"], json!(5));
    assert_eq!(first.structured["ttlMs"], json!(5000));
    let cursor = first.structured["next_cursor"]
        .as_str()
        .expect("next cursor")
        .to_string();
    assert!(!cursor.is_empty());

    let second = server.call(
        "children",
        &json!({"path": path, "limit": 2, "cursor": cursor}),
    );
    assert!(!second.is_error, "error: {}", second.text);
    assert_eq!(second.structured["items"].as_array().map(Vec::len), Some(2));
    assert_eq!(second.structured["truncated"], json!(true));
    let cursor = second.structured["next_cursor"]
        .as_str()
        .expect("next cursor 2")
        .to_string();
    let third = server.call(
        "children",
        &json!({"path": path, "limit": 2, "cursor": cursor}),
    );
    assert!(!third.is_error, "error: {}", third.text);
    assert_eq!(third.structured["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(third.structured["truncated"], json!(false));
    assert!(third.structured.get("next_cursor").is_none());

    let dirs_only = server.call("children", &json!({"path": path, "kinds": ["dir"]}));
    assert!(!dirs_only.is_error, "error: {}", dirs_only.text);
    let items = dirs_only.structured["items"].as_array().expect("items");
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|item| item["kind"] == json!("dir")));
    assert!(dirs_only.text.contains("total=2"));
}

#[test]
fn stale_cursor_after_file_change_is_rejected() {
    let (_dir, home) = fish_fixture();
    let fixture = data_dir_fixture(&home);
    let path = format!("fs.\"{}\"", fixture.display());
    let server = server_for(&home);
    let first = server.call("children", &json!({"path": path, "limit": 2}));
    assert!(!first.is_error, "error: {}", first.text);
    let cursor = first.structured["next_cursor"]
        .as_str()
        .expect("next cursor")
        .to_string();
    fs::write(fixture.join("a_file.txt"), "changed-content").expect("modify fixture file");
    let stale = server.call(
        "children",
        &json!({"path": path, "limit": 2, "cursor": cursor}),
    );
    assert!(stale.is_error);
    assert_eq!(stale.structured["code"], json!("E_STALE_CURSOR"));
    assert!(stale.text.contains("E_STALE_CURSOR"));

    let malformed = server.call(
        "children",
        &json!({"path": path, "cursor": "!!not-base64!!"}),
    );
    assert!(malformed.is_error);
    assert_eq!(malformed.structured["code"], json!("E_VALIDATION"));
}

#[test]
fn status_shape_reports_index_metadata_and_placeholders() {
    let (_dir, home) = fish_fixture();
    let meta_dir = home.join(".cache").join("codex").join("index");
    fs::create_dir_all(&meta_dir).expect("mkdir meta");
    fs::write(
        meta_dir.join("meta.json"),
        r#"{"schema_version":2,"chunker_version":1,"embed_model":null,"built_at":"2020-01-01T00:00:00Z","counts":{"nodes":3,"secret_nodes":0,"domains":1,"dict_len":3},"tantivy_version":"0.27.0"}"#,
    )
    .expect("write meta");
    let server = server_for(&home);
    let status = server.call("status", &json!({}));
    assert!(!status.is_error, "error: {}", status.text);
    let structured = status.structured.as_object().expect("object");
    assert_eq!(structured["epoch"], json!(0));
    assert!(structured["uptime_s"].is_u64());
    assert_eq!(structured["index"]["present"], json!(true));
    assert_eq!(structured["index"]["schema_version"], json!(2));
    assert_eq!(
        structured["index"]["built_at"],
        json!("2020-01-01T00:00:00Z")
    );
    assert!(structured["index"]["lag_s"].is_u64());
    assert_eq!(structured["semantic"], Value::Null);
    assert_eq!(structured["model"], Value::Null);
    assert_eq!(structured["queue_depth"], json!(0));
    assert_eq!(structured["ttlMs"], json!(5000));
    assert_eq!(structured["cacheScope"], json!("private"));
    assert!(status.text.contains("index present=true"));
}

#[test]
fn unimplemented_tools_return_unsupported_with_wording() {
    let (_dir, home) = fish_fixture();
    let server = server_for(&home);
    let exec_validation = server.call("exec", &json!({}));
    assert!(exec_validation.is_error);
    assert_eq!(exec_validation.structured["code"], json!("E_VALIDATION"));
    let jobs_run = server.call("jobs", &json!({"op": "run"}));
    assert!(jobs_run.is_error);
    assert_eq!(jobs_run.structured["code"], json!("E_UNSUPPORTED"));
    assert_eq!(
        jobs_run.structured["message"],
        json!("jobs run arrives in M6")
    );
    let jobs_list = server.call("jobs", &json!({}));
    assert!(!jobs_list.is_error, "error: {}", jobs_list.text);
    assert_eq!(jobs_list.structured["jobs"], json!([]));
    let mutate_validation = server.call("mutate", &json!({}));
    assert!(mutate_validation.is_error);
    assert_eq!(mutate_validation.structured["code"], json!("E_VALIDATION"));
    let unknown = server.call("nope", &json!({}));
    assert!(unknown.is_error);
    assert_eq!(unknown.structured["code"], json!("E_UNSUPPORTED"));
    let non_object = server.call("resolve", &json!("not-an-object"));
    assert!(non_object.is_error);
    assert_eq!(non_object.structured["code"], json!("E_VALIDATION"));
}

#[test]
fn recall_returns_cards_route_total_index_and_text_mirror() {
    let fixture = recall_fixture();
    let result = fixture
        .server
        .call("recall", &json!({"intent": "worker_processes"}));
    assert!(!result.is_error, "error: {}", result.text);
    let structured = result.structured.as_object().expect("object");
    let cards = structured["cards"].as_array().expect("cards array");
    assert!(!cards.is_empty(), "text: {}", result.text);
    for (index, card) in cards.iter().enumerate() {
        let card = card.as_object().expect("card object");
        assert_eq!(card["rank"], json!(index + 1));
        assert!(matches!(card["match"].as_str(), Some("fuzzy" | "lexical")));
        for field in [
            "cell_path",
            "tier",
            "kind",
            "value_preview",
            "value_type",
            "source",
            "hash",
            "desc",
            "desc_origin",
            "ops",
            "hint",
            "stale",
            "epoch",
        ] {
            assert!(card.contains_key(field), "missing {field}: {card:?}");
        }
    }
    assert!(
        structured["route_used"]
            .as_array()
            .is_some_and(|routes| !routes.is_empty())
    );
    assert!(structured["total"].as_u64().is_some_and(|total| total >= 1));
    assert_eq!(structured["index"]["schema_version"], json!(2));
    assert!(structured["index"]["built_at"].is_string());
    assert_eq!(structured["ttlMs"], json!(5000));
    assert_eq!(structured["cacheScope"], json!("private"));
    assert!(result.text.contains("match"));
    assert!(result.text.contains("cell_path"));
    assert!(result.text.contains("result(s), route:"));
    assert!(result.text.contains("ttlMs 5000, scope private"));
}

#[test]
fn recall_limit_is_clamped_and_validates_intent_mode_and_limit_zero() {
    let fixture = recall_fixture();
    let clamped = fixture.server.call(
        "recall",
        &json!({"intent": "probe", "limit": RECALL_LIMIT_MAX + 10}),
    );
    assert!(!clamped.is_error, "error: {}", clamped.text);
    assert_eq!(
        clamped.structured["cards"].as_array().map(Vec::len),
        Some(RECALL_LIMIT_MAX as usize)
    );
    assert!(clamped.text.contains("note: limit clamped to 50"));

    let limited = fixture
        .server
        .call("recall", &json!({"intent": "probe", "limit": 2}));
    assert!(!limited.is_error, "error: {}", limited.text);
    assert_eq!(
        limited.structured["cards"].as_array().map(Vec::len),
        Some(2)
    );

    let empty = fixture.server.call("recall", &json!({"intent": ""}));
    assert!(empty.is_error);
    assert_eq!(empty.structured["code"], json!("E_VALIDATION"));
    assert!(
        empty.structured["message"]
            .as_str()
            .is_some_and(|message| message.contains("intent"))
    );

    let missing = fixture.server.call("recall", &json!({}));
    assert!(missing.is_error);
    assert_eq!(missing.structured["code"], json!("E_VALIDATION"));

    let zero_limit = fixture
        .server
        .call("recall", &json!({"intent": "worker", "limit": 0}));
    assert!(zero_limit.is_error);
    assert_eq!(zero_limit.structured["code"], json!("E_VALIDATION"));

    let semantic = fixture
        .server
        .call("recall", &json!({"intent": "worker", "mode": "semantic"}));
    assert!(semantic.is_error);
    assert_eq!(semantic.structured["code"], json!("E_VALIDATION"));
    assert!(
        semantic.structured["message"]
            .as_str()
            .is_some_and(|message| message.contains("not enabled until M3"))
    );

    let bogus = fixture
        .server
        .call("recall", &json!({"intent": "worker", "mode": "bogus"}));
    assert!(bogus.is_error);
    assert_eq!(bogus.structured["code"], json!("E_VALIDATION"));
    assert!(
        bogus.structured["message"]
            .as_str()
            .is_some_and(|message| message.contains("bogus"))
    );
}

#[test]
fn recall_scope_filters_boundary_aware_and_empty_is_not_error() {
    let fixture = recall_fixture();
    let scope = format!("config.\"{}\"", fixture.file_ab.display());
    let scoped = fixture.server.call(
        "recall",
        &json!({"intent": "worker_processes", "scope": scope}),
    );
    assert!(!scoped.is_error, "error: {}", scoped.text);
    let cards = scoped.structured["cards"].as_array().expect("cards");
    assert!(
        !cards.is_empty(),
        "scope={scope} cards={cards:?} text={}",
        scoped.text
    );
    assert!(cards.iter().all(|card| {
        card["cell_path"]
            .as_str()
            .is_some_and(|path| path.starts_with(&scope))
    }));
    assert!(cards.iter().any(|card| {
        card["cell_path"]
            .as_str()
            .is_some_and(|path| path.ends_with(".WORKER_PROCESSES"))
    }));
    assert!(cards.iter().all(|card| {
        !card["cell_path"]
            .as_str()
            .is_some_and(|path| path.contains("/abc/"))
    }));

    let toml_scope = format!(
        "config.\"{}\".worker_processes",
        fixture.toml_file.display()
    );
    let exact = fixture.server.call(
        "recall",
        &json!({"intent": "worker_processes", "scope": toml_scope}),
    );
    assert!(!exact.is_error, "error: {}", exact.text);
    let exact_cards = exact.structured["cards"].as_array().expect("cards");
    assert!(
        exact_cards
            .iter()
            .all(|card| card["cell_path"] == json!(toml_scope))
    );

    let boundary_scope = format!("config.\"{}\".worker", fixture.toml_file.display());
    let boundary = fixture.server.call(
        "recall",
        &json!({"intent": "worker_processes", "scope": boundary_scope}),
    );
    assert!(!boundary.is_error, "error: {}", boundary.text);
    assert!(
        boundary.structured["cards"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
    assert_eq!(boundary.structured["total"], json!(0));

    let everything = fixture.server.call(
        "recall",
        &json!({"intent": "worker_processes", "scope": "config.\"/nonexistent\""}),
    );
    assert!(!everything.is_error, "error: {}", everything.text);
    assert!(
        everything.structured["cards"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
    assert_eq!(everything.structured["total"], json!(0));
    assert!(everything.text.contains("0 result(s), route:"));
}

#[test]
fn recall_mode_lexical_excludes_fuzzy_only_typo_hit() {
    let fixture = recall_fixture();
    let auto = fixture
        .server
        .call("recall", &json!({"intent": "wrker_processes"}));
    assert!(!auto.is_error, "error: {}", auto.text);
    assert!(
        auto.structured["cards"]
            .as_array()
            .is_some_and(|cards| cards.iter().any(|card| card["match"] == json!("fuzzy")))
    );
    let lexical = fixture.server.call(
        "recall",
        &json!({"intent": "wrker_processes", "mode": "lexical"}),
    );
    assert!(!lexical.is_error, "error: {}", lexical.text);
    assert_eq!(lexical.structured["route_used"], json!(["lexical"]));
    assert!(
        lexical.structured["cards"]
            .as_array()
            .is_some_and(|cards| cards.iter().all(|card| card["match"] != json!("fuzzy")))
    );
}

#[test]
fn recall_missing_index_is_not_found_with_rebuild_hint() {
    let (_dir, home) = fish_fixture();
    let server = Server::new(
        Session::for_home(&home, Some(home.join("empty-cache"))),
        ServerOptions::default(),
    );
    let result = server.call("recall", &json!({"intent": "editor"}));
    assert!(result.is_error);
    assert_eq!(result.structured["code"], json!("E_NOT_FOUND"));
    let message = result.structured["message"].as_str().unwrap_or("");
    let hint = result.structured["hint"].as_str().unwrap_or("");
    assert!(
        message.contains("codex index rebuild") || hint.contains("codex index rebuild"),
        "message: {message}, hint: {hint}"
    );
}

#[test]
fn recall_unknown_index_schema_is_index_version() {
    let (_dir, home) = fish_fixture();
    let cache = home.join("bad-cache");
    let meta_dir = cache.join("index");
    fs::create_dir_all(&meta_dir).expect("mkdir meta");
    fs::write(
        meta_dir.join("meta.json"),
        r#"{"schema_version":1,"chunker_version":1,"embed_model":null,"built_at":"2020-01-01T00:00:00Z","counts":{"nodes":1,"secret_nodes":0,"domains":1,"dict_len":1},"tantivy_version":"0.27.0"}"#,
    )
    .expect("write meta");
    let server = Server::new(
        Session::for_home(&home, Some(cache)),
        ServerOptions::default(),
    );
    let result = server.call("recall", &json!({"intent": "editor"}));
    assert!(result.is_error);
    assert_eq!(result.structured["code"], json!("E_INDEX_VERSION"));
    assert!(
        result.structured["message"]
            .as_str()
            .is_some_and(|message| message.contains("schema version"))
    );
}
