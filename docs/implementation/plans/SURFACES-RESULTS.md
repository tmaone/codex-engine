# SURFACES-RESULTS — T200: the surfaces on `codex-client`, the workspace front as its own binary, `workspace.toml` + `workspace.codex` (ORD-196)

Date: 2027-01-01 · Order: ORD-196 · Record: D343 · Exit: `tests/SURFACES-EXIT.md` ·
Numbers: `benches/RELEASE.md` § T200 ·
Host: Apple M1 (arm64), macOS 27.3.1, rustc 1.101.0.

**Verdict.** The front library, the five surfaces and the workspace binary are delivered: the
`codex` binary links no terminal UI, `codex i` / `codex --interactive` exec the sibling
`codex-workspace`, and the workspace reads `~/.config/codex/workspace.toml` and runs
`~/.config/codex/workspace.codex`. **Not met in this order (recorded, carried to ORD-200):** the
full CLI dependency guard — the daemon-verb modules still live in `codex-cli` until ORD-200 moves
them into `codex-daemon`; the guard this order lands pins today's boundary.

## 1. `codex-client`: the one front library

- **The local graph reader** (the M0 read path), moved out of `codex-cli/src/{get,tree,render}.rs`:
  `codex_client::graph::{host, get, tree, CHILD_CAP}` and `codex_client::display::{value_json,
  render_value, render_facet, finish, render_error}`. `codex get`/`tree` call
  `codex_client::graph::{get,tree}` with the CLI's mounted graph; the workspace reads the base
  host graph through `codex_client::graph::host()`.
- **The shared view model** (2-R101 §9.3 "complement"), moved out of `codex-tui`:
  `theme` (now with a plain `Color { Reset, Rgb, Indexed }` — no terminal dependency; the
  workspace maps it at the drawing edge in `paint.rs`), `palette`, `themes_data`, `fonts`,
  `session` (the journal echo), `planes` (`MASK`, `is_secret_name`, `StagedPlaneEdit`,
  `save_staged`, `describe`), `views` (`fold_ascii`, `Section`, `FindItem`), and `jobs` — a
  tolerant read model over `jobs.toml`, `jobs.d/*.toml` and `job-state.json`, so the workspace no
  longer links `codex-jobs` (the authoritative job model stays in `codex-jobs` on the engine side).
- `codex_client::state::config_root()` is the one rule for `~/.config/codex`
  (`CODEX_CONFIG_HOME` → `XDG_CONFIG_HOME/codex` → `~/.config/codex`), used by the CLI's
  `config.toml` palette and the workspace's `workspace.toml`.
- `codex-client`'s deps: `codex-graph`, `codex-journal`, `codex-proto`, `codex-redact`,
  `codex-write`, `serde_json`, `toml` (no `ratatui`, no engine crate).

## 2. `codex-workspace`: the workspace front is its own binary

- `crates/codex-tui` → `crates/codex-workspace` (package `codex-workspace`, lib `codex_workspace`,
  bin `codex-workspace`). The lib keeps the render model; `main.rs` carries the old `tui_cmd`
  headless modes (`--snapshot`, `--harness`, `--triggers`, `--keys`, `--theme-lint`,
  `--bench-frames`, `--planes`, `--cards`, `--glyphs-test`, `--view`, `--widgets`, `--theme`,
  `--preset`, `--glyph-tier`, `--ascii`) and adds `--init [--force]`, `--show-config`,
  `--no-startup`, `--verbose`.
- The old `codex tui` CLI module, `tui_cmd.rs`, is gone; the four CLI verbs that reached into
  `codex-tui` (`theme`, `fonts`, `session`, `env`) read `codex_client::*` instead
  (`codex-cli` also dropped `signal-hook`, unused once the interactive loop moved out).
- `codex i`, `codex --interactive` and the hidden alias `codex tui` **exec** the sibling
  `codex-workspace` with every argument passed through (`workspace_cmd.rs`): the pid, the
  terminal, the signals and the exit code are the workspace's own. `$CODEX_WORKSPACE` overrides
  the binary; a missing one is the typed `E_WORKSPACE_DOWN` with the build hint
  (`cargo build -p codex-workspace`). `cli.mode = "tui"` (bare `codex`) execs it too.
