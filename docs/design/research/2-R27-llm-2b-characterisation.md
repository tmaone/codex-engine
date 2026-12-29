# 2-R27 — Qwen3.5-2B on the program-surface extraction task: performance characterisation, requirements, failure modes, prompt craft

| Field | Value |
|---|---|
| Item | `R-PROG-7` evidence → `2-R27` (the 2B deep-dive behind `2-R26` and spec §32.7/§32.8) |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row `R-PROG-7` |
| Feeds | spec §32.7 step 5 (extractor contract, grammar, validation gate), §32.8 (model ladder), Annex Q (evaluation protocol v3.2), §29.4 (runtime budgets) |
| Prior | `2-R25` (first 60-doc pass), `2-R21` (pilot, T1–T6), `2-R23` (on-host budget) |
| Date | 2026-12-23 |
| Status | complete: 600-run ablation (150 docs × 4 levels), 150-doc cross-model arms, 8 experiment arms, host sweeps (prompt length, ctx, threads, batching, determinism) |
| Host | Apple M1, 16 GB unified memory, macOS 27.3.1, **shared** (desktop load: WindowServer / Spotlight / wallpaper; load average 3.4–8.3 during the runs) |
| Model / runtime | `Qwen3.5-2B-Q4_K_M.gguf`, 1,280,835,840 bytes (1.28 GB); llama.cpp 1.2.0 (build 13368, 7b923e60a), `llama-server`, Metal `-ngl 99`, `-c 8192 -t 4 -np 1 --no-warmup`, greedy (`temp 0, top_k 1, seed 42`), `cache_prompt: false` |
| Artifacts | `EVAL150-summary.json`, `EVAL150-scored-*.jsonl`, `EVAL150-2B-*.jsonl`, `char-*.jsonl`, `char-loadtimes.txt`, `cap7k.jsonl` under `docs/2-research/data/program-surface/` and `~/.hermes/cache/scratch/codex-research-R1/eval150/` |

## 1. Verdict

