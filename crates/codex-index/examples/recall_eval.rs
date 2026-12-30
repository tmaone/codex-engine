//! M2 recall evaluation runner (T124): builds the recall index from a fixture corpus copy, runs
//! the committed query set through `recall()` in forced-fuzzy, forced-lexical and auto modes,
//! computes recall@5 / recall@10 / MRR / latency / zero-result metrics, checks the pre-stated
//! gates, runs a 300k-path synthetic dictionary fuzzy bench, checks P8 across the index and
//! cards, prints a table, and writes the JSON report.
//!
//! Run via `eval/recall/run.sh` (which copies the corpus into a temp work dir, `cd`s there, and
//! invokes this example with `--corpus corpus --plant-secrets`). Cell paths are relative to that
//! work dir (`config."corpus/..."`) so the committed query set is reproducible on any machine.
//! `--plant-secrets` only works on the relative temp copy `corpus`, never the repo corpus.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use codex_index::{
    ConfigFileSource, IndexLayout, IndexNode, NodeSource, PathDictionary, RECALL_PREVIEW_MAX_CHARS,
    RecallOptions, RecallRoute, SCHEMA_VERSION, build_index, fuzzy_match, recall,
};
use codex_redact::SecretScrubber;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tantivy::collector::TopDocs;
use tantivy::query::AllQuery;
use tantivy::{Document, Index, TantivyDocument};

const FUZZY_GATE_RECALL10: f64 = 0.95;
const FUZZY_GATE_RECALL5: f64 = 0.85;
const FUZZY_GATE_MRR: f64 = 0.65;
const LEXICAL_GATE_RECALL10: f64 = 0.90;
const LEXICAL_GATE_RECALL5: f64 = 0.80;
const LEXICAL_GATE_MRR: f64 = 0.60;
const FUZZY_LATENCY_P50_MS: f64 = 5.0;
const FUZZY_LATENCY_P95_MS: f64 = 15.0;
const LEXICAL_LATENCY_P50_MS: f64 = 15.0;
const LEXICAL_LATENCY_P95_MS: f64 = 40.0;
const DEFAULT_LIMIT: usize = 10;
const DEFAULT_SYNTHETIC_PATHS: usize = 300_000;
const DEFAULT_SYNTHETIC_RUNS: usize = 20;

#[derive(Debug, Clone, Serialize)]
struct Metrics {
    n: usize,
    recall_at_5: f64,
    recall_at_10: f64,
    mrr: f64,
    mean_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
    zero_results: usize,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    route_used: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Serialize)]
struct GateResult {
    name: String,
    measured: f64,
    target: String,
    passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct QuerySpec {
    id: String,
    subset: String,
    query: String,
    expected: Vec<String>,
    #[serde(default)]
    note: String,
}

#[derive(Debug, Clone, Default)]
struct Args {
    corpus: PathBuf,
    queries: PathBuf,
    json_path: Option<PathBuf>,
    plant_secrets: bool,
    limit: usize,
    skip_synthetic: bool,
    synthetic_paths: usize,
    synthetic_runs: usize,
}

#[derive(Debug)]
struct Outcome {
    gates_passed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    ForcedFuzzy,
    ForcedLexical,
    Auto,
}

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Mode::ForcedFuzzy => "forced_fuzzy",
            Mode::ForcedLexical => "forced_lexical",
            Mode::Auto => "auto",
        }
    }

    fn route(self) -> RecallRoute {
        match self {
            Mode::ForcedFuzzy => RecallRoute::Fuzzy,
            Mode::ForcedLexical => RecallRoute::Lexical,
            Mode::Auto => RecallRoute::Auto,
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(outcome) => {
            if outcome.gates_passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(error) => {
            eprintln!("recall_eval: {error}");
            ExitCode::from(1)
        }
    }
}

fn usage() -> &'static str {
    "usage: recall_eval [--corpus corpus] [--queries eval/recall/queries.jsonl] \
     [--json PATH] [--plant-secrets] [--limit N] \
     [--skip-synthetic] [--synthetic-paths N] [--synthetic-runs N]"
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        corpus: PathBuf::from("corpus"),
        queries: PathBuf::from("eval/recall/queries.jsonl"),
        limit: DEFAULT_LIMIT,
        synthetic_paths: DEFAULT_SYNTHETIC_PATHS,
        synthetic_runs: DEFAULT_SYNTHETIC_RUNS,
        ..Args::default()
    };
    let mut iter = std::env::args().skip(1).peekable();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--corpus" => {
                args.corpus = iter
                    .next()
                    .map(PathBuf::from)
                    .ok_or_else(|| "--corpus needs a path".to_string())?;
            }
            "--queries" => {
                args.queries = iter
                    .next()
                    .map(PathBuf::from)
                    .ok_or_else(|| "--queries needs a path".to_string())?;
            }
            "--json" | "--out" => {
                if iter.peek().is_some_and(|value| !value.starts_with("--")) {
                    let value = iter
                        .next()
                        .ok_or_else(|| "--json needs a path".to_string())?;
                    args.json_path = Some(PathBuf::from(value));
                } else {
                    args.json_path = Some(PathBuf::from("benches/results/m2-recall-eval.json"));
                }
            }
            "--plant-secrets" => args.plant_secrets = true,
            "--limit" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--limit needs a number".to_string())?;
                args.limit = value
                    .parse::<usize>()
                    .map_err(|error| format!("bad --limit {value}: {error}"))?;
            }
            "--skip-synthetic" => args.skip_synthetic = true,
            "--synthetic-paths" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--synthetic-paths needs a number".to_string())?;
                args.synthetic_paths = value
                    .parse::<usize>()
                    .map_err(|error| format!("bad --synthetic-paths {value}: {error}"))?;
            }
            "--synthetic-runs" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--synthetic-runs needs a number".to_string())?;
                args.synthetic_runs = value
                    .parse::<usize>()
                    .map_err(|error| format!("bad --synthetic-runs {value}: {error}"))?;
            }
            "--help" | "-h" => return Err(usage().to_string()),
            other => return Err(format!("unknown argument {other}\n{}", usage())),
        }
    }
    Ok(args)
}

