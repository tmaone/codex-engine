# `harvest/vm/` — native-Lima-VM snapshot pipeline (protocol 32)

One **native VM per family** (Lima / Apple Virtualization `vz`, aarch64) from the distro's
official cloud image: booted init, real kernel, real services, complete `/etc`, package DBs.
Replaces the container harvest (`harvest/run_family.sh`) family by family; the container
snapshots stay in `data/` until a later cleanup decision.

```
harvest/vm/vmrun.sh <family> <stage>        pin | update-pin | create | provision | capture |
                                            organize | verify | trim | retire | all
```

| Stage | Script | What it does |
|---|---|---|
| pin | `pin.sh` → `vmpin.py` | resolve the newest pinned release image of the Lima template for aarch64 (URL + digest), download to `data/vm/images/` (git-ignored), sha256, record `pins.json` + `VM-pin.json`. **Built images** (`local_image` in the family plan, archlinux): the template's aarch64 image is unusable, so the pin records the derived qcow2 sha256 plus `built_image` (builder, layout, provenance, source tarball URL/mirror/sha256/bytes/date, rejected template image) |
| update pin | `update_pin.sh` | deliberate bump: re-resolve latest, re-hash, keep the old pin in `history` |
| create | `create.sh` → `lima_yaml.py` | `limactl create --name codex-<family> --mount-none` from a generated YAML (vz, 4 CPU / 4 GiB / 28 GiB sparse, no mounts, no GUI, no containerd, pinned local image) |
| provision | `provision.sh` → in-VM `in_vm_provision.sh` | dpkg branch: drop `dpkg.cfg.d/excludes`, `apt-get update`, frame packages + doc packages + `--reinstall` of the as-shipped base packages (docs restored), logged; an `@<task>` entry in the frame list is a **tasksel task** (`@standard` — Debian has no `debian-standard` package). rpm branch: clear `tsflags=nodocs` in `/etc/dnf/dnf.conf`, `dnf install` the doc packages then the frame group (`@standard`), `dnf reinstall --skip-unavailable` the base packages **without the kernel packages** (their reinstall drops `/boot/initramfs-*.img`), restore `/boot/efi/EFI/fedora/grub.cfg` if the grub2 reinstall rewrote it with the image-build (mock) prefix. pacman branch (Arch Linux ARM, rolling): Arch ships its own documentation (nothing to un-exclude, no base reinstall) — `pacman -Syu --noconfirm`, `pacman -S --noconfirm --needed <frame + doc packages>`, `pacman -Q`/`-Qi` dumps, `pacman -Slq` sync names, `mandb`. **zypper** (openSUSE Tumbleweed, inside the `rpm` owner at `command -v zypper`): overlay `/etc/zypp/zypp.conf.d/99-docs.conf` (`rpm.install.excludedocs = no` — the image ships the vendor drop-in `50-excludedocs.conf` and 0 man files), `zypper refresh`, `zypper install <frame + doc packages>` (recommends ON: patterns carry their members as Recommends), `zypper install -f --no-recommends` the installed packages that own `/usr/share/{man,doc,info,licenses,help}/` (kernel-* skipped), `zypper packages` for the repo names. **Frame alignment** (`vmframe.py` + `in_vm_align.sh`, apt or dnf or zypper or pacman): the VM package set is compared with the container snapshot's package DB (the default-release frame); missing frame packages are installed (never GUI); container-image-only identity packages are documented in `frame_exclusions.json`; the as-shipped cloud baseline is recorded before. **apk** (Alpine Linux, owner `apk`, apk-tools 3): the alpine-cloudimage ships no documentation at all (0 man files, no mandoc) and apk has no doc-strip option — `apk update`, `apk add --no-cache <frame + doc packages>` (man-pages, mandoc, openrc), `apk info -v`/`apk info`/`apk list --installed` dumps, repository names from the cached APKINDEX (`apk search -q` fallback), `makewhatis`. `PROV_REBOOT=1` stops+starts the VM at the end and prints the booted state (an unbootable provisioned guest fails here, not on the next family's reboot) |
| capture | `capture.sh` → in-VM `in_vm_capture.sh` | (1) `harvest/in_container.sh` (programs, owners, man/info/doc trees, 10 help forms, package DB), (2) `harvest/os_services_in_container.sh` (systemd unit files, `systemctl list-unit-files`/`show` samples, sysctl, `/proc/cmdline`, udev, `/etc` tree root-enabled with shadow hash-only), (3) `in_vm_extra.sh` (init identity, systemd state, kernel, modprobe/udev counts, package counts), (4) `in_vm_system.sh` (whole-system landscape: state, kernel, devices, network, logging, PAM/login, time/locale, package DBs, extra `/etc` tar), then the uncapped subcommand pass in-VM (`harvest/probe_subcommands.sh`), pulled to `data/programs/<family>-arm64-<date>/raw/` |
| organize | `organize.sh` → `harvest/organize.py`, `organize_services.py`, `vmreport.py` | snapshot layout `programs/ os/man… os/services os/etc os/system`, `_snapshot.json` (`source: vm`, `pin`, `capture_date`, frame alignment), `manifest.json` (sha256 of every curated file) |
| verify | `verify.sh` → `verify_vm.py` | protocol 32 §5 checks: non-empty (init `systemd`, or a non-systemd manager — `openrc`/`runit`/`sysvinit` — with its own state; alpine), superset of the container snapshot (program names + man pages), frame alignment, structural (meta.json, man parsable, zero-byte, symlinks, manifest), 20-program spot re-read, root-only fields, leak check, whole-system layer → `data/vm/verify-<family>.json` + `VM-verify.json`, exit code |
| trim | `trim.sh` | `fstrim -av` inside (busybox `fstrim`, alpine, has no `-a`: falls back to `fstrim -v /`), stop, measure `~/.lima/codex-<family>` before/after → `data/vm/trim-<family>.json` |
| retire | `retire.sh` | guarded (`ALLOW_RETIRE=1` + verify OK): `docker rmi` the family image; `--colima` after the last family |

