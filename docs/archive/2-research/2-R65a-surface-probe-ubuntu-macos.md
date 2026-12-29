# 2-R65a — the system-surface exhaustiveness probe: pilot on ubuntu-26.04 + the macOS host (`R-IMPL-65a`)

| Field | Value |
|---|---|
| Item | `R-IMPL-65a` → `2-R65a` (protocol `33` step 2, batch a) |
| Protocol | `docs/3-implementation/33-system-surface-exhaustiveness-protocol.md` — §3 modes, §4 census + diff + negatives + mode, §7 storage |
| Catalogue | `2-R64` · `SYSTEM-catalogue.json` (51 classes × 4 groups, mode, universe source, capture state) · `SYSTEM-enumerators.json` (448, exact cmd) |
| Probe | `harvest/vm/surface_probe.py` (one file, two runners: `limactl shell` for a VM, local `sh -c` for the macOS host) |
| Claims | `claims/migrate_surface.py` → source `surface`, release `2026-12-26` (T2 census + negatives, T3 files) |
| Pilot | `ubuntu-26.04-arm64-2026-12-26` (VM, systemd group) · `macos-27.3-arm64-2026-12-25` (host, **original snapshot date**; probe ran 2026-12-26) |
| Date | 2026-12-26 |
| Status | complete for the 2-family pilot; batch b (7 VMs) is a plain `--family` loop |

## 1. Verdict

The probe **runs and proves coverage per class**: on ubuntu-26.04 all **51 classes** were executed — **45 carry raw capture** (before: 33 partially, 0 of the 18 uncovered), **232 of 318 class-enumerator pairs succeeded**, 4.2 MB / 108,905 rows captured, **36 classes have a measured universe count** from their catalogue universe source, **137 negative claims** (52 curated feature checks + 41 tool-absent + 32 file-absent + 12 checked-empty) each with the command that proves it, and **7 paired set diffs** (two enumerators sizing one set) found real gaps — e.g. **23 `/proc/sys` files that `sysctl -aN` does not name**, 142 unit files never loaded vs 184 runtime units with no unit file. On the macOS host **39 classes carry capture** (before: 7 tool invocations), 179 of 258 pairs, 18.2 MB / 211,325 rows, 34 measured universes (453 defaults domains with 392 exported, 1,580 launchd service rows, 52 system_profiler data types, 148 root certificates — §4), 16 negatives — and the remaining gap is **one reason: no sudo on the host** (60 root-gated enumerators, listed command-by-command in `ROOT-GATED.json`). The 18 previously untouched classes are **15/18 captured on ubuntu**, 2 more (macos.ioreg-profile, macos.mdm) are macOS-only and captured/root-gated respectively, and 1 (behavior.dynamic) is the observed class deferred by protocol §4.4. Claims: **979** (102 census records, 724 raw files, 153 negatives), idempotent, ledger validates (0 errors of 1,713,420 claims) and parity is exact. **Residue is 22 gap entries on ubuntu** (7 placeholder, 9 partial-permission, 2 skipped-observable, 2 skipped-derived, 1 mutating, 1 denylist) plus 85 checked-absent entries that are negatives, not gaps; **79 gap entries on macOS**, 60 of them root-gated. No blockers; batch b is ready.

## 2. What the probe is

`harvest/vm/surface_probe.py` reads `SYSTEM-catalogue.json` + `SYSTEM-enumerators.json` and, per class, executes the class's enumerator list for the family's group:

