## Annex K — Status and how to read this document

> **In brief** — *Concept:* the document's own contract: version, provenance marks, ID scheme, how to review, which chapters are reviewed · *Basis:* review rounds C1–C64 and the verification log V1–V250 · *Stance:* cumulative versions; a new file per round, never an edit in place · *Implementation:* numbering and table checks are run by a script at build time; the register holds the wording of every requirement · *Edges:* the review frontier is §C, §9–§25 and §19–§J

This is **v2.6, Edition 2.6**: the whole of Editions 1–1.2 re-cut into the four parts the project
asks for — **I Conception** (what and why, the core ideas), **II Architecture** (the design and
its choices), **III The system end to end** (one request, the workspace, the journal, the agent),
**IV Implementation and algorithms** (the write gate, recall, semantics and models, chains,
scheduling, implementation notes) — with the ledgers in Annexes A–M. Nothing from v1.2 is
dropped: every chapter moved with its text, and a chapter's number changed to its place in the
new order (Annex G maps old to new). New in this edition: **§7.14 the root taxonomy** (`sys` is
the root domain), **§5 the core ideas**, **§20 the chain end to end**, **§23 the agent surface**,
**§26 semantics, fusion and the models**, **§27 chains**, **§28 scheduling**, **§29 implementation
notes**. Unreviewed chapters: §C, §9, §25, §I, §J (Annex K). Read §1, §5, §20, then Annex E and F.

Round 1's to round 10's change tables are in v0.2–v0.11 §K and `CHANGELOG.md`; they are not
repeated here. From v3.6 on the edition's own change table is §1's `What changed in vX.Y` block
and its record annex; v3.7 is at Annex U.

**Research by default.** From round 3 on, every round is answered with a fan-out research pass —
independent surveys plus verification against primary sources or host probes — usually two or
three passes — and the result is an annex in `02-research/` before the specification is revised.
It is not requested per round.

Three provenance marks are used throughout, and nothing in the document is unmarked:

| Mark | Meaning |
|---|---|
| **(binding Tn)** | the user asserted or chose this in turn *n* of the source; it holds unless he changes it |
| **(adopted)** | proposed by the exporting assistant, never objected to, carried forward by this spec; reversible at review |
| **(spec)** | added here — because the source did not address it, or because verification showed the source's version would not work (see Appendix H) |

Requirement IDs (`R`, `NFR`), goal IDs (`G`, `NG`), decisions (`D`) and open questions (`Q`) are
defined in the register and reused verbatim. Verification-log rows are cited as `Vn`.

The most useful form of review comment is *against an ID* ("R6: this should also cover `env -u`",
"Q3: drop YAML from wave 1"). Item-level objection is cheaper to act on than paragraph-level
rewriting.

**Round-14 (C87-26) — Spec Referential-Integrity Linter.** Annex K's build-time numbering check is
extended to a CI linter that parses every heading (`§N.M`), ID table (`P`, `R`, `NFR`, `D`, `Q`,
`INV`, `C87`), and backticked `E_*`/crate identifier, failing on a dangling `§` reference, a broken
range (`§A.x–B.y` with `A ≠ B`), a duplicate ID, an out-of-order heading, or an Annex G.1 gap.
`P1–P10` of Annex J.1 are renamed `INV1–INV18` (no collision with Principles `P1–P15`).
