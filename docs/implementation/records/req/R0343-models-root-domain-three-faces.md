---
id: "R343"
type: "req"
title: "The `models` root domain (17th root): adopted roster, enlisted set, bindings, plus computed tuning/coverage/effective views"
status: "folded"
defined_in: "§30.13"
priority: "P0"
status_cell: "SR-16"
refs: ['30.13', '7.5']
---

A `models` root domain (the 17th registered root, §7.5) exposes three faces of a model — `models.adopted.<id>` (the tested roster, shipped read-only in the seed), `models.enlisted.<id>` (what this host has verified and enabled), and the bindings (`models.<class>.<function>.default`, `models.<class>.default`, `models.local.default`, `models.network.default`, `models.default`) — plus computed `models.host.*`, `models.tuning.<id>`, `models.coverage.<function>` and `models.effective.<class>.<function>`.
