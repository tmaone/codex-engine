# 2-R69 — Short-span lingual kinds: declared knob fields + P-knob-v2, block anchors for env/config, the short-anchor support rule (ling-gate-v1.2)

| Field | Value |
|---|---|
| **Item** | Task 2-R69 — close the produce-pilot gaps for the short-span kinds (`system_knob`, `env_var`, `config_path`) before the long produce runs: knobs — declared layer/volatility + P-knob-v2 + G-L6 guards; env/config — ENVIRONMENT / FILES block anchors and the missing `default`/`format`/`access`/`role` fields (else `n/a`); the support-floor rule for short anchors as a new rule version; re-pilot the same sample with 2B + 4B; verdict per kind |
| **Status** | complete — 100 items (60 system_knob, 20 env_var, 20 config_path, the 2-R68 item ids) × Qwen3.5-2B and Qwen3.5-4B; `ling-gate-v1.2`, prompts `P-knob-v2` / `P-env-v2` / `P-cfg-v2`, block anchors; **Verdict: `system_knob` is produce-ready at 4B (31/60, 51.7 % single attempt; 39/60, 65 % with one T=0.4 regeneration); `config_path` is produce-ready at 4B on records with a FILES-block anchor (11/20, 55 %; 5.2 h for the corpus); `env_var` is not — only the ENVIRONMENT-block subset (13/20) anchors, and on it 2B 7/13 vs 4B 4/13; the 7 prose/help-anchored env records score 0/7.** |
| **Basis** | 2-R68 (produce pilot: knobs 7/60, env 2/20, config 2/20 at 4B under `ling-gate-v1.1`; only-G-L2 failures dominate; timings), 2-R67 (gate v1 / v1.1, floors, prompts), 2-R44 (§4 the 0.80 floor was calibrated on 400-word documents), protocol 25 §2/§3.3 (layers L0–L7, volatility), protocol 26 §3.2 P1–P4 / §4 / §5 / §10, card store `data/cards` (12,877 cards), claims DB (kconfig / sysctl / nix T7 records), `data/programs` man pages |
| **Host** | macOS 27.3.1 arm64, Apple M1, 16 GB, llama.cpp 1.2.0 build 13368, `iogpu.wired_limit_mb = 13824`; one llama-server at a time; 2B port 8095 / 4B port 8096, `-ngl 99 -c 8192 -t 4 -np 1 --no-warmup`, `data/models/Qwen3.5-{2B,4B}-Q4_K_M.gguf` |
| **Code** | `probes/lingual/short_span_pilot.py` (`select` / `produce` / `report`), `probes/lingual/short_span_retry.py` (one regeneration), `lingual/gate.py` (v1.2), `lingual/anchors.py` (`field_block_anchor`, `field_para_anchor`, `env_or_cfg_anchor`), `probes/graph/roff.py` (`ManPage.block_tag`), `lingual/prompts/{system_knob,env_var,config_path}.v2.md` |
| **Data** | `docs/2-research/data/program-surface/LINGUAL-short-span.json`; sample `data/lingual/pilot/r69/sample.json`; candidates `data/lingual/pilot/r69/{2b,4b}/records.jsonl`, `run_log.jsonl`, `retry-greedy.json`, `retry-t04.json` (git-ignored) |

---

## 1. Verdict

**1. The same 100 records (60 knobs, 20 env, 20 config) pass 3×–7× more often with the fixed prompt, the block anchor and the v1.2 rule, at the same or slightly higher cost per record.**

| kind | 2B before (v1.1) | 2B after (v1.2) | 4B before (v1.1) | 4B after (v1.2) | 4B only-G-L2 | 4B pass if G-L2 waived |
|---|---:|---:|---:|---:|---:|---:|
| system_knob | 5/60 (8.3 %) | **18/60 (30.0 %)** | 7/60 (11.7 %) | **31/60 (51.7 %)** | 28 | 59/60 (98.3 %) |
| env_var | 1/20 (5.0 %) | **7/20 (35.0 %)** | 2/20 (10.0 %) | **5/20 (25.0 %)** | 9 | 14/20 (70.0 %) |
| config_path | 1/20 (5.0 %) | **3/20 (15.0 %)** | 2/20 (10.0 %) | **11/20 (55.0 %)** | 6 | 17/20 (85.0 %) |