fn run() -> Result<Outcome, String> {
    let args = parse_args()?;
    if args.plant_secrets && args.corpus != Path::new("corpus") {
        return Err(
            "--plant-secrets only writes into a temp copy named `corpus` (run via eval/recall/run.sh)"
                .to_string(),
        );
    }
    let planted: Vec<String> = if args.plant_secrets {
        plant_secrets(&args.corpus)?
    } else {
        Vec::new()
    };

    let total_files = count_files(&args.corpus)?;
    let source = ConfigFileSource::from_roots(std::iter::once(args.corpus.as_path()));
    if !source.diagnostics().is_empty() {
        let details: Vec<String> = source
            .diagnostics()
            .iter()
            .map(|diagnostic| format!("{}: {}", diagnostic.file.display(), diagnostic.message))
            .collect();
        return Err(format!(
            "corpus parse diagnostics (must be empty): {}",
            details.join("; ")
        ));
    }
    let parsed_files = source.files().len();
    let nodes = source.nodes();
    let node_paths: BTreeSet<String> = nodes.iter().map(|node| node.cell_path.clone()).collect();
    let secret_nodes = nodes.iter().filter(|node| node.secret).count();
    let domains: BTreeSet<String> = nodes
        .iter()
        .map(|node| codex_index::schema::domain_of(&node.cell_path))
        .collect();
    let mut by_extension: BTreeMap<String, usize> = BTreeMap::new();
    for file in source.files() {
        let extension = file
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_string();
        *by_extension.entry(extension).or_insert(0) += 1;
    }

    let layout = IndexLayout::at_cache_root("cache");
    let start = Instant::now();
    let stats = build_index(&layout, &nodes).map_err(|error| error.to_string())?;
    let build_ms = millis(start.elapsed());
    let meta = layout.read_meta().map_err(|error| error.to_string())?;
    let dict = PathDictionary::read(&layout.dict_path()).map_err(|error| error.to_string())?;

    let query_text = fs::read_to_string(&args.queries)
        .map_err(|error| format!("cannot read {}: {error}", args.queries.display()))?;
    let queries = parse_queries(&query_text)?;
    validate_queries(&queries, &node_paths)?;
    let mut subset_counts: BTreeMap<String, usize> = BTreeMap::new();
    for query in &queries {
        *subset_counts.entry(query.subset.clone()).or_insert(0) += 1;
    }
    if subset_counts.get("fuzzy") != Some(&100)
        || subset_counts.get("lexical") != Some(&80)
        || subset_counts.get("semantic") != Some(&70)
        || queries.len() != 250
    {
        return Err(format!(
            "query set must be 250 = 100 fuzzy + 80 lexical + 70 semantic; got {:?}",
            subset_counts
        ));
    }

    // Warm up the index/page cache before timed query loops.
    for query in queries.iter().take(8) {
        let _ = recall(&layout, &query.query, RecallOptions::default())
            .map_err(|error| error.to_string())?;
    }

    let mut p8 = P8Report {
        armed: !planted.is_empty(),
        secrets_checked: planted.len(),
        ..Default::default()
    };
    if planted.is_empty() {
        p8.notes
            .push("planted secrets not armed (pass --plant-secrets via run.sh)".to_string());
    } else {
        check_p8(&layout, &nodes, &dict, &planted, &mut p8)?;
    }

    let limit = args.limit;
    let mut evaluation: BTreeMap<String, BTreeMap<String, Metrics>> = BTreeMap::new();
    let modes = [Mode::ForcedFuzzy, Mode::ForcedLexical, Mode::Auto];
    for subset in ["fuzzy", "lexical"] {
        let subset_queries: Vec<&QuerySpec> = queries
            .iter()
            .filter(|query| query.subset == subset)
            .collect();
        let mut mode_map: BTreeMap<String, Metrics> = BTreeMap::new();
        for mode in modes {
            let mut latencies: Vec<f64> = Vec::with_capacity(subset_queries.len());
            let mut hits5 = 0usize;
            let mut hits10 = 0usize;
            let mut rr_sum = 0.0f64;
            let mut zero_results = 0usize;
            let mut route_used: BTreeMap<String, usize> = BTreeMap::new();
            for query in &subset_queries {
                let expected: BTreeSet<&str> = query.expected.iter().map(String::as_str).collect();
                let started = Instant::now();
                let result = recall(
                    &layout,
                    &query.query,
                    RecallOptions {
                        limit,
                        route: mode.route(),
                    },
                )
                .map_err(|error| format!("{} ({}): {error}", query.id, query.query))?;
                latencies.push(millis(started.elapsed()));
                for used in &result.route_used {
                    *route_used.entry(used.as_str().to_string()).or_insert(0) += 1;
                }
                if result.cards.is_empty() {
                    zero_results += 1;
                }
                let hit5 = result
                    .cards
                    .iter()
                    .take(5)
                    .any(|card| expected.contains(card.cell_path.as_str()));
                let hit10 = result
                    .cards
                    .iter()
                    .take(10)
                    .any(|card| expected.contains(card.cell_path.as_str()));
                if hit5 {
                    hits5 += 1;
                }
                if hit10 {
                    hits10 += 1;
                }
                if let Some(rank) = result
                    .cards
                    .iter()
                    .position(|card| expected.contains(card.cell_path.as_str()))
                {
                    rr_sum += 1.0 / (rank as f64 + 1.0);
                }
                if !planted.is_empty() {
                    let json = serde_json::to_string(&result.cards).map_err(|e| e.to_string())?;
                    for secret in &planted {
                        if contains_secret_text(&json, secret) {
                            p8.leaks.push(format!(
                                "{} / {} leaked in card JSON",
                                query.id, query.query
                            ));
                        }
                    }
                }
            }
            let n = latencies.len();
            let metrics = Metrics {
                n,
                recall_at_5: ratio(hits5, n),
                recall_at_10: ratio(hits10, n),
                mrr: if n == 0 { 0.0 } else { rr_sum / n as f64 },
                mean_ms: mean(&latencies),
                p50_ms: percentile(&latencies, 0.50),
                p95_ms: percentile(&latencies, 0.95),
                zero_results,
                route_used,
            };
            mode_map.insert(mode.label().to_string(), metrics);
        }
        evaluation.insert(subset.to_string(), mode_map);
    }

    if !planted.is_empty() {
        // Query each planted secret directly through recall too: no card may contain it.
        for secret in &planted {
            let result = recall(
                &layout,
                secret,
                RecallOptions {
                    limit,
                    route: RecallRoute::Auto,
                },
            )
            .map_err(|error| format!("planted-secret query failed: {error}"))?;
            let json = serde_json::to_string(&result.cards).map_err(|e| e.to_string())?;
            if contains_secret_text(&json, secret) {
                p8.leaks
                    .push("planted secret leaked in direct recall card JSON".to_string());
            }
        }
        // Verify the planted corpus cells were classified as intended.
        check_planted_cells(&nodes, &planted, &mut p8)?;
        p8.ok = p8.leaks.is_empty() && p8.failed_checks.is_empty();
    } else {
        p8.ok = false;
    }

    let synthetic = if args.skip_synthetic {
        None
    } else {
        Some(run_synthetic_fuzzy(
            args.synthetic_paths,
            args.synthetic_runs,
        )?)
    };
    let lexical_latency = evaluation
        .get("lexical")
        .and_then(|modes| modes.get("forced_lexical"))
        .map(|metrics| LexicalLatency {
            source: "forced lexical over the 80 lexical-subset queries (fixture corpus)"
                .to_string(),
            n: metrics.n,
            mean_ms: metrics.mean_ms,
            p50_ms: metrics.p50_ms,
            p95_ms: metrics.p95_ms,
        });

    let mut gates: Vec<GateResult> = Vec::new();
    let fuzzy_forced = evaluation
        .get("fuzzy")
        .and_then(|modes| modes.get("forced_fuzzy"))
        .cloned();
    let lexical_forced = evaluation
        .get("lexical")
        .and_then(|modes| modes.get("forced_lexical"))
        .cloned();
    if let Some(metrics) = &fuzzy_forced {
        gates.push(gate_ge(
            "fuzzy.recall@10",
            metrics.recall_at_10,
            FUZZY_GATE_RECALL10,
        ));
        gates.push(gate_ge(
            "fuzzy.recall@5",
            metrics.recall_at_5,
            FUZZY_GATE_RECALL5,
        ));
        gates.push(gate_ge("fuzzy.mrr", metrics.mrr, FUZZY_GATE_MRR));
    }
    if let Some(metrics) = &lexical_forced {
        gates.push(gate_ge(
            "lexical.recall@10",
            metrics.recall_at_10,
            LEXICAL_GATE_RECALL10,
        ));
        gates.push(gate_ge(
            "lexical.recall@5",
            metrics.recall_at_5,
            LEXICAL_GATE_RECALL5,
        ));
        gates.push(gate_ge("lexical.mrr", metrics.mrr, LEXICAL_GATE_MRR));
    }
    if let Some(synthetic) = &synthetic {
        gates.push(gate_le(
            "fuzzy.latency_p50_ms@300k",
            synthetic.aggregate.p50_ms,
            FUZZY_LATENCY_P50_MS,
        ));
        gates.push(gate_le(
            "fuzzy.latency_p95_ms@300k",
            synthetic.aggregate.p95_ms,
            FUZZY_LATENCY_P95_MS,
        ));
    }
    if let Some(lexical) = &lexical_latency {
        gates.push(gate_le(
            "lexical.latency_p50_ms",
            lexical.p50_ms,
            LEXICAL_LATENCY_P50_MS,
        ));
        gates.push(gate_le(
            "lexical.latency_p95_ms",
            lexical.p95_ms,
            LEXICAL_LATENCY_P95_MS,
        ));
    }
    gates.push(GateResult {
        name: "p8.index_and_cards".to_string(),
        measured: if p8.ok { 1.0 } else { 0.0 },
        target: "PASS (no planted secret in index/dictionary/cards)".to_string(),
        passed: p8.ok,
    });
    let gates_passed = gates.iter().all(|gate| gate.passed);

    let report = json!({
        "schema_version": SCHEMA_VERSION,
        "chunker_version": meta.chunker_version,
        "tantivy_version": meta.tantivy_version,
        "generated_at": codex_index::built_at_now(),
        "host": {
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "profile": if cfg!(debug_assertions) { "debug" } else { "release" },
        },
        "corpus": {
            "files": total_files,
            "parsed_files": parsed_files,
            "skipped_files": total_files.saturating_sub(parsed_files),
            "nodes": nodes.len(),
            "secret_nodes": secret_nodes,
            "domains": domains.len(),
            "dict_len": node_paths.len(),
            "by_extension": by_extension,
            "index_stats": stats,
            "build_ms": build_ms,
            "preview_cap_chars": RECALL_PREVIEW_MAX_CHARS,
        },
        "queries": {
            "total": queries.len(),
            "subset_counts": subset_counts,
            "semantic_status": "route not enabled (M3)",
            "expected_paths_validated": true,
        },
        "evaluation": evaluation,
        "semantic": {
            "not_enabled": true,
            "status": "route not enabled (M3)",
            "queries": 70,
        },
        "synthetic_fuzzy": synthetic,
        "lexical_latency": lexical_latency,
        "p8": p8,
        "gates": gates,
        "gates_passed": gates_passed,
        "limit": limit,
    });

    print_table(
        &report,
        &evaluation,
        &gates,
        synthetic.as_ref(),
        &lexical_latency,
        &p8,
    );

    if let Some(json_path) = &args.json_path {
        if let Some(parent) = json_path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let mut bytes = serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?;
        bytes.push(b'\n');
        fs::write(json_path, &bytes)
            .map_err(|error| format!("cannot write {}: {error}", json_path.display()))?;
        println!("JSON: {}", json_path.display());
    }

    Ok(Outcome { gates_passed })
}

