//! ORD-146/T151: offline text search over the store, pkg.default.

use codex_pkg::record::{CatalogueRecord, Manager};
use codex_pkg::search::{
    CATEGORY_TAG_WEIGHT, DefaultManager, DefaultManagerCell, NAME_EXACT_WEIGHT, SearchRequest,
    normalise_fit_scores, search, text_match_score, tokenise_query,
};
use codex_pkg::store::Store;

fn record(name: &str, version: &str, summary: &str, desc: Option<&str>) -> CatalogueRecord {
    let mut record = CatalogueRecord::new(name, version, summary);
    record.description = desc.map(str::to_string);
    record
}

fn brew_record(name: &str, version: &str, summary: &str, desc: Option<&str>) -> CatalogueRecord {
    record(name, version, summary, desc)
}

#[test]
fn tokenise_query_splits_and_drops_stop_words() {
    let tokens = tokenise_query("the quick brown fox");
    assert_eq!(tokens, vec!["quick", "brown", "fox"]);
    let tokens = tokenise_query("install and configure");
    assert_eq!(tokens, vec!["install", "configure"]);
    let tokens = tokenise_query("pkg search for docker compose");
    assert_eq!(tokens, vec!["pkg", "search", "docker", "compose"]);
    let tokens = tokenise_query("   ");
    assert!(tokens.is_empty());
}

#[test]
fn text_match_score_name_exact_is_highest() {
    let rec = record("nginx", "1.0", "web server", Some("nginx is a web server"));
    let score = text_match_score(&rec, &["nginx".to_string()]);
    assert!(score >= NAME_EXACT_WEIGHT);
}

#[test]
fn text_match_score_name_prefix_beats_contains() {
    let rec = record("nginx-extras", "1.0", "web server", None);
    let prefix_score = text_match_score(&rec, &["nginx".to_string()]);
    let rec2 = record("my-nginx", "1.0", "web server", None);
    let contains_score = text_match_score(&rec2, &["nginx".to_string()]);
    assert!(prefix_score > contains_score);
}

#[test]
fn text_match_score_categories_and_tags_count() {
    let mut rec = record("tool", "1.0", "a tool", None);
    rec.categories = vec!["web".to_string()];
    rec.tags = vec!["server".to_string()];
    let score = text_match_score(&rec, &["web".to_string()]);
    assert!(score >= CATEGORY_TAG_WEIGHT);
}

#[test]
fn normalise_fit_scores_scales_to_one() {
    let mut scores = vec![1.0, 2.0, 3.0];
    normalise_fit_scores(&mut scores);
    assert_eq!(scores[2], 1.0);
    assert_eq!(scores[1], 2.0 / 3.0);
    assert_eq!(scores[0], 1.0 / 3.0);
    let mut empty = vec![];
    normalise_fit_scores(&mut empty);
    assert!(empty.is_empty());
}

#[test]
fn search_finds_packages_by_name_summary_and_description() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let rec1 = brew_record(
        "nginx",
        "1.24.0",
        "HTTP server",
        Some("nginx is a web server"),
    );
    let rec2 = brew_record(
        "redis",
        "7.2.0",
        "in-memory store",
        Some("redis is a key-value store"),
    );
    let rec3 = brew_record("postgres", "16.0", "database", Some("PostgreSQL database"));
    store
        .write_manager(&codex_pkg::ManagerStore::new(
            Manager::Brew,
            None,
            "seed",
            vec![rec1, rec2, rec3],
        ))
        .expect("write");

    let request = SearchRequest {
        query: "web server".to_string(),
        manager: Some(Manager::Brew),
        limit: Some(10),
    };
    let response = search(&store, &request).expect("search");
    assert!(response.total_hits >= 1);
    assert_eq!(response.searched_managers, vec!["brew"]);
    // nginx should be ranked highest (exact name match for "server" in summary)
    assert_eq!(response.candidates[0].name, "nginx");
}

