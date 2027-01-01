# SURFACES-EXIT — T200: the surfaces on `codex-client`, the workspace front (`codex-workspace`), `workspace.toml` + `workspace.codex` (ORD-196)

Date: 2027-01-01 · Order: ORD-196 · Record: D343 ·
Results: `docs/implementation/plans/SURFACES-RESULTS.md` ·
Numbers: `benches/RELEASE.md` § T200 ·
Host: Apple M1 (arm64), macOS 27.3.1, rustc 1.101.0.

**Verdict.** The front library, the five surfaces and the workspace front as its own binary are
delivered and tested. Acceptance row 1 is **partial**: the surfaces run over `codex-client` and the
part of the guard this order owns passes (no ratatui/crossterm/workspace crate in `codex`, no
engine runtime in `codex-workspace`); the daemon-verb crates are still in `codex-cli`'s tree until
ORD-200 moves the verbs into `codex-daemon` (out of this order's allowed paths).

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | The five surfaces run over `codex-client`; the CLI guard still passes (no daemon-only crates, no ratatui in `codex`) | **PARTIAL — PASS for the read path, the view model and `ratatui`; carried for the daemon-verb crates** | **Surfaces over `codex-client`**: the local reads `codex get`/`tree` call `codex_client::graph::{get,tree}` (`crates/codex-cli/src/main.rs`); the REPL/script/`mcp` surfaces already spoke to the engine through `codex_client` (ORD-195); the workspace reads `codex_client::graph::host()` and the shared view model (`crates/codex-workspace/src/{lib,main,config,paint}.rs`). The four CLI verbs that reached into `codex-tui` (`config theme`, `config fonts`, `session`, `env`) read `codex_client::{theme,fonts,session,planes}` — no `crates/codex-cli/src/*.rs` mentions `ratatui::`, `use codex_workspace` or `codex_tui::` (`surface_guard.rs::no_surface_module_imports_the_workspace_crate_or_ratatui`). **Guard (no ratatui in `codex`)**: `cargo tree -p codex-cli -e normal --prefix none` has no `ratatui`, `crossterm`, `codex-tui`, `codex-workspace` (`surface_guard.rs::the_codex_front_links_no_terminal_ui`, 4 guard tests pass); `codex-cli/Cargo.toml` declares none (`the_cli_manifest_declares_no_workspace_or_ui_dependency`); CI step "Surface guard … (ORD-196)" in `.github/workflows/ci.yml`. **Guard (no engine runtime in the workspace)**: `cargo tree -p codex-workspace -e normal --prefix none` has no `codex-daemon`, `codex-netnode`, `codex-index`, `codex-cron`, `codex-vfs`, `codex-mcp`, `codex-jobs`, `iroh`, `libp2p`, `tantivy` (`the_workspace_front_links_no_engine_runtime`); the workspace dropped `codex-jobs` for the tolerant `codex_client::jobs` read model. **NOT met**: `codex-cli`'s normal tree still contains `codex-netnode`, `codex-models` (with `ort`, via `codex-graph`), `codex-index`, `codex-jobs`, `codex-cron`, `codex-vfs`, `codex-mcp` — the 18 daemon-verb modules still live in `crates/codex-cli`, and moving them needs `crates/codex-daemon` (ORD-200, which also owns `tools/guard/cli-deps.sh`). Pinned in the guard test's doc comment; any *new* leak fails the guard. |
| 2 | `codex-workspace` starts the workspace front; `codex i` and `codex --interactive` exec it; `codex tui` still works as a hidden alias; the `codex` binary no longer links ratatui | **PASS** | `crates/codex-workspace` (package `codex-workspace`, bin `codex-workspace`) starts the workspace: `codex-workspace --snapshot 60x12` renders the two bars, the graph pane and the prompt pane; `--triggers`/`--keys`/`--theme-lint`/`--harness`/`--bench-frames` moved with it. `surface_front.rs::codex_i_and_interactive_exec_the_workspace_front` (3 invocations: `codex i --snapshot 40x8`, `codex --interactive --snapshot 40x8`, `codex tui --snapshot 40x8`) each equal the `codex-workspace --snapshot 40x8` output byte for byte; `codex i --version` is `codex-workspace 0.1.0-rc.1` (the exec, not a spawn); the workspace exit code passes through (`codex i --no-such-flag` → exit 2, `unknown option`). Missing binary → `E_WORKSPACE_DOWN` + `hint: build the workspace front: cargo build -p codex-workspace …` (`surface_front.rs::a_missing_workspace_binary_is_workspace_down_with_the_build_hint`). Hidden alias: `Command::I` has `#[command(alias = "tui")]` (clap hides aliases; the help registry lists `i, tui [options]`). `codex` binary links no ratatui: `surface_guard.rs::the_codex_front_links_no_terminal_ui`; release size fell 1.07 MB (`benches/RELEASE.md` § T200). `cli.mode = "tui"` (bare `codex`) execs the workspace (`eval_cmd::tui_default`). `workspace.toml`: `codex-workspace --init [--force]` writes the fully-defaulted file, `--show-config` prints the effective config, a bad key/type/theme is an error naming the key (`config_and_startup.rs`, 3 tests); `workspace.codex` runs at start through `codex` (`--no-startup`, `--verbose`, a failing program stops the start: same test file). |
| 3 | Numbers: sizes of `codex`, `codex-workspace`, `codexd`; `codex get` p95 | **PASS (recorded)** | `benches/RELEASE.md` § T200 and `SURFACES-RESULTS.md` § 6: `codex` 81,324,192 → **80,252,672 B**; `codex-workspace` **6,631,760 B**; `codexd` 3,567,440 → **3,567,456 B**; `codex get` p95: `fs.cwd` 64.3, `fs` 72.5, `env.PATH` 70.6, `env.PATH --json` 64.2 ms; worst single-cell median **60.8 ms** (PASS ≤ 80 ms); `--version` 16.0 ms / `--help` 16.2 ms. |
| 4 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0343; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher, as the sprint prompt says)** | § Checks and § Suite. |

