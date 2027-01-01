//! T145 (ORD-179) — the cards-full card corpus as the semantic unit corpus: the lexical nodes
//! and the dense units share the card id, so the dense list resolves against the lexical index
//! (`dense_unresolved == 0`) and fusion sees the same ids in both lists.

use std::fs;

use codex_index::cards::{
    card_id, card_nodes, card_units, family_dir, load_cards_full, program_of,
};
use codex_index::hybrid::{RecallMode, hybrid_recall};
use codex_index::semantic::build_semantic;
use codex_index::{IndexLayout, build_index};
use codex_models::TinyEmbedder;

fn tiny_release(dir: &std::path::Path) -> std::path::PathBuf {
    let path = dir.join("card.description.jsonl");
    let rows = [
        (
            "arch-arm64-2026-12-26",
            "grep",
            "grep searches text for a regular expression and prints the matching lines.",
        ),
        (
            "debian-13-arm64-2026-12-26",
            "grep",
            "GNU grep searches text for a regular expression and prints the matching lines.",
        ),
        (
            "arch-arm64-2026-12-26",
            "df",
            "df reports free disk space per filesystem.",
        ),
    ];
    let mut out = String::new();
    for (snapshot, program, text) in rows {
        let record = serde_json::json!({
            "record_id": format!("ling:{snapshot}/prog:{program}/card.description/r1"),
            "snapshot": snapshot,
            "family": snapshot.split('-').next().unwrap_or(""),
            "subject": {"type": "program", "id": format!("prog:{program}"), "program": program},
            "text": text,
        });
        out.push_str(&record.to_string());
        out.push('\n');
    }
    fs::write(&path, out).expect("write release");
    path
}

#[test]
fn the_card_corpus_gives_one_id_to_the_lexical_and_dense_lists() {
    let dir = tempfile::tempdir().expect("tempdir");
    let release = tiny_release(dir.path());
    let docs = load_cards_full(&release).expect("load");
    assert_eq!(docs.len(), 3);
    assert_eq!(docs[0].id, card_id("arch-arm64-2026-12-26", "df"));
    assert_eq!(family_dir("arch-arm64-2026-12-26"), "arch-arm64");
    assert_eq!(program_of(&docs[0].id), "df");

    let layout = IndexLayout::at_cache_root(dir.path().join("cache"));
    let nodes = card_nodes(&docs);
    build_index(&layout, &nodes).expect("index build");
    let units = card_units(&docs);
    let tiny = TinyEmbedder::new();
    let stats = build_semantic(&layout, &units, "cards", &tiny).expect("sidecar build");
    assert!(stats.built, "{stats:?}");
    assert_eq!(stats.units, 3);
    assert_eq!(stats.unit_kind, "cards");

    // the lexical list of `grep regular expression`: both grep cards rank
    let lexical = hybrid_recall(
        &layout,
        "search text for a regular expression",
        RecallMode::Lexical,
        5,
        None,
    )
    .expect("lexical");
    assert!(
        lexical
            .results
            .iter()
            .any(|card| program_of(&card.card.cell_path) == "grep"),
        "BM25 finds grep: {:?}",
        lexical
            .results
            .iter()
            .map(|c| &c.card.cell_path)
            .collect::<Vec<_>>()
    );

    // hybrid: every dense id resolves against the card index (no unresolved ids), and the
    // fused list carries provenance from both lists for at least one card
    let hybrid = hybrid_recall(
        &layout,
        "search text for a regular expression",
        RecallMode::Hybrid,
        5,
        Some(&tiny),
    )
    .expect("hybrid");
    assert_eq!(hybrid.dense_unresolved, 0, "{hybrid:?}");
    assert_eq!(hybrid.route_used, vec!["lexical", "dense"]);
    assert!(
        hybrid.results.iter().any(|card| card.provenance.len() == 2),
        "a card comes from both lists: {:?}",
        hybrid
            .results
            .iter()
            .map(|c| (c.card.cell_path.clone(), c.provenance.len()))
            .collect::<Vec<_>>()
    );
}
