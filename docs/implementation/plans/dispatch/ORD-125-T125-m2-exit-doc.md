# ORD-125 — T125: `tests/M2-EXIT.md` — the M2 exit checklist, criterion by criterion, with named evidence

status: queued for the development session · milestone: M2 (closing task) · refs: M2-DoR §5 (exit
criteria 1–5), B.4 (R18 names, R25 two of three tiers, R27 cards), §1.6 P8, Annex I; ORD-119…124b

## Goal
The exit document that lets the researcher sign M2 off: `tests/M2-EXIT.md` mapping each M2-DoR
exit criterion and each closed requirement to the concrete tests / commands / files that prove
it — no new features, no behaviour change.

## Scope (allowed paths)
`tests/M2-EXIT.md` (new), `README.md` (one short section listing the new verbs `codex index
rebuild|status`, `codex recall` if the README has a CLI section — only if it already lists
verbs), `docs/implementation/plans/NEXT-STEPS.md` (one line), this order file. Nothing under
`crates/` or `eval/`.

## What to write — `tests/M2-EXIT.md`

- **Header**: milestone M2, date, orders ORD-119…ORD-124b, tests count, the bench pointer
  (`benches/M2.md`, raw JSON `benches/results/m2-recall-eval.json`), the evaluation pointer
  (`eval/recall/queries.jsonl`, `eval/recall/corpus/`), the host (macOS arm64 M1).
- **Table A — exit criteria (M2-DoR §5)**: for each of the five criteria, the evidence:
  1. `codex recall` returns §25.1 cards for both routes; fuzzy first on path-like queries;
     dedupe/group with `more` — name the tests (`crates/codex-index/tests/recall.rs`
     functions, `crates/codex-cli/tests/recall_cli.rs` functions).
  2. 250-query set: fuzzy clears its gate, lexical clears its gate; semantic marked
     not-enabled — quote the final gate table row values from `benches/M2.md` T124b
     (fuzzy recall@10 1.0000 / @5 1.0000 / MRR 1.0000; lexical 0.9750 / 0.9625 / 0.9365),
     the `run.sh` line (`overall: PASS`, exit 0), and the 300k latency (p50 0.0204 ms /
     p95 0.4497 ms); note the T124 → T124b history in one sentence.
  3. Planted secrets absent from the index, dictionary and every card; masked previews only —
     name the P8 tests (`crates/codex-index/tests/p8_index.rs`, `crates/codex-redact/tests/p8.rs`)
     and the armed-run P8 line (`armed=true secrets_checked=5 … ok=true`).
  4. Annex I latency rows met — quote fuzzy and lexical rows with the fixture-scale caveat.
  5. fmt/clippy/test green, docs check, this file — the commands and the numbers
     (tests count from `cargo test --workspace`; docs check result).
- **Table B — requirements**: R18 (names — `codex recall` returns cell paths/names and the
  card `cell_path`), R25 (two of three tiers enabled: fuzzy + lexical; semantic deferred to M3
  with the 70 semantic queries in the set), R27 (cards per §25.1 with `more`), P8 — each with
  the test names.
- **Smoke block**: the commands a human can run (`codex index rebuild --json`,
  `codex index status`, `codex recall worker_processes`, `codex recall --json …`) with the
  expected shape (not full output) and the temp-HOME note (never the real config — CODEX_CACHE_DIR
  to a temp dir).
- **One paragraph of known limits** (honest, from benches/M2.md): semantic route absent (M3);
  the fixture corpus is small for lexical scale (p95 reported on the fixture only); the 1–2
  char fuzzy fallback stays a full scan (~19 ms at 300k, excluded from the gate aggregate);
  `epoch` is 0 on every doc in M2; `stale` is false; the `FlagLookup`/`PackageIntent` shapes
  fall through to lexical (M6/M5); `fn.user.*` recall indexing beyond the registry nodes is M2
  hand-off from M1.5 (state what T121/T123 actually provide: the `fn.user.*` nodes are
  indexed by `FnSource`; `codex get fn.user.<name>` is still not a CLI surface).

## Acceptance
`tests/M2-EXIT.md` exists and every evidence name resolves to a real test function / file /
line in the tree (check with grep before committing); `cargo test --workspace` unchanged
(640 tests); fmt/clippy unchanged; `## ACK` / `## RESULT` (the exact test count, docs check
line, any discrepancy found while mapping); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `84c0441` — 640 tests green; CI green.

## ACK
