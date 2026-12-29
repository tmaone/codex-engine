# 2-R56 — VM snapshot pipeline, openSUSE Tumbleweed (aarch64, rolling): native Lima VM replaces the container snapshot

| Field | Value |
|---|---|
| **Item** | Task 2-R56 — run the `harvest/vm/` pipeline (protocol 32 §4) for **openSUSE Tumbleweed**: pin → create → provision → capture → organize → verify → trim; cards + docs parser on the VM snapshot |
| **Status** | **complete** — VM snapshot `data/programs/opensuse-tumbleweed-arm64-2026-12-26/` (`source: vm`) verified **13/13** protocol-32 §5 checks (superset of the container snapshot: 4 documented absences, 0 lost; docs 6,015 vs 5,249 pages); frame aligned (container frame 186 pkgs, missing before 4 → remaining 0, 2 documented container-only exclusions, 199 VM-only extras); 0 leaks; cards 1,507 valid; docs parse 6,015 / 0 errors; trim 1,483 → 1,244 MiB; VM left stopped, present, reboot-checked (`running`) |
| **Basis** | protocol `32` v0.1, `22`, `25`, `27`; container snapshot `opensuse-tumbleweed-arm64-2026-12-23` (829 programs, 5,249 man pages post-2-R49 incl. the 2-R45 man-pages-posix fetch man0p/man1p/man3p; package DB 186 installed); `2-R52`/`2-R53`/`2-R54`/`2-R55` pipeline; `harvest/prep-opensuse.sh` (frame = gawk, man, man-pages, info, bash-completion + patterns base/enhanced_base) |
| **Host** | macOS 27.3.1 arm64 · limactl 2.3.2 · `vmType: vz` · 4 vCPU / 4 GiB / 28 GiB sparse · no host mounts, no GUI, no containerd |
| **Artifacts** | snapshot `data/programs/opensuse-tumbleweed-arm64-2026-12-26/` (274 MiB: 125 curated + 149 raw, git-ignored) · `data/vm/{provision,capture,verify,trim}-opensuse-tumbleweed.json`, `data/vm/reboot-check-opensuse-tumbleweed.json`, `data/vm/trim-opensuse-tumbleweed.fstrim.txt`, `data/vm/cards-vm-check.json` · `docs/2-research/data/program-surface/VM-{pin,provision,capture,verify,trim,docs-parse}.json`, `R-PROG-SUBCOMMANDS-opensuse.md` · isolated stores `data/cards-vm`, `data/docs-vm` · pipeline changes in `harvest/vm/` (§2) |

---

## 1. Verdict

**1. The Lima `experimental/opensuse-tumbleweed.yaml` aarch64 image boots under `vz` as shipped — no
image build needed.** The template's aarch64 entry is the unpinned `openSUSE-Tumbleweed-Minimal-VM.aarch64-Cloud.qcow2`
(`download.opensuse.org/ports/aarch64/tumbleweed/appliances/…`, 290,610,688 bytes, sha256
`21d425d2…`, `Last-Modified` 2026-12-24, served through the mirror `ftp.gwdg.de`). The pin resolves
the unpinned URL once, records the sha256 (`resolved_by template-latest+resolved`,
`digest_source computed-at-pin`) plus the template URL (`template_url`), downloads 277 MiB. First
boot: `openSUSE Tumbleweed`, `ID=opensuse-tumbleweed`, `VERSION_ID=20261223` (container: 20261221),
kernel `7.3.10-1-default`, `systemd` PID 1 `running`, GPT `/dev/vda1` 512M ESP `/boot/efi` +
`/dev/vda2` 27.5G `/` (growpart done), SELinux enabled (`security=selinux selinux=1`).

**2. openSUSE needed a new `zypper` path inside the existing `rpm` owner branch** (§2) and the VM
snapshot is a **superset** of the container snapshot with no silent loss: `pin → create → provision
→ capture → organize → verify → trim` yields **1,507 programs** vs 829 (0 lost, 4 documented
versioned-library names, +682 new), **6,015 man pages** vs 5,249 (0 lost, +766), **324 services**
(container: none), **1,661 `/etc` rows** (1,585 files, 76 symlinks, 7 restricted hash-only), a
nine-area system landscape. Verify is **13/13 PASS**; the leak check found nothing after
`vmsanitize.py` removed 4 guest SSH host keys.

