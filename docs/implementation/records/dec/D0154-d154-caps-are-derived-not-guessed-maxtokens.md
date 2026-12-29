---
id: "D154"
type: "dec"
title: "D154. Caps are derived, not guessed. max_tokens for an extraction is the grammar's worst-c"
status: "agreed"
defined_in: "§Q"
status_cell: "agreed"
refs: []
---

**D154.** **Caps are derived, not guessed.** `max_tokens` for an extraction is the grammar's
worst-case length for the bounded schema (items × per-item bound); the context window is sized to
the document window plus the preamble plus that worst case; when a capture truncates, the cap is
doubled and the document re-run, and the truncation is logged with the final cap. No fixed 700 or
600-token cap remains in the spec.
