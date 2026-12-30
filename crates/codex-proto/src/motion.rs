//! §21.19 motion tokens: the closed duration table, cadence facts, easing and motion modes
//! (M7.0-DoR D7; ORD-140, corrected to §21.19 by ORD-141).
//!
//! The table is data, not scattered constants: [`MOTION_TOKENS`] holds the seven named durations
//! exactly as §21.19 prints them — `instant` 0 ms, `fast` 80 ms, `quick` 120 ms, `base` 200 ms,
//! `slow` 300 ms, `hold` 600 ms, and `tick` 100 ms (the spinner cadence, 10 Hz). There are no
//! separate rate token names: the percent refresh (4 Hz, 250 ms) and wait-estimate refresh (1 Hz,
//! 1000 ms) are cadence facts derived by [`percent_cadence_ms`] and [`wait_cadence_ms`]. Easing
//! is the same everywhere — ease-out on arrival ([`EASINGS`]).
//!
//! [`effective_tokens`] applies a [`MotionMode`]: `full` uses every token; `minimal` keeps only
//! spinner-grade motion (`tick`); `reduced` turns every animation into a state change
//! (`active = false`, every duration `0`, every `hz` cleared). Animations are deterministic on a
//! **virtual clock** in tests: [`virtual_time_ms`] maps a tick index to a reproducible offset
//! (zero under reduced motion), so a snapshot at tick *n* is reproducible and frames can be
//! compared before/after a transition without a wall-clock dependency.

/// §21.19 motion mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionMode {
    /// All motion is active.
    Full,
    /// Only spinner-grade motion (`tick`) stays active.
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

/// §21.19 easing names (closed set: the same everywhere — ease-out on arrival).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Easing {
    /// Decelerating motion (fast start, gentle settle); no bounce or elastic.
    EaseOut,
}

impl Easing {
    /// The canonical easing name (`ease-out`).
    pub fn name(self) -> &'static str {
        match self {
            Easing::EaseOut => "ease-out",
        }
    }
}

/// The closed easing table: `ease-out` everywhere on arrival (§21.19).
pub const EASINGS: [Easing; 1] = [Easing::EaseOut];

/// §21.19 percent-text refresh cadence in hertz (derived fact, not a token name).
pub const PERCENT_HZ: u32 = 4;
/// §21.19 wait-estimate refresh cadence in hertz (derived fact, not a token name).
pub const WAIT_HZ: u32 = 1;

/// Percent text refresh interval derived from [`PERCENT_HZ`]: 250 ms (4 Hz).
pub const fn percent_cadence_ms() -> u64 {
    1000 / PERCENT_HZ as u64
}

/// Wait-estimate refresh interval derived from [`WAIT_HZ`]: 1000 ms (1 Hz).
pub const fn wait_cadence_ms() -> u64 {
    1000 / WAIT_HZ as u64
}

/// One entry of the closed §21.19 motion token table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionToken {
    /// Plain token name: `instant`, `fast`, `quick`, `base`, `slow`, `hold`, `tick`.
    pub name: &'static str,
    /// Duration in milliseconds.
    pub ms: u64,
    /// Spinner cadence in hertz for the `tick` token (`None` for pure durations).
    pub hz: Option<u32>,
    /// Easing name associated with the token (ease-out everywhere).
    pub easing: Easing,
    /// Whether this token is spinner-grade motion (`tick`), the only motion kept by
    /// `motion = minimal` (§21.19).
    pub spinner: bool,
}

/// The closed §21.19 token table: seven durations, with `tick` carrying the 10 Hz spinner
/// cadence. Percent (4 Hz) and wait (1 Hz) are derived cadence facts, not token names.
pub const MOTION_TOKENS: [MotionToken; 7] = [
    MotionToken {
        name: "instant",
        ms: 0,
        hz: None,
        easing: Easing::EaseOut,
        spinner: false,
    },
    MotionToken {
        name: "fast",
        ms: 80,
        hz: None,
        easing: Easing::EaseOut,
        spinner: false,
    },
    MotionToken {
        name: "quick",
        ms: 120,
        hz: None,
        easing: Easing::EaseOut,
        spinner: false,
    },
    MotionToken {
        name: "base",
        ms: 200,
        hz: None,
        easing: Easing::EaseOut,
        spinner: false,
    },
    MotionToken {
        name: "slow",
        ms: 300,
        hz: None,
        easing: Easing::EaseOut,
        spinner: false,
    },
    MotionToken {
        name: "hold",
        ms: 600,
        hz: None,
        easing: Easing::EaseOut,
        spinner: false,
    },
    MotionToken {
        name: "tick",
        ms: 100,
        hz: Some(10),
        easing: Easing::EaseOut,
        spinner: true,
    },
];

/// Look up a raw token by its plain §21.19 name (`instant`, `fast`, `quick`, `base`, `slow`,
/// `hold`, `tick`).
pub fn token(name: &str) -> Option<MotionToken> {
    MOTION_TOKENS
        .iter()
        .copied()
        .find(|token| token.name == name)
}

/// A token after applying a [`MotionMode`] (`full`/`minimal`/`reduced`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveToken {
    /// Plain token name from [`MOTION_TOKENS`].
    pub name: &'static str,
    /// Effective duration in milliseconds (`0` when inactive or reduced).
    pub ms: u64,
    /// Effective spinner cadence in hertz (`None` when inactive, reduced, or a pure duration).
    pub hz: Option<u32>,
    /// Easing name associated with the token.
    pub easing: Easing,
    /// Whether the token produces animation in the selected mode.
    pub active: bool,
}

/// Project the closed token table for a motion mode.
///
/// - `full`: every token active with its table value.
/// - `minimal`: only [`MotionToken::spinner`] tokens (`tick`) active; all other tokens are
///   inactive with `ms = 0`, `hz = None`.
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
/// `reduced`), read from the `tick` token of [`effective_tokens`].
pub fn spinner_cadence_ms(mode: MotionMode) -> u64 {
    effective_tokens(mode)
        .into_iter()
        .find(|token| token.name == "tick" && token.active)
        .map(|token| token.ms)
        .unwrap_or(0)
}

/// The virtual-clock offset for snapshot tick `tick` under a mode: `tick * tick_ms` in
/// `full`/`minimal`, and always `0` under `reduced` (tests compare frames on this clock, never
/// on wall time; a snapshot at tick *n* is reproducible).
pub fn virtual_time_ms(tick: u64, mode: MotionMode) -> u64 {
    if mode == MotionMode::Reduced {
        0
    } else {
        tick.saturating_mul(spinner_cadence_ms(mode))
    }
}
