//! T115 host boundary: the evaluator stays pure; external commands and redirect file I/O go
//! through the [`Host`] trait. The CLI implements it with `std::process::Command` (argv only,
//! never a shell) and the write-gate refusals; tests use a fake host.

use codex_proto::DataValue;

use crate::ast::AssignOp;
use crate::value::EvalError;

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
}
