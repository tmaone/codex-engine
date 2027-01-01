//! T210 (ORD-206) — consult-before-compute in the engine: the model calls and the capability
//! judgments of `codex-netnode` consult the answer store (`codex_models::answers`) before they
//! compute, keyed `(kind, digest(normalised request), revision pins)`.
//!
//! * `infer` / `embed` / `rerank` — the model calls of `model.rs`; the request carries the model,
//!   the prompt/input/query, `max_tokens`, the schema, the temperature and the seed; the pins
//!   are the model and the runtime. A stochastic call (temperature > 0, no seed) reuses an
//!   answer only when the answer is pinned.
//! * `judge` — the capability judgment "does binary B satisfy config C": the binary's version
//!   (`<binary> --version`) is compared with the config's `min_version`, the catalog's declared
//!   capabilities with the config's `requires`/`forbids`; the judgment is stored as a
//!   `judgment.capability` answer with its provenance.
//! * `share_snapshot` / `share_import` — the pinned set as the `answers` share snapshot.

use std::path::Path;

use codex_models::answers;
pub use codex_models::answers::{
    AnswerEntry, AnswerError, AnswerKey, AnswerStore, Determinism, Kind, PROMOTE_HITS, Provenance,
    Reuse, answers_root, file_name_of,
};
use serde_json::{Value, json};

/// One answered request: the answer, whether it came from the store, and the key it used.
#[derive(Debug, Clone, PartialEq)]
pub struct Answered {
    /// The answer value.
    pub answer: Value,
    /// Whether the store answered instead of the compute.
    pub reused: bool,
    /// The key text.
    pub key: String,
    /// The stored entry's state (`computed | pinned | stale`).
    pub state: String,
    /// The stored entry's use count.
    pub hits: u64,
}

impl Answered {
    fn of(entry: AnswerEntry, reused: bool) -> Self {
        Self {
            answer: entry.answer,
            reused,
            key: entry.key,
            state: entry.state,
            hits: entry.hits,
        }
    }
}

/// The default store (`<codex home>/answers`).
pub fn store() -> AnswerStore {
    AnswerStore::default_store()
}

/// The node id for the provenance: the state's node id when a node is initialised, else `local`.
pub fn node_name(state_dir: Option<&Path>) -> String {
    state_dir
        .and_then(|dir| crate::state::load_meta(dir).ok().flatten())
        .map(|meta| meta.node_id)
        .unwrap_or_else(|| "local".to_string())
}

/// The runtime that computes the model answers (this crate's version).
pub fn runtime() -> String {
    format!("codex-netnode {}", env!("CARGO_PKG_VERSION"))
}

/// The model hash pin: `m1:` + the first 16 hex of the BLAKE3 of the model id.
pub fn model_hash(model: &str) -> String {
    let hex = blake3::hash(model.as_bytes()).to_hex().to_string();
    format!("m1:{}", &hex[..16])
}

fn provenance(node: &str, capability_class: &str, runtime: &str, model_hash: &str) -> Provenance {
    Provenance {
        node: node.to_string(),
        capability_class: capability_class.to_string(),
        runtime: runtime.to_string(),
        model_hash: model_hash.to_string(),
        clock: answers::now_rfc3339(),
    }
}

/// `model.infer` — consult the store, else compute with `model::infer` (or `infer_structured`
/// when a schema is given) and store the answer.
#[allow(clippy::too_many_arguments)]
pub fn infer(
    node: &str,
    model: &str,
    prompt: &str,
    max_tokens: u64,
    schema: Option<&Value>,
    temperature: Option<f64>,
    seed: Option<u64>,
    reuse: Reuse,
) -> Answered {
    infer_with(
        &store(),
        node,
        model,
        prompt,
        max_tokens,
        schema,
        temperature,
        seed,
        reuse,
    )
}

