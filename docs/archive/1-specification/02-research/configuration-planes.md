# Configuration planes — annex (review round 5)

Research 2026-12-21. Probes on macOS 27.3 (26C62, arm64), launchd 7.0.0, SIP on, fish login shell, `launchctl managername` = `Background`. Linux from manuals/docs, no host probe.

## 1. macOS layering (measured)

- `launchctl print gui/501`: `environment = { SSH_AUTH_SOCK => … }` only — no PATH, TMPDIR, LANG.
- A job prints `inherited environment` + `default environment = { PATH => /usr/bin:/bin:/usr/sbin:/sbin }` (`launchctl print gui/501/com.apple.Finder`). That implicit default is the GUI-app PATH.
- `launchctl getenv TMPDIR` → empty; `$TMPDIR` → `/var/folders/lv/…/T/` = `getconf DARWIN_USER_TEMP_DIR` = `confstr(_CS_DARWIN_USER_TEMP_DIR)` (0700, created on demand; confstr(3)). `getenv` answers only "the value launchd would set for all processes launched into the caller's context" (launchctl(1)) — the domain dict — so it and the shell answer different questions. Where a Finder-launched app's TMPDIR is injected is UNVERIFIED (GUI-launch probe not permitted).
- `launchctl setenv CODEX_PROBE 1` → rc 0, `getenv` → 1, absent from the calling shell (already running) and from `gui/501`'s dict. `setenv` hits *future* processes in the **caller's context**; an editor that is a shell child writes the Background domain, not the login `gui/<uid>` domain. So model **user-login (GUI)** and **user-shell** as separate planes, and flag setenv-from-terminal as not reaching GUIs. Non-root may modify its own domain; the value is in-memory, lost at logout → pair with a LaunchAgent to persist.
- `launchctl export` is in the man page but on 27.3 returns "Unrecognized subcommand". Do not build on it.
- LaunchAgents `EnvironmentVariables` (launchd.plist(5)): strings only, set before the job runs. `~/Library/LaunchAgents/*.plist` is user-writable; load with `launchctl bootstrap gui/$UID`, undo with `bootout` + remove key.
- `/etc/launchd.conf` absent; launchctl(1) says it is "no longer consulted … removed for security considerations" and `~/.launchd.conf` was never implemented. Never offer it.
- `/etc/paths` + `/etc/paths.d/*` (one path per line, appended) feed `path_helper(8)` ("should not be invoked directly"), called from `/etc/zprofile` and `/etc/profile`; `/etc/zprofile` also exports `LANG=C.UTF-8` if unset. Root-only.
- Shell rc (zsh: `/etc/zshenv` → `~/.zshenv` → `/etc/zprofile` → `~/.zprofile` → `~/.zshrc`; fish: `~/.config/fish/config.fish`, universal vars): user-writable, never read by GUI apps (Ask Different 454430). Login `SHELL` comes from the passwd/DS record (`dscl . -read /Users/mds UserShell` → `/opt/homebrew/bin/fish`; must be in `/etc/shells`).
- SIP: dyld(1) says DYLD_* are ignored for SIP-protected binaries. Measured: `DYLD_PRINT_ENV=1 /bin/ls` prints nothing; on a Homebrew binary prints `dyld[…]: KEY=VALUE`.

## 2. Linux layering

- `/etc/environment` (KEY=VALUE, no expansion): read by `pam_env(8)` at `pam_open_session` (login sessions incl. display managers); already-running shells keep old values. Root.
- `/etc/security/pam_env.conf` (`VAR [DEFAULT=][OVERRIDE=]`, `@{HOME}`): root. `~/.pam_environment`: `user_readenv` defaults **off**, deprecated since pam_env 1.5.0, not read on Arch → do not offer as an edit target.
- `/etc/profile`, `/etc/profile.d/*.sh`: login shells only, root. `~/.profile`, `~/.bash_profile` (first of three that exists), `~/.bashrc` (interactive non-login): user.
- `environment.d(5)`: `~/.config/environment.d/*.conf` over `/etc/environment.d`, `/run`, `/usr/local/lib`, `/usr/lib`; merged lexicographically by filename across dirs, same name in `/etc` wins; parsed by `30-systemd-environment-d-generator` into the **systemd --user manager** env; `/etc/environment` is also parsed. Reaches units started afterwards, not running shells or already-started units; `systemctl --user set-environment`/`show-environment` and `dbus-update-activation-environment` carry it into sessions.
- `/proc/<pid>/environ`: env at `execve` (later `putenv` invisible); gated by `PTRACE_MODE_READ_FSCREDS` (same uid or ptrace capability); hidepid narrows it; read-only.

