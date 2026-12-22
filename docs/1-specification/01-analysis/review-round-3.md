# Review round 3 — memory and the look of it

Given as one message, after v0.3 was pushed. It opens with a standing instruction and then makes
nine points: two about memory (a session journal), and seven about the workspace's visual design.
Numbering continues at C24.

**Standing instruction (applies from here on).** *Fan-out research, deep research and evaluation
are standard for every round without being asked.* Every round from now on is answered with a
research annex and host probes where they mean anything. Recorded in §1 and in `CONTRIBUTING.md`.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C24 | Sessions that capture REPL and agent interactions, detailed, annotated, retrievable, searchable a posteriori; intermediate steps kept; harness-like but self-sufficient; loadable into memory for agent retrospection and user reflection | A journal of **steps**, not a chat log; actors user/agent/system; sessions are cells | **new §16** (11 subsections); R57, R66; D43, D45; NFR23–NFR24, NFR29 | §16.1–16.2, §16.9–16.10 |
| C25 | Store as `.session` files; reluctant about a database as the source of truth; in memory, async flushes; on finish the file stays and can be fetched | Files are the truth; the index is a cache; flush is batched, fsync at commits | §16.3, §16.5; D40–D42, D44 | §16.3, §16.5 |
| C26 | Preamble with index/tags/topics/semantic annotation so a query filters by date, actor, location, contents — load preambles, then load into memory | The **card**: fixed 8 KiB first line, rewritten in place at close; filters never read records | §16.4, §16.7; R59–R60 | §16.4, §16.7 |
| C27 | Sessions as the fourth find category; `bi`→`bin.`, `pa`→`path.` completion bringing the context in | Four sections; namespace-prefix completion with context filtering | §15.9 rewritten; R61, R65 | §15.9 |
| C28 | Statusline: cwd bottom-left after the state glyph; tree counts with symbols (eza-like), dir sizes, .git; right: kernel, pkg resolution (toggleable), clock, session, process tree with child counts and CPU sums, fs usage, queues — concise, snappy | Bottom = place + system, top = session + alerts; segments declare bar/zone/priority | §15.7 rewritten; R67–R68; D47 | §15.7 |
| C29 | No aux info in the pane; instead an echo per submission: time/path/process, output slightly indented | Echo block with `#step`, duration, exit; compact/full/off | **new §15.15**; R71; D50 | §15.15 |
| C30 | Symbols honest, no coloured icons; professional, minimal, futuristic; ASCII-level glyphs, modern bars/animations | Monochrome Unicode + ASCII profile; glyph table; spinner only while running | **new §15.13**; R69 | §15.13 |
| C31 | Visual appeal of borders for widgets/popups/questions/bars; the Plan 9 screenshot as a hint; save the image in docs | Border token set with presets; Plan 9 as reference for frame, tab, flatness, overlays; image kept in `docs/1-specification/03-inspiration/` | **new §15.13**; R70; D48 | §15.13, `docs/1-specification/03-inspiration/` |
| C32 | Histograms attached to processes/metrics: cpu total/per-core, memory, disk, network, gpu; a docked pane dropped but evident until closed | Dockable metric widgets fed by `@hist` rings; three views; sampled only while visible | **new §15.14, §15.14.1**; R72–R73; D49 | §15.14 |

## Positions taken that you may want to overturn

1. **One file per session, and a fixed-size card.** A JSONL file cannot grow its header; the card is
   an 8 KiB slot written at open and `pwrite`n at close (D42). The alternative — a sidecar
   `<id>.card.json` — was rejected because the card would no longer be *in* the session file.
2. **Session files in the state dir, not the project.** Date-partitioned under
   `~/.local/state/codex/sessions/`, with project-local `.codex/sessions/` as an opt-in (D41, Q25).
   Your message allowed either; this is the one that does not put user history in a git repo.
3. **Sessions are cells, and the find modal opens rather than dots them.** D45: `session.<id>` is
   addressable like anything else, but `Enter` on a session opens a session pane; the dot grammar
   applies to bins/configs/paths.
4. **Capture is full by default for your own session, `meta` for third-party agents** unless they
   hold `sessions.read` (D46, Q26). "Agent retrospection" is what makes this worth having, and it
   is also the biggest leak surface — so it is a grant, not a default.
5. **Bars: two, with a grammar.** Bottom-left starts at the state glyph and ends at `git`;
   bottom-right is the machine; the top bar is the session. Every segment carries `bar`, `zone`,
   `priority` as data, so a single-bar layout is a config away (D47).
6. **Glyphs: Unicode-first with an ASCII profile**, not ASCII-only. You asked for "the level of
   ASCII symbols"; braille/block cells for bars are what makes it look modern, and the ASCII
   profile is the promise for terminals that cannot show them (D48).
7. **Metric rings are memory, not journal.** Samples are not persisted and not written to the
   session (D49, Q32); a reopened session shows a fresh histogram.
8. **The border default is `single` with a heavy focus frame**, `double` for modals, rounded for
   popups — the ASCII profile reduces all four to `+-|` (Q30).
9. **`#step` in the echo is the session's `seq`** — so the echo line and the session record are the
   same object seen twice (D50).

## What was not touched

§5–§14, §17–§20 of v0.3 apart from renumbering (§16–§22 → §17–§23) and the cross-references the
new chapter forced (§15.6 pointers to `@hist`, §17.5 secrets, §23 traceability).