#[derive(Debug, Default, Serialize)]
struct P8Report {
    armed: bool,
    secrets_checked: usize,
    secret_nodes: usize,
    dictionary_paths_only: bool,
    stored_documents_checked: usize,
    raw_index_files_checked: usize,
    planted_secret_nodes: usize,
    planted_embedded_nodes: usize,
    leaks: Vec<String>,
    failed_checks: Vec<String>,
    notes: Vec<String>,
    ok: bool,
}

#[derive(Debug, Clone, Serialize)]
struct LexicalLatency {
    source: String,
    n: usize,
    mean_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
struct SyntheticQuery {
    query: String,
    n: usize,
    mean_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
struct SyntheticAggregate {
    n: usize,
    mean_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
struct PrefilterReport {
    paths: usize,
    dictionary_bytes: usize,
    prefilter_bytes: usize,
    total_bytes: usize,
    build_ms: f64,
    build_wall_ms: f64,
    postings: usize,
    segments: usize,
    candidate_cap: usize,
    min_query_chars: usize,
}

#[derive(Debug, Clone, Serialize)]
struct SyntheticReport {
    paths: usize,
    runs_per_query: usize,
    prefilter: PrefilterReport,
    per_query: Vec<SyntheticQuery>,
    aggregate: SyntheticAggregate,
    fallback_queries: Vec<SyntheticQuery>,
}

fn parse_queries(text: &str) -> Result<Vec<QuerySpec>, String> {
    let mut queries = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let query: QuerySpec = serde_json::from_str(trimmed)
            .map_err(|error| format!("queries line {}: {error}", index + 1))?;
        queries.push(query);
    }
    Ok(queries)
}

fn validate_queries(queries: &[QuerySpec], node_paths: &BTreeSet<String>) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    let mut missing: Vec<String> = Vec::new();
    for query in queries {
        if !ids.insert(query.id.as_str()) {
            return Err(format!("duplicate query id {}", query.id));
        }
        let expected_prefix = match query.subset.as_str() {
            "fuzzy" => "F",
            "lexical" => "L",
            "semantic" => "S",
            other => return Err(format!("query {} has unknown subset {other}", query.id)),
        };
        if !query.id.starts_with(expected_prefix) {
            return Err(format!(
                "query id {} does not match subset {}",
                query.id, query.subset
            ));
        }
        if query.query.trim().is_empty() {
            return Err(format!("query {} has empty text", query.id));
        }
        if query.expected.is_empty() {
            return Err(format!("query {} has no expected path", query.id));
        }
        for expected in &query.expected {
            if !node_paths.contains(expected) {
                missing.push(format!("{} expects missing cell {expected}", query.id));
            }
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "{} broken expectation(s): {}",
            missing.len(),
            missing.join("; ")
        ));
    }
    Ok(())
}