## Checks

- `cargo fmt --all -- --check` → clean (exit 0).
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (exit 0; only the pre-existing
  future-incompat note for `nom` / `proc-macro-error2`).
- `cargo test --workspace --no-fail-fast` → **1376 passed, 0 failed, 3 ignored** (234 test-result
  rows, exit 0; log `/tmp/surfaces-workspace-test.log`).
- `python3 benches/startup_bench.py --bin target/release/codex --runs 20` → PASS (worst single-cell
  `codex get` median 60.8 ms).
- `python3 tools/docs/build.py` → see § Docs.

## Suite

- `cargo test --workspace --no-fail-fast` → 1376 passed, 0 failed, 3 ignored (was 1363 passed at
  T199 sign-off: +13 net).
- New (+13): `codex-client` unit 2 (`jobs` read model) + 3 (`display`, carried from
  `codex-cli/render.rs`); `codex-workspace` unit 2 (`config`: the default dump reads back, values
  and errors); `codex-workspace/tests/config_and_startup.rs` 3; `codex-cli/tests/surface_front.rs`
  2; `codex-cli/tests/surface_guard.rs` 4 — minus the 3 `render.rs` unit tests that moved from
  `codex-cli` to `codex-client` (counted in the client's 3).
- Moved: `codex-cli/tests/tui_wiring_a.rs` → `codex-workspace/tests/tui_wiring_a.rs` (3 tests; the
  `codex` binary is located by walking up from the test executable because the repo's test
  binaries live under `target/debug/build/<crate>/<hash>/out/`).
- Changed: `codex-cli/tests/cli_help.rs` (`i, tui [options]`; `codex i` in `help all`),
  `codex-cli/tests/surfaces.rs` (`("i", "workspace")`), `codex-workspace/tests/workspace.rs`
  (job-store test → `job_rows(dir)`; `theme::Color` assertions), `codex-workspace/tests/m55b.rs`
  (colour assertions through `paint::of` / `theme::Color`), every `codex_workspace/tests/*.rs`
  reference `codex_tui::` → `codex_workspace::` (the crate rename).
- Ignored (3, unchanged): `m9_bench`, `adapters_bake_off`, `audit_append_cost`.

## Notes

- **`codex-delete` of the old modules**: `crates/codex-cli/src/{tui_cmd,get,tree,render}.rs` are
  gone; `theme`, `palette`, `themes_data`, `fonts`, `session` left `codex-tui` for
  `codex-client`; `is_secret_name`/`MASK`/`StagedPlaneEdit`/`save_staged` moved to
  `codex_client::planes`; `Section`/`FindItem` to `codex_client::views`; `fold_ascii` to
  `codex_client::views`; `JobRow`/`job_rows` to `codex_client::jobs`. The workspace re-exports them
  at its crate root, so `codex_workspace::theme::…` and every internal `crate::theme::…` path is
  unchanged.
- **Visual identity**: `Theme::color` now returns `codex_client::theme::Color { Reset, Rgb,
  Indexed }`; `crates/codex-workspace/src/paint.rs` maps it to `ratatui::style::Color`. The pixel
  output of the snapshots is unchanged (all `m55*`/`m57`/`m59`/`workspace` snapshot assertions
  pass).
- **The startup program runs through `codex`**, not a second evaluator in the UI crate (D343 §4).
- **Carried**: the daemon-verb crates in `codex-cli`'s tree and the full `tools/guard/cli-deps.sh`
  (ORD-200); `codex-workspace` → `codex-graph` → `codex-models` (`domain` only) to be split in
  ORD-200; the REPL's `init.codex`/`startup.codex` (ORD-198); the libexec layout (ORD-200).
  See `SURFACES-RESULTS.md` § 9.
