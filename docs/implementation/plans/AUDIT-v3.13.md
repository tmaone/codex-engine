# R1 — Consistency audit of the specification (v3.13), 2026-12-28 (revised)

Method: `check_spec.py` (chapters, dangling refs, table rows), an id cross-check (every `D#`, `R#`,
`Q#`, `NFR#` reference vs any definition form — table row `| D141 |`, bold `**D141**` / `**D141.**`,
round blocks), and a scan of the status columns and protocol status lines. Read-only.

> **Revision note.** The first pass counted only table rows in Annex E/B and reported 48 "missing"
> definitions. That was wrong: the rounds 16–21 ids are defined as bold paragraphs / round blocks in
> later annexes. This second pass accepts all definition forms; only one id remains genuinely
> undefined, one requirement is missing from Annex B, and one id is duplicated.

## Result

| check | result |
|---|---|
| chapters | 1–36, all present, no gaps |
| broken table rows | 0 |
| `check_spec` bad chapters | 0 |
| `check_spec` bad subs | 4 — all **false positives**: §22.12, §23.7, §28.5, §9.13 appear only inside historical audit notes that quote wrong refs (Annex T "`§22.12→§16.12`"; Annex L old `§23.7`; Annex M "`§28.5` does not exist"; Annex N "`§9.13` does not exist — renumbered to §9.3") |
| ids defined (robust check) | D 212, R 341, Q 110, NFR 93 — all NFR present |
| ids referenced, **not defined** | **D170** (one reference: §34 capability table row `resolve-intent`, "the D170 option resolver"); **R7** (one reference inside a historical audit row "Remove nonexistent R7 (or restore in Annex B)"; the register defines R7 — lazy loading of config corpora, binding T3, P0) |
| **duplicate id** | **Q1** is used twice: a question table (line 369, "How does a routine capture an arbitrary binary…") and Annex F (line 10850, "Captured binary or native implementation?") — two different questions under one id |
| stale statuses in Annex F | Q103, Q104, Q105, Q106, Q108, Q109, Q110 still say `open` although decided in 2-R82/2-R83/2-R85/2-R86; Q107 genuinely open; Q95, Q98–Q102 open |
| SR register | SR-01…SR-10 folded; SR-02 has a "revisit later" note; nothing open |
| protocol headers | no `Status` line on 20–24, 27–28, 30–33; 25, 29, 34, 35 draft; 36, 37, 38 folded (v3.8, v3.10, v3.12) |
| source-of-truth drift | the requirements register has its own R-numbering for some rows (register R247 = licence manifest vs spec R247 = memory governor) — the **spec numbering is authoritative**; the register is analysis, not to be merged by number |

## Findings and fixes

- **F-A1 (needs a decision/quiet fix)** — **D170** undefined: find the intended decision (2-R73/2-R78
  capability accounting) and define it, or renumber the reference; **R7** restore from the register
  into Annex B (binding T3, P0); **Q1 duplicate** — renumber one of the two (Annex F is the canonical
  question list).
- **F-A2 (fold)** — update Annex F statuses for Q103–Q110 with the answers (2-R82/83/85/86) and
  keep Q107 open; pointers to the protocols.
- **F-A3 (hygiene)** — the four historical "bad sub" quotes: leave as history (the checker may note
  that quoted old refs are false positives).
- **F-A4 (fold)** — add the standard `Status:` line to protocols 20–24, 27–28, 30–33.
- **F-A5 (note)** — Annex B/E tabulate most requirements/decisions thematically; the round-16..21 ids
  live in round blocks. Not a defect; a cross-link index would help.
