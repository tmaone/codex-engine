---
id: "D32"
type: "dec"
title: "Hosting: relay is the default (pty + emulator model rendered into the pane), full-screen h"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C17 asked for both, fallback \"the most plain solution\"; relay gives the workspace its fluency, handover covers graphics, exotic input and known breakage"
reversal: "If the emulator model proves too costly for real tools, handover becomes the default and relay an opt-in"
refs: ["21.5", "M.5"]
---

Hosting: relay is the default (pty + emulator model rendered into the pane), full-screen handover is the fallback and the user-selectable alternative; the host registry decides per tool
