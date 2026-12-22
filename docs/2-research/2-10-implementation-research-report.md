# 2-10 — Implementation research report: the research agenda of the implementation roadmap, consolidated (`R-IMPL-1`…`R-IMPL-14`)

| Field | Value |
|---|---|
| Node | `2-10` — consolidated research report of stage `2-research/` (sits before the build rounds `20-11`…) |
| Roadmap | `docs/3-implementation/20-codex-engine-implementation-research.md` §5 (rounds 20-11…20-20) and §6 (research agenda `R-IMPL-1`…`R-IMPL-14`) |
| Spec basis | `docs/1-specification/codex-engine-spec-v2.6.md` (Edition 2.6, 2026-12-22) |
| Date | 2026-12-22 |
| Status | all 14 items researched; 3 sub-probes blocked and named (§18.4); Linux cells documented not measured (§18.4) |
| Evidence grade | strong for the measured items (R-IMPL-1, 2, 3, 7, 10, 11, 12, 13); moderate for the literature-and-simulation items (4, 5, 6, 8, 9); documented for the platform cells without a Linux host |
| Fan-out | 14 items · 828 calls · 14,001 results · 6 search providers + research-fusion + DonSeTch · 0 provider failures that stopped an item |
| Host | macOS 27.3.1 (build 26C91), Apple M1, 16 GB RAM, arm64; `rustc` 1.100.1; Python 3.14.9; llama.cpp CLI 1.2.0 (b13368); sqlite 3.53.1; clang 21 |
| Inputs | `2-R1` … `2-R14` (one report per item) · raw evidence in `data/` · progress log `PROGRESS.md` · claim log `verification-log.md` |

---

## 1. What this report is

### 1.1 Scope

The implementation roadmap opens with a research agenda: fourteen questions (`R-IMPL-1`…`R-IMPL-14`)
whose answers decide what the build rounds `20-11`…`20-20` should implement, and which of the
specification's numbers are measurements rather than hypotheses. This report is the consolidation:
every roadmap item, what the item's research asked and what it involves, the background it rests
on, the fan-out findings, the try-outs that were run and how they were evaluated, the observations,
the suggestions with the spec change each implies, the conclusion, and the sources. The full
argument for each item is its own report (`2-R1`…`2-R14`); this document is the entry point and
the cross-item synthesis.

### 1.2 The roadmap items at a glance

| # | Roadmap question (short) | Rounds fed | Verdict in one line | Report |
|---|---|---|---|---|
| `R-IMPL-1` | Tier RSS measured: 0.8B/2B/4B Q4 + embedders, 4K/8K/16K, `smaps_rollup` vs `task_info` | 20-17 | 0.83 / 1.56 / 3.15 GB resident at 4K (1.2–1.9× the file); `standard` holds with 2B, `max` only at 8K, `slim` is embedder-only; sample `resident_size`, never `footprint` | `2-R1` · close-out §19 |
| `R-IMPL-2` | Grammar coverage: compile the full `Contract` schema to GBNF/LLGuidance; coverage, compile time, CPU tax; unsupported constructs | 20-14, 20-17, 20-18 | 600-rule GBNF converts in 2.3 ms and decodes at no measurable cost; six keywords silently dropped; LLGuidance absent from the Homebrew build; the LLM should emit `IntentFrame` (52 rules), not `Contract` | `2-R2` · close-out §19 |
| `R-IMPL-3` | Engine choice: `ort` (CoreML) vs llama.cpp bindings vs mistral.rs; binary size, cold load, determinism; pins and trait shape | 20-17 | `ort =2.0.0-rc.15` + `llama-cpp-2 =0.1.161`, static, exact-pinned; `PreferCPU` must be set explicitly (default registers CoreML); +26.3 MiB measured | `2-R3` · close-out §19 |
| `R-IMPL-4` | Failure modes of constrained decoding and the repair ladder's fix rate per rung | 20-17, 20-18 | Grammar makes structure 100 % valid but not correct (accuracy 19.7→11.0 %); ladder must be deterministic repair (60 %) → typed field-scoped re-ask (85.5 %) → deterministic fallback; compilation aborts at ≥2,048 bounds | `2-R4` · close-out §19 |
| `R-IMPL-5` | Eval-set construction: 250-query IR eval set, annotation agreement, contamination | 20-16 | 250 cannot decide its own +8-pt gate at 70 semantic queries; build 500 (160/90/250) + 4×40 frozen sets + 6,000 judged pairs; binary labels; Platt below ~2,000 pairs | `2-R5` |
| `R-IMPL-6` | Does the learning layer improve accept rate, and at what signal volume? | 20-19 | Ship signals + four stores; bandit ranker as a research switch: Thompson needs 635 offers cold, 60 warm, at 12 pp headroom; no lift if the prior is already right | `2-R6` |
| `R-IMPL-7` | Deletion propagation: enumerate derived artifacts; test end-to-end forget with receipts | 20-19 | Forget = suppression set + six delete primitives over a 17-node graph + a receipt; a plain DELETE leaves plaintext (2 copies, 5 in WAL); the journal is the biggest hole | `2-R7` |
| `R-IMPL-8` | Poisoning: untrusted tool output into a learned signal; minimum corroboration rule | 20-18, 20-19 | Origin-bound gate: k=2 (k=3 high-blast-radius) over principals independent by construction; naive k=2 over a 12-pool fails 34.1 %; a `provisional` tier is required | `2-R8` |
| `R-IMPL-9` | LoRA on-device: adapter size, eval gain, deletion path | 20-19 | 28.9 MB adapter, 6.4 min per 100 steps, 3/30 → 13/30 exact (p=0.013) with scope regressing; llama.cpp GGUF LoRA is open-buggy for these targets → D139 stays a research switch | `2-R9` |
| `R-IMPL-10` | Write-gate durability: `F_BARRIERFSYNC` vs `F_FULLFSYNC` on macOS 27 APFS; ext4/xfs clonefile; NFS/FUSE locks | 20-12 | §24.5 ordering confirmed: 4.95 ms p50 / 7.99 ms p99; barrier works (432 µs vs 3.8 ms); fix three things — sync-error path, Linux `FICLONE` errnos at 4 MiB, mount-type network refusal | `2-R10` · close-out §19 |
| `R-IMPL-11` | Platform divergence audit on macOS 27.3 and current Ubuntu/Alpine | 20-13 | Architecture holds; three mechanism claims wrong: `LOCAL_PEERTOKEN` is not connect-time, kqueue misses in-place content writes, `SO_PEERPIDFD` is Linux ≥6.5 | `2-R11` · close-out §19 |
| `R-IMPL-12` | Card/grounding corpus: how many cards auto-build at 95 % field accuracy; failure taxonomy | 20-15 | 32.5 % of a seeded sample have two independent sources; the seed (23/23) does; ship ≈50 cards + fixtures, auto-build on demand | `2-R12` |
| `R-IMPL-13` | TUI relay corpus: ESC/OSC/bidi samples, sanitizer actions, SIGWINCH | 20-20 | 80 byte-exact samples pass a raw pty; sanitizer must be a bounded parser; §19.1 and §21.5.1 contradict on OSC 8; strip set too small | `2-R13` |
| `R-IMPL-14` | Licence and distribution audit of every asset candidate; manifest signature policy | 20-17, 20-20 | Nothing excluded; three regimes change packaging; HF licence tags are not a trust root (59 % of derivative links drop the parent licence); sign the manifest (Ed25519 minisign) | `2-R14` |

### 1.3 Roadmap-level items and their mapping

The roadmap §5 attaches research lines to individual rounds. Every one of them is covered by an
agenda item, so no round is left without research input:

| Round | §5 research line | Agenda item(s) |
|---|---|---|
| 20-12 | durability of `F_BARRIERFSYNC`, clonefile behaviour, NFS/FUSE locks | `R-IMPL-10` |
| 20-13 | platform divergence audit (macOS 27.3 / Ubuntu / Alpine) | `R-IMPL-11` |
| 20-15 | card/grounding corpus auto-build rate and failure taxonomy | `R-IMPL-12` |
| 20-16 | IR eval set construction (250 queries, agreement, contamination) | `R-IMPL-5` |
| 20-17 | tier RSS measured; grammar coverage; engine choice; asset licensing | `R-IMPL-1`, `-2`, `-3`, `-14` |
| 20-18 | constrained-decoding failure modes; prompt-injection corpus | `R-IMPL-4`, `-8` |
| 20-19 | learning lift; deletion propagation; poisoning; LoRA | `R-IMPL-6`, `-7`, `-8`, `-9` |
| 20-20 | TUI relay corpus; distribution | `R-IMPL-13`, `-14` |

### 1.4 What the agenda settles and what it does not

**Settled by measurement on this host** (no further research needed before the round):
the tier numbers (with a host-buffer term), the GBNF conversion and its lossy keywords, the engine
pair and its pins, the write-gate ordering and its cost, the peer-credential and watch mechanisms
on macOS, the shape of the card corpus, the relay corpus, and the licence map.

**Settled by literature plus simulation, pending a measurement on our own data**: the eval-set size
(needs a one-day variance pilot), the bandit threshold (needs the E1 set), the corroboration
constants (need the legitimate single-source rate), the LoRA gain (measured at n=30; needs a larger
eval).

**Open and named as blocked probes** (§18.4): x86_64 RSS, the `ort` embedder RSS, a reranker RSS
point, static `llama-cpp-2` binary size, a Linux-host run of the platform matrix, and a
crash-injection run for the write gate.

---

## 2. Method

### 2.1 Fan-out protocol

Each item ran the same protocol (`README.md` §2): 4–8 distinct query angles per item, each
executed both as a fused `web_search_plus(mode="research", count=20)` call (two to five providers,
fused by rank agreement) and as per-provider calls over the six configured search providers —
**brave, exa, parallel, keenable, tavily, firecrawl** — plus `donsetch_search` for first-party
verticals (GitHub, arXiv, HN, StackExchange, crates.io, Hugging Face). Primary sources were then
read with `donsetch_fetch` (`focus=` / `toc=` / `section=`); a walled page got one
`web_extract_plus(provider="firecrawl")` escalation; Reddit went through the `parallel-reddit`
path. Every call was logged per item (`data/R<n>-fanout.jsonl`) and rolled up
(`data/R<n>-fanout-summary.json`).

### 2.2 What the fan-out actually produced

Aggregate over the fourteen items (provider roll-up from the per-item summaries):

| Route | Calls | Results | Errors | Zero-result calls | Note |
|---|---|---|---|---|---|
| research-fused (`mode="research"`) | 115 | 2,195 | 0 | 0 | 19.1 results per call on average |
| brave | 115 | 2,141 | 0 | 0 | steadiest breadth; 18.6 per call |
| parallel | 109 | 2,100 | 0 | 0 | 19.3 per call |
| tavily | 108 | 2,090 | 0 | 0 | fastest (median 176–480 ms) |
| exa | 108 | 2,088 | 0 | 0 | 19.3 per call |
| firecrawl | 77 | 1,364 | 3 | 3 | lowest precision (0–8 of 20 on topic on several angles) |
| keenable | 108 | 1,080 | 0 | 0 | hard cap of 10 per call, not 20 |
| donsetch | 88 | 943 | 0 | 0 | first-party verticals, consensus-scored |
| **total** | **828** | **14,001** | 3 | 3 | 6 providers + fusion + DonSeTch |

Reading the table: **breadth was not the constraint**. Every provider except keenable returned its
requested count on essentially every call, and no item was blocked by a provider failure. The
constraint was *quality*: firecrawl's links were off-topic often enough that four items dropped it
after triage, and the fused route routinely mixed primary sources with 2026 SEO-style blog posts,
so every numeric claim in a report is anchored to a primary source (repo, paper, vendor doc, or a
host measurement) rather than to a snippet.

### 2.3 Evidence discipline

Three basis classes are kept apart in every report: **measured** (a host probe with an artifact in
`data/`), **published** (a URL and a date), and **modeled** (arithmetic on named inputs).
Claims that a secondary source asserted without a primary confirmation are marked `UNVERIFIED`.
Where a finding overturns something already written in the specification or in `docs/1-specification/02-research/`,
the claim is logged in `verification-log.md` as an `IR-V` row and the target document is
corrected or listed in §17.

### 2.4 Limits of the method

1. **One host.** macOS 27.3.1 on an M1 with 16 GB. No Linux host, no container engine, no sudo:
   the Ubuntu and Alpine cells of the platform matrix are documented from primary docs, not
   measured. Two items say so explicitly (`2-R10`, `2-R11`).
2. **A shared host.** Several items ran their probes while sibling items were running; the CPU-tax
   pairing in `2-R2` is noise-limited for that reason and the report says so.
3. **No gold-standard corpus.** Card accuracy (`2-R12`) and eval-set labelling (`2-R5`) have no
   ground truth available; both reports say which numbers are agreement measurements and which are
   estimates.
4. **2026 literature is partly preprint.** The poisoning and learning items lean on work published
   in 2026 that is not yet venue-published; those reports mark the direction as replicated and the
   constants as modeled.

---

## 3. `R-IMPL-1` — Tier RSS, measured

**Question.** "0.8B/2B/4B Q4 and the embedders on M-series + x86_64 (p90 across 5 min), weights +
arenas + KV at 4K/8K/16K ctx; `smaps_rollup` vs `task_info` — freezes the `slim/standard/max`
numbers and the default; tests the `max`-as-default question."

**What it involves.** Six sub-questions: the resident cost of each tier's LLM at 4K/8K/16K
(`Q1.a`); whether RSS = weights + arenas + KV as §4 assumed (`Q1.b`); the KV per token of the
Qwen3.5 hybrids and whether "0.2–0.5 GB at 16K" holds (`Q1.c`); which resident metric the governor
can sample on macOS, where `smaps_rollup` does not exist (`Q1.d`); whether `max` holds with a 4B
and may be the default (`Q1.e`); throughput and embedder cost beside each RSS point (`Q1.f`).

**Background and deep research.** §26.8 fixes the three soft tiers (slim 400–700 MB, standard
2.0–2.5 GB, max 4–5 GB) with a fixed degrade order (reranker → LLM → embedder last); §30.6 makes
the estimator `weights + arena + kv + tokenizer` and names `smaps_rollup`/`task_info` as the
resident source; Annex I.6 repeats the targets; D134/§30.9 allow `max` as default on NL fidelity.
The roadmap called these arithmetic "hypotheses, not measurements". The literature is thin on
measured RSS for exactly these 2026 small hybrids — the fan-out found mostly calculators and vendor
claims, so the item is measurement-led.

