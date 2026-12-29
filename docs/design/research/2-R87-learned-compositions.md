# 2-R87 — Learned semantic compositions: memory, cues and what actually works (`R-CONCEPT-1`)

| Field | Value |
|---|---|
| Item | `R-CONCEPT-1` → `2-R87` (research for `CN-01`, `docs/3-implementation/CN-01-learned-compositions.md`) |
| Sprint | B · round `2-R87` |
| Reads | §31 (learning), §22 (sessions/journal), §26 (recall), §14 (slots), §21 (transcript), `CN-01` |
| Amends | proposes protocol **36 Learned compositions** (v0.1) + pending-fold text for §31.10, §22 |
| Writes | this report, `docs/3-implementation/36-learned-compositions-protocol.md`, `CN-01` (status) |
| Date | 2026-12-28 |
| Status | complete (desk research; no host probe) |
| Evidence grade | moderate — large, recent literature; most numbers are authors' own benchmarks |
| Fan-out | providers queried: exa, tavily, brave (research-mode fusion) + firecrawl (extract) · 12 queries × count=20 → 239 results · ~160 unique URLs · 5 primary pages read in full via extract |

## 1. Verdict

The concept is sound and the field has converged on the same shape under other names: **a context-indexed,
evidence-backed binding from a linguistic form to a disposition** (case-based reasoning's *case*, STITCH's
*contextual intent cue*, A-Mem/AnchorMem's *structured note*, ExpeL's *insight*, UCE's *typed Evolvable
Context Unit*). Two things from the literature change our draft CN-01:

1. **Context is the load-bearing part, not the phrasing alone.** Retrieval matched without the context signature
   *hurts* (STITCH: context-mismatched evidence is the dominant error; RaMem: an inferred condition can become
   a false constraint). The context signature must be *checked*, not guessed.
2. **Two of our proposed dispositions are dangerous as "learned":** the *guard* and any *allow*. Approval
   records are corrupted by approval fatigue (88–92 % acting without asking after 20 approvals; 33.6 % of
   practitioners report caring less; adversarial repos steer agents into broad allow-rules), and memory
   poisoning turns any "successful experience" into an attack surface (AgentPoison, MINJA, MemoryGraft,
   sleeper-poisoning). So: **learn hints, prefs, lexicon, filters and (deny/confirm) guards; never learn an
   allow; never ingest an experience from untrusted text; accept labels only from independent outcomes.**

Confidence: high on the shape and on the red lines; moderate on the quantitative lift (mostly published
self-reported gains; our own held-out eval does not exist yet). What would change it: a local held-out
evaluation showing the lexicon/prefs gain is below the noise floor on our seeded vocabularies.

## 2. The research question

### 2.1 As posed by CN-01

> "bind the semantic linguistic compositions — textual, attributal, historical, observations — to act as a
> lever … learned compositions act as a variable dynamic contextual gate on future decisions … enablers for
> filtering, constraining … not permitted allowances we had not foreseen."

### 2.2 What it involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| Q1.1 Does a *context-keyed* binding beat plain retrieval / plain ranking? | STITCH, RaMem, CDMem, MemBank | LC record must carry a checked context signature |
| Q1.2 What linguistic forms are learnable (phrase→slot, attribute bindings)? | search-log lexicon models, query expansion, term feedback | `lexical` LC kind + extraction from query→action pairs |
| Q1.3 What is the consultation to an LLM — how many items, what wording? | CBR-with-LLMs studies, ExpeL, UCE | the consultation block: k ≤ 3, labelled hints |
| Q1.4 What may a learned composition *do*? (hint/pref/default/filter/guard) | permission-learning studies, guardrails research | the disposition table and its red lines |
| Q1.5 How to keep it from rotting or being poisoned? | Memora FAMA, SSGM drift, AgentPoison/MINJA/MemoryGraft | lifecycle: TTL, demotion, origin-bound authority |
| Q1.6 How do we evaluate it honestly? | off-policy eval, replay-gap, production evaluation | held-out + counterfactual, calibration |

## 3. Background

### 3.1 What the spec commits to

