---
id: "D343"
type: "dec"
title: "T200 (ORD-196) the surfaces on `codex-client` — the local graph reader and the shared view model move into `codex-client`; `codex-tui` becomes `codex-workspace` (its own binary, `codex i`/`--interactive` exec it, `codex tui` a hidden alias, no `ratatui` in `codex`); `~/.config/codex/workspace.toml` + `workspace.codex`; the domain-verb carry stays with ORD-200"
status: "agreed"
defined_in: "2-R101 §9.3 (the workspace front is its own binary)"
reason: "ORD-196 (T200) delivered; tests/SURFACES-EXIT.md; results docs/implementation/plans/SURFACES-RESULTS.md"
refs: ["2-R101", "D342", "21"]
---

ORD-196 delivered; `tests/SURFACES-EXIT.md` is the acceptance record and
`docs/implementation/plans/SURFACES-RESULTS.md` the account.

1. **One front library.** `crates/codex-client` now carries the local read path (`graph`:
   `host()`, `get`, `tree`; `display`: the value/facet/error rendering) and the shared view model
   (`theme` with a terminal-free `Color`, `palette`, `themes_data`, `fonts`, `session`, `planes`,
   `views` = `fold_ascii` + `Section`/`FindItem`, `jobs` = a tolerant read model over
   `jobs.toml`/`jobs.d`/`job-state.json`). The CLI's `get`/`tree` and `theme`/`fonts`/`session`/
   `env` verbs read `codex_client::*`; no module of the `codex` front imports the workspace crate,
   `ratatui` or `codex_tui` (`crates/codex-cli/tests/surface_guard.rs`).
2. **The workspace is its own binary.** `crates/codex-tui` → `crates/codex-workspace` (package
   `codex-workspace`, lib `codex_workspace`, bin `codex-workspace`). `codex i`, `codex
   --interactive` and the hidden alias `codex tui` exec the sibling `codex-workspace` with every
   argument passed through (`$CODEX_WORKSPACE` overrides; a missing binary is the typed
   `E_WORKSPACE_DOWN` with the build hint). The `codex` binary no longer links `ratatui`
   (`cargo tree -p codex-cli -e normal`: no `ratatui`, no `crossterm`, no `codex-tui`, no
   `codex-workspace`). The help registry's surface is `i, tui [options]` (canonical `i`).
3. **The workspace UI config** is `~/.config/codex/workspace.toml` (the config root rule
   `CODEX_CONFIG_HOME` → `XDG_CONFIG_HOME/codex` → `~/.config/codex` moved to
   `codex_client::state::config_root`). One schema (`codex_workspace::config::SCHEMA`): `--init`
   writes the fully-defaulted file with a comment per key, the loader reads the same table, an
   unknown table/key or a mistyped value is an error naming it, a flag beats the file and the file
   beats the defaults. The keys drive the app (`layout.split`, `panes.graph|prompt`, `bars.top`,
   `bars.segments`, `widgets.dock`, `views.start`, `theme.name|glyphs|depth|motion`,
   `keymaps.preset`, `prompt.ghost`).
4. **The startup program** `~/.config/codex/workspace.codex` runs when the workspace opens (live
   and harness starts; not the headless print modes). It runs through the `codex` language front
   (`codex <file>`; `$CODEX` overrides, else the sibling `codex`) — one evaluator, not a second
   copy in the UI crate. A missing file is silent; a failing one reports its exit code and stops
   the start (`--no-startup` skips it; `--verbose` names it).
5. **The guard, extended.** `crates/codex-cli/tests/surface_guard.rs` asserts: the `codex` tree has
   no `ratatui`/`crossterm`/`codex-tui`/`codex-workspace`; the `codex-workspace` tree has no
   `codex-daemon`/`codex-netnode`/`codex-index`/`codex-cron`/`codex-vfs`/`codex-mcp`/`codex-jobs`/
   `iroh`/`libp2p`/`tantivy`; no surface source imports the workspace crate or `ratatui`; the CLI
   manifest declares none of them. CI runs the same two `cargo tree` checks.
6. **Carried (recorded, not hidden).** (a) `codex-cli` still links the daemon-verb crates until
   ORD-200 moves the verbs into `codex-daemon` and adds the full `tools/guard/cli-deps.sh`; the
   guard pins today's boundary (no UI in `codex`, no engine runtime in the workspace) and fails on
   any new leak. (b) `codex-workspace` reaches `codex-models` (and `ort`) only through
   `codex-graph`, which uses nothing but `codex_models::domain`; splitting `domain` out or
   feature-gating `ort` needs `crates/codex-graph`/`crates/codex-models`, outside ORD-196's scope —
   carried to ORD-200.
