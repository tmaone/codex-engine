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

T133 `@layers` and the layer machinery delivered on `main` (2026-12-30):
`crates/codex-graph/src/layers.rs` (closed `Layer` vocabulary with serde snake_case, precedence
`os_default(0) < package(2) < admin(3) < user(4) < env(5)`, `Declaration` outside and never
winning, `wins_over`, `LayerEntry`, `layers_of` ordered/shadowed, `PAIR_TABLE`, `siblings` /
`siblings_with`, `PairEnv`), `host.rs` (`Host` seam + `Host::process`), `shell.rs`
(`shell.default`, `shell.os_default`, `shell.valid`), `env.rs` PATH `@layers`, `graph.rs`
(`Graph::with_host`, `PROVIDED_DOMAINS = env fs bin shell`), `crates/codex-graph/tests/layers.rs`,
`crates/codex-cli/tests/get_cli.rs`, `Cargo.toml` (`codex-formats` + `serde` in `codex-graph`),
`docs/implementation/plans/NEXT-STEPS.md` one line. No `get.rs` change needed; no `unsafe`; no
literal secret-shaped strings. `cargo test --workspace` **712 passed / 0 failed** (701 prior +
11 new: 3 unit + 6 graph integration + 2 CLI); fmt/clippy clean; docs build in sync, `check.py`
exits 1 only on the pre-existing `Q01` baseline (`records 820`). Commit: `feat(graph): add §7.8
layer machinery and shell/env @layers (T133)`.

## RESULT

**Host seam.** `codex_graph::host::Host` is the single injection point: public fields
`platform` (`Platform::MacOs`/`Linux`), `home`, `env` map, `login_shells` + `shells_source`,
`os_default_shell`, `account_shell` (`AccountShell::Known { value, source }`, `Absent`, or
`QueryHost`), `os_default_path`, `admin_paths`, `package_paths`, `fish_config`; built with
`Host::new(platform, home)` + `with_*` builders for hermetic tests, or `Host::process()` for the
real machine. `Host::process()` snapshots env/HOME, `/etc/shells`, `/etc/paths` (macOS) or the
Linux default list, `/etc/paths.d/*` (macOS), existing provider dirs, and the fish config path,
but leaves the account-shell subprocess as `AccountShell::QueryHost`; `ShellResolver` resolves
that once with `query_account_shell` (`/usr/bin/dscl . -read /Users/<user> UserShell` macOS;
`/usr/bin/getent passwd <user>` Linux; user from `USER`/`LOGNAME` or `/usr/bin/id -un`), cached
in a `OnceLock` so `codex get env.PATH` never spawns it. `Graph::with_host(host)` mounts
`EnvResolver::from_host`, `FsResolver::new(home)`, `BinResolver::from_path_var(PATH)`,
`ShellResolver::new(host)` and absent the remaining domains; `Graph::host()` is
`with_host(Host::process())`.

**Shell sources.** `shell.default` layers: `os_default` source `"OS default setting"`, value
Path `/bin/zsh` (macOS) / `/bin/bash` (Linux); `declaration` source `/etc/shells` (the
`shell.valid` allowed list as a declaration entry, `shadowed` always false, never supplies a
winner); `user` source `dscl . -read /Users/<user> UserShell` (macOS) or `getent passwd <user>`
(Linux) with the account shell; `env` source `"$SHELL"` when set. Winning rule is §7.8
precedence: `$SHELL` set → `env` wins; `$SHELL` unset → `user` wins over `os_default`;
`declaration` never wins over a supplying layer. `shell.os_default` has one `os_default` layer;
`shell.valid` is the `/etc/shells` `List[Path]` with a lone `declaration` layer (and
`@allowed`); `shell.default` also carries `@allowed`. Values are `DataValue::Path` /
`List[Path]` (JSON `$path` tag).

