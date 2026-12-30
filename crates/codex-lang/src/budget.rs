//! `EvalBudget` and its meter (INV11): step, recursion-depth, heap and optional wall-clock
//! deadline limits. Exceeding any limit returns `E_BUDGET` as an error value; the evaluator
//! never panics, hangs or allocates without charging the meter first.

use std::time::Instant;

use crate::value::{EvalError, EvalErrorCode};

/// Default maximum evaluation steps.
pub const DEFAULT_MAX_STEPS: u64 = 10_000_000;
/// Default maximum call/recursion depth (64: keeps debug-build stack frames well within a
/// 2 MiB test-thread stack; recorded in ORD-112 RESULT).
pub const DEFAULT_MAX_DEPTH: usize = 64;
/// Default maximum estimated heap bytes (32 MiB).
pub const DEFAULT_MAX_HEAP_BYTES: usize = 32 * 1024 * 1024;
/// Deadline check interval in steps (checked every N steps).
pub const DEADLINE_CHECK_INTERVAL: u64 = 256;
/// Approximate per-binding environment frame cost charged to the heap budget.
pub(crate) const ENV_BINDING_BYTES: usize = 64;

/// Limits for one evaluation. `deadline = None` is fully deterministic.
#[derive(Debug, Clone, Copy)]
pub struct EvalBudget {
    /// Maximum steps (calls, loop iterations, expression evaluations).
    pub max_steps: u64,
    /// Maximum call/recursion depth.
    pub max_depth: usize,
    /// Maximum estimated heap bytes charged to allocations (cumulative allocation budget).
    pub max_heap_bytes: usize,
    /// Optional wall-clock deadline; checked every [`DEADLINE_CHECK_INTERVAL`] steps.
    pub deadline: Option<Instant>,
}

impl Default for EvalBudget {
    fn default() -> Self {
        Self {
            max_steps: DEFAULT_MAX_STEPS,
            max_depth: DEFAULT_MAX_DEPTH,
            max_heap_bytes: DEFAULT_MAX_HEAP_BYTES,
            deadline: None,
        }
    }
}

impl EvalBudget {
    /// The documented defaults: 10,000,000 steps, depth 128, 32 MiB heap, no deadline.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the step cap.
    pub fn with_max_steps(mut self, max_steps: u64) -> Self {
        self.max_steps = max_steps;
        self
    }

    /// Set the depth cap.
    pub fn with_max_depth(mut self, max_depth: usize) -> Self {
        self.max_depth = max_depth;
        self
    }

    /// Set the heap cap.
    pub fn with_max_heap_bytes(mut self, max_heap_bytes: usize) -> Self {
        self.max_heap_bytes = max_heap_bytes;
        self
    }

    /// Set a wall-clock deadline.
    pub fn with_deadline(mut self, deadline: Instant) -> Self {
        self.deadline = Some(deadline);
        self
    }
}

/// The running counters for an [`EvalBudget`].
///
/// Heap accounting is **cumulative** (every estimated allocation is charged and never
/// refunded): this is deterministic, bounds total allocation work, and catches a leak-like
/// growth bomb even when the old value is dropped on the next statement. The accounting table
/// is documented in the crate docs / ORD-112 RESULT.
#[derive(Debug)]
pub struct BudgetMeter {
    budget: EvalBudget,
    steps: u64,
    heap_used: usize,
    depth: usize,
}

impl BudgetMeter {
    /// Start a meter with the given limits.
    pub fn new(budget: EvalBudget) -> Self {
        Self {
            budget,
            steps: 0,
            heap_used: 0,
            depth: 0,
        }
    }

    /// The configured limits.
    pub fn budget(&self) -> &EvalBudget {
        &self.budget
    }

    /// Steps consumed so far.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Estimated heap bytes charged so far.
    pub fn heap_used(&self) -> usize {
        self.heap_used
    }

    /// Current call/recursion depth.
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// Charge one step; also checks the deadline every
    /// [`DEADLINE_CHECK_INTERVAL`] steps (INV11).
    pub fn step(&mut self) -> Result<(), EvalError> {
        self.steps = self.steps.saturating_add(1);
        if self.steps > self.budget.max_steps {
            return Err(EvalError::new(
                EvalErrorCode::Budget,
                format!(
                    "budget exhausted: steps limit {} reached",
                    self.budget.max_steps
                ),
            ));
        }
        if self.steps.is_multiple_of(DEADLINE_CHECK_INTERVAL)
            && let Some(deadline) = self.budget.deadline
            && Instant::now() >= deadline
        {
            return Err(EvalError::new(
                EvalErrorCode::Budget,
                format!(
                    "budget exhausted: deadline exceeded after {} steps",
                    self.steps
                ),
            ));
        }
        Ok(())
    }

    /// Charge an estimated allocation before it is made (checked arithmetic).
    pub fn charge_heap(&mut self, bytes: usize) -> Result<(), EvalError> {
        let Some(total) = self.heap_used.checked_add(bytes) else {
            return Err(EvalError::new(
                EvalErrorCode::Budget,
                "budget exhausted: heap accounting overflow",
            ));
        };
        if total > self.budget.max_heap_bytes {
            return Err(EvalError::new(
                EvalErrorCode::Budget,
                format!(
                    "budget exhausted: heap limit {} bytes exceeded (after {} bytes)",
                    self.budget.max_heap_bytes, total
                ),
            ));
        }
        self.heap_used = total;
        Ok(())
    }

    /// Enter a call frame; `E_BUDGET` when the depth cap would be exceeded.
    pub fn enter_call(&mut self) -> Result<(), EvalError> {
        if self.depth >= self.budget.max_depth {
            return Err(EvalError::new(
                EvalErrorCode::Budget,
                format!(
                    "budget exhausted: recursion depth limit {} reached",
                    self.budget.max_depth
                ),
            ));
        }
        self.depth += 1;
        Ok(())
    }

    /// Leave a call frame.
    pub fn leave_call(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
}
