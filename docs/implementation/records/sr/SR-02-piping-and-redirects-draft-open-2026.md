---
id: "SR-02"
type: "sr"
title: "Piping and redirects (draft \u00b7 open) (2026-12-28)"
status: "folded"
since: "v3.9"
---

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
