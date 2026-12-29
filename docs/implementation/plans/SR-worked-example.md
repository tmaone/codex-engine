## Worked example (for the fold, from SR-06/SR-07) — exporting `HOMEBREW_*` env vars to a file

Owner: "include as an example, it may be useful later on."

Goal, in three forms: (1) dump the effective values to a file; (2) persist them for later sessions;
(3) feed another tool.

**A — typed, write-gate dump**
```
rows = env
  |> filter(e => e.name ~= /^HOMEBREW_/)
  |> sort(by = name)
  |> map(e => "{e.name}={e.value}")
  |> join("\n")

set fs."~/homebrew.env" = rows
```
Uses SR-06 (env reads, `env` enumerable), SR-07 (`filter`, `sort(by=)`, `map`, `join`), §24 write gate
(anchored, audited, snapshot, mode). `HOMEBREW_GITHUB_API_TOKEN` matches the key-name rules → it is a
**handle**; `{e.value}` renders the placeholder, so the dump cannot leak the token without the user's
explicit reveal; a file holding handles is `0600`.

**B — redirect form**
```
env |> filter(e => e.name ~= /^HOMEBREW_/) |> map(e => "{e.name}={e.value}") |> join("\n") > homebrew.env
```
SR-02 (`>` on the statement's output).

**C — Homebrew's own set — `brew shellenv`**
```
bin.brew("shellenv") |> filter(l => "HOMEBREW_" in l) |> join("\n") > ~/homebrew.env
```
Curated (PREFIX, CELLAR, REPOSITORY, PATH, MANPATH, INFOPATH), not the user's HOMEBREW_NO_* settings.

**D — shell escape (L3, what one does today; the route the design replaces)**
```
bin.sh("-c", 'env | grep "^HOMEBREW_" | sort > ~/homebrew.env')
```
argv-only literal; the gate does not see the write; secrets bypass masking; `~` expanded only by the
nested shell.

**E — persistence is a plane write, not a file**
```
env.HOMEBREW_NO_ANALYTICS@universal = "1"      # persisted plane (SR-06) -> state store
```
(Linux equivalent file: `~/.config/environment.d/60-homebrew.conf`, the `user-login` plane, §10.)

**F — routine**: `fn user.export-env(prefix, path) { … }` wrapping A.

**Stakes recorded**: secrets (`*_TOKEN`, `*_KEY`, `*_SECRET`) → handles, masked; `env.*` is the
daemon's effective value (§9.6 staleness; `env.NAME@chain`, `@shell` show the planes); format
quoting (.env vs `export ` lines vs environment.d) handled by the gate's adapters; unset →
`E_ENV_UNSET` vs set-but-empty kept (SR-06).
