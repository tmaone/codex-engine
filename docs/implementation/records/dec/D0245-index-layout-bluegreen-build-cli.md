---
id: "D245"
type: "dec"
title: "M2 index layout (~/.cache/codex/index, env/dir resolution, 0700/0600, atomic meta) and blue-green build (temp sibling + swap, failure leaves the old index); codex index rebuild|status with a bounded host node list"
status: "agreed"
defined_in: "§25.4"
reason: "M2-RESULTS.md (ORD-122)"
refs: ["25.4", "29.2"]
---

`IndexLayout`: `CODEX_CACHE_DIR` → `$XDG_CACHE_HOME/codex` → `~/.cache/codex`; index subdir `index/` (`meta.json`, `tantivy/`, `paths.dict`); new dirs 0700, an existing writable dir tightened to 0700, a read-only root left read-only (build fails loudly); `meta.json` written as 0600 temp + fsync + rename. `build_index(layout, nodes)`: build into `index.build-<pid>`, write dict + meta, then swap (`index/` → `index.old-<pid>`, build → `index/`, remove old); a failure before the swap leaves the previous index intact (tested). `lexical_search` seam (QueryParser on the weighted fields, top-k, card assembled from stored fields, `match = Lexical`); absent index → `E_NOT_FOUND` + hint. CLI: `codex index rebuild [--json]` collects a bounded host list — `~/.config/fish/config.fish` + `conf.d/*.fish` (XDG aware), the `codex/fn` registry through `FnSource`, the process env, `bin` names from `PATH`; absent items skipped; `codex index status [--json]`.