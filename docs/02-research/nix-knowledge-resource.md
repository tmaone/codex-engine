# Nix as a declarative knowledge resource

Round-10 research (2026-12-21). Host: macOS 27.3, aarch64-darwin, Nix 2.36.1, nixpkgs
`1e69be93f906` (27.05pre1144026, 2026-12-17). `[H]` measured here 2026-12-21; `[D]` upstream docs;
UNVERIFIED = not checked. Store baseline before probing: **2,228 paths / 256 MB** (17:47); after
cold nixpkgs fetches and probe builds 1.3 GB / 3,471 paths.

## 1. Derivation contents

`.drv` is a one-line ATerm. `nix derivation show <drv>|<flake#attr>` (schema "version": 4) gives JSON
keys `args, builder, env, inputs{drvs,srcs}, name, outputs, structuredAttrs, system` [H].

- `hello-2.12.3.drv`: `name "hello-2.12.3"`, `builder …-bash-5.3p20/bin/bash`, `args [-e, …-source-
  stdenv.sh, …-default-builder.sh]`; `env` holds **only** `{out}`, metadata sits in
  `structuredAttrs` (45 keys): `pname hello`, `version 2.12.3`, `outputs ["out"]`,
  `configureFlags []`, `buildInputs []`, `nativeBuildInputs [version-check-hook]`, `doCheck true`,
  `NIX_MAIN_PROGRAM hello`, `src …hello-2.12.3.tar.gz`, `stdenv`; `inputs.drvs` 4, `srcs` 2 [H].
- `libsbuf-14.1.0.drv`: outputs `out/dev/man`; adds `mesonFlags`, `patches`, `postPatch`,
  `unpackPhase`, `deps*`, `outputChecks`; `inputs.drvs` 8 [H].
- So an extractor reads **both** `env` and `structuredAttrs` (stdenv now emits pname/inputs there);
  phase text appears only when overridden (hello has no `installPhase`, libsbuf has `unpackPhase`)
  [H]. Runtime deps are not in the `.drv`: read `references`/`closureSize` via
  `nix path-info --json -S` (hello `.drv` 3,357,552 B; `--json` now warns to pass `--json-format`),
  then `nix why-depends` (0.11 s).

## 2. nixpkgs metadata

`nix eval --json nixpkgs#hello.meta` (0.36 s warm) → `description`, `longDescription`, `homepage`,
`license{spdxId, fullName, shortName, free, redistributable, url}`, `mainProgram`, `platforms`
(~60), `maintainers[{name,email,github,githubId,matrix,keys}]`, `position
"pkgs/by-name/he/hello/package.nix:58"`, `outputsToInstall`, `name`, `changelog`,
`broken/unfree/insecure/available`, `problems` [H].

| quantity | measured [H] |
|---|---|
| nixpkgs source | 342 MB, 45,956 `.nix`, 766 `by-name` shards, `all-packages.nix` 9,828 lines |
| `legacyPackages.aarch64-darwin` attrs | 29,045 (0.48 s) |
| JSON-serialisable derivations / with description / with mainProgram | 25,653 / 25,346 / 16,911 |
| meta extract, one platform | 26,467 records, 9.7 MB, **14.5 s** |
| force description over all attrs | 17.3 s |
| channel tarball `nixexprs.tar.xz` | 43,544,436 B → `27.05pre1143916.23bf3288d87f` |
| GitHub repo (with history) | 3,717,178 KB |
| `nix search nixpkgs hello --json` | 29 hits; 26.5 s cold, 1.2 s warm; cache 40 MB |

`nix search … --json` → `{"legacyPackages.<sys>.<attr>": {description, pname, version}}`, nothing
else [H]. nixpkgs flake outputs: `legacyPackages, lib, checks, devShells, formatter, htmlDocs,
nixosModules` — no `packages` [H]; other flakes expose `packages.<system>`.

search.nixos.org backend [H]: OpenSearch at `/backend`, credentials in the public frontend bundle
(`static/js/index.2330c741.js`), alias `latest-53-nixos-unstable`. nixos-unstable docs: `package`
152,774, `option` 26,267, `home-manager-option` 5,630, `darwin-option` 1,165; 186,283 total;
153,854 distinct `package_attr_name`. Round-trip 0.22–0.25 s for 10 hits (22 KB). Fields include
`package_attr_name`, `package_pname`, `package_pversion`, `package_platforms`, `type`.

## 3. Options as knowledge

Options docs (all three kinds share the schema) [H]: `option_name`, `option_type` (`string`,
`boolean`, `null or boolean`, `attribute set of (submodule)`), `option_default`,
`option_example`, `option_description` (rendered HTML), `option_source` (module file).
`options.json` adds `declarations[{path,url}]`, `readOnly`, `relatedPackages`.

