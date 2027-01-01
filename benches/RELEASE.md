# Release measurements — cold start (Annex I: ≤ 80 ms for `codex get`)

Measured by `python3 benches/startup_bench.py --runs 20` on the release binary
(`cargo build --release -p codex-cli`), 20 runs per command after a 2-run page-cache warm-up, one
fresh process per run, `TERM=dumb LC_ALL=C` (see the script for the exact environment).

**macOS host** (the development machine): Darwin 27.3.0, arm64 (Apple M1, 16 GB), macOS 27.3.1.
**Commit**: the T189 release-candidate commit (`0.1.0-rc.1`) on `main`, label `m9-rc`
(re-measured for the release candidate: T189, ORD-185 — numbers moved down from the T173 run).

| command | median | p95 | min | max |
|---|---:|---:|---:|---:|
| `codex get fs.cwd` | 50.6 ms | 53.5 ms | 46.3 ms | 54.7 ms |
| `codex get fs` | 50.4 ms | 54.6 ms | 46.2 ms | 58.2 ms |
| `codex get env.PATH` | 51.3 ms | 53.7 ms | 45.5 ms | 57.2 ms |
| `codex get env.PATH --json` | 54.2 ms | 62.0 ms | 48.4 ms | 62.1 ms |
| `codex --version` | 12.0 ms | 16.2 ms | 10.1 ms | 16.7 ms |
| `codex --help` | 9.8 ms | 15.8 ms | 8.7 ms | 16.3 ms |

Budget: worst single-cell `codex get` median **51.3 ms** (≤ 80 ms — **PASS**). The T173 run of the
same bench on the same host measured 58.7 ms for `codex get env.PATH` (and 292 ms before the lazy
`NetResolver`); the 7 ms improvement is from the later milestones' resolver work, not a bench change.

`codex get 'fs.cwd'` as named in the order is not a cell in this build (the `fs` domain root is
`fs`, the environment is `env.<NAME>`); it errors with `E_NOT_FOUND` in ~51 ms. The single-cell
reads closest to it are `codex get fs` and `codex get env.PATH`.

## What the budget required (before → after)

Before T173 the same bench measured **median 292 ms** (`codex get env.PATH`; worst 323 ms with an
isolated HOME) — 3.6× over the budget. `CODEX_STARTUP_TIMING=1` (stderr breakdown in
`host_graph()` and `codex_graph::Graph::host()`) showed where it went:

| Stage | Before | After | Fix |
|---|---:|---:|---|
| `NetResolver::new()` | **289 ms** | 0.0 ms | `NetSnapshot::collect()` spawns `hostname`, `ifconfig`, `netstat`×2, `scutil --dns` … at construction. `NetResolver` now holds a `OnceLock` and collects on the first `net.*` resolve (`cells()`). |
| `Graph::host()` total | 69 ms | 60 ms | `Host::process` 35 ms (env snapshot, `/etc/shells`, `/etc/paths`, `/etc/paths.d`, `id -u`), `SwitchStore::for_host` 10–13 ms, `BinResolver` 6–7 ms, `CompResolver` 5–8 ms — unchanged, measured under the budget |
| `TypeResolver` | 15 ms | 13 ms | unchanged, measured |
| `--version` / `--help` | 9 ms | 9 ms | clap short-circuits before any graph is built (no resolver construction, no disk) |
| **`codex get env.PATH` median** | **292 ms** | **58.7 ms** | **PASS (≤ 80 ms)** |

The timing probes stay behind `CODEX_STARTUP_TIMING=1` (off by default; nothing is printed on a
normal run).

## Linux

The Linux number is produced by the `gates` job in `.github/workflows/release.yml`
(`ubuntu-24.04` runner): it builds the release binary, checks `codex --version` against
`Cargo.toml`, and runs the same `benches/startup_bench.py --runs 20 --label linux-x86_64-ci`.
No Linux VM is reachable from the development host at this time (the VMs are stopped, per the
side-sprint note), so the CI runner is the Linux measurement path; the job's output is the
record. The same lazy-`NetResolver` change is in the Linux build, where the eager `netstat`/`ip`
spawns cost the same class of time.

## T199 (ORD-195, first cut) — the engine split: `codex` vs `codexd`, cold start unchanged (2027-01-01)

Host: Apple M1 (arm64, macOS 27.3.1), rustc 1.101.0. `cargo build --release --offline`; bench
`python3 benches/startup_bench.py --bin target/release/codex --runs 20` (one fresh process per run,
2 warm-up runs). Before = commit e640e2c built from f44481f (docs-only difference) in a detached
worktree sharing the target dir; after = the T199 tree.

