---
id: "D287"
type: "dec"
title: "M6 decisions: `jobs` root domain mounted from `jobs.toml` + `jobs.d` drop-ins; cron scheduler runs inside the codex daemon (60 s tick, `RunHook` for audit); job runs append `job.run` records to the hash-chained audit log; `codex-elevated` allowlist in `elevated.toml`; seed reproducibility via `codex seed check` and the `@daily` `seed-build` job"
status: "agreed"
defined_in: "Annex D"
reason: "M6-RESULTS.md (ORD-148, T153)"
refs: ["7.5", "16.2", "19.6", "19.7", "28", "13.9"]
---

M6 closed 2026-12-30: 889 tests; `tests/M6-EXIT.md`; `benches/M6.md`. Jobs are nodes under the
`jobs` domain (`@last_run`, `@next_run`, `@status`, `@last_result`, `@schedule`); cron parses
5-field expressions plus macros and intervals and runs as a thread inside `codex daemon run`;
results land in the audit log (`op: job.run`, `agent: job|cron`); `codex-elevated` executes only
allowlisted operations. Carried: reranker flag (M3/M3.5), R29 (M6.5/M6.7), R23 verb-sequence
body (language work).
