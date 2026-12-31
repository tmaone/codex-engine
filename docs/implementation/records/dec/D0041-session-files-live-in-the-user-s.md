---
id: "D41"
type: "dec"
title: "Session files live in the user's state dir (`~/.local/state/codex/sessions/YYYY/MM/DD/<hhm"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C25: \"home folder, or cwd … this needs to be decided\""
reversal: "If project-local is what users want by default, flip the default; the path is in the card either way"
refs: ["22.3", "M.6"]
---

Session files live in the user's state dir (`~/.local/state/codex/sessions/YYYY/MM/DD/<hhmm>-<ulid>.session`, 0600); optional project-local `.codex/sessions/` per config or `session new --here`
