//! The in-process cell record: path, kind, value, facets (M0-DoR D2, §7.1).
//!
//! §7.1's `Node` carries the same four things plus the liveness layer (`ValueSlot`
//! `Unloaded | Loading | Loaded`, `source`, `NodeState` `Fresh | Stale | Dirty | Conflicted |
//! Failed`) that only a resolver with an epoch can produce. M0's `Cell` is the record the
//! resolvers return (M0-DoR D2: "`Cell` (path, kind, value, facets)"); the liveness fields land
//! with `codex-graph` in T3.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::facet::{Facet, FacetEntry, FacetMap, NullReason};
use crate::path::CellPath;
use crate::value::DataValue;

/// The closed `@kind` vocabulary of §7.4: directory, file, env, binary, configuration, block,
/// shell, package, job, routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellKind {
    /// A directory.
    Directory,
    /// A regular file (or any filesystem object that is not a directory).
    File,
    /// An environment variable node.
    Env,
    /// An executable from `bin`.
    Binary,
    /// Parsed configuration.
    Configuration,
    /// A block inside a configuration file.
    Block,
    /// A shell.
    Shell,
    /// A package.
    Package,
    /// A job node (R23).
    Job,
    /// A routine (`fn.*`).
    Routine,
}

impl CellKind {
    /// Every kind, in §7.4 order.
    pub const ALL: &'static [CellKind] = &[
        CellKind::Directory,
        CellKind::File,
        CellKind::Env,
        CellKind::Binary,
        CellKind::Configuration,
        CellKind::Block,
        CellKind::Shell,
        CellKind::Package,
        CellKind::Job,
        CellKind::Routine,
    ];

    /// The `@kind` string.
    pub const fn as_str(self) -> &'static str {
        match self {
            CellKind::Directory => "directory",
            CellKind::File => "file",
            CellKind::Env => "env",
            CellKind::Binary => "binary",
            CellKind::Configuration => "configuration",
            CellKind::Block => "block",
            CellKind::Shell => "shell",
            CellKind::Package => "package",
            CellKind::Job => "job",
            CellKind::Routine => "routine",
        }
    }

    /// Parse a `@kind` string.
    pub fn from_name(name: &str) -> Option<CellKind> {
        CellKind::ALL.iter().copied().find(|k| k.as_str() == name)
    }

    /// The kind as a `DataValue::Str` — what the `@kind` facet holds.
    pub fn to_value(self) -> DataValue {
        DataValue::Str(self.as_str().to_string())
    }
}

impl fmt::Display for CellKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for CellKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        CellKind::from_name(s).ok_or_else(|| format!("unknown kind `{s}`"))
    }
}

/// A cell: a position in the graph with its kind, its value and its facets (M0-DoR D2, §7.1).
///
/// `value` is the cell's value (`@value`); `facets` is the sparse map of everything computed so
/// far. A facet that cannot be computed is recorded as `null` with a reason (R10) through
/// [`Cell::set_null_facet`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cell {
    /// Where the cell is.
    pub path: CellPath,
    /// What kind of node it is (`@kind`); `None` only for a node with no kind — an absent
    /// domain (R1: no provider on this machine, `@status = "absent"`) or an optional segment
    /// (§7.2 `?`) that matched nothing. Both carry the reason on the `@kind` facet.
    pub kind: Option<CellKind>,
    /// The value (`@value`).
    pub value: DataValue,
    /// The computed facets, sparse.
    pub facets: FacetMap,
}

impl Cell {
    /// A cell with no facets computed yet.
    pub fn new(path: CellPath, kind: CellKind, value: DataValue) -> Self {
        Self {
            path,
            kind: Some(kind),
            value,
            facets: FacetMap::new(),
        }
    }

    /// A cell with no kind and a null value: the shape of an absent domain node (R1) and of an
    /// optional segment that matched nothing (§7.2). No facets computed; the producer sets
    /// `@desc`, `@status` and the null reason for `@kind`.
    pub fn new_absent(path: CellPath) -> Self {
        Self {
            path,
            kind: None,
            value: DataValue::Null,
            facets: FacetMap::new(),
        }
    }

    /// A cell whose `@value` and `@kind` facets are already filled in.
    pub fn with_basic_facets(path: CellPath, kind: CellKind, value: DataValue) -> Self {
        let mut cell = Self::new(path, kind, value);
        cell.facets.set(Facet::Value, cell.value.clone());
        cell.facets.set(Facet::Kind, kind.to_value());
        cell
    }

    /// Set a facet to a value.
    pub fn set_facet(&mut self, facet: Facet, value: DataValue) {
        self.facets.set(facet, value);
    }

