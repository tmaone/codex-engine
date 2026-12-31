//! The §7.4 facet set, and null-with-reason (R10).
//!
//! Two groups of facets live in §7.4:
//! - the table: `@value`, `@type`, `@desc`, `@prev`, `@history`, `@source`, `@tier`, `@kind`,
//!   `@ext`, `@hash`, `@mtime`, `@size`, `@ops`, `@writable`, `@managed_by`, `@secret`,
//!   `@children`, `@epoch`, `@stale`, plus `@desc_origin` (named in the table's `@desc` row) and
//!   `@truncated` (named in the `@children` row), and the job facets `@schedule`, `@last_run`,
//!   `@next_run`, `@status`, `@last_result` (R23);
//! - the extras the paragraph below the table names: `@desc_origin`, `@manager`, `@adapter`,
//!   `@semantic`, `@semantic_scope`, `@corpus_fetched_at`, `@stale_after`, `@ephemeral`,
//!   `@truncated`, `@status` (on a domain);
//! - the v0.2 additions the same section lists as normative in other sections: `@layer`,
//!   `@layers`, `@shadowed`, `@derived_conf` (§7.8), `@allowed` (§7.8), `@component`,
//!   `@component_src`, `@coverage`, `@incomplete` (§7.9), `@scope`, `@by`, `@recent` (§7.10),
//!   `@switches`, `@switches_origin`, `@switches_conf`, `@positional`, `@help` (§8.6), `@libs`
//!   (§7.12), `@support` (§I.4).
//!
//! R10: "Nodes expose the facets of §7.4. A facet that cannot be computed for a kind returns
//! null with `@desc` saying why, never an error that hides the value." A facet is therefore a
//! [`FacetEntry`]: a [`DataValue`] or a [`NullReason`] — the why is kept explicitly in the map
//! and, when no authored `@desc` exists, mirrored into `@desc` by
//! [`crate::cell::Cell::set_null_facet`]. Nothing is fabricated.

use std::collections::BTreeMap;

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use crate::cell::CellKind;
use crate::value::DataValue;

/// A §7.4 facet. `name()` is the bare name without `@`; the wire and text form is `@name`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Facet {
    /// `@value` — the value itself (default facet when omitted).
    Value,
    /// `@type` — declared or inferred type (`Int(1..128)`, `Path`, `Table[name,kind,size]`).
    Type,
    /// `@desc` — authored or generated description; `@desc_origin` says which.
    Desc,
    /// `@desc_origin` — `generated` · `authored` · `derived` · `tool_output`.
    DescOrigin,
    /// `@prev` — previous value (ring depth 8).
    Prev,
    /// `@history` — `[{epoch, value, agent, ts}]` from snapshots/history.
    History,
    /// `@source` — `path:line:col` of the value in its file.
    Source,
    /// `@tier` — provenance class 0·1·2 (§A).
    Tier,
    /// `@kind` — directory, file, env, binary, configuration, block, shell, package, job, routine.
    Kind,
    /// `@ext` — extension or format id.
    Ext,
    /// `@hash` — blake3 of the source bytes, first 16 hex chars.
    Hash,
    /// `@mtime` — stat data.
    Mtime,
    /// `@size` — stat data.
    Size,
    /// `@ops` — operations this node supports (`set`, `append`, `remove`, `exec`, `rollback`).
    Ops,
    /// `@writable` — `yes` · `elevated` · `managed:<owner>` · `readonly_store` · `protected`.
    Writable,
    /// `@managed_by` — `home-manager`, `brew`, `nix`, `apt`, `cfprefsd`, `systemd`, `sip` — when
    /// not the user.
    ManagedBy,
    /// `@secret` — value is a credential; masks the value, excludes it from index and audit.
    Secret,
    /// `@children` — child count, when cheap; `@truncated` if capped (NFR11).
    Children,
    /// `@truncated` — a listing cap was hit (NFR11).
    Truncated,
    /// `@epoch` — epoch at which the node was materialised.
    Epoch,
    /// `@stale` — the index or cache behind this node is behind the disk.
    Stale,
    /// `@schedule` — a job node's cron schedule (R23).
    Schedule,
    /// `@last_run` — a job node's last run (R23).
    LastRun,
    /// `@next_run` — a job node's next run (R23).
    NextRun,
    /// `@status` — a job's status (R23), or `absent` on a domain with no provider (R1).
    Status,
    /// `@last_result` — a job node's last result (R23).
    LastResult,
    /// `@manager` — the owning package manager.
    Manager,
    /// `@adapter` — format id.
    Adapter,
    /// `@semantic` — a vector is present.
    Semantic,
    /// `@semantic_scope` — what the vector covers.
    SemanticScope,
    /// `@corpus_fetched_at` — when the package description corpus was fetched.
    CorpusFetchedAt,
    /// `@stale_after` — an env node's freshness horizon.
    StaleAfter,
    /// `@ephemeral` — R29.
    Ephemeral,
    /// `@layer` — the winning layer (§7.8).
    Layer,
    /// `@layers` — the ordered layer list `[{layer, source, value, shadowed}]` (§7.8).
    Layers,
    /// `@shadowed` — a layer that lost (§7.8).
    Shadowed,
    /// `@derived_conf` — a derived conflict flag (§7.8).
    DerivedConf,
    /// `@allowed` — the set a `declaration` confers (§7.8).
    Allowed,
    /// `@component` — the component a node belongs to (§7.9).
    Component,
    /// `@component_src` — where the component membership came from (§7.9).
    ComponentSrc,
    /// `@coverage` — component surface coverage (§7.9).
    Coverage,
    /// `@incomplete` — a component surface is incomplete (§7.9).
    Incomplete,
    /// `@scope` — the scope of a ctx entry (§7.10).
    Scope,
    /// `@by` — who set a ctx entry (§7.10).
    By,
    /// `@recent` — recent history for a ctx entry (§7.10).
    Recent,
    /// `@switches` — a call's switches (§8.6).
    Switches,
    /// `@switches_origin` — where the switches came from (§8.6).
    SwitchesOrigin,
    /// `@switches_conf` — the switch schema confidence (§8.6).
    SwitchesConf,
    /// `@positional` — a call's positional arguments (§8.6).
    Positional,
    /// `@help` — help text (§8.6).
    Help,
    /// `@libs` — linked libraries (§7.12).
    Libs,
    /// `@support` — a node on an untested platform (§I.4).
    Support,
    /// `@text` — the intent's sentence as typed (M5.9, §15.1).
    Text,
    /// `@actors` — who asked for the intent (§15.1).
    Actors,
    /// `@goal` — the parsed goal of an intent (§15.1).
    Goal,
    /// `@objects` — the parsed objects of an intent (§15.1).
    Objects,
    /// `@constraints` — the parsed constraints of an intent (§15.1).
    Constraints,
    /// `@success` — the parsed postconditions of an intent (§15.1).
    Success,
    /// `@plan` — the compiled plan of an intent (§15.1).
    Plan,
    /// `@state` — the transaction state of an intent (§15.1).
    State,
    /// `@report` — the report line of an intent (§15.1).
    Report,
    /// `@confidence` — the parse confidence of an intent (§15.1).
    Confidence,
    /// `@chain` — the plane chain of an env variable (`env.<NAME>@chain`, §10.2/§10.3).
    Chain,
    /// `@doc` — the documentation line of an env variable or flag (discovery card, §10.3/§10.5).
    Doc,
    /// `@values` — the admitted values of a variable (discovery card, §10.3/§10.5).
    Values,
    /// `@capabilities` — a toolchain's capabilities with their providers (§11.1/§11.3).
    Capabilities,
    /// `@providers` — the providers of a capability or of a toolchain's capabilities (§11.3).
    Providers,
    /// `@started` — when a session opened (`session.<id>`, §22.1).
    Started,
    /// `@ended` — when a session closed (`session.<id>`, §22.1).
    Ended,
    /// `@cwd` — the session's working directory (`session.<id>`, §22.1).
    Cwd,
    /// `@project` — the session's project root (`session.<id>`, §22.1).
    Project,
    /// `@steps` — the number of steps in the session (`session.<id>`, §22.1).
    Steps,
    /// `@tags` — the session's tags (`session.<id>`, §22.1).
    Tags,
    /// `@topics` — the session's topics (`session.<id>`, §22.1).
    Topics,
    /// `@outcome` — the session's outcome when closed (`session.<id>`, §22.1).
    Outcome,
    /// `@path` — where the session's journal file lives (`session.<id>`, §22.1, §22.7).
    Path,
}