#[test]
fn search_respects_manager_filter() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let brew_rec = brew_record("nginx", "1.0", "web server", None);
    let nix_rec = brew_record("nginx", "1.0", "web server", None);
    store
        .write_manager(&codex_pkg::ManagerStore::new(
            Manager::Brew,
            None,
            "seed",
            vec![brew_rec],
        ))
        .expect("write brew");
    store
        .write_manager(&codex_pkg::ManagerStore::new(
            Manager::Nix,
            None,
            "seed",
            vec![nix_rec],
        ))
        .expect("write nix");

    let request = SearchRequest {
        query: "nginx".to_string(),
        manager: Some(Manager::Brew),
        limit: Some(10),
    };
    let response = search(&store, &request).expect("search");
    assert_eq!(response.searched_managers, vec!["brew"]);
    assert!(response.candidates.iter().all(|c| c.manager == "brew"));
}

#[test]
fn search_respects_limit() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let mut records = Vec::new();
    for i in 0..15 {
        let rec = brew_record(&format!("tool{i}"), "1.0", "tool", None);
        records.push(rec);
    }
    store
        .write_manager(&codex_pkg::ManagerStore::new(
            Manager::Brew,
            None,
            "seed",
            records,
        ))
        .expect("write");

    let request = SearchRequest {
        query: "tool".to_string(),
        manager: Some(Manager::Brew),
        limit: Some(5),
    };
    let response = search(&store, &request).expect("search");
    assert_eq!(response.candidates.len(), 5);
    assert_eq!(response.total_hits, 15);
}

#[test]
fn search_empty_query_is_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let request = SearchRequest {
        query: "the and".to_string(), // all stop words
        manager: Some(Manager::Brew),
        limit: Some(10),
    };
    let result = search(&store, &request);
    assert!(result.is_err());
}

#[test]
fn search_results_include_explanation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let rec = brew_record("nginx", "1.0", "web server", None);
    store
        .write_manager(&codex_pkg::ManagerStore::new(
            Manager::Brew,
            None,
            "seed",
            vec![rec],
        ))
        .expect("write");

    let request = SearchRequest {
        query: "nginx".to_string(),
        manager: Some(Manager::Brew),
        limit: Some(10),
    };
    let response = search(&store, &request).expect("search");
    assert_eq!(response.candidates.len(), 1);
    let cand = &response.candidates[0];
    assert!(!cand.explanation.is_empty());
    assert!(cand.explanation.contains("fit="));
}

#[test]
fn default_manager_matches_the_platform() {
    let default = DefaultManager::detect();
    if cfg!(target_os = "macos") {
        assert_eq!(default, DefaultManager::Brew);
    } else if cfg!(target_os = "linux") {
        assert!(
            matches!(
                default,
                DefaultManager::Apt
                    | DefaultManager::Arch
                    | DefaultManager::Alpine
                    | DefaultManager::Nix
            ),
            "linux default must be a linux manager, got {default:?}"
        );
    }
}

#[test]
fn default_manager_cell_shows_availability() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let cell = DefaultManagerCell::from_store(&store);
    // The cell reports whatever the platform detects; availability follows the store's
    // catalogues (the seed carries brew records, so the field is the manager's own state).
    assert_eq!(
        cell.manager,
        DefaultManager::detect().as_manager().to_string()
    );
    assert!(!cell.label.is_empty());
    let has_catalogue = store
        .catalogue(DefaultManager::detect().as_manager())
        .is_ok();
    assert_eq!(cell.available, has_catalogue);
}

#[test]
fn capability_candidates_via_search_response_shape() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = Store::at(dir.path());
    let request = SearchRequest {
        query: "fclones".to_string(),
        manager: Some(Manager::Brew),
        limit: Some(10),
    };
    let response = search(&store, &request).expect("search");
    assert!(!response.candidates.is_empty());
    let cand = &response.candidates[0];
    assert_eq!(cand.name, "fclones");
    assert!(!cand.weights_used.is_empty());
    assert!(!cand.missing.is_empty());
    assert!(!cand.pros.is_empty());
    assert!(!cand.cons.is_empty());
    // fit should be 1.0 for exact name match
    assert_eq!(
        cand.components
            .iter()
            .find(|c| c.input == "fit")
            .unwrap()
            .raw,
        Some(1.0)
    );
}
