# ORD-133 — T133: `@layers` and the layer machinery — the closed vocabulary, the one pair table, `layers_of(node)`, and `shell.default@layers` / `env.PATH@layers`

status: queued for the development session · milestone: M2.5 · refs: M2.5-DoR D1/D6; spec §7.8
(C6 resolution layers and precedence: the six-layer vocabulary, the total order 0<2<3<4<5 with
`declaration` outside, `@value`/`@layer`/`@layers = [{layer, source, value, shadowed}]`, the
one pair table, "the table is a resolver capability"), §7.4 (`@layer`/`@layers` facets), §7.5
(`shell` domain), §13.x (`env.PATH`); `codex get <cell>@facet` already exists (get.rs)

## Goal
The layer machinery exists once, in `codex-graph`, and the shell domain uses it: `layers_of(node)`
returns the ordered `@layers` list; `@layer` names the winning layer; the pair table is data
(admin/vendor ↔ user); `codex get 'shell.default@layers' --json` and `codex get
'env.PATH@layers' --json` answer the §7.8 worked example on the host. No re-derivation in domain
code.

## Scope (allowed paths)
`crates/codex-graph/**` (a `layers.rs`: vocabulary + pair table + `layers_of`; shell/env resolver
hooks as needed), `crates/codex-cli/src/get.rs` only if the facet plumbing needs a small change
(prefer none — `@layers` is already a facet name in the request parser), `crates/codex-graph/tests/
layers.rs` (new), `crates/codex-cli/tests/get_cli.rs` (one or two cases), this order file, one line
in `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code.

## What to build

- **`codex-graph::layers`**:
  - `Layer` enum, closed: `OsDefault`, `Declaration`, `Package`, `Admin`, `User`, `Env`.
  - Precedence: total order `OsDefault(0) < Package(2) < Admin(3) < User(4) < Env(5)`; `Declaration`
    sits outside (it constrains, never supplies — a declaration entry in the list is marked so it
    is never the winner); helper `wins_over`.
  - **Pair table** (the §7.8 rule-5 rows, data, not code per domain): `/etc` ↔ `~/.config`
    (XDG `SYSTEM_CONFIG_DIRS` ↔ `CONFIG_HOME`), `/usr/share` ↔ `~/.local/share`, `/usr/share/man` ↔
    `~/.local/share/man`, `/Library/LaunchDaemons` ↔ `~/Library/LaunchAgents`, `/Library/Preferences`
    ↔ `~/Library/Preferences`, `/Library/Application Support` ↔ `~/Library/Application Support`,
    `/var/lib` ↔ `~/.local/state`, `/var/cache` ↔ `~/.cache`; a lookup `siblings(path)` (record
    how XDG env vars are honoured; `~` expanded; the table is a public const/fn).
  - `LayerEntry { layer, source, value, shadowed }` and `layers_of(node)` API: `@layers` =
    the ordered list (by precedence), `shadowed = true` for every entry beaten by a higher layer
    (a `declaration` entry is never `shadowed`? — define: declarations list `shadowed: false`;
    record); `@layer` = the winning layer's name; `@value` = the winner's value (rule: a single-
    valued key — last layer wins; a merge domain says so and marks `@desc_origin = "derived"` —
    this task does not invent merges).
- **Shell domain** (the §7.8 worked example): `shell.default` →
  - `os_default`: `/bin/zsh` on macOS (the OS default shell — take it from the host: macOS
    `dscl . -read /Users/$USER UserShell` for the *user* layer; os_default recorded as the
    platform's default, e.g. `/bin/zsh` on macOS, `/bin/bash` on Linux — record the source
    string); `declaration`: `/etc/shells` → the `shell.valid` list (`set shell.default =
    /bin/ksh` fails `E_NOT_ALLOWED` when absent — the enforcement exists in the write gate from
    M1; this task makes `shell.valid` and the layers carry it — a test may assert `@value`);
    `user`: the account shell (macOS `dscl`; Linux `getent passwd` — record); `env`: `$SHELL`
    when set. `shell.default@layer` = `user` (when `$SHELL` is unset in the test env; record the
    winning rule); `@layers` ordered with `shadowed` flags; `shell.valid@layers`/`@value` = the
    `/etc/shells` list.
  - `env.PATH` → layers: `os_default` (`/etc/paths` on macOS, `/etc/profile`-ish default on
    Linux — record), `admin` (`/etc/paths.d/*` on macOS), `package` (provider dirs that exist on
    the host — keep honest and minimal: record what is included), `user` (the fish config's
    `fish_add_path` lines and `set -gx PATH` items via `codex-formats`/the fish adapter, and
    `~/.local/bin` if present), `env` (the process `PATH`); the merged `@value` is the process
    `PATH` (the owner's rule for a merged key); `@layers` shows the per-layer entries with the
    source files.
- **CLI**: no new verb — `codex get 'shell.default@layers' --json`, `codex get
  'shell.default@layer'`, `codex get 'env.PATH@layers' --json` must work through the existing
  `get` facet path; `--json` shape `{cell, facets: {"@layers": [...]}}` as today (record the exact
  shape).
- **Tests** (`codex-graph/tests/layers.rs` + CLI): the vocabulary is closed (6 names, serde
  snake_case); precedence winner cases (env > user > admin > package > os_default; declaration
  never wins); pair table rows resolve; `shell.default@layers` on the host (or temp fixtures for
  `/etc/shells`-like source injection — design a `Host`-seam injection so the test is hermetic;
  record the seam); `shell.default@layer` = `user` (with `$SHELL` unset); `shell.valid` = the
  `/etc/shells` entries; `env.PATH@layers` has at least os_default/users/env entries with sources
  (hermetic injection of the fish config); `codex get 'shell.default@layers' --json` exit 0 and
  shape; a plain `codex get shell.default` still prints the winner.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (701 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (the Host seam used for hermetic sources, the shell/env layer sources on macOS and
Linux, the `@layers` JSON shape, `declaration` shadowed rule); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `33eeacb`? plus the M4 sign-off docs commit —
701 tests green; `codex-cli/src/get.rs` already parses `@facet` selectors; the graph has `facets()`;
CI runs ubuntu + macOS + docs.

## ACK
