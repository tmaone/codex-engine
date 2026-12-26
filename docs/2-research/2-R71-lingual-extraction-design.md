# 2-R71 — The lingual extraction design pass: context plan (§4b), mappable-field inventory (§4c), textual sectioning and on-demand auxiliaries (§4d), verification suite v2, old-vs-new feed pilot

| Field | Value |
|---|---|
| **Item** | Task 2-R71 — design the extraction before the ultra marathon: protocol 26 amendment §4b (context plan per kind, 17 kinds) / §4c (mappable-field inventory per subject class) / §4d (textual sectioning, on-demand auxiliaries); the expanded stratified verification suite (generator + holdout); the context plan implemented in the produce path (P-*-v3 + context builder, plan id + segments recorded in the asset); an old-feed vs new-feed pilot on the holdout (cards on ultra, option/env/config/knob on 2B/4B); sign-off for the ultra card marathon |
| **Status** | complete — protocol 26 §16 written; `lingual/context.py` (ctxplan-v1, 17 plans, 5 builders); `P-desc-card-v3` / `P-desc-opt-v3` / `P-env-v3` / `P-cfg-v3` / `P-knob-v3`; `probes/lingual/cases_v2.py` → `LINGUAL-cases-v2.json` (599 cases, 420 dev / 179 holdout); `probes/lingual/context_pilot.py`; `--feed plan` in `produce_cards_full.py` and `produce_pilot.py`. **Verdict: the design is adopted (§4b–§4d, ctxplan-v1, the v2 suite). The plan feed is adopted per kind where the holdout says so: `env_var` and `option.description` feed the plan; `config_path` and `system_knob` keep the main-block-only (2-R69) feed; `card.description` keeps the flat 12k-window feed (plan feed did not win; §3.3).** |
| **Basis** | protocol 26 §1–§6, §8, §10, §15; 2-R67 (gate v1/v1.1, prompts P-*-v1); 2-R68 (produce pilot, per-kind plan); 2-R69 (v1.2, P-*-v2, block anchors, pass rates); 2-R70 (driver, 3,539 eligible cards, 106 s/card); 2-R72 (evidence pack P1, atomic-claim check P2, invariant prefix P9, anchor-quality finding); `LINGUAL-floors.json`; `LINGUAL-cases.json` (44 authored intents v1, kept); `lingual/{gate,anchors,store,context}.py`; `data/cards` (12,877), `data/programs`, claims ledger (2,515,230 claims) |
| **Host** | macOS 27.3.1 arm64, Apple M1, 16 GB, wired limit 13824, llama.cpp 1.2.0 build 13368; one llama-server at a time (2B 8095, 4B 8096, ultra 8092 via `produce_cards_full.Server`) |
| **Code** | `lingual/context.py`; `lingual/prompts/*.v3.md`; `probes/lingual/cases_v2.py`; `probes/lingual/context_pilot.py`; `probes/lingual/produce_cards_full.py --feed plan`; `probes/lingual/produce_pilot.py --feed plan` |
| **Data** | `docs/2-research/data/program-surface/LINGUAL-cases-v2.json` (599 cases), `LINGUAL-extraction-design.json`; pilot run dir `data/lingual/pilot/r71/` (sample, per-model/per-feed records, report.json, stats.json; git-ignored) |

---

## 1. Verdict

**1. The extraction design is written and implemented: a context plan per kind (main block + named additional blocks with role and char budget), an inventory of every field we capture, and the distribution main (pre-produced) + auxiliaries (assembled on dispatch) with nothing pre-glued.**

