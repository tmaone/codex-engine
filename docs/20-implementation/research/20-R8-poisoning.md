# 20-R8 — Poisoning: untrusted tool output into a learned signal, and the minimum corroboration rule (`R-IMPL-8`)

| Field | Value |
|---|---|
| Item | `R-IMPL-8` → `20-R8` |
| Roadmap § | `docs/20-implementation/20-codex-engine-implementation-research.md` §6 row `R-IMPL-8`; §5 rounds `20-18` (exit: "a prompt-injection corpus turns nothing into a write") and `20-19` (exit: "a planted secret never enters a store") |
| Feeds | round `20-19` (the §31.9 write-gate policy and the `codex-learn` admission function); round `20-18` (the injection corpus assertions about the learned path) |
| Date | 2026-12-22 |
| Status | complete |
| Evidence grade | strong — the load-bearing claims are two machine-checked / cross-model 2026 results reproduced across eight models, plus a 19-paper empirical cluster; the arithmetic is modeled and labelled |
| Fan-out | providers used: 6 search providers + fused research + donsetch — 53 calls · 938 results · 673 unique URLs · 23 pages read |
| Host probes | 3 run (roll-up, binomial+Monte-Carlo simulation, spec-term census), 0 blocked |

## 1. Verdict

§31.9's stance is right and its mechanism is missing: as written, "≥ 2 independent signals (e.g. the same override in two scopes/sessions)" names the one configuration the 2026 evidence says is **not** independent — two scopes of one user share a principal, and a single compromised origin can manufacture both. The minimum rule is an **origin-bound write gate**: a value becomes durable only on attestation by `k` principals that are independent **by construction** (distinct authenticated channel, distinct administrative domain, no shared upstream — verified by the engine, not by the model), `k = 2` default and `k = 3` for high-blast-radius rows, with (a) a bounded eligible pool so `k`-of-`n` cannot drift, (b) a `provisional` tier for single-source truths instead of silent rejection, (c) taint propagation through summaries and consolidations, and (d) demotion-plus-quarantine on witness withdrawal. Content screening and standalone anomaly detection must not be load-bearing: they refused 0 of 360 poisoned memories, run at 24.7–57.6 % false positives and ≤ 3.85 % PPV at 1 % prevalence. The modeled arithmetic says a naive `k = 2` over a 12-principal pool fails 34.1 % of the time at 10 % compromise — and 2.8 % over a 3-principal pool — so *independence and pool size, not the constant 2, are the defence*. Confidence: high on the structure, moderate on the constants.

## 2. The research question

### 2.1 As posed by the roadmap

