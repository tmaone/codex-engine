---
id: "NFR22"
type: "nfr"
title: "Restore after handover (C17)"
status: "agreed"
defined_in: "§C"
target: "the terminal is left in a valid state after any exit path: normal exit, child killed, our process panicked, our process received SIGTERM"
measured_at: "scripted kill at each stage, then `stty sane` check and a fresh TUI start"
refs: ["21.5", "M.5"]
---

Restore after handover (C17) — the terminal is left in a valid state after any exit path: normal exit, child killed, our process panicked, our process received SIGTERM
