# ORD-109 — T109: `benches/M1` — plan+validate, durable commit, rollback on macOS and the Linux VM

status: queued for the development session · milestone: M1 · refs: M1-DoR D9 + T109; spec NFR3
(plan+validate ≤ 5 ms; durable commit ≤ 50 ms p50 / ≤ 250 ms p99; single-cell mutate commits
synchronously), §24.2, Annex D M1 ("bench numbers in `benches/`"); M0 precedent `benches/M0.md`,
`benches/m0_bench.sh`, `benches/pcts.py`

## Goal
The M1 numbers: how long `plan_write` + `validate` take in-process, what a durable `codex set`
costs end-to-end through the CLI, what rollback costs, on this host **and** on
`codex-ubuntu-26.04` — and **`cargo test --workspace` green on Linux** (the committer's Linux
metadata path has never run). `benches/M1.md` with raw hyperfine JSON; `tests/M1-EXIT.md` row 2
filled in.

## Scope (allowed paths)
`benches/**`, `crates/codex-write/examples/**`, `tests/M1-EXIT.md`, `crates/**/tests/**` (Linux
gating fixes only if a test fails on the VM), `crates/codex-write/src/**` or `crates/codex-formats/src/**`
**only** for an obvious measured inefficiency or a real Linux bug (say so in RESULT; no redesign),
root `Cargo.toml` / `Cargo.lock`, this order file, one line in `plans/NEXT-STEPS.md`.

## What to build

1. **In-process gate bench** — `crates/codex-write/examples/bench_gate.rs`: loop `plan_write`
   (and `validate` inside it) N times (N ≥ 500, `--release`) against copies of fixtures at three
   sizes: the golden `config.fish` (~1.5 KB), a generated ~100 KB fish config, a generated ~1 MB
   fish config (many `set -gx V<i> "x"` lines, plus a toml/json pair at ~100 KB if cheap); report
   p50/p95/p99 in µs as one JSON line per size (no new dependency; std timing; warm-up discarded).
   This is the number to compare with the **≤ 5 ms p50** budget (NFR3's synchronous ack).
2. **CLI end-to-end harness** — `benches/m1_bench.sh` (hyperfine, same style as `benches/m0_bench.sh`,
   `pcts.py` for percentiles), all inside a temp `HOME`/`XDG_CONFIG_HOME`/`CODEX_STATE_DIR`:
   - `dry-run` — `codex set <addr> = <value> --dry-run` (plan+validate **plus** process spawn; the
     spawn floor from M0 is ~2.6 ms macOS — report it as its own row so the in-process number is
     the budget one);
   - `commit` — `codex set <addr> += <path>` on the golden `config.fish`, hyperfine `--prepare`
     restoring the fixture and resetting `CODEX_STATE_DIR` (state written: epoch+history+snapshots;
     say in `M1.md` what is warm and what is cold per run);
   - `commit-toml` / `commit-json` — one row each for the other formats;
   - `rollback-cell` — prepared state with one append committed, then `codex rollback <addr>`;
   - `rollback-file` — prepared state + a third-party edit, then `codex rollback --file <file>@<hash>`;
   - raw JSON in `benches/results/m1-<host>-<bench>.json`.
3. **Runs**:
   - **Host** (macOS arm64): note the load — the ultra GPU job is running (do not stop it); record
     `uptime` / load average next to the numbers and say the numbers are under load (as M0 did).
   - **VM `codex-ubuntu-26.04`** (aarch64, 4 CPU/4 GiB): `limactl start codex-ubuntu-26.04`; tar-copy
     the repo excluding `data/`, `target/`, `.git/`; build with the rustup 1.101 toolchain already
     installed in the VM's `~/.cargo/bin` (T6) or install it there; `cargo test --workspace`
     **must be green on Linux** (if a test fails: fix the test's platform assumption under
     `crates/**/tests/**`, or a real Linux bug in `src/**` with a note; anything that cannot run
     in the VM is `#[cfg]`-gated in tests with a recorded reason); then run `m1_bench.sh` + the
     in-process example; record; **`limactl stop codex-ubuntu-26.04`** afterwards.
4. **`benches/M1.md`**: tables per bench with p50/p95/p99 (ms), size, host/VM, load; verdict against
   NFR3 (plan+validate p50 ≤ 5 ms; durable commit p50 ≤ 50 ms / p99 ≤ 250 ms); what is inside
   the measured path (lock, CAS read, temp write+metadata, F_BARRIERFSYNC/fdatasync, two
   snapshots, renameat, dir F_FULLFSYNC/fsync, verify re-read, epoch+history append); which parts
   are warm/cold; raw JSON file names; how to rerun. A missed budget is reported honestly with
   the measured value and where the time goes — do not hide or re-tune the budget.
5. **`tests/M1-EXIT.md`** row 2 filled with the numbers/paths; R8 timing row updated.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green on macOS; `cargo test --workspace` green on the VM (or the exact failure recorded if a
platform limitation is real); benches committed (`benches/M1.md`, `benches/m1_bench.sh`,
`benches/results/m1-*.json`, example); VM stopped; no `unsafe` added; no new production dependency;
append `## ACK` / `## RESULT` (decisions: hyperfine `--prepare` setup, what the in-process bench
measures, VM findings incl. any Linux test fixes); commit + push `main` (the researcher pushes if
refused unattended).

Executor: the **development** session, working sequentially in the main checkout on branch `main`;
persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`.
Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running in the background (do not touch); colima/
dockhand running (do not touch); VM `codex-ubuntu-26.04` stopped at dispatch — start it for this
order and stop it again; repo `main` at `e75f658` (T108) — 388 tests green; never touch the user's
real `~/.config/fish` or the real state dir.

## ACK
