# R-PROG-SANDBOX-macos — denied-program help probing in a seatbelt sandbox and the documentation audit of the non-runnable programs (macOS)

**Snapshot:** `data/programs/macos-27.3-arm64-2026-12-23/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md` · **Safety item:** `2-R24` / `R-PROG-10`
**Harness:** `python3 docs/3-implementation/dataset-harness/denied_probe_macos.py data/programs/macos-27.3-arm64-2026-12-23` · **Run:** 2026-12-23T16:33:11Z
**Host:** macOS 27.3.1 (build 26C91) · Darwin 27.3.0 arm64 · native
**Companion notes:** `data/programs/macos-27.3-arm64-2026-12-23/_notes.md`, `R-PROG-DATASET-macos.md`

## Why this exists

`harvest_macos.py` never invokes the R-PROG-10 deny list, so **107 of the 1,566 program names** had no help capture (`programs/<name>/help/` absent) — they had documentation via man pages only where one exists. Owner steering: nothing is dropped from documentation capture. So the denied names are probed here **inside** a seatbelt sandbox that denies every file write (one literal exception, `/dev/null`) and every socket and allows reads, with the same contract (10 forms, 1 s, killpg, empty env, scratch cwd, 256 KiB cap) as the ordinary sweep. A program that cannot run under that sandbox (setuid binary) is recorded, not worked around; nothing is executed without the sandbox.

This refines (does not contradict) the protocol wording "nothing in the deny list is executed" (spec 22 §4): the deny list still governs the un-sandboxed main sweep, where those names are never invoked; the sandboxed pass is the only place they run, and only with no writable path and no socket.

## Sandbox contract (as run)

```
(version 1)
(allow default)
(deny file-write*)
(allow file-write* (literal "/dev/null"))   ; single character device: every byte is discarded, nothing persists
(deny network*)
```

`sandbox-exec -f <profile> <abs-path> <form>`, profile written per run into the probe scratch dir; stdout/stderr are pipes read by the harness, so the child needs no writable file to emit its help text. 1 s timeout, `setsid` + `killpg(SIGKILL)`, stdin `/dev/null`, cwd = fresh scratch dir per form, env exactly `PATH=/usr/bin:/bin:/usr/sbin:/sbin LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 MANPAGER=cat TMPDIR=<scratch>`, 256 KiB per-stream cap, `RLIMIT_CORE 0`.

`deny file-write*` covers **every** path — the probe scratch dir is not writable either. The one allow rule is `(literal "/dev/null")`: five programs re-open the null device `O_RDWR` (`sshd-session`, `sshd-auth`, `ssh-pkcs11-helper`, `ssh-sk-helper`, the shell script `security-checksystem`) and die with `… /dev/null: Operation not permitted` under the bare profile; with the literal exemption four of them print real usage text. `/dev/null` discards every byte, so nothing persists; no other path, device or directory is writable. `--strict-writes` rebuilds the profile without that line.

| gate / canary (before the sweep) | result |
|---|---|
| `/usr/bin/sandbox-exec` present | yes |
| exec canary (`sandbox-exec … /usr/bin/true`) | rc=0 |
| read canary (`… /bin/cat /etc/hosts`) | rc=0, 213 B read |
| write canary (`… /bin/sh -c "printf x > <scratch>/write-canary"`) | file created: **False** — write denied |
| network canary (`… /usr/bin/nc -vz -w1 1.1.1.1 53`) | denied evidence: True |
| **sandbox established** | **yes** |
| profile sha256 | `d7b420c3622cf0e2aa1a0d47d375246df27ab204aad0884cffecd2ff218b7b40` |
| gate record | `raw/meta/denied_probe_gate.json` |

Seatbelt is defence in depth, not a security boundary (2-R24): the profile language is undocumented, `sandbox-exec(1)` is marked DEPRECATED (2017-03-09) and still functional on 27.3.1. One measured limit of applying a sandbox to an already-running host binary:

- **setuid binaries cannot be sandboxed at all**: `sandbox-exec` fails at `execvp` with `Operation not permitted`, rc 71 (measured for `sudo` even under a bare `(allow default)` profile — it is the exec, not the deny rules). Seven denied names are such helpers.

## Counts

