//! The real embedder behind [`ModelRuntime`]: `OrtEmbedder`, ONNX Runtime through `ort`
//! 2.0.0-rc.15 pinned exact, CPU execution provider, `intra_op` threads from the runtime config,
//! custom ops never registered, CLS pooling, L2 normalise, a BERT WordPiece tokenizer from the
//! model directory, lazy load on first embed, idle unload after the configured window, and a
//! recorded degradation when the model file is missing or fails its sha256 check (M3-DoR D1, D2;
//! §30.1–§30.6).

use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use ort::environment::Environment;
use ort::session::Session;
use ort::value::Tensor;

use crate::contract::EmbedderContract;
use crate::dir::{ModelDir, resolve_env};
use crate::runtime::{
    Degrade, IDLE_UNLOAD_SECS, ModelError, ModelRuntime, RuntimeState, l2_normalise, unix_secs,
};
use crate::tokenizer::{BertTokenizer, EncodedRow};

/// Runtime configuration (not part of the contract: a thread count must never mint a new
/// namespace).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrtConfig {
    /// `intra_op` threads for the ONNX Runtime session pool (≥ 1).
    pub intra_op_threads: usize,
    /// Idle seconds before the session unloads (default [`IDLE_UNLOAD_SECS`], 300).
    pub idle_unload_secs: u64,
    /// Pin the session to the CPU execution provider (default `true`; ORD-215 / T219 floor
    /// lever). The auto device selection registers the host's accelerator EPs (CoreML NPU/GPU on
    /// Darwin) and retains ~532 MB after the session is dropped; a CPU-pinned session retains
    /// ~209 MB — the measured floor (`eval/semantic/engine-floors.md`). Arena off, one thread and
    /// spinning off do not lower the floor and are not exposed.
    pub cpu_only: bool,
}

impl Default for OrtConfig {
    fn default() -> Self {
        Self {
            intra_op_threads: 4,
            idle_unload_secs: IDLE_UNLOAD_SECS,
            cpu_only: true,
        }
    }
}

/// The process-global ONNX Runtime environment (ort allows one per process; created on the
/// first load and reused across unload/reload cycles).
fn environment() -> Result<&'static Environment, ModelError> {
    static ENV: OnceLock<Environment> = OnceLock::new();
    if let Some(env) = ENV.get() {
        return Ok(env);
    }
    let built = ort::environment::init()
        .build()
        .map_err(|error| ModelError::Load(error.to_string()))?;
    let _ = ENV.set(built);
    ENV.get()
        .ok_or_else(|| ModelError::Load("environment unavailable after init".to_string()))
}

struct OrtInner {
    session: Option<Session>,
    tokenizer: Option<BertTokenizer>,
    state: RuntimeState,
}

/// The ONNX Runtime embedder: 384-dim CLS-pooled L2-normalised vectors from bge-small-en-v1.5.
pub struct OrtEmbedder {
    contract: EmbedderContract,
    model: ModelDir,
    config: OrtConfig,
    degraded: Option<Degrade>,
    inner: Mutex<OrtInner>,
}

impl OrtEmbedder {
    /// Open the embedder for a contract and a resolved model directory. Never fails: a missing
    /// model file, a sha256 mismatch, a missing tokenizer or an invalid contract each become a
    /// recorded degradation (`semantic off`; the caller answers lexically).
    pub fn open(contract: EmbedderContract, model: ModelDir, config: OrtConfig) -> Self {
        let degraded = degrade_reason(&contract, &model).map(|reason| Degrade {
            model_id: contract.model_id.clone(),
            reason,
            semantic_off: true,
        });
        let state = RuntimeState::new(&contract.model_id);
        Self {
            contract,
            model,
            config,
            degraded,
            inner: Mutex::new(OrtInner {
                session: None,
                tokenizer: None,
                state,
            }),
        }
    }

    /// Open the shipped bge-small-en-v1.5 embedding with the default contract, resolving the
    /// model directory from the environment.
    pub fn from_env() -> Self {
        Self::open(
            EmbedderContract::bge_small_en_v1_5(),
            resolve_env(),
            OrtConfig::default(),
        )
    }

    /// The model directory that was resolved.
    pub fn model(&self) -> &ModelDir {
        &self.model
    }