fn run_synthetic_fuzzy(paths: usize, runs: usize) -> Result<SyntheticReport, String> {
    let mut generated = Vec::with_capacity(paths);
    for index in 0..paths {
        let project = index % 5000;
        let bucket = index % 7;
        generated.push(format!(
            "config.\"corpus/app-{bucket}/project-{project:04}/settings.toml\".key_{index:06}"
        ));
    }
    let dictionary = PathDictionary::from_paths(generated);
    let build_started = Instant::now();
    let stats = dictionary.prepare_fuzzy();
    let build_wall_ms = millis(build_started.elapsed());
    let prefilter = PrefilterReport {
        paths: stats.paths,
        dictionary_bytes: stats.dictionary_bytes,
        prefilter_bytes: stats.prefilter_bytes,
        total_bytes: stats.total_bytes,
        build_ms: stats.build_ms,
        build_wall_ms,
        postings: stats.postings,
        segments: stats.segments,
        candidate_cap: stats.candidate_cap,
        min_query_chars: stats.min_query_chars,
    };
    let queries = [
        "wrker_processes",
        "backup",
        "config.\"corpus/app-3/project-0042",
    ];
    let runs = runs.max(1);
    let mut per_query = Vec::new();
    let mut all_latencies = Vec::new();
    for query in queries {
        // One warm-up, discarded.
        let _ = fuzzy_match(&dictionary, query, 10);
        let mut latencies = Vec::with_capacity(runs);
        for _ in 0..runs {
            let started = Instant::now();
            let hits = fuzzy_match(&dictionary, query, 10);
            let elapsed = millis(started.elapsed());
            let _ = hits.len();
            latencies.push(elapsed);
            all_latencies.push(elapsed);
        }
        per_query.push(SyntheticQuery {
            query: query.to_string(),
            n: latencies.len(),
            mean_ms: mean(&latencies),
            p50_ms: percentile(&latencies, 0.50),
            p95_ms: percentile(&latencies, 0.95),
        });
    }
    // Short queries deliberately fall back to the full scan; time them separately and do not
    // fold them into the Annex I prefilter aggregate.
    let mut fallback_queries = Vec::new();
    for query in ["ab"] {
        let _ = fuzzy_match(&dictionary, query, 10);
        let mut latencies = Vec::with_capacity(runs);
        for _ in 0..runs {
            let started = Instant::now();
            let hits = fuzzy_match(&dictionary, query, 10);
            let elapsed = millis(started.elapsed());
            let _ = hits.len();
            latencies.push(elapsed);
        }
        fallback_queries.push(SyntheticQuery {
            query: query.to_string(),
            n: latencies.len(),
            mean_ms: mean(&latencies),
            p50_ms: percentile(&latencies, 0.50),
            p95_ms: percentile(&latencies, 0.95),
        });
    }
    Ok(SyntheticReport {
        paths: dictionary.len(),
        runs_per_query: runs,
        prefilter,
        per_query,
        aggregate: SyntheticAggregate {
            n: all_latencies.len(),
            mean_ms: mean(&all_latencies),
            p50_ms: percentile(&all_latencies, 0.50),
            p95_ms: percentile(&all_latencies, 0.95),
        },
        fallback_queries,
    })
}

