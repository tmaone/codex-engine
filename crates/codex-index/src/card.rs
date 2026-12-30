//! §25.1 `Card`: the one hit structure returned by every discovery route.
//!
//! The JSON field is `match` (§25.1); in Rust the field is named `match_kind` because `match` is
//! a keyword, with `#[serde(rename = "match")]`. `hint` is a **string for a human or a model to
//! read**, never an instruction the engine executes — the agent surface takes structured
//! arguments (§19.3, §25.1). `more` is omitted from JSON when `None`; the T123 recall engine sets
//! it when a file's hits are collapsed.

use serde::{Deserialize, Serialize};

/// How a card was found (§25.1): `match` ∈ `fuzzy` · `lexical` · `semantic` · `hybrid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchKind {
    /// Found by the nucleo fuzzy stage over the path dictionary.
    Fuzzy,
    /// Found by the tantivy lexical stage.
    Lexical,
    /// Found by the semantic stage (M3; never produced in M2).
    Semantic,
    /// Found by more than one stage (M3 fusion; not produced in M2).
    Hybrid,
}

impl MatchKind {
    /// The §25.1 wire string (`fuzzy`, `lexical`, `semantic`, `hybrid`).
    pub const fn as_str(self) -> &'static str {
        match self {
            MatchKind::Fuzzy => "fuzzy",
            MatchKind::Lexical => "lexical",
            MatchKind::Semantic => "semantic",
            MatchKind::Hybrid => "hybrid",
        }
    }
}

/// The §25.1 card: every hit on both surfaces is this structure, complete enough that the reader
/// does not need a second discovery call (R27, T8 "pick and choose").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    /// 1-based rank on the result surface.
    pub rank: u32,
    /// How the hit was found; JSON field name is `match`.
    #[serde(rename = "match")]
    pub match_kind: MatchKind,
    /// The canonical cell path (`shell.fish.config.paths`).
    pub cell_path: String,
    /// The value's tier (0, 1, 2).
    pub tier: u8,
    /// The node kind (`block`, `scalar`, `list`, …).
    pub kind: String,
    /// A short preview of the value (for `@secret`: the masked `••••••` only).
    pub value_preview: String,
    /// The value type, e.g. `List<Path>`.
    pub value_type: String,
    /// Source location, e.g. `~/.config/fish/config.fish:12`.
    pub source: String,
    /// Content hash of the canonical value bytes (string; the index's hash fast field).
    pub hash: String,
    /// Description shown on the card.
    pub desc: String,
    /// Where the description came from (`generated`, `authored`, …).
    pub desc_origin: String,
    /// Operations the cell supports (`set`, `append`, `remove`, `rollback`, …).
    pub ops: Vec<String>,
    /// A string for a human or a model to read, **never executed** by the engine (§19.3, §25.1).
    pub hint: String,
    /// Whether the source is stale relative to the current graph.
    pub stale: bool,
    /// The graph epoch the card was built at.
    pub epoch: u64,
    /// When a file's hits are collapsed: the count of additional hits; omitted when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<usize>,
}
