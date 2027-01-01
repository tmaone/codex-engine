//! M3 semantic evaluation harness (T145; M3-DoR D6): scores BM25-only (`--mode lexical`) vs
//! hybrid (`lexical` + dense RRF) on the frozen subset (`eval/semantic/subset.json`) over the
//! cards-full corpus, measures warm latency and cold load, and — with `--idle` — observes the
//! embedder idle unload and the idle RSS.
//!
//! The corpus is the finished `cards-full` release (3,539 cards, one per snapshot+program). The
//! lexical index is built over the same cards with the **card id** as the cell path and the
//! dense sidecar over the same card ids, so the two lists share ids and RRF overlap is real.
//!
//! Run via `eval/semantic/run.sh`; flags:
//!   --release <jsonl>     the cards-full records (required)
//!   --subset <json>       the frozen subset (required)
//!   --cache-dir <dir>     where the eval index lives (default: a temp dir)
//!   --embedder real|tiny  OrtEmbedder (default) or the hermetic TinyEmbedder
//!   --limit <n>           results requested (default 10)
//!   --rebuild             rebuild the lexical index and the sidecar even when present
//!   --idle                idle-RSS mode: load, query once, wait for the 300 s embedder unload
//!   --idle-wait <secs>    cap on the idle wait (default 420)
//!   --json <path>         write the report JSON there as well as stdout
//!   --quiet               suppress the human table

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

use codex_index::cards::{card_nodes, card_units, load_cards_full, program_of};
use codex_index::hybrid::{HybridResult, RecallMode, hybrid_recall};
use codex_index::semantic::{build_semantic, open_active, semantic_root};
use codex_index::{IndexLayout, build_index};
use codex_models::{ModelRuntime, OrtEmbedder, TinyEmbedder};
use serde::Serialize;
use serde_json::json;

/// The pre-stated gate (eval/semantic/GATE.md, frozen before the run).
const GATE_MARGIN_PP: f64 = 10.0;
const GATE_P50_MS: f64 = 90.0;
const GATE_IDLE_RSS_MB: f64 = 60.0;

#[derive(Debug, Serialize)]
struct Metrics {
    n: usize,
    recall_at_1: f64,
    recall_at_5: f64,
    recall_at_10: f64,
    ndcg_at_10: f64,
    mrr: f64,
}

#[derive(Debug, Serialize)]
struct ModeReport {
    overall: Metrics,
    capability: Metrics,
    intent: Metrics,
}

#[derive(Debug, Clone)]
struct Query {
    class: String,
    query: String,
    judged: Vec<String>,
}

fn parse_subset(path: &Path) -> Result<(Vec<Query>, serde_json::Value), String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("cannot parse {}: {e}", path.display()))?;
    let mut queries = Vec::new();
    for item in value
        .get("queries")
        .and_then(serde_json::Value::as_array)
        .ok_or("subset has no queries array")?
    {
        let judged: Vec<String> = item
            .get("judged")
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        queries.push(Query {
            class: item
                .get("class")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            query: item
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            judged,
        });
    }
    Ok((queries, value))
}

fn dcg_at(gains: &[f64], k: usize) -> f64 {
    let mut score = 0.0;
    for (index, gain) in gains.iter().take(k).enumerate() {
        score += gain / ((index as f64 + 2.0).log2());
    }
    score
}