**3. The image strips documentation at build time and the docs had to be put back:** it ships
`/usr/etc/zypp/zypp.conf.d/50-excludedocs.conf` (`rpm.install.excludedocs = yes`) — **0 man files**
as shipped. Provision overlays `/etc/zypp/zypp.conf.d/99-docs.conf` (`rpm.install.excludedocs = no`,
as `harvest/prep-opensuse.sh` does), `zypper refresh`, installs the frame + doc packages
(`man`, `man-pages`, `info`, `bash-completion`, `gawk`, `patterns-base-base`,
`patterns-base-enhanced_base`, `man-pages-posix`), then **force-reinstalls (`-f`) the 252 installed
packages that own `/usr/share/{man,doc,info,licenses,help}` paths** (kernel packages excluded) →
**5,000 man files**. `man-pages-posix` 2017a-2.3 is installed natively: the man0p (82) / man1p (175)
/ man3p (882) pages the container got from the 2-R45 rpm fetch are as-shipped pages in the VM.

**4. Frame alignment:** the container frame (186 installed packages, `prep-opensuse.sh` = gawk,
man, man-pages, info, bash-completion + patterns base/enhanced_base on `opensuse/tumbleweed`) is
nearly met by the cloud image: after the doc install the VM has **376 packages**, missing **4**
(`crypto-policies-scripts`, `libopenssl-3-fips-provider`, `lsb-release`, `patterns-base-fips`),
which the align step installs → **383 packages, missing 0**, 199 VM-only extras. Two container-only
packages are **documented exclusions** (`harvest/vm/frame_exclusions.json`):
`openSUSE-release-appliance-docker` (container release identity; the VM carries
`openSUSE-release-appliance-openstack`) and `libcurl-mini4` (the VM's full `libcurl4` 8.23.0-3.1
obsoletes it — zypper refuses both). `PROV_REBOOT=1`: boots back `running` on the same kernel.

**5. What the VM adds is the system layer the container could only stub:** booted `systemd`
(`is-system-running = running`, 16 running services, 0 failed, 347 unit files, 134 loaded units,
324 service records: 192 service, 73 target, 27 socket, 14 timer, 8 mount, 6 path, 3 slice,
1 automount), the real kernel (`7.3.10-1-default`, `/proc/cmdline` `BOOT_IMAGE=/boot/Image-7.3.10-1-default
root=UUID=c9d192fa-… rw quiet systemd.show_status=1 console=ttyAMA0,115200 console=tty0
security=selinux selinux=1`, `sysctl -a` **1,097 keys**, 68 loaded modules, 114 modprobe/modules-load
files, 179 udev rules), the full `/etc` tree and a nine-area landscape (state, kernel, devices,
network, logging, PAM/login 18 profiles + 53 modules, time/locale 4 locales, package DBs 383
installed / **51,134** repository names, extra `/etc` tar 1,959 entries). Card options 7,758 →
**14,262**, doc-parsed options 9,647 → **14,719**.

**6. Two pipeline defects were found and fixed in this round:** the zypper branch first ran without
an `else`, so the dnf body executed after it (rc=127 noise, and it truncated `repo_pkgnames.txt`);
and the first align attempt passed all six names in one `zypper install`, which zypper refused as a
whole because of the `libcurl-mini4` ↔ `libcurl4` conflict (rc=4) — the two container-only names
are now documented exclusions. Also: the openSUSE Minimal-VM image has **no `cmp`** (no diffutils),
so `in_vm_capture.sh` reported both tracked boot files as "restored by the sweep"; it now falls
back to `sha256sum` (`same()`). The VM was recreated from the pinned image and provisioned once
more so the recorded baseline is a single pristine run.

**7. Trim is real:** `fstrim -av` **27.5 GiB** on `/` and 498.7 MiB on `/boot/efi`; instance dir
**1,483 → 1,244 MiB** (239 MiB reclaimed), disk file 1,463 → **1,223 MiB** allocated of 28,672 MiB
apparent. VM left **stopped, present** (`codex-opensuse-tumbleweed`); `retire.sh` not run, docker
untouched.

