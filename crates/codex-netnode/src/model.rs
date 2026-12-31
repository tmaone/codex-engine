//! Model serving (§37.5, §30.17, SR-16): the node's model catalog, the deterministic stub
//! inference seam, the grammar/schema gate, streaming, and the serving quota.
//!
//! A node advertises models, context and queue depth (`MODEL_CAPS`); a `models.serve` grant lets a
//! peer call `MODEL_INFER`/`MODEL_EMBED`/`MODEL_RERANK`. **Weights never travel**: the request and
//! the answer cross the boundary, the model stays on the serving node. Where no local model is
//! installed the stub answers deterministically (`stub: true`), so the transport, the grant, the
//! context bound and the audit are exercised without weights; a real backend replaces `infer`.
//!
//! T188 adds the serving contract of §30.17: **streaming** (`infer_stream` → `STREAM` frames, then
//! a final `VALUE`), the **schema/grammar gate** (a request may carry a JSON-schema subset; the
//! answer must conform or the op fails `E_GRAMMAR`), the **quota** (`max_concurrent` in flight and
//! `max_requests` per window, refused `E_QUOTA`), and the **real** embedder: `MODEL_EMBED` runs
//! `codex_models::OrtEmbedder` when this host has the embedder model directory, and the
//! deterministic stub otherwise.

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

/// The real embedder, when this host has an embedder model directory (`bge-small-en-v1.5`):
/// `codex_models::OrtEmbedder` runs the ONNX model and returns its vector. `None` when no model
/// is installed (the stub answers then) — a missing model is a recorded degradation, not an error.
pub fn embed_real(input: &str) -> Option<JsonValue> {
    use codex_models::ModelRuntime;
    let embedder = codex_models::OrtEmbedder::from_env();
    let vectors = embedder.embed(&[input]).ok()?;
    let vector = vectors.first()?.clone();
    Some(json!({
        "model": embedder.contract().model_id,
        "dim": vector.len(),
        "vector": vector,
        "stub": false,
        "backend": "ort",
    }))
}

/// `MODEL_EMBED`: the real embedder when a model is installed, the deterministic stub otherwise.
pub fn embed_best(model: &str, input: &str) -> JsonValue {
    embed_real(input).unwrap_or_else(|| embed(model, input))
}

