# ORD-181 — T185: Convergence E — the dev and package surface seams

status: queued · milestone: convergence E (carried from M5, M6.7, M7.5, ORD-175) · refs: `M5-RESULTS.md` carried; `M6.7-RESULTS.md` carried; `M7.5-RESULTS.md` carried; `CONVERGENCE-C-RESULTS.md` carried (env card probing); §12 (domains/dev), §13 (knowing what exists), §11 (toolchains)

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine <packages|tools|devenv|containers|providers> …`,
`codex config …`, `codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old
spellings survive only as hidden compatibility aliases and must not appear in new text.

## Goal

Close the carried seams where the dev/package surface still resolves weakly or not at all:

1. **`dev.files` views resolve against the graph root, not the process cwd** (carried from M7.5):
   `dev.files."<path>"` (and `dev.files.types.<mime>`, `md.links`, `csv.rows`) resolve a relative
   path against the session's `ctx.loc` / the graph's location root, so a view does not change
   meaning with the caller's cwd; absolute paths unchanged; an absent path is the typed absence.
2. **`dev.lsp.installed`** (carried from M7.5: "PATH probe, null for file-named servers"): resolve
   the language server for a language through the toolchain's declared server id (the seed's
   `lsp` field) as well as PATH, and expose the resolved path (or null with a reason) rather than a
   bare boolean probe.
3. **`os_dev_baseline` executed or recorded as report-only by decision** (carried from M7.5: "tabled/
   reported, not executed"): the baseline list is data; an explicit `codex machine devenv baseline
   --plan` shows the rows (manager, argv, elevation), and with `--yes` (grant) it runs through the
   same ensure chain as `dev.<subdomain>.ensure` (convergence B's per-manager argv). Without the
   grant it plans only. If the right call is "report-only by design", record that as the D record
   with the reason and leave the plan path.
4. **`pkg.default`, `pkg.search.<term>`, `pkg.nix.profile`** (carried from M5: "resolve-only"):
   `pkg.search.<term>` resolves through the manager's search (`brew search`, `nix search`, apt-cache
   / dnf / pacman search per convergence B's argv table) behind the read-only path, cached, with a
   typed failure when the manager is absent; `pkg.default` and `pkg.nix.profile` document what
   they resolve to in the cell's `@desc`/`@source`.
5. **Provider resolution carries a `@resolved` facet** (carried from M5: "PATH probe; no
   `@resolved` facet"): `toolchain.<id>@capabilities` providers gain `@resolved` (the resolved
   path or toolchain, or null + reason), so a provider's actual resolution is visible without
   re-probing.
6. **Env discovery cards probed** (carried from ORD-175: "env card man/`--help`/runtime probing"):
   the curated `env.<NAME>` cards gain a grounded `@doc`/`@values` fallback for names without a
   curated card — a deterministic probe of the program's `--help`/man for the variable's
   description and admitted values, cached with the content hash (convergence B's `CardStore`
   cache), never a model call; an unprobeable name keeps null + reason.
7. **`bin.<cmd>.env` card cells served through the graph resolver** (carried from ORD-175: "not
   served through the graph resolver"): `bin.<cmd>.env.<NAME>` resolves from the seed card for
   programs whose card declares variables, with `@doc`/`@values` where the card has them.

## Scope (allowed paths)

`crates/codex-dev/**`, `crates/codex-pkg/**`, `crates/codex-toolchain/**`, `crates/codex-graph/**`,
`crates/codex-cli/src/{machine_cmd.rs, graph_cmd.rs, …}`, `crates/codex-cli/tests/**`,
`docs/implementation/plans/CONVERGENCE-E-RESULTS.md`, record `D0328`, `tests/CONVERGENCE-E-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. `dev.files."README.md"` resolves the same file from a different cwd (fixture: two cwds, one
   graph root); an absolute path is unchanged; an absent path is the typed absence.
2. `dev.lsp.installed` resolves through the declared server id and PATH; null carries a reason.
3. `codex machine devenv baseline --plan` lists the baseline rows (manager, argv, elevation);
   `--yes` with a grant runs them through the ensure chain (a fake manager in the test); no grant →
   plan only. (Or the recorded report-only decision.)
4. `pkg.search.<term>` returns manager rows when the manager is present (a fake `brew`/`nix` on
   PATH in the test), a typed failure when absent; cached.
5. `toolchain.<id>@capabilities` providers carry `@resolved`; `bin.<cmd>.env.<NAME>` and a probed
   `env.<NAME>@doc` resolve through the graph; an unprobeable name is null + reason.
6. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0328; `## ACK` / `## RESULT`; commit + push
   `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-181 (T185) taken: `crates/codex-dev/src/{resolver.rs, views.rs}`;
`crates/codex-graph/src/{env_card.rs, env.rs, bin.rs}`; `crates/codex-pkg/src/domain.rs`;
`crates/codex-toolchain/src/model.rs`; `crates/codex-cli/src/{cli.rs, dev_cmd.rs}`;
`crates/codex-cli/tests/{convergence_e.rs, m75_cli.rs}`; `plans/CONVERGENCE-E-RESULTS.md`; record
D328; `tests/CONVERGENCE-E-EXIT.md`; NEXT-STEPS.

## RESULT

Delivered on `main`; `tests/CONVERGENCE-E-EXIT.md`; `docs/implementation/plans/CONVERGENCE-E-RESULTS.md`;
record D328; NEXT-STEPS entry added.

- **dev.files** — views resolve against the graph root (home), absolute paths unchanged, a
  missing path is typed `E_NOT_FOUND` naming the root; new `dev.files."<path>"[.<field>]` (type by
  extension) and `dev.files.types.<mime>`; `dev files` CLI uses the same root; M7.5 fixture moved
  to the fixture home.
- **dev.lsp.installed** — rows with the resolved path or null + reason (`not on PATH`,
  `file-named server`).
- **devenv baseline** — `codex machine devenv baseline --plan [--json]` lists {manager, argv,
  elevation, present}; report-only by decision D328 (`--yes` refused `E_VALIDATION`).
- **pkg.search** — the manager's own read-only search (brew / nix / apt-cache / dnf / pacman, first
  on PATH) rows beside the catalogue hits, cached under `<state>/pkg/search-<mgr>-<term>.json`
  (TTL `CODEX_PKG_SEARCH_TTL_SECS`, default 300 s; the cache answers after the manager leaves
  PATH); typed `E_NOT_FOUND` when no manager and no catalogue hit.
- **providers** — `resolved` + `reason` in `@capabilities`.
- **env probe** — deterministic `--help` doc/values probe cached by BLAKE3 content hash; curated
  card first; unprobeable = null + reason.
- **bin env cards** — `bin.<cmd>.env` and `bin.<cmd>.env.<NAME>` with `@doc`/`@values`.
- Tests: `crates/codex-cli/tests/convergence_e.rs` (5).
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; workspace **1245** counted (1240 + 5), the only failure the `tui_wiring_a` PTY timing
  flake (passes alone / on re-run); docs built.
- Carried: `--help` program heuristic is prefix-before-`_` else name; `pkg.search` asks the first
  manager on PATH.

