---
id: "D227"
type: "dec"
title: "M1 JSON and TOML adapters: shared CST-lite, byte-exact splice, missing-key rules, JSONC refused, TOML V19 refusals, datetimes as strings"
status: "agreed"
defined_in: "§7.3"
reason: "M1-RESULTS.md (ORD-101, ORD-102)"
refs: ["24.3", "24.4"]
---

**JSON** (`serde_json` preserve_order + a span-carrying CST-lite `Document` shared by all adapters): `Set` replaces the member/element bytes, `+=` appends an array element or adds map entries (existing key → `E_VALIDATION` "map: use `=`"), `-=` removes the element with its comma or deletes a key; a missing key is appended as `"key": <value>` using the object's own indentation (two spaces pretty, none minified); JSONC (`//`, `/* */`, trailing comma) is refused `E_UNSUPPORTED_FORMAT` with the span (V56), never fixed; strict JSON only (double-quoted keys, finite numbers, no lone surrogates, depth ≤ 128 → `E_PARSE`, non-UTF-8/UTF-16 BOM → `E_ENCODING`). **TOML** (`toml_edit 0.25`): comment/whitespace-preserving; a scalar keeps its style (`"…"`/`'…'`/`"""…"""`/`'''…'''`) with a documented re-render matrix; arrays inline and multi-line keep their layout; **missing-key rule**: one `key = value` line after the table's last value line (or right after its header), root section before the first `[table]`, a missing table appended at EOF as `[table]` sections, the file's ending (CRLF) and final-newline convention respected; V19 cases (dotted-key table edits, `set` on a table, table removal, shared-line deletion, multi-line array with trailing comment) are explicit `E_VALIDATION` + hint, never a reformat; datetimes are read as string scalars and a `set` on them replaces them with the requested scalar's TOML syntax; `sniff` is `Weak` from an extension/heuristic and `Strong` only for parseable TOML with a signature; capabilities = writable, comment-preserving, not block-granular, needs CST. `validate` is split: adapters do W1–W6 + type-strict read-back, the gate does the request-level W2 (§24.4's `validate` signature has no target/value).
