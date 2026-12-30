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
