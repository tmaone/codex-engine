# 2-R85 — Capability definitions for implementation: L3 configured-state semantics, the routine binding contract, equivalence deltas

| Field | Value |
|---|---|
| **Sprint / Round** | B · `2-R85` (task 2-R85; light — no GPU, no VM, no store write) |
| **Status** | **complete (definitions)** — CR-001, CR-002 and CR-006 answered in protocol text; the L3 host pass and the derived `capbinding` store are `A` work |
| **Reads** | protocol 34 (record, §3 levels, §14 opoutcome), 31 (normalization, `equivalent_to`), 33 (§5 correspondence), 25 (planes, L0–L7, §3.4 family boundaries), 29 (routines), 28 (claims, §5 authority), 23/27/30; `2-R73` (CAPOP 200 cells), `2-R75` / `2-R78` (censuses), `2-R79` / `2-R80` (`capability.py`), `2-R51` CAP-curated; `SYSTEM-correspondence.json`; spec v3.7.1 §34; `PLAN-two-sprints.md` B3; `CROSS.md` CR-001/002/006 |
| **Amends** | `34` §15 (new: L3 configured-state semantics), §16 (new: equivalence deltas), §3 + §8 pointers, header; `29` §10 (new: the capability binding record `capbinding/1`), header; `25` §8 (new: "configured" = a deviation record), header; `31` §10 (new: how `equivalent_to` gets its status and delta), header |
| **Writes** | the four protocols above; this report; `docs/2-research/data/program-surface/CAPDEF-2R85.json`; `CROSS.md` (CR-001/002/006 closed); `PLAN-two-sprints.md` (B3) |
| **Consumes** | CR-001, CR-002, CR-006 |
| **Produces** | definitions + the 51-pair derived marking + 4 worked binding records + measured systemd/launchd deviation evidence |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. The three definitions are settled and written where the build reads them.** CR-001 in protocol
34 **§15** (+ 25 §8), CR-002 in 29 **§10**, CR-006 in 34 **§16** (+ 31 §10). No new protocol number:
the topics belong to 34/29/25/31, which are already amended in place (`34` §14 by 2-R82 is the
precedent).

**2. L3 means "a deviation from the default record is observed on this host", not "a config file
exists".** The current presence rule was wrong: the vendor default instance of every surface is
present on every host of the family. Under R-L3 the 127 L3 cells of the packages matrix
(`CAPOP-managers.json`, 200 cells: L3 127 / L2 25 / L1 26 / L0 22) are **L2 with `l3:
not_measured`** until a deviation is observed; every level is recorded with `rule`, `l3`, `basis`
and `deviations`. A measured probe of the rule returns real numbers: systemd enablement
`state ≠ preset` is 30 (ubuntu), 21 (debian), 11 (fedora), 11 (opensuse), 53 (arch), 0 (nixos);
macOS 19 admin/third-party launchd plists and 9 override records against 904 vendor plists.

**3. `capability.py how` is backed by a record contract (`capbinding/1`) and a resolver order.**
Per (capability, family): argv **vector** with typed placeholders, params, privilege, the exact
non-interactive and dry-run forms (or `null` with a reason), prompt, preconditions as the
`opoutcome/1` preflight/precondition probes, effects, a **verify** postcheck probe with a verdict
map, undo where one exists, and the evidence cell. `how` prints it; the runtime picks it by
capability → family → level → availability → rank, and `no_binding` is an explicit answer.

**4. Equivalence is derived, and the 51 pairs are marked.** Delta vocabulary: EQD-1 flag-name,
EQD-2 command-structure, EQD-3 semantics, EQD-4 object-model, EQD-5 missing, EQD-6 evidence-gap.
Class correspondence stays 7 full / 34 partial / 10 unknown; **derived at capability level it is 3
full / 38 partial / 10 unknown** — `init.services`, `storage.mounts`, `identity.authn` and
`scheduling.jobs` demote to partial (launchd has no single restart verb and no reload/mask;
`mount-list`, `auth-config`, `schedule-list` are candidate-partial only).

**5. What remains is work, not definition**: the L3 pass on a host state snapshot, the T4
ownership capture (`dpkg --verify`, `rpm -V`, `pacman -Qkk`, brew receipts), the OpenRC enablement
baseline, re-evaluating the 127 legacy cells, and persisting `capbinding/1` as an artifact.

---

## 2. The questions

