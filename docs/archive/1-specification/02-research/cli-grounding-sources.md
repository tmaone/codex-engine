# CLI grounding: machine-readable sources for CLI tool knowledge

Round-7 annex, 2026-12-21. Host: macOS 27.3, Apple M1 8 cores 16 GB; carapace 1.8.6,
docker 29.10.2, llama.cpp b13368, Python 3.14.9. Raw probe: `data/cli-grounding-man-probe.json`.
UNVERIFIED = unconfirmed by source or probe.

## 1. Man pages: structure and regularity

Two markups: **man(7)** (`.SH`, `.TP`, `.BR`) is presentation; **mdoc(7)** (`.Sh`, `.Bl -tag`,
`.It Fl`, `.Ar`) is semantic. `man-pages(7)` fixes the convention: command and options bold,
arguments italic, tagged lists via `.TP`, "semantic newlines" — chosen because it is "easier
to write tools that parse man page source files".

**mandoc** (host `man mandoc`): `-T ascii|html|locale|man|markdown|pdf|ps|tree|utf8` and
`-T lint` (parse only); **no `-T json`** (host: `BADARG`, exit 5). `-T tree` is a readable
AST with line:col and macro names, but the manual says "exact format is subject to change,
so don't write parsers for it". Use tree for inspection, `-T html`/`-T markdown` or
`libmandoc` FFI for production. GNU **man-db** has `man --warnings[=warnings]` (groff
warnings, default `mac`, source sanity check); macOS BSD `man` rejects it (host exit 1).
`man -k`/`apropos`/`whatis` read the `mandb` index of NAME descriptions (host: 16 106
entries).

**Regularity probe** (300 random pages of 1321 in macOS `/usr/share/man/man{1,5}`,
`mandoc -T tree`): 130 mdoc, 139 man(7)/Pod::Man, 31 other. Sections present: NAME 269,
DESCRIPTION 263, SYNOPSIS 204, SEE ALSO 178, EXAMPLES 69, **OPTIONS 57 (19%)**, FILES 56,
ENVIRONMENT 43, EXIT STATUS 42, BUGS 48. `It` blocks appear on 109 pages; 990 `It` heads
start with `Fl` vs 1456 other (40%; others include non-option lists). Headings need
case-insensitive `Sh`/`SH` matching; BSD pages often document flags only in SYNOPSIS, so
OPTIONS cannot be the only flag source; ENVIRONMENT/FILES/EXIT STATUS/EXAMPLES are sparse —
every card field is optional.

| Parser / prior art | What it gives | Facts (2026-12-21) |
|---|---|---|
| explainshell | lexgrog synopsis+aliases; options from roff **or LLM**; SQLite (source/options JSON/aliases); bashlex matcher | 14 395 stars, pushed 2026-08-26; text stored as `mandoc -T markdown`; LLM returns **line ranges**, text sliced from source ("hallucinations structurally impossible"); 2 KB gz routing |
| golang-gtroff | pure-Go parser, AST JSON, validation JSON | GPL-3.0, 1 star, pushed 2026-12-20; GNU groff subset; API unstable |
| `roff` 1.1.1 / `man` 0.3.0 | **generation** only | 2026-03-28 / 2019-01-22 |
| `libmandoc-rs` 0.14.0 | vendored libmandoc, "fully owned AST with source locations" | 2026-11-14 |
| `mant*` 0.14.0 | structured manual engine, TUI/MCP | 2026-11-14 |

No dedicated man-parser crate surfaced (absence UNVERIFIED). **Papers**: NL2Bash (LREC 2018:
102 utilities, 206 flags); tldr wiki (2025-04-29) lists `neulab/tldr` (2022), DocPrompting
(2022/23), ShellFusion (2023), Explainable NL→Bash AST (2021), LLM-Supported NL2Bash (2025).
No "ManBERT" or man-extraction benchmark found (UNVERIFIED).

## 2. `--help` and completions

No mainstream framework emits a schema from `--help`; structure exists only in code.
**clap**: `render_help` = short `-h`, `render_long_help` = long `--help`; `help_template`
placeholders `{usage}{options}{subcommands}`; `clap_complete` shell scripts (+ `CompleteEnv`
dynamic, feature `unstable-dynamic`); `clap_mangen` roff. **Cobra**: auto `completion` for
bash/zsh/fish/PowerShell, `GenManTree`; scripts call the binary back (`__complete`) —
docker 29.10.2's `completion bash` is a 426-line dynamic wrapper. **argparse** (host probe):
`usage:`, `positional arguments:`, `options:`, `{choices}`; no machine-readable output;
`argparse-manpage` 4.8 (Apache-2.0) builds roff; optparse deprecated.

