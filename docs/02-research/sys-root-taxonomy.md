# The `sys` root taxonomy: prior art, platform sources, proposed outline (round 13 research)

Probes 2026-12-22. Host: macOS 27.3 (26C62), M1 `Macmini9,1`, 16 GB. Linux in `debian:trixie`
container (image pulled, probed, removed; kernel = host). Raw: `data/sys-taxonomy-probe.json`,
`data/system_profiler-types-probe.json`. Round-12 annex `macos-prefs-and-sys-attributes.md` holds
the `system_profiler` timings quoted below (V287–V289).

## 1 Prior art

| Model | Version / date | Size | Shape that transfers |
|---|---|---|---|
| DMTF CIM Schema | **2.56.0**, 2026-01-21 (dmtf.org/standards/cim/schemas) | **1,648 class declarations** (eclipse-fennec/common.models #79, 2026-11-22) | Object-per-entity with associations: `CIM_ComputerSystem`, `CIM_Processor`, `CIM_Memory`/`CIM_PhysicalMemory`, `CIM_StorageVolume`, `CIM_LogicalDevice`, `CIM_NetworkPort`, `CIM_ThermalZone`, `CIM_Battery`, `CIM_Chassis`, `CIM_BIOSElement`, `CIM_OperatingSystem`, `CIM_DiskDrive`, `CIM_USBController`, `CIM_PCIDevice`, `CIM_Printer`, `CIM_Fan`, `CIM_TemperatureSensor`, `CIM_PowerSupply`. Lesson: entity classes live at the top, **sensors and settings are separate classes** (`CIM_TemperatureSensor`, `CIM_Fan`), never fields on `Processor`. |
| DMTF Redfish | DSP0266 **1.25.0**, 2026-09-14 (1.24.0 2026-04-02) | `/schemas/v1` index fetched 2026-12-22: **7,167 JSON files, 331 unique resource schema names** | Tree of URI collections rooted at `/redfish/v1`: `Systems`, `Chassis`, `Managers`, `Storage`, `Thermal`, `Power`, `UpdateService`, `SessionService`, `EventService`, `TelemetryService`, `Fabrics`, `Facilities`; sub-collections `Systems/{id}/Processors`, `/Memory`, `/EthernetInterfaces`, `/SimpleStorage`, `/Bios`, `/SecureBoot`. Each resource is one JSON schema with `@odata.id` links — **the same link-and-collection shape our cells need**. `Thermal`/`Power` are being replaced by `ThermalSubsystem`/`PowerSubsystem` (release UNVERIFIED). |
| SNIA SMI-S | **1.8.0 rev 5**, 2020-03-23 (SNIA; ISO/IEC 24775) | six books, ~40 profiles | CIM profiles for storage only (Array, Block Services, Disk Drive Lite, Server, Power Supply). No new grain: it is CIM classes + required properties. Confirms "one class per physical thing, required properties listed per profile". |
| SMBIOS / DMI | DSP0134 **3.10.0**, 2026-09-07 | **47 defined structures, types 0–46** (+126 inactive, 127 end-of-table); smbios-lib README 2026-02-13 | Flat table of typed records: 0 BIOS, 1 System, 2 Baseboard, 3 Chassis, 4 Processor, 7 Cache, 8 Port Connector, 9 System Slots, 10 On Board Devices, 11 OEM Strings, 16 Memory Array, 17 Memory Device, 19–20 Mapped Address, 21 Pointing Device, 22 Portable Battery, 27 Cooling Device, 28 Temperature Probe, 29 Current Probe, 32 System Boot, 39 Power Supply, 40 Additional Information, 41 Onboard Devices Extended, 42 Management Controller Host Interface, 43 TPM Device, 44 Processor Additional, 45 Firmware Inventory, 46 String Property. `dmidecode --type N|keyword` (keywords: bios, system, baseboard, chassis, processor, memory, cache, connector, slot; `--list-types`). Most fields are **root-only on Linux**; type 1/3/16/17 give vendor, chassis, DIMM array. |
| Windows WMI/CIM | `root\cimv2` Win32_ classes | not counted this round (UNVERIFIED) | Existence proof that one flat namespace covers everything: `Win32_ComputerSystem` (manufacturer, model, TotalPhysicalMemory, domain, UUID), `Win32_BIOS`, `Win32_BaseBoard`, `Win32_Processor`, `Win32_PhysicalMemory`, `Win32_DiskDrive`, `Win32_LogicalDisk`, `Win32_NetworkAdapter`, `Win32_VideoController`, `Win32_SoundDevice`, `Win32_Battery`, `Win32_Printer`, `Win32_USBController`, `Win32_PnPEntity`, `Win32_TemperatureProbe`. Named `Win32_<Thing>` = exactly our `<subdomain>.<collection>.<id>`. |

## 2 Linux ground truth (measured in `debian:trixie`)

- `/sys/class` (container kernel): `block drm graphics hwmon net tty input leds backlight firmware
  power_supply thermal pci_bus scsi_host scsi_device scsi_disk scsi_generic dmi tpm hidraw misc mem
  watchdog rtc vc vtconsole wakup` — `sound`, `bluetooth`, `video4linux`, `mmc_host` appear only
  with the matching driver module loaded. `/sys/bus`: `pci usb scsi platform i2c spi serio hid cpu
  memory node nvmem acpi amba clockevents clocksource container edac event_source gpio mdio_bus mmc
  pci_express pnp rapidio sdio serial soc virtio workqueue xen`. `/sys/devices/system`: `cpu memory
  node clocksource clockevents container edac`. `/proc`: `meminfo cpuinfo mdstat swaps loadavg
  uptime partitions mounts` (no `device-tree` on x86; on aarch64 at `/proc/device-tree` →
  `/sys/firmware/devicetree/base`: `model`, `compatible`, `serial-number`). `/etc/os-release`.
- JSON, verified by execution: `lsblk -J` (and `-J -O`, 7 ms), `lscpu -J` (7 ms; `-J -e` adds rows),
  `ip -j link|addr|neigh|route` (**`ip -j route show default` returns a JSON array — rc 0**),
  `lshw -json` (JSON), `smartctl --scan --json` (JSON; `-j` per device), `udevadm info --json=
  short|pretty <syspath>` and `udevadm info --export-db --json=short` (JSON; **systemd ≥ 255**,
  2023-12-06), `sensors -j` (JSON, empty message when no hwmon in a container),
  `nvidia-smi --query-gpu=… --format=csv,noheader` (CSV; `--format=json` on newer drivers).
- Text only: `lsusb` (and `-t`, `-v`), `lspci -mm|-nnk`, `iw dev|list|link`, `nmcli -t`,
  `ethtool <dev>` (`--json` accepted only by a **subset** of subcommands; base command JSON since
  ethtool **6.10**, 2024-08-09; `ethtool --json` with no subcommand errors in 6.14), `upower -e|-d`,
  `dmidecode` (root; 3.6 in trixie), `udevadm info --export-db` without `--json` (udev rules text),
  `findmnt` (text; `-J` exists), `freerdp`-style tools irrelevant. `networkctl` text, `loginctl`
  text. `fwupdmgr get-devices --json` is JSON (daemon absent in container → error document).

## 3 macOS ground truth (measured on host)

- `system_profiler -listDataTypes`: **51** types (53 lines incl. header), 0.16 s. Full tree timings in
  round-12 annex: Fonts 23.45 s, full 28.77 s / 8.86 MB; AirPort 7.4 s cold; Applications 2.17 s;
  Extensions 0.58 s; Storage 0.49 s; most types ≤ 0.26 s.
- `sysctl -a`: **1,794 keys** — `net` 624, `vm` 411, `kern` 329, `hw` 148, `vfs` 95, `security` 72,
  `debug` 57, `user` 20. `hw.memsize` 17179869184, `hw.ncpu` 8, `hw.model` `Macmini9,1`,
  `machdep.cpu.brand_string` `Apple M1`; `hw.perflevel0/1.physicalcpu` 4/4; `kern.osversion` 26C62.
  No CPU-frequency sysctl on Apple Silicon (UNVERIFIED that none exists; nothing matched).
- `ioreg -r -c IOPlatformExpertDevice -d 1` (0.02 s): `IOPlatformSerialNumber`, `IOPlatformUUID`,
  `model` `Macmini9,1`, `target-type` `J274`, `platform-name`, `regulatory-model-number`.
  `AppleSmartBattery` 0.018 s on a desktop (all zeros); `ioreg -a` = plist; `ioreg -l` 4.31 MB.
- Measured this round: `pmset -g batt` 12 ms (AC only), `pmset -g therm` 12 ms (empty notes),
  `pmset -g cap` 9 ms (11 lines), `fdesetup status` 44 ms ("FileVault is Off"), `csrutil status`
  7 ms (enabled), `spctl --status` 7 ms (assessments enabled), `profiles status -type enrollment`
  166 ms (DEP No, MDM No), `tmutil destinationinfo` 17 ms (1 local destination),
  `networksetup -listallhardwareports` 47 ms, `diskutil list -plist` 61 ms / 34.6 KB XML,
  `nvram -p` 6 ms / 22 variables, `scutil --get ComputerName|HostName|LocalHostName` 10 ms
  (HostName unset), `launchctl list` 8 ms / **553** rows, `pkgutil --pkgs` 24 ms / **35** packages,
  `ifconfig -a` 7 ms / 22 interfaces, `sw_vers` 10 ms. Root-only: `systemsetup -get*`,
  `powermetrics`, `wdutil info`, `socketfilterfw`. No `airport` binary (use
  `networksetup -getairportnetwork` / CoreWLAN — UNVERIFIED).

## 4 Proposed outline

Annotation: `[macOS source | Linux source | cost | perm | TTL]`. TTL: **S** static/24 h, **H** 1 h,
**M** 1 min, **D** 30 s; collection members are refreshed by the watcher in §7. `<id>` = stable
natural key (disk serial or by-id, interface name, MAC for USB, PCI `domain:bus:slot.fn`).
`net.*` stays owned by §23.7; `sys` keeps only the port *inventory*.

```
sys
├── identity                                                    S
│   ├── hostname        [scutil --get LocalHostName/ComputerName | /etc/hostname, hostnamectl | 10 ms | user | S]
│   ├── model           [ioreg IOPlatformExpertDevice model / SPHardwareDataType | DMI 1 product_name; /proc/device-tree/model | 20 ms | user | S]
│   ├── serial          [ioreg IOPlatformSerialNumber | DMI 1 product_serial | 20 ms | user / root | S]
│   ├── uuid            [ioreg IOPlatformUUID | DMI 1 UUID; /etc/machine-id; dmi/id/product_uuid (root) | 10 ms | user / root | S]
│   ├── vendor          [— (Apple only: "Apple Inc." fixed) | DMI 1 sys_vendor | 20 ms | user | S]
│   ├── arch            [uname -m | uname -m | 5 ms | user | S]
│   └── chassis         [ioreg target-type, hw.model | DMI 3 chassis_type, sku | 20 ms | user | S]
├── os                                                          H
│   ├── name            [sw_vers -productName | os-release NAME | 10 ms | user | H]
│   ├── version         [sw_vers -productVersion | os-release VERSION_ID | 10 ms | user | H]
│   ├── build           [sw_vers -buildVersion | os-release BUILD_ID; uname -v | 10 ms | user | H]
│   ├── kernel          [uname -r | uname -r; /proc/version | 5 ms | user | H]
│   ├── boot.time       [sysctl kern.boottime | /proc/stat btime | 5 ms | user | D]
│   ├── uptime_s        [now − kern.boottime | /proc/uptime | 5 ms | user | D]
│   ├── boot.mode       [SPSoftwareDataType boot_mode | /sys/firmware/efi presence | 0.2 s | user | S]
│   └── host.id         [ioreg IOPlatformUUID | /etc/machine-id | 5 ms | user | S]
├── hardware                                                    S
│   ├── cpu.model       [sysctl machdep.cpu.brand_string | lscpu -J "Model name"; /proc/cpuinfo | 5 ms | user | S]
│   ├── cpu.cores       {physical, logical, performance, efficiency} [hw.ncpu, hw.perflevel0/1.physicalcpu | lscpu -J; /sys/devices/system/cpu/cpu*/topology | 5 ms / 7 ms | user | S]
│   ├── cpu.freq_mhz    [— (none) | lscpu -J "CPU MHz" | 7 ms | user | S]
│   ├── cpu.cache       {l1d,l2,l3} [hw.l1dcachesize, hw.l2cachesize | lscpu -J cache block | 5 ms | user | S]
│   ├── memory.total_bytes [sysctl -n hw.memsize | /proc/meminfo MemTotal | 1 ms | user | S]
│   ├── memory.dimms.<id> {size_bytes,type,speed,manufacturer,part} [— (soldered; unknown) | DMI 17 (root) | 20 ms | root | S]
│   ├── gpu.<id>        {model,vendor,vram_bytes,cores,metal} [SPDisplaysDataType -json | lspci -nnk; /sys/class/drm/*/device/*; nvidia-smi --query-gpu=name,memory.total --format=csv,noheader | 0.24 s / 10–100 ms | user | S]
│   ├── audio.<id>      {name, kind} [SPAudioDataType -json | /sys/class/sound/*; aplay -l | 0.2 s | user | S]
│   ├── accelerator     {ane, tpu} [SPHardwareDataType (computed: "ANE") | /dev/nvidia* presence | 0.2 s | user | S]
│   └── board           {vendor, model} [— (unknown; SPHardwareDataType has none) | DMI 2 (root: serial) | 20 ms | user | S]
├── firmware                                                    S
│   ├── boot.mode       {uefi|bios} [SPSoftwareDataType secure_vm/boot_mode | /sys/firmware/efi | 0.2 s | user | S]
│   ├── secure_boot     {apple-silicon|off|on} [SPSoftwareDataType; Apple Silicon has no toggle | mokutil --sb-state; efivars SecureBoot-* (root) | 0.2 s | user | S]
│   ├── version         [nvram -p (boot-args?); SPHardwareDataType? — UNVERIFIED field | DMI 0 BIOS Version, dates | 20 ms | user / root | S]
│   └── tpm             {present, version} [— (Secure Enclave, not TPM) | /sys/class/tpm/tpm0/{version?}; DMI 43 | 5 ms | user | S]
├── storage                                                     M
│   ├── disks.<id>      {model,serial,size_bytes,kind,bus} [diskutil info -plist; SPStorageDataType -json | lsblk -J -O -b; /sys/block/*/device/{model,serial} | 60 ms / 7 ms | user | S]
│   ├── disks.<id>.smart {ok,temp_c,power_on_h} [smartctl -j (root); internal APFS no SMART → unknown | smartctl --scan --json, -j | 0.5–2 s | root | H]
│   ├── volumes.<id>    {name,size_bytes,free_bytes,fs,uuid,encrypted} [diskutil list -plist; df -kP | lsblk -J (FSTYPE,UUID), df -Pk | 60 ms / 7 ms | user | M]
│   ├── mounts.<id>     {source,target,fs,options,rw} [df -kP; mount | /proc/mounts; findmnt -J | 5 ms | user | M]
│   └── pools           [diskutil apfs list -plist | zpool list (text; -j UNVERIFIED) | 50 ms | user | H]
├── devices                                                     S (watcher on hotplug)
│   ├── usb.<id>        {name,vid_pid,serial,speed,class} [SPUSBDataType -json (empty on this mini); ioreg -rc IOUSBHostDevice | /sys/bus/usb/devices/*/{idVendor,idProduct,product,speed}; lsusb | 0.2 s / 5 ms | user | S]
│   ├── pci.<id>        {vendor,device,class,driver} [SPPCIDataType -json; ioreg -rc IOPCIDevice | lspci -mm|-nnk; /sys/bus/pci/devices/* | 0.1 s / 10 ms | user | S]
│   ├── bluetooth.<id>  {name,address,connected} [SPBluetoothDataType -json | /sys/class/bluetooth/*; bluetoothctl devices | 0.1 s | user | S]
│   ├── input.<id>      {kind,name} [ioreg -rc IOHIDDevice | /sys/class/input; /proc/bus/input/devices | 10 ms | user | S]
│   ├── cameras.<id>    {name} [SPCameraDataType -json | /sys/class/video4linux/*; v4l2-ctl --list-devices | 0.2 s | user | S]
│   ├── printers.<id>   {name,state} [SPPrintersDataType -json; lpstat -p | lpstat -p; /etc/cups/printers.conf (root) | 0.2 s | user | S]
│   └── thunderbolt.<id> [SPThunderboltDataType -json | /sys/bus/thunderbolt/devices | 0.9 s / 5 ms | user | S]
├── net.ports.<id>      {hardware_port, mac, device} [networksetup -listallhardwareports; ifconfig -a | /sys/class/net/*/address, type, operstate; ethtool <dev> | 47 ms / 5 ms | user | S]   # live addresses/routes/wifi/DNS → net.* §23.7
├── displays.<id>       {name,resolution,refresh_hz,scale,vendor,builtin,main} [SPDisplaysDataType -json | /sys/class/drm/card*-*/{status,modes,edid} ; xrandr (X) / wlr-randr (Wayland) | 0.24 s / 10 ms | user | H]
├── power                                                       D
│   ├── source          {ac|battery} [pmset -g batt | /sys/class/power_supply/*/type,status | 12 ms | user | D]
│   ├── battery         {percent,state,time_to_empty_min,cycles,capacity_pct} [pmset -g batt; ioreg AppleSmartBattery | /sys/class/power_supply/BAT*/{capacity,status,cycle_count,energy_full*,time_to_empty_now}; upower -d | 15 ms / 5 ms | user | D]
│   ├── settings        {sleep_s,display_sleep_s,lowpowermode} [pmset -g custom; pmset -g | logind / /etc/systemd/sleep.conf (mostly unknown) | 12 ms | user | H]
│   └── thermals        {pressure, zones.<id>.{name,temp_c,critical_c}} [notifyutil -g com.apple.system.thermalpressurelevel; pmset -g therm; powermetrics (root) | /sys/class/thermal/thermal_zone*/{type,temp}; /sys/class/hwmon/*/temp*_input; sensors -j | 12 ms / 5 ms | user (root mac) | D]
├── locale                                                      H
│   ├── language, region, keyboard [defaults read -g AppleLocale AppleLanguages; SPInternationalDataType -json | locale; localectl status; /etc/default/keyboard | 20 ms | user | H]
│   └── time            {tz, ntp} [readlink /etc/localtime; systemsetup -gettimezone (root) | timedatectl; /etc/localtime | 10 ms | user | H]
├── users                                                       H
│   ├── current         [id -un | logname / id -un | 5 ms | user | H]
│   └── sessions        {count, list} [who; scutil? — who works | who; loginctl list-sessions | 10 ms | user | M]
├── security                                                    S
│   ├── sip             {enabled|disabled} [csrutil status | — n/a | 7 ms | user | S]
│   ├── firewall        [socketfilterfw --getglobalstate (admin?) | ufw status; nft -j; firewall-cmd --state | 10–50 ms | user/root | S]
│   ├── disk_encryption [fdesetup status | lsblk -J type crypt; cryptsetup status | 44 ms / 5 ms | user | S]
│   ├── gatekeeper      [spctl --status | — n/a | 7 ms | user | S]
│   └── mdm             {enrolled, dep} [profiles status -type enrollment | — n/a (or /sys/class/dmi id? no) | 166 ms | user | S]
└── software                                                    H
    ├── extensions.<id> {version,path} [SPExtensionsDataType -json; kmutil showloaded | lsmod; modinfo; /sys/module | 0.58 s / 5 ms | user | H]
    ├── packages        {count, name.version} [pkgutil --pkgs (35) | dpkg-query -W / rpm -qa / pacman -Q | 25 ms | user | H]
    ├── apps.<id>       {version} [SPApplicationsDataType -json (2.17 s, 374) | flatpak/snap lists; dpkg (weak) | 2.2 s | user | H]
    ├── services        {count} [launchctl list (553) | systemctl list-units --type=service (text) | 8 ms | user | H]
    └── fonts           {count, families} [SPFontsDataType -json 23.45 s (2,537) — background only; CoreText for count | fc-list (text) | 23 s / 1 s | user | S]
```

**No cross-platform equivalent** (cell exists, one side is `unknown` with the reason): `sys.sip`,
`sys.security.gatekeeper`, `sys.security.mdm` (macOS only); `sys.hardware.board`,
`sys.hardware.memory.dimms.*`, `sys.hardware.cpu.freq_mhz`, `sys.security.secure_boot.efi`,
`sys.security.tpm`, root-readable `serial`/`uuid` (Linux only); `sys.identity.vendor` (macOS
soldered Apple, constant). Conversely macOS lacks DIMM, frequency, TPM; Linux lacks SIP/Gatekeeper/
MDM and a numeric thermal sensor on many VMs.

## 5 Depth and naming

- **Size**: ~90 leaves, ~150 cells once collections (`disks`, `volumes`, `usb`, `pci`, `displays`,
  `gpu`, `interfaces`) are counted as `<id>.<field>`; ceiling **200 cells**. Beyond that it is an
  inventory dump, not a query surface; `sys.capabilities` compresses the union.
- **Grouping**: by *object* (`sys.hardware.cpu.mhz`, not `sys.cpu.mhz`): the parent is the thing,
  the child is its attribute; a leaf is never both. `hardware` = static capability, `power` =
  live state, `software` = installed code, `security` = posture flags, `devices` = enumerated
  buses, `net` = hardware ports only.
- **Naming**: collections plural (`disks`, `volumes`, `devices.usb`), scalar leaves singular;
  ids are natural keys in the path, never array indices; unit suffix when ambiguous
  (`size_bytes`, `freq_mhz`, `temp_c`, `uptime_s`, `percent`); enums are closed lowercase tokens
  (`ac`, `battery`, `unknown`); no vendor words in the path (`sys.hardware.gpu`, not `metal`).

## 6 Sources and JSON availability

| Source | Platform | JSON? | Cost | Permission |
|---|---|---|---|---|
| `system_profiler <Type> -json` | mac | **JSON** | 0.1–23.5 s | user |
| `ioreg -r -c <class> -d 1` / `-a` | mac | text / **plist** | 0.02 s | user |
| `sysctl -n`, `scutil --get`, `pmset -g`, `nvram -p`, `sw_vers`, `uname` | mac | text | 5–20 ms | user |
| `diskutil list/info -plist` | mac | **plist** | 60 ms | user |
| `fdesetup`, `csrutil`, `spctl`, `profiles`, `tmutil`, `pkgutil`, `launchctl`, `networksetup` | mac | text | 7–170 ms | user |
| `systemsetup -get*`, `powermetrics`, `wdutil`, `socketfilterfw` | mac | text | — | root |
| sysfs (`/sys/class|bus|devices`), `/proc/*`, `os-release` | linux | text (one value/file) | < 5 ms | user (some root) |
| `lsblk -J`, `lscpu -J`, `findmnt -J`? | linux | **JSON** | 7 ms | user |
| `ip -j link|addr|neigh|route` | linux | **JSON** (route verified) | 5 ms | user (cap errors in container) |
| `udevadm info --json=short` / `--export-db --json=` | linux | **JSON**, systemd ≥ 255 | 10–50 ms | user |
| `lshw -json` | linux | **JSON** | 0.1–1 s | user (root for full) |
| `sensors -j` | linux | **JSON** | 50–200 ms | user |
| `smartctl --scan --json`, `smartctl -j` | linux | **JSON** | 0.5–2 s | root |
| `fwupdmgr get-devices --json` | linux | **JSON** | 0.3–1 s | user |
| `nvidia-smi --query-gpu=… --format=csv,noheader` | linux | CSV (JSON newer) | 0.2 s | user |
| `lsusb`, `lspci -mm|-nnk`, `iw`, `nmcli -t`, `ethtool <dev>`/`--json` | linux | text; ethtool subset | 10 ms | user |
| `upower -e|-d`, `dmidecode` | linux | text | 20 ms | user / root |
| `df -kP`, `who`, `loginctl`, `timedatectl`, `localectl` | both | text | 5 ms | user |

## 7 Static vs dynamic, and crates

- **Initial population (static identity, TTL S)**: `identity.*`, `os.*` (version/build/host.id),
  `hardware.*`, `firmware.*`, `security.*`, `locale.*`, `software.packages/extensions/fonts`,
  `devices` inventory, `storage.disks` identity, `net.ports`. Read once at init, re-read on a
  change signal (install, dock).
- **Watcher (dynamic)**: `power.*` (source, battery, thermals: 30 s poll / IOKit
  `IOPowerSources` notification), `storage.mounts`/`volumes.free_bytes` (DiskArbitration on mac;
  udev + epoll on `/proc/mounts` on Linux), `devices.usb|bluetooth|thunderbolt` (IOKit
  notifications; udev netlink `monitor`), `displays.*` (reconfigure notification),
  `net.*` (§23.7), `os.uptime` (computed on read). Every dynamic leaf is either an event
  (hotplug/mount) or a short poll; a cell read returns cached value + age (`@stale`).
- **Crates (crates.io API, 2026-12-22)**: `sysinfo` **0.40.5** (2026-11-30) — cpu, memory, disks,
  networks, components (temperatures); base for `hardware.cpu/memory`, not a facts collector.
  `starship-battery` **0.12.0** (2026-12-19) — battery cross-platform. `iokit` **0.7.0**
  (2026-12-10) — IOKit bindings (platform expert, battery, HID). `nvml-wrapper` **0.13.0**
  (2026-08-31) — NVIDIA. `procfs` **0.18.0** (2025-08-30) — Linux `/proc`. `udev` **0.9.3**
  (2025-01-23) — libudev (needs the C lib). `psutil` **5.4.0** (2025-07-25) — processes/overview.
  `pci` **0.0.1** (2015-12-28) is an abandoned placeholder and `usb` **0.3.0** (2025-03-02) is
  constants only → PCI/USB inventory needs `ioreg`/sysfs raw reads or `lspci`/`lsusb`.
  **Not covered by any crate**: fonts, printers, cameras, extensions/kexts, displays, locale,
  SIP/Gatekeeper/FileVault, launchctl/systemd services, packages. Those stay subprocess + parser.

## 8 Rules for unification

1. One cell id, one shape on both platforms; `<id>` is a natural key, never an index.
2. Missing source → `unknown` with a reason token (`no-tpm`, `root-required`, `soldered`), never a
   zero and never omitted. `sys.*` is read-only: no cell in this domain writes.
3. Collection members carry the same field set per platform; extras go in a `vendor` sub-record.
4. Cost is declared per source (`trivial < 50 ms`, `cheap < 1 s`, `slow > 1 s`), and slow sources
   (Fonts 23 s, Applications 2.2 s, `lscpu`/`lsblk` on huge hosts) are background-only, cached.
5. Prefer JSON (`-j`/`-J`/`--json`) where it exists; otherwise parse one command's stable text,
   never screen-scrape localized output (no `df` headers, no `pmset` prose beyond a token list).
6. Shared truth: `net.*` (§23.7) owns addresses/routes/wifi; `sys` links to it rather than
   duplicating. `sys.capabilities` is derived, not sourced.
