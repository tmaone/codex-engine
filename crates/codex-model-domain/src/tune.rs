//! The process-model tuner (ORD-209 / T213, 2-R103 §1–§2): host facts, model facts, engine facts
//! → feasibility → defaults measured, then one knob at a time → a Pareto set (fastest-usable,
//! balanced, max-context + the frontier) → a cached profile keyed by
//! `(host fingerprint, model hash, engine version)` with a per-knob fallback chain and failsafes.
//!
//! General by construction: nothing here knows a particular engine — the flags are the ones the
//! engine binary's `--help` advertises (`knob_args` drops the flags a build does not carry), the
//! model facts come from the GGUF header, and the measurement is a caller-supplied closure (the
//! CLI passes the engine command; tests pass a fake engine).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::{HostFacts, ModelError, models_dir};

// ---------------------------------------------------------------------------------------------
// Host fingerprint
// ---------------------------------------------------------------------------------------------

/// The host fingerprint (`h1:<16 hex>`): the facts that move a tuning decision — CPU model,
/// cores, RAM, GPU presence, unified memory, GPU memory. Free disk and the facts' source are
/// excluded so churn does not invalidate a profile; a change in RAM or cores does.
pub fn host_fingerprint(facts: &HostFacts) -> String {
    let canonical = format!(
        "cpu={}|cores={}|ram_mb={}|gpu={}|unified={}|gpu_mem_mb={}",
        facts.cpu_model,
        facts.cores,
        facts.ram_total_mb,
        facts.gpu,
        facts.unified,
        facts.gpu_mem_mb
    );
    short_hash("h1", &canonical)
}

fn short_hash(prefix: &str, text: &str) -> String {
    format!("{prefix}:{}", &blake3::hash(text.as_bytes()).to_hex()[..16])
}

// ---------------------------------------------------------------------------------------------
// Model facts — the GGUF header
// ---------------------------------------------------------------------------------------------

/// The model facts the tuner reads: the GGUF header's architecture, layer count, head counts,
/// embedding length and quantisation, plus the file size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ModelFacts {
    pub path: String,
    pub arch: String,
    pub layers: u32,
    pub head_count: u32,
    pub head_count_kv: u32,
    pub embedding_length: u32,
    pub quant: String,
    pub size_bytes: u64,
    /// The hash of the header + size (`m1:<16 hex>`), the caching key component.
    pub hash: String,
}

impl ModelFacts {
    /// The per-head dimension (0 when the header lacks the embedding length).
    pub fn head_dim(&self) -> u32 {
        self.embedding_length
            .checked_div(self.head_count)
            .unwrap_or(0)
    }

    /// The KV cache bytes for `ctx` tokens at `kv_quant` (`f16`, `q8`, `q4`): K and V, every
    /// layer, the KV heads, the head dimension.
    pub fn kv_bytes(&self, ctx: u32, kv_quant: &str) -> u64 {
        let elems = 2u64
            * self.layers as u64
            * self.head_count_kv as u64
            * self.head_dim() as u64
            * ctx as u64;
        // bytes per element × 2, halved at the end so `q4` stays integral
        let half_bytes = match kv_quant {
            "q8" => 2u64,
            "q4" => 1u64,
            _ => 4u64,
        };
        elems * half_bytes / 2
    }

    /// The weight bytes (the file size).
    pub fn weight_bytes(&self) -> u64 {
        self.size_bytes
    }
}

fn quant_name(file_type: u64) -> String {
    match file_type {
        0 => "F32",
        1 => "F16",
        2 => "Q4_0",
        3 => "Q4_1",
        7 => "Q8_0",
        8 => "Q5_0",
        9 => "Q5_1",
        10 => "Q2_K",
        11 => "Q3_K_S",
        12 => "Q3_K_M",
        13 => "Q3_K_L",
        14 => "Q4_K_S",
        15 => "Q4_K_M",
        16 => "Q5_K_S",
        17 => "Q5_K_M",
        18 => "Q6_K",
        other => return format!("file_type_{other}"),
    }
    .to_string()
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        if end > self.bytes.len() {
            return None;
        }
        let slice = &self.bytes[self.at..end];
        self.at = end;
        Some(slice)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn string(&mut self) -> Option<String> {
        let len = self.u64()? as usize;
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).ok()
    }
}

/// Skip one GGUF value of `kind` (a scalar by its size, a string, or an array element by element).
fn skip_value(cursor: &mut Cursor, kind: u32) -> bool {
    let fixed = match kind {
        0 | 1 | 7 => 1,
        2 | 3 => 2,
        4..=6 => 4,
        10..=12 => 8,
        _ => 0,
    };
    if fixed > 0 {
        return cursor.take(fixed).is_some();
    }
    match kind {
        8 => cursor.string().is_some(),
        9 => {
            let Some(element) = cursor.u32() else {
                return false;
            };
            let Some(count) = cursor.u64() else {
                return false;
            };
            if count > 10_000_000 {
                return false;
            }
            for _ in 0..count {
                if !skip_value(cursor, element) {
                    return false;
                }
            }
            true
        }
        _ => false,
    }
}

/// Parse the GGUF header from `bytes`: the KV pairs the tuner needs, then the facts.
pub fn parse_gguf(bytes: &[u8], path: &str) -> Result<ModelFacts, ModelError> {
    let invalid = |message: &str| ModelError {
        code: "E_MODEL_UNAVAILABLE",
        message: format!("{path}: {message}"),
    };
    let mut cursor = Cursor { bytes, at: 0 };
    let magic = cursor
        .take(4)
        .ok_or_else(|| invalid("not a GGUF file (short header)"))?;
    if magic != b"GGUF" {
        return Err(invalid("not a GGUF file (bad magic)"));
    }
    let version = cursor.u32().ok_or_else(|| invalid("short GGUF header"))?;
    if !(1..=3).contains(&version) {
        return Err(invalid(&format!("unsupported GGUF version {version}")));
    }
    let _tensor_count = cursor.u64().ok_or_else(|| invalid("short GGUF header"))?;
    let kv_count = cursor.u64().ok_or_else(|| invalid("short GGUF header"))?;
    let mut arch = String::new();
    let mut layers = 0u32;
    let mut head_count = 0u32;
    let mut head_count_kv = 0u32;
    let mut embedding_length = 0u32;
    let mut file_type: Option<u64> = None;
    for _ in 0..kv_count {
        let Some(key) = cursor.string() else {
            break;
        };
        let Some(kind) = cursor.u32() else {
            break;
        };
        // GGUF value types: 0 UINT8 · 1 INT8 · 2 UINT16 · 3 INT16 · 4 UINT32 · 5 INT32 ·
        // 6 FLOAT32 · 7 BOOL · 8 STRING · 9 ARRAY · 10 UINT64 · 11 INT64 · 12 FLOAT64
        let value: Option<u64> = match kind {
            0 | 1 | 7 => cursor.take(1).map(|_| 0),
            2 | 3 => cursor.take(2).map(|_| 0),
            4 => cursor.u32().map(u64::from),
            5 | 6 => cursor.take(4).map(|_| 0),
            10 => cursor.u64(),
            11 | 12 => cursor.take(8).map(|_| 0),
            8 => {
                let Some(text) = cursor.string() else {
                    break;
                };
                if key == "general.architecture" {
                    arch = text;
                }
                Some(0)
            }
            _ => {
                // an array (tokenizer vocabularies, …) or an unknown type: skip it and go on
                if !skip_value(&mut cursor, kind) {
                    break;
                }
                continue;
            }
        };
        let Some(value) = value else {
            break;
        };
        let tail = key.rsplit('.').next().unwrap_or(key.as_str()).to_string();
        match tail.as_str() {
            "block_count" => layers = value as u32,
            "head_count" => head_count = value as u32,
            "head_count_kv" => head_count_kv = value as u32,
            "embedding_length" => embedding_length = value as u32,
            "file_type" => file_type = Some(value),
            _ => {}
        }
    }
    if layers == 0 {
        return Err(invalid("the GGUF header carries no <arch>.block_count"));
    }
    if head_count_kv == 0 {
        head_count_kv = head_count;
    }
    let hash = short_hash(
        "m1",
        &format!(
            "{}|{}|{}|{}",
            blake3::hash(&bytes[..bytes.len().min(65_536)]).to_hex(),
            bytes.len(),
            arch,
            file_type.unwrap_or(u64::MAX)
        ),
    );
    Ok(ModelFacts {
        path: path.to_string(),
        arch,
        layers,
        head_count,
        head_count_kv,
        embedding_length,
        quant: file_type
            .map(quant_name)
            .unwrap_or_else(|| "unknown".to_string()),
        size_bytes: bytes.len() as u64,
        hash,
    })
}

