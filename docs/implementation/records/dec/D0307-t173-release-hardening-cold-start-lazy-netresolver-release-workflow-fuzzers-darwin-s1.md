---
id: "D307"
type: "dec"
title: "T173 (ORD-169) release hardening: cold-start budget met (codex get 292 -> 58.7 ms median, macOS arm64) by making NetResolver lazy (OnceLock snapshot on first net.* resolve) with env-gated CODEX_STARTUP_TIMING breakdown; release workflow gains a gates job (fmt/clippy/tests/version/cold-start) ahead of 4-target build + draft release, install.sh, codex --version from Cargo.toml; bounded seeded time-capped fuzz targets in crates/codex-fuzz for DRISL, protocol/frame, shell rc, json/toml/nix adapters, path parse; docs site status + surfaces; side-sprint S1 darwin capture via the new brew owner branch"
status: "agreed"
defined_in: "release hardening T173"
reason: "ORD-169 (T173) delivered; tests/RELEASE-HARDENING-EXIT.md"
refs: ["Annex I", "18", "29.5"]
---

ORD-169 delivered; `tests/RELEASE-HARDENING-EXIT.md`.

- **Cold start**: `codex get env.PATH` 292 ms → **58.7 ms** median (p95 60.8) on macOS 27.3.1
  arm64, release binary, 20 runs; `--version`/`--help` 9 ms. 289 ms of the original was
  `NetResolver::new()` calling `NetSnapshot::collect()` (spawns `hostname`, `ifconfig`, `netstat`,
  `scutil`) at CLI start; `NetResolver` now uses `OnceLock` and collects lazily on the first
  `net.*` resolve (`from_snapshot` still eager for tests). Env-gated `CODEX_STARTUP_TIMING=1`
  breakdown in `host_graph()` and `codex_graph::Graph::host()`. `benches/startup_bench.py`,
  `benches/RELEASE.md`. Linux via the CI `gates` job (no VM reachable).
- **Release**: `.github/workflows/release.yml` `gates` job (fmt, clippy, tests, release build,
  version equality with Cargo.toml, cold-start bench) → `build` matrix (4 targets, tarball +
  sha256) → draft GitHub Release; `install.sh`; `codex --version` = `codex 0.0.1`.
- **Fuzzers**: `crates/codex-fuzz` (`Rng`, `Budget::ci`: 1500 cases / 5 s per target, 5 targets in
  `tests/fuzz.rs`) — no panic found; no plist parser and no NMR decoder exist at this commit
  (recorded).
- **Docs**: `site/index.html` status table (M0–M9.0 + convergence A/B, 1,152 tests), surface list,
  install line; `README.md` status section.
- **S1 darwin capture**: `brew)` branch added to `harvest/vm/in_vm_provision_langs.sh`;
  `harvest/vm/provision_langs_darwin.sh` ran the normalized list on this host (ONLY_REQUIRED=1,
  optionals as-found): 53 present / 35 absent of 88 in `data/vm/langprov/darwin/out/meta/dev_langs.tsv`
  (git-ignored); side-sprint S1 row marked done.
- **Source changes**: `crates/codex-net/src/lib.rs` (lazy NetResolver), `crates/codex-graph/src/graph.rs`
  and `crates/codex-cli/src/main.rs` (timing rows), new crate `crates/codex-fuzz`, `install.sh`,
  workflow, benches, docs.
