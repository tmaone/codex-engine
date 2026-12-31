//! The `@hist` ring (§21.14.1): a bounded array of recent samples — 120 samples (2 min at 1 Hz)
//! of one `u8` percent, one ring-level start time, implicit timestamps `t0 + i·dt` — plus the
//! braille sparkline, the blocks fallback and the gauge.

use std::collections::VecDeque;

use crate::glyphs::GlyphProfile;

/// How many samples the ring holds (2 min at 1 Hz).
pub const RING_CAPACITY: usize = 120;

/// A bounded history ring of percent samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistRing {
    capacity: usize,
    samples: VecDeque<u8>,
    /// The ring start time (unix ms) and the sample interval.
    t0_ms: u64,
    dt_ms: u64,
    /// The series ceiling used to auto-scale (100 for CPU, the observed peak otherwise).
    ceiling: u8,
}

impl HistRing {
    /// A ring of `capacity` samples at `dt_ms` spacing with the given ceiling (default 100).
    pub fn new(capacity: usize, dt_ms: u64) -> Self {
        Self {
            capacity: capacity.max(2),
            samples: VecDeque::new(),
            t0_ms: 0,
            dt_ms,
            ceiling: 100,
        }
    }

    /// The default ring: 120 samples, 1 s.
    pub fn default_ring() -> Self {
        Self::new(RING_CAPACITY, 1000)
    }

    /// Set the ceiling.
    pub fn with_ceiling(mut self, ceiling: u8) -> Self {
        self.ceiling = ceiling.max(1);
        self
    }

    /// Push a percent sample at `ts_ms`; clamps to 0–100 and drops the oldest past capacity.
    /// The first sample sets `t0`.
    pub fn push(&mut self, percent: f32, ts_ms: u64) {
        let value = percent.clamp(0.0, 100.0).round() as u8;
        if self.samples.is_empty() {
            self.t0_ms = ts_ms;
        }
        if self.samples.len() == self.capacity {
            self.samples.pop_front();
            self.t0_ms = self.t0_ms.saturating_add(self.dt_ms);
        }
        self.samples.push_back(value);
    }

    /// Whether the ring has at least two samples (a rate can be given; before that the widget
    /// says `sampling…`, not a fake zero).
    pub fn has_rate(&self) -> bool {
        self.samples.len() >= 2
    }

    /// Number of samples.
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether the ring is empty.
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// The last sample.
    pub fn last(&self) -> Option<u8> {
        self.samples.back().copied()
    }

    /// The peak over the whole ring.
    pub fn max(&self) -> Option<u8> {
        self.samples.iter().copied().max()
    }

    /// The mean of the last `n` samples.
    pub fn mean(&self, n: usize) -> Option<f32> {
        if self.samples.is_empty() || n == 0 {
            return None;
        }
        let count = n.min(self.samples.len());
        let sum: u32 = self
            .samples
            .iter()
            .rev()
            .take(count)
            .map(|value| u32::from(*value))
            .sum();
        Some(sum as f32 / count as f32)
    }

    /// The start time and interval (the implicit-timestamp contract).
    pub fn timing(&self) -> (u64, u64) {
        (self.t0_ms, self.dt_ms)
    }

