# macOS preferences and system attributes, with Linux equivalents (round 12 research)

Probes 2026-12-22: macOS 27.3 (26C62), M1 `Macmini9,1`, 16 GB; Linux in `debian:trixie` (6.8.0-155,
util-linux 2.41.5). Raw: `data/defaults-*`, `data/system_profiler-*`.

## defaults (measured)

- `defaults domains`: **439**, 12.9 KB, **0.149 s**; includes non-plist names (`.GlobalPreferences_m`)
  — not a catalogue of plists.
- `defaults read -g`: **48** top-level keys, **0.018 s**, 1 date. `export -g -` XML 0.015 s;
  `plutil -convert json` **fails** on the date. Dock: 13 top keys, 46,901 B XML, `persistent-apps`
  46 URLs; JSON fails on data `book`.
- On disk: **374** `~/Library/Preferences/*.plist`, **28** `ByHost/`, **50** `/Library/Preferences`.
- Top-level keys only: `defaults read dom Nested.Alpha` → "Could not find key"; `-dict-add` on the
  parent works.

## cfprefsd and the write (D8 refined)

- `cfprefsd(8)` (man, 2011-10-25): preferences server; users must not run it. `defaults(1)`: a running
  app does not see the change and "might even overwrite" it (V34).
- `defaults write` created a binary, 0600, 61 B plist **immediately**; `defaults delete dom` left a
  **42 B empty plist**. `export/import` = XML snapshot / whole-domain restore.
- A direct binary rewrite of an idle domain was seen by the next `defaults read` and not overwritten
  (2 s): cfprefsd is not uniformly blind on 27.3 — nuance to V34, not licence to edit files. Keep D8:
  read the file, write via `defaults`.
- `killall cfprefsd` (Apple forum, V34) not run, not offered. Type flags: `-string -int -float
  -bool -date -data -array -array-add -dict -dict-add`.

## Layers of a domain

- user: `~/Library/Preferences/<d>.plist` (374).
- byhost: `…/ByHost/<d>.<UUID>.plist` (28; controlcenter, screensaver), `-currentHost`.
- system: `/Library/Preferences/<d>.plist` (50; loginwindow), `…/SystemConfiguration/com.apple.smb.server`,
  `com.apple.SoftwareUpdate` — root.
- managed: `/Library/Managed Preferences/<d>.plist`, per user `…/<user>/<d>.plist` (host: only
  `_mbsetupuser/`, `complete.plist` 859 B + one domain).

Managed is 644 root:wheel and overrides user → `E_MANAGED` on write. Host not enrolled (DEP No, MDM
No); `SPConfigurationProfileDataType` 0.41 s, 0 records.

## nix-darwin `system.defaults` (fetched 2026-12-22)

`modules/system/defaults/` has **23** modules. `defaults-write.nix` emits `defaults write <domain>
'<key>' '<generators.toPlist value>'`; user domains run as `launchctl asuser <uid> sudo
--user=<user> -- defaults write …`, system ones (loginwindow, smb, SoftwareUpdate,
`CustomSystemPreferences`) directly. Literals: `-g`, `.GlobalPreferences`, `com.apple.dock` (drops
`expose-group-by-app`), controlcenter → ByHost path; trackpad/mouse go to **two** domains each.
`mkOption` counts: NSGlobalDomain 55, dock 44, trackpad 22, finder 20, WindowManager 12, loginwindow
12, clock 8, screencapture 7, ActivityMonitor 5, universalaccess 5, desktopservices/screensaver/smb/
GlobalPreferences 2 each, LaunchServices/magicmouse/spaces 1; `alf`, `controlcenter`, `hitoolbox`,
`iCal` declare attrsets only. `CustomUserPreferences`/`CustomSystemPreferences`: freeform domain→keys,
values bool/int/float/str/path/subattrs/list — no date/data. Writer inventory (V228) and drift
source, not an introspection source.

## `system_profiler -detailLevel full -json`

`-listDataTypes` prints **51**; the round's list matches except: no `SPVolumesDataType` →
`SPStorageDataType`, `SPNetworkVolumeDataType`; no `SPAccessibilityDataType` →
`SPUniversalAccessDataType`; `SPUSBDataType` is unlisted but requestable, **empty `[]` (30 B) on this
Mac mini**; `SPUSBHostDataType` is listed. `-detailLevel` does not restrict reporters: mini and basic
run the same set.

| Invocation | s | Size / records |
|---|---|---|
| `-detailLevel full -json` | **28.77** | 8.86 MB |
| `-detailLevel mini` / `basic` | 8.20 / 8.40 | — |
| `SPFontsDataType` | **23.45** | 4.53 MB, 2,537 |
| `SPAirPortDataType` | **7.4** cold / 0.81 warm | 5.8 KB |
| `SPApplicationsDataType` | 2.17 | 374 |
| `SPThunderboltDataType` | 0.93 | 2 |
| `SPExtensionsDataType` | 0.58 | 269 KB, 389 |
| `SPStorageDataType` | 0.49 | 16 |
| `SPConfigurationProfileDataType` | 0.41 | 0 |
| all other per-type calls | 0.10–0.26 | 1–5 records |

