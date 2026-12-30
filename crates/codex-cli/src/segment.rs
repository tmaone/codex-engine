//! The §21.7.2 daemon segment renderer — a pure function with no TUI dependency (ORD-138).
//!
//! Input is the calling client's own state (`own`), the available column width and the motion
//! mode (§21.19); output is `{priority, glyph, text, motion_active}` for the top-bar centre:
//!
//! | Priority | State | Glyph | Full text |
//! |---|---|---|---|
//! | 1 | awaiting confirm | `◇` | `awaiting confirm` |
//! | 2 | our foreground job | `◆` | `<label> ▸ ch <channel> · <pct>% · <elapsed>` |
//! | 3 | our background job | `◐` | `<label> <pct>% · <jobs> jobs` |
//! | 4 | acquiring (ours) | `↓` | `<label> <step>/<total>` |
//! | 5 | queued behind others | `⧗` | `queued <position> · ~<eta>s` / `queued (<position> other) · ~<eta>s` |
//! | 6 | serving other clients | `◦` | `busy (shared queue)` (never counts for others) |
//! | 7 | idle | `●` | (none — glyph only) |
//!
//! Width rule (recorded): `cols < 70` drops the segment text (`text = ""`, glyph kept for the
//! bottom-bar rule and `motion_active = false`); `70 <= cols < 100` collapses to the glyph plus a
//! percentage where the state has one (`38%`, `42%`), glyph only otherwise; `cols >= 100` shows
//! the full text. Motion: `full` animates priorities 2–5 (progress/spinner per the §21.19 token
//! table: `base` 200 ms for state change/progress, `tick` 100 ms for the spinner),
//! `minimal` keeps only the spinner-grade priority-5 glyph, `reduced` has `motion_active = false`
//! everywhere, durations 0 and the static glyph. Snapshots are deterministic (virtual clock in
//! tests; see `codex_proto::motion::virtual_time_ms`).

use codex_proto::motion::{MotionMode, effective_tokens, spinner_cadence_ms};
use codex_proto::{CodexError, ErrorCode, ErrorPayload};
use serde_json::{Map, Value, json};

/// The calling client's own daemon state (§21.7.2 priority ladder).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SegmentOwn {
    /// Blocked on the user (confirmation or auth): priority 1, `◇`.
    AwaitingConfirm,
    /// Our foreground job: priority 2, `◆`.
    Foreground {
        label: String,
        channel: String,
        pct: u32,
        elapsed: String,
    },
    /// Our background job: priority 3, `◐`.
    Background { label: String, pct: u32, jobs: u32 },
    /// Acquiring an asset/tool (ours): priority 4, `↓`.
    Acquiring {
        label: String,
        step: u32,
        total: u32,
    },
    /// Queued behind other load: priority 5, `⧗`.
    Queued {
        position: u32,
        eta_s: u32,
        others_only: bool,
    },
    /// The daemon is serving other clients: priority 6, `◦`, no counts (NFR15).
    ServingOthers,
    /// Nothing of ours is in flight: priority 7, `●`.
    Idle,
}

/// §21.19 motion mode for the segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SegmentMotion {
    Full,
    Minimal,
    Reduced,
}

impl SegmentMotion {
    /// Parse `full|minimal|reduced`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "full" => Some(SegmentMotion::Full),
            "minimal" => Some(SegmentMotion::Minimal),
            "reduced" => Some(SegmentMotion::Reduced),
            _ => None,
        }
    }

    /// Map the renderer mode onto the shared §21.19 motion-token mode.
    pub(crate) fn token_mode(self) -> MotionMode {
        match self {
            SegmentMotion::Full => MotionMode::Full,
            SegmentMotion::Minimal => MotionMode::Minimal,
            SegmentMotion::Reduced => MotionMode::Reduced,
        }
    }
}

/// The typed segment input for this client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SegmentInput {
    pub own: SegmentOwn,
    pub cols: u16,
    pub motion: SegmentMotion,
}

/// The rendered daemon segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SegmentOutput {
    pub priority: u8,
    pub glyph: &'static str,
    pub text: String,
    pub motion_active: bool,
    /// Effective spinner cadence in ms from the §21.19 `tick` token (`100` full/minimal, `0`
    /// reduced); internal timing, not part of the four-key JSON snapshot.
    pub cadence_ms: u64,
    /// Effective state-change duration in ms (`base` = 200 full; `instant`/0 minimal/reduced);
    /// internal timing, not serialized.
    pub transition_ms: u64,
}

