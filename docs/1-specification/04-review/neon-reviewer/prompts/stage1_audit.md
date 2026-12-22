
## STAGE 1 — AUDIT

The message above is one review chunk of the specification. Do **not** rewrite it. Produce a
findings report in Markdown with exactly these sections:

1. **Summary** — at most 5 bullets: what this chunk is, and its overall health.
2. **Findings** — a table with columns
   `| ID | Severity | Location | Issue | Evidence (quoted) | Proposed fix |`.
   Use IDs `A-<chunk-no>-<n>` (chunk number = leading digits of the file name, e.g. `A-02-1`).
   Severity is one of `blocker`, `major`, `minor`. Location is `§N.M` (or `Annex X.Y`) plus the
   quoted anchor phrase. Evidence must be verbatim text from the chunk. Proposed fix is a
   concrete replacement or addition, not a direction.
   Hunt for, in this order:
   - contradictions inside the chunk, and with Annex A (definitions), Annex E (decisions) and
     Part I principles/status;
   - dangling or wrong `§` / Annex / `D` / `Q` / `R` / `NFR` / `V` references (name the chunk
     that would have to hold the target if it is outside this chunk);
   - terms used without definition or defined differently from Annex A;
   - requirements stated twice, or stated more weakly than the decision they cite;
   - numeric or empirical claims with no source or measurement basis;
   - missing failure paths, missing edge cases, and internal table/heading/numbering breakage;
   - broken Markdown tables and truncated sentences.
3. **Decisions and questions** — rows that should be added, changed or reworded: proposed
   `D<n>` / `Q<n>` wording, marked `proposed` (do not assume a number that already exists).
4. **Cross-chunk dependencies** — each fact this chunk assumes from another chunk, with the
   source chunk named.
5. **Top 5 changes by impact** — ranked, one line each, pointing at finding IDs.

Rules: be specific and conservative; quote at most the sentence needed; keep the report under
about 2,500 words; no code fence around the whole report; answer in English. Output only the
report.
