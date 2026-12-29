---
id: "R314"
type: "req"
title: "The claim record carries subject, predicate, typed value (`absent` is a value), qualifiers"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "2-R63"
refs: []
---

The claim record carries subject, predicate, typed value (`absent` is a value), qualifiers, source (tier + record), method, confidence, status (`active`/`superseded_by`/`conflict(group)`/`proposed`); a change is a new claim plus a status change, never a delete; a re-run adds 0 (§33.4)
