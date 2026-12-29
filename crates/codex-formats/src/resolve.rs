//! Target resolution over the CST-lite, shared by the adapters.
//!
//! [`resolve_target`] walks a concrete [`PathStep`] list from the document root and reports what
//! the path lands on: an existing member or element, a missing key or index (the format's
//! creation rule decides what to do), or a chain of missing keys when the format can create
//! intermediate tables (TOML). Duplicate object members resolve to the last one (the value view's
//! rule).

use codex_proto::ErrorCode;

use crate::Result;
use crate::anchor::{PathStep, SelectorStep};
use crate::document::{Node, NodeKind, not_found};

/// The outcome of resolving a target path in the CST-lite.
pub(crate) enum Resolved<'a> {
    /// An existing object member: `prefix + Key(key)`; `member` is the `Member` node, `node` its
    /// value.
    Member {
        node: &'a Node,
        prefix: Vec<SelectorStep>,
        key: String,
    },
    /// An existing array element: `prefix + Index(index)`.
    Element {
        index: usize,
        node: &'a Node,
        prefix: Vec<SelectorStep>,
    },
    /// A key absent from the object at `parent` (`prefix` is the object's path).
    MissingKey {
        parent: &'a Node,
        prefix: Vec<SelectorStep>,
        key: String,
    },
    /// An index past the end of the array at `parent` (`prefix` is the array's path).
    MissingIndex {
        prefix: Vec<SelectorStep>,
        index: i64,
        len: usize,
    },
    /// A missing key followed by more steps (only when `create_chain` is set): the existing
    /// object is `parent` at `prefix`, and `missing` are the remaining steps (all keys).
    MissingChain {
        parent: &'a Node,
        prefix: Vec<SelectorStep>,
        missing: Vec<PathStep>,
    },
    /// The document root itself (only `+=` / `-=` on a root list or object reach it).
    Root { node: &'a Node },
}

pub(crate) fn with_key(prefix: &[SelectorStep], key: String) -> Vec<SelectorStep> {
    let mut steps = prefix.to_vec();
    steps.push(SelectorStep::Key(key));
    steps
}

pub(crate) fn with_index(prefix: &[SelectorStep], index: usize) -> Vec<SelectorStep> {
    let mut steps = prefix.to_vec();
    steps.push(SelectorStep::Index(index));
    steps
}

/// Walk `steps` from `root`, keeping the last-member convention for duplicate keys.
///
/// With `create_chain`, a missing key that is not the last step is reported as
/// [`Resolved::MissingChain`] when every remaining step is a key (the format may create the
/// intermediate tables); otherwise a missing intermediate key is `E_NOT_FOUND`.
pub(crate) fn resolve_target<'a>(
    root: &'a Node,
    steps: &[PathStep],
    target_text: &str,
    create_chain: bool,
) -> Result<Resolved<'a>> {
    let mut current = root;
    let mut prefix: Vec<SelectorStep> = Vec::new();
    for (position, step) in steps.iter().enumerate() {
        let last = position + 1 == steps.len();
        match step {
            PathStep::Key(key) => {
                if current.kind != NodeKind::Object {
                    return Err(not_found(target_text, Vec::new()));
                }
                let found = current
                    .children
                    .iter()
                    .rposition(|member| member.name.as_deref() == Some(key.as_str()));
                match found {
                    Some(index) => {
                        let Some(member) = current.children.get(index) else {
                            return Err(not_found(target_text, Vec::new()));
                        };
                        let Some(value_node) = member.member_value() else {
                            return Err(not_found(target_text, Vec::new()));
                        };
                        if last {
                            return Ok(Resolved::Member {
                                node: value_node,
                                prefix,
                                key: key.clone(),
                            });
                        }
                        prefix.push(SelectorStep::Key(key.clone()));
                        current = value_node;
                    }
                    None if last => {
                        return Ok(Resolved::MissingKey {
                            parent: current,
                            prefix,
                            key: key.clone(),
                        });
                    }
                    None => {
                        let remaining = &steps[position..];
                        let chain_is_keys = remaining
                            .iter()
                            .all(|step| matches!(step, PathStep::Key(_)));
                        if create_chain && chain_is_keys {
                            return Ok(Resolved::MissingChain {
                                parent: current,
                                prefix,
                                missing: remaining.to_vec(),
                            });
                        }
                        return Err(not_found(target_text, sibling_candidates(current, key)));
                    }
                }
            }
            PathStep::Index(index) => {
                if current.kind != NodeKind::Array {
                    return Err(not_found(target_text, Vec::new()));
                }
                let len = current.children.len();
                let resolved = if *index < 0 {
                    len as i64 + *index
                } else {
                    *index
                };
                if resolved < 0 || resolved as usize >= len {
                    return if last {
                        Ok(Resolved::MissingIndex {
                            prefix,
                            index: resolved,
                            len,
                        })
                    } else {
                        Err(not_found(target_text, Vec::new()))
                    };
                }
                let index = resolved as usize;
                let Some(child) = current.children.get(index) else {
                    return Err(not_found(target_text, Vec::new()));
                };
                if last {
                    return Ok(Resolved::Element {
                        index,
                        node: child,
                        prefix,
                    });
                }
                prefix.push(SelectorStep::Index(index));
                current = child;
            }
        }
    }
    Err(not_found(target_text, Vec::new()))
}

/// Nearest member names of an object for `E_NOT_FOUND` candidates (edit distance ≤ 2).
pub(crate) fn sibling_candidates(object: &Node, key: &str) -> Vec<String> {
    let mut candidates: Vec<String> = object
        .children
        .iter()
        .filter_map(|member| member.name.as_deref())
        .filter(|name| edit_distance(name, key) <= 2)
        .map(str::to_string)
        .collect();
    candidates.sort();
    candidates.dedup();
    candidates.truncate(5);
    candidates
}

/// Levenshtein distance on chars (the candidates heuristic of §17.3 `E_NOT_FOUND`).
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            let deletion = previous.get(j + 1).copied().unwrap_or(usize::MAX) + 1;
            let insertion = current.get(j).copied().unwrap_or(usize::MAX) + 1;
            let substitution = previous.get(j).copied().unwrap_or(usize::MAX) + cost;
            current[j + 1] = deletion.min(insertion).min(substitution);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous.get(b.len()).copied().unwrap_or(b.len())
}

/// An `E_UNSUPPORTED` refusal that carries a hint suggesting what to do instead.
pub(crate) fn unsupported_with_hint(
    message: impl Into<String>,
    hint: impl Into<String>,
) -> crate::Error {
    error_at_hint(ErrorCode::Unsupported, message, hint)
}

/// An `E_VALIDATION` refusal that carries a hint (the V19 caveats of the TOML adapter).
pub(crate) fn validation_with_hint(
    message: impl Into<String>,
    hint: impl Into<String>,
) -> crate::Error {
    error_at_hint(ErrorCode::Validation, message, hint)
}

fn error_at_hint(
    code: ErrorCode,
    message: impl Into<String>,
    hint: impl Into<String>,
) -> crate::Error {
    let payload = codex_proto::ErrorPayload::new(code, message).with_hint(hint.into());
    crate::coded_payload(payload)
}
