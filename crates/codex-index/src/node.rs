//! The index node record and the source trait (T121, M2-DoR D6).
//!
//! An [`IndexNode`] is the flat, serialisable record the node sources hand to the lexical index
//! (T122). It carries the §25.1 card facts plus the capped text and the secret flag. The card
//! itself (`Card`) is built later (T123); `hint` is not part of the node.

use serde::{Deserialize, Serialize};

/// The maximum number of Unicode scalar values in `value_preview` (120 chars; a longer value is
/// truncated to 119 chars and ends with `…`).
pub const VALUE_PREVIEW_MAX_CHARS: usize = 120;

/// The maximum byte length of `value_text` (4 KiB). Truncation happens on a UTF-8 boundary.
pub const VALUE_TEXT_MAX_BYTES: usize = 4096;

/// The canonical value size above which `value_text` is left empty as a "big" value (64 KiB; the
/// same 64 KB rule M3 uses for embedding, applied early so binary/big values never enter the
/// lexical text).
pub const VALUE_TEXT_BIG_THRESHOLD: usize = 64 * 1024;

/// The masked preview for a secret node (the `codex-redact` mask, `••••••`).
pub const SECRET_PREVIEW: &str = codex_redact::MASK;

/// `source` origin label for the simple environment source.
pub const SOURCE_ENV: &str = "env";

/// `source` origin label for the simple binary source.
pub const SOURCE_BIN: &str = "bin";

/// `source` origin label for the bounded filesystem root source.
pub const SOURCE_FS: &str = "fs";

/// One flat node the index is built from (M2-DoR D6).
///
/// Field order matches the §25.1 card facts (`desc_origin` and `secret` are index-only here; the
/// card drops `secret` and carries `stale`/`epoch`/`hint`/`more` instead). `value_preview` is
/// capped at [`VALUE_PREVIEW_MAX_CHARS`] and masked for secret nodes; `value_text` is capped at
/// [`VALUE_TEXT_MAX_BYTES`], empty for secret nodes and for binary/big values. `hash` is the full
/// 64-hex lowercase blake3 digest of the canonical value bytes; the card shows its first 16 hex
/// characters (T123).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexNode {
    /// The dotted cell path (`shell.fish.config.paths`, `config."<file>".<key>`, `env.PATH`, …).
    pub cell_path: String,
    /// The ownership tier: 0 system (`/etc`), 1 project (inside a git worktree), 2 user/other
    /// (home, `~/.config`, temporary files, fn.user routines, env).
    pub tier: u8,
    /// The node kind: `block` (fish values), `key` (TOML/JSON leaf), `routine` (`fn.user.*`),
    /// `env`, `binary`, `file`, `directory`.
    pub kind: String,
    /// A short human preview, ≤120 chars; `••••••` for a secret node.
    pub value_preview: String,
    /// The value type (`List<Path>`, `List<Str>`, `Str`, `Int`, `Bool`, `Float`, `Fn`, `Path`, …).
    pub value_type: String,
    /// The anchor: `<file>:<line>:<col>` for config files and `@source` for routines, or an origin
    /// label (`env`, `bin`, `fs`).
    pub source: String,
    /// The full 64-hex lowercase blake3 hash of the canonical value bytes.
    pub hash: String,
    /// A short generated phrase (or the routine's `@desc`).
    pub desc: String,
    /// Where `desc` came from (`generated` for generated descriptions).
    pub desc_origin: String,
    /// The supported write operations (`set`, `append`, `remove`, `rollback`, or `call`).
    pub ops: Vec<String>,
    /// Whether the node's value is a secret: preview is masked and `value_text` is empty.
    pub secret: bool,
    /// Text for lexical indexing, ≤4096 bytes; empty for secret/binary/big values. Every value
    /// has passed through the shared `SecretScrubber`.
    pub value_text: String,
}

impl IndexNode {
    /// Construct a generated-description node (`desc_origin = "generated"`) from all its facts.
    #[allow(clippy::too_many_arguments)]
    pub fn generated(
        cell_path: String,
        tier: u8,
        kind: &str,
        value_preview: String,
        value_type: String,
        source: String,
        hash: String,
        desc: String,
        ops: Vec<String>,
        secret: bool,
        value_text: String,
    ) -> Self {
        Self {
            cell_path,
            tier,
            kind: kind.to_string(),
            value_preview,
            value_type,
            source,
            hash,
            desc,
            desc_origin: "generated".to_string(),
            ops,
            secret,
            value_text,
        }
    }
}

/// Anything that yields index nodes (a config-file source, the `fn.user.*` registry, or one of
/// the simple graph sources).
pub trait NodeSource {
    /// Produce the source's nodes. The result is deterministic and safe to call repeatedly.
    fn nodes(&self) -> Vec<IndexNode>;
}

/// Cap `text` to [`VALUE_PREVIEW_MAX_CHARS`] Unicode scalar values, adding a trailing `…` when
/// truncated (the result is at most 120 chars).
pub fn cap_preview(text: &str) -> String {
    if text.chars().count() <= VALUE_PREVIEW_MAX_CHARS {
        return text.to_string();
    }
    let mut out: String = text.chars().take(VALUE_PREVIEW_MAX_CHARS - 1).collect();
    out.push('…');
    out
}

/// Cap `text` to [`VALUE_TEXT_MAX_BYTES`] bytes without splitting a UTF-8 scalar.
pub fn cap_value_text(text: &str) -> String {
    if text.len() <= VALUE_TEXT_MAX_BYTES {
        return text.to_string();
    }
    let mut end = VALUE_TEXT_MAX_BYTES;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}

/// The full 64-hex lowercase blake3 hash of `bytes`.
pub fn hash_bytes(bytes: &[u8]) -> String {
    let digest = blake3::hash(bytes);
    digest.to_hex().to_string()
}

/// The first 16 hex characters of a full hash, the card's `hash` form (§25.1 example).
pub fn card_hash_prefix(full_hash: &str) -> String {
    full_hash.chars().take(16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_are_char_safe_and_bounded() {
        assert_eq!(cap_preview("short"), "short");
        let long = "é".repeat(200);
        let capped = cap_preview(&long);
        assert_eq!(capped.chars().count(), VALUE_PREVIEW_MAX_CHARS);
        assert!(capped.ends_with('…'));

        let big = "日".repeat(3000);
        let capped = cap_value_text(&big);
        assert!(capped.len() <= VALUE_TEXT_MAX_BYTES);
        assert!(big.starts_with(&capped));
    }

    #[test]
    fn hash_is_64_hex_and_card_prefix_is_16() {
        let hash = hash_bytes(b"value");
        assert_eq!(hash.len(), 64);
        assert!(
            hash.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert_eq!(card_hash_prefix(&hash).len(), 16);
    }
}
