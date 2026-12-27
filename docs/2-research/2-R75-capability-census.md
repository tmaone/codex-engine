# 2-R75 — Capability census across the landscapes: programs + system (protocol 34 §4–§5)

| Field | Value |
|---|---|
| **Item** | Task 2-R75 (single) — build the capability census for the two designed landscapes of protocol 34: **programs** (verb × object classes from card synopses + 8,381 sub-command nodes + the curated 89 CAP classes) and **system** (service action matrix 10 actions × 3 init families, knob operation matrix 4 ops × 7 knob families, 8 correspondence domains with candidate capabilities); plan the development + engine censuses; emit claims; report |
| **Status** | **complete** — programs: **53 designed classes** (26 reuse-89, 27 new), **5,094 member program@family records** over **1,792 programs**, 60.0 % of 16,881 extracted candidates classified, residue 6,746 (40.0 %) / 382 verb×object pairs enumerated; system: service **30 cells** (22 present / 3 partial / 4 absent / 1 unconfirmed), knob **28 cells** (25 / 1 / 2), **30 domain candidates** (9 designed / 20 partial / 1 unknown); ledger source `capability-census/2026-12-27` **8,514 claims over 90 capability subjects**, 0 validation errors, idempotent; dev + engine plan (16 + 9 verbs) JSON; no model, no VM (builders 16.7 s + 0.2 s, migration 9.9 s) |
| **Basis** | protocol `34` v0.1 (§1 record, §3 levels, §4 derivation, §5 census), `31` (CAP curated 89), `2-R73` (package-matrix instance, predicates), `2-R74` (sub-command cards, 8,381 nodes), `2-R64`/`2-R65` (SYSTEM catalogue 51 classes, enumerators, correspondence), `2-R51` (CAP classes), `2-R72` (lexical-first extraction discipline) |
| **Artifacts** | `docs/2-research/data/program-surface/CAPCENSUS-programs.json` (1.3 MB), `CAPCENSUS-system.json` (77 KB), `CAPCENSUS-plan-2R75.json`, `CAPCENSUS-report-2R75.json`; `probes/capabilities/capcensus_src.py` (T5 candidate source), `capcensus_programs.py`, `capcensus_system.py`, `capcensus_plan.py`; `claims/migrate_capcensus.py` |
| **Ledger** | source `capability-census`, release `2026-12-27`, tier **T5**, 8,514 claims (programs 8,231 / system-service 112 / system-knob 118 / system-domains 53), 90 subjects, 0 validation errors, re-run adds 0 |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. The programs census is built and closed as far as lexical-first classification allows.** The
evidence is 8,381 sub-command nodes (4,775 with a `short`), 26,463 program NAME synopses and the
program option/env/config surface, all read through the ledger (`data/claims/claims.db`, no doc
re-parse). A curated verb (35) and object (29) lexicon reads a verb × object candidate out of each
phrase (protocol 34 §4.2 step 1), and a curated class table (53 classes, 89 owned pairs) assigns
it or leaves it in residue. **16,881 of 29,767 phrases yield a candidate (471 distinct pairs);
10,135 (60.0 %) map to a designed class**; 5,094 member program@family records over 1,792 program
names (25.3 % of the 7,088 names in the evidence) and all 9 families. **Residue: 6,746 candidate
occurrences (40.0 %), 382 verb × object pairs**, top ones enumerated in the JSON, plus 12,886
phrases with no recognised verb.

**2. The class set reuses the protocol 31 curated 89 where the intent is the same and is additive
where it is not.** 26 classes keep a CAP-89 id (`capability:regex-search-text`,
`capability:list-processes`, `capability:block-device-list`, `capability:stat-file` …); 27 are new
(`capability:print-file`, `capability:create-file`, `capability:edit-file`, `capability:hash-file`,
`capability:compress-data`, `capability:version-control-commit`, `capability:upload-url` …).
Five merges are recorded against narrower curated ids (`capability:hash-file` subsumes
`hash-sha256`/`hash-md5`; `capability:compress-data` subsumes the four codec classes;
`capability:convert-file` ← `convert-charset`; `capability:download-url` ← `http-fetch`;
`capability:manage-package` is the umbrella for the 2-R73 matrix). 69 curated ids are not reused
in this pass (they stay defined, with no member here). Four system ids are reused by the programs
domain (`capability:knob-get/set/list`, `capability:service-start/status`) — ids are global
(protocol 34 §1.1).

