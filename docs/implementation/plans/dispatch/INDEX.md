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

## M4 — Agent surface (DoR: `M4-DoR.md`; closes the M0–M4 chain of Ring 1 — M8.5 remains)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-126](ORD-126-T126-codex-mcp-bridge.md) | T126 — `codex-mcp`: crate + `codex mcp` stdio (2026-07-28), `resolve`/`children`/`status`, pagination | M4 | **done — verified** (development) | `7e33b32` | `t_5b7d6db2` ✓ |
| [ORD-127](ORD-127-T127-mcp-recall-tool.md) | T127 — MCP `recall` tool over `codex-index` | M4 | **done — verified** (development) | `2d73b43` | `t_ebd34356` ✓ |
| [ORD-128](ORD-128-T128-agents-grants-audit.md) | T128 — agent identity + grants file, default deny, audit JSONL, `codex audit` | M4 | **done — verified** (development) | `87c7c44` | `t_18253e5f` ✓ |
| [ORD-129](ORD-129-T129-mcp-mutate-confirm.md) | T129 — MCP `mutate` through the gate: dry-run diff + one-shot `confirm_token` | M4 | **done — verified** (development) | `3180818` | `t_43bb704e` ✓ |
| [ORD-130](ORD-130-T130-mcp-exec-jobs-status.md) | T130 — MCP `exec` (allowlist, argv, caps) + `jobs list` + `status` fields | M4 | **done — verified** (development) | `4a10375` | `t_98f1cda5` ✓ |
| [ORD-131](ORD-131-T131-mcp-resources-subscriptions.md) | T131 — MCP resources + `subscriptions/listen`, `ttlMs`/`cacheScope` | M4 | **done — verified** (development) | `4e53f7a` | `t_94407402` ✓ |
| [ORD-132](ORD-132-T132-m4-exit-harness.md) | T132 — M4 end-to-end harness + `tests/M4-EXIT.md` | M4 | **done — verified** (development) | `33eeacb` | `t_ff0a6fcb` ✓ |

**M4 closed 2026-12-30** — research sign-off `M4-RESULTS.md`; records D251–D257 folded; 701 tests; exit checklist `tests/M4-EXIT.md`; harness `m4_exit.rs`. The M0–M4 chain of Ring 1 is complete; **M8.5 is the remaining Ring 1 milestone**. Next: M2.5 (ordered), then M7.0; M3 when the GPU is free.

**M4 ordered 2026-12-30** — DoR `M4-DoR.md` (D1–D10). CPU-only; no GPU/card dependency.

## M2.5 — Layers, components, context, switches (DoR: `M2.5-DoR.md`; v0.2)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-133](ORD-133-T133-layers-pair-table-shell.md) | T133 — `@layers` facet + pair table + `shell.default@layers` | M2.5 | **done — verified** (development) | `26f008c` | `t_258186c3` ✓ |
| [ORD-134](ORD-134-T134-comp-recipes-fish.md) | T134 — `comp.*` recipe records for fish (surfaces, `@component`) | M2.5 | **done — verified** (development) | `ce50173` | `t_44624146` ✓ |
| [ORD-135](ORD-135-T135-ctx-session-context.md) | T135 — `ctx.*`: cwd, loc, prev, stack, aliases/imports, history; relative resolution | M2.5 | **done — verified** (development) | `ec2abd6` | `t_06ccd0e7` ✓ |
| [ORD-136](ORD-136-T136-switches-typed-refusal-exit.md) | T136 — `@switches` derivation (top 30 binaries) + typed call refusal + `tests/M2.5-EXIT.md` | M2.5 | **done — verified** (development) | `a021436` | `t_5fb686fa` ✓ |

**M2.5 closed 2026-12-30** — research sign-off `M2.5-RESULTS.md`; records D271–D275 folded; 757 tests; exit checklist `tests/M2.5-EXIT.md`; R33, R35, R36, R37 closed; the C6/C7/C8/C10 layer is in. Next: M7.0 (ordered; ORD-137…141); M3 waits for the GPU (cards-full ~1,030 remaining).

**M2.5 ordered 2026-12-30** (after M4); DoR `M2.5-DoR.md` (D1–D6); CPU-only, reads the captured `--help`/man corpus.

## M7.0 — Service attachment and motion (DoR: `M7.0-DoR.md`; v0.9)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-137](ORD-137-T137-service-verbs-templates.md) | T137 — `codex service` verbs + unit templates + `--print` (launchd/systemd/OpenRC) | M7.0 | **done — verified** (development) | `5da8486` | `t_1caac0c8` ✓ |
| [ORD-138](ORD-138-T138-daemon-run-supervision-segment.md) | T138 — `codex daemon run` supervision, status fields, daemon-segment renderer | M7.0 | **done — verified** (development) | `d25d963` | `t_767f79bc` ✓ |
| [ORD-139](ORD-139-T139-upgrade-handoff.md) | T139 — upgrade handoff (prepare/drain/hand off/verify/rollback) under a running job | M7.0 | **done — verified** (development) | `3e88116` | `t_8a1a6659` ✓ |
| [ORD-140](ORD-140-T140-session-resume-motion-tokens.md) | T140 — session resume across restart (journal cursor) + motion tokens + reduced mode | M7.0 | **done — verified** (development) | `1341302` | `t_2d4c0b21` ✓ |
| [ORD-141](ORD-141-T141-m7-exit-live-checks.md) | T141 — motion tokens aligned to §21.19, live launchd + systemd VM checks, `tests/M7-EXIT.md` | M7.0 | **done — verified** (development) | `1f146e2` | `t_e5e84548` ✓ |

