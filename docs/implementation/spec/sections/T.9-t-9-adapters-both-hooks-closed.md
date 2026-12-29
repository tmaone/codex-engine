### T.9 Adapters: both hooks closed (`2-R32`, `2-R38`)

| Adapter | Result | Verdict |
|---|---|---|
| **Extraction** (`E-adapter`, options field) | 78.7 / 82.5 % recall vs incumbent 80.7 / 89.6 % → **−2.0 / −7.1 pp**; invented 0.0 % both after the gate (15.1 vs 19.7 pre-gate); latency 0.40×; 11.23 MB f16 (5.61 M params, r 8); doc-kind holdout fails (man-only adapter returns `{"options":[]}` on 150/150) | **no-go** |
| **Runtime** (`H-runtime-adapter` / `H-neg`) | e2e answerable **46.3 % vs 70.4 % (−24.1 pp)**, all 36.6 vs 53.5 (−16.9 pp); operation 57.4 vs 77.8, slots 48.1 vs 72.2, program 79.6 vs 83.3; false-ok 94.1 both (error branch never emitted); latency 1.01× (0.44× with state reuse: 13 tokens vs 38) | **no-go** |

Both are template overfits: the extraction adapter learns the options-only instruction and a
degenerate empty list; the runtime adapter fixes the two failure modes its templates carried
(simple 0/7 → 5/7, one refusal) and breaks 19 of the 31 the baseline got right — validating at
34.8 → 67.4 % on its own data and falling 70.4 → 46.3 % on authored requests. `H-neg`: the
permission-boundary negatives were never learned (0.0 % error branch for both models). Cost: 2B
training on a 16 GB M1 is memory-bound to ~1,024-token sequences (runtime adapter: 2 Metal OOMs,
23.3 s/step, 2 h 3 min for 280 steps; extraction: ~24 s/step, 2.6 h for 400 steps). **Nothing is
shipped**; the prompt + per-turn grammar incumbent stands. Revisit conditions, all measured:
(i) train on paraphrased intents with non-literal slot values — label-naming templates are the
failure mode; (ii) train at the deployment prompt width (the window mismatch cannot be removed on
this host); (iii) choose checkpoints by task eval, not validation loss; and a larger host for the
trainer window.
