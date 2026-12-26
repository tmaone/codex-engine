# 2-R64 — Full-spectrum system taxonomy: classes, enumerators, counterparts (`R-IMPL-64`)

| Field | Value |
|---|---|
| Item | `R-IMPL-64` → `2-R64` (step 1 of protocol `33`) |
| Protocol | `docs/3-implementation/33-system-surface-exhaustiveness-protocol.md` (commit `fef9f2f`) — §2 provisional 16 classes, §3 modes, §4 exhaustiveness, §5 correspondence, §6 order |
| Feeds | round `2-R65` (the probe: execute this catalogue verbatim in 9 families) |
| Date | 2026-12-26 |
| Status | complete (research round) |
| Evidence grade | strong for class list + enumerator existence (docs corpus `man 5/8` names + web primary docs); medium for the macOS/Linux capability correspondences (all marked draft) |
| Fan-out | web_search_plus (mode=research) × 8 queries, web_extract_plus × 1 (systemd-analyze man page), web fetches of freedesktop/NixOS/Alpine/Gentoo/Apple docs via the research summaries · 1 doc page read in full · 20 local macOS probes |
| Corpus | `data/docs` 72,742 manifest records, 2905 sec-5 pages, 6590 sec-8 pages (measured this round) |
| Outputs | this report + `SYSTEM-catalogue.json` (51 classes), `SYSTEM-enumerators.json` (448 enumerators), `SYSTEM-correspondence.json` (51 pairs), `SYSTEM-corpus-crosscheck.json` |

## 1. Verdict

The full spectrum has **51 classes in 20 topical groups** (protocol 33 §2 listed 16). Mode split by family group: systemd-Linux 30 enumerable / 14 attributable / 5 absent / 1 derived / 1 observable; NixOS 30 / 13 / 5 / 2 / 1; OpenRC 30 / 14 / 5 / 1 / 1; macOS 39 / 5 / 5 / 1 / 1. The `absent` five on Linux are the macOS-only classes (defaults, ioreg-profile, MDM, platform-tools, consent) and on macOS the Linux-only ones (procfs, udev, MAC, declarative drop-ins, cloud-init): each is a checked negative claim, not an omission. **448 enumerators** are catalogued, each with the universe it sizes: 89 need root, 57 are conditional (tool may be absent — the absence is itself a negative claim). Verdict on the provisional table: it was **structurally right and materially incomplete** — it missed the classes that explain *how* `/etc` diverges from the package conffile universe (declarative drop-in mechanisms), the NixOS generation/store universe, configuration profiles/MDM, OS update channels, cloud provisioning, format/dispatch registries, and the derived/observable pair.

**What is uncovered today** — of the 51 classes, the 9 snapshot areas (`system/kernel|devices|network|logging|pam|time|packages|state|etc-extra`) touch 33 partially and **18 not at all**: `storage.attributes`, `identity.privilege`, `policy.mac`, `policy.firewall`, `policy.audit-integrity`, `runtime.limits`, `runtime.sessions`, `registry.declarative`, `registry.subsystems`, `image.generations`, `update.channel`, `cloud.provisioning`, `crypto.trust`, `virt.containers`, `macos.ioreg-profile`, `macos.mdm`, `policy.posture`, `behavior.dynamic`. On the Linux families the largest holes are policy (MAC, firewall, audit), identity depth (sudoers, sshd effective config), boot/initramfs, storage attributes, crypto/trust, generation/store and declarative registries; on macOS the holes are nearly the whole tool surface (defaults values, ioreg/system_profiler, TCC, profiles/MDM, security/power tools), of which only 7 invocations were captured. **The probe's workload is 1908 enumerator-family pairs** (ubuntu 232, debian 232, fedora 227, opensuse 227, arch 223, nixos 231, gentoo 182, alpine 185, macos 169); 89 of the 448 enumerators are root-gated and 57 conditional (a root-gated enumerator applies to several families, hence fewer than pairs).

**Corpus cross-check**: 50 of 51 classes have at least one documented page (man 1/5/7/8) in our corpus; the one with none is `policy.posture` (lynis/oscap never got a page in any family). The split the protocol predicted holds: the enumerable classes are exactly the ones with a *page family* (proc_*(5) 118 pages, systemd.*(5) 14, launchd.plist(5), pf.conf(5)), while macOS's section 8 is a *daemon name list* (858 pages) not an enumerator list — so documentation coverage tracks **attributable** classes, and the enumerable ones are sized by running the enumerator (§7).

## 2. Method and evidence base

This round is research-only: no VM was started (limactl slow, per the brief), no snapshot was modified. Three evidence bases:

