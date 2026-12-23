# R-PROG-DATASET — NixOS row, full `environment.systemPackages`-sized profile

**Snapshot (new):** `data/programs/nixos-system-26.11-arm64-2026-12-23/` (git-ignored, 406 MB)
**Snapshot (old, renamed):** `data/programs/nixos-minimal-26.11-arm64-2026-12-23/` — was
`nixos-26.11-arm64-2026-12-23` (481 programs, 42 attrs); kept unchanged apart from the directory
name and the `naming_note`/`renamed` fields in `_snapshot.json` / `_image.txt`.
**Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md` (§3 family 9, §5)
**Harness:** `docs/3-implementation/dataset-harness/prep-nixos-system.sh` (new),
`organize-nixos.py` (reads `nix-system-attrs.txt`, family via `--family`)
**Date:** 2026-12-23 · arm64 native · image digest `sha256:c6d705b3…f0c90` · nixpkgs channel
revision `ff8c1669a92f2e940794464130164ea73ed8c9a6` (version 26.11)

---

## 1. What changed vs the 481-program row

Same image (`nixos/nix:latest`), same route (`nix-env -iA` single call from the image's nixpkgs
channel), same prep/census/materialise logic. Only the profile grew from **42 attrs to 89 attrs**:

| Group | Attrs | Source (nixos/modules, channel revision above) |
|---|---|---|
| frame (unchanged) | 37 | `config/system-path.nix` corePackages (29) + defaultPackages (perl rsync strace) + `tasks/network-interfaces.nix` corePackages (host hostname iproute2 iputils nettools) |
| docs (unchanged) | 5 | `man-pages texinfoInteractive bash-completion zsh fish` (man rendering, `info`, completions) |
| **system (new)** | **47** | see below |
| total | **89** | |

### New system attrs (47) — exact list

```
systemd

nixos-rebuild nixos-install nixos-enter nixos-option nixos-build-vms

w3m-nographics testdisk ms-sys efibootmgr efivar parted gptfdisk ddrescue ccrypt cryptsetup
vim fuse3 sshfs-fuse socat screen tcpdump sdparm hdparm smartmontools pciutils usbutils
nvme-cli unzip zip jq

e2fsprogs dosfstools xfsprogs btrfs-progs f2fs-tools ntfs3g cifs-utils

