---
id: "D326"
type: "dec"
title: "T145 (ORD-179) the semantic evaluation — the cards-full sidecar keyed by card ids (3,539 units), the frozen 218-query subset and pre-stated GATE.md (G1 margin +10 pp, G2 p50 ≤ 90 ms, G3 idle RSS ≤ 60 MB), and the measured outcome: G1 +21.66 pp PASS, G2 20.91 ms PASS, G3 223.8 MB FAIL (ONNX Runtime retains the session pool after unload)"
status: "agreed"
defined_in: "M3-DoR §2 D6, D7; §4 exit criteria (Annex D M3); §25.8 evaluation; §30.5 runtime (CPU EP default); §30.6 idle unload"
reason: "ORD-179 (T145) delivered; tests/M3-EXIT.md; results docs/implementation/plans/M3-RESULTS.md; benches/M3.md; raw benches/results/m3-semantic-{eval,idle-rss}.json"
refs: ["D306", "D311", "D312", "25.8", "30.5", "30.6"]
---

T145 delivered; `tests/M3-EXIT.md` is the acceptance record (Table A, Table B R20/R25/R30) and
`docs/implementation/plans/M3-RESULTS.md` the account. The gate verdict is a **miss on G3**.

1. **The corpus and the shared ids.** `codex_index::cards` loads the finished `cards-full`
   release (`data/lingual/releases/2026-12-26.3/records/card.description.jsonl`, 3,539 records,
   1,333 programs, 9 snapshots). Card id `<family-dir>/<snapshot>/<program>` equals the
   `data/cards` `card_id` (verified for all 3,539). One card = one lexical node (cell path = the
   card id, value_text = the produced description) = one dense unit (same id) → the lists share
   ids and RRF overlap is real (177/218 queries fused a card from both lists, `dense_unresolved`
   0). Harness: `crates/codex-index/examples/semantic_eval.rs` + `eval/semantic/run.sh`;
   hermetic test `crates/codex-index/tests/t145_cards.rs`.
2. **The sidecar.** Real `OrtEmbedder` (bge-small-en-v1.5 `onnx/model.onnx` sha `828e1496…`),
   3,539 units, 371.5 s (105.0 ms/unit, 256-token texts), `vectors.bin` 1,528,868 B, namespace
   = contract hash `d4e556f5…555971`, self-check 8/8, source digest `218d51a1…`.
3. **The frozen subset** (`eval/semantic/subset.json`, `build_subset.py`, `--check`): 218
   queries — 68 capability labels (judged = census/canonical tools with a card) and 150 tldr
   intents (judged = the program). Judged answers are program names, program-level recall, first
   card counts. `GATE.md` states the margin and the three thresholds; committed (`7bcf7d7`)
   before the measuring run; not edited afterwards.
4. **Measured** (reference host Apple M1 16 GB, macOS 27.3.1, release build, GPU lease free;
   commit `7bcf7d7`, date 2027-01-01): BM25 recall@1/5/10 0.0947/0.2163/0.3448, nDCG@10 0.2044,
   MRR 0.1721; hybrid 0.2766/0.4328/0.5443, 0.4051, 0.3882 → **G1 +21.66 pp PASS** (capability
   +26.79, intent +19.33); hybrid p50 **20.91 ms**, p95 36.43, max 43.10, cold load 796 ms →
   **G2 PASS**.
5. **G3 FAILS: 223.8 MB against 60 MB.** The idle rule fired at 302 s (`loaded=false`,
   `loads=1`, `unloads=1`, `idle_unloads=1`), warm 633.3 MB → idle 223.8 MB. The remainder is
   ONNX Runtime, not the tier: a bare CPU-only session probe 14.5 → 208.7 → **209.3 MB after the
   drop** (second session +4 MB: a process-wide reused pool); default device selection (CPU +
   CoreML NPU/GPU on this host) 571.7 → 532.1 MB after `unload()`/`drop`. Evidence:
   `eval/semantic/ort-rss-probe.md`.
6. **Follow-up (crates/codex-models, outside ORD-179's paths).** (a) pin the CPU EP (D1/§30.5;
   the session currently takes ort's default devices incl. CoreML; CPU-only cut loaded RSS
   573 → 209 MB); (b) an idle unload that actually frees: ORT 2.0.0-rc.15 keeps its pool for the
   process lifetime — an embedder worker process stopped when idle, or an ORT API that releases
   the pool. Re-measure against the unchanged `GATE.md`.
7. **R20 PASS, R25 PASS (with the T144 note: RRF lists are BM25 + dense; fuzzy stays in the
   router's lexical class), R30 PARTIAL** (lazy load and the idle-unload rule observed; the
   memory is retained; the model is bge-small-en-v1.5 fp32 ONNX with int8 sidecar codes, not a
   jina code model / int8 file — the incumbent as recorded in M3-DoR D1–D3).
8. **Carried**: T146 sign-off (reads Table A/B); the nDCG scoring fix (program-level first-card
   dedupe, gate unaffected); the 150-doc set absent from this checkout (subset corpus-query class
   = tldr intents).
