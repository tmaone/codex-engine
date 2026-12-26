# 2-R54 — VM snapshot pipeline, Debian 13 (trixie): native Lima VM replaces the container snapshot

| Field | Value |
|---|---|
| **Item** | Task 2-R54 — run the `harvest/vm/` pipeline (protocol 32 §4) for **Debian 13**: pin → create → provision → capture → organize → verify → trim; cards + docs parser on the VM snapshot |
| **Status** | **complete** — VM snapshot `data/programs/debian-13-arm64-2026-12-26/` (`source: vm`) verified **13/13** protocol-32 §5 checks (superset of the container snapshot: 1 documented container-image removal, 0 lost; docs 4,709 vs 4,473 pages, 0 lost); frame aligned (missing 0, 114 VM-only extras); 0 leaks; cards 933 valid; docs parse 4,709 / 0 errors; trim 1,635 → 1,478 MiB; VM left stopped, present, reboot-checked (`running`) |
| **Basis** | protocol `32` v0.1, `22`, `25`, `27`; container snapshot `debian-13-arm64-2026-12-23` (733 programs, 4,473 man pages post-2-R49; system landscape `data/system/debian-13-arm64-2026-12-25`) as the comparison; `2-R52` pipeline, `2-R53` Fedora rpm branch and boot fixes; `2-R45` manpages-dev 6.9.1 note |
| **Host** | macOS 27.3.1 arm64 · limactl 2.3.2 · `vmType: vz` · 4 vCPU / 4 GiB / 28 GiB sparse · no host mounts, no GUI, no containerd |
| **Artifacts** | snapshot `data/programs/debian-13-arm64-2026-12-26/` (561 MiB curated + 143 MiB raw, git-ignored) · `data/vm/{provision,capture,verify,trim}-debian-13.json`, `data/vm/reboot-check-debian-13.json`, `data/vm/cards-vm-check.json` · `docs/2-research/data/program-surface/VM-{pin,provision,capture,verify,trim,docs-parse}.json` · isolated stores `data/cards-vm`, `data/docs-vm` · pipeline changes in `harvest/vm/` (§2) |

---

## 1. Verdict

**1. The VM pipeline runs end to end for Debian 13 through the existing dpkg path and the VM
snapshot is a superset of the container snapshot with no silent loss.** Debian needed only the
Debian family plan in `pins.json`/`vmpin.py`, a `@task` (tasksel) frame entry in
`in_vm_provision.sh`, a dated-release (non-`release-` prefix) image-URL parser and one documented
removal (§2). `pin → create → provision → capture → organize → verify → trim` produces a snapshot
with **933 programs** vs 733 (0 lost, 1 documented container-build stub, +201 new), **4,709 man
pages** vs 4,473 (0 lost, +236), **275 services** vs 9, **1,142 `/etc` entries** (604 files, 538
symlinks, 9 restricted hash-only). Verify is **13/13 PASS**; the leak check found nothing after
`vmsanitize.py` removed 5 credential items (3 guest SSH host keys, `/etc/security/opasswd` in the
units tree and in the extra-`/etc` tar).

**2. What the VM adds is the whole system layer the container could only stub:** booted `systemd`
as PID 1 (`systemd 257 (257.13-1~deb13u1)`, `is-system-running = running`, 15 running services,
0 failed, 219 units, 286 unit files, default target `graphical.target`), a real kernel
(`6.12.122+deb13-cloud-arm64`, `/proc/cmdline` `BOOT_IMAGE=/boot/vmlinuz-6.12.122+deb13-cloud-arm64
root=PARTUUID=1c417ea7-39f3-445b-946d-5505bb63c1bc ro`, `sysctl -a` **1,069 keys**, 73 loaded
modules, 8 modprobe files, 129 udev rules), the full `/etc` tree, and a nine-area system landscape
(state, kernel, devices, network, logging, PAM/login 20 profiles + 49 modules, time/locale 3
locales, package DBs 371 installed / 156 manual / **69,395 archive names**, extra `/etc` tar 289
entries). Card options 10,096 → **14,828**, doc-parsed options 11,526 → **14,574**.

