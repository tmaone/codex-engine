# Review round 6 — licence openness, and natural language as an endpoint

Given as one message after v0.6 was committed. Two things: a policy correction about licences, and
the **natural-language input**, described with examples, as a core feature. It closes by asking for
the NL feature to be researched thoroughly. Numbering continues at C49.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C49 | If no licence is mentioned, do not exclude — include in the decisions; do not exclude libraries, software, fonts, glyphs or anything just because the licence is not permissive; consider all options by default, especially the better ones, mention the licence explicitly, decide later how to alleviate it | A standing policy: **the licence is a column, never a filter**; every candidate stays in the pool with its licence; packaging (bundle / optional / separate / purchase) is decided per item in a licence register | **§4.3 new**; §15.18.1, §15.18.3 revised (exclusions removed); R105; D68 | §4.3 |
| C50a | The user keeps the luxuries — repl, autocompletion, environment transparency, binaries, graph traversal — as the default mode; NL is an additional endpoint for what is hard to state explicitly | NL is a **compiler**, not a chat, and not the default; `?` at the prompt is the escape | §18.1 | §18.1 |
| C50b | Examples: "move my recent (recency) photos I have downloaded (batch) to my photos [archive] (indexed location)" → `mv` or Photos.app import + trash; "index and organise the recently produced csv dataset in ~/data/project/dump according to json format, and by day / date / 1000 file chunks" → chains, piped or sequential | Nouns are **selectors answered by the graph** before any command is composed; verbs are capabilities | §18.3, §18.4 | §18.3 |
| C50c | Capabilities: tools missing → the package-manager constructs install them; present but unknown how to use → discovery; precision so commands deliver the intent | **ensure** and **learn** are plan steps; candidate tools per capability with dry-run/undo/verify facts | §18.4 | §18.4 |
| C50d | Configuration options, env vars, switches, surrounding attributes; modelling the outcome, knowing if achieved and how well, recovery, dry-run, transaction registration | Typed plan: pre/post-conditions, env resolved from planes, dry-run per step, undo per step, risk class, txn registration | §18.5–18.6, §18.9 | §18.5 |
| C50e | Agents use it too, structured; LLMs burn tokens over filesystem traversal, reads, markdown parsing; enable the capability, enumerate candidates, supply the discovered means | `intent.plan/run/verify/report`: structured evidence, bounded, grants decide | §18.8 | §18.8 |
| C50f | Dedupe example: an LLM loop lists, hashes, uploads names and can pick the wrong folders; the system installs the deduper, enumerates, provides the discovered details | Capability `dedupe.files`; size → partial hash → full hash; hardlink-or-trash; the LLM states intent and reads the report | §18.8 | §18.8 |
| C50g | "Doable on this host by any means" — known, partially known, unknown until proven; full background search of components; open to anything, exclude nothing up front | Feasibility is the planner's first duty; three-way resolution table; report "cannot" with what was tried | §18.2, §18.4, §18.7 | §18.4, §18.7 |
| C50h | Grounded, not open-ended: constructs resolve to host/user things; bottom line: "do this and that, if that fails do that instead and report what was done", delegating operations to the framework | Bounded domain (§18.10); fallback branch + report; one transaction | §18.5, §18.7, §18.10 | §18.10 |

## Positions taken that you may want to overturn

1. **`?` is the syntax**, not a mode switch: a line that is a dotted path, a switch table or a
   boolean never goes to the planner (§18.1). `:ask` and the palette are aliases.
2. **The plan is a DAG of typed steps, not a shell string.** Pipes become chains; a shell step is
   declared with `"shell": true` only when a tool has no argv form (§18.5).
3. **Installs are steps in the same transaction** (with their own dry-run, consent and uninstall),
   not a preamble — so "the tool was missing" is visible in the report and reversible (§18.4).
4. **Postconditions are computed from the same cells the plan was built on** — a plan is verified
   when they pass; a partially applied plan is its own state (§18.6).
5. **Questions are rationed**: ask on irreversible ambiguity; assume reversible defaults and print
   the assumption in the dry-run (§18.7).
6. **The agent's evidence is structured and capped** — counts, bytes, a sample — because the point
   of the endpoint for agents is to stop paying for exploration (§18.8).
7. **Licence policy is global** (§4.3): one paragraph that governs every table in the spec; a hard
   limit only on *bundled* distribution compatibility, with optional/separate/purchase routes for
   the rest.
