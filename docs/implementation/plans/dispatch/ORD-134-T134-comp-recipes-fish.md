# ORD-134 — T134: component recipes and `comp.<name>` — the recipe as data, membership `@component`/`@component_src`, the fish component and its surfaces

status: queued for the development session · milestone: M2.5 · refs: M2.5-DoR D2/D6; spec §7.9
(C7 components: `comp.<name>` = binary, config layer stack, functions, completions, man, cache,
state, defaults, env, libs, siblings; `surface_kind`; membership from recipe → package file list →
convention → declared → observed, recorded as `@component` + `@component_src ∈ {recipe, package,
convention, declared}`; the recipe is TOML data, user-editable; "not an ownership claim"), §7.4
(`@component`, `@component_src`), §7.8 (config layers), §7.5 (`comp` domain row: `comp.fish.completions`,
`comp.fish.config@layers`); R36

## Goal
A component is a computed node from a recipe: `comp.fish` exists and reports the surfaces it has
on this machine, each with its `surface_kind` and its member paths marked `@component` with
`@component_src = "recipe"`; `comp.fish.config@layers` works through T133's layer machinery.

## Scope (allowed paths)
`crates/codex-graph/**` (a `comp.rs` or under `comp/`: recipe model + loader + builder; domain
registration), a shipped recipe data file (e.g. `crates/codex-graph/recipes/fish.toml`, embedded
via `include_str!`; or a `recipes/` dir in the crate — record), `crates/codex-graph/tests/
comp.rs` (new), `crates/codex-cli/tests/get_cli.rs` (one or two cases), this order file, one line
in `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code.

## What to build

- **Recipe model** (data, not code): TOML `[comp.<name>]` with `bins = [...]`,
  `config_dirs = [...]`, `functions = [...]`, `completions = [...]`, `cache = "…"`,
  `state = "…"`, `env = [...]`, `man = [...]` per §7.9 (extend as needed: `share_dirs`,
  `defaults`, `plist_bundle_id`), `{prefix}` / `~/` expansion (prefix from the brew/nix prefix on
  this host — record; missing prefix → skip with a reason). **User recipes** override/extend at
  `<config_root>/codex/comp/<name>.toml` (the same config root rule), recorded; **shipped**
  recipe for `fish` (embedded) + at least one more (`eza`? — optional, record).
- **Builder `comp_node(name)`**: computes `comp.<name>` from the recipe + the host:
  - for each surface: the path(s) that exist on the host, with `surface_kind` ∈ {`config`, `data`,
    `cache`, `state`, `history`, `completions`, `functions`, `man`, `plist`, `env`} — the surface
    node is `comp.<name>.<surface>` (e.g. `comp.fish.functions` → the existing directories/files);
    a surface with nothing present is omitted (or present with `exists = false` — record; the
    exit wording is "reports its six surfaces on this machine": record which six and why);
  - `comp.fish.config` = the layer stack of §7.8 (package defaults → `/etc/fish` →
    `~/.config/fish/config.fish`, `conf.d/` in fish's reading order) — via T133's `layers` API and
    the fish adapter's cell mapping (`comp.fish.config@layers` must work);
  - membership: every member node (the `bin.fish` candidate, the config cells under
    `config."~/.config/fish/config.fish"…`, the functions/completions files) carries `@component =
    [comp.fish]` (a list — a node may belong to more than one) and `@component_src = "recipe"`;
    convention-derived candidates (`~/.config/fish` by name) when a recipe lacks a surface are
    `@component_src = "convention"` (record if implemented);
  - `comp.<name>.env` from the recipe's `env` list (e.g. `FISH_CONFIG`), `comp.<name>.bins` from
    `bin.<name>` candidates in `PATH` order (as the graph already resolves `bin.*`).
- **CLI/graph**: `codex get comp.fish --json` (children summary), `codex get comp.fish.functions`
  (paths), `codex get 'comp.fish.config@layers' --json` (T133 layers), `codex tree comp.fish`
  — through the existing get/tree paths; no new verb.
- **Tests** (hermetic via the T133 Host seam where possible; temp HOME with a fixture fish config,
  functions dir, completions dir, cache dir):
  - the shipped `fish` recipe parses; a user recipe overrides/extends; a bad recipe is an error
    with the path;
  - `comp.fish` surfaces on this machine: the present directories are reported with their
    `surface_kind`; missing ones omitted/flagged per the recorded rule (the number of surfaces
    reported is recorded in `## RESULT`);
  - member nodes carry `@component`/`@component_src`;
  - `comp.fish.config@layers` returns the T133 layer list for the fish config;
  - `codex get comp.fish --json` exit 0, shape documented; `comp.fish.functions` lists the
    fixture functions; `comp.eza` (or the second recipe) computes;
  - nothing on disk is moved or written (read-only task).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (712 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (recipe file location, prefix rule, the six surfaces reported for fish on this host,
omission rule, user recipe path, convention membership yes/no, `codex get comp.fish` shape);
commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `26f008c` (T133) — 712 tests green;
`codex-graph::layers` + shell/env `@layers` exist; `codex-index` has the fish adapter cell
mapping; CI runs ubuntu + macOS + docs.

## ACK

T134 accepted for the development session (sequential, `main`): `crates/codex-graph/src/comp.rs`
(recipe model/loader/builder, `SurfaceKind`, `ComponentSource`, `MembershipIndex`, `CompResolver`,
`Recipes`, `user_recipe_dir`), `crates/codex-graph/recipes/{fish,eza}.toml` (embedded via
`include_str!`), `Host.prefix` + `Host::with_prefix`, `Graph::with_host` mounting `comp` and
annotating every domain's cells from the membership index, `crates/codex-graph/tests/comp.rs`
(new, 7 tests), `crates/codex-cli/tests/get_cli.rs` (+1 case), and the records. Read-only: no
files on disk are written or moved. No `unsafe`; no `unwrap`/`expect` in library code.

## RESULT

- **Recipe data files:** shipped `crates/codex-graph/recipes/fish.toml` and `eza.toml`, embedded
  with `include_str!("../recipes/fish.toml")` / `eza.toml` (origin recorded as
  `embedded:recipes/<name>.toml`). Recipe fields: `bins`, `config_dirs` (alias `config`),
  `functions`, `completions`, `cache`, `state`, `env`, `man`, `share_dirs`, `defaults`,
  `plist_bundle_id`, `data`, `history`; unknown fields are a `Parse` error carrying the recipe
  path. `fish.toml` declares `bins=["fish"]`, config `~/.config/fish`, `/etc/fish`,
  `{prefix}/etc/fish`, functions `~/.config/fish/functions` + `{prefix}/share/fish/functions`,
  completions `~/.config/fish/completions` + `{prefix}/share/fish/completions`, cache
  `~/.cache/fish`, state `~/.local/share/fish`, env `FISH_CONFIG`, man `man1/fish.1`. `eza.toml`
  declares `bins=["eza"]`, cache `~/.cache/eza`, man `man1/eza.1` and **no** config field, so the
  convention fallback is exercised when `~/.config/eza` exists.
- **User recipes:** loaded from `<config_home>/comp/<name>.toml`, where `config_home` follows the
  existing codex rule `CODEX_CONFIG_HOME` → `$XDG_CONFIG_HOME/codex` → `~/.config/codex`; when
  `CODEX_CONFIG_HOME` is set, `<CODEX_CONFIG_HOME>/codex/comp/<name>.toml` is also accepted. A
  user recipe with a shipped name **extends** lists (deduped, shipped first) and overrides
  scalars; a new name defines a new component (`comp.mytool` test). A bad/malformed recipe is
  `E_PARSE` with `payload.path` = the recipe file and the path in the message.
- **`{prefix}` rule:** `Host::process()` detects the first existing brew/nix prefix:
  `/opt/homebrew`, `/home/linuxbrew/.linuxbrew`, `/usr/local` (only when `Cellar`/`Homebrew`
  exists), `/nix/var/nix/profiles/default`; on this host it is `/opt/homebrew`. Hermetic tests
  inject it with `Host::with_prefix`. A missing prefix skips each `{prefix}` path with a reason
  (`missing prefix for ...`) and marks the component `@incomplete = true`; no fabricated prefix.
- **Six surfaces reported for `fish` on this host** (all `@component_src = "recipe"`): `cache`
  (`~/.cache/fish`, 1 path), `completions` (`~/.config/fish/completions`, 1 file), `config`
  (3 member paths: user `config.fish`, package `/opt/homebrew/etc/fish/config.fish` and
  `conf.d/nix.fish`), `functions` (`~/.config/fish/functions`, 3 files), `man`
  (`/opt/homebrew/share/man/man1/fish.1`), `state` (`~/.local/share/fish`). Why six: `env`
  requires `FISH_CONFIG` in the host environment and it is unset here; `data`, `defaults`,
  `history` and `plist` are not declared by the fish recipe. `bins` is reported separately as
  `comp.fish.bins` (`/opt/homebrew/bin/fish`, 1 candidate, PATH order, deduped). `comp.fish`
  carries `@incomplete = true` on this host because declared roots `/etc/fish` and
  `{prefix}/share/fish/{functions,completions}` are absent; `@coverage` lists `surface:source`.
- **Omission rule:** a surface with no existing path on the host is **omitted** (no
  `exists=false` nodes). Declared paths that are missing contribute no path, are recorded in the
  skipped reasons shown in `comp.<name>`'s `@desc`, and set `@incomplete = true` on the component
  root. `config` is omitted only when no config root/member exists; when present, all recipe
  config roots are represented in `@layers` even if their member list is empty (e.g. admin
  `/etc/fish` with `value: []`).
- **Config layers (`comp.fish.config`):** built through T133's `layers` API (`LayerEntry`,
  `layers_of`, `winning_entry`, `apply_layers`). Roots are classified into §7.8 layers:
  under `host.prefix` → `package`; `/etc`, `/usr`, `/Library`, `/var` → `admin`; under
  `host.home`/absolute XDG dirs → `user`. Fish reading order: `config.fish` first, then
  `conf.d/*.fish` sorted. On this host `@layer = "user"` and `@layers` is ordered `package`
  (source `/opt/homebrew/etc/fish`, shadowed true), `admin` (source `/etc/fish`, value `[]`,
  shadowed true), `user` (source `~/.config/fish`, value `[config.fish]`, shadowed false);
  `@value` is the winner's list. No env layer is invented for config.
