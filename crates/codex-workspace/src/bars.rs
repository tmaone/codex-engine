//! The two bars (§21.7; D35): the segment registry, the default segment set, width rules and the
//! capped formatting. Segments are data (cell or call); values arrive as strings.

use std::collections::BTreeMap;

/// Which bar a segment lives on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarSlot {
    Top,
    Bottom,
}

/// The zone of a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Left,
    Center,
    Right,
}

/// A segment's refresh class (§21.7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshClass {
    Event,
    Ms100,
    S1,
    S5,
    S30,
    S60,
}

impl RefreshClass {
    /// The name used in records and tests.
    pub const fn name(self) -> &'static str {
        match self {
            RefreshClass::Event => "event",
            RefreshClass::Ms100 => "100ms",
            RefreshClass::S1 => "1s",
            RefreshClass::S5 => "5s",
            RefreshClass::S30 => "30s",
            RefreshClass::S60 => "60s",
        }
    }
}

/// A segment definition: where it lives, what it reads, how it is spelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentDef {
    /// The segment id (`state`, `dir`, `git`, …).
    pub id: &'static str,
    /// Which bar.
    pub bar: BarSlot,
    /// Which zone.
    pub zone: Zone,
    /// Higher survives longer when the bar is narrow.
    pub priority: u8,
    /// The graph source (a cell or a call).
    pub source: &'static str,
    /// The refresh class.
    pub refresh: RefreshClass,
    /// The text template (`{v}` is the value; `{v2}` a second value).
    pub template: &'static str,
}

/// The default segment set of §21.7's table.
pub fn default_segments() -> Vec<SegmentDef> {
    use BarSlot::{Bottom, Top};
    use RefreshClass::{Event, Ms100, S1, S5, S30, S60};
    use Zone::{Center, Left, Right};
    vec![
        SegmentDef {
            id: "state",
            bar: Bottom,
            zone: Left,
            priority: 100,
            source: "job table + prompt state",
            refresh: Ms100,
            template: "{v}",
        },
        SegmentDef {
            id: "fg",
            bar: Top,
            zone: Left,
            priority: 95,
            source: "job table + process tree",
            refresh: S1,
            template: "{v}",
        },
        SegmentDef {
            id: "loc",
            bar: Bottom,
            zone: Left,
            priority: 90,
            source: "ctx.loc",
            refresh: Event,
            template: "{v}",
        },
        SegmentDef {
            id: "dir",
            bar: Bottom,
            zone: Left,
            priority: 88,
            source: "ctx.cwd",
            refresh: Event,
            template: "{v}",
        },
        SegmentDef {
            id: "tree",
            bar: Bottom,
            zone: Left,
            priority: 80,
            source: "fs.<cwd> children",
            refresh: S5,
            template: "{v}",
        },
        SegmentDef {
            id: "dirsize",
            bar: Bottom,
            zone: Left,
            priority: 40,
            source: "walk cache size",
            refresh: S30,
            template: "{v}",
        },
        SegmentDef {
            id: "git",
            bar: Bottom,
            zone: Left,
            priority: 75,
            source: "git.state",
            refresh: S5,
            template: "{v}",
        },
        SegmentDef {
            id: "procs",
            bar: Bottom,
            zone: Right,
            priority: 60,
            source: "ps.*",
            refresh: S1,
            template: "{v}",
        },
        SegmentDef {
            id: "queue",
            bar: Bottom,
            zone: Right,
            priority: 70,
            source: "job table",
            refresh: Ms100,
            template: "{v}",
        },
        SegmentDef {
            id: "fs",
            bar: Bottom,
            zone: Right,
            priority: 55,
            source: "mount.<cwd>.used",
            refresh: S30,
            template: "{v}",
        },
        SegmentDef {
            id: "pkg",
            bar: Bottom,
            zone: Right,
            priority: 45,
            source: "pkg.default",
            refresh: S30,
            template: "{v}",
        },
        SegmentDef {
            id: "kernel",
            bar: Bottom,
            zone: Right,
            priority: 30,
            source: "sys.kernel",
            refresh: S60,
            template: "{v}",
        },
        SegmentDef {
            id: "session",
            bar: Bottom,
            zone: Right,
            priority: 50,
            source: "session.<id> card",
            refresh: Event,
            template: "{v}",
        },
        SegmentDef {
            id: "clock",
            bar: Bottom,
            zone: Right,
            priority: 85,
            source: "time",
            refresh: S30,
            template: "{v}",
        },
        SegmentDef {
            id: "project",
            bar: Top,
            zone: Left,
            priority: 78,
            source: "git root basename",
            refresh: Event,
            template: "{v}",
        },
        SegmentDef {
            id: "shell",
            bar: Top,
            zone: Left,
            priority: 72,
            source: "shell.default",
            refresh: Event,
            template: "{v}",
        },
        SegmentDef {
            id: "toolchain",
            bar: Top,
            zone: Left,
            priority: 58,
            source: "dev.*.default",
            refresh: S30,
            template: "{v}",
        },
        SegmentDef {
            id: "host",
            bar: Top,
            zone: Left,
            priority: 35,
            source: "ctx",
            refresh: Event,
            template: "{v}",
        },
        SegmentDef {
            id: "alerts",
            bar: Top,
            zone: Right,
            priority: 92,
            source: "status, index, gateway",
            refresh: S1,
            template: "{v}",
        },
        SegmentDef {
            id: "daemon",
            bar: Top,
            zone: Center,
            priority: 98,
            source: "daemon scheduler",
            refresh: Ms100,
            template: "{v}",
        },
    ]
}

