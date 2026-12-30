//! T123 recall tests: routing by shape, exact/fuzzy/lexical cards, merge dedupe, file collapse,
//! route overrides, planted-secret exclusion, schema/absent errors and determinism.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use codex_index::{
    ConfigFileSource, IndexLayout, IndexNode, MatchKind, NodeSource, RECALL_PREVIEW_MAX_CHARS,
    RecallOptions, RecallRoute, RouteTaken, SCHEMA_VERSION, build_index, card_for_path, recall,
};
use codex_proto::ErrorCode;

use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "codex-index-t123-{label}-{}-{nanos}-{count}",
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

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/write")
        .join(name);
    fs::canonicalize(&path).expect("fixture exists")
}

fn config_path(file: &Path, suffix: &str) -> String {
    format!("config.\"{}\".{suffix}", file.display())
}

fn runtime_secret() -> String {
    format!("sk-{}", "B2".repeat(12))
}

struct Fixture {
    dir: PathBuf,
    worker: PathBuf,
    secret_file: PathBuf,
    nodes: Vec<IndexNode>,
}

fn build_fixture() -> Fixture {
    let dir = temp_dir("fixture");
    let worker = dir.join("worker.json");
    let secret_file = dir.join("secret_app.json");
    let long_value = "é".repeat(200);
    let mut body = String::from("{\n");
    body.push_str("  \"worker_processes\": 4,\n");
    for index in 1..=5 {
        body.push_str(&format!("  \"cascade_{index}\": \"cascade\",\n"));
    }
    body.push_str(&format!("  \"long_value\": \"{long_value}\"\n"));
    body.push_str("}\n");
    fs::write(&worker, body).expect("write worker json");
    let secret = runtime_secret();
    fs::write(
        &secret_file,
        format!(
            "{{\n  \"OPENAI_API_KEY\": \"{secret}\",\n  \"note\": \"prefix {secret} suffix\",\n  \"plain\": \"hello\"\n}}\n"
        ),
    )
    .expect("write secret json");

    let mut nodes = ConfigFileSource::new(vec![
        fixture("config.fish"),
        fixture("config.toml"),
        fixture("pretty.json"),
        worker.clone(),
        secret_file.clone(),
    ])
    .nodes();
    nodes.sort_by(|a, b| a.cell_path.cmp(&b.cell_path));
    Fixture {
        dir,
        worker,
        secret_file,
        nodes,
    }
}

fn indexed() -> (Fixture, IndexLayout) {
    let fixture = build_fixture();
    let layout = IndexLayout::at_cache_root(fixture.dir.join("cache"));
    build_index(&layout, &fixture.nodes).expect("build index");
    (fixture, layout)
}

fn recall_json(layout: &IndexLayout, query: &str, route: RecallRoute) -> String {
    let result = recall(layout, query, RecallOptions { limit: 10, route }).expect("recall");
    serde_json::to_string(&result.cards).expect("cards json")
}

#[test]
fn literal_path_returns_one_exact_card_without_search() {
    let (_fixture, layout) = indexed();
    let fish = fixture("config.fish");
    let path = config_path(&fish, "PATH");
    let result = recall(&layout, &path, RecallOptions::default()).expect("literal recall");
    assert_eq!(result.route_used, vec![RouteTaken::Literal]);
    assert_eq!(result.total, 1);
    assert_eq!(result.cards.len(), 1);
    let card = &result.cards[0];
    assert_eq!(card.rank, 1);
    assert_eq!(card.match_kind, MatchKind::Fuzzy);
    assert_eq!(card.cell_path, path);
    assert_eq!(card.value_preview, "[/usr/local/bin, /usr/bin, /bin]");
    assert_eq!(card.value_type, "List<Path>");
    assert_eq!(card.kind, "block");
    assert_eq!(card.ops, ["set", "append", "remove", "rollback"]);
    assert_eq!(card.hash.len(), 16);
    assert!(!card.stale);
    assert_eq!(card.epoch, 0);
    assert_eq!(card.more, None);
    assert!(card.hint.starts_with("codex get "), "{}", card.hint);
    assert!(card.hint.contains("· codex set "), "{}", card.hint);
    assert!(card.source.ends_with("config.fish:11:1"), "{}", card.source);
}

