//! The runtime trait and its vocabulary: a batch of texts in, L2-normalised vectors out, plus a
//! load/unload lifecycle and a recorded degradation (spec §30.1, §30.6; M3-DoR D1).

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::contract::EmbedderContract;

/// The idle unload window (spec §30.6): an embedder idle for 5 minutes unloads.
pub const IDLE_UNLOAD_SECS: u64 = 300;

/// A recorded degradation: why the semantic tier is off (never an error at startup).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Degrade {
    /// The model the runtime would have used.
    pub model_id: String,
    /// The reason, one sentence, with the directories or hashes that decided it.
    pub reason: String,
    /// Always true: the semantic tier is off and callers answer lexically.
    pub semantic_off: bool,
}

/// A model runtime error. `Unavailable` is the degraded, expected case; the others are real
/// failures of a load or a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    /// Semantic tier off: the model file is missing or failed verification (see the degrade).
    Unavailable(String),
    /// The session could not be built.
    Load(String),
    /// A session run failed or returned an unexpected shape.
    Inference(String),
    /// The contract does not validate.
    Contract(String),
    /// The caller passed an unusable input or a batch over the contract limit.
    BadInput(String),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::Unavailable(message) => write!(f, "model unavailable: {message}"),
            ModelError::Load(message) => write!(f, "model load failed: {message}"),
            ModelError::Inference(message) => write!(f, "model inference failed: {message}"),
            ModelError::Contract(message) => write!(f, "model contract invalid: {message}"),
            ModelError::BadInput(message) => write!(f, "bad embedding input: {message}"),
        }
    }
}

impl std::error::Error for ModelError {}

/// What a runtime's lifecycle looks like from outside (D1: load/unload state, last-used
/// timestamp in state).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeState {
    /// The contract's model id.
    pub model_id: String,
    /// Whether a session is loaded right now.
    pub loaded: bool,
    /// When the runtime last embedded (unix seconds), if ever.
    pub last_used_unix: Option<u64>,
    /// How many times a session was built.
    pub loads: u64,
    /// How many times a session was dropped.
    pub unloads: u64,
    /// How many of those drops were the idle rule.
    pub idle_unloads: u64,
}

impl RuntimeState {
    /// A fresh, unloaded state for one model.
    pub fn new(model_id: &str) -> Self {
        Self {
            model_id: model_id.to_string(),
            loaded: false,
            last_used_unix: None,
            loads: 0,
            unloads: 0,
            idle_unloads: 0,
        }
    }
}

/// A model runtime (D1): embed a batch to L2-normalised vectors, name its contract and hash, and
/// carry a load/unload lifecycle with an idle rule.
pub trait ModelRuntime: Send + Sync {
    /// The embedder contract this runtime answers under.
    fn contract(&self) -> &EmbedderContract;

    /// The contract hash (blake3 of the canonical JSON) — the namespace key.
    fn contract_hash(&self) -> String {
        self.contract().contract_hash()
    }

    /// Embed a batch of texts into vectors. Each vector has `contract().dims` components and is
    /// L2-normalised when `contract().normalise` is set.
    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError>;

    /// The lifecycle state (loaded, last-used, load/unload counters).
    fn state(&self) -> RuntimeState;

    /// Apply the idle rule at `now`: a loaded runtime whose last use is `IDLE_UNLOAD_SECS` old
    /// unloads. Returns the state after the check.
    fn tick(&self, now: SystemTime) -> RuntimeState;

    /// Unload now (explicit or idle). Returns the state after the unload.
    fn unload(&self) -> RuntimeState;

    /// The recorded degradation, when the semantic tier is off.
    fn degradation(&self) -> Option<Degrade> {
        None
    }

    /// Whether `embed` can answer (no recorded degradation).
    fn available(&self) -> bool {
        self.degradation().is_none()
    }
}

/// Unix seconds of a [`SystemTime`].
pub fn unix_secs(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// L2-normalise a vector in place; a zero vector is left as zeros (never NaN).
pub fn l2_normalise(vector: &mut [f32]) {
    let norm: f32 = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 0.0 && norm.is_finite() {
        for value in vector.iter_mut() {
            *value /= norm;
        }
    }
}

/// The L2 norm of a vector.
pub fn l2_norm(vector: &[f32]) -> f32 {
    vector.iter().map(|v| v * v).sum::<f32>().sqrt()
}

/// Quantise a normalised vector to int8 codes (the sidecar's storage form, D3): `round(v * 127)`
/// clamped to `-127..=127`.
pub fn quantise_int8(vector: &[f32]) -> Vec<i8> {
    vector
        .iter()
        .map(|v| {
            let scaled = (v * 127.0).round();
            scaled.clamp(-127.0, 127.0) as i8
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalise_and_quantise_round_trip() {
        let mut vector = vec![3.0f32, 4.0];
        l2_normalise(&mut vector);
        assert!((l2_norm(&vector) - 1.0).abs() < 1e-6);
        assert!((vector[0] - 0.6).abs() < 1e-6);
        let codes = quantise_int8(&vector);
        assert_eq!(codes.len(), 2);
        assert_eq!(codes[0], 76);
        assert_eq!(codes[1], 102);
        let mut zero = vec![0.0f32, 0.0];
        l2_normalise(&mut zero);
        assert_eq!(zero, vec![0.0, 0.0]);
    }
}
