# 34 — Capability Accounting Protocol (draft v0.1)

Status: **draft v0.1 (round 25; built instances rounds 27–29 — see §11, §12, §13; amended 2-R82 —
§14 outcome contract, Q109; amended 2-R85 — §15 L3 configured-state semantics (CR-001), §16
equivalence deltas (CR-006))**, owner-directed 2026-12-26. Companion to `25` (configuration
state), `28` (claims), `29` (routines), `30` (artifacts), `31` (capability normalization), `33`
(system-surface exhaustiveness). First built instance: the package-manager operation matrix
(`2-R73`, `CAPOP-managers.json`, 20 operations × 10 manager families = 200 cells).

Owner brief (2026-12-26): capability *design, specification, identification and accounting* for
**virtually everything across all landscapes** — programs, development, system, packages, and
the engine itself. A capability is not a by-product of a card or a man page: it is a record
with a verb, an object, preconditions, effects, a configuration surface, a level per
family×host, its equivalents, its evidence tier and its routine binding — queryable on its own.

---

## 1. What a capability record is

Protocol `31` defines the *satisfaction* question ("does this family have a function-equivalent
implementation?"). This protocol defines the *object*: the capability as the unit of account
for what a machine can be asked to do.

A capability is `<verb> × <object>` at the intent level, not the command level:

| field | meaning |
|---|---|
| `capability` | `capability:<verb>-<object>` (protocol 31 §2 form; kebab-case; `capability:install-package`, `capability:service-restart`, `capability:compile-source-file`) |
| `verb`, `object` | the two dimensions; the object is what the capability acts on (`package`, `all-packages`, `package-repository`, `service`, `knob`, `file-tree`, `source-file` …) |
| `domain` | the landscape the capability belongs to — `program \| development \| system \| packages \| engine` (§5) |
| `definition` | one sentence, intent-level ("remove packages no longer needed as dependencies") |
| `preconditions` | `present` (an implementation ships on this family), `privilege` (`root \| user \| root\|user`), `network` (bool), `config` (bool: needs configured sources/targets) — plus landscape-specific ones where they exist (e.g. systemd unit exists, kernel module loaded) |
| `effects` | `{state[], artifacts[]}`: what changes in machine state and which artifacts (protocol 30) are produced/consumed |
| `configuration surface` | `{keys[], files[], env[]}` — the knobs (protocol 25 declared plane) that govern the capability: config keys, files, env vars with which operations they apply to |
| `level` | `L0..L3` per family × host (§3) |
| `equivalents` | per family: `full \| partial` + `delta` (protocol 31 §2 `equivalent_to`), and `no_equivalent` where nothing implements it |
| `evidence tier` | the strongest tier that confirms the capability's existence on that family: T1 (man/help/card/completions), T2 (enumerator/observed state), T5 (curated), T7 (external spec) — and the weakest link is named, not averaged |
| `routine binding` | which routines (protocol 29) implement the capability and by which steps (§8) |
| `member ops` | for one family the concrete command form(s): tool, subcommand / flag / config edit, key options, non-interactive and dry-run flags, exit semantics (§4) |

A capability record is *not* a card field: the card says what a program documents about itself;
the capability says what a machine can be asked to do and how it is reached on each family.

### 1.1 Subjects and identity

- Subject: `capability:<verb>-<object>` — the protocol 31 form is kept verbatim
  (`capability:search-package`, `capability:service-restart`, `capability:refresh-package-index`).
- One capability exists across landscapes only when it is genuinely the same intent across
  families; a program-specific nicety is a capability of the program domain with a narrow scope,
  not a new global capability. Capability ids are global, never per family.
- Family/host facts are claims on the same subject with qualifiers (`manager`, `family`, `host`),
  never new subjects (protocol 28 §8: no id encodes the family for `capability:`).
- Collision rule with the protocol 31 curated 89: an id may not be defined twice with different
  meaning; the curated set stays authoritative for its 89 ids; this protocol's ids are additive.

---

## 2. Predicates (claims on protocol 28)

Every field of §1 is a claim on the capability subject. Predicates registered in this protocol
(`claimlib.PREDICATES`, origin `p34`), besides the existing `equivalent_to`, `no_equivalent`,
`requires`, `has_label`, `has_description`, `has_effect`:

| predicate | value | meaning |
|---|---|---|
| `provides_op` | `{manager, tool, form, status, kind, confirm, hosts}` | this family implements the capability (`status: present \| partial \| absent`); the cell record |
| `via_subcommand` | `{manager, tool, token, kind, form}` | the evidence token and how the implementation is reached (`subcommand \| flag \| config \| file`) |
| `uses_option` | `{manager, form, label, role, form_source}` | a key option of the implementation; `role: key \| non_interactive \| dry_run` |
| `configured_by` | `{manager, keys[], files[], env[]}` | the declared configuration surface governing the capability on that family |
| `acts_on` | object (`package`, `package-cache`, `service`, …) | the object dimension |
| `requires_privilege` | `root \| user \| root\|user` | the privilege the mutating form needs |
| `has_effect` | `{state[], artifacts[], basis}` | state changes and artifacts |
| `level_of` | `{manager, host, level, status, confirm}` | the L0–L3 level on a family×host |
| `equivalent_to` | `{from, to, equivalence: full\|partial, delta}` | cross-family equivalence of implementations (per capability) |
| `no_equivalent` | `{manager, reason, scope}` | negative: this family has no implementation |
| `requires` | `{present, privilege, network, config}` | preconditions of the capability on that family |

Queries this buys (examples): "which families implement capability:rollback-package-transaction
and how" ; "at which level is capability:clean-package-cache on arch"; "which capabilities are
L0 on every family"; "which managers need root for capability:remove-package"; "which
capabilities have a declared knob but no observed configuration anywhere"; "which capabilities
have no routine".

---

## 3. The level mechanism (L0–L3, tied to protocol 25 state)

> **Amended 2-R85 (§15):** the L3 row below ("an observed configuration record exists for that
> surface") is replaced by R-L3 — a protocol 25 **deviation** from the default record (§15.1); the
> presence of the vendor's default instance is L2, not L3.

The level is the honest answer to "how far up the configuration stack does this capability go on
this family×host". It is **monotone** and **evidence-backed**: each step requires the plane below.

| level | name | rule | protocol 25 tie |
|---|---|---|---|
| **L0** | absent | no implementation of the capability in the family (negative record `no_equivalent`, reason) | — |
| **L1** | unlocked | an implementation is present as-shipped and works with its defaults (a confirmed command form exists) | declared plane, vendor defaults only (L0 built-in layer) |
| **L2** | configurable | the family exposes a documented configuration surface that applies to this capability (≥1 knob / env var / config file applicable to the op) | declared plane: the card/doc knobs (`configured_by` non-empty) |
| **L3** | configured | on this host an observed configuration record exists for that surface (a config file of the family's surface present in the host snapshot, or a knob set) | observed plane: `data/packages/<snap>/config.json` / state store |

Rules:

1. **L0** is a claim with a reason (`no_equivalent`); a capability that is absent is recorded, not
   omitted (§7).
2. **L1** needs a *confirmed* implementation. An unconfirmed candidate (§4.2) is residue and
   forces the level back to L1-at-most for the purpose of the census.
3. **L2** is about *applicability*: a knob that does not govern the capability does not lift it.
   The `applies_to` mapping (knob → ops) is curated (T5) and listed per manager.
4. **L3** is per host, not per family: a family's level is the level on its reference host, and
   `level_of` claims are emitted per host so a different host can differ.
5. The level is **not** a quality judgement: L1 is not worse than L3; it says how much of the
   capability's behaviour can be expressed/pinned by configuration.
6. Levels do not replace protocol 25's L0–L7 layers; they summarise "declared ⇄ observed" for one
   capability. A capability's `configured_by.keys` map onto protocol 25 layers (L1 system
   defaults … L4 user, L5 session) and a deviation found there is the L3 evidence.

Example (`2-R73` matrix, pkg managers):

| capability | apt (ubuntu) | rpm (fedora) | apk (alpine) | brew (macos) |
|---|---|---|---|---|
| `capability:install-package` | L3 — `apt-get install`, 8 knobs (`APT::Install-Recommends` …), 10 files, 26 observed `/etc/apt` entries | L2 — `rpm -i <file.rpm>` (partial: no deps), 3 knobs, no `/etc/rpm` on the host | L3 — `apk add`, `/etc/apk/world` + `repositories` observed | L3 — `brew install`, 5 `HOMEBREW_*` knobs, 31 observed `/opt/homebrew/etc` entries |
| `capability:rollback-package-transaction` | L3 — `apt history-undo` | L2 — `rpm -U --oldpackage` (partial: downgrade only) | L0 (emerge is L0 as well; brew L0) | L0 |
| `capability:search-package` | L3 — `apt-cache search` | L2 — partial (installed DB only) | L3 | L3 |

---

## 4. Derivation method per landscape

The method is the same everywhere: **evidence → candidates → confirmation → cell → level**.
Curated knowledge never enters as a fact: it enters as a *candidate* that the captured evidence
must confirm (§4.2).

### 4.1 Capability domains and what the evidence is

| landscape | capability domain | object kinds | derivation evidence (what we hold) |
|---|---|---|---|
| **programs** (baseline 8 VM + macOS) | one program verb×object from the synopsis and option clusters (`capability:hash-file`, `capability:search-text-regex`, `capability:list-directory`) | file, dir, text, process, stream, device | man NAME/synopsis (`<name> - <what>`), options as verbs (`-r/--recursive`), T7 completion specs' subcommand descriptions, help captures |
| **development** | toolchain verbs: compile, link, test, lint, format, debug, package, vcs ops (`capability:compile-source-file`, `capability:run-tests`, `capability:commit-changes`) | source file, object, binary, test, repo, branch, commit, diff | dev landscape cards + docs (`docs-development`), dev programs (compilers, build tools, git …) |
| **system** (protocol 33, 51 classes) | service actions (start/stop/restart/reload/enable/disable/status/logs), knob ops (get/set/persist), identity, storage, network, firewall, scheduling, logging, time, boot (`capability:service-restart`, `capability:knob-get`, `capability:schedule-job`) | unit/service, knob, user, group, route, rule, timer, job, boot-entry | `SYSTEM-catalogue.json` (classes → enumerators), unit types/actions (`systemctl` verbs, `launchctl` subcommands, `rc-service`), knob taxonomies (sysctl, defaults domains), the surface probe captures |
| **packages** (built: `2-R73`) | the ~20-operation matrix (`capability:install-package` … `capability:export-import-package-set`) | package, all-packages, repository, index, cache, transaction, package-set | manager `--help` command lists, man synopsis, card option forms (sub-command help captures where present), T7 completion specs, docs FILES/ENVIRONMENT, observed config entries |
| **engine** (this repo's own verbs) | graph/engine ops: query, resolve, route, explain, trace, diff (`capability:query-graph`, `capability:resolve-intent`, `capability:explain-claim`, `capability:trace-chain`, `capability:diff-snapshots`) | node, edge, claim, chain, snapshot, host | `claims/cli.py` verbs, `claims/claimlib.py` predicates, protocol 24 graph query catalogue, the resolver rules (31 §7) |

### 4.2 Derivation procedure (per landscape)

1. **Extract candidates** — per implementation, the candidate capability list from the structured
   evidence that names verbs for that landscape (§4.3). Each candidate carries: tool, form,
   token, kind (`subcommand | flag | config | file | usage`), key options, non-interactive and
   dry-run candidates, privilege, status (present/partial/absent), note.
2. **Confirm the token** against the captured evidence, in this order: help command list
   (`token   description`), bare command list / usage line, option forms (card → docs → help
   parse → sub-command help parse), docs synopsis, sub-command capture node, docs FILES /
   observed config (config/file kinds), docs prose (only when the candidate is a documented
   prose-only verb, flagged weaker). A token that only appears in prose does not confirm a
   subcommand.
3. **Resolve options**: each key-option, non-interactive and dry-run candidate is resolved to the
   exact form the card/doc/help actually hold; unresolved candidates are kept as residue with the
   candidate string (never dropped silently).
4. **Attach the configuration surface**: docs FILES/ENVIRONMENT and "Configuration Item: …"
   phrases (apt), curated knob→op applicability, observed config entries per host.
5. **Compute the level** (§3) per family×host.
6. **Equivalence**: per capability one canonical implementation (first family that is *present*
   and *confirmed*); every other family gets `equivalent_to` with `full` (present, confirmed) or
   `partial` (partial / unconfirmed) and the delta from its note; absent families get
   `no_equivalent`.
7. **Emit** the matrix JSON (one file per landscape instance) + claims (§2). The matrix JSON is
   the store; the claims are the query surface.

### 4.3 Sources per landscape (deterministic, no model)

- **programs**: `data/docs/<family>/<sec>/<name>.json` synopsis (`name - summary`) + option
  table; `data/cards/<snap>/<name>/card.json` options/positionals/outcome; T7 completion specs
  (`data/sources/carapace`, `data/sources/fig`) subcommand descriptions; `subcommands.jsonl`
  captures (the `tool sub --help` text).
- **development**: same stores under `data/docs-development`, `data/cards-development`,
  `data/development/<snap>/subcommands`.
- **system**: `SYSTEM-catalogue.json` classes + `SYSTEM-enumerators.json` + unit-type/action
  vocabularies from the unit files and the service manager's own help (`systemctl --help`,
  `launchctl help`, `rc-service`), knob taxonomies from protocol 25 §3.1.
- **packages**: manager `--help` command lists (`data/packages/<snap>/raw/managers/help/`),
  man synopsis (`data/docs/<family>/8/<tool>.json`), card option forms, sub-command help
  captures (`data/programs/<snap>/subcommands/`), the observed config entries.
- **engine**: the repo's own CLIs and the protocol catalogues (24 §query catalogue, 28 predicates,
  31 §7 resolver rule).

---

## 5. The exhaustiveness census (protocol 33 standard, applied to capabilities)

A capability landscape is only claimed when the census closes. Per landscape:

1. **Universe** — the enumerable candidate universe and where it comes from: programs
   (`programs.jsonl` per snapshot, `man -k` index), development (dev programs + toolchain
   verbs), system (51 classes × enumerators), packages (10 manager families × 20 operations), engine
   (CLI verbs × protocol catalogues).
2. **Designed** — the capability ids chosen (the verb×object set of the landscape).
3. **Covered** — cells with a confirmed implementation (`status present|partial`, confirm ≠
   unconfirmed), split by manager/family and by field.
4. **Residue** — everything else, enumerated: unconfirmed candidates, unresolved option
   candidates, absent cells (as negatives), cells whose fields are empty.
5. **Negatives** — every `absent` cell / `no_equivalent` with its reason ("the tool has no such
   verb" vs "not captured").
6. **Level census** — per capability the count of families at L0/L1/L2/L3, and per family the
   distribution (so "L0 on every family" is a query, not a guess).
7. **Field completeness** — cells × fields filled (evidence, configuration, preconditions,
   effects, privilege, interactive flags …).

Numbers must be produced by code from the store (the builder prints them; the report quotes
them). A landscape whose census is not closed is reported as *designed* with its residue, never
as done.

---

## 6. The landscapes and what is built

| landscape | status (2-R73) | next |
|---|---|---|
| packages | **built**: 20 ops × 10 manager families = 200 cells, 1,532 claims | extend to the 61 manager tools individually (helpers as first-class rows) |
| system | **built (2-R75)**: service action matrix 10 actions × 3 init families = 30 cells; knob operation matrix 4 ops × 7 knob families = 28 cells; 8 correspondence domains, 30 candidate capabilities | design the 20 partial domain candidates (§11) |
| programs | **built (2-R75)**: 53 verb × object classes (26 reuse-89, 27 new), 5,094 member program@family records, 1,792 programs, residue 382 pairs | second pass on the top residue pairs; fix the 4,381 contaminated synopses |
| development | **built (2-R78)**: 39 toolchain classes (2 reuse-programs, 4 reuse-89, 33 new), 806 member tool@family cells, 124 inventory tools | second pass on the language frames (Rust, Go, Node are absent from the dev frames) and the lint/format gaps |
| engine | **built (2-R78)**: 10 verbs (9 planned + `append-claim`), 5 implemented / 4 partial / 1 planned, level per runtime profile (slim / standard / max, spec-tier-design) | build `route-task` and the intent → routine resolver |

---

## 7. Sub-command cards (protocol 23 amendment, proposed — not built)

A program capability reached through a subcommand (`git commit`, `dnf5 history undo`) is not
visible in the card: `options[]` only holds the top-level options. Protocol 23 gains an additive
field `subcommands[]` (protocol 23 §2.16, text proposed in 2-R73, built in 2-R74):
`{name, short, options[]}`, derived from the sub-command help captures, with the same
provenance record. The builder needs: the captured `tool sub --help` text (we hold 3,356 program
nodes + 4,587 development nodes), a per-node option/token parser, and the address of the node in
the completion specs. `2-R74` builds it (≥3,000 captured subcommand cards: git 1,426 nodes,
dnf5 68 …).

---

## 8. Routine binding (protocol 29)

> **Amended 2-R85 (§15/§16):** the binding record's contract (`capbinding/1` — argv template,
> params, preconditions, verify, undo) is fixed in `29` §10; the equivalence field's derivation
> (categories, delta text) in §16 below.

A capability is what a user can ask for; a routine is a chain that delivers it. Binding:

- `capability:<id> has_routine routine:<rid>` (protocol 29 §6 `implements(function_id)` is the
  same edge at the function level; the capability is the intent-level name).
- Every routine step names the capability it exercises, so a routine is *accounted*: the
  capability's members (one per family) say which program/subcommand a step binds to.
- A capability with no routine is reported (`capability_without_routine`); a routine whose
  capability is L0 on the host is not runnable there (resolver rule, 31 §7).
- Equivalence at the capability level (full/partial + delta) is what lets one routine serve
  every family: the steps are `uses: <primary program> | fallback`, the family binding table is
  the routine's per-host resolution (29 §9).

The packages instance gives the first bindings: `capability:install-package` → a
`install_package` routine step `apt-get install -y {pkg}` / `dnf5 install -y {pkg}` /
`pacman -S --noconfirm {pkg}` … one step, ten bindings.

---

## 9. Limits and open items

- `exit_semantics` is curated (T5) **and parsed (T1)** — amended 2-R82 §14: the docs store gains
  the `EXIT STATUS` section (protocol 27 §9), both sources are kept, the parsed one is current
  where it exists; the outcome contract (§14.2) adds the intermediate states. Measured today: 1 of
  24 manager pages mentions exit status, in prose — so curated carries the field.
- Config **values** are not part of the capability record (protocol 25 observed plane owns them);
  the record holds the *surface* (keys/files/env) and the L3 fact.
- The matrix is per manager **family** (10): helper tools (apt, apt-cache, apt-mark, dpkg,
  nix-store, makepkg, equery …) appear as the tool of the cell, but the 61 manager tools are not
  yet 61 rows.
- Unconfirmed candidates (8 of 200) and unresolved option candidates (8) are residue (§5).
- Level L2/L3 for a capability depends on a curated knob→op applicability table; that mapping is
  T5 and named per manager in the store.
- The engine census levels are design-level readings of the runtime tier composition (§26.8,
  Annex I.6), not measured runtime facts — the engine runtime is not built; the development
  census is lexical-first on a curated toolchain inventory and the dev frames hold no Rust / Go /
  Node toolchain (§12).

---

## 10. Files

- this protocol; `docs/2-research/2-R73-capability-accounting.md` (report) + JSON;
- `probes/capabilities/capop_matrix_src.py` (T5 candidate matrix), `probes/capabilities/capop_managers.py`
  (builder → `docs/2-research/data/program-surface/CAPOP-managers.json`),
  `claims/migrate_capop.py` (claims, `--reset`, `--check`);
- predicate registration in `claims/claimlib.py` (origin `p34`).

---

## 11. Built instances after round 27 (2-R75: programs + system)

Round 27 builds the census for two more landscapes with the §4 method; the record shapes above
are unchanged (no new predicates, no subject-grammar change).

- **programs** — `CAPCENSUS-programs.json` (schema `capcensus-programs/1`): universe = 29,767
  phrases from the ledger (`has_subcommand` nodes 8,381, `has_summary` synopses 26,463; the
  program surface `has_option`/`has_env`/`has_config` for the levels). Candidate = verb × object
  read by a curated lexicon (35 verbs, 29 objects, `capcensus_src.py`); class table = 53 classes
  (26 keep a CAP-89 id, 27 new, 5 merge notes), 89 pairs owned. 16,881 candidates, **10,135
  mapped (60.0 %)**, 5,094 member program@family records over 1,792 programs, 9 families, levels
  L1 4,020 / L2 1,074 / L0 19 cells (`no_equivalent`), L3 not evaluated. Residue 6,746
  occurrences / 382 pairs. Claims: 8,231 in source `capability-census/2026-12-27` (T5).
- **system** — `CAPCENSUS-system.json` (schema `capcensus-system/1`): service action matrix 10
  actions × {systemd, launchd, openrc} = 30 cells (tokens confirmed in the captured man pages;
  22 present / 3 partial / 4 absent / 1 unconfirmed); knob operation matrix get/set/persist/
  enumerate × {sysctl, defaults, proc-sys, modprobe-param, kconfig, nix-option, sysctl.d} = 28
  cells (25 / 1 / 2; levels L2 23, L1 3, L0 2); 8 domains from SYSTEM-correspondence (23 classes,
  30 candidate capabilities: 9 designed, 20 partial, 1 unknown) with family counterparts,
  enumerators and per-group levels. Claims: 283.
- **development / engine** — plan only: `CAPCENSUS-plan-2R75.json` (16 dev verbs, 9 engine verbs),
  no claims.
- Files: `probes/capabilities/capcensus_{src,programs,system,plan}.py`,
  `claims/migrate_capcensus.py` (source `capability-census`, release `2026-12-27`),
  `docs/2-research/2-R75-capability-census.md`, `CAPCENSUS-report-2R75.json`.

---

## 12. Built instances after round 28 (2-R78: development + engine)

Round 28 completes the census over the five landscapes. Record shapes unchanged (no new
predicates, no subject-grammar change); the engine landscape is the first whose evidence is the
repository itself (probed CLIs, spec sections) rather than a card store.

- **development** — `CAPCENSUS-dev.json` (schema `capcensus-dev/1`): universe = the curated dev
  **toolchain inventory** (124 tools, roles, `DEV_TOOLS`; 639 tool@family records, 227 program
  names with cross-toolchain aliases), their 1,831 sub-command nodes (951 with a short) and the
  dev option records (81 option-action candidates); phrases read 1,590; candidates 2,067
  (619 inventory + 1,080 lexical + 287 sub-command tokens + 81 options). **39 classes** (2
  reuse-programs, 4 reuse-89, 33 new; 151 pairs; 41 verbs / 27 objects), **806 member tool@family
  cells** over 122 tools and 9 families; **lexical candidates mapped 543/1,080 (50.3 %)**; residue
  537 occurrences / 89 pairs; L0 48 cells in 13 classes; levels **L1 599 / L2 207 / L0 48 /
  L3 0**. Four pair collisions with the programs table recorded
  (`cross_census_pair_collisions`). Claims: 1,848.
- **engine** — `CAPCENSUS-engine.json` (schema `capcensus-engine/1`): **10 verbs** = the 9 planned
  (`query-graph`, `resolve-intent`, `route-task`, `explain-claim`, `trace-chain`,
  `diff-snapshots`, `assemble-card`, `validate-ledger`, `stats-ledger`) + `append-claim`
  (`claims/cli.py add`, not in the plan). Probed: `claims/cli.py` verbs `add|query|stats|validate`,
  `probes/graph/query.py` 11 forms. Status **implemented 5 / partial 4 / planned 1**; fields
  10/10 preconditions, effects, configuration surface, evidence; profile levels **slim 9 L1 +
  1 L0, standard 10 L1, max 10 L1** (`spec-tier-design`; §26.8, Annex I.6). Claims: 120.
- **summary** — `CAPCENSUS-report-2R78.json` `summary[]`: packages 20 ops / 200 cells (129-49-22,
  8 unconfirmed); programs 53 classes / 5,095 cells (60.0 % candidates); system 44 (10 actions +
  4 knob ops + 30 domain candidates) / 58 cells (87.9 %); development 39 / 806 (50.3 %);
  engine 10 (90.0 %); 13,249 capability claims on 219 subjects.
- Files: `probes/capabilities/capcensus_dev_src.py`, `capcensus_dev.py`, `capcensus_engine.py`;
  `claims/migrate_capcensus2.py` (source `capability-census`, release `2026-12-27b`);
  `docs/2-research/2-R78-capability-census-dev-engine.md`.

---

## 13. Runtime query (2-R79)

Round 29 makes the capability layer queryable at the runtime, deterministically (no model):
`probes/runtime/capability.py` (`resolve`, `intent`, `how`, `levels`, `list`, `eval`) indexes the
five built landscapes plus the curated 89 in memory (37 ms): **195 records**, 7,361 member
records, 25 id aliases. `resolve` answers an id (`capability:<verb>-<object>`, aliases listed), a
`verb × object` pair, or free text (verb-synonym table 85 verbs, object-noun table 44 objects,
idf-weighted definition overlap, 832 cue phrases over 157 capabilities, program index 2,041 names,
threshold 1.7 → abstain). `how <capability> [--family F]` returns the concrete invocation template
from the op matrices (`apt-get install --yes <pkg>`, `systemctl restart <unit>`, `sysctl -w
<name>=<value>`, `rc-update add <svc> default` …) with key options, non-interactive / dry-run
flags, privilege, status and level, else the capability's canonical member (`grep`, `tar`, `find`,
`cc`, `make`) with sub-command token and card options (v1.2 `subcommands[]`), else the engine
`implemented_in`. `levels` prints the level per family + census + basis; `list --landscape`
prints a landscape.