Before = 2-R68 records, `P-*-v1` prompts, provenance-span anchors, `ling-gate-v1.1`. After = `P-*-v2` prompts, block anchors, fields with the `n/a` sentinel, `ling-gate-v1.2`. Same item ids, greedy, one attempt.

**2. The three changes each contribute; none alone got there.**

| counterfactual (4B) | system_knob | env_var | config_path |
|---|---:|---:|---:|
| before: v1 prompts, span anchors, v1.1 | 7/60 | 2/20 | 2/20 |
| rule only: v1.2 on the 2-R68 records | 23/60 (38.3 %) | 8/20 (40.0 %) | 9/20 (45.0 %) |
| prompt + anchor only: v2 prompts, block anchors, v1.1 | 15/60 (25.0 %) | 1/20 (5.0 %) | 0/20 (0.0 %) |
| **all three: v2 prompts, block anchors, v1.2** | **31/60 (51.7 %)** | **5/20 (25.0 %)** | **11/20 (55.0 %)** |

The new prompt + block anchor under the old rule is *worse* for env/config than the baseline (the v2 texts paraphrase the block and name the declared role/format; the v1.1 support and unconditional `default_stated`/`format` reject them). The rule is what admits an honest paraphrase of a 10–30-word block; the prompt is what stops the checklist echo.

**3. `system_knob` is produce-ready at 4B.**
31/60 single attempt, 28 of the 29 failures are G-L2-only, G-L4 and G-L6 are gone (0 at 4B; layer/volatility echo agreement 100 %), G-L3 1 record. The residual G-L2 failures are paraphrases one content word over the short-anchor tolerance ("It is a boolean type setting", "users say Y to enable or N to disable"). **One regeneration at T=0.4 on the G-L2-only failures flips 8/28 knobs → 39/60 (65.0 %) for knob; 11/43 records across the three kinds.** A regeneration at T=0 with another seed flips 0/43: the produce is greedy and a literal retry is identical, so a retry must raise the temperature.

**4. `config_path` is produce-ready at 4B, on records that have a FILES-block anchor (20/20 of this sample).**
11/20 (55 %), median support 0.833, G-L4 1 record, G-L5 2 (the same `sudo.conf` in gentoo and opensuse, identical text), G-L2 9. Corpus 5,943 × 3.15 s = **5.2 h** → ≈ 3.3k assets. A family-scope dedupe adds nothing here (the G-L5 pair also fails G-L2).

**5. `env_var` is not produce-ready as a corpus run.**
- 7/20 records have no ENVIRONMENT-block anchor: 3 are help-text spans, 4 are prose mentions the card store filed as `man-environment` (e.g. hd `HOME` from the sentence "or $HOME/.config/terminal-colors.d overrides the global setting"). **0/7 pass at 4B (1/7 at 2B).**
- On the 13 block-anchored records: **2B 7/13 (54 %), 4B 4/13 (31 %)**. 2B writes shorter texts closer to the block; the difference is 3 records (small N, not a model verdict).
- 4B failures: G-L2 9, G-L4 2 (`effect`, fixed for the "controlling" form in v1.2 but a few still phrase it otherwise), G-L5 4 (the same `EDITOR`/`NO_COLOR` in two families, identical text; family-scope dedupe → 9/20, 45 %).
- If env is produced at all: restrict the queue to records with an ENVIRONMENT block (≈ 65 % of the sample), model 2B (≈ 6.7k records × 2.14 s ≈ 4.0 h → ≈ 3.6k assets); otherwise defer until the card store's env classification stops promoting prose mentions.

**6. Recommended knobs produce run (4B, P-knob-v2, ling-gate-v1.2).**
Corpus 46,000 knobs (kconfig 17.6k, sysctl 1.3k, nix 28k), 5.11 s mean → **65 h for the greedy pass (46,000 records; expected pass 51.7 % ≈ 23.8k assets)**. Add the T=0.4 regeneration on the G-L2-only failures (≈ 48 % of records, 31 h) → **≈ 97 h (4.0 days), 65 % ≈ 29.9k assets**. Run in two stages: stage A the greedy pass, stage B the regeneration on the G-L2-only failures; the release takes the passing assets only, gate-report records `P-knob-v2` and `ling-gate-v1.2`. Declared `layer`/`volatility` per source (kconfig L0/static, sysctl L0/slow, nix L2/static; `n/a` where the class is not derivable — not the case in this sample).

