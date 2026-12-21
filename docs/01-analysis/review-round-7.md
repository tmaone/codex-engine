# Review round 7 — toolchains, and the grounding layer that is not an LLM

Given as one message after v0.7 was committed. It states, as requirements, two things round 6 left
implicit: (1) the natural-language endpoint must rest on an **intermediate grounding layer** built
from the program's own graphs, cells, DAGs, ASTs, paths, histories, configs, envs, tools and
toolchains — *not* on an LLM that can write bash; and (2) that layer needs a **toolchain model**
(named enablement layers, from the OS userland through package managers to extension sets) and a
**learning mechanism** that acquires and grounds tools as they are needed. Numbering continues at
C51.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C51 | Intermediate grounding layer, not the LLM; a **toolchain** is set-oriented enablement; system-level first (`darwin-`, `linux-`), package-based second (`-nix`, `-brew`, `brew+nix`, `-apt` …), extensions third (`-ext[…]`); name it well and keep it, because extensions become capabilities for agents and language | A toolchain is a named, ordered set of layers and a cell; a **grammar** for its id; the eight Linux distro families plus docker | **new §19** (7 subsections); R119–R123; D78–D80 | §19.1–19.2 |
| C51b | Baseline: curate a sensible, robust, high-performing toolchain; anything above is an extension set that defines further capabilities per family | Baseline = curated floor over `system`; extensions are TOML families declaring tools + capabilities | §19.1, §19.3; R124 | §19.3 |
| C52 | Resolve to tools that deliver; what is already available (system + package); what can become available — discover, fetch, auto-capture attributes from man/`--help`, assert them in the graph so they are describable and invokable | The grounding pipeline: discover → acquire → probe → extract → assert → annotate; a tool card per binary with provenance and confidence per field | §19.4; R125–R126; D81–D82 | §19.4 |
| C52b | Maintain lists of fetched artifacts for later cleanup, if asked | Artifact records + `toolchain gc` / `lock`; only program-installed things are removed | §19.6; R127; D83 | §19.6 |
| C52c | A **learning mechanism** glues learning/semantic/linguistic work: defaults present, discover/acquire/map/ground/analyse, accumulate into graph/AST, capabilities become available | The learning layer: seed at first start, grow on demand, invalidate on version change; index annotations | §19.5; R128; D84 | §19.5 |
| C52d | Do not rely on an LLM; we do not want a slim model that writes bash; we want capabilities from our own structures; annotations so semantic indexes/ranking work; a small model is an option but must be bounded | Model is optional, parses sentences only, proposes fields never commands; deterministic extraction first | §19.5; R129; D85; Q57–Q59 | §19.5 |

## Positions taken that you may want to overturn

1. **The id grammar** is `<platform>[-<distro>]-<pkgset>[-ext[a,b]]` — `darwin-brew+nix-ext[data]`,
   `linux-debian-apt`, `linux-nixos-nix`, `linux-docker-apt`; `sys` alone for no package manager.
   `ext[...]` sorted, id stored not recomputed; the lock is separate (§19.2).
2. **The baseline is a curated floor, not everything** — the modern-CLI catalogue of §9.7 is its
   source, and an extension is the route to a bigger set (D79).
3. **The system layer is platform-specific and says so** — BSD vs GNU vs BusyBox divergence is part
   of the card (D78).
4. **The model may parse, never compose.** Deterministic extractors first (man tree, `--help`,
   completions, tldr); a model's proposal is `inferred` and low-confidence, validated like any
   field; no model is needed to build a plan (D85, Q57).
5. **Artifacts are tracked** — what the program fetched, from where, how big, under which licence,
   by which intent — so `gc` can remove exactly its own and nothing else (D83).
6. **Grow on demand, not by crawl**: first start probes the system layer only; everything else is
   acquired because a capability was asked for (D84).
