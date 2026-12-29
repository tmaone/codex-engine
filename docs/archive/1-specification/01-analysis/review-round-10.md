# Review round 10 — the file-type universe and the package catalogues

Given as one message after v0.10 was committed. It points at two a-priori sources: the MIME type
systems (to seed at build or read at runtime, so the program knows the surface of possible files
and the tools that serve them), and the package catalogues (Homebrew's formula list, the
distribution indexes) as a rich semantic resource — with popularity signals to rank parallel
candidates, classification into intents, and Nix as a declarative resource we may offer to
install. Numbering continues at C58.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C58 | MIME types exist; use them as a superset, seeded at build or read at runtime or both; recognise files per OS; ground filetype → semantics → tools | The **file-type universe**: IANA, shared-mime-info, macOS UTIs, libmagic, linguist, mime-db merged into one type record, seeded at build and refreshed at runtime | **new §21.2–21.4**; R161–R164; D101–D103 | §21.2–21.4 |
| C59 | How to obtain, capture and maintain the mappings — descriptions, constructs, switches, options — for grounding, semantic indexing, retrieval | Type record carries provenance per field; the catalogue records carry descriptions and constructs; §19.5 annotation applies | §21.2, §21.5, §21.7; R165–R167; D104–D105 | §21.5 |
| C59b | Homebrew's list of all packages with brief and extended descriptions and characteristics (shell functions, completions, services, default paths, config inputs); distro families likewise | Ingest each manager's index exactly as published: Homebrew formula.json/cask.json, nixpkgs meta, Debian Packages/Sources, Arch db, AUR, Alpine APKINDEX, Fedora, openSUSE, Gentoo | §21.5; R165–R166; D104 | §21.5 |
| C59c | Classify and tag by intent and function; further sub-classify; use our NL components and semantic indexes; surface tools the user did not know existed; several candidates serve the same purpose (dupe finders) with pros and cons; some clearly better | Popularity as a dated field with a source (brew analytics, popcon, pkgstats, npm/pypi/crates, stars), normalised within ecosystem; ranking combines fit, popularity, maintenance, licence, size, probe facts | §21.6–21.7; R167–R168; D105–D106 | §21.6 |
| C59d | Telemetry existence differs across families; research what exists | Table of what exists per manager; caveats (opt-outs, lag, opt-in) | §21.6; R167 | §21.6 |
| C60 | Nix: its package base, isolated environments, profiles, and most importantly the declarative, functional definitions as a rich NL resource — derivations, functions, captured meta — for grounding, ranking, indexing, populating paths, configs, locations, envs; counter-offer full capability enablement by installing Nix sanely and non-invasively | **Nix as a declarative resource**: meta, outputs, files (nix-index), position, options (NixOS/home-manager) as config knowledge; a consented, reversible install offered once; declining leaves everything working | **§21.8**; R169–R171; D107–D108 | §21.8 |
| C60b | Research deeply and fan-out; excellence | Three annexes (file types; catalogues; Nix) | `docs/1-specification/02-research/*` | — |

## Positions taken that you may want to overturn

1. **Seeds are built in, refreshed from the local OS** — the binary carries a compiled seed of the
   merged type universe and the catalogue schema; the runtime reads what the host actually has
   (D101).
2. **Content before name**: magic → UTI → MIME-by-extension → unknown; disagreements are shown,
   never silently resolved (D102).
3. **One type record per MIME**, with provenance per field; `type.<mime>` is the join to language,
   view, tools and capabilities (D103).
4. **Popularity is a field with a source and a date**, normalised within its ecosystem, never a
   bare number (D106).
5. **Classification uses our capability vocabulary** as the intent taxonomy; annotations are
   derived from the catalogue text with our existing semantic layer (D105).
6. **Nix is offered, not required**: one consent, reversible install, recorded as an artifact; the
   catalogue still works from the manager in use if declined (D108).
7. **The user's unawareness is a design target**: candidates for a capability are surfaced with
   pros and cons, not only the tool the user named (D106).