Eval (76 cases: 22 NL, 25 program-shaped, 25 held-out paraphrases, 4 abstain controls):
hit@1 **87.5 %** / hit@3 **90.3 %** / abstain **6.9 %**; authored NL 22/22, program 25/25,
paraphrase 64.0 % hit@1 (20 % abstain), controls 4/4; `how` 86/91 = 94.5 %; latency median
1.5–2.0 ms. Residue: `change-mode`, `compare-text`, `disk-free-space`, `memory-usage`,
`mount-list`, `regex-search-text`, `service-reload`, `socket-list`, `tail-lines`. Gaps exposed:
`print-file` has no `cat` member (top `df`), the curated 89 is an 8-family baseline (no alpine),
curated `sha256sum` vs macOS `shasum`, duplicate ids across layers (`socket-list` /
`net-socket-list`, `disk-free-space`), system candidates without forms.
Files: `probes/runtime/{capability.py,capability_cases.py,capability_eval.py}`,
`docs/2-research/data/program-surface/RUNTIME-capability-{results.jsonl,summary.json}`,
`docs/2-research/2-R79-runtime-capability-query.md`.

**Round 30 (2-R80) — gap fixes and a paraphrase lexicon.** The nine residue capabilities and the
store gaps §13 named are fixed in the query layer (the census stores are untouched; every edit is a
labelled overlay with its evidence):

