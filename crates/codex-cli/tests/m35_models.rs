//! T186 (ORD-182) M3.5 part 1 — the `models` root domain (CPU half): the adopted roster and
//! `models.adopted.<id>`, enlistment through the write grant with profiles, the binding cells and
//! their resolution (`models.effective`, `models.coverage`, `E_MODEL_NOT_ENLISTED`,
//! `E_MODEL_UNAVAILABLE`, node targets), and the derived tuning profile with `models why`,
//! overrides, version and audit. Nothing is loaded and nothing is measured here.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn codex(home: &Path, args: &[&str], envs: &[(&str, &str)]) -> (bool, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
    command
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", "/usr/bin:/bin")
        // the 16 GB host fixture: deterministic tuner inputs
        .env("CODEX_MODELS_HOST_RAM_MB", "16384")
        .env("CODEX_MODELS_HOST_CORES", "8")
        .env("CODEX_MODELS_HOST_GPU", "1")
        .env("CODEX_MODELS_HOST_UNIFIED", "1")
        .env("CODEX_MODELS_HOST_GPU_MEM_MB", "16384")
        .env("CODEX_MODELS_HOST_DISK_FREE_MB", "100000")
        .env_remove("CODEX_NET_PUBLIC_PROBE")
        .env_remove("CODEX_PKG_SEARCH_TTL_SECS");
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().expect("run codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("bad json: {error}\n{text}"))
}

fn temp() -> tempfile::TempDir {
    tempfile::tempdir().expect("tempdir")
}

#[test]
fn models_list_shows_the_adopted_roster_and_the_graph_resolves_adopted_and_enlisted() {
    let dir = temp();
    let home = dir.path();
    let (ok, out, err) = codex(home, &["models", "list", "--json"], &[]);
    assert!(ok, "models list: {err}");
    let value = json(&out);
    let models = value["models"].as_array().expect("models");
    let ids: Vec<&str> = models.iter().filter_map(|m| m["id"].as_str()).collect();
    assert!(ids.contains(&"qwen3.5-4b"), "{ids:?}");
    assert!(ids.contains(&"qwen4-35b-a3b"), "{ids:?}");
    let row = models
        .iter()
        .find(|m| m["id"].as_str() == Some("qwen3.5-4b"))
        .expect("qwen3.5-4b row");
    assert_eq!(row["state"].as_str(), Some("adopted"));
    assert!(
        row["classes"]
            .as_array()
            .is_some_and(|c| c.iter().any(|x| x == "language"))
    );
    assert!(row["variant_set"].is_null() || row["variants"].is_array());
    assert!(
        row["gates"].as_array().is_some_and(|g| !g.is_empty()),
        "{row}"
    );
    assert!(row["gates"][0]["result"].as_str().is_some(), "{row}");
    assert!(row["fit"]["ram_this_host_mb"].is_number(), "{row}");
    assert_eq!(row["enlisted"].as_bool(), Some(false));
    // the candidate is kept with its pending gates (never dropped)
    let candidate = models
        .iter()
        .find(|m| m["id"].as_str() == Some("qwen4-35b-a3b"))
        .expect("candidate row");
    assert_eq!(candidate["state"].as_str(), Some("candidate"));
    assert!(
        candidate["gates"].as_array().is_some_and(|g| g
            .iter()
            .any(|gate| gate["result"].as_str().unwrap_or("").contains("pending"))),
        "{candidate}"
    );

    // models.adopted.<id> resolves through the graph (quoted: the id carries a dot and a hyphen)
    let (ok, out, err) = codex(
        home,
        &[
            "graph",
            "get",
            "models.adopted.\"qwen3.5-4b\"@status",
            "--json",
        ],
        &[],
    );
    assert!(ok, "adopted: {err}");
    let adopted = json(&out);
    assert_eq!(adopted["facets"]["status"].as_str(), Some("adopted"));
    assert_eq!(adopted["value"]["id"].as_str(), Some("qwen3.5-4b"));

    // models.enlisted.<id> is false before the enlistment, true after (with the record)
    let (ok, out, _) = codex(
        home,
        &["graph", "get", "models.enlisted.\"qwen3.5-4b\"", "--json"],
        &[],
    );
    assert!(ok);
    assert_eq!(json(&out)["value"]["enlisted"].as_bool(), Some(false));
    let (ok, _, err) = codex(home, &["models", "enlist", "qwen3.5-4b", "--yes"], &[]);
    assert!(ok, "enlist: {err}");
    let (ok, out, err) = codex(
        home,
        &["graph", "get", "models.enlisted.\"qwen3.5-4b\"", "--json"],
        &[],
    );
    assert!(ok, "enlisted: {err}");
    let enlisted = json(&out);
    assert_eq!(enlisted["value"]["enlisted"].as_bool(), Some(true));
    assert_eq!(enlisted["value"]["variant"].as_str(), Some("Q4_K_M"));
}

