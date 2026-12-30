# ORD-152 — T156: M6.5 — Intent compiler

status: queued → dispatch after M8.5 verified · milestone: M6.5 · refs: Annex D M6.5 row (v0.7);
R105–R118; spec §15.0–§15.10 (intent is a cell §15.1, pipeline §15.2, grounding §15.3,
capabilities §15.4, plan §15.5, verification §15.6, ambiguity §15.7, agent surface §15.8,
transaction §15.9), §13.6 (licence as a column), §8 (the `intent.plan/run` verbs);
deliverable `tests/M6.5-EXIT.md`

## Goal
The **intent compiler**: a natural-language intent becomes a grounded, typed plan against the
graph (enumerations as queries, not guesses), with capabilities resolved (and `ensure` steps
when a tool is missing), a dry-run that names every enumerated item set, verification against
authoritative counts, an undoable transaction (`txn.<id>`), and the agent surface
(`intent.plan/run/verify/report`) with bounded evidence. CPU-only, no network.

## Scope (allowed paths)
`crates/codex-intent/**` (new: intent parse → six fields, grounding dictionary, capability
resolution + ensure, typed plan DAG, dry-run, verification/report, txn record, undo),
`crates/codex-cli/src/{intent_cmd.rs, cli.rs, main.rs}`, `crates/codex-cli/tests/*`,
`crates/codex-mcp/src/{tools.rs, server.rs, lib.rs}` (the intent.* tools), `crates/codex-pkg` /
`crates/codex-write` only where a seam is needed (capability facts, txn record), `README.md`,
this order, `plans/NEXT-STEPS.md`, `tests/M6.5-EXIT.md`. No `unsafe`; no `unwrap`/`expect` in
library code; no literal secret-shaped strings; smoke in temp `HOME`/`CODEX_CONFIG_HOME`/
`CODEX_STATE_DIR`; never touch a real Photos library or the user's files in tests.

## What to build

### 1. Intent as an object (§15.1)
- `intent.<id>` cells with facets `@text`, `@actors`, `@goal`, `@objects`, `@constraints`,
  `@success`, `@plan`, `@state`, `@report`, `@confidence`; registered before execution.
- Syntax: `? <text>` (CLI: `codex intent plan|run|verify|report|undo <text|id>`), `:ask`,
  and the §8 verbs `intent.plan("…")` / `intent.run("…")` / `intent.verify(...)` in
  `codex-lang` (`intent.plan` returns the plan cell path).

### 2. Pipeline (§15.2–§15.3)
understand → ground → capabilities → plan → dry-run → confirm → execute → verify → report.
Six fields each resolving to something the graph can answer: goal (verb class), objects
(enumeration: paths + sizes + provenance), destination (indexed location or proposed),
constraints (params), success (postcondition), report (shape).
- **Grounding dictionary** (§15.3): selectors `recent`, `downloaded`, `photos`, `archive`,
  `by day`, `chunks` → graph queries (`fs.*`, `dev.files`, `ctx.history`, `type.*`); an unknown
  phrase is an ambiguity, not a guess.
- **Ambiguity (§15.7)**: irreversible divergence → ask (candidates listed, no plan);
  reversible default → assume and print the assumption in the dry-run; missing capability with
  install required → plan the install as an `ensure` step.

### 3. Capabilities and ensure (§15.4, R109–R110)
- Capability registry mapping verbs (`move.files`, `import.photos`, `format.json`,
  `group.by`, `dedupe.files`, `install.package`, …) to candidate implementations with the
  facts a plan needs: present? version, switches, env, dry-run flag, undo method,
  verification hook — from `codex-pkg` catalogue/capability data and tool cards.
- **Ensure chain**: present tool → on-demand runner → package manager → cannot; simulated in
  the dry-run before acting; a missing tool (e.g. `jq`) becomes an explicit `ensure` step.
- **Licence policy (R105)**: licence is a column, never a filter; every candidate stays in the
  pool and its licence is shown.

### 4. Typed plan, dry-run, execute (§15.5, §16)
- Plan = DAG of steps (`enumerate`, `ensure`, `move`, `format`, …): argv arrays (never shell
  strings), predicates, `dry_run`, `undo`, `idempotency_key`, `risk`, `compensable`.
- Dry-run: tool preview where one exists **and** the engine's own diff (authoritative); names
  every enumerated item set (counts, bytes, sample, provenance).