- **Membership:** **yes**, convention membership is implemented: when `config_dirs` is empty, the
  builder checks `~/.config/<name>` by convention (`eza` test) and marks the surface/member
  `@component_src = "convention"`; cache/state also fall back to `~/.cache/<name>` /
  `~/.local/share/<name>` (or `~/.local/state/<name>`) when their recipe field is absent.
  Functions/completions have no convention fallback (recorded). Recipe membership sets
  `@component = ["comp.<name>"]` (a list; multiple memberships merge) and
  `@component_src = "recipe"` on `comp.<name>`, surfaces, members, `bin.<name>`, and the candidate
  file paths. The shared `MembershipIndex` is used by `CompResolver` and by `Graph::resolve` /
  `Graph::facets` / `Graph::children`, so `bin.fish`, `fs` cells whose path is a member, and
  config cells (keyed by config path or under a config root, e.g.
  `config."~/.config/fish/config.fish".EDITOR` via a test resolver) get annotated even when the
  owning domain is not the comp domain.
- **`surface_kind` carrier:** `codex-proto`'s closed facet set has no `@surface_kind` facet and
  this order's scope excludes `codex-proto`, so `surface_kind` is explicit in the `comp.<name>`
  value summary (`surface_kind`) and in each surface's `@desc`; the surface cell's `@ext` facet
  carries the same `surface_kind` string (`comp.fish.functions@ext` → `"functions"`), recorded as
  the carrier. `Facet::Ext` is used rather than inventing an unregistered facet.
