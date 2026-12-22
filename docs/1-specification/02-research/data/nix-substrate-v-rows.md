Proposed V-rows for verification-log.md (renumber to the next free V after the current tail; do not renumber existing rows).

| V? | nixpkgs attr count is 152,779 with 117,241 unique pnames | true | `packages.json.br` 2026-12-17 snapshot: 152,779 attrs; 117,241 pnames; 127,094 pname+version; 25,247 top-level / 23,639 pnames; 127,532 nested | nix-universal-substrate.md §1 | pending |
| V? | nixpkgs covers four desktop systems | **partly** | `meta.platforms` counts: x86_64-linux 137,230, aarch64-linux 135,564, aarch64-darwin 124,893, x86_64-darwin 71; Nixpkgs 26.11 dropped x86_64-darwin; 26.05 last with fixes to 2026-12-31 | §1 | pending |
| V? | nixpkgs licence metadata is complete | **partly** | 139,646/152,779 (91.4%) have license; 120,916 (79.1%) have spdxId; none 13,133; unfree 8,920 | §5 | pending |
| V? | nixpkgs is substitutable like distro binaries | true for sampled top-level | 45-attr samples: x86_64-linux 43/43, aarch64-linux 40/40, aarch64-darwin 37/38 eval-ok returned cache.nixos.org narinfo 200 (2026-12-22); excludes broken/unfree | §3 | pending |
| V? | nix-darwin models all macOS defaults comprehensively | **partly** | 204 mkOption across 23 domain modules + freeform CustomUser/SystemPreferences; 1,167 option ids; writes via defaults write, not plists | §2 | pending |
| V? | nix-darwin replaces the defaults write path | **false** | defaults-write.nix emits defaults write via launchctl asuser/sudo; restarts Dock only; man defaults: running app may not see change | §2 | pending |
| V? | Nix search gives catalogue fields | **false** | Nix 2.36.1 nix search --json returns description, pname, version only; 26.5 s cold / 1.2 s warm | §3 | pending |
| V? | nixpkgs can serve as the catalogue; Flox already does it | true | Flox Base Catalog from nixpkgs fork, daily evaluation of legacyPackages, narinfo checks, allow_broken/unfree/missing_builds (docs 2026-12-22) | §4, §8 | pending |
| V? | Repology maps nixpkgs to native catalogues completely | **partly** | 342,072 projects / 5,253,121 packages; mapped packages vs catalogue: Homebrew 8.5k/8.8k, Debian 13 38k/68.8k, Fedora 43 24k/77.7k, Alpine edge 12k/27.6k, Arch 12k/15.8k, nix unstable 121k/152.8k | §6 | pending |
| V? | nix-portable is a current no-install option | **partly** | latest release v012 2024-04-15; repo pushed 2026-12-21; Linux only; no macOS | §4 | pending |