| metric | value |
|---|---|
| denied names on this surface (R-PROG-10 list resolved against the 1,566 names) | **107** |
| sandbox established | **yes** |
| sandbox unavailable → `help: denied (no sandbox)` | **0** |
| denied programs probed (10 forms, ids 11..20) | **107** × 10 = 1070 probes |
| probed-ok (ran under the sandbox: not refused, not SIGKILLed) | **89** |
| programs with any output on either stream | 92 |
| help-like (shape classifier on out+err) | **72** |
| sandbox refused the exec (setuid, rc 71) | 7 programs |
| SIGKILL at exec (all forms rc 137) | 11 programs |
| timeouts (rc 124) | 19 forms |
| help bytes captured | 2223 KiB |

`probed-ok` = the sandbox accepted the target and something ran: excludes the setuid `sandbox-exec` refusal (rc 71) and programs SIGKILLed at exec. `help-like` is the loose shape classifier of the subcommand pass (`subcommands_macos.help_like`: a `usage` line, an options/commands header, or `-x, --long` pairs; runs of errors are not help) — it is conservative: `defaults` prints a `Syntax:` block for its subcommands and is not counted, so 72 is a floor; 92 programs produced at least one byte on either stream.

## Documentation coverage — denied programs (never invoked by the main sweep)

| | n |
|---|---|
| denied programs | 107 |
| man page attached (`programs/<name>/man/…`) | **96 / 107** (89.7 %) |
| man page exists in `os/man/` but is not attached | 0 |
| help-like help text from the sandbox probe | **72** |
| with man **or** help-like | **100 / 107** (93.5 %) |
| with some documentation (man, help-like, completions or doc dir) | **100 / 107** |
| **no documentation at all** | **7** |

## Documentation coverage — SIGKILLed-at-exec programs (rc 137)

| | n |
|---|---|
| programs with any form SIGKILLed at exec (rc 137) | **302** |
| man page attached | **210 / 302** (69.5 %) |
| man page exists in `os/man/` but is not attached | 0 |
| help-like output from the main sweep | 0 (exec is killed before any output) |
| documented without a man page (completions / doc dir) | 0 |
| **no documentation at all** | **92** |

## The no-documentation set

Union of denied + SIGKILLed programs, with no man page attached, no help-like help text, no completion and no doc dir: **99** programs.

