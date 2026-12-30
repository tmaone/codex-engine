---
id: "R352"
type: "req"
title: "`codex models bench <id>[@<variant>] [--suite compat,speed,quality,combo] [--json]` runs the same probes on the host and writes `state/models/bench/<id>.json`; `--combo <profile|binding set>` benches a combination; explicit, time-bounded, audited, never changes a binding"
status: "folded"
defined_in: "§30.18"
priority: "P0"
status_cell: "SR-16 addendum"
refs: ["30.18"]
---

The engine side: `codex models bench <id>[@<variant>] [--suite compat|speed|quality|combo] [--json]` runs the probes on this host and writes a characterisation record under the state dir; `codex models bench --combo <profile|binding set>` benches a combination (resolution, resident memory vs tier, parse/semantic latency and quality, degradation); a run is explicit, time-bounded and audited and never silently changes a binding; the tuner (`models.tuning`) is complemented with measured numbers.
