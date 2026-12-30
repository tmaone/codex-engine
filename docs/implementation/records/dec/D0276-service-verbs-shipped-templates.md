---
id: "D276"
type: "dec"
title: "`codex service` verbs (install/load/start/status/stop/unload/uninstall/restart/upgrade/unit --print) with shipped inline templates (launchd plist, systemd user unit, OpenRC print), manager seam, `--print` plans, `--system` refused until M6"
status: "agreed"
defined_in: "§18.2"
reason: "M7.0-RESULTS.md (ORD-137)"
refs: ["18.2", "18.3", "18.6"]
---

Templates are inline constants in `service_cmd.rs`: launchd `dev.codex.engine.agent` plist
(ProgramArguments `[current_exe, "daemon", "run"]`, RunAtLoad, KeepAlive.SuccessfulExit=false,
logs under state, env `CODEX_STATE_DIR`/`CODEX_SOCKET`), systemd user unit `codex.service`
(Restart=on-failure, RestartSec=2, WantedBy=default.target), OpenRC print-only. Binary path from
`current_exe` with recorded fallbacks. Verbs map to launchctl bootstrap/bootout/kickstart/kill
SIGTERM and systemctl --user; no legacy load/unload. `--print` prints the exact command plan and
executes nothing; `--json` gives the object. `--system` prints the plan and refuses
`E_GRANT_DENIED` until elevation is available (M6). Manager seam + plan/parse tests; live-manager
tests gated behind `CODEX_SERVICE_LIVE=1`.