//! cargo-fuzz target `parse` (M0-DoR D5, ORD-005).
//!
//! Arbitrary bytes are read as UTF-8 text and pushed through the three M0 entry points —
//! `parse_path`, `parse_expr`, `parse_facet_request`. Invalid UTF-8 is ignored (the CLI
//! arguments are always UTF-8). The invariants:
//!
//! - never panic (any `Result` is fine; a panic aborts the fuzz process);
//! - a successful parse's canonical text must re-parse, and write the same text again.
//!
//! A crash artifact lands in `fuzz/artifacts/parse/` (git-ignored).

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };

    let _ = codex_proto::parse_path(text);
    let _ = codex_proto::parse_facet_request(text);

    if let Ok(path) = codex_proto::parse_path(text) {
        let rendered = path.to_string();
        let again = codex_proto::parse_path(&rendered).expect("canonical path must re-parse");
        assert_eq!(
            again.to_string(),
            rendered,
            "canonical path must be stable under re-parsing"
        );
    }

    if let Ok(expr) = codex_proto::parse_expr(text) {
        let rendered = expr.to_string();
        let again = codex_proto::parse_expr(&rendered).expect("canonical expr must re-parse");
        assert_eq!(
            again.to_string(),
            rendered,
            "canonical expr must be stable under re-parsing"
        );
    }
});
