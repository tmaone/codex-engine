# R-PROG-SUBCOMMANDS-nixos — subcommand help pass (phase 2, nixos)

**Snapshot:** `data/programs/nixos-26.11-arm64-2026-12-23/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md` §4 step 4, §11 (subcommands: not capped)
**Harness:** `docs/3-implementation/dataset-harness/{extract_subcommands.py, organize_subcommands.py, probe_subcommands.sh, run_subcommands.sh}` + `subcmd_parse.py` (the macOS-pass parser, used for the candidate and depth-2 deltas)
**Image:** `nixos/nix:latest` + `prep-nixos.sh` (same profile build as the phase-1 harvest: `nix-env -iA` frame + doc packages → `/root/.nix-profile/bin`)

```
sh docs/3-implementation/dataset-harness/run_subcommands.sh nixos nixos/nix:latest none data/programs/nixos-26.11-arm64-2026-12-23
# then two manual rounds in the kept host `sub-nixos-extra` container (same prep, /out/sub seeded
# from raw/sub):  probe_subcommands.sh tasks_extra.tsv  /  tasks_extra2.tsv  /  tasks_depth2_nix.tsv
# and `organize_subcommands.py <snap>` after each copy-back.
```

In-container probe `probe_subcommands.sh`: 1 s timeout, stdin `/dev/null`, `ulimit -f 512` = 256 KiB cap,
`LC_ALL` inherited, R-PROG-10 deny list on program **and** subcommand token, 6 parallel workers, 4 forms
(`--help`, `-h`, `help <sub>`, `<sub> help`). Tasks address programs as `/root/.nix-profile/bin/<name>`;
if that path is not executable in the probe container (the buildEnv store hash differs per profile build)
the probe script resolves by `command -v <name>`. **Only containers were probed; nothing ran on the host.**

## Method

1. **Candidates (host)** — `extract_subcommands.py` parses the 10 captured program-level help outputs per
   program (protocol §4 step 4): command tables under headings, comma-runs (`Currently defined
   functions:`), `{a|b|c}` usage alternations. It found 15 programs / 41 candidates. The macOS pass's
   `subcmd_parse.py` was then run over the same captures: 101 candidates over 16 programs, of which
   **81 were not already in the generic set** (12 programs: `nix` 26, `blkpr` 18, `tar` 13, `irqtop`,
   `cpio`, `instmodsh`, `ipcrm`, `route`, `ctrlaltdel`, `hostname`, `man`, `sed`). Both sets
   are in `subcommands/candidates.tsv` (source `macos-parser(subcmd_parse.py)` for the delta). `nix --help`
   prints its commands as `  · nix <name> - description` under `Main commands:` / `Help commands:` /
   `Utility/scripting commands:` headings; that bullet-list strategy is what recovered its 26 commands.
2. **Probe (container)** — every candidate, 4 forms → `programs/<name>/sub/<sub>/<fid>.{out,err,rc}`
   (rc file carries `"<exit> <argv>"`), no per-program cap.
3. **Depth 2** — `organize_subcommands.py` applies the generic parser and finds no depth-2 list;
   `nix`'s nested help uses the same `· nix <sub> <sub2> - desc` bullets, so a host step
   (`subcmd_parse.extract_candidates(..., path=[sub])`) recovered **57 depth-2 candidates under 8 `nix`
   parents**: `config` 2, `derivation` 2, `flake` 9, `hash` 6, `nar` 4, `profile` 7, `registry` 5,
   `store` 22. They are recorded in `subcommands/depth2_candidates_nix.json` and probed with the same
   4 forms via `subcommands/tasks_depth2_nix.tsv`; stored at `programs/nix/sub/<sub>/<sub2>/<fid>.*`.
   `probe_stats.json` was corrected by hand for `depth2_nodes_with_candidates` / `depth2_candidates`
   (the generic organizer reports 0 there because it does not parse bullets).