Helpers: `vmlib.sh` (limactl shell/sudo/copy/tar-pull — no host mounts, files move over scp),
`vm_common.sh` (in-guest census/owner helpers, same as `in_container.sh`), `vmreport.py`
(report assembly, `VM-{pin,provision,capture,verify,trim}.json` in
`docs/2-research/data/program-surface/`), `in_vm_maskboot.sh` (runs the program sweep and the
subcommand probe with `/boot` + `/boot/efi` masked by a tmpfs in a private mount namespace — a
help-looking argument must not be able to rewrite the boot configuration), `frame_exclusions.json`
(container-image-only packages excluded from the frame-alignment target, with reasons),
`arch_img_build.sh` (builds the aarch64 Arch Linux ARM cloud image — ESP + systemd-boot + ext4
root + cloud-init — from `ArchLinuxARM-aarch64-latest.tar.gz` inside an aarch64 Linux helper VM;
the Lima `archlinux.yaml` aarch64 image has no EFI loader and does not boot).

`vmsanitize.py` removes credential material (`os/redacted.json`) and prunes zero-byte files from
the unattached doc corpora (`os/zero-byte-removed.json`; program help forms keep their empty
outputs). The sweep timeout is `timeout -k 2 1` where supported: `timeout 1` (SIGTERM) is ignored
by vim (`/bin/vi` on Arch), which hangs the worker. `in_vm_capture.sh` compares the boot files
before/after the sweep with `cmp`, falling back to `sha256sum` where the image ships no diffutils
(openSUSE Minimal-VM has no `cmp`).

Stop the VM only after `trim.sh` has run: `trim.sh` needs the guest running for `fstrim -av`
(run it while the captured guest is still up; it stops the VM itself).

Reports: `docs/2-research/2-R52-vm-pipeline-ubuntu.md` (pipeline, Ubuntu 26.04),
`docs/2-research/2-R53-vm-fedora.md` (Fedora 45), `docs/2-research/2-R54-vm-debian.md` (Debian 13),
`docs/2-research/2-R55-vm-arch.md` (Arch Linux ARM, built image),
`docs/2-research/2-R56-vm-opensuse.md` (openSUSE Tumbleweed, zypper),
`docs/2-research/2-R57-vm-alpine.md` (Alpine 3.24, apk + OpenRC, container snapshot under `data/container-extension/`),
`docs/2-research/2-R58-vm-gentoo.md` (Gentoo arm64, emerge + OpenRC, **built image** from the official stage3
`openrc` tarball — the Lima `experimental/gentoo.yaml` template is x86_64-only and Gentoo's only aarch64 cloud image
is systemd-profile),
`docs/2-research/2-R59-vm-nixos.md` (NixOS 26.11, `nix` owner, **built image** from the nixpkgs 26.11.2320 closure —
no aarch64 cloud image exists, no Lima template).