Others (s): Hardware 0.22, Software 0.18, Power 0.14, Displays 0.24, Network 0.18, Memory 0.24, PCI
0.10, International 0.22, SecureElement 0.21, UniversalAccess 0.20.

Shape: `{"<Type>":[…]}`; snake_case keys, `_name` tags, enum strings (`spdisplays_metal4`), numbers
as strings (`"16 GB"`). Key fields: hardware chip_type, machine_model, number_processors,
physical_memory, serial_number, platform_UUID; software os_version `macOS 27.3 (26C62)`,
kernel_version `Darwin 27.3.0`, boot_mode, uptime, system_integrity, secure_vm; power AC dict only —
**no battery section on a desktop** (cycle_count/max_capacity names UNVERIFIED here); displays
resolution/pixels/vendor-id/Metal/cores; network interface, MAC, IPv4/IPv6, DNS; international
locale, languages, country, metric; secure element se_os_version, se_fw, se_plt.

## IORegistry, power, thermals, sysctl

- `ioreg -l`: 4.31 MB, 33,363 lines, 0.23 s; `-r -c IOPMrootDomain -l`: 50 KB, 0.02 s, **no
  temperature keys**; `AppleSmartBattery` 1,969 B (desktop); IOHIDDevice 3; `ioreg -a` = plist.
- `pmset -g`: sleep 0, displaysleep 30, disksleep 10, powernap 1. `-g therm`: "No thermal warning
  level…"; `-g batt`: AC only; `-g cap`: capability list.