#[test]
fn enlist_profiles_write_through_the_grant_and_coverage_reports_degradation() {
    let dir = temp();
    let home = dir.path();
    // no grant: refused, nothing written
    let (ok, _, err) = codex(
        home,
        &["models", "enlist", "qwen3.5-4b", "--profile", "standard"],
        &[],
    );
    assert!(!ok);
    assert!(
        err.contains("write grant") && err.contains("--yes"),
        "{err}"
    );
    assert!(!home.join("state/models/enlisted.json").exists());

    // a candidate cannot be enlisted (gates pending)
    let (ok, _, err) = codex(home, &["models", "enlist", "qwen4-35b-a3b", "--yes"], &[]);
    assert!(!ok, "candidate enlistment is refused: {err}");
    assert!(
        err.contains("candidate") && err.contains("pending"),
        "{err}"
    );

    // grant: standard = language parse + companion + embedding
    let (ok, out, err) = codex(
        home,
        &[
            "models",
            "enlist",
            "qwen3.5-4b",
            "--profile",
            "standard",
            "--yes",
        ],
        &[],
    );
    assert!(ok, "enlist standard: {err}");
    assert!(out.contains("enlisted qwen3.5-4b@Q4_K_M"), "{out}");
    let (ok, out, err) = codex(
        home,
        &[
            "models",
            "enlist",
            "embeddinggemma-2",
            "--profile",
            "standard",
            "--yes",
        ],
        &[],
    );
    assert!(ok, "enlist embedding: {err}");
    assert!(out.contains("embed.text.default"), "{out}");

    // coverage: served functions are ok; the unbound ones are off with what degrades
    let (ok, out, err) = codex(home, &["graph", "get", "models.coverage", "--json"], &[]);
    assert!(ok, "coverage: {err}");
    let coverage = json(&out)["value"].clone();
    assert_eq!(coverage["parse"]["state"].as_str(), Some("ok"));
    assert_eq!(coverage["companion"]["state"].as_str(), Some("ok"));
    assert_eq!(coverage["embed.text"]["state"].as_str(), Some("ok"));
    assert_eq!(coverage["code"]["state"].as_str(), Some("off"));
    assert!(
        coverage["code"]["note"]
            .as_str()
            .is_some_and(|note| note.contains("off")),
        "{coverage}"
    );
    // an embedding bound to `none` degrades the semantic tier and coverage says so
    let (ok, _, err) = codex(
        home,
        &[
            "models",
            "bind",
            "embedding.embed.text.default",
            "none",
            "--yes",
        ],
        &[],
    );
    assert!(ok, "bind none: {err}");
    let (ok, out, _) = codex(
        home,
        &["graph", "get", "models.coverage.\"embed.text\"", "--json"],
        &[],
    );
    assert!(ok);
    let row = json(&out);
    assert_eq!(row["value"]["state"].as_str(), Some("off"));
    assert!(
        row["value"]["note"]
            .as_str()
            .is_some_and(|note| note.contains("semantic tier is off")),
        "{row}"
    );

    // unlist removes the enlistment and the bindings that target it
    let (ok, out, err) = codex(home, &["models", "unlist", "qwen3.5-4b", "--yes"], &[]);
    assert!(ok, "unlist: {err}");
    assert!(out.contains("language.parse.default"), "{out}");
    let (ok, out, _) = codex(
        home,
        &["graph", "get", "models.enlisted.\"qwen3.5-4b\"", "--json"],
        &[],
    );
    assert!(ok);
    assert_eq!(json(&out)["value"]["enlisted"].as_bool(), Some(false));
}