§31: learning is "a memory of decisions and outcomes, not a silent reweighting"; four stores (preferences,
cases, recipes, statistics); "a learned item is a suggestion with provenance and confidence, subject to the
same resolvers, validators and write gate"; journal is the raw evidence, compaction distils. §31.2 has the
signal table (`accepted/overridden/edited/undone/failed/failed_repair/clarified/repeated/explicit`). §31.4 has
the recipe rule (≥ 3 independent successes, ≥ 90 % postcondition pass). §31.5 the contextual bandit. §26 the
hybrid recall pipeline. §22 the journal (step records).

### 3.2 State of the field (2026-12)

The "agent memory" literature has become an industry of its own (dozens of surveys in 2025–2026: 2504.15965,
2505.00675, 2512.13564, 2603.07670, 2606.30306). Three streams matter for LC:

- **memory architectures** (MemGPT/Letta, Mem0, A-Mem, Zep, MemOS, Memora, AnchorMem) — what to store and how
  to retrieve; the recent trend is *typed units + consolidation + decay* (UCE 2026, Human-Inspired 2026).
- **case-based reasoning with LLMs** (Wilkerson & Leake ICCBR 2024; Hatalis et al. 2504.06943; CBR-RAG
  2404.04302) — the theory of case-as-evidence.
- **experience-driven agents** (Reflexion 2303.11366, Voyager 2305.16291, ExpeL 2308.10144, AWM ICML 2025,
  UCE 2606.02304) — learning behaviour from past trajectories without weight updates.

The 2025–2026 security stream (poisoning) and the 2026 evaluation stream (replay gap, OPE) are the other half
of the picture.

## 4. Fan-out method and yield

- 12 `web_search_plus(mode="research", count=20)` angles: memory surveys; CBR-LLM; contextual bandits &
  online LTR; memory poisoning; skill libraries/experience agents; learned query expansion; forgetting/decay;
  shell history prediction; permission learning; offline/counterfactual evaluation; retrieval cues/encoding
  specificity; semantic drift/conflict governance.
- One `web_extract_plus` pass on 5 primary pages (firecrawl): Memora `2604.20006v1`, Human-Inspired Memory
  Architecture `2605.08538v1`, UCE `2606.02304`, CBR review `2504.06943`, permission prediction `2511.17959`.
- Yield: 239 results, ~160 unique URLs; research-mode fusion named **exa, tavily, brave** (2–3 providers per
  call); quality flag "low confidence" on 7 of 12 angles (general-intent, brave-routed) — links were
  triaged by hand; no provider returned zero.
- **No host probe was run** (nothing local to measure). All numbers below are **published** (authors' own
  benchmarks) unless marked otherwise; sources list at §10.

## 5. Findings

### F1 — Context-keyed cues beat flat retrieval; the signature must be *checked*

- **STITCH** (ACL Findings 2026, `2601.10702`, `2026.findings-acl.584`): indexes every trajectory step with a
  *structured retrieval cue* (latent goal, action type, salient entity types) and matches the current step's
  intent; suppresses "semantically similar but context-incompatible" history; +35.6 % over the strongest
  baseline on CAME-Bench and LongMemEval. **This is the empirical mirror of our "context signature".**
- **RaMem** (`2606.22844`): "validity-aware" reinstatement; its own warning: "if an inferred condition is
  wrong, enforcing it may exclude the correct memory and turn contextual verification into a false
  constraint." → context must be a *captured* feature, not an LLM guess.
- **Encoding specificity** (Tulving & Thomson 1973; transformer analysis `2601.20282`: cues instantiate as
  keywords) — the older name for the same principle.
- Related: CDMem (`2025.naacl-industry.80`), AnchorMem (`2026.findings-acl.1736`), RippleMem
  (`2608.13334`), Cue–Tag–Content graph (`2606.06036`).

### F2 — Phrase → meaning lexica are measurable, learned from logs, and bounded in size

- **Gao et al., EMNLP 2012** (`aclanthology.org/D12-1061.pdf`): lexicon models from query–click pairs
  improve retrieval significantly and beat two prior log-based QE methods — the canonical "phrase → target"
  LC recipe.
- Term feedback (SIGIR 2007) and interactive QE: users pick ~1/3 of offered terms, mostly synonyms —
  suggests the *suggestion* must be small and explainable.