- `services.gitDaemon.user` → `nixos/modules/services/networking/git-daemon.nix`, default `"git"`;
  `system.defaults.dock.autohide` → `modules/system/defaults/dock.nix`, default `null`;
  `accounts.calendar.accounts.<name>.khal.addresses` → `modules/accounts/calendar.nix` (HM) [H].
  home-manager has 56 `programs.git.*` docs, but `programs.git.userName` is not a name in this
  revision [H].
- Managed files/env vars are **not** an option field; they live in the module body. NixOS modules
  hold 451 `environment.etc."…"` literals across 414 files; 1,459 files mention `systemd.services`
  [H]. A `config-path → option` index needs a regex/AST pass over each `option_source` file
  (`environment.etc`, `home.file`, `xdg.configFile`, `serviceConfig.Environment`,
  `environment.variables`). That `programs.git` writes `~/.config/git/config` via
  `xdg.configFile."git/config"` is UNVERIFIED (HM source not read).
- NixOS manual page is 28,058,369 B HTML; `…/manual/nixos/{unstable,stable}/options.json` → 404.
  `options.json` is an `nixosOptionsDoc` build output; canonical URL UNVERIFIED — the search backend
  is the reliable read.

## 4. File-path lookup

`nix-index`, `nix-locate`, `comma`, `nix-tree` are **not installed** [H]. `nix-index 0.1.12` builds
from cache in 3 s; README says generation "takes around 5 minutes" [D]; it indexes store paths read
on stdin. Host probe: the 56-path default-profile closure **did not finish in 300 s** (killed, DB
12 B) — cache.nixos.org fetch dominates, default zstd level 22 [H]. Prebuilt DBs
(`nix-community/nix-index-database`, tag `2026-11-29-110327`): aarch64-darwin 70.3 MB,
aarch64-linux 105.1 MB, x86_64-linux 113.4 MB; `-stable` 58.5/89.5/96.7 MB; `-small` 1.2–1.8 MB
[H]. `nix store diff-closures <a> <b>` compares profiles; `nix path-info --json -S` gives closures
[H].

## 5. Installing non-invasively

Host state [H]: `/nix` = APFS volume "nix" (case-insensitive) mounted via `/etc/synthetic.conf`;
LaunchDaemons `org.nixos.nix-daemon`, `org.nixos.darwin-store`,
`systems.determinate.nix-installer.nix-hook`; `/etc/nix/nix.conf` (`extra-experimental-features =
nix-command flakes`, `extra-nix-path = nixpkgs=flake:nixpkgs`, `max-jobs = auto`); `/etc/zshrc` and
`/etc/bashrc` each add a 2-line guarded source of `…/nix-daemon.sh`; 32 `_nixbld` users, group
`nixbld`; profiles `/nix/var/nix/profiles/default`, `~/.nix-profile`; receipt `/nix/receipt.json`
(planner macos, 9 actions), `/nix/nix-installer` 24,366,704 B (`2.36.1 (Nix 2.36.1)`). Flakes are
default from the installer, not the binary [H].

Determinate installer v3.25.0 [D, README 2026-12-21 + `--help` H]: `install` with planner
subcommands; `--no-confirm`, `--no-modify-profile`, `--init none|launchd` (`--init none` → root-only;
default launchd), `--no-start-daemon`, `--extra-conf`, `--force`, `--encrypt`, `--case-sensitive`,
`--volume-label`, `--root-disk`, `--no-time-machine-exclusions`, `--prefer-upstream-nix`
("isn't a supported configuration"), `--diagnostic-endpoint` (install telemetry on by default).
`plan` emits an editable JSON plan, `--explain` describes changes, `uninstall [/nix/receipt.json]`
reverses a receipted install. Official installer: `bash <(curl -L https://nixos.org/nix/install)
--daemon|--no-daemon`; macOS defaults to multi-user; uninstall is manual (`rm -rf /nix /etc/nix`,
daemon plist, build users, rc lines) — no receipt [D, nix.dev 2.36].

Footprint: base ≈ 256 MB; **+342 MB** on the first nixpkgs source; **+331 MB again** for a different
nixpkgs pin (`nix flake show home-manager`, >150 s) [H]. Index DB 70–113 MB, eval cache 40 MB.

Counter-offer: detect (`nix --version`, `/nix`, `~/.nix-profile`, `launchctl print system | grep
nix`); show `--explain`/plan; state what will be created (APFS volume, synthetic.conf, 2
LaunchDaemons, `/etc/nix`, 2 rc lines, 32 users, ~256 MB, sudo); take one explicit consent; default to
receipted Determinate install, `--no-modify-profile` if PATH must stay untouched; save the receipt
path and copies of `/etc/zshrc`, `/etc/bashrc`, `/etc/synthetic.conf`. Rollback = `uninstall` from
receipt; never install the official script silently (manual rollback only).

## 6. Prior art

