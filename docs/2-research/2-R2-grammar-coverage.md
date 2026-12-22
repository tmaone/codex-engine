# 2-R2 — Grammar coverage: Contract JSON Schema → GBNF/LLGuidance (`R-IMPL-2`)

| Field | Value |
|---|---|
| Item | `R-IMPL-2` → `2-R2` |
| Roadmap § | `docs/3-implementation/20-codex-engine-implementation-research.md` §6 row R-IMPL-2, §5 round 20-17 (exit: "0.8B decodes a valid `Contract<Skeleton>` ≥ 99 % of 200 prompts"), 20-18 (NL → `IntentFrame` → `Contract<Skeleton>`) |
| Feeds | 20-17 (grammar cache, engine choice), 20-18 (what the LLM emits), 20-14 (schema surface) |
| Date | 2026-12-22 |
| Status | complete; two sub-probes blocked (2B/4B CPU tax, 200-prompt validity rate — see §6) |
| Evidence grade | strong for conversion and coverage (host runs of llama.cpp's own converter, 36 schemas, 3 real decodes); moderate for CPU tax (host was shared with sibling probes); paper-level for coverage benchmarks |
| Fan-out | providers used: research-fused (exa+tavily), brave, exa, parallel, keenable, tavily, firecrawl, donsetch · queries: 10 · calls: 46 · results: 796 · unique URLs: 454 · pages read: 16 |
| Host probes | 5 run (toolchain survey, converter driver × 36 schemas, structural closure, decode on 135M and 0.8B, CPU-tax pairing), 2 blocked |

## 1. Verdict

The full `Contract<Skeleton>` shape converts to GBNF without error on the installed
llama.cpp 1.2.0 (600 rules, 52 KB, 2.3 ms), and a 0.8B Qwen3.5 Q4_K_M with a 248,320-token
vocab initialises and decodes under it with **no measurable per-token overhead** beyond host
noise (±1 ms/token against a 9.3 ms/token baseline); the earlier 2× GBNF slowdown of the
2024 benchmark is not what current llama.cpp does on this host. But conversion is silently
lossy for six JSON Schema keywords, LLGuidance is **not** in the Homebrew build (the binary
prints "llguidance … is not enabled"), and the 600-rule grammar is 11.5× the rule count of
a 52-rule `IntentFrame` — while the only evidence for 2026 small-model constrained decoding
says grammar fixes structure and leaves semantics untouched. **Decision:** the LLM should
emit the small `IntentFrame` (§15.3 six fields + spans, R206) and the engine should lower it
to `Contract<Skeleton>` deterministically; `Contract` stays a define-by-code typed ADT, not a
prompt target. Confidence: high on convertibility and on LLGuidance being absent from the
default build; moderate on the CPU-tax magnitude (shared host) and on the 2B/4B untested.

## 2. The research question

### 2.1 As posed by the roadmap

> **Grammar coverage**: compile the full `Contract` JSON Schema to GBNF/LLGuidance;
> coverage, compile time, CPU tax on 0.8B/2B; unsupported constructs
> — decides whether the LLM emits `Contract` directly or a smaller `IntentFrame` the engine lowers.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q2.a` Does the `Contract` schema as §16.2–§16.4 defines it convert at all, and at what size? | converter run on a representative schema; rule and byte counts | whether a `Contract` grammar is tractable at all |
| `Q2.b` Which JSON Schema constructs does each engine honour, drop, or reject? | primary docs + converter source + micro-schema matrix | the allowed-schema authoring rules for `codex-models` |
| `Q2.c` What does compilation cost at start-up and per token? | measured conversion time; measured decode rate with/without grammar on 0.8B | grammar cache policy (§30.2, `grammars/<hash>.gbnf`); 20-17 exit |
| `Q2.d` Is LLGuidance reachable in the shipping build, and what would enabling it cost? | binary inspection, build docs, `%llguidance` probe | D140 "llama.cpp (GBNF/LLGuidance)" precision; asset/runtime plan |
| `Q2.e` Is a `Contract` emit materially harder for a 0.8B model than an `IntentFrame` emit? | rule/bytes ratio; 2026 benchmark on CD vs semantics; schema surfaces | the 20-18 prompt target; whether 20-14 shrinks |
| `Q2.f` Which silent drops matter for a schema the project authors itself? | failure-mode issues; construct matrix | a schema lint + fixture corpus in `codex-models` |

### 2.3 Scope

In scope: the §16.2 envelope and §16.3 node kinds as a JSON Schema; GBNF via llama.cpp
1.2.0 (b13368, commit `7b923e60a`); LLGuidance as documented; small-model decode on the
host; measured conversion and CPU behaviour. Out of scope: outlining the typed Rust `Contract`
ADT (20-14), eval-set rate (R-IMPL-4/5), the runtime trait shape (R-IMPL-3).

## 3. Background

### 3.1 What the specification commits to

- **§30.5** — constrained structured output is the default: "the caller passes a JSON Schema;
  the runtime compiles it to a grammar (cached by schema hash), decodes with the grammar, then
  the engine validates semantically (types, ranges, enums, ID existence) and applies a
  deterministic repair ladder". Runtime: "llama.cpp bindings (GGUF) … optional **LLGuidance or
  GBNF grammar** compiled from the Contract JSON Schema (V302)"; the system prompt describes the
  schema; "grammars constrain structure, not meaning".
- **§30.5, §30.9.1** already permit both targets: a model "may emit a JSON
  `IntentFrame`/`Contract<Skeleton>`"; §30.9.1 reads "NL → `IntentFrame` / `Contract<Skeleton>`".
  **§15.3** fixes the intent's six fields; **R206** requires spans; **§16.2 (C87-19)** fixes
  `Contract<Skeleton|Resolved|Anchored>` with `SlotValue = Resolved | Literal | Ref |
  Unbound(candidates)`; **§16.3** lists twelve node kinds and their shared attributes.
- Standing decisions the answer must respect: **D136** (output constrained to typed contracts,
  never argv; degrade to grammar/lexical), **D140** (one `ModelRuntime`, llama.cpp for decoders),
  **R239** (grammar/JSON-Schema constrained, semantically validated, repaired; journalled),
  **§30.12** (no external daemon behind the runtime), **N.3** (grammar coverage "unmeasured —
  research task 2"; this report is that measurement), no Python at runtime (§30.2, 20-17 exit).
- **§30.2 / §30.3**: `grammar.*` artifacts are engine-owned, content-addressed by schema hash
  (`grammars/<schema-hash>.gbnf`); every call journals `grammar_hash` (§30.9).

### 3.2 State of the field

- **llama.cpp GBNF** (primary, master docs 2026-12-22): converts "a subset of" JSON Schema;
  defaults `additionalProperties` to **false** (a deliberate departure from the JSON Schema
  default); warns that grammars have "performance gotchas" (#4218, open since 2023-11-25) and
  that chained `x? x?` optionals "may result in extremely slow sampling".
- **LLGuidance** (primary: README, docs/json_schema.md, 2025-06 blog; llama.cpp
  `docs/llguidance.md`): JSON Schema Draft 2020-12 coverage with published percentages over
  the 11k maskbench schemas — `oneOf` 68 %, `allOf` 98 %, `patternProperties` 98 %, `pattern`
  99 % (no lookarounds), `format` 74 %, `minProperties` 90 %; "**unsupported schemas result in
  an error message—no keywords are silently ignored**"; token mask ≈ 50 µs average
  (p99 0.5 ms, p100 20 ms) for a 128k tokenizer; merged into llama.cpp on 2025-02-01 (b4613),
  but only under `-DLLAMA_LLGUIDANCE=ON` (needs Rust/cargo).
- **JSONSchemaBench** (arXiv 2501.10868v3, 2025-02-27; Llamacpp 0.3.2, 2024-11-16, A100,
  Llama-3.1-8B): llama.cpp was last in Test-Suite categories won (0), 37 categories with
  compile errors, 18 over-constrained, 7 under-constrained (for comparison Guidance 25/7/1);
  TPOT 27–30 ms vs 15–17 ms LM-only, i.e. GBNF roughly doubled GPU decode time in that version.
- **2026 small-model evidence** (arXiv 2609.23742v1, 2026-09-20, 0.6B–4B, 14 tasks, native /
  Outlines / XGrammar): constrained decoding lifts schema validity from 78.6–92.9 % to **100 %**
  in every model, but "content accuracy reveals a persistent semantic gap that is
  scale-dependent … CD's reach ends exactly where schema conformance ends".
- Community/secondary 2026 write-ups (aggregator blogs returned in volume by the search
  providers) repeat the same architecture comparison; they add no primary numbers and are
  treated as secondary in §11.

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---|---|---|---|---|
| research-fused (exa+tavily; 6 angles) | 6 | 120 | — | 0 | 6,861 ms |
| brave | 6 | 120 | — | 0 | 968 ms |
| exa | 6 | 120 | — | 0 | 662 ms |
| parallel | 6 | 120 | — | 0 | 759 ms |
| keenable | 6 | 60 | — | 0 | 724 ms |
| tavily | 6 | 120 | — | 0 | 355 ms |
| firecrawl | 6 | 95 | — | 0 | 4,902 ms |
| donsetch (intent=code/paper) | 4 | 41 | — | 0 | 1,499 ms |
| **total** | **46** | **796** | **454** | **0** | — |

Per-call records: `data/R2-fanout.jsonl`; roll-up `R2-fanout-summary.json`.
The `web_search_plus` calls were executed through the plugin's documented CLI
(`~/.hermes/plugins/web-search-plus/search.py`, same `wsp_core` engine, `--compact`
JSON parsed for URLs/counts) so that each call could be timed and logged in the same
harness; the fused research call auto-routed to exa+tavily, as the tool does.

Angles: (1) broad `llama.cpp GBNF json_schema_to_grammar`; (2) source/issues `$ref` recursion
`oneOf`/`anyOf`; (3) LLGuidance docs/speed; (4) JSONSchemaBench benchmarks; (5) failure modes
(patterns, lengths, recursion, small models); (6) 2026 state (xgrammar vs llguidance vs GBNF).

Pages read (16): llama.cpp `grammars/README.md` and `docs/llguidance.md`; issues #21228,
#16790, #30749, #29006, #4218; PR #5978, #21003; LLGuidance `docs/json_schema.md`, README,
the "llg-go-brrr" post; arXiv 2501.10868 (abstract + HTML) and 2609.23742 (abstract);
JSONSchemaBench README. No fetch hit a wall; no firecrawl escalation was needed. The field is
**not** thin for GBNF/LLGuidance, but it is noisy: roughly a third of returned URLs were
SEO or aggregator pages with no primary content.

## 5. Findings

### 5.1 `Q2.a` — the `Contract` shape converts; cost is in the rule count

Schema constructed from §16.2 (18 envelope fields, 5 enums, one UUIDv7 pattern, one
`@secret:` pattern, closed objects) and §16.3 (11 of the 12 node kinds, each a closed object
with `kind` const + shared attributes + `dependsOn`/`timeout` patterns, `oneOf` over kinds),
plus `$defs`/`$ref` variants — `data/R2-schema-contract.json`.

| Bundle | Rules | Bytes | Conversion median (measured, 5 reps) | Undefined refs |
|---|---|---|---|---|
| `S_intentframe` (52 rules) | 52 | 3,721 | 0.17 ms | 0 |
| `S_contract` (unrolled, 11 kinds) | 600 | 51,961 | 2.27 ms | 0 |
| `S_contract_rec` (`$defs` + recursive node list) | 342 | 29,888 | 1.13 ms | 0 |

Conversion succeeds for all 36 probe schemas (0 failures); `force_gbnf=true` returns the same
grammar as `false` in this build (measured; the flag only selects the compiled-out LLGuidance
path). The `S_contract` grammar was accepted by llama.cpp at both 49,152 and 248,320 vocab
sizes (probe §4 of `R2-probe-commands.md`), so the `MAX_REPETITION_THRESHOLD` fallback of
issue #21228 did not trigger here — note that issue was reproduced on build 8576 with `$ref`
inlining, and the fix PR #21003 was closed unmerged (2026-03-25).

### 5.2 `Q2.b`/`Q2.d` — GBNF is the only reachable engine in the default build; it is lossy

Measured on the installed binary: `strings libllama-common` → "llguidance (cmake
-DLLAMA_LLGUIDANCE=ON) is not enabled"; a `%llguidance` grammar-file header aborts with
`failed to parse grammar: llguidance is not enabled`. So §30.5's "LLGuidance or GBNF" is, in
the Homebrew artifact, GBNF only. Enabling it is a build-time switch requiring Rust/cargo
(llama.cpp docs), not a runtime flag.

Construct matrix (measured on 36 micro-schemas; each row one schema, see
`R2-probe-conversion.json`, and the emitted GBNF in `R2-contract.gbnf` for the shape):

| Construct | Result | Warning |
|---|---|---|
| `enum`, `const`, `type` array (nullable) | honoured | — |
| `integer` `minimum`/`maximum` (incl. 0..10⁶) | honoured exactly | — |
| `number` `minimum`/`maximum` | **dropped** | none |
| `string` `minLength`/`maxLength` | honoured (`char{1,64}`) | — |
| `pattern` anchored, `[a-z]{8}`, alternation, UUIDv7 | honoured | — |
| `pattern` unanchored or with lookahead | replaced by `string` | stderr WARNING |
| `pattern` **together with** `maxLength` | length **dropped**, pattern kept | none |
| `patternProperties` | object collapses to `"{}"` | none |
| `uniqueItems` | **dropped** | none |
| `if`/`then` | **dropped** | none |
| `prefixItems` | honoured (fixed pair) | — |
| `oneOf` / `anyOf` (discriminated) | honoured, branch rules per alternative | — |
| `allOf` (disjoint objects) | merged | — |
| `$defs`/`$ref` (incl. recursive) | honoured as named rules; recursion allowed | — |
| `format: date-time` | honoured | — |
| `additionalProperties: true` / schema | honoured | — |
| `additionalProperties` absent | treated as **closed** (README says intentional) | none |
| “empty schema” `{}` | any JSON value | — |

The `pattern`+length rule is issue #30749 (opened 2026-10-18, closed) — still present at
build 13368: `json-schema-to-grammar.cpp` returns from the `pattern` branch before the length
branch (line 1007–1009 of the commit-`7b923e60a` file). LLGuidance's docs claim errors instead
of silent drops for its own path, which is the strongest single argument for it — but it is
not in the default binary.

### 5.3 `Q2.c` — compile is milliseconds; per-token tax is below the host noise floor

| Measurement | Basis | Value |
|---|---|---|
| Conversion, `S_contract` (600 rules) | measured, M1, driver linked to llama.cpp | 2.27 ms median (1.13 ms recursive, 0.17 ms `IntentFrame`) |
| Grammar init + decode at 49k vocab (135M Q4_K_M) | measured, llama-cli | no init error; generates `{"id":"12345678-1234-7…` |
| Grammar init + decode at 248,320 vocab (Qwen3.5 0.8B Q4_K_M) | measured, llama-completion, read-only use of R1's on-disk GGUF | no init error; output `{"id":"12345678-9012-7890-8901-…","from":"user","nodes":[` |
| Decode 0.8B, n=200, 4 threads, 4 interleaved rounds | measured | no grammar median **9.29** ms/token; `S_contract` **9.09**; second series none 8.65 / `S_intentframe` 10.01 / `S_contract_rec` 9.39 |
| Decode 135M, n=192–256 | measured, noisy | medians 7.8–9.1 ms/token; host bimodal (86–138 t/s), not usable for a delta |
| 135M paired, n=16 | measured by R-IMPL-4 (`R4-probe-grammar-cpu-tax.txt`) | 7.41 → 10.27 ms/token, **+2.86 ms (+38.6 %)** |
| 8B on A100, llama.cpp 0.3.2 | published (JSB Table 2) | TPOT 27–30 ms vs 15–17 ms LM-only (≈ +14 ms/token) |

Reading: the 2024 published penalty was a property of GBNF mask computation against a 128k
vocab on a GPU-bound pipeline; on this host, with 2026 llama.cpp and a 248k vocab, the
Contract grammar's per-token cost is not separable from noise — order 0–1 ms/token, and the
host was concurrently running sibling probes (R1, R4, R5), so short runs were discarded.
R-IMPL-4's tight 135M pair (+2.9 ms/token) is the conservative bound: at 0.8B's ~9.3 ms/token
that would be ~+30 %, so **the honest statement is that the tax is somewhere between
negligible and ~1–3 ms/token and must be re-measured on an idle host in 20-17.** No modelled
extrapolation to 2B/4B is offered (their GGUFs are not on disk; downloading them is
1.5–2.7 GB, over the 200 MB limit).

### 5.4 `Q2.e` — `IntentFrame` is 11.5× smaller and is the only target with a sound grounding story

| Surface | `IntentFrame` | `Contract<Skeleton>` |
|---|---|---|
| rules / bytes | 52 / 3,721 | 600 / 51,961 |
| alternations / quantifiers | 32 / 21 | 345 / 325 |
| fields the model must get right | 6 intent fields + spans | 18 envelope fields, node kinds, per-kind params, `SlotValue` unions, `Postcondition` predicates |
| values | spans + candidate lists (from the engine's enumeration, §15.3) | `SlotValue` can be `Unbound(candidates)` — a list the model cannot ground |
| lowering | engine builds `Contract<Skeleton>` deterministically (§15.2 pipeline) | the model's JSON *is* the contract |

The schema-valid vs value-right gap is exactly what the 2026 benchmark measures: CD reaches
100 % schema validity and no further, with semantic failures "scale-dependent" and
"CD-resistant" (arXiv 2609.23742). §15.2 already makes grounding ("nouns are enumerated before
any command is composed") and capability resolution engine work. Asking a 0.8B model to emit
a 600-rule grammar's worth of nested structure buys nothing that the engine must not verify
anyway, and it moves the failure surface from "which of six fields" to "which of twelve node
kinds, in which order, with which optional attributes". `IntentFrame`'s 52-rule grammar is
also the shape a 0.8B model can plausibly satisfy on ≥ 99 % of prompts; the Contract route
was not measured here because the 200-prompt validity rate is R-IMPL-4/5 scope — and that
absence is itself a reason not to commit 20-18 to the larger target.

### 5.5 `Q2.f` — what a self-authored schema must avoid

Because `Contract` is authored by the project (not user-supplied), the lossy keywords are a
checklist, not a blocker: keep `additionalProperties: false` explicit, use `enum`/`const`,
integer-only ranges, anchored patterns without lookahead, no `pattern`+length combinations,
no `patternProperties`, no `if`/`then`, no `uniqueItems`, `$defs` permitted. If the schema
ever crosses into LLGuidance, expect *hard errors* for the 1–32 % of features it does not
cover (`oneOf` 68 % is the notable gap — but only where equivalence is not provable).

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | Installed toolchain survey | `ls`, `--help`, `strings`, `nm` on llama.cpp 1.2.0 | GBNF + JSON Schema flags present; no `llama-gbnf-validator`; LLGuidance compiled out | pass | `R2-probe-commands.md` §0 |
| 2 | Converter via project's own symbol | C++ driver linked to `libllama-common`, headers from commit `7b923e60a` | `json_schema_to_grammar(common_json const&, bool)` callable; no model needed | pass — reusable harness | `R2-probe-commands.md` §1 |
| 3 | 36-schema construct matrix | 5 reps each, warnings on stderr captured | 36/36 convert; 2 warned; silent drops in 6 keywords | findings §5.2 | `R2-probe-conversion.json` |
| 4 | Rule closure check | tokeniser over emitted GBNF, strip literals/classes | 0 undefined refs across 36 grammars; 600/342/52 rules | pass (proxy for `llama-gbnf-validator`) | `R2-probe-structure.json` |
| 5 | Real decode, 135M / 49k vocab | `llama-cli -jf S_contract -n 24` | grammar enforced; no init error | pass | `R2-probe-commands.md` §4 |
| 6 | Real decode, 0.8B / 248,320 vocab | `llama-completion -jf S_contract -n 60` | grammar enforced; no init error | pass | `R2-probe-commands.md` §4 |
| 7 | CPU tax, interleaved | n=200, 4 threads, 3–4 rounds | 9.29 vs 9.09 ms/token (no delta above noise); second series +0.7–1.4 ms | partial — host contention | `R2-probe-cpu-tax-0.8B.json` |
| 8 | 2B/4B CPU tax | — | blocked: GGUFs not on disk; 1.5–2.7 GB download exceeds the 200 MB limit | blocked | — |
| 9 | 200-prompt schema-validity rate | — | not run (R-IMPL-4/5 scope) | deferred | — |

## 7. Observations

- **`llama-cli` is no longer a local binary in this build.** It boots an internal server
  (`srv load_model`, exit path `llama_server exited`), rejects `-no-cnv`; the one-shot tool
  with a per-token timing line is `llama-completion -no-cnv`. 20-17's engine plan should name
  the right binary (`llama-completion` for one-shot, server for streaming).
- **The default `additionalProperties` behaviour is inverted** relative to the JSON Schema
  spec: a schema that omits it becomes closed. Fine for us (we want closed), but it means
  llama.cpp's declarations differ from the JSON Schema Test Suite's semantics — the JSB
  "over-constrained" failures are partly this.
- **Ambiguity is structural, not just per-keyword.** The converter encodes optional
  properties as an ordered "rest" chain per object (`idem-key-rest ::= ("," …)? on-behalf-of-rest`),
  producing 345 alternations and 325 quantifiers in the 600-rule grammar; llama.cpp's own
  README warns these chains "may result in extremely slow sampling". This is the likely place
  a 2B/4B probe would show cost if the 0.8B pair did not.
- **Vocab size is the hidden variable.** Qwen3.5 0.8B has 248,320 tokens (5.05× the 135M probe
  model); mask work and the `MAX_REPETITION_THRESHOLD` guard both scale with the vocabulary, not
  with the schema. Any perf claim must name the tokenizer.
- **`force_gbnf` and `%llguidance` are inert in this build** — tests that assume LLGuidance
  silently exercise GBNF.
- Indexing: `N.3` lists grammar coverage as unmeasured; after this report only 2B/4B tax and
  the 200-prompt validity rate remain open.

## 8. Suggestions

1. **S1 — Make `IntentFrame` the only LLM emit target; lower it to `Contract<Skeleton>` in code.**
   (days) — implies: §30.5 bullet 4 and §30.9.1 wording tightened from "`IntentFrame` /
   `Contract<Skeleton>`" to "`IntentFrame`; the engine lowers"; 20-18 deliverable already says
   `NL → IntentFrame → Contract<Skeleton>`, so this makes the spec agree with the round.
2. **S2 — Constrain the prompt's frame to the §15.3 six fields + spans, nothing else.**
   (days) — implies: §15.3/R206 unchanged; add to §30.9.1 that a frame carries no resolved
   values, only spans and candidate ids from the enumeration (it already says "the model never
   invents a value").
3. **S3 — Keep GBNF as the default grammar engine; keep LLGuidance behind a feature flag.**
   (<1 h) — implies: D140 already says "GBNF/LLGuidance"; add one sentence that the shipped
   binary is GBNF-only unless built with `-DLLAMA_LLGUIDANCE=ON` (Rust toolchain at build time,
   no runtime consequence). No change to §30.12.
4. **S4 — Add a schema lint in `codex-models` plus the 36-schema fixture corpus.**
   (days) — implies: §30.2 `grammar.*` gains a rule "conversion warnings are errors; the
   authored Contract schema may use only the honoured subset (list)"; 20-17 exit adds "all
   corpus schemas convert with zero warnings".
5. **S5 — Re-measure CPU tax on an idle host for 0.8B and 2B before freezing 20-17 numbers.**
   (<1 h) — implies: 20-17 exit criteria; N.3 bullet updated to "0.8B measured (≤ noise at n=200),
   2B/4B open".
6. **S6 — Record vocab size + grammar hash in the journal record** (§30.9 already journals
   `grammar_hash`) — implies: §30.9 add `vocab_size` to the call record so a grammar
   regression is attributable to tokenizer drift. (days)

## 9. Summary

- Full `Contract<Skeleton>` schema converts cleanly to GBNF: **600 rules, 52 KB, 2.3 ms**;
  recursive `$ref` variant 342 rules; `IntentFrame` **52 rules, 3.7 KB, 0.17 ms**.
- LLGuidance is **not** in the Homebrew llama.cpp 1.2.0; `%llguidance` aborts. GBNF only.
- Decode at 0.8B Q4_K_M / 248,320 vocab under the 600-rule grammar: no init failure, no
  per-token delta above host noise (9.29 vs 9.09 ms/token); the 2024 2× GBNF penalty is not
  reproduced. 2B/4B untested (download limit).
- Silent drops in the installed converter: `number` ranges, `pattern`+length, `patternProperties`
  (collapses to `{}`), `uniqueItems`, `if`/`then`; warnings only for unanchored/lookahead
  patterns. `additionalProperties` defaults closed.
- 2026 small-model evidence (0.6B–4B): CD makes schema validity 100 % and leaves semantics
  untouched — so the smaller emit target is the right one regardless of grammar cost.
- Sibling data agrees: R4's +2.9 ms/token is the conservative bound; R1's 0.8B baseline is
  77.9 t/s (tg32, 4 threads) vs 45–54 t/s here under contention.

## 10. Conclusion

Position: **the LLM emits `IntentFrame`; `Contract<Skeleton>` is lowered by the engine** and
is never a prompt target. Confidence high: the schema converts either way, but `IntentFrame`
is 11.5× smaller in rules and the 2026 evidence says the extra grammar only makes the model
more likely to be structurally right about a structure the engine must verify anyway. What
would change this: a 200-prompt study in which a 0.8B model hits ≥ 99 % schema-valid
`Contract` output *and* semantically correct node selection faster than the IntentFrame +
lowering path, measured on an idle host; or a project decision to let the model choose node
kinds directly, which would then need the 600-rule grammar and a lint for its lossy keywords.

## 11. Sources

**Primary — spec and repo.** `docs/1-specification/codex-engine-spec-v2.6.md` §15.2–§15.3,
§16.2–§16.4, §30.2–§30.12, R206, R239, D136, D140, N.3 (read 2026-12-22).
**Primary — llama.cpp (all accessed 2026-12-22).** `grammars/README.md` (master);
`docs/llguidance.md` (master); `common/json-schema-to-grammar.cpp` at commit `7b923e60a`;
issues #21228 (opened 2026-03-31, closed), #30749 (2026-10-18), #29006 (2026-09-17),
#16790 (2025-10-26), #4218 (2023-11-25, open); PR #21003 (2026-03-25, closed); PR #5978
(converter / server integration); installed binary and dylib strings, 1.2.0 b13368.
**Primary — LLGuidance.** `docs/json_schema.md`, `README.md` (v1.0.0 2025-06-23),
"LLGuidance: Making Structured Outputs Go Brrr" (2025-06-11).
**Primary — benchmarks.** JSONSchemaBench, arXiv 2501.10868v3 (2025-02-27; engine table
row "Llamacpp 0.3.2, 2024-11-16"); JSONSchemaBench README (9558 schemas, 10 datasets);
arXiv 2609.23742v1 (2026-09-20).
**Secondary (not relied on for numbers).** SEO/aggregator 2026 comparisons returned by the
fan-out (zylos.ai, tianpan.co, beri.net, neevcloud, astronic.io, iotdigitaltwinplm,
skillveris, etc.); DeepWiki mirrors of llama.cpp docs. UNVERIFIED where they state figures.
**Host measurements (this report).** `R2-probe-*.json`, `R2-probe-commands.md`,
`R2-contract.gbnf`, `R2-fanout.jsonl`; sibling artifact `R4-probe-grammar-cpu-tax.txt`;
`R1-bench-Qwen3.5-0.8B-Q4_K_M.log`.

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §30.5 bullet 4 | "A model may emit a JSON `IntentFrame`/`Contract<Skeleton>`" → the model emits `IntentFrame`; the engine lowers to `Contract<Skeleton>`; state that `Contract` is not a prompt target |
| spec §30.9.1 | say the frame carries spans + candidate ids only; values come from resolvers (reinforces existing sentence) |
| spec §30.2 / §30.3 | `grammar.*`: conversion warnings are errors; authored schema restricted to the honoured construct subset; `grammars/<hash>.gbnf` cache keyed as now |
| spec §30.9 journal | add `vocab_size` beside `grammar_hash` |
| spec D140 | annotate: shipped binary is GBNF; LLGuidance requires `-DLLAMA_LLGUIDANCE=ON` at build time |
| spec Annex N.3 | grammar coverage: 0.8B measured (no per-token delta above noise), 2B/4B + 200-prompt rate still open |
| roadmap 20-17 | exit adds: fixture corpus converts with zero warnings; CPU tax re-measured on an idle host; name `llama-completion`/server binaries |
| roadmap 20-18 | deliverable "prompt templates and grammar for the LLM path" → name the 52-rule IntentFrame grammar |
| register | R-IMPL-2 row: measured, this report; no new requirement id needed |

---

## 13. Close-out probe update — P1 and P2 (2026-12-22)

Two blocked sub-probes were reopened after `cmake` was installed; they change **two** of this
report's claims and add the census it lacked. Evidence: `data/closeout/P1-static-llama-cpp-2.md`,
`data/closeout/P2-200prompt.md`; P2's dataset and per-prompt data in `data/closeout/P2-*`.

### 13.1 The CPU tax is real and lives in the sampler (P1) — corrects §1 and §5.4

The earlier "no measurable per-token overhead" was an artifact: it was read off `llama-cli`'s
`eval time` counter, which does not include grammar masking. Sampling time does. Paired medians,
n=200, 4 threads, ctx 4096, temp 0, 600-rule grammar, vocab 248,320, Metal `-ngl 999` (CPU
`-ngl 0` in brackets):

| Model | sampling no-grammar → grammar (ms/tok) | **sampler delta** | eval-time delta |
|---|---|---|---|
| 0.8B | 0.55 → 5.04 | **+4.5** (+5.9 CPU) | none |
| 2B | 0.41 → 2.74 | **+2.3** (+2.1 CPU) | none |
| 4B | 0.43 → 5.76 | **+5.3** (+4.9 CPU) | none |

Paired sampling delta was positive in **18/18** run pairs (pass 2) and 15/15 (pass 1), ranging
+2.06 to +9.05 ms/token. Sign: high confidence. Magnitude: moderate — the host was not idle
(sibling probes, swap 6.7–14.6 GB, load 2.85–10.09 recorded per run), so absolute numbers are
contended; the *location* of the cost is not. Consequence for the spec: the grammar tax is a
sampler cost proportional to grammar size and vocabulary, not an eval cost; a "cost-free
constraint" claim is withdrawn and §30.5's "constraints cost little" needs the sampler term.
The crate build (`llama-cpp-2`, P1-A) accepts the 600-rule grammar and compiles it in 5.4–8.1 ms.

### 13.2 The 200-prompt census: the 20-17 gate is not met at 0.8B (P2) — revises the §1 decision

Pre-registered design (P2): 200 NL prompts, 16 templates × 8 slots, gold per prompt, greedy T=0,
seed 42, no-think template, Metal. Results (Qwen3.5 Q4_K_M):

| Metric | IntentFrame 0.8B (cap 224) | Contract 0.8B (cap 320) | IntentFrame 2B (cap 224) |
|---|---|---|---|
| schema-valid **and** non-empty | **11.5 %** (23/200) | **42.0 %** (84/200) | 13.5 % (27/200) |
| truncated (`finish=length`) | **89.0 %** | **58.5 %** | 86.0 % |
| invalid / empty / `{}` | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 |
| exact match | 0.0 % | 7.0 % | 0.0 % |
| latency median | 4.24 s | 5.46 s | 9.98 s |
| modelled valid at cap 768 (from a 40-prompt stratified subset, measured) | 73.8 % (70 % measured subset) | 85.5 % (74.4 % subset) | **95.7 %** (95 % subset) |

Reading: with the grammar on, **every** output is grammatical — there were no invalid parses, no
empties, no `{}` — and the failure is **truncation**: the 0.8B does not close the JSON, it fills
the grammar's own array maxima (`maxItems` 8 objects × 16 candidates) and loops
(`sequence→do`) until `max_tokens`. `Contract` beats `IntentFrame` at fixed caps only because its
cap is larger; at equal headroom the ranking is by verbosity, not by grammar difficulty. The token
overhead of the pretty-printed grammar is **1.89×** (IntentFrame) and **1.66×** (Contract) against
the same JSON compacted.

Per-field accuracy on the valid outputs is low where the field is not structurally coerced:
IntentFrame `source` 0 % (all 24 valid frames put `role:"destination"`, none `objects`),
`constraints` 0 % (never emitted), span exact 0/24; Contract `mode` 82.1 %, `source` 28.6 %,
`destination` 48.6 %, `pattern` 34.5 %, `limit` 0/14, `annotations` used in 81/84 (the model
hides uncertainty in a free field).

**What this changes.**
1. The §1 recommendation stands in direction — the model should emit a *small* frame and the
   engine lower — but the frame as drafted is still too large for 0.8B: 11.5 % valid is not a
   gate at any confidence. The gap is the grammar's bounds and its serialisation, not the concept.
   A gate-chase probe (P8, running) tests compact whitespace + `maxItems` 2–4 + a flat frame
   shape; its result, not this paragraph, decides the exact cap and bound.
2. `2B` should be the default NL model for the frame path (95.7 % modelled at cap 768), with 0.8B
   reserved for slimmer tiers; and `Contract` stays a code-side ADT.
3. The 20-17 exit "≥ 99 % of 200" is **not met** by any target at any tested cap; the spec's
   exit needs the cap, the bound and the model class named, or the gate restated (e.g. on a bounded
   frame design, or as "valid ∧ non-empty at a schema-declared token budget").
4. `§4/§5` "empty-but-valid passes a schema check" is a hypothesis not observed: the grammar made
   empties impossible (0/200); the real degenerate class is **truncated-valid-so-far**.

---

## 14. Close-out probe update — P8 (gate-chase, 2026-12-22)

`data/closeout/P8-gate-chase.md`: the gate is **met at 0.8B once the grammar's own bounds make
`finish=length` impossible** — compact whitespace alone is not enough.

| Variant (0.8B, 200 prompts, greedy, Metal, 4 slots) | cap | worst-case doc tokens | valid ∧ non-empty | truncated | exact match |
|---|---|---|---|---|---|
| R2 IntentFrame, **compact whitespace** | 1024 | 10,585 (can hit cap) | **97.5 %** | 2.5 % | 0 % |
| **tight** (objects ≤ 2 × candidates ≤ 2 × `maxLength` 48/32), compact | 640 | 366 | **100 %** | 0 | 0 % |
| **flat** 8-slot frame, compact | 384 | 169 | **100 %** | 0 | **20.0 %** |
| flat, 2B | 384 | 169 | 96.0 % (8 all-null frames) | 0 | 6.5 % |
| flat, 4B | 384 | 169 | 99.0 % | 0 | **42.0 %** |
| tight, 2B | 640 | 366 | 100 % (n=27 partial) | 0 | — |
| R2 Contract, compact | 1024 | unbounded recursion | 8/15 valid, 7 truncated | 47 % | — |

**The mechanism**: when the grammar's worst accepted document (366 or 169 tokens) is below
`max_tokens`, truncation and invalid JSON become structurally impossible. The bounded frame is
therefore the design that meets the 20-17 exit; it also costs 1.3–1.7 s per prompt instead of
4–5 s (65–88 tokens rather than 280–340). Compact whitespace alone leaves 175/200 still filling
`maxItems: 8`; `Contract` still truncates at 1024 (7/15) because its untyped `do`/`branches`
recursion has no finite worst case — a bounded, acyclic Contract grammar remains to be written.

Negatives recorded by P8: stopping at `}` yields 0/5 valid (the brace is stripped by the sampler
path); 2B rewrites literals (`~/Music` → `/home/user/Music`) and produces 8 all-null "install"
frames on the flat frame; the 0.8B emits a false-positive constraint slot in 38/39 cases;
batching is bit-identical to concurrency 1.

**What this changes.** §1's "LLM emits IntentFrame, engine lowers" is right in target but the frame
must be **bounded by construction** (`objects ≤ 2`, `candidates ≤ 2`, `maxLength`, `minLength: 1`
on required strings), serialised compact, with a schema-derived `max_tokens` above the worst-case
document. The 20-17 exit is reachable at 0.8B on that design; value accuracy (20 % exact at 0.8B,
42 % at 4B) stays the separate semantic question.


