---
id: "D286"
type: "dec"
title: "`pkg.search` offline text search (name exact 3.0, prefix 2.0, contains 1.0, summary 0.5, category 0.8; normalised 0..1 → fit; all managers by default; --manager limits; source named; fit + ranker with redistribution); pkg.default (macOS brew, Debian apt, Arch arch, Alpine alpine, NixOS nix, fallback first available); M8.0 sign-off: all five Annex D criteria PASS; R161–R173 with honest partials; seed --check PASS"
status: "agreed"
defined_in: "Annex D"
reason: "M8.0-RESULTS.md"
refs: ["13.5", "13.6", "13.9"]
---

Search text match scoring table recorded; pkg.default detection table (macOS brew, Debian apt, Arch arch, Alpine alpine, NixOS nix, fallback first available); M8.0 closed 2026-12-30: 862 tests; tests/M8.0-EXIT.md (Table A 6 criteria + Table B R161–R173 with partials: Debian/Arch/Alpine/Nix seed-only on macOS, casks optional, analytics 0 in seed, counter-offer evidence, search CLI, default manager table; smoke block; known limits); benches/M8.0.md (brew 16841/22.8s, nix sweep 114838/2.8s, search 3ms warm, classify 5ms, seed shas); seed --check both PASS (types sha 3b3f7bfc..., pkg sha 4ede86ec...). Carried: Debian/Arch/Alpine/Nix seed-only, casks optional, analytics 0, Nix no popularity, specialisation parent→child, STOP_WORDS, CI no analytics, nix search tradeoff, M6 job ledger.