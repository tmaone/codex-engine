# Package catalogues and popularity signals — round 10 research

Probed 2026-12-21 (macOS 27.3, brew 7.0.21, nix 2.36.1); sizes = Content-Length.
Raw: `data/package-catalogue-probes.json`. UNVERIFIED = unmeasured.

## a. Catalogues, endpoints, formats, signals

### Native managers

| catalogue | endpoint | format · size · count | fields | popularity | licence | refresh |
|---|---|---|---|---|---|---|
| Homebrew | `formula.json`; `/api/cask.json`; `brew info --json=v2` (local) | JSON 32.9 MB · 8,801; 20.0 MB · 7,963 | formulae: name, desc, homepage, license, versions, dependencies, build_dependencies, bottle, keg_only, aliases, deprecated, disabled, installed. casks: token, name, desc, homepage, version, depends_on, artifacts, deprecated, disabled; no license key | analytics | per-formula; brew BSD-2; cask absent | commit |
| Homebrew analytics | `/api/analytics/install/{30d,90d,365d}`, `install-on-request/*` | JSON 1.73 MB · 23,166 items, 28.1 M events (30d); 90d 2.66 MB; 365d 4.67 MB | category, start/end_date, total_count, items[formula,count,percent] | — | public | daily |
| nixpkgs | `channels.nixos.org/nixpkgs-unstable/packages.json.br` | brotli 10.6 MB (422.8 raw) · 152,779 attrs | name, pname, version, meta{description, homepage, license{spdxId,operator}, mainProgram, platforms, position, outputsToInstall, broken, unfree}; 27,345 mainProgram; position `pkgs/by-name/ri/ripgrep/package.nix:68`; `nix eval …meta` = same, `nix search --json` = description/pname/version only | none | MIT | per channel, 2026-12-17 |
| search.nixos.org | POST `/backend/latest-53-nixos-unstable/_search` | ES · 152,774 docs | package_attr_name, _pname, _pversion, _description, _license, _mainProgram, _position, _platforms, _programs, _app_categories, _dep_count, _hydra; Basic auth in JS | none | — | per channel |
| nix-index | local SQLite; prebuilt `nix-index-database` 2026-11-29 | 113 MB, `-small` 1.85 MB | file paths → store → attr | none | MIT (UNVERIFIED) | weekly; ~5 min build |
| Debian binary | `…/dists/trixie/main/binary-amd64/Packages.xz` | xz 9.68 MB · 68,829; Sources.xz 10.54 MB · 37,652; Contents-amd64.gz 12.70 MB | Package, Version, Depends, Recommends, Description, Homepage, Tag, Section, Priority, Size, SHA256; no licence; Sources: Maintainer, Build-Depends; Contents `path<TAB>pkg` | popcon | undeclared (UNVERIFIED) | point release 2026-11-21 / testing daily |
| Debian popcon | `popcon.debian.org/by_inst.gz` (+by_vote/old/recent, source/, all-popcon-results) | gz 3.48 MB · 230,996 rows | rank, name, inst, vote, old, recent, no-files; 297,882 submissions | inst/vote | public | weekly reports, daily publish |
| Fedora 43 | `…/releases/43/Everything/x86_64/os/repodata/repomd.xml` → primary.xml.zst | zst 16.0 MB · 77,664; filelists 48.9; primary_db 41.5; comps 284 KB · 158 groups | name, version, summary, description, url, size, rpm:license, provides, requires, recommends; comps ids | none | rpm:license | frozen / updates nightly |
| Fedora lookup | `mdapi.fedoraproject.org/{f44,f45,rawhide}/pkg/{name}`; `packages.fedoraproject.org` (static, 75,495 at 2026-12-19; `/api/v1` 404) | JSON | version, summary, description, requires[], provides[], recommends[], files[]; f43 absent from mdapi branches | none | — | request-time |
| Arch | `geo.mirror.pkgbuild.com/{core,extra,multilib}/os/x86_64/*.db` | tar.gz of desc · 131 KB·300, 9.16 MB·15,327, 94 KB·184 = 15,811 | %NAME%, %VERSION%, %DESC%, %ISIZE%, %URL%, %LICENSE%, %DEPENDS%, %OPTDEPENDS%, %MAKEDEPENDS%; as `pacman -Si`; no homepage | pkgstats | %LICENSE% | rolling |
| AUR | `aur.archlinux.org/rpc/v5/info?arg[]=yay` | JSON 99 B | NumVotes 2,651, Popularity 9.01668, Depends, MakeDepends, OptDepends, License[], Keywords[], Version, OutOfDate | votes, weighted popularity | per-package | live |
| pkgstats | `pkgstats.archlinux.de/api/packages/{name}`, `/series` | JSON | samples 33,571, count 26,787, popularity 79.79, month 202611; = count ÷ monthly report total | opt-in telemetry | — | monthly, after close |
| Alpine | `…/alpine/v3.23/{main,community}/x86_64/APKINDEX.tar.gz` | tar.gz · 524 KB·5,869, 2.38 MB·21,718 = 27,587 | P, V, A, S, I, T, U, L, o, m, D, p, i, k | none | per-package L | rolling |
| openSUSE | portal HTML; JSON 403; OBS search 401 | — | no unauth JSON (UNVERIFIED); Tumbleweed `repodata`: primary 17.5 MB · 52,968 rpms, filelists 41.5, appdata 9.6 | none | per-package | rolling |
| Gentoo | `packages.gentoo.org/packages/{cat}/{pkg}.json`; `/api/graphql/` | JSON · 19,461 packages | atom, description, versions[], maintainers[], use; GraphQL adds deps, QA, bugs | none | GPL-2 (UNVERIFIED) | every 5 min |

