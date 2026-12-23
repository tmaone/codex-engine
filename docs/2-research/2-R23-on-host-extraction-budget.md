# 2-R23 — Running the extraction on a host: budget, batching, refresh, degradation (`R-PROG-9`)

| Field | Value |
|---|---|
| Item | `R-PROG-9` → `2-R23` |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row R-PROG-9, §4 protocol |
| Feeds | round 23 — the per-host budget, the harvest job's design, the degradation path; spec §32.7 steps 1–6, §32.8 "one-off per host … pauses, resumes, and reports progress" |
| Date | 2026-12-23 |
| Status | complete (the batching throughput test was not run; modeled from P7 and cited) |
| Evidence grade | moderate — every input is measured on this host (P7, this round's pilot, local flag/man-page checks) and the arithmetic is shown; the total is a model, not an end-to-end run |
| Fan-out | providers: research-fused + brave, exa, parallel, keenable, tavily, firecrawl, donsetch · queries: 8 angles × 9 calls = 72 · results: 1,084 · unique URLs: 618 (354 domains) · pages read: 5 |
| Host probes | 6: mana-page corpus size/median, 2,985-file sha256 timing, help-probe timing (prior pilot), per-size decode/prefill/RSS probes, per-program walls (shared with 2-R21), llama-server flag inventory |

## 1. Verdict

A full-surface extraction is a **one-off background job of about half a day to a day** on this host, not an interactive feature, and that is affordable under §32.8's "may take as long as it takes". Measured per-program costs on the 2,151-program macOS surface (1,265 system + 886 Homebrew) put an LLM pass over a 6,000-character window at **13.7 s/program for 0.8B and 23.5 s for 2B**, i.e. **≈ 8–13 h** and **≈ 14–22 h** for the surface (pilot mean vs modeled from the per-phase rates), and **≈ 52 h** at 4B; a deterministic-first pass that sends the model only a 700-token residue costs **≈ 4 h** (0.8B) / **6.6 h** (2B). Prefill is cheap (1.48 / 2.30 / 7.40 ms/token) and decode dominates (26.1 / 46.0 / 105.9 ms/token), so the budget is set by **output tokens**, not by how much documentation is read: reading every `man1` page once is only 2.1 h at 0.8B. Batching does not buy much here (decode-bound, single GPU tenant per P7); the levers are a compact schema, no `maxItems` inflation, and incremental refresh — hashing all 2,985 man files takes **0.76 s**, so re-extraction can be limited to changed documents. Memory (0.88 / 1.6 / 3.2 GB peak RSS) fits 16 GB comfortably; storage is **≈ 3–5 MB** of specs plus 0.3 MB of digests. Without a model the harvest still yields names, usage, env and files from the parser, and the engine degrades to those fields only.

## 2. The research question

### 2.1 As posed by the roadmap

> **R-PROG-9** — Can the extraction run on a host as a one-off background job? Budget: tokens × ms/token (P7: 0.8B Metal 19–36 ms/token); batching; memory; wall-clock for a full surface; incremental refresh when versions change; storage and query path (cells/graph); the no-LLM degradation path.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q9.a` Surface and token volume | program counts per host, doc sizes and token counts (help, man) | the top of the budget arithmetic |
| `Q9.b` Per-program cost | ms/token by model size × prompt and output tokens; measured per-program walls | the model choice per host; the ladder default |
| `Q9.c` Full-surface wall-clock | arithmetic over `Q9.a` × `Q9.b`, strategies S-A…S-D | whether the job is minutes, hours or days |
| `Q9.d` Batching, KV reuse, memory | llama-server slots/batching flags; shared system-prompt prefix; RSS by size | whether to run `llama-server` or a single-process loop; the idle rule |
| `Q9.e` Job mechanics | launchd keys, battery/AC policy, resumability, priority | the harvest job's Rust blueprint (§32.10) |
| `Q9.f` Incremental refresh | doc hashes, version/OS-build keys, re-probe cost | refresh policy after an OS or package update |
| `Q9.g` Storage and query | spec size per program, cells per program, digest size | graph budget and the query path |
| `Q9.h` Degradation | what the deterministic parser yields when no model is available | the no-LLM floor; `parsed` vs `extracted` fields |

### 2.3 Scope

In scope: the job's cost, schedule, resumability, refresh, storage, degradation. Out of scope: which docs exist (R-PROG-3), what the parser recovers (R-PROG-4/7), what is safe to run (R-PROG-10), the Linux corpus counts (R-PROG-8; container harvests).

## 3. Background

### 3.1 What the specification commits to

`§32.7`: "One job, one pass per host, run once and refreshed on change" with six steps; `§32.8`: the harvest "is a one-off per host and may take as long as it takes: it is a background job that pauses, resumes, and reports progress", and the model choice is a per-host capability decision recorded as `harvest.model`, `harvest.measured_on`; the record is consolidated into "`bin.<name>.spec.*` cells, provenance per field, confidence, the documentation hashes, and the harvest record (`harvest.at`, `harvest.model`, `harvest.cost`)". `§30.5`'s one-active-model rule and P7's single-GPU-tenant finding constrain what the job may run beside.

### 3.2 State of the field (what is published, what is measured here)

- **P7 (measured, priors)**: llama.cpp CLI 1.2.0, 0.8B Q4_K_M, Metal **19.3–36.3 ms/token** (best 16.5–19.3 on a free GPU, median 36.3 contended), CPU 29–38 ms/token, peak RSS 764 MiB Metal / 1,259 MiB CPU; MLX 24.4–28.4 ms/token (ceiling, excluded); a concurrent trainer or second Metal server **inverts** the ranking (Metal 36–54 vs CPU 32–38).
- **This round (measured)**: 0.8B prefill 1.48 ms/token, decode 26.1 ms/token; 2B 2.30 / 46.0; 4B 7.40 / 105.9 (contended); load 0.6 s / 3.85 s / 2.25 s; peak RSS 0.88 / 1.6 / 3.16 GB; per-program walls 13.7 s (0.8B, n=16) and 23.5 s (2B, n=8) at a 900-token cap.
- **Published**: *Production-Grade Local LLM Inference on Apple Silicon* (arXiv 2511.05502, 2026) compares MLX, MLC-LLM, llama.cpp, Ollama, PyTorch MPS on an M2 Ultra/192 GB and reports KV/prompt caching and batching behaviour — different hardware, used only for shape; *Profiling LLM Inference on Apple Silicon* (arXiv 2508.08531, 2026) attributes the bottleneck to memory bandwidth and dequantization; neither gives a per-document cost for this workload, which is why the arithmetic below is built from host numbers.
- macOS specifics (measured/referenced): `launchd.plist` keys `ProcessType`, `LowPriorityIO`, `Nice`, `StartInterval` (man page, this host); on battery, maintenance-priority background work defers (`AllowBattery` is false for maintenance priority; 47 of 878 system plists set it — eclecticlight.co, 2026-05-27).

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---:|---:|---:|---:|---:|
| research (fused) | 8 | 160 | — | 0 | 1,773 ms |
| brave | 8 | 158 | — | 0 | 869 ms |
| exa | 8 | 160 | — | 0 | 611 ms |
| parallel | 8 | 160 | — | 0 | 758 ms |
| keenable | 8 | 80 | — | 0 | 659 ms |
| tavily | 8 | 160 | — | 0 | 348 ms |
| firecrawl | 8 | 20 | — | **6** | 517 ms |
| donsetch (paper + code) | 16 | 186 | — | 0 | 1,066 ms |
| **total** | **72** | **1,084** | **618** (354 domains) | **6** | — |

Angles: B1 on-device cost per document/Apple Silicon; B2 llama-server parallel slots and continuous batching; B3 macOS launchd/battery/power policy; B4 incremental indexing by content hash; B5 embedding/vector storage footprint per document; B6 graceful degradation without an LLM; B7 llama.cpp prompt caching/`--cache-reuse`; B8 man-page corpus token volume.

**Degradation seen**: firecrawl returned 7 empty results and 6 errors in this item (vs 1 error in R-PROG-7); the remaining five providers were complete. B5 (storage) returned mostly vector-store marketing pages; the storage numbers below are therefore our own measurements plus the spec's cell model, not a cited source. Queries list and per-call records: `data/program-surface/R-PROG-9-fanout.jsonl`.

## 5. Findings

### 5.1 `Q9.a` — Surface and token volume on this host

| Quantity | Value | Basis |
|---|---:|---|
| system programs (`/bin`, `/usr/bin`, `/sbin`, `/usr/sbin`, unique basenames) | 1,265 | measured, PROG pilot |
| Homebrew programs (`/opt/homebrew/bin`) | 886 | measured, PROG pilot |
| **surface used for the arithmetic** | **2,151** | measured |
| programs with a man page by basename | 957 / 1,265 (75.7 %) | measured |
| programs answering `--help`/`-h` | 99 / 120 sample (82.5 %); union of 10 forms 95/120 | measured |
| median `--help` length | **406 chars ≈ 110 tokens** | measured (bytes/4) |
| `/usr/share/man` files / bytes | 2,985 / 20.6 MB | measured |
| `man1` files / bytes / median | 1,180 / 20.6 MB / 4,973 B | measured |
| `man1` corpus in tokens (bytes/4) | **5.14 M** | modeled from measured bytes |
| `/usr/share/doc` | 283 files, 4.1 MB | measured |
| zsh completion functions | 1,293 | measured (pilot) |

Note the man corpus is concentrated: `man1` alone is 20.6 MB of the 20.9 MB tree, median 5 KB but `curl.1` 228 KB and one page 1.3 MB. A per-program window of 6,000 chars is a deliberate floor; it is not the whole page.

### 5.2 `Q9.b` — Per-program cost, measured and modeled

Per-phase rates (llama.cpp 1.2.0, `-ngl 999 -t 4`, Q4_K_M, temp 0, grammar on, shared host):

| Model | Load | Prefill | Decode | Sampling | Peak RSS | Source |
|---|---:|---:|---:|---:|---:|---|
| Qwen3.5-0.8B | ≈0.6 s (P7) | **1.48 ms/tok** (675 tok/s) | **26.1 ms/tok** (38.3 tok/s) | ≈1.6 ms/tok | **0.88 GB** | measured |
| Qwen3.5-2B | 3.85 s | **2.30 ms/tok** (434 tok/s) | **46.0 ms/tok** (21.8 tok/s) | ≈1.8 ms/tok | **1.6 GB** | measured |
| Qwen3.5-4B | 2.25 s | 7.40 ms/tok (135 tok/s) | **105.9 ms/tok** (9.4 tok/s) | ≈2.6 ms/tok | **3.16 GB** | measured, under concurrent load |

Per-program wall-clock (same 16 docs, 6,000-char window, cap 900 output tokens, 2,240 chars output): **13.7 s mean** at 0.8B (range 7.9–18.0), **23.5 s mean** at 2B (range 12.3–34.1); at an 1,800-token cap 0.8B averaged **20.8 s** (range 7.9–46.7) because the schema let the model fill its arrays. The output bound matters more than the model: the `ls` run at `n=1800` spent 46.7 s emitting a 4.4 KB record (2-R21 §6.1).

### 5.3 `Q9.c` — Full-surface wall-clock (the arithmetic shown)

Let `P = 2,151` programs; prompt = 6,000 chars = **1,670 tokens** (measured on the pilot prompt); spec output = **700 tokens** (measured median ~600–800 at 2B); sampling 1.6 ms/token; load amortised over a batch (negligible).

| Strategy | Formula | 0.8B | 2B | 4B |
|---|---|---:|---:|---:|
| **S-A** LLM per program, 6k window, 700-token spec | 1670·prefill + 700·decode + 700·1.6 ms | **21.9 s** → 13.1 h | **37.2 s** → 22.2 h | **87.6 s** → 52.3 h |
| **S-B** measured pilot means (cap 900) | mean wall | **13.7 s** → **8.2 h** | **23.5 s** → **14.0 h** | not measured |
| **S-C** deterministic first, LLM on residue (700 prompt tok, 200 out) | 700·prefill + 200·decode | **6.6 s** → **3.9 h** | **11.1 s** → **6.6 h** | — |
| **S-D** no LLM (parser only) | `mandoc` walk over the tree | seconds–minutes | — | — |
| idle-GPU 0.8B (P7 19 ms/tok) | 2.47 + 700·0.019 + 1.1 | 16.9 s → **10.1 h** | — | — |

Read together: **the answer to "can this run as a one-off background job" is yes — one night at 0.8B, one long night at 2B, two days at 4B**, and deterministic-first (S-C) brings even 2B under a working day. The 4B row is the reason §32.8 makes the model a capability decision: 4B doubles the day.

**Prefill-only ceiling.** Sending the entire `man1` corpus (5.14 M tokens) through the model once, with no output, is 2.1 h (0.8B) / 3.3 h (2B) / 10.6 h (4B). Reading is not the cost; generating per-program specs is (≈ 10× more).

**Sensitivity.** The three inputs that move the answer: (i) output length — a 350-token spec instead of 700 halves S-A; (ii) window — 3,000 chars instead of 6,000 saves ~1.2 s/program at 0.8B; (iii) the number of programs actually extracted — the union of man/help coverage from the pilot is ~90 %, so ~1,900 rather than 2,151.

### 5.4 `Q9.d` — Batching, KV reuse, memory

- **What the llama.cpp server offers** (this host's `llama-server --help`): `-np/--parallel N` (slots, default auto), `-cb/--cont-batching`, `--cache-reuse N` (reuse KV via shifting on a changed prefix), `--slot-save-path PATH`, `--kv-unified-per-slot N`, `--cache-idle-slots`. Basis: measured flag inventory.
- **Batching is not the lever here.** The workload is a stream of independent, decode-dominated requests (26–106 ms/token) on one 4-thread consumer; batching amortises prefill, which is 2.5 s of a 22 s job at 0.8B. It also collides with P7's measured single-GPU-tenant rule: a second Metal client moves 0.8B decode from 16.5–19.3 to 36–54 ms/token. Recommendation: **single process, single slot, sequential**, optionally `-np 2` for a short help-only batch; measure before enabling. (Not measured on this host: `-np 4` throughput. Basis: modeled + P7 contention.)
- **Shared system prompt**: the extractor's instructions are ~150 tokens of 1,670 prompt tokens (9 %) → KV/prompt-cache reuse saves ≈ 0.22 s per program at 0.8B (1 %), ≈ 0.35 s at 2B. Worth having (`--cache-reuse`), not worth engineering around.
- **Long-page chunking reuses KV**: when a page is split into OPTIONS chunks, the shared prefix is the section header — `--slot-save-path` / `--cache-reuse` is the mechanism; the win is the chunk prefix, not the system prompt.
- **Memory**: peak RSS 0.88 GB (0.8B), 1.6 GB (2B), 3.16 GB (4B) at `-c 8192`, leaving room on a 16 GB host for the interactive model only if the job halts when it is in use (P7's inversion). LLM metal buffers are freed only at process exit; a resumable design should therefore keep **one process** and drive many documents through it rather than spawn one process per program (spawning also pays 0.6–3.9 s load each time).

### 5.5 `Q9.e` — The one-off background job

| Concern | Design | Basis |
|---|---|---|
| Launch | `launchd` user agent; `StartInterval` (one shot every N s) or manual kick; **not** `RunAtLoad` for the heavy phase | man `launchd.plist`: `StartInterval` skips a firing when asleep or still running |
| Priority | `ProcessType = Background`; `LowPriorityIO = true`; `Nice = 10` | man page: Background gets throttled CPU/I/O by the system, preferred over `Nice`/resource limits |
| Battery | before each program, read the power source; if on battery, sleep 60 s and re-check rather than exit | eclecticlight 2026-05-27: maintenance-priority background work defers on battery; `AllowBattery` false by default for maintenance |
| Yield to interactive | pause the loop while the interactive decoder is resident, or place the job's model on CPU (`n_gpu_layers=0`, 29–38 ms/token, 1.26 GB) while a GPU tenant runs | P7 §5 (ranking inversion) |
| Resumable | state row per program: `{name, doc_hash, version, status(pending|running|done|failed|skipped), attempts, model, ms, tokens}`; the unit of commit is one program; on restart resume from `pending` | §32.7 "one pass per host", §32.8 "pauses, resumes, reports progress" |
| Progress | `harvest.progress = done/total`, `harvest.eta_s`, `harvest.cost_ms` written every N programs (a cell write, no log) | §32.8 record fields |
| Ordering | smallest expected cost first: help-only programs, then man pages by size ascending; deterministic parse first so the LLM phase knows its residue | S-C; GUIde's long-page failures (2-R21 §3.2) |
| Timeouts / retries | per-program wall cap (e.g. 90 s at 2B), one retry, then `failed` with the reason; a failed program is not retried on the next refresh unless its doc changed | model of the harvest record |
| Idle rule | run as a single active model, or CPU-only, never beside the trainer (P7 §5) | measured |

### 5.6 `Q9.f` — Incremental refresh on version change

| Key | Store | Cost to recompute | Basis |
|---|---|---|---|
| `os_build` (26C91 here) | once per host | instant | measured |
| man page content hash (sha256 of decompressed bytes) | per page | **2,985 files in 0.76 s**, 288 KB of digests | measured this round (`PROG-r9-man-sha256.txt`) |
| help text hash | per program (only for forms that answered) | help probe: 120 programs × 10 forms in 31.8 s → ~0.05 s per program for 2 forms, so ~100 s for the surface | measured, prior pilot |
| program version (`--version`, brew list) | per program | ~0.05–0.3 s per program | modeled |
| `harvest.model`, prompt version, schema version | per host | instant | §32.8 |

Refresh rule: re-extract a program only if its doc hash, version, or the extractor version changed. On a macOS update, all system man pages change together (this host ships them with one mtime, Dec 19 00:37) → a full re-run of the system half is ~8 h at 0.8B, unavoidable; on a Homebrew bump only the package's programs re-run. Cost of a no-change check for the full host: **< 2 minutes** (0.76 s hashing + ~100 s help probes + version reads).

### 5.7 `Q9.g` — Storage and query path

| Item | Per program | Full surface | Basis |
|---|---:|---:|---|
| spec JSON (0.8B, pretty, includes inflated arrays) | 1.2–4.4 KB (mean ≈ 2.2 KB) | ≈ 4.7 MB | measured outputs |
| spec JSON (2B, compact-ish) | 1.2–2.4 KB | ≈ 3.5 MB | measured outputs |
| compact spec (est. after S2/S5 fixes) | ~1.0–1.5 KB | **≈ 2.5–3.2 MB** | modeled from measured |
| doc digests | 64 B + path | 288 KB (man) | measured |
| rendered docs cache (optional) | — | 20.6 MB man + ~0.9 MB help | measured |
| cells (`bin.<name>.spec.*`, ~20–30 per program) | 20–30 cells | **~43,000–65,000 cells** | modeled from §32.4 record |

Everything fits in a few megabytes: the full host's specs are smaller than one model file. Query path: by name at plan time; the graph returns the spec cells with per-field provenance (`parsed`/`extracted`) and the harvest record, so a resolver can decide whether to trust an `extracted` kind or fall back to asking the program's own help at run time.

### 5.8 `Q9.h` — The no-LLM degradation path

| Field | Parser only | With LLM | Basis |
|---|---|---|---|
| name, section, date, volume | yes (mandoc tree) | same | measured (mandoc `-T tree` header) |
| usage line | yes (SYNOPSIS) | same | measured |
| option names | **yes, 3–44 per mdoc page**; 0 from man(7) pages (fallback: line-start regex, 6–29) | 0.8B 0–25, 2B 6–25 | measured, 2-R21 §5.7 |
| `options[].arg` (takes a value) | heuristic from `Ar` after `Fl` in the tree | `extracted` | measured (tree shows `Op … Fl … Ar when`) |
| `options[].kind` | no | `extracted` | by construction |
| summary | first sentence of DESCRIPTION | `extracted` | by construction |
| env / files | section headings (`ENVIRONMENT`, `FILES`), `.Ev`/`.Pa` where mdoc | `extracted` | modeled on mdoc macro semantics |
| subcommands | `help` output listing / man SEE ALSO | `extracted` | modeled |

The degraded record is still useful: the engine can enumerate options, arity and the usage line from the parser and mark the rest "unknown" rather than wrong. Coverage at the doc level is the larger limit — ~76 % of system programs have a man page and ~82 % answer a help form; the rest (BSD classics such as `wc`, `printf`, `which`, `readlink`) have no machine-readable doc at all and are parser-empty in both paths.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| T1 | Corpus sizes | `stat` over `/usr/share/man`, `du`, byte counts | 2,985 files, 20.6 MB, `man1` 5.14 M tokens; median 4,973 B | feeds §5.1 | `PROG-r7-pilot-corpus.json`, shell |
| T2 | Hash cost | `find … xargs shasum -a 256` | **0.76 s**, 288 KB | refresh is free | `PROG-r9-man-sha256.txt` |
| T3 | Per-size decode/prefill/RSS | `llama-completion --perf` + `ps`/`/usr/bin/time -l` | 0.8B 1.48/26.1 ms/tok 0.88 GB; 2B 2.30/46.0, 1.6 GB; 4B 7.40/105.9, 3.16 GB | feeds §5.2–5.3 | `PROG-r7-pilot-docs/*.err` |
| T4 | Per-program wall | 16 docs @0.8B, 8 @2B | 13.7 s / 23.5 s mean | feeds S-B | `PROG-r7-pilot-*.jsonl` |
| T5 | Server capabilities | `llama-server --help` | slots, cont-batching, cache-reuse, slot-save, kv-unified | batching available, not needed | shell |
| T6 | Background scheduling keys | `man launchd.plist`, battery article | ProcessType/LowPriorityIO/Nice/StartInterval; AllowBattery for maintenance | job design §5.5 | — |

Not run: an end-to-end multi-hour harvest, a `-np 4` throughput comparison, energy measurement (joules/token), and the Linux counts (R-PROG-8's container harvest).

## 7. Observations

1. **Output tokens are ~70 % of the bill.** At 0.8B the 1,670-token prompt costs 2.5 s and a 700-token spec costs 18.3 s. Any policy that shortens the emitted record (compact JSON, no `maxItems` ceilings, no descriptions per option) pays more than any model trick.
2. **A filled `maxItems` array is a silent 2× cost multiplier**: the 0.8B run at `n=1800` spent 47 s on `ls` because it filled every array to the schema limit. A schema with no `maxItems` above 8 would have finished in ~15 s.
3. **One process beats many**: per-program process spawn pays 0.6–3.9 s load; the pilot's 13.7 s mean includes ~0.8 s of load each time (≈6 %). A server loop removes it and the KV cache survives.
4. **The job is GPU-hungry but not memory-hungry** — the 2B model at 1.6 GB leaves 14 GB; the constraint is the §30.5 single-tenant rule, not RAM. Running CPU-only during interactive use (1.26 GB, 29–38 ms/token) is the graceful middle.
5. **Refresh is dominated by help probing, not hashing**: 0.76 s to hash 2,985 pages vs ~100 s to re-probe two help forms across the surface. Probe help only for programs whose binary mtime or version changed.
6. **The `man` corpus is one page away from being small**: 1,180 `man1` pages at a 5 KB median is 5.9 MB; the outlying `curl.1` (228 KB) and one 1.3 MB page are most of the tree's volume.

## 8. Suggestions

1. **S1 — Adopt S-C (deterministic first, LLM residue) as the harvest's default cost model** (days) — 3.9 h (0.8B) / 6.6 h (2B) instead of 8–22 h. Implies: §32.7 step ordering already allows it; state the budget in §32.8.
2. **S2 — Cap the schema, not just the prompt** (<1 h) — no `maxItems` > 8, compact JSON, one summary sentence; halves the decode share. Implies: Annex P schema; 2-R21 S5.
3. **S3 — Run one `llama-server` process with `-np 1 -cb`; do not batch** (days) — sequential, one slot; revisit `-np 2` only for help-only programs and only after a measured throughput test. Implies: §32.10 harvest blueprint; §30.5 note.
4. **S4 — Record the harvest as a resumable state table with `doc_hash` + `version` + `model`** (days) — resume from `pending`; refresh only changed rows; every program commits individually. Implies: §32.4 harvest record, graph schema.
5. **S5 — Ship the degradation path as a first-class mode** (days) — if no model is available (or the host is below the floor), run S-D and mark `kind`/`summary` unknown; the engine's resolver must accept records with `parsed` fields only. Implies: §32.4 trust levels, resolver contract.
6. **S6 — launchd background + battery check, not a daemon** (days) — `ProcessType=Background`, `LowPriorityIO`, `Nice 10`, pause on battery, resume on AC. Implies: §32.10 blueprint (`codex-progsurface` job).

## 9. Summary

- Surface to cost: **2,151 programs** (1,265 system + 886 brew); median help 110 tokens, `man1` 5.14 M tokens; 76 % of system programs have a man page.
- Decode dominates: 26.1 / 46.0 / 105.9 ms/token for 0.8B/2B/4B; prefill 1.48 / 2.30 / 7.40 ms/token; per-program wall 13.7 s (0.8B) and 23.5 s (2B).
- Full surface: **≈ 8–13 h at 0.8B**, **≈ 14–22 h at 2B**, **≈ 52 h at 4B**; deterministic-first: **≈ 3.9 h / 6.6 h**.
- Memory 0.88 / 1.6 / 3.16 GB; batching not needed (decode-bound, single-tenant rule); shared-prompt KV reuse is ~1 %.
- Refresh: 0.76 s to hash the whole man corpus, ~100 s to re-probe help; re-extract only changed programs.
- Storage ≈ 3–5 MB of specs + 0.3 MB digests (~43–65k cells).
- Degradation: parser gives names/usage/args; everything else unknown — usable.

## 10. Conclusion

Position: **the harvest is a one-off background job in the half-day-to-day class at 0.8B, a day at 2B, and two days at 4B**; make deterministic-first plus a compact schema the default and the budget drops to hours. Confidence: moderate — every rate is measured here, the totals are arithmetic on measured inputs, and the untested parts are the multi-hour end-to-end run, the multi-slot throughput comparison and energy. What would change it: a measured 8-hour run of the S-C pipeline on this host (actual per-program mix, failures, real output sizes), and a `-np 2/4` test showing a throughput gain large enough to overturn the single-tenant rule.

## 11. Sources

**Primary (measured)**: P7 `docs/2-research/data/closeout/P7-m1-acceleration.md` (§1.1 table); this round: `PROG-r7-pilot-*.jsonl/-score.json`, `PROG-r9-man-sha256.txt`, `PROG-pilot-macos27-census.json`, `PROG-pilot-macos27-helpforms.json`, `PROG-r7-detparse.json`; `llama-server --help` (1.2.0) and `man launchd.plist` on this host.

**Published**: *Production-Grade Local LLM Inference on Apple Silicon: A Comparative Study of MLX, MLC-LLM, Ollama, llama.cpp, and PyTorch MPS*, arXiv 2511.05502 (2026); *Profiling Large Language Model Inference on Apple Silicon: A Quantization Perspective*, arXiv 2508.08531 (2026); eclecticlight.co, *Which tasks require mains power?* (2026-05-27); llama.cpp `tools/server/README.md` (slots/batching/cache-reuse flags); *The Command Line GUIde* arXiv 2510.01453 (2025-10) for long-page failure cost.

**Secondary**: enumerations of Apple Silicon tokens/s benchmarks (`llmcheck.net`, `presenc.ai`, 2026 — not used for numbers); llama.cpp GitHub discussions 13606/4130 (prompt caching, read for context only).

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §32.8 | state the per-host budget class: 2,151 programs → 4–13 h at 0.8B, ~1 day at 2B; harvest is an overnight job |
| spec §32.7 / §32.10 | run one `llama-server` process (`-np 1`), state table per program (`doc_hash`, `version`, `model`), resume from `pending` |
| spec §32.4 | `harvest.progress`, `harvest.eta_s`, `harvest.cost_ms`; docs cache optional (20.6 MB) |
| spec §32.9 / resolver | degraded record must be honoured: `parsed` fields only, `kind`/`summary` unknown |
| R-PROG-8 (`2-R22`) | Linux surface counts and their man-corpus token volume feed the same arithmetic |
