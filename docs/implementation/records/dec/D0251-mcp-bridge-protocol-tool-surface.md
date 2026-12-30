---
id: "D251"
type: "dec"
title: "M4 MCP bridge: rmcp 3.17.1, protocol 2026-07-28 stateless (no handshake/session, _meta), seven §17.2 tools with structuredContent + outputSchema + text mirror, §17.3 envelope; facets, kinds, cursor, ttlMs; jobs run E_UNSUPPORTED (M6)"
status: "agreed"
defined_in: "§17.2"
reason: "M4-RESULTS.md (ORD-126)"
refs: ["17.2", "17.3", "17.4", "17.5", "29.1"]
---

`codex mcp [--read-only] [--agent <id>]` is a subcommand of the one `codex` binary using `rmcp 3.17.1` (it implements the 2026-07-28 stateless revision: `ProtocolVersion::V_2026_07_28`, no initialize/session; client capabilities per request in `_meta`). `tools/list` lists all seven §17.2 tools with input/output schemas and annotations (`resolve`, `children`, `recall`, `status` read-only + idempotent; `mutate` destructive/not-idempotent; `exec` destructive/not-idempotent/openWorld; `jobs` read-only for list). Every result is `structuredContent` + an `outputSchema` + a `content[0].text` mirror; errors are `isError: true` with `{code, message, hint?}` (§17.3, `E_*`). `resolve` facets: `@value @type @value_type @meta @origin @prev @history` (bare keys in the response); unsupported facet `E_VALIDATION`. `children`: kinds `dir`/`file`/`cell`; limit default 200 (cap recorded); cursor = opaque base64 of `{version, path, last_key, dev, ino, mtime_ns, listing_hash}`; `E_STALE_CURSOR` per directory. `ttlMs`/`cacheScope` top-level + text footer (`env.*` 0, config 1000, listings/status 5000; `private` under `$HOME`). `status` = `{epoch, uptime_s, index{present, schema_version, built_at, lag_s}, semantic: null, model: null, queue_depth: 0}` — honest nulls until M3.