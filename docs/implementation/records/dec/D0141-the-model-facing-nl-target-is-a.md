---
id: "D141"
type: "dec"
title: "The model-facing NL target is a **bounded IntentFrame**: `objects ≤ 2`, `candidates ≤ 2`, "
status: "agreed"
defined_in: "§O.1"
status_cell: "agreed"
refs: ["30.5"]
---

The model-facing NL target is a **bounded IntentFrame**: `objects ≤ 2`, `candidates ≤ 2`, `maxLength` on every string, `minLength: 1` on required strings, no recursion, compact serialisation; the worst-case accepted document must fit inside `max_tokens` computed from the grammar. `Contract<Skeleton>` remains a code-side ADT and is never emitted by the LLM (§30.5).
