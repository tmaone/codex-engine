//! T144 (ORD-174) — hybrid recall through the CLI: the router's `class`/`mode`, `--mode
//! lexical|hybrid|semantic`, RRF provenance in the JSON object, the degraded dense half, and the
//! read-only guarantee.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

const QUERY: &str = "where does my PATH get set";

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    cache: PathBuf,
    config_home: PathBuf,
    bin_dir: PathBuf,
    data: PathBuf,
    fish_config: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let cache = dir.path().join("cache");
        let config_home = dir.path().join("codex-config");
        let bin_dir = dir.path().join("bin");
        let data = dir.path().join("data");
        let fish_dir = home.join(".config").join("fish");
        fs::create_dir_all(&fish_dir).expect("fish dirs");
        fs::create_dir_all(&config_home).expect("config home");
        fs::create_dir_all(&bin_dir).expect("bin dir");
        fs::create_dir_all(&data).expect("data dir");
        let fish_config = fish_dir.join("config.fish");
        let body = "set -gx PATH /usr/local/bin /usr/bin\n\
                    set -gx EDITOR vim\n\
                    set -gx LANG en_US.UTF-8\n\
                    set -gx WORKER_PROCESSES 4\n";
        fs::write(&fish_config, body).expect("write config.fish");
        write_executable(&bin_dir.join("git"));
        let fixture = Self {
            _dir: dir,
            home,
            cache,
            config_home,
            bin_dir,
            data,
            fish_config,
        };
        fixture.write_cards();
        fixture
    }

    fn config_cell(&self, key: &str) -> String {
        format!("config.\"{}\".{key}", self.fish_config.display())
    }

    /// Cards whose `card_id` is a cell path the graph index holds, so the dense list and the
    /// lexical list share ids (the sidecar built from `data/cards`).
    fn write_cards(&self) {
        let snapshot = self.data.join("cards/snap-1");
        let cards: [(&str, &str, &str); 4] = [
            (
                "PATH",
                "PATH search path in the fish config",
                "PATH search path in the fish config. Also exported.",
            ),
            (
                "EDITOR",
                "EDITOR default editor in the fish config",
                "EDITOR default editor in the fish config. Used by git.",
            ),
            (
                "LANG",
                "LANG locale in the fish config",
                "LANG locale in the fish config. UTF-8.",
            ),
            (
                "WORKER_PROCESSES",
                "WORKER_PROCESSES worker count",
                "WORKER_PROCESSES worker count for the fish config.",
            ),
        ];
        for (key, name, synopsis) in cards {
            let dir = snapshot.join(key);
            fs::create_dir_all(&dir).expect("card dir");
            let card = serde_json::json!({
                "card_id": self.config_cell(key),
                "program": {"value": {"name": name}},
                "synopsis": {"value": {"text": synopsis}},
            });
            fs::write(
                dir.join("card.json"),
                serde_json::to_string(&card).expect("json"),
            )
            .expect("write card");
        }
        fs::write(
            self.data.join("cards/_manifest.json"),
            r#"{"snapshots":["snap-1"]}"#,
        )
        .expect("manifest");
    }

    fn codex(&self, args: &[&str]) -> Output {
        self.codex_with(args, true)
    }

    /// The ONNX embedder path (no `CODEX_EMBED_TINY`): in this temp HOME no model file exists.
    fn codex_no_tiny(&self, args: &[&str]) -> Output {
        self.codex_with(args, false)
    }

    fn codex_with(&self, args: &[&str], tiny: bool) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
        command
            .args(args)
            .env_clear()
            .env("PATH", &self.bin_dir)
            .env("HOME", &self.home)
            .env("CODEX_CACHE_DIR", &self.cache)
            .env("CODEX_CONFIG_HOME", &self.config_home)
            .env("CODEX_SEMANTIC_UNITS_DIR", &self.data)
            .env("NO_COLOR", "1")
            .stdin(std::process::Stdio::null());
        if tiny {
            command.env("CODEX_EMBED_TINY", "1");
        }
        command.output().expect("run codex")
    }

    fn ok(&self, args: &[&str]) -> String {
        let output = self.codex(args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "codex {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).to_string()
    }

    fn rebuild(&self) {
        let out = self.ok(&["graph", "index", "rebuild", "--json"]);
        let value: Value = serde_json::from_str(out.trim()).expect("rebuild json");
        assert!(value["nodes"].as_u64().unwrap_or(0) > 0, "{value}");
    }

    fn build_sidecar(&self) -> Value {
        let out = self.ok(&[
            "graph",
            "index",
            "semantic-build",
            "--units",
            "cards",
            "--tiny",
            "--json",
        ]);
        let value: Value = serde_json::from_str(out.trim()).expect("sidecar json");
        assert_eq!(value["built"], true, "{value}");
        value
    }
}

