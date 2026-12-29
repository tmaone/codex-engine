---
id: "R213"
type: "req"
title: "Write gate: never-unlinked sidecar lock; `openat(O_CREAT\\|O_EXCL\\|O_NOFOLLOW)` temp; Linux"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "C87-1"
refs: []
---

Write gate: never-unlinked sidecar lock; `openat(O_CREAT\|O_EXCL\|O_NOFOLLOW)` temp; Linux fchmod-before-ACL; macOS protected-xattr skip; `F_BARRIERFSYNC` temp + `F_FULLFSYNC` parent; post-rename mismatch never auto-restores (§24.5)