**3. Frame alignment — the Debian genericcloud image already carries the container frame's
packages, nothing had to be installed.** As shipped the cloud image has **322 packages / 2,575 man
pages** (the dpkg docs exclude is in force, and `manpages` is not installed); provision removes
`/etc/dpkg/dpkg.cfg.d/excludes`, installs the frame (`man-db manpages info bash-completion groff`
+ the tasksel `standard` task, 23 packages) and the doc packages (`manpages`, `manpages-dev`),
then `--reinstall`s the 322 as-shipped packages so their own documentation lands: **371 packages /
3,788 man files** (4,743 section members in the tar, 4,709 page records after organize). The
container frame (257 packages) is a strict subset → **missing 0, 114 VM-only extras (kernel,
cloud-init, grub-efi, apparmor, netplan, shim, openssh-server, python3 stack …), verdict
`aligned`**. `manpages-posix`/`manpages-posix-dev` are not in trixie (2-R45); `manpages` and
`manpages-dev` both resolve to **6.9.1-1**, the container's versions.

**4. Debian is the first family where the base reinstall did not move the kernel:** the reinstall
ran over `linux-image-6.12.122+deb13-cloud-arm64` and the post-provision stop+start came back
`running` on the same kernel (`PROV_REBOOT=1`, 6 s boot). No initramfs/grub defect appeared; the
Fedora boot fixes (`/boot` tmpfs mask, boot-config backup/restore, bootloader deny list) stayed
on and recorded **0 boot-config changes** by the sweep.

**5. Trim is real:** `fstrim -av` **26 GiB** on `/` and 117.3 MiB on `/boot/efi`; instance dir
**1,635 → 1,478 MiB** after capture (157 MiB reclaimed), disk file 1,615 → **1,457 MiB allocated**
of 28,672 MiB apparent. VM left **stopped, present** (`codex-debian-13`, 1.4G).

**6. No blockers.** One documented removal (`policy-rc.d`, the docker build stub — the same
container artifact as Ubuntu); `retire.sh` not run, docker images untouched; the container
snapshot and `data/system`, `data/packages` for `debian-13` are unchanged.

---

## 2. What changed in the pipeline for Debian

| file | change |
|---|---|
| `vmpin.py` | Debian family plan corrected to the container's own frame: `frame_packages ["man-db","manpages","info","bash-completion","groff","@standard"]` (was a non-existent `debian-standard` package), `doc_packages ["manpages","manpages-dev"]` (dropped `manpages-posix`/`manpages-posix-dev` — not in trixie), expected doc versions 6.9.1; **dated-release detection** (`DATED_RE`) for Debian's URL form `…/trixie/20261217-2695/debian-13-genericcloud-arm64-20261217-2695.qcow2` — the template entries are digested but carry no `release-YYYYMMDD`, so the release was being recorded as `rolling`; the pin now records `release 20261217-2695`, `release_date 2026-12-17`, `resolved_by template-pinned` |
| `in_vm_provision.sh` | dpkg branch: `@<task>` entries in `frame_packages.txt` are installed as a **tasksel task** (`apt-get install tasksel` → `tasksel --task-packages standard` → `apt-get install --no-install-recommends`, list kept as `meta/tasksel-standard.txt`); the version loop skips `@` entries. Plain frame packages, doc packages, base `--reinstall`, `mandb` unchanged |
| `removals.json` | debian-13 block: `policy-rc.d` (container docker build stub, owner empty, no man page, all 10 help forms empty) |

Nothing else: capture, organize, verify, trim, sanitizer and report are family-agnostic and ran
unchanged (the dpkg facts/PAM/packages paths are those Ubuntu exercised).

Wall times: pin 4 s (323 MiB download + sha512 template digest + sha256), create 3 s (boot ~6 s),
provision 2 min 45 s incl. the post-provision reboot (44 s), capture 2 min 56 s (sweep 6 workers
~2 min, subcommands 8 s), organize 20 s, verify 10 s, trim 3 s.

## 3. Pin and VM definition (protocol 32 §2–§3)

