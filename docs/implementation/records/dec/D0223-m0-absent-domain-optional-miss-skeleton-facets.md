---
id: "D223"
type: "dec"
title: "M0 absent domain, optional miss, skeleton facets: kind null + reason (R1), lazy hash, lazy bin index"
status: "agreed"
defined_in: "§7.2"
reason: "M0-RESULTS.md §4 (ORD-003, ORD-004, ORD-006)"
refs: ["7.4", "7.5"]
---

A domain with no provider resolves to a cell with `kind: null`, `value: null` and `facets.desc` = `absent: domain `<name>` has no provider on this machine (R1)`; any subpath under it resolves the same way (never `E_NOT_FOUND`) — R1. An optional segment (`fs.~.missing?`) resolves to a null cell with a reason rather than an error. A facet that cannot be computed is `null` with its reason under `desc` (R10) — e.g. `@hash` on an env var is `not computed: an environment variable has no file bytes`; `@hash` is computed (blake3, first 16 hex chars) only on request, never in the skeleton. The `env` resolver exposes `@source = "daemon"`, `@stale_after = 3`, `@tier = 2`, `@hash = null`; `$PATH` is `List[Path]` split on the platform separator; `/etc/shells` is read line-wise skipping `#` comments and blanks for `login_shells()`. The `bin` resolver scans `$PATH` plus `/opt/homebrew/bin` and `/usr/local/bin` when absent (§7.5), canonical-dedupes directories, first hit wins, indexes `+x` regular files (symlinks followed) and **executes nothing**; the index is built lazily on first `bin.*` use (it cost ~20 ms at cold start otherwise, `ORD-006`). Rationale: R1, R10, R14 and §7.5.
