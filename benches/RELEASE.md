# Release measurements — cold start (Annex I: ≤ 80 ms for `codex get`)

Measured by `python3 benches/startup_bench.py --runs 20` on the release binary
(`cargo build --release -p codex-cli`), 20 runs per command after a 2-run page-cache warm-up, one
fresh process per run, `TERM=dumb LC_ALL=C` (see the script for the exact environment).

**macOS host** (the development machine): Darwin 27.3.0, arm64 (Apple M1, 16 GB), macOS 27.3.1.
**Commit**: the T173 commit (`git log -1 --format=%h`) on `main` (T173).

| command | median | p95 | min | max |
|---|---:|---:|---:|---:|
| `codex get fs.cwd` | 58.6 ms | 63.0 ms | 55.0 ms | 64.4 ms |
| `codex get fs` | 57.9 ms | 70.9 ms | 54.3 ms | 73.2 ms |
| `codex get env.PATH` | 58.7 ms | 60.8 ms | 54.9 ms | 61.4 ms |
| `codex get env.PATH --json` | 59.3 ms | 67.2 ms | 54.8 ms | 78.7 ms |
| `codex --version` | 9.2 ms | 9.5 ms | 8.8 ms | 9.8 ms |
| `codex --help` | 9.1 ms | 9.6 ms | 8.7 ms | 9.6 ms |

`codex get 'fs.cwd'` as named in the order is not a cell in this build (the `fs` domain root is
`fs`, the environment is `env.<NAME>`); it errors with `E_NOT_FOUND` in ~59 ms. The single-cell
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
