# 30 — Artifact Protocol (draft v0.1)

Status: **draft v0.1 (round 22)**, owner-directed 2026-12-25. Core concept; implementation
planned. Companion to protocol `24` (graph), `25` (state), `28` (claims), `29` (routines).

## 1. What an artifact is

An **artifact** is a thing an execution (or an inspection) has **encountered, used, referenced,
or changed** — not something constructed by us. It is the concrete object behind a step: the URL
of a `curl`, the source and destination of a `cp`, the directory an `ls` listed, the config a
daemon was started with, the `Brewfile` a bundle installed from, the plugin a runtime loaded.
Artifacts are what the chain actually touched; capturing them makes the recent and the touched
explicit in the graph — where it is, what it is, when it was seen, by which step.

## 2. Kinds and what is recorded

| kind | locator | typical attributes | typical roles |
|---|---|---|---|
| `path` (file) | absolute path | size, sha256, mtime, mode, owner, mime/format, line count | source, destination, read, written, removed |
| `dir` | path | entries count, total bytes, shallow listing | listed, served, source, destination |
| `url` | scheme://host/path?query | scheme, host, status (if fetched), content-type, size | requested, fetched, referenced |
| `config` | path or key path (`ssh_config:Host.X`) | format, hash, owner layer (protocol 25) | read, written, served |
| `brewfile` / `manifest` | path | declared packages/casks, taps | installed_from, changed |
| `plugin` | runtime + id (e.g. hermes plugin `foo`) | id, version, path, enabled | loaded, installed, removed |
| `service` | unit label / plist / rc service | name, state, config paths | started, stopped, configured |
| `archive` | path | format, members count, extracted to | extracted, created |
| `repo` / `image` | remote or local path | url/ref, commit/tag | cloned, pulled, built |
| `socket` / `port` | host:port | protocol, pid, service | opened, listening, connected |
| `envvalue` | var name (restricted value) | hash only | set, read |
| `credential` | locator only | hash only, never content | used (restricted) |

Record:

```
artifact_id   kind + canonical locator (stable)            e.g. path:/Users/mds/.ssh/config
kind          above                                        url:https://example.com/x.tar
locator       path | url | id
attributes    typed (size, sha256, mtime, format, …)      versioned; changes are new observations
role          source | destination | input | output | read | written | listed | served | installed | removed
first_seen / last_seen   timestamps; observation history (protocol 25 state store)
state         present | changed(hash) | missing
capture       execution_id, step, rule (which option/operand produced it), claimed?
links         to related artifacts (cp: source → destination; archive → extracted files)
sensitivity   normal | restricted (credentials: locator + hash only, never content)
```

## 3. How artifacts are captured

At chain-compile time the resolver already knows every option's **artifact slots** (from the
card): a positional that is a path, a `--output` destination, a URL operand, a config flag, a
file option. Each option record in a card gains `artifact: {kind, role}` where the docs state it
(derived from the option description: "write to FILE", "read from FILE", "URL to fetch"); where
the card is silent the resolver can still infer the generic kinds (path-valued option → `path`
artifact with role per direction; URL-valued → `url`).

Capture happens **at the step**, not after: before execution the resolver records the input
artifacts (existence, hash, stat); after execution it records the outputs and the changes
(new hash, created/removed, destination existence). A failed step records what it had reached
(so "what was I just editing" survives a failure).

**Worked examples (the owner's list):**
- `curl URL` → `url` artifact (role requested) + optional destination `path` (role output).
- `cp A B` → `path` A (source), `path` B (destination), link `copied_to A→B`.
- `wget URL` → `url` artifact + saved `path`.
- `nginx` spawn → `dir` served (root), `config` (if non-default), log paths, `port`/`socket`.
- `brew bundle --file Brewfile` → `brewfile` artifact + links to each package installed.
- `ls DIR` → `dir` artifact (role listed) with shallow attribute snapshot.
- a runtime plugin load (`hermes plugin foo`) → `plugin` artifact (runtime, id, version, path).
- `tar -xf a.tgz` → `archive` → extracted `path`s (links `extracted_to`).

## 4. Lifecycle, recency, and the "recent artifacts" view

An artifact is an identity + an observation stream (`as_of`, hash). Recent = `last_seen` within a
window, queryable overall or per context (`ctx:<session>`). "Artifacts I touched in this task"
is a first-class query that a routine or an agent uses to resume work. Persistent artifacts
(files on the host) can be re-observed (protocol 25); ephemeral ones (a URL, a scratch path) keep
their last known attributes and are marked `as_of`.

## 5. Graph and claims (on 28)

Node `artifact` (id = kind + canonical locator) with claims: attributes (`size_bytes`, `sha256`,
`format`, `state`), `kind`, `sensitivity`, observations. Edges: `encountered_in` (execution →
artifact), `step_of` (→ step), `produced_by` / `consumed_by` / `changed_by` (step/program),
`located_at` (artifact → path), `derived_from` (cp: dest ← source), `artifact_of` (program, e.g.
`Brewfile` → `brew`), `related` (source→dest), `instance_of` (→ kind class), `restricted_as`.
Routines (29) may reference artifacts as contract types (`disk-usage` returns `dir` artifacts as
heavyweights); statements can name an artifact ("`/opt/homebrew/bin/foo` was replaced").

Queries this enables: "what files did this task touch, in order"; "all URLs fetched this week";
"the config nginx was started with"; "which artifacts are new/changed since T"; "who wrote this
file (which execution)". This is the material for grounded statements like "60 % of the space
in Downloads is these three repositories" — the artifacts are the items and the numbers.

## 6. Safety and restraint

Credentials, keys and secrets are **never** stored as content: `sensitivity: restricted` keeps
locator + hash only (like protocol 25 §4). Large artifacts keep attributes (size, hash) not
copies. Artifact capture is limited to what the step declared or the option semantics imply —
no filesystem scanning beyond the step's operands.

## 7. Evaluation (when implemented)

Per operation class: slot-derivation coverage (how many options have a documented artifact
slot), capture precision/recall on the reference list above, statement grounding (the artifact
named is the operand), and the "recent artifacts" queries answered from the ledger.
