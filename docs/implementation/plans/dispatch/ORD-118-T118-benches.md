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

Accepted and implemented on branch `main` (development session, sequential). Persona: Principal
Rust Architect (release bench example, script hygiene) + Principal Data Scientist (N, warm-up,
percentiles, load caveat, baseline honesty).

## RESULT

Implemented T118: `crates/codex-lang/examples/m15_bench.rs` (release in-process harness, no new
dependency), `benches/m15_bench.sh`, `benches/m15_prep.sh`, `benches/M1.5.md`, and raw results
`benches/results/m15-macos-{inproc.json,cli-tiny.json,cli-exit-write.json,meta.txt,time-exit.txt}`.
`tests/M1.5-EXIT.md` T118 row updated, plus the state line/honest-gap/verdict references that
still said "T118 pending" (otherwise contradictory); no other T117 evidence changed. No new crate
dependency, no `unsafe`, no behaviour change to existing commands.

### Numbers (macOS arm64 host, Apple M1, 8 CPUs, macOS 27.3.1, rustc 1.101.0, release)

Host load average during the run: `8.45 7.67 7.48` (8 CPUs; other work on the host — p95/p99 are
noisy and this is recorded as a limit). Raw numbers are in `benches/results/m15-macos-*.json`.

- **In-process** (`m15_bench examples/m15-exit.codex --iterations 100`, 10 warm-up, fake host
  returning the six-file `ls -l` listing and accepting `write_cell`; parse+evaluate includes the
  parse in each timestamp): parse-only **57.83 µs p50** (p95 132.97, p99 147.14, max 165.42);
  parse+evaluate **463.88 µs p50** (p95 524.71, p99 595.46, max 641.38).
- **CLI spawn floor** (`codex run <one-line 1+1>`, hyperfine 30 runs / 5 warm-up, fresh process,
  warm page cache): **2.82 ms p50** (p95 3.45, p99 3.53, min 2.61, max 3.55), median peak RSS
  2.9 MiB. Parse+evaluate is ~0.5 ms of it; process start + clap + print dominates.
- **Exit script end-to-end** (`codex run examples/m15-exit.codex <listing>`, same hyperfine
  settings, `m15_prep.sh` restoring the fish config and deleting `$CODEX_STATE_DIR` before every
  sample, **write included**): **65.06 ms p50** (p95 77.19, p99 82.73, min 53.36, max 84.03),
  median peak RSS 5.7 MiB (`/usr/bin/time -l` one-sample peak 5 963 776 B).
- **Optional**: evaluator step rate 800 009 steps in 20.28 ms = **39 454 419 steps/s**; release
  `codex` binary **5 777 888 B** (5.51 MiB).
- **`--dry-run` exit script not usable as a no-write row**: `codex run --dry-run
  examples/m15-exit.codex <listing>` prints the `bin.ls` plan line then exits 1 with
  `E_NOT_FOUND: last of an empty list` at `17:15` because T115's dry-run host returns an empty
  placeholder for external calls. The CLI exit row therefore measures the real script with its
  durable write included, not a dry-run variant; recorded in `benches/M1.5.md` and the T118 row.

### Method / limits

M1 pattern preserved: hyperfine `--runs 30 --warmup 5 --style basic`, linear-interpolation
percentiles via `benches/pcts.py` and `benches/m1_summary.py`, machine/load facts in
`m15-macos-meta.txt`, prepare resets fixture/state per sample, first run/page-cache discarded by
warm-up, no cache drop. In-process harness is compile-time release with a fake host (no spawn, no
filesystem writes); CLI rows include process spawn; exit row includes the `ls` child and the
durable fish commit (~41 ms p50 in M1, the dominant cost). No spec budget exists for M1.5: this is
a baseline for M2/M3, measured on the host only (no Linux VM started). `m15_bench.sh` records
binary path/bytes/profile; release build commands are in `benches/M1.5.md`.

### Gates

`cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean
(includes the new example); `cargo test --workspace` **551 passed, 0 failed** (unchanged from
T117); `python3 tools/docs/check.py` only the known `Q01` baseline. Committed on `main`; push
blocked by the unattended remote-write guard and reported to the user.