/// `model.infer` over an explicit store (the engine and the tests).
#[allow(clippy::too_many_arguments)]
pub fn infer_with(
    store: &AnswerStore,
    node: &str,
    model: &str,
    prompt: &str,
    max_tokens: u64,
    schema: Option<&Value>,
    temperature: Option<f64>,
    seed: Option<u64>,
    reuse: Reuse,
) -> Answered {
    let request = json!({
        "kind": "model.infer",
        "model": model,
        "prompt": prompt,
        "max_tokens": max_tokens,
        "schema": schema,
        "temperature": temperature.unwrap_or(0.0),
        "seed": seed,
    });
    let pins = vec![format!("model:{model}"), format!("runtime:{}", runtime())];
    let key = AnswerKey::new(Kind::ModelInfer, &request, pins);
    let determinism = Determinism::of(temperature, seed);
    let provenance = provenance(node, "model.infer", &runtime(), &model_hash(model));
    let compute = || compute_infer(model, prompt, max_tokens, schema);
    match store.consult(&key, reuse, determinism, provenance, 1.0, compute) {
        Ok((entry, reused)) => Answered::of(entry, reused),
        Err(_) => Answered {
            answer: compute_infer(model, prompt, max_tokens, schema),
            reused: false,
            key: key.text(),
            state: "uncomputed".to_string(),
            hits: 0,
        },
    }
}

fn compute_infer(model: &str, prompt: &str, max_tokens: u64, schema: Option<&Value>) -> Value {
    match schema {
        Some(schema) => match crate::model::infer_structured(model, prompt, max_tokens, schema) {
            Ok(answer) => answer,
            Err(reason) => json!({"error": "E_GRAMMAR", "message": reason}),
        },
        None => crate::model::infer(model, prompt, max_tokens),
    }
}

/// `model.embed` — consult the store, else compute with `model::embed_best`.
pub fn embed(node: &str, model: &str, input: &str) -> Answered {
    embed_with(&store(), node, model, input)
}

/// `model.embed` over an explicit store.
pub fn embed_with(store: &AnswerStore, node: &str, model: &str, input: &str) -> Answered {
    let request = json!({"kind": "model.embed", "model": model, "input": input});
    let pins = vec![format!("model:{model}"), format!("runtime:{}", runtime())];
    let key = AnswerKey::new(Kind::ModelEmbed, &request, pins);
    let provenance = provenance(node, "model.embed", &runtime(), &model_hash(model));
    match store.consult(
        &key,
        Reuse::Class,
        Determinism::Deterministic,
        provenance,
        1.0,
        || crate::model::embed_best(model, input),
    ) {
        Ok((entry, reused)) => Answered::of(entry, reused),
        Err(_) => Answered {
            answer: crate::model::embed_best(model, input),
            reused: false,
            key: key.text(),
            state: "uncomputed".to_string(),
            hits: 0,
        },
    }
}

/// `model.rerank` — consult the store, else compute with `model::rerank`.
pub fn rerank(node: &str, model: &str, query: &str, documents: &[String]) -> Answered {
    rerank_with(&store(), node, model, query, documents)
}

/// `model.rerank` over an explicit store.
pub fn rerank_with(
    store: &AnswerStore,
    node: &str,
    model: &str,
    query: &str,
    documents: &[String],
) -> Answered {
    let request = json!({
        "kind": "model.rerank",
        "model": model,
        "query": query,
        "documents": documents,
    });
    let pins = vec![format!("model:{model}"), format!("runtime:{}", runtime())];
    let key = AnswerKey::new(Kind::ModelRerank, &request, pins);
    let provenance = provenance(node, "model.rerank", &runtime(), &model_hash(model));
    match store.consult(
        &key,
        Reuse::Class,
        Determinism::Deterministic,
        provenance,
        1.0,
        || crate::model::rerank(model, query, documents),
    ) {
        Ok((entry, reused)) => Answered::of(entry, reused),
        Err(_) => Answered {
            answer: crate::model::rerank(model, query, documents),
            reused: false,
            key: key.text(),
            state: "uncomputed".to_string(),
            hits: 0,
        },
    }
}

/// The capability judgment: does binary `binary` satisfy `config`? The config names
/// `min_version`, `requires` (capability ids that must be declared) and `forbids` (ids that must
/// not be). Stored as a `judgment.capability` answer with its provenance.
pub fn judge(node: &str, binary: &str, config: &Value) -> Result<Answered, String> {
    judge_with(&store(), node, binary, config)
}

