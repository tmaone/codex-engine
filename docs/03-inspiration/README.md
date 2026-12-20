# Inspiration — images kept for the record

Not part of the specification. These are reference images the review rounds have produced, kept
because a decision may point at them.

## `plan9-rio-desktop.jpg`

A photo of a MacBook running native Plan 9 (rio window manager), supplied in review round 3 (C31).
2446 × 1673, JPEG, 855 KB.

What is visible, and what §15.13 takes from it:

| In the photo | Taken? |
|---|---|
| Thin uniform cyan frames around every window, no shadow, no chrome | **yes** — border is structure, one cell thick, a theme token |
| A filled title bar carrying the window's name (light blue here) | **yes** — a pane's header is a filled tab, not a floating label |
| Flat fills, monospace everywhere, dense text with no padding for its own sake | **yes** — flat surfaces, no gradients, no shadows |
| Overlapping windows that simply cover each other; the screen keeps its state underneath | **partly** — modals float over the grid; the grid itself tiles (we are a workspace, not a desktop) |
| A small window of stacked, coloured, per-series histogram traces (top left) — the original "metric widget" | **yes** — §15.14: histograms live in small docked panes, one series per row, over time |
| A colour-palette swatch window, a "Go:" entry strip, a troff page in a white window | **no** — no palette window; forms are inline |
| A mouse-first feel, per-window buttons, scrollbars | **no** — keyboard-first; scroll indicators are glyphs (§15.13) |

The aesthetic sentence the round extracted: *flat, thin, monochrome typography; colour is a state
token, not decoration; the window frame is the only ornament.*
