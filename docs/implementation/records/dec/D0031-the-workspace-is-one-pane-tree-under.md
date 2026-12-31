---
id: "D31"
type: "dec"
title: "The workspace is one pane tree under two bars and above a modal layer; panes are views of "
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C18, C19: panes must behave as one system — focus by direction, resize, docked micro-panes — which a tmux-as-backend cannot give (§21.2)"
reversal: "If a second workspace (tabs) is needed, the tree becomes a tab's root; do not add a second tree"
refs: ["21.2", "G.1", "M.3"]
---

The workspace is one pane tree under two bars and above a modal layer; panes are views of cells (or of a hosted program / a job), and the only state that is not a cell is a host pane's terminal model
