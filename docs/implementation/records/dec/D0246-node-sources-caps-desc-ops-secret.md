---
id: "D246"
type: "dec"
title: "M2 node sources: IndexNode caps (preview 120 chars, text 4 KB), BLAKE3 hash, tier by ownership, generated desc, ops from Caps, config/fn/env/bin/fs sources, secret nodes masked with no text"
status: "agreed"
defined_in: "§25.2"
reason: "M2-RESULTS.md (ORD-121)"
refs: ["25.2", "19.5", "7.3", "8.13"]
---

`IndexNode { cell_path, tier, kind, value_preview, value_type, source, hash, desc, desc_origin, ops, secret, value_text }` and `NodeSource`. Caps: preview 120 Unicode chars (119 + `…`), text 4 096 bytes on a UTF-8 boundary. Hash: BLAKE3 (hex) of the canonical value bytes. Sources: `ConfigFileSource` over the `codex-formats` fish/TOML/JSON adapters (cells `config."<file>".<path>`, tier by ownership: system `/etc` → system, `~/.config`/project → user; `kind` from the adapter; `source = path:line:col`; `ops` from adapter `Caps`; generated `desc`), `FnSource` (`fn.user.<path>`, `kind = "routine"`, desc `@desc`, source `@source`, signature preview, `ops = ["call"]`), `EnvSource` (tier 2), `BinSource` (tier 0), shallow `FsRootSource` (depth 1, demo). Every value passes `SecretScrubber`: secret key/value or denylisted path → `secret = true`, preview `••••••`, empty text; an embedded secret is scrubbed in place; a corrupt file is skipped with a diagnostic; unknown extensions skipped.