**3. The system landscape has its two action matrices.** **Service actions: 10 actions ×
{systemd, launchd, openrc} = 30 cells**, tokens confirmed against the captured man pages
(`systemctl(1)`, `launchctl(1)`, `rc-service(8)`, `rc-update(8)`, `openrc-run(8)`, `journalctl(1)`,
`log(1)`): **22 present, 3 partial, 4 absent (negatives), 1 unconfirmed (residue)**. **Knob
operations: get/set/persist/enumerate × {sysctl, defaults, proc-sys, modprobe-param, kconfig,
nix-option, sysctl.d} = 28 cells**: **25 present, 1 partial, 2 absent**, confirmed against the
knob docs, the enumerator catalogue and the ledger knob stores (kconfig 17,579 / nix 27,566
subjects).

**4. The other system domains are enumerated, not designed.** From SYSTEM-correspondence (23 of
the 51 classes fall in the 8 named domains: identity, storage, network, firewall, scheduling,
logging, time, boot) the census carries **30 candidate capabilities**: **9 designed** (in the
curated 89 or the sexagesimal class set, incl. 5 aliases to designed ids), **20 partial** (a
candidate id exists, the class is only enumerated), **1 unknown** (`capability:mac-policy`).
Each carries its family counterparts (systemd / openrc / macOS tool lists), enumerator counts and
a per-group level.

**5. Claims: 8,514 in `capability-census/2026-12-27` (T5), 90 capability subjects, 0 errors.**
`provides_op` 5,146, `equivalent_to` 1,977, `via_subcommand` 653, `level_of` 510, `has_label` /
`has_description` / `acts_on` 67 each, `has_field` 58, `configured_by` 26, `no_equivalent` 25.
Idempotent (second run adds 0; 82 duplicate sub-command tokens deduped).

**6. Development and engine are planned only** — 16 dev verbs (32 counterpart tools present in the
dev card store) and 9 engine verbs (2 already implemented in `claims/cli.py`), no claims.

---

## 2. Programs landscape

### 2.1 Universe, designed, covered, residue (protocol 34 §5)

| census item | count | note |
|---|---|---|
| phrases read | 29,767 | 4,775 sub-command `short`s + 25,000-ish synopsis lines (26,463 records − 1,491 empty / "No help available") |
| sub-command nodes | 8,381 | 4,775 with a `short`, 3,606 without (residue by construction) |
| program synopses | 26,463 | the man NAME line, cards + cards-development |
| program names distinct | 7,088 | 15,160 program-family subjects |
| candidates extracted | 16,881 | 471 distinct verb × object pairs |
| no-verb phrases | 12,886 | incl. 4,381 `timeout: the monitored command dumped core.` (§6 finding 1) |
| **designed classes** | **53** | 26 reuse-89, 27 new; 89 pairs owned |
| classes covered | 53 (100 %) | every designed class has ≥1 member (classes were designed from the candidate distribution) |
| member program@family records | **5,094** | over 1,792 distinct program names (25.3 % of 7,088), 9 families |
| candidates mapped | **10,135 (60.0 %)** | 34.0 % of all phrases |
| residue | **6,746 occurrences (40.0 %)**, 382 pairs | top: `list:unspecified` 374, `check:file` 306, `create:unspecified` 233, `create:text` 188, `check:unspecified` 188, `start:unspecified` 174, `show-config:text` 154, `set:file` 150 |
| negatives (L0 cells) | 19 | class × family with no member (e.g. `extract-archive` on alpine, `version-control-commit` on macos/alpine/nixos) |
| levels | L1 4,020 · L2 1,074 · L0 19 · **L3 0** | L2 = sub-node options or an option/env/config record on the member; L3 skipped (no observed configuration record says a knob was set) |

### 2.2 The classes (top 14 by members; the full list is in the JSON)

