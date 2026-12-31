---
id: "D40"
type: "dec"
title: "The journal is files: one append-only JSONL file per session, fixed 8 KiB card at the head"
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C25: SQLite is a fast default but the owner is reluctant to make it the source of truth; files stay readable, grep-able and portable"
reversal: "If card scans ever exceed the NFR25 budget by an order of magnitude, the catalog becomes a compact binary"
refs: ["22.3", "22.7"]
---

The journal is files: one append-only JSONL file per session, fixed 8 KiB card at the head, footer index/digest at close; SQLite or tantivy only as rebuildable caches; `catalog.jsonl` as the card index
