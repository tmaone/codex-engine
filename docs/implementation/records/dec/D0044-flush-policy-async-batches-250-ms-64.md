---
id: "D44"
type: "dec"
title: "Flush policy: async batches (≤ 250 ms / 64 KiB), fsync at commits and close and every 5 s "
status: "agreed"
defined_in: "§E.1"
status_cell: "agreed (design round)"
reason: "C25: \"frequent flushes to disk, async\""
reversal: "If a lost tail proves annoying, shorten the batch to 100 ms"
refs: []
---

Flush policy: async batches (≤ 250 ms / 64 KiB), fsync at commits and close and every 5 s dirty; the journal is best-effort, the mutation is not
