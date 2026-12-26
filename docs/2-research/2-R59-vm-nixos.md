# 2-R59 — NixOS 26.11 native Lima VM (built image, `nix` owner branch)

| | |
|---|---|
| **Item** | Task 2-R59 — run the `harvest/vm/` pipeline (protocol 32 §4) for **NixOS 26.11**: pin → create → provision → capture → organize → verify → trim; cards + docs parser on the VM snapshot |
| **Status** | **complete** — VM snapshot `data/programs/nixos-26.11-arm64-2026-12-26/` (`source: vm`) verified **13/13** protocol-32 §5 checks (superset of the container snapshot: 0 programs lost, +210; docs 8,157 pages vs 7,100, 2 documented case-collision aliases; 227 systemd services where the container had 0); frame aligned (container frame 95 pkgs, `getconf-glibc` documented as a buildEnv collision alias; system closure 579 pkgs, 555 as shipped before the frame); 0 leaks; cards 1,048 valid; docs parse 8,157 / 0 errors; trim reclaimed 143 MiB; VM left stopped, present |
| **Snapshot** | `data/programs/nixos-26.11-arm64-2026-12-26/` (curated 646 MiB, raw 382 MiB, git-ignored) |
| **Artifacts** | `data/vm/{provision,capture,verify,trim}-nixos.json`, `data/vm/trim-nixos.fstrim.txt`, `data/vm/cards-vm-check.json` · `docs/2-research/data/program-surface/VM-{pin,provision,capture,verify,trim,docs-parse}.json`, `R-PROG-SUBCOMMANDS-nixos.md` · isolated stores `data/cards-vm`, `data/docs-vm` · image build `harvest/vm/nixos_img_build.sh` + `harvest/vm/nixos_img/{configuration.nix,system.nix,channel.nix,assemble_image.sh}` |
| **Pipeline changes** | `nix` owner branch in `in_vm_provision.sh` / `in_vm_align.sh` / `in_vm_extra.sh` / `in_vm_system.sh`; `nix_sys_pkgs` + NixOS man root in `vm_common.sh`; `vmframe.py` (nix profile parse + local-image pins); `vmpin.py` (template-less family, built image pin); `lima_yaml.py` (no `base:` template, guest `user:`); `in_container.sh` (docroot `/run/current-system/sw` for the `share/*` corpora, `nix-env -q -p` package DB, nix deny list); `probe_subcommands.sh` (nix deny list); `organize_services.py` (dereferenced unit contents overlay from `units-content.tar`); `os_services_in_container.sh` (unit-file contents for NixOS, skip the empty `/etc/NIXOS` marker — case-collides with `/etc/nixos/` on APFS); `frame_exclusions.json` + `removals.json` (nixos entries) |

## 1. Pin — nothing to download that boots (2-R55 / 2-R58 precedent)

NixOS 26.11 aarch64 publishes **only install ISOs**: `releases.nixos.org/nixos/26.11/nixos-26.11.2320.ff8c1669a92f/` carries
`nixos-minimal-26.11.2320.ff8c1669a92f-aarch64-linux.iso` (1,842,065,408 B, sha256 `eec62be2…79cbd`) and
`nixos-graphical-…-aarch64-linux.iso` (4,033,630,208 B) plus `nixexprs.tar.xz`, and nothing else — no cloud image, no qcow2,
no OVA for aarch64. **Lima ships no nixos template** (`/opt/homebrew/share/lima/templates`). Red Hat-style "pick a template
and go" does not exist here, so the image is **built** (the 2-R55 Arch / 2-R58 Gentoo precedent), from the **same nixpkgs
revision the container snapshot was harvested from**:

| | |
|---|---|
| channel | `nixos-26.11.2320.ff8c1669a92f` (git `ff8c1669a92f`) |
| source tarball | `https://releases.nixos.org/nixos/26.11/nixos-26.11.2320.ff8c1669a92f/nixexprs.tar.xz` — 43,268,176 B, sha256 `83f014a327ca46babc95c3a8dd0bd04a042a3bd763b7a163d644e7d37d2752f7`, cached `data/vm/images/nixexprs-26.11.2320.ff8c1669a92f.tar.xz` |
| builder | `harvest/vm/nixos_img_build.sh` — the system toplevel is built inside the `nixos/nix:latest` container from that source (closure from `cache.nixos.org`, nothing compiled), the disk image assembled by `harvest/vm/nixos_img/assemble_image.sh` |
| derived image | `data/vm/images/nixos-26.11.2320-aarch64-cloudimg-2026-12-26.qcow2` — 682,295,296 B, sha256 `13b59b2119d30e0a7ac7dc544149bc4710a624ea7e7deaa089314d5a6d8d907f` (Lima verifies this digest) |
| resolved_by | `built-from-nixpkgs-system-closure` (`template: null`) |

