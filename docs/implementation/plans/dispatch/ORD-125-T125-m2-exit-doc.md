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

Accepted. Scope: `tests/M2-EXIT.md` (new), `README.md` (one short discovery-verbs section; README already lists verbs), `docs/implementation/plans/NEXT-STEPS.md` (one line), this order file. Nothing under `crates/` or `eval/` changed; no new features or behaviour changes.

## RESULT

Done 2026-12-30. `tests/M2-EXIT.md` created with Table A (M2-DoR §5 criteria 1–5), Table B (R18 names as labelled by M2-DoR, R25 two-of-three tiers, R27 cards, P8), the temp-HOME smoke block (`codex index rebuild --json`, `codex index status`, `codex recall worker_processes`, `codex recall … --json`), the honest limits paragraph (semantic M3, fixture-scale lexical caveat, 1–2 char fuzzy full-scan ~19 ms at 300k, `epoch=0`/`stale=false`, FlagLookup/PackageIntent fallthrough, `fn.user.*` FnSource registry vs no `codex get fn.user.<name>` CLI surface), and discrepancy notes. Every named test/path was checked against the tree with a grep/script sweep before commit; all resolve.

- **README.md**: one short `## Discovery commands (M2)` section listing `codex index rebuild|status [--json]` and `codex recall <query> [--json] [--limit N] [--route auto|fuzzy|lexical]`, noting semantic returns `E_VALIDATION` in M2.
- **Tests/checks**: `cargo test --workspace` → **640 passed, 0 failed** (unchanged); fmt/clippy unchanged/clean (no crate changes). Docs check line: `records: 805`, `ids referenced without record: Q01`, `duplicate record ids: none` (M2 base line was `records: 804`; the extra record is SR-15 fold commit `b11ef47`, now in HEAD outside T125), exit 1 on the pre-existing `Q01` baseline; no new duplicate/undefined IDs from T125.
- **Discrepancy 1 (R18):** M2-DoR's header calls R18 "names", but current spec §B.4 / record R18 is `pkg.search "terminal file manager"` (M5), not names. Table B records the cell-path/name evidence (`Card.cell_path` and recall tests) under M2-DoR's label and explicitly flags the record mismatch; no normative record was edited.
- **Discrepancy 2 (R25):** R25's record describes the full three-tier hybrid (fuzzy + BM25 + dense vectors); M2 provides two tiers (fuzzy + lexical), with 70 semantic queries reserved and marked "route not enabled (M3)"; Table B states this partial closure.
- **Discrepancy 3 (docs baseline):** `Q01` referenced-without-record remains the known baseline (exit 1); recorded with both 804 pre-SR15 / 805 current counts.
- **Discrepancy 4 (raw JSON timing):** `benches/results/m2-recall-eval.json` was regenerated at researcher commit `84c0441`; recall/gate/P8 verdicts identical, latency/build samples differ slightly from the T124b final numbers quoted in `benches/M2.md` (both PASS); M2-EXIT quotes `benches/M2.md` T124b as ordered and notes the JSON sample.
- **Commit + push:** commit on `main`; `git push origin main` is blocked by the unattended remote-write guard and reported to the user. The separate SR-15 spec fold (`b11ef47`) is already in HEAD and was not part of this commit's diff.
