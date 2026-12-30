# Dispatch ledger

Kanban ledger: board **`codex-engine`** (`hermes kanban --board codex-engine list`), default
workdir `/Users/mds/codex-engine`. Orders are the contract (files in git); the board is the state
ledger only (no worker assignments — the development session executes). One row per order.

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-001](ORD-001-T1-workspace.md) | T1 — Cargo workspace + CI | M0 | done | `3957a03` | — (pre-board) |
| [ORD-002](ORD-002-T2-codex-proto.md) | T2 — `codex-proto` (values, cells, paths, facets, errors) | M0 | **done — verified, merged** (worker run; transcript `transcripts/T2-worker.md`) | `fb4be34` code · `a6edc8e` merge | `t_5f576a27` ✓ |
| [ORD-003](ORD-003-T3-codex-graph.md) | T3 — `codex-graph` (env/fs/bin resolvers, mounts, epochs) | M0 | **done — verified** (development) | `fa8f6bf` code · `947ab8a` docs | `t_263ca722` ✓ |
| [ORD-004](ORD-004-T4-codex-cli.md) | T4 — `codex-cli` (`get`/`tree`) | M0 | **done — verified** (development) | `a7318f2` code · `cd82af2` docs | `t_f12429f7` ✓ |
| [ORD-005](ORD-005-T5-parser-fuzz.md) | T5 — grammar parser + fuzz | M0 | **done — verified** (development) | `67562ef` code · `2e636f7` docs | `t_e7f3621c` ✓ |
| [ORD-006](ORD-006-T6-benches.md) | T6 — benches (macOS + ubuntu VM) | M0 | **done — verified** (development) | `b2b36fe` code · `cabbfd0` benches | `t_148d9890` ✓ |
| [ORD-007](ORD-007-T7-fixtures-tests.md) | T7 — fixtures + golden tests | M0 | **done — verified** (development) | `5901284` code · `7f2881f` docs | `t_89867baa` ✓ |
| [ORD-008](ORD-008-D8-records.md) | D8 — M0 records / exit criteria | M0 | **done — verified & signed off** (development + researcher fold) | `5aaba38` | `t_38a740cc` ✓ |

## M1 — write path (M1-DoR, ORD-101…109)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-101](ORD-101-T101-formats-core-json.md) | T101 — `codex-formats` core + JSON adapter | M1 | **done — verified** (development) | `75e0652` | `t_8e69c0bf` ✓ |
| [ORD-102](ORD-102-T102-toml-adapter.md) | T102 — TOML adapter (toml_edit) | M1 | **done — verified** (development) | `1b785c4` | `t_fedadc33` ✓ |
| [ORD-103](ORD-103-T103-fish-adapter.md) | T103 — fish adapter + CST research gate | M1 | **done — verified** (development) | `ed00c07` | `t_ca65bfc3` ✓ |
| [ORD-104](ORD-104-T104-gate-validation.md) | T104 — gate pipeline, W1–W7, refusals, dry-run | M1 | **done — verified** (development) | `3867829` | `t_c6167db5` ✓ |
| [ORD-105](ORD-105-T105-committer.md) | T105 — committer §24.5 | M1 | **done — verified** (development) | `34bcd5c` | `t_5e9b54c5` ✓ |
| [ORD-106](ORD-106-T106-history-rollback.md) | T106 — history, `@prev`, rollback | M1 | **done — verified** (development) | `03fdaa8` | `t_be7dad1f` ✓ |
| [ORD-107](ORD-107-T107-cli-write.md) | T107 — CLI `set` / `rollback` + goldens | M1 | **done — verified** (development; smoke: PATH append rollback found failing → ORD-108 A) | `6a995fe` | `t_5ce32df4` ✓ |
| [ORD-108](ORD-108-T108-rollback-fix-inv-corpus.md) | T108 — rollback inverse-op fix + INV corpus + `tests/M1-EXIT.md` | M1 | **done — verified** (development; smoke rollback byte-identical) | `e75f658` | `t_a80ba427` ✓ |
| [ORD-109](ORD-109-T109-benches.md) | T109 — benches/M1 (macOS + ubuntu VM) | M1 | **done — verified** (development; NFR3 met at config size; Linux tests 388 green) | `efb807c` | `t_3453eb5e` ✓ |

**M1 closed 2026-12-30** — research sign-off `M1-RESULTS.md`; records folded D226–D232, Q122–Q123; 388 tests (macOS + VM).
Next: M1.5 language core (`M1.5-DoR.md`, ORD-110 …).

