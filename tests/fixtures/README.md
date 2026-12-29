# M0 test fixtures (ORD-007, M0-DoR D7)

`home/` is a tiny fixture HOME for the integration and golden tests
(`crates/codex-cli/tests/fixtures_golden.rs`):

| path | what it is |
|---|---|
| `notes.txt` | a plain file (`north star\n`) |
| `.env` | an **opaque** `.env`-like file — R3: files are opaque until a field is requested; it is never opened, parsed or echoed |
| `settings.toml` | an **opaque** TOML-shaped file, same rule |
| `a b.txt` | a name that needs quoting in a cell path (`fs.~."a b.txt"`) |
| `docs/readme.md`, `docs/deep/leaf.txt` | a nested directory two levels down |
| `link-to-notes.txt` → `notes.txt` | a symlink to a file (not followed; `@kind` file, `@desc` names the target) |
| `docs-link` → `docs` | a symlink to a directory (not followed; no children) |

Sizes are the byte lengths of the files above. The tests copy `home/` into a temp dir and set
every file's mtime to a fixed instant (2023-11-14T22:13:20Z), so file sizes and mtimes in the
golden files are deterministic. **Directory** sizes and mtimes are filesystem-dependent (APFS vs
ext4), so the tree golden masks every `mtime` as `<mtime>` (files' fixed mtime is separately
asserted in the test) and a directory's `size` as `<dir-size>` (see `mask_tree`).

The repo-root `.gitignore` ignores `.env` files as a secrets rule; `tests/fixtures/.gitignore`
re-includes just `home/.env` (it is a fake file the tests assert is never read).

`golden/` holds the checked-in expected outputs:

| file | command |
|---|---|
| `get-env-path.compact.json`, `get-env-path.pretty.json` | `codex get env.PATH --json [--pretty]` |
| `get-env-path-type.txt` | `codex get env.PATH@type` (text) |
| `get-env-path-type-desc.json` | `codex get env.PATH@type,@desc --json` |
| `get-pkg-absent.json` | `codex get pkg --json` (R1: domain exists, absent) |
| `get-dotenv-desc.json` | `codex get fs.~.".env"@desc --json` (R3: file metadata only, no content) |
| `tree-env-depth1.json` | `codex tree env --json` |
| `tree-home-depth2.masked.json` | `codex tree fs.~ --depth 2 --json --pretty` (directory size/mtime masked) |
| `error-unknown-domain.txt` | `codex get widget` → stderr, exit 1 |
| `error-no-facet.txt` | `codex get env.PATH@descc` → stderr, exit 1 |
| `error-parse.txt` | `codex get env.PATH.` → stderr, exit 1 |
| `error-not-found.txt` | `codex get fs.~.missing` → stderr, exit 1 |

The env golden uses a fixed fixture environment: `PATH=/fixture/bin:/usr/bin:/bin`,
`HOME=<the copied fixture home>`, `PWD=<the copied fixture home>`; `$HOME` is the only value that
varies and it is the temp dir path (shown as `<home>` in the goldens is not needed: the
`get-env-path*` goldens do not print it; the tree golden's `cell` labels are relative to `fs.~`).
