//! §21.19 motion tokens: the closed duration/cadence/easing table and its full/minimal/reduced
//! projection (M7.0-DoR D7; ORD-140).
//!
//! The table is data, not scattered constants: [`MOTION_TOKENS`] holds the named durations
//! (`motion.instant`, `motion.fast`, `motion.base`, `motion.slow`) and cadence tokens
//! (`rate.progress`, `rate.spinner`, `rate.wait`); [`EASINGS`] holds the closed easing names.
//! [`effective_tokens`] applies a [`MotionMode`]: `full` uses every token, `minimal` keeps only
//! spinner-grade motion (`rate.spinner`), and `reduced` disables animation (`active = false`,
//! every duration `0`, every `hz` cleared). The CLI daemon-segment renderer consumes this table
//! for `motion_active` and the spinner cadence.

/// §21.19 motion mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionMode {
    /// All progress and spinner motion is active.
    Full,
    /// Only spinner-grade motion (`rate.spinner`) stays active.
    Minimal,
    /// No animation: `active = false`, durations `0`.
    Reduced,
}

impl MotionMode {
    /// Parse `full`, `minimal` or `reduced` (case-insensitive, surrounding whitespace ignored).
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "full" => Some(MotionMode::Full),
            "minimal" => Some(MotionMode::Minimal),
            "reduced" => Some(MotionMode::Reduced),
            _ => None,
        }
    }

    /// The canonical token name (`full`, `minimal`, `reduced`).
    pub fn name(self) -> &'static str {
        match self {
            MotionMode::Full => "full",
            MotionMode::Minimal => "minimal",
            MotionMode::Reduced => "reduced",
        }
    }
}

/// §21.19 easing names (closed set).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Easing {
    /// Constant-rate motion.
    Linear,
    /// Decelerating motion (fast start, soft stop).
    EaseOut,
}

impl Easing {
    /// The canonical easing name (`linear`, `ease-out`).
    pub fn name(self) -> &'static str {
        match self {
            Easing::Linear => "linear",
            Easing::EaseOut => "ease-out",
        }
    }
}

/// The closed easing table: `linear`, `ease-out`.
pub const EASINGS: [Easing; 2] = [Easing::Linear, Easing::EaseOut];

/// One entry of the closed §21.19 motion token table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionToken {
    /// Plain token name, e.g. `motion.fast` or `rate.spinner`.
    pub name: &'static str,
    /// Duration or cadence interval in milliseconds.
    pub ms: u64,
    /// Cadence frequency in hertz for `rate.*` tokens (`None` for pure durations).
    pub hz: Option<u32>,
    /// Easing name associated with the token.
    pub easing: Easing,
    /// Whether this token is spinner-grade motion (`rate.spinner`), the only motion kept by
    /// `motion = minimal`.
    pub spinner: bool,
}

/// The closed §21.19 token table (durations + cadence; easings live in [`EASINGS`]).
///
/// Values (ORD-140): `motion.instant` 0 ms, `motion.fast` 120 ms, `motion.base` 200 ms,
/// `motion.slow` 320 ms; `rate.progress` 250 ms (4 Hz), `rate.spinner` 100 ms (10 Hz),
/// `rate.wait` 1000 ms (1 Hz).
pub const MOTION_TOKENS: [MotionToken; 7] = [
    MotionToken {
        name: "motion.instant",
        ms: 0,
        hz: None,
        easing: Easing::Linear,
        spinner: false,
    },
    MotionToken {
        name: "motion.fast",
        ms: 120,
        hz: None,
        easing: Easing::EaseOut,
        spinner: false,
    },
    MotionToken {
        name: "motion.base",
        ms: 200,
        hz: None,
        easing: Easing::EaseOut,
        spinner: false,
    },
    MotionToken {
        name: "motion.slow",
        ms: 320,
        hz: None,
        easing: Easing::EaseOut,
        spinner: false,
    },
    MotionToken {
        name: "rate.progress",
        ms: 250,
        hz: Some(4),
        easing: Easing::Linear,
        spinner: false,
    },
    MotionToken {
        name: "rate.spinner",
        ms: 100,
        hz: Some(10),
        easing: Easing::Linear,
        spinner: true,
    },
    MotionToken {
        name: "rate.wait",
        ms: 1000,
        hz: Some(1),
        easing: Easing::Linear,
        spinner: false,
    },
];

/// A token after applying a [`MotionMode`] (`full`/`minimal`/`reduced`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveToken {
    /// Plain token name from [`MOTION_TOKENS`].
    pub name: &'static str,
    /// Effective interval in milliseconds (`0` when inactive or reduced).
    pub ms: u64,
    /// Effective cadence in hertz (`None` when inactive, reduced, or a pure duration).
    pub hz: Option<u32>,
    /// Easing name associated with the token.
    pub easing: Easing,
    /// Whether the token produces animation in the selected mode.
    pub active: bool,
}

/// Project the closed token table for a motion mode.
///
/// - `full`: every token active with its table value.
/// - `minimal`: only [`MotionToken::spinner`] tokens active; all other tokens are inactive with
///   `ms = 0`, `hz = None`.
/// - `reduced`: no animation — every token inactive, `ms = 0`, `hz = None`.
pub fn effective_tokens(mode: MotionMode) -> Vec<EffectiveToken> {
    MOTION_TOKENS
        .iter()
        .map(|token| match mode {
            MotionMode::Full => EffectiveToken {
                name: token.name,
                ms: token.ms,
                hz: token.hz,
                easing: token.easing,
                active: true,
            },
            MotionMode::Minimal if token.spinner => EffectiveToken {
                name: token.name,
                ms: token.ms,
                hz: token.hz,
                easing: token.easing,
                active: true,
            },
            MotionMode::Minimal | MotionMode::Reduced => EffectiveToken {
                name: token.name,
                ms: 0,
                hz: None,
                easing: token.easing,
                active: false,
            },
        })
        .collect()
}

/// The active spinner cadence in milliseconds for a mode (`100` in `full`/`minimal`, `0` in
/// `reduced`), read from the `rate.spinner` token of [`effective_tokens`].
pub fn spinner_cadence_ms(mode: MotionMode) -> u64 {
    effective_tokens(mode)
        .into_iter()
        .find(|token| token.name == "rate.spinner" && token.active)
        .map(|token| token.ms)
        .unwrap_or(0)
}