/// Which §7.4 paragraph a facet comes from — for documentation and the completeness tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FacetGroup {
    /// A row of the §7.4 table.
    Table,
    /// One of the job facets (`@schedule` … `@last_result`, R23).
    Job,
    /// Named in the paragraph below the table.
    Extra,
    /// A v0.2 addition that §7.4 lists as normative in another section.
    Section,
}

/// The static description of one facet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FacetSpec {
    /// The bare name (`value`, `desc_origin`, …).
    pub name: &'static str,
    /// The type as the §7.4 table spells it (`Value`, `string`, `int`, `enum`, `bool`, `list`).
    pub ty: &'static str,
    /// Which §7.4 paragraph it comes from.
    pub group: FacetGroup,
    /// The § section that defines it.
    pub section: &'static str,
    /// What it means.
    pub meaning: &'static str,
}

impl Facet {
    /// Every facet, in §7.4 order (table, job, extras, v0.2 additions). No duplicates.
    pub const ALL: &'static [Facet] = &[
        Facet::Value,
        Facet::Type,
        Facet::Desc,
        Facet::DescOrigin,
        Facet::Prev,
        Facet::History,
        Facet::Source,
        Facet::Tier,
        Facet::Kind,
        Facet::Ext,
        Facet::Hash,
        Facet::Mtime,
        Facet::Size,
        Facet::Ops,
        Facet::Writable,
        Facet::ManagedBy,
        Facet::Secret,
        Facet::Children,
        Facet::Truncated,
        Facet::Epoch,
        Facet::Stale,
        Facet::Schedule,
        Facet::LastRun,
        Facet::NextRun,
        Facet::Status,
        Facet::LastResult,
        Facet::Manager,
        Facet::Adapter,
        Facet::Semantic,
        Facet::SemanticScope,
        Facet::CorpusFetchedAt,
        Facet::StaleAfter,
        Facet::Ephemeral,
        Facet::Layer,
        Facet::Layers,
        Facet::Shadowed,
        Facet::DerivedConf,
        Facet::Allowed,
        Facet::Component,
        Facet::ComponentSrc,
        Facet::Coverage,
        Facet::Incomplete,
        Facet::Scope,
        Facet::By,
        Facet::Recent,
        Facet::Switches,
        Facet::SwitchesOrigin,
        Facet::SwitchesConf,
        Facet::Positional,
        Facet::Help,
        Facet::Libs,
        Facet::Support,
        Facet::Text,
        Facet::Actors,
        Facet::Goal,
        Facet::Objects,
        Facet::Constraints,
        Facet::Success,
        Facet::Plan,
        Facet::State,
        Facet::Report,
        Facet::Confidence,
        Facet::Chain,
        Facet::Doc,
        Facet::Values,
        Facet::Capabilities,
        Facet::Providers,
        Facet::Started,
        Facet::Ended,
        Facet::Cwd,
        Facet::Project,
        Facet::Steps,
        Facet::Tags,
        Facet::Topics,
        Facet::Outcome,
        Facet::Path,
    ];

    /// The static description of this facet.
    pub const fn spec(self) -> FacetSpec {
        use Facet as F;
        match self {
            F::Value => FacetSpec {
                name: "value",
                ty: "Value",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "the value itself (default facet when omitted)",
            },
            F::Type => FacetSpec {
                name: "type",
                ty: "string",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "declared or inferred type (`Int(1..128)`, `Path`, `Table[name,kind,size]`)",
            },
            F::Desc => FacetSpec {
                name: "desc",
                ty: "string",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "authored or generated description; `@desc_origin` says which",
            },
            F::DescOrigin => FacetSpec {
                name: "desc_origin",
                ty: "enum",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "`generated` · `authored` · `derived` · `tool_output`",
            },
            F::Prev => FacetSpec {
                name: "prev",
                ty: "Value",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "previous value (ring depth 8)",
            },
            F::History => FacetSpec {
                name: "history",
                ty: "list",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "`[{epoch, value, agent, ts}]` from snapshots/history",
            },
            F::Source => FacetSpec {
                name: "source",
                ty: "string",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "`path:line:col` of the value in its file",
            },
            F::Tier => FacetSpec {
                name: "tier",
                ty: "0·1·2",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "provenance class (§A)",
            },
            F::Kind => FacetSpec {
                name: "kind",
                ty: "enum",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "directory, file, env, binary, configuration, block, shell, package, job, routine",
            },
            F::Ext => FacetSpec {
                name: "ext",
                ty: "string",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "extension or format id",
            },
            F::Hash => FacetSpec {
                name: "hash",
                ty: "string",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "blake3 of the source bytes, first 16 hex chars",
            },
            F::Mtime => FacetSpec {
                name: "mtime",
                ty: "int",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "stat data",
            },
            F::Size => FacetSpec {
                name: "size",
                ty: "int",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "stat data",
            },
            F::Ops => FacetSpec {
                name: "ops",
                ty: "list",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "operations this node supports (`set`, `append`, `remove`, `exec`, `rollback`)",
            },
            F::Writable => FacetSpec {
                name: "writable",
                ty: "enum",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "`yes` · `elevated` · `managed:<owner>` · `readonly_store` · `protected` (SIP)",
            },
            F::ManagedBy => FacetSpec {
                name: "managed_by",
                ty: "string",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "`home-manager`, `brew`, `nix`, `apt`, `cfprefsd`, `systemd`, `sip` — when not the user",
            },
            F::Secret => FacetSpec {
                name: "secret",
                ty: "bool",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "value is a credential; masks the value, excludes it from index and audit (V56)",
            },
            F::Children => FacetSpec {
                name: "children",
                ty: "int",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "child count, when cheap; `@truncated` if capped (NFR11)",
            },
            F::Truncated => FacetSpec {
                name: "truncated",
                ty: "bool",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "a listing cap was hit (NFR11)",
            },
            F::Epoch => FacetSpec {
                name: "epoch",
                ty: "int",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "epoch at which the node was materialised",
            },
            F::Stale => FacetSpec {
                name: "stale",
                ty: "bool",
                group: FacetGroup::Table,
                section: "§7.4",
                meaning: "the index or cache behind this node is behind the disk",
            },
            F::Schedule => FacetSpec {
                name: "schedule",
                ty: "list",
                group: FacetGroup::Job,
                section: "§7.4, R23",
                meaning: "job nodes only: the cron schedule in six fields",
            },
            F::LastRun => FacetSpec {
                name: "last_run",
                ty: "int",
                group: FacetGroup::Job,
                section: "§7.4, R23",
                meaning: "job nodes only: when the job last ran",
            },
            F::NextRun => FacetSpec {
                name: "next_run",
                ty: "int",
                group: FacetGroup::Job,
                section: "§7.4, R23",
                meaning: "job nodes only: when the job runs next",
            },
            F::Status => FacetSpec {
                name: "status",
                ty: "enum",
                group: FacetGroup::Job,
                section: "§7.4, R23, R1",
                meaning: "a job's status; on a domain, `absent` when no provider exists",
            },
            F::LastResult => FacetSpec {
                name: "last_result",
                ty: "Value",
                group: FacetGroup::Job,
                section: "§7.4, R23",
                meaning: "job nodes only: the last result",
            },
            F::Manager => FacetSpec {
                name: "manager",
                ty: "string",
                group: FacetGroup::Extra,
                section: "§7.4",
                meaning: "owning package manager",
            },
            F::Adapter => FacetSpec {
                name: "adapter",
                ty: "string",
                group: FacetGroup::Extra,
                section: "§7.4",
                meaning: "format id",
            },
            F::Semantic => FacetSpec {
                name: "semantic",
                ty: "bool",
                group: FacetGroup::Extra,
                section: "§7.4",
                meaning: "vector present",
            },
            F::SemanticScope => FacetSpec {
                name: "semantic_scope",
                ty: "string",
                group: FacetGroup::Extra,
                section: "§7.4",
                meaning: "what the vector covers",
            },
            F::CorpusFetchedAt => FacetSpec {
                name: "corpus_fetched_at",
                ty: "int",
                group: FacetGroup::Extra,
                section: "§7.4",
                meaning: "when the package description corpus was fetched",
            },
            F::StaleAfter => FacetSpec {
                name: "stale_after",
                ty: "int",
                group: FacetGroup::Extra,
                section: "§7.4",
                meaning: "env nodes: the freshness horizon",
            },
            F::Ephemeral => FacetSpec {
                name: "ephemeral",
                ty: "bool",
                group: FacetGroup::Extra,
                section: "§7.4, R29",
                meaning: "the node is ephemeral",
            },
            F::Layer => FacetSpec {
                name: "layer",
                ty: "enum",
                group: FacetGroup::Section,
                section: "§7.8",
                meaning: "the winning layer",
            },
            F::Layers => FacetSpec {
                name: "layers",
                ty: "list",
                group: FacetGroup::Section,
                section: "§7.8",
                meaning: "ordered layers `[{layer, source, value, shadowed}]`",
            },
            F::Shadowed => FacetSpec {
                name: "shadowed",
                ty: "bool",
                group: FacetGroup::Section,
                section: "§7.8",
                meaning: "a layer that lost",
            },
            F::DerivedConf => FacetSpec {
                name: "derived_conf",
                ty: "bool",
                group: FacetGroup::Section,
                section: "§7.8",
                meaning: "a derived conflict flag",
            },
            F::Allowed => FacetSpec {
                name: "allowed",
                ty: "list",
                group: FacetGroup::Section,
                section: "§7.8",
                meaning: "the set a `declaration` confers",
            },
            F::Component => FacetSpec {
                name: "component",
                ty: "string",
                group: FacetGroup::Section,
                section: "§7.9",
                meaning: "the component a node belongs to",
            },
            F::ComponentSrc => FacetSpec {
                name: "component_src",
                ty: "string",
                group: FacetGroup::Section,
                section: "§7.9",
                meaning: "where the component membership came from",
            },
            F::Coverage => FacetSpec {
                name: "coverage",
                ty: "list",
                group: FacetGroup::Section,
                section: "§7.9",
                meaning: "component surface coverage",
            },
            F::Incomplete => FacetSpec {
                name: "incomplete",
                ty: "bool",
                group: FacetGroup::Section,
                section: "§7.9",
                meaning: "a component surface is incomplete",
            },
            F::Scope => FacetSpec {
                name: "scope",
                ty: "enum",
                group: FacetGroup::Section,
                section: "§7.10",
                meaning: "the scope of a ctx entry",
            },
            F::By => FacetSpec {
                name: "by",
                ty: "string",
                group: FacetGroup::Section,
                section: "§7.10",
                meaning: "who set a ctx entry",
            },
            F::Recent => FacetSpec {
                name: "recent",
                ty: "list",
                group: FacetGroup::Section,
                section: "§7.10",
                meaning: "recent history for a ctx entry",
            },
            F::Switches => FacetSpec {
                name: "switches",
                ty: "list",
                group: FacetGroup::Section,
                section: "§8.6",
                meaning: "a call's switches",
            },
            F::SwitchesOrigin => FacetSpec {
                name: "switches_origin",
                ty: "enum",
                group: FacetGroup::Section,
                section: "§8.6",
                meaning: "where the switches came from",
            },
            F::SwitchesConf => FacetSpec {
                name: "switches_conf",
                ty: "string",
                group: FacetGroup::Section,
                section: "§8.6",
                meaning: "switch schema confidence",
            },
            F::Positional => FacetSpec {
                name: "positional",
                ty: "list",
                group: FacetGroup::Section,
                section: "§8.6",
                meaning: "a call's positional arguments",
            },
            F::Help => FacetSpec {
                name: "help",
                ty: "string",
                group: FacetGroup::Section,
                section: "§8.6",
                meaning: "help text",
            },
            F::Libs => FacetSpec {
                name: "libs",
                ty: "list",
                group: FacetGroup::Section,
                section: "§7.12",
                meaning: "linked libraries",
            },
            F::Support => FacetSpec {
                name: "support",
                ty: "bool",
                group: FacetGroup::Section,
                section: "§I.4",
                meaning: "a node on an untested platform",
            },
            F::Text => FacetSpec {
                name: "text",
                ty: "string",
                group: FacetGroup::Section,
                section: "§15.1",
                meaning: "an intent's sentence as typed (§15.1)",
            },
            F::Actors => FacetSpec {
                name: "actors",
                ty: "list",
                group: FacetGroup::Section,
                section: "§15.1",
                meaning: "who asked for the intent (§15.1)",
            },
            F::Goal => FacetSpec {
                name: "goal",
                ty: "enum",
                group: FacetGroup::Section,
                section: "§15.1",
                meaning: "the parsed goal of an intent (§15.1)",
            },
            F::Objects => FacetSpec {
                name: "objects",
                ty: "map",
                group: FacetGroup::Section,
                section: "§15.1",
                meaning: "the parsed objects of an intent (§15.1)",
            },
            F::Constraints => FacetSpec {
                name: "constraints",
                ty: "map",
                group: FacetGroup::Section,
                section: "§15.1",
                meaning: "the parsed constraints of an intent (§15.1)",
            },
            F::Success => FacetSpec {
                name: "success",
                ty: "list",
                group: FacetGroup::Section,
                section: "§15.1",
                meaning: "the postconditions of an intent (§15.1)",
            },
            F::Plan => FacetSpec {
                name: "plan",
                ty: "map",
                group: FacetGroup::Section,
                section: "§15.1",
                meaning: "the compiled plan of an intent (§15.1)",
            },
            F::State => FacetSpec {
                name: "state",
                ty: "enum",
                group: FacetGroup::Section,
                section: "§15.1",
                meaning: "the transaction state of an intent (§15.1)",
            },
            F::Report => FacetSpec {
                name: "report",
                ty: "string",
                group: FacetGroup::Section,
                section: "§15.1",
                meaning: "the report line of an intent (§15.1)",
            },
            F::Confidence => FacetSpec {
                name: "confidence",
                ty: "float",
                group: FacetGroup::Section,
                section: "§15.1",
                meaning: "the parse confidence of an intent (§15.1)",
            },
            F::Chain => FacetSpec {
                name: "chain",
                ty: "list",
                group: FacetGroup::Section,
                section: "§10.2–§10.3",
                meaning: "the plane chain of an env variable as `{plane, value, state, source}` rows",
            },
            F::Doc => FacetSpec {
                name: "doc",
                ty: "string",
                group: FacetGroup::Section,
                section: "§10.3, §10.5",
                meaning: "the documentation line of an env variable (its discovery card when one exists)",
            },
            F::Values => FacetSpec {
                name: "values",
                ty: "list",
                group: FacetGroup::Section,
                section: "§10.3, §10.5",
                meaning: "the admitted values of an env variable from its discovery card",
            },
            F::Capabilities => FacetSpec {
                name: "capabilities",
                ty: "list",
                group: FacetGroup::Section,
                section: "§11.1, §11.3",
                meaning: "a toolchain's capabilities, each with its providers (R123)",
            },
            F::Providers => FacetSpec {
                name: "providers",
                ty: "list",
                group: FacetGroup::Section,
                section: "§11.3",
                meaning: "the providers of a capability, or of every capability of a toolchain (R123)",
            },
            F::Started => FacetSpec {
                name: "started",
                ty: "string",
                group: FacetGroup::Section,
                section: "§22.1",
                meaning: "when the session opened (RFC 3339)",
            },
            F::Ended => FacetSpec {
                name: "ended",
                ty: "string",
                group: FacetGroup::Section,
                section: "§22.1",
                meaning: "when the session closed (RFC 3339; null while open)",
            },
            F::Cwd => FacetSpec {
                name: "cwd",
                ty: "string",
                group: FacetGroup::Section,
                section: "§22.1",
                meaning: "the session's working directory at open",
            },
            F::Project => FacetSpec {
                name: "project",
                ty: "string",
                group: FacetGroup::Section,
                section: "§22.1",
                meaning: "the project root the session belongs to (null when none)",
            },
            F::Steps => FacetSpec {
                name: "steps",
                ty: "int",
                group: FacetGroup::Section,
                section: "§22.1",
                meaning: "the number of steps recorded in the session",
            },
            F::Tags => FacetSpec {
                name: "tags",
                ty: "list",
                group: FacetGroup::Section,
                section: "§22.1",
                meaning: "the session's tags",
            },
            F::Topics => FacetSpec {
                name: "topics",
                ty: "list",
                group: FacetGroup::Section,
                section: "§22.1",
                meaning: "the session's topics",
            },
            F::Outcome => FacetSpec {
                name: "outcome",
                ty: "string",
                group: FacetGroup::Section,
                section: "§22.1",
                meaning: "the session's outcome once closed (null while open)",
            },
            F::Path => FacetSpec {
                name: "path",
                ty: "string",
                group: FacetGroup::Section,
                section: "§22.1, §22.7",
                meaning: "the session's journal file path",
            },
        }
    }

    /// The bare name without `@` (`value`, `desc_origin`, …).
    pub const fn name(self) -> &'static str {
        self.spec().name
    }

    /// Parse a bare facet name (with or without a leading `@`).
    pub fn from_name(name: &str) -> Option<Facet> {
        let bare = name.strip_prefix('@').unwrap_or(name);
        Facet::ALL.iter().copied().find(|f| f.name() == bare)
    }

    /// The kinds this facet applies to, when §7.4 restricts it; `None` means any kind.
    ///
    /// The job facets are the only restriction the section states ("job nodes only", R23).
    pub const fn applicable_kinds(self) -> Option<&'static [CellKind]> {
        match self {
            Facet::Schedule | Facet::LastRun | Facet::NextRun | Facet::LastResult => {
                Some(&[CellKind::Job])
            }
            _ => None,
        }
    }

    /// Whether this facet applies to a node of `kind`.
    pub const fn applies_to(self, kind: CellKind) -> bool {
        match self.applicable_kinds() {
            None => true,
            Some(kinds) => {
                let mut i = 0;
                while i < kinds.len() {
                    if kinds[i] as u8 == kind as u8 {
                        return true;
                    }
                    i += 1;
                }
                false
            }
        }
    }

    /// Facet names within edit distance ≤ 2 of `name`, nearest first — hints for `E_NO_FACET`.
    pub fn nearby_names(name: &str) -> Vec<&'static str> {
        let bare = name.strip_prefix('@').unwrap_or(name);
        let mut hits: Vec<(usize, &'static str)> = Facet::ALL
            .iter()
            .map(|f| (edit_distance(bare, f.name()), f.name()))
            .filter(|(distance, _)| *distance <= 2)
            .collect();
        hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
        hits.into_iter().map(|(_, n)| n).collect()
    }
}

