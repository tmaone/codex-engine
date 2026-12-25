# 29 — Routine Protocol (draft v0.1)

Status: **draft v0.1 (round 22)**, owner-directed 2026-12-25. Core concept of the system; the
implementation is planned, not built. Companion to the language (§8 of the spec), protocol `23`
(cards/options/operations), `24` (graph), `26` (lingual vendoring), `28` (claims), `30`
(artifacts).

## 1. What a routine is

A **routine** is a named, typed, self-contained **chain macro**: parameters in, a chain of carded
operations out, a declared result in two forms — **attributes** (typed data) and a **subgraph
fragment** — plus a **grounded statement** (a natural-language report whose sentences cite the
attributes they come from).

A routine is to a chain what a function is to statements. Its `function` is what the user asks
for; its `steps` are how we answer today; its `outputs` are the contract any implementation must
meet.

```
routine: disk-usage
  function: directory_usage            # the intent-level role (ontology term)
  parameters: [path (default "."), depth (int, default 3), top (int, default 3)]
  steps:
    - measure_total     uses: dua (preferred) | du (fallback)        args: -b {path}
        -> bind: total_bytes, total_files
    - measure_top       uses: du                        args: -h -d {depth} {path}
        -> bind: items[] (path, bytes, share)
    - classify_heavy    uses: find                      args: -type f -size +{threshold} {heavy.path}
        -> bind: heavy_files[]
  outputs:
    attributes:  total_bytes, total_files, items[{path, bytes, share}], heavyweights[{path, bytes, share, files}]
    subgraph:    dir --contains--> item (size_bytes, share) ; item --heavy_child_of--> heavyweights
    statement:   "60% of the {total_bytes} in {path} is {heavyweights}."   # template, grounded fill
  preconditions: path exists; programs available per host (du always; dua optional)
  failure_modes: path missing, permission denied, no items
  author: ours | user | agent        version, evidence, confidence
```

The routine is **callable like any intent**: an utterance ("what is taking space here", "how many
files in Downloads") resolves to the `directory_usage` function; if a matching routine exists
(ours, user's or an agent's in context) the routine runs, else the resolver falls back to the
program surface directly.

## 2. Three authors, one contract

| Author | Where it lives | Standing |
|---|---|---|
| **ours** | distributed library (`routines/` in the repo), versioned, vendored linguistics | defaults; the conveniences almost everyone uses |
| **user** | user configuration (file) | may **override** ours or add new; may change steps/bindings freely |
| **agent** | a context (session/task ledger, per protocol 25 contexts) | scoped to the task; recorded; promotable by the user to persistent |

Override rules: precedence agent-context > user > ours; an override **must keep the contract**
(`function` id and `outputs` schema) — a user may replace `dua` with `du`, reorder steps, change
defaults, add attributes, but cannot silently change what `directory_usage` returns. A contract
change is a *new* routine under a new function id. Every routine names its author, version and
the provenance of every step (the option record it compiled from).

## 3. Steps are card-grounded

Each step references a **carded operation** (`program`, `operation`, `args` bound to the card's
options and value kinds). The compiler reads the card for availability (`preconditions`),
argument grammar, permission needs (`requires`), artifacts (protocol 30) and read-when semantics.
If a step names a program absent on the host, the binding fallback is tried in order
(`dua | du`); if none exists the routine fails with the card's own `unavailable` error, never a
silent substitution (D170).

## 4. Outputs: attributes + subgraph + statement

Every routine returns three things, all derived from the same run:

- **attributes** — typed data (numbers, lists, records), the machine answer;
- **subgraph fragment** — nodes/edges merged into the program graph (e.g. `dir → item`,
  `item.size_bytes`, `heavyweight`), so the result is queryable like everything else;
- **statement** — 1–N sentences generated from a template whose slots are attributes only
  (grounded by construction; the lingual asset of the template is vendored/gated per protocol
  26), so the linguistic output can never claim what the run did not measure.

An output schema is part of the contract (`attributes`), schema-checked on every run.

## 5. Lifecycle and change

`draft → active → deprecated/superseded`. A run records `invocation_id` (context, actor, host,
parameters, resolved implementations per step, outputs hash, duration). A routine that fails its
own preconditions reports which; a routine whose binding resolved differently from its default
(missing `dua`, say) reports the substituted implementation in the statement's evidence block.
User routines are tested against the contract at load (schema + card binding check).

## 6. Graph and claims (on 28)

Node `routine` (id, function, version, author) holds claims: `implements(function_id)`,
`uses_program`, `uses_operation`, `returns_schema`, `overrides(routine)`, `has_statement_template`
(lingual), `has_description` (lingual). Edge `invoked_in` (execution → routine),
`computed_subgraph` (invocation → graph fragment). `function:<id>` is a first-class construct
subject (protocol 28 §2), so "which routines implement directory_usage", "who overrode ours",
"which routine is unexecuted on this host" are queries.

## 7. The built-in library (intent-level, not a claim of completeness)

Routine `function`s are defined by what people actually ask; the first library is authored from
the most frequent CLI intents (disk usage, large files, recent files, find by attribute, port
occupancy, process tree, service status, DNS/connectivity check, path lookup (`which`/`type`),
environment inspection, hash/verify, archive extract, copy/move with verification, repo status).
Each ships with its statement templates vendored per protocol 26. This library is a **repo
artifact** (`routines/*.json`), versioned with the spec, and the user's overrides live outside it.

## 8. Evaluation (when implemented)

Per routine: selection accuracy (utterance → function), argument binding, contract validity of
outputs, statement grounding (every numeral traced to an attribute), success/fallback rate per
host family, and the override path exercised (a user routine replacing one step). The
`directory_usage` example is the reference routine for the test suite.

## 9. Open questions

- Whether a routine may embed an LLM step (for classification within a chain) — allowed only as
  a gated, logged step with its own contract.
- Multi-host routines (same function across families with different bindings) — yes by design;
  the per-host binding table is part of the routine.
- Routine versioning/deprecation policy for the distributed library.
