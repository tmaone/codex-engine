# 28 — Knowledge Root and Claim Protocol (draft v0.1)

Status: **draft v0.1 (round 22), amended 2-R82 (round 32)** — owner decisions Q104 (conflict view,
§12), Q105 (text storage, §13), conclusion §14; **amended 2-R83 (round 33)** — Q103 promotion
procedure §15 (draft for approval), Q106 claim ids §15.9, Q108 §15.10, Q110 §15.11;
owner-directed 2026-12-25 (the root structure for absorbing external content). Companion to
protocols `22`–`27`, `35` (seed universe). Highest-level document of the set: every other protocol
describes views of what this one defines.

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
resolution    current | fallback | complement      (group members only; §12, 2-R82)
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
`intent_example` · `seed_text` · `promotes_to` (proposed, §15.4 — a placeholder subject's
promotion claim; added 2-R83).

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
| conflict | **all claims kept**; the group has one `current` resolution (what the system delivers) and the rest as `fallback`/`complement`; default views show `current` only (§12) |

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

- `proposed` subject lifecycle (when an unmapped external record becomes a real subject) — **answered, §15 (Q103, 2-R83; procedure draft for approval)**.
- Conflict resolution UI/query form: "show me the losing claims" — **answered, §12 (Q104, 2-R82)**.
- Whether T7 text is stored verbatim (licence) or as a pointer with a local cache — **answered, §13 (Q105, 2-R82)**.
- Granularity of claim ids (content-addressed vs sequential with a source-local key) — **answered, §15.9 (Q106, 2-R83)**.
- How the ledger's size scales (claim count ≈ 94k options × ~4 predicates × tiers) — **open (Q107)**.

---

## 12. Amendment (2-R82) — the conflict view (Q104)

Owner decision, 2026-12-27: *the accepted claim is the current resolution — what the system
delivers now (valid, applicable). Conflicts are not lost: they are kept for completeness as
fallback. UI: ghosted in TUIs; not returned in REPL/agent answers unless explicitly asked (e.g.
"show all", "bring everything") — with a hint that conflicts/unsupported exist. The current
applicable resolution is assumed. Conflicts that complement functionality in another system or
family are considered for the system they represent.*

### 12.1 Resolution classes (normative vocabulary)

| Term | Meaning | Default view |
|---|---|---|
| **current** | the accepted claim of a group: valid, applicable, what the system delivers now | **shown** — assumed |
| **fallback** | another member of the group, kept for completeness; not delivered | **excluded** — ghosted, or shown on explicit request |
| **complement** | a claim that complements functionality in *another* system or family; considered in the view of the system it represents | shown in that system's view, not in this one |
| **unsupported** | claim present, not supported by the evidence on this host/family | excluded, hinted |
| **proposed** | candidate claim or subject, not admitted (Q103) | excluded, hinted |
| **superseded** | replaced by a newer claim (`superseded_by`) | excluded (history) |
| **unresolved** | a group whose members tie under the authority matrix (§5); no claim is `current` | shown, flagged as a conflict |

A conflict group is the set of claims on the same (subject, predicate, scope-qualifiers) with
status `conflict`. Each member carries `resolution ∈ {current, fallback, complement}` and
`conflict_group: <group id>` (content-addressed over the member claim ids); the group carries
`resolved_by: <claim id>` and `rule` (the authority row that decided). **The resolution is
assigned at migration/validation time, not at query time** — the query only reads it. The first
member in authority order is `current`; the rule is §5 (per-predicate tier matrix), never a global
tier order. A tie sets `unresolved`.

### 12.2 Classification rule for `complement`

A losing claim is a **complement**, not a fallback, when its evidence is the *other* system's own
source and its `family`/`system` qualifier differs from the current claim's: e.g. the macOS
`launchctl` behaviour of `capability:service-restart` beside the `systemctl` resolution. It is not
a loser — it is that system's answer and belongs to its view (`system:launchd`, `family:macos`).
Everything else that lost is `fallback`. `complement` claims are still excluded from the default
view of *this* system; the system's own view (the `--system` / family-qualified query) returns
them as current for that system.

### 12.3 Views

- **Default views exclude fallback, unsupported, proposed and superseded claims.** The current
  resolution is assumed and rendered alone; the claim's `resolution` field is not a user-facing
  warning in the answer text.
