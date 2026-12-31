# Convergence E — results (T185 / ORD-181)

Short record; the acceptance table with evidence is `tests/CONVERGENCE-E-EXIT.md`.

**What landed.** The dev/package surface seams:

1. **`dev.files` views against the graph root** (`crates/codex-dev/src/{resolver.rs, views.rs}`,
   `crates/codex-cli/src/dev_cmd.rs`): `DevResolver::from_env` roots at the home directory (the
   graph location root) and `dev files` CLI does the same, so a relative path in a view no longer
   changes meaning with the caller's cwd; an absolute path is used as given
   (`views::resolve_path`). New path forms: `dev.files."<path>"` (type inferred from the extension,
   every view field) and `dev.files."<path>".<field>` (one field); `dev.files.types.<mime>` names
   the view type and its fields (`views::mime_of`, `views::type_of_mime`, `views::infer_type`); the
   `dev.files.<type>.<file>.<field>` form stays. A missing path is the typed `E_NOT_FOUND` with the
   path relative to the graph root in the message. The M7.5 test fixture updated: its README lives
   at the fixture home (the graph root).
2. **`dev.lsp.installed`** (`resolver.rs`): one row per language with an LSP server — `lang`,
   `server` (the declared seed id), `provider`, `licence`, `resolved` (the path on PATH, or null)
   and `reason` (null, `not on PATH`, or `file-named server`). `dev.lsp` (the bare view) is
   unchanged.
3. **`codex machine devenv baseline`** (`cli.rs`, `dev_cmd.rs`): `--plan` prints the rows
   (`manager`, `argv`, `elevation`, `present`) from `db::baseline_plan` (platform from
   `std::env::consts::OS`, so the plan is non-empty on darwin) and `--json` emits them. **Report-only
   by decision D328**: `--yes` is refused with `E_VALIDATION` naming the decision; nothing is ever
   executed from this command (`ensure` paths stay the execution route).
4. **`pkg.search.<term>`** (`crates/codex-pkg/src/domain.rs`): beside the catalogue hits, the
   manager's own read-only search — the first of `brew search <term>`, `nix search nixpkgs <term>`,
   `apt-cache search`, `dnf search`, `pacman -Ss` whose binary is on PATH — parsed into rows
   (`name`, `manager`, `source`, `cached`), cached under `<state>/pkg/search-<manager>-<term>.json`
   for a TTL (`CODEX_PKG_SEARCH_TTL_SECS`, default 300 s). A fresh cache answers even after the
   manager leaves PATH (`cached: true`). No manager on PATH and no catalogue hit → typed
   `E_NOT_FOUND` naming the managers tried. `pkg.default` and `pkg.nix.profile` already carry
   their `@desc`/`source` (verified, unchanged).
5. **Providers `@resolved`** (`crates/codex-toolchain/src/model.rs`): `Provider` gains `resolved`
   (path) and `reason` (null / `not on PATH` / package-manager spelling), computed with
   `Toolchain::resolution`; the `@capabilities` JSON carries both keys per provider.
6. **`env.<NAME>@doc`/`@values` probe fallback** (`crates/codex-graph/src/{env_card.rs, env.rs}`):
   curated cards first; without one, the deterministic `--help` probe — the program is the
   lowercase prefix before `_` (`GIT_DIR` → `git`) else the lowercase name; the line naming the
   variable gives the doc, `one of:` or `(a|b|c)` gives admitted values; the answer is cached at
   `<state>/cards/env-<name>.json` keyed by the BLAKE3 hash of the help text (changed help
   re-probes). Never a model call; an unprobeable name stays null with the reason
   (`no discovery card declares …; the --help probe found nothing (…)`).
7. **`bin.<cmd>.env` / `bin.<cmd>.env.<NAME>`** (`crates/codex-graph/src/bin.rs`): the card's
   declared variables served through the bin resolver — the list cell (`vars`, `source: card`) and
   one variable (`type`, `default`, `tier`, `sources`, `secret`; `@doc` = the doc line, `@values`
   from the card or null with the reason when the card declares none).

**Files.** `crates/codex-dev/src/{resolver.rs, views.rs}`;
`crates/codex-graph/src/{env_card.rs, env.rs, bin.rs}`; `crates/codex-pkg/src/domain.rs`;
`crates/codex-toolchain/src/model.rs`; `crates/codex-cli/src/{cli.rs, dev_cmd.rs}`;
`crates/codex-cli/tests/{convergence_e.rs (new), m75_cli.rs}`.

**Decisions.** D328: `os_dev_baseline` is report-only by design — the plan lists the rows and
`--yes` is refused; execution stays with the ensure chain of `dev.<subdomain>.ensure` (the
baseline needs elevation on non-macOS platforms and an Xcode prompt on macOS, which an
unattended command must not trigger; the rows give the operator the argv instead).

**Carried / notes.** The `--help` probe's program heuristic is deliberately simple (prefix before
`_`, else the variable name); a name whose program is unrelated stays unprobeable with a reason.
`pkg.search` manager rows come from the first manager on PATH (not every manager). The
`tui_wiring_a` PTY test flaked under full-suite load and passes alone and on re-run.

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1245 passed / 0 failed** (1240 + 5 net), exit doc rows
1–6 PASS. Commit `8c02dbf`. Closed; next is ORD-182 (M3.5 part 1 — the model domain, CPU half).