- **dedupe** — `net-socket-list → socket-list`, `extended-attrs → file-xattr` (26 aliases); the
  records that exist in two layers (`socket-list`, `disk-free-space`, `block-device-list`,
  `current-user`, `date-time`, `env-vars`) carry a `dedupe` note and are one record. 194 records.
- **verb × object overlay** — 63 curated-only and system-candidate records had no verb/object
  pair; each is named with an existing canonical verb and object (umbrellas `service-control`,
  `kernel-parameter` stay unlabelled: they cover several ops).
- **member overlay** — `print-file` gets the cat family (`cat/tac/more/less/head/tail`, canonical
  `cat`) where the family snapshot ships the program (53 members); macOS curated `hash-sha256`
  member corrected `sha256sum → shasum` (partial, `-a 256`); the curated 89 get an **alpine**
  column derived from curated member names ∩ alpine snapshot names (59 capabilities, 23 without).
- **system candidate forms** — each candidate's class is joined to the protocol 33 enumerator
  census (`SYSTEM-enumerators.json`): forms per family, ranked enumerable/non-root/class tool/
  single command/catalogue order; a family without an enumerator is marked `unknown` (26
  candidate records, all with forms).
- **paraphrase lexicon** — `probes/runtime/capability_lexicon.py` builds
  `capability_lexicon.json` deterministically from the T7 `intent_example` claims (152,056 pairs:
  nl2bash 102,495, tldr 24,071, unixman 14,709, cheat-sheets 8,743, navi-cheats 2,038): the
  command's program/subcommand selects the capability (program index, subcommand token, curated
  bridge canonical, else NL-document overlap), the NL phrasing is kept when ≥ 2 of its content
  tokens name the capability, deduped and capped at 40 per capability → 153 capabilities, 2,121
  phrasings. The query scores the lexicon as a second idf-weighted (cosine) document per
  capability beside the definition.