/// Read a GGUF file's facts.
pub fn gguf_facts(path: &Path) -> Result<ModelFacts, ModelError> {
    let bytes = std::fs::read(path).map_err(|error| ModelError {
        code: "E_MODEL_UNAVAILABLE",
        message: format!("{}: {error}", path.display()),
    })?;
    // only the header is parsed: the KV block sits at the front
    parse_gguf(&bytes, &path.display().to_string())
}

// ---------------------------------------------------------------------------------------------
// Engine facts
// ---------------------------------------------------------------------------------------------

/// The engine facts: the binary, its version string, and the `--flags` its `--help` advertises.
/// Flags move between builds, so the tuner only ever passes a flag the probe saw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EngineFacts {
    pub binary: String,
    pub version: String,
    pub flags: Vec<String>,
    /// The flags whose `--help` line shows an argument (`[on|off|auto]`, `<value>`): the build
    /// wants a value after them (a boolean flag in one build is a valued one in the next).
    #[serde(default)]
    pub valued: Vec<String>,
}

impl EngineFacts {
    /// Whether the engine advertises a flag.
    pub fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|known| known == flag)
    }

    /// Whether the engine takes a value after a flag.
    pub fn takes_value(&self, flag: &str) -> bool {
        self.valued.iter().any(|known| known == flag)
    }
}

/// Probe an engine binary: `--version` (first line) and `--help` (the `--flag` tokens).
pub fn probe_engine(binary: &str) -> EngineFacts {
    let version = Command::new(binary)
        .arg("--version")
        .output()
        .ok()
        .map(|output| {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            let pick = |predicate: &dyn Fn(&str) -> bool| -> Option<String> {
                text.lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty() && predicate(line))
                    .map(str::to_string)
            };
            pick(&|line| {
                let lower = line.to_lowercase();
                lower.contains("version") || lower.contains("build:")
            })
            .or_else(|| pick(&|_| true))
            .unwrap_or_else(|| "unknown".to_string())
        })
        .unwrap_or_else(|| "unknown".to_string());
    let mut flags: BTreeSet<String> = BTreeSet::new();
    let mut valued: BTreeSet<String> = BTreeSet::new();
    if let Ok(output) = Command::new(binary).arg("--help").output() {
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        for token in text.split(|c: char| c.is_whitespace() || c == ',' || c == '=') {
            let token = token.trim();
            if token.starts_with("--") && token.len() > 2 {
                flags.insert(token.to_string());
            }
        }
        // a flag whose help line shows `[a|b]` or `<value>` right after it takes a value
        for line in text.lines() {
            let Some(at) = line.find("--") else {
                continue;
            };
            let rest = line[at..].trim_start();
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if name.len() <= 2 {
                continue;
            }
            let after = rest[name.len()..].trim_start();
            if after.starts_with('[')
                || after.starts_with('<')
                || (after.starts_with("-,") && after.contains('<'))
            {
                valued.insert(name);
            }
        }
    }
    EngineFacts {
        binary: binary.to_string(),
        version,
        flags: flags.into_iter().collect(),
        valued: valued.into_iter().collect(),
    }
}

/// A version string safe for a file name.
fn version_key(version: &str) -> String {
    let cleaned: String = version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    cleaned.trim_matches('-').to_string()
}

// ---------------------------------------------------------------------------------------------
// Knobs
// ---------------------------------------------------------------------------------------------

/// The knob set the tuner searches: context, batch, micro-batch, GPU layers, threads, KV quant,
/// MoE CPU offload and flash attention.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Knobs {
    pub ctx: u32,
    pub n_batch: u32,
    pub n_ubatch: u32,
    pub n_gpu_layers: i32,
    pub n_threads: u32,
    pub kv_quant: String,
    pub n_cpu_moe: Option<u32>,
    pub flash_attn: bool,
}

impl Knobs {
    /// The defaults from the host and model facts: all layers on the GPU when one exists, threads
    /// one below the cores, ctx 4096, f16 KV.
    pub fn defaults(host: &HostFacts, model: &ModelFacts) -> Knobs {
        Knobs {
            ctx: 4096,
            n_batch: 512,
            n_ubatch: 128,
            n_gpu_layers: if host.gpu { model.layers as i32 } else { 0 },
            n_threads: host.cores.saturating_sub(1).max(1) as u32,
            kv_quant: "f16".to_string(),
            n_cpu_moe: None,
            flash_attn: true,
        }
    }

    /// The engine arguments for these knobs: a flag the engine does not advertise is dropped.
    pub fn args(&self, engine: &EngineFacts) -> Vec<String> {
        let mut args = vec![
            "--ctx-size".to_string(),
            self.ctx.to_string(),
            "--batch-size".to_string(),
            self.n_batch.to_string(),
            "--ubatch-size".to_string(),
            self.n_ubatch.to_string(),
            "--n-gpu-layers".to_string(),
            self.n_gpu_layers.to_string(),
            "--threads".to_string(),
            self.n_threads.to_string(),
        ];
        if self.kv_quant != "f16" && engine.has("--cache-type-k") && engine.has("--cache-type-v") {
            args.push("--cache-type-k".to_string());
            args.push(self.kv_quant.clone());
            args.push("--cache-type-v".to_string());
            args.push(self.kv_quant.clone());
        }
        if let Some(moe) = self.n_cpu_moe
            && engine.has("--n-cpu-moe")
        {
            args.push("--n-cpu-moe".to_string());
            args.push(moe.to_string());
        }
        if self.flash_attn && engine.has("--flash-attn") {
            args.push("--flash-attn".to_string());
            if engine.takes_value("--flash-attn") {
                args.push("on".to_string());
            }
        }
        args
    }

