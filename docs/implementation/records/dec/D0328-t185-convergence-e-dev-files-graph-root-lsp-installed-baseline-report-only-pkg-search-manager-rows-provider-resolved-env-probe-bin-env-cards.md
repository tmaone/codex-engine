---
id: "D328"
type: "dec"
title: "T185 (ORD-181) Convergence E — dev.files views against the graph root (path forms + types view), dev.lsp.installed resolution rows, os_dev_baseline report-only by decision with `baseline --plan` rows, pkg.search manager CLI rows cached with TTL and typed absence failure, providers @resolved, env --help doc probe with a content-hash cache, bin.<cmd>.env card cells"
status: "agreed"
defined_in: "11 toolchains; 12 domains/dev; 13 knowing what exists; R105, R106, R116"
reason: "ORD-181 (T185) delivered; tests/CONVERGENCE-E-EXIT.md"
refs: ["11.3", "12.4", "12.5", "13.2", "13.4"]
---

ORD-181 delivered; `tests/CONVERGENCE-E-EXIT.md`; `docs/implementation/plans/CONVERGENCE-E-RESULTS.md`.

- **dev.files root.** Relative paths resolve against the graph location root (home), absolute as
  given, both in the resolver and `dev files`; new forms `dev.files."<path>"[.<field>]` and
  `dev.files.types.<mime>`; missing → typed `E_NOT_FOUND` naming the graph root.
- **dev.lsp.installed.** Rows {lang, server, provider, licence, resolved, reason} — declared id +
  PATH, null + reason when absent or file-named.
- **os_dev_baseline: report-only by design.** `codex machine devenv baseline --plan [--json]`
  lists the {manager, argv, elevation, present} rows; `--yes` is refused (`E_VALIDATION`, naming
  D328). Rationale: the baseline needs elevation (or an Xcode prompt) that an unattended command
  must not trigger; the rows hand the argv to the operator and package installation stays on the
  `dev.<subdomain>.ensure` chain.
- **pkg.search.** Manager's own read-only search (brew / nix / apt-cache / dnf / pacman, first on
  PATH) rows beside catalogue hits, cached `<state>/pkg/search-<mgr>-<term>.json` (TTL
  `CODEX_PKG_SEARCH_TTL_SECS`, default 300 s; a fresh cache answers after the manager leaves
  PATH); no manager + no catalogue hit → typed `E_NOT_FOUND`.
- **Providers @resolved.** `resolved` (path) + `reason` on every provider in `@capabilities`.
- **env doc probe.** Curated card first; else `<program> --help` (program: prefix before `_`,
  else lowercase name), doc line + `one of:`/`(a|b|c)` values, cached
  `<state>/cards/env-<name>.json` by BLAKE3 of the help text; unprobeable → null + reason.
- **bin env cards.** `bin.<cmd>.env` list and `bin.<cmd>.env.<NAME>` with `@doc`/`@values` from the
  seed card.