impl SegmentOutput {
    /// The JSON form required by `codex daemon segment --json`.
    pub(crate) fn to_json(&self) -> Value {
        json!({
            "priority": self.priority,
            "glyph": self.glyph,
            "text": self.text,
            "motion_active": self.motion_active,
        })
    }

    /// The display string (`glyph` plus `text`, or just the glyph when the text is empty).
    pub(crate) fn display(&self) -> String {
        if self.text.is_empty() {
            self.glyph.to_string()
        } else {
            format!("{} {}", self.glyph, self.text)
        }
    }
}

/// Render the daemon segment from the typed input (pure; no I/O).
pub(crate) fn render(input: &SegmentInput) -> SegmentOutput {
    let (priority, glyph, full_text, pct) = match &input.own {
        SegmentOwn::AwaitingConfirm => (1, "◇", "awaiting confirm".to_string(), None),
        SegmentOwn::Foreground {
            label,
            channel,
            pct,
            elapsed,
        } => (
            2,
            "◆",
            format!("{label} ▸ ch {channel} · {pct}% · {elapsed}"),
            Some(*pct),
        ),
        SegmentOwn::Background { label, pct, jobs } => {
            let noun = if *jobs == 1 { "job" } else { "jobs" };
            (
                3,
                "◐",
                format!("{label} {pct}% · {jobs} {noun}"),
                Some(*pct),
            )
        }
        SegmentOwn::Acquiring { label, step, total } => {
            (4, "↓", format!("{label} {step}/{total}"), None)
        }
        SegmentOwn::Queued {
            position,
            eta_s,
            others_only,
        } => {
            let text = if *others_only {
                format!("queued ({position} other) · ~{eta_s}s")
            } else {
                format!("queued {position} · ~{eta_s}s")
            };
            (5, "⧗", text, None)
        }
        SegmentOwn::ServingOthers => (6, "◦", "busy (shared queue)".to_string(), None),
        SegmentOwn::Idle => (7, "●", String::new(), None),
    };

    let text = if input.cols < 70 {
        String::new()
    } else if input.cols < 100 {
        pct.map(|pct| format!("{pct}%")).unwrap_or_default()
    } else {
        full_text
    };
    let mode = input.motion.token_mode();
    let tokens = effective_tokens(mode);
    let tick = tokens.iter().find(|token| token.name == "tick");
    let base = tokens.iter().find(|token| token.name == "base");
    let instant = tokens.iter().find(|token| token.name == "instant");
    let motion_active = if input.cols < 70 {
        false
    } else {
        match priority {
            // Priority 5 (queued) animates with the §21.19 `tick` spinner; priorities 2–4 use the
            // `base` state-change duration; reduced mode clears every token's `active`/`ms`.
            5 => tick.is_some_and(|token| token.active && token.ms > 0),
            2..=4 => base.is_some_and(|token| token.active && token.ms > 0),
            _ => false,
        }
    };
    let transition_ms = if base.is_some_and(|token| token.active && token.ms > 0) {
        base.map(|token| token.ms).unwrap_or(0)
    } else {
        instant
            .filter(|token| token.active)
            .map(|token| token.ms)
            .unwrap_or(0)
    };
    SegmentOutput {
        priority,
        glyph,
        text,
        motion_active,
        cadence_ms: spinner_cadence_ms(mode),
        transition_ms,
    }
}

/// Parse a `--state <json>` segment input. The accepted forms are the externally tagged
/// `{"own":{"foreground":{"label":…}}}`, the internally tagged
/// `{"own":{"kind":"foreground",…}}`, and the flat `{"own":"foreground","label":…}`; `cols`
/// defaults to 120 and `motion` to `full`.
pub(crate) fn parse_input(value: &Value) -> Result<SegmentInput, CodexError> {
    let object = value
        .as_object()
        .ok_or_else(|| validation("segment input must be a JSON object"))?;
    let cols = object
        .get("cols")
        .and_then(Value::as_u64)
        .map(|cols| cols.min(u16::MAX as u64) as u16)
        .unwrap_or(120);
    let motion = match object.get("motion").and_then(Value::as_str) {
        Some(text) => SegmentMotion::parse(text)
            .ok_or_else(|| validation(format!("unknown motion mode `{text}`")))?,
        None => SegmentMotion::Full,
    };
    let own_value = object
        .get("own")
        .cloned()
        .unwrap_or_else(|| Value::String("idle".to_string()));
    let own = parse_own(&own_value, object)?;
    Ok(SegmentInput { own, cols, motion })
}