### Ecosystem registries and aggregators

| catalogue | endpoint | format · size | fields | popularity | licence | refresh |
|---|---|---|---|---|---|---|
| Repology | `repology.org/api/v1/project/ripgrep` | JSON 53 KB · 177 rows | repo, subrepo, srcname, binnames, version, status, maintainers, categories | cross-repo versions | UNVERIFIED; ≤1 req/s | continuous |
| deps.dev | `api.deps.dev/v3/systems/NPM/packages/react`, `/versions/{v}` | JSON 575 KB · 3,051 versions | versionKey, publishedAt, licenses[], advisoryKeys[], links[], registries[] | none | Apache-2.0 (UNVERIFIED) | continuous |
| ecosyste.ms | `packages.ecosyste.ms/api/v1/packages/lookup` | JSON 194 KB · 19.8 M pkgs / 58 registries | downloads, licenses, repository_url, dependents, rankings, stargazers_count, latest_release_* | downloads, dependents | CC-BY-SA-4.0 | continuous; 5,000 req/h |
| Scorecard / GitHub | `api.securityscorecards.dev/projects/github.com/{o}/{r}`; `api.github.com/repos/{o}/{r}` | JSON 11.7 KB; 5.4 KB | score 5.4, checks[]; stargazers_count (gentoo/gentoo 2,512), pushed_at, license | maintenance; stars (repo-level) | Apache-2.0; repo field | weekly; live, 60 req/h |
| npm | `api.npmjs.org/downloads/point/last-month/{pkg}`; registry `/v1/search` | JSON | downloads 159,361 (2026-11-21→12-20); search adds dependents, score, flags | downloads/month | package field | daily |
| PyPI | `pypi.org/pypi/uv/json` (5.27 MB); `pypistats.org/api/packages/uv/recent` | JSON | summary, license_expression `MIT OR Apache-2.0`, project_urls, requires_dist, classifiers | pypistats; 429 on first hit; 180-day retention | metadata field | per upload / daily |
| crates.io | `crates.io/api/v1/crates/ripgrep` | JSON 94 KB | downloads 1,731,201, recent_downloads 155,672 (90 d), keywords, categories, versions[].license | total + 90 d | versions[] | live |
| Flathub | `flathub.org/api/v2/appstream/{id}` | JSON 6.6 KB | project_license, categories, keywords, provides, bundle, releases, is_eol | none | per-app | live |

## b. Normalised record

```
pkg.<manager>.catalog.<name> = {
  name, manager, repo, version,
  summary, description, homepage,
  licence: [spdx…], deps: [name…], mainProgram,
  files: [path…] | null,
  popularity: {metric, value, window, source, date} | null,
  deprecated: bool, categories: [..], tags: [..]
}
```

`repo` = repo id (`homebrew/core`, `debian:trixie/main`, …).

| manager | summary / description | licence | deps | mainProgram | files | popularity | categories |
|---|---|---|---|---|---|---|---|
| brew | desc / caveats | split license AND/OR | deps + build_dependencies | executables[0] | executables | analytics on-request | tap |
| cask | desc / — | absent → unknown | depends_on | artifacts | artifacts | analytics cask | app name |
| nix | meta.description / longDescription | license.licenses[].spdxId + operator | dep_count; drv deps | meta.mainProgram | nix-index, _programs | none | _app_categories |
| deb | Description line1 / rest | absent → dep5 or Repology | Depends, Pre-Depends; Recommends weak | from Contents | Contents | popcon inst, vote | Tag debtags, Section |
| fedora | summary / description | rpm:license | requires, recommends | filelists /bin | filelists 48.9 MB | none | comps ids |
| arch | %DESC% / — | %LICENSE% | %DEPENDS%, %OPTDEPENDS% | name | files db | pkgstats % | repo |
| aur | Description / — | License[] | Depends, MakeDepends | name | — | NumVotes, Popularity | Keywords[] |
| alpine | T / — | L | D, p provides | name | — | none | repo |
| suse | summary / description | rpm licence | requires | filelists | appdata | none | appdata |
| gentoo | description / — | metadata.xml | GraphQL | name | — | none | herd |
| npm/PyPI/crates | summary/description | license_expression / versions[].license | requires_dist / deps.dev | bin_names | crates files | downloads total/90 d | keywords, classifiers |
| flathub | summary / description | project_license | provides, bundle | launchable | bundle | none | categories, keywords |

