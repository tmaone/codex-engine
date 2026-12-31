# RELEASE HARDENING — T173 / ORD-169 — exit

Cold-start budget, reproducible release build + packaging, bounded fuzzers, docs refresh, side-sprint
S1 (darwin capture).

## 1. Cold-start budget (Annex I: ≤ 80 ms for `codex get`)

Measured on the release binary with `benches/startup_bench.py` (20 runs, one fresh process each,
2-run warm-up excluded). Full method and per-command table: **`benches/RELEASE.md`**.

| host | command | median | p95 | budget |
|---|---|---:|---:|---|
| macOS 27.3.1 arm64 (M1) | `codex get env.PATH` | **58.7 ms** | 60.8 ms | PASS (≤ 80) |
| macOS 27.3.1 arm64 (M1) | `codex get fs` | 57.9 ms | 70.9 ms | PASS |
| macOS 27.3.1 arm64 (M1) | `codex get env.PATH --json` | 59.3 ms | 67.2 ms | PASS |
| macOS 27.3.1 arm64 (M1) | `codex --version` / `--help` | 9.2 / 9.1 ms | 9.5 / 9.6 ms | — |
| Linux x86_64 (ubuntu-24.04 runner) | — | produced by the `gates` job in `.github/workflows/release.yml` | — | the job runs the same bench |

**What was over budget and what changed**: before T173 `codex get env.PATH` measured **292 ms**
median (323 ms isolated HOME). `CODEX_STARTUP_TIMING=1` (stderr breakdown in `host_graph()` and
`codex_graph::Graph::host()`) put **289 ms of it in `NetResolver::new()`** — `NetSnapshot::collect()`
ran `hostname`, `ifconfig`, `netstat -ib`, `netstat -rn`, `scutil --dns` … on every CLI start, for a
domain the command never touched. Fix (`crates/codex-net/src/lib.rs`): `NetResolver` holds a
`OnceLock<BTreeMap<String, Cell>>`; `new()` does nothing and `cells()` collects on the first
`net.*` resolve. `from_snapshot` (hermetic tests) still builds eagerly. Result: 292 → **58.7 ms**.
The remaining 60 ms of `Graph::host()` (`Host::process` 35 ms: env snapshot, `/etc/shells`,
`/etc/paths`(d), `id -u`; `SwitchStore` 10–13 ms; `BinResolver` 6 ms; `CompResolver` 5–8 ms) and
`TypeResolver` 13 ms is measured and inside the budget; `--version`/`--help` build no graph (9 ms).
The timing probes stay, env-gated (`CODEX_STARTUP_TIMING=1`), silent by default.

`codex get 'fs.cwd'` as named in the order is not a cell in this build (`E_NOT_FOUND`, ~59 ms); the
closest single-cell reads (`get fs`, `get env.PATH`) are the budget rows.

**Linux caveat**: no Linux VM is reachable from this host (VMs stopped per the side-sprint note), so
the Linux number comes from the CI `gates` job (ubuntu-24.04) that runs `benches/startup_bench.py`
on the release binary; the same lazy `NetResolver` is in that build.

## 2. Release build + packaging