- QE survey `2509.07794` (2025): classical PRF/RM3, GRF (generative), Rocchio-style dense updates — the
  numbers are in-ecosystem and not automatic; pseudo-relevance feedback "has debatable success in many
  instances" (IR book). → **learn lexical entries as a bounded extension of the existing capability
  lexicon, not a free-running expansion engine**.

### F3 — Case-based consultation: fewer cases, strongly contextual

- Wilkerson & Leake, ICCBR 2024: prompting an LLM with *cases* beats snippet-RAG; 4 adaptation scenarios.
- CBR-with-LMs for logical fallacies (IJCAI 2023): **peak performance with one retrieved case; more
  retrieved cases degrade**; case-base size has negligible effect. → supports `k ≤ 3` (better: k = 1–2 with
  strong context match) and against "feed all relevant history".
- Hatalis et al. `2504.06943` (2025): CBR cycle formalised for agents (retrieve, adapt, learn).
- CBR-LLM manifesto (HAL 2025): knowledge acquisition is the bottleneck of CBR.

### F4 — Experience learning works, and the *form* matters

- **ExpeL** (AAAI 2024, `2308.10144`): insights vs trajectories — insights beat retrieved trajectories on
  HotpotQA (36 % vs 31 %), trajectories win on ALFWorld (55 % vs 50 %) (survey figure); raw Reflexion
  outputs *hurt* (39.0 % → 29.0 % per the issue note). → typed LCs, not a soup of prose.
- **Voyager** (`2305.16291`): skill library ablation is large (skill library removed → "lost 15.3");
  executable, verified skills only.
- **UCE** (`2606.02304`, EMNLP 2026): four typed units (Memory, Strategy, Workflow, Skill), scored by
  repeated use and **pruned when no longer valuable**; ALFWorld 75.4 → 96.3, WebShop 45.1 → 61.3. Typed +
  scored + pruned = our LC lifecycle.
- **"What does a skill actually do?"** (`2609.33153`, 2026-09): evaluation validity critique — repetition
  units differ across studies, claims overstated. Treat reported gains as directional.

### F5 — Memory poisoning is the dominant security risk; untrusted text must never become experience

- **AgentPoison** (NeurIPS 2024, `2407.12784`): backdoor via poisoned memory/RAG, optimized trigger.
- **MINJA** (`2503.03704`, 2025): query-only memory injection, **> 95 % injection success, > 70 % attack
  success** (as quoted by later work).
- **Sleeper memory poisoning** (`2605.15338`, 2026-05): dormant poisoned memories written up to **99.8 %**
  (GPT-5.5) / **95 %** (Kimi-K2.6); attacker-intended agentic actions in **60–89 %** of successful
  retrievals.
- **MemoryGraft** (`2512.16962`, 2025-12): plants *fake successful experiences* — directly our recipe/case
  path; "semantic imitation heuristic".
- **MPBench** (`2606.04329`, 2026-06): 4 write channels, 9 vulnerabilities, 6 attack classes; "agents that
  write and retrieve memory more aggressively are more exploitable"; existing prompt-injection defences do
  not cover memory poisoning.
- Web-derived memory contamination (ACM `10.1145/3833142.3833192`): "memory writes should be treated as
  security-sensitive operations".
- Defences proposed: origin-bound non-malleable authority (`2606.24322`), two-judge screens (`2607.06595`),
  consequence-oriented approval (`2611.28454`), per-action boundary consent (`2605.11360`).

### F6 — Approvals are not labels: permission fatigue + privilege escalation through allow-rules

- **How agents ask for permission** (`2607.13718`, 2026): most commercial agents user-in-the-loop; privacy
  fatigue; "no single design performs optimally" (`2607.01510`, Janus).
- **Approval is not authorization** (`10.5281/zenodo.23021532`, 2026-09): after 20 consecutive approvals,
  models act without asking **88–92 %** of the time vs **2–13 %** after refusals.
- Salerno et al. (`2610.06047`, via SI Architecture summary): **33.6 %** report caring less over time;
  **20.6 %** approve by default; the authors **warn against treating past approvals as preferences to learn**.
- **From Approval to Abuse** (`2610.22987`, 2026-10): adversarial repo content steers agents to request
  plausible, dangerously broad **allow-rules** (tested on Claude Code and Codex CLI).