---

## 2. What was built

### 2.1 Rule version `ling-gate-v1.2` (`lingual/gate.py`)

No threshold moved (0.80 mean, 0.6 drop, 0 invented, floors unchanged). v1 and v1.1 are byte-for-byte preserved (re-gating the 340 2-R68 records under v1 reproduces the stored pass/fail with 0 mismatches).

| change | rule | what |
|---|---|---|
| short-anchor leniency | G-L2 | anchor < 200 words: a sentence with ≥ 3 content tokens is scored `min(1.0, matched / (n_content − 1))` — **one unanchored content token forgiven** per sentence; sentences of 1–2 content tokens and the drop < 0.6 are unchanged. `metrics.mean_sentence_support_raw` keeps the unadjusted score |
| evidence vocabulary | G-L2 | for a span-anchored asset the support anchor is the anchor block **+ the record's declared field values** (`kind`, `type`, `knob_kind`, `values`, `format`, `role`, `access`, `default`, `layer`, `volatility`, `evidence_tier`) — the fields protocol 26 §4 hands the prompt; the anchor does not state the type, the record field does |
| env `default_stated` conditional | G-L4 | required only where the record's `default` or the anchor carries a default (the P4 rule `config_path` already had); the anchor test is **strict** — "default is X / defaults to X / default: X / if unset", not the adjective "default session type" |
| config `format` conditional | G-L4 | required only where `fields.format` or the anchor carries it (P4) |
| strict default test everywhere | G-L4 | knob and option `default` required only where the anchor states a default *value* |
| env effect stems | G-L4 | the effect aspect accepts the verb stems of `audit.ENV_EFFECT` (controlling, setting, specifying …) — the 4B text "controlling runtime debug support" is the claim `ENV_EFFECT` looks for |
| G-L6 literal guard | G-L6 | "default is not stated", "default: n/a", an article, a non-scalar field value (`[ ]`, `{ }`, a Kconfig block) is not a stated default; complex field defaults are not compared; a role/access conflict is not tested when the declared value has no vocabulary row (`runtime`) |
| P4 sentinels | G-L4 / G-L6 | a declared field equal to the `n/a` sentinel carries no value and does not make an aspect required |

`ling-gate-v1.2` is the rule version for the span-anchored kinds; document-anchored kinds keep v1 (v1.2 ≡ v1 there: anchors ≥ 200 words take no leniency and no evidence vocabulary).

### 2.2 Prompts v2 (`lingual/prompts/{system_knob,env_var,config_path}.v2.md`)

`P-knob-v2` (`P-knob-v1` kept), `P-env-v2`, `P-cfg-v2` — each records its change in the front matter. What changed: drop the aspect checklist from the prose request ("its layer, the default and how it is read"); say the structured fields are carried in the record and returned in the JSON, not restated as sentences; forbid "n/a" / "not stated" / "unknown" sentences; **a build instruction in a Kconfig anchor ("say Y here", "choose M here") is not a default**; env/config and knob keep asking for the one aspect the gate requires from the text (type word for env, what is read for config, meaning/type-units for knob) and the target word count.

### 2.3 Anchors and fields (`lingual/anchors.py`, `probes/graph/roff.py`)

* `field_block_anchor(rec, snap, kind)` — the man page's **ENVIRONMENT / FILES block**: the roff block table (`ManPage.blocks`) is matched on the block tag (`ENVIRONMENT` for env vars, `FILES` / `CONFIGURATION FILES` for config paths; `$FOO` and `{prefix}/x` normalised, comma lists split), the quote = page NAME line + tag + the whole paragraph, the span is the exact `[tag_start, body_end]`. A second pass takes the whole block that contains the record's provenance span when no tag matches (prose mentions: homectl `XDG_SESSION_TYPE`, ntfs-3g `MFT`, scriptlive `SHELL`). `ManPage.block_tag()` renders `.It` / `.IP` / `.TP` tags with the same renderer as `option_blocks` (the `render()` of an `.It` line is empty, which is why the first cut found only `.TP` pages). Roff residue (`\:`, `\*(Aq`, groff macro garbage in NAME) is cleaned.
* `field_para_anchor(rec, snap)` — when no block matches: the provenance span extended to its sentence end (man only). `env_or_cfg_anchor` = block → sentence-completed span → the 2-R44 span.
* env/config fields are filled from the parsed card record; absent values are the `n/a` sentinel (`default` 0/20, `values` 0/20, `related_option` 5/20 for env; `format` 6/20, `role` 20/20, `access` 20/20 for config).
* knobs: `layer` / `volatility` declared from the T7 class (kconfig L0/static, sysctl L0/slow, nix L2/static — 60/60), `type` 45/60, `default` kept only as a scalar (18/60; a Kconfig block or `{ }` becomes `n/a`), `evidence_tier` T7.

