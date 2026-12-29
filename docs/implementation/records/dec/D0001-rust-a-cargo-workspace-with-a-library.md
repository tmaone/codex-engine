---
id: "D1"
type: "dec"
title: "Rust; a cargo workspace with a library core, a daemon, thin clients (CLI, TUI, MCP bridge)"
status: "agreed"
defined_in: "§E.0"
status_cell: "agreed (r12)"
reason: "Dual frontends over one live state; watchers/index/jobs need a long-lived owner; the daemon is optional for one-shot reads. **Revised v0.2 → D21**: per-machine daemon, not per-user"
reversal: "If in-process-only embedding proves sufficient, drop the daemon; cost is a watcher per client and no shared cache"
refs: ["16.12", "M.3"]
---

Rust; a cargo workspace with a library core, a daemon, thin clients (CLI, TUI, MCP bridge)
