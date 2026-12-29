# Round 16 — implementation research folded (v3.0)

**Date:** 2026-12-22 · **Source:** owner directive — "once we have all the data and after the
corresponding amendments and corrections are made, incorporate without losing information as much
as possible, if not entirely, all the findings and all the research that we have done into the v3
specification".

The implementation-research step of `3-implementation/20-codex-engine-implementation-research.md`
was executed (agenda `R-IMPL-1`…`R-IMPL-14`), its blocked probes closed (`P1`…`P8`), and the whole
evidence base folded into **Edition 3.0**.

## What was folded

- **Body amendments** (§26.8/§30.6 tiers, §30.6 governor, §24.5 steps 5–6, §19.3 mount-type
  refusal, §30.5 ladder and bounded frame, §9.3 watch), each tagged "v3.0".
- **Annex O** — the record: new ids, the amendment table, measured tier numbers, the NL-frame
  evidence, engine pins and acceleration, retrieval/learning/deletion/corroboration, write gate and
  platform, corpora and licence, LoRA, the v2.6 errata corrected, and what remains unmeasured.
- **New ids** — D141–D146, R247–R252, NFR70–NFR73.
- **Sources** — `2-research/2-R1`…`2-R14` (item reports), `2-research/2-10` (consolidated; §19 is
  the close-out record), `2-research/verification-log.md` (`IR-V1`…`IR-V35`), `2-research/data/`
  and `2-research/data/closeout/P1`…`P8`.

## What the evidence changed (headline)

1. The NL target is a **bounded** IntentFrame; the unbounded grammar truncated in 89 % of 200
   prompts at 0.8B and the bounded one is 200/200 valid with 0 truncation.
2. The grammar tax is **sampler time**, +2.3 to +5.3 ms/token — the earlier "no measurable cost"
   is withdrawn.
3. Tier compositions are measured: `standard` needs the small int8 embedder; `max` with the 4B,
   EmbeddingGemma-2 and the reranker is 7.07 GB, not 4–5.
4. Engine pins and Metal: one GPU tenant; crate build vendors llama.cpp 0.6.0-dev; first-run Metal
   pipeline compile ~10 s.
5. Write gate and platform mechanics corrected: ext4 has no `FICLONE`, no `RWF_ATOMIC`, NFS
   `flock` gives `EAGAIN` like a local lock, `LOCAL_PEERTOKEN` is not connect-time attestation,
   kqueue misses in-place content writes, musl lacks the `SO_PEERPIDFD` constant.
6. LoRA at n = 200: 21 → 180/200 exact, no field regression; GGUF round-trip works on
   unmerged-name bases; D139 gate narrowed to four items.
