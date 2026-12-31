---
id: "D88"
type: "dec"
title: "Config changes are messages; restarts are for binary updates only; supervision: KeepAlive."
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C53b"
reversal: "If reload of a file is needed, watch it; notify-reload exists where wanted"
refs: ["M.5"]
---

Config changes are messages; restarts are for binary updates only; supervision: KeepAlive.SuccessfulExit=false + ThrottleInterval≥10, Restart=on-failure + WatchdogSec
