# 2-R52 — VM snapshot pipeline pilot (Ubuntu 26.04): native Lima VM replaces the container snapshot

| Field | Value |
|---|---|
| **Item** | Task 2-R52 — build `harvest/vm/` (protocol 32 §4) and run it end to end for **Ubuntu 26.04**: pin → create → provision → capture → organize → verify → trim; cards + docs parser on the VM snapshot |
| **Status** | **complete** — pipeline works end to end; VM snapshot `data/programs/ubuntu-26.04-arm64-2026-12-26/` verified **13/13** protocol-32 §5 checks (superset of the container snapshot, 4 documented removals, 0 leaks); trim 5.1G → 4.8G; VM left stopped for iteration; container layers untouched |
| **Basis** | protocol `32` v0.1 (commit f8eeef3), `22` (dataset), `25` (state), `27` (docs); container snapshot `ubuntu-26.04-arm64-2026-12-23` (695 programs) as the comparison; `2-R48` dev seed rules; `2-R49` OS-services layer |
| **Host** | macOS 27.3.1 arm64 · limactl 2.3.2 · `vmType: vz` (Apple Virtualization) · 4 vCPU / 4 GiB / 28 GiB sparse disk · no host mounts, no GUI, no containerd |
| **Artifacts** | code `harvest/vm/{vmrun,pin,update_pin,create,provision,capture,organize,verify,trim,retire}.sh` + `vmpin.py, lima_yaml.py, vmframe.py, vmreport.py, verify_vm.py, vmsanitize.py, vmlib.sh, vm_common.sh, in_vm_provision.sh, in_vm_align.sh, in_vm_capture.sh, in_vm_extra.sh, in_vm_system.sh` + `pins.json, removals.json, README.md`; JSON `data/vm/{provision,capture,verify,trim,reboot-check}-ubuntu-26.04.json`, `data/vm/cards-vm-check.json` and `docs/2-research/data/program-surface/VM-{pin,provision,capture,verify,trim,docs-parse}.json`; snapshot (git-ignored) + isolated card/doc stores `data/cards-vm`, `data/docs-vm` |

---

## 1. Verdict

**1. The VM pipeline works end to end for Ubuntu 26.04, and the VM snapshot is a strict superset of
the container snapshot with no loss.** `sh harvest/vm/vmrun.sh ubuntu-26.04 all` (or the nine stages
one by one) pins the image, creates the Lima VM, provisions it, captures, organizes, verifies and
trims it: **13/13** checks pass — programs **1,777** vs 695 (0 lost, 4 documented container-image
removals, +1,086 new), man pages **7,450** vs 5,355 (0 lost, +2,095), services **433** vs 19,
`/etc` entries **1,455** vs 127, cards **1,777** valid (0 invalid), docs parse **7,450 records /
0 errors**. The one leak the verify found (guest SSH host private keys inside the `/etc` tar) was
fixed with a sanitizer and re-verified clean.

**2. What the VM adds is the whole system layer the container could only stub** — booted `systemd`
as PID 1 (`systemd 259`, `is-system-running` recorded, 385 unit files listed, real `systemctl show`
samples, 452-line `list-unit-files`), a real kernel (`7.0.0-48-generic`, `/proc/cmdline`
`BOOT_IMAGE=/vmlinuz-7.0.0-48-generic root=LABEL=cloudimg-rootfs …`, `sysctl -a` **1,163 keys**,
111 loaded modules, 19 modprobe files, 265 udev rules), the full `/etc` tree (1,455 entries, 891
files, 564 symlinks, 9 restricted hash-only), and a nine-area system landscape: state, kernel,
devices (udev DB, 79 sysfs classes), network (netplan/networkd/resolved, 3 interfaces), logging
(journald/rsyslog config + boot log), PAM/login (22 profiles, 51 modules), time/locale
(Europe/Stockholm, 4 locales), package DBs (685 installed, 50 manual, 83,514 archive names),
extra `/etc` tar. Card options rise 9,067 → **27,422**, doc-parsed options 11,318 → **31,600**.

