---
id: "D280"
type: "dec"
title: "Session journal + `session.open|append|resume|list` (seq continuous across restarts; resume replays the gap; since beyond last → E_VALIDATION), `codex daemon sessions|journal`; M7.0 sign-off: all five exit criteria PASS (real launchd + systemd 259 VM), R132–R147 with recorded partials"
status: "agreed"
defined_in: "Annex D"
reason: "M7.0-RESULTS.md"
refs: ["18.5", "22"]
---

`state/journal/session-<id>.jsonl` records `{seq, ts, kind, text}` (0600, append, fsync per
record); reopen continues the seq; new daemon reads the journal file. `codex daemon journal <id>
--since N` reads files directly (daemon down OK). M7.0 closed 2026-12-30: 790 tests; `tests/
M7-EXIT.md`; live checks macOS launchd + `codex-ubuntu-26.04` systemd. Carried: WatchdogSec/
sd_notify (R135), supervisor socket/SCM_RIGHTS (R137), --system elevation (M6), policy-only
R139, `uninstall --purge`, R146/R147 TUI, OpenRC print-only, M6 job ledger.