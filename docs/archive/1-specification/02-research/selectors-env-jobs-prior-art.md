# Prior art — convergent selectors, scoped environment, job dispatch (round 20 research, 2026-12-24)

*Task 2 of `deleg_3ed95881`. Local tools checked: fd 10.5.2, rg 15.2.0, git 2.54.0, jq 1.7.1,
macOS find. Verified / UNVERIFIED marked; sources dated.*

## 1. Query IRs

SQL → relational algebra → logical → physical is the oldest convergence stack (Codd 1970; System R
1979). Calcite's `SqlToRelConverter` turns any dialect's `SqlNode` into `RelNode` (relational) +
`RexNode` (scalar), and `RelBuilder.scan().filter().project().build()` is an immutable-node
builder (calcite.apache.org/docs/algebra.html, fetched 2026-12-24; project since 2014-06).
Substrait is a serialised cross-language relational algebra (repo 2021-08-31; releases observed
from v0.24.0, 2023-02-12). PRQL 0.1.0 (2022-03-21) compiles pipelines to SQL only; Malloy
(repo 2021-08-13) likewise. Polars `LazyFrame` and DuckDB `LogicalOperator` expose a logical plan
(`explain()`). jq has pipes, no separate IR. **Lesson:** an IR is small, typed, serialisable; the
front-ends own the surface sugar; convergence is always N→1.

## 2. Nushell is the closest model — and a warning

Glob is a distinct type (`glob`, annotation only, no literal syntax); a bare `*.md` is a glob,
`'*.md'`/`"*.md"` a literal string. Since **0.91.0 (2024-03-05)** a string *variable* passed to a
glob-accepting command is not expanded (`glob $f`, `$f | into glob`, `let f: glob` are the ways).
Two dialects coexist: file commands use `nu_glob`; the `glob` command uses `wax` with `{a,b}` and
different `--exclude` semantics; 0.118 changed `~/` expansion. **A named dialect matters.**

## 3. Pattern languages differ measurably (locally verified)

- `fnmatch('a/b/c.md','a/*.md')` is **true** — Python's `*` crosses `/`; `glob('**/*.md')` without
  `recursive=True` acts as `*/*.md`.
- `git ls-files -- '*.md'` = 181 paths, `:(glob)*.md` = 3 (root only): the default pathspec's `*`
  crosses `/`, the glob magic's does not.
- `fd` is regex by default (`-g` for glob); `-e md` matches **directories** too unless `-t f`;
  fd silently honours `.gitignore/.ignore/.fdignore`.
- ripgrep's `md` type is 7 globs (`*.markdown *.md *.mdown *.mdwn *.mdx *.mkd *.mkdn`) —
  extension-based, not content.
- `find -name` matches the basename; `-newermt` works on macOS BSD find.
- Shells: unquoted `*.md` is expanded by sh/bash/zsh (bash leaves the literal on no match; zsh
  errors `no matches found`); zsh does not glob a variable without `${~p}`/`GLOB_SUBST`.
  Implicit globbing of strings is a known footgun (spaces, `..`, `[ab]` as a class on a literal
  name) — the reason for Nushell's 0.91 breaking change.

## 4. Type-based selection

shared-mime-info combines `<glob>` and magic rules in one database; libmagic (`file --mime-type`),
Apple UTIs and `ls | where type == file` (entry kind) are the precedents. fd has no MIME filter;
ripgrep types are globs. `file` reports MIME from magic, git is name-only, XDG weights name and
magic with magic taking precedence. **Recommendation:** `type ==` is the entry kind; content type
is a separate, explicitly expensive predicate `mime('text/markdown')`.

## 5. Scoped environment

POSIX `FOO=bar cmd` is a grammar special case: prefix only; not uniform over builtins/functions
(bash/zsh make it local to a function and unset after; dash **persists** `FOO=bar :` because `:`
is a special builtin); no clearing. `env -i FOO=bar cmd` and `env -u` exist for what the prefix
cannot express; `env` only execs programs. systemd.exec: `Environment=`, `EnvironmentFile=` (UTF-8,
newline list, `#`/`;` comments), `PassEnvironment=` (whitelist, unknown names silently ignored),
`UnsetEnvironment=` (applied **last**). `systemd-run --property=Environment=` expands `$` unless
`$$` or `--expand-environment=no`. `at` snapshots the caller's environment except `TERM`,
`TERMCAP`, `DISPLAY`, `_`, plus umask. direnv: per-directory `.envrc`, `allow`-gated. Nix:
`wrapProgram`/`--set`/`--prefix` bake env at build time. `sudo -E` vs `env_reset`/`env_keep`; ssh
`SendEnv`/`AcceptEnv` (default `LC_*`/`LANG`). **Leak modes:** inheritance into children, global
mutation (`launchctl setenv`, direnv export), stale files, secrets in argv, "cleared" environments
that still pass manager state.

## 6. Job dispatch

`at` returns a numeric job id (`atq`, `atrm`, `at -c N` shows the dumped script and env snapshot);
`batch` is load-gated `at`. `systemd-run --user --unit=name --property=Environment=…` creates a
transient unit, returns at once, `--wait` blocks and gives the exit status; status via
`systemctl --user status/show`; `--job-mode=` since v258. `launchctl submit -l label -p prog -o/-e`
is the plist-less variant; cron has no handle and a minimal environment. **Handle = opaque id +
query + cancel + wait; job env captured at dispatch, never re-read.**

## 7. Builders

Calcite `RelBuilder` (immutable nodes + `build()`), SQLAlchemy `select().where()` (generative),
ActiveRecord relations, Polars `LazyFrame.filter().select()`, jq pipes, Prisma object trees are
sound as sugar over an immutable ADT; they break once mutable (Knex-style objects) or when
equality is identity. SQLAlchemy uses compile-cache keys, Polars `explain()`; Substrait protobuf is
the serialised form. Captured env values and glob literals must be **data in the node**, not
closures.

## Verdicts

- **Canonical `Query<T>{root, predicates[], projection}` — adopt with changes:** keep predicates a
  typed AST (no glob/regex *text* as a predicate), add `order`/`limit`/`source`, make the IR the
  only equality/serialisation surface.
- **Single-quoted glob literal — adopt**, with one dialect: documented `**`, `*` does **not** cross
  `/`, no-match = empty set, `\\`/`[]` handling, regex only by explicit constructor.
- **Node-scoped immutable env overlay — adopt**; express `unset` and `clear` (systemd precedent);
  snapshot at dispatch; never in argv.
- **Job constructor + dispatch returning a handle — adopt**; `status`/`wait`/`cancel`/`logs` on the
  handle; id opaque and stable; re-dispatch is a new handle.

## Pitfalls (top 5 per area)

1. *Query IR:* mutable builders; surface syntax (glob vs regex as text) leaking into the IR; no
   projection/order; losing provenance; non-serialisable plan versions.
2. *Patterns:* implicit string globbing; fnmatch `*` crossing `/`; two dialects; no-match
   behaviour; `[ab]` on a literal name.
3. *Type:* extension ≠ MIME; case; directories matching extensions; magic cost; UTI vs MIME names.
4. *Env:* prefix vs special builtins; inheritance leaks; argv secrets; stale files; no unset.
5. *Jobs:* handle-less dispatch; late env resolution; env lost on restart; cancel racing start;
   log addressing.

*UNVERIFIED left open:* Substrait first tag date; Malloy open-source date; DuckDB/Polars
serialise APIs; launchd.plist keys (local man grep empty); macOS atrun default; ssh TERM default.
