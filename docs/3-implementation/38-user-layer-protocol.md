# 38 — The user layer and profiles protocol (v0.1, draft)

Status: draft for fold (v3.12). Request: `SR-10` (owner's answers 2026-12-28). Companion to §6.3
(state), §7.8 (layers), §7.12 (domains), §8.13 (fn mounts), §10 (planes), §22 (sessions),
§24 (write gate), §27 (chains), §29 (routines), §31 (learning), §35 (prompt synthesis).

**In brief** — *Concept:* the **user layer** is everything the user built on top of the platform —
env, config, aliases/usages, functions, routines/chains, package sets, locations, prompts, user
domains, optionally learned stores and sessions. It is exported as a **profile**: a manifest +
native files, deterministic and git-friendly, with lineage on every item and secrets as
references. *Stance:* export describes, import replays through the write gate; nothing executes on
import; the platform's own data is never in a profile and never written by an import; the user
layer is the §7.8 `user` layer and nothing above it.

## 1. Object model

- A **profile** is a directory: `profile.toml` (manifest) + `items/<kind>/…` in native formats.
- Manifest (`profile.toml`): `schema = "profile/1"`, `name`, `version` (user-set, e.g. `2026-12-28.1`),
  `created`, `codex_version {min, max?}`, `host {family, arch}` (informational only), `requires[]`
  (`{kind: program|capability|package|family, name}`), `items[]` with
  `{kind, id, path, digest, state, requires[], lineage}`.
- **Kinds** (closed, extensible by schema bump): `env`, `config`, `alias`, `usage`, `fn`,
  `method` (node function), `routine`, `chain`, `macro`, `set` (package set), `location`,
  `prompt`, `domain`, `learned` (opt-in), `session` (opt-in), `artifact` (opt-in).
- **Lineage** on every item: `origin {kind: authored|imported|learned|session, ref?, at, by?, host?}`,
  `derived_from?`, `supersedes?`. `codex profile why <item>` renders it.
- **Active profile**: `profile.active` in `config.toml` (default `"default"`). The active profile's
  directory is `profiles/<name>/` under the config home; items are materialised at their normal
  places or read from the profile store (implementation: the profile directory *is* the store; the
  user's config home is the active profile).
- **Config home**: `~/.config/codex/` holds `config.toml`, `providers.toml`, `agents/`, `fn/`,
  `prompts/`, `routines/`, `domains/`, `profiles/<name>/` (named), the active profile's items.

## 2. What is exported (by default) and what is opt-in

**Default: everything** — `env`, `config`, `alias`, `usage`, `fn`, `method`, `routine`, `chain`,
`macro`, `set`, `location`, `prompt`, `domain`.

**Opt-in** (settings `profile.include.sessions`, `profile.include.learned`; set once, remembered;
`--with sessions|learned|artifacts` on the command; explicit opt-out later):
- `session` — the §22 journals. Not suggested for git (volume, personal content); possible.
- `learned` — the §31 stores (preferences, compositions, recipes, statistics). Host-context-bound;
  the user may want exact reproduction after a reformat.
- `artifact` — stored artifacts/files (by reference; contents only with `--with-artifacts=copy`).

**Never**: secrets (secret-shaped values become `{secret: NAME}` requirements), caches, models, logs,
job history, `sys.*`/host facts, OS-level configuration (`defaults`, launchd, `/etc`), the
platform's `data/` and seed, credentials in `providers.toml`.

## 3. Export

- `codex profile export [<name>] [--out <dir>] [--with …] [--without …] [--archive <file.tar.zst>]`
- Deterministic: items sorted by (kind, id), canonical TOML/JSON, LF, no mtimes → same layer, same
  bytes; each item digest, manifest digest.
- `{secret: NAME}` for secret-shaped values (env, config tokens); the item records a requirement.
- Plain directory (no embedded git); the user's repo revisions it (`git init`, tag = version).
- An optional deterministic archive for transport.

## 4. Import and migration

1. **Validate**: manifest schema; digests; `codex_version` range; each item through its adapter
   (TOML schema, `.codex` parse, prompt template slot check). Unknown item kinds are kept opaque and
   warned (forward-compatible); a newer `schema` is refused with a message naming the version.
2. **Plan** (always shown; `--dry-run` the default): per item `add · change · same · conflict ·
   needs · invalid`; `needs` = a required program/capability/family is missing; `{secret: NAME}`
   requirements listed.
3. **Target**: default the **active profile** (merge); `--into <profile>` (existing) or
   `--new <profile>`; `--force` to permit overwriting a differing item; conflicts are data.
4. **Apply through the write gate** (plan → snapshot → commit → undo; one txn set
   `profile.import.<id>`): writes only inside the config/state home (profiles dir, `fn/`,
   `prompts/`, `routines/`, `domains/`, state store); never `/etc`, never `data/`, never the seed;
   never a shell rc block without the normal confirm; package sets only on `--install` (explicit).
5. **Nothing executes on import**: functions are definitions; routines and triggers arrive
   **disabled / armed = false**; chains un-armed; prompts are data; domains are declarative views.
6. **Idempotent**: export → import on the same host = `same` for every item, no writes.
7. **Secrets**: `{secret: NAME}` is satisfied from the host's env/planes or asked for; never
   written into a file; a missing secret is `needs`, not a failure.
8. **Rollback**: the import is one txn set; undo restores all items (and snapshots).

## 5. Profiles and precedence

- One **active** profile at a time (`profile.active`, default `"default"`, always assumed). Setting
  `profile.active = "my-profile"` makes it active; the profiles live in `profiles/<name>/`; switching
  is a write-gate operation with undo.
- Precedence unchanged: platform (0–2) < admin (3) < user (profile, 4) < env (5). A profile is the
  `user` layer's content, not a new layer.
- `codex profile list | show [<name>] | diff [<name>] | export | import | plan | apply | use <name>
  | new <name> | forget <name> | why <item> | tag [<version>]`.

## 6. User domains (the `user` root)

A **user domain** is a declarative, read-mostly sub-tree declared in the profile
(`profiles/<name>/domains/<id>.toml`, copied to `domains/` in the export):

```toml
id = "projects"          # the domain is user.projects.*
resolver = "fs-tree"     # v1 kinds: fs-tree | document | map
path = "~/Projects"      # fs-tree: a directory; document: a TOML/JSON/YAML file
facets = ["@path", "@size", "@mtime"]   # optional
```

| resolver | children | example |
|---|---|---|
| `fs-tree` | each entry under the directory is a node (dirs enumerable, files leaves) | `user.projects.codex-engine` |
| `document` | keys of a TOML/JSON/YAML file are nodes, typed leaves | `user.recipes.build.toolchain` |
| `map` | static `key = cellpath` entries — a namespace alias | `user.shortcuts.cfg = "config.shell.default"` |

- Rules: the `user` root is reserved (16th registered root, present only when declared); the
  `id` matches `^[a-z][a-z0-9_-]*$`; no collision with other root domains; declaration only — no
  code, no network; reading goes through the adapter with the §9 coherence rules (watchers, epochs);
  a write to `user.*` maps to the backing file through the write gate (undo by snapshot).
- No capabilities in v1 (generic prelude verbs: `list`, `filter`, `inspect`, …); a domain may
  declare `@desc` for its title.
- The tree shows `user` like any domain (SR-09): `▦ user.projects ❯`.
- A domain needing code is still the §7.12 seam (a crate) — out of scope here.

## 7. Settings

- `profile.active = "default"`; `profile.include.sessions = false`, `profile.include.learned = false`,
  `profile.include.artifacts = false` (remembered opt-ins); `profile.export_dir` optional.
- `profile.verify_secrets = true` (default) — redaction is not optional.

## 8. Security

- Never import-execute; triggers disabled; shell blocks via confirm; sets via `--install`.
- Only the config/state home is written; nothing in `data/`, seed, `/etc`.
- Imported items are untrusted input: validated by adapter; injection strings stay data; a routine
  whose trigger would run code needs explicit arming (`codex profile arm <routine>`), recorded.
- Secrets are references, never values.

## 8b. Revisioning (owner steering 2026-12-28)

If the profile directory is a git repo (user-init), codex keeps it current: content-based pending
(diff vs HEAD), commits at session close / considerable-change threshold (default 3 items or a
structural change, after a 120 s quiet period) / explicit; never on start, never from routine runs;
intent items only (runtime state, learned, sessions, artifacts live in `private/`, gitignored);
annotated message (`profile(<name>): N changes` + per-kind summary + session/host/txn). Never inside
an in-flight import or confirm. `profile.commit.on = session | threshold | manual | never`;
`codex profile commit|status|log|tag|diff`.

## 9. Open points

- Nested profiles (inheritance) — deferred; one active profile now.
- `document` resolver write-back (editing a key of a document) — v1 read-only for `document`, gate
  write for `fs-tree`/`map` targets that are cells.
- Cross-host `needs` resolution (auto-install of packages) — explicit `--install` only.
