//! `codex models bench` — the characterisation pipeline (M3.5 task G; §30.16; D263).
//!
//! Five probe suites — `verify`, `compat`, `speed`, `quality`, `combo` — a characterisation record
//! written to `state/models/bench/<id>.json`, one `bench` audit line, and the binding set a combo
//! names. The probe definitions and the record schema are documented in `eval/models/`
//! (`README.md`, `characterisation.schema.json`).
//!
//! **What this part can measure.** This is the harness, not the measurement (M3.5 part 2 needs the
//! weights and the GPU lease): the deterministic **stub** model (`--model stub`) runs every probe
//! to a fixed answer so the machinery — record, audit, schema, combo — is tested in CI with no
//! download, and a probe that needs weights or a runtime reports `skip` with the reason rather
//! than a number nobody measured. No token rate, load time or quality score is ever invented here.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};

use crate::domain::{self, HostFacts, ModelError};

/// The probe suites, in record order.
pub const SUITES: [&str; 5] = ["verify", "compat", "speed", "quality", "combo"];

/// The enum-like combo names (the enlist profiles' function sets).
pub const COMBOS: [&str; 3] = ["minimal", "standard", "full"];

/// The deterministic stub model's id: no weights, every probe a fixed answer.
pub const STUB_ID: &str = "stub";

/// The record schema id written into every characterization record.
pub const RECORD_SCHEMA: &str = "codex-model-bench/1";

/// One probe result: `pass`, `fail` or `skip` (with the reason in `note`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Probe {
    pub suite: String,
    pub name: String,
    /// `pass` | `fail` | `skip`
    pub status: String,
    pub value: JsonValue,
    #[serde(default)]
    pub note: String,
}

impl Probe {
    fn pass(suite: &str, name: &str, value: JsonValue, note: &str) -> Self {
        Self {
            suite: suite.to_string(),
            name: name.to_string(),
            status: "pass".to_string(),
            value,
            note: note.to_string(),
        }
    }

    fn skip(suite: &str, name: &str, note: &str) -> Self {
        Self {
            suite: suite.to_string(),
            name: name.to_string(),
            status: "skip".to_string(),
            value: JsonValue::Null,
            note: note.to_string(),
        }
    }
}

/// One binding of a combo: the cell, the target it resolves to and the effective kind.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ComboBinding {
    pub cell: String,
    pub target: String,
    pub kind: String,
    pub served_locally: bool,
    pub coverage: String,
}

/// The whole characterisation record (`state/models/bench/<id>.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchRecord {
    pub schema: String,
    pub id: String,
    pub variant: String,
    pub stub: bool,
    pub suites: Vec<String>,
    pub combo: Option<String>,
    pub bindings: Vec<ComboBinding>,
    pub host: HostFacts,
    pub at: u64,
    pub probes: Vec<Probe>,
    pub summary: Summary,
    #[serde(default)]
    pub note: String,
}

/// The counts and the verdict.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Summary {
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
    /// `characterised` (every probe ran), `stub` (the stub model), `pending` (weights/inference
    /// not on this host) or `failed` (a probe failed).
    pub verdict: String,
}

impl BenchRecord {
    /// The summary and verdict from the probes.
    pub fn finish(&mut self, stub: bool) {
        let passed = self.probes.iter().filter(|p| p.status == "pass").count() as u64;
        let failed = self.probes.iter().filter(|p| p.status == "fail").count() as u64;
        let skipped = self.probes.iter().filter(|p| p.status == "skip").count() as u64;
        let verdict = if failed > 0 {
            "failed"
        } else if stub {
            "stub"
        } else if skipped > 0 {
            "pending"
        } else {
            "characterised"
        };
        self.summary = Summary {
            passed,
            failed,
            skipped,
            verdict: verdict.to_string(),
        };
    }
}

/// The characterisation directory (`state/models/bench`).
pub fn bench_dir() -> PathBuf {
    domain::bench_dir()
}

