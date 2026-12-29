//! The graph epoch (§9.2 rule 1: a counter, not a clock).
//!
//! §9.2 rule 1 fixes the shape M0 needs: "Epoch is a counter, not a clock. `u64`, incremented on
//! every successful commit and every watcher-detected change. Nodes record the epoch they were
//! materialised at; a result set records the epoch it was computed in." M0 has no daemon and no
//! watcher (M0-DoR §2), so this module carries the counter and its monotonicity rules only.

use std::fmt;

use serde::{Deserialize, Serialize};

/// A graph epoch: a monotonically increasing `u64` counter (§9.2 rule 1, M0-DoR D2).
///
/// `Epoch` is the `u64` counter; the round-14 generational pair `{ t0, user }` (§9.2 C87-16,
/// NFR15 per-uid isolation) wraps this value in the daemon and is not part of M0.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Epoch(u64);

impl Epoch {
    /// The epoch before any commit: `0`.
    pub const ZERO: Epoch = Epoch(0);

    /// The epoch after which no successor exists.
    pub const MAX: Epoch = Epoch(u64::MAX);

    /// Wrap a raw counter value.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The raw counter value.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// The next epoch, or `None` when the counter is exhausted (`u64::MAX`).
    pub const fn successor(self) -> Option<Epoch> {
        match self.0.checked_add(1) {
            Some(next) => Some(Epoch(next)),
            None => None,
        }
    }
}

impl fmt::Display for Epoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A monotonic epoch holder for one state (one graph, one store).
///
/// `bump` advances strictly (until `u64::MAX`, where it saturates and `try_bump` reports
/// exhaustion); `observe` never moves the clock backwards, so an epoch read from a snapshot
/// or another holder can only raise the local counter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EpochClock {
    current: Epoch,
}

impl EpochClock {
    /// A clock at `Epoch::ZERO`.
    pub const fn new() -> Self {
        Self {
            current: Epoch::ZERO,
        }
    }

    /// A clock positioned at an existing epoch.
    pub const fn at(epoch: Epoch) -> Self {
        Self { current: epoch }
    }

    /// The current epoch.
    pub const fn current(&self) -> Epoch {
        self.current
    }

    /// Advance to the next epoch; saturates at `Epoch::MAX` (see `try_bump` for the exact
    /// outcome).
    pub fn bump(&mut self) -> Epoch {
        match self.current.successor() {
            Some(next) => {
                self.current = next;
                next
            }
            None => self.current,
        }
    }

    /// Advance to the next epoch, returning `None` when the counter is exhausted.
    pub fn try_bump(&mut self) -> Option<Epoch> {
        let next = self.current.successor()?;
        self.current = next;
        Some(next)
    }

    /// Raise the clock to at least `observed`; never moves backwards. Returns the resulting
    /// current epoch.
    pub fn observe(&mut self, observed: Epoch) -> Epoch {
        if observed > self.current {
            self.current = observed;
        }
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_and_display() {
        assert_eq!(Epoch::ZERO.get(), 0);
        assert_eq!(Epoch::default(), Epoch::ZERO);
        assert_eq!(Epoch::new(7).to_string(), "7");
    }

    #[test]
    fn ordering_is_numeric() {
        assert!(Epoch::new(1) < Epoch::new(2));
        assert!(Epoch::new(9) < Epoch::new(10));
    }

    #[test]
    fn successor_stops_at_max() {
        assert_eq!(Epoch::new(41).successor(), Some(Epoch::new(42)));
        assert_eq!(Epoch::MAX.successor(), None);
    }

    #[test]
    fn clock_bump_is_strictly_monotonic() {
        let mut clock = EpochClock::new();
        assert_eq!(clock.current(), Epoch::ZERO);
        let a = clock.bump();
        let b = clock.bump();
        let c = clock.bump();
        assert!(a < b && b < c, "epochs must increase: {a} < {b} < {c}");
        assert_eq!(a, Epoch::new(1));
        assert_eq!(c.get(), 3);
    }

    #[test]
    fn clock_observe_never_moves_backwards() {
        let mut clock = EpochClock::at(Epoch::new(10));
        assert_eq!(clock.observe(Epoch::new(4)), Epoch::new(10));
        assert_eq!(clock.observe(Epoch::new(10)), Epoch::new(10));
        assert_eq!(clock.observe(Epoch::new(11)), Epoch::new(11));
        assert_eq!(clock.bump(), Epoch::new(12));
    }

    #[test]
    fn clock_saturates_at_max() {
        let mut clock = EpochClock::at(Epoch::MAX);
        assert_eq!(clock.try_bump(), None);
        assert_eq!(clock.current(), Epoch::MAX);
        assert_eq!(clock.bump(), Epoch::MAX);
    }

    #[test]
    fn serde_is_transparent_u64() {
        let json = serde_json::to_string(&Epoch::new(5)).expect("serialise");
        assert_eq!(json, "5");
        let back: Epoch = serde_json::from_str("5").expect("deserialise");
        assert_eq!(back, Epoch::new(5));
    }
}