| program | path | class | status | what was tried |
|---|---|---|---|---|
| `AirPlayXPCHelper` | `/usr/libexec/AirPlayXPCHelper` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `ContainerMigrationService` | `/usr/libexec/ContainerMigrationService` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `ContinuityCaptureAgent` | `/usr/libexec/ContinuityCaptureAgent` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `DumpPanic` | `/usr/libexec/DumpPanic` | system-internal | denied | sandbox probe: 10 forms, no help-like output |
| `DumpPanicRecoveryOS` | `/usr/libexec/DumpPanicRecoveryOS` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `IOAccelMemoryInfoCollector` | `/usr/libexec/IOAccelMemoryInfoCollector` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `IOMFB_bics_daemon` | `/usr/libexec/IOMFB_bics_daemon` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `KeychainStasher` | `/usr/libexec/KeychainStasher` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `MSUEarlyBootTask` | `/usr/libexec/MSUEarlyBootTask` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `MobileGestaltHelper` | `/usr/libexec/MobileGestaltHelper` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `MobileStorageMounter` | `/usr/libexec/MobileStorageMounter` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `PowerUIAgent` | `/usr/libexec/PowerUIAgent` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `agentmanagerd` | `/usr/libexec/agentmanagerd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `aned` | `/usr/libexec/aned` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `aneuserd` | `/usr/libexec/aneuserd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `appleaccountd` | `/usr/libexec/appleaccountd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `appleh13camerad` | `/usr/sbin/appleh13camerad` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `appleh16camerad` | `/usr/sbin/appleh16camerad` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `appleidsetupd` | `/usr/libexec/appleidsetupd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `asktod` | `/usr/libexec/asktod` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `avconferenced` | `/usr/libexec/avconferenced` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `backgroundassets.user` | `/usr/libexec/backgroundassets.user` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `bluetoothaudiod` | `/usr/sbin/bluetoothaudiod` | user-facing | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `bluetoothd` | `/usr/sbin/bluetoothd` | user-facing | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `btmdiagnose` | `/usr/bin/btmdiagnose` | user-facing | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `callverificationd` | `/usr/libexec/callverificationd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `cameracaptured` | `/usr/libexec/cameracaptured` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `cameraispd` | `/usr/libexec/cameraispd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `cameraispdarwinsimd` | `/usr/libexec/cameraispdarwinsimd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `centaurid` | `/usr/libexec/centaurid` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `coreduetd` | `/usr/libexec/coreduetd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `corercd` | `/usr/libexec/corercd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `corerepaird` | `/usr/libexec/corerepaird` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `corestoragehelperd` | `/usr/libexec/corestoragehelperd` | system-internal | denied | sandbox probe: 10 forms, no help-like output |
| `dasd` | `/usr/libexec/dasd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `dbtelemetryd` | `/usr/libexec/dbtelemetryd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `devicerecoverytool` | `/usr/libexec/devicerecoverytool` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `diskimagespawner` | `/usr/libexec/diskimagespawner` | system-internal | denied | sandbox probe: 10 forms, no help-like output |
| `displaypolicyd` | `/usr/libexec/displaypolicyd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `fairplaydeviceidentityd` | `/usr/libexec/fairplaydeviceidentityd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `filevaultd` | `/usr/libexec/filevaultd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `fpassetmanagerd` | `/usr/libexec/fpassetmanagerd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `frauddefensed` | `/usr/libexec/frauddefensed` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `fskit_helper` | `/usr/libexec/fskit_helper` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `gamecontrolleragentd` | `/usr/libexec/gamecontrolleragentd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `gamed` | `/usr/libexec/gamed` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `gamesaved` | `/usr/libexec/gamesaved` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `griddatad` | `/usr/libexec/griddatad` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `handwritingd` | `/usr/libexec/handwritingd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `icloudmailagent` | `/usr/libexec/icloudmailagent` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `inboxupdaterd` | `/usr/libexec/inboxupdaterd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `init_featureflags` | `/usr/libexec/init_featureflags` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `kcgend` | `/usr/libexec/kcgend` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `kernelmanager_helper` | `/usr/libexec/kernelmanager_helper` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `keybagd` | `/usr/libexec/keybagd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `keyboardservicesd` | `/usr/libexec/keyboardservicesd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `keychainsharingmessagingd` | `/usr/libexec/keychainsharingmessagingd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `knowledge-agent` | `/usr/libexec/knowledge-agent` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `locationaccessstored` | `/usr/libexec/locationaccessstored` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `mlhostd` | `/usr/libexec/mlhostd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `mlruntimed` | `/usr/libexec/mlruntimed` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `mobile_obliterator` | `/usr/libexec/mobile_obliterator` | system-internal | denied | sandbox probe: 10 forms, no help-like output |
| `mobile_storage_proxy` | `/usr/libexec/mobile_storage_proxy` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `mobileassetd` | `/usr/libexec/mobileassetd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `mobilerepaird` | `/usr/libexec/mobilerepaird` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `modelcatalogdump` | `/usr/bin/modelcatalogdump` | user-facing | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `modelmanagerdump` | `/usr/bin/modelmanagerdump` | user-facing | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `msutil` | `/usr/libexec/msutil` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `multiversed` | `/usr/libexec/multiversed` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `online-auth-agent` | `/usr/libexec/online-auth-agent` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `peakpowermanagerd` | `/usr/libexec/peakpowermanagerd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `powerexperienced` | `/usr/libexec/powerexperienced` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `promotedcontentd` | `/usr/libexec/promotedcontentd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `remotecompositorclientd` | `/usr/libexec/remotecompositorclientd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `reset-ssh-configuration` | `/usr/libexec/reset-ssh-configuration` | system-internal | denied | sandbox probe: 10 forms, no help-like output |
| `rootless-init` | `/usr/libexec/rootless-init` | system-internal | denied | sandbox probe: 10 forms, no help-like output |
| `sharereportingd` | `/usr/libexec/sharereportingd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `siriusergroundingd` | `/usr/libexec/siriusergroundingd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `smb-migrate-preferences` | `/usr/libexec/smb-migrate-preferences` | system-internal | denied | sandbox probe: 10 forms, no help-like output |
| `spatialpreviewd` | `/usr/libexec/spatialpreviewd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `sportsd` | `/usr/libexec/sportsd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `spotlightknowledged.importer` | `/usr/libexec/spotlightknowledged.importer` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `spotlightknowledged.updater` | `/usr/libexec/spotlightknowledged.updater` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `srp-mdns-proxy` | `/usr/libexec/srp-mdns-proxy` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `startupdiskhelper` | `/usr/libexec/startupdiskhelper` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `symptomsd-diag` | `/usr/libexec/symptomsd-diag` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `sysstatuscheck` | `/usr/libexec/sysstatuscheck` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `teslad` | `/usr/libexec/teslad` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `textcontextd` | `/usr/libexec/textcontextd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `thermalmonitord` | `/usr/libexec/thermalmonitord` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `tracd` | `/usr/libexec/tracd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `triald_system` | `/usr/libexec/triald_system` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `tzinit` | `/usr/libexec/tzinit` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `tzlinkd` | `/usr/libexec/tzlinkd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `tznotify` | `/usr/libexec/tznotify` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `uarpassetmanagerd` | `/usr/libexec/uarpassetmanagerd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `usermanagerd` | `/usr/libexec/usermanagerd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `wallpaperexportd` | `/usr/libexec/wallpaperexportd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |
| `xpcroleaccountd` | `/usr/libexec/xpcroleaccountd` | system-internal | killed | main sweep: SIGKILL at exec (rc 137), 10 forms |

