# 29 — Routine Protocol (draft v0.1)

Status: **draft v0.1 (round 22)**, owner-directed 2026-12-25; amended 2-R85 (§10 the capability
binding record, CR-002). Core concept of the system; the implementation is planned, not built. Companion to the language (§8 of the spec), protocol `23`
(cards/options/operations), `24` (graph), `26` (lingual vendoring), `28` (claims), `30`
(artifacts).

## 1. What a routine is

A **routine** is a named, typed, self-contained **chain macro**: parameters in, a chain of carded
operations out, a declared result in two forms — **attributes** (typed data) and a **subgraph
fragment** — plus a **grounded statement** (a natural-language report whose sentences cite the
attributes they come from).

A routine is to a chain what a function is to statements. Its `function` is what the user asks
for; its `steps` are how we answer today; its `outputs` are the contract any implementation must
meet.

```
routine: disk-usage
  function: directory_usage            # the intent-level role (ontology term)
  parameters: [path (default "."), depth (int, default 3), top (int, default 3)]
  steps:
    - measure_total     uses: dua (preferred) | du (fallback)        args: -b {path}
        -> bind: total_bytes, total_files
    - measure_top       uses: du                        args: -h -d {depth} {path}
        -> bind: items[] (path, bytes, share)
    - classify_heavy    uses: find                      args: -type f -size +{threshold} {heavy.path}
        -> bind: heavy_files[]
  outputs:
    attributes:  total_bytes, total_files, items[{path, bytes, share}], heavyweights[{path, bytes, share, files}]
    subgraph:    dir --contains--> item (size_bytes, share) ; item --heavy_child_of--> heavyweights
    statement:   "60% of the {total_bytes} in {path} is {heavyweights}."   # template, grounded fill
  preconditions: path exists; programs available per host (du always; dua optional)
  failure_modes: path missing, permission denied, no items
  author: ours | user | agent        version, evidence, confidence
```