Eval (same 76 cases): hit@1 **91.7 %** / hit@3 **95.8 %** / abstain **4.2 %** (was 87.5 / 90.3 /
6.9); paraphrase **76.0 %** hit@1 / **88.0 %** hit@3 / **12.0 %** abstain (was 64 / 72 / 20);
authored NL 22/22, program 25/25, controls 4/4; `how` 90/91 = 98.9 %; e2e 98.1 %. Overlays alone
(lexicon off) give 90.3 / 94.4 and paraphrase 72.0 / 84.0. Residue: `change-mode`, `compare-text`,
`memory-usage`, `regex-search-text`, `socket-list`, `tail-lines`. Report:
`docs/2-research/2-R80-capability-lexicon.md`.

---

## 14. Amendment (2-R82) — the outcome contract: exit status + intermediate states (Q109)

Owner decision, 2026-12-27: *exit-status semantics are **both** curated and parsed from the docs —
they are part of the package-operation outcome contract. Exit status alone is insufficient: the
intermediate states must be captured (provenance: what actually happened — package installed or
not, repo state, partial failure) so the end of the operation is adequately captured and defined.*

§9 left `exit_semantics` curated only (T5), because the docs store captured no EXIT STATUS
section. This section replaces that limit with a two-source field and adds the outcome record.

