---
id: "R346"
type: "req"
title: "Enlistment and named profiles (minimal|standard|full); `models.coverage.<function>` reports ok|degraded|off; the engine stands with no model"
status: "folded"
defined_in: "§30.15"
priority: "P0"
status_cell: "SR-16"
refs: ['30.15', '30.6']
---

`codex models enlist <id>[@<variant>]` ensures/verifies the asset and marks `models.enlisted.<id>`; `--profile minimal|standard|full` enlists a named set (`minimal`: language `parse` only → semantic tier off, `models.coverage.embedding = "off"`; `standard`: + companion + embeddings; `full`: + coding + rerank + thorough/ultra rungs). `models.coverage.<function>` is `ok|degraded|off`; with no model enlisted the engine still works on the gates, the lexical/fuzzy path and the REPL.
