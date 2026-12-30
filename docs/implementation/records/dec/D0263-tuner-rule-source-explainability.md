---
id: "D263"
type: "dec"
title: "The tuner derives the profile from sys facts + the variant fit record starting from the measured §30.7 profile; cached in state, versioned, audited, overridable; `--measure` pins a measured profile"
status: "agreed"
defined_in: "§30.16"
reason: "SR-16"
refs: ['30.16', '30.7']
---

Largest fitting variant, then the knobs (ctx, threads, batch, GPU layers, MoE placement and caches, engram ssd|ram) from measured presets; `source` records derived|measured|user; a change mints `tuning_version` and is audited; the tuner never silently raises precision or moves a table back to RAM.
