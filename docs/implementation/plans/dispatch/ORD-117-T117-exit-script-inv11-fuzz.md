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

Accepted and implemented on branch `main` (development session, sequential). Persona: Principal
Rust Architect (writer/parser fixes from fuzz artifacts, INV11 test harness) + Principal Data
Scientist (fuzz attempts, statistics and honest gaps).

## RESULT

Implemented T117: `examples/m15-exit.codex`, `crates/codex-cli/tests/exit_script.rs`,
`crates/codex-lang/tests/inv11.rs`, `tests/M1.5-EXIT.md`, three small parser/writer fixes found by
fuzzing (`crates/codex-lang/src/{writer.rs,parser.rs}` + seeds 36–38 + 3 regression tests in
`crates/codex-lang/tests/fuzz_regressions.rs`). No new dependency, no new `unsafe`, no behaviour
change to existing commands (the parser Eof break turns a hang into `E_PARSE`; the writer changes
only canonical output that failed the round-trip property).

### Exit script (`examples/m15-exit.codex`, 21 lines incl. shebang/comments)

- L0/L1 only, deterministic: `args[0]` is the directory; `bin.ls(-l, dir).lines()` are parsed by
  one regex literal `^-.*?\s+(\d+)\s+\S+\s+\S+\s+(\d+)\s+\S+\s+\d+\s+\S+\s+(.+)$` into Map records
  `{ name: m[3], size: parse.json(m[2]) }` (links, size, name; `parse.json` converts the size
  text to Int); `sort(by = f => f.size)` ascending; regex filter `/\.log$/` with truthiness of
  `re_match` (List non-empty → true, Null → false); `set shell.fish.config.paths += largest.name`
  writes the largest matching name through the M1 write gate (the same address `codex set` uses);
  final expression `logs |> map(f => f.name)` prints the filtered names smallest-to-largest.
- `crates/codex-cli/tests/exit_script.rs::m15_exit_script_lists_sorts_filters_writes_and_rolls_back`:
  temp HOME/XDG/state, six fixture files (10/30/60/100/5/200 B) + fish config with top/trailing
  comments; asserts stdout `small.log\nspaced name.log\nlarge.log\nbiggest.log\n`, comments intact,
  `set -gx PATH /usr/local/bin /usr/bin /bin biggest.log`, exit 0, `CODEX_STATE_DIR/epoch` and a
  snapshot exist, and `codex rollback shell.fish.config.paths` restores the exact original file.
  Green in 0.46 s.

### INV11 corpus (`crates/codex-lang/tests/inv11.rs`, 9 tests, 0.04 s harness / 1.59 s wall)

Depth (unbounded recursion, default depth 64), steps (`while true`, 10×10×10 loop bomb), list heap
(`xs = xs + xs`, cap 4 096), string doubling (`s = s + s`, cap 4 096), map nesting (`m = {x: m}`,
cap 4 096; accounted heap ≤ cap in each), tiny 20 ms deadline (generous loop), deep expression
nesting (300 parens / 2 000-term `+` chain → `E_PARSE` "nesting too deep" with span, no panic;
20 nested parens evaluates), reasonable exit-script logic under the default budget (steps < 100 000,
heap < 32 MiB) and determinism (identical `ProgramOutcome` twice for every deterministic case;
deadline compared by `E_BUDGET` code because wall-clock steps vary). Existing `eval.rs::inv11_*`
tests stay green.

### Fuzz (all attempts recorded; `-print_final_stats=1`)

- **Attempt 1** `parse_lang -max_total_time=3600`: 42 s, 4 913 execs, 2 456 exec/s, cov 4 037,
  ft 12 345, corpus 2 024/13 465 B, 0 new units, peak RSS 59 MB; crash `crash-c385f17e`
  (`{ha9;{haaa}<0;a}` — a block containing `{haaa} < 0` was wrapped in `(...)` by `redirect_like`
  and reparsed as a map). Fixed: `redirect_like` grouping excludes Block/Map (`block_like`),
  seed-36, regression `block_containing_an_inner_redirect_is_not_grouped_into_a_map`.
- **Attempt 2** `parse_lang -max_total_time=3558`: 73 s, 401 685 execs, 7 876 exec/s, cov 4 338,
  ft 25 332, corpus 4 870/868 KB, 310 new units, peak RSS 418 MB; crash `crash-91c7d47d`
  (`(ggg:V>w)=>g` — single-param lambda shorthand dropped its annotation). Fixed: shorthand
  requires `annotation.is_none()`, seed-37, regression
  `single_param_lambda_keeps_its_annotation_in_canonical_form`.
- **Attempt 3** `parse_lang -max_total_time=3485`: 1 825 s, 1 030 808 execs, 571 exec/s, cov 4 407,
  ft 25 557, corpus 4 905/861 KB, 788 new units, peak RSS 461 MB; timeout `timeout-a4786b2c`
  (48 B unclosed param annotation whose annotation scan consumed ``=>PW`` and spun on Eof).
  Fixed **after** attempt 3: `TokenKind::Eof => break` in the annotation loop, seed-38, regression
  `unclosed_param_annotation_ends_at_eof_instead_of_looping` (asserts < 2 s). Attempts are capped
  at three by the order, so no fourth `parse_lang` run was started; **no single clean 1-hour run
  was achieved** (cumulative 1 940 s; all three artifacts fixed and pinned, reported honestly).
- **`parse`** `-max_total_time=600`: **clean**, exit 0, 601 s, 8 808 091 runs, 14 655 exec/s,
  cov 1 865, ft 9 688, corpus 2 328/164 KB, 14 964 new units, peak RSS 546 MB.
- **Roundtrip proptest** `PROPTEST_CASES=4096 cargo test -p codex-lang --test roundtrip`: 4 passed
  in 3.23 s (rerun after the writer fixes).

### Docs / tests / gates

`tests/M1.5-EXIT.md` maps the Annex D M1.5 row, DoR exit criteria 1–5, R31/R32/R34/R42, INV11,
the fuzz table, T110–T118 status/SHAs, the decisions index, honest gaps and the verdict. Workspace:
**551 passed, 0 failed** (538 prior unchanged + 9 `inv11` + 1 `exit_script` + 3 fuzz regressions);
`cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean;
`python3 tools/docs/check.py` only the known `Q01` baseline. Committed on `main`; push blocked by
the unattended remote-write guard and reported to the user.
