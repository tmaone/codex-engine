# R-PROG-SUBCOMMANDS-ubuntu — subcommand help pass (phase 2, ubuntu)

**Snapshot:** `data/programs/ubuntu-26.04-arm64-2026-12-26/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md` §4 step 4, §11 (subcommands: not capped)
**Harness:** `harvest/{extract_subcommands.py, organize_subcommands.py, probe_subcommands.sh, run_subcommands.sh, subcommands_report.py}`

```
sh harvest/vm/capture.sh ubuntu-26.04        # 2-R52 VM pilot: capture + subcommand pass in the Lima VM
```

The subcommand pass runs inside the provisioned Lima VM (protocol 32; no container), driven by
`harvest/vm/capture.sh` (stage `capture`), then the in-VM probe `probe_subcommands.sh` (1 s timeout,
stdin `/dev/null`, `ulimit -f 512` = 256 KiB cap, `LC_ALL` inherited, R-PROG-10 deny list on program
**and** subcommand token, 4 parallel workers). The previous container capture of this file
(`ubuntu-26.04-arm64-2026-12-23`, 21 programs / 1,796 probes) is superseded by this VM snapshot.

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
| programs with a help capture | 1732 |
| programs with a command list (candidates found) | 92 |
| candidate subcommands | 1044 |
| — from multicall applet runs (busybox, cloud-init, coreutils) | 379 |
| — from command tables / usage alternations | 665 |
| programs probed | 92 |
| depth-1 nodes probed | 1000 |
| depth-1 probes (4 forms each) | 4000 |
| depth-2 nodes probed | 19 |
| depth-2 probes | 76 |
| probes total | 4076 |
| depth-1 nodes with a help-like hit (≥1 of 4 forms) | 985 |
| depth-2 nodes with a help-like hit | 17 |
| help-like probes (form level) | 2660 / 59 |
| depth-1 nodes that expanded to a depth-2 list | 6 |
| depth-2 candidates probed | 19 |
| timeouts (rc 124) | 122 |
| probes empty on both streams | 211 |
| probes truncated at 256 KiB | 1 |

## Top programs by probed subcommand nodes

| program | depth-1 nodes | nodes with help-like output | depth-2 nodes | depth-2 nodes with help-like output | kind |
|---|---|---|---|---|---|
| `busybox` | 242 | 235 | 2 | 0 | multicall |
| `coreutils` | 97 | 96 | 0 | 0 | multicall |
| `lvm` | 44 | 44 | 0 | 0 |  |
| `pkgcli` | 29 | 29 | 0 | 0 |  |
| `trace-cmd` | 27 | 27 | 0 | 0 |  |
| `pdata_tools` | 24 | 24 | 0 | 0 |  |
| `loginctl` | 23 | 23 | 0 | 0 |  |
| `resolvectl` | 21 | 21 | 0 | 0 |  |
| `snapctl` | 20 | 20 | 0 | 0 |  |
| `plymouth` | 19 | 19 | 0 | 0 |  |

All programs with a command list (depth-1 nodes probed / nodes with help-like output):

`busybox` 242/235, `coreutils` 97/96, `lvm` 44/44, `pkgcli` 29/29, `trace-cmd` 27/27, `pdata_tools` 24/24, `loginctl` 23/23, `resolvectl` 21/21, `snapctl` 20/20, `plymouth` 19/19, `gio` 17/17, `ufw` 17/17, `pro` 15/15, `ua` 15/15, `ubuntu-advantage` 15/15, `udevadm` 11/11, `udisksctl` 11/11, `cloud-init` 10/10, `gpg-wks-client` 10/10, `boltctl` 9/9, `grub-fstest` 9/9, `networkctl` 9/9, `scalar` 9/5, `timedatectl` 9/9, `apt-mark` 8/8, `cpupower` 8/8, `apt-cache` 7/7, `javastat-bpfcc` 7/7, `nodestat-bpfcc` 7/7, `perlstat-bpfcc` 7/7, `phpstat-bpfcc` 7/7, `pythonstat-bpfcc` 7/7, `rubystat-bpfcc` 7/7, `tclstat-bpfcc` 7/7, `ustat` 7/7, `blkzone` 6/6, `git` 6/6, `hostnamectl` 6/6, `javaflow-bpfcc` 6/6, `perlflow-bpfcc` 6/6, `phpflow-bpfcc` 6/6, `pythonflow-bpfcc` 6/6, `rubyflow-bpfcc` 6/6, `systemd-id128` 6/6, `tclflow-bpfcc` 6/6, `twist3` 6/6, `twistd3` 6/6, `uflow` 6/6, `busctl` 5/5, `gapplication` 5/5, `gdbus` 5/5, `localectl` 5/5, `systemd-confext` 5/5, `systemd-sysext` 5/5, `e4crypt` 4/4, `gresource` 4/4, `grub-editenv` 4/4, `javagc-bpfcc` 4/4, `nodegc-bpfcc` 4/4, `pythongc-bpfcc` 4/4, `rubygc-bpfcc` 4/4, `systemd-analyze` 4/4, `systemd-creds` 4/4, `ugc` 4/4, `appstreamcli` 3/3, `cobjnew-bpfcc` 3/3, `javaobjnew-bpfcc` 3/3, `linux-update-symlinks` 3/3, `mbim-network` 3/3, `pybabel` 3/3, `pybabel-python3` 3/3, `qmi-network` 3/3, `rtla` 3/3, `rubyobjnew-bpfcc` 3/3, `tclobjnew-bpfcc` 3/3, `tput` 3/3, `uobjnew` 3/3, `apt-cdrom` 2/2, `coresched` 2/2, `jsonschema` 2/2, `netplan` 2/2, `routel` 2/2, `systemd-hwdb` 2/2, `xauth` 2/0, `apt-config` 1/1, `dpkg-maintscript-helper` 1/1, `gprofng` 1/0, `javathreads-bpfcc` 1/1, `kmod` 1/1, `netaddr` 1/1, `uthreads` 1/1, `varlinkctl` 1/1

## Failures and caveats

- Deny-listed programs (R-PROG-10) are never executed, so their subcommands are not probed: `apt-get, apt, dnf, yum, zypper, pacman, apk, emerge, systemctl, crontab, useradd, passwd, su, sudo, chmod, chown, mount, umount, modprobe, sysctl`
  and their subcommands. This is the security contract, not an extraction miss; package-manager subcommand
  help (apt, apk, pacman, zypper, dnf, emerge are deny-listed; `dnf5`/`microdnf` are not and were probed)
  is therefore thin by design. The subcommand pass extends the list with two multicall applets that signal
  processes and are safe to skip: `killall5` and `linuxrc` (busybox init alias — `busybox linuxrc -h`
  halted the probe shell in the first Ubuntu run; the probe checks the deny list on the subcommand token too).
- 2 programs had candidates but **no** help-like output on any of the 4 forms: `xauth` (2), `gprofng` (1).
- Timeouts (rc 124): 122 probes; empty on both streams: 211 probes.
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

