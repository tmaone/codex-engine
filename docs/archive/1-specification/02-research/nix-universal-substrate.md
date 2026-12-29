# Nixpkgs as a universal package substrate — round 12 research

Probed 2026-12-22 (macOS 27.3 aarch64-darwin, Nix 2.36.1, nixpkgs-unstable rev `1e69be93f906`,
snapshot 2026-12-17). `[H]` measured here; `[D]` upstream docs; UNVERIFIED = not checked. Raw:
`data/nix-substrate-probe.json`.

## 1. Coverage

`packages.json.br` (10.6 MB brotli → 422.8 MB raw): **152,779 attrs / 117,241 unique `pname`**
(127,094 pname+version); only **25,247 attrs (23,639 pnames) top-level**, 127,532 nested:
rPackages 35,146, haskellPackages 19,598, python313Packages 11,954 + python314Packages 11,953,
emacsPackages 6,845, texlivePackages 4,761 [H].

Declared `meta.platforms` [H]: x86_64-linux **137,230** attrs / 108,405 pnames; aarch64-linux
135,564 / 107,534; aarch64-darwin **124,893** / 99,541; x86_64-darwin **71** / 22. Linux-only
~12.8k, darwin-only 0, both ~124.9k, no `platforms` field 14,633. **Nixpkgs 26.11 dropped
x86_64-darwin** (26.05 last; security fixes to 2026-12-31; release notes); nix-darwin is
Apple-silicon-only now (26.05 was its last Intel release) [D]. `platforms` is declared
eligibility, not a build record.

Lacks: Mac casks (7,963 GUI apps / pkg installers / MAS artifacts; bridge nix-darwin
`homebrew.casks`), proprietary binaries except unfree (8,920 attrs, gated); kernel modules,
DKMS, firmware, udev/sysctl and systemd units live in **NixOS modules** (`hardware.
enableRedistributableFirmware`, `systemd.services.*`), not package meta, and do not configure a
non-NixOS host; apt/dnf pinning and security pockets.

## 2. nix-darwin and home-manager on macOS

nix-darwin (commit `b5cf18e`, 2026-12-21): 1,167 option ids; `system.defaults` = **204
`mkOption` in 23 domain modules**: NSGlobalDomain 55, dock 44, trackpad 22, finder 20,
WindowManager 12, loginwindow 12, clock 8, screencapture 7, others 1–5. `CustomUserPreferences` /
`CustomSystemPreferences` are freeform `domain → key → plist value` (bool/int/float/str/path/
subattrs/list; no date/data) — curated domains plus escape hatch, not comprehensive. Also 249
launchd ids (`launchd.user.agents`, `launchd.daemons`), `environment.etc` → `/etc`, and 61
homebrew options (`brews`, `casks`, `masApps`, `taps`, `onActivation` → Brewfile, `brew bundle`).

**Not a replacement.** `defaults-write.nix` emits `defaults write <domain> <key> <plist>`;
user domains via `launchctl asuser <uid> sudo --user=<user> -- defaults write …`, system ones
directly; restarts Dock only, never edits plists or kills `cfprefsd` [H]. `man defaults(1)`
(2011-10-25): a running app may not see the change and "might even overwrite" it; `defaults
write` creates the plist immediately [D; H, prefs annex]. **defaults/cfprefsd stays the write
path**; nix-darwin is a declarative generator over it. Complement: ingest its 1,165
darwin-option docs and `system.defaults.*` as `@writer = nix-darwin` knowledge; no Nix dependency
for the defaults mechanism. home-manager: 5,630 option docs; no OS-defaults equivalent
(UNVERIFIED).

## 3. Cost of leaning on Nix

- **Install**: root once (APFS volume, 3 LaunchDaemons, 32 `_nixbld` users, ~256 MB); rootless
  after; receipted uninstall (prior annex).
