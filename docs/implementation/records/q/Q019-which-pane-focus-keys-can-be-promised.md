---
id: "Q19"
type: "q"
title: "Which pane-focus keys can be promised across terminals? Some terminals consume the chords "
status: "closed"
decides: "closed — D319 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§F"
status_cell: "`Alt+hjkl` is primary, `Ctrl+arrows` an alias delivered only when the probe sees it; a startup probe offers the `Ctrl+b` prefix preset when it does not; `Ctrl+g` lock is always available; a `tmux` preset ships for muscle memory"
default: "`Alt+hjkl` is primary, `Ctrl+arrows` an alias delivered only when the probe sees it; a startup probe offers the `Ctrl+b` prefix preset when it does not; `Ctrl+g` lock is always available; a `tmux` preset ships for muscle memory"
decides: "user"
refs: ["21.3"]
---

Which pane-focus keys can be promised across terminals? Some terminals consume the chords before the program sees them: macOS Mission Control owns `Ctrl+arrows`, Terminal.app's Option is not Meta by default, kitty defaults `macos_option_as_alt = no`, VS Code catches `Ctrl+F`/`Ctrl+P`

**Answer.** Closed by D319 — today: the `codex` preset (Ctrl+F find · Ctrl+Tab next · Alt+hjkl focus · Alt+Shift+hjkl resize · Alt+z zoom · Ctrl+Space recall · Ctrl+Shift+P palette · Ctrl+Shift+J jobs) + `tmux` and `zellij` presets. rec: confirm the three presets; document the per-terminal caveats..
