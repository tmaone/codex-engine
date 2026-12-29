---
id: "SR-03"
type: "sr"
title: "Typographic glyph layer (proposed table \u00b7 awaiting lock) (2026-12-28)"
status: "folded"
since: "v3.9"
---

**Owner's words.** "I would like the user to type the operators and these should be visually
evaluated to the corresponding unicode counterparts so that enables stylistic syntactic sugar —
and also perhaps other places where this can be applied as well." … "the typed should be easily
transformed from trivial key combinations … I actually like the glyph notations, they are logical
… let's do a full mapping of trivial keys, their typed function and the glyph representing the typed
operations and we can agree on it and lock it."

**Mechanism.** Canonical source text stays **ASCII** (files, diffs, patches, hashing). A **glyph
table** maps tokens to unicode for display only: REPL/TUI echo, pretty-printed help/docs, editor
view. Typing the unicode form is accepted and normalises to ASCII. Lossless round-trip; strings,
blocks and comments are never rewritten; per-user `glyphs` setting (on in TUI, off in files).

**Proposed mapping to lock** (typed → meaning → glyph):

| typed | function | glyph | codepoint |
|---|---|---|---|
| `\|>` | pipeline / flow (values, executions) | ▷ | U+25B7 |
| `->` | alias of `\|>` | ▷ | same flow glyph |
| `=>` | lambda / match arm ("maps to") | ⇒ | U+21D2 |
| `&&` | short-circuit AND (shell chain) | ∧ | U+2227 |
| `\|\|` | short-circuit OR (shell chain) | ∨ | U+2228 |
| `&` | eager boolean AND (both evaluated) | ⋏ | U+22CF |
| `\|` | eager boolean OR (both evaluated) | ⋎ | U+22CE |
| `!` | negation | ¬ | U+00AC |
| `!=` | not equal | ≠ | U+2260 |
| `>=` | greater-or-equal | ≥ | U+2265 |
| `<=` | less-or-equal | ≤ | U+2264 |
| `~=` | regex pattern match | ≃ | U+2243 |
| `!~` | negated pattern match | ≄ | U+2244 |
| `..` | range `1..10` | ‥ | U+2025 (two-dot leader) |
| `in` | membership | ∈ | U+2208 |
| `==` | equality | ≡ | U+2261 |
| `=` | assignment (`let x = …`) | ≔ | U+2254 (optional) |

Deliberately **not** glyphed (ambiguity with other token families): `/` (regex literal delimiters),
`%` (Percent type `40%`, modulo), `*` (glob literal), `^`, `//`, `@`, `.` (path lookup), redirects
`> !> :> <` (I/O arrows stay I/O).

**Open decisions.** (a) confirm the table above; (b) whether `==` / `=` get glyphs or stay ASCII;
(c) `and` / `or` / `not` keywords (listed in §7.11 math) — aliases, dropped in §8, or also glyphed;
(d) echo-on-by-default in TUI; (e) what copy-from-TUI yields (ASCII or glyphs).

**Input-method proposal (how the glyph is obtained from easy keys).** The user never has to type
unicode: every glyph has an ASCII spelling that is the same token (normalised by the lexer).

1. *Primary — ASCII aliases* (in the table): `->` or `|>` → ▷ (prefer `->`: no Shift), `=>` → ⇒,
   `&&` → ∧, `||` → ∨, `&` → ⋏, `|` → ⋎, `!` → ¬, `!=` → ≠, `>=` → ≥, `<=` → ≤, `~=` → ≃, `!~` → ≄,
   `..` → ‥, `in` → ∈, `==` → ≡, `=` → ≔.
2. *Keyword aliases* for the expensive-to-type glyphs: `and` → ∧, `or` → ∨, `not` → ¬, `in` → ∈
   (typing words instead of shift combinations).
3. *REPL/TUI compose*: LaTeX-style names accepted in the interactive line editor, tab-completed and
   normalised to ASCII: `\to` / `\triangleright`, `\land`, `\lor`, `\lnot`, `\ne`, `\ge`,
   `\le`, `\simeq`, `\in`, `\cdots`; plus a glyph palette listing the table with insert.
4. *System layer (suggestion only)*: macOS Unicode Hex Input (hold Option + hex), Character Viewer
   (⌃⌘Space), Ukelele custom layout with the glyphs on the Option layer; editor/terminal ligatures
   (Fira Code and friends already draw `->` `=>` `>=` `<=` `!=` as glyphs).
5. *Guarantees*: display width treated as 1 (fallback to ASCII when a glyph is missing or the
   terminal is narrow/ambiguous-width); copy-from-TUI yields ASCII (or glyphs — the (e) decision);
   `codex glyphs` prints the table; `glyphs = off` gives pure ASCII.

**Owner's lock (2026-12-28).** "I agree and yes they [`==`, `=`] get glyphs to make all that logical
components distinguishable … the default assumption [is] the mapped glyphs. These can be pasted into
the REPL as glyphs or the typed counterparts regardless; internally they are translated to the
semantics of what they mean so we don't care … an option to copy typed or copy as denoted depending
on what the user sets … the default setting is also meant to keep users mildly attached to the REPL,
to motivate them to use and learn the system."

**Locked decisions.** (a) the mapping table is locked, including `==` → ≡ and `=` → ≔. (b) Default
copy = **glyphs** (as denoted); a setting `copy = glyphs | typed` gives ASCII for pasting into an
external editor; pasted glyphs or typed forms are both accepted and normalised. (c) `and`/`or`/`not`/
`in` are the keyword aliases (∧ ∨ ¬ ∈). (d) REPL/TUI echo shows glyphs by default; `glyphs = off`
falls back to ASCII. (e) Rationale recorded: the glyph default is deliberate — it is the REPL's
face and keeps the user close to it; the typed copy is the escape hatch for external editors.

**Status.** folded in v3.9 (§8.2 glyph note; §21.8).

---
