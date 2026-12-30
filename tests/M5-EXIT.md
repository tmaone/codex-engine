# M5 — machine coverage: exit evidence (ORD-155, T159)

Deliverable for `ORD-155 — T159: M5 — Machine coverage: shells, adapters, provider table`. CPU-only,
no network, no model. Every test runs in a temp `HOME` / `CODEX_STATE_DIR`; the real shell rc files
are never touched; `nix` and `soda` helpers are stubs on the test PATH; the Debian leg runs on an
injected `Host` (graph test) and the seed catalogues (CLI test).

## Table A — Annex D M5 acceptance

| # | Acceptance row | Evidence | Result |
|---|---|---|---|
| 1 | `shell.default` correct on this Mac and a Debian box (seed fixture in tests) | CLI `shell_default_layers_installed_endpoints_and_config`: with `SHELL=/bin/zsh`, `codex get shell.default` → `/bin/zsh` and `shell.default@layers` shows the env layer unshadowed. Graph `crates/codex-graph/tests/m5_shell.rs::shell_default_on_a_debian_box_is_the_account_shell_and_the_layers_name_the_load_order`: injected Debian `Host` (Linux, `/etc/shells` = sh/bash/dash, `getent passwd tester` → `/bin/bash`, no `$SHELL`) → `shell.default` = `/bin/bash`. Also `shell_default_on_macos_takes_the_env_layer_when_shell_is_set` (`$SHELL` wins; without `$SHELL` the account shell wins). | pass |
| 2 | `pkg.default` correct on this Mac and a Debian box | `pkg_default_is_brew_on_this_mac_and_apt_on_a_debian_box_and_search_names_its_source`: `CODEX_DEFAULT_MANAGER=brew` → `{manager: brew, available: true}`; `CODEX_DEFAULT_MANAGER=apt` → `{manager: debian, label: "apt (Debian/Ubuntu)", available: true}` (seed Debian catalogue loaded). | pass |
| 3 | `pkg.search` answers with a named source | same test: `codex get pkg.search.py --json` → hits non-empty, every hit carries `source` and `manager`; the `sources` list names the catalogues (`brew → seed/pkg/sources/brew.json`, `debian → seed/pkg/sources/debian/Packages`, nix, arch, alpine). | pass |
| 4 | zsh/bash adapters parse and splice-edit a fixture rc file byte-exactly (round-trip) | `crates/codex-formats/tests/shell.rs` (6 tests): parse → statements with byte ranges (comment, export, alias, blank, function block); `plan_set EDITOR nano` splices exactly bytes 26..28 and the expected file differs only there; re-parse, `plan_set EDITOR vi` restores the original bytes; append `export FOO=bar` then `plan_remove FOO` restores; alias replace/append/remove round-trip; function removed as one block; W3 tamper rejected; newline value refused; `validate` (W1 reparse + W3 + base/result hashes) passes on every plan. | pass |
| 5 | `shell.default@layers` names the load-order layers; `provider.<op>` resolves a preferred tool or its fallback | `shell.default@layers` → `[os_default, declaration, user, env]` (macOS with `$SHELL`) / `[os_default, declaration, user]` (Debian), each with source + shadowed. `provider_which_resolves_a_preferred_tool_or_the_fallback_chain`: without eza, `provider which list` → `{tool: ls, source: fallback, argv: ["ls","-la"]}` with `tried` listing eza absent; with a stub `eza` → `{tool: eza, source: prefer, argv: ["eza","--long","--git","--group-directories-first"]}`; `codex get provider.list` resolves the same; `provider list` → 11 ops. `provider_table_is_data_and_a_user_file_overrides_an_op`: a `providers.toml` under `CODEX_CONFIG_HOME` overrides `ops.list` and leaves other ops intact. | pass |
| 6 | fmt / clippy / workspace tests green (prior suite 966 at M7.5) | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean (only the pre-existing nom future-incompat note); `cargo test --workspace --no-fail-fast` → exit 0, **980 passed, 0 failed** (966 + 14 new). One pinned graph test was updated: `crates/codex-graph/tests/layers.rs` shell children now names the three new children (config, endpoints, installed). | pass |

