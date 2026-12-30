//! ORD-148 recall grant regression: scope and agent roots are applied before the limit cut,
//! so host-side ranking cannot starve an in-root card; no allowed match anywhere still denies.

use std::fs;
use std::path::{Path, PathBuf};

use codex_index::{ConfigFileSource, IndexLayout, NodeSource, build_index};
use codex_mcp::{Server, ServerOptions, Session, init_agent};
use serde_json::{Value, json};

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    cache: PathBuf,
    config_root: PathBuf,
    fish_dir: PathBuf,
    fish_config: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let cache = home.join("cache");
        let config_root = home.join(".config").join("codex");
        let fish_dir = home.join(".config").join("fish");
        fs::create_dir_all(&fish_dir).expect("fish dir");
        fs::create_dir_all(&config_root).expect("config root");
        let fish_config = fish_dir.join("config.fish");
        fs::write(&fish_config, "set -gx OTHER needle\n").expect("write fish config");

        let outside = home.join("outside");
        fs::create_dir_all(&outside).expect("outside dir");
        let mut files = vec![fish_config.clone()];
        for index in 0..10 {
            let path = outside.join(format!("needle_{index:02}.json"));
            fs::write(
                &path,
                format!(
                    "{{\"needle_{index:02}\": \"needle needle needle needle needle needle needle needle\"}}\n"
                ),
            )
            .expect("write outside json");
            files.push(path);
        }
        let nodes = ConfigFileSource::new(files).nodes();
        let layout = IndexLayout::at_cache_root(&cache);
        build_index(&layout, &nodes).expect("build index");
        Self {
            _dir: dir,
            home,
            cache,
            config_root,
            fish_dir,
            fish_config,
        }
    }

    fn server(&self) -> Server {
        Server::new(
            Session::for_home(&self.home, Some(self.cache.clone())),
            ServerOptions::default(),
        )
    }

    fn cell(&self) -> String {
        format!("config.\"{}\".OTHER", self.fish_config.display())
    }

    fn install_agent(&self, id: &str, roots: &[&Path]) -> String {
        init_agent(&self.config_root, &self.home, id).expect("init agent");
        let token_path = self.config_root.join("agents").join(format!("{id}.token"));
        let token = fs::read_to_string(&token_path)
            .expect("read token")
            .trim()
            .to_string();
        let roots_toml: Vec<String> = roots
            .iter()
            .map(|root| format!("\"{}\"", root.display()))
            .collect();
        let config_path = self.config_root.join("agents").join(format!("{id}.toml"));
        let body = format!(
            "id = \"{id}\"\ntoken_file = \"{}\"\nroots = [{}]\nwrite = false\nexec = {{ allow = [], max_output = \"1MB\", timeout_ms = 10000 }}\nnetwork = false\nconfirm = \"always\"\n",
            token_path.display(),
            roots_toml.join(", "),
        );
        fs::write(&config_path, body).expect("write agent config");
        token
    }
}

fn error_code(result: &codex_mcp::ToolResult) -> &str {
    result
        .structured
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("")
}

#[test]
fn recall_returns_in_root_card_after_more_than_limit_outside_cards_rank_above_it() {
    let fixture = Fixture::new();
    let server = fixture.server();
    let in_root = fixture.cell();

    // Unfiltered, the limit-8 window is filled by higher-ranked outside cards and excludes
    // the in-root card: this is the starvation condition from the CI failure.
    let unfiltered = server.call("recall", &json!({"intent": "needle", "limit": 8}));
    assert!(
        !unfiltered.is_error,
        "operator recall failed: {}",
        unfiltered.text
    );
    let operator_cards = unfiltered.structured["cards"]
        .as_array()
        .expect("operator cards");
    assert_eq!(operator_cards.len(), 8);
    assert!(
        !operator_cards
            .iter()
            .any(|card| card["cell_path"] == json!(in_root)),
        "fixture must rank >= limit outside cards above the in-root card: {operator_cards:?}"
    );

    let token = fixture.install_agent("hermes", &[&fixture.fish_dir]);
    let recalled = server.call_as(
        "recall",
        &json!({"intent": "needle", "limit": 8}),
        Some(&token),
    );
    assert!(
        !recalled.is_error,
        "in-root recall must not be starved by outside cards: {}",
        recalled.text
    );
    let cards = recalled.structured["cards"].as_array().expect("cards");
    assert!(
        cards.iter().any(|card| card["cell_path"] == json!(in_root)),
        "recall must return the in-root card {in_root}: {cards:?}"
    );
    assert!(
        cards.iter().all(|card| card["cell_path"] == json!(in_root)),
        "every returned card must be inside the agent roots: {cards:?}"
    );
    assert!(
        recalled.structured["total"]
            .as_u64()
            .is_some_and(|total| total >= 1),
        "allowed total should count the in-root match: {}",
        recalled.structured
    );
    assert_eq!(cards[0]["rank"], json!(1));
}

#[test]
fn roots_scope_with_zero_matches_anywhere_still_denies() {
    let fixture = Fixture::new();
    let empty_root = fixture.home.join("empty-root");
    fs::create_dir_all(&empty_root).expect("empty root");
    let token = fixture.install_agent("noroots", &[&empty_root]);
    let server = fixture.server();
    let fish_scope = format!("config.\"{}\"", fixture.fish_config.display());

    for args in [
        json!({"intent": "needle", "limit": 8}),
        json!({"intent": "needle", "limit": 8, "scope": fish_scope}),
    ] {
        let result = server.call_as("recall", &args, Some(&token));
        assert!(
            result.is_error,
            "roots with zero matches must deny: {}",
            result.text
        );
        assert_eq!(error_code(&result), "E_GRANT_DENIED", "{}", result.text);
        assert!(
            result
                .text
                .contains("no recall result for `needle` is inside the agent roots"),
            "{}",
            result.text
        );
    }

    // A genuinely absent intent is still an empty result, not a grant denial.
    let none = server.call_as(
        "recall",
        &json!({"intent": "zzzz_absent_xyz", "limit": 8}),
        Some(&token),
    );
    assert!(
        !none.is_error,
        "no index match should be empty, not denied: {}",
        none.text
    );
    assert!(
        none.structured["cards"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
}