1. **Web fan-out** (primary docs first): freedesktop `systemd.unit(5)`, `systemd-analyze(1)` (byte-read this round: full verb list incl. `unit-files`, `dump`, `cat-config`, `security`, `pcrs`, `has-tpm2`), `systemd.directives(7)`; man7 index; NixOS manual/wiki (`nixos-rebuild list-generations`, `nixos-option`, `nix eval`, `nix-store --query --roots`, flake.lock); Alpine/Gentoo OpenRC docs (`rc-update show -v`, `rc-status --all --servicelist`, `/etc/runlevels`); Apple/launchd docs (`launchctl print`/`print-disabled`, domains system/gui/<uid>/user/<uid>, `sfltool dumpbtm` + BTM store, `/private/var/db/com.apple.xpc.launchd/`); Lynis test-category list (40 categories) and its test DB as an *independent taxonomy cross-check*; Nix `nix-store`/`nix store` command reference.
2. **Our documentation corpus** (`data/docs`, 9 families): section-5 page names (formats/config files) and section-8 page names (admin commands) per family, used for (a) coverage per class, (b) key-page presence matrix, (c) proving which classes are *documented at all*. Measured totals: 72,742 manifest records; sec5 2905; sec8 6590. (The brief's 102,223/102,222 figures are not reproduced by the manifests — see §11.)
3. **Local macOS 27.3 (arm64) host probes**, read-only, to size universes the snapshots never captured: `launchctl list` 539 rows; `launchctl print system` 1,584 lines; `defaults domains` 453 domains; `ioreg -l -w0` 32,913 lines; `sysctl -a` 1,795 rows; `dscl . -list /Users` 166 users; `nvram -p` 22 vars; `pkgutil --pkgs` 36 receipts; `fdesetup status` off; `profiles status -type enrollment` DEP no / MDM no; `csrutil status` enabled; `launchctl getenv PATH` empty. Presence sweep of 40 candidate tools: 32 on PATH, `socketfilterfw` only at `/usr/libexec/applicationfirewall/socketfilterfw` (a trap for the probe), `csrstat`/`defaultctl`/`installer_util`/`configd` absent.

**What this round is not**: it does not size the Linux universes (that is the probe's §4.1 census), and it asserts no new claims in the ledger. Ordinary classification language is used throughout; a row marked *unknown* means the correspondence is a research gap, not a negative claim.

### 2.1 Family groups used

| Group | Families | Basis |
|---|---|---|
| `systemd` | ubuntu, debian, fedora, opensuse, **arch** | the brief listed four; arch is a systemd family in our fleet and was added (its deltas: pacman, no update-alternatives, archlinux-java) |
| `nixos` | nixos | systemd underneath, but the declared system (`nix eval` of `nixosConfigurations.<host>.config`) is an *enumerable* universe of its own |
| `openrc` | gentoo, alpine | rc-update/rc-status/rc-service, /etc/runlevels, /etc/init.d, /etc/conf.d |
| `macos` | macos | launchd domains, defaults domains, IOKit/system_profiler, MDM |

### 2.2 Discovery modes (protocol 33 §3), as used here

| Code | Mode | Meaning in this catalogue |
|---|---|---|
| E | enumerable | a command / proc file / API lists the whole universe; the probe can count it |
| A | attributable | the universe exists in documentation (man section 5) but only presence/values can be read per object; absence is a negative claim |
| D | derived | computed from other classes' claims (posture scores, verification verdicts) |
| O | observable | only visible as behaviour (protocol 30); deferred per §4.4 |
| X | absent | checked and not present in that family group — recorded as a negative claim, not omitted |

## 3. Class counts by mode and family group

| Group | E | A | D | O | X | total |
|---|---|---|---|---|---|---|
| systemd | 30 | 14 | 1 | 1 | 5 | 51 |
| nixos | 30 | 13 | 2 | 1 | 5 | 51 |
| openrc | 30 | 14 | 1 | 1 | 5 | 51 |
| macos | 39 | 5 | 1 | 1 | 5 | 51 |
| **per family (9)** | ubuntu 30, debian 30, fedora 30, opensuse 30, arch 30, nixos 30, gentoo 30, alpine 30, macos 39 | | | | | |

Reading: the macOS group is the most enumerable (39/51 classes have a tool that lists the universe) because launchd, defaults, diskutil, pkgutil, fdesetup, tmutil, softwareupdate and `system_profiler -listDataTypes` all expose closed universes. The Linux groups are 30 enumerable / 14 attributable — the attributable half is exactly the config-file classes (policy, boot, registry, packages) where the universe is the man-5 page and the values are the files.

## 4. The definitive class table (51 classes)

Mode letter = systemd/nixos/openrc/macos group. `cap` = what the 9 snapshot areas already hold: `part` partial, `none` nothing. Full per-class universe sources, enumerator ids and residue are in `SYSTEM-catalogue.json`.

| # | Class | Group | S | N | O | M | cap | the probe's residue (short) |
|---|---|---|---|---|---|---|---|---|
| 1 | `init.services` | init & services | E | E | E | E | part | systemd-analyze unit-files (shadowed files), per-type list-units (device/scope/mount), systemd-analyze dump, systemct… |
| 2 | `init.config-layers` | init & services | E | E | E | E | part | full: *.d dirs count, .wants link count, masks, presets, generators, systemd-delta output, systemd-analyze cat-config… |
| 3 | `kernel.knobs` | kernel | E | E | E | E | part | the /proc/sys file universe (full list, count), sysctl -aN name list diffed against captured rows, /etc/sysctl.d + /e… |
| 4 | `kernel.modules` | kernel | E | E | E | E | part | available-module count, parameter names+values, blacklist/options files, builtin lists, kext collection inspect, macO… |
| 5 | `kernel.interfaces` | kernel | E | E | E | X | part | the full /proc file list (not just counts), /proc/<pid> file set, /sys subtree counts, proc(5) documented-name diff; … |
| 6 | `devices.inventory` | devices & hardware | E | E | E | E | part | the whole class on macOS (system_profiler data types, ioreg subsets, DMI equivalent on arm64 = devicetree), plus /sys… |
| 7 | `devices.udev` | devices & hardware | E | E | E | X | part | rule file contents + count, udevadm info -a per node, hwdb, and the openrc delta: alpine has no udevadm (mdev.conf) →… |
| 8 | `devices.firmware` | devices & hardware | A | A | A | E | part | efivars count + names, bios/firmware versions, fwupd device json, nvram full dump + -x, SMC keys |
| 9 | `storage.mounts` | storage & filesystems | E | E | E | E | part | mountinfo full table, fstab, autofs, swap, mount options, apfs mounts on macOS; /etc/synthetic.conf |
| 10 | `storage.block` | storage & filesystems | E | E | E | E | part | blkid, fs features (tune2fs -l / xfs_info / btrfs), LVM/LUKS presence check, mdstat, findmnt -J; macOS diskutil apfs/… |
| 11 | `storage.attributes` | storage & filesystems | A | A | A | E | **none** | entire class: ACL/xattr inventory, immutable flags, snapshot universe, encryption state, backup state |
| 12 | `boot.chain` | boot chain | E | E | E | E | part | initramfs module list, boot entries, ESP file list, dracut/mkinitcpio/mkinitfs config, macOS bless/startup-volume, bo… |
| 13 | `boot.trust` | boot chain | A | A | A | E | part | class in full: SB state, MOK keys, TPM2 presence + PCRs, lockdown, IMA policy, bputil, SIP, signed-system-volume |
| 14 | `identity.accounts` | identity & auth | E | E | E | E | part | macOS: full dscl user/group universe + per-user records; linux: full passwd/group dump (currently fields), uid ranges… |
| 15 | `identity.authn` | identity & auth | E | E | E | E | part | sshd -T effective config, sshd_config.d, host key fingerprints, authorized_keys presence per account, sudoers rules, … |
| 16 | `identity.directory` | identity & auth | A | A | A | E | part | nsswitch sources, sssd/winbind/ldap configs, macOS directory node list + AD bind state (mostly negative in our VMs) |
| 17 | `identity.privilege` | identity & auth | E | E | E | E | **none** | capability list, setuid list, polkit action universe (pkaction), polkit rules, sudoers rules |
| 18 | `policy.mac` | policy & security | A | A | A | X | **none** | getenforce/sestatus, semodule, semanage export, aa-status json, /etc/apparmor.d file count, LSM list; negative claim … |
| 19 | `policy.firewall` | policy & security | E | E | E | E | **none** | full class on all families (no firewall state in the 9 areas), incl. negative claim where no ruleset exists |
| 20 | `policy.consent` | policy & security | X | X | X | E | part | TCC.db (system + per-user; needs root+FDA), spctl --list rules, codesign sweep of /Applications, quarantine xattr inv… |
| 21 | `policy.audit-integrity` | policy & security | A | A | A | A | **none** | audit rules + daemon state per family, integrity verification run output, negative claims where absent |
| 22 | `network.interfaces` | network | E | E | E | E | part | full addr detail (-d: prefix, flags, mtu, vlan/bridge master), bridges/VLANs, wifi; macOS: ifconfig -a, networksetup … |
| 23 | `network.addressing` | network | E | E | E | E | part | all route tables (not just main), policy rules, per-interface DNS, DNSSEC, macOS scutil --dns/--proxy + ipconfig getp… |
| 24 | `network.listeners` | network | E | E | E | E | part | unix sockets, per-process socket ownership, established connections, macOS lsof + netstat -anv |
| 25 | `network.config-sources` | network | A | A | A | A | part | file contents for every source present, macOS per-service settings + VPN configs (negative expected) |
| 26 | `runtime.processes` | runtime state | E | E | E | E | part | full ps -eo table, thread count, load/uptime/PSI, full memory breakdown, macOS ps + vm_stat |
| 27 | `runtime.limits` | runtime state | E | E | E | E | **none** | whole class: limits, cgroup tree, namespaces, seccomp, cap sets, macOS limits |
| 28 | `runtime.sessions` | runtime state | E | E | E | E | **none** | loginctl users/sessions/seats, utmp/wtmp, macOS lsappinfo + gui domain, graphical session presence (negative on headl… |
| 29 | `scheduling.jobs` | scheduling | E | E | E | E | part | all per-user crontabs, at queue, anacron, periodic dirs, launchd calendar jobs count, BTM items |
| 30 | `logging.config` | logging & diagnostics | E | E | E | E | part | journald.conf.d, rsyslog.d contents, logrotate policy, /var/log recursive, macOS log config/stats + newsyslog + singl… |
| 31 | `diagnostics.capture` | logging & diagnostics | A | A | A | E | part | crash/coredump dirs, sos/apport presence, sysdiagnose bundle, spindump, DiagnosticReports, log volume |
| 32 | `locale.time-input` | time, locale, input & environment | E | E | E | E | part | timesync status, NTP client config, locale.gen, vconsole, macOS systemsetup/defaults/HIToolbox, negative claims |
| 33 | `env.defaults` | time, locale, input & environment | E | E | E | E | part | systemctl show-environment + environment.d, skel contents, shells, macOS launchctl export/getenv, path_helper files, … |
| 34 | `registry.format` | format registries & declarative mechanisms | E | E | E | E | part | alternatives selections per family (incl. absent → negative), binfmt handlers, ld.so cache, terminfo count, macOS end… |
| 35 | `registry.declarative` | format registries & declarative mechanisms | E | E | E | X | **none** | counts + contents of /etc/tmpfiles.d, sysusers.d, sysctl.d, modules-load.d, binfmt.d, presets, sysext.conf; the per-f… |
| 36 | `registry.subsystems` | format registries & declarative mechanisms | A | A | A | A | **none** | per-family presence check (negative claim) + config dump where present; macOS CUPS as the one live subsystem |
| 37 | `packages.installed` | packages, images & updates | E | E | E | E | part | per-family package dump, conffile universe, verification, macOS receipts + applications; the conffile universe is the… |
| 38 | `packages.sources` | packages, images & updates | E | E | E | E | part | all families' repo config + keys + pins; macOS: softwareupdate catalog settings + Homebrew taps (negative if absent) |
| 39 | `image.generations` | packages, images & updates | A | D | A | A | **none** | NixOS: generations, GC roots, dead paths, closure size, store path count, profiles; macOS: local snapshots; linux oth… |
| 40 | `update.channel` | packages, images & updates | A | A | A | E | **none** | macOS softwareupdate history + policy domains; linux channel configs and negative claims |
| 41 | `cloud.provisioning` | cloud provisioning | A | A | A | X | **none** | cloud-init status + instance metadata + /var/lib/cloud (ubuntu has cloud-init.service), unit list; negative elsewhere |
| 42 | `crypto.trust` | crypto & trust | E | E | E | E | **none** | CA anchor count, keyrings, ssh host key fingerprints, TPM presence, macOS keychains + trust settings + signing identi… |
| 43 | `virt.containers` | containers & virtualisation | A | A | A | A | **none** | presence/absence per family + runtime state when present; lsns universe |
| 44 | `virt.machines` | containers & virtualisation | E | E | E | E | part | platform identity per family, guest flags, firmware/BIOS version, hypervisor markers |
| 45 | `power.policy` | power | A | A | A | E | part | pmset all modes (macOS), linux power supply/thermal/suspend states, tuned/ppd/tlp presence, cpufreq |
| 46 | `macos.defaults` | macOS surface | X | X | X | E | part | per-domain export for all 453 domains (values), global domain, /Library/Managed Preferences, ByHost domains, SystemCo… |
| 47 | `macos.ioreg-profile` | macOS surface | X | X | X | E | **none** | the entire class: system_profiler all data types in -json, ioreg subtrees (-p IODeviceTree, -c IOPlatformExpertDevice… |
| 48 | `macos.mdm` | macOS surface | X | X | X | E | **none** | profiles list + show payloads, Managed Preferences contents, /var/db/ConfigurationProfiles tree, ManagedClient state |
| 49 | `macos.platform-tools` | macOS surface | X | X | X | E | part | the remaining ~30 tool invocations (see enumerators) — cheap, closed, and mostly unprivileged |
| 50 | `policy.posture` | derived & observable | D | D | D | D | **none** | the derived layer: one score per unit, one hardening index per family, explicit 'control absent' rows |
| 51 | `behavior.dynamic` | derived & observable | O | O | O | O | **none** | DEFERRED per protocol 33 §4.4: listed with mode=observable, not part of the static census; needs a decision on which … |

### 4.1 Classes the provisional table did not have

`init.config-layers`, `kernel.interfaces` (split out of §2's kernel row), `devices.firmware`, `storage.attributes`, `boot.trust`, `identity.privilege`, `policy.consent`, `policy.audit-integrity`, `network.listeners`, `network.config-sources`, `runtime.limits`, `runtime.sessions`, `registry.declarative`, `registry.subsystems`, `image.generations`, `update.channel`, `cloud.provisioning`, `crypto.trust`, `macos.defaults`, `macos.ioreg-profile`, `macos.mdm`, `macos.platform-tools`, `policy.posture`, `behavior.dynamic` — 24 additions, against 27 kept (some renamed/folded: §2's 'macOS surface' row became four classes plus the platform-tools batch; 'format registries & alternatives' became `registry.format` + `registry.declarative` + `registry.subsystems`).

Two of them are structural, not additive: `registry.declarative` (tmpfiles/sysusers/sysctl/modules-load/binfmt/presets/sysext create files at boot, so `/etc` legitimately grows beyond the package conffile universe — the protocol's §4.1 diff would otherwise report false residue) and `image.generations` (on NixOS the generation + `/nix/store` + GC roots *are* the system-state model; the other families answer with a negative claim or a snapshot list).

## 5. Universe sources per class (the §4.1 census basis)

| Class | systemd (and NixOS delta) | openrc | macos |
|---|---|---|---|
| `init.services` | systemctl list-unit-files rows vs systemd-analyze unit-files rows; list-units --all per type | ls /etc/init.d vs rc-update show -v vs rc-status --all --servicelist | launchctl print system services count; launchctl list; per-domain print gui/<uid>, user/<uid>; plis… |
| `init.config-layers` | precedence dirs from systemd-analyze unit-paths × files found in each; systemd-delta rows | ls /etc/runlevels/*/ (symlink layers) + /etc/conf.d + rc-depend graph | launchctl print-disabled system/gui/<uid> vs /private/var/db/com.apple.xpc.launchd/disabled*.plist;… |
| `kernel.knobs` | sysctl -a rows (~1400 on ubuntu) vs find /proc/sys -type f (writable files, incl. ones sysctl hides) | same as linux: sysctl -a vs /proc/sys (OpenRC adds /etc/sysctl.conf / /etc/conf… | sysctl -a rows (1795 on host) vs sysctl -aN names; no /proc/sys equivalent |
| `kernel.modules` | lsmod rows vs find /lib/modules/$(uname -r) -name '*.ko*' rows; /sys/module/*/parameters/* | same linux universe (OpenRC: /etc/conf.d/modules, /etc/modules) | kmutil showloaded rows vs kmutil list-collections / inspect of each collection |
| `kernel.interfaces` | find /proc -maxdepth 1 -type f vs the proc_*(5) page names in the docs corpus; find /sys -maxdepth … | same (OpenRC has no extra /proc namespace) | n/a: macOS exposes no procfs; counterpart is sysctl + ioreg + system_profiler |
| `devices.inventory` | lsblk/lspci/lsusb rows, udevadm info --export-db rows, /sys/class/* listing, /sys/bus/pci/usb/platf… | same as linux | system_profiler -listDataTypes count vs sections captured; ioreg -l -w0 line count (32913); ioreg -… |
| `devices.udev` | ls /etc/udev/rules.d + /usr/lib/udev/rules.d + /run/udev/rules.d; udevadm info --export-db rows | same; Alpine/Gentoo use eudev or udev (check udevadm present: gentoo yes, alpin… | n/a: devfs is managed by devd + IORegistry; there is no udev rule language (counterpart: launchd de… |
| `devices.firmware` | /sys/class/dmi/id/bios_version + /sys/firmware/efi/efivars list count; fwupdtool get-devices if ins… | same | nvram -p (22 vars), system_profiler SPHardwareDataType (firmware version), ioreg AppleSMC/AppleVirt… |
| `storage.mounts` | findmnt rows == /proc/self/mountinfo rows; /etc/fstab entries; swapon --show | same; OpenRC: /etc/fstab + localmount/swap services | mount rows vs diskutil info -all volumes; /etc/fstab (often comments only), /etc/auto_master |
| `storage.block` | lsblk/lsblk -O rows; /proc/partitions; blkid; pvs/vgs/lvs if present; dmsetup; /proc/mdstat; df -hT… | same | diskutil list rows (disks, partitions, APFS containers/volumes); diskutil apfs list; df -h |
| `storage.attributes` | getfattr/getfacl/lsattr over /etc,/var (tool-dependent), tune2fs feature flags; encryption: cryptta… | same | xattr -l, ls -ldeO, tmutil listlocalsnapshots/listbackups/destinationinfo/status, fdesetup status/l… |
| `boot.chain` | /boot listing + /proc/cmdline + grub cfg; bootctl list; lsinitramfs / dracut --list-modules | same; OpenRC: /boot/extlinux or grub (gentoo) / no initramfs on alpine (mkinitf… | bless --info, /System/Volumes layout, startup disk (nvram boot-device precursor), no kernel cmdline… |
| `boot.trust` | bootctl status SecureBoot/TPM2 lines; mokutil --sb-state; /sys/kernel/security/lsm+lockdown; system… | same | bputil -d/-l (local policy), csrutil status, csrutil authenticated-root status, nvram csr-active-co… |
| `identity.accounts` | getent passwd/group rows vs /etc/passwd lines; /etc/login.defs, /etc/shells | same + /etc/conf.d/hostname etc | dscl . -list /Users (166) and /Groups; dscl read per user; dscl . -list /Users AuthenticationAuthor… |
| `identity.authn` | ls /etc/pam.d + /usr/lib/*/security; sshd -T option count; sudoers parse; /etc/krb5.conf presence | same | ls /etc/pam.d, /usr/sbin/sshd -T, security authorizationdb read, sudoers, /etc/ssh |
| `identity.directory` | /etc/nsswitch.conf + getent behaviour; /etc/sssd/sssd.conf, /etc/krb5.conf presence (nameable unive… | same | dsconfigad -show; dscl /Active Directory -list; opendirectoryd config, /var/db/dslocal/nodes |
| `identity.privilege` | getcap -r + find -perm -4000 rows; pkaction count vs /usr/share/polkit-1/actions files | same | ls -l /usr/sbin for setuid, security authorizationdb read, launchd job UserName/root privileges |
| `policy.mac` | getenforce + semodule -lfull vs /etc/selinux config; aa-status profiles vs /etc/apparmor.d files; /… | same | absent: macOS has no SELinux/AppArmor (the counterpart is MAC via sandbox profiles + TCC, policy.co… |
| `policy.firewall` | nft list ruleset rows vs /etc/nftables.conf; iptables-save; ufw status / firewall-cmd --list-all | same | pfctl -s rules/info/tables, socketfilterfw --getglobalstate/--listapps, /etc/pf.conf |
| `policy.consent` | n/a: Linux has no OS-level per-app consent DB; the nearest cousin is AppArmor/SELinux (policy.mac) … | n/a | sqlite3 TCC.db rows; spctl --status/--list; systemextensionsctl list; XProtect bundle version; ls -… |
| `policy.audit-integrity` | auditctl -l + /etc/audit/rules.d files; dpkg -V / rpm -Va / pacman -Qkk / apk audit; /etc/aide pres… | same (alpine: no auditd → negative; gentoo audit optional) | /etc/security/audit_control, audit_class, audit_user; praudit; OpenBSM off by default |
| `network.interfaces` | ip -j link/addr rows vs kernel device list (/sys/class/net count) | same + /etc/network/interfaces or /etc/conf.d/net | ifconfig -a rows vs networksetup -listallhardwareports / SystemConfiguration NetworkInterfaces.plis… |
| `network.addressing` | ip -j route table all rows; ip rule count; ip neigh rows; resolvectl status per link; /etc/hosts li… | same (resolve.conf static) | netstat -rn rows; ndp -an; scutil --dns (per-domain resolvers); scutil --proxy; /etc/hosts |
| `network.listeners` | ss -tulpnH rows == /proc/net/tcp+udp listening entries (unix sockets too: ss -xl) | same | lsof -nP -iTCP -sTCP:LISTEN rows; netstat -an rows |
| `network.config-sources` | ls/cat of each source dir (universe = directories + files present); one of them is authoritative pe… | same | networksetup -getinfo per service, scutil --nc list, SystemConfiguration preferences.plist |
| `runtime.processes` | ps -eo rows == /proc/[0-9]* count; /proc/loadavg, /proc/uptime, /proc/pressure/* | same | ps -Ao rows; uptime; vm_stat; sysctl vm.swapusage |
| `runtime.limits` | cat /proc/self/limits; /sys/fs/cgroup tree; lsns rows; /proc/<pid>/status Seccomp/Cap lines | same | ulimit -a, launchctl limit, launchctl print per job (limits/priority), sandbox profiles are not enu… |
| `runtime.sessions` | loginctl list-users/sessions rows; who -a; seat count | same (OpenRC: no logind; utmp + who only — the delta) | who -a; last; lsappinfo list (GUI session); launchctl print gui/<uid>; whoami |
| `scheduling.jobs` | crontab -l per user + /etc/crontab + /etc/cron.d/* + timer list rows + atq rows | same + /etc/periodic crontab location (cronie) or dcron (alpine: /etc/crontabs) | crontab -l, /etc/crontab, /usr/lib/cron/tabs, /etc/periodic/*, launchd schedules (StartInterval/Sta… |
| `logging.config` | systemd-analyze cat-config systemd/journald.conf; ls -1R /var/log; logrotate -d; rsyslogd -N1 | same (alpine: busybox syslogd; no journald) | log config --status, log stats, ls /var/log, /var/db/diagnostics size, newsyslog -n, asl.conf |
| `diagnostics.capture` | list /var/crash, /var/lib/systemd/coredump, systemd-coredump config; systemd-analyze time/blame | same | ls -1 /Library/Logs/DiagnosticReports, sysdiagnose -f, spindump, log show volume |
| `locale.time-input` | timedatectl show + timesync-status; locale -a count; localectl list-locales/list-keymaps counts; /e… | same minus timedatectl/localectl (OpenRC: /etc/timezone, /etc/localtime, /etc/c… | systemsetup -gettimezone/-getusingnetworktime/-getnetworktimeserver, /etc/localtime, defaults -g Ap… |
| `env.defaults` | files in /etc/environment, /etc/profile.d/*, /etc/skel/*, /etc/shells, /etc/environment.d/*; system… | same (/etc/profile.env on alpine, /etc/env.d on gentoo — the OpenRC delta) | launchctl getenv/export, /etc/paths + /etc/paths.d, /etc/profile, defaults read com.apple.Terminal |
| `registry.format` | update-alternatives --get-selections rows vs /etc/alternatives links; binfmt_misc dir; ldconfig -p … | same (OpenRC: gentoo has no update-alternatives either; eselect instead) | mach endpoints in launchctl print system; /usr/share/misc tables; services/protocols; launchd keeps… |
| `registry.declarative` | ls/cat of each *.d directory (universe = directory listing at each precedence level); systemd-tmpfi… | same minus systemd parts (OpenRC has no tmpfiles/sysusers → negative; alpine us… | n/a: macOS has no declarative drop-in mechanism of this kind (login hooks / launchd only) |
| `registry.subsystems` | presence of the daemon binary/unit is the enumerable proxy; the config file set comes from the man … | same | lpstat -t / lpinfo -v (CUPS present on macOS), postfix/qmail absent by default |
| `packages.installed` | dpkg -W rows / rpm -qa rows / pacman -Q rows / apk info rows / nix path-info; conffile universe = d… | same (apk info alpine; emerge -p world / qlist gentoo) | pkgutil --pkgs rows (36 on host), pkgutil --files per receipt; /Applications list; system_profiler … |
| `packages.sources` | sources.list/apt.conf.d, dnf.conf+repos, zypp repos, pacman.d/mirrorlist, apk repositories, portage… | portage repos.conf + profile (gentoo), /etc/apk/repositories (alpine) | brew tap/recipes, /etc/installer-receipts? (no repo system: App Store + Homebrew are the sources) |
| `image.generations` | ostree admin status / transactional-update status if present; else negative (systemd families here … | negative (gentoo/alpine are not transactional) unless snapper is installed | tmutil listlocalsnapshots (APFS snapshots), bless --info, no OS generations (counterpart is the sea… |
| `update.channel` | /etc/update-manager/release-upgrades (ubuntu), dnf/zypper upgrade policy, pacman.conf; negative whe… | apk repositories + /etc/periodic daily (alpine), portage world/profile (gentoo) | softwareupdate --history (rows), softwareupdate --list, defaults com.apple.SoftwareUpdate, /Library… |
| `cloud.provisioning` | cloud-init status rows + /var/lib/cloud tree (enumerable where cloud-init present); absence is the … | negative (alpine/gentoo images are not cloud-init) | n/a: provisioning is MDM/DEP → macos.mdm |
| `crypto.trust` | trust list ca-anchors / ls /etc/ssl/certs count vs /etc/ca-certificates.conf; keyrings; ssh-keygen … | same | security list-keychains/ump-trust-settings/find-certificate count/find-identity; ls /Library/Keycha… |
| `virt.containers` | docker info/ps rows if installed; lsns rows always; /var/lib/docker/containers presence; otherwise … | same | negative expected (Docker.app/OrbStack absent); launchd job presence is the proxy |
| `virt.machines` | systemd-detect-virt; dmi product_name/sys_vendor/bios_version; /sys/firmware/devicetree + cpuinfo M… | same | sysctl kern.hv_vmm_present; system_profiler SPHardwareDataType Model Identifier; launchctl virtuali… |
| `power.policy` | pmset → linux: /sys/power/state, power_supply, thermal, tuned-adm/powerprofilesctl, cpupower (tools… | same (openrc: acpid/thermald services) | pmset -g / -g custom / -g assertions / -g batt / -g sched / -g therm / -g log (all rows) |
| `macos.defaults` | n/a: no equivalent on Linux (gsettings/dconf is per-desktop and app-specific; freeDesktop has no sy… | n/a | defaults domains rows (453) → defaults export per domain; ls Preferences dirs (file count); default… |
| `macos.ioreg-profile` | n/a (Linux counterpart = sysfs/lspci/lsusb/dmi in devices.inventory) | n/a | system_profiler -listDataTypes count vs sections captured; ioreg -l -w0 (32913 lines) or -a plist |
| `macos.mdm` | n/a (Linux counterpart is cloud.provisioning/cloud-init, which is not the same model) | n/a | profiles status -type enrollment (3 rows), profiles list/show (-P), ls /Library/Managed Preferences… |
| `macos.platform-tools` | n/a (each tool's counterpart is a different class: policy.*, boot.*, storage.*, identity.*) | n/a | one-shot invocations of the ~15 platform tools; each has a small closed output |
| `policy.posture` | computed from kernel.knobs + policy.* + identity.* claims (no enumerator of its own; inputs are enu… | same | computed from policy.consent + boot.trust + macos.platform-tools claims |
| `behavior.dynamic` | no static enumerator; samples over an observation window (strace -f, bpfcc, dtrace, fs_usage, eslog… | same | fs_usage, dtrace (SIP-restricted), eslogger, log stream, spindump |

The NixOS column is in `SYSTEM-catalogue.json` (`universe.nixos`) — it equals the systemd column plus the *declared* source (`nix eval` of `nixosConfigurations.<host>.config`, `nixos-option`, the generation's unit directory); where it differs materially the class notes say so (`init.services`, `kernel.knobs`, `registry.declarative`, `image.generations`).

## 6. Enumerator catalogue (448 entries)

| Family | enumerators applicable | of which root |
|---|---|---|
| ubuntu | 232 | 39 |
| debian | 232 | 39 |
| fedora | 227 | 39 |
| opensuse | 227 | 39 |
| arch | 223 | 38 |
| nixos | 231 | 38 |
| gentoo | 182 | 36 |
| alpine | 185 | 37 |
| macos | 169 | 45 |

448 entries: 89 root-gated, 57 conditional (tool may be absent → the run records a negative claim). Each entry in `SYSTEM-enumerators.json` carries `cmd` (exact, with flags), `package`, `man`, `sizes` (the universe it sizes), `families`, `root`, `notes` (measured sizes and traps), `primary_class`, `classes`. A few of the load-bearing ones:

| Enumerator | Class | Sizes | Notes |
|---|---|---|---|
| `systemctl list-unit-files --no-pager --no-legend` | `init.services` | unit-file universe (rows); state per unit: enabled/disabled/s… | the canonical unit-file census. Captured in all 8 VM snapshots (enum/systemct… |
| `systemctl list-units --all --no-pager --no-legend` | `init.services` | runtime unit objects loaded in memory (incl. inactive/failed) | captured |
| `systemd-analyze cat-config <name>` | `init.config-layers` | merged content of every config file of a name incl. drop-ins,… | works for any /etc-style name (systemd/journald.conf, sysctl.conf, tmpfiles.d… |
| `systemd-delta --no-pager` | `init.config-layers` | overridden / extended / masked / redirected config files | present in all 8 VM snapshots per meta/tools.txt (systemd-delta=present) |
| `sysctl -a` | `kernel.knobs` | runtime knob set (~1795 rows on macOS 27.3 host; ~1400 on ubu… | captured in all snapshots (knobs/sysctl-a.txt) |
| `sysctl -aN; sysctl --names -a` | `kernel.knobs` | names-only knob universe (clean set for census diff) |  |
| `lsmod` | `kernel.modules` | loaded modules (name, size, refcount, users) | captured |
| `cat /proc/modules` | `kernel.modules` | same as lsmod, raw |  |
| `find /proc -maxdepth 1 -type f / sort; find /proc/self -maxdepth 1 / sort` | `kernel.interfaces` | /proc interface-file universe (the man 5 page family proc_*(5… | proc(5) has ~190 documented files; enumerate from the filesystem and diff aga… |
| `find /sys/class /sys/bus /sys/devices -maxdepth 2 -type d / sort` | `kernel.interfaces` | sysfs class/bus tree | captured as counts only (system/devices/sys-class-counts.tsv) |
| `lsblk -o NAME,KNAME,MAJ:MIN,FSTYPE,SIZE,TYPE,MOUNTPOINTS,RO,TYPE,MODEL,SERIAL,ROTA,TRAN` | `devices.inventory` | block device tree | captured |
| `ls -l /dev/; find /dev -maxdepth 2 -type c -o -type b / wc -l` | `devices.inventory` | device node universe + major/minor map | captured as listing only |
| `ls -1 /etc/udev/rules.d /usr/lib/udev/rules.d /run/udev/rules.d` | `devices.udev` | udev rule file universe | captured as dirs.tsv; rules not copied? (etc-extra covers /etc) |
| `ls -1 /usr/lib/udev/hwdb.d /etc/udev/hwdb.d; udevadm hwdb --dump` | `devices.udev` | hardware database entries |  |
| `kmutil list-collections` | `devices.firmware` | boot kext collections |  |
| `fwupdtool get-devices --json 2>/dev/null; fwupdmgr get-devices` | `devices.firmware` | firmware device inventory + versions | conditional: absent in the snapshots; firmware version also in /sys/class/dmi… |
| `findmnt --real --raw --output TARGET,SOURCE,FSTYPE,OPTIONS,LABEL,UUID` | `storage.mounts` | mount table (machine form) | equivalent to cat /proc/self/mountinfo |
| `cat /proc/self/mountinfo /proc/mounts; cat /etc/fstab; ls -1 /etc/auto.* /etc/autofs.*` | `storage.mounts` | declared vs active mounts, autofs maps | fstab captured via /etc tree; mountinfo not in the 9 areas |
| `blkid -o full` | `storage.block` | UUID/TYPE/PARTUUID of each block device | root for some probing modes; cached in /run/blkid |
| `pvs -o +pv_pe_count; vgs; lvs -a -o +devices` | `storage.block` | LVM PV/VG/LV universe | conditional: lvm2 absent in the VMs; check `command -v pvs` first |
| `getfacl -R -p /etc /var/lib 2>/dev/null; getfattr -R -d -m - /etc 2>/dev/null` | `storage.attributes` | POSIX ACLs + extended attributes inventory | conditional: acl/attr tools; xattrs of /etc also visible in the etc tar with … |
| `lsattr -R /etc 2>/dev/null / grep -v -- '^-*e-* '` | `storage.attributes` | immutable/append-only file flags (exists on ext* only) |  |
| `cat /proc/cmdline; cat /etc/kernel/cmdline; cat /proc/device-tree/chosen/bootargs` | `boot.chain` | kernel cmdline (live + configured) | captured |
| `cat /proc/cmdline; sed -n '1,80p' /etc/default/grub; ls -1 /boot/grub /boot/grub2 /boot…` | `boot.chain` | live + configured kernel cmdline, boot entries | captured as boot-listing.txt |
| `mokutil --sb-state; mokutil --list-enrolled; mokutil --list-new` | `boot.trust` | secure boot state + MOK keys | conditional: mokutil absent in the VMs (arm64 VMs run without SB); bootctl st… |
| `sbctl status` | `boot.trust` | secure-boot key state | conditional |
| `getent passwd; getent group; getent shadow / cut -d: -f1,2 / sed 's/:.*:/:<hash>/'` | `identity.accounts` | account universe from NSS (passwd/shadow/group/gshadow) | shadow needs root |
| `cat /etc/passwd /etc/group /etc/gshadow /etc/shadow (names + hash algorithm prefix only)` | `identity.accounts` | on-disk account DB | hash-only per protocol 28; captured partially (getent-passwd.txt, group-field… |
| `ls -1 /etc/pam.d; cat /etc/pam.conf; ls -1 /usr/lib/*/security /lib/*/security` | `identity.authn` | PAM service files + module universe | captured (pam.d-listing, pam-modules) |
| `visudo -c; cat /etc/sudoers /etc/sudoers.d/*` | `identity.authn` | sudo rule universe | visudo -c validates; /etc tree has the files (root-only mode) |
| `cat /etc/nsswitch.conf; getent hosts localhost` | `identity.directory` | NSS source order (files, systemd, sss, ldap, winbind) | captured |
| `dsconfigad -show; dscl /Active\ Directory -list /Users 2>/dev/null / head` | `identity.directory` | AD binding state | only if bound; absent = negative claim |
| `getcap -r / 2>/dev/null; find / -xdev -perm -4000 -type f 2>/dev/null` | `identity.privilege` | file capabilities + setuid/setgid inventory | root for full coverage; -r / is slow (bounded to /usr,/bin,/sbin) |
| `polkitctl --version 2>/dev/null; ls -1 /usr/share/polkit-1/actions /etc/polkit-1/rules.…` | `identity.privilege` | polkit action universe (ids) + JS rules | action files are the declarative universe; rules are admin policy |
| `cat /sys/kernel/security/lsm; cat /sys/kernel/security/lockdown` | `policy.mac` | active LSM list + lockdown mode | lockdown readable as root only |
| `getenforce; sestatus -v` | `policy.mac` | SELinux mode + policy store version | conditional: Fedora/openSUSE (selinux); absent on Debian/Ubuntu/Arch default |
| `nft list ruleset; nft -j list ruleset` | `policy.firewall` | nftables tables/chains/rules (json form for parsing) | root; conditional: nft may be absent (iptables-legacy systems) |
| `iptables-save -c; ip6tables-save -c; iptables -L -n -v` | `policy.firewall` | legacy iptables rules with counters | root; on nft-based distros these are nft shims (check `iptables --version`) |
| `csrutil status; csrutil authenticated-root status` | `policy.consent` | SIP status; signed-system-volume status | captured (SIP enabled on host) |
| `spctl --list; spctl --list-rule` | `policy.consent` | Gatekeeper rule set (assessments, anchor, disabled rules) | root for full list |
| `ls -1 /etc/audit/rules.d /etc/audit/auditd.conf` | `policy.audit-integrity` | audit rule files + daemon config | captured in etc tree if present |
| `fmtutil-sys --version 2>/dev/null; debsums -l 2>/dev/null / head; dpkg -V` | `policy.audit-integrity` | package verification exceptions (modified conffiles) | dpkg -V needs no root but reads dpkg db; output is the exception list |
| `ip -j -d link show; ip -j -d addr show` | `network.interfaces` | link + address inventory (json: mtu, flags, qdisc, vlan/bridg… | ip-brief forms captured |
| `bridge link show; bridge vlan show` | `network.interfaces` | bridge ports + VLAN filtering |  |
| `ip -j route show table all; ip -j -6 route show table all; ip rule show` | `network.addressing` | routing tables (all tables) + policy rules | captured ip-route plus ip-neigh |
| `ip -j neigh show; ip -j netns list; lsns -t net` | `network.addressing` | neighbour cache + netns | captured |
| `ss -tulpnH; ss -s; cat /proc/net/tcp /proc/net/udp` | `network.listeners` | listening sockets with owning process; socket summary | captured as ss-listen.txt |
| `lsof -nP -i -sTCP:LISTEN; lsof +D /var/lib 2>/dev/null / head` | `network.listeners` | open files/sockets per process | full -nP scan is slow; bounded to sockets + selected dirs; lsof absent on alp… |
| `networksetup -listallnetworkservices; networksetup -listallhardwareports; networksetup …` | `network.config-sources` | network service universe (each service = a named interface po… |  |
| `scutil --nc list; ls -1 /Library/Preferences/SystemConfiguration/` | `network.config-sources` | VPN configurations + SystemConfiguration plist universe |  |
| `ps -eo pid,ppid,user,uid,group,stat,lstart,etimes,pcpu,pmem,rss,args --sort=-rss` | `runtime.processes` | process table snapshot (one row per process/thread) | captured as init-ps.txt (subset: root tree) |
| `ps -eLf / wc -l; cat /proc/loadavg; cat /proc/uptime; cat /proc/pressure/*` | `runtime.processes` | threads, load, uptime, PSI pressure | captured partially |
| `cat /etc/security/*.conf; cat /etc/security/limits.conf /etc/security/limits.d/*` | `runtime.limits` | PAM module config + limits | limits.conf captured in etc tree; faillock/pwquality configs part of /etc |
| `cat /proc/self/limits; cat /etc/security/limits.conf /etc/security/limits.d/*; ulimit -a` | `runtime.limits` | ulimits (per-process + defaults) |  |
| `systemctl status --no-pager; systemd-cat --version; loginctl list-sessions` | `runtime.sessions` | session/seat/unit inventory |  |
| `loginctl list-users; loginctl show-user <u>; loginctl seat-status` | `runtime.sessions` | logged-in users, sessions, seats |  |
| `sfltool dumpbtm` | `scheduling.jobs` | Background Task Management store: login items + launch agents… | macOS 13+; needs root (Full Disk Access); complements launchd plists |
| `crontab -l -u root; ls -1 /var/spool/cron/crontabs /var/spool/cron/tabs 2>/dev/null` | `scheduling.jobs` | per-user crontabs (root + all users) | system crontabs at /etc/crontab; /var/spool needs root |
| `log config --status; log show --last 1m --style json / head -1; log stats` | `logging.config` | unified-log configuration + volume stats | log config --status needs root for mode; stats ok |
| `journalctl --disk-usage; journalctl --header / head -30` | `logging.config` | journal disk usage + per-file header (boot ids, ranges) | captured (journal-disk-usage, journal-header) |
| `cat /etc/systemd/coredump.conf; systemd-coredump --version; coredumpctl list --no-pager` | `diagnostics.capture` | core dump policy + stored dumps | coredumpctl list empty = negative |
| `sos report --batch --verify 2>/dev/null; ls -1 /var/crash /var/spool/abrt` | `diagnostics.capture` | vendor diagnostic bundle tool + crash dump dirs | conditional: sos on fedora/opensuse, apport on ubuntu; /var/crash presence is… |
| `timedatectl --json=pretty; timedatectl show; timedatectl timesync-status; timedatectl l…` | `locale.time-input` | timezone, NTP sync state, server, timezone universe | captured (timedatectl-show) |
| `localectl --json=pretty; localectl list-locales / wc -l; localectl list-keymaps / wc -l` | `locale.time-input` | locale + keymap + X11 keymap config | captured (localectl-status) |
| `systemctl show-environment` | `env.defaults` | manager environment block (system and --user) | captured in system/state |
| `launchctl export` | `env.defaults` | domain environment + overrides dump (also launchctl getenv <V… | getenv returned empty PATH on the host (no manager env set) |
| `nixos-option -r systemd.services` | `registry.format` | declared service definitions (attr names) in the evaluated co… | nixos-option absent in 26.11? check; nix eval fallback below |
| `nix eval --json .#nixosConfigurations.<host>.config.systemd.services --apply builtins.a…` | `registry.format` | same universe via flake; also .config.systemd.sockets/timers/… | needs the flake path; use /etc/nixos if no flake |
| `systemctl show --all -p Id,Names,LoadState,ActiveState,SubState,UnitFileState,UnitFileP…` | `registry.declarative` | one record per unit; property set is the schema | loop over list-unit-files; show with no -p dumps the whole property set (~150… |
| `cat /etc/modprobe.d/*.conf /lib/modprobe.d/*.conf /etc/modules-load.d/*.conf /etc/modul…` | `registry.declarative` | module blacklist/options + auto-load list | in /etc tree |
| `lpstat -t; lpstat -v; ls -1 /etc/cups /etc/cups/ppd` | `registry.subsystems` | printers, queues, classes, devices | cups may be absent in server images (negative) |
| `cupsd -t 2>&1 / head; cat /etc/cups/cupsd.conf` | `registry.subsystems` | cupsd config |  |
| `spctl --status; spctl --assess --type execute -vv /Applications/Safari.app` | `packages.installed` | Gatekeeper assessment enabled state + per-binary assessment | captured (spctl-status.txt) |
| `dpkg-query -W -f='${Package}\t${Version}\t${Status}\t${Architecture}\n'` | `packages.installed` | installed package universe (~1400 rows on ubuntu 26.04 VM) | captured (dpkg-packages.tsv) |
| `cat /etc/nix/nix.conf; nix show-config / wc -l` | `packages.sources` | nix client config (substituters, experimental features, trust… |  |
| `dnf repolist --all; dnf repoquery --count <pkg>` | `packages.sources` | repo universe |  |
| `ls -l /nix/var/nix/profiles/system-<n>-link/etc/systemd/system/` | `image.generations` | the generated unit directory of a generation (immutable) | read-only view; same units systemctl sees |
| `tmutil listlocalsnapshots /; tmutil destinationinfo; tmutil listbackups; tmutil status` | `image.generations` | APFS local snapshots, Time Machine destinations/backups/status | destinationinfo and listbackups need root or FDA for some fields |
| `cat /etc/update-manager/release-upgrades; cat /etc/os-release; do-release-upgrade -c 2>…` | `update.channel` | release upgrade channel (Prompt=lts/normal) + OS identity | ubuntu |
| `dnf check-update --cacheonly -q / head; cat /etc/dnf/dnf.conf; ls -1 /etc/dnf` | `update.channel` | update channel + repo config | fedora; dnf5 in 45 |
| `cloud-init status --long --format json; cloud-init analyze show; ls -1 /var/lib/cloud` | `cloud.provisioning` | provisioning state, datasource, modules run, instance-id | present on ubuntu images (cloud-init.service in the snapshot); absent elsewhe… |
| `cat /run/cloud-init/instance-data.json / head -c 2000` | `cloud.provisioning` | instance metadata (datasource, instance-id, region, availabil… | contains tokens in some clouds → redact |
| `ls -1 /etc/ssh; ssh-keygen -lf /etc/ssh/ssh_host_*_key.pub` | `crypto.trust` | sshd config, host keys (fingerprints), authorized_keys policy | host key fingerprints need no secrets |
| `cat /etc/default/cacerts; update-ca-certificates --version 2>/dev/null` | `crypto.trust` | CA trust store config |  |
| `systemd-detect-virt --list; systemd-detect-virt` | `virt.containers` | virtualisation/container type (the answer for the host as a g… |  |
| `machinectl list; systemd-nspawn --version; ls -1 /var/lib/machines` | `virt.containers` | systemd-nspawn containers | empty → negative |
| `sysctl -n machdep.cpu.brand_string hw.memsize hw.ncpu hw.model kern.hv_vmm_present` | `virt.machines` | hardware identity + virt flag | hw.* on Apple Silicon carries perflevel keys |
| `cat /proc/cpuinfo; cat /proc/meminfo; uname -a; lscpu -J` | `virt.machines` | CPU/memory detail | captured partially (uname, kernel release) |
| `cat /sys/class/power_supply/*/status /sys/class/power_supply/*/energy_now; cat /sys/cla…` | `power.policy` | battery/power supply state, thermal zones | VMs: no battery (negative) |
| `tuned-adm active 2>/dev/null; powerprofilesctl get 2>/dev/null; tlp-stat -s 2>/dev/null…` | `power.policy` | active power profile | conditional: fedora ships tuned + ppd; absent → negative |
| `ls -1 /Library/Managed\ Preferences /Library/Managed\ Preferences/SystemConfiguration` | `macos.defaults` | MDM-installed preference payloads |  |
| `defaults read -g AppleLocale; defaults read -g AppleLanguages; defaults read -g AppleMe…` | `macos.defaults` | locale, language list, measurement units, keyboard layout pre… | user domain vs /Library global domain |
| `system_profiler -listDataTypes` | `macos.ioreg-profile` | the data-type universe (SPHardwareDataType ... ~40 types) | enumerable list of the profiler sections |
| `profiles status -type enrollment; profiles show -type configuration; profiles list` | `macos.mdm` | MDM enrollment + installed configuration profile payloads | status unprivileged ('Enrolled via DEP: No / MDM enrollment: No' on host); sh… |
| `profiles show -type configuration; profiles -P` | `macos.mdm` | profile payload details by type |  |
| `sfltool dumpbtm` | `macos.platform-tools` | Background Task Management store: login items + launch agents… | macOS 13+; needs root (Full Disk Access); complements launchd plists |
| `systemd-analyze security --offline=yes -H` | `policy.posture` | per-service hardening exposure score + flags | derived; feeds policy.posture |
| `lynis audit system --quick --no-colors` | `policy.posture` | third-party hardening audit: ~350 tests in 40 categories | NOT installed in the snapshot images; installable (portable shell script, lic… |
| `strace -f -e trace=openat,connect -p <pid> -o /tmp/t` | `behavior.dynamic` | runtime file/socket access (observable) | observable class; deferred per protocol 33 §4.4 |
| `opensnoop-bpfcc -d 5; execsnoop-bpfcc -d 5` | `behavior.dynamic` | live file-open + exec streams (observable) | conditional (bcc installed on ubuntu VM? probe tools.txt); deferred |

## 7. Corpus cross-check (data/docs)

Section counts per family (measured from `_manifest.jsonl`):

| Family | sec 1 | sec 5 (formats) | sec 7 (conventions) | sec 8 (admin cmds) | total records |
|---|---|---|---|---|---|
| ubuntu | 1160 | 376 | 253 | 1205 | 7450 |
| debian | 591 | 325 | 221 | 633 | 4709 |
| fedora | 1107 | 466 | 265 | 1061 | 6023 |
| opensuse | 392 | 355 | 215 | 741 | 6015 |
| arch | 653 | 389 | 256 | 792 | 19405 |
| nixos | 1267 | 362 | 216 | 889 | 8157 |
| gentoo | 865 | 277 | 197 | 403 | 14885 |
| alpine | 18 | 158 | 169 | 8 | 3086 |
| macos | 1126 | 197 | 46 | 858 | 3012 |
| **all** | **7179** | **2905** | **1838** | **6590** | **72742** |

Per-class documented coverage: number of section-5 pages matching the class in four representative families, and how many of the 9 families document the class at all.

| Class | ubuntu 5 | macos 5 | nixos 5 | alpine 5 | families with a page |
|---|---|---|---|---|---|
| `init.services` | 13 | 1 | 12 | 0 | 8/9 |
| `init.config-layers` | 8 | 1 | 8 | 0 | 7/9 |
| `kernel.knobs` | 16 | 1 | 17 | 14 | 9/9 |
| `kernel.modules` | 6 | 0 | 5 | 1 | 8/9 |
| `kernel.interfaces` | 118 | 0 | 137 | 118 | 8/9 |
| `devices.inventory` | 7 | 0 | 11 | 6 | 8/9 |
| `devices.udev` | 2 | 0 | 2 | 0 | 7/9 |
| `devices.firmware` | 2 | 0 | 3 | 0 | 7/9 |
| `storage.mounts` | 5 | 3 | 5 | 3 | 9/9 |
| `storage.block` | 13 | 1 | 11 | 0 | 8/9 |
| `storage.attributes` | 4 | 0 | 3 | 0 | 6/9 |
| `boot.chain` | 2 | 1 | 1 | 0 | 7/9 |
| `boot.trust` | 4 | 1 | 4 | 0 | 7/9 |
| `identity.accounts` | 12 | 7 | 10 | 5 | 9/9 |
| `identity.authn` | 15 | 6 | 10 | 1 | 9/9 |
| `identity.directory` | 7 | 30 | 8 | 7 | 9/9 |
| `identity.privilege` | 6 | 2 | 5 | 0 | 8/9 |
| `policy.mac` | 4 | 0 | 1 | 0 | 8/9 |
| `policy.firewall` | 3 | 2 | 0 | 0 | 6/9 |
| `policy.consent` | 0 | 1 | 0 | 0 | 1/9 |
| `policy.audit-integrity` | 2 | 6 | 0 | 0 | 6/9 |
| `network.interfaces` | 7 | 1 | 7 | 1 | 9/9 |
| `network.addressing` | 7 | 3 | 7 | 4 | 9/9 |
| `network.listeners` | 3 | 2 | 3 | 3 | 9/9 |
| `network.config-sources` | 7 | 1 | 6 | 1 | 9/9 |
| `runtime.processes` | 8 | 0 | 8 | 8 | 9/9 |
| `runtime.limits` | 4 | 0 | 5 | 2 | 8/9 |
| `runtime.sessions` | 6 | 7 | 6 | 4 | 9/9 |
| `scheduling.jobs` | 1 | 1 | 2 | 0 | 5/9 |
| `logging.config` | 5 | 3 | 5 | 0 | 7/9 |
| `diagnostics.capture` | 1 | 0 | 2 | 0 | 6/9 |
| `locale.time-input` | 13 | 3 | 11 | 3 | 9/9 |
| `env.defaults` | 7 | 2 | 8 | 3 | 9/9 |
| `registry.format` | 7 | 6 | 7 | 4 | 9/9 |
| `registry.declarative` | 11 | 0 | 15 | 0 | 7/9 |
| `registry.subsystems` | 1 | 9 | 1 | 0 | 8/9 |
| `packages.installed` | 4 | 0 | 1 | 0 | 5/9 |
| `packages.sources` | 3 | 0 | 2 | 0 | 5/9 |
| `image.generations` | 0 | 0 | 3 | 0 | 3/9 |
| `update.channel` | 2 | 0 | 0 | 0 | 5/9 |
| `cloud.provisioning` | 0 | 0 | 0 | 0 | 5/9 |
| `crypto.trust` | 5 | 5 | 5 | 0 | 8/9 |
| `virt.containers` | 0 | 0 | 1 | 0 | 2/9 |
| `virt.machines` | 0 | 0 | 1 | 0 | 3/9 |
| `power.policy` | 3 | 0 | 3 | 0 | 7/9 |
| `macos.defaults` | 0 | 2 | 0 | 0 | 1/9 |
| `macos.ioreg-profile` | 1 | 1 | 1 | 0 | 8/9 |
| `macos.mdm` | 0 | 0 | 0 | 0 | 1/9 |
| `macos.platform-tools` | 0 | 0 | 0 | 0 | 1/9 |
| `policy.posture` | 0 | 0 | 0 | 0 | 0/9 |
| `behavior.dynamic` | 0 | 0 | 0 | 0 | 3/9 |

Key pages across families (section number where the page exists, `-` = absent from that family's corpus):

| Page | ubuntu | debian | fedora | opensuse | arch | nixos | gentoo | alpine | macos |
|---|---|---|---|---|---|---|---|---|---|
| `proc` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - |
| `systemd.unit` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `systemd.timer` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `systemd.network` | 5 | 5 | 5 | - | 5 | 5 | - | - | - |
| `systemd.preset` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `systemd.exec` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `systemd.resource-control` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `systemd.pcrlock` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `launchd.plist` | - | - | - | - | - | - | - | - | 5 |
| `sysctl.conf` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - | 5 |
| `sysctl.d` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - | - |
| `pf.conf` | - | - | - | - | - | - | - | - | 5 |
| `passwd` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| `master.passwd` | - | - | - | - | - | - | - | - | 5 |
| `sudoers` | - | 5 | 5 | 5 | 5 | 5 | 5 | - | 5 |
| `sshd_config` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - | 5 |
| `pam.conf` | 5 | 5 | 5 | - | 5 | 5 | 5 | - | 5 |
| `fstab` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - | 5 |
| `auto_master` | - | - | - | - | - | - | - | - | 5 |
| `crontab` | 5 | 5 | 5 | - | - | 5 | - | - | 5 |
| `periodic` | - | - | - | - | - | - | - | - | - |
| `tmpfiles.d` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - | - |
| `sysusers.d` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `polkitd.conf` | 5 | - | 5 | - | - | - | - | - | - |
| `auditd.conf` | - | - | 5 | 5 | 5 | - | - | - | - |
| `audit_control` | - | - | - | - | - | - | - | - | 5 |
| `ldap.conf` | 5 | - | 5 | - | 5 | - | - | - | 5 |
| `nsswitch.conf` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - |
| `resolv.conf` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - |
| `resolver` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| `services` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| `magic` | 5 | 5 | 5 | 5 | 5 | - | 5 | - | 5 |
| `mime.types` | - | - | - | - | - | - | - | - | 5 |
| `terminfo` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - | 5 |
| `login.defs` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - | - |
| `limits.conf` | 5 | 5 | 5 | - | 5 | 5 | 5 | - | - |
| `cupsd.conf` | - | - | - | - | - | - | - | - | 5 |
| `printers.conf` | - | - | - | - | - | - | - | - | 5 |
| `newsyslog.conf` | - | - | - | - | - | - | - | - | 5 |
| `rsyslog.conf` | 5 | - | 5 | - | - | - | - | - | - |
| `journald.conf` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `logrotate.conf` | 5 | 5 | 5 | - | - | 5 | - | - | - |
| `syslog.conf` | - | - | - | - | - | - | - | - | 5 |
| `nix.conf` | - | - | - | - | - | 5 | - | - | - |
| `nix-profiles` | - | - | - | - | - | 5 | - | - | - |
| `configuration.nix` | - | - | - | - | - | 5 | - | - | - |
| `modprobe.d` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - | - |
| `udev.conf` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - | - |
| `sysfs` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - |
| `proc_cpuinfo` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | - |
| `vconsole.conf` | - | - | 5 | 5 | 5 | 5 | - | - | - |
| `locale.conf` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `localtime` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `shells` | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| `environment` | 5 | 5 | 5 | - | 5 | 5 | 5 | - | - |
| `os-release` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `machine-id` | 5 | 5 | 5 | 5 | 5 | 5 | - | - | - |
| `crypttab` | 5 | - | 5 | 5 | 5 | 5 | - | - | - |
| `veritytab` | 5 | - | 5 | 5 | 5 | 5 | - | - | - |
| `sysext.conf` | 5 | - | 5 | 5 | 5 | 5 | - | - | - |
| `sources.list` | 5 | 5 | - | - | - | - | - | - | - |
| `apt.conf` | 5 | 5 | - | - | - | - | - | - | - |
| `dpkg.cfg` | 5 | 5 | - | - | - | - | - | - | - |
| `apk-repositories` | - | - | - | - | - | - | - | - | - |
| `pacman.conf` | - | - | - | - | 5 | - | - | - | - |
| `plist` | - | - | - | - | - | - | - | - | 5 |
| `profiles` | - | - | - | - | - | - | - | - | 1 |
| `csrutil` | - | - | - | - | - | - | - | - | 8 |
| `spctl` | - | - | - | - | - | - | - | - | 8 |
| `tmutil` | - | - | - | - | - | - | - | - | 8 |
| `softwareupdate` | - | - | - | - | - | - | - | - | 8 |
| `nvram` | - | - | - | - | - | - | - | - | 8 |
| `pmset` | - | - | - | - | - | - | - | - | 1 |
| `defaults` | - | - | - | - | - | - | - | - | 1 |

What the matrix says (and what it does not):

- **proc(5) and the proc_*(5) family** exist in 7 Linux families (not alpine/macos for the sub-pages — alpine has the umbrella page only). That is the one class whose universe documentation we hold for every Linux family → `kernel.interfaces` is *attributable* as well as enumerable, so a missing name is auditable.
- **systemd.*(5)** is complete in ubuntu/debian/fedora/opensuse/arch/nixos (14 pages incl. unit type pages) and absent in gentoo, alpine and macos — exactly the families without systemd. `systemd.preset(5)`, `systemd.pcrlock(5)`, `systemd.resource-control(5)` confirm the classes `init.config-layers`, `boot.trust`, `runtime.limits` were documented all along and simply not in our capture.
- **launchd.plist(5)** exists only in macos; there is no section-5 page for launchctl, TCC, ioreg, system_profiler, socketfilterfw, sfltool or sysdiagnose (they are section 1/8 or have no page) — that is why `macos.defaults`, `macos.ioreg-profile`, `macos.mdm`, `macos.platform-tools` are **enumerable but not attributable**: the corpus cannot bound them, only the enumerator can.
- **pf.conf(5)/pf.os(5)** in macos vs **libnftables-json(5)** in ubuntu → the firewall pair is documented on both sides but in different formats; the capability claim stays partial.
- **nix-profiles(5) and configuration.nix(5)** exist in nixos only, plus sysusers.d/tmpfiles.d/loader.conf → the declarative and generation classes are documented where they apply.
- **audit_control(5)/audit_class(5)/audit_user(5)** in macos vs **auditd.conf(5)** in the rpm families: the audit class is documented on both sides with different page sets (partial mapping).
- **fit note**: macOS's section 8 (858 pages) is almost entirely *daemon names* (AMPArtworkAgent, CommCenter, …), not commands — a documentation index that looks like an enumerator list but is not. This is the sharpest example of the protocol's attributable-vs-enumerable split.

## 8. Draft correspondence map (Linux ↔ macOS)

Status legend: `full` = same capability, same object semantics; `partial` = same capability, different object model (delta stated); `unknown` = no defensible mapping yet — a research gap. Capability ids marked *(candidate)* do not exist in `CAP-classes.json` yet; existing ids used: `capability:service-control`, `capability:installed-package-query`, `capability:env-vars`, `capability:date-time`, `capability:disk-free-space`, `capability:current-user`.

| Class | candidate capability | status | delta | evidence |
|---|---|---|---|---|
| `init.services` | capability:service-control (existing); candidate capability:s… | **full** | 1:1 on the object 'managed service + enabled state'. Deltas: systemd has 11 object types (socket/timer/path/.… | docs: ubuntu/5/systemd.service, ubuntu/5/systemd.unit, nixos/5/sy… |
| `init.config-layers` | candidate capability:service.override | **partial** | both have an 'override/disable' record outside the object file, and both merge by precedence; systemd merges … | docs: ubuntu/5/systemd.unit (search path + drop-in), nixos/5/syst… |
| `kernel.knobs` | candidate capability:system.knob (sysctl read/write) | **partial** | read/write semantics and the sysctl tool name match; the namespaces do not (no /proc/sys tree; hw./machdep. a… | docs: ubuntu/5/sysctl.conf, nixos/5/sysctl.d, macos/5/sysctl.conf… |
| `kernel.modules` | candidate capability:kernel-module.list | **partial** | both enumerate loaded + available kernel extensions and their parameters; macOS has no per-module parameter t… | docs: ubuntu/5/modprobe.d, ubuntu/5/modprobe(8)?, linux proc_modu… |
| `kernel.interfaces` | none (Linux-only capability) | **unknown** | not a capability equivalence: the Linux surface is a filesystem of kernel objects. Candidate partial mapping:… | docs: ubuntu/5/proc (and ~190 proc_*(5) pages), nixos/5/sysfs; ma… |
| `devices.inventory` | candidate capability:device-list | **partial** | both answer 'what hardware is this', but macOS has one unified registry (IORegistry) with no sysfs-equivalent… | docs: ubuntu/5/sysfs, ubuntu/5/proc_cpuinfo; macOS: system_profil… |
| `devices.udev` | capability:udev? (Linux-only) | **unknown** | no counterpart for the udev rule language; the nearest is devd.conf(5) for notifications and launchd for devi… | docs: ubuntu/5/udev.conf/udev(7), alpine has no udev page (negati… |
| `devices.firmware` | candidate capability:firmware-info | **partial** | both expose firmware version + variables; macOS NVRAM variables are the closest thing to EFI variables and th… | docs: ubuntu/5/sysfs, macos/5/nvram? (nvram is section 8); measur… |
| `storage.mounts` | capability:disk-free-space (existing) + candidate capability:… | **full** | same concept, same tool name (`mount`); deltas: macOS has APFS volume groups (sealed system + data), mountinf… | docs: ubuntu/5/fstab, macos/5/fstab, macos/5/auto_master; man mou… |
| `storage.block` | candidate capability:block-device-list | **partial** | both enumerate disks/partitions/filesystems; macOS has only APFS/HFS+/exFAT and a single container model, so … | docs: ubuntu/5/ext4, ubuntu/5/lvm.conf, ubuntu/5/crypttab; macos/… |
| `storage.attributes` | candidate capability:file-xattr, candidate capability:volume-… | **partial** | xattr/ACL concept is shared (POSIX ACL on both; macOS adds NFSv4 + resource forks); snapshots and encryption … | docs: macos/5? tmutil(1)/fdesetup(8) in section 8; linux: getfacl… |
| `boot.chain` | candidate capability:boot-config | **partial** | both have a boot volume + boot policy; Linux keeps kernel cmdline + initramfs as files, macOS stores boot pol… | docs: ubuntu/5/initramfs.conf, ubuntu/5/dracut.conf, nixos/5/load… |
| `boot.trust` | candidate capability:secure-boot-state | **partial** | both expose a trusted-boot state; Linux is UEFI/TPM-based (often absent on ARM64 VMs), macOS is Apple-Silicon… | docs: ubuntu/5/systemd.pcrlock, macos/5? csrutil(8); measurement:… |
| `identity.accounts` | capability:current-user (existing) + candidate capability:use… | **full** | same concept (account record with uid/gid/shell/home). Deltas: NSS files vs OpenDirectory (plist-backed node)… | docs: ubuntu/5/passwd, ubuntu/5/shadow, nixos/5/passwd; macos/5/p… |
| `identity.authn` | candidate capability:auth-config | **full** | PAM and sudoers are literally shared (macOS ships both); the deltas are the authorization rights DB (macOS-on… | docs: ubuntu/5/pam.d, nixos/5/pam.conf, macos/5/pam.conf, macos/5… |
| `identity.directory` | candidate capability:directory-binding | **partial** | both bind to LDAP/AD and both have a local source; macOS has one system directory service, Linux has pluggabl… | docs: ubuntu/5/nsswitch.conf, nixos/5/nsswitch.conf; macos/5 has … |
| `identity.privilege` | candidate capability:privilege-rules | **partial** | polkit has no macOS equivalent (Authorization Services rights DB is the historical analogue); file capabiliti… | docs: ubuntu/5/polkitd.conf? (yes ubuntu/5/polkitd.conf present),… |
| `policy.mac` | candidate capability:mac-policy | **unknown** | no enumerable counterpart. The capability differs (label-based DAC enforcement vs entitlement/sandbox). macOS… | docs: ubuntu/5/apparmor.d, ubuntu/5/semanage.conf, nixos/5? ; mac… |
| `policy.firewall` | candidate capability:firewall-rules | **partial** | both have a packet filter with a rule language; macOS layers an app-level firewall on top, and pf is off by d… | docs: ubuntu/5/libnftables-json, macos/5/pf.conf, macos/5/pf.os; … |
| `policy.consent` | capability:none on Linux (candidate capability:exec-consent) | **unknown** | Linux has no counterpart for 'may this app access Documents/Contacts'. The macOS model is consent + notarizat… | docs: macos/5 has /Library pages? no TCC page (negative); spctl(5… |
| `policy.audit-integrity` | candidate capability:audit-rules + candidate capability:packa… | **partial** | both have a kernel audit facility (auditd vs OpenBSM) with rule/class config; package verification exists on … | docs: ubuntu/5/auditd.conf? (ubuntu/5/libaudit.conf present), mac… |
| `network.interfaces` | capability:network-interface | **partial** | same concept; macOS calls the unit a 'network service' and stores it in SystemConfiguration, Linux has one co… | docs: ubuntu/5/netplan? (ubuntu/5/netplan present), macos/5 has n… |
| `network.addressing` | candidate capability:route-list, candidate capability:dns-con… | **partial** | route + resolver concepts match; macOS resolver semantics (per-domain, scoped, mDNSResponder) have no resolv.… | docs: ubuntu/5/hosts, nixos/5/resolv.conf, macos/5/resolver (pres… |
| `network.listeners` | candidate capability:socket-list | **full** | same capability (lsof exists on both, netstat on both); Linux also has ss/proc files. Per-process socket attr… | docs: ubuntu/5/proc_net? proc_net(5) present; macos/5/services, m… |
| `network.config-sources` | candidate capability:network-config | **partial** | both have a declarative source; Linux's is text files in /etc, macOS's is a binary plist behind SystemConfigu… | docs: ubuntu/5/netplan, ubuntu/5/systemd.network, macos/5/network… |
| `runtime.processes` | candidate capability:process-list | **full** | same capability; Linux exposes far more per-process detail via /proc/<pid>. macOS has proc_pidinfo(3) + spind… | docs: ubuntu/1/ps, macos/1/ps; ubuntu/5/proc_pid* family; no macO… |
| `runtime.limits` | candidate capability:resource-limits | **partial** | ulimit is shared; cgroups/namespaces/seccomp have no macOS counterpart (macOS uses launchd job limits + jetsa… | docs: ubuntu/5/limits.conf, nixos/5/systemd.resource-control; mac… |
| `runtime.sessions` | candidate capability:session-list | **partial** | login records (utmp/wtmp) are shared; session/seat management is logind-only. macOS session scoping lives in … | docs: ubuntu/5/utmp, macos/5/utmp, macos/5/wtmp (both corpora hav… |
| `scheduling.jobs` | candidate capability:schedule-list | **full** | vixie cron is literally the same tool on both (macos/5/crontab present); the deltas: systemd timers vs launch… | docs: ubuntu/5/crontab, macos/5/crontab, ubuntu/5/systemd.timer, … |
| `logging.config` | candidate capability:log-config | **partial** | both keep syslog-style text logs under /var/log and a rotation config (logrotate.conf vs newsyslog.conf); mac… | docs: ubuntu/5/journald.conf, ubuntu/5/logrotate.conf, ubuntu/5/r… |
| `diagnostics.capture` | capability:sos? or candidate capability:diagnostic-bundle | **partial** | both produce a support bundle (sosreport ~= sysdiagnose) and keep crash reports; macOS sysdiagnose is one com… | docs: ubuntu/5/sos.conf (present), macos: no sysdiagnose page in … |
| `locale.time-input` | capability:date-time (existing) + candidate capability:locale… | **partial** | same three axes (tz, clock sync, locale); the config stores differ (timedatectl/localectl vs defaults domains… | docs: ubuntu/5/localtime, ubuntu/5/locale.conf, ubuntu/5/vconsole… |
| `env.defaults` | capability:env-vars (existing) — but that capability is 'run … | **partial** | login-time shell init exists on both (/etc/profile, /etc/profile.d on macOS too); systemd's manager env block… | docs: ubuntu/5/environment, nixos/5/environment.d, macos/5/shells… |
| `registry.format` | candidate capability:format-registry | **partial** | the *table* files are shared (magic(5), mime.types(5), terminfo(5), services(5) exist on both); the *mechanis… | docs: ubuntu/5/magic, macos/5/magic, ubuntu/5/binfmt.d, ubuntu/5/… |
| `registry.declarative` | no counterpart (Linux-only) | **unknown** | macOS's closest analogue is the configuration-profile mechanism (payloads that materialise preferences) — a p… | docs: ubuntu/5/tmpfiles.d, ubuntu/5/sysusers.d, nixos/5/sysusers.… |
| `registry.subsystems` | candidate capability:subsystem-config (daemon-specific) | **partial** | the same daemons are the universe on both (CUPS is literally the same project); presence differs per family, … | docs: ubuntu/5/cupsd.conf? (ubuntu/5 has cups? check), macos/5/cu… |
| `packages.installed` | capability:installed-package-query (existing) | **partial** | the capability 'query installed packages' exists on both; the universes differ in kind: Linux has a package D… | docs: ubuntu/5/dpkg.cfg, nixos/5/nix.conf, macos/1/pkgutil (prese… |
| `packages.sources` | candidate capability:repo-config | **partial** | macOS has no OS package repository to configure — the update channel is the repo. Mapping is therefore to upd… | docs: ubuntu/5/sources.list, nixos/5/nix.conf, macos/5/cups? no; … |
| `image.generations` | capability:none on the others (candidate capability:system-ge… | **unknown** | NixOS generations and macOS sealed-volume snapshots answer 'previous system state' but with different semanti… | docs: nixos/5/nix-profiles (present!), nixos/5/configuration.nix,… |
| `update.channel` | candidate capability:update-history | **partial** | both answer 'what updates are pending / were installed'; macOS is the only family with a first-class history … | docs: macos/1/softwareupdate (present), ubuntu/5/apt.conf? (ubunt… |
| `cloud.provisioning` | candidate capability:cloud-init-state | **unknown** | different model (first-boot provisioning of a cloud image vs ongoing device management). Only ubuntu in our f… | docs: ubuntu/1/cloud-init? (cloud-init is section 1), macos: prof… |
| `crypto.trust` | candidate capability:trust-store | **partial** | both have a system CA anchor set + per-user key stores; macOS keychain is an API-backed store with access con… | docs: ubuntu/5? (update-ca-certificates is 8), macos/5/ssh_config… |
| `virt.containers` | candidate capability:container-list | **partial** | same runtimes, different placement: on macOS they are a VM product, so the capability holds but the namespace… | docs: none in either corpus (containers are a program-surface, no… |
| `virt.machines` | candidate capability:virtualisation-info | **partial** | both answer 'am I a guest and of what'; Linux has several redundant paths (DMI, devicetree, cpuid), macOS one… | docs: ubuntu/5? none single page; man systemd-detect-virt(1), sys… |
| `power.policy` | candidate capability:power-policy | **partial** | only macOS has a single enumerable power policy (pmset); Linux spreads it over sysfs + optional daemons (usua… | docs: macos/1/pmset (present); ubuntu/5? no power page (negative) |
| `macos.defaults` | capability:no Linux counterpart (candidate capability:system-… | **unknown** | a preference-domain model with an enumerable domain list has no Linux equivalent. Nearest: NixOS's declarativ… | docs: macos/5/plist? (plist is 5 on macOS: macos/5/plist present)… |
| `macos.ioreg-profile` | candidate capability:hardware-registry (proposed) | **partial** | both enumerate hardware; macOS fuses it into one registry tree with properties, Linux splits into sysfs/devic… | docs: ubuntu/5/sysfs, ubuntu/5/proc_cpuinfo; macos: ioreg(8), sys… |
| `macos.mdm` | capability:device-management (macOS-only concept) | **unknown** | MDM is a remote-management channel with signed payloads, no Linux equivalent; some Linux fleets use Fleet UEM… | docs: macos/1/profiles (present); no Linux page (negative) |
| `macos.platform-tools` | n/a (per-class mapping) | **partial** | this class is a probe convenience: it groups macOS-only tools. In the correspondence map each tool is dispatc… | docs: macos/8 carries ~858 daemon pages incl. many of these tools… |
| `policy.posture` | candidate capability:hardening-posture | **unknown** | a derived class: the 'equivalence' is the computation, not an enumerator. Both sides can produce a per-contro… | docs: n/a (derived); protocol 33 §3-§4 |
| `behavior.dynamic` | candidate capability:trace-access (deferred) | **partial** | both have syscall/file/exec tracing; macOS is the more restricted side (SIP gates dtrace, eslogger needs enti… | docs: macos/1/dtrace? (dtrace(1) in section 1 macos, dtruss(1m));… |

Totals: full 7, partial 34, unknown 10.

Seven pairs are `full` and safe to build routines on: `init.services`, `storage.mounts`, `identity.accounts`, `identity.authn`, `network.listeners`, `runtime.processes`, `scheduling.jobs`. The ten `unknown` pairs — `kernel.interfaces`, `devices.udev`, `policy.mac`, `policy.consent`, `registry.declarative`, `image.generations`, `cloud.provisioning`, `macos.defaults`, `macos.mdm`, `policy.posture` — are where a routine must **not** be normalised: the object models are genuinely different and the protocol says the equivalence is ours to state, not to assume. The 34 `partial` pairs carry a stated delta.

## 9. What the 9 areas hold, and the residue

Snapshot areas (per `data/system/<family>/`): `kernel` (sysctl -a, proc-sys *area counts*, modules, cmdline, filesystems, /proc/version), `devices` (lsblk, udev db/rules inventory, /sys/class *counts*, /dev listing, partitions), `network` (ip brief, route, neigh, ss-listen, resolvectl, hosts/nsswitch), `logging` (journald conf + disk usage + header, rsyslog, /var/log listing), `pam` (pam.d listing, modules, login.defs, passwd/group fields), `time` (timedatectl, localectl, locale), `packages` (dpkg status, apt policy, sources, manual/hold), `state` (init-ps, list-units, systemd-analyze time/blame/critical-chain, show of 10 units), `etc-extra` (`/etc` tar), plus top-level `units`, `cron`, `knobs`, `enum`, `meta`. macOS: `raw/` has launchctl list + print system + print-disabled system, defaults *domain names*, csrutil status, spctl status, sysctl -a, nvram boot-args, pmset -g, scutil computername, kmutil showloaded, launchd plist dirs, cron, /etc tree.

**18 classes untouched (residue = the whole class):**

| Class | why it is not there | what the probe adds |
|---|---|---|
| `storage.attributes` | NOTHING captured: no ACL/xattr sweep, no snapshot list, no encryption state (outside PAM/packages areas) | entire class: ACL/xattr inventory, immutable flags, snapshot universe, encryption state, backup state |
| `identity.privilege` | nothing (authz-files-metadata is the nearest: /etc/security file modes) | capability list, setuid list, polkit action universe (pkaction), polkit rules, sudoers rules |
| `policy.mac` | nothing | getenforce/sestatus, semodule, semanage export, aa-status json, /etc/apparmor.d file count, LSM list; negative claim on macOS |
| `policy.firewall` | nothing | full class on all families (no firewall state in the 9 areas), incl. negative claim where no ruleset exists |
| `policy.audit-integrity` | nothing (auditd.conf not in the 9 areas; dpkg-status only) | audit rules + daemon state per family, integrity verification run output, negative claims where absent |
| `runtime.limits` | nothing | whole class: limits, cgroup tree, namespaces, seccomp, cap sets, macOS limits |
| `runtime.sessions` | nothing | loginctl users/sessions/seats, utmp/wtmp, macOS lsappinfo + gui domain, graphical session presence (negative on headless VMs) |
| `registry.declarative` | nothing | counts + contents of /etc/tmpfiles.d, sysusers.d, sysctl.d, modules-load.d, binfmt.d, presets, sysext.conf; the per-family negati… |
| `registry.subsystems` | nothing (out of scope of the 9 areas) | per-family presence check (negative claim) + config dump where present; macOS CUPS as the one live subsystem |
| `image.generations` | nothing | NixOS: generations, GC roots, dead paths, closure size, store path count, profiles; macOS: local snapshots; linux others: negativ… |
| `update.channel` | nothing | macOS softwareupdate history + policy domains; linux channel configs and negative claims |
| `cloud.provisioning` | nothing | cloud-init status + instance metadata + /var/lib/cloud (ubuntu has cloud-init.service), unit list; negative elsewhere |
| `crypto.trust` | nothing (certs only incidentally via etc-extra) | CA anchor count, keyrings, ssh host key fingerprints, TPM presence, macOS keychains + trust settings + signing identities (names … |
| `virt.containers` | nothing (lsns not captured) | presence/absence per family + runtime state when present; lsns universe |
| `macos.ioreg-profile` | nothing | the entire class: system_profiler all data types in -json, ioreg subtrees (-p IODeviceTree, -c IOPlatformExpertDevice, -c AppleSm… |
| `macos.mdm` | nothing (profiles status -type enrollment ran on the host during this round: DEP no, MDM no) | profiles list + show payloads, Managed Preferences contents, /var/db/ConfigurationProfiles tree, ManagedClient state |
| `policy.posture` | nothing | the derived layer: one score per unit, one hardening index per family, explicit 'control absent' rows |
| `behavior.dynamic` | nothing | DEFERRED per protocol 33 §4.4: listed with mode=observable, not part of the static census; needs a decision on which processes/wi… |

**33 classes partial**: the residue is the *set*, not the sample — e.g. `kernel.knobs` holds values for `sysctl -a` but not the `/proc/sys` file list (only area counts); `init.services` holds `list-unit-files` but no `systemd-analyze unit-files` (shadowed files), no drop-ins/masks/presets/generators, no user-manager units; `devices.inventory` holds `/sys/class` counts but no `/sys/bus` lists, no DMI, no devicetree; `packages.installed` holds only the dpkg family; `logging.config` lacks the drop-ins and rotation policy. The probe therefore executes the enumerator **and** diffs it against the capture, per §4.1.

### 9.1 The probe's workload, sized

| Family | enumerator invocations | root-gated | conditional | classes with no capture |
|---|---|---|---|---|
| ubuntu | 232 | 39 | 50 | 18 |
| debian | 232 | 39 | 50 | 18 |
| fedora | 227 | 39 | 49 | 18 |
| opensuse | 227 | 39 | 49 | 18 |
| arch | 223 | 38 | 49 | 18 |
| nixos | 231 | 38 | 50 | 18 |
| gentoo | 182 | 36 | 50 | 18 |
| alpine | 185 | 37 | 50 | 18 |
| macos | 169 | 45 | 5 | 18 |
| **total** | **1908** | | | |

Three probe-shaping notes: (a) ~60% of enumerators are cheap one-shots — a full 8-VM sweep is minutes of CPU, not hours, provided `system_profiler`, `sysdiagnose`, `ioreg -l`, `lsof` and `journalctl` are bounded as their `notes` say; (b) the root-gated share is real (sshd -T, nft, auditctl, LVM/LUKS, dscl deep read, TCC, btm) — the probe should record `unreadable` rather than drop them; (c) every conditional enumerator is a negative-claim generator, which is what makes §4.3 answerable.

## 10. Findings, unknowns, and what the research contradicted

1. **systemd has more court than the table imagined.** `systemd-analyze` now carries `unit-files`, `dump`, `cat-config`, `security`, `syscall-filter`, `filesystems`, `pcrs`, `has-tpm2`, `smbios11`, `chid`, `architectures`, `cpu-features`, `transient-settings` (read from the man page this round). `unit-files` is a *better* census than `list-unit-files` because it lists shadowed files; `cat-config` gives merged drop-in content for any config name, which is the `registry.declarative` enumerator. We had only `unit-paths` and version captured.
2. **NixOS is a different acquisition model, not a Linux variant.** The declared system is enumerable (`nix eval` over `nixosConfigurations.<host>.config`, `nixos-option`), the installed state is a closure (`nix-store -q --requisites`, `nix-store --gc --print-roots/--print-dead` — read-only forms), and the history is `nixos-rebuild list-generations`. `nix-profiles(5)` and `configuration.nix(5)` exist in our corpus. Consequence: the probe must not treat 'no update-alternatives, no rpm/dpkg' as residue on nixos — they are negatives.
3. **OpenRC has no timedatectl/localectl and alpine has no udevadm, no update-alternatives, no auditd.** From `meta/tools.txt`: alpine/gentoo have rc-update/rc-status/rc-service/openrc and no systemd tooling; alpine lacks udevadm (mdev), so `devices.udev` is an attributable class with a negative there. gentoo has cronie's crond absent (it uses sys-process/cronie or fcron — this needs a probe check).
4. **macOS universes are closed and cheap; the value is concentrated.** 453 defaults domains, 166 directory users, 36 receipts, 22 NVRAM vars, 32,913 ioreg lines, 1,795 sysctls, 539 loaded jobs. `system_profiler -listDataTypes` gives the section universe (so `macos.ioreg-profile` is fully enumerable), and `sfltool dumpbtm` is the only view of login/background items that launchd plists do not show. `sysdiagnose` is one command that closes many gaps at once — defer to a bounded run.
5. **Two taxonomy cross-checks agreed with the class list.** Lynis's 40 test categories (accounting, authentication, banners, boot_services, crypto, file_integrity, file_permissions, firewalls, hardening, hardening_tools, homedirs, insecure_services, kernel, kernel_hardening, ldap, logging, mac_frameworks, malware, memory_processes, nameservices, networking, ports_packages, printers_spools, scheduling, shells, snmp, ssh, storage, storage_nfs, tcpwrappers, time, tooling, virtualization, webservers, …) map onto our groups with four additions we then adopted: `registry.subsystems` (mail/print/web/db/snmp), `policy.audit-integrity` (file integrity), `storage.attributes` (file permissions), `behavior.dynamic` (tooling/observable). systemd's own 11 unit types confirm `init.services` is right to be one class with a type axis, not 11 classes.
6. **Unknowns kept as unknowns.** (a) udev rules ↔ devd/IOKit; (b) MAC ↔ macOS sandbox/entitlements; (c) TCC/Gatekeeper ↔ nothing on Linux; (d) declarative drop-ins ↔ configuration profiles; (e) NixOS generations ↔ APFS local snapshots/sealed volume; (f) MDM ↔ nothing. Each is recorded as `unknown` with the candidate id, not as a negative claim.
7. **A class that may be empty on our fleet.** `virt.containers`, `cloud.provisioning`, `registry.subsystems`, `diagnostics.capture` are all expected to be *absent* on most VMs. That is the point: each returns a negative claim per family, which is exactly the §4.3 output.

## 11. Limitations

- No VM was queried, so no Linux universe is *measured* here; all Linux counts are the enumerator's claim size (and the 9 areas' captured files, which I read). The probe supplies the N.
- The enumerator↔class links are keyword-derived; `primary_class` is a heuristic (longest matched key) and a few enumerators legitimately serve two classes (e.g. `systemctl list-units 'firewalld*'` → firewall presence and init). JSON holds the full many-to-many `classes` list; nothing was dropped.
- `SYSTEM-correspondence.json` is a draft: no capability claims were written to the ledger, and no subject ids were merged (protocol 33 §5).
- Corpus figures: the brief cites `data/docs` at 102,223 records. Measured, `data/docs` holds **72,742** manifest records and the 102,223 figure is `data/docs-development` (which adds man 2/3 and 197 section-5 pages). The cross-check ran on `data/docs` (the system-docs corpus that carries the man 5/8 page names the brief pointed at); re-running the section-5 match against `docs-development` changes **no** per-class count (checked: 0 differences across all 51 classes × 9 families), so the choice does not move any verdict.
- Enumerator commands were validated by documentation and, for macOS, by local execution (presence + size). None of the Linux commands was executed this round — a few (`systool`, `rc-depend`, `archlinux-java`, `fuser`, `facter`-style) may be absent on our images; each such entry carries `conditional` in its notes so the probe records absence instead of failing.

## 12. Sources

Primary documentation (fetched/read this round):

- freedesktop: `systemd.unit(5)` (unit types, search path), `systemd-analyze(1)` (full verb list), `systemd.directives(7)` (directive index), `systemd(1)` (11 unit types) — https://www.freedesktop.org/software/systemd/man/latest/
- NixOS: `nixos-rebuild` wiki (list-generations, generations), NixOS cheatsheet (`nix repl`, `nix-instantiate '<nixpkgs/nixos>'`), `nixos-option(8)` (mankier), `nix-store --query` (nix.dev), `nix store gc` / `--print-roots` (nix-store-gc(1)), NixOS options appendix — https://nixos.org/manual/nixos/stable/options
- OpenRC: Alpine user handbook 'Working with OpenRC', Alpine wiki OpenRC, Gentoo wiki OpenRC (`rc-update show -v`, `rc-status --servicelist`, `/etc/runlevels`) — https://docs.alpinelinux.org/openrc.html
- launchd: `launchctl(1)` (domains/services/endpoints), thrysoee.dk launchctl subcommand reference, `launchd.plist(5)`; BTM: `sfltool dumpbtm`, `/private/var/db/com.apple.backgroundtaskmanagement/`, `/private/var/db/com.apple.xpc.launchd/` (Apple deployment guide + forensics write-ups)
- macOS system tools: `system_profiler(1)` data types, `ioreg(8)`, `pmset(1)`, `diskutil(8)`, `fdesetup(8)`, `tmutil(1)`, `profiles(1)`, `scutil(1)`, `spctl`, `csrutil(8)`, `kmutil(8)`, `bputil(8)`, `socketfilterfw(8)` at /usr/libexec/applicationfirewall/
- Cross-check taxonomy: Lynis test categories (`lynis --view-categories`), Lynis `db/tests.db` groups — https://lynis.app/, https://github.com/CISOfy/lynis

Local evidence: `data/docs/<family>/_manifest.jsonl` (9 families), `data/system/<family>/meta/tools.txt` (tool presence per family), `data/system/<family>/enum/`, `data/system/ubuntu-26.04-arm64-2026-12-26/system/*`, `data/system/macos-27.3-arm64-2026-12-25/raw/*`, and 20 read-only probes on the macOS 27.3 arm64 host (2026-12-26).

## 13. Next (2-R65)

1. Execute `SYSTEM-enumerators.json` per family: for each class, run its enumerators for that family's group, write `data/system/<family>/surface/<class>/{universe,capture,diff,negatives}`.
2. Emit the universe census (class → count + source), the diff vs the 9 areas, and the negative claims (absent/unreadable/conditional).
3. Feed the diff back as gap tasks; the 18 zero-capture classes are the first batch, `macos.ioreg-profile` + `macos.defaults` + `policy.firewall` + `identity.authn` the highest-value first runs.
4. Only then (protocol 33 §6 step 3) promote the `SYSTEM-correspondence.json` draft into capability claims with full/partial flags.

