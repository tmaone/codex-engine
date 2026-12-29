# 2-R40 — Full deterministic card builder at corpus scale (`R-IMPL-40`)

| Field | Value |
|---|---|
| **Item** | Phase 1.2 — full card store: protocol 23 stages 0–2 and 4–6 for every program of the 8 host snapshots + Alpine |
| **Status** | complete — 9,502/9,502 cards valid; model residue measured on a 225-card sample; graph rebuilt at 9.5k cards; battery re-run (no regression on the 12 exact/resolver queries) |
| **Question** | What does the deterministic builder reach per field per family at corpus scale, what remains as model residue, and does the graph still answer its battery when it is built from the full card store? |
| **Basis** | `cards/build_cards.py` + `cards/cardlib.py` + `probes/graph/cardbuild.py` (protocol 23), schema `schemas/program-card.schema.json` v1.0, `data/cards` (9,502 cards), `Qwen3.5-2B-Q4_K_M.gguf` + llama-server 1.2.0 for the residue sample, F1 graph (`data/graph`, 476 cards) for the scale comparison |
| **Host** | macOS 27.3.1 arm64, Apple M1, 16 GB, 8 cores; Python 3.14.9; llama-server 1.2.0 (build 13368) `-ngl 99 -c 8192 -t 4 -np 1 --cache-type-k f16 --cache-type-v f16 --no-warmup` |
| **Artifacts** | `cards/build_cards.py`, `cards/cardlib.py`, `cards/model_residue.py`, `cards/check_cards.py`; `probes/graph/{graph,embed,build_graph,run_battery,compare_battery}.py`; data `docs/2-research/data/program-surface/CARDS-{stats,gates,residue,residue-rows,graph}.json` |
| **Feeds** | 2-R30 §8 (description gate), 2-R31 (confidence), 2-R39 (label map), protocol 23 §3.3/§4.6, F1/2-R39 graph numbers |

## 1. Verdict

**The deterministic builder covers the corpus: 9,502 cards for 9,502 programs across nine snapshots, all
9,502 schema-valid, zero quarantined, 337 s wall (mean 8.8 ms/card, median 5.2 ms).** Each card carries
the twelve required field records plus a `disagreements` record (13 per card; 125,167 provenance lines in
total) and 289 cards an optional `undocumented_candidates` record. Options are the strong field — 94,242
records, 9.9 per card — but 3,556 cards (37.4 %) have none, and the extractive description reaches the
400–1,000-word band on only **2,516 cards (26.5 %)**: median 139 words, 6,949 short of target. That
26.5 % is the model-residue surface; the sample in §5 measures what the 2B fills and at what cost:
**94.7 % valid JSON, 5.3 % truncated (every failure is a truncation), median 288 words, mean sentence
support 0.435, and 44 of 225 cards (19.6 %; 83 % of the 53 eligible) passing the 2-R30 §8.2 gate** — at
a measured mean 17.84 s/card, i.e. **47 h for all 9,503 cards** or 15 h for the 2,516 eligible ones, 2.2–2.6×
the 2-R30 planning figure.

**The graph scales and does not regress.** Built from the full store the graph holds 172,358 nodes and
382,115 edges (17,148 operations) against F1's 9,820 / 21,133 / 1,594 — a 17.5× node, 18.1× edge and
10.8× operation increase for a 20× card increase, i.e. sub-linear because documents, classes and hosts
deduplicate. All 12 exact/resolver queries answer the F1 hosts exactly as F1 did (per-host argv
fragments identical, result sets strict supersets), and two `see_also` stubs that F1 left unresolved now
resolve (`.so` stub following, protocol 23 §4.3). The 12 semantic queries are the one comparison that is
**not** like-for-like: the full store's index here is TF-IDF (bge-small over 122k units is ~45 min of CPU,
not run in this round), so its S-query answers are reported as a coverage signal only, not as a
regression.

## 2. Method