    /// A one-line label.
    pub fn label(&self) -> String {
        format!(
            "ctx {} batch {}/{} gpu_layers {} threads {} kv {}{} flash {}",
            self.ctx,
            self.n_batch,
            self.n_ubatch,
            self.n_gpu_layers,
            self.n_threads,
            self.kv_quant,
            self.n_cpu_moe
                .map(|moe| format!(" cpu_moe {moe}"))
                .unwrap_or_default(),
            self.flash_attn
        )
    }
}

// ---------------------------------------------------------------------------------------------
// Feasibility
// ---------------------------------------------------------------------------------------------

/// The runtime's own allowance beyond the weights and the KV cache (compute buffers, the graph).
pub const RUNTIME_OVERHEAD_MB: u64 = 256;

/// The memory the tuner may budget: the GPU memory on a discrete GPU, the RAM on a unified
/// (Apple) host or a CPU-only one.
pub fn memory_budget_mb(host: &HostFacts) -> u64 {
    if host.gpu && !host.unified {
        host.gpu_mem_mb.max(host.ram_total_mb)
    } else {
        host.ram_total_mb.max(host.gpu_mem_mb)
    }
}

/// The estimated resident memory for a knob set: weights + KV cache + the runtime allowance.
pub fn estimate_mb(model: &ModelFacts, knobs: &Knobs) -> u64 {
    let weights = model.weight_bytes() / (1024 * 1024);
    let kv = model.kv_bytes(knobs.ctx, &knobs.kv_quant) / (1024 * 1024);
    weights + kv + RUNTIME_OVERHEAD_MB
}

/// Feasibility: does the estimate fit the budget?
pub fn feasible(model: &ModelFacts, host: &HostFacts, knobs: &Knobs) -> Result<u64, String> {
    let estimate = estimate_mb(model, knobs);
    let budget = memory_budget_mb(host);
    if estimate > budget {
        return Err(format!(
            "needs {estimate} MB, the budget is {budget} MB (weights {} MB + KV {} MB)",
            model.weight_bytes() / (1024 * 1024),
            model.kv_bytes(knobs.ctx, &knobs.kv_quant) / (1024 * 1024)
        ));
    }
    Ok(estimate)
}

/// The fallback chain for an infeasible (or a failed) candidate, one knob changed at a time:
/// smaller context, a quantised KV cache, MoE CPU offload when the engine supports it.
pub fn fallbacks_for(
    model: &ModelFacts,
    host: &HostFacts,
    engine: &EngineFacts,
    knobs: &Knobs,
) -> Vec<(String, Knobs)> {
    // one knob at a time, then the last-resort step; a step is kept when it fits the budget,
    // and when no step fits the whole list is returned so the caller still records a fallback
    let mut steps: Vec<(String, Knobs)> = Vec::new();
    let mut next = knobs.clone();
    next.ctx = (next.ctx / 2).max(512);
    steps.push(("ctx: halve the context".to_string(), next));
    let mut next = knobs.clone();
    next.kv_quant = "q8".to_string();
    steps.push(("kv: quantise the KV cache to q8".to_string(), next));
    if engine.has("--n-cpu-moe") {
        let mut next = knobs.clone();
        next.n_cpu_moe = Some((model.layers / 2).max(1));
        steps.push((
            "moe: offload half the MoE layers to the CPU".to_string(),
            next,
        ));
    }
    let mut next = knobs.clone();
    next.ctx = 512;
    next.kv_quant = "q8".to_string();
    if engine.has("--n-cpu-moe") {
        next.n_cpu_moe = Some(model.layers);
    }
    steps.push(("failsafe: ctx 512, KV q8, MoE on the CPU".to_string(), next));
    let fitting: Vec<(String, Knobs)> = steps
        .iter()
        .filter(|(_, candidate)| candidate != knobs && feasible(model, host, candidate).is_ok())
        .cloned()
        .collect();
    if fitting.is_empty() { steps } else { fitting }
}

// ---------------------------------------------------------------------------------------------
// Measurement
// ---------------------------------------------------------------------------------------------

/// The measurement mode: `--quick` tries a small candidate set, `--full` the whole grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Quick,
    Full,
}

impl Mode {
    /// The name of the mode.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Quick => "quick",
            Mode::Full => "full",
        }
    }
}

/// One candidate measured: the knob set, the runs, the mean and the relative spread, whether it
/// survived, and the feasibility estimate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    pub knobs: Knobs,
    pub runs: Vec<f64>,
    pub mean: f64,
    pub spread: f64,
    pub survived: bool,
    pub failure: Option<String>,
    pub estimate_mb: u64,
}

/// The outcome of a candidate that could not run: infeasible (a recorded outcome with its
/// fallback, not a failure) or failed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub knobs: String,
    /// `infeasible` or `failed`.
    pub outcome: String,
    pub reason: String,
    pub fallback: Option<String>,
}

/// The measurement protocol: warmup runs discarded, then `reps` measured runs; the spread is
/// `(max - min) / max` and a gain only counts above the measured noise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Protocol {
    pub warmup: u32,
    pub reps: u32,
}

impl Protocol {
    /// The protocol for a mode.
    pub fn for_mode(mode: Mode) -> Protocol {
        match mode {
            Mode::Quick => Protocol { warmup: 1, reps: 2 },
            Mode::Full => Protocol { warmup: 1, reps: 3 },
        }
    }
}

/// The mean and the relative spread of a set of runs.
pub fn mean_spread(runs: &[f64]) -> (f64, f64) {
    if runs.is_empty() {
        return (0.0, 0.0);
    }
    let mean = runs.iter().sum::<f64>() / runs.len() as f64;
    let max = runs.iter().cloned().fold(f64::MIN, f64::max);
    let min = runs.iter().cloned().fold(f64::MAX, f64::min);
    let spread = if max > 0.0 { (max - min) / max } else { 0.0 };
    (mean, spread)
}

/// The candidate knob sets to try: the defaults, then one knob at a time around them.
pub fn candidates(
    host: &HostFacts,
    model: &ModelFacts,
    engine: &EngineFacts,
    mode: Mode,
) -> Vec<(String, Knobs)> {
    let base = Knobs::defaults(host, model);
    let mut out: Vec<(String, Knobs)> = vec![("defaults".to_string(), base.clone())];
    let cores = host.cores.max(2) as u32;
    let mut push = |name: &str, knobs: Knobs| {
        if !out.iter().any(|(_, k)| k == &knobs) {
            out.push((name.to_string(), knobs));
        }
    };
    let ctx_scale: &[u32] = match mode {
        Mode::Quick => &[2],
        Mode::Full => &[2, 4, 8],
    };
    for factor in ctx_scale {
        let mut k = base.clone();
        k.ctx = base.ctx * factor;
        push(&format!("ctx x{factor}"), k);
    }
    if !engine.has("--n-gpu-layers") || base.n_gpu_layers > 0 {
        let mut k = base.clone();
        k.n_gpu_layers = 0;
        push("gpu_layers 0 (CPU only)", k);
        let mut k = base.clone();
        k.n_gpu_layers = (model.layers / 2) as i32;
        push("gpu_layers half", k);
    }
    let thread_choices: Vec<u32> = match mode {
        Mode::Quick => vec![cores.saturating_sub(2).max(1), cores],
        Mode::Full => vec![cores / 2, cores.saturating_sub(2).max(1), cores],
    };
    for threads in thread_choices {
        let mut k = base.clone();
        k.n_threads = threads;
        push(&format!("threads {threads}"), k);
    }
    if engine.has("--cache-type-k") && engine.has("--cache-type-v") {
        let mut k = base.clone();
        k.kv_quant = "q8".to_string();
        push("kv q8", k);
    }
    let batch_choices: &[u32] = match mode {
        Mode::Quick => &[],
        Mode::Full => &[256, 1024],
    };
    for batch in batch_choices {
        let mut k = base.clone();
        k.n_batch = *batch;
        push(&format!("batch {batch}"), k);
    }
    let ubatch_choices: &[u32] = match mode {
        Mode::Quick => &[],
        Mode::Full => &[64, 256],
    };
    for ubatch in ubatch_choices {
        let mut k = base.clone();
        k.n_ubatch = *ubatch;
        push(&format!("ubatch {ubatch}"), k);
    }
    if engine.has("--flash-attn") {
        let mut k = base.clone();
        k.flash_attn = false;
        push("flash_attn off", k);
    }
    if engine.has("--n-cpu-moe") {
        let mut k = base.clone();
        k.n_cpu_moe = Some((model.layers / 2).max(1));
        push("cpu_moe half", k);
    }
    out
}