Deprecated: brew/cask flags, nix broken/unfree, flathub is_eol, AUR OutOfDate, registry
yanked/isDeprecated.

## c. Offline seed per release vs live fetch

Seed, per release or pinned channel commit: fetch once to
`catalog/<manager>/<repo>/<release>/`; keep the compressed original plus derived
`catalog.jsonl.zst` and `sha256`. Footprints: Debian ≈36 MB; Fedora 16 (+comps 0.3,
filelists 49); Arch 9.4; Alpine 2.9; openSUSE 17.5 (+appdata 9.6); Homebrew 53; Nix 10.6
(422 raw). Gentoo git (~2.8 GB) is not a seed: dump p.g.o JSON per atom or use GraphQL.
AUR bulk = aurweb dump (UNVERIFIED). Each set stores `corpus:fetched`, `corpus:release`, `corpus:sha256`;
searches never spawn the manager; a missing seed yields no record.

Live fetch on explicit refresh or cache miss: one request per package where a point
lookup exists (brew, mdapi, p.g.o, AUR, pkgstats, Repology, deps.dev, npm, crates,
Flathub); Debian/Fedora/Arch/Alpine/openSUSE need whole-index refresh. ETag, 24 h TTL,
keep-last-good. Seeds: stable at point releases; testing/rolling (Arch, Tumbleweed,
Alpine edge, rawhide) at most daily, opt-in. Sidecars keep their cadence (brew, popcon
daily; pkgstats after month close; Scorecard weekly; npm daily); the ranker drops
signals older than two windows.

## d. Ranking candidates

`score = 0.45·fit + 0.20·pop + 0.15·maint + 0.10·lic + 0.10·size`, each 0..1,
re-ranked per intent; dedupe on `(name, homepage)`.

- fit: semantic + lexical over summary/description/keywords/mainProgram/categories/tags;
  exact name/mainProgram = 1.0; description-only overlap discounted.
- pop: within-manager percentile, `log1p(v)/log1p(p99)`, × `min(1, sample/1000)`;
  missing = 0.5 neutral.
- maint: release ≤90 d = 1, ≤1 y = 0.6, else 0.2; deprecated/disabled/is_eol/OutOfDate/
  broken pins low; Scorecard, pushed_at when present.
- lic: SPDX parse; permissive 1.0, weak copyleft 0.85, strong copyleft/library 0.7,
  unknown 0.5. Never excludes (§4.3); shown beside the candidate.
- size: `1 − min(1, log1p(installed bytes)/log1p(2 GB))`; missing = neutral.

Caveats: brew analytics counts operations (upgrades + reinstalls), not users; `install`
includes dependency pulls → prefer `install-on-request`; opt-out share unknown (notice
once, first run). Popcon is opt-in weekly reporting from a subset, daily aggregate;
"vote" = used within 30 days, "old" = installed/unused; no regression field — diff
daily snapshots, treat small-count swings as noise and suite migration (trixie→forky)
as false regression. pkgstats is opt-in weekly, buckets close late, popularity = % of
reports, Nov 2026 samples 33,571. Nix has no telemetry: popularity null or borrowed
(Repology, GitHub). npm/PyPI/crates counts include CI/mirrors; PyPI is per-file. Stars,
Scorecard, deps.dev, ecosyste.ms are repo/ecosystem-level and map by repository URL;
`recent_downloads` is 90 d, not a trend. Compare scores within a manager first.

## Sources (accessed 2026-12-21)

formulae.brew.sh API, docs.brew.sh/Analytics, `brew info --json=v2`; channels.nixos.org
→ releases.nixos.org packages.json.br; `nix eval`/`nix search`; search.nixos.org JS
and `_search`; nix-index-database; deb.debian.org trixie Packages/Sources/Contents;
popcon.debian.org by_inst.gz, FAQ; F43 repomd; mdapi branches;
packages.fedoraproject.org; geo.mirror.pkgbuild.com; aur rpc v5; pkgstats API,
/methodology; Alpine v3.23 APKINDEX; software.opensuse.org, Tumbleweed repomd;
packages.gentoo.org JSON, Gentoo dev-list GraphQL announcement 2020-06-29;
repology.org/api; api.deps.dev; packages.ecosyste.ms; api.securityscorecards.dev;
api.npmjs.org, registry.npmjs.org; pypi.org/pypi/uv/json, pypistats.org/api docs;
crates.io; flathub.org/api/v2.
