# ORD-163 — T167: M5.7 — Journal, bars, glyphs, metrics

status: queued · milestone: M5.7 (v0.4, TUI family) · refs: Annex D M5.7 row; R57–R75; spec
§22 (session journal), §21.7 (bars), §21.13 (glyph/border tokens), §21.14 (metric widgets), §21.15
(echo), §21.19; follows ORD-162 (M5.5); deliverable `tests/M5.7-EXIT.md`

## Goal
The **journal** and the instrumented surfaces: session writer (steps, the **8 KiB card**, footer),
session catalog, **preamble query**, find **4th section** (sessions), submission **echo**,
glyph/border tokens, **`@hist` rings** + 3 metric widgets.

## Scope (allowed paths)
`crates/codex-tui/**`, `crates/codex-journal/**` (new crate if the session store warrants it, else
inside codex-tui), `crates/codex-cli/src/{*.rs, tests/*}`, `README.md`, this order,
`plans/NEXT-STEPS.md`, `tests/M5.7-EXIT.md`. No `unsafe`; no `unwrap`/`expect` in library code;
no literal secret-shaped strings; temp state only.

## What to build (Annex D M5.7 row)
1. **Session writer**: steps (what ran, when, result), an **8 KiB card** per session (fixed
   budget: header, steps, footer — truncation rule recorded), footer (exit, duration).
2. **Catalog**: session list/lookup (by id, time, command) from the journal; find's 4th section
   searches sessions (`Ctrl+F` finds it from `fish`).
3. **Preamble query**: the short pre-session lookup that makes the journal useful at start
   (most recent commands relevant to cwd/verb), deterministic and bounded.
4. **Echo** (§21.15): the submission echo of what was run (verbatim command shown, redacted by
   the single scrubber).
5. **Glyph/border tokens** (§21.13) + **`@hist` rings** and **3 metric widgets** (§21.14)
   reading `@hist` rings (cpu at 1 Hz < 1 % cost).
6. **Crash tolerance**: a SIGKILL mid-session leaves a readable prefix (append-only write).

## Acceptance (Annex D M5.7)
1. a 200-step session replays from its card alone;
2. `Ctrl+F` finds a session from `fish` (4th section);
3. a SIGKILL mid-session leaves a readable prefix;
4. the cpu widget at 1 Hz costs < 1 %;
5. the ASCII profile renders every screen;
6. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged); `tests/M5.7-EXIT.md`;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK
