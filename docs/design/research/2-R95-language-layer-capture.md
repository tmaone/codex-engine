# 2-R95 — Language layer capture: results on six Linux families, peculiarities, normalized sets

| Field | Value |
|---|---|
| Round | `2-R95` · 2026-12-29 · CPU only (VMs) |
| Item | 2-R94 §3 (B6 language layer), owner 2026-12-29: capture every language whose binaries are distributed |
| Code | `harvest/vm/devlangs.json` (28 languages + per-family required/optional/lint-fmt-LSP + `post`), `in_vm_provision_langs.sh`, `provision_langs.sh` |
| Records | `data/vm/langprov/<family>/out/meta/dev_langs.tsv` (88 rows per family: language · tool · path · version · present\|absent), `langprov.full.log`, `lang_commands.tsv`, `lang_rc.tsv` |

## 1. What was run

For six Linux families (dpkg: ubuntu-26.04, debian-13; rpm: fedora-45; pacman: arch; apk:
alpine-3.24; zypper: opensuse-tumbleweed): the required batch (core+preferred: build-essential,
rust, cargo, go, node, npm, python3, shellcheck…), the **optional batch** (all §12.4 optional
languages: java, ruby, php, r, elixir, erlang, haskell, lua, perl, ocaml, clojure, scala, fortran,
zig where packaged, dotnet, julia where packaged, plus lint/fmt/LSP packages: clangd,
clang-format, clang-tidy, rustfmt, clippy, rust-analyzer, gopls, mypy, ruff, shfmt) and a
normalized npm post-install (`pnpm typescript typescript-language-server pyright eslint
prettier`, run wherever npm exists). Per-package fallback records missing names instead of
failing the batch. Darwin entry normalized in devlangs.json (macOS CLT + Homebrew optional set);
the darwin capture itself is not run in this pass.

## 2. Results (present / 88 rows)

| family | present | absent | languages with a toolchain present |
|---|---|---|---|
| ubuntu-26.04 | **58** | 30 | 22 (c cpp rust python js ts go java ruby php r kotlin elixir erlang haskell lua clojure ocaml perl scala fortran shell) |
| debian-13 | **58** | 30 | 21 (same, no clojure) |
| fedora-45 | **52** | 36 | 21 (+zig) |
| arch | **54** | 34 | 21 (+zig) |
| alpine-3.24 | **46** | 42 | 17 |
| opensuse-tumbleweed | **47** | 41 | 19 |

Lint/fmt/LSP present everywhere: **clangd, clang-format, clang-tidy, rustfmt, shfmt, gem, mvn**
(plus gopls on arch/alpine, rust-analyzer on debian/alpine/fedora, mypy/ruff on debian/arch/fedora/opensuse,
cabal/ghc-pkg on the ghc families). npm post-install gave pnpm/typescript/pyright/eslint/prettier/
typescript-language-server on ubuntu, debian, arch, alpine (2 families' post failed — see §3).

Present across all six: gcc, g++, make, cmake, rustc, cargo, go, node, npm, python3, java/javac,
ruby+gem, R, elixir+mix, erlang/erl, gfortran, perl, bash/sh, clangd, clang-format, clang-tidy,
rustfmt, shfmt, mvn, gem.

Absent across all six (not in any distro repo, recorded `absent`): **julia, swift, kotlin
(kotlinc), dart, dotnet, solidity, rustup, uv, zsh, opam, cpanm, golangci-lint, black,
clojure/deps, scala/coursier, maven-as-`maven` (the binary is `mvn` — present)**.

## 3. Peculiarities found (accounted so the next pass is easier)

1. **`mix --version` consumes stdin** — in the `while read` probe loop it swallowed the rest of
   the file (the first run recorded 42 of 88 rows). Fixed: every probe command redirects stdin
   (`</dev/null`). Any host-side probe harness must do the same.
2. **Arch ARM mirror 404 on a stale sync db** — `pacman -S rust` failed until `pacman -Syy`;
   added per-owner refresh (`apt-get update`, `pacman -Syy`, `apk update`, `zypper refresh`,
   `dnf makecache`).
3. **`shellcheck` is not in the Arch ARM repo** — recorded absent.
4. **Name vs binary drift**: `maven` package manager's binary is `mvn`, `bundler`'s is `bundle`;
   §12.4 names managers abstractly — the tool list now probes `mvn`/`bundle`/`gem` separately.
5. **julia, dotnet, swift, kotlin, dart, solidity, uv, rustup are not distro packages** in these
   six families: they exist only via upstream installers (curl/rustup/dotnet-install/sdkman).
   The family packs will say `absent`; a host that installs them upstream gets them via host
   overlay / seed refresh (protocol 35 §13).
6. **npm post-install** for global JS tools worked on 4 of 6 families (network to the npm
   registry); fedora and opensuse missed it — to retry with `--ignore-scripts` or a different
   registry setting at the next pass.
7. `kotlin` shows "present" through `gradle` (the manager is present; `kotlinc` is absent) — the
   tool-level rows, not the language, are the truth.
8. `go version` (no `--version`) and `sh` (illegal `--version`) needed special cases in the
   version probe.

## 4. Next

- **darwin**: run the same normalized list through Homebrew/CLT on this host (`brew` owner) when
  CPU headroom allows; macOS CLT already supplies clang/clangd/clang-format/make/git/python3/swift.
- Add the gaps found (ninja-build, zsh, maven→mvn mapping fixed, dotnet where present) to the
  optional lists; rerun post-install on fedora/opensuse.
- **gentoo + nixos** remain hand-runs (portage compiles rust from source; `nix-env -iA` needs
  attribute paths).
- The **recapture** (`capture_dev.sh` → organize → docs parse → cards → claims) to bring these
  toolchains into `data/development/<family>` and hence into the seed.
