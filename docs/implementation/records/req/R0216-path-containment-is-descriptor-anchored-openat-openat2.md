---
id: "R216"
type: "req"
title: "Path containment is descriptor-anchored (`openat`/`openat2`); deny sets and leases key on "
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "C87-3, C87-37"
refs: []
---

Path containment is descriptor-anchored (`openat`/`openat2`); deny sets and leases key on `(dev, ino)` + case-folded NFC parent; nested-network-FS `flock` fails closed `E_UNSAFE_PATH` (§19.3, §14.4, §28.2)
