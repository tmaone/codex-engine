---
id: "NFR24"
type: "nfr"
title: "Journal crash (C25)"
status: "agreed"
defined_in: "§C"
target: "at most the last batch (≤ 250 ms of non-commit steps) lost; the readable prefix is always valid JSONL; recovery is deterministic"
measured_at: "SIGKILL at random points; `session check` reports one truncation"
refs: []
---

Journal crash (C25) — at most the last batch (≤ 250 ms of non-commit steps) lost; the readable prefix is always valid JSONL; recovery is deterministic
