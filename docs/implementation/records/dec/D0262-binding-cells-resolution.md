---
id: "D262"
type: "dec"
title: "Binding cells and resolution order; targets local id@variant / node path / none; unenlisted → E_MODEL_NOT_ENLISTED; remote-down → local fallback or E_MODEL_UNAVAILABLE; local_only per class; parse stays local by default"
status: "agreed"
defined_in: "§30.15"
reason: "SR-16"
refs: ['30.15', '30.17', '17.3']
---

Resolution: `models.<class>.<function>.default` → `models.<class>.default` → `models.local.default` → `models.default`. No silent substitution; `models.<class>.local_only = true` refuses remote targets; the parse hot path is local by default (sub-100 ms budget).
