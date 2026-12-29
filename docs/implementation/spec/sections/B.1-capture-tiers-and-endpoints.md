### Capture, tiers and endpoints

| ID | The specification commits to | Status |
|---|---|---|
| R1 [P0] | Seven domains mount as roots: `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `fn` (plus `jobs`, R23). Each has a resolver; a domain with no provider on this machine exists and reports `@status = "absent"` rather than failing | binding T2/T3/T6 |
| R13 [P0] | Every node carries `@tier` ∈ {0,1,2}. T1 content is *additive*: a Homebrew binary appears as `bin.pkg.brew.<name>` and as a `$PATH` entry, both present, distinguished by tier and `@manager` | binding T5 |
| R14 [P0] | At daemon start only skeletons are built: directory listings of the mount roots, `$PATH` entries, `/etc/shells`, `$SHELL`, process env. No file content is parsed, no package manager is spawned | binding T5 + NFR1 |
| R15 [P0] | Installed shells are enumerated from `/etc/shells` and `$PATH`; the active login shell is resolved from `$SHELL`, then `dscl . -read /Users/$USER UserShell` on macOS, then `getent passwd $USER` on Linux (V37). `pkg.managers` lists the managers whose metadata is readable; `pkg.default` is the first of {nix, brew, apt} present | binding T5 |
| R16 [P0] | A plist, a JSON/TOML/YAML/INI/ENV file, a binary, and a shell are all capturable; shells are *embeddable* in the sense that their adapter exposes their functions, variables and rc order as nodes | binding T5 |
| R22 [P1] | Nix is a first-class manager, not a fallback: `pkg.nix` exposes profile elements (`nix profile list --json`, both profile paths of V31), the store root, and the ephemeral-run capability (R29) | binding T6 |
