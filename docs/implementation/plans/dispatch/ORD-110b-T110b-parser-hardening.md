# ORD-110b — T110b: `codex-lang` parser hardening from the fuzz artifacts

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D1; ORD-110 RESULT
(the crash list); spec §J.1 INV11; T5 precedent (fuzz-found parser bugs fixed with regression tests)

## Goal
T110's first 10-minute fuzz run of `parse_lang` found crashes (artifacts in
`fuzz/artifacts/parse_lang/`, names listed in ORD-110's RESULT). Triage every artifact to a fix,
pin each as a regression test / curated seed, and get a **10-minute clean fuzz run**.

## Scope (allowed paths)
`crates/codex-lang/**`, `fuzz/**` (targets, curated seeds), this order file, one line in
`plans/NEXT-STEPS.md`. Other crates read-only; no new production dependency.

## What to do
1. For each artifact in `fuzz/artifacts/parse_lang/` (and any new one the runs produce):
   `cargo fuzz tmin parse_lang <artifact>`; reproduce with `cargo test`/a small harness; classify
   (panic vs stack overflow vs hang vs bound) and **fix the parser** so that the input either
   parses or returns `E_PARSE`/`E_ENCODING`/`E_TOO_LARGE` — never a panic, never a hang, never
   unbounded memory; keep the depth bound (64) and the 4 MiB cap.
2. Add every minimized artifact to the curated seed corpus (`fuzz/seeds/parse_lang/` or the path
   T110 chose) and a named regression test in `crates/codex-lang/tests/` for each distinct bug.
   `tests/seeds.rs` must stay green (every curated seed parses + canonical round-trip idempotent
   or is documented as an expected `E_PARSE` seed with the expected code).
3. Re-run `cargo +nightly fuzz run parse_lang -- -max_total_time=600` until **one full 10-minute
   run is clean** (or the remaining artifacts are documented with a reason); record runs,
   execs/s, cov, ft.
4. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace` green.
5. Append `## ACK` / `## RESULT`: per-artifact table (artifact, class, fix commit line, test
   name), the clean fuzz numbers, anything deferred with its reason. Commit + push `main` (the
   researcher pushes if refused unattended).

## Acceptance
No artifact left un-triaged; each fix has a regression test; curated seeds green; 10-min fuzz
clean (or documented remainder); workspace green; fmt/clippy clean; no `unsafe`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64; repo `main` after T110; `cargo +nightly fuzz` via the rustup nightly
proxy (`PATH=/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH`, run from `fuzz/`); the
libFuzzer working corpus is generated — do not commit it.

## ACK