| Step | Command | Result |
|---|---|---|
| build | `python3 cards/build_cards.py --snapshots all --reuse-index` | 9,502 cards, 337.17 s; per-family log in `full_build.log` |
| cross-family index | `--index-only` (pass A) | 4,516 names, 1,680 with long options, 0 errors, 9 snapshots (complete; the killed mid-run log was a re-run of a finished artifact) |
| independent validation | `python3 cards/check_cards.py --json …/CARDS-stats.json` | schema re-validation + record-DAG + merged-view checks per card, 82 s |
| residue sample | `python3 cards/model_residue.py --mode sample --n 25 --seed 20261225` then `--mode synth --port 8092` | 225 cards (25/family), synth arm only |
| graph | `GRAPH_CARDS=data/cards GRAPH_DB=data/graph/cards-full.db python3 probes/graph/build_graph.py --cards data/cards --db data/graph/cards-full.db --embedder tfidf` | 45.6 s build + 21 s semantic, 2.3 GB db, 122,474 units |
| battery | `GRAPH_* python3 probes/graph/run_battery.py` then `probes/graph/compare_battery.py` | 24 queries, 15 s |

`cards/check_cards.py` is new: it validates every `card.json` against the schema (Draft 2020-12), checks
that all 13 required field records exist, that record ids are unique per card, that `program` is the DAG
root (depends only on `sources:*`) and every other record depends on the `program` record id, that the
merged view in `card.json` equals each field record's `value`, and that `provenance.jsonl` is well formed.

### 2.1 Build defects found and fixed in this round

| Defect | Fix |
|---|---|
| 135 of 225 sampled cards had no document text: provenance records man pages relative to the program dir (`man/man8/accessdb.8.gz`) but the sampler resolved them against the snapshot dir | `cards/model_residue.py: resolve_doc()` tries `programs/<name>/<file>` then `<snapshot>/<file>` (the second form is what a `.so`-followed page records) |
| one card (`macos kernelmanagerd`) raised `AttributeError: 'NoneType' has no attribute 'startswith'` in the full run and was logged, not built | **open** — an isolated rebuild of that card succeeds and validates (`--names kernelmanagerd`), so the failure is order/state-dependent in the full pass; the store therefore holds 9,502 of 9,503 programs |
| `binary_sha256` schema type was `string` only, but Linux and Alpine snapshots do not hash the binary (`null`) | schema relaxed to `["string","null"]` with the reason in `description` — additive, the only schema change |
| `probes/graph/cardbuild.py` skipped `.so` stubs and pages with only a DESCRIPTION section | `.so` stubs followed to the target page in the same snapshot; DESCRIPTION-only pages accepted; `with_ctx` returns the parse context for the builder's field provenance (all additive) |
| graph code was hard-wired to the F1 prototype store (`data/graph/cards`, `<name>.json`) | `load_cards()` reads both layouts; `GRAPH_DB`/`GRAPH_CARDS`/`GRAPH_OUT`/`GRAPH_EMBED_THREADS` env overrides; `build_graph.py --cards/--db`; battery reads the protocol-23 gate key names |

## 3. What the deterministic builder reaches