**8. No blockers.** 4 documented absences (versioned shared libraries where the VM is newer:
glib 2.90.2 → 2.90.3, nghttp3 1.19.0 → 1.20.0, ngtcp2 1.26.0 → 1.27.0), 0 zero-byte docs, 0 pruned.

---

## 2. What changed in the pipeline for openSUSE (zypper)

| file | change |
|---|---|
| `vmpin.py` | opensuse-tumbleweed family plan: `frame_packages ["man","man-pages","info","bash-completion","gawk","patterns-base-base","patterns-base-enhanced_base"]`, `doc_packages ["man-pages-posix"]`, expected doc versions (man 2.13.3, man-pages 6.20, man-pages-posix 2017a, bash-completion 2.19.0, info 7.3), `docs_suppression_file /usr/etc/zypp/zypp.conf.d/50-excludedocs.conf`; the generic pin now also records `template_url` (the URL the template named; download.opensuse.org redirects to a rotating mirror, the sha256 is the pin) |
| `in_vm_provision.sh` | inside the `rpm)` arm: **`if command -v zypper`** → openSUSE path (the pin owner stays `rpm`: rpm package DB, zypper installer): dump `rpm -qa` before, keep a copy of the vendor excludedocs drop-in, write `/etc/zypp/zypp.conf.d/99-docs.conf` (`rpm.install.excludedocs = no`), `zypper -n --gpg-auto-import-keys refresh`, `zypper -n install -y <frame + doc packages>` (**recommends on** — the `patterns-base-*` packages carry their members as Recommends), compute the doc-owning packages (`rpm -ql` → `/usr/share/{man,doc,info,licenses,help}/`, kernel packages skipped), `zypper -n install -y -f --no-recommends <those>` (252 packages here), then `rpm -qa` packages / descriptions / licenses, `rpm --version` + `zypper --version`, `zypper --no-refresh -n packages` → `repo_pkgnames.txt` (51,134 names), `mandb --quiet`; the dnf body is now behind `else` |
| `in_vm_align.sh` | zypper in `package_available` (`zypper --no-refresh -n info <pkg>`) and the install step (`zypper -n install -y`); `align_label()` records the real install command (apt / dnf / zypper / pacman) in the provision log instead of a hard-coded apt line |
| `in_vm_system.sh` | `rpm)` package area: zypper sub-branch — `zypper lr -d` / `lr`, `patterns -i` / `-a`, `packages -i`, `products -i`, `vendors`, `services -d`, `repos`, zypper config (vendor `/usr/etc/zypp/zypp.conf` + drop-ins, `/etc/zypp/zypp.conf.d`, `zypper.conf`, `repos.d`), copy of `/etc/zypp`, `/var/lib/zypp` + `/var/cache/zypp` listings, `repo-pkgnames.txt`; `fact zypper_version`; the dnf commands moved behind `else`; `etc/zypp` added to the extra `/etc` tar |
| `in_vm_capture.sh` | `same()` fallback (`cmp -s`, else `sha256sum`) for the boot-config change test — openSUSE Minimal-VM ships no `cmp`, and the missing test reported both tracked boot files as "restored by the sweep" |
| `frame_exclusions.json` | opensuse-tumbleweed block: `openSUSE-release-appliance-docker`, `libcurl-mini4` (reasons in §1.4) |
| `removals.json` | opensuse-tumbleweed block: 4 versioned shared-library names (VM newer), `kind: program`, each with reason + the VM's replacement name |
| `pins.json` | opensuse-tumbleweed pin (image, sha256, template URL, frame/doc plans, doc versions, suppression file) |

Nothing else: capture, organize, verify, trim, report, cards and docs parser ran unchanged.

## 3. Pin and VM definition (protocol 32 §2–§3)

