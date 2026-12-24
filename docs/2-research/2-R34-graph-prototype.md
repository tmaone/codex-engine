# 2-R34 — Graph prototype: deterministic card materialisation, operation overlay and query battery

| Field | Value |
|---|---|
| **Status** | measured on a 476-card sample (step F1); no LLM run; the graph protocol is `docs/3-implementation/24-program-graph-protocol.md` (v0.1) |
| **Question** | Can the deterministic layer (stages 0,1,2,4,5 of protocol 23) materialise cards and the graph, and answer exact + semantic queries with the operation overlay of D169–D170, before any model pass? |
| **Basis** | frozen dataset `data/programs/` (macOS 27.3, Ubuntu 26.04, Fedora 45, Alpine 3.24 snapshots of 2026-12-23); protocol 23 v1.0; `2-R28` (source yields), `2-R29` (classes, consensus), `2-R31` (confidence), P3 close-out (bge-small int8 ONNX) |
| **Artifacts** | code `probes/graph/`; store `data/graph/` (git-ignored): `cards/` (476 cards, `_manifest.json`, `_build_stats.json`), `graph.db`, `graph_build.json`, `battery.json`, `coverage.json`; model file not in the repo (sha256 `bf64d054…c1197`, 33.8 MB, same file as P3) |
| **Sample** | every program name present in all four snapshots: **119 names × 4 hosts = 476 cards**; four implementation classes (macOS bsd 118, Fedora gnu 96, Ubuntu uutils 72 + gnu 16, Alpine busybox 116; 56 `unknown`) |

## 1. Verdict

**The deterministic layer is enough to build the graph and answer behaviour queries, and it is
cheap: 476 cards in 4.7 s (median 2.2 ms per card), 9,984 nodes and 20,410 edges in 0.48 s, every
exact query under 3 ms.** The operation overlay works as designed — `sort general-numeric-sort`
resolves on macOS (bsd), Ubuntu (uutils) and Fedora (gnu) and returns an explicit
`behaviour_unavailable_on_host` error on Alpine, where the busybox card has the option under a
short-only placeholder; `tar zstd` resolves on three hosts and errors on alpine; `sort output-file`
renders `--output=out.txt` on macOS/Fedora and `--output out.txt` on Ubuntu (uutils separate
attachment). **The binding constraint is vocabulary, not parsing:** 33 % of options (1,630 of
4,900) are `short-<letter>` placeholders and only 47 of 1,758 operations resolve on all four
hosts; 2,964 of 7,032 (operation, host) pairs where the program is installed have no resolution
(42 %). **The cards are thin where the model was expected to help:** the extractive description
reaches 400–1,000 words on only 107 of 476 cards (median 119 words), 81 cards have no option at
all (macOS man pages that document options only in prose), and positionals/effects are
approximate. **The semantic index works for paraphrase (bge-small int8, 2 ms/query) but fails on
counting/listing intents** (`count the number of lines` never surfaces `wc`), so retrieval needs a
label/kind filter and probably a reranker before it can be a user-facing entry point. None of
these gaps blocks F2; the first two things F2 must fix are the short-only label map and the
operand/description extraction.

## 2. What was built

| Piece | File | What it does |
|---|---|---|
| roff reader | `roff.py` | mdoc `.It` option blocks, man(7) `.TP`/`.IP` blocks, inline `Fl` forms (SYNOPSIS `.Op Fl` and DESCRIPTION prose when a page has <5 blocks), sections, NAME, SYNOPSIS, SEE ALSO `.Xr` + `name(sec)` text; per-character line map for spans |
| help reader | `helptext.py` | picks the best of the ten help captures (by parsed option count, then noise lines, then usage), parses busybox tab tables, aligned columns, clap blocks and usage-line bundles |
| labels/kinds | `labels.py` | `label-map-v1` subset; long form → kebab label; `short-<letter>` placeholder; `kind-map-v1` for value kinds |
| card builder | `cardbuild.py` | stages 0,1,2,4,5 for one card; man → help → completions merge (macOS completions never add), literal alias rule (D168), disagreements, gates, synopsis from whatis/own-package summary/man NAME/help tagline, extractive description, positionals, inputs/outputs (ENVIRONMENT `Ev` blocks), inferred effects, references |
| graph | `graph.py` | SQLite node/edge store, 2-R31 confidence pass, operation overlay + `equivalent_to` + `resolves_to`, resolver, semantic units, `Semantic` query |
| embedder | `embed.py` | bge-small-en-v1.5 ONNX int8 (384-d, CLS, CPU EP) with TF-IDF fallback |
| CLIs | `build_cards.py`, `build_graph.py`, `query.py`, `run_battery.py` | sample build → graph → 12 exact + 12 semantic queries, timed, plus coverage numbers |

