# P2 — 200-prompt schema-validity: Qwen3.5-0.8B under the `IntentFrame` and `Contract` GBNF grammars

| Field | Value |
|---|---|
| Probe | `P2` (close-out pass after the implementation-research round) |
| Closes | `2-R2` §6 try-out 9 ("200-prompt schema-validity rate — not run") and `2-R4` §6 try-out 14 ("**Blocked**: 0.8B on 200-prompt `Contract<Skeleton>`"); both marked the experiment blocked in their §1/§6 |
| Feeds | roadmap 20-17 exit ("0.8B decodes a valid `Contract<Skeleton>` ≥ 99 % of 200 prompts"), 20-18 (prompt/grammar for the LLM path) |
| Date | 2026-12-22 |
| Host | macOS 27.3.1 arm64, Apple M1, 16 GB; shared with sibling close-out probes (1-min load average per run in §3.5) |
| Runtime | llama.cpp **1.2.0** (build 13368, commit `7b923e60a`), `/opt/homebrew/bin/llama-server`, Metal (`-ngl 99`, `BLAS,MTL`; 0.8B tg32 56.8 t/s vs 27.0 t/s at `-ngl 0`), 4 threads, ctx 2048, 1 slot, `cache_prompt:false` |
| Models | Qwen3.5-0.8B Q4_K_M (532,517,120 B; 248,320 vocab) and Qwen3.5-2B Q4_K_M (1,280,835,840 B), read-only from `codex-research-R1/models/` |
| Status | complete — 6 decode runs (200 + 200 + 40 + 39 + 200 + 40 prompts = 719 decodes, 0 transport errors) |
| Evidence grade | **measured** for every validity/truncation/accuracy/latency number (per-prompt JSONL artifacts on disk); **modelled** only for the full-200 estimates at a 768-token cap, which scale the measured cap-768 subset rates onto the truncated remainder |
| Conditioning | sibling probes + (21:38–22:00) a second local llama-server on the same GPU; per-prompt `loadavg` recorded; latency is an upper bound |
| Artifacts | `data/closeout/P2-200prompt.md`, `P2-dataset.jsonl` + `P2-dataset.py`, six `P2-*.jsonl` run files, `P2-aggregate-*.json`, `P2-cap-sensitivity.json`, `P2-overhead.json`, `P2-grammar-check.json`, `P2-probe.json`, source in `P2-src/` |

## 1. Verdict

**The 20-17 gate ("0.8B decodes a valid `Contract<Skeleton>` ≥ 99 % of 200 prompts") is not met, on either
target, at any cap tested.** With a per-schema cap fixed *before* the run (224 tokens IntentFrame,
320 Contract) the 0.8B produced **23/200 (11.5 %) schema-valid and non-empty IntentFrames** and
**84/200 (42.0 %) valid and non-empty Contracts**; **89.0 % and 58.5 % of prompts ended
`finish_reason=length`**. Every failure is truncation of a loop: **0 of 23 and 0 of 84 parseable
outputs failed the JSON-Schema validation**, 0 outputs were empty or `{}`, 0 transport errors, 0
fenced/prefixed text (the grammar makes those impossible, as `2-R4` §5.1 predicted). The 0.8B fills
the grammar's array maxima (8 objects × up to 16 candidates × 256-char strings; 2–4 nodes of `report`/
`parallel`), repeats the same candidate 5–16 times or re-emits an identical node, and never emits
EOS. A 40-prompt cap-768 robustness subset of the truncated prompts shows the cap is binding but not
the whole story: **70 % (IntentFrame) and 74.4 % (Contract) then complete and validate, ~26–30 % still
run to the cap** — so even *modelled* at 768 the rates are **73.8 % and 85.5 %**, not 99 %. The 2B
self-limits much better: 95 % of its truncated prompts complete at 768 (modelled full-set 95.7 %,
still short of 99 %). Validity is therefore a function of **output length and degenerate repetition**,
not of grammar complexity: IntentFrame looks *worse* than Contract only because the 224 cap is
smaller and the frame grammar lets the model enumerate 16 candidates per object. Semantic binding is
low on both: of the 23 valid frames **intent 65.2 %, destination 87.5 %, pattern 95.7 %, source 0 %
(all 24 objects labelled `role:"destination"`, none `objects`), constraints 0 % (never emitted),
span exact-substring match 0/24**; of the 84 valid Contracts **mode 82.1 %, source-by-path 28.6 %,
destination 48.6 %, pattern 34.5 %, limit 0 %**, the gold strings mostly sitting in the unconstrained
`annotations` free-text object (source substring present somewhere in 78/84). Measured cost: median
**4.24 s (IntentFrame) / 5.46 s (Contract) per prompt** at 0.8B under load 1.6–10.3, 17 ms/token;
2B 27 ms/token alone. Confidence high on the measurements; the full-set 768 estimates are modelled.
What would change the verdict: a prompt-side bound (grammar `maxItems` cut to 2–3, compact JSON
enforced, or a decode-time stop on repeat) that lifts completion, which is exactly untested here.

