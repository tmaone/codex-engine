# 2-R4 — Constrained-decoding failure modes and the repair ladder (`R-IMPL-4`)

| Field | Value |
|---|---|
| Item | `R-IMPL-4` → `2-R4` |
| Roadmap § | `docs/3-implementation/20-codex-engine-implementation-research.md` §6 row `R-IMPL-4`; §5 rounds **20-17** (exit) and **20-18** (exit, deliverables) |
| Feeds | 20-17: the ≥99 % schema-valid exit and the 0.8B-vs-2B default (D136) · 20-18: prompt/grammar for the LLM path, deterministic fallback, repair ladder |
| Date | 2026-12-22 |
| Status | complete; one probe **blocked** (end-to-end 0.8B decode on the 200-prompt `Contract<Skeleton>` set — asset and prompt set do not exist yet) |
| Evidence grade | **moderate** — three 2026 measurement studies on 0.5–1.8B models, a 2026 nine-model study, llama.cpp/vLLM issue records, 4 host probes on a 135M model; nothing yet on *our* schema/prompt |
| Fan-out | providers: fused research + brave, exa, tavily, parallel, keenable, donsetch-local (6 of 6 configured; firecrawl had no key) · queries: 15 web + 11 local · calls 101 · results 1,746 · unique URLs 1,004 · pages read 19 (+2 fetch failures) |
| Host probes | 4 run (grammar compile ×11 cases, repetition boundary, CPU tax, empty-output), 1 blocked (§6) |

## 1. Verdict

Constrained decoding at 0.5–2B removes *structural* failure almost completely — schema validity 78.6–92.9 % native → 100 % under Outlines/XGrammar across 5 models and 14 tasks — so the 20-17 exit ("0.8B ≥ 99 % of 200 prompts schema-valid") is attainable at 0.8B **if and only if** the grammar compiles for our schema and actually gets applied; on this host llama.cpp 1.2.0 compiles a non-recursive schema but **aborts the process** (SIGABRT) on `minItems`/`minLength` ≥ 2,048 or a contradictory `{10,2}`, and **refuses** a self-referential `$ref`, so compilation must move to manifest time and be bounded. The failures that remain with the grammar on are not repairable by a re-ask: degenerate loops, empty-but-valid emissions that pass any schema check, and **semantic wrongness** — hard schema decoding *lowers* answer accuracy (19.7 % → 11.0 %) and raises wrong-valid-schema outputs (49.5 % → 88.9 %) on sub-1.8B models, so "schema-valid" and "right" must be scored separately. **One re-ask is not enough as the sole rung, and a blind whole-output re-ask is near-useless**: measured fix rates are 3.6 % (error-feedback resample), 23.6 % (blind resample), 60.0 % (deterministic local repair, 0 model calls), 85.5 % (re-ask only the broken fields, 166 tokens/fix), against 46.4 % of native failures fixed by a constrained retry across 13 models. Settle the ladder as deterministic local repair → one typed, field-scoped re-ask → deterministic `IntentFrame` fallback; pin `temperature 0` + seed + a per-schema `max_tokens` cap on the parse path, and record that `temperature 0` is not bit-exact. Confidence: high on taxonomy and ladder order, moderate on the rates (other prompts; n=55 in the tightest study).

## 2. The research question

### 2.1 As posed by the roadmap

