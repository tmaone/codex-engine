# ORD-113 — T113: graph-mounted functions — `fn.user.*` nodes, `export fn`, the registry, `codex fn list`

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D4; spec §8.13
(graph-mounted functions, v3.4 R-LANG-8), §8.5 (export fn path rule), §8.10 (resolution tier),
§8.12; ORD-112 RESULT (evaluator, `EvalErrorCode`, postfix-call placeholders)

## Goal
The language's extension mechanism: `fn a.b(...) { … }` defines onto a path, `export fn` writes
`~/.config/codex/fn/<path>.codex`, the registry loads and resolves mounted calls (`files.markdowns(x)`
and the unambiguous `fn.files.markdowns(x)`), each definition yields a **`fn.user.*` node record**
(`@desc`, `@switches`, `@source`, `@kind = "routine"`, an embedding text for recall), and
`codex fn list` shows the registry. No builtins (T114), no `set`/writes (T116), no graph store yet
(M2 — the node is a typed record + JSON, inserted into the graph later).

## Scope (allowed paths)
`crates/codex-lang/**`, `crates/codex-cli/src/{main,cli,fn_cmd}.rs` (new `fn` subcommand),
`crates/codex-cli/tests/fn_cli.rs`, this order file, one line in `plans/NEXT-STEPS.md`.

## What to build

- **Front end**: accept a dotted name in `fn` definitions (`fn files.markdowns(...)`, any depth;
  `export fn net.listening_by_proc(...)`), per §8.13/§8.5; the plain `fn name` stays. Dotted-name
  definitions do not bind a plain identifier `files` (record how the name is stored: a `FnPath`
  `Vec<String>`); a definition mounted inside itself (`fn a.b` whose path prefix equals its own
  path) is a static error (`E_VALIDATION`).
