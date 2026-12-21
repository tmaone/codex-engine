# Toolchain baselines — userlands, package managers, naming precedents

Round-7 research (2026-12-21). Probed on this host (macOS 27.3 arm64, bash 3.2.57, BSD
sed/find/stat/date, Homebrew 7.0.21, Nix 2.36.1) and in `alpine:3.25.1` (BusyBox 1.38.0).
**[H]** = host-verified this round; **[W]** = web-verified (dated below); **UNVERIFIED** = unchecked.

## 1. Three userlands — divergent commands

| Command | GNU (Debian/Fedora) | macOS 27.3 / BSD | BusyBox 1.38 (Alpine) |
|---|---|---|---|
| `sed -i 's/a/b/' f` | works | fails (needs suffix arg) | works [H] |
| `sed -i '' 's/a/b/' f` | fails (`''` = script) | works | fails [H] |
| `sed -r` | works | fails (`-E` only) | works [H] |
| `sed --version` | prints | `illegal option -- -` [H] | `not GNU sed version 4.0` [H] |
| `date -d DATE` | works | `illegal option -- d` [H] | works [H] |
| `date -v-1d` | fails | works [H] | `unrecognized: v` [H] |
| `stat -c '%s'` | works | fails [H] | works [H] |
| `stat -f '%z'` | means *filesystem* | works (format) [H] | means filesystem |
| `find -printf` | works | fails [H] | `unrecognized` [H] |
| `find -newermt DATE` | works | **works**, man `-newerXY` [H] | `unrecognized` [H] |
| `grep -P` | works | fails | `unrecognized option: P` [H] |
| `xargs -d '\n'` | works | fails | `unrecognized option: d` [H] |
| `awk 'BEGIN{print systime()}'` | gawk works | fails [H] | works [H] |
| `tar` / `getopt --long` | GNU tar; GNU getopt, `--test` rc 4 | `bsdtar 3.5.3`; no long opts — `--long` **silently an operand** [H] | busybox tar 1.38; `-l` works [H] |
| shell | bash 5: `declare -A`, `${x,,}` | bash 3.2: `declare -A` invalid [H] | ash: `[[ ]]`, `pipefail` yes; `declare -A`, `printf %q` **no** [H] |

Rules: `sed -i.bak` is the only portable in-place form; `-E` not `-r`; detect by behaviour, never
`--version`; `-newermt` is GNU **and** macOS-27 BSD now.

## 2. musl vs glibc

