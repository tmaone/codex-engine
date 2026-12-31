//! `codex-fuzz` — the seeded, bounded, time-capped generator the fuzz targets in `tests/` drive
//! (T173; ORD-169). Nothing here is `unsafe`; the targets call a parser or decoder with arbitrary
//! bytes and simply require that it returns (a value or a typed error) without panicking.

/// A deterministic xorshift64* generator: the same seed always produces the same payloads.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// Seed the generator (a zero seed is replaced by a fixed non-zero constant).
    pub fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    /// The next 64-bit value.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A value in `0..bound` (0 when `bound` is 0).
    pub fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() % bound as u64) as usize
        }
    }

    /// A byte.
    pub fn byte(&mut self) -> u8 {
        (self.next_u64() >> 32) as u8
    }

    /// Random bytes of a random length in `0..=max_len`.
    pub fn bytes(&mut self, max_len: usize) -> Vec<u8> {
        let len = self.below(max_len + 1);
        (0..len).map(|_| self.byte()).collect()
    }

    /// A random byte string drawn from a small alphabet of syntax-significant characters
    /// (`{}[]()"':,=#-.\\/<>` and digits/letters) — far more likely to reach the parser's edges
    /// than uniform noise.
    pub fn syntax(&mut self, max_len: usize) -> Vec<u8> {
        const ALPHABET: &[u8] = b"{}[]()\"':,=#-.\\/<>!|&;$`~*%^@ \n\t\r0123456789abcXYZ_+\x00\xff";
        let len = self.below(max_len + 1);
        (0..len)
            .map(|_| ALPHABET[self.below(ALPHABET.len())])
            .collect()
    }

    /// Mutate a valid sample: 1–6 edits (flip a byte, drop a slice, insert a slice, duplicate a
    /// slice, truncate) — the shape a coverage-guided fuzzer would produce.
    pub fn mutate(&mut self, sample: &[u8]) -> Vec<u8> {
        let mut out = sample.to_vec();
        let edits = 1 + self.below(6);
        for _ in 0..edits {
            match self.below(5) {
                0 if !out.is_empty() => {
                    let at = self.below(out.len());
                    out[at] ^= 1 << (self.below(8));
                }
                1 if !out.is_empty() => {
                    let at = self.below(out.len());
                    let len = 1 + self.below(out.len() - at);
                    out.drain(at..at + len);
                }
                2 => {
                    let at = self.below(out.len() + 1);
                    let insert = self.syntax(8);
                    for (offset, byte) in insert.into_iter().enumerate() {
                        out.insert((at + offset).min(out.len()), byte);
                    }
                }
                3 if !out.is_empty() => {
                    let at = self.below(out.len());
                    let len = 1 + self.below(out.len() - at);
                    let slice = out[at..at + len].to_vec();
                    let target = self.below(out.len() + 1);
                    for (offset, byte) in slice.into_iter().enumerate() {
                        out.insert((target + offset).min(out.len()), byte);
                    }
                }
                _ => {
                    let keep = self.below(out.len() + 1);
                    out.truncate(keep);
                }
            }
        }
        out
    }
}

/// The budget of one fuzz target: `iterations` cases capped by `seconds` of wall time, seeded.
#[derive(Debug, Clone)]
pub struct Budget {
    /// The seed (fixed per target so failures reproduce).
    pub seed: u64,
    /// Maximum cases to generate.
    pub iterations: usize,
    /// Wall-clock cap in seconds.
    pub seconds: u64,
}

impl Budget {
    /// The default CI budget: 1500 cases per target, 5 s wall cap.
    pub fn ci(seed: u64) -> Self {
        Self {
            seed,
            iterations: 1500,
            seconds: 5,
        }
    }

    /// The CI budget with the recorded-run overrides: `CODEX_FUZZ_ITERATIONS` and
    /// `CODEX_FUZZ_SECONDS` raise the caps for the run recorded in the exit doc (the CI job keeps
    /// the default bounded run). Unset or unparsable values keep the CI defaults.
    pub fn from_env(seed: u64) -> Self {
        let mut budget = Self::ci(seed);
        if let Some(value) = std::env::var("CODEX_FUZZ_ITERATIONS")
            .ok()
            .and_then(|text| text.parse::<usize>().ok())
            && value > 0
        {
            budget.iterations = value;
        }
        if let Some(value) = std::env::var("CODEX_FUZZ_SECONDS")
            .ok()
            .and_then(|text| text.parse::<u64>().ok())
            && value > 0
        {
            budget.seconds = value;
        }
        budget
    }

    /// Whether the budget is spent (`cases_done` iterations or `elapsed` over the cap).
    pub fn spent(&self, cases_done: usize, started: std::time::Instant) -> bool {
        cases_done >= self.iterations || started.elapsed().as_secs() >= self.seconds
    }
}
