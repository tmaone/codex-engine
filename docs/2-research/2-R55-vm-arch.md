# 2-R55 — VM snapshot pipeline, Arch Linux ARM (aarch64, rolling): built cloud image + native Lima VM replaces the container snapshot

| Field | Value |
|---|---|
| **Item** | Task 2-R55 — run the `harvest/vm/` pipeline (protocol 32 §4) for **Arch Linux ARM**: pin → create → provision → capture → organize → verify → trim; cards + docs parser on the VM snapshot |
| **Status** | **complete** — VM snapshot `data/programs/archlinux-arm64-2026-12-26/` (`source: vm`) verified **13/13** protocol-32 §5 checks (superset of the container snapshot: 9 + 7 documented absences, 0 lost; docs 19,405 vs 18,531 pages); frame aligned (cloud image 217 pkgs vs frame 145, missing 0, 72 VM-only extras); 0 leaks; cards 1,781 valid; docs parse 19,405 / 0 errors; trim 4,276 → 3,444 MiB; VM left stopped, present, reboot-checked (`running`) |
| **Basis** | protocol `32` v0.1, `22`, `25`, `27`; container snapshot `arch-arm64-2026-12-23` (Arch Linux ARM `menci/archlinuxarm`, 1,600 programs, 18,531 man pages post-2-R49; system landscape `data/system/arch-arm64-2026-12-25`, 398 unit-file service records, 850 `/etc` rows); `2-R52`/`2-R53`/`2-R54` pipeline; `harvest/prep-arch.sh` (frame = `man-db man-pages bash-completion`) |
| **Host** | macOS 27.3.1 arm64 · limactl 2.3.2 · `vmType: vz` · 4 vCPU / 4 GiB / 28 GiB sparse · no host mounts, no GUI, no containerd |
| **Artifacts** | snapshot `data/programs/archlinux-arm64-2026-12-26/` (576 MiB curated + 193 MiB raw, git-ignored) · `data/vm/{provision,capture,verify,trim}-archlinux.json`, `data/vm/reboot-check-archlinux.json`, `data/vm/cards-vm-check.json` · `docs/2-research/data/program-surface/VM-{pin,provision,capture,verify,trim,docs-parse}.json` · isolated stores `data/cards-vm`, `data/docs-vm` · pipeline changes in `harvest/vm/` + `harvest/in_container.sh` (§2) |

---

## 1. Verdict

