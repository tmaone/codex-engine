# 2-R57 — VM snapshot pipeline, Alpine Linux 3.24 (aarch64, apk/OpenRC): native Lima VM replaces the container snapshot

| Field | Value |
|---|---|
| **Item** | Task 2-R57 — run the `harvest/vm/` pipeline (protocol 32 §4) for **Alpine 3.24**: pin → create → provision → capture → organize → verify → trim; cards + docs parser on the VM snapshot |
| **Status** | **complete** — VM snapshot `data/programs/alpine-3.24-arm64-2026-12-26/` (`source: vm`) verified **13/13** protocol-32 §5 checks (superset of the container-extension snapshot: 0 lost, +265 programs; docs 3,086 records vs 1,481 pages); frame aligned (container frame 18 pkgs ⊂ VM 213, missing 0, 195 VM-only extras; as-shipped 211 pkgs / 0 man files recorded); 0 leaks; cards 594 valid; docs parse 3,086 / 0 errors; trim no-op on the sparse vz disk (287 MiB), VM left stopped, present |
| **Basis** | protocol `32` v0.1, `22`, `25`, `27`; container snapshot `container-extension/alpine-3.24-arm64-2026-12-23` (329 programs, 18 packages, 1,481 man pages incl. 2-R45 man-pages 6.18 + mandoc, 2-R49 OpenRC supplemental); `2-R52`–`2-R56` pipeline; `harvest/prep-alpine.sh` (frame = man-pages, mandoc) |
| **Host** | macOS 27.3.1 arm64 · limactl 2.3.2 · `vmType: vz` · 4 vCPU / 4 GiB / 28 GiB sparse · no host mounts, no GUI, no containerd |
| **Artifacts** | snapshot `data/programs/alpine-3.24-arm64-2026-12-26/` (curated 39 MiB, raw 20 MiB, git-ignored) · `data/vm/{provision,capture,verify,trim}-alpine-3.24.json`, `data/vm/reboot-check-alpine-3.24.json`, `data/vm/trim-alpine-3.24.fstrim.txt`, `data/vm/cards-vm-check.json` · `docs/2-research/data/program-surface/VM-{pin,provision,capture,verify,trim,docs-parse}.json`, `R-PROG-SUBCOMMANDS-alpine.md` · isolated stores `data/cards-vm`, `data/docs-vm` · pipeline changes in `harvest/vm/` + `harvest/in_container.sh` (§2) |

---

## 1. Verdict

**1. The Lima `alpine-3.24.yaml` aarch64 image boots under `vz` as shipped — no image build needed.**
The template's aarch64 entry is `alpine-3.24.4-aarch64-cloudinit-r0.qcow2`
(`dl-cdn.alpinelinux.org/alpine/v3.24/releases/cloud/…`, 192,020,480 B, sha512 `a30a4f09…` from the
template verified; sha256 `19635be3…` computed at pin, `resolved_by template-latest+resolved`,
`digest_source lima-template:sha512`). First boot: `Alpine Linux v3.24`, `ID=alpine`, `VERSION_ID=3.24.4`
(container: 3.24.4), kernel `6.18.60-0-virt`, **PID 1 `init` (busybox) under OpenRC 0.63.2** — there is
no systemd on this image at all — GPT `/dev/vda2` 26.1 GiB `/` (`root=LABEL=/`, `initrd=\initramfs-virt`
in `/proc/cmdline`), `eth0` 192.168.5.15 (cloud-init/dhcpcd), 28 OpenRC services started, 0 crashed.

**2. Alpine needed a new `apk` owner branch and an OpenRC (non-systemd) path** (§2). The VM snapshot is a
**superset** of the container-extension snapshot with no silent loss: **594 programs** vs 329 (0 lost,
+265), **3,086 man records** vs 1,481 (0 lost; 1,481 real files + 1,605 section aliases), **63 OpenRC
services** (container: none, the 2-R49 OpenRC install was a throwaway supplemental capture), 352 `/etc`
rows, a nine-area system landscape. Verify is **13/13 PASS**; the leak check found nothing after
`vmsanitize.py` removed 6 credential files (guest SSH host keys ×3, machine-id ×2 + the tar member).

