# 2-R65c — macOS root run closes the root-gated residue (protocol 33)

**Verdict: the root-gated residue is closed.** Owner ran
`sudo sh harvest/vm/surface_probe_macos_sudo.sh` (wrapper: `--as-root`, then `chown -R
mds:staff`); all **60** root-gated enumerators of the 2-R65a pilot ran, `ROOT-GATED.json`
now holds **0** entries, and the macOS host snapshot went from 39 → **43/51** classes with
capture.

| macOS host (non-root → root) | before | after |
|---|---:|---:|
| classes with capture | 39 | **43** |
| universes measured | 34 | **36** |
| enumerators ok / total | 179 / 258 | **214 / 258** |
| residue entries | 79 | **48** |
| captured bytes / rows | 22 MB / — | **16.8 MB / 176,024** |
| negatives | 16 | 19 |
| root-gated | 60 | **0** |

- Run time 9 min 52 s (root re-ran the 51 classes; `system_profiler` 99 s, `devices.firmware`
  60 s, `boot.trust` 60 s, `policy.audit-integrity` 60 s, `logging.config` 120 s).
- Newly captured classes of the former gap: `policy.mac`, `policy.firewall`, `policy.consent`,
  `policy.audit-integrity`, `identity.privilege`, `storage.attributes` (FileVault status/list),
  `boot.trust` (bputil), `kernel.modules` (kmutil), `macos.mdm` (profiles), `init.config-layers`,
  `scheduling.jobs` (sfltool dumpbtm), `locale.time-input` (systemsetup), `crypto.trust`
  (System keychain count, root certificates), `update.channel`, `macos.platform-tools`.
- Remaining residue **48** entries = **38 gaps** (error 14, timeout 7, skipped-placeholder 4,
  skipped-mutating 4, skipped-interactive 2, skipped-denylist 1, no-enumerators-in-catalogue 1,
  skipped-sensitive-domains 1, skipped-observable 4) + 10 checked-absent.
  The 4 `skipped-mutating`/`skipped-interactive`/`skipped-observable` are by design
  (state changers / tracers — protocol 30); `error`/`timeout` are the residual residue to
  inspect per command.
- Claims: `claims/migrate_surface.py` ran (idempotent) → surface source **4,849** (+218 macOS
  from the root run), ledger validates at **1,717,290 claims, 0 schema errors, claim_id
  recompute ok, anchors 204,657 sha ok, 0 licence missing**.
- Files: `data/system/macos-27.3-arm64-2026-12-25/surface/` (census, diff, negatives, run,
  `ROOT-GATED.json` count 0; raw per class), `docs/2-research/data/program-surface/SURFACE-2R65c.json`.

**Where the system-surface work stands**: all nine families probed (8 VM + macOS host),
51-class catalogue, 43–45/51 classes with capture on every family, negatives recorded,
surface claims in the ledger. Open items (documented, not blockers): 109 gap entries across
the Linux families (error/placeholder/observable/denylist), the observable behaviour classes
(protocol 30, later), and the correspondence map (`SYSTEM-correspondence.json`, draft — to be
promoted into claims after the probe evidence is reconciled).
