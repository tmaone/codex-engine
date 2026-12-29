### T.10 Deferred register status (protocol 23 §6)

| Hook | Status | Measured / why |
|---|---|---|
| `H-grammar` | **measured, integrated** | per-turn schema compile 12.2 ms, 0 illegal operations in 71 turns, 13/13 + 17/17 + 53/53 checks; adopted as the runtime contract (D194) |
| `H-history` | **partly** | N=0 → N=3: 4/8 → 5/8 e2e, 1 stale-copy; only gold prior turns measured, live (model-generated) history open |
| `H-spec` | **degraded** | no prompt-lookup/draft API in `llama-cpp-2 0.1.161` (same-model MTP only, no draft head on the 2B GGUF); offline headroom 494/2,655 generated tokens (18.6 %) are ≥ 3-gram prompt copies → ≤ ~1.23× fewer decode steps |
| `H-tok` | **measured** | emitted JSON 37 tokens median vs the 2-token argv fragment (~18×; 2,598 vs 143 tokens over 71 turns; ~1.1 s of the 1.83 s generation for the flag's 60 ms) |
| `H-neg` | **closed no-go** | 2-R38: error branch 0.0 % for both models; negative examples never learned |
| `H-conf` | **measured** | score + bucket implemented on the graph (T.6); Linux weights labelled provisional |
| `H-runtime-adapter` | **closed no-go** | 2-R38: −24.1 pp on the answerable subset |
| `H-reg` | **this table** | deferred items stay recorded |

**Remaining open**: KV/state reuse in the runtime integration (measured, mandatory, not yet
wired); the short-label map (665 proposals under owner review); a reranker / hard negatives for
retrieval (87 % program hit at k=5 is the bottleneck); the engine knobs on a Linux host (a
working `openmp`); the deferred datasets (dev-oriented programs, packaging, OS services).
