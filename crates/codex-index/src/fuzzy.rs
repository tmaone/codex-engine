//! Fuzzy matching over the path dictionary (§25.2, §25.3, D4).
//!
//! `fuzzy_match` keeps the T120 nucleo 0.3.1 ordered-subsequence matcher and adds:
//!
//! - a lazily built dictionary prefilter (`PathDictionary::prepare_fuzzy`, T124b): lowercased,
//!   separator-folded 64-bit character masks, 64 compact character postings (`u32` path
//!   indices), and the last two non-quoted segments per path grouped by normalized segment
//!   length;
//! - a bounded optimal-string-alignment (Damerau OSA) edit pass (`distance ≤ 2`) over the
//!   path's key / last segments with separator folding (`-`, `_`, `.`, `/` compare equal;
//!   case-insensitive) and a `|len diff| ≤ 2` window. Paths that match only by edit distance
//!   receive a small edit-band score (`distance 0 → 3`, `1 → 2`, `2 → 1`) strictly below any
//!   nucleo subsequence score (nucleo scores are at least 16), so strong subsequence hits keep
//!   their existing ranking and tie-break (`score` desc, shorter path, lexicographic path).
//!
//! Candidate selection for a name-ish ASCII query with at least
//! [`FUZZY_PREFILTER_MIN_CHARS`] characters is a prefilter over the rarest query-character
//! posting, filtered by the full query character mask. A query too short for the prefilter,
//! a non-ASCII query, or a candidate set larger than [`FUZZY_CANDIDATE_CAP`] falls back to the
//! full dictionary scan. Path-like queries keep the sorted prefix range (fast path) and the
//! existing case-insensitive prefix-scan fallback.
//!
//! - Empty (or whitespace-only) query → no hits; `limit == 0` → no hits.
//! - A query equal to a dictionary entry is a literal-path hit: returned alone with
//!   `score = u32::MAX` (the caller resolves it without a search).
//! - Hits are sorted by score descending; ties break by shorter path (Unicode scalar count) then
//!   lexicographic path; the top `limit` are returned.

use std::collections::HashMap;
use std::time::Instant;

use nucleo_matcher::chars::{normalize, to_lower_case};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::dict::PathDictionary;
use crate::query::is_path_like;

/// Maximum candidate count accepted from the character-posting prefilter before falling back
/// to the full dictionary scan.
pub const FUZZY_CANDIDATE_CAP: usize = 20_000;

/// Minimum ASCII query length (in chars) that uses the prefilter/edit pass; shorter queries
/// (`ab`, `s`) take the full-scan path.
pub const FUZZY_PREFILTER_MIN_CHARS: usize = 3;

/// Maximum Damerau (OSA) edit distance accepted by the edit pass.
pub const FUZZY_EDIT_DISTANCE_MAX: u8 = 2;

/// Edit-band score for distance 0 (after separator folding; below every nucleo score).
const EDIT_SCORE_DISTANCE_0: u32 = 3;
/// Edit-band score for distance 1.
const EDIT_SCORE_DISTANCE_1: u32 = 2;
/// Edit-band score for distance 2.
const EDIT_SCORE_DISTANCE_2: u32 = 1;

/// One fuzzy hit: the dictionary path and its score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyHit {
    /// The matched cell path.
    pub path: String,
    /// The nucleo fuzzy score (`u32::MAX` for an exact literal-path hit), or the edit-band
    /// score `1..=3` for a path admitted only by the bounded edit-distance pass.
    pub score: u32,
}

/// Statistics for the lazily built fuzzy prefilter sidecar (T124b).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FuzzyIndexStats {
    /// Number of dictionary paths covered by the prefilter.
    pub paths: usize,
    /// Estimated owned bytes of the sorted path strings and their `String` slots.
    pub dictionary_bytes: usize,
    /// Estimated owned bytes of the prefilter sidecar (masks, postings, segment buckets).
    pub prefilter_bytes: usize,
    /// `dictionary_bytes + prefilter_bytes` (the probe's memory figure for the 300k bench).
    pub total_bytes: usize,
    /// Wall-clock time spent building the prefilter.
    pub build_ms: f64,
    /// Number of `u32` postings across the 64 character buckets.
    pub postings: usize,
    /// Number of segment entries in the edit-pass length buckets.
    pub segments: usize,
    /// Candidate cap; exceeding it falls back to the full dictionary scan.
    pub candidate_cap: usize,
    /// Minimum query length (chars) that uses the prefilter.
    pub min_query_chars: usize,
}