| Sub-question | Answer | Where |
|---|---|---|
| CR-001 — what does "configured" mean per domain, and how is it measured from protocol 25 state? | R-L3: a deviation record in the capability's applicable surface; default record table per domain; per-family exceptions | 34 §15.1–§15.4, 25 §8 |
| CR-001 — how is L3 recorded without evaluating host-by-host? | `level_of` gains `rule`, `l3` (`observed` / `none` / `not_measured` / `not_measurable`), `basis`, `deviations`; legacy cells labelled `v0.1-presence` | 34 §15.5 |
| CR-002 — what must a binding record carry per (capability, family)? | `capbinding/1`: argv + typed placeholders, params, privilege, non_interactive, dry_run, prompt, preconditions, effects, verify, undo, evidence | 29 §10.1 |
| CR-002 — how does the resolver pick a routine? | capability → family (exact > group > `*`) → level (`level_of ≥ binding.level`) → availability (preconditions) → rank; `no_binding` explicit | 29 §10.3 |
| CR-002 — what is a template and what a full routine (v0.1)? | template = one argv + typed params from the op matrix; routine when composition, captured undo or an outcome contract is needed | 29 §10.4 |
| CR-006 — rule to derive full/partial and the delta | R-EQ (class status + confirmed implementation both sides + no EQD-2..5) | 34 §16.1 |
| CR-006 — delta categories and examples | EQD-1..6 with systemctl/launchctl/rc-service, sysctl vs defaults, ip vs ifconfig, nft vs pf | 34 §16.2–§16.3 |
| CR-006 — how stored, which pairs change | `equivalent_to` value `{equivalence, categories, delta, class, basis}`; 3/38/10 | 34 §16.4–§16.5, JSON |

## 3. CR-001 — L3 configured-state semantics (protocol 34 §15, 25 §8)

The level model is restated with one changed boundary:

| level | rule |
|---|---|
| L0 absent | no implementation (a `no_equivalent` claim with its reason) |
| L1 unlocked | implementation present + confirmed, default behaviour; no applicable surface (or unconfirmed → L1-at-most) |
| L2 configurable | ≥ 1 applicable declared knob / env / file exists — the inventory; **the default instance present on the host is L2** |
| L3 configured | a protocol 25 **deviation** from the default record is observed on this host for a knob in the capability's applicable surface |

The default record is taken in a fixed authority order — D-a package manifest (T4: owner + hash),
D-b vendor declaration (T2: systemd `PRESET`, launchd shipped plist + override db, NixOS module
default), D-c documented default (T1), D-d fresh-image baseline (T3, weakest, named).

Per domain:

| domain | default | deviation that makes L3 |
|---|---|---|
| packages | the file its package ships; the distro's repo list | unowned config file; hash ≠ manifest; key value ≠ default; repo source added; pin |
| system services | systemd preset; launchd shipped plist + override db | state ≠ preset; admin-layer unit file or drop-in; mask; admin/third-party plist; override record |
| system knobs | vendor file value; documented default; module default (nix) | admin/user-layer knob file; value ≠ default; `defaults` key in an override domain |
| programs / dev | vendor file or documented default | L4 user file present where the vendor ships none; unowned `/etc` file; value ≠ default via a T2 enumerator; env var at L5 |
| engine | shipped defaults | a user config key set (runtime not built → `not_measured`) |

Per-family exceptions: macOS `defaults` is T2-only (no file layout; SIP `blocked`); sysctl is
three knob families (`sysctl -w` runtime, `sysctl.d` persistent, `/proc/sys`); launchd has no
preset record and OpenRC neither → enablement L3 `not_measurable` until a baseline exists; NixOS
is declarative — default = module default, an option set ≠ default is L3, an imperative change a
rebuild erases is `drift`; kconfig is a build-host surface; **the nine frames are
default-by-construction** (they answer L0–L2 and show only the harness's own deviations, e.g.
`lima-guestagent.service`).

Recording: `level_of` stays per host and gains `rule`, `l3`, `basis {kind, ref, snapshot, as_of}`,
`deviations {n, added, changed, sample}`. `l3: not_measured` with `level: L2` is not "not
configured". The census carries `l3_coverage`. Legacy cells stay in the store labelled
`rule: "v0.1-presence"`.

## 4. CR-002 — the routine binding contract (protocol 29 §10)