- **nixos-search**: Rust `flake-info` (`--kind packages|options|apps|all`, `--json`, `--push`) plus
  `flake-info/assets/commands/flake_info.nix`, which walks a flake with `lib.tryEval` per attribute
  (reference system x86_64-linux) and extracts `name, version, outputs, default_output,
  description, longDescription, license`; `flakes/manual.toml` lists hundreds of third-party
  flakes; alias `latest-<schema>-<channel>` [H, repo files 2026-12-21].
- **mynixos.com**: package pages embed `__NEXT_DATA__` JSON with licence, `position{path,url}`,
  `related_options` (hello → `environment.systemPackages`), option `declarations` — a package↔option
  graph [H].
- **noogle.dev**: `nixpkgs.lib` function search (`nix-community/noogle`, push 2026-12-21), static
  wasm/pagefind pages [D]; no JSON API found (`/api/…` 404) — UNVERIFIED.
- **Devbox/Nixhub**: `search.devbox.sh/v2/search?q=ripgrep` → 0.24 s, 998 B, `{total_results 9,
  results[{name,summary,last_updated}]}` [H].
- home-manager-options.extranix.com and the HM/darwin indexes repeat the option pattern. Flox,
  devenv, Hydra counts: UNVERIFIED.

## (a) Extractable facts

| Source | Field | Example | Use |
|---|---|---|---|
| `.drv` structuredAttrs | `pname`, `version`, `outputs` | `hello`, `2.12.3`, `["out"]`; libsbuf `out/dev/man` | identity, output kinds |
| `.drv` | `buildInputs`, `nativeBuildInputs`, `propagated*`, `deps*` | hello → `version-check-hook` | build edges |
| `.drv` | `inputs.drvs/srcs`, `patches` | hello 4 drvs, 2 srcs | provenance |
| `.drv` | `builder`, `args` | bash + stdenv.sh | build-system class |
| `.drv` | phase text (`unpackPhase`, `postPatch`) | libsbuf | NL grounding |
| store | `references`, `closureSize` | 3,357,552 B | runtime edges |
| `meta` | `description`, `longDescription` | "…familiar, friendly greeting" | semantic index |
| `meta` | `license.spdxId` | `GPL-3.0-or-later` | licence column |
| `meta` | `mainProgram`, `outputsToInstall` | `hello`, `["out"]` | command→package |
| `meta` | `platforms`, `broken/unfree/insecure` | 60 platforms | eligibility |
| `meta` | `position` | `…/hello/package.nix:58` | citation |
| options | `option_name`, `option_type`, `default`, `example` | `system.defaults.dock.autohide` | config semantics |
| options | `option_source` | `modules/system/defaults/dock.nix` | module→file |
| module body | `environment.etc`, `xdg.configFile`, `home.file`, `Environment=` | 451 literals/414 files | path, env-var edges |
| nix-index | path → attr | `/nix/store/…-bin/rg` | file→package |

## (b) Extraction pipeline

- Tier 0 (ms, local): profile, `nix path-info --json -S` on installed paths, `why-depends`,
  `diff-closures`.
- Tier 1 (0.3–1.3 s): `nix eval --json nixpkgs#<attr>.meta`, `nix derivation show nixpkgs#<attr>` —
  on-demand enrichment.
- Tier 2 (15–30 s/platform, warm): the `tryEval`+`toJSON` sweep, 9.7 MB JSON; run per platform.
- Tier 3 (0.25 s/query remote): search.nixos.org for keyword over 153k packages + 33k options; a
  prebuilt nix-index DB (70–113 MB) for file→package.
- Cache keyed by channel rev + platform: meta JSON, option table, index DB; reuse
  `~/.cache/nix/eval-cache-v6`. Refresh on rev change or ~30 days. Remote reads are timestamped
  fetches (D9), not shipped data.

## (c) Install proposal

1. Detect; if present, read-only use.
2. If absent: show plan/`--explain`, require explicit consent (no `--no-confirm`), disclose sudo,
   APFS volume, `/etc/synthetic.conf`, 2 LaunchDaemons, `/etc/nix`, 2 rc lines, 32 users, 256 MB,
   +342 MB per nixpkgs tree.
3. Install receipted (Determinate, launchd, `--no-modify-profile` optional); `--init none` only for
   root-only use.
4. Verify (`nix eval nixpkgs#hello.name`), store receipt path + profile snippets.
5. Rollback: `uninstall` from receipt; official-script installs have no receipt → manual only.

## (d) Risks and limits

- Eval cost: 15 s/platform warm, 26 s cold search, >150 s for a foreign flake pin.
- Store growth: 256 MB → 1.3 GB after a few fetches; GC geometry (`nix store gc`).
- Daemon/system: root nix-daemon, 32 users, three LaunchDaemons, `/etc` edits; macOS upgrades break
  `nixbld` (NixOS/nix#10892).
- macOS: case-insensitive APFS volume, synthetic.conf, Time Machine exclusions.
- Coverage: `nix search` has no licence/homepage; file/env mapping needs module parsing; no verified
  canonical options.json; remote index is third-party; local nix-index build is slow (probe >300 s).