**env.PATH sources.** `os_default`: macOS source `/etc/paths` (lines read, comments/blanks
skipped); Linux source `"Linux default PATH"` with the standard list
`[/usr/local/sbin, /usr/local/bin, /usr/sbin, /usr/bin, /sbin, /bin]`. `package`: only provider
directories that exist on the host — `/opt/homebrew/bin` (Homebrew macOS arm64),
`/home/linuxbrew/.linuxbrew/bin` (Homebrew Linux), `/nix/var/nix/profiles/default/bin` (Nix
default profile), `/opt/local/bin` (MacPorts) — each source `package provider <label>: <dir>`.
`admin`: macOS `/etc/paths.d/*` files (one entry per non-empty file, source = file path); none
on Linux. `user`: the fish config (`$XDG_CONFIG_HOME/fish/config.fish` when absolute, else
`$HOME/.config/fish/config.fish`) parsed with `codex-formats::FishAdapter`; its effective `PATH`
value view (`fish_add_path`/`set -gx PATH` in file order) is converted to `List[Path]` with `~`
expanded, then `~/.local/bin` is appended when that directory exists; source = config path (or
`~/.local/bin` when no config exists). `env`: the daemon `PATH`, source `daemon`. `@value` is
the process `PATH` (the merged owner's rule), `@layer = "env"`, `@desc_origin = "derived"`.
Layer order in `@layers` is table/preference order: `os_default`, `declaration` (when present),
`package`, `admin`, `user`, `env`.

**Pair table.** `PAIR_TABLE` is the eight §7.8 rows as data (`/etc`↔`~/.config`,
`/usr/share`↔`~/.local/share`, `/usr/share/man`↔`~/.local/share/man`,
`/Library/LaunchDaemons`↔`~/Library/LaunchAgents`, `/Library/Preferences`↔`~/Library/Preferences`,
`/Library/Application Support`↔`~/Library/Application Support`, `/var/lib`↔`~/.local/state`,
`/var/cache`↔`~/.cache`). `siblings(path)` (and hermetic `siblings_with(path, &PairEnv)`) returns
the counterpart in either direction; `~` expands from `HOME`; the XDG user roots come from
`XDG_CONFIG_HOME`, `XDG_DATA_HOME` (with the `man` suffix for the man row), `XDG_STATE_HOME` and
`XDG_CACHE_HOME` only when absolute; the `/etc` row's admin side comes from
`SYSTEM_CONFIG_DIRS` (falling back to `XDG_CONFIG_DIRS`, else `/etc`) — when set it replaces
`/etc` as that row's admin base.

**`@layers` JSON shape.** Facet keys remain the existing CLI bare names (not `@`-prefixed):
`codex get 'shell.default@layers' --json` emits
`{"cell":"shell.default","epoch":0,"facets":{"layers":[{"layer":"os_default","source":"OS default setting","value":{"$path":"/bin/zsh"},"shadowed":true},…]},"kind":"shell","type":"Path","value":{"$path":"/opt/homebrew/bin/fish"}}`.
Each layer entry is `{layer, source, value, shadowed}` in that key order; `codex get
'shell.default@layer' --json` → `{"cell":"shell.default","epoch":0,"facets":{"layer":"user"},…}`;
`codex get 'env.PATH@layers' --json` otherwise has the same shape with `facets.layers`. Plain
`codex get shell.default` prints the winning path.

**Shadowed rule.** A `declaration` entry is always `shadowed: false`; every supplying entry
except the winning entry is `shadowed: true` (for one entry per layer, all lower layers are
true and the winner false). `layers_of` stable-sorts by `Layer::table_order` (`os_default`,
`declaration`, `package`, `admin`, `user`, `env`), picks the last entry of the highest
supplying layer; a declaration-only node (e.g. `shell.valid`) names `declaration` as its layer
without ever beating a supplying layer.

**Files/verification.** `crates/codex-graph/src/{layers,host,shell}.rs`, `env.rs`, `graph.rs`,
`lib.rs`, `Cargo.toml`; `crates/codex-graph/tests/layers.rs` (vocabulary closed/serde, precedence
and declaration, 8-row pair table with XDG/SYSTEM_CONFIG_DIRS, hermetic shell and env.PATH),
`crates/codex-graph/tests/host.rs` (`PROVIDED_DOMAINS` update); `crates/codex-cli/tests/get_cli.rs`
(2 CLI cases). `cargo fmt --check` + `cargo clippy --workspace --all-targets -- -D warnings`
clean; `cargo test --workspace` **712 passed / 0 failed**; docs build `records 820` in sync;
`check.py` only the pre-existing `Q01`; no `unsafe`, no secret literals; `get.rs` untouched.
