// Runtime slot-fill driver (step F2): per-request grammar (llguidance JSON schema) or plain
// greedy, one prompt per JSONL line, timings per request.
//
//   runtime <model> <requests.jsonl> <out.jsonl>
//   grammacheck <model> <checks.jsonl> <out.jsonl>
//   tokcount <model> <strings.jsonl> <out.jsonl>
//
// requests.jsonl line: {"id": str, "prompt": str, "schema": object|null, "n_predict": int}
// out.jsonl line:      {"id", "text", "n_prompt", "n_out", "finish", "prefill_ms", "gen_ms",
//                       "compile_ms", "first_mask_ms", "sample_mean_ms", "sample_median_ms",
//                       "lookup_covered_tokens", "lookup_longest"}
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::num::NonZeroU32;
use std::time::Instant;

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaLoraAdapter, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use serde_json::{json, Value};

use crate::{median, DEFAULT_MODEL};

pub struct Loaded {
    pub backend: LlamaBackend,
    pub model: LlamaModel,
    pub load_ms: f64,
}

pub fn load_model(path: &str, ngl: u32) -> Loaded {
    let backend = LlamaBackend::init().expect("backend init failed");
    let t = Instant::now();
    let params = LlamaModelParams::default().with_n_gpu_layers(ngl);
    let model = LlamaModel::load_from_file(&backend, path, &params).expect("model load failed");
    Loaded { backend, model, load_ms: t.elapsed().as_secs_f64() * 1000.0 }
}

fn new_ctx<'a>(l: &'a Loaded, n_ctx: u32, n_threads: i32) -> LlamaContext<'a> {
    let p = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(n_ctx))
        .with_n_threads(n_threads)
        .with_n_threads_batch(n_threads)
        .with_n_batch(4096);
    l.model.new_context(&l.backend, p).expect("context failed")
}

fn arg(i: usize) -> String {
    env::args().nth(i).unwrap_or_default()
}

fn read_lines(path: &str) -> Vec<Value> {
    fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("read {path}: {e}"))
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .collect()
}

/// Offline prompt-lookup headroom: how many generated tokens a greedy n-gram drafter could
/// have proposed from the prompt (n >= MIN_N, longest match first).  No model compute.
fn lookup_cover(prompt: &[u32], genv: &[u32]) -> (usize, usize) {
    const MIN_N: usize = 3;
    const MAX_N: usize = 8;
    let mut covered = 0usize;
    let mut longest = 0usize;
    let mut i = 0usize;
    while i < genv.len() {
        let mut best = 0usize;
        let max_n = MAX_N.min(genv.len() - i);
        for n in (MIN_N..=max_n).rev() {
            let needle = &genv[i..i + n];
            if prompt.windows(n).any(|w| w == needle) {
                best = n;
                break;
            }
        }
        if best >= MIN_N {
            covered += best;
            longest = longest.max(best);
            i += best;
        } else {
            i += 1;
        }
    }
    (covered, longest)
}

#[cfg(feature = "llg")]
fn matcher_for(
    factory: &llguidance::ParserFactory,
    schema: &Value,
) -> Result<llguidance::Matcher, String> {
    let g = llguidance::api::TopLevelGrammar::from_json_schema(schema.clone());
    let p = factory.create_parser(g).map_err(|e| format!("{e}"))?;
    Ok(llguidance::Matcher::new(Ok(p)))
}

/// Step R (2-R38): optional LoRA adapter on the runtime path (EM_LORA=<gguf>, EM_LORA_SCALE=1.0).
pub fn lora_from_env(model: &mut LlamaModel) -> Option<LlamaLoraAdapter> {
    let path = env::var("EM_LORA").ok().filter(|s| !s.is_empty())?;
    let a = model.lora_adapter_init(&path).expect("lora adapter init failed");
    eprintln!("lora: {path}");
    Some(a)
}