PAM/systemd env, shell rc env and unit env are siblings, not one stack — the UI must show parallel scopes.

## 3. Prior art

- **git** `config --show-origin --show-scope` (measured): scope `system|global|local|worktree|command`, origin `file:<path>`. Closest existing provenance model.
- **npm** `config ls -l`: cli → `npm_config_*` → project `.npmrc` → user → global → builtin (docs v11).
- **brew config**: identity/diagnostics only. **mise**: `env --json-extended` adds `source` + `tool` per var; `--redacted` only selects variables marked for redaction, printed unmasked (documented warning); `mise doctor`.
- **direnv**: `allow` trust gate per `.envrc`; `export SHELL` prints "the diff in terms of exports"; `status` for debug; stdlib `dotenv`, `PATH_add`, `env_vars_required`, `source_env` (explicitly unchecked).
- **envchain**: secrets in Keychain / D-Bus secret service per namespace, injected only when invoked — precedent for "@secret lives in a vault, not a plane".
- **envdir**: one file per variable, first line = value, 0-byte file *removes* the variable. **env -i**: measured, nothing survives (not even TMPDIR). **sudo**: `env_reset` default → minimal env, HOME/SHELL/LOGNAME/USER from target, PATH/TERM defaults; `-E` preserves only `env_keep`-allowed vars.
- **kubectl config view** merges all `KUBECONFIG` files, `--minify` = effective context; **docker inspect** merges with no origin.
- **VS Code**: scope picker (user / workspace / workspace folder / language), "modified" indicator, precedence user < workspace < folder; language-specific *user* settings outrank non-language *workspace* ones.
- **RapidEE** (Windows): editable user-vs-system tree, validation, `.reg` backup, CLI `-S/-M/-U`.

Copy: git's scope+origin pair; VS Code's scope picker + modified badge; kubectl `--minify`; direnv's trust gate; envchain's vault indirection. No prior art found for an explicit three-way default/user/override diff (UNVERIFIED absence).

## 4. Per-binary env discovery

| Level | Method | Cost / limit |
|---|---|---|
| L0 documented | man `ENVIRONMENT` (man-pages(7) convention); `gtroff extract 'section[name="ENVIRONMENT"] definition'`; `man -K` | prose, may be stale; explainshell parses options only; tldr/cheat/shellman hand-authored |
| L1 verified (macOS) | `DYLD_PRINT_ENV=1 <bin>` → `key=value` per line (dyld(1); 10.4+ per a community list; works 27.3) | one exec; silently absent for platform/SIP binaries |
| L1 verified (Linux) | spawn own child, read `/proc/<pid>/environ` | own children only |
| L2 observed | macOS `ps -Eww -p` / `KERN_PROCARGS2`; Linux `/proc/<pid>/environ` | macOS 27.3: 104 entries for a same-uid non-Apple python child; **0 for a same-uid `/bin/sleep`** (platform binary); root hidden. Pre-27 same-UID reads were broad (amorey probe: "before macOS 27") — version-dependent |
| L3 static | `strings`, dotenv/env-var lists | noisy, no semantics |
| tracing | lldb getenv breakpoint; `dtruss`/dtrace | probe: requires additional privileges, SIP on → not shippable |

Ship four labels: documented / verified on this host / observed in a running process / inferred. Never collapse them.

## 5. Safety

