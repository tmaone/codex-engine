# 2-R73 — Capability accounting across all landscapes: protocol 34 v0.1 + the package-manager operation matrix

| Field | Value |
|---|---|
| **Item** | Task 2-R73 (single) — the universal capability layer: protocol 34 (record, L0–L3 levels, predicates, per-landscape domains, derivation, census, routine binding) + the first complete built instance: the package-manager operation matrix (20 operations × 10 manager families = 200 cells) as JSON + claims; protocol 23 amendment proposal for `subcommands[]`; the per-landscape census plan |
| **Status** | **complete** — protocol 34 written (draft v0.1); matrix built from evidence (200 cells, 129 present / 49 partial / 22 absent, 8 unconfirmed residue); 1,532 claims in the ledger (`capability-ops/2026-12-26`, T5, validates 0 errors, idempotent); protocol 23 §2.16 amendment text proposed (not built, 2-R74); local compute light (no model, no VM; two Python scripts, 0.3 s + 7.7 s) |
| **Basis** | protocol `31` (capability & normalization), `25` (config state layers), `29` (routines), `30` (artifacts), `33` (system-surface exhaustiveness), `28` (claims ledger), `23` (cards), `2-R51` (CAP classes), `2-R62` (61 manager tools, configs, packages), `2-R64`/`2-R65` (SYSTEM catalogue), `2-R72` (atomic claims, abstention) |
| **Artifacts** | `docs/3-implementation/34-capability-accounting-protocol.md`; `docs/3-implementation/23-…` §2.16 (amendment); `docs/2-research/data/program-surface/CAPOP-managers.json` (schema `capop-v1`, 405 KB); `CAPOP-report-2R73.json`; `probes/capabilities/capop_matrix_src.py` (T5 candidate matrix), `probes/capabilities/capop_managers.py` (builder); `claims/migrate_capop.py` (migrator, `--reset`, `--check`); predicate registration `claims/claimlib.py` (origin `p34`) |
| **Ledger** | source `capability-ops`, release `2026-12-26`, tier **T5** (curated + mapped from the captured stores), 1,532 claims, 0 validation errors (schema, vtype, subject grammar, claim_id recompute, anchors), second run adds 0 |
| **Date** | 2026-12-26 |

---

## 1. Verdict

**1. Protocol 34 v0.1 exists and is the universal capability layer the brief asks for.** A
capability is `verb × object` with a record (`capability:<verb>-<object>`, definition,
preconditions, effects {state, artifacts}, configuration surface {keys, files, env}, level per
family×host, equivalents full|partial + delta, evidence tier, routine binding, member ops per
family). Eight new predicates (`provides_op`, `via_subcommand`, `uses_option`, `configured_by`,
`acts_on`, `requires_privilege`, `has_effect`, `level_of`) join the existing `equivalent_to`,
`no_equivalent`, `requires`, `has_label`, `has_description`, `has_effect`; subjects keep the
protocol 31 `capability:<kebab>` form. Five domains are defined (programs / development /
system / packages / engine) with their derivation evidence and the census (protocol 33 standard:
universe → designed → covered → residue + negatives + level census + field completeness).

**2. The first built instance is the package-manager matrix — the hardest one.** 20 operations ×
10 manager families = **200 cells**; **178 implement it** (129 present + 49 partial), 22 absent
(recorded as negatives), **8 candidates unconfirmed** (kept as residue, not coverage). Every
cell carries: form, tool, token, kind, key options (resolved forms), non-interactive flag,
dry-run flag, privilege, preconditions, effects, exit semantics, configuration surface,
level per host, evidence anchors. **2,288 of 2,800 field slots filled (81.7 %)**; of the 178
implemented cells 177 carry a form, 52 a resolved dry-run flag, 23 a resolved non-interactive
flag, 64 key options.

**3. Claims:** 1,532 in `capability-ops/2026-12-26` (T5): `provides_op` 178, `via_subcommand`
172, `uses_option` 166, `configured_by` 178, `requires_privilege` 178, `requires` 178,
`level_of` 223, `equivalent_to` 158, `no_equivalent` 22, `has_effect` 20, `acts_on` 20,
`has_label` 20, `has_description` 20. All queryable now:
`python3 claims/cli.py query --subject capability:install-package --predicate provides_op`.