## 2. What this closes and what it does not

`2-R2` §5.4 argued the 52-rule `IntentFrame` is "the shape a 0.8B model can plausibly satisfy on
≥ 99 % of prompts… the Contract route was not measured here". `2-R4` §6 left blocked: "`llama-completion
-m <0.8B>.gguf --temp 0 -no-cnv -j contract_skeleton.schema.json -f prompts.jsonl -n <cap>` with a
validator per prompt, measuring validity, non-empty rate, `finish_reason=length` rate, slot/value
accuracy". **This probe runs exactly that, on both grammars, on a deterministic 200-prompt set, and
answers stage 1 (§5.2 `Q4.b`): the exit is not attainable at 0.8B as worded.** It does **not** close
the semantic half (`Q4.c` accept rate on real traffic), the 2B/4B CPU tax (`2-R2` §6 try-out 8), the
repair ladder (`2-R4` try-out none), or anything about 4B.

## 3. Method

### 3.1 Prompt set (`P2-dataset.py`, seed 20261222, 200 unique prompts)

A fixed 8-slot gold schema over a codex-engine-shaped file-operation task:
`intent` (enumerate|move|copy|transform|trash|verify|import|install), `source` (8 paths),
`destination` (6 paths or null), `pattern` (8 globs), `mode` (dry-run|apply|check, the flag),
`ckey` (by|chunk|format|since|until or null), `cvalue` (paired value), `limit` (int or null).
16 sentence templates (T1–T16), round-robin 12–13 each, slots drawn with the seeded RNG, template
fixed per intent, constraint surface phrase fixed per (key,value) pair (e.g. "sorted by month" →
`by/month`, "in chunks of 25" → `chunk/25`, "changed since 2026-06-01" → `since/2026-06-01`).
Distribution: intents 12–38 each, `by` 50 / `format` 35 / `since` 32 / `until` 35 / `chunk` 9 / none
39; destination present 101; limit present 44. Prompt text e.g. *"Move every *.csv in ~/Documents/notes
into ~/Documents/sorted, in chunks of 25. Check only, do not modify anything."*

### 3.2 Targets, grammars, staleness

Both `.gbnf` files were **regenerated** from `docs/2-research/data/R2-schema-*.json` with R2's own
converter driver (`gbnf_driver`, linked to `libllama-common`, headers at `7b923e60a`) and are
**byte-identical** to the committed `R2-intentframe.gbnf` (52 rules, 3,721 B) and `R2-contract.gbnf`
(600 rules, 51,961 B) — `P2-grammar-check.json`, `P2-src/regen_*.gbnf`. No staleness; the exact files
under test are the committed ones.

### 3.3 Decode

`llama-server` `/completion` with the GBNF string as `grammar`, **temperature 0, top_k 1, seed 42,
`cache_prompt:false`** (full prompt re-evaluated every prompt), one prompt at a time. Prompt rendered
with the model's own template at **`enable_thinking=false`** (verified byte-identical to
`/apply-template`): `…<|im_start|>assistant\n<think>\n\n</think>\n\n` — the no-think form §2-R4 asks
for; the full template is `P2-src/chat_template.jinja`. A short system prompt names only the schema's
fields and bounds ("at most 4 objects", "at most 2 nodes"); it is reproduced verbatim in `P2-probe.json`.
Caps: 224 tokens (IntentFrame), 320 (Contract), 768 for the robustness subsets. `2B` ran the same
IntentFrame setup.