- The help registry's surface is `i, tui [options]`, canonical `i` (the root line keeps `i, tui`,
  the leaf `codex i --help` is the workspace's page, `codex help all` lists `codex i`).

## 3. `workspace.toml` — the UI config (2-R101 §10.1, §10.3)

One schema (`codex_workspace::config::SCHEMA`), eight tables and thirteen keys:

| table | key | default | drives |
|---|---|---|---|
| `layout` | `split` | `"horizontal"` | `Workspace::from_panes` (horizontal/vertical) |
| `panes` | `graph`, `prompt` | `true`, `true` | which starter panes open |
| `bars` | `top` | `true` | the top-bar segments (`false` drops them) |
| `bars` | `segments` | the registry's 14 ids | the segments the bars compose |
| `widgets` | `dock` | `[]` | metric widgets docked (`cpu`, `mem`, `disk`) |
| `views` | `start` | `"work"` | the opening view |
| `theme` | `name` | `"catppuccin-mocha"` | the built-in theme (`terminal`, `mono` allowed) |
| `theme` | `glyphs` | `"unicode"` | the glyph tier (`nerd`/`unicode`/`ascii`) |
| `theme` | `depth` | `"auto"` | colour depth (`auto` reads `NO_COLOR`/`COLORTERM`/`TERM`) |
| `theme` | `motion` | `"full"` | the motion setting |
| `keymaps` | `preset` | `"codex"` | `codex`/`tmux`/`zellij` |
| `prompt` | `ghost` | `true` | ghost text offered on a single strong candidate |