Whole-snapshot cross-check: of all **1566** program records, **1280** have a man page attached and **194** have no documentation of any kind — 99 are the non-runnable set above (denied + SIGKILLed), the other 95 are probed programs whose 10 forms yielded no help-like text and which have no man page: `AdvancedCommandsMigrator`, `AirPlayXPCHelper`, `ContainerMigrationService`, `ContinuityCaptureAgent`, `DumpPanic`, `DumpPanicRecoveryOS`, `IOAccelMemoryInfoCollector`, `IOMFB_bics_daemon`, `KeychainStasher`, `MSUEarlyBootTask`, `MobileAssetEarlyBootTask`, `MobileGestaltHelper`, `MobileStorageMounter`, `PowerUIAgent`, `agentmanagerd`, `aidearlyboot`, `amsdstat`, `aned`, `aneuserd`, `aonsensed`, `appleaccountd`, `appleh13camerad`, `appleh16camerad`, `appleidsetupd`, `asktod`, `atcrtcomm`, `audinstaller`, `avconferenced`, `backgroundassets.user`, `bluetoothaudiod`, `bluetoothd`, `btmdiagnose`, `bubbled`, `bundler`, `callverificationd`, `cameracaptured`, `cameraispd`, `cameraispdarwinsimd`, `centaurid`, `coreduetd`, ….

## Denied programs — per-program result (107)