musl is not ABI-compatible with glibc (other dynamic linker, no symbol versioning): a
glibc-linked release binary does not start on Alpine [W: rodhat.com 2026-08-09]. mise's
`linux-x64/arm64` builds need glibc ≥ 2.18 and separate static `-musl` builds exist [W: mise docs
2026-12-13]; nixpkgs `x86_64-linux` is glibc, musl is another stdenv (`pkgsMusl`) [W: nixpkgs
#25178]. So `linux-musl` is distinct (13.6 MB image [H]) and a gnu nix store will not run there.

## 3. Linux families, managers, non-interactive install

| Family (examples) | Manager | Install | Share evidence |
|---|---|---|---|
| Debian (Ubuntu, Mint, Pop, Kali) | apt/dpkg | `apt-get -y install p` | Ubuntu 15.2 %, Debian 5.0 % of Linux websites [W W3Techs 2026-12-19] |
| RHEL (Fedora, CentOS, Alma, Rocky, Amazon) | dnf/rpm | `dnf -y install p` | CentOS 0.9, Alma/Rocky/Amazon 0.2 each, RHEL 0.1 % [W] |
| Arch (Manjaro, EndeavourOS) | pacman | `pacman -S --noconfirm p` | no public share; Steam Deck is Arch |
| Alpine (postmarketOS, containers) | apk | `apk add p` (never prompts) | most-pulled base image (UNVERIFIED) |
| SUSE (Leap, Tumbleweed, SLES) | zypper | `zypper -n install p` | below W3Techs top rows |
| Gentoo | emerge | `emerge --ask=n cat/pkg` | small, source-only |
| NixOS | nix | declarative `configuration.nix`; `nixos-rebuild switch` | n/a |
| macOS | brew | `brew install p` | Apple 16.1 % desktop, Linux 6.12 % [W Statcounter Nov 2026] |

**80 % case.** Linux is 65.1 % of websites with an identified OS (Unix 92.5 %); among identifiable
Linux, Debian+RHEL ≈ 94 % of the points [W W3Techs]. Developers (SO 2025, professional,
multi-select): Windows 49.5 %, macOS 32.9 %, Ubuntu 27.7 %, non-WSL Linux 16.7 % → `darwin`+`linux`
≈ 77 % of respondents [W]. `{brew, apt, dnf, apk}` + `nix` is the 80 % set; pacman/zypper/emerge
are completeness. Define coverage as *share of the declared population* in the spec.

## 4. Containers

Userland comes from the image, not the host (`alpine:3.25` → busybox+apk+musl; `debian:13` →
GNU+apt; `fedora` → dnf; `archlinux` → pacman). `docker` is a host provider, not a distro:
`linux-docker-apt` conflates scopes. Containers are nested resolutions (`host:
darwin-arm64-brew+docker`, `container: linux-musl-alpine, image@sha256:…`). OCI arch:
`linux/arm64|amd64`.

## 5. Naming precedents

| System | Unit name | Declared in | Pinned by | Composition |
|---|---|---|---|---|
| rustup | `stable-aarch64-apple-darwin`, `nightly-2026-12-01-x86_64-unknown-linux-gnu` [H] | `rust-toolchain.toml` | channel/date, `rustup override` | **override**: flag > `RUSTUP_TOOLCHAIN` > nearest dir > default |
| nix | system `aarch64-darwin`/`x86_64-linux`; ref `nixpkgs#p` | `flake.nix` | `flake.lock` | flake inputs |
| nix shell / develop / run | `nix shell nixpkgs#p -c cmd` (PATH), `nix develop .#s -c cmd` (devShell), `nix run` | — | flake lock | per-command union |
| devbox | `devbox.json {packages, shell, env}` | same | `devbox.lock` | union |
| devenv | `devenv.nix` | nix module | `devenv.lock` | inputs |
| flox | `.flox/env/manifest.toml` (`[install] [vars] [hook] [include] [pkg-groups]`) [W] | manifest | `manifest.lock` | `[include]`; path/FloxHub envs |
| mise | `mise.toml [tools] [env]`; `mise x -- cmd` | `~/.config/mise/config.toml` → project `mise.toml` → `mise.local.toml` | `mise.lock` (UNVERIFIED) | union up-tree; nearest dir wins per tool |
| asdf | `.tool-versions` | same | none | nearest dir wins |
| aqua | `aqua.yaml` `packages: [owner/repo@v1.2.3]`, `registries: [standard, ref: v4.478.0]` [W] | `aqua.yaml` | `aqua-checksums.json` [W] | all root→cwd files union; conflict = error [W] |
| hermit | `bin/hermit.hcl` | repo hcl | nixpkgs rev in hcl | `bin/` prefix, `hermit env` |
| proto | `.prototools` | TOML | none | per-dir, `proto run` |
| pkgx | `pkgx.yaml`; `pkgx +python@3.12 cmd` | yaml | pantry repo | on-demand union |
| uv | `pyproject.toml` + `uv.lock`; `uv run`, `uv tool` | project | `uv.lock` | one env per project |
| conda/mamba | `environment.yml` | name, channels | none (needs conda-lock) | named envs |
| guix | `guix shell -m manifest.scm`; `guix time-machine -C channels.scm` | scheme manifest | channels commit | manifest union |

Lessons: names are platform triples or plain words; **versions live in the lock** (rustup's
date-in-name is a pin in disguise). Composition is **union** (nix inputs, flox include, mise, aqua)
or **nearest-wins override** (rustup, asdf) — never both silently. Discovery walks up from cwd.

## 6. PATH and resolution

brew prefix is `/opt/homebrew` (arm64) or `/usr/local` (Intel); `brew shellenv` emits
`PATH="/opt/homebrew/bin:/opt/homebrew/sbin${PATH+:$PATH}"` [H] — arch is load-bearing. nix:
multi-user macOS `…/profiles/default/bin` [H], per-user `~/.nix-profile/bin`, NixOS/nix-darwin
`/run/current-system/sw/bin`. `mise activate` re-sorts PATH per directory, so PATH is a runtime
fact. `command -v` finds builtins and functions; `which` sees PATH binaries only (missed a
function, printed `/bin/echo` for the builtin [H]); aliases are invisible to `command -v` in
non-interactive bash 3.2 [H]; `type -a` lists all. Resolve with `command -v`.

## 7. Dry-run

apt `-s` · dnf `--assumeno` (dnf 4; dnf 5 UNVERIFIED) · pacman `--print`/`-Sp` · apk `--simulate`
· zypper `--dry-run` · emerge `-p` · nix `--dry-run` [H] · brew `-n` [H 7.0.21] · docker: none
(UNVERIFIED). Only docker lacks one.

## 8. Nix as manager and as pure toolchain

Host: 2 228 store paths / 256 MB; `nix shell nixpkgs#hello -c hello` **0.69 s cold** (incl.
unpacking nixpkgs), **0.14 s warm**; closure 45.9 MB [H]. Paths are
`/nix/store/<32-hash>-<name>-<version>`, immutable, so a resolution can record an exact path. GC:
`nix store gc` or legacy `nix-collect-garbage -d` (drops generations; both present [H]). `nix
shell` = per-command union PATH, no install, no state, `flake.lock` pins the rev; it differs by
system string, and a gnu store does not run on musl.

## 9. Grammar proposal (extends draft §19.2)

```
toolchain-id := platform ["-" arch] ["-" distro] ["-" pkgset] ["-ext[" ext {"," ext} "]"]
platform     := "darwin" | "linux" | "freebsd"
arch         := "arm64" | "x86_64" | "armv7" | "riscv64"   ; canonical, never aarch64/amd64
distro       := "debian"|"fedora"|"arch"|"alpine"|"suse"|"gentoo"|"nixos"|"wsl"
pkgset       := pkg {"+" pkg}                               ; ordered, first wins
pkg          := "sys"|"brew"|"nix"|"apt"|"dnf"|"pacman"|"apk"|"zypper"|"emerge"|"port"|"docker"
ext          := segment {"." segment}                       ; lowercase [a-z0-9_]
```

Changes to the draft: add **arch** (brew prefix, nix system, rustup triple, OCI vary by it); **drop
`docker` from distro** (§4); `linux-sys` has no libc implication — write `linux-musl-sys` for musl;
ext sorted; version only in `@lock`. Platform must be in the id because the same step has three
spellings, prebuilt ABI depends on arch+libc, PATH layout depends on arch, a tool card measured on
one baseline is false on another, and cached ids must mean one resolution on every host.

| platform | id | pkg |
|---|---|---|
| macOS arm64 / Intel | `darwin-arm64` / `darwin-x86_64` | brew, nix, sys |
| Debian/Ubuntu | `linux-x86_64-debian`, `linux-arm64-debian` | apt, apt+nix |
| Fedora/RHEL | `linux-x86_64-fedora` | dnf |
| Arch | `linux-x86_64-arch` | pacman |
| Alpine | `linux-x86_64-alpine` | apk (musl implied) |
| SUSE / Gentoo | `…-suse` / `…-gentoo` | zypper / emerge |
| NixOS | `linux-x86_64-nixos` | nix (`/run/current-system/sw/bin`) |
| container | nested `linux-musl-alpine` | image-defined |

Aliases to fold: `uname -m` arm64/x86_64 · rustup `aarch64-apple-darwin`,
`x86_64-unknown-linux-gnu|musl` · nix `aarch64-darwin`, `x86_64-linux` · OCI `linux/arm64|amd64`
· Debian `arm64|amd64`.

## 10. Manager capability matrix

| Manager | install | remove | list | dry-run | rootless | pin |
|---|---|---|---|---|---|---|
| apt | `-y install` | `-y remove` | `dpkg -l` | `-s` | no | `p=1.2.3`, hold |
| dnf | `-y install` | `-y remove` | `list installed` | `--assumeno` | no | `p-1.2.3`, versionlock |
| pacman | `-S --noconfirm` | `-R --noconfirm` | `-Q` | `--print` | no | cache downgrade |
| apk | `add` | `del` | `apk info` | `--simulate` | no | `p=1.2.3-r0` |
| zypper | `-n install` | `-n remove` | `se -i` | `--dry-run` | no | `p=1.2`, `addlock` |
| emerge | `--ask=n` | `-C` | `equery list` | `-p` | no (prefix except.) | `=cat/pkg-1.2.3` |
| nix | `profile install` | `profile remove` | `profile list` | `--dry-run` | **yes** | flake lock / store hash |
| brew | `install` | `uninstall` | `list --versions` | `-n` | **yes** (refuses root) | `brew pin`; Brewfile |
| docker | `run --rm` | `rmi` | `images` | none | optional rootless | `@sha256:…` |
| uv | `tool install` | `tool uninstall` | `tool list` | `--dry-run` | **yes** | `uv.lock` |

**Correction to the draft (§19.1) and to V145:** `find -newermt` *does* exist in macOS 27.3 BSD
`find` (man find documents `-newerXY` with `Y=t`; probe returned the expected empty set for 2030)
[H]. Use `find -printf` as the GNU-only example instead.

## Sources

W3Techs 2026-12-19 w3techs.com/technologies/details/os-linux · Statcounter Nov 2026
gs.statcounter.com/os-market-share/desktop/worldwide · SO 2025 via commandlinux.com (2025-12-17) ·
mise 2026-12-13 mise.jdx.dev/installing-mise.html · nixpkgs musl #25178, #94228 · flox
flox.dev/docs/man/manifest.toml · aqua aquaproj.github.io/docs/reference/config/ · host probes
V146–V158.
