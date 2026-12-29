# 2-R68 — Lingual produce pilot: P-*-v1 prompts on a stratified sample with 2B, 4B and ultra; the produce plan

| Field | Value |
|---|---|
| **Item** | Task 2-R68 — the lingual produce pilot with the calibrated gate: extend the produce path to the P-*-v1 prompt family + `lingual/gate.py` (v1 / v1.1), run a stratified sample through Qwen3.5-2B and Qwen3.5-4B (plus 10 ultra records for the ceiling), record pass rates per kind × model, failures by rule, words, support, invented, timing and extrapolated full-produce costs; give the per-kind verdict and produce plan |
| **Status** | complete — 170-record stratified sample × 2 local models + 10 ultra records; gate + timing measured; pilot release `2026-12-26.2` written (32 passing 4B assets); **Verdict: 4B is the produce model for `card.description` (30 % raw, 60 % after the protocol's sentence-boundary cut of above-cap texts; 3/3 ultra ceiling), and for the short-span kinds the binding blocker is the gate's 0.80 support floor on 1–3-sentence texts plus the prompts' aspect-checklist echo, not the model tier (ultra fails the same way). Produce plan: cards (4B + cut) first, knobs after the P-knob/G-L6 fixes and a re-pilot, env/config only after the anchor extractor is fixed; `option.description` is not worth producing at 2B — 15 % at 173 h — nor at 4B (30 %, 387 h) in the current shape.** |
| **Basis** | 2-R67 (`lingual/gate.py`, `lingual/anchors.py`, `lingual/store.py`, `lingual/floors.json`, `lingual/prompts/*.md`, calibration: pilot 12.7 %/17.3 %, ultra53 33/53, extractive 20.9 %), 2-R44 (vendor loop, option texts not worth it at 2B, 9.77 s/option, 226.9 s/card), 2-R42 (ultra recipe, 115 s/card, 53/53), protocol 25 §2/§3.3 (layers, volatility), protocol 26 §2–§5, card store `data/cards` (12,877 cards, 152,036 options, 5,121 env, 3,250 config; 3,539 cards with `available_words ≥ 400`), claims DB (kconfig 14,409 / sysctl 828 / nix 28,262 descriptions) |
| **Host** | macOS 27.3.1 arm64, Apple M1, 16 GB, llama.cpp 1.2.0 build 13368, `iogpu.wired_limit_mb = 13824`; one llama-server at a time, stopped after each model; Qwen3.5-2B/4B `-ngl 99 -c 8192 -t 4 -np 1 --no-warmup`, ultra `eval/ultra/start_ultra_recipe.sh 8092` |
| **Code** | `probes/lingual/produce_pilot.py` (`select` / `produce` / `report` / `release`) |
| **Data** | `docs/2-research/data/program-surface/LINGUAL-produce-pilot.json`; candidates `data/lingual/pilot/{sample.json,2b/,4b/,ultra/}`; release `data/lingual/releases/2026-12-26.2/` (git-ignored), `index.sqlite` rebuilt, `current` unchanged (2026-12-25.1) |

---

## 1. Verdict

**1. The pilot works end to end, and the yield is low on both local models: 2B 14/170 (8.2 %), 4B 32/170 (18.8 %) under `ling-gate-v1.1`.** The produce path is `probes/lingual/produce_pilot.py`: it builds each prompt from the `lingual/prompts/<kind>.md` System block + User template (filled anchor + structured fields), calls llama-server with a JSON schema of the prompt's reply shape (greedy, one attempt), parses `{text, claims}`, gates with `lingual/gate.py` under both rule versions and writes the protocol 26 §2 asset. The sample is 30 `card.description` (eligible cards, 9 families), 40 `option.description` (28 man / 12 help anchors), 20 `env_var`, 20 `config_path`, 60 `system_knob` (kconfig 25 / sysctl 15 / nix 20, layer/volatility declared per protocol 25), plus 10 of those re-run on the ultra tier.

| kind | 2B v1 / v1.1 | 4B v1 / v1.1 | ultra (n) v1.1 | words med 2B / 4B | support med 2B / 4B | invented 2B / 4B |
|---|---|---|---|---|---|---|
| card.description | 1 (3.3 %) / 1 | 9 (30.0 %) / 9 | 0/3 (3 above cap → 3/3 after cut) | 374 / 746 | 0.672 / 0.882 | 1 / 0 |
| option.description | 4 (10.0 %) / 6 (15.0 %) | 11 (27.5 %) / 12 (30.0 %) | 0/3 | 8 / 8 | 0.750 / 0.833 | 0 / 0 |
| env_var | 0 / 1 (5.0 %) | 2 (10.0 %) / 2 | 0/1 | 26 / 22 | 0.000 / 0.800 | 2 / 1 |
| config_path | 0 / 1 (5.0 %) | 2 (10.0 %) / 2 | 1/1 | 13 / 16 | 0.000 / 0.000 | 0 / 0 |
| system_knob | 1 (1.7 %) / 5 (8.3 %) | 7 (11.7 %) / 7 | 0/2 | 14 / 23 | 0.000 / 0.000 | 6 / 3 |
| **all** | **6 (3.5 %) / 14 (8.2 %)** | **31 (18.2 %) / 32 (18.8 %)** | **1/10** | | | |

**2. For `card.description`, 4B is the produce model; the failures are the 1,000-word cap and `n_predict`, not truth.**
4B: 9/30 pass with support median 0.882 and 0 invented; 9/30 are above the cap (1,129–1,470 words, support
0.876–0.979), 5/30 ran to `n_predict` 2,400 and were truncated (empty JSON), 4/30 below the 400 floor, 3/30
G-L2 only. **Cutting the above-cap texts at a sentence boundary (protocol 26 §3.1) recovers all 9 → 18/30
(60.0 %)**; the 3 frozen ultra cards are also all above cap (1,063–1,101 words, support 0.904–0.938) → **3/3
after the cut**, so ultra buys nothing on cards that 4B + cut does not already get. 2B is not adequate: 29/30
fail G-L2 (median 0.672), 10/30 truncate at `n_predict`, 7/30 under the floor.

**3. On the short-span kinds the support floor is the binding constraint for every tier, including ultra.**
4B `option.description` 12/40, `config_path` 2/20, `system_knob` 7/60; only-G-L2 records 8 / 13 / 31. Waive
G-L2 and 4B rises to **20/40 options, 15/20 configs, 38/60 knobs, 4/20 env** — the aspect layer (G-L4)
mostly passes on knobs (1 missing), config (3) and env (14, mostly `default_stated`/`effect`); the ultra
option records also fail only G-L2 (3/3, support 0.667–0.727). A two-sentence condensation of a 10–20-word
anchor loses 0.80 the moment one content word is not in the anchor: the 0.80 support floor is calibrated on
400-word documents (2-R44 §4), and `ling-gate-v1.1`'s stemmed support for anchors < 200 words does not
change that (it is a lexical, not a length, effect).

**4. The prompt's aspect checklist is echoed as prose, and that is what fails G-L2 and G-L6.**
`P-knob-v1` / `P-env-v1` / `P-cfg-v1` say "saying what the knob is for, its type or units, its layer, the
default and how it is read" and pass `layer/volatility` as fields; both models write the checklist back as
sentences ("Type is bool. Layer is L0. Volatility is static. Default is Y. Read via kconfig."), which adds
un-anchored content tokens (G-L2 52/60 knobs on 4B) and asserts defaults the anchor never states ("Default
is Y" for a kconfig `bool` → 19 G-L6 records on 4B knobs). The structured fields themselves are fine: the
layer/volatility echo in the reply matched the declared protocol 25 mapping on 100 % of knob records
(2B, 4B, ultra). 2B additionally writes "default: n/a", "format: n/a" and "no precedence or interaction"
sentences that trip G-L6 (`default 'n/a'`) and G-L3.

**5. The option texts are not worth producing.** 2B 6/40 (15.0 %, 174 h for 305k options), 4B 12/40 (30.0 %,
387 h) — the 2-R44 §4 finding stands and extends to 4B. 4B's claims are good (95 % of claim quotes occur in
the anchor, 97.5 % of claim sentences in the text, vs 2B 95 % / 42.5 %), so the text is anchored, but the
gate rejects it on G-L2 (19/40) and G-L4 value_kind (12/40): the nullary/valued value-kind aspect needs the
prompt to say "state the kind when it takes a value" more explicitly and the gate's VALUE_KIND regex to
accept "directory" style nouns the prompt already produces.

**6. env/config are not producible from the current card-store anchors.** Their provenance spans are 1-line
fragments (median 17 / 10 words; e.g. "$XDG_SESSION_TYPE). This is read by the display manage…",
"/var/run/utmp user accounting database…"), the env records carry `default` on 2.9 % and config records
`format` on 6.1 % (2-R67 §6.6), so G-L4 fails on aspects the anchor cannot supply (env `default_stated` 8/20,
`effect` 7/20 on 4B; config `format` 3/20) on top of G-L2. Fix the extractor (ENVIRONMENT / FILES block as
the anchor, not the provenance line) and the card-store fields before producing.

**7. The pilot release `2026-12-26.2` holds the 32 passing 4B assets (cards 9, options 12, env 2, config 2,
knobs 7) under `ling-gate-v1.1`; `current` stays `2026-12-25.1`.** The 2B candidates and the rejected 4B
assets stay in `data/lingual/pilot/<model>/records.jsonl` as evidence, not in the store.

---

## 2. What was built

### 2.1 `probes/lingual/produce_pilot.py`

| subcommand | what it does |
|---|---|
| `select` | stratified sample (seed 20261227): 30 cards with `available_words ≥ 400` and a ≥ 400-word 12k document window (round-robin over the 9 families), 40 options with a man (28) / help (12) anchor span ≥ 40 chars, 20 env + 20 config records whose provenance span yields a non-empty anchor, 60 knobs from the claims DB (kconfig-db 25, sysctl-db 15, nix 20, descriptions ≥ 4 words; anchor = description + `type:`/`default:`/`summary:` lines). Knob `fields.layer`/`fields.volatility` per protocol 25 §2/§3.3: kconfig `L0/static` (compile-time built-in), sysctl `L0/slow` (kernel default; sysctl overrides are the protocol's `slow` example), nix `L2/static` (NixOS module output); `evidence_tier = T7`. 10 items are flagged `ultra` (3 cards, 3 options, 1 env, 1 cfg, 2 knobs). |
| `produce` | for each item: System + User template read from `lingual/prompts/<kind>.md` (front-matter `prompt_id` recorded), placeholders filled (`{anchor}`, structured fields, `{target}/{min}/{max}`, card `{document}`), ChatML chat with the Qwen3.5 no-think prefix (2B/4B: `<think>\n\n</think>`, the 2-R30/2-R36 convention) or the ultra prefix; `json_schema` = the prompt's reply shape (`{text}` card, `{text, claims[]}` option, `{text, default?, precedence?}` env, `{text, format?}` config, `{text, layer, volatility}` knob); greedy (`temperature 0, top_k 1, seed 42`), one attempt, `n_predict` 2400 / 520 / 300 / 300 / 340; parses the JSON, gates v1 + v1.1, appends the §2 asset + pilot timing to `data/lingual/pilot/<model>/records.jsonl` (resumable). |
| `report` | per model × kind: pass v1/v1.1, below_floor/rejected, failure records and lines per rule, missing aspects, words, support, invented, claims checks, layer/volatility echo, timing (mean/median/p90, tokens, tok/s), extrapolation on the corpus counts, failure examples, only-G-L2 / waive-G-L2 counts, G-L6 types; plus the sentence-boundary-cut counterfactual and the release summary → `LINGUAL-produce-pilot.json`. |
| `release` | builds `data/lingual/releases/<id>` (default 2026-12-26.2) from the passing assets of the chosen model per kind (default 4B for all five), re-gated with peers under `ling-gate-v1.1`, `update_current=False`. |

Gate/variant choice: `ling-gate-v1.1` is the release rule version — for `card.description` the anchor is a
document window > 200 words so v1.1 is identical to v1 by construction (both measured; no difference on any
model); for the short-span kinds it is the 2-R67 recommended stemmed-support variant.

### 2.2 Sample (what the anchors are)

| kind | n | anchor | anchor words p10 / median / p90 | families / sources |
|---|---:|---|---|---|
| card.description | 30 | 12k document window (`doc_window_text`) | 614 / 1,536 / 1,719 | 9 families, 3–4 each |
| option.description | 40 | option span, man 28 / help 12 | 10 / 21 / 53 | 9 families, 4–6 each |
| env_var | 20 | provenance span (man 17 / help 3) | 9 / 17 / 137 | 9 families |
| config_path | 20 | provenance span (man 20) | 5 / 10 / 31 | 9 families |
| system_knob | 60 | T7 record (description + type/default/summary) | 13 / 35 / 107 | kconfig 25, sysctl 15, nix 20 |

---

## 3. Measurements

### 3.1 Failures by rule (records with ≥ 1 failure of the rule, `ling-gate-v1.1`)

| model | kind | n | pass | G-L1 | G-L2 | G-L3 | G-L4 | G-L5 | G-L6 | G-L7 | only G-L2 | pass if G-L2 waived |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2B | card.description | 30 | 1 | 17 | 29 | 1 | 13 | 0 | 0 | 0 | 11 | 12 |
| 2B | option.description | 40 | 6 | 5 | 26 | 0 | 14 | 2 | 2 | 0 | 14 | 20 |
| 2B | env_var | 20 | 1 | 0 | 20 | 2 | 6 | 4 | 2 | 0 | 7 | 8 |
| 2B | config_path | 20 | 1 | 1 | 19 | 0 | 2 | 0 | 0 | 0 | 17 | 18 |
| 2B | system_knob | 60 | 5 | 6 | 55 | 6 | 26 | 0 | 1 | 0 | 25 | 30 |
| 4B | card.description | 30 | 9 | 18 | 10 | 0 | 6 | 2 | 0 | 0 | 3 | 12 |
| 4B | option.description | 40 | 12 | 6 | 19 | 0 | 16 | 0 | 2 | 0 | 8 | 20 |
| 4B | env_var | 20 | 2 | 0 | 10 | 1 | 14 | 4 | 0 | 0 | 2 | 4 |
| 4B | config_path | 20 | 2 | 0 | 16 | 0 | 3 | 0 | 2 | 0 | 13 | 15 |
| 4B | system_knob | 60 | 7 | 0 | 52 | 3 | 1 | 0 | 19 | 0 | 31 | 38 |
| ultra | card.description | 3 | 0 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| ultra | option.description | 3 | 0 | 0 | 3 | 0 | 1 | 0 | 0 | 0 | 2 | 2 |
| ultra | system_knob | 2 | 0 | 0 | 2 | 1 | 0 | 0 | 0 | 0 | 1 | 1 |

4B card breakdown (v1.1): 9 pass, 9 above the 1,000-word cap (cut → pass), 5 truncated at `n_predict`
(empty text), 4 below the 400-word floor, 3 G-L2-only. 2B card: 1 pass, 10 truncated, 7 below floor,
11 G-L2-only, 1 G-L2+G-L3.

Missing aspects (4B): card `caveats` 6, `purpose` 5, `named_options` 5, `inputs_outputs` 5 (all on the
empty/truncated ones); option `value_kind` 12, `interaction` 3, `default` 2, `action_verb` 1; env
`default_stated` 8, `effect` 7, `type_stated` 3; config `format` 3, `what_read` 1; knob `meaning` 1.
G-L6 on 4B knobs (19): 5 are `Default is not stated` mis-read as default `'not'` (gate regex), 10 are
multi-token/nested field defaults (`'[ ]'`, `'{ }'`, `'an'`, `'empty'`) echoed by the model, 4 are an
inferred kconfig default `'Y'`. G-L5 on 4B cards (2): gentoo and opensuse `sudoedit` descriptions are
j=0.949 near-identical (same program, same man page) — correct by the rule, arguably a family-scope issue.

### 3.2 Timing and extrapolated full-produce cost

Corpus counts: cards 3,539 eligible (`available_words ≥ 400`, measured on the 12,877-card store); options
305,000 (106k baseline + 199k dev, task brief; current store 152,036); env 10,286; config 5,943; knobs
46,000. Hours = corpus × mean s/record.

| model | kind | mean s | median s | p90 s | tok in / out | tok/s | hours (mean) |
|---|---|---:|---:|---:|---|---:|---:|
| 2B | card.description | 37.34 | 25.44 | 72.68 | 2,361 / 1,183 | 36.0 | 36.7 |
| 2B | option.description | 2.05 | 1.96 | 2.89 | 267 / 55 | 37.0 | 173.7 |
| 2B | env_var | 1.74 | 1.69 | 2.04 | 205 / 45 | 35.7 | 5.0 |
| 2B | config_path | 1.82 | 1.50 | 1.93 | 191 / 49 | 35.3 | 3.0 |
| 2B | system_knob | 1.81 | 1.85 | 2.15 | 280 / 42 | 34.2 | 23.1 |
| 4B | card.description | 85.14 | 83.78 | 147.38 | 2,361 / 1,327 | 18.0 | 83.7 |
| 4B | option.description | 4.57 | 4.37 | 6.81 | 267 / 60 | 18.6 | 387.2 |
| 4B | env_var | 3.41 | 3.44 | 4.02 | 205 / 41 | 18.1 | 9.7 |
| 4B | config_path | 2.93 | 2.96 | 3.53 | 191 / 33 | 17.9 | 4.8 |
| 4B | system_knob | 4.69 | 4.65 | 5.46 | 280 / 59 | 18.4 | 59.9 |
| ultra | card.description | 105.46 | 105.86 | 105.98 | 2,731 / 1,434 | 16.3 | 103.7 |
| ultra | option / env / cfg / knob | 6.68 / 4.55 / 4.15 / 5.28 | | | 220–261 / 46–84 | 16–17 | 566 / 13 / 6.9 / 67.5 |

Wall clock: 2B 1,377.7 s for 170 records (23 min), 4B 3,147.3 s (52 min), ultra 355.9 s for 10. 4B cards
are 85 s mean because ~35 % of the outputs are 1,100–1,470 words (above cap); a prompt target of 600–700
words or an early-stop at the cap would cut 25–35 % of that.

### 3.3 Claims, fields, counterfactuals

* **claims** (options): 2B 40/40 records carry 1 claim, 95.0 % of quotes occur in the anchor, 42.5 % of claim
  sentences occur in the final text (the model quotes the anchor sentence, not its own text); 4B 95.0 % /
  97.5 %; ultra 3/3, 100 % / 100 %. The claim block is anchored; 2B's `sentence` field is not the sentence it
  wrote.
* **structured fields**: 100 % echo agreement on knob `layer`/`volatility` (all models return the declared
  value); env `default`/`precedence` and config `format` were returned only where the record/anchor has them
  (`default` mostly absent in the card store → G-L4 `default_stated`).
* **counterfactual — card sentence-boundary cut**: 4B 9/30 → **18/30 (60.0 %)**; ultra 0/3 → **3/3**; 2B 1/30
  unchanged (2B's failures are support/truncation, not length).
* **counterfactual — G-L2 waived** (`v1.1`): 4B options 20/40, config 15/20, knobs 38/60, env 4/20, cards
  12/30; 2B options 20/40, config 18/20, knobs 30/60. Shows the ceiling once the support metric is fixed.

---

## 4. What the produce needs to change (before a full run)

1. **Card prompt target.** Pass `target = min(band_target, 800)` (or add "stop before 1,000 words") and keep
   the deterministic sentence-boundary cut in the produce for any text above 1,000 words (protocol 26 §3.1).
   4B: 30 % → 60 % on the sample; ultra 3/3 after cut. `n_predict` 2,400 is enough for ≤ 1,000 words but 4B
   hit it on 5/30 cards (1,600+ words) — cut the target to stop that waste.
2. **P-knob-v1 / P-env-v1 / P-cfg-v1 wording.** Remove "its layer … how it is read" from the prose request;
   add "the structured fields (layer, volatility, type, default, format) are carried separately and returned
   in the JSON — do not restate them in the text, and do not write 'n/a' or 'not stated' sentences". The
   models echo the checklist ("Type is bool. Layer is L0. … Default is Y.") → G-L2 52/60 and G-L6 19/60.
3. **Gate G-L6 default handler.** `Default is not stated` is parsed as default `'not'` (5 knobs); skip
   negation/empty words (`not`, `none`, `n/a`, `unset`, `unknown`, `no`) and multi-token/nested field values
   before comparing a stated default (10 knobs).
4. **Support floor for span-anchored kinds.** 0.80 is a document threshold; on 1–2-sentence outputs one
   unsupported content word costs 0.80. Re-calibrate a per-kind support floor (± 0.65–0.70 for anchors
   < 60 words) or count only content-token coverage of the anchor — the pilot shows the effect is identical
   at 2B, 4B and ultra, so it is the metric, not the model.
5. **env/config anchors and fields.** Anchor = ENVIRONMENT / FILES block, not the provenance line (median
   17 / 10 words); populate `default` (env, 2.9 %) and `format` (config, 6.1 %) from the block. Until then
   these kinds cannot pass G-L4.
6. **Options.** Prompt must state the value kind explicitly for valued options and accept the nouns the
   audit regex accepts ("directory", "bytes"…) — 12/40 G-L4 `value_kind` on 4B; and do not produce at 2B.

---

## 5. Produce plan (sequence and hours)

| order | kind | model | gate | corpus | hours | pre-condition |
|---:|---|---|---|---|---:|---|
| 1 | card.description | 4B | v1 (v1.1 identical on documents) | 3,539 | 84 (≈ 55–60 with target ≤ 800) | sentence-boundary cut in the produce; target lowered; re-pilot 10 cards |
| 2 | system_knob | 4B | v1.1 | 46,000 | 60 | P-knob wording fix + G-L6 handler fix + support-floor decision; re-pilot 60 knobs (~5 min) — expect 50–63 % (waive-G-L2 ceiling) |
| 3 | env_var + config_path | 4B | v1.1 | 10,286 + 5,943 | 10 + 5 | anchor extractor (ENVIRONMENT/FILES block) + `default`/`format` fields; re-pilot |
| 4 | option.description | — | — | 305,000 | 387 (4B) / 174 (2B) | **do not produce**: 30 % (4B) / 15 % (2B) yield, no measured behaviour lift (2-R44 §4) |
| — | card.description ceiling | ultra | v1 | 3,539 | 104 | optional; no gain over 4B + cut (3/3 after cut) |

Total for steps 1–3 on the 4B at the measured means: **~159 h** (~6.6 days at 24 h; ~40 h with the card
target cut and no knob prompt fix retries), plus a 1–2 h re-pilot per step after the prompt/gate fixes.
The release after each step is built with the passing assets only; the `kind → rule variant` map is the
2-R67 open item (v1.1 works for both here because v1.1 ≡ v1 on document anchors).

---

## 6. Open items

* The sample's env/config anchors are weak by construction (they are the card store's provenance lines); a
  re-pilot after the block extractor is the next evidence, not a bigger N.
* G-L5 across families flags the same program in two families (gentoo/opensuse `sudoedit`, j = 0.949): either
  scope the peer index per family or accept it as intended dedup (the release kept the first).
* 2B's `claims.sentence` is not the sentence it writes (42.5 %) — claims are usable as quote evidence only if
  the produce takes `sentence` from the text or the gate ignores it.
* `option.value_description`, `card.synopsis/usage/outcome`, `example`, `lexicon_term` were not piloted.
* One attempt per record here; the 2-R44 loop's one regeneration is not measured on 2B/4B for these prompts
  (it would add ~30–40 % time and lift the G-L4/G-L6 failures, not the G-L2 length/support ones).

## 7. Artifacts

* `probes/lingual/produce_pilot.py` — select / produce / report / release; `LINGUAL-produce-pilot.json` — all
  numbers and examples above.
* `data/lingual/pilot/sample.json`, `data/lingual/pilot/{2b,4b,ultra}/records.jsonl` + `run_log.jsonl`
  (git-ignored) — 170 + 170 + 10 protocol §2 candidate assets with pilot timing.
* `data/lingual/releases/2026-12-26.2/` — 32 passing 4B assets (cards 9, options 12, env 2, config 2, knobs
  7), `ling-gate-v1.1`, `manifest_sha256 6c820f3d…`, supersedes `2026-12-26.1`; `index.sqlite` rebuilt;
  `current` = `2026-12-25.1`.