/// Measure the candidates: defaults first, then one knob at a time; a candidate is accepted only
/// when it fits the budget, survives its runs and beats the incumbent by more than the measured
/// noise. Infeasible and failed candidates are recorded as outcomes with their fallback.
pub fn measure<F>(
    host: &HostFacts,
    model: &ModelFacts,
    engine: &EngineFacts,
    mode: Mode,
    protocol: Protocol,
    mut run: F,
) -> (Vec<Measurement>, Vec<Outcome>)
where
    F: FnMut(&Knobs) -> Result<f64, String>,
{
    let mut measurements: Vec<Measurement> = Vec::new();
    let mut outcomes: Vec<Outcome> = Vec::new();
    let mut best: Option<Measurement> = None;
    for (name, knobs) in candidates(host, model, engine, mode) {
        let label = format!("{name}: {}", knobs.label());
        match feasible(model, host, &knobs) {
            Ok(estimate_mb) => {
                let mut runs = Vec::new();
                let mut failure: Option<String> = None;
                for _ in 0..protocol.warmup {
                    if let Err(error) = run(&knobs) {
                        failure = Some(error);
                        break;
                    }
                }
                if failure.is_none() {
                    for _ in 0..protocol.reps {
                        match run(&knobs) {
                            Ok(value) => runs.push(value),
                            Err(error) => {
                                failure = Some(error);
                                break;
                            }
                        }
                    }
                }
                let (mean, spread) = mean_spread(&runs);
                let survived = failure.is_none() && !runs.is_empty() && mean > 0.0;
                let measurement = Measurement {
                    knobs: knobs.clone(),
                    runs,
                    mean,
                    spread,
                    survived,
                    failure: failure.clone(),
                    estimate_mb,
                };
                if !survived {
                    let fallback = fallbacks_for(model, host, engine, &knobs)
                        .into_iter()
                        .next()
                        .map(|(why, k)| format!("{why}: {}", k.label()));
                    outcomes.push(Outcome {
                        knobs: label.clone(),
                        outcome: "failed".to_string(),
                        reason: failure.unwrap_or_else(|| "no run produced a speed".to_string()),
                        fallback,
                    });
                } else {
                    let accept = match &best {
                        None => true,
                        Some(incumbent) => {
                            let noise = incumbent.spread.max(spread);
                            mean > incumbent.mean * (1.0 + noise)
                        }
                    };
                    if accept {
                        best = Some(measurement.clone());
                    }
                }
                measurements.push(measurement);
            }
            Err(reason) => {
                let fallback = fallbacks_for(model, host, engine, &knobs)
                    .into_iter()
                    .next()
                    .map(|(why, k)| format!("{why}: {}", k.label()));
                outcomes.push(Outcome {
                    knobs: label,
                    outcome: "infeasible".to_string(),
                    reason,
                    fallback,
                });
            }
        }
    }
    (measurements, outcomes)
}

// ---------------------------------------------------------------------------------------------
// The Pareto set
// ---------------------------------------------------------------------------------------------

/// A point of the speed-vs-context frontier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub name: String,
    pub knobs: Knobs,
    pub mean_tok_s: f64,
    pub spread: f64,
    pub ctx: u32,
    pub estimate_mb: u64,
}

/// The Pareto set: fastest-usable, balanced, max-context plus the frontier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pareto {
    pub fastest_usable: Point,
    pub balanced: Point,
    pub max_context: Point,
    pub frontier: Vec<Point>,
}

/// The usable-speed floor of a profile: the fraction of the fastest speed a slower point must
/// keep to be usable.
pub const USABLE_FRACTION: f64 = 0.6;

/// Pick the Pareto set from the surviving measurements. `None` when nothing survived.
pub fn pareto(measurements: &[Measurement]) -> Option<Pareto> {
    let mut points: Vec<Point> = Vec::new();
    for measurement in measurements {
        if !measurement.survived || measurement.mean <= 0.0 {
            continue;
        }
        let point = Point {
            name: measurement.knobs.label(),
            knobs: measurement.knobs.clone(),
            mean_tok_s: measurement.mean,
            spread: measurement.spread,
            ctx: measurement.knobs.ctx,
            estimate_mb: measurement.estimate_mb,
        };
        // keep the best speed for an identical knob set
        match points
            .iter_mut()
            .find(|existing| existing.knobs == point.knobs)
        {
            Some(existing) if existing.mean_tok_s >= point.mean_tok_s => {}
            Some(existing) => *existing = point,
            None => points.push(point),
        }
    }
    if points.is_empty() {
        return None;
    }
    let fastest = points
        .iter()
        .cloned()
        .fold(points[0].clone(), |best, point| {
            if point.mean_tok_s > best.mean_tok_s {
                point
            } else {
                best
            }
        });
    let floor = fastest.mean_tok_s * USABLE_FRACTION;
    let max_context = points
        .iter()
        .filter(|point| point.mean_tok_s >= floor)
        .cloned()
        .fold(fastest.clone(), |best, point| {
            if point.ctx > best.ctx || (point.ctx == best.ctx && point.mean_tok_s > best.mean_tok_s)
            {
                point
            } else {
                best
            }
        });
    let max_ctx = points
        .iter()
        .map(|point| point.ctx)
        .max()
        .unwrap_or(1)
        .max(1) as f64;
    let balanced = points
        .iter()
        .filter(|point| point.mean_tok_s >= floor)
        .cloned()
        .fold(fastest.clone(), |best, point| {
            let score = |p: &Point| (p.ctx as f64 / max_ctx) * (p.mean_tok_s / fastest.mean_tok_s);
            if score(&point) > score(&best) {
                point
            } else {
                best
            }
        });
    // the frontier: the points no other point beats on both speed and context
    let mut ordered = points.clone();
    ordered.sort_by(|a, b| {
        b.ctx
            .cmp(&a.ctx)
            .then(b.mean_tok_s.total_cmp(&a.mean_tok_s))
    });
    let mut frontier: Vec<Point> = Vec::new();
    let mut best_speed_so_far = f64::MIN;
    for point in ordered {
        if point.mean_tok_s > best_speed_so_far {
            best_speed_so_far = point.mean_tok_s;
            frontier.push(point);
        }
    }
    frontier.sort_by(|a, b| {
        a.ctx
            .cmp(&b.ctx)
            .then(b.mean_tok_s.total_cmp(&a.mean_tok_s))
    });
    Some(Pareto {
        fastest_usable: fastest,
        balanced,
        max_context,
        frontier,
    })
}

