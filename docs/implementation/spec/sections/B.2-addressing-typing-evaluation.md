### Addressing, typing, evaluation

| ID | The specification commits to | Status |
|---|---|---|
| R2 [P0] | Any node is reachable by a cell path (§7.2). The address is stable within an epoch and is the same string in the TUI, the CLI, the MCP tool and the error message | binding T2 |
| R3 [P0] | Files are opaque until a field or element is requested; the first such request parses the whole document once and caches the parse under the file's content hash. A CSV supports `[i]`, `.col`, `[i].col`; a JSON file keeps key order as written | binding T2 |
| R10 [P0] | Nodes expose the facets of §7.4. A facet that cannot be computed for a kind returns null with `@desc` saying why, never an error that hides the value | binding T4 |
| R11 [P1] | When no authored description exists, `@desc` is generated from (domain, kind, type, source comments, adapter) — e.g. "config value: integer, 1–128, NGINX worker process count" — and marked `@desc_origin = "generated"`. Authored descriptions override and are marked `"authored"` | binding T4 |
| R4 [P0] | A node may be a routine and evaluate with arguments: `fn.math.add a b`, `dir.sort folder --by name`. Evaluation is a pure function of its arguments plus the epoch | binding T3 |
| R5 [P0] | A binary found in `$PATH` is addressable, invokable and wrappable: `bin.sort` evaluates with argv mapping and returns stdout as a value (lines by default, table where a codec exists) | binding T3/T5 |
| R29 [P2] | If a routine is missing and Nix is present, the resolver *may* offer ephemeral execution (`nix run nixpkgs#<tool> -- …`), marked `@ephemeral = true` and never cached as installed | adopted (V27, V31) |