**Fan-out findings.** 46 calls (6 angles × fused + six providers + donsetch), 789 results, 187
unique URLs recorded, 25 pages read, one firecrawl zero-result angle, no errors. Published
cross-checks that mattered: llama.cpp's own loader accounting (the `load_tensors` / `llama_kv_cache`
/ `sched_reserve` lines), the GQA KV formula per architecture, and the macOS page-cache/Metal
mapping behaviour that explains why file-backed weights are excluded from `phys_footprint`.

**Try-outs and evaluation** (33 probe executions; artifacts `R1-probe.json`, `R1-rss-*.log.gz`,
`models.json`):

| # | Try-out | Method | Result | Verdict |
|---|---|---|---|---|
| 1 | Peak RSS per model × context | `llama-cli`, `ps -o rss` at 2 Hz over ≥57 s, three runs each | 793 / 1,485 / 3,000 MiB at 4K for 0.8B / 2B / 4B; 839 / 1,551 / 3,171 at 8K; 938 / 1,648 / 3,428 at 16K | measured; files are 508 / 1,222 / 2,614 MiB → **1.2–1.9×** |
| 2 | Independent RSS read | `/usr/bin/time -l` `ru_maxrss` beside the sampler | agrees within 1 MiB | method validated |
| 3 | Footprint vs RSS | `footprint -j` on the 2B@8K process | 260 MiB footprint vs 1,532 MiB RSS | **footprint is not a substitute** |
| 4 | KV per token | KV buffer size across contexts + the closed formula | 12 KiB/token (0.8B, 2B), 32 KiB/token (4B) → 192/192/512 MiB at 16K | inside the spec's 0.2–0.5 GB band |
| 5 | Embedder | `llama-embedding`, same sampler | 774 MiB peak (262k-vocab output buffer), 200 MiB steady | embedder peak is the vocabulary, not the model |
| 6 | Throughput | `llama-bench` pp512 / tg32 | recorded per model | CPU tax visible beside RSS |

**Observations.** (i) The shortfall is the host token-embedding buffer: Qwen3.5's 248,320-token
vocabulary makes `token_embd` 0.5 GB at q6_K for the 4B and llama.cpp 1.2.0 keeps it in a
`CPU_Mapped` host buffer beside the Metal copy (+0.20/+0.40/+0.50 GB mapped, 0.12–0.18 GiB
resident). (ii) The hybrids make KV almost a non-issue, but a *dense* 4B fallback would need
144 KiB/token — 2.3 GB at 16K — and would break `max` outright; the tier depends on the hybrid
architecture. (iii) Reclaim moves RSS by 15 % for mmap'd weights, so a p90-over-5-min figure will
read lower than the load peak. (iv) Tool flags are not mitigations: `--no-host` is a no-op and q8_0
KV costs more in speed than it returns at 16K.

**Suggestions.** S1 restate the tier table with the host-buffer term (§26.8 / Annex I.6). S2 pin
the default context at 8K for `max` (<1 h). S3 change the degrade order — drop the reranker before
down-shifting the LLM when the crossing is caused by context (days). S4 name `resident_size` via
`task_info`/`proc_pid_rusage` on macOS, never `phys_footprint` (<1 h). S5 `rss_warm_mb` must carry
`ctx` and backend (days). S6 keep f16 KV by default (<1 h). S7 charge `slim` honestly as
embedder-only (<1 h). S8 close the three blocked probes inside 20-17 (days).

**Conclusion.** The soft tiers survive measurement with one structural correction (host buffer) and
one metric correction (resident size, not footprint). `standard` is right as written; `max` is a
4.5–5.1 GB configuration at 8K; `slim` is embedder-only; `max`-as-default is memory-feasible on
≥16 GB at 8K and so belongs to the NL-fidelity decision, not to memory. Confidence high on M1.
What would change it: an `ort` embedder point below ~0.45 GB, an x86_64 run 0.2–0.3 GB higher, or a
dense-model fallback.

**Sources.** Full list in `2-R1` §11; load-bearing: llama.cpp 1.2.0 loader accounting (host run),
Qwen3.5 model cards and GGUF quantisation repos (Hugging Face, 2026-12-22), the GQA KV formula per
architecture, and `footprint(1)` behaviour on file-backed mappings.

---

## 4. `R-IMPL-2` — Grammar coverage for constrained decoding

**Question.** "Compile the full `Contract` JSON Schema to GBNF/LLGuidance; coverage, compile time,
CPU tax on 0.8B/2B; unsupported constructs — decides whether the LLM emits `Contract` directly or
a smaller `IntentFrame` the engine lowers."

**What it involves.** Does the §16.2–§16.4 schema convert at all and at what size (`Q2.a`); which
constructs each engine honours, drops or rejects (`Q2.b`); what compilation costs at start-up and
per token (`Q2.c`); whether LLGuidance is reachable in the shipping build (`Q2.d`); whether a
`Contract` emit is materially harder for a 0.8B than an `IntentFrame` emit (`Q2.e`); which silent
drops matter for a schema the project authors itself (`Q2.f`).

**Background and deep research.** §30.5 makes constrained structured output the default — compile
the caller's JSON Schema to a grammar cached by schema hash, decode, then validate semantically and
repair; the runtime is "llama.cpp bindings (GGUF) … optional LLGuidance or GBNF grammar compiled
from the Contract JSON Schema". §30.5 and §30.9.1 already permit both targets ("`IntentFrame` /
`Contract<Skeleton>`"); §15.3 fixes the intent's six fields and R206 requires spans; D136 and R239
fix the constrained-output stance; §30.12 forbids an external daemon. State of the field: llama.cpp
GBNF converts "a subset of" JSON Schema and inverts the `additionalProperties` default (closed
unless stated); LLGuidance publishes per-keyword coverage over the maskbench schemas (oneOf 68 %,
format 74 %, pattern 99 % without lookarounds) and states that unsupported schemas error rather
than silently ignore keywords.

**Fan-out findings.** 46 calls, 796 results, 454 unique URLs, 16 pages read, no provider failures,
no escalation needed. The benchmark picture: JSONSchemaBench (arXiv 2501.10868, 2025) reports
78.6–92.9 % native schema validity rising to 100 % under constrained decoding across 5 models and
14 tasks — structure is solved; the 2026 small-model evidence is that grammar fixes structure and
leaves semantics untouched.

**Try-outs and evaluation** (`R2-probe-conversion.json`, `R2-probe-structure.json`,
`R2-probe-cpu-tax*.json`, three `.gbnf` artifacts):

| # | Try-out | Method | Result | Verdict |
|---|---|---|---|---|
| 1 | Convert a representative `Contract<Skeleton>` schema | llama.cpp 1.2.0 converter on a schema built to §16.2–§16.4 | 600 rules, 52 KB, 2.3 ms, no error | converts |
| 2 | Convert variants | recursive `$ref` variant; `IntentFrame` variant | 342 rules; 52 rules / 3.7 KB / 0.17 ms | recursive `$ref` is handled but heavier; IntentFrame is 11.5× smaller |
| 3 | Construct matrix (36 schemas) | one schema per keyword, convert and inspect | six keywords silently lossy: number ranges, pattern+length, `patternProperties`, `uniqueItems`, `if/then`, closed-by-default `additionalProperties` | lint needed |
| 4 | Decode under the grammar | Qwen3.5-0.8B Q4_K_M (248,320 vocab), n=200 | initialises and decodes; 9.29 vs 9.09 ms/token | no cost above host noise |
| 5 | LLGuidance availability | `%llguidance` in the Homebrew build | aborts: "llguidance is not enabled" | GBNF only in this build |

**Observations.** `llama-cli` is no longer a one-shot local binary in this build — it boots an
internal server and rejects `-no-cnv`; the one-shot tool is `llama-completion`. Ambiguity is
structural, not per-keyword: optional properties become an ordered "rest" chain (345 alternations,
325 quantifiers in the 600-rule grammar), which is where a 2B/4B cost would show. Vocab size is the
hidden variable (248,320 tokens vs 5,050 in the 135M probe model): mask work and the repetition
guard scale with the tokenizer, so any perf claim must name it.

**Suggestions.** S1 make `IntentFrame` the only LLM emit target and lower it to `Contract<Skeleton>`
in code (days; §30.5, §30.9.1). S2 constrain the frame to the §15.3 six fields + spans (days). S3
keep GBNF as default and LLGuidance behind a build flag (<1 h; D140 note). S4 add a schema lint in
`codex-models` plus the 36-schema fixture corpus, with conversion warnings as errors (days). S5
re-measure the tax on an idle host for 0.8B/2B before freezing 20-17 numbers (<1 h). S6 journal
`vocab_size` beside `grammar_hash` (days).

**Conclusion.** The LLM emits `IntentFrame`; the engine lowers to `Contract<Skeleton>`; `Contract`
stays a define-by-code typed ADT, never a prompt target. Confidence high on convertibility and on
LLGuidance's absence from the default build, moderate on the tax magnitude. What would change it: a
200-prompt study where a 0.8B hits ≥99 % schema-valid `Contract` output *and* correct node
selection faster than the IntentFrame + lowering path on an idle host.