**4. Sub-command cards are proposed (protocol 23 §2.16), not built.** `subcommands[]` =
`{name, short, options[], aliases[]?, arguments[]?, depth, parent?, source, provenance}`; the
captured material is there (3,356 program nodes, 4,587 development nodes; git 1,426 per-family
nodes); `2-R74` builds it. **The brief's counts (2,822 depth-1 / 174 depth-2; git 1,198) were
not reproduced under the conventions tried** — see §6.

---

## 2. The matrix

Operations (capability ids in the `capability:<verb>-<object>` form):

| op | capability | op | capability |
|---|---|---|---|
| search | `capability:search-package` | clean-cache | `capability:clean-package-cache` |
| info | `capability:describe-package` | verify | `capability:verify-package-integrity` |
| install | `capability:install-package` | hold-pin | `capability:hold-package` |
| remove | `capability:remove-package` | history | `capability:package-history` |
| upgrade-all | `capability:upgrade-all-packages` | why-owner | `capability:explain-package-reason` |
| upgrade-one | `capability:upgrade-package` | files-owned | `capability:list-package-files` |
| list-installed | `capability:list-installed-packages` | autoremove | `capability:autoremove-orphans` |
| add-repo | `capability:add-package-repository` | build-from-source | `capability:build-package-from-source` |
| remove-repo | `capability:remove-package-repository` | rollback | `capability:rollback-package-transaction` |
| refresh-index | `capability:refresh-package-index` | export-import | `capability:export-import-package-set` |

Families (rows): apt/apt-get (ubuntu, debian; helpers apt, apt-cache, apt-mark, dpkg,
dpkg-query), dpkg (ubuntu, debian), dnf5 (fedora; helpers dnf, microdnf, rpm), rpm (fedora,
opensuse), pacman (arch; makepkg, repo-add, pacman-key), zypper (opensuse), emerge (gentoo;
equery, eclean, eselect, ebuild, portageq, qlist), nix-env/nixos-rebuild (nixos; nix, nix-store,
nix-channel, nix-collect-garbage, nix-build, nix-shell), apk (alpine), brew (macos).

Per manager (20 cells each):

| manager | hosts | present | partial | absent | unconfirmed | L3 | L2 | L1 | L0 |
|---|---|---|---|---|---|---|---|---|---|
| apt | ubuntu+debian | 17 | 3 | 0 | 0 | 20 | 0 | 0 | 0 |
| dpkg | ubuntu+debian | 8 | 6 | 6 | 1 | 13 | 0 | 1 | 6 |
| dnf | fedora | 17 | 3 | 0 | 0 | 20 | 0 | 0 | 0 |
| rpm | fedora+opensuse | 5 | 6 | 9 | 0 | 0 | 11 | 0 | 9 |
| pacman | arch | 14 | 6 | 0 | 2 | 9 | 0 | 11 | 0 |
| zypper | opensuse | 15 | 5 | 0 | 0 | 6 | 14 | 0 | 0 |
| emerge | gentoo | 10 | 8 | 2 | 5 | 13 | 0 | 5 | 2 |
| nix | nixos | 17 | 3 | 0 | 0 | 20 | 0 | 0 | 0 |
| apk | alpine | 10 | 7 | 3 | 0 | 8 | 0 | 9 | 3 |
| brew | macos | 16 | 2 | 2 | 0 | 18 | 0 | 0 | 2 |

Per operation (10 manager families each):

| op | present | partial | absent | unconfirmed | | op | present | partial | absent | unconfirmed |
|---|---|---|---|---|---|---|---|---|---|---|
| search | 8 | 2 | 0 | 0 | | clean-cache | 8 | 0 | 2 | 0 |
| info | 8 | 2 | 0 | 0 | | verify | 7 | 2 | 1 | 0 |
| install | 9 | 1 | 0 | 0 | | hold-pin | 5 | 4 | 1 | 2 |
| remove | 9 | 1 | 0 | 0 | | history | 3 | 4 | 3 | 2 |
| upgrade-all | 8 | 0 | 2 | 0 | | why-owner | 1 | 9 | 0 | 0 |
| upgrade-one | 8 | 2 | 0 | 0 | | files-owned | 9 | 1 | 0 | 1 |
| list-installed | 10 | 0 | 0 | 1 | | autoremove | 7 | 0 | 3 | 0 |
| add-repo | 4 | 4 | 2 | 1 | | build-from-source | 5 | 3 | 2 | 0 |
| remove-repo | 4 | 4 | 2 | 1 | | rollback | 3 | 5 | 2 | 0 |
| refresh-index | 8 | 0 | 2 | 0 | | export-import | 5 | 5 | 0 | 0 |