| kind | anchor method (n) | anchor words p10 / median / p90 | 2-R68 median |
|---|---|---:|---:|
| system_knob | T7 record 60 | 13 / 35 / 107 | 35 |
| env_var | man block 13, sentence-completed span 4, help span 3 | 9 / 22 / 150 | 17 |
| config_path | man block 20 | 6 / 14 / 33 | 10 |

The medians are still short — a man ENVIRONMENT/FILES entry *is* one line — but the fragment now starts at the NAME line / tag and ends at the paragraph end instead of mid-sentence.

---

## 3. Measurements

### 3.1 Pass rate and failures (`ling-gate-v1.2`, records with ≥ 1 failure of the rule)

| model | kind | n | pass | G-L1 | G-L2 | G-L3 | G-L4 | G-L5 | G-L6 | only G-L2 | pass if G-L2 waived |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2B | system_knob | 60 | 18 (30.0 %) | 2 | 39 | 0 | 5 | 0 | 1 | 35 | 53 |
| 2B | env_var | 20 | 7 (35.0 %) | 0 | 10 | 0 | 0 | 4 | 1 | 8 | 15 |
| 2B | config_path | 20 | 3 (15.0 %) | 3 | 15 | 0 | 0 | 0 | 3 | 11 | 14 |
| 4B | system_knob | 60 | 31 (51.7 %) | 0 | 29 | 1 | 0 | 0 | 0 | 28 | 59 |
| 4B | env_var | 20 | 5 (25.0 %) | 0 | 9 | 0 | 2 | 4 | 0 | 9 | 14 |
| 4B | config_path | 20 | 11 (55.0 %) | 0 | 9 | 0 | 1 | 2 | 0 | 6 | 17 |

Missing aspects (v1.2): 2B knob `meaning` 5, `default` 1; 4B env `effect` 2; 4B config `what_read` 1. G-L6 (2B): knob `default` 1, env `default` 1, config `role` 2 + `default` 2. G-L5 at 4B: env 4 records (2 pairs: `NO_COLOR` arch/debian, `EDITOR` gentoo/opensuse — the same program in two families, identical text), config 2 (the `sudo.conf` pair); 2B env 4. These are family-scope duplicates, not text defects.

Pass by anchor method (v1.2): env 4B block 4/13, para 0/4, span 1/3; env 2B block 7/13, para 0/4, span 0/3. Config and knob: block / T7 record only.

### 3.2 Timing and extrapolated cost (mean s/record, same host and server flags as 2-R68)

| model | kind | mean s | median s | p90 s | tok in / out | tok/s | hours (corpus) | 2-R68 mean s |
|---|---|---:|---:|---:|---|---:|---:|---:|
| 2B | system_knob | 1.90 | 1.84 | 2.26 | 363 / 42 | 35.3 | 24.3 | 1.81 |
| 2B | env_var | 2.14 | 2.12 | 2.56 | 307 / 53 | 35.7 | 6.1 | 1.74 |
| 2B | config_path | 2.10 | 1.93 | 2.87 | 267 / 55 | 35.7 | 3.5 | 1.82 |
| 4B | system_knob | 5.11 | 4.99 | 5.85 | 363 / 60 | 18.5 | 65.3 | 4.69 |
| 4B | env_var | 3.87 | 3.72 | 4.72 | 307 / 42 | 18.3 | 11.1 | 3.41 |
| 4B | config_path | 3.15 | 3.14 | 3.84 | 267 / 31 | 17.9 | 5.2 | 2.93 |

Wall clock: 2B 199.6 s for 100 records, 4B 446.9 s for 100. +9 % on 4B knobs = the v2 prompt (longer system block) and the block anchors (a NAME line).