**carapace** 1.8.6: `--list` = JSON metadata for 1005 completers / 1055 entries (common 558,
darwin 286, unix 134, bridge 76, bsd 1), fields `name/group/url/description/package/variant`
only. `--schema` = 3.1 KB JSON-Schema (2020-12): `Command{name, aliases, description, group,
hidden, parsing, flags, persistentflags, exclusiveflags, run, completion, commands,
documentation}` + `FlagSet`; YAML `-r, --repeatable*: desc`. Full flag specs live in
carapace-bin's Go completers (via its completion protocol, not `--list`); broad,
hand-maintained coverage. **jdx usage** (docs 2026-09-06): KDL spec (`flag`, `arg`,
`config{file, prop cli/env}`, `effect read|write|destructive`, 5 shells, man pages);
Rust/Go export it. **kubectl explain** reads server OpenAPI, not man pages.

## 3. Structured datasets

| Dataset | Format | Size / access |
|---|---|---|
| tldr | `# name`, `> desc`, `- desc:` + command, `{{placeholders}}`, `[-C|--directory]` | 7760 pages (common 4837, linux 2129, osx 377, windows 306, 10 more); tealdeer, Python `tldr` 3.4.4 |
| cheat | plain file, optional YAML frontmatter `tags/syntax`, `# comment` + command | `cheat -s` search; sheets in separate repo |
| navi | `.cheat`: `% tags`, `# comment`, command, `$ var: shell` | maintenance mode |
| explainshell DB | SQLite: source, options JSON, alias→page mappings | live DB in GitHub release |
| mandb | NAME-line descriptions only | 16 106 host entries |

No cross-tool "CLI spec" standard exists; carapace-spec and usage are the two open schemas.

## 4. Examples → usage

A tldr/cheat example is already `(description, command)` with typed placeholders — 7760 tldr
pages at ~5 examples each. Mining gives flag tokens, argument positions and
phrase→flag pairs (NL2Bash; `neulab/tldr`; ShellFusion; DocPrompting). Use examples as
retrieval rows and few-shot patterns (phrase → card option), never as arbitrary commands.

## 5. Small models (optional; parse only)

Host CPU (llama.cpp b13368, M1 8 cores, `-t 8`, temp 0, Q4/Q8, `--json-schema`):

| Model | Size / ctx / licence / date | gen tok/s | probe |
|---|---|---|---|
| Qwen3-0.6B Q4_0 (429 MB) | 0.6 B, 32 768, Apache-2.0, 2025-04-29 | 87.5 (76 `/no_think`) | valid shape; wrong value (`--all` takes_value true) |
| Qwen3-1.7B Q4_K_M (1282 MB) | 1.7 B, 32 768, Apache-2.0 | 33.5 / 31.4 | extraction correct; intent valid but mis-slotted fallback into `success` |
| SmolLM2-360M-Instruct q8 (386 MB) | 0.4 B; function calling only 1.7 B | 85.1 | valid shape, **hallucinated** `--ignore-dot` |
| gemma-3-270m-it Q8 (292 MB) | 0.3 B, 32 K, 2025-08-14 | 82.6 | FunctionGemma = 270M function-calling fine-tune |
| Llama-3.2-1B/3B | tool calling, Community Licence, 2024-09-25 | — | not measured |
| Phi-4-mini-instruct | 3.8 B, MIT, Feb 2025, function-call template | — | not measured |

0.3–0.6 B ~80–90 tok/s; 1.7 B Q4 ~32 tok/s; 3 B ~15–25 tok/s (UNVERIFIED extrapolation).
Qwen3 thinking is on by default — use `/no_think` or `enable_thinking=false`. **Constrained
decoding guarantees shape, not truth**; explainshell's line-range-return pattern (model
picks spans, harness slices and validates) is the right safety model.

## 6. Semantic annotation without a model

- **Fielded BM25** (Tantivy) over `name`, `summary`, `synopsis`, `option.desc`, `example.desc`;
  exact-name/flag-alias boost; ranks tools and options before any model runs.
- **Summary**: man NAME via `lexgrog`/`whatis` (`name - text`), else tldr `>`, else first
  `--help` paragraph.
- **Keywords**: RAKE (Rose 2010) or YAKE (Campos 2020) over option descriptions.
- **Embeddings**: fastembed (in spec) for synonym recall / top-k rerank after BM25.
- **Tiers** (§17.5): deterministic → `documented`; model output → `inferred` + model id.

