### L.2 Linux ground truth (measured in `debian:trixie`)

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