/// One segment entry for the edit pass (path index + ordinal 0 = last segment, 1 = previous).
#[derive(Debug, Clone, Copy)]
struct SegmentRef {
    path: u32,
    ordinal: u8,
    mask: u64,
}

/// The prefilter sidecar owned (lazily) by a `PathDictionary`.
#[derive(Debug)]
pub(crate) struct FuzzyIndex {
    masks: Vec<u64>,
    postings: [Vec<u32>; 64],
    segments_by_len: HashMap<usize, Vec<SegmentRef>>,
    stats: FuzzyIndexStats,
}

impl FuzzyIndex {
    pub(crate) fn stats(&self) -> FuzzyIndexStats {
        self.stats
    }
}

/// Build the prefilter sidecar for a sorted path slice.
pub(crate) fn build_fuzzy_index(paths: &[String]) -> FuzzyIndex {
    let started = Instant::now();
    let mut masks = Vec::with_capacity(paths.len());
    let mut postings: [Vec<u32>; 64] = std::array::from_fn(|_| Vec::new());
    let mut segments_by_len: HashMap<usize, Vec<SegmentRef>> = HashMap::new();
    let mut segment_count = 0usize;
    for (index, path) in paths.iter().enumerate() {
        let mask = text_mask(path);
        masks.push(mask);
        let mut bits = mask;
        while bits != 0 {
            let bit = bits.trailing_zeros() as usize;
            postings[bit].push(index as u32);
            bits &= bits - 1;
        }
        for (ordinal, segment) in edit_segments(path).iter().enumerate() {
            let Some(segment) = segment else {
                continue;
            };
            let normalized = normalize_edit(segment);
            let len = normalized.chars().count();
            let segment_mask = text_mask(&normalized);
            segments_by_len.entry(len).or_default().push(SegmentRef {
                path: index as u32,
                ordinal: ordinal as u8,
                mask: segment_mask,
            });
            segment_count += 1;
        }
    }
    let dictionary_bytes = paths
        .iter()
        .map(|path| path.len())
        .sum::<usize>()
        .saturating_add(paths.len().saturating_mul(std::mem::size_of::<String>()));
    let postings_count = postings.iter().map(Vec::len).sum::<usize>();
    let prefilter_bytes = masks
        .capacity()
        .saturating_mul(std::mem::size_of::<u64>())
        .saturating_add(
            postings
                .iter()
                .map(|posting| {
                    posting
                        .capacity()
                        .saturating_mul(std::mem::size_of::<u32>())
                })
                .sum::<usize>(),
        )
        .saturating_add(
            segments_by_len
                .values()
                .map(|bucket| {
                    bucket
                        .capacity()
                        .saturating_mul(std::mem::size_of::<SegmentRef>())
                })
                .sum::<usize>(),
        )
        .saturating_add(
            segments_by_len
                .len()
                .saturating_mul(std::mem::size_of::<(usize, Vec<SegmentRef>)>()),
        )
        .saturating_add(std::mem::size_of::<FuzzyIndex>());
    let stats = FuzzyIndexStats {
        paths: paths.len(),
        dictionary_bytes,
        prefilter_bytes,
        total_bytes: dictionary_bytes.saturating_add(prefilter_bytes),
        build_ms: millis(started.elapsed()),
        postings: postings_count,
        segments: segment_count,
        candidate_cap: FUZZY_CANDIDATE_CAP,
        min_query_chars: FUZZY_PREFILTER_MIN_CHARS,
    };
    FuzzyIndex {
        masks,
        postings,
        segments_by_len,
        stats,
    }
}

/// Fuzzy-match `query` over `dict`, returning at most `limit` hits, best first.
pub fn fuzzy_match(dict: &PathDictionary, query: &str, limit: usize) -> Vec<FuzzyHit> {
    fuzzy_match_impl(dict, query, limit, None)
}

