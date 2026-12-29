### L.7 Static vs dynamic; crates

- **Initial population (S)**: `identity.*`, `os.*` (version, build, host.id), `hardware.*`,
  `firmware.*`, `security.*`, `locale.*`, `software.packages/extensions/fonts`, `devices`
  inventory, `storage.disks` identity, `net.ports`. Read once at init; re-read on an install/dock.
- **Watcher (dynamic)**: `power.*` (30 s poll or IOKit power-source notification),
  `storage.mounts`/`volumes.free_bytes` (DiskArbitration; udev + `/proc/mounts` on Linux),
  `devices.usb|bluetooth|thunderbolt` (IOKit notification; udev netlink `monitor`),
  `displays.*` (reconfigure), `net.*` §14.7, `os.uptime` (computed on read). Each dynamic leaf is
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
