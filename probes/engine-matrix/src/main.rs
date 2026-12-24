// engine-matrix probe: llama-cpp-2 (=0.1.161) + llguidance (llg) vs GBNF / greedy.
// Subcommands:
//   info <model>
//   tokcheck <model>
//   maskcheck <model>
//   compile <model> <fixed.json> <cards.json>
//   tax <model> <texts.jsonl> <schema.json> <gbnf>
//   eval <model> <llg|gbnf> <texts.jsonl> <set.jsonl> <preamble.txt> <schema.json|-> <gbnf|-> <out.jsonl> <limit> [ids-csv]

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::num::NonZeroU32;
use std::time::Instant;

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use serde_json::{json, Value};

mod knobs;
mod runtime;

pub const DEFAULT_MODEL: &str =
    "/Users/mds/.hermes/cache/scratch/codex-research-R1/models/Qwen3.5-2B-Q4_K_M.gguf";

fn arg(i: usize) -> String {
    env::args().nth(i).unwrap_or_default()
}

struct Loaded {
    backend: LlamaBackend,
    model: LlamaModel,
    load_ms: f64,
}

fn load_model(path: &str, ngl: u32) -> Loaded {
    // Step K (2-R37): EM_* env knobs override the call-site defaults (see knobs.rs).
    knobs::load_backends_maybe();
    let k = knobs::Knobs::from_env();
    let ngl_eff = if env::var("EM_NGL").is_ok() { k.ngl } else { ngl };
    let backend = LlamaBackend::init().expect("backend init failed");
    let t = Instant::now();
    let mut params = k.model_params();
    if env::var("EM_NGL").is_err() {
        params = params.with_n_gpu_layers(ngl_eff);
    }
    let model = LlamaModel::load_from_file(&backend, path, &params).expect("model load failed");
    let load_ms = t.elapsed().as_secs_f64() * 1000.0;
    Loaded { backend, model, load_ms }
}

fn new_ctx<'a>(l: &'a Loaded, n_ctx: u32, n_threads: i32) -> llama_cpp_2::context::LlamaContext<'a> {
    let k = knobs::Knobs::from_env();
    let p = if env::var("EM_FLASH").is_ok()
        || env::var("EM_TK").is_ok()
        || env::var("EM_TV").is_ok()
        || env::var("EM_UBATCH").is_ok()
        || env::var("EM_BATCH").is_ok()
        || env::var("EM_CTX").is_ok()
        || env::var("EM_THREADS").is_ok()
        || env::var("EM_RS").is_ok()
    {
        let mut c = k.ctx_params();
        if env::var("EM_CTX").is_err() {
            c = c.with_n_ctx(NonZeroU32::new(n_ctx));
        }
        if env::var("EM_THREADS").is_err() {
            c = c.with_n_threads(n_threads).with_n_threads_batch(n_threads);
        }
        if env::var("EM_BATCH").is_err() {
            c = c.with_n_batch(4096);
        }
        c
    } else {
        LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(n_ctx))
            .with_n_threads(n_threads)
            .with_n_threads_batch(n_threads)
            .with_n_batch(4096)
    };
    l.model.new_context(&l.backend, p).expect("context failed")
}