/// Fold one query's ranked ids (card ids, in order) into the per-query metrics.
fn score_query(ranked: &[String], query: &Query) -> (f64, f64, f64, f64, f64) {
    let judged: BTreeSet<&str> = query.judged.iter().map(String::as_str).collect();
    let programs: Vec<&str> = ranked.iter().map(|id| program_of(id)).collect();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut hits = [0usize; 3]; // @1, @5, @10
    let mut mrr = 0.0;
    let mut gains = Vec::with_capacity(programs.len());
    for (index, program) in programs.iter().enumerate() {
        // program-level relevance: the first card of a judged program is the hit; further cards
        // of the same program (another snapshot) do not count again (gain 0)
        let gained = judged.contains(program) && seen.insert(program);
        gains.push(if gained { 1.0 } else { 0.0 });
        if gained {
            if mrr == 0.0 {
                mrr = 1.0 / (index as f64 + 1.0);
            }
            for (slot, k) in [1usize, 5, 10].iter().enumerate() {
                if index < *k {
                    hits[slot] += 1;
                }
            }
        }
    }
    let total = judged.len().max(1) as f64;
    let recall = |hits: usize| hits as f64 / total;
    let dcg = dcg_at(&gains, 10);
    let ideal_gains: Vec<f64> = (0..judged.len().min(10)).map(|_| 1.0).collect();
    let idcg = dcg_at(&ideal_gains, 10);
    let ndcg = if idcg > 0.0 { dcg / idcg } else { 0.0 };
    (recall(hits[0]), recall(hits[1]), recall(hits[2]), ndcg, mrr)
}

fn summarise(rows: &[(f64, f64, f64, f64, f64)]) -> Metrics {
    let n = rows.len().max(1) as f64;
    Metrics {
        n: rows.len(),
        recall_at_1: rows.iter().map(|r| r.0).sum::<f64>() / n,
        recall_at_5: rows.iter().map(|r| r.1).sum::<f64>() / n,
        recall_at_10: rows.iter().map(|r| r.2).sum::<f64>() / n,
        ndcg_at_10: rows.iter().map(|r| r.3).sum::<f64>() / n,
        mrr: rows.iter().map(|r| r.4).sum::<f64>() / n,
    }
}

fn mode_report(queries: &[Query], ranked: &[Vec<String>]) -> ModeReport {
    let mut overall = Vec::new();
    let mut capability = Vec::new();
    let mut intent = Vec::new();
    for (query, ids) in queries.iter().zip(ranked) {
        let row = score_query(ids, query);
        overall.push(row);
        if query.class == "capability" {
            capability.push(row);
        } else {
            intent.push(row);
        }
    }
    ModeReport {
        overall: summarise(&overall),
        capability: summarise(&capability),
        intent: summarise(&intent),
    }
}

fn pct(sorted: &[f64], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = ((sorted.len() as f64 - 1.0) * fraction).round() as usize;
    sorted[rank.min(sorted.len() - 1)]
}

fn latency_summary(samples: &[f64]) -> serde_json::Value {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mean = if sorted.is_empty() {
        0.0
    } else {
        sorted.iter().sum::<f64>() / sorted.len() as f64
    };
    json!({
        "n": sorted.len(),
        "min": sorted.first().copied().unwrap_or(0.0),
        "p50": pct(&sorted, 0.5),
        "p95": pct(&sorted, 0.95),
        "max": sorted.last().copied().unwrap_or(0.0),
        "mean": mean,
    })
}

fn rss_kb() -> u64 {
    // macOS/Linux `ps -o rss=` is KiB; the harness measures its own resident set.
    let pid = std::process::id();
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output();
    match out {
        Ok(output) => String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<u64>()
            .unwrap_or(0),
        Err(_) => 0,
    }
}

