---
id: "D279"
type: "dec"
title: "Upgrade handoff: `daemon check`; prepare (upgrade.json generation/prev/new), drain (E_RETRY retry_after_s 1, reads served, checkpoint at budget), handoff.json {generation, from_pid, to_binary, jobs:[{job_id, seq}]}, direct-spawn `daemon run --adopt`, verify (≤10 s ready, ≤5 s health, schema epoch ≥), rollback `E_UPGRADE_ROLLED_BACK`, commit (generation+1, two generations, handoff removed); minimal work/journal seam is scaffolding for the M6 job ledger"
status: "agreed"
defined_in: "§18.5"
reason: "M7.0-RESULTS.md (ORD-139)"
refs: ["18.5"]
---

Jobs: socket `work {steps, step_ms}` writing `state/journal/<job_id>.jsonl` (`{"seq":n,"text":…}`,
fsync per line) + `<job_id>.meta.json` sidecar so adoption works across generations;
`work_status`, `job_output(since)`; checkpoint record `{"checkpoint":true,"seq":S}`, resume at
S+1; foreground jobs are checkpointed at the drain budget, never cut. Path taken: direct spawn
(macOS/VM live checks without a manager) — supervisor-owned socket + SCM_RIGHTS handoff not
implemented (carried, R137 partial). `--print` touches nothing; `--json` {ok, from_pid, to_pid,
generation, drained, adopted, rolled_back, duration_ms}.