### 3.4 Scoring (`P2-validate.py`, `P2-aggregate.py`)

`schema_valid` = `json.loads` ok and a JSON-Schema-subset validator over every keyword the R2 schemas
use returns no errors (no schema keyword went unsupported). `non_empty` (the `2-R4` S1 clause): ≥ 1
object with a non-empty `literal`/`candidates` (IntentFrame), ≥ 1 node with any non-empty parameter
besides `id`/`kind` (Contract). `truncated` = server `stop_type="limit"`. Per-field accuracy is scored
on the parsed outputs against gold, only over prompts where the gold slot is non-null and the target
can express it: IntentFrame — goal, source (object with `role:"objects"`), destination
(`role:"destination"` literal/candidates or top-level span text), pattern (anywhere), `ckey`,
`cvalue`; Contract — `mode`, source/destination/pattern (any `path`/`bin`/`argv`/`when`/`label`
string, exact or containing), `limit` (iterate node). A stricter *lax* variant (any literal,
any role) and a raw-substring variant are reported alongside so role/placement mistakes are visible.
`exact_match` = valid ∧ non-empty ∧ every scorable field right. Whitespace overhead is measured by
re-tokenising each raw output and its `separators=(",",":")` compact form with the same tokenizer.

### 3.5 Runs and conditioning

| Run | n | cap | window (CET) | 1-min load median (range) |
|---|---|---|---|---|
| `P2-0.8B-intentframe.jsonl` | 200 | 224 | 21:03:43–21:18:30 | 6.25 (2.78–9.44) |
| `P2-0.8B-contract.jsonl` | 200 | 320 | 21:18:30–21:37:54 | 3.87 (1.57–10.27) |
| `P2-0.8B-intentframe-cap768-subset.jsonl` | 40 | 768 | 21:38–21:49 | 1.60 (1.33–2.56) |
| `P2-0.8B-contract-cap768-subset.jsonl` | 39 | 768 | 21:50–22:00 | 1.87 (1.44–3.27) |
| `P2-2B-intentframe.jsonl` | 200 | 224 | 21:38:10–22:07:13 | 1.78 (1.28–3.41) |
| `P2-2B-intentframe-cap768-subset.jsonl` | 40 | 768 | 22:08–22:15 | 1.70 (1.27–2.15) |

Subsets are every 4th (IntentFrame) / every 3rd (Contract) prompt that hit the cap, deterministic,
stored as `P2-dataset-*-trunc40.jsonl`. The two 0.8B cap-768 subsets ran **concurrently with the 2B
full run** (two servers, one GPU): their latency (26–29 ms/token) is inflated relative to the
0.8B-alone 17 ms/token and is not used for the headline. Total wall clock ~80 min.

## 4. Headline numbers

### 4.1 Primary series — 200 prompts each, pre-registered caps (measured)

| Metric | **IntentFrame** 0.8B (cap 224) | **Contract** 0.8B (cap 320) | IntentFrame 2B (cap 224) |
|---|---|---|---|
| schema-valid | 23 / 200 = **11.5 %** | 84 / 200 = **42.0 %** | 28 / 200 = 14.0 % |
| non-empty | 23 (11.5 %) | 84 (42.0 %) | 27 (13.5 %) |
| valid **and** non-empty | **11.5 %** | **42.0 %** | 13.5 % |
| truncated (`finish=length`) | 178 (**89.0 %**) | 117 (**58.5 %**) | 172 (86.0 %) |
| parsed output failing schema | **0** | **0** | 0 |
| empty / `{}` / zero-item outputs | 0 | 0 | 0 |
| transport errors / timeouts | 0 / 0 | 0 / 0 | 0 / 0 |
| exact match (all fields right) | 0 (0.0 %) | 14 (7.0 %) | 0 (0.0 %) |
| latency ms, median (mean; p90) | 4,238 (4,434; 6,030) | 5,462 (5,818; 7,772) | 9,984 (8,710; 10,966) |
| tokens predicted, mean (median) | 219.2 (224) | 303.5 (320) | 216.8 (224) |
| ms per token, median | 17.6 | 17.0 | 43.2 (contended; 27.3 alone) |
| **modelled** valid+non-empty at cap 768 | 73.8 % (147.6/200) | 85.5 % (171/200) | 95.7 % (191/200) |