fn dir_bytes(path: &Path) -> u64 {
    let mut total = 0;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += dir_bytes(&p);
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

struct Options {
    release: PathBuf,
    subset: PathBuf,
    cache_dir: PathBuf,
    embedder: String,
    limit: usize,
    rebuild: bool,
    idle: bool,
    idle_wait: u64,
    json_out: Option<PathBuf>,
    quiet: bool,
}

fn parse_args() -> Result<Options, String> {
    let mut release = None;
    let mut subset = None;
    let mut cache_dir = None;
    let mut embedder = "real".to_string();
    let mut limit = 10usize;
    let mut rebuild = false;
    let mut idle = false;
    let mut idle_wait = 420u64;
    let mut json_out = None;
    let mut quiet = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut next = |name: &str| -> Result<String, String> {
            args.next().ok_or_else(|| format!("{name} needs a value"))
        };
        match arg.as_str() {
            "--release" => release = Some(PathBuf::from(next("--release")?)),
            "--subset" => subset = Some(PathBuf::from(next("--subset")?)),
            "--cache-dir" => cache_dir = Some(PathBuf::from(next("--cache-dir")?)),
            "--embedder" => {
                embedder = next("--embedder")?;
                if embedder != "real" && embedder != "tiny" {
                    return Err("--embedder must be real or tiny".to_string());
                }
            }
            "--limit" => {
                limit = next("--limit")?
                    .parse()
                    .map_err(|_| "--limit must be a number")?;
            }
            "--rebuild" => rebuild = true,
            "--idle" => idle = true,
            "--idle-wait" => {
                idle_wait = next("--idle-wait")?
                    .parse()
                    .map_err(|_| "--idle-wait must be a number")?;
            }
            "--json" => json_out = Some(PathBuf::from(next("--json")?)),
            "--quiet" => quiet = true,
            other => return Err(format!("unknown flag {other}")),
        }
    }
    let cache_dir = match cache_dir {
        Some(dir) => dir,
        None => std::env::temp_dir().join(format!("codex-semantic-eval-{}", std::process::id())),
    };
    Ok(Options {
        release: release.ok_or("--release is required")?,
        subset: subset.ok_or("--subset is required")?,
        cache_dir,
        embedder,
        limit,
        rebuild,
        idle,
        idle_wait,
        json_out,
        quiet,
    })
}