| family | cards | valid | options | positionals | refs | refs resolved | disagreements | zero-option | G8 desc | desc short | desc words median | build ms median |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| macOS 27.3 | 1565 | 1565 | 11545 | 582 | 3181 | 2072 | 122 | 717 | 413 | 1143 | 119 | 5.22 |
| Ubuntu 26.04 | 695 | 695 | 8512 | 375 | 1378 | 792 | 17 | 92 | 241 | 453 | 218 | 5.89 |
| Debian 13 | 733 | 733 | 9499 | 403 | 1756 | 955 | 14 | 108 | 284 | 446 | 264 | 6.60 |
| Fedora 45 | 1437 | 1437 | 12915 | 431 | 2196 | 1200 | 31 | 680 | 315 | 1119 | 84 | 5.15 |
| Gentoo | 1476 | 1476 | 16280 | 490 | 2452 | 1650 | 28 | 572 | 348 | 1116 | 127 | 4.98 |
| openSUSE TW | 829 | 829 | 7758 | 201 | 1509 | 800 | 10 | 356 | 210 | 616 | 113 | 4.34 |
| NixOS 26.11 | 838 | 838 | 12926 | 467 | 2319 | 1398 | 65 | 128 | 343 | 493 | 298 | 5.91 |
| Arch | 1600 | 1600 | 13720 | 482 | 2141 | 1249 | 54 | 771 | 342 | 1255 | 72 | 4.68 |
| Alpine 3.24 | 329 | 329 | 1087 | 11 | 351 | 119 | 0 | 132 | 20 | 308 | 40 | 4.76 |
| **all** | **9502** | **9502** | **94242** | **3442** | **17283** | **10235** | **341** | **3556** | **2516** | **6949** | 139 (all) | 5.2 (all) |

Other field totals (all families): synopsis text 9,272; usage invocations 6,947; exit-status section 330;
inputs 5,297; outputs 9,994; `undocumented_candidates` 1,699 (macOS only); subcommand help present 208;
doc dir present 2,747; `description_synth` pending 9,502 (never populated deterministically).

Label and confidence composition of the 94,242 option records: label basis `form` 56,134, `short-placeholder`
24,646, `override` 12,692, `short-label-map:*` 770 (man-help-pairing 559, same-program-consensus 121,
cross-program-unanimous 79, completion-spec 11); origin help 48,339, man 39,306, comp 4,629, usage 1,816,
man-inline 152; confidence high 50,284 / medium 34,074 / low 9,884; consensus none 67,263, high 16,573,
low 8,024, medium 2,117, contested 265.

### 3.1 Gates G1–G8 (pass counts per family, out of the family's cards)

| family | G1 | G2 | G3 | G4 | G5 | G6 | G7 | G8 span | G8 desc |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| macOS 27.3 | 1564 | 1565 | 1565 | 1565 | 1565 | 1565 | 1308 | 1565 | 413 |
| Ubuntu 26.04 | 695 | 695 | 695 | 695 | 695 | 695 | 673 | 695 | 241 |
| Debian 13 | 732 | 733 | 733 | 733 | 733 | 733 | 705 | 733 | 284 |
| Fedora 45 | 1437 | 1437 | 1437 | 1437 | 1437 | 1437 | 840 | 1437 | 315 |
| Gentoo | 1475 | 1476 | 1476 | 1476 | 1476 | 1476 | 1020 | 1476 | 348 |
| openSUSE TW | 829 | 829 | 829 | 829 | 829 | 829 | 526 | 829 | 210 |
| NixOS 26.11 | 837 | 838 | 838 | 838 | 838 | 838 | 788 | 838 | 343 |
| Arch | 1599 | 1600 | 1600 | 1600 | 1600 | 1600 | 921 | 1600 | 342 |
| Alpine 3.24 | 329 | 329 | 329 | 329 | 329 | 329 | 290 | 329 | 20 |
| **all** | **9497** | **9502** | **9502** | **9502** | **9502** | **9502** | **7071** | **9502** | **2516** |

| Gate | Contract (protocol 23 §4.6) | Result at scale |
|---|---|---|
| G1 | every option form / positional / subcommand occurs in the decoded full document text | 9,497/9,502 pass; 5 cards carry a form that does not occur in the text; **1,352 rejected candidate forms are logged** as `outcome: rejected, gate: G1` lines in `provenance.jsonl` |
| G2 | every option form starts with `-` | 9,502/9,502 |
| G3 | label kebab-case and unique in the card | 9,502/9,502 |
| G4 | `value.kind` / `outcome.effects[].kind` in the enums | 9,502/9,502 |
| G5 | no invented subcommands | 9,502/9,502 |
| G6 | all twelve fields present (`description_synth` may be pending) | 9,502/9,502 |
| G7 | provenance complete: method, ≥1 source with sha256+span, confidence, review | 7,071/9,502; the 2,431 failures are **empty-source records, not corrupt ones**: `usage` 2,213 (a usage line deduced where no doc or help text supplied a source), `options` 220 |
| G8 span | every description sentence has a span whose text contains it; `text` = join(sentences) | 9,502/9,502 |
| G8 desc | 400 ≤ words ≤ 1000 (the extractive description, `description_synth` gate 2-R30 §8.2) | 2,516/9,502 (26.5 %); band and short flags are recorded per card, never silently padded |