- **Store**: +342 MB first nixpkgs tree, +331 MB per second pin; today **1.3 → 1.4 GB, 3,471 →
  26,482 paths** — `nix eval …outPath` probes instantiate `.drv` closures [H].
- **Eval/search**: meta sweep **14.5 s warm**/platform (26,467 records, 9.7 MB); `nix search
  --json` **26.5 s cold / 1.2 s warm**, fields only `description, pname, version`;
  `nix run nixpkgs#hello` 1.35 s cold, `nix shell` 0.69 s cold / 0.14 s warm (round 7).
  packages.json is the rich path: 152,696 positions, 143,541 homepages, 101,226 descriptions,
  27,345 mainProgram [H].
- **Substitutes**: random 45 top-level attrs/system (non-broken, non-unfree, declared platform):
  x86_64-linux **43/43**, aarch64-linux **40/40**, aarch64-darwin **37/38** eval-ok, narinfo
  HTTP 200 from cache.nixos.org (97–100%; small n; excludes broken/unfree, 14.6k/8.9k).
  Popular list 31/31 Linux, 30/31 darwin (vlc unfree) [H].
- **Offline**: flake cached → eval 0.48 s, search 1.5 s; new rev or missing store path needs
  network. Flakes pin a rev; channels are mutable aliases. Nix 2.36 `nix search` lacks licence/
  homepage → use eval sweep or packages.json.

## 4. Prior art

| tool | relation to nixpkgs | status 2026-12-22 |
|---|---|---|
| **Flox** | Base Catalog from a **nixpkgs fork**: evaluates `legacyPackages.<system>.*` (+nodePackages/darwin extras) daily; records narinfo from cache.nixos.org; `allow_broken/unfree/missing_builds`; stabilities unstable→staging→stable→lts | v1.21.1 2026-12-16; GPL-2.0; 4,235★; x86_64/aarch64 Linux, Apple-silicon macOS |
| **Devbox / Nixhub** | `search.devbox.sh/v2/search` measured **0.244 s**; 400k+ versions (docs: 1M versions/100k packages); resolves attr+version→nixpkgs commit | 0.23.1 2026-12-15; 12,540★ |
| **devenv** | "Search 100,000+ packages" at pinned nixpkgs; services/processes | v2.4.0 2026-09-24; 7,905★ |
| **mise** | experimental **native Nix backend**: `nix:` tool installs from binary caches into a private store "without a system Nix install"; `mise nix` CLI, `--flake`; nix manager needs Nix ≥2.24 | v2026.12.15 2026-12-21; 37,269★ |
| **nix-portable** | static self-extracting Nix, Linux x86_64/aarch64, nix/bwrap/proot, `~/.nix-portable`; no macOS | latest **v012 2024-04-15**; pushed 2026-12-21, 1,454★, MIT — alive, no release in 2.5 y |
| **pkgx / hermit / proto** | own recipes/manifests or upstream releases; **not** nixpkgs | 9,946★ / 956★ / 1,474★ |

Homebrew on Linux is official (Tier 1 glibc ≥2.39, kernel ≥3.2; prefix
`/home/linuxbrew/.linuxbrew`; no casks) [D]. `nix run`/`nix shell` is the cross-ecosystem
analogue of `uvx`/`npx`. No tool found (8 surveyed) using nixpkgs as catalogue **and** falling
back to native manager metadata: Flox/devenv/devbox are Nix-only, mise uses per-ecosystem
backends, nix-darwin calls brew for casks (inverse). UNVERIFIED / none found.

## 5. Licences

nixpkgs repo MIT; per-package `meta.license` present **139,646 (91.4%)**: simple 113,789, list
17,685, compound AND/OR 7,115, exception 54, raw string 1,002; ≥1 `spdxId` **120,916 (79.1%)**;
none 13,133 (8.6%); 247 distinct ids (MIT 41,893, BSD-3-Clause 16,715, GPL-3.0-only 12,700) [H].
**unfree 8,920 (5.8%)** — refused unless `allowUnfree`/predicate/allowlists. Catalogue keeps
`licence[]` + operator + `unfree`: show all (owner §4.3), `unknown` when absent, unfree badge +
"install needs allowUnfree"; never drop. brew formula has licence, **cask none**; Debian main
none (dep5/Repology); Arch %L, Alpine L, Fedora rpm:license.

