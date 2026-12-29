# Round-20 plan — the language blue print (R-LANG-1…9) into v3.3 → v3.4

The consultation (2026-12-23) is a language design blueprint of nine requirements with examples and a
four-pass lowering sketch. This plan says where each lands in the **current** specification
(v3.3, Edition 3.3), what is new against what already exists, what must be decided first, and what
the next bump would contain. No text is changed yet.

## 1. What v3.3 already has (so the plan adds, not repeats)

| Presentation item | Already in v3.3 | Gap |
|---|---|---|
| value-oriented expression language, `let`, `fn`, `if`, `for`, `while`, `match`, blocks | §8.1–8.3 (grammar lines 1731–1750) | no lambdas beyond `_`, no command-juxtaposition mode |
| functions as nodes, `export fn`, `@switches` | §8.5–8.6 | only `fn.<name>`; no mounting onto a graph path, no dispatch table |
| typed switch schemas, call-time validation, `@positional` | §8.6 | single signature per verb; no method set per verb |
| `~action` modifiers in the grammar | §8.2 (`action := "~" ident`) | only `~undo` is defined; `~verify`, `~on_fail`, `~dry_run` unnamed |
| units (Size, Duration, Percent), size/duration literals, cross-dimension `E_TYPE` | §8.3, §8.6 | no broadcasting/vector rules stated |
| pipelines `|>`, postfix verbs `v.sort()`, placeholder `_` | §8.4 | no functional/pipe/shell equivalence for one call; `files("md")`-style constructors absent |
| env planes (system…session), per-binary env definitions | §10.1–10.5 | no node-scoped overlay layer nor inline `ENV=val` binding |
| error/undo classes `ExactInverse`, `CompensableWithResidual`, `NonCompensable` | §15.5/§16/§24.6 | — (dispatch table can reuse them) |
| capability family + providers | §11.3 | no generic *verbs* over kinds (multiple dispatch) |
| per-turn grammar for the local SLM (llguidance) | §30, §31, §32 | binding of host capabilities to the grammar is per §32; no change here |

So of the nine, **four are mostly new** (R-LANG-2 dispatch, R-LANG-3 elevation, R-LANG-6 env
overlays, R-LANG-8 mounted methods/builders), **three extend** (§8.2/§8.4 call forms, R-LANG-4/7
selector convergence, R-LANG-9 primitives), **two are UI/typing consequences** (R-LANG-1
type-directed completion, R-LANG-5 call-style invariance).

## 2. Where each requirement lands in v3.3 (target numbering)

