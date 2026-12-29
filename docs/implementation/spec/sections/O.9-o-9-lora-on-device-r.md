### O.9 LoRA on-device (R-IMPL-9, P6)

n = 200 at the frozen IntentFrame set: base 21/200 (10.5 %) → adapted **180/200 (90.0 %)** exact; McNemar 0/159 (p < 1e-47); bootstrap delta CI 74–85 pp; every field non-decreasing (the n = 30 "scope regression" was a small-sample artefact); 30.5 min and 28.89 MB adapter. GGUF round-trip **works** on unmerged-name published bases (176/200 = 88 % via `llama-server --lora`), fails on a merged-name base with `attn_gate.weight does not exist in base model` (#33843 open, PR #33869). D144 applies.