### 2.1 How a cell was made (evidence → candidate → confirmation → cell → level)

1. **Candidate matrix** (`capop_matrix_src.py`, T5): per manager × op a row: tool, form, token,
   kind, key options, non-interactive / dry-run candidates, privilege, status, check, note.
2. **Confirmation** against captured evidence, in order: help command list (`token   desc`), bare
   command list / usage line, option forms (card → docs → help parse → sub-command help parse),
   docs synopsis, sub-command capture, docs FILES / observed config (config/file kinds), docs
   prose (only where the row asks). Confirmed: **help 85, option 55, synopsis 7, files 3,
   observed 6, description 8, usage 6 = 170**; negatives 22; unconfirmed 8.
   Example — `apt:install`: `apt-get install <pkg>`, token `install` confirmed by the help
   command list, 4 key options resolved to card forms (`--no-install-recommends`,
   `--download-only`, `--reinstall`, `--only-upgrade`), non-interactive `--yes`, dry-run
   `--simulate`, privilege root, 8 keys (`APT::Install-Recommends` …), 10 files, env
   `APT_CONFIG`, `DEBIAN_FRONTEND`, L3 on ubuntu and debian (26 / 22 observed `/etc/apt`,
   `/etc/dpkg` entries).
3. **Option resolution**: candidates are matched against the forms the card, docs page, help
   capture and sub-command help actually hold. 8 candidates stayed unresolved (`showhold`,
   `unhold`, `--preserve-installed`, `--out-path`, `--installed`, `clean`, `--greedy`,
   `--prune=all` — sub-verbs or options not in the captures) and one family of dry-run
   candidates (apk `--simulate`; apk ships no man page and its `--help` lists commands only).
4. **Config surface** per cell: curated knob→op applicability (`applies_to`) + docs FILES /
   ENVIRONMENT + `Configuration Item:` phrases (25 in apt-get) + observed entries of the host
   snapshot under the family's prefixes.
5. **Level** (protocol 34 §3): L0 absent / L1 unlocked (confirmed form) / L2 configurable
   (an applicable declared knob exists) / L3 configured (observed config record on the host).
6. **Equivalence**: per op the canonical implementation = first present+confirmed family
   (`apt`, `apt`/`pacman`…); every other family gets `equivalent_to` full (present+confirmed) or
   partial, with the delta (the cell note); absent families get `no_equivalent`.

### 2.2 Level census (per capability, families at L0–L3)

| op | L0 | L1 | L2 | L3 |
|---|---|---|---|---|
| `capability:search-package` | 0 | 0 | 1 | 9 |
| `capability:describe-package` | 0 | 2 | 2 | 6 |
| `capability:install-package` | 0 | 0 | 1 | 9 |
| `capability:remove-package` | 0 | 0 | 2 | 8 |
| `capability:upgrade-all-packages` | 2 | 1 | 0 | 7 |
| `capability:upgrade-package` | 0 | 2 | 2 | 6 |
| `capability:list-installed-packages` | 0 | 3 | 2 | 5 |
| `capability:add-package-repository` | 2 | 1 | 0 | 7 |
| `capability:remove-package-repository` | 2 | 1 | 0 | 7 |
| `capability:refresh-package-index` | 2 | 0 | 0 | 8 |
| `capability:clean-package-cache` | 2 | 1 | 1 | 6 |
| `capability:verify-package-integrity` | 1 | 2 | 2 | 5 |
| `capability:hold-package` | 1 | 2 | 1 | 6 |
| `capability:package-history` | 3 | 2 | 1 | 4 |
| `capability:explain-package-reason` | 0 | 2 | 2 | 6 |
| `capability:list-package-files` | 0 | 3 | 2 | 5 |
| `capability:autoremove-orphans` | 3 | 1 | 1 | 5 |
| `capability:build-package-from-source` | 2 | 0 | 1 | 7 |
| `capability:rollback-package-transaction` | 2 | 2 | 2 | 4 |
| `capability:export-import-package-set` | 0 | 1 | 2 | 7 |