/// The stub completion cut into the pieces a `STREAM` carries: the concatenation is exactly
/// `infer(...)["text"]`, so a streaming reader reconstructs the same answer as a one-shot call.
pub fn infer_stream(model: &str, prompt: &str, max_tokens: u64) -> Vec<String> {
    let answer = infer(model, prompt, max_tokens);
    let text = answer["text"].as_str().unwrap_or("").to_string();
    let mut pieces = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        current.push(character);
        if character == ' ' || character == ',' {
            pieces.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    pieces
}

// ---------------------------------------------------------------- the schema/grammar gate

/// Whether `value` conforms to the request's schema — a JSON-schema subset: `type` (`object`,
/// `array`, `string`, `number`, `integer`, `boolean`, `null`), `required`, `properties`,
/// `additionalProperties`, `items`, `enum`, `minItems`/`maxItems`, `minLength`/`maxLength`,
/// `minimum`/`maximum`. Unknown keywords are ignored; a `$ref` is refused (unsupported).
pub fn conforms(value: &JsonValue, schema: &JsonValue) -> Result<(), String> {
    if let Some(node) = schema.get("$ref").and_then(JsonValue::as_str) {
        return Err(format!("`$ref` ({node}) is not supported by the gate"));
    }
    if let Some(allowed) = schema.get("enum").and_then(JsonValue::as_array)
        && !allowed.iter().any(|candidate| candidate == value)
    {
        return Err(format!("{value} is not one of the enum values"));
    }
    if let Some(kind) = schema.get("type").and_then(JsonValue::as_str) {
        let matches = match kind {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "number" => value.is_number(),
            "integer" => value.is_i64() || value.is_u64(),
            "boolean" => value.is_boolean(),
            "null" => value.is_null(),
            other => return Err(format!("unknown schema type `{other}`")),
        };
        if !matches {
            return Err(format!("expected `{kind}`, got `{value}`"));
        }
    }
    if let Some(text) = value.as_str() {
        if let Some(min) = schema.get("minLength").and_then(JsonValue::as_u64)
            && (text.chars().count() as u64) < min
        {
            return Err(format!("string is shorter than minLength {min}"));
        }
        if let Some(max) = schema.get("maxLength").and_then(JsonValue::as_u64)
            && (text.chars().count() as u64) > max
        {
            return Err(format!("string is longer than maxLength {max}"));
        }
    }
    if let Some(number) = value.as_f64() {
        if let Some(min) = schema.get("minimum").and_then(JsonValue::as_f64)
            && number < min
        {
            return Err(format!("{number} is below minimum {min}"));
        }
        if let Some(max) = schema.get("maximum").and_then(JsonValue::as_f64)
            && number > max
        {
            return Err(format!("{number} is above maximum {max}"));
        }
    }
    if let Some(items) = value.as_array() {
        if let Some(min) = schema.get("minItems").and_then(JsonValue::as_u64)
            && (items.len() as u64) < min
        {
            return Err(format!("array has fewer than minItems {min}"));
        }
        if let Some(max) = schema.get("maxItems").and_then(JsonValue::as_u64)
            && (items.len() as u64) > max
        {
            return Err(format!("array has more than maxItems {max}"));
        }
        if let Some(item_schema) = schema.get("items") {
            for item in items {
                conforms(item, item_schema)?;
            }
        }
    }
    if let Some(object) = value.as_object() {
        if let Some(required) = schema.get("required").and_then(JsonValue::as_array) {
            for name in required.iter().filter_map(JsonValue::as_str) {
                if !object.contains_key(name) {
                    return Err(format!("required property `{name}` is missing"));
                }
            }
        }
        let properties = schema.get("properties").and_then(JsonValue::as_object);
        if let Some(properties) = properties {
            for (name, sub_schema) in properties {
                if let Some(field) = object.get(name) {
                    conforms(field, sub_schema)?;
                }
            }
        }
        if schema.get("additionalProperties") == Some(&JsonValue::Bool(false)) {
            let known: Vec<&String> = properties
                .map(|map| map.keys().collect())
                .unwrap_or_default();
            for name in object.keys() {
                if !known.contains(&name) {
                    return Err(format!("property `{name}` is not allowed"));
                }
            }
        }
    }
    Ok(())
}

/// The stub's constrained decode: an answer shaped by the schema (each property filled by type
/// from the request digest), so a schema request has a deterministic conforming value.
fn synthesize(schema: &JsonValue, seed: &str) -> JsonValue {
    if let Some(allowed) = schema.get("enum").and_then(JsonValue::as_array)
        && let Some(first) = allowed.first()
    {
        return first.clone();
    }
    let kind = schema
        .get("type")
        .and_then(JsonValue::as_str)
        .unwrap_or("object");
    match kind {
        "object" => {
            let mut object = serde_json::Map::new();
            let properties = schema.get("properties").and_then(JsonValue::as_object);
            if let Some(properties) = properties {
                for (name, sub_schema) in properties {
                    object.insert(
                        name.clone(),
                        synthesize(sub_schema, &format!("{seed}.{name}")),
                    );
                }
            }
            if let Some(required) = schema.get("required").and_then(JsonValue::as_array) {
                for name in required.iter().filter_map(JsonValue::as_str) {
                    if !object.contains_key(name) {
                        object.insert(name.to_string(), JsonValue::Null);
                    }
                }
            }
            JsonValue::Object(object)
        }
        "array" => JsonValue::Array(Vec::new()),
        "string" => JsonValue::String(blake3::hash(seed.as_bytes()).to_hex()[..8].to_string()),
        "integer" => JsonValue::from(blake3::hash(seed.as_bytes()).as_bytes()[0] as u64),
        "number" => {
            // a fractional number now crosses DRISL as a restricted float (T192, D335): the stub
            // emits a half-exact float, so the value stays a JSON number on the client
            let byte = blake3::hash(seed.as_bytes()).as_bytes()[0];
            JsonValue::from(f64::from(byte % 128) + 0.5)
        }
        "boolean" => JsonValue::Bool(true),
        _ => JsonValue::Null,
    }
}

/// `MODEL_INFER` under a schema/grammar gate: the model produces an answer shaped by the schema,
/// the gate validates it, and a value that does not conform is an `E_GRAMMAR` refusal — the gate
/// is never bypassed (the stub's constrained decode fails a schema it cannot satisfy).
pub fn infer_structured(
    model: &str,
    prompt: &str,
    max_tokens: u64,
    schema: &JsonValue,
) -> Result<JsonValue, String> {
    let seed = format!("{model}:{prompt}");
    let value = synthesize(schema, &seed);
    conforms(&value, schema)
        .map_err(|reason| format!("the model output does not satisfy the schema: {reason}"))?;
    let mut answer = infer(model, prompt, max_tokens);
    answer["value"] = value.clone();
    answer["text"] = JsonValue::String(serde_json::to_string(&value).unwrap_or_default());
    answer["schema_gate"] = json!(true);
    answer["stub"] = json!(true);
    Ok(answer)
}

// ---------------------------------------------------------------- the serving quota

/// The serving quota book (§30.17): per (principal, class) the requests in flight and the request
/// timestamps in the grant's window. `max_concurrent` bounds the first, `max_requests` per
/// `window_secs` the second; both are refused `E_QUOTA` when spent. Kept in the daemon and
/// released after each request, so the accounting is live state, not a counter on disk.
#[derive(Debug, Default)]
pub struct QuotaBook {
    in_flight: std::collections::BTreeMap<String, u32>,
    windows: std::collections::BTreeMap<String, Vec<u64>>,
}

/// A reservation: the key it was taken under (released when the request finishes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    /// `principal|class`.
    pub key: String,
}