| field | value |
|---|---|
| family / version | `opensuse-tumbleweed` · openSUSE Tumbleweed (`ID=opensuse-tumbleweed`, `ID_LIKE="opensuse suse"`, rolling) · observed `VERSION_ID` **20261223** (container 20261221) |
| template | `experimental/opensuse-tumbleweed.yaml` (aarch64 entry = `openSUSE-Tumbleweed-Minimal-VM.aarch64-Cloud.qcow2`) |
| image URL | `https://download.opensuse.org/ports/aarch64/tumbleweed/appliances/openSUSE-Tumbleweed-Minimal-VM.aarch64-Cloud.qcow2` (resolved: `ftp.gwdg.de/pub/opensuse/ports/aarch64/tumbleweed/appliances/…`, `Last-Modified` 2026-12-24 01:15 GMT) |
| sha256 / bytes | `21d425d2d9d68ed54be22a6c733f3d065c6ff4796281d296c5763cd0aa3c4b44` · 290,610,688 B (277 MiB) · `digest_source computed-at-pin` · `resolved_by template-latest+resolved` |
| release / date | `rolling` (no dated path; `release_date: null`) · pinned 2026-12-26 (UTC) |
| VM | `vmType: vz`, aarch64, 4 CPU, 4 GiB, 28 GiB sparse, `mounts: null`, `containerd: false`, no GUI, SSH only |
| boot | ~20 s to READY · PID 1 `systemd` `running` · `/dev/vda1` 512M ESP `/boot/efi` · `/dev/vda2` 27.5G `/` (growpart) · kernel `7.3.10-1-default` · `security=selinux selinux=1` |

## 4. Provision and frame alignment

`VM-provision.json`: `packages_before` **369 rows = 364 installed** → `packages_after` **388 rows =
383 installed** (+19); docs pages **0 → 5,000**. zypper commands (all `rc=0`):
`zypper -n --gpg-auto-import-keys refresh`; `zypper -n install -y man man-pages info
bash-completion gawk patterns-base-base patterns-base-enhanced_base man-pages-posix`;
`zypper -n install -y -f --no-recommends <252 doc-owning packages>`; `zypper -n install -y
crypto-policies-scripts libopenssl-3-fips-provider lsb-release patterns-base-fips` (alignment);
`mandb --quiet`. Doc versions: `man 2.13.3-1.1`, `man-pages 6.21-1.1`, `info 7.3-1.5`,
`bash-completion 2.19.0-3.1`, `gawk 5.4.2-1.1`, `man-pages-posix 2017a-2.3` (expected 2.13.3 /
6.20 / 7.3 / 2.19.0 / 2017a; man-pages moved 6.20 → 6.21 in the newer snapshot).

| step | packages | docs pages | source |
|---|---|---|---|
| as-shipped cloud image (before any install) | **364** | **0** — docs suppressed by `/usr/etc/zypp/zypp.conf.d/50-excludedocs.conf` (`rpm.install.excludedocs = yes`) | `data/vm/prov/opensuse-tumbleweed/out/meta/packages_before.tsv`, `docs_before.tsv` |
| after docs override + frame/doc packages + `-f` reinstall | 376 | 5,000 (man0 1 · man0p 82 · man1 498 · man1p 175 · man2 541 · man2const 364 · man2type 10 · man3 1,747 · man3attr 4 · man3const 18 · man3head 3 · man3p 882 · man3type 88 · man4 41 · man5 357 · man6 1 · man7 457 · man8 740 · man9 1) | `…/meta/packages.tsv`, `docs_after.tsv` |
| frame alignment (+4: crypto-policies-scripts, libopenssl-3-fips-provider, lsb-release, patterns-base-fips — +3 deps) | **383** | 5,000 | `align-before.json` / `align-after.json` |
| container frame (`opensuse-tumbleweed-arm64-2026-12-23` package DB) | 186 | 5,249 (post-2-R49) | `os/package-db/packages.tsv` |
| **delta** | missing before **4** → remaining **0**; 2 documented exclusions; 199 VM-only extras (kernel-default, btrfsprogs, cloud-init, combustion, NetworkManager, qemu-guest-agent, selinux-policy, dracut, …) | VM man pages ⊇ container (+766) | `align-before.json` / `align-after.json` |

Provision wall 53 s + align 5 s; post-provision reboot check (`PROV_REBOOT=1`): `state=running`,
`kernel=7.3.10-1-default`. No GUI package, nothing removed.