Level examples: `capability:install-package` — apt L3 / dnf L3 / nix L3 / brew L3 / apk L3 /
pacman L3 / emerge L3 / zypper L3, rpm L2 (no `/etc/rpm` on the host; partial cell), none L0/L1.
`capability:rollback-package-transaction` — L3 on apt (`apt history-undo`), dnf (`history
undo`), nix (generations), nixos-rebuild `--rollback`; L2 on rpm/zypper/apk (downgrade by
`--oldpackage` / pinned version), pacman (`-U` from cache); L0 on emerge and brew.
`capability:package-history` — `apt history-list` (L3), dnf history (L3), nix-env
`--list-generations` (L3), zypper (L2: log file documented, no verb), pacman/dpkg (L1: log file
only), emerge (L1 log), rpm/apk/brew L0.

### 2.3 Field completeness (cells × fields)

| field | filled / 200 | note |
|---|---|---|
| form | 177 | the 22 absent cells + 1 present cell without a form string |
| tool | 200 | |
| token / kind | 172 / 200 | token null where the op is the tool's default action (`emerge <atom>`) |
| key options | 64 | resolved forms; the rest of the curated rows carry no key-option candidate |
| non-interactive flag | 23 | `--yes` (apt), `--assumeyes` (dnf), `--noconfirm` (pacman), `--non-interactive` (zypper); dpkg/rpm/emerge/nix/apk/brew: none needed or interactive by default |
| dry-run flag | 52 | `--simulate` apt, `--no-act` dpkg, `--assumeno` dnf, `--test` rpm, `--print` pacman, `--dry-run` zypper/apk(planned)/nix/brew, `--pretend` emerge |
| privilege | 200 | root / user / root\|user (first host's reference) |
| preconditions | 200 | present (host snapshot), privilege, network, config (op semantics, derived) |
| effects | 200 | derived per op (state[], artifacts[]) |
| exit semantics | 200 | **curated T5**: the docs store captures no EXIT STATUS section for the manager pages (1 of 24 mentions exit status, in prose) |
| configuration surface | 200 | keys/files/env, resolved + curated applicability |
| level | 200 | per host |
| evidence | 200 | anchor list: docs page sha, help capture, card sha, sub-command nodes, observed config entries |
| **total** | **2,288 / 2,800 = 81.7 %** | |

---

## 3. Residue

- **Unconfirmed candidates (8 of 200)** — kept as residue, level forced to L1-at-most:
  `dpkg:history` and `pacman:history` (log files `/var/log/dpkg.log`, `/var/log/pacman.log` not
  in the captured FILES — the docs store has no FILES block for those pages); `pacman:hold-pin`
  (`IgnorePkg` not in the captured pacman page or pacman.conf(5) — that page has no doc record);
  `emerge:list-installed` (equery `list` is a positional module, not in the capture);
  `emerge:add-repo` / `emerge:remove-repo` (eselect `repository` module not in the eselect
  page); `emerge:hold-pin` (`package.mask` lives in portage(5), a man5 page the emerge builder
  does not consult — it is present in `data/docs/gentoo/5/portage.json`); `emerge:files-owned`
  (equery `belongs` / `files`).
- **Absent cells (22)** — negatives with reasons: dpkg 6 (upgrade-all, add-repo, remove-repo,
  refresh-index, clean-cache, autoremove), rpm 9 (upgrade-all, add-repo, remove-repo,
  refresh-index, clean-cache, hold-pin, history, autoremove, build-from-source), emerge 2
  (verify, rollback), apk 3 (history, autoremove, build-from-source), brew 2 (history,
  rollback). Each says *why* (no verb in the tool, the family answer is another manager
  family, not captured).
- **Unresolved option candidates (8)** and **1 dry-run candidate family** (apk `--simulate`):
  the option surface of apk and of the low-level tools is not in the captures (apk ships no man
  page, its `--help` lists commands only; the sub-verbs of apt-mark and apk `cache clean` have no
  capture).
- **Key options empty on 114 of 178 implemented cells** — the curated key-option list was filled
  for the operation-heavy cells; the rest have privilege/flags/effects but no curated key option.
- **Curated fields**: exit semantics (all 200), effects (all 200, derived from op semantics),
  preconditions network/config (op semantics), knob→op applicability, and the T5 candidate rows
  themselves. These are marked `curated`/`derived` in the cell and the claim qualifiers.

### 3.1 Data-quality findings met while building (tasks for later)

1. **nix-* cards carry nix-env's option set.** `nix`, `nix-store`, `nix-channel`,
   `nix-collect-garbage` cards each hold the same 16 options (`--set-flag`,
   `--delete-generations`, `--dump-db` …) which belong to `nix-env`; their docs pages have 0
   options while the synopses list the real operations (`nix-store operation …`). Do not trust
   the option set of those four cards.
2. **pacman's card includes makepkg options** (`--cleanbuild`, `--syncdeps`, `--nobuild`,
   `--geninteg` …) beside pacman's own 60 — the shared `PKGBUILD`/makepkg vocabulary leaked into
   the pacman card.