**M7.0 closed 2026-12-30** — research sign-off `M7.0-RESULTS.md` (D276–D280); 790 tests; `tests/M7-EXIT.md`; live checks real launchd (macOS host) + systemd 259 (`codex-ubuntu-26.04`). Next: M3 (GPU held by cards-full, 988 remaining); M3-DoR to write; M5/M8.0 re-consideration asked of the owner.

**M7.0 ordered 2026-12-30** (after M2.5); DoR `M7.0-DoR.md` (D1–D8); CPU-only; Linux checks on Lima `codex-ubuntu-26.04`.

**Deferred**: M3 (semantic tier) — order when the GPU is free (cards-full holds the M1 GPU); M5, M8.0 — re-consider after M4/M2.5/M7.0 (expected to cover the GPU lease window).

## M8.0 — Knowledge seeds: type universe + catalogues (DoR: `M8.0-DoR.md`; v0.11)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-142](ORD-142-T147-type-universe-seed.md) | T147 — `codex-ground`: seed build + merged type record, `type.*` cells, recognition, `seed@*` | M8.0 | **done — verified** (development) | `a4b3d05` | `t_a30d351f` ✓ |
| [ORD-143](ORD-143-T148-pkg-catalogues-refresh.md) | T148 — `codex-pkg`: catalogues + refresh (brew/nix/debian/arch/alpine), normalised records, offline store | M8.0 | **done — verified** (development) | `2def63f` | `t_9cdb8be6` ✓ |
| [ORD-144](ORD-144-T149-popularity-ranking-classification.md) | T149 — popularity, ranking (fit/popularity/maintenance/licence/size), pros/cons, classification vocabulary, `capability.<cat>@candidates` | M8.0 | **done — verified** (development) | `8b3e0b5` | `t_4b14b62d` ✓ |
| [ORD-145](ORD-145-T150-nix-sweep-options-counter-offer.md) | T150 — Nix meta sweep job (<30 s warm), option knowledge records, counter-offer | M8.0 | **done — verified** (development) | `0b2af03` | `t_a97a5047` ✓ |
| [ORD-146](ORD-146-T151-pkg-search-default.md) | T151 — `pkg.search` offline over the store, `pkg.default` per host (brew on macOS, apt on Debian), docs | M8.0 | **done — verified** (development) | `e8d59c7` | `t_07c4ed45` ✓ |
| [ORD-147](ORD-147-T152-m8-exit-seed-reproducibility.md) | T152 — `tests/M8.0-EXIT.md`, seed reproducibility (--check), `benches/M8.0.md`, Annex D five criteria + R161–R173 | M8.0 | **done — verified** (development) | `f101170` | `t_105d8abd` ✓ |

**M8.0 closed 2026-12-30** — research sign-off `M8.0-RESULTS.md` (D282–D286); 862 tests; `tests/M8.0-EXIT.md`; `benches/M8.0.md`; seed reproducibility (both --check PASS). Next: M6 → M8.5 → M6.5 → M6.7 → M7.5 → M5 → M9.0 → (GPU free) M3 → M3.5; TUI family after M3/M3.5.

## M6 — Routines and polish (v0.7)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-148](ORD-148-T153-m6-routines-jobs-cron-elevated.md) | T153 — jobs as nodes + cron + seed build job + `codex-elevated` | M6 | **done — verified** (development) | `89d041b` | `t_434a1bfb` ✓ |
| [ORD-149](ORD-149-codex-config-secrets-vault.md) | Codex config palette + `.codex/.secrets` vault (research → implementation) | M5/M6 | research done (`2-R99`); ORD-150 written | — | — |
| [ORD-150](ORD-150-T154-config-palette-secrets-vault.md) | T154 — `codex config` palette + `.codex/.secrets` vault (12-word recovery, daemon-held DEK, OS-keychain auto-unlock + tty fallback, age+SOPS) | config/secrets | **queued** (after M6 verified) | — | — |

**M6 closed 2026-12-30** — `M6-RESULTS.md` (D287–D288); 889 tests; `tests/M6-EXIT.md`; `benches/M6.md`. Carried: reranker (M3/M3.5), R29 (M6.5/M6.7), R23 verb-sequence body.

## M8.5 — Contract and top-down resolution (v0.12)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-151](ORD-151-T155-m85-contract-top-down-resolution.md) | T155 — contract envelope/nodes/result chain, arbitration + leases, slot resolver, `net.*` cells (TUI slice deferred per D281) | M8.5 | **done — verified** (development) | `5ceb480` | `t_9272f194` ✓ |

**M8.5 closed 2026-12-30** — `M8.5-RESULTS.md` (D289); 932 tests; `tests/M8.5-EXIT.md`. Carried: TUI ghost/popup (D281), R178 Nix installer/writes[].

## M3 — Semantic tier (DoR: `M3-DoR.md`; v0.8)

DoR written 2026-12-30 (D1–D7, T142–T146). **Dispatch held**: needs the GPU free (cards-full, 988 cards remaining at 2026-12-30) and the card-description text complete. Ordered after the lease-window milestones below.

## Lease-window milestones after M8.0 (owner-ratified order, 2026-12-30)