`python3 probes/graph/build_cards.py && python3 probes/graph/build_graph.py && python3 probes/graph/run_battery.py`
reproduces everything (≈ 2 min, of which 112 s is embedding).

## 3. Numbers

### 3.1 Card layer (476 cards)

| Measure | Value |
|---|---|
| cards / names / hosts | 476 / 119 / 4 |
| build time per card | mean 9.9 ms, median 2.2 ms, p95 20.4 ms, max 1,185 ms (`yes` on macOS: a very large page); total 4.7 s; wall 5.4 s |
| options total | 4,900 (macOS 12.3/card, Fedora 14.8, Ubuntu 14.5, Alpine 5.7) |
| option sources | man blocks 2,777; man inline 58; help 3,406; completions-only 144 (Linux only); usage-line forms 159; 65 forms rejected by the G1 gate (name not in the decoded doc text) |
| cards with a source used | man 289, help 398, completions 113, whatis 91, own-package summary 18 |
| gates | G1 458/476, G2 dash 476, G3 labels 476, G4 kinds 476, **G8 (400–1000 words) 107/476** |
| description words | mean 245.8, median 119 |
| disagreements recorded | 43 (arity conflicts between man and help/completion) |
| zero-option cards | 81 (17 %): macOS `awk`, `dd`, `expr`, `printf`, `sleep`… (options only in prose or as `Cm` operands) |
| option confidence (2-R31) | high 1,485 (30 %), medium 2,760 (56 %), low 655 (13 %); profile lookup 2,591, logistic fallback 2,309 |
| label basis | from long form 2,496, override 774, **short placeholder 1,630 (33 %)** |
| option origin | man 2,745, man-inline 11, help 1,906, completions 144, usage 94 |

### 3.2 Graph

| Nodes 9,984 | n | | Edges 20,410 | n |
|---|---:|---|---|---:|
| program | 476 | | has_option | 4,900 |
| option | 4,900 | | takes_value | 1,397 |
| value | 1,397 | | documented_by | 3,941 |
| positional | 173 | | resolves_to | 4,068 |
| doc | 958 | | equivalent_to | 2,310 |
| reference (stub) | 301 | | sees_also | 1,325 |
| operation | 1,758 | | provides | 491 |
| host / class / kind / capability | 4 / 7 / 7 / 3 | | consumes / requires | 224 / 629 |
| | | | in_class / in_host / has_positional | 476 / 476 / 173 |

- materialisation 0.48 s; whole SQLite file 27.7 MB (of which ≈ 9.6 MB is semantic vectors).
- `sees_also`: 705 resolved, 620 stubs (targets outside the 119-name sample).
- classes: bsd 118 (macOS), gnu 112 (96 Fedora + 16 Ubuntu), uutils 72 (Ubuntu), busybox 116
  (Alpine), gawk 1, mawk 1, unknown 56.
- operations: 1,758 (labels held by ≥2 hosts); resolve on 2 hosts 1,253, on 3 hosts 458, on 4
  hosts 47; 1,275 operations span >1 class, 483 are within one class.
- **operation × host coverage: 7,032 pairs where the program is installed, 4,068 resolved (58 %),
  2,964 gaps — alpine 1,487, macOS 1,006, ubuntu 248, fedora 223.** The gaps are overwhelmingly
  the `short-<letter>` placeholders (busybox and macOS short-only flags) plus GNU-vs-BSD long-name
  differences (`--stable` vs `-s`).

### 3.3 Semantic index

| Measure | Value |
|---|---|
| embedder | `Xenova/bge-small-en-v1.5 onnx/model_int8.onnx`, 384-d, CLS, CPU EP; sha256 matches P3 (`bf64d054…c1197`) |
| units | 6,231 — 1,331 program chunks (2.8/card) + 4,900 option units |
| index time | load 0.1 s; embed 111.6 s (17.9 ms/unit, batch 16, ≤256 tokens); store 27.7 MB |
| query latency | 2.0–3.6 ms median (query embed + 6,231 × 384 dot) |

### 3.4 Query battery (median of 3; `data/graph/battery.json`)