impl std::fmt::Display for Facet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "@{}", self.name())
    }
}

/// Classic Levenshtein distance over characters (small inputs only: facet names).
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Why a facet reads `null` (R10). Never a fabricated value: the reason is explicit text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct NullReason {
    /// The sentence `@desc` carries when no authored description exists.
    pub why: String,
}

impl NullReason {
    /// A reason with explicit text.
    pub fn new(why: impl Into<String>) -> Self {
        Self { why: why.into() }
    }

    /// The facet does not apply to this kind of node.
    pub fn not_applicable(kind: CellKind) -> Self {
        Self::new(format!("not applicable to kind `{}`", kind.as_str()))
    }

    /// The facet was not computed (the producer says what it would take).
    pub fn not_computed(what: &str) -> Self {
        Self::new(format!("not computed: {what}"))
    }

    /// The facet cannot be computed here, for the given reason.
    pub fn unavailable(why: &str) -> Self {
        Self::new(format!("unavailable: {why}"))
    }

    /// A facet restricted to another kind (e.g. a job facet on a file node) reads null and says
    /// which kinds it does apply to (R10, via [`Facet::applicable_kinds`]).
    pub fn not_applicable_to_facet(facet: Facet, kind: CellKind) -> Self {
        match facet.applicable_kinds() {
            Some(kinds) => {
                let names: Vec<&str> = kinds.iter().map(|k| k.as_str()).collect();
                Self::new(format!(
                    "@{} does not apply to kind `{}` (applies to: {})",
                    facet.name(),
                    kind.as_str(),
                    names.join(", ")
                ))
            }
            None => Self::new(format!(
                "@{} does not apply to kind `{}`",
                facet.name(),
                kind.as_str()
            )),
        }
    }
}