## 5. Capture (protocol 32 §4)

`in_vm_capture.sh` (root): (1) `in_vm_extra.sh` — init identity (`systemd`), `is-system-running`
(`running`), 16 running services, 0 failed, kernel, counts, 383 packages / 51,134 repo names;
(2) `in_vm_system.sh` — 9-area landscape; (3) `os_services_in_container.sh` — units /
`list-unit-files` / `show` samples, sysctl, `/proc/cmdline`, udev, `/etc` tree root-enabled;
(4) `in_container.sh` under the `/boot` mask (`in_vm_maskboot.sh`) — census → **1,507 unique
names**, rpm owners (285 distinct, 0 unowned), tars of `usr/share/{man,info,doc,help,bash-completion,zsh,fish,doc-base}`,
package DB, 10 help forms per program at `HELP_PAR=6`; then the subcommand pass in-VM: 245
depth-1 nodes (980 probes) + 23 depth-2 (92 probes) → **1,072 records**, 35 programs, 793
help-like (container: 332 records, 83 nodes, 15 programs). Boot-config changes on disk: **0** —
the sweep ran inside `unshare -m` with `/boot` + `/boot/efi` masked by a tmpfs; the two "restored"
lines in `raw/meta/vm-boot-config-changes.txt` are a missing-`cmp` artifact (§1.6), the copies
went into the mask's tmpfs. In-VM capture 03:24:21 → 03:27:11 UTC (2 min 50 s).

Right after the sweep the guest reported `degraded` (4 failed transient units:
`run-media-system-*.mount` ×3 + `sshd.service`); a clean `limactl stop` + `start` brings it back
to `running`, 0 failed, 16 running services, kernel `7.3.10-1-default`
(`data/vm/reboot-check-opensuse-tumbleweed.json`).

## 6. Verify (protocol 32 §5) — `data/vm/verify-opensuse-tumbleweed.json`

| # | check | result |
|---|---|---|
| 1 | `non_empty` | PASS — programs 1,507 (floor 829), docs 6,015, services 324, init `systemd`, systemd `running` |
| 2 | `superset_programs` | PASS — 1,507 vs 829: lost **0**, documented 4, new 682 |
| 2 | `superset_docs` | PASS — 6,015 vs 5,249 pages: lost **0**, documented 0, new 766 |
| 2.5 | `frame_alignment` | PASS — cloud 376 → 388 rows (364 → 383 installed); frame 186 ⊂ VM, missing before 4, remaining 0 |
| 3 | `structural_meta` | PASS — 1,507 dirs, 0 meta.json missing, 1,507 jsonl records, 0 drift |
| 3 | `structural_man_parse` | PASS — 6,015 pages parsed by the roff reader, 0 errors, 0 zero-byte |
| 3 | `structural_zero_byte` | PASS — 0 zero-byte files in os/{docs,info,help,completions} (0 pruned) |
| 3 | `structural_symlinks` | PASS — 656 symlinks, 561 dangling (unit masks → `/dev/null`) |
| 3 | `structural_manifest` | PASS — 60,501 files, 0 bad sha256, 0 missing, 0 unlisted (119.1 MiB hashed; the 6,015 organized man records vs 5,000 `/usr/share/man` files is symlink/hardlink man members, as in the container) |
| 4 | `spot_reread` | PASS — 20 deterministic programs re-read from disk = 20/20 |
| 5 | `root_fields` | PASS — 7 restricted `/etc` rows (shadow hash-only, 0 content copies), `sysctl -a`, `/proc/cmdline`, 114 modprobe files, 179 udev rules |
| 6 | `leak_check` | PASS — 60,499 files scanned, 0 leaks; 1 doc example + 8 public-key texts allowlisted; 4 redacted files (guest SSH host keys ecdsa/ed25519/mldsa44_ed25519/rsa) verified absent |
| 7 | `system_layer` | PASS — 9/9 areas, no fact empty (18 PAM profiles, 53 modules, 4 locales, 51,134 repo names …) |

