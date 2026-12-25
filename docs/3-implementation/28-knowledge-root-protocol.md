# 28 — Knowledge Root and Claim Protocol (draft v0.1)

Status: **draft v0.1 (round 22)**, owner-directed 2026-12-25 (the root structure for absorbing
external content). Companion to protocols `22`–`27`. Highest-level document of the set: every
other protocol describes views of what this one defines.

## 1. The root: one subject, one claim, one source

Everything the system holds is a **claim** about a **subject**. The root is therefore two
hierarchies crossed: *what the knowledge is about* (subject classes, §2) and *where it comes
from* (source tiers, §3). Nothing is ever stored without both.

```
Root
├── subject:  what a claim is about            (entity, typed, identified, §2)
├── claim:    subject — predicate — value      (typed, qualified, append-only, §4)
└── source:   who said so, on what basis       (tier, pointer, licence, date, §3)
```

A card, a graph edge, a lingual description, a state observation, a doc record: all are
**materialised views** over claims (by subject / predicate / tier filters), never separate stores
of truth.

## 2. Subject classes (the only top classes; every other class is a subclass)

| Top class | Subclasses (depth 1) | Examples of deeper levels |
|---|---|---|
| **program** | executable, applet, subcommand, implementation class | program → option / operand / env / config path / subcommand → attribute |
| **system** | knob (sysctl, defaults domain, nix option), service (launchd/systemd/OpenRC), format (file format), path, device, clock, locale | system → domain (kernel, network, users, power, lookup, time, storage, locale) → surface → key |
| **package** | distribution, package manager, package, file | manager (dpkg/rpm/pacman/nix/apk/brew) → package → file/version/dependency |
| **doc** | page (man/info/pkgdoc/kernel doc), section, span | level (program/system/development) → section → page → span |
| **construct** | our own: intent, verb, grammar rule, error class, chain step, query verb, node type, edge type, function | language → construct → parameter |
| **context** | host, family, session, task, observation | host → family → snapshot / session → observation |

`level` (program/system/development) is an attribute of `doc` and of `system`/`program`
subjects, not a top class. `landscape` (baseline, container, development, package-manager,
OS-services) is an attribute on `context`/`package` subjects.

## 3. Source tiers (the second axis; every claim names exactly one)

| Tier | What | Examples | Authority for |
|---|---|---|---|
| **T1 corpus** | the subject's own documentation, harvested | man/help/completions/info/doc tree | what the program/OS states about itself |
| **T2 enumerator** | another program's reading of state | `defaults read`, `systemctl show`, `sysctl -a` | observed state, accessibility method |
| **T3 observed-state** | files/env/argv we read or saw | config file hash, env of a process | what is on the host now |
| **T4 package manifest** | vendor file lists and checksums | `dpkg --verify`, `rpm -V`, formulae files | what the vendor shipped |
| **T5 curated** | human/maintainer knowledge with a reason | `short-label-map` entries, `DYLD_*`, `/etc/paths.d` | where no corpus exists (must be marked) |
| **T6 authored** | model-written lingual assets (protocol 26) | vendored descriptions | the shipped text; never the default of a technical fact |
| **T7 external metadata** | third-party datasets and tool ecosystems | completion specs (carapace, Fig), tldr, NixOS options JSON, Homebrew API, AppStream, Debian Contents, NL corpora | only as `alternate`, `seed`, `example` |
| **T8 upstream corpus** | the upstream source of the same doc | kernel `Documentation/`, systemd/launchd man sources, `manpages-dev` repo | filling gaps in T1, cross-check |
| **T9 derived** | computed from claims | effective config value, consistency checks | nothing — a computation with a recipe |

Every claim carries: `source_record` (file:line+hash | URL+date | command+args+stdout hash |
model+prompt+seed), `licence` (the licence of that string), `retrieved_at`, `confidence`.

## 4. The claim

```
claim_id      content-addressed (subject, predicate, value hash, source_hash)
subject       id (§8)
predicate     ontology term (§4.1)
value         typed: text | enum | bool | number | path | list | ref | absent
qualifiers    unit, when (read_when), scope, language, page, family, actor, context
source        tier + record
method        verbatim | extracted | summarised | generated | observed | mapped | inferred
confidence    0–1 (or high/medium/low with basis)
status        active | superseded_by(claim) | conflict(group) | proposed
```

**Append-only.** A change is a new claim + status change on the old one; nothing is deleted.

### 4.1 Predicate ontology (initial; extensible)

`is_a` · `has_option` · `has_subcommand` · `has_operand` · `has_env` · `has_config` ·
`has_knob` · `has_doc` · `has_example` · `has_alias` · `has_default` · `has_value_domain` ·
`has_type` · `has_format` · `read_when` · `precedence` · `effects` · `requires` · `provides` ·
`consumes` · `sees_also` · `equivalent_to` · `resolves_to` · `deviates_from` · `shadowed_by` ·
`documents` · `belongs_to_level` · `describes_format` · `describes_knob` · `describes_syscall` ·
`has_description` · `has_summary` · `has_label` · `has_usage` · `has_outcome` · `has_example` ·
`shipped_by_package` · `installed_at` · `owned_by_package` · `pkg_desc` · `pkg_caveats` ·
`intent_example` · `seed_text`.

