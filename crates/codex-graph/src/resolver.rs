//! The [`Resolver`] trait — one resolver per domain (§7.5, §7.12; M0-DoR D3) — and the small
//! helpers every resolver shares.

use std::fmt;

use codex_proto::{
    Cell, CellPath, CodexError, DataValue, Facet, FacetMap, NullReason, Segment, SegmentKind, Span,
};

/// One domain resolver: addresses the cells below its root (§7.5).
///
/// Paths handed to a resolver carry the root name of the mounting domain; resolvers read the
/// segments only.
pub trait Resolver: fmt::Debug + Send + Sync {
    /// The root domain name this resolver is mounted under (`env`, `fs`, `bin`).
    fn domain(&self) -> &'static str;

    /// Resolve `path` to a cell: value, kind and the facets that are cheap to compute (the
    /// skeleton data of R14). Never parses a file's contents.
    ///
    /// A missing cell is [`CodexError::NotFound`] with nearest siblings as candidates, unless
    /// the path's last segment is optional (§7.2 `?`), in which case the result is a
    /// kind-less cell with a null value.
    fn resolve(&self, path: &CellPath) -> Result<Cell, CodexError>;

    /// The child cells of `path`, in byte-lexicographic path order (§7.2, NFR12).
    ///
    /// A node that cannot have children (a non-directory, a variable, an absent domain)
    /// returns an empty list, not an error.
    fn children(&self, path: &CellPath) -> Result<Vec<Cell>, CodexError>;

    /// The cell's skeleton facets plus the facets named in `wanted`, computed on request
    /// (`@hash` is the one expensive facet in M0). A wanted facet that cannot be computed for
    /// this cell is recorded as `null` with the reason (R10).
    fn facets(&self, path: &CellPath, wanted: &[Facet]) -> Result<FacetMap, CodexError>;
}

/// The cell path one step below `parent`, addressing a child by name.
pub(crate) fn child_path(parent: &CellPath, name: &str) -> CellPath {
    let mut segments = parent.segments.clone();
    segments.push(Segment {
        kind: SegmentKind::Key(name.to_string()),
        optional: false,
        call: None,
        span: Span::zero(),
    });
    CellPath {
        root: parent.root.clone(),
        segments,
    }
}

/// The cell returned for a missing child behind an optional segment (§7.2 `?`): no kind, value
/// null, the reason on `@desc` and `@kind` (R10).
pub(crate) fn optional_null(path: &CellPath, why: &str) -> Cell {
    let mut cell = Cell::new_absent(path.clone());
    cell.set_facet(Facet::Desc, DataValue::Str(why.to_string()));
    cell.set_facet(Facet::DescOrigin, DataValue::Str("generated".to_string()));
    cell.set_null_facet(
        Facet::Kind,
        NullReason::new(format!("optional segment not found: {why}")),
    );
    cell
}

/// The last segment of `path` is optional (§7.2 `?`).
pub(crate) fn last_is_optional(path: &CellPath) -> bool {
    path.segments.last().is_some_and(|segment| segment.optional)
}

/// Names within edit distance ≤ 2 of `name`, nearest first, capped at 5 — the `candidates` a
/// `E_NOT_FOUND` carries (§17.3).
pub(crate) fn nearby<'a>(name: &str, names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut hits: Vec<(usize, &str)> = names
        .map(|candidate| (edit_distance(name, candidate), candidate))
        .filter(|(distance, _)| *distance <= 2)
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    hits.into_iter()
        .take(5)
        .map(|(_, n)| n.to_string())
        .collect()
}

/// Classic Levenshtein distance over characters (small inputs: variable and command names).
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// The `null` reason for a facet this resolver does not compute in M0 (R10).
pub(crate) fn not_computed_in_m0(facet: Facet, domain: &str) -> NullReason {
    NullReason::not_computed(&format!(
        "@{} is not computed by the {domain} resolver in M0",
        facet.name()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearby_ranks_by_distance_and_caps_at_five() {
        let names = ["PATH", "PWD", "HOME", "PAHT", "SHELL", "TERM", "X", "PATHX"];
        assert_eq!(
            nearby("PATH", names.into_iter()),
            vec!["PATH", "PATHX", "PAHT"]
        );
        assert!(nearby("zzz", names.into_iter()).is_empty());
    }

    #[test]
    fn child_path_appends_a_key_segment() {
        let parent: CellPath = "env".parse().expect("path");
        assert_eq!(child_path(&parent, "PATH").to_string(), "env.PATH");
    }
}
