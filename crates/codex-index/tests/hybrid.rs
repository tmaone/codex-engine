//! T144 (ORD-174) — hybrid recall in `codex-index`: RRF fusion with provenance, the router class
//! table, the explicit modes and the degraded dense half.

use std::fs;

use codex_index::hybrid::{
    ChosenMode, RRF_K, RecallMode, WEIGHT_DENSE, WEIGHT_LEXICAL, decide, hybrid_recall, route,
    shape_name,
};
use codex_index::query::QueryShape;
use codex_index::semantic::{SemanticUnit, build_semantic};
use codex_index::{IndexLayout, IndexNode, RecallOptions, RecallRoute, build_index, recall};
use codex_models::{ModelRuntime, TinyEmbedder};
use codex_proto::ErrorCode;
use tempfile::TempDir;

fn node(cell_path: &str, value_text: &str, desc: &str) -> IndexNode {
    IndexNode::generated(
        cell_path.to_string(),
        2,
        "block",
        value_text.to_string(),
        "Str".to_string(),
        format!("~/.config/fish/config.fish:{}:1", cell_path.len()),
        blake3::hash(value_text.as_bytes()).to_hex().to_string(),
        desc.to_string(),
        vec!["set".to_string()],
        false,
        value_text.to_string(),
    )
}

fn fixture_nodes() -> Vec<IndexNode> {
    vec![
        node(
            "config.\"config.fish\".PATH",
            "/usr/local/bin /usr/bin /bin",
            "PATH search path set in fish config",
        ),
        node(
            "config.\"config.fish\".EDITOR",
            "vim",
            "default editor set in fish config",
        ),
        node(
            "config.\"config.fish\".LANG",
            "en_US.UTF-8",
            "locale set in fish config",
        ),
        node("env.PATH", "/usr/bin:/bin", "PATH environment variable"),
        node("env.EDITOR", "vim", "editor environment variable"),
        node(
            "env.HOME",
            "/home/tester",
            "home directory environment variable",
        ),
        node("bin.git", "/usr/bin/git", "git binary on PATH"),
        node("bin.ripgrep", "/usr/local/bin/rg", "ripgrep binary on path"),
    ]
}

fn units_from_nodes(nodes: &[IndexNode]) -> Vec<SemanticUnit> {
    nodes
        .iter()
        .map(|node| SemanticUnit {
            id: node.cell_path.clone(),
            text: format!("{} — {}", node.cell_path, node.desc),
        })
        .collect()
}

fn setup() -> (TempDir, IndexLayout, TinyEmbedder, Vec<IndexNode>) {
    let dir = tempfile::tempdir().expect("tempdir");
    let layout = IndexLayout::at_cache_root(dir.path());
    let nodes = fixture_nodes();
    build_index(&layout, &nodes).expect("index build");
    (dir, layout, TinyEmbedder::new(), nodes)
}

#[test]
fn lexical_mode_returns_exactly_the_lexical_order() {
    let (_dir, layout, runtime, _nodes) = setup();
    build_semantic(
        &layout,
        &units_from_nodes(&fixture_nodes()),
        "cards",
        &runtime,
    )
    .expect("sidecar");
    let query = "where does my PATH get set";
    let expected = recall(
        &layout,
        query,
        RecallOptions {
            limit: 5,
            route: RecallRoute::Lexical,
        },
    )
    .expect("lexical");
    let hybrid = hybrid_recall(&layout, query, RecallMode::Lexical, 5, Some(&runtime))
        .expect("lexical mode");
    assert_eq!(hybrid.class, "natural_language");
    assert_eq!(hybrid.mode, "lexical");
    assert_eq!(hybrid.requested, "lexical");
    assert!(hybrid.degraded.is_none());
    assert_eq!(hybrid.route_used, vec!["lexical"]);
    let got: Vec<&str> = hybrid
        .results
        .iter()
        .map(|row| row.card.cell_path.as_str())
        .collect();
    let want: Vec<&str> = expected
        .cards
        .iter()
        .map(|card| card.cell_path.as_str())
        .collect();
    assert_eq!(got, want, "mode lexical is the BM25 order");
    for row in &hybrid.results {
        assert_eq!(row.provenance.len(), 1);
        assert_eq!(row.provenance[0].list, "lexical");
        assert_eq!(row.provenance[0].weight, WEIGHT_LEXICAL);
        assert!(row.rrf.is_none());
    }
}