| measure | before | after |
|---|---:|---:|
| `target/release/codex` | 81,604,224 B | 81,324,192 B |
| `target/release/codexd` | — | 3,567,440 B |
| `codex get fs.cwd` median / p95 | 58.7 ms / 62.5 ms | 61.6 ms / 77.2 ms |
| `codex get fs` median / p95 | 60.9 ms / 63.5 ms | 60.3 ms / 62.7 ms |
| `codex get env.PATH` median / p95 | 61.5 ms / 67.8 ms | 61.6 ms / 68.5 ms |
| `codex get env.PATH --json` median / p95 | 60.6 ms / 64.9 ms | 61.9 ms / 72.3 ms |
| `codex --version` / `--help` median | 16.2 ms / 16.0 ms | 16.3 ms / 15.9 ms |
| budget worst single-cell `codex get` median | 61.5 ms | 61.6 ms (PASS ≤ 80 ms) |

Flat by construction: this cut moved the daemon runtime into `codexd` but left the domain verbs in
`codex-cli`, so its dependency tree is unchanged. The `codex` size drop and the cold-start
difference arrive with the verb move (T199-B); the new unit-run binary is `codexd`, 3.57 MB.

## T200 (ORD-196) — the workspace front leaves `codex`: `codex-workspace` is its own binary, `codex` sheds the terminal UI (2027-01-01)

Host: Apple M1 (arm64, macOS 27.3.1), rustc 1.101.0. `cargo build --release -p codex-cli -p
codex-workspace -p codex-daemon`; bench `python3 benches/startup_bench.py --bin
target/release/codex --runs 20`. Before = § T199 above (same host, same day).

| measure | before | after |
|---|---:|---:|
| `target/release/codex` | 81,324,192 B | 80,252,672 B |
| `target/release/codex-workspace` | — | 6,631,760 B |
| `target/release/codexd` | 3,567,440 B | 3,567,456 B |
| `codex get fs.cwd` median / p95 | 61.6 ms / 77.2 ms | 56.3 ms / 64.3 ms |
| `codex get fs` median / p95 | 60.3 ms / 62.7 ms | 60.8 ms / 72.5 ms |
| `codex get env.PATH` median / p95 | 61.6 ms / 68.5 ms | 60.2 ms / 70.6 ms |
| `codex get env.PATH --json` median / p95 | 61.9 ms / 72.3 ms | 60.0 ms / 64.2 ms |
| `codex --version` / `--help` median | 16.3 ms / 15.9 ms | 16.0 ms / 16.2 ms |
| budget worst single-cell `codex get` median | 61.6 ms | 60.8 ms (PASS ≤ 80 ms) |

`codex` −1.07 MB: `ratatui`, `crossterm`, `nucleo-matcher`, `portable-pty`, `vt100` and `sysinfo`
left its tree with the workspace crate; the cold-start budget is unchanged within noise. The
workspace binary is 6.63 MB (it carries the terminal UI the front no longer links).

## T204 (ORD-200) — the CLI verb seam: heavy verbs move to `codexd`, `codex` sheds the engine crates (2027-01-01)

Host: Apple M1 (arm64, macOS 27.3.1), rustc 1.101.0. `cargo build --release --offline -p codex-cli
-p codex-daemon`; bench `python3 benches/startup_bench.py --bin target/release/codex --runs 20`.
Before = last recorded release sizes (§ T200 above: `codex` 80,252,672 B, `codexd` 3,567,456 B; no
`codex`/`codexd` release binary of the T203 head exists on this disk, and T203 touched no
dependency), and the T200 cold-start rows. After = this tree.

| measure | before | after |
|---|---:|---:|
| `target/release/codex` | 80,252,672 B | 19,957,680 B |
| `target/release/codexd` | 3,567,456 B | 78,072,640 B |
| `codex get fs.cwd` median / p95 | 56.3 ms / 64.3 ms | 41.8 ms / 43.9 ms |
| `codex get fs` median / p95 | 60.8 ms / 72.5 ms | 41.2 ms / 41.8 ms |
| `codex get env.PATH` median / p95 | 60.2 ms / 70.6 ms | 41.2 ms / 42.1 ms |
| `codex get env.PATH --json` median / p95 | 60.0 ms / 64.2 ms | 40.4 ms / 41.6 ms |
| `codex --version` / `--help` median | 16.0 ms / 16.2 ms | 6.2 ms / 6.2 ms |
| budget worst single-cell `codex get` median | 60.8 ms | 41.2 ms (PASS ≤ 80 ms) |

`codex` −60.30 MB (75 %): codex-netnode (iroh, libp2p), codex-models (ort), codex-index (tantivy),
codex-vfs, codex-jobs, codex-cron, codex-mcp and codex-graph's model domain left its normal tree —
the engine verbs live in `codexd` and the front `exec`s it (`tools/guard/cli-deps.sh`: 521 crates,
none forbidden). `codexd` +74.51 MB: it now carries the verb modules and the mount adapters
(`codex-mount-fuse` with libfuse-t, `codex-mount-fuser`, `codex-9p`); the pair together is
98.0 MB vs 83.8 MB before. Cold start is faster (the front is a fifth of the old binary; the
day's machine noise may account for part of the drop — the direction is what the seam predicts).
