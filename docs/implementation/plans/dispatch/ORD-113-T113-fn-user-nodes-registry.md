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