#[test]
fn card_for_path_is_exact_and_caps_preview_at_80() {
    let (fixture, layout) = indexed();
    let fish_path = config_path(&config_fish(), "PATH");
    let card = card_for_path(&layout, &fish_path)
        .expect("card_for_path")
        .expect("present");
    assert_eq!(card.match_kind, MatchKind::Fuzzy);
    assert_eq!(card.rank, 1);
    assert_eq!(card.cell_path, fish_path);
    assert_eq!(
        card.hint,
        format!("codex get {fish_path} · codex set {fish_path} = …")
    );
    assert!(
        card_for_path(&layout, "does.not.exist")
            .expect("none")
            .is_none()
    );

    let long_path = config_path(&fixture.worker, "long_value");
    let long_card = card_for_path(&layout, &long_path)
        .expect("long card")
        .expect("present");
    assert!(
        long_card.value_preview.chars().count() <= RECALL_PREVIEW_MAX_CHARS,
        "preview length {}",
        long_card.value_preview.chars().count()
    );
    assert!(long_card.value_preview.ends_with('…'));
    assert!(long_card.value_preview.starts_with('é'));
}

fn config_fish() -> PathBuf {
    fixture("config.fish")
}

#[test]
fn prefix_routes_to_fuzzy_restricted_by_prefix() {
    let (_fixture, layout) = indexed();
    let fish = fixture("config.fish");
    let prefix = format!("config.\"{}\"", fish.display());
    let result = recall(&layout, &prefix, RecallOptions::default()).expect("prefix recall");
    assert_eq!(result.route_used, vec![RouteTaken::Fuzzy]);
    assert!(!result.cards.is_empty());
    assert!(
        result
            .cards
            .iter()
            .all(|card| card.cell_path.starts_with(&prefix))
    );
    assert!(
        result
            .cards
            .iter()
            .all(|card| card.match_kind == MatchKind::Fuzzy)
    );
    // Seven fish cells all live in config.fish: the file collapses to its top-ranked card with
    // `more: 6` (the group is > 3), and `total` stays the pre-collapse count.
    assert_eq!(result.total, 7);
    assert_eq!(result.cards.len(), 1);
    assert_eq!(result.cards[0].more, Some(6));
}

#[test]
fn name_ish_merges_lexical_and_fuzzy_without_duplicates() {
    let (fixture, layout) = indexed();
    let result = recall(&layout, "worker_processes", RecallOptions::default()).expect("recall");
    assert_eq!(
        result.route_used,
        vec![RouteTaken::Lexical, RouteTaken::Fuzzy]
    );
    let worker = config_path(&fixture.worker, "worker_processes");
    let hit = result
        .cards
        .iter()
        .find(|card| card.cell_path == worker)
        .unwrap_or_else(|| panic!("missing worker_processes card: {:?}", result.cards));
    let unique: BTreeSet<&str> = result
        .cards
        .iter()
        .map(|card| card.cell_path.as_str())
        .collect();
    assert_eq!(unique.len(), result.cards.len(), "no duplicate cell_path");
    assert!(matches!(
        hit.match_kind,
        MatchKind::Fuzzy | MatchKind::Lexical
    ));
    assert_ne!(
        hit.match_kind,
        MatchKind::Hybrid,
        "Hybrid is reserved for M3"
    );
    assert!(hit.hint.contains("codex get "));
}

#[test]
fn shell_view_fish_aliases_resolve_literal_and_prefix_queries() {
    let (_fixture, layout) = indexed();
    let path_alias =
        recall(&layout, "shell.fish.config.PATH", RecallOptions::default()).expect("shell exact");
    assert_eq!(path_alias.route_used, vec![RouteTaken::Literal]);
    assert_eq!(path_alias.total, 1);
    assert_eq!(path_alias.cards.len(), 1);
    let card = &path_alias.cards[0];
    assert_eq!(card.cell_path, "shell.fish.config.PATH");
    assert_eq!(card.match_kind, MatchKind::Fuzzy);
    assert_eq!(card.value_preview, "[/usr/local/bin, /usr/bin, /bin]");
    assert!(card.hint.starts_with("codex get shell.fish.config.PATH"));
    let paths_alias =
        recall(&layout, "shell.fish.config.paths", RecallOptions::default()).expect("paths alias");
    assert_eq!(paths_alias.cards.len(), 1);
    assert_eq!(paths_alias.cards[0].cell_path, "shell.fish.config.paths");
    assert_eq!(paths_alias.cards[0].value_preview, card.value_preview);
    let direct = card_for_path(&layout, "shell.fish.config.PATH")
        .expect("card_for_path alias")
        .expect("present");
    assert_eq!(direct.cell_path, "shell.fish.config.PATH");

    let prefix =
        recall(&layout, "shell.fish.config", RecallOptions::default()).expect("shell prefix");
    assert!(!prefix.cards.is_empty());
    assert!(
        prefix
            .cards
            .iter()
            .all(|card| card.cell_path.starts_with("shell.fish.config"))
    );
    assert!(
        prefix
            .cards
            .iter()
            .all(|card| card.match_kind == MatchKind::Fuzzy)
    );
    assert_eq!(prefix.total, 5);
    assert_eq!(prefix.cards.len(), 1);
    assert_eq!(prefix.cards[0].more, Some(4));
}