| id | query | ms | answer |
|---|---|---:|---|
| Q1 | programs with an option labelled `verbose` | 0.58 | 28 programs / 60 option nodes |
| Q2 | `caps tar zstd` | 0.10 | fedora/ubuntu/macos `--zstd`; alpine `ERROR behaviour_unavailable_on_host` |
| Q3 | `sort general-numeric-sort` per host | 0.09 | fedora/macos/ubuntu `--general-numeric-sort`; alpine error (class busybox) |
| Q4 | `sort output-file` with value `out.txt` | 0.09 | `--output=out.txt` (macOS, Fedora); `--output out.txt` (Ubuntu) |
| Q5 | all 31 operations of `sort` | 2.9 | 28 resolve on 3 hosts, 3 on 2 hosts (`short-s`, `sort`, `stable` — label drift inside the same behaviour) |
| Q6 | `see_also` of `sort` on macOS | 1.4 | comm(1) resolved, join(1) stub, uniq(1) resolved |
| Q7 | `see_also` of `sort` on Fedora | 1.4 | shuf(1) stub, uniq(1) resolved |
| Q8 | pattern: provides data + label `output-file` | 0.24 | 11 program cards |
| Q9 | options of `tar` on macOS | 0.57 | 91 options with forms, arity, value kind, score |
| Q10 | `stable-sort` / `reverse-order` across hosts | 0.17 | stable-sort errors on all 4 (macOS/Ubuntu/Alpine `short-s`, Fedora `stable`); reverse-order 3 ok |
| Q11 | `grep perl-regexp` across hosts | 0.09 | fedora/ubuntu `--perl-regexp`; macOS and alpine error (2-R29: GNU-only) |
| Q12 | `sort check` with value `quiet` | 0.10 | macOS/Fedora `--check=quiet`; Ubuntu `--check[=quiet]` (optional-arg) |
| S3o | semantic: “invert the match…” (option units) | 2.9 | egrep/fgrep/grep `invert-match` (0.93/0.93/0.89) — correct |
| S2o | semantic: “compress an archive with zstd” | 2.4 | tar `zstd` 0.83, cpio `zstd` 0.81, tar ubuntu/fedora `zstd` — correct |
| S1o | semantic: “show hidden files when listing a directory” | 2.2 | tar `show-omitted-dirs` 0.83 before ls `directory`/`all` — **wrong top-1** |
| S6o | semantic: “count the number of lines in a file” | 2.1 | head `lines`, egrep `count`, fgrep `count` — **`wc` missing** |

## 4. What the deterministic layer reaches vs what needs the model

**Reached without a model:**

- Option **names** (forms) with per-form attachment and arity on 395 of 476 cards; 65 candidate
  forms rejected by the G1 name-in-document gate out of 6,486 option candidates (man 2,777 + help
  3,406 + completions-only 144 + usage 159), merged to 4,900 options.
- **Per-host spelling and attachment differences** — the exact thing D170 needs: `-o FILE` vs
  `--output=FILE` vs `--output FILE`; `--check=quiet` (attached) vs `--check[=quiet]` (optional);
  uutils `--output <FILENAME>` separate where GNU attaches.
- **Implementation splits surfaced as errors, not merged** — grep `--perl-regexp`, sort
  `--general-numeric-sort` on busybox, tar `--zstd` on alpine.
- **Reference graph** and **class evidence** (owner/package markers) at full coverage of the sample.
- **Confidence** with the measured 2-R31 tables (no re-fit needed for a prototype).

**Needs the model (or a better deterministic rule):**

- **Option descriptions where the page has prose-only entries**: 81 zero-option cards and the
  many options whose description is empty; on macOS the 63 % inline `Fl` tokens are only harvested
  when a page has no `.It` block list (inline path produced 58 forms vs 2,777 block forms).
- **Descriptions at the 400-word floor** (369 cards below G8): the extractive floor is real but
  thin; `description_synth` is the only path to a full description on short pages.
- **`outcome.effects`** — inferred from inputs/outputs today (3 capability kinds: stdout, fs-read,
  fs-write); exit-status maps and side effects are model/rule residue.
- **Operands**: `.It Ar` blocks and SYNOPSIS tokens give 173 positionals over 476 cards;
  dd-style `Cm bs=…` operands, `awk` program text, multi-form SYNOPSES are not parsed.
- **Synopsis** where no whatis/NAME/help tagline exists (a handful of cards fell back to the usage
  line).
- **The semantic vocabulary**: retrieval is lexical enough that “count lines” misses `wc`; a
  reranker (or LLM over top-k) is the natural fix, as is an exact-label prefilter.

## 5. Limits of the prototype

- **Cards are the merged view only** — no per-field derivation records, `record_id` DAG or
  `provenance.jsonl` (protocol 23 §3.3); the graph's `record_id` is a hash of edge inputs, not of
  a field record. Incremental rebuild is designed (§9 of 24) but not implemented.
