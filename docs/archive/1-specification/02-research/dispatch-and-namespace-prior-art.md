# Multiple dispatch, namespace elevation and type-directed completion: prior art

Round-20 annex, 2026-12-24. *verified* = run here that day; quotes read same day. `UNVERIFIED` = no
primary text or run.

## 1. Julia 1.13.5

- Method table keyed on positional types + arity; keywords are not dispatched (`kw(x; a=1)` one method,
  verified); specificity = subtype on the tuple, left to right (`Number`→`Real`→`Int`, verified).
- `Union` competes by subset: `u(::Union{A1,A2})` beats `u(::A)`; `Union{Int,String}` beats
  `Union{Int,AbstractString}`; `Union{Int,Any} === Any`.
- Diagonal rule: a `where` variable twice in covariant position binds one type — `Tuple{Int,String} <:
  (Tuple{T,T} where T)` is `false`, `diag(::T,::T) where T` errors on `(1,"s")` (verified; named in
  `test/subtype.jl:293`).
- Ambiguity: the definition is accepted, the *call* raises `MethodError: m1(::Int64, ::Int64) is
  ambiguous.` Manual: "The order in which the methods are defined does not matter"; the message names the
  missing tie-breaker. `Test.detect_ambiguities(Module)` catches it test-time. Crossing signatures create
  it, unions included: `cs(::Union{Int,Float64},::Int)` vs `cs(::Int,::Number)` (verified).
- World age: 1.13.5 warns "…in a world prior to its definition world…" then MethodError; `invokelatest`
  is the escape.
- Piracy: any module may add to `Base.+`, silently (verified); style guide: "…on types that you have not
  defined … you can crash Julia"; redefining `Base.:+(::Int,::Int)` segfaulted.

## 2. Common Lisp

- CLHS 7.6.6.1: select applicable → "Sort the applicable methods by precedence order, putting the most
  specific method first" → method combination. 7.6.6.2: primary plus `:before`/`:after`/`:around`; most
  specific `:around` first (may `call-next-method`); `:before` most-specific-first, values ignored.
- `eql` specialisers dispatch on identity in the same order; their congruence restriction is UNVERIFIED.
  CPL 4.3.6: inconsistent local orders error at class definition, incomparable methods at call (wordings
  UNVERIFIED).
- No ownership: specialising `integer` is ordinary; tables are per generic function, so equal names in
  different packages do not collide; dispatch is a cached lookup (cost UNVERIFIED).

## 3. Open extension in the OO languages

- Ruby 2.6.10 (verified): reopening `String` mutates every caller; a refinement is lexical (inside `using`
  "refined:hi", outside the class method); `prepend` overlays globally and can `super`; a refinement beats
  it.
- Elixir 1.20.5: first-argument dispatch only; `for: [Atom, BitString]` union list; missing impl →
  `Protocol.UndefinedError`; an `Any` impl is ignored unless `@fallback_to_any true` (verified).
- Swift: extension method chosen by *static* type — `let x: P = S(); x.g()` → "P-ext" though `S.g` exists
  (verified); two extensions → "ambiguous use of 'f()'"; same-type redeclaration → "invalid redeclaration".
- Kotlin 2.5.0: member wins, extension only warned ("this extension is shadowed by a member"); duplicates
  → "overload resolution ambiguity between candidates".
- Rust 1.100.1: inherent beats trait (verified); two traits → E0034; orphan → E0116. C#: extensions rank
  below instance members; a same-signature one is "never called".

## 4. Structured shells

- Nushell: `def greet [ name: string@animals ]`; `@complete` covers all arguments and "Nushell does not
  filter what it returns, so it usually filters on `$token.text` itself"; a completer must be a `def`.
  Two `def`s of one name in a block = parse error (`nu::parser::duplicate_command_def`); a REPL entry
  replaces. `alias` is textual, block-scoped, unusable above its definition. Parens make a pipeline a
  value. Internal/external precedence UNVERIFIED; `^x` forces external.
- fish 4.10.0: function → `fish_function_path` → builtin → `PATH` → `fish_command_not_found`; a user `cd`
  shadows the builtin (`builtin cd`, `command echo` escape); keywords unshadowable; `abbr` is textual only. `complete -c … -r -n -a`: `-r` requires a parameter, `-n` is evaluated at completion time, and
  `-a` does not suppress file completion without `-f` (verified).
- zsh 5.9: alias > function > builtin > external; a function on an alias name is a parse error, a later
  alias wins (verified). `_arguments`: `-optname` separate word, `-optname-` same-word argument,
  `:msg:act` mandatory, `::msg:act` optional.
- PowerShell: Alias, Function, Cmdlet, External — "runs the first help item that it finds"; shadowed items
  stay reachable qualified Sets are unique combinations (≤32,
  one unique parameter "should be a mandatory parameter"); mixed → "Parameter set cannot be resolved using
  the specified named parameters."; undecidable → `DefaultParameterSetName`. `Register-ArgumentCompleter`
  receives command, parameter, word, AST and bound-parameter arguments; `-Native` for externals.

## 5. Type-directed completion

- GHC 9.14.1 (verified): "Found hole: _ :: String", "Relevant bindings", "Valid hole fits include …
  mempty :: forall a. Monoid a => a with mempty @String".
