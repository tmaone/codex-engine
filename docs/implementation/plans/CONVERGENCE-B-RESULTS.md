# Convergence B — sign-off (2026-12-31)

**Status:** closed · **Order:** ORD-167 (T171) · **Tests:** 1134 passing · **Exit:**
`tests/CONVERGENCE-B-EXIT.md` · **Decisions:** D0305

## What landed
1. Ensure per manager (`codex-intent::plan::manager_install`): brew, nix, apt/apt-get, dnf,
   pacman — argv + dry-run preview + uninstall argv.
2. Man `.TP`/`.IP` options (`codex-toolchain::ground::parse_man_options` + font stripping,
   deduped against `--help`).
3. Extension licences (every `families/*.toml` has `licence = "mixed"` + a `[licences]` table;
   `unknown` explicit; conservative spellings).
4. Content-hash card cache key (`CardStore::is_fresh_by_hash`; re-grounds on hash mismatch even
   with unchanged mtime).
5. First-start system probe (`probe_system` over 16 PATH tools, never spawns; once per state
   root, recorded as a job + audit).
6. `dev` ensure plans for every subdomain (`ensure_plan`), baseline plan (report only), container
   `limits` from `<runtime> info --format '{{json .}}'`.
7. R178: Nix installer status + offer, `writes[]` ingest (string targets or `{kind,target,value}`);
   receipt existence-only.
8. R29: ephemeral `nix run` — `is_ephemeral()`, never cached as installed.
9. R23: `jobs.toml` `verbs = [...]` job bodies evaluated through the same codex-lang resolver as
   `codex run`; run recorded in job state + audit log.
Tests: +15 new; **1134 passed / 0 failed** (1119 + 15); fmt/clippy clean. Nothing in the new
paths installs, elevates, or writes outside temp roots.

## Next
ORD-168 (T172): M3 pre-work T142 — `codex-models` + `OrtEmbedder`.