**M6 → M8.5 → M6.5 → M6.7 → M7.5 → M5 → M9.0** (no GPU, no extraction text), then — the lease having progressed considerably — **M3 → M3.5**. The TUI family (M5.5–M5.9) and the TUI slices of M5/M8.5 are out of this window, scheduled after M3/M3.5. Rationale and per-milestone notes: `plans/NEXT-STEPS.md` § Lease-window schedule. DoRs are written when each milestone is ordered.

## M6.5 — Intent compiler (v0.7)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-152](ORD-152-T156-m65-intent-compiler.md) | T156 — intent parser + grounding dictionary, capability registry + ensure, typed plan + dry-run + undo, verification + report, `intent.plan/run` agent surface, `txn.<id>` record, licence policy | M6.5 | **done — verified** (development) | `6d0f459` | `t_9bd9d5b9` ✓ |

**M6.5 closed 2026-12-30** — `M6.5-RESULTS.md` (D290); 938 tests; `tests/M6.5-EXIT.md`. Carried: §8 `intent.*` builtins, facet variants, on-demand runners, leases in `intent.run`.

## M6.7 — Toolchains and grounding (v0.8)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-153](ORD-153-T157-m67-toolchains-grounding.md) | T157 — toolchain model + id + lock, baselines + extension families, capability providers, grounding pipeline (man/help/completions → tool card with per-field confidence), learning layer, artifact registry + gc | M6.7 | **done — verified** (development) | `55b6f74` | `t_5b5a7b59` ✓ |

**M6.7 closed 2026-12-30** — `M6.7-RESULTS.md` (D291); 952 tests; `tests/M6.7-EXIT.md`. Carried: `@providers` on `toolchain.<id>@capabilities`, nix/brew ensure only, man `.TP`/`.IP`, on-demand system probe, ext licences unknown.

## M7.5 — Dev domain (v0.10)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-154](ORD-154-T158-m75-dev-domain.md) | T158 — `dev` subdomains + toolset trees, OS baselines, `dev.lang` toolchain rows, `dev.files` views, `dev.db` default set, `dev.lsp`, `dev.edit` user/agent, `container` root domain, intent/capability routing through `dev.*` | M7.5 | **done — verified** (development) | `8216f01` | `t_c4a91262` ✓ |

**M7.5 closed 2026-12-30** — `M7.5-RESULTS.md` (D292); 966 tests; `tests/M7.5-EXIT.md`. Carried: ensure for dev.db only, OS baseline reported, container reads shell out, dev.files cwd views, lsp PATH probe.

## M5 — Machine coverage

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-155](ORD-155-T159-m5-machine-coverage.md) | T159 — zsh/bash/POSIX-sh adapters, shell load-order domain + endpoints, provider table (`providers.toml`), `pkg.nix` profile elements, `shell.default`/`pkg.default` on macOS + Debian (seed); TUI viewport (R24) deferred to the TUI family | M5 | **done — verified** (development) | `bc1a29f` | `t_b21e94d0` ✓ |

**M5 closed 2026-12-30** — `M5-RESULTS.md` (D293); 980 tests; `tests/M5-EXIT.md`. Carried: adapters not `Adapter` impls, ENV surfaces read-only, dash via bash adapter, `@resolved` facet absent; TUI (R24) deferred.

## M9.0 — The codex network (v0.13; SR-14, SR-15 — split into three orders)

| order | title | milestone | status | commit | kanban |
|---|---|---|---|---|---|
| [ORD-156](ORD-156-T160-m90a-network-foundation.md) | T160 — M9.0-A foundation: Ed25519 identity, roster CRDT, pairing, DRISL + CID, op protocol, iroh transport, `node` domain + auto-mount, signed caps catalog, grants, audit | M9.0-A | **done — verified** (development) | `5d9712d` | `t_9daae1d1` ✓ |

**M9.0-A closed 2026-12-30** — `M9.0-A-RESULTS.md` (D294); 991 tests; `tests/M9.0-A-EXIT.md`. Carried: iroh seam only (loopback TCP), 0600 key file (no Keychain/keyring), 10 of 34 ops served, `node.<alias>` caps+config only, `net remove`/`reauth` not exposed.
| [ORD-157](ORD-157-T161-m90b-dispatch-model-shares.md) | T161 — M9.0-B: dispatch + namespace overlays + model serving (`MODEL_*`, `models.serve`), `codex-share` (manifests, blobs, BLAKE3 block delta, modes, conflicts, mirror) | M9.0-B | **done — verified** (development) | `c8f031f` | `t_a0a33944` ✓ |
| [ORD-159](ORD-159-T163-m90c-iroh-home-mounts.md) | T163 — M9.0-C: real iroh transport, OS-keychain node keys, workspace sets + `codex home attach`, mounts (fuse3 / FSKit+FUSE-T), `net remove\|reauth\|leave` | M9.0-C | **queued** (seq 4) | — | — |
| [ORD-160](ORD-160-T164-m90d-federation-acceptance.md) | T164 — M9.0-D: libp2p federation (peering records; direct loopback; AutoNAT/relay/DCUtR carried), the 8-row M9.0 acceptance battery, adversarial + fuzz sweep | M9.0-D | **done — verified** (development) | `c7e0ce6` | `t_096b7841` ✓ |

**M9.0 complete 2026-12-31** — parts A (`5d9712d`), B (`c8f031f`), C (`4c1cb45` + iroh `33085cf`), D (`c7e0ce6`); `M9.0-EXIT.md`; D294–D298; 1021 tests. Carried: libp2p NAT traversal (AutoNAT/relay v2/DCUtR/rendezvous), live mounts with a driver, share AEAD revisit, model serving quotas (M3.5), Linux VM battery row.