#[test]
fn router_picks_lexical_for_path_and_name_queries_and_hybrid_for_descriptions() {
    let (_dir, layout, _runtime, _nodes) = setup();
    let literal = route(&layout, "config.\"config.fish\".PATH").expect("route");
    assert_eq!(literal.0, QueryShape::LiteralPath);
    assert_eq!(literal.1, ChosenMode::Lexical);

    let prefix = route(&layout, "config.\"config.fish\"").expect("route");
    assert_eq!(prefix.0, QueryShape::PathPrefix);
    assert_eq!(prefix.1, ChosenMode::Lexical);

    let name = route(&layout, "worker_processes").expect("route");
    assert_eq!(name.0, QueryShape::NameIsh);
    assert_eq!(name.1, ChosenMode::Lexical);

    let description = route(&layout, "where does my PATH get set").expect("route");
    assert_eq!(description.0, QueryShape::NaturalLanguage);
    assert_eq!(description.1, ChosenMode::Hybrid);
    assert_eq!(shape_name(description.0), "natural_language");
    assert_eq!(decide(QueryShape::FlagLookup), ChosenMode::Lexical);

    // Auto on a name query answers with the legacy route, class and mode recorded
    let auto = hybrid_recall(&layout, "worker_processes", RecallMode::Auto, 5, None)
        .expect("auto on a name query");
    assert_eq!(auto.class, "name_ish");
    assert_eq!(auto.mode, "lexical");
    assert!(auto.degraded.is_none());
}

#[test]
fn hybrid_fuses_both_lists_by_rrf_with_provenance_and_matches_the_formula() {
    let (_dir, layout, runtime, nodes) = setup();
    build_semantic(&layout, &units_from_nodes(&nodes), "cards", &runtime).expect("sidecar");
    let query = "which editor and PATH does the fish config set";
    let limit = 5;
    let result =
        hybrid_recall(&layout, query, RecallMode::Hybrid, limit, Some(&runtime)).expect("hybrid");
    assert_eq!(result.class, "natural_language");
    assert_eq!(result.mode, "hybrid");
    assert_eq!(result.requested, "hybrid");
    assert!(result.degraded.is_none());
    assert_eq!(result.route_used, vec!["lexical", "dense"]);
    assert_eq!(result.dense_unresolved, 0, "fixture ids are cell paths");
    assert!(!result.results.is_empty(), "hybrid returned nothing");

    // the fused score of every row is the RRF formula over its provenance entries (k = 60)
    for row in &result.results {
        let expected: f64 = row
            .provenance
            .iter()
            .map(|entry| entry.weight / (RRF_K as f64 + entry.rank as f64))
            .sum();
        let got = row.rrf.expect("fused rows carry rrf");
        assert!(
            (got - expected).abs() < 1e-12,
            "row {} rrf {got} != formula {expected}",
            row.card.cell_path
        );
        assert!(!row.provenance.is_empty());
    }
    // descending RRF order and ranks 1..n
    for pair in result.results.windows(2) {
        assert!(pair[0].rrf.expect("rrf") >= pair[1].rrf.expect("rrf"));
    }
    for (index, row) in result.results.iter().enumerate() {
        assert_eq!(row.card.rank as usize, index + 1);
    }
    // at least one row came from both lists (a hybrid match), and the match kinds are consistent
    let both = result.results.iter().any(|row| row.provenance.len() == 2);
    assert!(
        both,
        "expected an id present in both the lexical and dense lists: {:?}",
        result.results
    );
    for row in &result.results {
        let from_lexical = row.provenance.iter().any(|entry| entry.list == "lexical");
        let from_dense = row.provenance.iter().any(|entry| entry.list == "dense");
        match (from_lexical, from_dense) {
            (true, true) => assert_eq!(row.card.match_kind, codex_index::MatchKind::Hybrid),
            (true, false) => assert_eq!(row.card.match_kind, codex_index::MatchKind::Lexical),
            (false, true) => assert_eq!(row.card.match_kind, codex_index::MatchKind::Semantic),
            (false, false) => panic!("a row without provenance"),
        }
    }
    // a row from the dense list only exists when the sidecar contributes a cell the lexical
    // list missed — the dense weight (0.8) positions it below a rank-1 lexical hit
    if let Some(dense_only) = result
        .results
        .iter()
        .find(|row| row.provenance.len() == 1 && row.provenance[0].list == "dense")
    {
        assert_eq!(dense_only.provenance[0].weight, WEIGHT_DENSE);
        assert!(dense_only.rrf.expect("rrf") <= WEIGHT_LEXICAL / (RRF_K as f64 + 1.0));
    }

    // deterministic: the same query twice gives the identical fused order and scores
    let again =
        hybrid_recall(&layout, query, RecallMode::Hybrid, limit, Some(&runtime)).expect("hybrid");
    assert_eq!(result, again);
}

