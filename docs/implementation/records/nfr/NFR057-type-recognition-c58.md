---
id: "NFR57"
type: "nfr"
title: "Type recognition (C58)"
status: "agreed"
defined_in: "§C"
target: "`type.\"<path>\"` ≤ 5 ms warm, ≤ 30 ms cold (magic first 4 KB only); `lsregister -dump` parsed once per session (4.3 s), never per file"
measured_at: "bench on 1,000 files"
refs: []
---

Type recognition (C58) — `type."<path>"` ≤ 5 ms warm, ≤ 30 ms cold (magic first 4 KB only); `lsregister -dump` parsed once per session (4.3 s), never per file