NixOS notes (2-R59): there is **no nixos Lima template** — `vmpin.py` accepts `template: null` with a `local_image`
pin and `lima_yaml.py` omits `base:` and emits a guest `user:` block (the image carries the Lima user). The image is
built by `nixos_img_build.sh`: the toplevel from `nixos_img/system.nix` (nixpkgs 26.11.2320.ff8c1669a92f, the container
snapshot's channel revision) inside the `nixos/nix:latest` container, then `nixos_img/assemble_image.sh` (a
`nix-env --store <root>` chroot store for the closure + registration, systemd-boot on the ESP, `mke2fs -d` for the ext4
root, `mcopy` for the ESP, qcow2 on the host). Do **not** use `nixos/lib/make-disk-image.nix` here: its helper VM needs
`requiredSystemFeatures = kvm` and virtiofsd (`/dev/fuse`), and its `cptofs` (LKL) fails with EINVAL on readdir in the
staging root. The guest needs `services.cloud-init` (Lima provisions through the cidata ISO), `/bin/bash` (Lima's SSH
probe runs `/bin/bash -c`; NixOS only has `/bin/sh`), and `nix.nixPath` with both `nixpkgs` and `nixos-config`. NixOS
has no `/usr/share`: the doc corpora are `/run/current-system/sw/share/*` symlinks (`in_container.sh` tars them
dereferenced), `/etc/systemd/system/*.service` are store symlinks (units-content.tar overlay in `organize_services.py`),
PAM modules live in the `linux-pam` store path, and a NixOS system path is a buildEnv with **no manifest.nix** — the
package set is the closure (`nix_sys_pkgs` in `vm_common.sh`, `nix-store -qR /run/current-system`). `/etc/NIXOS` (the
empty install marker) is not copied: it case-collides with `/etc/nixos/` on APFS. The shell probe deny list grew by the
nix state-changers (`nixos-rebuild`, `nixos-install`, `nixos-enter`, `nixos-build-vms`, `switch-to-configuration`,
`nix-collect-garbage`, `nix-channel`, `nix-store`, `nix-daemon`, `nix-env`, `nix-copy-closure`, `nix-prefetch-url`,
`nix-prefetch-git`, `nix-hash`, `nix-optimise`). `systemd_state` is `degraded`: `cloud-final.service` fails because
Lima's own `00-lima.boot.sh` rootless/guest-agent boot scripts exit 1 on NixOS (183 of 184 units active).

Gentoo notes (2-R58): `experimental/gentoo.yaml` sets `vmType: qemu` + `mountType: 9p` (the VZ driver rejects 9p,
`lima_yaml.py` now pins `mountType: virtiofs` for `vz`); the image is built by `gentoo_img_build.sh` from
`stage3-arm64-openrc` + the releng boot artefacts (kernel/initramfs/GRUB/modules) of the official `di-arm64-cloudinit`
qcow2 (`gentoo_ref_extract.sh`), with `gentoo_finalize_img.sh` to apply the Lima user/SSH block to a finished qcow2;
`gentoo_build_vm.sh` drives the whole build inside a helper VM (download the reference image, extract, build) and
`gentoo_cleanup.sh` / `gentoo_reset.sh` clear the helper's `/var/tmp` build workspace;
`/etc/conf.d/modules` must load `virtio_pci virtio_mmio virtio_net` and the cmdline needs `net.ifnames=0`; the Lima user
is `usermod -p '*'` (a password-locked account is refused by sshd); the official arm64 binhost is systemd-profile USE,
so sudo/growpart are merged `--nodeps` (a full resolution reaches `virtual/logger -> systemd`); `/bin/halt.sh` (execs
`/sbin/poweroff`) powered the guest off during the first sweep and is on the deny list, as are `revdep-rebuild.sh`,
`openrc-shutdown`, `openrc-init`, `eselect`, `etc-update`, `dispatch-conf`, `env-update`, `emerge-webrsync`, `gcc-config`.
Started again after a reboot (2-R61c): the image has no cloud-init, so nothing mounts the cidata ISO or writes
`/run/lima-ssh-ready` and `limactl start` waits at "User session to be ready for SSH" with a booted guest that answers
ssh. Over ssh: `mount -o ro /dev/disk/by-label/cidata /mnt/lima-cidata`, copy it somewhere writable (ISO files are
0644), `chmod +x` the `boot.*.sh` scripts and run `LIMA_CIDATA_MNT=<copy> sh <copy>/boot.sh`; the hostagent then
proceeds to READY. The dev frame (`provision_dev.sh`) hits the same systemd-USE binhost block on `dev-vcs/git`
(keyring -> gnome-keyring -> systemd): `in_vm_provision_dev.sh` falls back to per-atom merges and `--nodeps`.

Alpine notes (2-R57): no systemd — init is busybox `init` under OpenRC (`openrc_state` from `rc-status
--all`, `init_manager` fact; busybox `ps` has no `-p`, so init is read from `/proc/1/comm`); busybox
`fstrim` has no `-a` (trim falls back to `fstrim -v /`); the sweep deny list covers Alpine's own
state-changers (`update-conf` walks `/etc` and rewrites config files, `update-kernel`, `mkinitfs`, `lbu*`,
`setup-*`); the busiest open item is the busybox multicall subcommand probe leaving the guest unable to
bring sshd back on the next stop+start (see 2-R57 §11).