| program | path | forms | rc set | help-like | bytes | man | note |
|---|---|---|---|---|---|---|---|
| `DumpPanic` | `/usr/libexec/DumpPanic` | 10 | 137 | no | 0 | **no** | SIGKILL at exec |
| `ReportMemoryException` | `/usr/libexec/ReportMemoryException` | 10 | 255 | no | 530 | yes |  |
| `arp` | `/usr/sbin/arp` | 10 | 1 | yes | 2539 | yes |  |
| `asr` | `/usr/sbin/asr` | 10 | 0,64 | yes | 9896 | yes |  |
| `at` | `/usr/bin/at` | 10 | 71 | no | 720 | yes | sandbox refused setuid exec (rc 71) |
| `batch` | `/usr/bin/batch` | 10 | 71 | no | 750 | yes | sandbox refused setuid exec (rc 71) |
| `bless` | `/usr/sbin/bless` | 10 | 1,255 | yes | 7856 | yes |  |
| `chflags` | `/usr/bin/chflags` | 10 | 1 | yes | 732 | yes |  |
| `chgrp` | `/usr/bin/chgrp` | 10 | 1 | yes | 714 | yes |  |
| `chmod` | `/bin/chmod` | 10 | 1 | yes | 1648 | yes |  |
| `chown` | `/usr/sbin/chown` | 10 | 1 | yes | 1378 | yes |  |
| `corestoragehelperd` | `/usr/libexec/corestoragehelperd` | 10 | 137 | no | 0 | **no** | SIGKILL at exec |
| `crontab` | `/usr/bin/crontab` | 10 | 71 | no | 770 | yes | sandbox refused setuid exec (rc 71) |
| `csrutil` | `/usr/bin/csrutil` | 10 | 64 | yes | 11065 | yes |  |
| `dd` | `/bin/dd` | 10 | 1 | yes | 245 | yes |  |
| `defaults` | `/usr/bin/defaults` | 10 | 0,255 | no | 19140 | yes |  |
| `diskimagesiod` | `/usr/libexec/diskimagesiod` | 10 | 1 | no | 0 | yes |  |
| `diskimagespawner` | `/usr/libexec/diskimagespawner` | 10 | 137 | no | 0 | **no** | SIGKILL at exec |
| `diskutil` | `/usr/sbin/diskutil` | 10 | 1 | yes | 675 | yes |  |
| `dscacheutil` | `/usr/bin/dscacheutil` | 10 | 0,64 | yes | 1530 | yes |  |
| `dscl` | `/usr/bin/dscl` | 10 | 0 | no | 532 | yes |  |
| `fdesetup` | `/usr/bin/fdesetup` | 10 | 0,14 | yes | 3753 | yes |  |
| `fdisk` | `/usr/sbin/fdisk` | 10 | 1 | yes | 4064 | yes |  |
| `fsck` | `/sbin/fsck` | 10 | 8,22 | yes | 448 | yes |  |
| `fsck_apfs` | `/sbin/fsck_apfs` | 10 | 64,66 | yes | 9370 | yes |  |
| `fsck_cs` | `/sbin/fsck_cs` | 10 | 1 | yes | 540 | yes |  |
| `fsck_exfat` | `/sbin/fsck_exfat` | 10 | 1 | yes | 923 | yes |  |
| `fsck_fskit` | `/sbin/fsck_fskit` | 10 | 8 | yes | 1780 | yes |  |
| `fsck_hfs` | `/sbin/fsck_hfs` | 10 | 1,8 | yes | 5209 | yes |  |
| `fsck_msdos` | `/sbin/fsck_msdos` | 10 | 8 | yes | 1025 | yes |  |
| `fsck_udf` | `/sbin/fsck_udf` | 10 | 250,252 | yes | 879 | yes |  |
| `getty` | `/usr/libexec/getty` | 10 | 1 | no | 0 | yes |  |
| `halt` | `/sbin/halt` | 10 | 1 | yes | 432 | yes |  |
| `hdiutil` | `/usr/bin/hdiutil` | 10 | 0,1 | yes | 6002 | yes |  |
| `ifconfig` | `/sbin/ifconfig` | 10 | 1 | yes | 2651 | yes |  |
| `install` | `/usr/bin/install` | 10 | 64 | yes | 5933 | yes |  |
| `installer-core` | `/usr/libexec/installer-core` | 10 | 1 | yes | 780 | yes |  |
| `ipconfig` | `/usr/sbin/ipconfig` | 10 | 1 | yes | 2050 | yes |  |
| `java_home` | `/usr/libexec/java_home` | 10 | 0,1 | yes | 3414 | yes |  |
| `kextload` | `/sbin/kextload` | 10 | 0,2,64 | yes | 2957 | yes |  |
| `kill` | `/bin/kill` | 10 | 2 | yes | 1138 | yes |  |
| `killall` | `/usr/bin/killall` | 10 | 1 | yes | 1339 | yes |  |
| `kmutil` | `/usr/bin/kmutil` | 10 | 0,1 | yes | 9513 | yes |  |
| `launchctl` | `/bin/launchctl` | 10 | 0,1 | yes | 45105 | yes |  |
| `login` | `/usr/bin/login` | 10 | 71 | no | 750 | yes | sandbox refused setuid exec (rc 71) |
| `mdmclient` | `/usr/libexec/mdmclient` | 10 | 0 | no | 4097 | yes |  |
| `mobile_obliterator` | `/usr/libexec/mobile_obliterator` | 10 | 137 | no | 0 | **no** | SIGKILL at exec |
| `mount` | `/sbin/mount` | 10 | 64,66 | yes | 1335 | yes |  |
| `mount_url` | `/usr/libexec/mount_url` | 10 | 1 | yes | 764 | yes |  |
| `mv` | `/bin/mv` | 10 | 64 | yes | 1105 | yes |  |
| `ndp` | `/usr/sbin/ndp` | 10 | 0 | yes | 2421 | yes |  |
| `networksetup` | `/usr/sbin/networksetup` | 10 | 0,5 | yes | 77684 | yes |  |
| `newfs_apfs` | `/sbin/newfs_apfs` | 10 | 64,66 | yes | 1899 | yes |  |
| `newfs_exfat` | `/sbin/newfs_exfat` | 10 | 1 | yes | 2379 | yes |  |
| `newfs_fskit` | `/sbin/newfs_fskit` | 10 | 1 | yes | 1750 | yes |  |
| `newfs_hfs` | `/sbin/newfs_hfs` | 10 | 1 | yes | 7447 | yes |  |
| `newfs_msdos` | `/sbin/newfs_msdos` | 10 | 1 | yes | 3318 | yes |  |
| `newfs_udf` | `/sbin/newfs_udf` | 10 | 1,22 | yes | 8395 | yes |  |
| `nvram` | `/usr/sbin/nvram` | 10 | 1 | yes | 5309 | yes |  |
| `passwd` | `/usr/bin/passwd` | 10 | 0,1 | yes | 2496 | yes |  |
| `pboard` | `/usr/libexec/pboard` | 10 | 137 | no | 0 | yes | SIGKILL at exec |
| `pcapd` | `/usr/libexec/pcapd` | 10 | 137 | no | 0 | yes | SIGKILL at exec |
| `pfctl` | `/sbin/pfctl` | 10 | 1 | yes | 2725 | yes |  |
| `pkill` | `/usr/bin/pkill` | 10 | 0,1,2 | yes | 2876 | yes |  |
| `pmset` | `/usr/bin/pmset` | 10 | 1 | yes | 610 | yes |  |
| `purge` | `/usr/sbin/purge` | 10 | 1 | no | 540 | yes |  |
| `reboot` | `/sbin/reboot` | 10 | 1 | yes | 464 | yes |  |
| `reset-ssh-configuration` | `/usr/libexec/reset-ssh-configuration` | 10 | 1 | no | 580 | **no** |  |
| `rm` | `/bin/rm` | 10 | 1,64 | yes | 703 | yes |  |
| `rmdir` | `/bin/rmdir` | 10 | 1 | yes | 541 | yes |  |
| `rootless-init` | `/usr/libexec/rootless-init` | 10 | 137 | no | 0 | **no** | SIGKILL at exec |
| `route` | `/sbin/route` | 10 | 64 | yes | 783 | yes |  |
| `scutil` | `/usr/sbin/scutil` | 10 | 0,64 | yes | 9150 | yes |  |
| `security` | `/usr/bin/security` | 10 | 0,1,2 | yes | 39077 | yes |  |
| `security-checksystem` | `/usr/libexec/security-checksystem` | 10 | 0 | no | 0 | yes |  |
| `security-sysdiagnose` | `/usr/libexec/security-sysdiagnose` | 10 | 0,124 | no | 1835008 | yes | 9 timeout(s) |
| `security_authtrampoline` | `/usr/libexec/security_authtrampoline` | 10 | 71 | no | 970 | yes | sandbox refused setuid exec (rc 71) |
| `shutdown` | `/sbin/shutdown` | 10 | 1 | no | 250 | yes |  |
| `smb-migrate-preferences` | `/usr/libexec/smb-migrate-preferences` | 10 | 0 | no | 500 | **no** |  |
| `smb-sync-preferences` | `/usr/libexec/smb-sync-preferences` | 10 | 0 | yes | 1598 | yes |  |
| `softwareupdate` | `/usr/sbin/softwareupdate` | 10 | 0 | yes | 19124 | yes |  |
| `spctl` | `/usr/sbin/spctl` | 10 | 2 | yes | 11451 | yes |  |
| `spindump_agent` | `/usr/libexec/spindump_agent` | 10 | 137 | no | 0 | yes | SIGKILL at exec |
| `ssh-keysign` | `/usr/libexec/ssh-keysign` | 10 | 255 | no | 440 | yes |  |
| `ssh-pkcs11-helper` | `/usr/libexec/ssh-pkcs11-helper` | 10 | 0,1 | yes | 492 | yes |  |
| `ssh-sk-helper` | `/usr/libexec/ssh-sk-helper` | 10 | 1,255 | yes | 444 | yes |  |
| `sshd-auth` | `/usr/libexec/sshd-auth` | 10 | 1,255 | yes | 1568 | **no** |  |
| `sshd-keygen-wrapper` | `/usr/libexec/sshd-keygen-wrapper` | 10 | 70 | yes | 395 | **no** |  |
| `sshd-session` | `/usr/libexec/sshd-session` | 10 | 1,255 | yes | 1503 | **no** |  |
| `su` | `/usr/bin/su` | 10 | 71 | no | 720 | yes | sandbox refused setuid exec (rc 71) |
| `sudo` | `/usr/bin/sudo` | 10 | 71 | no | 740 | yes | sandbox refused setuid exec (rc 71) |
| `swtransparency-sysdiagnose` | `/usr/libexec/swtransparency-sysdiagnose` | 10 | 0,64 | yes | 1459 | yes |  |
| `sysadminctl` | `/usr/sbin/sysadminctl` | 10 | 0 | yes | 19280 | **no** |  |
| `sysctl` | `/usr/sbin/sysctl` | 10 | 1 | yes | 1079 | yes |  |
| `sysdiagnose` | `/usr/bin/sysdiagnose` | 10 | 0,1,64 | yes | 18986 | yes |  |
| `sysdiagnose_helper` | `/usr/libexec/sysdiagnose_helper` | 10 | 124 | no | 0 | yes | 10 timeout(s) |
| `sysdiagnosed` | `/usr/libexec/sysdiagnosed` | 10 | 137 | no | 0 | yes | SIGKILL at exec |
| `systemsetup` | `/usr/sbin/systemsetup` | 10 | 0 | no | 590 | yes |  |
| `tftpd` | `/usr/libexec/tftpd` | 10 | 1 | no | 466 | yes |  |
| `tmutil` | `/usr/bin/tmutil` | 10 | 0,64 | yes | 5210 | yes |  |
| `transparency-sysdiagnose` | `/usr/libexec/transparency-sysdiagnose` | 10 | 137 | no | 0 | yes | SIGKILL at exec |
| `truncate` | `/usr/bin/truncate` | 10 | 1 | yes | 1264 | yes |  |
| `uasysdiagnose` | `/usr/sbin/uasysdiagnose` | 10 | 0 | no | 582 | yes |  |
| `umount` | `/sbin/umount` | 10 | 0,1 | yes | 812 | yes |  |
| `unlink` | `/bin/unlink` | 10 | 1 | yes | 395 | yes |  |
| `watchdogd` | `/usr/libexec/watchdogd` | 10 | 137 | no | 0 | yes | SIGKILL at exec |
| `zic` | `/usr/sbin/zic` | 10 | 0,1 | yes | 2054 | yes |  |

