---
id: "D225"
type: "dec"
title: "M0 frozen test goldens: mask mtime, directory size and temp home path only; fake `.env` fixture re-included past .gitignore"
status: "agreed"
defined_in: "§7.4"
reason: "M0-RESULTS.md §4 (ORD-007)"
refs: ["7.2"]
---

`tests/fixtures/golden/tree-home-depth2.masked.json` masks every `mtime` as `<mtime>` (file mtimes are pinned to 1700000000 in the temp copy and asserted separately; symlink mtimes cannot be set with std) and a directory's `size` as `<dir-size>` (APFS vs ext4). `get-dotenv-desc.json` masks the temp home path as `<home>`. File sizes and all other bytes are exact. The fixture `.env` is a fake file re-included past the repo `.gitignore` via `tests/fixtures/.gitignore`. Rationale: goldens must pass on macOS and `ubuntu-24.04` CI.
