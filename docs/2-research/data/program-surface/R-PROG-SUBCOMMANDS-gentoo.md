# R-PROG-SUBCOMMANDS-gentoo — subcommand help pass (phase 2, gentoo)

**Snapshot:** `data/programs/gentoo-arm64-2026-12-23/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md` §4 step 4, §11 (subcommands: not capped)
**Harness:** `docs/3-implementation/dataset-harness/{extract_subcommands.py, organize_subcommands.py, probe_subcommands.sh, run_subcommands.sh, subcommands_report.py}`

```
sh docs/3-implementation/dataset-harness/run_subcommands.sh gentoo gentoo/stage3:latest none data/programs/gentoo-arm64-2026-12-23
```

Same image, same `prep-gentoo.sh` as the phase-1 harvest, fresh container (`sub-gentoo`), then the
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
| programs with a help capture | 1438 |
| programs with a command list (candidates found) | 26 |
| candidate subcommands | 137 |
| — from multicall applet runs (none) | 0 |
| — from command tables / usage alternations | 137 |
| programs probed | 26 |
| depth-1 nodes probed | 135 |
| depth-1 probes (4 forms each) | 540 |
| depth-2 nodes probed | 53 |
| depth-2 probes | 212 |
| probes total | 752 |
| depth-1 nodes with a help-like hit (≥1 of 4 forms) | 134 |
| depth-2 nodes with a help-like hit | 53 |
| help-like probes (form level) | 337 / 57 |
| depth-1 nodes that expanded to a depth-2 list | 14 |
| depth-2 candidates probed | 53 |
| timeouts (rc 124) | 3 |
| probes empty on both streams | 22 |
| probes truncated at 256 KiB | 1 |

## Top programs by probed subcommand nodes

| program | depth-1 nodes | nodes with help-like output | depth-2 nodes | depth-2 nodes with help-like output | kind |
|---|---|---|---|---|---|
| `q` | 18 | 18 | 0 | 0 |  |
| `eselect` | 17 | 16 | 53 | 53 |  |
| `emaint` | 11 | 11 | 0 | 0 |  |
| `udevadm` | 11 | 11 | 0 | 0 |  |
| `gpg-wks-client` | 10 | 10 | 0 | 0 |  |
| `gpg-error` | 7 | 7 | 0 | 0 |  |
| `blkzone` | 6 | 6 | 0 | 0 |  |
| `kernel-config` | 6 | 6 | 0 | 0 |  |
| `wheel` | 6 | 6 | 0 | 0 |  |
| `e4crypt` | 4 | 4 | 0 | 0 |  |

All programs with a command list (depth-1 nodes probed / nodes with help-like output):

`q` 18/18, `eselect` 17/16, `emaint` 11/11, `udevadm` 11/11, `gpg-wks-client` 10/10, `gpg-error` 7/7, `blkzone` 6/6, `kernel-config` 6/6, `wheel` 6/6, `e4crypt` 4/4, `hatchling` 4/4, `iptunnel` 4/4, `rc-config` 4/4, `profile-config` 3/3, `rfkill` 3/3, `tput` 3/3, `coresched` 2/2, `eclean` 2/2, `eshowkw` 2/2, `gnupg-key-manage` 2/2, `routel` 2/2, `setuptools-scm` 2/2, `systemd-hwdb` 2/2, `vcs-versioning` 2/2, `kmod` 1/1, `portageq` 1/1

## Failures and caveats

- Deny-listed programs (R-PROG-10) are never executed, so their subcommands are not probed: `apt-get, apt, dnf, yum, zypper, pacman, apk, emerge, systemctl, crontab, useradd, passwd, su, sudo, chmod, chown, mount, umount, modprobe, sysctl`
  and their subcommands. This is the security contract, not an extraction miss; package-manager subcommand
  help (apt, apk, pacman, zypper, dnf, emerge are deny-listed; `dnf5`/`microdnf` are not and were probed)
  is therefore thin by design. The subcommand pass extends the list with two multicall applets that signal
  processes and are safe to skip: `killall5` and `linuxrc` (busybox init alias — `busybox linuxrc -h`
  halted the probe shell in the first Ubuntu run; the probe checks the deny list on the subcommand token too).
- 0 programs had candidates but **no** help-like output on any of the 4 forms: none.
- Timeouts (rc 124): 3 probes; empty on both streams: 22 probes.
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