fn parse_own(value: &Value, root: &Map<String, Value>) -> Result<SegmentOwn, CodexError> {
    if let Some(name) = value.as_str() {
        return parse_variant(name, root);
    }
    let Some(object) = value.as_object() else {
        return Err(validation("`own` must be a string or an object"));
    };
    for name in [
        "awaiting_confirm",
        "foreground",
        "background",
        "acquiring",
        "queued",
        "serving_others",
        "idle",
    ] {
        if let Some(inner) = object.get(name) {
            if let Some(inner_object) = inner.as_object() {
                let mut merged = root.clone();
                for (key, value) in inner_object {
                    merged.insert(key.clone(), value.clone());
                }
                return parse_variant(name, &merged);
            }
            return parse_variant(name, object);
        }
    }
    for key in ["kind", "type", "state", "variant"] {
        if let Some(name) = object.get(key).and_then(Value::as_str) {
            let mut merged = root.clone();
            for (k, v) in object {
                merged.insert(k.clone(), v.clone());
            }
            return parse_variant(name, &merged);
        }
    }
    Err(validation(
        "`own` object must name a variant (awaiting_confirm, foreground, background, acquiring, queued, serving_others, idle)",
    ))
}

fn parse_variant(name: &str, object: &Map<String, Value>) -> Result<SegmentOwn, CodexError> {
    let normalized = name.trim().to_ascii_lowercase().replace(['-', ' '], "_");
    match normalized.as_str() {
        "awaiting_confirm" => Ok(SegmentOwn::AwaitingConfirm),
        "serving_others" | "servingother" => Ok(SegmentOwn::ServingOthers),
        "idle" => Ok(SegmentOwn::Idle),
        "foreground" => {
            let label = string_field(object, "label").unwrap_or_else(|| "job".to_string());
            let channel = field_as_string(object, "channel").unwrap_or_else(|| "0".to_string());
            let pct = u32_field(object, "pct").unwrap_or(0);
            let elapsed = elapsed_field(object).unwrap_or_else(|| "0s".to_string());
            Ok(SegmentOwn::Foreground {
                label,
                channel,
                pct,
                elapsed,
            })
        }
        "background" => {
            let label = string_field(object, "label").unwrap_or_else(|| "job".to_string());
            let pct = u32_field(object, "pct").unwrap_or(0);
            let jobs = u32_field(object, "jobs").unwrap_or(1);
            Ok(SegmentOwn::Background { label, pct, jobs })
        }
        "acquiring" => {
            let label = string_field(object, "label").unwrap_or_else(|| "acquiring".to_string());
            let step = u32_field(object, "step").unwrap_or(0);
            let total = u32_field(object, "total").unwrap_or(0);
            Ok(SegmentOwn::Acquiring { label, step, total })
        }
        "queued" => {
            let position = u32_field(object, "position").unwrap_or(0);
            let eta_s = u32_field(object, "eta_s")
                .or_else(|| u32_field(object, "eta"))
                .unwrap_or(0);
            let others_only = object
                .get("others_only")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            Ok(SegmentOwn::Queued {
                position,
                eta_s,
                others_only,
            })
        }
        other => Err(validation(format!("unknown segment state `{other}`"))),
    }
}

fn string_field(object: &Map<String, Value>, key: &str) -> Option<String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

fn field_as_string(object: &Map<String, Value>, key: &str) -> Option<String> {
    let value = object.get(key)?;
    if let Some(text) = value.as_str() {
        Some(text.to_string())
    } else {
        value.as_u64().map(|number| number.to_string())
    }
}

fn u32_field(object: &Map<String, Value>, key: &str) -> Option<u32> {
    object
        .get(key)
        .and_then(|value| {
            value
                .as_u64()
                .or_else(|| value.as_str().and_then(|text| text.parse::<u64>().ok()))
        })
        .map(|value| value.min(u32::MAX as u64) as u32)
}

fn elapsed_field(object: &Map<String, Value>) -> Option<String> {
    let value = object.get("elapsed").or_else(|| object.get("elapsed_s"))?;
    if let Some(number) = value.as_u64() {
        return Some(format!("{number}s"));
    }
    let text = value.as_str()?.trim();
    if text.is_empty() {
        return None;
    }
    if text.ends_with('s') {
        Some(text.to_string())
    } else if text.chars().all(|ch| ch.is_ascii_digit()) {
        Some(format!("{text}s"))
    } else {
        Some(text.to_string())
    }
}