**3. The image is minimal and ships no documentation at all: 211 packages, 0 man files, no `mandoc`.**
apk has no doc-stripping option, so there is nothing to un-exclude and no base reinstall: provision runs
`apk update` then `apk add --no-cache man-pages mandoc openrc` → **213 packages** (+man-pages 6.18-r0,
mandoc 1.14.6-r15; `openrc` 0.63.2-r0 was already installed as the init) and **1,481 man files**
(man-pages 6.18 = the container's 2-R45 fetch; mandoc 1.14.6).

**4. Frame alignment:** the container-extension frame (`alpine-3.24-arm64-2026-12-23`, the alpine 3.24.4
minirootfs: 18 packages incl. man-pages, mandoc, busybox, alpine-baselayout, apk-tools, musl, ssl_client)
is **fully contained** in the VM's 213: **missing 0** before and after alignment, **195 VM-only extras**
(kernel, openrc + 21 openrc-* service packages, cloud-init, e2fsprogs, e2fsprogs-extra, doas, sudo,
shadow, linux-pam, openssh, dhcpcd, chrony, iproute2, alpine-conf …). Nothing to install at align time;
`PROV_REBOOT=1`: boots back `running (openrc)` on the same kernel.

**5. What the VM adds is the system layer the container could only stub:** booted OpenRC (`rc-status
--all` 28 started, 0 crashed, 63 `/etc/init.d` scripts, 5 runlevels, `rc-update show -v`), the real kernel
(`6.18.60-0-virt`, `/proc/cmdline`, `sysctl -a` **1,072 keys**, 100 loaded modules, 3 modprobe files, 1
udev rules file, 33 `/sys/class` families), 3 interfaces, `/etc` tree (352 rows, 313 files, 39 symlinks,
6 restricted hash-only) and the nine-area landscape (state, kernel, devices, network, logging, PAM/login
7 profiles + 41 modules, time/locale `Europe/Stockholm` / musl with no locale archive, package DBs 213
installed / **28,567** repository names from the cached APKINDEX, extra `/etc` tar 206 entries). Card
options 1,154 → **2,355**, doc-parsed options 181 → **203**.

**6. Busybox applets are undocumented — confirmed (2-R45).** 594 names, only 60 with a man page (63
files), 528 with a help capture; busybox's 300 applets contribute 300 depth-1 subcommand nodes
(1,080 probes) that answer with usage text, not man pages.

**7. One real defect found and partially fixed, one open item:** the capture's busybox multicall
**subcommand probe (root, 1,080 applet invocations) leaves the guest unable to bring sshd back on the
next stop+start** (deterministic 3/3). Bisected on fresh provisions: the program sweep alone reboots
clean, `busybox addgroup help` / `add-shell help` / `depmod --help` alone reboot clean, only `/etc/group`,
`/etc/passwd`, `/etc/shadow` backups and the group `help` differ afterwards; the applet that breaks the
next boot is **not identified yet** (open item §11). Mitigated in the same round: Alpine's `update-conf`
with an unknown argument walks `/etc` and rewrites config files (it wrote `/etc/sudoers.apk-new` and
replaced sshd's config in the first run), so the sweep deny list now covers `update-conf`, `update-kernel`,
`mkinitfs`, `lbu*` and all `setup-*` installers. The VM left present is a fresh provision of the pinned
image (identical 213-package frame, 1,481 man files) that booted twice and was trimmed; the snapshot was
captured from the guest while it was healthy (in-VM capture 04:19:58 → 04:20:40 UTC).

**8. Trim is a no-op on the sparse vz disk** — busybox `fstrim` has no `-a` (the pipeline now falls back
to `fstrim -v /`, which reports `/: 27856856064 bytes trimmed`), instance dir 278 → 287 MiB, disk file
258 → 267 MiB of 28,672 MiB apparent: nothing to reclaim (the whole VM is 287 MiB). VM left **stopped,
present** (`codex-alpine-3.24`); `retire.sh` not run, docker untouched.

**9. No blockers.**

---

## 2. What changed in the pipeline for Alpine (apk + OpenRC)

| file | change |
|---|---|
| `vmpin.py` | alpine-3.24 family plan: `container_snapshot alpine-3.24-arm64-2026-12-23`, new `container_snapshot_root: container-extension` (the alpine container snapshot lives in `data/container-extension/`, not `data/programs/`), `frame_packages ["man-pages","mandoc","openrc"]`, `doc_packages ["man-pages","mandoc"]`, expected versions (man-pages 6.18, mandoc 1.14.6), `docs_suppression_file: null`; the generic pin now records `container_snapshot_root` |
| `in_vm_provision.sh` | new `apk)` branch (owner `apk`; `emerge` still a stub): `apk --version`, `apk info -v` → `packages_before.tsv`, `apk info` → `base_packages.txt`, `apk update`, `apk add --no-cache <frame + doc packages>`, `apk info -v` / `apk info` / `apk list --installed` dumps, versions via `apk list --installed <pkg>`, repository names via `apk search -q` (**28,567**), `makewhatis` when mandoc is present |
| `in_vm_align.sh` | `apk` in `package_available` (`apk info -e` / `apk search -q`), `pkg_version`, `pkg_dump` and the install step (`apk add --no-cache`); `align_label()` records `apk add --no-cache` |
| `in_vm_extra.sh` | init identity from `/proc/1/comm` (busybox `ps` has **no `-p`**); `fact init_manager` (`systemd` when systemctl exists, `openrc` when `rc-status` does); OpenRC block: `rc-status --all` → `vm-rc-status.txt`, `rc-status --crashed`, `openrc --version`, `services_started` (28), `services_crashed` (0), `openrc_state` (`running`/`degraded`, read from `--all`, **not** from `--crashed`, which on this image lists chronyd/syslog/acpid although `--all` shows them started); `apk` package block (installed count, repo names, `apk_version`) |
| `in_vm_system.sh` | state area: **OpenRC branch** (`elif command -v rc-status`) — `/proc/1` identity, `rc-status --all/--crashed/default`, `rc-update show -v`, `rc-service --list`, `openrc --version`, `/etc/init.d` + `/etc/runlevels/{boot,sysinit,default,shutdown,nonetwork}` listings, `rc-service <svc> status` samples, facts `init_manager`, `openrc_version`, `openrc_state`, `services_started`, `units_all`; `packages` area: **apk branch** (`apk info -v`, `apk info`, `apk list --installed`, `apk policy`, `/etc/apk` copy + config, `/var/cache/apk` + `/lib/apk/db` listing, repository names parsed from the cached `APKINDEX.*.tar.gz` `P:` records with an `apk search -q` fallback); logging config list adds `/etc/syslog.conf`, `/etc/conf.d/{syslog,rsyslog}`, `/etc/crontabs`; `auth_stack` fact when `/etc/pam.d` is absent; locale facts fall back to `musl (C.UTF-8/POSIX built in; no locale archive)` + `locale_support=musl` when there is no `locale` command; extra `/etc` tar adds `etc/apk etc/conf.d etc/init.d etc/runlevels etc/periodic etc/crontabs` |
| `verify_vm.py` | **non-systemd init**: check 1 accepts `init == "systemd"` **or** `init_manager ∈ {openrc, runit, sysvinit}` with the manager's own state (`openrc_state` ∈ running/degraded/starting) instead of `systemd_state`; check 7 requires `systemd_state` **or** `openrc_state`, PAM profiles/modules **or** `auth_stack`, `locales_available` **or** `locale_support`, `apt_pkgnames` **or** `repo_pkg_names`; container snapshot resolved through `container_snapshot_root` (`data/container-extension/` fallback); summary records `init_manager`/`openrc_state` |
| `vmframe.py` | `installed()` understands apk `apk info -v` single-token `name-version-rN` lines (the container-extension frame is 1-column); container package DB looked up through `container_snapshot_root` (+ `container-extension` fallback) |
| `provision.sh` | `PROV_REBOOT=1` check handles OpenRC: `rc-status --all | grep -c crashed` (with a settle loop) instead of `systemctl is-system-running`, prints `state=running (openrc)` |
| `trim.sh` | `fstrim -av` is util-linux-only: when it fails or prints nothing the stage falls back to busybox `fstrim -v /` and records both in `trim-<family>.fstrim.txt`; `fstrim_log` in the JSON now names the `.fstrim.txt` file that exists |
| `harvest/in_container.sh` | sweep deny list extended with Alpine state-changers: `update-conf update-kernel mkinitfs lbu lbu_commit lbu_include lbu_exclude setup-*` (31 names). `update-conf <unknown-arg>` walks `/etc` and rewrites config files (§1.6) |

Nothing else: create, organize, verify, report, cards and docs parser ran unchanged.

## 3. Pin and VM definition (protocol 32 §2–§3)

| field | value |
|---|---|
| family / version | `alpine-3.24` · Alpine Linux 3.24 (`ID=alpine`, `VERSION_ID=3.24.4`) |
| template | `alpine-3.24.yaml` (aarch64 entry = `alpine-3.24.4-aarch64-cloudinit-r0.qcow2`) |
| image URL | `https://dl-cdn.alpinelinux.org/alpine/v3.24/releases/cloud/alpine-3.24.4-aarch64-cloudinit-r0.qcow2` |
| sha256 / bytes | `19635be325f3544d3dee458f1db437ecdca2d07dde8a30dd2b7569dbadf14f9a` · 192,020,480 B (183 MiB) · `digest_source lima-template:sha512` (sha512 `a30a4f09…` from the template verified) · `resolved_by template-latest+resolved` |
| release / date | `rolling` (undated path; `release_date: null`) · pinned 2026-12-26 (UTC) |
| VM | `vmType: vz`, aarch64, 4 CPU, 4 GiB, 28 GiB sparse, `mounts: null`, `containerd: false`, no GUI, SSH only |
| boot | ~25–35 s to READY · PID 1 `init` (busybox) · OpenRC 0.63.2 · `/dev/vda2` 26.1G `/` · kernel `6.18.60-0-virt` · `root=LABEL=/ initrd=\initramfs-virt` |

## 4. Provision and frame alignment

`VM-provision.json`: `packages_before` **211** → `packages_after` **213** (+2); docs pages **0 → 1,481**.
Commands (all `rc=0`): `apk update` (main + community, `OK: 28666 distinct packages available`);
`apk add --no-cache man-pages mandoc openrc man-pages mandoc`; `makewhatis`. Doc versions: `man-pages
6.18-r0`, `mandoc 1.14.6-r15`, `openrc 0.63.2-r0` (already installed, the init).

| step | packages | docs pages | source |
|---|---|---|---|
| as-shipped cloud image (before any install) | **211** | **0** — no `/usr/share/man` at all, no mandoc | `data/vm/prov/alpine-3.24/out/meta/packages_before.tsv`, `docs_before.tsv` |
| after `apk update` + `apk add man-pages mandoc openrc` | 213 | 1,481 (man1 18 · man2 515 · man2const 341 · man2type 6 · man3 1,721 · man3attr 4 · man3const 18 · man3head 2 · man3type 87 · man4 40 · man5 158 · man6 1 · man7 169 · man8 8) | `…/meta/packages.tsv`, `docs_after.tsv` |
| frame alignment | **213** (missing before **0**, installed 0, remaining **0**) | 1,481 | `align-before.json` / `align-after.json` |
| container frame (`container-extension/alpine-3.24-arm64-2026-12-23` package DB) | 18 | 1,481 | `os/package-db/packages.tsv` |
| **delta** | 18 ⊆ 213, **195 VM-only extras** (kernel, openrc + 21 openrc-*, cloud-init, e2fsprogs, shadow, linux-pam, openssh, dhcpcd, chrony, iproute2, alpine-conf …) | VM man pages ⊇ container (1,481 = 1,481 real pages, plus 1,605 aliases) | `align-before.json` / `align-after.json` |

Provision wall 4 s; post-provision reboot check (`PROV_REBOOT=1`): `state=running (openrc)`,
`kernel=6.18.60-0-virt`. No GUI package, nothing removed.

## 5. Capture (protocol 32 §4)

`in_vm_capture.sh` (root): (1) `in_vm_extra.sh` — init from `/proc/1/comm` (`init`), `init_manager
openrc`, `openrc_state running`, 28 started / 0 crashed services, kernel, counts, 213 packages / 28,567
repo names; (2) `in_vm_system.sh` — 9-area landscape; (3) `os_services_in_container.sh` — `rc-status
--all`, `rc-update show -v`, `rc-service` samples, `/etc/init.d` + `/etc/runlevels` + `/etc/conf.d` tar,
sysctl, `/proc/cmdline`, `/etc` tree root-enabled; (4) `in_container.sh` under the `/boot` mask
(`in_vm_maskboot.sh`) — census → **594 unique names**, apk owners (218 distinct, 1 unowned: a busybox
applet path), tars of `usr/share/{man,info,doc,help,…}`, package DB, 10 help forms at `HELP_PAR=6`; then
the subcommand pass in-VM: 300 depth-1 nodes (1,200 probes) + 11 depth-2 (44 probes) → **1,244
records**, 10 programs, 654 help-like (container: 1,116 records, 276 + 3 nodes, 4 programs). Boot-config
changes on disk: **0** (sweep inside `unshare -m` with `/boot` masked by a tmpfs). In-VM capture
04:19:58 → 04:20:40 UTC (42 s).

## 6. Verify (protocol 32 §5) — `data/vm/verify-alpine-3.24.json`

| # | check | result |
|---|---|---|
| 1 | `non_empty` | PASS — programs 594 (floor 329), docs 3,086 records, services 63, init `init` (OpenRC), state `running` |
| 2 | `superset_programs` | PASS — 594 vs 329: lost **0**, new 265 |
| 2 | `superset_docs` | PASS — 3,086 vs 1,481 pages: lost **0**, new 1,605 (section aliases) |
| 2.5 | `frame_alignment` | PASS — 213 pkgs, frame target 18 ⊂ VM, missing before 0, remaining 0 |
| 3 | `structural_meta` | PASS — 594 dirs, 0 meta.json missing, 594 jsonl records, 0 drift |
| 3 | `structural_man_parse` | PASS — 3,086 pages parsed by the roff reader, 0 errors, 0 zero-byte |
| 3 | `structural_zero_byte` | PASS — 0 zero-byte files in os/{docs,info,help,completions} (0 pruned) |
| 3 | `structural_symlinks` | PASS — 61 symlinks, 55 dangling (OpenRC runlevel/init.d links → /dev/null) |
| 3 | `structural_manifest` | PASS — 24,040 files, 0 bad sha256, 0 missing, 0 unlisted (16.4 MiB hashed) |
| 4 | `spot_reread` | PASS — 20 deterministic programs re-read from disk = 20/20 |
| 5 | `root_fields` | PASS — 6 restricted `/etc` rows (shadow hash-only, 0 content copies), `sysctl -a`, `/proc/cmdline`, 3 modprobe files, 1 udev rules file |
| 6 | `leak_check` | PASS — 24,041 files scanned, 0 leaks; 2 public-key texts allowlisted; 6 redacted files (3 guest SSH host keys, machine-id ×2 + tar member) verified absent |
| 7 | `system_layer` | PASS — 9/9 areas, no fact empty (7 PAM profiles, 41 modules, musl locales, 28,567 repo names …) |

**Documented absences:** none (`harvest/vm/removals.json` has no alpine-3.24 entry).

**Discrepancy table (VM vs container-extension).**

| metric | container `…-2026-12-23` | VM `…-2026-12-26` | delta |
|---|---|---|---|
| programs (unique names) | 329 | **594** | +265 new, 0 lost |
| programs with man / man files attached | 56 / 60 | 60 / 63 | +4 / +3 |
| programs with help capture (10 forms) | 302 | 528 | +226 (66 names on the deny list) |
| distinct owning apk packages | 23 | 218 | +195 (1 unowned) |
| man records in `os/man` | 1,481 | **3,086** | +1,605 aliases (1,481 real pages) |
| `os/info` / `os/docs` files | 0 / 0 | 0 / 0 | — |
| services records | none (2-R49 OpenRC was supplemental) | **63** (OpenRC: enabled 25 / disabled 38, 64 `/etc/init.d` scripts) | new, real state |
| `/etc` tree rows / files / symlinks / restricted | none | 352 / 313 / 39 / 6 | new |
| system layer areas | none | 9 | new |
| init / state | container init | busybox `init` + OpenRC 0.63.2, 28 started, 0 crashed | new |
| kernel / cmdline | colima VM's | `6.18.60-0-virt` / `initrd=\initramfs-virt root=LABEL=/ …` | new |
| subcommands: records | 1,116 (276 + 3 nodes, 4 programs) | 1,244 (300 + 11 nodes, 10 programs) | +128 |
| cards (valid) | 329 (329) | 594 (594) | +265 |
| card options | 1,154 | 2,355 | +1,201 |
| card positionals / env / config files | 11 / 3 / 5 | 18 / 4 / 5 | +7 / +1 / 0 |
| description in the 400–1,000-word band (G8) | 20 | 22 | +2 |
| docs parse: records / options / pages with options | 1,481 / 181 / 17 | 3,086 / 203 / 19 | +1,605 / +22 / +2 |
| docs level split program / system / development | 19 / 302 / 1,160 | 19 / 375 / 2,692 | 0 / +73 / +1,532 |

## 7. What the VM adds — the system landscape (`os/system`, `os/services`, `os/etc`)

| area | evidence captured |
|---|---|
| **init / services** | `/proc/1/comm` = `init` (busybox), `init_manager openrc`, OpenRC 0.63.2; `rc-status --all` (28 started, 0 crashed), `rc-status default`, `rc-update show -v`, `rc-service --list`, `rc-service {sshd,networking,crond,chronyd,acpid,syslog} status`, 63 service records from `/etc/init.d` (enabled 25 / disabled 38, descriptions 74.6 %, exec 16), 5 runlevels, 64 init.d entries |
| **kernel** | `6.18.60-0-virt`; `/proc/cmdline`; `sysctl -a` **1,072 keys**; 100 loaded modules; `/proc/{version,filesystems,devices,sys}`; `/boot` listing; 3 modprobe.d files; 33 `/sys/class` families |
| **devices** | `/dev`, `/dev/disk/by-id`, `lsblk`, `/proc/partitions`, 1 udev rules file (`70-persistent-net.rules`), no udevadm on the image |
| **network** | `ip -br link/addr/route`, `ip neigh`, `/etc/hosts`, `nsswitch.conf`, `resolv.conf` (cloud-init), `/etc/network` (ifupdown) + `/etc/conf.d`; 3 interfaces |
| **logging** | `/var/log` listing (messages, dmesg, apk.log, cloud-init.log, chrony, acpid), `/etc/logrotate.d`, `/etc/conf.d/syslog`, `/etc/crontabs`; no journald |
| **PAM / login** | 7 `pam.d` profiles, 41 PAM modules (`/usr/lib/security`), `login.defs`, `/etc/security`, passwd/group field listings, shadow metadata (hash-only) |
| **time / locale** | `/etc/localtime` → Europe/Stockholm, `/etc/timezone`; musl: no `locale` command, no locale archive (`locale_support musl`) |
| **package DBs** | 213 installed (`apk-packages.tsv`), `apk info` world list, `apk list --installed` (origin/licence), `apk policy`, `/etc/apk/{repositories,world,arch,keys}` copy, `/var/cache/apk` + `/lib/apk/db` listing, **28,567** repo names (APKINDEX), apk-tools 3.0.9-r0 |
| **extra `/etc`** | 206-entry tar + extracted tree (`/etc/apk`, `conf.d`, `init.d`, `runlevels`, `periodic`, `crontabs`, `ssh/sshd_config`, `security`, `login.defs`, …) |
| **`/etc` tree** | `etc-tree.tsv` 352 rows (path, type, size, mtime, mode, sha256, restricted, link target); 313 content files, 39 symlinks, 6 restricted (hash only) |

## 8. Second line: cards and docs parser on the VM snapshot

Isolated stores (`data/cards-vm`, `data/docs-vm`; the container stores `data/cards`, `data/docs`
untouched):

- `cards/build_cards.py --snapshots alpine-3.24-arm64-2026-12-26 --out data/cards-vm` — **594 cards,
  594 valid, 0 invalid, 0 errors**, 2,355 options, 18 positionals, 4 env vars, 5 config files, G8 span
  contract 594/594, description in band 22, short of target 572, desc words 44,438, 10 s.
- `cards/check_cards.py --root data/cards-vm --json data/vm/cards-vm-check.json` — valid 594, invalid 0,
  per-field records 15 × 594, G7 provenance 0 failures (9,118 prov lines), G1 208 rejected candidates.
- `probes/docs/parse.py --snapshots alpine-3.24-arm64-2026-12-26 --cards-root data/cards-vm --docs
  data/docs-vm --out-json …/VM-docs-parse.json` — **3,086 pages, 3,086 records, 0 errors**, 203 options
  on 19 pages, see-also 12,600 resolved / 1,395 stubs, cross-links 11 card / 2 config, level split
  program 19 / system 375 / development 2,692, wall 1.8 s, mandoc cross-check 400/400.
  (`VM-docs-parse.json`'s `families` object holds the latest family only, 2-R56 note — the numbers
  above are its alpine block.)

## 9. Trim (protocol 32 §6)

| measure | value |
|---|---|
| `~/.lima/codex-alpine-3.24` before | 278 MiB |
| `fstrim -av` inside | **unsupported**: the image ships **busybox fstrim** (`fstrim: unrecognized option: a`, rc 1) — the stage now falls back to `fstrim -v /` |
| `fstrim -v /` inside | `/: 27856856064 bytes trimmed` (busybox reports the whole fs; the vz sparse disk does not shrink) |
| after stop | **287 MiB** (reclaimed −9 MiB, i.e. 0) · disk file 258 → **267 MiB** allocated, 28,672 MiB apparent |

VM left **stopped, present** (`codex-alpine-3.24`, 292 MiB); `limactl delete` frees it. `retire.sh` not
run; docker images untouched.

## 10. Files changed

- `harvest/vm/`: `vmpin.py`, `in_vm_provision.sh`, `in_vm_align.sh`, `in_vm_extra.sh`, `in_vm_system.sh`,
  `verify_vm.py`, `vmframe.py`, `provision.sh`, `trim.sh`, `pins.json`, `README.md`;
  `harvest/in_container.sh` (sweep deny list).
- `docs/2-research/data/program-surface/`: `VM-{pin,provision,capture,verify,trim,docs-parse}.json`
  (alpine-3.24 entry), `R-PROG-SUBCOMMANDS-alpine.md` (regenerated from the VM snapshot).
- `data/vm/{provision,capture,verify,trim}-alpine-3.24.json`,
  `data/vm/trim-alpine-3.24.fstrim.txt`, `data/vm/reboot-check-alpine-3.24.json`,
  `data/vm/cards-vm-check.json`; run logs (`data/vm/capture-run-alpine-3.24.log`, git-ignored).
- snapshot `data/programs/alpine-3.24-arm64-2026-12-26/` (git-ignored), `data/cards-vm/alpine-3.24-arm64-2026-12-26`,
  `data/docs-vm/alpine`.
- image `data/vm/images/alpine-3.24.4-aarch64-cloudinit-r0.qcow2` (183 MiB, pinned).
- this report.

## 11. Notes, open items

- **apk owner, OpenRC init, no systemd:** the alpine-cloudimage ships no systemd at all; verify's check 1
  now accepts `init_manager` ∈ {openrc, runit, sysvinit} with the manager's own state, and check 7
  accepts `openrc_state` / `auth_stack` / `locale_support`. `rc-status --crashed` is **not** a reliable
  state source on this image (it lists chronyd/syslog/acpid while `rc-status --all` shows them started) —
  `openrc_state` is derived from `--all`, and `provision.sh`'s reboot check does the same.
- **busybox `ps` has no `-p`, `udevadm`/`ss`/`locale`/`timedatectl`/`journalctl` are absent:** init
  identity is read from `/proc/1/comm`, the state/network/logging/time areas degrade to the files that
  exist, and the missing tools are recorded as facts (`locale_support musl`, `udev_rule_files 1`).
- **busybox `fstrim` has no `-a`:** trim falls back to `fstrim -v /`; the vz sparse disk reclaims nothing
  for this 287 MiB VM.
- **Deny list and the help capture:** 66 names (31 in the sweep, plus `passwd`/`useradd`/… already there)
  are never invoked, among them `update-conf` (rewrites `/etc`), `update-kernel`, `mkinitfs`, `lbu*` and
  the `setup-*` installers. Consequence: 528/594 names have a help capture (container: 302/329) and card
  options 2,355 (was 2,525 before the deny additions).
- **Open item (carried forward): the busybox multicall subcommand probe leaves the guest unbootable on
  the next stop+start.** Evidence: sweep only → reboots clean; busybox-only probe (1,080 applet tasks,
  root, `PAR=4`) → sshd never comes back (3/3); `addgroup help`/`add-shell help`/`depmod --help` alone →
  reboots clean; `/etc` diff after the probe shows only the group `help` and passwd/group/shadow backups.
  Next step: bisect the 1,080 applet tasks (halving, reboot check per round) or run the probe as the
  unprivileged user; `harvest/probe_subcommands.sh`'s deny list should also take the alpine additions.
  Until then the snapshot is sound (captured while the guest was healthy, verify 13/13) and the VM left
  present is a fresh provision of the same pin.
- **Alpine roll semantics:** the image is a rolling `v3.24` cloud build (`alpine-3.24.4-…-r0`,
  `release_date: null`); a bump is an `update-pin` (re-resolve, re-hash, keep `history`).
- `retire.sh` untouched: the colima docker images remain, by instruction; the container snapshot
  `container-extension/alpine-3.24-arm64-2026-12-23` (and `data/system`, `data/packages` for alpine)
  stay in `data/` (superset verified).
- Next: `gentoo` (emerge — still a provision stub, needs its own image decision).
