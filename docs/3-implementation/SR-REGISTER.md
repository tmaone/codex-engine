# SR — specification requests register

Owner-issued specification requests (SR) are **global project specifications**: each is recorded
here, folded into the spec edition (folded: v3.9) and into the protocols it touches, and is
implicitly to be implemented. One entry per SR: id, date, owner's words (verbatim), formal reading,
what it changes (spec § / protocol §), status (open · agreed · folded · built).

Status vocabulary: **open** (questions to the owner) · **agreed** (semantics confirmed) · **folded**
(in a spec edition) · **built** (implemented and measured).

---

## Language principles (governing every SR and the whole language)

### LP-1 — Learn once, build on top (intuitive composition) — owner, 2026-12-28

The language as a whole must be **intuitive to use — nothing confusing**. The governing principle:
**as soon as you learn one thing** (the boolean system, the pipe system, and every later system),
**all the rest builds up intuitively on top of the prime primary constructs.** No mixing across
scope or domain: a construct learned in one system keeps its face everywhere it appears; the
primary constructs are learned once and reused consistently. Every SR is checked against LP-1:
does it add to the common foundation, or does it introduce a second, differently-shaped way of
doing the same thing?

---

## SR-01 — Boolean and control operators: `|`, `||`, `&`, `&&` — **agreed (Option A)** (2026-12-28)

**Owner's words.** "the boolean operators, I, II, &, && … I is the conditional true I true evaluates
to true, on both expressions the double pipe II is the same, but does the evaluation and executes
the secondary expression, so true+execute, and in a similar fashion, & evaluates both expression on
and operator one AND the other and double && evaluates and executes the latter, similarly as with
traditional shells and shell like environments."

Then the choice: **"option a is what i really meant, to combine shell like booleans with linguistic
booleans"**; and: "i dont prefer to keep the single symbols free because pipes will be another
primary construct and comes next."

(`I` and `II` read as `|` and `||`.)

**Motivation (owner, 2026-12-28).** The `test` route — e.g. fish's `test -n … -a -z …` — is fully
functional but does not read right: flag parameters and conditionals make the expression awkward in
the eye and in its placement; `test` "solves the problem but not intuitively enough". The infix
boolean operators are the primary construct: an expression should read like the thing it means,
per LP-1.

**Semantics — Option A agreed.** Doubles = shell-family short-circuit chains; singles =
expression-language eager booleans. Truthiness per §8.3 (`null`, `false`, `0`, `""`, empty
list/map are false). Results are Bool.

| op | form | evaluation | result |
|---|---|---|---|
| `&` | `a & b` | **eager** boolean AND: evaluate **both** operands (no short-circuit); operands pure | Bool |
| `\|` | `a \| b` | **eager** boolean OR: evaluate **both** operands (no short-circuit); operands pure | Bool |
| `&&` | `a && b` | shell-like AND: evaluate `a`; falsy → false, `b` **not** evaluated; truthy → evaluate/execute `b` | Bool (truthiness of `b`) |
| `\|\|` | `a \|\| b` | shell-like OR: evaluate `a`; truthy → true, `b` **not** evaluated; falsy → evaluate/execute `b` | Bool (truthiness of `b`) |

**Precedence** (low → high): `||` and `&&` **equal, left-associative** (the shell rule, not the
C `&&` > `||` rule); then `|` and `&` (eager pair, equal); then comparisons; then `|>` pipeline;
then postfix. Parentheses override.

**Rules to state in the fold.**
- Non-bool operands go through §8.3 truthiness; a value with no truth value → `E_TYPE`.
- Eager operands must be pure expressions (no executions): an execution on the left of `&`/`|`
  would fire even when its value is irrelevant.
