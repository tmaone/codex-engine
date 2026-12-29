# Foundations and architecture

How the system is put together and what stands under everything else.

- **§6 Architecture** — the one-page picture: the daemon that owns the live state; the graph; the
  clients (CLI, TUI, MCP); the layers of the write path.
- **§9 Coherence** — how the graph stays true to the disk: epochs, watchers, staleness.
- **§17 Interfaces**, **§18 Service attachment and updates** — the surfaces and how the service is
  installed, upgraded and handed over.
- **§29 Implementation notes** — the crates, the performance budgets, the testing strategy, the
  constraints on the build.
- Annex D (milestones) and K (how to read the document) are the map of the build order.


Files: `specification.md` (reading text, generated), `research.md` (related dives).