## SIGKILLed-at-exec programs without a man page (92) — all 10 forms rc 137, 0 bytes captured

`AirPlayXPCHelper`, `ContainerMigrationService`, `ContinuityCaptureAgent`, `DumpPanicRecoveryOS`, `IOAccelMemoryInfoCollector`, `IOMFB_bics_daemon`, `KeychainStasher`, `MSUEarlyBootTask`, `MobileGestaltHelper`, `MobileStorageMounter`, `PowerUIAgent`, `agentmanagerd`, `aned`, `aneuserd`, `appleaccountd`, `appleh13camerad`, `appleh16camerad`, `appleidsetupd`, `asktod`, `avconferenced`, `backgroundassets.user`, `bluetoothaudiod`, `bluetoothd`, `btmdiagnose`, `callverificationd`, `cameracaptured`, `cameraispd`, `cameraispdarwinsimd`, `centaurid`, `coreduetd`, `corercd`, `corerepaird`, `dasd`, `dbtelemetryd`, `devicerecoverytool`, `displaypolicyd`, `fairplaydeviceidentityd`, `filevaultd`, `fpassetmanagerd`, `frauddefensed`, `fskit_helper`, `gamecontrolleragentd`, `gamed`, `gamesaved`, `griddatad`, `handwritingd`, `icloudmailagent`, `inboxupdaterd`, `init_featureflags`, `kcgend`, `kernelmanager_helper`, `keybagd`, `keyboardservicesd`, `keychainsharingmessagingd`, `knowledge-agent`, `locationaccessstored`, `mlhostd`, `mlruntimed`, `mobile_storage_proxy`, `mobileassetd`, `mobilerepaird`, `modelcatalogdump`, `modelmanagerdump`, `msutil`, `multiversed`, `online-auth-agent`, `peakpowermanagerd`, `powerexperienced`, `promotedcontentd`, `remotecompositorclientd`, `sharereportingd`, `siriusergroundingd`, `spatialpreviewd`, `sportsd`, `spotlightknowledged.importer`, `spotlightknowledged.updater`, `srp-mdns-proxy`, `startupdiskhelper`, `symptomsd-diag`, `sysstatuscheck`, `teslad`, `textcontextd`, `thermalmonitord`, `tracd`, `triald_system`, `tzinit`, `tzlinkd`, `tznotify`, `uarpassetmanagerd`, `usermanagerd`, `wallpaperexportd`, `xpcroleaccountd`

