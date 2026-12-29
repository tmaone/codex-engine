---
id: "D219"
type: "dec"
title: "M0 `get --json`: one sorted-key object {cell, epoch, facets, kind, type, value}; only requested facets; R10 reason rides in facets.desc"
status: "agreed"
defined_in: "§17.3"
reason: "M0-RESULTS.md §4 (ORD-004, ORD-007)"
refs: ["7.1", "7.4"]
---

`codex get <cell> --json` prints one JSON object with sorted keys `cell`, `epoch`, `facets`, `kind`, `type`, `value`: `cell` is the cell path as written, `kind` the `@kind` string or `null` (absent domain), `type` the cell's type label, `epoch` the graph epoch, `value` the value in the §7.1 wire JSON (a path is `{"$path": "…"}`, a list of paths a list of those), `facets` holds **only the requested facets** (default `@value`), each as its value or `null`. A null facet is `null` and its R10 reason is added as `facets.desc` unless `desc` was itself requested; an absent cell's reason (`absent: domain … (R1)`) rides there too. Text mode prints the value (lists one item per line; a null facet `null (reason)`; several facets `@name: value` lines). `--pretty` is 2-space `serde_json::to_string_pretty`. Rationale: §7.1 defines the value JSON but no envelope; the four T4 fields (`cell`, `kind`, `value`, `epoch`) plus `type` and `facets` are what D4 names; sorted keys make output byte-comparable.