#[test]
fn natural_language_routes_to_lexical_and_answers_path() {
    let (_fixture, layout) = indexed();
    let result = recall(
        &layout,
        "where does my PATH get set",
        RecallOptions::default(),
    )
    .expect("nl recall");
    assert_eq!(result.route_used, vec![RouteTaken::Lexical]);
    assert!(!result.cards.is_empty());
    assert!(
        result
            .cards
            .iter()
            .all(|card| card.match_kind == MatchKind::Lexical)
    );
    let fish_path = config_path(&fixture("config.fish"), "PATH");
    assert!(
        result.cards.iter().any(|card| card.cell_path == fish_path),
        "expected fish PATH in {:?}",
        result
            .cards
            .iter()
            .map(|card| &card.cell_path)
            .collect::<Vec<_>>()
    );
}

#[test]
fn typo_is_found_by_fuzzy_and_route_override_separates_stages() {
    let (_fixture, layout) = indexed();
    let typo = "wrker_processes";
    let auto = recall(&layout, typo, RecallOptions::default()).expect("auto typo");
    assert_eq!(
        auto.route_used,
        vec![RouteTaken::Lexical, RouteTaken::Fuzzy]
    );
    assert!(
        auto.cards
            .iter()
            .any(|card| card.cell_path.ends_with(".worker_processes"))
    );
    assert!(
        auto.cards
            .iter()
            .any(|card| card.match_kind == MatchKind::Fuzzy)
    );

    let fuzzy_only = recall(
        &layout,
        typo,
        RecallOptions {
            limit: 10,
            route: RecallRoute::Fuzzy,
        },
    )
    .expect("fuzzy route");
    assert_eq!(fuzzy_only.route_used, vec![RouteTaken::Fuzzy]);
    assert!(
        fuzzy_only
            .cards
            .iter()
            .all(|card| card.match_kind == MatchKind::Fuzzy)
    );
    assert!(
        fuzzy_only
            .cards
            .iter()
            .any(|card| card.cell_path.ends_with(".worker_processes"))
    );

    let lexical_only = recall(
        &layout,
        typo,
        RecallOptions {
            limit: 10,
            route: RecallRoute::Lexical,
        },
    )
    .expect("lexical route");
    assert_eq!(lexical_only.route_used, vec![RouteTaken::Lexical]);
    assert!(
        lexical_only
            .cards
            .iter()
            .all(|card| card.match_kind == MatchKind::Lexical)
    );
    assert!(
        !lexical_only
            .cards
            .iter()
            .any(|card| card.cell_path.ends_with(".worker_processes")),
        "the lexical route must exclude a fuzzy-only typo hit"
    );

    // An explicit fuzzy route on an exact path still resolves via the dictionary.
    let fish_path = config_path(&fixture("config.fish"), "PATH");
    let exact_fuzzy = recall(
        &layout,
        &fish_path,
        RecallOptions {
            limit: 10,
            route: RecallRoute::Fuzzy,
        },
    )
    .expect("exact fuzzy");
    assert_eq!(exact_fuzzy.route_used, vec![RouteTaken::Fuzzy]);
    assert_eq!(exact_fuzzy.cards.len(), 1);
    assert_eq!(exact_fuzzy.cards[0].cell_path, fish_path);
}

#[test]
fn five_hits_under_one_file_collapse_to_one_card_with_more_4() {
    let (fixture, layout) = indexed();
    let result = recall(&layout, "cascade", RecallOptions::default()).expect("collapse recall");
    assert_eq!(result.total, 5, "five unique cell paths before collapse");
    assert_eq!(
        result.cards.len(),
        1,
        "one card after collapse: {:?}",
        result.cards
    );
    let card = &result.cards[0];
    assert_eq!(card.rank, 1);
    assert_eq!(card.more, Some(4));
    assert!(
        card.cell_path
            .starts_with(&format!("config.\"{}\".cascade_", fixture.worker.display())),
        "{}",
        card.cell_path
    );
    let json = serde_json::to_value(card).expect("card json");
    assert_eq!(json["more"], 4);
    assert!(json.get("match").is_some());
    assert_eq!(json["stale"], false);
    assert_eq!(json["epoch"], 0);
    assert!(card.hint.contains("codex get "));
}

