//! Nucleo fuzzy matching over the path dictionary (§25.2, §25.3, D4).
//!
//! `fuzzy_match` scans the dictionary (`O(paths)`) with `nucleo-matcher` 0.3.1
//! (`Config::DEFAULT`: `ignore_case = true`, `normalize = true`, `prefer_prefix = false`;
//! case-insensitive for every query, Latin normalization as nucleo offers).
//!
//! - Empty (or whitespace-only) query → no hits; `limit == 0` → no hits.
//! - A query equal to a dictionary entry is a literal-path hit: returned alone with
//!   `score = u32::MAX` (the caller resolves it without a search).
//! - A path-like query (contains `.`, `/` or `[`) filters the dictionary to entries whose prefix
//!   matches the query first (direct sorted prefix range, with a case-insensitive prefix scan
//!   fallback when the direct range is empty), then scores only those. A non-path query scores
//!   every path.
//! - Hits are sorted by score descending; ties break by shorter path (Unicode scalar count) then
//!   lexicographic path; the top `limit` are returned.

use nucleo_matcher::chars::{normalize, to_lower_case};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::dict::PathDictionary;
use crate::query::is_path_like;

/// One fuzzy hit: the dictionary path and its nucleo score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyHit {
    /// The matched cell path.
    pub path: String,
    /// The nucleo fuzzy score (`u32::MAX` for an exact literal-path hit).
    pub score: u32,
}

/// Fuzzy-match `query` over `dict`, returning at most `limit` hits, best first.
pub fn fuzzy_match(dict: &PathDictionary, query: &str, limit: usize) -> Vec<FuzzyHit> {
    if limit == 0 || query.trim().is_empty() {
        return Vec::new();
    }
    let paths = dict.as_slice();
    if let Ok(index) = paths.binary_search_by(|probe| probe.as_str().cmp(query)) {
        return match paths.get(index) {
            Some(path) => vec![FuzzyHit {
                path: path.clone(),
                score: u32::MAX,
            }],
            None => Vec::new(),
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
    let mut hits: Vec<FuzzyHit> = Vec::new();

    if is_path_like(query) {
        let direct = dict.prefix(query);
        if !direct.is_empty() {
            for path in direct {
                consider(
                    &mut hits,
                    &mut matcher,
                    path.as_str(),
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
            for path in paths {
                let folded: String = path
                    .chars()
                    .map(|ch| normalize(to_lower_case(ch)))
                    .collect();
                if folded.starts_with(&lower) {
                    consider(
                        &mut hits,
                        &mut matcher,
                        path.as_str(),
                        &needle,
                        &mut haystack_buf,
                        &mut needle_buf,
                    );
                }
            }
        }
    } else {
        for path in paths {
            consider(
                &mut hits,
                &mut matcher,
                path.as_str(),
                &needle,
                &mut haystack_buf,
                &mut needle_buf,
            );
        }
    }

    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.path.chars().count().cmp(&b.path.chars().count()))
            .then_with(|| a.path.cmp(&b.path))
    });
    hits.truncate(limit);
    hits
}

fn consider(
    hits: &mut Vec<FuzzyHit>,
    matcher: &mut Matcher,
    path: &str,
    needle_text: &str,
    haystack_buf: &mut Vec<char>,
    needle_buf: &mut Vec<char>,
) {
    let haystack = Utf32Str::new(path, haystack_buf);
    let needle = Utf32Str::new(needle_text, needle_buf);
    if let Some(score) = matcher.fuzzy_match(haystack, needle) {
        hits.push(FuzzyHit {
            path: path.to_string(),
            score: u32::from(score),
        });
    }
}
