---
id: "R135"
type: "req"
title: "Supervision: `KeepAlive.SuccessfulExit=false` + throttle, `Restart=on-failure` + `Watchdog"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "C53b"
refs: ["G.1", "M.5"]
---

Supervision: `KeepAlive.SuccessfulExit=false` + throttle, `Restart=on-failure` + `WatchdogSec`, `supervise-daemon`; config/toolchain/index changes never restart the daemon (§18.4)
