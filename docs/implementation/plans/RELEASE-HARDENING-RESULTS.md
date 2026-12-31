# T173 — Release hardening: sign-off (2026-12-31) — last order of the overnight queue

**Status:** closed · **Order:** ORD-169 (T173) · **Tests:** 1157 passing · **Exit:**
`tests/RELEASE-HARDENING-EXIT.md` · **Benches:** `benches/RELEASE.md` · **Decisions:** D0307

## What landed
1. **Cold-start budget (Annex I ≤ 80 ms) — met after a real fix.** `codex get env.PATH` measured
   292 ms median on the release binary (3.6× over). `CODEX_STARTUP_TIMING=1` put 289 ms in
   `NetResolver::new()` (eager `NetSnapshot`). Lazy snapshot → **58.7 ms median**; numbers and
   method in `benches/RELEASE.md`.
2. **Release build + workflow.** `cargo build --release -p codex-cli` → 76.7 MB binary;
   `codex --version` → `codex 0.0.1`; `release.yml` gained a gates job (fmt, clippy, workspace
   tests, release build, version equality).
3. **Fuzzers.** New `crates/codex-fuzz`: seeded xorshift generator, 1,500 cases / 5 s per target,
   5 targets inside `cargo test` (DRISL decode, protocol message + framed stream, shell rc parse
   POSIX/zsh/bash/fish, json/toml/nix adapters, …) — all typed errors, no panics.
4. **Docs site.** `site/index.html` status table (M0…M9.0 + convergence A/B, tests, cold start,
   contract hash), one line per surface, install line; README status refreshed.
5. **Side-sprint S1 (darwin capture)** recorded; VMs not started.
Tests: +5 fuzz targets; **1157 passed / 0 failed** (1152 + 5); fmt + clippy clean.
CI on `f75c9b0` (GitHub run) — **success**.

## Carried
Linux cold-start leg via the ubuntu runner (recorded where possible); packaging beyond the
install line (Homebrew tap) not built; real-terminal NFR measurements (from M5.5); fuzz depth is
bounded by design (1,500 cases / 5 s per target inside `cargo test`).
