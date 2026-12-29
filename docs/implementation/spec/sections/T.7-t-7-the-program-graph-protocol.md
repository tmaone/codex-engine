### T.7 The program graph (protocol `24`; `2-R34`)

Two layers and one query surface: the per-host binding layer (per-snapshot cards, authoritative),
the canonical operation overlay (behaviour, host-independent), and exact + semantic queries.
Nodes: `host`, `program`, `option`, `value`, `positional`, `doc`, `reference`, `operation`,
`class`, `kind`, `capability`. Edges: `in_host`, `in_class`, `has_option`, `takes_value`,
`has_positional`, `equivalent_to`, `resolves_to`, `sees_also`, `documented_by`, `provides`,
`consumes`, `requires`; every edge carries `method`, `confidence` and `record_id`. Operations
exist for labels held by ≥ 2 hosts; the label is the only cross-host join key and comes from a
versioned `label-map`; `resolves_to` carries the host's class; the resolver renders the host's
argv fragment from forms/arity/setting or returns `program_not_installed` /
`behaviour_unavailable_on_host` — no substitution, no cross-class fallback. The semantic index
(bge-small-en-v1.5 int8 ONNX, TF-IDF fallback) returns node ids and scores, never answers.

F1 prototype on **476 cards** (119 names × 4 hosts, 4 classes): stages 0,1,2,4,5 in 4.7 s; 4,900
options; **9,984 nodes / 20,410 edges** in 0.48 s; 27.7 MB SQLite; every exact query < 3 ms
(battery 0.09–2.9 ms), semantic 2.0–3.6 ms; 6,231 units embedded at 17.9 ms/unit (111.6 s);
1,758 operations (1,253 on 2 hosts, 458 on 3, 47 on 4; 1,275 span classes); gates G1 458/476,
G8 107/476 (median description 119 words), 81 zero-option cards, 43 disagreements, confidence
high 1,485 / medium 2,760 / low 655; 173 positionals, 9 enum value nodes. Limits: merged view
only (no field records), incremental rebuild designed not implemented, macOS `tar --zstd`
contradicts the 2-R29 strings read (the graph reports the host's card).
