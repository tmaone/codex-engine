//! T136 `@switches` tests: derivation from captured help/man fixtures, the recorded value-type
//! table and fallbacks, merge/negatable forms, the cache file/modes/schema, the `bin.*` cells and
//! facets (`bin.<name>.switches.<long>`, `@switches`, `@help`), the absent-corpus skip, and the
//! optional data-backed derivation over the macOS snapshot when `data/programs/…` is present.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use codex_graph::switches::{SWITCH_SCHEMA_VERSION, SwitchStore};
use codex_graph::{
    Graph, Host, Platform, SwitchValueType, TOP_30, infer_value_type, parse_help_text,
    parse_man_text,
};
use codex_proto::{Cell, DataValue, Facet, parse_path};

const HELP: &str = "\
Usage: grep [OPTION]... PATTERNS [FILE]...
  -g, --glob=<GLOB>             Search only files matching GLOB
  -m, --max-count <NUM>         Stop after NUM matches
  -e, --regexp <REGEX>          Use REGEX for matching
  -o, --output <FILE>           Write output to FILE
  --color=always|auto|never     When to color output
  --[no-]hidden                 Search hidden files
  -r, --recursive               Search directories recursively
  --mode <THING>                Some untyped mode
";

fn corpus_fixture(root: &Path) {
    let help_dir = root.join("raw/help/grep");
    fs::create_dir_all(&help_dir).expect("help fixture dir");
    fs::write(help_dir.join("1.out"), HELP).expect("help fixture");
    let man_dir = root.join("os/man/man1");
    fs::create_dir_all(&man_dir).expect("man fixture dir");
    fs::write(
        man_dir.join("grep.1"),
        ".Sh OPTIONS\n.It Fl a , Fl Fl text\nProcess a text file.\n",
    )
    .expect("man fixture");
}

fn graph_fixture() -> (tempfile::TempDir, Graph, PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("home");
    let bindir = dir.path().join("bin");
    let cache = dir.path().join("cache");
    let corpus = dir.path().join("corpus");
    fs::create_dir_all(&home).expect("home");
    fs::create_dir_all(&bindir).expect("bin");
    corpus_fixture(&corpus);
    for name in ["grep", "rg"] {
        let path = bindir.join(name);
        fs::write(&path, "#!/bin/sh\nexit 0\n").expect("fake bin");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("exec bit");
    }
    let host = Host::new(Platform::MacOs, &home)
        .with_var("HOME", home.display().to_string())
        .with_var("PATH", bindir.display().to_string())
        .with_var("CODEX_CACHE_DIR", cache.display().to_string())
        .with_var("CODEX_PROGRAMS_CORPUS", corpus.display().to_string());
    (dir, Graph::with_host(host), cache)
}

fn value(cell: &Cell) -> &DataValue {
    cell.facet_value(Facet::Value).unwrap_or(&cell.value)
}

#[test]
fn help_and_man_derivation_uses_the_recorded_type_table() {
    let records: BTreeMap<String, codex_graph::SwitchRecord> = parse_help_text(HELP)
        .into_iter()
        .map(|record| (record.key(), record))
        .collect();
    assert_eq!(records["glob"].value_type, SwitchValueType::Glob);
    assert_eq!(records["glob"].short.as_deref(), Some("-g"));
    assert_eq!(records["max-count"].value_type, SwitchValueType::Int);
    assert_eq!(records["regexp"].value_type, SwitchValueType::Regex);
    assert_eq!(records["output"].value_type, SwitchValueType::Path);
    assert_eq!(
        records["color"].value_type,
        SwitchValueType::Enum {
            values: vec![
                "always".to_string(),
                "auto".to_string(),
                "never".to_string()
            ]
        }
    );
    assert!(records["hidden"].negatable);
    assert_eq!(records["recursive"].value_type, SwitchValueType::Bool);
    assert_eq!(records["mode"].value_type, SwitchValueType::Any);
    assert_eq!(
        infer_value_type(Some("DIRECTORY"), "", true),
        SwitchValueType::Path
    );
    assert_eq!(
        infer_value_type(Some("PATTERNS"), "", true),
        SwitchValueType::Glob
    );

    let man = parse_man_text(".It Fl a , Fl Fl text Ar file\nShow a text file.\n");
    let text = man
        .iter()
        .find(|record| record.key() == "text")
        .expect("man long record");
    assert_eq!(text.short.as_deref(), Some("-a"));
    assert_eq!(text.value_type, SwitchValueType::Path);
    assert_eq!(text.help, "Show a text file.");
    assert_eq!(TOP_30.len(), 30);
    assert!(TOP_30.contains(&"rg"));
}

#[test]
fn top_constant_is_thirty_unique_names_and_rg_is_seeded() {
    let unique: std::collections::BTreeSet<&str> = TOP_30.iter().copied().collect();
    assert_eq!(unique.len(), 30);
    let dir = tempfile::tempdir().expect("tempdir");
    let store = SwitchStore::with_roots(
        Some(dir.path().join("cache")),
        dir.path().join("missing-corpus"),
        vec!["demo".to_string(), "rg".to_string()],
    );
    let index = store.derive_and_cache(None).expect("derive");
    assert!(!index.corpus_present);
    assert!(
        index
            .reason
            .as_deref()
            .is_some_and(|r| r.contains("corpus not found"))
    );
    assert_eq!(index.effective, vec!["rg".to_string()]);
    assert_eq!(
        index.missing.get("demo").map(String::as_str),
        Some("corpus absent and no seed")
    );
    let rg = index.table("rg").expect("rg seed table");
    assert_eq!(rg.origin, "recipe");
    assert_eq!(rg.confidence, "authored");
    let glob = rg.lookup("glob").expect("rg --glob");
    assert_eq!(glob.value_type, SwitchValueType::Glob);
    assert!(glob.takes_value);
    assert_eq!(glob.short.as_deref(), Some("-g"));
    let color = rg.lookup("color").expect("rg --color");
    assert_eq!(
        color.value_type,
        SwitchValueType::Enum {
            values: vec![
                "always".to_string(),
                "auto".to_string(),
                "never".to_string()
            ]
        }
    );
}

