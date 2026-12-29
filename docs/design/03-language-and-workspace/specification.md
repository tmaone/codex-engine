# The language, intent and the workspace

*Reading edition — generated from `docs/implementation/spec/` by `tools/docs/build_design.py`. The normative source is the implementation spec; this is the same text grouped for a reader.*


## 8. Language (new in v0.2, from C3)

> **In brief** — *Concept:* the language: grammar, semantics, postfix application, functions as nodes, calls with typed arguments and switch schemas, scripts and shell compatibility levels · *Basis:* C3, C9, C10; the source's request for a general scripting surface · *Stance:* one language over the graph; expressions over cells; side effects only through declared operations · *Implementation:* an AST evaluated by the interpreter; switch schemas derived from recipes, `--help` or observation · *Edges:* §8.8 lists what the language is not allowed to do (no ambient IO, no unchecked shell strings)

v0.1 deliberately stopped at a path grammar plus a fixed verb set (D2). Round 1 rejected that: the
system is meant to "actually have a sort of general scripting language that can accommodate scripts,
or functions, or evaluation/evaluated expressions in the leaf nodes if they exist there, or in the
command line through tui". D23 supersedes D2. What does **not** change is the design target from T4:
intuitive, clean, easy to understand and manipulate. The difference is that the language now
*computes*.

### 8.1 What it is

A small, expression-oriented language whose only ambient noun is the graph. Four properties:

- **Everything is a value.** A cell path is an expression; a block's last expression is its value.
- **Functions are nodes.** `fn greet(...)` defines `fn.user.greet`, a node with `@desc`,
  `@switches`, `@source` — callable by path, visible to recall, inspectable in the TUI. This is
  T3's "a leaf may be the program's instructions" taken literally, and it is why the language and
  the graph are one thing rather than two.
- **No classes, no macros, no user-defined types, no implicit coercions** beyond numeric widening.
- **Errors are values** (`Value::Error`), catchable; an uncaught error at top level fails the
  program with the code and a span.

### 8.2 Grammar

The path surface of §7.2 stays; this extends it with statements and calls.

```
program   := { NEWLINE } stmt { ( NEWLINE | ";" ) stmt }
stmt      := let | fn_def | if | for | while | match | assign | expr
let       := "let" ident "=" expr
fn_def    := [ "export" ] "fn" mount_path "(" params ")" block
mount_path := ident { "." ident }                    # fn files.markdowns(dir = ".") { … }
if        := "if" expr block [ "else" ( if | block ) ]
for       := "for" ident "in" expr block
while     := "while" expr block
match     := "match" expr "{" { pattern "=>" ( expr | block ) } "}"
assign    := [ "set" ] cellpath ( "=" | "+=" | "-=" ) expr          # mutation, gate of §24
expr      := pipeline
pipeline  := postfix { "|>" postfix }
postfix   := primary { "." segment [ "(" args ")" ] | "." "(" args ")" | facet | action | "[" brackets "]" }
facet     := "@" ( ident | string )
action    := "~" ident [ "(" args ")" ]
primary   := literal | cellpath | ident "(" args ")" | "(" expr ")" | block
literal   := number | size | duration | percent | string | "true" | "false" | "null"
           | "[" [ expr { "," expr } ] "]" | "{" [ key ":" expr { "," … } ] "}" | regex | glob_lit
string    := '"' { char | "{" expr "}" } '"'           # interpolation, fish-style
block     := "{" { stmt } "}"
pattern   := literal | ident | "_" | "_" "if" expr
lambda    := ident "=>" expr | "(" [ params ] ")" "=>" expr      # f => f.ext == "md"
brackets  := env_overlay | expr         # overlay if ENV_IDENT[=expr] list, else an index
env_overlay := env_bind { "," env_bind }
env_bind  := ENV_IDENT [ "=" expr ]     # ENV_IDENT matches ^[A-Z_][A-Z0-9_]*$
cmd_stmt  := verb_ident { arg_atom } { action }   # statement start only (D-2): copy a b
glob_lit  := "'" { glob_char } "'"      # '*.md' — a Query, not a Str (D-3)
```

Not in the grammar, on purpose: modules/packages (an `import` of a source file is enough in v0.2),
exceptions (`Value::Error` + `try`), generics, operator overloading, macros.


**v3.9 additions (SR-01…SR-04, SR-06).**

```
expr      := bool_or
bool_or   := bool_and { ( "||" | "|" ) bool_and }
bool_and  := cmp { ( "&&" | "&" ) cmp }
cmp       := pipeline { cmp_op pipeline }            # == != < <= > >= ~= !~ in
primary   := … | ENV_IDENT                            # bare env read (SR-06, §8.3)
string    := short_string | fenced_string | raw_string
short_string  := '"' { char | "{" expr "}" } '"'      # one line; a newline inside = error
fenced_string := "```" … "```"                        # Markdown fence, whole lines (SR-04)
raw_string    := "r" ( short_string | fenced_string ) # no interpolation, no escapes
stmt      := … | expr redir path_expr | block redir path_expr
redir     := ">" | ">>" | "!>" | "!>>" | ":>" | ":>>" | "<"
```

- Precedence, low → high: comparisons; `|`/`&` (the eager pair, equal); `||`/`&&` (equal, left-associative);
  `|>`; postfix. Parentheses override.
- `->` is an accepted alias of `|>` (display `▷`); `'…'` stays the glob literal (D-3).
- **Glyph layer (SR-03).** The canonical source is ASCII; display may show glyphs; typing either form
  is accepted and normalised by the lexer. `|>`/`->` ▷ · `=>` ⇒ · `&&` ∧ · `||` ∨ · `&` ⋏ · `|` ⋎ ·
  `!` ¬ · `!=` ≠ · `>=` ≥ · `<=` ≤ · `~=` ≃ · `!~` ≄ · `..` ‥ · `in` ∈ · `==` ≡ · `=` ≔. Keyword
  aliases `and or not in`; LaTeX names in the REPL (`\\to \\land \\lor \\lnot \\ne \\ge \\le \\simeq
  \\in \\cdots`). `codex glyphs` prints the table; `glyphs = off` gives ASCII; copy default = glyphs,
  `copy = glyphs | typed`; single-width guaranteed with ASCII fallback.
- **Fenced string (SR-04).** Closing fence alone on its line; a longer fence when the content has
  backticks; common leading whitespace stripped; `{expr}` interpolation; `r` prefix = literal.
  The REPL and `codex run` keep reading an open fence until it closes. No heredoc, no `<<`/`<<<`.

### 8.3 Semantics

- **Truthiness**: `null`, `false`, `0`, `""`, empty list/map are false; everything else true.
- **Equality and comparison** are **type-strict partial** relations: `PartialEq`/`TryOrd` per type
  (structural for `List`/`Map`/`Table`; IEEE-754 `totalOrder` or NaN-rejection for `Float`;
  `E_TYPE` for cross-type or cross-dimension comparisons such as `Size` to `Str`, and for
  unorderable `Regex`/`Closure`/`Stream`/`Opaque`).
- **Pipelines**: `a |> f` ≡ `f(a)`; `a |> f(x)` ≡ `f(a, x)`. `|>` is left-associative.
- **Boolean chains (v3.9, SR-01).** `&` and `|` are the eager pair: both operands evaluate (pure
  expressions only — an execution there is `E_TYPE`); result Bool. `&&` and `||` are the shell
  chains: the left operand is evaluated (truthiness below); a falsy `&&` or truthy `||` skips the
  right — it is **not** evaluated; otherwise the right evaluates **and may be an execution** (verb
  call or command statement). If an eager operand errors the sibling is not evaluated and the error
  propagates. A chain's result is the truthiness of the last evaluated operand; false when skipped.
- **Redirects (v3.9, SR-02).** `>` stdout · `>>` append · `!>` stderr · `!>>` append · `:>` both ·
  `:>>` append both · `<` stdin (path-typed; §19.3 containment). A redirect belongs to the execution
  it follows (per step); a trailing redirect is the chain's output (a chain has one output — the last
  step's value); a redirect on a mid-chain step diverts that stream and nothing passes on; a block
  with a redirect (`{ … } > f`) is a group redirect, the uniform whole-group form; `:>` interleaves
  both streams into one file.
- **Environment reads (v3.9, SR-06).** A bare `ENV_IDENT` in expression position is exactly
  `env.<NAME>` — the same typed value, the same planes (§10). In argument/bracket position the §8.12
  overlay rule (D-6) is unchanged. Unset → `E_ENV_UNSET` (naming the variable and the planes
  searched); an empty value is a set value (the empty string). `FOO = v` writes `env.FOO@session`;
  `env.FOO@universal = v` writes the persisted plane (§10.1). Secret-shaped names read as handles
  (§19.5); interpolating one yields the handle placeholder; `exec` resolves at spawn. Lower/mixed
  case names are read by path (`env.http_proxy`). No `$VAR`; `VAR=value cmd` is not a prefix.
- **Fenced strings (v3.9, SR-04).** `"…"` is one line, interpolating `{expr}`; the backtick fence
  is the multiline literal (dedent, interpolation); `r` prefix is raw; escapes in interpolating
  strings `\n \t \\ \" \{ \}`. A fenced literal is its content after dedent; `|>` feeds a
  Str's UTF-8 bytes; `<` is the file input; a pasted `<<EOF` is a syntax error.
- **Scoping** is lexical; blocks introduce scopes; `let` shadows. Closures capture by value
  (immutable); shared state goes through cells, which is where the write gate lives.
- **Recursion** is allowed with a depth cap; **iteration** has a step cap. A script run through
  MCP has a wall-clock budget (default 5 s, `exec.timeout`) so an agent cannot wedge a session; the
  budget is reported as `E_BUDGET`, never a silent kill.
- **Determinism**: no hash-ordered iteration is exposed. Maps preserve insertion order; sorts are
  stable; any nondeterministic builtin must say so in its `@desc`.

### 8.4 Postfix application, and order-free composition (C9)

The note's examples (`ps.sort.top`, `ps.("fish").cpu`) ask for verbs to be applied by name on a
value, in any order the author likes, not only through pipes. Rules:

1. After a `.` on a **value**, a segment is **always a child/field lookup**. Verb application is
   spelled `v.name(args)` or `v |> name`: `.` no longer falls back to a verb when no child exists
   (round 14, C87-21; the fallback let untrusted data name a verb and silently change semantics).
2. **Parentheses force the verb.** If a value has a child literally named `sort` and you want the
   verb, write `v.sort()`. If you want the child with an argument, quote it: `v."sort"`.
3. `v |> name args` is exactly the same call. There is one call operator, three spellings.
4. Order is the author's. `ps.sort.top(10)` = `top(sort(ps))`; `ps.top(10).sort` is also legal and
   means the other thing. No verb imposes a stage order; a verb declares which kinds it accepts
   (`@switches` includes the input type), so an inapplicable one is `E_TYPE` with the expected kind.
5. `ps.("fish").cpu` is `cpu(ps, "fish")` — shorthand for the common "filter to matching rows, then
   take a field" pattern.

6. **Call-style invariance (v3.4, D172).** `copy(a, b)`, `a |> copy(b)` and the statement-start
   juxtaposition `copy a b` are one `CallExpr` after parsing; the three spellings are surface
   only. Juxtaposition is allowed **only where a statement begins** with a known verb; inside
   expressions the language stays expression-first, so `copy a b + 1` is a call with three
   arguments, not arithmetic. The lowering pass that fuses the spellings is §29.1's pass 1.

The earlier `|>` pipeline examples stay valid; nothing in §7.2 changes.

### 8.5 Functions as nodes

```
fn greet(name, greeting = "hello") {
  "{greeting}, {name}"
}
```

- On definition the node `fn.user.greet` exists: `@desc`, `@switches` (with types and defaults),
  `@source = "~/.config/codex/fn.codex:3:1"`, `@kind = "routine"`.
- `export fn` writes the definition to `~/.config/codex/fn/<name>.codex`; a plain `fn` lives for the
  session. Editing the file is a normal edit of a `.codex` file (same write path, same snapshots).
- Because it is a node, an agent can find it by recall ("what did I write that greets?") and call
  it by path; the TUI completes it. This is the point of making functions nodes rather than
  bindings.
- Functions carry no ambient authority: calling one that mutates still passes the write gate with
  the caller's identity (a function cannot escalate).

**Dotted names (v3.4).** The same `fn` may be defined onto a graph path — `fn files.markdowns(dir)
{ … }` — which mounts it as a method on that path while the definition lives under `fn.*`; the
rules (naming, export path, shadowing, no ambient authority) are §8.13.

### 8.6 Calls, typed arguments, and switch schemas (C10)

The note's target is that neither the user nor the agent should ever have to type `--flag=value` or
read `--help` repeatedly. That needs three pieces: a schema on every callable, typed arguments, and
help as data.

**Schema.** `@switches` on any callable node is a `Table` of

```
{name, short?, type, arity, default, help, multiple?, negatable?, required?}
```

with types: `Bool | Count | Int(lo..hi) | Float | Enum(a|b|c) | Str | Regex | Size | Duration |
Node{kind} | ExistingPath{file|dir|any, follow?} | CreatablePath | Glob | List<T> | OneOf<…>`.

**`@methods` (v3.4, R-LANG-2).** A callable that is a generic verb carries `@methods`: a table of
`{signature, backend, undo, unit, cost, returns, @origin}` rows, of which `@switches` is the
single-row case. A plain program has one implicit method; `copy` has one per (source kind,
destination kind) pair. Dispatch over the table is §8.9; the derivation of a row from a card is
the same as the derivation of `@switches`.

**Derivation**, first source wins, and the origin is recorded in `@switches_origin`: authored
recipe (shipped in the seed: `rg`, `fd`, `fzf`, `bat`, `git`, `eza`, `ls`, `ps`, `sort`, `uniq`,
`tar` …) → **carapace specs** (~1000 commands' flags with descriptions, MIT, imported at build time
by D30 and mapped onto our types; `"carapace"`) → parsed from `--help`/man (heuristic; `"parsed"`,
with `@switches_conf`) → learned from observed invocations (`"learned"`, bounded — see below). A switch with no schema is `Str` and marked
`@switches_origin = "none"`; the TUI shows it as untyped rather than inventing a type.

**Validation is at call time.** The note's example — `--file` must not accept "any path just
because it exists" — is a type, not a check:

| flag usage | its type |
|---|---|
| `rg --file` (read this file) | `ExistingPath{file, follow=true}` |
| `tail -f` (follow a growing file) | `ExistingPath{file, follow=true}` |
| `sort -o` (write this file) | `CreatablePath` |
| `ls`/`fd` standing in a pipeline | `ExistingPath{dir}` |

So `bin.tail(follow=~/nope)` fails before spawn with `E_ARG_TYPE`, the expected type, and the help
line; `bin.rg(needle, dir, glob="*.fish")` passes a checked dir. Nothing is coerced from a string
unless the schema says `Str`.

**Help as data, not as a subprocess.** `help(bin.rg)` or `bin.rg@help` returns the schema rendered
as a table; a recall card's `hint` field is built from it. `--help` is never invoked on the hot
path (it is only one of the derivation sources). This is what "the user never types
`--switch --arg --config --whatever`" reduces to concretely.

**Named vs positional.** `bin.rg(pattern, path, glob=…, hidden=true)`: the first positional
arguments are the recipe's declared positional parameters (`@positional`: [pattern, path]);
everything else is named. Unknown names are `E_NO_SUCH_SWITCH` with the nearest three names
(edit distance), which is the same "did you mean" surface as cell paths.

**Learning is bounded.** A `learned` switch is only written to the user's cache after *n* (5)
successful uses of the same name, and is always overridable by a recipe. Guessing a flag's meaning
from one successful run is how a wrapper becomes a source of silent misbehaviour.

**Round-14 (C87-29) `EffectSignature`.** Every toolcard option schema carries an
`effect: EffectSignature` (`read_path`, `write_path`, `create_path`, `delete_path`, `pkg_mutate`,
`net_io`, `pure`). One pure function `derive_effects(&Contract<Resolved>) -> EffectSummary` feeds
`GraphAnchor` read sets, §28.2 leases, §15.5 risk class, parallel commutativity, and the
no-undeclared-effects check (R209). Effects are derived statically from typed switch schemas
(`ExistingPath`, `CreatablePath`); a node's observed delta outside its declared effect fails the
node.

### 8.7 Scripts, and shell compatibility levels

- `codex run script.codex args…`; `#!/usr/bin/env codex-run` on a `*.codex` file; `codex install
  script.codex` symlinks it as `bin.user.<name>`.
- The standard library (seed, authored): `sort uniq take drop filter map len sum avg min max group
  join split lines`, `parse/json|yaml|toml|plist|csv` and their `render/`, `glob match replace`,
  `which`, `exists`, `read`; writes go through `set` (the gate), never a `write()` call.
  **List vocabulary (v3.9, SR-07):** `+` concatenates lists (and strings); `append prepend remove_at
  insert_at reverse flatten zip enumerate first last`; slice `xs[a..b]`; predicates `any(p) all(p)
  find(p) count(p) index_of(v) is_empty`; `sort(by = …) unique(by = …) group(by = …)`; set ops
  `intersect diff union`; `fold`/`reduce`; `each` (gated). Pure — they return a new list; the
  element type is preserved (`List<Path>` stays `List<Path>`, mixed elements `E_TYPE`, shape
  mismatch `E_SHAPE`); composable in either order (§8.4). Example: `"/opt/bin" in PATH` ·
  `PATH |> join(":")` · `PATH = ["/opt/bin"] + PATH`.

**Shell compatibility by level** (C3's "broad surface to start with, then broaden"):
NG3's rejection is language-level; POSIX compatibility is a separate, bounded promise. Levels are
declared so that a user knows what a `.codex` script is allowed to assume:

| Level | Surface | Status |
|---|---|---|
| **L0** | call external binaries with typed argv, value pipelines | **v0.2** |
| **L1** | text pipelines to external commands (`dir \|> bin.grep(pat) \|> bin.wc(-l)`) with line-stream values; boolean chains `&&`/`||` | **v0.2** |
| **L2** | globs, `$var` expansion, `$( )` | v0.4 |
| **L3** | POSIX-ish control flow and function syntax enough to run simple existing scripts unmodified | aspirational, explicitly not a compliance claim |

Redirection (`>`, `>>`, `!>`, `!>>`, `:>`, `:>>`, `<`) and the boolean chains are **language
syntax from v3.9** (SR-01, SR-02), not level-gated; `&&`/`||` appear in the L1 row as the learned
shell habit, and the redirects were in older scripts' L2 assumption.

A `.sh`/`.bash` file is *not* executed by `codex run` at any level below L3; it is a text file that
`bin.bash` can run. Saying that plainly prevents the worst kind of half-compatibility.

### 8.8 What the language is not allowed to do

- No network, no process spawn except through `exec`/`bin.*` (which the grant gates), no
  filesystem access except through the graph. The language has no ambient I/O: that is what makes
  it safe to run from an agent and testable in `Local` mode.
- No eval of a string into code, ever. A config value is data; interpolation happens at compile
  time in our own parser, not at run time on data (§19.1).
- No unbounded loops (step cap), no unbounded recursion (depth cap), no unbounded output (the
  `exec.max_output` cap applies to values coming from processes).


**Round-14 (C87-16) `EvalBudget`.** A script evaluated for an agent runs under
`EvalBudget { max_steps, max_depth, max_heap_bytes: 32 MiB, deadline }`, checked on every
allocation and loop back-edge; exceeding it returns `E_BUDGET` (never OOM). `StreamHandle`s are
capped at 16 per client with a 30 s idle TTL and explicit `stream.close`.

### 8.9 Methods and multiple dispatch (v3.4, R-LANG-2)

An action verb in the prelude is a **generic function**, not a single operation. `copy` is not one
program: it is a small table of **methods**, each keyed by the kinds of its arguments, and the
call dispatches on what the arguments *are* — a path, a config cell, an environment cell, a
table. This is Julia's multiple dispatch applied to the graph's kinds, and it is what lets one
word work across `fs`, `config`, `env` and a table without a sprawling `if` inside `copy`.

**The method row.** Every method has the same shape, and it is the same row whether the backend is
a Rust routine, a tool card or a mounted function:

```
Method := { verb, signature: [Kind, …], input?, backend, undo: UndoClass, unit, cost, returns,
            @origin: prelude | recipe | capability | mounted, @doc }
UndoClass := ExactInverse | CompensableWithResidual { note } | NonCompensable
```

`Kind` is the closed dispatch vocabulary — deliberately small, the same kinds `@switches` already
uses plus the cell kinds of §7: `ExistingPath{file|dir|any}`, `CreatablePath`, `File`, `Dir`,
`Collection<T>`, `ConfigCell`, `EnvCell{plane}`, `Cell<T>`, `Table`, `Stream`, `Builder`, and the
scalars (`Str`, `Int`, `Float`, `Size`, `Duration`, `Percent`, `Regex`, `Bool`). The subtyping is a
lattice: `File < ExistingPath`, `Dir < ExistingPath`, `Collection<File> < Collection<ExistingPath>`,
`ConfigCell < Cell<T>`, `Table < Collection<Record>`.

**The table for `copy` (the example the blueprint gave, spelled in our kinds):**

| Signature | Backend | Undo class | Notes |
|---|---|---|---|
| `copy(ExistingPath{file}, CreatablePath \| ExistingPath{dir})` | `fs.copy` — clone on APFS/ReFS, else `cp`/`rsync` by card | **ExactInverse** (remove the new target) | dry-run: `cp -n` into staging; destination basename or rename rule shown |
| `copy(Collection<ExistingPath>, ExistingPath{dir})` | `iterate` of the file method over the set | per-item `ExactInverse` in one txn | an `enumerate` node first; bound and counted |
| `copy(ConfigCell, ConfigCell)` | write gate patch of the destination block with the source's **typed** value (§24) | snapshot diff restore | source read in the graph, not a text copy; adapter validates both sides |
| `copy(EnvCell{planeA}, EnvCell{planeB})` | plane writer (§10.4): a config-file patch or a consented API call | plane undo | copying a secret copies a handle, never a value |
| `copy(Table \| Stream \| Record, CreatablePath)` | serializer by destination extension (`json`, `csv`, `toml`, `yaml`, …) | snapshot restore | the type decides the format; no implicit `Str` coercion |
| `copy(Table \| Stream, Clipboard)` | sink writer | **NonCompensable** | a clipboard write is never undoable; the contract says so before confirm |

**Dispatch.** `dispatch(verb, args, ctx)` runs one pass, no backtracking:

1. **Arity** — methods whose arity fits the argument count (with defaults filled).
2. **Applicability** — every argument's kind is within the parameter kind (lattice inclusion;
   `Any` accepts all).
3. **Specificity** — Julia's rule, simply stated: a method *A* is more specific than *B* when for
   every position *A*'s kind is a subtype of *B*'s and at least one is strictly narrower. The
   single most-specific applicable method wins.
4. **Ambiguity** — if several applicable methods are more specific than every other one and none
   beats the rest, the call is **ambiguous**: it becomes `SlotValue::Unbound(candidates)` — a
   popup for a person, `alternatives[]` for an agent (§16.12). First-defined order is never a
   tie-breaker (D173). The definition-time pass also checks the table for ambiguous pairs and
   records a warning, as Julia's method-ambiguity detection does.
5. **None** — no applicable method is `E_NO_SUCH_METHOD`, listing the nearest verbs and the kinds
   `copy` would accept.

The chosen method id is written on the contract node (`method: prelude.copy#2`), so the audit
record says *which* backend ran, not only which word was typed. A mounted method adds a row with
`@origin = mounted`; a capability adds rows with `@origin = capability` (its providers are the
methods, §11.3).

**What the round-20 research changed (v3.5, V313–V319).** Julia's manual is explicit that the
order of method definitions does not matter; its ambiguity is found at *call* time, and its
`detect_ambiguities` can be run earlier. We run that scan at **load time** — a table with an
ambiguous pair is reported when it is built (`codex lang check`), and the diagnostic names the
missing tie-breaker ("`copy(Collection<ExistingPath>, ExistingPath)` and `copy(List<Table>,
CreatablePath)` both apply; neither is more specific") — and the call-time path keeps the same
message. Three simplifications from Julia: **no `where` clauses, no diagonal rule, no invariance**
— a kind is a union of its subtypes, and that is all. A **union kind** is allowed in a signature
and beats a supertype by subset, but crossing unions (`Union{File,Table}` against
`Union{Path,Collection}`) create ambiguity, so a signature with non-comparable kinds passes the
load-time scan like any other. **No declared tie-breaker exists** (PowerShell's
`DefaultParameterSetName` is the precedent for one); without one, an ambiguous call is always a
pick. The table has an **epoch**; a contract node records the `table_epoch` it was resolved under
(our replacement for world age, §16.2's anchor includes it), and a later table change does not
re-point a resolved node. And **the built-in table is structurally immutable**: redefining a
prelude method is refused at definition time, not warned about — Julia's type piracy, which
silently replaces a method of `Base`, is the counter-example (in a probe a redefinition of
`Base.:+(Int, Int)` crashed the interpreter).

### 8.10 Namespace elevation and the prelude (v3.4, R-LANG-3)

`copy` has to be spellable without `prelude.copy` or `capability.copy.fs`. Elevation is how
unqualified names resolve, and it has exactly three tiers with a fixed precedence (D172):

| Order | Tier | Contents | Lookup |
|---|---|---|---|
| T0 | **Alias** | the data alias table `lang.aliases` (§8.10, Annex S.2) | a reserved name; cannot be shadowed |
| T1 | **Qualifier** | a written path — `fn.files.markdowns`, `bin.rg`, `capability.copy.*` | always wins; no search |
| T2 | **Cell at the path** | a bare `a.b` that names an existing cell | the **cell** wins over any method (soundness, C87-21); a call `a.b(…)` is T3 |
| T3 | **Mounted method** | `fn.<path>.<name>` overlays (§8.13): session > user > exported; two mounts of the same name at the same path is a parse error | a mounted method sits above a prelude verb — one confirmation, both candidates shown (§8.10, D-4) |
| T4 | **Prelude verb** | the core generic verbs, always in root scope | `copy move remove find list filter sort inspect diff set install run files data job process env`; plus the **contextual** verbs of the active domain (listed, never guessed) |
| T5 | **Capability** | an unqualified name matched against `capability.*` and the catalogue | unique → resolve; several → unbound (popup); none → `E_NO_SUCH_VERB` + nearest three |

**The order is total: T0 alias → T1 qualifier → T2 cell at the path → T3 mounted method → T4 prelude (with contextual verbs) → T5 capability.** The lookup stops at the first tier that has an answer; a lower tier is never consulted when a higher one matched, and the resolution records the tier and the node (`resolved_by: prelude`). The research adds the T2/T3 split: in most languages a member hides an extension (so a mounted overlay would be dead code), which is why D-4 **inverts** it — a mounted method is reachable by name on a call — and why the inversion is enforced structurally (the mount lives in `fn.*`; the built-in table is never edited) and paired with one confirmation plus both candidates shown. A shell's alias > function > builtin > external order (bash/zsh/fish) is the ancestor of this table; fish's `test`/`set` are unshadowable keywords, and zsh refuses a function on an alias name — the same shape as our T0. Contextual
elevation is **listed, not guessed**: the verb appears in completion with a `context` marker and
its origin, so "ps" inside a container domain is visibly that domain's `ps`; outside it, `ps`
does not suddenly mean something else. Capability lookup is the last resort and never a silent
one: a name that matches exactly one capability resolves; a name that matches several is a pick;
a name that matches none is an error with the nearest three by edit distance.

**The active domain (v3.11, SR-09)** is the root domain of the prompt's location `ctx.loc` (§7.10): in
`sys.devices` it is `sys`. Its contextual verbs — the prelude verbs listed for the node, the domain's own
verbs and the capabilities whose subject is the node (§34) — are offered with the `context` marker at T4
and resolved at that tier; outside those locations they are not offered. At a location a bare name resolves
`ctx.loc` + suffix (T2) and a bare verb takes the location as its implicit receiver. `verbs` (or `help`)
lists what is applicable here.

**Shadowing** (D-4). A mounted method (§8.13) with the name of a prelude verb shadows it for the
calling session after one confirmation from the author; the override is recorded in
`lang.shadowing` with its source path and can be removed. A prelude verb is never edited: the
mount is an overlay in `fn.*`, and an explicit `fn.<path>.<name>` (tier 1) always reaches the
mounted one. The prelude itself is a read-only cell — `lang.prelude` (members, `@version`) — so
"what can I type bare" is a read, not a manual.

### 8.11 Selectors and the canonical Query IR (v3.4, R-LANG-4, R-LANG-7)

Five spellings the user thinks of as the same thing lower to **one** structure, the canonical
selector, before anything is grounded or cached:

```
Query<T> := { root: CellPath, predicates: [Predicate], projection?: Field,
              order?: [Key], limit?: Int, recurse?: Bool, source?: NodeRef }
