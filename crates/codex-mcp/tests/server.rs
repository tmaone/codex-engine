//! In-process T126 tests over the `Server::call` seam.

use std::fs;
use std::path::{Path, PathBuf};

use codex_mcp::{Server, ServerOptions, Session};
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
fn tools_list_has_seven_tools_with_annotations_and_schemas() {
    let (_dir, home) = fish_fixture();
    let server = server_for(&home);
    let tools = server.tools();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        vec![
            "resolve", "children", "recall", "mutate", "exec", "status", "jobs"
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
    for (name, wording) in [
        ("recall", "recall arrives in T127"),
        ("mutate", "mutate arrives in T129"),
        ("exec", "exec arrives in T130"),
        ("jobs", "jobs arrives in T130"),
    ] {
        let result = server.call(name, &json!({}));
        assert!(result.is_error, "{name}");
        assert_eq!(result.structured["code"], json!("E_UNSUPPORTED"));
        assert_eq!(result.structured["message"], json!(wording));
    }
    let unknown = server.call("nope", &json!({}));
    assert!(unknown.is_error);
    assert_eq!(unknown.structured["code"], json!("E_UNSUPPORTED"));
    let non_object = server.call("resolve", &json!("not-an-object"));
    assert!(non_object.is_error);
    assert_eq!(non_object.structured["code"], json!("E_VALIDATION"));
}
