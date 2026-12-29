# ORD-001 — T1: Cargo workspace + CI

status: done · milestone: M0 · dispatched: 2026-12-29 (via handover prompt) · commit: `3957a03`

## Scope (as executed)
Root `Cargo.toml` (resolver 3, edition 2024, rust-version 1.101, MIT OR Apache-2.0, workspace lints),
`crates/codex-proto`, `crates/codex-graph`, `crates/codex-cli` (bin `codex`) as stubs,
`rustfmt.toml`, `.github/workflows/ci.yml` (fmt --check, clippy -D warnings --all-targets, test,
build on 1.101.0).

## RESULT
- commit `3957a03` chore(m0): cargo workspace + CI (T1).
- verified: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, `cargo build` green; `./target/debug/codex` prints `codex 0.0.1`.
- notes from the implementation session (fixed by the research session, not deferred):
  §7.9 is *Components* — the error taxonomy is **§17.3** (M0-DoR + handover corrected);
  root `README.md` rewritten to the post-reorg layout.
