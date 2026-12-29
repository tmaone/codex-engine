//! `codex-proto` — values, cells, cell paths, facets, epochs and errors (§7.1, §7.2, §7.4, §9.2,
//! §17.3; M0-DoR D2, T2).
//!
//! The pure, I/O-free core types of the addressable core. Nothing here touches the filesystem,
//! spawns a process, or resolves a domain — `codex-graph` (T3) and `codex-cli` (T4) do that, and
//! this crate depends on no crate of ours (§29.1, protocol 20 §3.1).
//!
//! | Module | What it holds | Spec |
//! |---|---|---|
//! | [`value`] | `DataValue` (the serialisable half of the §7.1 split), `Map`, `Table`, units | §7.1, §7.11 |
//! | [`path`] | `CellPath`, `CellExpr`, `FacetRequest`, the §7.2 parser and canonical writer | §7.2, §8.2 |
//! | [`facet`] | `Facet` (the §7.4 set), `FacetEntry`, `FacetMap`, null-with-reason | §7.4, R10 |
//! | [`cell`] | `Cell`, `CellKind` (the in-process record) | §7.1, M0-DoR D2 |
//! | [`epoch`] | `Epoch`, `EpochClock` (a counter, not a clock) | §9.2 |
//! | [`error`] | `ErrorCode` (the `E_*` taxonomy), `ContractErrorClass`, `ErrorPayload`, `CodexError` | §17.3, §16.9 |
//! | [`envelope`] | `Envelope` (`ok/data/epoch/warnings` · `ok: false/error`) | §17.3 |
//! | [`span`] | byte `Span` with `line:col` | §17.3 |
//!
//! ## Minimal decisions (spec silent; recorded in ORD-002 `## RESULT`)
//! - `DataValue` is the §7.1 C87-21 name for the wire value; `EvalValue` (Opaque, Routine,
//!   Stream, Closure) is deferred to `codex-lang` (M1.5) — M0 has no evaluator.
//! - `Cell` is the M0-DoR D2 record (path, kind, value, facets); §7.1's `Node` liveness fields
//!   (`ValueSlot`, `NodeState`) land with the resolvers in T3.
//! - `Cell.kind` is `Option<CellKind>`: `None` is the node with no kind — an absent domain
//!   (R1: `@status = "absent"`, kind facet null with the reason) or an optional segment that
//!   matched nothing (§7.2 `?`). Added in T3 (ORD-003), the first producer of both.
//! - `Epoch` is the `u64` counter of M0-DoR D2 and §9.2 rule 1; the round-14 `{ t0, user }`
//!   generational pair is the daemon's wrapper and is not part of M0.
//! - The result envelope lives here (`envelope`), as §16.2 places `Contract<S>` in
//!   `codex-proto` and §17.3's payload is shared by every later crate.
//! - The `ErrorCode → ContractErrorClass` mapping and `is_retryable()` are total and documented
//!   in [`error`] because §17.3 requires them but publishes no table.
//! - M0's `E_UNKNOWN_DOMAIN`, `E_NOT_MOUNTED`, `E_NO_FACET` (M0-DoR D2) extend the §17.3 list.

#![deny(missing_docs)]

pub mod cell;
pub mod envelope;
pub mod epoch;
pub mod error;
pub mod facet;
pub mod path;
pub mod span;
pub mod value;

pub use cell::{Cell, CellKind};
pub use envelope::{Envelope, Failure, Success};
pub use epoch::{Epoch, EpochClock};
pub use error::{CodexError, ContractErrorClass, ErrorCode, ErrorPayload, NodeError, ParseError};
pub use facet::{Facet, FacetEntry, FacetGroup, FacetMap, FacetSpec, NullReason};
pub use path::{
    Action, ActionKind, CallArgs, CellExpr, CellPath, FacetRequest, FacetSel, FlagArg, Literal,
    Segment, SegmentKind, parse_expr, parse_facet_request, parse_path,
};
pub use span::Span;
pub use value::{
    Column, DataValue, Duration, Map, Percent, Range, Regex, Size, SizeBase, Table, TimeWindow,
};