- Secrets in env are readable by same-user processes: Linux via ptrace check; macOS same-uid non-platform binaries readable (measured), platform binaries withheld (measured), pre-27 broad (GHSA-wp8v-f9rw-qjxc, 2026-10-09; sandbox-runtime#160). Treat env as visible to everything the user runs. No masking-by-obscurity — masking is a UI affordance only.
- Mask by default on name match (`*TOKEN*`, `*KEY*`, `*SECRET*`, `*PASSWORD*`) and on `@secret`: value resolved from Keychain/secret-service at spawn, never written to a plane file, listed with value withheld; copying it into an rc file is consent-gated.
- `security find-generic-password -s <svc> -w` (macOS); `secret-tool lookup|store` / libsecret (Linux). Recommendation: vault + spawn-time injection; env is the last mile, never the store.
- Undo: file planes keep prior bytes + mtime, atomic write; API planes record domain and prior value, `unsetenv` if previously absent else `setenv` old value; LaunchAgent `bootout` + restore. Domain must be part of the undo record.

## 6. Plane table

| Plane | macOS | Linux | Read w/o root | Write w/o root | Undo |
|---|---|---|---|---|---|
| system | `/etc/paths(.d)`, `/etc/zprofile` | `/etc/environment`, `/etc/profile(.d)`, `/etc/environment.d` | yes | no (file plan) | restore file |
| user-login (GUI) | `gui/<uid>` setenv, LaunchAgent plist | `environment.d`, pam_env | yes | yes (domain API / plist) | unsetenv / bootout |
| user-shell | `~/.zshenv`, `.zprofile`, `.zshrc`, `config.fish` | `~/.profile`, `~/.bashrc`, `~/.config/environment.d` | yes | yes (file) | restore file |
| program | codex config; session `export` | same | yes | yes | snapshot |
| daemon | codexd's launchd job env | unit `Environment=` / `EnvironmentFile` | own uid | own unit file only | restore unit |
| agent | per-agent profile in engine | same | — | engine store | engine undo |
| shell | current process env | same | own process | yes | process-local |
| bin | documented per-binary default | same | n/a | n/a | n/a |

**Precedence (child process)**: exec env wins; inside it: launchd/PAM/systemd session env < login-shell rc < per-shell `export` < per-command `env VAR=` < program default < binary fallback. Domain dict and shell env are incomparable — show both.

## 7. Provenance model

`Var{name, value, state, source}`, `state ∈ inherited | added | amended | superseded | unset`, `source = {plane, kind: file|api|plist|default, uri, line?, scope, resolver}`.
- inherited — same value also in the parent plane.
- added — first definition along the chain.
- amended — set here, also set lower with a different value.
- superseded — set here, but a higher plane or later line yields the effective value.
- unset — explicit removal (`unsetenv`, empty envdir file, `VAR=`, `!VAR`).

## 8. Edit safety

| Edit | Route | Consent |
|---|---|---|
| `~/.config/*`, shell rc, codex config | file plan + snapshot | none, diff shown |
| `/etc/paths.d`, `/etc/environment`, `/etc/profile.d` | file plan, sudo left to user | consent, never auto-run |
| `launchctl setenv`/`unsetenv` | API call | consent if GUI domain |
| LaunchAgent plist | file + bootstrap/bootout | consent (persistent, runs code) |
| `@secret` into a plane file | refuse | explicit, warned |
| running child's env | not editable | — |

Sources (accessed 2026-12-21): launchctl(1), launchd.plist(5), path_helper(8), confstr(3), dyld(1), environ(7) local man; man7.org pam_env.8, proc_pid_environ.5, environment.d.5; freedesktop systemd environment.d, systemd-environment-d-generator; ArchWiki Environment variables & systemd/User; dbus-update-activation-environment(1); git-scm.com/docs/git-config; docs.npmjs.com/cli/v11/using-npm/config; mise.jdx.dev/cli/env.html; direnv.net/man (direnv.1, direnv-stdlib.1); cr.yp.to/daemontools/envdir.html; github.com/sorah/envchain; rapidee.com/en; code.visualstudio.com/docs/configure/settings; kubernetes.io "Configure Access to Multiple Clusters"; apple.stackexchange.com/q/454430, /q/389023; stackoverflow.com/q/25385934; github.com/amorey/seatbelt-procargs-probe; github.com/anthropics/sandbox-runtime/issues/160; GHSA-wp8v-f9rw-qjxc; github.com/idank/explainshell; arran4.github.io/golang-gtroff; github.com/armcknight/Awesome-Xcode-Debugging (10.4+ dates, unverified).

Proposed V rows: (a) launchctl getenv ≠ shell TMPDIR, (b) setenv confined to caller domain, (c) launchctl export absent on 27.3, (d) /etc/launchd.conf removed, (e) DYLD_PRINT_ENV works Homebrew, not platform binaries, (f) ps eww: platform-binary env hidden, non-Apple same-uid shown, (g) pam_env user_readenv off, (h) environment.d reaches systemd --user only.