    /// The runtime configuration.
    pub fn config(&self) -> &OrtConfig {
        &self.config
    }

    /// Build the session and tokenizer (lazy load). Called under the inner lock.
    fn ensure_loaded(&self, inner: &mut OrtInner) -> Result<(), ModelError> {
        if inner.session.is_some() && inner.tokenizer.is_some() {
            return Ok(());
        }
        let env = environment()?;
        let builder = Session::builder(env).map_err(|error| ModelError::Load(error.to_string()))?;
        let mut builder = builder
            .with_intra_threads(self.config.intra_op_threads.max(1))
            .map_err(|error| ModelError::Load(error.to_string()))?;
        if self.config.cpu_only {
            // ORD-215 (T219): pin the CPU execution provider — the default device selection adds
            // the host accelerators (CoreML on Darwin) and retains ~532 MB after unload vs
            // ~209 MB CPU-only.
            let devices: Vec<ort::device::Device<'_>> = env
                .devices()
                .filter(|device| device.hardware_device().ty() == ort::memory::DeviceType::CPU)
                .collect();
            if devices.is_empty() {
                return Err(ModelError::Load(
                    "no CPU execution provider device is available".to_string(),
                ));
            }
            builder = builder
                .with_devices(devices, None)
                .map_err(|error| ModelError::Load(error.to_string()))?;
        }
        // no custom ops are registered: the shipped graph uses only standard ONNX operators
        let session = builder
            .commit_from_file(&self.model.model_path)
            .map_err(|error| {
                ModelError::Load(format!("{}: {error}", self.model.model_path.display()))
            })?;
        let mut tokenizer =
            BertTokenizer::from_file(&self.model.tokenizer_path).map_err(ModelError::Load)?;
        tokenizer.set_max_length(self.contract.max_length);
        inner.session = Some(session);
        inner.tokenizer = Some(tokenizer);
        inner.state.loaded = true;
        inner.state.loads += 1;
        Ok(())
    }

    /// Run one encoded row through the session and pool it to the contract vector.
    fn run_row(&self, session: &mut Session, row: &EncodedRow) -> Result<Vec<f32>, ModelError> {
        let seq = row.ids.len() as i64;
        let ids = Tensor::from_array((vec![1i64, seq], row.ids.clone()))
            .map_err(|error| ModelError::Inference(error.to_string()))?;
        let mask = Tensor::from_array((vec![1i64, seq], row.mask.clone()))
            .map_err(|error| ModelError::Inference(error.to_string()))?;
        let has_type_ids = session
            .inputs()
            .iter()
            .any(|input| input.name() == "token_type_ids");
        let outputs = if has_type_ids {
            let type_ids = Tensor::from_array((vec![1i64, seq], row.type_ids.clone()))
                .map_err(|error| ModelError::Inference(error.to_string()))?;
            session.run(ort::inputs![
                "input_ids" => ids,
                "attention_mask" => mask,
                "token_type_ids" => type_ids
            ])
        } else {
            session.run(ort::inputs!["input_ids" => ids, "attention_mask" => mask])
        }
        .map_err(|error| ModelError::Inference(error.to_string()))?;
        let value = outputs
            .get("last_hidden_state")
            .or_else(|| outputs.get("sentence_embedding"))
            .unwrap_or(&outputs[0]);
        let (shape, data) = value
            .try_extract_tensor::<f32>()
            .map_err(|error| ModelError::Inference(error.to_string()))?;
        let dims = self.contract.dims;
        if data.len() < dims {
            return Err(ModelError::Inference(format!(
                "output has {} values, expected at least {dims} (shape {shape:?})",
                data.len()
            )));
        }
        let mut vector = match self.contract.pooling.as_str() {
            "mean" => {
                let rows = (data.len() / dims).max(1);
                let mut mean = vec![0.0f32; dims];
                for row_data in data.chunks_exact(dims).take(rows) {
                    for (slot, value) in mean.iter_mut().zip(row_data) {
                        *slot += value;
                    }
                }
                for slot in &mut mean {
                    *slot /= rows as f32;
                }
                mean
            }
            // `cls`: the first token's hidden state (row 0 of [1, seq, dims]; also correct for a
            // 2-D [1, dims] pooled output)
            _ => data[..dims].to_vec(),
        };
        if !vector.iter().all(|v| v.is_finite()) {
            return Err(ModelError::Inference(
                "model output contains non-finite values".to_string(),
            ));
        }
        if self.contract.normalise {
            l2_normalise(&mut vector);
        }
        Ok(vector)
    }