| capability | origin | candidates | members | programs | families |
|---|---|---|---|---|---|
| `capability:print-file` | new | 1,796 | 890 | 339 | 9 |
| `capability:create-file` | new | 534 | 294 | 127 | 9 |
| `capability:list-processes` | reuse-89 | 497 | 267 | 107 | 9 |
| `capability:convert-file` | reuse-89 (merges convert-charset) | 495 | 274 | 102 | 9 |
| `capability:edit-file` | new | 334 | 176 | 70 | 9 |
| `capability:block-device-list` | reuse-89 | 331 | 166 | 61 | 9 |
| `capability:hash-file` | new (merges hash-sha256, hash-md5) | 305 | 145 | 60 | 9 |
| `capability:compress-data` | new (merges compress-xz/gzip/bzip2/zstd) | 297 | 160 | 54 | 9 |
| `capability:list-directory` | reuse-89 | 273 | 133 | 48 | 9 |
| `capability:regex-search-text` | reuse-89 | 242 | 134 | 35 | 9 |
| `capability:make-directory` | reuse-89 | 306 | 118 | 51 | 9 |
| `capability:compare-text` | reuse-89 | 228 | 127 | 28 | 9 |
| `capability:stat-file` | reuse-89 | 221 | 121 | 56 | 9 |
| `capability:run-process` | new | 222 | 119 | 53 | 9 |

Thinnest classes: `capability:extract-archive` (8 members, 3 programs), `capability:version-control-commit`
(11 members, 5 programs: git commit, svn commit …), `capability:sign-file` (12), `capability:installed-package-query`
(13), `capability:compile-source` (24). Each class's `members[]` carries program, family, kinds
(subcommand / summary), sub-node option count, level and the first sub-command tokens; each class
carries an `evidence_sample` (≤30 phrase records).

### 2.3 Mapping to the curated 89

`reused` 26 ids; `merged_into` 5; `curated_not_reused` 69 (line-field-process, stream-edit-text,
shuffle-lines, archive-tar, link-files, change-mode/owner/group, encode-base64, diff-text,
apply-patch, build-make, compile-c, host-name, disk-free-space …). The not-reused ids are not
rejected — they are designed capabilities whose verb×object phrase did not appear in the lexical
net (e.g. `capability:change-mode` has no (verb, object) pair in the lexicon: `chmod`'s synopsis
"change file mode bits" maps to `edit` × `metadata`, a pair that is residue today — the candidate
is kept, §4).

### 2.4 Method notes

- candidate = `extract(phrase)` → (verb, object) with first-match-wins verb order in the first 14
  tokens and object order in the Object lexicon (`file-tree` before `file`, `text` before `file`,
  `checksum` before `file` …); a pair maps to at most one class (the builder refuses a double
  owner).
- member level: **L2** when the member's sub-node carries ≥1 option or the program has an
  `has_option`/`has_env`/`has_config` ledger record; else **L1**. L0 = no member in the family
  (recorded as `no_equivalent` with the reason "no member program in the family's card set" — an
  evidence-negative, not a claim that the program does not exist).
- equivalence: the first member program of a class is canonical; every other program name gets
  `equivalent_to {equivalence: full}` (all members are present + confirmed by construction).

---

## 3. System landscape

### 3.1 Service action matrix (30 cells; `CAPCENSUS-system.json` `service_cells[]`)

| action | capability | systemd (6 families) | launchd (macOS) | openrc (gentoo, alpine) |
|---|---|---|---|---|
| start | `capability:service-start` | `systemctl start <unit>` ✓ | `launchctl load -w <plist>` ✓ | `rc-service <svc> start` ✓ |
| stop | `capability:service-stop` | `systemctl stop` ✓ | `launchctl unload` ✓ | `rc-service stop` ✓ |
| restart | `capability:service-restart` | `systemctl restart` ✓ | `unload`+`load` **partial** | `rc-service restart` ✓ |
| reload | `capability:service-reload` | `systemctl reload` **partial** (ExecReload) | **absent** (no verb) | `rc-service reload` **unconfirmed** (residue) |
| enable | `capability:service-enable` | `systemctl enable` ✓ | `load -w` ✓ | `rc-update add <svc> default` ✓ |
| disable | `capability:service-disable` | `systemctl disable` ✓ | `unload -w` ✓ | `rc-update delete` ✓ |
| mask | `capability:service-mask` | `systemctl mask` ✓ | **absent** (no verb; disable override) | **absent** (no verb) |
| status | `capability:service-status` | `systemctl status` ✓ | `launchctl print system/<label>` ✓ | `rc-service <svc> status` ✓ |
| list | `capability:service-list` | `systemctl list-units --all` ✓ | `launchctl list` ✓ | `rc-update show -v` ✓ |
| logs | `capability:service-logs` | `journalctl -u <unit>` ✓ | `log show --predicate …` **partial** | **absent** (system logger) |