On this host Qwen3.5-2B Q4_K_M is **compute-bound at about 31 generated tokens per second and 500 prompt tokens per second**, flat across context sizes and thread counts above 4, with **no gain from batching** (4 concurrent requests: aggregate 10.5 vs 8.9 tok/s, per-request latency ×3.4). Model load is ~1.2 s and resident memory 1.63–1.67 GB at 8,192 context. A 12,000-character document costs ~5.4 s before the first token and a typical P2 answer (median 203 generated tokens) ~6.5 s more; the median document is much smaller (533 prompt tokens, 1.1 s) so **the 8.14 s median per document at P2 is ~85 % generation**, while for the long man pages prompt and answer cost about the same. The 100-option ceiling is what makes the long answers long. Validity is a property of the preamble, not of the grammar (the GBNF never produced malformed JSON; every invalid record was a run to the 3,500-token cap), and the failure modes are three named loops — **duplicate fill** (the dominant one, 9 docs at P2, 24 at P1, 32 at 0.8B), **whitespace runaway** (7 of P1's 15 truncations, caused by an unbounded `ws` in the grammar) and **the option-less-page reflex** (generic `-h -v --help` tables on pages with no options; 5 docs at P2 carry 171 of its 219 invented names). One regex-and-substring gate after generation removes every invented name at 0 ms, one sentence of preamble doubles recall, and nothing else in the measurement (enum grammar, `kind` field, tighter caps, chunking, batching, more threads, larger context) is worth its cost for the default path.

## 2. How it was measured

Repeated `/completion` calls on one live server (`char_sweep.py`, `bench_tps.py`, `bench_batch.py`); for each configuration the server was restarted (`char_all.sh`), its `/health` polled until `ok` (that wait is the load time), RSS read with `ps -o rss=` on the server process after the sweep (KB), and per-request timings read from llama.cpp's own `timings` object (`prompt_per_second`, `predicted_per_second`, `prompt_ms`, `prompt_n`). Prompt lengths were produced by repeating the longest man page and cutting to 500 / 2,000 / 4,000 / 8,000 / 12,000 characters, so token counts are those of real documentation text (≈4.35 chars per token). Generation throughput is reported for 64-token answers (sweep) and 200–300-token answers (batch) because short generations over-read the rate; sustained throughput is the 3,500–7,000-token loops of the ablation. Failure-mode counts come from the scored 600-run ablation plus the 0.8B and 4B arms (`2-R26`).

## 3. Prompt processing and time-to-first-token

`-c 8192 -t 4 -np 1` (default flags), 2B, one request at a time:

| Prompt chars | Prompt tokens (`prompt_n`) | Prompt eval (s) | Prompt t/s | TTFT (s) | Gen t/s (64 tok) |
|---|---|---|---|---|---|
| 500 | 280 | 0.60 | 466 | 0.60 | 33.7 |
| 2,000 | 680 | 1.39 | 489 | 1.39 | 32.4 |
| 4,000 | 1,060 | 2.10 | 506 | 2.10 | 33.0 |
| 8,000 | 1,824 | 3.52 | 517 | 3.52 | 33.2 |
| 12,000 | 2,758 | 5.43 | 508 | 5.43 | 32.7 |

- **Prompt evaluation is linear and cheap-ish: ~1.95 ms per token (≈500 t/s).** TTFT is the prompt eval time plus ~50 ms of template/HTTP overhead; there is no prefill burst or warm-up step (`--no-warmup` costs nothing measurable here because the first request is the measurement).
- Tokenisation of this corpus: **~4.35 chars per token** (12,000 chars → 2,758 tokens; 8,000 → 1,824). The longest prompt in the ablation is 3,357 tokens.
- The 12,000-char window is therefore **5.4 s of prompt**. The P2 median document is far smaller (533 prompt tokens — 1.1 s — and a 203-token answer, 6.6 s), so the 8.14 s median per document is mostly generation; for a 12k-char man page the prompt (5.4 s) and a 100-option answer (3,500 tokens, ~110 s) or a normal answer (200 tokens, 6.5 s) are what the budget is made of.

## 4. Generation throughput

| Condition | Gen t/s | Notes |
|---|---|---|
| 64-token answers (sweep. ctx 8192) | 32.4–33.7 | short-run rate, upper bound |
| 200–300-token answers (`bench_tps`, ctx 8192) | 30.8–30.9 | steady state |
| sustained loop (3,500–7,000 tokens) | 30.9–31.8 | no decay over 7k tokens |
| ctx 2048 / 4096 | 29.9–30.5 | same, within noise |
| threads 6 / 8 (12k prompt) | 29.4 / 29.1 | slower than 4 |

**Generation is ~31–33 tokens/s on this host, i.e. ~30 ms per token**, flat with context length and slightly *worse* with more CPU threads (Metal already does the matmuls; extra threads add contention). A 3,500-token answer takes 110 s; a 100-option fill costs ~110 s of compute for nothing.

## 5. Memory and disk

| Item | Measured / known |
|---|---|
| Model file | 1,280,835,840 bytes (1.22 GiB); 0.8B 532,517,120 B (0.50 GiB); 4B 2,740,937,888 B (2.55 GiB) |
| RSS, 2B, `-c 8192 -np 1` | **1.63–1.67 GB** (1,665,824 KB after the 12k sweep) |
| RSS, 2B, `-c 2048 -np 1` | 1.56–1.59 GB |
| RSS, 2B, `-c 4096 -np 1` | 1.58–1.61 GB |
| RSS, 2B, `-c 32768 -np 4` (4 slots × 8192) | 2.02 GB |
| RSS, 4B, `-c 8192 -np 1` | **3.15 GB** (3,146,144 KB; file 2.55 GiB + KV) |
| RSS, 0.8B, `-c 8192 -np 1` | **0.82 GB** (823,152 KB) |
| Model load (start → `/health` ok, page cache warm) | 1.06–1.23 s |
| Disk | model file only; no dataset copy needed at inference (the extractor reads text). 2B + 0.8B + 4B weight set = 4.6 GB |

KV cost ≈ 100 MB per 8,192-token slot at the default f16 cache; `-ctk q8_0 -ctv q8_0 -fa on` did **not** speed generation up on this host (27.0 vs 32.7 t/s at 12k, 30.0 vs 32.4 at 2k) and is not recommended. Budget **1.7 GB RSS for the 2B extractor** (the `slim` tier's 400–700 MB cannot hold it; `standard` 2.0–2.5 GB can, with room for the ONNX embedding model).

## 6. Context size

| `-c` | RSS | Prompt t/s | Gen t/s | What fits |
|---|---|---|---|---|
| 2048 | 1.56–1.59 GB | 455–505 | 29.9–30.5 | ~1,900 prompt tokens + answer: **8,000 chars with 64 tokens of output** fit; 12,000 chars (2,758 tok) does **not** |
| 4096 | 1.58–1.61 GB | 458–504 | 30.0–30.4 | 8,000 chars + answer fit with room |
| 8192 | 1.63–1.67 GB | 466–517 | 32.4–33.7 | 12,000 chars (2,758 tok) + the 3,500-token worst-case answer = 6,258 → fits with 1,900 to spare |
| 16384 | — | — | ~31 | used only for the 7,000-token cap-doubling check |

Context size costs ~100 MB per 8k and nothing in throughput. **8,192 is the right size for the 12k-char window + 3,500-token cap** (the cap-doubling check needed 16,384 and a longer cap, which is the case where ctx must grow). Prompt truncation is silent on the server side: a prompt longer than the slot is cut and `tokens_evaluated` reflects the cut, so the client must check `tokens_evaluated` against the tokenised prompt length (this is how `window_chars` was verified in the runs: max `tokens_evaluated` 3,357).

## 7. Thread count

| `-t` | Prompt t/s (12k chars) | Gen t/s (12k chars) |
|---|---|---|
| 4 | 508 | 32.7 |
| 6 | 496 | 29.4 |
| 8 | 496 | 29.1 |

Default 4 threads is the best of the three on this host; do not raise it. (With `-ngl 99` the GPU does the work; the CPU threads only feed it and add contention.)

## 8. Concurrency / batching

`-np 4 -c 32768` (4 slots × 8,192):

| Load | Wall | Per-request | Output tokens per wall second |
|---|---|---|---|
| 1 request, 85 tokens | 9.6 s | 9.6 s | 8.9 |
| 4 concurrent, 85 tokens each | 32.3 s | 32.1–32.3 s | **10.5** |

The probe repeats the same ~2k-token prompt in every slot (`cache_prompt: false`, so no shared prefix) and asks for 85 tokens, so a single request is ~6.5 s of prompt + ~3 s of generation. Four concurrent requests finish in 3.4× the single-request time rather than 4×: the 18 % aggregate gain is overlapped prompt processing, not faster generation.

4× the work for 1.18× the aggregate and 3.4× the per-request latency: **generation is memory-bandwidth bound, not slot bound — do not batch 2B**. For a queue of documents, run one slot sequentially (as the ablation did); it is faster per document than any concurrent configuration and the numbers stay comparable to `2-R25`. Cost of the 4-slot configuration: +0.36 GB RSS.

## 9. Determinism, stop and EOS behaviour

- **Greedy determinism — byte-identical.** The same `man-02` prompt at P2 run twice back to back (ctx 8192, temp 0, top_k 1, seed 42) returned the **same 546-token output, sha256 prefix `bea256feca292526` both times** (24.09 s vs 24.02 s), and that hash equals the stored P2 run record for `man-02` (`EVAL150-2B-P2.jsonl`, 546 tokens, 23.78 s). Determinism holds across server restarts and across run sessions, so a re-run of a document is a valid regression check.
- **Stop behaviour.** The grammar is the stop condition: generation ends when the JSON object closes (`stop_type == eos` in 100 % of the P2/P3 runs) or at `n_predict` (`length`). There is no `\n` or stop-string stop in the extractor; the no-think template (`<think>\n\n</think>\n\n`) already closes the think block, so no `<think>` tokens are generated and no `</think>`-watching stop is needed. With P2 the answers close the object at a median of 203 tokens (150 docs); the maximum non-truncated answer is 2,297 tokens.
- **EOS is not a completion signal you can trust** — `eos` also arrives when the model closes an empty list (the bounded-`ws` experiment: 84 tokens, `eos`, zero options). Validity of the JSON says nothing about whether the answer contains the options; score it.
- **Seed.** With `temperature 0` the seed does not change the sampled token (argmax), so `seed` only matters if the sampler is changed; keep it fixed for reproducibility of the logs.

## 10. Failure modes

### 10.1 Taxonomy over the 2B 600-run ablation plus the 0.8B arm (documents, non-exclusive, 150 per level)

| Class | P0 | P1 | P2 | P3 | 0.8B P2 | Trigger and evidence |
|---|---|---|---|---|---|---|
| ok (no class) | 74 | 61 | **130** | 126 | 63 | |
| truncated_cap (3,500 tokens) | 2 | 15 | 0 | 0 | 8 | model never closes the object |
| invalid_json | 2 | 15 | 0 | 0 | 8 | *always* a truncation; no malformed JSON from the GBNF in any of the 800 runs |
| duplicate_fill (listed ÷ unique > 1.3) | 18 | 24 | 9 | 9 | 32 | pads `options` to the ceiling; 100 listed for 2 unique names (`man-01`) |
| repetition_names (compound or > 60 chars) | 4 | 6 | 0 | 0 | 1 | `--no-quiet-quiet-quiet-verbose`; 0.8B `NUMFMT(2)…NUMFMT(99)` |
| invented_names | 53 | 60 | 15 | 17 | 28 | see 10.3 |
| dash_dropped | 10 | 3 | 4 | 3 | 54 | 2B: `-eqn delimiters` typed without the dash; 0.8B: 486 of 1,994 tokens |

### 10.2 The three loop modes

1. **Duplicate fill** (dominant). The model lists the same name or a compound of it until the array ceiling: `man-01` at P0 returns 100 entries for 2 unique names (`-d del, --delimiter del, -d del, --del…`), `sub-13` at P2 returns 100 names of which 61 are compounds (`--expr-from-file name path`), `help-00` at P3 returns 100 invented names. It starts when the preamble does not say what to do (P0/P1) or when the doc has nothing to list (P2/P3 on option-less pages). It is *legal* under the grammar, so it shows up as valid JSON; only the `listed/unique` ratio and `len == maxItems` betray it.
2. **Whitespace runaway.** The grammar's `ws ::= [ \t\n]*` is unbounded; the model starts a new indented line and emits tabs until the cap (7 of P1's 15 truncations; `man-06` output is 3,500 tokens of tabs). This class only exists because the grammar allows it: bounding `ws` to ≤ 8 removes it, bounding to ≤ 4 removes the content too (`2-R26` §5 e, both measured).
3. **Option-less-page reflex.** On a page whose subject is not a CLI (printf(3)-style man pages, `xzdiff --help`, `man` itself) the model produces a plausible generic table (`-h -v --help`, `-a -d -e`, function names as options). 16 option-less docs carry 125 of P2's 219 invented names (5 of them 123); 4B did the same on `flock(2)` in `2-R25`. No prompt wording tried here removed it; the closed-world gate does.

### 10.3 Where the invented names come from (2B P2, 150 docs)

219 invented names in 15 docs: `sub-13` 61 (fill), `man-46` 38, `help-00` 37, `man-12` 19, `man-44` 17, `help-06` 13, `man-13` 12, `man-26` 6 — the rest ≤ 3. The 16 option-less docs carry 125 of the 219 (5 of them 123); at P3 they carry 194 of 386. At P3 the same class grows to 386 names in 17 docs (`help-00` 100, `man-22` 89 compounds `re2c:yyfill:enable=1`); the P3 sentence "documentation of a program distributed by default with a Linux (or macOS) system" is what tips those two docs into filling.

## 11. Requirements and recommended llama.cpp flags

| Resource | Minimum (2B extractor) | Recommended |
|---|---|---|
| RAM (RSS) | 1.7 GB with `-c 8192 -np 1` (1.6 GB at `-c 2048`) | budget 2.0 GB; `standard` tier fits, `slim` (400–700 MB) does not |
| Disk | 1.28 GB model file (Q4_K_M) | 1.3 GB; 4.6 GB if 0.8B/2B/4B are all kept |
| Compute | Metal (M1) or AVX2 CPU; ~500 prompt tok/s, ~31 gen tok/s here | Apple GPU with `-ngl 99`; CPU-only would be several times slower (not measured here) |
| Load time | ~1.2 s warm page cache | pre-load at engine start |

Recommended flags (measured):

```
llama-server -m Qwen3.5-2B-Q4_K_M.gguf -ngl 99 -c 8192 -t 4 -np 1 --no-warmup
```

- `-c 8192`: holds the 12k-char window (2,758 tokens) plus the 3,500-token worst-case answer; `-c 2048` is enough for help/sub docs (≤ 8k chars) if memory is tight.
- `-t 4`: best of 4/6/8; do not raise.
| `-np 1`: batching gains 1.18× aggregate for 3.4× latency; one slot, sequential.
- Do **not** use `-ctk q8_0 -ctv q8_0 -fa` for speed here (measured slower).
- `--no-warmup` is fine: the first request pays only its own prompt.
- Greedy: `temperature 0, top_k 1, seed 42`; do not add a repetition penalty without re-measuring the fill (it changes loop behaviour and the recall baseline).
- The client must send `cache_prompt: false` for run-to-run comparability (prompt caching would reuse the preamble only, ~50 tokens, and makes timings depend on request order).

## 12. Prompt and preamble craft (what the 600 runs say)

1. **Describe the output.** The one-line instruction ("Extract the options from this documentation into the JSON schema") leaves the model to guess the shape; recall 46.5 %, invented 22.9 %. Listing the three fields, "each by its exact name as printed", "keep its leading dashes", "do not invent — use only names that appear in the text", "copy names verbatim, including dashes", "output only the JSON" moves recall to 78.3 %, invented to 10.2 %, validity to 100 % and truncation to 0 (P2 − P0: +31.8 recall, −12.7 invented, −0.8 s).
2. **Do not open with a role.** A principal-engineer role sentence *without* the task description made things worse than no preamble at all (P1: valid 90 %, recall 39.3 %, truncated 15). With the task description the role is neutral (P2 keeps it; it costs nothing), so keep it if the house style wants a role — but it is the description that carries the result.
3. **Do not add "this is documentation of a program distributed by default with a Linux (or macOS) system".** It adds 0.5 recall points and **+6.7 points of invented names** (17 docs vs 15, 386 names vs 219) — a system-context sentence invites the model to enumerate what such a program "usually" has. Drop P3.
4. **A ceiling is a target.** With `maxItems: 100` the model fills to 100 on 9 docs at P2, 24 at P1, 32 at 0.8B. The preamble's "list each at most once" is not enough on its own; the ceiling must be flagged when reached (`len == maxItems`), and the worst-case cap should be derived from the schema (100) but reported, not trusted.
5. **Say what to do when there is nothing.** The option-less pages are where invention concentrates; an explicit "if the text lists no options, return an empty list" is the untested candidate (the experiments did not try it; the closed-world gate makes it unnecessary for correctness, and it would save the 2–6 s of generation spent inventing). Proposed, not measured.
6. **No-think template.** `assistant\n<think>\n\n</think>\n\n` keeps the reasoning block empty; the model never emits a think block and the grammar starts at `{`. Keep it — with thinking on, the grammar would have to allow the think block and the budget would double.
7. **Document framing.** `Program: <name>` + the text worked; do not add the file path or the man section (the model used the program name in the summary correctly on all 150 docs it summarised).

## 13. Improvements with measured cost

| Improvement | Measured gain | Measured cost | Verdict |
|---|---|---|---|
| P2 preamble (vs P0/P1/P3) | +31.8 / +36.4 recall, −12.7 invented, −0.8 s | none | **adopt** |
| Closed-world gate after generation | invented 10.2 → 0 %, `ok` docs 130 → 146 | recall −0.1, 0 ms | **adopt** |
| Flag `len(options) == maxItems` / `listed/unique > 1.3` | catches 9 (P2), 24 (P1), 32 (0.8B) fills | 0 ms | **adopt** as a failure signal |
| `ws ::= [ \t\n]{0,8}` | removes whitespace-runaway class (7 of P1's 15 truncations) | bound ≤ 4 empties the lists (measured); +latency is the model's, not the grammar's | **adopt** at ≥ 8, as a net |
| Chunk docs > 12k chars | recall 47.9 → 86.1 on the 9 long docs | 4.3× latency (88 s), invented 19.3 % before the gate | **adopt** for the long tail only |
| `kind` field in the schema | invented 0.9 % without the gate | +53 % latency, +69 % tokens, −6.3 recall | only if kinds are needed; gate first |
| Per-doc enum grammar | invented 0.1 %, −11 % latency | −4.7 recall, per-doc grammar | only for short candidate lists |
| 4B instead of 2B | +2.6/+1.7 recall on matched 50 | 1.8× latency, 3.15 GB RSS vs 1.67 GB | only where recall is worth 2× the memory |
| Batching 4 slots | aggregate +18 % | per-request ×3.4, +0.36 GB | **do not** |

## 14. Limits

- **One host, shared desktop.** The M1 was not quiet: WindowServer, Spotlight and the wallpaper were active and load average was 3.4–8.3 during parts of the runs. Throughput numbers are therefore a lower bound; the *relative* comparisons (threads, ctx, batching, grammar variants) were taken in the same session and are the reliable part.
- **One quantisation (Q4_K_M), one sampler (greedy), one model revision.** Q8 or f16 weights, or a repetition penalty, would change throughput and the fill behaviour; not measured.
- **Sweep text is one long man page repeated to length**, so token/char ratios (≈4.35) are those of prose-heavy roff text; option-heavy help text tokenises slightly denser (2,758 tokens for 12,000 chars of man page vs ~3,000 for help text with long options).
- **RSS is process RSS, not unified-memory pressure**; on Apple Silicon the GPU share of the unified memory is inside the same number, and the OS page cache is not.
- **The 7,000-token cap check ran on 2 docs** (`man-06` P1 whitespace runaway: 7,000 tokens, still at the cap, 226 s; `man-31` P0 duplicate fill: closed at 3,511 tokens with 100 items, 121 s); it establishes the loop behaviour, not a distribution.
- **Failure taxonomy is lexical** (`ok` means "none of the classes fired"), not a judgement of whether the extraction is semantically right.
