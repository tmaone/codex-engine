---
id: "D15"
type: "dec"
title: "Agent identity is a token in a per-agent file; grants per root/op; read-only default; conf"
status: "agreed"
defined_in: "§E.0"
status_cell: "agreed (r12)"
reason: "V41/V43/V57: MCP annotations are untrusted hints and consent is the host's; the server must enforce; V45's filesystem server shows one-shot confirmation that \"counts once, and only for the entry the question named\""
reversal: "None foreseeable"
refs: ["19.2", "23.0", "F", "M.5", "M.7"]
---

Agent identity is a token in a per-agent file; grants per root/op; read-only default; confirm tokens bound to (agent, path, base hash, plan hash, ≤10 min), one-shot; audit every attempt; confirmation requested through elicitation, never form-mode secrets