- TypeScript 5.9.3 `typescript.d.ts`: `getContextualType(node: Expression): Type | undefined`,
  `getSignatureHelpItems(fileName, position, options)`. LSP 3.17 kinds: Method=2, Function=3,
  Constructor=4, Struct=22. Typed holes: arXiv:1805.00155v4 (2018-11-20). rust-analyzer/merlin
  expected-type filtering: UNVERIFIED.

## 6. Literal globs, and shadowing

- zsh: a quoted word is literal; `$p` stays literal until `setopt GLOB_SUBST` ("Treat any characters
  resulting from parameter expansion as being eligible for filename expansion") — verified: `print -l $p`
  → `*.zsh`, then files; `"$p"` always literal. fish: `$var` never globs (verified). PowerShell: `-Path` vs
  `-LiteralPath`.
- Shadowing: every shell lets a user definition win silently (fish `cd`, PowerShell Function over Cmdlet,
  zsh alias over function); escapes are `builtin`, `command`, `^`, qualification. No shell confirms.

## 7. Verdicts

**(a) Overlay, never mutate — standard, and the mainstream default is the opposite danger.** Refinements,
extensions and per-block `def` are overlays, yet in Kotlin/Swift/C# the member still wins, so the overlay is
dead code completion still offers. The spec's inversion (a call prefers the
mount, D-4) is the Julia/CLOS position, right if the shadowing is *visible*: one confirmation, recorded,
both candidates shown. Caveat: convention is not enforcement — Julia's silent piracy crashed the runtime;
the builtin table must be immutable.

**(b) Ambiguity → popup — standard.** Julia (definition order explicitly irrelevant), CLOS, Rust E0034,
Swift, Kotlin: none picks by position. Counterexamples are *declared* tie-breakers (PowerShell
`DefaultParameterSetName`, zsh refusing the collision) — compatible with a recorded pick; a
first-defined tie-break is not.

**(c) More specific type wins — standard, two caveats.** Specificity is a *partial* order: unrelated kinds
and crossing signatures have no winner, and with `Union` in signatures it stops being decidable pairwise.
Forbid non-comparable kinds in one signature, or ship the load-time scan.

## 8. (a) Mechanism → language → rule/caveat → source

| Mechanism | Language | Rule / caveat | Source |
|---|---|---|---|
| specificity by subtype | Julia | more specific wins; tie errors, order irrelevant; unions by subset; `where` var binds one type | Manual §Methods; probe |
| ambiguity | Julia, CLOS, Rust, Swift, Kotlin | error, never first-defined | MethodError; CLHS 7.6.6.1.2; E0034 |
| overlay not mutation | Ruby refinement; nu block `def` | scoped; member wins elsewhere | probe; nu docs |
| global overlay | Ruby `prepend`; Julia piracy | can `super`; can crash the runtime | probe; style guide |
| extension never overrides | C#, Kotlin, Swift | "never called"/warning/redeclaration; static ("P-ext") | docs; probe |
| method combination | CLOS | primary + `:before`/`:after`/`:around`; most specific `:around` first | CLHS 7.6.6.2 |
| declared default | PowerShell | `DefaultParameterSetName`; error on mixed sets | about_Parameter_Sets |
| glob vs string | zsh, fish, PS | quoted literal; `GLOB_SUBST` opt-in; `-LiteralPath` | docs; probe |

## 9. (b) Take from Julia verbatim, simplify

Take: signature = positional types + arity; specificity = subtype on the tuple,
left to right; ties error and name the missing signature; a load-time scan over the whole table
(`detect_ambiguities` analogue, earlier than Julia's call-time error).

Simplify away: `where` variables and the diagonal rule; invariance; compile-time specialisation; world age
— replace with a table epoch, so a contract keeps the snapshot it resolved against (§16). Union kinds:
flat unions of concrete kinds only, nested unions normalised, the scan rejecting the rest.

## 10. (c) Failure modes of type-directed completion

1. Static vs dynamic type: Swift resolved `x.g()` to "P-ext" for a `P`-typed variable holding `S`; show
   the resolved target, not the name.
2. Shadowed candidates: Kotlin warns, C# never calls; mark or hide them.
3. Silent source unions: fish merged `-a` with the whole cwd until `-f`; declare each source.
4. No filtering: nushell's `@complete` returns raw candidates for the completer to filter.
5. Position overshoot: fish re-offered `run/build/clean` after `run `; advance per consumed word.
6. Over-general fits: GHC lists `mempty` for every hole; cap, prefer exact, separate polymorphic fits.
7. Ambiguity invisible in the list: Rust lists both, errors later; mark the pair (`alternatives[]`).
8. Stale table: return candidate + digest, re-validate at resolution (world-age analogue).

## 11. (d) Precedence for prelude / mounted / builtin / capability

| Tier | What | Rule |
|---|---|---|
| T0 | alias / abbr | parse-time expansion; the name is reserved (zsh, fish, nu) |
| T1 | qualifier: `^x`, `builtin x`, `command x`, `fs.copy` | never shadowed |
| T2 | cell at the written path (`a.b`) | direct addressing, no dispatch (C87-21) |
| T3 | mounted method (`a.b(...)`) | session > user > exported; duplicate in a scope = parse error; shadowing T4 = one confirmation, recorded |
| T4 | prelude / builtin verb | read-only table, Julia specificity |
| T5 | capability elevation (unqualified) | 1 hit → resolve; 2+ → popup; 0 → `E_NO_SUCH_VERB` |

T3/T4: most specific kind wins; tie → `alternatives[]` popup; scan at load.
