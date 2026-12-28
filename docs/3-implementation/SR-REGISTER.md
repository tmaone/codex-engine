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

**Still open.** (a) confirm `:>` / `:>>` for "both" (vs another glyph); (b) input `<` and
here-forms in or out of scope; (c) Q4 scope — redirect of the last execution or the whole chain;
(d) Q1 — `->` alias only (canonical `|>`; pretty `▷`) or a co-canonical spelling?

**Status.** partially agreed — awaiting (a)–(d); then agreed → folded v3.8 → built.
