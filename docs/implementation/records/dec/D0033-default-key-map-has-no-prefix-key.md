---
id: "D33"
type: "dec"
title: "Default key map has no prefix key — `Alt+hjkl` focus by direction, `Tab` next pane in nati"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C18: tmux's prefix is the barrier; a map must be learnable with no setup, and never eat a keystroke the program expects. The research (cli annex §A.2) says a no-prefix map alone is not deliverable everywhere"
reversal: "If the probe is wrong often enough to annoy, make the preset the default and the Alt map the opt-in"
refs: ["21.3"]
---

Default key map has no prefix key — `Alt+hjkl` focus by direction, `Tab` next pane in native panes, typing and `Ctrl+C` pass through to the focused program, `Ctrl+\` quotes the next key, `Ctrl+g` locks; global keys are only those a program cannot reasonably claim — **and** a startup probe enables the `Ctrl+b` prefix preset when Alt or `Ctrl+arrows` are not delivered (macOS Mission Control owns `Ctrl+arrows`; Terminal.app's Option is not Meta by default)
