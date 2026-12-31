//! The hermetic test embedder (M3-DoR D7): deterministic, L2-normalised vectors derived from a
//! blake3 hash of the text, with the same contract shape (dims, normalise, prefixes) and the same
//! lifecycle (lazy load on first embed, idle unload after [`IDLE_UNLOAD_SECS`]).

use std::sync::Mutex;
use std::time::SystemTime;

use crate::contract::{DIMS, EmbedderContract, MAX_LENGTH};
use crate::runtime::{
    Degrade, IDLE_UNLOAD_SECS, ModelError, ModelRuntime, RuntimeState, l2_normalise, unix_secs,
};

/// A deterministic hash embedder for hermetic tests: no model file, no session, the same contract
/// arithmetic as the real embedder.
#[derive(Debug)]
pub struct TinyEmbedder {
    contract: EmbedderContract,
    inner: Mutex<TinyInner>,
}

#[derive(Debug)]
struct TinyInner {
    loaded: bool,
    state: RuntimeState,
}

impl TinyEmbedder {
    /// A tiny embedder with the default 384-dim contract shape.
    pub fn new() -> Self {
        Self::with_contract(EmbedderContract {
            model_id: "tiny-hash-384".to_string(),
            file_sha256: String::new(),
            dims: DIMS,
            pooling: "cls".to_string(),
            normalise: true,
            max_length: MAX_LENGTH,
            truncation: "tail".to_string(),
            batch: 32,
            query_prefix: String::new(),
            doc_prefix: String::new(),
            quant: "int8".to_string(),
        })
    }

    /// A tiny embedder under an explicit contract (dims, prefixes and normalise are honoured).
    pub fn with_contract(contract: EmbedderContract) -> Self {
        let state = RuntimeState::new(&contract.model_id);
        Self {
            contract,
            inner: Mutex::new(TinyInner {
                loaded: false,
                state,
            }),
        }
    }

    /// Plain text → the contract's doc form (prefix applied; the tiny embedder does not truncate —
    /// it has no tokenizer — it hashes the whole prefixed string).
    fn document(&self, text: &str) -> String {
        format!("{}{}", self.contract.doc_prefix, text)
    }
}

impl Default for TinyEmbedder {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelRuntime for TinyEmbedder {
    fn contract(&self) -> &EmbedderContract {
        &self.contract
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
        if texts.len() > self.contract.batch {
            return Err(ModelError::BadInput(format!(
                "batch of {} exceeds the contract batch {}",
                texts.len(),
                self.contract.batch
            )));
        }
        let dims = self.contract.dims;
        let mut vectors = Vec::with_capacity(texts.len());
        for text in texts {
            let document = self.document(text);
            let mut vector = vec![0.0f32; dims];
            let mut block: u32 = 0;
            let mut filled = 0usize;
            while filled < dims {
                let mut hasher = blake3::Hasher::new();
                hasher.update(b"codex-tiny-embed");
                hasher.update(&block.to_le_bytes());
                hasher.update(document.as_bytes());
                let digest = hasher.finalize();
                for byte in digest.as_bytes() {
                    if filled >= dims {
                        break;
                    }
                    vector[filled] = (f32::from(*byte) - 127.5) / 127.5;
                    filled += 1;
                }
                block += 1;
            }
            if self.contract.normalise {
                l2_normalise(&mut vector);
            }
            vectors.push(vector);
        }
        let now = unix_secs(SystemTime::now());
        if let Ok(mut inner) = self.inner.lock() {
            if !inner.loaded {
                inner.loaded = true;
                inner.state.loaded = true;
                inner.state.loads += 1;
            }
            inner.state.last_used_unix = Some(now);
            return Ok(vectors);
        }
        Err(ModelError::Inference(
            "tiny embedder state poisoned".to_string(),
        ))
    }

    fn state(&self) -> RuntimeState {
        self.inner
            .lock()
            .map(|inner| inner.state.clone())
            .unwrap_or_else(|_| RuntimeState::new(&self.contract.model_id))
    }

    fn tick(&self, now: SystemTime) -> RuntimeState {
        let unix = unix_secs(now);
        if let Ok(mut inner) = self.inner.lock() {
            if inner.loaded
                && let Some(last) = inner.state.last_used_unix
                && unix.saturating_sub(last) >= IDLE_UNLOAD_SECS
            {
                inner.loaded = false;
                inner.state.loaded = false;
                inner.state.unloads += 1;
                inner.state.idle_unloads += 1;
            }
            return inner.state.clone();
        }
        RuntimeState::new(&self.contract.model_id)
    }

    fn unload(&self) -> RuntimeState {
        if let Ok(mut inner) = self.inner.lock() {
            if inner.loaded {
                inner.loaded = false;
                inner.state.loaded = false;
                inner.state.unloads += 1;
            }
            return inner.state.clone();
        }
        RuntimeState::new(&self.contract.model_id)
    }

    fn degradation(&self) -> Option<Degrade> {
        None
    }
}