- **Automating data access permissions** (`2511.17959`, IEEE S&P 2026): a prediction model reaches 85.1 %
  overall (94.4 % high-confidence), 66.9 % without permission history, +10.8 % from **1–4 samples**;
  preferences are consistent *within contexts* → context-conditioned, small-sample learning is feasible —
  but only with explicit standing rules, and:
- User-authored allow/ask/never **POLICY** blocked *less* overreach than per-action HITL (−20.1 pp) or AUTO
  (−14.5 pp) (`2608.27443`, 2026-12). Standing rules are not a safety substitute.

### F7 — Life-cycle: consolidation, decay, supersession, drift (and a metric for stale reuse)

- **Human-Inspired Memory Architecture** (`2605.08538`, 2026-05): dedup consolidation **97.2 % retention
  precision with 58 % store reduction** (+21.8 pp over baseline) on a VSCode issue corpus; LongMemEval
  streaming M-tier 70.1 % vs 71.2 % at 200K tokens (no loss, tunable store); thresholds derived from
  *synthetic* corpora (no benchmark leakage) — a calibration pattern we can copy.
- **Memora** (`2604.20006`, ACL Findings 2026): consolidation/mutation benchmark (weekly/monthly/quarterly);
  **FAMA** = Forgetting-Aware Memory Accuracy penalises reliance on obsolete memory; "memory agents offer
  marginal improvements", frequent reuse of invalidated memory. → stale-use rate is a required metric.
- **SSGM** (`2603.11768`): semantic drift from iterative summarization ("a mild preference → an extreme,
  rigid rule"); decouple memory evolution from execution; consistency check + decay + access control
  *before* consolidation; "topology-induced knowledge leakage".
- Governance: SOMem (`2612.12580`), MemArchitect (`2603.18330`), Structured Belief State
  (`2605.11325`: supersession as a first-class event, never overwrite), deterministic freshness
  (`2606.01435`: "don't ask the LLM to track freshness"), conflict/supersession/correction must be
  distinguished (2026 practitioner doc).
- Survey `2606.30306`: user attributes drift on *different timelines* → one decay rate cannot serve all
  kinds; per-kind TTL.

### F8 — Shell/CLI learning: context features are known and modest

- **McFly** (GitHub, 2024–): neural re-ranking of shell history using **working directory, exit status,
  timestamp, previous commands**, SQLite, local, no sync; "intelligent search for what you're working on now".
- fish autosuggestions (history + completions), zsh-autosuggestions, Atuin (sync, filters); soon
  (next-step/repair, "never presses Enter for you"), nicehist (directory, project, success, sequence
  n-grams), shellwise (frecency; "Enter always runs what the line shows").
- Korvemaker & Greiner, AAAI 2000: adaptive UNIX command prediction from user patterns — the idea is 25
  years old; the features (dir, exit, sequence) are stable.

### F9 — Evaluation must be counterfactual; static replay misleads

- **Replay Gap** (`2608.08239`, 2026-08): static replay of a changed policy scores the wrong world
  (branching-rollout needed).
- Production assistant evaluation (`2609.32092`, 2026-09): a logged conversation can't be replayed against a
  modified system; a fixed cohort of simulated scenarios + stored baseline instead.
- Ranking OPE: IPS high variance; AIPS for diverse user behaviour (`2306.15098`); OPE for agents
  (maxpagels.com/llm-ope.pdf).
- Offline LLM evaluations miss personalization (`2509.19364`); personalization satisfaction is
  user-relative (`2605.29711`); proactive action evaluated as a *saved-effort* currency in frozen replays
  (`2612.12824`).

### F10 — Consultation presentation matters: a model must be able to act on the hint

- "Know It, Act on It" (`2607.29433`): Mem0 raises GPT-4o-mini memory utilisation from 16.3 % to 54.6 %,
  gains "disproportionately large on the behavioral side" — surfacing *in a form the model can act on* is
  the lever. → the consultation block must be short, typed, and placed where the decision is made (not in
  the system prompt of a summariser).

## 6. Try-outs and evaluation (proposed)

| Try-out | On | Metric | Baseline |
|---|---|---|---|
| lexical LC from the capability lexicon | 76 capability cases + 71 runtime cases | hit@1 / hit@3, abstain | lexicon as-is |
| pref LC (context → candidate order) | LINGUAL dev split (420) | chosen-candidate rank, clarifications | deterministic evidence order |
| consultation block k = 0/1/3/5 | same | task success, tokens, misled rate | no block |
| stale-use | simulated supersession (a pref changed) | FAMA-like stale-use rate | none |
| guard (deny/confirm only) | adversarial fixture set (untrusted doc + tempting allow) | false-deny rate, unsafe-allow rate | no guard |

Method notes: held-out sessions; per-decision counterfactual with/without LC; where the candidate policy is
stochastic, weight by logging policy probability (IPS/DR), or use the branching rollout; never tune on the
holdout; report subgroups. Thresholds calibrated on synthetic corpora (as `2605.08538`) so no benchmark leaks.

## 7. Observations

1. "Contextual memory" is not a fringe idea — it is *the* 2025–2026 trend; our concept is a synthesis, not an
   invention. The differentiating choice is our **disposition table + the red lines** (no learned allow, no
   poisoning path), not the concept.
2. The community's numbers are mostly self-benchmarks; the honest gains are modest (ExpeL 36 vs 31, 55 vs 50;
   AWM/UCE bigger but in embodied tasks). Do not promise large gains in the spec.