**Documented absences** (`harvest/vm/removals.json`, opensuse-tumbleweed — each fails verify if not
listed) — **4 versioned shared-library file names where the VM is newer** (`kind: program`):
`libglib-2.0.so.0.9000.2` → `0.9000.3` (`libglib-2_0-0` 2.90.2-2.1 → 2.90.3-1.1);
`libnghttp3.so.9.9.1` → `9.10.0` (`libnghttp3-9` 1.19.0-1.1 → 1.20.0-1.1);
`libngtcp2.so.16.12.0` → `16.13.0` and `libngtcp2_crypto_ossl.so.0.3.2` → `0.3.3` (`libngtcp2-16`,
`libngtcp2_crypto_ossl0` 1.26.0-1.1 → 1.27.0-1.1). Soname links and the rpm owner DB are present in
the VM.

**Discrepancy table (VM vs container).**

| metric | container `…-2026-12-23` | VM `…-2026-12-26` | delta |
|---|---|---|---|
| programs (unique names) | 829 | **1,507** | +682 new, 0 lost (4 documented) |
| programs with man / man files attached | 428 / 458 | 848 / 953 | +420 / +495 |
| programs with help capture (10 forms) | 798 | 1,458 | +660 |
| programs with completions | 137 (153 files) | 176 (200 files) | +39 / +47 |
| distinct owning rpm packages | 143 | 285 | +142 (0 unowned) |
| programs added for docs | 235 | 52 | −183 |
| man pages in `os/man` (records) | 5,249 | **6,015** | +766, 0 lost |
| `os/info` / `os/docs` files | 22 / 312 | 32 / 709 | +10 / +397 |
| services records | none (container image, no systemd) | **324** (systemd: 192 service, 73 target, 27 socket, 14 timer, 8 mount, 6 path, 3 slice, 1 automount; enabled 36 / disabled 55 / static 222 / indirect 10 / masked 1) | new, real state |
| `/etc` tree rows / files / symlinks / restricted | none | 1,661 / 1,585 / 76 / 7 | new |
| system layer areas | none | 9 (state, kernel, devices, network, logging, pam, time, packages, etc-extra) | new |
| `systemctl` / state | present (no systemd to talk to) | `running`, 16 running services, 0 failed, 347 unit files | new |
| kernel / cmdline | colima VM's | `7.3.10-1-default` / `BOOT_IMAGE=/boot/Image-7.3.10-1-default root=UUID=c9d192fa-… security=selinux selinux=1` | new |
| subcommands: records | 332 (83 nodes, 15 programs) | 1,072 (245 + 23 nodes, 35 programs) | +740 |
| cards (valid) | 829 (829) | 1,507 (1,507) | +678 |
| card options | 7,758 | 14,262 | +6,504 |
| card positionals / env vars / config files | 201 / — / — | 441 / 598 / 262 | +240 |
| description in the 400–1,000-word band (G8) | 210 | 405 | +195 |
| docs parse: records / options / pages with options | 5,249 / 9,647 / 592 | 6,015 / 14,719 / 893 | +766 / +5,072 / +301 |
| docs level split program / system / development | 590 / 960 / 3,699 | 680 / 1,596 / 3,739 | +90 / +636 / +40 |

## 7. What the VM adds — the system landscape (`os/system`, `os/services`, `os/etc`)

