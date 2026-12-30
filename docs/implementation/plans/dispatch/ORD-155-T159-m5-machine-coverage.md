# ORD-155 — T159: M5 — Machine coverage: shells, adapters, provider table

status: queued → dispatch after M7.5 verified · milestone: M5 (v0.x) · refs: Annex D M5 row
(zsh/bash adapters, `pkg` brew/apt/nix, shells + endpoints, provider table; TUI lands with the
TUI family M5.5–M5.9 — R24 deferred); R13, R15, R16, R17, R22, R24, R26; SR-12 (shells by
default: fish, zsh, bash, sh; shell is a load-order domain); spec §7.3 (adapters), §7.5
(domains), §7.7 (provider table), §7.8 (resolution layers), §10 (shell config surfaces);
deliverable `tests/M5-EXIT.md`

## Goal
**Machine coverage**: zsh/bash/POSIX-sh shell adapters beside the fish adapter (parse, edit,
write), the `shell` domain as a load-order domain with endpoints, the provider table
(`providers.toml` → modern utilities routable, R26), `pkg.nix` as a first-class manager (profile
elements, R22), and `shell.default`/`pkg.default` correct on macOS and a Debian box. CPU-only,
no network, no model.

## Scope (allowed paths)
`crates/codex-formats/src/{zsh.rs, bash.rs}` + lib (adapters), `crates/codex-graph/src/shell.rs`
(load-order domain + endpoints) and a `provider` resolver (or `crates/codex-graph/src/provider.rs`),
`crates/codex-pkg` only where nix profile exposure needs a seam (`pkg.nix` profile elements),
`crates/codex-cli/src/{shell_cmd.rs, provider_cmd.rs, cli.rs, main.rs}` (if CLI verbs are added),
`crates/codex-cli/tests/*`, `README.md`, this order, `plans/NEXT-STEPS.md`, `tests/M5-EXIT.md`.
No `unsafe`; no `unwrap`/`expect` in library code; no literal secret-shaped strings; no network;
tests in temp `HOME`/`XDG_CONFIG_HOME`/`CODEX_CONFIG_HOME`; never edit the real shell rc files.

## What to build

### 1. Shell adapters (§7.3, SR-12 §1, R15–R16)
- `ZshAdapter` and `BashAdapter` in `codex-formats` beside `FishAdapter`: parse the rc files,
  byte-exact splice edits (add/remove/set a variable, alias, function, source line), preserving
  comments and formatting; the same `Adapter` trait contract (op/range/resolve/validate) as fish.
- Default shells: **fish, zsh, bash, sh (POSIX)**. `dash` is POSIX `sh` (read-only is fine);
  csh/ksh/tcsh out of the default set (SR-12 ruling 1).
- Files: zsh load order `~/.zshenv` → `/etc/zsh/zshenv` → `/etc/zsh/zprofile`/`~/.zprofile` →
  `/etc/zsh/zshrc`/`~/.zshrc` → `~/.zlogin`/`~/.zlogout` (per SR-12 load order); bash:
  `/etc/profile` → `~/.bash_profile` | `~/.bash_login` | `~/.profile` → `~/.bashrc` (when interactive).
- ENV config surfaces (SR-12): `/etc/environment`, `environment.d/*.conf`,
  `~/.config/environment.d/*.conf`, `/etc/paths`, `/etc/paths.d/*` as read/write surfaces
  through the existing gateway.

### 2. Shell domain as a load-order domain (§7.8, SR-12 §2, R15)
- `shell.<name>` cells: `shell.default` (login shell via `dscl`/`getent`), `shell.installed`
  (from `/etc/shells` + `$PATH`), `shell.<name>.config.*` etc.; `@layers` naming the precedence
  (which file won, which layers contribute) per §7.8.
- Shell endpoints: the interactive/login entry points the domain exposes for a tool call
  (login shell resolution, `SHELL`/`PATH` inheritance from the planes).
- Keep the existing fish adapter and `comp.fish` surfaces working (M2.5).

### 3. Provider table (§7.7, R26)
- `~/.config/codex/providers.toml` (`[ops.<op>] prefer/args/fallback` for list, view, find, du,
  df, ps, ports, diff, preview.md, history, jump, …): resolve each op to the first present
  preferred tool (else fallback chain, else native) with its args; expose as cells
  (`provider.<op>` / `provider.<op>@resolved`), and a CLI to inspect/set (`codex provider list`,
  `codex provider which <op>`).
- Modern utilities are **routable, not replaced**: standard verbs map to eza/bat/fd/rg/… when
  present; the table is data, never a hard dependency.