3. **Manager cards hold (almost) no `config_files[]` / `env_vars[]`** (apt-get card: 0 and 0;
   its doc page lists 8 files). The 2-R41 "634 cards with env vars" do not include the package
   managers; the config surface here comes from docs FILES/ENVIRONMENT + observed entries.
4. **The docs store captures no EXIT STATUS** for the manager pages (apt-get has one; 1/24
   prose hit). Exit semantics is curated in this round.
5. **Protocol 23 cards have no `subcommands`** in any manager card (`card_baseline.subcommands:
   null` in `managers.json`); the captures exist (684 rows, 7 manager tools) but are not cards.

---

## 4. Per-landscape census plan (protocol 34 §5; what each builder must enumerate)

| landscape | universe (candidates to enumerate) | designed (capability ids) | covered today | next step |
|---|---|---|---|---|
| **packages** | 61 manager tools in the 8 VM snapshots + brew = 62; 10 manager families × 20 ops = 200 cells | 20 | **200 cells (this round)** | 62 tools as rows; helper tools individually; sub-verbs (dnf5 `config-manager addrepo`, `history undo`) |
| **programs** | 9 snapshots, **12,877 program records** (ubuntu 1,777, fedora 2,146, arch 1,781, opensuse 1,507, nixos 1,048, gentoo 1,525, debian 933, alpine 594, macOS 1,566); 3,356 sub-command nodes (3,053 depth-1 / 303 depth-2), union 2,137; 204 programs with nodes | not yet | 0 | candidates = synopsis verbs + option clusters (`grep`/`find`/`tar`/`curl` clusters); confirmation against the same sources |
| **development** | 9 snapshots, **13,586 program records**; 4,587 sub-command nodes (4,181 / 406), union 2,052; git 1,426 | 8–12 toolchain verbs drafted (compile, link, test, lint, format, debug, package + vcs: commit, diff, branch, merge, push) | 0 | the `subcommands[]` cards (2-R74) first, then the toolchain verb set from compiler/build/test tool synopses |
| **system** | 51 classes, 452 enumerators (`SYSTEM-catalogue.json`); unit types 10 (systemd service/socket/timer/target/mount/automount/swap/path/scope/slice) + launchd + OpenRC; 3 service managers | ≈ 25 (7 service actions, 3 knob ops, identity 4, storage 3, network 3, firewall 1, scheduling 1, logging 1, time 1, boot 1) | 0 | extract the action vocabularies (`systemctl --help`, `launchctl help`, `rc-service`) and the knob taxonomies (protocol 25 §3.1) into the same builder shape |
| **engine** | the repo CLIs and protocol catalogues: claims CLI verbs (`add`, `query`, `stats`, `validate`), 39 claimlib predicates, 16 subject classes, graph query catalogue (24), resolver rules (31 §7) | 5 (query-graph, resolve-intent, explain-claim, trace-chain, diff-snapshots) | 0 | one small JSON + claims; wait for the graph query layer |

Census fields per landscape: universe → designed → covered → residue (unconfirmed, unresolved,
absent) → negatives → level census → field completeness (protocol 34 §5).

---

## 5. Protocol 23 amendment (proposed) and what 2-R74 builds

Text added as **§2.16** of protocol 23 (additive, `subcommands[]`, schema 1.x; marked PROPOSED,
not built):

