---
id: "D278"
type: "dec"
title: "Daemon-segment renderer (7 priorities, exact glyphs/texts, our work only, width collapse <100/<70, motion modes) with the §21.19 motion tokens (instant 0, fast 80, quick 120, base 200, slow 300, hold 600, tick 100 ms; percent 4 Hz, wait 1 Hz) — T140's provisional values corrected in T141"
status: "agreed"
defined_in: "§21.7.2"
reason: "M7.0-RESULTS.md (ORD-138, ORD-141)"
refs: ["21.7.2", "21.19"]
---

`codex-cli::segment` renders the §21.7.2 ladder (◇ awaiting confirm; ◆ our foreground; ◐ our
background; ↓ acquiring; ⧗ queued behind others; ◦ busy (shared queue); ● idle), others never
show counts, own queue position + ETA only. Width `<100` → glyph + percent; `<70` → dropped.
`codex-proto::motion` holds the closed §21.19 token table (`instant 0`, `fast 80`, `quick 120`,
`base 200`, `slow 300`, `hold 600`, `tick 100 ms`; derived facts: percent 250 ms, wait 1000 ms),
easing `ease-out`, modes `full|minimal|reduced`, a virtual-clock helper for deterministic
snapshots. The T140 order's provisional table (fast 120, base 200, slow 320 + rate.*) was a
researcher error, aligned to the spec in T141 (R145). `hold` unused until the TUI. Automatic
reduced via `TERM=dumb`/`NO_COLOR` is TUI work (R147 partial).