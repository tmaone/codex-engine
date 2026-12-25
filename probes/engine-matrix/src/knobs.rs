// Step K (2-R37): engine-knob sweep. Env-driven model/context params shared by every
// subcommand, plus a turn benchmark (`turnbench`) that measures the runtime turn shape —
// a long shared card prefix + a short user suffix — under the reuse strategies
// (cold / seqrm / state / statefile) and the runtime knobs (flash attention, KV type,
// batch/ubatch, threads, mmap/mlock, ctx size, n_gpu_layers).
//
// Env knobs (all optional; defaults = the incumbent 2B profile):
//   EM_NGL=999      n_gpu_layers (0 = CPU-only)
//   EM_CTX=8192     n_ctx
//   EM_THREADS=4    n_threads and n_threads_batch
//   EM_BATCH=4096   n_batch
//   EM_UBATCH=0     n_ubatch (0 = llama default)
//   EM_FLASH=auto   auto | on | off
//   EM_TK=f16       type_k: f16 | q8_0 | q4_0 | f32
//   EM_TV=f16       type_v: f16 | q8_0 | q4_0 | f32
//   EM_MMAP=1       use_mmap
//   EM_MLOCK=0      use_mlock
//   EM_RS=0         n_rs_seq (recurrent-state rolling checkpoints)
//   EM_TB_MODE=cold turnbench mode: cold | seqrm | state | statefile
//
//   turnbench <model> <cases.jsonl> <out.json>
// cases.jsonl line: {"id": str, "prefix": str, "suffix": str, "schema": obj|null, "n_predict": int}

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::num::NonZeroU32;
use std::time::Instant;

use llama_cpp_2::context::params::{KvCacheType, LlamaContextParams};
use llama_cpp_2::context::session::LlamaStateSeqFlags;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct Knobs {
    pub ngl: u32,
    pub n_ctx: u32,
    pub n_threads: i32,
    pub n_batch: u32,
    pub n_ubatch: u32,
    pub n_rs_seq: u32,
    pub flash: String,
    pub type_k: String,
    pub type_v: String,
    pub mmap: bool,
    pub mlock: bool,
}

fn g(k: &str, d: &str) -> String {
    env::var(k).unwrap_or_else(|_| d.to_string())
}

pub fn kv_type(s: &str) -> KvCacheType {
    match s {
        "f16" => KvCacheType::F16,
        "q8_0" => KvCacheType::Q8_0,
        "q4_0" => KvCacheType::Q4_0,
        "f32" => KvCacheType::F32,
        other => panic!("unknown kv type {other}"),
    }
}

impl Knobs {
    pub fn from_env() -> Self {
        let th: i32 = g("EM_THREADS", "4").parse().unwrap_or(4);
        Knobs {
            ngl: g("EM_NGL", "999").parse().unwrap_or(999),
            n_ctx: g("EM_CTX", "8192").parse().unwrap_or(8192),
            n_threads: th,
            n_batch: g("EM_BATCH", "4096").parse().unwrap_or(4096),
            n_ubatch: g("EM_UBATCH", "0").parse().unwrap_or(0),
            n_rs_seq: g("EM_RS", "0").parse().unwrap_or(0),
            flash: g("EM_FLASH", "auto"),
            type_k: g("EM_TK", "f16"),
            type_v: g("EM_TV", "f16"),
            mmap: g("EM_MMAP", "1") == "1",
            mlock: g("EM_MLOCK", "0") == "1",
        }
    }

    pub fn ctx_params(&self) -> LlamaContextParams {
        let mut p = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(self.n_ctx))
            .with_n_threads(self.n_threads)
            .with_n_threads_batch(self.n_threads)
            .with_n_batch(self.n_batch)
            .with_type_k(kv_type(&self.type_k))
            .with_type_v(kv_type(&self.type_v))
            .with_flash_attention_policy(match self.flash.as_str() {
                "on" | "enabled" | "1" => llama_cpp_sys_2::LLAMA_FLASH_ATTN_TYPE_ENABLED,
                "off" | "disabled" | "0" => llama_cpp_sys_2::LLAMA_FLASH_ATTN_TYPE_DISABLED,
                _ => llama_cpp_sys_2::LLAMA_FLASH_ATTN_TYPE_AUTO,
            });
        if self.n_ubatch > 0 {
            p = p.with_n_ubatch(self.n_ubatch);
        }
        if self.n_rs_seq > 0 {
            p = p.with_n_rs_seq(self.n_rs_seq);
        }
        p
    }

    pub fn model_params(&self) -> LlamaModelParams {
        LlamaModelParams::default()
            .with_n_gpu_layers(self.ngl)
            .with_use_mmap(self.mmap)
            .with_use_mlock(self.mlock)
    }

    pub fn describe(&self) -> Value {
        json!({
            "n_gpu_layers": self.ngl, "n_ctx": self.n_ctx,
            "n_threads": self.n_threads, "n_batch": self.n_batch, "n_ubatch": self.n_ubatch,
            "n_rs_seq": self.n_rs_seq,
            "flash_attn": self.flash, "type_k": self.type_k, "type_v": self.type_v,
            "use_mmap": self.mmap, "use_mlock": self.mlock,
            "feat_llg": cfg!(feature = "llg"),
            "feat_sampler": cfg!(feature = "sampler"),
            "feat_openmp": cfg!(feature = "openmp"),
            "feat_dynamic_backends": cfg!(feature = "dynamic-backends"),
        })
    }
}