```
subcommands[] = [{name, short, options[], aliases[]?, arguments[]?, depth, parent?, source,
                  provenance, confidence, field_provenance}]
```

- `name` the sub-command word, `short` the one-line description exactly as captured, `options[]`
  the sub-command's own options in the §2.7 record shape (globals stay top-level and are
  referenced).
- G5 extends to a per-node check: every `subcommands[].name` must appear in the help command
  list or the docs synopsis (protocol 34 §4.2 confirmation).
- Cards without a capture keep `subcommands: []`; the capability layer links through
  `via_subcommand` (candidate → tool + token + kind), so a sub-command card needs no capability
  id.

**Captured material (measured):** programs 3,356 nodes (3,053 depth-1 / 303 depth-2; union
2,137); development 4,587 (4,181 / 406; union 2,052); git 1,426 per-family nodes (1,370 / 56),
185 distinct depth-1 names, 1,059 nodes with rc-0 help; package managers 684 rows over 7 tools
(dnf5 68 nodes, microdnf 68, apt-mark 8, apt-cache 7, apt-config 2, eclean 2, portageq 1).
**The brief's 2,822 / 174 and git 1,198 were not reproduced** under the conventions tried
(unique (program, path) per family; union; rc-0 only; `--help` only): the closest are 3,053 /
303 all-nodes and 2,432 / 176 rc-0-only. The report JSON records the convention used.

**2-R74 needs:** (1) per-node rc-0 help text — available for 1,449 of 2,137 union program nodes
and 1,059 git nodes; (2) the option/token parser used here (line-start option regex with `, `
aliases and `=ARG`/`[ARG]` suffix) + §2.7 label-map and value-kind mapping; (3) parent card id
and family snapshot; (4) T7 carapace/fig descriptions for `short` where the capture has none;
(5) G5 per-node gate + `coverage.subhelp` counts. Estimated 2,500–2,900 depth-1 cards,
200–300 depth-2.

---

## 6. Verification

- Builder re-run: deterministic (same 200 cells; 0.34 s). Claims re-run: added 0, duplicates
  1,533 → idempotent. `validate_new`: 1,532 claims scanned, 0 errors (subject grammar, vtype,
  claim_id recompute, anchor file exists, single `claimlib` ontology with the `p34` predicates).
- `claimlib` change is additive: 8 predicates registered (`p34`); existing predicates untouched.
- `python3 claims/cli.py query --subject capability:install-package --predicate provides_op`
  returns 10 provider records; `--predicate level_of --source capability-ops` returns the
  per-host levels.
- No model, no VM, no large pandas: two scripts, the ledger append 7.7 s. Disk 70 GiB free;
  the memory pressure of the background card marathon was not disturbed.

## 7. Limits

- Level L2/L3 rest on a curated knob→op applicability table (T5, per manager, in the store);
  a knob that no curated row maps to an op does not lift the level.
- The matrix is per manager **family** (10); the 61 manager tools are not 61 rows (helpers are
  the tool of the cell they serve).
- Effects and preconditions network/config are derived from op semantics (curated), not parsed.
- Exit semantics curated (no EXIT STATUS in the docs store).
- Unconfirmed 8, unresolved option candidates 8, key options on 64 of 178 implemented cells.
- programs / development / system / engine: domains and census plan only, no builder.
- Re-running the builder changes the matrix JSON's sha → re-run `claims/migrate_capop.py
  --reset` to re-anchor (documented in the script).

## 8. Files

- **New:** `docs/3-implementation/34-capability-accounting-protocol.md`;
  `docs/2-research/2-R73-capability-accounting.md`;
  `docs/2-research/data/program-surface/CAPOP-managers.json`;
  `docs/2-research/data/program-surface/CAPOP-report-2R73.json`;
  `probes/capabilities/capop_matrix_src.py`; `probes/capabilities/capop_managers.py`;
  `claims/migrate_capop.py`.
- **Modified:** `docs/3-implementation/23-program-card-expression-protocol.md` (§2.16 proposed
  amendment); `claims/claimlib.py` (8 `p34` predicates).
- **Ledger (git-ignored):** `data/claims/capability-ops/2026-12-26.jsonl` (1,532 claims),
  `data/claims/claims.db` rows.