4. **Manifest** — `subcommands/subcommands.jsonl`: one line per probed form
   `{program, path, depth, form, form_id, argv, rc, bytes, bytes_out, bytes_err, sha256, text_file,
   stream, help_like, truncated, raw_text_file}`; `help_like` is shape/stream based (usage line, ≥2
   option lines, or commands/options vocabulary), not exit code.

## Counts

| metric | value |
|---|---|
| programs with a help capture | 464 |
| programs with a command list (candidates found) | 27 |
| candidate subcommands | 122 (41 generic + 81 from `subcmd_parse.py`, 25 of them `nix`) |
| — from multicall applet runs | 0 |
| candidates skipped by the deny list | 2 (`git rm`, `tput init`) |
| programs probed | 27 |
| depth-1 nodes probed | 120 |
| depth-1 probes (4 forms each) | 480 |
| depth-2 nodes probed | 57 |
| depth-2 probes | 228 |
| probes total | **708** |
| depth-1 nodes with a help-like hit (≥1 of 4 forms) | 105 / 120 |
| depth-2 nodes with a help-like hit | 55 / 57 |
| help-like probes (form level) | 206 / 55 |
| depth-1 nodes that expanded to a depth-2 list | 8 (all `nix`) |
| depth-2 candidates probed | 57 |
| timeouts (rc 124) | 0 |
| probes empty on both streams | 1 |
| probes truncated at 256 KiB | 12 |

Form-level help-like: `--help` 150, `-h` 74, `help <sub>` 20, `<sub> help` 17 of 177 each.

## Top programs by probed subcommand nodes

| program | depth-1 nodes | nodes with help-like output | depth-2 nodes | depth-2 nodes with help-like output | kind |
|---|---|---|---|---|---|
| `nix` | 26 | 26 | 57 | 55 | multi-call CLI (bullet-list help) |
| `blkpr` | 18 | 18 | 0 | 0 | util-linux PR command |
| `tar` | 13 | 8 | 0 | 0 | GNU tar (mostly prose noise) |
| `git` | 8 | 7 | 0 | 0 | git-minimal (`rm` denied) |
| `scalar` | 8 | 4 | 0 | 0 | git scalar |
| `blkzone` | 6 | 6 | 0 | 0 | util-linux zoned block device ops |
| `irqtop` | 5 | 5 | 0 | 0 | interactive keys, not commands |
| `rfkill` | 4 | 4 | 0 | 0 | rfkill event/list/block/toggle |
| `cpio` | 3 | 3 | 0 | 0 | usage noise |
| `instmodsh` | 3 | 3 | 0 | 0 | perl interactive shell (`l m q`) |

All programs with a command list (depth-1 nodes probed / nodes with help-like output):

`nix` 26/26, `blkpr` 18/18, `tar` 13/8, `git` 8/7, `scalar` 8/4, `blkzone` 6/6, `irqtop` 5/5, `rfkill` 4/4, `tput` 3/3, `route` 3/3, `ipcrm` 3/0, `instmodsh` 3/3, `cpio` 3/3, `coresched` 2/2, `ctrlaltdel` 2/2, `hostname` 2/2, `man` 1/0, `vdpa` 1/1, `dpll` 1/1, `rdma` 1/1, `dcb` 1/1, `ip` 1/1, `bridge` 1/1, `tc` 1/1, `netshaper` 1/0, `devlink` 1/1, `sed` 1/1

`nix` depth-2 nodes (55 help-like of 57): `flake` 9 (archive, check, clone, lock, metadata, prefetch,
prefetch-inputs, show, update), `store` 22 (add, add-file, add-path, cat, copy-log, copy-sigs, delete,
diff-closures, dump-path, gc, ls, …, verify), `profile` 7 (add, diff-closures, list, remove, rollback,
upgrade, wipe-history), `hash` 6 (convert, representation, to-base16, to-base32, to-base64, to-sri),
`registry` 5 (add, list, pin, remove, resolve), `nar` 4 (cat, dump-path, ls, pack), `config` 2
(check, show), `derivation` 2 (add, show). Depth 3 was not attempted (protocol cap = 2).

