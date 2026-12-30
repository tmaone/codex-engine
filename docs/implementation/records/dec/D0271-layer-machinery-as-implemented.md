---
id: "D271"
type: "dec"
title: "The layer machinery as implemented: closed vocabulary (os_default, declaration, package, admin, user, env + base_file, xdg_config, system_config, flag, computed, convention), precedence order, the pair table as data, layers_of(node) → @layers [{layer, source, value, shadowed}] with declarations never winning"
status: "agreed"
defined_in: "§7.8"
reason: "M2.5-RESULTS.md (ORD-133)"
refs: ["7.8", "7.4"]
---

`codex-graph::layers` holds the closed `Layer` enum, a total precedence (os_default < package <
admin < user < env; `declaration` constrains and never wins), the §7.8 pair table as data
(`siblings(path)`), and `layers_of(node)` returning `@layers = [{layer, source, value, shadowed}]`,
with `@layer` the winner and `@value` the owner's rule. The implementation adds layer names beyond
the §7.8 six (`base_file`, `xdg_config`, `system_config`, `flag`, `computed`, `convention`) to
carry sources the spec's minimum does not name; the §7.8 six remain the normative vocabulary and
the added names are recorded here. Shell: `shell.default` layers (os_default, declaration
`/etc/shells` → `shell.valid`, user via `dscl`/`getent`, env `$SHELL`); `env.PATH` layers (os,
admin `/etc/paths.d`, package, user fish config, env). Hermetic Host seam in tests.