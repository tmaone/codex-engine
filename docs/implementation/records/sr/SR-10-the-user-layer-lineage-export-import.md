---
id: "SR-10"
type: "sr"
title: "The user layer: lineage, export/import, migration, profiles (draft \u00b7 open) (2026-12-28)"
status: "folded"
since: "v3.12"
---

**Owner's words (summary).** "the lineage of things and setups and configurations and functions
definitions … modifications and customizations the user may have defined … spans across all the
platform functionalities: env variables, configs, code-based configs and settings, package sets, their
usage (e.g. `ls = eza`, `du = dua`), package families as an expansion to the default sets, custom
functions, node functions, chain macros, chains, preferred/stored artifacts/locations and histories,
routines (conditional on file/folder changes, timed/cron, cleanups), custom prompts and prompt
instructions, a whole sub-graph or sub-root domain — anything built on top of our platform and
framework, even the collection of his sessions for future lookups and lineage, system configuration
settings … adequate and luxurious ways of currying them as he wishes: export/import, import in
another host, migratable profiles, revisioning with git, safe to export/import, not interfering with
the codex platform — exported described and defined adequately, so that on import they are safe and
reflect exactly what was intended; transparent and defined."

**Consultation (parent, 2026-12-28).** The object is the **user layer**: a `profile` = `profile.toml`
manifest (schema `profile/1`, name, version, codex version range, requires, items with kind/id/digest/
state/lineage) + `items/<kind>/…` in native formats, deterministic and git-native (plain files, sorted,
LF; archive form optional); items: env (planes `program`/`universal`/managed shell block), config
(`config.toml`, `providers.toml`, `agents/*.toml`), aliases/usages (`lang.aliases` user scope),
functions (`~/.config/codex/fn/**`, node functions), routines/chains/macros (protocol 29; imported
**disabled**), package sets/collections (installed only on explicit `--install`), locations/bookmarks/
history (opt-in), prompts (§35 user templates), learned stores (§31; opt-in `--with-learned`),
sessions (§22; opt-in), user domains (new, declarative only). Export redacts secrets to `{secret: NAME}`
placeholders; import validates manifest+digests+schema, builds a per-item **plan** (add/change/
unchanged/conflict/needs), applies through the write gate (snapshots, undo), never executes code, never
writes outside the user's config/state roots, never touches the platform data/seed; conflicts are data
(`--force`, `--into <profile>`); idempotent (export→import no-op). Lineage on every item (origin
kind/ref/at/by, derived_from, supersedes) + `codex profile diff|show|why|export|import|plan|apply|list|
tag`. Precedence: platform layers → user layer (profile) → session (§7.8's `user` layer, unchanged).
Decisions: name (profile), default content set, triggers travel disabled, opt-ins, stacking.

**Owner's answers (2026-12-28).** (1) name **profile** agreed. (2) default = everything included;
sessions opt-in (not suggested for git, doable), learned opt-in (host-bound; for an exact
reproduction after a reformat); set once and remembered, explicit opt-out later. (3) triggers
imported but disabled. (4) opt-in yes. (5) one active `default` profile always assumed unless
another is named (`profile.active = "my-profile"`); import merges into the active profile unless an
explicit profile is named. (6) user domains — owner asks for the most sensible accommodating
solution (his assumption: a user sub-domain from our domain concept) → **the `user` root** with
declarative `fs-tree` / `document` / `map` resolvers, no code. (7) no embedded git.

**Owner's steering (2026-12-28).** For git: not embedded; if the user has initialised a repo in the
profile folder, support revisioning — not on every change; commits annotated and made per batch,
after considerable changes, or at session end; beware flip-flopping (runtime characteristics hooked
in at REPL start/end, routine runs) — the profile is the pristine copy of the user's intentions,
stable, not over-committing.

**Status.** folded in v3.12 and v3.13 — §36 (profiles, lineage, export/import, `user` root); §36.8
revisioning (content-based pending set; commit at session close / threshold / quiet period /
explicit; never on start, never from routines; intent only; `private/` gitignored; annotated
message). Protocol 38 v0.1 (§8b).

---