The gates do not reject a card at build time; they are recorded per card and the record is kept
(`gates` block in `card.json`). The one contract that is a *quality* gate rather than a structural one —
G8 desc — is what separates a finished card from one that needs the model pass.

### 3.2 Where the deterministic ceiling is

- **Zero options, 3,556 cards (37.4 %)** — concentrated in the busybox/GNU-wrapper families (Arch 771,
  Fedora 680, Gentoo 572) where the man page is a `.so` stub or a 1-paragraph help text. These cards are
  structurally valid but have nothing to list.
- **Description band, 2,516 cards (26.5 %)** — the extractive description is bounded by `available_words`
  (median 81–304 by family); 6,949 cards cannot reach 400 words from their own documents.
- **Alpine 3.24** is the outlier: 329 cards, 1,087 options, 5.5 options/card, 20 cards in the description
  band, median 40 words — busybox multicall programs with one-line applet help.

## 4. The per-field record DAG and where it lives

```
data/cards/<snapshot>/<program>/
    card.json          merged view (schema v1.0): the 12 field envelopes + disagreements [+ undocumented_candidates] + gates
    fields/<field>.json  one record per field: field, program, family, schema_version, record_id,
                         depends_on[], versions, value, provenance
    provenance.jsonl   one line per accepted record + one per G1 rejection (125,167 lines in total)
```

| Field | Records | Record `depends_on` | Produced by (parser) |
|---|---:|---|---|
| `program` | 9,502 | `sources:programs/<name>/meta.json` (sha256) | meta-identity-v1 |
| `synopsis` | 9,502 | `program` + the man/help source | synopsis-v1 |
| `description` | 9,502 | `program` + man/help source(s) with sentence spans | extractive (2-R30 R4) |
| `description_synth` | 9,502 | `program` only | placeholder-v1 (pending; gate object carries `available_words`, `eligible`, `passed`) |
| `usage` | 9,502 | `program` + man/help sources | synopsis-grammar-v1 |
| `inputs` | 9,502 | `program` + sources | — |
| `outputs` | 9,502 | `program` + sources | — |
| `options` | 9,502 | `program` + sources; `versions` adds label_map, short_label_map, kind_map, confidence, consensus | mdok/help/completion parsers (PARSERS in `cardlib.py`) |
| `positionals` | 9,502 | `program` + sources | — |
| `outcome` | 9,502 | `program` + sources | — |
| `references` | 9,502 | `program` + sources | — |
| `coverage` | 9,502 | `program` + sources | — |
| `disagreements` | 9,502 | `program` + the conflicting sources | merge-v1 (protocol 23 §4.4: recorded, never silently resolved) |
| `undocumented_candidates` | 289 | `program` + sources | strings cross-check (2-R28/D167, never a card option) |

`record_id` is `sha256:<hex>` of the record content; ids are unique within a card; `program` is the root
(depends only on `sources:*` entries) and every other record names the `program` record id in
`depends_on`. `cards/check_cards.py` enforces all of this and that `card.json[field].value` equals
`fields/<field>.json:value` — 9,502/9,502 pass.

## 5. Model residue (225-card sample)