- **A non-singleton group leaves a hint, not content**: a REPL or agent answer that touched a
  group with hidden members carries a suffix line (`1 conflicting claim — say "show all" to see
  it`, or `unsupported on this host: 2`). `show all`, `bring everything`, `conflicts`,
  `--all` are the explicit asks.
- **Explicit forms**: `--conflicts` (the groups of a subject, each member with tier, resolution,
  rule); `--all` (current + fallback + complement + unsupported); `--resolution
  current|fallback|complement`; `--conflict-group <id>` (the full group); `--system <name>`
  (complement view). Query surface: `claims/cli.py query` gains these flags; the view is the same
  data, filtered.
- **TUIs** render fallback claims **ghosted** — present in place, dimmed and marked not-current,
  never the active value; a toggle (`a`) shows them. `complement` claims appear in the system
  column they belong to.
- **Agents** get the same rule through the query interface: the default answer is the current
  resolution, with the hint field; the tool result carries `hidden: {conflicts: n, unsupported:
  n}` so the agent can ask.

### 12.4 Consequences

- `status: conflict` stays the ledger's record of the group; `resolution` classifies the member.
  No claim is deleted or re-tiered; authority (§5) is unchanged.
- The default view is a *filter*, not a rewrite: `resolution` is stored per claim at migration and
  re-derived when a new claim joins the group (the group id and `resolved_by` change; the old
  claims are not rewritten in place).
- **Q104 closed** by this section.

---

## 13. Amendment (2-R82) — text storage (Q105)

Owner decision, 2026-12-27: *pointer + cache is the rule; verbatim only where the licence permits
and attribution travels; one source with no licence stated = pointer only* (reframed by the seed
universe — protocol 35 §9).

- Every text claim carries `text_mode: verbatim | pointer`, `licence`, `attribution`, `anchor`.
- **verbatim** only when the source's licence row permits redistribution (CC0, MIT, CC-BY-SA with
  attribution, our own T6/T5 text, facts); the attribution string travels with the text into any
  view, pack or rendering.
- **pointer** otherwise: `value: ref` with path + line + sha256 (+ URL, date) as §6.1; the local
  cache may hold the text after the user's own fetch (`data/sources/<sid>/…`), not redistributed.
- A source with no licence stated (**unixman**) is pointer-only: claims stay, text does not ship.
- The rule applies to every distribution surface, the seed pack included (protocol 35 §9): the
  licence ledger (`LICENCES.json`) and the attribution strings travel in the seed, and a pack
  fails verification if a verbatim text claim has no licence permitting it or an empty
  attribution.
- **Q105 closed** by this section; the seed-universe distribution is protocol `35`.

---

## 14. Conclusion (2-R82)

The root holds one subject, one claim, one source; authority is per predicate; a disagreement is
a group, and **the group has a current resolution that the system delivers, with the rest kept as
fallback and surfaced only on request**. That closes Q104 and Q105 (with protocol 35 for
distribution). Q103 (proposed-subject lifecycle), Q106 (claim-id granularity) and Q107 (scale)
remain open; Q103 and Q106 wait on the owner's explanation, Q107 on a partitioning study.

---

## 15. Amendment (2-R83) — the promotion procedure (Q103; approved 2026-12-27, first run 2-R86)

Owner decision, 2026-12-27 (Q103): *the proposed subjects are existent placeholders; promotion is
**never** automatic; the promotion rule is **applicability** — the claim applies to an existent
real subject — and converging the 59,435 proposed claims; an automatic path is acceptable only
where it does not burn tokens for every independent claim; semi-automated is allowed.* The owner
asked for a plan to agree on; this section is the draft, with the measured inventory of 2-R83
(`docs/2-research/data/Q103-promotion-inventory.json`). **The 2-R83 round wrote nothing**; the
owner approved this procedure and all batches on 2026-12-27 and the first run is 2-R86 (§15.12).

### 15.1 What the decision changes

- A `proposed` subject is an **existent placeholder**: it already holds its claims in the ledger
  and stays there until a promotion is approved. It is not a candidate for deletion, and the
  source's namespace (`program:tldr:…`, `program:debian:…`) is not a claim of identity.
