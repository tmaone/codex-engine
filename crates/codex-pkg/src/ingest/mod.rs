//! Per-manager catalogue ingests (§13.5; M8.0-DoR D5; ORD-143).

pub mod alpine;
pub mod arch;
pub mod brew;
pub mod debian;
pub mod nix;

use std::collections::BTreeSet;

use serde_json::Value;

/// Collect string values from a JSON value that may be a string, an array, or absent.
fn strings_from(value: Option<&Value>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_strings(value, &mut out);
    dedupe(out)
}

fn collect_strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_strings(item, out);
            }
        }
        _ => {}
    }
}

fn dedupe(values: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_string()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

/// Strip a version constraint from a dependency token (`foo>=1.2`, `foo (= 1)`, `foo:any`).
fn strip_version_constraint(token: &str) -> String {
    let without_arch = token.trim().split(':').next().unwrap_or(token).trim();
    let name = without_arch
        .split(['(', '[', '<', '>', '='])
        .next()
        .unwrap_or("")
        .trim();
    name.trim_end_matches(',').trim().to_string()
}

/// Normalise a list of dependency lines/tokens with the shared constraint stripper.
fn dependency_list<'a>(items: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out = Vec::new();
    for item in items {
        let name = strip_version_constraint(item);
        if !name.is_empty() {
            out.push(name);
        }
    }
    dedupe(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_debian_and_alpine_constraints() {
        assert_eq!(strip_version_constraint("libc6 (>= 2.39)"), "libc6");
        assert_eq!(strip_version_constraint("foo:any"), "foo");
        assert_eq!(strip_version_constraint("busybox>=1.36"), "busybox");
    }

    #[test]
    fn strings_from_flattens_and_dedupes() {
        let value = serde_json::json!(["a", ["b", "a"], 3, "", " b "]);
        assert_eq!(strings_from(Some(&value)), vec!["a", "b"]);
    }
}