- If an eager operand errors, the sibling is not evaluated (Java/C# rule); the error propagates.
- `&&`/`||` right operands **may be executions** (verb calls / command statements) — that is the
  shell chain ("evaluate and execute the secondary expression").
- Result of a chain is Bool = truthiness of the last evaluated operand (false when skipped).

**Not in SR-01, recorded for the next operators SR**: negation (`!` / `not`); pipes (the next
primary construct — **open point**: we assign `|` to eager boolean OR here, while the pipe SR will
choose its symbol(s); if the pipe claims `|`, the single symbol has to be reconciled with LP-1 —
decide in SR-02).

**Touches.** Spec §8.2 grammar (operator productions for `&`, `|`, `&&`, `||`, with precedence),
§8.3 semantics (evaluation table above, truthiness, short-circuit, eager evaluation, error rule),
§8.7 shell compatibility levels (`&&`/`||` move to L1 as first-class operators), the precedence
table, the operator typing section (`E_TYPE`), parser and evaluation tests.

**Status.** folded in v3.9 (§8.2 grammar, §8.3 semantics, §8.7 levels); pending build (parser + evaluator + tests).

---

## SR-02 — Piping and redirects (draft · open) (2026-12-28)

**Owner's words.** "regarding the piping and redirects … I was thinking: `->` user entered,
translates into `|>` (the unicode symbol) the right triangle; redirects normal [stdout] [`>`],
the `~>` redirects error, and `:>` redirects both, so some scheme like this to capture the
redirects, and then remains the piping … as we have already set it up with `|` but `|` is not
boolean and will stay like this [boolean]. The piping on the other hand, in our framework and
system could in fact since we are dealing with chains, which are inherently besides sequential or
parallel command executions can be inherently piped as well and in fact could be expressed with the
dot `a.x.b` notation or the `x.c.g()` notation …"

**Proposal as stated.** (a) typed `->` canonicalises to the pipeline `|>` (display: the right
triangle); (b) redirects: `>` stdout · `~>` stderr · `:>` both; (c) `|` stays the boolean (SR-01);
(d) piping may ride on the language's existing chain/composition forms (postfix / dot).

**Consultation points (see reply, 2026-12-28).** Landscape of pipes/redirects (sh family, fish,
csh, PowerShell, Nushell, Elvish, expression languages); collisions: `&>` would clash with `&`
(boolean), `2>` with numbers, `~` is the action prefix (§8.2 `~ident`), `|>` already defined
(§8.3 `a |> f ≡ f(a)`), dot is structure not flow (§8.4); one flow operator recommendation;
redirect binds at statement level.

**Open questions.** Q1 is `->` an alias only or a second canonical spelling (LP-1: one face)?
Q2 redirect set: `>` `~>` `:>` + append `>>` `~>>` `:>>` + input `<` — confirm; `~>` vs another
stderr mark given `~ident` is the action prefix. Q3 does `|>` cover execution→execution chaining
(executions yield cells) so no second pipe symbol exists? Q4 does a redirect apply to the last
execution of the chain or the whole chain (shell: last; pipelines: per-command)?

**Owner's response (2026-12-28).** "`!>` is accepted, I liked the notation, and the `>>` `!>>` appends
is also intuitive … your reasoning and also mine I think align, we achieve the piping sort of
already with the language itself partially; it is only the explicit redirects we may have not
captured and so these may be utilised with the arrows notation … we will flesh out the glyph
symbolization after the clarification." → `!>` for stderr, `>>` / `!>>` appends accepted; piping rides
on the existing language (`|>` — values and executions — plus §8.4 postfix composition); redirects
are the new part and use the arrow notation.

**Agreed so far.**
- Flow: `|>` is the single flow operator (value pipeline and execution→execution chaining, since
  executions yield cells); typed `->` canonicalises to `|>` (alias); dot = structure (§8.4), not
  flow. No second pipe symbol; `|` stays boolean (SR-01).
- Redirects: `>` stdout, `!>` stderr, `:>` both (both proposed, `!>` accepted); append forms `>>`,
  `!>>`, `:>>`; stated as statement-level (attached to executions).
- Glyph symbolisation fleshed out after the remaining clarifications.

**Owner's second response (2026-12-28).** "`:>` and `:>>` accepted, all this notation is uniform
now. The `<` should be also solved in the same notation fashion — outputs and inputs shall be fixed
using that notation. The redirect scope remains to be fleshed out." And on `->`: it is an explicit
alias of the flow operator — "the triangle" — for completeness and explicitness; the user types the
ASCII operators and the UI shows the unicode counterparts ("visually evaluated"): stylistic syntactic
sugar; possibly also in other places.

**Agreed now.** Redirects complete on the arrow notation: `>` stdout · `!>` stderr · `:>` both ·
`<` stdin; appends `>>` · `!>>` · `:>>`. `->` is an alias of `|>` (canonical ASCII `|>`, display
`▷`). Glyph rendering: SR-03.
**Still open.** redirect scope — last execution of the chain (shell) or the whole chain (Q4).

**Redirect scope — consultation (2026-12-28).** Shells: a redirection attaches to the simple command
it follows (POSIX left-to-right; `a | b > f` redirects `b` only; compounds `{ …; } > f` / `( … ) > f`
redirect the whole group; `exec > f` is shell-global). In codex-lang a chain has **one output** (the
last step's value: intermediate outputs are the data passed on, not printed). Candidate scopes:
(i) *per step* (shell rule; redirect follows the step it belongs to; final redirect = chain output);
(ii) *chain scope by rule* (a final redirect always means the chain's visible output — same thing,
given one output); (iii) *both explicitly*: per-step redirect + a group block `{ … } > f` for a whole
group. Proposal: adopt (iii) — the shell rule for steps, and a block with a redirect as the uniform
"whole group" form; a redirect on a mid-chain step diverts that step's stream and nothing passes on
(the chain should end there); `:>` interleaves both streams into one file.

**Status.** folded in v3.9 (§8.2, §8.3: per-step redirect, block group; glyphs SR-03) — redirect scope folded as the consultation's proposal (iii), per-step + block group.

**Note for later (owner, 2026-12-28).** Keep the per-step + block scope for now; if the system advances
into more involved contexts across chains (redirects spanning chain steps, group/split streams, a
chain-wide sink), the scope will be reconsidered — those cases will invoke different syntactic
constructs. Revisit in a future language/operators SR.

---

## SR-03 — Typographic glyph layer (proposed table · awaiting lock) (2026-12-28)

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

## SR-04 — Heredoc / string-input (draft · open; revised proposal) (2026-12-28)

**Owner's words (first).** "supportive, semi-compatible availability of the heredocing — this
construct has been learned and perhaps expected … the print construct in fish [is] convenient but I
have rarely used it."

**Owner's words (revision, 2026-12-28).** "I don't like the closing delimiter — we should be
compatible with the input notation and semantics we have defined; there should be possible inputting
from string and from file, and also the luxurious conveniences of variable expansion if and where
they make sense to do so, and what implications may this introduce that we haven't foreseen."

**Revised proposal — no closing delimiter; input is a typed value or a file.**

1. *From file*: `cmd < path` (path-typed; §19.3 containment and read grants apply).
2. *From string*: `cmd <<< expr` — here-string: the value is fed to stdin. A **string literal in the
   language** is the body: `"..."` (single line, interpolating) or the new **triple-quoted
   multiline string** `"""…"""` (interpolating, common-indent stripped); **raw** form `r"""…"""`
   (no interpolation, no escapes). No `EOF` sentinel — the string's own delimiters close it (the
   language's string notation, LP-1).
3. *From the pipeline*: `text |> cmd` — the value becomes stdin per §7.6 ("lines for a list, the
   serialised form for a map/table, raw bytes for bytes"); a string becomes its bytes.
4. *Expansion*: the existing string interpolation `{expr}` (§8.2, fish-style) is the variable
   expansion; literal braces escaped `\{` `\}` or use a raw string. No `$VAR`, no `$( )`, no
   globbing or word splitting — commands are argv-only, no shell (§7.6 Safety).
5. `<<` (POSIX heredoc) is **not** in the language; a pasted `<<EOF … EOF` is a syntax error.
   `<<<` is the only here-form; `<` the only file redirect; `|>` the value flow.

**Implications to pin in the fold.**
- **Trailing newline**: `<<<` appends exactly one newline if the text does not end with one (bash/ksh
  here-string rule, so `wc -l` counts right); a string piped with `|>` is fed its exact bytes; a
  `"""…"""` literal is exactly its content after dedent.
- **Indentation**: `"""…"""` strips the common leading whitespace (the column of the closing `"""`
  is the reference); `r"""…"""` keeps everything literally (no dedent) — shell `<<-` is the weak
  form of this; no tab-only rule.
- **Brace collisions**: JSON/code in an interpolating body needs `\{` `\}`; raw string is the easy
  path for payloads.
- **Delimiter inside content**: `"""` inside content is escaped `\"\"\"`; raw strings accept a run
  of quotes (`r""""` etc.) if needed.
- **Escapes**: in interpolating strings `\n \t \\ \" \{ \}`; in raw strings none (except the
  closing delimiter).
- **Expansion is typed**: `{expr}` evaluates to a value and is serialised by the string's Display
  (string, number, bool, list → per §7.6); a value with no text form is `E_TYPE`.
- **Safety**: interpolated data reaches stdin only, never argv (§7.6); a command that consumes
  stdin as code (`sh <<< …`) is the caller's own choice and the exec grant stays on argv.
- **Caps**: `exec.max_output` bounds captured stdout; add a matching input cap (e.g.
  `exec.max_input`, default the same) and `E_BUDGET`/`E_LIMIT` when exceeded; UTF-8 for text,
  `Bytes` may carry NUL.
- **Shell porting gotcha**: `$VAR` and `$( )` are literal text — users write `{env.VAR}` and `|>`
  instead; documented as an L2 difference.
- **Grammar**: add `triple_string` / `raw_string` to §8.2 (`string := short | triple | raw`); the
  heredoc form `<<DELIM` is explicitly not in the grammar.

**Owner's second revision (2026-12-28).** "the `"""` shall be backticks ``` ``` ``` to conform with
markdown code sections! that is a good hint … the `<`, `<<`, `<<<` differentiation [is] one input,
`<<` append, `<<<` herestring? `<<<` [with] ``` ``` ``` heredoc-like multi string — is this the
idea?"

**Clarification (parent, 2026-12-28).** Append belongs to outputs, not inputs: `>>` (stdout),
`!>>` (stderr), `:>>` (both) are already agreed. In shells `<<` is the heredoc *start* (a marker,
not append); with the closing delimiter gone there is no `<<`. The arrow map stays minimal:
**input** `<` (file) and `<<<` (text: any string expression, inline or fenced); **output** `>`
(file), `>>` (append), `!>`/`!>>` (stderr), `:>`/`:>>` (both). Fenced multi-line string:

    cmd <<< ```\n{lines}\n```

Fenced strings are the language's multi-line string literal (Markdown fence): closing fence alone on
its line; a fence longer than any backtick run inside is allowed (Markdown rule); common indent
stripped; interpolating `{expr}` by default (like `"…"` and like an unquoted shell heredoc), raw
`r``` … ``` ` for literal (like the quoted delimiter); `<<<` adds the trailing newline per § (above).

**Owner's devil's-advocate question (2026-12-28).** "why not `<<`, then the `<<< ``` ``` notation
appears slightly exaggerated — could we simplify with alternative options to consider? and also
maybe somehow account for and accommodate the `'string'` `"string"` parts — all these syntactics and
semantics shall be clarified somewhere here already to take them into account."

**Text-input operator — options (parent, 2026-12-28).**

| option | spelling | pro | con |
|---|---|---|---|
| **A** — no here-operator | `"text" \|> cmd`, ```` ```…``` \|> cmd ````, `< path` | zero new syntax; one flow operator (LP-1); strings are values; value→stdin already §7.6 | shell users looking for `<<<` don't find it |
| **B** — `<<<` | `cmd <<< "text"`, `cmd <<< ```…``` ` | bash/zsh/ksh here-string exactly; reads "here, a string" | `<<<` + fence heavy; a second way to send text besides `\|>` |
| **C** — `<<` | `cmd << "text"`, `cmd << ```…``` ` | two chars, free symbol | shell muscle memory: `<<` starts a heredoc, and `cmd << "text"` in bash means delimiter `text`; misleading |
| D — named argument | `cmd(stdin = "text")` | no operator | verbose; `exec` already has `stdin_path` |

`<<` is not recommended (C); A is the minimal recommendation; B is the familiar-token alternative.

**String family to be settled with SR-04.**

| form | interpolation | escapes | shape |
|---|---|---|---|
| `"…"` | yes `{expr}` (§8.2 fish-style) | `\n \t \\ \" \{ \}` | existing short string — single line (newline inside = error) |
| `r"…"` | no | none | literal string |
| ```` ```…``` ```` | yes | same as above | fenced multi-line (Markdown fence; longer fence if content has backticks; common indent stripped) |
| ```` r```…``` ```` | no | none | raw fenced multi-line |
| `'…'` | — | — | **not a string**: the glob literal `'*.md'`, a Query (D-3, §8.2) — kept as is unless the owner wants fish-style single-quoted literal strings, in which case the glob form must move |

**Untangling — feature first (parent, 2026-12-28).** Owner: "let's untangle, but also unify and
consider how all that fits in the current architecture and if and how many of those are already
supported natively without language reconstruction … the string, multistring is the feature we may
want to keep rather than the whole heredoc constructs … focus on features to be used … the input
notation `<` in general, I kind of liked it, the prime construct … similar in how we output".

*Native already (no language reconstruction)*: `|>` flow with value→stdin (§7.6: "the piped value
becomes stdin: lines for a list, the serialised form for a map/table, raw bytes for bytes" — a Str
is its UTF-8 bytes); typed argv (`bin.grep(pat)`, switch schemas §8.6); `exec` tool `stdin_path`
(§17.2); L2 lists `< file` redirection (§8.7 table); output redirects (`>`, `>>`) per SR-02.

*Needs accounting*: (1) **multiline string** — a string value may span lines (grammar §8.2 + REPL /
CLI continuation like Python; closing fence ends it); (2) `<` as the **prime input construct**
(file → stdin; `< path`, path-typed, §19.3 containment), uniform with `>`; (3) §7.6 one line: a Str
value piped becomes its UTF-8 bytes; (4) no heredoc, no here-string operator (`<<`, `<<<` dropped):
text input is `|>` from a string value; (5) string family: `"…"` interpolating, fenced ``` ``` ```
multiline interpolating (dedent), `r`-prefix raw forms; `'…'` is the glob literal (D-3).

**Owner's agreement (2026-12-28).** "I agree with all that — it was the multiline fence that was
missing in principle, and I do like all your previous message; this is the kind of simplicity I was
looking for."

**Locked.** (1) **Multiline string literal** — backtick fence ``` ``` ``` (Markdown shape; longer
fence if content has backticks; common indent stripped; `{expr}` interpolation; `r```…``` ` raw).
(2) **REPL/CLI continuation**: an open fence keeps reading (Python-like) until the closing fence;
works in the REPL, scripts and `codex run`. (3) **String → stdin** is `|>` (native §7.6: a `Str`
piped becomes its UTF-8 bytes — one line to add); `"…"` and fenced strings alike. (4) **`<` is the
prime input construct**: `< path` file → stdin (path-typed, containment), mirroring `> `. (5) No
heredoc, no here-string: `<<`, `<<<` dropped. (6) String family: `"…"` interpolating single line,
fenced = multiline interpolating, `r`-prefix = raw, `'…'` = glob literal (D-3).

**Status.** folded in v3.9 (§8.2 fenced string; §8.3; §7.6 Str→stdin; REPL/CLI continuation in §8.2).

---

## SR-05 — Syntax highlighting and live validation colouring (draft · open) (2026-12-28)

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

## SR-06 — Capitalised literals are environment variables (draft · open) (2026-12-28)

**Owner's words.** "one aspect that I think should be part of the syntax and language and also denoted
is the assumption of environmental variables that are assumed to be capitalised, so when literals
are written with all capitals this denotes the environmental variables — it's standard across
programs and systemic landscape — so also in our system and framework we may actually treat them as
such, in the corresponding places."

**Existing ground.** §8.2 already defines `ENV_IDENT` (`^[A-Z_][A-Z0-9_]*$`) for env overlays
(`cargo(RUST_LOG = "debug")`, `pkg[TMPDIR = …]`); §8.12 D-6: an `ENV_IDENT` in argument/bracket
position is a **binding/projection** only where the callable has an env card. §10: `env.<NAME>` is
the effective value a child would receive; `env.<NAME>@plane`, `@chain`; `env.PATH` is a list
split on `:`; `process.env.[PATH, TMPDIR]` reads; `env.X = v` without a plane is refused
`E_AMBIGUOUS`; secret-shaped values are handles (§19.5, §7.5 key-name rules `*_KEY *.TOKEN
*_SECRET PASSWORD PRIVATE_KEY AUTH`).

**Proposal.**
1. **Bare ALL_CAPS in expression position reads the environment**: an `ENV_IDENT` used as an
   expression is exactly `env.<NAME>` — the same typed value (so `PATH` is the list `env.PATH` is,
   `TMPDIR` a Str), same planes/precedence (`name` → session overlay → program → …), and it works
   in interpolation `"{HOME}/bin"` like any expression.
2. **Positions do not collide**: argument/bracket position stays the §8.12 binding/projection rule
   (D-6 unchanged); expression position is a read. One token, two positions, as today: the overlay
   form already reads `ENV_IDENT`, so this is uniform (LP-1).
3. **Unset**: reading an unset variable is `E_ENV_UNSET`, naming the variable and the planes
   searched *(to confirm: vs `null` vs empty string like shells)*. A lowercase or mixed-case
   environment name (`http_proxy`, `no_proxy`) is not a bare literal — it is read by path
   `env.http_proxy` or `env["http_proxy"]`; lowercase bare names are ordinary identifiers.
4. **Writing**: `FOO = "bar"` (bare ENV_IDENT as assignment target) — proposal: writes the
   **session** plane (the REPL's own layer, never the host shell), consistent with the REPL;
   explicit planes via `env.FOO@session = …` / `@program` / `@user-shell` (already §10). *(open:
   alternatively refuse bare with `E_AMBIGUOUS` as `env.X = v` does.)*
5. **Secrets**: an env read of a name that matches the secret-shape rules returns the **handle**
   (§19.5), not the value; interpolation of a secret handle in a string yields the handle
   placeholder, and `exec`/`bin.*` resolves handles to real values at spawn — an agent never
   prints `GITHUB_TOKEN` by writing it bare.
6. **No shell syntax**: `$VAR` / `${VAR}` are not expanded (strings interpolate `{expr}` only);
   `VAR=value cmd` is not a prefix special case — the overlay form (§8.12) is the expression for it.
7. **What this does not change**: graph paths (lowercase domains `env.`, `sys.`, `dev.`), error
   codes (uppercase values like `E_TYPE` are error names, not identifiers to read — writing `E_TYPE`
   bare in an expression is an env read of `E_TYPE`), keywords (`true`, `false`, `null`), unit
   suffixes (`2MiB`).

**Implications to note in the fold.** Types: bare = typed `env.<NAME>` value (PATH a list, not a
String) — no implicit re-typing; env is the daemon's/session's environment (§9.6 staleness caveats
apply); `env.NAME@chain` shows provenance; `ENV_IDENT` in a switch position of a callable without
an env card stays `E_NO_SUCH_SWITCH` (§8.12); environment variables are not a namespace for user
data (`let HOME = …` shadows it — lexical scope wins, as today).

**Owner's answers (2026-12-28).** Unset: "unsetting unsets it" — an unset variable is unset
(`E_ENV_UNSET`), an empty value is a *set* value that happens to be empty (not an error); "your
call" on empty vs null → decided: empty string is set; null is not an env value. Scoping: "I kind of
like the sane options and granularities and persistence somehow that fish introduced — either local
or global (exported) or Universal (persisted) … not persisted literally [in a dedicated file], it
should be stored together with all the other artifacts that are persisted … loaded from file on
persistence … not persisted independently but together with what we are using and developing."

**Scoping decided (fish-like, mapped onto §10 planes).**
- **local** = lexical `let` / parameters / loop and match bindings — block scope, by value, not
  exported.
- **global (exported)** = the **`session` plane**: `FOO = "bar"` (bare ENV_IDENT assignment target)
  writes `env.FOO@session`; lives for the session, dies with it, visible to children spawned after.
- **universal (persisted)** = a new **`universal` plane**: `env.FOO@universal = "bar"`; stored in
  the state store together with the other persisted artifacts (not a separate env file), loaded at
  daemon/session start. Precedence (lowest first): system → user-login → user-shell → program →
  daemon → agent|shell → **universal** → session → node. (A persisted value is a sticky session
  value: below `session`, above everything external; explicit `@session`/node overlay win.)

**Status.** folded in v3.9 (§8.2/§8.3; §10.1 universal plane; precedence).

---

## SR-07 — Array / list manipulation vocabulary for list-valued variables (draft · open) (2026-12-28)

**Owner's words.** "in the case where vars are arrays (of paths for example) do we have adequate array
manipulation methods, are such like these applied? Are we accounting for?"

**What exists today.** `List<T>` and `Table`; §8.14 vector operations (scalar broadcast,
equal-length pairwise, aggregates `sum mean min max count`, length mismatch `E_SHAPE`, no rank > 2);
the seed stdlib (§8.7): `sort uniq take drop filter map len sum avg min max group join split lines`,
`parse/render`, `glob match replace`, `which exists read`; indexing `xs[i]`; `in` membership;
lambdas `f => …`; order-free postfix composition `xs.sort.top(10)` / `xs.filter(f => …)` /
`xs.("fish").cpu` (§8.4); builder chains `.map(f)`/`.where(p)` (§8.13); `env.PATH` is a `List<Path>`
split on `:` (§10); `for x in expr` loops; ranges `1..10`.

**Gaps to propose** (make list ergonomics adequate for PATH-like variables):
- construction/update (immutable, returning a new list): concat `+` (lists; also strings), append /
  prepend, remove-at, insert-at, slice `xs[a..b]` and `xs.take(n)` / `xs.drop(n)`, `reverse`,
  `flatten`, `zip`, `enumerate`, `first` / `last`.
- queries: `any(p)`, `all(p)`, `find(p)`, `count(p)`, `index_of(v)`, `is_empty` (`len == 0` already),
  `in` (exists).
- ordering/dedupe by key: `sort(by = …)`, `unique(by = …)`, `group(by = …)`.
- set operations: `intersect`, `diff`, `union`.
- higher-order: `map`, `filter`, `fold`/`reduce`, `each` (for side-effecting loops, gated).
- string bridges: `split(d)`, `join(d)`, `lines` (exists).
- typing: `List<Path>` keeps its element type through the verbs; mixing element types is `E_TYPE`;
  shape mismatch `E_SHAPE`; no nested broadcasting.

**PATH-like examples to make the fold concrete.**
`"/opt/bin" in PATH` · `PATH |> join(":")` · `env.PATH |> sort(by = …) |> unique` ·
`PATH = ["/opt/bin"] + PATH` (session write; SR-06) · `env.PATH@chain` inspection ·
`which("git")` / `exists(p)`.

**Owner's answer (2026-12-28).** "ok agreed, these are conveniences."

**Locked.** The list vocabulary above — `+` concat/prepend, append/remove_at/insert_at, `xs[a..b]`,
first/last, reverse, flatten, zip, enumerate, any/all/find/count/index_of, sort/unique/group with
`by =`, intersect/diff/union, fold/reduce, `each` (gated) — pure verbs returning new lists, typed
(`List<Path>` stays `List<Path>`, `E_TYPE` on mixed elements, `E_SHAPE` on mismatch), composable in
either order; string bridges `split`/`join`/`lines`.

**Status.** folded in v3.9 (§8.7 list vocabulary; §8.14).

---

## SR-08 — Prompt synthesis engine (draft · open; consultation given 2026-12-28)

**Owner's words (summary, verbatim fragments).** "first class citizen, main feature and enabler … the
mechanics and mechanisms for prompt synthesis … a mechanism that depending on different characteristics,
functions, contexts, criteria in general, shall be able to synthesize prompts from all available sources —
mainly graph-drawn but also learnings-drawn, grounded-drawn, acquiring-drawn and virtually everything
drawn … including chains, chain synthesis, chain compositions, semantic compositions … that synthesizes
the corresponding prompts to be delivered to the LLM and, according to the instructions, gets the
outputs. There may need to be a sort of default codex-engine preamble … the instructional preamble —
is it artifact selection? is it chain elements and nodes selection or preference? is it capability
selection and resolution? is it necessary config options or envs … assembly? … generalize to accommodate
all possible instructional sets … the inputs: gated, limited, preferred, learned, suggested, advised
sets … preconditions … and the posteriori conditions or criteria … (in the prompt, mostly textual and
linguistic) … a complete and systematic, system-wide prompt synthesis engine and management platform
that can take inputs and produce the prompts structured … to interface with the LLM."

**Consultation (parent, 2026-12-28) — the synthesis of the response:**
- A **prompt plan** = a pure function of `(mode, context_sig, inputs)` producing a fixed-order block
  sequence: preamble (base + mode) → directive → output contract (schema + grammar id) → evidence packs
  (cited, budgeted) → constraints (hard deny / allow / allowed sets) → hints (learned compositions,
  k ≤ 3) → examples → acceptance criteria (postconditions written as criteria) → question. Precedence
  stated: constraints > preamble > directive > hints > evidence; untrusted evidence is data, never
  instruction.
- **Modes** are a closed registry of task frames (intent & slot resolution §15; capability selection &
  resolution §34; artifact selection; chain element/node selection §27; config/env assembly §10/§16;
  summarisation/synopsis; extraction P-*-v3; explanation/why; repair after postcondition failure;
  consultation §31.13.6) each with id, version, schema, budget, model rung (2B/4B) and eval-gate state.
- Existing material it must absorb: the extraction prompts P-*-v3 (protocols 23/26), the evidence pack
  (anchor-first, fields, ≤ 3 ledger claims, ≤ 450 tokens), the role+task preamble result (2B standard;
  role-only harmful; system-context sentence dropped — Edition 3.3), grammar-constrained output
  (llguidance, §30.5), the consultation block (§31.13.6), secret redaction (§19.5/§22.6), the journal
  step record (§22).
- Missing: no single protocol for assembly, budgets, determinism (canonical prompt text → hash →
  recorded), versions, eval gates per mode, injection demarcation, preamble library.
- Plan: (1) a deep research B-round (programmatic prompt ensembles: DSPy/GEPA/TextGrad; prompt
  template/versioning practice; context engineering & budgets; lost-in-the-middle; few-shot selection;
  prompt injection defence — spotlighting, delimiters, data marking; grammar-constrained decoding);
  (2) protocol **37 Prompt synthesis**; (3) a new chapter §35 in the spec + `prompts/` root folder for
  the preamble/packs and `schemas/` for the prompt contract; (4) evaluate on eval60/eval150 + the
  LINGUAL dev/holdout; the default preamble is a measured artifact, not a guess.

**Open questions for the owner.** (a) internal-only v1 or also user-visible ("why this prompt")?
(b) one base preamble + mode directive, or per-mode preambles? (c) prompt language fixed English or the
user's language? (d) which modes in v1? (e) record the full prompt in the journal or a digest + section
hashes? (f) budgets set by whom (config table per mode)?

**Owner's answers (2026-12-28).** (a) **user-visible in v1** — user-facing default usage and feature
set, and also for agents interfacing with codex-engine. (b) one **base preamble + mode directive**.
(c) prompt language **English**. (d) start with the **six modes**: extraction (P-*-v3), intent/slot
resolution, capability selection & resolution, chain synthesis, summarisation, consultation — more
modes as discovered. (e) record **digest + section hashes** by default; optional full interaction
storage if the user opts in. (f) budgets — "I don't know, needs to find out" (research).
Additionally: **the ultra model joins the ladder as an optional step** — when present/usable it can be
utilised; the ladder stands at 0.8B light (provisional) / **2B standard** / **4B thorough** (the
stable assumption) with reasoning levels **high / extra-high (max)** where available; ultra is used
when its availability can be estimated. Research to follow: deep fan-out.

**Status.** folded in v3.10 — §35 Prompt synthesis (six modes, ten blocks, budgets, contracts, gate); §32.8 ladder ultra optional + reasoning high/xhigh; §22.2 prompt record. Research `2-R88`, protocol 37 v0.1. Open decisions listed in §35.11 (budgets to measure, preamble v0, store_full default).

---

## SR-09 — Dual traversal: one location cursor, two notations (graph dots, fs slashes) (draft · open) (2026-12-28)

**Owner's words (summary).** "dual-mode traversal on the REPL — one systemic, where we navigate root to
sub-tree nodes using the dot notation (`sys.devices`; `ls` gives the nodes of the devices;
`programs.something` enters the sub-domain or sub-graph) and then the corresponding operations,
actions, verbs become available while in that particular sub-domain — filesystem navigation but for
our whole platform. The other mode is the filesystemic one — slashes as in bash/fish — offering as
many as possible of the luxuries (cd, ls, …). `ls` may be systemic-based or, more advanced, eza-based
… navigation shall be fluent and effortless, simple when necessary, advanced if wanted … look and
feel as close to the platform as possible, not deviating a lot from traditional shell navigation."

**What the spec already has.** `ctx.cwd` (§7.10: `cd` changes it; resolution order alias → cwd +
suffix → unique prefix; interactive prompt only; cwd is binding, history is suggestion);
`ctx.aliases`, `ctx.history`; §8.10 **T4 prelude verb "plus the contextual verbs of the active
domain (listed, not guessed)"** — the active domain is named but not defined; the 15 root domains
(`sys env fs bin config shell pkg comp ctx fn jobs dev container net`); §21.1 the prompt pane and
top-bar place cluster; §21.15 the two-gutter echo.

**Consultation (parent, 2026-12-28) — proposal:** one cursor `ctx.loc` (a location is a cell path —
including `fs."…"`), two notations (graph dots, fs slashes), `ctx.cwd` stays the fs directory,
`ctx.prev` for `cd -`, `ctx.stack` for pushd/popd; prompt shows the location with a kind glyph;
`ls` = the prelude `list` verb (alias) returning a typed Table, presenters table/long/tree/json
(eza-style is a presenter, not a different meaning); contextual verbs = the prelude/domain verbs and
capabilities applicable to `ctx.loc`, listed and marked `context`; `cd sys.devices`, `cd ..`, `cd -`,
`cd /path`, `cd ~`, `cd fs."…"` all set the same cursor; `pwd` reads `ctx.cwd`. Interactive only
(§7.10 round-14 rule) — scripts stay rooted. `ls --all` shows gated/conflict/ghosted (§Q104).

**Owner's follow-up (2026-12-28).** Likes the complements; unsure about aliasing for now; wants
**trees rendered in the workspace**, **sub-tree nodes collapsing into elements that give a rough idea
what lies inside the sub-tree**; graphs promoted in the workspace but not exaggeratedly — expected,
adequate information, expandable if wanted; aesthetically in line with the workspace philosophy; the
prompt prefix: the right arrow may be confused with redirects → **one glyph for graph, one for fs**,
and the combined case reflected in the workspace adequately; cwd/fs already there, the graph was
missing.

**Proposal (parent, 2026-12-28).** Two glyphs added to §21.13.2: **graph location `▦`** (ascii `g`),
**fs location `▸`** (ascii `f`); prompt `▦ sys.devices ❯` / `▸ ~/codex-engine ❯`; combined
`▦ sys.devices · ▸ ~/codex-engine ❯` (active location first, the other dim); echo line of §21.15 uses
the same prefix. View pane = tree of the location (header `▦ sys.devices · 6 children [live ●]`),
rows: branch `├─ └─ │`, collapse `›`/`v`, kind glyph `●` dir/node `○` leaf, `◇` unmanaged, `◌` stale;
collapsed row carries a one-line summary of the subtree (count + kind mix + 1–2 names, from a cached
aggregate, no full walk) — e.g. `› net.ports  6 ports · 2 hardware`; expand `→`/`Space`, enter
`Enter` (sets `ctx.loc`); flat `ls --style=table|long|tree|json` is the same listing as presenters;
top-bar place cluster gains the graph location segment when set; per §21.13: glyphs only from the
table, one annotation column, facets/claims/tier in the preview not in rows.

**Owner's answers (2026-12-28).** Glyph pair `▦`/`▸` liked; collapsed summary liked, but the summary
should mention/summarise the n+1 sub-sub-domains (the grandchildren) so one can anticipate the
branches; Enter/Space split reasonable; the combined prefix is too long for one REPL line — the REPL
may render a two- or three-line prompt (the two locations stacked), leveraging the multi-line for
autosuggestions, completions and inline highlighting; depth 2, the second level summarised.

**Proposal (parent, 2026-12-28).** Collapsed row = `› name  N kids · {grandchild sample}` — count by
kind plus up to 3 grandchild names in braces (dim); uniform children collapse to a pattern
`6 × {hardware mac device}`; the sample is the first to elide on narrow widths, then the kind counts,
the count stays. REPL prompt block: line 1 `▦ sys.devices` (only when a graph location is set), line
2 `▸ ~/codex-engine ❯ <input>` (fs only → one line), continuation of a multi-line input keeps the
location header sticky; a dim hint row beneath (completions/hints) when it has content; TUI keeps the
top-bar segment + prompt pane. Default depth 2 = location's children as rows, each collapsed with its
shape hint.

**Owner's nod (2026-12-28).** "Yes fold it, that's what I want."

**Status.** folded in v3.11 — §7.10 `ctx.loc`/`ctx.prev`/`ctx.stack`; §8.10 active domain + contextual verbs; §21.4 view-pane tree with shape hints, depth 2; §21.7 `loc` segment; §21.13.2 glyphs `▦`/`▸`; §21.15 echo prefix; §21.20 location cursor + REPL prompt block.

---

## SR-10 — The user layer: lineage, export/import, migration, profiles (draft · open) (2026-12-28)

**Owner's words (summary).** "the lineage of things and setups and configurations and functions
definitions … modifications and customizations the user may have defined … spans across all the
platform functionalities: env variables, configs, code-based configs and settings, package sets, their
usage (e.g. `ls = eza`, `du = dua`), package families as an expansion to the default sets, custom
functions, node functions, chain macros, chains, preferred/stored artifacts/locations and histories,
routines (conditional on file/folder changes, timed/cron, cleanups), custom prompts and prompt
instructions, a whole sub-graph or sub-root domain — anything built on top of our platform and
framework, even the collection of his sessions for future lookups and lineage, system configuration
settings … adequate and luxurious ways of currying them as he wishes: export/import, import in
another host, migratable profiles, revisioning with git, safe to export/import, not interfering with
the codex platform — exported described and defined adequately, so that on import they are safe and
reflect exactly what was intended; transparent and defined."

**Consultation (parent, 2026-12-28).** The object is the **user layer**: a `profile` = `profile.toml`
manifest (schema `profile/1`, name, version, codex version range, requires, items with kind/id/digest/
state/lineage) + `items/<kind>/…` in native formats, deterministic and git-native (plain files, sorted,
LF; archive form optional); items: env (planes `program`/`universal`/managed shell block), config
(`config.toml`, `providers.toml`, `agents/*.toml`), aliases/usages (`lang.aliases` user scope),
functions (`~/.config/codex/fn/**`, node functions), routines/chains/macros (protocol 29; imported
**disabled**), package sets/collections (installed only on explicit `--install`), locations/bookmarks/
history (opt-in), prompts (§35 user templates), learned stores (§31; opt-in `--with-learned`),
sessions (§22; opt-in), user domains (new, declarative only). Export redacts secrets to `{secret: NAME}`
placeholders; import validates manifest+digests+schema, builds a per-item **plan** (add/change/
unchanged/conflict/needs), applies through the write gate (snapshots, undo), never executes code, never
writes outside the user's config/state roots, never touches the platform data/seed; conflicts are data
(`--force`, `--into <profile>`); idempotent (export→import no-op). Lineage on every item (origin
kind/ref/at/by, derived_from, supersedes) + `codex profile diff|show|why|export|import|plan|apply|list|
tag`. Precedence: platform layers → user layer (profile) → session (§7.8's `user` layer, unchanged).
Decisions: name (profile), default content set, triggers travel disabled, opt-ins, stacking.

**Owner's answers (2026-12-28).** (1) name **profile** agreed. (2) default = everything included;
sessions opt-in (not suggested for git, doable), learned opt-in (host-bound; for an exact
reproduction after a reformat); set once and remembered, explicit opt-out later. (3) triggers
imported but disabled. (4) opt-in yes. (5) one active `default` profile always assumed unless
another is named (`profile.active = "my-profile"`); import merges into the active profile unless an
explicit profile is named. (6) user domains — owner asks for the most sensible accommodating
solution (his assumption: a user sub-domain from our domain concept) → **the `user` root** with
declarative `fs-tree` / `document` / `map` resolvers, no code. (7) no embedded git.

**Owner's steering (2026-12-28).** For git: not embedded; if the user has initialised a repo in the
profile folder, support revisioning — not on every change; commits annotated and made per batch,
after considerable changes, or at session end; beware flip-flopping (runtime characteristics hooked
in at REPL start/end, routine runs) — the profile is the pristine copy of the user's intentions,
stable, not over-committing.

**Status.** folded in v3.12 and v3.13 — §36 (profiles, lineage, export/import, `user` root); §36.8
revisioning (content-based pending set; commit at session close / threshold / quiet period /
explicit; never on start, never from routines; intent only; `private/` gitignored; annotated
message). Protocol 38 v0.1 (§8b).

---

## SR-11 — Records-backed documentation architecture: searchable, retrievable, nothing lost (draft · open) (2026-12-28)

**Owner's words (summary).** Everything said in the chats and in the specifications chat defines the
project and was processed per bump, but from bump to bump things were accidentally missed,
overpassed, or faded; the spec size and document lengths make cross-context, cross-document
verification hard. Wanted: everything laid up, **searchable and retrievable according to what it
denotes**, so the implementation can look up on demand, load if necessary, and never miss what is
relevant/applicable; a reorganisation of the documentation folders, files, filenames and contents
follows implicitly.

**Proposal (parent, 2026-12-28).** `docs/3-implementation/DOCS-architecture-proposal.md`: a
**record layer** (one typed record per truth: `req/dec/q/nfr/sr/pr/finding/open`, YAML front-matter
+ body, id-named files) + **chunked prose** (one file per spec section, stable § addresses) +
**generated views** (Annex B/E/F, the single-file edition, `INDEX.md`, `index.jsonl`,
`coverage.md`) + **`tools/docs/`** (`build.py`, `check.py`, `search.py`, `get.py`; `docs search`,
`get §35.3`, `get D141`, `refs R22`, `check`); a transcript harvest to close the chat gap; migration
M1–M6; old editions to `archive/`. Recommendation: option A (chunked prose + record layer for ids).

**Owner's answers (2026-12-28).** A. Governing concern: nothing said in the past weeks may be lost;
latest clarifications/decisions/acceptances supersede — the pristine spec is the latest only (no going
back). Records and ids, chunk sizes: parent's judgement. Python for `tools/docs`. The docs will later
feed the `codex-docs` crate (introspection); the cleaned structure may be reused. Layout: `docs/design/`
= human-oriented reading (4–5 spec areas + the researches that justify them, everything for a casual
reader to understand the project); `docs/implementation/` = the record layer + index + lookup +
tracking (redundant with design by design: the agent reads only this); `docs/archive/` = the current
`docs/` kept in its entirety for trackability.

**Status.** open — design accepted; the reorg proceeds (M1–M6 + design edition).

---

## Worked example (for the fold, from SR-06/SR-07) — exporting `HOMEBREW_*` env vars to a file

Owner: "include as an example, it may be useful later on."

Goal, in three forms: (1) dump the effective values to a file; (2) persist them for later sessions;
(3) feed another tool.

**A — typed, write-gate dump**
```
rows = env
  |> filter(e => e.name ~= /^HOMEBREW_/)
  |> sort(by = name)
  |> map(e => "{e.name}={e.value}")
  |> join("\n")

set fs."~/homebrew.env" = rows
```
Uses SR-06 (env reads, `env` enumerable), SR-07 (`filter`, `sort(by=)`, `map`, `join`), §24 write gate
(anchored, audited, snapshot, mode). `HOMEBREW_GITHUB_API_TOKEN` matches the key-name rules → it is a
**handle**; `{e.value}` renders the placeholder, so the dump cannot leak the token without the user's
explicit reveal; a file holding handles is `0600`.

**B — redirect form**
```
env |> filter(e => e.name ~= /^HOMEBREW_/) |> map(e => "{e.name}={e.value}") |> join("\n") > homebrew.env
```
SR-02 (`>` on the statement's output).

**C — Homebrew's own set — `brew shellenv`**
```
bin.brew("shellenv") |> filter(l => "HOMEBREW_" in l) |> join("\n") > ~/homebrew.env
```
Curated (PREFIX, CELLAR, REPOSITORY, PATH, MANPATH, INFOPATH), not the user's HOMEBREW_NO_* settings.

**D — shell escape (L3, what one does today; the route the design replaces)**
```
bin.sh("-c", 'env | grep "^HOMEBREW_" | sort > ~/homebrew.env')
```
argv-only literal; the gate does not see the write; secrets bypass masking; `~` expanded only by the
nested shell.

**E — persistence is a plane write, not a file**
```
env.HOMEBREW_NO_ANALYTICS@universal = "1"      # persisted plane (SR-06) -> state store
```
(Linux equivalent file: `~/.config/environment.d/60-homebrew.conf`, the `user-login` plane, §10.)

**F — routine**: `fn user.export-env(prefix, path) { … }` wrapping A.

**Stakes recorded**: secrets (`*_TOKEN`, `*_KEY`, `*_SECRET`) → handles, masked; `env.*` is the
daemon's effective value (§9.6 staleness; `env.NAME@chain`, `@shell` show the planes); format
quoting (.env vs `export ` lines vs environment.d) handled by the gate's adapters; unset →
`E_ENV_UNSET` vs set-but-empty kept (SR-06).