## Surface probe (2-R65a, protocol 33)

`surface_probe.py` executes the `system` catalogue (`SYSTEM-catalogue.json` 51 classes +
`SYSTEM-enumerators.json` 448) against one family and writes the exhaustiveness proof:
universe census, coverage diff, negatives, mode declared (§4 of protocol 33).

```
python3 harvest/vm/surface_probe.py --family ubuntu-26.04 --snapshot ubuntu-26.04-arm64-2026-12-26
python3 harvest/vm/surface_probe.py --family macos-27.3 --snapshot macos-27.3-arm64-2026-12-25   # local, no sudo
python3 harvest/vm/surface_probe.py --family <id> --snapshot <snap> --organize-only               # re-derive census
python3 harvest/vm/surface_report_data.py            # fold pilots → docs/2-research/data/program-surface/SURFACE-2R65a.json
python3 claims/migrate_surface.py                    # census T2 + files T3 + negatives absent T2 → ledger
```

* One generated `sh` script per class runs on the guest (`limactl shell`, `sudo -n` for the
  catalogue's root-gated enumerators, `timeout -k 5 N`, output tar-pulled). The macOS host
  runs each enumerator locally with `sh -c`; root-gated ones are residue (`ROOT-GATED.json`).
* Placeholders (`<unit>`, `<name>`, `<dev>`, `<timer>`, …) are instantiated from the live
  system or skipped and recorded; brace forms become an explicit loop; commands are checked
  against a deny list (state changers, prompts, tracers, multi-GB producers); output is
  bounded (8 MB/file) and redacted (hash-only shadow dump, private-key blocks, secret lines,
  `defaults export` skips credential-like domains).
* A non-root enumerator the guest refuses is retried once as root and flagged `elevated`.
* Storage: `data/system/<snapshot>/surface/<class>/raw/<E-id>.{out,err,rc,meta.json}` +
  `<class>/{census,diff,negatives}.json` + `_negatives/raw/N-xxxx.*` +
  `SURFACE-{census,diff,negatives,run}.json` (+ `ROOT-GATED.json` on macOS).
* Universes are counted per class from the enumerator that sizes it (`UNIVERSE` /
  `UNIVERSE_MACOS` tables: rows, udev blocks, rules, GUIDs, lsblk JSON, passwd/group
  field-count, pkaction blocks, wc-l last integer, comma list). `PAIRS` holds the classes
  where two enumerators describe the same set (real set diffs).
* Report: `docs/2-research/2-R65a-surface-probe-ubuntu-macos.md`. Batch b = `--family` for the
  other 7 VMs, then `migrate_surface.py`.

## Cutover (2-R60): canonical ids, one snapshot per family, VM-sourced stores

* **Family id = canonical id.** `FAMILIES` keys in `vmpin.py` are the canonical ids: `ubuntu-26.04`, `debian-13`,
  `fedora-45`, `arch`, `opensuse-tumbleweed`, `alpine-3.24`, `gentoo`, `nixos-26.11`. The instance is always
  `codex-<family>`, the snapshot `data/programs/<family>-arm64-<date>`: `archlinux` → `arch` and `nixos` →
  `nixos-26.11` were renamed (2026-12-26). `macos-27.3` is the host snapshot, not a VM.
* **Reader rule — `harvest/snapselect.py`.** Every reader (docs parse/inventory/merge, cards build, graph sample,
  capability matrix, lingual/runtime maps, `model_residue.py`, `os_services_inventory.py`) picks **one** snapshot
  per family: source rank (`vm`/`host` > `container`), then latest date, then name. Legacy container names resolve
  through `ALIASES`. Do not re-introduce `-arm64-` directory scans or literal snapshot dates in a reader.
* **`harvest/vm/system_store.py`** materialises `data/system/<snap>` (the 2-R49 layout: `units enum knobs cron meta
  services.jsonl etc system`) from `os/services` + `os/etc` + `os/system` of the VM snapshot, `_snapshot.json`
  marked `source: vm`. Run it after a capture; `harvest/os_services_inventory.py --write` then rewrites
  `OS-services.json` / `OS-inventory.json`.
* **`harvest/cutover_audit.py`** prints/records the inventory (root, snapshot, source, date, verify) and the store
  state → `docs/2-research/data/program-surface/CUTOVER-2R60.json`.
* **Retired in 2-R60**: the container programme snapshots, `data/container-extension`, the container `data/system`
  snapshots, the 2-R52…59 pilot stores (`data/cards-vm`, `data/docs-vm`), colima and the `p4-*` test VMs — all via
  `~/.Trash`. Still container-era and queued: `data/development` (+ `cards-development`, `docs-development`,
  `graph/dev.db`) and `data/packages`.
* Report: `docs/2-research/2-R60-cutover-audit.md`.
