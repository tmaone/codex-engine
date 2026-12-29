# 2-R53 — VM snapshot pipeline, Fedora 45: native Lima VM replaces the container snapshot

| Field | Value |
|---|---|
| **Item** | Task 2-R53 — run the `harvest/vm/` pipeline (protocol 32 §4) for **Fedora 45**: pin → create → provision → capture → organize → verify → trim; cards + docs parser on the VM snapshot |
| **Status** | **complete** — VM snapshot `data/programs/fedora-45-arm64-2026-12-26/` (`source: vm`) verified **13/13** protocol-32 §5 checks (superset of the container snapshot, 19 + 2 documented absences, 0 leaks); frame aligned (missing 0, 4 documented container-identity exclusions); cards 2,146 valid; docs parse 6,023 / 0 errors; trim 2,100 → 1,285 MiB; VM left stopped, present, reboot-checked (`running`) |
| **Basis** | protocol `32` v0.1, `22`, `25`, `27`; container snapshot `fedora-45-arm64-2026-12-23` (1,437 programs, 4,535 man pages post-2-R49) as the comparison; `2-R52` pipeline + operational notes; `2-R48` dev-frame note (`@c-development` is dev frame, not baseline) |
| **Host** | macOS 27.3.1 arm64 · limactl 2.3.2 · `vmType: vz` · 4 vCPU / 4 GiB / 28 GiB sparse · no host mounts, no GUI, no containerd |
| **Artifacts** | snapshot `data/programs/fedora-45-arm64-2026-12-26/` (882 MiB: 463 curated + 332 raw, git-ignored) · `data/vm/{provision,capture,verify,trim,reboot-check}-fedora-45.json`, `data/vm/cards-vm-check.json` · `docs/2-research/data/program-surface/VM-{pin,provision,capture,verify,trim,docs-parse}.json` · isolated stores `data/cards-vm`, `data/docs-vm` · pipeline changes in `harvest/vm/` (§2) |

---

## 1. Verdict

**1. The VM pipeline runs end to end for Fedora 45 and the VM snapshot is a superset of the
container snapshot with no silent loss.** Fedora needed the **rpm branch** of the pipeline
(provision, frame alignment, package facts, RPM package DB reading) — written in this task (§2).
`pin → create → provision → capture → organize → verify → trim` produces a snapshot with
**2,146 programs** vs 1,437 (0 lost, 19 documented versioned-library names, +728 new), **6,023 man
pages** vs 4,535 (0 lost, 2 documented, +1,490), **460 services** vs 19, **1,232 `/etc` entries**
(581 files, 651 symlinks, 12 restricted hash-only). Verify is **13/13 PASS**; the leak check found
nothing after `vmsanitize.py` removed 14 credential files (guest SSH host keys, `/etc/security/opasswd`,
IMA `.der` key material).

**2. What the VM adds is the whole system layer the container could only stub:** booted `systemd`
as PID 1 (`systemd 262-3.fc45`, `is-system-running = running`, 25 running services, 0 failed,
`multi-user.target`, 301 units), a real kernel (`7.2.11-300.fc45.aarch64`, `/proc/cmdline`
`BOOT_IMAGE=(hd0,gpt2)/boot/vmlinuz-7.2.11-300.fc45.aarch64 … root=UUID=d751d330-… rootflags=subvol=root`,
`sysctl -a` **1,295 keys**, 48 loaded modules, 8 modprobe files, 190 udev rules), the full `/etc`
tree, and a nine-area system landscape (state, kernel, devices, network, logging, PAM/login
26 profiles + 65 modules, time/locale 39 locales, package DBs 574 installed / **68,029 repo
names**, extra `/etc` tar 299 entries). Card options 13,490 → **21,103**, doc-parsed options
13,833 → **20,816**.