## Overnight queue — owner-accepted sequence (2026-12-30/31)

Owner: "accept with your recommendation and order, order all the orders in the sequence and make
sure they finish. will check again in the morning." Sequence (each dispatched when the previous
one is verified and signed off):

| seq | order | task | milestone | status |
|---|---|---|---|---|
| 0 | [ORD-158](ORD-158-T162-ci-ubuntu-ensure-tests.md) | T162 — CI ubuntu leg: platform-aware ensure-chain tests (m65/m67/m75 CLI) | CI fix | **done — verified** `5087b3d`, CI run 52852634877 success | — | t_3bf1fd58 |
| 1 | [ORD-150](ORD-150-T154-config-palette-secrets-vault.md) | T154 — `codex config` palette + `.codex/.secrets` vault (+ keychain helper for ORD-159) | config/secrets | **done — verified** `2803d86`, 1007 tests, D296 |
| 2 | [ORD-159](ORD-159-T163-m90c-iroh-home-mounts.md) | T163 — M9.0-C: keychain keys, roster verbs, workspace sets / `home attach`, mounts (iroh row unmet → 2b) | M9.0-C | **done (partial) — verified** `4c1cb45`, 1011 tests, D297 |
| 2b | [ORD-159b](ORD-159b-T163b-m90c-iroh-transport.md) | T163b — iroh transport: stream abstraction + `IrohTransport` (dial-by-key, ticket, ALPN) | M9.0-C | **done — verified** `33085cf` (iroh 1.7.0); M9.0-C complete |
| 3 | [ORD-160](ORD-160-T164-m90d-federation-acceptance.md) | T164 — M9.0-D: libp2p federation, acceptance battery, adversarial/fuzz | M9.0-D | **done — verified** `c7e0ce6`, 1021 tests, D298 — **M9.0 complete** |
| 4 | [ORD-161](ORD-161-T165-sr13-nix-across-the-board.md) | T165 — SR-13: tree-sitter-nix reader, Nix host family, option parse | SR-13 | **done — verified** `2ea702f`, 1040 tests, D299 |
| 5 | [ORD-162](ORD-162-T166-m55-workspace.md) | T166 — M5.5: workspace (pane tree, PTY relay, micro-panes, bars, find, themes, ghost/popup) | M5.5 | **done — verified** `2a9fe47`, 1062 tests, D300 |
| 6 | [ORD-163](ORD-163-T167-m57-journal-bars-glyphs.md) | T167 — M5.7: journal, bars, glyphs, metrics | M5.7 | **done — verified** `5b291a6`, 1082 tests, D301 |
| 7 | [ORD-164](ORD-164-T168-m55b-depth-pointer-fonts-themes.md) | T168 — M5.5b: depth, pointer, fonts, themes | M5.5b | **done — verified** `12796f5`, 1095 tests, D302 |
| 8 | [ORD-165](ORD-165-T169-m59-planes-themes.md) | T169 — M5.9: planes, env chains, glyph grammar, 25 themes, 3-pane, location cursor | M5.9 | **done — verified** `8b53cb0`, 1106 tests, D303 — **TUI family complete** |
| 9 | [ORD-166](ORD-166-T170-convergence-a.md) | T170 — convergence A: Adapter impls, ENV writes, lang intent builtins, facets, on-demand runners, leases | convergence | **done — verified** `4bf8e59`, 1119 tests, D304 |
| 10 | [ORD-167](ORD-167-T171-convergence-b.md) | T171 — convergence B: ensure managers, man macros, licences, cache key, dev ensure, R178, R29, R23 | convergence | **done — verified** `eda9da8`, 1134 tests, D305 |
| 11 | [ORD-168](ORD-168-T172-m3-t142-codex-models.md) | T172 — M3 pre-work T142: `codex-models` + `OrtEmbedder` (CPU-only) | M3 T142 | **done — verified** `5dee4a7`, 1152 tests, D306 |
| 12 | [ORD-169](ORD-169-T173-release-hardening.md) | T173 — release hardening: cold-start budgets, release build/packaging, fuzzers, docs, S1 darwin capture | release | **done — verified** `f75c9b0`, 1157 tests, D307 — **queue complete** |