- `/usr/bin/powermetrics` exists (505,104 B, built 2026-12-11) and refuses non-root ("must be invoked
  as the superuser") — **not disabled**; output UNVERIFIED. `notifyutil -g
  com.apple.system.thermalpressurelevel` → 0; `thermalmonitord` running.
- No thermal sysctls. `machdep.cpu.brand_string` Apple M1, `hw.memsize` 17179869184, `hw.ncpu` 8,
  `hw.perflevel0/1.physicalcpu` 4/4, `kern.osversion` 26C62, `kern.boottime`, `hw.model`.
- **Thermal gap:** unprivileged "how are my thermals" has no numeric answer here; only root
  `powermetrics` or an SMC tool.

## Linux equivalents (measured in `debian:trixie`; unmeasured marked)

No `thermal_zone*` (only `cooling_device0–3`, type=Processor), no `hwmon`, no `power_supply` →
optional cells. DMI `product_name`/`sys_vendor` readable, `product_serial` root-only. aarch64
`/proc/cpuinfo` has no `model name`; `nproc` 4; `/proc/meminfo` <1 ms. `lscpu -J` **7 ms**, 2,950 B,
plain `-J` = `{field,data}` pairs only; `lscpu -J -e` adds `cpus[]` rows. `lsblk -J` **7 ms**, 1,702 B
(blockdevices, children, mountpoints); `-J -O` all columns. UNVERIFIED by execution (tools absent in
the image): `lsusb` text only → `/sys/bus/usb/devices`; `lspci -mm` lines, not JSON; `dmidecode`
root; `lsmod`, `fc-list`, `upower -d` text; `iw dev` (SSID may need root); `nmcli -t` (no JSON,
V248); bare-metal thermal `thermal_zone*/temp` (millidegrees), `hwmon/*/tempN_input`, `sensors -j`.
`ip -j addr|link|neigh` (V248); `os-release`, `uname -r`, `localectl`.

**JSON:** macOS `system_profiler -json`; `ioreg -a`/`defaults export` are plists; `sysctl`/`pmset`
text. Linux `lscpu -J[-e]`, `lsblk -J[-O]`, `ip -j`, `nft -j`, `sensors -j`; rest text/sysfs.

## Prior art (crates.io API 2026-12-22)

- `sysinfo` **0.40.5** (2026-11-30, 280M downloads): cpu/mem/disks/net/process/gpu; `Components`
  temperatures via IOHID; no fonts, USB, PCI, kexts, displays, secure element, locale. Base for
  `sys.cpu/mem`, not a facts collector.
- `iokit` **0.7.0** (2026-12-10, 2,731 downloads, safe bindings); `IOKit-sys` 0.1.5 (2018-04-25, FFI,
  1.44M downloads); `iohidmanager` 0.11.1 (2026-10-26).
- `battery` 0.7.8 **stale** (2020-11-01); `starship-battery` **0.12.0** (2026-12-19) for
  `sys.battery`. `macchina` 6.4.0 (2024-11-03) low activity. `fastfetch --format json` (MIT, 25.7k★)
  optional facts provider. osquery darwin: `system_profiler`, `kernel_extensions`, `power_sensors`;
  no `ioreg`.

## (a) Defaults domain design

Read: parse the plist natively (`plist` crate), merge managed > byhost > user > system, attach
facets `@source`(path, layer, mtime, hash), `@type`, `@set`, `@writer` (user | nix-darwin | mdm | app),
`@readonly`. Warm 15–20 ms per domain; enumerate directories, not `defaults domains`. Write:
`defaults write <domain> <key> -<type> <value>`, CAS on the domain hash from `defaults export`; a
nested dict is one whole-dict cell (`-dict-add`, CAS on parent); refuse managed/system, warn on
nix-darwin; undo = pre-image + `defaults import`. No direct plist edits, no `killall cfprefsd`, delete
keys not domains (empty plist remains). Cells: `config.defaults.<domain>.<key>`, top-level key only;
`-g` → `NSGlobalDomain`.

## (b) `sys.*` / `hw.*` cells (macOS / Linux)

| Cell | macOS | Linux | Cost | Permission |
|---|---|---|---|---|
| `sys.os.{name,version,build,kernel}` | SPSoftwareDataType 0.18 s / `sw_vers` | os-release, uname | low | none |
| `sys.boot.{uptime,mode}` | SPSoftwareDataType, `kern.boottime` | /proc/uptime | low | none |
| `sys.security.{sip,secure_vm}`; `hw.model/serial/udid/uuid` | SPSoftware/Hardware 0.22 s | mokutil, dmi/id | low | root: mokutil, DMI serial |
| `hw.cpu.{model,nproc,p,e}` | sysctl | /proc/cpuinfo, `lscpu -J -e` | low | none |
| `hw.mem.total`; `sys.mem.*` | sysctl hw.memsize; sysinfo | /proc/meminfo | low | none |
| `hw.gpu[]`, `hw.display[]`, `hw.pci[]` | SPDisplays 0.24 s, SPPCI 0.10 s | lspci -mm, /sys/class/drm | med | none |
| `hw.usb[]` | SPUSBDataType 0.16 s (empty here) | /sys/bus/usb/devices, lsusb | med | none |
| `hw.storage[]`, `sys.mount[]` | SPStorageDataType 0.49 s, df | `lsblk -J` | med | none |
| `hw.fonts.count/[]` | SPFontsDataType **23.45 s** | `fc-list \| wc -l` | very high | none |
| `sys.kext[]` | SPExtensionsDataType 0.58 s | /sys/module, lsmod | med | none |
| `hw.audio[]`, `hw.bluetooth[]` | SPAudio 0.26 s, SPBluetooth 0.16 s | /proc/asound, bluetoothctl (UNVERIFIED) | low | none |
| `sys.wifi.{ssid,channel,phy}` | SPAirPortDataType 0.81–7.4 s | iw dev, nmcli -t | high | SSID may need Location (UNVERIFIED) |
| `sys.net.ifaces[]` | SPNetworkDataType 0.18 s | `ip -j addr` | low | none |
| `sys.locale.{lang,region,metric}` | SPInternationalDataType 0.22 s / `-g` | locale, localectl | low | none |
| `sys.power.{source,settings}`, `sys.battery.{charge,cycle,condition}` | pmset -g, SPPowerDataType 0.14 s, ioreg AppleSmartBattery | power_supply, upower -d | low | none |
| `sys.thermal.{pressure,zones[]}` | notifyutil, pmset -g therm, powermetrics | thermal_zone*, hwmon, sensors -j | med | root (powermetrics, some sensors) |
| `sys.secure_element.*` | SPSecureElementDataType 0.21 s | — | low | none |

## (c) Cheap vs expensive, refresh

| Class | Examples | TTL |
|---|---|---|
| micro (<20 ms) | sysctl, /proc, /sys, defaults read, pmset -g, notifyutil | counters 1–5 s; facts 1 h |
| tens of ms | `ioreg -c IOPMrootDomain` 0.02 s, defaults domains 0.15 s, per-type system_profiler 0.1–0.5 s | 5–60 min |
| heavy (0.5–7.5 s) | SPExtensions 0.58, SPApplications 2.17, SPAirPort 0.8–7.4 | 5 min / 5 min / 60 s, cached, off the prompt path |
| brutal (20 s+) | SPFonts 23.5, full 28.8, mini/basic ~8 | fonts 24 h or font-dir mtime; never full |

## (d) nix-darwin contributions

1. Writer inventory: declared `system.defaults.*` keys are `@writer = nix-darwin`, drift at the next
   `darwin-rebuild switch` (V228).
2. Shape precedent: `CustomUserPreferences.<domain>.<key>` mirrors `config.defaults.<domain>.<key>`;
   its value grammar (plist leaves minus date/data) is a safe typed subset.
3. Routing: 23 domains, two-domain writes (trackpad/mouse), ByHost controlcenter, `-g`, root
   loginwindow/smb paths.
4. Services, not facts: `launchd.daemons` 249 ids, `launchd.user.agents` (V229), `environment.etc`;
   no OS/hardware attributes.

Sources: `man defaults`, `man cfprefsd`; probes above; nix-darwin `modules/system/defaults*` (fetched
2026-12-22); sysinfo `component/arm.rs`; crates.io API; osquery `specs/darwin`; V34, V228, V229,
V248.