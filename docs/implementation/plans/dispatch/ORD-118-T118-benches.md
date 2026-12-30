# ORD-118 — T118: M1.5 benches — exit-script parse+evaluate time, `codex run` spawn floor

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D9; `benches/M1.md`
(the M1 pattern: `m1_bench.sh`, `pcts.py`, `results/`); `tests/M1.5-EXIT.md` (T118 row)

## Goal
A small, honest M1.5 bench sheet in the M1 style: **parse + evaluate time of
`examples/m15-exit.codex`** and the **`codex run` spawn floor**, with percentiles and the machine
recorded; a short `benches/M1.5.md` with the numbers and a one-line reading (no spec budget exists
for M1.5 — record the baseline for the M2/M3 comparisons and say so).

## Scope (allowed paths)
`benches/**` (new `m15_bench.sh`, `benches/M1.5.md`, `benches/results/m15-*.json`),
`tests/M1.5-EXIT.md` (the T118 row only), this order file, one line in `plans/NEXT-STEPS.md`.

## What to measure

1. **Exit script, in-process** (a small Rust bench binary or a `#[test]`-style harness compiled in
   release, or `cargo bench`-free: a `benches/` script invoking a release build of a tiny binary
   in `crates/codex-lang/examples/` if needed — keep it in `benches/` or `examples/` per the repo
   rule): parse `examples/m15-exit.codex` only; parse + evaluate (with a `Ctx` with a fake host or
   the real CLI host in `--dry-run` mode); report p50/p95/p99 of N = 50+ runs in release mode.
2. **`codex run` end-to-end** (the spawn floor): time `codex run <tiny script>` (e.g. a one-line
   `1 + 1` script) from a warm shell — p50/p95 of N = 30 runs (process start + parse + eval +
   print), and the same for the exit script in `--dry-run` against a temp HOME fixture (so the
   write is not included, or with it, say which). Record the binary size and whether it is
   release; note the first-run page-cache effect (discard the first run or report cold vs warm).
3. **Optional, cheap**: evaluator step rate on a simple loop (steps/s in release) and peak RSS of
   the exit-script run (`/usr/bin/time -l` on macOS), recorded.
4. **`benches/M1.5.md`**: the machine (arm64 Mac, chip, macOS, rustc), the table, the method
   (commands, N, warm-up), one paragraph reading: what the numbers mean for the M2/M3 design (e.g.
   is parse+evaluate of a 20-line script in the sub-millisecond range; what dominates the spawn
   floor: process start or evaluation), and the honest limits (no spec budget for M1.5; VM vs
   host differences if any). Update the T118 row in `tests/M1.5-EXIT.md` from "pending" to the
   evidence line.
5. Gates: fmt/clippy/test unchanged; `## ACK` / `## RESULT` (the numbers summary); commit + push
   `main`.

## Acceptance
`benches/M1.5.md` + `benches/results/m15-*.json` committed with reproducible commands; the
numbers plausible and consistent with `benches/M1.md`'s method; workspace green; no new
dependencies in crates (bench-only crates allowed only if tiny and justified); no `unsafe`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `f9278f3` (T117) — 551 tests green; CI runs
ubuntu + macOS + docs.

## ACK
