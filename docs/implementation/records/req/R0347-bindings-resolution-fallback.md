---
id: "R347"
type: "req"
title: "Binding cells (function → class → local default → default), targets `<id>@<variant>` or `node.<alias>.models…` or `none`; unenlisted target is `E_MODEL_NOT_ENLISTED`, remote-down falls back to the local default (degraded) or `E_MODEL_UNAVAILABLE`"
status: "folded"
defined_in: "§30.15"
priority: "P0"
status_cell: "SR-16"
refs: ['30.15', '30.17', '17.3']
---

Bindings: `models.<class>.<function>.default` → `models.<class>.default` → `models.local.default` → `models.default`; a target is `<id>@<variant>`, a remote `node.<alias>.models.<class>[.<function>]`, or `none`. Resolution never substitutes silently: a target not enlisted → `E_MODEL_NOT_ENLISTED` (hint enlist); a remote target whose node is unavailable → fallback to `models.local.default` when bound (`coverage = degraded`) else `E_MODEL_UNAVAILABLE`. `models.<class>.local_only = true` refuses remote targets.
