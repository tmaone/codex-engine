//! `codex-redact` — the single secret scrubber (§19.5, §29.1, C87-5/C87-4; P8/P14).
//!
//! Every later stage — index chunks, journal records, snapshots, audit lines — passes through
//! one reusable [`SecretScrubber`]. It classifies by key name ([`SecretScrubber::is_secret_key`]),
//! value shape ([`SecretScrubber::looks_like_secret_value`]) and denylisted path
//! ([`SecretScrubber::is_secret_path`]); scrub text to [`REDACTED`] ([`SecretScrubber::scrub`]),
//! and mask a `@secret` preview with [`SecretScrubber::mask_preview`].
//!
//! Patterns are compiled once and are linear-time (the `regex` crate has a finite-automaton
//! engine, no backtracking); no `unsafe`, no panic on any input. Decisions (final list,
//! thresholds, hash exemption, mask rule, false positives accepted) are recorded in ORD-119
//! RESULT.

#![deny(missing_docs)]

mod patterns;
mod scrubber;

pub use patterns::REDACTED;
pub use scrubber::{MASK, ScrubOutcome, SecretScrubber};