- **No automatic promotion.** A name match opens a candidate; only *applicability* (evidence that
  the claim is about the same thing as the real subject) closes one, and only the owner's batch
  approval turns it into a promotion.
- **The 59,435 proposed claims are converged**: each one is resolved to one of four outcomes
  (§15.3 P3), so that none is left unexplained.
- **Token discipline**: the deterministic scored path costs 0 tokens per claim; a model is used,
  if at all, only on the ambiguous remainder, batched and under a declared token budget (§15.7).

### 15.2 Terms

| Term | Meaning |
|---|---|
| **real subject** | a subject that carries ≥ 1 non-proposed claim (20,324 program subjects in the 2-R83 count; 15,161 base programs) |
| **placeholder subject** | a subject that carries only `proposed` claims (12,705) |
| **in-place proposed claim** | a proposed claim whose subject is already real: a **pending field** (produce), not a promotion case (44,933 claims / 15,161 subjects) |
| **placeholder claim** | a proposed claim on a placeholder subject (14,502 claims) |
| **applicability** | evidence, from the claim's own content, that it describes the same thing as a real subject |
| **promotion** | re-anchoring a placeholder claim's content on the real subject it applies to, with lineage |

**Name resemblance is a candidate generator, never a decision.** Two of sixteen name-join
candidates in 2-R83 are evidence-thin and five are contradicted by the evidence (§15.6).

### 15.3 The procedure — five steps

**P1 — candidate generation (deterministic, 0 tokens).** Join a placeholder subject to real base
program subjects by normalised name: `exact` = lowercase; `separator` = lowercase with `[-_.]`
removed. Two family rules:

- **family-scoped placeholders** (cards, subcommands, labels, the Contents sources: the family is
  in the subject id and in the claim's `family` qualifier) join **within their own family only** —
  a claim qualified `family: debian` never applies to a `fedora` program, whatever the name;
- **family-agnostic namespaces** (`tldr`, `carapace`, `fig`, `cheat-sheets`, `nl2bash`,
  `navi-cheats`) **expand over every family**: one candidate pair per (proposed → target), because
  a tldr page describes the tool in each family that holds it;
- **subcommand-node placeholders** (`program:<fam>:<prog>#<node>`) resolve against the parent
  program's card node tree (`subcommands[]`, read-only), not against a name index.

**P2 — no-token applicability scoring.** Three evidence tests, all read from the ledger/stores:

| test | agree | contradict |
|---|---|---|
| **text** — content-token containment between the proposed claim's text and the real subject's card text (`has_summary` + `has_description` + `has_usage`) | ≥ 2 shared content tokens **and** containment ≥ 0.5 | both sides carry text and ≤ 1 shared token |
| **option/subcommand overlap** — the proposed claim's own flags/subcommands vs the real subject's option labels | ≥ max(2, 50 % of the smaller set) | 0 shared with ≥ 3 labels on the candidate |
| **package/owner** — an `owned_by_package` / package claim must name a package of the *same* family | same family | another family |

No test available ⇒ **thin** (not a silent pass).

**P3 — classification.**

| class | rule | outcome |
|---|---|---|
| **confident** | name candidate + at least one `agree` and none `contradict`; node present in the parent card tree | may be promoted — owner approves the batch |
| **ambiguous** | evidence thin, or several candidates not resolvable by family expansion, or node absent from the card tree | the only class eligible for LLM adjudication (§15.7) |
| **rejected** | evidence contradicts (the name matched, the claim is about something else) | closed as *not applicable*; the placeholder keeps the claim |
| **orphan** | no candidate in the applicable family | closed as *no real subject exists*; stays `proposed` in the source namespace |

**P4 — batch acceptance (one promotion claim per (proposed → target) pair).**

```
placeholder claim  ──promotes_to──▶  real subject id
   (kept; status superseded_by ⟶ re-anchored claim id; lineage promoted_to)
re-anchored claim  subject <real subject>, same predicate/value, tier unchanged (T7 for the
                   agnostic namespaces, T1 for the card/subcommand records), method: mapped,
                   qualifiers: promoted_from <placeholder>, candidate_match kept, licence kept
placeholder subject  tombstoned: resolution: superseded, never deleted (append-only, §4)
```

- A family-agnostic placeholder expands to one promotion claim per accepted family target; the
  re-anchored claims are distinct claims (different subjects → different content-addressed ids).
- The batch is a **claims migrator** with its own source (`promotion`, one release per batch),
  idempotent on `claim_id`; it writes the promotion claims, the supersession, and the tombstone,
  and runs `claims/validate.py` before commit.
- The migrator never invents a value: the value, licence, anchor and `source_record` are copied
  from the placeholder claim.

**P5 — review policy.**

1. **Never automatic.** The deterministic path produces a *proposal file* (the inventory JSON
   plus the pair list), not a write.
2. **The owner approves the batch** — the whole batch, or named classes, or a sample-and-hold of
   one class; an approval names the batch id in the migrator run.
3. **LLM adjudication is confined to the ambiguous class**: batched prompts (≤ 30 items per
   prompt, 700 in / 60 out tokens each ⇒ ≈ 35–40 tokens per item), a declared ceiling, recorded
   verdict + model + prompt id on the claim. A token budget of 100k covers ≈ 2,900 ambiguous
   items; 2-R83 needs 45 items (≈ 1.5k tokens, 2 batches).
4. **Rejected and orphan are decisions too** — they close the convergence for their claims,
   recorded as `resolution: proposed` + `promotion_state: no_real_subject|not_applicable` (a
   qualifier on the placeholder's promotion claim, not a status mutation of the claim itself).

### 15.4 Records (proposed names — mint at the fold)

- predicate **`promotes_to`** (added to §4.1 as proposed): on the placeholder subject; value
  `{target: <subject id>, evidence: {name_tier, text{shared,containment}, flags, node}, class,
  batch}`; `status: active` only after owner approval; `method: mapped`.
- qualifier **`promoted_from`** on the re-anchored claim; qualifier **`promotion_state`** on the
  placeholder's `promotes_to` claim for rejected/orphan closures.
- **tombstone**: the placeholder's claims get `status: superseded_by(<re-anchored id>)`; the
  placeholder subject's view `resolution: superseded` (§12.1). Subject row and claims stay.

### 15.5 What it never does

- Never promotes on a name alone; never promotes a family-scoped claim across families.
- Never promotes without evidence; never overwrites a real claim (a promoted claim that conflicts
  enters the conflict group of §12 with `resolution: fallback`).
- Never calls a model per claim; never calls a model outside the ambiguous class.
- Never deletes a placeholder subject or its claims.

### 15.6 The numbers (2-R83 inventory; deterministic; ledger untouched)

| Measure | Value |
|---|---:|
| proposed claims / subjects | **59,435 / 27,866** |
| — in-place (subject real; pending field, not promotion) | 44,933 claims / 15,161 subjects (75.6 %) |
| — placeholder claims (promotion universe) | 14,502 claims / 12,705 subjects (24.4 %) |
| candidate pairs from the deterministic join | **352** (17 name-join pairs over 16 subjects + 335 node pairs) |
| claims covered by candidate pairs | 368 |
| **confident** | 301 subjects / 301 claims (9 name-join + 292 node) |
| **ambiguous** | 45 subjects / 62 claims (2 name-join + 43 node) |
| **rejected** (evidence contradicts) | 5 subjects / 5 claims |
| **orphan** (no applicable real subject) | 12,354 subjects / 14,134 claims — of which 4,948 placeholders (Contents) have a same-name program in another family |
| LLM adjudication needed | 45 items → 2 batches ≈ 1.5k tokens (§15.7) |
| promotion-cleared by this procedure | 301 claims = **0.51 %** of the proposed set (2.08 % of the placeholders) |
| convergence | 100 % of the 59,435 get an outcome: 44,933 by produce (in-place), 301 promoted, 62 pending adjudication, 5 rejected, 14,134 orphan |

**Reading the numbers.** The name join is already exhausted by the mappers (`candidate_match` at
ingest): 12,354 of 12,705 placeholders have no real subject of that name in the applicable family,
and the agnostic namespaces' 7,422 placeholders are tools the snapshots do not hold (`docker`,
`node`, `php`, `sshpass`, …) — orphans, not errors. 4,230 of the 8,983 distinct orphan names do
exist as a doc or package subject: they are a **harvest queue**, not a promotion queue. The
convergence value is therefore (i) 44,933 pending-field claims being closed by the produce that
fills them, (ii) 301 re-anchored claims the T7 sources should have had, (iii) 5 rejections that
stop a wrong merge, and (iv) a decided orphan set nobody has to re-derive.

### 15.7 Batch discipline

- The deterministic join is one pass over the ledger (`docs/2-research/data/R83-q103-inventory.py`,
  ~3.5 min, CPU only, no network, no model).
- The ambiguous class is reviewed by a model only if the owner asks for it; otherwise the owner
  decides the 45 items directly (they are listed in the inventory JSON).
- A later re-run is cheap to repeat: the join is deterministic on the ledger's content-addressed
  claims, so a promotion batch is reproducible and diffable.

### 15.8 Q103 in one sentence

*A proposed subject is an existent placeholder; a claim moves to a real subject only when its
content applies to that subject — evidence, not name — and only in an owner-approved batch.*

### 15.9 Q106 — claim ids (decided, owner 2026-12-27)

- **Content-addressed ids stay** (§4: sha256 over subject, predicate, value hash, source hash).
- **A short display id is added**: base32 of a hash prefix (proposed: 8 characters / 40 bits),
  collision-checked against the ledger index; a collision lengthens the prefix for one of the two
  ids, it never edits an id. The display id is a view label: `claims/cli.py` shows it beside the
  content address; nothing keys on it.
- **Hashed intermediaries — documented option, no change now**: a deterministic intermediate key
  derived from the hash (e.g. bucket = leading bits of the sha256 → shard/segment), which enables
  local key batching and sharded ingest while remaining content-addressed (same claim → same key
  → same bucket). It is a storage/ingest technique, not an identity change; protocol 35's
  partitioning (§3) and the Q107 scale study (B-side) may adopt it. No requirement to build it.

### 15.10 Q108 — doc pages (decided, owner 2026-12-27)

Doc pages get an **evidence pack** and all it implies: a context plan for the doc-page kind, a
prompt variant, and a gate pass — written in protocol `26` §18 (2-R83). **Ablation + full run when
the GPU lease frees** (PLAN A14, queued behind A1). No ledger change.

### 15.11 Q110 — the distillation corpus (decided, owner 2026-12-27)

Accepted rows first; **style-failed rows (G-L1/G-L2) kept as a separate hard set**;
**invention-failed rows (G-L3/G-L5) excluded**. Recorded in protocol `26` §19; binds A6.

### 15.12 First run (2-R86, owner-approved batches)

- **Migrator** `claims/migrate_promotions.py`; source **`q103-promotions`**, release
  **`2026-12-27`** (`data/claims/q103-promotions/2026-12-27.jsonl`, 1,066 rows).
- **P103-1** confident (301 pairs / 301 claims) + **P103-2** ambiguous, adjudicated (43 of 45
  subjects promoted, 60 claims; the 2 tldr name-joins kept proposed) = **344 pairs / 361 claims
  promoted**.
- Records as §15.4: 344 `promotes_to` claims (T5, anchored on
  `docs/2-research/data/Q103-promotion-inventory.json` and `Q103-promotion-decisions.json`), 361
  re-anchored claims (tier unchanged: T1 ×352, T7 ×9), 361 tombstones (`status:
  superseded_by(<re-anchored id>)`, same claim_id, status-change row in the promotion ledger; the
  placeholder's own line stays). The re-anchored claim's record is the placeholder's anchor plus
  `promoted_from`/`promotion_batch` (its own content address; a node promotion has target ==
  placeholder subject).
- **Closures** (no claim written, §3.5 of 2-R83): rejected 5 + adjudicated keep-proposed 2
  (`not_applicable`), orphan 12,354 subjects / 14,134 claims (`no_real_subject`), in-place 44,933
  (`pending produce`). One outcome per proposed claim:
  `docs/2-research/data/Q103-promotion-outcomes.json`; report
  `docs/2-research/2-R86-q103-promotion-run.md`.
- Ledger after: 2,615,620 claims (active 2,551,727, conflict 4,458, proposed 59,074, superseded_by
  361), 347,069 subjects; `claims/validate.py` 0 errors; re-run adds 0. A future "real subject"
  count excludes `promotes_to` (a promoted placeholder carries its promotion record).
