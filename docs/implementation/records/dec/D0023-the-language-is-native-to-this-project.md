---
id: "D23"
type: "dec"
title: "The language is native to this project: one AST, one evaluator (`codex-lang`), functions a"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C3 reversed D2. An embedded engine's value model is not ours (cells, facets, nodes), so every operation would be a conversion; the evaluator is small because the work is in the graph"
reversal: "If the language grows control-flow/typing needs beyond a tree-walker (generics, modules), revisit embedding"
refs: ["3.u2", "8.0", "B.3", "E.0", "F", "M.3", "M.6"]
---

The language is native to this project: one AST, one evaluator (`codex-lang`), functions as nodes; no embedded engine (Rhai stays available for scripted extensions only)