## 7. Pipeline: source → extract → normalize → confidence → assert

| Source | Yields | Extraction | Tier |
|---|---|---|---|
| carapace spec/completer | name, desc, flags, choices | schema; completion protocol | documented |
| usage KDL | flags, args, config, effect | KDL parse | documented |
| `--help` long | usage, options, choices, subcommands, env | column/section parser | documented |
| man page | SYNOPSIS, option items, ENVIRONMENT, FILES, EXIT STATUS, EXAMPLES | `mandoc -T markdown` + section split, libmandoc AST, `-T lint` gate | documented |
| zsh/fish/bash completions | subcommands, flags, choices | per-shell grammar (`_git` = 8503 lines) | documented |
| tldr/cheat/navi | summary, examples | markdown/cheat parse | documented |
| binary probe | version, `--help`/`--dry-run` presence, exit codes | run with timeout | verified |
| optional model | prose→field, intent fields | schema-constrained, line-range cited | inferred |

Normalise to one flag record (short, long, arg, takes_value, choices, repeatable); merge by
name, keep all sources; conflicts → highest tier, `@conflict`. Key by `(path, mtime, size,
version)`.

## 8. Tool card

```json
{"name":"rg","summary":"recursively search for a regex",
 "synopsis":"rg [OPTIONS] PATTERN [PATH...]",
 "options":[{"short":"-i","long":"--ignore-case","arg":null,"takes_value":false,
  "choices":null,"repeatable":false,"description":"case insensitive search",
  "source":"man","tier":"documented"}],
 "args":[{"name":"PATTERN","required":true,"variadic":false}],
 "env":[{"name":"RIPGREP_CONFIG_PATH","default":null,"desc":"config file"}],
 "files":[{"path":"~/.ripgreprc","desc":"config"}],
 "exit_codes":[{"code":2,"meaning":"error"}],
 "examples":[{"desc":"search foo","command":"rg foo","source":"tldr"}],
 "outputs_guess":{"json":true,"hints":["--json"]},
 "dry_run":{"direct":false,"simulate":null,"undo":null},
 "supports_json":true,"licence":"MIT","version":"14.x",
 "provenance":{"source":"man","hash":"sha256:…","generated_at":"…"}}
```

## 9. Deterministic vs optional model

**Deterministic (default):** section splitting; flag lexicon (`-x`, `--long`, `-x, --long`,
`[=WHEN]`, `{a,b}`, `<arg>`); mdoc/man AST; carapace/usage; completions; tldr examples;
lexgrog NAME; env/file/path regexes; exit tables; BM25+RAKE; tiers. **Optional model
(≤1.7 B, schema-constrained, validated, cited):** (a) intent fields → selectors for
free-form phrases, (b) prose option descriptions → typed attributes (takes-file, recursive,
exclusive), (c) flag→capability classification without examples. Never for flag names/types
or command strings. Ship deterministic, model opt-in default off; Qwen3-0.6B/1.7B
(Apache-2.0) or FunctionGemma-270M fit an 8 GB host at 30–90 tok/s.

## Sources (accessed 2026-12-21)

mandoc(1) host manual; man-pages(7) man7.org; GNU man(1) man7.org; github.com/idank/explainshell;
github.com/arran4/golang-gtroff; crates.io `roff`/`man`/`libmandoc-rs`/`mant`; docs.rs/clap
`Command`; github.com/spf13/cobra completions doc; carapace-sh.github.io/carapace-spec +
`carapace --schema/--list`; usage.jdx.dev/spec; github.com/tldr-pages/tldr (+wiki
Datasets,-Models-and-Papers, pages/common/tar.md); cheat and navi READMEs;
aclanthology.org/L18-1491; kubernetes.io kubectl explain; HF model cards Qwen3, SmolLM2,
gemma-3-270m-it, Phi-4-mini-instruct; qwenlm.github.io/blog/qwen3; developers.googleblog.com
Gemma 3 270M; ai.meta.com Llama 3.2.

## Folded into / proposed V-rows

Annex feeds §17.5 and §18.4 (source ladder, card fields, tiers). Proposed (not appended;
another agent owns the log): V146 mandoc lacks `-T json`, `-T tree` unstable; V147 GNU
`--warnings` absent on BSD man; V148 OPTIONS on 57/300 macOS pages; V149 carapace 1005
completers; V150 tldr 7760 pages; V151 Qwen3-0.6B 87.5 / 1.7B 33.5 tok/s; V152
schema-constrained output is shape-valid but value-wrong on 0.6B/360M.