/// Fuzzy-match with an allowed-path predicate applied **before** the `limit` truncation
/// (used by MCP recall so scope and agent-root grants never starve the result set).
pub(crate) fn fuzzy_match_filtered(
    dict: &PathDictionary,
    query: &str,
    limit: usize,
    allowed: &dyn Fn(&str) -> bool,
) -> Vec<FuzzyHit> {
    fuzzy_match_impl(dict, query, limit, Some(allowed))
}

fn fuzzy_match_impl(
    dict: &PathDictionary,
    query: &str,
    limit: usize,
    allowed: Option<&dyn Fn(&str) -> bool>,
) -> Vec<FuzzyHit> {
    if limit == 0 || query.trim().is_empty() {
        return Vec::new();
    }
    let paths = dict.as_slice();
    if let Ok(index) = paths.binary_search_by(|probe| probe.as_str().cmp(query)) {
        return match paths.get(index) {
            Some(path) if allowed.is_none_or(|allowed| allowed(path)) => vec![FuzzyHit {
                path: path.clone(),
                score: u32::MAX,
            }],
            _ => Vec::new(),
        };
    }

    let mut config = Config::DEFAULT;
    config.ignore_case = true;
    config.normalize = true;
    let mut matcher = Matcher::new(config);
    // nucleo requires the caller to normalize (case-fold + normalize) the needle; the haystack is
    // normalized by the matcher under the same config.
    let needle: String = query
        .chars()
        .map(|ch| normalize(to_lower_case(ch)))
        .collect();
    let mut haystack_buf: Vec<char> = Vec::new();
    let mut needle_buf: Vec<char> = Vec::new();
    let mut scored: HashMap<u32, u32> = HashMap::new();

    if is_path_like(query) {
        let (start, end) = dict.prefix_range(query);
        if start != end {
            for index in start..end {
                score_index(
                    &mut scored,
                    &mut matcher,
                    paths,
                    index,
                    &needle,
                    &mut haystack_buf,
                    &mut needle_buf,
                );
            }
        } else {
            let lower = query
                .chars()
                .map(|ch| normalize(to_lower_case(ch)))
                .collect::<String>();
            for (index, path) in paths.iter().enumerate() {
                let folded: String = path
                    .chars()
                    .map(|ch| normalize(to_lower_case(ch)))
                    .collect();
                if folded.starts_with(&lower) {
                    score_index(
                        &mut scored,
                        &mut matcher,
                        paths,
                        index,
                        &needle,
                        &mut haystack_buf,
                        &mut needle_buf,
                    );
                }
            }
        }
    } else {
        let query_chars = query.chars().count();
        let ascii = query.is_ascii();
        if ascii && query_chars >= FUZZY_PREFILTER_MIN_CHARS {
            let index = dict.fuzzy_index();
            let query_mask = text_mask(query);
            match prefilter_candidates(index, query_mask) {
                Some(candidates) => {
                    for candidate in candidates {
                        score_index(
                            &mut scored,
                            &mut matcher,
                            paths,
                            candidate as usize,
                            &needle,
                            &mut haystack_buf,
                            &mut needle_buf,
                        );
                    }
                }
                None => {
                    for index in 0..paths.len() {
                        score_index(
                            &mut scored,
                            &mut matcher,
                            paths,
                            index,
                            &needle,
                            &mut haystack_buf,
                            &mut needle_buf,
                        );
                    }
                }
            }
            let normalized_query = normalize_edit(query);
            let query_edit_chars: Vec<char> = normalized_query.chars().collect();
            let query_edit_mask = text_mask(&normalized_query);
            let edits = edit_candidates(dict, index, &query_edit_chars, query_edit_mask);
            for (path_index, distance) in edits {
                if scored.contains_key(&path_index) {
                    continue;
                }
                if let Some(score) = edit_band_score(distance) {
                    scored.insert(path_index, score);
                }
            }
        } else {
            // Short or non-ASCII queries keep the full scan (rare slow cases).
            for index in 0..paths.len() {
                score_index(
                    &mut scored,
                    &mut matcher,
                    paths,
                    index,
                    &needle,
                    &mut haystack_buf,
                    &mut needle_buf,
                );
            }
        }
    }

    let mut hits: Vec<FuzzyHit> = scored
        .into_iter()
        .filter(|(index, _)| allowed.is_none_or(|allowed| allowed(&paths[*index as usize])))
        .map(|(index, score)| FuzzyHit {
            path: paths[index as usize].clone(),
            score,
        })
        .collect();
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.path.chars().count().cmp(&b.path.chars().count()))
            .then_with(|| a.path.cmp(&b.path))
    });
    hits.truncate(limit);
    hits
}

