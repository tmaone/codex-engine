# Review round 5 — configuration planes, themes, glyphs everywhere

Given as one message after v0.5 was committed. It has three parts: a 25-theme target with an
aesthetic stance; "use Unicode glyphs extensively, everywhere they make sense"; and a new view —
the **multi-context view** over configuration planes, with per-binary environment discovery. It
ends by announcing that the next message is about the NL core, after which the owner will review
and comment. Numbering continues at C42.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C42 | Themes: target ~25 total to cover ~90% of preferences; not the most-starred but the most visually appealing — softer colours, pastel palettes, uniform distributions, coherent, professional, minimal, plus neon tones from the inspiration photo (Tron, futuristic); stars are a soft constraint | Curated set of 25 in five families (core, light, pastel, neon, minimal) with an explicit rubric; the star metric demoted | §15.18.3 rewritten; R91–R92; D59 | §15.18.3 |
| C43 | Explore and use the Unicode character sets extensively for fine-detailed glyphs — symbols, icons, notations, everywhere in the TUI; timestamps, logging, pretty logging, session/repl display, process panes, "virtually everywhere" | A **glyph grammar** for every place a rune can carry meaning, with the width-safety rules; not decoration | §15.13.3 new; R93 | §15.13.3 |
| C44 | Two views to be incorporated; the first is a **multi-context view**: the configuration tiers and their transitions — system-level defaults, user level, program level, each inheriting / amending / complementing / altering / superseding the previous | The **planes** model: a value is not one thing but a chain | **new §17**; R94–R96; D60–D61 | §17.1–17.3 |
| C45 | Extend to the daemon's env set, the per-session repl env inherited from the daemon, the agent plane — inherit but also add/modify/set/unset; in the workspace view one should be able to configure one's own environment **and select other environments** (an agent's) to inspect or alter | Planes are objects: `system, user, program, daemon, agent, shell, bin, session`; any of them can be selected in the view | §17.1, §17.4, §17.6; R95–R96 | §17.1, §17.6 |
| C46 | The view's UX: left sidebar of environments; main pane the variables as they become available; `system` first and immutable; `user` mutable; tab into the pane, ↑↓ to the value, Enter to edit, permitted value list or free text, Enter to set; save shortcut; undo/redo | The **plane view**: sidebar | tree pane | edit modal, with staged edits, old‖new and sameness marks | §17.6, §15.16.5 (views); R97–R99; D62 | §17.6 |
| C47 | Per-binary and per-shell env definitions: shells have their own, and each binary can have its own; sources — `strings` or better, man pages and `--help`, and NL inference stored in a dictionary; pre-identify standard binaries (package managers, terminals, shells, toolchains); user additions; secrets; pair the discovery with the switches/options discovery | **Per-binary env discovery** as a discovery card kind (§13.1) next to switches; curated seed + man + `--help` + strings + runtime + inference, merged with confidence | §17.5, §13.1, §13.7; R100–R103; D63–D64 | §17.5 |
| C48 | Itemised root-tree-style bulleted tree aesthetic; a pronounced centre-foreground stylised modal pane on modifying a variable, accounting for list items or free text, value on the right, visually declared sameness/changeless | Tree rendering with the §15.13 glyphs; edit surface as a centred modal with a two-column old/new and explicit state marks | §17.6; R98 | §17.6, §17.2 |

## The second view

The message is explicit that there are "two views" and that the first is the multi-context view;
the second is not described here. It is recorded, not invented — Q41 asks whether it is the
natural-language view announced for the next message.

## Positions taken that you may want to overturn

1. **Planes are ranked, and the rank is fixed**: `system → user → program → daemon → agent/shell →
   session → bin` (a binary's documented defaults sit *below* every set value: documentation, not
   configuration). Each variable reports five states — `inherited`, `added`, `amended`,
   `superseded`, `unset` (D61).
2. **The program does not edit OS-level environment behind your back.** A write to the user plane
   is a file plan (shell rc, `~/.config/environment.d`, a LaunchAgent plist) or a `launchctl
   setenv` call — the second needs explicit consent because it changes GUI apps too (D64, §17.4).
3. **The view never shows secrets.** `@secret` variables show their names, their plane, and a mask;
   "reveal" is a one-key action that is recorded in the audit log (§17.7).
4. **Per-binary env facts are a dictionary, not a guess at every launch**: a card in the index
   (§13.1) with `source ∈ {curated, man, help, strings, runtime, inferred}` and a confidence; the
   view shows the source so a wrong guess is visibly a guess (D63).
5. **25 themes, measured**: 18 dark and 7 light; by character 6 classic dark, 5 neon, 4 minimal and
   7 that touch the pastel register; the star count is reported but not the ranking (§15.18.3).
6. **Glyphs in data, not only in chrome**: timestamps, durations, exit states, tree bullets, log
   levels, session steps, process rows each get a glyph from a fixed grammar (§15.13.3) — and it
   degrades with the tier.