**3. Frame alignment:** the Fedora Cloud Base 45-1.4 image ships **442 packages / 3,054 man pages**
(docs are NOT suppressed — no `tsflags=nodocs` in `/etc/dnf/dnf.conf`); after the doc packages
(`man-pages` 6.13-6.fc45, `man-db` 2.13.1-4.fc45, `info` 7.3-3.fc45, `bash-completion` 2.18-1.fc45
— the container's versions) and the frame group `@standard` it is **575 packages / 6,371 pages**.
The container frame (377 packages) is a subset → **missing 0, 201 VM-only extras, verdict
`aligned`**. Four container packages cannot exist in the VM (container release identity / split
packaging, conflicting with the cloud image's own `fedora-release-identity-cloud` and
`systemd-sysusers`); they are **documented exclusions** in `harvest/vm/frame_exclusions.json`, not
silently dropped (`fedora-release-container`, `fedora-release-identity-container`,
`systemd-standalone-sysusers`, `icu-tzdata`). `@c-development` (2-R48 dev-frame note) is **not** in
the baseline frame — `pins.json` was corrected to `@standard` only.

**4. The Fedora cloud image lags the container image on updates** (`less` 704 vs 710, `glibc`
2.44-1 vs 2.44-2, `systemd` 262-3 vs 262.2-1): 19 versioned shared-library file names and one man
page (`lesskey.5`) differ for that reason — documented absences (§6), not losses. A later
`update-pin` (image 45-1.5+) or an explicit `dnf upgrade` stage closes the gap.

**5. Three Fedora-specific pipeline defects were found and fixed** (§10): a `kernel-core` reinstall
deletes `/boot/initramfs-*.img` (kernel packages are excluded from the base reinstall now); the
`grub2-*` reinstall rewrites the ESP stub `/boot/efi/EFI/fedora/grub.cfg` with the image-build
(mock) prefix (restored); and the **program sweep rewrote `/boot`**, leaving the captured VM
unbootable on the next start (the sweep and the subcommand probe now run with `/boot` +
`/boot/efi` masked by a tmpfs in a private mount namespace — `in_vm_maskboot.sh`; the VM reboots
clean afterwards). `PROV_REBOOT=1` adds a post-provision boot check to the stage that caused the
breakage.

**6. Trim is real:** `fstrim -av` **26.6 GiB** on `/` (85.5 MiB `/boot/efi`); instance dir
**2,100 → 1,430 MiB** after capture (670 MiB reclaimed), a second pass after the reboot check
1,436 → **1,285 MiB**; disk file 2,079 → **1,265 MiB allocated** of 28,672 MiB apparent. VM left
**stopped, present** (`codex-fedora-45`, 1.3G).

**7. No open blockers.** Notes for the next families: the sweep now runs 6-way parallel
(`HELP_PAR=6`, 2,146 programs in ~4 min instead of the serial 22 min of 2-R52 — the container
default stays serial); Fedora's `verify` needs the doc-removals mechanism (added:
`kind: "doc"` entries in `removals.json`) and allows generic `/Users/<name>/` example paths in
doc corpora; `retire.sh` still not run (docker images untouched).

---

## 2. What changed in the pipeline for rpm families

