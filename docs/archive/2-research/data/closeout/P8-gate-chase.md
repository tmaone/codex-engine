# P8 — Gate chase: compact-whitespace and bounded-bounds `IntentFrame` grammars on the 200-prompt set

| Field | Value |
|---|---|
| Probe | `P8` (close-out pass, after P2) |
| Closes | the P2 §6 gap "whether a compact-whitespace grammar or tighter `maxItems` lifts the rate" and the P2 §8/§5.3 next step; chases the roadmap 20-17 exit ("0.8B decodes a valid `Contract<Skeleton>` ≥ 99 % of 200 prompts") |
| Feeds | roadmap 20-17 exit wording, 20-18 (grammar bounds are prompt design) |
| Date | 2026-12-22 22:20–23:17 CET |
| Host | macOS 27.3.1 arm64, Apple M1, 16 GB; shared: LoRA-training + ML-accel benchmark siblings active at start (1-min load 11.5–16.5 at 22:20), winding down 22:30–22:40; a sibling probe's own `llama-server` present from ~23:05. Per-run `loadavg` in every record (§3.5) |
| Runtime | llama.cpp **1.2.0** (build 13368, commit `7b923e60a`), `/opt/homebrew/bin/llama-server`, Metal (`-ngl 99`), 4 threads, `-c 8192`, `-np 4` (4 slots × 2048 ctx), seed 42, `cache_prompt:false` |
| Models | Qwen3.5-0.8B Q4_K_M (532,517,120 B, sha256 `bd258782…`), Qwen3.5-2B Q4_K_M (1,280,835,840 B, `aaf42c8b…`), Qwen3.5-4B Q4_K_M (2,740,937,888 B, `00fe7986…`), read-only from `codex-research-R1/models/` |
| Status | complete for the 0.8B (3 variants × 200) and the best variant at 2B and 4B (200 each) + 27-prompt partial at 2B/tight; **Contract compact stops at n=15** (see §5.6) |
| Evidence grade | **measured** for every number in §4 (per-prompt JSONL on disk); the "cannot truncate" claim is **measured** worst-case-document token counts (§3.2) |
| Artifacts | `data/closeout/P8-gate-chase.md`, `P8-0.8B-{if_compact,if_tight,if_flat,contract_compact}.jsonl`, `P8-2B-{if_flat,if_tight}.jsonl`, `P8-4B-if_flat.jsonl`, `P8-aggregate-*.json`, `P8-bounds*.json`, `P8-detail*.json`, `P8-probe.json`, source + schemas + GBNFs in `P8-src/` |

## 1. Verdict

**The gate is reachable — at 0.8B, not by compacting whitespace alone, but by making the grammar's
maximum accepted document shorter than `max_tokens`.**

1. **Compact whitespace alone lifts the 0.8B from 11.5 % to 97.5 %** (195/200 valid and non-empty
   `IntentFrame`, truncation 89 % → 2.5 %) at cap 1024. It is *not* enough for 99 %: the compact R2
   grammar still accepts a **10,585-token** document (8 objects × 16 candidates × 256-char strings),
   175/200 outputs still fill the object array to its `maxItems: 8`, and the 5 failures are all
   `finish_reason=length` at 1024.
2. **Bounded bounds close the gate at 0.8B: 200/200 (100 %) schema-valid and non-empty**, 0 % truncation,
   three times fewer tokens. `if_tight` (R2-compatible: 2 objects, 2 candidates, 48/32-char strings; worst
   accepted document **366 tokens** vs cap 640) → 200/200; `if_flat` (8 scalar slots, no object array;
   worst document **169 tokens** vs cap 384) → 200/200. Truncation becomes structurally impossible, so
   schema validity is 100 % by construction; only non-emptiness is left to the model, and the 0.8B
   filled it on all 200 prompts.