/// In a `dynamic-backends` build the ggml backend modules are shared objects loaded at
/// runtime. `load_backends()` loads from the build's `backends/` dir (baked at compile time
/// via GGML_BACKENDS_DIR); EM_BACKEND_DIR overrides it for a relocated deploy dir.
#[cfg(feature = "dynamic-backends")]
pub fn load_backends_maybe() {
    if let Ok(d) = env::var("EM_BACKEND_DIR") {
        eprintln!("[knobs] loading dynamic backends from {d}");
        llama_cpp_2::llama_backend::load_backends_from_path(std::path::Path::new(&d));
    } else {
        llama_cpp_2::llama_backend::load_backends();
    }
}
#[cfg(not(feature = "dynamic-backends"))]
pub fn load_backends_maybe() {}

/// Resident set size of this process in KiB (macOS and Linux: `ps -o rss=`).
pub fn rss_kb() -> f64 {
    let pid = std::process::id().to_string();
    match std::process::Command::new("ps").args(["-o", "rss=", "-p", &pid]).output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().parse::<f64>().unwrap_or(0.0),
        Err(_) => 0.0,
    }
}

pub fn text_hash(s: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn devices() -> Vec<Value> {
    llama_cpp_2::list_llama_ggml_backend_devices()
        .into_iter()
        .map(|d| {
            json!({
                "name": d.name, "description": d.description, "backend": d.backend,
                "type": match d.device_type {
                    llama_cpp_2::LlamaBackendDeviceType::Cpu => "cpu",
                    llama_cpp_2::LlamaBackendDeviceType::Accelerator => "accelerator",
                    llama_cpp_2::LlamaBackendDeviceType::Gpu => "gpu",
                    llama_cpp_2::LlamaBackendDeviceType::IntegratedGpu => "igpu",
                    llama_cpp_2::LlamaBackendDeviceType::Unknown => "unknown",
                },
                "memory_free": d.memory_free, "memory_total": d.memory_total,
            })
        })
        .collect()
}

pub fn load(model_path: &str, k: &Knobs) -> (LlamaBackend, LlamaModel, f64) {
    load_backends_maybe();
    let backend = LlamaBackend::init().expect("backend init failed");
    let t = Instant::now();
    let model =
        LlamaModel::load_from_file(&backend, model_path, &k.model_params()).expect("model load failed");
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    (backend, model, ms)
}

/// Prefill `toks` starting at `start_pos`, split into chunks of n_batch, logits on the last
/// token of the whole slice. Returns the elapsed ms.
fn decode_chunked(ctx: &mut LlamaContext, toks: &[i32], start_pos: i32, n_batch: u32) -> Result<f64, String> {
    let t = Instant::now();
    let mut pos = start_pos;
    let mut i = 0usize;
    let nb = n_batch.max(1) as usize;
    while i < toks.len() {
        let end = (i + nb).min(toks.len());
        let mut b = LlamaBatch::new(end - i, 1);
        for (k, tk) in toks[i..end].iter().enumerate() {
            let is_last = i + k + 1 == toks.len();
            b.add(LlamaToken(*tk), pos, &[0], is_last).map_err(|e| format!("batch add: {e}"))?;
            pos += 1;
        }
        ctx.decode(&mut b).map_err(|e| format!("decode: {e}"))?;
        i = end;
    }
    // EM_SYNC=1 forces a device sync so the Metal async boundary cannot push prefill work
    // into the following generation timer (Step K timing hygiene).
    if env::var("EM_SYNC").ok().as_deref() == Some("1") {
        ctx.synchronize();
    }
    Ok(t.elapsed().as_secs_f64() * 1000.0)
}

#[cfg(feature = "llg")]
fn sampler_for(factory: &llguidance::ParserFactory, schema: &Option<Value>) -> (LlamaSampler, f64) {
    match schema {
        Some(s) => {
            let tc = Instant::now();
            let m = crate::matcher_for(factory, s).expect("matcher");
            let compile_ms = tc.elapsed().as_secs_f64() * 1000.0;
            let sm = LlamaSampler::chain_simple([LlamaSampler::from(m), LlamaSampler::greedy()]);
            (sm, compile_ms)
        }
        None => (LlamaSampler::greedy(), 0.0),
    }
}

/// Greedy generation from the logits of the last decoded token. Returns (text, n_out, gen_ms).
fn generate(
    model: &LlamaModel,
    ctx: &mut LlamaContext,
    sampler: &mut LlamaSampler,
    start_pos: i32,
    n_predict: usize,
) -> (String, usize, f64) {
    let t = Instant::now();
    let mut out: Vec<u8> = Vec::new();
    let mut pos = start_pos;
    let mut n_out = 0usize;
    let mut tok = sampler.sample(ctx, -1);
    loop {
        if model.vocab().is_eog(tok) {
            break;
        }
        out.extend(model.vocab().token_to_piece(tok, false, None));
        n_out += 1;
        if n_out >= n_predict {
            break;
        }
        let mut b = LlamaBatch::new(1, 1);
        if b.add(tok, pos, &[0], true).is_err() {
            break;
        }
        if ctx.decode(&mut b).is_err() {
            break;
        }
        pos += 1;
        tok = sampler.sample(ctx, -1);
    }
    let gen_ms = t.elapsed().as_secs_f64() * 1000.0;
    (String::from_utf8_lossy(&out).to_string(), n_out, gen_ms)
}

struct Case {
    id: String,
    prefix_toks: Vec<i32>,
    suffix_toks: Vec<i32>,
    n_prefix: i32,
    schema: Option<Value>,
    n_predict: usize,
}

fn gen_case_out(
    c: &Case,
    model: &LlamaModel,
    ctx: &mut LlamaContext,
    #[cfg(feature = "llg")] factory: &llguidance::ParserFactory,
    prefill_ms: f64,
    n_prompt_total: usize,
    gen_start: i32,
) -> Value {
    #[cfg(feature = "llg")]
    let (mut sampler, compile_ms) = sampler_for(factory, &c.schema);
    let (text, n_out, gen_ms) = generate(model, ctx, &mut sampler, gen_start, c.n_predict);
    json!({
        "id": c.id, "n_prefix": c.n_prefix, "n_suffix": c.suffix_toks.len(),
        "n_prompt": n_prompt_total, "prefill_ms": prefill_ms,
        "prompt_tps": n_prompt_total as f64 / (prefill_ms / 1000.0),
        "gen_ms": gen_ms, "gen_tps": n_out as f64 / (gen_ms / 1000.0),
        "n_out": n_out, "compile_ms": compile_ms, "text_sha": text_hash(&text),
        "text_head": text.chars().take(160).collect::<String>(),
    })
}

pub fn cmd_turnbench(model_path: &str, cases_path: &str, out_path: &str) {
    let k = Knobs::from_env();
    let mode = g("EM_TB_MODE", "cold");
    let rss_base = rss_kb();
    let (backend, mut model, load_ms) = load(model_path, &k);
    let mut adapter = crate::runtime::lora_from_env(&mut model);
    let lora_scale = crate::runtime::lora_scale_from_env();
    let rss_load = rss_kb();
    let devs = devices();

    #[cfg(feature = "llg")]
    let factory = {
        let env = LlamaSampler::llguidance_tok_env(&model);
        llguidance::ParserFactory::new_simple(&env).expect("factory")
    };

    // Read cases and tokenize. The prefix/suffix split is tokenised both separately (for the
    // prefix length) and jointly (authoritative: no token-boundary assumption).
    let mut cases: Vec<Case> = Vec::new();
    for line in fs::read_to_string(cases_path).expect("cases read").lines() {
        if line.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(line).expect("case json");
        let prefix = v["prefix"].as_str().unwrap_or("").to_string();
        let suffix = v["suffix"].as_str().unwrap_or("").to_string();
        let pt: Vec<i32> =
            model.vocab().tokenize(prefix.as_bytes(), true, true).iter().map(|t| t.0).collect();
        let full: Vec<i32> = model
            .vocab()
            .tokenize(format!("{prefix}{suffix}").as_bytes(), true, true)
            .iter()
            .map(|t| t.0)
            .collect();
        let n_prefix = pt.len();
        assert!(full.len() >= n_prefix, "tokenised prefix longer than the joint prompt");
        cases.push(Case {
            id: v["id"].as_str().unwrap_or("").to_string(),
            prefix_toks: full[..n_prefix].to_vec(),
            suffix_toks: full[n_prefix..].to_vec(),
            n_prefix: n_prefix as i32,
            schema: match v.get("schema") {
                Some(Value::Null) | None => None,
                Some(s) => Some(s.clone()),
            },
            n_predict: v["n_predict"].as_u64().unwrap_or(40) as usize,
        });
    }

    let mut case_out: Vec<Value> = Vec::new();
    let mut extra = serde_json::Map::new();
    let mut rss_ctx = 0.0f64;
    let mut rss_after = 0.0f64;

    match mode.as_str() {
        "cold" => {
            for c in &cases {
                let mut ctx = model.new_context(&backend, k.ctx_params()).expect("context failed");
                if let Some(a) = adapter.as_mut() {
                    ctx.lora_adapter_set(a, lora_scale).expect("lora adapter set failed");
                }
                if rss_ctx == 0.0 {
                    rss_ctx = rss_kb();
                }
                let mut all: Vec<i32> = c.prefix_toks.clone();
                all.extend_from_slice(&c.suffix_toks);
                let prefill_ms = match decode_chunked(&mut ctx, &all, 0, k.n_batch) {
                    Ok(ms) => ms,
                    Err(e) => {
                        case_out.push(json!({"id": c.id, "error": e}));
                        continue;
                    }
                };
                #[cfg(feature = "llg")]
                let rec = gen_case_out(c, &model, &mut ctx, &factory, prefill_ms, all.len(), all.len() as i32);
                rss_after = rss_kb();
                case_out.push(rec);
            }
        }
        "seqrm" => {
            // One context across turns: the prefix is decoded once (turn 0 decodes
            // prefix+suffix), then the suffix KV is dropped before each later turn via
            // kv_cache_seq_rm (hybrid models need recurrent-state rollback, EM_RS).
            let c0 = &cases[0];
            let mut ctx = model.new_context(&backend, k.ctx_params()).expect("context failed");
            if let Some(a) = adapter.as_mut() {
                ctx.lora_adapter_set(a, lora_scale).expect("lora adapter set failed");
            }
            rss_ctx = rss_kb();
            let mut first: Vec<i32> = c0.prefix_toks.clone();
            first.extend_from_slice(&c0.suffix_toks);
            let prefill0 = match decode_chunked(&mut ctx, &first, 0, k.n_batch) {
                Ok(ms) => ms,
                Err(e) => {
                    eprintln!("turn0 prefill failed: {e}");
                    case_out.push(json!({"id": c0.id, "turn": 0, "error": e}));
                    f64::NAN
                }
            };
            if !prefill0.is_nan() {
                #[cfg(feature = "llg")]
                let rec = gen_case_out(c0, &model, &mut ctx, &factory, prefill0, first.len(), first.len() as i32);
                rss_after = rss_kb();
                case_out.push(rec);
                for c in cases.iter().skip(1) {
                    if let Err(e) = ctx.kv_cache_seq_rm(0, Some(c.n_prefix as u32), None) {
                        extra.insert("seq_rm_error".into(), json!(format!("{e}")));
                        case_out.push(json!({"id": c.id, "turn": 1, "error": format!("seq_rm: {e}")}));
                        continue;
                    }
                    let prefill_ms = match decode_chunked(&mut ctx, &c.suffix_toks, c.n_prefix, k.n_batch) {
                        Ok(ms) => ms,
                        Err(e) => {
                            extra.insert("suffix_decode_error".into(), json!(e.clone()));
                            case_out.push(json!({"id": c.id, "turn": 1, "error": e}));
                            continue;
                        }
                    };
                    #[cfg(feature = "llg")]
                    let rec = gen_case_out(
                        c,
                        &model,
                        &mut ctx,
                        &factory,
                        prefill_ms,
                        c.suffix_toks.len(),
                        c.n_prefix + c.suffix_toks.len() as i32,
                    );
                    rss_after = rss_kb();
                    case_out.push(rec);
                }
            }
        }
        "state" | "statefile" | "state1" => {
            // Prefix reuse by sequence state (llama_state_seq_get_data/set_data in memory, or
            // llama_state_seq_save_file/load_file on disk). A fresh context is created per turn
            // ("state", "statefile") or one context is kept alive and the state restored into it
            // every turn ("state1"): the in-process steady-state path.
            let c0 = &cases[0];
            let mut ctx = model.new_context(&backend, k.ctx_params()).expect("context failed");
            if let Some(a) = adapter.as_mut() {
                ctx.lora_adapter_set(a, lora_scale).expect("lora adapter set failed");
            }
            rss_ctx = rss_kb();
            let prefill_prefix =
                decode_chunked(&mut ctx, &c0.prefix_toks, 0, k.n_batch).expect("prefix prefill");
            let mut disk_path = String::new();
            let state = if mode == "statefile" {
                disk_path = format!("{cases_path}.state");
                let toks: Vec<LlamaToken> = c0.prefix_toks.iter().map(|t| LlamaToken(*t)).collect();
                let tw = Instant::now();
                let n = ctx.state_seq_save_file(&disk_path, 0, &toks).expect("state_seq_save_file");
                extra.insert("state_save_ms".into(), json!(tw.elapsed().as_secs_f64() * 1000.0));
                extra.insert("state_bytes".into(), json!(n));
                None
            } else {
                let ts = Instant::now();
                let st = ctx
                    .state_seq_get(0, LlamaStateSeqFlags::empty())
                    .expect("state_seq_get");
                extra.insert("state_save_ms".into(), json!(ts.elapsed().as_secs_f64() * 1000.0));
                extra.insert("state_bytes".into(), json!(st.byte_len()));
                Some(st)
            };
            let mut kept = if mode == "state1" {
                Some(ctx)
            } else {
                drop(ctx);
                None
            };
            let is_kept = kept.is_some();
            extra.insert("prefix_prefill_ms".into(), json!(prefill_prefix));
            for c in &cases {
                let tc = Instant::now();
                let ctx_create_ms;
                let mut ctx2_storage;
                let ctx2: &mut LlamaContext = match kept.as_mut() {
                    Some(kc) => {
                        ctx_create_ms = 0.0;
                        kc
                    }
                    None => {
                        ctx2_storage =
                            model.new_context(&backend, k.ctx_params()).expect("context failed");
                        if let Some(a) = adapter.as_mut() {
                            ctx2_storage.lora_adapter_set(a, lora_scale).expect("lora adapter set failed");
                        }
                        ctx_create_ms = tc.elapsed().as_secs_f64() * 1000.0;
                        &mut ctx2_storage
                    }
                };
                if is_kept {
                    // one long-lived context: drop the previous turn's KV entries
                    ctx2.clear_kv_cache();
                }
                let tl = Instant::now();
                let restored: Result<(), String> = match &state {
                    Some(st) => ctx2.state_seq_set(st, 0).map_err(|e| format!("{e}")),
                    None => ctx2
                        .state_seq_load_file(&disk_path, 0, 4096)
                        .map(|_| ())
                        .map_err(|e| format!("{e}")),
                };
                if let Err(e) = restored {
                    case_out.push(json!({"id": c.id, "error": e, "ctx_create_ms": ctx_create_ms}));
                    continue;
                }
                let restore_ms = tl.elapsed().as_secs_f64() * 1000.0;
                let prefill_ms = match decode_chunked(ctx2, &c.suffix_toks, c.n_prefix, k.n_batch) {
                    Ok(ms) => ms,
                    Err(e) => {
                        case_out.push(json!({"id": c.id, "error": e, "ctx_create_ms": ctx_create_ms}));
                        continue;
                    }
                };
                #[cfg(feature = "llg")]
                let mut rec = gen_case_out(
                    c,
                    &model,
                    ctx2,
                    &factory,
                    prefill_ms,
                    c.suffix_toks.len(),
                    c.n_prefix + c.suffix_toks.len() as i32,
                );
                rss_after = rss_kb();
                rec["ctx_create_ms"] = json!(ctx_create_ms);
                rec["restore_ms"] = json!(restore_ms);
                case_out.push(rec);
            }
        }
        other => panic!("unknown EM_TB_MODE {other}"),
    }

    let mut out = json!({
        "mode": mode,
        "model": model_path,
        "knobs": k.describe(),
        "devices": devs,
        "load_ms": load_ms,
        "rss_kb": {"base": rss_base, "after_load": rss_load, "after_ctx": rss_ctx, "after_turn": rss_after},
        "n_cases": cases.len(),
        "cases": case_out,
    });
    for (kk, vv) in extra {
        out[kk] = vv;
    }
    let mut f = OpenOptions::new().create(true).append(true).open(out_path).expect("out open");
    writeln!(f, "{}", out).expect("write out");
    println!("{}", out);
}