fn plant_secrets(root: &Path) -> Result<Vec<String>, String> {
    let dashes = "-----";
    let sk = format!("{}-{}", "sk", "Q7".repeat(16));
    let ghp = format!("{}_{}", "ghp", "M3z".repeat(12));
    let akia = format!("{}{}", "AKIA", "7Q2Z".repeat(4));
    let pem = format!(
        "{dashes}BEGIN {kind}PRIVATE KEY{dashes}\n{}\n{dashes}END {kind}PRIVATE KEY{dashes}",
        "MIIEowIBAAKCAQEA7Q2Z9x3B",
        kind = "RSA "
    );
    let hex40 = format!("{}{}", "a1b2c3d4e5f60718", "90a1b2c3d4e5f60718a1b2c3d");
    let planted_dir = root.join("planted");
    fs::create_dir_all(&planted_dir).map_err(|error| error.to_string())?;
    let body = json!({
        "openai": sk,
        "github": ghp,
        "cloud": akia,
        "pem": pem,
        "digest": hex40,
        "banner": format!("prefix {sk} suffix"),
        "ordinary": "plain fixture note",
    });
    let mut bytes = serde_json::to_vec_pretty(&body).map_err(|error| error.to_string())?;
    bytes.push(b'\n');
    fs::write(planted_dir.join("planted-secrets.json"), bytes)
        .map_err(|error| error.to_string())?;

    let denylisted = planted_dir.join(".docker");
    fs::create_dir_all(&denylisted).map_err(|error| error.to_string())?;
    fs::write(
        denylisted.join("config.json"),
        format!("{{\"auth\": \"{}\"}}\n", ghp),
    )
    .map_err(|error| error.to_string())?;
    fs::write(
        planted_dir.join(".netrc"),
        format!("machine api.example.test\nlogin fixture\npassword {}\n", sk),
    )
    .map_err(|error| error.to_string())?;
    let fish_conf = root.join("config/fish/conf.d");
    fs::create_dir_all(&fish_conf).map_err(|error| error.to_string())?;
    fs::write(
        fish_conf.join("99-planted.fish"),
        format!(
            "set -gx OPENAI_API_KEY {}\nset -gx PLANTED_DIGEST {}\nset -gx PLANTED_NOTE \"prefix {} suffix\"\n",
            sk, hex40, ghp
        ),
    )
    .map_err(|error| error.to_string())?;
    Ok(vec![sk, ghp, akia, pem, hex40])
}

