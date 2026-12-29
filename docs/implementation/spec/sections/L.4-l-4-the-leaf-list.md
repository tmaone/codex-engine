### L.4 The leaf list

Annotation `[macOS source | Linux source | cost | perm | TTL]`. TTL: **S** static/24 h, **H** 1 h,
**M** 1 min, **D** 30 s. `<id>` = natural key (disk serial/by-id, interface name, USB `bus-port` or
`vid:pid:serial` where serial is unique, PCI `domain:bus:slot.fn`). `net.*` stays owned by §14.7; `sys` keeps only the port inventory.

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
├── net.ports.<id> {hardware_port,mac,device} [networksetup -listallhardwareports; ifconfig -a | /sys/class/net/*/{address,type,operstate}; ethtool <dev> | 47/5 ms | user | S]   # addresses/routes/wifi/DNS → net.* §14.7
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
│   ├─ firewall, disk_encryption  [/usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate (user read/root write); fdesetup status | ufw status; nft -j; lsblk -J type crypt; cryptsetup status | 10–50 ms | user/root | S]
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
