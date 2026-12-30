---
id: "D275"
type: "dec"
title: "Typed call refusal before spawn: Host::switch_table seam (codex-lang has no codex-graph dependency), SwitchSpec/SwitchTable/SwitchType; E_TYPE (wrong type, switch + expected type named) and E_VALIDATION (unknown long switch); spawn probe asserted; M2.5 sign-off (R33, R35, R36, R37)"
status: "agreed"
defined_in: "Annex D"
reason: "M2.5-RESULTS.md"
refs: ["27.3", "8.6", "J.1"]
---

`codex-lang` gains a defaulted `Host::switch_table(&self, bin) -> Option<SwitchTable>` seam; the
graph attaches the derived store to the `bin` mount. In the call path a `bin.<name>(kwargs…)` call
is checked before `Host::run_external`: wrong `value_type` → `E_TYPE` naming the switch and the
expected type; unknown long switch when a table exists → `E_VALIDATION` naming binary and switch;
a binary without a table keeps the previous untyped path. Tests assert **no process spawned** on a
refusal (spy/probe binary). M2.5 closed 2026-12-30: 757 tests green; `tests/M2.5-EXIT.md`; R33,
R35, R36, R37 closed; carried: zsh/bash adapters (M5), TUI prompt wiring (M5.5+), switch tables
top-30 only, `@help` first line only.