## Table B — requirement coverage

| R | Requirement (short) | Where | Status |
|---|---|---|---|
| R13 | `@tier` on every node; `pkg.default` is the host's default manager | every new cell sets `Facet::Tier = 2`; `pkg.default` at the pkg root (`codex-pkg/src/domain.rs` resolve, before `parse_manager`) | built |
| R15 | shell domain as a load-order domain; shells by default (SR-12: fish, zsh, bash, sh; dash = POSIX sh) | `codex-graph/src/shell.rs`: `shell.installed` (`fish, zsh, bash, sh, dash` + declared/on_path/adapter/posix), `shell.endpoints` (login, interactive, command, env), `shell.config.{zsh,bash,env}`; `codex-formats::default_shells` | built |
| R16 | shell adapters with parse/edit/write (op/range/resolve/validate) | `codex-formats/src/bash.rs` (`ShellDocument`, `ShellStatement`, `ShellAnchor`, `ShellSplice`, `plan_set`, `plan_alias`, `plan_remove`, `resolve_range`, `validate`), `zsh.rs` (`ZshAdapter`, `BashAdapter`, `zsh_load_order`, `env_config_surfaces`) | built as standalone contract types (not `Adapter` trait impls — see limits) |
| R17 | UI parts (viewport/inspector/ghost) | deferred with the TUI family (M5.5–M5.9, D281) | deferred |
| R22 | nix as a first-class manager: profile elements, store paths | `codex-pkg/src/domain.rs` `profile_cell` (`pkg.nix.profile` → `nix profile list --json` → elements `{name, attr_path, store_path, original_url, active}`); test `pkg_nix_profile_exposes_profile_elements_from_a_nix_stub` | built |
| R24 | TUI | deferred (D281) | deferred |
| R26 | provider table: modern utilities routable, never replaced | `codex-graph/src/provider.rs` (`ProviderTable::builtin` over `providers.toml`, `with_user`, `resolve`), `ProviderResolver` (`provider.<op>`, `provider.<op>.argv|tool|tried`), `providers.toml` (11 ops: list, view, find, du, df, ps, ports, diff, preview.md, history, jump), CLI `codex provider list|which` | built |
| SR-12 §1 | default shells + load order + ENV config surfaces | `bash_load_order` (`/etc/profile` → `.bash_profile` → `.bash_login` → `.profile` → `.bashrc`), `zsh_load_order` (`/etc/zsh/zshenv` → `.zshenv` → `/etc/zsh/zprofile` → `.zprofile` → `/etc/zsh/zshrc` → `.zshrc` → `.zlogin` → `.zlogout`), `env_config_surfaces` (`/etc/environment`, `environment.d/*.conf`, `/etc/paths`, `/etc/paths.d/*`) | built |
| SR-12 §2 | shell is a load-order domain (`@layers` naming precedence) | `shell.default@layers` unchanged from M2 and exercised on both hosts in `m5_shell.rs` | built (already in M2) |

## What landed

- `crates/codex-formats/src/bash.rs` (591 lines) + `zsh.rs` (236 lines) — the shell rc engine
  (statement parse with byte ranges, byte-exact splices, `resolve_range`, `validate` with W1/W3 and
  blake3 hashes), the `ZshAdapter`/`BashAdapter` facades, load orders, the default shell set and the
  ENV surfaces; exported from the crate root (`pub mod bash`, `pub mod zsh`).
- `crates/codex-graph/src/provider.rs` (332 lines) + `providers.toml` (98 lines) — `ProviderTable`,
  `Resolved`, `on_path`, `config_path` (`CODEX_CONFIG_HOME/providers.toml` →
  `$XDG_CONFIG_HOME/codex/providers.toml` → `~/.config/codex/providers.toml`), `ProviderResolver`;
  mounted in `host_graph()`.
