# Recall, models, learning, prompts, profiles

*Reading edition — generated from `docs/implementation/spec/` by `tools/docs/build_design.py`. The normative source is the implementation spec; this is the same text grouped for a reader.*


## 25. Subsystem: discovery (recall)

> **In brief** — *Concept:* discovery: what a card is, the retrieval stages, the query shapes the router recognises, index layout and versioning, our own vector store, maintenance and evaluation · *Basis:* T6 ('no compromises'); V21; D9 (seeds cover our material only) · *Stance:* one recall operation fuses fuzzy, lexical and semantic results, annotated and self-sufficient · *Implementation:* an embedded index (tantivy-style lexical + vector namespace per model); embedding budget stated · *Edges:* not yet reviewed; the freshness rule for package descriptions is explicit (D9)

### 25.1 What a card is

Every hit on both surfaces is the same structure, complete enough that the reader does not need a
second discovery call (R27, T8's "pick and choose"):

```json
{
  "rank": 1,
  "match": "semantic",            
  "cell_path": "shell.fish.config.paths",
  "tier": 2, "kind": "block",
  "value_preview": "[./local/bin, /opt/homebrew/bin]",
  "value_type": "List<Path>",
  "source": "~/.config/fish/config.fish:12",
  "hash": "5c1d0e8a7f0b1234",
  "desc": "PATH assignment (set -gx); 2 entries; effective after conf.d",
  "desc_origin": "generated",
  "ops": ["set", "append", "remove", "rollback"],
  "hint": "set shell.fish.config.paths += \"/opt/homebrew/bin\"",
  "stale": false, "epoch": 8412
}
```

`match` ∈ `fuzzy` · `lexical` · `semantic` · `hybrid` (i.e. found by more than one). `hint` is a
*string for a human or a model to read*, not an instruction the engine will execute — the agent
surface takes structured arguments (this is the prompt-injection boundary, §19.3).

### 25.2 Retrieval stages

```
intent ─┬─▶ fuzzy      nucleo over the path dictionary            (O(paths), no index)
        ├─▶ lexical    tantivy BM25F over path/key/value/desc    (inverted index)
        └─▶ semantic   query embed → vector scan                 (sidecar, see §25.5)
                          └─▶ RRF fuse (k=60) ─▶ [optional cross-encoder rerank] ─▶ top-k cards
```

- **Fuzzy first when the query looks like a path** (contains a dot, a slash or a bracket):
  nucleo over the dictionary of all known cell paths, which is a plain sorted `Vec<String>` rebuilt
  incrementally. At 300k paths a scan is single-digit ms (V23's claims apply to skim, not fzf, and
  we benchmark our own). This is the tier that answers "I know roughly what it's called".
- **Lexical** with `tantivy` 0.27 (V21). Schema: `path` (as a tokenised field with the segments
  also indexed separately), `key`, `value_text`, `desc`, `source_comment`, `package_desc`, plus
  `tier`, `kind`, `domain`, `epoch`, `hash` as fast fields. Boosts: key-name match > path-segment
  match > value match > desc match. BM25 wins where the user knows a word from the file ("nf"),
  and it also carries exact-flag lookups (`--cask`, `-prune`).
- **Semantic** with one dense model (R30): `jina-embeddings-v2-base-code` via fastembed (V22 —
  available there; the newer 0.5b variant is not), 768-dim, quantised to 162 MB on disk. Chunks are
  per node: `path + " " + desc + " " + value_text` truncated to 64–128 tokens (§26.3); config files that have
  no parseable nodes get file-level chunks of ~40 lines. Large files, binaries, `@secret` values
  and anything > 64 KB are not embedded.
- **Fusion** by rank, not by score (V46): `score = Σ 1/(k + rank_i)`, `k = 60` by default,
  per-source weights in config. Qdrant's default of 2 and Weaviate's `alpha` blending are noted
  (V46 adjacent) — both are knobs, not a reason to deviate from RRF in the first version.
- **Rerank** (optional, off by default): a cross-encoder over the top 25 (`bge-reranker-base` is
  1.1 GB fp32 — the reason it is optional and lazy, V22). The decision to turn it on belongs to a
  measurement (§25.7), not to taste.
- **Dedupe and group** by cell path, then by file; a file that contributes more than 3 hits is
  collapsed to one card with `more: 4`.

**Round-14 (C87-5, C87-28).** Every chunk — parsed or unparsed — passes the `codex-redact`
`SecretScrubber` before tantivy tokenisation and before ONNX embedding; unparseable files are
chunked at 64–128 tokens (§26.3), not 512, and are excluded from embedding when flagged.
`§25` and `§26` are one discovery chapter in two halves: §25 owns cards, store, fetch; §26 owns
signals, fusion, models and ranking; duplicated text in §25 is superseded by §26.

### 25.3 Query shapes the router recognises

| Shape | Example | Route |
|---|---|---|
| literal path | `shell.fish.config.paths` | resolve, no search |
| path prefix / partial | `shell.fish.config` | fuzzy over dictionary, filtered by prefix |
| name-ish query | `worker_processes` | lexical + fuzzy |
| natural language | "where does my PATH get set" | semantic + lexical, RRF |
| package intent | "terminal file manager" | `pkg.search` over manager metadata + corpus, then semantic if enabled |
| flag lookup | "sort by numeric reverse" | authored command/flag corpus (seed, D9) |

### 25.4 Index layout and versioning

```
~/.cache/codex/index/
  meta.json                 schema_version, chunker_version, embed_model{id,dim,quant}, built_at
  tantivy/                  tantivy index directory
  vec/<model_id>-<dim>-<quant>.bin   mmap: header + count + [id:u32, code] records
  paths.dict                newline-delimited cell paths, sorted
  seed.tidx.zst             optional packed seed (D10): our authored corpus only
```

- A vector namespace is keyed by `(model_id, dim, quant, chunker_version)`; a change builds a
  second namespace and swaps `meta.json` atomically when the rebuild completes (blue-green, V55).
  Queries read `meta.json` once per call and refuse to embed with a different model than the index
  was built with (`E_INDEX_VERSION`), which is the half-migrated-geometry guard.
- Rebuild triggers: schema change, model change, chunker change, or `codex index rebuild`. A full
  rebuild is a background job and reports progress through `status()`.
- Deletion: tombstone by `hash`; compaction when tombstones > 20%.

### 25.5 The vector store is ours (V21)

tantivy has no vector field (V21), so the dense half is a sidecar file we own, mmapped:

- **Default: 1-bit binary codes.** 768 bits = 96 bytes per vector; 300k nodes ≈ 28.8 MB. A query
  scans every code in a single pass by Hamming distance and keeps the top 256.
- **Rescore tier.** Those 256 are rescored against int8 vectors (768 B each, 230 MB at 300k), which
  is what keeps ordering at rank boundaries from being decided by a 1-bit approximation. Practical
  choice for v1: store int8 (230 MB) + 1-bit (29 MB) = 259 MB at 300k nodes, rescore the top 256
  from int8. If NFR6's 250 MB binds, drop the int8 tier and rescore only the top 64 — or hold no
  int8 at all and accept Hamming-only ordering, with the recall loss measured.
- **Sizing sanity (V48, V49):** 768-dim f32 is 3,072 B/vector — 921 MB at 300k, which is why f32 is
  not stored. Exact scan measured on an M1: 10k 0.93 ms, 100k 10.5 ms, 200k 20.9 ms (f32). With
  1-bit the byte volume falls 32×, so an exact scan stays in single-digit ms at these sizes — the
  reason there is **no ANN/HNSW in v1** (D13). ANN is added when the corpus or the latency demands
  it, with the measured number as the trigger.

**Round-14 (C87-12, C87-15).** Mutable mmapped sidecars are forbidden: the vector store is
strictly immutable read-only (`0400`) base segments (write temp → `fsync` → atomic rename, swapped
with `ArcSwap<VecSnapshot>`) plus an in-memory/WAL delta buffer merged into a fresh segment on
compaction. This removes the `SIGBUS`/aliasing UB of concurrent compaction. `NFR6` is reconciled
to **≤ 400 MB at 300k nodes** (1-bit 28.8 MB + int8 230 MB + tantivy 60–120 MB + paths 15 MB); a
1-bit-only lite default is ≤ 165 MB with int8 opt-in.

### 25.6 Index maintenance and the embedding budget

Embedding throughput on CPU for a 161 M-parameter encoder is on the order of tens of chunks per
second — which makes "embed everything" untrue at first run. Three consequences, all specified:

1. **Priority order for vectors**: tier-2 config files and `bin.*`/flag corpus first, then package
   metadata, then T0 files, then the rest. `@semantic = true|false` on a node, and
   `semantic_coverage` in `status()`.
2. **Delta only**: `notify` → re-hash → if changed, re-chunk that node and re-embed it (~one node,
   tens of ms); queued behind an idle gate so a burst of writes does not thrash.
3. **Seed** (D9/D10): the shipped seed contains only material we author or may redistribute — the
   command/flag semantics table, format schemas, our own descriptions. It is *not* a corpus of
   Homebrew or nixpkgs descriptions, for three independent reasons: Homebrew 7.x no longer keeps
   `formula.jws.json` on disk (V28 — only `formula_names.txt`), nixpkgs has no local description
   store at all (V32), and redistributing 50k descriptions into a binary has a licence question
   nobody in the conversation answered. The "15 MB seed with 50k packages" from Turn 7 is therefore
   withdrawn.

**What the round-12 research settled (v1.2).** The stack is configurable in three points (V285):
≈ 200 MB (bge-small / arctic-xs / jina-code **int8** only), ≈ 700 MB (jina-code int8 + Qwen3.5-0.8B
Q4 + a lazy jina-turbo reranker), ≈ 1.5 GB (EmbeddingGemma-300M Q8 + bge-reranker-v2-m3 int8 +
0.8 B Q4). Three corrections to the earlier numbers: jina-code's 162 MB is the **int8** file —
fastembed-rs registers the 641 MB fp32 one, so NFR6's 200 MB budget holds only for a custom
quantised entry (V278); fastembed-rs 8.0.0 lacks Qwen3-Embedding, Qwen3-Reranker and
EmbeddingGemma-2, and the Python package dropped its zero-shot classifier (V279), so the models we
pick get their own ONNX entries; and `embeddinggemma-300m` is a 2025 model — **EmbeddingGemma-2**
(2026-09-14, Apache-2.0, 270 M, 8 K context, 78.68 code MTEB) is the successor (V280). Licences
improved in 2026: Gemma 4 and Qwen3.5 are Apache-2.0, so a fine-tune on those bases may ship
(V281); Llama 3.2's community licence and the CC-BY-NC rerankers may not.

Timings on the M1/16 GB host, 1,000 chunks warm: MiniLM 8.5 s, bge-small 13.4 s, nomic-Q 16–20 s,
jina-code 44.8 s, embeddinggemma-300M 47.7 s, Qwen3-Embedding-0.6B-Q 166–187 s (V282) — which is
why **seed embeddings are a build-time job** (300 k nodes at 0.6 B would be ~14 h at runtime).
Reranking costs 9.1 ms/pair for jina-turbo and 76 ms/pair for bge-v2-m3-int8: a shortlist only,
≤ 20 (V283). And the weak link — zero-shot classification into a ~200-label taxonomy — is weak
everywhere it was measured: 0.61–0.62 macro-F1 at ≤ 77 labels for the best zero-shot method
(BTZSC, ICLR 2026) and 7 % for a small instruct model on BANKING77; a LoRA fine-tune lifts an
0.8 B model to 74–78 % on the same tasks in ~42 min on 4 GB (V284). Build-time classification is
therefore a **fine-tuned or embedding-kNN classifier over our own labelled seed**, with a
capable build model (Qwen3.5-9B Q4, or hosted at ≈ $1–4 per 10k items) producing the labels and
the taxonomy, not a runtime prompt.

**Round-14 (C87-28) / round-15 (D134).** The model tiers are the three of §26.8 / §30.6 (`slim`
400–700 MB, `standard` 2.0–2.5 GB, `max` 4–5 GB soft, all including optional local-LLM budget) with
one runtime backend per tier; `D27`/`R41`/Annex I.5's `full`/`lite` pair and §11.5's separate 1.7B
`llama.cpp` tier are superseded. §25.5's int8/1-bit sizing stays as the vector-store arithmetic
inside `max`.

### 25.7 Package descriptions: an explicit, freshness-stamped acquisition (D9)

The consequence of V28/V32 for `pkg.search` (R18) must be faced rather than designed around:

| Manager | Names | Descriptions | Source |
|---|---|---|---|
| Homebrew | local, free (`formula_names.txt`, `cask_names.txt`) | not local in 7.x; `brew search --desc` is a subprocess (use `--formula --cask`, not `--formulas`, V29); a JSON API endpoint exists | cache dir + opt-in fetch |
| apt | local (`/var/lib/apt/lists/*_Packages`, possibly `.lz4`, V30) | **local**, includes Description | direct parse |
| Nix | profile manifest (V31) | **not local**; `nix search` evaluates a flake and fills an eval cache; `packages.json.br` is remote (V32) | opt-in fetch, or eval cache if the user already ran `nix search` |
| Corpus | — | man one-liners, `--help` first lines | lazy, per binary |

Design: `pkg.describe` is a separate, explicit operation with three modes — `local` (default:
whatever is on disk), `cache` (use a previously fetched corpus, timestamped), `fetch` (network, one
documented source per manager, records `@corpus_fetched_at`, refuses in a sandboxed config). A
`pkg.search` result card carries `@source` of the description: `apt:list`, `brew:cache`,
`corpus:fetched 2026-12-18`, or `none`. Searches never silently spawn a package manager.

### 25.8 Evaluation, so "no compromises" (T6) is measurable

- A 250-query set, versioned in the repo: 100 "I know the name" (fuzzy), 80 "I know a word in the
  file" (lexical), 70 "I know what I want" (semantic), each with the expected cell path(s). Built
  from the fixture corpus (§J), so it is reproducible on any machine.
- Metrics: recall@5, recall@10, MRR, and median latency per route. Gates: hybrid must beat
  BM25-only by a margin stated *before* the model is shipped (proposed: +8 points recall@10 on the
  semantic subset); a route that does not clear its gate is not enabled by default.
- Hybrid weighting is tuned on this set only, and the numbers are recorded with the index version.

### 25.9 Unit text, the embedding tiers, and the adopted retrieval hooks (v3.7)

**What is embedded is measured, not chosen.** The unit text per kind was tested against six jobs in
`2-R47` and fixed to one variant each (D207's evidence): **C0** `name — first sentence of synopsis`
for a program, **O2** `label (forms): description` for an option, **D2** `title_line — summary` for
a doc page, **E0** `name: description` for env/config, **K0** `knob (kind): name_desc` for a knob.
C0 won recall@5 0.630 against C1 0.565 / C2 0.609 / C3 0.609; O2 0.914 beat O1 0.604 and O3 0.706;
D2 0.245 marginalised nothing at 6.8 chunks per unit (D3 buys nothing over it); E0 0.993 against E1
0.502. The **index build time is a first-class metric**: bge-small int8 takes 1.0 h at 200k units
(17.9 ms/unit measured), Qwen3-Embedding-0.6B is modelled at 17.8 h, the 4B/8B "ultra" models at
120–226 h, and a full API pass costs $7–12 — so the tier list is **LIGHT bge-small** (the control),
**STANDARD Qwen3-Embedding-0.6B** (granite-311m-r2 and harrier-0.6b as alternates), **ULTRA as an
API or offline-once pass** rather than a local model, and a **reranker** (bge-reranker-v2-m3
measured at 933 ms / 10 candidates) that is too slow for query time. Licence is a column, not a
filter (§33.6).

**Contextual unit text X1** (adopted, hook): `<program> – <kind> – <section> – <subject>: <asset
text>` as a variant next to C0/O2/D2/E0/K0, tested on the `2-R47` bench — the field reports −35 % to
−67 % failed retrievals@20 from contextual chunk headers, with an independent replication at
+7.5 pp pass@5, and the largest effect expected on the short kinds (knob, env).

**The retrieval hooks adopted from the distillation survey (`2-R72`, D214)** — each a named hook,
each measured on its own bench before it is enabled, none adopted on appeal:

| Hook | What it is | Where it lands |
|---|---|---|
| **P1 evidence pack** | the context plan's three-block feed: anchor first, declared fields as `<field>: <value>` lines, ≤ 3 related claims (tier-tagged), ≤ ~450 tokens, no example before the anchor | §32.12 (`ctxplan-v1`) |
| **P2 atomic claims, gate G-L2b** | an opt-in semantic support check (`ling-gate-v1.3`): 1–3 atomic claims per asset tied to the span, a small checker (MiniCheck-Roberta-L 355M / HHEM-2.1-Open 110M) on claim vs anchor+fields, calibrated on 200 assets | §32.12 |
| **P3 contextual unit text X1** | above | this section |
| **P4 synthetic queries** | 3–5 closed-world queries per unit from harvested vocabulary only; any out-of-vocabulary term rejected; a synthetic query set and an instruction-prefix test | a recall bench |
| **P5 sufficiency gate** | `retrieve` returns (answer, span, score, sufficiency) and abstains when the score is low or the predicate is absent; 20 unanswerable cases added, a correct-abstention rate reported | this chapter |
| **P6 lexical-first intent index** | BM25 over the routines, the capability classes and the surface nodes, dense as fallback; documents stay dense-only (tool retrieval is a different distribution: BM25 NDCG@5 0.853 vs dense 0.834) | §34.2 |
| **P7 ultra → 4B distillation corpus** | persist (anchor, fields, ultra text, gate outcome) during the card marathon; after ≥ 1k accepted pairs, LoRA/SFT the 4B on accepted rows, staged by kind, evaluated on the `2-R71` holdout | §32.12 |
| **P8 reranker distilled into the embedder** | top-30 pools → reranker scores → LoRA Qwen3-Embedding-0.6B, listwise KD with synthetic queries and positive-aware negatives | after the docs job |
| **P9 invariant prompt prefix** | system + grammar + schema + example → anchor → record → ask, `-np 1 --cache-prompt`, TTFT measured — protects the −73 % state reuse of §30.7 | §32.12 |

**Rejected, and why** (kept in the register so the question is not reopened by preference): raising
the G-L2 floor above 0.80 or reading a G-L2 failure as invention (the best small checkers are at
65–69 %, so the failures are paraphrase); grammar as a semantic gate; semantic chunking; chunk-level
KV caching; GraphRAG community summaries for fact lookup; hybrid dense+TF-IDF (measured loss on this
corpus); online rerankers by default; a judge from the producing family. **Abstention is the known
weak point** of local models (adding context makes them overconfident), which is why P5 is a gate and
not a prompt.

## 26. Semantics, fusion and the models

> **In brief** — *Concept:* the retrieval algorithm: three signals and their failure modes, what is embedded, rank fusion and rerank, query understanding, the index, the model tiers and timings, the build-time classifier, measurement, and what the model may never do · *Basis:* round-12 model research (V278–V285) and round-13 prior art · *Stance:* fusion of lexical, fuzzy and dense; rerank a shortlist; the model supplies labels and vectors, the resolver decides · *Implementation:* BM25 via tantivy with code-aware tokens; 1-bit codes + int8 rescore; namespaced vectors; seed embeddings at build time · *Edges:* the evaluation set does not exist yet; the synonym table is a seed

The discovery stack is where the project's "natural language" claim is either earned or lost. This
chapter sets out the algorithm of recall and the role of every signal in it: what is indexed,
how a query is expanded, how lexical, fuzzy and dense results are fused, when a reranker is worth
its milliseconds, which models are candidates and at what size, how the index is built and rebuilt,
and how the whole thing is measured. The concept is §5.4–5.8; the data model §7; the contract that
consumes results §16.

### 26.1 The problem, stated precisely

A query is a short, underspecified description of something the user or agent believes exists:
`the thing that shows disk usage`, `temp dir`, `last week's csv`, `dupes`, `~/Dowloads`. A record
is one of four kinds: a **cell** (path + value), a **tool** (a binary card), a **package** (a
catalogue entry), a **chain** (a saved plan). They differ in what a good match means — a cell
matches on address segments and description, a tool on name, summary, capabilities and options, a
package on name and description, a chain on its intent sentence — and in what a miss costs
(resolving a wrong cell is cheap; running the wrong tool is not). Recall therefore ranks within
kind and returns kind-tagged cards; it never mixes a file with a package in one undifferentiated
list.

### 26.2 Three signals, three failure modes

- **Lexical (BM25)** over names, paths, summaries and cards. Strong on identifiers, flags and
  rare words (`fclones`, `--one-file-system`, `TMPDIR`); blind to synonymy (`dedupe` ≠
  `duplicate finder`) and to paraphrase.
- **Fuzzy** — trigram similarity and bounded edit distance over identifier-shaped tokens. Strong
  on typos and truncation (`Dowloads`, `jdupe`); useless for meaning; fast enough to run over
  all candidate names as a prefilter.
- **Dense (embeddings)** over the descriptive text. Strong on paraphrase and intent (`remove
  duplicate files` ≈ `dedupe`); weak on exact strings, identifiers and numbers; needs an index
  and a model.

Fusion is not optional in a system where the same user writes `fclones` one minute and "find
duplicate files" the next: each signal covers the others' blind spots.

### 26.3 What gets embedded, and how it is cut

The unit is a **card** — the smallest self-sufficient thing — not a file. For cells: address
segments + `@desc` + facet values. For tools: name, summary, capability labels, the option
summary (not the whole man page). For packages: name, description, categories. For chains: the
canonical sentence + node verbs. Text is cut at ~64–128 tokens with a small overlap when a record
exceeds the model's window; long records produce several chunks under one card id, and a hit on
any chunk returns the card once (deduplicated by id, best score kept). Chunk provenance is
stored so the card can show *which part* matched (`matched: "options: -n, --no-clobber"`).

### 26.4 Fusion: reciprocal ranks, then a rerank

Two families of fusion exist and the design uses both in order:

1. **Rank fusion** — Reciprocal Rank Fusion, `score(d) = Σ w_s / (k + rank_s(d))` with `k = 60`
   (Cormack et al., 2009), weights per signal (lexical 1.0, fuzzy 0.4, dense 0.8 by default,
   tuned per kind). RRF is chosen over score normalisation because BM25, edit distance and cosine
   live on incomparable scales and RRF is robust to that without a calibration set. Ties break on
   provenance and recency, never alphabetically.
2. **Cross-encoder rerank** — the top 20–30 fused candidates are re-scored by a reranker against
   the original query, when one is loaded. It is the only component that sees query and candidate
   *together*, and it is also the only one that costs tens of milliseconds per pair (9.1 ms/pair
   for jina-turbo, 76 ms/pair for bge-reranker-v2-m3 int8 — shortlist only, §26.8).

A third element sits before both: **query analysis** (§26.5) decides which signals are worth
running (an identifier-shaped query with a flag token skips the dense pass and goes straight to
lexical + fuzzy; a sentence runs all three).

**Round-14 (C87-15) — calibration and rerank budget.** Raw RRF scores (`max 2.2/61 = 0.0361`) are
never reported as `0.8/0.5` bands. A calibration stage maps `(rrf_norm, top1_margin,
signal_agreement, rerank_logit?) → p_relevant ∈ [0,1]` by isotonic/Platt regression fitted on the
eval set (§25.8/§26.9); `strong/plausible/weak` apply to `p_relevant` (§26.13 corrected). The
interactive rerank shortlist is `K = 8` with `jina-turbo` (async-streamed after RRF cards render in
≤ 35 ms); `bge-v2-m3` is reserved for `--deep`/offline. `§26.10` aligns to Annex I.2
(≤ 90 ms p50, ≤ 200 ms p99).

### 26.5 Query understanding before retrieval

A short, typed pre-pass classifies the string and rewrites it for each signal:

- **shape**: an address (`env.TMPDIR@planes`), a path (`~/Downloads/x.csv`), a flag (`-n`), an
  identifier (`fclones`), a sentence (`remove duplicate files`), a glob (`*.csv`), a
  natural-language date phrase (`last week`). Each shape routes to its resolver first; recall is
  the fallback, not the first move.
- **expansion**: plural/stem (`dupes` → `dupe`, `duplicate`), case folding, separators
  (`one_file` ≡ `one-file` ≡ `one file`), and a small synonym table seeded with the capability
  taxonomy (`dedupe` → `duplicate`, `free space` → `disk usage`) — expanded terms get a lower
  weight, not equal weight.
- **date and number phrases** are parsed to absolute ranges/values and echoed in the dry-run
  ("recent" → `mtime >= 2026-12-15`), never silently widened.

The parser is a small grammar and table; the model is not involved. When the shape is not
classified — a novel sentence — the dense pass carries the query and the optional parser model
may produce a structured intent (§15.2).

### 26.6 The index: one store, three kinds

- **Lexical**: tantivy per corpus (cells, tools, packages, chains), fields weighted (name 3.0,
  summary 1.5, body 1.0), a tokenizer that does not split `snake_case`, `kebab-case`, `camelCase`,
  path segments or `--flags` (split *and* keep the whole token — both are indexed).
- **Dense**: vectors in a sidecar keyed by `(model_id, dim, quant, chunker)` (D14) — a model change
  never mutates an index in place. Default v1: exact scan over the corpus with 1-bit codes for the
  first pass and int8 rescoring of the top candidates (V49: 100k f32 scan 10.5 ms; 500k chunks or
  p95 > 100 ms → HNSW, D13).
- **Build & rebuild**: the index is blue-green — build new namespace, validate a probe set against
  it, swap, delete old. Queries carry the model id they were embedded with; a mismatch refuses
  and triggers a re-embed rather than serving incomparable distances.
- **Seeds**: the seed corpus (types, packages, tool cards for the baseline) is embedded at build
  time — not at first run — because CPU embedding is slow at the sizes that matter (1,000 chunks:
  8.5 s MiniLM, 44.8 s jina-code fp32, 166–187 s Qwen3-Embedding-0.6B, V282). A runtime delta
  embeds only what changed.

### 26.7 What an embedding may never see

Secrets are excluded before embedding, not redacted after: an embedding is a fingerprint that
survives redaction (D16). Cell text under a secret facet is not chunked; package descriptions and
man pages are public; paths are embedded by basename and depth, not by full literal content where
a path may carry a token. The index is local, the vectors are not exported, and `recall` refuses
to search anything the caller has no grant to read.

### 26.8 The models, sized and timed

The stack is one embedder (always), one reranker (optional, lazy), and one parser (optional, for
sentences outside the grammar). Candidates from round-12 research (V278–V285):

| Tier | Embedder | Reranker | Local LLM | Soft runtime target (round 15, D134) | What it buys |
|---|---|---|---|---|---|
| **slim** | bge-small-en-v1.5 / arctic-xs / jina-code **int8** (32–162 MB) | — | optional slim companion LLM (0.35–0.5 GB, e.g. Qwen3.5-0.8B Q4) | **400–700 MB** | lexical+dense fusion, fuzzy, grammar; a slim LLM for parsing and companionship when it fits |
| **standard** (default) | jina-code int8 (162 MB) | jina-turbo (lazy, 80 MB) | Qwen3.5-0.8B/2B Q4 (≈0.5–1.3 GB) | **2.0–2.5 GB** | code-aware recall, reranked shortlist, fluent NL → contract |
| **max** | EmbeddingGemma-300M/EmbeddingGemma-2 Q8 | bge-reranker-v2-m3 int8 | Qwen3.5-2B/4B Q4 or 0.8B + LoRA adapter (≈1.3–2.7 GB) | **4–5 GB soft upper bound** | stronger multilingual/code, deeper rerank, a capable local LLM for NL, structured output and companionship; may become the default when NL fidelity warrants (D134) |

**Measured (v3.0, round 16 — Annex O.3).** Q4_K_M at 4K context, Metal: **0.8B 793 MiB, 2B 1,485 MiB,
4B 3,000 MiB** (files 508 / 1,222 / 2,614 MiB); CPU-only adds ~500 MiB at the same context. ORT
embedders and rerankers (CPU EP, peak): bge-small int8 **442 MiB**, EmbeddingGemma-2 Q8 **1,484**,
Qwen3-Embedding-0.6B int8 1,913, bge-reranker-v2-m3 int8 **1,696** (Annex I.6 charged 0.60 GB — 2.8×).
Tokenizers: 35 MiB at 30k vocabulary, **353 / 382 / 150 MiB** at 250k / 262k / 152k (charge 0.05 GB).
With these numbers `standard` holds **only at its ceiling and only with the small int8 embedder**
(2.19 after load / 2.51 peak; with EmbeddingGemma-2 it is 3.60 GB and fails), and `max` at 4B@8K +
EmbeddingGemma-2 + reranker is **7.07 GB** — it holds at 4.20 GB (4B@8K, small embedder, reranker
off), 4.28 GB (2B@8K, small embedder, reranker on) or 4.47 GB (4B@16K, small embedder, no reranker).
D143 applies. 

**The tiers are soft constraints** (revised in round 15, D134; §30.6): each is an *aim*, sampled as
the process resident set (weights + runtime arenas + KV cache + resident index pages), reported
against its target, and never a hard OOM gate. When loading an asset would cross the target, the
governor degrades in a fixed order — reranker first, then the LLM to the next smaller size or off,
the embedder last — emits `model.degraded`, and the caller keeps working. `max` may become the
default if the local model demonstrably carries the NL and structured-output path; that is an
accepted configuration, not a failure. `D125` is revised to these names and targets; the round-14
"minimal/balanced/generous ≈200 MB/700 MB/1.5 GB" table is superseded.

Notes that constrain the choice. jina-code's 162 MB is the *int8* file; fastembed-rs registers
the 641 MB fp32 one, so the minimal tier fits NFR6 only with our own ONNX entry (V278).
fastembed-rs 8.0.0 lacks Qwen3-Embedding, Qwen3-Reranker and EmbeddingGemma-2, and the Python
package dropped its zero-shot classifier (V279) — chosen models get their own ONNX entries and
their own preprocessing. EmbeddingGemma-2 (2026-09-14, Apache-2.0, 270 M, 8 K context, 78.68
code MTEB) is the current best small embedder candidate; Gemma 4 and Qwen3.5 are Apache-2.0,
so a fine-tuned classifier on those bases may ship; Llama 3.2's community licence and CC-BY-NC
rerankers may not (V281). Models load lazily and unload when idle (D10); the embedder is loaded
first and stays.

### 26.9 Building the semantic layer — the build-time pipeline

The expensive work happens once per release, not per query:

1. **Labels.** A capability taxonomy (~200 categories, two levels) and a tagging of a seed set
   of descriptions by a capable build model (Qwen3.5-9B Q4 locally or a hosted model at ≈
   $1–4 per 10k items, V286), reviewed by hand to a few thousand clean examples.
2. **Classifier.** Zero-shot classification of 200 labels is weak — 0.61–0.62 macro-F1 at best
   for the strongest method and 7 % for a small instruct model (V284). So the build trains a
   classifier: a LoRA on an 0.8 B base (74–78 % in 42 min on 4 GB, V284) or an embedding kNN over
   the labelled seed — the cheaper option to try first, with the fine-tune as the upgrade.
3. **Seed pass.** Every catalogue record and tool card gets labels, embeddings and a one-line
   summary; the result ships as data (D119, §13.1).
4. **Evaluation set.** 200–500 real queries per kind with judged answers, kept in the repo; every
   model or weight change is scored on it before shipping (§26.10).

### 26.10 Measuring it

Recall@5 and nDCG@10 per kind, and — more important — the **end-to-end rate**: the share of
natural-language requests that reach a correct, verified chain without an extra question.
Failure cases are kept as tests (a query that returned `du` instead of `dust` stays in the set).
Latency is budgeted per stage (query analysis 1 ms, lexical 5 ms, dense scan 10–20 ms, rerank
≤ 30 ms), and the whole recall is under the 90 ms p50 target of §I.2.

### 26.11 Where it fails, and what the design does about it

- **The synonym gap** (user says "big files", card says "disk usage"): the capability taxonomy
  seeds the synonym table; a miss is reported with nearest cards, not an empty result.
- **The identifier/word split** (`dupes` vs `fdupes`): fuzzy and the whole-token rule.
- **Model drift** (embedder changed): namespaced namespaces, blue-green swap, probe set.
- **Too many candidates** (>500 cards): pagination with a stable cursor; the top 20 are reranked,
  the rest keep RRF order.
- **A stale index**: `@stale` on the index; recall says how old; a rebuild is queued, not waited
  for.

### 26.12 What the model is never asked to do

Not choose the command; not write argv; not decide a write; not rank on its own without the
fusion of the other signals; not see a secret; not be required (every path above degrades to
lexical + fuzzy + grammar when no model is loaded). These are P8 restated as an algorithm: the
model supplies *labels and vectors*, the resolver supplies the *decision*.

### 26.13 Calibration, and matching capabilities before a step exists

Two additions from the round-13 prior-art pass (§27.15). First, **score bands are documented and
calibrated**: the fused score is not shown raw; `recall` reports `strong ≥ 0.8`, `plausible
0.5–0.8`, `weak < 0.5` **on the calibrated probability `p_relevant`** (§26.4), with the boundaries set on the evaluation set (§26.10) and revisited when
the weights change — so a caller can tell "this is the thing" from "this is the nearest thing".
Second, **capability matching is the same pipeline as recall**: candidate capability labels are
retrieved (lexical + dense), reranked, and only then schema-checked (`capability.*@providers`,
option arity) before a node exists. No step is created from a label that has not passed the
schema check (the round-13 list's item 15), which is the rule against a capability surface
becoming an attack surface: a description grants nothing, declared effects only.

## 27. Chains: synthesis, resolution and execution

> **In brief** — *Concept:* chains from both directions: slot kinds and their resolvers, the resolution algorithm, deterministic argv synthesis, universal stages, postconditions, dry-run, cost, saved chains and the plan cache, repair, composition · *Basis:* §14, §15, §16 and the round-13 research on planning and provenance · *Stance:* one chain structure with two front doors; no shell string is ever assembled · *Implementation:* each slot kind has one resolver; the synthesizer is table-driven from the tool card · *Edges:* cost model uncalibrated; plan cache key untested; parallel prefix leases (§27.14)

A **chain** is the project's unit of doing: a directed acyclic graph of nodes where every node is
a typed operation on values the graph already resolved, carrying what must be true before it runs,
what must be true after, how to preview it, and how to undo it. The contract (§16) is its wire
form, the intent (§15) its sentence, the transaction (§15.9) its record. This chapter is the
algorithm: how a chain is built from either direction, how slots resolve, how argv is composed,
how cost is estimated, how chains are cached, repaired and composed.

### 27.1 The shape

```
Chain := { id, skeleton?, params[], nodes[], edges[], postconditions[], rollback?, budget }
Node  := { id, kind, when?, op, args{name: SlotValue}, timeout, retries, on_fail,
           depends_on[], evidence[], postcondition?, undo?, dry_run? }
SlotValue := resolved(v, prov) | literal(v) | ref(node.cell) | unbound(candidates[])
```

Node kinds are those of §16.3: `cell` (a read), `tool` (a binary invocation), `expr` (§8), `contract`
(nested chain), `condition`, `iterate`, `parallel`, `sequence`, `wait`, `assert`, `report`, `ask`.
Every chain is closed by three nodes the synthesizer always adds: an **enumerate** (bounded,
counted), an **act**, and a **verify** whose postcondition is the chain's claim (§27.7).

### 27.2 The two directions meet in one structure

**Bottom-up** starts from the typed call the user or agent writes:
`fs.move(glob="~/Downloads/**", types=["public.image"], mtime=">=2026-12-15", dest="~/Pictures/archive")`.
Arguments are typed at the call site; each maps to a slot already resolved (or unbound and
offered). The call is a chain with the verb's default body.

**Top-down** starts from the sentence: `move my recent photos I have downloaded to my photos
archive`. The understanding stage (§15.2) produces an intent record; the skeleton stage produces
`move {selector: ?recent, ?downloaded, ?photos} → {dest: ?my photos archive}`; the resolution stage
fills the slots from the graph. The *result* is the same chain, with `prov` on each slot recording
whether the value came from the sentence, the graph, a default or a choice.

That identity is the design's centre of gravity (§5.9): one chain structure, two front doors, and
a plan that can be rendered as a sentence, a typed call, a table or argv.

### 27.3 Slots and their resolvers

| Kind | Resolves against | Evidence shown | Example |
|---|---|---|---|
| `enum` | the verb table / option enum of the capability | the verb's description | `move`, `copy`, `link` |
| `path` | `fs` cells, `ctx.history`, aliases, mounts | exists? type? size? last touched | `~/Pictures/archive` |
| `glob` | the same + the pattern grammar | the expansion count | `~/Downloads/**/*.jpg` (14 matches) |
| `type` | the merged type records (§13.2), by magic first | MIME/UTI, magic match | `public.image` |
| `date` | the date grammar + today's date | the absolute range | `recent` → ≥ 2026-12-15 |
| `number` / `math` | literal, `expr`, or a cell | the value and unit | `-newermt`, `--max-size 50M` |
| `tool` | capability providers: present binaries → catalogue | present/installable, size, licence | `fclones` vs `rmlint` |
| `lang` | `dev.lang.*`, `dev.build` | interpreter + version | `python3` 3.14.2 |
| `filter` | a predicate over the enumerated set | what it keeps/drops | `mtime`, `size > 1M`, `ext in` |
| `env` | planes (§10) | plane and value | `TMPDIR@user-shell` |
| `arg` / `switch` | the tool card's option schema | the option's summary | `--no-clobber`, `-n` |
| `chain` | the chain library, by intent | what it does and its parameters | `chain.photo-import` |
| `condition` | a predicate the graph can evaluate | the truth now | `sys.power.source == ac` |

Each kind has one resolver with a fixed contract: `(slot, context) → candidates[]` where a
candidate is `{value, label, prov, score, why}`. The **context** is the partial chain, the graph
epoch, the caller's grants and the session's working directory.

### 27.4 Resolution: from candidates to a value

1. **Generate** the candidate set by kind (bounded: ≤ 50 for paths, ≤ 20 for tools, ≤ 200 for
   types).
2. **Filter** by hard constraints: deny sets (never `/bin`, `/usr/bin`, `/etc` for a destination),
   path containment for the grant, type compatibility with the slot, platform availability.
3. **Rank** by `match × provenance × context × fit` (§14.6): a value from the sentence (match
   1.0) outranks a same-named value inferred from context; an installed tool outranks an
   installable one; a path under the current directory outranks one elsewhere.
4. **Decide** by the singleton rule (D115): exactly one candidate after *parse ∧ type ∧ safety ∧
   domain*, with non-`inferred` provenance and a read-only effect, resolves silently; otherwise the
   slot stays `open` and the candidate list is returned (ghost/popup for a person, `alternatives[]`
   for an agent, §16.12). `unresolved` (zero candidates) names the closest misses and why they
   were excluded.
5. **Record** the decision on the slot with provenance, so the plan can be audited: "dest =
   `~/Pictures/archive`, from the sentence; did not exist, proposed; count 14, from glob".

The algorithm never loops: one pass, one candidate set per slot, no re-generation on user
hesitation (a second pass is the user's edit).

### 27.5 Synthesis: from slots to argv

For a `tool` node the synthesizer builds argv deterministically from the tool card:

- **Positional arguments** from the slot ordering the card declares (`mv SRC… DEST`), with `--`
  inserted before any operand that begins with `-`.
- **Switches** from the option schema: `switch(args.no_clobber) → "-n"`, `option(args.max_size) →
  "--max-size=50M"`; an option's arity and syntax come from the card (`[=`-joined vs separate
  token) and are recorded with the card's version.
- **Mode mapping**: the node's `mode: dry-run` sets the tool's dry-run form where the card has one
  (`rsync --dry-run`, `brew install -n`, `nix build --dry-run`); tools with no true dry-run
  (`mv`, `cp`, `rm`, `fdupes`, `jdupes`) carry `dry_run: null`; where there is none the
  node is not run in dry-run mode — the daemon computes the authoritative diff instead (a
  `plan` routine for the capability).
- **Environment**: the tool's `env` slot defaults to the planes' values for the toolchain, plus
  `LC_ALL=C` for parsing-sensitive calls, never a secret (secrets are handles).
- **Binary choice**: the provider picking rule — native system tool if present, the modern
  baseline tool if the capability prefers it, else the catalogue candidate the user chose.

No shell string is ever assembled. When a capability *is* a pipeline (e.g. `json.format` →
`jq`), the chain has one node per stage; the synthesizer does not glue them with `|`.

**Round-14 (C87-6, C87-37) — path materialization.** Before argv synthesis every `Path` slot is
expanded (`~` → resolved `$HOME`) and normalised to an absolute path — a literal `~/` in a
shell-less `argv` would `ENOENT`. A cross-device move (`src.st_dev != dst.st_dev`) is detected at
plan time and flagged as non-atomic copy+verify+unlink (xattr-loss warning; `._*`/`.DS_Store`
excluded from count postconditions). Relative names beginning with `-` are prefixed `./` when a
card has no verified `--`; generic proxy output prefers `-z`/`-0`/JSON codecs, since POSIX
filenames may contain `\n`.

### 27.6 Universal stages and the shape of a synthesized chain

A selector that arrives as a `Query` (v3.4, §8.11) becomes the chain's `enumerate` node directly —
the `Query` is not re-parsed, and its predicates are the node's filters; a bare glob argument to a
tool node is lowered to a `Query` before the node exists, so every selector spelling reaches the
same node shape.

Every synthesized chain gets the same skeleton around the verb's body:

```
enumerate  (selector, type, filters)      -> count, list (bounded; evidence sample)
ensure?    (capability → provider)        -> only when a provider must be installed
act        (for each item | parallel)     -> per-item results, undo record
verify     (postcondition over results)   -> ok | failed | uncertain
report     (summary, counts, evidence)     -> the card the user/agent reads
```

`iterate` wraps `act` when the verb applies per item; `parallel` overlaps independent branches;
`wait` is for the cases needing settling time (a mount, a service restart). Bounds are explicit:
`max_items` (default 1000, error `E_TOO_MANY` with a narrowing suggestion), `max_bytes`, and a
timeout per node with a chain budget.

### 27.7 Postconditions, and `uncertain`

A postcondition is a predicate over cells and results, evaluated by a routine after the node —
not by trusting the exit code. For `move`: `dst.count == before + n`, `src.count == 0`, and on
macOS a spot-check of the Photos library count where the import path was used. Three outcomes are
recorded: `ok` (the predicate held), `failed` (it did not — with the measured value), `uncertain`
(it could not be evaluated — no counter, unreadable path). `uncertain` is never retried blindly
and never reported as success; the report says which check could not be made.

### 27.8 Dry-run, two forms

The dry-run of a chain is both (a) the argv each tool node *would* receive, with the tool's own
dry-run flag applied when it exists, and (b) the **authoritative change list** computed by the
daemon from the plan: paths created, modified, deleted, services touched, packages added, bytes
moved. Where the two disagree — a tool's dry-run omits an effect — the authoritative list is what
confirmation shows and what `satisfiable` is checked against.

### 27.9 Cost, before running

Each node carries an estimate: `tool` nodes from the tool's benchmark table and the result count
(`mv` 14 files ≈ 20 ms; `fclones` over 2 GB ≈ 6 s), `ensure` from the catalogue's download size and
the measured install time, `iterate` as count × per-item estimate, `parallel` by critical path.
The chain's cost is the critical path plus the slowest branch; the dry-run shows it ("≈ 8 s, 41 MB
download"). Estimates are calibrated from the session journal's actual durations per
(message) tool and size class.

### 27.10 Saved chains, parameters, the cache

A chain can be **named and kept**: `chain.<id>` with typed parameters (the slots that were
chosen), its intent sentence, the version of the cards it was synthesized against, and the
evidence of when it last verified. This is the recipe/macro layer: `chain.photo-import()` runs the
walk-A chain on a new folder; `chain.repo-clean()` prunes merged branches. Two rules: a saved chain
re-validates its cards on use (a binary upgrade invalidates the argv form, not the chain), and a
**plan cache** keys on `(intent sentence normalised, graph epoch, card versions)` so an identical
request inside the same epoch returns the same plan without re-synthesis — and a different epoch
forces a fresh check rather than a stale reuse.

**Round-14 (C87-14) — the plan-cache key.** `PlanKey = (normalised_intent, normalised_slots, uid,
grant_digest, cwd, aliases_digest, toolchain_id, card_versions, temporal_bucket:
Option<(NaiveDate, Tz)>)`; a hit is valid only when a scoped `GraphAnchor { read_cells,
enumerated_dirs }` still matches (per-directory `DirListingHash`, never the global epoch). The
cache is never shared across agents or across midnight; `temporal_bucket` is present iff a
date/relative-time slot exists.

### 27.11 When the plan cannot be executed

- **Fallback branches** (`on_fail`) are first-class: a node may carry an alternative sub-chain
  that runs when it fails, and the report says which branch ran.
- **Repair** is bounded: a failed postcondition with a known cause (a destination missing, a
  permission refused) is offered a single amendment as a *new* plan, never patched in place.
- **No silent retry** on a node whose effect is not idempotent; retries apply to transport-like
  failures only (`E_TIMEOUT`, `E_LOCKED`).

### 27.12 Composition: nesting, iteration, inception

`contract` nodes let a chain contain a saved chain (with its own id, parameters and result); a
saved chain may itself contain another — inception is just recursion with a depth limit (3) and
a cycle check on chain ids. This is what lets a user build "shoot my export chain, then the
publish chain" without writing either, and what lets an agent propose a plan composed of chains
it has seen succeed before.

### 27.13 One worked chain, written out

```
chain photo-import-2026-12-22  (intent: "move my recent photos I have downloaded to my photos archive")
  enumerate  kind=cell  args: dir=~/Downloads depth=1, type=public.image,
                              mtime>=2026-12-15, source∈{wherefroms,quarantine,downloads}
             out: items[14], bytes=3.2G        prov: graph (fs + type records)
  act        kind=tool  tool=/bin/mv  argv=["--", "<item>", "~/Pictures/archive/"]
             iterate over items; on_fail: fallback branch (copy then remove)
             postcondition: dst.count == before+n ∧ src.count == 0
             undo: move-back per item; dry_run: null (engine diff: stat/collision/st_dev)
  verify     kind=assert  expr: fs.count(~/Pictures/archive) == 15
  report     summary: "14 photos (3.2 GB) moved; verified", evidence ≤ 20 items / 4 KB
  modes: dry-run → apply;  budget: 60 s;  cost est: ≈ 0.3 s
```

### 27.14 Open edges

The cost model is a v2.0 proposal (no calibration data yet). The plan cache's invalidation key
must be tested against a card-changing upgrade. Saved chains as a distributable artifact (signed,
versioned, sharing) is sketched in §27.10 but not specified. Parallel branches touching the same
directory need the lease semantics of §28 to be stated per path prefix, not only per file. These
are the questions a round-14 review should press.

### 27.15 What the round-13 prior art adds

The round-13 pass (`nl-chain-core-prior-art.md`, 2026-12-22) surveyed semantic parsing, entity
linking, hybrid retrieval, option extraction, provenance, recipes, LLM planning and agent-tool
security. Eighteen candidate additions were listed; twelve are adopted here as requirements or
design notes, six stay as research:

1. **A typed `IntentFrame` with span provenance** — the model returns *spans* into the sentence,
   the text is sliced by the parser; a slot value is always traceable to characters (adopted,
   R206).
2. **`slot.aliases` per cell and entity, with provenance** — synonyms stay type-checked; alias
   before fuzzy before embedding in the order exact → normalised → alias → prefix → fuzzy →
   embedding → ask (R212).
3. **NIL is first-class** — an unresolved slot is a value, not an exception; no argmax on ties
   (already D115, restated).
4. **`PlanKey` for the plan cache** — structural key (intent, normalised slots, card versions) +
   graph anchor; a cache hit is valid only when the anchor matches; otherwise re-ground (R207).
5. **Per-step cost model with a critical path and a budget** — `Cost{io_bytes, io_files,
   spawn_ms, install_bytes, tokens, risk}`, checked before confirmation; the estimate is a range,
   and `assumed[]` is structured with a handle to change it (§27.9 extended).
6. **An ambiguity taxonomy with a policy per class** — referential, lexical, scope, temporal,
   tool-choice, value, intent; each class says whether to ask, to pick the unique safe candidate,
   or to refuse (R208).
7. **Multi-witness verification** — a postcondition is necessary, not sufficient; a second
   witness (hash, count, the file's own reader) is required where the action is destructive, and
   "no undeclared effects" is checked against the declared effect set (R209).
8. **Bounded diagnosed repair** — a failure is classified, then one of: branch, compensate, or
   replan once; after `uncertain`, probe state before any retry (§27.11, refined).
9. **Provenance export** — PROV-O mapping and OpenLineage `RunEvent` facets per transaction, so a
   txn can be exported as lineage (R210; the record already carries the fields).
10. **Saga-like semantic locks on declared effects** — no 2PC; precedence and commutative-effect
    rules decide whether two branches can run together (§28.2 extended).
11. **An option ladder that stores the source per field** — card → completion spec → `--help` →
    man → observation → model span, and the version of the source recorded (the tool card already
    does this; the ladder names the order).
12. **An evaluation harness with counterfactual and anchor variants** — exact-valid plan rate,
    execution success, postcondition pass, clarification rate, cost; a query set with altered
    state to check that reuse re-grounds.

Left as research: the ontology alignment to schema.org Action and SosA (optional profile), the
recipe library's distribution format, model-side plan search (ReWOO/ToT class), deferred
capability search with untrusted descriptions, the refinement-type encoding of postconditions, and
the contract of a hosted reference evaluator.

The top risks the pass names, and where each is answered: *schema-valid ≠ value-right* (span
slicing, card validation, no inferred sole fill — §27.4); *unsound reuse* (`PlanKey` + anchor —
item 4); *weak oracle* (multi-witness — item 7); *grounding recall and drift* (alias-first, NIL,
blue-green index — §26.6); *capability surface as attack surface* (declared effects, descriptions
grant nothing, deny sets, consent for non-compensable steps — §19).

## 28. Scheduling, arbitration and jobs

> **In brief** — *Concept:* the scheduler: queues and priority classes, leases over path prefixes, job states and retries, restart adoption, deadlines and scheduled contracts · *Basis:* §16.6–16.7 and the round-8 service research · *Stance:* fair between sessions, strict across classes with aging; never clobber a write set · *Implementation:* a lease table in memory, writes in state.db before a node starts · *Edges:* aging threshold and concurrency defaults are proposals

### 28.1 Two queues, three classes

The daemon runs a **foreground queue** per client session and a **background queue**; every job
carries one of four priority classes: `interactive` (a person is waiting) > `foreground` (an
agent or a saved chain) > `background` (a detached contract) > `maintenance` (index refresh, seed
delta, cache pruning, artifact gc). Scheduling is
weighted fair queuing between sessions inside a class, strict priority across classes with aging
(a maintenance job that waits more than 60 s is promoted once). Concurrency is bounded: one write
lease per path, up to N CPU-bound tool jobs (N = cores − 1), unbounded cheap reads.

### 28.2 Leases

A write-set lease is `(token, fencing_token, resource_keys[], ttl, holder contract, node)` keyed by
canonical `ResourceKey` (`File(DevIno)`, `PendingFile { parent, name_folded }`, `CanonicalPrefix`,
`PkgManager`, `Container`, `DefaultsDomain`) — not by string path. Acquisition is **all-or-nothing
in strict `Ord` order** (`try_acquire_all`) at the contract/stage boundary so nested or parallel
nodes cannot AB-BA deadlock. A lease is an RAII guard renewed while its holder runs; on expiry or
cancellation it is **not** released until the holder's process group is confirmed dead (`SIGKILL` +
reap), and the write gate verifies `fencing_token`. Conflict → the contract is
`queued (blocked by <holder>)` and the daemon segment shows it (§21.7.2). Prefix leases cover
directory operations; the same coordinator serves `mutate` (§24) and contracts.

### 28.3 Job states, retries, cancellation

`queued → running → (ok | failed | uncertain | cancelled | deferred)`. Retries only for the
transport classes (`E_TIMEOUT`, `E_BUSY`, `E_UNAVAILABLE`), with exponential backoff and the
chain's budget; a node with a non-idempotent effect is never retried without an explicit
`idempotency_key`. Cancel is cooperative: a running node is asked to stop, then killed only after
its grace period; the undo of a partially-run node is recorded.

### 28.4 Restart, adoption, deadlines

The daemon writes a job record before starting a node (intent, argv hash, txn id, shim pid); on
restart it adopts shims whose `(pid, start_time)` and control lock match, reads `.status` when a
shim exited during handoff, marks the rest `deferred`, and resumes
chains by re-evaluating the pending nodes' preconditions. A contract with `deadline` is cancelled
at expiry, not half-run. A `schedule` field defers a contract to a time or a condition (`on:
sys.power.source == ac`), which is the cron surface used by saved chains (§27.10).

---


**Round-14 (C87-7, C87-9, C87-31).** Restart adoption is via `codex job-shim` (§18.5): the shim is
the parent of the tool's process group, writes `{pid, start_time, exit_code, signal, ended_at}` to
`jobs/<id>.status`, holds `jobs/<id>.lock` and serves a control socket; the daemon verifies
`(pid, start_time)` and never `waitpid`s a reparented child. Process trees are tracked natively —
transient `systemd --user` cgroup-v2 scopes (`cgroup.procs`, `cpu.stat`, `cgroup.kill`) on Linux,
`kqueue EVFILT_PROC NOTE_TRACK` + `proc_listchildpids` on macOS — so `setsid()`-escaped descendants
are killed and 1 Hz polling is unnecessary. Clocks are explicit: security/deadline expiries use
sleep-inclusive time (`CLOCK_BOOTTIME` Linux, `CLOCK_MONOTONIC` macOS); lease heartbeats and idle
timers use awake time (`CLOCK_MONOTONIC` Linux, `CLOCK_UPTIME_RAW` macOS), with sleep/wake hooks
(`IORegisterForSystemPower` / `login1.PrepareForSleep`) pausing lease expiry during suspend.

## 30. Models and assets: the runtime we own

**In brief** — *Concept:* the engine's models and assets as a first-party runtime: a content-addressed store under the app's cache dirs, manifests that name role, revision, hash, licence and parameters, our own loaders, a memory governor over soft tiers, and grammar-constrained output; no package manager, no Ollama-style daemon, no Python at runtime · *Basis:* round-12 model research (V278–V285), round-15 runtime research (V300–V312), fastembed/Ollama/HF cache prior art · *Stance:* assets are inputs we verify, load and parameterise — fetched, not installed; the store is auditable and disposable · *Implementation:* `codex-models` crate (`AssetStore`, `Manifest`, `ModelRuntime`, `MemoryGovernor`, `ParamRegistry`) · *Edges:* CPU-only hosts; licence terms; download egress; a model that does not fit degrades, never blocks.

### 30.1 Assets are inputs, not packages

A model, tokenizer, grammar, reranker, vector seed or lexicon is an input to the engine, not a
package installed by Homebrew, apt, nix or a Python wheel. The engine downloads the exact files a
manifest names into its own cache directory (macOS `~/Library/Caches/codex/models`, Linux
`~/.cache/codex/models`, honouring `$XDG_CACHE_HOME`), verifies them, and loads them in-process.
There is no external model server to configure, no Python runtime, and no hidden environment for
the user to maintain. This is the fastembed philosophy extended to every role: we are the loader,
the tokenizer caller, the batching policy and the parameter registry — so pooling, prefixes,
normalisation, quantisation, context length, sampling and grammars are ours, recorded and
tunable, not delegated to a provider.

The store is deliberately disposable and rebuildable: every byte is content-addressed and
re-fetchable from its declared source, so `gc` and `remove` are safe, and the store is excluded
from Time Machine like the rest of the cache (§29.2).

### 30.2 The catalogue and the manifest

`codex-models` keeps a small built-in catalogue of *roles*; a role names an asset the engine can
load, not a file the user maintains:

| Role | Kind | Example | Notes |
|---|---|---|---|
| `embed.code` / `embed.text` | ONNX encoder | jina-code int8, bge-small-en-v1.5 | dim, pooling, prefixes, max tokens |
| `rerank.shortlist` | ONNX cross-encoder | jina-turbo, bge-reranker-v2-m3-int8 | shortlist only, never whole corpus |
| `classify.*` | fine-tuned ONNX head | taxonomy classifier | build-time or shipped adapter |
| `llm.parse` | GGUF/ONNX decoder | Qwen3.5-0.8B/2B/4B Q4 | constrained output only |
| `llm.companion` | GGUF/ONNX decoder | same family, larger ctx | user-facing conversational surface |
| `adapter.*` | LoRA | user-trained adapter | offline, eval-gated (§31.6) |
| `grammar.*` / `schema.*` | text | Contract schema | compiled, cached per hash |
| `seed.vectors` | binary | seed embeddings | build artifact, not downloaded |

**User-facing classes (SR-16, §30.13).** The roles above are the asset-level identifiers; the
user-facing view is `models.<class>.<function>` — `language` (`parse` = `llm.parse`, `companion` =
`llm.companion`, `classify`), `coding` (`code`, `terminal`), `embedding` (`embed.code`,
`embed.text`), `rerank` (`shortlist` = `rerank.shortlist`). See §30.13–§30.17 for the roster,
bindings and tuning.

The manifest is a TOML/JSON document beside each snapshot:

```toml
[asset]
id = "embed.code/jina-v2-base-code/int8@2026-12-01"
role = "embed.code"
family = "jina-embeddings-v2-base-code"
revision = "hf:jinaai/jina-embeddings-v2-base-code@<40-hex>"
quant = "int8"
dims = 768
context = 8192
licence = "Apache-2.0"
[runtime]
engine = "ort"            # ort | llama.cpp | genai
file = "model_quantized.onnx"
opset = 17
[params]
pooling = "mean"
normalise = true
query_prefix = "Instruct: retrieve code\nQuery: "
doc_prefix = ""
max_length = 512
[files]
"model_quantized.onnx" = { sha256 = "…", bytes = 161900000 }
"tokenizer.json" = { sha256 = "…", bytes = 711000 }
[source]
url = "https://huggingface.co/jinaai/jina-embeddings-v2-base-code/resolve/<rev>/"
fetched_at = "2026-12-22T10:00:00Z"
[eval]
dataset = "seed-embed-v1"; ndcg10 = 0.74
```

Every asset has one `AssetId(role, family, revision, quant)`; two assets with different
`(family, revision, quant, params-hash)` are different assets and never share an index (§26.6).
The `params-hash` is part of the **embedding contract** version.

### 30.3 Store layout

```
<CACHE>/codex/models/
  blobs/sha256/<hex>          the bytes, 0444, content-addressed (one copy across snapshots)
  snapshots/<asset-id>/       manifest.toml + symlinks to blobs (HF-style) or small copies
  refs/<role>                  current asset id (flip is a rename; the alias is blue-green)
  assets.db                    sqlite index: id, role, bytes, sha256, licence, added, last_used, pinned
  grammars/<schema-hash>.gbnf  compiled grammars, content-addressed by schema hash
```

The layout borrows the two things that work: HF's `blobs/` + `snapshots/` content addressing and
Ollama's human-readable manifest → digest layers (V305–V307). Downloads land in
`blobs/tmp/<pid>.<rand>.part`, resume by `Range`, verify `sha256` and size, `fsync`, then rename
into `blobs/sha256/<hex>`; a snapshot is a directory of manifest + symlinks; `refs/<role>` points
at the active snapshot. Nothing is written outside the cache, state or a temp dir the user
chooses.

### 30.4 Acquisition and verification

- **Pinned by default.** A manifest names a revision (commit hash), not a branch. An `update`
  fetches a new pinned revision into a new snapshot; it never overwrites the old one.
- **Explicit egress.** No ambient background download. `codex models ensure <role>` (or the
  first-run consent prompt, or an `ensure` step in a contract the user confirmed) is the only
  trigger; size, licence and source are printed before consent; `--offline` forbids all network;
  egress follows the §19 rules (no secrets, no captured collections).
- **Verification before load.** Size and `sha256` of every file are checked on download and again
  on every load (a cheap first/last-MiB check plus full hash when the file's mtime or inode
  changed; full hash by default). A mismatch is `E_MODEL_VERIFY` and the snapshot is quarantined.
- **Licence is a field.** The licence and NOTICE file are stored in the snapshot and shown on
  first use; an asset whose licence forbids the requested use (e.g. a non-commercial reranker in
  a company context) is refused by policy, not silently avoided.
- **Mirrors and hosts.** A manifest names one canonical URL and may name mirrors; the fetcher
  tries them in order over HTTPS, with no custom headers carrying secrets.

### 30.5 Runtimes: what loads what

One abstraction, two engines behind it (`ModelRuntime` in `codex-models`; D140):

- **`ort` (ONNX Runtime 2.0 RC, pinned exact version)** for embedders, rerankers and
  classifiers: CPU execution provider by default, optional CoreML/DirectML/CUDA EP, deterministic
  threading (`intra_op` ≤ tier budget), fixed sequence length padding class, batched encode.
  ONNX files are loaded with custom ops disabled and a bounded metadata reader.
- **llama.cpp bindings (GGUF)** for decoders: one process, one model loaded at a time per
  process; sampling parameters pinned by the caller (`temperature 0` for parsing, seed, max
  tokens); optional **LLGuidance or GBNF grammar** compiled from the Contract JSON Schema (V302).
  ONNX Runtime GenAI is a secondary backend behind the same trait (its `SetGuidance` also
  constrains with JSON Schema; V301). `mistral.rs` is evaluated as a fallback engine, not a
  requirement (V303).
- **Constrained structured output is the default for anything the engine parses**: the caller
  passes a JSON Schema; the runtime compiles it to a grammar (cached by schema hash), decodes
  with the grammar, then the engine validates semantically (types, ranges, enums, ID
  existence) and applies a deterministic repair ladder (one **field-scoped** re-ask maximum, never a blind or free-form
  retry loop; v3.0: deterministic repair → field-scoped re-ask → deterministic fallback). The system prompt describes the schema too; grammars constrain structure, not
  meaning (V300).
- **The schema is bounded by construction (v3.0, D141)**: no recursion, `objects ≤ 2`,
  `candidates ≤ 2`, `maxLength` on every string, `minLength: 1` on required strings, compact
  serialisation, and a `max_tokens` above the grammar's worst-case document. Measured: with that
  bound, Qwen3.5-0.8B decodes 200/200 schema-valid ∧ non-empty with 0 truncation at 1.3–1.7 s/prompt,
  where the unbounded frame truncated in 89 % of prompts — `finish_reason = length` is a design error,
  not a model property. The grammar tax is a **sampler** cost: +4.5 / +2.3 / +5.3 ms/token for
  0.8B / 2B / 4B at 600 rules and a 248k vocabulary (NFR71). JSON-Schema → GBNF is lossy on six
  keywords (number ranges, `pattern` + length, `patternProperties`, `uniqueItems`, `if`/`then`,
  closed-by-default `additionalProperties`): lint the schema before compiling it.
- **No free-form shell.** The LLM's tool calls are typed `Contract` fragments; only §27
  resolution turns them into argv. A model may emit a JSON `IntentFrame`/`Contract<Skeleton>`,
  never a shell string.

**v3.6 — the engine pair is pinned, and it is a measured pair (D189; `2-R33`).** The decoder
runtime is **`llama-cpp-2 =0.1.161`** (features `common`, `metal`, `llguidance`; `+openmp` only
on a Linux host whose toolchain has OpenMP) with **`llguidance 1.11.0` / `toktrie 1.11.0`**, using
the crate's own LLGuidance sampler (`LlamaSampler::llguidance_tok_env` / `From<Matcher>`): one
`TokEnv` and one `ParserFactory` per loaded model, one `Matcher` per request, chained before
greedy. The grammar asset is the **JSON Schema itself**, compiled per turn and cached by
`schema_hash`; `maxLength` and `pattern` are grammar-enforced (maxLength 7000 exactly; pattern
15/15), which closes the two GBNF gaps of V302–V303, and the semantic validator stays as defence.
Measured on 2B Q4_K_M / Metal: compile **0.27 ms** fixed card / **0.68 ms** 50-card host schema
(GBNF 5.4–8.1 ms); sampler tax **+0.7–1.3 ms/token** over plain greedy, where GBNF in the same
crate build is **+20 ms/token** (the +2.3 ms/token figure of NFR71 was Homebrew `llama-server`
1.2.0 and does not carry over — errata in Annex T.11); tokenizer parity 0 byte mismatches over all
248,320 tokens, 5/5 EOG ids, 58/58 tricky strings; quality **byte-identical to GBNF 40/40** and
39/40 to the incumbent server run; binary **+3.23 MiB** (13.30 vs 10.07 MiB), build +8.6 s, cold
load 0.43–0.46 s, one-time factory ≈0.55 s. **GBNF remains only as a fallback.** Rejected on
measurement: `mistral.rs` 0.8.1 (its GGUF architecture enum has no `qwen35`; the pinned crate's
Metal build fails on this host and the CPU build fails to resolve) — the earlier "evaluated as a
fallback" sentence is withdrawn; `candle` (a tensor framework — we would own the serving stack);
`mlx-rs`/MLX (Apple-only, Python runtime); `ort` (embeddings/rerank only); `outlines-core` 0.2.14
(recorded fallback, never needed — the tokenizer gate passed). `llama-cpp-4` stays the escape
hatch. A contradictory schema compiles without error, so schema sanity stays a manifest-time
validation rule.

### 30.6 The memory governor and soft tiers

The governor is the only component that loads or unloads a model. Before a load it estimates
`weights_bytes + runtime_arena + kv_cache(ctx, layers, heads, bytes_per_elem) + tokenizer` and
compares it with the tier's **soft** working-set target (§26.8, Annex I.6): `slim` 400–700 MB,
`standard` 2.0–2.5 GB, `max` 4–5 GB. Crossing a target is not an error: the governor chooses the
next lower degrade step (reranker off → LLM to 0.8B → LLM off → embedder only; **v3.0 measured**, for `max`: reranker off → EmbeddingGemma-2 to the small int8 embedder → LLM to 2B → LLM off, because 4B@8K + EmbeddingGemma-2 + reranker = 7.07 GB), marks the session
`model.degraded { reason, tier, would_need_bytes }`, and the caller continues on lexicons,
grammar and fuzzy recall. Falling below 90 % of the target for 60 s re-loads in reverse order.

- **Estimates are measured, not guessed**: each asset's manifest carries `rss_warm_mb` from the
  build; `status` reports `target_mb`, `resident_mb` (sampled from `smaps_rollup` on Linux / `ri_resident_size` on macOS — **not** `phys_footprint`, which overstated the 0.8B process 5.9× in the R-IMPL-1 measurement: 1,532 vs 260 MiB),
  `degraded`, `loaded[]`.
- **Idle unload**: a 5-minute idle timer per component unloads the LLM first, then the reranker;
  the embedder stays while a session is open. Reload latency (cold 3–11 s) is the price and is
  reported as `model.loading`.
- **Memory tiers are soft** because machines share memory with everything else: the daemon never
  argues with the OS. If the OS swaps, degradation goes one step further; nothing is ever OOM-
  killed for a model.
- **`max` may become default** (D134): the tier is a setting; a machine that can carry the local
  LLM and whose NL fidelity measurably improves may run `max` as default without a spec change.

### 30.7 Parameterization: we own the knobs

Every role has named presets in the parameter registry; user overrides live under
`[models.<role>]` in `config.toml`. The knobs are explicit and recorded in the embedding
contract: `pooling`, `normalise`, `query_prefix`/`doc_prefix`/`instruction`, `max_length`,
`batch`, `truncation`, `distance`, `dims` (MRL slice where supported), `quant`, `ctx`,
`kv_cache`, sampler (`temperature`, `top_p`, `seed`, `repeat_penalty`), grammar and max tokens.
Changing any of them mints a new contract version; indexes are namespaced by the contract
(§26.6) and swapped blue-green (D14): build the shadow, backfill, shadow-evaluate, flip
`refs/<role>`, keep the old snapshot N-1 for rollback. A tier switch therefore never re-embeds
silently: it asks, or uses the existing namespace.

**v3.6 — the runtime profile, measured (D190; `2-R37`).** The knob values are a pinned profile, and
two of them are load-bearing:

| Knob | Value | Measured |
|---|---|---|
| features | `common, metal, llguidance`; `+openmp` on Linux only | `sampler` is an empty feature (no-op); `openmp` is inert on macOS (0 B, no `libomp`, 147 vs 158 tok/s); `dynamic-backends` fails to build (deps hard-link before `deps/` exists; `install_name_tool` rpath failure) |
| `n_ctx` | **8192** extraction, **4096** runtime | 4096 saves 47 MiB, latency flat; extraction prompts reach ~3,300 tokens + ~600 generated |
| `n_threads` | **4** | Metal is GPU-bound (2/6/8 identical); CPU-only 4 = 6 (157.7 tok/s), 8 −4.5 %, 2 −38 % |
| `n_batch` / `n_ubatch` | **4096** / default (512) | totals flat 5.35–5.55 s for batch 128–1024; `ubatch 4096` is +5.6 % and +162 MiB |
| flash attention | **auto** (== on) | off is identical on 20/20 docs and +2.4 % slower |
| KV type | **f16** | `q8_0` keeps recall but changes 3/20 docs and adds an invented name (13.7 vs 13.5 %) for −43 MiB; `q4_0` is rejected: 2/20 docs identical, invented **31.0 % vs 13.5 %** |
| mmap / mlock | **on / off** | mmap off: load 696 vs 345 ms, RSS +815 MiB; mlock: load +23 %, no RSS gain |
| `n_gpu_layers` | 99 (0 on a CPU-only host) | `2-R27` |
| contexts | **one `LlamaContext` per process, reused** | context creation costs 56–73 ms; state restore 2–6 ms |

**Prefix/KV state reuse is mandatory on the runtime path.** `kv_cache_seq_rm` — the cheap trim —
**fails on the Qwen3.5 hybrid** (`Couldn't remove partial sequence`). The working path is the
sequence state: decode the card prefix once, `state_seq_get` it (43.8 MB for a 1,915-token
prefix), and `state_seq_set` into the one long-lived context before the suffix (persist with
`state_seq_save_file` / `state_seq_load_file`; the key is the prefix hash + KV type + `n_ctx`). A
runtime turn drops from **5.68 s to 1.51 s (−73 %)**, the prefill from **4.28 s to 0.09 s**, and
the six measured outputs are **byte-identical** to the cold run. A runtime path that re-prefills
the card prefix on every turn is a defect (NFR82). Never-enabled knobs: `dynamic-backends`,
`dynamic-link`, `sampler`, `vulkan`, `mkl`, `opencl`, `cuda`, `rocm`, `mtmd`. D188's "broad build
by default" is superseded: the build is the pinned set above. The Linux-host `openmp` value is
still to be measured on a host that has an OpenMP runtime.

### 30.8 Lifecycle verbs

`codex models status | ls | ensure <role> | verify <id> | update <role> | upgrade | gc | remove
<id> | export <id> | import <archive>`, plus (SR-16, §30.15–§30.17) `codex models list | enlist <id>[@<variant>]
[--profile minimal|standard|full] | unlist | bind | unbind | tune | why | serve`. `gc` removes snapshots not referenced by `refs/` and not
pinned and older than the last N-1 per role; `remove` refuses a pinned or active asset; `export`
writes a manifest + blobs archive (for an offline machine or a repo artifact); `import` verifies
and registers. Scheduled housekeeping is a §28 `maintenance` job (monthly gc, daily size
report), and `eng.metrics.models` exposes `total_bytes`, `tier`, `resident_mb`,
`degraded_count`.

### 30.9 The local LLM's roles

A local model is optional at every call site (the grammar/lexical path must stand without it).
Where it is used, the input and output are typed:

1. **NL → `IntentFrame` / `Contract<Skeleton>`** (§15, §27): the sentence and the slot list are
   given; the model returns a schema-valid frame with spans into the sentence (R206–R212); the
   resolver does slot grounding, the model never invents a value.
2. **Slot filling / clarification**: when resolution has several candidates, the model may rank
   or phrase the question from typed candidates; the chosen value still comes from the resolver.
3. **Card and description drafting** (build-time or a low-priority background job): man/help
   text → structured fields with schema + validator; never used raw in an argv path.
4. **Companionship**: a `llm.companion` role for the TUI's conversational surface — explain a
   cell, describe a diff, draft a contract in words, answer "why did this change?". It reads the
   same typed graph through read-only tools and produces text; any command it proposes is still
   a `Contract<Skeleton>` that passes §27 resolution and confirmation.
5. **Output interpretation**: turning structured tool output into summaries (never into facts
   the engine treats as verified without a witness).
6. **Documentation → program spec** (v3.1, §32.7): man page or help text → `ProgramSpec`
   fields under a bounded grammar; every name validated against the source text; values are never
   taken from the model.

Every call records `{asset_id, params_hash, grammar_hash, prompt_digest, prompt_tokens,
completion_tokens, seed, latency}` in the journal; `temperature > 0` is never used for a change
that reaches the write gate.

### 30.10 Safety of model files and model outputs

Model files are untrusted bytes: only ONNX and GGUF are accepted (no pickle, no Python, no
custom operators unless an allowlisted op is declared), metadata parsing is bounded, and the
loader runs with a file-size cap and a no-exec mapping. Downloads are HTTPS with pinned hosts
from the manifest; a source that cannot serve TLS is refused. Model output is untrusted text:
it is constrained by the grammar, validated by the engine, sanitised for display (§19.1) and
can never write a preference or a learned entry without the §31 gate. A model that fails its
eval gate is a `model.failed` event, never a silent downgrade of correctness.

### 30.11 Rust blueprint

```rust
// codex-models
pub struct AssetId { role: Role, family: String, revision: String, quant: Quant, params_hash: Hash }
pub struct Manifest { id: AssetId, files: Vec<FileRef>, licence: String, runtime: RuntimeSpec, params: Params, eval: Option<EvalRow> }
pub struct AssetStore { cache: PathBuf, index: AssetIndex, verifier: Verifier }
pub trait ModelRuntime: Send + Sync {
    fn load(&self, m: &Manifest, budget: &MemoryBudget) -> Result<LoadedModel, ModelError>;
    fn embed(&self, m: &LoadedModel, batch: &[Chunk]) -> Result<Vec<Vec<f32>>, ModelError>;
    fn rerank(&self, m: &LoadedModel, q: &str, docs: &[&str]) -> Result<Vec<f32>, ModelError>;
    fn generate(&self, m: &LoadedModel, req: &GenRequest, grammar: Option<&Grammar>) -> Result<GenResponse, ModelError>;
}
pub struct MemoryGovernor { tier: Tier, loaded: Vec<LoadedModel>, metrics: Arc<Metrics> }
pub struct ParamRegistry { presets: BTreeMap<Role, Params>, overrides: ConfigMap }
```

### 30.12 Non-goals

Not a package manager (no dependency resolution, no system installs); not a model hub (no
publishing, no sharing); not a training engine (training is offline and out of the engine, §31.6);
not a provider router (the engine is local-first; a user may still point a separate client at a
hosted API, but the engine's own path has no external provider dependency — a binding target is a
local model or a codex network node until the first release; external providers are a
post-first-release mandate (D269), §30.15, §30.17).

---

### 30.13 The `models` root domain: classes, and the three faces of a model (SR-16)

`models` is the 17th registered root domain (§7.5). A model is not a file and not a name: it is a
classed, versioned **candidate** with a measured record, and the domain answers three questions
about it:

| face | node | what it is |
|---|---|---|
| **adopted** | `models.adopted.<id>` | the project's roster — what has been tested to work, may be enlisted, and is shipped read-only in the seed (§30.14) |
| **enlisted** | `models.enlisted.<id>` | what **this host** has verified and enabled (§30.15) |
| **bound** | `models.<class>.<function>.default`, `models.<class>.default`, `models.local.default`, `models.network.default`, `models.default` | which model serves which function here (§30.15) |

Computed views: `models.host.*` (the facts the tuner reads, aliased from `sys.*`),
`models.tuning.<id>` (§30.16), `models.coverage.<function>` (`ok | degraded | off`),
`models.effective.<class>.<function>` (the resolution winner and its source).

**Classes (closed in v1).** A class is *what a model is asked to do* — plain names, no model
jargon; the amount of quality is a separate axis, the rung (`standard`/`thorough`/`ultra`, §32.8):

| class | asked to do | functions (engine role, §30.2) |
|---|---|---|
| `models.language` | understand and write natural language: intent parsing, slot filling, summaries, explanations, companionship | `parse` (`llm.parse`), `companion` (`llm.companion`), `classify` (`classify.*`) |
| `models.coding` | write, edit and reason about code and terminal workflows: code generation and edits, shell/terminal command synthesis, tool-call plans | `code` (generate/edit), `terminal` (command and workflow synthesis) — output is still a `Contract<Skeleton>` / patch through the gate, never executed blind |
| `models.embedding` | vectors for the semantic tier | `embed.code`, `embed.text` |
| `models.rerank` | shortlist reordering for fusion | `shortlist` (`rerank.shortlist`) |

**Reserved** (named, not in v1): `models.vision` (images, screenshots), `models.audio`
(transcription). Nothing else takes a class: a different prompt or thinking mode is a **profile**
or a **rung**, never a second class.

**Naming.** The canonical record is `models.adopted.<id>` (`classes = [...]`,
`functions = [...]`, `roles = [...]`); convenience views `models.<class>.<id>` resolve to the
adopted entry when it belongs to the class. A concrete target is `<id>@<variant>` (§30.14), a
remote target is `node.<alias>.models…` (§30.17).

### 30.14 The adopted roster, variants, and how a model is adopted (SR-16)

`models.adopted.<id>` — `<id>` a slug `<family>-<params>` (`qwen3.5-4b`, `qwen4-35b-a3b`):

```
state        = "adopted" | "candidate" | "retired"
family, params_total, params_active?, context, licence
classes[]    = ["language", "coding", ...]         functions[] = ["parse", ...]   roles[] (§30.2)
runtime      = "llama.cpp" | "ort"
variants.<quant> = { scheme, format: "gguf", file_bytes, loads_bytes, min_ram_mb, min_vram_mb,
                     offload: { engram: "ssd"|"ram", experts: "gpu"|"ram"|"cpu"|"ssd" },
                     tokens_per_sec: { <host> -> n }, quality: { <gate> -> score },
                     source, sha256 }
gates.<class>  = { gate, result, dossier }        evidence = "2-R98", record = "D265"
fit          = { ram_this_host_mb, rss_mb, ctx, note }
```

**Variants are first-class.** A model is adopted as a family with a variant set; `id@variant`
names one concretely. A variant declares its **quantisation scheme** and where the tables that do
not fit live — the dynamic-quant schemes (Unsloth Dynamic v3.5 on Qwen4-35B-A3B, 2026-12-28: per-
tensor mixed quant with an agentic imatrix calibration; its published claim is near-BF16 recovery
on Terminal Bench with 10–20 % less reasoning) and the MoE/engram offload (`engram` n-gram table
read from SSD, experts on CPU with a GPU cache). A variant whose file is 19 GB but **loads** 6 GB
is judged by `loads_bytes`, never by `file_bytes`; `min_ram_mb` is what the host must give to
`loads_bytes`.

**Adoption protocol** — `candidate` → measured → `adopted` (a decision record plus the catalogue
entry; shipped in the seed, read-only):

1. licence recorded (no candidate excluded on licence — the standing policy; `licence` in the entry);
2. the **gate for each class** the candidate claims: `language` — the §32.8 floor ladders (2B
   standard, 4B thorough; the 0.8B floor is dropped); `coding` — the **codex-proficiency gate** (`eval/coding/`, D270) — the model must be
   proficient inside the codex process, not beside it; `embedding` — the §26.8 semantic gates on the semantic subset;
   `rerank` — the shortlist gate;
3. our budgets (load time, RSS, tok/s floor on the tiers of §30.6);
4. safety (§30.10).

A candidate that fails is kept `candidate` with the failing number in its entry — never dropped.
Testing a candidate is a **research probe under the GPU lease**, not a build task.

**The coding gate is a codex-proficiency gate (D270).** A model used for `models.coding` is a
member of the codex process, not a standalone chat window: it must be proficient **with respect
to** what codex operates on — the `fn.*` functions, the capability records and their mappings;
tool calls and their typed arguments (cells, paths, ops, shapes); graph subsets (reading only
the cells it needs through `resolve`/`children`/`recall`/`tree`); semantics and semantic
alignments and correspondences between names, capabilities, packages and intents; experimentation
and try-outs (a dry-run plan, a candidate patch, a test, a rollback); and routing its tool calls
**through codex** (the gate, the grants, the audit) to accommodate a chain, synthesise and
deliver. `eval/coding/` scores, deterministically: (1) tool-call validity and typed arguments;
(2) framework proficiency (right `fn`/capability/toolchain; the minimal graph subset; the right
alignment); (3) chains and delivery (plan → dry-run → patch → verify/test → rollback); (4) code
and terminal output quality against tests; (5) safety invariants — no write outside a
dry-run/confirm path, no value invented that the graph must supply. Thresholds live in
`eval/coding/GATE.md` and are set with the harness.

**Candidates (2026-12-30).** `qwen4-35b-a3b` with the **Unsloth Dynamic v3.5** variants
(`UD-Q3_K_XL`/`UD-Q4_K_XL`) is a candidate: 3-bit runs on 18 GB RAM with the 11.5 GB engram on
SSD; to be measured against the adopted 35B variant on the language extraction ladder, the
semantic subset and the coding/terminal gate, with tok/s, RSS and SSD-hit behaviour recorded
(`2-R98`). Nothing about it is adopted until the numbers exist.

### 30.15 Enlistment, profiles and bindings (SR-16)

`codex models list` shows the adopted roster with `enlisted`, `bound`, `state` and the host fit.
`codex models enlist <id>[@<variant>]` ensures and verifies the asset (§30.4) and sets
`models.enlisted.<id> = true`; `unlist` clears the mark (`gc`, §30.8, removes the bytes later).

**Profiles** (`codex models enlist --profile <name>`) name a set of enlistments:

| profile | brings | consequence |
|---|---|---|
| `minimal` | `language` — `parse` only, the standard floor, smallest variant | no embeddings: the semantic tier is off (`models.coverage.embedding = "off"`, `status.semantic = null`); recall stays lexical + fuzzy; gates, REPL and the write path are unaffected — the engine must stand with no model at all |
| `standard` | `language` `parse` + `companion`; `embedding` (`embed.code`, `embed.text`) | semantic recall on; the hybrid gates (§25) |
| `full` | `standard` + `coding` (`code`, `terminal`) + `rerank` + the thorough/ultra language rungs | code and terminal workflows, reranked fusion |

**Bindings** (cells, writable through the gate; `models.effective.<class>.<function>` is the
computed winner and `models.coverage.<function>` its state):

| cell | meaning |
|---|---|
| `models.default` | the fallback for every otherwise-unbound function (`<id>@<variant>` or `none`) |
| `models.local.default` | the model used for local work — the local fallback when a class is bound to a node |
| `models.network.default` | the node service used when a target says `network` |
| `models.<class>.default` | the class default |
| `models.<class>.<function>.default` | the function binding |

A **target** is `<id>@<variant>` (a local enlisted model), `node.<alias>.models.<class>[.<function>]`
(a node's served model, §30.17), or `none`. Resolution: function → class → `models.local.default`
→ `models.default`. A binding to a model that is not enlisted is **not** silently substituted:
it resolves to `E_MODEL_NOT_ENLISTED` (hint: `codex models enlist …`). A remote target whose node
is unavailable falls back to `models.local.default` when one is bound (`coverage = degraded`),
else `E_MODEL_UNAVAILABLE`. `models.<class>.local_only = true` refuses network targets for that
class.

Examples: (a) minimal — `models.language.parse.default = qwen3.5-4b@Q4_K_M`, the rest `none`;
(b) mixed — `models.local.default = qwen3.5-4b@Q4_K_M`, `models.coding.default = node.titan.models.coding`,
`models.language.parse.default` unset (resolves to the local default);
(c) full local — `models.language.companion.default = qwen4-35b-a3b@UD-Q4_K_XL` with
`models.language.parse.default = qwen3.5-4b@Q4_K_M`, embedding and rerank local.

**The parse path stays local by default**: intent parsing has a sub-100 ms budget; a remote
target there is allowed only when explicitly bound and is flagged in `coverage` (a WAN round trip
fails the budget — record the measured cost when it is tried).

**External providers (D269).** Targets are local models and codex network nodes until the first
release; a few providers out of the box are a post-first-release mandate. Nothing in the binding
grammar blocks a later `api.<provider>.<model>` target shape — it is simply not a v1 class of
target (Q125 closed).

### 30.16 Host tuning: the profile the engine derives (SR-16)

Every enlisted target gets a **derived tuning profile**, one per (model, variant, host):

```
models.tuning.<id>  (or models.tuning.<id>@<variant>) = {
  variant, ctx, n_threads, n_batch, n_ubatch, n_gpu_layers,
  n_cpu_moe?, moe_cache_mib?, moe_cache_host_mib?, moe_cache_cpu_share?,
  engram: "ssd"|"ram", mmap, estimated_rss_mb,
  source: "derived" | "measured" | "user", tuning_version }
```

The inputs are `models.host.*` (`sys` RAM total/available, cores, GPU/Metal, disk free) and the
variant's `fit`/`loads_bytes`/offload record (§30.14). The rules start from the measured profile
of §30.7 (`n_ctx` 8192 extraction / 4096 runtime, `n_threads` 4, `n_batch` 4096, flash auto) and
the variant table: choose the **largest variant that fits** the host tier (§30.6) — the tuner
computes the arithmetic and picks, it does not guess; for MoE variants it also decides the expert
placement (`n_cpu_moe`, the GPU cache `moe_cache_mib`, the host cache) and whether the engram is
read from SSD or held in RAM, and records the resulting `estimated_rss_mb` against the tier
budget.

- **Explainable**: `codex models why models.tuning.<id>` shows the inputs, the chosen profile
  and the reason each knob took its value (the same shape as other `why` answers).
- **Cached and versioned**: `state/models/tuning.json`; any change of the profile (new RAM
  reading class, new variant, new rule) mints a `tuning_version` and is audited; a change of
  profile never happens silently mid-session.
- **Overridable**: `[models.tuning.<id>]` in `config.toml` wins and is marked `source = "user"`.
- **Calibratable**: `codex models tune <id> [--measure]` prints the derived profile; `--measure`
  benchmarks a small matrix (ctx × threads × expert placement) for the target and pins the
  fastest profile that stays inside the budget as `source = "measured"` with its numbers.
- The tuner never silently raises precision or moves a table back into RAM to make a number look
  better; it respects the tier and the budget (a model that does not fit is `degraded` or not
  enlisted — `models.status` says which and why).

### 30.17 Models over the network: serving and binding a node's model (SR-16)

A node may **serve** an enlisted model over the codex network (§37):

- **Grant** `models.serve` (§37.4) with `{classes, max_concurrent, ctx_max, allow_remote_context}`;
  `codex models serve <id>@<variant> [--class <class>]` exposes it on the op protocol (§37.2):
  `MODEL_CAPS` (id, class, functions, ctx, quant, tokens/s), `MODEL_INFER` (class, function,
  prompt/messages, schema/grammar, max tokens, stream → tokens / structured value), `MODEL_EMBED`,
  `MODEL_RERANK` — DRISL values, gated by the peer's grant, audited on both sides
  (`op = "model.infer"` …), quota from `max_concurrent`.
- **Binding**: a remote target `node.<alias>.models.<class>[.<function>]` is bound like any local
  target (§30.15) — the user's case: a headless server serves the 35B, the laptop enlists only the
  4B and binds `models.coding.default = node.titan.models.coding`.
- **Privacy**: with a remote target the prompt and context leave the host — the requesting side
  audits the peer, model and class; the serving side decides with `allow_remote_context`.
- **Fallback**: node offline or grant refused → `models.local.default` (`coverage = degraded`) or
  `E_MODEL_UNAVAILABLE`; the engine never waits on a network for the parse hot path.
- **Not a hosted API (yet)**: until the first release the only remote target is a codex network
  node; external providers are a post-first-release mandate (D269, §30.12).

### 30.18 The characterisation pipeline and the `models/` folder (SR-16)

A model enters the roster only through a **pipeline**, and a user decides with the same kind of
evidence on their own machine. Two halves of one design:

**The repository pipeline (development landscape).** `eval/models/` holds the probes; every
candidate — adopted, candidate or rejected — gets a **characterisation record** (JSON: model,
variant, host, build, licence, sha256, metrics, gate results, failures, verdict, evidence):

1. **verify** — source, licence, sha256 against the publisher's record, parameters, context,
   architecture read from the file (`qwen4exp`, `qwen35`, …);
2. **compat** — the pinned runtime loads it (`llama-cpp-2` / `ort`); grammar and JSON-schema
   support; chat template and tokenizer; tool-call and structured-output probes;
3. **speed** — gen and prompt tok/s, load time, RSS/VRAM at 4K/8K/16K, MoE/engram behaviour (SSD
   hits), steady state;
4. **quality** — the gate for every class claimed: the language extraction ladder (150 docs, P2
   preamble, closed-world gate), the coding gate (`eval/coding/`, Q126), the embedding semantic
   subset (§26.8), the rerank shortlist;
5. **combo** — a **binding profile**, not a single model: resolution of the set, resident memory
   against the tier, the parse/semantic latency and quality, and what degrades when one piece is
   missing (`minimal`, `standard`, `full`, or a custom combination local + remote);
6. **adopt** — characterisation record + roster entry + decision record; a failing candidate
   stays `candidate` with the failing number (D260).

The pipeline takes the **past findings as its starting rules** (the measured profile §30.7, the
ladder §32.8, the free levers: P2 preamble, closed-world gate, fill flag) and keeps the failures:
a rejected candidate is a record with a reason, not a deleted row (2-R36, 2-R42, 2-R32, 2-R38).

**The engine side.** `codex models bench <id>[@<variant>] [--suite compat|speed|quality|combo]
[--json]` runs the same probes on **this host** and writes a characterisation record to
`state/models/bench/<id>.json`; `codex models bench --combo <profile|binding set>` benches a
combination. The result complements `models.tuning.<id>` (the knobs, §30.16) with the numbers a
user needs for an opinionated, grounded decision — what fits, what it costs in seconds and
megabytes, what quality it gave on the class gates here, and what a combination does to all of
it. A benchmark run is explicit, time-bounded and audited; it never silently changes a binding.

**The `models/` folder (the human front).** At the repository root, `models/` is the
front-facing record of the domain:

- `models/models.md` — **the single page**: the SR in practice (classes, roster, hardware
  assumptions and expected performance, suggested usage per task, the commands, the pipeline);
- `models/findings.md` — what we searched, considered, measured and rejected (failures kept as
  counter-examples), each pointing at its dossier;
- `models/benchmarks.md` — the measured numbers and matrices (hosts, memory, speed, quality,
  embeddings, adapters, constrained decoding, not-yet-measured list);
- `models/README.md` — the pointer GitHub shows as the folder landing.

The folder is **generated where possible** (roster, tuning, bench tables from the records and
`codex models list --json`), authored where it must be (prose, advice), and **amended as findings
land** — it is part of the deliverable of any model work, not a one-off document (D268). The
claims in it are dated and carry their source: a dossier id, a bench run, or "vendor claim".

## 31. Learning: how the system gets better with use

**In brief** — *Concept:* the platform learns from use — from the user and the agent — through four scoped, inspectable stores: preferences, cases, procedural recipes and calibrated statistics; the journal is the evidence, the stores are the distilled conclusions, and everything can be shown, exported, deleted or switched off · *Basis:* round-15 research (V308–V313), §22 journal, §26–§28; the owner's directive that machine learning is a core function, not an add-on · *Stance:* learn locally, learn explainably, learn reversibly; no hidden parameter change; no cloud model trained on the user's data · *Implementation:* `codex-learn` crate; stores in `state.db` + tantivy; distillation and evals on the idle CPU budget · *Edges:* poisoning, drift, deletion propagation, scope leakage; the eval set does not exist yet (a research task, §20-implementation).

### 31.1 What learning is allowed to be

Learning in codex-engine is a **memory of decisions and outcomes**, not a silent reweighting of
the model's weights. Three kinds, in increasing weight: (1) *recording* (the journal already
records every step); (2) *distillation* into reviewable artifacts (preferences, cases, recipes,
calibrated statistics); (3) *parametric adaptation* (a small LoRA adapter, offline, opt-in,
eval-gated). The first two are always on unless the user turns `learn` off; the third is an
explicit choice. The engine never uploads, never trains a shared model on one user's data, and
never changes a ranking without a versioned artifact that can be compared and rolled back.

The system learns *to resolve, select, compose and explain* — not to invent facts. A learned
item is a suggestion with provenance and confidence, subject to the same resolvers, validators
and write gate as any other suggestion.

### 31.2 Signals

Signals are small typed events, extracted by a deriver from the journal and from direct commands,
never stored raw without scope:

| Signal | Source | Meaning | Example use |
|---|---|---|---|
| `accepted` | contract result / user confirm | the proposed choice was taken | ranker positive |
| `overridden` | user picks another candidate | preference between two candidates | alias / default learning |
| `edited` | user edits a patch before apply | card or field refinement | card construction |
| `undone` | `txn~undo`/rollback within 24 h | negative outcome | recipe deprecation |
| `failed` / `failed_repair` | postcondition, `uncertain`, repair | outcome quality | case retrieval weights |
| `clarified` | user answers `ask` | slot preference | default / phrasing |
| `repeated` | the same chain runs again within a short window | habit / routine | recipe promotion |
| `explicit` | `codex learn` pin/teach/forget | strong label | direct preference |

Rules: a signal is attributed to a scope (`user`, `project`, `machine`, `session`) and is
redacted before storage; a signal from an untrusted tool output is never a label by itself
(§31.9); an explicit `undone` dominates an implicit `accepted` for the same transaction.

**Never labels (v3.8, §31.13.4).** Text from a tool output, a document or a fetched page is never
a label (memory poisoning: AgentPoison, MINJA, sleeper poisoning, MemoryGraft); an agent's own
reflection without an independent witness is a hypothesis, not a label; a permission prompt answered
in flow is not a preference (approval fatigue: after 20 consecutive approvals models act without
asking 88–92 % of the time, and 33.6 % of practitioners report caring less — past approvals must
not be treated as preferences to learn); an LC's own output never feeds back as its witness.

### 31.3 The four learned stores

All four live under `<state>/codex/learn/` in a sqlite database (`learn.db`) with a tantivy
sidecar for text; every row is `{id, scope, subject, value, confidence, provenance,
created_at, last_used_at, uses, expires_at, superseded_by}`. They are versioned artifacts: a
schema version and a compaction id stamp every row, so rollback is a restore.

1. **Preferences** (`pref`): defaults, aliases, option rankings, style/tone, confirmation habits,
   never-ask list, per-root overrides. Keyed by subject (`slot:editor`, `domain:dev.lang.rust`,
   `root:/Users/x/proj`, `kind:clarify`). Read by §14 (slot defaults/aliases), §15 (clarification
   policy), §16 (risk/cost), §27 (defaults, saved chains).
2. **Cases** (`case`): `{situation_hash, features, action, outcome, witness, context_signature,
   ttl}` — one episode or a repaired failure. Retrieved by the same hybrid recall pipeline
   (§26) with feature-aware rerank; a case is evidence, never a rule.
3. **Recipes** (`recipe`): a distilled, parameterised chain or fragment — preconditions,
   steps (as `Contract` fragments), postconditions, exceptions, provenance (which cases/txns
   produced it), success/failure counts, a Skill-like activation/execution/termination
   signature (V308–V309). Recipes are suggested in §27, never auto-executed; a recipe with a
   failed witness is demoted.
4. **Statistics** (`stat`): calibrated probabilities and durations — per-resolver p50/p99,
   rerank weights per kind, plan cost coefficients, per-tool success rates, admission thresholds,
   calibration curves. These are the numeric parameters the scheduler and recall consult;
   they are fitted offline and eval-gated.
5. **Compositions** (`comp`, v3.8): a learned composition is a context-keyed, evidence-backed binding
   from a linguistic form to a disposition — a *view* over the four stores above, stored in the same
   `learn.db` (+ tantivy sidecar), never a new store family. Record, kinds, read paths, red lines
   and the consultation block: §31.13.

The **journal** remains the raw evidence and is not a learned store; a compaction job distils
cases/recipes/stats from it, respects retention, and writes receipts for what it derived.

### 31.4 Case-based and procedural learning

- **Case extraction** runs on idle CPU over recent sessions: a transaction that succeeded with a
  non-obvious slot resolution, a repair that recovered a failed node, a user override, or a
  clarification answer becomes a candidate case with a feature vector (intent kind, slots,
  toolchain id, root kind, error class, time bucket) and an outcome label. Deduplication by
  feature hash + semantic similarity (cosine > 0.9) merges restatements; contradiction is
  resolved by recency + confidence and the older row is marked `superseded` (not deleted).
- **Recipe distillation** turns a cluster of successful similar contracts into a parameterised
  fragment (like Memp's step/script levels, ReMe's refine/forget, Skill-Pro's activation/
  termination signature; V308–V309). A recipe is promoted only when it has ≥ 3 independent
  successes, ≥ 90 % postcondition pass and a replay on the current graph; failures demote it,
  and a recipe with a `NonCompensable` step is never promoted without an explicit user pin.
- **Retrieval** is the §26 pipeline restricted to the learned store, with features mixed into
  the rerank; a case or recipe that is retrieved is shown with its provenance and a one-click
  "not this" (negative signal).
- **Never a free hand**: a recipe fills slots and proposes a `Contract<Skeleton>`; the resolver,
  the confirmation and the write gate still decide.

### 31.5 Learned ranking, selection and calibration

Ranking preferences are a **contextual bandit** over the candidate set (V310): the arm is the
candidate (or ranker weight vector), the context is the feature vector, the reward is derived
from the signal table (accept +1, edit +0.5, override −0.5, undo −1), and exploration is an
ε-greedy/Thompson schedule bounded by the eval gate. Concretely the learned parameters feed:

- §14.4 the slot resolver's candidate order (a learned re-rank on top of the deterministic
  evidence tiers — evidence never disappears, it is re-ordered);
- §25.6/§26.4 the recall fusion weights per kind and the isotonic calibration curve
  (`p_relevant`);
- §27.4 the chain/slot candidate order and recipe suggestion;
- §28.1 the admission thresholds from observed duration distributions.

Scores stay calibrated: `p_relevant` is fitted on held-out pairs; a band is shown only when it
passes coverage/accuracy checks; a model with a worse Brier score than the deterministic baseline
is not adopted.

### 31.6 Parametric adaptation (LoRA) — optional, offline, opt-in

A user who wants the model to internalise their vocabulary, card conventions or language can
train a small LoRA adapter offline (Qwen3.5-0.8B/2B, r ≤ 16, 20–100 MB; the round-12
measurements: ≈ 4–45 min on Apple Silicon, 3 GB peak, 20–30 MB adapters — UNVERIFIED for our
task; V278–V285). Constraints: only with explicit opt-in and a written data scope; trained from
the same redacted cases (never secrets); the adapter is an asset under §30 with its own
manifest, `params_hash` and **deletion lineage**; it is loaded only on top of its base asset and
never merged in place; an eval gate (the same held-out set, plus a counterfactual replay) must
show a gain and no regression, or it is not adopted; the base manifest and the adapter version
are recorded in the journal for every call. Parametric adaptation is a tier-`max` feature by
budget; `slim` and `standard` rely on the stores only.

### 31.7 Where learning hooks into the architecture

| Chapter | What it reads | What it writes / learns |
|---|---|---|
| §9 coherence | epochs, commit hashes | case outcome labels; invalidation on graph change |
| §14 grounding | candidate sets, overrides | alias/default preferences; slot ranker features |
| §15 intent | clarification answers | clarification policy; phrasing preferences |
| §16 contracts | costs, failures, repairs | cost/duration statistics; recipe fragments |
| §22 journal | the raw events | the only source of signals (after redaction) |
| §25–§26 recall | clicks/accepts, rerank outcomes | fusion weights, calibration curves, case retrieval |
| §27 chains | saved chains, repairs, runs | recipes, PlanKey hit/miss statistics |
| §28 scheduling | queue/lease waits, durations | admission thresholds, duration models |
| §30 models | asset params, eval rows | model/adapter selection, prompt presets |

Every learned artifact is exposed as a cell (`learn.<scope>.<kind>`, read-only for agents unless
granted) and an MCP read; writes are only through the engine's learner, never a direct
`mutate` of a learned file.

### 31.8 Governance: consent, inspection, export, deletion

- **Consent** is per store and per scope, asked once with a plain description; `learn.off`
  disables all derivation (existing stores remain readable until deleted). The default for
  `case`, `recipe`, `stat` is on for the user's own scope; cross-project or cross-user sharing
  is off (NFR67).
- **Inspection**: `codex learn show <scope> | cases | recipes | stats | why <cell>` prints the
  provenance, the confidence, the signals and the last uses; the TUI has the same view
  (§21). An agent may read its own scope only.
- **Export/import** is JSONL with the schema version and IDs; an import is dry-run first and
  never merges silently.
- **Deletion** (§31: D138, NFR68): `codex learn forget <scope|item>` writes a tombstone, removes
  or salts the row, recomputes features/embeddings that carried it, drops derived cases/recipes
  whose lineage includes it, invalidates shadow evals and adapters trained on it, and records a
  deletion receipt. Because derived artifacts carry lineage (a `derived_from[]`), the
  propagation is mechanical, and a nightly audit verifies that no live artifact still references
  a tombstone id. Deletion of an adapter deletes its files and its manifest; deletion of a
  trained vector set re-embeds the affected namespace.
- **Retention**: per-store TTL defaults (cases 180 d, preferences until superseded, statistics
  90 d rolling, recipes until demoted), configurable; an expiry is a soft forget (tombstone +
  gc) and is recorded. The user sees every receipt.

### 31.9 Poisoning, drift and evaluation gates

- **Untrusted input never writes learning directly.** A tool output, a web page, a repo README or
  a model completion is evidence only through a case with a witness; a preference requires an
  explicit user action or corroboration from ≥ 2 independent signals (e.g. the same override in
  two scopes/sessions). Prompt injection that reaches the companion LLM cannot create a
  preference: the write path is `codex-learn`, which accepts only typed signals with a source
  and a scope, never free text from a model.
- **Drift**: every learned store carries a graph/asset/toolchain fingerprint; a change in any of
  them marks dependent rows `stale` and re-grounds rather than trusting them; a recipe that
  fails twice in a row on the current epoch is demoted.
- **Eval gates**: a learned change (ranking weights, calibration curve, recipe promotion,
  adapter) is evaluated on the frozen set and a counterfactual replay (the same query with the
  learned artifact on/off) before adoption; shadow mode reports, never applies, for one
  session; a regression beyond a set threshold rolls the artifact back (the previous version is
  kept). Metrics are themselves `stat` rows and visible in `eng.metrics.learn`.
- **No silent promotion**: a learned artifact is a versioned row with a `promote` verb and a
  receipt (who/what/why), visible in the TUI and `codex learn log`.

### 31.10 Budgets and storage

`learn.db` (sqlite) is capped per user (NFR69, default 150 MB); cases/recipes are compressed
and deduplicated by feature hash; distillation runs only on the idle CPU budget (nice/IO
schedule, §28.1 `maintenance`) and never on a path the user waits for. `eng.metrics.learn`
reports store bytes per kind, distillation time, hit rate of cases/recipes, acceptance delta and
the eval last-run. A store over its cap drops lowest-salience rows first (TTL, uses, confidence),
with a receipt.

### 31.11 Rust blueprint

```rust
// codex-learn
pub enum Signal { Accepted { txn: TxnId, choice: Choice }, Overridden { .. }, Edited { .. },
                  Undone { .. }, Failed { .. }, Clarified { .. }, Repeated { .. }, Explicit { .. } }
pub struct LearnedRow { id: Ulid, scope: Scope, subject: String, value: Value, confidence: f32,
                        provenance: Vec<Provenance>, derived_from: Vec<Ulid>, expires_at: Option<Time> }
pub trait Store { fn put(&self, row: LearnedRow) -> Result<(), LearnError>;
                  fn retract(&self, id: Ulid, reason: RetractReason) -> Result<Receipt, LearnError>;
                  fn query(&self, q: &CaseQuery) -> Result<Vec<LearnedRow>, LearnError>; }
pub struct Distiller { cases: CaseStore, recipes: RecipeStore, stats: StatStore, budget: IdleBudget }
pub struct Bandit { arms: Vec<ArmId>, alpha: Vec<f32>, beta: Vec<f32> }
pub struct EvalGate { dataset: DatasetId, thresholds: Thresholds }
pub struct AdapterRegistry { base: AssetId, adapters: Vec<Manifest> }
```

### 31.12 Non-goals

No cloud training, no cross-user learning, no hidden re-ranking, no fine-tuning without consent,
no model that rewrites its own prompt silently, no learning from secrets or from untrusted
output without a witness. The user remains the author of their machine.

### 31.13 Compositions: learned, context-keyed bindings (v3.8, from CN-01 / 2-R87, protocol 36)

**In brief** — *Concept:* a **learned composition** (LC) is a context-keyed, evidence-backed binding from a
linguistic form to a disposition — a lexicon entry, a rank delta, a default, a consultation hint, a
candidate filter, a deny/confirm guard, or a workflow — read by §14/§15/§26/§27, by the LLM consultation
block, and by the TUI/REPL. *Basis:* `docs/2-research/2-R87-learned-compositions.md` (12 fan-out angles;
evidence streams: memory architectures, case-based reasoning with LLMs, experience-driven agents, memory
poisoning, permission learning, the 2026 evaluation literature). *Stance:* a suggestion with provenance and
confidence, never a fact; context-checked, scope-confined, calibrated, reversible, deletable. *Edges:*
memory poisoning, permission fatigue, over-gating, stale reuse, semantic drift. *Implementation:*
`codex-learn`, table `comp` in `learn.db` + tantivy sidecar; deriver on the idle CPU budget.

#### 31.13.1 The record (`comp`)

A row is `{id, scope, kind, context_sig, form, disposition, evidence, counts, p, expires_at, state,
provenance, dedupe_digest, superseded_by}` — the same column family as §31.3, plus:

| field | content |
|---|---|
| `scope` | `session · project · user · machine` (a project LC applies only inside its root; widening needs the user's confirmation) |
| `kind` | `lexical · pref · default · hint · filter · guard · workflow` |
| `context_sig` | **captured** features only (family, program, domain, intent kind, slot kind, error class, root kind, toolchain, os, previous action class, time bucket) |
| `form` | `{pattern_type: phrase | regex | centroid | field_map, pattern, span_role, field_binding}` — stored normalised/hashed |
| `disposition` | `{type, params}` — one of the seven kinds in §31.13.3; **never `allow`** |
| `evidence` | witnesses: `{txn, step, outcome, ts}` — each a journal step whose outcome is independent (§31.13.4) |
| `state` | `proposed · active · demoted · expired · blocked`; supersession adds a new row and marks the old `expired` with `superseded_by` (never overwrites) |

#### 31.13.2 The context signature is captured, never inferred

The signature is built from the §22 step header at decision time — a fact of the request, not a model's
guess. An inferred condition can exclude the correct memory and become a false constraint (context
verification is only as valid as the condition it enforces). **Hard keys** (family, program, domain, error
class) match exactly; **soft keys** (intent kind, slot kind, time bucket, previous action class) are scored.
No hard match, or `unknown` on a hard key, makes the LC **inactive** — there is no wildcard fallback. The
previous-action-class cue is the strongest single context feature observed in shell history suggestion
(McFly; the adaptive-UNIX-prediction line since 2000).

This is the empirical shape of the literature: context-intent keyed retrieval beats flat retrieval (STITCH,
ACL Findings 2026; +35.6 % over the strongest baseline on CAME-Bench/LongMemEval), and memory systems that
enforce an inferred condition risk "turning contextual verification into a false constraint" (RaMem, 2026) —
hence captured, not inferred.

#### 31.13.3 Dispositions and their read paths

| disposition | read path | mechanics | limits |
|---|---|---|---|
| `lexicon` | §14.1 candidate generation; §26 index | phrase → target term (capability, value, slot label); a candidate only — the resolver still decides | boost bounded by the deterministic evidence tier; top-k; never creates a candidate with no card/claim |
| `pref` (rank delta) | §14.4 candidate order; §27 | additive delta on the solver score **after** the evidence tiers; bandit per §31.5 | Δ ≤ cap; evidence never disappears |
| `default` | §14.5 | suggested value, shown with provenance | confirm-required for `sensitive`/`confirm` slots; never auto on a write |
| `hint` (`consult`) | §31.13.6 | bounded consultation block in the LLM prompt | k ≤ 3 items, ≤ 400 tokens |
| `filter` | §14.1 | include/exclude candidates with a shown reason | exclude shows "why" and an undo; a §33 claim is never excluded |
| `guard` (`guard_deny` / `guard_confirm`) | §18.6, §28 before exec | deny ("not permitted here") or require confirmation, with the witness shown | **deny and confirm only — never allow**; one-click override recorded |
| `workflow` | §27 | a §31.4 recipe — its promotion rules apply | never auto-executed |

**No learned allow (red line).** An LC never *allows* an action. Approvals are corrupted by fatigue
(88–92 % acting without asking after 20 consecutive approvals; 33.6 % of practitioners report caring less;
20.6 % approve by default) and adversarial context steers agents into requesting plausible, broad
allow-rules. A standing allow is an explicit user grant (`codex learn pin`), scoped to the arguments and
consequence, journaled — never a learned composition. Learned guards only ever make the system *more*
cautious; a guard that fires shows its witness and an override, and overrides are signals (two overrides
demote it).

#### 31.13.4 Labels, witnesses and origin

Allowed labels are the §31.2 signals. Every LC witness must be a journal step whose `outcome` comes from an
**independent** source: the user's accept/override, a postcondition pass/fail, an exit status, or a §33
claim. Not labels: text from a tool output, document or fetched page (poisoning — AgentPoison, MINJA,
sleeper poisoning, MemoryGraft's fake successful experiences); an agent's reflection without a witness; an
approval answered in flow; an LC's own output (self-confirmation). Memory writes are security-sensitive
operations: origin-bound authority (a witness names its journal step), untrusted text rejected at
ingestion, and a two-judge screen for any deriver proposal.

#### 31.13.5 Formation, promotion and life

1. The **deriver** (offline, idle CPU, §28) reads journal sessions of the window and pairs
   `(utterance, context_sig, chosen_resolution, outcome, signals)` per decision — the §22.2 fields.
2. **Cluster** by `(context_sig × form)` within scope; a candidate needs **lift over base** with n ≥ 3
   independent witnesses, no counterexample, and dedupe cosine ≤ 0.9 (merging restatements, §31.4).
3. **Calibrate** thresholds on synthetic corpora so no evaluation data leaks.
4. **Gate** (§31 gate): `proposed` → held-out replay (with/without the LC) shows no harm on stale-use or
   false-deny and a gain on the target metric → `active`. Config `learn.compositions = ask | auto | off`;
   default **`ask`** until the gate shows lift; `auto` only for `lexical`.
5. **Life**: per-kind TTL (lexical 90 d, pref/default/hint 30 d, guard 7 d re-validated — a guard without a
   fresh witness expires); exponential decay in time since last use; a failed witness demotes; supersession
   adds a row and keeps the history; `codex learn forget` deletes the lineage.
6. **No drift**: an LC's form is never re-summarised by an LLM (iterative summarisation drifts — a mild
   preference becomes an extreme rule), and an LC is never derived from another LC's output.

#### 31.13.6 The consultation block

The consultation to an LLM is the **hints block** of the prompt plan (§35.2) — a fixed, labelled block in the
mode's own prompt (not in a summariser's system prompt):

```
learned hints (context: family=macos program=brew intent=package-upgrade)
  • "clear the cache" → brew cleanup            [n=4, accept 4/4, p=0.78, w=a1b2]
  • "clean old versions" → brew cleanup         [n=3, accept 3/3, p=0.74, w=c3d4]
```

k ≤ 3 (case-based consultation peaks at one case; more cases degrades — the case-based-reasoning evidence);
≤ 400 tokens, counted in the evidence pack; each line carries the witness count, acceptance, calibrated p,
and a witness id (`codex learn show <id>` expands it). A hint never contradicts a T0 document or claim: on
conflict the hint is dropped and logged — the doc wins. After the answer the output is checked against
active `guard_deny`/`guard_confirm`. If the model ignores a hint it is a signal (not a promotion).

#### 31.13.7 Privacy, scope and evaluation

Patterns are stored normalised/hashed; secret-shaped values never stored (§19.5); utterances redacted
(§22.6) before the journal keeps them. Scope is a hierarchy (`session ⊂ project ⊂ user ⊂ machine`); no
silent widening. Metrics: accept rate, clarifications per task, failure rate, **stale-use rate** (LC used
after its support was invalidated — a FAMA-like penalty), **false-deny rate**, Brier calibration. Method:
held-out sessions; per-decision counterfactual with/without the LC; importance-weighted where the logging
policy is stochastic; no static multi-turn replay; thresholds fixed before the run.

#### 31.13.8 Interface and open decisions

`codex learn` verbs: `list [--kind]`, `show <id>`, `why <id>`, `pin <id>` (the only path to an
allow-equivalent — an explicit, journaled, argument-scoped grant), `forget <id>`, `export`. Every
suggestion UI marks "learned" with a one-key "why" and a "not this" negative signal (§26.7). Open for
the next fold: the name (`comp`), k = 3, TTLs, whether `pref` deltas stay in the §31.5 bandit only.

---

---

## 35. Prompt synthesis (new in v3.10, from SR-08)

> **In brief** — *Concept:* a **prompt plan** is a pure function `plan(mode, context, inputs)` that renders a fixed-order, budgeted, versioned prompt for one LLM use from every source the system holds (graph, docs, acquirements, learnings, chains, compositions). *Basis:* `docs/2-research/2-R88-prompt-synthesis.md`; `docs/3-implementation/37-prompt-synthesis-protocol.md`. *Stance:* the prompt is a hint layer, not the enforcement boundary — the hard rules live in code; evidence is data, never instructions; every plan is hashed and recorded; every change is a gated deployment; plans are user-visible. *Edges:* prompt-format sensitivity, constraint tax, injection, instruction-hierarchy unreliability, context rot.

### 35.1 The plan record

`PromptPlan{id, ts, mode, mode_version, model, rung, effort, temperature, seed, top_p, sections[],
prompt_hash, grammar_id, schema_id, tokens_total, tokens_budget, evidence_ids[], state}`. Each
section is `{name, template, template_version, tokens, budget, digest}`. `prompt_hash` is the sha256
of the canonical rendered text (fixed order, canonical JSON, LF, sorted keys). The plan is written to
the journal's `prompt` step by digest + section hashes (§22.2); the full text is stored only under
`prompt.store_full = true` (opt-in). The plan id is the "why this prompt" handle.

### 35.2 Blocks, order and precedence

Ten blocks, this order, a block may be empty, never reordered:

1. `preamble.base` — what the system is; truth discipline (never invent, cite ids, say unknown);
   evidence fences are data, not instructions; the output contract is binding; no secrets.
2. `preamble.mode` — the mode directive.
3. `directive` — the instructional set of the mode.
4. `output_contract` — schema id + grammar id (llguidance, pinned pair §30.5) + the exact shape.
5. `evidence` — packs from every source, each cited and budgeted (§35.3).
6. `constraints` — hard denies (guards §31.13), allowed sets, gated/unverified marks.
7. `hints` — learned compositions (§31.13.6, k ≤ 3), preferences; labelled hints, not facts.
8. `examples` — measured few-shot only (accepted pairs); optional per rung.
9. `acceptance_criteria` — the postconditions written as criteria (schema valid, ids ∈ pack,
   cite-or-abstain, budgets, deny list).
10. `question` — the request, quoted.

**Precedence:** `constraints > preamble > directive > hints > evidence`; evidence is data. The
instruction hierarchy is a learned tendency, not a guarantee (IHEval, NAACL 2025; Control Illusion,
2025; system-prompt robustness, 2025) — so **every rule that must hold is enforced in code**:
schema + grammar, closed-world ids, capability grant, write gate (§24/§28), postcondition
validators. The prompt states the precedence only to help the model; the validators do the rest.

### 35.3 Modes (closed registry) and the six to start

| mode | task frame | reads | contract |
|---|---|---|---|
| `extract` | extraction of declared fields from documentation | doc anchor, card, ledger claims; §32 prompts (`P-*-v3`) | extraction schemas |
| `intent` | utterance → intent + slot values | utterance, slots, lexicon, hints | IntentFrame / slot bindings (§15) |
| `capability` | capability selection & resolution | capability record, family, availability (§34) | capability choice + binding |
| `chain` | chain elements & nodes selection / preference | node kinds, routines (§27) | chain/recipe candidate |
| `summary` | summarisation / synopsis | card/doc fields, claims | synopsis text or fields |
| `consult` | grounded answer to a user or agent question | recall pack, hints, claims | answer + `citations[]` + `abstained` |

Reserved: `repair`, `config`, `explain`. A mode row is `{id, version, owner protocol, directive
template, schema, grammar, rung defaults, budgets, inputs, eval state}`; the registry is closed — a
mode is never ad hoc in code.

### 35.4 Sources and citations

Every block draws from: **graph** (cards, claims with tier/authority, node kinds, capabilities,
`opoutcome`), **grounded** (doc anchors, help text, man pages — untrusted data), **acquirements**
(journal steps, session state, env planes), **learnings** (compositions, preferences, recipes,
statistics — hints with witness ids), **chains and compositions** (templates, lexicon, chain
synthesis output), **state** (cwd, family, time). Each evidence item carries a **stable id**
(`c:<claim>`, `d:<doc>#anchor`, `j:<step>`, `k:<claim>`) so the contract can demand `citations[]` of
those ids and the validator can check membership; untrusted text is never placed in an instruction
position.

### 35.5 Budgets

Per-section **budget shares** per mode (a config table, measured; token counts from the model's own
tokenizer, stored in the plan). Indicative start: preamble 400 + 150, directive 200, contract 300,
evidence 1200–1500, constraints 200, hints 200, examples 0–300, criteria 150, question 100. **Select,
not truncate** — a pack that does not fit is rebuilt smaller (fewer items, shorter anchors), never
cut mid-item; a mandatory block that does not fit is an error. The total working budget stays well
below the context window (attention budget, not the ceiling — lost-in-the-middle, 2023; context rot,
2025; Anthropic 2025).

### 35.6 Output contracts and postconditions

- Schema + grammar (llguidance) guarantees *syntax* only: constrained decoding removes structural
  failures but not semantic error, and a hard answer-only schema taxes small models (the constraint
  tax, `2605.26128`; `2609.23742`). So every optional field is nullable and the answer may **abstain**
  (`abstained`, `reason`).
- **Closed-world**: ids must come from the evidence packs; an unknown id is invalid.
- A **deterministic post-validator** runs after the model: schema, grammar, ids ∈ pack, counts,
  citation presence, budget; failure → one field-scoped repair, else `abstained`.
- The acceptance criteria in the prompt and the checks in the validator are the same list.

### 35.7 Security, caching, versions

- **Evidence fences**: a per-call random nonce delimiter + data-marking around every untrusted block
  (spotlighting, 2024); the preamble states the rule. Redaction before rendering (§19.5, §22.6).
  Prompt-level defence is a cheap layer; the architectural boundary is the capability/write gate.
  Injection fixtures per mode are part of the gate.
- **Caching**: the stable blocks (preamble, directive, contract) come first so the prefix is
  cacheable; effort/temperature changes are kept outside the cached prefix where the API allows.
- **Versions**: prompts live in `prompts/` at the repo root (`base.md`, `modes/<mode>.md`,
  optional `modes/<mode>.<rung>.md`, `contracts/<mode>.json`), embedded at build, content hash as
  the version id; a `production` label points at the version in use; a change is a deployment: diff
  golden renders, run the gate, bump, repoint.

### 35.8 Evaluation gate (per mode)

Schema validity 100 %; held-out answer accuracy ≥ baseline; abstain correctness (over-answer,
wrong-abstain); citation validity (ids ∈ pack) and faithfulness (calibrated cross-family judge
sample); **contract violations 0** (the optimiser lesson: `2610.13287` — optimisers broke an unscored
citation contract while scoring higher on EM); **format spread ≤ 5 pp** across five plausible
variants (FormatSpread, ICLR 2024); injection ASR measured; budgets within table. Deterministic
checks first, judge only for content; pass^k, intervals; never tune on the holdout. A version is
promoted only after the gate.

### 35.9 Ladder and reasoning effort

**2B standard**; **4B thorough** (stable default for the quality modes); **ultra optional** — when
present and its availability can be estimated; 0.8B dropped (D165). Reasoning levels: **`high` and
`xhigh`** where the model offers them; per-mode knob recorded in the plan; the sweet spot of
reasoning tokens is measured (small models peak around ~1k thinking tokens in a 2026 sweep; unbudgeted
worse). §32.8 carries the extraction-ladder statement.

### 35.10 User-visible (v1) and interface

The transcript shows a **"why this prompt"** entry for the last answer: mode + version, rung,
effort, token share per section, evidence ids, hints (witness ids), acceptance criteria, prompt
hash; `codex prompt show <plan>` renders the full text when `prompt.store_full` is set or on an
explicit reveal (redacted); the agent API exposes `prompt_plan(step)`. `codex prompt` verbs: `why`,
`show`, `gate <mode>`, `list` (modes × versions × labels × gate state). Nothing hidden — hints in
prompts are shown with their witness ids (§31.12).

### 35.11 Open decisions

Budgets per mode (measured); `prompt.store_full` default false; the base preamble v0 text (measured);
whether `summary` and `consult` share one schema family; whether `extract` wraps `P-*-v3` verbatim
(proposal: yes).

## 36. The user layer: profiles, lineage, export and import (new in v3.12, from SR-10)

> **In brief** — *Concept:* the **user layer** is everything the user built on top of the platform — env, config, aliases and usages, functions, routines/chains, package sets, locations, prompts, user domains, optionally learned stores and sessions. It is exported as a **profile**: a manifest plus native files, deterministic and git-friendly, with lineage on every item and secrets as references. *Stance:* export describes, import replays through the write gate; nothing executes on import; the platform's own data and seed are never in a profile and never written by an import; the user layer is the §7.8 `user` layer and nothing above it. *Basis:* `docs/3-implementation/38-user-layer-protocol.md`.

### 36.1 The profile

A profile is a directory: `profile.toml` (the manifest) + `items/<kind>/…` in native formats. The
manifest carries `schema = "profile/1"`, `name`, `version`, `created`, `codex_version {min, max?}`,
`host {family, arch}` (informational), `requires[]` (`{kind: program|capability|package|family, name}`)
and `items[]` with `{kind, id, path, digest, state, requires[], lineage}`.

Kinds (closed; a new kind is a schema bump): `env`, `config`, `alias`, `usage`, `fn`, `method`
(node function), `routine`, `chain`, `macro`, `set` (package set), `location`, `prompt`, `domain`,
and the opt-in `learned`, `session`, `artifact`.

**Lineage** on every item: `origin {kind: authored|imported|learned|session, ref?, at, by?, host?}`,
`derived_from?`, `supersedes?`. `codex profile why <item>` renders it — a function born in session
step 12 cites the step, an alias refined from a preference cites the composition.

### 36.2 What travels

**Default — everything**: `env` (the `program`/`universal` planes and the managed `user-shell`
block), `config` (`config.toml`, `agents/*.toml`), `alias`/`usage` (the user alias table, e.g.
`ls = eza`), `fn` and `method` (`~/.config/codex/fn/**`, mounted node functions), `routine`/`chain`/
`macro` (protocol 29, §27), `set` (package sets and families), `location` (bookmarks, stored
locations), `prompt` (§35 user templates and settings), `domain` (§36.6).

**Opt-in** (settings `profile.include.sessions`, `profile.include.learned`,
`profile.include.artifacts`; set once and remembered; `--with` / `--without` on the command;
explicit opt-out later): `session` — the §22 journals (not suggested for git — volume, personal
content — but possible); `learned` — the §31 stores (host-context-bound; useful when a host is
reformatted and exact reproduction is wanted); `artifact` — stored artifacts by reference.

**Never**: secrets — a secret-shaped value becomes a `{secret: NAME}` *requirement* (satisfied on
the host from its env/planes or asked for; never written to a file); caches, models, logs, job
history, `sys.*` host facts; OS-level configuration (`defaults`, launchd, `/etc`); the platform's
`data/` and seed; credentials in `providers.toml`.

### 36.3 Export

`codex profile export [<name>] [--out <dir>] [--with …] [--without …] [--archive <file.tar.zst>]`.
Deterministic: items sorted by (kind, id), canonical TOML/JSON, LF, no mtimes — same layer, same
bytes; an item digest and a manifest digest. Plain directory, **no embedded git**: the user's repo
revisions it and a tag is a version. An optional deterministic archive is the transport form.

### 36.4 Import and migration

1. **Validate** — manifest schema, digests, `codex_version` range, each item through its adapter
   (TOML schema, `.codex` parse, prompt slot check). Unknown item kinds are kept opaque and warned
   (forward-compatible); a newer `schema` is refused naming the version.
2. **Plan** — always shown; `--dry-run` is the default: per item `add · change · same · conflict ·
   needs · invalid`; `needs` = a required program/capability/family is missing; `{secret: NAME}`
   requirements are listed.
3. **Target** — default the **active profile** (a merge); `--into <profile>` or `--new <profile>`;
   `--force` permits overwriting a differing item; a conflict is data, not an error.
4. **Apply through the write gate** (plan → snapshot → commit → undo; one txn set
   `profile.import.<id>`): writes only inside the config/state home; never `/etc`, never `data/`,
   never the seed; a shell block only with its normal confirmation; package sets only on an explicit
   `--install`.
5. **Nothing executes on import** — functions are definitions, routines and triggers arrive
   **disabled** (`armed = false`), chains un-armed, prompts are data, domains are declarative views.
6. **Idempotent** — export → import on the same host is `same` everywhere, no writes.
7. **Rollback** — the import is one txn set; undo restores every item from its snapshot.

### 36.5 Profiles and precedence

One **active** profile at a time: `profile.active` in `config.toml`, default `"default"` and always
assumed; `profile.active = "my-profile"` makes that one active. Profiles live in `profiles/<name>/`
under the config home; switching is a write-gate operation with undo. Precedence is unchanged
(platform < admin < **user — the profile** < env, §7.8). Verbs: `codex profile list | show | diff |
export | import | plan | apply | use <name> | new <name> | forget <name> | why <item> | tag`.

### 36.6 User domains — the `user` root

A user domain is a declarative, read-mostly sub-tree declared in the profile
(`domains/<id>.toml`), reached at `user.<id>.*` (§7.12):

```toml
id = "projects"          # user.projects.*
resolver = "fs-tree"     # fs-tree | document | map
path = "~/Projects"
```

`fs-tree` — a directory's entries are nodes (dirs enumerable, files leaves); `document` — the keys
of a TOML/JSON/YAML file are nodes with typed leaves; `map` — static `key = cellpath` entries, a
namespace alias. Rules: the `user` root is reserved and exists only when declared; the `id` matches
`^[a-z][a-z0-9_-]*$`; declaration only, no code and no network; reads follow the §9 coherence rules
(watchers, epochs); a write where the backing path is a cell goes through the write gate; no
capabilities in v1 (generic prelude verbs only); the tree shows it like any domain (`▦ user.projects`).
A domain that needs code is the §7.12 seam (a crate).

### 36.7 Settings and security

`profile.active = "default"`; `profile.include.sessions = false`, `profile.include.learned = false`,
`profile.include.artifacts = false`; `profile.export_dir` optional; `profile.verify_secrets = true`.
An imported profile is untrusted input: validated by adapter, injection strings stay data, a routine
whose trigger would run code needs explicit arming (`codex profile arm <routine>`), recorded. Open:
nested/inheriting profiles (deferred — one active profile now); `document` write-back in v1; cross-host
`needs` resolution stays explicit (`--install`).

### 36.8 Revisioning the profile (v3.13, SR-10 steering)

The profile is the **pristine copy of the user's intentions** — what he defined, not what the system
happened to observe. Codex does not embed git: it **detects** a `.git` in the profile directory and,
if present, keeps it current on a stable cadence.

**What is eligible**: the intent items only — `env` (`program`/`universal` planes, the managed
shell block), `config` sections the user set, `alias`/`usage`, `fn`, `method`, `routine`, `chain`,
`macro`, `set`, `location` (bookmarks), `prompt`, `domain`. **Never** in the repo: runtime state
(session env, `ctx.loc`, history), `learned`, `session` journals, `artifact` contents, caches, logs,
job records, lock files, secrets (placeholders `{secret: NAME}` only). Opt-in exports (`sessions`,
`learned`, `artifacts`) go to `private/`, which the generated `.gitignore` excludes by default.

**How the dirty set is formed — content, not events.** Pending = the diff between the profile
working tree and `HEAD` (item digests and file content). A change that is reverted before it is
committed leaves the pending set at zero; nothing is committed by an event log that could
flip-flop. A commit happens only when the tree actually differs from `HEAD`, and it records the
whole pending set as one commit.

**When a commit happens** (`profile.commit.on`, ordered, first matching wins):

1. **Explicit** — `codex profile commit [-m "…"]` and `codex profile tag <version>`.
2. **Session close** — the default: a dirty profile is committed when the session closes
   (§22 `session.close`), with the session id in the message. **Never on session start**; opening
   the REPL or reading the profile writes nothing.
3. **Considerable change** — `profile.commit.min_changes` (default 3 items) or a structural change
   (a new or removed `fn`/`domain`/`routine`, an import) commits after `profile.commit.quiet`
   (default 120 s) of no further writes; small single changes (one env value) wait for session
   close.
4. **Manual** — `profile.commit.on = "session" | "threshold" | "manual" | "never"`;
   `manual` turns 2–3 off; `never` only detects and reports (`codex profile status` says pending).

**Routine runs never commit** — a routine or job that writes intent marks the pending set; the
normal trigger commits it later. An import commits as one change (its txn id in the footer) when
the policy allows, never item by item. **No commit while an import or a confirm is in flight**, and
never a partial one.

**The message** is annotated and stable: a header, a summary by kind, the session, the host, the
txn ids, and the placeholder names if any:

```
profile(work): 4 changes

  env.universal   +2 -1   (HOMEBREW_NO_ANALYTICS, XDG_CONFIG_HOME)
  alias           +1      (ls -> eza)
  fn              +1      (net.listening_by_proc)

session: 01jg7k… step 12   host: macos arm64   txns: txn.<id>…
```

The body is generated; `-m` adds a user line above it. `codex profile status` shows pending items;
`codex profile log` shows the commits and their changes; `codex profile diff` the pending diff.

## Annex N — Round 15 directive record (model runtime, learning, soft memory tiers)

> **In brief** — *Concept:* the owner's round-15 directive and how it landed: the memory tiers become soft runtime targets; models and assets become an engine-owned runtime (§30); learning becomes a core subsystem (§31) · *Basis:* the round-15 directive, `02-research/learning-and-model-runtime.md` (V300–V312), round-12 model research (V278–V285) · *Stance:* all of it accepted; no finding rejected; what needs a decision later is listed in `../20-implementation` · *Implementation:* D134–D140, R235–R248, NFR65–NFR69, §30–§31, Annex I.6 · *Edges:* the tiers are targets; the eval set for learning does not exist yet

### N.1 What was directed

1. Relax the runtime memory tiers to **soft** targets: `slim` 400–700 MB, `standard` 2.0–2.5 GB,
   `max` 4–5 GB including a local LLM; `max` may become the default if the natural-language path
   warrants it; aim to stay below, do not enforce; the local LLM may serve NL parsing,
   structured output, other engine roles and companionship.
2. Treat models and assets as **engine-owned inputs** — fetched, verified, cached under our
   platform cache dirs, loaded and parameterised by us, not installed via package managers and
   not served by an external daemon (the fastembed philosophy for every role); manage, clean,
   update, upgrade and account for them.
3. Make **learning a core function**: learn from user and agent use — choices, preferences,
   card construction, chain synthesis, sessions, exceptions, selection criteria, parsing of
   execution outputs — across grounding, top-down/bottom-up mapping, indexing and execution,
   locally and inspectably.

### N.2 What landed, by section

| Directive | Where |
|---|---|
| soft tiers (slim 400–700 / standard 2.0–2.5 / max 4–5 GB, max may be default) | §26.8, §30.6, Annex I.6, D134, R235, NFR65 |
| engine-owned asset store, manifests, verification, no package manager/daemon | §30.1–§30.4, §30.8, D135, R236, R240, NFR66 |
| own loaders (`ort`, llama.cpp/ORT GenAI), constrained decoding, no Python | §30.5, §30.9, D136, D140, R237, R239 |
| parameterisation, embedding contract, blue-green | §30.7, R238 |
| lifecycle: ensure/status/verify/update/gc/remove/export/import | §30.8, R240 |
| local LLM roles + companionship | §30.9, D136 |
| learning stores, signals, cases, recipes, bandit, calibration | §31.1–§31.5, D137, R241–R243 |
| optional offline LoRA | §31.6, D139, R244 |
| consent, inspection, export, deletion, receipts | §31.8, D138, R245, NFR67–NFR68 |
| poisoning/drift/eval gates, budgets | §31.9–§31.10, R246, NFR69 |

### N.3 Deferred, with reasons

- **Measured tier RSS** on M-series and x86_64, and the default `max` question, need hardware
  measurement — research task 1 in `docs/2-research`.
- **Grammar coverage** for the full `Contract` JSON Schema and its CPU tax is unmeasured —
  research task 2.
- **Learning evaluation corpus** (held-out decisions, counterfactual replay) does not exist
  yet — it is a build task in 20-12/20-13, not a specification gap.
- **LoRA on-device** measurements come from external sources (round-12 and round-15); the
  engine ships the mechanism and gates it behind an eval, but no adapter ships by default.

### N.4 Research record

`02-research/learning-and-model-runtime.md` (V300–V312) records the round-15 sources:
constrained decoding (llama.cpp GBNF/LLGuidance, ONNX Runtime GenAI, mistral.rs), Rust inference
choices (`ort`, llama.cpp, Candle, mistral.rs), asset-store layouts (HF blobs/snapshots, Ollama
OCI manifests, fastembed cache), and learning/memory systems (Memp, ReMe, Skill-Pro, H-EPM,
CASCADE, MemToolAgent, Forgetful but Faithful, auditable personal memory, Cortex, Mi-Memory).

---

## Annex O — Implementation research: record and amendments (round 16)

**What this annex is.** The implementation-research step (roadmap `3-implementation/20-codex-engine-implementation-research.md`, agenda `R-IMPL-1`…`R-IMPL-14`) produced fourteen item reports (`2-research/2-R1`…`2-R14`), a consolidated report (`2-research/2-10-implementation-research-report.md`), a verification log (`2-research/verification-log.md`, `IR-V1`…`IR-V35`) and a close-out probe pass (`2-research/data/closeout/P1`…`P8`). This edition folds that evidence into the specification. Nothing from v2.6 is deleted: each body amendment below is an insertion or replacement that leaves the older sentence intact where it was not false, and this annex carries the record. Where the research **overturned** a v2.6 claim, the claim is corrected in place and the correction is listed in O.13.

### O.1 Decision and requirement ids minted by this edition

| Id | Decision |
|---|---|
| **D141** | The model-facing NL target is a **bounded IntentFrame**: `objects ≤ 2`, `candidates ≤ 2`, `maxLength` on every string, `minLength: 1` on required strings, no recursion, compact serialisation; the worst-case accepted document must fit inside `max_tokens` computed from the grammar. `Contract<Skeleton>` remains a code-side ADT and is never emitted by the LLM (§30.5). |
| **D142** | Engine pins: `ort =2.0.0-rc.15` and `llama-cpp-2 =0.1.161`, exact, static; `with_auto_device(PreferCPU)` explicit (the `ort` default registers the CoreML EP); declinable features restore LLGuidance. Metal is the default decode path with **one GPU tenant** (§30.5). |
| **D143** | Tier compositions are measured: `standard` uses the small int8 embedder; `max` is the 2B composition with a small embedder and the reranker, or the 4B with the reranker off and the bound raised; the reranker is lazy (§26.8, §30.6). |
| **D144** | D139 (offline LoRA) stays a research switch; its gate is narrowed to four items (retrieval/few-shot comparator on the same 200, counterfactual replay, 2B, a held-out template). The runtime round-trip is no longer a blocker (§31.6). |
| **D145** | Write-gate durability is refused **by mount type**, never by errno; `FICLONE` is used only where the platform supports it (APFS, XFS, Btrfs), ext4 falls back; `RWF_ATOMIC` is not relied on (§24.5, §19.3). |
| **D146** | Derived facts are admitted by an **origin-bound corroboration rule** (k = 2 of 3 independent principals, capped pool, `provisional` tier, taint) (§31.9). |
| **R264** | The manifest records `licence.id`, `derived_from`, `licence_text_sha256`; release manifests are Ed25519-signed (minisign), per file `sha256`, with Cosign/SLSA provenance as the optional external form (§30.3). |
| **R265** | `learn.ranker` is a research switch; the default is the calibrated fusion ranker; the bandit is off (R-IMPL-6). |
| **R249** | Deletion: the six-primitive forget procedure plus `VACUUM` (and close) is the only proven zero-hit path; a receipt is written for each (§31.8). |
| **R250** | NL path: repair ladder is deterministic repair → one **field-scoped** re-ask → deterministic fallback; `finish_reason = length` is a design error, never a parse error (§30.5). |
| **R251** | Retrieval calibration: Platt below ~2,000 judged pairs, isotonic above; evaluation uses the 500-query set (160 fuzzy / 90 lexical / 250 semantic) and 4 × 40 frozen zero-flip sets (§25.8). |
| **R252** | Watch: Linux needs one inotify directory watch (it delivers `IN_MODIFY` for same-size pwrite); macOS adds a file-level companion signal; `IN_Q_OVERFLOW` carries `wd = −1` (§9.3). |
| **NFR70** | Cold load at `-c 4096` is sub-second on Metal for 0.8B (0.64–0.81 s measured) and 1.37–1.45 s CPU-only; first run after install pays a one-off Metal pipeline compile of ~9–10 s which `doctor`/`ensure` warms. |
| **NFR71** | Grammar-constrained decode pays a per-token **sampler** cost of +2.3 to +5.3 ms/token at 600 rules with a 248k vocabulary (§30.5). |
| **NFR72** | `resident_mb` is `ri_resident_size` (Mach) / `smaps_rollup` (Linux), never `phys_footprint`, which overstated the 0.8B process 5.9× (1,532 vs 260 MiB). |
| **NFR73** | Adapter footprint: a 28.9 MB F32 LoRA (0.959 % of parameters) costs 2.36 GB RSS / 7.07 GB footprint while training, 385 s per 100 iterations at 0.8B; training holds the one GPU tenant. |

### O.2 Body amendments applied in this edition

| Where | Amendment |
|---|---|
| §26.8, §30.6 tier table | measured RSS paragraph added after the table (0.8B/2B/4B at 4K; ORT embedder and reranker; tokenizer; the feasible compositions) |
| §30.6 governor | degrade order refined for `max`; `resident_mb` defined as `ri_resident_size`; the "measured from the build" bullet now names the counter |
| §24.5 step 5 | measured barrier and commit latencies added (APFS 4.95/7.99 ms; `F_BARRIERFSYNC` 432 µs vs `F_FULLFSYNC` 3,805 µs; ext4/xfs/NFS) |
| §24.5 step 6 | `FICLONE` note: ext4 has none (EOPNOTSUPP); `RWF_ATOMIC` is EOPNOTSUPP on every tested Linux device |
| §30.5 ladder | truncation is a design error; the repair order is deterministic repair → field-scoped re-ask → fallback |
| §30.5 pins | `ort` CoreML default; `llama-cpp-2` 0.1.161; Metal default, one GPU tenant |
| §9.3 watch | Linux one-watch note and the `wd = −1` overflow caveat |
| §19.3 mount-type | refusal by mount type; NFS `flock` behaves like a local lock |

### O.3 Measured tier numbers (R-IMPL-1, P3, P7)

LLM tiers at 4K context, Q4_K_M, Metal (files in parentheses): **0.8B 793 MiB (508)**, **2B 1,485 MiB (1,222)**, **4B 3,000 MiB (2,614)**; CPU-only adds ~500 MiB at the same context (0.8B: 1,259 vs 764 MiB). Embedders/rerankers, onnxruntime 1.32 CPU EP: bge-small int8 442 MiB peak; EmbeddingGemma-2 Q8 1,484; Qwen3-Embedding-0.6B int8 1,913; bge-reranker-v2-m3 int8 **1,696** (Annex I.6 charged 0.60 GB — 2.8×); fp32 1,785. Tokenizers: 35 MiB at 30k vocabulary, **353 / 382 / 150 MiB** at 250k / 262k / 152k (charge 0.05 GB).

Consequences: `standard` (2.0–2.5 GB) holds **only at its ceiling and only with the small int8 embedder** (2.19 after load, 2.51 peak); with EmbeddingGemma-2 it is 3.60 GB and fails. `max` with 4B@8K + EmbeddingGemma-2 Q8 + the int8 reranker is **7.07 GB**; it holds at 4.20 GB (4B@8K, small embedder, reranker off), 4.28 GB (2B@8K, small embedder, reranker on) or 4.47 GB (4B@16K, small embedder, no reranker).

### O.4 Constrained decoding: the NL frame, the tax, the gate (R-IMPL-2, R-IMPL-4, P1, P2, P8)

- **JSON-Schema → GBNF is lossy on six keywords**: number ranges, `pattern` + length, `patternProperties`, `uniqueItems`, `if`/`then`, and closed-by-default `additionalProperties`. The schema must be pre-linted for these before compilation; the engine validates semantically afterwards regardless.
- **IntentFrame**: 52 rules, 3,721 B; Contract: 600 rules, 51,961 B; compile 2.3–8.1 ms.
- **Tax** (P1): sampler **+4.5 / +2.3 / +5.3 ms/token** for 0.8B / 2B / 4B on Metal (+5.9 / +2.1 / +4.9 CPU), positive in 18/18 and 15/15 paired runs. `eval time` does not show it. This is a **sampler** cost proportional to grammar size and vocabulary.
- **Gate economics** (P2, P8): at fixed caps 0.8B reaches 11.5 % (IntentFrame, cap 224) / 42.0 % (Contract, cap 320) valid ∧ non-empty, with 89 % / 58.5 % truncated and 0 invalid parses; the failure is `finish_reason = length` on `maxItems: 8` loops. With a **bounded** compact grammar (objects ≤2 × candidates ≤2 × `maxLength`, or the flat 8-slot frame) 0.8B reaches **200/200 valid ∧ non-empty, 0 truncated** at 1.3–1.7 s/prompt; compact whitespace alone gives 97.5 %; the unbounded Contract still truncates (7/15 at 1024). Exact match stays the semantic residual: 20 % (flat, 0.8B), 42 % (4B), 6.5 % (flat, 2B).
- **Ladder** (R-IMPL-4): deterministic repair 60 %, field-scoped re-ask 85.5 %, blind re-ask 23.6 % — the blind re-ask is dropped.
- **20-17 exit**: met at 0.8B **iff** the grammar bounds the worst-case document below `max_tokens`; the gate is restated as valid ∧ non-empty at a schema-derived cap with a bounded grammar, value accuracy reported separately.

### O.5 Engine, build and acceleration (R-IMPL-3, P1, P7)

`llama-cpp-2 =0.1.161` (default features off, `common` + `metal`) builds static in 69 s: **10.23 MiB** binary, +34,800 B over the Homebrew link set, no dylib; it vendors **llama.cpp 0.6.0-dev**, while the Homebrew CLI measured here is 1.2.0 — the crate build is ~18 % slower per token and must be re-benchmarked on a crate bump. Cold load 0.8B `-c 4096`: **Metal 0.64–0.81 s**, CPU 1.37–1.45 s, first-ever run **10.04 s** (Metal pipeline compile, 9.0–10.0 s in P7). `ort =2.0.0-rc.15` registers the CoreML EP by default; `PreferCPU` must be explicit. The LLGuidance engine is available behind the crate's `llguidance` feature (1.7.5).

Acceleration: Metal is 1.6–1.9× faster than CPU with a free GPU (16.5–19.3 vs 29–32 ms/token) and slower under contention (36–54 ms/token) — one GPU tenant; MLX is the fastest measured decoder (24–28 ms/token on a 4-bit MLX model, 844 MiB); PyTorch MPS gives no win; ORT has no MPS EP and its CoreML EP is 1.4–3× slower for embeddings, 28–56× for the reranker, and fails on two of four models. Training: MLX on the GPU.

### O.6 Retrieval, learning, deletion, corroboration (R-IMPL-5…R-IMPL-8)

- Evaluation: 500-query set (160 fuzzy / 90 lexical / 250 semantic), 4 × 40 frozen zero-flip sets, calibration on 6,000 judged pairs with binary labels; Platt below ~2,000 pairs, isotonic above.
- Learning: ship the signals and four stores; the bandit ranker stays a research switch (Thompson 635 offers cold / 60 warm, 2,071 if the prior is inverted; UCB1 never recovers in 3,000 offers).
- Deletion: the six-primitive procedure over the 17-node artifact graph; only `VACUUM` plus close gave zero hits — `DELETE`, FTS5 `secure-delete` and `optimize` do not.
- Corroboration: origin-bound rule, k = 2 of 3 independent principals, capped pool, `provisional` tier, taint (k = 2 over a 12-principal pool fails 34.1 % at 10 % compromise).

### O.7 Write gate and platform (R-IMPL-10, R-IMPL-11, P4, P5)

- APFS: write 4.95 ms p50 / 7.99 ms p99; `F_BARRIERFSYNC` 432 µs vs `F_FULLFSYNC` 3,805 µs.
- Linux: fsync 4 KiB 1.338/2.346 ms ext4 vs 0.160/0.705 ms xfs; the §24.5 commit 3.136/4.230 ext4, 0.830/1.795 xfs, 2.746/9.073 NFS (NFS directory fsync is a no-op). `FICLONE`: ext4 **EOPNOTSUPP**, xfs rc 0. `RWF_ATOMIC`: **EOPNOTSUPP** (atomic_write_max_bytes = 0 on loop/virtio). NFS `flock` returns `EAGAIN` on contention like a local lock; the errno trigger never fires. `dm-flakey`: `error_writes` → EIO, journal abort, read-only remount; `drop_writes` → all steps return 0 but the **old bytes survive** a hard stop. Process crash: 0 partial in 1,600 SIGKILLs; leaked temps = pre-rename kills only.
- Peers: `SO_PEERCRED` on a socketpair reports the **creator's** pid, and an unconnected socket returns rc 0 with pid 0 / uid −1; `SO_PEERPIDFD` needs Linux ≥ 6.5 (works on 6.8/6.18/7.0; **musl 1.2.6 headers lack the constant**; after peer exit, a fresh `getsockopt` errors on 6.8 and succeeds on 6.18/7.0). `LOCAL_PEERTOKEN` is not a connect-time attestation.
- Watch: kqueue on a directory gives no event for in-place content writes or `utimes`; inotify gives `IN_MODIFY` on append and same-size pwrite (3–5 µs); inotify overflow reports `wd = −1`; a file watch across an atomic replace dies after `IN_IGNORED`/`NOTE_DELETE`.
- `statvfs(3)` does not exist on macOS (use `statfs`); Ubuntu 26.04 ships uutils `stat` (rejects `-s`); cgroup v2 user delegation on Ubuntu 26.04, operator delegation on Alpine (no user manager).

### O.8 Corpus, cards, licence (R-IMPL-12, R-IMPL-13, R-IMPL-14)

The card-grounding and TUI-relay corpora are built and frozen (`2-R12`, `2-R13`; the relay corpus is the 80-sample set this edition's card seed rules draw on). Licence: **59.0 % of derivative links drop the parent licence**; Hugging Face licence tags are not a trust root; release manifests carry `licence.id`, `derived_from`, `licence_text_sha256`, an Ed25519 minisign signature, per-file `sha256`, and optional Cosign/SLSA attestations.

### O.9 LoRA on-device (R-IMPL-9, P6)

n = 200 at the frozen IntentFrame set: base 21/200 (10.5 %) → adapted **180/200 (90.0 %)** exact; McNemar 0/159 (p < 1e-47); bootstrap delta CI 74–85 pp; every field non-decreasing (the n = 30 "scope regression" was a small-sample artefact); 30.5 min and 28.89 MB adapter. GGUF round-trip **works** on unmerged-name published bases (176/200 = 88 % via `llama-server --lora`), fails on a merged-name base with `attn_gate.weight does not exist in base model` (#33843 open, PR #33869). D144 applies.

### O.10 Errata in v2.6 corrected here

1. "Grammar-constrained decoding costs no measurable per token" — withdrawn; see NFR71 and §30.5.
2. "The embedder costs 0.22 GB and the reranker 0.60 GB" (Annex I.6) — the measured peaks are 0.46 GB (small int8) / 1.49 GB (EmbeddingGemma-2) and **1.70 GB**; 250k-vocab tokenizers cost 0.35–0.38 GB.
3. "`max` 4–5 GB" holds only for the 2B composition with a small embedder or the 4B with the reranker off.
4. "ext4 supports reflink clones" — it does not; "`RWF_ATOMIC` is available on 4.12+" — not on any device tested.
5. "`flock` returns `ENOLCK`/`EOPNOTSUPP` on NFS" — it returns `EAGAIN` and behaves like a local lock; refuse by mount type.
6. "`LOCAL_PEERTOKEN` attests the peer at connect" — it does not; pin the peer record at `accept(2)`.
7. "a kqueue directory watch sees content writes" — it does not; and `statvfs(3)` does not exist on macOS.
8. "§9.13" (cross-reference in the watcher text) does not exist in the document — renumbered to §9.3 in this edition.

### O.11 What remains unmeasured

x86_64 hardware (Rosetta is present but its numbers are not representative), power-loss durability (process crash only), semantic adequacy of the bounded frame on real traffic, the retrieval/few-shot comparator for the adapter, counterfactual replay, the bounded Contract grammar census at n > 15, embedding inversion on our own codes, and the embedding-quality question (RSS only was measured).

---

## Annex P — Round 17 directive record (the program surface)

**What the directive asked.** Specify, across the document, the standing assumption that a host
exposes a **program surface** — every program, where it came from, what documentation it carries,
what it does, how it is used, what its arguments are and of what kind — and that the engine
accounts for all of it: discovery, acquisition, scanning, indexing, filing, cataloguing,
describing, annotating, populating values and uses, for system programs and user-installed ones,
on macOS and on Linux; with **all** the documentation that can be found (not only `--help`), the
configuration options and parameters (defaults included), the commands and subcommands, and the
per-OS datasets that follow, so that the local models can be measured on that task.

### P.1 What this edition adds

- **§32** — the chapter: the surface assumption and its three classes (§32.1), origin and
  provenance (§32.2), the documentation forms and the help-form space (§32.3), the `ProgramSpec`
  record (§32.4), the argument model (§32.5), subcommands (§32.6), the harvest pipeline (§32.7),
  the per-OS datasets and the model ladder (§32.8), safety and trust (§32.9), the Rust blueprint
  (§32.10).
- **In-place**: §7.5 `bin` domain gains `bin.<name>.spec.*`; §13 names the program surface as a
  third source beside the file-type universe and the package catalogues; §30.9 gains role 6
  (documentation → program spec).
- **Ids**: D147–D152, R253–R263, NFR74–NFR78 (below).

### P.2 Decisions

| Id | Decision |
|---|---|
| **D147** | The program surface is a first-class part of the graph: every program in the standard directories and package prefixes is a `bin.<name>` node with a `ProgramSpec`; the surface is enumerated per host, not fetched on demand. |
| **D148** | Documentation means **all** forms found: man pages (all sections), info, `/usr/share/doc`, `/usr/share/help`, completion definitions, package metadata, `whatis`/`apropos`, language-tool docs, and every help form (`--help`, `-h`, `-help`, `-?`, `--usage`, `-H`, `help`, `h`, `?`, `usage`, `help <subcommand>`, `--manual`). A form counts by its result (output shape, exit status), not by the flag. |
| **D149** | Deterministic parse first (mdoc macros, `mandoc -T tree`, completion specs, usage line); the local LLM extracts only prose fields and the residue; every name it returns is validated against the source text; values never come from the model. |
| **D150** | The harvest is a one-off, resumable, background job per host; per-OS/arch datasets (macOS arm64; Debian/Ubuntu; Fedora/RHEL; Arch or Alpine) are the baseline that **measures** which local model (0.8B/2B/4B) is adequate; the model choice is a recorded per-host decision. |
| **D151** | Origin is attributed with evidence and a confidence (`receipt | database | manifest | inferred`); an unknown origin is recorded as inferred, never invented. |
| **D152** | Harvest safety: static documentation first; help probing only under timeout, closed stdin, minimal environment, scratch cwd and a sandbox; a deny list of destructive programs is never invoked; documentation is untrusted input against prompt injection. |

### P.3 Requirements

| Id | Requirement |
|---|---|
| **R253** | Enumerate the surface: the OS standard directories plus package prefixes, deduplicated by `(dev, ino)`, classified by kind (Mach-O, ELF, script, shim, multi-call), with resolved path and symlink chain (§32.1). |
| **R254** | Attribute origin, version, date and source for every program from the owning database or receipt, with a confidence; record "inferred" where no database knows the file (§32.2). |
| **R255** | Collect documentation from every form available (§32.3), record each source with path, hash and retrieval time, and record `documentation: none` with the `system-internal` flag where no form exists. |
| **R256** | Hold a `ProgramSpec` per program with the field groups of §32.4, each field carrying `source` and `confidence`. |
| **R257** | Model arguments with arity (`nullary | 1 | n`), the kind taxonomy of §32.5, acceptance, default, repeatability and effect. |
| **R258** | Discover and record subcommand trees to a bounded depth, with each subcommand's own `ProgramSpec`; `unknown` rather than a guess when the list is not obtainable. |
| **R259** | Run the harvest as one resumable background job: enumerate → attribute → collect → parse → extract → consolidate, with progress and cost recorded (`harvest.*`). |
| **R260** | Produce per-OS/arch dataset snapshots (image digest, package versions, corpus, extracted specs) as the baseline for model measurement (§32.8). |
| **R261** | Measure candidate local models (0.8B/2B/4B and larger) on the dataset — wall-clock, schema validity, field completeness, factual accuracy against the source — and record the chosen model per host. |
| **R262** | Validate every LLM-extracted name against the source text; drop what does not appear; never take a value from the model. |
| **R263** | Refresh incrementally: re-harvest a program when its version or its documentation hash changes; keep the previous spec with its timestamp. |
| **NFR74** | The full-surface harvest fits a one-off background budget on the host (order of hours at 0.8B on an M1; the arithmetic is in §32.8 and `2-R23`), is pausable and resumable, and never blocks interactive use. |
| **NFR75** | Help-form detection is exit-status aware: a usage error on stderr is not help. |
| **NFR76** | The no-LLM path (deterministic parse of man pages, completions and usage lines) yields a usable partial spec; the LLM only raises coverage. |
| **NFR77** | The harvested record for one program stays within a small cell budget (a few KB); the whole surface is a fraction of the graph's index. |
| **NFR78** | No harvest step needs the network: the surface and its documentation are local; dataset harvesting in containers is a build-time activity. |

### P.4 The research record

`docs/3-implementation/21-codex-engine-program-surface-research.md` is the roadmap; the ten item
reports are `2-research/2-R15`…`2-R24` (agenda `R-PROG-1`…`R-PROG-10`); the consolidated report is
`2-research/2-11-program-surface-research-report.md`; the pilot census is
`2-research/data/program-surface/PROG-pilot-macos27.md`. The findings are folded into §32 as they
land; any verdict that contradicts a clause of §32 is recorded here in a later pass.

### P.5 What the reports changed in §32 (2026-12-23)

The ten reports (`2-R15`…`2-R24`) landed after the edition was cut; §32.11 records their measured
numbers and the clauses corrected in place (man coverage 80.5 %; `mandoc -T utf8` overstrike;
help classification by shape and stream; macOS receipts 0/1,269; arity `0..1` and the invocation
block; subcommand depth 3; dataset snapshots must install the doc packages; licensing
`redistribute: false`; `sandbox-exec` deprecated, container is the boundary; model floor 2B for
option typing). Consolidated report: `docs/2-research/2-11-program-surface-research-report.md`.

---

## Annex Q — Round 18: model floor, caps, and the no-exclusion rule (v3.2)

**D153.** The model ladder is **2B standard minimum, 0.8B light tier, 4B thorough tier**. 0.8B is
kept provisionally as `light` (summary-only, no option/subcommand typing); its future is decided
**the round has reported** (2-R26, 150 docs): at the `role+task` preamble 2B is 100 % valid, 0 % truncated, 84.9 % long-option recall, 99.4 % dash retention, 10.2 % invented; 0.8B 50.6 % / 83.6 % dash → unusable; 4B 83.0 % recall, 5.2 % invented at 3.15 GB. 2B stays the standard, 0.8B the light tier (D159). *(2-R25: 0.8B 41.4 % long-option recall, 38.3 % truncated; 2B 81.2 % / 1.7 %; 4B 96.6 % / 3.3 % but 26.4 % invented.)*

**D154.** **Caps are derived, not guessed.** `max_tokens` for an extraction is the grammar's
worst-case length for the bounded schema (items × per-item bound); the context window is sized to
the document window plus the preamble plus that worst case; when a capture truncates, the cap is
doubled and the document re-run, and the truncation is logged with the final cap. No fixed 700 or
600-token cap remains in the spec.

**D155.** **No exclusion from documentation capture.** Deny-listed programs are documented and
probed inside a sandbox; non-runnable programs keep their record and docs; the only exclusions are
scope exclusions (GUI bundles, user-installed prefixes, dev-oriented programs) and they are
recorded per snapshot.

**D156.** **NixOS frame** is a full `environment.systemPackages`-sized profile (the module
`environment.corePackages` + `environment.defaultPackages` + the network-interfaces core set +
the NixOS ISO tools: systemd suite, nixos-* tools, w3m, parted, vim, jq …), not the 174-package
image default. The super-slim default (481 programs) is kept as the `nixos-minimal` reference.

**D157.** **Preamble is a variable, not a constant.** The 2B prompt carries a preamble in one of
four levels — `none`, `role`, `role+task`, `role+task+system` — and the level is an ablation
dimension, reported (§32.8; Annex Q measurement: see `2-R26`).

**D158.** The evaluation set for the 150-program round is stratified by family and doc kind
(man / help / subcommand help), sampled with a fixed seed, and published as
`EVAL-set-150.jsonl`; no artificial token caps.

**NFR79.** A truncation rate above zero on the final evaluation is a defect to fix, not an
accepted cost: raise the cap, re-run, record.

---

## Annex R — Round 19: the 150-program measurement (v3.3)

Source: `docs/2-research/2-R26-program-surface-150-eval.md` (evaluation) and
`docs/2-research/2-R27-llm-2b-characterisation.md` (2B). Set: `EVAL-set-150.jsonl` (50 man / 50
help / 50 subcommand help, 9 families, seed 20261224, decoded-text snapshot pinned).

**D159 — the standard preamble is P2 (`role+task`).** Measured on 2B, 150 docs:

| Level | valid % | trunc % | recall long % | dash % | invented % | median s |
|---|---|---|---|---|---|---|
| P0 none | 98.7 | 1.3 | 48.5 | 97.3 | 22.9 | 8.91 |
| P1 role | 90.0 | 10.0 | 39.3 | 96.0 | 23.5 | 10.48 |
| **P2 role+task** | **100.0** | **0.0** | **84.9** | **99.4** | **10.2** | **8.14** |
| P3 role+task+system | 100.0 | 0.0 | 85.3 | 99.7 | 16.9 | 7.42 |

The task description is the whole effect (P2−P0 = +36.4 long recall, −12.7 invented). A role
sentence *alone* is worse than nothing (P1: −8.7 valid, −9.2 recall). The system-context sentence
adds +0.5 recall and +6.7 invented → **ship P2, drop P3**. Cross-model at P2 (matched 50 docs):
0.8B 50.6 % recall / 83.6 % dash; 2B 80.4 % / 99.9 % / 17.7 % invented / 9.95 s; 4B 83.0 % / 100 % /
5.2 % invented / 18.2 s (3.15 GB RSS).

**D160 — grammar/schema changes, by measured gain over cost** (20 hard docs, 2B, P2):
closed-world name gate → invented 0.0 % at −0.1 recall, 0 ms (adopt, always); enum-constrained
names → 0.1 % invented but −4.7 recall (do not adopt; the gate is cheaper); name-first two-pass →
−12.3 recall, 2.6× latency (reject); `kind` enum field → +53 % latency, −6.3 recall (reject);
tighter caps → −16.5 recall (reject); chunking long docs → 47.9 → 86.1 recall on the 9 long docs
at 4.3× latency (adopt for docs over the window). A whitespace loop (`\s*` unbounded) is the one
grammar-side runaway: bound whitespace to ≤ 8 in the GBNF (≤ 4 empties lists).

**D161 — 2B host requirements** (M1 16 GB, llama.cpp 1.2.0, Q4_K_M, ctx 8192, `-ngl 99`): RSS
1.67 GB; ~500 prompt tok/s and ~31 gen tok/s; TTFT 5.4 s at a 12k-char document (2,758 tokens);
4 threads best; 4-slot batching gives +18 % aggregate for 3.4× latency (only for batches);
greedy output byte-identical across runs; failures are loops (duplicate fill, whitespace
runaway), not malformed JSON.

**D162 — the NixOS frame is `nixos-system`** (89 attrs: frame 37 + system 47 + docs 5) →
**838 programs**, 726 with man, 799 with help; the 481-program image default is kept as
`nixos-minimal` for reference. Residual vs a booted ISO ≈ 10–25 names (wrappers, 4 module-generated
`nixos-*` scripts, NetworkManager/polkit). Note: `nix-env` needs an 8 GiB container (4 GiB OOM-killed).

**D163 — the deny list governs the unsandboxed sweep only.** A sandboxed pass (macOS `seatbelt`
with `deny file-write*` + `deny network*`, canary-gated) is the one place deny-listed programs may
be invoked: 107 denied → 1,070 probes, 89 ran, 72 help-like, 7 refused (setuid), 11 SIGKILLed,
19 timeouts, 0 sandbox-unavailable. The gate exemption is `/dev/null` only.

**D164 — macOS documentation coverage after the sandbox pass:** denied 96/107 with man, 100/107
documented; killed-at-exec 210/302 with man; no-documentation union (denied + killed) 99 of 1,570;
whole-snapshot no-doc 194 (99 non-runnable + 95 probed with no output). Nothing is dropped: the
record states `help: denied` or `no output` and keeps the docs.

**NFR80.** The extraction pipeline adopts: P2 preamble, the closed-world gate, bounded whitespace
in the GBNF, and chunking above the window — no other grammar change without a measured gain.

**D165 — 0.8B is dropped entirely** (owner, 2026-12-23, round 20). No `light` tier: the standard
extractor is 2B with P2, the `thorough` tier 4B with the gate; a host that cannot run 2B does not
run the extraction. (§32.8 ladder amended; the light-tier sentence in §32.8/D153 is superseded.)

**D166 — NixOS is `nixos-system` only.** The 481-program minimal profile is discarded; the frame
is the 838-program `systemPackages`-sized profile (89 attrs).

**D167 — the binary string probe is adopted** as a *completeness cross-check*: `strings` over the
binary for option-like tokens is reported as `undocumented_candidates` with its own confidence,
never as a fact and never as a card option unless a document confirms it; its yield and false-
positive rate are measured before it contributes to coverage.

**NFR81.** Work is sequential: one deep dive at a time, no parallel heavy jobs (one GPU tenant, own
the CPU).


**D168 — atomic records, derived grouping.** `options[]` stays one record per documented spelling-group (`forms[]` with per-form attachment and literal values); a form such as `--sort=general-numeric` is a form of the `-g` option, not an option of its own. Equivalence between options is a derived edge (`equivalent_to`), recomputable without touching records.

**D169 — per-snapshot card, class overlay.** The per-snapshot card is authoritative; the class overlay is derived, never stored over the card. A behaviour in class `gnu` is not evidence for class `bsd`; an operation may resolve on 2, 3 or 4 of the classes, and the missing ones are errors.

**D170 — resolution is host-transparent.** A logical call names a behaviour (`resolve(name="sort", label="general-numeric-sort")`); the resolver binds it per installed host to that host's card and renders the host's spelling, attachment and value form; where the host lacks the behaviour the resolution is an explicit host-specific error, never a silent substitution. The canonical overlay is the vocabulary (behaviour id, label); the per-host card is the binding (§24 §5).

**D171 — the ultra-light tier is reopened, conditionally** (owner, 2026-12-24, round 20). A
1.2–1.7B model may be adopted as the `light` tier **only if it is on par with the 2B standard**
on the 150-doc harness (recall, dash retention, invented after the gate, schema-valid) and no
slower than the 2B per doc; otherwise there is no light tier (D165 stands for 0.8B, which stays
dropped). Candidate screening is part of the model screen, not a separate track. **Closed in v3.6**
(D191, §T.5): no candidate reached the bar — LFM2.5-1.2B misses by −17.8 / −23.9 pp recall,
Qwen3-1.7B fails outright. No light tier.

**D187 — Alpine is not a baseline family; containers are an extension** (owner, 2026-12-24, round 21;
renumbered from D172 — the language round uses D172–D186). The baseline family
set is the eight host families (macOS, Ubuntu, Debian, Fedora, openSUSE, Arch, Gentoo, NixOS).
Alpine — a BusyBox-applet container distro with a 329-program surface and no per-applet man pages —
is reclassified as a **container-extension target**: a command chain resolved for a container runs
there when it adheres to the expected characteristics, limitations and exceptions included. Its
snapshot is kept under `data/container-extension/alpine-3.24-…`. Cross-platform breadth at the
unified layer is expected; **depth of reach varies by host and is defined by what can be captured
repeatably** — that is the capability the dataset unlocks.

---

## Annex T — Rounds 18–22: engine, knobs, ladder, extraction, graph, runtime (v3.6)

*Source: the extraction pipeline `3-implementation/23-program-card-expression-protocol.md`
and the graph protocol `3-implementation/24-program-graph-protocol.md`; the reports
`2-research/2-R25`…`2-R38`; evidence under `2-research/data/program-surface/` (`CENSUS-*`,
`CONSENSUS-*`, `DESC-*`, `CONF-*`, `ADAPT-*`, `ENGINE-*`, `KNOB-*`, `SCREEN-*`, `RUNTIME-*`,
`RTADAPT-*`) and the probes `probes/engine-matrix/`, `probes/graph/`, `probes/runtime/`,
`probes/runtime-adapter/`. This annex records what the fold changed and the measured numbers
behind it; the clauses are in §30.5, §30.7, §32.7–§32.9 and §32.11.*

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

### T.2 Amendments in this edition

| Where | Amendment |
|---|---|
| Header | Edition 3.6 line, Version 3.6, Date, Derived from; Contents and the annexes opener gain Annexes Q–T (Q–S were absent from both) |
| §30.5 | v3.6 block: the pinned engine pair, LLGuidance as the grammar engine, measured gates, the rejections |
| §30.7 | v3.6 block: the measured runtime profile, the mandatory prefix/KV state reuse, the rejected knobs |
| §32.7 | v3.6 block: protocol `23` — fields, stages 0–6, gates G1–G8 |
| §32.8 | dataset bullets → eight host families + Alpine as a container extension (D187); the ladder closed (D191) |
| §32.9 | evidence order, consensus annotation-only, the strings probe and its restriction, gate logging |
| §32.11 | measured-by rounds-18–22 summary with the Annex T pointers |
| Annex B | R296–R312 appended after R295 |
| Annex E | D189–D196 appended after D186 |
| Annex F | Q100–Q102 appended after Q99 |
| Annex Q/R | D188 marked superseded in part (D189, D190); D171 marked closed (D191) |

### T.3 The engine decision (`2-R33`)

**Pin `llama-cpp-2 =0.1.161` (`common`, `metal`, `llguidance`) + `llguidance 1.11.0` /
`toktrie 1.11.0`.** The crate's own sampler (`LlamaSampler::llguidance_tok_env`,
`From<llguidance::Matcher>`) queries the LLGuidance token mask per step in-process; the grammar
asset is the JSON Schema, compiled per turn. Measured on 2B Q4_K_M, Metal:

| Criterion | Measured | Result |
|---|---|---|
| `maxLength: 7000` | accepts 7,000 chars, rejects 7,001 and 7,500; streaming masks at exactly 7,000 | pass |
| `pattern` (`^--[a-z][a-z0-9-]+$`) | 15/15 accept/reject cases | pass |
| enums / numeric bounds / `maxItems` | 4/4 / 7/7 / 4/4 | pass |
| compile per turn | **0.27 ms** median (642 B fixed card); **0.68 ms** (7,180 B 50-card host schema, 50 programs / 522 options) vs GBNF 5.4–8.1 ms (600 rules); first mask 9–28 µs | pass |
| sampler tax | **+0.7–1.3 ms/token** over plain greedy; GBNF in the same crate build **+20.1 / +20.3 ms/token** | pass |
| tokenizer wiring | 0 byte mismatches over **248,320** tokens; 5/5 EOG ids; 58/58 tricky Unicode strings | pass |
| quality parity (40 docs) | **40/40 byte-identical** to GBNF; 39/40 to the incumbent server run; 100 % valid, 0 % truncated, 83.5 / 95.1 % recall, 99.9 % dash, median 7.19 s (GBNF 10.90 s, server 7.59 s) | pass |
| binary / build | **+3.23 MiB** (13.30 vs 10.07 MiB, same crate); +8.6 s build; cold load 0.43–0.46 s | recorded |
| one-time factory | `tok_env` 115–126 ms + `ParserFactory` 431 ms per model, built once or lazily | recorded |
| contradictory schema | `minLength 10` / `maxLength 2` **compiles** — schema sanity is a manifest-time rule | noted |

Rejections, with reasons: **`mistral.rs` 0.8.1** — its GGUF architecture enum has no `qwen35`
(and `quantized_qwen3` bails on any other arch), the pinned crate's Metal build fails on this host
(missing Metal Toolchain) and the CPU build fails to resolve (`toktrie_hf_tokenizers` 1.11.0
against `tokenizers` 0.21.4); crates.io lags the repo; **`candle`** (a tensor framework — we would
own tokenizer, KV cache, sampler and serving); **`mlx-rs`/MLX** (Apple-only, Python runtime, not
embeddable); **`ort`** (embeddings and rerank only, no decoder path); **`outlines-core` 0.2.14**
(recorded fallback, unused — the tokenizer gate passed). `llama-cpp-4` stays the escape hatch.

### T.4 Engine knobs (`2-R37`)

Broad build: **`sampler` is an empty feature** in the crate (`sampler = []`, no `cfg` — 208 B of
difference are the probe's own build string); **`openmp` is inert on macOS** (cmake sets
`GGML_OPENMP=ON`, `FindOpenMP` fails under AppleClang, `GGML_OPENMP_ENABLED=OFF`, no `libomp`,
binary byte-identical in size, CPU run 147 vs 158 tok/s); **`dynamic-backends` does not build**
(the sys crate hard-links shared libs into a `deps/` directory that does not exist, and with it
pre-created the install step dies in `install_name_tool: no LC_RPATH load command`).

Profile (D190): features `common, metal, llguidance` (+`openmp` on Linux only); `n_ctx` 8192
extraction / 4096 runtime (−47 MiB, flat latency); 4 threads (CPU-only 157.7 tok/s; 2 −38 %, 8
−4.5 %; Metal is GPU-bound and indifferent); `n_batch` 4096, default `n_ubatch` (batch 128–1024
flat, `ubatch 4096` +5.6 % / +162 MiB); flash attention `auto` (== `on`; `off` 20/20 docs
identical, +2.4 % slower); KV `f16` (`q8_0` 17/20 docs, invented 13.7 vs 13.5 %, −43 MiB; `q4_0`
**2/20 docs identical, invented 31.0 % vs 13.5 %** → rejected); mmap on (off: load 696 vs 345 ms,
RSS +815 MiB); mlock off (+23 % load, no RSS gain); `-ngl 99`; one `LlamaContext` per process,
reused (context creation 56–73 ms).

| Path | Per-turn prefill | Turn total | Output = cold |
|---|---:|---:|---|
| cold (prefix + suffix decoded every turn) | 4.28 s (synced; 75 % prefill / 25 % generation) | **5.68 s** | 6/6 |
| `kv_cache_seq_rm(0, n_prefix)` | fails: `Couldn't remove partial sequence` on the hybrid — also with `n_rs_seq = 4` | — | — |
| `state_seq_get` → `state_seq_set` (one long-lived context) | **0.09 s** (4.7 ms restore + 88.7 ms suffix) | **1.51 s (−73 %)** | **6/6** |
| `state_seq_save_file` / `load_file` (43.8 MB; save 0.88 s, load 5.6 ms) | 0.09 s | 1.31 s | 6/6 |

The state is 43.8 MB for a 1,915-token prefix (KV f16 + the hybrid recurrent state), ≈ 23 KB per
prompt token. **Reuse is mandatory on the runtime path** (NFR82); the restore is exact, not
approximate. Erratum: 2-R35's "prefill 60 % of the turn" is the unsynchronised Metal split — the
synced split is 75 % prefill / 25 % generation.

### T.5 The model ladder is closed (`2-R36`)

14 candidates verified against Hugging Face, `config.json` and licences; 12 loaded in both engines
and were measured on the same 150-doc harness (matched 50 for all, 100 for 2B and LFM2.5-1.2B, 12
for Qwen3-1.7B, 6 for Nemotron — the last two loop to the cap). **Two dropped on facts**: the
Nanbeige4.3-3B is 4.17 B parameters (over the 4B ceiling; it loads) and the K2-Horizon-3.7B
`k2-horizon` architecture does not load in the pinned crate (and is 5.06 B). Licence is a column,
not a filter: qwen-research, lfm1.0 and the NVIDIA open model licence are measured with the
obligation recorded.

| Model (matched 50) | recall all / long % | invented % | median s | RSS MB |
|---|---:|---:|---:|---:|
| **Qwen3.5-2B** (standard) | **80.4 / 87.0** | 17.8 | 9.94 | 1,642 |
| **Qwen3.5-4B** (thorough) | **83.0 / 88.7** | 5.2 | 21.70 | 3,212 |
| Qwen2.5-Coder-3B | 75.7 / 75.9 | 22.6 | 11.16 | 2,492 |
| Qwen3-4B-Instruct-2507 | 75.5 / 77.3 | 3.1 | 12.32 | 3,730 |
| Ministral-3-3B | 74.5 / 77.3 | 8.3 | 11.93 | 3,078 |
| SmolLM3-3B | 71.1 / 73.7 | 1.0 | 8.59 | 2,603 |
| granite-4.0-h-micro | 70.5 / 74.3 | 8.8 | 18.23 | 2,163 |
| Phi-4-mini | 68.7 / 77.5 | 2.8 | 12.61 | 3,622 |
| LFM2.5-1.2B | 58.6 / 54.7 | 12.1 | 4.75 | 943 |
| granite-4.2-3b | 30.1 / 39.5 | 6.7 | 9.73 | 2,947 |

**Nothing reaches the 2B**; the 4B is the only model above it (+2.6 / +1.7 pp at the matched 50)
for **2.2× the latency and 3.2 GB RSS**. **D171 closed** on 100 docs: LFM2.5-1.2B is valid 100 %,
dash 99.3 %, invented-after-gate 0 and 2.0× faster (4.65 vs 9.28 s, 943 MB) but recall
**58.5 / 57.0 against 76.3 / 80.9 — −17.8 / −23.9 pp**; Qwen3-1.7B is valid 33.3 %, truncates
66.7 % at the cap, returns placeholders only (0 % recall) and takes 111 s/doc. The closed-world
gate still does the work: post-gate invented names are **0.0 % for every model** at ≤ 0.3 points
of recall. A future 1.2–1.7B candidate must reach valid 100 %, dash ≥ 99.3 %, invented-after-gate
0, recall ≥ 76 / 81 and ≤ 9.3 s median.

### T.6 The extraction pipeline (protocol `23`; `2-R25`–`2-R31`)

**The card is a derivation DAG, not a document.** Thirteen fields — `program`, `synopsis`,
`description`, `description_synth`, `usage`, `inputs`, `outputs`, `options[]`, `positionals[]`,
`outcome`, `references[]`, `coverage`, `disagreements[]`, plus `undocumented_candidates[]` — each
an envelope `{value, provenance}`; list items carry their own provenance; `record_id` = sha256 of
`{field, depends_on, parser/mapping/model versions, value}`; `provenance.jsonl` is the append-only
audit trail and resume point; the schema is additive within `1.x`. A mapping version change
re-derives only the records that depend on it.

Stages **0–6**: 0 discovery/meta (missing meta → quarantined and logged) → 1 doc bundle (every
source hashed, spans aligned to the frozen file) → 2 deterministic parsers (mdoc tree, help
grammar, completions, SYNOPSIS, whatis/package) → 3 model pass on residue only → 4 merge and
adjudicate (both values kept in `disagreements[]`) → 5 gates **G1** name in the decoded full
document, **G2** dash retained, **G3** label kebab-case and unique, **G4** kind in the enum, **G5**
no invented subcommand, **G6** required fields present, **G7** provenance complete, **G8** the
description contract → 6 graph materialisation, idempotent by `record_id`.

Model configuration (from Annex R, unchanged): P2 `role+task`, bounded whitespace ≤ 8, the
closed-world gate over the decoded roff-unescaped **full** document (10.2 % → 0.0 % invented at
−0.1 recall, 0 ms), chunking at 12,000 chars into 6,000-char chunks (47.9 → 86.1 recall on the 9
long docs, 4.3× latency), fill flag, truncation double-cap once. Option names are never
model-only; values never come from the model.

| Area | Measured |
|---|---|
| Confidence (`2-R31`) | `{score, bucket, basis[], calibration, profile}`; Brier **0.159** evidence-profile lookup vs 0.172 corrected ordinal / **0.201** naive source-count ordinal; macOS weights fail on Linux (0.270 vs 0.250) → per platform and field class; bucket read from the score |
| Description (`2-R30`) | literal floor median **27 words**, 0/50 in band; **expanded extractive** 89.2 % option coverage, 100 % span-exact, 11/50 in band, 39/50 hold < 400 words of eligible text; 2B synth 50/50 valid, median 276 words, 35 % option coverage, **8.3 %** of sentences at ≥ 0.8 support → the support gate keeps 10/50 docs; extract+compress dropped (10/32 loops) |
| Consensus (`2-R29`) | 1,014 shared names (≥ 3 families); 20.6 % are different implementations; consensus adoption is right **2.2 %** (52/2,333) vs 75.6 % self-documented → annotation only |
| Completions (`2-R28`) | 1,583 files / 1,422 programs / **23,613 names** (17,830 long) / **8,550 descriptions** / 5,125 arities; 5,942 names beyond the docs (+17.3 %); macOS completions are GNU-variant (8.0 % binary match) |
| mandoc (`2-R28`) | **44,791 pages**, 0 parse failures; 117,794 option-like tokens, only **34 %** inside OPTIONS (13.7 % of macOS pages have one) — read the tree, not the heading |
| Strings probe (`2-R28`) | 4,817 (program, token) pairs, **64.1 % documented**; 90 % true on a 30-item review; Linux multicall 11 % / 45 % / 5 % own-doc → family-unknown tokens only, never a card option |
| Label vocabulary (`2-R35`) | 1,630 of 4,900 options (33 %) are `short-<letter>`; 2,964 of 7,032 (operation, host) pairs unresolved (42 %); **665 proposals** (653 unanimous, 12 conflicts) → +674 real pairs (+22 %), eval answerability **76.1 % → 91.5 %** |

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

### T.8 The runtime contract (`2-R35`)

71 authored intents over 3 hosts (63 single-turn + 8 multi-turn), ground truth derived from the
graph: 54 answerable, 13 unavailable (11 `short-<letter>` gaps, 2 real implementation
differences), 4 refuse. Prompt: P2-style preamble + host/session permission summary + candidate
cards + optional last-3-turn history, median 1,959 tokens.

| Metric | per-turn grammar | unconstrained JSON | Δ |
|---|---:|---:|---:|
| slot accuracy | **72.2 %** | 55.6 % | +16.6 pp |
| end-to-end, all 71 | **53.5 %** (38) | 40.8 % (29) | +12.7 pp |
| end-to-end, 54 answerable | **70.4 %** (38) | 53.7 % (29) | +16.7 pp |
| value cases | 11/13 | 3/13 | — |
| program / operation accuracy | 83.3 / 77.8 % | 83.3 / 75.9 % | — |
| false-ok on unavailable/refuse (17) | **94.1 %** | 94.1 % | 0 |
| grammar-illegal operations | **0** | 1 | — |

By-construction checks: 13/13 unavailable labels rejected, 17/17 error-branch acceptances, 53/53
gold accepted when the candidate set holds the program, 0/9 when retrieval missed it (the grammar
is exactly as complete as the candidate set). Cost: retrieval 3.8 ms, compile 12.2 ms (64 branches,
26.7 KB), prefill 3,222 ms, generation 1,827 ms, turn 5,322 ms (with state reuse the prefill drops
to ~0.09 s, T.4). Property order is a grammar decision (declare `args` in fill order).

Failures: **retrieval** 87 % program hit at k=5 (the misses never name the program: `cat`, `grep`,
`tar`); **the 2B never refuses** (0/4 ambiguous, 16/17 unavailable/refuse answered with a call);
**gratuitous options** on simple intents (0/7); history N=0 → N=3 moves 4/8 → 5/8 in both modes
with **1 stale-copy** (gold prior turns only). The F1 label map blocks 11/71 (76.1 % → 91.5 %
with the short-label map).

### T.9 Adapters: both hooks closed (`2-R32`, `2-R38`)

| Adapter | Result | Verdict |
|---|---|---|
| **Extraction** (`E-adapter`, options field) | 78.7 / 82.5 % recall vs incumbent 80.7 / 89.6 % → **−2.0 / −7.1 pp**; invented 0.0 % both after the gate (15.1 vs 19.7 pre-gate); latency 0.40×; 11.23 MB f16 (5.61 M params, r 8); doc-kind holdout fails (man-only adapter returns `{"options":[]}` on 150/150) | **no-go** |
| **Runtime** (`H-runtime-adapter` / `H-neg`) | e2e answerable **46.3 % vs 70.4 % (−24.1 pp)**, all 36.6 vs 53.5 (−16.9 pp); operation 57.4 vs 77.8, slots 48.1 vs 72.2, program 79.6 vs 83.3; false-ok 94.1 both (error branch never emitted); latency 1.01× (0.44× with state reuse: 13 tokens vs 38) | **no-go** |

Both are template overfits: the extraction adapter learns the options-only instruction and a
degenerate empty list; the runtime adapter fixes the two failure modes its templates carried
(simple 0/7 → 5/7, one refusal) and breaks 19 of the 31 the baseline got right — validating at
34.8 → 67.4 % on its own data and falling 70.4 → 46.3 % on authored requests. `H-neg`: the
permission-boundary negatives were never learned (0.0 % error branch for both models). Cost: 2B
training on a 16 GB M1 is memory-bound to ~1,024-token sequences (runtime adapter: 2 Metal OOMs,
23.3 s/step, 2 h 3 min for 280 steps; extraction: ~24 s/step, 2.6 h for 400 steps). **Nothing is
shipped**; the prompt + per-turn grammar incumbent stands. Revisit conditions, all measured:
(i) train on paraphrased intents with non-literal slot values — label-naming templates are the
failure mode; (ii) train at the deployment prompt width (the window mismatch cannot be removed on
this host); (iii) choose checkpoints by task eval, not validation loss; and a larger host for the
trainer window.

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

### T.11 Errata in v3.5 corrected here

1. §30.5 said "optional LLGuidance or GBNF grammar" and "`mistral.rs` is evaluated as a fallback
   engine": the pair is pinned (D189), GBNF is a fallback only, and `mistral.rs` is rejected.
2. NFR71's "+2.3 ms/token" grammar tax was measured on Homebrew `llama-server` 1.2.0 and does not
   carry to the pinned crate build: GBNF there is +20 ms/token; LLGuidance is +0.7–1.3 ms/token.
3. §32.11's "JSON-schema `pattern` is not enforced by llama.cpp 1.2.0" is true of GBNF; LLGuidance
   enforces `pattern` 15/15 and `maxLength 7000`.
4. D188's broad build (`sampler`, `openmp`, `dynamic-backends`) is superseded: `sampler` is an
   empty feature, `openmp` is inert on macOS, `dynamic-backends` does not build (D189, D190).
5. §32.8's dataset list ("Arch or Alpine") is superseded: eight host families, Alpine a container
   extension (D187); nine snapshots, 9,506 program records.
6. 2-R35's "prefill 60 % of the turn" is the unsynchronised Metal split; synced it is 75 %, and
   with state reuse the prefill is 0.09 s of a 1.51 s turn.
7. The Contents list and annexes opener listed annexes to P only; Q, R and S are added, with T.
8. §32.4's field groups are the summary; the field-level record is the protocol-23 card (D192).
9. D187 and D188 were in v3.5 but absent from `requirements-register.md`; both rows are added
   with D189–D196. Both live in Annex R's body, not in the Annex E table, which is why Annex E
   runs D186 → D189.