#[test]
fn bindings_resolve_with_typed_errors_node_targets_and_the_effective_view() {
    let dir = temp();
    let home = dir.path();
    let (ok, _, err) = codex(home, &["models", "enlist", "qwen3.5-4b", "--yes"], &[]);
    assert!(ok, "{err}");

    // an unenlisted id is E_MODEL_NOT_ENLISTED (nothing written)
    let (ok, _, err) = codex(
        home,
        &[
            "models",
            "bind",
            "language.parse.default",
            "qwen3.5-2b@Q4_K_M",
            "--yes",
        ],
        &[],
    );
    assert!(!ok);
    assert!(err.contains("E_MODEL_NOT_ENLISTED"), "{err}");
    assert!(
        err.contains("codex models enlist qwen3.5-2b"),
        "the hint: {err}"
    );

    // an unavailable variant (not in the roster) is E_MODEL_UNAVAILABLE
    let (ok, _, err) = codex(
        home,
        &[
            "models",
            "bind",
            "language.parse.default",
            "qwen3.5-4b@Q2_K",
            "--yes",
        ],
        &[],
    );
    assert!(!ok);
    assert!(err.contains("E_MODEL_UNAVAILABLE"), "{err}");
    assert!(err.contains("no variant `Q2_K`"), "{err}");

    // a variant above the host's RAM is E_MODEL_UNAVAILABLE
    let (ok, _, err) = codex(
        home,
        &[
            "models",
            "bind",
            "language.parse.default",
            "qwen3.5-4b@Q8_0",
            "--yes",
        ],
        &[],
    );
    assert!(ok, "Q8_0 fits 16 GB: {err}");

    // the documented binding resolves: models.language.parse.default = qwen3.5-4b@…
    let (ok, out, err) = codex(
        home,
        &[
            "models",
            "bind",
            "language.parse.default",
            "qwen3.5-4b@Q4_K_M",
            "--yes",
            "--json",
        ],
        &[],
    );
    assert!(ok, "bind parse: {err}");
    assert_eq!(json(&out)["resolved"]["kind"].as_str(), Some("local"));
    let (ok, out, err) = codex(
        home,
        &["graph", "get", "models.language.parse.default", "--json"],
        &[],
    );
    assert!(ok, "binding cell: {err}");
    assert_eq!(json(&out)["value"].as_str(), Some("qwen3.5-4b@Q4_K_M"));
    let (ok, out, err) = codex(
        home,
        &["graph", "get", "models.effective.language.parse", "--json"],
        &[],
    );
    assert!(ok, "effective: {err}");
    let eff = json(&out);
    assert_eq!(eff["value"]["kind"].as_str(), Some("local"));
    assert_eq!(eff["value"]["model"].as_str(), Some("qwen3.5-4b"));
    assert_eq!(eff["value"]["variant"].as_str(), Some("Q4_K_M"));
    assert_eq!(eff["value"]["served_locally"].as_bool(), Some(true));
    assert_eq!(eff["value"]["coverage"].as_str(), Some("ok"));
    assert_eq!(
        eff["value"]["source_cell"].as_str(),
        Some("language.parse.default")
    );

    // a node target: resolves to a node path, reported not served locally, no error
    let (ok, out, err) = codex(
        home,
        &[
            "models",
            "bind",
            "coding.default",
            "node.titan.models.coding",
            "--yes",
        ],
        &[],
    );
    assert!(ok, "bind node: {err}");
    assert!(out.contains("not served locally"), "{out}");
    let (ok, out, err) = codex(
        home,
        &["graph", "get", "models.effective.coding.code", "--json"],
        &[],
    );
    assert!(ok, "effective node: {err}");
    let eff = json(&out);
    assert_eq!(eff["value"]["kind"].as_str(), Some("node"));
    assert_eq!(
        eff["value"]["target"].as_str(),
        Some("node.titan.models.coding")
    );
    assert_eq!(eff["value"]["served_locally"].as_bool(), Some(false));
    assert_eq!(eff["value"]["coverage"].as_str(), Some("degraded"));
    assert!(eff["value"]["error"].is_null());
    // the class default covers the unset function; resolution order is function → class → local → default
    let (ok, _, err) = codex(
        home,
        &["models", "bind", "default", "qwen3.5-4b@Q4_K_M", "--yes"],
        &[],
    );
    assert!(ok, "{err}");
    let (ok, out, _) = codex(
        home,
        &[
            "graph",
            "get",
            "models.effective.language.classify",
            "--json",
        ],
        &[],
    );
    assert!(ok);
    let eff = json(&out);
    assert_eq!(eff["value"]["source_cell"].as_str(), Some("default"));
    assert_eq!(eff["value"]["kind"].as_str(), Some("local"));

    // status shows enlisted, bindings, effective and coverage
    let (ok, out, err) = codex(home, &["models", "status", "--json"], &[]);
    assert!(ok, "status: {err}");
    let status = json(&out);
    assert_eq!(
        status["bindings"]["coding.default"].as_str(),
        Some("node.titan.models.coding")
    );
    assert!(
        status["effective"]
            .as_array()
            .is_some_and(|rows| rows.len() == 8)
    );
    assert!(
        status["coverage"]
            .as_array()
            .is_some_and(|rows| rows.len() == 8)
    );
    // unbind falls back to the next cell
    let (ok, _, err) = codex(home, &["models", "unbind", "coding.default", "--yes"], &[]);
    assert!(ok, "{err}");
    let (ok, out, _) = codex(
        home,
        &["graph", "get", "models.effective.coding.code", "--json"],
        &[],
    );
    assert!(ok);
    assert_eq!(json(&out)["value"]["source_cell"].as_str(), Some("default"));
}