### 14.1 Exit semantics — two sources, one field

The member-op cell carries `exit_semantics`:

```
exit_semantics: {
  curated: {codes: [{code, meaning}], basis},                      T5, cell note (200/200 cells today)
  parsed:  {codes: [{code, meaning}], doc: "doc:<family>:8:<tool>", section: "EXIT STATUS",
            span: [line, line], method: "extracted"}               T1, the manager's own man page
}
```

- **Both are kept.** The docs store gains an `exit_status[]` section per command page (protocol
  27 §9): the `EXIT STATUS` block, span-anchored, parsed to `{code, meaning}` rows.
- **Which is current** follows the authority matrix (28 §5: declared facts T1 > T5): `parsed`
  where it exists and parses; `curated` elsewhere. A disagreement is a conflict group (28 §12) —
  both kept, the current resolution delivered, the other a fallback.
- **Today's state**: measured 1 of 24 manager pages states exit status, in prose; parsed is
  therefore sparse and curated carries the field. The contract holds either way; the docs parse
  is a protocol 27 task, not a blocking one.
- Exit codes are also referenced from unit texts of kind `card.outcome` / `error_class` (26 §3)
  through `semantics_ref` — one semantics claim, many views.

### 14.2 The operation outcome record (`opoutcome/1`)

An outcome is an **observation of an operation on a host**, not a documentation field. One record
per execution or dry-run of a capability:

```
{ "outcome_id": "content-addressed over (capability, family, host, rendered, started_at, exit, intermediates)",
  "capability": "capability:install-package", "family": "ubuntu", "host": "ctx:host:<id>",
  "intent": "install curl", "rendered": "apt-get install -y curl",
  "actor": "runtime | user | agent", "started_at": "…", "ended_at": "…",
  "exit": {"code": 100, "meaning": "…", "semantics_ref": "<claim id>"},
  "intermediates": [
    {"step": 1, "phase": "preflight",   "probe": "command -v apt-get",            "exit": 0,
     "state": {"present": true, "privilege": "root", "network": true}},
    {"step": 2, "phase": "precondition","probe": "fuser /var/lib/dpkg/lock-frontend", "exit": 1,
     "state": {"lock": false}},
    {"step": 3, "phase": "mutate",      "cmd":   "apt-get install -y curl",        "exit": 100,
     "state": {"stderr_tail": "…", "repo_state": "index",
               "packages": {"curl": "not-installed"}}},
    {"step": 4, "phase": "postcheck",   "probe": "dpkg-query -W curl",              "exit": 1,
     "state": {"installed": false}}
  ],
  "final_state": {"installed": false, "package_state": "not-installed",
                  "repo_state": "unchanged", "disk_delta": null,
                  "partial": true, "partial_detail": "2 of 5 packages installed; …"},
  "verdict": "partial | applied | no-op | failed | unknown",
  "provenance": {"captured_by": "<probe/script>", "method": "observed", "tier": "T3",
                 "host_snapshot": "<id>", "state_claims": ["claim:…"], "duration_ms": 1840} }
```

**Phases** (fixed order; each carries its own exit and observed state — the "intermediate states"
the owner asked for): `preflight` (is the implementation present, reachable, privilege, network) →
`precondition` (locks, config, disk, targets present) → `mutate` (one or more commands, each
recorded) → `postcheck` (an independent observation of the effect) → `verdict`.

**Verdict vocabulary**: `applied` (postcheck observed the target state), `no-op` (already in the
state), `partial` (some effects observed; `partial_detail` enumerates what and what not), `failed`
(no effect), `unknown` (could not observe the effect — never reported as success).

### 14.3 Contract and predicates

- A capability carries an `outcome_contract` claim: the phases it defines, **the probe for each
  phase** (e.g. `install-package`: preflight `command -v <mgr>`; precondition lock files and repo
  index; postcheck `dpkg-query -W <pkg>` / `rpm -q` / `pacman -Q` / `apk info -e` / `brew list`;
  repo state: index mtime, lock files, list cache), the probes' expected values, and the exit
  semantics (§14.1).
- New predicates (origin `p34`, claimlib): `outcome_contract` (capability → the contract record);
  `exit_semantics` (capability, qualifiers `manager`, `source`: one claim per source);
  `op_outcome` (capability, qualifiers `family`, `host`: the record above).
- **A routine step declares `outcome: <capability outcome contract>`** (protocol 29 §8 step): the
  runtime records an `op_outcome` for every executed step, and **the effect is claimed only when
  the postcheck observes it** — never inferred from exit 0. A `partial` verdict is a result, not
  an error: the intermediate states say what happened; no rollback is claimed unless a rollback
  capability's own outcome says so.

### 14.4 Where the records come from

1. **Curated** exit semantics and contracts: the 200-cell matrix (2-R73) is the T5 source.
2. **Parsed** exit status: protocol 27 §9 (`EXIT STATUS` section of each manager/helper page).
3. **Observed** outcomes: the observed-behaviour pass (plan A9) runs the operation in a VM —
   `--dry-run` and the non-interactive forms where declared, one mutating run on a disposable VM
   snapshot — and writes `opoutcome/1` records for a seeded probe set (install, remove, refresh
   index, lock-contention, a deliberately failing install: a missing package, a stale index, a
   held lock, a read-only FS — the four partial-failure cases).