    /// Record a facet as `null` with a reason (R10).
    ///
    /// The reason is kept on the facet entry; and because R10 says the null comes "with `@desc`
    /// saying why", the reason is also written into `@desc` when the cell has no authored
    /// description yet. An authored `@desc` is never overwritten.
    pub fn set_null_facet(&mut self, facet: Facet, reason: NullReason) {
        let why = reason.why.clone();
        self.facets.set_null(facet, reason);
        if self.facets.value(Facet::Desc).is_none() {
            self.facets.set(Facet::Desc, DataValue::Str(why));
            self.facets
                .set(Facet::DescOrigin, DataValue::Str("generated".to_string()));
        }
    }

    /// Record a facet as `null` because it does not apply to this cell's kind (R10).
    pub fn set_null_not_applicable(&mut self, facet: Facet) {
        let reason = match self.kind {
            Some(kind) => NullReason::not_applicable_to_facet(facet, kind),
            None => NullReason::new(format!(
                "@{} does not apply: the cell has no kind",
                facet.name()
            )),
        };
        self.set_null_facet(facet, reason);
    }

    /// Get a facet entry.
    pub fn facet(&self, facet: Facet) -> Option<&FacetEntry> {
        self.facets.get(facet)
    }

    /// Get a facet's value (`None` when absent or null).
    pub fn facet_value(&self, facet: Facet) -> Option<&DataValue> {
        self.facets.value(facet)
    }

