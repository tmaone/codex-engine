# ORD-006 — T6: benches — cold start ≤ 80 ms p95 on macOS + ubuntu-26.04 VM

status: queued for the development session · milestone: M0 · refs: M0-DoR D6 + T6; Annex
I.2 budget; exit criterion of M0

## Goal
Measure the two M0 commands cold and put the numbers in `benches/M0.md`.

## Scope (allowed paths)
`benches/**` (scripts + M0.md), this order file, one line in `plans/NEXT-STEPS.md`, small fixes in
`crates/**` only if a measurement exposes an obvious waste (record it).

## What to do
- Script: `hyperfine` (or criterion) over `codex get env.PATH --json` and
  `codex tree fs.~ --depth 2`; **cold** = fresh process per run; 20 runs; report p50/p95 and the
  exact command, build profile (release), host facts.
- macOS: this host. Linux: start `limactl start codex-ubuntu-26.04` (cargo 1.101 is provisioned in
  it), get the repo in the VM (`limactl shell …`; the home mount may expose `/Users/mds/codex-engine`
  directly — check; otherwise `tar` the repo *without* `data/` and untar inside), build release there,
  measure, then `limactl stop codex-ubuntu-26.04`.
- Report both hosts in `benches/M0.md`; if p95 > 80 ms on either, say why and what the next lever is.

## Acceptance
`benches/M0.md` with real numbers + commands; VM stopped afterwards; append `## ACK` / `## RESULT`;
commit + push `main`.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.

## ACK
accepted — 2026-12-29, development session (mode: implement + verify). Scope as written:
`benches/**`, this order file, one line in `plans/NEXT-STEPS.md`, and the one small `crates/**`
fix the measurement exposed. ACK recorded with RESULT in the same commit.

## RESULT
commits `b2b36fe` (code: lazy `bin` index) and `cabbfd0` (benches: scripts, raw exports, `M0.md`)
on `main`; this RESULT rides in the docs commit after them.

**Verdict: the M0 budget (Annex I.2, p95 ≤ 80 ms cold) holds on both hosts.**
p95: macOS `get env.PATH --json` **4.95 ms**, `tree fs.~ --depth 2` **43.83 ms**; Ubuntu 26.04 VM
**0.62 ms** / **2.63 ms**. `benches/M0.md` has the tables, method, host facts and raw JSON in
`benches/results/`.

**What was delivered**
- `benches/m0_bench.sh <label> [binary] [out-dir]` — hyperfine, 20 runs, 3 warmup, fresh
  process per run (hyperfine 2.x default is direct exec, no shell), `--export-json` per command;
  runs `get env.PATH --json`, `tree fs.~ --depth 2`, and `--version` as the spawn-floor context.
- `benches/pcts.py` — p50/p95 (linear interpolation over the 20 sorted samples) and peak RSS
  from the exported JSON; reads hyperfine schema v1 (`times`) and v2 (`measurements`).
- `benches/results/{macos,linux}-{get-env-path,tree-fs-depth2,context-version}.json` plus
  `{macos,linux}-fixture-1000.json` (a same-tree comparison: 1000-file directory, `--depth 1`,
  macOS p95 22.47 ms vs VM 4.49 ms).
- `benches/M0.md` — the report.

**Host facts** — macOS 27.3.1 (26C91), Apple M1, 16 GB, arm64, rustc/cargo 1.101.0, hyperfine
2.0.0 (Homebrew), **host not idle**: load average 5.4/6.3/7.5 (ultra job) during the run, so the
numbers are pessimistic. VM `codex-ubuntu-26.04`: kernel 7.0.0-56-generic aarch64, 4 vCPU,
3.8 GiB, rustc/cargo 1.101.0, hyperfine 1.19.0 (apt).

**The one code fix the measurement exposed** — `crates/codex-graph/src/bin.rs`: `Graph::host()`
built the `bin` `$PATH` index eagerly (~2,000 `stat`s) on every command. `BinResolver` now keeps
`dirs` and builds the index lazily in a `OnceLock` on first use (`scan` split into `dedupe_dirs`
+ `build_index`; behaviour otherwise unchanged, all T3 tests pass). Host p50 before → after:
`get env.PATH --json` 27.4 → 3.52 ms; `tree fs.~ --depth 2` 79.0 → 39.50 ms. The ~20 ms cost
moves to the first `bin.*` command as intended (`codex get bin.rg --json` ≈ 28 ms mean).

**Notes for the researcher**
1. **VM toolchain** — `codex-ubuntu-26.04` has apt `cargo 1.93.1`, which refuses the workspace's
   `rust-version = "1.101"`; the bench installed rustup + toolchain 1.101.0 into `~/.cargo`
   inside the VM (not provisioned). Worth provisioning 1.101 in the VM image, or stating in
   future orders that the VM build needs rustup. Also the VM has **no home mount** (`/Users/mds`
   does not exist in it); the repo was copied as a tar without `data/`, `target/`, `fuzz/target`,
   `.git` into `~/codex-engine`.
2. **VM lifecycle** — started with `limactl start codex-ubuntu-26.04`, stopped afterwards
   (`limactl list` → `Stopped`); hyperfine installed in the VM with apt (`hyperfine 1.19.0`);
   rustup toolchain added to the VM (`~/.cargo`, `~/.rustup`) — the VM's disk grew a little.
3. **Not like-for-like** — the two `fs.~` trees differ (host home: 739 lines at `--depth 2`,
   19 top-level entries, ~/Library 20 GB; VM home: 160 lines). The fixture row in `M0.md` is the
   same-tree comparison.
4. **Next lever (not needed for the budget)** — `tree fs.~ --depth 2` on macOS is dominated by
   ~470 `lstat`s + `Cell` construction (~16 µs/cell: a dozen `FacetMap` inserts and path strings
   per child; `/usr/bin/find ~ -maxdepth 2` alone took 11 ms, `-maxdepth 3` 83 ms on the
   contended host). If headroom is ever wanted: a listing-only cell path in `children` (only
   kind/size/mtime), deferring `@desc`/`@ext` to `facets()`. 36 ms of headroom now; no change
   made.
5. `crates/codex-graph` change is one file (`bin.rs`); no API change (`BinResolver::new`,
   `from_env`, `from_path_var`, `lookup`, `len`, `is_empty`, `dirs` unchanged).

**Next step**: ORD-007 (T7 fixtures + golden files) / ORD-008 (D8 records); the 1-hour fuzz run
and the folding of records remain with the researcher.