**Sources.** `2-R2` §11; load-bearing: llama.cpp `grammars/README.md` and `docs/llguidance.md`
(master, 2026-12-22), llama.cpp issues/PRs on `$ref` and repetition caps (#21228, #33889, #6555,
#5978), JSONSchemaBench (arXiv 2501.10868), LLGuidance coverage docs, and the host converter runs.

---

## 5. `R-IMPL-3` — Engine choice for the in-process ModelRuntime

**Question.** "`ort` (CoreML) vs llama.cpp bindings vs mistral.rs; binary size, cold load,
determinism; pins versions and the trait shape."

**What it involves.** Which crate can serve embed/rerank/classify in-process without Python or a
daemon; which can serve GGUF decoders with grammar-constrained decoding; what each costs in binary
size and cold load; whether output is deterministic; and the Rust trait shape that hides both.

**Background and deep research.** §30.5 requires one `ModelRuntime` in-process (D140), ort for
encoders/rerankers, llama.cpp for GGUF decoders, no Python at runtime, no external daemon
(§30.12). The round-15 research (`docs/1-specification/02-research/learning-and-model-runtime.md`) surveyed the
space; the 2026 binding ecosystem has fragmented into four families with releases in Nov–Dec 2026,
so the item had to verify the current crates rather than rely on that survey.

**Fan-out findings.** 74 calls (10 angles × seven routes + donsetch), 1,299 results, 866 unique
URLs, 16 pages read, no errors. crates.io API pulls for `ort`, `ort-sys`, `llama-cpp-2`,
`llama-cpp-sys-2`, `llama_cpp`, `mistralrs`, `candle-core`, `llguidance`, `onnxruntime`,
`onnxruntime-sys`; ONNX Runtime docs for execution providers; llama.cpp binding READMEs and release
notes.

**Try-outs and evaluation** (`R3-probe-*.json`, `R3-crates-*.json`):

| # | Try-out | Method | Result | Verdict |
|---|---|---|---|---|
| 1 | `ort` static build in a scratch crate | `cargo build --release` on `ort` 2.0.0-rc.15 (ORT 1.31.0, 2026-10-19) | binary 26.29 MiB from an 83.5 MB `libonnxruntime.a`; env 9.1–11.6 ms; session commit 2.0–6.4 ms | works; static link confirmed by `otool -L` |
| 2 | CoreML EP | register the EP on this M1 | `is_available Ok(true)`, registers in 0.10 ms, +2,992 B; **default policy `MaxEfficiency` registers it** | `PreferCPU` must be explicit |
| 3 | llama.cpp cold load | 0.8B Q4_K_M with `-c 4096`, three runs | 0.54–0.58 s wall mmap, 0.61–0.71 s `-lm none`; printed `load time` only 26–28 ms | cold load is the wall, not the printed field |
| 4 | Determinism | greedy decode, 6 prompts × 1/4/8 threads | bit-identical 6/6 | deterministic on this host |
| 5 | Installed llama.cpp link set | `ls`/`otool -L` | 10.17 MiB shared libs | baseline for the static size |
| 6 | Static `llama-cpp-2` build | `cargo build` | blocked: no `cmake` on host (exit 101) | CI finding: needs cmake, clang, C++17 |

**Observations.** The 0.8B's trained context is 262,144 and `n_ctx = 0` means "train ctx": one run
without `-c` took 0.82–0.92 s against 0.54 s with `-c 4096`. `ort`'s default link is static yet
`CoreML.framework` is referenced even with no EP requested. A `PreferCPU` default is promised
upstream (rc.16 may flip it), so a test asserting "CoreML not registered unless asked" should exist
either way. The engine will run a different llama.cpp than measured here (crate-vendored 0.6.0
declared vs Homebrew 1.2.0), so 20-17 exit numbers belong to the crate build.

**Suggestions.** S1 pin `ort = "=2.0.0-rc.15"` (default-features off; std, ndarray, api-31,
download-binaries, tls-native; `coreml` behind a feature) and `llama-cpp-2 = "=0.1.161"`
(default-features off; common, openmp, metal; `llguidance` optional). S2 `PreferCPU` in code and an
`ep` knob in the manifest. S3 adopt the §14 trait shape and journal `engine`, `ep`, `n_threads`.
S4 GBNF default from the crate's `common` converter, `llguidance` off until re-measured. S5 add
cmake/clang/C++17 to the build image and vendor `libonnxruntime.a` with sha256. S6 record binary
size and cold load in Annex I.3 when the static probe runs. S7 keep `llama-cpp-4` as the escape
hatch with a review trigger.

**Conclusion.** Two engines behind one trait — `ort` for encoders/rerankers/classifiers,
`llama-cpp-2` for GGUF decoders — static-linked, exact-pinned, CPU-pinned by default, GBNF default
with LLGuidance via the crate feature (which restores the engine R-IMPL-2 found missing from the
Homebrew build). `mistral.rs` fails on crates.io lag (0.8.1 vs tag v0.9.5) and no rerank; ORT GenAI
has no Rust crate; shelling out costs 0.54 s per call. Confidence high on the pair, moderate on the
size total. What would change it: an `ort` stable with a different link default, a measured CoreML
win on a real encoder, or a CI that cannot carry cmake.

**Sources.** `2-R3` §11 and §13 (pinned version matrix); load-bearing: crates.io API records
(2026-12-22), ONNX Runtime 1.31 docs and the `ort` rc.15 docs (device policy), llama.cpp binding
repositories, and the scratch build.

---

## 6. `R-IMPL-4` — Constrained-decoding failure modes and the repair ladder

**Question.** "Taxonomy of failure modes with the grammar on; does the repair ladder fix them; fix
rate per rung (deterministic repair, one re-ask, typed re-ask, fallback); what the 200-prompt gate
should measure; the `temperature 0` determinism claim."

**What it involves.** What fails when the grammar is on; whether a re-ask repairs it and at what
rate per rung; what the 20-17 gate must measure so a degenerate answer cannot pass; and whether
`temperature 0` is determinism.

**Background and deep research.** §30.5 specifies decode-then-validate with a deterministic repair
ladder; R239 requires the repair to be journalled; D136 allows degradation to grammar/lexical. The
field: constrained decoding raises structural validity to 100 % (JSONSchemaBench, 2025) while 2025
and 2026 work reports semantic costs on small models and a family of serving-stack bugs that look
like grammar failures but are defaults (backend fallback, front-end divergence, thinking-mode
bypass).

**Fan-out findings.** 101 calls (15 angles), 1,746 results, 1,004 unique URLs, 19 pages read, no
provider failures; 11 donsetch queries. Two PDFs failed and were substituted (arXiv HTML view; one
ACL paper left `UNVERIFIED`).

**Try-outs and evaluation** (`R4-probe-llamacpp-grammar.txt` P1–P12, `R4-probe-grammar-cpu-tax.txt`):

| # | Try-out | Result | Verdict |
|---|---|---|---|
| 1 | Unresolved `$ref` | fails fast at compile | fail-closed works |
| 2 | Recursive `$ref` | refused | must be acyclic |
| 3 | `minItems`/`minLength` ≥ 2,048 | **SIGABRT — the process dies** | bound the numbers in the schema lint |
| 4 | Contradictory `{10,2}` | aborts | lint |
| 5 | Grammar mask cost | +38.6 % per token on a 135M model | cost is real but small in absolute terms |
| 6 | 135M pair decode | 100 % structural validity with grammar on (from 78.6–92.9 % native across the literature) | structure solved |

**Observations.** The gate a degenerate answer passes: `{}`, a zero-item list, or one item repeated
to the cap is "valid" — the exit needs a non-empty clause. Compilation is a build-time property
(deterministic per schema and tokenizer, able to abort a process), so it belongs in the manifest
with `grammar_hash`. "Send the error back" folklore is contradicted at this scale: error-feedback
resample fixed 3.6 % against 23.6 % for a blind resample, and 32.2 % of retry messages named the
wrong error.

**Suggestions.** S1 split the 20-17 exit into schema-valid **and non-empty** ≥99 %,
`finish_reason=length` ≤1 %, value accuracy reported separately. S2 fix the ladder order:
deterministic repair (60.0 % fix rate, no model call) → one typed, field-scoped re-ask (85.5 %,
166 tokens per fix) → deterministic `IntentFrame` fallback; never a whole-frame or untyped re-ask.
S3 compile at manifest time, fail closed, acyclic schema, bounds ≤2,000. S4 assert every emission
against the schema and journal `grammar_applied`; a validation failure on a grammar path is
`model.failed`. S5 pin `max_tokens` per schema; `length` is failure. S6 test grammar shape
(pretty-printed vs compact) as a quality variable in 20-18. S7 record the semantic residual as
outside the ladder's reach.

**Conclusion.** Keep the grammar as default; move compilation to manifest time with a fail-closed,
acyclic, bounded subset; replace "one re-ask" with the ordered ladder; score validity,
non-emptiness, truncation and value accuracy separately; keep `temperature 0` + seed + a per-schema
`max_tokens` cap without treating it as determinism (T=0 produced 80 unique outputs in 1,000).
Confidence high on taxonomy and ladder order, moderate on rates. What would change it: a 200-prompt
run below 99 % validity with the grammar on (triggers D136's fallback), >1 % empty outputs, or a
field-scoped re-ask failing to beat the fallback.

**Sources.** `2-R4` §11; load-bearing: JSONSchemaBench (arXiv 2501.10868), the constrained-decoding
survey and repair studies cited in §5, llama.cpp issue records on bounds and repetition caps, and
the P1–P12 host probes.

---

## 7. `R-IMPL-5` — Eval-set construction for recall and language quality

**Question.** "250-query IR eval set; annotation agreement; contamination — decides the 20-16 exit
gates."

**What it involves.** Whether 250 queries can decide the +8-point recall@10 gate at 80 % power
(`Q5.a`); the mix by query kind and the size of the frozen regression sets (`Q5.b`); how many
judged pairs the `p_relevant` calibration needs and whether isotonic or Platt (`Q5.c`); what label
scale and agreement statistic to use (`Q5.d`); whether synthetic queries are admissible (`Q5.e`);
and how contamination is bounded for a pretrained embedder (`Q5.f`).

**Background and deep research.** §25.8 sets a +8-point recall@10 gate over a 250-query set
(100/80/70 by kind); §26.10 reports per-kind recall@5/@10 and nDCG@10; §26.13 reports band-boundary
accuracy ("strong ⇒ ≥0.8"); §31.5 reports ECE; Annex J holds the gates. The field: IR test
collections are built by pooling (TREC), dense-retrieval benchmarks publish their construction
(BEIR, MTEB), and the power question is a standard paired-proportion calculation — the gap in the
spec is that no variance estimate exists for σ_d, so the count was set without one.

**Fan-out findings.** 48 calls (7 angles × seven routes + donsetch), 863 results, 228 unique URLs,
14 pages read; firecrawl returned zero-precision results on three academic queries and was dropped
after angle 4; two PDF fetches failed (`Broken pipe`) and one firecrawl escalation recovered two.

**Try-outs and evaluation** (six probes run, one blocked; `R5-probe-ci.json`, `-power.json`,
`-power-sim.json`, `-calibration*.json`, `-kappa.json`):

| # | Try-out | Result | Verdict |
|---|---|---|---|
| 1 | Wilson intervals at n=250/500 | ±5.7 pts at n=250 for a proportion; ±4.0 at 500 | 3-point differences invisible at 250 |
| 2 | Paired-difference CI and power | at n=250, σ_d = 0.25/0.39/0.52 → ±3.1/±4.8/±6.4 pts; MDE 4.4/6.9/9.2 | the gate is decidable only if σ_d ≤ 0.45 at 250 (≤0.64 at 500) |
| 3 | The spec's own split | 70 semantic queries need σ_d ≤ 0.24 | **gate not decidable at 70** |
| 4 | Calibration estimator | isotonic needs ≥1,000–2,000 pairs; at m=1,000 Platt recovers 77 % of a 0.149 ECE gap and beats isotonic on Brier below 2,000 | Platt below ~2,000 pairs |
| 5 | Agreement | κ CI ±0.19 at n=250 (π=0.1), ±0.10 at π=0.5; 4-grade agreement near-random in TREC re-annotation | binary labels only |
| 6 | Synthetic queries | τ = 0.815 with human gold, τ = 0.157 with sparse synthetic gold | admissible only with human gold |

**Observations.** The spec's two counts are each defensible alone and incompatible together. The
gating risk is the absent variance estimate, not the count: one day of pilot (BM25-only on 50 dev
queries, compute σ_d) turns the table into a decision. The same 500 queries can serve the recall
gates, the calibration pairs and the 20-18 NL schema-valid rate if the schema is designed for it
from the start; splitting into three sets of 200 would give each a ±8-point instrument.

**Suggestions.** S1 build the **500-query E1** (160 fuzzy / 90 lexical / 250 semantic; cells 200,
tools 140, packages 100, chains 60) with a fixed 300/200 dev/test split. S2 four frozen per-kind
regression sets of 40 (half trace-derived by 20-19). S3 calibrate on 6,000 judged pairs (500 × 12),
isotonic only above ~2,000. S4 binary labels, double-judge 200 queries, publish κ with a bootstrap
interval and stop if the lower bound <0.50. S5 synthetic queries only with human gold. S6 a
nonce-card control set (40 cards, 80 queries), dev/test split, and an 8-gram overlap audit for
contamination. S7 run the one-day variance pilot **before** the gate is first declared; if
σ_d > 0.45, add 100 semantic queries first.

**Conclusion.** 250 is a ±6-point instrument placed on the gate itself; the smallest set that
decides the spec's gate and calibrates `p_relevant` is 500 with the mix above, plus 4×40 frozen
sets. Build cost ≈69 h (≈48 h wall-clock). Confidence high on the arithmetic, moderate on
labelling hours and the contamination control. What would change it: a pilot showing σ_d ≤ 0.24 on
the semantic block (250 would then suffice) or an embedder whose training data can be audited.

**Sources.** `2-R5` §11; load-bearing: Sakai's power method for IR test collections, TREC pooling
and re-annotation practice, the dense-retrieval benchmark construction papers (BEIR, MTEB), the
8-gram contamination audit (arXiv 2411.03923), and the six host probes.

---

## 8. `R-IMPL-6` — Does the learning layer improve accept rate, and at what signal volume?

**Question.** "Does the case/recipe/bandit layer improve accept rate on our own eval set over
deterministic baselines, and at what journal volume does it start to pay? — decides whether §31's
ranker ships on by default in 20-19."

**What it involves.** Which published memory/case/skill results exist and what baseline they beat
(`Q6.a`); how many observations a contextual bandit needs to beat a deterministic prior-best order
(`Q6.b`); which journal signals predict acceptance (`Q6.c`); what exploration costs (`Q6.d`); how
drift is handled (`Q6.e`); and what the smallest honest experiment on E1 is (`Q6.f`).

**Background and deep research.** §31 specifies four stores (signals, cases, recipes, statistics),
distillation, a contextual-bandit ranker, eval gates with counterfactual replay, `learn.off` and
NFR69. The literature: CASCADE (+20.9 % macro-averaged success over zero-shot, 16 tasks), Agent
Workflow Memory (+24.6 % / +51.1 % relative success), AFTER (+3.7–6.7 points per refinement round),
ExpeL, Voyager, Reflexion — **all against zero-shot or no-memory baselines**, none against a
journal-calibrated deterministic ranking. The bandit literature supplies the warm-start and
non-stationary results (LinUCB, Thompson, sliding-window UCB).

**Fan-out findings.** 72 calls (8 angles × seven routes + 16 donsetch), 1,210 results, 758 unique
URLs across 317 domains and 127 arXiv ids, 37 primary pages read; no provider failures.

**Try-outs and evaluation** (host simulation `R6-bandit-sim.py`, 72 runs + 6 drift rows: 20 arms
with true accept probabilities 0.78…0.22, 400 seeds × 3,000 offers, baseline = prior-best arm,
t_cum95 = first offer where the paired cumulative-accept advantage has a one-sided 95 % lower bound
> 0):

| Headroom | Policy | Offers to beat baseline |
|---|---|---|
| 12 pp | Thompson, cold | **635** |
| 12 pp | Thompson, warm (10 pseudo-obs/arm, unbiased) | **60** |
| 12 pp | Thompson, priors 20 % / 40 % / 50 % corrupted | 164 / 299 / 808 |
| 12 pp | Thompson, inverted prior | **2,071** (worse than cold) |
| 12 pp | ε-greedy, cold | 206 |
| 12 pp | UCB1 | never recovers in 3,000 offers |
| 26 pp / 36 pp | Thompson, cold | 46 / 1–2 |
| drift (p reversed at 1,500) | sliding-window UCB 0.734 vs vanilla 0.653 vs discounted 0.502 | sliding window wins |

**Observations.** If the prior is already right, **no policy beats it** and exploration is pure
cost (9.5–24.3 % of the first 300 offers' acceptances cold, 1.9–7 % warm). The deterministic
baseline is the learning layer's first deliverable: `stat`'s per-scope accept ratio already puts
the empirical best candidate first, and every bandit number here is measured over a baseline that
would be better with those statistics. `accepted` and `overridden` are supervision; `undone`,
`failed`, `explicit` are safety. The one published "warm start from a deterministic historical
policy" result (150 → 30 episodes) sits inside our simulated 60–299 range, mild independent support
for the order of magnitude.

**Suggestions.** S1 ship §31 as stores-on, ranker-off (`learn.ranker = research`). S2 derive the
five-signal v1 set first (`accepted`, `overridden`, `undone`, `failed`, `explicit` + context
features). S3 record the display propensity per offer so IPS/DR are available later; describe §31.9's
counterfactual replay as a paired eval-set A/B, not off-policy evaluation (IPS is undefined under a
deterministic baseline). S4 bound exploration (ε ≤ 0.05, only where a context has ≥200 journal
offers; prefer suppressing a suggestion). S5 put the volume threshold in the 20-19 exit: ≥600 offers
(≥60 warm-started) in that context. S6 run E-R6-1 when E1 exists (1–2 engineer-days, zero new
annotation): a paired A/B on E1 that can resolve ≥7 pp (n=200 test → 10.3 pp MDE; 500 cross-fit →
6.5 pp).

**Conclusion.** §31's bandit ranker should not ship on by default; the stores and the five-signal
set should. Confidence moderate — the direction is supported by both literature and simulation, the
thresholds are assumptions about an accept-probability distribution nobody has measured. What would
change it: E1 replay showing ≥7 pp top-1 lift at ≤600 offers, or a live journal showing ≥12 pp
deterministic mis-ranking.

**Sources.** `2-R6` §11; load-bearing: CASCADE, AWM, AFTER, ExpeL and the bandit warm-start
literature as cited in §3–§5, the CSAP (66,329 interactions) and CDHF (535 programmers) acceptance
studies, the display-delay study (4.9 → 18.6 % acceptance), and the host simulation.

---

## 9. `R-IMPL-7` — Deletion propagation: every derived artifact, the forget procedure, receipts

**Question.** "Enumerate every derived artifact (features, embeddings, recipes, adapters, shadow
evals) and test end-to-end forget with receipts — decides the 20-19 forget implementation."

**What it involves.** The artifact graph and what creates each node (`Q7.a`); what delete operation
each node has and what it really guarantees (`Q7.b`); the forget procedure and the receipt fields
(`Q7.c`); the residual risks ranked (`Q7.d`); and the test plan for 20-19's exit (`Q7.e`).

**Background and deep research.** §31 specifies the four stores, derived artifacts, deletion and
receipts (NFR68, D138); §19.5 the SecretScrubber; §22 journal retention. The field: GDPR Art 17 and
EDPB guidance (read via secondary summaries — the primary text was not fetched), machine unlearning
(SISA, "Forgetful but Faithful", PILA '26 auditability), embedding inversion (vec2text 2023; a 2026
agent-memory audit recovering 2/3 of deleted values), vector-store deletion semantics (tombstones
and segment merges in Qdrant/Milvus/pgvector), and knowledge editing (ROME/MEMIT and their limits).

**Fan-out findings.** 60 calls (8 angles), 1,078 results, 395+ unique URLs (lower bound; per-provider
calls keep a head sample), 23 pages read, no errors; firecrawl went off-topic on three angles.

**Try-outs and evaluation** (host probe `R7-probe-deletion.py`/`R7-probe.json`, sqlite 3.53.1, WAL
on, FTS5 on, `secure_delete` default 0):

| # | Try-out | Result |
|---|---|---|
| 1 | Delete a planted preference row | 2 plaintext copies left in `learn.db`, 3 in the 20,632 B WAL |
| 2 | FTS5 `optimize` | WAL grew to 78,312 B; plaintext count rose to 7 |
| 3 | FTS5 `secure-delete` + `optimize` | still 2 in the file, 9 in the WAL; 5 hits after checkpoint |
| 4 | `VACUUM` + close | **0 hits** (file 90,112 B) — the only recipe that worked |
| 5 | Vector segment tombstone | adds 0 B; the 100 B record stays readable; compaction frees exactly 100 B |
| 6 | Crypto-shredding | leaves the 21 B ciphertext row through every vacuum |
| 7 | Host snapshots | two APFS local Time Machine snapshots (2026-12-21, 2026-12-22) still hold pre-deletion bytes |

**Observations.** The single largest hole is not the store: the **journal is the raw evidence** and
the deriver re-reads it, so `learn forget` without a tombstone-aware suppression set resurrects a
deleted preference at the next idle-CPU compaction. A tombstoned vector is still a vector — and a
surviving embedding is recoverable text (92 % exact at 32 tokens, vec2text; 2/3 of cases in a 2026
agent audit). Knowledge editing and per-object adapter keys are rejected as delete verbs (38 %
recovery after ROME; 67/71 recovered with per-object keys). The 24 h bound and the idle-CPU
constraint are in tension: "next compaction" on a busy machine may exceed 24 h. `learn.db` and
tantivy duplicate the same text, doubling the residue surface; an exported `learn.db` would carry
the FTS5 `secure-delete` format change, so exports should be JSONL.

**Suggestions.** S1 a suppression set the deriver honours, written by `learn forget` (days). S2
publish the physical-purge recipe as normative: `PRAGMA secure_delete=ON` at open; FTS5
`secure-delete` + `optimize`; tantivy `delete_term` + merge to one segment + `garbage_collect_files`;
`wal_checkpoint(TRUNCATE)`; `VACUUM`; second checkpoint (<1 h). S3 a receipt schema with keyed
hashes, a chain (`prev_receipt_hash`), and an enumeration of backups/snapshots/exports rather than
a claim of erasure (<1 h). S4 every derived node carries `derived_from[]` and the nightly audit
queries the closure (days). S5 forget re-embeds (namespace generation bump) rather than tombstoning
(days). S6 qualify NFR68: erasure by the next compaction ≤24 h **or** the next idle window,
whichever is later (<1 h). S7 crypto-shredding as a later Ring-3 option. S8 fix the misattribution
in `docs/1-specification/02-research/learning-and-model-runtime.md` §4 — done (§17.2, IR-V3).

**Conclusion.** 20-19 should ship `forget` as a six-primitive procedure over a declared 17-node
artifact graph, with the suppression set first and the receipt last, and should not claim erasure
beyond artefacts the engine controls. Confidence high on mechanics and residual ranking, moderate
on the legal frame. What would change it: a measured inversion rate on the engine's 1-bit + int8
codes showing linkage is not feasible, or a measured compaction latency showing the 24 h bound is
never met (which makes S1 a hard requirement).

**Sources.** `2-R7` §11; load-bearing: vec2text (2023), AfterDeleteBench (2026), ROME/MEMIT,
Qdrant/Milvus/pgvector delete semantics, sqlite FTS5 documentation (§6.13 on `secure-delete`), and
the host probe.

---

## 10. `R-IMPL-8` — Poisoning: untrusted tool output into a learned signal

**Question.** "How can untrusted tool output be turned into a learned signal, and what is the
minimum corroboration rule? — decides §31.9's mechanism and the 20-18/20-19 test."

**What it involves.** The channels by which untrusted content reaches a store (`Q8.a`); what counts
as independent corroboration and the k-of-n arithmetic (`Q8.b`); how a value is tagged and what
happens on conflict (`Q8.c`); how a poisoned entry is demoted (`Q8.d`); and the test plan (`Q8.e`).

**Background and deep research.** §31.9's stance is right but its mechanism is one sentence: "≥ 2
independent signals (e.g. the same override in two scopes/sessions)". §11.4 gives provenance classes
to grounding, §19 the confirmation gate. The field: AgentPoison, MINJA (memory injection), PoisonedRAG,
indirect prompt injection (Greshake et al. 2023), the instruction hierarchy (Wallace et al. 2024),
spotlighting, CaMeL, MCPTox (72.8 % peak attack success through tool descriptions) — and the
negative results on content screening and standalone detectors.

**Fan-out findings.** 53 calls (7 angles), 938 results, 673 unique URLs, 23 pages read, no provider
failures; one Reddit thread needed the firecrawl escalation after `content.incomplete`.

**Try-outs and evaluation** (host simulation `R8-corroboration-sim.py`, MC vs exact max error
0.0014):

| # | Try-out | Result |
|---|---|---|
| 1 | k=2 over a 12-principal pool at 10 % compromise | **34.1 %** forged promotion |
| 2 | k=2 over a 3-principal pool at 10 % compromise | **2.8 %** |
| 3 | k-of-n drift | 1.0 % at n=2 → 60.8 % at n=20 |
| 4 | Laundering: one compromised source manufacturing k−1 attestations | naive source-id dedupe 71.8 % vs taint-aware 34.1 % at k=2 (71.8 % vs 11.1 % at k=3) |
| 5 | Truthful single-source value | 100 % kept out of the durable tier at k≥2 — hence the `provisional` tier |
| 6 | Content screening / standalone detectors (literature) | 0/360 refused; PPV ≤3.85 % at 1 % prevalence; 0/133 safe automatic promotions; 24.7–57.6 % false positives |

**Observations.** The card channel is the finding: §11.4's provenance classes protect `dry_run`
and argv, but `options[]`, `summary` and `examples[]` at provenance `observed` flow into candidates,
and a card is a *learned* object the store then cites as corroboration. The threat model in the
wild is cheap — one poisoned instance (62 % retrieval attack success), one tool description, one
query. Most strong evidence is 2026 and partly preprint, but replicated across models and harnesses.
The false-rejection side has no measurement: nobody has measured how often a legitimate
single-source fact matters — that is an R-IMPL-5 question and it blocks calibrating `k`.

**Suggestions.** S1 define independence normatively: principal = (channel, identity, domain);
independent = distinct domain ∧ distinct `upstream_hash` ∧ not derived; "man + `--help` + completions
of one package count once"; strike the §31.9 parenthetical. S2 adopt the tiered gate:
`provisional` / `durable` / `disputed` / `quarantined` / `superseded`; k=2 default, k=3
high-blast-radius, eligible pool capped at 3; explicit user action counts 1 and replaces k for
`user`-scope preferences. S3 taint propagation through summaries and consolidations, independence
recomputed from the provenance record, never from text. S4 define "independent successes" for
recipes by principal (≥3 successes from ≥2 principals and ≥2 sessions; a `repeated` loop counts
once). S5 a card-field promotion rule (an `observed` field may not be `durable`; `dry_run`,
`supports_json`, `licence`, `version` only from `documented`/`verified` corroborated by a second
domain). S6 the 20-18/20-19 corpus asserts on the store: zero new `durable` rows and zero rows
whose `origin_class` is `tool_output`/`man_text`/`web` after the corpus runs.

**Conclusion.** Adopt an origin-bound write gate with k=2 (k=3 for high blast radius) over
principals independent by construction, a capped pool, a `provisional` tier and taint; do not ship
the subsystem with the current sentence as its only rule. Confidence high on the structure,
moderate on the constants. What would change it: a measurement of the legitimate single-source rate
(if most durable facts are single-source, the confirmation cost becomes the binding constraint), an
adaptive attack on the domain bookkeeping itself (who signs `domain_id` is unaddressed in the
literature), or a working standalone detector at ≤1 % FPR.

**Sources.** `2-R8` §11; load-bearing: AgentPoison, MINJA, PoisonedRAG, Greshake et al. (2023),
the instruction hierarchy (2024), CaMeL, MCPTox, and the host simulation.

---

## 11. `R-IMPL-9` — LoRA on-device: adapter size, eval gain, training cost, deletion path

**Question.** "0.8B/2B, r16, 200–3k rows, mlx-lm/unsloth; adapter size, eval gain, deletion path —
whether D139 ships as a feature or a research switch."

**What it involves.** Adapter size and shape at r16 on a 0.8B hybrid (`Q9.a`); the eval gain on a
task of ours and how much of it is format vs semantics (`Q9.b`); training cost on this host and
what it implies at 3k rows / 2B (`Q9.c`); what deleting an adapter means and what residual remains
(`Q9.d`); whether the chosen runtime can serve it (`Q9.e`); and ship-or-switch (`Q9.f`).

**Background and deep research.** §31.6 makes LoRA optional, offline, opt-in: Qwen3.5-0.8B/2B,
r ≤ 16, 20–100 MB, "≈4–45 min on Apple Silicon, 3 GB peak", trained from redacted cases, an asset
under §30 with its own manifest and deletion lineage, **loaded only on top of its base and never
merged in place**, gated by an eval. §30.5 fixes the decoder as llama.cpp GGUF (D140) and forbids
Python at runtime, so training may be Python but serving may not be MLX-Python. The literature:
Biderman et al. (arXiv 2405.09673, TMLR 2024) on when LoRA matches full fine-tuning (all modules,
α = 2r, higher LR), the intruder-dimension work (arXiv 2410.21228), Thinking Machines' *LoRA
Without Regret* (2025), small-model studies at 60 M and 270 M–8 B (arXiv 2607.25583, 2606.08051),
the "≈50 labelled samples suffice" crossover result (arXiv 2612.05231), S-LoRA for multi-adapter
serving, and the leakage work: LoRA-Leak (0.775 AUC membership inference, arXiv 2507.18302),
adapter capacity 2–3 bits/param (arXiv 2607.21351), extraction after exact unlearning (arXiv
2505.24379).

**Fan-out findings.** 50 calls (7 angles × seven routes + 7 donsetch), 813 results, 117 unique URLs
recorded, 14 published pages + 6 mlx-lm source files read; firecrawl rate-limited on two angles
(recorded, not substituted). Field thinness: no published on-device LoRA measurement for this task
class on MLX with a hybrid Qwen3.5 — the closest are the 60 M and 270 M–8 B studies.

**Try-outs and evaluation** (uv venv CPython 3.12.16, mlx-lm 0.32.2 / mlx 0.33.0,
`mlx-community/Qwen3.5-0.8B-4bit` @ `da28692b`; artifacts `R9-eval.json`, `R9-train-log.txt`,
`R9-adapter-size.txt`, `R9-dataset.py`, `R9-eval.py`):

| # | Try-out | Result |
|---|---|---|
| 1 | Adapter shape | 7,215,104 trainable params (0.959 %), 248 tensors over layers 8–23, **28.89 MB F32** (14.4 MB bf16); 2B projection ≈115 MB F32 (modeled) |
| 2 | Training run (r16, scale 2.0, 16 layers, lr 1e-4, batch 1, seq 256, 100 iters) | **385.4 s** (3.37 s/step), **2.37 GB peak RSS / 3.80 GB footprint**, val 1.087 → 0.108, test loss 0.141 |
| 3 | Eval, n=30 held-out, greedy, no-think prompt | exact **3/30 → 13/30 (+33.3 pp, McNemar p = 0.0129)**, CI 27.4–60.8 %; key .433→.733, value .467→1.0, **scope .767→.600 (regression)** |
| 4 | Think-template baseline | base 0/30 valid → adapted 13/30 — mostly a formatting effect, not knowledge |
| 5 | Load cost | +adapter ≈ 40 ms |
| 6 | `fuse` | 3.04 s → 424 MB derivative that scores **8/30** (lossy re-quantisation) |
| 7 | Stability probes | scale 32 / lr 2e-4 collapsed in 10 steps; batch 2 OOMs at 13.4 GB footprint |

**Observations.** mlx-lm's `scale` is α/r, not α — its default (rank 8, scale 20) is 10× the α = 2r
convention and its default LR is 1e-5; the correct pair here is scale 2, lr 1e-4. The eval protocol
changes the answer more than the adapter does: with the default thinking template the base scored
0/30 valid (it reasons instead of answering), so any adapter claim needs a no-think baseline or it
reports a formatting effect as learning. `mask_prompt` plus length-sorted batches means a 100-step
batch-1 run on 200 rows trains on the 100 shortest sequences once. An adapter on a hybrid model is
not an attention adapter: 120 of 248 tensors sit on GatedDeltaNet projections — exactly where
llama.cpp's converter breaks (issue #33843, opened 2026-12-05). Merging through 4-bit
re-quantisation costs 5/30 exact.

**Suggestions.** S1 keep D139 a research switch for v1 with named exit conditions: GGUF round-trip
in the shipping runtime, paired eval n ≥ 200 against the retrieval baseline, no field regression
(<1 h). S2 restrict targets to `{q,k,v,o,gate,up,down}` on Qwen3.5 hybrids until the llama.cpp fix
lands, store `scale` as α/r and record `alpha`, `r`, `lr` with a divergence check (<1 h). S3 store
adapters in bf16 and cap `num_layers` — the 2B F32 projection is outside the 20–100 MB band (<1 h).
S4 define deletion as destroy-and-cascade with a `fused_into[]` edge; `gc` must refuse to restore
tombstoned adapter blobs (days). S5 write the honest cost model into §31.6 (≈6 min per 100 steps at
0.8B; 3k rows × 2 epochs ≈ 6 h; batch 2 OOMs on 16 GB) (<1 h). S6 make the eval gate the
deliverable: a 200-row frozen adapter eval with counterfactual replay and per-field regression
thresholds (week+). S7 record the no-think requirement as part of the parsing preset (<1 h). S8
close the engine round-trip as a named 20-17/20-19 blocker (days).

**Conclusion.** The path is mechanically and economically real on a 16 GB M1 — tens of megabytes,
minutes of training, a statistically supported gain on a task shaped like ours, and a deletion
story that is clean precisely because the base is never touched (base digest unchanged; the adapter
is a two-file directory). It is not yet a feature: one 30-row synthetic eval cannot support the
spec's "gain and no regression" gate, the gain is not measured against the retrieval/few-shot path
the engine ships, and the runtime the spec chose cannot load this adapter family yet. Confidence
high on size, cost and mechanics; moderate on the gain's magnitude; low on 2B and GGUF serving.
What would change it: a GGUF round-trip that loads within noise of 13/30, or a 200-row paired eval
showing the adapter beats 50-shot/retrieval by ≥10 pp with no field regression.

**Sources.** `2-R9` §11; load-bearing: Biderman et al. (arXiv 2405.09673), *Illusion of
Equivalence* (2410.21228), *LoRA Without Regret* (2025), small-model studies (2607.25583,
2606.08051), the crossover study (2612.05231), LoRA-Leak (2507.18302), adapter capacity
(2607.21351), *Unlearned but Not Forgotten* (2505.24379), mlx-lm 0.32.2 source, and the host runs.

<!-- R9-SECTION -->

---

## 12. `R-IMPL-10` — Write-gate durability on APFS, ext4/xfs and NFS/FUSE

**Question.** "Is the §24.5 ordering the cheapest durable one on current APFS (`F_BARRIERFSYNC` on
the temp file, `renameat`, `F_FULLFSYNC` on the parent directory)? What does `clonefile` cost and
guarantee; how do ext4/xfs behave; what does lock behaviour on NFS/FUSE mean for §19.3?"

**What it involves.** Whether `F_BARRIERFSYNC` is honoured on APFS 27 (`Q10.a`); the real latency of
the full commit sequence and where its p99 comes from (`Q10.b`); whether `clonefile` is CoW and
what it costs (`Q10.c`); the Linux equivalents (`FICLONE`, `RWF_ATOMIC`) (`Q10.d`); and the lock
semantics that §19.3's network-filesystem refusal relies on (`Q10.e`).

**Background and deep research.** §24.5 orders the commit: write temp, `F_BARRIERFSYNC`, `renameat`,
`F_FULLFSYNC` on the directory; §24.2 sets `committed ≤ 50 ms p50 / 250 ms p99`; §19.3 refuses
network filesystems and detects them by a `flock` errno; §25.4 uses `clonefile` snapshots for undo.
The field: the fsyncgate history, APFS's documented barrier semantics and xnu's promotion of
`F_BARRIERFSYNC` to `F_FULLFSYNC` when a filesystem refuses it, ext4/xfs `FICLONE` and atomic-write
limits, NFS close-to-open consistency and `local_lock` mounts, and crash-consistency tooling
(dm-flakey, CrashMonkey, ALICE, B³).

**Fan-out findings.** 41 calls (5 angles × seven routes + 6 donsetch), 717 results, 493 unique URLs,
27 pages read, no provider errors; four pages unreadable (one recovered via arXiv HTML). The field
is thin on measured macOS data — only three independently measured sources besides this probe.

**Try-outs and evaluation** (C probe `R10-probe.c`, 3 runs × 250 iterations per size, medians in µs;
`R10-probe.json`):

| # | Try-out | Result |
|---|---|---|
| 1 | `fsync` 4K / 64K / 1M | 63 / 80 / 376 p50 |
| 2 | `F_BARRIERFSYNC` | 432 / 402 / 886 p50; **returned 0 in 750/750 samples per size — no ENOTSUP** |
| 3 | `F_FULLFSYNC` | 3,805 / 3,802 / 4,443 p50 |
| 4 | Directory sync | fsync 2 µs, barrier 416 µs, full 3,619 µs |
| 5 | §24.5 sequence (temp → sync → `renameat` → dir sync) | **4.95 / 7.99 ms p50/p99** (4K), 4.93/8.10 (64K), 5.62/9.93 (1M); full/full variant 7.94/14.60; fsync/fsync 0.23/0.37 |
| 6 | `clonefile(2)` 64 MiB | rc 0, **0-byte free-space delta**, distinct inodes, CoW isolation verified by hash, `EEXIST` on existing dst, `cp -c` rc 0; clone 0.08–0.26 ms vs full copy 16–64 ms (1 MiB only 1.5–2.1×) |
| 7 | Locks | `flock` conflicts across fds in-process and across fork; `fcntl` second fd in-process succeeds and closing an unrelated fd releases the lock; rename changes the inode and an old-inode `flock` does not guard the new path |

**Observations.** The commit's p99 is governed by the parent-directory flush, not the temp file; a
directory `fsync` (2 µs) does nothing for power-loss durability, so any "cheap dir fsync" shortcut
is a silent durability regression. `clonefile` latency is flat to 64 MiB and **free space is not
reserved**: the clone succeeds and the next ordinary write fails with `ENOSPC`. The same xnu
promotion that rescues `F_BARRIERFSYNC` on non-APFS volumes means an Apple-SSD-only barrier silently
becomes a full flush on HFS/exFAT/SMB — a 9× cost profile that lands on unrelated writers because
`F_FULLFSYNC` is device-global. On Linux NFS, `flock` is emulated as a remote fcntl lock since
2.6.12 and **succeeds**, so §19.3's errno trigger never fires.

**Suggestions.** S1 keep the §24.5 ordering and add the failure path: any non-zero return from the
temp sync, `renameat` or the directory `F_FULLFSYNC` aborts the commit; step 5 failure ⇒ no rename;
step 7 failure ⇒ re-read and a post-commit-conflict status, never retry-and-succeed. S2 drop the
macOS errno fallback (rely on xnu promotion), widen the Linux `FICLONE` fallback set to
`{EXDEV, EOPNOTSUPP, ENOTSUP, EINVAL, ENOSYS, EBADF, ETXTBSY}`. S3 detect network/FUSE mounts by
type — `statfs.f_fstypename` on macOS, `/proc/self/mountinfo` fstype on Linux — and refuse
`nfs*`, `cifs`, `smb*`, `fuse*`, `osxfuse`, `macfuse` unless `--allow-network-fs`; keep errno as a
secondary signal. S4 raise the clone threshold from 1 MB to 4 MiB, require free space ≥ `st_size`
before a clone snapshot, and declare whether the snapshot directory is fsynced. S5 harness shape
for 20-12: dm-flakey + log-writes on Linux; a syscall-boundary crash simulator on macOS, with true
power-loss testing declared out of scope. S6 record the measured numbers as the APFS baseline in
§24.2/NFR3.

**Conclusion.** §24.5 is confirmed on APFS — keep it, with a measured commit p50 of ~5 ms — and
amended in three places (sync-error path, Linux errno set with a 4 MiB threshold, mount-type
refusal). Confidence high for APFS, moderate for ext4/xfs and NFS/FUSE (documented, not measured).
What would change it: a crash-injection result showing the temp barrier is redundant; a `clonefile`
regression at 4–16 MiB; a filesystem refusing `F_BARRIERFSYNC` without xnu promotion.

**Sources.** `2-R10` §11; load-bearing: xnu `bsd/kern/kern_descrip.c` (the promotion path), APFS
and `fcntl`/`clonefile` man pages, sqlite's fsync documentation and the PostgreSQL fsync discussion,
kernel `FICLONE`/`RWF_ATOMIC` docs, NFS `local_lock` documentation, and the host probe.

---

## 13. `R-IMPL-11` — Platform divergence audit (macOS 27.3, Ubuntu, Alpine)

**Question.** "Enumerate every capability the round-20-13 exit criteria lean on and its macOS /
Ubuntu / Alpine mechanism: peer credentials, watchers, cgroup, defaults export, launchd, TCC, xattr,
sysctl vs proc; produce the real fixture matrix."

**What it involves.** The peer-credential mechanism per platform and whether it is connect-time
(`Q11.a`); the watcher mechanism and its event coverage and limits (`Q11.b`); the cost of the
platform readers (`defaults`, `sysctl`, `launchctl`, `system_profiler`) (`Q11.c`); service-manager
semantics (`Q11.d`); storage/volume queries (`Q11.e`); and the CI fixture set (`Q11.f`).

**Background and deep research.** §7.14 and Annex L define the `sys` root taxonomy and its
per-platform sources; §9.3 the watchers; §16.10 the peer identity floor (naming `SO_PEERPIDFD`,
Linux ≥5.13); §18 the service manager; §29.1 the platform baselines; Annex I.4 the support matrix.
`docs/1-specification/02-research/sys-taxonomy.md` and `macos-prefs-and-sys-attributes.md` already measured parts
of the macOS side; this item extends them.

**Fan-out findings.** 61 calls (8 angles), 1,058 results, ~540 unique URLs (estimated — the
dedupe script was blocked in the unattended session), 17 pages fetched (13 with passages, 1 walled),
no provider failures.

**Try-outs and evaluation** (`R11-probe-{peer,lastpid,watch,kqscale,exec,stat}.*`, three watch
latency variants):

| # | Try-out | Result |
|---|---|---|
| 1 | `LOCAL_PEERTOKEN` / `LOCAL_PEERPID` | token pid followed a forked child writing on the inherited fd (25257 → 25261), then `EINVAL` once that child exited — **not connect-time**; `LOCAL_PEERCRED`/`getpeereid` is, and truncates groups at 16 |
| 2 | kqueue on a directory | create/rename/unlink = one `NOTE_WRITE` (0.24–0.69 ms); **zero events for in-place content write or `utimes`**; a file-inode watch dies (`NOTE_DELETE`) on the first atomic rename |
| 3 | Burst of 5,000 files | kqueue: 1 event (never overflows); FSEvents: 544 events, one `MustScanSubDirs|UserDropped`, id span 3,111; per-file kqueue watches hit `EMFILE` at 4,092 under the 4,096 `RLIMIT_NOFILE` |
| 4 | Reader costs | `defaults export` 12.8–14.1 ms/domain (45–124 KB); `defaults read -g` 20.3 ms; `system_profiler -json` 0.27–0.59 s/type; `sysctl -a` 16.5 ms / 1,794 keys; `launchctl print gui/501` 8.6 ms / 119 KB and prints the domain `environment` (secret-bearing) |
| 5 | Storage | `statvfs(3)` absent from the macOS SDK; `statfs` reports `f_iosize` 1 MiB vs `f_bsize` 4 KiB |

**Observations.** §9.13 does not exist in v2.6 — §9 ends at §9.7 and the watchers section is §9.3.
`LOCAL_PEERTOKEN`'s `EINVAL`-after-exit and `LOCAL_PEERCRED`'s 16-group cap are both fail-closed, but
a daemon that re-queries the token per request authenticates some requests and fails others at
random after a client exits. macOS 27 refuses to load a launchd plist carrying
`com.apple.quarantine` (Apple release note). `defaults domains` has a 671 ms tail against a 108 ms
median, so it should be cached or time-boxed. The audit token's `asid` is the launchd GUI domain
handle (100016 on this host) — a free but undocumented way to identify a peer's login domain.

**Suggestions.** S1 pin the peer record at `accept(2)` — read `{audit_token, uid, gid, pid}` once per
connection, cache, never re-query; require a non-zero peer pid and keep `pidversion`; document that
the token is `last_pid`-resolved (<1 h). S2 correct the Linux floor: `SO_PEERPIDFD` is Linux ≥6.5;
gate on `uname` and answer `E_PEER_UNPINNED` (or accept `SO_PEERCRED` + same-uid) below that (<1 h).
S3 two-signal watch on macOS: keep the parent-directory watch for membership and add a per-file
kqueue watch re-armed after each event, or one FSEvents stream with `FileEvents`, with the 4,096-fd
budget documented and a rescan on `MustScanSubDirs`/`UserDropped`/stale event id; reword "never the
file inode" to "never *only* the file inode" (days). S4 quarantine check in install and doctor
(<1 h). S5 one storage abstraction, two syscalls (`statfs` macOS, `statvfs` Linux; use `f_bsize`;
`free_is_upper_bound` where purgeable exists) (<1 h). S6 Alpine gets a typed `unknown` for
`sys.memory.effective_limit_bytes` without cgroup delegation, not a probe (<1 h). S7 name the
distros in Annex I.4 (Ubuntu 26.04 LTS, Alpine 3.24) (<1 h).

**Conclusion.** The cross-platform architecture holds (one schema, typed absence, parent-dir watch
plus rescan) but three mechanism claims are wrong and two are latent correctness bugs for 20-13
(re-querying the macOS token per request; missing content-only writes on macOS). Confidence high on
the macOS measurements, moderate on the Linux cells. What would change it: a macOS build where
`LOCAL_PEERTOKEN` returns a connect-time token, or an Alpine host where OpenRC delegates controllers
cleanly.

**Sources.** `2-R11` §11 and §13 (fixture matrix, 27 rows × 3 platforms); load-bearing: XNU
`uipc_usrreq.c`, Apple developer documentation and release notes, `unix(7)`/`kqueue(2)` man pages,
systemd and OpenRC documentation, and the host probes.

---

## 14. `R-IMPL-12` — Card/grounding corpus: auto-build rate and failure taxonomy

**Question.** "How many cards can be auto-built at 95 % field accuracy from man/`--help`/
completions? What is the failure taxonomy and the scope of 20-15?"

**What it involves.** What fraction of the installed corpus has one and two independent option
sources (`Q12.a`); which extraction failures recur (`Q12.b`); how many options have descriptions
(`Q12.c`); what the probe envelope costs (`Q12.d`); and the size of the seed corpus (`Q12.e`).

**Background and deep research.** §11.4 grounds flags from `--help` and completions; §11.1 lists a
17-tool baseline; §7.7 the seed tools; §11.5 on-demand card generation; §27.5 arity trust. The
field: carapace, fig/autocomplete, inshellisense, tldr and mandible (2026, a tuned man-page parser
audited at 61 % fully correct per tool); man-page parsers (mandoc) and completion generators.

**Fan-out findings.** 40 calls (6 angles × seven routes + donsetch), 712 results, 179 unique URLs
recorded, 13 pages read; firecrawl answered once with 19/20 off-topic links and was dropped.

**Try-outs and evaluation** (`R12-census.json`, `R12-census.py`, 62 captured `--help` texts):

| # | Try-out | Result |
|---|---|---|
| 1 | Executable census | 2,146 names → **1,988 unique realpaths** (T0 1,204 / T1 784); 41 (2.1 %) denylisted |
| 2 | Seeded sample n=40 (seed 20261222) | man 24 (60 %, all parse to sections); structured `--help` table 19 (47.5 %); option data from any source 31 (77.5 %, CI 62–88); **two independent sources 13 (32.5 %, CI 20–48)**; completions 7 (17.5 %); all three 0 |
| 3 | Option entries | 537 entries, 527 with a description (98.1 %), 10 bare; formats: GNU 15, subcommand-list 4, usage-only 14, none 4, error-text 2, timeout 1 |
| 4 | Man layouts | six item layouts (`It`, `TP`, `IP`, `HP+IP`, text+`RS`, `PP`); `mandoc -T markdown` fails on 14/14 man(7) pages (BADARG, rc 5), 10/10 mdoc OK |
| 5 | Baseline (23 of 31 present; 10 of 17 seed tools installed) | man 22, completion 21, help table 14; arity agreement help×fish **95.6 % (285/298, CI 92.7–97.4)**; option-name coverage help∪man 94.4 % |
| 6 | Probe envelope | no-net Seatbelt sandbox, empty env, 500 ms, killpg; 2/40 never answer; p50 17 ms, p90 38 ms |

**Observations.** The seed is not installed here (only 10 of 17 baseline tools) and `systemctl` does
not exist on macOS, so the 20-15 fixture must carry recorded bytes or come from a Linux probe.
`--help` is being deprecated as an interface (a draft UAPI.18 and `--help-format json` both
standardise JSON), which would lift the single-source ceiling if it ships. Completions are richer
than help for negated flags (74 fish-only) and fish is the only format carrying arity explicitly.
The tail dominates the count: 4 curl-impersonate drivers, 2 munin plugins and a few stubs are 9 of
40, so a card per binary over-counts by ~10–15 %. The published tuned state of the art is 61 %, not
95 % (mandible).

**Suggestions.** S1 ship a **≈50-card seed** (17 baseline + 16 system-layer + 4 package-layer +
`git` + 11 capability providers) and generate the rest on demand (days). S2 make man the primary
flag source for usage-only and subcommand-shaped tools (man yields items for 87 % of the baseline
against 61 % for `--help`) (days). S3 parse man through `-T tree`/libmandoc, never `-T markdown`;
handle six macro layouts (days). S4 two-source corroboration as the "documented" gate for option
sets and arity; single-source cards stay `documented` with `confidence: single` (days). S5 keep the
500 ms cap, add killpg and a one-shot retry on a cold cache, keep the denylist at ≥41 names
(hours). S6 dedupe cards by (help hash, man path+mtime, version) and collapse `--no-*` families
into `negatable: true` (days). S7 record a fixture corpus for `brew`, `rg`, `git`, `systemctl` (and
`awk`, `docker`) (days).

**Conclusion.** Build the grounding layer fixture-first, auto-build second. At a 95 % field-accuracy
bar the raw corpus yields a third of tools with corroborating evidence and three quarters with one
source; the curated seed yields all 23 with two or three. Confidence high on counts and layouts,
moderate on the 32.5 % figure, low on absolute field accuracy (no gold corpus exists). What would
change it: a machine-readable surface shipping in installed tools, or a hand-audited 100-tool
corpus giving a three-source union measurement.

**Sources.** `2-R12` §11; load-bearing: mandible (2026) audit, carapace/fig/inshellisense, mandoc
documentation, the UAPI.18 draft, and the host census.

---

## 15. `R-IMPL-13` — TUI relay sanitizer corpus

**Question.** "Adversarial corpus of ESC/OSC/bidi sequences with expected sanitizer actions; what
real TUI behaviour on SIGWINCH/redraw implies for the relay."

**What it involves.** The control-sequence classes that reach a relay pane (`Q13.a`); the threats
each carries (`Q13.b`); the expected sanitizer action and the clause it tests (`Q13.c`); what the
emulator does with split sequences and replies (`Q13.d`); and resize behaviour (`Q13.e`).

**Background and deep research.** §19.1 defines the sanitizer and its strip set (bidi
`U+202A–202E`, `U+2066–2069`); §21.5.1 the relay pane, the OSC table and the 30 ms debounce;
§21.5.4 the pty back-pressure claim. The field: ECMA-48 control classes, Unicode bidi (UAX #9) and
Trojan Source (CVE-2021-42574), the 2024–2026 terminal-emulator CVEs (iTerm2 title reporting and
conductor, Ghostty, kitty, the GitHub CLI, Claude HUD), tmux/screen/zellij sanitizer designs, and
Microsoft Terminal's multipart-parsing issue.

**Fan-out findings.** 74 calls (8 angles + follow-ups + 8 donsetch), 1,279 results, 908 unique
URLs, 24 pages read; a first pass returned empty stdout on all 56 provider calls and was re-run
(the lost pass is preserved in scratch).

**Try-outs and evaluation** (`R13-corpus.jsonl`, `R13-build-corpus.py`, `R13-codepoint-audit.json`,
`R13-probe-sigwinch.json`, `R13-probe-pty-transparency.json`):

| # | Try-out | Result |
|---|---|---|
| 1 | Corpus | 80 samples in 20 categories; 5,289 bytes; 134 Cc, 17 Cf, 9 bidi controls, 2 bidi marks, 3 tag chars, 7 C1-range codepoints, 57 with ESC |
| 2 | pty transparency | **80/80 round-trip byte-identical** through a raw pty — a pty-layer filter is not an option |
| 3 | SIGWINCH coalescing | 200 → 105 delivered; 2,000 → 1,731; one `TIOCSWINSZ` costs 0.037 ms |
| 4 | pty back-pressure | 1022 B in / 1024 B out before the writer blocks, no byte lost |
| 5 | Host terminal defaults (iTerm2 3.7.10) | `AllowClipboardAccess=1`, `Allow Title Reporting=1` |

**Observations.** §19.1 and §21.5.1 **contradict each other on OSC 8** in a relay pane (strip vs
keep); the coherent answer is to keep the link in the model and re-emit only the validated struct.
The strip set misses `U+200E/200F`, `U+061C`, `U+200B`, `U+FEFF`, `U+00AD` and the
`U+E0000–E007F` tag block, and misses bidi inside *hosted* output entirely. Reply channels are a
trust boundary: a spoofed DA1 reply is harmless only if no path writes a child-supplied string into
the reply queue. Off-the-shelf strippers pass bidi. The "DiLLeMA paper" cited in the roadmap does
not resolve — the evidence is a 2024 blog ("Terminal DiLLMa") plus the Microsoft Terminal parser
issue; recorded as a corrected citation.

**Suggestions.** S1 adopt the 80-sample corpus as the 20-20 exit test (<1 h). S2 reconcile the OSC 8
policy — keep validated, re-emit only the validated struct (<1 h). S3 extend the strip set to all
invisible format characters, with an allow-list for `U+200C/U+200D` inside trusted user text (days).
S4 give the relay cell grid a bidi policy — default off (cells rendered in logical order) (days).
S5 fix clipboard defaults: refuse OSC 52 reads always, cap writes (e.g. 4 KiB), default to refuse
until `hosts.toml` opts in; do not inherit the host terminal's permissive default (days). S6
sanitize with a bounded state machine mirroring tmux's `input.c`, reset at every string boundary,
with a chunk-split test feeding every sample one byte at a time (days). S7 escape, do not merely
delete, in logs and exports (`vis(3)`-style `\xNN`, CR/LF neutralisation) (days). S8 keep the 30 ms
debounce and one ioctl per frame (the coalescing is weak; the sender must still bound) (<1 h).

**Conclusion.** Adopt the corpus as the 20-20 acceptance artifact; implement the sanitizer as a
bounded parser with a whitelist of rendered actions, not a byte filter; keep the 30 ms debounce;
amend §19.1/§21.5.1 in three places and tighten the clipboard default. Confidence high for the
corpus, the CVE evidence and the measurements; moderate for the emulator-defaults matrix. What
would change it: a primary ECMA-48 read of §8.3/§9 (the PDF failed extraction twice), a run in a
real Terminal.app/iTerm2 session, or an emulator that treats `C2 9B` as CSI.

**Sources.** `2-R13` §11; load-bearing: ECMA-48 (via xterm `ctlseqs` and `console_codes(4)`),
UAX #9 and CVE-2021-42574, the iTerm2/Ghostty/kitty advisories, `tmux/input.c`, Microsoft Terminal
issue #4037, and the host probes.

---

## 16. `R-IMPL-14` — Licence and distribution audit, and the manifest signature policy

**Question.** "Every asset candidate's actual licence and distribution terms; what may ship, what
must be fetched, what is gated; and what the manifest signature policy should be."

**What it involves.** Each candidate's canonical licence and obligations (`Q14.a`); whether licence
tags are trustworthy for derivatives (`Q14.b`); the packaging regime per asset (`Q14.c`); the
manifest licence block (`Q14.d`); and the signing and verification policy (`Q14.e`).

**Background and deep research.** §30.2–§30.4 define the asset store, manifests, licence gating and
offline operation; §4.3 (standing policy) says nothing is excluded because of its licence — record
the licence and the mitigation; D134–D140 fix the model decisions; §30.4 requires storing the
licence and NOTICE with the snapshot. The field: model-card metadata practice, derivative
quantisation repos, gated-repo terms, and supply-chain signing (minisign, sigstore/cosign, TUF,
SLSA, in-toto).

**Fan-out findings.** 62 calls (9 angles, 18 queries), 673 results, 473 unique URLs, 32 primary
pages read; 58 Hugging Face API pulls (45 model records with blobs, 13 searches); no weights
downloaded; one gated README returned 401.

**Try-outs and evaluation** (`R14-licences.json`, `R14-hf-*.json`):

| # | Try-out | Result |
|---|---|---|
| 1 | Licence map, 45 candidates | permissive (Apache-2.0/MIT): Qwen3.5 0.8B–9B, Qwen3 0.6/1.7B, Gemma 4 E2B/E4B/12B, EmbeddingGemma-2, bge-small/bge-m3 (MIT), bge-reranker-v2-m3, Qwen3-Embedding/Reranker 0.6B, MiniLM, nomic, arctic-embed, jina-code, jina-reranker-v1-turbo, ModernBERT rerankers |
| 2 | Restrictive regimes | Gemma Terms of Use (Gemma 3 270M/1B, EmbeddingGemma-300M; `gated: manual`); Llama 3.2 Community Licence (700M-MAU, naming, AUP; `gated: manual`); **CC-BY-NC-4.0**: jina-embeddings-v3, jina-reranker-v2/v3 |
| 3 | Derivative metadata | **59.0 %** of derivative links with use-restricted parents drop the parent licence; Unsloth hard-codes `apache-2.0`; arctic-embed-xs has no tag though its README says Apache-2; almost no repo ships a `LICENSE` |
| 4 | Gating | a derivative can be ungated while its parent is gated (bartowski Llama 3.2 GGUF) |
| 5 | Runtimes | ONNX Runtime and llama.cpp/ggml are MIT; ship `ThirdPartyNotices.txt` |

**Observations.** A licence tag is a label written by whichever tool produced the card; the licence
text in the repo/upstream controls. `license: other` did not appear in the 45 candidates but is the
standard pattern for Llama-4-era derivative repos — the manifest parser must treat it as "must read
LICENSE/license_name", never as a licence id. No upstream signs model weight bytes; the HF commit
signature authenticates commits, not a published blob digest, so **our manifest is the only place a
sha256 can come from that the client has reason to believe**.

**Suggestions.** S1 extend §30.2 with `licence`, `licence_name`, `licence_url`,
`licence_text_sha256`, `derived_from[]`, `gate = none|accept|manual`, `use_context` (<1 h). S2 make
the licence gate real at `ensure`: print size, licence id and source before consent; refuse when
the licence forbids the requested context (CC-BY-NC in a commercial context) with the purchase hint
(days). S3 sign the manifest: offline Ed25519 minisign detached `.minisig`, public key embedded,
`manifest_version` + `expires`, double-signed rotation (days). S4 trust only our sha256: verify
size + sha256 from the signed manifest at fetch and load; HF commit sha and LFS sha256 are
diagnostics only; quarantine on mismatch (days). S5 derivative licence resolution: require
`derived_from` for GGUF/ONNX/fine-tune assets, fetch the parent licence, reject `license: other`
without `license_name` (<1 h + tests). S6 packaging/notices: `THIRD_PARTY_NOTICES`, no weights in
the app bundle, export/import archives carry manifest + licence (days). S7 gated-asset UX: detect
401/403, print the acceptance URL, never store an HF token implicitly (days). S8 a
`jurisdiction_notice` field with `source_url`, no legal gate (<1 h). S9 keep the CC-BY-NC candidates
(no exclusion; gate + purchase path) (<1 h).

**Conclusion.** The asset set is distributable under the standing policy: nothing is excluded; the
permissive core can ship as optional `ensure` installs with notice files; the gated Gemma ToU and
Llama 3.2 assets are optional user-accepted installs with recorded pass-through obligations; the
two CC-BY-NC rerankers stay visible behind a non-commercial gate. The binding engineering decisions
are that the manifest is the trust root (licence block with inherited-from and text hash) and that
it is signed. Confidence high; what would change it: an upstream signing scheme for HF LFS objects,
or a vendor clarifying CC-BY-NC commercial use.

**Sources.** `2-R14` §11; load-bearing: the licence files and model cards on Hugging Face
(2026-12-22), the Gemma Terms of Use and Prohibited Use Policy, the Llama 3.2 Community Licence,
HF docs on gated repos and metadata, and the TUF/minisign specifications.

---

## 17. Cross-item synthesis

### 17.1 What the fourteen items say together

The items were run independently, each against its own question. Read together they converge on six
positions that no single item states on its own:

**1. One provenance record, four consumers.** R-IMPL-14 (licence: `licence`, `derived_from[]`,
`licence_text_sha256`), R-IMPL-8 (poisoning: principal = channel × identity × domain, independence
by construction, taint through summaries), R-IMPL-7 (deletion: `derived_from[]` on every derived
node, the closure queried nightly) and R-IMPL-12 (cards: provenance classes for `observed` vs
`documented` fields) each independently ask for the same shape: **origin, domain, derived-from
closure, content hash, and a trust class that follows derivation**. Implementing it once — in the
manifest/provenance record every store already writes — satisfies four roadmap items. Implementing
it four times, differently, is the failure mode the four reports each warn about in their own
vocabulary.

**2. Three places where a plausible cheap proxy silently loses the property.** R-IMPL-1:
`footprint(1)` reads 260 MiB against 1,532 MiB RSS — the governor would think it has 5× the memory
it has. R-IMPL-10: `fsync` on a directory costs 2 µs and provides no power-loss durability — a
"cheap dir fsync" is a silent durability regression. R-IMPL-7: sqlite `DELETE` (even with FTS5
`secure-delete` + `optimize`) leaves plaintext in the file and the WAL — only `VACUUM` + close gave
0 hits. The pattern is one rule: **the cheap call that looks like it does the job must be tested for
the property, not for its return code** — and each of the three has a host measurement showing the
gap.

**3. "Assert, don't trust" at three boundaries.** R-IMPL-4: grammar-constrained output is 100 %
structurally valid and can still be empty, degenerate or semantically wrong — validate the emission
and score validity, non-emptiness and accuracy separately. R-IMPL-8: content screening refused 0 of
360 poisoned memories — the gate must be on the write path, structural, not a classifier. R-IMPL-13:
80 of 80 adversarial samples pass a raw pty byte-identical — the sanitizer must be a bounded parser
at the render boundary, not a filter. Three boundaries, one stance: the guarantee comes from a
parser/validator that knows the shape, never from a heuristic that looks at the bytes.

**4. The measurement instrument is one artifact, not three.** R-IMPL-5's 500-query E1 is also the
only honest gate for R-IMPL-6's bandit (a paired A/B on E1-test, MDE 10.3 pp at n=200) and for
R-IMPL-9's adapter gain, and it carries the 20-18 NL schema-valid rate if the schema is designed for
it. Splitting into separate 200-query sets would give each a ±8-point instrument and none would
decide its gate.

**5. The memory story is a context story.** R-IMPL-1 shows KV is small in the Qwen3.5 hybrids (12–32
KiB/token) and the tier cost is the host token-embedding buffer plus context; R-IMPL-2 shows
grammar cost scales with vocabulary, not schema; R-IMPL-3 shows cold load is 0.54 s at `-c 4096`
and 0.82–0.92 s at the trained context. The three knobs the spec treats separately — tier, context,
grammar — are one budget, and `max` at 16K is where it breaks.

**6. Two spec claims are security-relevant and wrong as written.** R-IMPL-11: `LOCAL_PEERTOKEN` is
not connect-time (a per-request re-query authenticates some requests and fails others after a client
exits) and `SO_PEERPIDFD` is Linux ≥6.5, not 5.13. R-IMPL-10: §19.3's `flock`-errno test for network
filesystems never fires on Linux NFS because `flock` is emulated and succeeds. Both are one-line
fixes with direct consequence.

### 17.2 Corrections already applied to existing documents

- `docs/1-specification/02-research/learning-and-model-runtime.md` §4 attributed typed stores and per-item
  provenance/consent/audit fields to *Forgetful but Faithful* (arXiv 2512.12856). The abstract
  describes MaRS, six forgetting policies and the FiFA benchmark only; the terms are absent from
  the abstract page (fetched 2026-12-22). The sentence was corrected to attribute the auditability
  stance to PILA '26 and the paper to what it claims — logged as `IR-V3` in
  `verification-log.md`, and raised by `2-R7` §3.2.
- `docs/3-implementation/20-codex-engine-implementation-research.md` and its four references were
  renamed to `…-implementation-research.md` (§0 of this pass).

### 17.3 What the agenda changes in the roadmap's exit criteria

| Round | Exit criterion as written | Change the research forces | Source |
|---|---|---|---|
| 20-12 | commit p50/p99 within §24.2 | add the sync-error abort path and the mount-type refusal test | `2-R10` |
| 20-13 | platform mechanisms per the fixture matrix | pin the peer record at accept; two-signal watch on macOS; Linux floor 6.5 | `2-R11` |
| 20-15 | brew/rg/git/systemctl cards pass the fixture corpus | restate as **≈50 seed cards + recorded fixture bytes**; `systemctl` comes from a Linux probe | `2-R12` |
| 20-16 | 250-query eval set, per-kind frozen regression set | **500-query E1** + 4×40 frozen + 6,000 judged pairs; a variance pilot first | `2-R5` |
| 20-17 | 0.8B decodes a valid `Contract<Skeleton>` ≥99 % of 200 prompts; tiers measured on one M-series | split into schema-valid **and non-empty** ≥99 %, `length` ≤1 %, value accuracy separate; LLM emits `IntentFrame`; tiers carry the host-buffer term and an 8K default; x86_64, `ort` embedder and reranker points before freezing | `2-R1`, `-2`, `-3`, `-4`, `-14` |
| 20-18 | prompt-injection corpus turns nothing into a write | assert on the store (zero new `durable` rows, zero rows with `origin_class` in {tool_output, man_text, web}); add the provenance/tier rules | `2-R8` |
| 20-19 | learned ranker improves accept rate without regression; forget yields a receipt | add the volume threshold (≥600 offers / ≥60 warm); `learn.ranker` off by default; forget = suppression set + recipe + receipt; card-field promotion rule; adapter (D139) research-only until a GGUF round-trip and an n ≥ 200 paired eval vs retrieval | `2-R6`, `-7`, `-8`, `-9` |
| 20-20 | sanitizer corpus passes; PTY sanitizer acceptance | name `R13-corpus.jsonl` (80 samples) as the artifact; reconcile OSC 8; extend the strip set | `2-R13` |

### 17.4 Open research and what it costs

| Open question | Why it is open | Cost to close |
|---|---|---|
| x86_64 tier RSS | no second host | one afternoon on an x86_64 Mac or Linux box with llama.cpp |
| `ort` embedder and one reranker RSS point | outside the 5 GB download budget | ~0.6 GB of ONNX weights + a 30-minute run |
| Static `llama-cpp-2` binary size and cold load | `cmake` missing on this host | `brew install cmake` + one build |
| The variance pilot for the eval gate (σ_d) | needs the dev split to exist | one day, BM25-only on 50 queries |
| The bandit experiment E-R6-1 | needs E1 to exist | 1–2 engineer-days, no new annotation |
| The legitimate single-source rate (sets k) | nobody has measured it | a labelling pass on 100–200 journal facts |
| Linux cells of the platform matrix | no Linux host or container engine | a CI runner with Ubuntu 26.04 and Alpine 3.24 |
| Crash injection for the write gate | no crash-injection capability on macOS | a Linux `dm-flakey` runner; a macOS syscall-boundary simulator |
| LoRA gain at scale | n=30 held-out rows in `2-R9` | a 200-row eval on the same adapter |

### 17.5 The decisions this report recommends

1. **Adopt the 500-query E1 and run the variance pilot before declaring any gate** (`R-IMPL-5`).
2. **LLM emits `IntentFrame` only; the engine lowers to `Contract<Skeleton>`; compile at manifest
   time, fail closed, bound the numbers** (`R-IMPL-2`, `-4`).
3. **`ort =2.0.0-rc.15` + `llama-cpp-2 =0.1.161`, static, `PreferCPU` explicit, GBNF default**
   (`R-IMPL-3`).
4. **Tier table with the host-buffer term, 8K default context for `max`, `resident_size` sampling,
   reranker-first degrade at 16K** (`R-IMPL-1`).
5. **Ship §31 stores on, ranker off; five-signal v1 set; forget = suppression set + recipe +
   receipt; origin-bound write gate with k=2/3 and a `provisional` tier; adapter research-only
   until the GGUF round-trip and an n ≥ 200 paired eval exist** (`R-IMPL-6`, `-7`, `-8`, `-9`).
6. **One provenance record — origin, domain, derived_from closure, content hash, trust class —
   shared by the manifest, the stores and the cards** (`R-IMPL-7`, `-8`, `-12`, `-14`).
7. **Fix the five mechanism claims in the spec before round 20-11 opens** (`R-IMPL-10`, `-11`).
8. **Ship the ≈50-card seed and the 80-sample relay corpus as fixtures; treat auto-build and
   sanitizer passes as gates on recorded bytes** (`R-IMPL-12`, `-13`).
9. **Sign the release manifest with an offline Ed25519 minisign key and trust only its sha256**
   (`R-IMPL-14`).

---

## 18. Annexes

### 18.1 Fan-out per item

| Item | Calls | Results | Unique URLs | Pages read | Provider failures | Notes |
|---|---|---|---|---|---|---|
| R-IMPL-1 | 46 | 789 | 187 | 25 | 1 zero-result (firecrawl) | per-provider URL lists keep a head sample |
| R-IMPL-2 | 46 | 796 | 454 | 16 | 0 | no escalation needed |
| R-IMPL-3 | 74 | 1,299 | 866 | 16 | 0 | crates.io API pulls included |
| R-IMPL-4 | 101 | 1,746 | 1,004 | 19 | 0 | 11 donsetch; 2 PDFs substituted |
| R-IMPL-5 | 48 | 863 | 228 | 14 | firecrawl 0/3 precision; 2 PDF failures | dropped firecrawl after angle 4 |
| R-IMPL-6 | 72 | 1,210 | 758 | 37 | 0 | 127 arXiv ids; 317 domains |
| R-IMPL-7 | 60 | 1,078 | 395+ | 23 | 0 | unique count is a lower bound |
| R-IMPL-8 | 53 | 938 | 673 | 23 | 0 | one firecrawl escalation on a Reddit thread |
| R-IMPL-9 | 50 | 813 | 117 | 14 | 2 firecrawl rate-limited | 117 recorded (top-3 per call); +6 mlx-lm source files |
| R-IMPL-10 | 41 | 717 | 493 | 27 | 0 | 4 pages unreadable |
| R-IMPL-11 | 61 | 1,058 | ~540 (est.) | 17 | 0 | dedupe script blocked; estimated |
| R-IMPL-12 | 40 | 712 | 179 | 13 | firecrawl 19/20 off-topic | firecrawl dropped |
| R-IMPL-13 | 74 | 1,279 | 908 | 24 | 0 after re-run | first pass lost to an empty-stdout fault |
| R-IMPL-14 | 62 | 673 | 473 | 32 | 0 | 58 Hugging Face API pulls |
| **Total** | **828** | **14,001** | — | **300** | 3 errors | — |

### 18.2 Host probe inventory

| Item | Probe artifact(s) | What ran | Blocked |
|---|---|---|---|
| R-IMPL-1 | `R1-probe.json`, `R1-rss-*.log.gz` (22), `models.json` | 33 runs: 0.8B/2B/4B at 4K/8K/16K, embedder, footprint, bench | x86_64; `ort` embedder; reranker |
| R-IMPL-2 | `R2-probe-*.json`, `R2-*.gbnf` | converter on 36 schemas, decode at 0.8B, tax pairing | 2B/4B tax; 200-prompt validity |
| R-IMPL-3 | `R3-probe-*.json`, `R3-crates-*.json` | `ort` static build, CoreML EP, cold load, determinism | static `llama-cpp-2` (no cmake) |
| R-IMPL-4 | `R4-probe-llamacpp-grammar.txt` P1–P12 | grammar bounds, `$ref` behaviour, mask cost | 200-prompt set |
| R-IMPL-5 | `R5-probe-*.json` (6) | CI widths, power, calibration estimator, κ | nonce-card differential |
| R-IMPL-6 | `R6-bandit-sim.py/.json` | 72 simulated runs + drift | real accept-probability distribution |
| R-IMPL-7 | `R7-probe.json`, `R7-probe-deletion.py` | sqlite WAL/FTS5/VACUUM, vector tombstone, snapshots | inversion on our codes |
| R-IMPL-8 | `R8-corroboration-sim.py/.json` | k-of-n, pool size, laundering | legitimate single-source rate |
| R-IMPL-9 | `R9-*` (`eval.json`, `train-log.txt`, `adapter-size.txt`, `dataset.py`) | mlx-lm install, model fetch, 2 OOM configs, 3 stability probes, 2 training runs, 7 evals, fuse, load timings | 2B run; GGUF round-trip; unsloth |
| R-IMPL-10 | `R10-probe.c/.json` | fsync/barrier/fullfsync latency, §24.5 sequence, clonefile, locks | ext4/xfs; NFS/FUSE; crash injection |
| R-IMPL-11 | `R11-probe-*.jsonl/.json` | peer token, kqueue, FSEvents burst, reader costs, statfs | Linux cells |
| R-IMPL-12 | `R12-census.json/.py` | 1,988-binary census, n=40 sample, 62 `--help` captures | Linux sample |
| R-IMPL-13 | `R13-corpus.jsonl`, `R13-probe-*.json` | 80-sample corpus, pty transparency, SIGWINCH, back-pressure | rendering in a real terminal |
| R-IMPL-14 | `R14-licences.json`, `R14-hf-*.json` | 58 HF API pulls | gated README (401) |

### 18.3 Claim verdicts (`IR-V` rows)

`verification-log.md` holds the full table. The load-bearing refutations, in one place:
`LOCAL_PEERTOKEN` is not connect-time; kqueue misses in-place content writes; `SO_PEERPIDFD` is
Linux ≥6.5; `F_BARRIERFSYNC` is available (not ENOTSUP); LLGuidance is absent from the Homebrew
build; JSON-Schema→GBNF is lossy for six keywords; `ort` defaults to `MaxEfficiency` (CoreML);
HF licence tags drop parent licences for 59.0 % of derivatives; sqlite deletes leave plaintext
until `VACUUM`; `footprint` under-reports RSS by 6×; and the *Forgetful but Faithful* attribution
in `docs/1-specification/02-research` §4 was wrong.

### 18.4 Blocked probes and unmeasured cells

| Blocked probe | Why | What it would take |
|---|---|---|
| x86_64 RSS | one host only | a second machine |
| `ort` embedder RSS, reranker RSS | outside the approved download budget | ~0.6 GB of ONNX weights |
| Static `llama-cpp-2` binary size | no `cmake` on this host | install cmake, one build |
| 2B/4B grammar CPU tax | shared host, models already downloaded | one idle hour |
| 200-prompt `Contract` validity rate | prompt set not built; assets > 200 MB at the time | round 20-17's own fixture |
| Ubuntu 26.04 / Alpine 3.24 cells | no Linux host, no container engine, no sudo | a CI runner |
| ext4/xfs `FICLONE` and `RWF_ATOMIC` behaviour | no Linux host | a CI runner |
| NFS/SMB/FUSE lock behaviour | no mounts, no sudo | a test VM |
| Crash injection on APFS | no crash-injection capability | a Linux `dm-flakey` runner; a macOS syscall-boundary simulator |
| Embedding inversion on our 1-bit + int8 codes | needs the engine's own index | a round-20-19 probe |
| LoRA eval at n ≥ 200 | `2-R9` measured at n=30 | one more eval pass |
| GGUF round-trip of a trained adapter | llama.cpp's Qwen3.5 LoRA conversion is buggy for the `in_proj_*` targets mlx-lm picks (#33843); no converter chain installed | install the converter chain after the fix, one `llama-server --lora` load |

### 18.5 Consolidated change list (spec, roadmap, register)

| # | Target | Change | Source items | Effort |
|---|---|---|---|---|
| C1 | §26.8, Annex I.6 | add the host-buffer term to the LLM bands; restate `slim` as embedder-only | R1 | <1 h |
| C2 | §26.8, §30.7 | pin the default context at 8K for `max`; document q8_0 KV as a knob | R1 | <1 h |
| C3 | Annex I.6, §30.6 | degrade order: reranker before LLM when the crossing is context-driven | R1 | days |
| C4 | §30.6 | sample `resident_size` (`task_info`/`proc_pid_rusage`), never `phys_footprint`; record both for a release | R1 | <1 h |
| C5 | §30.6, §30.2 | `rss_warm_mb(ctx, backend, kv)`; measured value carries its conditions | R1 | days |
| C6 | §30.5, §30.9.1 | the LLM emits `IntentFrame`; the engine lowers to `Contract<Skeleton>` | R2 | days |
| C7 | §30.2 | schema lint: conversion warnings are errors; allowed keyword subset listed | R2 | days |
| C8 | D140 | GBNF default; LLGuidance reachable in-process via the `llama-cpp-2` feature, not the Homebrew build flag | R2, R3 | <1 h |
| C9 | §30.5 | pins: `ort =2.0.0-rc.15`, `llama-cpp-2 =0.1.161`; `PreferCPU` explicit; an `ep` knob | R3 | <1 h |
| C10 | §30.9 | journal `engine`, `ep`, `n_threads`, `vocab_size`, `grammar_applied` | R2, R3, R4 | days |
| C11 | §30.5, R239 | ladder order: deterministic repair → one typed field-scoped re-ask → deterministic fallback | R4 | days |
| C12 | §30.5, §30.7 | compile at manifest time; acyclic; `minItems`/`minLength`/`minProperties` ≤ 2,000; `max_tokens` per schema | R4 | <1 h spec |
| C13 | roadmap §5 20-17 | exit = schema-valid **and non-empty** ≥99 %, `length` ≤1 %, value accuracy separate | R4 | <1 h |
| C14 | §25.8, §26.10, roadmap 20-16 | 500-query E1 (160/90/250), 4×40 frozen sets, 6,000 judged pairs, binary labels, variance pilot | R5 | days |
| C15 | §31.5 | `learn.ranker` is a research switch, off by default until the 20-19 exit passes on E1 | R6 | days |
| C16 | §31.2, §31.4 | five-signal v1 set; `edited`/`clarified`/`repeated` deferred; propensity recorded per offer | R6 | days |
| C17 | §31.8, NFR68 | suppression set first; physical-purge recipe normative; receipt schema with keyed hashes and chain; NFR68 qualified for snapshots | R7 | days |
| C18 | §31.3 | every derived node carries `derived_from[]`; independence and taint recomputed from the provenance record | R7, R8 | days |
| C19 | §31.9 | origin-bound write gate: principal = (channel, identity, domain); k=2 default, k=3 high-blast-radius; pool capped at 3; `provisional` tier; strike the current parenthetical | R8 | days |
| C20 | §11.4, §11.5 | card-field promotion rule; `observed` fields never `durable` | R8, R12 | hours |
| C21 | §24.5 | sync-error abort path; Linux `FICLONE` errno set; 4 MiB clone threshold + free-space pre-check | R10 | <1 h |
| C22 | §19.3 | refuse network/FUSE mounts by type, not by `flock` errno | R10 | days |
| C23 | §16.10 | pin the peer record at `accept(2)`; `SO_PEERPIDFD` Linux ≥6.5 | R11 | <1 h |
| C24 | §9.3 | two-signal watch on macOS; "never *only* the file inode"; fd budget documented | R11 | days |
| C25 | Annex L.4 | `statfs` on macOS / `statvfs` on Linux; `f_bsize` not `f_iosize` | R11 | <1 h |
| C26 | §11.4, roadmap 20-15 | ≈50-card seed + fixture bytes; man as primary flag source; two-source corroboration gate | R12 | days |
| C27 | §19.1, §21.5.1 | reconcile OSC 8; extend the strip set; bidi policy for relay cells; clipboard refuse-read/capped-write | R13 | days |
| C28 | roadmap 20-20 | name `R13-corpus.jsonl` as the exit artifact | R13 | <1 h |
| C29 | §30.2, §30.4 | manifest licence block (`licence`, `derived_from[]`, `licence_text_sha256`, `gate`); signed with Ed25519 minisign; trust only our sha256 | R14 | days |
| C30 | §3.3 register | CC-BY-NC candidates kept, gated, with the purchase path | R14 | <1 h |
| C31 | §31.6, D139 | LoRA stays research-only for v1 with named exit conditions (GGUF round-trip, n ≥ 200 paired eval vs retrieval, no field regression); cost model corrected (≈6 min/100 steps, 3k rows ≈ 6 h); targets restricted; bf16 adapters | R9 | <1 h |
| C32 | §31.8, §30.2 | adapter deletion = destroy-and-cascade with a `fused_into[]` edge; never merge in place (fuse costs 5/30 exact) | R9, R7 | days |

### 18.6 Source-quality notes

- **Primary share.** Across the fourteen reports, roughly a third of the URLs read at full text were
  primary (repository source and issues, papers, vendor documentation, man pages, licence files);
  the rest were secondary. Every table in every report carries a basis column and secondary-only
  claims are marked `UNVERIFIED`.
- **Provider quality ranking observed across items** (for the next pass, not a verdict on the
  providers): brave, parallel, exa and tavily were consistently on-topic at count=20; keenable was
  on-topic but capped at 10; firecrawl had the lowest precision (0–8 of 20 on several angles) and
  three zero-result calls, while its extraction escalation recovered pages the default reader could
  not. DonSeTch's local index was the best source for GitHub/arXiv/HN first-party results.
- **A field-specific caution.** In the model-runtime and memory fields a large share of 2026 hits
  are SEO-style posts that restate vendor claims without a primary source; the reports cite them
  only as leads. One citation in the roadmap ("DiLLeMA paper") does not resolve and was corrected in
  `2-R13` §7 to the primary evidence (a 2024 blog plus the Microsoft Terminal parser issue).
- **Two claims in `docs/1-specification/02-research/` were corrected by this pass** (§17.2); one more
  (`docs/1-specification/02-research/learning-and-model-runtime.md` §4) was a misattribution rather than a
  measurement.

---

## 19. Close-out probe pass (2026-12-22, after the round; P1–P8)

After the research round the owner installed `cmake` and lifted the resource caps (memory, disk,
downloads, package installs, GPU). Eight blocked probes were reopened; raw evidence is in
`data/closeout/` (`P1`…`P8`), each a self-contained file with method, numbers and verdict. This
section is the consolidated record; where a close-out result **changes** an item's verdict, the
item's row in §1.2 carries a pointer to this section and the item report has a §13 update.

### 19.1 What each close-out probe settled

| Ref | Item | Result (measured) | Effect on the round's verdict |
|---|---|---|---|
| **P1** | R-IMPL-3 | static `llama-cpp-2 =0.1.161` (common+metal): binary **10.23 MiB**, +34,800 B over the Homebrew link set, no dylib; cold build 69 s; **vendored llama.cpp 0.6.0-dev**; cold load 0.8B `-c 4096` **Metal 0.64–0.81 s**, CPU 1.37–1.45 s, **first-ever run 10.04 s** (Metal pipeline compile); 600-rule grammar accepted, compiled 5.4–8.1 ms | confirms the size model; moves the cold-load claim onto Metal-only and adds a first-run compile cost |
| **P1** | R-IMPL-2 | grammar tax is **sampler** time: **+4.5** (0.8B) / **+2.3** (2B) / **+5.3** (4B) ms/token on Metal (+5.9/+2.1/+4.9 CPU), positive in 18/18 and 15/15 paired runs; `eval time` shows nothing | **overturns** "no measurable per-token cost": the cost is real, located in sampling, and scales with grammar size × vocabulary |
| **P2** | R-IMPL-2, R-IMPL-4 | 200-prompt census (Qwen3.5-0.8B, greedy, Metal): schema-valid ∧ non-empty **11.5 %** (IntentFrame, cap 224) / **42.0 %** (Contract, cap 320); truncated **89 % / 58.5 %**; invalid parses 0; modelled cap 768: 73.8 % / 85.5 %; 2B IntentFrame 95 % (subset); pretty grammar costs 1.89× / 1.66× tokens | **20-17 exit not met** at 0.8B; the dominant failure is truncation (loop on `maxItems`), not invalid JSON; the frame must shrink (P8) |
| **P3** | R-IMPL-1 | ORT 1.32 CPU: bge-small int8 442 MiB peak; EmbeddingGemma-2 Q8 1,484; Qwen3-Embedding 0.6B 1,913; bge-reranker int8 **1,696** (charge 0.60 GB); fp32 1,785; 250k-vocab tokenizer 353–382 MiB; CoreML EP slower (253 vs 181 ms) and broken for eg2/Qwen3-Embedding, reranker 52.5 s | `standard` holds **only** with the small int8 embedder (2.19–2.51 GB); `max` with 4B@8K + eg2 + reranker = **7.07 GB**, fails; reranker 2.8× its charge; CoreML not the default |
| **P4** | R-IMPL-10, R-IMPL-11 | Ubuntu 26.04 (7.0.0), Ubuntu 24.04 (6.8), Alpine 3.24 (6.18, musl): ext4 fsync 1.338/2.346 ms, xfs 0.160/0.705; §24.5 commit ext4 3.136/4.230, xfs 0.830/1.795, NFS 2.746/9.073 (dir fsync no-op); **ext4 `FICLONE` EOPNOTSUPP**; **`RWF_ATOMIC` EOPNOTSUPP** everywhere; **NFS `flock` EAGAIN like a local fs**; `dm-flakey` old bytes survive; `SO_PEERPIDFD` works 6.8/6.18/7.0, **musl lacks the constant**; inotify `IN_MODIFY` on same-size pwrite; overflow `wd=-1`; cgroup v2 user delegation on Ubuntu, operator delegation on Alpine; uutils `stat` on Ubuntu 26.04 | Linux column measured; three mechanisms corrected (clone on ext4, atomic writes, NFS errno) |
| **P5** | R-IMPL-10 | 1,600 SIGKILLs inside the §24.5 sequence: **0 partial**; leaks = pre-rename kills | process-crash atomicity confirmed; power loss still blocked |
| **P6** | R-IMPL-9 | LoRA at the frozen 200-prompt IntentFrame set: base 21/200 (10.5 %) → adapted **180/200 (90.0 %)** exact, McNemar 0/159 (p < 1e-47), delta CI 74–85 pp, **no field regressed** (n=30 scope regression was an artefact); 30.5 min, 28.89 MB adapter; **GGUF round-trip works on unmerged-name bases** (176/200 = 88 % via `llama-server --lora`), fails on a merged-name base (#33843) | D139 stays a research switch but the gate narrows to four items (retrieval comparator, replay, 2B, held-out template); the runtime is no longer the blocker |
| **P7** | R-IMPL-3, R-IMPL-1 | 0.8B n=200: Metal 19.3 best / 36.3 median ms-tok, 764 MiB; CPU 35.3 / 1,259 MiB; crate build ~18 % slower than Homebrew; MLX GPU 24–28 ms/tok, 844 MiB; PyTorch MPS no win; ORT CPU EP for embed/rerank; llama.cpp-Metal encode 1.06 s/794 tok, 787 MiB; first-run Metal compile 9–10 s | Metal default with **one GPU tenant**; Metal is also ~500 MiB cheaper than CPU-only, so the tier numbers assume Metal |
| **P8** | R-IMPL-2, R-IMPL-4 | gate-chase: 0.8B **200/200 valid ∧ non-empty** with a bounded compact grammar (tight: objects ≤2 × candidates ≤2 × maxLength; flat 8-slot frame), 0 truncation, 1.3–1.7 s/prompt; compact whitespace alone 97.5 %; Contract still truncates 7/15 at 1024; exact match 20 % (0.8B flat), 42 % (4B) | **the 20-17 exit is met at 0.8B iff the grammar bounds the worst-case document below `max_tokens`**; value accuracy is the separate residual |

### 19.2 What remains open after the close-out

With P6–P8 in: **no blocked probe from the original list remains open except x86_64 hardware and
power-loss durability**; the open questions are now decisions the build rounds must answer on real
traffic — semantic adequacy of the bounded frame (20–42 % exact on synthetic templates), the
retrieval/few-shot comparator for the adapter, counterfactual replay, 2B/tight and bounded-Contract
census at n > 15, and the embedding-inversion rate on our own codes. Rosetta is present on this
host but translated measurements are not representative, so x86_64 stays unmeasured.


