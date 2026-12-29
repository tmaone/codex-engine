---
id: "D145"
type: "dec"
title: "Write-gate durability is refused **by mount type**, never by errno; `FICLONE` is used only"
status: "agreed"
defined_in: "§O.1"
status_cell: "agreed"
refs: ["19.3"]
---

Write-gate durability is refused **by mount type**, never by errno; `FICLONE` is used only where the platform supports it (APFS, XFS, Btrfs), ext4 falls back; `RWF_ATOMIC` is not relied on (§24.5, §19.3).
