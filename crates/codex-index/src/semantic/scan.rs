//! The two-stage dense scan (M3-DoR D3; §25.5): Hamming top-N on the 1-bit sign sidecar, then
//! int8 dot-product rescoring of the candidates onto the final list.
//!
//! Stage one compares the query's sign bytes against every unit's sign bytes with `u64` XOR +
//! `count_ones`, keeps the best `N = min(8 * k, 1024, count)` candidates (ties by record index),
//! and stage two scores those candidates by the int8 dot product, ordered by score descending and
//! record index ascending for ties. The same procedure with `N = count` is the reference ordering.

use crate::semantic::format::VectorFile;
use codex_models::EmbedderContract;
use serde::{Deserialize, Serialize};

/// Candidates scanned per requested result: `N = 8 * k`.
pub const CANDIDATES_PER_K: usize = 8;
/// The hard bound on the candidate list.
pub const MAX_CANDIDATES: usize = 1024;

/// One dense hit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticHit {
    /// The unit id (from the namespace metadata, record order).
    pub id: String,
    /// The record index in `vectors.bin`.
    pub index: usize,
    /// The Hamming distance of the sign codes (stage one).
    pub hamming: u32,
    /// The int8 dot product with the quantised query (stage two; the ordering key).
    pub score: i32,
}

/// The candidate count for a requested `k` and a namespace of `count` units.
#[must_use]
pub fn candidate_count(count: usize, k: usize) -> usize {
    k.saturating_mul(CANDIDATES_PER_K)
        .min(MAX_CANDIDATES)
        .min(count)
}

/// Hamming distance between two byte strings, summed over `u64` words with `count_ones`.
#[must_use]
pub fn hamming(a: &[u8], b: &[u8]) -> u32 {
    let mut distance = 0u32;
    let mut index = 0usize;
    while index + 8 <= a.len() && index + 8 <= b.len() {
        let left = u64::from_le_bytes([
            a[index],
            a[index + 1],
            a[index + 2],
            a[index + 3],
            a[index + 4],
            a[index + 5],
            a[index + 6],
            a[index + 7],
        ]);
        let right = u64::from_le_bytes([
            b[index],
            b[index + 1],
            b[index + 2],
            b[index + 3],
            b[index + 4],
            b[index + 5],
            b[index + 6],
            b[index + 7],
        ]);
        distance += (left ^ right).count_ones();
        index += 8;
    }
    while index < a.len() && index < b.len() {
        distance += (a[index] ^ b[index]).count_ones();
        index += 1;
    }
    distance
}

/// The int8 dot product of a query code vector and a stored int8 record (stored as bytes, cast to
/// `i8`). Lengths beyond the shorter vector are ignored.
#[must_use]
pub fn int8_dot(query: &[i8], record: &[u8]) -> i32 {
    let mut sum = 0i32;
    for (left, right) in query.iter().zip(record.iter()) {
        sum += i32::from(*left) * i32::from(*right as i8);
    }
    sum
}

/// Stage one only: the best `candidates` record indices by Hamming distance (ties by index).
#[must_use]
pub fn hamming_candidates(
    file: &VectorFile,
    query_sign: &[u8],
    candidates: usize,
) -> Vec<(usize, u32)> {
    let mut scored: Vec<(u32, usize)> = Vec::with_capacity(file.count);
    for index in 0..file.count {
        let Some(sign) = file.sign(index) else {
            continue;
        };
        scored.push((hamming(sign, query_sign), index));
    }
    scored.sort_unstable();
    scored.truncate(candidates.min(file.count));
    scored
        .into_iter()
        .map(|(distance, index)| (index, distance))
        .collect()
}

/// Run the two-stage scan for a query vector (f32, L2-normalised, `file.dims` long): quantise the
/// query, take the Hamming top-N with `N = min(8 * k, 1024, count)`, rescore those by int8 dot
/// product and return up to `k` hits. Returns `(hits, candidates_scored)`.
#[must_use]
pub fn scan(
    file: &VectorFile,
    ids: &[String],
    query: &[f32],
    k: usize,
) -> (Vec<SemanticHit>, usize) {
    if k == 0 || file.count == 0 || ids.len() < file.count {
        return (Vec::new(), 0);
    }
    let (query_sign, query_codes) = crate::semantic::format::codes_for(query);
    let candidates = candidate_count(file.count, k);
    let mut rescored: Vec<SemanticHit> = hamming_candidates(file, &query_sign, candidates)
        .into_iter()
        .map(|(index, distance)| {
            let score = file
                .int8(index)
                .map_or(i32::MIN, |record| int8_dot(&query_codes, record));
            SemanticHit {
                id: ids[index].clone(),
                index,
                hamming: distance,
                score,
            }
        })
        .collect();
    rescored.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.index.cmp(&right.index))
    });
    rescored.truncate(k);
    (rescored, candidates)
}

/// The reference ordering for a test or verification: rescore every unit by int8 dot product (no
/// Hamming candidate cap) and order by score descending, index ascending, up to `k`.
#[must_use]
pub fn brute_force(file: &VectorFile, ids: &[String], query: &[f32], k: usize) -> Vec<SemanticHit> {
    let (query_sign, query_codes) = crate::semantic::format::codes_for(query);
    let mut all: Vec<SemanticHit> = (0..file.count.min(ids.len()))
        .map(|index| {
            let sign = file.sign(index).unwrap_or(&[]);
            let score = file
                .int8(index)
                .map_or(i32::MIN, |record| int8_dot(&query_codes, record));
            SemanticHit {
                id: ids[index].clone(),
                index,
                hamming: hamming(sign, &query_sign),
                score,
            }
        })
        .collect();
    all.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.index.cmp(&right.index))
    });
    all.truncate(k);
    all
}

/// The contract batch size bound for a query embed call (one text, recorded for completeness).
#[must_use]
pub fn query_batch(contract: &EmbedderContract) -> usize {
    contract.batch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hamming_counts_bits_over_words_and_tails() {
        assert_eq!(hamming(&[0x00], &[0x00]), 0);
        assert_eq!(hamming(&[0xFF], &[0x00]), 8);
        let a = [0u8; 9];
        let mut b = [0u8; 9];
        b[0] = 0b0000_0101;
        b[8] = 0b1000_0000;
        assert_eq!(hamming(&a, &b), 3);
        assert_eq!(candidate_count(1000, 5), 40);
        assert_eq!(candidate_count(10, 5), 10);
        assert_eq!(candidate_count(100_000, 1000), MAX_CANDIDATES);
    }
}
