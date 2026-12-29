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

## ACK

Mode: **Principal Rust Architect** (Principal Data Scientist for the bench methodology). Scope as ordered: `benches/**`, `crates/codex-write/examples/**`, `tests/M1-EXIT.md`, `crates/codex-formats/src/**` for two measured inefficiencies (listed in RESULT), this order file, one `NEXT-STEPS.md` line. No new dependency; no `unsafe`; VM started and stopped.

## RESULT

Mode: **Principal Rust Architect**. Delivered `crates/codex-write/examples/bench_gate.rs`, `benches/m1_bench.sh`, `benches/m1_prep.sh`, `benches/m1_summary.py`, `benches/M1.md`, raw JSON `benches/results/m1-{macos,linux}-{dry-run,commit,commit-toml,commit-json,rollback-cell,rollback-file,gate}.json` + `m1-{macos,linux}-load.txt`; `tests/M1-EXIT.md` rows 2/4/5 + R8 filled. Host fmt/clippy clean, **388 tests green**; VM **388 tests green**, stopped (`limactl list` → Stopped). `git push` is refused unattended — the researcher pushes (commits are local on `main`).

### Numbers (details and path breakdown in `benches/M1.md`)
- **In-process gate (plan+validate), p50** — budget ≤ 5 ms: fish 619 B 0.52 ms host / 0.39 ms VM; toml 496 B 0.13 / 0.08 ms; json 306 B 0.058 / 0.024 ms → **pass**. Stress sizes **miss and are reported as measured**: fish 89 KB 251 ms p50/p95 265/p99 270 (VM 197/216/222), fish 939 KB 2.00 s/2.93/2.93 (VM 2.25/2.36/2.43), toml 63 KB 187/196/201 ms (VM 154/165/183), json 83 KB 179/194/201 ms (VM 143/157/162).
- **Durable commit, CLI e2e, p50/p95/p99** — budget ≤ 50 p50 / ≤ 250 p99: host fish 41.40/49.96/52.47 ms, toml 38.62/42.88/52.26, json 40.12/44.35/46.97, rollback-cell 24.27/26.22/26.97, rollback-file 38.47/44.73/51.72, dry-run 6.25/7.59/7.80; VM fish 1.20/1.58/1.61, toml 0.82/1.01/1.13, json 0.70/0.94/1.30, rollback-cell 1.60/1.77/2.00, rollback-file 0.77/1.13/1.18, dry-run 1.00/1.13/1.43 ms → **pass both hosts**. Host measured under load (ultra GPU job; load 7.44/7.57/7.74 at start decaying to ~5.5 on 8 cores), VM idle (0.06).

### Decisions
1. **What the in-process bench measures** — `plan_write` (gate resolve + read + adapter parse + adapter plan + splice + adapter validate W1–W6/W2 + request W2) on a temp file, `Instant` per iteration, 20 warm-up discarded, sorted linear-interpolation percentiles, one JSON line per case; the planned value differs from the cell so INV1 never short-circuits. Cases: fish 619 B (golden), fish 89 KB (5,000 stmts), fish 939 KB (50,000), toml 496 B + 63 KB, json 306 B + 83 KB. Default **500 iterations**; **30 for the >500 KB case** (500 × 2.0 s ≈ 17 min host / 19 min VM — documented in `M1.md`); `--iterations N` overrides.
2. **`--prepare` setup** — `benches/m1_prep.sh <mode>` restores the three fixtures into `$M1_WORK/xdg` (`golden_config.fish`, `tests/fixtures/write/{config.toml,pretty.json}`), deletes `$M1_WORK/state` (cold state dir per run), and for rollback rows commits one deterministic append (`--json` → old hash; `rollback-file` also edits `EDITOR` line and writes `path@hash`); harness exports temp `HOME/XDG_CONFIG_HOME/CODEX_STATE_DIR` and `CODEX_AGENT=m1bench`, never the real ones; `--runs 30 --warmup 5`, binary executed directly (no shell); load recorded via `date/uname/uptime/cpus`. Warm: OS page cache; cold: process, state dir, snapshots/history.
3. **In-scope `codex-formats` fixes (two measured inefficiencies, no redesign)** — (a) fish value view built with `HashMap` + ordered list instead of a `codex_proto::Map` updated per statement, `cell_span` via precomputed last-writer indices (was O(n²) in statements); (b) `Document` keeps the fish `HashMap`-indexed value view (ordered `DataValue::Map` materialised only if `value()` is called) and the `parse` `Analysis` reused by plan/W2/anchor resolution; plus a single-slot thread-local memo of the last fish parse keyed by exact bytes (gate + validate parse the same old/new bytes twice each → 4 → 2 tree-sitter passes per plan). Measured: fish 89 KB 1.86 s → 0.29 s. **Remaining, not done** (out of scope): `codex_proto::Map` is a `Vec` with linear insert — follow-up recommendation to index it.
4. **VM findings** — `limactl start codex-ubuntu-26.04`, source tar (`Cargo.toml Cargo.lock .gitattributes crates tests benches tools`; no data/target/.git/fuzz), rustup 1.101.0 in `~/.cargo/bin` (hyperfine 1.19.0, python 3.14.4). `cargo test --workspace` **388 passed, 0 failed** — committer Linux metadata path exercised green, no test skipped/`#[cfg]`-gated. First run's 2 `fixtures_golden` failures were macOS `tar` AppleDouble `._*` sidecars extracted as real files into the fixture HOME (7 entries); moved out, re-ran green with **no code change** (not a Linux bug). VM stopped afterwards.