fn check_p8(
    layout: &IndexLayout,
    nodes: &[IndexNode],
    dict: &PathDictionary,
    planted: &[String],
    report: &mut P8Report,
) -> Result<(), String> {
    report.secret_nodes = nodes.iter().filter(|node| node.secret).count();
    report.dictionary_paths_only = !dict.as_slice().iter().any(|path| {
        planted
            .iter()
            .any(|secret| contains_secret_text(path, secret))
    });
    if !report.dictionary_paths_only {
        report
            .failed_checks
            .push("dictionary contains a planted secret".to_string());
    }
    let node_dump = serde_json::to_string(nodes).map_err(|error| error.to_string())?;
    for secret in planted {
        if contains_secret_text(&node_dump, secret) {
            report
                .leaks
                .push("planted secret leaked in IndexNode dump".to_string());
        }
    }
    let meta_bytes = fs::read(layout.meta_path()).map_err(|error| error.to_string())?;
    let dict_bytes = fs::read(layout.dict_path()).map_err(|error| error.to_string())?;
    for secret in planted {
        if contains_secret_text(&String::from_utf8_lossy(&meta_bytes), secret)
            || contains_secret_text(&String::from_utf8_lossy(&dict_bytes), secret)
        {
            report
                .leaks
                .push("planted secret leaked in meta.json or paths.dict".to_string());
        }
    }

    let index = Index::open_in_dir(layout.tantivy_dir()).map_err(|error| error.to_string())?;
    let schema = index.schema();
    let reader = index.reader().map_err(|error| error.to_string())?;
    let searcher = reader.searcher();
    let top = searcher
        .search(
            &AllQuery,
            &TopDocs::with_limit(nodes.len() + 100).order_by_score(),
        )
        .map_err(|error| error.to_string())?;
    for (_score, address) in top {
        let document: TantivyDocument = searcher.doc(address).map_err(|error| error.to_string())?;
        let json = document.to_json(&schema);
        report.stored_documents_checked += 1;
        for secret in planted {
            if contains_secret_text(&json, secret) {
                report
                    .leaks
                    .push("planted secret leaked in a stored document".to_string());
            }
        }
    }

    let raw_files = collect_files(layout.index_root())?;
    report.raw_index_files_checked = raw_files.len();
    for file in raw_files {
        let bytes = fs::read(&file).map_err(|error| error.to_string())?;
        for secret in planted {
            if contains_bytes(&bytes, secret.as_bytes())
                || contains_bytes(&bytes, json_escaped_secret(secret).as_bytes())
            {
                report.leaks.push(format!(
                    "planted secret bytes found in index file {}",
                    file.display()
                ));
            }
        }
    }
    Ok(())
}