| area | evidence captured |
|---|---|
| **init / services** | `ps -p 1` → `systemd`; `is-system-running` = `running`; 16 running services, 0 failed, 134 loaded units, 347 unit files, 324 service records (enablement enabled 36 / disabled 55 / static 222 / indirect 10 / masked 1; descriptions 99.4 %, exec 183); 123 unit dirs, 611 unit files, 653 symlinks; `systemctl show` samples, `systemd-analyze` time/blame/critical-chain |
| **kernel** | `7.3.10-1-default`; `/proc/cmdline`; `sysctl -a` **1,097 keys**; 68 loaded modules; `/proc/{version,filesystems,devices,sys}`; `/boot` listing (Image → Image-7.3.10-1-default, initrd, grub2, efi, config, System.map, sysctl.conf, mbrid); 114 modprobe/modules-load files; 54 `/sys/class` families |
| **devices** | `/dev`, `/dev/disk/by-id`, `lsblk`, `/proc/partitions`, `udevadm info --export-db`, 179 udev rule/hwdb files |
| **network** | `ip -br link/addr/route`, `ip neigh`, `ss -tulpn`, `hostnamectl`, `/etc/resolv.conf`, hosts, nsswitch, NetworkManager + systemd-networkd config; 3 interfaces |
| **logging** | `journalctl --disk-usage`/`--header`, boot log tail, `/var/log` listing, journald/logrotate/rsyslog configs |
| **PAM / login** | 18 `pam.d` profiles, 53 PAM modules (`/usr/lib64/security`), `login.defs`, `/etc/security`, passwd/group field listings, shadow metadata (hash-only) |
| **time / locale** | `timedatectl`, `localectl`, `locale` (`LANG=en_US.UTF-8`), `locale -a` (4), `/etc/localtime` → Europe/Stockholm |
| **package DBs** | 383 installed (`rpm-packages.tsv`), zypper repos (`lr -d`, 6 repos: oss, non-oss, update, openh264 enabled; debug/source disabled), patterns installed `base`, `minimal_base`, `selinux` (+ fips, enhanced_base), `zypper packages -i`, products, vendors, `zypper-config.txt` (vendor `/usr/etc/zypp/zypp.conf` + `50-excludedocs.conf`, our `/etc/zypp/zypp.conf.d/99-docs.conf`, `repos.d/*.repo`), `/etc/zypp` + `/var/lib/zypp` + `/var/cache/zypp` listings, **51,134** repo names, zypper 1.14.103 / rpm 4.20.1 |
| **extra `/etc`** | 1,959-entry tar + extracted tree (`/etc/zypp`, `systemd`, `ssh/sshd_config`, `security`, `login.defs`, `profile.d`, `skel`, `sysconfig`, `NetworkManager`, `selinux`, `pam.d` …) |
| **`/etc` tree** | `etc-tree.tsv` 1,661 rows (path, type, size, mtime, mode, sha256, restricted, link target); 1,585 content files, 76 symlinks, 7 restricted (hash only) |

## 8. Second line: cards and docs parser on the VM snapshot

Isolated stores (`data/cards-vm`, `data/docs-vm`; the container stores `data/cards`, `data/docs`
untouched — the container parse was only re-run into `data/docs` to read its numbers):

- `cards/build_cards.py --snapshots opensuse-tumbleweed-arm64-2026-12-26 --out data/cards-vm` —
  **1,507 cards, 1,507 valid, 0 invalid, 0 errors**, 14,262 options, 441 positionals, 598 env vars,
  262 config files, G8 span contract 1,507/1,507, description in band 405, short of target 1,101,
  desc words 424,854, 39 s (needs `jsonschema` — scratch venv).
- `cards/check_cards.py --root data/cards-vm --json data/vm/cards-vm-check.json` — valid 1,507,
  invalid 0, per-field records 15 × 1,507, G7 provenance 0 failures (22,655 prov lines), G1 50
  rejected candidates logged.
- `probes/docs/parse.py --snapshots opensuse-tumbleweed-arm64-2026-12-26 --cards-root data/cards-vm
  --docs data/docs-vm --out-json …/VM-docs-parse.json` — **6,015 pages, 6,015 records, 0 errors**,
  14,719 options on 893 pages, see-also 12,483 resolved / 5,551 stubs, cross-links 871 card /
  27 config, level split program 680 / system 1,596 / development 3,739, wall 2.6 s, mandoc
  cross-check 400/400. (`VM-docs-parse.json` holds the latest family's summary — its `families`
  object was rewritten by each round's single-family run, 2-R52–R55; the numbers above are its
  opensuse block. `VM-provision/capture/verify/trim.json` merge per family.)

## 9. Trim (protocol 32 §6)

| measure | value |
|---|---|
| `~/.lima/codex-opensuse-tumbleweed` before fstrim | 1,483 MiB |
| `fstrim -av` inside | `/` **27.5 GiB** · `/boot/efi` 498.7 MiB |
| after stop | **1,244 MiB** (239 MiB reclaimed) · disk file 1,463 → **1,223 MiB** allocated, 28,672 MiB apparent |