The record (`capbinding/1`) and its required fields are in 29 §10.1–§10.2; the four asked examples
are §10.2 and `CAPDEF-2R85.json` `routines.examples`:

| example | argv | what it shows |
|---|---|---|
| `install-package @ ubuntu` | `apt-get install --yes {pkg}` | non-interactive `--yes` (prompt exists), `--simulate` dry-run, `DEBIAN_FRONTEND`, undo `remove-package` only when installed by this run, postcheck `dpkg-query -W` |
| `service-restart @ systemd` | `systemctl restart {unit}` | no prompt and no dry-run; **verify needs a preflight capture** (`MainPID` changed + `is-active`), undo = `stop` if it was inactive; macOS `launchctl unload && load -w` is a two-command template → routine candidate |
| `knob-set @ sysctl` | `sysctl -w {name}={value}` | `level: L2` (the knob surface must exist), value captured in preflight for undo, **not persisted** (persist is `knob-persist` / a `sysctl.d` file); `defaults write` is a different knob family |
| `search-text @ ubuntu` | `grep --recursive --line-number {pattern} {path}` | read-only: exit 1 is `no-op` not failure, no undo, no dry-run; *coreutils* is the suite, the family is `ubuntu` |

v0.1 scope: a **template from the op matrix** (one argv vector + typed params, emitted by `how` from
the cells); a **routine** (29 §1) is emitted only when a step needs ≥ 2 commands, a captured undo
value, or an `outcome_contract` probe set. Not a stored artifact yet.

## 5. CR-006 — equivalence deltas (protocol 34 §16, 31 §10)

R-EQ (§ text above): `full` iff the class is full **and** every capability the pair names has a
confirmed implementation on both sides (curated / matrix / census, not candidate-only) **and** no
EQD-2..5 applies; else `partial` with the category set and the class delta kept verbatim plus the
cell deltas; `unknown` never promoted without a probe. The four worked examples: systemctl /
launchctl / rc-service (structure, missing verbs, logs semantics), sysctl vs defaults (structure,
object model, persistence), ip vs ifconfig (structure, prefix-vs-alias, routes missing),
nft vs pf (structure, ruleset-file object model, grammars not translatable).

| level | full | partial | unknown |
|---|---|---|---|
| class (as written) | 7 | 34 | 10 |
| derived at capability level | **3** | **38** | **10** |

All 51, class → derived, with categories (`CAPDEF-2R85.json` `equivalence.pairs`):