## 6. Mapping

Attr path ≠ name: 127,532 nested attrs; duplicate pnames (nvidia-x11 151, clang-wrapper 84, zfs
54); python313 and python314 coexist. Many-to-many: `python313Packages.pip` ↔ Debian
`python3-pip`; Debian splits runtime/`-dev`/`-doc`, Alpine `-dev`/`-static`, Arch one name.
Normalise: lowercase, namespace→ecosystem (python→PyPI, node→npm, haskell→Hackage, r→CRAN,
perl→CPAN, texlive→CTAN), then `(pname, homepage host+path)`; never merge on name alone.
**Repology** (342,072 projects / 5,253,121 packages) maps projects across repos:
`/api/v1/project/<name>` → `srcname`, `binnames`, `repo`, `version`, status (ripgrep 177 rows,
jq 252; nix rows `nix_unstable`/`nix_stable_26_11`). Partial coverage: mapped packages vs
catalogue — Homebrew 8.5k/8.8k, Debian 13 38k/68.8k, Fedora 43 24k/77.7k, Alpine edge
12k/27.6k, Arch 12k/15.8k, AUR 103k/131k, nix unstable 121k/152.8k (93k projects). Good for
nix↔brew, weaker elsewhere; fall back to name+homepage+description and overrides. API ≤1 req/s.

## 7. Counter-argument: per-host truth

apt/dpkg knows installed versions, arch, priority/pinning, holds, backports, security pocket and
exact resolution; a Nix install is invisible to dpkg and cannot report distro patch level; Nix
allows multiple versions/generations + gc. brew has casks (7,963) and analytics; nixpkgs has
neither. Alpine musl ≠ nix glibc ABI. So Nix primary for discovery/metadata/runner, native for
host overlay and gaps. Docker is unnecessary for index harvest: `Packages.xz`, APKINDEX, Arch
`.db`, Fedora repodata are static files.

## 8. Catalogue layering design

- **L0 identity**: every record has `source` + `project_id`; merge only via Repology project or
  normalised key+homepage.
- **L1 catalogue**: nix seed per pinned rev + rolling channel: `packages.json.br` (10.6 MB) →
  `catalog/nix/<rev>/catalog.jsonl.zst`: `attr, pname, version, description, homepage, licence[],
  licence_op, unfree, broken, insecure, platforms[], mainProgram, position, outputs, namespace,
  channel_rev, fetched, sha256`. Allow-set from `platforms[]`; x86_64-darwin only from 26.05 (or
  omit). Per-system meta sweep (`nix eval` tryEval, 14.5 s warm) adds resolved
  outPath/availability; keyed by rev. Native gap seeds (brew casks/formula, Debian, Arch, Alpine,
  Fedora) as now.
- **L2 host overlay** (live, not seeded): `brew list`, `apt-cache policy`, `dpkg -l`, `pacman
  -Q`, `apk info`, `dnf repoquery` → installed, pinned, distro version.
- **L3 join**: `mainProgram`/bin names/file lists → commands, filetypes, capabilities.
- **Popularity**: nixpkgs has none; borrow via project_id (brew analytics, Repology repo count,
  stars), store `{metric, value, source, date}`; precompute top-N/platform, keep full table.
- **Refresh**: nix rev change or daily (Flox cadence); native point/daily; Repology weekly;
  narinfo checked lazily per candidate (HEAD), not all 152k.

## (a) Comparison