pub fn lora_scale_from_env() -> f32 {
    env::var("EM_LORA_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0)
}

pub fn cmd_runtime(model_path: &str, req_path: &str, out_path: &str) {
    let mut l = load_model(model_path, 999);
    let mut adapter = lora_from_env(&mut l.model);
    let lora_scale = lora_scale_from_env();
    let reqs = read_lines(req_path);
    eprintln!("runtime: {} requests, load_ms={:.0}", reqs.len(), l.load_ms);

    #[cfg(feature = "llg")]
    let factory = {
        let te = Instant::now();
        let env = LlamaSampler::llguidance_tok_env(&l.model);
        let f = llguidance::ParserFactory::new_simple(&env).expect("factory");
        eprintln!("tok_env+factory init_ms={:.0}", te.elapsed().as_secs_f64() * 1000.0);
        f
    };

    let mut fout = OpenOptions::new().create(true).append(true).open(out_path).expect("out open");
    for rq in &reqs {
        let id = rq["id"].as_str().unwrap_or("").to_string();
        let prompt = rq["prompt"].as_str().unwrap_or("").to_string();
        let n_predict: usize = rq["n_predict"].as_u64().unwrap_or(80) as usize;
        let schema_opt: Option<Value> = match rq.get("schema") {
            Some(Value::Null) | None => None,
            Some(v) => Some(v.clone()),
        };
        let tokens: Vec<llama_cpp_2::token::LlamaToken> = l
            .model
            .vocab()
            .tokenize(prompt.as_bytes(), true, true)
            .to_vec();
        let n_prompt = tokens.len();
        let mut ctx = new_ctx(&l, 4096, 4);
        if let Some(a) = adapter.as_mut() {
            ctx.lora_adapter_set(a, lora_scale).expect("lora adapter set failed");
        }
        let t_prompt = Instant::now();
        let mut batch = LlamaBatch::new(4096, 1);
        batch.add_sequence(&tokens, 0, false).expect("batch add");
        ctx.decode(&mut batch).expect("prompt decode");
        let prefill_ms = t_prompt.elapsed().as_secs_f64() * 1000.0;

        let mut compile_ms = 0.0f64;
        let mut first_mask_ms = 0.0f64;
        let mut sampler = {
            #[cfg(feature = "llg")]
            {
                match &schema_opt {
                    Some(schema) => {
                        let tc = Instant::now();
                        let mut m = matcher_for(&factory, schema).expect("matcher");
                        compile_ms = tc.elapsed().as_secs_f64() * 1000.0;
                        // first-mask cost measured on the fresh matcher, before any sampling
                        let tm = Instant::now();
                        let _ = m.compute_mask();
                        first_mask_ms = tm.elapsed().as_secs_f64() * 1000.0;
                        LlamaSampler::chain_simple([LlamaSampler::from(m), LlamaSampler::greedy()])
                    }
                    None => LlamaSampler::greedy(),
                }
            }
            #[cfg(not(feature = "llg"))]
            {
                let _ = &schema_opt;
                LlamaSampler::greedy()
            }
        };

        let t_gen = Instant::now();
        let mut out_bytes: Vec<u8> = Vec::new();
        let mut gen_ids: Vec<u32> = Vec::new();
        let mut sample_ms: Vec<f64> = Vec::new();
        let mut pos = n_prompt as i32;
        let ts = Instant::now();
        let mut tok = sampler.sample(&ctx, -1);
        sample_ms.push(ts.elapsed().as_secs_f64() * 1000.0);
        let mut n_out = 0usize;
        let mut finish = "eos";
        loop {
            if l.model.vocab().is_eog(tok) {
                break;
            }
            out_bytes.extend(l.model.vocab().token_to_piece(tok, false, None));
            gen_ids.push(tok.0 as u32);
            n_out += 1;
            if n_out >= n_predict {
                finish = "length";
                break;
            }
            let mut b = LlamaBatch::new(1, 1);
            if b.add(tok, pos, &[0], true).is_err() {
                finish = "batch_err";
                break;
            }
            if ctx.decode(&mut b).is_err() {
                finish = "decode_err";
                break;
            }
            pos += 1;
            let ts = Instant::now();
            tok = sampler.sample(&ctx, -1);
            sample_ms.push(ts.elapsed().as_secs_f64() * 1000.0);
        }
        let gen_ms = t_gen.elapsed().as_secs_f64() * 1000.0;
        let pids: Vec<u32> = tokens.iter().map(|t| t.0 as u32).collect();
        let (covered, longest) = lookup_cover(&pids, &gen_ids);
        let mut srt = sample_ms.clone();
        let text = String::from_utf8_lossy(&out_bytes).to_string();
        let rec = json!({
            "id": id,
            "text": text,
            "n_prompt": n_prompt,
            "n_out": n_out,
            "finish": finish,
            "prefill_ms": prefill_ms,
            "gen_ms": gen_ms,
            "compile_ms": compile_ms,
            "first_mask_ms": first_mask_ms,
            "sample_mean_ms": if sample_ms.is_empty() { 0.0 } else { sample_ms.iter().sum::<f64>() / sample_ms.len() as f64 },
            "sample_median_ms": median(&mut srt),
            "lookup_covered_tokens": covered,
            "lookup_longest": longest,
            "is_json": serde_json::from_str::<Value>(&text).is_ok(),
        });
        writeln!(fout, "{}", rec).expect("write rec");
        fout.flush().ok();
        eprintln!("  {} n_prompt={} n_out={} prefill={:.0}ms gen={:.0}ms compile={:.2}ms",
                  id, n_prompt, n_out, prefill_ms, gen_ms, compile_ms);
    }
}

/// Grammar acceptance check: does the per-turn grammar accept (or reject) a given output text?
/// checks.jsonl line: {"id","schema","text"}  ->  out.jsonl line: {"id","accepted":bool,"chars":n}
pub fn cmd_grammacheck(model_path: &str, chk_path: &str, out_path: &str) {
    let l = load_model(model_path, 999);
    let checks = read_lines(chk_path);
    #[cfg(feature = "llg")]
    {
        let env = LlamaSampler::llguidance_tok_env(&l.model);
        let factory = llguidance::ParserFactory::new_simple(&env).expect("factory");
        let mut fout = OpenOptions::new().create(true).append(true).open(out_path).expect("out open");
        for c in &checks {
            let id = c["id"].as_str().unwrap_or("");
            let text = c["text"].as_str().unwrap_or("");
            let schema = &c["schema"];
            let tc = Instant::now();
            let mut accepted = false;
            let mut err = String::new();
            match matcher_for(&factory, schema) {
                Ok(mut m) => {
                    let toks: Vec<i32> = l
                        .model
                        .vocab()
                        .tokenize(text.as_bytes(), false, false)
                        .iter()
                        .map(|t| t.0)
                        .collect();
                    let mut ok = true;
                    for t in &toks {
                        if let Err(e) = m.consume_token(*t as u32) {
                            ok = false;
                            err = format!("{e}");
                            break;
                        }
                    }
                    if ok {
                        accepted = m.is_accepting().unwrap_or(false);
                        if !accepted {
                            err = "not accepting".to_string();
                        }
                    }
                }
                Err(e) => err = format!("compile: {e}"),
            }
            let rec = json!({"id": id, "accepted": accepted, "err": err,
                             "compile_ms": tc.elapsed().as_secs_f64() * 1000.0});
            writeln!(fout, "{}", rec).expect("write rec");
            fout.flush().ok();
        }
        println!("{}", json!({"checked": checks.len(), "load_ms": l.load_ms}));
    }
    #[cfg(not(feature = "llg"))]
    {
        let _ = (checks.len(), out_path);
        println!("{}", json!({"note": "built without llg"}));
    }
}

/// Token counts for arbitrary strings (H-tok): strings.jsonl line {"id","list":[str,...]}
pub fn cmd_tokcount(model_path: &str, in_path: &str, out_path: &str) {
    let l = load_model(model_path, 999);
    let rows = read_lines(in_path);
    let v = l.model.vocab();
    let mut fout = OpenOptions::new().create(true).append(true).open(out_path).expect("out open");
    for r in &rows {
        let id = r["id"].as_str().unwrap_or("");
        let mut counts = serde_json::Map::new();
        if let Some(list) = r["list"].as_array() {
            for s in list {
                let txt = s.as_str().unwrap_or("");
                let n = v.tokenize(txt.as_bytes(), false, false).len();
                counts.insert(txt.to_string(), json!(n));
            }
        }
        writeln!(fout, "{}", json!({"id": id, "counts": counts})).expect("write");
        fout.flush().ok();
    }
    println!("{}", json!({"rows": rows.len()}));
}

pub fn run() {
    let cmd = env::args().nth(1).unwrap_or_default();
    let m = arg(2);
    let model = if m.is_empty() || m == "-" { DEFAULT_MODEL.to_string() } else { m };
    match cmd.as_str() {
        "runtime" => cmd_runtime(&model, &arg(3), &arg(4)),
        "grammacheck" => cmd_grammacheck(&model, &arg(3), &arg(4)),
        "tokcount" => cmd_tokcount(&model, &arg(3), &arg(4)),
        _ => unreachable!(),
    }
}