fn score_index(
    scored: &mut HashMap<u32, u32>,
    matcher: &mut Matcher,
    paths: &[String],
    index: usize,
    needle_text: &str,
    haystack_buf: &mut Vec<char>,
    needle_buf: &mut Vec<char>,
) {
    let path = &paths[index];
    let haystack = Utf32Str::new(path, haystack_buf);
    let needle = Utf32Str::new(needle_text, needle_buf);
    if let Some(score) = matcher.fuzzy_match(haystack, needle) {
        let path_index = index as u32;
        let score = u32::from(score);
        scored
            .entry(path_index)
            .and_modify(|current| {
                if score > *current {
                    *current = score;
                }
            })
            .or_insert(score);
    }
}

fn prefilter_candidates(index: &FuzzyIndex, query_mask: u64) -> Option<Vec<u32>> {
    if query_mask == 0 {
        return None;
    }
    let mut bits = query_mask;
    let mut rarest: Option<usize> = None;
    while bits != 0 {
        let bit = bits.trailing_zeros() as usize;
        let len = index.postings[bit].len();
        if len == 0 {
            return Some(Vec::new());
        }
        if rarest.is_none_or(|current| len < index.postings[current].len()) {
            rarest = Some(bit);
        }
        bits &= bits - 1;
    }
    let rarest = rarest?;
    let mut candidates = Vec::new();
    for &candidate in &index.postings[rarest] {
        if index.masks[candidate as usize] & query_mask == query_mask {
            candidates.push(candidate);
            if candidates.len() > FUZZY_CANDIDATE_CAP {
                return None;
            }
        }
    }
    Some(candidates)
}

fn edit_candidates(
    dict: &PathDictionary,
    index: &FuzzyIndex,
    query_chars: &[char],
    query_mask: u64,
) -> Vec<(u32, u8)> {
    let query_len = query_chars.len();
    let min_len = query_len.saturating_sub(FUZZY_EDIT_DISTANCE_MAX as usize);
    let max_len = query_len.saturating_add(FUZZY_EDIT_DISTANCE_MAX as usize);
    let paths = dict.as_slice();
    let mut matches: Vec<(u32, u8)> = Vec::new();
    'buckets: for len in min_len..=max_len {
        let Some(bucket) = index.segments_by_len.get(&len) else {
            continue;
        };
        for segment in bucket {
            if (query_mask & !segment.mask).count_ones() > u32::from(FUZZY_EDIT_DISTANCE_MAX) {
                continue;
            }
            let Some(path) = paths.get(segment.path as usize) else {
                continue;
            };
            let segments = edit_segments(path);
            let raw = if segment.ordinal == 0 {
                segments[0]
            } else {
                segments[1]
            };
            let Some(raw) = raw else {
                continue;
            };
            let normalized = normalize_edit(raw);
            let segment_chars: Vec<char> = normalized.chars().collect();
            if segment_chars.len() != len {
                continue;
            }
            let distance = damerau_osa(query_chars, &segment_chars);
            if distance <= usize::from(FUZZY_EDIT_DISTANCE_MAX) {
                matches.push((segment.path, distance as u8));
                if matches.len() >= FUZZY_CANDIDATE_CAP {
                    break 'buckets;
                }
            }
        }
    }
    matches.sort_unstable_by_key(|&(path, distance)| (path, distance));
    let mut best: Vec<(u32, u8)> = Vec::new();
    for (path, distance) in matches {
        match best.last_mut() {
            Some(last) if last.0 == path => {
                if distance < last.1 {
                    last.1 = distance;
                }
            }
            _ => best.push((path, distance)),
        }
    }
    best
}

