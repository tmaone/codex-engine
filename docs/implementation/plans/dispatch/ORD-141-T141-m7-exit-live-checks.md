# ORD-141 — T141: the M7.0 closing task — motion tokens aligned to §21.19, live service checks (macOS launchd + systemd VM), and `tests/M7-EXIT.md`

status: queued for the development session · milestone: M7.0 (closing task) · refs: M7.0-DoR §3
T141, §4; spec §18.2–§18.6, §21.7.2, §21.19 (motion tokens: `instant` 0 ms, `fast` 80, `quick` 120,
`base` 200, `slow` 300, `hold` 600, `tick` 100 ms spinner 10 Hz, percent 4 Hz, virtual clock in
tests); Annex D M7.0 row; requirements R132–R147; ORD-137…140; `tests/M7-EXIT.md` is the
deliverable (the sibling of `tests/M2-EXIT.md`, `tests/M2.5-EXIT.md`, `tests/M4-EXIT.md`)

## Goal
M7.0 closes on a checklist and two live checks: (A) the **motion token table aligned with §21.19**
(ORD-140's provisional table does not match the spec: it used `fast 120 / base 200 / slow 320` and
rate tokens; the spec has `instant 0 / fast 80 / quick 120 / base 200 / slow 300 / hold 600`, tick
100 ms, percent 4 Hz, wait 1 Hz — fix the table, the segment's use of it and the snapshots; D
record on the change); (B) the **live service checks**: launchd on this macOS host (install →
status healthy → stop → uninstall, cleaned up) and systemd inside the Lima VM
`codex-ubuntu-26.04`; (C) `tests/M7-EXIT.md` mapping every Annex D M7.0 exit criterion and
R132–R147 to evidence. No new features.

## Scope (allowed paths)
`crates/codex-proto/src/motion.rs`, `crates/codex-cli/src/segment.rs` + its tests (token table and
snapshots only), `tests/m7_live_check.sh` (new; macOS live check script with a cleanup trap),
`tests/M7-EXIT.md` (new), `crates/codex-cli/tests/*` only if a live-check finding needs a small
fix (record it), `docs/implementation/plans/NEXT-STEPS.md` (one line), this order file. No
`unsafe`; no literal secret-shaped strings; no network beyond the VM itself.

## What to build

- **Motion tokens to §21.19** (`codex-proto::motion`): names and values exactly —
  `instant 0 ms`, `fast 80 ms`, `quick 120 ms`, `base 200 ms`, `slow 300 ms`, `hold 600 ms`,
  `tick 100 ms`; the cadence facts percent at 4 Hz (250 ms) and wait estimate at 1 Hz are derived
  and recorded (not separate names); modes `full | minimal | reduced` unchanged; the segment
  renderer uses `tick` for the spinner and `instant`/`base` for state change as §21.19 says; the
  virtual-clock note (animations deterministic on a virtual clock in tests) stated in the module
  doc; snapshots updated; the T140 tests adjusted. Record the T140-vs-spec difference in
  `## RESULT` (it is a researcher order error, corrected here).
- **macOS live check** (`tests/m7_live_check.sh`, run by the developer on this host, recorded):
  builds the release binary if needed; temp `CODEX_STATE_DIR` + `CODEX_SOCKET` (under the limit);
  `codex service uninstall` first if a previous run left anything (idempotent start); then
  `codex service install` (real launchd, `dev.codex.engine.agent`) → `codex service status
  --json` (loaded true, running true, pid non-null, version) → `{"op":"status"}` over the socket →
  `codex service stop` → status (parked: loaded true, running false) → `codex service start` →
  running → `codex service uninstall` → assert the plist is gone and `launchctl print
  gui/$UID/dev.codex.engine.agent` fails; `trap` cleanup on any failure so no agent is left
  behind. Paste the outputs (trimmed) into `tests/M7-EXIT.md` with the date and build.
- **systemd live check** (in the VM; recorded): `limactl start codex-ubuntu-26.04` (stopped VMs
  exist on this host: `codex-alpine-3.24 codex-arch codex-debian-13 codex-fedora-45 codex-gentoo
  codex-nixos-26.11 codex-opensuse-tumbleweed …`); inside: rustup toolchain if absent (apt cargo
  is too old — MSRV 1.101), `cargo build --release -p codex-cli` (or a faster debug build if
  release is too slow — record which); temp `XDG_RUNTIME_DIR`/state; `codex service unit --print
  --manager systemd` (compare to the installed unit); `codex service install` (user scope) →
  `codex service status --json` healthy → `systemctl --user status codex` if a user manager is
  available (record `loginctl enable-linger` if needed; if the `--user` manager cannot run in
  the VM shell, record that honestly and fall back to `systemd-analyze verify` of the printed
  unit + a system-scope manual install with the printed unit, then remove it) → `codex service
  uninstall` → confirm unit removed and the job gone. Stop the VM afterwards (it was stopped
  before). If the VM cannot be started or the build fails, record the blocker plainly in
  `## RESULT` and in `tests/M7-EXIT.md` — **do not** fake a pass.
- **`tests/M7-EXIT.md`** (90–130 lines):
  - header: milestone, orders ORD-137…141, tests count, host + VM, the Annex D M7.0 row quoted;
  - **Table A — exit criteria**: 1 `service install` on macOS (launchd) and a systemd VM, `status`
    healthy → the two live-check outputs + `tests/service_cli.rs`; 2 upgrade under a running job
    loses no output → `tests/upgrade_cli.rs`; 3 a session survives the restart → `tests/
    resume_cli.rs`; 4 the daemon segment shows only its own work; reduced snapshot matches →
    `tests/segment.rs`; 5 fmt/clippy/test green, docs baseline, this file;
  - **Table B — requirements R132–R147** each with the test/module and a one-line note (R135
    WatchdogSec `systemd` note: not implemented — record honestly as partial; R139 package-manager
    shadowing: recorded policy only in M7.0; R146 differential rendering: TUI is later — not M7.0;
    R147 reduced via env `TERM=dumb`/`NO_COLOR` automatic — record what exists);
  - **smoke block** (temp state only): `codex service unit --print`, `codex service install
    --print`, `codex daemon run`, `codex daemon segment`, `codex daemon journal`;
  - **known limits / discrepancies** (honest list: ORD-140 motion tokens corrected here;
    supervisor-owned socket + SCM_RIGHTS handoff not implemented — direct spawn path used (M9.0 /
    packaging); OpenRC print-only; `--system` refused without elevation; M6 job ledger replaces
    the scaffolding journal; `hold` token unused until the TUI; WatchdogSec absent).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (790 prior tests, adjusted motion snapshots); no `unsafe`; every evidence name in
`tests/M7-EXIT.md` resolves (grep before commit); `## ACK` / `## RESULT` (the live-check outputs,
the VM path taken, the motion token fix, anything not passing); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `1341302` (T140) — 790 tests green;

## ACK
