# 25 — Configuration-State Protocol (draft v0.1)

Status: **draft v0.1 (round 22)**, owner-reviewed in chat, not yet folded into the spec; amended
2-R85 (§8 "configured" = a deviation record, CR-001).
Companion to protocol `23` (ProgramCard, §2.14/§2.15: `env_vars[]`, `config_files[]`) and
protocol `24` (program graph: `config`, `envvar`, `reads_config`, `reads_env`).
Basis: owner briefs of 2026-12-25 (configuration state; system configuration landscape) and
`2-R41` (operational surface: 634 cards with env vars, 601 with config paths; 20 documented-none
programs; `path_helper` documents no `/etc/paths.d`).

---

## 1. Scope and the one correction

A configuration value is never stored as "the value". Three planes are kept apart because they
answer different questions and change at different rates:

| Plane | Object | Lives in | Answers |
|---|---|---|---|
| **Declared** | the knob: env var name, config file, key inside it, documented default, precedence, when read | the card (23 §2.14–2.15) | what can be configured, where, how precedence works |
| **Observed** | what is on a host at time T: file bytes + hash + mtime, env of a process, argv, enumerator output | state store, versioned | what is there now |
| **Effective** | what a program will actually use = declared × observed × context | derived, cache only (fingerprinted) | what happens if we run it |

A **deviation** is a relation between Observed and Declared (or Observed and the vendored
default); **effective** is the resolution of all layers. Cards are stable; observations are
snapshots; effective values are pure functions of both.

## 2. Layers, precedence, and the default ↔ deviation lattice

| Layer | Owner | Examples | In the baseline snapshot? |
|---|---|---|---|
| L0 built-in | vendor source | compiled defaults, "the default is …" in man | declared only |
| L1 system defaults | OS vendor | `/etc/defaults/*`, distro-compiled paths | yes (static) |
| L2 package-vendored | package maintainer | `/etc/ssh/ssh_config`, `/etc/default/*`, unit files, NixOS module output | yes (static) |
| L3 site / admin | sysadmin | `/etc/paths.d`, `/etc/profile.d`, drop-in dirs | yes if present on the host |
| L4 user | account holder | `~/.ssh/config`, `~/.gitconfig`, `$XDG_CONFIG_HOME/…` | no (host-specific, live) |
| L5 session | shell / process | exported env, `FOO=bar cmd` | no (live) |
| L6 invocation | the command | CLI flags / IR arguments | per resolution |
| L7 context overlay | our runtime | REPL/TUI session setting, agent-task setting | no (runtime) |

Precedence is per knob family, not universal: ssh_config is first-obtained-value-wins, git config
is last-wins, systemd drop-ins are ordered, macOS `defaults` is per-domain. Card attribute
`precedence: first_wins | last_wins | ordered(dirs) | documented | convention | unknown`.

**Deviation taxonomy:** `added` (no default has it), `changed` (value differs), `removed/unset`,
`shadowed` (a higher layer overrides — the lower record is still real), `blocked` (present but
ignored: perms, wrong layer, not read here), `drift` (effective no longer matches the last
verified intent). Every deviation carries `deviates_from` → the default record; the backtrace
`deviation → author → context → change → verification` is the audit chain.

## 3. The system configuration landscape

The program card describes what a program documents about itself. A large share of the machine's
configuration is only *partially* documented by the programs that honour it, and a real share is
not documented at all (`2-R41`: `path_helper` has no FILES section, yet `/etc/paths` and
`/etc/paths.d` are the whole of its behaviour; cp/mv/ln, ls, date, sort, sed, xargs, tar, crontab,
at, perl, scp, `defaults` document no env/config they evidently use). The boundary is mixed and
imprecise; we do not resolve the imprecision by hiding it — every record names its **domain**
(`program | system | mixed`) and its **evidence tier** (below).

### 3.1 Surface taxonomy (system domain)

