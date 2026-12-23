# R-PROG-SUBCOMMANDS-macos — subcommand help pass (phase 2, macOS)

**Snapshot:** `data/programs/macos-27.3-arm64-2026-12-23/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md` §4 step 4, §11 (subcommands: not capped, depth 2)
**Harness:** `docs/3-implementation/dataset-harness/subcommands_macos.py` (driver) + `subcmd_parse.py` (tolerant parser)
**Host:** macOS 27.3.1 (26C91) arm64, native host probe, no container (same R-PROG-10 contract as `harvest_macos.py`)

```
python3 docs/3-implementation/dataset-harness/subcommands_macos.py data/programs/macos-27.3-arm64-2026-12-23 candidates
python3 docs/3-implementation/dataset-harness/subcommands_macos.py data/programs/macos-27.3-arm64-2026-12-23 probe --resume --workers 6
python3 docs/3-implementation/dataset-harness/subcommands_macos.py data/programs/macos-27.3-arm64-2026-12-23 jsonl
```

Stages are resumable at program granularity (`programs/<name>/sub/.done`); the whole pass took **25 s**
(11 s for the first 3 programs while tuning, 14 s for the remaining 56).

## Method

1. **Candidates (host)** — `candidates` stage reads the 10 captured program-level help outputs
   (`programs/<name>/help/<i>.{out,err}`, deduped by sha256) for all 1,566 programs and runs the tolerant
   multi-strategy parser `subcmd_parse.py`:
   - **A. heading blocks** — heading line containing command/subcommand/action/operation/verb (incl.
     indented headings such as SafeEjectGPU's `    Commands:`) followed by an indented block of
     `name [args]  description`, `name - description`, `name <arg> # description`, `name, alias desc`;
     single-letter commands accepted only when a description is present (instmodsh `l m q`);
   - **A2. column blocks** — pure multi-column name lists under an openssl-style heading
     (`Standard commands`, `Message Digest commands`, `Cipher commands`), ≥3 tokens;
   - **B. usage enumeration** — `[usage:] <prog> <word> …` lines with ≥2 distinct words
     (BootCacheControl style), gated on usage markers (`[`, `(`, `{`, `|`, or line ends with the word);
   - **C. brace lists** `usage: prog {a,b,c}`; **E. pipe lists** `Usage: prog a|b|c` (sfltool).
   Evidence (strategy, heading, description, source form) is kept per candidate in
   `subcommands_candidates.jsonl`. Candidates on the R-PROG-10 deny list are dropped and recorded
   (`subcommands_denied_candidates.json`).
2. **Probe (host, R-PROG-10)** — 3 forms per subcommand: `<prog> <sub> --help`, `<prog> <sub> -h`,
   `<prog> help <sub>`. Absolute path, no shell, argv[0]=program path, env allow-list
   (`PATH, LC_ALL=en_US.UTF-8, LANG, TMPDIR, MANPAGER=cat`), stdin `/dev/null`, per-probe scratch cwd,
   1 s timeout with `killpg` process-group kill, 256 KiB per-stream cap (`RLIMIT_FSIZE`), and the
   best-effort `sandbox-exec` seatbelt profile (deny file-write\*, deny network\*, allow writes only in
   the scratch dir). The deny list is applied to the program **and** to the subcommand token:
   `BootCacheControl mount`, `lsappinfo kill`, `openssl passwd`, `symbolscache shutdown`,
   `umtool sysdiagnose` were never executed.
   Results: `programs/<name>/sub/<sub>/<i>.{out,err,rc,txt}` + `meta.json` (argv, rc, bytes, sha256,
   timeout flag, depth-2 candidates).
3. **Depth 2** — a depth-1 node expands only when its own help output shows a command list with ≥2
   candidates (same parser). Candidates equal to the program's depth-1 names are excluded, because
   several tools (notably `openssl`) print the **top-level** command table on `help <sub>`; without that
   guard `openssl` alone would recurse into 108 × 108 duplicate probes. Expanded parents: `lsappinfo list`
   → `checkin, coalition, pid`; `shazam custom-catalog` → `create, display, export, remove, update`.
4. **Manifest** — `<snap>/subcommands.jsonl`: one line per probed form
   `{program, path, depth, form, form_id, argv, rc, timed_out, bytes, sha256, help_like, text_file,
   stream:"combined", truncated, out_file, err_file}`; `text_file` is the combined stdout+stderr
   `<i>.txt` (`help_like` is a loose shape classifier: `usage`, an `Options:`/`Commands:` block, or
   `-x, --long` option lines, minus `unknown/unrecognized command` error text).
   `_snapshot.json` gains a `subcommands` block with the counts; `subcommands_summary.json` holds the same.

## Counts

| metric | value |
|---|---|
| programs with a help capture | 1,459 |
| programs with a command list (candidates found) | **60** |
| candidate subcommands | **460** (heading 284, columns 109, usage 52, pipe 8, brace 7) |
| candidates skipped by the deny list | 5 (`mount`, `kill`, `passwd`, `shutdown`, `sysdiagnose`) |
| programs probed | 59 (`umtool` had only the denied `sysdiagnose`) |
| depth-1 nodes probed | **454** |
| depth-1 probes (3 forms each) | 1,362 |
| depth-2 nodes probed | **8** |
| depth-2 probes | 24 |
| probes total | **1,386** |
| depth-1 nodes with a help-like hit (≥1 of 3 forms) | **404** / 454 (89 %) |
| depth-2 nodes with a help-like hit | 5 / 8 |
| programs whose subcommands produced any help-like output | 53 / 59 |
| timeouts (rc 124) | 17 probes |
| probes truncated at 256 KiB | 0 |

Form-level hits: `-h` 338, `--help` 330, `help <sub>` 265 of 462 each.

## Top programs

| program | depth-1 nodes | nodes with help-like output | depth-2 nodes | depth-2 with help-like | what it is |
|---|---|---|---|---|---|
| `openssl` | 108 | 107 | 0 | 0 | LibreSSL CLI: standard + digest + cipher command table (108 of 460 candidates) |
| `lsappinfo` | 26 | 0 | 3 | 0 | LaunchServices introspection; accepts commands but has no per-command help (`Unrecognized command: --help`) |
| `skywalkctl` | 24 | 19 | 0 | 0 | Skywalk network driver control |
| `xsanctl` | 23 | 23 | 0 | 0 | Xsan volume control |
| `drutil` | 18 | 18 | 0 | 0 | optical media (reports a command table on `--help`) |
| `SafeEjectGPU` | 16 | 16 | 0 | 0 | eGPU eject/relaunch |
| `otctl` | 16 | 16 | 0 | 0 | Secure Enclave / escrow control |
| `remotectl` | 16 | 16 | 0 | 0 | remote inspection |
| `xscertadmin` | 11 | 11 | 0 | 0 | certificate admin (revocation-reason words are listed) |
| `ktrace` | 10 | 10 | 0 | 0 | tracing |
| `aa` / `yaa` | 9 / 9 | 9 / 9 | 0 | 0 | Apple Archive |
| `nfsstat` | 8 | 0 | 0 | 0 | operation names from the usage/description text, not subcommands |
| `sfltool`, `smbutil` | 8 | 8 | 0 | 0 | system status / SMB client |
| `avbutil`, `dsmemberutil`, `snmpvacm` | 7 each | 7 each | 0 | 0 | audio-visual, directory membership, SNMP |
| `ckksctl`, `dist_package_tool`, `profiles`, `swift-inspect`, `symbolscache`, `tailspin` | 6 each | 6 each | 0 | 0 | — |
| `shazam` | 2 | 2 | 5 | 5 | Swift CLIs with real nested `SUBCOMMANDS:` (`custom-catalog create|display|export|remove|update`) |

Full per-program table is in `subcommands_summary.json` / derivable from `subcommands.jsonl`;
the high-cardinality macOS set is small because the base-system surface has few subcommand CLIs.

## Why the macOS surface is thin

- **Dev tools are excluded, not missing** (spec 22 §2): `git` (173 subcommands), `xcrun`, `xcodebuild`,
  `swift`, `make`, `clang`, `python3`, `perl`/`ruby`'s ecosystem tools are CLT/Xcode `xcode_select`
  shims or dev-dir realpaths and are absent from this snapshot; Homebrew (`/opt/homebrew`) is
  user-installed and excluded. Only the Apple-shipped `/usr/bin/perl`, `/usr/bin/ruby`, `/usr/bin/gem`,
  `/usr/bin/openssl`, `/usr/bin/sqlite3`, `/usr/bin/curl` remain. `openssl` is the only large
  command-table program in the baseline.
- **Commands expressed as flags, not subcommands**: `pkgutil` (`--pkgs`, `--files`, … under
  `Receipt Database Commands:`), `serverinfo` (`--hardware`, `--software`), `textutil` (`-convert`,
  `-cat`), `plutil`, `plistbuddy` (`Print`/`Set` interactive verbs) etc. list "commands" as options in
  the option space already captured by the 10 program-level help forms; they are deliberately **not**
  probed as subcommand tokens (a leading `-` candidate is rejected by design).
- **Deny-listed programs are never executed** (R-PROG-10): `launchctl`, `tmutil`, `diskutil`,
  `networksetup`, `scutil`, `sysctl`, `softwareupdate`, `pmset`, `csrutil`, `spctl`, `nvram`,
  `security`, … — the macOS tools with the richest subcommand trees are all on that list.
  This is the security contract, not an extraction miss.
- **`log` is sandbox-blocked**: in the baseline capture (`log --help`) it prints
  `log: Cannot run while sandboxed` (rc 64) under the seatbelt profile, so it contributes no candidates.
- **`/usr/libexec` daemons** mostly respond with errors to help forms; 398 programs are system-internal.

## Failures and caveats

- **50 of 454 depth-1 nodes produced no help-like text** (all still have a captured output):
  - `lsappinfo` 26 — the tool executes the subcommand and prints live state (`list`,
    `visibleProcessList`, `processlist`, …) or `Unrecognized command: --help`; `setinfo`/`setfront`/
    `setmetainfo` were invoked with `--help` as argument and returned errors (`err=-50`, "No valid key");
    the seatbelt profile denied write/network and nothing on the host was changed by the probe.
  - `nfsstat` 8 — parser captured RPC operation names from the usage block; the program ignores them.
  - `instmodsh`, `instmodsh5.34` 3 each — interactive shell commands `l`, `m`, `q`; the script ignores
    argv and reprints its command table.
  - `cvversions` 2, `skywalkctl` 5 (`enable`/`log`/`redirect`/`tcpinfo`/`traffic-rule` print errors or
    require root), `openssl speed` 1, `ibv_ctl unbind` 1 (`device --help not found`), `osascript ehso` 1
    (parser false positive).
- **Timeouts (rc 124)**: 17 probes — `sfltool` (`archive`, `clear`, `dumpbtm`, `resetbtm`, `resetlist`;
  10 probes — the tool blocks or prompts), `lsappinfo Wait` 3, `drutil poll` 2, `xsanctl listSan` 2.
  Each was killed with `killpg` after 1 s; a timeout still leaves whatever partial output was written in
  `<i>.txt`.
- **Extraction is heuristic** (help output has no schema): the check against the 454 probes shows a
  handful of false positives (`osascript ehso`, `dig`/`delv` `q-opt`, `cvversions` `json`/`text`,
  `nfsstat` operation names, `xscertadmin` revocation-reason words). They cost a probe and are visible
  as `help_like:false` in the manifest. `openssl passwd` and `lsappinfo kill` are excluded by the deny
  list before probing, so their help is absent by design.
- **Depth-2 gating** is a visible-list rule (≥2 candidates, at least two from block strategies); tools
  that accept a sub-subcommand without printing a list are not discovered. `openssl` depth-2 is 0
  because its sub help repeats the top-level table (filtered by the sibling-name guard).
- **3 forms, not 4**: this pass probes `--help`, `-h`, `help <sub>` as specified for macOS; the Linux
  snapshots also probe `<prog> <sub> help` (4th form). Not captured here.
- **Layout differs from the Linux snapshots**: the manifest is `<snap>/subcommands.jsonl` (plus
  `subcommands_candidates.jsonl`, `subcommands_summary.json`, `subcommands_probe.log`,
  `subcommands_denied_candidates.json` at the snapshot root) and captured text is under
  `programs/<name>/sub/<sub>[/<sub2>]/`, rather than Linux's `<snap>/subcommands/` folder.
- **Seatbelt is defence in depth, not a security boundary** (2-R24), and subcommand probing executes
  the program with extra arguments — same residual risk as the program-level capture, with the deny
  list extended to subcommand tokens.

## Files

- `subcommands.jsonl` — manifest, one line per probed form (1,386 lines)
- `subcommands_candidates.jsonl` — per-program candidates + evidence (60 programs, 460 candidates)
- `subcommands_summary.json` — counts above; `subcommands_denied_candidates.json` — skipped tokens
- `subcommands_probe.log` — probe log; `_snapshot.json` `subcommands` block
- `programs/<name>/sub/<sub>[/<sub2>]/{meta.json,1..3.{out,err,rc,txt}}`
- harness: `docs/3-implementation/dataset-harness/subcommands_macos.py`, `subcmd_parse.py`
