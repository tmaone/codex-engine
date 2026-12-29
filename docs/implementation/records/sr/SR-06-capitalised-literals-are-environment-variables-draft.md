---
id: "SR-06"
type: "sr"
title: "Capitalised literals are environment variables (draft \u00b7 open) (2026-12-28)"
status: "folded"
since: "v3.9"
---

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