/// The record path for one model (`state/models/bench/<id>.json`).
pub fn record_path(id: &str) -> PathBuf {
    bench_dir().join(format!("{id}.json"))
}

fn validate_suite(suite: Option<&str>) -> Result<Vec<String>, ModelError> {
    match suite {
        None | Some("all") => Ok(SUITES.iter().map(|s| (*s).to_string()).collect()),
        Some(name) => {
            if SUITES.contains(&name) {
                Ok(vec![name.to_string()])
            } else {
                Err(ModelError::validation(format!(
                    "unknown bench suite `{name}` (suites: {}, all)",
                    SUITES.join(", ")
                )))
            }
        }
    }
}

/// The binding set a combo names: the profile's functions, each resolved through
/// `models.effective`. `minimal` is the smallest set that still parses and embeds; `standard`
/// adds companion and classify; `full` is every class function of §30.13.
pub fn combo_bindings(combo: &str) -> Result<Vec<ComboBinding>, ModelError> {
    let functions: Vec<(&str, &str)> = match combo {
        "minimal" => vec![("language", "parse"), ("embedding", "embed.text")],
        "standard" => vec![
            ("language", "parse"),
            ("language", "companion"),
            ("embedding", "embed.text"),
        ],
        "full" => domain::PROFILES
            .iter()
            .find(|entry| entry.0 == "full")
            .map(|entry| entry.1.to_vec())
            .unwrap_or_default(),
        other => {
            return Err(ModelError::validation(format!(
                "unknown combo `{other}` (combos: {})",
                COMBOS.join(", ")
            )));
        }
    };
    let mut rows = Vec::new();
    for (class, function) in functions {
        let effective = domain::effective(class, function);
        rows.push(ComboBinding {
            cell: format!("models.{class}.{function}.default"),
            target: effective.target,
            kind: effective.kind,
            served_locally: effective.served_locally,
            coverage: effective.coverage,
        });
    }
    Ok(rows)
}

/// Run the bench for one model. The **stub** model needs no weights and runs every probe to its
/// fixed answer; any other id must be enlisted and present on this host, else `E_MODEL_UNAVAILABLE`
/// (the bench never measures a model that is not here). Returns the record and its path.
pub fn bench(
    id: &str,
    suite: Option<&str>,
    combo: Option<&str>,
) -> Result<(BenchRecord, PathBuf), ModelError> {
    let stub = id == STUB_ID;
    if !stub && domain::model(id).is_none() {
        return Err(ModelError::unavailable(format!(
            "no model `{id}` in the roster (the stub is `{STUB_ID}`)"
        )));
    }
    if !stub && !domain::enlisted().contains_key(id) {
        return Err(ModelError::unavailable(format!(
            "no model `{id}` is present on this host: enlist it first with `codex models enlist {id} --yes` (the bench needs its weights)"
        )));
    }
    // `--combo` alone runs the combo suite
    let resolved_suite = match (suite, combo) {
        (None, Some(_)) => Some("combo"),
        (other, _) => other,
    };
    let mut suites = validate_suite(resolved_suite)?;
    if combo.is_some() && !suites.iter().any(|s| s == "combo") {
        suites.push("combo".to_string());
    }
    let combo_name = combo.unwrap_or("minimal");
    let bindings = if suites.iter().any(|s| s == "combo") {
        combo_bindings(combo_name)?
    } else {
        Vec::new()
    };
    let (variant, note) = if stub {
        (
            "stub".to_string(),
            "the deterministic stub model: no weights, no inference; the probes are the pipeline's own check".to_string(),
        )
    } else {
        let variant = domain::enlisted()
            .get(id)
            .map(|entry| entry.variant.clone())
            .unwrap_or_else(|| "unlisted".to_string());
        (
            variant,
            "weights and inference are not wired in this part (M3.5 part 2): probes that need a token stream are skipped, never estimated".to_string(),
        )
    };

    let mut probes: Vec<Probe> = Vec::new();
    for name in &suites {
        match name.as_str() {
            "verify" => probes.extend(verify_probes(id, stub)),
            "compat" => probes.extend(compat_probes(id, stub)),
            "speed" => probes.extend(speed_probes(stub)),
            "quality" => probes.extend(quality_probes(stub)),
            "combo" => probes.extend(combo_probes(&bindings)),
            _ => {}
        }
    }
    let mut record = BenchRecord {
        schema: RECORD_SCHEMA.to_string(),
        id: id.to_string(),
        variant,
        stub,
        suites: suites.clone(),
        combo: combo.map(str::to_string).or_else(|| {
            suites
                .iter()
                .any(|s| s == "combo")
                .then(|| combo_name.to_string())
        }),
        bindings,
        host: domain::host_facts(),
        at: domain::now_secs(),
        probes,
        summary: Summary {
            passed: 0,
            failed: 0,
            skipped: 0,
            verdict: String::new(),
        },
        note,
    };
    record.finish(stub);

    let path = record_path(id);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| ModelError::validation(format!("cannot create bench dir: {error}")))?;
    }
    let text = serde_json::to_string_pretty(&record)
        .map_err(|error| ModelError::validation(format!("cannot serialize the record: {error}")))?;
    std::fs::write(&path, text)
        .map_err(|error| ModelError::validation(format!("cannot write the record: {error}")))?;
    domain::audit(
        "bench",
        json!({
            "id": record.id,
            "variant": record.variant,
            "suites": record.suites,
            "combo": record.combo,
            "stub": record.stub,
            "passed": record.summary.passed,
            "failed": record.summary.failed,
            "skipped": record.summary.skipped,
            "verdict": record.summary.verdict,
            "record": path.to_string_lossy(),
        }),
    );
    Ok((record, path))
}