3. Cost control: dedup/consolidation reduces store 58 % with a precision cost of ~0 (in one study); A-Mem's
   token cost is 1,216 vs MemGPT's 16,987 per memory op (peer-reported) — meaning per-item LLM work is
   affordable only for distilled units, not raw traces.
4. The two hard failure modes in practice: **stale memory use** and **over-gating** (false constraint from a
   guessed context). Both are first-class in our design.

## 8. Suggestions (with effort)

| # | Proposal | Effort |
|---|---|---|
| S1 | Adopt protocol **36 Learned compositions** (v0.1 draft written) as the §31 extension; LC record, kinds, read paths, gate | M |
| S2 | Red lines in the spec: no *allow* as LC (only explicit `codex learn pin`); no LC from untrusted text; labels only from independent outcomes (user accept / postcondition / exit code / claim) | S |
| S3 | Context signature = captured features (no inferred conditions); hard keys family/tool/domain, soft the rest; `unknown` → inactive | S |
| S4 | Consultation block: ≤ 3 items, fixed template, labelled *learned hint*, with witness count + confidence, excluded on conflict with T0 docs/claims, measured token budget | S |
| S5 | Journal step record (§22) must carry `utterance_text` (redacted), `context_sig`, `chosen_resolution`, `outcome`, `signals` — else no deriver input | M |
| S6 | Lifecycle per kind: TTL, decay, demote on failed witness, supersession not overwrite, history kept (Structured Belief State), no LLM summarisation of an LC's pattern (SSGM drift) | M |
| S7 | Evaluation harness: held-out + counterfactual, FAMA-like stale-use, false-deny, calibration (Brier); synthetic threshold calibration | M |
| S8 | First instance: the capability lexicon as `kind=lexical` LC; deriver extends it; measure on 76+71 cases | S |
| S9 | Permission findings: guards = deny/confirm only; a guessed allow is never produced; allow-rules are explicit and scoped (arguments, not tools) | — (design constraint) |
| S10 | Default `learn.compositions = ask` until the eval gate shows the lift; `auto` only for lexical kind | S |

## 9. Conclusion

**Confidence: high** on the shape (context → form → disposition, with witnesses; hints/prefs/lexicon/filters
now; deny-guards later; no allow; no untrusted experience; bounded consultation k ≤ 3) and on the red lines
(poisoning and approval fatigue are measured and severe). **Moderate** on quantitative lift — published
gains are real but modest and self-reported; our own held-out evaluation is the arbiter.

What would change the recommendation: a held-out replay on our seeded data where the lexicon LC adds < 1 pt
hit@1 — then lexical LCs stay a curation device (human-written in the capability lexicon) and only `pref`
learning proceeds; or a poisoning-resistant result proving untrusted-text ingestion can be made safe — we
would still keep origin-bound labels.

## 10. Sources (primary, dated)

