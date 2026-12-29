# R-PROG-SUBCOMMANDS-arch — subcommand help pass (phase 2, arch)

**Snapshot:** `data/programs/arch-arm64-2026-12-26/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md` §4 step 4, §11 (subcommands: not capped)
**Harness:** `harvest/{extract_subcommands.py, organize_subcommands.py, probe_subcommands.sh, run_subcommands.sh, subcommands_report.py}`

```
sh harvest/run_subcommands.sh arch <image> none data/programs/arch-arm64-2026-12-26
```

Same image, same `prep-arch.sh` as the phase-1 harvest, fresh container (`sub-arch`), then the
in-container probe `probe_subcommands.sh` (1 s timeout, stdin `/dev/null`, `ulimit -f 512` = 256 KiB cap,
`LC_ALL` inherited, R-PROG-10 deny list on program **and** subcommand token, 6 parallel workers).

## Method

1. **Candidates (host)** — `extract_subcommands.py` parses the 10 captured program-level help outputs per
   program (protocol §4 step 4). Three tolerant sources: (a) command tables under a heading
   (`Commands:` / `Subcommands:` / `Most used commands:` / `Session Commands:` / `Built-in modules:` ... ;
   rows `name   description`, `name - description`, `name [args]  description`, `{a,b}  description`),
   (b) multicall applet runs under a `Currently defined functions:` heading (busybox / coreutils in a
   comma-separated block), (c) `{a|b|c}` alternations in a usage line. `help`, all-caps placeholders
   (`COMMAND`) and a placeholder stop list are excluded; `<a|b>` is not read as a command list (angle
   brackets are argument placeholders, e.g. `<device|image_file>` in ntfs-3g). Candidates are written per
   program to `programs/<name>/sub_candidates.json` and family-wide to `subcommands/candidates.tsv`
   (program, sub, source).
2. **Probe (container)** — every candidate, 4 forms: `<prog> <sub> --help`, `<prog> <sub> -h`,
   `<prog> help <sub>`, `<prog> <sub> help` → `programs/<name>/sub/<sub>/<fid>.{out,err,rc}` (rc file carries
   `"<exit> <argv>"`). No per-program cap: every candidate discovered is probed.
3. **Depth 2** — a depth-1 node is expanded when its own help output contains a command list with ≥2
   candidates (heading table or applet run); all of them are probed with the same 4 forms
   (`<prog> <sub> <sub2> --help`, `... -h`, `<prog> <sub> help <sub2>`, `<prog> <sub> <sub2> help`) and
   stored at `programs/<name>/sub/<sub>/<sub2>/<fid>.*`. Depth-2 candidates:
   `programs/<name>/sub_candidates_depth2.json`. Names that are already depth-1 siblings of the program
   are dropped (systemd tools reprint their whole help on any option, `busybox busybox --help` reprints the
   applet list — those are not sub-subcommand lists), so depth 2 only holds genuinely nested lists.
4. **Manifest** — `subcommands/subcommands.jsonl`: one line per probed form
   `{program, path:[sub(,sub2)], depth, form, argv, rc, bytes, sha256, text_file, stream, help_like, truncated}`.
   `help_like` is shape/stream based (usage line, ≥2 option lines, or commands/options vocabulary), not exit code.

## Counts

| metric | value |
|---|---|
| programs with a help capture | 2035 |
| programs with a command list (candidates found) | 39 |
| candidate subcommands | 243 |
| — from multicall applet runs (cloud-init) | 9 |
| — from command tables / usage alternations | 234 |
| programs probed | 39 |
| depth-1 nodes probed | 410 |
| depth-1 probes (4 forms each) | 1640 |
| depth-2 nodes probed | 168 |
| depth-2 probes | 672 |
| probes total | 2312 |
| depth-1 nodes with a help-like hit (≥1 of 4 forms) | 384 |
| depth-2 nodes with a help-like hit | 150 |
| help-like probes (form level) | 1082 / 571 |
| depth-1 nodes that expanded to a depth-2 list | 21 |
| depth-2 candidates probed | 168 |
| timeouts (rc 124) | 10 |
| probes empty on both streams | 23 |
| probes truncated at 256 KiB | 2 |

## Top programs by probed subcommand nodes