- **The label map is a stub.** `label-map-v1` has 21 overrides; everything else is the long form's
  name. Short-only options get `short-<letter>`, which is a placeholder, not a linguistic name, and
  is the direct cause of most of the 2,964 unresolved (operation, host) pairs. Labels such as
  `check` (sort) are documented spellings rather than expanded variables.
- **Completions**: macOS completions are GNU-variant and never add forms (2-R28: 8 % match);
  Linux completions added 144 form-only options at low confidence.
- **Sample scope**: 119 names present in four snapshots; 47 % of SEE ALSO targets are outside it,
  so stub share is inflated. Latency numbers are for 476 cards / 10k nodes; a full-corpus graph
  would be ≈ 20× larger (extrapolated: ≈ 190k nodes, ≈ 400k edges, ≈ 124k semantic units, ≈ 37 min
  to embed single-process; not measured).
- **Model file not in the repo.** The semantic index needs the 33.8 MB ONNX file; without it the
  TF-IDF fallback is used and recorded. The fallback was not benchmarked here.
- **One measurement contradicts an earlier report.** The macOS 27.3 `tar(1)` man page *documents*
  `--zstd` (libarchive-based bsdtar), so this card resolves `tar zstd` on macOS, while `2-R29` §6.1
  records `tar --zstd` as absent from the macOS *binary* strings and docs it read. Either the 27.3
  man is newer than the binary or the strings probe missed it; the graph reports what the snapshot's
  own card says and does not resolve the conflict. Same for `--check=quiet` on Fedora/Alpine.

## 6. What F2 needs

1. **Label map for short-only options** (owner-curated or model-proposed + review): the single
   largest gain — it turns 1,630 placeholder labels, and the alpine/macOS gaps, into resolvable
   operations. Also a decision on cross-program behaviour verbs (24 §11 Q2).
2. **Per-field records and `record_id`** (protocol 23 §3.3) so the graph can be rebuilt
   incrementally and the confidence/profile vector per option is the record's, not a recomputation.
3. **Description and operand extraction**: the inline `Fl` path for build lists, `Cm key=value`
   operands, multi-line SYNOPSES; then the model pass (`description_synth`, option prose) on the
   residue — the graph already has the hooks (`origin`, `label_basis`, empty description).
4. **Reranking and filters for semantic search**: exact label prefilter, program-level aggregation
   without option units outranking their own program, and a reranker on the top-20 (P3 measured
   bge-reranker-v2-m3 int8 at 933 ms / 10 candidates, 1.70 GB — a batch/optional path).
5. **Full-corpus build**: all 9 snapshots, 9,503 cards; measure the materialise time and DB size
   at that scale; decide whether operation nodes stay in SQLite or become computed views.
6. **Grammar/LLM consumer**: the resolver's fragment + option node id + class is the shape a
   grammar or the 2B model should be constrained to; the class-aware operation layer is the
   vocabulary to compile that grammar from (`H-grammar`).

## 7. Files

| File | Content |
|---|---|
| `probes/graph/*.py` | builder, graph, embedder, CLIs, battery (README with commands) |
| `data/graph/cards/` | 476 card JSON, `_manifest.json`, `_build_stats.json` |
| `data/graph/graph.db` | SQLite nodes/edges/units/meta (27.7 MB) |
| `data/graph/battery.json` | 24 queries with result payloads, latencies |
| `data/graph/coverage.json` | every count quoted in §3 |
| `docs/3-implementation/24-program-graph-protocol.md` | the graph design (v0.1) |

## 8. Proposed change list

| Target | Change |
|---|---|
| `23` §5 | Adopt 24's edge table as the graph section: adds `in_host`, `in_class`, `has_positional`, `resolves_to`, `equivalent_to`, `requires`; operation nodes keyed `(name, label)`, ≥2 hosts |
| `23` §4.7 | "graph materialisation" names 24 as the spec: overlay derived after all cards, `record_id` per edge |
| `23` §2.13 / `2-R31` | Confidence object implemented; record that `bucket` is read from the score and the protocol enum stays as the source-derived bucket |
| `2-R29` §6.1 | Note the macOS `tar --zstd` contradiction found in the 27.3 man (docs vs binary strings) as an example of why the graph resolves from the host's card, not from consensus |
| spec §32.9 / roadmap | F2 items: short-only label map, per-field records, description/operand residue, rerank, full-corpus build |
| register | New open items: short-only label policy; cross-program behaviour vocabulary; confidence floor in the resolver; capability vocabulary |
