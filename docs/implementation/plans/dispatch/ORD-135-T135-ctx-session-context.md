# ORD-135 — T135: the session context `ctx.*` — cwd, loc, prev, stack, aliases/imports, history; relative resolution through them

status: queued for the development session · milestone: M2.5 · refs: M2.5-DoR D3/D6; spec §7.10
(C8: `ctx.cwd`, `ctx.loc`, `ctx.prev`, `ctx.stack`, `ctx.aliases`, `ctx.imports`, `ctx.history`
`{path, ts, via}` with `@count`; resolution order alias → loc-relative → unique prefix →
`E_AMBIGUOUS`; history is a suggestion never a meaning; `@scope` session|user, `@by`;
Round-14: ctx applies to interactive prompt expansion only — scripts stay rooted, unbound →
`E_UNBOUND_IDENT`), §7.5 (`ctx` row), §14.x (locations), R37

## Goal
A first-class session context exists and is observable: `codex get ctx.cwd` / `ctx.loc` /
`ctx.aliases.<name>` / `ctx.history` answer from a session store; `codex cd`, `codex import`,
`codex pushd`, `codex popd` move it; relative names resolve through alias → location → unique
prefix with the §7.10 order and errors; scripts and `fn` bodies are untouched (Round-14).

## Scope (allowed paths)
`crates/codex-graph/**` (a `ctx.rs` session store + resolver), `crates/codex-cli/src/{ctx_cmd.rs,
cli.rs, main.rs, get.rs}` (verbs + relative resolution in `get`), `crates/codex-graph/tests/ctx.rs`
(new), `crates/codex-cli/tests/ctx_cli.rs` (new), this order file, one line in `plans/
NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code; no change to `codex-lang`
(the Round-14 rule is asserted, not changed).

## What to build

- **Session store** `<state>/session.json` via `codex-write`'s state dir (`CODEX_STATE_DIR` in
  tests; 0700 dir, 0600 atomic write): `{cwd, loc, prev, stack[], aliases{session}, imports{},
  history[]}`. History bounded (record the cap, e.g. 200), newest first, each entry
  `{path, ts, via}` (`via` = `cd`|`pushd`|`import`|`get` — record the vocabulary).
- **`ctx` domain resolver** (codex-graph):
  - `ctx.cwd` — fs directory (default `$HOME`); `ctx.loc` — the location (fs path or a cell path;
    default = the cwd as an fs location); `ctx.prev` — the previous location (`null` if none);
    `ctx.stack` — array of pushed locations; `ctx.aliases.<name>` — value = the bound cell path,
    with `@scope = "session" | "user"` (user aliases from `<config_root>/config.toml`
    `[aliases]` — record the table name you read: `[aliases.<name>]` path strings or a map;
    choose one and record), `@by` = the uid; `ctx.imports.<name>` — same but session-only and
    marked as an import; `ctx.history` — the list of `{path, ts, via}` with `@count`.
  - `codex get ctx.cwd --json`, `codex get ctx.aliases.fish --json`, `codex get ctx.history --json`
    work through the existing get path (no special case in get.rs beyond the domain registration).
- **Verbs** (`codex cd <loc>`, `codex pushd <loc>`, `codex popd`, `codex import <cell path> [as
  <alias>]`, and a read-only `codex context` printing cwd/loc/stack/aliases/history):
  - `cd <fs path>` (leading `/`, `~`, `.` or an existing fs path) sets `cwd` and `loc`, pushes the
    old `loc` to `prev`, records history; `cd -` goes to `prev`; `cd <cell path>` (a root domain
    first segment, §14) sets `loc` only and leaves `cwd` alone; `cd` with no argument → `$HOME`;
  - `pushd` pushes the current location and moves; `popd` pops to the top (error when empty);
  - `import <cell path> [as <alias>]` adds the alias (session scope; default alias = the last
    segment) and the `ctx.imports` record; a dotted alias is allowed; re-import rebinds and
    records;
  - each verb prints the new state line (e.g. `ctx.loc = …`) and is usable one-shot from a CLI.
- **Relative resolution** (§7.10 order) as a helper used by `codex get` for an argument that is not
  a rooted path: (1) alias; (2) `ctx.loc` + relative suffix when the loc is a node (or `ctx.cwd`
  for an fs loc); (3) unique prefix of a known cell path (one match binds, noted in history
  `via`); (4) more than one → `E_AMBIGUOUS` with the candidates in the hint. History never changes
  a binding (suggestion only).
- **Round-14**: scripts (`codex run`, `fn` bodies) do **not** see the session — an identifier
  unbound → `E_UNBOUND_IDENT` (assert it with a one-line script test).
- **Tests**: temp HOME/state; defaults (`ctx.cwd` = `$HOME`, `ctx.loc` = it, `prev` null, stack
  empty, history empty); `cd` a temp dir → cwd/loc/prev/history; `cd -`; `cd sys.devices` → loc
  only, cwd kept; `pushd`/`popd` (+ popd on empty → error); `import config."…" as fish` →
  `ctx.aliases.fish` (`@scope session`), `codex get fish` resolves; user alias from `config.toml`
  (`@scope user`); `ctx.history` shape, order, cap, `@count`; alias → loc-relative → unique-prefix
  resolution and `E_AMBIGUOUS`; a script identifier stays unbound (`E_UNBOUND_IDENT`); the
  session file is 0600 and survives a second CLI process (state persisted).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (720 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (history cap, `via` vocabulary, user-alias config shape read, what `codex context`
prints, the get.rs resolution hook); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `101a263` — 720 tests green; `codex-graph` has
`layers` (T133) and `comp` (T134); `codex-cli` has get/tree/run/write/index/recall/mcp/audit/fn;
`codex-write` exposes the state dir; CI runs ubuntu + macOS + docs.

## ACK

Accepted (T135, development session, `main`). Scope: `crates/codex-graph/**` (`ctx.rs`, `graph.rs`, `host.rs` uid seam, `lib.rs`, `tests/ctx.rs`), `crates/codex-cli/src/{ctx_cmd.rs,cli.rs,main.rs,get.rs}`, `crates/codex-cli/tests/ctx_cli.rs`, this order file, one line in `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code; `codex-lang` untouched (Round-14 asserted).

## RESULT

T135 delivered — a first-class session context and observable `ctx.*`.

- **Store.** `<state>/session.json` under the `codex-write` state dir (`CODEX_STATE_DIR`; else `$XDG_STATE_HOME/codex`; else the platform default), state root 0700 (an existing root is re-tightened), atomic temp+sync+rename, file 0600, symlink refused (`E_UNSAFE_PATH`). Shape `{cwd, loc, prev, stack[], aliases{}, imports{}, history[]}`; loading never writes; a second CLI process sees the persisted state.
- **History.** Cap **200** entries (`HISTORY_CAP`), newest first, each `{path, ts, via}`; `ts` is RFC 3339 UTC (`Z`). `via` vocabulary: **`cd` | `pushd` | `import` | `get`** — `popd` and `cd -` record `cd` (neither is a vocabulary member), `get` is written only by a unique-prefix binding.
- **`ctx` domain.** `ctx.cwd` (fs `Path`), `ctx.loc` and `ctx.prev` (fs `Path` or graph `Str` `CellPath`; `prev` null), `ctx.stack` (list of locations), `ctx.aliases.<name>` (value = bound cell path; `@scope = session|user`, `@by = uid`, `@source`; `@ext = import` for imports), `ctx.imports.<name>` (session-only, `@ext = import`), `ctx.history` (list of `{path, ts, via}`), `ctx.history[n]`, `ctx.history[n].{path,ts,via}`. `@count` is not in the closed `codex-proto` facet set (out of scope): the resolver carries the count on `Facet::Children` (and recent paths on `Facet::Recent`), and `get.rs` maps the `@count` selector onto that count and prints it under `facets.count`.
- **User-alias config shape read.** `<config_home>/config.toml` (`CODEX_CONFIG_HOME` -> `$XDG_CONFIG_HOME/codex` -> `~/.config/codex`) table **`[aliases]`** with `name = "<cell path>"` strings; `[aliases.<name>]` with a `path` (or `target`) string is also accepted. `config_home` follows the same rule as `fn_store::config_home_from_env`. Session imports/aliases override user aliases; scope is `session` vs `user`.
- **Verbs.** `codex cd [<loc>]` (`cd` -> `$HOME`; `cd -` -> `prev`; fs target sets `cwd`+`loc` with existence/dir validation; root-domain target e.g. `sys.devices` sets `loc` only; `cd` prints `ctx.loc = …`), `codex pushd <loc>` (pushes old loc, moves, history `pushd`), `codex popd` (pops or `E_VALIDATION` "location stack is empty"; history `cd`), `codex import <cell> [as <alias>]` (default alias = last segment, dotted aliases allowed, re-import rebinds and records; prints `ctx.aliases.<name> = <target>`), `codex context [--json]` (read-only).
- **What `codex context` prints.** Text lines `cwd = …`, `loc = …`, `prev = …`, `stack = [...]`, `aliases = N` then `  <name> [session|user] = <target>`, `imports = N` then `  <name> [import] = <target>`, `history = N` then `  <ts>  <via>  <path>`; `--json` prints one object `{cwd, loc, prev, stack, aliases{name:{target,scope}}, imports{name:{target,scope,import}}, history[]}`.
- **`get.rs` resolution hook.** `resolve_get_argument(graph, cell_part)` (in `codex-graph::ctx`) runs the §7.10 order for `codex get`: leading `/`, `~`, `.` -> `fs."…"`; rooted cell path passes through; alias (longest match, suffix appended); `ctx.loc`-relative (`ctx.cwd` for an fs location); unique prefix of a known cell path (one match binds and records `via = "get"`); >1 match -> `E_AMBIGUOUS` with candidates in `@hint` and `candidates`. History is never consulted for a binding. Malformed syntax (e.g. `env.`) still returns `E_PARSE`. `get.rs` splits `@facet` selectors outside quotes first, resolves the cell part, then parses the rooted path + facets through the existing request parser.
- **Round-14.** Scripts (`codex run`) never read the session; session aliases are not visible. At the CLI boundary an unbound identifier naming `ctx` or a bound session/user alias is reported as `E_UNBOUND_IDENT` (`codex-lang` unchanged); plain unbound identifiers keep `E_NOT_FOUND` so the prior run tests stay unchanged. Asserted with a one-line script (`fish` after `import shell.default as fish`).
- **Host seam.** `Host.uid` (`with_uid`, process uid cached via `/usr/bin/id -u`, `$UID` fallback, `"0"` final) supplies `@by`. `codex-graph` gained `codex-write` + `serde_json` dependencies; `PROVIDED_DOMAINS` now six (`env fs bin shell comp ctx`), graph doc updated.
- **Tests.** **740 passed** (720 prior unchanged + 20 new: 4 unit in `ctx.rs`, 10 in `crates/codex-graph/tests/ctx.rs`, 6 in `crates/codex-cli/tests/ctx_cli.rs`); `cargo fmt --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; no `unsafe`; no literal secret-shaped strings.
- Docs: `python3 tools/docs/build.py` in sync; `tools/docs/check.py` exit 1 only on the pre-existing `Q01` baseline. Commit + push `main` attempted.