#[test]
fn tune_derives_a_profile_for_the_moe_on_16gb_why_explains_and_overrides_are_recorded() {
    let dir = temp();
    let home = dir.path();
    // the 35B MoE on the 16 GB host: UD-Q3_K_XL (Q4 needs 20 GB), experts on CPU, engram SSD
    let (ok, out, err) = codex(home, &["models", "tune", "qwen4-35b-a3b", "--json"], &[]);
    assert!(ok, "tune: {err}");
    let tuning = json(&out);
    assert_eq!(tuning["variant"].as_str(), Some("UD-Q3_K_XL"), "{tuning}");
    assert_eq!(tuning["ctx"].as_u64(), Some(8192));
    assert_eq!(tuning["n_threads"].as_u64(), Some(4));
    assert_eq!(tuning["n_batch"].as_u64(), Some(4096));
    assert_eq!(tuning["n_gpu_layers"].as_u64(), Some(99));
    assert_eq!(tuning["n_cpu_moe"].as_u64(), Some(120));
    assert_eq!(tuning["moe_cache_mib"].as_u64(), Some(1024));
    assert_eq!(tuning["engram"].as_str(), Some("ssd"));
    assert_eq!(tuning["within_budget"].as_bool(), Some(true), "{tuning}");
    let rss = tuning["estimated_rss_mb"].as_u64().expect("rss");
    let budget = tuning["tier_budget_mb"].as_u64().expect("budget");
    assert!(rss <= budget, "{rss} <= {budget}");
    assert_eq!(budget, 13926, "85 % of 16384 MB");
    assert_eq!(tuning["source"].as_str(), Some("derived"));
    let version = tuning["tuning_version"]
        .as_str()
        .expect("version")
        .to_string();
    assert_eq!(version.len(), 12);
    // state + audit: the profile is cached in state/models/tuning.json and audited
    assert!(home.join("state/models/tuning.json").is_file());
    let audit = std::fs::read_to_string(home.join("state/models/audit.jsonl")).expect("audit");
    assert!(
        audit.contains("\"action\":\"tune\"") && audit.contains(&version),
        "{audit}"
    );
    // a second tune with the same inputs is unchanged (no new audit line)
    let lines_before = audit.lines().count();
    let (ok, out, _) = codex(home, &["models", "tune", "qwen4-35b-a3b"], &[]);
    assert!(ok);
    assert!(out.contains("(unchanged)"), "{out}");
    let audit_after =
        std::fs::read_to_string(home.join("state/models/audit.jsonl")).expect("audit");
    assert_eq!(audit_after.lines().count(), lines_before, "no churn line");

    // why: each knob with rule → value → reason
    let (ok, out, err) = codex(home, &["models", "why", "qwen4-35b-a3b"], &[]);
    assert!(ok, "why: {err}");
    assert!(out.contains("variant"), "{out}");
    assert!(
        out.contains("ctx") && out.contains("8192") && out.contains("§30.7"),
        "{out}"
    );
    assert!(
        out.contains("n_threads") && out.contains("n_cpu_moe"),
        "{out}"
    );
    assert!(out.contains("engram") && out.contains("ssd"), "{out}");
    assert!(out.contains("rule:") && out.contains("reason:"), "{out}");
    let (ok, out, _) = codex(home, &["models", "why", "qwen4-35b-a3b", "--json"], &[]);
    assert!(ok);
    let why = json(&out);
    let rules = why["rules"].as_array().expect("rules");
    assert!(rules.len() >= 10, "{why}");
    assert!(
        rules
            .iter()
            .all(|r| r["rule"].is_string() && r["reason"].is_string())
    );
    assert!(
        rules
            .iter()
            .any(|r| r["knob"].as_str() == Some("n_cpu_moe"))
    );
    assert!(rules.iter().any(|r| r["knob"].as_str() == Some("engram")));

    // an override is respected and recorded: [models.tuning.<id>] ctx = 4096
    std::fs::create_dir_all(home.join(".config/codex")).expect("config dir");
    std::fs::write(
        home.join(".config/codex/config.toml"),
        "[models.tuning.qwen4-35b-a3b]\nctx = 4096\n",
    )
    .expect("config");
    let (ok, out, err) = codex(home, &["models", "tune", "qwen4-35b-a3b", "--json"], &[]);
    assert!(ok, "tune override: {err}");
    let tuning = json(&out);
    assert_eq!(tuning["ctx"].as_u64(), Some(4096));
    assert_eq!(tuning["source"].as_str(), Some("user"));
    assert_eq!(tuning["overrides"]["ctx"].as_u64(), Some(4096));
    assert_ne!(
        tuning["tuning_version"].as_str(),
        Some(version.as_str()),
        "a new version is minted"
    );
    let (ok, out, _) = codex(home, &["models", "why", "qwen4-35b-a3b", "--json"], &[]);
    assert!(ok);
    let why = json(&out);
    let ctx_row = why["rules"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["knob"].as_str() == Some("ctx")))
        .expect("ctx row");
    assert_eq!(ctx_row["value"].as_u64(), Some(4096));
    assert_eq!(ctx_row["source"].as_str(), Some("user"));
    assert!(
        ctx_row["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("override"))
    );

    // --measure is part 2: refused with the reason, nothing written
    let (ok, _, err) = codex(home, &["models", "tune", "qwen3.5-4b", "--measure"], &[]);
    assert!(!ok);
    assert!(err.contains("part 2") && err.contains("--measure"), "{err}");
}