### 4.2 Cap-768 robustness subsets (measured, 40/39/40 prompts drawn from the truncated sets)

| Metric | IF 0.8B | Contract 0.8B | IF 2B |
|---|---|---|---|
| valid+non-empty | 28/40 = **70.0 %** | 29/39 = **74.4 %** | 38/40 = **95.0 %** |
| still truncated at 768 | 12 (30.0 %) | 10 (25.6 %) | 2 (5.0 %) |
| exact match | 0 | 7 (17.9 %) | 1 (2.5 %) |
| tokens predicted mean | 610.4 | 487.1 | 448.6 |
| objects / nodes, median | 8 (maxItems) | 2 | 4 |
| objects / nodes, max | 8 | 4 | 8 |

### 4.3 Per-field accuracy on the valid outputs (measured)

| Slot | IntentFrame 0.8B (n=23) | Contract 0.8B (n=84) |
|---|---|---|
| intent / goal | 15/23 = **65.2 %** | not expressible |
| source | 0/23 = **0 %** (lax "any literal": 17/23 = 73.9 %) | 24/84 = **28.6 %** (raw substring 78/84) |
| destination | 14/16 = **87.5 %** | 18/37 = **48.6 %** |
| pattern | 22/23 = **95.7 %** | 29/84 = **34.5 %** |
| constraint key / value | 0/21, 0/21 (**0 %**) | not expressible |
| mode | not expressible | 69/84 = **82.1 %** |
| limit | not expressible | 0/14 = **0 %** |
| span: exact substring of prompt | **0 / 24** literal items (in range 20/24) | — |
| confidence, median | 0.95 | — |

2B IntentFrame (n=28 valid): intent 22/28 = 78.6 %, destination 1/1, pattern 15/28 = 53.6 %, source
0/28, constraint key/value 0/21, span exact 0/30. On its 38-prompt cap-768 subset: intent 63.2 %,
destination 96.4 %, pattern 71.1 %, span exact 0/150.

## 5. Findings

### 5.1 The grammar is honoured; the model is not stopped by it

In both targets **every parseable emission validated** (23/23 and 84/84; the 1 truncated-but-valid per
target is a cap that landed on the closing brace). No fences, no prose, no `{}`. This confirms
`2-R4` §5.1 for our own schema on our own prompts: the remaining failure is not structural. It also
means the runtime's post-decode assertion (`2-R4` S4) has nothing to catch on the grammar path; the
gate must be scored on length and content instead.

### 5.2 The residual failure is degenerate length: saturating the grammar's own bounds

Every failure is a loop cut off at the cap. Three shapes, all predicted by `2-R4` §5.1:
intentframe — `candidates` filled with the same string repeated to the 16-item bound (e.g.
`"image","image","photo","photo",…`; `"01"` ×16), 8 objects per frame at the 768 cap (median objects
8), pretty-printed; the packet is 600–750 tokens even without repetition. Contract — the same node
re-emitted (`report`/`json` with `depends_on` chained, 6–128 times) or **nested `sequence` → `do` →
`sequence` …** to the cap. The nesting is possible because the R2 `Contract` schema declares
`do`/`branches` items as bare `{"type":"object"}` (§16.3 recursion through untyped items): the grammar
then accepts any depth and the 0.8B picks the depth-first branch. `2-R4` §5.6's hazard list already
covers the "loop to max_tokens → truncated invalid JSON" class; here it is not a hazard but the
dominant mode, on a 2-field-per-object schema. **The 2B does not loop as readily** — at 768 only 2/40
still truncate — which is why the same pre-registered cap that fails 0.8B at 86–89 % truncation fails
2B at 5 % in the subset.