**3. Frame alignment: the cloud image is aligned with the default-release frame — nothing had to be
installed.** As shipped the cloud image carries **670 packages / 5,126 man pages** (docs are NOT
suppressed, unlike the docker image); after frame + doc packages **685 packages / 6,315 pages**; the
container frame (195 packages) is a strict subset → **missing 0, 490 VM-only extras, verdict
`aligned`** (§4). All four doc packages match the container versions (`manpages` 6.17-1,
`manpages-dev` 6.17-1, `manpages-posix(-dev)` 2017a-2build1); `apt-cache pkgnames` 83,514.

**4. Trim is modest but real: 5.1G → 4.8G** (du -sh on `~/.lima/codex-ubuntu-26.04`), `fstrim -av`
discarding **21.6 GiB** of free extents on `/` (687 MiB `/boot`, 91 MiB `/boot/efi`), the sparse raw
disk at **4,938 MiB allocated / 28,672 MiB apparent**. A second fstrim pass reclaimed 4 MiB
(idempotent).

**5. No blockers.** Five operational notes for the next families (§11): the 22-minute serial help
sweep (1,777 × 10 forms) should be parallelised; the sweep pollutes systemd state (probing `lxc`
spawned 15 failed `lxd-installer@*.service` transients → captured `degraded`; after a reboot
`running`, 0 failed) — capture steps are now ordered state-first; credential redaction is part of
organize (`vmsanitize.py`); the `--reinstall` of the base set pulled a newer kernel package
(7.0.0-56); `retire.sh` is implemented but not run (the 22 GB of docker images are untouched).

---

## 2. The pipeline (`harvest/vm/`)

```
harvest/vm/vmrun.sh <family> <stage>     pin | update-pin | create | provision | capture |
                                         organize | verify | trim | retire | all
```

| stage | script(s) | result for Ubuntu 26.04 | wall |
|---|---|---|---|
| pin | `pin.sh` → `vmpin.py` | image resolved from the Lima template (`template-pinned`, aarch64 server release-20261212 + digest), downloaded to `data/vm/images/` (929,249,792 B), sha256 verified, `pins.json` + `VM-pin.json` written | ~1 min |
| create | `create.sh` → `lima_yaml.py` | `limactl create --name codex-ubuntu-26.04 --tty=false --mount-none data/vm/instances/ubuntu-26.04.yaml` (vz, 4 CPU / 4 GiB / 28 GiB, no mounts, no GUI, pinned `file://` image with digest); **boot 9 s** | 6 s |
| provision | `provision.sh` → in-VM `in_vm_provision.sh` (+ `in_vm_align.sh`) | `dpkg.cfg.d/excludes` removed, `apt-get update`, frame + doc packages, `--reinstall` of the 670 as-shipped packages (restores their docs), `mandb`; every apt command + rc + versions logged; frame alignment diffed against the container package DB | 2 min 58 s |
| capture | `capture.sh` → in-VM `in_vm_capture.sh` (+ `extra`, `system`) + in-VM subcommand probe | `in_container.sh` sweep + `os_services_in_container.sh` + VM extras + whole-system landscape; uncapped subcommand pass (depth 2); pulled over scp (no host mounts) | 22 min 11 s in-VM + ~4 min pull/organize/probe |
| organize | `organize.sh` → `organize.py`, `organize_services.py`, `vmsanitize.py`, `vmreport.py` | snapshot layout + `os/services os/etc os/system`, metadata, `os/redacted.json`, `manifest.json` (138,091 files, 617.9 MiB sha256) | 1 min 54 s |
| verify | `verify.sh` → `verify_vm.py` | 13 checks → `data/vm/verify-ubuntu-26.04.json`, exit code | ~2 min 30 s |
| trim | `trim.sh` | `fstrim -av`, stop, sizes → `data/vm/trim-ubuntu-26.04.json` | ~10 s |