fn check_planted_cells(
    nodes: &[IndexNode],
    planted: &[String],
    report: &mut P8Report,
) -> Result<(), String> {
    let by_path: BTreeMap<&str, &IndexNode> = nodes
        .iter()
        .map(|node| (node.cell_path.as_str(), node))
        .collect();
    let planted_json = "config.\"corpus/planted/planted-secrets.json\"";
    for key in ["openai", "github", "cloud", "pem", "digest"] {
        let path = format!("{planted_json}.{key}");
        if let Some(node) = by_path.get(path.as_str()) {
            if node.secret {
                report.planted_secret_nodes += 1;
            } else {
                report
                    .failed_checks
                    .push(format!("planted {key} is not marked secret"));
            }
        } else {
            report
                .failed_checks
                .push(format!("planted cell {path} missing"));
        }
    }
    let banner_path = format!("{planted_json}.banner");
    if let Some(node) = by_path.get(banner_path.as_str()) {
        if node.secret {
            report
                .failed_checks
                .push("embedded-secret banner node must remain indexable (not secret)".to_string());
        } else if !node.value_preview.contains("<REDACTED:secret>") {
            report.failed_checks.push(
                "embedded-secret banner preview does not contain <REDACTED:secret>".to_string(),
            );
        } else {
            report.planted_embedded_nodes += 1;
        }
    } else {
        report
            .failed_checks
            .push("planted banner cell missing".to_string());
    }
    let docker = "config.\"corpus/planted/.docker/config.json\".auth";
    match by_path.get(docker) {
        Some(node) if node.secret => report.planted_secret_nodes += 1,
        Some(_) => report
            .failed_checks
            .push("denylisted .docker/config.json auth node is not secret".to_string()),
        None => report
            .failed_checks
            .push("denylisted .docker/config.json node missing".to_string()),
    }
    let fish_key = "config.\"corpus/config/fish/conf.d/99-planted.fish\".OPENAI_API_KEY";
    match by_path.get(fish_key) {
        Some(node) if node.secret => report.planted_secret_nodes += 1,
        Some(_) => report
            .failed_checks
            .push("planted fish OPENAI_API_KEY node is not secret".to_string()),
        None => report
            .failed_checks
            .push("planted fish OPENAI_API_KEY node missing".to_string()),
    }
    let _ = planted;
    let scrubber = SecretScrubber::new();
    if scrubber
        .is_secret_path(Path::new("corpus/planted/.netrc"))
        .is_some()
    {
        // `.netrc` is denylisted by codex-redact; the file itself is not one of the M2 adapters
        // and must not appear in the index.
    } else {
        report
            .failed_checks
            .push(".netrc denylist classification missing".to_string());
    }
    Ok(())
}

fn collect_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    collect_files_into(root, &mut files)?;
    files.sort();
    Ok(files)
}

fn collect_files_into(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let metadata = fs::metadata(root).map_err(|error| error.to_string())?;
    if metadata.is_file() {
        out.push(root.to_path_buf());
        return Ok(());
    }
    if !metadata.is_dir() {
        return Ok(());
    }
    let mut children: Vec<PathBuf> = fs::read_dir(root)
        .map_err(|error| error.to_string())?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    children.sort();
    for child in children {
        collect_files_into(&child, out)?;
    }
    Ok(())
}

fn count_files(root: &Path) -> Result<usize, String> {
    Ok(collect_files(root)?.len())
}

fn contains_secret_text(text: &str, secret: &str) -> bool {
    text.contains(secret) || text.contains(&json_escaped_secret(secret))
}

