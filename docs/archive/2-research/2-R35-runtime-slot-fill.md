# 2-R35 — Runtime intent → slot filling on the ProgramGraph (step F2)

| Field | Value |
|---|---|
| **Status** | measured — 2B (Qwen3.5-2B Q4_K_M, greedy, Metal) on the F1 graph, 71 intents × 2 grammar modes (+ 8 history cases × N=0/N=3); no product code |
| **Question** | Can the pinned stack (llama-cpp-2 0.1.161 + llguidance 1.11.0, 2-R33) fill a logical call from a natural-language intent against the F1 graph — and what does the per-turn grammar (H-grammar), the history window (H-history) and the F1 label map each contribute? |
| **Basis** | F1 graph `data/graph/graph.db` (476 cards, 9,984 nodes, 20,410 edges, 1,758 operations; 2-R34, protocol `24`); pinned engine 2-R33; model `Qwen3.5-2B-Q4_K_M.gguf` (sha256 `aaf42c8b…99223`); embedder bge-small-en-v1.5 int8 ONNX (same file as F1); host macOS 27.3.1 arm64 M1 16 GB |
| **Artifacts** | code `probes/runtime/` (`cases.py`, `make_eval_set.py`, `retrieve.py`, `runtime_eval.py`, `gap_analysis.py`, `hooks.py`, `README.md`) + `probes/engine-matrix/src/runtime.rs` (`runtime`, `grammacheck`, `tokcount` subcommands); data `docs/2-research/data/program-surface/RUNTIME-set.jsonl` (71 cases), `RUNTIME-set-meta.json`, `RUNTIME-results.jsonl` (158 runs), `RUNTIME-summary.json`, `RUNTIME-grammar-check.json`, `RUNTIME-gap.json`, `RUNTIME-label-proposals.json` (665 proposals, top 50 listed), `RUNTIME-hooks.json`, `RUNTIME-prompts-sample.json`; git-ignored `data/runtime/` (prompts, schemas, raw outputs) |
| **Feeds** | 2-R34 §6 (F2 needs), protocol `24` §11 Q1/Q8, spec §32 runtime layer, hooks H-grammar / H-history / H-spec / H-tok |

## 1. Verdict