/// One facet's entry in a [`FacetMap`]: a value, or `null` with a reason (R10).
#[derive(Debug, Clone, PartialEq)]
pub enum FacetEntry {
    /// The facet has a value.
    Value(DataValue),
    /// The facet cannot be computed — reads `null`, with the reason kept (R10).
    Null(NullReason),
}

impl FacetEntry {
    /// Whether the entry is `null` (a [`FacetEntry::Null`]).
    pub fn is_null(&self) -> bool {
        matches!(self, FacetEntry::Null(_))
    }

    /// The value, when the entry is not null.
    pub fn value(&self) -> Option<&DataValue> {
        match self {
            FacetEntry::Value(v) => Some(v),
            FacetEntry::Null(_) => None,
        }
    }

    /// The reason the facet is null, when it is null.
    pub fn why(&self) -> Option<&str> {
        match self {
            FacetEntry::Value(_) => None,
            FacetEntry::Null(reason) => Some(reason.why.as_str()),
        }
    }

    /// The value or `DataValue::Null` — what a JSON reader sees.
    pub fn value_or_null(&self) -> DataValue {
        match self {
            FacetEntry::Value(v) => v.clone(),
            FacetEntry::Null(_) => DataValue::Null,
        }
    }
}

impl Serialize for FacetEntry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            FacetEntry::Value(v) => v.serialize(serializer),
            FacetEntry::Null(_) => serializer.serialize_unit(),
        }
    }
}

