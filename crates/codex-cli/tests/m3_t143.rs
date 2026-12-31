//! T143 (ORD-173) — the semantic sidecar through the CLI: `codex graph index semantic-build`,
//! `semantic-status`, `semantic-rollback`, the JSON objects, the degraded embedder leaving the
//! lexical index and `graph recall` intact, and the real `OrtEmbedder` build when the model file
//! resolves.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use tempfile::TempDir;

struct Fixture {
    _dir: TempDir,
    home: PathBuf,
    cache: PathBuf,
    data: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let cache = home.join("cache");
        let data = home.join("data");
        fs::create_dir_all(&cache).expect("cache");
        fs::create_dir_all(&data).expect("data");
        let fixture = Self {
            _dir: dir,
            home,
            cache,
            data,
        };
        fixture.write_cards(5);
        fixture.write_programs(3);
        fixture
    }

    fn write_cards(&self, count: usize) {
        let snapshot = self.data.join("cards/snap-1");
        fs::create_dir_all(&snapshot).expect("cards dir");
        let names: Vec<String> = (0..count).map(|index| format!("card{index:03}")).collect();
        for (index, name) in names.iter().enumerate() {
            let dir = snapshot.join(name);
            fs::create_dir_all(&dir).expect("card dir");
            let card = serde_json::json!({
                "card_id": format!("snap-1/{name}"),
                "program": {"value": {"name": name}},
                "synopsis": {"value": {"text": format!(
                    "Tool {index} that processes records of kind {}. Second sentence ignored.",
                    index * 3
                )}},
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

    fn write_programs(&self, count: usize) {
        let programs = self.data.join("programs/psnap");
        fs::create_dir_all(&programs).expect("programs dir");
        let mut lines = String::new();
        for index in 0..count {
            let name = format!("prog{index:02}");
            let record = serde_json::json!({
                "name": name,
                "class": "user-facing",
                "owner": name,
                "real_path": format!("/usr/bin/{name}"),
            });
            lines.push_str(&serde_json::to_string(&record).expect("json"));
            lines.push('\n');
        }
        fs::write(programs.join("programs.jsonl"), lines).expect("jsonl");
        fs::write(
            self.data.join("programs/_index.json"),
            r#"{"snapshots":[{"snapshot":"psnap"}]}"#,
        )
        .expect("index");
    }

    fn command(&self, args: &[&str], extra: &[(&str, &str)]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
        command
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.home)
            .env("CODEX_CACHE_DIR", &self.cache)
            .env("CODEX_CONFIG_HOME", self.home.join("config"))
            .env("CODEX_STATE_DIR", self.home.join("state"))
            .env("CODEX_SEMANTIC_UNITS_DIR", &self.data)
            .env("NO_COLOR", "1")
            .stdin(std::process::Stdio::null());
        for (key, value) in extra {
            command.env(key, value);
        }
        command
    }

    fn run(&self, args: &[&str]) -> (bool, String, String) {
        self.run_with(args, &[])
    }

    fn run_with(&self, args: &[&str], extra: &[(&str, &str)]) -> (bool, String, String) {
        let output = self.command(args, extra).output().expect("run codex");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    }

    fn ok(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(ok, "{args:?} failed: {out}{err}");
        out
    }
}

fn json(stdout: &str) -> Value {
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("not json: {error}: {stdout}"))
}

#[test]
fn semantic_build_and_status_report_one_json_object() {
    let fixture = Fixture::new();
    let built = fixture.ok(&[
        "graph",
        "index",
        "semantic-build",
        "--units",
        "cards",
        "--tiny",
        "--json",
    ]);
    assert_eq!(built.lines().count(), 1, "one object: {built}");
    let value = json(&built);
    assert_eq!(value["built"], true);
    assert_eq!(value["units"], 5);
    assert_eq!(value["unit_kind"], "cards");
    assert_eq!(value["count"], 5);
    assert_eq!(value["eval_self_recall_at_1"], "5/5");
    assert!(value["ms_per_unit"].is_number(), "{value}");
    assert!(value["total_ms"].is_number(), "{value}");
    assert_eq!(value["degraded"], Value::Null);
    let contract_hash = value["contract_hash"].as_str().expect("contract hash");
    assert_eq!(contract_hash.len(), 64);
    assert_eq!(value["namespace"], contract_hash);
    assert_eq!(value["bytes"], 20 + 5 * 432);
    assert_eq!(value["previous"], Value::Null);

    // the sidecar is on disk under the contract namespace
    let namespace_dir = fixture.cache.join("index/semantic").join(contract_hash);
    assert!(namespace_dir.join("vectors.bin").is_file());
    assert!(namespace_dir.join("vectors.meta.json").is_file());
    let meta: Value = serde_json::from_str(
        &fs::read_to_string(namespace_dir.join("vectors.meta.json")).expect("meta"),
    )
    .expect("meta json");
    assert_eq!(meta["contract_hash"], contract_hash);
    assert_eq!(meta["sign_bytes"], 48);
    assert_eq!(meta["int8_bytes"], 384);
    assert_eq!(meta["ids"][0], "snap-1/card000");
    assert_eq!(meta["contract"]["model_id"], "tiny-hash-384");
    assert!(meta["source_digest"].as_str().expect("digest").len() == 64);
    assert_eq!(
        fs::read(namespace_dir.join("vectors.bin"))
            .expect("vectors")
            .len(),
        20 + 5 * 432
    );

    // status --json: the same counts, the gate ready, no previous
    let status = fixture.ok(&["graph", "index", "semantic-status", "--tiny", "--json"]);
    assert_eq!(status.lines().count(), 1);
    let value = json(&status);
    assert_eq!(value["status"], "ready");
    assert_eq!(value["active"], contract_hash);
    assert_eq!(value["namespace"], contract_hash);
    assert_eq!(value["contract_hash"], contract_hash);
    assert_eq!(value["count"], 5);
    assert_eq!(value["unit_kind"], "cards");
    assert_eq!(value["schema_version"], 2);
    assert_eq!(value["format_version"], 1);
    assert_eq!(value["contract_matches"], true);
    assert_eq!(value["schema_matches"], true);
    assert_eq!(value["previous"], Value::Null);
    assert_eq!(value["bytes"], 20 + 5 * 432);
    assert_eq!(value["eval_self_recall_at_1"], "5/5");
    assert_eq!(value["query_contract_hash"], contract_hash);
    assert_eq!(value["channel_dims"]["sign_bytes"], 48);
    assert_eq!(value["channel_dims"]["int8_bytes"], 384);

    // the text forms say the same thing
    let text = fixture.ok(&["graph", "index", "semantic-status", "--tiny"]);
    assert!(text.contains("units: 5 (cards)"), "{text}");
    assert!(text.contains(contract_hash), "{text}");
    assert!(text.contains("gate: ready"), "{text}");
    let rebuild = fixture.ok(&[
        "graph",
        "index",
        "semantic-build",
        "--units",
        "cards",
        "--tiny",
    ]);
    assert!(rebuild.contains("units: 5 (cards)"), "{rebuild}");
    assert!(rebuild.contains("eval: self-recall@1 5/5"), "{rebuild}");
    assert!(rebuild.contains("namespace: "), "{rebuild}");
}

#[test]
fn unit_selection_limit_and_rebuild_report_the_right_counts() {
    let fixture = Fixture::new();
    let programs = json(&fixture.ok(&[
        "graph",
        "index",
        "semantic-build",
        "--units",
        "programs",
        "--tiny",
        "--json",
    ]));
    assert_eq!(programs["units"], 3);
    assert_eq!(programs["unit_kind"], "programs");
    assert_eq!(programs["count"], 3);

    let all = json(&fixture.ok(&[
        "graph",
        "index",
        "semantic-build",
        "--units",
        "all",
        "--limit",
        "4",
        "--tiny",
        "--json",
    ]));
    assert_eq!(all["units"], 4);
    assert_eq!(all["unit_kind"], "all");
    // the same contract was already active: the old build is kept aside and named as previous
    assert!(all["previous"].as_str().is_some(), "{all}");
    let superseded = all["previous"].as_str().expect("previous");
    assert!(superseded.starts_with(all["contract_hash"].as_str().expect("hash")));
    assert!(
        fixture
            .cache
            .join("index/semantic")
            .join(superseded)
            .join("vectors.bin")
            .is_file(),
        "the superseded namespace stays readable"
    );
    // a bad --units value is a typed validation error
    let (ok, _out, err) = fixture.run(&[
        "graph",
        "index",
        "semantic-build",
        "--units",
        "knobs",
        "--tiny",
    ]);
    assert!(!ok);
    assert!(err.contains("E_VALIDATION"), "{err}");
    assert!(
        err.contains("--units must be cards, programs or all"),
        "{err}"
    );
}

#[test]
fn semantic_rollback_points_the_ref_back_and_status_follows() {
    let fixture = Fixture::new();
    let first = json(&fixture.ok(&[
        "graph",
        "index",
        "semantic-build",
        "--units",
        "cards",
        "--tiny",
        "--json",
    ]));
    let hash = first["contract_hash"].as_str().expect("hash").to_string();
    // nothing to roll back to yet
    let (ok, _out, err) = fixture.run(&["graph", "index", "semantic-rollback"]);
    assert!(
        !ok,
        "a rollback with no previous namespace must fail: {err}"
    );

    let second = json(&fixture.ok(&[
        "graph",
        "index",
        "semantic-build",
        "--units",
        "programs",
        "--tiny",
        "--json",
    ]));
    assert_eq!(second["contract_hash"], hash);
    let aside = second["previous"].as_str().expect("previous").to_string();
    assert_ne!(aside, hash);

    let rolled = fixture.ok(&["graph", "index", "semantic-rollback", "--json"]);
    let value = json(&rolled);
    assert_eq!(value["from"], hash);
    assert_eq!(value["to"], aside);
    let status = json(&fixture.ok(&["graph", "index", "semantic-status", "--tiny", "--json"]));
    assert_eq!(status["active"], aside);
    assert_eq!(status["previous"], hash);
    assert_eq!(status["count"], 5, "the cards build is active again");
    assert_eq!(status["unit_kind"], "cards");
    // roll forward again
    let again = fixture.ok(&["graph", "index", "semantic-rollback", "--json"]);
    assert_eq!(json(&again)["to"], hash);
    let text = fixture.ok(&["graph", "index", "semantic-rollback", "--json"]);
    assert!(text.contains("\"from\""));
}

#[test]
fn a_missing_model_degrades_the_semantic_build_and_the_lexical_path_still_works() {
    let fixture = Fixture::new();
    // no --tiny and no model directory: OrtEmbedder is a recorded degradation, not an error
    let (ok, out, err) = fixture.run(&[
        "graph",
        "index",
        "semantic-build",
        "--units",
        "cards",
        "--json",
    ]);
    assert!(ok, "{out}{err}");
    let value = json(&out);
    assert_eq!(value["built"], false);
    assert!(value["degraded"].as_str().is_some(), "{value}");
    assert_eq!(value["namespace"], "");
    assert!(
        !fixture.cache.join("index/semantic").exists(),
        "nothing is written"
    );

    let status = json(&fixture.ok(&["graph", "index", "semantic-status", "--json"]));
    assert_eq!(status["status"], "none");
    assert_eq!(status["active"], Value::Null);
    assert!(status["degraded"].as_str().is_some(), "{status}");

    // the lexical index and recall are untouched by the degraded embedder
    let rebuilt = json(&fixture.ok(&["graph", "index", "rebuild", "--json"]));
    assert!(rebuilt["nodes"].as_u64().unwrap_or(0) > 0, "{rebuilt}");
    let status = json(&fixture.ok(&["graph", "index", "status", "--json"]));
    assert_eq!(status["schema_version"], 2);
    assert_eq!(status["embed_model"], Value::Null);
    let recalled = json(&fixture.ok(&["graph", "recall", "env", "--json", "--limit", "3"]));
    assert!(recalled.is_object() || recalled.is_array(), "{recalled}");
}

#[test]
fn a_real_ort_build_runs_when_the_model_file_is_present() {
    // the model directory is outside the temp HOME: point the runtime at the real home's cache
    let Ok(real_home) = std::env::var("HOME") else {
        println!("SKIP real OrtEmbedder build: HOME is not set");
        return;
    };
    let model_root = Path::new(&real_home).join(".cache/codex/models");
    let model_file = model_root.join("bge-small-en-v1.5/model.onnx");
    if !model_file.is_file() {
        println!(
            "SKIP real OrtEmbedder build: model file not present at {}",
            model_file.display()
        );
        return;
    }
    let fixture = Fixture::new();
    let out = fixture.ok_with_env(
        &[
            "graph",
            "index",
            "semantic-build",
            "--units",
            "cards",
            "--limit",
            "8",
            "--json",
        ],
        &[("CODEX_MODEL_DIR", model_root.to_str().expect("utf8"))],
    );
    let value = json(&out);
    assert_eq!(value["built"], true, "{value}");
    // the fixture holds 5 cards; --limit 8 caps at what the corpus has
    assert_eq!(value["units"], 5);
    assert_eq!(value["count"], 5);
    assert_eq!(value["eval_self_recall_at_1"], "5/5");
    let contract_hash = value["contract_hash"].as_str().expect("hash");
    assert_ne!(contract_hash.len(), 0);
    // the contract is the bge-small-en-v1.5 one, not the tiny hash embedder
    let meta_path = fixture
        .cache
        .join("index/semantic")
        .join(contract_hash)
        .join("vectors.meta.json");
    let meta: Value =
        serde_json::from_str(&fs::read_to_string(&meta_path).expect("meta")).expect("json");
    assert_eq!(meta["contract"]["model_id"], "bge-small-en-v1.5");
    assert_eq!(meta["contract"]["dims"], 384);
    assert_eq!(meta["contract"]["quant"], "int8");
    println!(
        "real OrtEmbedder build: 5 units in {} ms ({:.2} ms/unit), contract {}",
        value["total_ms"],
        value["ms_per_unit"].as_f64().unwrap_or(0.0),
        contract_hash
    );
}

impl Fixture {
    fn ok_with_env(&self, args: &[&str], extra: &[(&str, &str)]) -> String {
        let (ok, out, err) = self.run_with(args, extra);
        assert!(ok, "{args:?} failed: {out}{err}");
        out
    }
}
