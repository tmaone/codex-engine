# ORD-117 — T117: the exit script, the INV11 corpus, the 1-hour fuzz run, `tests/M1.5-EXIT.md`

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D8 + Annex D M1.5;
spec §J.1 INV11, §8.7 (L0/L1), §8.13 (fn mounts); ORD-110c RESULT (no clean 600 s `parse_lang`
run yet), ORD-112 (budget), ORD-114/115/116 (stdlib, `codex run`, `set`)

## Goal
Close the M1.5 evidence: `examples/m15-exit.codex` running end-to-end in a temp HOME (lists a
directory, sorts by size, filters with a regex, writes a value through the gate — fish config
edited, comments intact, exit 0), the INV11 adversarial/property corpus, a **clean 1-hour
`parse_lang` fuzz run** (plus `parse`), and `tests/M1.5-EXIT.md` mapping the Annex D M1.5 exit
criteria to evidence. No new features beyond what the script needs; benches are T118.

## Scope (allowed paths)
`examples/**` (new), `tests/M1.5-EXIT.md` (new), `crates/codex-lang/tests/**`,
`crates/codex-cli/tests/**`, `fuzz/**`, `crates/codex-lang/src/**` / `crates/codex-cli/src/**`
only for small fixes the corpus uncovers, this order file, one line in `plans/NEXT-STEPS.md`.

## What to do

1. **`examples/m15-exit.codex`** — ~20 lines, commented in our voice, L0/L1 only: list a
   directory (e.g. `bin.ls(-l, dir)` lines parsed, or another argv-only call), build records
   with size/name, **sort by size** (`sort(by = …)`), **filter with a regex** (`re_match` or
   `filter(p)`), and **write a value through the gate** (`set config."…/config.fish".<path>` or
   `set shell.fish.config.paths += …`) — the value derived from the listing (e.g. the largest
   matching file's name appended to a list). Keep the script deterministic and readable; it is
   documentation as much as a test. A CLI test (`codex-cli/tests/exit_script.rs`) runs the built
   binary in a temp HOME with a fixture directory (files of known sizes) and a fish config with
   comments: asserts the printed result is the expected sorted/filtered list, the fish config was
   edited with comments intact and the expected value, exit 0, the state dir has the epoch, and
   `codex rollback <addr>` restores the file.
2. **INV11 corpus** (`crates/codex-lang/tests/inv11.rs` or an extension of `tests/eval.rs`):
   each adversarial program runs under a `Ctx` budget and must return `E_BUDGET` quickly and
   deterministically, never panic, never allocate past the cap: unbounded recursion (depth),
   `while true {}` (steps), nested-loop step bomb, heap bomb (`xs = xs + xs` in a loop), string
   blowup (doubling concatenation), map blowup, deep nesting of expressions, tiny deadline
   (generous loop, 20 ms) → deadline budget; determinism: every program run twice yields the
   identical value/error; a "reasonable program" (the exit script's logic) finishes within the
   default budget. Record the wall time of the corpus in RESULT.
3. **Fuzz** (the T110c carry): `cargo +nightly fuzz run parse_lang -- -max_total_time=3600` — the
   **clean 1-hour run**; if it crashes: fix only small issues (≤ ~20 lines) with a seed +
   regression test + artifact recorded, and rerun for the remaining time (at most 3 attempts
   total, record every attempt's runs/execs/s/cov/ft/corpus); then `cargo +nightly fuzz run parse
   -- -max_total_time=600` for the other target. If a crash is not small, stop and report the
   artifact honestly rather than forcing it. Also bump the roundtrip proptest once
   (`PROPTEST_CASES=4096 cargo test -p codex-lang --test roundtrip`) and record the result.
4. **`tests/M1.5-EXIT.md`**: a table mapping each Annex D M1.5 exit row to its evidence (test
   name / command / file:line, numbers), the task list T110–T118 with status and SHAs, the
   decisions index (D-records or RESULT pointers), the honest gaps (fuzz attempts, `each`
   unimplemented, read-only trio scope, any Q open), and a one-paragraph verdict. Keep it factual;
   the researcher signs off in `M1.5-RESULTS.md` afterwards.
5. Gates: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace` green (538 prior tests unchanged); `## ACK` / `## RESULT`; commit +
   push `main`.

## Acceptance
The exit script runs green in a temp HOME and the rollback restores it; INV11 corpus green and
fast; the 1-hour `parse_lang` run reported honestly (clean or with artifacts fixed/reported) and
`parse` 10 min; `tests/M1.5-EXIT.md` complete with the table; workspace green; fmt/clippy clean;
no `unsafe`; no behaviour change to existing commands.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101 (+ nightly for fuzz); repo `main` at `fc7fd3d` (T116) — 538
tests green; `fuzz/` has `parse` and `parse_lang`; CI runs ubuntu + macOS + docs.

## ACK