3. **Bigger is not better for this gate.** On the same flat grammar the 2B scores **96.0 %** valid+non-empty
   (100 % valid, but 8/200 empty frames — every "install the package listed in X" prompt is answered
   with all-null slots) and the 4B **99.0 %** (2 empty frames) — so 2B *misses* the 99 % clause and 4B
   only just meets it, while the 0.8B is at 100 %. The 0.8B is also the cheapest (1.31 s/prompt vs
   2.20 s and 4.15 s at 4-way batching) and the most literal per parameter (78 % of emitted strings are
   exact prompt substrings vs 72 % for 2B; the 4B is better still at 93 %).
4. **Semantics improve only with a better schema shape, and not enough for the semantic half.** Removing
   the `role` field from the grammar (flat) turns `source` from 0 % (both object-shaped grammars, where
   every object is labelled `role:"destination"`) to 82 % at 0.8B / 94 % at 4B, and exact-match from 0 %
   to **20.0 % (0.8B) / 42.0 % (4B)**. The residual field errors are constraint precision (0.8B emits a
   constraint on 38 of 39 prompts whose gold has none; ckey 31 %) and intent (56–69 %).
5. **For the `Contract` target the same remedy is untested.** `contract_compact` (R2 Contract schema,
   compact GBNF, cap 1024) was stopped at n=15: 8 valid, 7 truncated at 1024 (tokens mean 563). Its
   untyped `do`/`branches` recursion (P2 §5.2) is not a whitespace problem; the bounding fix
   (acyclic node list + `maxItems`) is the next probe, and on the IntentFrame evidence it is the only
   thing that will make the Contract gate reachable.

## 2. What this closes and what it does not

P2 left open: "whether a compact-whitespace grammar or tighter `maxItems` lifts the rate" (P2 §6) and
"a prompt-side bound (grammar `maxItems` cut to 2–3, compact JSON enforced, or a decode-time stop on
repeat)… exactly untested here" (P2 §1). This probe runs those three prompt-side bounds on the same
200 prompts, same template, same greedy decode, at 0.8B and (best variant) 2B and 4B, and answers:
**`maxItems`/string bounds + compact whitespace lift 0.8B IntentFrame validity to 100 %; whitespace
alone to 97.5 %; a stop sequence at the closing brace makes it worse (0/5, §5.5).** It does not close:
the `Contract` target under bounded bounds (§5.6), the lowering path (`IntentFrame → Contract`), the
accept rate on real traffic, or the 2B/4B GPU tax (2-R2 try-out 8).

## 3. Method

### 3.1 Variants

| Variant | Schema | GBNF | Change vs R2 | cap |
|---|---|---|---|---|
| `if_compact` | R2 `IntentFrame` unchanged | 52 rules, regenerated, then `space ::= ""` | whitespace only | 1024 |
| `if_tight` | `P8-schema-if-tight.json`: same shape/fields as R2, `objects` `maxItems 2`, `candidates` `maxItems 2`, `maxLength 48` (literal/candidates/success/fallback), `constraints` `maxItems 1`, value `maxLength 32` | 52 rules, compact | bounds only (R2-compatible subset) | 640 |
| `if_flat` | `P8-schema-if-flat.json`: 8 scalar slots, no arrays — `goal`, `source`, `destination`, `pattern`, `constraint:{key,value}|null`, `mode`, `limit`, `confidence` (all required; nullable ones typed `[T,null]`) | 33 rules, compact | shape + bounds | 384 |
| `contract_compact` | R2 `Contract` unchanged | 600 rules, compact | whitespace only | 1024 |

All grammars were generated by R2's own converter driver (`gbnf_driver`, `libllama-common` at
`7b923e60a`) from the schema JSON (`P8-src/P8-make-grammars.py`, `P8-src/P8-grammar-manifest.json`);
compact = replacing the converter's single `space` rule
(`space ::= | " " | "\n"{1,2} [ \t]{0,20}`) with `space ::= ""`. No other rule in any of the four
grammars contains a space literal (checked; manifest field `other_space_literals: []`). The regenerated
`if_pretty` GBNF is byte-identical to the committed `R2-intentframe.gbnf` (52 rules, 3,721 B), so the
only difference from P2 is the whitespace rule. `if_tight` outputs are a strict subset of the R2 schema:
**200/200 also validate against `R2-schema-intentframe.json`** (`r2_schema_compatible_valid`, §4.1).