Parameterised for the following migrations: `pins.json` holds the per-family plan (template, doc
packages, expected `VERSION_ID`, container snapshot, frame packages); `in_vm_provision.sh` has the
`dpkg` branch implemented and explicit `rpm|pacman|apk|emerge` branches to fill in each family's
task; the capture/organize/verify stages are family-agnostic (they read `cfg.env`).

## 3. Pin and VM definition (protocol 32 §2–§3)

| field | value |
|---|---|
| family / version | `ubuntu-26.04` · Ubuntu 26.04.1 LTS (resolute) · expected `VERSION_ID` 26.04 · **observed 26.04** |
| template | `ubuntu-26.04.yaml` → `_images/ubuntu-26.04` (Lima 2.3.2 templates) |
| image URL | `https://cloud-images.ubuntu.com/releases/resolute/release-20261212/ubuntu-26.04-server-cloudimg-arm64.img` |
| sha256 | `7fd0f52ad740e2ab1b174b3019eded655ed9334a5815098eb0e8c0056b9ee950` (matches the template digest) |
| release / date | `release-20261212` · 2026-12-12 · pinned 2026-12-25 (UTC) · 929,249,792 bytes |
| VM | `vmType: vz`, aarch64, 4 CPU, 4 GiB, 28 GiB sparse, `mounts: null`, `containerd: false`, no GUI, SSH only |
| boot | 9 s to READY · PID 1 `systemd` · 27G root fs · 3,896 MiB RAM |

## 4. Provision and frame alignment

`VM-provision.json`: `packages_before` **670** → `packages_after` **685** (+15); docs pages
**5,126 → 6,315** (+1,189). apt commands recorded (all `rc=0`):

1. `apt-get update`
2. `apt-get install -y --no-install-recommends ubuntu-standard man-db manpages info bash-completion groff`
3. `apt-get install -y --no-install-recommends manpages manpages-dev manpages-posix manpages-posix-dev`
4. `apt-get install -y --no-install-recommends --reinstall <670 as-shipped packages>`
5. `mandb --quiet`

Versions: `manpages` 6.17-1, `manpages-dev` 6.17-1, `manpages-posix` 2017a-2build1,
`manpages-posix-dev` 2017a-2build1 (expected 6.17 / 6.17 / 2017a / 2017a).

**Frame-alignment check (owner rule, in `verify.sh` as `frame_alignment`, table below):**

| step | packages | docs pages | source |
|---|---|---|---|
| as-shipped cloud image (recorded before any install) | **670** | 5,126 (man1 1,272 · man2 862 · man3 2,056 · man4 39 · man5 375 · man6 1 · man7 482 · man8 1,209 · man9 1) | `raw/meta/packages_before.tsv`, `docs_before.tsv` |
| after frame + doc packages | 685 | 6,315 | `raw/meta/packages.tsv`, `docs_after.tsv` |
| container frame (`ubuntu-26.04-arm64-2026-12-23` package DB) | 195 | 5,355 | `os/package-db/packages.tsv` |
| **delta** | **missing 0** (all 195 container-frame packages installed), VM-only extras 490 (kernel, snapd, cloud-init, apparmor, apport, bpftrace, …) | man pages: container 0 missing | `align-before.json` / `align-after.json` |

Rule applied: the cloud image **aligns with the default release** (every container-frame package is
present, the docs suppression file is not in force) → **ok, nothing installed**; the install branch
(`in_vm_align.sh`: `apt-cache show` filter → `apt-get install --no-install-recommends` → re-diff) is
wired for families whose cloud image is thinner. No GUI package, nothing removed. The 490 VM-only
packages are the cloud image's own (kept, listed in `data/vm/provision-ubuntu-26.04.json`
`frame_alignment.after.extra_vm_only_sample`; full diff recomputable from the package DBs).

## 5. Capture (protocol 32 §4)

`in_vm_capture.sh` (root) runs four steps and then the subcommand pass runs in the VM:

1. **`in_container.sh`** — the unchanged container sweep: census of 3,547 binary paths (1,777 unique
   names), dpkg owners, tars of `usr/share/{man,info,doc,help,bash-completion,zsh,fish,doc-base}`,
   package DB + descriptions, 10 help forms per program (1 s timeout, 256 KiB cap, deny list).
   `programs_before.tsv` is replaced by the provision stage's pre-provision census, so
   `programs_added_for_docs` = 29 (the frame's new programs over the cloud image).
2. **`os_services_in_container.sh`** — unit/systemd/preset/network/cron/pam/sudoers/apt/… tars
   (141 dirs, 815 files, 897 symlinks), `systemctl list-unit-files` (452 lines), `list-units`,
   timers, sockets, 6 `systemctl show` samples, `systemd-analyze cat-config` for
   system/journald/logind/user, `unit-paths`, `sysctl -a`, `/proc/cmdline`, udev rules, `/etc` tree
   (root-enabled, shadow hash-only, restricted flags).
3. **`in_vm_extra.sh`** — init identity (`ps -p 1`), `systemctl is-system-running`, default target,
   running/failed units, boot time, kernel, counts (sysctl keys, modules, modprobe files, udev
   rules, sysfs classes, installed packages, apt names), `df`, `lsblk`.
4. **`in_vm_system.sh`** — the whole-system landscape (9 areas, §8).
5. **Subcommands** (host-driven, in VM): `extract_subcommands.py` → 1,000 depth-1 nodes →
   `probe_subcommands.sh` (4 forms, `PAR=4`) → 4,000 probes → 19 depth-2 nodes → 76 probes →
   **4,076 records**, 92 programs, 2,660 help-like (container: 1,796 / 21 / 937).

## 6. Verify (protocol 32 §5) — `data/vm/verify-ubuntu-26.04.json`

| # | check | result |
|---|---|---|
| 1 | `non_empty` | PASS — programs 1,777 (floor 695), docs 7,450, services 433, init `systemd`, systemd state `degraded` (see §11) |
| 2 | `superset_programs` | PASS — 1,777 vs 695: lost **0**, documented removals **4**, new 1,086 |
| 2 | `superset_docs` | PASS — 7,450 vs 5,355 pages: lost **0**, new 2,095 (page = section dir + name, compression stripped) |
| 2.5 | `frame_alignment` | PASS — cloud 670 → 685 packages; frame 195 ⊂ VM: missing 0, remaining 0 |
| 3 | `structural_meta` | PASS — 1,777 dirs, 0 meta.json missing, 1,777 jsonl records, 0 drift |
| 3 | `structural_man_parse` | PASS — 7,450 man pages parsed by the roff reader, 0 errors, 0 zero-byte |
| 3 | `structural_zero_byte` | PASS — 0 zero-byte files in os/{docs,info,help,completions} |
| 3 | `structural_symlinks` | PASS — 1,023 symlinks, 909 dangling (recorded; unit masks → `/dev/null`) |
| 3 | `structural_manifest` | PASS — 138,091 files, 0 bad sha256, 0 missing, 0 unlisted (617.9 MiB) |
| 4 | `spot_reread` | PASS — deterministic sample of 20 programs re-read from disk (meta.json, man files, help forms, completions, docs dir) = 20/20 |
| 5 | `root_fields` | PASS — 9 restricted `/etc` rows (shadow hash-only, 0 content copies), `sysctl -a`, `/proc/cmdline`, 19 modprobe files, 265 udev rules |
| 6 | `leak_check` | PASS — 138,075 files scanned, 0 leaks; 3 documentation examples + 9 public-key texts allowlisted; 5 redacted credential files verified absent |
| 7 | `system_layer` | PASS — 9/9 areas, no fact empty (22 PAM profiles, 51 modules, 4 locales, 83,514 apt names …) |

**Discrepancy table (VM vs container).**

| metric | container `…-2026-12-23` | VM `…-2026-12-26` | delta |
|---|---|---|---|
| programs (unique names) | 695 | **1,777** | +1,086 new, 4 removed (documented) |
| programs with man / man files attached | 651 / 666 | 1,605 / 1,800 | +954 / +1,134 |
| programs with help capture (10 forms) | 657 | 1,732 | +1,075 |
| programs with completions | 186 (196 files) | 370 (392 files) | +184 |
| programs with a `/usr/share/doc` dir | 659 | 1,703 | +1,044 |
| distinct owning packages | 72 | 245 | +173 (0 unowned) |
| man pages in `os/man` (records) | 5,355 | **7,450** | +2,095, 0 lost |
| `os/info` files / `os/docs` files | 18 / 959 | 37 / 4,132 | +19 / +3,173 |
| services records | 19 (systemd 16, cron 2, openrc 1) | **433** (systemd 409, init.d/openrc 22, cron 2) | +414 |
| `/etc` entries / files / symlinks / restricted | 127 / 110 / 17 / 6 | 1,455 / 891 / 564 / 9 | +1,328 / +781 / +547 / +3 |
| system layer areas | none (not captured) | 9 (state, kernel, devices, network, logging, pam, time, packages, etc-extra) | new |
| `systemctl` present | absent (error captures) | present, booted | new |
| subcommands: probes / programs / help-like | 1,796 / 21 / 937 | 4,076 / 92 / 2,660 | +2,280 / +71 / +1,723 |
| cards (valid) | 695 (695) | 1,777 (1,777) | +1,082 |
| card options | 9,067 | 27,422 | +18,355 |
| card env vars / config files | 258 / 170 | 751 / 463 | +493 / +293 |
| description in the 400–1,000-word band (G8) | 211 | 637 | +426 |
| docs parse: records / options / pages with options | 5,355 / 11,318 / 896 | 7,450 / 31,600 / 2,001 | +2,095 / +20,282 / +1,105 |

**Documented removals** (`harvest/vm/removals.json`; anything else would fail verify): `initctl`
(upstart compat shim, unowned), `man.REAL` (dpkg-divert target in the docker image), `pebble`
(unowned binary — the archive package is 2.6.0 but the container DB does not have it and the release
does not install it), `policy-rc.d` (docker build stub). All four: no man page, no help-like output,
owner empty, absent from the cloud image.

**Leak check and sanitizer.** The first verify run **failed the leak check**: the units tar had
copied the guest's `/etc/ssh/ssh_host_{rsa,ecdsa,ed25519}_key`, and the extra `/etc` tar carried
`/etc/security/opasswd`. `vmsanitize.py` (organize step) now deletes credential material (shadow
family, machine-id, `ssh_host_*_key`, `id_*`, `*.key/.keytab/.p12/...`, ssl/pki private paths —
including inside tars) and records path + bytes + sha256 only in `os/redacted.json`; the
documentation examples shipped by `cloud-init` and public-key help text stay (counted as allowlisted).
`subcommands/report.log` (host paths) moved to `raw/`.

## 7. What the VM adds — the system landscape (`os/system`, `os/services`, `os/etc`)

| area | evidence captured (VM snapshot) |
|---|---|
| **init / services** | `ps -p 1` → `systemd`; `systemctl is-system-running` (captured `degraded`, post-reboot `running`); default target `graphical.target`; 26 running services (23 after reboot), 385 units; `list-unit-files` 452 lines with STATE/PRESET (enabled 90, disabled 63, static 272, indirect 6, unknown 2; description 94.2 %); 6 `systemctl show` samples (real property sets, not error text); `systemd-analyze time/blame/critical-chain`; `cat-config` for system/user/journald/logind; unit trees 815 files + 897 symlinks; 433 service records |
| **kernel** | `7.0.0-48-generic`; `/proc/cmdline` `BOOT_IMAGE=/vmlinuz-7.0.0-48-generic root=LABEL=cloudimg-rootfs ro console=tty1 console=ttyAMA0`; `sysctl -a` 1,163 keys; 111 loaded modules; `/proc/version`, `/proc/filesystems`, `/proc/devices`, `/proc/sys` areas, `/boot` listing, `/sys/module` list; 19 modprobe/modules-load files |
| **devices** | `/dev` listing, `/dev/disk/by-id`, `lsblk`, `/proc/partitions`, `udevadm info --export-db`, udev data entries, 265 udev rule files, 79 `/sys/class` families with counts |
| **network** | `ip -br link/addr/route`, `ip neigh`, `ss -tulpn`, `networkctl status/list`, `resolvectl status`, `/etc/resolv.conf` (symlink target + content), `/etc/hosts`, `nsswitch.conf`, hostname, netplan/networkd/NetworkManager config files; 3 interfaces |
| **logging** | `journalctl --disk-usage` (8 MB), journal header, boot log tail (120 lines), `/var/log` listing, `/etc/rsyslog.conf` + `rsyslog.d`, logrotate + journald configs, log dirs |
| **PAM / login** | 22 `pam.d` profiles (common-auth/account/password/session, login, sshd, su), 51 PAM modules, `login.defs`, `/etc/security` listing, passwd/group field listings, auth file metadata (shadow mode/size only), `pam-auth-update --package` |
| **time / locale** | `timedatectl` (+ show), `localectl` (+ status), `locale`, `locale -a` (4), `/etc/timezone` Europe/Stockholm, `/etc/localtime` target, `/etc/default/locale`, keyboard |
| **package DBs** | `dpkg-query` list (685 installed), `/var/lib/dpkg/status` copy, `apt-mark showmanual` (50), holds, `apt-cache stats` (182,195 names), `apt-cache policy`, `apt-cache pkgnames` (83,514), apt sources, architecture |
| **extra `/etc`** | 256-entry tar + extracted tree: netplan, network, hosts, nsswitch, resolv.conf, login.defs, security, default/*, timezone, localtime, rsyslog, apt, systemd/network, ld.so.conf, profile*, skel, alternatives, dpkg, adduser/deluser … (103 files) |
| **`/etc` tree** | `etc-tree.tsv` 1,455 rows (path, type, size, mtime, mode, sha256, restricted, link target), 870 content files ≤ 64 KiB, 564 symlinks, 9 restricted (hash only: shadow, gshadow, ssh host keys dropped) |

## 8. Second line: cards and docs parser on the VM snapshot

Isolated stores (the container snapshot stays untouched; both git-ignored): `data/cards-vm`,
`data/docs-vm`.

- `python3 cards/build_cards.py --snapshots ubuntu-26.04-arm64-2026-12-26 --out data/cards-vm` —
  **1,777 cards, 1,777 valid, 0 invalid, 0 quarantined**, 27,422 options, 1,077 positionals,
  751 env vars, 463 config files, 6,375 references, 26,801 provenance records, G8 span contract
  1,777/1,777, description in band 637, description words mean 389 (available 736), 78 s.
- `python3 cards/check_cards.py --root data/cards-vm --json data/vm/cards-vm-check.json` —
  schema-valid 1,777, per-field records 13 × 1,777, no G7 provenance failures, G1 146 rejected
  candidates logged.
- `probes/docs/parse.py --snapshots ubuntu-26.04-arm64-2026-12-26 --cards-root data/cards-vm
  --docs data/docs-vm --out-json …/VM-docs-parse.json` — **7,450 pages, 7,450 records, 0 errors**,
  31,600 options on 2,001 pages, see-also 22,103 resolved / 6,578 stubs, level split program 1,450 /
  system 2,201 / development 3,799, wall 3.9 s, mandoc cross-check 400/400. `parse.py` gained
  `--programs-root --snapshots --cards-root --docs --out-json` so a snapshot can be parsed in
  isolation (defaults unchanged).

## 9. Trim (protocol 32 §6)

| measure | value |
|---|---|
| `~/.lima/codex-ubuntu-26.04` running (after capture + reboot) | 5.1G |
| `fstrim -av` inside | `/` 21.6 GiB trimmed · `/boot` 687.1 MiB · `/boot/efi` 91 MiB |
| after stop | **4.8G** (4,958 MiB; disk file 4,938 MiB allocated of 28,672 MiB apparent) |
| second pass (after a reboot) | 4,962 → 4,958 MiB (4 MiB, idempotent) |

VM left **stopped, present** (`codex-ubuntu-26.04`, 4.8G) for iteration; `limactl delete` frees it.

## 10. Files changed

- new `harvest/vm/` (17 files, §header; `README.md` documents every stage), `harvest/README.md`
  row, `data/.gitignore` (`vm/images/ vm/prov/ vm/instances/ vm/*.log cards-vm/ docs-vm/`).
- `probes/docs/parse.py` — five optional isolation flags (no default change).
- `docs/2-research/data/program-surface/R-PROG-SUBCOMMANDS-ubuntu.md` — regenerated by the VM
  subcommand pass (the VM snapshot supersedes the container one for ubuntu).
- new `docs/2-research/data/program-surface/VM-{pin,provision,capture,verify,trim,docs-parse}.json`,
  `docs/2-research/2-R52-vm-pipeline-ubuntu.md`.
- snapshot `data/programs/ubuntu-26.04-arm64-2026-12-26/` (813 MiB curated + 180 MiB raw,
  git-ignored); `data/vm/*.json` (verify, provision, capture, trim, reboot check, card check).

## 11. Notes, fixes, open items

- **Capture-time systemd state `degraded`.** The sweep ran before the state capture; probing `lxc`
  triggered 15 `lxd-installer@*.service` transient units that failed ("Helper to install lxd snap on
  demand"), so `is-system-running` returned `degraded` (kernel and init fine). A clean stop+start
  afterwards reports **`running`, 0 failed units, 23 running services**
  (`data/vm/reboot-check-ubuntu-26.04.json`). `in_vm_capture.sh` now runs extras/system/os-services
  **before** the sweep for the next families.
- **Sweep duration.** 1,777 programs × 10 forms serially = 22 min (`timeout 1` each); the container's
  695 took 9 min. Parallelise the help loop (`xargs -P`) in a follow-up without changing the contract.
- **Kernel drift.** `apt-get install --reinstall` of the as-shipped set pulled the newer kernel
  package (7.0.0-56 in `/boot`); the snapshot records the 7.0.0-48 boot and the post-reboot check
  shows 7.0.0-56 running. A future provision can pin `--no-upgrade`-style installs if exact parity
  of package versions with the cloud image is wanted.
- **Credential leak found and fixed** (§6): never ship `units/` or the extra-etc tar without
  `vmsanitize.py`.
- **Container-image-only programs** (4) are documented in `removals.json`; the rule for a new family
  is: any loss not listed blocks verify and blocks retirement.
- **`retire.sh` not run**: it refuses unless `ALLOW_RETIRE=1` and the family's verify JSON is `ok`
  (`docker rmi` per family; `--colima` with `COLIMA_CONFIRM=yes-delete-colima` after the last
  family). The colima docker images (22 GB) are untouched.
- **`build_cards.py` needs the project venv** (jsonschema); the pipeline scripts themselves are
  stdlib-only (PyYAML optional).
- `du --apparent-size` is GNU-only (macOS fix in `trim.sh`); the first trim JSON write failed on it —
  recorded in `passes`.
- **Next families**: `pins.json` already carries the plan for debian-13, fedora-45, alpine-3.24,
  archlinux, opensuse-tumbleweed, gentoo; the non-dpkg provision branches are the work of their
  migration tasks; Gentoo's Lima template has no aarch64 image (x86_64 + qemu — needs its own
  decision) and there is no NixOS template (ISO / nixos-generators later).