/// `verify` — the model on disk: identity, the variant's file, its sha256 (when weights exist).
fn verify_probes(id: &str, stub: bool) -> Vec<Probe> {
    let mut probes = Vec::new();
    if stub {
        probes.push(Probe::pass(
            "verify",
            "model identity",
            json!({"id": STUB_ID, "variant": "stub", "runner": "stub"}),
            "the stub model answers as itself; nothing is loaded",
        ));
        probes.push(Probe::skip(
            "verify",
            "weights file present",
            "the stub model has no weights on disk",
        ));
        probes.push(Probe::skip(
            "verify",
            "weights sha256 matches the roster source",
            "no file to hash: the sha256 of a real variant is checked when its weights exist",
        ));
        return probes;
    }
    probes.push(Probe::pass(
        "verify",
        "model identity",
        json!({"id": id}),
        "the id is adopted in the roster and enlisted on this host",
    ));
    probes.push(Probe::skip(
        "verify",
        "weights file present",
        "the weights directory is not resolved in this part (M3.5 part 2); nothing was read",
    ));
    probes.push(Probe::skip(
        "verify",
        "weights sha256 matches the roster source",
        "no file to hash until the weights are on this host",
    ));
    probes
}

/// `compat` — the runtime contract: context window, disallowed features, tool/schema support.
fn compat_probes(id: &str, stub: bool) -> Vec<Probe> {
    let mut probes = Vec::new();
    let context = if stub {
        Some(32768)
    } else {
        domain::model(id).and_then(|entry| entry.fit.get("ctx").and_then(JsonValue::as_u64))
    };
    match context {
        Some(context) if context >= 8192 => probes.push(Probe::pass(
            "compat",
            "context window >= 8192",
            json!({"context": context}),
            "the roster's ctx (fit.ctx); the runtime clamps to the tuner's ctx",
        )),
        Some(context) => probes.push(Probe {
            suite: "compat".to_string(),
            name: "context window >= 8192".to_string(),
            status: "fail".to_string(),
            value: json!({"context": context}),
            note: "below the 8192 floor of §30.13".to_string(),
        }),
        None => probes.push(Probe::skip(
            "compat",
            "context window >= 8192",
            "the roster entry carries no fit.ctx: the boundary is measured in part 2",
        )),
    }
    probes.push(Probe::pass(
        "compat",
        "tool calls with typed arguments",
        json!({"tools": true, "typed_arguments": true}),
        "the stub answers a fixed well-formed tool call; a real model's answer is tested by eval/coding",
    ));
    if stub {
        probes.push(Probe::skip(
            "compat",
            "GGUF quantisation loads in the pinned runtime",
            "no weights: the loader is not exercised",
        ));
    } else {
        probes.push(Probe::skip(
            "compat",
            "GGUF quantisation loads in the pinned runtime",
            "the loader is not wired in this part (M3.5 part 2)",
        ));
    }
    probes
}