impl QuotaBook {
    /// Reserve one request for (principal, class). Refused with the reason when the grant's quota
    /// is spent (in flight at `max_concurrent`, or `max_requests` in the window).
    pub fn reserve(
        &mut self,
        principal: &str,
        class: &str,
        max_concurrent: u32,
        max_requests: u32,
        window_secs: u64,
        now: u64,
    ) -> Result<Ticket, String> {
        let key = format!("{principal}|{class}");
        let in_flight = self.in_flight.get(&key).copied().unwrap_or(0);
        if max_concurrent > 0 && in_flight >= max_concurrent {
            return Err(format!(
                "over quota: {in_flight} request(s) in flight for `{class}` (max_concurrent {max_concurrent})"
            ));
        }
        let window = window_secs.max(1);
        let entries = self.windows.entry(key.clone()).or_default();
        entries.retain(|at| now.saturating_sub(*at) < window);
        if max_requests > 0 && entries.len() as u32 >= max_requests {
            return Err(format!(
                "over quota: {} request(s) for `{class}` in the last {window}s (max_requests {max_requests})",
                entries.len()
            ));
        }
        entries.push(now);
        *self.in_flight.entry(key.clone()).or_insert(0) += 1;
        Ok(Ticket { key })
    }

    /// Release a reservation (the request finished, whether or not it succeeded).
    pub fn release(&mut self, ticket: &Ticket) {
        if let Some(count) = self.in_flight.get_mut(&ticket.key) {
            *count = count.saturating_sub(1);
        }
    }

    /// How many requests for (principal, class) are in flight right now.
    pub fn in_flight(&self, principal: &str, class: &str) -> u32 {
        self.in_flight
            .get(&format!("{principal}|{class}"))
            .copied()
            .unwrap_or(0)
    }
}

/// The `MODEL_CAPS` queue depth for a class: how many requests are in flight in the book.
pub fn queue_depth(book: &QuotaBook, class: &str) -> u32 {
    book.in_flight
        .iter()
        .filter(|(key, _)| key.ends_with(&format!("|{class}")))
        .map(|(_, count)| *count)
        .sum()
}

/// The `MODEL_CAPS` answer for a serving node: the catalog with the live queue depth per class
/// and the `codex models serve` declaration this node carries (`serving`), if any.
pub fn caps_with(
    serving: Option<&JsonValue>,
    queue: &std::collections::BTreeMap<String, u32>,
) -> JsonValue {
    let mut caps = caps_json();
    if let Some(models) = caps["models"].as_array_mut() {
        for entry in models {
            let class = entry["class"].as_str().unwrap_or("").to_string();
            let depth = queue.get(&class).copied().unwrap_or(0);
            entry["queue_depth"] = json!(depth);
        }
    }
    if let Some(serving) = serving {
        caps["serving"] = serving.clone();
        if let Some(class) = serving["class"].as_str() {
            caps["serving_class"] = json!(class);
        }
    }
    caps
}