4. **Runtime**: every execution by a user or agent through the engine appends an `op_outcome`
   (host-scoped, T3).

### 14.5 What this changes elsewhere

- **32/33**: the VM capture and the observed-behaviour pass record a before/after state pair and
  the intermediate probes for the seeded operations; the snapshot is disposable and the record
  names it.
- **29**: a routine step's outcome is the contract of §14.2 (a step without a contract is
  `outcome: unverified` and reports "effect not checked").
- **28**: exit-semantics disagreements are ordinary conflict groups (§12); text storage unchanged.
- **Limits**: intermediate capture is per declared contract — a capability with no probe set has
  `outcome_contract: pending` and may report only its exit and verdict `unknown`; the `no-op` vs
  `applied` distinction needs the postcheck probe (no probe → `unknown`, not `applied`).
- **Q109 closed** by this section (§14.1–§14.4); open: the probe-set coverage (which capabilities
  get a contract first) and the A9 VM run.

<!-- 2-R85 amendment -->

---

## 15. Amendment (2-R85) — L3 configured-state semantics (CR-001)

§3 defined L3 as "on this host an observed configuration record exists for that surface (a config
file of the family's surface present in the host snapshot, or a knob set)". The built packages
matrix took *any* observed entry under the manager's config prefix as L3 (200 cells: L3 127 / L2 25
/ L1 26 / L0 22, `2-R73`), and the system, programs and development censuses recorded "L3 0, not
evaluated". Both readings are wrong in the same way: a vendor-shipped default file is present on
every host of the family, so **presence cannot tell the configured from the shipped**. This section
replaces the L3 rule; §3's L0–L2 rules, the §3 rules 1–6 and the monotonicity stand.

### 15.1 The level model, restated

| level | name | rule (measured, never asserted above what was measured) |
|---|---|---|
| **L0** | absent | no implementation of the capability on the family — a `no_equivalent` claim with its reason; recorded, never omitted |
| **L1** | unlocked | an implementation is present and confirmed (`status: present\|partial`, `confirm ≠ unconfirmed`) and works with its defaults; no applicable declared surface, or the candidate is unconfirmed (L1-at-most) |
| **L2** | configurable | ≥ 1 documented, **applicable** declared knob / env var / config file governs the capability (`configured_by` non-empty) — the *inventory*. The default (vendor) instance of that surface being present on the host is consistent with L2, **not** L3 |
| **L3** | configured | on this host an observed record shows the capability's surface in a **non-default** state: a protocol 25 **deviation** (added / changed / removed / shadowed / blocked / drift) whose knob is in the capability's applicable surface |

**L3 rule (R-L3).** L3 holds for `(capability c, family f, host h)` iff there is a protocol 25
deviation record `D` on host `h` such that `D.knob` is in `c.configured_by` (keys ∪ files ∪ env,
with the curated knob→op applicability of `2-R73`) for `f`, and `D.deviates_from` resolves to a
default record. A surface instance equal to its default is L2. The earlier rule "entries > 0 →
L3" is **withdrawn**.

### 15.2 What "default" is, per domain (the default record)

"Configured" is only meaningful against a recorded default. The default record is taken from the
strongest source that exists for the domain, in this order:

| # | default record | tier | what it is |
|---|---|---|---|
| D-a | **package manifest** | T4 | the file the package ships: owner + recorded hash (`dpkg -S`/`--verify`, `rpm -qf`/`-V`, `pacman -Qo`/`-Qkk`, `apk info -W`, brew receipt) — the vendor instance |
| D-b | **vendor declaration** | T2 | the family's own record of what the default is: systemd `PRESET` column, launchd shipped plist + override db, NixOS module default (`nixos-option`) |
| D-c | **documented default** | T1 | the man page / help / card default value of a knob |
| D-d | **fresh-image baseline** | T3 | the value in the frame the host was built from, where D-a..D-c are silent — weakest, named as such |

| domain | the knob (surface) | default record | deviation (`L3`) observed when | evidence source (held today) |
|---|---|---|---|---|
| **packages** | manager config keys, config files, env; repo sources; pins | D-a: file shipped by its package; the distro's repo list | a file under the manager conf prefix that no package owns (`added`); an owned file whose hash ≠ the manifest (`changed`); an effective key value ≠ documented/vendor default (`apt-config dump`, `dnf config-manager --dump`, `brew config`); a repo source not in the vendor list; a pin/preferences entry | T3 `data/packages/<snap>/config.json` (path, sha256), `repo.json`; **T4 ownership/verify capture not yet held** |
| **system — services** | enablement, mask, drop-ins/overrides | D-b: systemd `PRESET`; launchd shipped plist + disable overrides db; OpenRC: the script's declared defaults (not held) | state ∈ {enabled, disabled} ≠ preset; a unit file at the admin layer (`/etc/systemd/system/…`) not shipped; masked unit; launchd plist in `/Library/Launch{Dae,Agent}s` or `~/Library/LaunchAgents`; an override record; a third-party daemon | `data/system/<snap>/enum/systemctl-list-unit-files.txt` (STATE vs PRESET), `services.jsonl`, `enum/launchctl-print-disabled-system.txt`, `units/`, `etc/` |
| **system — knobs** | persistent knob files and domains: `/etc/sysctl.conf`, `sysctl.d/*.conf`, `modprobe.d/*.conf`, `defaults` domains, nvram, pmset | D-a/D-c/D-b: vendor file value, documented default, NixOS module default | an admin/user-layer file not shipped by a package; a key whose value ≠ documented default; a `defaults` key present in a user/admin domain override | `knobs/sysctl-a.txt`, `knobs/pmset-g.txt`, `enum/defaults-domains.txt`, `etc/` walk; kernel-build `.config` for kconfig |
| **programs** | the card's `config_files[]` globs and `env_vars[]` | D-a/D-c: vendor file (`/etc/<prog>.conf`) or documented default | an L4 user file present (`~/.config/<prog>/…`, `~/.<prog>rc` — the vendor ships none, so presence is `added`); an unowned `/etc` file; a value ≠ documented default read by a T2 enumerator (`git config --list --show-origin`, `ssh -G`, `npm config list`); an env var set at L5 | T3 walk of the card globs; T2 enumerators; `$HOME` state (L4 is live, not in frames) |
| **development** | per-toolchain config (`git`, `npm`, `cargo`, `go env`, `pip`) | D-a/D-c, same as programs | same as programs | same; frames lack Rust/Go/Node → not measured there |
| **engine** | the engine's own config keys (model slots, retrieval thresholds, paths) | shipped defaults | a key set in the user's engine config | engine config file — the runtime is not built → `not_measured` |

### 15.3 Per-family exceptions

- **macOS `defaults`** — no file layout: binary plists behind cfprefsd → the **T2 enumerator only**
  (`defaults read`, `defaults export`/`plutil -p`); the default record is D-c (documented) or the
  vendor plist; a key present in an override domain is the deviation. `/System` writes are gated by
  SIP → a refused change is the `blocked` class, not a deviation.