/// The capability judgment over an explicit store.
pub fn judge_with(
    store: &AnswerStore,
    node: &str,
    binary: &str,
    config: &Value,
) -> Result<Answered, String> {
    let version = binary_version(binary);
    let declared: Vec<String> = crate::catalog::descriptors()
        .iter()
        .map(|descriptor| descriptor.id.clone())
        .collect();
    let list = |key: &str| -> Vec<String> {
        config[key]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut reasons: Vec<String> = Vec::new();
    for capability in list("requires") {
        if !declared.contains(&capability) {
            reasons.push(format!("capability `{capability}` is not declared"));
        }
    }
    for capability in list("forbids") {
        if declared.contains(&capability) {
            reasons.push(format!(
                "capability `{capability}` is forbidden but declared"
            ));
        }
    }
    if let Some(min) = config["min_version"].as_str()
        && version_lt(&version, min)
    {
        reasons.push(format!("version {version} is below {min}"));
    }
    let satisfied = reasons.is_empty();
    let answer = json!({
        "binary": binary,
        "version": version,
        "config": config,
        "satisfied": satisfied,
        "reasons": reasons,
    });
    let request = json!({
        "kind": "judgment.capability",
        "binary": binary,
        "config": config,
    });
    let pins = vec![format!("runtime:{version}")];
    let key = AnswerKey::new(Kind::JudgmentCapability, &request, pins);
    let provenance = provenance(node, "judgment.capability", &version, "-");
    let fallback = answer.clone();
    match store.consult(
        &key,
        Reuse::Class,
        Determinism::Deterministic,
        provenance,
        1.0,
        || answer,
    ) {
        Ok((entry, reused)) => Ok(Answered::of(entry, reused)),
        Err(_) => Ok(Answered {
            answer: fallback,
            reused: false,
            key: key.text(),
            state: "uncomputed".to_string(),
            hits: 0,
        }),
    }
}

/// The first line of `<binary> --version` (or `unknown` when the binary does not run).
pub fn binary_version(binary: &str) -> String {
    match std::process::Command::new(binary).arg("--version").output() {
        Ok(output) if output.status.success() || !output.stdout.is_empty() => {
            let text = String::from_utf8_lossy(&output.stdout);
            let line = text.lines().next().unwrap_or("").trim().to_string();
            if line.is_empty() {
                "unknown".to_string()
            } else {
                line
            }
        }
        _ => "unknown".to_string(),
    }
}

/// The first three numeric components of a version text (`codex 0.1.0-rc.1` → `(0, 1, 0)`).
fn version_tuple(text: &str) -> (u64, u64, u64) {
    let start = text
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(text.len());
    let digits: String = text[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let mut parts = digits
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

/// Whether `version` is below `min` (numeric dotted comparison).
pub fn version_lt(version: &str, min: &str) -> bool {
    version_tuple(version) < version_tuple(min)
}

/// The pinned set as the `answers` share snapshot.
pub fn share_snapshot() -> Result<Value, String> {
    store().share_snapshot().map_err(|error| error.to_string())
}

/// Import a peer's `answers` share snapshot into the pinned ledger.
pub fn share_import(snapshot: &Value) -> Result<usize, String> {
    store()
        .share_import(snapshot)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_compare_reads_the_first_numeric_triple() {
        assert!(version_lt("codex 0.1.0-rc.1", "0.1.1"));
        assert!(!version_lt("codex 0.2.0", "0.1.1"));
        assert!(!version_lt("1.0.0", "1.0.0"));
        assert!(version_lt("unknown", "0.0.1"));
        assert!(!version_lt("0.10.0", "0.9.9"));
    }

    #[test]
    fn the_model_hash_is_a_stable_short_pin() {
        let hash = model_hash("coding");
        assert!(hash.starts_with("m1:"));
        assert_eq!(hash.len(), 19);
        assert_eq!(hash, model_hash("coding"));
        assert_ne!(hash, model_hash("embed"));
    }
}
