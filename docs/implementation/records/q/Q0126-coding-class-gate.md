---
id: "Q126"
type: "q"
title: "What exactly is the `coding` class gate — which eval set (`eval/coding/`), which tasks (generate/edit/terminal), what threshold — for a coding model to be adopted?"
status: "open"
defined_in: "§30.14"
refs: ["30.14", "32.8"]
---

The language class reuses the §32.8 ladders; embedding and rerank reuse §26.8. The `coding` class
needs its own gate: a task set (generate, patch/edit, terminal command synthesis; scored against
tests or expected values, never a model's judgement), thresholds and the harness under
`eval/coding/`. Proposed in 2-R98; the owner's threshold call is open.