## Failures and caveats

- **Deny list** (R-PROG-10, on program and subcommand tokens): 2 candidate nodes were never executed —
  `git rm`, `tput init` — so `git` shows 8 of 9 and `tput` 3 of 4. The in-container deny list also
  covers `passwd, su, sudo, mount, umount, sysctl, chmod, chown, useradd, systemctl, ...`.
- **`3` programs had candidates but no help-like output on any form**: `ipcrm` (3 — takes
  `-m/-q/-s` flags; names came from its usage line), `man` (1 — `e`, false positive), `netshaper`
  (1 — requires root/CAP_NET_ADMIN). `nix` depth-2 `store delete` and `store gc` were probed like any
  other node inside the throwaway container (no host effect).
- **Timeouts (rc 124)**: 0. **Empty on both streams**: 1 (`scalar unregister`, `<sub> help`).
  **Truncated at 256 KiB**: 12 probes — all `instmodsh` (`l`, `m`, `q` × 4 forms): the interactive
  script ignores argv and loops reprinting its command table until `RLIMIT_FSIZE` stops it.
- **Extraction noise** (help text has no schema): `tar` 13 (words like `archives`, `gnu`, `pax` from a
  prose example block; 8 look help-like), `irqtop` 5 (interactive single-letter keys), `cpio` 3,
  `instmodsh` 3 (interactive shell verbs), `man e`, `sed script-only-if-no-other-script`,
  `blkpr based`/`Ignore`. They were probed anyway and are marked `help_like:false` where they miss.
  Genuine tables: `nix` 26, `blkpr` 18, `git` 8, `scalar` 8, `blkzone` 6, `rfkill` 4, `ipcrm` 3,
  `route` 3, `tput` 3, `ctrlaltdel` 2, `hostname` 2, `coresched` 2, and 8 single-node
  `ip`/`tc`/`bridge`/`dcb`/`devlink`/`dpll`/`rdma`/`vdpa` "OBJECT | COMMAND" blocks from iproute2 help.
- **No multicall programs** on this profile (`busybox` absent; one binary per coreutils applet), so the
  applet-name source contributed 0.
- **Profile path drift**: the buildEnv store hash differs between harvest and probe containers;
  `probe_subcommands.sh` falls back to `command -v <name>` — used for every task in the extra rounds.
- **Harness note**: the base round ran through `run_subcommands.sh`; the three delta rounds
  (`tasks_extra.tsv`, `tasks_extra2.tsv`, `tasks_depth2_nix.tsv`) were manual `docker cp` /
  `probe_subcommands.sh` / `organize_subcommands.py` steps in one kept container `sub-nixos-extra`
  (docker `rm` was blocked in this session, so that container may still be listed). `organize_subcommands.py`
  re-derives depth-2 tasks with the generic parser and overwrote `tasks_depth2.tsv` with 0 lines;
  the real depth-2 task list is `tasks_depth2_nix.tsv` and `depth2_candidates_nix.json`.

## Files

- `subcommands/subcommands.jsonl` — manifest, one line per probed form (708 lines)
- `subcommands/candidates.tsv`, `subcommands/stats.json` — candidates + extraction counts (122 / 27 programs)
- `subcommands/tasks_depth1.tsv`, `tasks_extra.tsv`, `tasks_extra2.tsv`, `tasks_depth2_nix.tsv` — task lists (`tasks_depth2.tsv` is empty, see caveat)
- `subcommands/depth2_candidates_nix.json` — 57 depth-2 candidates under 8 `nix` nodes
- `subcommands/probe_stats.json` — counters above; `prep.log`, `prep2.log`, `probe_depth1.log`,
  `probe_extra.log`, `probe_extra2.log`, `probe_depth2.log`, `organize1.log`
- `programs/<name>/sub_candidates.json`, `programs/<name>/sub_candidates_depth2.json` (generic only)
- `programs/<name>/sub/<sub>[/<sub2>]/<fid>.{out,err,rc}` — captured help text (raw copies in `raw/sub/`)
