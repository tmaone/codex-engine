# Dependencies — the library survey (R5), 2026-12-28

Method: live crates.io API (max version, `updated_at`, downloads) and GitHub API (`pushed_at`,
stars, archived) on 2026-12-28/29 for the candidate list; no evaluation of unreleased code. Rule
(owner): prefer an **actively developed** library with a rich feature set; confirm it delivers the
function; wrap third-party crates at our boundary (one adapter module per concern) so a swap is local.
Licences must be verified at adoption (the spec's licence policy applies, Annex/§19).

## Picks by function

| Function | Pick | Version / last release | Repo activity (pushed) | Why | Alternatives / watch |
|---|---|---|---|---|---|
| TUI framework | **ratatui** (`ratatui-core` + `ratatui-widgets` split in 0.30) | 0.30.2 · 2026-06-19 | 2026-12-26 · 23.7k ★ | the active TUI standard; 0.30 modular crates; big widget ecosystem | termwiz UI (no); custom renderer (no) |
| Terminal I/O | **crossterm** | 0.29.0 · 2025-04-05 | 2026-12-26 · 4.3k ★ | ratatui's default backend; cross-platform | anstyle/termcolor are styling only |
| PTY | **portable-pty** | 0.9.0 · 2025-02-11 | repo wezterm 2026-12-28 | the standard PTY abstraction in Rust | `pty-process`, `nix::pty` (fallback if it stalls; last release 2025-02) |
| VT emulation | **vt100** (or alacritty_terminal) | 0.18.1 · 2026-10-19 | 2026-10-19 · 131 ★ | small, active, enough for program output in panes | alacritty_terminal 0.26.0 (2026-04-06, 66.7k ★ repo) for full fidelity |
| Markdown in panes | **tui-markdown** | 0.3.15 · 2026-12-10 | active | docs/help rendering in the TUI | render via our own md renderer (docs are markdown) |
| Fuzzy / completion | **nucleo-matcher** vs **frizbee** | 0.3.1 · 2024-02-20 · vs 0.13.0 · 2026-08-13 | nucleo repo 2026-06-24 | nucleo is helix's engine, stable but no release since 2024; frizbee is active | spike both on the completion corpus |
| Full-text search | **tantivy** | 0.27.0 · 2026-10-17 | 2026-12-28 · 16.7k ★ | the Rust Lucene-class index; docs/cards recall | own FTS5 in sqlite for small stores |
| Graph | (none: our own model) | — | — | the cell graph is ours; no generic graph crate needed | petgraph only for algorithms if needed |
| Async runtime | **tokio** | 1.55.1 · 2026-12-27 | daily | daemon, watchers, sockets | smol (releases 2024) |
| SQLite | **rusqlite** (bundled) | 0.44.0 · 2026-12-10 | very active | sessions/journal/state store | sqlite-vec 0.1.10-alpha (vector search, alpha — not v1) |
| Grammar-constrained decode | **llguidance** | 1.11.0 · 2026-12-17 | 2026-12-23 | pinned pair in §30.5 (1.11.0) | — |
| Local LLM runner | **llama-cpp-2** | 0.1.161 · 2026-11-03 | 2026-12-23 | pinned pair in §30.5 (0.1.161) | — |
| ONNX (MiniCheck, embedders) | **ort** | 2.0.0-rc.15 · 2026-10-19 | active | prebuilt runtime for small models | candle 0.11.1 (pure Rust) |
| MCP server | **rmcp** (official SDK) | 3.17.1 · 2026-12-28 | 2026-12-28 · 4.3k ★ | official, very active | — |
| CLI | **clap** | 4.6.10 · 2026-11-24 | active | standard | — |
| Serialisation | **serde**, **serde_json**, **toml** + **toml_edit** | serde 1.0.230 · toml 1.2.3 · toml_edit 0.25.22 | active | configs; toml_edit for writes preserving comments | saphyr 0.5 for YAML |
| Lexer / parser | **logos** (lexer) + hand-written recursive descent or **winnow** 1.0 | logos 0.16.2 · winnow 1.0.5 | active | the §8 grammar is bounded; chumsky is still alpha (1.0.0-alpha.8) | — |
| Tree-sitter | **tree-sitter** + highlight | 0.27.3 · 2026-12-14 | 2026-12-29 | syntax highlighting in panes (§21.8) | — |
| File watching | **notify** + `notify-debouncer-full` | 9.0.1 · 0.8.0 | 2026-12-29 | coherence rules (§9) | — |
| Gitignore/globs | **ignore**, **globset** | 0.4.35 · 0.4.22 | active | fs resolver filters | — |
| Git | **git CLI via capability** (§ profile revisioning); **gix** as the pure-Rust fallback | gix 0.91.0 · 2026-11-22 | 2026-12-29 | the user's repo, their git; no libgit2 dependency in v1 | git2 0.22.0 (libgit2) |
| Compression | **zstd** | 0.14.6 · 2026-12-22 | active | seed/profile archives | — |
| Hashing | **sha2** (claim-id per Q106) and **blake3** | sha2 0.11.3 · blake3 1.8.9 | active | content digests | — |
| Time | **jiff** | 1.1.1 · 2026-12-09 | 2026-12-29 | datetime, tz | chrono 0.4.46 |
| Errors / diagnostics | **thiserror** + **anyhow**, **miette** | thiserror 2.0.27 · anyhow 1.0.105 · miette 7.6.0 (2025-04) | active | CLI diagnostics | miette is slower-moving |
| Tracing | **tracing** + tracing-subscriber | 0.1.45 · 2026-12-14 | active | — | — |
| Unicode | **unicode-width**, **unicode-segmentation**, **compact_str** | 0.2.3 · 1.14.0 · 0.10.0 | active | the one-cell rule (§21.13) | — |
| OS facts | **sysinfo**, **nix**, **mach2** | 0.40.5 · 0.32.0 · 0.8.1 | active | resolvers, signals, macOS calls | — |
| IPC | unix sockets + **serde_json** (or postcard 2.0-rc5) | — | — | daemon protocol; JSON is inspectable | postcard is 2.0-rc |
| Tests / bench | **insta**, **proptest**, **criterion** | 1.49.0 · 1.12.0 · 0.8.2 | active | golden snapshots, fuzzing, benchmarks | divan 0.1.21 |

## Watch list (stale or pre-1.0 — wrap and re-check at each release)

- **portable-pty** (last release 2025-02; repo active inside wezterm) — fallback `nix::pty`.
- **nucleo** (last release 2024-04; repo 2026-06) — compare with **frizbee** in a spike.
- **miette** (2025-04), **termwiz** (2025-03), **smol** (2024) — not picks.
- **chumsky** 1.0 is still alpha — do not depend on it.
- **sqlite-vec** is alpha — not v1.
- **ort** is 2.0.0-rc — acceptable for non-critical models; candle as alternative.
- pin: llguidance 1.11.0, llama-cpp-2 0.1.161 (§30.5 pair) — do not float these two.

## Spikes recommended before M0 (CPU-only)

1. ratatui 0.30 (split crates) + crossterm 0.29: a two-pane + tree + prompt-block prototype, 80 ms
   cold start measured on macOS + Linux.
2. portable-pty + vt100 vs alacritty_terminal: hosted program pane latency and fidelity.
3. nucleo vs frizbee: completion ranking on 1k graph labels.
4. rusqlite bundled: session journal write/read at the §22 volume.
