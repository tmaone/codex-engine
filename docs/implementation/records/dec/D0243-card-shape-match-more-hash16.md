---
id: "D243"
type: "dec"
title: "M2 Card per §25.1 (match serialised as match, more omitted when None, 16-hex card hash vs full 64-hex fast field, hint never executed); MatchKind with Hybrid reserved for M3"
status: "agreed"
defined_in: "§25.1"
reason: "M2-RESULTS.md (ORD-120)"
refs: ["25.1", "25.2"]
---

`codex-index::Card` (serde): `rank`, `match_kind` serialised as `match` ∈ `fuzzy|lexical|semantic|hybrid`, `cell_path`, `tier`, `kind`, `value_preview`, `value_type`, `source`, `hash`, `desc`, `desc_origin`, `ops`, `hint`, `stale`, `epoch`, `more: Option<usize>` (omitted when `None`). The card shows a 16-hex `hash`; the index keeps the full 64-hex BLAKE3 in a separate fast field `hash` (stored projection `hash_short`) — one field cannot be both. `hint` is a string for a human or model and is never executed. `Hybrid` is reserved for the semantic fusion (M3) and is not produced in M2. `PathDictionary` sorted `Vec<String>`, incremental insert/remove, atomic 0600 write, unsorted file refused; nucleo 0.3.1 fuzzy over the dictionary with prefix filter for path-like queries; `classify` per §25.3 (LiteralPath/PathPrefix/NameIsh/NaturalLanguage/FlagLookup/PackageIntent — the last never produced in M2).