# docs/design — the human reading edition

Everything a person needs to understand codex-engine: the specification grouped into five areas
(+ the annexes), the research that justifies it, and the overview.

- `00-overview/` — what the project is, why, the goals, the core ideas (chapters 1–5), the contents.
- `01-foundations/` — architecture, coherence, interfaces, service attachment, implementation notes.
- `02-graph-and-data/` — the data model: domains, planes, toolchains, the program surface, the knowledge root, capability accounting.
- `03-language-and-workspace/` — the language, intent, execution contract, the execution chain, the TUI, sessions, the agent surface.
- `04-knowledge-models-learning/` — recall, semantics/models, chains, scheduling, models & assets, learning, prompt synthesis, profiles.
- `05-operations-and-engineering/` — security, the write path, non-functional requirements, budgets, testing.
- `annexes/` — glossary, requirements, decisions, open questions, traceability.
- `research/` — the deep dives (2-R reports), with an index.

Each area has a `README.md` (a short tour), a `specification.md` (the reading text, generated from
`docs/implementation/spec/`), and a `research.md` (which dives belong here).

The normative source is `docs/implementation/`; this folder is generated from it and only the
`README.md` tours are hand-written. Pre-reorg material is in `docs/archive/`.

The mark and the brand assets live in `docs/assets/` — the symbol, the lockups, the favicons and
the OG card, with the usage rules in `docs/assets/README.md`.