/// A sparse facet map: computed on demand, cached per epoch (§7.1 `FacetMap`), keyed by
/// [`Facet`]. A missing entry means "not computed and not asked"; an entry is either a value or
/// `null` with a reason (R10).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FacetMap {
    entries: BTreeMap<Facet, FacetEntry>,
}

impl FacetMap {
    /// An empty map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set a facet to a value; returns the previous entry.
    pub fn set(&mut self, facet: Facet, value: DataValue) -> Option<FacetEntry> {
        self.entries.insert(facet, FacetEntry::Value(value))
    }

    /// Record a facet as `null` with a reason (R10); returns the previous entry.
    ///
    /// This only records the entry — [`crate::cell::Cell::set_null_facet`] is the cell-level
    /// form that also mirrors the reason into `@desc` when no authored description exists.
    pub fn set_null(&mut self, facet: Facet, reason: NullReason) -> Option<FacetEntry> {
        self.entries.insert(facet, FacetEntry::Null(reason))
    }

    /// Get an entry.
    pub fn get(&self, facet: Facet) -> Option<&FacetEntry> {
        self.entries.get(&facet)
    }

    /// Get a value; `None` when the facet is absent or `null`.
    pub fn value(&self, facet: Facet) -> Option<&DataValue> {
        self.entries.get(&facet).and_then(FacetEntry::value)
    }