Predicate := ExtEq("md") | TypeIs(file|dir|symlink) | MimeIs("text/markdown") | GlobLit("*.md")
           | Regex(/…/) | NameContains(…)
           | SizeCmp(op, Size) | MtimeCmp(op, Duration) | Eq(field, value) | And([…]) | Or([…]) | Not(…)
```

| Surface spelling | Lowers to |
|---|---|
| `'*.md'` (glob literal, D-3) | `fs.cwd.select(Glob("*.md"))` |
| `files."md"` / `files("md")` | `fs.cwd.select(TypeOrExt("md"))` — extension **or** type `text/markdown` (§13.2) |
| `files.contain("report")` | `fs.cwd.select(NameContains("report"))` |
| `files(mime == "text/markdown")` | `fs.cwd.select(MimeIs("text/markdown"))` — by **content**, explicitly expensive, cached (§13.2) |
| `files(type == file)` | `fs.cwd.select(TypeIs(file))` — the **entry kind** (file, dir, symlink), never the MIME type |
| `name.matches(/\.md$/)` / `filename.matches(/…/)` | `fs.cwd.select(Regex(/…/))` — one segment out of the `where` clause |
| `fs.cwd.children.where(name.matches(/\.md$/))` | same, as a written query |
| `files("*.log", size > 10MB, mtime < 30d)` | `Glob` ∨ `TypeOrExt`, `And([SizeCmp(>10MB), MtimeCmp(< 30d)])` |

**Rules.**

- A **double-quoted** `"*.md"` is a `Str` (D-3); it becomes a selector only in a selector position
  (`files("…")`, `glob("…")`, `.where(name.matches("…"))`). Only the single-quoted **glob literal**
  is a `Query` on its own. This is the one asymmetry, and it is deliberate: a string is data, a
  glob is a query.
- **Time phrases** (`7d`, `24h`, `> 7d`, `last week`, `since Monday`) are parsed to an absolute
  boundary against the evaluation clock and echoed in the dry-run; a relative phrase is never
  silently widened or pinned at parse time.
- **Convergence is observable.** Every form above produces the same `Query` node, so the same
  cache entry, the same deny-set filter (§14.4), the same `(st_dev, st_ino)` resolution, and the
  same dry-run enumeration ("14 markdown files, 420 KB"). Switching spelling never changes
  semantics; a test asserts the pairs are identical.
**One glob dialect, stated (v3.5, V320–V321).** A glob predicate is not fnmatch: `**` recurses,
`*` does **not** cross `/` (Python's `fnmatch` lets it; git's pathspec lets it while `:(glob)`
does not — two dialects in one tool is exactly the confusion named by the research), `?` and
`[a-z]` stay, `\\` escapes, and **no match is the empty set**, never the pattern as a literal
(bash leaves a literal; zsh errors). A regex is always an explicit `Regex` predicate and never
inferred from a string. Nushell removed implicit globbing of string *variables* in 0.91 for this
reason and still carries two dialects (`nu_glob`, `wax`); we carry one.

**Entry kind and content type are two predicates (correction, V322).** `files(type == …)` is the
entry kind, not a MIME type — `ls | where type == file` is the precedent — and content type is
`mime == "text/markdown"`, a separate, explicitly expensive predicate computed from §13.2's
records (magic first) and cached. `files("md")` is the cheap extension form; it matches files, and
directories with that suffix only with `include_dirs`. The two answer different questions and the
research is plain that conflating them surprises: `fd -e md` matches directories, `ripgrep`
types are extension globs, and only magic knows what a file is.

- `Query` is the **value a selector slot holds** — `files(…)` in an argument position is a
  `SlotValue` of kind `Query<Path>` (§14.3), not a string. §14's grounding then decides: if the
  query names one candidate, it resolves; if many, the `enumerate` node is what runs it.

### 8.12 Environment overlays: scoped bindings on a node (v3.4, R-LANG-6)

The environment is already a set of planes (§10). A binding in a call is one more plane, and it is
scoped to the node: **`node`**, between `session` and `program` in the chain, an immutable overlay
attached to a call and inherited by that node's sub-DAG and by nothing else.

| Spelling | Meaning |
|---|---|
| `cargo(RUST_LOG = "debug", "build", release = true)` | an `ENV_IDENT = expr` binding on a callable with an env card; validated against the card's declared variables |
| `pkg[TMPDIR = "/mnt/fast/tmp", CACHEDIR = "…"].install("duckdb")` | bracket overlay on a node — the same overlay, written outside the argument list |
| `pkg[TMPDIR].install("duckdb")` | projection without a value: the resolver reads `env.TMPDIR@chain` (or the card's default) and **offers** the value |
| `job[AWS_PROFILE, AWS_REGION].dispatch { … }` | a projection: only these variables enter the job's overlay |
| `process.env.[PATH, TMPDIR, RUSTFLAGS]` | a read: the current process's values for these names |
| `@env(RUST_LOG = "debug")` | the unambiguous form, for any callable |
| `@unset(NAME)` / `@clear` | remove a variable for this node / start its environment empty |
| `job(…).dispatch()` → `Handle{id, unit, submitted_at}` | a handle with `status`, `wait`, `cancel`, `logs`; re-dispatch is a new handle, the old one kept |

**Unset, clear, and the order of sources (v3.5, V323–V324).** Two forms complete the set:
`@unset(NAME)` removes a variable for the node (applied **last**, as systemd's `UnsetEnvironment=`
is — it undoes any source below) and `@clear` starts the node's environment empty. A job's
environment is fixed **at dispatch**: the handle's record holds the resolved environment (by name,
secret values by handle), and neither a restart nor a later change of the session re-resolves it
(`at`'s snapshot is the precedent). Sources compose as *node overlay < dispatch arguments < the
job's own declared env*, with any unset last. This is what POSIX's `FOO=bar cmd` cannot express:
the prefix is a grammar special case that leaks on special builtins (dash persists `FOO=bar :`),
cannot clear, and cannot dispatch detached; our overlay is an expression, rendered as a child
environment delta and never exported to the parent.

**Rules.** (D-6) An `ENV_IDENT` (`^[A-Z_][A-Z0-9_]*$`) in an argument or bracket position is a
binding **only** where the callable has an env card — a program, `pkg`, `job`, `process`; in a
routine or a config cell call the same token is an unknown switch (`E_NO_SUCH_SWITCH`, with the
nearest three names). A binding a card does not declare is accepted only with `@env(…)` or after
the switch-name check fails, and is then marked `undocumented` in the audit — the card is a map of
what the program documents, not a gate on the user's own environment. A variable whose value
matches a secret shape is stored as a handle (§19.5); the txn records the names and the handles,
never the values. The overlay is **immutable for its node**: a child `tool` or `iterate` node
inherits it (plane `node` is above `program`), sibling nodes never see it, and the host shell is
never written. `pkg[TMPDIR = …]` lowers to an overlay on the install contract; the value must be
an `ExistingPath{dir}` (or creatable with consent) so a typo is caught before the package manager
runs. Validation against the card is what makes `rigid` variable names safer than POSIX
`FOO=bar cmd`, which is a parser special case applied blindly to whatever program comes next.

### 8.13 Graph-mounted functions and builders (v3.4, R-LANG-8)

A function may be defined **onto a path**, so that the graph itself grows verbs. This is the
language's extension mechanism, and it is the same `fn` of §8.5 with a dotted name:

```
fn files.markdowns(dir: ExistingPath{dir} = ".") {
  dir.list |> filter(f => f.ext == "md" || f.type == "text/markdown")
}
export fn net.listening_by_proc(proc_name: Str) { … }
```

**What a definition creates.** The node `fn.files.markdowns` with `@desc`, `@switches` (from the
typed parameters and defaults), `@source` (file and span), `@kind = "routine"`, and an embedding
so `recall("markdowns")` finds it. `export fn` writes it to
`~/.config/codex/fn/files/markdowns.codex` (the same path rule as §8.5, with the mount path as
directories). The call surface is the mount: `files.markdowns("~/docs")` resolves at tier 2/3 of
§8.10 to this method. The built-in namespace is **never edited** — the method lives in `fn.*` and
is overlaid on the path (D-4); `fn.files.markdowns` is the unambiguous spelling, and lookup of
`files.markdowns` without parentheses is still the child cell if one exists (C87-21's rule).

**What stays true.** Parameters unannotated are `Any`, shown as untyped in completion and in the
card; an annotated parameter is a real signature (`ExistingPath{dir}`), and the call is
type-checked like any other. A mounted function carries **no ambient authority**: a `write_to` or
a `set` inside its body still compiles to a contract node, still passes the gate with the caller's
grants, and still carries its undo class. Recursion is bounded as anywhere (§8.3), and a mount
cannot be defined inside itself.

**Builders (D-8).** A fluent builder is sound only as sugar over an immutable ADT (Calcite's
`RelBuilder`, SQLAlchemy's generative `select()`, Polars' `LazyFrame`), and that is what this is:
each call returns a new builder whose equality and serialisation key is the **canonical AST** it
builds (SQLAlchemy's compile-cache key and Polars' `explain()` are the precedents), not its
identity. Captured values — an env value, a glob literal — are data in the node, never a closure;
an env overlay is snapshotted at dispatch (§8.12) rather than resolved when it runs.

**Builders (D-8).** A few verbs return a **builder** — a value with bound transforms, used for
fluent chains on data:

```
data("sales.csv").set("label[1]", "Legend Label").file.out("legend_sales.csv")
```

`data(path)` parses the file and returns a `Builder` carrying the value and its position; `.set(k,
v)`, `.map(f)`, `.where(p)` return a **new** builder (no mutation of the old one); `.file` and
`.out(name)` are declared members of the builder, not fields, so they are callable and
chainable. On a builder, a `.segment` resolves to a declared member first and to a field of the
value second; builders are not serialisable, compare by structure, and a chain always ends in a
value, a `Query` or a `Contract` — there is no open handle. This is a narrow type, not an object
system: no user-defined types, no methods on user values other than mounted functions, no mutable
state. The expected-type completion of §14.5 dispatches on the **static** kind of the
receiver: a member that applies only to a runtime subtype is never offered, because that is the
class named by the research's completion failure mode (Swift's protocol-extension static
dispatch: the completion shows `S.g`, the call resolves the extension).

### 8.14 Values, units, vector operations — and the hard boundary (v3.4, R-LANG-9)

**Types.** `Null Bool Int Float Size Duration Percent Str Regex List Record Table CellPath
Builder Contract Error Stream Opaque` (the last for what a tool returns and we do not parse).

**Units.** `Size` carries a unit and compares only within one dimension: decimal `kB MB GB TB`
(10³) and binary `KiB MiB GiB TiB` (2¹⁰); `Duration` in `ms s min h d w`; `Percent` 0–100.
Arithmetic is dimensional: `Size / Size → Float` (a ratio), `Size * Float → Size`,
`Size / Int → Size`, `Duration / Duration → Float`, `Size * Percent → Size`, `Duration + Duration
→ Duration`, `date + Duration → date`. Mixing dimensions is `E_TYPE` with both units printed
(`500MB + 3h`). This is §8.3's cross-dimension rule given its arithmetic, and the only operations
defined on a unit are the ones in the table — no unit arithmetic is overloadable.

**Vector operations.** A `List` or `Table` column broadcasts against a scalar
(`prices * 1.25`, `sizes > 500MB`) by the same rules as a scalar operation, element-wise; two
collections of equal length operate pairwise; an aggregate (`sum mean min max count`) reduces.
Length mismatch is `E_SHAPE` with the two lengths. `Size` sums to `Size`; `mean` of a `Size`
column yields a `Size`; division of `Size` by `Count` is a `Size`, of `Size` by `Size` a `Float`.
Broadcast is not a general array language: no broadcasting of nested tables, no rank > 2.

**List operations (v3.9, SR-07).** The list vocabulary of §8.7 is typed and pure — `List<Path>`
keeps its element type through every verb; mixing element types is `E_TYPE`; length mismatch is
`E_SHAPE`. `env.PATH |> sort(by = …) |> unique` is valid.

**Strings and regexes.** Interpolation is the `"{expr}"` of §8.2; a `Regex` is a literal
(`/…/`), `match` returns captures, `split join replace trim lines` are in the standard library;
no string is ever evaluated as code (§8.8).

**The boundary, restated as a list** (beyond §8.8): no classes, inheritance, metaclasses or
interfaces; no operator overloading (dispatch is on built-in kinds only — §8.9); no FFI, raw
pointers, sockets or direct file descriptors; no dynamic `import` of code; no ambient I/O; no
unbounded loops, recursion or output. Every effect is a node in a contract (§16). The language is
expression-oriented, forgiving at parse time, strict at execution time — a permissive surface
over a small, closed semantic core.

## 14. Top-down grounding: from a sentence to a chain (new in v0.12, from C63–C64)

> **In brief** — *Concept:* top-down grounding: bottom-up vs top-down, the skeleton and the slots, slot kinds, constraints (specificity, deny sets, inheritance, uniqueness), the slot UI, the candidate index, the `net` domain, what it never does · *Basis:* C63–C64; slot-filling-prior-art and network-and-macos-nix annexes (fish, carapace, Fig→Amazon Q, inshellisense; CLAM, AmbigQA; lsof vs netstat) · *Stance:* a slot resolves silently only when the candidate set is a singleton with non-inferred provenance and read effect; otherwise it is shown; Enter never accepts ghost text · *Implementation:* ghost text + popup (≤5 with a counter), nested slots, `Ctrl+D` dry-run preview, `?` back to the sentence · *Edges:* `net` is a root domain with declared privilege and partial cells; public-address probes are opt-in and never cached

Rounds 7 to 10 built the **bottom-up** side: tools grounded into cards, types into records,
packages into catalogues. Round 11 asks for the other direction: a sentence, a query, a phrase —
"remove the duplicates in my big folders", "serve this directory on 8080", "the csv from
yesterday" — resolved **down** to a chain whose every part is something on this host, or is
offered back as a slot to fill. This is the layer between language and the contract of §16.

### 14.1 Two directions

| | Bottom-up (the index) | Top-down (the resolution) |
|---|---|---|
| question | what exists, what is it, what can it do | what did the request mean, here |
| built by | grounding (§11), types and catalogues (§13) | the resolver: parse → skeleton → slots → constraints → fill |
| output | `type.*`, `tool.*`, `pkg.*.catalog.*`, `capability.*` | a contract (§16) with every slot filled, or a list of candidates |

Both are needed: the bottom-up index is the vocabulary the top-down resolver fills from. The
intent endpoint of §15 is the persona of the top-down resolver for a whole sentence; §14 is the
mechanism, shared by the prompt (dotted cells, switches, arguments), by the intent endpoint, and
by an agent composing a contract directly.

### 14.2 The skeleton, then the slots

A request is parsed into a **chain skeleton**: nodes with a known `op`, and *holes* where the
request names something but does not pin it down:

```
"serve ~/site on 8080"        → tool(scoresite)  [root=~/site] [port=8080] [bind?] [server?]
"the csv from yesterday"      → iterate(filter)   [dir?] [mtime=yesterday] [pattern=*.csv]
"clean duplicates in ~/big"   → tool(dedupe)      [tool?=fdupes|jdupes|rmlint|fclones] [dir=~/big] [by=size-hash]
```

The skeleton's `op`s come from the capability vocabulary (§15.4); a phrase with no known `op`
stays text and goes to the intent compiler (§15), never to a guess.

### 14.3 Slot kinds

Every hole has a **kind**, and the kind says where candidates come from:

| Kind | Where candidates come from | Example |
|---|---|---|
| `enum` | a cell's values (domains, facets) | `--color=auto\|always\|never`; `dev.db.engines` |
| `path` | the graph: cwd, `ctx.history`, completion of `fs` children; constraining prefix | `~/Pictures/archive` |
| `glob` | `fs` pattern matches | `*.csv` |
| `type` | `type.<mime>` and `dev.files` known types | `text/markdown` |
| `date` | our date grammar (§8) resolved to a day/window | "yesterday" → `[2026-12-20T00:00, 2026-12-21T00:00)` |
| `filter` | a cell + comparator + value; regex | `mtime > 2026-12-20`, `name ~= ^trip` |
| `number` / `math` | a scalar, or an `expr` over earlier nodes | `1000` chunks, `count(n1.out) - 5` |
| `tool` | `capability.*@providers` (+ catalogue, installable) | `fclones` (present) · `rmlint` (installable) |
| `lang` | our own expression grammar, nested | `n1.out \| filter(.size > 1MB)` |
| `chain` | a nested contract or a saved plan | a pipeline saved as `plan:…` |
| `condition` | a boolean expression over cells | `dst is a directory` |
| `env` | configuration planes (§10): a variable and the plane it comes from | `TMPDIR@user-login` |
| `arg` / `switch` | the tool card's options (§11.4) | `-c 4`, `--min-size=1M` |
| `choice` | a fixed set offered by the daemon (strategy, mode) | `replace\|trash\|link` |

A kind may be **typed further** by the op that holds it (`path<dir>`, `number<int>`) and may carry
`inherit` (values the operator always needs: `TERM` and `ENV` for an interactive shell tool,
`LC_ALL` for sorted comparison) — resolved from the planes and unioned into the node, not demanded
from the user.

**Type-directed completion (v3.4, R-LANG-1).** In a call's argument position the expected type is
the union of the active methods' parameter kinds at that position (§8.9): after `copy(` the kinds
are `ExistingPath`, `Collection<ExistingPath>`, `ConfigCell`, `EnvCell`, `Table`; once argument
one is typed the active set narrows and argument two is filtered to that method's second kind,
minus read-only cells, deny sets and paths the caller has no grant for. The same rule fills the
ghost text of a typed call and the `Method(argpos)` slot kind of §14.3. A candidate outside the
expected type is never offered; a type with no candidate is an empty popup with the type named.

### 14.4 Constraints: specificity, exclusion, union

The candidates are constrained **before** they are shown:

- **Specificity.** Having a type record does not make every MIME type a candidate: a `type` slot
  is narrowed by its op (a csv transform offers csv-like types only, ranked by frequency and
  toolset support), and a `path` slot is narrowed by `path<dir>`.
- **Exclusion (deny sets).** Some fills are never offered however valid they look: `/bin`,
  `/usr/bin`, `/usr/sbin`, `/sbin`, `/etc` and other package- or system-owned locations are not
  install targets, not delete roots, not write candidates; a path the user cannot write is
  excluded for write slots; a root-level path needs an explicit confirmation even when the user
  typed it. The deny set is data (`slot.deny.read`, `slot.deny.write`) and every refusal says why.
- **Union (what the graph adds).** A slot's fill may **inherit** what the op requires even though
  the request did not say it: a shell tool gets `TERM`, `PATH`, `ENV` from the session planes; a
  build gets `CC`, `PKG_CONFIG_PATH` from the toolchain; an `http` probe gets the proxy from
  `net.proxy`. Inheritance is computed from the graph (§10 planes, §11 cards), shown in the
  preview, and marked `inherited` in the contract.
- **Uniqueness.** A slot is *resolved* only when the candidate set over **parse ∧ type ∧ safety ∧
  domain** is exactly one, its provenance is not `inferred`, and its effect is read-only. Then it
  fills silently. Zero → `unresolved`, with the closest candidates and why they were excluded;
  more than one → always shown with a counter (`2/5`), never a silent pick. (`git` does the same:
  a hex prefix shorter than four characters is ambiguous by rule, four or more resolves only if
  unique, otherwise the candidates are listed.) The daemon re-checks `satisfiable` (§16.2) so a
  stale fill cannot pass. Asking has a cost too — the clarification research (CLAM, AmbigQA)
  counts an unnecessary question as a failure — so the resolver asks only when the set is not a
  singleton, and prefers the popup (a glance) to a sentence.

**Round-14 (C87-3).** Deny sets, grant roots and leases compare **canonical `(st_dev, st_ino)` keys**
for existing objects and case-folded NFC parent `(dev, ino, name)` keys for new ones; grant roots are
canonicalised once at load (`realpath` / `F_GETPATH`, `/tmp` → `/private/tmp`, strip
`/System/Volumes/Data`), and comparisons on case-insensitive volumes use `_PC_CASE_SENSITIVE`.
String prefix checks (`/etc` vs `/ETC`) are removed.

### 14.5 When it is not unique: the slot UI

Only the slot being filled is asked; the rest of the chain stays visible. The interaction, in the
TUI (the same slot grammar is offered by the repl and as structured fields to an agent):

- **Ghost text** — the best candidate is shown inline, dimmed: `~/Pictures/archive──`. The
  invariant is **Enter never accepts the ghost** — Enter takes what was typed (and runs only when
  nothing is left to fill); `Tab` accepts it, `→` accepts to the next component boundary (Alt+→
  / Ctrl+→ accept one word or path component), typing narrows. Ghost text is only for slots with a
  single strong candidate; when the top two are close, the popup opens with no ghost. (`Tab` as
  accept vs open-menu is a platform split — fish opens the menu, zsh plugins accept — so ours is
  Tab = accept-or-menu with the menu shown once more than one candidate exists; `Ctrl+E` inserts
  the raw value and bypasses candidates.)
- **Popup** — a completion list anchored under the slot, at most five visible with a `2/5`
  counter: candidates with their kind, source (`installed` · `installable` · `from cell` ·
  `inherited`) and the evidence needed to believe one (`fclones — 2.5 MB, present; rmlint —
  installable via nix`). Arrows move, `Tab` cycles, `Enter` accepts, `Ctrl+Space` reopens; `Esc`
  steps back — popup → ghost → bare slot.
- **Nested slots** — accepting a candidate that itself has slots (a `chain`, a `lang` expression, a
  `filter`) opens those slots next; the chain renders as text with the filled parts in place.
- **Preview** — at any point `Ctrl+D` asks the daemon for the `dry-run` (§16.5): what the chain
  would do, counts and all, before any confirm.
- **Escape hatch** — pressing `?` at a slot returns to the sentence ("describe what you want in
  words") so the intent endpoint (§15) re-resolves it; a wrong skeleton is never a dead end.
- **Never blocking** — a slot the user leaves unresolved sends the contract with `satisfiable:
  false` only for nodes that do not need it (a `when` that is false); otherwise the contract waits.

**A slot may hold a query (v3.4, §8.11).** Where the expected kind is a `Query<Path>`, the "value"
is the selector itself — the candidates are not files but the spellings that lower to the same
`Query` (one row, marked `query`), and the enumerate node is what runs it.

### 14.6 The candidate index

Candidates come from the graph, not from a call to a model: `fs` and `ctx.history` for paths,
`type.*` for types, `capability.*@providers` and `pkg.*.catalog.*` for tools (present first, then
installable, ranked by §13.6), `dev.lang.*` for language expressions, the plane cells of §10 for
env values, the tool card's options for switches. The candidate set is a pure function of the
graph and cached; ranking is `match × provenance × context × capability fit` (R168), never
alphabetical-only; a model may *propose* a slot value when a phrase does not map to any cell
(§11.4–§11.5's grounding rules apply: a proposal is `inferred`, and an inferred candidate may never be
the single accepted fill). No mainstream completion engine filters candidates by safety (bash,
zsh, fish, carapace, Fig/Amazon Q and inshellisense all complete syntax only — Fig was sunset in
2024-09-01 and its specs now ship inside Amazon Q Developer CLI; inshellisense is Microsoft's MIT
re-implementation with 600+ specs); the deny sets and specificity budgets of §14.4 are ours.

### 14.7 `net` — a root domain (C63)

Round 11 added the domain: the machine's network state is as much a part of "what is on this host"
as files and processes.

| Cell group | Examples | Source (macOS / Linux) | Rate | Permission |
|---|---|---|---|---|
| `net.iface.<dev>` | `addr`, `addr6`, `mac`, `mtu`, `state` | `ifconfig` / `ip -j addr` | 5 s | none |
| `net.link.<dev>` | `rx`, `tx`, `errs` | `netstat -I en0 -b` / `ip -j -s link` | 1–5 s | none |
| `net.route.default`, `net.routes` | gateway, dev | `route -n get default`, `netstat -rn -anv` / `ip -j route` (JSON on current iproute2, text fallback on older releases; §7.14, D129) | 10 s | none |
| `net.dns` | `servers`, `search`, `resolver[]` | `scutil --dns` / `resolvectl status`, `/etc/resolv.conf` | 30 s | none |
| `net.port.listen` | `{proto, addr, port, pid, proc}` | `lsof -nP -iTCP -sTCP:LISTEN` / `ss -tulpn` (no JSON; `ss` text) | 10 s | **own sockets only**; root for others — the cell says `partial` |
| `net.conns` | state, local→remote | `lsof -i -F pcnPT` / `/proc/net/tcp` | 5 s | own only |
| `net.proc.<pid>` | `rx`, `tx` | `nettop -L 1 -P -J` / nethogs | 2 s | none |
| `net.proxy` | `http`, `https`, `socks`, `pac`, `exceptions` | `scutil --proxy` (SystemConfiguration only) / gsettings, `environment.d` | 60 s | none |
| `net.firewall` | state, rules | `pfctl -s info -s rules` / `nft -j list ruleset`, `iptables -S` | 60 s | **root** |
| `net.neigh`, `net.dhcp.lease` | neighbours; lease | `ndp -an`, `arp -an`, `ipconfig getpacket` / `ip -j neigh`, networkctl | 30–60 s | none |
| `net.wifi` | SSID, quality | `system_profiler SPAirPortDataType -json` (**7.5 s — never on the prompt path**) / `iw` | 60 s | SSID may need Location |
| `net.host`, `net.addr.local` | hostname, local address | `scutil --get`, `hostname` | 60 s | none |
| `net.addr.public` | v4/v6, ASN | third-party probe (five services tested; v4 and v6 differ per service) | opt-in, 5 min | **discloses the client** |
| `net.probe.{dns,http,tls,reach}` | A/TXT; timings; cert `notAfter`; open + RTT | `dig` (no `+yaml` on Apple's 9.10.6), `curl -w`, `openssl s_client`, `nc`, ping | on demand | none |
| `net.reconfig.*` (writes) | dns, proxy, hosts | plan: `networksetup -setdnsservers`, `gsettings set` | — | admin for some |

Two platform facts were measured and change the table: on macOS 27.3 **`netstat` has no TCP table**
(389 rows of unix/kernel-event/pfkey sockets only — `lsof` is the source, and it sees only your own
sockets unprivileged), and **`airport -I` no longer exists**. On Linux `ss` and `nmcli` have no JSON
mode; `nft -j list ruleset` and `networkctl --json=` do. The **Local Network privacy prompt**
(macOS 15+) exempts daemons started by launchd, root processes and command-line tools run from
Terminal or SSH — our TUI and daemon are exempt, a GUI bundle would not be — and `pfctl`/`tcpdump`
need root (`/dev/pf`, `/dev/bpf0` are 0600). Certificate facts: `/etc/ssl/cert.pem` holds 123
certs on this host; on Linux `/etc/ssl/certs/ca-certificates.crt` or `/etc/pki/tls/certs/ca-bundle.crt`,
overridable by `SSL_CERT_FILE`/`SSL_CERT_DIR`, `REQUESTS_CA_BUNDLE`, `CURL_CA_BUNDLE`.

Capabilities: `net.fetch` (curl/xh), `net.dns` (dig/dog), `net.probe` (mtr, ping), `net.listen` (nc, a local server), `net.scan` (nmap, optional, licence noted §3.3). Privilege is declared: `net.firewall`,
`net.dns.resolver`, `tcpdump`-grade reads need root or a grant; everything a normal user can see
is visible without it. `net.*` obeys the same rules as the rest: cells are read-only except through
a plan (`set-dns`, `add-proxy` are writes in the plane sense, §10), and an agent sees `net.ports`
before it binds a port.

**Round-14 (C87-35, C87-37).** Linux `net.proc.<pid>` via `nethogs` is `permission: root /
CAP_NET_RAW` (invoked `nethogs -t`), not `none`; unprivileged reads are `unknown` with `@why`.
`hidepid=2` process/port cells are marked `partial`. `ip -j route` is the default with a text
fallback; `sys.memory.effective_limit_bytes` reads `/sys/fs/cgroup/memory.max`.

### 14.8 What top-down grounding never does

- It never resolves a **denied** path, even to suggest it.
- It never fills a slot from a catalogue without saying that the tool would have to be installed
  (the preview shows the `ensure` step, §15.4).
- It never silently resolves an **ambiguous** slot: two candidates means a question, in the popup
  or in words.
- It never treats a phrase as a slot if it parses as §8 grammar — the grammar comes first, the
  intent endpoint is the fallback.

---

## 15. Natural language: intent, plan, capabilities (new in v0.7, from C50)

> **In brief** — *Concept:* natural-language intent: an intent as a first-class request, the pipeline, grounding the nouns, capabilities (resolve, ensure, learn), the typed plan, verification and the report, ambiguity policy, the agent surface, the transaction, the limits · *Basis:* C50; the nl-intent-planning and example-intents annexes (NL2Bash accuracy, LLMCompiler numbers, Photos library counts) · *Stance:* the nouns are enumerated before a command exists; a plan is a revisable DAG; the model states intent and reads the report · *Implementation:* `intent.<id>` cells; `intent.plan/run/verify/report`; evidence capped at 20 items / 4 KB · *Edges:* Q49–Q56 are the open details; the endpoint is optional, the prompt stays the default

The default way to use the program is the prompt — a dotted cell, a switch table, a graph
traversal — and the agent's way is the same calls with structured arguments. Round 6 names the third
entry: a person (or an agent) who can say *what they want* in a sentence the prompt cannot express,
and get the engine to work out the rest. "Move my recent photos I have downloaded to my photos
archive." "Index and organise the recently produced csv dataset in `~/data/project/dump` according
to json format, and by day."

This is not a chat. It is a **compiler**: a sentence goes in, a typed, reversible, verified
transaction comes out, and the engine is accountable for executing it. The chapter is written so the
scope stays bounded: every noun resolves to the host's own state, every verb resolves to a
capability the host can have, and everything that cannot be resolved is said plainly.

### 15.1 An intent is a first-class request

- **Syntax.** `? move my recent photos I have downloaded to my photos archive` at the prompt (the
  `?` distinguishes it from the namespace grammar of §8, which is unchanged); `:ask …`; a palette
  entry; and `intent.plan` / `intent.run` for the agent (§15.8).
- **It is an object.** `intent.<id>` is a cell with facets: `@text`, `@actors` (who asked),
  `@goal`, `@objects`, `@constraints`, `@success`, `@plan`, `@state`, `@report`, `@confidence`.
  An intent is registered before anything runs, so a session journal entry and a transaction exist
  even when the answer is "cannot, and here is why" (§15.9). `intent` is a **verb in §8**, not a
  second language: `intent.plan("…")` and `intent.run(plan)` compose with everything else, and the
  agent surface uses the same schema.
- **What it is not.** Not a conversation: no small talk, no questions answered, no code written
  for its own sake. Not a replacement for the prompt: the user's default stays the prompt with
  autocompletion, graph traversal and environment transparency; the intent endpoint is for the case
  where stating it explicitly is *harder* than saying it.
- **The contract.** Whatever the user or agent asks for is taken as something **to be made doable
  on this host by any means** — fully known, partly known, or unknown until probed — and the
  engine's first duty is to find out which.

### 15.2 The pipeline

```
  text ──▶ understand ──▶ ground ──▶ capabilities ──▶ plan ──▶ dry-run ──▶ confirm ──▶ execute ──▶ verify ──▶ report
              │             │             │            │         │                         │           │
         intent fields   enumerations  availability/  typed     expected                 jobs,       post-
         (§15.3)         as queries    install/learn   DAG       effect                   txn        conditions
```

Six ideas hold the pipeline together:

1. **The nouns are enumerated before any command is composed** (§15.3) — "recent", "downloaded",
   "photos", "archive" are selectors answered by the graph, not guesses.
2. **Every verb resolves to a capability, and a capability can be ensured** (§15.4) — if the tool
   is absent, installing it is a step in the same plan; if it is present but its usage is unknown,
   discovery fills the gap from the cards (§7.7, §10.5).
3. **The plan is typed and reversible** (§15.5) — steps with preconditions, postconditions, a
   dry-run form, an undo, a retry, a failure branch — not a shell string.
4. **Nothing is done that cannot be checked** (§15.6) — each step says how its effect will be
   verified; the report says which checks passed.
5. **Ambiguity is handled by a rule, not by nerve** (§15.7) — ask when two readings change an
   irreversible outcome; assume when the default is reversible and say so.
6. **It is registered** (§15.9) — intent, plan, jobs, commits, audit and session steps all point at
   one transaction id, so undo, replay and retrospective work.

### 15.3 Understanding, and grounding the nouns

An intent is read into six fields, each of which must resolve to something the graph can answer:

| Field | Example (C50) | Resolves to |
|---|---|---|
| goal | "move … to …" | a verb class (§15.4) |
| objects | "my recent photos I have downloaded" | an enumeration: paths + sizes + provenance |
| destination | "my photos archive" | an indexed location, or a proposed one |
| constraints | "by day", "by 1000 file chunks", "json format" | parameters of a transform/grouping step |
| success | implied: the photos are in the archive and not in Downloads | postconditions (§15.6) |
| fallback | "if that fails, do that instead" | an alternative branch (§15.5) |

**Selectors are queries, not adjectives.** The table below is the grounding dictionary; a selector
that is not in it is a question (§15.7).

| Phrase | Selector | Answered by |
|---|---|---|
| recent | mtime/creation within a window (default 7 d; "today"/"this week" narrower) | `fs.<dir>.children` with `@mtime`; macOS Spotlight `kMDItemFSCreationDate`; `find -newer` cross-check |
| downloaded | provenance: the macOS quarantine/WhereFroms xattr, or membership of `~/Downloads`, or a browser's download directory | xattr `com.apple.metadata:kMDItemWhereFroms`; Linux `recently-used.xbel`; `ctx.dirs.downloads` |
| photos | content type, not extension: UTI `public.image` / mime `image/*` / magic bytes, EXIF when present | `fs.<dir>` typed children; `file --mime-type`; exiftool where installed |
| my photos archive | an indexed location: `~/Pictures`, a registered alias (`ctx.aliases.photos`), or a declared archive root | `ctx`; `fs`; if nothing exists, the plan proposes one and says so |
| csv dataset | files with type `csv` + a parse check on the header | `fs`; `bin.<csv tool>` |
| by day | the grouping key is the file's date of record — content date if a column names it, else mtime, declared | step parameter; the plan prints which was chosen |
| by 1000 file chunks | a chunk size in files, not bytes | `split -l 1000` or the tool's equivalent |
| my two folders | **two** of possibly three duplicates | an ambiguity → ask (§15.7) |

The enumeration is the evidence the plan is built on, and it is shown in the dry-run: "14 photos
(3.2 GB) in `~/Downloads/trip-2020` with a WhereFroms xattr, newest 2026-12-18" — the user sees
what "recent" resolved to before anything moves. On macOS the same question can also go to
Spotlight (`mdfind 'kMDItemContentTypeTree == "public.image" && kMDItemFSCreationDate >= $time.today(-7)'`);
the graph's own walk is primary because it is the same answer the rest of the program sees.

**Provenance is a set of weak signals, not one field.** On the host measured for this round, 3 of
8 files in `~/Downloads` carried `com.apple.metadata:kMDItemWhereFroms`, the same 3 carried the
quarantine flag, and a Spotlight query for `kMDItemWhereFroms` returned no more than `xattr` did;
a browser's history had none. So "downloaded" is the disjunction — WhereFroms, quarantine,
downloaded date, membership of a downloads directory, a browser's own record — and the enumeration
says **which signal matched for each file**. `mv` preserves extended attributes (probed), so a
move keeps its provenance. And any grouping by day names its **date source and timezone** in the
plan: file mtime, a date column, or a filename convention — never an implicit guess.

### 15.4 Capabilities: resolve, ensure, learn

A **capability** is a verb the host can do, named independently of the tool that does it:
`capability.move.files`, `capability.import.photos`, `capability.format.json`,
`capability.group.by`, `capability.dedupe.files`, `capability.install.package`. The registry maps
each capability to candidate implementations from the class catalogue (§7.7) and the index cards,
with the facts a plan needs per candidate: present? version, switches, environment, dry-run flag,
undo method, verification method, licence.

Resolution is three-way, and each outcome is a step or a sentence:

| State | Test | What happens |
|---|---|---|
| **present** | `bin.<tool>` resolves and its card has the switches | use it |
| **present, usage unknown** | `bin.<tool>` resolves, but no card / no matching switch | learn: `--help`, man, §10.5 env cards, inference; a `document` step records what was learned |
| **absent** | `bin.<tool>` does not resolve | ensure: a package step (brew/nix/apt), or a non-installing run (`nix shell`, `pkgx`, `mise x`), or report "cannot on this host" with the nearest capability that exists |

"Ensure" is a first-class step kind (`ensure`), so an intent that needs `jq` or `mlr` or `fdupes`
carries the install in the same transaction, with the same dry-run and the same undo (uninstall).
The order of preference, from the provisioning research: a tool already present; an **on-demand
runner** that leaves no global state (`nix run nixpkgs#…`, 1.35 s cold on this host; `uvx`, 0.57 s;
`npx`, 1.40 s); a global install via the package manager; then `cannot`. Before an install the
plan simulates it (`brew install -n`, `nix build --dry-run`, `apt-get -s`) and records version,
size and reversibility; after it, re-probe and rebind the path. A capability with no provider is
reported unsupported, with what was searched — never replaced by an untyped shell string.

**When two tools do the same thing, the plan says why it chose one** — because it was present, or
because it is the only one that can do the step (e.g. only a deduper can hardlink rather than
delete), or because the user named it. It never silently picks the biggest hammer.

### 15.5 The plan: a typed, reversible transaction

A plan is a DAG of **steps**; a step is one declared operation, not a shell string.

```json
{
  "plan": "01jg…", "intent": "01jg…", "risk": "reversible",
  "steps": [
    {"id": "s1", "op": "enumerate", "selector": "recent+downloaded+image",
     "args": {"dir": "~/Downloads", "window": "7d"}, "out": "items"},
    {"id": "s2", "op": "ensure", "capability": "move.files", "tool": "mv", "if_missing": "skip"},
    {"id": "s3", "op": "move", "tool": "mv", "args": {"src": "$items", "dst": "~/Pictures/archive"},
     "pre": ["dst is a directory", "src ∩ dst = ∅"], "post": ["count(dst) += count($items)"],
     "dry_run": null, "undo": "move-back", "on_fail": "s3b"},   # engine diff, never mv -n (C87-6)
    {"id": "s3b", "op": "import.photos", "tool": "Photos.app", "args": {"src": "$items"},
     "on_fail": "s4"},
    {"id": "s4", "op": "trash", "tool": "trash", "args": {"src": "$items"}, "undo": "trash-restore"},
    {"id": "s5", "op": "verify", "checks": ["dst.count == before + n", "src.count == 0"]},
    {"id": "s6", "op": "report"}
  ]
}
```

Field list, fixed: `id`; `op` (`enumerate`, `ensure`, `move`, `copy`, `transform`, `import`,
`trash`, `verify`, `report`, `shell`); `tool`; `argv` — **an array, never a shell string**; `env`
(resolved from the §10 planes); `cwd`; `inputs`/`outputs`; `preconditions`/`postconditions` as
predicates on cells (`{"kind":"count","path":"…","eq":42}`, `{"kind":"absent","path":"…"}`);
`dry_run` (`{argv, expect_empty}`); `undo` (an op or `null`); `retry`; `timeout`; `on_fail`
(another step id, or `ask`/`abort`/`compensate`); `depends_on`; `idempotency_key` (`<plan>/<step>`);
`compensable` (false for an install or an emptied trash — named at confirmation). The plan itself
carries an **anchor** — the graph epoch and hash it was planned against — and `intent.run`
re-validates the preconditions against the current graph before the first step (compare-and-swap,
§9.4): a plan that no longer matches is `stale`, not executed.

- **No implicit shell.** Pipes are expressed as a chain of steps (`transform` → `transform`), not
  as `a | b`; a step that truly needs a shell says `"shell": true` and its argv is escaped by the
  engine, not by the caller. The research is blunt about why: NL→bash systems reach at best ~49%
  correct structure and ~36% fully correct commands (NL2Bash), and "commands often remain
  executable despite semantic errors" — a typed argv with postconditions is what catches that.
- **Dry-run is a property of every step, and it is two things**: the tool's own preview where it
  has one (`rsync -n`, `rmlint -n`, `fclones … --dry-run`, `czkawka -Q`, `git clean -n`,
  `brew install -n`), **and** the engine's own diff computed from the
  enumeration, which is authoritative — counts, bytes, sample paths. Where the tool has no preview
  at all the engine diff is the whole dry-run, and the plan says so. (`cp -n` is no-clobber, not a
  dry-run; BusyBox `find` lacks `-newermt` and GNU's `-printf` is GNU-only, though macOS `find`
  does have `-newerXY`; `fdupes` and `jdupes` have no dry-run and `jdupes -d` really deletes.)
- **Undo is per step and per plan.** A move is undone by moving back; a trash by restoring; an
  install by uninstalling; a transform by restoring the snapshot taken before it. The plan's undo
  is the reverse of the DAG, and the dry-run text recorded at confirmation is the undo journal's
  first line. `undo: null` forces a confirmation, and a step with no inverse is `compensable:
  false` and shown as such.
- **Risk class** is computed, not typed by the model: read-only › reversible › destructive, from
  the ops and the destination (a write under a managed root is reversible; a delete is not unless
  it goes to the trash). The write gate's rules (§24.2) apply unchanged; the MCP `ToolAnnotations`
  the agent surface publishes (`readOnlyHint`, `destructiveHint`, `idempotentHint`) are the same
  classification, so an MCP host sees the risk before it confirms.
- **Fallback is a branch, not a retry**: `on_fail` names the next step to try (the alternative
  tool, the conservative route), and a `failed` step with an `on_fail` does not fail the plan — the
  report says which path ran.

**Round-14 (C87-6, C87-19, C87-28).** The intent plan's `steps[]` is deleted as a second schema:
the plan is a `Contract<Skeleton>` (C87-19) whose nodes carry typed capabilities
(`enumerate`, `ensure`, `move`, `copy`, `transform`, `import`, `trash`, `verify`, `report`, `shell`)
separate from node `kind`. Dry-run is always the engine's pure diff — `mv`, `cp`, `rm`, `fdupes`,
`jdupes` carry `dry_run: null`. `iterate` nodes write a **per-item compensation entry**
`{item_id, inverse_op, pre_state_witness}` to `state.db` before advancing; `txn.<id>~undo` replays
only committed entries in reverse, verifying the witness. Every op carries one `CompensationClass`
(`ExactInverse`, `CompensableWithResidual { note }`, `NonCompensable`), reconciling §24.6's
"rollback does not undo side effects" with §15.5's undo claim.

### 15.6 Verification, and the report that goes back

Every step that changes something declares a **postcondition** the engine can evaluate against the
graph: `dst.count == before + n`, `json.valid(files)`, `src.count == 0`, `file.exists(path)`,
`count(glob("*.json")) == 24`. Checks are cheap queries on the same cells the plan was built from.

- **A plan is verified when its postconditions pass**; the report gives per-step outcomes, the
  counts, the duration, and the verification result — "moved 14 photos (3.2 GB) to
  `~/Pictures/archive`; 14 present, 0 left in Downloads; checks passed" — not a wall of tool output.
- **What was discovered is part of the report**: tools installed, capabilities learned, assumptions
  made ("treated 'by day' as mtime — no date column"), and what was *not* done.
- **Failure reports what state things are in**, and what the undo would do: a partially applied
  plan is `partially-applied`, not `failed`, and the undo runs from the steps that completed.
- **Counts come from the authority, not from a directory listing.** A macOS Photos library on this
  host held 96,008 items in `Photos.sqlite` (`ZASSET`) against 21,759 files under `originals/` — a
  `find … | wc -l` postcondition would certify the wrong number; an import verifies against the
  library's own count (`Photos.sqlite`, or `osascript … count media items`). A CSV transform is
  verified by `jq -e` on every output plus equal row totals; a dedupe by "reference unchanged,
  redundant count 0, survivor re-hashes". And `du` is not a savings metric for clone files: an
  APFS `cp -c` clone is counted in each file's size (19.5 MB each, 39 MB for the pair), so "space
  saved" is reported as bytes not deleted, not as `du`.
- The report is one cell (`intent.<id>.report`), one prompt block, and one session step; the full
  step-by-step log is in the transaction (§15.9).

### 15.7 Ambiguity, questions, and the cost of assuming

The rule, in one table:

| Situation | Action |
|---|---|
| two readings change an **irreversible** outcome ("my two folders", "delete duplicates") | **ask** — a one-line question, the candidates listed, no plan yet |
| two readings but the default is reversible and likely ("recent" = 7 d; "downloaded" = in `~/Downloads`) | **assume**, and print the assumption in the dry-run with one key to change it |
| the capability is missing and installing is required | **plan the install** and mark it; consent at confirmation |
| the capability cannot exist on this host (no Photos.app on Linux) | **say so**, name what exists instead, offer the nearest intent |

The intent itself may carry the answer — "if that fails, do that instead, and report what was
done" is a fallback branch plus a report, and needs no question at all.

The fuller rule, from the planning research: **ask** when the target set is empty or two anchors
tie, when a destructive step has `undo: null`, for a root or global install, when two candidate
roots tie ("photos archive"), when a budget is exceeded, when a postcondition cannot be measured,
or when a flag has no schema to validate it; **assume** when the step is read-only or inside a
declared root with snapshot undo, on one exact name match, or on a re-run of an approved plan with
the same anchor — and print "assumed X" either way.

### 15.8 The agent surface: structured, so the model does not have to explore

This is the second reason the endpoint exists. An agent's LLM that is asked to "deduplicate my two
folders" today walks the filesystem, builds lists, checksums in its own reasoning, uploads file
names as tokens, and still can pick the wrong folders when the evidence is thin — and every step
of that loop is paid for in tokens. The engine should not make the model do the enumeration.

- **`intent.plan({text, constraints?, dry_run: true})`** returns the plan, the enumerated evidence
  (paths, sizes, counts — structured, capped), the capabilities found or missing, and the
  questions; no filesystem output text, only the facts the plan rests on.
- **`intent.run({plan_id, confirm})`** executes under the agent's grants: a grant for `pkg.install`
  decides whether the `ensure` step may run, a grant for writes decides the rest. Without grants
  the agent gets the plan back and the user confirms.
- **`intent.verify({plan_id})`** re-evaluates postconditions; **`intent.report({plan_id})`** returns
  the report object.
- **Evidence is bounded**: an enumeration is a summary (n, bytes, a sample), not the list, unless
  the agent asks for pages of it; the token cost is a handful of structured facts instead of a
  dozen tool outputs. When the agent does need the list, it is a page of `intent.<id>.items`.
- **The engine's deduper example**: the capability `dedupe.files` resolves to an installed or
  installable deduper (fdupes / jdupes / rmlint / fclones — chosen by what exists and what can
  hardlink), the enumeration is by size then partial hash then full hash (so the model never sees
  file contents), the action is hardlink-or-trash with an undo, and the report is "duplicated 3
  of the 3 folders; 12 files hardlinked; 0 deleted; verified". The LLM's job is to state the
  intent and read the report — which is what it is good at.
- **Why this is worth doing, in numbers** from the field: an agentic loop that interleaves thought
  and action re-sends its reasoning on every step (ReAct); a DAG planner that dispatches ready
  nodes in parallel reports up to 3.7× speedup and 6.7× cost saving at comparable or better
  accuracy (LLMCompiler); SWE-agent's interface work alone took results from 3.8% to 12.47% with
  exploration dominating the traces. The endpoint removes that exploration: the model states the
  intent, the engine enumerates and plans.

### 15.9 Registered: one transaction, every record

`txn.<id>` is the transaction — the intent, the plan, the jobs it spawned, the commits it made, the
files it touched, the audit entries it wrote, and the session step — and it is the object undo,
replay and retrospective work on (§22.10). States: `understood` → `planned` → `dry-run` →
`confirmed` → `running` → `verified` | `partially-applied` | `failed` | `cancelled` | `undone`.
The plan is a cell too (`intent.<id>.plan`), so an agent or a person can inspect a plan it did not
create, and an undo is `txn.<id>~undo`.

### 15.10 Limits (kept deliberately)

- **Grounded.** Every noun resolves to the host's own state; the intent endpoint does not answer
  questions, write software, or reach the network except through the package manager or a tool
  the user already has. It is open-ended in verbs, not in subject matter.
- **Bounded evidence.** Enumeration samples the graph; it never loads file contents to reason
  over. If a check needs the content, a tool checks it and reports a boolean.
- **No silent capability.** An install is a step, a consent, and a report line.
- **The prompt is still the default.** A sentence that is a dotted path, a switch table or a
  boolean is not sent to the planner — the parser recognises the grammar first, and `?` is the
  escape into intent.

---

## 16. The execution contract: frontend → daemon → result chain (new in v0.12, from C61)

> **In brief** — *Concept:* the execution contract: who does what, the envelope, the node kinds, composition, modes, arbitration, the job mapping, the result chain, error classes, what the prior art settled · *Basis:* C61; the execution-contract-prior-art annex (ASL, Temporal, Argo, WDL 1.4, systemd, etcd, k8s) · *Stance:* the client resolves, the daemon arbitrates; a nested contract is a node; a result chain mirrors the contract and may say `uncertain` · *Implementation:* write-set leases with a TTL; blocked jobs report holder and lease; streaming progress events at ≤10 Hz · *Edges:* the envelope is the wire format of §15's plan; `satisfiable` is our field, re-checked by the daemon

The TUI, the repl and agents do not run commands; they **compose a contract** and send it to the
daemon. Round 11 asks for that wire to be a specified thing: what the client sends, what the
daemon may do with it (parse, prioritise, resolve conflicts, execute), and what comes back. The
intent endpoint of §15 is one producer of contracts; the prompt, a staged plan, a scheduled job or
an agent are others — they all speak this one envelope.

### 16.1 Who does what

```
 frontend (TUI · repl · agent · MCP)                       daemon
 ───────────────────────────────────────────               ───────────────────────────────────
 analyse, deduce, synthesise, converge   ── contract ──▶   parse · validate · arbitrate · queue
 fill slots, dry-run preview (§14)                          prioritise · dedupe · resolve conflicts
                                                           execute nodes as jobs · register txn
 render result chain, evidence, diffs    ◀─ result ────   verify postconditions · verdict
```

The client is responsible for **what** is asked (resolution, slots, previews); the daemon is
responsible for **how and when** it runs — ordering, concurrency, conflicts with other clients,
persistence, undo. Everything in a contract is data; nothing in it is a shell string (a node that
must invoke a shell says so, §15.5).

### 16.2 The envelope

**Three phases, one envelope (v3.4, D180).** The names the round-20 blueprint uses are adopted as
the canonical labels of the contract's states: a **Skeleton** has nodes with unbound slots and
cannot run; a **Resolved** contract has every slot grounded and `satisfiable` evaluated; an
**Anchored** contract has the plan hash and the graph epoch bound to it, and is the only form
`mode: apply` accepts (D19/P2). `mode: dry-run` may be sent at Resolved; `apply` requires
Anchored.

One JSON object, fixed fields, each optional unless marked:

| Field | Meaning |
|---|---|
| `id` | contract id (uuidv7); `idem_key` — the client's idempotency key, so a resend never doubles a write |
| `from` | sender: `user:<uid>`, `agent:<id>`, `session:<id>`, `cron:<job>`, `tui:<client>` |
| `on_behalf_of` | the human the work is for (agents act for a user) |
| `session` | session id for journal and replay (§22) |
| `mode` | `dry-run` · `check` · `apply` (default); plus verbosity `silent` · `report` (default) · `verbose` |
| `priority` | `interactive` (default) · `foreground` · `background` · `idle`; a lower class shares the queue fairly |
| `deadline` | absolute time or duration after which the contract is cancelled |
| `wait` | `return` (default) · `stream` · `detach` — how the client wants the result |
| `nodes` | the body: an ordered / keyed list of nodes (§16.3) |
| `postconditions` | checks that must hold after the whole contract for it to be `verified` |
| `rollback` | `auto` on failure · `manual` · `never` — and the undo strategy (`reverse`, `snapshot`, `none`) |
| `satisfiable` | the client's claim, from §14, that every slot was resolved; the daemon re-checks |
| `report` | what the result must include: `summary` (default), `evidence`, `diffs`, `full` |
| `secrets` | handles only (`@secret:name` resolvers), never values (§10, §19) |
| `annotations` | free labels: cause, capability, plan id, intent id (§15) |

**Round-14 (C87-19) — one `Contract<S>` ADT.** `Contract<Skeleton | Resolved | Anchored>` lives
in `codex-proto`: `Skeleton` carries `SlotValue` (`Resolved | Literal | Ref | Unbound(candidates)`)
and cannot be sent with `mode: apply`; `Resolved` has every required slot `Resolved | Literal |
Ref`, making `satisfiable` structural (no `Unbound` on reachable branches) rather than a client
boolean; `Anchored` adds `anchor: GraphAnchor`, `budget: Budget`, `schedule: Option<Schedule>`,
`priority: Priority` and `idem_key`. Node `kind` (`cell | tool | expr | contract | condition |
iterate | parallel | sequence | wait | assert | report | ask`) is separate from semantic
`capability`; the redundant `edges[]` of §27.1 is dropped in favour of per-node `depends_on[]`.
One priority enum everywhere: `interactive > foreground > background > maintenance` (§16.2, §16.6,
§28.1). One `ErrorCode` enum in §17.3 with a total `ErrorCode → ContractErrorClass` mapping (§16.9).

### 16.3 Nodes: what a contract can carry

A node is one addressable thing to do; its `op` names the kind, the rest are its parameters.

| Node kind | What it does | Example |
|---|---|---|
| `cell` | read a cell path | `fs."~/Downloads".files`, `dev.lang.rust.version` |
| `tool` | run a grounded binary with argv (from its card, §11.4) | `{"op":"tool","bin":"rg","argv":["pattern","~/src"]}` |
| `expr` | evaluate our language (§8): arithmetic, regex, string, date, comparison | `count(nodes.n1.out) - count(nodes.n2.out)` |
| `contract` | a **nested contract** — an existing chain run as a node (inception) | `{"op":"contract","ref":"plan:01jg…"}` |
| `condition` | branch on a cell or expression | `{"if":"dev.db.engines.sqlite","then":[…],"else":[…]}` |
| `iterate` | map over a set; sequential or parallel with a concurrency cap | `{"over":"$items","as":"f","parallel":4,"do":[…]}` |
| `parallel` | run branches concurrently, join when all finish or at first failure | `{"branches":[…],"join":"all"}` |
| `sequence` | ordered nodes; a failure follows the node's `on_fail` | |
| `wait` | time or event (a watcher cell) | `{"until":"fs.\"~/Downloads\".count > 0","max":"10m"}` |
| `assert` | evaluate a postcondition; fail if false | `{"check":"count(dst) == 42"}` |
| `report` | emit a result node (a summary, a table, a diff) | `{"format":"table"}` |
| `ask` | ask the user a question (§14.5) — only in interactive mode | `{"slots":["<install dir>"]}` |

Every node shares attributes: `id`, `when` (a condition), `timeout`, `retries` (+ `backoff`),
`on_fail` (`next` · `stop` · `rollback` · `ask`), `depends_on`, `evidence` (what to record),
`postcondition`, `undo`, `silent`/`verbose` override, `label`.

### 16.4 Composition rules

- **Chain** — `depends_on` makes a DAG; a node with no dependency runs when ready. Sequential is
  written by depending on the previous node; the daemon is free to run independent nodes in
  parallel.
- **Nesting** — a `contract` node carries its own nodes; the parent sees one result with a child
  chain attached. A nested contract is validated and arbitrated like any other.
- **Conditionals** — `if` is an expression over cells or earlier results; `then`/`else` hold node
  lists. A false `when` makes the node `skipped`, which is a result, not an error.
- **Iteration** — `iterate` over a set (cells list, glob, result list) with `as`, `parallel` (0 =
  sequential), `join` (`all` | `first_failure`), and a `limit` guard (a high count asks before
  fanning out).
- **Parallel** — explicit `branches`, with a `join` policy; the daemon bounds fan-out by the
  scheduler's slots.
- **Timed** — `wait` on a duration or a watcher cell; `deadline` on the envelope; `timeout` per
  node; `schedule` for "run this later" (emits a `cron`-like job).

### 16.5 Modes, verbosity, and what a result must carry

`dry-run` executes only the nodes marked `pure` (reads, enumerations), evaluates conditions and
postconditions symbolically, and returns the planned effect (counts, diffs, installs) — this is
the preview §14.5 shows. `check` runs reads and predicate checks and reports pass/fail without
writes. `apply` executes. Verbosity (`silent` / `report` / `verbose`) controls how much of the
result chain the client receives, not what the daemon records: the daemon always records the full
chain in the transaction (`txn.<id>`, §15.9).

### 16.6 Arbitration: priority, conflicts, queueing

The daemon is the only place that sees every client's work at once, so it — not the client —
decides the order:

1. **Priority classes** — `interactive` first (the user is waiting), then `foreground`, then
   `background`, then `idle`; within a class, FIFO by arrival, with fairness across sessions
   (no session may hold all slots).
2. **Conflict detection** — before a node runs, its write set (paths, cells, packages, containers)
   is compared with the write sets of nodes currently running and queued. Two writers on the same
   path do not run concurrently: the later contract gets `queued (blocked by <id>)`; a
   higher-priority contract may preempt a queued lower one, never a running one (a running node is
   drained, not killed, the §18.5 update handshake as precedent). A **lease** per write set
   (token + TTL, renewed while the node runs, released on end or expiry) is the mechanism — the
   lock pattern of etcd leases and the optimistic `resourceVersion` check of Kubernetes (a stale
   version is a 409, re-read and re-validate), and systemd's own job-conflict rule (when two units
   conflict and neither is required, the conflicting job wins the transaction). A blocked contract
   reports its **presentation fields**: `blocking_key`, `holder` (contract id + label),
   `lease_remaining`, `queue_position` — the daemon segment (§21.7.2) shows them as
   `queued 1 · blocked by #ab12 · ~6s`.
3. **Deduplication** — the same `idem_key` from the same sender within a window returns the
   existing contract, not a new one.
4. **Optimistic re-validation** — a queued dry-run is stale if the graph epoch moved (§15.5): it
   is reported `stale` and not applied.
5. **Cancellation** — `cancel` cancels queued nodes immediately and sends the running node's
   cancellation token; anything with an `undo` is rolled back if the contract was mid-write.

**Round-14 (C87-9, C87-29, C87-20).** All mutation/execution arbitration goes through one
`ResourceCoordinator`: targets lower to canonical `ResourceKey`s (`File(DevIno)`,
`PendingFile { parent, name_folded }`, `CanonicalPrefix`, `PkgManager`, `Container`,
`DefaultsDomain`); multi-key leases are acquired **atomically in strict `Ord` order**
(all-or-nothing `try_acquire_all`) at the contract/stage boundary, never per node in arbitrary
order. Leases are RAII guards with a monotonic `fencing_token: u64` and are not released while the
holder's process group lives (`SIGKILL` + reap first); TTL expiry cannot orphan a running
mutation. `mutate` and contracts share this one lease table and queue.

### 16.7 From contract to jobs

Each runnable node becomes a job row (§28.3–§28.4) with `contract`, `node`, `started`, `ended`, `exit`,
`cpu`, `output`; children of a node's process become its tree for the `procs` segment. A contract is
`accepted` when validated and queued, `running` while any node runs, and ends `verified` (all
postconditions pass) · `succeeded` (no postconditions) · `partially-applied` · `failed` ·
`cancelled` · `rolled-back` · `deferred` (blocked, retry later).

### 16.8 The result chain

The result is a tree with the same shape as the contract, never flatter:

```json
{ "contract": "01jg…", "state": "verified", "started": "…", "ended": "…",
  "nodes": { "n1": {"state": "ok", "out": {"count": 14},
                    "evidence": {"sample": ["…"], "by": "fs.walk"},
                    "duration_ms": 41, "attempts": 1},
             "n2": {"state": "failed", "error": "ENOTDIR", "on_fail": "asked"},
             "n3": {"state": "skipped", "because": "n2"} },
  "postconditions": [{"check": "dst.count == before + 14", "ok": true}],
  "undo": {"available": true, "handle": "txn:01jg…:undo"},
  "summary": "moved 14 photos (3.2 GB) to ~/Pictures/archive; 0 left in Downloads",
  "child_chains": {"n4": {"contract": "…"}} }
```

Fields per node: `state` (`ok` · `failed` · `skipped` · `cancelled` · `deferred` · **`uncertain`** —
the node ran but its postcondition could not be evaluated, which is a result distinct from
`failed` and never retried blindly), `out` (typed
values, referenced by later nodes as `nodes.n1.out`), `evidence` (bounded: counts, bytes, a
sample), `attempts`, `duration_ms`, `started`/`ended`, `error` (message + kind), `postcondition`
results, `undo` handle, `exit`, and `stdout/stderr` only when `verbose` or asked. Results are
streamed when `wait: stream` (progress events keyed by node id — the daemon status segment,
§21.7.2, is the same event stream).

### 16.9 Errors are classified, not stringified

`invalid` (schema) · `unresolved` (a slot the client left open) · `missing` (binary/capability, with
the `ensure` option) · `denied` (grant or scope) · `blocked` (conflict) · `stale` (graph moved) ·
`failed` (the tool returned non-zero; exit and first lines of stderr) · `timeout` · `cancelled`.
The class decides the retry and the message the client shows.

### 16.10 What the prior art settled

The research (2026-12-21) checked eight workflow schemas and their result formats; four findings
went into the design:

- **Postconditions have a precedent, but a weak one**: WDL 1.4.0 (announced 2026-12-09) added
  `validation` blocks on inputs and outputs, and an output-validation failure retries unless
  `retry_on_validation_failure: false`. Nothing surveyed makes *satisfiability* a first-class,
  machine-checkable field — ours (`satisfiable`, §16.2) is new, and the daemon re-checks it.
- **Idempotency keys are a draft, not an RFC**: the IETF `Idempotency-Key` document (Nov 2026)
  carries a fingerprint and an expiry. Our `idem_key` is scoped to sender + window and also
  fingerprinted (the same key with a different body is an error, not a second contract).
- **History sizes are bounded in the big systems** (Step Functions Standard: 25,000 events,
  90 days; Temporal: 51,200 events / 50 MB) — so the result chain is summarized, with `evidence`
  capped (§15.8, NFR39) and the full record in the transaction, not in the reply.
- **Retry action that doesn't burn a retry**: Airflow 3.4.1 (2026) added `RESCHEDULE`;
  `deferred` in our state set is the same idea.
- **Report shapes worth copying**: Terraform's plan JSON `applyable` / `complete` / `errored`
  and detailed exit codes; GitHub check-run annotations capped at 50 per request (so evidence is
  paginated); Kubernetes `status.conditions` as the canonical pass/fail list; Ansible's recap
  (one line per host, counts by outcome) as the shape of our summary line.

**Round-14 (C87-30).** One `PlanDigest(Blake3)` over canonical `(normalized_nodes, card_versions,
resource_base_hashes)` is reused for the `confirm_token` (`ConfirmScope::Mutation | Contract`),
`idem_key` body fingerprint, `PlanKey` cache identity and PROV-O/OpenLineage artifact digest.
`audit.jsonl` and session records gain a 32-byte `prev_hash` (hash chain). Session footers move
from SHA-256 to BLAKE3. Peer identity uses `SO_PEERPIDFD` (Linux ≥ 5.13) / `LOCAL_PEERTOKEN`
(macOS) alongside connect-time `SO_PEERCRED`/`getpeereid`.

### 16.11 Where this sits

- The **intent** endpoint (§15) compiles a sentence into a contract (§15.5) — the contract is the
  wire format of §15's plan.
- **Top-down grounding** (§14) is how a client fills a contract's slots before it is sent.
- **Toolsets and grounding** (§11–§13) supply what a `tool` node's argv may contain and what
  candidates a slot may show.
- The **transaction** (§15.9) is the record the daemon writes for every accepted contract.

### 16.12 The intermediate response (v1.1, from C65–C66)

A client may send what it has and receive back what the daemon *could* resolve — not a refusal
and not a guess. D1's confirmation carried the use case: the TUI may be opened to dispatch a
sentence, a job or a contract and then closed; the daemon converges on its own; the agent is not
blocked if it moves to something else in between (C65). Two pieces make that work.

**Dispatch without attachment.** `wait: detach` returns at once with `contract_id` and the state
`queued`; the job belongs to the daemon, not the connection. A client that comes back asks
`contract.watch(contract_id, since=<cursor>)` and receives the nodes it missed; the TUI's exit
terminates nothing but its own subscriptions. A client that *is* attached and dies is the same
case (§18.5's client retry: reconnect, resume, no re-send).

**The intermediate response** — returned by `intent.plan`, by a contract in `mode: dry-run`, or
on request (`contract.resolve`) — has four lists and one rule:

| Field | Content |
|---|---|
| `resolved[]` | what converged, with the value, provenance and the constraint that let it through (`~/.Pictures/archive` from `fs.alias`, `renamed-from`? no — `source: alias`) |
| `alternatives[]` | for each resolved slot that had runners-up, the candidates considered with rank and the reason they lost; never empty when the winner was not unique |
| `open_slots[]` | what did not resolve: the slot id, the question it answers, the candidates with their evidence, and what the daemon would pick if the caller says "your choice" |
| `partial` | the contract as far as it is built: nodes whose all slots are filled, ready to run; nodes held back behind an open slot |
| `next[]` | the moves open to the caller: `accept(choice)`, `edit(slot, value)`, `ask(more)`, `run(partial)` |

The **rule**: the response is stable — the same contract resolved against the same graph epoch
gives byte-identical lists, so an agent may diff two responses to see what changed. The response
is for **observation and selection** by an LLM, an agent or the person alike (§14.5's UI is the
TUI's presentation of exactly these lists: resolved → ghost text, alternatives → popup,
open slots → the second-tier question). An agent that wants to select programmatically sends the
chosen values back as a new contract with those slots pinned; a person picks them in the popup.
Nothing in the intermediate response is executed, and no open slot is filled by the daemon on its
own (D115).

---

## 20. The execution chain, end to end

> **In brief** — *Concept:* one request walked through the twelve stages from entry to undo, then a table of what each component provides, assumes and enables, and the failure paths · *Basis:* the rounds 6–12 synthesis; the paragraph is the integration view · *Stance:* the sentence and the typed call meet in the middle at one chain structure · *Implementation:* the stage table is the map; Part IV is the algorithm behind each row · *Edges:* the cost model is a proposal (§27.14)

Part II described the pieces each on its own terms. This chapter walks one request through all of
them, in order, naming at every step what enters, what leaves, which component owns it and what
the step exists to make possible. It is the integration view; the algorithms are Part IV, the
interfaces Part II §17 and the workspace §21.

### 20.1 The twelve stages

| # | Stage | Input | Output | Owner | Makes possible |
|---|---|---|---|---|---|
| 1 | **Entry** | a sentence (`?`), a typed call, a contract, an MCP tool call, a cron hit | a request with a client identity, session and mode | frontend (§17) | one door per surface, one state |
| 2 | **Understanding** | text (optional) | intent record: goal, objects, destination, constraints, success, fallback; or `unparsed` | intent (§15.1–15.2) | a checkable request; the model, if present, only here |
| 3 | **Slot skeleton** | intent fields | chain skeleton with typed slots (enum, path, glob, type, date, tool, lang, …) | top-down (§14.2) | knowing what is missing before anything runs |
| 4 | **Grounding the nouns** | slots with phrases | candidates per slot: cells, paths, types, expressions, with provenance | graph + candidates (§14.6) | "recent" = 7 days; "photos" = `public.image`; "my archive" = `~/Pictures/archive` |
| 5 | **Candidate resolution** | candidates, constraints | filled / ambiguous / unresolved per slot; constraints applied (specificity, deny, inheritance) | §14.4 | silence only when the set is a singleton |
| 6 | **Capability resolution** | verbs and object types | capability ids with providers: present binaries, else catalogue candidates | toolcards (§11.3) | "dedupe" finds `fclones` or `rmlint`, not a name |
| 7 | **Acquisition (if needed)** | a capability with no provider | an `ensure` node: install plan, preview, uninstall | §5.2, §11.6 | a missing tool is a step, not a failure |
| 8 | **Chain construction** | filled slots, capabilities, rules | node DAG: `enumerate → act → verify → report`, with pre/postconditions, dry-run, undo, evidence budget | §27 | a plan that can be inspected before it exists as effects |
| 9 | **Contract** | the DAG | envelope: id, idem_key, mode, priority, wait, satisfiable, rollback | §16.2 | a wire format any frontend can send, any daemon can check |
| 10 | **Arbitration & execution** | contract | jobs, leases on write sets, streamed progress, result chain | §28 | safe concurrency; blocking instead of clobbering |
| 11 | **Verification** | result chain, postconditions | each node `ok`/`failed`/`uncertain`; the report | §15.6 | the difference between "ran" and "worked" |
| 12 | **Record & undo** | txn record | `txn.<id>` linking intent, contract, jobs, commits, snapshots, audit, journal; `~undo` | §15.9, §22, §24.6 | everything can be explained and reversed |

### 20.2 The same walk, in words

*Entry and understanding.* A sentence arrives at the `?` prompt; `intent.plan` is called. The
parser — grammar first, then the optional small model — produces an intent record. Nothing has
been resolved, let alone executed. If the sentence was already typed as a chain (`fs.move …`),
stages 2–4 are skipped and the typed arguments are the filled slots.

*Skeleton and grounding.* The skeleton is the shape of a chain for the verbs it recognised:
`move` needs a source, a destination, a selector. Each slot has a kind; each kind has a resolver:
`path` from `fs` and `ctx.history`; `type` from the merged type records; `date` from a small
grammar ("recent", "last week", "since Monday") mapped to an absolute range shown in the
dry-run; `tool` from the capability table then the catalogue; `lang` from the `dev.lang.*` cells.
Grounding is where the machine's own state enters: the user's `~/Downloads` has fourteen
matching photos *on this host*, and the plan says so.

*Capabilities and acquisition.* Verbs map to capability ids. A capability resolves to providers:
binaries with a tool card, shell builtins, graph routines (pure Rust functions in the daemon:
`fs.copy`, `json.format`, `archive.tar`), or catalogue entries if nothing present can do it. If a
provider must be installed, an `ensure` node is added at the front; the dry-run shows the
install and its size (§11.6), and the rest of the plan is marked "pending acquisition".

*Chain, contract, arbitration.* The DAG is fixed up with the universal stages every chain
carries: `enumerate` (with a bound), `act`, `verify`, `report`, and `undo` metadata per node. It
becomes a contract with `mode: dry-run` first. The dry-run is two things at once: the argv each
tool would receive (with the tool's own dry-run flag where one exists) and the authoritative
change list (paths created, moved, bytes written). Confirmation sends the same contract with
`mode: apply`; the daemon arbitrates against running contracts' write sets, leases the
destinations, and schedules (§28).

*Execution, verification, record.* Each node is a job with a timeout, retry policy and output
capture. Postconditions are evaluated by routines on the result, not by asking the tool:
counts before and after, hashes, the existence of the destination. `uncertain` is a first-class
outcome. The result chain mirrors the contract; the transaction records everything; the session
journal gets its preamble and its steps; `~undo` re-applies the undo of each node in reverse
through the same gate.

### 20.3 What each component enables, assumes, provides

| Component | Provides | Assumes | Enables |
|---|---|---|---|
| graph & cells (§7) | addresses, provenance, epochs | adapters resolve live state | everything downstream by reference |
| language (§8) | typed expressions over cells | the grammar of §8.1 | plans written by hand, tests, scripts |
| write gate (§24) | validated atomic reversible writes | parsers per format | "undo" being true, not hoped |
| recall (§25) | fused discovery into cards | an index, a model tier | finding what you did not name |
| planes (§10) | per-plane environment truth | launchd/systemd/shell sources | explaining any variable |
| toolchains (§11) | named enablement layers, tool cards | managers present or installable | deterministic argv |
| domains (§12) | curated toolsets, languages | first-need consent | a working dev environment on request |
| knowledge seeds (§13) | types, catalogues, classifications | build-time pipeline | candidates before a query |
| top-down (§14) | skeleton and slots | intent records | the sentence as a typed request |
| intent (§15) | intent records, pipeline, txn | stages 1–14 | the natural-language door |
| contract (§16) | a wire format, modes, result chain | arbitration | agents and TUIs on one protocol |
| interfaces (§17) | MCP tools, CLI, schema | the contract | parity (P3) |
| service (§18) | supervision, updates, the daemon segment | the OS managers | always-on, non-interrupting |
| security (§19) | tokens, grants, containment, audit | the trust boundary | an agent that cannot exceed its grant |

### 20.4 The paths that do not succeed

The design names the failure modes because they are where a system like this loses trust:

- **Unparsed** (stage 2): the sentence does not produce a skeleton. The answer is the closest
  plans by recall, and "say it as: …" examples — never a shell string invented on the spot.
- **Ambiguous** (stage 5): two candidates survive. The popup (or an agent's `alternatives[]`)
  settles it; Enter never accepts a guess.
- **No capability** (stage 6): no provider, no catalogue candidate. The report says what is
  missing and what *would* do it, with sizes and licences.
- **Refused** (stage 12/24): the write is denied by a gate rule (managed file, deny path, grant).
  A refusal is a result, not an error: it names the rule and the owner.
- **Blocked** (stage 10): another contract holds the write set. The contract waits, shows the
  holder and the lease, and proceeds when freed.
- **Uncertain** (stage 11): the node ran; the postcondition cannot be evaluated. No retry by
  default; a report that says exactly what could not be checked.
- **Interrupted** (any stage): client gone, daemon restarted, machine slept. The contract is
  keyed; a returning client watches from its cursor; the daemon decides completion from
  postconditions, not from what the client saw.

### 20.5 What the integrated view shows

Three properties only appear when the stages are laid end to end. First, **the sentence and the
typed call meet in the middle**: both produce a skeleton with slots and a DAG, so an agent that
can speak the language needs no model, and a person who cannot remember the path needs no
language. Second, **acquisition is never special**: a install is a node in the same chain, with
the same dry-run, the same undo and the same record (§20.1 stage 7), which is why "install it and
do the thing" is one transaction. Third, **verification is what makes the chain a chain rather
than a sequence**: every node names what it should have achieved, which is what lets a run be
judged after an interruption, and what makes `uncertain` distinguishable from success or failure.

## 21. The terminal workspace (new in v0.3, from C16–C23)

> **In brief** — *Concept:* the terminal workspace: its commitments, geometry and focus, keys and passthrough, four pane kinds, hosting external TUIs, micro-panes, the two bars, themes, the find modal, physics, progress, discoverability, glyphs and borders, metric widgets, the submission echo, depth, the pointer, fonts and themes, motion · *Basis:* C16–C23, C24–C38, C42–C55; six research annexes (tui-paradigms, visual-language, metric-widgets, depth-and-mouse, fonts-and-themes, terminal-motion-status) · *Stance:* keyboard first, mouse included; depth is tonal not shadowed; glyphs degrade by tiers; motion serves change · *Implementation:* ratatui + crossterm with a braille glyph tier and a differential renderer; mouse via `?1000h?1002h?1006h` · *Edges:* the second view (Q41) and the Q40 grid holding remain open

This chapter describes what a person sees and does: the window that opens when the program starts.
It exists because round 2 was almost entirely about it — that user-facing tools are worth keeping
(C16), that they should run *inside* the workspace (C17), that multiplexing must cost the user
nothing (C18), and that the screen should volunteer what is happening (C19–C22). A research annex
(`02-research/tui-paradigms.md`) is behind every recommendation here; claims that rest on it say
so.

### 21.1 What the workspace is, and the commitments it keeps

The workspace is a **view of the graph**. A pane shows a cell, a projection of cells (a listing, a
table, a diff, a recall card), a job, or a hosted program. It holds no fact of its own: what it
shows can always be asked for in the language and answered the same way by an agent.

Six commitments; each is a requirement or an NFR in §B–§C and a design decision in §E.

| # | Commitment | Why |
|---|---|---|
| W1 | **Zero-config first.** Every key, pane, segment, theme and trigger has a working default; the user's file overrides it. A first run with no config is a complete experience | C18: any setup step is a barrier; tmux's barrier is its config, not its features |
| W2 | **Nothing is sidelined.** The best tool for the job is in the workspace whether it speaks JSON or only has a good screen (§7.7 roles) | C16 |
| W3 | **Native in behaviour, not in imitation.** Hosted programs keep their own look and keys; what we give them is the workspace — focus, saving, resizing, theming, the bar | C22: "as if they are native … (not in appearance sense)" |
| W4 | **Quiet by default.** No focus stealing, no updates when idle, no counters that tick with nothing to say | C19, C22 |
| W5 | **Everything visible is attributable.** A pane's header names what it shows, where it came from and whether it is live, stale, masked or unmanaged | §9, §19.10 |
| W6 | **Honest about the terminal.** Capabilities are probed and degraded: truecolor → 256 → 16, graphics refused or handed over, mouse optional, `NO_COLOR` respected | C22; §21.8 |

Layout at a glance:

```
┌─ top bar ─────────────────────────────────────────────────────────────────────┐  ← environment
├──────────────────────────────┬────────────────────────────────────────────────┤
│ view pane                    │ host pane      lazygit          [relay ●]      │
│ fs.~/.config/fish            │                                                │
│  ├─ config.fish        142 B │   (the program's own screen, framed)           │
│  ├─ conf.d/           4 files│                                                │
│  └─ fish_variables     1.2 KB│                                                │
├──────────────────────────────┴────────────────────────────────────────────────┤
│ prompt  ❯ comp.fish.layers                                                    │  ← input (always)
├───────────────────────────────────────────────────────────────────────────────┤
│ ⠋ running pueue 3 · load 1.4 · idx lag 2 s · fish · nix             12:04:31   │  ← activity
└───────────────────────────────────────────────────────────────────────────────┘
```

### 21.2 Geometry, layers, focus (D31)

Four layers, in z-order: **bars** (top and bottom, fixed), the **pane grid** (a binary split tree
of panes), the **dock** (micro-panes, §21.6), and **overlays** (find modal §21.9, editor, palette,
jobs sheet, help, confirm).

- **The grid** is a binary tree: a node is either a leaf (a pane) or a split (horizontal or
  vertical) with two children and a ratio. Default split is 50/50; the ratio is the only thing a
  drag changes. Minimum pane size is 20×4; a split whose child would go below that refuses to move
  (the border flashes, no layout change).
- **The prompt is a pane** (kind `input`) and takes part in Tab cycling. It is the only pane whose
  content is a command in our grammar — everything else is a view.
- **Focus** is one pane. Focus is shown by the border colour *and* a `●` glyph in the header (W6:
  never colour alone). `Tab` moves in reading order; directional keys move by adjacency — the
  neighbour is the pane whose edge is nearest in that direction, not a fixed we/they order.
- **Zoom** (`Alt+z` or palette) makes the focused pane occupy the grid without destroying the tree;
  any focus change or the same key restores it.
- **Layout is state, not session**: the tree, the ratios and each pane's cell path are written to
  `~/.local/state/codex/workspace.toml` on change (debounced 500 ms) and restored at start; a pane
  whose cell no longer resolves opens on its nearest surviving ancestor, never blank.
- **Bars** are one row each; if the terminal has fewer than 12 rows, the top bar is dropped and the
  bottom bar collapses to the state segment. Overlays may cover the grid but never the bars (the
  bottom bar is where a modal's key hints live).

This is deliberately *not* tmux behind a curtain (C17's "not necessarily tmux"): there is no server
socket to configure, no session to attach to, and no prefix to learn. tmux's control mode remains an
option for one program at a time (`host.tmux`, §21.5), not the substrate.

### 21.3 Keys, focus and passthrough (C18, D33)

The rule that makes zero-config possible: **a key means what it means in the focused program unless
the program cannot sensibly claim it.** Globals are the small, reservable set below.

| Keys | Scope | Action |
|---|---|---|
| `Tab` / `Shift+Tab` | native panes and the prompt | next / previous pane (reading order) |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | everywhere | next / previous pane — inside a host pane, where `Tab` belongs to the program |
| `Alt+h j k l` | everywhere | focus the pane to the left / below / above / right |
| `Ctrl+←↑↓→` | everywhere | same, as an alias (where the terminal delivers it, §21.3.1) |
| `Alt+Shift+h j k l` | workspace | move the focused border (resize); `Ctrl+Shift+←↑↓→` as alias |
| `Alt+z` | workspace | zoom / unzoom the focused pane |
| `Ctrl+C` | host pane | sent to the program (its SIGINT), always |
| `Ctrl+C` | prompt | cancel the line; on an empty line, step focus back |
| `Ctrl+F` | everywhere | the find modal (§21.9) |
| `Ctrl+Space` | everywhere | recall palette (as in §17.7) |
| `Ctrl+Shift+P` | everywhere | command palette (every action by name) |
| `Ctrl+Shift+J` | everywhere | the jobs sheet (§21.11) |
| `Ctrl+Shift+O` | host pane | hand this pane over to the full terminal (§21.5), and back |
| `Ctrl+\` | everywhere | quote the next key literally — the escape hatch for any stolen key |
| `Ctrl+g` | everywhere | lock: every key, globals included, passes to the focused program; press again to unlock |
| `?` | prompt | help for where you are (§21.12) |
| `Esc` | overlay | close the top overlay; otherwise focus the prompt |
| `Ctrl+Shift+Q` | everywhere | leave the workspace (asks once if jobs or unsaved edits exist) |

Notes on the design:

- **No prefix key by default — and a prefix when the terminal insists on one.** tmux's `Ctrl+b`
  (zellij's `Ctrl+g`, screen's `Ctrl+a`) exists because a terminal program cannot otherwise
  distinguish its own chords from the programs it runs. We avoid that by default: the global set is
  chosen to be keys that shells and TUIs almost never bind for themselves (the Alt layer,
  `Ctrl+Tab`), and `Ctrl+\` is the universal escape hatch. But the research (tui annex §A.2) found that
  no Alt-based map is universally deliverable: **macOS Mission Control owns `Ctrl+arrows`** and never
  delivers them; **Terminal.app sends `CSI A` for Ctrl+Up and has Option ≠ Meta by default**; kitty
  defaults `macos_option_as_alt = no`; VS Code catches `Ctrl+F`/`Ctrl+P` unless configured.
  So: a startup probe (kitty-keyboard query, then an Alt-delivery test) runs once; if it fails, the
  first run offers the `Ctrl+b` prefix preset with the same second keys, and `Ctrl+g` locks the
  workspace either way, so nothing is ever unreachable. The probe result is stored in config and
  re-testable with `codex tui --probe-keys`.
- **`Tab` is intentionally not global inside host panes.** `Tab` completes in shells, `htop`, `tig`,
  `yazi`; stealing it would be the first thing a user curses. It switches panes where we own the
  pane (prompt, native views) and `Ctrl+Tab`/`Alt+hjkl` always do (tui annex §A).
- **Passing `Ctrl+C` through is a requirement, not a courtesy** (R47): the interrupt must reach the
  program even while a micro-pane or a bar is redrawing.
- **Mouse** is optional: click to focus, wheel scrolls a native pane or a host pane's scrollback
  (or is forwarded when the program enabled reporting), dragging a border resizes, `Alt+click` sends
  a click to the program as a mouse event. With no mouse, every action above has a key or a palette
  entry.
- **Legacy presets** ship as data: `keymap = "tmux"` (prefix `Ctrl+b`, `%`/`"` split, `o` next,
  `h/j/k/l` sized) and `keymap = "zellij"` for muscle memory; the default preset is `codex`.

#### 21.3.1 What the terminal actually delivers

A terminal does not send "Alt+h": it sends `ESC h`. It does not send "Ctrl+←": most modern terminals
send `CSI 1;5D` (xterm modifier parameter 5 = Control), and **some never send it at all** — macOS
Mission Control owns `Ctrl+arrows` system-wide; Terminal.app sends `CSI A` for Ctrl+Up and needs a
manual keyboard mapping for the rest; kitty defaults `macos_option_as_alt = no`; VS Code forwards
`Ctrl+←/→` but catches `Ctrl+F`/`Ctrl+P`/`Ctrl+T` unless told otherwise (tui annex §A.2). That is why
`Alt+hjkl` is primary, `Ctrl+arrows` an alias that appears only when the startup probe sees the
sequence arrive, and the prefix preset (or `Ctrl+g` lock) is the fallback when it does not.
Terminals that honour the *kitty keyboard protocol* (kitty, foot, WezTerm, Ghostty, iTerm2, Windows
Terminal) report modifiers explicitly and separate `Ctrl+I` from `Tab` — the key encoder uses that
when it is negotiated, which is also what makes `Ctrl+Tab` reliable there. Legacy encoding cannot
tell `Ctrl+I`/Tab, `Ctrl+M`/Enter or `Ctrl+[`/Esc apart; the protocol is the only fix.
`Ctrl+arrows` being unavailable is not a defect to work around silently — it is a question (Q19) and
the reason for three paths: Alt keys, the prefix preset, and the palette.

### 21.4 Panes are of four kinds

| Kind | Shows | Source | Focusable |
|---|---|---|---|
| **view** | a cell's children, a table, a recall card, a value's facets | the graph (resolved in the session worker, §4.2) | yes |
| **host** | an external program's own screen (§21.5) | a pty | yes |
| **micro** | one live subject: ports of a PID, IO on a device, a search's progress (§21.6) | a trigger rule + the graph | only when pinned |
| **input** | the prompt, one line, with ghost completion | the grammar | yes |

Every pane has a one-row header unless it is bare (a user setting, default off):

```
 fs.~/.config/fish · 9 children            [live ●] [◈ 142 B]
 comp.fish                                 [6 surfaces] [@stale 2 s]
 lazygit (relay)                           [●] [unmanaged] [exit 0]
 ports · node (pid 51233)                  [micro] [pin] [×]
```

Badges are data, not decoration: `live`/`@stale` from the epoch (§9.5), `@secret` masked, `unmanaged`
from §19.10, `relay`/`handover` from §21.5, `exit n` from the last run, `◈` when a pane is zoomed.

**The view pane is a tree (v3.11, SR-09).** It shows the location `ctx.loc` (§21.20): a graph node's
children (sub-domains, cells, facets, verbs, capabilities) or an fs directory. Rows use the branch glyphs
`├─ └─ │`, the collapse marker `›` (collapsed) / `v` (expanded) and the kind glyphs of §21.13.2 (`●`
node/dir, `○` leaf/file, `◇` unmanaged, `◌` stale). A collapsed row carries one **shape hint** — its child
count by kind and up to three grandchild names in braces, dim, e.g. `6 fields · 1 verb · {percentage health
cycle_count}`; when every child has the same shape, the pattern `6 × {hardware mac device}`. The hint comes
from a cached per-node shape, never a walk; on a narrow pane the brace sample elides first, then the kind
counts, the count stays. Default depth 2: the location's children are rows and each is collapsed with its
hint. `→`/`Space` expands in place; `Enter` on a container enters it (`ctx.loc`), on a leaf opens its
preview, on a verb inserts it into the prompt; `z` zooms. Everything else (facets, tiers, claims, `@origin`)
is in the preview of the selected row, not in the row.

### 21.5 Hosting external TUIs (C17, D32)

The rule from §7.7 step 2 stands — **a TUI is never spawned to answer a value query.** Hosting is
the opposite situation: the program's own screen *is* the answer the human wants. Two modes, one
pane type, a registry that picks per tool.

#### 21.5.1 Relay (default)

```
 ┌ pane (w × h) ──────────────────────────────┐
 │ header row (1)                             │
 │ inner grid (w × h−1) ← the program's screen│
 └────────────────────────────────────────────┘
        ▲ rendered from an emulator model           ▲ bytes in
        │ parse → damage rows → ratatui buffer      │ key events, paste, mouse
   ┌────┴─────────┐                            ┌────┴─────────┐
   │ pty (master) │◄────────── output ─────────│ child (slave)│
   └──────────────┘                            └──────────────┘
```

1. **Spawn.** A pty pair per pane via `portable-pty` (`openpty` + `setsid` + `TIOCSCTTY`; the child
   gets a controlling terminal and its own session). The child's window size is the pane's *inner*
   grid via `TIOCSWINSZ`, not the terminal's: the pane's chrome is a border of one column each side
   and a one-row title, so `cols = max(2, w − 2)`, `rows = max(1, h − 2)`; `LINES`/`COLUMNS` agree.
   Environment: `TERM=xterm-256color`, `COLORTERM=truecolor` when we can render it,
   `TERM_PROGRAM=codex`, and the user's env otherwise — with `@secret` values stripped (§19.10).
   The `TERM` claim is a contract: if we advertise it, we honour it (tui annex §K.7).
2. **Model.** Output is parsed by a VT emulator — `alacritty_terminal` (scrollback, reflow, two
   screens, hyperlinks, mode bits, and messages written back to the pty) behind our own ratatui
   `Widget`; `vt100` was rejected because it cannot answer device queries, which makes programs
   that ask hang (tui annex §K.2). The model is a cell grid per screen buffer (main and alternate),
   attributes, cursor, scroll region, modes. Modes that matter are tracked because behavior depends
   on them: alt screen (1049), auto-wrap (7), application cursor keys (DECCKM, 1), bracketed paste
   (2004), mouse reporting (1000/1002/1003 with SGR 1006), focus events (1004), cursor visibility
   (25), insert/overwrite (4), cursor shape (DECSCUSR), synchronized output (2026 — without it a
   full-screen repaint tears). Scrollback exists only for the main screen (Q23).
   **Replies are part of the model**: DA1, DSR/CPR and XTGETTCAP answers must be written back into
   the child's pty, or the program waits forever for a terminal that already answered.
3. **Render.** Damage rows are copied to a ratatui buffer with their styles; the buffer is drawn
   with the rest of the frame, so the pane needs no separate terminal. Style mapping (SGR → our
   theme) is the only place where the hosted program's colours meet ours (§21.8).
4. **Input.** A `KeyEvent` becomes the bytes the program expects *given the current modes*: `ESC [`
   vs `ESC O` for arrows under DECCKM; `Ctrl+C` → `^C`; paste as a bracketed paste when 2004 is on,
   else raw; mouse events as the SGR sequence when reporting is on; focus in/out as `CSI I`/`CSI O`
   when 1004 is on.
5. **Resize.** The pane's inner size changes → `TIOCSWINSZ` → the kernel sends `SIGWINCH`. Debounced
   at 30 ms, coalesced, never more than one ioctl per frame. If the program does not repaint after
   a SIGWINCH (a handful don't), the model keeps the old grid and the pane shows a one-line hint
   "resized — press Ctrl+L".
6. **Exit.** The pty closes; the modes the child set are dropped with it and ours are re-asserted
   (a child that died while in mouse-reporting mode must not leave the terminal sending mouse
   events); the last screen stays frozen in the pane with `exit n` in the header (frozen, focusable,
   scrollable, closeable). A clean exit can close the pane automatically if the preference is set.

**What relay cannot do, and refuses rather than fakes:**

| Capability | Relay policy | Why |
|---|---|---|
| 256 / truecolour, Unicode, wide chars, combining marks | yes | the model is a cell grid with styles |
| mouse reporting, drag, wheel | yes (§21.5.1.4) | sequences are reconstructible |
| bracketed paste | yes | mode is tracked |
| focus events | yes | mode is tracked |
| window title (OSC 0/2) | mediated: becomes the pane header, not the terminal title | that would be a second writer to the tab title |
| hyperlinks (OSC 8) | passed through as-is where the terminal supports them | we keep them in the model |
| clipboard write (OSC 52) | **mediated** by policy: allowed, refused, or written through our own clipboard call | blind OSC 52 is a leak vector; §19.5 |
| notifications (OSC 9 / 777 / 99) | mediated: become a toast and a bar badge | the program does not know we are a pane |
| bell | mediated: optional visual flash | |
| sixel / kitty graphics / iTerm inline images | **refused** → offer handover | a graphics image is placed by the terminal, at the terminal's cursor; the relay does not own that (Q24) |
| `TERM`-dependent features (it reads `$TERM`) | announced truthfully (`xterm-256color`, not `tmux-256color`) | a program that asks for what we cannot render must see the real answer |
| job control — the child suspending itself (Ctrl+Z → SIGTSTP) | forwarded when the program asks for it, but *suspend* is not offered: a pane has no parent shell to `fg` it; the pane's "stop" is a palette action that sends SIGSTOP/SIGCONT | |

#### 21.5.2 Handover (fallback and alternative)

Some programs are better served by owning the terminal. Handover is plain and total, and it is the
answer whenever relay is unsure:

1. Save our terminal state: termios, cursor visibility, alternate screen, mouse mode, title.
2. Leave the alternate screen and reset the modes our UI installed; show cursor; `tcsetattr` back to
   the saved termios with `TCSADRAIN` — `TCSAFLUSH` would throw away input the user already typed
   (tui annex §K.5).
3. Spawn the program on the *real* terminal (stdin/stdout/stderr inherited; its own process group
   made foreground with `tcsetpgrp`, so `Ctrl+C`/`Ctrl+Z` and job control work natively) and **wait**.
   Never `exec`: a successful `exec` makes restoring our UI impossible.
4. Wait. Our UI is suspended but its state (pane tree, scrollback, jobs) is untouched.
5. Restore everything from the saved state, re-enter the alternate screen, force a full repaint,
   report the exit in the pane header.

The guard is the requirement (NFR22): one RAII object owns the save/restore, and restore also runs
from a `SIGTERM`/`SIGHUP` handler and the panic hook. If any of those fail, the fallback is the
terminal's own "reset" — documented in the help.

Handover is also a *verb*: `Ctrl+Shift+O` on any relay pane hands the same program over and back
(same process, re-attached) — so a user can enlarge a pane to full screen, or answer "this tool
needs graphics — hand over?" with a key.

#### 21.5.3 The host registry

Per-tool policy is data, in `~/.config/codex/hosts.toml`, shipped with ~40 entries:

```toml
[host.lazygit]
mode   = "relay"           # relay | handover | auto
mouse  = true              # the program uses mouse reporting: our wheel belongs to it
alt_screen = true
min_size = [80, 24]        # below this the pane refuses the program and says so

[host.tmux]
mode   = "handover"        # it needs a real tty for its own server/client job control
reason = "nested multiplexers need the terminal"

[host.fresh]
mode = "auto"              # try relay; if it exits < 300 ms with status != 0 and no output, hand over
```

Selection: registry → `auto` probe (relay; if the child dies immediately or never draws, offer
handover; remember the answer for that tool) → unknown tools default to `relay` (the honest default:
`xterm-256color` is what they were written for). A pane's header always says which mode is in use and
the palette can switch it for the session.

#### 21.5.4 The host pane is the same pane

A hosted program is not a special region: it splits, resizes, zooms, focuses and themes like any
other pane (W3). What it does not get is our write safety: the `unmanaged` badge and §19.10's four
rules apply. Hosted programs never run in the background they do not start themselves: a pane that
has no reader loses its pty buffer at the kernel's pace, not at a growing cost, and panes are never
auto-opened for them beyond the trigger rules of §21.6.

**Round-14 (C87-11) — corrected PTY handover.** `Ctrl+Shift+O` is split: *fullscreen relay zoom*
works live on an existing relay pane (chrome hidden, PTY resized to the whole terminal, raw bytes
forwarded), while *true TTY handover* is available only at spawn time (or by explicit tool restart);
a running child's fds/controlling terminal cannot be migrated in POSIX. `SIGTTOU` is ignored around
`tcsetpgrp`. `SIGTERM`/`SIGHUP` are delivered through `signalfd`/`kqueue`/self-pipe; only a
lock-free raw `termios` + static `write(2)` reset runs from a fatal handler. Each relay has a reader
task draining the pty into the emulator and pushing replies into a bounded queue (cap 64, ≤ 50/s)
and a separate non-cancellable writer draining atomic `InputFrame`s, so bidirectional traffic
cannot deadlock and cancellation cannot split an escape sequence. `mode: "auto"` never escalates to
handover silently — it prompts the user.

### 21.6 Contextual micro-panes (C19, D34)

The observation behind this section is that the terminal's expensive moments are not the commands —
they are *finding out what the command is doing*. `lsof | grep` needs the port first; `iotop`
needs root; knowing whether the copy is finished needs a second terminal. The workspace already
knows the process, its sockets, the mount it writes to and the job it started. Micro-panes are that
knowledge made visible **at the moment it is true**, without asking.

A micro-pane is a small docked pane, spawned by a **rule**, showing one subject. Rules are data:

```toml
[[trigger]]
id       = "ports.new_listener"
when     = "proc.new && proc.has_listen_socket"      # codex-lang over the graph
show     = "ports.for_pid(proc.pid)"                 # a cell path or a call
title    = "ports · {proc.name} ({proc.pid})"
dock     = "bottom-right"
size     = "40% x 8"
ttl      = "on_subject_exit"     # on_subject_exit | 30s | manual (pinned)
focus    = "never"
priority = 60
cooldown = "30s"
suppress_when = "proc.name in ['codex', 'codexd']"    # never show for ourselves
```

**Built-in rules** (the ones that ship enabled; each names its source and its cost class):

| Rule | Trigger | Shows | Source (macOS / Linux) | Refresh |
|---|---|---|---|---|
| `ports.new_listener` | a process starts listening | its TCP/UDP sockets, addresses, ports | `lsof -nP -i -a -p PID` (both) or `/proc/PID/fd` → `/proc/net/tcp` | 1 s |
| `ports.conflict` | a `bind` failure in a spawned job | who holds the port | same | once |
| `proc.exit` | a job's process exits | status, duration, last lines of stderr | our job table | event |
| `mount.io` | a copy / rsync / delete is running | read/write throughput of the device and mount | `/proc/diskstats` (Linux), `iostat -d -w 1` (macOS), delta of mount free space | 2 s |
| `fs.busy` | a walk is scanning a big tree | entries/s, bytes, matches so far | our own counters | 4/s |
| `search.progress` | `rg`/`fd`/`recall` running | files scanned, matches, elapsed | child statistics or our parser | 4/s |
| `git.state` | a repo of the cwd becomes dirty or changes branch | branch, ahead/behind, staged/unstaged/untracked/conflict counts | `git status --porcelain=v2 --branch` | 5 s + on write |
| `diff.pending` | a write is staged at the gate (§24.2) | the colour diff of what will change | the plan | event |
| `proc.net` | a job's process opens connections | local↔remote, bytes | `lsof -i -a -p PID` | 2 s |
| `disk.fill` | a mount crosses 90% used | free space, largest recent writers | `statvfs`, our walk cache | 30 s |
| `index.lag` | indexing is behind | queue depth, ETA | indexer counters | 1 s |
| `watch.changed` | a watched config file changes on disk | which file, what changed (diff), by whom (if known) | watcher events (§9.3) | event |

**What it costs, measured (tui annex §B.1).** The listener table is polled, not evented — there is no
kernel event for `listen()`: on this machine `lsof -nP -iTCP -sTCP:LISTEN` took 40 ms, bare `lsof`
302 ms (1 Hz of it is 0.3 of a core), `nettop -L 1` 19 ms without root. Plan: poll the *table* every
2–5 s, diff on `(proto, addr, port, pid)`, resolve the owner lazily for the new rows. macOS has no
`/proc`; per-process disk IO is available unprivileged through `proc_pid_rusage` (~2 µs per pid, but
readable for only 542 of 842 processes — the rest are root or system), and `fs_usage` needs root;
`iostat -d -w 1` gives per-device throughput. On Linux `/proc/diskstats` and `/proc/PID/io` are the
sources (own processes only without capabilities), `ss -ltnp` the listener table. And on macOS 27.3
`/usr/bin/rsync` is **openrsync**, which has no `--info=progress2` — the rule detects the flavour
before trusting a progress line (tui annex §B.1).

**Lifecycle rules that keep it from nagging (W4):**

- One micro-pane per `(rule, subject)`; a repeat updates in place, never stacks.
- Never takes focus; never blocks input; the dock holds at most 3 (`max_docked`), the oldest
  un-pinned one yields.
- Default `ttl`: leave when the subject ends (process exits, search finishes). Pinning (`p`)
  converts it to a normal pane; dismissing (`d` or `×`) suppresses the rule for that subject for
  the session; `D` suppresses the rule entirely.
- Budget: total sampling across all rules ≤ 5% CPU and never on the UI thread — sampling is a
  provider call in the session worker, results arrive as an epoch delta; while the workspace is
  hidden or idle the samplers are paused (§21.10).
- Permission honesty: a source that needs root (`fs_usage`, `nettop` on other users' sockets) is
  replaced by the best unprivileged proxy, and the pane's header says `partial` rather than lying.
- A user formula in `when`/`show` may read any cell (`proc.*`, `ports.*`, `mount.*`, `job.*`,
  `git.*`) and call any `fn.*` — the same language, the same resolver as §8 (R56).
- Discoverable, not mysterious: the first time a rule fires for a user, the pane's header carries a
  `?` that opens the rule's text; and `codex tui --triggers` lists them.

**Round-14 (C87-25).** `sys.storage.volumes` exposes APFS `container_id` and
`purgeable_bytes`/`available_important_bytes` so shared container free space is not double-counted;
Linux `disk.fill` computes used from `f_bavail`:
`1 - f_bavail / (f_blocks - (f_bfree - f_bavail))`; `df` subprocesses are replaced by direct
`statvfs(2)`/`getfsstat(2)`. macOS preference reads use `defaults export` with a 1–5 s TTL (cfprefsd
buffers writes; plist `mtime` lags) and nested writes use `defaults import <domain> -` after a CAS
check; sandboxed `~/Library/Containers/...` and ByHost domains are marked. Linux mount IO reads
`/proc/diskstats`; `iostat -d -w 1` is macOS-only.

### 21.7 The two bars (C20, C28, D35 revised)

Round 2 split the bars by rate of change; round 3 gave the split a direction and a left edge:

- **Bottom bar — where you are and what the machine is doing.** Left, immediately after the state
  glyph: the place cluster — the graph location `▦ sys.devices` when one is set (v3.11, SR-09), then
  `cwd`, then the file-tree counts, then the directory size, then git.
  Right: the machine cluster — process tree, queues, filesystem usage, package manager, kernel,
  session, clock.
- **Top bar — what this session is, and what the daemon is doing for it.** Left: session,
  project, shell, toolchain, host. **Centre: the daemon segment (§21.7.2).** Right: alerts only
  (index lag, daemon degraded, stale panes, pending confirmations).

The state glyph is the first cell of the bottom bar and the anchor of the layout: `●` idle, `⠋`
running, `⌛` evaluating, `⚠` attention (§21.13 has the glyph table).

| Segment | Bar · zone | Text (default) | Source | Class |
|---|---|---|---|---|
| `state` | bottom · left (first) | `● idle` · `⠋ running pueue` · `⌛ evaluating` | job table + prompt state | 100 ms |
| `fg` | top · left (first) | `◆ build · ch 3 · node 38% · 12s` — only while a job is watched (§21.11); absent otherwise | job table + the root's process tree | 1 s |
| `loc` | bottom · left | `▦ sys.devices` — only when a graph location is set (v3.11, SR-09) | `ctx.loc` | event |
| `dir` | bottom · left | `~/codex-engine` | `ctx.cwd` | event |
| `tree` | bottom · left | `▸ 6 ds · 14 fs` | `fs.<cwd>` children: dirs, files, links (one level, cached) | 5 s / event |
| `dirsize` | bottom · left | `2.3 MB` | recursive size from the walk cache | 30 s / manual |
| `git` | bottom · left | `main ⇡2 ⇣1 !3 ?2` | `git.state` (§21.7.1) | 5 s / event |
| `procs` | bottom · right | `ps 3 ch · 34%` | the shell's process tree (`ps.*`, `@cpu` summed) | 1 s |
| `queue` | bottom · right | `▸▸▸▸▁ 2 ops` | job table, drawn as progress blocks | 100 ms |
| `fs` | bottom · right | `fs 62%` | `mount.<cwd>.used` | 30 s |
| `pkg` | bottom · right | `nix` · `brew+nix` | `pkg.default`; both when both are active | 30 s |
| `kernel` | bottom · right | `Darwin 27.3` | `sys.kernel` | boot |
| `session` | bottom · right | `sess 01jg7k · 12 steps` | `session.<id>` card (§22.4) | event |
| `clock` | bottom · right | `12:04` | time | 30 s |
| `project` | top · left | `codex-engine` | git root basename | event |
| `shell` | top · left | `fish 4.8` | `shell.default` | event |
| `toolchain` | top · left | `rust 1.83 · clang 19` | `dev.*.default` | 30 s |
| `host` | top · left | `mds@mac·ssh` | `ctx` | event |
| `alerts` | top · right | `idx 2 s` · `! grant` | status, index, gateway | 1 s |
| `daemon` | top · centre | `index 42% · 2 jobs` · `queued 2 · ~6s` · `●` | daemon scheduler for this client (§21.7.2) | 4 Hz active |

**Placement is data.** A segment declares `bar` (`top` | `bottom`), `zone` (`left` | `center` |
`right`) and `priority`; the layout above is only the default. `:bar hide fs`, `:bar show pkg`, `:bar move fs
top` and the palette move or toggle any segment for the session; `segments.toml` persists it.

**Widths.** ≥ 160 cols: all. 120–159: drop `dirsize`, the kernel detail and `host`. 80–119: bottom
is `state · dir · tree · git` | `queue · fs · clock`; top is `project · shell · toolchain`.
< 80: `state · dir` | `clock`. A segment that does not fit is omitted, never truncated into
something untrue; `dir` truncates from the left to its last two components.

**Numbers are capped, not rounded into lies**: `tree` counts cap at `99+`; sizes to three
significant figures; percentages to whole numbers; the queue is five block cells, not a percent.

**User segments** are the same shape as built-ins (R56):

```toml
[[segment]]
id       = "pueue.queue"
bar      = "bottom"        # top | bottom
zone     = "right"         # left | right
priority = 60              # higher survives longer when the bar is narrow
text     = "queue {pueue.queue.depth}"
refresh  = "5s"
when     = "pueue.queue.depth > 0"     # absent when false
style    = "accent"                    # a theme token, not a colour
```

#### 21.7.1 What keeps the bars cheap

- A segment is a **cell or a call** evaluated at most once per its refresh class — never per frame.
- The scheduler is per-class (`event`, `100 ms`, `1 s`, `5 s`, `30 s`, `60 s`) with jitter and a
  coalescing window so that the default set never aligns into one expensive tick.
- Each segment is counted in one of four cost classes (tui annex, 2.2): **µ** a graph read (< 0.05 ms),
  **s** a syscall (< 0.2 ms), **p** a spawn or `/proc` read (1–20 ms — `git status`, `lsof`), **X**
  > 50 ms (worker only). A `p`-class segment is cached: `git status` per repo at most once per 2 s
  with `--no-optional-locks` (a status that takes a lock stalls the user's own git), `pkg` scans are
  TTL'd in the graph (§17.5 `ttlMs`), and `dev.*` defaults come from the resolver, not from running
  `rustc --version`. This is the trick starship uses in its own way: it does *not* cache across
  prompts, it runs modules in parallel under a 30 ms scan timeout and a 500 ms command timeout
  (tui annex, 2.1) — we take the time-box and the parallel scan, and add the event-first cache because
  our bars are always on screen.
- **Idle:** after 15 s without input and no running job, ticks drop to 1 s and the bars redraw only
  when a displayed value actually changes (NFR17, §21.10).

#### 21.7.2 The daemon segment — top bar, centre (new in v0.9, from C54)

One segment, in the middle of the top bar, says what the daemon is doing **that concerns this
client**: the client's own work, the work it is queued behind, and a one-word summary when the
daemon is serving someone else. It is a view of the daemon's scheduler made for a status line, not
a log.

| Priority | State | Text (example) | Glyph | Motion |
|---|---|---|---|---|
| 1 | blocked on us | `awaiting confirm` · `auth needed` | `◇` | none, accent |
| 2 | our foreground job | `build ▸ ch 3 · 38% · 12s` | `◆` | progress, 4 Hz |
| 3 | our background job | `index 42% · 2 jobs` | `◐` | progress, 4 Hz |
| 4 | acquiring (ours) | `install mlr 2/3` · `fetch taplo 40%` | `↓` | progress, 4 Hz |
| 5 | queued behind others | `queued 2 · ~6s` · `queued (2 other) · ~6s` | `⧗` | glyph only |
| 6 | serving other clients | `busy (shared queue)` — no user or job counts (NFR15) | `◦` | none, dim |
| 7 | idle | `●` (or nothing at ≥ 120 cols) | `●` | none |

Rules:

- **One line, one state, highest priority wins; the rest are counts.** `index 42% · 2 jobs` is
  enough; the full queue is a click away (`daemon` view; `d` from the prompt).
- **The daemon speaks for the asking client.** "3 jobs" without an owner is never shown for jobs
  that are not ours; other users' load appears only as `busy · n jobs` when it delays us, and the
  wait estimate is `queued 2 · ~6s`.
- **Colour roles**: accent while working for us, muted for other-client load and idle, warning for
  "awaiting confirm". Glyphs follow the tier ladder (§21.13.2); a braille spinner turns only while
  something of ours is actually progressing.
- **Rates**: percent at 4 Hz, spinner at 10 Hz (a braille cell cycling at most ten times a second —
  the research puts spinner cadence at 5–20 Hz and Card's response-time table requires ≥ 10 Hz for
  a perceived animation), wait estimate at 1 Hz; state changes are events. Nothing redraws when
  idle.
- **Width**: at < 100 cols the segment collapses to the glyph and a percentage; at < 70 it is
  dropped and the bottom-bar state glyph carries the busyness.
- **Click / `g` prefix**: the daemon view opens; the segment is an entry point to occupancy,
  workers, queue, jobs, rates and recent activity.

### 21.8 Themes and colour (C22, C40, D38, D58)

A theme is a TOML file of **semantic tokens**; built-ins are ports of community palettes with
attribution, so nothing is invented. The default set is curated in §21.18.3 — six families, nine
variants, plus `terminal` derived from the terminal's own palette — and a theme may also define the
depth tokens of §21.16 (scrim alphas, `depth.edge`, surface gradients):

```toml
# ~/.config/codex/themes/mine.toml
extends = "catppuccin-mocha"          # optional; a built-in or another file

[ui]
bg         = "#1e1e2e"
panel      = "#181825"
border     = "#313244"
border_focus = "accent"
text       = "#cdd6f4"
muted      = "#6c7086"
accent     = "#89b4fa"
ok = "#a6e3a1"; warn = "#f9e2af"; err = "#f38ba8"; info = "#89dceb"
selection  = "#313244"
cursor     = "#f5e0dc"

[ui.diff]
add = "#a6e3a1"; del = "#f38ba8"; mod = "#f9e2af"

[ui.syntax]                          # optional; tree-sitter scope → token
keyword = "mauve"; string = "green"; number = "peach"; comment = "muted"

[ui.glyphs]
focus = "●"; ok = "✔"; warn = "⚠"; err = "✖"; stale = "◌"    # ASCII fallback: "*", "v", "!", "x", "o"
```

- **Ship:** the curated 25-theme set of §21.18.3 (`tokyo-night-night`, `catppuccin-mocha`, `catppuccin-latte`, `gruvbox-dark`, `one-dark`, `nord`, `solarized-dark`, …),
  `tokyonight-night`, `rose-pine`, `gruvbox-dark`, `nord`, `solarized-dark` — each a small file and a
  line of attribution (licence of the palette is the palette's own; the token names are ours).
- **Detect:** depth from `COLORTERM` = `truecolor`/`24bit` (case-sensitive), else 256 when `TERM`
  contains `256color`, else 16 (tui annex §3); light-or-dark from the terminal's background reply
  (OSC 11) with a timeout, else a config key, else dark; `NO_COLOR` (present and non-empty) → the
  monochrome theme, where meaning survives by glyph and weight (W6, NFR21).
- **Degrade:** truecolor → 256 (nearest in the xterm cube) → 16 (role → ANSI 0–15). The role mapping
  for 16 colours is part of the theme, not computed, because ANSI slots are the user's terminal
  palette and cannot be assumed.
- **Apply:** `:theme <name>` in the prompt or the palette, live, with preview; the choice persists in
  config; the same tokens feed bars, panes, hosted-program chrome, diffs, tables and charts.
- **Contrast:** the theme linter checks every role against `bg` and `panel` at WCAG AA — 4.5:1 for
  body text, 3:1 for large text and UI borders (`codex theme check`, tui annex §3) — and the tests assert
  meaning is never carried by colour alone.

**Validation colours (v3.9, SR-05).** The live-input state layer derives from the same roles as a
soft ladder (`mix(role, bg, ~0.55)`): `ok` valid · `info` incomplete / undefined-yet · `warn`
doubtful · `err` invalid. Every state also carries a gutter glyph (✔ … ◌ ⚠ ✖) — colour is never the
only carrier (W6). Placement **P1 (tint + mark)**: token classes keep `[ui.syntax]` (extended with
fenced strings, the `{expr}` interpolation span, glyph operators, the error-code token and the
"did you mean" hint); the state shows as the gutter glyph, a soft background wash of the input
line, and an underline on the offending span. The statement echoed into the scroll keeps its syntax
classes; the response follows typed (errors in `err` with the code).

### 21.9 The find modal: one query, four sections, narrowing, editing (C21, C27, D36–D37)

`Ctrl+F` opens the centred modal over the grid. One input line, one query. **Four** sections
beneath it, always in this order: **executables**, **configs**, **paths & files**, **sessions**.
The order is the workflow: the thing you type is usually a binary, the thing you then want is its
config, the evidence is a file, and the precedent — if you have done this before — is a session.

```
┌ find ─────────────────────────────────────────────────────────────────────────┐
│ ❯ ripg                                                     12 matches · Tab ▸ │
├────────────────────────────────────────────┬──────────────────────────────────┤
│ ▾ executables                              │ rg   /opt/homebrew/bin/rg        │
│   ● /opt/homebrew/bin/rg      finish       │ ripgrep 14.1.1 · MIT/Apache      │
│ ▾ configs                                  │ ripgrep configuration files      │
│   ◆ comp.ripgrep → ripgrep.toml toml       │ ~/.ripgreprc          (json)     │
│ ▸ paths & files               (4)          │ Enter dot · e edit · p pin       │
│ ▸ sessions                    (2)          │                                  │
├────────────────────────────────────────────┴──────────────────────────────────┤
│ Tab section · ↑↓ move · Enter dot · e edit · p preview · Esc close            │
└───────────────────────────────────────────────────────────────────────────────┘
```

**Sections are populated by the same query**: `bins` (executables on `$PATH`, plus a switch table for
a command already dotted), `configs` (every `comp.*` and every config cell whose name,
description or facet matches — including configs for binaries you have *not* dotted: the row
`comp.ripgrep → ripgrep.toml` is reachable from typing `ripg` alone), `paths & files` (matches in
the path dictionary, then a bounded `fs` walk of the cwd), and `sessions` (§22) — matches in the
cards: id, tags, topics, summary, entity names, cwd, dates ("`fish` + `path`" finds the session
whose card says so, and a session is opened, not dotted).

**Namespaces complete as you type.** The prompt and the modal both complete a namespace prefix to
its dotted form and then complete the segment after it against the graph: `bi` → `bin.` (then the
executables), `pa` → `path.` (the `fs` path form; `path.` is an accepted alias of `fs.`), `confi`
→ `config.`, `ses` → `session.`, `comp` → `comp.`, `env`, `pkg`, `ps`, `ctx`. When a namespace is
active the modal filters its sections to it, states the namespace in the query line (`in bin.`)
and shows every row as a completion against that context — the list you see is exactly the set the
prefix would complete to. Typing `session.` puts the cursor in the sessions section.

**Narrowing is the dot.** `Enter` on a row does not execute — it *dots*: the prompt becomes
`bin.rg` (or `comp.ripgrep`), the sections re-query under that prefix, and the modal stays open on
the narrower set (facets first, then config values, then switches). `Esc` pops one dot level; `Esc`
at the start closes the modal. This is the same grammar as everything else (§7.2): the modal is not a
second system, it is the resolver with a palette.

**Ranking** is nucleo (the engine Helix uses; already in the dependency set for recall, V23):
smart-case, separator bonuses, path-aware; ties broken by section order then by `@recent`. Latency
target: first results in ≤ 30 ms p95 over 300k entries (NFR20), results stream per section.

**Preview** (right side): bins → path, resolved version, provider role, first lines of `--help`,
which facets exist; configs → the value with type and source span, the doc comment above it, and a
`@layers` summary; files → bat-style preview with the syntax highlighter; switches → the typed
argument list with derived types (§8.6).

**Inline editing** (R51, D37): from a config row or a value in the preview, `e` opens the editor
*in place*. What editor is shown is decided by the schema, not by the user:

| Kind | Editor | Keys |
|---|---|---|
| bool / toggle | switch, shows both words | `Space`, `y`/`n` |
| enum / union | option list with the schema's description for each | `↑↓`, `Enter` |
| number with unit | numeric field with stepper, unit suffix | `↑↓`, digits |
| string | single line, completion from pool if one exists | `Tab` completes |
| list | one row per item, add/remove | `a`, `d` |
| map / object | drill into the key list — the same modal, one level down | `Enter` |
| path | path completion from the graph | `Tab` |
| secret (`@secret`) | masked, edit requires `--reveal` semantics and a confirm | `Ctrl+R` reveal |

The doc line under the field is the value's `@doc` — the comment above the key in the file, or the
schema's description; this is where "the documentation above the value dictates so" (C21) becomes a
type: an enum's options *are* the documentation. The edit is **staged**: the row is marked, the
footer shows `1 change pending`, and `Ctrl+S` opens the plan (§24.3) as a unified diff with
`Apply? y/n`; `Esc` cancels the field, `Esc` twice discards all staged edits, `E` opens `$EDITOR`
at the value's line for anything the inline editor cannot express, and `u` after commit is undo
(§24.6). The agent uses the *same* call (`resolve` → `set` with the typed argument); there is no
modal-only path (R51).

**Ghost completion in the prompt** is a different, smaller mechanism: as you type at the prompt, the
resolver offers one completion — from the path dictionary, from history (`@recent`), from a command's
switch schema when the last token is a flag — drawn in the `muted` token, accepted word-by-word with
`Alt+→` / `Ctrl+→` and wholly with `Tab` at the prompt. It is never a suggestion you have to dismiss:
`Esc`ing on the line erases the ghost, and it is computed from the resolver, not from a model.

**Round-14 (C87-11).** The find modal, inline edit, previews and confirmation diffs render only
through the §19.1 sanitizer: untrusted text cannot emit ESC/OSC/Bidi or spoof a diff.

### 21.10 Physics: fluency, animation, idle (C22, R54, NFR17)

Fluency is a scheduling contract, not a feeling. Named classes, one scheduler:

| Class | When | How |
|---|---|---|
| **input** | a key arrives | handled on the next loop turn; the frame is drawn within 16 ms p95 (NFR17) |
| **stream** | a pty or job produces output | read into a bounded ring; parsed and rendered at most once per frame; frames only while something changed |
| **watch** | an inotify/kqueue event | coalesced over 50 ms, then one refresh of the affected panes; on macOS the directory watch alone misses in-place content writes and `utimes` (kqueue gives no event) — add a file-level companion; on Linux one inotify watch suffices (`IN_MODIFY` fires for same-size pwrite); an inotify overflow event carries `wd = −1` (v3.0, R252) |
| **tick** | a segment or a sampler is due | per its class (§21.7.1), jittered, coalesced |
| **slow** | 30 s and 60 s polls | never on the UI thread; results arrive as epoch deltas |

- **A frame is drawn only when something changed.** No empty animation loop: the TUI blocks on
  input/pty/timer with a computed deadline, and the deadline is "never" when nothing is due. Idle
  means a tick per second or slower and no redraw at all (NFR17).
- **Animation is for state changes, never decoration**: an overlay fades/slides ≤ 120 ms, a micro-pane
  docks in 80 ms, a progress bar advances only on measured progress, a spinner exists only while a job
  is running. Nothing loops while the machine is quiet. `motion = "full" | "reduced" | "none"` in
  config; automation in tests runs with `none`.
- **Work never blocks the frame.** Parsing a big file, walking a tree, hashing, sampling: all off
  the UI thread, returning via a channel; a pane shows `◌ working` not a frozen border.
- **A limit on layout storms.** A resize drag debounces at 30 ms; a pane's reflow is computed once
  per size; nested splits do not recompute children until drawn.
- **Idle does not mean blind**: watchers keep running (a file that changes appears), the state
  segment stays true, and the workspace wakes on the next event — it just does not paint to say so.

### 21.11 Operations carry progress (C22, R53, D39)

Every long thing the workspace can start is a **job** — the same `jobs.*` domain the language and the
agent see (§7.6): `{id, op, subject, phase, progress, cancellable}`. Presentation is one model, four
views: a row in the bottom bar (`⠋ 2 jobs`), a **jobs sheet** on `Ctrl+Shift+J`, a micro-pane for the
subject (§21.6), and a **toast** when one finishes.

The sheet is the Finder's copy dialog, in text: a centred list — each row a job, its subject, a
determinate bar when totals are known else a measured counter (`files/s`, `bytes/s`), an ETA only
when it is calm enough to be honest (at least 10 samples and a stable rate), `x` to cancel, `h` to
hide. `Esc` hides it; it comes back if a job errors. Completion toasts are one line, take no focus,
and carry the undo key for anything that wrote.

- **Totals come from the graph**: a copy/delete knows the source's size and item count (stat and a
  cached walk); a search knows nothing, so it shows counts, not a percentage; an install delegates to
  the manager's own progress lines (§7.7) and shows those parsed.
- **Cancel is real**: SIGTERM → 2 s → SIGKILL, partial results recorded, the sheet says `cancelled`.
- **Estimating is optional**: an operation may be `indeterminate` from start to finish; the sheet then
  shows elapsed and rate. No fake progress bars.
- **The agent sees the same jobs**: a job's progress is a cell (`jobs.<id>.progress`), so an agent can
  ask `jobs.(wait)` rather than poll.
- **A job's output opens as a floating pane** (C34–C36): `Enter` on the sheet's row, a job that asks
  for attention, or `--watch` at dispatch, floats a pane over the grid (§21.16). Its frame is
  `border.focus`; the **top-left border region** carries the job's attribute strip, bounded to the
  pane's width —
  `◆ build · pid 4821 · ch 3 · 42% · 12s · ▉▉▉▌░`. Fields drop from the right when narrow (first the
  elapsed time, then cpu, then children, then pid); the job's name never drops. The strip is part of
  the border, not a second header row: it sits in the frame's top-left corner, like a title with
  data. The pane is movable (`Alt+←→↑↓`), resizable from its bottom-right corner, closed with `q` —
  closing stops *watching*, not the job.
- **Foreground jobs tone the workspace down** (C34): when the floating pane is focused and the user
  is waiting on it — the job is in `foreground` — everything below it in the workspace is dimmed by
  the §21.16.2 recipe; the two bars are **not** dimmed. A job running in the background while you
  work elsewhere does not dim anything; it lives in its bar row and its micro-pane.
- **The top-left indicator** (C35): while a job is watched or waited on, the top bar's first
  cluster becomes the job's **rolling summary** — the root process and a concise account of its
  children: `◆ build · ch 3 · node 38% · 12s`. The root is the job's name and pid; `ch N` is the
  live child count; the named child is the busiest one right now, and it changes as children come
  and go (that is the *rolling* part — one line, refreshed at the 1 s class, never a list). When no
  job is watched, the first cluster is the session segment (§21.7).

### 21.12 Discoverability, help, first run (C22)

- **The bottom bar is a keyboard hint line while an overlay is open**: `Tab section · ↑↓ move · Enter
  dot · e edit` for the find modal; the normal bar returns when it closes. The hint is generated
  from the same key map the keyboard handler reads — it cannot go stale.
- **`?` at the prompt** opens a searchable help overlay: this screen's keys, with the meaning, and
  the same list the palette shows. `?` inside a host pane is passed to the program (W2 rules).
- **The palette** (`Ctrl+Shift+P`) lists every action with its name and its current binding: focus
  left, split down, hand over pane, pin micro-pane, theme: nord, jobs, triggers, index. It is the
  discoverability of last resort and the reason no hidden feature ever needs a manual.
- **Empty states are written**: a pane with nothing to show says what it is and what to type
  (`no match in configs — Ctrl+F ser`), never a blank region.
- **First run** is one screen, not a tour: "Tab moves, Ctrl+F searches, Ctrl+\\ sends a key through.
  ? shows everything." — dismiss once, never again.
- **`codex tui --print-keys`** emits the active key map (a test artifact and a debugging aid).

---

### 21.13 Glyphs, borders, and the visual language (C30, C31, C37, C38, C41; D48 revised, D55)

Round 3 asked for honest glyphs; round 4 corrected the reading — the **glyphs are the point**,
ASCII is the floor, and the taste is fine detail: rounded corners, braille spinners, hairline ramps,
nothing heavy where something finer will do.

**1 · Three tiers, one meaning table.** Every semantic glyph has three forms and the table below is
the single source: `nerd` (a curated Nerd Font icon, §21.18), `unicode` (box, block and braille
characters — the default), `ascii` (the last resort, for a terminal that has nothing else). The
`glyph_profile` setting picks the tier; the default is `unicode`; `nerd` is used when the user has
confirmed it on `:glyphs test` or the terminal declares one of the curated fonts (§21.18.2). A tier
never renders a missing-glyph box: an absent glyph degrades to the next tier's. Nerd codepoints are
**generated at build time** from the Nerd Fonts glyph-name table, not typed by hand into the source.

**2 · Elegant by default.** Rounded corners `╭ ╮ ╰ ╯`; braille spinners `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`;
hairline separators; fine ramps — `▏▎▍▌▋▊▉█` (left eighths) for a progress fill with `░` as the
track, `▁▂▃▄▅▆▇█` only inside the `blocks` profile, and **braille** for sparklines everywhere
(§21.14) rather than stacked blocks. Fine means more steps and fewer heavy cells: `▉▉▉▌░░░░`
rather than `███───`, `┄` for a provisional rule, `┄┄` for a drop target.

**3 · Flat and quiet, with depth only where §21.16 puts it.** Frames are one cell; surfaces are
flat; colour comes from tokens and never carries meaning alone (NFR21); the only depth effects are
the ones §21.16 defines (backdrop tone, surface gradients, frame weight).

**4 · The Plan 9 hint** (screenshot in `docs/1-specification/03-inspiration/plan9-rio-desktop.jpg`, notes
in `docs/1-specification/03-inspiration/README.md`): rio itself draws a thin uniform frame and a scrollbar and
nothing else — "no title bar, no icons"; the filled strip that reads as a title bar in the photo
is acme's tag line, and the small strip of stacked traces is `stats(8)`, a rolling graph updated
once a second. What we take: frame = border token, a filled tag row carrying the pane's name,
focus = a heavier frame and a darker accent token, flat surfaces, overlays rather than re-layout
(modals float, the grid stays), and metric widgets that look like `stats` strips. What we drop:
the fixed palette, per-window scrollbars, the mouse-first feel, rio's lack of any title at all.
(`02-research/visual-language.md` §K.)

#### 21.13.1 Border families and tokens

A *family* is a character set; a *token* names where a family is used. The default family is
`rounded`; the others are selectable per token in a theme.

| Family | Corners | Edges | Belongs |
|---|---|---|---|
| `rounded` (default) | `╭ ╮ ╰ ╯` | `─ │` | widgets, popups, the find modal's input |
| `round-heavy` | `╭ ╮ ╰ ╯` with `━ ┃` | heavy | the focused pane's frame |
| `double` | `╔ ╗ ╚ ╝` | `═ ║` | modals, confirmations |
| `plain` | `┌ ┐ └ ┘` | `─ │` | when a theme asks for sharp |
| `heavy` | `┏ ┓ ┗ ┛` | `━ ┃` | focus in the `plain` theme |
| `block` | `▗ ▖ ▝ ▘` | `▄ ▐ ▌ ▀` | notifications, the job badge |
| `dashed` | `┌ ┐ └ ┘` with `╌` edges | `╌` | previews and drop targets — never a primary frame |
| `ascii` | `+ + + +` | `- \|` | the `ascii` profile, which maps every family to it |

| Token | Default family | Where |
|---|---|---|
| `border.widget` | `rounded` | every pane frame |
| `border.focus` | `round-heavy` | the focused pane's frame |
| `border.modal` | `double` | find modal, sheets, confirms |
| `border.popup` | `rounded` | menus, value editor, help |
| `border.notify` | `rounded` | toasts, micro-panes |
| `border.rule` | `─` | separators inside a pane |
| `border.dashed` | `dashed` | drop target, provisional split preview |

`BorderType` in ratatui has `Plain`, `Rounded`, `Double`, `Thick`, the multi-dash lines and four
quadrant sets — **no single-dash dashed border**; single-dash `┄` (U+2504) exists in Unicode, so the
`dashed` family is drawn by our own frame code where the library's set does not reach. Focus is
carried by three channels together: the family change (`rounded` → `round-heavy`), the `●` marker in
the title row and a reverse-video title; the accent token is a fourth, never the only one
(`02-research/visual-language.md` §2, §4).

#### 21.13.2 Glyph table

Coverage was measured across 13 fonts (Menlo, Monaco, Courier New, Symbols Nerd Font Mono and nine
NFM faces): braille (U+2800–28FF) exists in all the open fonts and in **none** of Menlo, Monaco and
Courier New; `✓` is in 6/13, `✕` 4/13, `▸▾` 5/13, `⚠` 3/13 — so the table below uses the glyphs
that are actually present, and every tier has a column (`02-research/themes-and-glyphs.md` §3).

| Meaning | `unicode` (default) | `blocks` | `ascii` |
|---|---|---|---|
| collapsed / expanded | `›` `v` | `›` `v` | `>` `v` |
| directory / file | `●` `○` | `●` `○` | `d` `f` |
| graph location · fs location (v3.11, SR-09) | `▦` `▸` | `▦` `▸` | `g` `f` |
| symlink | `→` | `→` | `->` |
| clean · modified · untracked | `✓` `●` `?` | `✓` `●` `?` | `+` `!` `?` |
| ahead · behind · stash | `↑` `↓` `*` | `↑` `↓` `*` | `+` `-` `*` |
| idle · running · evaluating | `·` `●` `⠿` | `·` `●` `◌` | `.` `>` `@` |
| spinner (while running) | `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏` | `▘▀▝▐▗▄▖▌` | `\| / - \` |
| ok · warn · error | `✓` `!` `✕` | `✓` `!` `✕` | `+` `!` `x` |
| stale · partial · unmanaged | `◌` `…` `◇` | `◌` `…` `◇` | `o` `.` `o` |
| pinned | `◆` | `◆` | `!` |
| scroll indicators | `▲` `▼` `▐` | `▲` `▼` `▐` | `^` `v` `#` |
| sparkline cell | braille `⣀⣤⣶⣿` | `▁▃▅▇` | `_.-=+*#@` |
| progress fill + track | `▏▎▍▌▋▊▉█` + `░` | same | `#` + `.` |
| tree branch | `├─` `└─` `│` | same | `\|-` `` `- `` `\|` |
| session / step | `≡` `#12` | same | `=` `#12` |
| job root | `◆` | `◆` | `*` |
| prompt chevron | `❯` | `❯` | `>` |
| provisional / drop | `┄` `╌` | `┄` `╌` | `~` |
| separators | `·` `—` `…` | same | `- ...` |
| key hints (Mac) | `⌘ ⌥ ⌫ ⏎` | same | `Cmd Opt BS Ret` |

The `blocks` tier is the fallback when braille is absent — the usual case on macOS, where the
default terminal font is Menlo (no braille) — and the spinner and sparkline columns are the only
ones that change. The spinner is the only animation and only while a job runs (§21.10).

**Bans, from the emoji and width data:** no emoji-presentation characters — the 33 BMP ranges
(e.g. U+231A–231B, U+23F0, U+25FD–25FE, U+2614–2615, U+26A1, U+26AA–26AB, U+2705, U+274C, U+2B1B–2B1C,
U+2B55) and the supplementary pictographs U+1F300–1FAFF including the clock faces U+1F550–1F567.
That removes `⌛` (the old "evaluating" glyph), `⏳`, `⏰`, `⌚`, and every 🕐. `⚙`, `⚠`, `⚑`, `▪▫`,
`↔↕`, `↩` are *text by default* and turn into two-cell colour emoji where the font lacks them —
avoided for the same reason. No `①②`, no `ⅠⅡⅢ` (0–1/13 coverage); no ZWJ sequences, no VS16, no
keycaps, no flags, no skin-tone modifiers — every glyph is **one** codepoint. Almost everything here
is East-Asian **ambiguous width**; assume narrow, never enable the "ambiguous = double" setting, and
let `:glyphs test` confirm widths with its CPR probe. Powerline separators stay excluded (Private Use
Area, patched fonts).

#### 21.13.3 Glyphs everywhere: the grammar

C43 asks for the Unicode sets used as far as they carry meaning — not decoration. The rule: **a
datum that has a kind or a state gets a glyph from §21.13.2, in data as well as in chrome**, and
the glyph degrades with the tier. Where they go:

| Where | Glyphs | Example |
|---|---|---|
| timestamps | none — a leading `·`, an em-dash for a range | `· 12:04:31 — 1.42s` |
| prompt echo (§21.15) | `·`, `#`, `✓`/`✕` | `· 12:04:31  ~/codex-engine  #12  0.42s  ✓ exit 0` |
| log lines | a level glyph column, aligned | `✕ error  E_PATH  …` · `! warn` · `● info` · `· debug` · `○ trace` |
| job lines | `◆` root, `├─`/`└─` children, spinner, fill | `◆ build · ch 3 · node 38% · 12s · ▉▉▉▌░` |
| process panes | family tree, cpu ramp, state | `◆ 4821  node  38%  ▉▉▍░░` |
| session steps (§22.2) | `+` add · `~` amend · `✕` unset · `✓` commit · `◇` refused · `≡` step | `#12 ~ plan  comp.fish` |
| git | `↑` `↓` `●` `?` `✓` | `main ↑2 ↓1 ●3 ?2 ✓` |
| search results | section marks, match count | `▾ executables (3)` |
| tables | `✓`/`✕`/`—` in cells | `✓ enabled` |
| file trees | `├─ └─ │` + collapsed `›` | `▾ src ├─ main.rs` |
| notifications | `✓` done · `!` warn · `✕` failed · `⠋` running | `✓ copied 42 files` |
| titles / headers | `◆` for the active surface, nothing for the rest | `◆ planes ─ …` |

Three rules keep it professional: **one glyph per meaning, everywhere** (the table is the only
source); **one column wide, always followed by a space** when it precedes text; and **no glyph is
required to read the line** — it repeats what the word or the position already says, so `NO_COLOR`
and the `ascii` tier lose nothing.

### 21.14 Metric widgets: histograms that attach (C32, D49)

The bars say *what* the state is; a metric widget says *how it got there*. When the user attaches a
metric — from the palette (`metric cpu`), the prompt (`sys.cpu.widget`), or by clicking a bar
segment — a small **docked pane** appears on the edge of the workspace, stays visible until closed,
and draws the metric's history. "Dropped but evident" (C32): it docks in 80 ms, takes no focus,
and its header is the only thing it needs to say what it is.

```
┌ cpu ──────────────┐   ┌ mem ──────────┐   ┌ disk io ───────────┐
│ ▁▂▁▃▂▅▃▂▁▂▃▅▂▁▁▂▃ │   │ 62% · 9.8/16G │   │ r ▁▂▁▁▂▅▃▂▁▁▂▁     │
│ 34% · peak 71%    │   │ ▃▅▂▁▂▃▆▂▁▂▃    │   │ w ▁▁▂▁▃▂▁▁▂▁▁▁     │
└───────────────────┘   └───────────────┘   └────────────────────┘
```

- **Scope.** A widget can be system-wide or scoped: `metric cpu`, `metric cpu --core 3`,
  `metric procs --pid 51233` (a process and its descendants), `metric disk --mount /`,
  `metric net --if en0`, `metric gpu`. Scoped widgets are what the micro-pane rules (§21.6) show
  when they ask for "the IO of that process".
- **Three views, one key.** `hist` (default) is a **braille** sparkline-area: two samples per cell
  horizontally and four levels vertically (`⣀⣤⣶⣿`), auto-scaled to the series' ceiling (CPU 100%,
  others to the observed peak or the last minute's max) — fine-grained, not a one-block-per-sample
  bar chart (C41); in the `blocks` profile it falls back to `▁▂▃▄▅▆▇█`, one sample per column.
  `gauge` shows the current value, its peak and a hairline fill bar (`▉▉▉▌░`); `list` is the
  activity-monitor view (one row per core, per process, per device, per interface). `Space` cycles;
  `↑↓` selects a series in `list`; `x` closes (and stops sampling); `p` pins it into the layout
  file; the widget's header is a normal pane header (`cpu`, `▸ 34%`).
- **Series and sources.** `sys.cpu` (total + per core), `sys.mem` (used, available, compressed,
  swap), `sys.disk` (bytes/s read+write per device), `sys.net` (rx/tx per interface), `sys.gpu`
  (utilisation, where the platform exposes it — otherwise the widget says `unavailable`),
  `sys.load`, `sys.battery`, `sys.power`, `sys.temp`. Each is a cell with a `@hist` ring
  (§21.14.1) so a widget and the language see the same numbers. Sources and costs are measured in
  `02-research/metric-widgets.md` §C: the whole 1 Hz set costs about **250 µs/s on macOS**
  (`host_processor_info` 9.6 µs, `host_statistics64` 1.3 µs, `getifaddrs` 38.5 µs,
  `IOBlockStorageDriver` 96 µs for 10 drivers) and **23 µs/s on Linux** (`/proc/stat` 5.9 µs).
  Per-process figures come from `proc_pid_rusage` (~1.2 µs/pid). `sysinfo` 0.40 (MIT) already
  wraps the right macOS calls (per-core processor info, `NET_RT_IFLIST2`, `IOAccelerator`
  "Device Utilization %"); the gaps it leaves — memory *pressure*, per-process disk IO, GPU memory —
  are read directly. Two things are excluded by cost and entitlement, not by taste: `powermetrics`
  needs root, and sensor temperature through IOHID costs **~49 ms per scan** using private
  symbols, so `sys.temp` is class D: off by default, refreshed at most once a minute, and absent
  wherever it needs an entitlement. `stats(8)` on Plan 9 is the ancestor of this widget: one
  rolling graph per series, updated once a second.
- **Sampling.** One sample per second by default (config 0.5–4 s), driven by the scheduler class
  `1 s`; no widget open and no bar segment using the series → **no sampling at all** (NFR27).
  Samples are deltas for counters, so the first two samples are needed for a rate; the widget
  starts after its second sample and says `sampling…` for the first second rather than showing a
  fake zero.
- **History.** The ring holds 120 samples (2 min at 1 Hz) of one `u8` percent (or a small fixed
  record for byte counters) and one ring-level start time — timestamps are implicit, `t0 + i·dt`.
  With `u8` percent per core that is 960 B for 8 cores × 120 and 19 KB for 64 cores × 300; five
  widgets stay under 32 KB. Rings are **not** persisted and **not** written to the session journal
  (§22.8); closing a widget drops the ring.
- **It is a micro-pane.** A metric widget is the `metric.*` family of §21.6 with `ttl = manual`:
  docked, not focus-stealing, closed with `x` (which also stops its sampler), pinned with `p`.
  That reuses the micro-pane rules rather than inventing a second widget mechanism.
- **Layout.** Widgets live in a dock column on the right edge (or left, per theme) of the grid,
  each 18–24 columns wide and stacked; they participate in the layout store like panes, never
  in Tab order unless focused by click; a narrow terminal (≤ 100 cols) turns them into a
  full-width strip above the bottom bar. More than four widgets open → the dock scrolls with
  `Alt+↑↓`.

#### 21.14.1 The history ring is the contract

`sys.cpu@hist` is a value: a bounded array of the last N samples with timestamps, exposed to
`codex-lang` (`sys.cpu@hist.mean(60)`, `sys.cpu@hist.max`), to the agent (same call), and to the
widget. One source, three readers: the bar's `procs` segment, the widget's histogram, and a query.
The ring is written by a sampler owned by the session worker, batched per tick; a `@hist` read is
µ-class (no syscall).

**Round-14 (C87-32) — `eng.metrics.*`.** Read-only engine telemetry cells reuse the `@hist` ring:
`eng.metrics.resolvers.<domain>` (`p50_ms`, `p99_ms`, `cache_hit_pct`, `errors`, `last_slow_cell`),
`eng.metrics.watchers` (`active_watches`, `events_per_sec`, `dropped_events`, `suppressed_own_writes`),
`eng.metrics.leases` (`active`, `contended_count`, `max_wait_ms`), `eng.metrics.recall` (`qps`,
`lexical_ms`, `dense_ms`, `rerank_ms`, `model_rss_mb`), `eng.metrics.tui` (`frame_p95_ms`,
`diff_bytes_p95`, `governor_drops`). Existing metric widgets and `codex-lang` profile the engine live.

### 21.15 The submission echo (C29, D50)

Because the bars carry the ambient facts, the transcript does not need to repeat them — but a
submitted line should be distinguishable from its result. After `Enter` the prompt line stays in
the scrollback as an **echo block**:

```
12:04:31  ~/codex-engine  #12                                   0.42s  exit 0
  total 142
  -rw-r--r--  1 mds  staff  4.1K  config.py
  …
```

- **Compact form** (default): `time · cwd · #step` on a dim rule line, duration and exit at the
  right; output indented **two spaces**. **Full form** adds the pid, the shell, the git branch and
  the step's id; **off** shows the raw prompt. `echo = "compact" | "full" | "off"` in config.
- The right-hand metadata is omitted when it is zero-valued (no `0.42s` on an instant query; no
  `exit 0` if the echo is configured compact and the exit was 0; an `exit 1` always shows).
- `#12` is the session step's `seq`, so the transcript is addressable: `session.<id>.step.12`
  resolves to the same record, and the echo line is clickable in the TUI (focus the step in the
  session pane).
- Output longer than the pane collapses the middle: `… 42 lines (z to expand)`.
- Hosted programs (§21.5) do not get an echo — their own screen is their output; the pane header
  shows the command that was run.
- **Location prefix (v3.11, SR-09).** The echo line begins with the location as the prompt does (§21.20):
  `▸ ~/codex-engine · 12:04:31` or `▦ sys.devices · 12:04:31`; combined, `▦ sys.devices · ▸ ~/codex-engine`
  (active first, the other dim).

**Two gutters (v3.9, SR-05).** The echo becomes two border columns around a clean workspace: the
**left gutter** (one char + space) carries the operation symbols — `›` the input row, the state
glyph on the result row (✔ ⚠ ✖; `⧗` running, `⊘` skipped), one mark per chain step on its own row,
a dim `·` for continuation rows; the **right gutter** (right-aligned, dim) carries the time — the
submission time on the input row (`· 12:04:31`), the duration on the return row (`0.42s`), `exit n`
only when non-zero, the end clock only when the run took ≥ 60 s (`· 12:04:31 — 12:05:12 · 41s`);
omitted when zero-valued. The main column holds the statement and its output and nothing else;
copy takes the main column only. Collapse on narrow terminals: right gutter → durations → off;
the left glyphs always stay. Setting: `gutter.time = "full" | "duration" | "off"`, default
**full**.

```
›  ls ▷ grep("x") ▷ wc(-l)                      · 12:04:31
✔  3                                                     0.42s
```

---

### 21.16 Depth: front, back, and how the workspace shows it (C33, C34, D51–D53)

Round 3 said "no shadows"; round 4 corrected what was meant: not a cast shadow, but a **depth that
reads** — the fronted thing evident, what is behind it visibly behind. A terminal has no alpha and
no compositor, so depth here is **tonal**: a scrim over what is behind, a subtle gradient on the
surface in front, and a heavier frame. That is what Textual does (`ModalScreen` with a
`$background 60%` scrim), what Neovim does with `winblend`, and what Material calls elevation drawn
in tones instead of shadows (`02-research/depth-and-mouse.md` §2, §B).

#### 21.16.1 Layers

Every drawable surface belongs to exactly one layer. Top first:

| Layer | What lives there | Scrim |
|---|---|---|
| `bars` | the two bars (§21.7) | **never** — always at full strength (C34) |
| `notify` | toasts and notices | never; click-through |
| `modal` | find modal, confirms, value editor, sheets | over everything below, α 0.55 |
| `popup` | menus, completion, inline help | over everything below, α 0.35 |
| `dock` | metric widgets, floating job panes (§21.11), a floating session pane | over the grid, α 0.35 |
| `grid` | the pane tree, the prompt, the echo | — |

Within `dock` and `popup`, "front" is z-order: a click moves the region to the top of its own layer
(C36) — tmux's "front" behaviour. A `modal` is singular and holds one. The bars are not a layer
anything can cover.

#### 21.16.2 The scrim

When a layer is open, everything below it is re-rendered with foreground **and** background blended
toward the theme's base background by the layer's α: `c' = round(c + (bg − c)·α)`, glyph unchanged.
The glyphs stay readable as *context*; the colours stop competing for attention. In the default
theme, body text at α 0.55 drops from about 11:1 contrast to about 3.4:1 — legible grey, no longer a
focus cue (and focus never rests on colour alone anyway, §21.13.1).

- The bars are excluded **by rule**: C34 asked for them to stay "primarily evident", and they are
  the only thing on screen that names the session.
- In 16-colour mode or under `NO_COLOR` there is no arithmetic on the user's palette slots: a
  theme-declared **dim set** (`text` → `muted`, `border` → `bg`) plus reverse video on the modal's
  frame does the same job.
- **SGR 2 is never used for a scrim.** It dims foreground only, so a selection or a diff fill
  stays loud; it darkens toward black rather than toward the theme's background; and `SGR 22`
  clears bold along with it. It is kept for inline secondary text only (ghost completion) and
  never combined with bold.
- **Shadow** is an optional token, `depth.edge`, off unless a theme turns it on: one blank cell on
  the `modal`'s or `popup`'s right column and bottom row, background `blend(scrim_bg, #000, 0.22)`
  (`#1e1e2e` → `#171724`), corner omitted — a band, not `░▓` dithering, and no shadow at rest.
- The scrim is applied by the **compositor**, not by widgets: each region carries its layer; the
  frame pass blends the style of every cell under an open scrim. One linear pass over the cell
  grid, inside the existing budget (NFR30).

#### 21.16.3 Foreground jobs

When a job holds the prompt and the wait outlasts 100 ms (so a quick command does not flash), the
grid takes the same scrim at `depth.job_alpha` — default **0.35**; a theme may set it to the modal
recipe, 0.55. **Never dimmed**: the bars, the prompt/echo pane, the job's own floating pane or
sheet, hosted programs. It is **not modal**: `Ctrl+C` still reaches the job, `Ctrl+Shift+J` still
opens the sheet, a click on a dimmed pane is swallowed, the wheel passes. A background job — one
dispatched and walked away from — dims nothing.

#### 21.16.4 Surfaces and gradients

Depth is also texture: a surface may carry a **gradient**, a token pair and a direction, nothing
more.

```toml
[theme.ui]
bar          = { from = "surface.raised", to = "surface.bar", dir = "h", max = 40 }
modal.header = { from = "surface.panel",  to = "bg",          dir = "h", max = 40 }
focus.ring   = { from = "accent",        to = "accent.85",   dir = "h", max = 30 }
```

- **Chrome rows only**: the top bar, a modal's header row, the focused pane's title tab. Never a
  content area and never text foregrounds (Q38) — a gradient behind content fights the content.
- **Subtle, or flat.** The threshold comes from the colour arithmetic: a ramp earns its keep at
  ΔE ≥ 8 over at most 40 cells; closer than that the steps are invisible and it is a banded flat
  colour, so a stop pair with ΔE < 8 is rendered flat, by rule. No dithering: over ≤ 40 cells a
  24-bit ramp has about one step per cell — banding is a property of length, not of bit depth.
- **Degradation**: 16 colours or `NO_COLOR` → no gradient is computed (the surface is its `from`
  token); 256 colours → quantised to the nearest palette index; `motion = none` → static anyway.
- **Cost**: a 200×60 truecolor repaint is ~240 KB of escapes and sits inside the frame budget; the
  ramp is computed on resize or theme change, not per frame.

#### 21.16.5 Views and the tab strip (C33, D53)

The program's main components are **views**, and the top bar's left cluster doubles as their strip:

```
● 1 work   2 sessions   3 jobs   4 metrics
```

`work` (the pane grid) is first and never closable; `sessions` (§22), `jobs` (§21.11) and `metrics`
(§21.14) are views, `planes` (§10) is the fifth; a surface a command opens full-width becomes one
with a name. The active tab is
marked on three channels and colour is never one of them alone: **fill** (`theme.ui.surface.raised`
behind the label), **weight** (bold; inactive labels are `text` blended 50% toward `bg`), and a
**glyph** (`●` before the active label, `*` in ASCII, nothing on inactive ones). The index digit is
printed so `Alt+1`–`Alt+9` is learnable. Underline is rejected for tabs — the bars are one row high
and underline is this interface's link cue.

Switching: `Alt+1…9`, `Ctrl+Tab` / `Ctrl+Shift+Tab`, `:work` / `:view <name>`, or a click on the
label. A switch repaints the strip and the view in one frame, no animation, and each view keeps its
own state (scroll position, query, selection), so returning to it is instant. A view is not a modal:
the bars stay, the prompt is still reachable from `work` with `Esc`.

### 21.17 The pointer: keyboard first, mouse included (C36, D54)

C36 settles the policy: every action is reachable from the keyboard, and the pointer is a full
input — clicking a pane focuses it, clicking a backgrounded thing brings it forward, dragging moves
and resizes. This is what tmux, zellij and Textual all do; the work is in the details
(`02-research/depth-and-mouse.md` §4, §B).

- **Reporting.** `mouse = "auto"` (default) enables mouse reporting only on a TTY, and enables
  exactly `?1000h ?1002h ?1006h`: click, button-drag, SGR encoding. It does **not** use
  crossterm's `EnableMouseCapture`, which also turns on `?1003h` — any-motion reporting, an event
  for every cell the pointer crosses. The mode is restored on exit and re-asserted after a hosted
  program that turned its own reporting off has exited. SGR 1006 is the only encoding that carries
  release-button identity and columns beyond 223.
- **A click fires on release**, and only if press and release hit the same region; a drag starts
  after one cell of movement. This is what stops a selection from also being a click.
- **Hit-testing** uses one list built during render — `Hit { rect, layer, z, id }` — searched from
  the top layer down (`modal` › `popup` › `dock` › `grid`; the bars last), with the topmost match
  winning (`Rect::contains`). A click never activates a control in a layer that is not the topmost
  at that cell, and a click on the scrim outside a modal is the modal's **backdrop action**.
- **Raising.** A click inside a `dock` float or a `popup` moves that region to the top of its layer;
  a modal is alone. Clicking a region that is *behind* the scrim brings it forward only if the
  current top layer allows it — a `popup` closes on an outside click, a `modal` in the `find` or
  `jobs` family closes (`dismiss_on_outside`), a confirmation never does.

| Target | Click | Drag | Wheel |
|---|---|---|---|
| native pane body | focus it | select text | scroll 3 lines |
| pane border / splitter | focus, arm resize | resize the split on that axis (min 20×4) | — |
| popup item | activate | — | scroll list |
| popup, outside | close | — | scroll list |
| modal inner | focus field or row (never closes it) | move a float by its header | scroll list |
| scrim outside a modal | backdrop action if `dismiss_on_outside` | — | scroll the modal |
| hosted pane, program reporting on | forwarded to the program | forwarded | forwarded |
| hosted pane, reporting off | focus only | select text | scroll scrollback |
| bar segment | open its object (session, job, dir) | — | — |
| view tab | switch view | — | cycle views |

Every row has a §21.3 key equivalent; `Esc` is always close. A mouse event is never required for any
state to be reachable.

### 21.18 Fonts and themes: the curated sets (C39, C40, D56–D58)

Round 3 settled that the program does not depend on a patched font. Round 4 adds the other half:
it *does* ship one, curated, for users who want icons — and curates themes the same way
(`02-research/fonts-and-themes.md`).

#### 21.18.1 The font set

- **The set: 15 families plus one symbols face.** Primary: JetBrains Mono (OFL 1.1, 331k downloads,
  13.3k stars, ligatures, italic, variable). With it: Fira Code, Cascadia Code, Hack, Source Code
  Pro, IBM Plex Mono, Commit Mono, Monaspace Argon, Geist Mono, Maple Mono, Victor Mono, Fantasque
  Sans Mono, DejaVu Sans Mono, Noto Sans Mono — all OFL/MIT, all embeddable, all with
  a current Nerd Font release. Also candidates, with their licence shown (§3.3), not bundled by
  default: SF Mono and Menlo (Apple licence — usable from the user's own install, never
  redistributed), Berkeley Mono (commercial, per-seat), Monoid (no licence file — `unknown`),
  Iosevka (14.4 MB — offered on demand).
- **What ships**: `Symbols Nerd Font Mono` (2.6 MB, one glyph set for every icon — the Nerd Fonts
  project's own recommended fallback) plus the 15 families **unpatched** (Regular, Bold, Italic
  where they exist; 11–12 MB together), compressed in the binary and never touched unless the user
  asks. Patched NFM families are **not** shipped: 15 × 3 styles would be 90–110 MB. They are
  installed on request.
- **Why Symbols Only**: one face covers every icon codepoint, works as a fallback alongside any
  primary font, and avoids shipping 15 patched megafonts. It ships under OFL 1.1; the patcher and
  scripts are MIT. Two icon sets inside it — Codicons and Font Awesome — are CC BY 4.0, so the
  About screen carries the attribution line.
- **Width is not negotiable**: only the `NFM` (mono) forms are used, one cell per glyph. `NF`
  icons are ~1.5 cells wide, PUA glyphs are East-Asian ambiguous-width, and terminals disagree —
  so an icon is always one cell plus the space that follows it, and the layout never measures a
  glyph.
- **Installing** (`codex fonts install`) copies the chosen faces to `~/Library/Fonts` on macOS or
  `~/.local/share/fonts` + `fc-cache -f` on Linux, verifies with `fc-list` or CoreText, and writes a
  marker block into the terminal's own config only with consent — kitty (`symbol_map`), Ghostty
  (`font-family`), WezTerm (`font_with_fallback`), foot (`font`) — or an iTerm2 Dynamic Profile.
  `codex fonts uninstall` removes the files and the block from the backup. Nothing is installed
  silently (Q36).
- **Some terminals need none of this**: kitty, WezTerm and Ghostty (≥ 1.2.0) ship a Nerd Symbols
  fallback; foot falls back through fontconfig. iTerm2 needs Non-ASCII Font set; Alacritty has no
  symbol map and needs a patched face; Terminal.app relies on CoreText and needs a patched face
  selected.

#### 21.18.2 Choosing the tier

No terminal API reports whether a glyph was rasterised — tofu and a space look identical. So the
tier is decided by a **cascade** and confirmed by the user:

1. `glyph_profile` set explicitly → use it.
2. `NERD_FONT` in the environment, or a terminal known to bundle a Nerd fallback → propose `nerd`.
3. A parse of the terminal's config for a curated family → propose `nerd`.
4. Otherwise → `unicode`.
5. `:glyphs test` renders the tier's table on screen and asks "do you see icons or boxes?"; it also
   runs a CPR width probe (`ESC[6n` fenced by DA1, 150 ms timeout) to see whether a sample glyph
   advances one cell or two. The user's answer is final and is written to config. The prompt, the
   bars and the modal all carry a `glyphs` command so the test is one keystroke away.

The three tiers and the single meaning table are §21.13.2. `nerd` never replaces a glyph that
`unicode` draws better: the spinner stays braille, sparklines stay braille, borders stay box
drawing — icons are for nouns (folder, file, git, warning, session), never for the ramps.

#### 21.18.3 The theme set — 25, curated for how they look

C42 sets the target: about 25 themes to cover roughly nine in ten preferences, chosen for **how
they look** — soft colours, pastel palettes, an even distribution of colour, a consistent character,
professional and minimal, plus the neon register of the reference photo — with GitHub stars as a
soft, reported but not ranked signal. The set was scored on a rubric (aesthetic fit .30, coherence
.25, contrast headroom .20, distinctiveness .15, licence .10) and the top 25 kept; the whole bench
of 69 palettes is in `02-research/data/theme-palettes.json`.

| # | id | character | mode | licence |
|---|---|---|---|---|
| 1 | `vesper` | minimal | dark | MIT |
| 2 | `kanagawa-wave` | classic dark | dark | MIT |
| 3 | `flexoki-light` | minimal | light | MIT |
| 4 | `flexoki-dark` | minimal | dark | MIT |
| 5 | `synthwave-84` | neon | dark | MIT |
| 6 | `rose-pine` | pastel | dark | MIT |
| 7 | `everforest-dark` | pastel | dark | MIT |
| 8 | `catppuccin-mocha` | pastel | dark | MIT |
| 9 | `synthwave-everything` | neon | dark | MIT |
| 10 | `gruvbox-dark` | classic dark | dark | MIT |
| 11 | `rose-pine-moon` | pastel | dark | MIT |
| 12 | `rose-pine-dawn` | pastel | light | MIT |
| 13 | `oxocarbon` | minimal | dark | MIT |
| 14 | `tron-legacy` | neon | dark | MIT port, palette CC BY-NC-SA (credited) |
| 15 | `gruvbox-light` | classic light | light | MIT |
| 16 | `catppuccin-latte` | pastel | light | MIT |
| 17 | `cyberpunk` | neon | dark | MIT |
| 18 | `nord` | classic dark | dark | MIT |
| 19 | `kanagawa-lotus` | light | light | MIT |
| 20 | `neon` | neon | dark | MIT |
| 21 | `tokyo-night-night` | classic dark | dark | Apache-2.0 |
| 22 | `tokyo-night-day` | light | light | Apache-2.0 |
| 23 | `everforest-light` | pastel | light | MIT |
| 24 | `solarized-dark` | classic dark | dark | MIT |
| 25 | `one-dark` | classic dark | dark | MIT |

18 dark and 7 light; by character 6 classic dark, 5 neon, 4 minimal and 7 that touch the pastel
register. A theme id is the `[theme] name` value; `theme = terminal` (below) is the default when
the palette can be read.

**Licence is a column, not a filter (C49).** Under §3.3 no candidate was dropped for its licence.
The 25 above are MIT or Apache-2.0 because those are the ones the rubric ranked at the top; the
non-permissive candidates stay in the bench with their licence shown and their mitigation written
down: Modus and Zenburn (GPL — separate theme file, not linked into the binary), City Lights
(CC BY-NC-ND 4.0 — optional download, no modification, no commercial terms), Monokai Pro
(commercial — user purchase), Seoul256 (no licence stated — `unknown`, user option only). They
are one `theme install` away like any bench theme. `tron-legacy` carries the CC BY-NC-SA provenance
of the Tron palette in the credits line.

**Muted is derived, never copied.** Of 36 measured palettes, 31 publish a comment colour that fails
WCAG AA on the background (12 below 3:1); only Vesper (7.28:1), Flexoki (5.19 / 4.97), Solarized
Light (4.99) and Synthwave '84 (4.66) pass. So `muted` is computed as the theme's foreground blended
toward the background until it reaches 4.5:1, and `theme check` fails any built-in whose body text
dips under 4.5:1 (Solarized Light 4.13 and Cyberpunk 4.09 are clamped, not shipped failing).

**`theme = terminal`** stays the default when the palette can be read: `OSC 10;?`, `OSC 11;?` and
`OSC 4;0..15;?` in one write, fenced by DA1, 150 ms timeout (tmux answers itself since 3.3 / 2.6;
Terminal.app does not reply), then the terminal's config file, then `AppleInterfaceStyle` and
`COLORFGBG`, then the nearest curated theme by background. The derivation clamps to WCAG AA and
derives `muted` the same way. A user's TOML theme always wins; contrast is enforced at import.

### 21.19 Motion: transitions and ambient state (new in v0.9, from C54–C55)

The research on the daemon segment applies to the whole workspace: when the TUI changes state — a
job starts, an index finishes, a pane opens, a selection moves — the change is *shown*, briefly
and consistently, never decoratively.

**What may animate.** (1) Machine progress that is genuinely in progress: a spinner glyph, a
progress percentage, a queue bar. (2) Transitions the user caused: focus moving between panes,
an overlay opening or closing, a modal appearing. (3) Arrival of new data in a live view: a metric
widget's histogram advancing, a session step appearing. **What never animates**: text content
itself, values while they are being read (no rolling digits), the bars, anything at rest, anything
that would move without a change behind it. If nothing changed, the frame did not move.

**Tokens** (durations; effects are one of: dim→normal, highlight then release, glyph cycle, wipe):

| Token | Duration | Applied to |
|---|---|---|
| `instant` | 0 ms | prompt echo, cursor moves, filter keystrokes |
| `fast` | 80 ms | selection movement, inline result swap, tab underline |
| `quick` | 120 ms | overlay fade of the scrim, glyph step |
| `base` | 200 ms | modal/overlay open and close, pane focus change, job start queued→running |
| `slow` | 300 ms | pane split/resize settle, view switch (`Alt+N`), job finish flash |
| `hold` | 600 ms | a finished job's final glyph and a changed value's highlight stay this long |
| `tick` | 100 ms | spinner cadence (10 Hz); percent text at 4 Hz, not on the tick |

Easing is the same everywhere: ease-out on arrival (fast start, gentle settle); no bounce, no
elastic, no looping decorative motion. **Rendering must be differential**: a 160×50 true-colour
frame is ~296 KB, so a full repaint at 60 fps would be 17.4 MB/s while a one-cell diff is 61 B
(measured here, 4,858× smaller); the renderer draws only changed cells and a governor drops the
spinner to a static frame when a frame cycle slips. Flashes follow WCAG 2.3.1 — at most three per
second, no large-area luminance swing — a braille cell is safe, a full-bar inverse pulse is not. Progress glyphs cycle through a fixed, legible braille set;
a finished job shows its final glyph for `slow` and then stops. Colour transitions interpolate the
theme's accent toward the rest colour over `fast`; a finished job flashes the accent at most once.

**Reduced motion.** There is no terminal standard for it (`NO_COLOR` is colour only, `TERM=dumb`
has no cursor addressing; VS Code's terminal-tab animation toggle is the nearest prior art), so
it is ours: `motion = reduced` (config, plus automatic when `TERM=dumb`, `NO_COLOR`, a non-tty, or
a slow link) turns every animation into a state change: spinners freeze on a static frame (never
a new glyph — `◌` stays "stale", `⧗` stays "queued"), transitions become instant, pulses become a
single highlight. `motion = full` is the default;
`motion = minimal` keeps only spinners. The daemon segment and every other animation obey it.

**Determinism.** Animations are driven by a virtual clock in tests: a snapshot at tick *n* is
reproducible, and the test suite includes the before/after frames of each transition. No animation
is allowed to change what information is on screen — only when it appears and how it is shaded —
which is what makes the reduced mode a drop-in replacement.

### 21.20 The location cursor, the tree and the prompt block (v3.11, SR-09)

One cursor, `ctx.loc` (§7.10), written in the notation that fits: graph dots (`sys.devices`) or fs slashes
(`/`, `~`, `.`). The prompt states it in both surfaces with two glyphs (§21.13.2):

| where you are | prefix |
|---|---|
| fs (loc = cwd) | `▸ ~/codex-engine ❯` |
| graph node | `▦ sys.devices ❯` (the top bar still shows cwd) |
| combined (graph location, fs cwd different) | `▦ sys.devices · ▸ ~/codex-engine ❯` — the active first, the other dim |

**In the TUI**, the locations have their own places: the bottom bar's `loc` segment (§21.7), the view pane's
header (`▦ sys.devices · 6 children`), and the prompt pane's prefix. **In the plain REPL** (no bars, no panes)
the prompt is a small multi-line block:

```
▦ sys.devices
▸ ~/codex-engine ❯ ls |> filter(kind == "verb")
```

- **Line 1** is the graph location — present only when a graph location is set (dim, not editable). **Line 2**
  is the fs location, the chevron and the input (the only editable line). fs only → one line, no wasted row.
- **Multi-line input** (a fenced string, an open block): the location header stays **sticky** above the block
  while the cursor moves in it.
- **The extra rows are used, not decorated**: completions drop below the input line (contextual verbs first,
  marked `context` — §8.10); ghost text is drawn on the input line; a dim hint row appears under it only when
  it has content (`· 26 children · 4 verbs here · tab`); inline highlighting (SR-05 classes and state wash)
  applies to the input line; the location lines are dim chrome. ASCII tier: `g sys.devices` / `f ~/codex-engine`.
- **`tree [loc] [depth]`** prints the same tree the view pane shows — the tree presenter of the typed `ls`
  listing (`ls --style=table|long|tree|json`), collapsed rows carrying the `› name  N · {sample}` shape hint.

The tree, the shape hints, depth 2 and the keys are §21.4; the cursor model and the resolution rule are §7.10;
the active domain and its verbs are §8.10; the echo prefix is §21.15.


---

## 22. Sessions: the journal (new in v0.4, from C24–C27)

> **In brief** — *Concept:* sessions: what a session is, the record, the file, the preamble card, the write path and crash recovery, redaction, query-first-preambles, what is not stored, permissions, relations to other records, format stability · *Basis:* C24–C27; the session-journal research (Claude Code, Codex, JSONL practice) · *Stance:* files are the source of truth; the index and SQLite are rebuildable caches; the preamble is self-sufficient · *Implementation:* append-only JSONL with an 8 KiB card, digest footer, `F_FULLFSYNC` at commits, torn-tail recovery · *Edges:* capture levels full/meta/off; private sessions; re-scrub on export

The program keeps three records of what happened: the **audit log** (§24.6) records mutations, the
**snapshot store** (§24.6) records file bytes, the **index** (§25.4) records the machine. None of
them records the *conversation* — what was asked, what was looked at before the answer, what an
agent tried and abandoned, which plan failed and which succeeded. Round 3 asked for that record,
and for it to be rich enough to be useful later without the program running: **sessions**
(`02-research/session-journal.md` is the research behind the format).

A session is an ordered journal of **steps**. A step is one act by one actor — the person at the
prompt (`user`), an agent over MCP (`agent:<id>`), or the system itself (a watcher firing, a job
finishing). A session is the unit of memory: it is what a human re-reads, what an agent is given
as context, and what the find modal's fourth section searches.

### 22.1 What a session is, and what is in one

| Property | Value |
|---|---|
| Identity | `session.<id>` — a cell (§7.4), with facets: `@started`, `@ended`, `@cwd`, `@project`, `@steps`, `@tags`, `@topics`, `@outcome`, `@size`, `@path` |
| Kinds | `repl` (a TUI session), `agent` (a session driven over MCP), `mixed` (both actors in one stream — the normal case: an agent works while the person watches) |
| Actors | `user`, `agent:<id>`, `system`; each step names one |
| Lifetime | opened when a workspace session starts (`codex tui`, an MCP connection, `codex session new`); closed on exit, idle timeout, or explicitly |
| File | one file per session, append-only while open; the source of truth (§22.3) |
| Scope | one machine, one uid, one cwd at open (the cwd may change during the session; each step records its own) |
| Unit | the **step** — the only thing a step never is: a bare keystroke (a hosted program's keys are never stored, §22.8) |

**Steps are the harness part.** Everything that happens between the question and the answer is
recorded: the resolve that found nothing, the recall that found three, the plan that was refused
by the gate, the retry. A session that contains only prompts and outputs would be a chat log; a
session that contains the steps is a trace — what an agent's retrospective needs, and what a
person means by "what did I actually do here".

### 22.2 The record

The record's kinds, and what each carries:

| Kind | Written by | Carries |
|---|---|---|
| `session.open` / `session.close` | the session itself | id, cwd, project, uid, host, tty size, reason for close, outcome |
| `prompt` | user or agent | text, mode (prompt/modal/script), context (cwd, shell, cwd-epoch) |
| `eval` | system | the parsed form, the cell addressed, the value type |
| `output` | system | the rendered text's digest and length, rows, truncated flag, the envelope error (if any) |
| `call` / `result` | agent | tool name, typed arguments, `ttlMs`, grant used; the result envelope's status, error code, row count |
| `plan` / `refuse` | agent or user | plan id, target file/layer/anchor, the diff's digest; on refusal the gate's reason |
| `confirm` / `commit` / `undo` | user or system | who confirmed, the confirm token (never the token bytes — its id), commit id, the snapshot id |
| `exec` (job) | system | job id, argv, pid, cwd, duration, exit, bytes (progress samples are **not** recorded, §22.8) |
| `host.start` / `host.exit` | system | tool, argv, mode (relay/handover), exit, duration |
| `note` | user | free text attached to the session at a point in time ("this is the one where fish PATH broke") |
| `annotate` | user or agent | tags, topics, a summary paragraph — the human/agent layer over the machine one |
| `error` | system | code, message, span (if a parse), the call that produced it |

Common fields on every record: `seq` (monotonic per session), `ts` (RFC 3339, ms), `actor`, `kind`,
`cwd`, `pid`/`ppid` (for `exec`/`host.*`), `epoch` (the graph epoch at that moment, §9.2), `dur`
(ms, where the kind has a duration), and `refs` (ids of plans/commits/jobs this step points at).
Large payloads are referenced by digest, not inlined: a preview, a diff, a snapshot.

For the composition deriver (§31.13) three fields are normative: the `prompt` record keeps the
utterance text (already recorded; redacted per §22.6), the `eval` record carries `context_sig` —
the captured feature map (family, program, domain, intent kind, slot kind, error class, root kind,
toolchain, os, the previous action class, time bucket) — and the `commit`/`result` record carries
`chosen_resolution` (the candidate or action the user or agent took) with the outcome and the
`signals` of §31.2. Without these fields the deriver has no material; they are captured only at
the decision points that already write those records.

For the prompt synthesis engine (§35) the `prompt` step carries the **prompt plan** reference: plan id,
`mode` + `mode_version`, template hashes, `prompt_hash`, per-section digests, token counts, `rung`,
`effort`, model id/rev, schema/grammar id. By default the full prompt text is **not** stored (digest
and section hashes; `prompt.store_full = true` opts into the full interactions for the user who wants
them); the plan is reconstructible from the record + the recorded inputs.

The schema is a **closed vocabulary of kinds**. A reader that meets an unknown kind skips it (and
says so); a writer never invents one without a format bump.

### 22.3 The file

```
<id>.session
┌────────────────────────────────────────────────────────────────┐
│ line 1: the preamble (card) — fixed 8 KiB slot, JSON, padded   │ ← read this and you know what
│         {"format":"codex-session/1","id":…,"status":"open"}    │   the session is about (§22.4)
├────────────────────────────────────────────────────────────────┤
│ line 2..n: records, one JSON object per line, appended         │ ← stream; a torn last line
│ {"seq":1,"ts":"2026-12-20T17:02:11.412Z","actor":"user",…}     │   is discarded, not fatal
├────────────────────────────────────────────────────────────────┤
│ footer: {"end":<offset>,"records":<n>,"sha256":"…"}           │ ← written at close; absent if
└────────────────────────────────────────────────────────────────┘   the session never closed
```

- **Where.** Default: `~/.local/state/codex/sessions/YYYY/MM/DD/<hhmm>-<ulid>.session` — under the
  user's state directory, partitioned by date, named by start time and a ULID, one file per
  session, permissions `0600` in a `0700` directory. Optional project-local
  `<project>/.codex/sessions/` when the user sets `sessions.location = "project"` or runs
  `codex session new --here` (D41; Q25). The machine daemon never reads a user's session directory.
- **The preamble is rewritten in place.** It is written at open with what is known (who, when,
  where) plus placeholders, and rewritten at close with the full card — same fixed length, so the
  rewrite is an `pwrite` of 8 KiB at offset 0, and the records after it are never moved. A session
  read while still open has a coarse card and `status:"open"`. An open session that runs long also
  **appends a `preamble` checkpoint record** (counts, latest outline, current summary) every 64
  steps or 5 minutes; the head card names the newest one in `checkpoint`, so a reader of a still-open
  session can see the fresh summary without parsing the tail — last valid checkpoint wins, exactly
  the pattern the research recommends (`02-research/session-journal.md` §8).
- **Rotation.** A session that reaches 64 MiB, or crosses UTC midnight, continues in
  `<id>.1.session` (then `.2`); the first file's card carries `next: "<id>.1.session"` and the
  continuation's card carries `resumed_from`. Most sessions never rotate; an agent left running for
  a day does. A resumed session never replays its own records: the writer continues at the last
  `seq` and a duplicate `(session, seq)` is rejected, which is the lesson from harnesses that
  re-append a transcript on resume (Claude Code) and therefore need a `uuid` dedupe.
- **The footer is the close record.** `end` is the byte offset of the end of the records, `records`
  the count, `sha256` the digest of the record bytes. A missing footer means "did not close
  cleanly" — the session is still readable up to the last complete line. A reader opens by
  truncating a torn tail (last byte not `\n`) to the last newline, treats an unterminated parseable
  tail as provisional, and — if a line in the middle is corrupt or a `seq` is missing — keeps
  reading, flags `corrupt_at`, excludes the damaged records from counts, and never rewrites history.
- **Compression is a setting, not a default.** `sessions.compress = "zstd"` (seekable frames, one
  frame per 1 MiB of records) for archived sessions; the default is plain JSONL because the
  files are meant to be `grep`-able and human-readable (D40).
- **Size.** The card is at most 8 KiB; a 1,000-step session is ~0.3–1 MB of JSONL. A session
  directory of 10,000 sessions is ~2–6 GB — the reason for a retention default (Q27) and for the
  catalog (§22.7).

**Round-14 (C87-30).** Session records carry `prev_hash` (BLAKE3) and the close footer is
`{end, records, sha256→blake3}`; the digest is one footer at session close (§22.3), not per record
(§29.4 corrected).

### 22.4 The preamble — the index card

The card is the answer to "what is this session about?" without opening it. It is the unit that a
query reads first, and the only part that is indexed eagerly.

| Field | Example | Purpose |
|---|---|---|
| `format`, `version` | `codex-session/1` | compatibility (§22.11) |
| `id`, `status` | `01jg7k…`, `open`→`closed` | identity, completeness |
| `created`, `closed`, `duration_s` | RFC 3339, seconds | time filters |
| `identity` | `{uid, user, host}` | whose, where |
| `actors` | `{user: 12, agent:claude: 40, system: 9}` | user vs agent vs both filter |
| `cwd_start`, `cwd_end`, `project` | `/Users/mds/codex-engine`, `{root, git_branch, head}` | location filter |
| `shells`, `toolchain` | `fish 4.8`, `rust 1.83` | context |
| `agents` | `[{id, kind, model, version}]` | who the agent was, if any |
| `counts` | `{steps, prompts, evals, calls, plans, commits, errors, hosts}` | "how much", and filters |
| `outcome` | `ok` · `error` · `refused` · `incomplete` | last step's status; the first thing to look at |
| `tags` | declared + derived (`fish`, `path`, `edit`, `recall`) | slice by intent |
| `topics` | top-N terms with weights, from the step text | what it was about, without a model |
| `entities` | top cells, files, components, domains touched | "the session that changed `comp.fish`" |
| `mutations` | `{n, files, layers, undoable}` | did anything change |
| `summary_short` | one line, ≤ 200 chars | the list row |
| `summary_long` | ≤ 1,500 chars | the preview pane |
| `outline` | `[{heading, seq, offset}]` | jump into the file without scanning |
| `digests` | `{records_sha256, size}` | integrity |
| `redactions` | count | honesty about what was removed (§22.6) |
| `location` | path of the file | index entry |

How the fields are produced: counts and entities are **computed** from the records (not
prose); tags are declared (the user's `annotate`, a recipe's domain tag) plus derived from entities;
topics are the top terms of the session's text under the same tokenizer the index uses; summaries
are either **heuristic** (first prompt line + outcome + mutation counts) or **model-written**
(if the user enabled it, and then `summary_src:"model:<id>"` is recorded — a card never claims a
model summary is a computed fact).

The card must be **self-sufficient**: an agent that is given only the card can decide
whether the session is worth loading, and a person can recognise "that was the fish PATH one" from
`summary_short` alone.

### 22.5 Write path: memory, flush, crash

The live session lives in the worker; the file is a sink, not the working state.

| Aspect | Rule |
|---|---|
| Buffer | steps are appended to an in-memory ring as they happen; the interactive path never touches the disk |
| Flush | a writer task batches: **≤ 250 ms** or **≤ 64 KiB** of records, whichever first, one `write` per batch (NFR23) |
| fsync | at turn end, at `commit` (the write gate already fsyncs, §24.5), at `session.close`, and at most once a second or 1 MiB while a long turn streams — **not** per record; `F_FULLFSYNC` is the turn-end barrier on macOS; the directory is fsynced once when the file is created; fsyncs are grouped per wakeup |
| Crash | the last batch may be lost (≤ 250 ms of steps); a torn last line fails JSON parse and is truncated by the reader; the digest footer is checked by `codex session check`; a session without a footer is `incomplete`, which is a normal state, not an error |
| Concurrency | one writer per file; user and agent steps share the stream and are ordered by `seq`; the order is what happened, not two logs interleaved by wall clock |
| Durability of mutations | unaffected: a committed write is in the audit/snapshot path already; the session records the *interaction*, and a lost tail never loses a commit's facts |

An intentionally simple rule, because the journal is a record: **the session is best-effort, the
mutation is not.** A crash may lose the last quarter second of what you typed; it will not lose
the write you confirmed.

**Round-14 (C87-1).** The durability inversion is fixed: routine 1 s journal flushes use
`fsync`/`F_BARRIERFSYNC`; `F_FULLFSYNC` applies on `commit` and `session.close` only. The write gate
(§24.5) — the authoritative path — uses `F_BARRIERFSYNC` on the temp file and `F_FULLFSYNC` on the
parent directory after rename.

### 22.6 Redaction and capture levels

- **`@secret` values are never written** — the same rule as the audit log (§19.5), applied at the
  record boundary. A step that used a secret records that a secret was used, not which.
- Patterns for things the program does not know are secrets (token-shaped strings, private keys,
  `Authorization:` headers) are redacted by the shared scrubber; the card's `redactions` count
  says how many.
- **Capture levels** (`sessions.capture`): `full` (default: text, values by digest, timings),
  `meta` (kinds, timings, counts — no text), `off` (no file). A session can be started private:
  `codex tui --private` writes `status:"private"` and no records beyond counts.
- Exporting a session re-applies the scrubber to the exported file — an export is a second chance
  to leak, so it is not a trust boundary that inherits.

### 22.7 Query: preamble first, load second

The query flow round 3 asked for, stated as a contract:

```
1  enumerate          read catalog.jsonl (one line per closed session) — or, if absent,
                      read the first 8 KiB of each .session file
2  filter on cards    dates · actor (user | agent | both) · location (cwd, project, path)
                      · tags · topics · counts · outcome · text (substring/regex over the card)
3  rank               recency, match quality, optionally semantic (same embedder as §25)
4  select             k sessions, or all matching
5  load               stream only the chosen sessions; use outline offsets to jump
6  interrogate        show in a session pane; or hand to an agent as context, bounded
```

- **The catalog** is a derived convenience: `sessions/catalog.jsonl`, appended with one card-lite
  line per session at close (`id`, dates, cwd, project, counts, outcome, tags, topics,
  `summary_short`, path). It is rebuildable from the files by one pass (`codex session reindex`), and
  it is never the source of truth. A `sqlite` or `tantivy` index over cards is a cache in the same
  sense (D40): allowed, never required, always rebuildable.
- **The surface is the language.** Sessions are cells (§22.1), so `session.find(…).take(5)` and
  `session.<id>.steps` are ordinary expressions (§8) and ordinary agent calls (§17.2) — the same
  resolver, no second query language. The find modal's fourth section (§21.9) calls the same
  function.
- **What a query returns** is a list of cards, not text — a UI decides what to show; an agent
  decides what to read. Loading a session is a second, explicit call, so a `session.find` never
  accidentally streams megabytes into a context window; the agent's `sessions.get` takes
  `{id, range?}` or `{id, kind?}` or `{id, around: seq}`.
- **Cost**: reading a card is a single 8 KiB read (~50 µs warm); 10,000 cards is under a second
  cold and well under 100 ms from the cached catalog (NFR25).
- **Full text** is the one filter that cannot use cards alone. Until a derived index exists, the
  implementation is `rg -F --json` over the path/date-filtered JSONL (the `rg` provider is already
  the plan for `fs` search, §7.7), then `jq`-style reduction inside the worker — no new index, no
  corpus to keep warm. A rebuildable **SQLite FTS5** (external-content) index is added only when
  cards or `rg` pass roughly 1–2 GB, thousands of sessions, or need ranked/faceted analytics;
  Tantivy if BM25 matters (`02-research/session-journal.md` §8).

### 22.8 What is deliberately not stored

- **No keystrokes into hosted programs** and no screen bytes: a host pane's session is its
  `host.start`/`host.exit` records. Optional `--record-pty` on that pane writes a separate
  sibling `.cast` file (asciinema's format, so other players can read it) and says so in the card.
- **No progress samples for jobs**: a job's record is its `exec` step with the final counts. The
  metric history ring (§21.14) is memory, not a journal.
- **No full file contents**: digests, diffs and snapshot ids. The snapshot store has the bytes.
- **No metric samples, no terminal frames, no index internals.**
- **Nothing typed before `Enter`** — a prompt line is recorded when submitted, not as it was edited.

### 22.9 Permissions, privacy, grants

The journal is the most personal artefact the program in the machine: it contains commands, paths
and mistakes. Three rules:

1. **Owner-only.** Files are `0600` in a `0700` tree under the user's state directory; the machine
   daemon (`codexd`) never opens them; a worker reads only its own uid's directory (§19.9 applies).
2. **Querying is a granted capability.** An agent may read sessions only if its grant says so
   (`sessions.read`), and the grant is per agent and per sid — the default is none. The user's own
   prompt (TUI, CLI) needs no grant.
3. **Loading is bounded and visible.** When an agent is given a session as context, the step
   records the ids and byte counts it received, and the card of the *current* session records
   what was read — a journal that reads other journals is still a journal.

### 22.10 Relationship to the other records

| Record | Holds | Link |
|---|---|---|
| session steps (§22.2) | interactions: prompts, calls, plans, notes | `refs` → plan/commit/job ids |
| audit log (§19.6) | mutations: what changed, by whom, when | each entry names its session and seq |
| snapshot store (§24.6) | file bytes before and after | a `commit` step names the snapshot |
| recall index (§25.4) | machine content, searchable | untouched: sessions are not embedded into it by default (Q31) |

A session card that lists `mutations: 3` is a promise that three audit entries say so; that is
checkable, and `codex session check --links` checks it.

### 22.11 Format stability and import

- **Versioned, additive.** `format: "codex-session/1"`; a reader ignores unknown fields and unknown
  kinds; a breaking change bumps to `/2` and the reader understands `/1` forever.
- **Import is first-class.** Sessions from other harnesses (Claude Code's `projects/*.jsonl`, Codex
  CLI `sessions/**/rollout-*.jsonl`, asciinema `.cast`) can be imported as read-only sessions with
  `provenance: "import:<tool>"`, their card computed and their records mapped best-effort. Imported
  sessions are searchable and loadable like any other; they are never written to again (R74).
- **Export** writes the same JSONL (or `.cast` for recorded host panes) so a session can be read by
  `jq`, `ripgrep`, or another tool: the format's first audience is not this program.

---

## 23. The agent surface, end to end

> **In brief** — *Concept:* an agent turn end to end: connect, discover, ask, read, write, follow, report; what the agent is given and denied; where the person's path differs · *Basis:* C4, C77, D15, D121; the MCP revision of D18 · *Stance:* the agent is a client with a token and grants, not a shell · *Implementation:* one code path with the TUI; JSON instead of ghost text · *Edges:* delegation with a budget is sketched, not specified

The agent is not a special mode of the system; it is a client with a token, grants and a session
(§19.2). This chapter follows one agent turn through the surfaces, and lists what the agent is
given, what it is denied, and where a human would do something different.

### 23.1 The turn

1. **Connect.** The client presents its token over the local socket (or stdio for an MCP client
   launched by the harness). The daemon looks up the agent record: identity, grants, session
   binding. A token from another host is refused; an unknown token is refused without a hint
   (§19.2).
2. **Discover.** The agent lists tools, resources and prompts (§17.2). The tool list is the same
   schema the TUI uses; the resources are cells, cards and saved chains.
3. **Ask.** For a sentence the agent calls `intent.plan({text, session})` and receives the
   intermediate response (§16.12): resolved slots, alternatives, open slots, the partial plan. It
   may then call `intent.run` with chosen values pinned — or answer an open slot with `ask` if its
   grant allows the read.
4. **Read.** Typed calls (`fs.find`, `sys.memory`, `net.ports`) are cheaper and more precise than
   language for an agent that knows the schema; the tool list is the grammar.
5. **Write.** Any write is a contract in `mode: apply` with the agent's grant checked per root and
   operation. A write outside the grant returns `E_GRANT_DENIED` with the grant that would be needed; the
   agent can surface that to the user (who may issue a one-shot token) rather than ask for a
   password.
6. **Follow.** `contract.watch(id, since)` streams node states; a dropped connection is resumed by
   id, never by re-sending. The result chain is the agent's evidence: per-node state, `out`, the
   evidence sample, the postcondition, and the undo handle.
7. **Report.** The agent's own reply is its prose; the daemon's record is the txn and the journal
   entry, which the agent may cite by id.

### 23.2 What the agent is given, and what it is not

| Given | Not given |
|---|---|
| the same tool schema as the person, plus `intent.plan/run` | a shell on the host by default |
| the result chain with `uncertain` distinguished from failure | the contents of files outside its grants |
| the intermediate response: alternatives and open slots | permission to fill an open slot silently |
| a session id and a resumable contract id | an unbounded loop: chains carry budgets and `E_TOO_MANY` |
| `capability.*` and `pkg.*` as ordinary reads | a licence-filtered view: licences are columns (§3.3) |

### 23.3 Where the person's path differs

A person at the TUI types a sentence at `?` and sees ghost text and a popup; the agent receives
the same lists as JSON. A person confirms a write with a key; an agent confirms with its grant or
with a one-shot confirmation token bound to the plan hash (§19.2). A person can watch the chain in
the workspace's progress pane; an agent gets the stream. Everything else — the graph, the
candidates, the plan, the verification — is the same code path, which is P3 made concrete.

### 23.4 What this enables that was not obvious

- **Audit for free**: every agent action is a contract, so the journal is a complete record of what
  it did, in a form a human can replay.
- **Agents as users of chains**: an agent that has seen `chain.photo-import` succeed can propose it
  by name for a new folder, with the chain's parameters typed.
- **Delegation with a budget**: a contract can carry a spend/attempt budget and a deadline, so a
  parent agent handing work to a child gets a bounded job rather than an open-ended shell.

---


---

# Part IV — Implementation and algorithms

*Chapters 24–34: the write gate · discovery and recall · semantics, fusion and the models · chains · scheduling · implementation notes · models and assets · learning · the program surface · the knowledge root · capabilities and the system landscape*

**What this part answers.** how each mechanism actually works, in the order a build needs it: the write path's steps and commit sequence, the recall pipeline, the semantic and model layer, chain synthesis and slot resolution, the scheduler and arbitration, the implementation facts (crates, state layout, IPC, durability), the model and asset runtime we own, and learning as a subsystem that improves the system with use.

**Boundary.** Algorithm and implementation only; the reasons for the design are Part II, the ideas Part I.

**Commentary.** Chapters 26 and 27 are the deepest of the edition (they carry the round-12 and round-13 research); §27.14, §28.1–§28.4 and §26.10 are the places where the design is still a proposal.

---

## Annex S — The language reference: grammar delta, aliases, worked examples (round 20)

*The surface added in v3.4 (R-LANG-1…9), in one place: what the grammar gains, which words are
aliases, and the five examples of the blueprint written out with their lowering, contract nodes,
undo class and completion behaviour. §8.9–8.14 is the normative text; this annex is the reference.*

### S.1 Grammar delta (§8.2)

```
fn_def      := [ "export" ] "fn" mount_path "(" [ params ] ")" block
mount_path  := ident { "." ident }                      # fn files.markdowns(dir = ".") { … }

lambda      := ident "=>" expr | "(" [ params ] ")" "=>" expr
primary     := … | lambda                               # f => f.ext == "md"

args        := [ arg { "," arg } ]
arg         := ENV_IDENT "=" expr                       # env binding (callable has an env card)
             | ident "=" expr                           # named switch
             | expr
ENV_IDENT   := ^[A-Z_][A-Z0-9_]*$

postfix     := primary { "." segment [ "(" args ")" ] | "." "(" args ")" | "[" brackets "]" | facet | action }
brackets    := env_overlay | expr                       # overlay if ENV_IDENT[=expr] list, else index
env_overlay := env_bind { "," env_bind }
env_bind    := ENV_IDENT [ "=" expr ]
action      := "~" ident [ "(" args ")" ]               # ~verify ~on_fail ~dry_run ~undo

cmd_stmt    := verb_ident { arg_atom } { action }       # statement start only (D-2); copy a b
literal     := … | glob_lit                             # '*.md' — a Query, not a Str
glob_lit    := "'" { glob_char } "'"
```

`"…"` stays the only string; `'…'` is a glob/selector literal (D-3). `~` actions must be known
names (`verify`, `on_fail`, `dry_run`, `undo`); anything else is a parse error, never a comment.

### S.2 Alias constructors (D-1)

| Bare name | Stands for | Kind of thing |
|---|---|---|
| `files(…)`, `files."md"`, `files.contain("x")` | a `Query` over `fs.cwd` (cwd, or `dir` argument) | prelude verb → `Query<Path>` |
| `list(dir = ".")` | `files(dir).all` — an enumerate | prelude verb → `Query<Path>` run |
| `data(path)` | parse a file into a `Builder` | prelude verb → `Builder` |
| `process.env.[K1, K2]` | read `env.K@chain` for the current process | cell alias of `env` read |
| `pkg[…].install(name)` | `pkg` domain + `install` capability | domain + verb |
| `job[…].dispatch { … }` | create a job (§28) with an env overlay, dispatch it | constructor + verb |
| `env.TMPDIR@chain` | plane chain read (§10.2) | cell, unchanged |

Aliases are data (`lang.aliases`), so a user can add one and recall lists it. They do not rename
anything: `fs.*`, `env.*`, `pkg.*`, `jobs.*` keep their paths.

### S.3 The five worked examples

**A · `copy` across kinds (R-LANG-1/2/3).**

```
copy(files("*.csv", mtime > 24h), ~/backup/csv)          # functional
files("*.csv", mtime > 24h) |> copy(~/backup/csv)        # pipeline — same AST
copy '~/backup/*.csv' ~/backup/csv                       # statement-start juxtaposition — same AST
copy(config.ssh.hosts."prod-eu".identity_file,
     config.ssh.hosts."staging-eu".identity_file)        # ConfigCell → ConfigCell
copy(env.RUSTFLAGS@session, env.RUSTFLAGS@program)       # EnvCell → EnvCell
sys.net.ports.where(proto == "tcp") |> copy(~/reports/open_ports.json)
```

| Call | Method picked | Contract nodes | Undo |
|---|---|---|---|
| 1–3 | `copy#1` batch (`iterate` of `fs.copy`) | `enumerate → iterate(copy) → verify → report` | ExactInverse per item, one txn |
| 4 | `copy#3` (`ConfigCell, ConfigCell`) | `read cell → gate patch → verify (adapter parse)` | snapshot diff restore |
| 5 | `copy#4` (`EnvCell@session, EnvCell@program`) | plane writer contract | plane undo |
| 6 | `copy#5` (`Table, CreatablePath`) | serializer → file write through the gate | snapshot restore |

Completion: after `copy(` the expected types are the union of all methods' first parameters —
`ExistingPath`, `Collection<ExistingPath>`, `ConfigCell`, `EnvCell`, `Table`; typing `config.`
narrows the active method to #3, so argument two offers **only writable `ConfigCell`s** (read-only
cells, deny-listed paths and plain paths are filtered out). After `copy(config.x, ` the popup
shows the narrowed set with the method signature as evidence.