`cards/model_residue.py --mode synth`: 25 cards per family (seed 20261225), the 2-R30 D2-synth prompt,
the 12,000-char document window, GBNF `DESC-jstr-7000`, `n_predict` 2500, greedy, one request at a time,
llama-server 1.2.0 `-ngl 99 -c 8192 -t 4 -np 1 --cache-type-k f16 --cache-type-v f16 --no-warmup`
(GBNF, not the in-process llguidance sampler — the llguidance path is the Rust probe crate, not the
server). Sample shape: 225 cards, 219 with document text (median 1,566 chars, 26 over the 12,000-char
window), 6 with no man/help page at all, 53 eligible (`available_words ≥ 400`, 23.6 % — the corpus rate
is 26.5 %).

| Measure | all 225 | eligible 53 (`available_words ≥ 400`) |
|---|---:|---:|
| valid JSON (`{"description": …}` parses, non-empty) | 213 (94.7 %) | 52 (98.1 %) |
| truncated at the 2,500-token cap | 12 (5.3 %) | 1 (1.9 %) |
| invalid outputs that are truncations | 12 of 12 | 1 of 1 |
| latency median / mean / p90 | 13.97 s / 17.84 s / 24.12 s | 19.37 s / 21.86 s / 30.43 s |
| description words, median | 288 | 342 |
| valid outputs below 400 words | 184 of 213 | 38 of 52 |
| mean sentence support, median | 0.435 | 0.609 |
| support gate passed (`available_words ≥ 400` ∧ mean support ≥ 0.5) | 44 (19.6 %) | **44 of 53 (83.0 %)** |
| invented option names | 4 (all cards) | 0 |

Per family (all 25 cards each):

| family | valid % | trunc % | latency median s | words median | support median | gate passed / eligible |
|---|---:|---:|---:|---:|---:|---:|
| macOS 27.3 | 96.0 | 4.0 | 14.02 | 258 | 0.481 | 6/8 |
| Ubuntu 26.04 | 96.0 | 4.0 | 14.21 | 291 | 0.413 | 5/5 |
| Debian 13 | 100.0 | 0.0 | 16.77 | 336 | 0.551 | 11/12 |
| Fedora 45 | 92.0 | 8.0 | 14.03 | 284 | 0.436 | 3/4 |
| Gentoo | 84.0 | 16.0 | 13.50 | 267 | 0.344 | 4/5 |
| openSUSE TW | 96.0 | 4.0 | 13.72 | 296 | 0.472 | 3/5 |
| NixOS 26.11 | 100.0 | 0.0 | 14.27 | 281 | 0.489 | 8/9 |
| Arch | 96.0 | 4.0 | 12.76 | 288 | 0.255 | 2/3 |
| Alpine 3.24 | 92.0 | 8.0 | 11.20 | 239 | 0.199 | 2/2 |

Read-out:

- **Structure is not the problem; length and support are.** 94.7 % valid and every failure is a
  truncation (long documents make the model run to the 2,500-token cap and the grammar closes an
  unfinished JSON string → unparseable). Valid outputs are still short: median 288 words, 184 of 213
  below the 400-word floor — the same shape 2-R30 measured on 50 docs (median 124 words short).
- **The gate is the honest number**: 44/225 cards (19.6 %) would receive a `description_synth` under the
  2-R30 §8.2 rule; among the 53 cards the rule allows to be attempted, 83 % pass. So the deterministic
  builder's 2,516 eligible cards are worth running, and the other 6,986 are not.
- **Support is low outside the eligible set**: mean sentence support median 0.435, only 1 of 213 valid
  outputs at ≥ 0.8, and the post-gate text (sentences ≥ 0.6 kept) has a median of 30 words — the model
  paraphrases beyond what the document says on thin pages. Invented option names are near zero (4 total),
  so the closed-world risk is paraphrase, not fabrication.
- **Six cards have no document at all**; five still returned valid JSON from the program name alone
  (support near 0) and one truncated. These are the 6 `doc_kind: null` cards in the sample.

**ETA** (measured, single slot, this host): mean 17.84 s/card → **47.1 h for all 9,503 cards**
(median-based 36.9 h); restricted to the 2,516 eligible cards, 15.3 h at the eligible-subset mean
(12.5 h at the sample mean). The 2-R30 planning figure was 18–21 h at 8 s/doc, i.e. **2.2–2.6×
optimistic** once real documents (long prefills, 12k-char windows) are in the sample.

