//! Model serving (§37.5, §30.17, SR-16): the node's model catalog and the deterministic stub
//! inference seam.
//!
//! A node advertises models, context and queue depth (`MODEL_CAPS`); a `models.serve` grant lets a
//! peer call `MODEL_INFER`/`MODEL_EMBED`/`MODEL_RERANK`. **Weights never travel**: the request and
//! the answer cross the boundary, the model stays on the serving node. Where no local model is
//! installed the stub answers deterministically (`stub: true`), so the transport, the grant, the
//! context bound and the audit are exercised without weights; a real backend replaces `infer`.

use serde_json::{Value as JsonValue, json};

/// One advertised model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    /// The model name.
    pub name: String,
    /// The class (`coding`, `general`, `embed`, `rerank`).
    pub class: String,
    /// The context window (`ctx_max` tokens).
    pub ctx_max: u64,
    /// How many requests are queued right now.
    pub queue_depth: u32,
    /// Whether the model is served by the stub seam rather than local weights.
    pub stub: bool,
}

/// The models this node serves (deterministic stubs in part B).
pub fn models() -> Vec<ModelInfo> {
    let entry = |name: &str, class: &str, ctx_max: u64| ModelInfo {
        name: name.to_string(),
        class: class.to_string(),
        ctx_max,
        queue_depth: 0,
        stub: true,
    };
    vec![
        entry("coding", "coding", 32_768),
        entry("general", "general", 16_384),
        entry("embed", "embed", 8_192),
        entry("rerank", "rerank", 8_192),
    ]
}

/// The `MODEL_CAPS` answer: models, context, queue depth, stub flag.
pub fn caps_json() -> JsonValue {
    json!({
        "models": models().iter().map(|model| json!({
            "name": model.name,
            "class": model.class,
            "ctx_max": model.ctx_max,
            "queue_depth": model.queue_depth,
            "stub": model.stub,
        })).collect::<Vec<_>>(),
        "stub": true,
        "weights_travel": false,
    })
}

/// The model class for a request: the class recorded in the catalog for `model`, else the model
/// name, else `general`.
pub fn class_of(model: &str) -> String {
    for info in models() {
        if info.name == model {
            return info.class;
        }
    }
    model.to_string()
}

/// The context window for a model (0 = unknown).
pub fn ctx_of(model: &str) -> u64 {
    models()
        .iter()
        .find(|info| info.name == model || info.class == model)
        .map(|info| info.ctx_max)
        .unwrap_or(0)
}

/// A deterministic stub completion (`tokens_in` = prompt chars / 4, `tokens_out` bounded by
/// `max_tokens`).
pub fn infer(model: &str, prompt: &str, max_tokens: u64) -> JsonValue {
    let tokens_in = (prompt.len() as u64).div_ceil(4);
    let field = blake3::hash(prompt.as_bytes()).to_hex()[..8].to_string();
    let text = format!(
        "[{model}:stub] {} chars in ({field}), echo: {}",
        prompt.len(),
        prompt.chars().take(48).collect::<String>()
    );
    let tokens_out = max_tokens.min(tokens_in.max(1));
    json!({
        "model": model,
        "text": text,
        "tokens_in": tokens_in,
        "tokens_out": tokens_out,
        "stub": true,
    })
}

/// A deterministic 8-dimension embedding from blake3.
pub fn embed(model: &str, input: &str) -> JsonValue {
    let digest = blake3::hash(format!("{model}:{input}").as_bytes());
    let bytes = digest.as_bytes();
    let vector: Vec<f64> = (0..8)
        .map(|index| (f64::from(bytes[index]) - 127.5) / 127.5)
        .collect();
    json!({"model": model, "dim": vector.len(), "vector": vector, "stub": true})
}

/// Deterministic rerank scores: shared-token count divided by the document length bucket.
pub fn rerank(model: &str, query: &str, documents: &[String]) -> JsonValue {
    let tokens: Vec<&str> = query.split_whitespace().collect();
    let mut scored: Vec<JsonValue> = documents
        .iter()
        .enumerate()
        .map(|(index, document)| {
            let shared = tokens
                .iter()
                .filter(|token| document.contains(**token))
                .count();
            let score = shared as f64 / (documents.len().max(1) as f64 + index as f64);
            json!({"index": index, "score": score})
        })
        .collect();
    scored.sort_by(|a, b| {
        b["score"]
            .as_f64()
            .partial_cmp(&a["score"].as_f64())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    json!({"model": model, "scores": scored, "stub": true})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stub_is_deterministic_and_the_catalog_names_the_models() {
        let first = infer("coding", "write a hashmap", 64);
        let second = infer("coding", "write a hashmap", 64);
        assert_eq!(first, second);
        assert_eq!(first["stub"], true);
        assert!(first["text"].as_str().unwrap_or("").contains("coding:stub"));
        assert_eq!(class_of("coding"), "coding");
        assert_eq!(ctx_of("coding"), 32_768);
        let caps = caps_json();
        assert_eq!(caps["weights_travel"], false);
        assert_eq!(caps["models"].as_array().map(|m| m.len()), Some(4));
        let embedding = embed("embed", "hello");
        assert_eq!(embedding["vector"].as_array().map(|v| v.len()), Some(8));
        let ranked = rerank(
            "rerank",
            "hash map",
            &["a hashmap".to_string(), "unrelated".to_string()],
        );
        assert_eq!(ranked["scores"][0]["index"], 0);
    }
}