- `crates/codex-graph/src/shell.rs` — `shell.installed`, `shell.endpoints`, `shell.config.{zsh,bash,env}`,
  children list extended (config, default, endpoints, installed, os_default, valid).
- `crates/codex-pkg/src/domain.rs` — `pkg.default` (root), `pkg.search.<term>` (hits carry the
  catalogue `source`; `sources` lists every catalogue), `pkg.nix.profile`; `search.rs`
  `DefaultManager::detect` honours the documented `CODEX_DEFAULT_MANAGER` override.
- `crates/codex-cli/src/provider_cmd.rs` + `cli.rs`/`main.rs` — `codex provider list|which <op>`.
- Tests: `crates/codex-formats/tests/shell.rs` (6), `crates/codex-graph/tests/m5_shell.rs` (3),
  `crates/codex-cli/tests/m5_cli.rs` (5); `crates/codex-graph/tests/layers.rs` shell-children
  assertion updated.

## Smoke

```
codex get shell.default                              # /bin/zsh  ($SHELL wins)
codex get 'shell.default@layers' --json              # os_default, declaration, user, env (shadowed flags)
codex get shell.installed --json                     # fish/zsh/bash/sh/dash with adapter, declared, on_path
codex get shell.endpoints --json                     # login, interactive, command, env
codex get shell.config.zsh --json                    # /etc/zsh/zshenv → ~/.zshenv → … → ~/.zlogin
codex get pkg.default --json                         # brew (macOS); CODEX_DEFAULT_MANAGER=apt → debian
codex get pkg.search.py --json                       # hits with source + the catalogue sources
codex provider list                                  # list → eza (prefer) …; view → bat; find → fd; …
codex provider which list                            # list → eza (prefer) argv: eza --long --git --group-directories-first
codex get provider.list --json                       # the resolved cell (+ .argv / .tool / .tried)
codex get pkg.nix.profile --json                     # nix profile elements (stub in tests)
```

## Known limits

- **The zsh/bash adapters are contract modules, not `codex_formats::Adapter` trait impls.** They
  expose the same four operations — `parse`, `plan_*` (op), `resolve_range` (range), `validate` —
  over their own `ShellDocument` with byte ranges and blake3 hashes, and they satisfy the
  byte-exact round-trip acceptance. Registering them in the shared write path needs the crate's
  `Document`/`Cst` model, whose constructor is `pub(crate)` in `document.rs` — a file outside this
  order's allowed paths (`zsh.rs`, `bash.rs`, lib). That wiring is the carried item.
- `dash` is treated as POSIX `sh` (`bash` adapter, read-only intent); csh/ksh/tcsh are in
  `shell.installed` (declared by `/etc/shells`) with `adapter: none` and are out of the default set.
- The ENV config surfaces are reported (`shell.config.env`, `shell.endpoints.env.surfaces`); no new
  write op was added to the gateway for `/etc/environment` or `environment.d`.
- The Debian shell leg uses an injected `Host` (graph test); the CLI leg is the macOS host. The
  Debian `pkg.default` leg uses the documented `CODEX_DEFAULT_MANAGER=apt` override plus the seed
  catalogues.
- `pkg.default`, `pkg.search.<term>` and `pkg.nix.profile` resolve but are not in `pkg`'s children
  list (existing goldens pin the manager list under `pkg`); reach them by path.
- `pkg.nix.profile` runs `nix profile list --json`; without `nix` on PATH it answers
  `available: false` with the reason instead of failing.
- `provider` table: `providers.toml` is embedded at build time (`include_str!`); a malformed user
  file is ignored (the built-in table answers). Resolution is a `PATH` probe only — the layer is
  `prefer`, `fallback` or `native` (a `builtin:*` or last-fallback entry, `available: false`).
- `provider.<op>` facets: `status` carries the answering layer; there is no `@resolved` facet
  (the facet set is closed in `codex-proto`); `provider.<op>.argv|tool|tried` are the sub-cells.
- TUI (R24, the R17 UI parts) stays deferred to M5.5–M5.9 per D281.
