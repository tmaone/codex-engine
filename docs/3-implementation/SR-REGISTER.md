# SR — specification requests register

Owner-issued specification requests (SR) are **global project specifications**: each is recorded
here, folded into the spec edition (next cut v3.8) and into the protocols it touches, and is
implicitly to be implemented. One entry per SR: id, date, owner's words (verbatim), formal reading,
what it changes (spec § / protocol §), status (draft · questions open · agreed · folded vX.Y).

Status vocabulary: **open** (questions to the owner) · **agreed** (semantics confirmed) · **folded**
(in a spec edition) · **built** (implemented and measured).

---

## SR-01 — Boolean and control operators: `|`, `||`, `&`, `&&` (2026-12-28)

**Owner's words.** "the boolean operators, I, II, &, && … I is the conditional true I true evaluates
to true, on both expressions the double pipe II is the same, but does the evaluation and executes
the secondary expression, so true+execute, and in a similar fashion, & evaluates both expression on
and operator one AND the other and double && evaluates and executes the latter, similarly as with
traditional shells and shell like environments."

(`I` and `II` read as `|` and `||`.)

**Formal reading (draft).**

| op | form | evaluation | result |
|---|---|---|---|
| `|` | `a | b` | conditional OR, pure: evaluate a; truthy → true, else evaluate b | Bool |
| `||` | `a || b` | OR with execution of the secondary expression (as an execution) | Bool |
| `&` | `a & b` | AND, pure: evaluates both a and b | Bool |
| `&&` | `a && b` | AND with execution of the latter (shell-like), as traditional shells | Bool |

Truthiness per §8.3 (`null`, `false`, `0`, `""`, empty list/map false). Precedence (shell-like):
`&`/`&&` tighter than `|`/`||`; left-associative; comparison/equality tighter than all four.

**Questions to the owner (open).**
- Q1 `||` with a truthy left: does the secondary still execute ("true + execute"), or only when the
  left is false (shell `||`)?
- Q2 `&&` with a falsy left: is the latter skipped (shell-like short-circuit) or executed anyway?
- Q3 `|` and `&` are pure (operands are expressions; no side effects) — confirm.
- Q4 For `||`/`&&`: are both operands expressions that may be executions (verb calls / command
  statements), and is the result the Boolean of the condition plus the execution's side effect?

**Touches.** Spec §8.2 grammar (expression operators; `|` and `&` and `&&`/`||` productions),
§8.3 semantics (evaluation rules + short-circuit table), §8.7 shell compatibility levels (L2
mentions `&&`/`||` — these become first-class language operators at L1), the operator precedence
table, typing of boolean operators (`E_TYPE`), and the parser tests.

**Status.** open — awaiting Q1–Q4 answers; then agreed and folded into v3.8.
