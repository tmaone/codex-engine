# `harvest/` — dataset acquisition harness

Everything that builds the program-surface dataset (`data/programs/`) and the ProgramCards
(`data/cards/`). Repeatable by design: pinned images, digests recorded per snapshot,
POSIX-shell + Python 3, no third-party packages.

| File | Role |
|---|---|
| `in_container.sh` | the in-container sweep: census before/after the doc install, owners, tars of man/info/doc/completions, package DB, the 10 help forms |
| `run_family.sh` | host driver for one family (`docker cp` flow — no bind mounts) |
| `prep-<family>.sh` | per-family frame + documentation-package install (ubuntu, debian, fedora, opensuse, arch, gentoo, alpine, nixos, nixos-system) |
| `organize.py`, `organize-nixos.py` | build `programs/<name>/…` and `os/…` from `raw/` |
| `harvest_macos.py` | macOS host sweep (OS-default programs, dev/CLT excluded by code-signature identifier) |
| `denied_probe_macos.py` | the canary-gated seatbelt pass for the deny-listed names (R-PROG-SANDBOX-macos.md) |
| `extract_subcommands.py`, `organize_subcommands.py`, `probe_subcommands.sh`, `run_subcommands.sh`, `subcommands_report.py`, `subcommands_macos.py`, `subcmd_parse.py` | the uncapped subcommand pass (depth 2) |
| `census_*.py` | source-yield census: completions, mandoc sections, whatis, binary `strings` probe (2-R28) |
| `consensus_lib.py`, `consensus_measure.py` | cross-family consensus measurement (2-R29) |
| `build_card_example.py` | deterministic card builder used for the worked example in `schemas/examples/` |
| `vm/` | **VM snapshot pipeline (protocol 32, 2-R52)** — native Lima VM per family: `vmrun.sh <family> <stage>` (pin/create/provision/capture/organize/verify/trim/retire), see `vm/README.md`. Replaces the container harvest family by family |

Data goes to `data/` (git-ignored). Protocol: `docs/3-implementation/22-program-surface-dataset-protocol.md`,
`docs/3-implementation/23-program-card-expression-protocol.md`. Reports: `docs/2-research/2-R15…R31`.