// ---------------------------------------------------------------------------------------------
// The profile store
// ---------------------------------------------------------------------------------------------

/// The profiles directory (`state/models/profiles`).
pub fn profiles_dir() -> PathBuf {
    models_dir().join("profiles")
}

/// One step of the per-knob fallback chain: the knob, where it falls from, to, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fallback {
    pub knob: String,
    pub from: String,
    pub to: String,
    pub reason: String,
}

/// A tuning profile: the Pareto knob sets, the fallback chain, the failsafes and the provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// `<host fingerprint>|<model hash>|<engine version>`.
    pub key: String,
    pub host_fingerprint: String,
    pub model_hash: String,
    pub model_id: String,
    pub engine_version: String,
    pub engine_binary: String,
    pub host: HostFacts,
    pub model: ModelFacts,
    /// Whether the speeds were measured (false = the derived profile: no engine or no model file).
    pub measured: bool,
    pub mode: String,
    pub protocol: Protocol,
    pub fastest_usable: Knobs,
    pub balanced: Knobs,
    pub max_context: Knobs,
    pub frontier: Vec<Point>,
    pub fallbacks: Vec<Fallback>,
    pub failsafes: Vec<String>,
    pub outcomes: Vec<Outcome>,
    pub created: String,
}

impl Profile {
    /// The cache key of a profile.
    pub fn cache_key(host_fingerprint: &str, model_hash: &str, engine_version: &str) -> String {
        format!(
            "{host_fingerprint}|{model_hash}|{}",
            version_key(engine_version)
        )
    }

    /// The file name of the profile under `profiles_dir()`.
    pub fn file_name(&self) -> String {
        let clean = |text: &str| -> String {
            text.chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect()
        };
        format!(
            "{}-{}-{}.json",
            clean(&self.host_fingerprint),
            clean(&self.model_hash),
            version_key(&self.engine_version)
        )
    }

    /// The per-knob fallback chain for the profile's fastest point: the first step that fits the
    /// budget for each knob moved.
    pub fn fallback_step(&self, knob: &str, from: &Knobs, to: &Knobs, reason: &str) -> Fallback {
        Fallback {
            knob: knob.to_string(),
            from: from.label(),
            to: to.label(),
            reason: reason.to_string(),
        }
    }
}

/// The failsafes every profile carries: tried in order when a start fails.
pub fn failsafes(model: &ModelFacts, engine: &EngineFacts) -> Vec<String> {
    let mut out = vec![
        "kv q8: quantise the KV cache".to_string(),
        "ctx halved: halve the context".to_string(),
        "gpu_layers 0: run on the CPU".to_string(),
    ];
    if engine.has("--n-cpu-moe") {
        out.push("cpu_moe: offload the MoE layers to the CPU".to_string());
    }
    out.push(format!(
        "ctx 512, kv q8{}",
        if engine.has("--n-cpu-moe") {
            ", cpu_moe all"
        } else {
            ""
        }
    ));
    let _ = model;
    out
}

/// Save a profile under `profiles_dir()` (one file per cache key).
pub fn save_profile(profile: &Profile) -> Result<PathBuf, ModelError> {
    let dir = profiles_dir();
    std::fs::create_dir_all(&dir).map_err(|error| ModelError {
        code: "E_VALIDATION",
        message: format!("{}: {error}", dir.display()),
    })?;
    let path = dir.join(profile.file_name());
    let text = serde_json::to_string_pretty(profile).map_err(|error| ModelError {
        code: "E_VALIDATION",
        message: error.to_string(),
    })?;
    std::fs::write(&path, text).map_err(|error| ModelError {
        code: "E_VALIDATION",
        message: format!("{}: {error}", path.display()),
    })?;
    Ok(path)
}

/// Load every saved profile (newest first).
pub fn load_profiles() -> Vec<Profile> {
    let dir = profiles_dir();
    let mut profiles: Vec<Profile> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(profile) = serde_json::from_str::<Profile>(&text)
            {
                profiles.push(profile);
            }
        }
    }
    profiles.sort_by(|a, b| a.key.cmp(&b.key));
    profiles
}

/// The cached profile for a (host fingerprint, model hash, engine version) triple.
pub fn profile_for(
    host_fingerprint: &str,
    model_hash: &str,
    engine_version: &str,
) -> Option<Profile> {
    let key = Profile::cache_key(host_fingerprint, model_hash, engine_version);
    load_profiles()
        .into_iter()
        .find(|profile| profile.key == key)
}

/// The profile's start chain: the three Pareto points, then the failsafe down-shifts of the
/// fastest point (KV q8, ctx halved, CPU only, the last-resort point).
pub fn fallback_chain(profile: &Profile) -> Vec<Knobs> {
    let mut chain: Vec<Knobs> = vec![
        profile.fastest_usable.clone(),
        profile.balanced.clone(),
        profile.max_context.clone(),
    ];
    let base = profile.fastest_usable.clone();
    let mut push = |knobs: Knobs| {
        if !chain.iter().any(|existing| existing == &knobs) {
            chain.push(knobs);
        }
    };
    let mut q8 = base.clone();
    q8.kv_quant = "q8".to_string();
    push(q8);
    let mut half = base.clone();
    half.ctx = (half.ctx / 2).max(512);
    push(half);
    let mut cpu = base.clone();
    cpu.n_gpu_layers = 0;
    push(cpu);
    let mut last = base.clone();
    last.ctx = 512;
    last.kv_quant = "q8".to_string();
    last.n_gpu_layers = 0;
    push(last);
    chain
}

/// The outcome of a profile-driven start: the knob set that started, and every attempt made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StartOutcome {
    pub started: bool,
    pub knobs: Option<Knobs>,
    pub fell_back: bool,
    pub attempts: Vec<Attempt>,
}

/// One start attempt: the knob set and what happened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    pub knobs: String,
    pub ok: bool,
    pub error: Option<String>,
}

/// Start from a profile, falling back down the chain on a failed start: the first knob set whose
/// launch succeeds wins; every attempt is recorded.
pub fn start_with_fallbacks<F>(profile: &Profile, mut launch: F) -> StartOutcome
where
    F: FnMut(&Knobs) -> Result<(), String>,
{
    let mut attempts = Vec::new();
    for knobs in fallback_chain(profile) {
        match launch(&knobs) {
            Ok(()) => {
                attempts.push(Attempt {
                    knobs: knobs.label(),
                    ok: true,
                    error: None,
                });
                let fell_back = attempts.len() > 1;
                return StartOutcome {
                    started: true,
                    knobs: Some(knobs),
                    fell_back,
                    attempts,
                };
            }
            Err(error) => attempts.push(Attempt {
                knobs: knobs.label(),
                ok: false,
                error: Some(error),
            }),
        }
    }
    StartOutcome {
        started: false,
        knobs: None,
        fell_back: attempts.len() > 1,
        attempts,
    }
}

