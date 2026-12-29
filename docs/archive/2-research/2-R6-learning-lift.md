# 2-R6 — Learning lift: does a case/recipe/bandit layer improve accept rate, and at what signal volume? (`R-IMPL-6`)

| Field | Value |
|---|---|
| Item | `R-IMPL-6` → `2-R6` |
| Roadmap § | `docs/3-implementation/20-codex-engine-implementation-research.md` §6 row `R-IMPL-6`; §5 round **20-19** (exit criterion, research list) |
| Feeds | 20-19: the exit criterion "on a held-out set the learned ranker improves accept rate on at least one task without regression elsewhere"; the go/no-go on shipping §31 on or as a research switch; the choice of which signals `codex-learn` derives first |
| Date | 2026-12-22 |
| Status | complete; the E1 experiment is **designed, not run** (no journal, no resolver, no E1 labels exist yet — §6) |
| Evidence grade | **moderate** — 37 primary pages read (36 arXiv, 1 vendor post, all 2023–2026), and a host simulation of the decision itself; the literature has no measurement of a bandit ranker over a *strong deterministic, journal-calibrated* baseline, and all our numbers rest on assumed accept-probability vectors |
| Fan-out | providers: research (fused) + brave, exa, parallel, keenable, tavily, firecrawl + donsetch (7 routes) · queries: 8 angles · calls 72 · results 1,210 · unique URLs 758 (317 domains, 127 arXiv ids) · pages read 37 |
| Host probes | 2 run (one simulation script, two experiments), 0 blocked |

## 1. Verdict

Ship §31's **signals and four stores** on, and ship the **contextual-bandit ranker as a research switch** (`learn.ranker = research`, off by default), gated by the 20-19 exit. The literature shows large gains for memory/case/skill layers but every one of them is measured against a *zero-shot* or *no-memory* baseline (CASCADE +20.9 % macro-averaged success over zero-shot, 16 tasks; AWM +24.6 % / +51.1 % relative success; AFTER +3.7–6.7 points per refinement round) — none against a deterministic evidence ranking that already encodes the same journal. In a host simulation of a 20-arm candidate ranking (400 seeds, T=3,000 offers), Thompson beats a prior-best baseline at 95 % confidence after **635 offers cold** and after **60 offers with an unbiased warm start of 10 pseudo-observations per arm** (12 pp of true headroom, best arm at prior rank 4); with 20 % / 40 % corrupted labels the payback is **164 / 299** offers, with 50 % corruption **808**, with an inverted prior **2,071** — consistent with the published warm-start failure curve (still effective at 30 % corruption, advantage gone near 40 %, worse than cold start when systematically misaligned). **If the prior is already right, no policy ever beats it** and exploration is pure cost: 28.5 / 48.1 / 73.0 lost acceptances in the first 300 offers for ε-greedy / Thompson / UCB1 cold, 5.6 / 20.8 / 52.7 warm (1.9–24.3 % of those offers). The decision rule is therefore: **adopt the bandit only where a context has both measurable mis-ranking and ≥600 offers of history (≥60 warm)** — below that volume the expected lift is negative, and a `stat`-store-calibrated deterministic order is the honest baseline the ranker must beat. The cheapest lift in §31 is not the bandit: it is the per-scope acceptance statistics (`stat`) and the coarse signals `accepted` / `overridden` / `undone`, which is what `codex-learn` should derive first. Confidence: moderate.

## 2. The research question

### 2.1 As posed by the roadmap

> **Learning lift**: does a case/recipe/bandit layer improve accept rate on the eval set over deterministic baselines, at what signal volume? | gates whether §31 ships on or as a research feature

