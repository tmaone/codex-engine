# SR — specification requests register

Owner-issued specification requests (SR) are **global project specifications**: each is recorded
here, folded into the spec edition (next cut v3.8) and into the protocols it touches, and is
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

**Status.** agreed (Option A) — pending the SR-02 pipe-symbol reconciliation; to be folded into
v3.8 and then built (parser + evaluator + tests).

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

**Status.** agreed except redirect scope (Q4, proposal above); glyphs in SR-03 (locked). Folds into
v3.8.

---

## SR-04 — Heredocs and here-forms (draft · open) (2026-12-28)

**Owner's words.** "I would [want] one uniform intuitive logic and constructs for solving the
redirect scopes and also the heredoc'ing … here my stance is supportive, semi-compatible (wrt other
shells) availability of the heredocing — this construct has been learned and perhaps expected
somehow … the print construct in fish [is] very convenient and clear … but I have rarely used it
because the heredocing had sticked from past and other shells and somehow I wouldn't like to
introduce an entirely novel syntactic construct, but can also consider if it excells."

**Landscape.** POSIX sh/bash/zsh/ksh: `<<DELIM` (expansions active unless the delimiter is quoted),
`<<-DELIM` (leading tabs stripped), `<<<` here-string (bash/zsh/ksh, not POSIX). fish: no heredoc —
`printf`/`string collect` pipelines. PowerShell: here-strings `@" … "@` / `@' … '@`. Other
languages: triple-quoted strings (Python/TOML), raw strings (Rust `r#"…"#`, C++ `R"(…)"`, Lua
`[[…]]`), heredocs in Perl/Ruby/PHP.

**Own syntax context.** codex-lang strings interpolate with `{expr}` (§8.2, fish-style); a `.codex`
string is multiline-capable? — not stated. Executions take stdin via CommandProxy / `stdin_path`
(§7.3, §17.2); L2 lists `< file` redirection.

**Proposal (consultation).** Keep the learned POSIX forms, as sugar over a string value:
`cmd <<EOF … EOF` (interpolating `{expr}`), `cmd <<'EOF' … EOF` (literal, like the shell's quoted
delimiter), `cmd <<-EOF` (strip leading tabs), `cmd <<< "text"` (here-string). Uniform stdin set:
`< file` · `<< … <<<` (text); the heredoc body is a value fed to stdin of the execution it follows.
Optional in-language multiline literal `"""…"""` for a long string in an expression.
Pitfalls to pin: closing delimiter alone on a line (tabs allowed under `<<-`); trailing newline
included; `{` escaping inside interpolating bodies; heredoc attaches to the execution it follows
(same scope rule as redirects); no heredoc expansion of `$VAR` (our interpolation is `{expr}`).

**Status.** open — awaiting the owner's decision on the proposal.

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

**Status.** agreed and locked. Folds into v3.8 with SR-01 and SR-02 (redirect scope still open in
SR-02).
