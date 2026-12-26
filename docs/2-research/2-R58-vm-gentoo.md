# 2-R58 — VM snapshot pipeline, Gentoo (aarch64, portage/emerge + OpenRC, built image): native Lima VM replaces the container snapshot

| Field | Value |
|---|---|
| **Item** | Task 2-R58 — run the `harvest/vm/` pipeline (protocol 32 §4) for **Gentoo**: pin → create → provision → capture → organize → verify → trim; cards + docs parser on the VM snapshot |
| **Status** | **complete** — VM snapshot `data/programs/gentoo-arm64-2026-12-26/` (`source: vm`) verified **13/13** protocol-32 §5 checks (superset of the container snapshot: 0 programs lost, +49; docs 14,885 records vs 13,480, 6 documented case-collision aliases); frame aligned (container frame 294 pkgs ⊂ VM 302, missing 0, 5 VM-only extras; as-shipped 296 pkgs / 8,053 pages); 0 leaks; cards 1,525 valid; docs parse 14,885 / 0 errors; trim reclaimed 431 MiB; VM left stopped, present |
| **Basis** | protocol `32` v0.1, `22`, `25`, `27`; container snapshot `gentoo-arm64-2026-12-23` (1,476 programs, 297 packages, 13,480 man records, official `gentoo/stage3` openrc image + `harvest/prep-gentoo.sh`); `2-R52`–`2-R57` pipeline; `2-R45` (man-pages POSIX); `2-R48` (systemd-blocked dev frame note) |
| **Host** | macOS 27.3.1 arm64 · limactl 2.3.2 · `vmType: vz` · 4 vCPU / 4 GiB / 28 GiB sparse · no host mounts, no GUI, no containerd |
| **Artifacts** | snapshot `data/programs/gentoo-arm64-2026-12-26/` (curated 656 MiB, raw 208 MiB, git-ignored) · `data/vm/{provision,capture,verify,trim}-gentoo.json`, `data/vm/reboot-check-gentoo.json`, `data/vm/trim-gentoo.fstrim.txt`, `data/vm/cards-vm-check.json` · `docs/2-research/data/program-surface/VM-{pin,provision,capture,verify,trim,docs-parse}.json`, `R-PROG-SUBCOMMANDS-gentoo.md` · isolated stores `data/cards-vm`, `data/docs-vm` · pipeline changes in `harvest/vm/` + `harvest/in_container.sh` + `harvest/probe_subcommands.sh` (§2) |

---

## 1. Verdict

**1. The Lima `experimental/gentoo.yaml` template cannot boot aarch64, and the one official aarch64 Gentoo cloud image is systemd-only — the OpenRC image was built from the official stage3 tarball.**
The template has a single image, `gentoo-openstack-amd64-default-latest.qcow2` (x86_64, `vmType: qemu`, `mountType: 9p`, no digest, no aarch64 entry). Gentoo releng's
only aarch64 disk image (`releases/arm64/autobuilds/20261220T234601Z/di-arm64-cloudinit-20261220T234601Z.qcow2`,
1,188,495,360 B, sha256 `f0f7263f18b4c0bb7021e46aa1e124658f3730c9171d6ae7217ed4e4c6e42451`, verified) is built from
the **systemd** profile (`make.profile` → `default/linux/arm64/23.0/systemd`, `sys-apps/systemd-261.2`, no OpenRC init) while
the container snapshot is the official `stage3` **OpenRC** image (`sys-apps/openrc-0.64.4`, `sys-apps/systemd-utils`,
`sysvinit`). `harvest/vm/gentoo_img_build.sh` (new, the Arch precedent 2-R55) therefore turns the official
`stage3-arm64-openrc-20261220T234601Z.tar.xz` (247,971,820 B, sha256 `78769068…`, verified) into a cloud image, reusing the
releng boot artefacts of the official image (kernel `6.18.68-gentoo-dist`, its dracut initramfs, GRUB `arm64-efi` and
`/usr/lib/modules/6.18.68-gentoo-dist` — the official arm64 binhost carries **no** `sys-kernel/gentoo-kernel-bin`). The pin
records the derived qcow2 sha256 (`6352622d…`, 944,701,440 B), the tarball URL/sha256, the builder, the layout and the
rejected template/official systemd image (`pins.json` `gentoo.built_image`).

