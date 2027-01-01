//! `codex embed` — a small probe for the model runtime (T142; ORD-168): embed texts through
//! `codex-models` (`OrtEmbedder` from the resolved model dir, or the hermetic `TinyEmbedder`),
//! printing the contract hash, dims, norms and whether the semantic tier is degraded.

use codex_models::{ModelError, ModelRuntime, OrtEmbedder, TinyEmbedder, l2_norm};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};

pub(crate) fn run(texts: &[String], json: bool, tiny: bool) -> Result<String, CodexError> {
    let runtime: Box<dyn ModelRuntime> = if tiny {
        Box::new(TinyEmbedder::new())
    } else {
        Box::new(OrtEmbedder::from_env())
    };
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let started = std::time::Instant::now();
    let result = runtime.embed(&refs);
    let elapsed_ms = started.elapsed().as_millis();
    let state = runtime.state();
    let degrade = runtime.degradation();
    match result {
        Ok(vectors) => {
            if json {
                let rows: Vec<serde_json::Value> = texts
                    .iter()
                    .zip(&vectors)
                    .map(|(text, vector)| {
                        serde_json::json!({
                            "text": text,
                            "dims": vector.len(),
                            "norm": l2_norm(vector),
                            "head": &vector[..vector.len().min(8)],
                        })
                    })
                    .collect();
                let payload = serde_json::json!({
                    "model_id": runtime.contract().model_id,
                    "contract_hash": runtime.contract_hash(),
                    "dims": runtime.contract().dims,
                    "pooling": runtime.contract().pooling,
                    "normalise": runtime.contract().normalise,
                    "quant": runtime.contract().quant,
                    "elapsed_ms": elapsed_ms,
                    "loaded": state.loaded,
                    "loads": state.loads,
                    "degraded": degrade.as_ref().map(|d| d.reason.clone()),
                    "vectors": rows,
                });
                Ok(format!(
                    "{}\n",
                    serde_json::to_string_pretty(&payload).unwrap_or_default()
                ))
            } else {
                let mut out = String::new();
                out.push_str(&format!(
                    "runtime: {} · contract {}\n",
                    runtime.contract().model_id,
                    runtime.contract_hash()
                ));
                out.push_str(&format!(
                    "dims: {} · pooling {} · normalise {} · quant {}\n",
                    runtime.contract().dims,
                    runtime.contract().pooling,
                    runtime.contract().normalise,
                    runtime.contract().quant
                ));
                out.push_str(&format!(
                    "state: loaded {} · loads {} · last_used {:?}\n",
                    state.loaded, state.loads, state.last_used_unix
                ));
                out.push_str(&format!("elapsed: {elapsed_ms} ms\n"));
                for (text, vector) in texts.iter().zip(&vectors) {
                    let head: Vec<String> =
                        vector.iter().take(4).map(|v| format!("{v:.5}")).collect();
                    out.push_str(&format!(
                        "vector: norm {:.6} · head [{}] · {text}\n",
                        l2_norm(vector),
                        head.join(", ")
                    ));
                }
                Ok(out)
            }
        }
        // a degraded semantic tier is not an error: report it and answer lexically somewhere else
        Err(ModelError::Unavailable(reason)) => {
            let mut out = String::new();
            out.push_str(&format!(
                "runtime: {} · contract {}\n",
                runtime.contract().model_id,
                runtime.contract_hash()
            ));
            out.push_str(&format!("degraded: semantic off — {reason}\n"));
            Ok(out)
        }
        Err(error) => Err(CodexError::Coded(ErrorPayload::new(
            ErrorCode::Validation,
            error.to_string(),
        ))),
    }
}
