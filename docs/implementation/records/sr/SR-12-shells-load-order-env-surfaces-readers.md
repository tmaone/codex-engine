---
id: "SR-12"
type: "sr"
title: "Shells by default (fish, zsh, bash, sh), shells as a load-order domain, ENV config surfaces, and read-only tree-sitter readers beyond the write adapters (2026-12-30)"
status: "agreed"
---

**Owner's words (summary).** The tree-sitter adapter (fish) lets us parse, edit and write
fish-correct files; other tree-sitter adapters may benefit us too. The shells we should support
by default are bash, zsh, sh and fish; csh, dash, ksh and tcsh are outdated and of little interest.
In the core cases we may also need to account for **ENV config lists and files** — something not
made explicit. And more broadly: files we can read and adapt to include tree-sitter readers for
source files, language files, data files, markdown, and so forth — the shells were only examples.

**Ruling (researcher, agreed 2026-12-30).**

1. **Default shells: fish, zsh, bash, sh (POSIX).** csh, ksh, tcsh drop out of the default set
   (a read-only grammar at most, later); dash counts as POSIX `sh` (the bash grammar covers it
   read-only).
2. **A shell is a load-order domain, not a file.** The `shell` domain models the precedence: bash
   `/etc/profile` → `~/.bash_profile`|`~/.bash_login`|`~/.profile` (login) vs `~/.bashrc`
   (interactive non-login, usually guarded) and `BASH_ENV`; zsh `$ZDOTDIR/.zshenv` → `.zprofile`
   → `.zshrc` → `.zlogin`; `sh` `/etc/profile` + `~/.profile` + `$ENV`; fish `conf.d/*.fish` →
   `config.fish` → `functions/*.fish` (XDG-aware). The effective value is computed from the
   order (conditional sourcing, `source` chains, `$ZDOTDIR`, `$XDG_CONFIG_HOME` included); a
   write still splices one file through its adapter. V37's "bash config is a precedence list"
   generalises to every shell.
3. **Two-tier format contract.** *Writable adapters* — the §7.3 `Adapter` trait (parse, plan
   against anchors, validate, capabilities) — stay selective: a grammar is cheap, a writer is
   not (anchor model, value view, quoting, creation rule, tolerant-parse decision). *Read-only
   structural readers* — tree-sitter grammars with a span map, `Caps { writable: false }` — are
   the cheap tier and extend per domain (markdown, source/language files, data files, nix) to
   feed `@source`, cards and M2 chunking, without touching the write contract.
4. **ENV config surfaces made explicit.** `dotenv` (`.env`) is already a §7.3 row (write yes);
   add the persistent-environment files: **line-list** env files (`/etc/paths`, `/etc/paths.d/*`),
   **`environment.d/*.conf`** (`KEY=VALUE`, systemd user env), and `launchctl setenv` (macOS
   session env — a domain routed like `defaults`, not a file). `env.*` stays the view of the
   daemon's own process env (§9.6); a write to a persistent env file changes no live env until a
   new shell starts — separate cells, no silent merge.
5. **Roadmap note.** Readers extend per domain without orders per format; writable adapters are
   ordered by consumer value (fish first — done; zsh/bash wave 2; dotenv and the line-list/env
   files cheap next).

**Fold.** §7.3 table rows (`sh`, line-list env files, `environment.d`, `launchctl setenv`,
read-only readers) + the two-tier paragraph; §7.5 `shell` and `env` rows and the load-order note.