shadow sudo dbus kmod logrotate file psmisc cronie gnupg
```

### Provenance of each group

* **systemd suite (1 attr, 71 new programs)** — `system/boot/systemd.nix:634`
  `environment.systemPackages = [ cfg.package ]`, added to every NixOS system. Attr `systemd`
  = `systemd-262.2` (`systemctl`, `journalctl`, `loginctl`, `timedatectl`, `systemd-analyze`,
  `systemd-run`, `systemd-tmpfiles`, `systemd-detect-virt`, `udevadm`, `bootctl`, …). `udev` was
  not installed separately: that attr resolves to `systemd-minimal-libs` (alias), and `udevadm`
  ships in the `systemd` output.
* **nixos-\* tools (5 attrs, 5 programs)** — `installer/tools/tools.nix` `mkToolModule`
  (default-on when `nix.enable && !system.disableInstallerTools`): `nixos-rebuild` resolves to
  `nixos-rebuild-ng-26.11` (provides `nixos-rebuild`), `nixos-install`, `nixos-enter`,
  `nixos-option-26.11`, `nixos-build-vms`.
  **Not nixpkgs attributes:** `nixos-generate-config`, `nixos-version`, `switch-to-configuration`,
  `nixos-help` are `config.system.build.*` / module-generated scripts (see §5).
* **Installer/base profile (25 attrs, ~110 programs)** — `profiles/base.nix`, imported by
  `installer/cd-dvd/installation-cd-base.nix` (the minimal ISO is
  `installation-cd-minimal.nix` = `profiles/minimal.nix` + `installation-cd-base.nix`). The list
  matches `base.nix` one-to-one: `w3m-nographics testdisk ms-sys efibootmgr efivar parted gptfdisk
  ddrescue ccrypt cryptsetup vim fuse3 sshfs-fuse socat screen tcpdump sdparm hdparm smartmontools
  pciutils usbutils nvme-cli unzip zip jq`. (`w3m-nographics` installs package `w3m-0.5.6`.)
* **Filesystem tools (7 attrs, ~114 programs)** — `base.nix` sets
  `boot.supportedFilesystems = ext2 ext3 ext4 btrfs cifs f2fs ntfs vfat xfs (+zfs)`; the
  `tasks/filesystems.nix` per-fs modules put `fsPackages` into `environment.systemPackages`
  (`environment.systemPackages = config.system.fsPackages`). Installed: `e2fsprogs dosfstools
  xfsprogs btrfs-progs f2fs-tools ntfs3g cifs-utils`. `zfs` deliberately skipped (kernel-module
  package, out of scope like kernel/firmware).
* **Base system tools (9 attrs)** — `kmod` (`system/boot/modprobe.nix:90`), `dbus`
  (`services/system/dbus.nix:139`, enabled by default), `sudo` (`security/sudo.nix:319`),
  `shadow` (`config/users-groups.nix`; note the frame's `su` attr is already `shadow.su`, so the
  package name was present but only the `su` output: `shadow` adds 26 new programs — `passwd`,
  `login`, `useradd`, `groupadd`, `vipw`, `chage`, …). `logrotate` is the default log-rotation tool
  (`services/logrotate` is enabled when settings are declared). `file`, `psmisc`, `cronie`, `gnupg`
  were added at the owner's request ("file, psmisc, … cron?, … gnupg?"); **they are not in
  NixOS's default systemPackages** (cron is off by default, gnupg is opt-in), so they are
  documented as owner-requested extras rather than module defaults.
* **Already present via frame/image** (not re-added as attrs): `openssh` and `wget` are in the
  image's default profile (16 packages); `curl`, `procps`, `util-linux`, `gnutar` (tar),
  `gzip`, `bzip2`, `xz`, `zstd`, `less`, `perl`, `iproute2`, `iputils`, `nettools` (net-tools)
  are in the frame.
* **Skipped:** `python3` (dev, per instruction); `zfs`; `udev` alias; NetworkManager/`nmtui`
  (enabled by `profiles/installation-device.nix`, a service choice, not `base.nix`);
  `busybox`/`stdenvNoCC` (`system.extraDependencies`, not systemPackages);
  `polkit` (`security.polkit.enable` needed for polkitd/pkexec, service-level).

### Non-goals kept

No nixos-rebuild/system rebuild, no VM, no NixOS module evaluation. `systemd` and the `nixos-*`
tools are only **installed into the profile** (binaries + man + completions); nothing is started
and the container is still not a booted NixOS system (no `/run/current-system`).

## 2. Counts — old (`nixos-minimal`) vs new (`nixos-system`)

| Metric | nixos-minimal | **nixos-system** | Δ |
|---|---|---|---|
| attrs installed (frame + system + docs) | 42 (37+0+5) | **89 (37+47+5)** | +47 |
| profile packages (`nix-env -q`) | 49 | **95** | +46 |
| `programs_total` (unique names) | 481 | **838** | **+357 (+74.2 %)** |
| — image default (16 packages) | 174 | 174 | 0 |
| — frame / system | 294 | **651** | +357 |
| — `programs_added_for_docs` | 13 | 13 | 0 |
| programs by new package (top) | — | systemd 71, gnupg 30, shadow 26, e2fsprogs 25, xfsprogs 25, ntfs3g 24, f2fs-tools 11, btrfs-progs 10, dosfstools 10, cifs-utils 9, dbus 9, vim 9, kmod 7, psmisc 7, socat 7, sudo 7, ccrypt 5, unzip 5, cronie 4, gptfdisk 4, usbutils 4, zip 4, cryptsetup 3, pciutils 3, sdparm 3, sshfs-fuse 3, testdisk 3, ddrescue 2, efibootmgr 2, efivar 2, fuse 2, parted 2, screen 2, smartmontools 2, tcpdump 2, w3m 2, file 1, hdparm 1, jq 1, logrotate 1, ms-sys 1, nixos-build-vms 1, nixos-enter 1, nixos-install 1, nixos-option 1, nixos-rebuild-ng 1, nvme-cli 1 | |
| `with_man` | 430 (89.4 %) | **726 (86.6 %)** | +296 |
| `man_files` attached to programs | 498 | **847** | +349 |
| `with_help_capture` (10 forms) | 464 (96.5 %) | **799 (95.3 %)** | +335 |
| programs without help capture | 17 (DENY list) | 39 (DENY list + 0-form wrappers/aliases) | |
| `with_completions` | 123 | **172** | +49 |
| profile packages after | 49 | 95 | +46 |
| profile env store path | `6bi9pdh6…-user-environment` | `5n0nxnpv…-user-environment` | |
| store paths after install | 1 675 | 2 729 | +1 054 |
| store-wide man / bin files (record only) | 6 726 / 654 | 8 845 / 1 161 | |
| snapshot size | 224 MB | 406 MB | |
| harvest wall-clock | 83 s | **169 s** (16:37:05Z→16:39:54Z) | |

Every added program has `meta.json`, `sha256`, `real_size`; `origin=frame` (or `docs` for the 13
unchanged doc-package programs). Two names are dual-path (`sh`, `env`): the image keeps `/bin/sh`
and `/usr/bin/env` while the profile also provides them, so the after-census has 840 entries → 838
unique names (same dedupe behaviour as the minimal row, which had 481/481).

### Exact attr list (89)

```
# frame (37)
acl attr bashInteractive bzip2 coreutils-full cpio curl diffutils findutils gawk getent
getconf gnugrep gnupatch gnused gnutar gzip xz less libcap ncurses netcat mkpasswd procps su
time util-linux which zstd perl rsync strace host hostname iproute2 iputils nettools
# system (47) — new
systemd
nixos-rebuild nixos-install nixos-enter nixos-option nixos-build-vms
w3m-nographics testdisk ms-sys efibootmgr efivar parted gptfdisk ddrescue ccrypt cryptsetup
vim fuse3 sshfs-fuse socat screen tcpdump sdparm hdparm smartmontools pciutils usbutils
nvme-cli unzip zip jq
e2fsprogs dosfstools xfsprogs btrfs-progs f2fs-tools ntfs3g cifs-utils
shadow sudo dbus kmod logrotate file psmisc cronie gnupg
# docs (5)
man-pages texinfoInteractive bash-completion zsh fish
```

Wired in `prep-nixos-system.sh`: one `nix-env -iA` call (a second call fails with
`bad 'meta.outputsToInstall'`, R-PROG-DATASET-nixos.md §5); attrs recorded as
`meta/nix-frame-attrs.txt` (37), `meta/nix-system-attrs.txt` (47), `meta/nix-doc-attrs.txt` (5)
and surfaced in `_snapshot.json.frame.{attrs,system_attrs,doc_attrs}`. `prep-nixos.sh` is
untouched and still reproduces the minimal row.

## 3. Operational note (memory)

The enlarged single `nix-env -iA` call is memory-hungry during nixpkgs evaluation + closure
download. First run on the 4 GiB colima VM was SIGKILLed (`nix-env rc=137`, OOM) after ~900
download lines; it also took the VM down. Re-run on the 8 GiB VM succeeded in 169 s. Reproduce
with a Docker VM of ≥ 8 GiB RAM.

## 4. Harness / repo edits

* **new** `docs/3-implementation/dataset-harness/prep-nixos-system.sh` — copy of `prep-nixos.sh`
  with the expanded attr list and the extra `nix-system-attrs.txt` record; dirs/census and the
  `/usr/share` dereference are unchanged.
* `docs/3-implementation/dataset-harness/organize-nixos.py` — reads `nix-system-attrs.txt`
  (`frame.system_attrs`), updated `nix.route` text. Layout/schema unchanged.
* **renamed** `data/programs/nixos-26.11-arm64-2026-12-23` →
  `data/programs/nixos-minimal-26.11-arm64-2026-12-23` (git-ignored); family set to
  `nixos-minimal`, naming note added to `_image.txt` / `_snapshot.json`.
* **new** `data/programs/nixos-system-26.11-arm64-2026-12-23/` with `_image.txt`,
  `_snapshot.json` (family `nixos-system`), `programs/`, `os/`, `programs.jsonl`, `raw/`.
* `data/programs/_index.json` — the single `nixos-…` entry replaced by two entries
  (`nixos-minimal-…` 481, `nixos-system-…` 838), each with a `note`; byte sizes recomputed with
  `du`.

## 5. Residual gap vs a real NixOS system / ISO

What is still missing relative to a booted `installation-cd-minimal` system, in program-name terms:

* **Setuid wrappers** (`/run/wrappers/bin/*`: `sudo`, `su`, `passwd`, `mount`, `umount`, `ping`,
  `newgrp`, `chsh`, `chfn`, `sg`, …): generated by `security.wrappers` on a real system; here the
  underlying binaries exist in the profile bin, the wrapper symlinks do not (and are not separate
  programs).
* **Module-generated NixOS scripts** with no nixpkgs attr: `nixos-generate-config` (perl script),
  `nixos-version`, `switch-to-configuration`, `nixos-help` (NixOS manual generator). Only the
  attr-backed tools (`nixos-rebuild`/`nixos-rebuild-ng`, `nixos-install`, `nixos-enter`,
  `nixos-option`, `nixos-build-vms`) are in the profile.
* **Installer-device services** enabled by `profiles/installation-device.nix` rather than
  `base.nix`: NetworkManager (`nmcli`, `nmtui`, `NetworkManager`), `polkit` (`pkexec`,
  `polkitd`), sshd service (the `ssh*`/`sftp`/`scp` binaries are already in the image default
  profile). `system-dbus`/`kmod`/`sudo`/`shadow` binaries are included.
* **System profiles / declarative build**: `/run/current-system/sw` (buildEnv with
  `pathsToLink`, priority collisions, docs and `share/systemd`), `/nix/var/nix/profiles/system`,
  systemd units + udev rules + tmpfiles + `/etc` generated files, `command-not-found` handler,
  `nixos-help` manual in `share/doc/nixos`. This route installs packages into the root default
  `nix-env` profile; there is no `nixos-rebuild` evaluation.
* **ISO-only extras**: `busybox`, `stdenvNoCC`, `makeInitrdNGTool` (`system.extraDependencies`);
  `zfs` (kernel module); `terminus_font` console font; kernel, initrd, firmware
  (`hardware.enableAllHardware`), out of scope per protocol §2.
* **Services off by default on real NixOS**: cron (we installed `cronie` as an owner-requested
  extra; `services.cron.enable` is false by default), gnupg agent, etc.
* **Store-only dependencies** (out-of-profile deps: 8 845 store man files / 1 161 store bin
  files) remain unharvested, as in the minimal row.

Estimated remaining delta to a booted minimal ISO is therefore small: ~10–25 program names
(wrappers + 4 module-generated nixos-* scripts + nmcli/nmtui/polkit + busybox) plus non-program
system artifacts, versus the +357 already recovered in this row.

## 6. Reproduce

```sh
docker pull nixos/nix:latest          # sha256:c6d705b3a31501522d4492c4c136d785618a593ea0f30a6be1cbf3e5d8e0fc90
sh docs/3-implementation/dataset-harness/run_family.sh nixos-system nixos/nix:latest none \
   data/programs/nixos-system-26.11-arm64-2026-12-23
python3 docs/3-implementation/dataset-harness/organize-nixos.py \
   data/programs/nixos-system-26.11-arm64-2026-12-23 --family nixos-system
```

Minimal row (unchanged commands, renamed directory):

```sh
sh docs/3-implementation/dataset-harness/run_family.sh nixos nixos/nix:latest none \
   data/programs/nixos-minimal-26.11-arm64-2026-12-23
python3 docs/3-implementation/dataset-harness/organize-nixos.py \
   data/programs/nixos-minimal-26.11-arm64-2026-12-23 --family nixos-minimal
```

## Sources

* nixpkgs `nixos/modules/config/system-path.nix` (`corePackages`, `defaultPackages`, `system.path`)
* nixpkgs `nixos/modules/system/boot/systemd.nix` (`environment.systemPackages = [ cfg.package ]`),
  `nixos/modules/installer/tools/tools.nix`, `nixos/modules/system/boot/modprobe.nix`,
  `nixos/modules/services/system/dbus.nix`, `nixos/modules/security/sudo.nix`,
  `nixos/modules/config/users-groups.nix`
* nixpkgs `nixos/modules/profiles/base.nix`, `profiles/minimal.nix`,
  `profiles/installation-device.nix`, `installer/cd-dvd/installation-cd-{base,minimal}.nix`,
  `nixos/modules/tasks/filesystems.nix` — all read from the in-image channel source
  `/nix/store/8dnrjwmmxbrh2a8n6q5wi8kqsmg4bakl-source` (rev `ff8c1669a92f…`)
* `R-PROG-DATASET-nixos.md` — route, NixOS particulars, single-call `nix-env` constraint