| field | value |
|---|---|
| family / version | `debian-13` · Debian GNU/Linux 13 (trixie), `DEBIAN_VERSION_FULL 13.8` · expected `VERSION_ID` 13 · **observed 13** |
| template | `debian-13.yaml` → `_images/debian-13` + `_default/mounts` |
| image URL | `https://cloud.debian.org/images/cloud/trixie/20261217-2695/debian-13-genericcloud-arm64-20261217-2695.qcow2` |
| digest | template `sha512:d9edec26…3135c` (verified) · pinned sha256 `8027754de5a5838fbc511e142a4f9727e9477e77e61c531e52e29d6276c34ea9` · `digest_source lima-template:sha512` |
| release / date | `20261217-2695` · 2026-12-17 · pinned 2026-12-26 (UTC) · 339,214,336 bytes (323 MiB) |
| VM | `vmType: vz`, aarch64, 4 CPU, 4 GiB, 28 GiB sparse, `mounts: null`, `containerd: false`, no GUI, SSH only |
| boot | ~6 s to READY · PID 1 `systemd` · `/dev/vda1` 26G root, `/dev/vda15` `/boot/efi` |

## 4. Provision and frame alignment

`VM-provision.json`: `packages_before` **322** → `packages_after` **371** (+49); docs pages
**2,575 → 3,788** (+1,213, files in `/usr/share/man/man*`). apt commands (all `rc=0`):
`apt-get update`; `apt-get install -y --no-install-recommends man-db manpages info bash-completion
groff`; `… tasksel`; `… debian-faq bzip2 wamerican … lsof` (the 23 packages of the tasksel
`standard` task); `… manpages manpages-dev`; `… --reinstall <322 as-shipped packages>`;
`mandb --quiet`. Versions: `man-db 2.13.1-1`, `manpages 6.9.1-1`, `manpages-dev 6.9.1-1`,
`info 7.1.1-1+b1`, `groff 1.23.0-9`, `bash-completion 1:2.16.0-7`.

| step | packages | docs pages | source |
|---|---|---|---|
| as-shipped cloud image (before any install) | **322** | 2,575 (man1 635 · man2 1 · man3 28 · man4 36 · man5 315 · man6 1 · man7 449 · man8 612) | `data/vm/prov/debian-13/out/meta/packages_before.tsv`, `docs_before.tsv` |
| after frame + tasksel `standard` + doc packages + base reinstall | 371 | 3,788 (man1 733 · man2 713 · man3 1,829 · man4 38 · man5 329 · man6 1 · man7 465 · man8 635) | `…/meta/packages.tsv`, `docs_after.tsv` |
| container frame (`debian-13-arm64-2026-12-23` package DB) | 257 | 4,473 | `os/package-db/packages.tsv` |
| **delta** | **missing 0** (no exclusions needed); 114 VM-only extras (kernel, cloud-init, cloud-utils, grub-efi-arm64, shim, apparmor, netplan, openssh-server, iptables, python3 stack …) | VM man pages ⊇ container (1,989 symlink aliases; 4,709 records) | `align-before.json` / `align-after.json` |

No GUI package, nothing removed. Post-provision reboot check (`PROV_REBOOT=1`): `state=running`,
`kernel=6.12.122+deb13-cloud-arm64`.

## 5. Capture (protocol 32 §4)

`in_vm_capture.sh` (root): (1) `in_vm_extra.sh` — init identity (`systemd`), `is-system-running`
(`running`), default target, 15 running units, 0 failed, kernel, sysctl/module/udev counts, 371
packages; (2) `in_vm_system.sh` — 9-area landscape; (3) `os_services_in_container.sh` — units /
`list-unit-files` / `show` samples, sysctl, `/proc/cmdline`, udev, `/etc` tree root-enabled;
(4) `in_container.sh` — census of 1,868 entries → **933 unique names**, dpkg owners (142 distinct,
0 unowned), tars of `usr/share/{man,info,doc,help,bash-completion,zsh,fish,doc-base}`, package DB,
10 help forms per program at **HELP_PAR=6**, run under the `/boot` mask; then the subcommand pass
in-VM: 728 depth-1 probes (182 nodes) + 32 depth-2 (8 nodes) → **760 records**, 33 programs, 543
help-like (container: 528 / 132 nodes / 26 / 308). Boot-config changes by the sweep: **0**.

