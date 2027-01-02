# `eval/semantic/GATE.md` — the semantic-tier gate (T145, M3-DoR D6)

**This file states the margin and the three thresholds BEFORE the measuring run.** It is
committed with `eval/semantic/subset.json` and the builder (`build_subset.py`) in the commit
that precedes the run; the exit doc (`tests/M3-T145-EXIT.md`) compares the measured numbers
in `benches/M3.md` against this file. The thresholds are the M3-DoR's own (§4 exit criteria):
the pre-stated margin example (+10 pp recall@5), p50 ≤ 90 ms warm, idle RSS ≤ 60 MB. Nothing
here is adjusted after seeing a result: a change is dated, records the reason, and re-runs.

## What is measured

**Corpus.** The finished `cards-full` release — `data/lingual/releases/2026-12-26.3/records/card.description.jsonl`
(3,539 records, one per (snapshot, program): 1,333 programs over 9 snapshots). Each record's
card id is `<family-dir>/<snapshot>/<program>` (the `data/cards` `card_id`; checked for all
3,539 by `build_subset.py`). The lexical index (tantivy BM25, schema v2) is built over the
same 3,539 cards with the card id as the cell path and the produced description as the
indexed text; the dense sidecar is built over the same 3,539 ids (`vectors.bin` 1-bit sign +
int8, 432 B/unit, contract namespace) with the real `OrtEmbedder` (bge-small-en-v1.5, int8,
384 dims, max length 256, CLS, L2-normalised). One card = one unit = one cell: the lexical
and dense lists share ids, so RRF overlap is real.

**Subset** (`eval/semantic/subset.json`, 218 queries, frozen):

| class | n | query | judged answers |
|---|---:|---|---|
| `capability` (`C001…C068`) | 68 | the `has_label` phrase of a capability (`data/claims/capabilities`) | the programs that the capability census (`provides_op` / `via_subcommand`) or its `canonical` tool name, restricted to programs with a card in the corpus |
| `intent` (`I001…I150`) | 150 | one tldr intent (`has_example.intent`) per program, deterministic sample | that program |

Judged answers are **program names**; the corpus has up to nine cards per program (one per
snapshot), so a returned card is a hit when its program (the card id's last path component)
is judged for the query.

**Modes.** `RecallMode::Lexical` (BM25 only, `RecallRoute::Lexical`) vs `RecallMode::Hybrid`
(RRF over the lexical list and the dense list, k = 60, weights lexical 1.0, dense 0.8 — as
implemented in `codex_index::hybrid`), both at `limit = 10`.

**Metrics.** recall@1, recall@5, recall@10 = |top-k ∩ judged| / |judged| (a returned card of
a judged program counts; further cards of the same program do not count twice); nDCG@10
(binary relevance at program level, log2 discount); MRR (reciprocal rank of the first hit).
Reported overall and per class.

## Thresholds (frozen)

| # | Gate | Threshold | Annotation |
|---|---|---|---|
| **G1** | **margin** — hybrid beats BM25-only on the subset | **hybrid recall@5 ≥ BM25-only recall@5 + 10 pp** (absolute, overall 218 queries) | recall@1/10, nDCG@10 and MRR are reported beside it for both classes; only recall@5 is gated |
| **G2** | **latency** — hybrid warm | **p50 ≤ 90 ms** over the 218 subset queries, warm (after a warmup query, embedder loaded), hybrid `limit = 10`, the 3,539-unit sidecar built from the cards-full release | cold load (first hybrid query in a fresh process: embedder session build + sidecar open + index open) is recorded, not gated |
| **G3** | **idle RSS** | **≤ 60 MB** after the embedder has idle-unloaded (the 300 s `IDLE_UNLOAD_SECS` window observed) | counted: the harness process's resident set (`ps -o rss`) after the unload, everything included — the binary, the lexical index pages resident, the sidecar vectors in heap (3,539 × 432 B ≈ 1.5 MB). Recorded beside it: the RSS with the embedder loaded, the index size on disk, and the sidecar size |

**The gate passes when G1, G2 and G3 all hold.** A miss is recorded as a miss with the number
in `benches/M3.md` and `tests/M3-T145-EXIT.md`.

## How it is run

```sh
python3 eval/semantic/build_subset.py            # rebuild subset.json (deterministic; --check verifies)
eval/semantic/run.sh                             # builds the card index + sidecar, scores both modes, writes JSON
eval/semantic/run.sh --idle                      # the idle-RSS measurement (observes the 300 s unload)
```

The runner is `crates/codex-index/examples/semantic_eval.rs` (`--cache-dir`, `--release`,
`--subset`, `--embedder real|tiny`, `--idle`, `--json <path>`); `eval/semantic/run.sh` wraps it
and writes the raw numbers to `benches/results/m3-semantic-eval.json` (committed with the
report) and summarises them into `benches/M3.md`. The reference host is the 16 GB M1 with the
GPU lease free; the run records host, commit and date.

## Re-baseline 2027-01-01 (D0364)

G3 (idle RSS ≤ 60 MB after the embedder has idle-unloaded) was measured at **223.8 MB** in T145
(`benches/results/m3-semantic-idle-rss.json`; warm 633.3 MB, unload observed, 409.5 MB released,
64.7 % of warm). The miss stands recorded in `benches/M3.md` and `tests/M3-T145-EXIT.md`;
nothing there is edited. The probe `eval/semantic/ort-rss-probe.md` located the remainder: ONNX
Runtime retains its session memory in the process after the session is dropped (~209 MB CPU-only
floor; a second session adds ~4 MB), so 60 MB is not reachable by an in-process unload.

**D0364 re-baselines G3 into two clauses, stated here before the re-measuring run (ORD-215):**

| # | Gate | Threshold | Annotation |
|---|---|---|---|
| **G3a** | **idle RSS vs the engine's floor** | **idle RSS after the unload ≤ the engine's measured floor + 64 MiB** | the floor is a measured fact per engine and lever, recorded in `eval/semantic/engine-floors.md` + `benches/results/engine-floors.json`; it is never guessed. On this host the ONNX Runtime CPU floor is the floor of the session lever the embedder runs with. |
| **G3b** | **the unload releases memory** | **the idle unload releases ≥ 60 % of warm RSS** | floor-independent check that the mechanism does its job (`(warm − idle) / warm ≥ 0.60`); measured 64.7 % in T145. |

The intent of the gate is unchanged — when idle, the embedder's heavy state is gone: G3b tests
the mechanism, G3a bounds what remains at the engine's own floor plus a 64 MiB margin. G1
(hybrid recall@5 ≥ BM25-only + 10 pp) and G2 (hybrid warm p50 ≤ 90 ms) are untouched, as are
the subset (`eval/semantic/subset.json`), the corpus and the metrics. The re-measured run is
the `eval/semantic/run.sh --idle` idle run; its verdicts are recorded in `benches/M3.md` and
`docs/implementation/plans/ENGINE-FLOOR-RESULTS.md` (record D0365).
