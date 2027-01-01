# M3 — the semantic tier: results of the evaluation (T145, ORD-179)

Date: 2027-01-01 · Order: ORD-179 · Record: D326 · Exit: `tests/M3-EXIT.md` · Raw numbers:
`benches/results/m3-semantic-eval.json`, `benches/results/m3-semantic-idle-rss.json` ·
Gate file: `eval/semantic/GATE.md` (frozen in `7bcf7d7`, before the run) ·
Report: `benches/M3.md`.

## Verdict

**The gate fails on G3.** On the frozen subset (218 queries) over the finished `cards-full`
release (3,539 cards), hybrid recall@5 is **+21.66 pp** over BM25-only (0.4328 vs 0.2163;
threshold +10 pp) and the hybrid warm p50 is **20.91 ms** (threshold ≤ 90 ms) — both clear.
The idle-RSS criterion misses: after the embedder idle-unload was observed at 302 s, the process
RSS was **223.8 MB** against 60 MB. The embedder did unload (`loaded=false`, `idle_unloads=1`);
the memory stays because ONNX Runtime retains the session's pool in the process after the
session is dropped (probe evidence in `eval/semantic/ort-rss-probe.md`). Nothing in GATE.md was
moved.

| gate | threshold | measured | verdict |
|---|---|---:|---|
| G1 hybrid recall@5 − BM25 recall@5 | ≥ +10 pp | **+21.66 pp** | **PASS** |
| G2 hybrid p50 warm (n = 218) | ≤ 90 ms | **20.91 ms** (p95 36.43, max 43.10) | **PASS** |
| G3 idle RSS after the 300 s embedder idle unload | ≤ 60 MB | **223.8 MB** | **FAIL** |

## What was built and measured

1. **The card corpus and the shared ids** — `crates/codex-index/src/cards.rs`: loads the
   cards-full records; card id `<family-dir>/<snapshot>/<program>` (the `data/cards` `card_id`,
   verified for all 3,539); `card_nodes` → one lexical node per card (cell path = the card id,
   indexed text = the produced description) and `card_units` → the dense units with the **same
   ids**; `program_of` gives the judged program of a returned card. Unit tests 3; integration
   test `crates/codex-index/tests/t145_cards.rs` (hermetic: 3 cards, shared id, dense list
   resolves, provenance from both lists).
2. **The lexical index** — tantivy BM25 (schema v2), 3,539 nodes, 10,162,617 B, built in 0.6 s.
3. **The sidecar over the finished cards** — 3,539 units, the real `OrtEmbedder`
   (bge-small-en-v1.5 `onnx/model.onnx`, 133,093,490 B, sha `828e1496…`, 384 dims, max length
   256, CLS, L2-normalised); contract hash = namespace `d4e556f5…555971`; `vectors.bin`
   1,528,868 B (432 B/unit: 48 sign + 384 int8), namespace dir 2,000,717 B; build **371.5 s**
   (105.0 ms/unit on 256-token texts, release build), shadow self-check **8/8**, source digest
   `218d51a1…`, `unit_kind = cards`.
4. **The frozen subset** (`eval/semantic/subset.json`, builder `build_subset.py`, checksummed
   with `--check`) — 218 queries: 68 `capability` (the `has_label` phrase of every capability
   whose census tools or canonical tool have a card; judged = those programs) and 150 `intent`
   (one tldr intent per program, deterministic sample; judged = the program). Judged answers are
   program names; the corpus has 2.6 cards per program, program-level judging counts the first
   card of a judged program only.
5. **The harness** — `crates/codex-index/examples/semantic_eval.rs` + `eval/semantic/run.sh`:
   builds the index/sidecar into a cache dir, scores `RecallMode::Lexical` vs `RecallMode::Hybrid`
   (limit 10), measures warm latency (218 queries, after the cold first call), cold load, the
   provenance counts, and (with `--idle`) the idle unload + RSS.
6. **Numbers** — see `benches/M3.md` § BM25-only vs hybrid:

| mode | recall@1 | recall@5 | recall@10 | nDCG@10 | MRR |
|---|---:|---:|---:|---:|---:|
| BM25 only | 0.0947 | 0.2163 | 0.3448 | 0.2044 | 0.1721 |
| hybrid | 0.2766 | 0.4328 | 0.5443 | 0.4051 | 0.3882 |

Per class recall@5: capability 0.2375 → 0.5053 (+26.79 pp); intent 0.2067 → 0.4000 (+19.33 pp).
Fusion overlap is real: **177 / 218** queries have at least one card from both lists; fused
top-10s: 1,286 both, 546 lexical-only, 348 dense-only; `dense_unresolved = 0`.

7. **Idle RSS** — `--idle`: warm 633.3 MB (embedder loaded, one hybrid query), unload observed at
   **302 s** (`loads=1, unloads=1, idle_unloads=1, loaded=false`), then **223.8 MB**. Counted:
   the harness process RSS after the unload — binary, index pages (mmap, 10.2 MB), sidecar in
   heap (1.5 MB), and the harness's 3,539 corpus strings (~20 MB, conservative). The remainder
   is ONNX Runtime: a bare CPU-only ort session probe 14.5 → 208.7 MB loaded → **209.3 MB after
   the drop** (a second session adds 4 MB — a process-wide reused pool); with the default device
   selection (CPU + CoreML NPU/GPU on this host) it is 571.7 → 532.1 MB after `unload()` /
   `drop(runtime)`.

## Method notes and limits

- **nDCG@10 is program-level with first-card dedupe.** The first scoring pass counted every
  judged card (a program with two cards in the top-10 gave nDCG 1.016); corrected before the
  numbers above (dedupe by program), the gate (recall@5) unaffected. Noted in `benches/M3.md`.
- **Judged answers do not come from the text the sidecar embeds**: capability labels and
  census/canonical tools (`data/claims/capabilities`, `capability-census`) and tldr intents
  (`data/claims/tldr`); intents naming their own program were dropped (7.4 %). The 150-doc
  `EVAL-set-150.jsonl` is not on disk in this checkout (`data/program-surface` absent) — the
  corpus-query class is the tldr intents.
- **Model & EP**: the model resolves through `models.dir` (`/Volumes/ext/models`, T206),
  sha verified at load. The embedder's session device list on this host includes CoreML NPU/GPU
  (ort 2.0.0-rc.15 default device selection — the OrtEmbedder does not pin the CPU EP, while
  M3-DoR D1 / §30.5 say CPU EP); this is the first G3 follow-up (`crates/codex-models`, outside
  ORD-179's paths): pinning CPU cut the loaded session from ~573 MB to ~209 MB.
- **Sidecar scale**: 3,539 units (the finished release), not the 200k sizing target; the dense
  scan is linear in units. Recorded, not extrapolated.
- **One snapshot per manager, 9 snapshots, 1,333 programs** — the corpus is the finished
  cards-full release as it stands.

## What follows

1. `crates/codex-models` follow-up (next order): (a) pin the CPU execution provider per D1/§30.5
   (`with_devices(CPU…)` + `CPU::default().with_arena_allocator(false)`; measured 573 → 209 MB
   loaded); (b) make the idle unload release memory — ORT 2.0.0-rc.15 keeps the pool in-process,
   so either an embedder worker process that is stopped when idle or an ORT API that frees the
   pool; then re-measure G3 with the frozen GATE.md (no threshold change).
2. T146 (sign-off) reads Table A/B in `tests/M3-EXIT.md`; G3 is a recorded miss, R30 partial.
3. The M3.5 challenger-embedder order (ORD-212/ORD-214) inherits the same idle-RSS question.