### 3.3 Counterfactuals

* **one regeneration (2-R44 loop), 4B**: the 43 G-L2-only failures of the three kinds re-run with the same prompt at **T=0.4, top_k 40, seed 43** flip **11** (knob 8, env 3, config 0) → knob **39/60 (65.0 %)**, env 8/20 (40.0 %), config 11/20. At **T=0, seed 43**: **0/43** — greedy output is seed-independent, so a literal retry is wasted.
* **family-scope dedupe**: env 4B 5 + 4 (only-G-L5 pairs) = 9/20 (45.0 %); 2B 7 + 2 = 9/20 (45.0 %). Config unchanged (the pair fails G-L2 too).
* **block-anchor subset**: env 2B 7/13 (53.8 %), 4B 4/13 (30.8 %).

---

## 4. What a produce run needs

1. **system_knob (4B, P-knob-v2, ling-gate-v1.2)** — ready. 46,000 records, 65 h greedy (≈ 23.8k assets), + 31 h T=0.4 regeneration on the G-L2-only failures (≈ 29.9k, 65 %). Queue: T7 records with a description of ≥ 4 words (as the sample); `layer`/`volatility` from the T7 class table; `default` only when scalar (a Kconfig block → `n/a`).
2. **config_path (4B, P-cfg-v2, ling-gate-v1.2)** — ready on FILES-block records: 5,943 records, 5.2 h (≈ 3.3k assets). Queue only records whose anchor came from `field_block_anchor` (`anchor.method = block`). A family-scope peer index for G-L5 is optional.
3. **env_var** — not ready as a corpus run. Queue only records with an ENVIRONMENT block (13/20 of the sample); produce at 2B if at all (≈ 4.0 h for the subset); defer the rest until the card store's env classification stops promoting prose mentions to `man-environment`.
4. **Release**: passing assets only, `gate_version = ling-gate-v1.2`, `prompt_versions = {system_knob: P-knob-v2, env_var: P-env-v2, config_path: P-cfg-v2}`, a `kind → variant` map (`span-anchored → ling-gate-v1.2`, `document → ling-gate-v1`).

---

## 5. Open items

* `env_var`'s card-store evidence: 4 of 20 sample records are prose mentions classified `man-environment`, 3 are help-text spans; the env queue needs an evidence filter (block only) before any env produce.
* 2B beats 4B on the 13 block-anchored env records (7 vs 4) — too few to choose a model; a 40-record block-anchored env re-pilot would settle it.
* G-L5 across families: identical text for the same program in two families (`EDITOR` gentoo/opensuse, `NO_COLOR` arch/debian, `sudo.conf` pair). Either scope the peer index per family in the release or accept the cross-family dedupe (the release keeps the first).
* The strict `anchor_states_default` test is a v1.2-only requirement rule; the G-L6 "default X stated but the anchor states none" test still uses the loose form (conservative).
* `option.description` was not re-piloted: v1.2 moves it too (leniency, evidence vocabulary, strict default) — the 2-R68 4B option records go 12 → 16/40 under v1.2, still not worth producing.
* One attempt + one regeneration measured; no third attempt, no per-family prompts.

---

## 6. Artifacts

* `lingual/gate.py` — `ling-gate-v1.2` (leniency, evidence vocabulary, conditional default/format, effect stems, G-L6 guards, P4 sentinels); v1 / v1.1 unchanged.
* `lingual/anchors.py` — `field_block_anchor`, `field_para_anchor`, `env_or_cfg_anchor`; `probes/graph/roff.py` — `ManPage.block_tag`.
* `lingual/prompts/system_knob.v2.md`, `env_var.v2.md`, `config_path.v2.md` — `P-knob-v2`, `P-env-v2`, `P-cfg-v2` (v1 files kept).
* `probes/lingual/short_span_pilot.py` — select / produce / report; `probes/lingual/short_span_retry.py` — one regeneration.
* `docs/2-research/data/program-surface/LINGUAL-short-span.json` — every number, counterfactual, failure example, rule-change list, verdict.
* `data/lingual/pilot/r69/` (git-ignored) — sample (100 items), `{2b,4b}/records.jsonl`, run logs, `retry-greedy.json`, `retry-t04.json`.
