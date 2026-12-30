# M7.0 Exit — Service attachment and motion

**Milestone:** M7.0 (Annex D, v0.9, Ring 3) · **Orders:** ORD-137, ORD-138, ORD-139, ORD-140, ORD-141
**Tests:** 790 passed / 0 failed · `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean · docs baseline `records 852 sections 507 edition 1165329 chars` (only pre-existing `Q01`)
**Host:** macOS 27.3.1 arm64, rustc 1.101.0 (Homebrew), release binary `target/release/codex` · **VM:** `codex-ubuntu-26.04`, Linux 7.0.0-56-generic aarch64, systemd 259 (259.9-0ubuntu0.1), rustc 1.101.0 · **Date:** 2026-12-30

Annex D M7.0 row (`docs/implementation/spec/sections/D-annex-d-milestones.md`):
> | **M7.0** (v0.9) | Service attachment and motion | `codex service` verb set for launchd/systemd/OpenRC + foreground; unit templates; install scopes; supervision; update handoff with drain/verify/rollback; client resume; daemon segment; motion tokens + reduced mode | install on a macOS host and a systemd VM; upgrade under a running job with no lost output; session survives the restart; daemon segment shows only own work; reduced motion snapshot matches | 5 | R132–R147 |

## Table A — exit criteria

| # | Criterion | Evidence | Result |
|---|---|---|---|
| 1 | `codex service install` on a macOS host (launchd) and a systemd VM; `status` reports healthy | `tests/m7_live_check.sh`, `crates/codex-cli/tests/service_cli.rs`, live outputs below | PASS: real launchd `dev.codex.engine.agent` on this host; real systemd `--user` `codex.service` in the VM; both installed, healthy, stopped/parked or active, and uninstalled cleanly |
| 2 | An upgrade under a running job loses no output | `crates/codex-cli/tests/upgrade_cli.rs` (clean drain, checkpoint at budget, rollback, two generations) | PASS: 3/3 clean lines exactly once; 60/60 checkpointed lines seq 1..60 with no gap/duplicate; rollback resumes same journal |
| 3 | A session survives the restart (client resume) | `crates/codex-cli/tests/resume_cli.rs`, `crates/codex-cli/src/daemon_cmd.rs` | PASS: open → append 3 → SIGTERM + respawn → `session.resume(since=3)` empty/seq 3 → append 4,5 → fresh client `since=1` gets 2..5; offline `daemon journal` reads 3..5 |
| 4 | Daemon segment shows only its own work; reduced-motion snapshot matches | `crates/codex-cli/tests/segment.rs`, `crates/codex-cli/src/segment.rs`, `crates/codex-proto/src/motion.rs` | PASS: seven priorities/others shared queue; full/minimal/reduced token snapshots; reduced static snapshot stable with four-key JSON |
| 5 | fmt/clippy/test green; `tests/M7-EXIT.md` | this file; commands above | PASS: 790/0, fmt/clippy clean, docs only `Q01` baseline |

## Table B — requirements R132–R147

| Req | Module / test | Note |
|---|---|---|
| R132 | `crates/codex-cli/src/service_cmd.rs`; `crates/codex-cli/tests/service_cli.rs`; `tests/m7_live_check.sh` | launchd + systemd live; OpenRC print-only; foreground `daemon run` fallback |
| R133 | `crates/codex-cli/src/service_cmd.rs`; `crates/codex-cli/tests/service_cli.rs` | install/load/start/status/stop/unload/uninstall/restart/upgrade mapped; `--print` exact plans |
| R134 | `crates/codex-cli/src/service_cmd.rs`; `crates/codex-cli/tests/service_cli.rs` | `launchctl bootstrap/bootout`, `launchctl kill SIGTERM`, `systemctl --user`; no legacy load/unload |
| R135 | `crates/codex-cli/src/service_cmd.rs`; `crates/codex-cli/tests/service_cli.rs` | KeepAlive.SuccessfulExit=false + Restart=on-failure; **partial: WatchdogSec + sd_notify absent** |
| R136 | `crates/codex-cli/src/service_cmd.rs`; `crates/codex-cli/tests/service_cli.rs` | user scope default; `--system` prints and refuses `E_GRANT_DENIED` until M6 elevation |
| R137 | `crates/codex-cli/src/daemon_cmd.rs`; `crates/codex-cli/src/service_cmd.rs`; `crates/codex-cli/tests/upgrade_cli.rs` | prepare/drain/RETRY/checkpoint/direct-spawn handoff/verify/rollback; manager-owned socket + SCM_RIGHTS deferred to M9.0/packaging |
| R138 | `crates/codex-cli/src/daemon_cmd.rs`; `crates/codex-cli/tests/resume_cli.rs` | client owns `since`; `session.resume(id, since)` replay; client retry loop is client-side; staged-plan anchor not in M7.0 |
| R139 | policy recorded only (M7.0) | package-manager update path is recorded policy; no package-manager/self-update shadowing logic yet |
| R140 | `crates/codex-cli/src/daemon_cmd.rs`; `crates/codex-cli/tests/upgrade_cli.rs` | job adoption from journal files (never pipes), checkpoint `S+1`, previous generation kept; `uninstall --purge` not in M7.0 |
| R141 | `crates/codex-cli/src/service_cmd.rs`; `crates/codex-cli/tests/service_cli.rs`; `crates/codex-cli/tests/daemon_cli.rs` | `service status --json` object with merged manager/daemon fields and segment; status line uses §21.7.2 |
| R142 | `crates/codex-cli/src/segment.rs`; `crates/codex-cli/tests/segment.rs` | seven priority states, exact glyphs/texts, width collapse <100 / <70 |
| R143 | `crates/codex-cli/src/segment.rs`; `crates/codex-cli/tests/segment.rs` | counts only our jobs; others help queue position; `busy (shared queue)` never shows their counts |
| R144 | `crates/codex-proto/src/motion.rs`; `crates/codex-cli/src/segment.rs`; `crates/codex-cli/tests/segment.rs` | spinner `tick` 100 ms (10 Hz); percent 4 Hz / 250 ms and wait 1 Hz / 1000 ms derived facts; idle has no animation |
| R145 | `crates/codex-proto/src/motion.rs`; `crates/codex-cli/tests/segment.rs` | §21.19 tokens `instant 0`, `fast 80`, `quick 120`, `base 200`, `slow 300`, `hold 600`, `tick 100`; ease-out; T140 provisional table corrected |
| R146 | not M7.0 (TUI later) | differential rendering/governor/WCAG flash limits are TUI work; only token/clock groundwork exists here |
| R147 | `crates/codex-proto/src/motion.rs`; `crates/codex-cli/src/segment.rs`; `crates/codex-cli/tests/segment.rs` | `full | minimal | reduced` and virtual-clock helper; **partial: automatic reduced from TERM=dumb/NO_COLOR/non-tty not wired** |

## Live check — macOS launchd (2026-12-30, `tests/m7_live_check.sh`)

Build: release (`cargo build --release -p codex-cli`, 1m11s), `target/release/codex`, macOS 27.3.1 arm64, rustc 1.101.0.
Unit: `~/Library/LaunchAgents/dev.codex.engine.agent.plist`; temp `CODEX_STATE_DIR=/tmp/codex-m7.iLW7CS/state`, `CODEX_SOCKET=/tmp/codex-m7.iLW7CS/daemon.sock`; `CODEX_SERVICE_LIVE=1`.
```text
== install ==
install (launchd, user, executing)
  write  /Users/mds/Library/LaunchAgents/dev.codex.engine.agent.plist (0600)
  run    launchctl bootstrap gui/501 /Users/mds/Library/LaunchAgents/dev.codex.engine.agent.plist
