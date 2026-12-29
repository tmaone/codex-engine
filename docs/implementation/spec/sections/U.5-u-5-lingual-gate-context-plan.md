### U.5 Lingual gate, context plan, produce

`2-R67` calibrated the gate and split `ling-gate-v1` (document-anchored) from v1.1 (span-anchored:
stemmed scorer below 200 words, one leading adverb). `2-R69` set v1.2 for spans: short-anchor
leniency (`min(1.0, matched/(n_content − 1))` for ≥ 3 content tokens), the evidence vocabulary,
P4 aspects where the anchor carries them, G-L6 tightened; prompts v2 for knob/env/cfg; block anchors
for env/config. Re-pilot: system_knob 4B 31/60 (51.7 %), config_path 11/20 (55 %), env_var 5/20
(25 %, 0/7 without an ENVIRONMENT block).

`2-R68` pilot (170 records, v1.1): 2B 14/170 (8.2 %), 4B 32/170 (18.8 %), ultra 1/10; cards 4B
9/30 → 18/30 (60.0 %) after a sentence-boundary cut, ultra 3/3 after cut (nothing ultra buys); the
option texts not worth producing. `2-R70`: the ultra card driver at 106.4 s/card, 3,539 eligible
cards ≈ 104.6 h, 9/10 pass with one extractive fallback and one above-cap cut; raising the context
16,384 → 32,768 buys nothing.

`2-R71` added the design (protocol 26 §16): §4b `ctxplan-v1` for 17 kinds (main block plus named
additional blocks with roles, feed, budget, rule), §4c mappable-field inventory, §4d textual
sectioning with on-demand auxiliaries, `lingual/context.py`, prompts v3, and the verification suite
`LINGUAL-cases-v2` (599 cases, 420 dev / 179 holdout). Holdout pilot old vs plan: env_var 4B
36.7 → 53.3 %, option 2B 17.9 → 32.1 % (adopt plan); config 4B 60 → 26.7 %, knob 51.7 → 48.3 %
(keep main-only); card ultra 15/20 → 13/20 (keep the flat 12,000-character window).