fn write_executable(path: &Path) {
    fs::write(path, "#!/bin/sh\nexit 0\n").expect("write bin");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod bin");
    }
}

fn parse_object(stdout: &str) -> Value {
    assert_eq!(
        stdout.lines().count(),
        1,
        "one JSON object on stdout: {stdout}"
    );
    let value: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|error| {
        panic!("not json: {error}: {stdout}");
    });
    assert!(value.is_object(), "{value}");
    value
}

fn paths_of(value: &Value) -> Vec<String> {
    value["results"]
        .as_array()
        .expect("results array")
        .iter()
        .map(|row| row["cell_path"].as_str().expect("cell_path").to_string())
        .collect()
}

#[test]
fn a_description_query_routes_to_hybrid_and_mode_auto_reports_class_mode_and_provenance() {
    let fixture = Fixture::new();
    fixture.rebuild();
    let sidecar = fixture.build_sidecar();
    let contract_hash = sidecar["contract_hash"].as_str().expect("hash");
    assert_eq!(contract_hash.len(), 64);

    // without --mode the router still sends a description query to the hybrid tier, but the
    // legacy `--json` shape (the §25.1 cards array) is unchanged
    let legacy = fixture.ok(&["graph", "recall", QUERY, "--limit", "5", "--json"]);
    let array: Value = serde_json::from_str(legacy.trim()).expect("legacy array");
    let cards = array.as_array().expect("cards array");
    assert!(!cards.is_empty() && cards.len() <= 5, "{legacy}");

    // with --mode auto the response object carries class, mode, degraded (absent) and provenance
    let out = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "auto", "--json",
    ]);
    let value = parse_object(&out);
    assert_eq!(value["class"], "natural_language");
    assert_eq!(value["mode"], "hybrid");
    assert_eq!(value["requested"], "auto");
    assert!(
        value.get("degraded").is_none(),
        "not degraded with the sidecar: {value}"
    );
    assert_eq!(value["route_used"], serde_json::json!(["lexical", "dense"]));
    let results = value["results"].as_array().expect("results");
    assert!(!results.is_empty(), "{value}");
    let mut previous = f64::INFINITY;
    for (index, row) in results.iter().enumerate() {
        assert_eq!(row["rank"], index + 1);
        let provenance = row["provenance"].as_array().expect("provenance");
        assert!(!provenance.is_empty());
        // the rrf score is the formula over the provenance entries (k = 60)
        let expected: f64 = provenance
            .iter()
            .map(|entry| {
                let weight = entry["weight"].as_f64().expect("weight");
                let rank = entry["rank"].as_f64().expect("rank");
                weight / (60.0 + rank)
            })
            .sum();
        let got = row["rrf"].as_f64().expect("rrf");
        assert!((got - expected).abs() < 1e-12, "{row}");
        assert!(got <= previous, "rrf descending: {row}");
        previous = got;
        let match_kind = row["match"].as_str().expect("match");
        assert!(
            matches!(match_kind, "hybrid" | "lexical" | "semantic"),
            "match kind: {match_kind}"
        );
        let lists: Vec<&str> = provenance
            .iter()
            .map(|entry| entry["list"].as_str().expect("list"))
            .collect();
        match (lists.contains(&"lexical"), lists.contains(&"dense")) {
            (true, true) => assert_eq!(match_kind, "hybrid", "{row}"),
            (true, false) => assert_eq!(match_kind, "lexical", "{row}"),
            (false, true) => assert_eq!(match_kind, "semantic", "{row}"),
            (false, false) => panic!("no provenance: {row}"),
        }
    }
    // at least one fused row came from both lists
    assert!(
        results.iter().any(|row| row["match"] == "hybrid"),
        "expected a fused row in both lists: {value}"
    );

    // deterministic: the same call twice gives the same object
    let again = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "auto", "--json",
    ]);
    assert_eq!(out, again);
    // `--mode hybrid` is the same answer under the explicit mode name
    let hybrid = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "hybrid", "--json",
    ]);
    let hybrid_value = parse_object(&hybrid);
    assert_eq!(hybrid_value["requested"], "hybrid");
    assert_eq!(hybrid_value["results"], value["results"]);
}