**B · Convergent selectors (R-LANG-4/7).**

```
'*.md'   "*.md" (only in files("*.md"))   files."md"   files("md")   files.contain("md")
name.matches(/\.md$/)   files(mime == "text/markdown")
archive(files("*.log", size > 10MB, mtime < 30d), dst = ~/logs/old.tar.zst, dry_run = true)
```

Every row of the first line lowers to a `Query` with the same `root`; only the predicate differs
by intent (`Glob` vs `TypeOrExt` vs `NameContains` vs `Regex` vs `MimeIs`), and `files("md")`
matches by extension **or** by type `text/markdown` (a `.md` without extension is still found).
The last line shows the composition: one `Query` with two predicates, an argument `dst` and a
`dry_run` switch — its dry-run prints "n log files (x GB)" from the same enumeration that would
run. **Semantic convergence is tested:** `files("md")` and `'*.md'` must produce byte-identical
`Query` values on the same epoch (§8.11), and the pairs are in the test corpus (Annex J).

**C · Scoped environment (R-LANG-6).**

```
cargo(RUST_LOG = "debug", CARGO_NET_OFFLINE = "true", "build", release = true)
pkg[TMPDIR = "/mnt/fast_nvme/tmp", CACHEDIR = "/mnt/fast_nvme/cache"].install("duckdb")
job[AWS_PROFILE, AWS_REGION].dispatch { "s3://bucket/data.parquet" |> duckdb("SELECT count(*) FROM read_parquet($1)") }
process.env.[PATH, TMPDIR, RUSTFLAGS]
env.TMPDIR@chain
```