## 6. Verify (protocol 32 §5) — `data/vm/verify-debian-13.json`

| # | check | result |
|---|---|---|
| 1 | `non_empty` | PASS — programs 933 (floor 733), docs 4,709, services 275, init `systemd`, systemd `running` |
| 2 | `superset_programs` | PASS — 933 vs 733: lost **0**, documented 1, new 201 |
| 2 | `superset_docs` | PASS — 4,709 vs 4,473 pages: lost **0**, documented 0, new 236 |
| 2.5 | `frame_alignment` | PASS — cloud 322 → 371 pkgs; frame 257 ⊂ VM, missing 0, remaining 0 |
| 3 | `structural_meta` | PASS — 933 dirs, 0 meta.json missing, 933 jsonl records, 0 drift |
| 3 | `structural_man_parse` | PASS — 4,709 pages parsed by the roff reader, 0 errors, 0 zero-byte |
| 3 | `structural_zero_byte` | PASS — 0 zero-byte files in os/{docs,info,help,completions} |
| 3 | `structural_symlinks` | PASS — 632 symlinks, 547 dangling (unit masks → `/dev/null`) |
| 3 | `structural_manifest` | PASS — 53,236 files, 0 bad sha256, 0 missing, 0 unlisted (412.6 MiB curated) |
| 4 | `spot_reread` | PASS — 20 deterministic programs re-read from disk = 20/20 |
| 5 | `root_fields` | PASS — 9 restricted `/etc` rows (shadow hash-only, 0 content copies), `sysctl -a`, `/proc/cmdline`, 8 modprobe files, 129 udev rules |
| 6 | `leak_check` | PASS — 53,220 files scanned, 0 leaks; 20 doc examples + 16 public-key texts allowlisted; 5 redacted credential items verified absent |
| 7 | `system_layer` | PASS — 9/9 areas, no fact empty (20 PAM profiles, 49 modules, 3 locales, 69,395 apt names …) |

**Documented absence** (`harvest/vm/removals.json`, debian-13 — fails verify if not listed):
`policy-rc.d` — container image build artifact (docker stub, 255 B, `update-secureboot-policy`
marker, owner empty, no man page, all 10 help forms empty); a booted VM has no `policy-rc.d`.
Nothing was lost from Debian's own documentation.

**Discrepancy table (VM vs container).**

| metric | container `…-2026-12-23` | VM `…-2026-12-26` | delta |
|---|---|---|---|
| programs (unique names) | 733 | **933** | +201 new, 1 removed (documented) |
| programs with man / man files attached | 703 / 723 | 882 / 947 | +179 / +224 |
| programs with help capture (10 forms) | 692 | 886 | +194 |
| programs with completions | 246 (265 files) | 280 (301 files) | +34 / +36 |
| programs with a `/usr/share/doc` dir | 694 | 888 | +194 |
| distinct owning dpkg packages | 96 | 142 | +46 (0 unowned) |
| programs added for docs | 398 | 118 | frame smaller than the content set (VM ships the tools) |
| man pages in `os/man` (records) | 4,473 | **4,709** | +236, 0 lost |
| `os/info` / `os/docs` files | 17 / 1,487 | 28 / 2,070 | +11 / +583 |
| services records | 9 (systemd 9: 5 service, 4 timer) | **275** (systemd 256, init.d/openrc 17, cron 2) | +266 |
| `/etc` entries / files / symlinks / restricted | 121 / 94 / 27 / 3 | 1,142 / 604 / 538 / 9 | +1,021 / +510 / +511 / +6 |
| system layer areas | 49 unit files, no sysctl, no devices | 9 (state, kernel, devices, network, logging, pam, time, packages, etc-extra) | new |
| `systemctl` present / state | absent | present, `running`, 0 failed, 15 running | new |
| kernel / cmdline | colima VM's: `6.8.0-155-generic` | `6.12.122+deb13-cloud-arm64` / `BOOT_IMAGE=/boot/vmlinuz-… root=PARTUUID=1c417ea7-… ro` | new |
| subcommands: probes / nodes / programs / help-like | 528 / 132 / 26 / 308 | 760 / 190 / 33 / 543 | +232 / +58 / +7 / +235 |
| cards (valid) | 733 (733) | 933 (933) | +200 |
| card options | 10,096 | 14,828 | +4,732 |
| card positionals / env vars / config files | 423 / 349 / 225 | 551 / 736 / 397 | +128 / +387 / +172 |
| description in the 400–1,000-word band (G8) | 260 | 392 | +132 |
| docs parse: records / options / pages with options | 4,473 / 11,526 / 776 | 4,709 / 14,574 / 918 | +236 / +3,048 / +142 |
| docs level split program / system / development | 619 / 1,314 / 2,540 | 706 / 1,463 / 2,540 | +87 / +149 / 0 |

