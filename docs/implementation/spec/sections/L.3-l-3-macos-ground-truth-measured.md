### L.3 macOS ground truth (measured on host)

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
