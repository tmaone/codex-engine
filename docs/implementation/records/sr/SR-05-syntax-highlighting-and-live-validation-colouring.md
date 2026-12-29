---
id: "SR-05"
type: "sr"
title: "Syntax highlighting and live validation colouring (draft \u00b7 open) (2026-12-28)"
status: "folded"
since: "v3.9"
---

**Owner's words.** "syntax highlighting that will accompany the autocompletions … on the evaluation of
the completed statement but also the written statement as it is entered — this should be mildly
confirmed or mildly not confirmed … neither confirmed nor not confirmed shall not be permitted in
the first place … pastel tone green for validity, pastel red-ish for invalidity … pastel white-ish
to indicate that it is undefined but will be defined … pastel gray-ish … if defined that way may
somehow fail in the intended aspect, be it scoped or posed differently to achieve the intention …
the colours should be mild not harsh … another candidate set is the colour-tone of the theme to
match … the colour-coded annotations shall be there for sure … contexts and aspects I may have
missed that can be colour-coded as well, such as strings … the chains shall be colour-coded, pre-
evaluation and post-evaluation, TUI and REPL, so we can see what went wrong … two kinds of wrong:
a wrong command/execution/chain/macro return status, or wrong in the wiring of the chains — the
status may have been zero but the intended outcome not reached … consistency so it does not look
like a circus … the statement appended in the TUI/REPL scroll as syntax highlighted, and the
responses after it also colour-annotated."

**Existing ground in the spec.** §21.8 themes: semantic role tokens `ok warn err info muted accent`;
`[ui.syntax]` tree-sitter scope → token; rule that **meaning is never carried by colour alone**
(NFR21/W6); `NO_COLOR` → monochrome where glyph and weight carry meaning; contrast linter WCAG AA.
§21 UI glyphs ok/warn/err/stale. §34 §14 `opoutcome/1` outcome contract (status + intermediates +
postcondition) — the basis of "wrong wiring with status 0". Diagnostics: error codes (`E_TYPE`,
`E_BUDGET`, …) with spans.

**Two orthogonal layers (proposal).** (A) *token class* — what a token is: keyword, string, fenced
string, number/size/duration, regex, glob literal, comment, cell path, verb, operator/glyph
operator, facet `@…`, switch, slot placeholder, interpolation `{expr}`; from `[ui.syntax]` (stable
per theme). (B) *statement state* — how the statement stands right now: valid / incomplete /
undefined-yet / doubtful / invalid — derived from the theme roles as a **soft ladder**
(`mix(role, bg, ~0.55)`): ok-green, err-red, info (bright neutral), warn (amber), muted (grey).
Every state also carries a **gutter glyph** so colour is never the only carrier
(✔ / … / ◌ / ⚠ / ✖).

| state | role (soft) | glyph | meaning | example |
|---|---|---|---|---|
| valid | `ok` | ✔ | parses, resolves, type-checks: Enter will be accepted | `ls ▷ grep("x") ▷ wc(-l)` |
| incomplete | `info` | … | a valid prefix, waiting for more (slot, operator, closing fence) | `ls ▷ ` · `grep(` |
| undefined-yet | `info` bright | ◌ | name not yet defined but will be (forward ref, lazily derived cell) | `let a = b + 1` with `let b` later in the block |
| doubtful | `warn` | ⚠ | defined and runnable, but goes against the intent (dead right side, verb that accepts another kind, scope/domain mismatch) | `0 && rm(x)` · `ls ▷ cpu()` |
| invalid | `err` | ✖ | cannot be accepted as written (syntax, unknown name, type, arity) | `ls ▷ nosuchverb()` |

**Colouring placements (options).**
- **P1 — tint + mark** (recommended): token classes keep `[ui.syntax]`; state shows as a gutter glyph +
  a soft background wash of the input line + the offending span underlined in the state colour.
- **P2 — whole-line pastel**: the typed text takes the state colour (tokens muted to weight/style);
  closest to the first idea; costs the token classes while typing.
- **P3 — theme ladder only**: no extra colours — state = a tone of the theme role of the class
  (keyword/verb spans get the state tone; everything else stays). Most consistent visually, least
  legible state at a glance.

**Chains pre/post evaluation.** Pre: the echo of the chain with syntax classes, each step its own
span, live state per step. Post: per-step status marks — `✔` status 0, `✖` status ≠ 0, `⊘` skipped
(short-circuit), `⧗` running — plus a second mark for the outcome contract: `⚠ outcome` when status 0
but the postcondition/intermediate check (`opoutcome/1`) did not hold ("right status, wrong wiring").
Diagnostics follow in the scroll with code + span + hint.

**Proposed extra colour-coded classes (beyond the owner's list).** strings/numbers/regex/glob,
comments, cell paths (exist vs unresolved), verbs (facet `@…`, action `~…`), glyph operators,
slots/placeholders (ghost text already), the interpolation span `{expr}`, matching bracket depth,
error-code token, and the "did you mean" hint.

**Owner's choice (2026-12-28).** P1 picked ("I'd pick P1 … P1 agree with you"). Symbol placement:
not inline — **left border** = operation symbols (minimal, single-char column); **right border** =
time-oriented (REPL input timestamp, the return with durations or only durations, time lineage);
the **main workspace** = expressions entered and evaluated/executed. Elegant, minimalistic,
informative, not repetitive when there is no extra information.

**Layout proposal (parent, 2026-12-28) — refines §21.15's echo line into two gutters.**

    ›  ls ▷ grep("x") ▷ wc(-l)                         · 12:04:31      <- input row: › + time
    ✔  3                                                       0.42s      <- result row: glyph + duration

- **Left gutter, one char** (+ space): `›` input row; on the result row the state glyph ✔ ⚠ ✖ / ⧗
  running / ⊘ skipped; per-step marks of a chain each on their own row in the same column;
  continuation lines of a multi-line input carry a dim `·`.
- **Right gutter, right-aligned, dim**: the *submission time* on the input row (`· 12:04:31`);
  the *duration* on the return row (`0.42s`); exit status only when non-zero (`· exit 1`); the end
  clock only when the statement ran ≥ 60 s (`· 12:04:31 — 12:05:12 · 41s`). Omitted when zero-
  valued, per §21.15.
- **Main column**: the statement and its output; nothing else in it (no inline glyphs, no inline
  times); the state wash/underline of P1 is the only inline colouring.
- **Not repetitive**: a mark appears once per row and only when it carries information; an empty
  gutter is blank space (no filler); per-step durations only when the chain has ≥ 2 steps.
- **Widths**: left gutter fixed (2 cols incl. space); right gutter reserved 12–14 cols; collapse
  order when narrow: right gutter (→ durations only → drop) → then left gutter stays (the state
  must survive: meaning never colour-only).
- **Copy** copies the main column only (the gutters are chrome).
- **Running**: the prompt row already shows the live state glyph (SR-05 P1) in the left gutter; on
  Enter it becomes `›` and the result row shows `⧗` until done.

**Owner's addition (2026-12-28).** "the right gutter can be configured to be partially switched off —
for example, full, duration only, and off; default shall be full."

**Locked settings.** `gutter.time = "full" | "duration" | "off"` (default **full**): full = time +
duration (+ exit when non-zero, range when ≥ 60 s); duration = durations only; off = no right
gutter (the left glyph column stays — meaning is never colour-only). Config key under the transcript
/ echo settings of §21.15.

**Status.** folded in v3.9 (§21.8 validation colours + P1; §21.15 two gutters + `gutter.time`).

---
