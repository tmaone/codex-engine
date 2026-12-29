### T.1 Ids minted here

| Kind | Ids | Subject |
|---|---|---|
| Decisions | **D189–D196** | engine pin, runtime profile, ladder closure, extraction pipeline, graph, runtime contract, adapters closed, deferred register |
| Requirements | **R296–R312** | the same eight areas, as testable requirements (Annex B) |
| Non-functional | **NFR82–NFR85** | state reuse on the runtime path, no quality-degrading knob, graph build/query budget, adapter adoption gate |
| Open questions | **Q100–Q102** | refusal path, confidence floor in the resolver, cross-program behaviour vocabulary |

The non-functional requirements (recorded here as NFR79–NFR81 are recorded in Annexes Q and R):

| ID | Requirement |
|---|---|
| NFR82 | The runtime path reuses the card-prefix state: a turn restores `state_seq` instead of re-prefilling (measured 1.51 s vs 5.68 s, −73 %, prefill 0.09 s, bit-identical output) |
| NFR83 | No knob that degrades quality is enabled: KV stays f16; a knob change is kept only after a 20-doc quality run with the text-equality count and the after-gate invented rate recorded (`q4_0` rejected: invented 31.0 % vs 13.5 %, 2/20 docs identical) |
| NFR84 | Graph budget: a 476-card build materialises in ≤ 1 s (measured 0.48 s; 9,984 nodes / 20,410 edges), an exact query answers in < 3 ms and a semantic query in < 5 ms; a full-corpus semantic index is a batch job (~37 min single-process at 17.9 ms/unit), never an interactive cost |
| NFR85 | An adapter is adopted only at +5 pp on the held-out task with latency ≤ 1.25×, parity on false-ok and after-gate invented names, and survival of the family and doc-kind holdouts; below that the prompt + grammar incumbent stands |