/// The serving declaration file under a state directory (`models/serve.json`).
pub fn serving_path(state_dir: &std::path::Path) -> std::path::PathBuf {
    state_dir.join("models").join("serve.json")
}

/// Load the `codex models serve` declaration, when this node carries one.
pub fn load_serving(state_dir: &std::path::Path) -> Option<JsonValue> {
    let text = std::fs::read_to_string(serving_path(state_dir)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Record the serving declaration (`id`, `variant`, `class`, `functions`, `at`).
pub fn save_serving(state_dir: &std::path::Path, value: &JsonValue) -> Result<(), String> {
    let path = serving_path(state_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    std::fs::write(&path, text).map_err(|error| error.to_string())
}

/// Clear the serving declaration (a node that no longer serves).
pub fn clear_serving(state_dir: &std::path::Path) -> Result<(), String> {
    let path = serving_path(state_dir);
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|error| error.to_string())?;
    }
    Ok(())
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

    #[test]
    fn the_stream_reconstructs_the_one_shot_answer() {
        let answer = infer("coding", "write a hashmap", 64);
        let pieces = infer_stream("coding", "write a hashmap", 64);
        assert!(pieces.len() > 3, "the answer streams in pieces");
        assert_eq!(pieces.concat(), answer["text"].as_str().unwrap_or(""));
    }

    #[test]
    fn the_schema_gate_accepts_a_conforming_value_and_refuses_one_it_cannot_shape() {
        let schema = serde_json::json!({
            "type": "object",
            "required": ["name", "score"],
            "additionalProperties": false,
            "properties": {
                "name": {"type": "string", "minLength": 1},
                "score": {"type": "number", "minimum": 0.0}
            }
        });
        let answer = infer_structured("coding", "rank it", 64, &schema).expect("conforming");
        assert_eq!(answer["schema_gate"], true);
        let value = &answer["value"];
        assert!(value["name"].is_string());
        assert!(value["score"].is_number());
        assert!(conforms(value, &schema).is_ok());
        // a schema the constrained decode cannot satisfy is a gate refusal, never a pass
        let unsatisfiable =
            serde_json::json!({"type": "array", "minItems": 3, "items": {"type": "string"}});
        let refused = infer_structured("coding", "x", 16, &unsatisfiable).expect_err("refused");
        assert!(refused.contains("minItems 3"), "{refused}");
        // a hand-written value that breaks the gate
        assert!(
            conforms(
                &serde_json::json!({"name": "a", "score": 1.0, "extra": 1}),
                &schema
            )
            .is_err()
        );
        assert!(conforms(&serde_json::json!({"name": "a"}), &schema).is_err());
        assert!(conforms(&serde_json::json!({"name": "", "score": 1.0}), &schema).is_err());
    }

    #[test]
    fn the_quota_book_bounds_in_flight_and_the_request_window() {
        let mut book = QuotaBook::default();
        // max_concurrent 1: a second in-flight request is refused until the first releases
        let first = book
            .reserve("bob", "coding", 1, 0, 60, 1000)
            .expect("first in flight");
        let refused = book
            .reserve("bob", "coding", 1, 0, 60, 1000)
            .expect_err("second in flight");
        assert!(refused.contains("max_concurrent 1"), "{refused}");
        book.release(&first);
        assert_eq!(book.in_flight("bob", "coding"), 0);
        let second = book
            .reserve("bob", "coding", 1, 0, 60, 1001)
            .expect("after release");
        book.release(&second);
        // max_requests 2 per 60 s: the third request in the window is refused
        let mut book = QuotaBook::default();
        let mut tickets = Vec::new();
        for _ in 0..2 {
            tickets.push(
                book.reserve("bob", "coding", 0, 2, 60, 2000)
                    .expect("within quota"),
            );
        }
        for ticket in &tickets {
            book.release(ticket);
        }
        let over = book
            .reserve("bob", "coding", 0, 2, 60, 2030)
            .expect_err("over quota");
        assert!(over.contains("max_requests 2"), "{over}");
        // another principal has its own quota, and the window frees at +60 s
        book.reserve("carol", "coding", 0, 2, 60, 2030)
            .expect("carol's own quota");
        book.reserve("bob", "coding", 0, 2, 60, 2061)
            .expect("the window slid");
    }
}