| # | class | class → derived | categories | why (short) |
|---|---|---|---|---|
| 0 | `init.services` | full → **partial** | EQD-2, EQD-3, EQD-5 | launchd restart partial (unload+load), reload/mask absent, logs par… |
| 1 | `init.config-layers` | partial → **partial** | EQD-3, EQD-4 | class partial kept (present on both sides with deltas) |
| 2 | `kernel.knobs` | partial → **partial** | EQD-3, EQD-4 | class partial kept (present on both sides with deltas) |
| 3 | `kernel.modules` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 4 | `kernel.interfaces` | unknown → **unknown** | EQD-5, EQD-6 | class unknown kept (missing / unverified) |
| 5 | `devices.inventory` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 6 | `devices.udev` | unknown → **unknown** | EQD-5, EQD-6 | class unknown kept (missing / unverified) |
| 7 | `devices.firmware` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 8 | `storage.mounts` | full → **partial** | EQD-4, EQD-6 | mount-list is candidate-partial only (design partial); disk-free-sp… |
| 9 | `storage.block` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 10 | `storage.attributes` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 11 | `boot.chain` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 12 | `boot.trust` | partial → **partial** | EQD-4, EQD-6 | class partial kept (present on both sides with deltas) |
| 13 | `identity.accounts` | full → **full** | EQD-4 | both named capabilities confirmed on both sides (curated/system + p… |
| 14 | `identity.authn` | full → **partial** | EQD-5, EQD-6 | auth-config is candidate-partial only |
| 15 | `identity.directory` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 16 | `identity.privilege` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 17 | `policy.mac` | unknown → **unknown** | EQD-5, EQD-3, EQD-6 | class unknown kept (missing / unverified) |
| 18 | `policy.firewall` | partial → **partial** | EQD-1, EQD-3 | class partial kept (present on both sides with deltas) |
| 19 | `policy.consent` | unknown → **unknown** | EQD-5 | class unknown kept (missing / unverified) |
| 20 | `policy.audit-integrity` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 21 | `network.interfaces` | partial → **partial** | EQD-1, EQD-4 | class partial kept (present on both sides with deltas) |
| 22 | `network.addressing` | partial → **partial** | EQD-3, EQD-4 | class partial kept (present on both sides with deltas) |
| 23 | `network.listeners` | full → **full** | EQD-4 | socket-list curated on both sides (candidate layer partial, annotated) |
| 24 | `network.config-sources` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 25 | `runtime.processes` | full → **full** | EQD-4 | list-processes census + curated on both sides |
| 26 | `runtime.limits` | partial → **partial** | EQD-3, EQD-5 | class partial kept (present on both sides with deltas) |
| 27 | `runtime.sessions` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 28 | `scheduling.jobs` | full → **partial** | EQD-3, EQD-4, EQD-6 | schedule-list is candidate-partial only |
| 29 | `logging.config` | partial → **partial** | EQD-1, EQD-4 | class partial kept (present on both sides with deltas) |
| 30 | `diagnostics.capture` | partial → **partial** | EQD-3, EQD-5 | class partial kept (present on both sides with deltas) |
| 31 | `locale.time-input` | partial → **partial** | EQD-1, EQD-4 | class partial kept (present on both sides with deltas) |
| 32 | `env.defaults` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 33 | `registry.format` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 34 | `registry.declarative` | unknown → **unknown** | EQD-5 | class unknown kept (missing / unverified) |
| 35 | `registry.subsystems` | partial → **partial** | EQD-4, EQD-6 | class partial kept (present on both sides with deltas) |
| 36 | `packages.installed` | partial → **partial** | EQD-3, EQD-4 | class partial kept (present on both sides with deltas) |
| 37 | `packages.sources` | partial → **partial** | EQD-5 | class partial kept (present on both sides with deltas) |
| 38 | `image.generations` | unknown → **unknown** | EQD-3, EQD-6 | class unknown kept (missing / unverified) |
| 39 | `update.channel` | partial → **partial** | EQD-1, EQD-3 | class partial kept (present on both sides with deltas) |
| 40 | `cloud.provisioning` | unknown → **unknown** | EQD-3, EQD-6 | class unknown kept (missing / unverified) |
| 41 | `crypto.trust` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 42 | `virt.containers` | partial → **partial** | EQD-3, EQD-4 | class partial kept (present on both sides with deltas) |
| 43 | `virt.machines` | partial → **partial** | EQD-4 | class partial kept (present on both sides with deltas) |
| 44 | `power.policy` | partial → **partial** | EQD-4, EQD-6 | class partial kept (present on both sides with deltas) |
| 45 | `macos.defaults` | unknown → **unknown** | EQD-5, EQD-4 | class unknown kept (missing / unverified) |
| 46 | `macos.ioreg-profile` | partial → **partial** | EQD-4, EQD-5 | class partial kept (present on both sides with deltas) |
| 47 | `macos.mdm` | unknown → **unknown** | EQD-5 | class unknown kept (missing / unverified) |
| 48 | `macos.platform-tools` | partial → **partial** | EQD-4, EQD-6 | class partial kept (present on both sides with deltas) |
| 49 | `policy.posture` | unknown → **unknown** | EQD-6 | class unknown kept (missing / unverified) |
| 50 | `behavior.dynamic` | partial → **partial** | EQD-3, EQD-6 | class partial kept (present on both sides with deltas) |

## 6. Measured evidence (rule support, not the evaluation)

`CAPDEF-2R85.json` → `l3.measured`, computed from the committed snapshots (no VM, no model, read
only):

| family | unit files | state ≠ preset | note |
|---|---|---|---|
| ubuntu-26.04 | 448 | 30 (disabled vs preset enabled) | `ssh.service`, `nftables.service`, `chrony-wait.service` … |
| debian-13 | 286 | 21 | `rsync.service`, `nftables.service` … |
| fedora-45 | 499 | 11 (8 + 3) | `lima-guestagent.service` enabled vs preset disabled — harness; `systemd-resolved-*` |
| opensuse-tw | 347 | 11 | `cloud-init*`, `lima-guestagent`, NetworkManager |
| arch | 455 | 53 (38 + 15) | — |
| nixos-26.11 | 235 | 0 (preset `-`) | declarative; the preset column does not apply |

macOS: 923 launchd services — vendor plists 425 (`/System/Library/LaunchDaemons`) + 479
(`/System/Library/LaunchAgents`), **admin/third-party 19** (`/Library/LaunchDaemons` 8,
`/Library/LaunchAgents` 4, `/Users` 7), **9 override records** (Apple 6: 3 disabled, 3 enabled;
third-party 3: `com.openssh.sshd` + 2). Packages observed config entries (ubuntu 26, debian 22,
fedora 11, opensuse 12, arch 12, nixos 2, gentoo 17, alpine 5, macos 46) are **surface instances**
(L2 evidence) — the old L3 rule read them as configured; T4 (ownership/verify) is not held, so
packages L3 is `not_measured` today.

## 7. What remains (A work; nothing blocks on the definitions)

1. **L3 pass on a host** — this macOS host's state snapshot + one configured VM per family (34 §15.4).
2. **T4 ownership/verify capture** for the packages store (`dpkg --verify`, `rpm -V`, `pacman -Qkk`,
   `apk info -W`, brew receipt checksums) + OpenRC enablement baseline (the init scripts' runlevels).
3. **Re-evaluate the 127 legacy L3 cells** → `level_of` with `rule: "L3-deviation"` / `l3`.
4. **Persist `capbinding/1`** as a derived artifact (today `how` emits it from the cells) and add the
   `verify` probes for the cells that have none (A9 observed run, 34 §14.4).
5. **The B3 remainder, not in this round**: capability classes for the 6,745 program residue and the
   537 dev residue; the L2 configurability inventory as a standalone list (today it is `configured_by`
   per cell). Neither is part of CR-001/002/006.
6. **Ids to mint at the fold**: `EQD-1`…`EQD-6`, and the `D`/`Q` rows the fold wants for the L3 rule
   and the binding contract (proposed, not minted).

## 8. Files and sources

- protocols: `docs/3-implementation/34-capability-accounting-protocol.md` (§15, §16), `29-routine-protocol.md` (§10),
  `25-configuration-state-protocol.md` (§8), `31-capability-normalization-protocol.md` (§10)
- evidence: `docs/2-research/data/program-surface/CAPDEF-2R85.json` (schema `capdef-2R85/1`; the 51
  pairs with categories and derived status, the measured preset/launchd numbers, the four bindings)
- read: `CAPOP-managers.json`, `CAPCENSUS-{system,programs,dev,engine}.json`, `SYSTEM-correspondence.json`,
  `data/system/<snap>/{enum,knobs,etc,services.jsonl,units}`, `data/packages/<snap>/{config,repo}.json`,
  `probes/runtime/capability.py`, `probes/capabilities/capop_managers.py`, `probes/capabilities/capcensus_system.py`
- sources behind the rule: protocol 25 §2–§3 (layers, deviation taxonomy, volatility, §3.4 family
  boundaries), `systemctl list-unit-files` PRESET column, `launchctl print-disabled`, `nixos-option`,
  `dpkg --verify`/`rpm -V`/`pacman -Qkk`, man pages `systemctl(1)`, `launchctl(1)`, `rc-service(8)`,
  `sysctl(8)`, `defaults(1)`, `ip(8)`, `ifconfig(8)`, `nft(8)`, `pfctl(8)`

No ledger write; no store modified; the claim ledger is untouched.

## 9. Pending-fold block (proposed; the fold owner decides)

| target | change |
|---|---|
| spec `§34.3` | replace the L3 row and its example with R-L3 (a protocol 25 deviation from the default record; presence of the vendor default is L2); add the default-record order and the `level_of` fields (`rule`, `l3`, `basis`, `deviations`); the edge line "L3 is not evaluated for programs/development" becomes "L3 not evaluated; `l3: not_measured`"; the 127 legacy CAPOP L3 cells are L2 with `l3: not_measured` |
| spec `§34.2` / `§34.11` | `equivalents` value `{equivalence, categories EQD-1..6, delta, class}` (R-EQ); the `capbinding/1` record (argv vector, params, preconditions, verify via opoutcome/1, undo) and the resolver order |
| spec `§34.7`, `§34.13`, `§34.16` | census numbers that quote L3 for packages (127) get the `v0.1-presence` label; 51 pairs derived 3/38/10 |
| register (fold mints) | `EQD-1`…`EQD-6`; optional `D`/`Q` rows for the L3 rule and the binding contract |
