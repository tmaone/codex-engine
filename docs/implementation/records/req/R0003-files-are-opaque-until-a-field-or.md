---
id: "R3"
type: "req"
title: "Files are opaque until a field or element is requested; the first such request parses the "
status: "folded"
defined_in: "§B.2"
priority: "P0"
status_cell: "binding T2"
refs: ["D", "G.1", "G.2"]
---

Files are opaque until a field or element is requested; the first such request parses the whole document once and caches the parse under the file's content hash. A CSV supports `[i]`, `.col`, `[i].col`; a JSON file keeps key order as written