**The runtime layer works on the F1 graph, and the per-turn grammar is the cheapest large win in it.**
On 71 authored intents (54 of them answerable under the F1 label map) the 2B fills a complete logical
call end-to-end in **53.5 %** of cases with the per-turn llguidance grammar versus **40.8 %** without
it; on the answerable subset **70.4 % vs 53.7 %**, and the whole grammar-vs-JSON delta is slots:
**slot accuracy 72.2 % vs 55.6 %** (`args` key contract) and **value cases 11/13 vs 3/13**. Option
selection is already 88.5 % (23/26) in both modes — the 2B can pick a label; it cannot keep a JSON
contract without a mask. **The grammar costs 12.2 ms to compile per turn (median; p90 14.6 ms, max
16.2 ms; 64 branches, 26.7 KB schema) and 0.06 ms for the first mask** — 0.23 % of the 5.3 s turn, but
18× the 7.2 KB / 0.68 ms 50-card schema of 2-R33 because it enumerates (program, operation) pairs with
per-operation argument typing. **Nothing else in the turn is cheap**: retrieval is
3.8 ms, prefill is **3.22 s** for a median 1,959-token prompt (60 % of latency) and generation 1.83 s
for 37 tokens. **The by-construction property holds: 0 illegal operations emitted in 71 grammar turns
and 13/13 unavailable-label rejections, 17/17 error-branch acceptances; the grammar is exactly as
complete as the candidate set (53/53 gold accepted when the candidate set contains it, 0/9 when
retrieval misses).** Three failures dominate what remains, none of them the grammar: (i) **retrieval**
(87 % program hit at k=5; the misses are `cat`, `grep`, `tar` on intents that never say the name);
(ii) **the 2B over-selects options** on simple requests (0/7 "simple" cases: `ls -l`, `ls -1`,
`md5sum --check` instead of the bare program) and **never refuses** (0/4 ambiguous intents, 16/17
unavailable/refuse cases answered with a plausible call); (iii) **the F1 label map**: 11 of 71 intents
are blocked by `short-<letter>` placeholders (7 macOS, 6 alpine) and 2 by real implementation
differences (`tar --zstd` alpine, `grep -P` macOS) — yet on 6 of the 11 the model picked the placeholder
label (`short-g`, `short-c`, `short-r`, `short-v`, `short-n`) and the resolver would have rendered the
**right** flag, so the gap hurts cross-host naming more than single-host execution. **History helps
only where retrieval needed it** (8 follow-ups: 4/8 with N=0 → 5/8 with the last 3 turns, +1 stale-copy
error where the model repeats turn 1's operation instead of switching). **A curated short-label map is
worth 674 additional real (operation, host) pairs (+22 % of the 3,007 real pairs) and 11/71 eval cases
(76 % → 91.5 % answerable); 665 of the 1,630 placeholders have unanimous or majority short-form
evidence, 653 unanimous** — the top-50 proposals are listed in `RUNTIME-label-proposals.json`.

## 2. Method

### 2.1 Eval set (`probes/runtime/cases.py` → `RUNTIME-set.jsonl`)

- **71 cases over 3 hosts** (macos-27.3 28, ubuntu-26.04 25, alpine-3.24 18): 63 single-turn intents
  (simple 7, option 26, value 13, host-split/gap 13, refuse 4) + **8 multi-turn** cases whose final
  turn is elliptical ("now do it numerically instead", "now show it in human-readable units", "just
  count them") and whose prior turn is supplied as context.
- **Ground truth is derived, not asserted.** `make_eval_set.py` resolves every authored
  (program, label) against `graph.db`: 54 resolve (`ok`, with the resolver's argv fragment and the full
  acceptable-fragment set over all forms/attachments), 13 are `unavailable` (11 classified
  `gap_short_form` because the host holds a short-only option with the same short form as a peer host's
  labelled option, 2 `host_unsupported`), 4 are `refuse`. Every record cites the option/program node ids
  it came from.
- Slots are only expected where the intent states them (value, files, pattern); `alt` admits
  equivalent programs (`gunzip`/`zcat` for `gzip --decompress`).

### 2.2 Retrieval (`retrieve.py`)

bge-small-en-v1.5 int8 (the F1 index, 6,231 units), **host prefilter** (only that snapshot's units are
scored), program score = max over its units, +0.08 lexical boost when the program name is in the
request, +0.08 × label-token overlap (the label prefilter 2-R34 §6.4 asked for). Top **k=5** programs,
each expanded to its **M=14** highest-scoring host-valid labels (plus any label whose form the user
typed). Result on the 54 answerable cases: **program hit 47/54 (87 %)**; when the program is in the
set the gold label is **always** in the top-14 (M=10 is also sufficient for the label — labels are not
the retrieval bottleneck, programs are).

### 2.3 Prompt

P2-style system preamble (role + task: choose program/operation/args from the candidate cards only,
prefer `null` for default behaviour, `unavailable` on missing behaviour or ambiguity, output one JSON
object) and a user block: host + session permission summary (read/write in cwd, stdout; no network, no
privilege escalation), candidate cards (`### name — synopsis`, `effects:` from the graph `requires`
edges, description ≤ 240 chars, operations `- label <value> [forms]: description ≤ 150 chars`), the
optional last-3-turn history (gold prior turns), then `Request: <intent>`. Median prompt **1,959
tokens** (range 844–2,898). Every candidate's required effects were inside the session profile, so the
permission filter blocked 0/355 candidates in the eval (the prototype's effect vocabulary has only
stdout / fs-read / fs-write).

### 2.4 Per-turn grammar (H-grammar)

llguidance JSON schema, `anyOf` over branches derived from the retrieved candidates *for that host*:
one branch per (program, operation-null) and per (program, label) with `const` program + `const`
operation, plus the error branch `{error:"unavailable", reason}`. `args` is typed per operation:
`value` (required when `arity == one`, optional when `optional`, absent when nullary; **enum** when the
graph's value node carries `enum_values`, else string ≤ 60), `files` (array ≤ 3 strings), `pattern`.
Median **64 branches / 26,714 B**. Property order matters: llguidance emits object properties in
declaration order (a `value`+`files` answer is rejected when `files` is declared before `value`) —
found by the `grammacheck` gold-acceptance test and fixed by declaring `value` first.

### 2.5 Scoring

`valid` (contract JSON), program, operation, slots (exact and normalized), end-to-end =
program + operation + slots + the argv fragment the resolver would render ∈ acceptable set; for
`unavailable`/`refuse` gold, end-to-end = error branch. Plus `unavailable_emitted` (error on an
answerable case), `false_ok` (a call on an unavailable/refuse case), `invalid`, `grammar_illegal`
(a call outside the turn's allowed set), `gap_rescue` (on a `gap_short_form` case: the model picked
the placeholder label whose short form matches), `stale_copy` (history: prediction repeats a prior
turn's pair while gold differs).

## 3. Results (2B, greedy, grammar_n0 unless stated)

### 3.1 Headline

| Metric | per-turn grammar | unconstrained JSON | Δ |
|---|---:|---:|---:|
| valid contract | 0.986 (70/71) | 0.986 (70/71) | 0 |
| program accuracy (54 answerable) | 0.833 | 0.833 | 0 |
| operation accuracy | 0.778 | 0.759 | +0.019 |
| slot accuracy (exact = normalized) | **0.722** | 0.556 | **+0.166** |
| end-to-end, all 71 | **0.535** (38) | 0.408 (29) | **+0.127** |
| end-to-end, 54 answerable | **0.704** (38) | 0.537 (29) | **+0.167** |
| end-to-end, 13 unavailable | 0.000 | 0.000 | 0 |
| end-to-end, 4 refuse | 0.000 | 0.000 | 0 |
| unavailable emitted on an answerable case | 0.000 | 0.000 | 0 |
| false-ok on unavailable/refuse (17) | 0.941 | 0.941 | 0 |
| invalid / unavailable emission rate (invalid) | 0.014 (1 truncation) | 0.014 (1 truncation) | 0 |
| grammar-illegal operations | **0** | 1 (V03: `sort --sort`, value not a graph enum) | |

By category (grammar / JSON end-to-end): option 0.885 / 0.885, value **0.846 / 0.231**, simple
0.000 / 0.000, host-split 0.000 / 0.000, refuse 0.000 / 0.000, history (N=0) 0.500 / 0.375.
Program accuracy is identical in both modes; the JSON mode's loss is entirely `args` keys the model
invents (`count`, `lines`, `{"--help": true}`, `{"-t": …}`).

### 3.2 Latency breakdown (grammar_n0, n=71; per turn, ms)

| Stage | median | p90 | max | share of median |
|---|---:|---:|---:|---:|
| retrieval (bge embed + host-filtered dot) | 3.8 | — | 7.0 | 0.07 % |
| grammar compile (llguidance) | 12.2 | 14.6 | 16.2 | 0.23 % |
| first mask | 0.06 | — | 0.16 | — |
| prefill (median 1,959 tokens; 562 tok/s) | 3,222 | 5,246 | 5,431 | **60.5 %** |
| generation (median 37 tokens; 19.5 tok/s incl. first-sample wait) | 1,827 | 2,392 | 3,623 | 34.3 % |
| **total (retrieval+compile+prefill+gen)** | **5,322** | **6,901** | — | 100 % |

Steady-state decode median 30.6 ms/token (≈ 32.7 tok/s, sampler tax inside that); the 2B
characterisation (500 prompt / 31 gen tok/s, 2-R26/2-R27) holds: prefill 562 tok/s, steady gen
≈ 33 tok/s. JSON mode has the same prefill/generation (total 5,537 ms) — the grammar is free relative
to the prompt.

### 3.3 By-construction grammar checks (`RUNTIME-grammar-check.json`, 92 checks)

| Check | Passed |
|---|---|
| reject an answer naming a label absent on that host (13 unavailable cases × 2 configs) | 13/13 |
| accept the unavailable error branch (17 × 2) | 17/17 |
| accept the gold answer when the program is in the candidate set (53) | 53/53 |
| accept the gold answer when retrieval missed the program (9) | 0/9 — the grammar is exactly as complete as the candidate set |
| illegal operation emitted in 71 grammar turns | 0 |

`grammacheck` is also the test that found the property-order rule: before the fix `accept-gold` failed
53/53 for `value`+`files` payloads.

## 4. Ablations

### 4.1 H-grammar (unconstrained JSON vs per-turn grammar)

- **+12.7 pp end-to-end overall, +16.7 pp on answerable cases, +16.6 pp slots, value cases 11/13 vs
  3/13.** Program/operation unchanged (a 2B with a card excerpt already picks the right label 88 % of
  the time; the mask adds nothing there).
- Cost side: +12.2 ms compile (0.23 % of the turn), schema 26.7 KB/turn, and one class of failure the
  grammar introduces: **property order is a grammar decision** — an unconstrained model emits `value`
  then `files`; the mask must declare that order or silently forbids it.
- The mask does **not** rescue refusal or unavailability: it accepts the error branch, the model just
  prefers a call (16/17). A refusal must come from the prompt/candidate design, not the grammar.

### 4.2 H-history (last 3 turns: gold prior turns in prompt + retrieval query, N=0 vs N=3)

| Config | n | e2e | program | operation | stale-copy | unavailable emitted |
|---|---:|---:|---:|---:|---:|---:|
| grammar N=0 | 8 | 4 | 4 | 5 | 0 | 0 |
| grammar N=3 | 8 | **5** | 6 | 5 | **1** | 0 |
| JSON N=0 | 8 | 3 | 4 | 5 | 0 | 0 |
| JSON N=3 | 8 | **5** | 7 | 5 | **1** | 0 |

History is worth **+1 case in each mode** and it fixes exactly the retrieval-bound follow-ups
(`now do it numerically instead` → sort/numeric-sort; `now show sizes in human-readable form as well`
→ ls/human-readable instead of du). It is not free: on `now show it in human-readable units` the N=3
model repeats turn 1's operation (`du --summarize`) — **one genuine stale-copy error** — and M06
(`just count them`) resolves to `wc --lines` with history vs `du --count-links` without: both wrong,
but for different reasons. With 8 cases the ±1 differences are indicative only.

### 4.3 What the failures are (grammar_n0, 33 misses)

| Cause | n | Examples |
|---|---:|---|
| retrieval miss (gold program not in the candidate set) | 7 | `cat` on "print the contents of notes.txt", `grep` on "use a Perl-compatible regexp", `tar` on alpine "excluding the .git directory" |
| wrong label on a retrieved program | 6 | `ls recursive` for grep, `dmesg follow-new` for tail, `ls color --value 1` (optional-arg) |
| simple intent + gratuitous option | 7 | `ls -l`, `ls -1`, `ls -d` for "list files"; `date … now`; `md5sum --check` |
| slot shape (value present, `files`/`pattern` put in the wrong slot) | 3 | V01 `head --lines 20` with `pattern: access.log`; V20 `cp -t` |
| unavailable / refuse cases answered with a call | 17 | 6 of them are the placeholder pick (`gap_rescue`), 11 wrong |
| truncation at n_predict=96 | 1 | R04's error reason (very long) |

`gap_rescue` detail (6 of the 11 `gap_short_form` cases): H03 sort→`short-g`, H05 tar→`short-c`,
H07 sort→`short-r`, H08 grep→`short-v`, H10 tail→`short-n`, H11 grep→`short-n` — each is the
placeholder label whose short form equals the peer host's flag, so the rendered argv would be correct.

## 5. Label vocabulary gap (F1 label map → what a curated short-label map adds)

### 5.1 Eval-set level (`RUNTIME-gap.json`)

| | n | share |
|---|---:|---:|
| intents answerable with the F1 label map | 54/71 | 76.1 % |
| blocked by `short-<letter>` placeholder (`gap_short_form`) | 11/71 | 15.5 % (macOS 6, alpine 5) |
| blocked by a real implementation gap (`host_unsupported`) | 2/71 | 2.8 % (`tar --zstd` alpine, `grep -P` macOS) |
| ambiguous / refuse by design | 4/71 | 5.6 % |
| **answerable with a short-label map applied** | **65/71** | **91.5 %** (+11 cases) |

At runtime the placeholder is not a total loss: on 6 of 11 blocked intents the model answered the
placeholder label and the host-local argv would have been right — the map buys **naming and
cross-host resolution**, not host-local correctness.

### 5.2 Graph level

| | value |
|---|---:|
| option nodes / `short-<letter>` placeholders | 4,900 / **1,630 (33.3 %)** |
| operations named `short-<letter>` (a spurious cross-class "behaviour") | 442 of 1,758 |
| (operation, host) pairs resolvable / gap | 4,068 / **2,964** (recomputed = 2-R34) |
| gaps reachable by the same-short-form rule | **628** (macOS 283, alpine 331, ubuntu 4, fedora 10) |
| gaps with no short-form evidence | 2,336 |
| proposals (program, host, short label) → label | **665** (653 unanimous, 12 conflicting) |
| real-label pairs resolved before → after all proposals | 3,007 → **3,681 (+674, +22 %)**; 408 placeholder-labelled pairs removed |
| unanimous proposals only | 3,007 → 3,668 (+661) |

The rule (deterministic, no model): a host's `short-<letter>` option whose short form is shared with a
peer host's *labelled* option for the same program takes that label; unanimous = every sharing peer
agrees (the 12 conflicts are listed in the proposals file with all candidate labels). Applying the
map is `H-spec`/label-map work for the owner: 665 entries is a **reviewable** list, not a model guess;
the top 50 are in `RUNTIME-label-proposals.json` with forms, evidence and gain.

### 5.3 Top proposals (by peer agreement; full list in `RUNTIME-label-proposals.json`)

| program | host | short label | forms | → proposed label | unanimous | peers |
|---|---|---|---|---|---|---:|
| base64 | alpine-3.24 | `short-d` | `-d` | `decode` | yes | 3 |
| cmp | alpine-3.24 | `short-l` | `-l` | `verbose` | yes | 3 |
| cmp | alpine-3.24 | `short-n` | `-n` | `bytes` | yes | 3 |
| cpio | alpine-3.24 | `short-0` | `-0` | `zero-terminated` | yes | 3 |
| cpio | alpine-3.24 | `short-d` | `-d` | `make-directories` | yes | 3 |
| cpio | alpine-3.24 | `short-f` | `-F` | `file` | yes | 3 |
| cpio | alpine-3.24 | `short-h` | `-H` | `format` | yes | 3 |
| cpio | alpine-3.24 | `short-i` | `-i` | `extract` | yes | 3 |
| cpio | alpine-3.24 | `short-m` | `-m` | `preserve-modification-time` | yes | 3 |
| cpio | alpine-3.24 | `short-o` | `-o` | `create` | yes | 3 |
| cp | alpine-3.24 | `short-l-2` | `-l`, `-s` | `link` (conflict: 2 of 4 peers) | no | 4 |
| head | alpine-3.24 | `short-c` | `-c` | `bytes` (conflict: 3 of 4) | no | 4 |
| tar | alpine-3.24 | `short-j` | `-J` | `xz` (conflict: 3 of 4) | no | 4 |

## 6. Hooks

| Hook | Status | Measured |
|---|---|---|
| **H-grammar** | done | per-turn schema compiled from the retrieved candidates' host-valid operations; compile 12.2 ms median (p90 14.6, max 16.2), first mask 0.06 ms, 0 illegal operations in 71 turns, 13/13 + 17/17 + 53/53 by-construction checks; edges: candidate-set completeness, property order, n_predict cap (1 truncation at 96) |
| **H-history** | done (gold prior turns) | N=0 → N=3 on 8 follow-ups: e2e 4 → 5 (grammar) / 3 → 5 (JSON), program 4 → 6 / 4 → 7, **1 stale-copy**; live-generated prior turns (model's own wrong history) not measured |
| **H-spec** | degraded | llama-cpp-2 0.1.161 exposes only same-model MTP speculative decoding (needs an MTP draft head; the 2B Q4_K_M GGUF has none) and no prompt-lookup/draft API, so no speedup was measured. Offline prompt-lookup headroom instead: **494 of 2,655 generated tokens (18.6 %) are ≥3-gram copies from the prompt** (max match 8) — an upper bound of ~1.23× fewer decode steps for a lookup drafter |
| **H-tok** | done | emitted JSON **37 tokens** median vs argv fragment **2** tokens, operation label 2, program 1, all forms 3 → the JSON envelope is **≈18×** the flag it carries (2,598 vs 143 tokens over 71 turns); at 33 tok/s the envelope is ~1.1 s of the 1.83 s generation, the flag itself ~60 ms |

## 7. Limits

- **Small, authored set, mostly answerable.** 71 cases (54 answerable) with a deliberate gap/refuse
  stratum; the 15.5 % gap share is not a population estimate (the graph's pair-level gap is 42 %). ±1
  case ≈ ±1.4 pp overall — the grammar-vs-JSON slot gap (+16.6 pp, 13 value cases) and the 11/13 vs 3/13
  value split are the only differences far outside noise.
- **Gold prior turns.** H-history injects the *correct* prior turn; a live history would also carry
  the model's own earlier errors. History cases are 8.
- **One prompt, one retrieval config.** k=5 / M=14 / boost 0.08 was chosen on the same set (label hit is
  insensitive to M; program hit is not: 78 % at k=5 without the label prefilter, 91 % with it). No
  reranker (2-R34 §6.4: 933 ms / 10 candidates), no prompt caching (prefill 3.2 s per turn would mostly
  vanish with a per-host cached card prefix).
- **Arg typing is per operation but the grap's value kinds are coarse**: 9 enum value nodes in 476
  cards, so almost every `value` is a free string with a 60-char bound; `files`/`pattern` are shared
  slots, not per-program operand types (positionals are approximate in F1).
- **Refusal is not solvable with this contract**: the error branch is the only negative answer and the
  2B uses it ~0 % of the time; a real refusal path needs a dedicated signal (e.g. a `confidence`/`abstain`
  field or a candidate-less turn) and this eval shows the size of the problem, not the fix.
- **Sampler/quantisation**: one model (2B Q4_K_M, greedy, Metal, 4 threads, n_ctx 4096), n_predict 96;
  the 4B is not measured here.
- **n_predict 96 truncates verbose error reasons** (1 of 71). The grammar guarantees syntax, not
  termination; a cap is a defect for JSON outputs (2-R33 noted the same for GBNF `maxLength`).
- **Permission filtering is inert** on this graph: effects are stdout / fs-read / fs-write only, so 0
  candidates were blocked; the hook is wired (`ALLOWED_EFFECTS`) but not exercised.

## 8. Proposals (ranked by measured gain)

1. **Adopt the per-turn grammar as the runtime contract** (+12.7 pp e2e, +16.6 pp slots, 12 ms/turn,
   0 illegal operations). Keep the error branch in the mask, declare `args` properties in the order the
   model fills them, and validate the gold answer through the mask in CI (`grammacheck`).
2. **Curate the short-label map from the 665 evidence-backed proposals** (653 unanimous): +674 real
   (operation, host) pairs (+22 %), eval answerability 76 % → 91.5 %. Review cost is bounded (one row
   per option, with the shared short form and peer labels), and 12 conflicts need a human decision.
3. **Fix retrieval before anything else** (87 % program hit): the misses are the intents that do not
   name the program — add the label prefilter into the *program* score (done here, +13 pp), then a
   program-level unit that is not an option description, or the 2-R34 reranker on the top-20.
4. **Cut prefill**: a stable per-host card prefix cached in the KV (candidate cards barely change
   between turns of one host), or candidate cards capped at 3 with the label list kept. Prefill is
   60 % of the turn.
5. **A refusal path of its own**: an explicit `abstain`/`confidence` field or a two-step gate
   (candidate-set score < threshold → no model call); the 2B will not use the error branch (0/4
   ambiguous, 16/17 unavailable answered).
6. **Stop the gratuitous option on simple requests**: 0/7 simple cases; the prompt instruction is
   there and ignored — a grammar-side rule (operation `null` only) or a separate "does the request name
   a behaviour?" pass.
7. **Nail down `args` slots for the 2B**: `files` vs `value` confusion (V01 put `access.log` in
   `pattern`) suggests value-name hints per operation from the graph (`value` label in the prompt) and
   an operand slot name the model can guess (`files` → `operands`?).

## 9. Files

| File | Content |
|---|---|
| `probes/runtime/cases.py` | 71 authored intents (host, intent, program, label, args, history, alt) |
| `probes/runtime/make_eval_set.py` | graph resolution of every case → set + meta |
| `probes/runtime/retrieve.py` | bge-small host-filtered retrieval, label ranking, card excerpts |
| `probes/runtime/runtime_eval.py` | prompt/per-turn grammar build, engine run, scoring, ablations, grammacheck, summary |
| `probes/runtime/gap_analysis.py` | eval-set + graph gap quantification, short-label proposals |
| `probes/runtime/hooks.py` | H-tok token counts, H-spec prompt-lookup headroom, hook summary |
| `probes/engine-matrix/src/runtime.rs` | Rust driver: `runtime` (per-request schema or plain greedy, timings, lookup cover), `grammacheck`, `tokcount` |
| `docs/2-research/data/program-surface/RUNTIME-*.json(l)` | set, meta, results, summary, grammar check, gap, proposals, hooks, prompt samples |
| `data/runtime/` (ignored) | generated requests/schemas, raw engine outputs per config |

Reproduce: `python3 probes/runtime/make_eval_set.py && python3 probes/runtime/runtime_eval.py build &&
for c in grammar_n0 json_n0 grammar_n3 json_n3; do python3 probes/runtime/runtime_eval.py run $c; done &&
python3 probes/runtime/runtime_eval.py summarize && python3 probes/runtime/runtime_eval.py grammacheck &&
python3 probes/runtime/gap_analysis.py && python3 probes/runtime/hooks.py`
(needs `cargo build --release` in `probes/engine-matrix`; ≈ 14 min of 2B Metal runs).