### 5.3 Cap is decisive; so the gate wording needs a length clause

The cap-768 subset converts 70 % / 74.4 % / 95 % of the previously truncated prompts into valid
outputs. Therefore a gate that says "≥ 99 % schema-valid at 200 prompts" without saying **at what
`max_tokens`** is not a property of the model: at 224 the 0.8B scores 11.5 %, at 768 it scores
(modelled) 73.8 %, and at 1024–2048 it might score higher still (the 2B subset's median was 417
tokens, the 0.8B's 623; the 0.8B still needed up to 768 to stop). And a large part of the length is
formatting, not content: **pretty-printed output costs 1.89× (IF) and 1.66× (Contract) the tokens of
the same JSON compacted** (median 184 vs 101 and 271 vs 164.5 tokens, `P2-overhead.json`). A grammar
that forbids superfluous whitespace, or a prompt that says "compact JSON on one line", is worth more
tokens than raising `max_tokens` — `2-R4` S6's grammar-shape lever, now measured on our own prompt.
We did not run the compact-grammar variant: this is the obvious next probe.

### 5.4 Structure yes, meaning no — and the role field is the first casualty

The valid IntentFrames are the sharpest evidence yet for §30.5's "grammars constrain structure, not
meaning" on our own data. All 24 objects across the 23 valid frames are `role:"destination"`; **not
one frame emitted `role:"objects"`** (the source slot), none emitted a `constraints` entry (21 prompts
had a constraint in gold), and no span is the exact substring it labels (0/24 exact; 23 of 24 are the
literal pair `(0,100)` (15) or `(0,10)` (8), in range 20/24). Values do land in text fields — the lax reading
recovers the source in 17/23 frames and the pattern in 22/23 — but they land in the *wrong slot of
the frame*, which is the failure the engine's lowering cannot repair (§15.2 expects role discipline).
On Contract the gold strings are present in 78/84 outputs, mostly inside the **unconstrained
`annotations` string map** (81/84 used it), a field the grammar lets the model put anything in; only
21/84 put a path in a node, 43/84 put a string in `argv`/`bin`/`check`, and `limit` was never bound
(0/14). This is the accept-rate problem `2-R4` §5.1 predicted (19.7 → 11.0 % accuracy, 88.9 %
wrong-valid at 0.5–1.7B) reproduced at the field level: **validity is 100 % of parsable outputs;
field correctness is 0–96 % depending on the slot.** The honest summary is that the 0.8B can be
grammar-forced to the frame's *shape* and does not reliably choose its *role*.

### 5.5 IntentFrame vs Contract: the ranking is an artifact of output length, not of grammar size

At the pre-registered caps Contract (42.0 % valid) beats IntentFrame (11.5 %), which inverts
`2-R2` §5.4's expectation that the 52-rule frame is the easier target. The mechanism is measured, not
inferred: the IntentFrame grammar allows 8 objects × 16 candidates × 256-char strings and the 0.8B
saturates it (objects median 8 at 768), so at 224 nearly everything is cut; Contract's node array
maxima are reached less often at 320 (nodes median 2). At the same generous 768 cap the two converge
(73.8 % vs 85.5 % modelled; 70 % vs 74.4 % measured on the subsets), and on the fields where both can
be scored Contract binds *source* and *pattern* better when it completes (65.5 % / 58.6 % on its
subset vs 0 % / 46 %). What does **not** change is the semantic picture: both targets miss roles,
spans and constraints, and neither reaches 99 % valid. The roadmap's decision (20-18: model emits
`IntentFrame`, engine lowers) is not overturned by this — the frame is smaller, the value-accuracy
ceiling is similar, and the failure modes are the same — but **the 20-17 exit as written cannot be
met by 0.8B on this prompt set, and the choice between targets does not rescue it.**

### 5.6 2B: the cap, then the gate

