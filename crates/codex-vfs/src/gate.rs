//! The `codex set` write path for the graph source (2-R100 §13.2; ORD-192 / T196).
//!
//! A write to a graph value file is **the same write `codex set` performs**: the address is
//! resolved ([`crate::addr`]), the value is parsed as a §7.2 literal ([`crate::literal`]), the
//! gate plans it ([`codex_write::plan_write`] — §24.8 refusals, W1–W7) and the commit lands
//! ([`codex_write::commit_plan`] — the lock, the snapshot, the epoch, the history line whose
//! agent carries the mount's audit tag, one re-plan on the §9.4 `E_CONFLICT`). Nothing here
//! writes a file directly and nothing skips the gate.
//!
//! Error mapping to the POSIX edge: an address that is not a `codex set` address is
//! [`VfsError::ReadOnly`] (`EROFS`, a read-only cell); a value that does not parse is
//! [`VfsError::Invalid`] (`EINVAL`); a gate refusal (`E_GRANT_DENIED`, `E_NOT_WRITABLE`,
//! `E_MANAGED`, `E_FORBIDDEN`, `E_NEEDS_ELEVATION`, `E_SAFETY…`) is
//! [`VfsError::PermissionDenied`] (`EACCES`); the rest is [`VfsError::Io`].

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use codex_proto::{CodexError, DataValue, ErrorCode};
use codex_write::{
    CommitOptions, CommitOutcome, Op, PlanOptions, StateDir, WriteTarget, commit_plan, plan_write,
};

use crate::VfsError;
use crate::addr::{AddressEnv, resolve};
use crate::literal::parse_value;

/// What a gate write needs besides the address and the value.
#[derive(Debug, Clone)]
pub struct SetOptions {
    /// The state directory of the commit history (`<state>/history`, `<state>/snapshots`).
    pub state_dir: PathBuf,
    /// The agent recorded in the history line (the mount's audit tag).
    pub agent: String,
}

/// The outcome of one `codex set` through the gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetOutcome {
    /// The commit landed: the file, the epoch and the blake3 hashes before and after.
    Committed {
        /// The file the gate wrote.
        file: PathBuf,
        /// The new epoch.
        epoch: u64,
        /// `blake3` of the old bytes (16 hex chars).
        old_hash: String,
        /// `blake3` of the new bytes (16 hex chars).
        new_hash: String,
    },
    /// The value already was the cell's value: nothing was written.
    Unchanged {
        /// The file that was not touched.
        file: PathBuf,
        /// Its current epoch.
        epoch: u64,
    },
}

fn hex16(hash: &[u8; 32]) -> String {
    hash.iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()[..16]
        .to_string()
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// Whether a `codex set` address names a cell at all (used to decide `EROFS` vs the gate's own
/// error for a graph cell).
pub fn is_set_address(address: &str) -> bool {
    resolve(address, &AddressEnv::from_env()).is_ok()
}

fn map_gate_error(error: CodexError) -> VfsError {
    match error.code() {
        ErrorCode::Parse => VfsError::Invalid(error.to_string()),
        ErrorCode::Validation | ErrorCode::Type | ErrorCode::ArgType => {
            VfsError::Invalid(error.to_string())
        }
        ErrorCode::NotFound => VfsError::NotFound,
        ErrorCode::GrantDenied
        | ErrorCode::NotWritable
        | ErrorCode::Managed
        | ErrorCode::Forbidden
        | ErrorCode::NeedsElevation
        | ErrorCode::SecretMasked
        | ErrorCode::NotAllowed
        | ErrorCode::UnsafePath
        | ErrorCode::DirNotWritable
        | ErrorCode::TccDenied
        | ErrorCode::NeedsConfirm => VfsError::PermissionDenied(error.to_string()),
        ErrorCode::UnsupportedFormat | ErrorCode::Unsupported => {
            VfsError::Unsupported(error.to_string())
        }
        _ => VfsError::Io(error.to_string()),
    }
}

/// One `codex set <address> = <literal>` through the write gate (§24.2–§24.5).
pub fn set_cell(
    address: &str,
    literal: &str,
    options: &SetOptions,
) -> Result<SetOutcome, VfsError> {
    let env = AddressEnv::from_env();
    set_cell_with_env(address, literal, options, &env)
}

/// [`set_cell`] against an explicit address environment (the graph source carries one when the
/// caller supplies it; the CLI uses the process environment).
pub fn set_cell_with_env(
    address: &str,
    literal: &str,
    options: &SetOptions,
    env: &AddressEnv,
) -> Result<SetOutcome, VfsError> {
    let resolved = resolve(address, env).map_err(|_| {
        // not a `codex set` address: the cell is a read-only view (`EROFS`)
        VfsError::ReadOnly
    })?;
    let value: DataValue =
        parse_value(literal).map_err(|error| VfsError::Invalid(error.to_string()))?;
    let target = WriteTarget::new(&resolved.file, resolved.cell.clone());
    let plan_options = PlanOptions::new(&resolved.root);
    let state =
        StateDir::at(&options.state_dir).map_err(|error| VfsError::Io(error.to_string()))?;
    let commit_options = CommitOptions::new(state, options.agent.clone(), now_millis());
    let mut replanned = false;
    loop {
        let plan = plan_write(&target, Op::Set, &value, &plan_options).map_err(map_gate_error)?;
        match commit_plan(&plan, &commit_options) {
            Ok(CommitOutcome::Committed(record)) => {
                return Ok(SetOutcome::Committed {
                    file: record.file.clone(),
                    epoch: record.epoch,
                    old_hash: hex16(&record.old_hash),
                    new_hash: hex16(&record.new_hash),
                });
            }
            Ok(CommitOutcome::Unchanged) => {
                return Ok(SetOutcome::Unchanged {
                    file: plan.file.clone(),
                    epoch: 0,
                });
            }
            Err(error)
                if error.code() == ErrorCode::Conflict
                    && !replanned
                    && !error
                        .to_payload()
                        .message
                        .starts_with("overwritten_by_other") =>
            {
                replanned = true;
            }
            Err(error) => return Err(map_gate_error(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_graph_cell_is_not_a_set_address() {
        assert!(!is_set_address("env.PATH"));
        assert!(!is_set_address("sys.nix"));
        assert!(is_set_address("shell.fish.config.PATH"));
        assert!(is_set_address("config.\"~/.config/fish/config.fish\".PATH"));
    }
}