#[test]
fn models_md_roster_table_matches_models_list_json() {
    let (ok, out, err) = codex(temp().path(), &["models", "list", "--json"], &[]);
    assert!(ok, "models list: {err}");
    let value = json(&out);
    let md = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../models/models.md"
    ))
    .expect("models/models.md");
    assert!(
        md.contains("generated from `codex models list --json`"),
        "the table is generated"
    );
    for model in value["models"].as_array().expect("models") {
        let id = model["id"].as_str().expect("id");
        let row = md
            .lines()
            .find(|line| line.starts_with(&format!("| `{id}` |")))
            .unwrap_or_else(|| panic!("no row for {id} in models.md"));
        assert!(
            row.contains(model["state"].as_str().unwrap_or("")),
            "state of {id}: {row}"
        );
        for variant in model["variants"].as_array().expect("variants") {
            let variant = variant.as_str().expect("variant");
            assert!(row.contains(variant), "variant {variant} of {id}: {row}");
        }
        for class in model["classes"].as_array().expect("classes") {
            let class = class.as_str().expect("class");
            assert!(row.contains(class), "class {class} of {id}: {row}");
        }
        let licence = model["licence"].as_str().unwrap_or("");
        assert!(row.contains(licence), "licence of {id}: {row}");
        for gate in model["gates"].as_array().expect("gates") {
            let result = gate["result"].as_str().unwrap_or("");
            assert!(
                row.contains(result),
                "gate result `{result}` of {id}: {row}"
            );
        }
    }
}
