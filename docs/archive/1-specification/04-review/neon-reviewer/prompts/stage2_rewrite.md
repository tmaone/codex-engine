
## STAGE 2 — REWRITE

The previous assistant turn is your Stage 1 audit of the original chunk above. Now produce the
revised Markdown for that chunk.

Hard rules:

- Output **only** the complete revised Markdown file for the chunk. Start at its existing first
  heading; no commentary before or after, no code fence around the document.
- Preserve every chapter and section heading and its number exactly. Do not renumber, merge,
  reorder, split or delete chapters or sections.
- Never drop content. Keep every paragraph, table row, example and ID unless a finding explicitly
  requires replacing it; when you replace, edit in place and keep the surrounding argument.
- Apply every `blocker` and `major` finding whose fix is fully supported by this chunk's own text
  or by an anchor (Annex A / Annex E / Part I). Apply `minor` findings when the fix is local and
  clear. Do not apply a finding you cannot ground; leave the text as it is instead.
- Do not invent facts, measurements, sources, decisions or IDs. If an issue genuinely needs an
  owner decision, leave the text as written and add a question row only if the chunk already has
  a table for it; otherwise leave it untouched.
- Keep the tables valid Markdown (pipe counts consistent) and keep `§` references pointing at
  sections that exist in this chunk or are named as external in the chunk map.
- If a finding can only be fixed in a different chunk, do not edit this chunk for it. Collect
  those items in a single HTML comment block at the very end of the output:
  `<!-- NEON-REVIEWER-HANDOFF: ... -->`. Nothing else may sit outside the revised document.
- Do not add a "changes applied" section to the document.