**22 present / 3 partial / 4 absent / 1 unconfirmed = 83.3 % implemented.** Negatives carry the
reason; the unconfirmed cell (openrc `reload`) is residue: no captured OpenRC page names a reload
command (the gentoo `rc-service` page only documents `service cmd [...]`). Evidence per cell:
`service.record.evidence[]` (doc pages) and the enumerator catalogue (`E-001..E-045` for
init.services — `systemctl list-units`, `rc-update show -v`, `rc-status`, `launchctl list`/`print`).

### 3.2 Knob operation matrix (28 cells)

| op | capability | sysctl | defaults | proc-sys | modprobe-param | kconfig | nix-option | sysctl.d |
|---|---|---|---|---|---|---|---|---|
| get | `capability:knob-get` | `sysctl <name>` ✓ | `defaults read` ✓ | `cat /proc/sys/…` ✓ | `cat /sys/module/*/parameters/*` ✓ | `.config` symbol ✓ (store) | `nixos-option` ✓ | read `*.conf` ✓ |
| set | `capability:knob-set` | `sysctl -w` ✓ | `defaults write` ✓ | `echo > /proc/sys/…` ✓ | `modprobe <mod> p=v` ✓ | **absent** (compile-time) | `nixos-rebuild switch` ✓ | edit + `sysctl --system` ✓ |
| persist | `capability:knob-persist` | `-p` **partial** | ✓ (write is the record) | **absent** (runtime only) | `options` in modprobe.d ✓ | `.config` ✓ | `configuration.nix` ✓ | ✓ `systemd-sysctl` |
| enumerate | `capability:knob-list` | `sysctl -a` ✓ | `defaults domains` ✓ | `find /proc/sys` ✓ | `systool`/sysfs ✓ | Kconfig db ✓ | `nixos-option -r` ✓ | `ls /etc/sysctl.d/*.conf` ✓ |

**25 present / 1 partial / 2 absent = 92.9 % implemented.** Levels: **L2 23, L1 3, L0 2**
(knob families with a documented persistence/config file are L2; proc-sys is L1 — runtime
interface only). `configured_by` claims carry the surface files per family.

### 3.3 Domains from SYSTEM-correspondence (8 domains, 23 classes, 30 candidates)

| domain | classes | candidates | designed | partial | unknown | family counterparts (systemd / openrc / macOS) |
|---|---|---|---|---|---|---|
| identity | 4 | 5 | 2 | 3 | 0 | useradd,usermod,groupadd,passwd,getent / same / dscl,dseditgroup,sysadminctl,passwd |
| storage | 3 | 5 | 2 | 3 | 0 | mount,findmnt,lsblk,blkid,df / same / diskutil,hdiutil |
| network | 4 | 5 | 0 | 5 | 0 | ip,ss,resolvectl,networkctl / ip,ss / ifconfig,netstat,route,scutil,networksetup |
| firewall | 3 | 4 | 0 | 3 | 1 | nft,iptables,ufw,firewall-cmd,auditctl / iptables,nft / pfctl,socketfilterfw |
| scheduling | 1 | 1 | 0 | 1 | 0 | crontab,at,systemd-run,list-timers / crontab,at / crontab,at,launchctl |
| logging | 2 | 3 | 0 | 3 | 0 | journalctl,logger,dmesg / logger,rsyslogd / log,logger |
| time | 2 | 3 | 1 | 2 | 0 | timedatectl,date,chronyd,localectl / date,chronyd / date,systemsetup |
| boot | 4 | 4 | 0 | 4 | 0 | grub-mkconfig,efibootmgr,bootctl,dracut / grub-mkconfig,efibootmgr / nvram,bless,csrutil,kmutil |

