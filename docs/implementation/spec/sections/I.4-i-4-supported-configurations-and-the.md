### I.4 Supported configurations and the default target set (C2)

The note's point: the defaults must exist as *declared targets* — "any system + nix should be the
default option" — while what a given machine has is what we actually work with. Both halves are
written down so neither is a surprise.

**The default target set** (what "the default option" means when nothing is detected):

| Axis | Default target | Fallback when absent |
|---|---|---|
| OS | macOS (arm64) · Linux (x86_64) | other architectures: build-time supported, untested, `@support = "untested"` |
| Package manager | **Nix** (`any system + nix`) | what is present, in order: nix → brew → apt; none present → `pkg.*` still exists, every manager `@status = "absent"` |
| Shell | fish as the *shell adapter* exemplar; `shell.default` always the machine's real one | zsh → bash → whatever `/etc/shells` lists |
| Format set | plist, JSON, JSONL, YAML, TOML, XML, INI, dotenv, CSV/TSV | an unknown format is `Opaque` + text, never an error |

**The support matrix** — CI runs exactly these; anything else is "works if it works" (NFR16):

| Row | macOS 26/27 arm64 | macOS x86_64 | Linux x86_64 | Linux aarch64 |
|---|---|---|---|---|
| nix | supported (reference) | degraded — brew-primary (nixpkgs 26.11 dropped x86_64-darwin; §13.8) | supported (reference) | supported |
| brew | supported | supported | supported (Linuxbrew) | supported |
| apt | — | — | supported | supported |
| no manager | works (degrades) | works | works | works |

So there are two layers of defaults — the *target* (nix, macOS/Linux, fish exemplar) and the
*fallback chain* (detect and degrade) — and a machine logs which one it got in one place: `status()`
reports `support = {os, arch, pkg_manager, mode}`, and every capability query answers against what
was detected. A test for this is cheap and non-negotiable: with `pkg.managers` all absent, every
read path still answers and every `pkg.*` cell is a typed absence rather than an exception.