Round 20-19 research line, verbatim: "which signals predict acceptance; bandit exploration bounds that don't annoy users; recipes vs templates; deletion propagation through embeddings; LoRA feasibility on 0.8B/2B."

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q6.a` Does the published record show case/recipe/bandit layers improving acceptance, and against what baseline? | Primary 2023–2026 papers: memory, skill-induction, bandit-over-memory | Whether §31.5's bandit is a proven win or an extrapolation |
| `Q6.b` At what signal volume does a bandit beat a deterministic prior-best baseline — cold, warm, corrupted prior? | Host simulation with 20 arms, heterogeneous accept probabilities, 3 policies, 5 warm-start qualities (`data/R6-bandit-sim.py`) | The volume threshold in the 20-19 exit; whether to ship the bandit on |
| `Q6.c` Which journal signals plausibly predict acceptance, and what is the minimum v1 set? | Published accept-prediction studies (CSAP, CDHF), timing studies, warm-start studies | The order in which `codex-learn` derives §31.2's eight signals |
| `Q6.d` What does exploration cost the user, and what bounds it? | Simulated accept loss under aligned priors; display-gating evidence | §31.5's ε / Thompson bound; whether to offer nothing instead of a weak candidate |
| `Q6.e` Can an eval gate + counterfactual replay actually decide the exit? | Off-policy-evaluation literature; R-IMPL-5's E1 arithmetic | §31.9's gate definition; the journal's propensity requirement |
| `Q6.f` Go/no-go and store headroom (NFR69) | Synthesis; row-count model against the 150 MB cap | §31.8 defaults; `learn.ranker` flag; 20-19 exit wording |

### 2.3 Scope

In scope: acceptance-rate lift from learned ranking/selection over deterministic baselines; signal volume and warm start; signals that predict accept; exploration cost; the eval gate's decision power; a designed experiment on R-IMPL-5's E1. Out of scope: deletion propagation (R-IMPL-7), poisoning and corroboration policy (R-IMPL-8), LoRA adaptation (R-IMPL-9), recall quality itself (R-IMPL-5/R-IMPL-12), the storage engine's byte-level layout.

## 3. Background

### 3.1 What the specification commits to

- `§31.1` — learning is a memory of decisions and outcomes (recording → distillation → optional LoRA), never a silent reweighting; every ranking change is a versioned artifact that can be compared and rolled back.
- `§31.2` — eight typed signals (`accepted`, `overridden`, `edited`, `undone`, `failed`/`failed_repair`, `clarified`, `repeated`, `explicit`), each attributed to a scope (`user`, `project`, `machine`, `session`), redacted before storage; untrusted tool output is never a label by itself; `undone` dominates `accepted` for the same transaction.
- `§31.3` — four stores in `learn.db` + tantivy: `pref`, `case`, `recipe`, `stat` (calibrated probabilities/durations "fitted offline and eval-gated").
- `§31.4` — recipe promotion requires ≥ 3 independent successes, ≥ 90 % postcondition pass and a replay on the current graph; failures demote.
- `§31.5` — ranking preferences are a **contextual bandit**: arm = candidate (or ranker weight vector), context = feature vector, reward from the signal table (accept +1, edit +0.5, override −0.5, undo −1), exploration "ε-greedy/Thompson schedule bounded by the eval gate"; a model with worse Brier than the deterministic baseline is not adopted.
- `§31.9` — eval gates: frozen set + **counterfactual replay** (same query, artifact on/off); shadow mode reports for one session; regression rolls back; `§31.8` `learn.off` disables derivation.
- `§31.10` — NFR69: `learn.db` capped at 150 MB per user, lowest-salience rows dropped first.
- `§26.4` / `§26.13` — `p_relevant` calibrated on held-out pairs; bands strong ≥ 0.8 / plausible 0.5–0.8 / weak < 0.5 on the calibrated probability, never the raw fused score.
- `§25.8` / `§26.10` — the eval set; R-IMPL-5 has since fixed it at **500 queries (300 dev / 200 test), 6,000 judged pairs**, and showed a paired MDE of 1.9–6.5 points at n=500 across σ_d 0.15–0.52.
- Standing decisions the answer must respect: no cloud training, no cross-user learning, no Python at runtime (`§31.12`, R237), soft tiers are soft, learned stores are sqlite+tantivy and must be deletable with lineage (D138, NFR68).

### 3.2 State of the field

- **Bandit over episodic memory (the closest design to §31.5).** CASCADE (arXiv:2605.06702v1, 2026-05) formalises experience reuse as a contextual bandit and adds a neural logistic-UCB ("Neural-LinLogUCB") bound; 16 tasks, macro-averaged success **+20.9 % over zero-shot**; against the strongest case-based baseline it moves 63.76 % → 66.68 % (Qwen3-32B); with a 10 % "discovery" budget, exploit/UCB-based discovery adds 8.83 % / 8.73 % relative over standard CASCADE against 5.61 % for random discovery. **Basis:** published. **Baseline caveat:** zero-shot and NP-CBR, not a journal-calibrated deterministic ranking.
- **Workflow/recipe induction.** Agent Workflow Memory (arXiv:2409.07429, 2024-09): +24.6 % and +51.1 % relative success on Mind2Web/WebArena. AutoManual (2405.16247, 2024-05): 97.4 % GPT-4-turbo / 86.2 % GPT-3.5-turbo on ALFWorld from one demonstration. Memp (2508.06433, 2025-08) distils step and script memories; Skill-Pro (2602.01869, 2026) requires activation/execution/termination conditions and a non-parametric PPO gate. AFTER (2606.23127, 2026) over 382 enterprise tasks: one refinement round +3.7–6.7 points; skills from multi-model traces 73.1 % cross-model accuracy; *some skills specialise and lose effectiveness under transfer*.
- **Negative evidence, 2025–2026.** "More Memory, Worse Agents" (2610.27406, 2026-10) shows stored abstractions reproduce their own errors through re-abstraction; storing trajectories without persisting abstractions gives higher held-out success at the lowest cost. "When Continual Learning Moves to Memory" (2604.27003, 2026-04) finds abstract procedural memories transfer better than detailed trajectories, but negative transfer "disproportionately harms the hard cases" and finer memory organisation can simultaneously induce severe forgetting. REM (2610.27377, 2026-10) improves SWE-ContextBench Lite resolution only 24.9 % → 27.6 % and attributes the gain to storage/eviction policy, not retrieval fidelity. Between-user collapse under popularity-biased feedback (2608.02548, 2026-08) is real but "not reflected in any recommendation-level metric we measured".
- **Acceptance prediction from implicit feedback.** CSAP (2601.21379, 2026-01) over **66,329** industrial developer–AI interactions: accepted suggestions have significantly higher historical acceptance counts and ratios for both developer and project, longer generation intervals, shorter preceding code context, older IDE versions; an acceptance classifier reaches **0.973** (imbalanced) / **0.922** (balanced) accuracy, +12.6 % / +87.0 % over an LLM baseline. CDHF (2306.04930, 2023-06) over **535** programmers: a cascade of acceptance-likelihood models can selectively hide suggestions; the programmer's latent state matters (ablation); and **using acceptance as the reward signal led to suggestions of reduced quality — "an unexpected pitfall"**. Timing dominates content: a feedback-driven delay moved acceptance from **4.9 % (no delay) → 15.4 % (static delay) → 18.6 % (adaptive)**, blind rejections 8.3 % → 0.36 % (2511.18842, 2025-11, two-month deployment). Cursor reports an online-RL display policy that makes **21 % fewer suggestions at a 28 % higher accept rate**, using a reward that shows a suggestion only when its estimated accept chance is ≥ 25 % (cursor.com/blog/tab-rl, 2025-09-12). A Copilot "contextual filter" — logistic regression on 11 features, skipped below a 15 % score — is described second-hand there (2022, **UNVERIFIED**).
- **Bandits and cold start.** LinUCB (1003.0146, WWW 2010): 12.5 % click lift over a context-free bandit on 33 M events, larger when data are scarce. Thompson sampling tutorial (1707.02038, 2018). Non-stationary UCB (0805.3415, 2008): discounted and sliding-window UCB match the regret lower bound up to a log factor under abrupt change. Warm-starting from supervised data with distribution shift (1901.00301, 2019). LLM-generated priors cut regret (2406.19317, 2024) **but** 2604.02527 (2026-04) shows the warm start survives 30 % label corruption, loses its advantage at ~40 %, degrades beyond 50 %, and is *worse than cold start* under systematic misalignment. In an approval-gated human-in-the-loop bandit (2606.02595, 2026-05, 1,461 nightly pricing episodes), historical data logged under a deterministic policy is structurally equivalent to warm-up data and compresses cold start from **~150 to ~30 episodes**.
- **Evaluation.** Doubly robust OPE (1103.4601, 2011); counterfactual risk minimisation via propensity scoring with variance-aware bounds (1502.02362, 2015). 2608.11560 (2026-08) shows single offline estimates systematically mis-rank reward/policy candidates under delayed feedback, and that a "personalization premium" is easily overstated when a per-user policy is really avoiding a bad single choice. Feedback loops amplify popularity bias (2007.13019, 2020-07) and confound evaluation (1710.11214, 2017-10).
- **Memory architectures used as vocabulary by §31.** ExpeL (2308.10144), Reflexion (2303.11366), Voyager's skill library (2305.16291), Generative Agents' reflective memory stream (2304.03442) — all published, none with an accept-rate-over-baseline design.

## 4. Fan-out method and yield

Per `README.md` §2: 8 angles × (`web_search_plus` fused `research` + 6 per-provider loops at `count=20, detail=links`) + `donsetch_search` (`intent=paper`, `intent=code`, 12 each). The driver (`data/R6-fanout-run.py`) ran the same plugin CLI code path as the tool (`search.py --mode research --research-time-budget 45`; `--provider <p> --max-results 20 --compact --json --no-cache`) with provider keys loaded from the host `.env`, plus the local `donsetch` binary; one JSON record per call in `data/R6-fanout.jsonl`.

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused) | 8 | 160 | 159 | 0 | 3,624 ms |
| brave | 8 | 156 | 155 | 0 | 886 ms |
| exa | 8 | 160 | 160 | 0 | 802 ms |
| parallel | 8 | 160 | 159 | 0 | 775 ms |
| keenable | 8 | 80 | 80 | 0 | 717 ms |
| tavily | 8 | 160 | 160 | 0 | 330 ms |
| firecrawl | 8 | 160 | 159 | 0 | 3,850 ms |
| donsetch (`paper`/`code`) | 16 | 174 | 86 | 0 | 16 ms (median; some calls warm) |
| **total** | **72** | **1,210** | **758** (union, 317 domains) | **0** | — |

Angles: **A1** experience-memory layers (CASCADE, MemToolAgent, Memp, ExpeL, AWM) · **A2** procedural memory and recipe induction (Voyager, Reflexion, AutoManual, Mem^p, skill libraries) · **A3** contextual bandits for tool selection and LLM routing (LinUCB, Thompson) · **A4** cold start, warm start, priors, non-stationary bandits · **A5** accept-rate prediction from implicit feedback (accept/reject/edit/undo) · **A6** negative results: feedback loops, popularity bias, overfitting a small sample · **A7** off-policy evaluation and safe replay (IPS, doubly robust) · **A8** shadow deployment, champion/challenger, guardrails, calibration drift.

Degradations taken, not hidden. (1) A first background invocation of the driver lost the provider keys (all 48 hosted calls returned empty output in ~80 ms); those records were dropped and every recorded call is a foreground call with keys — the JSONL was de-duplicated to one record per (angle, provider, mode). (2) **firecrawl worked on every call here** (20/20 results, 8/8 angles), so the R-IMPL-4/-5 note that its search route is unconfigured is stale on this host today. (3) Two fetch targets missed: arXiv 1711.06644 is an online-PCA paper, not the feedback-loop paper (intended: 2007.13019); arXiv 2409.04593 is "Paper Copilot", not AutoManual (intended: 2405.16247, read later). Neither miss contributed a claim. (4) Field is not thin: 758 unique URLs, 204 arXiv URLs, 42 GitHub URLs.

## 5. Findings

### 5.1 `Q6.a` — the published lift, and what it is measured against

| Study | Lift | Baseline it beats | Basis |
|---|---|---|---|
| CASCADE (2605.06702) | +20.9 % macro-avg success, 16 tasks; 63.76 → 66.68 % over NP-CBR | zero-shot / case-based baseline | published |
| AWM (2409.07429) | +24.6 % / +51.1 % relative success | no-workflow agent | published |
| AFTER (2606.23127) | +3.7–6.7 pts per refinement round | unrefined flow | published |
| AutoManual (2405.16247) | 97.4 % / 86.2 % ALFWorld | single-demo prompt | published |
| Cursor Tab RL (vendor) | 21 % fewer suggestions, 28 % higher accept rate | previous policy | vendor report |
| Timing (2511.18842) | accept 4.9 → 18.6 %, blind rejects 8.3 → 0.36 % | no delay | published |

No study in the 37 pages compares a learned ranker with a *deterministic evidence ranking derived from the same historical labels*. That is the baseline §31.5 names ("a model with a worse Brier score than the deterministic baseline is not adopted"), and it is the strong one, because the `stat` store can already put empirical per-scope accept ratios into the deterministic order. The honest reading: the published lifts are an upper bound on what codex-learn's case/recipe layer can buy at start-up, and the bandit's marginal value over a calibrated deterministic prior is **unmeasured in the literature** — which is why the simulation in §6 exists.

### 5.2 `Q6.b` — at what signal volume does the bandit beat the prior-best baseline?

*Measured (host simulation, `data/R6-bandit-sim.py` → `R6-bandit-sim.json`).* 20 arms with true accept probabilities 0.78 … 0.22; the deterministic baseline always offers the arm the journal ranks first; the true best arm sits at prior rank `r` (headroom 0 / 12 / 26 / 36 pp); 400 seeds; 3,000 offers per seed; common random numbers; two crossing definitions — **t_cum95**: first t at which the mean paired cumulative-accept advantage over seeds has a one-sided 95 % lower bound > 0, sustained 100 rounds; **t_rate95**: first t at which the trailing-100-offer accept-rate advantage is significant at 95 %, sustained 100 rounds (floored at 100 by the window).

Thompson sampling, headroom 12 pp (best arm at prior rank 4):

| Warm start (journal pseudo-observations per arm, m=10) | t_cum95 | t_rate95 | Regret @300 | Regret @1000 | Rate at T | Δ vs baseline at T |
|---|---|---|---|---|---|---|
| none (cold) | **635** | 291 | 48.1 | 91.0 | 0.7664 | +10.6 pp |
| unbiased (ρ=0) | **60** (rate 100 = floor) | 100 | 20.8 | 39.8 | 0.7710 | +11.1 pp |
| 20 % corrupted | 164 | 124 | 26.4 | 44.8 | 0.7725 | +11.3 pp |
| 40 % corrupted | 299 | 177 | 34.5 | 48.7 | 0.7733 | +11.3 pp |
| 50 % corrupted | 808 | 431 | 48.9 | 105.5 | 0.7617 | +10.2 pp |
| inverted prior | 2,071 | 721 | 84.1 | 168.9 | 0.7307 | +7.1 pp |

Other policies and headrooms (t_cum95, cold / warm ρ=0):

| Headroom | Thompson | ε-greedy (0.05) | UCB1 |
|---|---|---|---|
| 0 (prior aligned) | never | never | never |
| 12 pp | 635 / 60 | 206 / 1 | never within 3,000 / never |
| 26 pp | 46 / 1 | 27 / 1 | 196 / 1 |
| 36 pp | 1 / 1 | 2 / 1 | 2 / 1 |

Three findings. (i) **The volume threshold is ~600 offers per context cold and ~60–300 warm at 12 pp of headroom**; it collapses to < 50 offers when the prior is wrong by ≥ 26 pp, and to ~1 when the prior is badly wrong. (ii) **UCB1 is the wrong policy for a dense 20-arm candidate set**: at 12 pp it never recovers its exploration cost in 3,000 offers, because the 0.02–0.04 gaps between adjacent arms keep the confidence bonus alive (its final rate is 0.6857 vs 0.7664 for Thompson). This matches the known UCB1 regret of order log T per arm. (iii) **Warm-start quality follows the published curve**: unbiased and 20 % corrupted priors help most, 40 % still helps, 50 % is no better than cold, an inverted prior is worse than cold (2604.02527's finding reproduced in a ranking shape). The clipped, monotonically informative shape means the journal must expose a *confidence* per prior, not just a mean.

Non-stationarity (drift experiment, `R6-bandit-sim.json:drift`): with the accept probabilities reversed at offer 1,500, vanilla UCB1 ends at 0.6529 (post-change regret 38.1 over the last 300 offers), a sliding-window UCB (window 200) at 0.7344 (regret 13.7), a discounted UCB (γ=0.99/offer) at 0.502 (regret 83.4 — an effective ~100-offer memory is too short here). §31.9's drift rule ("a change in graph/asset/toolchain fingerprint marks rows `stale`") is a coarser mechanism than a sliding window and will be slower to react to preference drift that is not a fingerprint change.

*Modeled, inputs stated:* at 20 offers a day, 60 / 164 / 299 / 635 offers are 3 / 8 / 15 / 32 days of one user's history in that context; at 100 offers a day, 0.6–6 days.

### 5.3 `Q6.c` — which signals plausibly predict acceptance

| §31.2 signal | Evidence | Grade | v1? |
|---|---|---|---|
| `accepted` (incl. per-scope historical accept count / ratio) | CSAP: accepted suggestions have significantly higher historical acceptance counts and ratios for developer **and** project, plus longer generation intervals and shorter preceding context (66,329 interactions, 2601.21379); CDHF acceptance-likelihood cascade (2306.04930); Copilot contextual filter (11 features, 15 % threshold — vendor second-hand, UNVERIFIED) | **strong** | yes |
| `overridden` | The pairwise label a ranker needs; logged-choice bandit feedback is exactly what the CRM/IPS literature learns from (1502.02362). No accept/override *predictive* study found | moderate (inferred) | yes |
| `undone` | §31.2 already lets undo dominate accepted; CDHF's "unexpected pitfall" shows accept-only rewards degrade quality, so an outcome-level negative is needed | moderate (inferred) | yes |
| `failed` / `failed_repair` | Postcondition outcome, independent of whether the user noticed; the only non-user-visible negative | moderate (inferred) | yes |
| `explicit` | The only unpoisonable label (§31.9); warm-start studies show a small aligned label set moves a bandit most (2606.02595: 150 → 30 episodes; 2406.19317) | moderate (indirect) | yes |
| `edited` | A graded partial accept; no quantitative study in the 37 pages | weak (inferred) | later |
| `clarified` | Slot preference; no quantitative study here | weak (inferred) | later |
| `repeated` | The raw material of workflow induction (AWM, Voyager, Memp), i.e. a promotion signal for recipes, not a ranker feature | moderate for recipes | later (recipes) |
| *context:* per-scope accept ratio, time bucket / session, generation interval, preceding-context length | CSAP (all four); CDHF (latent user state); timing study — changing only *when* a suggestion is shown moved acceptance 4.9 → 18.6 % (2511.18842) | **strong** | yes (features) |

**Recommended minimum v1 signal set:** `accepted`, `overridden`, `undone`, `failed`/`failed_repair`, `explicit`, each stored with the offered candidate set, the choice, the scope and the context features (slot kind, intent kind, toolchain id, root kind, time bucket). Reason: two of these (`accepted`, `overridden`) form the supervised label CSAP validates; `undone` and `failed` are the only true negatives; `explicit` is the only label that cannot be poisoned. `edited`/`clarified`/`repeated` add cost for no demonstrated ranking value.

### 5.4 `Q6.d` — what exploration costs, and bounds that do not annoy

*Measured, aligned prior (headroom 0), accept count lost against the baseline over the first 100 / 300 offers:* cold ε-greedy 16.1 / 28.5, Thompson 21.7 / 48.1, UCB1 27.4 / 73.0; warm-started (ρ=0) 2.6 / 5.6, 9.9 / 20.8, 14.1 / 52.7. As a share of 300 offers that is **9.5 % / 16.0 % / 24.3 %** cold and **1.9 % / 6.9 % / 17.6 %** warm for ε-greedy / Thompson / UCB1. With an inverted prior ε-greedy loses 72.0 of 300 (24 %) and its final rate is still 13.3 pp *below* the baseline at T.

Bounds implied by the evidence, in order of value: (1) **warm start from the `stat` store** — the single largest reduction (48.1 → 20.8 for Thompson at 300 offers) at zero user cost; (2) **cap exploration at ε ≤ 0.05 and only inside a tier** — §31.5 already says evidence tiers are never re-ordered away, only re-ordered, so an exploratory candidate must not cross a deterministic tier boundary; (3) **suppress rather than offer** — Cursor's reward shows a suggestion only at ≥ 25 % estimated accept (vendor, 2025-09-12) and CDHF hides suggestions outright; in codex-engine terms: prefer `ask` or no suggestion over a low-confidence exploratory arm; (4) **no exploration below a volume floor** (≥ 10 pseudo-observations per arm, i.e. a context needs ~200 journal observations before it may explore at all); (5) **sliding window, not fingerprint-only staleness**, for preference drift (0.6529 → 0.7344 post-change).

### 5.5 `Q6.e` — can the eval gate decide this?

§31.9's "counterfactual replay (the same query with the learned artifact on/off)" is a **paired A/B on the eval set**, not off-policy evaluation of logged traffic: a deterministic baseline logs propensity 1 for the offered arm and 0 for every other, so IPS/DR estimators have no support on the counterfactual arms (1103.4601; 1502.02362). Three consequences.

1. **To learn from the journal at all, the display policy must randomise with a recorded propensity.** The cheapest fix is to record the exploration probability of the display step (the ε or the Thompson draw) per offer in the journal, so IPS/DR become available later without changing the logger. That is a §22/§31.2 schema change, one field.
2. **A single offline number mis-ranks candidates** (2608.11560): the gate needs a paired per-query difference with a confidence interval, and it needs the *reward* to be the thing we care about — CDHF showed accept-as-reward lowers suggestion quality, so `p_relevant` / Brier on the graded E1 labels must stay a gate condition alongside accept rate (§31.5 already requires it).
3. **Power.** R-IMPL-5 measured paired MDE at n=200 and n=500 (table §5.1 there): at per-query difference sd σ_d = 0.39–0.52, a binary accept indicator over n=200 test queries detects only **10.3 points** at 80 % power; n=500 detects **6.5 points**. E1 can settle a ≥ 7 pp lift and nothing smaller. The 20-19 exit should say that.

### 5.6 `Q6.f` — go/no-go and store headroom

*Position:* §31 ships **on** for signals, `pref`/`case`/`stat` and the inspection/forget verbs, and as a **research switch** for the bandit ranker and automatic recipe promotion. *Reasons:* (a) the bandit's marginal lift over a journal-calibrated deterministic order is unmeasured anywhere; (b) in our simulation it is positive only with ≥ 12 pp headroom and ≥ 60–600 offers per context; (c) when the prior is right it is a pure 10–24 % accept tax in the first 300 offers; (d) the highest-yield part of §31 is the `stat` store, which CSAP shows is predictive and which is cheap. *NFR69 headroom (modeled):* assume 100 offers/day, 1.5 learned rows per offer, ~200 B per row incl. index and provenance → ~55k rows/year ≈ 11–15 MB/year in `learn.db` plus a tantivy sidecar; the 150 MB cap is ~8–10 years away for a single user, so the cap is not a design constraint for v1 — the row TTLs (cases 180 d, stats 90 d rolling) bind far earlier.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | 20-arm bandit vs prior-best baseline, 4 headrooms × 3 policies × 6 warm-start qualities | Vectorised numpy, 400 seeds × 3,000 offers, common random numbers, paired 95 % lower bound | t_cum95 at 12 pp: Thompson 635 cold / 60 warm; ε-greedy 206 / 1; UCB1 never. Inverted prior 2,071. Aligned prior: no winner, 9.5–24.3 % accept tax over 300 offers | accept — the volume threshold is the finding | `data/R6-bandit-sim.py`, `R6-bandit-sim.json` |
| 2 | Non-stationary drift: p reversed at offer 1,500 | UCB1 vs sliding-window (200) vs discounted (γ=0.99) | post-change rates 0.6529 / 0.7344 / 0.502; post-change regret 38.1 / 13.7 / 83.4 | accept — fingerprint-only staleness is too coarse | `data/R6-bandit-sim.json:drift` |
| 3 | E1 replay experiment (expt below) | Designed, **not run**: no journal, no resolver, no E1 labels | — | blocked on 20-16/20-19 artifacts | design in §6.1 |

### 6.1 Designed experiment E-R6-1 (blocked, not run)

*Question.* On R-IMPL-5's E1 (500 queries; 300 dev / 200 test; 6,000 judged pairs), does a learned ranker beat the deterministic resolver order in top-1 accept rate, and after how many journal offers?

*Design.* Within-query paired comparison with cross-fitting. (1) Run the deterministic resolver on E1-dev; form the candidate set per query from the judged pairs (~12 candidates). (2) Label an offer as accept = (offered candidate == gold top-1); a graded variant uses the 4-grade label collapsed to "high grade" as the reward. (3) Replay E1-dev as an offer stream in random order, repeating to a horizon of 3,000 offers (a synthetic journal; no user, no noise). (4) Policies: baseline (deterministic order); Thompson warm-started from the first `m = 10` pseudo-observations per arm; Thompson cold; ε-greedy 0.05 warm. (5) Measure E1-test top-1 accept rate after 100 / 300 / 600 / 1,500 / 3,000 replayed offers.

*Sample size and what it can settle.* With n=200 test queries and σ_d = 0.39–0.52, a paired binary accept gate detects 10.3 pp at 80 % power; to use all 500 queries, run 5-fold cross-fitting (train the ranker out-of-fold on 400, evaluate on 100, pool → n=500, MDE 6.5 pp). **E1 can therefore settle a ≥ 7 pp lift and cannot settle a 2–3 pp lift**; the exit criterion should be written at that resolution, or `not detected` must be reported as such.

*Cost.* Zero new annotation (reuses E1's 6,000 judged pairs); 1–2 engineer-days for the replay harness; < 1 minute of compute per 400-seed re-run. If a live check is wanted instead, the simulation says a single pilot user at ~50 offers/day needs ~2 weeks to reach the cold payback threshold (635 offers) and under a day to reach the warm one (60).

*Confound to state in the result.* E1's "accept" is a gold-match, not a user's acceptance; the real journal will have correlated labels (the same user overriding for the same reason), which is exactly the popularity-bias risk in 2007.13019/1710.11214.

## 7. Observations

- **The deterministic baseline is the learning layer's first deliverable.** `stat`'s per-scope accept ratio, fitted offline and eval-gated, already puts the empirical best candidate first; every bandit result here is measured over an *oracle-free* baseline that would be better with those statistics. Comparing the bandit to a naive baseline inflates the apparent lift.
- **A 20-arm candidate set is the worst case for UCB1 and the natural case for Thompson.** The dense-arm penalty (never paying back at 12 pp) should be recorded against any "UCB is the principled default" instinct in the design.
- **`accepted` and `overridden` are supervision; `undone`, `failed`, `explicit` are safety.** The spec's eight signals split unevenly in cost and value; deriving the first two unlocks the only demonstrated predictor (CSAP's history features), deriving the last three protects the reward from the CDHF pitfall.
- **Firecrawl is back on this host** (8/8 angles, 20 results each) — the R-4/R-5 degradation note is stale and the PROGRESS §3 entry should be revisited by whichever item next touches it.
- **`learn.off` costs the user nothing at v1** if the bandit is off by default; the default-on stores are what need the consent copy and the export/forget verbs (finding 5.6: NFR69 has ~8× headroom).
- The literature's one quantitative "warm-up from a deterministic historical policy" result (2606.02595: 150 → 30 episodes) sits inside our simulated 164–299 / 60 range for 12 pp headroom, which is mild independent support for the simulation's order of magnitude.

## 8. Suggestions

1. **S1 — Ship §31 as stores-on, ranker-off** (days) — implies: `§31.5` adds "the bandit ranker is a research switch (`learn.ranker`), off by default until the 20-19 exit passes on E1"; `§31.8` consent copy names `case`/`stat` as on.
2. **S2 — Derive the five-signal v1 set first** (days) — implies: `§31.2` marks `edited`/`clarified`/`repeated` as v1.1; `§31.4` recipe promotion reads `repeated` only.
3. **S3 — Record the display propensity per offer** (days) — implies: `§22` journal schema / `§31.2` add `propensity` (and the exploration draw) so IPS/DR are available later; `§31.9`'s counterfactual replay is described as a paired eval-set A/B, not OPE.
4. **S4 — Bound exploration explicitly** (days) — implies: `§31.5` "ε ≤ 0.05, inside the deterministic tier, only where the context has ≥ 200 journal offers; prefer suppressing a suggestion (`ask`/no suggestion) to offering a low-confidence exploratory arm"; `§31.9` drift uses a sliding window as well as fingerprint staleness.
5. **S5 — Put the volume threshold in the 20-19 exit** (hours) — implies: roadmap 20-19 exit reads "on E1-test the learned ranker improves top-1 accept rate by ≥ 7 pp on at least one task, without regression elsewhere, at a journal volume of ≥ 600 offers (≥ 60 warm-started) in that context".
6. **S6 — Run E-R6-1 when E1 exists** (1–2 days) — implies: 20-19 build order: E1 labels → resolver → replay harness → gate.

## 9. Summary

- Published memory/case/skill/bandit layers lift success by 3–51 %, but every measurement is against zero-shot or no-memory baselines; there is no published accept-rate lift over a deterministic, journal-calibrated ranking.
- Host simulation (20 arms, 400 seeds, 12 pp headroom): Thompson beats the prior-best baseline after **635 offers cold, 60 warm**; 164 / 299 / 808 for 20 % / 40 % / 50 % corrupted priors; 2,071 for an inverted prior; ε-greedy 206 cold; UCB1 never recovers in 3,000 offers.
- With an aligned prior, no policy beats the baseline and exploration costs 9.5–24.3 % of the first 300 offers' acceptances; warm start and ε ≤ 0.05 cut that to ~2–7 %.
- Thresholds: ≥ 600 offers per context cold, ≥ 60 warm, or < 50 when headroom ≥ 26 pp.
- Signals that predict acceptance: per-scope acceptance history (strong, CSAP 66,329 interactions; CDHF 535 programmers), timing/session state (4.9 → 18.6 % from a delay alone), preceded by the pairwise label. Minimum v1 set: `accepted`, `overridden`, `undone`, `failed`, `explicit` + context features.
- The gate is a paired A/B on E1, not OPE; E1 (n=200 test, or 500 cross-fit) can only resolve a ≥ 7 pp lift.
- Recommendation: §31 stores/signals **on**; bandit ranker and automatic recipe promotion as a **research switch**.

## 10. Conclusion

Position: §31's bandit ranker should not ship on by default; the stores and the five-signal set should. Confidence: moderate — the direction (warm start helps, aligned priors leave no headroom, UCB1 is expensive on dense arms) is well supported by both the published bandit literature and our simulation; the exact thresholds are our assumptions about an accept-probability distribution we have not measured. What would change it: (a) E1 replay showing a ≥ 7 pp top-1 lift over the deterministic order at ≤ 600 offers; (b) a live pilot journal showing that deterministic mis-ranking by ≥ 12 pp actually occurs in resolver candidate sets (if it does not, the ranker has no headroom at all); (c) evidence that per-context volumes in real installs exceed ~600 offers in weeks rather than months.

## 11. Sources

**Primary (read, dated).** arXiv:2605.06702v1 CASCADE (2026-05; HTML read 2026-08-24) · arXiv:2606.23127 AFTER (2026) · arXiv:2508.06433 Memp (2025-08) · arXiv:2602.01869 Skill-Pro (2026-02) · arXiv:2606.07909 MemToolAgent (2026-06, via search results) · arXiv:2409.07429 Agent Workflow Memory (2024-09) · arXiv:2405.16247 AutoManual (2024-05) · arXiv:2308.10144 ExpeL (2023-08, v3 2024-12) · arXiv:2305.16291 Voyager (2023-10) · arXiv:2303.11366 Reflexion (2023-03) · arXiv:2304.03442 Generative Agents (2023-04) · arXiv:2610.27406 More Memory, Worse Agents (2026-10) · arXiv:2604.27003 When Continual Learning Moves to Memory (2026-04) · arXiv:2610.27377 REM (2026-10) · arXiv:2608.02548 Between-User Collapse (2026-08) · arXiv:2601.21379 CSAP (2026-01) · arXiv:2306.04930 CDHF (2023-06) · arXiv:2511.18842 feedback-driven timing (2025-11) · arXiv:2601.12945 LLM–bandit survey (2026-01) · arXiv:1003.0146 LinUCB (2010) · arXiv:1707.02038 Thompson tutorial (2018) · arXiv:0805.3415 non-stationary UCB (2008) · arXiv:1901.00301 warm-starting contextual bandits (2019) · arXiv:2406.19317 LLM-generated priors (2024) · arXiv:2604.02527 Jump Start or False Start (2026-04) · arXiv:2606.02595 HITL-GB approval-gated bandit (2026-05) · arXiv:2603.16755 feature-rich non-stationary bandit (2026-03) · arXiv:2605.18899 ABPO (2026-05) · arXiv:2608.11560 When Offline Evaluation Misleads (2026-08) · arXiv:1103.4601 doubly robust (2011) · arXiv:1502.02362 counterfactual risk minimisation (2015) · arXiv:2007.13019 feedback loop and bias amplification (2020-07) · arXiv:1710.11214 algorithmic confounding (2017-10) · arXiv:1901.07555 popularity-bias re-ranking (2019) · cursor.com/blog/tab-rl "Improving Cursor Tab with online RL" (2025-09-12; vendor).

**Secondary / not used as evidence.** arXiv:1711.06644 (mis-fetch, online PCA) · arXiv:2409.04593 Paper Copilot (mis-fetch) · Copilot "11-feature contextual filter, 15 % threshold" as relayed by the Cursor post (2022, UNVERIFIED).

**Internal.** spec v2.6 §26.4, §26.13, §25.8, §26.9, §31.1–§31.12; roadmap §5 20-19, §6 R-IMPL-6; `docs/1-specification/02-research/learning-and-model-runtime.md` §3; R-IMPL-5 report §5.1.

## 12. Proposed change list

| Target | Change |
|---|---|
| spec `§31.5` | Add: the bandit ranker is a research switch, off by default; ε ≤ 0.05 inside a deterministic tier; no exploration in a context with < 200 journal offers; prefer suppressing a suggestion to offering a low-confidence exploratory arm; UCB-class bonuses are not the default on dense candidate sets |
| spec `§31.2` | Mark `edited`/`clarified`/`repeated` as v1.1; add `propensity` (and the exploration draw) to the journal/signal record so IPS/DR become possible |
| spec `§31.9` | Describe the counterfactual replay as a paired eval-set A/B (not off-policy evaluation); add a sliding-window staleness signal alongside the fingerprint |
| spec `§31.8` | Consent copy names `case`/`stat` as on, the ranker as off |
| spec `§31.10` | Record the modeled growth (~11–15 MB/yr at 100 offers/day) beside NFR69's 150 MB |
| roadmap 20-19 exit | "improves top-1 accept rate by ≥ 7 pp on at least one task, no regression elsewhere, at ≥ 600 offers (≥ 60 warm-started) of journal volume in that context" |
| roadmap 20-19 research | Add: E-R6-1 replay design (§6.1); the volume thresholds; the five-signal v1 set |
| register / PROGRESS | R-IMPL-6 row → complete, 72 calls / 1,210 results / 758 unique URLs / 37 pages read, 2 host probes; note firecrawl is active on this host |
