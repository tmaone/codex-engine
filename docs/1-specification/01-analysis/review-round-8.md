# Review round 8 — service attachment, updates without interruption, and the daemon segment

Given as one message after v0.8 was committed. Two aspects: (1) attaching the daemon to each OS's
native execution environment — launchd, systemd or whichever default covers the distributions we
support — with install, load, start, status, stop, unload and uninstall; a daemon stable enough to
never need a restart; installation as a system-level, user-authorised act in default locations;
and an update/self-update mechanism that refreshes the daemon without killing sessions or losing
client state. (2) The daemon line: occupancy, usage, queues and wait time, as one concise status
segment around the top middle of the bar, with minimal, professional animation — and that research
applied to transitions across the workspace. Numbering continues at C53.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C53 | Wrap each OS's native execution environment cleanly; no obstacles attaching, detaching, re-attaching, in daemon, workspace, user and agent operations | One binary, a unit per manager; a single verb set mapped per manager | **new §20.1–20.2**; R132–R134; D87 | §20.1–20.2 |
| C53b | Talk to launchd fluently and systemd (or the default for our distributions); install, load, start, status/inspect, stop, unload, uninstall; definitions in place so further operations are facilitated; stable enough not to need restarts | Scope table (LaunchAgent default, LaunchDaemon/system units on request, OpenRC where no user manager, foreground fallback); supervision configured; config is data, not restarts | §20.1–20.4; R135–R136; D88 | §20.4 |
| C53c | Update and self-update: refresh the daemon rather than kill it; account for artifacts; running operations not interrupted if possible; wait minutes for jobs to converge; clients informed; client state not unknowingly lost | The four-step handoff protocol (prepare → drain → hand off → verify/rollback) with deferral when busy; client state lives in the client and journal, resumes with `since`; stage re-validated by plan anchor | §20.5; R137–R140; D89–D90 | §20.5 |
| C53d | Default installation methods and forward-looking distribution: system-level, user-initiated and authorised; default OS locations; do not replace package management | Two scopes; package-managed installs updated by the package manager; we contribute units through each method's own mechanism; only the unit is written outside user dirs | §20.3, §20.5; R141; D91 | §20.3 |
| C54 | Daemon occupancy/usage/statistics/jobs/queue/wait: for us vs others; one concise daemon status line at the top middle, for whatever it is doing (indexing, updating, fetching, serving, blocking, queued, installing, acquiring, parsing, analysing…); minimal animation | The `daemon` segment: one line, priority-ordered states, owned-only counts, rates, collapse rules | §15.7, §15.7.2; R142–R144; D92 | §15.7.2 |
| C55 | The animation research should apply to chained events across the TUI and workspace — transitions, updates | Motion system: what may animate, tokens, reduced motion, determinism | §15.19; R145–R147; D93 | §15.19 |

## Positions taken that you may want to overturn

1. **Default scope is a per-user agent/unit; system scope is opt-in** (`--system`). A machine-wide
   daemon serving several users is the case for `/Library/LaunchDaemons` or a system unit (D87).
2. **Bootstrapping uses modern commands** (`bootstrap`/`bootout`, `systemctl --user`,
   `rc-update`), never the deprecated `launchctl load`.
3. **Config changes are messages, not restarts** — only a binary update is a restart (D88).
4. **Updates wait, then defer** — drain budget 120 s default; exceeding it postpones the update
   rather than interrupting a job (D89).
5. **Client state never leaves the client**; jobs keep writing to journal files so they are
   adoptable; the reconnect cursor is `session.resume(id, since)` (D90).
6. **We never shadow the package manager's binary**; self-update exists only for self-installed
   generations (D91).
7. **The daemon segment shows only our work**; other clients appear as `busy` only when they delay
   us.
8. **Motion is evidence of change, never decoration** (D93); reduced motion is a state change,
   not a loss of information.
