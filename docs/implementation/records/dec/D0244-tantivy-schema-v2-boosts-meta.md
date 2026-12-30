---
id: "D244"
type: "dec"
title: "M2 tantivy schema v2 (adds cell_path_exact), boosts key 4.0 > path_segments 3.0 > path 2.0 > value_text 1.0 > desc 0.5 (comments/package_desc 0.25), meta.json keys, E_INDEX_VERSION"
status: "agreed"
defined_in: "§25.2"
reason: "M2-RESULTS.md (ORD-122, ORD-123)"
refs: ["25.2", "25.4", "17.3"]
---

Schema (tantivy 0.27.0, `SCHEMA_VERSION = 2`, `CHUNKER_VERSION = 1`): indexed text `path`, `path_segments` (split on `.`/`/`/brackets`), `key` (also stored), `value_text` (not stored; never indexed for a secret node), `desc` (also stored), `source_comment` (empty in M2), `package_desc` (empty in M2), `cell_path_exact` (raw tokenizer, v2, for exact lookup); fast fields `tier`, `kind` (also stored), `domain` (also stored), `epoch` (0 in M2), `hash` (full 64-hex, raw tokenizer, not scrubbed as text — a 64-hex run in text is a secret shape); stored card fields incl. `hash_short`. Boosts (weighted boolean query): key 4.0, path_segments 3.0, path 2.0, value_text 1.0, desc 0.5, comments/package_desc 0.25. `meta.json`: `schema_version`, `chunker_version`, `embed_model` (null in M2), `built_at` (UTC RFC 3339), `counts { nodes, secret_nodes, domains, dict_len }`, `tantivy_version` ("0.27.0"); missing → `E_NOT_FOUND` + rebuild hint; mismatch → `E_INDEX_VERSION` naming both versions. Domain = first path segment; key = last dot-separated segment (quotes/brackets stripped).