    /// Whether the facet is present and `null`.
    pub fn is_null(&self, facet: Facet) -> bool {
        self.entries.get(&facet).is_some_and(FacetEntry::is_null)
    }

    /// Whether the facet has a value.
    pub fn has_value(&self, facet: Facet) -> bool {
        self.value(facet).is_some()
    }

    /// Why the facet is `null`, when it is.
    pub fn null_why(&self, facet: Facet) -> Option<&str> {
        self.entries.get(&facet).and_then(FacetEntry::why)
    }

    /// Remove a facet; returns the previous entry.
    pub fn remove(&mut self, facet: Facet) -> Option<FacetEntry> {
        self.entries.remove(&facet)
    }

    /// Number of entries (values and nulls alike).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterate `(facet, entry)` in `Facet` order.
    pub fn iter(&self) -> impl Iterator<Item = (Facet, &FacetEntry)> {
        self.entries.iter().map(|(k, v)| (*k, v))
    }

    /// The `@desc` text a reader sees: the authored/generated description when present, else
    /// the first null reason recorded (R10: a facet that reads null is explained through
    /// `@desc`).
    pub fn desc_text(&self) -> Option<String> {
        if let Some(text) = self.value(Facet::Desc).and_then(DataValue::as_str) {
            return Some(text.to_string());
        }
        let reasons: Vec<&str> = self.entries.values().filter_map(FacetEntry::why).collect();
        if reasons.is_empty() {
            None
        } else {
            Some(reasons.join("; "))
        }
    }
}

