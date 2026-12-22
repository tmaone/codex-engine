use std::env;
use std::fs;
use std::num::NonZeroU32;
use std::time::Instant;

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::llama_backend::LlamaBackend;

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("load");
    let model_path = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("/Users/mds/.hermes/cache/scratch/codex-research-R1/models/Qwen3.5-0.8B-Q4_K_M.gguf");
    let n_ctx: u32 = 4096;
    let n_threads: i32 = env::var("P1_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);

    let t_all = Instant::now();
    let t_init = Instant::now();
    let backend = LlamaBackend::init().expect("backend init failed");
    let backend_ms = t_init.elapsed().as_secs_f64() * 1000.0;

    let ngl: u32 = env::var("P1_NGL").ok().and_then(|v| v.parse().ok()).unwrap_or(999);
    let t_load = Instant::now();
    let model_params = LlamaModelParams::default().with_n_gpu_layers(ngl);
    let model = LlamaModel::load_from_file(&backend, model_path, &model_params)
        .expect("model load failed");
    let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;

    let ctx_params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(n_ctx))
        .with_n_threads(n_threads)
        .with_n_threads_batch(n_threads);
    let t_ctx = Instant::now();
    let mut ctx = model.new_context(&backend, ctx_params).expect("context failed");
    let ctx_ms = t_ctx.elapsed().as_secs_f64() * 1000.0;

    if cmd == "schema" {
        let schema = r#"{"type":"object","properties":{"id":{"type":"string"}},"required":["id"],"additionalProperties":false}"#;
        match llama_cpp_2::json_schema_to_grammar(schema) {
            Ok(g) => println!(
                "{{\"schema_to_grammar_ok\":true,\"grammar_bytes\":{},\"has_root\":{}}}",
                g.len(),
                g.contains("root ::=")
            ),
            Err(e) => println!("{{\"schema_to_grammar_ok\":false,\"err\":\"{}\"}}", e.to_string().replace('"', "'")),
        }
        return;
    }

    let prompt = "Reply with a JSON object for a contract.";
    let tokens = model.vocab().tokenize(prompt.as_bytes(), true, false);
    let n_prompt = tokens.len();

    let t_decode = Instant::now();
    let mut batch = LlamaBatch::new(4096, 1);
    batch
        .add_sequence(&tokens, 0, false)
        .expect("batch add failed");
    ctx.decode(&mut batch).expect("decode failed");
    let prompt_ms = t_decode.elapsed().as_secs_f64() * 1000.0;

    let mut sampler_opt: Option<LlamaSampler> = None;
    let mut grammar_compile_ms = 0.0f64;
    if cmd == "gen" {
        let n_gen: usize = args.get(4).and_then(|v| v.parse().ok()).unwrap_or(1);
        let grammar_path = args.get(3).filter(|s| s.as_str() != "-");
        if let Some(gp) = grammar_path {
            let gstr = fs::read_to_string(gp).expect("grammar file read failed");
            let t_g = Instant::now();
            match LlamaSampler::grammar(&model, &gstr, "root") {
                Ok(gs) => {
                    grammar_compile_ms = t_g.elapsed().as_secs_f64() * 1000.0;
                    sampler_opt = Some(LlamaSampler::chain_simple([gs, LlamaSampler::greedy()]));
                }
                Err(e) => {
                    println!("{{\"grammar_compile_ok\":false,\"err\":\"{:?}\"}}", e);
                    std::process::exit(2);
                }
            }
        } else {
            sampler_opt = Some(LlamaSampler::greedy());
        }
        let mut sampler = sampler_opt.take().unwrap();

        let t_gen = Instant::now();
        let mut out: Vec<u8> = Vec::new();
        let tok0 = sampler.sample(&ctx, -1);
        out.extend(model.vocab().token_to_piece(tok0, false, None));
        let mut last_tok = tok0;
        let mut n_out = 1usize;
        let mut pos = n_prompt as i32;
        let mut first_token_ms = t_gen.elapsed().as_secs_f64() * 1000.0;
        let t_rest = Instant::now();
        while n_out < n_gen {
            let mut b = LlamaBatch::new(1, 1);
            b.add(last_tok, pos, &[0], true).expect("add token failed");
            ctx.decode(&mut b).expect("decode token failed");
            let tok = sampler.sample(&ctx, -1);
            out.extend(model.vocab().token_to_piece(tok, false, None));
            last_tok = tok;
            pos += 1;
            n_out += 1;
            if model.vocab().is_eog(tok) {
                break;
            }
        }
        let rest_ms = t_rest.elapsed().as_secs_f64() * 1000.0;
        let gen_ms = t_gen.elapsed().as_secs_f64() * 1000.0;
        let text = String::from_utf8_lossy(&out);
        let wall_ms = t_all.elapsed().as_secs_f64() * 1000.0;
        println!(
            "{{\"cmd\":\"gen\",\"model\":\"{}\",\"n_vocab\":{},\"n_ctx_train\":{},\"n_threads\":{},\"ngl\":{},\"backend_ms\":{:.3},\"load_ms\":{:.3},\"ctx_ms\":{:.3},\"grammar_compile_ms\":{:.3},\"n_prompt\":{},\"prompt_ms\":{:.3},\"first_token_ms\":{:.3},\"gen_ms\":{:.3},\"rest_ms\":{:.3},\"n_out\":{},\"tok_per_s_rest\":{:.3},\"wall_ms\":{:.3},\"text\":\"{}\"}}",
            model_path,
            model.n_vocab(),
            model.n_ctx_train(),
            n_threads,
            ngl,
            backend_ms,
            load_ms,
            ctx_ms,
            grammar_compile_ms,
            n_prompt,
            prompt_ms,
            first_token_ms,
            gen_ms,
            rest_ms,
            n_out,
            if rest_ms > 0.0 { ((n_out - 1) as f64) / (rest_ms / 1000.0) } else { 0.0 },
            wall_ms,
            text.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "")
        );
    } else {
        // load: sample exactly one token (greedy), report timings
        let mut sampler = LlamaSampler::greedy();
        let t_sample = Instant::now();
        let tok = sampler.sample(&ctx, -1);
        let sample_ms = t_sample.elapsed().as_secs_f64() * 1000.0;
        let wall_ms = t_all.elapsed().as_secs_f64() * 1000.0;
        println!(
            "{{\"cmd\":\"load\",\"model\":\"{}\",\"n_vocab\":{},\"n_ctx_train\":{},\"n_threads\":{},\"ngl\":{},\"backend_ms\":{:.3},\"load_ms\":{:.3},\"ctx_ms\":{:.3},\"n_prompt\":{},\"prompt_ms\":{:.3},\"sample_ms\":{:.3},\"wall_ms\":{:.3},\"sample_token\":{}}}",
            model_path,
            model.n_vocab(),
            model.n_ctx_train(),
            n_threads,
            ngl,
            backend_ms,
            load_ms,
            ctx_ms,
            n_prompt,
            prompt_ms,
            sample_ms,
            wall_ms,
            tok.0
        );
    }
}