== status (installed/running) ==
{"installed":true,"loaded":true,"running":true,"pid":24293,"unit":"/Users/mds/Library/LaunchAgents/dev.codex.engine.agent.plist","manager":"launchd","live":true,"uptime_s":0,"version":"0.0.1","socket":"/tmp/codex-m7.iLW7CS/daemon.sock","workers":0,"queue_depth":0,"last_restart":null,"reloads":0,"segment":"●"}
== socket status ==
{"pid":24293,"version":"0.0.1","running":true,"socket":"/tmp/codex-m7.iLW7CS/daemon.sock","...":"..."}
== stop ==
{"installed":true,"loaded":true,"running":false,"pid":null,"unit":".../dev.codex.engine.agent.plist","manager":"launchd","live":false,...}
== start ==
{"installed":true,"loaded":true,"running":true,"pid":24700,"version":"0.0.1",...}
== uninstall ==
plist gone: /Users/mds/Library/LaunchAgents/dev.codex.engine.agent.plist
launchctl print gui/501/dev.codex.engine.agent: failed as expected
PASS: macOS launchd live check
```
Cleanup trap verified: no plist, no launchd agent, temp dir moved to Trash after the run.

## Live check — systemd VM `codex-ubuntu-26.04` (2026-12-30)

Path taken: `limactl start codex-ubuntu-26.04` (was stopped), source synced with `tar`, release build inside VM (`cargo build --release -p codex-cli`, 1m50s; rustc 1.101.0; apt cargo not needed), user manager was already running (`Linger=yes`), so the real `systemctl --user` path was used; no fallback needed. VM stopped afterwards.
```text
== unit --print ==  (installed unit matched --print byte-for-byte)
[Service]
ExecStart=/home/mds.guest/codex-engine/target/release/codex daemon run
Restart=on-failure
RestartSec=2
Environment=CODEX_STATE_DIR=/tmp/codex-m7-vm.LmzgET/state
Environment=CODEX_SOCKET=/tmp/codex-m7-vm.LmzgET/daemon.sock
== status (installed/running) ==
{"installed":true,"loaded":true,"running":true,"pid":5073,"unit":"/home/mds.guest/.config/systemd/user/codex.service","manager":"systemd","live":true,"uptime_s":0,"version":"0.0.1","socket":"/tmp/codex-m7-vm.LmzgET/daemon.sock","workers":0,"queue_depth":0,"last_restart":null,"reloads":0,"segment":"●"}
== systemctl --user show ==
LoadState=loaded ActiveState=active SubState=running MainPID=5073
== socket status ==
{"pid":5073,"version":"0.0.1","running":true,"socket":"/tmp/codex-m7-vm.LmzgET/daemon.sock","...":"..."}
== uninstall ==
unit gone: /home/mds.guest/.config/systemd/user/codex.service
systemctl --user is-active codex.service: inactive/missing as expected
LoadState=not-found ActiveState=inactive MainPID=0
PASS: systemd user live check
```

## Smoke block (temp state only)

```text
$ codex service unit --print --manager launchd | head
<?xml ...><key>Label</key><string>dev.codex.engine.agent</string>
<key>ProgramArguments</key><array><string>.../target/release/codex</string><string>daemon</string><string>run</string></array>
$ codex service install --print --manager launchd
install (launchd, user, --print; nothing executed)
  write /Users/mds/Library/LaunchAgents/dev.codex.engine.agent.plist (0600)
  run   launchctl bootstrap gui/501 /Users/mds/Library/LaunchAgents/dev.codex.engine.agent.plist
