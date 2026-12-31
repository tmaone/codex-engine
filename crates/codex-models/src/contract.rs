//! The embedder contract as data (M3-DoR D2, §30.2): what an embedding vector means is a value,
//! not an implementation detail. The canonical JSON of the struct hashes to `contract_hash`; an
//! index namespaces its vectors by that hash, so any change of a field mints a new namespace.

use serde::{Deserialize, Serialize};

/// The default contract dimensions (bge-small-en-v1.5).
pub const DIMS: usize = 384;
/// The measured `max_len` for the contract (D1).
pub const MAX_LENGTH: usize = 256;
/// The hard ceiling a contract may never exceed.
pub const HARD_MAX_LENGTH: usize = 512;
/// Fixed length padding class: padded sequences are multiples of this (pinned, so the padding
/// class never drifts between builds and the same text always meets the same tensor shape).
pub const PADDING_CLASS: usize = 8;

/// The sha256 of the `BAAI/bge-small-en-v1.5` `onnx/model.onnx` this build was measured against
/// (verified at download; see `tests/M3-T142-EXIT.md`). A mismatch at load time degrades.
pub const BGE_SMALL_ONNX_SHA256: &str =
    "828e1496d7fabb79cfa4dcd84fa38625c0d3d21da474a00f08db0f559940cf35";

/// The embedder contract: the identity and shape of one embedding space (D2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbedderContract {
    /// The model asset id (`bge-small-en-v1.5`).
    pub model_id: String,
    /// The sha256 of the model file the contract was built against (verified when present).
    pub file_sha256: String,
    /// Output vector dimensions.
    pub dims: usize,
    /// Pooling: `cls` (the first token's hidden state) or `mean`.
    pub pooling: String,
    /// Whether vectors are L2-normalised (always true for the shipped contracts).
    pub normalise: bool,
    /// The longest sequence kept (≤ [`HARD_MAX_LENGTH`]).
    pub max_length: usize,
    /// Truncation: `tail` (keep the first `max_length` tokens, closing with `[SEP]`).
    pub truncation: String,
    /// Batch size the runtime is tuned for (bounded by [`MAX_BATCH`]).
    pub batch: usize,
    /// Prefix prepended to a query before encoding.
    pub query_prefix: String,
    /// Prefix prepended to a document before encoding.
    pub doc_prefix: String,
    /// Vector storage quantisation: `int8` (the sidecar stores 1-byte codes).
    pub quant: String,
}

/// The largest batch a runtime will take in one call.
pub const MAX_BATCH: usize = 64;

impl EmbedderContract {
    /// The bge-small-en-v1.5 contract (D2): 384 dims, CLS pooling, L2 normalise, `max_len` 256,
    /// tail truncation, batch 32, no prefixes, int8 storage.
    pub fn bge_small_en_v1_5() -> Self {
        Self {
            model_id: "bge-small-en-v1.5".to_string(),
            file_sha256: BGE_SMALL_ONNX_SHA256.to_string(),
            dims: DIMS,
            pooling: "cls".to_string(),
            normalise: true,
            max_length: MAX_LENGTH,
            truncation: "tail".to_string(),
            batch: 32,
            query_prefix: String::new(),
            doc_prefix: String::new(),
            quant: "int8".to_string(),
        }
    }

    /// The canonical JSON of the contract: struct field order, no whitespace, no maps — the bytes
    /// `contract_hash` hashes. Stable across runs and platforms.
    pub fn canonical_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The contract hash: blake3 of the canonical JSON, 64 hex chars (D2).
    pub fn contract_hash(&self) -> String {
        blake3::hash(self.canonical_json().as_bytes())
            .to_hex()
            .to_string()
    }

    /// Validate the contract: dims > 0, `max_length` within the hard max, a known pooling and
    /// truncation, a batch within [`MAX_BATCH`].
    pub fn validate(&self) -> Result<(), String> {
        if self.model_id.trim().is_empty() {
            return Err("contract: model_id is empty".to_string());
        }
        if self.dims == 0 || self.dims > 8192 {
            return Err(format!("contract: dims {} out of range", self.dims));
        }
        if self.max_length == 0 || self.max_length > HARD_MAX_LENGTH {
            return Err(format!(
                "contract: max_length {} outside 1..={HARD_MAX_LENGTH}",
                self.max_length
            ));
        }
        if !matches!(self.pooling.as_str(), "cls" | "mean") {
            return Err(format!("contract: unknown pooling `{}`", self.pooling));
        }
        if !matches!(self.truncation.as_str(), "tail" | "head") {
            return Err(format!(
                "contract: unknown truncation `{}`",
                self.truncation
            ));
        }
        if self.batch == 0 || self.batch > MAX_BATCH {
            return Err(format!(
                "contract: batch {} outside 1..={MAX_BATCH}",
                self.batch
            ));
        }
        if !matches!(self.quant.as_str(), "int8" | "f32") {
            return Err(format!("contract: unknown quant `{}`", self.quant));
        }
        Ok(())
    }