## 6. Graph at scale

| | F1 prototype (2-R39) | full store (this round) | ratio |
|---|---:|---:|---:|
| cards | 476 | 9,502 | 20.0× |
| nodes | 9,820 | 172,358 | 17.5× |
| edges | 21,133 | 382,115 | 18.1× |
| operations | 1,594 | 17,148 | 10.8× |
| options | 4,900 | 94,242 | 19.2× |
| programs | 476 | 9,502 | 20.0× |
| docs | 958 | 13,916 | 14.5× |
| references | 301 | 1,600 | 5.3× |
| hosts | 4 | 9 | 2.25× |

Nodes by type (full): program 9,502, option 94,242, operation 17,148, value 32,477, doc 13,916,
reference 1,600, positional 3,442, kind 12, class 7, host 9, capability 3. Edges by type: has_option
94,242, resolves_to 70,770, documented_by 61,855, equivalent_to 53,622, takes_value 32,477, sees_also
17,283, requires 14,129, provides 9,994, in_host/in_class 9,502 each, consumes 5,297, has_positional
3,442.

Build cost: 45.6 s graph + 21.1 s TF-IDF semantic index, 2.3 GB SQLite (`data/graph/cards-full.db`,
git-ignored). Coverage: `sees_also` 10,235 resolved / 7,048 stub; operation↔host pairs present 80,534,
resolved 70,770 (87.9 %), gaps 9,764 (Alpine 3,159, macOS 2,273); operations resolved on 2 hosts 5,698,
3: 2,129, 4: 2,780, 5: 1,407, 6: 2,207, 7: 2,109, 8: 535, 9: 283; cross-class 6,385, same-class 10,763.

### 6.1 Query battery (24 queries)

| Query | F1 | full store | verdict |
|---|---|---|---|
| Q1 label `verbose` | 28 programs, 0.7 ms | **526 programs**, 16.9 ms | superset (F1 ⊆ full) |
| Q2 `tar --zstd` | 4 hosts | 9 hosts, same answers on the 4 | no change on F1 hosts |
| Q3 `sort general-numeric-sort` | 4 hosts | 9 hosts, same answers | no change |
| Q4 `sort output-file=out.txt` | 4 hosts | 9 hosts, same answers | no change |
| Q5 `sort` operations | 30 operations | 30 operations, same per-host caps | no change |
| Q6 `see_also sort` macOS | comm✓ join stub uniq✓ | comm✓ **join✓** uniq✓ | improvement (.so follow) |
| Q7 `see_also sort` fedora | shuf stub uniq✓ | **shuf✓** uniq✓ | improvement |
| Q8 pattern provides=data + label output-file | 13 cards | **454 cards** | superset |
| Q9 `tar` options macOS | 91 options | 91 options, identical labels | no change |
| Q10 stable-sort / reverse-order | 4 hosts | 9 hosts, same answers | no change |
| Q11 `grep perl-regexp` | 4 hosts | 9 hosts, same answers | no change |
| Q12 `sort check=quiet` | 4 hosts | 9 hosts; **openSUSE: `behaviour_unavailable_on_host`** | new host, card gap |
| S1–S6, S1o–S6o semantic | bge-small ONNX, 2.5–4.6 ms | TF-IDF, 112–119 ms | **not comparable** (embedder differs; see §6.2) |

Automated checks (`probes/graph/compare_battery.py`): Q2, Q3, Q4, Q11, Q12 per-host answers preserved
exactly; Q10 both operations preserved; Q5 all 30 labels × F1 hosts preserved; Q1 and Q8 F1 sets ⊆ full
sets; Q6/Q7 no resolved neighbour lost; Q9 identical. No regression on the 12 exact/resolver queries.