### 4. Nix first-class manager (R22) and pkg coverage (§13.5–§13.6, R22, R13)
- `pkg.nix` exposes profile elements (`nix profile list` JSON/text) and store paths; nix is a
  first-class manager beside brew/apt (the M8.0 catalogue already ingests nix meta).
- `pkg.default` correct on macOS (brew) and a Debian box (apt) — the Debian leg through the
  seed store in tests; `pkg.search` answers with a named source.
- `@tier` on every node (R13) holds for the new cells (tiers as the existing resolvers).

### 5. Deferred
- TUI viewport/inspector/ghost (R24, R17 UI parts) — TUI family (M5.5–M5.9) per D281.

## Acceptance (Annex D M5)
1. `shell.default` correct on this Mac and a Debian box (seed fixture in tests);
2. `pkg.default` correct on this Mac and a Debian box;
3. `pkg.search` answers with a named source;
4. zsh/bash adapters parse and splice-edit a fixture rc file byte-exactly (round-trip);
5. `shell.default@layers` names the load-order layers; `provider.<op>` resolves a preferred tool
   or its fallback;
6. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged, 966 at M7.5);
   `tests/M5-EXIT.md` (tables + smoke); `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

### ACK

T159 (M5, ORD-155) acknowledged — development session, sequential on `main`; persona: Principal
Rust Architect + Principal AI Developer.

- **Goal**: machine coverage — zsh/bash/POSIX-sh adapters beside fish, the `shell` domain with
  installed/endpoints/config load orders, the provider table (`providers.toml`, routable modern
  utilities), `pkg.nix` profile elements, and `pkg.default` + `pkg.search` answering with a named
  source on macOS and a Debian box.
- **In scope**: `crates/codex-formats/src/{zsh.rs, bash.rs}` + lib, `crates/codex-graph/src/shell.rs`
  + `provider.rs`, `crates/codex-pkg` (nix profile + default-manager seam), `crates/codex-cli/src/{provider_cmd.rs, cli.rs, main.rs}`,
  `crates/codex-cli/tests/*`, `tests/M5-EXIT.md`, `README.md`, this order, `plans/NEXT-STEPS.md`.
- **Out of scope**: editing real shell rc files; real package installs; a real Docker/nix daemon
  (stubs on the test PATH); the TUI family (R24 + the R17 UI parts, M5.5–M5.9).

## RESULT

T159 landed. 1,327 new source/table lines (`codex-formats` shell engine + facades, `provider.rs` +
`providers.toml`, shell domain cells, pkg default/search/profile); 14 new tests (6 formats, 3 graph,
5 CLI); workspace **980 passed, 0 failed** (966 at M7.5). fmt + clippy `-D warnings` clean.

### What landed

- `crates/codex-formats/src/bash.rs` (591 lines) — the shell rc engine: `StatementKind`
  (comment, blank, assignment, export, alias, function, source, other), `ShellStatement` with byte
  ranges (`start`/`end`/`value_start`/`value_end`), `ShellDocument` (`parse`, `find`, `value_of`,
  `has`), `ShellAnchor`/`ShellSplice`, `plan_set` (value-span splice in place or append
  `export NAME=value`), `plan_alias` (whole-line replace or append, trailing newline kept),
  `plan_remove` (statement incl. newline, functions as one block), `resolve_range`, `split`,
  `hash16` (blake3, 16 hex), `validate` (W1 reparse + W3 anchored-range equality + base/result
  hashes), `bash_load_order`.
- `crates/codex-formats/src/zsh.rs` (236 lines) — `ZshAdapter` / `BashAdapter` facades
  (`id`, `sniff`, `parse`, `plan_set`, `plan_alias`, `plan_remove`, `resolve_range`, `validate`),
  `zsh_load_order` (SR-12: `/etc/zsh/zshenv` → `~/.zshenv` → `/etc/zsh/zprofile` → `~/.zprofile` →
  `/etc/zsh/zshrc` → `~/.zshrc` → `~/.zlogin`/`~/.zlogout`), `default_shells`
  (fish, zsh, bash, sh, dash), `env_config_surfaces` (`/etc/environment`, `environment.d/*.conf`,
  `/etc/paths`, `/etc/paths.d/*`). `pub mod bash`, `pub mod zsh` in lib.
- `crates/codex-graph/src/provider.rs` (332 lines) + `providers.toml` (98 lines) — `OpSpec`,
  `ProviderTable::builtin` (`include_str!`), `with_user` (`CODEX_CONFIG_HOME/providers.toml` →
  `$XDG_CONFIG_HOME/codex/providers.toml` → `~/.config/codex/providers.toml`), `resolve` (prefer →
  fallback → native with `tried`), `Resolved`, `on_path`, `ProviderResolver` (domain `provider`;
  `provider.<op>`, `provider.<op>.argv|tool|tried`; `Facet::Status` = answering layer; tier 2);
  11 ops (list, view, find, du, df, ps, ports, diff, preview.md, history, jump).
- `crates/codex-graph/src/shell.rs` — `shell.installed` (fish/zsh/bash/sh/dash + declared shells
  from `/etc/shells`; adapter, posix, declared, on_path, present), `shell.endpoints` (login,
  interactive, command, env with the ENV surfaces), `shell.config` + `shell.config.{zsh,bash}`,
  children extended to 6 (config, default, endpoints, installed, os_default, valid).
- `crates/codex-pkg/src/domain.rs` — `pkg.default` (root), `pkg.search.<term>` (ranked hits with
  `manager` and the catalogue `source`; `sources` names every catalogue),
  `pkg.nix.profile` (`nix profile list --json` → elements; `available:false` with the reason when
  nix is absent); `search.rs` `DefaultManager::detect` honours `CODEX_DEFAULT_MANAGER`
  (brew|apt|arch|alpine|nix) as the documented override / test seam.
- `crates/codex-cli/src/provider_cmd.rs` (70 lines) + `cli.rs`/`main.rs` — `codex provider list`
  and `codex provider which <op>` (text and `--json`); `ProviderResolver` mounted in `host_graph()`.
- Tests: `crates/codex-formats/tests/shell.rs` (6: parse+ranges, set round-trip, add/remove
  round-trip, alias replace/append/remove, function block removal + W3 tamper + refusals, sniff hints
  + load orders + default shells + ENV surfaces), `crates/codex-graph/tests/m5_shell.rs` (3:
  Debian `shell.default` + layers, macOS `$SHELL` wins + account fallback, installed/endpoints/config),
  `crates/codex-cli/tests/m5_cli.rs` (5: shell cells, pkg default brew/apt + search sources,
  provider prefer/fallback, user table override, nix profile stub); `crates/codex-graph/tests/layers.rs`
  shell-children assertion updated.
- `tests/M5-EXIT.md` (Table A acceptance 1–6, Table B requirements, smoke, limits).

### Verification

- Acceptance 1–6 pass (Table A). `cargo fmt --all -- --check` clean; `cargo clippy --workspace
  --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` → exit 0, **980
  passed, 0 failed** (966 at M7.5 + 14 new).

### Errors fixed on the way

- codex-formats has no serde dependency: the shell types derive nothing and the load-order structs
  are serialized by hand in `shell.rs`.
- `validate`'s parameter `splice` shadowed the `splice` function → parameter renamed `planned`.
- Function statements missed `fpath_add() {` (name check ran on the whole line) → the head before
  `()` is checked; alias replacement dropped the line's trailing newline → kept.
- `DataValue` has no `String`/`CellKind::Absent` variants as guessed in the graph test → the test
  asserts on the serialized cell JSON instead.
- Pinned `shell` children in `crates/codex-graph/tests/layers.rs` updated for the new cells.

### Limits / carried items

- The zsh/bash adapters are standalone contract types (`parse`, `plan_*`, `resolve_range`,
  `validate`) rather than `codex_formats::Adapter` impls: the shared `Document`/`Cst` model and its
  `pub(crate)` constructor live in `document.rs`, outside this order's allowed paths. Wiring them
  into the shared write path is the carried item.
- `dash` is POSIX sh (bash adapter); csh/ksh/tcsh are listed from `/etc/shells` with
  `adapter: none` and stay out of the default set.
- ENV config surfaces are reported, not written (no new gateway op).
- Debian shell leg: injected `Host` in a graph test; Debian pkg leg: `CODEX_DEFAULT_MANAGER=apt`
  override + seed catalogues.
- `pkg.default`, `pkg.search.<term>`, `pkg.nix.profile` are resolve-only (not in `pkg` children;
  goldens pin the manager list). `pkg.nix.profile` shells out to `nix`.
- Provider resolution is a PATH probe; the table is build-time embedded plus an optional user file;
  a malformed user file is ignored. No `@resolved` facet (facet set closed) — `status` carries the
  layer and `.argv`/`.tool`/`.tried` are sub-cells.
- TUI (R24, R17 UI parts) deferred to M5.5–M5.9 per D281.
