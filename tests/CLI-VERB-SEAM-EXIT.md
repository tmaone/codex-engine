# CLI-VERB-SEAM-EXIT — T204 (ORD-200) the CLI verb seam — exit

Date: 2027-01-01 · Order: ORD-200 · Record: D0349 · Results:
`docs/implementation/plans/CLI-VERB-SEAM-RESULTS.md` · Refs: 2-R101 §2–§4, §5 row 195, §9.2; D0342.

## Acceptance (ORD-200) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| A1 | `tools/guard/cli-deps.sh` exits 0; `cargo tree -p codex-cli -e normal` has none of the forbidden crates; CI runs the guard | **PASS** | `bash tools/guard/cli-deps.sh` → `cli-deps guard: ok — codex-cli normal tree: 521 crates, none of iroh\|libp2p\|ort\|tantivy\|ratatui\|codex-netnode\|codex-models\|codex-index\|codex-tui\|codex-mcp\|codex-vfs\|codex-jobs\|codex-cron`, exit 0. `.github/workflows/ci.yml` `rust` job: step “CLI verb seam guard — codex-cli links no heavy engine crate (ORD-200)” after `surface.sh`. `bash tools/guard/surface.sh` still ok. |
| A2 | `codex net …`, `models …`, `index …`, `jobs …`, `cron …`, `mount …`, `mcp …` still work (the front execs `codexd`); `--help` still lists them; exit codes and stdio pass through; `codex get`/`tree` work with no engine running | **PASS** | The seam: `crates/codex-cli/src/main.rs::engine_owned` / `hand_off` (`exec codexd <verb> <args…>`, inherited stdio) and `crates/codex-daemon/src/verbs/mod.rs::dispatch` (one clap tree `codex_client::cli::Cli`). Exercised by the existing integration suites through the `codex` binary: `net` (m90a–m90d, m91a, m91b, m9_bench), `models` (models_root, …), `index`/`embed`/`recall` (index/m3 suites), `job`/`cron` (jobs/cron suites), `mount`/`unmount` (mount_conformance, mount_sources, mount_live), `mcp` (mcp suites), `audit`/`agents` (audit_cli), `home attach` (m91b) — all green in the workspace run (239→green: 242 rows, 1445 passed / 0 failed / 3 ignored). `--help`: `codex help` root page and domain pages (`cli_help`, `help::tests::*`) green; `codex net --help` prints the front's domain page, `codex audit --help` the front's leaf page. Local reads with no engine: `codex get fs.cwd`, `codex get env.PATH`, `codex tree fs` (get/tree suites); `node.*`/`jobs.*` are resolved by `codexd get|tree` (engine-side read, m90a green). |
| A3 | The mount adapters are `codexd` hidden subcommands; no `codex-mount-*` binary is installed; `codex mount` (control) works | **PASS** | `[[bin]]` removed from `codex-mount-fuse`, `codex-mount-fuser`, `codex-9p`; their `main`s are `pub fn run()` (`src/lib.rs`, `src/run.rs`); `codex-daemon/src/main.rs` maps `mount-fuse`, `mount-fuser`, `mount-fuser-nfs`, `9p`; the mount plan names `codexd <adapter>` (`verbs/mount.rs` unit tests: `argv[0] == "codexd"`, `argv[1] == "mount-fuse"`); `probe_host` checks the `codexd` sibling; `codex-daemon/build.rs` adds the FUSE-T rpath (dyld fixed). `codex mount …` works through the hand-off (mount suites green; `mount_live` plan assertion updated). `codex-elevated` untouched. Carried: codex-mount-fuser's `nfs` feature unified into the engine. |
| A4 | Before/after release sizes and `codex get` p95 recorded | **PASS** | `benches/RELEASE.md` § T204: `codex` 80,252,672 → 19,957,680 B, `codexd` 3,567,456 → 78,072,640 B, `codex get fs.cwd` p95 43.9 ms (median 41.8 ms), worst single-cell get median 41.2 ms (budget PASS) |
| A5 | fmt, clippy `-D warnings`, `cargo test --workspace --no-fail-fast` green; docs built; exit doc; record D0349; `## ACK` / `## RESULT`; commit + push `main` | **PASS** | `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace --no-fail-fast` green: 242 rows, 1445 passed / 0 failed / 3 ignored; `python3 tools/docs/build.py` records 927, `check.py` only the pre-existing `Q01`; this doc; `D0349`; ACK/RESULT in `dispatch/ORD-200-T204-cli-verb-seam.md`; commit on `main` + push. |

## Table B — the seam's stated exceptions

| element | implemented | evidence |
|---|---|---|
| hand-off is `exec` with inherited stdio (no verb RPC) | `codex-cli/src/main.rs::hand_off` (`CommandExt::exec`) | the suites above (output, stderr, exit codes unchanged) |
| heavy verb modules live only in `codex-daemon` | `crates/codex-daemon/src/verbs/*` (12 files, git-mv'd) | `cargo tree -p codex-cli -e normal` (521 crates, clean) |
| one clap tree, two binaries | `crates/codex-client/src/cli.rs` | `help::tests::registry_and_clap_tree_agree`, `cli_help` |
| compatibility read of legacy paths (T203) untouched | `codex_proto::home` | `codex home` tests still green |
| scope extension: model domain split (no user to confirm) | `crates/codex-model-domain` (new light crate) | D0349 §6; `codex get models.*` suites green |
| mount adapters as `codexd` hidden subcommands | `codex-daemon/src/main.rs`, adapter libs | mount suite unit tests; `mount_live` plan assertion |

## Notes

- **Scope**: the order's paths were `codex-cli/**`, `codex-daemon/**`, `codex-client/**`,
  `codex-proto/**`, the four mount/9p adapter crates (entry points), `codex-vfs/**` (only for the
  CLI to stop depending on it), `codex-mcp/**` (entry), `Cargo.toml`/`Cargo.lock`,
  `tools/guard/cli-deps.sh`, `.github/workflows/ci.yml`, `codex-cli/tests/**` + docs + benches.
  One edge forced a minimal extension: `codex-graph → codex-models → ort` (recorded D0349 §6);
  files touched outside: `crates/codex-graph/{Cargo.toml,src/models.rs}`,
  `crates/codex-models/{Cargo.toml,src/lib.rs}`, `crates/codex-model-domain/**` (new), root
  `Cargo.toml` (member). No user was reachable to confirm (clarify undelivered).
- **Dev-dependencies**: `codex-cli`'s integration tests keep the seven moved crates as
  `[dev-dependencies]`; the guard is the normal tree (`cargo tree -p codex-cli -e normal`), which
  is what acceptance 1 spells.
- **Tests adjusted** for the moved defaults: `mount_live.rs` plan argv (`codexd` + `mount-fuse`
  subcommand, helper resolved as `codexd`), `mount_conformance.rs` adapter probes (`codexd`),
  `mount.rs` unit tests (argv indices). No behaviour was weakened.
- **Carried**: the `nfs` feature of `codex-mount-fuser` is unified into the engine build (macfuse
  non-nfs variant not separately buildable from `codexd`); `cargo test -p codex-cli` alone needs
  `cargo build -p codex-daemon` first (the workspace run builds both); `codex-graph::layers` and
  the mountd/vfs volume runtime dir unchanged (T203 carry); stale `target/debug/codex-mount-*`
  files from earlier builds are not rebuilt.