| file | change |
|---|---|
| `vmpin.py` | Fedora family plan: `frame_packages ["@standard"]` (was `["@standard","@c-development"]`), `doc_packages ["man-pages","man-db","info","bash-completion"]` (dropped `groff`, matching `harvest/prep-fedora.sh` and the container frame), expected doc versions recorded |
| `in_vm_provision.sh` | **rpm branch**: `tsflags=nodocs` cleared in `/etc/dnf/dnf.conf`; `dnf makecache`; `dnf install` doc packages; `dnf install @standard`; `dnf reinstall --skip-unavailable` the as-shipped set **minus kernel packages** (their reinstall drops the initramfs) with a `dracut` guard; ESP stub `/boot/efi/EFI/fedora/grub.cfg` restored when the grub2 reinstall left the mock prefix; `rpm -qa` packages/descriptions/licenses; `dnf repoquery --available` name count (68,029); `mandb` |
| `in_vm_align.sh` | apt/dnf branches behind `package_available`/`pkg_version`/`pkg_dump` helpers (the old body was apt-only) |
| `vmframe.py` | `installed()` understands the rpm 4-column TSV (`NAME VERSION-RELEASE ARCH VENDOR`, arch whitelist); documented exclusions read from `frame_exclusions.json` (`missing_all_container_only`, `excluded_container_only`, `excluded_count`) |
| `frame_exclusions.json` (new) | container-image-only packages excluded from the frame target, with reasons |
| `in_vm_extra.sh` / `in_vm_system.sh` | rpm branches: installed count, repo name count, `rpm-packages.tsv`, `dnf repolist`/`group list --installed`/`history`, dnf + repo config; PAM module dirs extended to `/usr/lib64/security` + `/lib64/security` (Fedora's layout — the Ubuntu glob returned 0); extra `/etc` tar paths for dnf/yum.repos.d/selinux/cloud/firewalld/NetworkManager/sysconfig/locale.conf/vconsole.conf/kdump/chrony/sshd_config |
| `verify_vm.py` | `removals.json` entries carry `kind: program|doc` (documented absent man pages); `repo_pkg_names` accepted where `apt_pkgnames` was required; a generic other-user path (`/Users/me/`) inside a doc corpus is an example, not a host leak (counted in `allowlisted`) |
| `vmreport.py` | `owner_db` from the pin (was hard-coded `dpkg`); `repo_pkg_names` in the capture report |
| `capture.sh` / `in_vm_capture.sh` / `in_vm_maskboot.sh` (new) | the program sweep and both subcommand probes run under `unshare -m` with `/boot` + `/boot/efi` masked by a tmpfs; boot config (`ESP grub.cfg`, `/boot/grub2/grub.cfg`, loader entries) backed up before and restored after the sweep, changes logged to `raw/meta/vm-boot-config-changes.txt`; `HELP_PAR=6` parallel sweep; `in_container.sh` grew a `HELP_PAR` knob (default 1 = serial, container contract unchanged) and bootloaders in the deny list (`grubby grub2-mkconfig grub2-install grub2-switch-to-blscfg kernel-install dracut efibootmgr bootctl mokutil sdbootutil kdumpctl`) |
| `provision.sh` | `PROV_REBOOT=1` post-provision stop+start check |
| `removals.json` | fedora-45 block: 19 versioned-library names + 2 man pages, each with reason and the VM's replacement name |

Wall times: pin ~1 min (569 MiB download + sha256), create 7 s (boot 15 s), provision 2 min 22 s
(+ post-provision reboot 20 s), capture 5 min 42 s in-VM + ~1 min pull (sweep ~4 min at 6
workers, subcommands 12 s), organize 1 min 50 s, verify ~1 min 20 s, trim 10 s.

## 3. Pin and VM definition (protocol 32 §2–§3)

| field | value |
|---|---|
| family / version | `fedora-45` · Fedora Linux 45 (Cloud Edition) · expected `VERSION_ID` 45 · **observed 45** |
| template | `fedora-45.yaml` (`_images/fedora-45` + `_default/mounts`) |
| image URL | `https://download.fedoraproject.org/pub/fedora/linux/releases/45/Cloud/aarch64/images/Fedora-Cloud-Base-Generic-45-1.4.aarch64.qcow2` |
| sha256 | `1632acc8bc14d45b6c9596a0acc71b070d3748d1abdcf1a519be5c983bb0286c` (matches the template digest) |
| release / date | Fedora `45-1.4` cloud image (template entry, no `release-YYYYMMDD` in the URL → pin `release: "rolling"`, `resolved_by: template-latest+resolved`) · pinned 2026-12-26 (UTC) · 596,705,280 bytes (569 MiB) |
| VM | `vmType: vz`, aarch64, 4 CPU, 4 GiB, 28 GiB sparse, `mounts: null`, `containerd: false`, no GUI, SSH only |
| boot | 15 s to READY · PID 1 `systemd` · `/dev/vda2` 28G (btrfs, `subvol=root`) · 4 GiB RAM |

## 4. Provision and frame alignment

`VM-provision.json`: `packages_before` **442** → `packages_after` **575** (+133); docs pages
**3,054 → 6,371** (+3,317). dnf commands (all `rc=0`): `dnf -q makecache --refresh`;
`dnf install -y man-pages man-db info bash-completion`; `dnf install -y @standard` (443 packages:
141 new + 10 upgrades); `dnf reinstall -y --skip-unavailable <431 base packages, kernel excluded>`;
`mandb --quiet`. Doc versions: `man-pages 6.13-6.fc45`, `man-db 2.13.1-4.fc45`, `info 7.3-3.fc45`,
`bash-completion 2.18-1.fc45` (expected 6.13 / 2.13.1 / 7.3 / 2.18).

| step | packages | docs pages | source |
|---|---|---|---|
| as-shipped cloud image (before any install) | **442** | 3,054 (man1 1,082 · man3 23 · man5 277 · man7 486 · man8 850) | `data/vm/prov/fedora-45/out/meta/packages_before.tsv`, `docs_before.tsv` |
| after doc packages + `@standard` + base reinstall | 575 | 6,371 | `…/meta/packages.tsv`, `docs_after.tsv` |
| container frame (`fedora-45-arm64-2026-12-23` package DB) | 377 | 4,535 | `os/package-db/packages.tsv` |
| **delta** | **missing 0**; 4 container-only packages excluded (documented); 201 VM-only extras (kernel, cloud-init, dnf, firewalld, NetworkManager, podman stack, …) | VM man pages ⊇ container | `align-before.json` / `align-after.json` |

The first alignment run tried to install the 4 missing container packages; `dnf` refused
(`fedora-release-identity-cloud` conflicts with `fedora-release-identity-container`;
`systemd-sysusers` conflicts with `systemd-standalone-sysusers`) — proof they are container-image
identity, not frame gaps; they were recorded as documented exclusions instead. No GUI package,
nothing removed.

## 5. Capture (protocol 32 §4)

`in_vm_capture.sh` (root): (1) `in_vm_extra.sh` — init identity, `systemctl is-system-running`
(`running`), default target, units, kernel, sysctl/module/udev counts, rpm package counts;
(2) `in_vm_system.sh` — 9-area landscape; (3) `os_services_in_container.sh` — units/systemd
packs, `list-unit-files`, `show` samples, sysctl, `/proc/cmdline`, udev, `/etc` tree root-enabled;
(4) `in_container.sh` — census of 6,535 entries → **2,146 unique names**, rpm owners (420 distinct,
0 unowned), tars of `usr/share/{man,info,doc,help,bash-completion,zsh,fish,doc-base}`, package DB,
10 help forms per program (**HELP_PAR=6**, sweep ~4 min), run under the `/boot` mask;
then the subcommand pass in-VM: 362 depth-1 nodes (1,448 probes) + 77 depth-2 (308 probes) →
**1,756 records**, 39 programs, 1,118 help-like (container: 1,172 / 230 nodes / 667).

## 6. Verify (protocol 32 §5) — `data/vm/verify-fedora-45.json`

| # | check | result |
|---|---|---|
| 1 | `non_empty` | PASS — programs 2,146 (floor 1,437), docs 6,023, services 460, init `systemd`, systemd `running` |
| 2 | `superset_programs` | PASS — 2,146 vs 1,437: lost **0**, documented 19, new 728 |
| 2 | `superset_docs` | PASS — 6,023 vs 4,535 pages: lost **0**, documented 2, new 1,490 |
| 2.5 | `frame_alignment` | PASS — cloud 442 → 575; frame 377 ⊂ VM, missing 0, remaining 0 (4 excluded, documented) |
| 3 | `structural_meta` | PASS — 2,146 dirs, 0 meta.json missing, 2,146 jsonl records, 0 drift |
| 3 | `structural_man_parse` | PASS — 6,023 pages parsed by the roff reader, 0 errors, 0 zero-byte |
| 3 | `structural_zero_byte` | PASS — 0 zero-byte files in os/{docs,info,help,completions} |
| 3 | `structural_symlinks` | PASS — 942 symlinks, 826 dangling (unit masks → `/dev/null`) |
| 3 | `structural_manifest` | PASS — 88,775 files, 0 bad sha256, 0 missing, 0 unlisted (318 MiB curated) |
| 4 | `spot_reread` | PASS — 20 deterministic programs re-read from disk = 20/20 |
| 5 | `root_fields` | PASS — 12 restricted `/etc` rows (shadow hash-only, 0 content copies), `sysctl -a`, `/proc/cmdline`, 8 modprobe files, 190 udev rules |
| 6 | `leak_check` | PASS — 88,774 files scanned, 0 leaks; 49 doc examples + 37 public-key texts allowlisted; 14 redacted credential files verified absent |
| 7 | `system_layer` | PASS — 9/9 areas, no fact empty (26 PAM profiles, 65 modules, 39 locales, 68,029 repo names …) |

**Documented absences** (`harvest/vm/removals.json`, fedora-45 — each fails verify if not listed):
19 versioned shared-library file names (`libcares.so.2.19.8` → VM `libcares.so.2.19.7`,
`libdbus-1.so.3.38.5` → `3.38.3`, `libexpat.so.1.14.0` → `1.12.3`, `libgcc_s-16-20261029.so.1` →
`libgcc_s-16-20260819.so.1`, `libgio/glib/gobject/gmodule/gthread/girepository-2.0.so.0.9000.1` →
`9000.0`, `libgpgme.so.45.3.1` → `45.0.1`, `libndr.so.6.2.0` → `6.1.0`, `libntfs-3g.so.89` →
`libntfs-3g.so.93`, `libtevent.so.0.17.4` → `0.17.2`, `libunbound.so.8.1.42` → `8.1.40`,
`liburing(-ffi).so.2.15` → `2.13`, `libzck.so.1.5.5` → `1.5.4`) — the soname links are present,
the container image is simply a newer update; and 2 man pages: `man2/_exit.2` (case-collision
alias of `man2/_Exit.2` on the case-insensitive host — both are in the VM's man tar, the 1,595 B
page is stored once) and `man5/lesskey.5` (ships in `less` 710, the VM's cloud image has 704).
Nothing was lost from the Fedora release's own documentation.

**Discrepancy table (VM vs container).**

| metric | container `…-2026-12-23` | VM `…-2026-12-26` | delta |
|---|---|---|---|
| programs (unique names) | 1,437 | **2,146** | +728 new, 0 lost (19 documented) |
| programs with man / man files attached | 823 / 889 | 1,333 / 1,408 | +510 / +519 |
| programs with help capture (10 forms) | 1,397 | 2,087 | +690 |
| programs with completions | 195 (228 files) | 251 (286 files) | +56 |
| programs with a `/usr/share/doc` dir | 820 | 1,402 | +582 |
| distinct owning rpm packages | 297 | 420 | +123 (0 unowned) |
| programs added for docs | 790 | 388 | frame smaller than the content set (VM ships the tools) |
| man pages in `os/man` (records) | 4,535 | **6,023** | +1,490, 0 lost (2 documented) |
| `os/info` / `os/docs` files | 37 / 795 | 42 / 1,589 | +5 / +794 |
| services records | 19 (systemd 16, cron 2, openrc 1) | **460** (systemd 459, cron 1) | +441 |
| `/etc` entries / files / symlinks / restricted | 127 / 110 / 17 / 6 | 1,232 / 581 / 651 / 12 | +1,105 / +471 / +634 / +6 |
| system layer areas | none | 9 (state, kernel, devices, network, logging, pam, time, packages, etc-extra) | new |
| `systemctl` present / state | absent (error captures) | present, `running`, 0 failed, 25 running | new |
| kernel / cmdline | colima VM's | `7.2.11-300.fc45.aarch64` / `BOOT_IMAGE=… root=UUID=d751d330-… rootflags=subvol=root` | new |
| subcommands: probes / nodes / help-like | 1,172 / 230 / 667 | 1,756 / 439 / 1,118 | +584 / +209 / +451 |
| cards (valid) | 1,437 (1,437) | 2,146 (2,146) | +709 |
| card options | 13,490 | 21,103 | +7,613 |
| card positionals / env vars / config files | 434 / 348 / 161 | 743 / 715 / 447 | +309 / +367 / +286 |
| description in the 400–1,000-word band (G8) | 283 | 517 | +234 |
| docs parse: records / options / pages with options | 4,535 / 13,833 / 827 | 6,023 / 20,816 / 1,347 | +1,488 / +6,983 / +520 |
| docs level split program / system / development | 582 / 1,385 / 2,568 | 1,223 / 2,231 / 2,569 | +641 / +846 / +1 |

## 7. What the VM adds — the system landscape (`os/system`, `os/services`, `os/etc`)

| area | evidence captured |
|---|---|
| **init / services** | `ps -p 1` → `systemd`; `is-system-running` = `running`; default target `multi-user.target`; 25 running services, 0 failed, 301 units; 135 unit dirs, 796 files, 887 symlinks; 460 service records (systemd 459: 283 service, 82 target, 63 socket, 14 timer, 10 mount, 3 slice, 3 path, 1 automount; enabled 59 / disabled 104 / static 275 / indirect 21); descriptions 98.9 %; `systemctl show` samples, `systemd-analyze` time/blame/critical-chain, `cat-config` |
| **kernel** | `7.2.11-300.fc45.aarch64`; `/proc/cmdline`; `sysctl -a` **1,295 keys**; 48 loaded modules; `/proc/{version,filesystems,devices,sys}`; `/boot` listing (config, dtb, efi, grub2, initramfs img, loader, symvers, vmlinuz); 8 modprobe files |
| **devices** | `/dev`, `/dev/disk/by-id`, `lsblk`, `/proc/partitions`, `udevadm info --export-db`, 190 udev rule files, 61 `/sys/class` families |
| **network** | `ip -br link/addr/route`, `ip neigh`, `ss -tulpn`, `hostnamectl`, `/etc/resolv.conf` (symlink + content), hosts, nsswitch, NetworkManager/systemd-networkd config; 3 interfaces |
| **logging** | `journalctl --disk-usage`/`--header`, boot log tail (120 lines), `/var/log` listing, rsyslog/logrotate/journald configs |
| **PAM / login** | 26 `pam.d` profiles, 65 PAM modules (`/usr/lib64/security`), `login.defs`, `/etc/security`, passwd/group field listings, shadow metadata (hash-only) |
| **time / locale** | `timedatectl`, `localectl`, `locale` (`LANG=en_US.UTF-8`), `locale -a` (39), `/etc/localtime` → Europe/Stockholm, `vconsole.conf` |
| **package DBs** | 574 installed rpm (`rpm-packages.tsv`), `dnf repolist`, `dnf group list --installed`, `dnf history`, `/etc/dnf/dnf.conf` + `/etc/yum.repos.d`, **68,029** repo package names |
| **extra `/etc`** | 299-entry tar + tree (dnf, yum.repos.d, selinux, cloud, NetworkManager, sysconfig, chrony, sshd_config, security, login.defs, profile.d, skel, pki …) |
| **`/etc` tree** | `etc-tree.tsv` 1,232 rows (path, type, size, mtime, mode, sha256, restricted, link target); 581 content files, 651 symlinks, 12 restricted (hash only) |

## 8. Second line: cards and docs parser on the VM snapshot

Isolated stores (`data/cards-vm`, `data/docs-vm`; the container stores `data/cards`,
`data/docs` are untouched):

- `cards/build_cards.py --snapshots fedora-45-arm64-2026-12-26 --out data/cards-vm` — **2,146
  cards, 2,146 valid, 0 invalid, 0 quarantined**, 21,103 options, 743 positionals, 715 env vars,
  447 config files, G8 span contract 2,146/2,146, description in band 517, short of target 1,626,
  desc words 566,610, 52 s (needs `jsonschema` — ran in a scratch venv).
- `cards/check_cards.py --root data/cards-vm --json data/vm/cards-vm-check.json` — valid 2,146,
  invalid 0, per-field records 13 × 2,146, G7 provenance 0 failures (32,279 prov lines), G1 89
  rejected candidates logged.
- `probes/docs/parse.py --snapshots fedora-45-arm64-2026-12-26 --cards-root data/cards-vm --docs
  data/docs-vm --out-json …/VM-docs-parse.json` — **6,023 pages, 6,023 records, 0 errors**,
  20,816 options on 1,347 pages, see-also 14,696 resolved / 6,014 stubs, cross-links 1,386 card /
  36 config, level split program 1,223 / system 2,231 / development 2,569, wall 2.6 s, mandoc
  cross-check 400/400.

## 9. Trim (protocol 32 §6)

| measure | value |
|---|---|
| `~/.lima/codex-fedora-45` before fstrim (after capture) | 2,100 MiB |
| `fstrim -av` inside | `/` **26.6 GiB** · `/boot/efi` 85.5 MiB |
| after stop (pass 1) | **1,430 MiB** (670 MiB reclaimed) · disk file 2,079 → 1,409 MiB |
| second pass after the reboot check | 1,436 → **1,285 MiB** (151 MiB) · disk file 1,265 MiB allocated, 28,672 MiB apparent |

VM left **stopped, present** (`codex-fedora-45`); `limactl delete` frees it. `retire.sh` not run.

## 10. The boot blocker found and fixed (and what it means for the pipeline)

Four captures were needed; the VM twice did not come back after a stop (no disk writes at all, so
the guest never reached the root mount). Bisecting in a throwaway probe VM found three independent
ways the pipeline broke Fedora's boot configuration:

1. **`kernel-core` reinstall deletes `/boot/initramfs-*.img`** and dnf5 here does not run the
   dracut regeneration, so the provisioned VM is unbootable after the first stop (first capture:
   `/boot` listing had no `initramfs`). Fixed: kernel packages are excluded from the base
   reinstall (they carry no man pages) and a `dracut --force` guard rebuilds the image if missing.
2. **`grub2-*` / `shim` reinstall rewrites the ESP stub** `/boot/efi/EFI/fedora/grub.cfg` with the
   image-build (mock/kiwi) prefix (`set prefix=($dev)/root/var/lib/mock/f45-kiwi-…/boot/grub2`),
   so the firmware finds grub but grub cannot find `/boot/grub2`. Fixed: the stub is restored to
   `search --no-floppy --fs-uuid --set=root <root UUID> / set prefix=($root)/boot/grub2 /
   configfile ($root)/boot/grub2/grub.cfg` (the original is kept as
   `meta/esp-grub.cfg.after-reinstall`).
3. **The program sweep rewrote `/boot`.** A probe run showed `/boot/loader/entries/*.conf`
   rewritten during the sweep (duplicated `rootflags=subvol=root`, `grub_users $grub_users` added);
   in the provisioned VM the post-capture restart never reached systemd. Fixed: the sweep and the
   subcommand probe now run under `unshare -m` with `/boot` and `/boot/efi` masked by a tmpfs
   (`in_vm_maskboot.sh`), the boot files are also backed up before and restored after, the
   bootloader tools are in the deny list, and the capture records any change
   (`raw/meta/vm-boot-config-changes.txt` = 0). With the mask the reboot check after the capture is
   **`running`, 0 failed units, 25 running services** (`data/vm/reboot-check-fedora-45.json`).

`PROV_REBOOT=1 sh harvest/vm/provision.sh <family>` runs the stop+start check inside the provision
stage, so a broken provisioned guest is caught where it broke. **Operational rule added to the
README:** run `trim.sh` while the captured guest is still running (it needs the guest up for
`fstrim`), do not stop it first.

## 11. Files changed

- `harvest/vm/`: `vmpin.py`, `in_vm_provision.sh`, `in_vm_align.sh`, `vmframe.py`,
  `frame_exclusions.json` (new), `in_vm_extra.sh`, `in_vm_system.sh`, `in_vm_capture.sh`,
  `in_vm_maskboot.sh` (new), `capture.sh`, `provision.sh`, `verify_vm.py`, `vmreport.py`,
  `removals.json`, `pins.json`, `README.md`; `harvest/in_container.sh` (`HELP_PAR`, deny list).
- `docs/2-research/data/program-surface/`: `VM-{pin,provision,capture,verify,trim,docs-parse}.json`
  (fedora-45 entry), `R-PROG-SUBCOMMANDS-fedora.md` (regenerated from the VM snapshot).
- `data/vm/{provision,capture,verify,trim,reboot-check}-fedora-45.json`,
  `data/vm/cards-vm-check.json`, `data/vm/trim-fedora-45.fstrim.txt`.
- snapshot `data/programs/fedora-45-arm64-2026-12-26/` (git-ignored), `data/cards-vm/fedora-45-…`,
  `data/docs-vm/fedora`.
- this report.

## 12. Notes, open items

- **`verify` additions**: documented doc absences (`kind: "doc"` in `removals.json`) and generic
  `/Users/<name>/` example paths inside doc corpora are allowlisted (counted); both fire only when
  a container comparison needs them — Ubuntu 26.04 still verifies unchanged.
- **Fedora frame = `@standard` only**; the dev frame (`@c-development`) stays the dev migration's
  task (`dev` snapshots use `prep-dev-fedora.sh`).
- **The cloud image's package set is older than `fedora:latest`** (see §1.4): a `dnf upgrade` is
  deliberately *not* part of provision (it would move the captured system away from the pinned
  image). A future `update-pin` bumps the image; the 21 documented absences would then mostly
  disappear.
- **`build_cards.py`/`check_cards.py` need `jsonschema`** — this run used a scratch venv
  (the plain `python3` here has no `jsonschema`); the pipeline scripts stay stdlib-only.
- **Man page case collisions** (`_exit.2`/`_Exit.2`, `PAM.7`/`pam.7`) collapse on the
  case-insensitive host; `organize.py` keeps one (documented in `removals.json` for Fedora).
- `retire.sh` untouched: the colima docker images (~22 GB) are still present, by instruction.
- Next: `debian-13` (dpkg branch, reuse the Ubuntu path), `alpine-3.24` (apk), `archlinux`
  (pacman), `opensuse-tumbleweed` (rpm/zypper), `gentoo` (emerge — needs its own image decision).