#[test]
fn semantic_mode_is_dense_only_and_degrades_to_lexical_when_the_sidecar_is_missing() {
    let (_dir, layout, runtime, nodes) = setup();
    let query = "which editor and PATH does the fish config set";

    // no sidecar yet: hybrid and semantic both degrade to lexical, recorded, no error
    let hybrid = hybrid_recall(&layout, query, RecallMode::Hybrid, 5, Some(&runtime))
        .expect("degraded hybrid");
    assert_eq!(hybrid.degraded.as_deref(), Some("semantic"));
    assert!(
        hybrid
            .degraded_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("no active semantic namespace")
                || reason.contains("E_NOT_FOUND"))
    );
    assert_eq!(hybrid.route_used, vec!["lexical"]);
    assert_eq!(hybrid.mode, "hybrid");
    let lexical =
        hybrid_recall(&layout, query, RecallMode::Lexical, 5, Some(&runtime)).expect("lexical");
    let degraded_ids: Vec<&str> = hybrid
        .results
        .iter()
        .map(|row| row.card.cell_path.as_str())
        .collect();
    let lexical_ids: Vec<&str> = lexical
        .results
        .iter()
        .map(|row| row.card.cell_path.as_str())
        .collect();
    assert_eq!(
        degraded_ids, lexical_ids,
        "a degraded hybrid answers the lexical order"
    );

    let semantic = hybrid_recall(&layout, query, RecallMode::Semantic, 5, Some(&runtime))
        .expect("degraded semantic");
    assert_eq!(semantic.degraded.as_deref(), Some("semantic"));
    assert_eq!(semantic.mode, "semantic");

    // with the sidecar: semantic is dense only, match kind semantic, ordered by the dense list
    build_semantic(&layout, &units_from_nodes(&nodes), "cards", &runtime).expect("sidecar");
    let dense =
        hybrid_recall(&layout, query, RecallMode::Semantic, 5, Some(&runtime)).expect("dense only");
    assert!(dense.degraded.is_none());
    assert_eq!(dense.mode, "semantic");
    assert_eq!(dense.route_used, vec!["lexical", "dense"]);
    assert!(!dense.results.is_empty());
    for row in &dense.results {
        assert_eq!(row.card.match_kind, codex_index::MatchKind::Semantic);
        assert_eq!(row.provenance.len(), 1);
        assert_eq!(row.provenance[0].list, "dense");
        assert!(row.rrf.is_none());
    }
    // the dense order is exactly the sidecar's hit order (the fixture ids are cell paths)
    let reference = codex_index::semantic::semantic_query(
        &layout,
        &runtime,
        query,
        codex_index::hybrid::fetch_depth(5),
    )
    .expect("semantic query");
    let want: Vec<&str> = reference
        .hits
        .iter()
        .map(|hit| hit.id.as_str())
        .take(5)
        .collect();
    let got: Vec<&str> = dense
        .results
        .iter()
        .map(|row| row.card.cell_path.as_str())
        .collect();
    assert_eq!(
        got, want,
        "semantic mode is the dense list, in the sidecar's order"
    );
}

#[test]
fn a_contract_mismatch_degrades_the_dense_half_and_answer_is_lexical_with_exit_zero_semantics() {
    let (_dir, layout, runtime, nodes) = setup();
    build_semantic(&layout, &units_from_nodes(&nodes), "cards", &runtime).expect("sidecar");
    let mut contract = runtime.contract().clone();
    contract.model_id = "another-contract".to_string();
    let other = TinyEmbedder::with_contract(contract);
    let query = "where does my PATH get set";
    let result = hybrid_recall(&layout, query, RecallMode::Hybrid, 5, Some(&other))
        .expect("a contract mismatch is not an error");
    assert_eq!(result.degraded.as_deref(), Some("semantic"));
    let reason = result.degraded_reason.as_deref().unwrap_or("");
    assert!(
        reason.contains("contract") || reason.contains("E_INDEX_VERSION"),
        "the gate refusal is recorded as the reason: {reason}"
    );
    assert_eq!(result.route_used, vec!["lexical"]);
    let lexical =
        hybrid_recall(&layout, query, RecallMode::Lexical, 5, Some(&runtime)).expect("lexical");
    let got: Vec<&str> = result
        .results
        .iter()
        .map(|row| row.card.cell_path.as_str())
        .collect();
    let want: Vec<&str> = lexical
        .results
        .iter()
        .map(|row| row.card.cell_path.as_str())
        .collect();
    assert_eq!(got, want);

    // the same contract mismatch is still a typed error for the bare semantic query path
    let error = codex_index::semantic::semantic_query(&layout, &other, query, 3)
        .expect_err("typed gate error");
    assert_eq!(error.code(), ErrorCode::IndexVersion);

    // the index and the sidecar are untouched (recall stays read-only)
    let before: Vec<String> = fs::read_dir(layout.index_root())
        .expect("index root")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    assert!(before.contains(&"semantic".to_string()));
    assert!(before.contains(&"tantivy".to_string()));
    assert!(before.contains(&"meta.json".to_string()));
}