## 7. What the VM adds — the system landscape (`os/system`, `os/services`, `os/etc`)

| area | evidence captured |
|---|---|
| **init / services** | `ps -p 1` → `systemd`; `is-system-running` = `running`; default target `graphical.target`; 15 running services, 0 failed, 219 units; `list-unit-files` 286 lines (STATE/PRESET); 44 unit dirs, 518 unit files, 515 symlinks; 275 service records (systemd 256: 149 service, 63 target, 20 socket, 9 timer, 9 mount, 3 slice, 2 path, 1 automount; 17 init.d/openrc; 2 cron; enablement over the records: enabled 33, static 186, disabled 48, indirect 6, unknown 2; description 93.1 %); `systemctl show` samples, `systemd-analyze` time/blame/critical-chain |
| **kernel** | `6.12.122+deb13-cloud-arm64`; `/proc/cmdline`; `sysctl -a` **1,069 keys**; 73 loaded modules; `/proc/{version,filesystems,devices,sys}`; `/boot` listing (config, grub, initramfs, vmlinuz); 8 modprobe/modules-load files; 32 `/sys/class` families |
| **devices** | `/dev`, `/dev/disk/by-id`, `lsblk`, `/proc/partitions`, `udevadm info --export-db`, 129 udev rule files |
| **network** | `ip -br link/addr/route`, `ip neigh`, `ss -tulpn`, `hostnamectl`, `/etc/resolv.conf`, hosts, nsswitch, `/etc/network` + `/etc/systemd/network` + netplan config; 3 interfaces |
| **logging** | `journalctl --disk-usage`/`--header`, boot log tail (120 lines), `/var/log` listing, rsyslog/logrotate/journald configs |
| **PAM / login** | 20 `pam.d` profiles, 49 PAM modules (`/usr/lib/*/security`), `login.defs`, `/etc/security` listing, passwd/group field listings, shadow metadata (hash-only) |
| **time / locale** | `timedatectl`, `localectl`, `locale` (`LANG=C.UTF-8`), `locale -a` (3), `/etc/localtime` → Europe/Stockholm, `/etc/timezone`, `/etc/default/locale`, keyboard |
| **package DBs** | 371 installed (`dpkg-packages.tsv`), `/var/lib/dpkg/status`, `apt-mark showmanual` 156, holds, `apt-cache stats`/`policy`/`pkgnames` (**69,395**), apt sources, architecture |
| **extra `/etc`** | 289-entry tar + extracted tree (apt, network, systemd/network, ssh/sshd_config, security, login.defs, default, profile*, skel, alternatives, dpkg, ld.so.conf, cloud …) |
| **`/etc` tree** | `etc-tree.tsv` 1,142 rows (path, type, size, mtime, mode, sha256, restricted, link target); 604 content files, 538 symlinks, 9 restricted (hash only); 589 content copies |

## 8. Second line: cards and docs parser on the VM snapshot

Isolated stores (`data/cards-vm`, `data/docs-vm`; the container stores `data/cards`,
`data/docs` are untouched):

- `cards/build_cards.py --snapshots debian-13-arm64-2026-12-26 --out data/cards-vm` — **933 cards,
  933 valid, 0 invalid, 0 quarantined**, 14,828 options, 551 positionals, 736 env vars, 397 config
  files, G8 span contract 933/933, description in band 392, short of target 539, desc words
  401,144, 36 s (needs `jsonschema`, ran in a scratch venv).
