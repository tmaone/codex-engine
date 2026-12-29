---
id: "NFR37"
type: "nfr"
title: "Env writes (C45)"
status: "agreed"
defined_in: "§C"
target: "`launchctl` is called only after explicit consent; no write ever targets `/etc`; a failed write leaves the previous value and says so"
measured_at: "audit log review; fault injection"
refs: []
---

Env writes (C45) — `launchctl` is called only after explicit consent; no write ever targets `/etc`; a failed write leaves the previous value and says so