## 5. Authority: a predicate × tier matrix, not a global order

Precedence is per predicate (a global tier order would be wrong — the program's own docs beat an
external summary for `has_option`, but observation beats docs for "what is it set to now"):

| Predicate group | Authority order |
|---|---|
| declared facts (option exists, value domain, default, type) | T1 corpus > T8 upstream > T7 external > T5 curated |
| declared text (description, summary) | T6 authored (gated on T1 anchors) > T1 corpus extractive > T7 alternate |
| state (current value, presence) | T3 observed-state > T2 enumerator > T4 manifest |
| packaging | T4 manifest > T7 external |
| our constructs | T6 authored > repo source (docstring/code) |
| conflict | **all claims kept**; the view shows the highest-authority one and lists the rest as conflicts |

A claim never gets its tier changed; disagreement is expressed with `conflict(group)` and the
view's resolver.

## 6. Admission rules (what an external source may add)

1. **Anchored**: every claim needs a pointer that can be re-resolved (path+line+hash, URL+date,
   command+args, model+prompt) and a source licence; unlicensed or unretrievable text is stored as
   a pointer only (`ref` claim), never as content.
2. **Mapped, never merged**: an external record enters as claims on **existing** subject ids when
   the mapping is unambiguous (name+family; option label; env name; path; knob id). Ambiguity →
   `proposed` subject + `candidate_match` (never silent).
3. **Licence ledger**: per claim `licence`; redistribution of derived seed text allowed only when
   the licence permits; GFDL man text, CC-BY-SA tldr, MIT/Apache specs are flagged accordingly.
   The release manifest sums what text ships under which licence.
   **Licence gates shipping, never evaluation** (owner rule, 2026-12-25): every candidate — model,
   dataset or source — is measured whenever it may be the best, whatever its licence; the licence
   column is recorded and the shipping/bundling decision is taken afterwards and separately
   (user-side download at install is an accepted path for non-commercial-licensed assets, since
   the project is not commercialized).
4. **No silent overwrite**: an external claim that contradicts a corpus claim is a conflict, not
   a replacement.
5. **Provenance closure**: every materialised view field points at claim ids; every claim points
   at a source record.

## 7. Ingestion contract (per external source — one adapter, three steps)

```
source → adapter (fetch + normalise + snapshot hash + licence)
       → mapper   (records → candidate claims, entity resolution to subject ids)
       → validator(schema, anchor resolvable, licence, no invented subject)
       → ledger   (data/claims/<source_id>/<release>.jsonl, append-only)
       → views    (cards, graph, docs, lingual, state — rebuilt from the ledger)
```

A source is re-ingested by release (date+hash), idempotent on `claim_id`. Known adapter
families already identified by `2-R46` (to be instantiated after the research): completion
specs (carapace/Fig → option description/value domain), tldr/cheat (→ `has_example`,
`intent_example`), NixOS options JSON (→ system knob: type/default/description), Homebrew API
(→ package `pkg_desc`/`pkg_caveats`), AppStream (→ package descriptions), man mirrors / upstream
sources (→ T8 doc claims), Debian Contents / apt-file (→ `installed_at`, `owned_by_package`),
NL2Bash etc. (→ `intent_example`), strace/opensnoop/ShellCheck (→ T3/T5 observations of
`has_env`/`has_config` where T1 is silent).

## 8. Subject identity

```
program:<family>:<name>            executable / applet  (implementation class from D169)
program:<family>:<name>#<subcmd>   subcommand
option:<family>:<program>:<label>  option (label resolved via labels map)
env:<NAME>                         env var (global; family-scoped claims where documented)
config:<normalised-path>           config path/template
knob:<domain>:<key>                system knob (sysctl:*, defaults:<domain>:<key>, nix:<option>)
package:<manager>:<name>           package
doc:<family>:<section>:<name>      doc page (protocol 27)
intent:<class> · verb:<name> · err:<code> · edge:<type> · node:<type>   constructs
ctx:<host>|<session>|<task>        contexts
```

Aliases in an `alias_of` claim; equivalence across families is a claim
(`equivalent_to`), never an id merge.

## 9. Views (what the rest of the system reads)

- **card** = program claims with predicates of the card schema (`23`), rendered per family.
- **graph** = claims whose predicate is a relation (24), rendered as nodes/edges.
- **docs corpus** = doc claims (`27`).
- **lingual layer** = T6 authored claims (`26`).
- **state** = T3/T2 claims with `as_of` (`25`).
- **root query** = the ledger itself: anything, by subject/predicate/tier/source.

## 10. Migration of what exists

Existing outputs become ledger views without loss: `cards/build_cards.py` → claims (T1, method
extractive); `labels/short-label-map.json` → T5 claims; `docs/` parse → T1/doc; lingual store →
T6; state probe → T3. No data is discarded; the builders keep writing their views and the ledger
is the canonical record.

## 11. Open questions

- `proposed` subject lifecycle (when an unmapped external record becomes a real subject).
- Conflict resolution UI/query form: "show me the losing claims".
- Whether T7 text is stored verbatim (licence) or as a pointer with a local cache.
- Granularity of claim ids (content-addressed vs sequential with a source-local key).
- How the ledger's size scales (claim count ≈ 94k options × ~4 predicates × tiers).