- `codex-workspace --init` writes the file **fully defaulted** from the schema, a comment per key
  (the schema's one-line description). A second `--init` refuses (`already exists`), `--force`
  overwrites. The written text is parsed back in a test before it is written — the generator cannot
  drift from the reader.
- `--show-config` prints the effective values (`table.key = value`), which is what the binary
  would apply.
- Errors name the file and the key: an unknown table, an unknown key, a mistyped value, an
  unknown enum value, an unknown theme, widget or preset.
- **Criteria round (no first pass is the final pass)** — what the keys had to satisfy: every key
  must change something the workspace draws or does (no decorative key); the file must be one
  `--init` dump a user edits, so flat `table.key = value` with a comment per key; the loader must
  fail loudly rather than silently default. Alternatives weighed: (a) put the workspace keys in
  `config.toml`'s `[ui]` table — rejected, §10.1 gives the workspace its own file and its own
  headless generator; (b) YAML — rejected, §10.2 TOML only; (c) a prompt *symbol* key — rejected
  because the prompt glyph comes from the glyph tier (`glyph_profile().input()`), so a second knob
  would fight the tier; `prompt.ghost` was chosen instead because it gates a real behaviour
  (`Prompt::offer`), not a decoration.
- **Precedence**: a command-line flag (`--theme`, `--preset`, `--view`, `--glyph-tier`,
  `--widgets`, `--ascii`) beats the file; the file beats the built-in defaults.

## 4. `workspace.codex` — the startup program (2-R101 §10.1)

- Read from the config root (`~/.config/codex/workspace.codex`) when the workspace opens — the
  live start and the harness start. The headless print modes (`--triggers`, `--keys`,
  `--theme-lint`, `--snapshot`, `--bench-frames`, `--init`, `--show-config`) never run it.
- **Decision (recorded here, D343 §4): it runs through the `codex` language front**
  (`codex <file>`, inherited stdio; `$CODEX` overrides the binary, else the sibling `codex`,
  else `codex` on `PATH`). Reason: the codex language has exactly one evaluator — the CLI's host
  with the gate, the audit and the verb registry — and a second copy inside the UI crate would
  break "a surface is not a place where logic grows" and drag `codex-write`/`codex-graph`'s host
  into the workspace. Carried for ORD-198 (REPL ergonomics): the REPL's own `init.codex` /
  `startup.codex` follow the same rule.
- A missing file is silent; `--no-startup` skips it; `--verbose` names the file and the binary
  it ran through. A failing program prints its exit code, says `--no-startup`, and stops the
  start with that code (fail fast, like a broken config).

## 5. The guard and CI

`crates/codex-cli/tests/surface_guard.rs` (4 tests):

1. `cargo tree -p codex-cli -e normal --prefix none` has no `ratatui`, `crossterm`, `codex-tui`,
   `codex-workspace`; `codex-client` is there.
2. `cargo tree -p codex-workspace -e normal --prefix none` has no `codex-daemon`, `codex-netnode`,
   `codex-index`, `codex-cron`, `codex-vfs`, `codex-mcp`, `codex-jobs`, `iroh`, `libp2p`,
   `tantivy`; `codex-client` and `codex-graph` are there.
3. No `crates/codex-cli/src/*.rs` mentions `ratatui::`, `use codex_workspace` or `codex_tui::`.
4. `crates/codex-cli/Cargo.toml` declares none of them.

`.github/workflows/ci.yml` runs the same two `cargo tree` checks as a step before `cargo test`.

## 6. Numbers

Host: Apple M1 (arm64, macOS 27.3.1), rustc 1.101.0. `cargo build --release -p codex-cli -p
codex-workspace -p codex-daemon`; bench `python3 benches/startup_bench.py --bin
target/release/codex --runs 20`. Before = `benches/RELEASE.md` § T199 (same host, 2027-01-01).

| measure | before (T199) | after (T200) |
|---|---:|---:|
| `target/release/codex` | 81,324,192 B | **80,252,672 B** (−1,071,520 B) |
| `target/release/codex-workspace` | — (was a lib inside `codex`) | **6,631,760 B** |
| `target/release/codexd` | 3,567,440 B | **3,567,456 B** (+16 B) |
| `codex get fs.cwd` median / p95 | 61.6 ms / 77.2 ms | 56.3 ms / 64.3 ms |
| `codex get fs` median / p95 | 60.3 ms / 62.7 ms | 60.8 ms / 72.5 ms |
| `codex get env.PATH` median / p95 | 61.6 ms / 68.5 ms | 60.2 ms / 70.6 ms |
| `codex get env.PATH --json` median / p95 | 61.9 ms / 72.3 ms | 60.0 ms / 64.2 ms |
| `codex --version` / `--help` median | 16.3 ms / 15.9 ms | 16.0 ms / 16.2 ms |
| budget worst single-cell `codex get` median | 61.6 ms | **60.8 ms (PASS ≤ 80 ms)** |

The `codex` binary lost 1.07 MB — `ratatui`, `crossterm`, `nucleo-matcher`, `portable-pty`,
`vt100` and `sysinfo` left its tree with the workspace (they now live in the 6.63 MB
`codex-workspace`). `codex get` is unchanged within noise (the read path moved crate, not shape).

## 7. Checks

- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (only the pre-existing
  future-incompat note for `nom` / `proc-macro-error2`).
- `cargo test --workspace --no-fail-fast` → **1376 passed, 0 failed, 3 ignored** (234 test-result
  rows; log `/tmp/surfaces-workspace-test.log`).
- `python3 tools/docs/build.py` → `built: records 920 sections 507 edition 1177146 chars;
  unknown ids 1; dup []`; `check.py` → records 920, no duplicate ids, the only unresolved
  reference is the pre-existing `Q01` (D343 indexed).

## 8. Tests added and changed

- New: `crates/codex-client/src/{graph,display,jobs}.rs` unit tests (jobs read model: 2),
  `crates/codex-client/src/display.rs` (3 carried from `codex-cli`'s `render.rs`),
  `crates/codex-workspace/src/config.rs` (2: the default dump reads back; values/errors),
  `crates/codex-workspace/tests/config_and_startup.rs` (3), `crates/codex-cli/tests/surface_front.rs`
  (2), `crates/codex-cli/tests/surface_guard.rs` (4).
- Moved: `crates/codex-cli/tests/tui_wiring_a.rs` → `crates/codex-workspace/tests/tui_wiring_a.rs`
  (it drives `codex tui`/`codex i` end to end and uses `codex_workspace::pty`; it finds the `codex`
  binary by walking up from the test executable, because the repo's test binaries live under
  `target/debug/build/<crate>/<hash>/out/`).
- Changed: `cli_help.rs` (`i, tui [options]`; `codex i` in `help all`), `surfaces.rs`
  (`("i", "workspace")`), `codex-workspace/tests/workspace.rs` (the job-store test writes
  `jobs.toml` and calls `job_rows(dir)`; theme colour assertions use `theme::Color`),
  `codex-workspace/tests/m55b.rs` (colour comparisons via `paint::of` / `theme::Color`).
- The workspace crate's test files were rewritten mechanically from `codex_tui::` to
  `codex_workspace::` (the crate rename).

## 9. Carried / not met

1. **The full CLI dependency guard (acceptance 1's second half) is NOT met.** `codex-cli` still
   links the daemon-verb crates — `codex-netnode`, `codex-models` (and `ort`, via `codex-graph`),
   `codex-index`, `codex-jobs`, `codex-cron`, `codex-vfs`, `codex-mcp` — because the verb modules
   still live in `crates/codex-cli` and moving them needs `crates/codex-daemon` (out of this
   order's allowed paths). ORD-200 owns the move and `tools/guard/cli-deps.sh`. What this order
   lands: the exclusions it *can* enforce (no terminal UI in `codex`, no engine runtime in the
   workspace) fail on any new leak, and the carried crates are pinned by name in the guard test's
   doc comment.
2. **`codex-workspace` → `codex-graph` → `codex-models` (and `ort`).** `codex-graph` uses only
   `codex_models::domain`. The fix is to move `domain` out of `codex-models` (or feature-gate
   `ort`), which needs `crates/codex-graph`/`crates/codex-models` — out of this order's scope.
   ORD-200 (whose guard lists `codex-models` and `ort`) has to take it.
3. **The REPL's `init.codex` / `startup.codex`** (2-R101 §10.1) belongs to ORD-198; this order
   only added `workspace.codex` and the shared `config_root` rule.
4. **2-R101 §5's order table** was not edited (the research doc is not in this order's allowed
   paths); the T200 row lives in the record D343 and the exit doc.
5. **The unit file / libexec layout** (`codex` + `codex-workspace` on PATH, `codexd` + adapters +
   `codex-elevated` under `libexec/codex/`) is ORD-200's packaging change; the binary lookup this
   order implements already tolerates both layouts (sibling of `codex`, or `$CODEX_WORKSPACE`).

## 10. Notes

- `codex-cli/src/main.rs` lost five modules (`get`, `tree`, `render`, `tui_cmd`) and gained
  `workspace_cmd`; the CLI's `Command::I` carries a passthrough `args` vector
  (`trailing_var_arg`, `allow_hyphen_values`), so `codex i --snapshot 90x24` and `codex i --init`
  reach the workspace unchanged.
- `codex --interactive` is mapped in the CLI's `prepare` (it is not a clap flag); `-i` is not a
  flag at all (§10.5). `codex --interactive --help` prints the `i` surface's leaf help.
- The theme table moved to `codex-client` with a plain `Color`; only `render.rs` (12 sites) paints
  it. Two test files needed the conversion (`paint::of`), nothing else in the workspace changed.
- The `jobs` read model is deliberately tolerant (`toml::Value`/`serde_json::Value`): it shapes
  rows for the sheet and never loads or runs a job.
- `codex-workspace` now depends on `codex-client` and dropped `codex-jobs`.
- `--snapshot`'s `--widgets` sampler is a fixed rising series (deterministic frames) — unchanged
  from the old `tui_cmd`.

**Sign-off (2026-12-31).** Verified by the researcher after the continuation: fmt clean, clippy
`-D warnings` clean, `cargo test --workspace --no-fail-fast` **1376 passed / 0 failed** (1363 +
13 net), `tests/SURFACES-EXIT.md` rows PASS/PARTIAL as recorded (row 1 partial: `codex-cli` still
links the daemon-verb crates — ORD-200's scope; the ratatui/codex-workspace exclusion holds and
the CI step runs it). Numbers accepted: `codex` 81,324,192 → **80,252,672 B**, `codex-workspace`
**6,631,760 B**, `codexd` 3,567,456 B; `codex get` worst single-cell median 60.8 ms (PASS ≤ 80
ms). Commit `7207cd6`. The recurring test nit (`codex-mountd serve` left running by a live test)
noted again — two stale processes (pids 40431, 43458) killed; carried to the hardening list.
Closed; next ORD-197 (engine autonomy).