- **sysctl is three knob families, not one** (protocol 34 §6 / `CAPCENSUS-system`):
  `sysctl -w` is a runtime write, `sysctl.d` is the persistent layer, `/proc/sys` is the direct
  write. A value differs at runtime without any persistent file (boot default, module load) → not
  L3; the durable record is the file. `knob-persist` is its own capability.
- **launchd vs systemd vs OpenRC enablement** — systemd has the `PRESET` column (the vendor
  declaration, D-b), so `state ≠ preset` is mechanical; launchd has no preset record — its default
  is the shipped plist plus the disable-overrides database (an override record or an admin plist is
  the deviation); OpenRC has neither → enablement L3 is **`not_measurable`** on gentoo/alpine until
  a baseline (the init script's declared runlevels) is captured.
- **NixOS is declarative** — every unit and file is a generation of the declaration, so "default" is
  the **module default** (D-b, `nixos-option`), not a vendor file; L3 = an option set to a
  non-default value in the declarative source. An imperative change that a rebuild erases is
  `drift`. The systemd preset column is `-` on nixos and is not used.
- **kconfig** is a build-time surface: L3 only on a kernel-build host (a `.config` ≠ defconfig); on
  an ordinary host it is `not_measurable`.
- **frames are default-by-construction** — the 9 reference snapshots are fresh installs (plus the
  harness's own guest agent), so a frame answers L0–L2 and shows only the harness's own deviations
  (measured: `lima-guestagent.service` enabled-vs-preset-disabled on fedora and opensuse). **L3 is a
  property of a real host state snapshot**, not of the family frame.

### 15.4 The measurement pass (per host, no VM, no model)

1. Take a host state snapshot (protocol 25 §6): T2 enumerator reads + T3 walk of the capability
   surfaces + T4 ownership/verify where the domain has a package manager.
2. Build the **deviation set** for the host: for every observed knob in a capability surface, diff
   Observed against its default record (§15.2 and protocol 25 §8) → `{added, changed, removed,
   shadowed, blocked, drift}` with `deviates_from`.
3. For each capability with a configured surface: `L3` iff `deviation set ∩ applicable surface ≠ ∅`;
   else `L2` if the surface exists (measured, no deviation), else `L1`/`L0` per §3.
4. Emit `level_of` per `(capability, family, host)` (§15.5). The pass is read-only and cheap; it is
   **not run host-by-host in this round** (`A` work, the L3 re-evaluation item).

### 15.5 Recording — `level_of` and the L3 status

`level_of` (origin `p34`) gains three fields; existing consumers read `level`, `status`, `confirm`
unchanged:

```
level_of: {manager, host, level, status, confirm,
           rule: "L3-deviation",                     # or "v0.1-presence" for the legacy cells (below)
           l3: "observed | none | not_measured | not_measurable",
           basis: {kind: "preset|manifest|doc-default|module-default|fresh-image",
                   ref: "data/system/<snap>/enum/systemctl-list-unit-files.txt",
                   snapshot: "<snap>", as_of: "<date>"},
           deviations: {n: 3, added: 1, changed: 2, sample: ["…"]}}   # only when l3 = observed
```

- **`level` is the highest level *measured***. `l3: not_measured` with `level: L2` means "the
  surface exists, the configured test has not been run" — never read as "not configured".
- `l3: none` = tested against a baseline, no deviation → `level: L2`.
- `l3: not_measurable` = the family has no baseline concept for this surface (§15.3).
- `level_of` stays **per host** (§3 rule 4). The family-level number in a census is the level on the
  reference host named in `basis.snapshot`; the census carries `l3_coverage = hosts with a state
  snapshot / hosts`.
- **Legacy cells are labelled, not rewritten in place**: the 127 L3 cells of `CAPOP-managers.json`
  were computed by the presence rule. They stay in the store with `rule: "v0.1-presence"` and a
  `level_note`; under R-L3 they are **L2 with `l3: not_measured`** until the T4 ownership capture
  and the re-evaluation run. No new cell may be written at L3 without `l3: observed`, `basis` and
  `deviations`.

### 15.6 Measured today (evidence for the rule, not the evaluation)

Run on the committed snapshots (`docs/2-research/data/program-surface/CAPDEF-2R85.json`):

| family | unit files | state ≠ preset | what it is |
|---|---|---|---|
| ubuntu-26.04 | 448 | **30** (disabled vs preset enabled) | cloud-image defaults: `ssh.service`, `nftables.service`, `chrony-wait.service` … |
| debian-13 | 286 | 21 | `rsync.service`, `nftables.service` … |
| fedora-45 | 499 | 11 (8 + 3) | `lima-guestagent.service` enabled vs preset disabled (harness); `systemd-resolved-*` sockets |
| opensuse-tw | 347 | 11 | `cloud-init*` services, `lima-guestagent.service`, NetworkManager |
| arch | 455 | 53 (38 + 15) | — |
| nixos-26.11 | 235 | 0 (preset `-` everywhere) | declarative: presets do not apply |

macOS: 923 launchd services; vendor plists 425 (`/System/Library/LaunchDaemons`) + 479
(`LaunchAgents`), **19 admin/third-party plists** (`/Library/LaunchDaemons` 8, `/Library/LaunchAgents`
4, `/Users` 7) and **9 override records** in the disable database (Apple 6: 3 disabled, 3 enabled;
third-party 3: `com.openssh.sshd`, two vendor daemons) → L3 candidates for enablement, while the
vendor 904 are the default instance (L2). Packages observed config entries (ubuntu 26, debian 22,
fedora 11, opensuse 12, arch 12, nixos 2, gentoo 17, alpine 5, macos 46) are surface instances —
L2 evidence, not L3; T4 is absent so packages L3 is `not_measured` today.

### 15.7 Open

The L3 pass on a host (the macOS host's own state + one configured VM per family), the T4
ownership/verify capture (`dpkg --verify`, `rpm -V`, `pacman -Qkk`, brew receipts), the OpenRC
enablement baseline, and the re-evaluation of the 127 legacy L3 cells. None blocks a consumer:
`l3` is explicit, and `level` never overstates.

---

## 16. Amendment (2-R85) — equivalence deltas (`equivalent_to`, CR-006)

`SYSTEM-correspondence.json` holds **51 Linux↔macOS pairs** at the *class* level (7 full / 34
partial / 10 unknown; curated T5 over corpus T1 evidence, protocol 33 §5), each with a `delta`
prose. The capability layer needs the same statement per **capability × family pair** —
`equivalent_to` (§2) — and the two are not the same thing: a class can correspond 1:1 while one
capability in it is partial on one side (launchd has no single restart verb). This section fixes
the derivation rule, the delta vocabulary, the storage, and the derived marking of the 51 pairs.

### 16.1 The derivation rule (R-EQ)

Inputs: the pair's class record (status, delta, evidence) + the capability's implementations on
both sides (matrix cells, census members, curated 89) + the capability's design state (`designed |
partial | unknown`).

1. **No implementation on one side** (L0/no_equivalent, or the class is "Linux-only" / "no
   counterpart") → `no_equivalent` on that family; the pair is `unknown` or `partial` at class level.
2. **`full`** iff (a) the class status is `full`, (b) every capability the pair names resolves to a
   record with a confirmed implementation on **both** sides in at least one layer (curated,
   matrix, census — a candidate-only or `partial`-design capability does not count), and (c) no
   `EQD-2`–`EQD-5` category applies to a named capability.
3. **`partial`** otherwise, when both sides have some implementation: `equivalence: partial`, the
   categories of §16.2, and the delta text (§16.4).
4. **`unknown`** stays `unknown` — `EQD-6` (evidence gap) or `EQD-5` (missing) — and is **never**
   promoted without a probe; `no claim of equivalence` is a result.
5. **Delta text** = the class delta (kept verbatim, keyed by class id) **+** the capability's own
   cell deltas: `status: partial`, `note`, unresolved options, a missing `non_interactive` or
   `dry_run`, the option-level differences already in the cards. Class prose is annotated, not
   rewritten.

### 16.2 Delta categories (vocabulary; ids proposed, minted at the fold)

| id | category | what it names | example |
|---|---|---|---|
| **EQD-1** | flag-name | same function, different option spelling / value syntax | `-y` / `--assumeyes` / `--noconfirm`; `--simulate` / `--dry-run` / `--assumeno`; `pfctl -e` |
| **EQD-2** | command-structure | the invocation is composed differently (arity, subcommand, a chain) | `launchctl unload … && load -w …` for a restart; `rc-update add <svc> default`; `sysctl -w k=v` vs `defaults write d k v` |
| **EQD-3** | semantics | the operation means something different, or its effect scope differs | unified log vs per-service journal; systemd timers vs launchd `StartCalendarInterval`; whole-file substitution vs drop-in merge |
| **EQD-4** | object-model | the object is modelled differently: namespace, storage, types | OID tree vs preference domain; targets vs runlevels vs domains; NSS files vs OpenDirectory; pf ruleset file vs nft tables |
| **EQD-5** | missing-capability | one side has no implementation of (part of) it | launchd has no `reload`/`mask` verb; Linux has no TCC consent, no MDM, no `defaults` domain model |
| **EQD-6** | evidence-gap | equivalence cannot be asserted: candidate-only, unconfirmed, probe cannot close | policy.mac, registry.declarative, policy.posture |

### 16.3 Worked examples

**systemctl / launchctl / rc-service** (`init.services`, class full → capability partial):
`systemctl restart ssh` → `launchctl unload <plist> && launchctl load -w <plist>` (EQD-2; launchd
has no single restart verb, status partial) → `rc-service sshd restart` (present). Enable:
`systemctl enable` / `launchctl enable` (override db) / `rc-update add sshd default` (EQD-2, EQD-4).
`reload` and `mask` are **absent** on launchd (EQD-5); `logs` is unified log, not per-service
(EQD-3). `systemctl` has 11 unit types against launchd's plist keys (EQD-4).

**sysctl vs defaults** (`kernel.knobs`, partial; `macos.defaults`, unknown → EQD-5): `sysctl -w
net.ipv4.ip_forward=1` vs `defaults write com.apple.dock autohide -bool true` — different structure
(EQD-2: `k=v` vs domain key value with typed flags), different object model (EQD-4: a flat kernel
OID tree vs preference domains), different persistence (EQD-3: `sysctl.d` file vs the plist write
being the record). The namespaces do not map (no `/proc/sys` on macOS; `hw.`/`machdep.` macOS-only).

**ip vs ifconfig** (network; partial): `ip link set eth0 up` / `ip addr add …` vs `ifconfig eth0
up` / `ifconfig eth0 inet …` — different verb structure (EQD-2: object-then-action vs iface-then-
action), ifconfig does link+address only (EQD-5 for routes: `ip route` vs `route -n`/netstat), the
address is a prefix on an interface in Linux and an alias in BSD (EQD-4). `ip` has no macOS
counterpart; macOS `ifconfig` remains the present implementation.

**nft vs pf** (`policy.firewall`, partial): `nft add rule inet filter input tcp dport 22 accept`
mutates one rule in a table in the kernel; `pf` loads a whole ruleset file (`pfctl -f /etc/pf.conf`,
then `pfctl -e`) — structure (EQD-2) and object model (EQD-4: tables/chains vs ruleset file +
anchors); the grammars are not translatable — **capability only, never option-level** (EQD-3).

### 16.4 Storage — the claim and the record

`equivalent_to` value, per `(capability, family-from → family-to)` or per `(program@family →
program@family)`:

```
equivalent_to: {from, to, equivalence: "full|partial", categories: ["EQD-2","EQD-5"],
                delta: "…", class: "<SYSTEM-correspondence class id>", pair_id: "<class@linux~macos>",
                basis: {class_status: "full|partial|unknown", layer: "curated|matrix|census",
                        design: "designed|partial|unknown", cells: ["apt:install", …]},
                evidence: [...]}
```

- The capability record's `equivalents` field (per family) is the same value: `{equivalence,
  categories, delta, class}`, one canonical implementation per capability (§4.2 step 6).
- `no_equivalent` is the L0 case and carries `{manager|family, reason, scope, class}`.
- Delta ids are **proposed** here (`EQD-n`) and minted at the fold; the store uses the names until
  then, as `2-R82` did for `D`/`Q` ids.
- No per-family subject ids (§1.1); no cross-family majority: the categories are curated (T5) over
  the class delta and the cells, each with its evidence ref.

### 16.5 The 51 pairs, marked

| level | full | partial | unknown |
|---|---|---|---|
| class correspondence (as written) | 7 | 34 | 10 |
| **derived at capability level (R-EQ)** | **3** | **38** | **10** |

The four demotions (class `full`, capability `partial`) and why:

| pair | why partial at capability level | categories |
|---|---|---|
| `init.services` | launchd `restart` partial (unload+load), `reload` and `mask` absent, `logs` partial; `systemd` `reload` partial | EQD-2, EQD-3, EQD-5 |
| `storage.mounts` | `mount-list` is candidate-partial (design partial) on every family; `disk-free-space` confirmed on both | EQD-4, EQD-6 |
| `identity.authn` | `auth-config` is candidate-partial only; no confirmed both-side implementation | EQD-5, EQD-6 |
| `scheduling.jobs` | `schedule-list` is candidate-partial only | EQD-3, EQD-4, EQD-6 |

Surviving `full` pairs: `identity.accounts` (`current-user` designed + `list-users` census, both
sides), `network.listeners` (`socket-list` curated both sides), `runtime.processes`
(`list-processes` census + curated). All other 38 partials carry the category set per pair in
`CAPDEF-2R85.json` (`equivalence[].categories`); of the 10 unknown, 7 lead with EQD-5 (no
counterpart: kernel.interfaces, devices.udev, policy.mac, policy.consent, registry.declarative,
macos.defaults, macos.mdm) and 3 with a semantic or evidence gap (image.generations,
cloud.provisioning, policy.posture; EQD-6 first on the last) — the per-pair list is the JSON.

### 16.6 What this does not do

Option-level equivalence stays in the cards (the capability states the function; the option delta
rides on the cell). No equivalence is promoted by majority or by name. `unknown` pairs are only
revisited by a probe (§5), which is `A` work.