Two findings that are not regressions but new-host gaps: openSUSE's `sort` card has no `--check=quiet`
form (Q12), and `stable-sort` is unavailable on every host including the new ones (Q10) — both are
option-extraction gaps in those cards, not graph defects.

### 6.2 Semantic queries

The committed battery's semantic index is **TF-IDF** (122,474 units: 28,232 program chunks + 94,242
option units; 4096-d; 21 s to build; 112–119 ms per query at that size, against 2.5–4.6 ms for F1's
6,235-unit bge-small index). Two things follow and neither is a regression claim:

- Under the **same** TF-IDF embedder, F1 (476 cards) and the full store (9,502 cards) disagree on the
  top-1 of **all 12** semantic queries, and the full-store top-1 is often a wrong program
  (`S1` "hidden files" → `cryptsetup tcrypt-hidden`, `S2` "zstd" → `systemd-dissect make-archive`,
  `S5` "permissions recursively" → `tar no-same-permissions`). Lexical overlap at 20× the option
  vocabulary is not a semantic signal; the S-queries need the bge index.
- The bge-small ONNX index over the full store was **not built**: measured 18.9 ms/unit at 4 threads
  (8 threads is worse, 23.3 ms/unit — E-core contention), i.e. ~39 min for 122,474 units. It is the
  first item of §8 for the graph side (§8 item 5). `CARDS-graph.json` carries both TF-IDF batteries
  (`f1_tfidf`, `full_tfidf`) and F1's bge run (`f1_bge`) so the comparison can be completed without
  re-running the graph build.

## 7. Limits

- **One card missing**: `macos kernelmanagerd` failed in the full pass (order/state-dependent
  `AttributeError`), so 9,502 of 9,503 programs are materialised. The card builds and validates in
  isolation; the builder's full-pass state dependence is unresolved.
- **G7 is a flag, not a repair**: 2,431 cards have a field whose provenance lists no source (`usage`
  mostly). The record is kept with `method` and `confidence` but no span, which is a protocol 23 §4.6
  violation for a `deduced` record.
- **G1 residual**: 5 cards have an option form that G1 says does not occur in the document text; they
  were not rejected, only flagged. 1,352 candidates were rejected and logged.
- **`description_synth` is a placeholder on every card** (stage 3 is the model pass, not run here).
- **Residue sample is the synth arm only** (225 cards); the four-field `fields` arm of
  `model_residue.py` was not run, so the thin-card fields (`usage`/`inputs`/`outputs`/`outcome`) have no
  measured model lift.
- **Semantic index at full scale is TF-IDF** in the committed battery; the bge-small ONNX index over
  122,474 units is CPU-bound (~20.8 ms/unit at 4 threads) and was not built in the committed run.
- **`source_use` / `usage_form_counts` in the battery's coverage block read 0** because protocol-23
  `_build_stats.json` carries those counts in `_gates.json` instead; the per-family values are in
  `CARDS-gates.json`.
- `data/cards`, `data/graph` are git-ignored (data/.gitignore) — the store is reproducible from the
  builder, the committed artifacts are the JSON summaries and the report.

## 8. What remains for the next round

1. Fix the `kernelmanagerd` full-pass failure (find the state that makes `build_card` return a `None`
   string) and re-run to 9,503.
2. Fill `usage` provenance where it is empty (2,213 cards) — either cite the synopsis/help span or mark
   the record `pending`; then G7 is 9,502/9,502.
3. Run the `fields` arm of the residue sample on the 3,556 zero-option cards to measure whether the 2B
   fills `usage`/`inputs`/`outputs`/`outcome` at acceptable support.
4. Decide the `description_synth` policy: 2,516 eligible cards at the measured residue cost (§5) vs the
   full 9,502.
5. Build the bge-small index over the full store (or a documented subset) so the S-queries can be
   compared like-for-like with F1.
6. openSUSE/`sort --check=quiet` and `stable-sort` option gaps (Q12/Q10) are card-extraction follow-ups,
   not graph work.