$ codex daemon run &  # temp CODEX_STATE_DIR/CODEX_SOCKET
$ codex daemon segment --json
{"priority":7,"glyph":"●","text":"","motion_active":false}
$ codex daemon segment --json --motion reduced
{"priority":7,"glyph":"●","text":"","motion_active":false}
$ codex daemon journal sess-25193-1 --since 0 --json
[{"seq":1,"ts":"2026-12-30T14:38:56Z","kind":"step","text":"smoke"}]
$ codex daemon sessions --json
[{"id":"sess-25193-1","seq":1,"last_ts":"2026-12-30T14:38:56Z"}]
```

## Known limits / discrepancies

- **Motion tokens:** ORD-140's provisional table (`motion.fast 120`, `base 200`, `slow 320`, plus `rate.*` names) did not match §21.19; ORD-141 corrects it to `instant 0 / fast 80 / quick 120 / base 200 / slow 300 / hold 600 / tick 100` with ease-out everywhere and derived percent 4 Hz / wait 1 Hz cadences. Snapshots/tests were adjusted; the diff is recorded in ORD-141.
- **Supervisor-owned socket + SCM_RIGHTS handoff** is not implemented; `service upgrade` uses the documented M7.0 direct spawn path `<to> daemon run --adopt` (manager-owned socket and descriptor handoff are M9.0/packaging work).
- **OpenRC** is print-only in M7.0; `--system` is refused without elevation (`E_GRANT_DENIED`, M6 `codex-elevated`).
- **Job/session storage** is M7.0 scaffolding (`daemon_cmd.rs`); M6's real job ledger replaces storage, not the protocol. `uninstall --purge` and artifact accounting are not implemented.
- **`hold` token** (600 ms) is in the table for §21.19 but has no TUI consumer yet; `--follow` on `daemon journal` is accepted one-shot in M7.0.
- **WatchdogSec** / `sd_notify(WATCHDOG=1)` is not in the systemd unit (R135 partial); **automatic reduced** on `TERM=dumb`/`NO_COLOR`/non-tty is not wired (R147 partial); differential rendering/governor/flash limits (R146) are TUI work, later.
- **Package-manager shadowing** (R139) is recorded policy only in M7.0; no package-manager update integration yet.