fn make_runtime(kind: &str) -> Box<dyn ModelRuntime> {
    if kind == "tiny" {
        Box::new(TinyEmbedder::new())
    } else {
        Box::new(OrtEmbedder::from_env())
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("semantic_eval: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let opts = parse_args()?;
    let docs = load_cards_full(&opts.release).map_err(|e| e.to_string())?;
    let (queries, subset_value) = parse_subset(&opts.subset)?;
    if docs.is_empty() || queries.is_empty() {
        return Err("empty corpus or subset".to_string());
    }
    fs::create_dir_all(&opts.cache_dir).map_err(|e| e.to_string())?;
    let layout = IndexLayout::at_cache_root(opts.cache_dir.join("cards-eval"));
    let runtime = make_runtime(&opts.embedder);
    let started = Instant::now();

    // 1. the lexical index over the cards (cell path = card id)
    let meta_path = layout.meta_path();
    let mut index_built = false;
    if opts.rebuild || !meta_path.is_file() {
        let nodes = card_nodes(&docs);
        build_index(&layout, &nodes).map_err(|e| e.to_string())?;
        index_built = true;
    }
    let index_ms = started.elapsed().as_secs_f64() * 1000.0;

    // 2. the dense sidecar over the same card ids
    let mut sidecar_built = false;
    let mut sidecar_stats = json!(null);
    if opts.rebuild || open_active(&layout).map_err(|e| e.to_string())?.is_none() {
        let units = card_units(&docs);
        let stats = build_semantic(&layout, &units, "cards", runtime.as_ref())
            .map_err(|e| e.to_string())?;
        sidecar_built = true;
        sidecar_stats = serde_json::to_value(&stats).map_err(|e| e.to_string())?;
    }
    let build_ms = started.elapsed().as_secs_f64() * 1000.0;

    let namespace = open_active(&layout)
        .map_err(|e| e.to_string())?
        .ok_or("no active semantic namespace after the build")?;
    let sidecar_dir = namespace.dir.clone();
    let sidecar_bytes = dir_bytes(&sidecar_dir);
    let index_dir = layout.index_root().to_path_buf();
    let index_bytes = dir_bytes(&index_dir);
    let degraded = runtime.degradation().map(|d| d.reason);

    if opts.idle {
        return idle_measurement(
            &opts,
            &layout,
            runtime.as_ref(),
            &docs,
            &queries,
            &sidecar_stats,
        );
    }

    if let Some(reason) = &degraded {
        return Err(format!("the embedder is degraded: {reason}"));
    }

    // 3. lexical-only (BM25) over the subset
    let mut ranked_lexical: Vec<Vec<String>> = Vec::with_capacity(queries.len());
    let mut lexical_ms: Vec<f64> = Vec::with_capacity(queries.len());
    for query in &queries {
        let t = Instant::now();
        let result: HybridResult =
            hybrid_recall(&layout, &query.query, RecallMode::Lexical, opts.limit, None)
                .map_err(|e| e.to_string())?;
        lexical_ms.push(t.elapsed().as_secs_f64() * 1000.0);
        ranked_lexical.push(
            result
                .results
                .into_iter()
                .map(|c| c.card.cell_path)
                .collect(),
        );
    }

    // 4. hybrid: the first call is the cold load (session build on first embed)
    let t_cold = Instant::now();
    let first = hybrid_recall(
        &layout,
        &queries[0].query,
        RecallMode::Hybrid,
        opts.limit,
        Some(runtime.as_ref()),
    )
    .map_err(|e| e.to_string())?;
    let cold_ms = t_cold.elapsed().as_secs_f64() * 1000.0;
    if let Some(reason) = &first.degraded_reason {
        return Err(format!("the hybrid run degraded: {reason}"));
    }

    let mut ranked_hybrid: Vec<Vec<String>> = Vec::with_capacity(queries.len());
    let mut hybrid_ms: Vec<f64> = Vec::with_capacity(queries.len());
    let mut both_lists = 0usize;
    let mut dense_only = 0usize;
    let mut lexical_only = 0usize;
    let mut dense_unresolved_total = 0usize;
    let mut queries_intersect = 0usize;
    for query in &queries {
        let t = Instant::now();
        let result = hybrid_recall(
            &layout,
            &query.query,
            RecallMode::Hybrid,
            opts.limit,
            Some(runtime.as_ref()),
        )
        .map_err(|e| e.to_string())?;
        hybrid_ms.push(t.elapsed().as_secs_f64() * 1000.0);
        dense_unresolved_total += result.dense_unresolved;
        let mut query_intersects = false;
        for card in &result.results {
            let has_lexical = card.provenance.iter().any(|p| p.list == "lexical");
            let has_dense = card.provenance.iter().any(|p| p.list == "dense");
            if has_lexical && has_dense {
                query_intersects = true;
                both_lists += 1;
            } else if has_dense {
                dense_only += 1;
            } else {
                lexical_only += 1;
            }
        }
        if query_intersects {
            queries_intersect += 1;
        }
        ranked_hybrid.push(
            result
                .results
                .into_iter()
                .map(|c| c.card.cell_path)
                .collect(),
        );
    }

    let lexical_report = mode_report(&queries, &ranked_lexical);
    let hybrid_report = mode_report(&queries, &ranked_hybrid);
    let delta = |l: f64, h: f64| (h - l) * 100.0;
    let margin_pp = delta(
        lexical_report.overall.recall_at_5,
        hybrid_report.overall.recall_at_5,
    );

    let hybrid_latency = latency_summary(&hybrid_ms);
    let lexical_latency = latency_summary(&lexical_ms);
    let p50 = hybrid_latency["p50"].as_f64().unwrap_or(f64::INFINITY);

    let report = json!({
        "schema": "codex-m3-semantic-eval-v1",
        "date": iso_now(),
        "commit": git_head(),
        "host": host_facts(),
        "corpus": {
            "release": opts.release.display().to_string(),
            "cards": docs.len(),
            "programs": docs.iter().map(|d| d.program.as_str()).collect::<BTreeSet<_>>().len(),
            "snapshots": docs.iter().map(|d| d.snapshot.as_str()).collect::<BTreeSet<_>>().len(),
        },
        "subset": {
            "path": opts.subset.display().to_string(),
            "counts": subset_value.get("counts").cloned().unwrap_or(json!(null)),
        },
        "embedder": {"kind": opts.embedder, "contract_hash": runtime.contract_hash(), "degraded": degraded},
        "index": {"built": index_built, "bytes": index_bytes, "build_stage_ms": index_ms},
        "sidecar": {
            "built": sidecar_built,
            "units": namespace.meta.count,
            "namespace": namespace.name,
            "contract_hash": namespace.meta.contract_hash,
            "bytes": sidecar_bytes,
            "unit_kind": namespace.meta.unit_kind,
            "built_at": namespace.meta.built_at,
            "build_ms": namespace.meta.build_ms,
            "ms_per_unit": namespace.meta.ms_per_unit,
            "eval_self_recall_at_1": namespace.meta.eval_self_recall_at_1,
            "source_digest": namespace.meta.source_digest,
            "stats": sidecar_stats,
        },
        "limit": opts.limit,
        "metrics": {"lexical": lexical_report, "hybrid": hybrid_report},
        "delta_pp": {
            "recall_at_1": delta(lexical_report.overall.recall_at_1, hybrid_report.overall.recall_at_1),
            "recall_at_5": margin_pp,
            "recall_at_10": delta(lexical_report.overall.recall_at_10, hybrid_report.overall.recall_at_10),
            "ndcg_at_10": delta(lexical_report.overall.ndcg_at_10, hybrid_report.overall.ndcg_at_10),
            "mrr": delta(lexical_report.overall.mrr, hybrid_report.overall.mrr),
            "capability_recall_at_5": delta(lexical_report.capability.recall_at_5, hybrid_report.capability.recall_at_5),
            "intent_recall_at_5": delta(lexical_report.intent.recall_at_5, hybrid_report.intent.recall_at_5),
        },
        "provenance": {
            "queries_with_both_lists": queries_intersect,
            "results_both_lists": both_lists,
            "results_dense_only": dense_only,
            "results_lexical_only": lexical_only,
            "dense_unresolved_total": dense_unresolved_total,
        },
        "latency_ms": {
            "hybrid_warm": hybrid_latency,
            "lexical": lexical_latency,
            "hybrid_cold_ms": cold_ms,
        },
        "build_ms": build_ms,
        "gate": {
            "g1_margin_pp": {"threshold": GATE_MARGIN_PP, "measured": margin_pp, "pass": margin_pp >= GATE_MARGIN_PP},
            "g2_p50_ms": {"threshold": GATE_P50_MS, "measured": p50, "pass": p50 <= GATE_P50_MS},
            "g3_idle_rss_mb": {"threshold": GATE_IDLE_RSS_MB, "measured": null, "pass": null},
        },
    });

    if let Some(path) = &opts.json_out {
        fs::write(
            path,
            serde_json::to_string_pretty(&report).unwrap_or_default(),
        )
        .map_err(|e| e.to_string())?;
    }
    if !opts.quiet {
        print_table(&report);
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_default()
    );
    Ok(ExitCode::SUCCESS)
}

fn print_table(report: &serde_json::Value) {
    println!(
        "cards: {} · programs: {} · snapshots: {}",
        report["corpus"]["cards"], report["corpus"]["programs"], report["corpus"]["snapshots"]
    );
    println!("| mode | recall@1 | recall@5 | recall@10 | nDCG@10 | MRR |");
    for mode in ["lexical", "hybrid"] {
        let m = &report["metrics"][mode]["overall"];
        println!(
            "| {mode} | {:.4} | {:.4} | {:.4} | {:.4} | {:.4} |",
            m["recall_at_1"].as_f64().unwrap_or(0.0),
            m["recall_at_5"].as_f64().unwrap_or(0.0),
            m["recall_at_10"].as_f64().unwrap_or(0.0),
            m["ndcg_at_10"].as_f64().unwrap_or(0.0),
            m["mrr"].as_f64().unwrap_or(0.0)
        );
    }
    println!(
        "delta recall@5: {:+.2} pp (gate {:.0} pp) · p50 warm {:.1} ms (gate {:.0} ms) · cold {:.1} ms",
        report["gate"]["g1_margin_pp"]["measured"]
            .as_f64()
            .unwrap_or(0.0),
        GATE_MARGIN_PP,
        report["gate"]["g2_p50_ms"]["measured"]
            .as_f64()
            .unwrap_or(0.0),
        GATE_P50_MS,
        report["latency_ms"]["hybrid_cold_ms"]
            .as_f64()
            .unwrap_or(0.0),
    );
}

fn idle_measurement(
    opts: &Options,
    layout: &IndexLayout,
    runtime: &dyn ModelRuntime,
    docs: &[codex_index::cards::CardDoc],
    queries: &[Query],
    sidecar_stats: &serde_json::Value,
) -> Result<ExitCode, String> {
    // warm: load the embedder, touch the index and the sidecar with one hybrid query
    let _ = hybrid_recall(
        layout,
        &queries[0].query,
        RecallMode::Hybrid,
        opts.limit,
        Some(runtime),
    )
    .map_err(|e| e.to_string())?;
    let state_warm = runtime.state();
    let rss_warm_kb = rss_kb();
    let started = Instant::now();
    let mut state = runtime.tick(SystemTime::now());
    let mut unloaded_at = None;
    while started.elapsed().as_secs() < opts.idle_wait {
        std::thread::sleep(Duration::from_secs(15));
        state = runtime.tick(SystemTime::now());
        if !state.loaded {
            unloaded_at = Some(started.elapsed().as_secs());
            break;
        }
    }
    // a second tick after the drop: the idle rule must stay at 0 loaded
    let state_after = runtime.state();
    let rss_idle_kb = rss_kb();
    let waited = started.elapsed().as_secs();
    let report = json!({
        "schema": "codex-m3-idle-rss-v1",
        "date": iso_now(),
        "commit": git_head(),
        "host": host_facts(),
        "embedder": opts.embedder,
        "contract_hash": runtime.contract_hash(),
        "cards": docs.len(),
        "units": docs.len(),
        "index_dir": layout.index_root().display().to_string(),
        "index_bytes": dir_bytes(layout.index_root()),
        "sidecar_dir": semantic_root(layout).display().to_string(),
        "sidecar_bytes": dir_bytes(&semantic_root(layout)),
        "sidecar_stats": sidecar_stats,
        "warm": {"loaded": state_warm.loaded, "loads": state_warm.loads, "rss_kb": rss_warm_kb, "rss_mb": rss_warm_kb as f64 / 1024.0},
        "idle": {
            "loaded": state_after.loaded,
            "loads": state_after.loads,
            "unloads": state_after.unloads,
            "idle_unloads": state_after.idle_unloads,
            "idle_unload_secs": unloaded_at,
            "waited_s": waited,
            "rss_kb": rss_idle_kb,
            "rss_mb": rss_idle_kb as f64 / 1024.0,
        },
        "gate": {
            "g3_idle_rss_mb": {
                "threshold": GATE_IDLE_RSS_MB,
                "measured": rss_idle_kb as f64 / 1024.0,
                "observed_unload": !state_after.loaded && state_after.idle_unloads > 0,
                "pass": state_after.idle_unloads > 0 && !state_after.loaded && (rss_idle_kb as f64 / 1024.0) <= GATE_IDLE_RSS_MB,
            }
        }
    });
    let _ = state;
    if let Some(path) = &opts.json_out {
        fs::write(
            path,
            serde_json::to_string_pretty(&report).unwrap_or_default(),
        )
        .map_err(|e| e.to_string())?;
    }
    if !opts.quiet {
        println!(
            "idle RSS: warm {:.1} MB (loaded) → idle {:.1} MB (unloaded={}, idle_unloads={}, after {} s) · gate {:.0} MB",
            rss_warm_kb as f64 / 1024.0,
            rss_idle_kb as f64 / 1024.0,
            state_after.loaded,
            state_after.idle_unloads,
            waited,
            GATE_IDLE_RSS_MB
        );
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_default()
    );
    Ok(ExitCode::SUCCESS)
}

fn iso_now() -> String {
    // seconds since the epoch rendered as an ISO-8601 UTC stamp without external crates
    let secs = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // civil-from-days (Howard Hinnant's algorithm)
    let z = days as i64 + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if mth <= 2 { y + 1 } else { y };
    format!("{year:04}-{mth:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

fn git_head() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn host_facts() -> serde_json::Value {
    let cpu = std::process::Command::new("sysctl")
        .args(["-n", "machdep.cpu.brand_string"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let mem = std::process::Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let os = std::process::Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    json!({"cpu": cpu, "memsize_bytes": mem, "os": os, "arch": std::env::consts::ARCH})
}
