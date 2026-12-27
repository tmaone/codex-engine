# probes/runtime — runtime intent → slot filling on the ProgramGraph (step F2)

Evaluates the model's online job on the F1 graph (`data/graph/graph.db`, 476 cards): a natural-language
intent plus host and candidate cards becomes one logical call
`{"program", "operation", "args"}` or `{"error":"unavailable","reason"}`.

Design and numbers: `docs/2-research/2-R35-runtime-slot-fill.md`. Graph: protocol longer
`docs/3-implementation/24-program-graph-protocol.md`, prototype `2-R34`. Engine pin: `2-R33`
(llama-cpp-2 0.1.161 + llguidance 1.11.0, 2B Q4_K_M, greedy, Metal).

## Files

| File | Role |
|---|---|
| `cases.py` | the authored eval intents (host, intent, program, label, args, optional history, alt programs) |
| `make_eval_set.py` | resolves every case against the graph → `RUNTIME-set.jsonl` + `RUNTIME-set-meta.json` (status, argv fragments, gap evidence, node ids) |
| `retrieve.py` | bge-small-en-v1.5 host-filtered retrieval (k=5 programs, M=14 labels, label-token boost), card excerpts from `data/graph/cards` |
| `runtime_eval.py` | prompt + per-turn llguidance schema (H-grammar), engine run via `engine-matrix runtime`, scoring, ablations, `grammacheck` by-construction checks, summary |
| `gap_analysis.py` | vocabulary-gap quantification (eval-set and graph level) + same-short-form short-label proposals |
| `hooks.py` | H-tok token counts (`engine-matrix tokcount`), H-spec prompt-lookup headroom, hook summary |
| `capability.py` | **capability query (2-R79)** — deterministic `resolve` / `intent` / `how` / `levels` / `list` / `eval` over the protocol 34 capability layer (CAPOP-managers, CAPCENSUS-{programs,system,dev,engine}, curated 89); no model, no embeddings. 2-R80 adds the overlays (dedupe record, verb×object for curated-only/candidate records, print-file cat family, macOS shasum, alpine curated column, candidate forms from SYSTEM-enumerators) and scores the paraphrase lexicon |
| `capability_lexicon.py` | **capability paraphrase lexicon builder (2-R80)** — deterministic, no model: reads the T7 `intent_example` claims (nl2bash, tldr, cheat-sheets, navi-cheats, unixman), maps the command's program/subcommand to a capability id, keeps the NL phrasing when it names the capability → `capability_lexicon.json` |
| `capability_lexicon.json` | the built lexicon (2-R80, 153 capabilities / 2,121 phrasings / 152,056 claims read); read by `capability.py` at index build |
| `capability_cases.py` | the 76-case capability intent set (22 NL, 25 program-shaped, 25 held-out paraphrases, 4 abstain controls) with the expected id and per-family top implementation |
| `capability_eval.py` | scores the capability query: hit@1/@3, abstain, how accuracy per family, e2e, latency → `RUNTIME-capability-{results.jsonl,summary.json}` |

Engine side: `probes/engine-matrix/src/runtime.rs` adds three subcommands to the existing probe
crate (no new dependency):

```
engine-matrix runtime     <model|-> <requests.jsonl> <out.jsonl>   # per-request schema|null, timings, lookup cover
engine-matrix grammacheck <model|-> <checks.jsonl>   <out.jsonl>   # accept/reject a JSON text under a schema
engine-matrix tokcount    <model|-> <strings.jsonl>  <out.jsonl>   # token counts for arbitrary strings
```

`requests.jsonl` line: `{"id", "prompt", "schema": <JSON schema>|null, "n_predict"}`.

## Reproduce

```sh
cd probes/engine-matrix && cargo build --release && cd ../..
python3 probes/runtime/make_eval_set.py
python3 probes/runtime/runtime_eval.py build                      # 4 configs -> data/runtime/
for c in grammar_n0 json_n0 grammar_n3 json_n3; do
  python3 probes/runtime/runtime_eval.py run $c                   # 2B Metal, one model at a time
done
python3 probes/runtime/runtime_eval.py summarize
python3 probes/runtime/runtime_eval.py grammacheck
python3 probes/runtime/gap_analysis.py
python3 probes/runtime/hooks.py
```

Capability query (2-R79, no model):

```sh
python3 probes/runtime/capability.py list --landscape packages
python3 probes/runtime/capability.py resolve "install a package"            # or: resolve install package
python3 probes/runtime/capability.py resolve capability:install-package --json --family ubuntu
python3 probes/runtime/capability.py how capability:install-package --family ubuntu
python3 probes/runtime/capability.py levels capability:install-package
python3 probes/runtime/capability.py eval --write
```

Capability paraphrase lexicon (2-R80, deterministic, no model; rebuild after the claims store changes):

```sh
python3 probes/runtime/capability_lexicon.py --write                 # -> capability_lexicon.json (~10 s)
python3 probes/runtime/capability_lexicon.py --stats                 # per-capability sample phrasings
python3 probes/runtime/capability.py eval --write                    # re-measure with the lexicon
```

Runs write `docs/2-research/data/program-surface/RUNTIME-*.json(l)`; the generated requests, schemas
and raw engine outputs stay in `data/runtime/` (git-ignored). `runtime_eval.py rescore <cfg,...>`
re-scores existing outputs without re-running the model.

## Notes / pitfalls

- **Prompt size is the cost.** The median prompt is ~1,960 tokens for 5 cards × ≤14 labels; prefill is
  ~60 % of a 5.3 s turn, grammar compile 0.2 %. Trim cards/labels before optimising the grammar.
- **llguidance emits object properties in declaration order.** In `args`, declare `value` before
  `files`/`pattern`, or a `value` + `files` answer is rejected by the mask. `grammacheck`'s gold
  acceptance catches this.
- **The grammar is as complete as the candidate set.** Gold answers are accepted 53/53 when the gold
  program was retrieved and 0/9 when it was not — retrieval, not the mask, bounds accuracy.
- **Configs:** `grammar_n0` (all cases, grammar), `json_n0` (all cases, no grammar), `grammar_n3` /
  `json_n3` (history cases only, last 3 turns in prompt and retrieval query).
- Embedder/bge dir resolution follows `probes/graph/embed.py`.
