---
id: "NFR72"
type: "nfr"
title: "`resident_mb` is `ri_resident_size` (Mach) / `smaps_rollup` (Linux), never `phys"
status: "agreed"
defined_in: "§O.1"
refs: []
---

`resident_mb` is `ri_resident_size` (Mach) / `smaps_rollup` (Linux), never `phys_footprint`, which overstated the 0.8B process 5.9× (1,532 vs 260 MiB).
