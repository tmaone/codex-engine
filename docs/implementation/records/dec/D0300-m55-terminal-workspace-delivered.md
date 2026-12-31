---
id: "D300"
type: "dec"
title: "M5.5 terminal workspace delivered: codex-tui (pane tree, keymap presets, bars segment registry, micro-pane engine with 5 built-in rules, find modal (4 sections, nucleo), prompt ghost/popup (Enter never accepts ghost), themes with AA lint, jobs sheet), codex-pty relay (portable-pty + vt100 0.18, handover detection), codex tui headless modes"
status: "agreed"
defined_in: "M5.5"
reason: "ORD-162 (T166) delivered; tests/M5.5-EXIT.md"
refs: ["21.0", "21.1", "21.2", "21.3", "21.4", "21.5", "21.6", "21.7", "21.8", "21.9", "21.10", "21.13", "14.5"]
---

ORD-162 delivered 2026-12-31; `tests/M5.5-EXIT.md`.

- `codex-tui`: layout (binary split tree, 20×4 min, adjacency focus, zoom, tabs), keys (codex /
  tmux / zellij presets, lock, `Ctrl+\` quote, host-pane passthrough of Tab/Esc/`?`/Ctrl+C),
  bars (segment registry as data, §21.7 width classes, omit don't truncate, caps, 3 sig figs,
  `<12` rows collapse), micro-pane engine (rules as data, `when`/`show` evaluator, one pane per
  rule+subject, dock 3, ttl/cooldown/dismiss/suppress; five built-ins wired:
  ports.new_listener, proc.exit, search.progress, git.state, diff.pending; seven carried),
  find modal (four sections per §21.9, nucleo-matcher 0.3.1, dots, inline edit staged and
  committed through the write gate), prompt (ghost from one strong candidate, popup ≤5 with the
  `2/5` counter, Enter submits the typed text only, Tab/Right accept), theme tokens (13 roles,
  glyph tiers, catppuccin-mocha + gruvbox-dark ports + terminal + mono, depth degradation + WCAG
  lint), jobs rows/sheet from the M6 store, idle deadline (0 ms dirty / 100 ms job / 1 s idle,
  repaint on change only).
- `pty`: `portable-pty` 0.9 + `vt100` 0.18; handover detection for mouse reporting, kitty
  keyboard protocol and sixel/DCS; interactive loop suspends and resumes.
- CLI: `codex tui [--triggers] [--keys] [--theme-lint] [--snapshot WxH] [--theme] [--preset]`.
- Tests: `codex-tui/tests/workspace.rs` (12), `codex-tui/tests/pty.rs` (5),
  `codex-cli/tests/m55_tui.rs` (5); workspace 1062 passed, 0 failed (1040 + 22).
- Deviations: find modal has four sections (the order text said three; §21.9 rules); five of
  §21.6's twelve rules wired; palette chrome/error tokens lifted for the AA/3:1 lint.
- Carried: graph-backed loaders for find sections and bar segments; live PTY wired into the App
  loop; lazygit not installed on this host (test program used); NFR17–NFR20 p95 measurements;
  frizbee alternative.