| Surface | macOS | Linux (systemd families) | Notes on family difference |
|---|---|---|---|
| Kernel / boot knobs | `sysctl -a`, `nvram -p`, `csrutil status`, SIP | `sysctl -a`, `/proc/cmdline`, `modprobe.d`, `udev` rules | `sysctl` names differ by kernel flavour |
| Identity / network | `scutil --get`, `networksetup -listall*`, `hostname`, `/etc/hosts`, `dscacheutil` | `hostnamectl`, `localectl`, `/etc/hostname`, `/etc/hosts`, `resolv.conf` / `systemd-resolved` | `hosts` read by many programs — documented by none |
| Services | launchd: `launchctl print`, `list`, plists `/Library/Launch{Daemons,Agents}`, `~/Library/LaunchAgents` | systemd: unit files `/lib/systemd/system` + `/etc/systemd/system` drop-ins, presets, timers | NixOS: units are *generated* — `/run/current-system/systemd`, declarative in `configuration.nix` |
| Users / auth | `/etc/passwd`, `/etc/group`, `/etc/sudoers`, TCC db, `security find-*` | `/etc/passwd`, `/etc/shadow`, `sudoers.d`, `faillock` | TCC has no Linux counterpart |
| Power / hardware | `pmset -g`, `system_profiler -json`, `ioreg`, `diskutil info` | `/sys/class/*`, `powertop`-class tools absent by default | volatile except `pmset` custom settings |
| Localization | `defaults read -g AppleLanguages`, `locale` | `locale`, `locale.conf`, `/usr/share/locale`, `locale-archive` | — |
| Lookup paths | `/etc/paths`, `/etc/paths.d`, `manpath`, `ld` (`DYLD_*`) | `/etc/profile.d`, `/etc/manpath.config`, `ld.so.conf.d` | curated (undocumented) on both |
| Certificates / TLS | `security find-certificate -a`, `/etc/ssl/cert.pem` | `/etc/ssl/certs` (update-ca-trust), `update-ca-certificates` | generated files → regenerable |
| Time | `systemsetup -gettimezone`, `timed` snapshot | `timedatectl`, `/etc/timezone` | slow |
| Package database | Homebrew (pkg receipts `/opt/homebrew/Cellar`, `var/db/receipts`) | `dpkg --status`, `rpm -q --configfiles`, `pacman -Qii`, Nix store | this is the bridge into the package-manager landscape |
| Logging / audit | `/var/log`, `log show` (dynamic) | journald, `/etc/rsyslog*` | dynamic |

Not every row belongs to the baseline: §3.5 classifies what enters which snapshot.

### 3.2 Evidence tiers (the capture vectors)

| Tier | Vector | What it gives | Provenance label |
|---|---|---|---|
| **T1 corpus** | man 5 format pages, man 8 tools, doc trees, info, help | declared knobs + documented defaults (2-R41) | `documented` |
| **T2 enumerator programs** | **the programs themselves** as state readers: `defaults read`, `plutil -p`, `scutil --get`, `networksetup -listall…`, `pmset -g`, `nvram -p`, `sysctl -a`, `launchctl print`, `systemsetup -get…`, `system_profiler -json`, `diskutil info`, `csrutil status`, `spctl --status`, `security find-*`; Linux: `systemctl show`, `systemctl cat`, `systemd-analyze cat-config`, `sysctl -a`, `udevadm info`, `hostnamectl`, `localectl`, `timedatectl`, `dpkg -S`/`--verify`, `rpm -qf`/`-V`, `pacman -Qo`/`-Qkk`, `update-alternatives --display` | observed state + *the accessibility method itself* (read vs set) | `observed` + `via: <program> <args>` |
| **T3 file globs** | card `config_files[]` paths + curated system globs (`/etc/**`, `/Library/Preferences/**`, `/var/db/**`, `~/.config/**`) | file presence, content hash, mtime | `observed` |
| **T4 package manifests** | vendor manifest vs disk: `dpkg --verify`, `rpm -V`, `pacman -Qkk`, Homebrew receipt checksums | vendor default instance vs modified → the **deviation** signal at scale | `vendored` / `modified` |
| **T5 systems introspection** | `/proc`, `/sys`, `ioreg`, `system_profiler` | dynamic facts (current state, not configuration) | `live` |
| **T6 curated overlay** | a curated table (like `labels/short-label-map.json`) for the undocumented-but-certain cases (`/etc/paths.d` & `path_helper`, `DYLD_*`, `SSH_AUTH_SOCK` where ssh docs nothing) | knobs with **no corpus evidence** | `curated` (marked, never silently mixed with T1) |

T2 is the key idea: the **enumerator is itself a carded program** — its `options[]` say `-listall…`,
`read`, `--get`, `-g`; so the capture vector is derivable from the graph we already have
(`lookup` query: "programs whose synopsis/options enumerate configuration"), not a hand list.
T6 exists because of the `2-R41` gap list; curated entries carry `needs_review` until a human or
an enumerator confirms them.

### 3.3 Volatility classes

