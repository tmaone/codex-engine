### O.1 Decision and requirement ids minted by this edition

| Id | Decision |
|---|---|
| **D141** | The model-facing NL target is a **bounded IntentFrame**: `objects ≤ 2`, `candidates ≤ 2`, `maxLength` on every string, `minLength: 1` on required strings, no recursion, compact serialisation; the worst-case accepted document must fit inside `max_tokens` computed from the grammar. `Contract<Skeleton>` remains a code-side ADT and is never emitted by the LLM (§30.5). |
| **D142** | Engine pins: `ort =2.0.0-rc.15` and `llama-cpp-2 =0.1.161`, exact, static; `with_auto_device(PreferCPU)` explicit (the `ort` default registers the CoreML EP); declinable features restore LLGuidance. Metal is the default decode path with **one GPU tenant** (§30.5). |
| **D143** | Tier compositions are measured: `standard` uses the small int8 embedder; `max` is the 2B composition with a small embedder and the reranker, or the 4B with the reranker off and the bound raised; the reranker is lazy (§26.8, §30.6). |
| **D144** | D139 (offline LoRA) stays a research switch; its gate is narrowed to four items (retrieval/few-shot comparator on the same 200, counterfactual replay, 2B, a held-out template). The runtime round-trip is no longer a blocker (§31.6). |
| **D145** | Write-gate durability is refused **by mount type**, never by errno; `FICLONE` is used only where the platform supports it (APFS, XFS, Btrfs), ext4 falls back; `RWF_ATOMIC` is not relied on (§24.5, §19.3). |
| **D146** | Derived facts are admitted by an **origin-bound corroboration rule** (k = 2 of 3 independent principals, capped pool, `provisional` tier, taint) (§31.9). |
| **R247** | The manifest records `licence.id`, `derived_from`, `licence_text_sha256`; release manifests are Ed25519-signed (minisign), per file `sha256`, with Cosign/SLSA provenance as the optional external form (§30.3). |
| **R248** | `learn.ranker` is a research switch; the default is the calibrated fusion ranker; the bandit is off (R-IMPL-6). |
| **R249** | Deletion: the six-primitive forget procedure plus `VACUUM` (and close) is the only proven zero-hit path; a receipt is written for each (§31.8). |
| **R250** | NL path: repair ladder is deterministic repair → one **field-scoped** re-ask → deterministic fallback; `finish_reason = length` is a design error, never a parse error (§30.5). |
| **R251** | Retrieval calibration: Platt below ~2,000 judged pairs, isotonic above; evaluation uses the 500-query set (160 fuzzy / 90 lexical / 250 semantic) and 4 × 40 frozen zero-flip sets (§25.8). |
| **R252** | Watch: Linux needs one inotify directory watch (it delivers `IN_MODIFY` for same-size pwrite); macOS adds a file-level companion signal; `IN_Q_OVERFLOW` carries `wd = −1` (§9.3). |
| **NFR70** | Cold load at `-c 4096` is sub-second on Metal for 0.8B (0.64–0.81 s measured) and 1.37–1.45 s CPU-only; first run after install pays a one-off Metal pipeline compile of ~9–10 s which `doctor`/`ensure` warms. |
| **NFR71** | Grammar-constrained decode pays a per-token **sampler** cost of +2.3 to +5.3 ms/token at 600 rules with a 248k vocabulary (§30.5). |
| **NFR72** | `resident_mb` is `ri_resident_size` (Mach) / `smaps_rollup` (Linux), never `phys_footprint`, which overstated the 0.8B process 5.9× (1,532 vs 260 MiB). |
| **NFR73** | Adapter footprint: a 28.9 MB F32 LoRA (0.959 % of parameters) costs 2.36 GB RSS / 7.07 GB footprint while training, 385 s per 100 iterations at 0.8B; training holds the one GPU tenant. |