impl Serialize for FacetMap {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_map(Some(self.entries.len()))?;
        for (facet, entry) in &self.entries {
            out.serialize_entry(facet.name(), entry)?;
        }
        out.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The §7.4 table rows, the job facets and the extras named below the table — the canonical
    /// set a completeness test must find every member of.
    const SPEC_7_4: &[&str] = &[
        // table rows (§7.4)
        "value",
        "type",
        "desc",
        "desc_origin",
        "prev",
        "history",
        "source",
        "tier",
        "kind",
        "ext",
        "hash",
        "mtime",
        "size",
        "ops",
        "writable",
        "managed_by",
        "secret",
        "children",
        "truncated",
        "epoch",
        "stale",
        // job facets (R23)
        "schedule",
        "last_run",
        "next_run",
        "status",
        "last_result",
        // extras named below the table
        "manager",
        "adapter",
        "semantic",
        "semantic_scope",
        "corpus_fetched_at",
        "stale_after",
        "ephemeral",
    ];

    /// The v0.2 additions §7.4 lists as normative in the sections named.
    const SPEC_7_4_V02: &[&str] = &[
        "layer",
        "layers",
        "shadowed",
        "derived_conf",
        "allowed",
        "component",
        "component_src",
        "coverage",
        "incomplete",
        "scope",
        "by",
        "recent",
        "switches",
        "switches_origin",
        "switches_conf",
        "positional",
        "help",
        "libs",
        "support",
        "text",
        "actors",
        "goal",
        "objects",
        "constraints",
        "success",
        "plan",
        "state",
        "report",
        "confidence",
    ];

    /// The section facets later than §7.4, each documented in its own section rather than a
    /// §7.4 row: the env chain/doc/values facets (§10.2–§10.3, §10.5) and the toolchain
    /// capabilities/providers facets (§11.1, §11.3).
    const SECTION_FACETS: &[&str] = &[
        "chain",
        "doc",
        "values",
        "capabilities",
        "providers",
        "started",
        "ended",
        "cwd",
        "project",
        "steps",
        "tags",
        "topics",
        "outcome",
        "path",
    ];

    #[test]
    fn facet_set_is_complete_against_7_4() {
        for name in SPEC_7_4.iter().chain(SPEC_7_4_V02.iter()) {
            assert!(
                Facet::from_name(name).is_some(),
                "facet `{name}` of §7.4 is missing from Facet::ALL"
            );
        }
        // Every facet in ALL is documented by exactly one of the §7.4 lists or is a named
        // section facet (SECTION_FACETS) — an unnamed facet fails here.
        for facet in Facet::ALL {
            let name = facet.name();
            let listed = SPEC_7_4.contains(&name)
                || SPEC_7_4_V02.contains(&name)
                || SECTION_FACETS.contains(&name);
            assert!(
                listed,
                "facet `{name}` is in Facet::ALL but in none of SPEC_7_4, SPEC_7_4_V02 or SECTION_FACETS"
            );
        }
        for name in SECTION_FACETS {
            let facet = Facet::from_name(name)
                .unwrap_or_else(|| panic!("section facet `{name}` is not in Facet::ALL"));
            let spec = facet.spec();
            assert_eq!(
                spec.group,
                FacetGroup::Section,
                "`{name}` must be a section facet"
            );
            assert!(!spec.section.is_empty(), "`{name}` has no section");
            assert!(
                !SPEC_7_4.contains(name) && !SPEC_7_4_V02.contains(name),
                "`{name}` is a §7.4 facet, not a section facet"
            );
        }
        // Every facet in ALL has a non-empty spec — nothing in ALL is an empty placeholder.
        for facet in Facet::ALL {
            let spec = facet.spec();
            assert_eq!(spec.name, facet.name());
            assert!(!spec.name.is_empty());
            assert!(!spec.ty.is_empty(), "{} has no type", spec.name);
            assert!(!spec.meaning.is_empty(), "{} has no meaning", spec.name);
            assert!(!spec.section.is_empty(), "{} has no section", spec.name);
        }
    }

    #[test]
    fn facet_names_are_unique_and_round_trip() {
        let mut seen = std::collections::BTreeSet::new();
        for facet in Facet::ALL {
            let name = facet.name();
            assert!(seen.insert(name), "duplicate facet name `{name}`");
            assert_eq!(Facet::from_name(name), Some(*facet));
            assert_eq!(Facet::from_name(&format!("@{name}")), Some(*facet));
            assert_eq!(facet.to_string(), format!("@{name}"));
        }
        assert_eq!(seen.len(), Facet::ALL.len());
        assert_eq!(
            Facet::ALL.len(),
            SPEC_7_4.len() + SPEC_7_4_V02.len() + SECTION_FACETS.len(),
            "Facet::ALL must be exactly the §7.4 lists plus the named section facets"
        );
        assert_eq!(Facet::from_name("nope"), None);
        assert_eq!(Facet::from_name("@"), None);
    }

    #[test]
    fn table_and_job_groups_are_what_the_spec_says() {
        for name in [
            "value",
            "type",
            "desc",
            "desc_origin",
            "prev",
            "history",
            "source",
            "tier",
            "kind",
            "ext",
            "hash",
            "mtime",
            "size",
            "ops",
            "writable",
            "managed_by",
            "secret",
            "children",
            "truncated",
            "epoch",
            "stale",
        ] {
            let facet = Facet::from_name(name).expect("facet");
            assert_eq!(facet.spec().group, FacetGroup::Table, "{name}");
        }
        for name in ["schedule", "last_run", "next_run", "status", "last_result"] {
            let facet = Facet::from_name(name).expect("facet");
            assert_eq!(facet.spec().group, FacetGroup::Job, "{name}");
        }
        assert_eq!(Facet::Epoch.spec().ty, "int");
        assert_eq!(Facet::Secret.spec().ty, "bool");
        assert_eq!(Facet::Hash.spec().ty, "string");
    }

