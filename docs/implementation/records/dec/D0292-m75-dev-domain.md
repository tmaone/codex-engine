---
id: "D292"
type: "dec"
title: "M7.5 decisions: `dev` and `container` are registered root domains; subdomain toolsets are TOML data (default/optional, tiers, coverage ≥ 60 %); `dev.files.<type>` is a structure view over the `fs` node; `dev.db` installs its default set on the first query (sqlite3/postgres client/duckdb, mysql/redis/mongo optional); `dev.edit.user` vs `dev.edit.agent`; `ext[data]` enables `dev.data` + `dev.db`; container ops are write-gated"
status: "agreed"
defined_in: "Annex D"
reason: "M7.5 sign-off (ORD-154, T158)"
refs: ["12.1", "12.2", "12.3", "12.4", "12.5", "12.6", "12.7", "12.8", "12.9"]
---

M7.5 closed 2026-12-30: 966 tests; `tests/M7.5-EXIT.md`. `dev.files.md."README.md".headings`
resolves (md view outside code fences); first SQL query ensures the `dev.db` default set and
records state; `container.docker.ps` parses tab output into objects (stub in tests);
`ext[data]` maps to `dev.data` + `dev.db`. Carried: ensure wired for dev.db only; OS baseline
reported not executed; container reads shell out (limits static); dev.files views against cwd;
lsp PATH probe; coverage curated data.