The 2B run (IntentFrame, cap 224) is 14.0 % valid with 86.0 % truncation — statistically the same
wall as the 0.8B at that cap (11.5 % / 89.0 %), not better, because it writes longer. Its 40-prompt cap-768 subset completes 95 % of what
the 0.8B could not, so the 2B's modelled full-set rate at 768 is 95.7 % (truncation 4.3 %), and its
per-token cost alone is 27.3 ms (~11.9 s median for a completed 448-token frame). That is the only
configuration in this probe within 4 points of the gate; it still misses 99 % because the last few
percent are the same degenerate fill. 2B/4B GPU tax was out of scope (`2-R2` §6 try-out 8).

## 6. What these two measurements do NOT settle

- **Semantic adequacy on real traffic.** The 200 prompts are template-generated over 8 enumerated
  slots with no typos, no ellipsis, no pronoun reference, no multi-slot ambiguity; a model that binds
  the right slots on these may still fail a real request, and gold spans are exact-substring equality
  (strict). This probe therefore bounds *structure + role discipline*, not accept rate (§27.15, R-IMPL-5).
- **The lowering path.** Nothing here runs `IntentFrame → Contract<Skeleton>`; a frame with every
  object in `role:"destination"` would fail lowering for reasons this experiment only *implies*.
  Valid-frame *rate* does not translate into a working contract without the lowering engine.
- **A cap point at which 0.8B reaches 99 %.** Only 224/320 (full) and 768 (subset) were measured;
  the 768 full-set numbers are modelled from a 40/39-prompt stratified sample, not a census.
- **Whether a compact-whitespace grammar or tighter `maxItems` lifts the rate.** Strongly indicated
  by §5.3 (1.66–1.89× token inflation; 8-of-8 object saturation; cap sensitivity) but **not measured**.
- **Sampling variance.** Greedy only, one seed. `2-R4` §5.5 notes CD failures are stable across
  temperature × sample, but temperature 0 is not bit-exact; per-field rates could shift a few points.
- **2B/4B, other quantisations, other runtimes** (vLLM/Ollama), non-English prompts, multi-turn.
- **`Contract` as designed in `2-R2` vs this projection.** The R2 `Contract` schema has
  `{"type":"object"}` holes at `do`/`branches`; a lint-fixed schema (S4) would close the nesting loop
  but not the repetition.

## 7. Observations

- **A grammar's `maxItems` is a prompt-engineering knob.** The single largest validity lever here is
  `maxItems`/`max_candidates` in the schema: the 0.8B will use every slot the grammar allows. The
  IntentFrame schema's `maxItems: 8` objects && `16` candidates && `maxLength: 256` is far more than a
  6-field intent needs; shrinking it is a one-line schema change that would cut output length
  several-fold and should be measured first.
- **Prettiness is a tax on both latency and the gate.** The model emits two-space-indented JSON under
  any whitespace-tolerant GBNF; at 224 tokens that consumes roughly half the budget (1.7–1.9× tokens).
  A grammar that allows only single spaces (or none) would buy more than a 2× cap increase.
- **`annotations` is where unconstrained truth hides.** 81/84 valid Contracts carried the useful
  strings in the free-form `annotations` map, not in `nodes`; any "source present" metric that greps
  the output would score 93 % while the contract is semantically empty. Score by path in the typed
  fields, as §5.4 does.
- **The R2 Contract schema's untyped `do`/`branches` is a loop amplifier.** The measured nesting loop
  (§5.2) is not the model's invention: it is licensed by `{"type":"object"}` items in the recursively
  applied node kinds. This reinforces `2-R2` S4's lint and `2-R4` §5.6's acyclicity requirement.
- **`role` is a semantic field the grammar cannot check.** IntentFrame's `role` enum is enforced
  (it is one of 5 strings) — the model simply picks `destination` every time. Either the prompt must be
  taught the role inventory with a worked example, or role must be lowered positionally by the engine.
- **llama-server tolerates the 600-rule grammar on every request** without a compile stall: 719
  decodes at ~200–320 tokens each, no timeout, no per-request init error.