| Class | Changes | Examples | In the dataset snapshot? |
|---|---|---|---|
| **static** | per OS image | `/etc/os-release`, distro default files, unit files, man pages | yes (harvested today) |
| **slow** | per admin/user decision, rarely | sysctl overrides, launchd plists, sudoers, ssh config | host state snapshot (with `as_of`) |
| **dynamic** | per boot/session/connection | `sysctl -a` values, `launchctl print`, `systemctl show` runtime, current network | live only, stamped `as_of`, never trusted later |
| **volatile** | per moment | uptime, load, caches, logs, temp env | never persisted in the graph; queried live |

Rule: the baseline snapshot stores static + slow only; dynamic/volatile are produced by the T2
enumerators at runtime and are marked with their class, so a stale `effective` is impossible to
mistake for a fact.

### 3.4 Per-family boundaries (imprecise on purpose, recorded)

- **macOS**: `defaults` domains are system config with no file layout (binary plists in
  `/Library/Preferences`, `~/Library/Preferences`) → T2 (`defaults read`, `plutil -p`) only;
  TCC db is a schema-versioned SQLite; SIP (`csrutil`) gates writes to `/System`.
- **systemd families**: `/etc/systemd/system` overrides `/usr/lib/systemd/system` overrides
  vendor defaults; `systemd-analyze cat-config` resolves the chain → T2 for the chain, T3 for
  files; drop-ins are L3 (admin).
- **NixOS**: no hand-editable defaults at all — the configuration is a *generation* of a
  declarative source: `nixos-option`, `/etc/nixos/configuration.nix`, `/run/current-system`,
  generations + rollback. Here "default" = what the module system emits; "deviation" = a changed
  option or an imperative change that a `nixos-rebuild` erases. Capture via `nixos-option` and
  `nix-store` manifests, not by reading `/etc` alone.
- **Alpine (container extension)**: OpenRC, `/etc/init.d`, no systemd; service state via
  `rc-service`/`rc-status`; package manifest `apk info --who-owns`.
- **Development and package-manager landscapes (later)**: L4 user files and T2 enumerators get
  much larger (`git config --list --show-origin`, `npm config list`, `pip config list`,
  `brew config`, `apt-config dump`, `dnf config-manager`, `/opt/homebrew` and its cache/download
  subfolders); the same three planes and the same record shape hold; the curated table grows.

## 4. Record, change, context

**Record** (one occurrence of a knob at a layer): `subject`, `knob` (envvar | path | key path),
`value` (typed, or `ABSENT` for explicit unset), `layer`, `domain`, `evidence_tier`,
`provenance` (file+line+hash+mtime | enumerator+args+stdout hash | change id), `author`, `context_id`,
`as_of`, `status` (`effective | shadowed_by(...) | unread | restricted`), `confidence`.
**Restricted values** (credentials, shadow, keys) are stored as hash + presence only, never plaintext.

**Contexts / scopes** (distinct from layers): `persistent` (a file), `session` (REPL/TUI),
`task` (an agent execution), `invocation` (IR argv). An overlay shadows persistent layers and
never rewrites them; it dies with its context but stays in the ledger.

**Change request (CCR)**, first-class: `plan` (resolve to knob+value+layer, diff, what it
shadows, the verification command) → `apply` (atomic, rollback handle = prior bytes/env) →
`verify` (re-read + effective recompute + the program's own introspection: `defaults read` back,
`ssh -G host`, `git config --list --show-origin`, `systemctl show`, `systemd-analyze cat-config`)
→ `record` (actor: user-in-session | agent-in-task, before/after, verification evidence, undo).
Card attribute `read_when: invocation | start | per-connection | signal-reload` decides whether a
change is verifiable without a restart.

## 5. Graph and store additions (on protocol 24)

Nodes: `setting` (key inside a format: `ssh_config:Host.ProxyJump`), `default` (the declared
default record), `deviation`, `actor` (user | agent | sysadmin | package | vendor), `context`,
`change`, `service` (launchd label / systemd unit), `surface` (a configuration area: users, network,
power…). Edges: `declares_default`, `vendored_by`, `overrides`, `shadowed_by`, `deviates_from`,
`authored_by`, `applies_to_context`, `verified_by`, `rollback_of`, `invalidates`, `enumerated_by`
(device ← T2 program), `read_when`.

Store: SQLite `state` keyed `(host, context_id, subject, knob, as_of)` with versioning; the graph
keeps the declared plane + the deviation nodes; the store keeps observations.

**Query catalogue** (examples): which programs read `/etc/paths.d` (curated until confirmed);
all deviations from vendored defaults on this host; who/what changed this knob and in which
context; what is shadowed if I set X at L6; which knobs are `read_when: start` (need restart);
all system knobs with no documented source (T6 candidates); "what does this machine's ssh read
and what is effective for host Y" (T2 `ssh -G`); which dynamic values were last observed and
when; dependency closure if `SSH_AUTH_SOCK` were unset.