fn median(v: &mut Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

fn pct(v: &mut Vec<f64>, q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let i = ((v.len() - 1) as f64 * q).round() as usize;
    v[i]
}

#[cfg(feature = "llg")]
fn tok_env_for(model: &LlamaModel) -> (toktrie::TokEnv, f64) {
    let t = Instant::now();
    let env = LlamaSampler::llguidance_tok_env(model);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    (env, ms)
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

fn cmd_info(model_path: &str) {
    let l = load_model(model_path, 999);
    let v = l.model.vocab();
    let eog: Vec<i32> = (0..v.n_tokens()).filter(|i| v.is_eog(LlamaToken(*i))).collect();
    let mut special = serde_json::Map::new();
    for s in ["<|im_end|>", "<|im_start|>", "<|endoftext|>", "<|end_of_text|>", "<think>", "</think>"] {
        let ids_special: Vec<i32> = v.tokenize(s.as_bytes(), false, true).iter().map(|t| t.0).collect();
        let ids_plain: Vec<i32> = v.tokenize(s.as_bytes(), false, false).iter().map(|t| t.0).collect();
        let pieces: Vec<String> = ids_special
            .iter()
            .map(|id| String::from_utf8_lossy(&v.token_to_piece(LlamaToken(*id), false, None)).to_string())
            .collect();
        special.insert(s.to_string(), json!({"special_ids": ids_special, "plain_ids": ids_plain, "pieces": pieces}));
    }
    let out = json!({
        "model": model_path,
        "load_ms": l.load_ms,
        "n_vocab": v.n_tokens(),
        "n_ctx_train": l.model.n_ctx_train(),
        "n_layer": l.model.n_layer(),
        "is_hybrid": l.model.is_hybrid(),
        "bos": v.bos().0, "eos": v.eos().0, "eot": v.eot().0, "sep": v.sep().0,
        "pad": v.pad().0, "nl": v.nl().0, "should_add_bos": v.should_add_bos(),
        "n_eog": eog.len(), "eog_ids": eog,
        "is_eog_eos": v.is_eog(v.eos()), "is_eog_eot": v.is_eog(v.eot()),
        "special_tokens": Value::Object(special),
    });
    println!("{}", out);
}

fn cmd_tokcheck(model_path: &str) {
    let l = load_model(model_path, 999);
    let v = l.model.vocab();
    let mut out = serde_json::Map::new();
    out.insert("model".into(), json!(model_path));
    out.insert("n_vocab".into(), json!(v.n_tokens()));
    #[cfg(not(feature = "llg"))]
    {
        out.insert("note".into(), json!("built without llg feature"));
        println!("{}", Value::Object(out));
    }
    #[cfg(feature = "llg")]
    {
        let (env, env_ms) = tok_env_for(&l.model);
        let trie = env.tok_trie();
        out.insert("tok_env_build_ms".into(), json!(env_ms));
        let eog: Vec<u32> = (0..v.n_tokens())
            .filter(|i| v.is_eog(LlamaToken(*i)))
            .map(|i| i as u32)
            .collect();
        out.insert("eog_ids".into(), json!(eog));
        out.insert("eog_count".into(), json!(eog.len()));
        let mut mismatches = Vec::new();
        let mut diff = 0usize;
        let mut special_marked = 0usize;
        for i in 0..v.n_tokens() {
            let tok = LlamaToken(i);
            let mut bytes = v.token_to_piece(tok, false, None);
            if bytes.is_empty() {
                let sp = v.token_to_piece(tok, true, None);
                if !sp.is_empty() {
                    let mut m = vec![0xFFu8];
                    m.extend_from_slice(&sp);
                    bytes = m;
                    special_marked += 1;
                }
            }
            let tbytes = trie.token(i as u32);
            if tbytes != bytes.as_slice() {
                diff += 1;
                if mismatches.len() < 12 {
                    mismatches.push(json!({"id": i, "model": String::from_utf8_lossy(&bytes), "trie": String::from_utf8_lossy(tbytes)}));
                }
            }
        }
        out.insert("trie_byte_mismatches".into(), json!(diff));
        out.insert("trie_byte_mismatch_examples".into(), json!(mismatches));
        out.insert("special_marked_tokens".into(), json!(special_marked));

        let factory = llguidance::ParserFactory::new_simple(&env).expect("factory");
        let schema = json!({"type":"object","additionalProperties":false,
            "required":["summary","options","subcommands"],
            "properties":{
                "summary":{"type":"string","maxLength":600},
                "options":{"type":"array","maxItems":100,"items":{"type":"object","additionalProperties":false,"required":["name"],"properties":{"name":{"type":"string","maxLength":48}}}},
                "subcommands":{"type":"array","maxItems":80,"items":{"type":"string","maxLength":48}}}});
        let tricky: Vec<&str> = vec![
            "--[no-]color", "--no-color", "--color", "-?", "--opt=value",
            "café", "naïve", "—", "–", "…", "日本語", "Ελληνικά", "😀",
            "--foo_bar", "a\\b", "quote\"x", "line\nbreak", "tab\there",
            "e\u{0301}", "\u{200b}", "μs", "±1", "ﬁle", "🦀-flag",
            "--fix-multibyte-€", "naïve--café", "选项", "§2.1", "→",
        ];
        let mut ok = 0usize;
        let mut fails = Vec::new();
        for s in &tricky {
            for wrapper in [0u8, 1u8] {
                let doc = if wrapper == 0 {
                    json!({"summary": s, "options": [{"name": s}], "subcommands": [s]}).to_string()
                } else {
                    json!({"summary": format!("pre {} post", s), "options": [{"name": "--x"}], "subcommands": []}).to_string()
                };
                let toks: Vec<u32> = v
                    .tokenize(doc.as_bytes(), false, false)
                    .iter()
                    .map(|t| t.0 as u32)
                    .collect();
                let mut m = match matcher_for(&factory, &schema) {
                    Ok(m) => m,
                    Err(e) => { fails.push(json!({"s": s, "err": e})); continue; }
                };
                let mut good = true;
                for t in &toks {
                    if let Err(e) = m.consume_token(*t) {
                        good = false;
                        fails.push(json!({"s": s, "wrapper": wrapper, "tok": t, "err": format!("{e}")}));
                        break;
                    }
                }
                if good {
                    match m.compute_mask_or_eos() {
                        Ok(mask) => {
                            if mask.is_allowed(trie.eos_token()) || m.is_accepting().unwrap_or(false) {
                                ok += 1;
                            } else {
                                fails.push(json!({"s": s, "wrapper": wrapper, "err": "not accepting after full doc"}));
                            }
                        }
                        Err(e) => fails.push(json!({"s": s, "wrapper": wrapper, "err": format!("mask: {e}")})),
                    }
                }
            }
        }
        out.insert("tricky_strings_cases".into(), json!(tricky.len() * 2));
        out.insert("tricky_strings_ok".into(), json!(ok));
        out.insert("tricky_strings_fails".into(), json!(fails));
        let im_end_ids: Vec<u32> = v
            .tokenize("<|im_end|>".as_bytes(), false, true)
            .iter()
            .map(|t| t.0 as u32)
            .collect();
        out.insert("im_end_token_ids".into(), json!(im_end_ids));
        out.insert("im_end_is_eos_in_trie".into(), json!(im_end_ids.iter().any(|i| *i == trie.eos_token())));
        out.insert("trie_eos_token".into(), json!(trie.eos_token()));
        out.insert("trie_eos_tokens".into(), json!(trie.eos_tokens()));
        out.insert("model_eot".into(), json!(v.eot().0));
        out.insert("model_eos".into(), json!(v.eos().0));
        println!("{}", Value::Object(out));
    }
}

fn cmd_maskcheck(model_path: &str) {
    let l = load_model(model_path, 999);
    let v = l.model.vocab();
    let mut out = serde_json::Map::new();
    out.insert("model".into(), json!(model_path));
    #[cfg(not(feature = "llg"))]
    {
        out.insert("note".into(), json!("built without llg feature"));
        println!("{}", Value::Object(out));
    }
    #[cfg(feature = "llg")]
    {
        let (env, env_ms) = tok_env_for(&l.model);
        out.insert("tok_env_build_ms".into(), json!(env_ms));
        let factory = llguidance::ParserFactory::new_simple(&env).expect("factory");

        let accepts = |schema: &Value, text: &str| -> bool {
            let mut m = match matcher_for(&factory, schema) {
                Ok(m) => m,
                Err(_) => return false,
            };
            let toks: Vec<u32> = v
                .tokenize(text.as_bytes(), false, false)
                .iter()
                .map(|t| t.0 as u32)
                .collect();
            for t in &toks {
                if m.consume_token(*t).is_err() {
                    return false;
                }
            }
            m.is_accepting().unwrap_or(false)
        };

        let s7000 = json!({"type":"object","additionalProperties":false,"required":["s"],"properties":{"s":{"type":"string","maxLength":7000}}});
        let doc = |n: usize| -> String {
            let body: String = std::iter::repeat('a').take(n).collect();
            format!("{{\"s\":\"{}\"}}", body)
        };
        out.insert("maxLength7000_7000_accepted".into(), json!(accepts(&s7000, &doc(7000))));
        out.insert("maxLength7000_6999_accepted".into(), json!(accepts(&s7000, &doc(6999))));
        // explicit rejection results (true = rejected)
        out.insert("maxLength7000_7001_rejected".into(), json!(!accepts(&s7000, &doc(7001))));
        out.insert("maxLength7000_7500_rejected".into(), json!(!accepts(&s7000, &doc(7500))));

        {
            let mut m = matcher_for(&factory, &s7000).unwrap();
            let prefix = v.tokenize(b"{\"s\":\"", false, false);
            for t in prefix { m.consume_token(t.0 as u32).unwrap(); }
            let a_tok: u32 = v.tokenize(b"aaaa", false, false)[0].0 as u32;
            let mut n = 0usize;
            while n < 8000 {
                let mask = m.compute_mask_or_eos().unwrap();
                if !mask.is_allowed(a_tok) {
                    break;
                }
                if m.consume_token(a_tok).is_err() {
                    break;
                }
                n += v.token_to_piece(LlamaToken(a_tok as i32), false, None).len();
            }
            out.insert("maxLength7000_consumed_chars_before_block".into(), json!(n));
        }

        let pat = json!({"type":"object","additionalProperties":false,"required":["name"],"properties":{"name":{"type":"string","pattern":"^--[a-z][a-z0-9-]+$"}}});
        let cases = [
            ("--foo-bar", true), ("--version", true), ("--a", false), ("--a1-b2", true),
            ("--Foo", false), ("--foo_bar", false), ("-x", false), ("foo", false),
            ("--1foo", false), ("--foo bar", false), ("--foo-", true), ("--foo--bar", true),
            ("--", false), ("--foo\n", false), ("--é", false),
        ];
        let mut pat_results = Vec::new();
        for (name, expect) in cases {
            let text = json!({"name": name}).to_string();
            let got = accepts(&pat, &text);
            pat_results.push(json!({"name": name, "expected": expect, "accepted": got, "ok": got == expect}));
        }
        out.insert("pattern_results".into(), json!(pat_results));

        let cards: Vec<String> = (0..50).map(|i| format!("card-{:02}", i)).collect();
        let en = json!({"type":"string","enum": cards});
        let mut enum_res = Vec::new();
        for (s, expect) in [("card-00", true), ("card-49", true), ("card-50", false), ("card-0", false)] {
            let text = serde_json::to_string(s).unwrap();
            let got = accepts(&en, &text);
            enum_res.push(json!({"value": s, "expected": expect, "accepted": got, "ok": got == expect}));
        }
        out.insert("enum_results".into(), json!(enum_res));

        let num = json!({"type":"object","additionalProperties":false,"required":["n"],"properties":{"n":{"type":"integer","minimum":1,"maximum":10}}});
        let mut num_res = Vec::new();
        for (s, expect) in [("5", true), ("1", true), ("10", true), ("0", false), ("11", false), ("5.5", false), ("-3", false)] {
            let text = format!("{{\"n\":{}}}", s);
            let got = accepts(&num, &text);
            num_res.push(json!({"value": s, "expected": expect, "accepted": got, "ok": got == expect}));
        }
        out.insert("numeric_results".into(), json!(num_res));

        let mi = json!({"type":"array","maxItems":3,"items":{"type":"string","maxLength":4}});
        let mi_cases = [
            ("[]", true), ("[\"a\"]", true), ("[\"a\",\"b\",\"c\"]", true), ("[\"a\",\"b\",\"c\",\"d\"]", false),
        ];
        let mut mi_res = Vec::new();
        for (s, expect) in mi_cases {
            let got = accepts(&mi, s);
            mi_res.push(json!({"value": s, "expected": expect, "accepted": got, "ok": got == expect}));
        }
        out.insert("maxItems_results".into(), json!(mi_res));

        let bad = json!({"type":"object","properties":{"x":{"type":"string","minLength":10,"maxLength":2}}});
        out.insert("contradictory_schema_compiles".into(), json!(matcher_for(&factory, &bad).is_ok()));

        let unknown = json!({"type":"object","properties":{"x":{"type":"string","format":"uuid"}},"required":["x"]});
        let fmt = accepts(&unknown, "{\"x\":\"not-a-uuid\"}");
        out.insert("format_uuid_accepts_non_uuid".into(), json!(fmt));

        println!("{}", Value::Object(out));
    }
}

fn cmd_compile(model_path: &str, fixed: &str, cards: &str) {
    let l = load_model(model_path, 999);
    let mut out = serde_json::Map::new();
    out.insert("model".into(), json!(model_path));
    out.insert("load_ms".into(), json!(l.load_ms));
    #[cfg(not(feature = "llg"))]
    {
        out.insert("note".into(), json!("built without llg feature"));
        println!("{}", Value::Object(out));
    }
    #[cfg(feature = "llg")]
    {
        let (env, env_ms) = tok_env_for(&l.model);
        let tf = Instant::now();
        let factory = llguidance::ParserFactory::new_simple(&env).expect("factory");
        let factory_ms = tf.elapsed().as_secs_f64() * 1000.0;
        out.insert("tok_env_build_ms".into(), json!(env_ms));
        out.insert("factory_init_ms".into(), json!(factory_ms));
        let mut schemas = serde_json::Map::new();
        for (name, path) in [("fixed", fixed), ("cards50", cards)] {
            let txt = fs::read_to_string(path).expect("schema read");
            let schema: Value = serde_json::from_str(&txt).expect("schema json");
            let mut times = Vec::new();
            let mut err = None;
            let mut cold_ms = 0.0;
            for it in 0..15 {
                let t = Instant::now();
                match matcher_for(&factory, &schema) {
                    Ok(mut m) => {
                        let ms = t.elapsed().as_secs_f64() * 1000.0;
                        if it == 0 {
                            cold_ms = ms;
                            let tm = Instant::now();
                            let _ = m.compute_mask();
                            let first_mask_ms = tm.elapsed().as_secs_f64() * 1000.0;
                            schemas.insert(format!("{}_first_mask_ms", name), json!(first_mask_ms));
                        }
                        times.push(ms);
                    }
                    Err(e) => { err = Some(e); break; }
                }
            }
            if let Some(e) = err {
                schemas.insert(name.to_string(), json!({"error": e}));
            } else {
                let mut ts = times.clone();
                schemas.insert(format!("{}_compile_ms", name), json!({
                    "iterations": times.len(),
                    "cold": cold_ms,
                    "median": median(&mut ts),
                    "min": times.iter().cloned().fold(f64::INFINITY, f64::min),
                    "max": times.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
                    "all": times,
                }));
            }
            schemas.insert(format!("{}_schema_bytes", name), json!(txt.len()));
        }
        out.insert("schemas".into(), Value::Object(schemas));
        println!("{}", Value::Object(out));
    }
}

#[cfg(feature = "llg")]
fn build_sampler(
    mode: &str,
    model: &LlamaModel,
    factory: &llguidance::ParserFactory,
    schema: &Value,
    gbnf: &str,
) -> LlamaSampler {
    match mode {
        "llg" => {
            let m = matcher_for(factory, schema).expect("matcher");
            LlamaSampler::chain_simple([LlamaSampler::from(m), LlamaSampler::greedy()])
        }
        "gbnf" => {
            let g = LlamaSampler::grammar(model, gbnf, "root").expect("gbnf compile");
            LlamaSampler::chain_simple([g, LlamaSampler::greedy()])
        }
        _ => LlamaSampler::greedy(),
    }
}

#[cfg(not(feature = "llg"))]
fn build_sampler(mode: &str, model: &LlamaModel, gbnf: &str) -> LlamaSampler {
    match mode {
        "gbnf" => {
            let g = LlamaSampler::grammar(model, gbnf, "root").expect("gbnf compile");
            LlamaSampler::chain_simple([g, LlamaSampler::greedy()])
        }
        _ => LlamaSampler::greedy(),
    }
}

fn cmd_tax(model_path: &str, texts: &str, schema_path: &str, gbnf_path: &str) {
    let l = load_model(model_path, 999);
    let texts_txt = fs::read_to_string(texts).unwrap();
    let first = texts_txt.lines().next().unwrap();
    let v: Value = serde_json::from_str(first).unwrap();
    let doc_text: String = v["text"].as_str().unwrap_or("").chars().take(12000).collect();
    let pre = "You are a principal-level computer systems engineer and principal researcher. You inspect program documentation and extract what it reveals. Extract the options from this documentation into the JSON schema.\nReturn one JSON object with three fields: \"summary\", one plain sentence of at most 600 characters saying what the program does; \"options\", every command-line option the text gives, each listed by its exact name as printed, keeping its leading dashes; \"subcommands\", every subcommand the text names, copied exactly. Do not invent: use only names that appear in the text. Copy names verbatim, including dashes. Output only the JSON.";
    let user = format!("Program: {}\n\n{}", "praudit", doc_text);
    let prompt = format!(
        "<|im_start|>system\n{}<|im_end|>\n<|im_start|>user\n{}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n",
        pre, user
    );
    let tokens = l.model.vocab().tokenize(prompt.as_bytes(), true, true);
    let schema: Value = serde_json::from_str(&fs::read_to_string(schema_path).unwrap()).unwrap();
    let gbnf = fs::read_to_string(gbnf_path).unwrap();
    let mut out = serde_json::Map::new();
    out.insert("model".into(), json!(model_path));
    out.insert("load_ms".into(), json!(l.load_ms));
    out.insert("n_prompt".into(), json!(tokens.len()));
    #[cfg(not(feature = "llg"))]
    {
        let _ = (&schema, &gbnf);
        out.insert("note".into(), json!("built without llg feature"));
        println!("{}", Value::Object(out));
    }
    #[cfg(feature = "llg")]
    {
        let (env, env_ms) = tok_env_for(&l.model);
        let factory = llguidance::ParserFactory::new_simple(&env).expect("factory");
        out.insert("tok_env_build_ms".into(), json!(env_ms));
        let mut modes = serde_json::Map::new();
        for mode in ["plain", "gbnf", "llg"] {
            for rep in 0..2 {
                let mut ctx = new_ctx(&l, 8192, 4);
                let t_prompt = Instant::now();
                let mut batch = LlamaBatch::new(4096, 1);
                batch.add_sequence(&tokens, 0, false).expect("batch add");
                ctx.decode(&mut batch).expect("prompt decode");
                let prompt_ms = t_prompt.elapsed().as_secs_f64() * 1000.0;
                let mut sampler = build_sampler(mode, &l.model, &factory, &schema, &gbnf);
                let n_target = 250usize;
                let mut sample_ms = Vec::new();
                let mut decode_ms = Vec::new();
                let mut out_bytes: Vec<u8> = Vec::new();
                let mut pos = tokens.len() as i32;
                let t0 = Instant::now();
                let ts = Instant::now();
                let mut tok = sampler.sample(&ctx, -1);
                sample_ms.push(ts.elapsed().as_secs_f64() * 1000.0);
                out_bytes.extend(l.model.vocab().token_to_piece(tok, false, None));
                let mut n_out = 1usize;
                while n_out < n_target && !l.model.vocab().is_eog(tok) {
                    let mut b = LlamaBatch::new(1, 1);
                    b.add(tok, pos, &[0], true).expect("add token");
                    let td = Instant::now();
                    ctx.decode(&mut b).expect("decode token");
                    decode_ms.push(td.elapsed().as_secs_f64() * 1000.0);
                    pos += 1;
                    let ts = Instant::now();
                    tok = sampler.sample(&ctx, -1);
                    sample_ms.push(ts.elapsed().as_secs_f64() * 1000.0);
                    out_bytes.extend(l.model.vocab().token_to_piece(tok, false, None));
                    n_out += 1;
                }
                let gen_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let mut s_sorted = sample_ms.clone();
                let mut d_sorted = decode_ms.clone();
                let key = format!("{}_run{}", mode, rep);
                modes.insert(key, json!({
                    "n_out": n_out,
                    "prompt_tokens": tokens.len(),
                    "prompt_ms": prompt_ms,
                    "prompt_tps": (tokens.len() as f64) / (prompt_ms / 1000.0),
                    "gen_ms": gen_ms,
                    "gen_tps": (n_out as f64) / (gen_ms / 1000.0),
                    "sample_total_ms": sample_ms.iter().sum::<f64>(),
                    "sample_mean_ms": sample_ms.iter().sum::<f64>() / sample_ms.len().max(1) as f64,
                    "sample_median_ms": median(&mut s_sorted),
                    "sample_p95_ms": pct(&mut s_sorted, 0.95),
                    "decode_median_ms": median(&mut d_sorted),
                    "decode_mean_ms": decode_ms.iter().sum::<f64>() / decode_ms.len().max(1) as f64,
                    "first_sample_ms": sample_ms[0],
                    "text_head": String::from_utf8_lossy(&out_bytes).chars().take(300).collect::<String>(),
                }));
            }
        }
        out.insert("modes".into(), Value::Object(modes));
        println!("{}", Value::Object(out));
    }
}

fn cmd_eval(
    model_path: &str,
    mode: &str,
    texts_path: &str,
    set_path: &str,
    preamble_path: &str,
    schema_path: &str,
    gbnf_path: &str,
    out_path: &str,
    limit: usize,
    ids_csv: &str,
) {
    let l = load_model(model_path, 999);
    let tex = fs::read_to_string(texts_path).expect("texts");
    let set = fs::read_to_string(set_path).expect("set");
    let preamble = fs::read_to_string(preamble_path).expect("preamble");
    let preamble = preamble.trim_end();
    let schema: Value = if schema_path != "-" {
        serde_json::from_str(&fs::read_to_string(schema_path).expect("schema")).expect("schema json")
    } else {
        json!({})
    };
    let gbnf = if gbnf_path != "-" {
        fs::read_to_string(gbnf_path).expect("gbnf")
    } else {
        String::new()
    };
    let wanted: Option<Vec<String>> = if ids_csv.is_empty() {
        None
    } else {
        Some(ids_csv.split(',').map(|s| s.trim().to_string()).collect())
    };
    let mut texts = std::collections::HashMap::new();
    for line in tex.lines() {
        if let Ok(v) = serde_json::from_str::<Value>(line) {
            if let Some(id) = v["id"].as_str() {
                texts.insert(
                    id.to_string(),
                    (
                        v["text"].as_str().unwrap_or("").to_string(),
                        v["text_source"].as_str().unwrap_or("").to_string(),
                    ),
                );
            }
        }
    }
    let mut rows: Vec<Value> = Vec::new();
    for line in set.lines() {
        if let Ok(v) = serde_json::from_str::<Value>(line) {
            if let Some(id) = v["id"].as_str() {
                if wanted.as_ref().map(|w| w.contains(&id.to_string())).unwrap_or(true) {
                    rows.push(v);
                }
            }
        }
    }
    rows.truncate(limit);

    #[cfg(feature = "llg")]
    let (tok_env_ms, factory) = {
        let (env, ms) = tok_env_for(&l.model);
        let f = llguidance::ParserFactory::new_simple(&env).expect("factory");
        (ms, Some(f))
    };
    #[cfg(not(feature = "llg"))]
    let (tok_env_ms, factory): (f64, Option<()>) = (0.0, None);

    // Step M (2-R36): model screen knobs. Default keeps the incumbent 2B/Qwen path byte-identical.
    //   SCREEN_TAG  model tag written into each record (default "2B")
    //   SCREEN_TMPL "qwen" (default: incumbent ChatML + no-think prefix) | "auto" (the GGUF's own
    //               chat template, system+user+assistant, add_special=false) | any llama.cpp
    //               template name (e.g. "chatml", "llama3") used as a fallback when the GGUF
    //               carries no template.
    let tag = env::var("SCREEN_TAG").unwrap_or_else(|_| "2B".to_string());
    let tmpl_mode = env::var("SCREEN_TMPL").unwrap_or_else(|_| "qwen".to_string());
    let auto_tmpl: Option<llama_cpp_2::model::LlamaChatTemplate> = if tmpl_mode == "qwen" {
        None
    } else {
        // SCREEN_THINK_OFF=1 (Step M): reasoning-by-default models (granite-4.2, nemotron-3) get
        // their own template with `enable_thinking=false` prepended — the JSON mask forbids a
        //  block, so a thinking prompt is not a fair configuration for them.
        let think_off = env::var("SCREEN_THINK_OFF").ok().as_deref() == Some("1");
        let t = match l.model.chat_template(None) {
            Ok(t) if !think_off => t,
            Ok(_) | Err(_) => {
                let src = if think_off {
                    l.model.meta_val_str("tokenizer.chat_template").unwrap_or_default()
                } else {
                    String::new()
                };
                let src2 = if src.is_empty() {
                    let fb = if tmpl_mode == "auto" { "chatml" } else { tmpl_mode.as_str() };
                    eprintln!("[screen] model has no chat template; using named template '{fb}'");
                    fb.to_string()
                } else {
                    format!("{{% set enable_thinking = false %}}{src}")
                };
                llama_cpp_2::model::LlamaChatTemplate::new(&src2).expect("chat template")
            }
        };
        Some(t)
    };
    eprintln!("[screen] tag={tag} tmpl={tmpl_mode}");

    let mut fout = OpenOptions::new().create(true).append(true).open(out_path).expect("out open");
    for row in &rows {
        let id = row["id"].as_str().unwrap_or("");
        let (full, src) = match texts.get(id) {
            Some((t, s)) => (t.clone(), s.clone()),
            None => continue,
        };
        let window: String = full.chars().take(12000).collect();
        let program = row["program"].as_str().unwrap_or("");
        let user = format!("Program: {}\n\n{}", program, window);
        let prompt = match &auto_tmpl {
            None => format!(
                "<|im_start|>system\n{}<|im_end|>\n<|im_start|>user\n{}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n",
                preamble, user
            ),
            Some(t) => {
                let msgs = [
                    llama_cpp_2::model::LlamaChatMessage::new("system".into(), preamble.to_string())
                        .expect("msg"),
                    llama_cpp_2::model::LlamaChatMessage::new("user".into(), user.clone())
                        .expect("msg"),
                ];
                l.model
                    .apply_chat_template(t, &msgs, true)
                    .unwrap_or_else(|e| panic!("apply_chat_template failed: {e}"))
            }
        };
        let tokens = if auto_tmpl.is_some() {
            l.model.vocab().tokenize(prompt.as_bytes(), false, true)
        } else {
            l.model.vocab().tokenize(prompt.as_bytes(), true, true)
        };
        let n_prompt = tokens.len();
        if env::var("SCREEN_DEBUG").ok().as_deref() == Some("1") && id == "man-00" {
            let head: String = prompt.chars().take(260).collect();
            let tail: String = prompt.chars().rev().take(160).collect::<String>().chars().rev().collect();
            eprintln!("[prompt-head] {head:?}\n[prompt-tail] {tail:?}");
        }
        let n_predict = 3500usize;
        let mut ctx = new_ctx(&l, 8192, 4);
        let t_decode_prompt = Instant::now();
        let mut batch = LlamaBatch::new(4096, 1);
        batch.add_sequence(&tokens, 0, false).expect("batch add");
        ctx.decode(&mut batch).expect("prompt decode");
        let prompt_ms = t_decode_prompt.elapsed().as_secs_f64() * 1000.0;

        #[cfg(feature = "llg")]
        let mut sampler = {
            let f = factory.as_ref().unwrap();
            build_sampler(mode, &l.model, f, &schema, &gbnf)
        };
        #[cfg(not(feature = "llg"))]
        let mut sampler = {
            let _ = (&schema, mode);
            build_sampler(mode, &l.model, &gbnf)
        };

        let t_gen = Instant::now();
        let mut out_bytes: Vec<u8> = Vec::new();
        let mut sample_ms_arr: Vec<f64> = Vec::new();
        let mut pos = n_prompt as i32;
        let ts = Instant::now();
        let mut tok = sampler.sample(&ctx, -1);
        sample_ms_arr.push(ts.elapsed().as_secs_f64() * 1000.0);
        out_bytes.extend(l.model.vocab().token_to_piece(tok, false, None));
        let mut n_out = 1usize;
        while n_out < n_predict && !l.model.vocab().is_eog(tok) {
            let mut b = LlamaBatch::new(1, 1);
            if b.add(tok, pos, &[0], true).is_err() {
                break;
            }
            if ctx.decode(&mut b).is_err() {
                break;
            }
            pos += 1;
            let ts = Instant::now();
            tok = sampler.sample(&ctx, -1);
            sample_ms_arr.push(ts.elapsed().as_secs_f64() * 1000.0);
            out_bytes.extend(l.model.vocab().token_to_piece(tok, false, None));
            n_out += 1;
        }
        let gen_ms = t_gen.elapsed().as_secs_f64() * 1000.0;
        let text = String::from_utf8_lossy(&out_bytes).to_string();
        let valid_json = serde_json::from_str::<Value>(&text).is_ok();
        let finish_reason = if n_out >= n_predict { "length" } else { "eos" };
        let mut s_sorted = sample_ms_arr.clone();
        let rec = json!({
            "id": id,
            "kind": row["kind"],
            "family": row["family"],
            "program": program,
            "model": tag,
            "template": tmpl_mode,
            "engine": if mode == "llg" { "llguidance" } else { mode },
            "mode": mode,
            "level": "P2",
            "n_predict": n_predict,
            "text_source": src,
            "full_chars": full.chars().count(),
            "window_chars": window.chars().count(),
            "prompt_chars": prompt.chars().count(),
            "window_truncated": full.chars().count() > 12000,
            "text_out": text,
            "valid_json": valid_json,
            "finish_reason": finish_reason,
            "tokens_predicted": n_out,
            "tokens_evaluated": n_prompt,
            "timings": {
                "prompt_ms": prompt_ms,
                "prompt_per_second": (n_prompt as f64) / (prompt_ms / 1000.0),
                "predicted_ms": gen_ms,
                "predicted_per_second": (n_out as f64) / (gen_ms / 1000.0),
                "sample_mean_ms": sample_ms_arr.iter().sum::<f64>() / sample_ms_arr.len().max(1) as f64,
                "sample_median_ms": median(&mut s_sorted),
                "sample_p95_ms": pct(&mut s_sorted, 0.95),
            },
            "latency_s": ((prompt_ms + gen_ms) / 1000.0 * 100.0).round() / 100.0,
        });
        writeln!(fout, "{}", rec).expect("write rec");
        fout.flush().ok();
        eprintln!("{} {} n_prompt={} n_out={} valid={}", mode, id, n_prompt, n_out, valid_json);
    }
    println!("{}", json!({"eval_done": rows.len(), "mode": mode, "tok_env_build_ms": tok_env_ms, "load_ms": l.load_ms}));
}

fn main() {
    let cmd0 = env::args().nth(1).unwrap_or_default();
    if matches!(cmd0.as_str(), "runtime" | "grammacheck" | "tokcount") {
        runtime::run();
        return;
    }
    if cmd0 == "turnbench" {
        let model = {
            let m = arg(2);
            if m.is_empty() || m == "-" { DEFAULT_MODEL.to_string() } else { m }
        };
        knobs::cmd_turnbench(&model, &arg(3), &arg(4));
        return;
    }
    let cmd = cmd0;
    let model = {
        let m = arg(2);
        if m.is_empty() || m == "-" { DEFAULT_MODEL.to_string() } else { m }
    };
    match cmd.as_str() {
        "info" => cmd_info(&model),
        "tokcheck" => cmd_tokcheck(&model),
        "maskcheck" => cmd_maskcheck(&model),
        "compile" => cmd_compile(&model, &arg(3), &arg(4)),
        "tax" => cmd_tax(&model, &arg(3), &arg(4), &arg(5)),
        "eval" => {
            let limit: usize = arg(10).parse().unwrap_or(40);
            cmd_eval(&model, &arg(3), &arg(4), &arg(5), &arg(6), &arg(7), &arg(8), &arg(9), limit, &arg(11));
        }
        _ => eprintln!("unknown cmd {cmd}"),
    }
}