## 8. Suggested wording for the roadmap / spec (not applied to existing reports)

| Target | Change |
|---|---|
| roadmap §5 **20-17 exit** | replace "≥ 99 % schema-valid at 200 prompts" with: "≥ 99 % schema-valid **and non-empty**, `finish_reason=length` ≤ 1 %, **at a pinned per-schema `max_tokens`**; value accuracy reported separately" — and set the pin from a cap sweep, not a single cap (this probe: cap 224 → 11.5 % valid at 0.8B; modelled cap 768 → 73.8 %; 2B → 95.7 %). **The 0.8B does not meet the exit on this prompt set; the 2B does not either (95.7 % modelled).** |
| roadmap §5 **20-18** | add "grammar `maxItems`/`maxLength` bounds are part of the prompt design and must be validated in the cap sweep"; add "role/placement accuracy, not just schema validity, is the acceptance metric" |
| 20-17 grammar cache | store `max_tokens` per schema beside `grammar_hash`; the same `.gbnf` needs a different cap for 0.8B and 2B |
| 2-R2 S4 lint | add "no `{"type":"object"}` holes in recursive node lists" (measured nesting loop) |

## 9. Reproduce

```sh
cd /Users/mds/.hermes/cache/scratch/closeout-P2        # = docs/2-research/data/closeout/P2-src in the repo
python3 P2-dataset.py P2-dataset.jsonl                  # seed 20261222, 200 prompts
# grammar staleness (byte-identical → no regeneration needed):
../codex-research-R2/gbnf_driver ../../R2-schema-intentframe.json > regen_if.gbnf
../codex-research-R2/gbnf_driver ../../R2-schema-contract.json    > regen_c.gbnf
/opt/homebrew/bin/llama-server -m <0.8B>.gguf -c 2048 -t 4 -np 1 --port 8087 --host 127.0.0.1 --seed 42 -ngl 99
python3 P2-run.py --target intentframe --port 8087 --out P2-0.8B-intentframe.jsonl --n-predict 224
python3 P2-run.py --target contract    --port 8087 --out P2-0.8B-contract.jsonl    --n-predict 320
python3 P2-run.py --target intentframe --port 8087 --dataset P2-dataset-if-trunc40.jsonl \
        --out P2-0.8B-intentframe-cap768-subset.jsonl --n-predict 768
python3 P2-aggregate.py P2-0.8B-intentframe.jsonl P2-0.8B-contract.jsonl --out P2-aggregate-0.8B.json
python3 P2-overhead.py P2-0.8B-intentframe.jsonl P2-0.8B-contract.jsonl > P2-overhead.json
```

`P2-run.py` is resumable by `id`, records `loadavg`, `stop_type`, timings, raw text, validator
errors and all extracted slots per prompt; `P2-validate.py` is a self-contained JSON-Schema-subset
validator (no third-party package, no Python at runtime requirement — this is a scratch probe only).

## 10. Artifacts

- `data/closeout/P2-dataset.jsonl` + `P2-dataset.py` — 200 prompts, gold, seed 20261222; subset files
  `P2-dataset-{if,contract,2B-if}-trunc40.jsonl`.
- `data/closeout/P2-0.8B-intentframe.jsonl`, `P2-0.8B-contract.jsonl`, `P2-0.8B-*-cap768-subset.jsonl`,
  `P2-2B-intentframe.jsonl`, `P2-2B-intentframe-cap768-subset.jsonl` — one JSON object per prompt.
- `data/closeout/P2-aggregate-0.8B.json`, `P2-aggregate-0.8B-cap768.json`, `P2-aggregate-2B.json`,
  `P2-aggregate-2B-cap768.json`, `P2-cap-sensitivity.json` (modelled 768 estimates),
  `P2-overhead.json`, `P2-grammar-check.json`, `P2-dataset-summary.json`, `P2-probe.json` (config,
  commands, metric definitions).
- `data/closeout/P2-src/` — the five scripts, `gbnf_driver.cpp`, `chat_template.jinja`, server and run
  logs, regenerated GBNFs.