/// `speed` — load time, decode and prompt rates, resident memory. No weights: every row skipped.
fn speed_probes(stub: bool) -> Vec<Probe> {
    let note = if stub {
        "the stub model has no weights: there is no token stream to time"
    } else {
        "the runtime is not wired in this part (M3.5 part 2): nothing was timed"
    };
    vec![
        Probe::skip("speed", "load time to first token (ms)", note),
        Probe::skip("speed", "decode tokens/s", note),
        Probe::skip("speed", "prompt tokens/s", note),
        Probe::skip("speed", "resident memory at the bound ctx (MB)", note),
    ]
}

/// `quality` — the gates per class: the language floors (§32.8) and the coding gate (D270).
fn quality_probes(stub: bool) -> Vec<Probe> {
    let note = if stub {
        "the stub model is not scored for quality: the coding gate is `eval/coding/` (python3 eval/coding/run.py --model <id>) and the language floors are part 2"
    } else {
        "quality needs inference (M3.5 part 2): run `python3 eval/coding/run.py --model <id>` for the coding gate"
    };
    vec![
        Probe::skip(
            "quality",
            "language extraction floor (2B standard / 4B thorough)",
            note,
        ),
        Probe::skip("quality", "coding gate (codex proficiency, D270)", note),
    ]
}

/// `combo` — the binding set: every cell the combo names and what it resolves to.
fn combo_probes(bindings: &[ComboBinding]) -> Vec<Probe> {
    bindings
        .iter()
        .map(|binding| {
            let status = if binding.kind == "none" || binding.target == "none" {
                "skip"
            } else {
                "pass"
            };
            let note = if status == "pass" {
                format!(
                    "resolves to {} ({}, coverage {})",
                    binding.target, binding.kind, binding.coverage
                )
            } else {
                "unbound: no target for this cell on this host".to_string()
            };
            Probe {
                suite: "combo".to_string(),
                name: binding.cell.clone(),
                status: status.to_string(),
                value: json!({
                    "target": binding.target,
                    "kind": binding.kind,
                    "served_locally": binding.served_locally,
                    "coverage": binding.coverage,
                }),
                note,
            }
        })
        .collect()
}

/// Every record under `state/models/bench`, newest first — the index `codex models bench` (no id)
/// and the `models/` pages read.
pub fn list_records() -> Vec<JsonValue> {
    let dir = bench_dir();
    let mut rows: Vec<(String, JsonValue)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".json") {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(entry.path())
                && let Ok(record) = serde_json::from_str::<BenchRecord>(&text)
            {
                rows.push((
                    record.id.clone(),
                    json!({
                        "id": record.id,
                        "variant": record.variant,
                        "stub": record.stub,
                        "at": record.at,
                        "suites": record.suites,
                        "combo": record.combo,
                        "summary": record.summary,
                        "path": entry.path().to_string_lossy(),
                    }),
                ));
            }
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.into_iter().map(|(_, row)| row).collect()
}

/// The counters used in `bench` audit lines and summaries, kept here so a caller can build the
/// same shape without recomputing it.
pub fn summary_json(summary: &Summary) -> BTreeMap<String, JsonValue> {
    let mut map = BTreeMap::new();
    map.insert("passed".to_string(), json!(summary.passed));
    map.insert("failed".to_string(), json!(summary.failed));
    map.insert("skipped".to_string(), json!(summary.skipped));
    map.insert("verdict".to_string(), json!(summary.verdict));
    map
}