`cargo(…)` validates both names against the `bin.cargo` env card and attaches them to the node's
overlay; the child `build` process sees them, the TUI does not. `pkg[TMPDIR = …]` requires the
value to be a directory (existing, or creatable with consent); the install contract carries the
overlay and the audit records `TMPDIR` by name (value not recorded). `job[…].dispatch` projects
**only** the two listed variables into the job's overlay — the rest of the session environment is
not inherited from a projection, which is the leak-prevention rule. A name without `=` (`pkg[TMPDIR]`)
asks the resolver for the effective value from `env.TMPDIR@chain` and offers it; nothing is
invented. All six forms lower to an `EnvOverlay` on a contract node (the `node` plane).

**D · Mounted functions and builders (R-LANG-8).**

```
export fn files.markdowns(dir: ExistingPath{dir} = ".") {
  dir.list |> filter(f => f.ext == "md" || f.type == "text/markdown")
}
files.markdowns("~/docs").sort(by = "mtime").top(5)

fn net.listening_by_proc(proc_name: Str) {
  net.port.listen |> filter(p => p.proc.contains(proc_name))
}

fn data.relabel_and_export(src: ExistingPath{file}, idx: Int, label: Str, out_name: CreatablePath) {
  data(src).set("label[{idx}]", label).out(out_name)
}
```

