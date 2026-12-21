# Dev-domain toolchains, package managers, LSPs, OS baselines

Round-9 research (2026-12-21). **[H]** = probed today on macOS 27.3 arm64 (Xcode 27.3 at
`/Applications/Xcode.app`, CLT at `/Library/Developer/CommandLineTools`, Docker 29.10 on Ubuntu
24.04) or inside `debian:trixie`, `fedora:43`, `alpine:3.23`; **[W]** = web source dated below;
**UNVERIFIED** = unchecked. Licences for LSP repos read from `gh api repos/<r>` + `LICENSE*` today.

## 1. Language × toolchain

FP = first-party (language's own org/team); 3P = third-party; v = vendor/foundation official
(Apple, JetBrains, Microsoft, Shopify, Eclipse, Scala Center). LSP cell = server (licence; FP/3P).

| Lang | compiler | build | pkg (+ registry) | test | lint | fmt | LSP (licence; party) | version mgr |
|---|---|---|---|---|---|---|---|---|
| C | `cc`,`gcc`,`clang` | `make`, `cmake`+`make`, `meson`+`ninja` | none; system pkg, conan/vcpkg | ctest, `check` | clang-tidy, cppcheck | clang-format | clangd (Apache-2.0 WITH LLVM-exc; FP) | system, `zig cc` |
| C++ | `c++`,`g++`,`clang++` | same | conan/vcpkg | GoogleTest, Catch2, ctest | clang-tidy | clang-format | clangd (FP) | system |
| Rust | `rustc` | `cargo build` | cargo / crates.io | `cargo test` | clippy | rustfmt | rust-analyzer (MIT OR Apache-2.0; FP) | rustup |
| Python | `python3` | none; uv/hatch build | pip, uv, poetry / PyPI | pytest, unittest | ruff check | ruff format, black | pyright (MIT; 3P), basedpyright (MIT; 3P), pylsp | pyenv, `uv python`, mise |
| JS/TS | `node`, `tsc` | tsc, esbuild, vite | npm, pnpm, yarn, bun / npmjs | `node --test`, vitest, jest | eslint, oxlint | prettier, biome | typescript-language-server (Apache-2.0; 3P), tsgo | nvm, fnm, volta, mise |
| Go | `go` | `go build` | go modules / proxy.golang.org | `go test` | go vet, golangci-lint (GPL-3.0) | gofmt | gopls (BSD-3-Clause; FP) | go toolchain directive |
| Java | `javac`,`java` | maven, gradle | Maven Central | JUnit 5 | Error Prone, Checkstyle, SpotBugs | google-java-format, spotless | jdtls (EPL-2.0; v) | sdkman, jenv, mise |
| C# | `dotnet` (csc) | `dotnet build` | NuGet / nuget.org | `dotnet test` | Roslyn analyzers | `dotnet format` | Roslyn LSP (MIT; v); OmniSharp (MIT; 3P) | dotnet-install, `global.json` |
| Ruby | `ruby` | rake, bundler | RubyGems / rubygems.org | minitest, rspec | rubocop | rubocop -a, syntax_tree | ruby-lsp (MIT; v) | rbenv, rvm, chruby, mise |
| PHP | `php` | composer, `php -S` | Composer / Packagist | phpunit, pest | phpstan, psalm | php-cs-fixer, pint | intelephense (proprietary; 3P), phpactor (MIT; 3P) | phpenv, mise |
| Swift | `swiftc`,`swift` | `swift build`, `xcodebuild` | SwiftPM (git URLs, no registry) | `swift test` | SwiftLint | swift-format (FP), SwiftFormat | sourcekit-lsp (Apache-2.0; FP) | Xcode toolchains, swiftly |
| Kotlin | `kotlinc` | gradle, maven | Maven Central | JUnit 5, kotlin.test | detekt, ktlint | ktlint, ktfmt | kotlin-lsp (Apache-2.0; v), kotlin-language-server (MIT; 3P) | sdkman, mise |
| Dart | `dart` | `dart compile`, build_runner | pub / pub.dev | `dart test` | `dart analyze` (FP) | `dart format` | analysis server (BSD-3-Clause; FP) | fvm, mise |
| R | `R`,`Rscript` | `R CMD INSTALL/BUILD` | CRAN, pak | testthat | lintr | styler | languageserver (MIT; 3P), air | rig, mise |
| Julia | `julia` | Pkg.jl | General registry | `Pkg.test` | JET.jl | JuliaFormatter.jl | LanguageServer.jl (MIT; 3P) | juliaup |
| Elixir | `elixir`,`elixirc` | mix | Hex / hex.pm | `mix test` (ExUnit) | credo | `mix format` (FP) | elixir-ls (Apache-2.0; 3P), Lexical | asdf, mise, kiex |
| Erlang | `erl`,`erlc` | rebar3 | Hex / hex.pm | eunit, common_test | dialyzer, elvis | erlfmt | erlang_ls (Apache-2.0; 3P, **archived** [H]) | kerl, mise |
| Haskell | `ghc` | `cabal build`, `stack build` | Hackage | `cabal test` (hspec, tasty) | hlint, stan | ormolu, fourmolu | haskell-language-server (Apache-2.0; FP) | ghcup |
| Lua | `lua`,`luajit` | none; luarocks | LuaRocks / luarocks.org | busted | luacheck | stylua | lua-language-server (MIT; 3P) | mise, hererocks |
| Zig | `zig` | `zig build` | none (`build.zig.zon`) | `zig build test` | `zig ast-check` | `zig fmt` | zls (MIT; 3P) | zigup, mise |
| Perl | `perl` | Makefile.PL, cpanm | CPAN / cpanm | prove | perlcritic | perltidy | perlnavigator (MIT; 3P) | perlbrew, plenv |
| Scala | `scalac` via sbt | sbt, mill, scala-cli | Maven Central (Coursier) | MUnit, ScalaTest | scalafix, wartremover | scalafmt | metals (Apache-2.0; v) | coursier, sdkman |
| Clojure | `clojure`/`clj` | tools.deps, Leiningen | Maven Central + Clojars | clojure.test, kaocha | clj-kondo | cljfmt, zprint | clojure-lsp (MIT; 3P) | clojure CLI, mise |
| OCaml | `ocamlopt`,`ocamlc` | dune | opam / opam-repository | `dune test` (Alcotest) | compiler warnings (`dune build @check`) | ocamlformat | ocaml-lsp (ISC; FP) | opam switch, mise |
| Fortran | `gfortran` (ifx) | make, cmake, fpm | fpm (git deps, no registry) | `fpm test` | `-Wall`, flint | fprettify | fortls (MIT; 3P, fortran-lang) | system, conda |
| Solidity | `solc` | forge (Foundry), hardhat | npm, git submodules | `forge test`, `hardhat test` | solhint, slither (AGPL-3.0) | `forge fmt` | solidity-ls (UNVERIFIED licence) | svm, foundryup |
| Shell | `sh`,`bash`,`zsh` | none | system | bats-core, shellspec | shellcheck (GPL-3.0) | shfmt (BSD-3) | bash-language-server (MIT; 3P) | system |

**PEP 668.** PEP 668 "Marking Python base environments as externally managed" [W peps.python.org,
read 2026-12-21] defines a stdlib marker `EXTERNALLY-MANAGED`; pip (≥23.0.1) then refuses with
`error: externally-managed-environment` unless `--break-system-packages`. Probed: Debian 13
`python3` 3.13.5 ships `/usr/lib/python3.13/EXTERNALLY-MANAGED` whose `Error=` text says use
`apt install python3-xyz` [H]; pip is absent from the base image [H]. Fedora 43 python3 3.14.10 has
**no** marker (`find /usr/lib* -name EXTERNALLY-MANAGED` empty [H]; Fedora's
`PythonMarkExternallyManaged` change was dropped [W]); none on Alpine [H]. Rule: detect the
marker, never delete it; answer `uv venv`/`uv run` (rootless, `uv.lock`), fallback `python3 -m venv`.

**rustup naming.** Toolchain = channel + host triple: `stable-aarch64-apple-darwin`,
`nightly-2026-12-01-x86_64-unknown-linux-gnu` [H, prior annex §5]; pin via `rust-toolchain.toml`;
precedence flag > `RUSTUP_TOOLCHAIN` > nearest dir > default. `cargo`/`rustc` are rustup proxies
(`~/.rustup/toolchains/<name>/bin`). Toolchain size 1.3 GB [H].

**Notes.** macOS `/usr/bin/gcc`, `cc` are Apple clang 21.0.0; `make` is GNU Make 3.81 [H]. Sizes [H]:
Go 1.27.5 271 MB, Node 26.15 234 MB, Swift 6.4.4 in CLT.

## 2. OS development baselines

| OS | command | contents | size | detect |
|---|---|---|---|---|
| macOS CLT | `xcode-select --install` | clang/clang++, clangd, clang-format, lldb + lldb-dap, make (gnumake), git 2.54, python3 (3.9), swift/swiftc 6.4.4, sourcekit-lsp, swift-format, bison, flex, m4, libtool, perl [H] | **1.3 GB** on disk; SDK 303 MB [H]; download ~2 GB [W] | `xcode-select -p`, `clang --version` |
| macOS Xcode | App Store / `.xip` | CLT + IDEs, xcodebuild, simulators, SDKs, XCTest | **4.0 GB** (Xcode 27.3) [H] | `xcodebuild -version` |
| Debian/Ubuntu | `apt-get -y install build-essential` | gcc, g++, libc6-dev, make, dpkg-dev (+binutils, cpp) [W packages.debian.org trixie] | Debian 13, `--no-install-recommends`: **52 pkgs, 73.4 MB download, 323 MB installed** [H] | `dpkg -s build-essential` |
| Fedora | `dnf -y install @c-development` (current); `@Development Tools` = git, patch, gettext, doxygen, subversion, systemtap, diffstat — no compiler [H group info] | autoconf, automake, binutils, bison, flex, gcc, gcc-c++, gdb, glibc-devel, libtool, make, pkgconf, strace [H] | Fedora 43 arm64: **163 pkgs, 175 MiB download** [H]; installed UNVERIFIED | `rpm -q gcc make` |
| Arch | `pacman -S --needed base-devel` | 26 deps: autoconf, automake, binutils, bison, debugedit, fakeroot, file, findutils, flex, gawk, gcc, gettext, grep, groff, gzip, libtool, m4, make, pacman, patch, pkgconf, sed, sudo, texinfo, which, archlinux-keyring [W archlinux.org 2026-12-21] | UNVERIFIED | `pacman -Q gcc make` |
| Alpine | `apk add build-base` | binutils, file, gcc, g++, make, libc-dev (musl-dev), fortify-headers, patch [W aports APKBUILD] | **37 pkgs, 246.8 MiB rootfs** (incl. ~8 MB base) [H] | `apk info -e build-base` |
| openSUSE | `zypper -n install -t pattern devel_basis` | gcc, gcc-c++, make, autoconf/automake, libtool, git, etc. (pattern) | Tumbleweed dry-run **504 MiB** [H] | `zypper se -t pattern -i devel_basis` (UNVERIFIED) |
| Gentoo | none; `emerge @system` / `emerge gcc make pkgconf` | stage3 carries gcc, binutils, portage; `@system` set is the profile baseline (gcc, glibc, pkgconf UNVERIFIED) | n/a (source) | `emerge -p sys-devel/gcc` |

**Nothing is safe to assume in containers**: `debian:trixie`, `fedora:43`, `alpine:3.23` base
images have no `python3`, `make`, `gcc` or `git` [H]. On desktops, macOS with CLT already has
cc/make/git/python3 **and** swift; most Linux dev installs already have build-essential.

## 3. Tiering recommendation

- **core — no prompt** (one host-manager transaction, ≤ ~500 MB): C/C++ via `cc`, `make`, `python3`,
  `sh`/`bash`, `git`, `pkgconf`. Every native build (cargo, node-gyp, pip sdists, cmake) assumes
  a C compiler + make; `python3` is the universal glue; all six are one apt/dnf/apk/zypper command
  costing 175–504 MiB measured. On macOS already present via CLT.
- **preferred — one-click, user-space** (rootless, no system packages): Rust (rustup, 1.3 GB), Go
  (271 MB), Node+npm (234 MB), SQL clients (sqlite3/psql). Each installs under `$HOME` with its
  own version manager and brings its package manager, so extras stay on demand without sudo.
- **optional — ask first**: Java/JDK (~300 MB, sdkman), Ruby (rbenv), PHP (composer), C# (~
  400 MB .NET SDK), Kotlin/Swift, then the long tail (Dart, R, Julia, Elixir, Erlang, Haskell,
  OCaml, Scala, Clojure, Nim, Fortran, Solidity). Large runtimes, per-language managers that fight
  a system default, low prior probability. Swift is free on darwin (in CLT [H]), optional Linux.