fn edit_band_score(distance: u8) -> Option<u32> {
    match distance {
        0 => Some(EDIT_SCORE_DISTANCE_0),
        1 => Some(EDIT_SCORE_DISTANCE_1),
        2 => Some(EDIT_SCORE_DISTANCE_2),
        _ => None,
    }
}

/// Map an ASCII-normalized character to one of 64 presence bits: `a-z` 0..25, `0-9` 26..35,
/// separators `- _ . /` 36, other printable ASCII 37..63 (modulo collisions are harmless
/// false positives for the prefilter), non-ASCII 63.
fn mask_bit(ch: char) -> u32 {
    let folded = if ch.is_ascii_uppercase() {
        ch.to_ascii_lowercase()
    } else {
        ch
    };
    if folded.is_ascii_lowercase() {
        folded as u32 - 'a' as u32
    } else if folded.is_ascii_digit() {
        26 + (folded as u32 - '0' as u32)
    } else if matches!(folded, '-' | '_' | '.' | '/') {
        36
    } else if folded.is_ascii() && ('!'..='~').contains(&folded) {
        37 + ((folded as u32 - 0x21) % 27)
    } else {
        63
    }
}

fn text_mask(text: &str) -> u64 {
    let mut mask = 0u64;
    for ch in text.chars() {
        mask |= 1u64 << mask_bit(ch);
    }
    mask
}

/// Lowercase ASCII and fold `.` `/` `_` to `-` (the same separator class for edit matching).
fn normalize_edit(text: &str) -> String {
    text.chars()
        .map(|ch| match ch.to_ascii_lowercase() {
            '-' | '_' | '.' | '/' => '-',
            other => other,
        })
        .collect()
}

/// The last two non-quoted dot-separated path segments: `[last, previous]`.
fn edit_segments(path: &str) -> [Option<&str>; 2] {
    let mut in_quotes = false;
    let mut start = 0usize;
    let mut last: Option<&str> = None;
    let mut previous: Option<&str> = None;
    for (index, ch) in path.char_indices() {
        if ch == '"' {
            in_quotes = !in_quotes;
            continue;
        }
        if ch == '.' && !in_quotes {
            if index > start {
                let segment = &path[start..index];
                if !segment.is_empty() && !segment.starts_with('"') {
                    previous = last;
                    last = Some(segment);
                }
            }
            start = index + 1;
        }
    }
    if start < path.len() {
        let segment = &path[start..];
        if !segment.is_empty() && !segment.starts_with('"') {
            previous = last;
            last = Some(segment);
        }
    }
    [last, previous]
}

/// Optimal-string-alignment (restricted Damerau) distance with transposition cost 1.
fn damerau_osa(a: &[char], b: &[char]) -> usize {
    if a.len().abs_diff(b.len()) > usize::from(FUZZY_EDIT_DISTANCE_MAX) {
        return usize::from(FUZZY_EDIT_DISTANCE_MAX) + 1;
    }
    let m = b.len();
    let mut prev2 = vec![0usize; m + 1];
    let mut prev1 = vec![0usize; m + 1];
    for (j, slot) in prev1.iter_mut().enumerate() {
        *slot = j;
    }
    let mut current = vec![0usize; m + 1];
    for i in 1..=a.len() {
        current[0] = i;
        for j in 1..=m {
            let substitution = usize::from(a[i - 1] != b[j - 1]);
            let mut value = (prev1[j] + 1)
                .min(current[j - 1] + 1)
                .min(prev1[j - 1] + substitution);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                value = value.min(prev2[j - 2] + 1);
            }
            current[j] = value;
        }
        std::mem::swap(&mut prev2, &mut prev1);
        std::mem::swap(&mut prev1, &mut current);
        // `prev2` now holds the row two steps back, `prev1` the previous row, and `current`
        // scratch for the next row.
    }
    prev1[m]
}

fn millis(duration: std::time::Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}