fn validation(message: impl Into<String>) -> CodexError {
    CodexError::Coded(ErrorPayload::new(ErrorCode::Validation, message))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(own: SegmentOwn, cols: u16, motion: SegmentMotion) -> SegmentInput {
        SegmentInput { own, cols, motion }
    }

    #[test]
    fn seven_priorities_and_formats() {
        let cases = [
            (SegmentOwn::AwaitingConfirm, 1, "◇", "awaiting confirm"),
            (
                SegmentOwn::Foreground {
                    label: "build".to_string(),
                    channel: "3".to_string(),
                    pct: 38,
                    elapsed: "12s".to_string(),
                },
                2,
                "◆",
                "build ▸ ch 3 · 38% · 12s",
            ),
            (
                SegmentOwn::Background {
                    label: "index".to_string(),
                    pct: 42,
                    jobs: 2,
                },
                3,
                "◐",
                "index 42% · 2 jobs",
            ),
            (
                SegmentOwn::Acquiring {
                    label: "install mlr".to_string(),
                    step: 2,
                    total: 3,
                },
                4,
                "↓",
                "install mlr 2/3",
            ),
            (
                SegmentOwn::Queued {
                    position: 2,
                    eta_s: 6,
                    others_only: false,
                },
                5,
                "⧗",
                "queued 2 · ~6s",
            ),
            (SegmentOwn::ServingOthers, 6, "◦", "busy (shared queue)"),
            (SegmentOwn::Idle, 7, "●", ""),
        ];
        for (own, priority, glyph, text) in cases {
            let output = render(&input(own, 120, SegmentMotion::Full));
            assert_eq!(output.priority, priority);
            assert_eq!(output.glyph, glyph);
            assert_eq!(output.text, text);
        }
    }

    #[test]
    fn width_collapse_and_motion_rules() {
        let fg = SegmentOwn::Foreground {
            label: "build".to_string(),
            channel: "3".to_string(),
            pct: 38,
            elapsed: "12s".to_string(),
        };
        let full = render(&input(fg.clone(), 100, SegmentMotion::Full));
        assert_eq!(full.text, "build ▸ ch 3 · 38% · 12s");
        let collapsed = render(&input(fg.clone(), 99, SegmentMotion::Full));
        assert_eq!(collapsed.text, "38%");
        assert_eq!(collapsed.glyph, "◆");
        let edge = render(&input(fg.clone(), 70, SegmentMotion::Full));
        assert_eq!(edge.text, "38%");
        let dropped = render(&input(fg, 69, SegmentMotion::Full));
        assert_eq!(dropped.text, "");
        assert_eq!(dropped.glyph, "◆");
        assert!(!dropped.motion_active);

        let queued = SegmentOwn::Queued {
            position: 2,
            eta_s: 6,
            others_only: false,
        };
        assert!(render(&input(queued.clone(), 120, SegmentMotion::Full)).motion_active);
        assert!(render(&input(queued.clone(), 120, SegmentMotion::Minimal)).motion_active);
        assert!(!render(&input(queued.clone(), 120, SegmentMotion::Reduced)).motion_active);
        let bg = SegmentOwn::Background {
            label: "index".to_string(),
            pct: 42,
            jobs: 2,
        };
        assert!(render(&input(bg.clone(), 120, SegmentMotion::Full)).motion_active);
        assert!(!render(&input(bg, 120, SegmentMotion::Minimal)).motion_active);

        let full = render(&input(fg_full(), 120, SegmentMotion::Full));
        assert_eq!(full.cadence_ms, 100);
        assert_eq!(full.transition_ms, 200);
        let reduced = render(&input(fg_full(), 120, SegmentMotion::Reduced));
        assert_eq!(reduced.cadence_ms, 0);
        assert_eq!(reduced.transition_ms, 0);
    }

    fn fg_full() -> SegmentOwn {
        SegmentOwn::Foreground {
            label: "build".to_string(),
            channel: "3".to_string(),
            pct: 38,
            elapsed: "12s".to_string(),
        }
    }

    #[test]
    fn parser_accepts_tagged_and_flat_forms() {
        let tagged = serde_json::json!({
            "own": {"foreground": {"label": "build", "channel": 3, "pct": 38, "elapsed": "12s"}},
            "cols": 90,
            "motion": "minimal"
        });
        let parsed = parse_input(&tagged).expect("tagged");
        assert_eq!(parsed.cols, 90);
        assert_eq!(parsed.motion, SegmentMotion::Minimal);
        assert_eq!(
            parsed.own,
            SegmentOwn::Foreground {
                label: "build".to_string(),
                channel: "3".to_string(),
                pct: 38,
                elapsed: "12s".to_string(),
            }
        );
        let flat = serde_json::json!({
            "own": "queued",
            "position": 2,
            "eta_s": 6,
            "others_only": true
        });
        let parsed = parse_input(&flat).expect("flat");
        assert_eq!(
            parsed.own,
            SegmentOwn::Queued {
                position: 2,
                eta_s: 6,
                others_only: true
            }
        );
    }
}
