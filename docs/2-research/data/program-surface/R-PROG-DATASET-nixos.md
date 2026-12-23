# R-PROG-DATASET — NixOS row (nixos/nix:latest + base-system profile)

> **Superseded / renamed:** this 481-program row is now `nixos-minimal-26.11-arm64-2026-12-23`
> (was `nixos-26.11-arm64-2026-12-23`). The fuller `environment.systemPackages`-sized row is
> `nixos-system-26.11-arm64-2026-12-23` (838 programs, 89 attrs) —
> see `R-PROG-DATASET-nixos-full.md`.

**Snapshot:** `data/programs/nixos-minimal-26.11-arm64-2026-12-23/` (git-ignored, 224 MB)
**Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md` (§3 family 9, §5)
**Harness:** `docs/3-implementation/dataset-harness/` — added `prep-nixos.sh`, `organize-nixos.py`
**Date:** 2026-12-23 · arm64 native · image digest `sha256:c6d705b3…f0c90`

---

## 1. Route chosen, and why

**Route (a): `nixos/nix:latest` + a baseline profile built with `nix-env -iA` from the channel
that ships in the image.** No `nixos-rebuild`, no `nixos-generate`, no VM, no custom image build.
The frame is the *declarative* NixOS default package set; the profile is only the materialisation
mechanism.

Research findings that decided it (nix.dev *Using Nix within Docker*; `NixOS/nix` `docker.nix`;
`nixos/modules/config/system-path.nix`; `nixos/modules/tasks/network-interfaces.nix`):

| Candidate | Verdict |
|---|---|
| (a) `nixos/nix` + `nix-env` baseline profile | **chosen** — 90 s per harvest, deterministic, and the frame can be stated as the nixpkgs module's own definition of a normal system |
| (b) full NixOS OCI image via `dockerTools` / nixos-generators | rejected: needs a NixOS module evaluation + full system closure build inside the container (kernel, systemd, firmware) — tens of minutes per run, and the *program set* it yields is the same module-declared package lists we installed directly |
| (c) NixOS VM (ISO) | rejected: emulation + boot, hours, and scope excludes kernels/firmware/systemd units anyway |

**`nixos/nix:latest` is not a NixOS system.** It is `dockerTools.buildLayeredImage` of
`NixOS/nix/docker.nix`: no `/run/current-system`, **no `/etc/os-release`**, no `/usr/bin`,
`/bin/sh → bash` only, no systemd, no `/nix/var/nix/profiles/share` (image ships a dangling
`/usr/share` symlink). It carries the Nix package manager plus a default *root profile*
(`/nix/var/nix/profiles/default → <hash>-root-profile-env`, 16 packages: bash-interactive,
coreutils-full, curl, findutils, git-minimal, gnugrep, gnutar, gzip, iana-etc, less, man-db, nix,
nss-cacert, openssh, wget, which) whose `bin/` has 174 entries and whose `share/man` holds only
the man-db/git/nix pages. Its nix is 2.36.1 with `nix-command`/flakes **disabled** and an
old-style `nix-env` manifest, so `nix profile install/list` is unusable (`error: experimental Nix
feature 'nix-command' is disabled`); `nix-env -iA` is the supported path, and it was used.

## 2. What "default NixOS" means (the frame)

NixOS has no single install set, but nixpkgs *does* declare what goes into `/run/current-system/sw`:

* `environment.corePackages` (`nixos/modules/config/system-path.nix`): acl, attr, bashInteractive,
  bzip2, coreutils-full, cpio, curl, diffutils, findutils, gawk, getent, getconf, gnugrep,
  gnupatch, gnused, gnutar, gzip, xz, less, libcap, ncurses, netcat, mkpasswd, procps, su, time,
  util-linux, which, zstd (+ glibc);
* `environment.defaultPackages`: perl, rsync, strace;
* plus the `corePackages` that `nixos/modules/tasks/network-interfaces.nix` adds to **every**
  NixOS system: host, hostname, iproute2, iputils (ping), nettools (ifconfig, hostname, host).

That is **37 attrs**, installed as the *frame* (quote: "a normal distribution, so that we can find
out what exists"). The frame merges with the image's own 16 packages (9 attrs overlap:
bashInteractive, coreutils-full, curl, findutils, gnugrep, gnutar, gzip, less, which).

**Doc packages** (added to the same call, marked `added_for_docs`): `man-pages`,
`texinfoInteractive` (the nixpkgs-documented way to get the `info` reader; plain `texinfo` has no
`info` binary), `bash-completion`, `zsh`, `fish` (completion carriers). `man-db`/`groff`/`man`
were already in the image, so man rendering worked without installing them.

## 3. Counts (`_snapshot.json`)

| Metric | Value |
|---|---|
| `programs_total` (unique names) | **481** |
| — image default (16 packages) | 174 |
| — frame (NixOS core+default+networking) | 294 |
| — `programs_added_for_docs` | **13** (`fish`, `fish_indent`, `fish_key_reader`, `info`, `install-info`, `makeinfo`, `pdftexi2dvi`, `pod2texi`, `texi2any`, `texi2dvi`, `texi2pdf`, `texindex`, `zsh`) |
| `with_man` | **430** (89.4 %) |
| `man_files` tied to a program | 498 (aged `.gz` pages, incl. 1 locale dir) |
| man corpus stored under `os/man/` | 5 389 files; `man 7`/`man 3`/`man 2` from `man-pages` included; mandb indexed 10 782 pages → `os/man-index/index.db` (921 KB) |
| `with_help_capture` | **464** (10 forms each; 4 640 form probes) |
| programs with completions | 123 (bash-completion + zsh/fish vendor dirs) |
| info tree | 11 files (`os/info/info/`) |
| `programs_system_internal` | 0 (no `/usr/libexec` analogue in this image) |
| profile packages after | 49 (16 image + 28 new frame + 5 docs) |
| store paths after | 1 675; store-wide man files 6 726, bin files 654 (deps outside the profile — not in scope) |
| size | 206 MB total (raw 126, os 33, programs 47) |
| harvest wall-clock | **83 s** (install 30 s, mandb 5 s, help capture 40 s) |

Every program has `meta.json`, `sha256` and `real_size` (0 missing). `owner` is derived from the
store path (`/nix/store/<hash>-<pkg>-<ver>/bin/<bin>` → `gnugrep-3.12`), since Nix has no package
DB file; `store_path`, `package`, `version`, `origin` and `in_path` are recorded per program.
`in_path` is true for all 481 (they come from the profile bin dir, which is on `PATH`).

## 4. What the harness needed (NixOS particulars)

`prep-nixos.sh` (sourced by `in_container.sh` after the first census):

1. **Census the profile tree before installing.** The harness's "before" census scans
   `/run/current-system/sw/bin` (does not exist here) and never the profile, so it returned 2 rows
   (`/bin/sh`). Prep therefore censuses `/root/.nix-profile/bin` itself first →
   `programs_before_profile.tsv` (174 entries = the image's default program set). Registered as
   baseline, not as `added_for_docs`.
2. **`DIRS += /root/.nix-profile/bin`** (assigned in the sourced prep; the census function
   re-expands `DIRS`, so the after-census sees it). Shared `in_container.sh` untouched.
3. **Man/info/completion trees are a buildEnv symlink farm under `$PROFILE/share/*`**, not
   `/usr/share/*`: `cp -rL $PROFILE/share/{man,info,doc,bash-completion,zsh,fish} /usr/share/`
   after replacing the image's dangling `/usr/share` symlink with a real directory. This is the
   same merged tree a real NixOS exposes at `/run/current-system/sw/share`.
   `mandb -c` then builds `index.db` (needed `mkdir -p /var/cache/man`).
4. **`nix-env` replaces the profile env**: `$PROFILE` must be re-resolved after the install; the
   old `root-profile-env` store path stays and gives a stale 174-entry tree (first attempt copied
   exactly that and produced 170 man files / 0 info).
5. **sha256 in-container** (`nix-sha256.tsv`): `organize.py` hashes `real_path` on the host, where
   `/nix/store/...` does not exist — for Linux families that silently yields `sha256: null`. For
   NixOS prep hashes every profile binary inside the container (`real_size` + `sha256`).
6. **`organize-nixos.py`** (variant; layout identical to `organize.py`):
   * synthesizes the identity because the image has no `/etc/os-release`:
     `ID=nixos`, `VERSION_ID=26.11`, codename = channel revision `ff8c1669…`, `_synthesized: true`;
   * `added_for_docs`/`origin` decided by **owning package** (store path) instead of a census
     diff — required because frame + docs must be one `nix-env` call (§5);
   * parses `package`/`version`/`store_path` from the store path, sets `in_path` for the profile
     dirs, uses `nix-sha256.tsv`, records `frame.attrs`, `frame.doc_attrs`, `nix.channel_revision`,
     `nix.store_man_files`, `nix-store-paths.txt`, `nix-profile*.txt` under `os/package-db/`.

## 5. Failures, limits, things a NixOS reader should know

1. **`nix-env -iA` can only write the profile once.** Adding the doc packages as a second call
   after the frame install fails in this nix/nixpkgs pair:
   `error: this derivation has bad 'meta.outputsToInstall'` (reproduced for every doc package,
   alone and in groups; all five install fine in one call, and each installs fine into the
   *pristine* image profile). Worked around by installing frame+docs in a single call; consequence:
   `added_for_docs` is decided by package ownership, not by a before/after census diff.
2. **`nix profile` / flakes unavailable** (`nix-command` feature disabled in the image's
   `nix.conf`) → no `nix profile list`; `nix-env -q`, `nix-env -q --out-path` recorded instead
   (`os/package-db/nix-profile.txt`, `nix-profile-initial.txt`, `nix-profile-packages.txt`).
3. **No `/etc/os-release`** → identity synthesized (above). Harness `os-release` step is a no-op.
4. **`nixos-rebuild`/nixos profiles**: not used. The predicate "nix profiles were used" → *yes*:
   the single default profile `/nix/var/nix/profiles/default`, `nix-env` manifest (old style),
   49 packages at the end. Nothing declarative was rebuilt.
5. **`nix` itself has 0 man pages** in the profile: the `nix` package ships its man pages in a
   separate `man` output that `nix-env -iA` does not select (nixpkgs `meta.outputsToInstall`
   issue). Same for `git-minimal` (no man output). 51 of 481 programs have no man page, 17 are
   denied help probing (harness DENY list: chmod, chown, dd, fdisk, kill, login, mkfs, mount,
   pkill, rm, rmdir, setfacl, su, swapoff, swapon, sysctl, umount); 464/481 = 96.5 % captured.
6. **`nix-env -q` prints `evaluation warning: …` lines** (deprecated nixpkgs aliases); filtered
   out of the recorded package lists.
7. **No `/usr/libexec`, `/usr/lib` binaries** → all 481 programs are `class: user-facing`;
   `/run/wrappers/bin` (setuid wrappers) does not exist in this image.
8. **`size` in `meta.json` is the profile symlink's size** (harness behaviour for all Linux
   families); `real_size` + `sha256` are the store file's.
9. **`man 1`/`5`/`8` locales**: the profile farm includes translated man dirs (`de fr it ko pl …`);
   `man_files` counts only pages whose basename matches a program; the full corpus (5 389 files,
   33 MB) is kept under `os/man/` (protocol: record locales, store only C — not yet filtered).
10. **Store-only packages are not harvested** (deps outside the profile, 6 726 store man files /
    654 store bin files): consistent with the scope rule (system of record = the system path),
    counted in `_snapshot.json.nix.store_*` for the record.

## 6. What a real NixOS system / ISO would add (documented, not harvested)

From this channel revision's module sources:

* `nixos/modules/profiles/base.nix` (the minimal installer, imported by `installation-cd-base.nix`
  and `installation-cd-minimal.nix`): `environment.systemPackages = [ w3m-nographics testdisk
  ms-sys efibootmgr efivar parted gptfdisk ddrescue ccrypt cryptsetup vim fuse3 sshfs-fuse socat
  screen tcpdump sdparm hdparm smartmontools pciutils usbutils nvme-cli unzip zip jq ]` plus
  ext2/3/4, btrfs, cifs, f2fs, ntfs, vfat, xfs, zfs filesystem tools.
* `installation-device.nix`: openssh (`sshd`, `ssh`, `sftp`, `scp` — already in the image profile),
  NetworkManager + `nmtui`, `sudo` (setuid wrapper), `polkit`, `shadow` (passwd/chpasswd/useradd),
  `busybox`, `stdenvNoCC`, `jq`, `makeInitrdNGTool` in `system.extraDependencies`;
  `documentation.enable/man.info` on, `documentation.nixos.enable` (the NixOS manual + `nixos-help`).
* Any real system, from the module system rather than a profile: the **systemd tool suite**
  (`systemctl`, `journalctl`, `loginctl`, `timedatectl`, `systemd-analyze`, …) in
  `/run/current-system/sw/bin`; the **`nixos-*` tools** (`nixos-rebuild`, `nixos-install`,
  `nixos-generate`, `nixos-enter`, `nixos-container`, `nixos-option`, `nixos-version`);
  `/run/wrappers/bin` setuid wrappers (sudo, su, passwd, mount, umount, ping);
  `kmod` (lsmod/modprobe/insmod); `iproute2`/`iputils`/`nettools` (already in our frame);
  `command-not-found`; the **documentation.man cache** (all packages' man pages + `man-pages`,
  which we installed explicitly), `share/info`, `share/doc/<pkg>` for systemPackage docs;
  `iana-etc`, `tzdata`, `/etc` (not programs); kernel, initrd, firmware (out of scope, §2).
  A desktop install adds the XDG/GUI stack (out of scope).
* Estimated delta: ~+80–120 program names (systemd + nixos-* + base.nix tools + wrappers),
  i.e. roughly +20 % over the 481 harvested — same order as the other Linux families' frame gap.

## 7. Reproduce

```sh
docker pull nixos/nix:latest          # sha256:c6d705b3a31501522d4492c4c136d785618a593ea0f30a6be1cbf3e5d8e0fc90
sh docs/3-implementation/dataset-harness/run_family.sh nixos nixos/nix:latest none \
   data/programs/nixos-26.11-arm64-2026-12-23
python3 docs/3-implementation/dataset-harness/organize-nixos.py \
   data/programs/nixos-26.11-arm64-2026-12-23
```

Four full runs gave identical counts; the last two produced the same profile env store path
(`/nix/store/6bi9pdh617bn72xrsxqfwh9hjzilsg4j-user-environment`), so the row is deterministic for
the pinned channel revision `ff8c1669a92f2e940794464130164ea73ed8c9a6`. `_index.json` was not
written by this row (other families were harvesting concurrently).

## Sources

* nix.dev — *Using Nix within Docker*: the official image is `dockerTools.buildLayeredImage`, not a
  distro rootfs, minimal Nix runtime deps — https://nix.dev/manual/nix/development/installation/installing-docker
* `NixOS/nix` `docker.nix` (default packages: nix, bashInteractive, coreutils-full, gnutar, gzip,
  gnugrep, which, curl, less, wget, man, cacert, findutils, iana-etc, gitMinimal) —
  https://github.com/NixOS/nix/blob/master/docker.nix
* nixpkgs `nixos/modules/config/system-path.nix` (`corePackages`, `defaultPackages`) —
  https://github.com/NixOS/nixpkgs/blob/nixos-unstable/nixos/modules/config/system-path.nix
* nixpkgs `nixos/modules/tasks/network-interfaces.nix` (`corePackages = [ host hostname iproute2
  iputils ]`, nettools) and discourse confirmation —
  https://discourse.nixos.org/t/why-my-ifconfig-points-to-nettools-rather-than-inetutils/68254
* nixpkgs `nixos/modules/profiles/base.nix`, `.../profiles/minimal.nix`,
  `nixos/modules/installer/cd-dvd/installation-cd-{minimal,base}.nix`,
  `nixos/modules/profiles/installation-device.nix` (at channel revision `ff8c1669a92f…`)
* `nix profile install` reference (new CLI; needs `nix-command`) —
  https://nix.dev/manual/nix/2.26/command-ref/new-cli/nix3-profile-install
