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
