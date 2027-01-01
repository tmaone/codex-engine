# The codex home — results (T203, ORD-199)

Date: 2027-01-01 · Order: ORD-199 · Record: D347 · Exit: `tests/CODEX-HOME-EXIT.md` ·
Spec: §6.3 (rewritten by D346).

## What landed

**One resolver** — `crates/codex-proto/src/home.rs`, the only place that knows where codex state
lives:

- **Root**: `CODEX_HOME` → `$HOME/.codex`. `Home { root, source }` (`Env("CODEX_HOME")` |
  `Default`); the root is created `0700` (`ensure_root`, `ROOT_MODE = 0o700`).
- **Subtrees (`Dir`, §6.3 table)**: `agents`, `fn`, `prompts`, `routines`, `domains`, `profiles`,
  `seeds`, `models`, `embeddings`, `index`, `graph`, `claims`, `captures`, `shares`, `state`,
  `cache`, `logs`, plus the netnode's own `net` namespace (kept: the netnode already lived at
  `~/.codex/net`). Root files: `config.toml`, `workspace.toml`, `init.codex`, `workspace.codex`,
  `providers.toml`. **Retention** per subtree: `Authored` (agents, fn, prompts, routines,
  domains, profiles) · `Rebuildable` (seeds, index) · `Expensive` (models, embeddings, never
  pruned) · `Irreplaceable` (graph, claims, captures, shares, state, net) · `Prunable` (cache,
  logs).
- **Legacy window** (deprecation): the old per-kind variables are still honoured — `CODEX_STATE_DIR`
  (the alias, "state/"), `CODEX_CONFIG_HOME` (root), `CODEX_CACHE_DIR` (cache root), and the
  `XDG_*` variables — each flagged with a one-time warning naming `codex home migrate`. Without
  any override, a **legacy tree is read only where the new path is absent** (`Source::LegacyTree`,
  warned once); `codex_proto::home::resolve_kind` is the whole rule:
  `CODEX_HOME` → `<home>/…`; else legacy variable → its directory; else `~/.codex/…` (or the legacy
  tree when the new path does not exist yet).
- **Runtime directory** (the exception of §6.3): `$XDG_RUNTIME_DIR/codex` → `$TMPDIR/codex` →
  `/run/codex` (Linux) · `/var/run/codex` (macOS) → `<home>/state/run`; `/tmp` and `/private/tmp`
  are rejected (`runtime_dir_acceptable`), every candidate is checked against `sun_path`
  (`check_sun_path`: 103 usable bytes macOS, 107 Linux), `0700` on creation.
- **Prune set**: `cache/` + `logs/`; `--deep` adds `index/`. Never `models/`, `embeddings/` or an
  irreplaceable tree (`prune_set` is the single list).

**`codex home` verbs** (`crates/codex-cli/src/home_cmd.rs`, `HomeCommand` in `cli.rs`, help in
`help.rs`; the existing `attach|status|detach` keep their place):

| verb | behaviour |
|---|---|
| `codex home path [--json]` | prints the root (created `0700`); JSON: `root`, `source`, `mode`, `config_root(_source)`, `state_root(_source)` (the legacy alias and tree sources are reported) |
| `codex home size [--json]` | per-subtree bytes/files with the retention class, root files, totals |
| `codex home prune [--deep] [--dry-run] [--json]` | removes `cache/`, `logs/` (+ `index/` with `--deep`); reports bytes freed; `--dry-run` measures only |
| `codex home migrate [--prune] [--json]` | copies the legacy trees in, **BLAKE3-verifies every copied file**, leaves the old tree; `--prune` removes the legacy trees only when every file verified and there is no conflict |

**Migration mapping** (legacy XDG → home): `~/.config/codex/**` → `<home>/**` (root files,
agents, fn, comp, …) · `~/.local/state/codex/**` → `<home>/state/**`, its `logs/` → `<home>/logs`
· `~/.cache/codex/index/**` → `<home>/index/**`, the rest of the cache root → `<home>/cache/**` ·
macOS `~/Library/Caches/codex` → the same (index → `index/`, rest → `cache/`) ·
`~/.local/share/codex/**` → `<home>/shares/**`. An existing different file is a **conflict**: never
overwritten, the run fails (`ok:false`, exit 1), nothing is pruned. Identical files count as
`already_present`. `--prune` never touches a path that is or contains the home root.

**Readers moved to the home** (every default path; legacy aliases still resolve until the
deprecation window closes):