- Execution through the contract executor (M8.5) — the plan compiled to an envelope
  (`Skeleton` → `Resolved` → `Anchored`); no second execution path.

### 5. Verification, report, undo (§15.6, §15.9, R113–R114, R117)
- Postconditions evaluated against the graph; verification against authoritative counts
  (e.g. a Photos library count from the library's own query; in tests a fixture count).
- Report: per-step outcomes, counts, duration, verification result, one-line summary.
- **Undo** per step and per plan — reverse the DAG; `undo: null` forces confirmation;
  `compensable: false` steps refuse silent undo.
- **Transaction** `txn.<id>`: states `understood → planned → dry-run → confirmed → running →
  verified | partially-applied | failed | cancelled | undone`; links intent, plan, jobs,
  commits, audit entries, session step.

### 6. Agent surface (§15.8, R116)
- MCP tools `intent.plan({text, constraints?, dry_run: true})`, `intent.run`,
  `intent.verify`, `intent.report` — structured, bounded evidence (≤ 20 items per call),
  grants decide (the existing M4 grant model); one call returns the plan plus the
  enumerated evidence without the model enumerating anything itself.

## Acceptance (Annex D M6.5)
1. the photo and csv intents produce plans whose dry-run names every enumerated item set;
2. a missing `jq` becomes an `ensure` step;
3. a Photos import verifies against the library count (fixture in tests; no real library);
4. an agent gets a plan in one call with ≤ 20 items of evidence;
5. undo reverses the DAG;
6. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged, 932 at M8.5);
   `tests/M6.5-EXIT.md` (tables + smoke); `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## ACK

T156 (M6.5, ORD-152) acknowledged — development session, sequential on `main`; persona: Principal
Rust Architect + Principal AI Developer + Principal Data Scientist (grounding, ambiguity policy).

- **Goal**: the intent compiler — NL sentence → six fields → enumeration as a query → capability
  resolution with the licence column and an `ensure` step for a missing tool → typed plan DAG with
  argv arrays, per-step undo and the engine's own dry-run diff → execution through the M8.5
  contract executor → verification against the authority (Photos `Photos.sqlite` count) → report,
  transaction `txn.<id>`, undo; plus the agent surface `intent.plan/run/verify/report` (≤ 20 items).
- **In scope**: `crates/codex-intent/**` (new), `crates/codex-cli/src/intent_cmd.rs` + `cli.rs` +
  `main.rs`, `crates/codex-cli/tests/*`, `crates/codex-mcp/src/{tools.rs, server.rs, lib.rs}`,
  `tests/M6.5-EXIT.md`, `README.md`, this order, `plans/NEXT-STEPS.md`.
- **Out of scope**: `crates/codex-lang/**` (not in the allowed paths — the §8 `intent.plan/run`
  verbs are recorded as a carried item), `codex-proto` facets (intent facets live as value fields),
  the TUI ghost/popup (D281), real Photos libraries or user files (fixtures only), any network,
  any install (the `ensure` step is planned and simulated, never executed in tests).

## RESULT

T156 landed. `codex-intent` (3,158 lines across 8 modules), `codex-cli` intent surface
(`intent_cmd.rs` 162 lines), MCP intent tools, 5 CLI acceptance tests + 1 MCP bounded-evidence test.

### What landed

- `crates/codex-intent/` (new workspace member):
  - `model.rs` — six fields (`goal`, `objects`, `destination`, `constraints`, `success`, `report`
    shape), the grounding dictionary parse (verbs → goal class; `photos`/`csv` → `ObjectType`,
    `recent` 7 d / `today` / `this week`, `downloaded` = `~/Downloads`, `by day`, `by N chunks`,
    `json format`, destination phrases → `~/Pictures/archive`, `~/Archive`, `~/Pictures`), the
    ambiguity rule (ask on `my two folders`, dedupe disposition, empty target set; assume and print
    the reversible defaults), postconditions, UTC `date_of`.
  - `enumerate.rs` — metadata-only walk (depth 4, 5 000 entries), count / bytes / sample /
    provenance signals (`downloads-dir`, `mtime-window`, `type-image|csv`), `ItemSet::summary`.
  - `capability.rs` — registry (`move.files`: mv + rsync; `copy.files`: cp; `mkdir`; `format.json`:
    jq + mlr; `group.by`; `import.photos`: photos-import fixture + osascript; `dedupe.files`:
    fdupes + fclones) with `licence` as a column on every candidate, `PATH` probe, version probe,
    `InstallSpec`, three-way state `present` / `ensure` / `cannot`.
  - `plan.rs` — typed DAG (`Step` with argv array, `dry_run` preview, `undo`, `post`, `risk`,
    `compensable`, `depends_on`, `idempotency_key`), plan builders for transfer / organize / import
    / dedupe, `ensure_step` (`brew install jq`, preview `brew install -n jq`, `compensable: false`),
    the jq CSV→JSON program, `dry_run()` + `DryRun::render` (names every enumerated set with count,
    bytes, sample, provenance; engine diff), `compile_envelope` → M8.5 `Envelope` + `Anchored`
    state (plan hash + graph epoch).
  - `verify.rs` — `evaluate` for `CountDelta` / `Gone` / `JsonValid` / `PhotosLibraryCount`;
    `photos_library_count` = `sqlite3 <db> "SELECT COUNT(*) FROM ZASSET;"`.
  - `run.rs` — `execute` through `codex_contract::Executor` (the one execution path; transform
    stdout → `out` file), step outcomes from the result chain, `undo` as the reverse DAG compiled
    to a second anchored envelope, `Outcome` summary.
  - `engine.rs` — `TxnState` (10 states + `can_transition`), `Txn` (`txn.<id>`, audit lines,
    steps done, changed paths), `Record`, `IntentStore` (`CODEX_STATE_DIR` → `XDG_STATE_HOME/codex`
    → `~/.local/state/codex`, `<id>.json`), `Engine::{plan, run, verify, undo, report}`.
  - `cell.rs` — `IntentResolver` (`intent.<id>` + 10 field cells, `@desc` = text, `@status` = state).
- `crates/codex-cli/src/intent_cmd.rs` + `cli.rs`/`main.rs`: `codex intent
  plan|run|verify|report|undo|list`; `IntentResolver` mounted in `host_graph()`.
- `crates/codex-mcp/src/{tools.rs, server.rs, lib.rs}`: `intent.plan` / `intent.run` / `intent.verify`
  / `intent.report` (11 tools now); `intent.run` behind the write grant and hidden under
  `--read-only`; `intent_view` (public) bounded to 20 evidence items with `truncated` + `total`.
- Tests: `crates/codex-cli/tests/m65_cli.rs` (5 acceptance tests), `crates/codex-mcp/tests/intent.rs`
  (bounded evidence); `crates/codex-mcp/tests/server.rs`, `crates/codex-cli/tests/{mcp_cli.rs,
  m4_exit.rs}` tool-list assertions updated to 11.

### Verification

- Acceptance 1–5 pass (Table A of `tests/M6.5-EXIT.md`); `tests/M6.5-EXIT.md` written (Table A,
  Table B R105–R118, smoke, known limits).
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean;
  `cargo test --workspace --no-fail-fast` → exit 0, **938 tests passed, 0 failed** (932 at M8.5 + 5 CLI
  acceptance tests in `m65_cli.rs` + 1 MCP bounded-evidence test).

### Errors fixed on the way

- `LeaseKey`/`SlotValue` (M8.5) unaffected; here: `format!` move of `Option<String>` in the
  transform description; `Spec` needed `Debug, Clone`; `Record`/`Outcome` dropped `Eq` (f64 /
  `ResultChain`); `jq` cannot parse CSV → the transform uses a jq program (`-n -R -c …`) and `mlr`
  is the second candidate; `library` path expansion for `~/…` destinations.

### Limits / carried items

- `codex-lang` verbs `intent.plan/run/verify` (§8) are **not** implemented: `crates/codex-lang` is
  outside the allowed paths of this order. CLI + MCP cover the surface; registering the builtins is
  the carried item.
- `intent.<id>` facets live as value fields (`intent.<id>.goal`, …) plus `@desc`/`@status`; the
  `Facet` enum has no intent variants and `codex-proto` is out of scope.
- `format.json`: the jq program splits on `,` (quoted commas unhandled); `mlr` is the alternative
  candidate. No on-demand runner execution (`nix run`/`uvx`/`npx`) — the ensure chain stops at the
  package manager. The photos import test uses the `photos-import` fixture candidate; on a real host
  `osascript` is chosen. Arbitration/leases (M8.5) are not wired into `intent.run`.