### 3.2 Bounds: when truncation is impossible

For each grammar a "longest accepted document" witness was built from the GBNF rule order (max array
lengths, max string lengths, longest number form) and tokenised with the model's tokenizer
(`/tokenize`, identical counts on 0.8B and 4B tokenizers; `P8-bounds.json`, `P8-src/P8-bounds.py`):

| Variant | worst-case accepted document | cap | cannot hit cap |
|---|---|---|---|
| `if_compact` | 38,038 chars = **10,585 tokens** | 1024 | **no** (10.4× the cap) |
| `if_tight` | 886 chars = **366 tokens** | 640 | yes (0.57×) |
| `if_flat` | 371 chars = **169 tokens** | 384 | yes (0.44×) |

The witness uses printable no-escape strings; the `char` rule also admits `\uXXXX` (6 chars per unit),
so an escape-heavy output can be longer. Measured maxima over 200 prompts are far below the caps:
`if_tight` 163 tokens (max), `if_flat` 107 (0.8B) / 74 (2B) / 67 (4B). The claim used in §1 is
therefore "worst-case witness < cap and measured max < cap"; the escape case is noted as the only
theoretical loophole.

### 3.3 Decode

`llama-server` `/completion`, `grammar` = the GBNF text, **temperature 0, top_k 1, seed 42,
`cache_prompt:false`**, no-think template identical to P2 (`P2-run.py`'s `TEMPLATE`). Request caps:
1024 (`if_compact`, `contract_compact`), 640 (`if_tight`), 384 (`if_flat`; also 2B/4B).
System prompts: `if_compact` and `contract_compact` reuse P2's verbatim; `if_tight`/`if_flat` name the
same fields with the tight bounds and, for flat, the slot semantics (verbatim in `P8-probe.json`).
Requests were issued 4 at a time against `-np 4`. **Batching did not change greedy outputs**: a 5-prompt
`if_flat` run at concurrency 1 and concurrency 4 produced byte-identical `raw` strings (5/5,
`P8-smoke-flat-c1.jsonl` vs `P8-smoke-flat-c4.jsonl`). Latencies are 4-slot-batched (per-request
~3–4× single-stream, aggregate throughput preserved: per-slot `tg` 15–18 t/s, i.e. ~60 t/s aggregate vs
P2's 56.8 t/s single-stream); **throughput s/prompt = wall/200** is the comparable cost figure.

### 3.4 Scoring

P2's validator, slot extractors, non-emptiness flags and field scorers are imported unmodified
(`P8-run.py` imports `P2-validate.py` and `P2-run.py`). `if_flat` adds its own extractor: non-empty =
at least one of `source`/`destination`/`pattern` non-blank or `constraint` non-null; fields scored
against gold exactly as in P2 (equal-or-containing match). `exact_match` = valid ∧ non-empty ∧ every
scorable field right (P2 definition). Extra diagnostic: whether an emitted string is a literal substring
of the prompt, and constraint false positives (`P8-detail2.py`).

### 3.5 Runs and conditioning

| Run | n | cap | window (CET) | wall | s/prompt | 1-min load median (range) |
|---|---|---|---|---|---|---|
| `if_compact` 0.8B | 200 | 1024 | 22:22:06–22:40:31 | 1105 s | 5.53 | 4.52 (2.36–9.67) |
| `if_tight` 0.8B | 200 | 640 | 22:40:31–22:46:19 | 348 s | 1.74 | 3.35 (2.89–5.00) |
| `if_flat` 0.8B | 200 | 384 | 22:46:19–22:50:42 | 262 s | 1.31 | 3.40 (2.50–5.76) |
| `contract_compact` 0.8B | **15** | 1024 | 22:50:42–22:53 | — | — | 3.00 (2.63–3.09) |
| `if_flat` 2B | 200 | 384 | 22:53:20–23:00:45 | 440 s | 2.20 | 2.90 (2.21–3.99) |
| `if_tight` 2B | **27** | 640 | 23:00:45–23:02 | — | — | 2.30 (1.97–2.63) |
| `if_flat` 4B | 200 | 384 | 23:02:30–23:16:26 | 829 s | 4.15 | 2.62 (2.31–3.02) |

`if_compact` ran while the LoRA-training / ML-accel siblings were still active (load up to 9.7) and
`contract_compact`/2B/4B ran alongside a sibling probe's own `llama-server`; the tight/flat 0.8B and the
2B/4B flat runs are the cleanest (load 2.2–5.8). 4B memory: Q4_K_M 2.74 GB, `-c 8192` `-np 4`,
`llama-server` RSS 5.41 GB, 74 % system memory free before load, no swap errors, 200/200 EOS.
Two runs were stopped early to keep the 75-minute box: `contract_compact` at n=15 and `if_tight` 2B at
n=27; both are reported as partial, never mixed into a 200-row table.

## 4. Headline numbers

### 4.1 0.8B, n=200 each (measured)

| Metric | `if_compact` (cap 1024) | `if_tight` (cap 640) | `if_flat` (cap 384) |
|---|---|---|---|
| schema-valid | 195 / 200 = **97.5 %** | 200 / 200 = **100 %** | 200 / 200 = **100 %** |
| non-empty | 195 (97.5 %) | 200 (100 %) | 200 (100 %) |
| valid **and** non-empty | **97.5 %** | **100 %** | **100 %** |
| truncated (`finish=length`) | 5 (**2.5 %**) | **0** | **0** |
| parseable-but-invalid (schema errors) | 0 | 0 | 0 |
| transport errors / timeouts | 0 / 0 | 0 / 0 | 0 / 0 |
| exact match (all fields right) | 0 (0.0 %) | 0 (0.0 %) | 40 (**20.0 %**) |
| tokens predicted, mean (median; max) | 338.0 (281; 1024) | 88.3 (86; 163) | 66.8 (65; 107) |
| latency ms, median (mean; p90), 4 slots | 18,323 (21,943; 41,620) | 6,778 (6,945; 8,025) | 5,212 (5,233; 6,289) |
| throughput, s/prompt (wall/200) | 5.53 | 1.74 | 1.31 |
| objects per frame, median / max | 8 / 8 | 2 / 2 | — (no array) |
| worst accepted document (tokens) | 10,585 | 366 | 169 |
| outputs also valid under R2 schema | — (schema itself) | **200 / 200** | n/a (different shape) |

### 4.2 Best variant at 2B and 4B, n=200 (measured)

| Metric | `if_flat` 2B | `if_flat` 4B | `if_tight` 2B (partial n=27) |
|---|---|---|---|
| schema-valid | 200 (100 %) | 200 (100 %) | 27 (100 %) |
| non-empty | 192 (**96.0 %**) | 198 (**99.0 %**) | 27 (100 %) |
| valid **and** non-empty | **96.0 %** | **99.0 %** | 100 % |
| truncated | 0 | 0 | 0 |
| exact match | 13 (6.5 %) | 84 (**42.0 %**) | 0 |
| tokens mean (median; max) | 52.6 (54; 74) | 51.7 (53; 67) | 97.4 (92; 143) |
| latency ms median (4 slots) | 8,831 | 16,325 | 11,223 |
| throughput, s/prompt | 2.20 | 4.15 | — |
| empty frames | 8 — all 8 `install` prompts | 2 (`P2-055` install, `P2-061` verify) | 0 |

### 4.3 Per-field accuracy on valid outputs (measured)

| Slot | `if_compact` 0.8B (195) | `if_tight` 0.8B (200) | `if_flat` 0.8B (200) | `if_flat` 2B (200) | `if_flat` 4B (200) |
|---|---|---|---|---|---|
| intent / goal | 57.4 % | 56.0 % | 56.0 % | 67.0 % | 69.0 % |
| source | **0 %** | **0 %** | 82.0 % | 37.5 % | 93.0 % |
| destination | 87.1 % | 73.3 % | 88.1 % | 26.7 % | 88.1 % |
| pattern | 76.9 % | 76.5 % | 91.5 % | 52.0 % | 93.5 % |
| ckey / cvalue | 5.0 / 5.0 % | 1.2 / 1.2 % | 31.1 / 30.4 % | 10.6 / 10.6 % | 51.6 / 51.6 % |
| mode | not expressible | not expressible | 88.5 % | 94.0 % | 98.5 % |
| limit | not expressible | not expressible | 100 % (44/44) | 100 % (44/44) | 100 % (44/44) |
| emitted strings that are exact prompt substrings | — | — | 78.4 % (581/741) | 71.7 % (388/541) | 92.9 % (573/617) |
| constraint emitted when gold has none | — | — | **38 / 39** | 0 / 39 | 0 / 39 |
| constraint missed when gold has one | — | — | 11 / 161 | **100 / 161** | 32 / 161 |

`if_tight` objects by `role`: `destination` 375, `success` 16, `constraints` 5, `objects` **0** of 396 —
the same role collapse P2 measured, unaffected by bounds. `if_compact` objects per frame: 8 for 175/200
prompts, 2 for 13, 1 for 5, 4 for 1, 3 for 1, 5 truncated. Constraint on `if_flat` 0.8B: it emits a
constraint in 188/200 prompts (38 of them with no gold constraint) and never emits `key` outside the
five-value enum.

## 5. Findings

### 5.1 Compact whitespace converts the truncation wall into a 2.5 % tail, and no more

The whitespace rule was worth 8.5× on validity: the same R2 schema, same prompts, same seed, with
`space ::= ""`, goes from 23/200 (11.5 %) at cap 224 (P2) to 195/200 (97.5 %) at cap 1024, truncation
89.0 % → 2.5 %, tokens/prompt 219 (capped) → 338 (completing, mean). This matches P2's 1.89×
pretty-printing overhead: 219 × 1.89 ≈ 414 pretty tokens would have been needed, and indeed the compact
completions are 281 tokens median. What it does **not** do is change what the model wants to emit:
175/200 compact frames still allocate the full 8 objects (`maxItems`), and the same three mechanisms P2
found (repeat-to-bound candidates, 8 objects, no EOS) are what the 5 truncations are —
`~/Documents/reports/REPORTS/REPORTS/…` at 1024 tokens (ids `P2-030`, `P2-031`, `P2-061`, `P2-121`,
`P2-135`).

### 5.2 The gate is a property of the grammar's worst-case length, not of the model

`if_tight` and `if_flat` both accept **no document longer than 366 / 169 tokens**, against caps of
640 / 384. A grammar whose maximum accepted document is under `max_tokens` cannot produce
`finish_reason=length` and cannot produce invalid JSON (the grammar only accepts valid JSON), so
schema validity is 100 % by construction; the only remaining gate clause is non-emptiness, which is
the model's choice. Both variants hit 200/200 valid and non-empty at 0.8B, with 0 truncations and
measured maxima 163 / 107 tokens — the first design in this probe series to meet the 20-17 exit, and
it costs 3.3× fewer tokens (67 vs 219) and 4.2× less wall time (1.31 s vs 5.53 s per prompt) than the
compact R2 grammar. The P2 §7 note ("a grammar's `maxItems` is a prompt-engineering knob") is the
whole mechanism: the R2 schema's 8×16×256 bound permits a 10,585-token frame on a model that decodes at
~17 ms/token, i.e. a 180-second worst case; the tight bounds cut that to 6 s.

### 5.3 Non-emptiness is a model disposition, and the 2B fails it where the 0.8B does not

With the same `if_flat` grammar, 0.8B never emitted an all-null frame (200/200 non-empty), 2B emitted
**8** (all eight `install the package listed in …` prompts → `{"goal":"install","source":null,
"destination":null,"pattern":null,"constraint":null,…}`), 4B **2**. The 2B also rewrites literals:
37.5 % source accuracy is dominated by `~/Music` → `/home/user/Music` and `*.jpg` → `.jpg`
(388/541 emitted strings are exact prompt substrings vs 573/617 for 4B). So "more parameters" is not a
route to this gate: the gate's non-empty clause is met by the 0.8B, missed by the 2B, and met exactly
at the 99 % boundary by the 4B. If non-emptiness must be structural rather than dispositional, the
grammar fix is a `minLength: 1` (or non-nullable) `source` — untested here, and it would convert the
flat variant into a grammar that cannot be empty either.

### 5.4 The flat schema removes the role failure, and exposes the next one

Both object-shaped grammars in this probe (compact and tight) still put **every** object in
`role:"destination"` (0 of 396 in `objects`, `if_tight`) — the P2 §5.4 finding, unchanged by bounds.
The flat schema drops the `role` field and its slots land: source 0 % → 82 % (0.8B) / 93 % (4B),
pattern 77 % → 92–94 %, destination 87–88 %, mode 88.5 % → 98.5 %, limit 100 % everywhere, exact-match
0 % → 20 % (0.8B) / 42 % (4B). What is left is a **precision** problem on the constraint slot: the
0.8B emits a constraint on 38 of 39 prompts that have none in gold (`{"key":"since","value":"…"}`) and
binds the right key/value only 31 % of the time, while the 2B is the mirror image (0/39 false
positives, 100/161 missed). And intent classification sits at 56–69 % for every model, so the semantic
half of the gate ("the frame means what the user said") is nowhere near 99 % on any design. This is
the same conclusion P2 §5.4 reached, now with the role field removed as a confound.

### 5.5 A stop sequence at the closing brace cannot help — measured

`stop=["}"]` on `if_flat` (4B, 5 prompts, cap 384, greedy) gives **0/5 schema-valid**: llama.cpp drops
the stop string, so the root `}` is removed and the JSON is unterminated (`stop_type:"word"`, 42–44
tokens each). The root close is also ambiguous with the inner `constraint` close in compact JSON, so a
stop there either truncates an object or deletes the frame's last brace. The stop lever is strictly
worse than the bound lever; it was not pursued further.

### 5.6 Contract: whitespace is not the binding constraint there

`contract_compact` (R2 Contract schema, compact GBNF, cap 1024) on the first 15 prompts: **8 valid,
7 truncated at 1024** (`tokens` mean 563). P2 measured 42.0 % valid at cap 320 / 58.5 % truncation for
the pretty grammar; compacting has raised the completion rate on this small prefix but the same
degenerate loops are present (node re-emission and `sequence → do → sequence` nesting through the
untyped `{"type":"object"}` holes, P2 §5.2). With a 10× smaller machine budget the run was stopped at
n=15 and is reported as a partial only; no 0.8B Contract variant reached the gate, and the probe did not
test the design that would (bounded node array, no recursion, compact). On §5.2's mechanism the
Contract gate needs exactly that, and the IntentFrame numbers predict it will then be met.

## 6. What these measurements do NOT settle

- **The `Contract<Skeleton>` gate under a bounded grammar.** Only IntentFrame variants reached 99–100 %;
  `contract_compact` is n=15 (§5.6). The 20-17 exit is worded on `Contract<Skeleton>`; this probe shows
  the mechanism works on `IntentFrame` and argues the Contract schema needs the same bound, but does
  not measure it.
- **Semantic adequacy on real traffic.** Same template-generated 200 prompts as P2 (no typos, no
  ellipsis, no pronoun reference); exact-match 20–42 % is a lower bound on what a real accept-rate test
  would see, and the constraint false-positive rate (0.8B) would be a correctness bug in the engine.
- **Whether `if_tight` at 0.8B could be made non-empty-proof / whether `minLength: 1` closes the 2B's
  empty frames** — not run.
- **The escape path in strings.** Worst-case witnesses use printable strings; `\uXXXX` escapes can
  multiply the character count up to 6× (§3.2), which for `if_tight` (366 tokens ⇒ up to ~2,200) could
  cross the 640 cap. Measured escapes are rare (4 of 200 tight outputs, 14 of 200 0.8B flat outputs,
  at most 12 backslashes in one output, e.g. `~\\Videos\\raw`; none in the 2B/4B flat runs) and no run
  truncated, but the hard guarantee needs the `char` rule restricted or the cap raised to ~2,200.
- **Sampling variance.** Greedy, one seed; temperature 0 is not bit-exact across builds. `if_flat` at
  2B (96 %) and 4B (99 %) differ from 0.8B (100 %) through a handful of prompts; a repeat could move
  the 4B across the 99 % line in either direction.
- **Other quantisations, other runtimes (vLLM/Ollama), non-English prompts, multi-turn, 2B/4B CPU tax**
  (2-R2 try-out 8 — every latency here is Metal, `-ngl 99`).
- **2B/tight and Contract at sample sizes beyond n=27 / n=15.** Partial-only.

## 7. Observations

- **A grammar should declare a maximum output length, and the runtime should assert it.**
  `worst_case_tokens(grammar) < max_tokens` is checkable at compile time (the GBNF depth/array/string
  bounds are in the schema); it is the difference between 97.5 % and 100 % at 0.8B and between 2.5 %
  and 0 % truncation. This is a schema-lint rule, cheap, and belongs beside the grammar-hash cache
  (P2 §8).
- **The 0.8B's failure mode is "use every slot the grammar allows".** 175/200 compact frames hit
  `maxItems: 8`; 2B/tight saturates `candidates: 2` (183/396 objects at 2, 191 at 1). Bounds are not
  cosmetic; they are the prompt.
- **The flat schema is the better `IntentFrame` for lowering.** It removed the role-collapse failure
  (0 % source → 82–93 %), kept validity at 100 %, cut tokens 25 % below `if_tight` (67 vs 88) and
  latency 25 % (1.31 vs 1.74 s/prompt), and its outputs are exactly the eight gold slots. The cost is
  that the R2 span offsets are gone (engine must locate the literal), and the constraint slot needs
  precision (a "null unless the request states a constraint" instruction or a separate yes/no grammar
  decision).
- **`mode` and `limit` are free wins in a flat frame**: 88.5–98.5 % and 100 % at 0.8B, fields R2's
  `IntentFrame` does not have at all (P2 scored them only on Contract). If the roadmap wants `IntentFrame`
  to carry execution mode, the flat shape can do it; the object-shaped one cannot.
- **Bigger models are not a validity fix, and can be a literal-copy regression.** 2B: 96 % non-empty,
  71.7 % literal substrings; 4B: 99 %, 92.9 %; 0.8B: 100 %, 78.4 %. Route by semantic need (4B is the
  best exact-match), not by the validity gate.
- **A stop sequence cannot substitute for a bound.** Any stop placed at the frame's closing brace removes
  the brace (0/5 valid); a stop inside the frame truncates an object. Only grammar bounds make the
  failure impossible rather than unlikely.

## 8. Suggested wording for the roadmap / spec (not applied to existing reports)

| Target | Change |
|---|---|
| roadmap §5 **20-17 exit** | make the exit a property of the *grammar* as well as the model: "0.8B decodes a valid and non-empty `IntentFrame` ≥ 99 % of 200 prompts, `finish_reason=length` ≤ 1 %, under a grammar whose worst-case accepted document is ≤ `max_tokens` (pinned per schema), at a pinned `max_tokens`". Measured: R2 grammar pretty, cap 224 → 11.5 % (P2); R2 grammar compact, cap 1024 → 97.5 %; tight-bounds compact (2 objects × 2 candidates × 48 chars), cap 640 → **100 %**; flat compact, cap 384 → **100 %**. The exit as written is met only with the bound; without it no cap tested reaches 99 %. |
| roadmap §5 **20-17** (grammar cache) | cache `max_tokens` **and** the grammar's worst-case token count beside `grammar_hash`; refuse a grammar whose worst case exceeds the cap |
| **2-R2 S4 / 20-18** | add schema-lint rules: (a) `maxItems`/`maxLength` tight enough that worst-case document < `max_tokens`; (b) no `{"type":"object"}` holes in recursive node lists (P2 §5.2, still untested for Contract); (c) a nullable slot that the engine requires non-empty should be `minLength: 1` rather than `[T,null]` (2B emits all-null frames on 8/200 prompts) |
| **20-18 (IntentFrame shape)** | the flat 8-slot frame is the shape to carry forward: it meets the gate, removes `role` (the measured 0 % source failure), and carries `mode`/`limit`; the object/span form costs 100 % of `source` binding for a span offset that P2 measured as 0/24 exact and never in range. |

## 9. Reproduce

```sh
cd /Users/mds/.hermes/cache/scratch/closeout-P8      # = data/closeout/P8-src in the repo
python3 P8-make-grammars.py                          # regenerate + compact GBNFs, manifest, sha
python3 P8-bounds.py --port 8090 --out P8-bounds.json  # worst-case document tokens vs cap
/opt/homebrew/bin/llama-server -m <model>.gguf -c 8192 -t 4 -np 4 --port 8090 --host 127.0.0.1 \
        --seed 42 -ngl 99
python3 P8-run.py --variant if_flat  --port 8090 --out P8-0.8B-if_flat.jsonl  --n-predict 384  --concurrency 4
python3 P8-run.py --variant if_tight --port 8090 --out P8-0.8B-if_tight.jsonl --n-predict 640  --concurrency 4
python3 P8-run.py --variant if_compact --port 8090 --out P8-0.8B-if_compact.jsonl --n-predict 1024 --concurrency 4
python3 P8-run.py --variant if_flat  --port 8090 --out P8-4B-if_flat.jsonl   --n-predict 384  --concurrency 4 --model 4B
python3 P8-aggregate.py --out P8-aggregate-0.8B-if.json P8-0.8B-if_compact.jsonl P8-0.8B-if_tight.jsonl P8-0.8B-if_flat.jsonl
python3 P8-detail.py && python3 P8-detail2.py        # failure modes, substring fidelity, constraint FP
```
Datasets: `P2-dataset.jsonl` (200 prompts, seed 20261222) unchanged. Resumable by `id`; every record
carries `loadavg`, `stop_type`, timings, `raw`, validator errors, extracted slots, `field_ok`.
`P8-run.py` imports P2's validator/scorers rather than copying them.

## 10. Artifacts

- `data/closeout/P8-gate-chase.md` (this report).
- `data/closeout/P8-0.8B-if_compact.jsonl`, `P8-0.8B-if_tight.jsonl`, `P8-0.8B-if_flat.jsonl` (200 each),
  `P8-0.8B-contract_compact.jsonl` (15), `P8-2B-if_flat.jsonl` (200), `P8-2B-if_tight.jsonl` (27),
  `P8-4B-if_flat.jsonl` (200), `P8-smoke-*.jsonl` (concurrency equivalence, stop-sequence control).
- `P8-aggregate-0.8B-if.json`, `P8-aggregate-2B-flat.json`, `P8-aggregate-4B-flat.json`,
  `P8-aggregate-0.8B-contract-partial.json`, `P8-aggregate-2B-tight-partial.json`, `P8-bounds.json`,
  `P8-grammar-manifest.json`, `P8-detail.json`, `P8-probe.json` (config, commands, prompts, metric
  definitions).
- `data/closeout/P8-src/` — `P8-run.py`, `P8-make-grammars.py`, `P8-aggregate.py`, `P8-bounds.py`,
  `P8-detail.py`, `P8-detail2.py`, `P8-loadstats.py`, `P8-schema-if-tight.json`,
  `P8-schema-if-flat.json`, `P8-if_pretty[-compact].gbnf`, `P8-if_tight[-compact].gbnf`,
  `P8-if_flat[-compact].gbnf`, `P8-contract[-compact].gbnf`, run and server logs.
