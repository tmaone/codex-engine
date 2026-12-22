# The `sys` root taxonomy: prior art, platform sources, proposed outline (round 13 research)

Probes 2026-12-22. macOS 27.3 (26C62), M1 `Macmini9,1`, 16 GB; Linux in a `debian:trixie`
container (pulled, probed, removed; kernel = host). Raw: `data/sys-taxonomy-probe.json`,
`data/system_profiler-types-probe.json`. `system_profiler` timings are from the round-12 annex
`macos-prefs-and-sys-attributes.md` (V287–V289).

## 1 Prior art

| Model | Version / date | Size | Shape that transfers |
|---|---|---|---|
| DMTF CIM Schema | **2.56.0**, 2026-01-21 (dmtf.org/standards/cim/schemas) | **1,648 class declarations** (eclipse-fennec/common.models #79, 2026-11-22) | Entity-per-class: `CIM_ComputerSystem`, `CIM_Processor`, `CIM_Memory`/`CIM_PhysicalMemory`, `CIM_StorageVolume`, `CIM_LogicalDevice`, `CIM_NetworkPort`, `CIM_ThermalZone`, `CIM_Battery`, `CIM_Chassis`, `CIM_BIOSElement`, `CIM_DiskDrive`, `CIM_TemperatureSensor`, `CIM_Fan`, `CIM_PowerSupply`. Sensors are **their own classes**, never fields on `Processor`. |
| DMTF Redfish | DSP0266 **1.25.0**, 2026-09-14 | `/schemas/v1` index fetched 2026-12-22: **7,167 JSON files, 331 unique resource schemas** | Collections under `/redfish/v1`: `Systems`, `Chassis`, `Managers`, `Storage`, `Thermal`, `Power`, `TelemetryService`, `Fabrics`; sub-collections `Systems/{id}/Processors`, `/Memory`, `/EthernetInterfaces`, `/Storage`, `/Bios`, `/SecureBoot`. One JSON schema per resource plus `@odata.id` links — the collection-and-link shape our cells need. `Thermal`/`Power` migrate to `ThermalSubsystem`/`PowerSubsystem` (release UNVERIFIED). |
| SNIA SMI-S | **1.8.0 rev 5**, 2020-03-23 (ISO/IEC 24775) | six books, ~40 profiles | CIM profiles for storage only (Array, Block Services, Disk Drive Lite, Server); no new grain. |
| SMBIOS / DMI | DSP0134 **3.10.0**, 2026-09-07 | **47 defined structures, types 0–46** (+126, 127); smbios-lib README 2026-02-13 | Typed records: 0 BIOS, 1 System, 2 Baseboard, 3 Chassis, 4 Processor, 7 Cache, 8 Port Connector, 9 Slots, 10 On Board Devices, 16 Memory Array, 17 Memory Device, 22 Portable Battery, 27 Cooling Device, 28 Temperature Probe, 39 Power Supply, 43 TPM, 45 Firmware Inventory. `dmidecode --type N|keyword` (`--list-types`; bios/system/baseboard/chassis/processor/memory/cache/connector/slot). Types 1/3/16/17 give vendor, chassis, DIMMs; serial/UUID **root-only**. |
| Windows WMI/CIM | `root\cimv2` Win32_ classes (count UNVERIFIED) | — | One flat namespace: `Win32_ComputerSystem` (manufacturer, model, TotalPhysicalMemory, UUID), `Win32_BIOS`, `Win32_BaseBoard`, `Win32_Processor`, `Win32_PhysicalMemory`, `Win32_DiskDrive`, `Win32_LogicalDisk`, `Win32_NetworkAdapter`, `Win32_VideoController`, `Win32_Battery`, `Win32_USBController`. `Win32_<Thing>` is exactly `<subdomain>.<collection>.<id>`. |

## 2 Linux ground truth (measured in `debian:trixie`)

- `/sys/class`: `block drm graphics hwmon net tty input leds backlight firmware power_supply thermal
  pci_bus scsi_host scsi_device scsi_disk scsi_generic dmi tpm hidraw watchdog rtc`; `sound`,
  `bluetooth`, `video4linux`, `mmc_host` exist only with the driver module. `/sys/bus`: `pci usb
  scsi platform i2c spi serio hid cpu memory node nvmem acpi amba clocksource edac gpio mmc
  pci_express pnp virtio xen`. `/sys/devices/system`: `cpu memory node clocksource container edac`.
  `/proc`: `meminfo cpuinfo mdstat swaps loadavg uptime partitions mounts`; `device-tree` only on
  aarch64 (`/sys/firmware/devicetree/base`: `model`, `compatible`, `serial-number`). `/etc/os-release`.
- JSON, verified by execution: `lsblk -J` (`-J -O`; 7 ms), `lscpu -J` (7 ms; `-J -e` adds rows),
  `ip -j link|addr|neigh|route` (**`ip -j route show default` returns a JSON array, rc 0**),
  `lshw -json`, `smartctl --scan --json` (`-j` per device), `udevadm info --json=short|pretty`
  and `--export-db --json=short` (**systemd ≥ 255**, 2023-12-06), `sensors -j`,
  `fwupdmgr get-devices --json`, `nvidia-smi --query-gpu=… --format=csv,noheader` (CSV; JSON
  UNVERIFIED).
- Text only: `lsusb`/`-t`/`-v`, `lspci -mm|-nnk`, `iw`, `nmcli -t`, `ethtool <dev>` (`--json` only
  on a **subset**; base-command JSON since ethtool **6.10**, 2024-08-09; `ethtool --json` with no
  subcommand errors on 6.14), `upower -e|-d`, `dmidecode` (3.6, root), `udevadm info --export-db`
  (udev rules), `loginctl`. In a container `power_supply`/`thermal_zone`/`hwmon` are absent and
  `sensors -j` prints a plain "No sensors found!" line.

## 3 macOS ground truth (measured on host)

- `system_profiler -listDataTypes`: **51** types, 0.16 s. Costs: Fonts 23.45 s, full 28.77 s /
  8.86 MB, AirPort 7.4 s cold, Applications 2.17 s, Extensions 0.58 s, Storage 0.49 s, most ≤ 0.26 s.
- `sysctl -a`: **1,794 keys** — `net` 624, `vm` 411, `kern` 329, `hw` 148, `vfs` 95, `security` 72,
  `debug` 57, `user` 20. `hw.memsize` 17179869184, `hw.ncpu` 8, `hw.model` `Macmini9,1`,
  `machdep.cpu.brand_string` `Apple M1`, `hw.perflevel0/1.physicalcpu` 4/4, `kern.osversion` 26C62.
  No CPU-frequency sysctl found on Apple Silicon.
- `ioreg -r -c IOPlatformExpertDevice -d 1` (0.02 s): `IOPlatformSerialNumber`,
  `IOPlatformUUID`, `model`, `target-type` (`J274`), `platform-name`. `AppleSmartBattery`
  0.018 s (zeroed on a desktop); `ioreg -a` = plist; `ioreg -l` = 4.31 MB.
- Measured: `pmset -g batt` 12 ms (AC only), `-g therm` 12 ms (empty notes), `fdesetup status`
  44 ms (Off), `csrutil status` 7 ms (enabled), `spctl --status` 7 ms (assessments enabled),
  `profiles status -type enrollment` 166 ms (DEP No, MDM No), `tmutil destinationinfo` 17 ms
  (1 local), `networksetup -listallhardwareports` 47 ms, `diskutil list -plist` 61 ms / 34.6 KB,
  `nvram -p` 6 ms / 22 vars, `scutil --get` 10 ms (HostName unset), `launchctl list` 8 ms /
  **553** rows, `pkgutil --pkgs` 24 ms / **35** packages, `ifconfig -a` 7 ms / 22 interfaces,
  `sw_vers` 10 ms. Root-only: `systemsetup -get*`, `powermetrics`, `wdutil info`,
  `socketfilterfw`. No `airport` binary (use `networksetup -getairportnetwork` / CoreWLAN —
  UNVERIFIED).

## 4 Proposed outline

Annotation `[macOS source | Linux source | cost | perm | TTL]`. TTL: **S** static/24 h, **H** 1 h,
**M** 1 min, **D** 30 s. `<id>` = natural key (disk serial/by-id, interface name, MAC for USB, PCI
`domain:bus:slot.fn`). `net.*` stays owned by §23.7; `sys` keeps only the port inventory.

```
sys
├── identity                                                        S
│   ├─ hostname, model, serial, uuid, arch, chassis, vendor
│   │    [scutil --get LocalHostName; ioreg IOPlatformExpertDevice | hostnamectl; DMI 1/3; /proc/device-tree/model | 20 ms | user; serial root on Linux | S]
├── os                                                              H
│   ├─ name, version, build, kernel   [sw_vers; uname -r/-v | os-release; uname -r | 10 ms | user | H]
│   ├─ boot.time, uptime_s, boot.mode, host.id
│   │    [sysctl kern.boottime; SPSoftwareDataType boot_mode; IOPlatformUUID | /proc/stat btime; /proc/uptime; EFI dir; /etc/machine-id | 5–200 ms | user | D/S]
├── hardware                                                        S
│   ├─ cpu.model, cores {physical,logical,performance,efficiency}, cache {l1d,l2,l3}, freq_mhz
│   │    [sysctl machdep.cpu.brand_string, hw.ncpu, hw.perflevel0/1.physicalcpu, hw.l1dcachesize, hw.l2cachesize | lscpu -J; /sys/devices/system/cpu/cpu*/topology | 5–7 ms | user | S]
│   ├─ memory.total_bytes, memory.dimms.<id> {size,type,speed,vendor,part}
│   │    [hw.memsize; DIMMs: — soldered | /proc/meminfo MemTotal; DMI 17 (root) | 1–20 ms | user / root | S]
│   ├─ gpu.<id> {model,vendor,vram_bytes,cores} [SPDisplaysDataType -json | lspci -nnk; /sys/class/drm/*/device/*; nvidia-smi --query-gpu --format=csv,noheader | 0.24 s / 10–100 ms | user | S]
│   ├─ audio.<id> {name,kind} [SPAudioDataType -json | /sys/class/sound/*; aplay -l | 0.2 s | user | S]
│   ├─ board {vendor,model}, accelerator {ane} [SPHardwareDataType; — | DMI 2; /dev/nvidia* | 20 ms | user | S]
├── firmware                                                        S
│   ├─ boot.mode, secure_boot, version  [SPSoftwareDataType secure_vm/boot_mode; nvram -p | EFI dir; mokutil --sb-state; efivars (root); DMI 0 | 20 ms | user/root | S]
│   └─ tpm {present,version}  [— Secure Enclave | /sys/class/tpm/tpm0; DMI 43 | 5 ms | user | S]
├── storage                                                         M
│   ├─ disks.<id> {model,serial,size_bytes,kind,bus} [diskutil info -plist; SPStorageDataType -json | lsblk -J -O -b; /sys/block/*/device/{model,serial} | 60/7 ms | user | S]
│   ├─ disks.<id>.smart {ok,temp_c,power_on_h} [smartctl -j (root); internal APFS → unknown | smartctl --scan --json; -j | 0.5–2 s | root | H]
│   ├─ volumes.<id> {name,size,free_bytes,fs,uuid,encrypted} [diskutil list -plist; df -kP | lsblk -J (FSTYPE,UUID); df -Pk | 60/7 ms | user | M]
│   ├─ mounts.<id> {source,target,fs,options}, pools  [df -kP; diskutil apfs list -plist | /proc/mounts; findmnt -J; zpool list (text; -j UNVERIFIED) | 5–50 ms | user | M/H]
├── devices                                                         S + hotplug watcher
│   ├─ usb.<id> {name,vid_pid,serial,speed,class} [SPUSBDataType -json (empty on this mini); ioreg -rc IOUSBHostDevice | /sys/bus/usb/devices/*; lsusb | 0.2 s / 5 ms | user | S]
│   ├─ pci.<id> {vendor,device,class,driver} [SPPCIDataType -json; ioreg -rc IOPCIDevice | lspci -mm|-nnk; /sys/bus/pci/devices/* | 0.1 s / 10 ms | user | S]
│   ├─ bluetooth.<id> {name,address,connected} [SPBluetoothDataType -json | /sys/class/bluetooth/*; bluetoothctl devices | 0.1 s | user | S]
│   ├─ input.<id> {kind,name} [ioreg -rc IOHIDDevice | /sys/class/input; /proc/bus/input/devices | 10 ms | user | S]
│   ├─ cameras.<id>  [SPCameraDataType -json | /sys/class/video4linux/*; v4l2-ctl --list-devices | 0.2 s | user | S]
│   ├─ printers.<id> {name,state} [SPPrintersDataType -json; lpstat -p | lpstat -p; cups printers.conf (root) | 0.2 s | user | S]
│   └─ thunderbolt.<id>  [SPThunderboltDataType -json | /sys/bus/thunderbolt/devices | 0.9 s / 5 ms | user | S]
├── net.ports.<id> {hardware_port,mac,device} [networksetup -listallhardwareports; ifconfig -a | /sys/class/net/*/{address,type,operstate}; ethtool <dev> | 47/5 ms | user | S]   # addresses/routes/wifi/DNS → net.* §23.7
├── displays.<id> {name,resolution,refresh_hz,scale,vendor,builtin,main} [SPDisplaysDataType -json | /sys/class/drm/card*-*/{status,modes,edid}; xrandr (X), wlr-randr (Wayland) | 0.24 s / 10 ms | user | H]
├── power                                                           D
│   ├─ source, battery {percent,state,time_to_empty_min,cycles,capacity_pct} [pmset -g batt; ioreg AppleSmartBattery | /sys/class/power_supply/BAT*/{capacity,status,cycle_count,energy_full*,time_to_empty_now}; upower -d | 12–15 ms / 5 ms | user | D]
│   ├─ settings {sleep_s,display_sleep_s,lowpowermode} [pmset -g custom | logind; /etc/systemd/sleep.conf (mostly unknown) | 12 ms | user | H]
│   └─ thermals {pressure, zones.<id>.{name,temp_c,critical_c}} [notifyutil -g com.apple.system.thermalpressurelevel; pmset -g therm; powermetrics (root) | /sys/class/thermal/thermal_zone*/{type,temp}; /sys/class/hwmon/*/temp*_input; sensors -j | 12/5 ms | user (root mac) | D]
├── locale                                                          H
│   ├─ language, region, keyboard [defaults read -g AppleLocale AppleLanguages; SPInternationalDataType -json | locale; localectl; /etc/default/keyboard | 20 ms | user | H]
│   └─ time {tz,ntp} [readlink /etc/localtime; systemsetup -gettimezone (root) | timedatectl | 10 ms | user | H]
├── users                                                           H
│   └─ current, sessions {count,list} [id -un; who | logname; who; loginctl list-sessions | 10 ms | user | M]
├── security                                                        S
│   ├─ sip, gatekeeper  [csrutil status; spctl --status | — n/a | 7 ms | user | S]
│   ├─ firewall, disk_encryption  [socketfilterfw --getglobalstate (admin?); fdesetup status | ufw status; nft -j; lsblk -J type crypt; cryptsetup status | 10–50 ms | user/root | S]
│   └─ mdm {enrolled,dep} [profiles status -type enrollment | — n/a | 166 ms | user | S]
└── software                                                        H
    ├─ extensions.<id> {version,path} [SPExtensionsDataType -json; kmutil showloaded | lsmod; modinfo; /sys/module | 0.58 s / 5 ms | user | H]
    ├─ packages {count,name.version}, apps.<id> {version} [pkgutil --pkgs (35); SPApplicationsDataType -json (2.17 s, 374) | dpkg-query -W / rpm -qa; flatpak/snap | 25 ms–2.2 s | user | H]
    ├─ services {count} [launchctl list (553) | systemctl list-units --type=service | 8 ms | user | H]
    └─ fonts {count,families} [SPFontsDataType -json 23.45 s (2,537) background only; CoreText for count | fc-list | 23 s / 1 s | user | S]
```

**No cross-platform equivalent** (cell exists, one side is `unknown` with reason): macOS-only
`sip`, `gatekeeper`, `mdm`; Linux-only `hardware.board`, `memory.dimms.*`, `cpu.freq_mhz`,
`secure_boot.efi`, `tpm`, unprivileged serial/UUID; `identity.vendor` is a constant on macOS.
macOS lacks DIMMs, frequency and TPM; Linux lacks SIP/Gatekeeper/MDM and often any thermal zone.

## 5 Depth and naming

- **Size**: ~90 leaves, ~150 cells once collections expand (`disks`, `volumes`, `usb`, `pci`,
  `displays`, `gpu`, `net.ports`); ceiling **200 cells**. Beyond that it is an inventory dump;
  `sys.capabilities` compresses the union.
- **Grouping** by object: `sys.hardware.cpu.freq_mhz`, not `sys.cpu.freq_mhz` — the parent is the
  thing, the child its attribute; a node is never both. `hardware` = static capability, `power` =
  live state, `software` = installed code, `security` = posture, `devices` = buses, `net` = ports.
- **Naming**: collections plural, leaves singular; natural-key ids in the path, never indices;
  unit suffixes (`size_bytes`, `freq_mhz`, `temp_c`, `uptime_s`, `percent`); closed lowercase enum
  tokens (`ac`, `battery`, `unknown`); no vendor words (`gpu`, not `metal`).

## 6 Sources and JSON availability

| Source | Platform | JSON? | Cost · perm |
|---|---|---|---|
| `system_profiler <Type> -json`; `diskutil … -plist` | mac | **JSON / plist** | 0.1–23.5 s · user |
| `ioreg -r -c <class> -d 1` / `-a` | mac | text / **plist** | 0.02 s · user |
| `sysctl -n`, `scutil --get`, `pmset -g`, `nvram -p`, `sw_vers`, `uname`, `df -kP` | mac | text | 5–20 ms · user |
| `fdesetup`, `csrutil`, `spctl`, `profiles`, `tmutil`, `pkgutil`, `launchctl`, `networksetup` | mac | text | 7–170 ms · user |
| `systemsetup -get*`, `powermetrics`, `wdutil`, `socketfilterfw` | mac | text | — · root |
| sysfs (`/sys/class|bus|devices`), `/proc/*`, `os-release` | linux | text, one value/file | < 5 ms · user (some root) |
| `lsblk -J`, `lscpu -J`, `findmnt -J`, `ip -j link|addr|neigh|route` | linux | **JSON** (route verified) | 5–7 ms · user |
| `udevadm info --json=short`, `--export-db --json=` | linux | **JSON**, systemd ≥ 255 | 10–50 ms · user |
| `lshw -json`, `sensors -j`, `fwupdmgr get-devices --json` | linux | **JSON** | 0.1–1 s · user |
| `smartctl --scan --json`, `-j` | linux | **JSON** | 0.5–2 s · root |
| `nvidia-smi --query-gpu --format=csv,noheader` | linux | CSV (JSON UNVERIFIED) | 0.2 s · user |
| `lsusb`, `lspci -mm|-nnk`, `iw`, `nmcli -t`, `ethtool` | linux | text; ethtool `--json` subset (base ≥ 6.10) | 10 ms · user |
| `upower -e|-d`, `dmidecode` | linux | text | 20 ms · user / root |

## 7 Static vs dynamic; crates

- **Initial population (S)**: `identity.*`, `os.*` (version, build, host.id), `hardware.*`,
  `firmware.*`, `security.*`, `locale.*`, `software.packages/extensions/fonts`, `devices`
  inventory, `storage.disks` identity, `net.ports`. Read once at init; re-read on an install/dock.
- **Watcher (dynamic)**: `power.*` (30 s poll or IOKit power-source notification),
  `storage.mounts`/`volumes.free_bytes` (DiskArbitration; udev + `/proc/mounts` on Linux),
  `devices.usb|bluetooth|thunderbolt` (IOKit notification; udev netlink `monitor`),
  `displays.*` (reconfigure), `net.*` §23.7, `os.uptime` (computed on read). Each dynamic leaf is
  an event or a short poll; a read returns cache + age (`@stale`).
- **Crates (crates.io API, 2026-12-22)**: `sysinfo` **0.40.5** (2026-11-30) — cpu, memory, disks,
  networks, component temperatures; covers `hardware.cpu/memory`, not a facts collector.
  `starship-battery` **0.12.0** (2026-12-19) — batteries. `iokit` **0.7.0** (2026-12-10) — IOKit
  bindings. `nvml-wrapper` **0.13.0** (2026-08-31) — NVIDIA. `procfs` **0.18.0** (2025-08-30) —
  `/proc`. `udev` **0.9.3** (2025-01-23) — libudev. `psutil` **5.4.0** (2025-07-25) — process
  overview. `pci` **0.0.1** (2015) is an abandoned placeholder and `usb` **0.3.0** (2025-03-02)
  constants only → PCI/USB needs `ioreg`/sysfs or `lspci`/`lsusb`. **No crate**: fonts, printers,
  cameras, extensions, displays, locale, SIP/Gatekeeper/FileVault, services, packages — subprocess
  + parser.

## 8 Rules for unification

1. One cell id, one shape on both platforms; `<id>` is a natural key, never an index.
2. Missing source → `unknown` with a reason token (`no-tpm`, `root-required`, `soldered`), never 0,
   never omitted. `sys.*` is read-only.
3. Collection members share one field set across platforms; extras go in a `vendor` sub-record.
4. Cost is declared per source (trivial < 50 ms, cheap < 1 s, slow > 1 s); slow sources (Fonts
   23 s, Applications 2.2 s) are background-only and cached.
5. Prefer `-j`/`-J`/`--json`; otherwise parse one command's stable text, never localized headers.
6. `net.*` (§23.7) owns addresses/routes/wifi; `sys.net.ports` is inventory only. `sys.capabilities`
   is derived, not sourced.

**Mapping to spec §7's published tree.** The names above are the research form; where v2.0 §7
publishes a shorter path, §7 wins: `sys.hardware.cpu|memory|gpu|audio` → `sys.cpu`, `sys.memory`,
`sys.gpu`, `sys.audio`; `sys.identity.{hostname,model,serial,uuid,chassis}` → `sys.hostname`,
`sys.serial`, `sys.chassis`, `sys.firmware`, `sys.board`; `sys.firmware.*` → `sys.firmware`;
`sys.power.thermals` → `sys.thermals`; `sys.net.ports` → `sys.net.ports`; `sys.displays`,
`sys.fonts`, `sys.locale`, `sys.time`, `sys.users`, `sys.security`, `sys.software`,
`sys.capabilities` unchanged.