    #[test]
    fn job_facets_apply_only_to_job_nodes() {
        assert_eq!(
            Facet::NextRun.applicable_kinds(),
            Some(&[CellKind::Job][..])
        );
        assert!(Facet::NextRun.applies_to(CellKind::Job));
        assert!(!Facet::NextRun.applies_to(CellKind::File));
        assert!(!Facet::LastRun.applies_to(CellKind::Env));
        assert!(!Facet::Schedule.applies_to(CellKind::Directory));
        assert!(!Facet::LastResult.applies_to(CellKind::Routine));
        assert_eq!(Facet::Size.applicable_kinds(), None);
        assert!(Facet::Size.applies_to(CellKind::File));
        assert!(Facet::Size.applies_to(CellKind::Job));
    }

    #[test]
    fn nearby_names_finds_near_misses() {
        let near = Facet::nearby_names("manged_by");
        assert_eq!(near.first().copied(), Some("managed_by"));
        assert!(Facet::nearby_names("size").contains(&"size"));
        assert!(Facet::nearby_names("zzzzzzzzzzzzzzzz").is_empty());
    }

    #[test]
    fn edit_distance_basics() {
        assert_eq!(edit_distance("", ""), 0);
        assert_eq!(edit_distance("abc", "abc"), 0);
        assert_eq!(edit_distance("abc", "abd"), 1);
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("", "abc"), 3);
    }

    #[test]
    fn null_with_reason_keeps_the_why_and_reads_null() {
        let mut facets = FacetMap::new();
        assert!(facets.is_empty());
        facets.set(Facet::Size, DataValue::Int(10));
        facets.set_null(
            Facet::Hash,
            NullReason::not_computed("hash on request only"),
        );

        assert!(facets.is_null(Facet::Hash));
        assert!(!facets.is_null(Facet::Size));
        assert_eq!(facets.value(Facet::Hash), None);
        assert_eq!(
            facets.get(Facet::Hash),
            Some(&FacetEntry::Null(NullReason::new(
                "not computed: hash on request only"
            )))
        );
        assert_eq!(
            facets.null_why(Facet::Hash),
            Some("not computed: hash on request only")
        );
        assert_eq!(facets.null_why(Facet::Size), None);
        assert_eq!(
            facets.get(Facet::Size).expect("size").value_or_null(),
            DataValue::Int(10)
        );
        assert_eq!(
            facets.get(Facet::Hash).expect("hash").value_or_null(),
            DataValue::Null
        );
        assert_eq!(facets.value(Facet::Size), Some(&DataValue::Int(10)));
        assert!(facets.has_value(Facet::Size));
        assert!(!facets.has_value(Facet::Hash));
        assert_eq!(facets.len(), 2);
    }

    #[test]
    fn null_reason_constructors_say_something_payload_free() {
        assert_eq!(
            NullReason::not_applicable(CellKind::Env).why,
            "not applicable to kind `env`"
        );
        assert_eq!(
            NullReason::not_computed("no stat yet").why,
            "not computed: no stat yet"
        );
        assert_eq!(
            NullReason::unavailable("no provider").why,
            "unavailable: no provider"
        );
        let r = NullReason::not_applicable_to_facet(Facet::NextRun, CellKind::File);
        assert!(r.why.contains("@next_run"), "{}", r.why);
        assert!(r.why.contains("file"), "{}", r.why);
        assert!(r.why.contains("job"), "{}", r.why);
        let r = NullReason::not_applicable_to_facet(Facet::Size, CellKind::Env);
        assert_eq!(r.why, "@size does not apply to kind `env`");
    }

    #[test]
    fn null_entry_serialises_as_json_null_and_value_as_the_value() {
        let mut facets = FacetMap::new();
        facets.set(Facet::Size, DataValue::Int(10));
        facets.set_null(Facet::Hash, NullReason::not_computed("lazy"));
        let json = serde_json::to_value(&facets).expect("json");
        assert_eq!(json["size"], serde_json::json!(10));
        assert_eq!(json["hash"], serde_json::json!(null));
        assert!(
            json.get("mtime").is_none(),
            "absent facets are not serialised"
        );
    }

    #[test]
    fn desc_text_describes_nulls_when_no_authored_desc_exists() {
        let mut facets = FacetMap::new();
        assert_eq!(facets.desc_text(), None);
        facets.set_null(Facet::Hash, NullReason::not_computed("lazy"));
        facets.set_null(Facet::Hash, NullReason::not_computed("lazy"));
        facets.set_null(Facet::Mtime, NullReason::unavailable("no stat"));
        assert_eq!(
            facets.desc_text().as_deref(),
            Some("not computed: lazy; unavailable: no stat")
        );
        facets.set(Facet::Desc, DataValue::Str("the PATH variable".into()));
        assert_eq!(facets.desc_text().as_deref(), Some("the PATH variable"));
    }

    #[test]
    fn set_replaces_null_and_null_replaces_set() {
        let mut facets = FacetMap::new();
        facets.set_null(Facet::Size, NullReason::not_computed("lazy"));
        facets.set(Facet::Size, DataValue::Int(5));
        assert!(!facets.is_null(Facet::Size));
        assert_eq!(facets.value(Facet::Size), Some(&DataValue::Int(5)));
        let old = facets.set_null(Facet::Size, NullReason::not_computed("again"));
        assert_eq!(old.expect("previous").value(), Some(&DataValue::Int(5)));
        let removed = facets.remove(Facet::Size);
        assert!(removed.is_some());
        assert_eq!(facets.get(Facet::Size), None);
    }

    #[test]
    fn facet_serde_uses_the_bare_name() {
        let json = serde_json::to_string(&Facet::DescOrigin).expect("json");
        assert_eq!(json, "\"desc_origin\"");
        let back: Facet = serde_json::from_str("\"desc_origin\"").expect("parse");
        assert_eq!(back, Facet::DescOrigin);
    }
}