`export` writes `~/.config/codex/fn/files/markdowns.codex`, creates `fn.files.markdowns` (desc,
typed switches, source span, embedding) and overlays the callable on the `files` path; the
completion of `files.m` lists it with its signature, and a call is dispatched as a mounted method
(§8.9). The second and third are session-local. The chained form
`data("sales.csv").set("label[1]", "Legend Label").file.out("legend_sales.csv")` is the same
builder walked member by member; `out` is a `write_to` under the hood, so it is a gated write with
a snapshot undo — a mounted function has no privileges of its own.

**E · Units, vectors, inline contract modifiers (R-LANG-9).**

```
let total_mem = sys.memory.total
let proc_rss  = ps.where(cpu > 5%).mem.sum()
let ratio     = (proc_rss / total_mem) * 100%

files("backup-*.tar.zst").map(f => { name: f.name, age: now() - f.mtime, size: f.size })
  .where(age > 14d && size > 500MB)

move(files("*.tmp", age > 7d), ~/trash_staging)
  ~verify(dst.count == before + n && src.count == 0)
  ~on_fail(report("cleanup incomplete, rolled back"))
```

`proc_rss / total_mem` is a `Size / Size → Float`; `* 100%` yields a `Percent`; `now() - f.mtime`
is a `Duration` compared with `14d`; the move's dotted chain carries two `~` actions that lower to
the node's `postcondition` and `on_fail` fields (§16.3) — not to a string.

**D188 — the engine build is broad by default; every knob is measured, not assumed** (owner,
2026-12-24, round 21). The pinned `llama-cpp-2` build enables the useful surface rather than the
minimal set: `metal`, `common`, `llguidance`, `sampler`, `openmp`,
`dynamic-backends` (one binary across hosts), with `vulkan`/`mkl`/`opencl` only where a host
needs them; and the runtime knobs are swept and recorded: flash attention, KV quantisation
(`type_k`/`type_v`), KV/prefix reuse across turns, `n_batch`/`n_ubatch`, threads, mmap/mlock.
A knob that degrades quality or latency on our 150-doc set is disabled with the number recorded.
The **runtime adapter** (intent→slot, permission-boundary negatives, hard negatives — `H-neg`) is
trialled before v0.1: it was never tested (the closed `E-adapter` covered extraction only).

**Superseded in part in v3.6** (D189, D190, D195): the broad build measured as a no-op and one
hard failure — `sampler` is an empty feature, `openmp` is inert on macOS, `dynamic-backends` does
not build — so the build is the pinned set (`common`, `metal`, `llguidance`; `+openmp` on Linux),
the knob sweep is the measured profile of §30.7, and the runtime adapter closed no-go (§T.9).

---