> **Constrained decoding failure modes**: markdown fences, empty output, schema-valid-but-wrong values on our prompt; repair ladder success rate | settles the sampling policy and whether one re-ask is enough

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q4.a` Which failure classes survive grammar-constrained decoding on a 0.5–2B model, at what rates? | Per-class rates from 2025–2026 small-model studies + issue records | §30.5 "grammars constrain structure, not meaning"; 20-17 risk row |
| `Q4.b` Is the 20-17 exit achievable with grammar on? | Schema-validity rates 0.6–4B under CD; grammar-compile behaviour on llama.cpp 1.2.0 | 20-17 exit wording; D136 fallback |
| `Q4.c` Fences, empty output, wrong values with the grammar on vs off? | Fence/empty/semantic rates, both paths | Fail-closed post-validation; 20-18 prompt/grammar |
| `Q4.d` Success rate per repair rung; is one re-ask enough? | Repair/retry studies on small models | §30.5 "one re-ask maximum"; 20-18 |
| `Q4.e` What sampling policy belongs on the parse path? | Temperature/seed sensitivity; determinism evidence | §30.7, §30.9 sampler pins; `max_tokens` |
| `Q4.f` What makes the runtime silently lose its constraint, hang or crash? | Serving-stack defect records; host probe | §30.5 runtime contract, grammar cache, isolation |

### 2.3 Scope

In scope: decoding-time behaviour of a local 0.5–2B GGUF model under JSON-Schema/GBNF grammars in llama.cpp-class runtimes; failure taxonomy; repair evidence; sampling. Out of scope: grammar coverage and CPU tax for the full `Contract` schema (`R-IMPL-2`), engine choice (`R-IMPL-3`), eval-set construction (`R-IMPL-5`), fine-tuning, hosted-API behaviour except as contrast.

## 3. Background

### 3.1 What the specification commits to

`§30.5`: llama.cpp bindings; sampling pinned by the caller (`temperature 0` for parsing, seed, max tokens); **optional LLGuidance or GBNF grammar compiled from the Contract JSON Schema, cached by schema hash**; the engine validates semantically and applies a **deterministic repair ladder (one re-ask maximum, never a free-form retry loop)**; the system prompt also describes the schema; "grammars constrain structure, not meaning". `§30.7`: sampler (`temperature`, `top_p`, `seed`, `repeat_penalty`), grammar and max tokens are named knobs recorded per contract version. `§30.9`: every call journals `{asset_id, params_hash, grammar_hash, prompt_digest, prompt_tokens, completion_tokens, seed, latency}`; `temperature > 0` never for a write-gate change. `§30.10`: output is untrusted text, constrained and validated. Standing decisions: **D136** (if CD proves too weak for 0.8B, `max` default moves to 2B or grammar-only), **D140** (one `ModelRuntime`), **R239** (grammar-constrained, semantically validated, repaired deterministically), **R237** (no external daemon, no Python).

### 3.2 State of the field

- **JSONSchemaBench** (arXiv:2501.10868v3, 2025-02-27; 10k schemas; engines as of 2024-11/12): empirical coverage collapses with complexity — GitHub-Hard Llama.cpp 0.39, Guidance 0.41, XGrammar 0.28, Outlines 0.03; JsonSchemaStore Llama.cpp 0.38, Outlines 0.09; simple schemas Llama.cpp 0.95.
- **llguidance** (README, retrieved 2026-12-22): ~50 µs mean mask (128k vocab), < 1 % over 1 ms; XGrammar precomputation "seconds, and sometimes minutes"; Outlines precomputes masks per state.
- **CD Eliminates Structural Failures but Reveals a Scale-Dependent Semantic Gap** (arXiv:2609.23742v1, 2026-09): 5 models 0.6–4B, 14 tasks; validity 78.6–92.9 % → 100 %; type coercion CD-rescuable, instruction-semantic failures CD-resistant; Llama-1B under XGrammar 0.986 content accuracy vs Llama-3B native 0.777 (constrained 3B 0.991); failures stable across 3 temperatures × 3 samples.
- **The Constraint Tax** (arXiv:2605.26128, 2026-05): Qwen2.5-0.5B/1.5B, SmolLM2-1.7B; validity 61.5 % → 100 % but accuracy 19.7 % → 11.0 % and wrong-valid 49.5 % → 88.9 %; tool-call executable accuracy 91.5 % → 48.0 % at 100 % validity both ways; "reason free, constrain late".
- **Why Does Structured Output Fail?** (arXiv:2610.33949v1, 2026-10-27): 3,997 prompt-enforced attempts, nine configs; 681 fenced failures, only 48.0 % valid after fence-stripping; 354/1,101 retry messages (32.2 %) named only a parse error.
- **StructureBench** (IJCAI 2026, proceedings/2026/267): CD guarantees syntax, not semantics; documents constraint-induced repetition (CIR), worst on code/DSL, reduced by scale but not eliminated.
- **Lost in Space** (arXiv:2502.14969, 2025-02): grammar shape moves accuracy 5–10 %, most for small models; leading-whitespace tokens help.
- **Grammar-Aligned Decoding** (arXiv:2405.21047, NeurIPS 2024): constrained decoding distorts the model distribution.
- **Defect record** (§5.6): llama.cpp #29462, #25923, #34240, #29690, #29006; vLLM #52011, #18173, #75685, #55441; Ollama #20531, #11691. `coles.codes` (2026-07-14): a 30B model loops one valid item for 90 s–18 min, and at high repeat penalty emits "schema-valid with zero items" — 2/2 on validity.

## 4. Fan-out method and yield

`web_search_plus` fused `research` mode and per-provider loops ran through the plugin CLI (`search.py --mode research --research-time-budget 60`; `--provider <p> --max-results 20 --json --no-cache`) — same code path and keys as the tool wrapper — every call logged to `data/R4-fanout.jsonl`; `donsetch_search` ran through the tool (11 calls, latency not exposed).

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused) | 15 | 300 | — | 0 | 7,936 ms |
| brave | 15 | 292 | — | 0 | 888 ms |
| exa | 15 | 300 | — | 0 | 763 ms |
| tavily | 15 | 300 | — | 0 | 335 ms |
| parallel | 15 | 300 | — | 0 | 757 ms |
| keenable | 15 | 150 | — | 0 | 689 ms |
| donsetch (local index) | 11 | 104 | — | 0 | n/a |
| **total** | **101** | **1,746** | **1,004** | **0** | — |

Angles: **A1** JSONSchemaBench · XGrammar · LLGuidance · Outlines. **A2** llama.cpp GBNF issues · vLLM `structured_outputs` · Ollama `format`. **A3** self-correction/repair · re-ask rate · "cannot self-correct". **A4** small-model structured output · Qwen3 0.6B/1.7B. **A5** temperature vs constrained decoding. **A6** schema-valid-but-wrong. **A7** engine/token-mask overhead. Plus 11 local-index queries (paper/code) that surfaced the vLLM/Ollama/llama.cpp issue set. Two PDF reads failed ("PDF broken pipe": `arxiv.org/pdf/2501.10868` → replaced by the HTML version; `aclanthology.org/2025.ranlp-1.124.pdf` → not retried, treated UNVERIFIED). No Reddit fallback needed. Field is **not thin** (1,004 unique URLs; 170+ GitHub URLs).

## 5. Findings

### 5.1 `Q4.a` — the failure taxonomy

| Class | With grammar on | Basis |
|---|---|---|
| Structural invalidity | **Eliminated**: 78.6–92.9 % → 100 % validity (5 models, 14 tasks); 61.5 % → 100 % (0.5–1.7B) | arXiv:2609.23742; arXiv:2605.26128 |
| Markdown fences / prose | **Impossible**; appears only when a stack drops the schema, or on the prompt-only path (49.0 % of attempts) | arXiv:2610.33949; vLLM #18173; Ollama #20531 |
| Empty, schema-valid | **Not prevented**: grammar may accept `{}`/EOT — measured EOT in 1 token; "zero items" reported | probe P1/P4; coles.codes; Ollama #11691 |
| Repetition / number death-loop | **Not prevented**: item loop to `max_tokens` → truncated invalid JSON; `{}` → digit dump | coles.codes; vLLM #52011; StructureBench |
| Schema-valid, wrong value | **Not addressed at all** | 19.7 → 11.0 % accuracy, 88.9 % wrong-valid; 91.5 → 48.0 % executable | arXiv:2605.26128 |
| Schema not compilable | Abort (llama.cpp) or silent `AnySpec` (vLLM) | §6; #29462, #25923; vLLM #18173 |
| Length/pattern cap violations | Valid JSON, wrong value; never fixed by retry | arXiv:2610.33949 (24/24 exhausted runs on `length_bound`) |

### 5.2 `Q4.b` — is ≥ 99 % schema-valid at 0.8B attainable?

Yes, with margin: grammar-on validity is 100 % for every small model measured (arXiv:2609.23742) and 100 % on hard answer-only and tool-call schemas at 0.5–1.7B (arXiv:2605.26128). The binding constraints are three **engineering** preconditions, each recorded as a real failure: (i) the schema must be inside what the compiler accepts — measured here: non-recursive schema compiles, recursive `$ref: "#"` refused, unresolved `$ref` fails fast, `minItems`/`minLength` ≥ 2,048 aborts; (ii) the grammar must actually be applied — vLLM's `AnySpec` and Ollama's skipped schema show a stack can believe it constrained and not have; (iii) `max_tokens` must bound loops. JSONSchemaBench adds the other edge: 2024-era llama.cpp reached only 0.39 coverage on GitHub-Hard, so *coverage* is a gate separate from validity. *Modeled*: with the grammar on, a 0.8B failure against the gate is most plausibly an empty/degenerate emission, not a syntax error.

### 5.3 `Q4.c` — fences, empty output, wrong values on our prompt

- **Fences**: impossible under a grammar; the quantified fence data (681 of 3,997, 48.0 % valid after stripping) is an upper bound for a grammar-less path — and argues that fence-stripping as "repair" recovers at most half and hides the rest.
- **Empty output**: two grammar-legal mechanisms — (a) zero required fields or an optional repetition the model declines (measured: `root ::= "a"{0,5000}` → EOT; `{"type":"object","properties":{}}` → `{   }`); (b) a loop to `max_tokens`. Mechanism (a) passes any JSON-Schema check, so the gate would score it a success. **A gate that accepts `{}` is not a gate**: one required stem field, and the eval asserts non-emptiness.
- **Wrong values**: the dominant residual — 88.9 % wrong-yet-valid under hard answer-only constraints at 0.5–1.7B, 91.5 → 48.0 % executable on a tool call at 100 % validity both ways. CD's reach ends at the schema boundary. The spec's answer is structural (spans; the resolver owns values, §30.9, §27.15); on our prompt this must be measured as accept rate (blocked probe, §6).

### 5.4 `Q4.d` — the repair ladder, rung by rung

| Rung | Fix rate | Cost | Basis |
|---|---|---|---|
| Deterministic local repair (fence strip, quote/comma, coercion; no model) | **60.0 %** (33/55) | 0 model calls | schemarepair (n=55, one model) |
| Blind resample, same prompt | 23.6 % (13/55) | 3,314 tok/fix | schemarepair |
| Resample with validation-error feedback | **3.6 %** (2/55) — worse than blind | 29,628 tok/fix | schemarepair |
| Re-ask only the broken fields | **85.5 %** (47/55) | 166 tok/fix; 90.0 % end-to-end | schemarepair |
| Constrained retry (grammar re-decode) | 676/1,458 native failures fixed (**46.4 %**, modeled); 2,248 preserved, 181 regressed, 782 unresolved | 13 models × 299 tasks, 3,887 pairs | NVIDIA blog; Qwen3.5-0.8B 52.8 → 66.9 % |
| Retry loop with the validation error (hosted, prompt-only) | 451/475 first-attempt failures eventually validated; residual = length violations never fixed | 2–4 attempts | arXiv:2610.33949 |

(1) A blind whole-output re-ask is not worth a token at this scale, and error-feedback resampling is *worse* than blind (anchoring). (2) Deterministic repair is free and fixes most format damage. (3) The only re-ask with evidence is **field-scoped with a typed error** — "re-ask for the failed slot/nodes only". (4) Even then ~half of native failures remain (782 unresolved). "One re-ask maximum" is defensible as a **budget**, not a solution: repair → typed field re-ask → fallback, the fallback carrying the residual. With the grammar on, most residual failures are semantic, so rungs 1–2 rarely fire and never on a semantic error.

### 5.5 `Q4.e` — sampling policy

| Claim | Basis |
|---|---|
| Greedy is a representative eval point: CD failure rates stable across 3 temperatures × 3 samples | arXiv:2609.23742 |
| High temperature under a hard grammar buys nothing: illegal tokens masked, forced distribution costs accuracy | arXiv:2405.21047; arXiv:2605.26128 |
| Constrain the emission, not the deliberation; hard answer-only schema cost 8.7 pp (19.7 → 11.0 %) at 0.5–1.7B | arXiv:2605.26128 |
| Grammar shape is a lever: leading-whitespace forms +5–10 %, most for small models | arXiv:2502.14969 |
| `temperature 0` is not deterministic: 1,000 completions → 80 unique, diverge at token 103 (batch-variant kernels) | Thinking Machines Lab (2025) |
| Loops are bounded only by `max_tokens`; near-greedy 30B looped 90 s–18 min | coles.codes (2026-07-14) |

Keep `temperature 0` + `seed` as the cheapest reproducible point, but (a) add a per-schema `max_tokens` cap and classify `finish_reason = length` as failure, never repairable (a capped loop is truncated JSON); (b) never use `seed`+`T=0` as a determinism or cache-key assumption — `PlanKey` (R207) is the cache identity; (c) if 20-18 measures a large semantic gap, the escape hatch is a two-phase prompt (free reasoning turn, then one constrained emission), not a higher temperature.

### 5.6 `Q4.f` — how the stack loses its constraint, hangs or dies

| Hazard | Basis |
|---|---|
| Unsupported keyword silently unconstrained (`allOf` ≥ 2 → `AnySpec`, digit dump to `max_tokens`, up to 27 min) | vLLM-ascend #18173 |
| 400-vs-fallback divergence between two front-ends | vLLM #75685 |
| Empty schema `{}` → unbounded number death-loop | vLLM #52011 |
| Grammar parse error **aborts the process** (SIGABRT, rc=134) | measured, probes P2/P9 |
| `minItems`/`minLength` ≥ 2,048 abort; 2,001 ok; `{10,2}` abort; older build OOM at 11.4 GB | measured; #29462 |
| Ambiguous grammar: 82 s for one token, blocks all slots, `/health` OK | #34240 (Qwen3-0.6B, CPU) |
| Nested-schema crash at conversion (CVE-2026-52130); control-token failures | #29690; #29006 |
| Mask CPU tax: **+2.86 ms/token (7.41 → 10.27, +38.6 %)** on 135M/49k vocab, 2-field schema | measured, `R4-probe-grammar-cpu-tax.txt` |
| Mask cost in the literature: llguidance ~50 µs mean; XGrammar precompute seconds–minutes; Outlines 3–8 s compile | llguidance README; JSONSchemaBench |

The daemon must never compile a request-supplied schema in-process, must bound `min*` and reject recursion at manifest time, and must **assert** after decoding (validate against the schema; a failure on a grammar path is a runtime bug, not a prompt failure).

## 6. Try-outs and evaluation

Host: macOS 27.3.1 arm64, 16 GB; llama.cpp 1.2.0 (build 13368, commit 7b923e60a); model SmolLM2-135M-Instruct Q4_K_M, 105,454,432 bytes (`data/R4-probe-manifest.txt`), retrieved 2026-12-22, under the 200 MB cap, held in the scratch dir only (repo root untouched). No `llama-gbnf-validator` in this build, so `llama-completion --grammar/-j` was used (compile behaviour on these paths is vocab-independent).

| # | Try-out | Result | Verdict | Artifact |
|---|---|---|---|---|
| 1 | GBNF `{0,5000}` | accepted; EOT immediately | upper bounds no longer rejected; empty output legal | P1 |
| 2 | GBNF `{10,2}` | parse error, SIGABRT (134) | fails, kills the process | P2 |
| 3 | GBNF `root ::= "{" space space "}"` | accepted; decoded `{  }` | #25923 bug 1 not reproducible on 1.2.0 | P3 |
| 4 | Schema `{object, properties:{}}` | accepted; `{         }` | zero-required schema permits empty output | P4 |
| 5 | `maxLength: 524288` | accepted, decoded | #25923 bug 2 not reproducible | P5 |
| 6 | `minItems:10,maxItems:2` | accepted, decoded | array contradiction not caught | P6 |
| 7 | Unresolvable `$ref` | rc=1, "cannot resolve $ref … $defs not found" | fails fast, clear message (**good**) | P7 |
| 8 | Recursive `$ref: "#"` | rc=1, "unsupported $ref # …" | **limitation**: keep `Contract` acyclic | P8 |
| 9 | `minItems: 100000000` | rc=134, "exceeds sane defaults" | abort, not a 400 | P9 |
| 10 | `pattern: ^([a-z]?){2}$` | accepted, decoded | shallow nesting OK | P10 |
| 11 | Flat control schema | accepted, valid JSON | baseline works | P11 |
| 12 | `minItems` sweep | 2,000 ok; 2,001 ok; 2,048 abort; `minLength` 5,000 abort | safe bound ≤ 2,000 | transcript |
| 13 | CPU tax, 3 paired runs `-n 16` T=0 | 7.41 → 10.27 ms/tok (**+38.6 %**); load unchanged | masking ≈ +2.9 ms/token here | `R4-probe-grammar-cpu-tax.txt` |
| 14 | **Blocked**: 0.8B on 200-prompt `Contract<Skeleton>` | needs a 0.8B Q4 asset (over 200 MB) and the prompt set | blocked probe | — |

Blocked command for 20-17: `llama-completion -m <0.8B>.gguf --temp 0 -no-cnv -j contract_skeleton.schema.json -f prompts.jsonl -n <cap>` with a validator per prompt, measuring validity, non-empty rate, `finish_reason=length` rate, slot/value accuracy, compile time; cost = one 0.8B Q4 asset (several hundred MB) plus ~200 short decodes.

## 7. Observations

- **The gate a degenerate answer passes.** `{}`, a zero-item list, or one item repeated to the cap is "valid". Add a required-stem/non-empty clause or 20-17 can be met by a model that extracts nothing.
- **Compilation is a build-time property**: deterministic per (schema, tokenizer), able to abort a process, seconds long for XGrammar/Outlines. It belongs in the manifest with `grammar_hash`.
- **Every silent-loss incident in §5.6 is a serving-stack default** (backend fallback, front-end divergence, thinking-mode bypass), not a grammar defect — our risk is writing the same class of bug, hence the post-decode assertion.
- **"Send the error back" folklore is contradicted at this scale** (3.6 % vs 23.6 %), and 32.2 % of retry messages named the wrong error.

## 8. Suggestions

1. **S1 — Split the 20-17 exit into two numbers** (<1 h). Schema-valid **and non-empty** ≥ 99 %, `finish_reason=length` ≤ 1 %, value accuracy reported separately as the 20-18 metric. Implies: roadmap §5 20-17 exit; §30.5.
2. **S2 — Fix the ladder order** (days). Deterministic repair (no model) → one re-ask **scoped to the failing fields with the typed validator error** → deterministic `IntentFrame` fallback; never re-ask the whole frame or without a typed error. Implies: §30.5, R239, 20-18.
3. **S3 — Compile at manifest time, fail closed, bound the numbers** (<1 h spec, days code). Manifest carries `grammar_hash` + compiled grammar; schema acyclic; `minItems`/`minLength`/`minProperties` ≤ 2,000 (measured abort at 2,048); compile at build time. Implies: §30.5, §30.7.
4. **S4 — Assert, don't trust** (days). Validate every emission against the schema; journal `grammar_applied`; a validation failure on a grammar path is `model.failed`, not a re-ask trigger. Implies: §30.5, §30.9.
5. **S5 — Pin `max_tokens` per schema; `length` is failure** (<1 h). Implies: §30.7, §30.9.
6. **S6 — Test grammar shape as a quality variable** (days, 20-18): pretty-printed vs compact JSON on the same 200 prompts (5–10 % accuracy at stake). Implies: §30.5 template.
7. **S7 — Record the residual** (<1 h). Semantic wrongness is outside the ladder's reach; bounded by grounding (§27) and the eval (R-IMPL-5); it must not consume re-ask budget. Implies: §30.5, §30.9.

## 9. Summary

- Grammar-on eliminates structural failure (78.6–92.9 % → 100 %) and makes fences impossible; fences appear only when a stack drops the constraint.
- The 99 %/200 exit is attainable at 0.8B; its real risks are empty-but-valid outputs, degenerate loops, and compile/apply failures.
- Empty output is grammar-legal and passes a schema check — the gate needs a non-empty clause.
- Schema-valid-wrong-value is the dominant residual: 19.7 → 11.0 % accuracy, 88.9 % wrong-valid, 91.5 → 48.0 % executable.
- Repair rates: deterministic 60 %, blind re-ask 23.6 %, error-feedback 3.6 %, field-scoped 85.5 %, constrained retry 46.4 %. One re-ask is a budget, not a solution.
- Measured on llama.cpp 1.2.0: unresolved `$ref` fails fast, recursive `$ref` refused, `min*` aborts at 2,048; masking +38.6 %/token on a 135M model.

## 10. Conclusion

Position: keep the grammar as default; move schema→grammar compilation to manifest time with a fail-closed, acyclic, bounded subset; replace "one re-ask" with the ordered ladder (deterministic repair → typed field-scoped re-ask → deterministic fallback); score validity, non-emptiness, truncation and value accuracy separately in 20-17/20-18; keep `temperature 0` + seed + a per-schema `max_tokens` cap, without treating it as determinism. Confidence high on taxonomy, ladder order and hazards; moderate on rates. What would change it: a 200-prompt run on a 0.8B asset below 99 % validity with the grammar on (would trigger D136's fallback), > 1 % empty/degenerate outputs (moves the gate, not the design), or a field-scoped re-ask failing to beat the fallback (drops rung 2).

## 11. Sources

**Primary — specification and this repository**: `codex-engine-spec-v2.6.md` §30.5, §30.7, §30.9, §30.10, §27.15, Annex B R237/R239, Annex E D136/D140; `20-codex-engine-implementation-research.md` §5 (20-17, 20-18), §6 (R-IMPL-4); `docs/1-specification/02-research/learning-and-model-runtime.md` V300–V303.

**Primary — papers and measurements**: arXiv:2501.10868v3 (2025-02-27) JSONSchemaBench; arXiv:2609.23742v1 (2026-09); arXiv:2605.26128 (2026-05); arXiv:2610.33949v1 (2026-10-27); arXiv:2502.14969 (2025-02); arXiv:2405.21047 (NeurIPS 2024); IJCAI 2026 proceedings/2026/267 (StructureBench); NVIDIA developer blog, "Improving Bash Generation in Small Language Models with Grammar-Constrained Decoding" (retrieved 2026-12-22); `github.com/habib-analyst/schemarepair` (retrieved 2026-12-22); `github.com/guidance-ai/llguidance` README (retrieved); Thinking Machines Lab, "Defeating Nondeterminism in LLM Inference" (2025); host probe files `data/R4-probe-*`.

**Primary — defect records (retrieved 2026-12-22)**: llama.cpp #29462, #25923, #34240, #29690, #29006; vLLM #52011, vllm-ascend #18173, #75685, #55441, #76191; Ollama #20531, #11691, #8063, #8543.

**Secondary**: coles.codes (2026-07-14); beancount.io research log (2026-07-08); aijsonmedic, firstgiven, glukhov, tianpan, rugvailabs, llms.blog (2026) — used only where they restate primary numbers; RANLP 2025 "The Hidden Cost of Structure" (PDF unreadable — **UNVERIFIED**, not relied on).

## 12. Proposed change list

| Target | Change |
|---|---|
| roadmap §5, 20-17 exit | "≥ 99 % valid `Contract<Skeleton>` **and non-empty, `finish_reason=length` ≤ 1 %**; value accuracy reported separately" |
| roadmap §5, 20-18 exit | name "schema-valid rate"; add "accept rate (value-correct)" as a separate reported number |
| spec §30.5 | ladder = deterministic repair → one typed field-scoped re-ask → fallback; grammar compiled at manifest time, acyclic, `min*` ≤ 2,000, never in the daemon; mandatory post-decode assertion |
| spec §30.7 | per-schema `max_tokens` cap; `temperature 0` + seed is not a determinism guarantee and not a cache key |
| spec §30.9 | journal `grammar_applied` and the post-decode validation outcome; `finish_reason=length` a failure class |
| spec §30.10, Annex B R239 | semantic wrongness is outside the ladder; bounded by §27 and the eval; no re-ask budget |
| roadmap §6, R-IMPL-4 | close with this report; residual question carried by the blocked probe in 20-17 |

---

## 13. Close-out probe update — P2 (the 200-prompt census, 2026-12-22)

`data/closeout/P2-200prompt.md` measures the gate this report predicted the shape of, and it
changes the failure taxonomy: the dominant grammar-on failure at 0.8B is **not** invalid output
but **unfinished** output.

| 0.8B, 200 prompts, greedy | IntentFrame (cap 224) | Contract (cap 320) |
|---|---|---|
| schema-valid ∧ non-empty | 11.5 % | 42.0 % |
| truncated (`finish=length`) | 89.0 % | 58.5 % |
| invalid parse / empty / `{}` | 0 / 0 / 0 | 0 / 0 / 0 |
| exact match | 0 % | 7.0 % |

- The grammar made invalid JSON and empty objects **impossible** (0/200 in both targets) — the
  "empty-but-valid passes the schema check" hazard of §5.1 is real in principle but never fired.
  The model instead saturates the grammar's array bounds (`maxItems` 8 × 16 candidates) and loops
  until the cap: the truncation rate is the failure, and it is a **length/headroom** property.
- At a larger cap (768, 40-prompt stratified subset) validity rises to 70 % (IF) / 74.4 %
  (Contract); 2B reaches 95 % on the subset. No tested configuration reached 99 %. The 20-17 gate
  is **not met** as written; the gate must name its cap, its bounds and its model, or be restated.
- Pretty-printed grammar costs 1.89× (IF) / 1.66× (Contract) tokens over compact JSON — a
  grammar-design lever, tested in P8.
- Field accuracy on valid outputs confirms the semantic residual already reported here: structurally
  free fields are wrong (`source` 0 %, `constraints` 0 %, span exact 0/24 in IF; `pattern` 34.5 %,
  `limit` 0/14 in Contract), while enum/coerced fields are strong (`mode` 82.1 %). `annotations`
  was used in 81/84 Contract outputs — the model routes uncertainty into any free field it is given,
  which is an argument for keeping the frame free of free-text fields.

**Consequence for the ladder**: `finish_reason=length` must be a first-class failure that the
ladder never treats as a parse error; a field-scoped re-ask cannot rescue a truncated generation
(its budget is already spent) — the repair for truncation is a **bound-and-cap change in the
schema**, not a re-ask. §8's S5 (`max_tokens` per schema) is now the load-bearing control.

---

## 14. Close-out probe update — P8 (bounded grammar closes the truncation class, 2026-12-22)

`data/closeout/P8-gate-chase.md`: with the grammar's worst-case document below `max_tokens`,
truncation and invalid JSON become impossible — 0.8B hits **200/200 valid ∧ non-empty** on the
"tight" (objects ≤ 2, candidates ≤ 2, `maxLength`) and the "flat" 8-slot frames, **0 truncated**.
Value accuracy stays the residual: **20 % exact** (flat, 0.8B), 42 % (4B), 6.5 % (flat, 2B).
Compact whitespace alone leaves 97.5 % valid (175/200 still fill `maxItems: 8`); `Contract` at
1024 still truncates 7/15 because its untyped recursion has no finite worst case.

**Consequence for the ladder and the gate**: the exit should be split as (i) schema-valid ∧
non-empty at a schema-derived cap **with bounded grammar** (met at 0.8B), (ii) value accuracy
reported separately (20–42 %), (iii) truncation is now a design error (`max_tokens` below the
worst-case document), not a model property.


