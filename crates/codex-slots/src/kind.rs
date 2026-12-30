//! Slot kinds and slot values (§14.3, §16.2).

use serde::{Deserialize, Serialize};

/// A slot kind (§14.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SlotKind {
    /// One of a fixed set.
    Enum,
    /// A filesystem path.
    Path,
    /// A glob pattern.
    Glob,
    /// A type name.
    Type,
    /// A date or time window.
    Date,
    /// A filter expression.
    Filter,
    /// A number.
    Number,
    /// A math expression.
    Math,
    /// A tool (binary) name.
    Tool,
    /// A language expression.
    Lang,
    /// A chain of commands.
    Chain,
    /// A condition expression.
    Condition,
    /// An environment variable / plane value.
    Env,
    /// An argument position.
    Arg,
    /// A command switch.
    Switch,
    /// A choice among options.
    Choice,
}

impl SlotKind {
    /// The kind name as written in JSON.
    pub const fn name(self) -> &'static str {
        match self {
            SlotKind::Enum => "enum",
            SlotKind::Path => "path",
            SlotKind::Glob => "glob",
            SlotKind::Type => "type",
            SlotKind::Date => "date",
            SlotKind::Filter => "filter",
            SlotKind::Number => "number",
            SlotKind::Math => "math",
            SlotKind::Tool => "tool",
            SlotKind::Lang => "lang",
            SlotKind::Chain => "chain",
            SlotKind::Condition => "condition",
            SlotKind::Env => "env",
            SlotKind::Arg => "arg",
            SlotKind::Switch => "switch",
            SlotKind::Choice => "choice",
        }
    }

    /// Parse a kind name (case-insensitive), with `number`/`math` aliases.
    pub fn parse(name: &str) -> Option<SlotKind> {
        let lower = name.trim().to_ascii_lowercase();
        let base = lower.split('<').next().unwrap_or("");
        match base {
            "enum" => Some(SlotKind::Enum),
            "path" => Some(SlotKind::Path),
            "glob" => Some(SlotKind::Glob),
            "type" => Some(SlotKind::Type),
            "date" => Some(SlotKind::Date),
            "filter" => Some(SlotKind::Filter),
            "number" | "int" | "integer" | "float" => Some(SlotKind::Number),
            "math" => Some(SlotKind::Math),
            "tool" => Some(SlotKind::Tool),
            "lang" => Some(SlotKind::Lang),
            "chain" => Some(SlotKind::Chain),
            "condition" => Some(SlotKind::Condition),
            "env" => Some(SlotKind::Env),
            "arg" => Some(SlotKind::Arg),
            "switch" => Some(SlotKind::Switch),
            "choice" => Some(SlotKind::Choice),
            _ => None,
        }
    }

    /// Whether fills of this kind denote a filesystem path (subject to the deny sets).
    pub fn is_path_like(self) -> bool {
        matches!(self, SlotKind::Path | SlotKind::Glob | SlotKind::Enum)
    }
}

/// A slot kind narrowed by its op: `path<dir>`, `number<int>` (§14.3, §14.4 specificity).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotType {
    /// The base kind.
    pub kind: SlotKind,
    /// The op-specific narrowing modifier (`dir`, `int`, `file`, …).
    #[serde(default)]
    pub modifier: Option<String>,
}

impl SlotType {
    /// A bare kind with no modifier.
    pub fn bare(kind: SlotKind) -> Self {
        Self {
            kind,
            modifier: None,
        }
    }

    /// Parse `path<dir>` / `number<int>` / `path`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let kind = SlotKind::parse(text)?;
        let modifier = text
            .split_once('<')
            .and_then(|(_, rest)| rest.trim_end().strip_suffix('>'))
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty());
        Some(Self { kind, modifier })
    }

    /// The wire form (`path<dir>`).
    pub fn name(&self) -> String {
        match &self.modifier {
            Some(modifier) => format!("{}<{modifier}>", self.kind.name()),
            None => self.kind.name().to_string(),
        }
    }
}

/// Where a fill came from (§14.4 union, §14.6 provenance).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    /// Declared by the user or the op.
    Declared,
    /// Inherited from the planes (TERM, ENV, PATH, proxies, CC, PKG_CONFIG_PATH).
    Inherited,
    /// Observed in the graph (fs, type.*, capability.*, pkg.*, tool cards).
    Observed,
    /// Inferred by a heuristic — never the single accepted fill.
    Inferred,
}

impl Provenance {
    /// The rank weight (§14.6: `match × provenance × context × capability fit`).
    pub fn weight(self) -> f64 {
        match self {
            Provenance::Declared => 1.0,
            Provenance::Inherited => 0.85,
            Provenance::Observed => 0.9,
            Provenance::Inferred => 0.5,
        }
    }

    /// The wire name.
    pub const fn name(self) -> &'static str {
        match self {
            Provenance::Declared => "declared",
            Provenance::Inherited => "inherited",
            Provenance::Observed => "observed",
            Provenance::Inferred => "inferred",
        }
    }
}

/// A slot value (§16.2, round 14): resolved, literal, a reference, or unbound with candidates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", content = "value", rename_all = "snake_case")]
pub enum SlotValue {
    /// Grounded to a value with its provenance.
    Resolved {
        /// The value.
        value: String,
        /// Where it came from.
        provenance: Provenance,
    },
    /// A literal typed by the user.
    Literal(String),
    /// A reference to another cell or plan.
    Ref(String),
    /// Unbound, with the candidate values offered.
    Unbound {
        /// The candidate values.
        #[serde(default)]
        candidates: Vec<String>,
    },
}

impl SlotValue {
    /// Whether the slot is bound (Resolved, Literal or Ref).
    pub fn is_bound(&self) -> bool {
        !matches!(self, SlotValue::Unbound { .. })
    }

    /// The resolved value when bound.
    pub fn value(&self) -> Option<&str> {
        match self {
            SlotValue::Resolved { value, .. } => Some(value),
            SlotValue::Literal(value) | SlotValue::Ref(value) => Some(value),
            SlotValue::Unbound { .. } => None,
        }
    }
}

/// One slot of a chain skeleton or contract node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    /// The slot name (the op parameter it fills).
    pub name: String,
    /// The typed kind.
    #[serde(rename = "type")]
    pub slot_type: SlotType,
    /// The value (bound or unbound).
    pub value: SlotValue,
}

impl Slot {
    /// An unbound slot of `slot_type`.
    pub fn unbound(name: impl Into<String>, slot_type: SlotType, candidates: Vec<String>) -> Self {
        Self {
            name: name.into(),
            slot_type,
            value: SlotValue::Unbound { candidates },
        }
    }
}