- `cards/check_cards.py --root data/cards-vm --json data/vm/cards-vm-check.json` — valid 933,
  invalid 0, per-field records 13 × 933 (plus Debian's dev/prod families), G7 provenance 0 failures
  (14,125 prov lines), G1 130 rejected candidates logged.
- `probes/docs/parse.py --snapshots debian-13-arm64-2026-12-26 --cards-root data/cards-vm --docs
  data/docs-vm --out-json …/VM-docs-parse.json` — **4,709 pages, 4,709 records, 0 errors**,
  14,574 options on 918 pages, see-also 17,040 resolved / 5,568 stubs, cross-links 944 card / 33
  config, level split program 706 / system 1,463 / development 2,540, wall 2.6 s, mandoc
  cross-check 400/400.

## 9. Trim (protocol 32 §6)

| measure | value |
|---|---|
| `~/.lima/codex-debian-13` before fstrim (after capture + reboot check) | 1,635 MiB |
| `fstrim -av` inside | `/` **26 GiB** · `/boot/efi` 117.3 MiB |
| after stop | **1,478 MiB** (157 MiB reclaimed) · disk file 1,615 → **1,457 MiB** allocated, 28,672 MiB apparent |

VM left **stopped, present** (`codex-debian-13`, 1.4G); `limactl delete` frees it. `retire.sh` not run.

## 10. Files changed

- `harvest/vm/`: `vmpin.py` (Debian plan, dated-release detection), `in_vm_provision.sh` (tasksel
  `@task` frame entry, version-loop skip), `removals.json` (debian-13 `policy-rc.d`), `pins.json`
  (debian-13 pin), `README.md` (Debian report row, tasksel note).
- `docs/2-research/data/program-surface/`: `VM-{pin,provision,capture,verify,trim,docs-parse}.json`
  (debian-13 entry), `R-PROG-SUBCOMMANDS-debian.md` (regenerated from the VM snapshot).
- `data/vm/{provision,capture,verify,trim}-debian-13.json`, `data/vm/reboot-check-debian-13.json`,
  `data/vm/cards-vm-check.json`, `data/vm/trim-debian-13.fstrim.txt`.
- snapshot `data/programs/debian-13-arm64-2026-12-26/` (git-ignored), `data/cards-vm/debian-13-…`,
  `data/docs-vm/debian`.
- this report.

## 11. Notes, open items

- **Debian release naming**: Debian cloud images date the release in the path
  (`/trixie/20261217-2695/…`) without Lima's `release-` prefix; `vmpin.py` now recognises both, so
  the pin records `20261217-2695` + `2026-12-17` instead of `rolling` (Ubuntu/Fedora pins unchanged).
- **The container's `tasksel standard` frame is Debian-specific**: `ubuntu-standard` does not exist
  in Debian and `debian-standard` does not exist at all; the pin carries `@standard` and the
  provisioner installs the tasksel task (`tasksel` is then kept, as in the container image).
- **Kernel parity**: unlike Ubuntu (2-R52, the `--reinstall` pulled a newer kernel), Debian's
  reinstall kept `6.12.122+deb13-cloud-arm64` — boot and kernel identical before/after.
- **Man page aliases**: the VM man tar has 4,743 section members (1,989 symlink aliases); organize
  materialises 4,709 page files, dropping 34 aliases whose target page is already present
  (`awk.1→mawk.1`, `nc.1→nc.openbsd.1`, `vi.1→vim.1` …). The container went through the same
  filter (4,473 records), so page counts are comparable.
- **`build_cards.py`/`check_cards.py` need `jsonschema`** — scratch venv as in 2-R53; the pipeline
  scripts stay stdlib-only.
- `retire.sh` untouched: the colima docker images are still present, by instruction; the container
  snapshot `debian-13-arm64-2026-12-23` stays in `data/` (superset verified, eligible for
  retirement once the last family is migrated).
- Next: `alpine-3.24` (apk), `archlinux` (pacman), `opensuse-tumbleweed` (rpm/zypper), `gentoo`
  (emerge — needs its own image decision).