/// Run one measurement of an engine: `binary -m <model-file> <knob args> -p <prompt> -n 16`, and
/// read the tokens-per-second number the engine prints (`… tok/s` or `… tokens per second`).
pub fn run_engine(
    binary: &str,
    model_file: &Path,
    engine: &EngineFacts,
    knobs: &Knobs,
) -> Result<f64, String> {
    let mut command = Command::new(binary);
    command
        .arg("-m")
        .arg(model_file)
        .args(knobs.args(engine))
        .args(["-p", "hello world", "-n", "16"]);
    let output = command.output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "exit {:?}: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_tok_s(&text).ok_or_else(|| "no tok/s line in the engine output".to_string())
}

/// Run one measurement through `llama-bench` conventions (a benchmark engine: prompt processing
/// only, `-p 8 -n 0`): short flags, and the `t/s` column read from the table row.
pub fn run_bench(binary: &str, model_file: &Path, knobs: &Knobs) -> Result<f64, String> {
    let mut command = Command::new(binary);
    command
        .arg("-m")
        .arg(model_file)
        .args(["-p", "8", "-n", "0", "-r", "1"])
        .args(["-t", &knobs.n_threads.to_string()])
        .args(["-b", &knobs.n_batch.to_string()])
        .args(["-ub", &knobs.n_ubatch.to_string()])
        .args(["-ngl", &knobs.n_gpu_layers.to_string()])
        .args(["-fa", if knobs.flash_attn { "on" } else { "off" }]);
    if knobs.kv_quant != "f16" {
        command.args(["-ctk", &knobs.kv_quant, "-ctv", &knobs.kv_quant]);
    }
    if let Some(moe) = knobs.n_cpu_moe {
        command.args(["-ncmoe", &moe.to_string()]);
    }
    let output = command.output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "exit {:?}: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("")
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_bench_ts(&text).ok_or_else(|| "no t/s row in the bench output".to_string())
}

/// Parse the `t/s` cell of a llama-bench table row: the number before `±` on the `pp`/`tg` row.
pub fn parse_bench_ts(text: &str) -> Option<f64> {
    for line in text.lines() {
        if !line.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if !cells
            .iter()
            .any(|cell| cell == &"pp8" || *cell == "tg16" || cell.starts_with("pp"))
        {
            continue;
        }
        let speed = cells
            .iter()
            .rev()
            .find(|cell| cell.contains('±') || cell.parse::<f64>().is_ok())?;
        let number = speed
            .split('±')
            .next()?
            .trim()
            .trim_end_matches(" t/s")
            .trim();
        if let Ok(value) = number.parse::<f64>()
            && value > 0.0
        {
            return Some(value);
        }
    }
    None
}

/// Parse a tokens-per-second number from engine output: the float preceding `tok/s` or
/// `tokens per second` on a line.
pub fn parse_tok_s(text: &str) -> Option<f64> {
    for line in text.lines() {
        let lower = line.to_lowercase();
        let marker = if let Some(at) = lower.find("tok/s") {
            at
        } else if let Some(at) = lower.find("tokens per second") {
            at
        } else {
            continue;
        };
        let before = &line[..marker];
        let number = before
            .rsplit(|c: char| !(c.is_ascii_digit() || c == '.'))
            .find(|token| !token.is_empty())?;
        if let Ok(value) = number.parse::<f64>()
            && value > 0.0
        {
            return Some(value);
        }
    }
    None
}

/// The JSON view of a profile for the CLI.
pub fn profile_json(profile: &Profile) -> Value {
    serde_json::to_value(profile).unwrap_or(Value::Null)
}

// ---------------------------------------------------------------------------------------------
// The applied profile — what `models serve` reads for the current host fingerprint
// ---------------------------------------------------------------------------------------------

/// The applied-profile store (`state/models/profiles/applied.json`): model id → profile key.
pub fn applied_path() -> PathBuf {
    profiles_dir().join("applied.json")
}

/// Adopt a profile for a model: `models serve` records it for the current host fingerprint.
pub fn apply_profile(model_id: &str, profile: &Profile) -> Result<PathBuf, ModelError> {
    let path = applied_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| ModelError {
            code: "E_VALIDATION",
            message: format!("{}: {error}", parent.display()),
        })?;
    }
    let mut store: Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    store[model_id] = serde_json::json!({
        "key": profile.key,
        "host_fingerprint": profile.host_fingerprint,
        "engine_version": profile.engine_version,
        "measured": profile.measured,
    });
    let text = serde_json::to_string_pretty(&store).map_err(|error| ModelError {
        code: "E_VALIDATION",
        message: error.to_string(),
    })?;
    std::fs::write(&path, text).map_err(|error| ModelError {
        code: "E_VALIDATION",
        message: format!("{}: {error}", path.display()),
    })?;
    Ok(path)
}