VM left **stopped, present** (`codex-opensuse-tumbleweed`); `limactl delete` frees it. `retire.sh`
not run; docker images untouched.

## 10. Files changed

- `harvest/vm/`: `vmpin.py`, `in_vm_provision.sh`, `in_vm_align.sh`, `in_vm_system.sh`,
  `in_vm_capture.sh`, `frame_exclusions.json`, `removals.json`, `pins.json`, `README.md`.
- `docs/2-research/data/program-surface/`: `VM-{pin,provision,capture,verify,trim,docs-parse}.json`
  (opensuse-tumbleweed entry), `R-PROG-SUBCOMMANDS-opensuse.md` (regenerated from the VM snapshot).
- `data/vm/{provision,capture,verify,trim}-opensuse-tumbleweed.json`,
  `data/vm/trim-opensuse-tumbleweed.fstrim.txt`, `data/vm/reboot-check-opensuse-tumbleweed.json`,
  `data/vm/cards-vm-check.json`; run logs (`data/vm/*.log`, git-ignored).
- snapshot `data/programs/opensuse-tumbleweed-arm64-2026-12-26/` (git-ignored), `data/cards-vm/opensuse-tumbleweed-arm64-2026-12-26`,
  `data/docs-vm/opensuse`.
- image `data/vm/images/openSUSE-Tumbleweed-Minimal-VM.aarch64-Cloud.qcow2` (277 MiB, pinned).
- this report.

## 11. Notes, open items

- **openSUSE keeps rpm as the owner DB and zypper as the installer:** `owner: rpm` unchanged; the
  zypper path is selected by `command -v zypper` inside the `rpm)` arms of provision / align /
  system capture, so Fedora (dnf) is unaffected.
- **Doc suppression is a vendor drop-in** (`/usr/etc/zypp/zypp.conf.d/50-excludedocs.conf`,
  `rpm.install.excludedocs = yes`), not the container's `zypp-excludedocs` package: the image has
  no documentation on disk until `/etc/zypp/zypp.conf.d/99-docs.conf` overrides it and the
  doc-owning packages are reinstalled with `zypper -f`. The reinstall skips `kernel-*` packages
  (initramfs scripts, 2-R53 lesson).
- **Frame exclusions are package conflicts, not version skew**: the container frame's
  `libcurl-mini4` cannot coexist with the VM's `libcurl4` (obsoletes), and
  `openSUSE-release-appliance-docker` is a Docker-appliance identity that conflicts with the cloud
  image's `openSUSE-release-appliance-openstack`.
- **`man-pages-posix` 2017a** is installed as a package in the VM (2017a-2.3): man0p 82 / man1p 175
  / man3p 882 pages are native, matching the container's 2-R45 fetch.
- **SELinux is on** in the image (`security=selinux selinux=1`; `selinux-policy-targeted`,
  `system-group-*`, `restorecon`/`semanage` in the deny list of the sweep). No denials affected
  provision, capture or the reboot.
- **No `cmp` on the Minimal-VM image** → `in_vm_capture.sh` now falls back to `sha256sum`; the 2
  "restored" lines in this snapshot's `raw/meta/vm-boot-config-changes.txt` are annotated as that
  artifact (the mask made the copies write to a tmpfs, the VM rebooted clean).
- **Tumbleweed roll semantics**: the VM snapshot is `VERSION_ID 20261223` (image `Last-Modified`
  2026-12-24), the container `20261221`; the 4 documented library-name absences are that lag and an
  `update-pin` (re-resolve `download.opensuse.org` → mirror, re-hash, keep `history`) moves the pin.
- **`build_cards.py`/`check_cards.py` need `jsonschema`** — scratch venv as in 2-R53/2-R54/2-R55.
- `retire.sh` untouched: the colima docker images remain, by instruction; the container snapshot
  `opensuse-tumbleweed-arm64-2026-12-23` (and `data/system`, `data/packages` for opensuse) stay in
  `data/` (superset verified).
- Next: `gentoo` (emerge — needs its own image decision), `alpine-3.24` (apk).
