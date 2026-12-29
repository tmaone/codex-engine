### J.2 Fixture corpus

Real files, checked in with their licences: fish/zsh/bash rc files (fish functions, `fish_add_path`
chains, abbrs, multi-line strings, comments inside blocks), TOML (dotted keys, arrays of tables,
inline tables), JSON (nested, unicode, escapes), JSONC (must be refused), plist XML and binary,
INI with repeated sections, dotenv with quotes and `export`, YAML with anchors. Plus generated
edge cases: CRLF, mixed endings, BOM, no trailing newline, 1 MB file, 10,000-line file, a key
appearing twice, a file with a syntax error at byte 400, a 300-byte single line, and paths with
spaces, `@`, `"` and non-ASCII in the name.

The corpus is the evaluation set's source (§25.8) — the same files answer "does the parser handle
it" and "does recall find it", which keeps the two honest about each other.