Decisions taken at ordering: TUI family starts now (D281 re-ratified for the family; `@desc`
surfaces carry a fallback until M3); T142 allowed before the lease ends per `M3-DoR.md` §5 (the
owner's acceptance of decisions 2–4); SR-13 implementation follows its existing spec fold
(record status → folded in ORD-161). M3 proper (T143–T146) runs when `cards-full` completes and
the GPU is free, alongside the tail of this queue.

**Overnight queue complete (2026-12-31, ~06:00)** — all 14 orders (seq 0–12 incl. 2b) delivered,
verified and signed off:
ORD-158 CI fix (`5087b3d`, CI run 52852634877 success) · ORD-150 config palette + vault
(`2803d86`, D296) · ORD-159 M9.0-C (`4c1cb45`, D297) · ORD-159b iroh (`33085cf`) · ORD-160 M9.0-D
(`c7e0ce6`, D298, **M9.0 complete**) · ORD-161 SR-13 (`2ea702f`, D299) · ORD-162 M5.5
(`2a9fe47`, D300) · ORD-163 M5.7 (`5b291a6`, D301) · ORD-164 M5.5b (`12796f5`, D302) · ORD-165
M5.9 (`8b53cb0`, D303, **TUI family complete**) · ORD-166 convergence A (`4bf8e59`, D304) ·
ORD-167 convergence B (`eda9da8`, D305) · ORD-168 T142 codex-models (`5dee4a7`, D306) · ORD-169
release hardening (`f75c9b0`, D307). Test suite 999 → **1157** passing (two pre-existing timing
flakes fixed: `upgrade_cli` wait_until, `daemon_cli` fixture start). Cold start 292 → **58.7 ms**.

**Post-queue CI (both legs green at `a192793`)**: after the release commit CI showed three
ubuntu-only items hidden by cache — `codex-secrets` macOS-only `Command` import ungated
(`35868d9`), `dev.baseline` empty on Linux (`std::env::consts::OS` matched no arm; now reads
`/etc/os-release`, `a192793`), and `mount --plan --json` emitting `candidates` only in the
no-driver shape (uniform now, `a192793`). Run 52904858627: macOS = ubuntu = docs = success.

## CLI & help restructure — owner-accepted (2026-12-31)

Owner design round (same day as the overnight queue closed): root = domains, no shortcuts.

**Owner decisions (agreed):**
- **Surfaces** first, each with a short: `i` tui · `e` eval · `s` script · `j` session · `m` mcp.
  Bare `codex` on a TTY loads the **eval REPL** (not the workspace); `codex tui`/`i` loads the
  workspace explicitly. Default overridable: config `cli.mode` (`repl|tui|help`), env
  `CODEX_CLI_MODE` (palette convention); non-TTY bare `codex` prints root help, exit 0.
- **Script mode first-class**: `codex path/to/file.codex [args…]`, `codex path/to/file [args…]`
  (extensionless; shebang stripped, or with no shebang fed into the eval loop), `codex script`/
  `s <file>`, `codex e -f <file>`, `codex run` kept as alias; `#!/usr/bin/env codex` works.
- **Domains** (7, pure domain — no root shortcut verbs; old names kept as hidden aliases):
  `graph` (get tree set rollback **plan** type fn context recall index cd pushd popd import;
  hidden tooling `seed switches embed`) · `act` (flattened: plan run verify report undo list slot
  contract — was `intent`/`slot`/`contract`) · `machine` (children **packages tools devenv
  containers providers**, was pkg/toolchain/dev/container/provider; graph addresses unchanged) ·
  `config` (palette + env/theme/fonts) · `net` (all verbs + mount/unmount/dispatch) · `daemon`
  (PRIMARY install uninstall status run; ADVANCED start stop restart upgrade unit load unload
  check segment sessions journal; SCHEDULES job/cron) · `trust` (secret agents audit elevated).
- **Help**: root Option A (name + verb column, tagline under; CONFIGURATION block at the end);
  `codex help` standard · `codex help <domain>` · `codex help all` (expanded: tooling + advanced);
  leaf `--help` keeps clap + `Reference:` footer; descriptions one sentence, no §/milestone refs.
- **Colour**: accented site `--accent` `#e8b16a` for names, near-white `#e9eef4` bold for
  commands, gray `#8b97a5` for captions/taglines/notes; NO_COLOR + non-TTY plain.
- **CONFIGURATION** block per page: shared flags/config keys/env that apply there, once.
- **Daemon unit naming**: launchd `dev.codex.engine.daemon` (LaunchAgent user / LaunchDaemon
  system — same label), systemd `codex-daemon.service`, OpenRC `codex-daemon`. System scope runs
  the daemon **as the installing user** (`UserName`/`GroupName` in the plist, `User=` in the
  unit) — no root:wheel artifacts in the user's home; elevation only for writing the unit and
  bootstrap; `daemon.mode = user|system` (`CODEX_DAEMON_MODE`).

| seq | order | task | status |
|---|---|---|---|
| 0 | [ORD-170](ORD-170-T174-cli-surfaces-eval-script.md) | T174 — the surfaces: `eval` + REPL, `script`, path-as-command, the default mode, the shorts | **done — verified** `1ae9d2f`, 1166 tests, D0308 |
| 1 | [ORD-171](ORD-171-T175-cli-domains-help.md) | T175 — the domains + the help: 7 domains, registry, renderer, descriptions, colour, CONFIGURATION | **done — verified** `10af75a`, 1177 tests, D0309 |
| 2 | [ORD-172](ORD-172-T176-daemon-domain-unit-naming.md) | T176 — the daemon domain: unit naming, the simple four, `--system` with the installing user, `daemon.mode` | **done — verified** `e61e8c0`, 1183 tests, D0310 |

## Post-172 block — owner-accepted (2026-12-31)

Owner: "follow the recommended sequence … and since we are going to do the rewrite make them
post-172 block … let everything fold into that arrangement from now on."

**Standing convention from ORD-171 on:** CLI paths in orders, tests, help text and docs use the
domain/surface arrangement (`codex graph …`, `codex act …`, `codex machine
packages|tools|devenv|containers|providers …`, `codex config …`, `codex net …`, `codex daemon …`,
`codex trust …`; surfaces `i/e/s/j/m`). Old spellings remain only as hidden compatibility
aliases and must not appear in new text. Every order below carries the note.

| seq | order | task | milestone | status |
|---|---|---|---|---|
| 0 | [ORD-173](ORD-173-T177-m3-t143-semantic-sidecar.md) | T177 — M3 T143: the semantic index sidecar (1-bit + int8, contract namespace, `E_INDEX_VERSION`, blue-green) | M3 | **done — verified** `119e957`, 1199 tests, D0311 |
| 1 | [ORD-174](ORD-174-T178-m3-t144-hybrid-recall-router.md) | T178 — M3 T144: hybrid recall + router (RRF k=60, classes, `--mode`, `degraded`) | M3 | **done — verified** `06c0781`, 1212 tests, D0312 |
| 2 | [ORD-175](ORD-175-T179-convergence-c.md) | T179 — convergence C: adapter registry, on-demand runners executed, `@chain/@doc/@values`, `unset`, `@providers`, dash | convergence | **done — verified** `46a05f5`, 1218 tests, D0313 |
| 3 | [ORD-176](ORD-176-T180-daemon-arbiter-leases.md) | T180 — the daemon arbiter: cross-process leases on the daemon socket, fencing token, fallback | daemon | **done — verified** `f3b2de1`, 1221 tests, D0314 |
| 4 | [ORD-177](ORD-177-T181-tui-wiring-a.md) | T181 — TUI wiring A: live sessions, journal recording, the session store, sampling loop | TUI | **done — verified** `2595026`, 1226 tests, D0315 |
| 5 | [ORD-178](ORD-178-T182-tui-wiring-b.md) | T182 — TUI wiring B: live lazygit, pointer, gradients, nerd-font tier, location cursor, real-terminal NFR | TUI | **done — verified** `26fee1d`, 1234 tests, D0316 |

**Gated queue (after the block).** Written, awaiting their gate:

| seq | order | task | milestone | status |
|---|---|---|---|---|
| 6 | [ORD-179](ORD-179-T183-m3-t145-semantic-eval.md) | T183 — M3 T145: evaluation and the gates (`eval/semantic/` + GATE.md, BM25 vs hybrid, p50 warm, idle RSS, `benches/M3.md`) | M3 | **done** `7bcf7d7`+`641d088` — G1 PASS (+21.66 pp), G2 PASS (20.9 ms), **G3 FAIL** (223.8 MB vs ≤60 MB) → gate fails as pre-stated; 1425 tests; D0326 |

**Post-172 CPU block (2026-12-31).** CPU-only orders while `cards-full` finishes: convergence D/E,
M3.5 part 1 (the CPU half), the M9.1 network remainder, release packaging. ORD-179 (T145) stays
gated on the extraction and is dispatched when it completes.

| seq | order | task | milestone | status |
|---|---|---|---|---|
| 7 | [ORD-180](ORD-180-T184-convergence-d.md) | T184 — convergence D: `codex-lang` intent verbs + graph-read builtin, the slot UI (ghost/popup, Enter-never), `net.addr.public` opt-in probe, `intent.<id>` facets | convergence | **done — verified** `783f0d4`, 1240 tests, D0327 |
| 8 | [ORD-181](ORD-181-T185-convergence-e.md) | T185 — convergence E: `dev.files` against the graph root, `dev.lsp.installed`, `os_dev_baseline` plan/execute, `pkg.search.<term>`, `@resolved` providers, env card probing, `bin.<cmd>.env` cells | convergence | **done — verified** `8c02dbf`, 1245 tests, D0328 |
| 9 | [ORD-182](ORD-182-T186-m35-part1-model-domain-cpu.md) | T186 — M3.5 part 1 (CPU half): `models` root, roster, enlist profiles, bindings + errors, the tuner + `why`, the `models/` folder | M3.5 | **done — verified** `1cc143c`, 1250 tests, D0329 |
| 10 | [ORD-183](ORD-183-T187-m91-network-across-hosts.md) | T187 — M9.1 part A: iroh relayed path + join across hosts, libp2p federation (AutoNAT/relay v2/DCUtR), roster gossip, `net remove|reauth`, node key in the keychain, `node.<alias>` domains | network | **done — verified** `fee0c40`, 1257 tests, D0330 |
| 11 | [ORD-184](ORD-184-T188-m91-shares-mounts-model-serving.md) | T188 — M9.1 part B: workspace shares + mirrors + blocks, live mounts (`home attach`), model serving + quotas, M9 exit + benches | network | **done — verified** `a1a6c03`, 1263 tests, D0331 |
| 12 | [ORD-185](ORD-185-T189-release-packaging.md) | T189 — release packaging: version + CHANGELOG, Homebrew formula, Linux bundle + systemd unit, install.sh, release-workflow dry-run | release | **done — verified** `c857ea2`, 1263 tests, D0332 |
| 13 | [ORD-186](ORD-186-T190-m35-eval-harnesses.md) | T190 — M3.5 part 2a: the eval harnesses — `eval/coding/` (codex-proficiency gate, D270) + `eval/models/` characterisation pipeline + `models bench` (built; model runs wait) | M3.5 | **done — verified** `c5f4a4d`, 1271 tests, D0333 |
| 14 | [ORD-187](ORD-187-T191-convergence-f-platform-seams.md) | T191 — convergence F: lease renewal heartbeat, `daemon upgrade --system`, `codex-elevated` install, SOPS interop, Linux Secret Service backend, audit fsync batching | convergence | **done — verified** `7cc8207`, 1278 tests, D0334 |
| 15 | [ORD-188](ORD-188-T192-hardening-fuzz-drisl-flake.md) | T192 — hardening: fuzz the network parsers (DRISL, tickets, share manifest, dispatch), the DRISL float decision, the pty flake | hardening | **done — verified** `9bbe4da`, 1286 tests, D0335 |
| 16 | [ORD-189](ORD-189-T193-m35-transcript-runner.md) | T193 — M3.5 part 2b prep: the transcript runner (`codex models run`), the runner→transcript→scorer→score-record pipeline, the task set grown to ≥16 | M3.5 | **done — verified** `0c6bab0`, 1295 tests, D0336 |
| 17 | [ORD-190](ORD-190-T194-mount-fuset-helper.md) | T194 — the FUSE-T mount helper (`codex-mount-fuse`), the live mount on this host, `home attach` mounted; Phase 1 of 2-R100 | M9.1 | **done — verified** `83cc062`, 1302 tests, D0337 |
| 18 | [ORD-191](ORD-191-T195-mountd-rpc-conformance.md) | T195 — `codex-mountd` (the mount daemon + local RPC), the capability model, the conformance suite, the `home` source; the FUSE helper becomes a thin RPC client | M9.1 | **done — verified** `6f191dc`, 1322 tests, D0338 |
| 19 | [ORD-192](ORD-192-T196-mount-sources-graph-control-fs.md) | T196 — the mountable sources: `graph` (the control filesystem, writes through `codex set`), `sessions`, `seed`, `models`, `claims`; `MountSpec` in the graph | M9.1 | **done — verified** `4e9babf`, 1342 tests, D0339 |
| 20 | [ORD-193](ORD-193-T197-macos-adapter-bakeoff.md) | T197 — the macOS adapter bake-off: FUSE-T (nfs, fskit), `fuser` + macFUSE FSKit, `fuser` macos-nfs — measured, default by presence | M9.1 | **done — verified** `759e60a`, 1345 tests, D0340 |
| 21 | [ORD-194](ORD-194-T198-mount-9p-adapter.md) | T198 — the 9P2000.L export adapter (Linux `v9fs`, no FUSE) — the Plan 9 lineage as an adapter of the same core | M9.1 | **done — verified** `f44481f`, 1351 tests, D0341 |
| 22 | [ORD-195](ORD-195-T199-engine-split-codexd.md) | T199 — the engine split: `codex-daemon` crate + `codexd` binary, the CLI dependency guard, the versioned protocol handshake, before/after sizes | M9.5 | **part 1 done** `75e2d99`, 1363 tests, D0342 — guard carried → ORD-200 |
| 23 | [ORD-196](ORD-196-T200-surfaces-client.md) | T200 — the surfaces on `codex-client` and `codex-workspace` (the workspace front, its own binary; `codex i` / `--interactive`) | M9.5 | **done — verified** `7207cd6`, 1376 tests, D0343 |
| 24 | [ORD-197](ORD-197-T201-engine-autonomy.md) | T201 — the engine's autonomy: unit runs `codexd`, socket activation, roles status, SIGHUP reload, idle policy, upgrade handoff | M9.5 | **done — verified** `443b436`, 1385 tests, D0344 |
| 25 | [ORD-198](ORD-198-T202-repl-ergonomics.md) | T202 — the REPL binary, pythonic/julia-shaped: flags, env, startup file, REPL commands, args, exit codes; `codex desk` naming | M9.5 | **done — verified** `f55f5e5` + `19ae2db` (−`--inspect`), 1401 tests, D0345 |
| 26 | [ORD-199](ORD-199-T203-codex-home.md) | T203 — the codex home: one root `~/.codex` (`CODEX_HOME`), the §6.3 subtree layout, `codex home path\|size\|prune\|migrate` | M10 | **done** `38bab60` — 1445 passed, D0347, exit A1–A4 PASS |
| 27 | [ORD-200](ORD-200-T204-cli-verb-seam.md) | T204 — the CLI verb seam: `codex <verb>` execs `codexd <verb>`, the heavy verb modules move to `codex-daemon`, the mount adapters as hidden `codexd` subcommands, `tools/guard/cli-deps.sh` + CI blocking guard | M9.5 | **done** `df2405b` — 1445 passed, D0349; codex 80.25 → **19.96 MB**, codexd 3.57 → 78.07 MB, `codex get` p95 64.3 → 43.9 ms; guard ok (521 crates) |
| 28 | [ORD-201](ORD-201-T205-macfuse-row-remeasured.md) | T205 — the macFUSE FSKit row re-measured (extension enabled): numbers into `benches/M9.md`, capability matrix, verdict | M9.9 | **done** `cab0194` — 1445 passed, D0350 |
| 29 | [ORD-202](ORD-202-T206-models-root.md) | T206 — the models root: `models.dir`/`CODEX_MODELS_DIR`, `codex models paths\|relocate\|verify\|prune` (hash-verified move, config switch, prune; refetch fallback) | M9.8 | **done** `9365f56` — 1421 tests, D0351; row 5 partial: data/ symlinks kept (gitignored) |
| 30 | [ORD-203](ORD-203-T207-nfs-default.md) | T207 — U1 the NFSv4.1 default (both OS) + the transport matrix bench | M10.1 | **done** `d88f2e0`+`34fa527` — 1448 passed, D0352; Linux NFS leg not run on this host (CI only) |
| 31 | [ORD-204](ORD-204-T208-srv-registry.md) | T208 — U2 the `srv` registry (Plan 9 /srv): IDL entries, control FS, `codex srv` | M10.2 | **done** `4fcd814` — 1456 passed, D0353 |
| 32 | [ORD-205](ORD-205-T209-job-digest-placement.md) | T209 — U3 job digest + action cache + placement (provenance) | M10.3 | **done** `3a0a371` — 1466 passed, D0354 |
| 33 | [ORD-206](ORD-206-T210-answer-store.md) | T210 — U3b the answer store: same question → same answer, pins, tiers, share | M10.4 | **done** `af81fd6` — 1484 passed, D0355 |
| 34 | [ORD-207](ORD-207-T211-srv-cpu.md) | T211 — U4 `srv/cpu`: a remote session on a peer (PTY, lease, transcript in graph) | M10.5 | **done** `27de121` — 1490 passed, D0356; carried: sessions in process, no resize, no SIGINT trap |
| 35 | [ORD-208](ORD-208-T212-capability-handoff.md) | T212 — U5 capability handoff: a scoped srv handle to a third peer (grant chain) | M10.6 | **done** `0ff2887` — 1497 passed |
| 36 | [ORD-209](ORD-209-T213-process-model-tuning.md) | T213 — process model tuning: host+model+engine facts → knob profile with Pareto set and fallbacks | M10.7 | **done** `33eb745` — 1509 passed |
| 37 | [ORD-210](ORD-210-T214-m35-part2-measured.md) | T214 — E1 M3.5 part 2 measured runs (coding gate on a real model, characterisation, tuner) | M3.5 | **done** `cb20e7f` — 1511 passed |
| 38 | [ORD-211](ORD-211-T215-qwen4-35b-assessment.md) | T215 — E2 the unsloth Qwen4-35B assessment (run from /Volumes/ext/models/qwen4-35b) | eval | **blocked** `f198604` — IQ2_S GGUF split 1 of 2, shard 00002 absent (unblocking in ORD-214 continuation) |
| 39 | [ORD-212](ORD-212-T216-embedders-rerankers.md) | T216 — E3a embedders, thorough: candidate matrix + licence ledger, frozen own query set, recall/MRR/nDCG, levers, ceiling + long-run pick | eval | **done** `ae28481` — 5 embedders measured (+ wave-2 runs in the T218 tree), 1511 passed |
| 40 | [ORD-213](ORD-213-T217-model-caps-probes.md) | T217 — E4 MODEL_CAPS probes (tools, grammar, context, throughput) with provenance | eval | **done** `d412667` — caps from measurement with provenance (qwen3.5-2b ctx 32768 pp512 548.1 tg128 38.9 t/s RSS 1499 MB; qwen3.5-4b 3036 MB; qwen4-35b-a3b ctx 16384 RSS 12226 MB); `codex models caps <id>`; placement unions caps; `E_NOT_MEASURED` |
| 41 | [ORD-214](ORD-214-T218-rerankers-stack.md) | T218 — E3b rerankers + the two-stage stack: licence ledger, rerank top-50 of best embedder and of the incumbent, lift, ceiling, long-run pick | eval | **done** `f0d7201` — Qwen3-Reranker 0.6B lifts nDCG@10 .5801→.6235 (qwen3 list), .4451→.5697 (incumbent); fallback gte-reranker-modernbert-base; llama.cpp BERT cross-encoders degraded (recorded); D0363 |
| 42 | [ORD-215](ORD-215-T219-engine-floors-g3-rebaseline.md) | T219 — engine floors + the G3 re-baseline measurement: ORT arena-off / 1-thread / sidecar-idle floors, G3a (floor + 64 MiB) and G3b (unload ≥ 60 %) | M3 | **done** `085173e` — CPU-only EP pinning adopted (floor 531.9→209.3 MB, p50 20.91→9.20 ms); **G3a PASS** 267.3 ≤ 273.3; **G3b FAIL** 0.02 % → recorded miss, no threshold moved |
| 43 | [ORD-216](ORD-216-T220-evaluation-completion.md) | T220 — the evaluation completion wave: Inkling-2-Mini measured, the unmeasured embedders/rerankers, LLM wave-3 (2–4B, 35B peers), the enlistment roster (protocol D0366) | eval | **partial** `10bedff`+`fd549d2` — roster 2027-01-02.1 (38 models: 5 kept + 1 candidate + 32 enlisted); engines on M1: Splash 1.9.3 refuses (GPU family 9/M3+), Strata 0.1.101 serves Inkling ≈5.1 t/s e2e (7.6 marginal ≈ llama.cpp 7.49); open: 8 embedders, 8 rerankers, LLM wave-3 + 35B peers, Strata/Qwen4, Inkling variants → continuation |

**Block closed (2026-12-31).** ORD-173…ORD-178 all verified. **After this block** (gated): M3 T145
(evaluation + gates — needs the finished card descriptions and a GPU-free host) and T146 (M3
exit); then M3.5 (the model domain, `M3.5-DoR.md` A–H — GPU-free). Extraction at 2026-12-31:
`cards-full` 3,042 / 3,539, 497 left, ETA ~17 h.

| 44 | [ORD-217](ORD-217-T221-embedder-deep-dive.md) | T221 — embedder deep-dive (owner order): the top class on the MTEB-inspired board, semantic interoperability tests | eval | **done** `f0d7201` — voyage-4-nano best balanced (R@10 .6705, nDCG@10 .6085, STS .871, Cohen d 1.63); e5-large/Nomic v2 at 384 chars highest raw (.683/.680); cross-model embeddings not interoperable (.03–.11); D0368 |
| 45 | [ORD-218](ORD-218-T222-moe-cache-tuning.md) | T222 — the MoE cache tier: measure `--moe-cache-fit` / `--moe-cache-mib` on Qwen4-35B-A3B and Inkling-2-Mini, then wire it as a tuner dimension with fallback (D0369) | eval + tuner | **queued** |
