use std::time::Instant;
use mistralrs::{GgufModelBuilder, RequestBuilder, TextMessageRole};
use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/Users/mds/.hermes/cache/scratch/codex-research-R1/models/".to_string());
    let file = std::env::args().nth(2).unwrap_or_else(|| "Qwen3.5-2B-Q4_K_M.gguf".to_string());
    let t = Instant::now();
    let res = GgufModelBuilder::new(dir.clone(), vec![file.clone()]).with_logging().build().await;
    let model = match res {
        Ok(m) => m,
        Err(e) => {
            println!("{{\"load_ok\":false,\"load_ms\":{:.1},\"error\":{:?}}}", t.elapsed().as_secs_f64()*1000.0, format!("{e:#}"));
            return Ok(());
        }
    };
    let load_ms = t.elapsed().as_secs_f64()*1000.0;
    let req = RequestBuilder::new().add_message(TextMessageRole::User, "Reply with the single word hello.").enable_thinking(false);
    let t1 = Instant::now();
    let resp = model.send_chat_request(req).await?;
    let gen_s = t1.elapsed().as_secs_f64();
    println!("{{\"load_ok\":true,\"load_ms\":{:.1},\"latency_s\":{:.2},\"text\":{:?},\"usage_prompt_tps\":{:?},\"usage_compl_tps\":{:?}}}",
        load_ms, gen_s,
        resp.choices[0].message.content.clone().unwrap_or_default(),
        resp.usage.avg_prompt_tok_per_sec, resp.usage.avg_compl_tok_per_sec);
    Ok(())
}
