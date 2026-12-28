# CN-01 — Learned semantic compositions (concept note, 2026-12-28)

Status: **folded in v3.8 (§31.13)** — research `2-R87-learned-compositions.md`; protocol 36 v0.1; folded 2026-12-28
(`36-learned-compositions-protocol.md`). Two changes to this note from the research (F6, F1/F5):
(1) the context signature is a **captured** feature, never an LLM-inferred condition (an inferred
condition becomes a false constraint — RaMem); (2) **no learned allow** — approvals are corrupted by
fatigue (88–92 % act without asking after 20 approvals), so learned guards are deny/confirm only and
an allow is an explicit user grant (`codex learn pin`); no LC from untrusted text, no label from an
approval. Concept note kept for the record; the protocol is the design of record.

**Owner's words.** "bind the semantic linguistic compositions — textual, attributal, historical,
observations — to act as a lever; the extracts to be accounted for and learned and preferred with
usage and with contextual usage; these selected, learned, bound compositions may be provided as
consultations on the LLM interrogations and interactions, perhaps provide better and stronger cues
in the indexing or suggesting, and may act as a sort of contextual memory of things that had been
encountered — not broadly and inclusively like everything, but things that had been observed in the
past that were grounded in a particular context. These should carry a learning, and the learnings
shall be materialised via the compositions, where the learned compositions in turn act as a variable
dynamic contextual gate on future decisions — in the linguistic, LLM domain, or even the user and
REPL and TUI. They perhaps can become enablers for filtering, for constraining, perhaps for not
permitted allowances we had not foreseen in the past — subtle but learned and co-levering."

## What it is

A **learned composition (LC)** is a small, reversible, evidence-backed binding distilled from past
observation that couples four things:

| part | what it holds | example |
|---|---|---|
| **context signature** | where it applies: family, program/tool, domain, intent kind, slot kind, error class, root kind, time bucket | `family=macos, tool=brew, intent=package-upgrade` |
| **linguistic form** | the phrasing / extract: a word or phrase pattern, an attribute binding, a sequence of attributal values | `"clear the cache"` / `{field: "value_kind", → "enum"}` |
| **disposition** | what the learning does when context matches: hint weight, rank delta, default, filter include/exclude, guard allow/deny, lexicon entry, consultation text | `hint: "clear the cache" → brew cleanup (conf. 0.72)` |
| **evidence & life** | witnesses (journal step ids, transaction ids, outcomes), counts, confidence, scope, TTL, supersession | `3 accepts, 0 overrides, since 2026-12-01` |

It is **not** a fact and never overrides the resolver, the gate or a document: it is a *preference,
constraint or cue with provenance*. Same stance as §31: "a learned item is a suggestion with
provenance and confidence, subject to the same resolvers, validators and write gate as any other
suggestion."

## The lever: one object read in two directions

- **Interpretation**: phrase → structure. The same LC takes a phrasing the user actually uses in
  this context and binds it to a slot value, a capability, an intent, a field.
- **Generation**: structure → phrasing/suggestions. The same LC supplies ghost-text ordering,
  labelling, summary wording, the prompt consultation text, index cues.