    /// The padded sequence length for `tokens` tokens: clamped to `max_length`, then rounded up
    /// to the fixed padding class ([`PADDING_CLASS`]), never above `max_length`.
    pub fn padded_len(&self, tokens: usize) -> usize {
        let clamped = tokens.clamp(1, self.max_length);
        let rounded = clamped.div_ceil(PADDING_CLASS) * PADDING_CLASS;
        rounded.min(self.max_length)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_hash_is_deterministic_and_field_sensitive() {
        let contract = EmbedderContract::bge_small_en_v1_5();
        let first = contract.contract_hash();
        let second = EmbedderContract::bge_small_en_v1_5().contract_hash();
        assert_eq!(first, second);
        assert_eq!(first.len(), 64);
        // every field changes the hash (a new namespace)
        let mutations: Vec<(&str, EmbedderContract)> = vec![
            (
                "model_id",
                EmbedderContract {
                    model_id: "other-model".to_string(),
                    ..contract.clone()
                },
            ),
            (
                "file_sha256",
                EmbedderContract {
                    file_sha256: "0".repeat(64),
                    ..contract.clone()
                },
            ),
            (
                "dims",
                EmbedderContract {
                    dims: 768,
                    ..contract.clone()
                },
            ),
            (
                "pooling",
                EmbedderContract {
                    pooling: "mean".to_string(),
                    ..contract.clone()
                },
            ),
            (
                "normalise",
                EmbedderContract {
                    normalise: false,
                    ..contract.clone()
                },
            ),
            (
                "max_length",
                EmbedderContract {
                    max_length: 512,
                    ..contract.clone()
                },
            ),
            (
                "truncation",
                EmbedderContract {
                    truncation: "head".to_string(),
                    ..contract.clone()
                },
            ),
            (
                "batch",
                EmbedderContract {
                    batch: 64,
                    ..contract.clone()
                },
            ),
            (
                "query_prefix",
                EmbedderContract {
                    query_prefix: "query: ".to_string(),
                    ..contract.clone()
                },
            ),
            (
                "doc_prefix",
                EmbedderContract {
                    doc_prefix: "passage: ".to_string(),
                    ..contract.clone()
                },
            ),
            (
                "quant",
                EmbedderContract {
                    quant: "f32".to_string(),
                    ..contract.clone()
                },
            ),
        ];
        for (field, mutated) in mutations {
            assert_ne!(
                contract.contract_hash(),
                mutated.contract_hash(),
                "changing {field} must change contract_hash"
            );
        }
        // and the shipped contract validates
        contract.validate().expect("default contract validates");
    }

    #[test]
    fn padded_len_follows_the_fixed_padding_class() {
        let contract = EmbedderContract::bge_small_en_v1_5();
        assert_eq!(contract.padded_len(1), 8);
        assert_eq!(contract.padded_len(8), 8);
        assert_eq!(contract.padded_len(9), 16);
        assert_eq!(contract.padded_len(100), 104);
        assert_eq!(contract.padded_len(256), 256);
        assert_eq!(contract.padded_len(500), 256);
        assert_eq!(EmbedderContract::bge_small_en_v1_5().max_length, 256);
    }

    #[test]
    fn validate_rejects_out_of_range_fields() {
        let mut contract = EmbedderContract::bge_small_en_v1_5();
        contract.max_length = HARD_MAX_LENGTH + 1;
        assert!(contract.validate().is_err());
        let mut contract = EmbedderContract::bge_small_en_v1_5();
        contract.dims = 0;
        assert!(contract.validate().is_err());
        let mut contract = EmbedderContract::bge_small_en_v1_5();
        contract.pooling = "max".to_string();
        assert!(contract.validate().is_err());
    }
}