* **Expansion, not fabrication.** Command placeholders are resolved from the live system (`<unit>` → the first 25 unit files for `systemctl show`; `<name>` → the selection list for `update-alternatives --display`; `<dev>`/`<node>`/`<mnt>` → the root device / first block device / `/`; `<timer>`, `<u>`, `<uid>`, `<domain>` …) so the raw file names the instance it read. Brace forms become an explicit loop with `== <item>` headers (E-003: 11 unit types). A command that still carries a placeholder is skipped and recorded, never guessed.
* **Safety.** Every prepared command is checked against a deny list (state changers, interactive prompts, tracers, multi-GB producers: `sos report`, `lynis`, `oscap xccdf`, `sysdiagnose`, `spindump`, `csrutil disable`, `defaults write`, `systemctl start/stop/…`, `launchctl bootstrap`, `pfctl -f`, `powermetrics` …). Skipped enumerators stay in the residue with their reason; `behavior.dynamic` (strace/bcc/dtrace/fs_usage/eslogger/log stream) is `skipped-observable` per protocol §4.4.
* **Bounded output.** Per-file cap 8 MB (truncate marker), `systemd-analyze dump` 5 MB, `ioreg -l -w0` / `system_profiler` 6 MB, `lsof +D` and `log show` head-limited, per-command `timeout` (default 60 s, 90–240 s for dpkg -V, system_profiler, getcap/find, systemd-analyze security). Sizes are recorded in `SURFACE-run.json` and per-file meta.
* **Redaction** (reuses the `vmsanitize` rule — credential material is never stored): `E-138` is rewritten to a hash-only dump (`/etc/shadow` → `user:$6$<hash>`, locked → `user:!`), private-key blocks are masked in any output, and `secretlines` (`password|token|secret|api_key|credential…=value`) is applied to cloud-init metadata and the defaults export. macOS `E-415` exports every domain of `defaults domains` with a per-domain timeout, **skips 61 domains by name** (credential-like: keychain/security/account/Safari/mail/…), caps at 6 MB and records how many it exported. Masks are counted in `meta.redacted`.
* **Two runners.** VM: one generated `sh` script per class (`sudo -n` for the catalogue's root-gated enumerators, `timeout -k 5 N`), tar-pulled; **elevate-on-permission**: a non-root enumerator the guest refuses is retried once as root and flagged `elevated` (3 on ubuntu: `dmesg`, `pvs`, `aa-status --verbose`). macOS host: local `sh -c` per enumerator, **no sudo** — root-gated enumerators are recorded as residue with the command, and a tool-presence sweep annotates whether the binary exists.
* **Universe census.** A per-class table names the one enumerator that sizes the universe and how it is counted (`rows`, `deviceP` udev blocks, `rules`, `efivars` GUIDs, `lsblk` JSON tree, `passwdgroup` field-count, `ifname`, `routes`, `sslisten`, `pkaction` blocks, `lastint`/`firstint`, `commalist` domains). Attributional (`A`) classes carry "no enumerable universe" and the catalogue's source text.
* **Storage** (protocol §7): `data/system/<snapshot>/surface/<class>/raw/<E-id>.{out,err,rc,meta.json}` + `<class>/census.json diff.json negatives.json` + `_negatives/raw/N-xxxx.*` + `SURFACE-{census,diff,negatives,run}.json` (+ `ROOT-GATED.json` on macOS).

## 3. ubuntu-26.04 (systemd group) — the full 51-class census

Totals: 51 classes · 5 absent-mode (the macOS-only classes) · 45 with capture · 36 universes measured · 318 class-enumerator pairs, 232 ok · 4.2 MB / 108,905 rows · residue 107 (22 gap + 85 checked-absent) · negatives 137 · surface dir 10 MB (424 raw outputs).

| # | class | mode | before | universe | captured | residue | negatives |
|---|---|---|---|---|---|---|---|
| 1 | `init.services` | E | partial | 449 unit files | 20 enums / 60,294 rows | 5 | 4 |
| 2 | `init.config-layers` | E | partial | 32 delta rows | 4 / 185 | 1 | 1 |
| 3 | `kernel.knobs` | E | partial | 1,241 `/proc/sys` files | 9 / 5,176 | 1 | 1 |
| 4 | `kernel.modules` | E | partial | 8,543 `.ko*` | 5 / 10,022 | 2 | 1 |
| 5 | `kernel.interfaces` | E | partial | 46 `/proc` entries | 2 / 352 | 0 | 0 |
| 6 | `devices.inventory` | E | partial | 351 udev devices | 15 / 7,340 | 3 | 2 |
| 7 | `devices.udev` | E | partial | 116 rule files | 4 / 5,883 | 0 | 0 |
| 8 | `devices.firmware` | A | partial | 31 EFI vars | 5 / 436 | 1 | 1 |
| 9 | `storage.mounts` | E | partial | 8 mounts | 4 / 323 | 1 | 3 |
| 10 | `storage.block` | E | partial | 8 block devices | 11 / 689 | 6 | 7 |
| 11 | `storage.attributes` | A | **none** | — (attributable) | 1 / 768 | 1 | 3 |
| 12 | `boot.chain` | E | partial | 20 boot entries | 7 / 221 | 6 | 7 |
| 13 | `boot.trust` | A | partial | — | 3 / 108 | 1 | 2 |
| 14 | `identity.accounts` | E | partial | 94 accounts (32 users + 62 groups) | 5 / 821 | 0 | 1 |
| 15 | `identity.authn` | E | partial | 208 `sshd -T` options | 6 / 473 | 1 | 2 |
| 16 | `identity.directory` | A | partial | 17 nsswitch rows | 2 / 120 | 1 | 4 |
| 17 | `identity.privilege` | E | **none** | 223 polkit actions | 3 / 2,381 | 1 | 0 |
| 18 | `policy.mac` | A | **none** | 177 apparmor profiles | 4 / 380 | 2 | 3 |
| 19 | `policy.firewall` | E | **none** | 47 nft ruleset rows | 4 / 386 | 1 | 2 |
| 20 | `policy.consent` | X | partial | — absent (macOS-only) | 0 | 0 | 1 |
| 21 | `policy.audit-integrity` | A | **none** | — | 3 / 2 | 8 | 11 |
| 22 | `network.interfaces` | E | partial | 6 links | 7 / 107 | 3 | 4 |
| 23 | `network.addressing` | E | partial | 29 routes | 11 / 314 | 0 | 0 |
| 24 | `network.listeners` | E | partial | 37 listening sockets | 2 / 53 | 0 | 0 |
| 25 | `network.config-sources` | A | partial | — | 4 / 11 | 4 | 3 |
| 26 | `runtime.processes` | E | partial | 148 processes | 3 / 247 | 0 | 0 |
| 27 | `runtime.limits` | E | **none** | 98 limit rows | 7 / 1,047 | 0 | 0 |
| 28 | `runtime.sessions` | E | **none** | 84 session rows | 3 / 111 | 0 | 0 |
| 29 | `scheduling.jobs` | E | partial | 24 cron rows | 3 / 40 | 2 | 4 |
| 30 | `logging.config` | E | partial | 45 `/var/log` entries | 5 / 345 | 1 | 0 |
| 31 | `diagnostics.capture` | A | partial | — | 2 / 40 | 3 | 2 |
| 32 | `locale.time-input` | E | partial | 8 timedatectl rows | 7 / 2,629 | 1 | 2 |
| 33 | `env.defaults` | E | partial | 108 env rows | 9 / 1,112 | 2 | 2 |
| 34 | `registry.format` | E | partial | 349 alternatives selections | 10 / 3,446 | 4 | 3 |
| 35 | `registry.declarative` | E | **none** | 320 drop-in rows | 3 / 639 | 0 | 1 |
| 36 | `registry.subsystems` | A | **none** | — | 2 / 4 | 5 | 12 |
| 37 | `packages.installed` | E | partial | 738 packages | 5 / 879 | 7 | 4 |
| 38 | `packages.sources` | E | partial | 328 apt rows | 2 / 382 | 8 | 9 |
| 39 | `image.generations` | A | **none** | — | 1 / 3 | 4 | 5 |
| 40 | `update.channel` | A | **none** | 32 rows | 1 / 33 | 2 | 2 |
| 41 | `cloud.provisioning` | A | **none** | 132 cloud rows | 4 / 278 | 0 | 0 |
| 42 | `crypto.trust` | E | **none** | 161 CA anchors | 10 / 316 | 2 | 2 |
| 43 | `virt.containers` | A | **none** | 32 virt-type rows | 3 / 178 | 6 | 9 |
| 44 | `virt.machines` | E | partial | 203 cpu/mem rows | 5 / 273 | 1 | 1 |
| 45 | `power.policy` | A | partial | — | 4 / 6 | 3 | 6 |
| 46 | `macos.defaults` | X | partial | — absent | 0 | 0 | 1 |
| 47 | `macos.ioreg-profile` | X | **none** | — absent | 0 | 0 | 1 |
| 48 | `macos.mdm` | X | **none** | — absent | 0 | 0 | 1 |
| 49 | `macos.platform-tools` | X | partial | — absent | 0 | 0 | 4 |
| 50 | `policy.posture` | D | **none** | derived | 2 / 52 | 4 | 3 |
| 51 | `behavior.dynamic` | O | **none** | observable (deferred) | 0 | 2 | 0 |

Universe evidence is in `SURFACE-census.json` per class (`E-001 → 449 (rows)`, `E-071 → 351 (deviceP)`, `E-164 → 223 (pkaction)`, `E-094 → 8 (lsblk)` …).

### 3.1 Residue with reasons (ubuntu, 107 entries: 22 gaps + 85 checked-absent)

| reason | n | what it is |
|---|---|---|
| `skipped-placeholder` | 7 | catalogue commands with an uninstantiable placeholder: `rc-service <svc> status`, `apk info -L <pkg>`, `rpm -qc <pkg>`, `pacman -Qi <pkg>`, `nix eval …<host>…` — cross-family enumerators that landed in the ubuntu list |
| `partial-permission` | 9 | captured, but one path in the command was root-only: `/sys/module/virtio_mmio/parameters/device`, `/boot/efi`, `/etc/netplan/50-cloud-init.yaml`, `/var/log/private`, `/etc/polkit-1/rules.d`, dmsetup, `ls /dev/tpm*` |
| `skipped-observable` | 2 | `behavior.dynamic` (strace -p, opensnoop/execsnoop) — deferred §4.4 |
| `skipped-derived` | 2 | `policy.posture` tools (lynis, oscap) — derived class; presence-checked as absent |
| `skipped-mutating` | 1 | `sos report --batch` (writes a bundle) |
| `skipped-denylist` | 1 | `lynis --check-all` (deny list) |
| `skipped-root` | 0 | — the VM has passwordless sudo, so nothing was root-gated |
| `tool-absent` | 41 | checked absent: OpenRC `rc-*` commands, `sos`, `lynis`, `oscap`, `auditctl`, `getenforce`, `polkitctl`, `lxd`/`docker`/`podman`/`virsh`, `cupsd`, `postconf`, `nginx`, `apachectl`, `tuned-adm`, `powerprofilesctl`, `tlp-stat`, `machinectl`, `systool` … (negative claim each) |
| `absent-file` | 32 | checked absent: `/etc/kernel/cmdline`, `/etc/mkinitcpio.conf`, `/etc/audit/rules.d`, `/etc/ntp.conf`, `/etc/krb5.conf.d`, `/etc/aliases`, `/etc/apt/sources.list.d/*` extras, `/etc/chat*` … |
| `empty` | 12 | checked, empty set: `btrfs`/`xfs_info` on ext4 root, `lsinitramfs` (absent tool masked by a pipe), `dpkg -V` (no divergent conffiles — a real finding), `tuned-adm`/`cpupower`, `coredumpctl` (none) |

### 3.2 What the 18 uncovered classes hold now

| class | ubuntu enums / rows | macOS enums / rows |
|---|---|---|
| `storage.attributes` | 1 / 768 (`lsattr -R /etc`, ACL/xattr tools absent → negative) | 4 / 510 |
| `identity.privilege` | 3 / 2,381 (`getcap -r /`, setuid/setgid find, 223 polkit actions + rules) | 1 / 39 |
| `policy.mac` | 4 / 380 (LSM list, lockdown, AppArmor on, 177 profiles, aa-status json) | 1 / 0 (class absent → negative) |
| `policy.firewall` | 4 / 386 (nft ruleset 47 rows, iptables-save, ufw verbose, `/etc/nftables.conf`) | 0 — root-gated |
| `policy.audit-integrity` | 3 / 2 (audit rules dir absent, `dpkg -V` clean, debsums absent) | 1 / 68 (`audit_control` sets) |
| `runtime.limits` | 7 / 1,047 (ulimits, cgroup tree, `lsns`, caps/seccomp, limits.conf) | 1 / 20 |
| `runtime.sessions` | 3 / 111 (loginctl users/sessions/seats, who/last) | 7 / 2,736 (who/last/w/lsappinfo/gui) |
| `registry.declarative` | 3 / 639 (tmpfiles.d, sysusers.d, sysctl.d, modules-load.d, binfmt.d, modprobe.d) | 0 — absent (class X) |
| `registry.subsystems` | 2 / 4 (cups/mail/web/snmp presence checks → all absent except dbus) | 3 / 450 (CUPS live) |
| `image.generations` | 1 / 3 (no ostree/snapper → negative) | 1 / 41 (APFS snapshots) |
| `update.channel` | 1 / 33 (`release-upgrades`, os-release, `do-release-upgrade -c`) | 4 / 155 (`softwareupdate --history`) |
| `cloud.provisioning` | 4 / 278 (cloud-init status json, instance-data, `/etc/cloud`, datasource) | 0 — n/a (X) |
| `crypto.trust` | 10 / 316 (161 CA anchors, keyrings, ssh host key fingerprints, gpg keys) | 3 / 14 (148 root certs, keychains) |
| `virt.containers` | 3 / 178 (detect-virt, machinectl/nspawn, docker/podman/lxc presence → absent) | 0 — 3 negatives |
| `macos.ioreg-profile` | — (X) | **11 / 52,702** (system_profiler all types, ioreg trees, 52 data types) |
| `macos.mdm` | — (X) | 0 / 0 — 4 root-gated, enrollment negative (`MDM enrollment: No`) |
| `policy.posture` | 2 / 52 (systemd-analyze security) | 0 — derived, no enumerator |
| `behavior.dynamic` | 0 — deferred (§4.4) | 0 — 5 skipped-observable |

### 3.3 Paired diffs (two enumerators, one set)

| class | pair | a | b | a∖b | b∖a |
|---|---|---|---|---|---|
| `init.services` | unit files (E-001) vs loaded units (E-002) | 449 | 491 | **142** unit files never loaded (static/template/never-started) | **184** runtime objects with no unit file (device/sysfs, `init.scope`, instances, generated) |
| `kernel.knobs` | `sysctl -aN` names vs `/proc/sys` files | 1,218 | 1,241 | 0 | **23** `/proc/sys` files sysctl does not name |
| `kernel.modules` | loaded (lsmod) vs available `.ko` | 61 | 8,543 | 0 | 8,482 |
| `storage.mounts` | findmnt targets vs mountinfo mount points | 7 | 38 | 0 | 31 (mountinfo includes binfmt_misc, cgroup2, … bind/overlay entries) |
| `storage.block` | blkid vs lsblk | 7 | 8 | 0 | 1 (loop0 has no blkid) |
| `identity.accounts` | getent passwd vs `/etc/passwd` | 32 | 32 | 0 | 0 (NSS == files: no sss/ldap) |
| `registry.format` | `update-alternatives` selections vs `/var/lib/dpkg/alternatives` | 39 | 78 | 1 (`awk` master without a selection) | 40 (masters/slaves not listed as selections) |

### 3.4 Negatives (ubuntu, 137)

* **52 curated feature checks** observed absent, each with its command (e.g. `N-001` `test -d /sys/fs/selinux` → absent; `N-051 ufw` absent, `N-052 firewall-cmd` absent; `N-005 auditctl` absent; `N-011 /dev/tpm0` absent; `N-070 power_supply` absent; `N-065 docker.sock` absent; `N-075 cupsd` absent; `N-085 ostree` absent; `N-101..111` the macOS tools absent). 54 checks observed **present** (apparmor on + 177 profiles, IMA policy, efivars 31, mokutil, polkit 223, nft+iptables+ufw binaries, netplan, polkit, cloud-init, journald, rsyslogd, chronyd, timedatectl/localectl, binfmt_misc, tmpfiles.d/sysctl.d/modules-load.d/binfmt.d …).
* **41 tool-absent**, **32 file-absent**, **12 checked-empty** — from the enumerator runs themselves (each anchored to its `.err`/`.out`).
* Notable positives that contradict the 2-R64 "no capture" assumption: the VM has an **nftables ruleset** (Lima's nat `LIMADNS` chain + an `inet lxd` table, 47 rows), AppArmor is **enforcing with 177 profiles**, efivars and TPM exist, and `dpkg -V` is **clean** (no modified files). These are exactly the surfaces the 9 snapshot areas never looked at.

## 4. macOS-27.3 (host, no sudo) — pilot

Totals: 51 classes (5 absent-mode = the Linux-only classes), **39 with capture**, 34 universes measured, 258 class-enumerator pairs, 179 ok · 18.2 MB / 211,325 rows · surface dir 22 MB (300 raw outputs) · residue 84 (79 gap: **60 root-gated**, 4 placeholder, 2 skipped-interactive, 2 partial-permission, 4 mutating, 1 no-enumerators, 1 denylist, 4 observable, 1 `skipped-sensitive-domains` (61 of 453 defaults domains not exported); + 5 checked-absent) · negatives 16.

Highlights against the 2-R64 baseline (before → now): `macos.defaults` 453 domains counted, **392 domains exported** (1.69 MB, 43,747 lines, 61 skipped by the credential-name rule, recorded as residue), `defaults read -g`; `macos.ioreg-profile` **52 data types** (system_profiler -listDataTypes), ioreg `-l -w0` and 10 more subtrees → 52,702 rows; `init.services` `launchctl print system` 1,580 rows + list + disabled + gui/user domains; `kernel.knobs` 2,041 sysctl rows; `devices.inventory` 52 data types / 56k rows; `storage.block` diskutil list/info -all/apfs 2,682 rows; `identity.accounts` dscl 496 rows (166 users + groups), `sshd -T`, `sudo -n -l`; `crypto.trust` 148 root certificates; `packages.installed` 36 receipts; `scheduling.jobs` 8 StartCalendarInterval jobs; `diagnostics.capture` 3,757 DiagnosticReports entries; `power.policy` pmset -g/-g custom/-g batter…; `policy.consent` SIP on, Gatekeeper status, codesign, systemextensionsctl; `policy.audit-integrity` audit_control sets; `update.channel` softwareupdate --history.

**Root-gated residue (60)** — the macOS pilot has no sudo. `ROOT-GATED.json` lists every one with class, command, binary and whether the binary exists: `sfltool dumpbtm` (E-040/262/427), `pfctl -s rules/info/tables/anchors` (E-192/193/226), `socketfilterfw` (E-191/433), `profiles show/list` (E-194/426), `spctl --list` (E-185), TCC.db sqlite (E-187), `fdesetup status/list` (E-112/429), `kmutil showloaded/list-collections/inspect` (E-063…066), `bputil -d/-l` (E-131), `log config --status` (E-196/271), `tmutil isexcluded`, `systemsetup -get*` (E-286/291/430), `sysadminctl`, `security dump-keychain`, `audit -n`, `installer -pkg`, `sysdiagnose`, `spindump`, `powermetrics`, `crontab -l`, `launchctl` plist dirs. Every one is a **single `--root` switch away** (a future `surface_probe.py --sudo` run in a normal terminal).

Negatives on macOS (16): selinux/apparmor/tpm/efivars absent (class absent), `docker.sock`/podman absent, `cupsd` binary absent (CUPS via launchd only), `profiles` enrollment **No**, FileVault **Off**, SIP **enabled** (present), Time Machine destinations present, brew present, mas present, `sudoers` not readable without root, 1 checked-empty.

Universe counts worth recording: launchctl `print system` **1,580 rows**, sysctl 2,041, 52 profiler data types, 453 defaults domains, 148 root certificates, 36 receipts, 8 launchd calendar jobs, 9 APFS snapshot/candidate rows. Placeholders left unresolved on macOS (4): `dscl . -read /Users/<name>` group reads, `plutil -p <plist>` (E-039 and E-066 were instantiated, the remainder are in `skipped-placeholder`).

## 5. Claims

`claims/migrate_surface.py` (source `surface`, release `2026-12-26`, tier T2 for state, T3 for files, licence `host-observation (T2/T3 system surface probe; factual state, NOASSERTION)`):

| claim | subject | predicate / vtype | tier | n |
|---|---|---|---|---|
| census record per class | `system:<family>:class/<class>` | `has_field(field=surface_census)` record | T2 | 102 (51 × 2) |
| raw enumerator capture | `system:<family>:surface/<class>/<E-id>` | `has_field(field=surface_file)` record (path, bytes, lines, sha256 anchor, rc, status, cmd) | T3 | 724 |
| negative (checked absent) | `system:<family>:absent/<class>/<id>` | `has_field(field=surface_negative)` **value absent (null)**, command + kind in qualifiers | T2 | 153 |

Ledger changes: `claimlib.py` gained the `system` subject class (`system:<family>:<rest>`, protocol 33 §7) and the `surface` licence; `parity.py` gained `parity_surface()`; `run_all.py` runs the surface migrator and includes the store (7 stores / 9 sources).

Verified: migrator re-run → **added 0, duplicates 979** (idempotent); `claims/cli.py validate` → 1,713,420 claims, **0 schema errors, 0 missing/sha-bad anchors**; `claims/parity.py --stores surface` → **census 102/102, files 724/724, negatives 153/153, mismatch 0, counts_ok true**.

## 6. Verification

* **Sample re-read** (`SURFACE-run.json.verify_sample`): 16 raw files on ubuntu and 14 on macOS re-read from disk — byte count and line count equal the meta record, sha256 recorded: **16/16 and 14/14 ok**. No file was truncated (0 `truncated` flags).
* Sizes: ubuntu surface 10 MB (4.2 MB captured; largest `systemd-analyze dump` 2.1 MB, available-module list 644 KB, udev export-db 117 KB, list-units 89 KB); macOS 22 MB (18.2 MB captured; `ioreg -l -w0` 4.2 MB, `defaults export` 1.7 MB, `ioreg IODeviceTree` 1.1 MB, `system_profiler` 13 types 18 KB / 611 lines). Nothing reached the 8 MB cap; no file was truncated.
* Nothing was installed: absent tools are recorded as negatives (`tool-absent`), not installed.

## 7. Limitations

* `systemd-analyze security --offline=yes -H` and `lynis`/`oscap` are not run (derived class; presence-checked absent on ubuntu).
* macOS has no root in this pilot: 60 enumerators are residue (`ROOT-GATED.json`), including the whole pf/application-firewall, TCC.db, BTM and profiles payload surface.
* `defaults` export skips 61 credential-like domains by name (recorded as residue `skipped-sensitive-domains`); it is a policy choice, not a tool limit.
* Placeholder commands remain for 7 (ubuntu) / 4 (macOS) enumerators — cross-family commands in the catalogue's ubuntu list (`rc-service`, `apk`, `rpm`, `pacman`, `nix`) and `dscl` group reads on macOS. A small `PLACEHOLDER` table could instantiate most of them (batch b + 1).
* Pipes mask exit codes for a handful of commands (`lsinitramfs … | head` → `empty` even if the tool is absent); classified `empty` (checked) rather than `tool-absent`. Recorded as such; no claim overstates them.
* `bash`-only constructs are avoided; all guest scripts are POSIX `sh`. The macOS host probe inherits the host's locale (`LC_ALL=C` forced).

## 8. Batch b

`python3 harvest/vm/surface_probe.py --family <id> --snapshot <snap>` for the other 7 VMs (debian-13, fedora-45, arch, opensuse-tumbleweed, nixos-26.11, gentoo, alpine-3.24) — the ubuntu run took **≈2 min** end to end (51 classes, 232 pairs; 93 s summed per-class), macOS ≈4 min (system_profiler, ioreg), so the 7 VMs are ~10–15 min total. Per family group: `systemd` reuse the ubuntu universes table; `openrc` (gentoo/alpine) need `UNIVERSE` for rc-update/rc-status universes and `apk`/`emerge` package counts; `nixos` needs the declared-system universes (`nix eval`, generations, store) — those are catalogue additions, not probe changes. Then `claims/migrate_surface.py` once (it reads every snapshot with a `surface/` dir).

## 9. Files

| file | role |
|---|---|
| `harvest/vm/surface_probe.py` | the probe (catalogue reader, expansion/deny, VM + local runners, census, pairs, negatives, verify sample) |
| `claims/migrate_surface.py` | surface → claims (census T2, files T3, negatives absent T2) |
| `claims/claimlib.py`, `claims/parity.py`, `claims/run_all.py` | `system` subject class + `surface` licence; `parity_surface()`; wiring |
| `data/system/ubuntu-26.04-arm64-2026-12-26/surface/` | 51 classes + `_negatives` + `SURFACE-{census,diff,negatives,run}.json` (10 MB) |
| `data/system/macos-27.3-arm64-2026-12-25/surface/` | same + `ROOT-GATED.json` (22 MB) |
| `data/claims/surface/2026-12-26.jsonl` | 979 claims (git-ignored, listed for completeness) |
