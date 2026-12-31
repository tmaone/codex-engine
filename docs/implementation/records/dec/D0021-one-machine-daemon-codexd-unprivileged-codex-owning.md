---
id: "D21"
type: "dec"
title: "One machine daemon (`codexd`, unprivileged `_codex`) owning the broker, the T0 cache/index"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C4's objection: per-user daemons duplicate the only heavy thing (the model and the identical T0 corpus). Chosen over the sshd pattern (root controller forking per-user workers) because root would reintroduce a privileged listener and macOS has no per-thread credential switch"
reversal: "If the broker hop shows up in latency (embed p50 > +5 ms) or the ops cost of two processes outweighs the memory saved on ≤2-user machines"
refs: ["19.9", "3.u2", "6.2", "E.0", "M.2", "M.5", "M.6"]
---

One machine daemon (`codexd`, unprivileged `_codex`) owning the broker, the T0 cache/index and package metadata; one light session worker per active user; a `personal` mode where both collapse into one process
