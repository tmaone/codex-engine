# R1 — Consistency audit of the specification (v3.13), 2026-12-28

Method: `check_spec.py` (chapters, dangling refs, table rows), an id cross-check (every `D#`, `R#`, `Q#`,
`NFR#` reference vs the annex tables), and a scan of the status columns and protocol status lines.
Read-only; nothing edited in the spec.

## Result

| check | result |
|---|---|
| chapters | 1–36, all present, no gaps |
| broken table rows | 0 |
| `check_spec` bad chapters | 0 |
| `check_spec` bad subs | 4 — all **false positives**: §22.12, §23.7, §28.5, §9.13 appear only inside historical audit notes that *quote* the wrong refs (Annex T line 11081: "`§22.12→§16.12`"; Annex L line 11740: old `§23.7` refs; Annex M line 11711: "`§28.5` does not exist"; Annex N line 12051: "`§9.13` does not exist — renumbered to §9.3"). No action needed; reword only if the checker must be clean. |
| references to undefined ids | **D141–D167 (27), D170–D171 (2), D187–D188 (2) = 31 decisions** and **R7, R249–R263 (16) = 17 requirements** are referenced in the spec but have no row in Annex E / Annex B |
| source of the missing ids | all present in `01-analysis/requirements-register.md` (e.g. D141 line 678, R249 line 686, D187 line 783); the register is current, the annexes are not |
| stale statuses in Annex F | Q103, Q104, Q105, Q106, Q108, Q109, Q110 still say `open` although decided in 2-R82/2-R83/2-R85/2-R86; Q107 is genuinely open; Q95, Q98–Q102 open |
| Q rows | Annex F Q1–Q110 + Q106–Q110 present; Q1 present (the earlier "Q1 missing" was a text ref) |
| SR register | SR-01…SR-10 folded; SR-02 has a "revisit later" note; nothing open |
| protocols | 20–24, 27–28, 30–33: no `Status` line (the older protocol header style); 25, 29, 34, 35: draft; 36, 37, 38: folded (36 v3.8, 37 v3.10, 38 v3.12) |

## Findings and fixes

- **F-A1 (fold)** — add the 48 missing annex rows (D141–D167, D170–D171, D187–D188, R7, R249–R263) from
  `requirements-register.md` into Annex E / Annex B. Mechanical; ~0.5 d at the next edition (v3.14).
- **F-A2 (fold)** — update the Annex F status of Q103–Q110 (decided) with pointers to 2-R83/2-R85/
  2-R86 and the protocol sections; Q107 stays open. Mechanical.
- **F-A3 (hygiene)** — the four historical "bad sub" quotes: leave as history; note in the checker's
  docstring that Annex history mentions are expected false positives (or reword to `§22.12 (old)` with
  the number outside the `§` form).
- **F-A4 (protocol headers)** — protocols 20–24, 27–28, 30–33 lack a `Status:` line: add the standard
  header line (status + date + folded-in reference). Mechanical.

## Ids checked (counts)

`D`: 184 rows in Annex E (max D215; gaps listed above). `R`: 440 rows in Annex B (max ~R263, gaps above).
`Q`: 119 rows in Annex F. `NFR`: 93 ids referenced, all present in Annex C.
