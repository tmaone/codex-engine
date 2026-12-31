# Side sprint — convergence of the language-layer capture (deferred: GPU lease / CPU headroom)

Recorded 2026-12-29 (owner: shut the VMs, mark the missing steps, come back when headroom frees).
The language layer of the development landscape is provisioned on six Linux VM families
(`data/vm/langprov/<family>/out/meta/dev_langs.tsv`, 88 rows each, 2-R95). Nothing here is lost —
each item is ticketed so the convergence run is mechanical.

## Done (official record)

- `harvest/vm/devlangs.json`: 28 languages (§12.4) + per-family `required` / `optional` / lint-fmt-LSP
  packages + normalized `post` (npm global tools); macOS entry normalized (`xcode-select` CLT + brew
  29 optionals).
- `in_vm_provision_langs.sh` + `provision_langs.sh` with per-owner refresh, per-package fallback,
  stdin-safe probe (`</dev/null` — `mix --version` ate the loop), pulls `dev_langs.tsv` + rc/cmd logs.
- Provisioned (required + optional + lint/fmt/LSP + npm post): ubuntu-26.04 58/88 · debian-13
  58/88 · fedora-45 52/88 · arch 54/88 · alpine-3.24 46/88 · opensuse-tumbleweed 47/88 present.
- Protocol 22 §15 + §12.4 amended; OPEN-ITEMS updated; report 2-R95.
- VMs stopped after the run.

## Missing steps — the side-sprint queue

| # | step | state | notes |
|---|---|---|---|
| S1 | **darwin capture** (Homebrew/CLT): run the same normalized list on this macOS host | **done 2026-12-31** (ORD-169) | `brew` owner branch added to `in_vm_provision_langs.sh`; `harvest/vm/provision_langs_darwin.sh` ran required via brew (rust, go, node, pnpm, python) + npm post, optionals probed as-found with `ONLY_REQUIRED=1`: **53 present / 35 absent** of 88 rows in `data/vm/langprov/darwin/out/meta/dev_langs.tsv` (git-ignored). Absent includes the optional-only package-manager names (`maven`, `gradle`, `dotnet`, `php`, `composer`, `cabal`, `opam`, `R`, `solc`, `clang-format`…) — the brew-installable optionals were not installed by this run |
| S2 | **gentoo** (portage — `emerge dev-lang/rust` compiles from source) and **nixos** (nix-env channel attribute paths) language frames | pending (hand-run, long) | required + optional; gentoo rust compile is hours |
| S3 | **upstream-only languages** — julia, dotnet, swift, kotlin, dart, solidity, uv, rustup (absent in all 6 distro repos, recorded `absent`) | pending (upstream installers: curl/rustup/dotnet-install/sdkman) or accept host-local | decide: ship as family optional via upstream scripts, or leave to host overlay |
| S4 | **small package gaps**: `ninja-build`, `zsh`, `mvn` mapping (done in probe), `maven` name; retry npm post-install on fedora/opensuse (`--ignore-scripts` / registry) | pending | 5-minute edits to devlangs.json + rerun |
| S5 | **recapture the development snapshots** with the language toolchains in place: `harvest/vm/capture_dev.sh <family>` → organize → docs parse (`probes/docs/parse.py --dev`) → cards → claims (subcommand pass, etc.) | pending (VM time; the substantial part) | brings the ~200–400 programs/toolchains per family into `data/development/<family>` (programs, docs, help, subcommands, cards, claims, lingual rows) |
| S6 | **seed rebuild** (platform packs) after S5: family packs include the language layer; ledger rebuilt; verify counts | pending (after S5) | 2-R93 §11, protocol 35 §13 |
| S7 | **update scope 12.4/22 §15 records** with the measured results (present/absent per family) | pending (with S5) | |

## Trigger

When the GPU lease and CPU bounds are free (ultra job finished) and headroom returns: start at S4
(edits), then S1 (darwin, quick), S2, S5 (recapture, long), S6.

## Pointers

- Report: `docs/design/research/2-R95-language-layer-capture.md`
- Frame: `harvest/vm/devlangs.json` · scripts: `harvest/vm/{in_vm_provision_langs.sh,provision_langs.sh}`
- Records: `data/vm/langprov/<family>/{langprov.log,out/meta/dev_langs.tsv,out/meta/lang_rc.tsv,out/langprov.full.log}`
- Protocol 22 §15, §12.4 (spec), 2-R94 §3