#[test]
fn cache_is_blue_green_schema_versioned_and_rebuilt_when_corrupt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = dir.path().join("cache");
    let corpus = dir.path().join("corpus");
    corpus_fixture(&corpus);
    let store = SwitchStore::with_roots(
        Some(cache.clone()),
        corpus,
        vec!["grep".to_string(), "rg".to_string()],
    );
    let first = store.derive_and_cache(None).expect("derive");
    assert_eq!(first.schema_version, SWITCH_SCHEMA_VERSION);
    let path = cache.join("switches.json");
    assert!(path.is_file());
    let mode = fs::metadata(&path)
        .expect("cache meta")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
    let dir_mode = fs::metadata(&cache)
        .expect("cache dir meta")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(dir_mode, 0o700);
    let cached = store.load_or_derive().expect("load cached");
    assert_eq!(cached, first);

    fs::write(&path, "{ not json").expect("corrupt cache");
    let rebuilt = store.load_or_derive().expect("rebuilt");
    assert!(rebuilt.table("grep").is_some());
    let text = fs::read_to_string(&path).expect("cache text");
    let json: serde_json::Value = serde_json::from_str(&text).expect("cache json");
    assert_eq!(json["schema_version"], SWITCH_SCHEMA_VERSION);
}

#[test]
fn bin_cells_expose_switches_leaves_and_facets() {
    let (_dir, graph, cache) = graph_fixture();
    let leaf_path = parse_path("bin.grep.switches.glob").expect("path");
    let leaf = graph.resolve(&leaf_path).expect("bin.grep.switches.glob");
    let DataValue::Map(map) = value(&leaf) else {
        panic!("expected a switch map, got {:?}", value(&leaf));
    };
    let long = map
        .iter()
        .find(|(k, _)| *k == "long")
        .map(|(_, v)| v.clone());
    assert_eq!(long, Some(DataValue::Str("--glob".to_string())));
    let takes = map
        .iter()
        .find(|(k, _)| *k == "takes_value")
        .map(|(_, v)| v.clone());
    assert_eq!(takes, Some(DataValue::Bool(true)));

    let container = graph
        .resolve(&parse_path("bin.grep.switches").expect("path"))
        .expect("switches container");
    let DataValue::Map(switches) = value(&container) else {
        panic!("expected map");
    };
    assert!(switches.iter().any(|(key, _)| key == "glob"));

    let with_facets = graph
        .facets(
            &parse_path("bin.grep").expect("path"),
            &[Facet::Switches, Facet::Help, Facet::SwitchesOrigin],
        )
        .expect("bin.grep facets");
    let Some(DataValue::List(list)) = with_facets.value(Facet::Switches) else {
        panic!("@switches facet missing");
    };
    assert!(!list.is_empty());
    assert_eq!(
        with_facets.value(Facet::SwitchesOrigin),
        Some(&DataValue::Str("parsed".to_string()))
    );
    let Some(DataValue::Str(help)) = with_facets.value(Facet::Help) else {
        panic!("@help facet missing");
    };
    assert!(help.starts_with("Usage: grep"));

    let rg_facets = graph
        .facets(
            &parse_path("bin.rg").expect("path"),
            &[Facet::Switches, Facet::Help],
        )
        .expect("bin.rg facets");
    assert!(rg_facets.value(Facet::Switches).is_some());
    let Some(DataValue::Str(rg_help)) = rg_facets.value(Facet::Help) else {
        panic!("rg help");
    };
    assert!(rg_help.starts_with("usage: rg"));

    let children = graph
        .children(&parse_path("bin.grep.switches").expect("path"))
        .expect("switch children");
    assert!(
        children
            .iter()
            .any(|cell| cell.path.to_string() == "bin.grep.switches.glob")
    );
    assert!(cache.join("switches.json").is_file());

    let missing = graph.resolve(&parse_path("bin.grep.switches.nonsense").expect("path"));
    assert!(missing.is_err());
}

#[test]
fn data_corpus_derives_top_30_when_present() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/programs/macos-27.3-arm64-2026-12-23");
    if !root.is_dir() {
        eprintln!(
            "skipping data-backed switch derivation: {} absent",
            root.display()
        );
        return;
    }
    let store = SwitchStore::with_roots(
        None,
        root,
        TOP_30.iter().map(|name| (*name).to_string()).collect(),
    );
    let index = store.derive(None).expect("derive");
    assert!(index.corpus_present);
    assert!(
        index.effective.len() >= 25,
        "effective: {:?}",
        index.effective
    );
    for name in ["ls", "grep", "curl", "zsh", "rg"] {
        assert!(index.table(name).is_some(), "missing table for {name}");
    }
    let curl = index.table("curl").expect("curl");
    assert!(!curl.switches.is_empty());
    let rg = index.table("rg").expect("rg");
    assert_eq!(rg.origin, "recipe");
}
