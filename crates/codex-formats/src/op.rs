//! The §24.1 write operations.

use std::fmt;

/// A write operation on one cell (§24.1 table).
///
/// | Op | source form | effect |
/// |---|---|---|
/// | [`Op::Set`] | `set path = value` | replace the value; create a missing member where the format's create rule applies |
/// | [`Op::SetAppend`] | `set path += value` | append to a list, or add a key to an object |
/// | [`Op::SetRemove`] | `set path -= value` | remove from a list, or delete a key from an object |
/// | [`Op::Rollback`] | `rollback path` | re-apply the previous value |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    /// `set path = value` — replace the value at the target.
    Set,
    /// `set path += value` — append to a list, or add a key to an object.
    SetAppend,
    /// `set path -= value` — remove from a list, or delete a key from an object.
    SetRemove,
    /// `rollback path` — re-apply the previous value. The adapter plans it as a `Set`; the
    /// history lookup and the `E_CONFLICT` check belong to `codex-write` (T106).
    Rollback,
}

impl Op {
    /// The operator as written in §24.1's table.
    pub const fn symbol(self) -> &'static str {
        match self {
            Op::Set => "=",
            Op::SetAppend => "+=",
            Op::SetRemove => "-=",
            Op::Rollback => "rollback",
        }
    }

    /// A stable identifier for logs and records.
    pub const fn as_str(self) -> &'static str {
        match self {
            Op::Set => "set",
            Op::SetAppend => "set_append",
            Op::SetRemove => "set_remove",
            Op::Rollback => "rollback",
        }
    }
}

impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.symbol())
    }
}
