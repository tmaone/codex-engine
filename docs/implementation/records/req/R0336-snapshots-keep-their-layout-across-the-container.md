---
id: "R336"
type: "req"
title: "Snapshots keep their layout across the container → VM move (`data/programs/`, `data/system"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "32 §4"
refs: []
---

Snapshots keep their layout across the container → VM move (`data/programs/`, `data/system/`, `data/packages/`), with `_snapshot.json` gaining `source: vm`, `pin`, `capture_date`, so cards, docs parser, graph builder and claims read them unchanged (§34.9)