## Failures and caveats

- **Sandbox unavailable: 0.** The gate passed, so every denied name was probed.
- **7 programs are setuid helpers that `sandbox-exec` cannot launch at all** (rc 71, `execvp() of … failed: Operation not permitted`): `at`, `batch`, `crontab`, `login`, `security_authtrampoline`, `su`, `sudo`. Their stderr is recorded in `help/{11..20}.err`; the refusal is the sandbox working as designed, not a harness error.
- **11 denied programs are SIGKILLed at exec under the sandbox too** (rc 137): `DumpPanic`, `corestoragehelperd`, `diskimagespawner`, `mobile_obliterator`, `pboard`, `pcapd`, `rootless-init`, `spindump_agent`, `sysdiagnosed`, `transparency-sysdiagnose`, `watchdogd` — the same launchd/XPC service class as the 302 in the main sweep; they will not run outside their job context.
- **`/dev/null` re-open under `deny file-write*`**: without the single `(literal "/dev/null")` allow rule, 5 programs die with `… /dev/null: Operation not permitted` (OpenSSH helpers + the `security-checksystem` shell script) and 4 of them lose real usage text. The exemption is one character device that discards every byte; every regular file, directory and other device stays unwritable (canary: creating a file in the probe scratch dir fails).
- **Re-running `organize.py`** rebuilds `programs/<name>/meta.json` from `raw/` and does not know about `help_denied` (it would also count `help/{11..20}.rc` as an ordinary capture). Run `denied_probe_macos.py` again after any `organize.py` run: it re-probes the 107 names in ~30 s and restores `help_denied` in every `meta.json` and in `programs.jsonl`.
- Denied programs that hang or prompt cannot do damage here: stdin is `/dev/null`, there is no writable path, no socket, and the process group is killed at 1 s.
- Help text from these programs is untrusted input exactly like the main sweep's (R-PROG-10 → containment: parsed statically, never sourced).

## Layout written by this pass

```
programs/<name>/help/{11..20}.{out,err,rc}     rc file: `<rc> <form>`; 1..10 stay absent
programs/<name>/help_denied.json              per-form index {form, rc, bytes, sha256,
                                               sandbox: "seatbelt-ro", timeout, help_like, …}
programs/<name>/meta.json                     + help_denied {status, sandbox, forms, with_output,
                                               help_like, bytes, timeouts, killed,
                                               sandbox_refused, index, probed_at}
programs.jsonl                                 same help_denied object mirrored
```

Reproduce: `python3 docs/3-implementation/dataset-harness/denied_probe_macos.py data/programs/macos-27.3-arm64-2026-12-23` (`--report-only` rewrites this file from the data without probing; `--force` re-probes).