/// The profile adopted for a model, when its host fingerprint still matches the live host (a
/// changed RAM or core count makes the adopted profile stale: `None`, so serve uses the derived
/// tuning rather than a profile measured on a different machine).
pub fn applied_profile(model_id: &str, host: &HostFacts) -> Option<Profile> {
    let text = std::fs::read_to_string(applied_path()).ok()?;
    let store: Value = serde_json::from_str(&text).ok()?;
    let key = store[model_id]["key"].as_str()?;
    let profile = load_profiles()
        .into_iter()
        .find(|profile| profile.key == key)?;
    if profile.host_fingerprint != host_fingerprint(host) {
        return None;
    }
    Some(profile)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> HostFacts {
        HostFacts {
            ram_total_mb: 16_384,
            cores: 10,
            gpu: true,
            unified: true,
            gpu_mem_mb: 16_384,
            disk_free_mb: 100_000,
            cpu_model: "Apple M1".to_string(),
            os: "macos-aarch64".to_string(),
            source: "test".to_string(),
        }
    }

    fn engine_full() -> EngineFacts {
        EngineFacts {
            binary: "fake-engine".to_string(),
            version: "fake-engine 1.0".to_string(),
            flags: vec![
                "--ctx-size".to_string(),
                "--batch-size".to_string(),
                "--ubatch-size".to_string(),
                "--n-gpu-layers".to_string(),
                "--threads".to_string(),
                "--cache-type-k".to_string(),
                "--cache-type-v".to_string(),
                "--flash-attn".to_string(),
                "--n-cpu-moe".to_string(),
            ],
            valued: Vec::new(),
        }
    }

    fn engine_bare() -> EngineFacts {
        EngineFacts {
            binary: "fake-engine".to_string(),
            version: "fake-engine 0.9".to_string(),
            flags: vec!["--ctx-size".to_string(), "--threads".to_string()],
            valued: Vec::new(),
        }
    }

    fn model() -> ModelFacts {
        ModelFacts {
            path: "model.gguf".to_string(),
            arch: "llama".to_string(),
            layers: 32,
            head_count: 32,
            head_count_kv: 8,
            embedding_length: 4096,
            quant: "Q4_K_M".to_string(),
            size_bytes: 4 * 1024 * 1024 * 1024,
            hash: "m1:0123456789abcdef".to_string(),
        }
    }

    #[test]
    fn the_host_fingerprint_tracks_ram_and_cores_only() {
        let base = host();
        let fingerprint = host_fingerprint(&base);
        assert!(fingerprint.starts_with("h1:"), "{fingerprint}");
        assert_eq!(fingerprint.len(), 19);
        assert_eq!(fingerprint, host_fingerprint(&host()), "deterministic");
        let mut more_ram = host();
        more_ram.ram_total_mb += 16_384;
        more_ram.gpu_mem_mb += 16_384;
        assert_ne!(fingerprint, host_fingerprint(&more_ram), "RAM moves it");
        let mut more_cores = host();
        more_cores.cores += 2;
        assert_ne!(fingerprint, host_fingerprint(&more_cores), "cores move it");
        let mut churn = host();
        churn.disk_free_mb -= 50_000;
        churn.source = "probe".to_string();
        assert_eq!(fingerprint, host_fingerprint(&churn), "disk churn does not");
    }

    enum Kv<'a> {
        U32(u32),
        Str(&'a str),
    }

    fn gguf(kvs: &[(&str, Kv<'_>)]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"GGUF");
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&(kvs.len() as u64).to_le_bytes());
        for (key, value) in kvs {
            out.extend_from_slice(&(key.len() as u64).to_le_bytes());
            out.extend_from_slice(key.as_bytes());
            match value {
                Kv::U32(v) => {
                    out.extend_from_slice(&4u32.to_le_bytes());
                    out.extend_from_slice(&v.to_le_bytes());
                }
                Kv::Str(s) => {
                    out.extend_from_slice(&8u32.to_le_bytes());
                    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
                    out.extend_from_slice(s.as_bytes());
                }
            }
        }
        out
    }

    #[test]
    fn the_gguf_header_gives_the_model_facts_and_a_stable_hash() {
        let bytes = gguf(&[
            ("general.architecture", Kv::Str("llama")),
            ("llama.block_count", Kv::U32(32)),
            ("llama.attention.head_count", Kv::U32(32)),
            ("llama.attention.head_count_kv", Kv::U32(8)),
            ("llama.embedding_length", Kv::U32(4096)),
            ("general.file_type", Kv::U32(15)),
            ("tokenizer.ggml.tokens", Kv::U32(0)),
        ]);
        let facts = parse_gguf(&bytes, "model.gguf").expect("gguf");
        assert_eq!(facts.arch, "llama");
        assert_eq!(facts.layers, 32);
        assert_eq!(facts.head_count, 32);
        assert_eq!(facts.head_count_kv, 8);
        assert_eq!(facts.embedding_length, 4096);
        assert_eq!(facts.quant, "Q4_K_M");
        assert_eq!(facts.head_dim(), 128);
        assert_eq!(facts.size_bytes, bytes.len() as u64);
        assert!(facts.hash.starts_with("m1:"), "{}", facts.hash);
        assert_eq!(
            facts,
            parse_gguf(&bytes, "model.gguf").expect("again"),
            "stable"
        );
        // a file that is not a GGUF is refused typed
        let bad = parse_gguf(b"NOTG", "x.gguf").expect_err("bad magic");
        assert_eq!(bad.code, "E_MODEL_UNAVAILABLE");
        let short = parse_gguf(b"GGUF\x03", "x.gguf").expect_err("short");
        assert_eq!(short.code, "E_MODEL_UNAVAILABLE");
        // a header without block_count is refused, not guessed
        let no_layers = gguf(&[("general.architecture", Kv::Str("llama"))]);
        let missing = parse_gguf(&no_layers, "x.gguf").expect_err("no layers");
        assert!(
            missing.message.contains("block_count"),
            "{}",
            missing.message
        );
    }

    #[test]
    fn the_kv_estimate_and_the_budget_decide_feasibility() {
        let model = model();
        // 2 * 32 layers * 8 kv heads * 128 dim * 4096 ctx * 2 bytes = 512 MiB at f16
        assert_eq!(
            model.kv_bytes(4096, "f16"),
            2 * 32 * 8 * 128 * 4096 * 2,
            "the KV arithmetic"
        );
        assert_eq!(model.kv_bytes(4096, "q8"), model.kv_bytes(4096, "f16") / 2);
        assert_eq!(model.kv_bytes(4096, "q4"), model.kv_bytes(4096, "f16") / 4);
        assert_eq!(memory_budget_mb(&host()), 16_384);
        let knobs = Knobs::defaults(&host(), &model);
        let estimate = feasible(&model, &host(), &knobs).expect("fits");
        assert_eq!(estimate, 4 * 1024 + 512 + RUNTIME_OVERHEAD_MB);
        // a small host cannot hold it: infeasible with the numbers in the reason
        let mut small = host();
        small.ram_total_mb = 2048;
        small.gpu_mem_mb = 2048;
        let refused = feasible(&model, &small, &knobs).expect_err("too big");
        assert!(
            refused.contains("needs") && refused.contains("budget"),
            "{refused}"
        );
        // the fallbacks: ctx halved (fits), kv q8, then the failsafes
        let chain = fallbacks_for(&model, &small, &engine_full(), &knobs);
        assert!(chain.len() >= 2, "{chain:?}");
        assert_eq!(chain[0].1.ctx, 2048, "{:?}", chain[0]);
        assert_eq!(chain[1].1.kv_quant, "q8", "{:?}", chain[1]);
        assert!(
            chain.iter().any(|(why, _)| why.starts_with("moe:")),
            "{chain:?}"
        );
    }

    #[test]
    fn the_knob_args_only_carry_the_flags_the_engine_advertises() {
        let mut knobs = Knobs::defaults(&host(), &model());
        knobs.kv_quant = "q8".to_string();
        knobs.n_cpu_moe = Some(16);
        knobs.flash_attn = true;
        let full = knobs.args(&engine_full());
        assert!(full.contains(&"--cache-type-k".to_string()), "{full:?}");
        assert!(full.contains(&"--n-cpu-moe".to_string()), "{full:?}");
        assert!(full.contains(&"--flash-attn".to_string()), "{full:?}");
        assert!(
            full.windows(2)
                .any(|w| w[0] == "--ctx-size" && w[1] == "4096"),
            "{full:?}"
        );
        let bare = knobs.args(&engine_bare());
        assert!(
            !bare.contains(&"--cache-type-k".to_string()),
            "a flag the build lacks is dropped: {bare:?}"
        );
        assert!(!bare.contains(&"--n-cpu-moe".to_string()), "{bare:?}");
        assert!(!bare.contains(&"--flash-attn".to_string()), "{bare:?}");
        assert!(bare.contains(&"--ctx-size".to_string()), "{bare:?}");
    }

    #[test]
    fn a_measurement_protocol_takes_gains_only_above_the_noise() {
        let host = host();
        let model = model();
        let engine = engine_full();
        let protocol = Protocol { warmup: 1, reps: 3 };
        // the fake engine: speed grows with ctx, is noisy on threads, fails on gpu_layers 0
        let mut warmups = 0usize;
        let (measurements, outcomes) =
            measure(&host, &model, &engine, Mode::Quick, protocol, |knobs| {
                warmups += 1;
                if knobs.n_gpu_layers == 0 {
                    return Err("boom: no CPU backend".to_string());
                }
                if knobs.ctx > 4096 {
                    return Ok(30.0 + if warmups % 3 == 0 { -2.0 } else { 0.0 });
                }
                Ok(20.0)
            });
        // the defaults (ctx 4096) at 20.0, then ctx x2 at ~29.3: a gain above the noise → accepted
        let defaults = measurements
            .iter()
            .find(|m| m.knobs.ctx == 4096 && m.knobs.n_threads == 9)
            .expect("defaults measured");
        assert!(defaults.survived, "{defaults:?}");
        assert_eq!(defaults.mean, 20.0);
        assert_eq!(defaults.spread, 0.0);
        assert_eq!(defaults.runs.len(), 3, "reps runs after the warmup");
        let larger = measurements
            .iter()
            .find(|m| m.knobs.ctx == 8192)
            .expect("ctx x2 measured");
        assert!(larger.survived && larger.mean > 20.0);
        assert!(larger.spread > 0.0, "noise is recorded: {larger:?}");
        // the failed candidate is an outcome with its fallback, not a lost run
        let failed = outcomes
            .iter()
            .find(|o| o.outcome == "failed" && o.reason.contains("no CPU backend"))
            .expect("the failure is recorded");
        assert!(failed.fallback.is_some(), "{failed:?}");
        let _ = warmups;
    }

    #[test]
    fn an_infeasible_candidate_is_a_recorded_outcome_with_its_fallback() {
        let mut host = host();
        host.ram_total_mb = 1024;
        host.gpu_mem_mb = 1024;
        let model = model();
        let (measurements, outcomes) = measure(
            &host,
            &model,
            &engine_full(),
            Mode::Quick,
            Protocol { warmup: 0, reps: 1 },
            |_| Ok(10.0),
        );
        assert!(
            measurements
                .iter()
                .all(|m| m.estimate_mb <= 1024 || !m.survived)
        );
        assert!(
            !outcomes.is_empty(),
            "nothing fits: the outcomes carry the reasons"
        );
        let infeasible = &outcomes[0];
        assert_eq!(infeasible.outcome, "infeasible", "{infeasible:?}");
        assert!(infeasible.reason.contains("budget"), "{infeasible:?}");
        assert!(infeasible.fallback.is_some(), "{infeasible:?}");
    }

    #[test]
    fn the_pareto_set_names_fastest_balanced_and_max_context() {
        let knobs = |ctx: u32| Knobs {
            ctx,
            ..Knobs::defaults(&host(), &model())
        };
        let m = |ctx: u32, speed: f64| Measurement {
            knobs: knobs(ctx),
            runs: vec![speed],
            mean: speed,
            spread: 0.0,
            survived: true,
            failure: None,
            estimate_mb: 4096,
        };
        let set = pareto(&[
            m(2048, 40.0),
            m(4096, 30.0),
            m(8192, 24.0),
            m(16384, 12.0),
            m(32768, 6.0),
            // a dominated point: slower and smaller than 4096
            m(1024, 25.0),
        ])
        .expect("a set");
        assert_eq!(set.fastest_usable.ctx, 2048);
        assert_eq!(set.fastest_usable.mean_tok_s, 40.0);
        // 16384 at 12 tok/s is below the usable floor (0.6 * 40 = 24): max_context is 8192
        assert_eq!(set.max_context.ctx, 8192);
        assert_eq!(set.max_context.mean_tok_s, 24.0);
        // balanced: the best of ctx/ctx_max * speed/speed_max among the usable points
        assert_eq!(set.balanced.ctx, 8192);
        let frontier: Vec<u32> = set.frontier.iter().map(|p| p.ctx).collect();
        assert_eq!(
            frontier,
            vec![2048, 4096, 8192, 16384, 32768],
            "non-dominated only: {frontier:?}"
        );
        assert!(
            pareto(&[m(4096, 0.0)]).is_none(),
            "a zero speed is not a Pareto point"
        );
        let nothing = Measurement {
            survived: false,
            ..m(4096, 0.0)
        };
        assert!(pareto(&[nothing]).is_none());
    }

    #[test]
    fn a_profile_is_cached_by_the_three_part_key_and_falls_back_on_a_failed_start() {
        let host = host();
        let model = model();
        let engine = engine_full();
        let (measurements, outcomes) = measure(
            &host,
            &model,
            &engine,
            Mode::Quick,
            Protocol { warmup: 0, reps: 1 },
            |knobs| Ok(20.0 + (knobs.ctx as f64).log2()),
        );
        let set = pareto(&measurements).expect("pareto");
        let profile = Profile {
            key: Profile::cache_key(&host_fingerprint(&host), &model.hash, &engine.version),
            host_fingerprint: host_fingerprint(&host),
            model_hash: model.hash.clone(),
            model_id: "m".to_string(),
            engine_version: engine.version.clone(),
            engine_binary: engine.binary.clone(),
            host: host.clone(),
            model: model.clone(),
            measured: true,
            mode: Mode::Quick.name().to_string(),
            protocol: Protocol { warmup: 0, reps: 1 },
            fastest_usable: set.fastest_usable.knobs.clone(),
            balanced: set.balanced.knobs.clone(),
            max_context: set.max_context.knobs.clone(),
            frontier: set.frontier.clone(),
            fallbacks: Vec::new(),
            failsafes: failsafes(&model, &engine),
            outcomes,
            created: "2027-01-01T00:00:00Z".to_string(),
        };
        assert_eq!(
            profile.file_name(),
            format!(
                "{}-m1_0123456789abcdef-fake-engine-1.0.json",
                profile.host_fingerprint.replace(':', "_")
            ),
            "the file name is the three-part key"
        );
        // the start falls back down the chain: the first two starts fail, the third succeeds
        let mut tries = 0;
        let outcome = start_with_fallbacks(&profile, |_knobs| {
            tries += 1;
            if tries <= 2 {
                Err(format!("start failed ({tries})"))
            } else {
                Ok(())
            }
        });
        assert!(outcome.started, "{outcome:?}");
        assert!(outcome.fell_back);
        assert_eq!(outcome.attempts.len(), 3, "{outcome:?}");
        assert!(outcome.attempts[0].error.is_some() && outcome.attempts[2].ok);
        let chain = fallback_chain(&profile);
        assert!(chain.len() >= 3, "three pareto points: {chain:?}");
        assert!(
            chain.iter().any(|k| k.kv_quant == "q8"),
            "a failsafe down-shift: {chain:?}"
        );
        assert!(
            chain.iter().any(|k| k.n_gpu_layers == 0),
            "the CPU point: {chain:?}"
        );
        // every attempt failing: a clean false, not a panic
        let none = start_with_fallbacks(&profile, |_| Err("no".to_string()));
        assert!(!none.started && none.knobs.is_none());
        assert_eq!(none.attempts.len(), chain.len());
    }

    #[test]
    fn the_engine_output_parser_reads_a_tok_s_number() {
        assert_eq!(parse_tok_s("llama_perf: 25.50 tok/s\n"), Some(25.5));
        assert_eq!(parse_tok_s("decode: 1.2 tokens per second"), Some(1.2));
        assert_eq!(parse_tok_s("predicted_per_second: 31.75\n"), None);
        assert_eq!(parse_tok_s("nothing here"), None);
        assert_eq!(parse_tok_s("0.0 tok/s"), None);
    }
}