## M1.5 — Language core (DoR: `M1.5-DoR.md`)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-110](ORD-110-T110-lang-frontend.md) | T110 — `codex-lang` front end: lexer, parser, AST, canonical writer, fuzz | M1.5 | **dispatched → development** (fuzz found crashes; resumed to commit; rest → ORD-110b) | — | `t_fb79d63d` |
| [ORD-110b](ORD-110b-T110b-parser-hardening.md) | T110b — parser hardening from the fuzz artifacts | M1.5 | **done — verified** (development; 25 artifacts fixed, no clean 600 s run yet) | `c5c0403` | `t_12067044` ✓ |
| [ORD-110c](ORD-110c-T110c-args-and-fuzz-confirm.md) | T110c — call args are full expressions (CI counterexample) + clean fuzz confirmation | M1.5 | **done — verified** (development) | `542d866` | `t_1ff23122` ✓ |
| [ORD-110d](ORD-110d-T110d-inv5-flake-publish-race.md) | T110d — Linux INV5 flake: state-dir publish race + harness stderr capture | M1.5 | **done — verified** (development; 50/0 host, VM loop clean) | `cb87d10` | `t_b7ddbd71` ✓ |
| [ORD-111](ORD-111-T111-eval-value-semantics.md) | T111 — `EvalValue` + value semantics (truthiness, equality, units, regex) | M1.5 | **done — verified** (development) | `d2b2b6a` | `t_32031c1c` ✓ |
| [ORD-112](ORD-112-T112-control-flow-budget.md) | T112 — statements, closures, pipelines, `EvalBudget` (INV11) | M1.5 | **done — verified** (development) | `9c8f960` | `t_5d952c24` ✓ |
| [ORD-113](ORD-113-T113-fn-user-nodes-registry.md) | T113 — graph-mounted functions (`fn.user.*` nodes), `export fn`, registry, `codex fn list` | M1.5 | **done — verified** (development) | `7838026` | `t_d539482c` ✓ |
| [ORD-114](ORD-114-T114-stdlib.md) | T114 — stdlib L0–L1 (list vocabulary, strings, regex, parse/render) | M1.5 | **done — verified** (development) | `ba14fa8` | `t_605363cd` ✓ |
| [ORD-115](ORD-115-T115-codex-run.md) | T115 — `codex run` (L0–L1 execution, external calls, redirects, `--dry-run`) | M1.5 | **done — verified** (development) | `b8b550d` | `t_1bf86dd9` ✓ |
| [ORD-116](ORD-116-T116-set-through-gate.md) | T116 — `set` from the language through the gate | M1.5 | **done — verified** (development) | `fc7fd3d` | `t_521c5925` ✓ |
| [ORD-117](ORD-117-T117-exit-script-inv11-fuzz.md) | T117 — exit script, INV11 corpus, 1 h fuzz run, `tests/M1.5-EXIT.md` | M1.5 | **done — verified** (development; fuzz gap honest) | `f9278f3` | `t_cd07e49b` ✓ |
| [ORD-118](ORD-118-T118-benches.md) | T118 — M1.5 benches (exit-script parse+eval, `codex run` spawn floor) | M1.5 | **done — verified** (development) | `4a874b0` | `t_8616325a` ✓ |

**M1.5 closed 2026-12-30** — research sign-off `M1.5-RESULTS.md`; records folded D233–D242 (Q124 open); 551 tests; two recorded partials (no clean 1 h `parse_lang` run; `codex get fn.user.<name>` → M2).
Next: M2 discovery and the graph (Annex D M2); SR-13 nix reader lands there; codex-network SR-14 draft pending owner.

## M2 — Discovery (lexical + fuzzy) (DoR: `M2-DoR.md`)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-119](ORD-119-T119-codex-redact.md) | T119 — `codex-redact`: SecretScrubber (P8 core) | M2 | **done — verified** (development; push-protection amend) | `b887d25` | `t_eefaa2c7` ✓ |
| [ORD-120](ORD-120-T120-codex-index-card-dict-fuzzy.md) | T120 — `codex-index` part 1: Card, `paths.dict`, nucleo fuzzy matcher, query-shape detection | M2 | **done — verified** (development) | `6020fb6` | `t_ffac6b22` ✓ |
| [ORD-121](ORD-121-T121-nodesource.md) | T121 — NodeSource: env/bin/fs roots, config files via `codex-formats`, `fn.user.*` nodes | M2 | **done — verified** (development) | `d8e416b` | `t_a084a6c8` ✓ |
| [ORD-122](ORD-122-T122-tantivy-index.md) | T122 — tantivy schema + index build + blue-green layout + `codex index rebuild|status` | M2 | **done — verified** (development) | `42ef45c` | `t_0cdb09cd` ✓ |
| [ORD-123](ORD-123-T123-recall-engine-cli.md) | T123 — recall engine (fuzzy + lexical), dedupe/group, card assembly, `codex recall` CLI | M2 | **done — verified** (development) | `fa1d06f` | `t_1a16a225` ✓ |
| [ORD-124](ORD-124-T124-recall-eval-p8.md) | T124 — 250-query set + `eval/recall/` runner + gates + P8 index test + `benches/M2.md` | M2 | **done — two gate misses recorded** (lexical PASS; fuzzy recall@10 0.90, 300k p50 17.6 ms) | `9318b7b` | `t_dc4b134f` ✓ |
| [ORD-124b](ORD-124b-T124b-fuzzy-gates.md) | T124b — close the fuzzy gates: transposition-tolerant matching, separator folding, candidate prefilter at 300k paths | M2 | **done — verified** (gates PASS) | `3839ef6` | `t_51a08d52` ✓ |
| [ORD-125](ORD-125-T125-m2-exit-doc.md) | T125 — `tests/M2-EXIT.md`, exit checklist, docs | M2 | **done — verified** (development) | `9cb5164` | `t_8ca86545` ✓ |

**M2 closed 2026-12-30** — research sign-off `M2-RESULTS.md`; records folded D243–D250; 640 tests; exit checklist `tests/M2-EXIT.md`; gates PASS after one recorded miss round (T124 → T124b); R25 partial (semantic M3), R18→R20 label corrected. Next: M3 semantic retrieval (§25.2 dense tier); M9.0 (network, SR-14/SR-15) in Annex D, not ordered.

**M2 started 2026-12-30** — DoR `M2-DoR.md` (D1–D8 fixed; pre-stated gates: fuzzy recall@10 ≥ 0.95 / recall@5 ≥ 0.85 / MRR ≥ 0.65; lexical recall@10 ≥ 0.90 / recall@5 ≥ 0.80 / MRR ≥ 0.60; Annex I latency rows).