fn json_escaped_secret(secret: &str) -> String {
    serde_json::to_string(secret)
        .unwrap_or_default()
        .trim_matches('"')
        .to_string()
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn gate_ge(name: &str, measured: f64, target: f64) -> GateResult {
    GateResult {
        name: name.to_string(),
        measured,
        target: format!("≥ {target:.2}"),
        passed: measured >= target,
    }
}

fn gate_le(name: &str, measured: f64, target: f64) -> GateResult {
    GateResult {
        name: name.to_string(),
        measured,
        target: format!("≤ {target:.1} ms"),
        passed: measured <= target,
    }
}

fn ratio(count: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        count as f64 / total as f64
    }
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn percentile(values: &[f64], fraction: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let rank = fraction * (sorted.len() - 1) as f64;
    let lower = rank.floor() as usize;
    let upper = rank.ceil() as usize;
    if lower == upper {
        sorted[lower]
    } else {
        let weight = rank - lower as f64;
        sorted[lower] * (1.0 - weight) + sorted[upper] * weight
    }
}

fn millis(duration: std::time::Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn print_table(
    report: &serde_json::Value,
    evaluation: &BTreeMap<String, BTreeMap<String, Metrics>>,
    gates: &[GateResult],
    synthetic: Option<&SyntheticReport>,
    lexical_latency: &Option<LexicalLatency>,
    p8: &P8Report,
) {
    println!(
        "M2 recall evaluation (schema v{}, tantivy {})",
        report["schema_version"], report["tantivy_version"]
    );
    println!(
        "corpus: {} files ({} parsed, {} skipped), {} nodes ({} secret), {} domains, {} dictionary paths, build {:.2} ms",
        report["corpus"]["files"],
        report["corpus"]["parsed_files"],
        report["corpus"]["skipped_files"],
        report["corpus"]["nodes"],
        report["corpus"]["secret_nodes"],
        report["corpus"]["domains"],
        report["corpus"]["dict_len"],
        report["corpus"]["build_ms"].as_f64().unwrap_or_default(),
    );
    println!(
        "queries: {} (fuzzy {}, lexical {}, semantic {}) — semantic: route not enabled (M3)",
        report["queries"]["total"],
        report["queries"]["subset_counts"]["fuzzy"],
        report["queries"]["subset_counts"]["lexical"],
        report["queries"]["subset_counts"]["semantic"],
    );
    println!(
        "\n{:<8} {:<14} {:>4} {:>9} {:>10} {:>7} {:>8} {:>8} {:>8} {:>6}",
        "subset",
        "mode",
        "n",
        "recall@5",
        "recall@10",
        "MRR",
        "mean_ms",
        "p50_ms",
        "p95_ms",
        "zero"
    );
    for (subset, modes) in evaluation {
        for (mode, metrics) in modes {
            println!(
                "{:<8} {:<14} {:>4} {:>9.4} {:>10.4} {:>7.4} {:>8.3} {:>8.3} {:>8.3} {:>6}",
                subset,
                mode,
                metrics.n,
                metrics.recall_at_5,
                metrics.recall_at_10,
                metrics.mrr,
                metrics.mean_ms,
                metrics.p50_ms,
                metrics.p95_ms,
                metrics.zero_results
            );
        }
    }
    if let Some(synthetic) = synthetic {
        println!(
            "\nsynthetic fuzzy: {} paths, {} runs/query; aggregate mean {:.3} ms, p50 {:.3} ms, p95 {:.3} ms",
            synthetic.paths,
            synthetic.runs_per_query,
            synthetic.aggregate.mean_ms,
            synthetic.aggregate.p50_ms,
            synthetic.aggregate.p95_ms
        );
        println!(
            "  prefilter: build {:.3} ms (wall {:.3} ms), dict {:.1} MiB + prefilter {:.1} MiB = {:.1} MiB; postings {}, segments {}, cap {}, min_query_chars {}",
            synthetic.prefilter.build_ms,
            synthetic.prefilter.build_wall_ms,
            synthetic.prefilter.dictionary_bytes as f64 / (1024.0 * 1024.0),
            synthetic.prefilter.prefilter_bytes as f64 / (1024.0 * 1024.0),
            synthetic.prefilter.total_bytes as f64 / (1024.0 * 1024.0),
            synthetic.prefilter.postings,
            synthetic.prefilter.segments,
            synthetic.prefilter.candidate_cap,
            synthetic.prefilter.min_query_chars
        );
        for query in &synthetic.per_query {
            println!(
                "  {:<40} mean {:.3} ms p50 {:.3} ms p95 {:.3} ms (n={})",
                query.query, query.mean_ms, query.p50_ms, query.p95_ms, query.n
            );
        }
        for query in &synthetic.fallback_queries {
            println!(
                "  fallback {:<31} mean {:.3} ms p50 {:.3} ms p95 {:.3} ms (n={}) [full scan, excluded from gate aggregate]",
                query.query, query.mean_ms, query.p50_ms, query.p95_ms, query.n
            );
        }
    }
    if let Some(lexical) = lexical_latency {
        println!(
            "lexical latency run over corpus ({}): n={} mean {:.3} ms p50 {:.3} ms p95 {:.3} ms",
            lexical.source, lexical.n, lexical.mean_ms, lexical.p50_ms, lexical.p95_ms
        );
        println!(
            "  note: the fixture corpus is small; the lexical p95 is measured on this corpus only"
        );
    }
    println!(
        "\nP8: armed={} secrets_checked={} secret_nodes={} planted_secret_nodes={} planted_embedded_nodes={} stored_docs={} raw_files={} ok={}",
        p8.armed,
        p8.secrets_checked,
        p8.secret_nodes,
        p8.planted_secret_nodes,
        p8.planted_embedded_nodes,
        p8.stored_documents_checked,
        p8.raw_index_files_checked,
        p8.ok
    );
    for leak in &p8.leaks {
        println!("  LEAK: {leak}");
    }
    for failed in &p8.failed_checks {
        println!("  P8 FAILED CHECK: {failed}");
    }
    println!("\ngates:");
    for gate in gates {
        println!(
            "  {:<28} measured {:>10.4}  target {:<45} {}",
            gate.name,
            gate.measured,
            gate.target,
            if gate.passed { "PASS" } else { "FAIL" }
        );
    }
    println!(
        "\noverall: {}",
        if gates.iter().all(|gate| gate.passed) {
            "PASS"
        } else {
            "FAIL"
        }
    );
}