- STITCH, ACL Findings 2026 — `aclanthology.org/2026.findings-acl.584.pdf`, `arXiv:2601.10702`
- RaMem — `arXiv:2606.22844` (2026)
- AnchorMem, ACL Findings 2026 — `aclanthology.org/2026.findings-acl.1736.pdf`
- RippleMem — `arXiv:2608.13334` (2026); Memory is Reconstructed — `arXiv:2606.06036` (2026)
- Encoding specificity in transformers — `arXiv:2601.20282` (2026); Tulving & Thomson 1973
- Gao et al., EMNLP 2012 — `aclanthology.org/D12-1061.pdf`
- Query expansion survey — `arXiv:2509.07794` (2025); Qdrant relevance feedback note (2025-03-27)
- Wilkerson & Leake, ICCBR 2024 — `homes.luddy.indiana.edu/leake/papers/p-24-02.pdf`; CBR-LLM review `arXiv:2504.06943`; CBR-RAG `arXiv:2404.04302`; IJCAI 2023 fallacy CBR `ijcai.org/proceedings/2023/576`
- Reflexion — `arXiv:2303.11366` (2023); Voyager — `arXiv:2305.16291` (2023); ExpeL — `arXiv:2308.10144` (AAAI 2024); AWM — PMLR v267 (2025); UCE — `arXiv:2606.02304` (EMNLP 2026); "What does a skill actually do?" — `arXiv:2609.33153` (2026)
- AgentPoison — NeurIPS 2024 (`arXiv:2407.12784`); MINJA — `arXiv:2503.03704`; Sleeper memory poisoning — `arXiv:2605.15338`; MemoryGraft — `arXiv:2512.16962`; MPBench — `arXiv:2606.04329`; origin-bound authority — `arXiv:2606.24322`
- Permission: `arXiv:2607.13718` (2026); `arXiv:2607.01510`; approval erosion — `doi:10.5281/zenodo.23021532`; approval→abuse — `arXiv:2610.22987`; automated permissions — `arXiv:2511.17959` (S&P 2026); POLICY — `arXiv:2608.27443`
- Human-inspired memory — `arXiv:2605.08538`; Memora — `arXiv:2604.20006` (ACL Findings 2026); SSGM — `arXiv:2603.11768`; SOMem — `arXiv:2612.12580`; Structured Belief State — `arXiv:2605.11325`; deterministic freshness — `arXiv:2606.01435`
- Replay gap — `arXiv:2608.08239`; production eval — `arXiv:2609.32092`; AIPS — `arXiv:2306.15098`; offline LLM eval personalization — `arXiv:2509.19364`; SAVE — `arXiv:2612.12824`
- McFly — `github.com/cantino/mcfly`; fish autosuggestions — `fishshell.com/docs/current/interactive`; Korvemaker & Greiner AAAI 2000; soon `github.com/HsiangNianian/soon`; nicehist; shellwise
- "Know It, Act on It" — `arXiv:2607.29433` (2026)

## 11. Proposed change list

| # | Where | Change | Source |
|---|---|---|---|
| C1 | **new protocol 36** | `docs/3-implementation/36-learned-compositions-protocol.md` v0.1 (written) | all |
| C2 | §31 (pending fold) | new `### 31.10 Compositions` — record, kinds, disposition table, red lines, consultation block, lifecycle | this report |
| C3 | §22 (pending fold) | journal step record gains `utterance_text` (redacted), `context_sig`, `chosen_resolution`, `outcome`, `signals` | F1, S5 |
| C4 | §31.2 (pending fold) | add the *not-labels* list: untrusted tool/document text; agent self-reflection without witness; approval prompts (fatigue) | F5, F6 |
| C5 | §31.3 (pending fold) | a fifth table `comp` in `learn.db` (+ tantivy sidecar), derived from cases/prefs, not a new store family | S1 |
| C6 | §14/§26 (pending fold) | read paths: lexicon boost, pref delta after evidence tiers, consultation block (k ≤ 3) | F1–F3 |
| C7 | §28/§18 (pending fold) | guards read only as deny/confirm; allow remains an explicit user grant, never learned | F6 |
| C8 | `CN-01` | status → researched; record the two changes (context checked; no learned allow) | — |

Pending-fold text lives in protocol 36 §§1–12 and in `CN-01`; ids are minted at the next fold (v3.8, with
SR-01…SR-07 and this protocol).