| crate | resolver(s) | new default |
|---|---|---|
| codex-cli | `config_cmd::config_root`, `write::env_surface_root`, `run::state_root`, `repl_cmd::home_root` (history), `audit_cmd::{config_root,state_root}`, `session_cmd::session_root`, `service_cmd::{resolve_state_dir,resolve_socket}`, `fn_cmd` | config root `<home>` · state `<home>/state` · sessions `<home>/state/sessions` · history `<home>/state/history.codex` · socket from the runtime rule |
| codex-index | `IndexLayout::from_env` | cache root `<home>` → index `<home>/index` (semantic sidecar under `index/`) |
| codex-models | `root::{state_root,config_root,codex_home,default_root}`, `dir::candidate_roots` | models `<home>/models` |
| codex-graph | `session::SessionResolver::from_env` + `session_root_from`, `provider::config_path`, `comp::codex_config_home`, `switches::cache_root_for_host` | `<home>/state/sessions`, `<home>/providers.toml`, `<home>/comp/`, switch cache at `<home>` |
| codex-jobs | `config_home` | `<home>` |
| codex-daemon | `engine::{config_root, audit_state_root}` | `<home>`, `<home>/state` |
| codex-netnode | `state::default_state_dir` | the legacy state alias if set, else the home root (`<home>/net/**`) |
| codex-client | `state::{config_root, resolve_state_root, resolve_socket_path, DaemonLog::open}` | root, `<home>/state`, runtime rule, `<home>/logs/daemon.log` |
| codex-write | `StateDir::discover` | `<home>/state` |
| codex-lang | `fn_store::config_home_from_env` | `<home>` |
| codex-intent | `engine::IntentStore::from_env`, `lease::arbiter_socket_path` | `<home>/state/intents`, runtime rule |
| codex-mcp | `session::Session::from_env` + `state_root()`, `agents::config_root_from_env` | `<home>`, `<home>/state` |
| codex-pkg | `store::cache_root_from_env` | `<home>` (cache root) |
| codex-toolchain (codex-dev follows) | `ToolchainStore::from_env` | `<home>/state/toolchain` (`dev/` beside it) |
| codex-workspace | `config::config_root` (via codex-client), `app` plan view | `<home>` |

## Decisions taken while implementing

1. **`CODEX_STATE_DIR` stays the state root** (its old meaning), i.e. the alias of the *state*
   subtree rather than of the whole home. `CODEX_HOME=/x` moves everything; `CODEX_STATE_DIR=/s`
   keeps an existing install's state where it is. Recorded in D347.
2. **Legacy env overrides are honoured** through the deprecation window (`CODEX_CONFIG_HOME`,
   `CODEX_STATE_DIR`, `CODEX_CACHE_DIR`, `XDG_*`) — an explicit override is not a default; the
   *defaults* moved. Each legacy use prints a one-time warning naming `codex home migrate`.
3. **Netnode layout**: the netnode keeps its `net/` namespace (`node.json`, `roster.json`,
   `aliases.json`, `shares/`, …) under its state dir — with the default home this is
   `<home>/net/**` as it was before; share manifests stay `net/shares` (not top-level `shares/`,
   which is the migration target for the legacy data root).
4. **Logs follow the state root**: `DaemonLog::open(state_root)` writes `<home>/logs/daemon.log`
   when the state root is the home's own `state/` (and `<state root>/logs` for an aliased legacy
   state root).
5. **Out-of-scope crates touched** (resolver lines only): `codex-client`, `codex-write`,
   `codex-lang`, `codex-intent`, `codex-mcp`, `codex-pkg`, `codex-toolchain`, `codex-workspace`.
   Acceptance 1 ("no `~/.config/codex`, `~/.local/state/codex`, `~/.local/share/codex`,
   `~/Library/Caches/codex` default remains") cannot hold while those crates keep their inline XDG
   defaults, so each got a one-call change to the shared resolver; no other behaviour changed.
6. **`deps` housekeeping**: `codex-models` gained `codex-proto` (the shared resolver);
   `codex-jobs` and `codex-cron` dropped the now-unused `dirs`; `codex-cli` promoted `blake3` to a
   regular dependency (migrate verification).

## Not done / carried

- `codex-graph/src/layers.rs` (the XDG source-layer table: `config_home`, `data_home`,
  `state_home`, `cache_home` layers) is unchanged — it is the graph's overlay-source discovery, a
  separate mechanism from the state roots; recorded as carried.
- The mountd/vfs runtime directory for volume sockets (`codex-vfs::control::runtime_dir(state_dir)`)
  is unchanged; the daemon and arbiter sockets now follow the §6.3 runtime rule.
- `codex-mcp::Session::for_home` (the isolated test constructor) keeps its own legacy subpaths;
  `Session::from_env` (the real process) uses the home.
- A real user with both a legacy tree and a fresh `~/.codex` must run `codex home migrate`; the
  compat read (`Source::LegacyTree`) covers a legacy-only install until then.