Designed candidates: `capability:block-device-list`, `current-user`, `date-time`,
`disk-free-space`, `env-vars`, `kernel-module-list` (alias → `kernel-module-control`),
`user-list` (alias → `list-users`), `system-knob` (alias → `knob-get`), plus
`capability:network-interface` → `net-interface-config`. Partial candidates name the build list:
`mount-list`, `route-list`, `dns-config`, `socket-list`, `firewall-rules`, `auth-config`,
`schedule-list`, `log-config`, `boot-config`, `secure-boot-state`, `resource-limits` (from
runtime.limits, not in a named domain here) … **1 unknown**: `capability:mac-policy` (policy.mac
is "unknown" in the correspondence). Each class record carries enumerator counts/ids, the families
that enumerators cover and a group level (`L1` when an enumerator exists for the group, else
`unknown`).

---

## 4. Residue (enumerated, not dropped)

- **Program candidate pairs not owned by a class (382 pairs, 6,746 occurrences)** — the top 25 are
  in the JSON. The biggest clusters are unowned objects: `list:unspecified` 374, `check:file` 306,
  `create:text` 188, `set:file` 150, `show-config:text` 154, `create:process` 120, `start:user`
  101, `upload:device` 105. They are the **next class candidates** (e.g. `check:file` →
  `capability:verify-file`; `set:file` → `capability:set-file-attribute`; `upload:device` →
  `capability:update-firmware`).
- **Phrases with no recognised verb (12,886)** — of which **4,381 are the same broken capture**
  (`timeout: the monitored command dumped core.`), 180 × "Send control commands to or query the
  login manager." (loginctl's generic short), and the rest noun-only or library-name summaries.
- **Sub-command nodes without a short (3,606)** — no candidate; counted in the universe.
- **System residue**: 1 unconfirmed service cell (openrc `reload`); 0 unconfirmed knob cells;
  1 unknown domain candidate (`mac-policy`); 20 partial domain candidates.
- **L3 not evaluated** for either landscape (no observed configuration record attributes a set
  value to a capability).

---

## 5. Development + engine plan (not built)