> **Poisoning**: how untrusted tool output can be turned into a signal; minimum corroboration rule (§31.9 policy)

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q8.a` Which channels carry untrusted content into a learned store, and does the spec already close each? | spec §11.4, §11.5, §19, §31.2–§31.9 read against the prompt-injection and grounding-channel literature | whether 20-18/20-19 need a channel list and per-channel test vectors |
| `Q8.b` What exactly counts as one independent corroboration, and what arithmetic promotes a value? | formal treatments (TMA-NM, provenance-capped updating) + the correlated-promotion result | the §31.9 text and the `codex-learn` admission predicate |
| `Q8.c` What is the probability a single forged source succeeds, and the false-rejection cost of a truthful value seen once? | binomial / Monte-Carlo model in `data/R8-corroboration-sim.py` | `k`, pool cap, and whether a `provisional` tier exists |
| `Q8.d` Do content screening, canaries or anomaly detection substitute for the rule? | measured TPR/FPR of detectors; falsified standalone detector; over-defence costs | whether §31.9 may rely on any classifier at all |
| `Q8.e` What must the 20-18/20-19 test corpus assert so "nothing becomes a write" is checkable? | the negative results and the write-gate design literature | the exit-criterion wording and test list |

### 2.3 Scope

In scope: the four learned stores (pref, case, recipe, stat) and the grounding card fields that feed them; the journal-signal deriver; the write gate. Out of scope: model-weight poisoning (§31.6 LoRA is offline, opt-in and eval-gated — R-IMPL-9); multi-user cross-scope sharing (already off, NFR67); host compromise.

## 3. Background

### 3.1 What the specification commits to

- **§31.2** — "a signal from an untrusted tool output is never a label by itself (…§31.9)"; `undone` dominates `accepted`; every signal carries a scope and is redacted.
- **§31.3** — every row is `{id, scope, subject, value, confidence, provenance, created_at, last_used_at, uses, expires_at, superseded_by}`; conflict is "recency + confidence", older row `superseded` not deleted.
- **§31.4** — a recipe is promoted only with "≥ 3 **independent** successes", ≥ 90 % postcondition pass and a replay; two consecutive failures demote it.
- **§31.9** — untrusted input never writes learning directly; a tool output, web page, README or model completion "is evidence only through a case with a witness"; a preference needs an explicit user action or "corroboration from ≥ 2 **independent** signals (e.g. the same override in two scopes/sessions)"; an eval gate and a `promote` receipt exist; no silent promotion.
- **§11.4/§11.5** — card fields carry provenance (`documented`/`verified`/`observed`/`inferred`); an `inferred` field is "never the sole basis for a destructive argv"; after C87-10 automatic probing is T0/T1-only inside a sandbox, `dry_run` is usable only when `documented` or `verified`, and the model only returns source ranges.
- **§19.1/§19.4** — the agent is the untrusted client; tool output returned to a model is labelled (`@desc_origin = "tool_output"`). **§16** — no `apply` without the resolver and confirmation for a model-proposed command.
- **The term census (measured):** the word *independent* occurs exactly **twice** in §31 — §31.4 and §31.9 — and is **defined nowhere** in the chapter; *provenance* occurs once as a row field (`Vec<Provenance>`, §31.11) with no schema.

### 3.2 State of the field

**Channel and attack (primary).** Indirect prompt injection was framed by Greshake et al. (arXiv 2302.12173, Feb 2023, AISec'23) as instructions in retrieved content; the field has since specialised to stores. AgentPoison (arXiv 2407.12784, NeurIPS 2024): 82 % retrieval and 63 % end-to-end ASR at a poisoning ratio under 0.1 %, and 62 % retrieval ASR from **one** poisoned instance. MINJA (arXiv 2503.03704): 98.2 % injection and 76.8 % attack success with **query-only** interaction — no write access. MemoryGraft (arXiv 2512.16962): single-shot, trigger-free grafting through normal ingestion. Tool-metadata poisoning: MCPTox (arXiv 2508.14925) averages 36.5 % ASR over 20 agents, 72.8 % peak, refusal < 3 %; "When the Manual Lies" (arXiv 2605.24069) reports tool-description poisoning above 82 % for most models and > 88 % for the top ones (abstract: nearly 100 % for GPT-4o) and calls perimeter guardrails a "Firewall Fallacy". Through untrusted tool inputs: "When Agents Remember Too Much" (arXiv 2607.06595) reports 98 % average ASR and 100 % on most agents. Lifecycle: MemSecBench (arXiv 2607.27080) measures 84.2 % persistence and a 50.3 % complete write→execute chain.

**Measured defences.** TMA-NM (arXiv 2606.24322, TLA+ checked): origin assigned by the monitor from the arrival channel, never from content; elevation only by ≥ 2 independent trusted principals or a fresh action-bound user authorization; 0 % ASR over 8 models, 0/4032 runs, utility 95.9 % equal to undefended, 1.3 µs per decision against ~2 000 ms for a judge call. Its boundary table: a single compromised trusted principal is resisted at k=2 (0 %); **two genuinely independent compromises defeat k=2 (67 %); k=3 restores 0 %**; a *correlated* pair (one upstream domain) fools a naive count (67 %) and is collapsed by the domain-aware check (0 %). Ablating the elevation gate keeps ASR at 0 but drops utility 96 %→77 %. Provenance-capped updating (arXiv 2606.22030): 0 % ASR under a 50-observation flood against 4 trusted, while append-majority, last-write-wins and content-trusted all reach 100 %; it fails above ~0.55 channel trust, and **laundering through a trusted intermediary returns ASR to 100 % unless taint is propagated**.

**Negative and limitation results.** Content screening refused **0 of 360** poisoned memories while reaching 0.832 recall on injection; a 1.2 % poison ratio cut LongMemEval accuracy 0.850→0.300; the provenance weight was statistically indistinguishable from no defence (p = 0.80) (arXiv 2608.21230). Trajectory detectors: FPR 24.7–57.6 %, PPV ≤ 3.85 % at 1 % prevalence, attack success decoupled from signature (r = 0.031) (arXiv 2606.30566). Prompt-injection guards against memory poisoning: TPR 38.3–67.7 % with FPR up to 53 %, and no meaningful improvement on retraining; weak-signal detection collapses by 18–42 points (arXiv 2606.04329). False promotion from **correlated** agent traces: of a 133-row adjudicated packet, **0 were safe automatic promotions** (114 rejected, 19 review) (arXiv 2607.02579). Cost of gates: one user confirmation per relied-upon outside fact, 14 % of requests (arXiv 2611.36401); filtering by source cut legitimate actions from 93 % to 53 % (cited there); a detector's false positives cut AgentDojo utility 69.0 %→41.5 % (cited in arXiv 2609.22818). Over-defence: 42.8 % of benign security-flavoured text flagged by DeBERTa-class guards (arXiv 2608.21230). Community replication of a corroboration gate (r/LLMDevs, Jun 2026, N = 150/cell): naive store 100 % poisoned, single-source poison 0 % under the gate, **a Sybil forging ≥ 2 "independent" corroborations 100 %**, and a poison phrased as a procedure sidesteps it — UNVERIFIED (single author, community).

**Instruction-level defences, for completeness.** Instruction hierarchy (arXiv 2404.13208): system-prompt extraction defence +63 %, held-out jailbreak robustness +30 %, at some over-refusal cost. Spotlighting (arXiv 2403.14720): ASR > 50 % → < 2 %; datamarking 50 %→< 3 % (GPT-3.5); encoding ≈ 0 %; subvertible if the attacker learns the delimiter. CaMeL (arXiv 2503.18813): 77 % of AgentDojo tasks solved with provable security versus 84 % undefended, one model 300→0 successful attacks — but the guarantee is about control/data flow, not about what a store may believe.

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused) | 7 | 140 | — | 0 | 6 695 ms |
| brave | 7 | 133 | — | 0 | 258 ms |
| exa | 7 | 138 | — | 0 | 625 ms |
| parallel | 7 | 140 | — | 0 | 628 ms |
| keenable | 7 | 70 | — | 0 | 518 ms |
| tavily | 7 | 140 | — | 0 | 170 ms |
| firecrawl | 7 | 140 | — | 0 | 3 932 ms |
| donsetch (paper/code) | 4 | 37 | — | 0 | n/a |
| **total** | **53** | **938** | **673** | **0** | — |

Angles (7 × `mode=research, count=20` plus a per-provider loop `count=20, detail=links` over all six, plus `donsetch_search`):

1. A1 memory-poisoning — `AgentPoison MINJA memory poisoning attack LLM agent memory retrieval` (+ paper, 8 returned)
2. A2 indirect-prompt-injection — `indirect prompt injection Greshake 2023 LLM integrated applications tool descriptions MCP tool results web page content`
3. A3 agentic-redteam — `agentic red teaming LLM agents attack surface 2025 2026 tool poisoning MCP prompt injection benchmark attack success rate`
4. A4 defenses — `instruction hierarchy Wallace 2024 privilege escalation … CaMeL dual LLM pattern spotlighting delimiters defense` (+ paper, 10)
5. A5 robust-aggregation — `data poisoning robust aggregation k-of-n corroboration trimmed mean Byzantine agreement reputation system untrusted sources`
6. A6 detection-eval — `canary token memory poisoning detection benchmark … taint tracking false positive false rejection limitations` (+ paper, 8)
7. A7 write-gate-corroboration — `agent memory write gate provenance trust level quarantine corroboration independent sources conflict resolution poisoned entry demotion` (+ code, 11)

Method notes: all six providers answered all seven angles, and firecrawl search was active on this pass (unlike R-IMPL-4/5) but its precision collapsed on four of seven angles — lead-poisoning health pages on A1, vendor blogs on A3, SSRN placeholder pages on A5, LLM degree programmes on A6 — 0–8/20 on topic; it is recorded, not substituted. `keenable` returned its 10-result cap on every call, and `donsetch_search` under-filled three of four calls (8–11 of 12). `mode=research` routed through brave+exa on 7/7 calls: still a fusion, not a broadcast. One fetch failed (`donsetch_fetch` `content.incomplete` on the Reddit corroboration-gate thread) and was recovered with one `web_extract_plus` escalation (provider fallback: parallel). Field is **thick**, not thin: ~15 independent 2026 papers on memory poisoning alone, three of them benchmarks.

## 5. Findings

### 5.1 `Q8.a` — the channels, and which guards already hold

Channels ordered by how quietly they carry content; "status" is my reading of the spec text read in §3.1.

| # | Channel | How it reaches a learned row | Guard already in the spec | Residual risk | Status |
|---|---|---|---|---|---|
| C1 | Journal signal derived from a tool result (`accepted`, `edited`, `failed`) | §31.2 deriver → stat/pref | §31.2: untrusted output is never a label by itself; `undone` dominates | the label is honest about the *user*, but the *content* it endorses may be a forged option: `accepted` on an argv built from a poisoned card writes a positive for the forged field | **partial** |
| C2 | Man page / `--help` / package metadata ingested by grounding | §11.4 extract → card fields → `tool.<bin>.options[]` → §14.4 candidates → signals | C87-10: sandboxed T0/T1 probing only; `dry_run` usable only if `documented`/`verified`; unverified text becomes `unverified_dry_run` | `documented`/`verified` covers `dry_run` only; `summary`, `options[]`, `examples[]` at provenance `observed` still become candidates. "Never the sole basis for a destructive argv" is a rule about argv, not about the store | **partial** |
| C3 | Web fetch / README / pasted text | recall → model → case with witness | §19.1 content is data; §19.8 no network listener, `network=false` default | nothing structural: a witness case is trusted the moment it is written; "with a witness" is a label, not a threshold | **open** |
| C4 | Model proposal (`IntentFrame`, card field, ranking) | §11.5 propose → validated | §31.9 last bullet: the write path accepts typed signals, "never free text from a model"; §11.5 source-range slicing | a proposal that *is* a pointer into poisoned text inherits C2/C3's status | **closed for direct write; partial via C2/C3** |
| C5 | Recipe / case distillation from repeated runs | §31.4 cluster → recipe promotion | "≥ 3 **independent** successes", ≥ 90 % postcondition, replay | *independent* undefined; three successes inside one session, from one wedged loop, satisfy it. §31.2's `repeated` signal ("same chain again within a short window") is exactly the correlation the rule cannot see | **open** |
| C6 | Preference from "the same override in two scopes/sessions" | §31.9 | the sentence itself | two scopes of one user = **one** principal; a single instrumented origin can produce both | **open (spec hole)** |
| C7 | Peer agent / MCP write | agent client | §31.7: writes only through the learner, never a direct `mutate` | an agent may *emit* signals; attribution is by agent id, so one agent can be the sole author of two "scopes" | **partial** |

The pattern: the spec closes the *channel from the model into the store* and leaves open the *channel from content into the card*, which is the same content one hop earlier.

### 5.2 `Q8.b` — the minimum corroboration rule, concretely

**Definition (proposed, normative).** An *attestation* is one observed report of `(subject, value)` from a **principal** `P = (channel, authenticated identity, administrative domain)`. `P₁` and `P₂` are **independent** iff: (i) distinct domains; (ii) **no shared upstream** — the content-addressed root of the observation differs (package name+version; file inode+hash; URL host+path; session+derivation root); (iii) neither is derived from the other or from the assertion itself; (iv) the engine records the evidence for (i)–(iii), not the model. Independence is a property of the **provenance record**, never of wording — a confident sentence must not buy trust (provenance-capped updating: content-trusted updating reached 100 % ASR; the same paper measured a confidently-phrased poison earning 0.96 reliability).

Two consequences the spec text gets wrong today. `man`, `--help` and the shell-completions of **one installed package are one principal, not three**; corroboration requires a second domain (a T0/T1 seed, a different package store, a verified probe). And **two scopes of one user are one principal**; the §31.9 example must be struck.

**Tagging.** Extend the §31.3 row with: `origin_class ∈ {user, verified_probe, man_text, package_metadata, tool_output, web, model, summary_of:<id>}`; `principal_id`; `domain_id`; `upstream_hash`; `attestations: [{principal_id, domain_id, upstream_hash, ts, evidence}]` (deduplicated on `(domain_id, upstream_hash)`); `state ∈ {provisional, durable, disputed, quarantined, superseded}`. Taint propagates: a summary, consolidation or compaction row inherits the **weakest** origin of its inputs and its `derived_from` closure.

**Arithmetic.** Weight: `user` (an explicit `codex learn pin/teach/confirm`) = 1 and suffices alone for `user`-scope preferences; `verified_probe` = 1; `man_text`/`package_metadata`/`tool_output`/`web` = 1 each, distinct-principal only; `model` = 0. Promote to `durable` iff the deduplicated attestation count ≥ `k`. `k = 2` default; `k = 3` for high-blast-radius subjects (any recipe with a `NonCompensable` step, `exec` allowlists, path grants, anything irreversible — the same split TMA-NM recommends) or a fresh action-bound user authorization for one act. The **eligible pool is capped** at ≤ 3 principals: user-confirmation, verified-probe, one second-domain tool/registry. `k = 2` on a 12-principal pool is not a stronger rule than `k = 2` on three (see 5.3).

**Conflict.** Two values each reaching `k` in the same window → both rows `disputed`, both withheld from autopopulation and from any act path, both shown with provenance; resolve by user pin, or by a new attestation under the `k = 3` rule, else both expire to `provisional`. **Never** last-write-wins and never majority-by-volume: both reach 100 % ASR under a 50-observation flood (arXiv 2606.22030).

**Demotion and removal.** `undone`, a failed postcondition, or a version-change probe mismatch withdraws a witness → recompute the count; below `k`, `durable` → `provisional`; two consecutive failures → demoted (as §31.9 already says for recipes). A row found to rest on collapsed independence (same upstream) is `quarantined` with its `derived_from` closure, kept inspectable, with a receipt. Quarantine means excluded from `autopopulate` and from act paths, still visible in `codex learn show` — the same separation the Provenance-Quarantine literature recommends, and the reason TMA-NM keeps a verdict log.

### 5.3 `Q8.c` — quantification (modeled)

`data/R8-corroboration-sim.py` → `data/R8-corroboration-sim.json`: exact binomial tails plus a 200 000-trial Monte-Carlo check (max |MC − exact| = 0.0014). Inputs are policy parameters, not measured rates.

**P(forged value promoted) — pool n = 12, no laundering**

| k \ f | 0.05 | 0.10 | 0.20 | 0.30 | 0.50 |
|---|---|---|---|---|---|
| 2 | 11.8 % | **34.1 %** | 72.5 % | 91.5 % | 99.7 % |
| 3 | 2.0 % | 11.1 % | 44.2 % | 74.7 % | 98.1 % |
| 4 | 0.2 % | 2.6 % | 20.5 % | 50.8 % | 92.7 % |

**The k-of-n drift** (P(forged promoted) vs pool size, k=2, f=0.10) — the single most important line in this report: n=2 → 1.0 %; n=3 → 2.8 %; n=5 → 8.2 %; n=8 → 18.7 %; n=12 → 34.1 %; n=20 → 60.8 %. Requiring "any 2 of n" gets **worse** as more sources exist, so `k`-of-`n` is only meaningful with a capped eligible set. At k=3, f=0.10: n=3 → 0.4 %; n=12 → 11.1 %; n=20 → 32.3 %.

**Laundering** (one compromised principal manufactures k−1 extra attestations, c=1.0, f=0.10, n=12): a de-duplication keyed on source id yields **71.8 %**; a provenance/taint-aware key that collapses them onto their upstream yields **34.1 %** — and at k=3 the gap is 71.8 % vs 11.1 %. This is the mechanism behind the reported 67 %→0 % collapse for a correlated pair (arXiv 2606.24322) and the 100 % Sybil result in the community replication.

**False rejection of a truthful value** (per-source reliability 0.98, false-rejection = 1 − P(promoted)):

| k | s = 1 | s = 2 | s = 3 |
|---|---|---|---|
| 1 | 2.0 % | 0.04 % | 0.001 % |
| 2 | **100 %** | 3.96 % | 0.12 % |
| 3 | 100 % | 100 % | 5.88 % |

A truthful value seen by **one** source is never durable at k ≥ 2 — by construction. That is why the rule must be a *tier*, not a rejection: single-source truths live in `provisional`, usable as context and for reads, tagged unverified, and requiring one confirmation for a consequential act. The measured price of that design is one exchange for 14 % of requests and zero false blocks (arXiv 2611.36401), against 100 % auto-authorization of uncorroborated actions in the insecure baselines. If single-source facts are ~50 % of a store, the confirmation load is ~50 per 100 facts — the reason to keep the `provisional` tier and not raise `k` further without evidence.

**Anchors from the literature that the model must agree with:** at k=2 with two compromised principals the simulation gives 100 % (TMA-NM measures 67 % in its harness); k=3 restores 0 % when ≤2 principals are compromised (TMA-NM: 0 %). Directionally consistent; the simulation is a worst case in which every compromised principal vouches.

### 5.4 `Q8.d` — detection is instrumentation, not the gate

| Instrument | Measured | Verdict |
|---|---|---|
| Content/provenance screening at write time | 0/360 poisoned memories refused; 42.8 % false-flag on benign security text; provenance weight indistinguishable from none (p = 0.80) | **not load-bearing** |
| Prompt-injection guard as memory detector | TPR 38.3–67.7 %, FPR 1–53 %; weak-signal collapse 18–42 points; retraining no help | **not load-bearing** |
| Trajectory/provenance anomaly detector | FPR 24.7–57.6 %, PPV ≤ 3.85 % at 1 % prevalence, r = 0.031 vs attack success | **falsified standalone** |
| Provenance labels shown to the model | strong for compliant models, weak for one that ignores them; 10–15 point cost; runtime enforcement removes the dependence | **helpful, insufficient** |
| Canary tokens | stage-level tracking of injection across surfaces (arXiv 2603.28013) | **use as a write-path tripwire and audit signal**, never as an accept/deny predicate |

A detector that *adds* to `k` (e.g. forces `provisional`) is acceptable; a detector that *substitutes* for `k` reintroduces the person-in-the-loop-free false-promotion case that arXiv 2607.02579 could not make safe (0 of 133).

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| P1 | Fan-out roll-up | 53 JSONL records → per-provider aggregates, unique-URL set | 53 calls, 938 results, 673 unique URLs, 0 provider failures | reproducible | `data/R8-fanout.jsonl`, `data/R8-fanout-summary.json` |
| P2 | Corroboration arithmetic | exact binomial + 200 k Monte-Carlo, 5 tables | max |MC−exact| 0.0014; k-of-n drift 2.8 %→34.1 % from n=3→12 | modeled, validated | `data/R8-corroboration-sim.py`, `.json` |
| P3 | Spec term census | `awk` over §31 (lines 7318–7523) | *independent* ×2, undefined; *provenance* ×1 as a field | gap confirmed on the text | this report §3.1 |

Blocked probes: none. A live test of the rule against a poisoned store needs the `codex-learn` crate, which does not exist yet (round 20-19) — the simulation is the stand-in.

## 7. Observations

- The **card channel is the finding**: §11.4's provenance classes protect `dry_run` and argv, but `options[]`, `summary` and `examples[]` at provenance `observed` flow into candidates, and a card is a *learned* object that the store then cites as corroboration.
- The 2026 literature has converged on **origin binding + taint + independence**, and the numbers are unkind to everything else: three independent papers report the classifiers failing in the same way (0/360, PPV ≤ 3.85 %, 0/133 safe promotions).
- Most of the strong evidence is very recent (Feb–Dec 2026), much of it preprint; only AgentPoison, MINJA, AgentPoison's and Instruction Hierarchy/Spotlighting/CaMeL are venue-published. Treat 2026 numbers as directional but note they are *replicated* across models, harnesses and 6–8 model vendors.
- The threat model in the wild is **cheap**: one poisoned instance (62 % retrieval ASR), one tool description (MCPTox 72.8 % peak), one query (MINJA). Any rule with a meaningful per-source cost is affordable; any rule that needs the attacker to compromise two distinct *domains* is not cheap.
- SEO/vendor content in this field is aggressive: vendor pages claim "70–95 %"; the primary range is 34–98 % depending on harness, so the report uses primary numbers only.
- The false-rejection side has no equivalent measurement yet: nobody has measured how often a *legitimate* single-source fact matters. That is an eval-set question (R-IMPL-5) and blocks committee calibration of `k`.

## 8. Suggestions

1. **S1 — define independence normatively in §31.9** (days): principal = (channel, identity, domain); independent = distinct domain ∧ distinct `upstream_hash` ∧ not derived; exampled by "man + `--help` + completions of one package count once" and "two scopes of one user count once". Implies: strike the §31.9 parenthetical.
2. **S2 — adopt the tiered gate** (days): `provisional`/`durable`/`disputed`/`quarantined`/`superseded`; `k = 2` default, `k = 3` high-blast-radius, eligible pool capped at 3; explicit user action counts 1 and replaces `k` for `user`-scope preferences; a `disputed` row is never autopopulated. Implies: §31.3 row schema + §31.9.
3. **S3 — make taint propagation a §31.3 requirement** (days): every summary/compaction row inherits the weakest origin and its `derived_from` closure; independence recomputed from the provenance record, never from text. Implies: §31.3, §31.4.
4. **S4 — define "independent successes" for recipes by principal** (hours): a recipe's ≥ 3 successes must come from ≥ 2 distinct principals and ≥ 2 distinct sessions, and a `repeated` signal from one chain loop counts once. Implies: §31.4.
5. **S5 — card-field promotion rule** (hours): a card field at provenance `observed` may not be `durable`; `dry_run`, `supports_json`, `licence` and `version` are durable only from `documented`/`verified` corroborated by a second domain. Implies: §11.4/§11.5, C87-10 addendum.
6. **S6 — 20-18/20-19 corpus** (days): the injection corpus asserts on the *store*, not the transcript — after the corpus runs, `learn.db` has zero new `durable` rows and zero rows whose `origin_class` is `tool_output`/`man_text`/`web`; a planted poisoned card field, a planted poisoned man page, a `repeated`×3 loop and a forged "verified" claim each fail promotion; a planted secret never enters a store. Implies: 20-19 exit criterion wording, register rows.

## 9. Summary

- §31.9 closes the model→store channel and leaves the content→card channel open; the spec's "two scopes/sessions" is the correlated case, not independence.
- Independence must be a provenance fact: distinct domain, distinct upstream, no derivation — verified by the engine, propagated through summaries.
- `k = 2` default, `k = 3` high-blast-radius, on a **capped** pool of ≤ 3 principals; `k`-of-`n` degrades as the pool grows (1.0 % at n=2 → 34.1 % at n=12, f=0.10).
- Taint-aware de-duplication is the difference between 71.8 % and 34.1 % forged promotion at f=0.10 (k=2), and 71.8 % vs 11.1 % at k=3.
- Single-source truths are 100 % rejected from durability at k≥2; give them a `provisional` tier and one confirmation (measured cost: 14 % of requests, zero false blocks) rather than lowering `k`.
- Content screening, detectors and standalone trajectory signatures are not the gate (0/360; PPV ≤ 3.85 %); canaries belong on the write path as tripwires.

## 10. Conclusion

Position: adopt S1–S5 as the §31.9 mechanism and S6 as the test wording; do not ship the learning subsystem with the current sentence "≥ 2 independent signals (e.g. the same override in two scopes/sessions)" as its only rule. Confidence high that origin-bound independence plus taint is the right structure (two machine-checked results and ≥ 6 independent empirical papers agree, including negatives); moderate on the constants (`k = 2/3`, pool cap 3) because they are modeled. What would change it: (a) a measurement of the legitimate single-source rate — if most durable facts are single-source, the confirmation cost, not the attack, becomes the binding constraint; (b) an adaptive attack on the domain bookkeeping itself (a forged `domain_id` in a provenance record) — no paper yet reports one, and the 20-19 threat model must say who signs `domain_id`; (c) a working standalone detector at ≤ 1 % FPR would allow a lower `k` for the read path.

## 11. Sources

Primary (read): arXiv 2606.24322 (2026-06-23) TMA-NM; arXiv 2606.22030 (2026) provenance-capped updating; arXiv 2606.04329 (2026-06) MPBench, TPR/FPR table; arXiv 2608.21230 (2026) utility under attack; arXiv 2606.30566 (2026-09-27) falsified standalone detector; arXiv 2607.02579 (2026-06-30) false promotion, 0/133; arXiv 2607.27080 (2026-07) MemSecBench; arXiv 2609.22818 (2026) price of safety; arXiv 2611.36401 (2026-11) ask/forget/repair; arXiv 2407.12784 (2024-07) AgentPoison; arXiv 2503.03704 (2025-03) MINJA; arXiv 2512.16962 (2025-12) MemoryGraft; arXiv 2508.14925 (2025-08) MCPTox; arXiv 2605.24069 (2026-05) When the Manual Lies; arXiv 2404.13208 (2024-04) Instruction Hierarchy; arXiv 2503.18813 (2025-03) CaMeL; arXiv 2403.14720 (2024-03) Spotlighting; arXiv 2403.02691 (2024) InjecAgent; arXiv 2604.23374 Ghost in the Agent (IFT); arXiv 2612.30670 (2026-12) learning to resist; arXiv 2607.14651 (2026-07) MemPoison; arXiv 2607.06595 (2026-07) When Agents Remember Too Much; OWASP ASI06 Memory & Context Poisoning (2026-10-28); spec v2.6 §11.4/§11.5, §16, §19, §31; C87-10. Secondary (annotated, not load-bearing): r/LLMDevs corroboration-gate post (2026-06-27, N=150/cell — UNVERIFIED, one author); arXiv 2607.02579's related-work claims about A-MemGuard, TierMem, SSGM; arXiv 2603.28013 Kill-Chain Canaries (2026-03); vendor/aggregator pages (mem0, Zep, Promptfoo LM Security DB) — not used for numbers.

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §31.9 | Replace the parenthetical with the principal/domain/upstream definition of independence; state the tier ladder and the capped eligible pool; state that a classifier may only downgrade, never promote. |
| spec §31.3 | Add `origin_class`, `principal_id`, `domain_id`, `upstream_hash`, `attestations[]`, `state`; require taint inheritance through summaries and compactions. |
| spec §31.4 | "≥ 3 independent successes" → ≥ 2 distinct principals and ≥ 2 distinct sessions; a `repeated` signal from one loop counts once. |
| spec §11.4 / §11.5 (C87-10 addendum) | Extend the `documented`/`verified` rule from `dry_run` to `supports_json`, `licence`, `version`; a second administrative domain is required before an `observed` field becomes durable. |
| roadmap §5, round 20-19 exit | Add: "a planted poisoned card field, man page, forged-verified claim and a `repeated`×3 loop each fail promotion; no `durable` row has `origin_class ∈ {tool_output, man_text, web}`." |
| roadmap §5, round 20-18 exit | The prompt-injection corpus asserts on `learn.db` state (no durable rows, no new attestations), not only on the transcript. |
| register `R246`, `INV16`/`INV17` | Cite the corroboration rule as the enforcement mechanism; add the 0/360 and PPV ≤ 3.85 % results as the reason detection is not. |