| program | depth-1 nodes | nodes with help-like output | depth-2 nodes | depth-2 nodes with help-like output | kind |
|---|---|---|---|---|---|
| `git` | 182 | 162 | 26 | 8 |  |
| `gio` | 17 | 17 | 0 | 0 |  |
| `netctl` | 17 | 17 | 119 | 119 |  |
| `homectl` | 15 | 15 | 0 | 0 |  |
| `p11-kit` | 14 | 13 | 0 | 0 |  |
| `machinectl` | 12 | 12 | 0 | 0 |  |
| `loginctl` | 11 | 11 | 0 | 0 |  |
| `scalar` | 11 | 7 | 0 | 0 |  |
| `cloud-init` | 10 | 10 | 8 | 8 | multicall |
| `gpg-wks-client` | 10 | 10 | 0 | 0 |  |

All programs with a command list (depth-1 nodes probed / nodes with help-like output):

`git` 182/162, `gio` 17/17, `netctl` 17/17, `homectl` 15/15, `p11-kit` 14/13, `machinectl` 12/12, `loginctl` 11/11, `scalar` 11/7, `cloud-init` 10/10, `gpg-wks-client` 10/10, `udevadm` 9/9, `netctl-auto` 8/8, `gpg-error` 7/7, `blkzone` 6/6, `importctl` 6/6, `systemd-id128` 6/6, `trust` 6/6, `gapplication` 5/5, `gdbus` 5/5, `guild` 5/5, `guile-tools` 5/5, `systemd-analyze` 5/5, `e4crypt` 4/4, `g13` 4/4, `iptunnel` 4/4, `rfkill` 3/3, `timedatectl` 3/3, `tput` 3/3, `varlinkctl` 3/3, `coresched` 2/2, `gnupg-key-manage` 2/2, `jsonschema` 2/2, `routel` 2/2, `gprofng` 1/0, `installkernel` 1/1, `kmod` 1/1, `resolvectl` 1/1, `systemd-cryptsetup` 1/1, `systemd-manifest` 1/1

## Failures and caveats

- Deny-listed programs (R-PROG-10) are never executed, so their subcommands are not probed: `apt-get, apt, dnf, yum, zypper, pacman, apk, emerge, systemctl, crontab, useradd, passwd, su, sudo, chmod, chown, mount, umount, modprobe, sysctl`
  and their subcommands. This is the security contract, not an extraction miss; package-manager subcommand
  help (apt, apk, pacman, zypper, dnf, emerge are deny-listed; `dnf5`/`microdnf` are not and were probed)
  is therefore thin by design. The subcommand pass extends the list with two multicall applets that signal
  processes and are safe to skip: `killall5` and `linuxrc` (busybox init alias — `busybox linuxrc -h`
  halted the probe shell in the first Ubuntu run; the probe checks the deny list on the subcommand token too).
- 1 programs had candidates but **no** help-like output on any of the 4 forms: `gprofng` (1).
- Timeouts (rc 124): 10 probes; empty on both streams: 23 probes.
- Multicall programs (`busybox`, `coreutils`) contribute applet names parsed from the comma-separated
  `Currently defined functions:` block; `busybox <applet> --help` is applet help, not a subcommand tree,
  and is reported as `multicall` above so it can be excluded from subcommand statistics.
- Depth-2 expansion is gated on a visible list (≥2 candidates in a command table); tools that accept a
  depth-2 subcommand without printing a list are not discovered beyond depth 1.
- Extraction is heuristic (help text has no schema): names on the placeholder stop list (`usage`,
  `options`, `command`, `file`, `args`, ...) and `help` (already a program-level form) are excluded;
  `version`, `list`, `status`, `info` are kept because they are real subcommands in these tools.
- Probes execute the program inside a throwaway container only; nothing here ran on the host.

## Files

- `subcommands/subcommands.jsonl` — manifest, one line per probed form
- `subcommands/candidates.tsv`, `subcommands/stats.json` — candidates + extraction counts
- `subcommands/tasks_depth1.tsv`, `subcommands/tasks_depth2.tsv` — probe task lists
- `subcommands/probe_stats.json` — counters above
- `programs/<name>/sub_candidates.json`, `programs/<name>/sub_candidates_depth2.json`
- `programs/<name>/sub/<sub>[/<sub2>]/<fid>.{out,err,rc}` — captured help text

