# 33 — System Surface Acquisition & Exhaustiveness Protocol (draft v0.1)

Status: **draft v0.1 (round 24)**, owner-directed 2026-12-26. Companion to `25` (config state),
`28` (claims), `31` (capabilities), `32` (VM pipeline). Extends the system layer of `22`.

## 1. Aim — the acquisition surface

The **system landscape** is not one list of keys: it is the full spectrum of attributes a
family's OS exposes, across classes, discovered in different ways, and we want an
**exhaustive acquisition surface** for it. The deliverable is a map with coverage evidence,
not a sample of enumerator outputs. Two halves, in this order:

1. **Research** — the full-spectrum taxonomy: which classes exist, which OS interface
   (enumerator / declaration / file) exposes each, what the cross-OS counterparts are.
2. **Probe** — the catalogue executed against every family (8 VM + macOS host) with a
   universe census: what exists → what we captured → what remains → what is absent.

Only after the map does the project fix abstraction levels, commonality boundaries and
correspondences ("the equivalences are ours", §5).

## 2. Surface classes (the full spectrum; provisional until the research round confirms it)

| Class | What it covers | Families |
|---|---|---|
| init & services | unit/service universe, states, enablement, unit types (service/socket/timer/target/mount/automount/swap/path/scope/slice), generators, presets, masks, drop-ins; launchd jobs from every domain (system, global agents, user) | all |
| kernel | version, cmdline, release, modules + params, sysctl/`/proc/sys` universe (not only values — the *set*), sysfs trees, `/proc` interface files, dmesg/boot log, livepatch, kexec | Linux; sysctl/kexts on macOS |
| devices & hardware | `/dev`, block devices, udev rules/data/db, `/sys/class`, `/sys/bus`, PCI/USB, DMI, device-tree, CPU/memory (`cpuinfo`, `meminfo`), firmware/EFI | all |
| storage & filesystems | mounts, `fstab`/autofs, swap, LVM/LUKS, filesystem features/types, quotas, inode/block layout, snapshots, xattrs/ACLs | all |
| boot chain | bootloader config, ESP/EFI vars, initramfs, secure boot, measured boot, boot entries | all |
| identity & auth | users/groups (hash-only), `login.defs`, PAM (services/modules/config), sudoers, shells, sshd effective config, host keys, kerberos/ipa where present | all |
| policy & security | SELinux, AppArmor, audit rules, polkit, firewall rules (nftables/iptables/pf), TCC, Gatekeeper, `csrutil`, quarantine xattr | all |
| network | interfaces, addresses, routes, neighbours, DNS resolver config, hosts/hostname, NTP, sockets/listeners (`ss`), bridging, VLANs, network profiles | all |
| runtime state | process table, open files/sockets, cgroups, namespaces, limits/ulimits, capabilities (`getcap`), setuid/setgid list, load, uptime, memory pressure | all |
| scheduling | cron, at, anacron, systemd timers, launchd calendar/interval jobs, periodic | all |
| logging | journald config + disk usage, rsyslog/syslog config, `/var/log` layout, rate limits | all |
| time, locale, input | timezone, NTP source, locale set, keymaps, console/vconsole, calendars | all |
| environment defaults | `/etc/environment`, `/etc/profile.d`, `/etc/skel`, `/etc/shells`, login/config env of init, `launchctl getenv`/launchd env | all |
| format registries & alternatives | `update-alternatives`/`alternatives`, MIME/magic, `binfmt_misc`, `ld.so.conf`, pkg-config roots | Linux |
| macOS surface | `defaults` domains, `launchctl print system`, `ioreg`, `system_profiler`, `pmset`, `softwareupdate --history`, `spctl`, `csrutil`, `nvram`, `scutil` | macOS |
| package state | installed DB, repo universe, manager config, caches | all |

The research round refines this table (adds classes, names every enumerator, records what
has no enumerator, and states per-class cross-OS counterparts).

## 3. Discovery modes

- **enumerable** — the OS has an enumerator (a command / proc file / API) that lists the universe;
- **attributable** — the universe is declared in documentation/man/code (the class exists, we
  can enumerate the *names* and read the values);
- **observable** — only visible through behaviour (protocol 30: strace, dtrace, opensnoop);
- **derived** — computed from other claims (effective value, precedence);
- **absent** — checked and not present (a negative claim; `value: absent` in protocol 28).

Every class in the map names its mode per family.

## 4. Exhaustiveness — the proof, not the claim

The probe fails if any of these is missing:
1. **Universe census** — for each class: the enumerable universe count and its source
   (`/proc/sys` entries vs `sysctl -a` rows; unit files on disk vs `list-unit-files`;
   package `%config` files vs `/etc` captured; `man -k` section 5/8 index; `defaults domains`
   vs documented domains; `/sys/class` count; etc.).
2. **Coverage diff** — universe vs what the capture holds → residue list (gaps become
   tasks, not silences).
3. **Negative claims** — every class checked-and-absent is recorded (`checked`, `absent`),
   so "is there anything else?" has an answer.
4. **Mode declared** — no class without a mode (§3); `observable` classes are listed as
   deferred, not omitted.

## 5. Cross-OS correspondence (after the map)

Linux ↔ macOS correspondence is a claim, not an identity: `equivalent_to` (full | partial,
with the delta) and `capability` (protocol 31) — services (systemd unit ↔ launchd plist ↔
OpenRC script), knobs (sysctl ↔ `defaults`/`sysctl`), firewalling (nftables ↔ pf),
identity (`passwd`/`group` ↔ dscl), storage (`lsblk`/`mount` ↔ `diskutil`), scheduling (cron/
timers ↔ launchd intervals), boot, etc. The correspondence is **ours to state and to map** —
at capability level (protocol 31) and at routine level (protocol 29): e.g. a `restart daemon`
routine resolves to `stop`+`start` of the family's service object (systemctl / launchctl /
rc-service), the equivalence held as curated T5 claim with a partial/full flag. No merge of
subject ids — only claims.

## 6. Order of work (queued)

1. **Research round** — full-spectrum taxonomy per family: classes, enumerators, counterparts,
   sources (deep-fanout web + the OS's own docs in our corpus); output = the catalogue.
2. **Probe** — the catalogue executed in all nine families: universe census, diff, negatives,
   the deferred dynamic/policy/storage/boot surfaces dumped into the VM snapshot system layer
   (extending protocol 25's areas) and claims (28).
3. **Correspondence map** — derived from the catalogue + probe evidence; claims only.
4. **Capabilities / routines** — later (protocol 31/29): "restart daemon" etc. built from the
   map, not before it.

## 7. Storage

`data/system/<family>/surface/<class>/...` (universe, capture, diff, negatives) + claims
(`capability:*`, `system:*` subjects); the VM snapshots' `os/system` gains the missing areas.
Run through the VM pipeline (protocol 32): same pin, same VMs, no reinstall.
