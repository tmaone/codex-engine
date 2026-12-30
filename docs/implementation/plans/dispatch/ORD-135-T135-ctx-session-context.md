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