    fn state_clone(inner: &OrtInner) -> RuntimeState {
        inner.state.clone()
    }
}

/// Why a model directory/contract cannot be used, if so: contract invalid, model missing, sha256
/// mismatch, tokenizer missing. `None` when the model is usable.
pub fn degrade_reason(contract: &EmbedderContract, model: &ModelDir) -> Option<String> {
    if let Err(reason) = contract.validate() {
        return Some(reason);
    }
    if !model.found || !model.model_path.is_file() {
        return Some(model.missing_reason());
    }
    if !contract.file_sha256.trim().is_empty()
        && let Err(reason) = crate::dir::verify_sha256(&model.model_path, &contract.file_sha256)
    {
        return Some(reason);
    }
    if !model.tokenizer_found() {
        return Some(format!(
            "tokenizer {TOKENIZER} not found in {}",
            model.dir.display(),
            TOKENIZER = crate::dir::TOKENIZER_FILE
        ));
    }
    None
}

impl std::fmt::Debug for OrtEmbedder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OrtEmbedder")
            .field("model_id", &self.contract.model_id)
            .field("model", &self.model.dir)
            .field("config", &self.config)
            .field("degraded", &self.degraded)
            .finish()
    }
}

impl ModelRuntime for OrtEmbedder {
    fn contract(&self) -> &EmbedderContract {
        &self.contract
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
        if let Some(degrade) = &self.degraded {
            return Err(ModelError::Unavailable(degrade.reason.clone()));
        }
        if texts.len() > self.contract.batch {
            return Err(ModelError::BadInput(format!(
                "batch of {} exceeds the contract batch {}",
                texts.len(),
                self.contract.batch
            )));
        }
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| ModelError::Inference("embedder state poisoned".to_string()))?;
        self.ensure_loaded(&mut inner)?;
        let rows: Vec<EncodedRow> = {
            let tokenizer = inner
                .tokenizer
                .as_ref()
                .ok_or_else(|| ModelError::Load("tokenizer missing after load".to_string()))?;
            texts
                .iter()
                .map(|text| {
                    let prefixed = format!("{}{}", self.contract.doc_prefix, text);
                    tokenizer.encode_padded(&prefixed, &self.contract)
                })
                .collect()
        };
        let mut vectors = Vec::with_capacity(rows.len());
        {
            let session = inner
                .session
                .as_mut()
                .ok_or_else(|| ModelError::Load("session missing after load".to_string()))?;
            for row in &rows {
                vectors.push(self.run_row(session, row)?);
            }
        }
        inner.state.last_used_unix = Some(unix_secs(SystemTime::now()));
        Ok(vectors)
    }

    fn state(&self) -> RuntimeState {
        self.inner
            .lock()
            .map(|inner| Self::state_clone(&inner))
            .unwrap_or_else(|_| RuntimeState::new(&self.contract.model_id))
    }

    fn tick(&self, now: SystemTime) -> RuntimeState {
        let unix = unix_secs(now);
        if let Ok(mut inner) = self.inner.lock() {
            if inner.session.is_some()
                && let Some(last) = inner.state.last_used_unix
                && unix.saturating_sub(last) >= self.config.idle_unload_secs
            {
                inner.session = None;
                inner.tokenizer = None;
                inner.state.loaded = false;
                inner.state.unloads += 1;
                inner.state.idle_unloads += 1;
            }
            return Self::state_clone(&inner);
        }
        RuntimeState::new(&self.contract.model_id)
    }

    fn unload(&self) -> RuntimeState {
        if let Ok(mut inner) = self.inner.lock() {
            if inner.session.is_some() {
                inner.session = None;
                inner.tokenizer = None;
                inner.state.loaded = false;
                inner.state.unloads += 1;
            }
            return Self::state_clone(&inner);
        }
        RuntimeState::new(&self.contract.model_id)
    }

    fn degradation(&self) -> Option<Degrade> {
        self.degraded.clone()
    }
}