And both are **gated by context**: an LC is active only when its context signature matches — a
dynamic, contextual switch (not a global bias). That is the "gate": it can **filter** candidates,
**constrain** proposals, **default** a slot, **hint**, or become a **learned guard** ("not permitted
here" — e.g. a tool that failed here, or an allowance learned from repeated pre-approvals).

## Where it sits in the existing architecture (§31)

§31 already has signals (§31.2), four stores (preferences, cases, recipes, statistics §31.3), a
contextual bandit (§31.5), journal compaction (§31.4) and the §31 gate. A composition is the
**cross-store, linguistic index over them**: stored as a `comp` table in `learn.db` (+ tantivy
sidecar), derived from cases/preferences and the journal; not a new universe, a new *view* that
binds language to disposition.

| where a composition is read | effect |
|---|---|
| §14 slot resolution | filter/exclude candidates; reorder after evidence tiers (never over evidence); fill defaults |
| §15 clarification | fewer asks (learned slot prefs), phrasing of the question |
| §25/26 recall + index | query-expansion lexicon; term/passage boost for this context; stronger cues |
| §27 chains / routines | suggest the chain that worked here (§31.4 recipes are the sequence-shaped LC) |
| §10/§34 capability router | "here, use X for Y" (`capability.py how` re-ranked) |
| LLM consultations | a bounded **consultation block** in the prompt: ≤ k items from matching LCs, with provenance and confidence, labelled learned hints — plus a post-check: outputs are validated against active guards |
| TUI/REPL | ghost text ordering, inline hints; guards show their reason with a one-click override |
| guards | a learned allow/deny constraint (the "not permitted allowances not foreseen"): shown, explainable, overridable — an override is a signal |

## How it is extracted

1. **Material**: the journal step record must carry, per step, (utterance / slot text, context
   signature, chosen resolution/action, outcome, signals) — §22 change: make the step record carry
   both the linguistic extract and the context signature so the deriver has raw material.
2. **Deriver** (idle CPU, compaction): cluster observations by (context_sig × form); candidate =
   (form, disposition) when it **lifts** over the base rate (e.g. same phrasing resolved to Y in
   this context ≥ n times, 0 overrides).
3. **Promotion gate** (§31 gate + eval): ≥ 3 witnesses (§31.4 recipe rule), no counterexamples,
   scope confined, held-out replay shows no harm → `proposed` → `active` (config
   `learn.compositions = auto | ask | off`). Everything is inspectable, exportable, deletable.
4. **Life**: TTL/decay per kind; demotion on failure (a failed witness demotes, as recipes);
   supersession by newer evidence (recency + confidence); `codex learn forget` deletes lineage.
5. **Evaluation**: held-out sessions — accept rate, clarifications per task, failures per task;
   a composition with a worse calibration than the deterministic baseline is not adopted
   (Brier test, as §31.5).

## Prior art to ground it (research round)

case-based reasoning (situation/action/outcome — already §31 cases); contextual bandits (§31.5);
memory-augmented agents (Voyager skill library, MemGPT, A-MEM / Mem0-style memory notes, ReMe,
Memp, Skill-Pro — the round-15 V308–V309 sources); lexical-semantic lexicons and query
expansion (our capability lexicon, 2-R80); retrieval cues/boosts. A B-round to survey what is
measured about *learning phrasings with context* (as opposed to ranking) — success rates, failure
modes (poisoning, staleness, over-gating), evaluation designs.

## Stakes (what to defend against)

- **Never a fact** — dispositions are hints/guards with witnesses; the resolver and gate decide.
- **Poisoning** — a signal from untrusted tool output is never a label (§31.9); scope confined.
- **Scope leakage** — project-level LC never silently becomes user-level without confirmation.
- **Self-confirmation** — an LC that produces the action and then the accept signal is circular:
  accept must be independent (user accept, postcondition pass), and exploration must remain
  (bandit ε).
- **Over-gating** — a learned guard that denies wrongly must show its witness and one-click
  override; false denials erode trust.
- **Privacy** — phrasing may carry paths/secrets: redact before storing; store patterns (hashed
  forms/embeddings where possible).
- **Drift / staleness** — TTL, decay, demotion on failure; versioned rows.

## Proposal — how to go about it

1. **B-round (research)**: prior art on *contextual linguistic memory* (what works, what fails,
   eval designs) → protocol 36 "Learned compositions" (draft) extending §31 and §22 (step record
   fields).
2. **Early, cheap instance**: the capability lexicon (2-R80) is already a hand-made LC
   (phrase → capability) — treat it as LC kind `lexical` and let it be the first thing the deriver
   can extend; measure on the 76-case capability eval + the 71-case runtime eval.
3. **Then**: preferences (bandit) → guards (needs real failures — later; §31 recipes/promotion
   rules apply).
4. **Evaluation harness**: held-out sessions replay (the dev/holdout split of the
   LINGUAL-cases-v2 and the runtime set) — success = fewer clarifications, fewer failures, no
   wrong guards.

Open: the name (compositions? learned compositions? contextual bindings), the k in the
consultation block, the auto/ask default, and whether a guard is ever allowed without an override.