#[test]
fn path_and_name_queries_stay_lexical_and_carry_their_class_and_mode_in_json() {
    let fixture = Fixture::new();
    fixture.rebuild();

    // the legacy shape is unchanged: without --mode, a path query prints the §25.1 cards array
    let cell = fixture.config_cell("PATH");
    let legacy = fixture.ok(&["graph", "recall", &cell, "--json"]);
    let array: Value = serde_json::from_str(legacy.trim()).expect("legacy array");
    assert!(
        array.is_array(),
        "legacy --json is the cards array: {legacy}"
    );

    // with --mode auto the router's decision is reported: literal_path -> lexical
    let out = fixture.ok(&["graph", "recall", &cell, "--mode", "auto", "--json"]);
    let value = parse_object(&out);
    assert_eq!(value["class"], "literal_path");
    assert_eq!(value["mode"], "lexical");
    assert_eq!(value["requested"], "auto");
    assert_eq!(value["route_used"], serde_json::json!(["recall"]));
    let results = value["results"].as_array().expect("results");
    assert_eq!(results[0]["cell_path"], cell.as_str());
    assert_eq!(results[0]["provenance"][0]["list"], "recall");

    // a name-ish query selects lexical too
    let name = fixture.ok(&[
        "graph",
        "recall",
        "worker_processes",
        "--mode",
        "auto",
        "--json",
    ]);
    let value = parse_object(&name);
    assert_eq!(value["class"], "name_ish");
    assert_eq!(value["mode"], "lexical");
    assert!(!paths_of(&value).is_empty());

    // and a description query selects hybrid
    let description = fixture.ok(&["graph", "recall", QUERY, "--mode", "auto", "--json"]);
    let value = parse_object(&description);
    assert_eq!(value["class"], "natural_language");
    assert_eq!(value["mode"], "hybrid");
}

#[test]
fn lexical_mode_is_exactly_the_lexical_order_in_json_and_text() {
    let fixture = Fixture::new();
    fixture.rebuild();

    let mode_json = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "lexical", "--json",
    ]);
    let value = parse_object(&mode_json);
    assert_eq!(value["class"], "natural_language");
    assert_eq!(value["mode"], "lexical");
    assert_eq!(value["requested"], "lexical");
    assert!(value.get("degraded").is_none());
    assert_eq!(value["route_used"], serde_json::json!(["lexical"]));
    let got = paths_of(&value);

    let legacy_json = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--route", "lexical", "--json",
    ]);
    let array: Value = serde_json::from_str(legacy_json.trim()).expect("legacy array");
    let want: Vec<String> = array
        .as_array()
        .expect("array")
        .iter()
        .map(|card| card["cell_path"].as_str().expect("cell_path").to_string())
        .collect();
    assert_eq!(got, want, "--mode lexical is exactly the BM25 order");

    // text: the table is byte-identical to the legacy lexical table
    let mode_text = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "lexical",
    ]);
    let legacy_text = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--route", "lexical",
    ]);
    assert_eq!(mode_text, legacy_text);
    assert!(mode_text.starts_with("#  match"), "{mode_text}");
}