**1. No bootable aarch64 Arch cloud image exists upstream for Lima — the image is built from
the official Arch Linux ARM rootfs tarball and pinned honestly.** The Lima `archlinux.yaml`
template's only aarch64 entry is the community `arch-boxes-arm v20220323` build
(`github.com/mcginty/arch-boxes-arm`, sha256 `2495262e…`): pinned first through the template
(`resolved_by template-latest+resolved`), created, and **it does not boot** — its ESP carries a
u-boot QEMU layout (`/Image`, `/Image.gz`, `/dtbs` — no `/EFI/BOOT/BOOTAA64.EFI`), so VZ stops
within one second (empty serial) and QEMU-EFI reports `BdsDxe: failed to load … Not Found /
No bootable option or device was found`. The official Arch Linux x86_64 cloud images
(`geo.mirror.pkgbuild.com/images/v20261215.640028/Arch-Linux-x86_64-cloudimg-*.qcow2`) are
x86_64 only; Arch Linux ARM publishes **rootfs tarballs** (`ArchLinuxARM-aarch64-latest.tar.gz`,
829,367,415 bytes, sha256 `42a4eeaa…`, served from `os.archlinuxarm.org` →
`va.us.mirror.archlinuxarm.org`; package mirrors `mirror.archlinuxarm.org` core/extra/alarm/aur).
`harvest/vm/arch_img_build.sh` turns that tarball into a cloud image (GPT: 512 MiB FAT32 ESP with
systemd-boot + `/Image` + `/initramfs-linux.img` + loader entries, 7 GiB ext4 root, cloud-init
26.2.1 NoCloud, openssh, systemd-networkd DHCP, cloud-utils/growpart), built inside an aarch64
Linux helper VM (no host mounts; the tarball is scp'd in). The pin records the derived qcow2
sha256 (`3bd6f238…`, what Lima verifies), the source tarball URL + sha256, the builder and the
rejected template image (`pins.json` `archlinux.built_image`). First boot under `vz` was READY
with cloud-init done, root grown to 27 GiB, 209 packages.

**2. The VM pipeline runs end to end for Arch Linux ARM through a new pacman branch** (§2) and
the VM snapshot is a **superset** of the container snapshot with no silent loss:
`pin → create → provision → capture → organize → verify → trim` yields **1,781 programs** vs
1,600 (0 lost, 9 documented + 190 new), **19,405 man pages** vs 18,531 (0 lost, 7 documented,
+881), **431 services** vs 398 unit-file records, **1,002 `/etc` entries** (394 files, 608
symlinks, 11 restricted hash-only). Verify is **13/13 PASS**; the leak check found nothing after
`vmsanitize.py` removed 8 credential items (guest SSH host keys ×3, pacman gnupg private key in
the packages tree, in the etc-extra tree and in the etc-extra tar, machine-id).

**3. What the VM adds is the system layer the container could only stub:** booted `systemd` as
PID 1 (`systemd 263 (263-1-arch)`, `is-system-running = running`, 15 running services, 0 failed,
455 unit files, default target `graphical.target`), the real Arch kernel
(`7.4.0-4-aarch64-ARCH`, `/proc/cmdline` `initrd=\initramfs-linux.img root=UUID=d6c1d330-… rw
quiet console=ttyAMA0 console=hvc0`, `sysctl -a` **1,111 keys**, 48 loaded modules, 5 modprobe
files, 160 udev rules), the full `/etc` tree, and a nine-area system landscape (state, kernel,
devices, network, logging, PAM/login 20 profiles + 48 modules, time/locale 4 locales, package DBs
217 installed / 18 explicit / **13,665** sync names, extra `/etc` tar 137 entries).
Card options 13,720 → **18,839**, doc-parsed options 15,604 → **17,814**.

**4. Provision is Arch-native and small:** the built image already carries documentation (no doc
stripping, no `!docs` option — nothing to un-exclude, no base reinstall), so provision is
`pacman -Syu --noconfirm` ("nothing to do": the tarball was current), then
`pacman -S --noconfirm --needed man-db man-pages bash-completion` (+8 packages, 209 → 217),
`mandb --quiet`. Frame alignment: the container frame (145 packages, `prep-arch.sh` =
menci/archlinuxarm base + man-db/man-pages/bash-completion) is a **strict subset** → missing 0,
72 VM-only extras (linux-aarch64, linux-firmware split, mkinitcpio, cloud-init/-utils,
cloud-guest-utils, dhcpcd, netctl, openssh, sudo, python stack …), verdict `aligned` without a
single install. Doc versions: `man-db 2.13.3-1`, `man-pages 6.20-1`, `bash-completion 2.19.0-1`
(container: 2.13.3-1 / 6.20-1 / 2.19.0-1). `PROV_REBOOT=1`: booted back `running` on the same
kernel.

**5. One pipeline hazard was found and fixed in the sweep:** on Arch `/bin/vi` is vim and
`vi -C -u NONE help` ignores the sweep's `timeout 1` (SIGTERM); one worker hung for 10 minutes
until the vim process was killed. `harvest/in_container.sh` now calls `timeout -k 2 1`
(SIGKILL after 2 s) where coreutils timeout supports it (busybox keeps the plain form).
The capture's own timing: 17 min including that hang; provision 30 s + reboot 30 s; organize 38 s;
verify ~10 s; trim ~20 s; card build 46 s; docs parse 10 s.

**6. Trim is real:** `fstrim -av` **23.9 GiB** on `/` and 285.2 MiB on `/boot`; instance dir
**4,276 → 3,444 MiB** (832 MiB reclaimed), disk file 4,255 → 3,423 MiB allocated of 28,672 MiB
apparent. The instance is larger than the other families because the built image is a full
2.1 GiB Arch Linux ARM rootfs (kernel, firmware, python/cloud-init) on a 7 GiB root that grew to
27 GiB. VM left **stopped, present** (`codex-archlinux`); `retire.sh` not run, docker untouched.

**7. No blockers.** 16 documented absences (9 versioned shared-library file names where the VM is
*newer* than the container image, 7 case-collision man-page aliases) and 1 pruned zero-byte doc
file (`os/docs/doc/libnsl/AUTHORS`, empty in the container too).

---

## 2. What changed in the pipeline for Arch

| file | change |
|---|---|
| `arch_img_build.sh` (new) | build the aarch64 cloud image from `ArchLinuxARM-aarch64-latest.tar.gz`: GPT (512 MiB ESP + ext4 root), `pacman-key --init --populate archlinuxarm` (the tarball ships no keyring), `pacman -Sy cloud-init openssh sudo cloud-utils`, systemd-boot (`EFI/BOOT/BOOTAA64.EFI` from the rootfs, `loader/entries/arch.conf` naming `/Image` + `/initramfs-linux.img`, root by UUID), fstab (ESP at `/boot`), cloud-init wants links written explicitly (cloud-init 26.x: `cloud-init-main/local/config/final` → `cloud-init.target` → `multi-user.target.wants`; `systemctl enable cloud-init` fails in a chroot, no such unit), systemd-networkd + resolved + DHCP fallback, `/etc/machine-id` emptied, `qemu-img convert -c` |
| `vmpin.py` | Arch family plan: `frame_packages ["man-db","man-pages","bash-completion"]`, expected doc versions 2.13.3 / 6.20 / 2.19.0; `local_image` block for a **built** image — `cmd_pin` records the derived qcow2 sha256 (`digest_source built-at-pin:sha256 …`) plus `built_image` (builder, layout, provenance, source tarball URL/mirror/sha256/bytes/date, rejected template image, tarball verified flag) instead of resolving a template image |
| `in_vm_provision.sh` | **pacman branch**: `packages_before`, `base_packages.txt`, `pacman -Syu --noconfirm`, `pacman -S --noconfirm --needed <frame + doc packages>`, `pacman -Q` / `pacman -Qi` (pkg-info), `descriptions.tsv` from `-Qi`, `versions.tsv`, `pacman -Slq` → `repo_pkgnames.txt` (13,665), `mandb --quiet`; no un-exclude, no base reinstall (Arch ships docs) |
| `in_vm_align.sh` | pacman in the helpers: `package_available` (`pacman -Si` / `-Q`), `pkg_version` (`pacman -Q`), `pkg_dump` (`-Q`, `-Qi`, descriptions); install step `pacman -S --noconfirm --needed` |
| `vmframe.py` | `installed()` reads `pacman -Q` (`name version`, whitespace separated 2-column) — without it both sides parsed as 0 packages |
| `in_vm_extra.sh` / `in_vm_system.sh` | pacman branches: installed count + sync-db name count; packages area: `pacman-packages.tsv`, `-Qi`, explicit (`-Qe`), deps (`-Qd`), foreign (`-Qm`), `pacman --version`, `pacman-conf`, `pacman -Dk`, DB/cache listings, `pacman.conf`, `/etc/pacman.d`, sync names (13,665); facts `installed_packages`, `installed_explicit`, `repo_pkg_names`; extra `/etc` tar paths `etc/pacman.conf etc/pacman.d etc/systemd/boot etc/mkinitcpio.conf etc/mkinitcpio.conf.d etc/makepkg.conf` |
| `vmsanitize.py` | `prune_empty()`: zero-byte files in the unattached doc corpora (`os/{docs,info,help,completions}`) carry no content and fail `structural_zero_byte`; they are dropped and recorded in `os/zero-byte-removed.json`. Program help forms are **not** pruned (an empty `<n>.out` is a real capture; rc stays in `<n>.rc`) |
| `removals.json` | archlinux block: 9 versioned library names (VM newer) + 7 case-collision man-page aliases, each with reason and the VM's replacement name |
| `harvest/in_container.sh` | sweep timeout `timeout 1` → `timeout -k 2 1` where supported (vim ignores SIGTERM; 2-R55 archlinux hung the sweep on `vi help`) |

Nothing else: capture, organize, verify, trim, report, cards and docs parser ran unchanged.

## 3. Pin and VM definition (protocol 32 §2–§3)

| field | value |
|---|---|
| family / version | `archlinux` · Arch Linux ARM (`ID=archarm`, `ID_LIKE=arch`, rolling) · expected `VERSION_ID` none (rolling) |
| template | `archlinux.yaml` (image replaced by the built cloud image; `templates/_images/archlinux.yaml` aarch64 entry rejected, §1) |
| source | `http://os.archlinuxarm.org/os/ArchLinuxARM-aarch64-latest.tar.gz` → `http://va.us.mirror.archlinuxarm.org/os/ArchLinuxARM-aarch64-latest.tar.gz` · 829,367,415 B · sha256 `42a4eeaa038994ffd31fa173256ef2f0ef511358eeb41b9ea1f8626391b9b319` · downloaded 2026-12-26 |
| image (pinned) | `data/vm/images/Arch-Linux-aarch64-cloudimg-2026-12-26.qcow2` · 936 MiB qcow2 (7.52 GiB virtual) · sha256 `3bd6f2382d7645b72e1928efb85419c4ebd942a317a5d1a87f39106048c2d9c3` · `digest_source built-at-pin:sha256` · `resolved_by built-from-official-tarball` |
| release / date | `rolling` · 2026-12-26 · pinned 2026-12-26 (UTC) |
| VM | `vmType: vz`, aarch64, 4 CPU, 4 GiB, 28 GiB sparse, `mounts: null`, `containerd: false`, no GUI, SSH only |
| boot | cloud-init ~25 s to READY · PID 1 `systemd 263 (263-1-arch)` · `/dev/vda1` 511M ESP `/boot` · `/dev/vda2` 27G ext4 `/` (growpart) · kernel `7.4.0-4-aarch64-ARCH` |

## 4. Provision and frame alignment

`VM-provision.json`: `packages_before` **209** → `packages_after` **217** (+8); docs pages
**8,743 → 14,307** (+5,564, files in `/usr/share/man/man*`). pacman commands (all `rc=0`):
`pacman -Syu --noconfirm` (nothing to do); `pacman -S --noconfirm --needed man-db man-pages
bash-completion` (installed db5.3, perl 5.44.0-1, groff 1.24.2-1, libpipeline, less 710-1,
man-db 2.13.3-1, man-pages 6.20-1, bash-completion 2.19.0-1); `mandb --quiet`.

| step | packages | docs pages | source |
|---|---|---|---|
| as-shipped built image (before any install) | **209** | 8,743 (man1 708 · man2 4 · man3 11,866 · man5 208 · man7 468 · man8 783) | `data/vm/prov/archlinux/out/meta/packages_before.tsv`, `docs_before.tsv` |
| after `-Syu` + frame + doc packages | 217 | 14,307 (man0 1 · man0p 82 · man1 1,027 · man1p 175 · man2 517 · man2const 362 · man2type 10 · man3 14,369 · man3attr 4 · man3const 18 · man3head 3 · man3p 882 · man3type 88 · man4 40 · man5 390 · man6 1 · man7 656 · man8 793 · man9 1) | `…/meta/packages.tsv`, `docs_after.tsv` |
| container frame (`arch-arm64-2026-12-23` pacman DB) | 145 | 18,531 | `os/package-db/packages.tsv` |
| **delta** | **missing 0** (no exclusions, nothing installed); 72 VM-only extras (linux-aarch64, linux-firmware*, mkinitcpio*, cloud-init, cloud-utils, cloud-guest-utils, cloud-image-utils, cdrtools, dhcpcd, netctl, net-tools, nano, gpm, fuse3, libyaml …) | VM man pages ⊇ container (+881 pages, 7 documented aliases) | `align-before.json` / `align-after.json` |

No GUI package, nothing removed. Post-provision reboot check (`PROV_REBOOT=1`): `state=running`,
`kernel=7.4.0-4-aarch64-ARCH`.

## 5. Capture (protocol 32 §4)

`in_vm_capture.sh` (root): (1) `in_vm_extra.sh` — init identity (`systemd`), `is-system-running`
(`running`), default target, 15 running units, 0 failed, kernel, sysctl/module/udev counts,
217 packages / 13,665 sync names; (2) `in_vm_system.sh` — 9-area landscape; (3)
`os_services_in_container.sh` — units / `list-unit-files` / `show` samples, sysctl,
`/proc/cmdline`, udev, `/etc` tree root-enabled; (4) `in_container.sh` — census of 5,162 entries
→ **1,781 unique names**, pacman owners (161 distinct, 0 unowned), tars of
`usr/share/{man,info,doc,help,bash-completion,zsh,fish,doc-base}`, package DB, 10 help forms per
program at **HELP_PAR=6**, run under the `/boot` mask (`in_vm_maskboot.sh`); then the subcommand
pass in-VM: 207 depth-1 nodes (828 probes) + 142 depth-2 (568 probes) → **1,396 records**, 35
programs, 1,121 help-like (container: 744 records). Boot-config changes by the sweep: **0**.

**One hazard during the sweep:** `/bin/vi` is vim; `vi -C -u NONE help` ignores the `timeout 1`
SIGTERM and wedged a worker (hold at 1,728 / 1,781 names for 10 min) until the vim + timeout
processes were killed; the sweep then finished. Fixed in `harvest/in_container.sh` (§2). The
`vi`/`vim` forms released that way are recorded as empty output with a non-zero rc.

## 6. Verify (protocol 32 §5) — `data/vm/verify-archlinux.json`

| # | check | result |
|---|---|---|
| 1 | `non_empty` | PASS — programs 1,781 (floor 1,600), docs 19,405, services 431, init `systemd`, systemd `running` |
| 2 | `superset_programs` | PASS — 1,781 vs 1,600: lost **0**, documented 9, new 190 |
| 2 | `superset_docs` | PASS — 19,405 vs 18,531 pages: lost **0**, documented 7, new 881 |
| 2.5 | `frame_alignment` | PASS — cloud 217 → 217 pkgs; frame 145 ⊂ VM, missing 0, remaining 0 |
| 3 | `structural_meta` | PASS — 1,781 dirs, 0 meta.json missing, 1,781 jsonl records, 0 drift |
| 3 | `structural_man_parse` | PASS — 19,405 pages parsed by the roff reader, 0 errors, 0 zero-byte |
| 3 | `structural_zero_byte` | PASS — 0 zero-byte files in os/{docs,info,help,completions} (1 pruned, empty in the container too: `os/docs/doc/libnsl/AUTHORS`) |
| 3 | `structural_symlinks` | PASS — 790 symlinks, 648 dangling (unit masks → `/dev/null`) |
| 3 | `structural_manifest` | PASS — 91,717 files, 0 bad sha256, 0 missing, 0 unlisted (373.2 MiB curated) |
| 4 | `spot_reread` | PASS — 20 deterministic programs re-read from disk = 20/20 |
| 5 | `root_fields` | PASS — 11 restricted `/etc` rows (shadow hash-only, 0 content copies), `sysctl -a`, `/proc/cmdline`, 5 modprobe files, 160 udev rules |
| 6 | `leak_check` | PASS — 91,717 files scanned, 0 leaks; 49 doc examples + 18 public-key texts allowlisted; 8 redacted credential items verified absent |
| 7 | `system_layer` | PASS — 9/9 areas, no fact empty (20 PAM profiles, 48 modules, 4 locales, 13,665 sync names …) |

**Documented absences** (`harvest/vm/removals.json`, archlinux — each fails verify if not listed):

- **9 versioned shared-library file names, VM newer** (`kind: program`): `libarchive.so.13.8.11`
  → `13.8.12` (libarchive 3.8.11-2 → 3.8.12-2); `libglib-2.0.so.0.9000.2`,
  `libgio-2.0.so.0.9000.2`, `libgmodule-2.0.so.0.9000.2`, `libgobject-2.0.so.0.9000.2`,
  `libgthread-2.0.so.0.9000.2`, `libgirepository-2.0.so.0.9000.2` → `…9000.3` (glib2 2.90.2-1 →
  2.90.3-1); `libsystemd.so.0.45.0` → `0.46.0`, `libudev.so.1.7.15` → `1.7.16` (systemd-libs
  262.3-1 → 263-1). The soname links are present; the container image is simply an older update.
- **7 case-collision man-page aliases** (`kind: doc`): `man3/OPENSSL_VERSION_BUILD_METADATA.3ssl`,
  `man3/OPENSSL_version_minor.3ssl`, `man3/OPENSSL_version_patch.3ssl`,
  `man3/OSSL_trace_begin.3ssl`, `man3/OSSL_trace_end.3ssl`, `man3/_Exit.3`, `man8/PAM.8` — the
  VM's man tar carries **both** case spellings (checked in `raw/tar/usr_share_man.tar`); the
  case-insensitive macOS host keeps one (`OPENSSL_version_build_metadata`, `OPENSSL_VERSION_MINOR`,
  `OPENSSL_VERSION_PATCH`, `OSSL_TRACE_BEGIN`, `OSSL_TRACE_END`, `_exit.3`, `pam.8`); the container
  snapshot kept the other spelling.

**Discrepancy table (VM vs container).**

| metric | container `…-2026-12-23` | VM `…-2026-12-26` | delta |
|---|---|---|---|
| programs (unique names) | 1,600 | **1,781** | +190 new, 0 lost (9 documented) |
| programs with man / man files attached | 839 / 1,028 | 941 / 1,134 | +102 / +106 |
| programs with help capture (10 forms) | 1,562 | 1,739 | +177 |
| programs with completions | 193 (229 files) | 204 (249 files) | +11 / +20 |
| programs with a `/usr/share/doc` dir | 503 | 542 | +39 |
| distinct owning pacman packages | 123 | 161 | +38 (0 unowned) |
| programs added for docs | 65 | 65 | 0 |
| man pages in `os/man` (records) | 18,531 | **19,405** | +881, 0 lost (7 documented) |
| `os/info` / `os/docs` files | 107 / 567 | 112 / 720 | +5 / +153 |
| services records | 398 (systemd unit files only, no runtime state) | **431** (systemd 431: 253 service, 77 target, 77 socket, 9 mount, 8 timer, 3 slice, 3 path, 1 automount) | +33, real state |
| `/etc` entries / files / symlinks / restricted | 850 / 266 / 584 / 6 | 1,002 / 394 / 608 / 11 | +152 / +128 / +24 / +5 |
| system layer areas | none | 9 (state, kernel, devices, network, logging, pam, time, packages, etc-extra) | new |
| `systemctl` present / state | present (no systemd to talk to) | present, `running`, 0 failed, 15 running | new |
| kernel / cmdline | colima VM's | `7.4.0-4-aarch64-ARCH` / `initrd=\initramfs-linux.img root=UUID=d6c1d330-… rw quiet console=ttyAMA0 console=hvc0` | new |
| subcommands: records | 744 | 1,396 (207 + 142 nodes, 35 programs) | +652 |
| cards (valid) | 1,600 (1,600) | 1,781 (1,781) | +181 |
| card options | 13,720 | 18,839 | +5,119 |
| card positionals / env vars / config files | 482 / 324 / 195 | 578 / 615 / 377 | +96 / +291 / +182 |
| description in the 400–1,000-word band (G8) | 342 | 398 | +56 |
| docs parse: records / options / pages with options | 18,531 / 15,604 / 1,035 | 19,405 / 17,814 / 1,118 | +874 / +2,210 / +83 |
| docs level split program / system / development | 1,137 / 1,773 / 15,621 | 1,203 / 1,880 / 16,322 | +66 / +107 / +701 |

## 7. What the VM adds — the system landscape (`os/system`, `os/services`, `os/etc`)

| area | evidence captured |
|---|---|
| **init / services** | `ps -p 1` → `systemd`; `is-system-running` = `running`; default target `graphical.target`; 15 running services, 0 failed, 234 units, 455 unit files; 431 service records (systemd 431: 253 service, 77 target, 77 socket, 9 mount, 8 timer, 3 slice, 3 path, 1 automount; enablement enabled 21 / disabled 113 / static 282 / indirect 15; descriptions 100 %); 32 unit dirs, 714 unit files, 785 symlinks; `systemctl show` samples, `systemd-analyze` time/blame/critical-chain |
| **kernel** | `7.4.0-4-aarch64-ARCH`; `/proc/cmdline`; `sysctl -a` **1,111 keys**; 48 loaded modules; `/proc/{version,filesystems,devices,sys}`; `/boot` listing (Image, Image.gz, initramfs-linux.img, dtbs, EFI, loader); 5 modprobe/modules-load files; 77 `/sys/class` families |
| **devices** | `/dev`, `/dev/disk/by-id`, `lsblk`, `/proc/partitions`, `udevadm info --export-db`, 160 udev rule files |
| **network** | `ip -br link/addr/route`, `ip neigh`, `ss -tulpn`, `hostnamectl`, `/etc/resolv.conf`, hosts, nsswitch, systemd-networkd + netctl config; 3 interfaces |
| **logging** | `journalctl --disk-usage`/`--header`, boot log tail (120 lines), `/var/log` listing, journald/logrotate configs |
| **PAM / login** | 20 `pam.d` profiles, 48 PAM modules (`/usr/lib/security`), `login.defs`, `/etc/security`, passwd/group field listings, shadow metadata (hash-only) |
| **time / locale** | `timedatectl`, `localectl`, `locale` (`LANG=en_US.UTF-8`), `locale -a` (4), `/etc/localtime` → Europe/Stockholm, `locale.conf`, `vconsole.conf` |
| **package DBs** | 217 installed (`pacman-packages.tsv`), `pacman -Qi`, explicit 18 (`-Qe`), deps (`-Qd`), foreign (`-Qm`), `pacman-conf`, `pacman -Dk`, `/var/lib/pacman` + sync DB listings, `/etc/pacman.conf`, `/etc/pacman.d` (mirrorlist, gnupg), **13,665** sync names (`pacman -Slq`) |
| **extra `/etc`** | 137-entry tar + extracted tree (pacman.conf, pacman.d, systemd/boot, mkinitcpio.conf, makepkg.conf, ssh/sshd_config, security, login.defs, profile.d, skel, systemd …) |
| **`/etc` tree** | `etc-tree.tsv` 1,002 rows (path, type, size, mtime, mode, sha256, restricted, link target); 394 content files, 608 symlinks, 11 restricted (hash only); 257 content copies |

## 8. Second line: cards and docs parser on the VM snapshot

Isolated stores (`data/cards-vm`, `data/docs-vm`; the container stores `data/cards`,
`data/docs` are untouched):

- `cards/build_cards.py --snapshots archlinux-arm64-2026-12-26 --out data/cards-vm` — **1,781
  cards, 1,781 valid, 0 invalid, 0 quarantined**, 18,839 options, 578 positionals, 615 env vars,
  377 config files, G8 span contract 1,781/1,781, description in band 398, short of target 1,382,
  desc words 440,446, 46 s (needs `jsonschema` — scratch venv).
- `cards/check_cards.py --root data/cards-vm --json data/vm/cards-vm-check.json` — valid 1,781,
  invalid 0, per-field records 15 × 1,781, G7 provenance 0 failures (26,831 prov lines), G1 116
  rejected candidates logged.
- `probes/docs/parse.py --snapshots archlinux-arm64-2026-12-26 --cards-root data/cards-vm --docs
  data/docs-vm --out-json …/VM-docs-parse.json` — **19,405 pages, 19,405 records, 0 errors**,
  17,814 options on 1,118 pages, see-also 22,327 resolved / 29,839 stubs, cross-links 1,089 card /
  23 config, level split program 1,203 / system 1,880 / development 16,322, wall 9.8 s, mandoc
  cross-check 400/400.

## 9. Trim (protocol 32 §6)

| measure | value |
|---|---|
| `~/.lima/codex-archlinux` before fstrim (after capture + reboot check) | 4,276 MiB |
| `fstrim -av` inside | `/` **23.9 GiB** · `/boot` 285.2 MiB |
| after stop | **3,444 MiB** (832 MiB reclaimed) · disk file 4,255 → **3,423 MiB** allocated, 28,672 MiB apparent |

VM left **stopped, present** (`codex-archlinux`); `limactl delete` frees it. `retire.sh` not run.

## 10. Files changed

- `harvest/vm/`: `arch_img_build.sh` (new), `vmpin.py`, `in_vm_provision.sh`, `in_vm_align.sh`,
  `vmframe.py`, `in_vm_extra.sh`, `in_vm_system.sh`, `vmsanitize.py`, `removals.json`, `pins.json`,
  `README.md`; `harvest/in_container.sh` (timeout `-k`).
- `docs/2-research/data/program-surface/`: `VM-{pin,provision,capture,verify,trim,docs-parse}.json`
  (archlinux entry), `R-PROG-SUBCOMMANDS-archlinux.md` (regenerated from the VM snapshot).
- `data/vm/{provision,capture,verify,trim}-archlinux.json`, `data/vm/reboot-check-archlinux.json`,
  `data/vm/cards-vm-check.json`, `data/vm/trim-archlinux.fstrim.txt`, build/capture/cards logs.
- snapshot `data/programs/archlinux-arm64-2026-12-26/` (git-ignored), `data/cards-vm/archlinux-…`,
  `data/docs-vm/archlinux`.
- images `data/vm/images/ArchLinuxARM-aarch64-latest.tar.gz` (source tarball, 829 MB),
  `data/vm/images/Arch-Linux-aarch64-cloudimg-2026-12-26.qcow2` (built, 936 MiB); the rejected
  template image (2022 arch-boxes, 617 MiB) was deleted after the failed boot test.
- this report.

## 11. Notes, open items

- **The template's aarch64 Arch image is a dead end** (community arch-boxes-arm v20220323: no
  EFI loader, u-boot QEMU layout). `arch_img_build.sh` is the reproducible path; a future
  `update-pin` for Arch means re-downloading the ALARM tarball, rebuilding the image, re-pinning
  (the pin records tarball sha256 + derived image sha256 + date).