    /// The samples as percents.
    pub fn samples(&self) -> impl Iterator<Item = u8> + '_ {
        self.samples.iter().copied()
    }

    /// The ceiling.
    pub fn ceiling(&self) -> u8 {
        self.ceiling
    }

    /// A braille sparkline-area of `cols` cells: two samples per cell horizontally and four
    /// levels per cell vertically — fine-grained, not one block per sample (C41). ASCII profile
    /// falls back to one character per cell from the block ramp.
    pub fn sparkline(&self, cols: usize) -> String {
        self.sparkline_for(cols, GlyphProfile::Unicode)
    }

    /// The sparkline in a glyph profile.
    pub fn sparkline_for(&self, cols: usize, profile: GlyphProfile) -> String {
        if cols == 0 {
            return String::new();
        }
        match profile {
            GlyphProfile::Ascii => self.sparkline_blocks_for(cols, profile),
            GlyphProfile::Unicode => self.sparkline_braille(cols),
        }
    }

    fn sparkline_braille(&self, cols: usize) -> String {
        let samples: Vec<u8> = self
            .samples
            .iter()
            .rev()
            .take(cols * 2)
            .rev()
            .copied()
            .collect();
        if samples.is_empty() {
            return " ".repeat(cols);
        }
        let scale = f32::from(self.ceiling).max(1.0);
        let mut out = String::new();
        let cells = cols;
        let mut index = 0usize;
        for cell in 0..cells {
            // left sample: the older, right sample: the newer; pad with spaces when short
            let left_index = samples.len() as isize - (cells * 2) as isize + (cell * 2) as isize;
            let right_index = left_index + 1;
            let left = usize::try_from(left_index)
                .ok()
                .and_then(|i| samples.get(i).copied());
            let right = usize::try_from(right_index)
                .ok()
                .and_then(|i| samples.get(i).copied());
            if left.is_none() && right.is_none() {
                out.push(' ');
                continue;
            }
            let level = |value: Option<u8>| -> u8 {
                let Some(value) = value else { return 0 };
                let fraction = f32::from(value) / scale;
                // 4 vertical levels per cell (rows 0..3 from the bottom)
                (fraction * 4.0).ceil().clamp(0.0, 4.0) as u8
            };
            let left_level = level(left);
            let right_level = level(right);
            // braille dots: left column 1,2,3,7 (bits 0,1,2,6); right column 4,5,6,8 (bits 3,4,5,7)
            let left_bits: [u8; 4] = [0x01, 0x02, 0x04, 0x40];
            let right_bits: [u8; 4] = [0x08, 0x10, 0x20, 0x80];
            let mut bits = 0u8;
            for row in 0..left_level {
                bits |= left_bits[usize::from(row)];
            }
            for row in 0..right_level {
                bits |= right_bits[usize::from(row)];
            }
            out.push(char::from_u32(0x2800 + u32::from(bits)).unwrap_or(' '));
            index += 1;
        }
        let _ = index;
        out
    }

    /// One block-ramp character per column (`▁▂▃▄▅▆▇█`; ASCII digits in the ascii profile).
    pub fn sparkline_blocks_for(&self, cols: usize, profile: GlyphProfile) -> String {
        let ramp = profile.blocks();
        let samples: Vec<u8> = self
            .samples
            .iter()
            .rev()
            .take(cols)
            .rev()
            .copied()
            .collect();
        let mut out = String::new();
        for _ in 0..cols.saturating_sub(samples.len()) {
            out.push(' ');
        }
        let scale = f32::from(self.ceiling).max(1.0);
        for value in samples {
            let level = ((f32::from(value) / scale) * (ramp.len() as f32)).ceil() as usize;
            let index = level.saturating_sub(1).min(ramp.len() - 1);
            out.push(ramp[index]);
        }
        out
    }

    /// The gauge: a hairline fill bar `▉▉▉▌░░░░` of `width` cells — whole eighths, a partial
    /// eighth at the edge, and the track after (ASCII uses the ramp and `-`).
    pub fn gauge(&self, width: usize, profile: GlyphProfile) -> String {
        let value = f32::from(self.last().unwrap_or(0)) / f32::from(self.ceiling.max(1));
        let eighths = (value * width as f32 * 8.0).floor() as usize;
        let full = (eighths / 8).min(width);
        let partial = eighths % 8;
        let hairline = profile.hairline();
        let mut out = String::new();
        for cell in 0..width {
            if cell < full {
                out.push(hairline[hairline.len() - 1]);
            } else if cell == full && partial > 0 {
                out.push(hairline[partial - 1]);
            } else {
                out.push(profile.track());
            }
        }
        out
    }

    /// The one-line gauge text: `34% · peak 71%` (or `sampling…` before the second sample).
    pub fn summary(&self) -> String {
        self.summary_for(false)
    }

    /// The one-line gauge text in the ASCII tier (`34% | peak 71%`, `sampling...`).
    pub fn summary_for(&self, ascii: bool) -> String {
        let sep = if ascii { " | " } else { " · " };
        if let Some(value) = self.last() {
            let percent =
                (f32::from(value) / f32::from(self.ceiling.max(1)) * 100.0).round() as u32;
            let peak = self
                .max()
                .map(|peak| {
                    (f32::from(peak) / f32::from(self.ceiling.max(1)) * 100.0).round() as u32
                })
                .unwrap_or(0);
            format!("{percent}%{sep}peak {peak}%")
        } else if ascii {
            "sampling...".to_string()
        } else {
            "sampling…".to_string()
        }
    }
}