/// The composed bars for a width and height.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarsView {
    /// The top bar's text, when it is shown.
    pub top: Option<String>,
    /// The bottom bar's text.
    pub bottom: String,
    /// The segment ids shown, in bar order.
    pub shown: Vec<&'static str>,
}

/// A width class of the bars (§21.7 widths).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthClass {
    /// ≥ 160 cols.
    Full,
    /// 120–159.
    Wide,
    /// 80–119.
    Medium,
    /// < 80.
    Narrow,
}

/// The width class for `width`.
pub fn width_class(width: u16) -> WidthClass {
    if width >= 160 {
        WidthClass::Full
    } else if width >= 120 {
        WidthClass::Wide
    } else if width >= 80 {
        WidthClass::Medium
    } else {
        WidthClass::Narrow
    }
}

/// The segments a width class keeps (§21.7 widths); `None` = all.
fn keep(id: &str, class: WidthClass) -> bool {
    match class {
        WidthClass::Full => true,
        WidthClass::Wide => !matches!(id, "dirsize" | "kernel" | "host"),
        WidthClass::Medium => matches!(
            id,
            "state"
                | "dir"
                | "tree"
                | "git"
                | "queue"
                | "fs"
                | "clock"
                | "project"
                | "shell"
                | "toolchain"
                | "daemon"
                | "alerts"
        ),
        WidthClass::Narrow => matches!(id, "state" | "dir" | "clock"),
    }
}

/// Counts cap at `99+` (§21.7: numbers are capped, not rounded into lies).
pub fn cap_count(count: usize) -> String {
    if count > 99 {
        "99+".to_string()
    } else {
        count.to_string()
    }
}

/// A size to three significant figures (`1.2 kB`, `123 kB`).
pub fn three_sig_figures(value: f64) -> String {
    let scale = |unit: &str, unit_size: f64| -> String {
        let scaled = value / unit_size;
        if scaled >= 100.0 {
            format!("{scaled:.0} {unit}")
        } else if scaled >= 10.0 {
            format!("{scaled:.1} {unit}")
        } else {
            format!("{scaled:.2} {unit}")
        }
    };
    if value >= 1_000_000.0 {
        scale("MB", 1_000_000.0)
    } else if value >= 1_000.0 {
        scale("kB", 1_000.0)
    } else {
        format!("{value:.0} B")
    }
}

/// Truncate `dir` from the left to its last two components (§21.7).
pub fn truncate_dir_left(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    match parts.len() {
        0 => "/".to_string(),
        1 => format!("/{}", parts[0]),
        n => format!("…/{}/{}", parts[n - 2], parts[n - 1]),
    }
}