- **Registry** (`fn_store.rs` in `codex-lang`): root resolution `CODEX_CONFIG_HOME` →
  `$XDG_CONFIG_HOME/codex` → `~/.config/codex` (a `fn_root(config_home)` function; record); a
  mounted function's file is `<root>/fn/<path>.codex` with the mount path as directories (§8.13);
  `export fn` writes the canonical source of the definition (the writer's canonical form) with an
  atomic temp+rename, creating parent dirs (0700/0600), and a leading comment `# @desc: …` taken
  from a doc comment directly above the `fn` when present (decide the syntax — `#: …` or `## …`
  — and record); re-export of the same path replaces the file; the built-in namespace is never
  written (a mount named `fs`, `pkg`, `config`, `env`, `shell`, `proc`, `net`, `sys`, `graph`,
  `recall` … is refused with `E_VALIDATION` naming the reserved root — record the list).
  Load: scan `<root>/fn/**/*.codex`, parse each, a file that fails to parse is **skipped with a
  diagnostic** (collected into the load result; never a crash, never aborts the program), a
  duplicate path is the later file by sorted path order (record).
- **Call resolution** (§8.10 tier 2/3): for a call whose callee is a path chain `a.b.c(...)` —
  first the lexical scope / Map-field closure (T112 behaviour wins when a value exists), then a
  registered mounted function `fn.a.b.c`, then `E_NOT_FOUND` naming the full path; the explicit
  `fn.a.b.c(...)` form always addresses the registry (the unambiguous spelling); a mounted
  function sees no ambient authority (its body is a normal closure with the caller's scope chain
  for reads only — record how you isolate writes; `set` arrives in T116). Recursion depth and
  budgets apply to mounted calls like any call.
- **Node record** (`FnNode` struct in `codex-lang`, serde-serialisable if `codex-proto`/graph
  nodes already use serde — check; otherwise a `to_json()` hand-writer): id `fn.user.<dotted path>`
  (record the exact id form), `@desc` (from the doc comment or empty), `@switches` (from typed
  parameters and defaults, the same shape §8.13 describes: name, type annotation or `Any`, default
  presence), `@source` (file path + span of the `fn` keyword), `@kind = "routine"`, and an
  **embedding text** for recall (`"<name> — <desc> (params: …)"` — record the exact string).
  `export fn` produces the node record; tests assert every field.
- **`codex fn list [--json]`** in `codex-cli` (a new subcommand; the CLI has `get`, `tree`, `set`,
  `rollback` already — follow `cli.rs`'s pattern and the existing output/exit-code conventions):
  table `name  params  source  desc` sorted by name; `--json` = array of the `FnNode` records;
  empty registry prints a one-line note and exits 0; a bad file is reported on stderr and the
  command still exits 0 listing the valid ones (record the exit codes). Test through the built
  binary in a temp config dir (`CODEX_CONFIG_HOME`), as `inv5.rs` does.
- **Tests** (`crates/codex-lang/tests/fn_mount.rs` + `codex-cli/tests/fn_cli.rs`): define + export
  to a temp root, reload in a fresh `Ctx` (simulating a new process) and call through
  `files.markdowns(x)`; explicit `fn.files.markdowns(x)`; lexical shadowing wins; recursion in a
  mounted fn hits the depth budget; re-export replaces; a corrupt file is skipped and diagnosed;
  reserved root refused; `codex fn list` table + `--json` + empty registry; a mount called with
  the wrong arity is `E_TYPE` with the signature.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (484 prior tests unchanged); no new `unsafe`; append `## ACK` / `## RESULT` (decisions: dotted
name storage, doc-comment syntax, reserved roots list, root resolution, duplicate handling, the
`fn.user.<path>` id + embedding text, exit codes); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `9c8f960` (T112) — 484 tests green; SR-13
(nix reader, read-only) folded in the spec, no code impact on this task; CI runs ubuntu + macOS +
docs on every push.

## ACK

Mode: **Principal Rust Architect** — mounted functions (`fn.user.*`), export/registry and `codex
fn list`; scope `crates/codex-lang/**`, `crates/codex-cli` (`fn_cmd.rs`, `main/cli`, tests),
order file, `NEXT-STEPS.md` (plus the necessary `Cargo.toml`/`Cargo.lock` wiring for the
`codex-lang` → `codex-cli` dependency and `serde`/`serde_json` in `codex-lang`). Out of scope:
builtins (T114), `set`/writes (T116), graph persistence (M2), `codex run`.

## RESULT

**Dotted names and annotations (decided).** `StmtKind::Fn::path` is already `Vec<String>`
(`FnPath`-shaped); dotted definitions keep the full path and **never bind the first segment** as a
plain identifier (`fn a.b` leaves `a` unbound; verified). Parameter type annotations are now
parsed (`name: Type`, with balanced `{}`/`[]`/`()` type text, e.g. `ExistingPath{dir}`,
`List[Str]`) and stored as `Param::annotation: Option<String>`; the canonical writer preserves
`name: Type`, and unannotated parameters are `Any` in `@switches`. Doc comments use **`#: <text>`**
on one or more consecutive lines directly above the `fn`; lines are joined with one space; an
ordinary `#` comment or blank line ends the block; `StmtKind::Fn::doc` stores it and the writer
re-emits `#: …` so canonical round-trips preserve it.

**Self-mounting static error (decided).** `E_VALIDATION` (as a `CodexError::Coded` from `parse`,
`ErrorCode::Validation`) for (a) a path whose first segment is the registry namespace `fn`
(`fn fn.a()`) — mounted inside the registry itself, and (b) a nested `fn` definition in the body
with exactly the enclosing definition's path (`fn a.b() { fn a.b() { … } }`) — a definition
mounted inside itself. (Also refused at export/eval via the registry validation.)

**Reserved roots (decided, `RESERVED_ROOTS`).** `fs, pkg, config, env, shell, proc, net, sys,
graph, recall, fn, bin, capability, lang, ctx`. A mount or export whose first segment is one of
these is refused with `E_VALIDATION` naming the root (and writes nothing); a loaded file with a
reserved root is skipped with a diagnostic. `files` is deliberately **not** reserved (the spec's
`files.markdowns` example).

**Root resolution (decided).** `config_home_from_env()`: `CODEX_CONFIG_HOME` (non-empty), else
`$XDG_CONFIG_HOME/codex`, else `$HOME/.config/codex`; `fn_root(config_home)` returns
`<config_home>/fn`; a mount path `a.b.c` is `<config_home>/fn/a/b/c.codex`. `Ctx::new`/`Ctx::
with_budget` resolve the config home from the environment and load the registry; `Ctx::
with_config_home` / `with_budget_and_config` / `set_config_home` take an explicit root; the CLI
uses `config_home_from_env()`.

**Export (decided).** `export_def(config_home, stmt)` validates the path, writes the canonical
writer form of **the definition with `export` omitted** (the file is the stored definition) with a
leading `#: <desc>` line when a doc exists, via a same-directory temp file (`0600`, `create_new`)
+ `sync_all` + `rename`; parent directories are created recursively with mode `0700`. Re-export
replaces the file atomically. The node's `@source` is the target file path and the **line/column
of the `fn` keyword in the written canonical file** (with a doc comment that is `2:1`). Evaluating
`export fn` writes the file and records the node in `Ctx::exported_nodes()`; evaluating a dotted
`fn` without `export` registers a T3 session mount; plain `fn` keeps the T112 identifier binding
and is also reachable explicitly as `fn.<name>`. No config home for an `export fn` is
`E_VALIDATION`.

**Node record (decided).** `FnNode` (serde `Serialize`/`Deserialize`, JSON keys):
`id` = `fn.user.<dotted path>`; `@desc` = doc or `""`; `@switches` = array of
`{name, type, default}` with `type` = annotation or `"Any"`, `default` = bool presence;
`@source` = `<file>:<line>:<col>`; `@kind` = `"routine"`; `embedding` =
`<name> — <desc> (params: <params>)` where params are `name: Type` joined by `, ` (`Any` when
unannotated) or `none` when there are no parameters (e.g. `files.markdowns — List markdown files
in a directory (params: dir: ExistingPath{dir})`). `FnNode::name()` strips the `fn.user.` prefix.

**Registry and call resolution (decided).** `FnRegistry::load` scans `<config_home>/fn/**/*.codex`
recursively in **sorted path order**, parses each, skips unreadable/unparsable files and
reserved-root definitions with `FnDiagnostic { file, message }` (never a crash, never aborts);
duplicate paths keep the **later file in sorted path order** (and later statement within a file);
diagnostics are exposed via `FnRegistry::diagnostics()` / `Ctx::diagnostics()`. Call resolution
implements §8.10 T2/T3: a call chain `a.b.c(...)` first evaluates the lexical base — a Map field
closure (or T112 type error when a lexical value exists) **wins**; an unbound base then looks for
mounted `fn.a.b.c` in session mounts (`fn` evaluated in the current program) then the loaded
registry, else `E_NOT_FOUND` naming the full path (`files.markdowns.missing`). Bare `f(...)`
likewise checks lexical binding first, then mounted `fn.f`; explicit `fn.files.markdowns(...)`
(parsed as a `Call` with the full `fn.…` name) always addresses the registry (session first).
Pipelines `a |> f` / `a |> files.markdowns` use the same resolution. Arity uses T112's `E_TYPE`
with the signature (`files.markdowns(dir = …)`); budgets/depth apply like any call.
A mounted call frame's read parent is a fresh flattened snapshot of the caller's visible bindings
merged under the definition's captured bindings — reads see the caller, writes/`=` assignment
mutate only the snapshot copy, so the caller's bindings are untouched (tested); loaded registry
closures start with empty captured bindings and no ambient authority.

**CLI `codex fn list [--json]` (decided, `fn_cmd.rs`).** Text: header + aligned columns
`name  params  source  desc` (two-space separators, rows sorted by name; params show
`name: Type` and ` = …` when a default is present). `--json`: one JSON array of `FnNode` records
sorted by name. Empty registry (both modes): stdout `no mounted functions\n`, exit **0**. A
skipped bad file: stderr line `warning: skipped <path>: <message>` and exit **0** with the valid
files listed/JSON-encoded. Exit codes: **0** success including diagnostics, **1** only a
missing/unresolvable config home (`E_VALIDATION: …` on stderr), **2** clap usage errors.

**Tests.** `crates/codex-lang/tests/fn_mount.rs` (11 tests) covers export file/node fields
(including exact id, `@desc`, `@switches`, `@source`, `@kind`, embedding, mode 0600/0700,
canonical file text and reparse idempotence), reload in a fresh `Ctx` and call via
`files.markdowns(x)`, explicit `fn.files.markdowns(x)`, pipeline, lexical shadowing, caller-read
isolation, wrong arity `E_TYPE` with signature, mounted recursion depth `E_BUDGET`, re-export
replacement, corrupt-file skip/diagnostic, every reserved root, self-mount `E_VALIDATION`,
duplicate sorted order, session mounts, and typed-param/doc round-trip.
`crates/codex-cli/tests/fn_cli.rs` (6 tests) drives the built binary with `CODEX_CONFIG_HOME`:
table, JSON array/fields, empty note, bad-file stderr + exit 0, missing config home exit 1, clap
usage exit 2.

**Gates.** `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
warnings` clean; `cargo test --workspace` **501 passed, 0 failed** (484 prior unchanged + 11 + 6
new); no `unsafe`; no `unwrap`/`expect` in library code. Dependencies: `serde`/`serde_json` added
to `codex-lang` (already in the workspace lock via `codex-proto`; `tempfile` only as a dev-dep)
and `codex-lang` added as a path dependency of `codex-cli`; `Cargo.lock` updated. `tools/docs/
check.py` shows only the known `Q01`. Commit on `main`; `git push origin main` refused unattended
— the researcher pushes.
