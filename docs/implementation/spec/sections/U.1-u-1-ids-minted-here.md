### U.1 Ids minted here

| Kind | Ids | Subject |
|---|---|---|
| Decisions | **D197–D215** | the ledger as the root, subject classes, tiers, authority matrix, admission and licence ledger, T7 adapters, the doc corpus, the state planes, lingual vendor and gate v1.2, the context plan, verify-before-produce, the produce model, capability as function, the level facet, `subcommands[]`, the 51-class surface, the data-store naming, the VM pipeline, the adopted hooks, capture failure as a record |
| Requirements | **R313–R342** | the same areas as testable requirements (Annex B) |
| Non-functional | **NFR86–NFR93** | ledger validation and parity, ledger scale, produce cost, gate quality, census closure, surface-proof failure, VM verify |
| Open questions | **Q103–Q110** | `proposed` subject lifecycle, conflict query, T7 text verbatim vs pointer, claim-id granularity, ledger scaling, doc-page context plan, EXIT STATUS parsing, the distillation corpus's rows |

| ID | Requirement |
|---|---|
| NFR86 | Whole-ledger validation: 0 schema errors, `claim_id` recomputed on every claim, every anchor sha-ok, 0 orphan claims; a re-run adds 0 (idempotent) |
| NFR87 | Parity: every record of every store reconstructs from its claims with 0 mismatches (26,463 cards, 174,961 docs, 3,210 services, 7,801 `/etc` entries, 3,874 packages, 712 capability pairs, 89 capabilities) |
| NFR88 | Scale: 2,612,947 claims in ≈ 5 GB JSONL plus a 1.72 GB rebuildable SQLite index; a query by subject/predicate/tier/source reads through the index, never by scanning a file |
| NFR89 | Produce cost: 4B cards at 106.4 s/card (3,539 cards ≈ 104.6 h); a re-produce is a day-scale job, so the design is verified on the holdout before any long produce (D206) |
| NFR90 | Gate quality: support floor 0.80 mean over sentences ≥ 0.6, 0 invented terms (G-L3), literal support (G-L7); the short-anchor rule of v1.2 only where the anchor is < 200 words |
| NFR91 | Census closure: a capability landscape is claimed only when its universe, designed set, covered cells, residue, negatives, level census and field completeness are produced by code from the store |
| NFR92 | Surface proof: the probe fails the build if any class lacks a universe census, a coverage diff, its negative claims or a declared mode |
| NFR93 | VM verify: non-empty floors, superset of the container snapshot, structural checks, spot re-read, root-only fields marked, leak check; any failure fails the build |