**2. Gentoo needed a new `emerge` owner branch (portage 3.0.83) and the OpenRC non-systemd path from Alpine.**
The VM snapshot is a **superset** of the container snapshot with no silent loss: **1,525 programs** vs 1,476 (0 lost,
+49), **14,885 man records** vs 13,480 (0 lost, 6 documented case-collision aliases, +1,411 = man-pages-posix 2013a
+ differences), **74 service records** (54 OpenRC init scripts + 20 systemd unit files shipped by `systemd-utils`/udev
packages), 582 `/etc` rows, nine system areas. Verify is **13/13 PASS**; the leak check found nothing after
`vmsanitize.py` removed 10 credential files (the guest's four ssh host private keys and the portage gnupg verify
keyring's two private keys — one copy each in `etc-extra`, `portage.d` and the `etc-extra` tar; path + sha256 kept in
`os/redacted.json`).

**3. Boot needed three image fixes that are now in the builder** (each cost one build, all recorded in
`data/vm/reboot-check-gentoo.json`): (a) **virtio_net**: the releng kernel has `virtio_net` built in but the VZ NIC was
never bound until `/etc/conf.d/modules` loads `virtio_pci virtio_mmio virtio_net` in the boot runlevel and the cmdline
carries `net.ifnames=0` (first boot: "interface eth0 does not exist"); (b) **Lima user**: the image bakes user `mds`
(uid 1000, wheel/users, NOPASSWD sudo) + the host's Lima public key (cloud-init is `~arm64` and absent from the
binhost: 0 binpkgs); a password-*locked* account (`passwd -l`) makes sshd refuse ("Not allowed at this time"), so the
account is `usermod -p '*'`; (c) **sudo/growpart**: the binhost is built with the systemd profile's USE, so a full
resolution of `app-admin/sudo` pulls `virtual/mta → nullmailer → virtual/logger → sys-apps/systemd` (the 2-R48 blocker) —
sudo, growpart and their runtime libs (libselinux, libsepol) are merged `--nodeps` from the same binhost.