/// Compose the bars: the boxes for `width`×`height`, with `values` keyed by segment id.
///
/// * fewer than 12 rows: the top bar is dropped and the bottom bar collapses to `state` (§21.2);
/// * the width classes of §21.7;
/// * a segment that does not fit is omitted, never truncated (except `dir`, which truncates from
///   the left and degrades to its last two components when the bar is narrow);
/// * the daemon segment collapses to glyph + percent under 100 cols and is dropped under 70.
pub fn compose(
    segments: &[SegmentDef],
    values: &BTreeMap<String, String>,
    width: u16,
    height: u16,
) -> BarsView {
    let class = width_class(width);
    let text_of = |id: &str| -> Option<String> {
        values
            .get(id)
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    if height < 12 {
        let bottom = text_of("state").unwrap_or_default();
        let shown = if bottom.is_empty() {
            Vec::new()
        } else {
            vec!["state"]
        };
        return BarsView {
            top: None,
            bottom,
            shown,
        };
    }
    let mut top_parts: Vec<(Zone, u8, String, &'static str)> = Vec::new();
    let mut bottom_parts: Vec<(Zone, u8, String, &'static str)> = Vec::new();
    for def in segments {
        if !keep(def.id, class) {
            continue;
        }
        let Some(text) = text_of(def.id) else {
            continue;
        };
        if def.id == "daemon" && width < 70 {
            continue;
        }
        let mut text = text;
        if def.id == "daemon" && width < 100 {
            // collapse to glyph + percentage: keep the first whitespace-separated token and the
            // first percentage the text carries
            let glyph = text
                .chars()
                .next()
                .map(|ch| ch.to_string())
                .unwrap_or_default();
            let percent = text
                .split_whitespace()
                .find(|word| word.ends_with('%'))
                .unwrap_or("")
                .to_string();
            text = format!("{glyph} {percent}").trim().to_string();
        }
        if def.id == "dir" && text.chars().count() > 24 {
            text = truncate_dir_left(&text);
        }
        let slot = if def.bar == BarSlot::Top {
            &mut top_parts
        } else {
            &mut bottom_parts
        };
        slot.push((def.zone, def.priority, text, def.id));
    }
    let top = join_bar(&mut top_parts, class, true, width);
    let bottom = join_bar(&mut bottom_parts, class, false, width);
    let mut shown = Vec::new();
    for def in segments {
        let in_top = top.as_ref().is_some_and(|(_, ids)| ids.contains(&def.id));
        let in_bottom = bottom
            .as_ref()
            .is_some_and(|(_, ids)| ids.contains(&def.id));
        if in_top || in_bottom {
            shown.push(def.id);
        }
    }
    BarsView {
        top: top.map(|(text, _)| text),
        bottom: bottom.map(|(text, _)| text).unwrap_or_default(),
        shown,
    }
}

type Joined = Option<(String, Vec<&'static str>)>;

fn join_bar(
    parts: &mut Vec<(Zone, u8, String, &'static str)>,
    class: WidthClass,
    is_top: bool,
    width: u16,
) -> Joined {
    // Drop lowest-priority segments until the bar fits (never truncate a segment).
    let render = |parts: &[(Zone, u8, String, &'static str)]| -> (String, Vec<&'static str>) {
        let left: Vec<(u8, String, &'static str)> = parts
            .iter()
            .filter(|(zone, ..)| *zone == Zone::Left)
            .map(|(_, priority, text, id)| (*priority, text.clone(), *id))
            .collect();
        let center: Vec<(u8, String, &'static str)> = parts
            .iter()
            .filter(|(zone, ..)| *zone == Zone::Center)
            .map(|(_, priority, text, id)| (*priority, text.clone(), *id))
            .collect();
        let right: Vec<(u8, String, &'static str)> = parts
            .iter()
            .filter(|(zone, ..)| *zone == Zone::Right)
            .map(|(_, priority, text, id)| (*priority, text.clone(), *id))
            .collect();
        let left_text: Vec<&str> = left.iter().map(|(_, text, _)| text.as_str()).collect();
        let right_text: Vec<&str> = right.iter().map(|(_, text, _)| text.as_str()).collect();
        let center_text: Vec<&str> = center.iter().map(|(_, text, _)| text.as_str()).collect();
        let left_str = left_text.join("  ");
        let right_str = right_text.join("  ");
        let center_str = center_text.join("  ");
        let left_len = left_str.chars().count();
        let right_len = right_str.chars().count();
        let center_len = center_str.chars().count();
        let width_usize = usize::from(width);
        let text = if center_len == 0 {
            if left_len + right_len + 2 <= width_usize {
                let gap = width_usize - left_len - right_len;
                format!("{left_str}{}{right_str}", " ".repeat(gap))
            } else {
                format!("{left_str} {right_str}")
            }
        } else if left_len + center_len + right_len + 4 <= width_usize {
            let remaining = width_usize - left_len - right_len - center_len;
            let left_pad = remaining / 2;
            let right_pad = remaining - left_pad;
            format!(
                "{left_str}{}{center_str}{}{right_str}",
                " ".repeat(left_pad),
                " ".repeat(right_pad)
            )
        } else {
            format!("{left_str} {center_str} {right_str}")
        };
        let ids = parts.iter().map(|(_, _, _, id)| *id).collect();
        (text, ids)
    };
    let _ = (class, is_top);
    loop {
        if parts.is_empty() {
            return None;
        }
        let (text, ids) = render(parts);
        if text.chars().count() <= usize::from(width) {
            return Some((text, ids));
        }
        // drop the lowest-priority segment still present
        let (index, _) = parts
            .iter()
            .enumerate()
            .min_by_key(|(_, (_, priority, _, _))| *priority)?;
        parts.remove(index);
    }
}