- Protocol 26 gains §16 with **§4b** (17 plans `ctxplan-v1/<kind>`, rules R1–R11), **§4c** (the mappable-field inventory: card, option, env, config, knob, error, example, lexicon, intent, graph node/edge, query verb, capability record, doc page — each field marked prose kind / structured-only / needs auxiliary) and **§4d** (distribution, on-demand roles, gate anchor = fed context, the `context` block of the asset record).
- `lingual/context.py` is the normative implementation: `PLANS` for all 17 kinds, builders for the five produced kinds (card, option, env, config, knob), `build / assemble / evidence_text / context_record / dispatch`.
- The produce paths use it: `produce_cards_full.py --feed plan` (P-desc-card-v3) and `produce_pilot.py --feed plan` (P-*-v3); every record carries `context{plan_id, main, additional[], n_fed, fed_chars, aux_chars, evidence_sha256}` — block refs and hashes, never glued text. `context.FEED_POLICY` holds the per-kind feed adopted from the holdout.
- 2-R72 folded in: R9 (evidence pack: anchor first → record fields as lines → ≤3 ledger claims, ≤450 tokens ≈ 1,800 chars; the pilot's new-feed evidence averages 309–513 chars, max 1,519 chars ≈ 380 tokens, i.e. inside the pack), R10 (invariant prefix: fixed system + template header first, variable fields/anchor after), R11 (anchor quality before wording), and §16's candidate next gate check **G-L8 atomic-claim support** (NLI fact-checker, not required now).

**2. The holdout pilot (old feed vs plan feed, same items, greedy, one attempt, gate unchanged).**

| model | kind | n | old pass | new pass | Δ pts | old sup | new sup | old/new only-G-L2 | invented (o/n) | prompt chars (o→n) | s/record (o→n) |
|---|---|---:|---:|---:|---:|---:|---:|---|---|---:|---|
| 2B | option.description | 28 | 5 (17.9 %) | **9 (32.1 %)** | **+14.2** | 0.805 | 0.975 | 6 / 1 | 0 / 0 | 1,306 → 1,769 | 2.3 → 2.2 |
| 2B | env_var | 30 | 12 (40.0 %) | 10 (33.3 %) | −6.7 | 0.641 | 0.630 | 15 / 19 | 0 / 0 | 1,321 → 1,649 | 2.1 → 2.3 |
| 2B | config_path | 30 | 8 (26.7 %) | 10 (33.3 %) | +6.6 | 0.549 | 0.710 | 9 / 8 | 2 / 0 | 1,230 → 1,651 | 2.5 → 3.2 |
| 2B | system_knob | 29 | 9 (31.0 %) | 7 (24.1 %) | −6.9 | 0.695 | 0.533 | 16 / 19 | 0 / 0 | 1,540 → 1,841 | 1.9 → 2.2 |
| 4B | env_var | 30 | 11 (36.7 %) | **16 (53.3 %)** | **+16.6** | 0.717 | 0.776 | 12 / 8 | 1 / 1 | 1,321 → 1,649 | 3.7 → 4.3 |
| 4B | config_path | 30 | 18 (60.0 %) | 8 (26.7 %) | **−33.3** | 0.813 | 0.677 | 5 / 11 | 0 / 0 | 1,230 → 1,651 | 3.2 → 3.9 |
| 4B | system_knob | 29 | 15 (51.7 %) | 14 (48.3 %) | −3.4 | 0.758 | 0.727 | 12 / 15 | 1 / 0 | 1,540 → 1,841 | 5.1 → 5.5 |

All short-span cells (same items, greedy, one attempt): 2B old 34/117 (29.1 %) vs new 36/117 (30.8 %);
4B (env, config, knob) old 44/89 (49.4 %) vs new 38/89 (42.7 %) — the plan feed wins where it is
adopted (`env_var`, `option.description`) and loses where it is not (`config_path`, `system_knob`).
4B option was not run in this pass.

**3. Verdict per kind.**
- **`env_var` — adopt the plan feed at 4B.** 11/30 → **16/30 (53.3 %, +16.6 pts)** at 4B; support 0.717 → 0.776; G-L2-only 12 → 8; `effect` misses 5 → 1. The gain comes from the two fed blocks that exist for these records (`program` line and `siblings` names), not from a related option (none of the 30 had one). Negative at 2B (12 → 10).
- **`option.description` — adopt the plan feed at 2B.** 5/28 → **9/28 (32.1 %, +14.2 pts)**; support 0.805 → **0.975**; G-L2-only 6 → 1; words 10.5 → 7.7. Not run at 4B in this pass (2-R69 §5 put 4B options at 16/40 under v1.2; the plan feed is unmeasured there).
- **`config_path` — do NOT adopt at 4B**: 18/30 → **8/30 (−33.3 pts)**, support 0.813 → 0.677, G-L2 failures 7 → 17, G-L6 2 → 6. The additional blocks (`related_option`, `program`, `siblings`) invite the model to write about the option or the program; the added words are mostly unanchored paraphrases. Paired: 13 old-pass records lost, 3 gained. At 2B the plan feed is +6.6 pts (8 → 10) but that is the weaker tier for this kind (2-R69 chose 4B, 55 %). Keep the 2-R69 feed (main block only, `FEED_POLICY["config_path"] = "main-only"`).
- **`system_knob` — keep the 2-R69 feed (main block only).** 4B 15/29 → 14/29 (−3.4 pts), support 0.758 → 0.727; 2B 9/29 → 7/29 (−6.9). The `knob_spec` block (kconfig prompt/defaults) adds words the model paraphrases; no aspect or G-L3 difference. `FEED_POLICY["system_knob"] = "main-only"`.
- **`card.description` (ultra, 20 holdout cards) — do not adopt the plan feed; keep the 2-R70 flat 12k-window feed (P-desc-card-v1).** Old 15/20 (75.0 %) vs new 13/20 (65.0 %), −10.0 pts; support 0.805 → 0.787; rich stratum (the marathon queue) 9/9 vs 8/9; prompt 15 % cheaper (5,298 → 4,493 chars), latency the same (63 → 64 s). Invented terms 2 → 8, all on the 3 help-only cards and caused by the P-desc-card-v3 system text naming the man sections (the model echoed `NAME` / `SYNOPSIS` / … as uppercase tokens); no invention in rich/medium/thin in either feed. The three G-L2 losses sit behind budget cuts (`options_span`, `help_output`). Details in §3.3.

**4. Verification suite v2 is the acceptance set.** `LINGUAL-cases-v2.json`: **599 cases** — 200 cards (family × doc richness × option-count bin × program class; 145 dev / 55 holdout), `option.description` 100, `env_var` 100, `config_path` 100, `system_knob` 99; split dev 420 / holdout 179 (every third case of each stratum). Gold fields, required aspects and literals are derived from the record and its anchor (`gate.aspects_for`, `anchors.py`), never from a model. `probes/lingual/cases_v2.py generate` is deterministic (seed `2-R71`); `verify --release-dir` scores a produced release against the suite (case coverage, pass, aspects, literals) — exercised on the pilot records.

**5. Sign-off.** The design pass is signed off; the ultra `card.description` marathon may start with **the 2-R70 driver feed unchanged (`--feed flat`, P-desc-card-v1, 12k window)** — the holdout did not give the plan feed a win on cards. The other produce queues keep their 2-R69 verdict, with one upgrade: `env_var` at 4B with the plan feed on ENVIRONMENT-block records (16/30 = 53 %) is now produce-ready where 2-R69 had it at 25 %; `config_path` (4B, main-only, 60 % on FILES-block records) and `system_knob` (4B, main-only, 51.7 %) run as 2-R69 planned. The v2 suite is the holdout acceptance for each release. Caveats: small N per kind (28–30; cards 20), one attempt, no regeneration (2-R69's T = 0.4 retry is not in this pilot), gates unchanged (v1.1 cards, v1.2 span kinds), single host; a G-L2 fail is paraphrasing evidence, not proof of invention (G-L8 candidate).

---

## 2. The design (§4b–§4d, protocol 26 §16)

### 2.1 Context plan (§4b) — `lingual/context.py`, `ctxplan-v1`

A plan is an ordered list of blocks for one kind. Each block: `{id, role, feed, source, budget (chars), rule}`.
Roles: `main` (exactly one — the defining evidence), `evidence` (prose evidence of the page/record),
`named-items` (structured names or vendor descriptions: the card's options index, sibling tag lines,
the enumerator card's options, a completion description), `pointers` (see also), `metadata` (owner,
version, package), `aux` (program line). `feed = feed` for main/evidence/named-items; `on-demand` for
pointers/metadata/aux — never shown to the producing model.

The 17 plans (protocol 26 §16 table; budgets in chars):

| kind | main block (budget) | fed additionals | on-demand |
|---|---|---|---|
| `card.description` | NAME + SYNOPSIS (≤ 700) + first DESCRIPTION paragraph(s) (1,600) | description_rest 3,000; options_span 3,000; options_index 1,000; environment 600; files 600; examples 1,000; exit_status 400; help_output 1,200 (only if DESCRIPTION < 60 words); completion_spec 600 | see_also 400; package_metadata 300 |
| `option.description` | option quote span (1,400) | option_neighbours 300; help_span 400; related_env_files 300; completion_spec 300 | program 160; package_metadata 200 |
| `env_var` | ENVIRONMENT block (1,000) | program 160; related_option 500; siblings 200; files 300 | package_metadata 200 |
| `config_path` | FILES block (1,000) | program 160; related_option 500; siblings 200; environment 300 | package_metadata 200 |
| `system_knob` | T7 record (description + type/default/summary) (1,200) | knob_spec 400; knob_example 300; enumerator 300; siblings 200 | package_metadata 200 |
| other 12 kinds | record-fields main (300–800) | declared in `PLANS`, no fed additional yet | program/instances/example_call |

Rules R1–R11 are in the protocol: one main block always; named, role-typed, budgeted additionals;
inclusion rules (`always` / `if present` / `if thin` / `never fed`); labelled order `=== id [role] ===`;
the support anchor is the fed context (`evidence_text`); closed world per source; caps (≤ 12 fed
blocks; total fed ≤ 9,500 chars for cards, ≤ 2,200 for option/env/config, ≤ 2,500 for knob); per kind
not per program; **R9 evidence pack** (2-R72 P1: anchor first, record fields as lines, ≤ 3 ledger
claims, ≤ 450 tokens); **R10 invariant prefix** (2-R72 P9); **R11 anchor quality before wording**
(2-R72 ALCE/G-Cite finding).

### 2.2 Mappable-field inventory (§4c)

Every captured field is one of: **prose kind** (an asset states it), **structured-only** (a declared
field the producer is given and the gate reads), **needs auxiliary** (no kind yet, or the fact lives
in another record that must be attached as a block). The inventory covers the card (24 fields incl.
inputs/outputs and positionals = *needs auxiliary*, the `subcommand` record missing, `see_also` =
pointers), the option (forms/label/setting/arity/description/value_kind; default and interaction have
no record field = *needs auxiliary*), env (name/description/kind/default/values/required/related_option;
`required` is not in the declared vocabulary), config (path/kind/role/access/format/description),
knob (name/description/type/default/summary/has_field/example/layer/volatility/tier/enumerator), and
the other subject classes (error, example, lexicon, intent, graph node/edge, query verb, capability
record — `description` needs a new kind, doc page — page summary needs a kind). Gaps named for the
next pass: `inputs`/`outputs`, `positionals`, option `default`/`interaction`, env `required`, config
`kind`, a `capability` kind.

### 2.3 Textual sectioning and on-demand auxiliaries (§4d)

- An item's context distribution = **main block** (pre-produced, attached as `context.main`) +
  **auxiliary blocks** kept in the store (`context.additional[]` by id/role/source/budget/chars/sha256).
  No pre-gluing: the asset never stores the concatenated context; `context.build` rebuilds every
  block deterministically from the record + snapshot + claims ledger.
- Fed at produce: main + evidence + named-items, labelled; on-demand roles are never fed
  (they cannot leak into the text or widen the anchor).
- On demand: `context.dispatch(kind, src, want=["see_also","package_metadata"])` returns the main
  block + the requested auxiliaries at runtime, no model call.
- Gate anchor = `evidence_text(plan)` (fed blocks in order); `evidence_sha256` recorded; `anchor.quote`
  = main block.
- `context.FEED_POLICY` (2-R71 holdout): `card.description` flat (the plan feed lost; §3.3), `option.description` plan,
  `env_var` plan, `config_path` main-only, `system_knob` main-only. `assemble_for_produce` /
  `evidence_for_produce` apply it.

---

## 3. Pilot: old feed vs plan feed on the holdout

### 3.1 Sample and method

Sample: the **holdout split** of `LINGUAL-cases-v2.json` (`data/lingual/pilot/r71/sample.json`):
`card.description` 20 (rich 9, medium 5, thin 3, help-only 3 across families), `option.description` 28
(man 26, help 4), `env_var` 30 (block 21, para 4, span 5), `config_path` 30 (block 24, para 3, span 3),
`system_knob` 29 (kconfig 12, sysctl 5, nix 12). One sample, two feeds, same gate, greedy, one attempt.

- **Old feed**: P-desc-card-v1 (12k window) / P-desc-opt-v1 / P-env-v2 / P-cfg-v2 / P-knob-v2; gate anchor
  = window (cards) or block anchor (span kinds); `ling-gate-v1.1` (cards) / `ling-gate-v1.2` (span).
- **New feed**: P-*-v3 over the ctxplan-v1 fed blocks (`=== id [role] ===`), gate anchor = the
  assembled evidence (main + fed blocks), `context` recorded. Cards cut at 1,000 words and re-gated as
  in the driver.
- Models: ultra (Qwen4-35B-A3B IQ2_S + ngram) for cards; 2B and 4B for the short-span kinds.
  Runs recorded in `data/lingual/pilot/r71/<model>/<feed>/records.jsonl`.

### 3.2 Short-span results (2B / 4B)

| model | kind | n | old pass | new pass | Δ pts | old sup | new sup | only-G-L2 o/n | invented o/n | prompt chars o→n | s/record o→n |
|---|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
| 2B | option.description | 28 | 5 (17.9 %) | 9 (32.1 %) | +14.2 | 0.805 | 0.975 | 6 / 1 | 0 / 0 | 1,306 → 1,769 | 2.3 → 2.2 |
| 2B | env_var | 30 | 12 (40.0 %) | 10 (33.3 %) | −6.7 | 0.641 | 0.630 | 15 / 19 | 0 / 0 | 1,321 → 1,649 | 2.1 → 2.3 |
| 2B | config_path | 30 | 8 (26.7 %) | 10 (33.3 %) | +6.6 | 0.549 | 0.710 | 9 / 8 | 2 / 0 | 1,230 → 1,651 | 2.5 → 3.2 |
| 2B | system_knob | 29 | 9 (31.0 %) | 7 (24.1 %) | −6.9 | 0.695 | 0.533 | 16 / 19 | 0 / 0 | 1,540 → 1,841 | 1.9 → 2.2 |
| 4B | env_var | 30 | 11 (36.7 %) | 16 (53.3 %) | +16.6 | 0.717 | 0.776 | 12 / 8 | 1 / 1 | 1,321 → 1,649 | 3.7 → 4.3 |
| 4B | config_path | 30 | 18 (60.0 %) | 8 (26.7 %) | −33.3 | 0.813 | 0.677 | 5 / 11 | 0 / 0 | 1,230 → 1,651 | 3.2 → 3.9 |
| 4B | system_knob | 29 | 15 (51.7 %) | 14 (48.3 %) | −3.4 | 0.758 | 0.727 | 12 / 15 | 1 / 0 | 1,540 → 1,841 | 5.1 → 5.5 |

Fail-rule counts (old → new, failures per rule; a record may fail more than one): 2B option G-L1 2→6,
G-L2 10→2, G-L4 20→18; 2B env G-L2 15→20, G-L6 2→1; 2B config G-L2 17→14, G-L6 14→9; 2B knob
G-L2 19→20; 4B env G-L2 15→10, G-L4 6→3, G-L6 1→3; 4B config G-L2 7→17, G-L6 2→6; 4B knob G-L2 14→15.
Words (mean): 2B option 10.5→7.7, env 32.5→35.4, config 27.9→39.9, knob 17.1→22.7; 4B env 21.4→24.3,
config 13.5→15.6, knob 22.9→25.0.

Paired transitions (old pass → new pass):

| model | kind | n | P→P | P→F | F→P | F→F | delta |
|---|---|---:|---:|---:|---:|---:|---:|
| 2B | option.description | 28 | 5 | 0 | 4 | 19 | +14.2 |
| 2B | env_var | 30 | 6 | 6 | 4 | 14 | −6.7 |
| 2B | config_path | 30 | 3 | 5 | 7 | 15 | +6.6 |
| 2B | system_knob | 29 | 5 | 4 | 2 | 18 | −6.9 |
| 4B | env_var | 30 | 9 | 2 | 7 | 12 | +16.6 |
| 4B | config_path | 30 | 5 | 13 | 3 | 9 | −33.3 |
| 4B | system_knob | 29 | 11 | 4 | 3 | 11 | −3.4 |

Fed blocks actually present (new feed): option — option_neighbours 28, help_span 13,
completion_spec 11; env — program 30, siblings 25 (no related_option in this sample); config —
program 30, siblings 27, related_option 10, environment 1; knob — knob_spec 17, knob_example 5
(no enumerator: the knob items carry no snapshot, so the enumerator-card block stayed empty —
a gap for the knob produce path too).

Cost and size: prompt chars grow by 25–35 % (option 1,306 → 1,769; env 1,321 → 1,649; config
1,230 → 1,651; knob 1,540 → 1,841 on 2B); latency +0.1 to +0.7 s per record (4B: env 3.7 → 4.3,
config 3.2 → 3.9, knob 5.1 → 5.5; 2B: 1.9–2.5 → 2.2–3.2); evidence text mean 309–513 chars, max
1,519 (option) — inside the 450-token evidence pack of R9. Invented terms: 0–2 per cell in both feeds
(G-L3 is not the differentiator; G-L2 paraphrases are).

Why config loses and env wins: the config additional blocks (`related_option` present for 10 of 30,
`program` 30, `siblings` 27) give the 4B model a second subject to write about; the new texts mix
the option's words into the file description ("infocmp for pairwise comparison", "PCI device data
when compressed support exists") — unanchored paraphrases that G-L2 rejects (support 0.813 → 0.677,
G-L2 failures 7 → 17). The env records in this sample have no related option; the only fed blocks are
the program line and the sibling variable names, which anchor the meaning without a second subject,
and the `effect` aspect is missed 5 times in the old feed vs once in the new (support 0.717 → 0.776).
This is the R11 finding at the level of one kind: the additional blocks help when they describe the
same subject, and hurt when they describe a neighbour.

### 3.3 Card results (ultra, 20 holdout cards)

| feed | n | pass | rate | only-G-L2 | mean support | mean words | invented (total) | prompt chars mean | s/card mean |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| old (12k window, P-desc-card-v1) | 20 | 15 | 75.0 % | 3 | 0.805 | 537.8 | 2 | 5,298 | 63.1 |
| new (ctxplan-v1, P-desc-card-v3) | 20 | 13 | 65.0 % | 4 | 0.787 | 518.0 | 8 | 4,493 | 64.2 |

Paired: P→P 12, P→F 3 (lslocks, iptables-restore, era_check), F→P 1 (psl-make-dafsa), F→F 4 (head,
tgz, gpg-auth, libmnl.so.0). By doc richness (the marathon queue is `rich` only):

| richness | n | old pass | new pass | old sup | new sup | old words | new words | invented o/n |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| rich (available_words ≥ 400) | 9 | 9 | 8 | 0.895 | 0.870 | 749 | 664 | 0 / 0 |
| medium | 5 | 4 | 3 | 0.846 | 0.834 | 379 | 411 | 0 / 0 |
| thin | 3 | 2 | 2 | 0.823 | 0.814 | 323 | 328 | 0 / 0 |
| help-only | 3 | 0 | 0 | 0.447 | 0.432 | 383 | 448 | 2 / 8 |

The plan-fed text is 15 % cheaper in prompt chars (4,493 vs 5,298; evidence 3,992 chars on a rich card
vs a 12k window) and a little shorter (518 vs 538 words; 664 vs 749 on rich cards) at the same
latency (64 vs 63 s/card — generation dominates). It does **not** win: −2 records overall, −1 in the
rich stratum, support 0.787 vs 0.805. Three losses are G-L2 paraphrase on a narrower evidence set
(lslocks: options_span cut to 1,739 chars and help_output 781; iptables-restore: DESCRIPTION rest 331
+ options_index only; era_check: options_span 472 + help_output 469). The invented-term jump
(2 → 8) is entirely on the 3 help-only cards and is a **prompt-wording defect of P-desc-card-v3**:
its system text names the sections ("NAME, SYNOPSIS and the opening of DESCRIPTION"), and the model
echoed `NAME` / `SYNOPSIS` / `DESCRIPTION` / `ENVIRONMENT` / `EXAMPLES` / `EXIT` / `FILES` as
uppercase tokens that G-L3 (correctly) flags as not in the evidence. The block labels `=== id [role] ===`
were never echoed. No card in rich/medium/thin invented a term in either feed.

**Card verdict: the plan feed does not win the holdout; `card.description` keeps the flat 12k-window
feed (P-desc-card-v1) for the marathon (`FEED_POLICY["card.description"] = "flat"`).** The plan stays
designed and available (`--feed plan`), with two fixes queued before a re-pilot: remove the section
names from the P-desc-card-v3 system text (the echo defect), and restore the evidence the 12k window
held but the plan cut (a wider `options_span` / a `notes`-and-`examples` allowance) — the three G-L2
losses all have an `options_span`/`help_output` budget cut behind them. R11 again: block selection,
not wording, decides.

---

## 4. Verification suite v2 (`LINGUAL-cases-v2.json`)

- **Counts**: 599 cases — `card.description` 200 (dev 145 / holdout 55), `option.description` 100
  (68/32), `env_var` 100 (69/31), `config_path` 100 (68/32), `system_knob` 99 (70/29). Total dev 420 /
  holdout 179.
- **Card strata** (family × doc richness × option-count bin × program class): family 22–23 each of 9;
  richness rich 82 / medium 46 / thin 36 / help-only 36; option bins 0–5: 93, 6–20: 75, 21–60: 24,
  61+: 8; class user-facing/binary 76, user-facing/alias 69, system-internal/binary 31,
  user-facing/multicall 20, system-internal/alias 4 (rare classes oversampled by round-robin).
  Richness: `help-only` = no man source for the description (or description from help); `thin` = man with
  available_words < 150; `medium` 150–399; `rich` ≥ 400.
- **Short-span strata** (anchor type × anchor length): option anchor man 90 / help 10, length
  <20: 21, 20–59: 35, 60–149: 32, 150+: 12, arity nullary 52 / one 48; env anchor block 60 / para 20 /
  span 20; config block 90 / para 10 (eight help-less fall back to para); knob source kconfig 39 /
  sysctl 20 / nix 40, length bins per source (kconfig mostly 20–59, nix mostly <20, sysctl 20–149),
  layer L0 59 / L2 40, volatility static 79 / slow 20, has_field 59.
- **Gold** (no model): fields from the record; `aspects_required` = `gate.aspects_for(kind, "",
  fields, anchor, rule_version)["required"]`; literals = forms / name / path / knob name; anchor =
  method, words, chars, sha256_16; floors (min/target/max).
- **Known hard cases included by construction**: thin docs and help-only docs (36 cards each),
  help-only anchors (10 option, 20 env), env without an ENVIRONMENT block (para/span strata),
  long option anchors (150+ words), long knob descriptions, family-scope duplicate names.
- **Determinism**: score = `sha256("2-R71"|key)` order inside each stratum, distinct programs preferred
  for cards; split = every third case of each stratum is holdout; `cases_v2.py generate` reproduces
  the file; the scan cache is `data/lingual/cases-v2/cards-scan.jsonl` (git-ignored).
- `cases.py` / `LINGUAL-cases.json` (44 authored intents, v1) stay for intent routing; v2 is the
  per-field/per-kind verification set. `cases_v2.py verify --release-dir` = case-coverage query 9.

---

## 5. What changed in the produce path

- `lingual/context.py` (new): plans, builders, assembly, evidence text, the `context` record,
  `dispatch`, `FEED_POLICY`, `assemble_for_produce` / `evidence_for_produce`.
- `lingual/prompts/*.v3.md` (new): `P-desc-card-v3`, `P-desc-opt-v3`, `P-env-v3`, `P-cfg-v3`,
  `P-knob-v3`; the user template takes `{context}` (labelled blocks) in place of `{document}` /
  `{anchor}`; aspects, shape and floors unchanged.
- `probes/lingual/produce_cards_full.py`: `--feed {flat,plan}` (default flat; plan = P-desc-card-v3 +
  ctxplan-v1; raises if the main block is empty; `item["document"]` = evidence text so the gate
  scores the fed blocks; `rec["context"]` written; `produce.feed` recorded). `--dry-run --feed plan`
  verified (afmtodit: prompt 9,424 chars, 6 fed blocks; addgroup 9,271 chars).
- `probes/lingual/produce_pilot.py`: `--feed {flat,plan}`, `prepare_plan(item)` (builds the plan for
  any of the five kinds from the card record + the item's anchor), gates on
  `evidence_for_produce(plan)`, writes `rec["context"]`.
- `probes/lingual/context_pilot.py` (new): `select` / `produce` / `report` for this pilot.

---

## 6. Sign-off and what the ultra marathon should run

**1. The design is signed off; the ultra marathon runs the 2-R70 driver feed unchanged (flat 12k
window, P-desc-card-v1).** The holdout gave the plan feed no win on cards (13/20 vs 15/20; rich
9 vs 8), so `card.description` keeps `--feed flat` — the marathon that 2-R70 validated (9/10 on
rich cards, 106 s/card, 104.6 h for 3,539 cards). On this holdout mix (rich 9, medium 5, thin 3,
help-only 3) the flat feed scores 15/20 and the rich stratum 9/9, i.e. the same envelope as 2-R70.
The design pass therefore changes the **verification** side for the marathon (the v2 suite: 55
holdout cards + 400 short-span cases as the acceptance and case-coverage check after `manifest`), and
keeps the context plan as the declared extraction design for every kind — not as the card feed.

- **Design**: §4b–§4d adopted as protocol 26 §16; `ctxplan-v1` is the plan version; the v2 suite is
  the acceptance set; `LINGUAL-cases.json` v1 remains for routing intents.
- **2-R72 steers folded in**: R9 evidence pack (the pilot's new-feed evidence is already inside it),
  R10 invariant prefix (prompts put fixed system + header before the variable blocks), R11 anchor
  quality first, and §16 records the candidate **G-L8 atomic-claim support** check (MiniCheck-355M/110M;
  best sub-1B checkers 65–69 % on LLM-AggreFact) — not required now; G-L2 stays a precision proxy
  and a G-L2 failure is paraphrase evidence, not invention.
- **Ultra marathon (card.description)**: run the 2-R70 driver as validated, feed unchanged
  (`--feed flat` is the default):
  `nohup python3 probes/lingual/produce_cards_full.py produce --release 2026-12-26.4 --feed flat --checkpoint 25 >> data/lingual/cards-full/driver.log 2>&1 &`
  then `... manifest --release 2026-12-26.4` and `python3 probes/lingual/cases_v2.py verify --release-dir data/lingual/releases/2026-12-26.4`
  (the 55 holdout cards of the suite must all be covered; gate status is the asset's `gate`).
  Do not pass `--feed plan` until the P-desc-card-v3 echo defect and the `options_span` budget are
  fixed and a re-pilot on these 20 holdout cards wins.
- **Short-span queues after this pass**: `env_var` 4B with the plan feed, ENVIRONMENT-block records
  only (the 2-R69 filter; 16/30 = 53.3 % here; ≈ 6.7k records ≈ 4–6 h); `config_path` 4B main-only
  (5,943 records, 5.2 h; 18/30 = 60 % here); `system_knob` 4B main-only (46,000 records, 65 h greedy
  + T = 0.4 regeneration on G-L2-only failures; 15/29 = 51.7 % here); `option.description` at 2B with
  the plan feed only if an option run is wanted (32 % on this sample; corpus is large).
- **Open items**: (a) option text at 4B with the plan feed is unmeasured; (b) the config plan's
  additional blocks should be re-shaped (drop `program`/`related_option`, keep main + siblings?) and
  re-piloted before any config plan adoption; (c) knob `knob_spec` may be the block that costs:
  ablate it on the 29 knobs; (d) the per-kind N is small (28–30) — a 100-item re-pilot per adopted
  kind is cheap (≈ 10 min at 4B); (e) §4c gaps: `inputs`/`outputs`, `positionals`, option
  `default`/`interaction`, env `required`, config `kind`, `capability` kind; (f) the 12 non-produced
  kinds have a declared plan but a record-fields main only; (g) G-L8 (atomic claims + NLI) as the
  next gate check.

---

## 7. Artifacts

- `docs/3-implementation/26-lingual-vendor-protocol.md` — §16: §4b, §4c, §4d (R1–R11, D1–D7, the 17
  plans, the inventory, the `context` record, G-L8 candidate).
- `lingual/context.py`; `lingual/prompts/{card.description,option.description,env_var,config_path,system_knob}.v3.md`.
- `probes/lingual/cases_v2.py`; `docs/2-research/data/program-surface/LINGUAL-cases-v2.json`;
  `docs/2-research/data/program-surface/LINGUAL-extraction-design.json`.
- `probes/lingual/context_pilot.py`; `probes/lingual/produce_cards_full.py` (`--feed`);
  `probes/lingual/produce_pilot.py` (`--feed`).
- `data/lingual/pilot/r71/` — sample.json, `{2b,4b,ultra}/{old,new}/records.jsonl`, report.json,
  stats.json, run logs (git-ignored).
