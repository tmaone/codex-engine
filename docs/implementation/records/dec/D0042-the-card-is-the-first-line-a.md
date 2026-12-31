---
id: "D42"
type: "dec"
title: "The card is the first line, a fixed 8 KiB slot rewritten in place at close — never moving "
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C26: \"the preamble of each session file\" cannot grow on an append-only file unless its size is fixed"
reversal: "If 8 KiB proves too small for agent sessions, the card carries a pointer to an extra index section"
refs: []
---

The card is the first line, a fixed 8 KiB slot rewritten in place at close — never moving records after it