| Req | New/changed place | Content to write |
|---|---|---|
| R-LANG-5 call-style invariance | **§8.2** (grammar), **§8.4** (rule 6), §29.1 (`codex-lang` passes) | `call` and `cmd_stmt` productions; "one AST, three spellings"; juxtaposition only at statement start; precedence of `(` vs juxtaposition; a 4-pass lowering table |
| R-LANG-1 type-directed completion | **§8.6.1** (new: `@methods`), **§14.5** (completion algorithm), §14.3 (slot kinds gain `Method(argpos)`) | candidate set = union of active methods' parameter type at the cursor's argument position; narrowing after arg 1; deny sets and grants applied last |
| R-LANG-2 multiple dispatch | **§8.9 Methods and multiple dispatch** (new), §11.3 (capability family), §8.6 (`@switches` → `@methods`) | generic verbs (`copy move remove find filter sort inspect diff set install run`) with method tables: signature → backend → undo class → unit; specificity order; ambiguity → `SlotValue::Unbound(candidates)` / `alternatives[]`; no silent pick (D115) |
| R-LANG-3 namespace elevation | **§8.10 Namespace elevation and the prelude** (new), §11.3, §12 (domains) | three tiers: prelude verbs; contextual domain elevation (by argument kind or focus); unqualified lookup in the capability graph; unique → resolve, multiple → popup, none → nearest three + `E_NO_SUCH_VERB`; shadowing rules (§6 below) |
| R-LANG-4/7 selectors | **§8.11 Selectors and the canonical Query IR** (new), §13.2–13.4, §27.6 | `Query<T>` record (`root, predicates[], projection`) as the one IR; the convergence table ('*.md', "*.md", files."md", files("md"), files.contain("md"), name.matches(/\.md$/), type == "text/markdown"); type-from-content via §13.2; glob literal `'…'`; predicate algebra (`mtime > 24h`, `size < 10MB`, `ext in […]`, `&&`, `\|\|`, `!`) |
| R-LANG-6 env overlays | **§8.12 Environment overlays** (new), §10.1 (new plane `node` between `session` and the program), §10.4, §10.5 | `ENV_IDENT = expr` binding syntax (`^[A-Z_][A-Z0-9_]*$`) in call args, `[ENV=val, …]` bracket overlay, `[ENV]` projection; node-scoped overlay immutably inherited down the sub-DAG; validation against the callable's env card; no pollution of siblings; `process.env.[K1,K2]` read; `job[…].dispatch` |
| R-LANG-8 graph-mounted functions | **§8.13 Graph-mounted functions and builders** (new), §8.5 amended, §11.5 | `fn files.markdowns(dir = ".") { … }`, `export fn` → `~/.config/codex/fn/files/markdowns.codex`, node `fn.files.markdowns` with `@desc @switches @source @kind="routine"`, elevated onto the path; a reserved namespace is never mutated, the method is an overlay; collision with a child cell; `PipelineValue` builder chain (`data(…).set(k,v).file.out(name)`) |
| R-LANG-9 primitives, bounded | **§8.3** additions, **§8.14 Value semantics, units and vector operations** (new), §8.8 | broadcast/column arithmetic rules, unit algebra (`Size/Size → Float`, `Duration`, `Percent`), regex strings, string interpolation (`already`), `now()`; explicit exclusions repeated: no classes/meta/operator overloading/FFI/sockets; budgets `E_BUDGET` |
| examples A–E | **Annex S — Language reference and worked examples** (new) | the five examples retyped against current names, each with: lowering, contract nodes, undo class, completion behaviour; plus the grammar as an appendix block |
| the "two-tier interaction" claim | §15.1, §17.2, §30 | the external-agent boundary is already `intent.plan`/contracts; add the sentence that the local SLM only emits prelude/capability-constrained expressions or a `Contract<Skeleton>` |
| lowering pipeline (4 passes) | **§29.1** (`codex-lang`: canonicalise → dispatch → ground → emit), §27.6 | the passes as crate-level stages; where `Query` lives; where `EnvOverlay` rides on the contract |

## 3. Naming reconciliation (consultation → v3.3)

| Consultation name | v3.3 / proposal |
|---|---|
| `intent_plan({text})` | `intent.plan` (§15.2, §17.2) — same thing |
| `Contract<Skeleton \| Resolved \| Anchored>` | §16 envelope + plan states; adopt the three phase names as the canonical labels: Skeleton (holes), Resolved (grounded, `satisfiable`), Anchored (hash/epoch fixed, runnable) |
| `programs.filesystem.copy`, `capability.copy.files` | `capability.copy` with providers/methods (§11.3); no `programs.*` namespace |
| `files("md")`, `list(".")`, `data(...)`, `process.env.[…]`, `pkg[…]`, `job[…]`, `program(…)` | **decisions 1, 6, 7 below** — aliases vs existing cells |
| `~verify`, `~on_fail`, `~dry_run` | §16 node fields (`postcondition`, `on_fail`, mode) — the modifiers are surface sugar, fixed names listed in §8.2.1 |
| `codex proto`, `codexd` | contract §16, daemon (§6, §29) |
| 2B/3B SLM + llguidance per-turn grammar | already §30/§32 (D-geo); this round only binds "grammar-constrained emission" to the language prelude |

## 4. What the bump would look like

- **v3.4** (Edition 3.4) — new §8.9–8.14 (six subsections), amendments to §8.1–8.6, §10.1, §11.3,
  §13.2, §14.3–14.5, §16.2, §27.6, §29.1, §30/§32 (one paragraph each), new **Annex S**; ~400–500
  lines; register rows **R264–R285**, **D-geo 6–8**, **Q-geo 3**; a `review-round-20.md` recording
  C88 with the nine R-LANG ids mapped to the register.
- Checks: same `check4.py` table/numbering pass; every consultation example executed against the
  grammar in §8.2 (a table of example → parses/is a Query/is a call).

## 5. Decisions I need from you before writing