## 6. Capture procedure (the system-state pass)

`harvest/system_state.sh <family|host>` (to be written): (1) T3 walk of card `config_files[]`
globs + curated system globs → presence, size, mtime, sha256, restricted flag; (2) T2: for each
enumerator card (derived by the graph query), run the read-only forms with a timeout and a size
cap (same `ulimit` guard as the help harvest), store stdout + hash + time; never run mutating
forms; (3) T4: package verify output → modified-config list; (4) write
`data/system/<host>/<date>/{files,enum,verify}.json` + a manifest. For Linux families it runs
inside the family container the same way the baseline harvest does; dynamic values are flagged.
A "probe" run on this macOS host + one Ubuntu container is the next step (`2-R43`).

## 7. What this changes elsewhere

- **Spec**: new decisions (the three planes, the system landscape, the evidence tiers, the
  volatility rule). Fold after the probe, with the runtime.
- **Cards** (23): `config_files[]` entries gain `read_when`, `precedence`, `volatility`;
  `env_vars[]` gain `read_when`, `precedence`; both add `needs_review` for curated rows.
- **Runtime** (§8): a `config` verb class (`show`, `where`, `set`, `unset`, `verify`);
  chain resolution consults the state store for L5–L7 knobs it needs (e.g. an `ssh` chain
  needs `SSH_AUTH_SOCK` set, a `git` chain may need `GIT_CONFIG_GLOBAL`).
- **Landscapes**: baseline (8 families) → system landscape + state pass; container extension
  (alpine) → rc-service variants; development and package-manager landscapes → same shape, more
  T2 enumerators, the curated table grows (`/opt/homebrew` etc.); OS-services landscape → the
  `service` node type is its bridge.
- **Non-goal**: the dataset does not store host secrets; restricted values are presence + hash.

<!-- 2-R85 amendment -->

---

## 8. Amendment (2-R85) — "configured" is a deviation record (capability L3, CR-001)

Protocol 34 §15 measures the capability level L3 from this protocol's planes. The predicate it
uses is fixed here, on §2's default ↔ deviation lattice:

**Configured(h, k)** ≔ on host `h` a deviation record `D` exists whose `knob` is `k`, whose
`deviates_from` resolves to the default record of `k` (§2 layers L0–L3), and whose class is
`added | changed | removed/unset | shadowed | drift` **attributable to a layer above the vendor
default** (L3 site/admin, L4 user, L5 session, L7 context overlay). Presence of the vendor's own
instance of a surface — the default file, the shipped plist, the vendor preset — is the declared
surface **at its default**, not a deviation: that is capability level L2 (34 §3).

`blocked` (perms, SIP, wrong layer) is recorded as a deviation class but is **not** "configured".
`dynamic` and `volatile` values (§3.3) are never evidence of configuration: a sysctl value read
after boot, a service's active state, a load average — none of these say a knob was set.

| domain | default record | the deviation test |
|---|---|---|
| package manager config | the file its package ships (T4 manifest: owner + hash); the distribution's repo list | an unowned config file under the manager's prefix; an owned file whose hash ≠ the manifest; a key value ≠ documented/vendor default; a repo source not in the vendor list; a pin |
| service enablement | systemd `PRESET` (T2); launchd shipped plist + disable-overrides database | state ∈ {enabled, disabled} ≠ preset; an admin-layer unit file (`/etc/systemd/system/…`); an override record; a plist in `/Library/Launch*` or `~/Library/LaunchAgents` |
| system knobs | vendor-layer file value; documented default (T1); NixOS module default | an admin/user-layer knob file not shipped by a package; a value ≠ default; a `defaults` key in a user/admin domain; an option set ≠ its module default |
| program / development config | vendor file (package-vendored) or documented default (T1) | an L4 user file present where the vendor ships none (`added`); an unowned `/etc` file; a value ≠ documented default read by a T2 enumerator; an env var at L5 |
| engine config | the shipped engine defaults | a user config key set |

Per-family exceptions (macOS `defaults` is T2-only, sysctl is three knob families, OpenRC has no
enablement baseline, NixOS is declarative, kconfig is a build-host surface) and the `level_of`
record that carries the result (`rule`, `l3`, `basis`, `deviations`) are in 34 §15.3–§15.5. A host
state snapshot (protocol 25 §6) is the input of the pass; the family frames answer L0–L2.
