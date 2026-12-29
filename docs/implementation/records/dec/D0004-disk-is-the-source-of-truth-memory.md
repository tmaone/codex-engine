---
id: "D4"
type: "dec"
title: "Disk is the source of truth; memory is cache + overlay; every write is a CAS on the file's"
status: "agreed"
defined_in: "§E.0"
status_cell: "agreed (r12)"
reason: "V56 is the failure record of the alternative (a stale in-memory config re-persisted over a 1.9 KB file); the overlay makes read-your-writes possible without pretending to be the truth"
reversal: "None foreseeable; a journal only strengthens it"
refs: ["M.5"]
---

Disk is the source of truth; memory is cache + overlay; every write is a CAS on the file's content hash
