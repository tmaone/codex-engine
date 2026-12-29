### L.6 Sources and JSON availability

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