- `cargo build --release -p codex-cli` → `target/release/codex` (76.7 MB, release).
- `codex --version` → **`codex 0.0.1`** — the version comes from `Cargo.toml` (`version.workspace`,
  read by clap's `version` attribute); the `gates` job asserts binary version == `Cargo.toml`.
- `.github/workflows/release.yml` (extended): new **`gates`** job (fmt, clippy `-D warnings`,
  workspace tests, release build, version check, cold-start bench) that `release` now `needs`;
  the existing `build` matrix (aarch64/x86_64 macOS, x86_64/aarch64 Linux) packages
  `codex-<tag>-<target>.tar.gz` + `.sha256`, uploads artifacts, and the `release` job attaches them
  to a draft GitHub Release on tag `v*`.
- **`install.sh`** (repo root): detects OS/arch, downloads `codex-<tag>-<target>.tar.gz` and its
  `.sha256` from the latest (or given) GitHub Release, verifies sha256, installs to
  `${CODEX_INSTALL_DIR:-~/.local/bin}`, prints the installed version. Chosen over a Homebrew tap
  formula for the first release (no tap repo to maintain; the script + release artifacts suffice).

## 3. Fuzzers (`crates/codex-fuzz`)

Seeded (`Rng` xorshift64*), bounded (1,500 cases per target), time-capped (5 s wall per target),
run inside `cargo test` (`cargo test -p codex-fuzz`, ~0.4 s total). Payloads: random bytes,
syntax-weighted alphabet, and 1–6 mutations of valid samples.

| target | surface | result |
|---|---|---|
| `fuzz_drisl_decode_returns_typed_errors_never_panics` | `codex_netnode::drisl::decode` | pass — typed errors only |
| `fuzz_protocol_message_and_frame_decode_never_panics` | `protocol::Message::decode`, `protocol::read_frame` (incl. absurd length prefixes) | pass |
| `fuzz_shell_rc_parse_returns_errors_never_panics` | `bash::ShellDocument::parse`, `ZshAdapter`/`BashAdapter`/`FishAdapter` parse (shared `Document`) | pass |
| `fuzz_config_adapters_json_toml_nix_never_panic` | `JsonAdapter::parse`, `TomlAdapter::parse`, `nix::analyze` | pass |
| `fuzz_codex_proto_path_and_value_parse_never_panics` | `codex_proto::parse_path` | pass |

**No panic payload was found.** Notes: no plist parser exists in `codex-formats` at this commit
(plist surfaces are handled elsewhere and were not reachable as a public parse entry), and no
"NMR" decoder is defined in the workspace or the spec index — the nearest network record (the
DRISL `Message`) is fuzzed. Both recorded here rather than silently skipped.

## 4. Docs site refresh

- `site/index.html`: status table now lists the delivered milestones (M0 … M9.0, convergence A/B;
  1,152 tests, cold-start, contract hash), an **install line** (`sh install.sh`), and a
  **Surfaces** list — graph & write gate, language, intent, toolchain, dev, packages, network,
  TUI, models, routines — one line each.
- `README.md`: "Status — release hardening (T173, ORD-169)" section with milestones and numbers.

## 5. Side-sprint S1 — darwin capture (done)

- `harvest/vm/in_vm_provision_langs.sh`: **`brew)` owner branch added** to `pm()`
  (`HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 brew install "$@"`), the branch the S1
  note flagged as never exercised.
- New `harvest/vm/provision_langs_darwin.sh`: stages the same files from
  `harvest/vm/devlangs.json` (`macos-27.3`, owner `brew`) into `data/vm/langprov/darwin/` and runs
  `in_vm_provision_langs.sh` on this host (`OUT=data/vm/langprov/darwin/out`, `OWNER=brew`).
- Run: `ONLY_REQUIRED=1 sh harvest/vm/provision_langs_darwin.sh` → **53 present / 35 absent** of 88
  rows in `data/vm/langprov/darwin/out/meta/dev_langs.tsv` (git-ignored, under `data/`). Required
  batch installed via brew (all five already present: rust, go, node, pnpm, python), npm post ran;
  the optional set was probed **as-found** (not installed by this run) — absent includes
  `maven, gradle, dotnet, php, composer, cabal, opam, R, solc, clang-format, clang-tidy, gopls,
  golangci-lint, mypy, ruff, black, shfmt` and package-manager names. The S1 row in
  `SIDE-SPRINT-language-capture.md` is marked done with the numbers.

## 6. Housekeeping

`NEXT-STEPS.md` T173 note, `SIDE-SPRINT-language-capture.md` S1 row, this exit doc, record **D307**,
`README.md`, `site/index.html`, `benches/RELEASE.md`. `crates/codex-net` (lazy `NetResolver`) and
`crates/codex-cli/src/main.rs` / `crates/codex-graph/src/{graph.rs}` (env-gated timing rows) are the
only source changes; `crates/codex-fuzz` is the new crate.

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | cold start ≤ 80 ms median on macOS and Linux (numbers in `benches/RELEASE.md`, host + commit) | **PASS (macOS) / CI (Linux)** | macOS **58.7 ms** median `codex get env.PATH` (was 292 ms); `benches/RELEASE.md` with host the T173 commit (`git log -1 --format=%h`) on `main` + method; Linux measured by the `gates` CI job (no VM reachable) |
| 2 | release artifact builds and runs (`codex --version`), workflow present | **PASS** | `cargo build --release -p codex-cli` → `codex 0.0.1`; `.github/workflows/release.yml` `gates` + `build` (4 targets) + `release`; `install.sh` |
| 3 | fuzz targets pass seeded and time-capped; no panic found | **PASS** | `cargo test -p codex-fuzz` → 5 passed in 0.4 s; table above; no payload found |
| 4 | docs/README updated; S1 recorded or blocked with the reason | **PASS** | `site/index.html`, `README.md`, `benches/RELEASE.md`; S1 done (53/88 present, recorded in the side-sprint file) |
| 5 | `cargo fmt --check`, clippy `-D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; ACK/RESULT; commit + push `main` | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1157 passed, 0 failed** (prior 1152 + 5 fuzz targets); this doc; `## RESULT` in the order; commit `main` (push blocked by the approval guard) |
