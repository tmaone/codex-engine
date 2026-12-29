---
id: "D17"
type: "dec"
title: "Never a root daemon; `codex-elevated` through sudo with an argv allowlist"
status: "agreed"
defined_in: "§E.0"
status_cell: "agreed (r12)"
reason: "Least privilege; SIP blocks even root for some paths (V35), so a root daemon would still face refusals"
reversal: "If a distribution requires a system service, a separate opt-in unit with the same allowlist"
refs: ["19.7", "24.8", "6.2", "M.5"]
---

Never a root daemon; `codex-elevated` through sudo with an argv allowlist