    /// The `@type` label this cell reports: the explicit facet when set, else the value's own
    /// type name (or the table's schema label for a `Table`).
    pub fn type_label(&self) -> String {
        if let Some(text) = self.facets.value(Facet::Type).and_then(DataValue::as_str) {
            return text.to_string();
        }
        match &self.value {
            DataValue::Table(table) => table.type_label(),
            other => other.type_name().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::epoch::Epoch;

    fn path(text: &str) -> CellPath {
        text.parse().expect("path")
    }

    #[test]
    fn kind_vocabulary_is_the_7_4_closed_set() {
        let names: Vec<&str> = CellKind::ALL.iter().map(|k| k.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "directory",
                "file",
                "env",
                "binary",
                "configuration",
                "block",
                "shell",
                "package",
                "job",
                "routine",
            ]
        );
        for kind in CellKind::ALL {
            assert_eq!(CellKind::from_name(kind.as_str()), Some(*kind));
            assert_eq!(kind.to_string(), kind.as_str());
            assert_eq!(kind.to_string().parse::<CellKind>(), Ok(*kind));
            assert_eq!(kind.to_value(), DataValue::Str(kind.as_str().to_string()));
        }
        assert_eq!(CellKind::from_name("widget"), None);
        assert!("widget".parse::<CellKind>().is_err());
    }

    #[test]
    fn cell_new_and_basic_facets() {
        let cell = Cell::new(
            path("env.PATH"),
            CellKind::Env,
            DataValue::Str("/bin".into()),
        );
        assert_eq!(cell.path.to_string(), "env.PATH");
        assert_eq!(cell.kind, Some(CellKind::Env));
        assert!(cell.facets.is_empty());
        assert_eq!(cell.type_label(), "Str");

        let cell = Cell::with_basic_facets(
            path("env.PATH"),
            CellKind::Env,
            DataValue::Str("/bin".into()),
        );
        assert_eq!(
            cell.facets.value(Facet::Value),
            Some(&DataValue::Str("/bin".into()))
        );
        assert_eq!(
            cell.facets.value(Facet::Kind),
            Some(&DataValue::Str("env".into()))
        );
    }

    #[test]
    fn null_facet_reads_null_with_reason_and_desc_says_why() {
        let mut cell = Cell::new(
            path("fs.\"~/a\""),
            CellKind::File,
            DataValue::Str("x".into()),
        );
        cell.set_null_facet(
            Facet::Hash,
            NullReason::not_computed("hash is computed on request only"),
        );
        assert!(cell.facets.is_null(Facet::Hash));
        assert_eq!(cell.facet_value(Facet::Hash), None);
        assert_eq!(
            cell.facet(Facet::Hash).and_then(FacetEntry::why),
            Some("not computed: hash is computed on request only")
        );
        // R10: @desc says why.
        assert_eq!(
            cell.facet_value(Facet::Desc),
            Some(&DataValue::Str(
                "not computed: hash is computed on request only".into()
            ))
        );
        assert_eq!(
            cell.facet_value(Facet::DescOrigin),
            Some(&DataValue::Str("generated".into()))
        );
        // Never an error that hides the value.
        assert_eq!(cell.value, DataValue::Str("x".into()));
    }

    #[test]
    fn authored_desc_is_never_overwritten_by_a_null_reason() {
        let mut cell = Cell::new(path("fs.\"~/a\""), CellKind::File, DataValue::Null);
        cell.set_facet(Facet::Desc, DataValue::Str("the file".into()));
        cell.set_facet(Facet::DescOrigin, DataValue::Str("authored".into()));
        cell.set_null_facet(Facet::Size, NullReason::not_computed("no stat"));
        assert_eq!(
            cell.facet_value(Facet::Desc),
            Some(&DataValue::Str("the file".into()))
        );
        assert_eq!(
            cell.facet_value(Facet::DescOrigin),
            Some(&DataValue::Str("authored".into()))
        );
        assert_eq!(
            cell.facets.null_why(Facet::Size),
            Some("not computed: no stat")
        );
    }

    #[test]
    fn second_null_reason_does_not_clobber_the_first_desc() {
        let mut cell = Cell::new(path("jobs.x"), CellKind::File, DataValue::Null);
        cell.set_null_facet(Facet::Size, NullReason::not_computed("no stat"));
        cell.set_null_facet(Facet::Hash, NullReason::not_computed("lazy"));
        // @desc carries the first reason written; every reason stays on its own entry.
        assert_eq!(
            cell.facet_value(Facet::Desc),
            Some(&DataValue::Str("not computed: no stat".into()))
        );
        assert_eq!(
            cell.facets.null_why(Facet::Size),
            Some("not computed: no stat")
        );
        assert_eq!(
            cell.facets.null_why(Facet::Hash),
            Some("not computed: lazy")
        );
        assert_eq!(
            cell.facets.desc_text().as_deref(),
            Some("not computed: no stat")
        );
    }

    #[test]
    fn job_facet_on_a_file_cell_reads_null_and_names_the_kinds() {
        let mut cell = Cell::new(path("fs.\"~/a\""), CellKind::File, DataValue::Null);
        cell.set_null_not_applicable(Facet::NextRun);
        assert!(cell.facets.is_null(Facet::NextRun));
        let why = cell.facets.null_why(Facet::NextRun).expect("why");
        assert!(why.contains("@next_run"), "{why}");
        assert!(why.contains("job"), "{why}");
    }

    #[test]
    fn epoch_facet_and_type_label() {
        let mut cell = Cell::new(
            path("env.PATH"),
            CellKind::Env,
            DataValue::Str("/bin".into()),
        );
        cell.set_facet(Facet::Epoch, DataValue::Int(Epoch::new(7).get() as i64));
        assert_eq!(cell.facet_value(Facet::Epoch), Some(&DataValue::Int(7)));
        cell.set_facet(Facet::Type, DataValue::Str("List[Path]".into()));
        assert_eq!(cell.type_label(), "List[Path]");
    }

    #[test]
    fn absent_cell_has_no_kind_and_serialises_kind_null() {
        let mut cell = Cell::new_absent(path("pkg"));
        assert_eq!(cell.kind, None);
        assert_eq!(cell.value, DataValue::Null);
        cell.set_facet(Facet::Status, DataValue::Str("absent".into()));
        cell.set_facet(Facet::Desc, DataValue::Str("absent: no provider".into()));
        cell.set_null_facet(
            Facet::Kind,
            NullReason::new("absent: the domain has no provider on this machine"),
        );
        // The explicit @desc is kept; the null reason stays on the @kind entry.
        assert_eq!(
            cell.facet_value(Facet::Desc),
            Some(&DataValue::Str("absent: no provider".into()))
        );
        assert_eq!(
            cell.facets.null_why(Facet::Kind),
            Some("absent: the domain has no provider on this machine")
        );
        let json = serde_json::to_value(&cell).expect("json");
        assert_eq!(json["path"], "pkg");
        assert_eq!(json["kind"], serde_json::json!(null));
        assert_eq!(json["value"], serde_json::json!(null));
        assert_eq!(json["facets"]["status"], "absent");
        assert_eq!(json["facets"]["kind"], serde_json::json!(null));
    }

    #[test]
    fn cell_serialises_with_path_kind_value_and_facets() {
        let mut cell = Cell::with_basic_facets(
            path("env.PATH"),
            CellKind::Env,
            DataValue::Str("/bin:/usr/bin".into()),
        );
        cell.set_facet(Facet::Source, DataValue::Str("/etc/paths:1:1".into()));
        cell.set_null_facet(
            Facet::Hash,
            NullReason::not_computed("env has no file hash"),
        );
        let json = serde_json::to_value(&cell).expect("json");
        assert_eq!(json["path"], "env.PATH");
        assert_eq!(json["kind"], "env");
        assert_eq!(json["value"], "/bin:/usr/bin");
        assert_eq!(json["facets"]["value"], "/bin:/usr/bin");
        assert_eq!(json["facets"]["kind"], "env");
        assert_eq!(json["facets"]["source"], "/etc/paths:1:1");
        assert_eq!(json["facets"]["hash"], serde_json::json!(null));
        assert_eq!(json["facets"]["desc"], "not computed: env has no file hash");
    }
}