- **`codex get comp.fish --json` shape:** standard `codex get --json` object
  `{cell, epoch, facets, kind, type, value}`; `kind = "directory"`, `type = "Map"`;
  `facets.value` (and `value`) is the summary map in sorted surface order:
  `bins: {paths: [Path], count}` plus each present surface `{surface_kind, paths: [Path], count,
  source}`; `comp.fish@incomplete`, `@coverage`, `@component`, `@component_src` work as explicit
  facets (default `codex get comp.fish --json` only includes the default requested facets, so
  explicit `@component`/`@component_src` are used in the CLI case). Surface cells
  (`comp.fish.functions`, `comp.fish.completions`, `comp.fish.config`, ...) are `List[Path]`
  (or `List[Str]` for `env`); member cells `comp.fish.<surface>.<key>` are `Path` cells.
  `codex get comp.fish.functions` prints the member paths; `comp.fish.config@layers` returns the
  T133 array; `codex tree comp.fish` lists `bins` and the present surfaces; no new verb.
- **Verification:** `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets --
  -D warnings` clean; `cargo test --workspace` **720 passed / 0 failed** (712 prior + 7
  `codex-graph` comp integration tests + 1 `codex-cli` case); no `unsafe`; no literal
  secret-shaped strings; docs rebuilt and checked (known `Q01` baseline only). Commit on `main`
  with conventional message; push to `origin main` attempted (unattended remote-write guard may
  block; reported separately if so).
