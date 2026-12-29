---
id: "SR-01"
type: "sr"
title: "Boolean and control operators: `|`, `||`, `&`, `&&` \u2014 **agreed (Option A)** (2026-12-28)"
status: "folded"
since: "v3.9"
---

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