The routine is **callable like any intent**: an utterance ("what is taking space here", "how many
files in Downloads") resolves to the `directory_usage` function; if a matching routine exists
(ours, user's or an agent's in context) the routine runs, else the resolver falls back to the
program surface directly.

## 2. Three authors, one contract

| Author | Where it lives | Standing |
|---|---|---|
| **ours** | distributed library (`routines/` in the repo), versioned, vendored linguistics | defaults; the conveniences almost everyone uses |
| **user** | user configuration (file) | may **override** ours or add new; may change steps/bindings freely |
| **agent** | a context (session/task ledger, per protocol 25 contexts) | scoped to the task; recorded; promotable by the user to persistent |

Override rules: precedence agent-context > user > ours; an override **must keep the contract**
(`function` id and `outputs` schema) — a user may replace `dua` with `du`, reorder steps, change
defaults, add attributes, but cannot silently change what `directory_usage` returns. A contract
change is a *new* routine under a new function id. Every routine names its author, version and
the provenance of every step (the option record it compiled from).

## 3. Steps are card-grounded

Each step references a **carded operation** (`program`, `operation`, `args` bound to the card's
options and value kinds). The compiler reads the card for availability (`preconditions`),
argument grammar, permission needs (`requires`), artifacts (protocol 30) and read-when semantics.
If a step names a program absent on the host, the binding fallback is tried in order
(`dua | du`); if none exists the routine fails with the card's own `unavailable` error, never a
silent substitution (D170).

## 4. Outputs: attributes + subgraph + statement

Every routine returns three things, all derived from the same run:

- **attributes** — typed data (numbers, lists, records), the machine answer;
- **subgraph fragment** — nodes/edges merged into the program graph (e.g. `dir → item`,
  `item.size_bytes`, `heavyweight`), so the result is queryable like everything else;
- **statement** — 1–N sentences generated from a template whose slots are attributes only
  (grounded by construction; the lingual asset of the template is vendored/gated per protocol
  26), so the linguistic output can never claim what the run did not measure.

An output schema is part of the contract (`attributes`), schema-checked on every run.

## 5. Lifecycle and change

`draft → active → deprecated/superseded`. A run records `invocation_id` (context, actor, host,
parameters, resolved implementations per step, outputs hash, duration). A routine that fails its
own preconditions reports which; a routine whose binding resolved differently from its default
(missing `dua`, say) reports the substituted implementation in the statement's evidence block.
User routines are tested against the contract at load (schema + card binding check).

## 6. Graph and claims (on 28)

Node `routine` (id, function, version, author) holds claims: `implements(function_id)`,
`uses_program`, `uses_operation`, `returns_schema`, `overrides(routine)`, `has_statement_template`
(lingual), `has_description` (lingual). Edge `invoked_in` (execution → routine),
`computed_subgraph` (invocation → graph fragment). `function:<id>` is a first-class construct
subject (protocol 28 §2), so "which routines implement directory_usage", "who overrode ours",
"which routine is unexecuted on this host" are queries.

## 7. The built-in library (intent-level, not a claim of completeness)

Routine `function`s are defined by what people actually ask; the first library is authored from
the most frequent CLI intents (disk usage, large files, recent files, find by attribute, port
occupancy, process tree, service status, DNS/connectivity check, path lookup (`which`/`type`),
environment inspection, hash/verify, archive extract, copy/move with verification, repo status).
Each ships with its statement templates vendored per protocol 26. This library is a **repo
artifact** (`routines/*.json`), versioned with the spec, and the user's overrides live outside it.

## 8. Evaluation (when implemented)

Per routine: selection accuracy (utterance → function), argument binding, contract validity of
outputs, statement grounding (every numeral traced to an attribute), success/fallback rate per
host family, and the override path exercised (a user routine replacing one step). The
`directory_usage` example is the reference routine for the test suite.

## 9. Open questions

- Whether a routine may embed an LLM step (for classification within a chain) — allowed only as
  a gated, logged step with its own contract.
- Multi-host routines (same function across families with different bindings) — yes by design;
  the per-host binding table is part of the routine.
- Routine versioning/deprecation policy for the distributed library.

<!-- 2-R85 amendment -->

---

## 10. Amendment (2-R85) — the capability binding record (CR-002, `capability.py how`)

§9 asked whether a routine may carry several bindings per family; this section fixes the
machine-readable record that `capability.py how <capability> [--family F]` prints and that the
resolver reads: **what it takes to build and run one capability on one family**. A routine (in the
sense of §1) is composed of such steps; the binding is the step's lowest level, and it is defined
here so that `how` can answer today, before any routine exists.

### 10.1 The record (`capbinding/1`)

One record per `(capability, family)`; the family is one of the nine frame families or `engine`
(a suite or package name such as *coreutils* is an implementation detail, never a binding key —
the implementation is named by `tool`).

```
binding_id   capability:install-package@ubuntu
capability   capability:install-package
family       ubuntu                    # family id | "*" (family-agnostic, engine only)
level        L1                        # the level the binding needs on the host: L1 default; L2/L3 when the op needs a configured surface
argv         ["apt-get", "install", "--yes", "{pkg}"]      # typed argv template; placeholders braced
template     "apt-get install --yes <pkg>"                 # printable one-line form (what how prints)
params       [{name: pkg, type: package-name, required: true, source: user, default: null,
               validate: "pkgname grammar"}]
env          {DEBIAN_FRONTEND: noninteractive}             # env prefix required for unattended use
privilege    {needs: root, via: sudo-n}                    # root | user | root|user; elevation form
non_interactive {form: "--yes", applies: argument, sufficient: true}      # or null + blocks_unattended
dry_run      {form: "--simulate", applies: argument, supported: true}     # or {supported: false}
prompt       false                                         # a prompt exists? {when, text, answer} or false
preconditions [{kind: present, probe: "command -v apt-get", expect: 0},
               {kind: network, probe: "…", expect: 0},
               {kind: config,  probe: "test -r /etc/apt/sources.list", expect: 0},
               {kind: not_installed, probe: "dpkg-query -W -f='${Status}' {pkg}", expect: "not installed"}]
effects      {state: [...], artifacts: [...]}              # from the cell's has_effect
verify       {phase: postcheck, probe: "dpkg-query -W -f='${Status}' {pkg}",
              expect: "install ok installed", maps: [{observed: expect, verdict: applied},
                                                       {observed: "already", verdict: no-op}]}
undo         {capability: capability:remove-package, argv: ["apt-get", "remove", "--yes", "{pkg}"],
              when: "installed by this run"}               # or {undo: none, reason}
exit         {codes_ref: "<exit_semantics claim>", verdict_rule: "postcheck wins"}   # 34 §14
evidence     {cell: apt:install, tier: T5, sources: ["…/CAPOP-managers.json#apt:install"], claims: [...]}
```

**Required per (capability, family)**: `capability`, `family`, `level`, `argv` + `params`,
`privilege`, `non_interactive`, `dry_run`, `prompt`, `preconditions`, `effects`, `verify`,
`undo`, `evidence`. **Absent information is `null` with a reason** (`dry_run: {supported: false,
reason: "no dry-run in the captured help"}`) — never `false` by omission, never a guessed flag.

| field | rule |
|---|---|
| `argv` / `params` | argv is a **vector**; every variable slot is `{name}`, never a shell string. The types: `package-name`, `unit-name`, `service-name`, `knob-name`, `knob-value` (`int\|bool\|string\|enum`), `domain`, `key`, `path`, `file`, `pattern` (regex or glob, dialect named), `repo-url`, `id`, `name`. A placeholder's type decides its validation and what the planner may fill it with (`source: user \| intent \| inventory \| default`). |
| `privilege` | `needs` from `requires_privilege`; `via` is the elevation form the family uses (`sudo -n`, `doas`, `pkexec`), `none` when user-level. The runtime never prompts for a password in an unattended context — privilege unmet is `unavailable`, an ordinary filter (§10.3). |
| `non_interactive` | the exact form that suppresses the prompt (`--yes`, `--assumeyes`, `--noconfirm`, `DEBIAN_FRONTEND=noninteractive`); `sufficient: true` only when the tool then never asks. `null` + `blocks_unattended: true` when no such flag exists. |
| `dry_run` | the exact dry-run form and what it guarantees (plan printed, no mutation); `supported: false` where none exists. A `dry_run` is a first-class precondition of an `A9` validation run, not a runtime dependency. |
| `prompt` | whether the tool asks for confirmation at all, with the text and the answering token; a binding with a prompt and no `non_interactive` cannot run unattended (`interactive_required`). |
| `preconditions` | the **preflight / precondition** phases of `opoutcome/1` (34 §14.2): each a probe + expected value, kinds `present`, `privilege`, `network`, `config`, plus landscape-specific ones (`unit-exists`, `knob-exists`, `not-installed`, `lock-free`, `repo-configured`). |
| `effects` | expected state change and artifacts (protocol 30) — what the postcheck should find. |
| `verify` | the **postcheck** of `opoutcome/1`: a probe independent of the mutating command, its expected value, and the verdict map (`applied` / `no-op` / `partial` / `failed` / `unknown`). No probe → `verify: pending` and the run reports `verdict: unknown` (34 §14.5). |
| `undo` | the inverse capability and argv where one exists (`remove-package`, `knob-set` to the value captured in preflight, `service-stop` when it was inactive) and **when** it is valid (`installed by this run`); `none` with a reason otherwise. |
| `evidence` | the cell / member, tier and the sources — so a binding is auditable back to the matrix. |

**Graduating to a routine (§1)**: a binding becomes a routine step, or a whole routine, when it
needs ≥ 2 commands (launchd restart = unload + load), a captured previous value for undo, an
`outcome_contract` probe set (34 §14.3), or typed outputs. Everything in v0.1 is a **template from
the op matrix**: one step, no outputs, no statement, no failure-mode text; what is *run* is a
binding. A routine may override the binding's `verify`/`undo`, never its `capability` (§2).

### 10.2 Examples (real cells; the JSON is `CAPDEF-2R85.json`)

**`capability:install-package @ ubuntu`** — `apt:install` (status present, confirm help):
`argv ["apt-get","install","--yes","{pkg}"]`, `env {DEBIAN_FRONTEND: noninteractive}`,
`privilege root via sudo -n`, `non_interactive --yes` (sufficient), `dry_run --simulate`,
`prompt: true` (the y/n confirm) → suppressed by `--yes`; preconditions present (`command -v
apt-get`), network, config (`/etc/apt/sources.list`), privilege, `not_installed` (`dpkg-query -W -f
'${Status}' {pkg}` → `not installed`); verify `dpkg-query -W -f '${Status}' {pkg}` → `install ok
installed` (applied), `not installed` before = the precondition, exit 100 = failed/partial via
`opoutcome`; undo `capability:remove-package` `["apt-get","remove","--yes","{pkg}"]`, valid only
when installed by this run; level L1 (the op needs no configured surface).

**`capability:service-restart @ systemd`** (families ubuntu, debian, fedora, opensuse, arch, nixos) —
`systemctl restart {unit}`, `privilege root`, `prompt: false`, `non_interactive: null` (none
needed), `dry_run: {supported: false}`; preconditions `unit-exists` (`systemctl show -p LoadState
{unit}` → `loaded`), privilege; preflight captures `MainPID` and `ActiveState`; verify `systemctl
is-active {unit}` → `active` **and** `MainPID` changed (the postcheck the old value is kept for);
undo `systemctl stop {unit}` when `ActiveState` was `inactive` (restart starts an inactive unit);
level L1. On macOS the same capability binds `launchctl unload <plist> && launchctl load -w
<plist>` (status partial, a two-command template → routine candidate, EQD-2); on gentoo/alpine
`rc-service <svc> restart`.

**`capability:knob-set @ sysctl`** — `sysctl -w {name}={value}` (declared surface `/etc/sysctl.conf`,
level **L2** — the binding needs a configurable knob surface, the knob must exist), params `name:
knob-name` (OID), `value: knob-value`; privilege root; no prompt; `dry_run: {supported: false}`;
preflight `sysctl -n {name}` present (knob exists) and captured as `previous`; verify `sysctl -n
{name}` == value (runtime value only — **not persisted**; persistence is `capability:knob-persist`
with a `sysctl.d` file); undo `sysctl -w {name}={previous}` from the preflight capture. macOS
`defaults write {domain} {key} -{type} {value}` is a different knob family, a different record.

**`capability:search-text @ ubuntu`** (programs census, canonical implementation `grep`; `coreutils`
is the suite, not the family) — `argv ["grep","--recursive","--line-number","{pattern}","{path}"]`,
`pattern: pattern` (regex dialect BRE/ERE named), `path: path` default `.`; privilege user;
read-only → `dry_run: {supported: false}` and no `undo`; verify: exit 0 → matches observed
(`applied`), exit 1 → no match (`no-op`, **not** a failure), exit 2 → error (`failed`); `effects
{state: [], artifacts: [stdout]}`.

### 10.3 The resolver interface (family × level × availability)

`how(capability, family=host_family)` — and the runtime through the same call — selects:

1. **capability** — id resolved (aliases followed, 34 §13); 0 records → `unknown capability`.
2. **family** — the host's family only: an exact-family binding first, then a family-group binding
   (the init group, the knob family), then a `*` binding (`engine`). A binding of another family is
   never used (D170).
3. **level** — the host's `level_of(capability, family, host)` must be ≥ `binding.level`: an L0 host
   is not runnable (`no_equivalent`); `knob-set` needs L2; a binding that writes a drop-in needs L3
   on that host (`l3: observed`).
4. **availability** — every `preconditions[]` entry evaluated against the host: tool present in the
   program inventory, unit / knob / repo exists, privilege reachable, network when required.
   Availability is a *filter*, its result a `{binding, failed: [kind]}` list.
5. **rank** — `status present` before `partial`; matrix/census cell (T1/T5) before curated; the
   canonical member before an alias; a hint match (`--hint sysctl`); then the store's order.
6. **answer** — `{top, alternatives[], unavailable[]}`; `no_binding` (with the reason: L0,
   `not_built`, candidates only, no routine) is an explicit answer, never a silent substitute
   (§3, D170).

This is the same table for every consumer: `how` prints `top`; a routine step (`uses:
capability:<id>`) binds through it; the planner reads `params`; the executor reads `argv`,
`privilege`, `non_interactive`; `verify`/`undo` feed the `opoutcome/1` record (34 §14.2).

### 10.4 v0.1 scope — template vs routine

| | template from the op matrix (v0.1) | full routine (§1) |
|---|---|---|
| shape | one argv template + typed params | a chain of ≥1 steps, outputs, statement |
| what it carries | the §10.1 record | the record + outputs schema + subgraph + statement template + failure modes + version |
| source | matrix cell / census member / curated 89 | authored (ours, user, agent) |
| when | every capability the matrices cover today (packages 200 cells, system 10 actions + 4 knob ops, candidates via enumerators, programs/development census members, engine verbs) | when a step needs composition (launchd restart), a captured undo value, or an `outcome_contract` probe set |

Not in v0.1: multi-step routines per capability, a stored `capbinding` artifact (the record is
emitted from the cells by `how`; `A` work is to persist it), the `A9` observed runs that would
fill `verify` probes for the cells that have none, per-option bindings (the option delta stays on
the cell).

### 10.5 Open

Which capabilities get an `outcome_contract` probe set first (34 §14.5) and the `A9` VM run; the
`capbinding` store as a derived artifact; routine-level (not binding-level) overrides. None
blocks `how`: fields that are absent are `null` with a reason, and the resolver treats them as
unavailable rather than as facts.
