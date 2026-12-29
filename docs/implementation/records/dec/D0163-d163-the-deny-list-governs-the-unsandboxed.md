---
id: "D163"
type: "dec"
title: "D163 — the deny list governs the unsandboxed sweep only. A sandboxed pass (macOS seatbelt "
status: "agreed"
defined_in: "§R"
status_cell: "agreed"
refs: []
---

**D163 — the deny list governs the unsandboxed sweep only.** A sandboxed pass (macOS `seatbelt`
with `deny file-write*` + `deny network*`, canary-gated) is the one place deny-listed programs may
be invoked: 107 denied → 1,070 probes, 89 ran, 72 help-like, 7 refused (setuid), 11 SIGKILLed,
19 timeouts, 0 sandbox-unavailable. The gate exemption is `/dev/null` only.
