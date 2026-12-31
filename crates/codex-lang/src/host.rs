//! T115 host boundary: the evaluator stays pure; external commands and redirect file I/O go
//! through the [`Host`] trait. The CLI implements it with `std::process::Command` (argv only,
//! never a shell) and the write-gate refusals; tests use a fake host.

use codex_proto::DataValue;

use crate::ast::AssignOp;
use crate::value::EvalError;

/// The typed value of a derived switch (§8.6 `@switches`; ORD-136).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchType {
    /// A boolean flag.
    Bool,
    /// An integer.
    Int,
    /// A filesystem path.
    Path,
    /// A glob pattern.
    Glob,
    /// A regular expression.
    Regex,
    /// A closed set of literal alternatives.
    Enum {
        /// The allowed values.
        values: Vec<String>,
    },
    /// The untyped fallback.
    Any,
}

impl SwitchType {
    /// The type name shown in `E_TYPE` wording (`Glob`, `Enum{a|b}`, …).
    pub fn label(&self) -> String {
        match self {
            SwitchType::Bool => "Bool".to_string(),
            SwitchType::Int => "Int".to_string(),
            SwitchType::Path => "Path".to_string(),
            SwitchType::Glob => "Glob".to_string(),
            SwitchType::Regex => "Regex".to_string(),
            SwitchType::Enum { values } => format!("Enum{{{}}}", values.join("|")),
            SwitchType::Any => "Any".to_string(),
        }
    }
}

/// One switch in a binary's derived `@switches` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchSpec {
    /// The long spelling (`--glob`, or `-x` for short-only records).
    pub long: String,
    /// The short spelling (`-g`).
    pub short: Option<String>,
    /// Whether the switch consumes a value.
    pub takes_value: bool,
    /// The expected value type.
    pub value_type: SwitchType,
    /// The captured metavar.
    pub metavar: Option<String>,
    /// The one-line help text.
    pub help: String,
    /// Whether a `--[no-]name` form exists.
    pub negatable: bool,
}

impl SwitchSpec {
    /// The spelling used in `E_TYPE`/`E_VALIDATION` messages.
    pub fn display_name(&self) -> String {
        self.long.trim_start_matches('-').to_string()
    }
}

/// The derived switch table for one binary.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SwitchTable {
    /// The binary name.
    pub bin: String,
    /// The switches.
    pub switches: Vec<SwitchSpec>,
}

impl SwitchTable {
    /// Look up a named argument by long name (leading dashes and `_` normalized).
    pub fn lookup(&self, name: &str) -> Option<&SwitchSpec> {
        let wanted = normalize_switch_name(name);
        self.switches
            .iter()
            .find(|spec| normalize_switch_name(&spec.long) == wanted)
    }
}

fn normalize_switch_name(name: &str) -> String {
    name.trim().trim_start_matches('-').replace('_', "-")
}

/// A call to one of the §8 / §15 intent verbs (`intent.plan`, `intent.run`, `intent.verify`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentCall {
    /// The verb (`plan`, `run`, `verify`).
    pub verb: String,
    /// Its argument: the sentence (`plan`) or the intent id (`run`, `verify`).
    pub arg: String,
}

/// The reply of an intent verb: the JSON text of the intent record (the plan / run cell).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentReply {
    /// Whether the verb succeeded.
    pub ok: bool,
    /// The JSON text (the record: `id`, `state`, `plan`, `outcome`, …).
    pub json: String,
}

/// What a completed `set` write did (T116). Every variant is `null` as the statement's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteOutcome {
    /// A commit was recorded.
    Committed,
    /// The plan was a no-op (`INV1`: nothing to write).
    Unchanged,
    /// `codex run --dry-run`: the plan was printed and nothing was written.
    DryRun,
}

/// What an external command returned. `status` is the exit code (0 = success; a signal is
/// mapped by the host to `128 + signal`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalOutput {
    /// Exit status: 0 success; non-zero failure; `128 + signal` for a signal.
    pub status: i32,
    /// Captured stdout bytes (the host enforces its stdout cap).
    pub stdout: Vec<u8>,
    /// Captured stderr bytes (the host keeps its capped tail).
    pub stderr: Vec<u8>,
}

/// The host boundary for T115.
///
/// `run_external` runs an already-tokenised argv vector; it must never invoke a shell, split
/// arguments, or expand globs. `stdin` is `None` for a closed stdin (a piped line stream is
/// `Some(bytes)`). The two redirect methods are defaulted to a clean refusal so a minimal fake
/// host only has to implement `run_external`; the CLI host overrides them (with dry-run
/// planning and the write gate's containment refusals).
pub trait Host {
    /// Run `bin` with `argv`, optionally feeding `stdin` bytes.
    fn run_external(
        &mut self,
        bin: &str,
        argv: &[String],
        stdin: Option<&[u8]>,
    ) -> Result<ExternalOutput, EvalError>;

    /// The derived switch table for `bin`, when one is known (`@switches`; T136). The
    /// evaluator asks for this before spawning a call with named arguments; `None` keeps the
    /// pre-T136 named-argument refusal and leaves positional calls unchanged.
    fn switch_table(&self, _bin: &str) -> Option<SwitchTable> {
        None
    }

    /// Read a `<` stdin redirect target.
    fn read_redirect(&mut self, path: &str) -> Result<Vec<u8>, EvalError> {
        let _ = path;
        Err(EvalError::new(
            crate::value::EvalErrorCode::Validation,
            "redirects are not supported by this host",
        ))
    }

    /// Apply a `>`/`>>` stdout redirect target.
    fn write_redirect(&mut self, path: &str, append: bool, bytes: &[u8]) -> Result<(), EvalError> {
        let _ = (path, append, bytes);
        Err(EvalError::new(
            crate::value::EvalErrorCode::Validation,
            "redirects are not supported by this host",
        ))
    }

    /// Apply a language `set <addr> (=|+=|-=) value` through the write gate (T116).
    ///
    /// The evaluator has already evaluated the value and converted it to a `DataValue`.
    /// Defaults to `E_VALIDATION` so pure/fake hosts that only test external commands keep
    /// compiling without implementing writes.
    fn write_cell(
        &mut self,
        addr: &str,
        op: AssignOp,
        value: &DataValue,
    ) -> Result<WriteOutcome, EvalError> {
        let _ = (addr, op, value);
        Err(EvalError::new(
            crate::value::EvalErrorCode::Validation,
            "writes are not available in this host",
        ))
    }

    /// Whether the host grants writes (`T170`: `intent.run` runs behind the write grant — a
    /// read-only host refuses it). Default: no grant.
    fn write_grant(&self) -> bool {
        false
    }

    /// Read a graph cell through the host (T184): `Ok(Some(value))` is the cell's value,
    /// `Ok(None)` a typed absence (no cell at that path), `Err` a refused read. Defaults to
    /// `E_VALIDATION` so pure hosts keep compiling.
    fn read_cell(&mut self, path: &str) -> Result<Option<DataValue>, EvalError> {
        let _ = path;
        Err(EvalError::new(
            crate::value::EvalErrorCode::Validation,
            "graph reads are not available in this host",
        ))
    }

    /// Call one of the §8 intent verbs (`plan`, `run`, `verify`) — T170. Defaults to
    /// `E_VALIDATION` so hosts without the intent engine refuse cleanly.
    fn intent_call(&mut self, call: &IntentCall) -> Result<IntentReply, EvalError> {
        let _ = call;
        Err(EvalError::new(
            crate::value::EvalErrorCode::Validation,
            "intent verbs are not available in this host",
        ))
    }
}