#[test]
fn semantic_mode_queries_dense_only_with_the_sidecar_and_degrades_without_it() {
    let fixture = Fixture::new();
    fixture.rebuild();

    // no sidecar, no model: semantic degrades to lexical, recorded, exit 0
    let degraded = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "semantic", "--json",
    ]);
    let value = parse_object(&degraded);
    assert_eq!(value["mode"], "semantic");
    assert_eq!(value["requested"], "semantic");
    assert_eq!(value["degraded"], "semantic");
    assert!(
        value["degraded_reason"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty())
    );
    assert_eq!(value["route_used"], serde_json::json!(["lexical"]));
    let lexical = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "lexical", "--json",
    ]);
    assert_eq!(paths_of(&value), paths_of(&parse_object(&lexical)));

    // with the sidecar: dense only
    fixture.build_sidecar();
    let dense = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "semantic", "--json",
    ]);
    let value = parse_object(&dense);
    assert_eq!(value["mode"], "semantic");
    assert!(value.get("degraded").is_none(), "{value}");
    assert_eq!(value["route_used"], serde_json::json!(["lexical", "dense"]));
    let results = value["results"].as_array().expect("results");
    assert!(!results.is_empty());
    for row in results {
        assert_eq!(row["match"], "semantic");
        assert_eq!(row["provenance"].as_array().expect("provenance").len(), 1);
        assert_eq!(row["provenance"][0]["list"], "dense");
        assert!(row.get("rrf").is_none(), "dense-only rows carry no rrf");
    }
}

#[test]
fn the_dense_half_degrades_without_the_embedder_and_hybrid_answers_lexical() {
    let fixture = Fixture::new();
    fixture.rebuild();
    // a sidecar built with --tiny exists, but without CODEX_EMBED_TINY the CLI resolves the ONNX
    // embedder, which is absent in this temp HOME: degraded, lexical answer, exit 0
    fixture.build_sidecar();
    let out = fixture.codex_no_tiny(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "hybrid", "--json",
    ]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let value = parse_object(&String::from_utf8_lossy(&out.stdout));
    assert_eq!(value["mode"], "hybrid");
    assert_eq!(value["degraded"], "semantic");
    assert!(
        value["degraded_reason"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty())
    );
    assert_eq!(value["route_used"], serde_json::json!(["lexical"]));
    let lexical = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "lexical", "--json",
    ]);
    assert_eq!(paths_of(&value), paths_of(&parse_object(&lexical)));

    // text mode: the table plus one `degraded: semantic` line on stderr
    let text =
        fixture.codex_no_tiny(&["graph", "recall", QUERY, "--limit", "5", "--mode", "hybrid"]);
    assert_eq!(text.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&text.stderr);
    assert!(stderr.contains("degraded: semantic"), "{stderr}");
    let stdout = String::from_utf8_lossy(&text.stdout);
    let lexical_text = fixture.ok(&[
        "graph", "recall", QUERY, "--limit", "5", "--mode", "lexical",
    ]);
    assert_eq!(
        stdout, lexical_text,
        "a degraded hybrid prints the lexical table"
    );
}

#[test]
fn hybrid_recall_is_read_only() {
    let fixture = Fixture::new();
    fixture.rebuild();
    fixture.build_sidecar();

    fn walk(root: &Path) -> Vec<(PathBuf, u64)> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    let len = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
                    out.push((path, len));
                }
            }
        }
        out.sort();
        out
    }

    let cache_before = walk(&fixture.cache);
    let home_before = walk(&fixture.home);
    let _ = fixture.ok(&["graph", "recall", QUERY, "--mode", "hybrid", "--json"]);
    let _ = fixture.ok(&["graph", "recall", QUERY, "--mode", "semantic", "--json"]);
    let _ = fixture.ok(&["graph", "recall", QUERY, "--mode", "lexical", "--json"]);
    assert_eq!(cache_before, walk(&fixture.cache), "the cache is untouched");
    assert_eq!(
        home_before,
        walk(&fixture.home),
        "no state or graph file is written"
    );
}
