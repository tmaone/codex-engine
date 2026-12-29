---
id: "NFR48"
type: "nfr"
title: "Daemon handoff (C53c)"
status: "agreed"
defined_in: "§C"
target: "drain ≤ 60 s default; ready ≤ 10 s; health ≤ 5 s; client reconnect ≤ 30 s; job output never lost (journal file)"
measured_at: "fault injection at each step"
refs: ["M.5"]
---

Daemon handoff (C53c) — drain ≤ 60 s default; ready ≤ 10 s; health ≤ 5 s; client reconnect ≤ 30 s; job output never lost (journal file)
