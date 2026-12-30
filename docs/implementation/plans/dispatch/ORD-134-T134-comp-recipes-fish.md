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
