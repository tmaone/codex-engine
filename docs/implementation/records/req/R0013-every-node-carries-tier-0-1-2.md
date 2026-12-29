---
id: "R13"
type: "req"
title: "Every node carries `@tier` ∈ {0,1,2}. T1 content is *additive*: a Homebrew binary appears "
status: "folded"
defined_in: "§B.1"
priority: "P0"
status_cell: "binding T5"
refs: ["D", "G.1", "G.2"]
---

Every node carries `@tier` ∈ {0,1,2}. T1 content is *additive*: a Homebrew binary appears as `bin.pkg.brew.<name>` and as a `$PATH` entry, both present, distinguished by tier and `@manager`