**4. Frame alignment: container frame 294 pkgs ⊂ VM.** As shipped 296 pkgs (stage3 openrc + sudo/growpart/libselinux/
libsepol; the align step's own count of the provisioned VM is 299), after provision 302: +`app-shells/bash-completion 2.18.0`, `app-portage/gentoolkit 0.8.2`, `sys-apps/man-db
2.13.3`, `sys-apps/man-pages 6.17-r1`, `sys-apps/texinfo 7.3`, `sys-apps/man-pages-posix 2013a` (all from the official
arm64 binhost, `--getbinpkg --usepkgonly --binpkg-respect-use=n`, no compilation). Missing before alignment **0**,
remaining **0**, **5 VM-only extras** (sudo, growpart, libselinux, libsepol, man-pages-posix). No gate package, nothing
removed. Post-provision reboot (`PROV_REBOOT=1`): `state=running (openrc)`, 32 services started, 0 crashed, same kernel.

**5. What the VM adds is the system layer the container could only stub:** booted OpenRC 0.64.4 (`rc-status --all` 32
started, 0 crashed, 54 `/etc/init.d` scripts, `/etc/runlevels` 5 runlevels), the real kernel (`6.18.68-gentoo-dist`,
`/proc/cmdline`, `sysctl -a` **1,041 keys**, 27 loaded modules, 5 modprobe files, 126 udev rules files, 63 `/sys/class`
families, 2 interfaces), `/etc` tree (582 rows, 297 files, 285 symlinks, 12 restricted hash-only) and the nine-area
landscape (state, kernel, devices, network, logging, PAM/login 31 profiles + 49 modules, time/locale
`Factory` + 3 locales, package DBs 302 installed / `emerge --info` / world / make.conf / binrepos / 19,469 ebuild-tree
package names, extra `/etc` tar 213 entries incl. `etc/portage`). Card options 20,982 → **21,457**, doc-parsed options
13,777 → **13,911**.

**6. The sweep powered the VM off once — Gentoo's `/bin/halt.sh` is the Alpine `update-conf` of this family.**
The first capture ended with `INIT: Switching to runlevel: 0` after 422/1,525 names: the sweep ran `/bin/halt.sh --help`
and that script is `exec /sbin/poweroff -dhn` (it ignores its arguments). `halt.sh`, `revdep-rebuild.sh`,
`openrc-shutdown`, `openrc-init` are now on the sweep deny list (`harvest/in_container.sh`) and the probe deny list
(`harvest/probe_subcommands.sh`); the re-run finished in-VM capture 06:19:10 → 06:20:28 UTC with **0 boot-config
changes** (sweep in `unshare -m` with `/boot` masked).

**7. Second line (isolated stores `data/cards-vm`, `data/docs-vm`):** cards `1515`… **1,525 cards, 1,525 valid, 0
invalid, 0 errors**, 21,457 options, 687 env vars, 345 config files, G8 span contract 1,525/1,525, description in band
327, 373,330 desc words (40.7 s). Docs parser: **14,885 pages, 14,885 records, 0 errors**, 13,911 options on 830 pages,
see-also 17,767 resolved / 29,434 stubs, cross-links 1,010 card / 25 config, level split program 1,164 / system 1,161 /
development 12,560, mandoc cross-check 400/400 (wall 8.4 s).

**8. Trim** — `fstrim -av` inside: `/boot 424.9 MiB`, `/ 4.1 GiB`; instance dir 3,477 → **3,046 MiB** (reclaimed 431),
disk file 3,456 → 3,025 MiB of 28,672 MiB apparent. VM left **stopped, present** (`codex-gentoo`); `retire.sh` not run;
docker untouched. The helper VM `p4-u2604` was reused for the image build and left stopped.

**9. No blockers.** Time budget: the image build (stage3 + webrsync + 7 binpkgs) is ~6 min per attempt; the pin/create/
provision path ~25 min; capture 3 min; organize 1 min; verify 2 min; cards+docs 1 min. Total round ~2 h, mostly the
five image-build iterations needed for §3/§6.

---

## 2. What changed in the pipeline for Gentoo (emerge + OpenRC)

| file | change |
|---|---|
| `vmpin.py` | gentoo family plan: `frame_packages [app-shells/bash-completion, app-portage/gentoolkit, sys-apps/man-db, sys-apps/man-pages, sys-apps/texinfo]`, `doc_packages [sys-apps/man-pages-posix]`, expected versions (man-pages 6.17, man-db 2.13.3, texinfo 7.3, man-pages-posix **2013a** — the binhost version), `docs_suppression_file: null`, and a `local_image` plan (built image, tarball URL/mirror/sha256/bytes/date, builder, layout, provenance, rejected template image) |
| `gentoo_img_build.sh` (new) | builds the OpenRC aarch64 cloud image from the official stage3 tarball + the official binhost: GPT (512 MiB ESP + 7 GiB ext4), releng kernel/initramfs/GRUB/modules copied from the reference extract, manual `grub.cfg` (`net.ifnames=0`), portage tree cached in the build VM (`/var/tmp/gentoo-tree`) with a webrsync retry loop, `emerge --getbinpkg --usepkgonly --binpkg-respect-use=n --nodeps` for sudo/growpart/libselinux/libsepol, `/etc/conf.d/modules` + `modules-load.d` for virtio, `net.eth0`/`dhcpcd` + `sshd` in the default runlevel, Lima user + key + sshd_config block, cache cleanup, `qemu-img convert -c` |
| `gentoo_ref_extract.sh` (new) | extracts the releng boot pieces (kernel, initramfs, GRUB `arm64-efi` + `EFI/BOOT/BOOTAA64.EFI`, `/usr/lib/modules/6.18.68-gentoo-dist`) from the official `di-arm64-cloudinit` qcow2 via `qemu-nbd` |
| `gentoo_finalize_img.sh` (new) | applies the Lima-user/SSH block to an already-built image in place via `qemu-nbd` (used once: a rebuild ran after the helper VM had dropped `/tmp/lima-user.pub`) |
| `lima_yaml.py` | emits `mountType: virtiofs` for `vz` — the gentoo template's `mountType: 9p` is rejected by the VZ driver even with `mounts: []` |
| `in_vm_provision.sh` | new `emerge)` branch: vdb dumps (`ls -d /var/db/pkg/*/*`), make.conf/profile/binrepos/world/`emerge --info`, `emerge --getbinpkg --usepkgonly --binpkg-respect-use=n --quiet-build=y --noreplace <frame + doc>`, descriptions from the vdb `DESCRIPTION`, versions from the vdb, repo names from the cached binhost index with the ebuild-tree fallback, `mandb --quiet` |
| `in_vm_align.sh` | emerge in `package_available` (vdb or binhost index CPV), `pkg_version`, `pkg_dump`, `align_label` and the install step (`--noreplace`) |
| `in_vm_extra.sh` | emerge package block (vdb count, repo/eBuild names, `emerge_version`) |
| `in_vm_system.sh` | packages area: **emerge branch** (vdb, world, make.conf, profile, `emerge --info`, `/etc/portage` copy, portage DB listings, ebuild-tree repo names, binhost index names, facts `installed_packages`/`repo_pkg_names`/`binhost_pkg_names`/`emerge_version`); etc-extra tar adds `etc/portage etc/gentoo-release etc/rc.conf etc/kernel etc/modprobe.d etc/sandbox.d etc/udev etc/mke2fs.conf` |
| `vmframe.py` | `installed()` understands the gentoo vdb `category/name-version(-rN)` lines |
| `harvest/in_container.sh` | sweep deny list + `emerge-webrsync etc-update dispatch-conf env-update fixpackages glsa-check gcc-config eselect halt.sh revdep-rebuild.sh openrc-shutdown openrc-init` (§1.6) |
| `harvest/probe_subcommands.sh` | deny list + the same gentoo names |
| `removals.json` | gentoo family: 6 `kind: doc` case-collision aliases (openssl 3.5.10 `3ossl` → VM spelling) |

Nothing else: organize, verify, report, cards and docs parser ran unchanged (the OpenRC state path from Alpine was
reused: `init` = sysvinit `init`, `init_manager openrc`, `openrc_state running`).

## 3. Pin and VM definition (protocol 32 §2–§3)

| field | value |
|---|---|
| family / version | `gentoo` · Gentoo Linux (rolling, `ID=gentoo`, `VERSION_ID 2.18`) |
| template | `experimental/gentoo.yaml` — **rejected** (x86_64 only, qemu, `mountType 9p`, no digest) |
| source tarball | `https://distfiles.gentoo.org/releases/arm64/autobuilds/20261220T234601Z/stage3-arm64-openrc-20261220T234601Z.tar.xz` (mirror `gentoo.osuosl.org`) |
| sha256 / bytes | `78769068434c7378f0628b1b5e054ac3d57022107358073853b68c37de6341cb` · 247,971,820 B · release date 2026-12-20 · `resolved_by built-from-official-stage3` |
| built image | `data/vm/images/gentoo-openrc-arm64-cloudimg-2026-12-26.qcow2` · sha256 `6352622d47a5b49abbc576101e311d99783ff36be068982444ff5cc2f42e4f60` · 944,701,440 B · 7.52 GiB virtual · `digest_source built-at-pin:sha256 of the derived qcow2 (Lima verifies this)` |
| rejected official image | `di-arm64-cloudinit-20261220T234601Z.qcow2` sha256 `f0f7263f…` (systemd profile; source of kernel/initramfs/GRUB/modules) |
| VM | `vmType: vz`, aarch64, 4 CPU, 4 GiB, 28 GiB sparse, `mounts: null`, `mountType: virtiofs`, `containerd: false`, no GUI, SSH only |
| boot | GRUB arm64-efi → `kernel-6.18.68-gentoo-dist` (root 7 GiB ext4 by UUID, ESP on `/boot`) · PID 1 sysvinit `init` → OpenRC 0.64.4 · `net.ifnames=0` · ~30 s to READY |

## 4. Provision and frame alignment

`VM-provision.json`: `packages_before` **296** → `packages_after` **302** (+6); docs pages **8,053 → 9,204**.
Commands (all `rc=0`): `env USE=-systemd -sendmail -selinux ACCEPT_KEYWORDS=~arm64 emerge --getbinpkg --usepkgonly
--binpkg-respect-use=n --quiet-build=y -q --noreplace app-shells/bash-completion app-portage/gentoolkit sys-apps/man-db
sys-apps/man-pages sys-apps/texinfo sys-apps/man-pages-posix`; `mandb --quiet`.

| step | packages | docs pages | source |
|---|---|---|---|
| built image (as shipped) | **296** | **8,053** (man1 977 · man2 514 · man3 10,633 · man5 279 · man7 438 · man8 403 …) | `data/vm/prov/gentoo/out/meta/packages_before.tsv`, `docs_before.tsv` |
| after emerge frame + posix | 302 | 9,204 (+man0p 82 · man1p 175 · man3p 882 · +man1 11 · +man5 1) | `…/meta/packages.tsv`, `docs_after.tsv` |
| frame alignment | aligned — target 294, VM 299 at align time, **missing 0**, installed 0, remaining **0**, 5 VM-only extras; after alignment 302 | 9,204 | `frame_alignment` in `_snapshot.json`, `align-before.json` / `align-after.json` |
| container frame (`gentoo-arm64-2026-12-23` package DB) | 294 | 13,480 (incl. symlink aliases) | `os/package-db/packages.tsv` |
| **delta** | 294 ⊆ 302, **5 VM-only extras** (sudo, growpart, libselinux, libsepol, man-pages-posix) | VM ⊇ container, 6 documented aliases | `align-before.json` / `align-after.json` |

Provision wall ~3.5 min (two program censuses dominate, 4,790 → 4,864 entries each); post-provision reboot check:
`state=running (openrc)`, 32 started / 0 crashed, kernel `6.18.68-gentoo-dist`. No GUI package, nothing removed.

## 5. Capture (protocol 32 §4)

`in_vm_capture.sh` (root): (1) `in_vm_extra.sh` — init from `/proc/1/comm` (`init`), `init_manager openrc`, 32 started /
0 crashed, kernel, sysctl 1,041 keys, 27 modules, 302 packages, repo names 19,469; (2) `in_vm_system.sh` — 9-area
landscape (31 PAM profiles / 49 modules, 3 locales, timezone `Factory`, `/etc/portage` copy, portage/binhost listings);
(3) `os_services_in_container.sh` — `rc-status --all`, `rc-update show -v`, `rc-service` samples, `/etc/init.d` +
`/etc/runlevels` + `/etc/conf.d`, sysctl, `/proc/cmdline`, `/etc` tree root-enabled (582 rows); (4) `in_container.sh`
under the `/boot` mask — census → **1,525 unique names**, owner attribution via `qfile -v` (`owner_db: emerge`,
portage-utils 0.97.1), tars of
`usr/share/{man,info,doc,help,…}`, package DB, 10 help forms at `HELP_PAR=6`; subcommand pass in-VM: 25 programs
probed, **118 depth-1 nodes** (472 probes, 305 help-like), 3 timeouts, 0 depth-2 candidates. Boot-config changes on
disk: **0**. In-VM capture 06:19:10 → 06:20:28 UTC.

## 6. Verify (protocol 32 §5) — `data/vm/verify-gentoo.json`

| # | check | result |
|---|---|---|
| 1 | `non_empty` | PASS — programs 1,525 (floor 1,476), docs 14,885 records, services 74, init `init` (openrc), state `running` |
| 2 | `superset_programs` | PASS — 1,525 vs 1,476: lost **0**, new 49 |
| 2 | `superset_docs` | PASS — 14,885 vs 13,480 pages: lost **0** (6 documented case-collision aliases), new 1,411 |
| 2.5 | `frame_alignment` | PASS — cloud image 299 pkgs (verify count) → 302, frame target 294 ⊂ VM, missing before 0, remaining 0, 5 VM-only extras |
| 3 | `structural_meta` | PASS — 1,525 dirs, 0 meta.json missing, 1,525 jsonl records, 0 drift |
| 3 | `structural_man_parse` | PASS — 14,885 pages parsed by the roff reader, 0 errors, 0 zero-byte |
| 3 | `structural_zero_byte` | PASS — 0 zero-byte files in os/{docs,info,help,completions} |
| 3 | `structural_symlinks` | PASS — 151 symlinks, 140 dangling (OpenRC runlevel/init.d links, /dev/null) |
| 3 | `structural_manifest` | PASS — 67,830 files, 0 bad sha256, 0 missing, 0 unlisted (146.3 MiB hashed) |
| 4 | `spot_reread` | PASS — 20 deterministic programs re-read from disk = 20/20 |
| 5 | `root_fields` | PASS — 12 restricted `/etc` rows (shadow hash-only, 0 content copies), `sysctl -a`, `/proc/cmdline`, 5 modprobe files, 126 udev rules files |
| 6 | `leak_check` | PASS — 67,828 files scanned, 0 leaks; 3 doc examples + 4 public-key texts allowlisted; 10 redacted files verified absent |
| 7 | `system_layer` | PASS — 9/9 areas, no fact empty (31 PAM profiles, 49 modules, 3 locales, 19,469 repo names, 1,041 sysctl keys …) |

**Documented absences** (`harvest/vm/removals.json`, family `gentoo`): 6 `kind: doc` entries —
`man3/OPENSSL_VERSION_MINOR.3ossl`, `OPENSSL_version_build_metadata`, `OPENSSL_version_patch`,
`OPENSSL_version_pre_release`, `OSSL_TRACE_BEGIN`, `OSSL_TRACE_STRING`: the container's `dev-libs/openssl 3.5.10` man3
ships them as `.so` aliases while the VM's `dev-libs/openssl 3.6.x` man tar carries the other case spelling
(`OPENSSL_version_minor.3ossl`, …), and organize keeps one spelling on the case-insensitive host.

**Discrepancy table (VM vs container).**

| metric | container `…-2026-12-23` | VM `…-2026-12-26` | delta |
|---|---|---|---|
| programs (unique names) | 1,476 | **1,525** | +49 new, 0 lost |
| programs with man / man files attached | 846 / 921 | 882 / 1,076 | +36 / +155 |
| programs with help capture (10 forms) | 1,438 | 1,473 | +35 (52 names on the deny list) |
| man records in `os/man` | 13,480 | **14,885** | +1,411 (+ man-pages-posix 2013a; 6 documented) |
| services records | none | **74** (OpenRC 54 init scripts, systemd unit files 20; enabled 34 / disabled 33 / static 7) | new, real state |
| `/etc` tree rows / files / symlinks / restricted | none | 582 / 297 / 285 / 12 | new |
| system layer areas | none | 9 | new |
| init / state | container init | sysvinit `init` + OpenRC 0.64.4, 32 started, 0 crashed | new |
| kernel / cmdline | colima VM's | `6.18.68-gentoo-dist` / `root=UUID=… ro console=ttyAMA0 console=hvc0 net.ifnames=0` | new |
| packages (installed) | 297 | 302 | +5 |
| subcommands: records | none | 118 nodes (472 probes), 25 programs | new |
| cards (valid) | 1,476 (1,476) | 1,525 (1,525) | +49 |
| card options | 20,982 | 21,457 | +475 |
| card positionals / env / config files | 502 / 559 / 323 | 539 / 687 / 345 | +37 / +128 / +22 |
| description in the 400–1,000-word band (G8) | 289 | 327 | +38 |
| docs parse: records / options / pages with options | 13,480 / 13,777 / 819 | 14,885 / 13,911 / 830 | +1,405 / +134 / +11 |
| docs level split program / system / development | 1,074 / 1,068 / 11,338 | 1,164 / 1,161 / 12,560 | +90 / +93 / +1,222 |

## 7. What the VM adds — the system landscape (`os/system`, `os/services`, `os/etc`)

| area | evidence captured |
|---|---|
| **init / services** | `/proc/1/comm` = `init` (sysvinit), `init_manager openrc`, OpenRC 0.64.4; `rc-status --all` (32 started, 0 crashed), `rc-update show -v`, `rc-service --list`, 74 service records (enablement enabled 34 / disabled 33 / static 7, descriptions 82.4 %), 5 runlevels, `/etc/init.d` 54 scripts |
| **kernel** | `6.18.68-gentoo-dist`; `/proc/cmdline`; `sysctl -a` **1,041 keys**; 27 loaded modules; 5 modprobe files; `/boot` listing (kernel 20.6 MiB, initramfs 41.9 MiB, ESP); 63 `/sys/class` families |
| **devices** | `/dev`, `/dev/disk/by-id`, `lsblk`, `/proc/partitions`, 126 udev rules files (the `systemd-utils` udev rule set), `udev` db + data entries |
| **network** | `ip -br link/addr/route`, `ip neigh`, `ss -lntup`, `/etc/hosts`, `nsswitch.conf`, `resolv.conf`, `/etc/conf.d/net` (`config_eth0=dhcp`); 2 interfaces (lo, eth0 192.168.5.15/24 + fe80::/64) |
| **logging** | `/var/log` listing, `/etc/logrotate.d`, `/etc/rsyslog.d`; no journald (systemd absent) |
| **PAM / login** | 31 `pam.d` profiles, 49 PAM modules, `login.defs`, `/etc/security`, shadow metadata (hash-only) |
| **time / locale** | `/etc/localtime` → `Factory`, `/etc/timezone`; 3 locales (`locale -a`) |
| **package DBs** | 302 installed (`vdb` listing), `/var/lib/portage/world`, `/etc/portage/make.conf` + `make.profile` + `binrepos.conf` (`gentoo` arm64 binhost, verify-signature), `emerge --info`, `/etc/portage` copy, **19,469** `<cat>/<pkg>` names from the synced ebuild tree, Portage 3.0.83 (python 3.13.18, gcc-16, glibc 2.43-r8) |
| **extra `/etc`** | 213-entry tar + extracted tree (`/etc/portage`, `conf.d`, `init.d`, `runlevels`, `ssh/sshd_config`, `security`, `login.defs`, `kernel`, `modprobe.d`, `sandbox.d`, …) |
| **`/etc` tree** | `etc-tree.tsv` 582 rows (path, type, size, mtime, mode, sha256, restricted, link target); 297 content files, 285 symlinks, 12 restricted (hash only) |

## 8. Second line: cards and docs parser on the VM snapshot

Isolated stores (`data/cards-vm`, `data/docs-vm`; the container stores `data/cards`, `data/docs` untouched):

- `cards/build_cards.py --snapshots gentoo-arm64-2026-12-26 --out data/cards-vm` — **1,525 cards, 1,525 valid, 0 invalid,
  0 errors**, 21,457 options, 539 positionals, 687 env vars, 345 config files, G8 span contract 1,525/1,525, description in
  band 327, short of target 1,196, desc words 373,330, prov lines 23,014 (run with the Hermes venv python: it has
  `jsonschema`).
- `cards/check_cards.py --root data/cards-vm --json data/vm/cards-vm-check.json` — valid 1,525, invalid 0.
- `probes/docs/parse.py --snapshots gentoo-arm64-2026-12-26 --cards-root data/cards-vm --docs data/docs-vm --out-json
  …/VM-docs-parse.json` — **14,885 pages, 14,885 records, 0 errors**, 13,911 options on 830 pages, 370 pages with files,
  155 with env, see-also 17,767 resolved / 29,434 stubs, cross-links 1,010 card / 25 config, level split program 1,164 /
  system 1,161 / development 12,560, 6,123,679 description words, wall 57.4 s, mandoc cross-check 400/400.
  (`VM-docs-parse.json`'s `families` object holds the latest family only, 2-R56 note — the numbers are its gentoo block.)

## 9. Trim (protocol 32 §6)

| measure | value |
|---|---|
| `~/.lima/codex-gentoo` before | 3,477 MiB |
| `fstrim -av` inside | `/boot: 424.9 MiB trimmed (vda1)`, `/: 4.1 GiB trimmed (vda2)` |
| after fstrim (running) / after stop | **3,046 / 3,046 MiB** (reclaimed 431) · disk file 3,456 → **3,025 MiB** allocated, 28,672 MiB apparent |

VM left **stopped, present** (`codex-gentoo`, ~3.0 GiB); `limactl delete` frees it. `retire.sh` not run; docker images
untouched. Helper VM `p4-u2604` (image build host) left stopped; its `/var/tmp` (>200 MiB of stage3/ref files removed;
the stage3 tarball stays in `data/vm/images/` as the pinned source).

## 10. Files changed

- `harvest/vm/`: `vmpin.py`, `gentoo_img_build.sh` (new), `gentoo_ref_extract.sh` (new), `gentoo_finalize_img.sh`
  (new), `lima_yaml.py`, `in_vm_provision.sh`, `in_vm_align.sh`, `in_vm_extra.sh`, `in_vm_system.sh`, `vmframe.py`,
  `pins.json`, `removals.json`, `README.md`.
- `harvest/in_container.sh` (deny list), `harvest/probe_subcommands.sh` (deny list).
- `docs/2-research/data/program-surface/`: `VM-{pin,provision,capture,verify,trim,docs-parse}.json` (gentoo entry),
  `R-PROG-SUBCOMMANDS-gentoo.md` (regenerated from the VM snapshot).
- `data/vm/{provision,capture,verify,trim}-gentoo.json`, `data/vm/trim-gentoo.fstrim.txt`,
  `data/vm/reboot-check-gentoo.json`, `data/vm/cards-vm-check.json`, run logs (`data/vm/*-run-gentoo.log`, git-ignored).
- snapshot `data/programs/gentoo-arm64-2026-12-26/` (git-ignored), `data/cards-vm/gentoo-arm64-2026-12-26`,
  `data/docs-vm/gentoo`.
- image `data/vm/images/gentoo-openrc-arm64-cloudimg-2026-12-26.qcow2` (+ `.sha256`), source tarball
  `data/vm/images/stage3-arm64-openrc-20261220T234601Z.tar.xz`, reference files
  `data/vm/images/di-arm64-cloudinit-20261220T234601Z.qcow2.{sha256,DIGESTS,CONTENTS.gz}` (all git-ignored).
- this report.

## 11. Notes, open items

- **The pin was re-cut five times** while the builder was debugged (same stage3 tarball; the `built_image` is the qcow2
  hash). `pins.json` keeps the history of the earlier hashes. The image now in `data/vm/images/` is the last build:
  user + key + sshd block applied by `gentoo_img_build.sh` (or `gentoo_finalize_img.sh` when the pubkey is missing).
- **No cloud-init on this image.** `app-emulation/cloud-init` is `~arm64` and absent from the official `23.0/arm64`
  binhost (0 binpkgs; also no `sys-fs/udev-init-scripts` or `sys-kernel/gentoo-kernel-bin`). Hostname/network are static
  (`gentoo`, `dhcpcd` service on `eth0`, `net.ifnames=0`), the Lima user is baked, and the root partition stays 7 GiB
  (Lima grows the disk to 28 GiB but nothing grows the partition — no growpart on first boot; the snapshot takes 656 MiB
  so this is sufficient, but a bigger capture would need `sys-fs/growpart` + a resize step).
- **Binhost USE skew.** The official arm64 binhost is built with the systemd profile's USE (dbus `USE=systemd`), and the
  openrc-profile stage3's `sudo` resolution reaches `virtual/logger → systemd` (the 2-R48 blocker). Provision/align pass
  `USE="-systemd -sendmail -selinux"` and `--binpkg-respect-use=n`, which accepts the binpkgs without scheduling
  systemd; the builder merges sudo/growpart with `--nodeps` plus their libs.
- **Sweep deny list** (52 gentoo names now): `/bin/halt.sh` powers the VM off (`exec /sbin/poweroff -dhn`),
  `revdep-rebuild.sh`/`emerge-webrsync`/`etc-update`/`dispatch-conf`/`env-update`/`eselect`/`gcc-config` change state,
  `openrc-shutdown`/`openrc-init` are the OpenRC equivalents of `shutdown`/`init`.
- **`emerge` is not run by the sweep** (already on the deny list); `qfile -v` owners work because `app-portage/portage-utils`
  0.97.1 is in the stage3.
- **Timezone fact is `Factory`** (the stage3 `localtime` symlink) — the VM has no `timedatectl`; recorded as-is.
- **Rolling semantics:** the tarball is dated (`20261220T234601Z`) but the family has no release number (`release: rolling`);
  a bump is an `update-pin`/rebuild (`vmpin.py pin --update` for normal pins; the built image is rebuilt from a newer
  tarball + reference image).
- **Dev frame (2-R48)** untouched: this is the baseline frame. The dev-profile Gentoo frame (systemd-blocked) stays an
  open item; the `--nodeps`/USE pattern here is the workaround to start from.
- `retire.sh` untouched: the container snapshot `gentoo-arm64-2026-12-23` (and `data/system`, `data/packages` for gentoo)
  stay in `data/` (superset verified).
- Next: `nixos` (the last family without a VM snapshot) / the dev frames.
