---
id: "SR-08"
type: "sr"
title: "Prompt synthesis engine (draft \u00b7 open; consultation given 2026-12-28)"
status: "folded"
since: "v3.10"
---

**Owner's words (summary, verbatim fragments).** "first class citizen, main feature and enabler … the
mechanics and mechanisms for prompt synthesis … a mechanism that depending on different characteristics,
functions, contexts, criteria in general, shall be able to synthesize prompts from all available sources —
mainly graph-drawn but also learnings-drawn, grounded-drawn, acquiring-drawn and virtually everything
drawn … including chains, chain synthesis, chain compositions, semantic compositions … that synthesizes
the corresponding prompts to be delivered to the LLM and, according to the instructions, gets the
outputs. There may need to be a sort of default codex-engine preamble … the instructional preamble —
is it artifact selection? is it chain elements and nodes selection or preference? is it capability
selection and resolution? is it necessary config options or envs … assembly? … generalize to accommodate
all possible instructional sets … the inputs: gated, limited, preferred, learned, suggested, advised
sets … preconditions … and the posteriori conditions or criteria … (in the prompt, mostly textual and
linguistic) … a complete and systematic, system-wide prompt synthesis engine and management platform
that can take inputs and produce the prompts structured … to interface with the LLM."

**Consultation (parent, 2026-12-28) — the synthesis of the response:**
- A **prompt plan** = a pure function of `(mode, context_sig, inputs)` producing a fixed-order block
  sequence: preamble (base + mode) → directive → output contract (schema + grammar id) → evidence packs
  (cited, budgeted) → constraints (hard deny / allow / allowed sets) → hints (learned compositions,
  k ≤ 3) → examples → acceptance criteria (postconditions written as criteria) → question. Precedence
  stated: constraints > preamble > directive > hints > evidence; untrusted evidence is data, never
  instruction.
- **Modes** are a closed registry of task frames (intent & slot resolution §15; capability selection &
  resolution §34; artifact selection; chain element/node selection §27; config/env assembly §10/§16;
  summarisation/synopsis; extraction P-*-v3; explanation/why; repair after postcondition failure;
  consultation §31.13.6) each with id, version, schema, budget, model rung (2B/4B) and eval-gate state.
- Existing material it must absorb: the extraction prompts P-*-v3 (protocols 23/26), the evidence pack
  (anchor-first, fields, ≤ 3 ledger claims, ≤ 450 tokens), the role+task preamble result (2B standard;
  role-only harmful; system-context sentence dropped — Edition 3.3), grammar-constrained output
  (llguidance, §30.5), the consultation block (§31.13.6), secret redaction (§19.5/§22.6), the journal
  step record (§22).
- Missing: no single protocol for assembly, budgets, determinism (canonical prompt text → hash →
  recorded), versions, eval gates per mode, injection demarcation, preamble library.
- Plan: (1) a deep research B-round (programmatic prompt ensembles: DSPy/GEPA/TextGrad; prompt
  template/versioning practice; context engineering & budgets; lost-in-the-middle; few-shot selection;
  prompt injection defence — spotlighting, delimiters, data marking; grammar-constrained decoding);
  (2) protocol **37 Prompt synthesis**; (3) a new chapter §35 in the spec + `prompts/` root folder for
  the preamble/packs and `schemas/` for the prompt contract; (4) evaluate on eval60/eval150 + the
  LINGUAL dev/holdout; the default preamble is a measured artifact, not a guess.

**Open questions for the owner.** (a) internal-only v1 or also user-visible ("why this prompt")?
(b) one base preamble + mode directive, or per-mode preambles? (c) prompt language fixed English or the
user's language? (d) which modes in v1? (e) record the full prompt in the journal or a digest + section
hashes? (f) budgets set by whom (config table per mode)?

**Owner's answers (2026-12-28).** (a) **user-visible in v1** — user-facing default usage and feature
set, and also for agents interfacing with codex-engine. (b) one **base preamble + mode directive**.
(c) prompt language **English**. (d) start with the **six modes**: extraction (P-*-v3), intent/slot
resolution, capability selection & resolution, chain synthesis, summarisation, consultation — more
modes as discovered. (e) record **digest + section hashes** by default; optional full interaction
storage if the user opts in. (f) budgets — "I don't know, needs to find out" (research).
Additionally: **the ultra model joins the ladder as an optional step** — when present/usable it can be
utilised; the ladder stands at 0.8B light (provisional) / **2B standard** / **4B thorough** (the
stable assumption) with reasoning levels **high / extra-high (max)** where available; ultra is used
when its availability can be estimated. Research to follow: deep fan-out.

**Status.** folded in v3.10 — §35 Prompt synthesis (six modes, ten blocks, budgets, contracts, gate); §32.8 ladder ultra optional + reasoning high/xhigh; §22.2 prompt record. Research `2-R88`, protocol 37 v0.1. Open decisions listed in §35.11 (budgets to measure, preamble v0, store_full default).

---