**Why not `nixos/lib/make-disk-image.nix`** (the obvious builder, tried first): its image step runs a helper VM through
`pkgs.vmTools.runInLinuxVM` — `requiredSystemFeatures = [ "kvm" ]` (no KVM in colima), qemu `accel=kvm:tcg` → TCG, and the
store shared with `virtiofsd` (needs `/dev/fuse`; the container only opens it with `--device-cgroup-rule='c 10:229 rwm'`).
With kvm advertised and fuse allowed it got all the way to `cptofs` and died there: **LKL's host-FS bridge returns EINVAL on
`readdir`** for directories inside the build's staging root (tens of thousands of them, including nixpkgs paths), plus ENOSPC
on the 3 GiB root. That path is not viable in a container; recorded here so it is not re-tried.

**What the image is** (built, pinned, 6.4 GiB qcow2 → Lima's 28 GiB disk, `growPartition` + `autoResize` grow it to 28 GiB):
a **default minimal NixOS** from `harvest/vm/nixos_img/configuration.nix` — the `nixos-generate-config` result
(systemd-boot on a 260 MiB FAT32 ESP, ext4 root labelled `nixos`, DHCP, key-only sshd, no GUI, no desktop,
`system.stateVersion = "26.11"`) plus exactly the four things a headless Lima guest needs:
`services.cloud-init` (NoCloud, the cidata ISO — that is how Lima provisions a guest; `network.enable = false`, NixOS keeps
its own DHCP), the Lima user `mds` (wheel, NOPASSWD sudo, the host's public key baked, uid 1000 — NixOS normal users
cannot be 501, cloud-init runs `usermod -u 501`), `nix.nixPath = [ nixpkgs=<the 26.11.2320 source> nixos-config=… ]` with
the root channel pointing at the same source (so `nixos-rebuild switch` works in the VM with no channel fetch), and
`environment.pathsToLink` for `/share/{man,info,doc,bash-completion,zsh,fish,doc-base,help}` (the same corpora the container
prep copied). `/bin/bash` is exposed because Lima's SSH probe runs `/bin/bash -c` (a default NixOS only has `/bin/sh`).
`/etc` is **generated at boot** (NixOS's etc overlay) — the container could only ever show the profile's `/etc`.

## 2. Provision — the container frame, as a NixOS system rebuild

`nixos-rebuild switch` with the 96 frame+doc attrs appended to `environment.systemPackages` in
`/etc/nixos/configuration.nix` (`NIX_PATH` carries both `nixpkgs` and `nixos-config`). One eval, closure from
`cache.nixos.org`, one generation.

| | container | VM |
|---|---|---|
| package set | 95 profile packages (`nix-env -q`) | 579 (closure of `/run/current-system`), 141 before the frame |
| doc pages (provision metric) | 7,100 | 5,084 as shipped → **9,054** after the frame |
| repo names | 0 | **28,879** (nixpkgs `builtins.attrNames`, one 1 s eval; `nix-env -qa` is a no-op in Nix 2.35) |
| doc package versions | — | man-pages 6.20, texinfo 7.3, bash-completion 2.18.0, zsh 5.9.2, fish 4.9.3 — all as expected |

`nixos-rebuild switch` returned **4** (reboot required) on the first switch (kernel/systemd changed); the provision stage
records the code and continues, and a `PROV_REBOOT=1` run rebooted into the provisioned generation
(`/run/current-system` = `…-nixos-system-nixos-26.11.2320.ff8c1669a92f`).

**Frame alignment** (`vmframe.py align`): target `nixos-system-26.11-arm64-2026-12-23` (95) vs VM (579) — missing 0 after 1
documented exclusion, extra 461. The exclusion is `getconf-glibc`: the container profile installed nixpkgs' standalone
`getconf-glibc`, the default NixOS system provides `bin/getconf` from glibc and buildEnv collision resolution keeps that one
(the program is present). `hostname-hostname-debian`, `iana-etc` and `nss-cacert` are all in the VM closure — they just
contribute `/etc` files or lose a collision, no `/run/current-system/sw` entries of their own (`frame_exclusions.json` nixos).
The nix "installed set" is the **system closure** (`nix-store -qR /run/current-system`, names normalised, output suffixes
stripped) because a NixOS system path is a buildEnv with **no `manifest.nix`** — `nix-env -q -p /run/current-system/sw`
prints nothing.

## 3. What the VM adds that the container never had

| | container snapshot | VM snapshot |
|---|---|---|
| programs | 838 | **1,048** (+210) |
| man pages | 7,100 | **8,157** (+1,059) |
| systemd units / services | **0** | **227** (real `systemctl` state, `systemd_state: degraded`) |
| `/etc` rows | profile only | **144** rows (`etc-tree.tsv`), 7 restricted (hash only), 30 content files |
| system landscape | — | 9/9 areas: state, kernel 6.18.67, devices (75 sys classes), network (3 ifaces), logging, pam (20 profiles / 44 modules), time, packages, etc-extra (41 entries) |
| docs (completions / info / doc files) | — | 420 / 56 / 1,174 |

`systemd_state: degraded` is one unit: `cloud-final.service` fails because Lima's own `00-lima.boot.sh` per-boot script
exits 1 — `boot.Linux/20-rootless-base.sh` and `25-guestagent-base.sh` fail on NixOS (they assume apt/systemd-user
paths). Everything the snapshot needs works (sshd, cloud-init user, our sudo, no mounts, containerd off); the other 183
units are `active`.

**NixOS specifics the pipeline had to learn** (all in `harvest/vm/` + `harvest/` now):
- no `/usr/share`: the corpora are the symlink farm of the system path → `in_container.sh` tars
  `/run/current-system/sw/share/{man,info,doc,bash-completion,zsh,fish,…}` dereferenced (`-h`) under the `usr/share/…`
  member names; `vm_docs_counts` follows symlinks (`find -L`);
- `/etc/systemd/system/*.service` are symlinks into `/nix/store` and masks point at `/dev/null`: `os_services_in_container.sh`
  keeps the symlink tree in `units.tar` **and** records the dereferenced unit contents in `units-content.tar`, which
  `organize_services.py` overlays (that is what turns 0 parsable units into 227 services);
- PAM modules live in the `linux-pam` store path, not `/usr/lib/*/security`;
- `/etc/NIXOS` (file) vs `/etc/nixos/` (dir) collide on APFS — the empty marker is not copied;
- deny list grew by 16 nix state-changers (`nixos-rebuild`, `nixos-install`, `nixos-enter`, `nixos-build-vms`,
  `switch-to-configuration`, `nix-collect-garbage`, `nix-channel`, `nix-store`, `nix-daemon`, `nix-env`, `nix-copy-closure`,
  `nix-prefetch-url`, `nix-prefetch-git`, `nix-hash`, `nix-optimise`).

## 4. Verify (protocol 32 §5)

`sh harvest/vm/vmrun.sh nixos verify` → **13/13 PASS** (`data/vm/verify-nixos-26.11.json`):
non_empty (1,048 ≥ 838, docs 8,157, services 227, init=systemd) · superset_programs (lost 0, +210) · superset_docs (lost 0,
2 documented, +1,059) · frame_alignment (missing 0) · structural meta / man parse / zero-byte / symlinks (30 dangling =
unit masks → `/dev/null`, recorded) / manifest (45,546 files, 0 bad sha) · spot_reread 20/20 · root_fields (shadow
hash-only, 0 content copies) · leak_check (45,543 files, 0 hits, 4 redacted files verified absent) · system_layer 9/9.

Two documented doc absences (`removals.json` nixos, both case spellings of the same page):
`man3/_Exit.3` (container) vs `man3/_exit.3` (VM, same glibc page) and `man3/sd_id128_to_string.3` (container alias) vs
`man3/SD_ID128_TO_STRING.3` (VM, systemd's uppercase page).

## 5. Second line: cards and docs parser

Isolated stores (`data/cards-vm`, `data/docs-vm`; container stores untouched):
- `cards/build_cards.py --snapshots nixos-26.11-arm64-2026-12-26 --out data/cards-vm` — **1,048 cards, 1,048 valid, 0 invalid,
  0 errors**, 17,854 options, 530 env vars, 365 config files, G8 425, short 622.
- `cards/check_cards.py --root data/cards-vm --json data/vm/cards-vm-check.json` — valid 1,048, invalid 0.
- `probes/docs/parse.py --snapshots nixos-26.11-arm64-2026-12-26 --cards-root data/cards-vm --docs data/docs-vm` — **8,157
  pages, 8,157 records, 0 errors**, 17,281 options on 1,104 pages, 299 with files, 131 with env, see-also 21,726 resolved /
  1,638 stubs, cross-links 958 card / 30 config, level split program 1,273 / system 1,508 / development 5,376,
  1,902,737 description words, mandoc cross-check 400/400.
- subcommands: 994 programs with help capture, 23 with candidates (188), `subcommands/subcommands.jsonl` 800 records.

## 6. Trim (protocol 32 §6)

| measure | value |
|---|---|
| `~/.lima/codex-nixos-26.11` before | 4,038 MiB |
| `fstrim -av` inside | `/: 23.7 GiB trimmed (dev/vda2)` |
| after fstrim / after stop | **3,895 / 3,895 MiB** (reclaimed 143) · disk file 4,018 → 3,874 MiB allocated, 28,672 MiB apparent |

VM left **stopped, present** (`codex-nixos-26.11`, ~3.9 GiB); `limactl delete` frees it. `retire.sh` not run; docker images
untouched (`nixos/nix:latest` still there, the build container `codex-nixos-build` is a `sleep infinity` container that can
be removed with `docker rm -f codex-nixos-build`).

## 7. Verdict / next

NixOS was the **last family without a VM snapshot**; all eight families now have a verified native Lima VM snapshot, and
this one has the real systemd layer the container harvest could never give (0 → 227 services). Honest caveats: the image is
*built* (no official aarch64 cloud image exists for 26.11, no Lima template), the guest carries `cloud-init`,
`/bin/bash` and a baked Lima user for Lima's sake, and `cloud-final.service` is degraded for a Lima boot-script reason
unrelated to the snapshot content. Next: the dev frames (NixOS dev is systemd-blocked, 2-R48).
