# Review round 20 — the language blueprint (R-LANG-1…9) applied as v3.4

The user pasted a consultation on the language: nine requirements with examples (R-LANG-1…9), a
method table for `copy`, a three-tier namespace elevation, a convergent selector IR, env overlays,
graph-mounted functions, and a four-pass lowering sketch. A plan was put first
(`review-round-20-plan.md`); the user agreed all ten recommendations (D-1…D-10). This round records
C88 and applies them to v3.3 → v3.4.

| C | Ask | Where it landed |
|---|---|---|
| C88 | R-LANG-1 type-directed & constraint-aware completion | §8.6 (`@methods`), §14.3/§14.5 (expected-type paragraph), R265 |
| C88 | R-LANG-2 multiple dispatch over cell kinds | **§8.9** methods and dispatch; §8.6 `@methods`; §11.3 capability = generic verb; R266–R267; D173 |
| C88 | R-LANG-3 namespace elevation | **§8.10** three tiers + precedence; `lang.prelude`, `lang.shadowing`; R268–R269; D172 |
| C88 | R-LANG-4 / R-LANG-7 convergent selectors | **§8.11** canonical `Query<T>` + convergence table; §13.2; §27.6; R270–R272; D177 |
| C88 | R-LANG-5 call-style invariance | §8.2 grammar (`cmd_stmt`, `brackets`, `lambda`, `glob_lit`), §8.4 rule 6; R264; D175 |
| C88 | R-LANG-6 scoped environment injection | **§8.12**, §10.1 `node` plane; R273–R275; D176, D179 |
| C88 | R-LANG-8 graph-mounted functions | **§8.13**, §8.5 pointer; `fn.files.markdowns`, overlay, Builder; R276–R278; D178 |
| C88 | R-LANG-9 bounded primitives | §8.3/§8.14 units, vector ops, boundary; R279–R281 |
| C88 | the blueprint's examples | **Annex S** (grammar delta, alias table, examples A–E) |
| C88 | D-1…D-10 | D172–D181; aliases as data (`lang.aliases`); phases Skeleton/Resolved/Anchored; four passes |

Decisions from the plan, adopted as recommended: D-1 aliases as constructors (not renames); D-2
juxtaposition statement-start only; D-3 `'…'` glob literal; D-4 cell wins bare lookup, call prefers
the method, shadowing confirmed; D-5 ambiguity → pick; D-6 uppercase bindings only with an env
card; D-7 `job(…)` constructor; D-8 Builder narrow; D-9 `R##` + tag; D-10 `Query` before §14.

Research batch `deleg_3ed95881` (2 tasks: dispatch/elevation/completion prior art; selector IR, env
scoping, job dispatch prior art) dispatched 2026-12-23; its findings land in v3.5 and the
verification log.

## Round-20 research folded (v3.5)

`dispatch-and-namespace-prior-art.md` and `selectors-env-jobs-prior-art.md` (V313–V327).

- §8.9: load-time ambiguity scan (`codex lang check`) and the missing-tie-breaker diagnostic;
  Julia's definition-order rule adopted, `where`/diagonal/invariance dropped; unions allowed with a
  load-time scan; `table_epoch` on the contract node; the built-in table immutable.
- §8.10: six-tier order T0 alias (reserved) → T1 qualifier → T2 cell at path → T3 mounted method
  (session > user > exported; duplicate = parse error) → T4 prelude + contextual → T5 capability;
  confirmation for prelude shadowing with both candidates shown.
- §8.11: typed predicate names (`GlobLit`, `Regex`, `ExtIs`, `TypeIs`, `MimeIs`), `source` field;
  one glob dialect; **correction**: `type ==` is entry kind and `mime ==` is content type (the
  v3.4 `files(type == "text/markdown")` spelling is fixed in §8.11 and Annex S).
- §8.12: `@unset(NAME)` applied last, `@clear`, precedence node overlay < dispatch args < job
  declared env, the job environment fixed at dispatch, the `Handle` surface.
- §8.13: builder keyed by its canonical AST; captured values are data; completion uses the static
  kind of the receiver.
- R286–R295, D182–D186, Q98–Q99.