## 4. Package-manager families

| family | registry | manifest | lockfile | install root | isolation |
|---|---|---|---|---|---|
| npm | registry.npmjs.org | package.json | package-lock.json | node_modules, global prefix | per-project; -g opt-in |
| pip | pypi.org | pyproject.toml, requirements.txt | none (pip-tools); uv.lock, poetry.lock | site-packages | venv; PEP 668 marker on Debian |
| maven | Maven Central | pom.xml (Gradle: build.gradle) | none (Gradle: gradle.lockfile) | ~/.m2/repository | per-project classpath |
| composer | Packagist | composer.json | composer.lock | vendor/ | per-project |
| go | proxy.golang.org | go.mod | go.sum | $GOMODCACHE | per-module; no local tree |
| cargo | crates.io | Cargo.toml | Cargo.lock | ~/.cargo/registry; `cargo install` | per-project target/ |
| gem | RubyGems | Gemfile, *.gemspec | Gemfile.lock | gem env home | system-by-default; bundler per-app |
| hex | hex.pm | mix.exs, rebar.config | mix.lock, rebar.lock | deps/, _build/ | per-project |
| pub | pub.dev | pubspec.yaml | pubspec.lock | .dart_tool/, pub cache | per-project |
| cocoapods | trunk CDN | Podfile | Podfile.lock | Pods/ | per-project (iOS) |
| nuget | nuget.org | *.csproj, Packages.config | packages.lock.json | ~/.nuget/packages | per-project assets |
| opam | opam-repository | *.opam, dune-project | opam.lock (2.2+) | ~/.opam switches | per-switch |
| cabal | Hackage | *.cabal, cabal.project | cabal.project.freeze, plan.json | ~/.cabal/store | per-project |
| cpan | CPAN / MetaCPAN | cpanfile, Makefile.PL | cpanfile.snapshot (Carton) | site_perl | global; local::lib/perlbrew |

## Sources

peps.python.org/pep-0668 (read 2026-12-21) · packages.debian.org/trixie/build-essential ·
archlinux.org/packages/core/any/base-devel (2026-12-21) · alpine aports `main/build-base/APKBUILD` ·
pkgs.alpinelinux.org edge build-base · Fedora 43 `dnf group info` [H] · openSUSE Tumbleweed
`zypper --dry-run` [H] · developer.apple.com "Installing the command-line tools" · GitHub `LICENSE`
via `gh api` 2026-12-21 · host/container probes today. **Corrected:** Fedora 43 `Development Tools`
has no compiler; `@c-development` does [H] (search snippets are stale). **Corrected:** Xcode.app on
27.3 is 4.0 GB, not ~13 GB [H].

Proposed verification rows: V177 (Fedora `Development Tools` ≠ C toolchain; `@c-development` = gcc,
gcc-c++, make, 163 pkgs/175 MiB — **false**); V178 (Debian build-essential ≈ tens of MB — **true
installed**: 73.4 MB download, 323 MB installed, 52 pkgs); V179 (Fedora enforces PEP 668 —
**false**, no marker on python3 3.14.10; Debian 13 has it).