| manager | catalogue (2026-12) | platform | metadata | licence | freshness | install |
|---|---|---|---|---|---|---|
| **nixpkgs** | 152,779 attrs / 117,241 pnames; 25,247 top-level; 10.6 MB br | x86_64/aarch64 Linux, aarch64-darwin; x86_64-darwin dropped 26.11 | desc 66%, homepage 94%, mainProgram 27k, platforms | 91% present, 79% spdxId, unfree flag | 26.11 2026-12-03; unstable 2026-12-17 | store paths from cache.nixos.org; profile/`nix run`; rootless after install |
| **brew** | 8,801 formulae + 7,963 casks; 53 MB JSON | macOS + Linux formulae; casks macOS | desc, deps, bottles, aliases; cask artifacts | formula yes; cask none | 2026-12-21 | bottles, `/opt/homebrew` or `/home/linuxbrew` |
| **Debian 13** | 68,829 binary (main, amd64), 37,652 sources; 9.7 MB xz | many arches | desc, deps, homepage, section, tags | none in Packages | point 2026-11-21 | apt/dpkg root, pinning, security pockets |
| **Arch** | 15,811 official + AUR 131,010; 9.2 MB db | x86_64 (+ports) | desc, deps, optdeps; no homepage | %LICENSE% | rolling | pacman root; AUR source-build |
| **Alpine 3.23** | 27,587; 2.9 MB | x86_64/aarch64/…; musl | T, D, p; minimal | L | rolling/point | apk root, musl ABI |
| **Fedora 43** | 77,664 rpms; 16 MB zst | x86_64/aarch64/… | summary, desc, url, provides/requires | rpm:license | frozen + nightly updates | dnf/rpm root |

## (b) Recommendation

**Nix-primary-with-native-fallback** — a hybrid, not parallel-equal catalogues, not
native-primary. Nix gives one format, one refresh path, the largest structured set (117k unique
pnames, 79% SPDX, platform/licence/position/mainProgram) and a runner; Flox proves the model.
Parallel costs 6 harvest pipelines (5 formats, Docker) for data one index mostly covers;
native-primary loses breadth and still needs casks. Risks: install footprint (root once, 256 MB+,
32 users, daemon); x86_64-darwin gone in 26.11; 14.5 s/platform sweep, 26.5 s cold search; 8.9k
unfree / 14.6k broken need flags and allowUnfree UX; store/.drv growth; mapping errors; first
use needs network. Mitigate: precomputed seed, lazy narinfo check, native overlay always shown,
never auto-install unfree/broken.

## (c) Native-only remains

**macOS**: casks (GUI apps, pkg installers, MAS via `masApps`), brew taps/installed state, App
Store, macOS defaults/launchd/kexts as *configuration* (nix-darwin optional), proprietary apps
lacking unfree nixpkgs expressions. **Linux**: kernel/DKMS/firmware, initramfs, systemd/udev/
sysctl/security modules, distro upgrades, apt/dnf/pacman pinning and installed DB, security
advisories, musl/glibc ABI, proprietary repos, Flatpak/Snap.

## (d) Seed and refresh, concretely

Seed the **full 152,779-attr** table per pinned rev (10.6 MB compressed; cheap), not a popularity
subset; compute top-N view from borrowed signals. Refresh by per-platform `nix eval` sweep on rev
change (14.5 s warm each) + daily unstable; keep native seeds for gaps/host overlay; dedupe via
Repology `project_id` (fallback name+homepage); every field carries `source`, `fetched`, `rev`,
`sha256`.

Sources (accessed 2026-12-22): channels.nixos.org packages.json.br; nix eval/search and
cache.nixos.org host probes; nixpkgs release notes (`x86_64-darwin-26.11`), NixOS 26.11
announcement 2026-12-03; Nixpkgs manual; NixOS options; nix-darwin defaults/homebrew sources and
manual; man defaults(1); Flox, Nixhub, devenv, mise notes; GitHub API; nix-portable, pkgx,
hermit, proto repos; docs.brew.sh/Homebrew-on-Linux; repology.org; prior annexes.