| # | Question | Recommended |
|---|---|---|
| **D-1** | Are `files`, `list`, `process.env`, `pkg`, `job`, `data` **alias constructors** in the prelude (mapped onto `fs.*`, `env.*`, `pkg.*`, `jobs.*`) or renames of existing domains? | **Alias constructors**, not renames: `files(...)` = a Query over `fs.cwd`; `process.env` = alias of `env` read in a process context; `data(...)` = a parsed-file value. Existing `fs.*`/`env.*` paths stay; the alias table is a cell `lang.aliases`. |
| **D-2** | Does the shell-juxtaposition mode (`copy a b`) apply only at statement start, or anywhere? | **Statement start only** (like the consultation); inside expressions the parser stays expression-first; a leading known verb followed by whitespace then atoms parses as a call. |
| **D-3** | Single-quoted text: glob literal or string? | **Glob/selector literal** (`'*.md'` → `Query{Glob}`); strings remain double-quoted only (as today). |
| **D-4** | A mounted method and a child cell with the same name: who wins? | Bare `a.b` is the **cell** (existing soundness rule C87-21); a call `a.b(...)` prefers the **method**, and if a cell child of that name exists the completion shows both; defining a method that shadows a built-in verb needs one confirmation and is recorded. |
| **D-5** | Ambiguous dispatch (two methods equally specific): popup, or first-defined? | **Popup / `alternatives[]`** — never a silent pick; same policy as D115. Specificity ordering is Julia-style (more specific type wins), definition order never breaks ties. |
| **D-6** | Uppercase identifiers in argument position: always an env overlay? | Only for callables with an **env card** (programs, `pkg`, `job`, `process`); elsewhere an uppercase name is an unknown switch (`E_NO_SUCH_SWITCH`). Explicit `@env(NAME=val)` is the unambiguous form. |
| **D-7** | `Job` construction: `job[…]` needs a `job` constructor? | Add prelude constructor `job(cmd_or_chain, [env], …)` + `.dispatch()`; `jobs` domain stays the read side (`jobs.<id>.progress`). |
| **D-8** | Do `PipelineValue` builders become a type, or just functions returning values? | **A narrow builder value** (a pipeline with bound transforms), because the fluent example (`data(…).set(…).file.out(…)`) is the consultation's explicit request; no mutable objects, no user-defined types. |
| **D-9** | Register IDs: reuse `R##` with a `(R-LANG-n)` tag, or a separate `RL` namespace? | **Reuse `R##`**, tag in the text ("from R-LANG-2"); one register, no parallel numbering. |
| **D-10** | Does the Rust-side `Query` type replace §14's slot candidate structures, or sit before them? | It **sits before** §14: a selector-lowered `Query` is the *value* a slot holds; candidates stay as in §14.4. |

## 6. Risks the plan flags (answerable in the text, not research)

1. Grammar ambiguity of juxtaposition vs arithmetic/argument lists — contained by D-2.
2. Dispatch table growth (verbs × kinds) — bounded: every method is a row derived from a
   capability/recipe; the table is data, cacheable, and measurable (`codex-lang` tests).
3. Method mounting turning a stable namespace into a user-mutable one — contained by D-4:
   mounts live in `fn.<path>` nodes; the built-in table is never edited.
4. Soundness of `~` sugar: if a modifier name is unknown it is a parse error, not a comment.
5. A second "scripting language" pull: §8.8 and §8.14 restate the hard boundary (no classes, no
   FFI, no ambient IO, budgets).

## 7. What I would **not** do in this bump

No change to §8.7 shell levels, no new `programs.*` namespace, no eval, no operator overloading,
no changes to §30–§32 measurement decisions, no re-opening of D115/D170. The consultation's
roadmap (Step E → …) belongs to the other thread and is not imported.

## 8. Optional research before writing (not blocking)

One fan-out check, if wanted: (a) Julia's method specificity and ambiguity detection, (b) Common
Lisp generic functions and `eql`-specialisers, (c) Ruby/Elixir open-class extension and the
"extend a module without reopening it" pattern, (d) Nushell/fish call-without-parentheses parsing
rules — to confirm the three-tier elevation and dispatch rules against prior art. Estimated gain:
low (the blueprint already cites them); skip unless you want the prior-art section in §8.9.
