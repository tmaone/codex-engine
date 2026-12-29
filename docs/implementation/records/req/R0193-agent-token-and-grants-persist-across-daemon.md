---
id: "R193"
type: "req"
title: "Agent token and grants persist across daemon restart, upgrade, lost connection and client "
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "C77"
refs: []
---

Agent token and grants persist across daemon restart, upgrade, lost connection and client restart; handshake is not repeated on reconnect; re-auth only on unknown/expired/revoked token (§19.2)
