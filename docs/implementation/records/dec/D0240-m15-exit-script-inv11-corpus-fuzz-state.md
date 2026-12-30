---
id: "D240"
type: "dec"
title: "M1.5 exit script (examples/m15-exit.codex: bin.ls -l → regex → sort(by=) → /\\.log$/ → set shell.fish.config.paths +=); INV11 corpus; parser fuzz state: 3 parse_lang defects fixed (seeds 36–38), no clean 1 h run yet; parse 600 s clean"
status: "agreed"
defined_in: "§J.1"
reason: "M1.5-RESULTS.md (ORD-117)"
refs: ["J.1", "8.7", "8.13"]
---

`examples/m15-exit.codex` (21 lines incl. shebang/comments): `args[0]` directory; `bin.ls(-l, dir).lines()` parsed by one regex into `{name, size}` maps; `sort(by = f => f.size)`; `/\.log$/` filter via truthiness of `re_match`; `set shell.fish.config.paths += largest.name` through the gate; prints the filtered names. The CLI test (`exit_script.rs`) asserts stdout, comments intact, the PATH line, epoch + snapshot, and `codex rollback` byte-identical restore (0.46 s). INV11 corpus (`tests/inv11.rs`, 9 tests): unbounded recursion → depth, `while true` → steps, loop/string/map heap bombs under a 4 096 cap, 20 ms deadline, deep expression nesting (`E_PARSE` "nesting too deep"), reasonable-program budget, run-twice determinism; 1.59 s wall. Fuzz: `parse_lang` three attempts (42 s / 73 s / 1 825 s; cumulative 1 940 s, capped at 3) each found one defect — block-wrapped redirect grouped into a map (`redirect_like` excludes Block/Map), single-param lambda shorthand dropped its annotation, unclosed param annotation spun on Eof (`Eof => break`) — all fixed, seeded (seed-36…38), regression-tested; **no single clean 1-hour run was achieved** (OPEN-ITEMS, M2 fuzz pass). `parse` 600 s clean (8.8 M runs); roundtrip proptest at 4 096 cases passed.