#[test]
fn route_used_errors_and_empty_query() {
    let (fixture, layout) = indexed();
    let empty = recall(&layout, "   ", RecallOptions::default()).expect_err("empty query");
    assert_eq!(empty.code(), ErrorCode::Validation);
    assert!(empty.to_payload().message.contains("empty query"));

    let fish_path = config_path(&config_fish(), "PATH");
    let literal = recall(&layout, &fish_path, RecallOptions::default()).expect("literal");
    assert_eq!(literal.route_used, vec![RouteTaken::Literal]);

    let missing_layout = IndexLayout::at_cache_root(fixture.dir.join("no-index"));
    let missing =
        recall(&missing_layout, "anything", RecallOptions::default()).expect_err("missing index");
    assert_eq!(missing.code(), ErrorCode::NotFound);
    assert!(missing.to_payload().message.contains("codex index rebuild"));
    assert!(
        missing
            .to_payload()
            .hint
            .as_deref()
            .is_some_and(|hint| hint.contains("codex index rebuild"))
    );
    assert_eq!(
        card_for_path(&missing_layout, &fish_path)
            .expect_err("missing index card")
            .code(),
        ErrorCode::NotFound
    );

    let mut raw: serde_json::Value =
        serde_json::from_slice(&fs::read(layout.meta_path()).expect("meta")).expect("meta json");
    raw["schema_version"] = serde_json::json!(1);
    fs::write(
        layout.meta_path(),
        serde_json::to_vec(&raw).expect("bad meta"),
    )
    .expect("write bad meta");
    let mismatch = recall(&layout, "anything", RecallOptions::default()).expect_err("mismatch");
    assert_eq!(mismatch.code(), ErrorCode::IndexVersion);
    assert!(
        mismatch
            .to_payload()
            .message
            .contains(&SCHEMA_VERSION.to_string())
    );
    let mismatch_meta =
        codex_index::IndexLayout::read_meta(&IndexLayout::at_cache_root(fixture.dir.join("cache")))
            .expect("read bad meta");
    assert_eq!(mismatch_meta.schema_version, 1);
}

#[test]
fn planted_secret_is_absent_from_every_card_field() {
    let (fixture, layout) = indexed();
    let secret = runtime_secret();
    let result = recall(&layout, "prefix", RecallOptions::default()).expect("secret recall");
    let note_path = format!("config.\"{}\".note", fixture.secret_file.display());
    let note = result
        .cards
        .iter()
        .find(|card| card.cell_path == note_path)
        .unwrap_or_else(|| panic!("missing note card: {:?}", result.cards));
    assert_eq!(note.value_preview, "prefix <REDACTED:secret> suffix");
    let all_json = serde_json::to_string(&result.cards).expect("cards json");
    assert!(
        !all_json.contains(&secret),
        "secret leaked in cards: {all_json}"
    );

    let secret_search = recall(&layout, &secret, RecallOptions::default()).expect("secret query");
    assert!(secret_search.cards.is_empty());
    let secret_json = recall_json(&layout, &secret, RecallRoute::Auto);
    assert_eq!(secret_json, "[]");
    let secret_value = runtime_secret();
    let result2 = recall(
        &layout,
        &denylisted_query(&secret_value),
        RecallOptions::default(),
    )
    .expect("secret key recall");
    for card in &result2.cards {
        assert!(!card.value_preview.contains(&secret_value));
        assert!(!card.hint.contains(&secret_value));
    }
}

fn denylisted_query(value: &str) -> String {
    value.to_string()
}

#[test]
fn two_runs_produce_identical_order() {
    let (_fixture, layout) = indexed();
    let first = recall(
        &layout,
        "worker_processes",
        RecallOptions {
            limit: 10,
            route: RecallRoute::Auto,
        },
    )
    .expect("first");
    let second = recall(
        &layout,
        "worker_processes",
        RecallOptions {
            limit: 10,
            route: RecallRoute::Auto,
        },
    )
    .expect("second");
    assert_eq!(first, second);

    let first_nl = recall(
        &layout,
        "where does my PATH get set",
        RecallOptions::default(),
    )
    .expect("first nl");
    let second_nl = recall(
        &layout,
        "where does my PATH get set",
        RecallOptions::default(),
    )
    .expect("second nl");
    assert_eq!(first_nl, second_nl);
    assert!(
        first_nl
            .cards
            .windows(2)
            .all(|pair| pair[0].rank < pair[1].rank)
    );
}