`CAPCENSUS-plan-2R75.json`: **16 development verbs** (`compile-source-file`,
`link-object-files`, `archive-object-files`, `run-tests`, `lint-source`, `format-source`,
`debug-program`, `profile-program`, `package-build`, `sign-artifact`, `version-control-commit`,
`-diff`, `-branch`, `-merge`, `-push`, `-fetch`) with their counterpart tools present in the dev
card store (32 of the listed tools; git's 5,025 dev sub-command nodes already in the ledger) and
**9 engine verbs** (`query-graph`, `resolve-intent`, `route-task`, `explain-claim`, `trace-chain`,
`diff-snapshots`, `assemble-card`, `validate-ledger`, `stats-ledger` — 2 marked implemented from
`claims/cli.py`). Next builder: the same `extract()` over `data/cards-development` and the dev
sub-command nodes; protocol 23 `subcommands[]` is already in place (2-R74).

---

## 6. Data-quality findings met while building

1. **4,381 card synopses are the capture-failure message** `timeout: the monitored command dumped
   core.` (and 1,491 are empty or "No help available") — the cards' `has_summary` for failed
   captures is the harness message, not the NAME line. These inflate the "no verb" universe; a
   cards-store fix is a separate task. **Fixed in 2-R76** (`2-R76-capture-failure-scrub.md`): the
   four stores + ledger re-migrated, no-verb phrases 12,886 → 8,500, residue 6,746 → 6,745.
2. **`loginctl`'s short is its generic tagline** ("Send control commands to or query the login
   manager.") on every sub-command node (180 phrases) — the sub-command capture returned the
   parent description.
3. **busybox / coreutils applets appear as sub-command nodes** of `busybox` / `coreutils` with the
   applet help as `short` (e.g. `busybox grep`), so their candidates are counted under the
   multi-call binary as well as under the standalone program on families that ship both.
4. **alpine's docs store is partial** (no `rc-service` / `rc-update` pages): the openrc group is
   confirmed against the gentoo pages plus the gentoo/alpine enumerators; that is why openrc
   `reload` stayed unconfirmed.
5. **Correspondence names drift from the curated 89** (`capability:network-interface` vs
   `net-interface-config`; `capability:process-list` vs `list-processes`): 5 aliases recorded in
   `ALIASES`, the rest kept as candidates.
6. **kconfig has no runtime setter** (absent, compile-time) and **proc-sys has no persistence**
   (absent) — the two knob negatives.
7. **launchd's captured page is the classic `load`/`unload` style**: `bootstrap`/`bootout`/
   `kickstart` are not in the captured `launchctl(1)`, so restart is a `load`+`unload`
   composition marked partial, not the modern `kickstart -k`.

---

## 7. Verification

- Builders deterministic; re-run produces the same JSON (same class/member counts; file sha
  changes only on time fields — re-run `claims/migrate_capcensus.py --reset` after a rebuild).
- `migrate_capcensus.py`: 8,514 claims written in 9.9 s, `validate_new`: 8,514 scanned, 0 errors
  (predicate/vtype, subject grammar, claim_id recompute, anchor file exists); second run added 0.
- Queries: `python3 claims/cli.py query --subject capability:print-file --predicate provides_op`
  returns members; `--predicate no_equivalent --source capability-census` returns the 25
  negatives; `--predicate level_of` the per-family levels.
- Build cost: programs 16.7 s (35k ledger slices), system 0.2 s, plan 3 s; no model, no VM;
  memory pressure of the background card produce run was not disturbed.

## 8. Limits

- The classification is **lexical-first** (verb + object lexicon, curated table): it is a census
  device, not a semantic classifier; 40 % of candidates and 43 % of phrases stay residue and are
  enumerated. `print-file` is broad (it absorbs "list/print/display … file") — the pairs are in
  the JSON so the boundary can be narrowed in a later pass.
- Levels are L1/L2 from card records; **L3 is not evaluated**.
- 3,606 sub-command nodes have no `short` and so no candidate (protocol 34 §4.2: no confirmation
  from prose only).
- Domain candidates are enumerated from the correspondence text; the 8 domains' classes are 23 of
  the 51 catalogue classes (the rest are kernel/device/registry/packages/cloud/crypto/virt/power/
  macOS classes, already accounted elsewhere).
- 20 partial domain candidates have no designed class yet (the 2-R76 build list).
- System matrices are per **family group** (systemd = 6 families, openrc = 2, launchd = 1), not
  per host; L3 per host was not attempted.

## 9. What 2-R76 builds

1. The 20 partial domain candidates as designed classes (mount-list, route-list, dns-config,
   socket-list, firewall-rules, auth-config, schedule-list, log-config, boot-config,
   secure-boot-state, volume-snapshot, file-xattr, privilege-rules, directory-binding, etc.) with
   their verb × object and per-family forms, reusing the enumerator catalogue as evidence.
2. The top residue program pairs as new classes (`check:file`, `set:file`, `upload:device`,
   `start:user`, `create:text`) and a second pass over the 4,381 contaminated synopses after the
   cards-store fix.
3. The development census (16 planned verbs) and the engine census (9 verbs).
4. Routine binding (protocol 34 §8): `capability has_routine routine:<rid>` for the classes that
   have a routine.

## 10. Files

- **New:** `probes/capabilities/capcensus_src.py`; `probes/capabilities/capcensus_programs.py`;
  `probes/capabilities/capcensus_system.py`; `probes/capabilities/capcensus_plan.py`;
  `claims/migrate_capcensus.py`; `docs/2-research/data/program-surface/CAPCENSUS-programs.json`;
  `CAPCENSUS-system.json`; `CAPCENSUS-plan-2R75.json`; `CAPCENSUS-report-2R75.json`;
  `docs/2-research/2-R75-capability-census.md`.
- **Modified:** `docs/3-implementation/34-capability-accounting-protocol.md` (§6 table statuses +
  §11 built-instance note).
- **Ledger (git-ignored):** `data/claims/capability-census/2026-12-27.jsonl` (8,514 claims),
  `data/claims/claims.db`.