- **Built image needs `pacman-key --init --populate archlinuxarm`** before any install (the ALARM
  tarball ships no keyring); the image ships `cloud-init 26.2.1-1` whose `cloud-init-main.service`
  single-process unit needs explicit `cloud-init.target.wants` links in a chroot build.
- **Kernel moved once**: the built image booted `7.1.6-1-aarch64-ARCH`; the chroot `pacman -Sy`
  during the build upgraded `linux-aarch64` to `7.4-4` and the package hook regenerated
  `/boot/initramfs-linux.img`; after provision the VM boots `7.4.0-4-aarch64-ARCH` on the same
  ESP `/Image` (systemd-boot entry `/Image` + `/initramfs-linux.img`, names unchanged).
- **Arch roll semantics**: provision is `pacman -Syu` + the doc/frame packages. The container image
  (menci/archlinuxarm, Dec 2026) lags by one update for libarchive, glib2 and systemd — the 9
  documented library-name absences are that lag, not losses; an `update-pin` rebuild closes them.
- **Zero-byte docs**: upstream packages ship empty doc files (libnsl `AUTHORS`); `vmsanitize.py`
  now prunes zero-byte files from the unattached doc corpora and records them
  (`os/zero-byte-removed.json`); the container snapshot has the same file (0 bytes).
- **Sweep timeout**: `timeout 1` (SIGTERM) is not enough for vim; `-k 2` added. The
  card/doc numbers are unaffected (vi/vim help forms are recorded with an empty capture either way).
- **`build_cards.py`/`check_cards.py` need `jsonschema`** — scratch venv as in 2-R53/2-R54.
- `retire.sh` untouched: the colima docker images are still present, by instruction; the container
  snapshot `arch-arm64-2026-12-23` (and `data/system`, `data/packages` for arch) stay in `data/`
  (superset verified, eligible for retirement once the last family is migrated).
- Next: `alpine-3.24` (apk — Lima template has 3.24/3.25 arm64 images), `opensuse-tumbleweed`
  (rpm/zypper), `gentoo` (emerge — needs its own image decision).
