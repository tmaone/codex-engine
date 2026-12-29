# 2-R19 — The argument and option model: arity, kind, parsing, and the ProgramSpec argument fields (`R-PROG-5`)

| Field | Value |
|---|---|
| Item | `R-PROG-5` → `2-R19` |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row R-PROG-5 |
| Feeds | spec v3.1 §32.4–§32.5 and Annex P (amendment); §8.6 `@switches` types; §11.4 tool card |
| Date | 2026-12-23 |
| Status | complete (field thin on one sub-question: no public study of kind-recovery accuracy; replaced by a host measurement) |
| Evidence grade | strong — primary specs (POSIX, `getopt_long`, git parse-options, mdoc, clap/click/argparse, carapace-spec), a host schema dump, three host measurements |
| Fan-out | research-fused, brave, exa, parallel, keenable, tavily, firecrawl, donsetch · 58 calls · 482 results · 126 unique URLs · 30 fused extracts + 2 direct reads |
| Host probes | 5 runs (help vocabulary, mdoc macro density, carapace schema, completions, config-kind examples); 0 blocked |

## 1. Verdict

The roadmap's three arities (`nullary`, `1`, `n`) are too coarse: a record needs *arity*
(`0`, `1`, `0..1`, `2`, `n`), *multiplicity* (may the option repeat) and *action* (`set`, `append`,
`count`, `flag`) as three fields, because `git commit -S[<keyid>]`, `-v -v -v` and
`--trailer a --trailer b` are three different contracts otherwise. Kind is a closed vocabulary
(24 in v3.1 §32.5, plus five proposed here) with `config_file` parameterised — `ssh -F` is an
`ssh_config`, `curl -K` a `curlrc`, `git config --type=` constrains by named type — and acceptance
is a predicate on the kind, not part of its name. Help text carries *arity and syntax* reliably
(mdoc marks them structurally: 693 `.Op Fl`, 227 `.Op Fl x Ar`, 364 `.Op Ar` in a 300-page `man1`
sample) but *kind* only as an informal placeholder word: in `curl --help all` 111 of 148
placeholders yield a kind by keyword (75 %), 37 stay unclassified, and `docker run --help` states a
Go type (`string`, `list`) and no semantic kind at all. Kind must therefore be a hint with a
confidence, promoted only by a second source or a probe. v3.1 §32.4–§32.5 already fixes the groups, `ArgKind` and `Arity{Nullary, One, Many}`; §5.7
supplies the open argument-level fields, §5.8 the delta. Confidence: high on the schema, medium
on kind recoverability.

## 2. The research question

### 2.1 As posed by the roadmap

> What is the argument and option model the engine needs? Arity (nullary/1-ary/n-ary); semantic
> kinds (path, file, dir, url, device, pattern, enum, number, duration, config file, list of
> paths…); acceptance criteria; defaults; `--` and option syntax variants (short/long, `=` vs
> space, combined shorts); environment variables, files, sockets and ports as inputs; effects and
> outputs; existing schema formats (carapace-spec, fish/zsh/bash completion specs, docopt,
> OpenAPI-for-CLI, MCP tool schemas, JSON Schema)

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q5.a` Arity and multiplicity | POSIX XBD 12, `getopt_long`, git parse-options, docopt, clap `num_args`, carapace modifiers | `@switches.arity`; argv synthesis (§15) |
| `Q5.b` Kind vocabulary and examples | clap/click type systems, mdoc `.Ar/.Cm`, BSD SYNOPSIS, host measurements | `ArgKind`; call-time validation |
| `Q5.c` Acceptance criteria, defaults | click `PathType`, clap ranges, git `--type`, config validators | §8.6 type-check table |
| `Q5.d` How the syntax parses | `getopt_long`, git `api-parse-options`, glibc permute, `--` | `invocation{}`; argv synthesis |
| `Q5.e` Help conveys kind: how reliably | framework grammars; host classifier; mdoc macro counts | extraction confidence (R-PROG-7 input) |
| `Q5.f` Existing schema ecosystem | carapace-spec, zsh/fish/bash, docopt, clap/click/argparse, mdoc, help2man, OpenCLI, CLI Schema, MCP | import order (D30) |
| `Q5.g` The record | synthesis + v3.1 §32.4–§32.5 | Annex P amendment |

### 2.3 Scope

In scope: one program's argument model and the record that expresses it, with worked examples.
Out of scope: extraction accuracy (R-PROG-7), caching/batch cost (R-PROG-9), imported-spec
licence (R-PROG-8), probe safety (R-PROG-10).

## 3. Background

### 3.1 What the specification commits to

v3.1 §32.4 fixes the record groups (identity, origin, documentation, summary, uses, arguments,
subcommands, outputs, examples, trust); §32.5 the 24 kinds (`path`, `file`, `dir`, `path_list`,
`url`, `device`, `pattern`, `enum`, `number`, `size`, `duration`, `port`, `pid`, `socket`, `user`,
`group`, `mode`, `date_time`, `format_string`, `encoding`, `config_file{format}`, `source_file`,
`data`, `other`) with `Arity{Nullary, One, Many}`, `acceptance`, `default`, `repeatable`,
`required`, `effect`, trust `parsed > extracted > inferred > reported`, and three sources in
order: structured (mdoc macros, completions, argparse/clap/cobra), prose (LLM), inference. It does
not state value attachment, optional arguments, action, exclusion, the parser grammar, or a source
*tier*. v3.0 §8.6 fixes the switch schema `{name, short?, type, arity, default, help, multiple?,
negatable?, required?}` with the type set `Bool | Count | Int(lo..hi) | Float | Enum | Str |
Regex | Size | Duration | Node{kind} | ExistingPath{file|dir|any, follow?} | CreatablePath |
Glob | List<T> | OneOf<…>`, derivation authored → carapace → parsed → learned and call-time
`E_ARG_TYPE`; §11.4 the tool card; `C87-29` the `EffectSignature` on every option. Standing decisions the answer must respect: deterministic
first, the model may parse but not compose; no Python at runtime; nothing invented.

### 3.2 State of the field

POSIX.1-2024 XBD §12.1 defines the SYNOPSIS notation and §12.2 the nine Utility Syntax Guidelines
(Guideline 9: options precede operands; 10: `--` ends options). glibc's `getopt_long` models
`has_arg` as `no_argument | required_argument | optional_argument` — an explicit arity tri-state.
Git's `parse-options` documents the matrix a real tool needs: boolean / mandatory-argument /
optional-argument options, stuck and separate forms, bundling, unambiguous abbreviation, `--no-`
negation. mdoc(7) encodes arity in macros (`Fl`, `Ar`, `Cm`, `Op`, `Oo…Oc`, `|`, `...`), and the
mdoc style guide counts the idioms in the OpenBSD tree: `Op Fl` 2,380, `Fl x Ar` 1,680, `Op Ar`
440, `Ar ...` 210, `Fl x Ns Ar` 95 (stuck argument), `Fl a | b` 90. Since 2026 there are two
"OpenAPI for CLIs": **OpenCLI** (`1.0.0-alpha.16`, JSON Schema validated) and **CLI Schema v1**
(draft 2026-05, `__schema` meta-command or a `<bin>.cli-schema.json` sidecar, `role` per parameter
including `dryRun` and `confirmationSkip`). Where a program is written in clap/cobra/click/argparse
the in-process metadata is exact and help is only its rendering.

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Notes |
|---|---|---|---|---|---|
| research-fused | 10 | 98 | — | 0 | 2–3 extracts per call; router flagged low confidence twice |
| brave | 8 | 64 | — | 0 | 236–1,767 ms |
| exa | 9 | 72 | — | 0 | best primary-doc hit rate |
| parallel | 6 | 48 | — | 0 | good for GitHub |
| keenable | 6 | 48 | — | 0 | |
| tavily | 8 | 64 | — | 0 | |
| firecrawl | 6 | 48 | — | 0 | slowest (2.1–31 s) |
| donsetch_search | 5 | 40 | — | 0 | local index, handles |
| **total** | **58** | **482** | **126** | **0** | `urls[]` stored capped at 8/call |

Angles: A1 POSIX vocabulary · A2 carapace-spec · A3 mdoc grammar · A4 framework metadata ·
A5 parsing edges · A6 JSON Schema/MCP · A7 docopt+help2man · A8 help-text kind reliability ·
A9 config kinds · A10 OpenAPI-for-CLI. Direct reads: `mandoc.bsd.lv/mdoc/intro/synopsis_util.html`
(idiom table), `cli-schema.github.io/cli-schema/spec/v1/`. No provider failed. Thin field: no
published measurement of kind recovery from help text — §5.5 measures it instead.

## 5. Findings

### 5.1 `Q5.a` — Arity is three axes

clap's derive table maps a Rust type to all three at once (`bool` → `SetTrue`; `Option<T>` →
optional; `Option<Option<T>>` → optional value `num_args(0..=1)`; `Vec<T>` → multiple; `u8` →
ranged); carapace-spec uses suffix modifiers `=` (takes an argument), `*` (repeatable), `?`
(optional argument), `&` (hidden), `!` (required) plus `nargs:` (`-1` = multiple) and `default:`;
git prints `[-S[<keyid>]]` and `[--trailer <token>...]`; docopt uses `...`, `[ ]`, `[options]`.

| `arity` | Meaning | Examples |
|---|---|---|
| `0` | switch | `ls -l`, `git commit --amend`, curl `--create-dirs` |
| `1` | exactly one value | `curl -o <file>`, `ssh -p port`, `ls -D format` |
| `0..1` | value optional, attached only | `git commit -S[<keyid>]`; `getopt_long` `optional_argument`; carapace `?` |
| `2..k` | fixed small count | carapace `nargs: 2`; clap `num_args(2)` |
| `n` | variadic | `ls [file ...]`, `date [+output_fmt]`, clap `num_args(1..)`, docopt `<name>...` |

`multiple` is orthogonal: `-v -v -v` (count), `-m a -m b` (append), `--trailer` twice (append).
n-ary in the roadmap is only `arity: n`.

### 5.2 `Q5.b` — Kinds

| Kind | Acceptance predicate | Examples (measured unless noted) |
|---|---|---|
| `path` | string, may not exist | `ls [file ...]`, `cp src dst` |
| `file` | exists, regular (or creatable) | `curl -o <file>`, `git commit -F <file>` |
| `dir` | exists, directory | `docker --config` (a directory of `config.json`) |
| `path_list` | one or more paths | `git commit [<pathspec>...]`, `xargs` tail |
| `list_value` (add) | delimited list in one token | `docker run --cap-add list`, curl `--curves <list>` |
| `url` | URI with scheme | `curl <url>` | 
| `host_port` (add) | host + optional port | ssh `destination`, curl `--proxy <[protocol://]host[:port]>` |
| `port` `pid` `socket` | 1..65535; live pid; path or `tcp://` | `ssh -p port`; `kill`; `docker -H unix://…` |
| `device` | path under `/dev` | `dd of=/dev/sdX`, `mount` |
| `duration` `size` `number` | Go duration / n+unit / int-float, often ranged | `curl -m <seconds>`, `timeout 5s`, `dd bs=1M`, clap `.range(1..=32)` |
| `enum` | one of a set | `ls --color=when` (always\|auto\|never), cargo `--color <WHEN>` |
| `regex` `pattern` `glob` | RE / program pattern / shell glob | `git config --get` (RE; `--fixed-value`), `find -name '*.c'`, `rg -g` |
| `format_string` | `%`-directives or strftime | `curl -w <format>`, `date [+output_fmt]`, `find -printf`, `ls -D format` |
| `config_file` | parses as a named kind (§5.3) | `ssh -F configfile`, `curl -K <file>`, `git config --file` |
| `key_value` (add) | `k=v` / `k:v` | `env NAME=VALUE`, docker `--add-host host:ip` |
| `identity` (add) | object in the program's domain | `git commit -C <commit>`, `-S<keyid>` |
| `data` | opaque text; `@`/`-` may mean file/stdin | `curl -d <data>` (`@file`), `git commit -m <message>` |
| `signal` (add) | name or number | `kill -TERM`, `timeout -s KILL` |
| `unknown` | no basis | 37 of curl's 148 placeholders |

`(add)` = not in v3.1 §32.5 (§5.8). Union kinds are real: `curl -b <data|filename>`. Embedded
grammars (`cargo --config <KEY=VALUE|PATH>`, `ssh -o option`) belong in a `value_grammar` field,
not a kind.

### 5.3 `Q5.c` — Config kinds are parameterised

`ssh [-F configfile]` is an `ssh_config(5)` file; `curl -K, --config <file>` a curlrc
(line-oriented `option = value`, default `~/.curlrc`, disabled by `-q/--disable`); `git config
--type=<type>` canonicalises as `bool|int|bool-or-int|path|expiry-date|color` and `--file` names
a gitconfig; `docker --config string` is a *directory* holding `config.json`; `cargo --config
<KEY=VALUE|PATH>` is a TOML fragment or a TOML path. Kinds seen outside options: systemd units
(INI dialect), `~/.gitconfig`, `~/.npmrc`.

| Config kind | Syntax | Schema |
|---|---|---|
| `ssh_config` | `Keyword value`, `Host` blocks, `Include` | man page only, no machine schema |
| `curlrc` | `option = value` | none |
| `gitconfig` | INI-like, per-key types | git `--type=` coercion |
| `toml`/`yaml`/`json` | format | JSON Schema (SchemaStore), format validators |
| `ini`/`dotenv`/`plist` | format | none / none / DTD |

Encode as `config_file{format, schema_ref?, path_default?, validator}` — `format` is the parser,
`validator` the program's own check (`git config --type`, `cfv check`, `confv --schema`).

### 5.4 `Q5.d` — How the syntax parses

Argv synthesis depends on the parser, so the record carries a per-program grammar.
`value_syntax: separate` → `--output FILE`; `stuck` → `--output=FILE`/`-oFILE`; arity `0..1`
*must* be stuck (glibc: `optional_argument` "must be written directly after the long option name,
separated by `=`"). Measured: `git commit -h` (68 lines) prints 35 `--[no-]x` forms, 4
`--opt=<val>`, 2 `[=…]` optional-argument forms, 10 `|` alternatives; `curl --help all` has 8
option *names* beginning `--no` (`--noproxy`, `--no-buffer`, `--no-clobber`, …), none a negation, and one `…`.

| Rule | Source | Field |
|---|---|---|
| short bundling `-abc` | POSIX 12.2, glibc, git, getopt(1) (last letter may take an argument) | `invocation.bundling` |
| short stuck value `-p22` | git, glibc; `Fl x Ns Ar` in mdoc | `value_syntax: stuck` |
| long `--opt=val` and `--opt val` | `getopt_long`, git | `value_syntax: either` |
| `--` ends options | Guideline 10; `git commit [--] [<pathspec>...]` | `invocation.end_of_options` |
| `--no-x` negation | git, dialog, typed flags | `options[].negatable` |
| unambiguous abbreviation | `getopt_long`, git (ambiguous = error) | `invocation.long_abbrev` |
| options after operands | GNU permutes, POSIX stops at first operand, docopt `options_first` | `invocation.order` |
| `-` is a file name | glibc, arg_parser, click `allow_dash` | `accepts_stdin_sentinel` |

### 5.5 `Q5.e` — How help conveys kind, and how reliably

| Family | Carrier | Measured example | Kind explicit? |
|---|---|---|---|
| git parse-options | semantic placeholder | `<file>`, `<mode>`, `<commit>`, `<pathspec>`, `[<keyid>]` | role yes, type no |
| curl | placeholder + grammar | `<data\|filename>`, `<[protocol://]host[:port]>`, `<seconds>` | role and grammar |
| cobra/pflag (docker, kubectl, gh) | Go type word | `docker run --help`: 76 type words (list 31, string 26, int 10, map 4, duration 4, uint16 1), **0** `<...>` | type only |
| clap | `<VALUE>` + `[possible values:]` + `[default:]` | `cargo --color <WHEN>  Coloring [possible values: auto, always, never]` | choices yes |
| argparse/typer | uppercase `METAVAR`; typer 2026 prints `<str>`, `<a\|b>` | `--query QUERY` | weak, drifting |
| BSD man(7) SYNOPSIS | placeholder + nested grammar | `ssh [-F configfile] [-p port] [-o option]`; `date [-v[+\|-]val[y\|m\|w\|d\|H\|M\|S]] [+output_fmt]` | role yes |

Keyword classification of `curl --help all` (269 lines, 267 option lines, 148 placeholders): file
27, identity 26, number 14, enum 13, data 13, list 8, dir 6, url 4, unclassified 37 — three in four
carry a nameable kind, and curl is the best case; for docker the classifier would find nothing.
mdoc arity density (300 random `man1`, 124 SYNOPSIS, 104 mdoc): `.Op Fl` 693, `.Op Fl x Ar` 227,
`.Op Ar` 364, `.Ar …` 29, `|` 73, `.Oo` 18, `.Cm` 10. So: **syntax structural, kind lexical.**

### 5.6 `Q5.f` — The schema ecosystem

| Format | Arity | Kind | Notes |
|---|---|---|---|
| POSIX SYNOPSIS | `[]`, `\|`, `...` | names only | standard for all POSIX utilities |
| mdoc / man(7) | `Op`, `Oo`, `.Ar ...`, `\|` | `.Ar` word, `.Cm` keyword | 104/124 SYNOPSIS blocks mdoc |
| carapace-spec | `= * ? !`, `nargs` int, `default` | only via completion actions (`$files`, `$directories`, `$list`) | 1,005 completers (`carapace --list`); schema dumped on host |
| zsh `_arguments` | spec strings `(excl)opt[desc]:msg:action` | action functions | `_git` 8,503 lines, 170 spec strings; 1,203 functions installed |
| bash / fish completions | manual / `-r`, `-x` | action lists | descriptive, not typed |
| docopt / help2man | grammar in the usage string | `[default: x]` | parser generator / derivation proof |
| clap/cobra/click/argparse | `num_args`, `ArgAction`, `nargs` | `value_parser!(T)`, `PathType{exists,file_okay,dir_okay,...}`, `choices` | exact, in-process only |
| CLI Schema v1 / OpenCLI | `type: array`, `role` | JSON-Schema primitives only; roles incl. `dryRun` | `__schema` or sidecar; OpenCLI generators for cobra/clap |
| MCP `inputSchema` / JSON Schema | `array` | no OS semantics (no file, port, duration); `format` annotation-only | required on every tool; 288/288 in a 14-server sample (2026-08-05) |

1,005 carapace completers vs 1,265 system + 886 Homebrew names (pilot): a large minority by
name, and `--list` is metadata only. These formats are *encoding and discovery*, never semantics.

### 5.7 `Q5.g` — The argument block, as it fits v3.1 §32.4

v3.1 §32.4 fixes the record's groups; this is the argument-level detail it leaves implicit. One
record per callable node (program root or subcommand); it supersets v3.0 §8.6 and §11.4 and drops
nothing from §32.4. Fields marked **new** are the delta of §5.8.

```
ProgramSpec.args[] / .options[] {                     # inside §32.4 "Arguments"
  name, form: flag|positional, position,
  arity: 0|1|0..1|k|n, multiple: bool, action: flag|set|append|count,   # new: 0..1, action
  kind: ArgKind, type: <§8.6 type>, accept{}, default, required,
  value_syntax: separate|stuck|either,                # new; required when arity=0..1
  value_grammar, exclusive_with[], implies[],         # new
  negatable, env_fallback, gate: tty|stdin|root,      # new
  effect{...EffectSignature}, help, source, confidence }
ProgramSpec.invocation {                              # new, per program
  order, bundling, end_of_options, long_abbrev, negation_prefix,
  options_position, options_stop_at_first_operand, dash_is_stdin }
ProgramSpec.sources[] { field, tier: seed|framework|carapace|completion|man|help|model,
                        ref, version, date, confidence }   # new: tier
```

- Confidence follows the tier: seed/framework 0.95, carapace/completion 0.85, man mdoc 0.8, help
  0.7, model 0.4; a kind from a placeholder word alone ≤ 0.6 until a probe confirms it.
- `kind` is required only when arity ≥ 1; `type` is what the §8.6 validator executes; `accept{}`
  carries refinements a type cannot (`min`, `max`, `must_exist`, `device_class`, `in_set`).
- `subcommands[]` and `path: [git, remote, add]` are R-PROG-6's (2-R20).

**`ls`** (macOS 27.3.1, `/bin/ls`, man dated 2020-08-31):

```yaml
name: ls; path: /bin/ls
summary: List directory contents.
usage_lines: ["ls [-@ABCFGHILOPRSTUWabcdefghiklmnopqrstuvwxy1%,] [--color=when] [-D format] [file ...]"]
invocation: {order: options_before_operands, bundling: true, end_of_options: "--"}
args: [{name: file, position: "0..n", arity: n, kind: path, type: ExistingPath{any}, default: "."}]
options:
  - {name: long, short: [l], arity: 0, action: flag, effect: {read_path: true}}
  - {name: color, arity: 1, kind: enum, type: "Enum(always|auto|never)", value_syntax: stuck, default: auto}
  - {name: D, short: [D], arity: 1, kind: format_string, type: Str, value_syntax: separate}
  - {name: "@", short: ["@"], arity: 0, effect: {read_path: true}}
env: [{name: BLOCKSIZE, role: config, kind: size}, {name: LSCOLORS, role: config, kind: data}]
output: {stdout_format: text-tty-varied, exit_codes: [0,1,2], writes_tty: true}
```

**`curl` config + kinds** (`curl --help all`, 2026-12-23):

```yaml
options:
  - {name: config, short: [K], arity: 1, kind: config_file{format: curlrc}, type: ExistingPath{file},
     default: "~/.curlrc", negates: "-q/--disable", help: "Read config from a file"}
  - {name: max-time, short: [m], arity: 1, kind: duration, type: Duration, value_syntax: either}
  - {name: proxy, short: [x], arity: 1, kind: host_port, value_grammar: "[protocol://]host[:port]"}
  - {name: write-out, short: [w], arity: 1, kind: format_string, help: "…%{json} allowed"}
  - {name: cookie, short: [b], arity: 1, kind: OneOf<data,file>, value_grammar: "data|filename|@file"}
```

**`git commit`** (git 2.54.0, `git commit -h`):

```yaml
name: commit; path: [git, commit]          # dashed: git-commit on the exec path
usage_lines: ["git commit [-a | --interactive | --patch] … [-F <file> | -m <msg>] [--] [<pathspec>...]"]
invocation: {options_position: after-subcommand, end_of_options: "--", bundling: true, negation_prefix: "no-"}
options:
  - {name: message, short: [m], arity: 1, kind: data, multiple: true, action: append, value_syntax: separate}
  - {name: file, short: [F], arity: 1, kind: file, type: ExistingPath{file}, exclusive_with: [message]}
  - {name: cleanup, arity: 1, kind: enum, type: "Enum(default|strip|whitespace|verbatim|scissors)"}
  - {name: trailer, arity: 1, kind: key_value, multiple: true, action: append, value_grammar: "<token>(=|:)<value>"}
  - {name: gpg-sign, short: [S], arity: "0..1", kind: identity, value_syntax: stuck, negatable: true}
  - {name: quiet, short: [q], arity: 0, negatable: true}
args: [{name: pathspec, arity: n, kind: path_list, type: List<ExistingPath{any}>}]
```

### 5.8 The delta against v3.1 §32.4–§32.5

| Field / kind | In v3.1 | Delta | Basis |
|---|---|---|---|
| `arity` | `Nullary \| One \| Many` | add `0..1` | `-S[<keyid>]`; `optional_argument`; carapace `?` |
| `multiple` | bool | add `action: flag\|set\|append\|count` | clap `ArgAction`; `-v -v -v` vs `-m a -m b` |
| `value_syntax` | absent | add `separate\|stuck\|either` | glibc; git; mdoc `Ns` |
| `exclusive_with`, `implies` | absent | add | `-F` vs `-m`; carapace `exclusiveflags` |
| `invocation{}` | absent | add | §5.4 |
| `sources[].tier` | `source`+`confidence` | add tier ladder | carapace vs placeholder measurement |
| `signal`, `host_port`, `key_value`, `identity`, `list_value` | absent | add kinds | §5.2 |
| `config_file.schema_ref`, `.validator` | `format` only | add | §5.3 |
| `mode`, `date_time`, `encoding`, `source_file`, `user`, `group` | present | keep (omitted from §5.2's table) | `chmod 644`, `date`, `iconv -f` |
| `value_grammar` | — | field, not a kind | `cargo --config <KEY=VALUE\|PATH>` |

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | Placeholder→kind on real help | regex over 148 `<...>` in `curl --help all` | 111 classified, 37 not (75 %) | kind is a hint | `PROG-r5-probes.json` |
| 2 | Same on cobra help | `docker run --help` | 0 placeholders, 76 type words | classifier must be framework-aware | same |
| 3 | mdoc arity markers | 300 `man1` pages | 104 mdoc SYNOPSIS; 693 `.Op Fl`, 227 `Op Fl x Ar` | arity structurally recoverable | same |
| 4 | carapace spec schema | `carapace --schema` | JSON Schema 2020-12: `flags{description,nargs,default}`, `parsing`, `exclusiveflags`, `commands[]`; **no kind** | supplies arity/description, kind from actions | same |
| 5 | zsh completion as source | read `_git` | 8,503 lines, 170 spec strings, per-command blocks | rich, hard to parse; secondary | `/usr/share/zsh` |
| 6 | Hand-built records | `ls`, `git commit` | expressible with no type outside §8.6 | schema sufficient | §5.7 |

## 7. Observations

1. **Kinds and negation are not portable**: macOS `ls -I` is "do not set `-A`", not GNU's "ignore
   pattern"; curl has eight option *names* starting `--no` (`--noproxy`, `--no-clobber`, …), none a negation. Imports key on
   path+version; `negatable` is explicit.
2. **"No arguments prints help" is a false positive** (`dialog(1)`); help detection needs the exit
   status and the invocation (pilot 2: ~35 % of positional probes yield usage errors).
3. **Optional arguments are the highest-risk arity**: legal only attached, so `--gpg-sign keyid`
   silently changes meaning; `value_syntax` must be mandatory there.
4. **`arity` alone cannot drive synthesis**: without `action`, `-v -v -v` and `--trailer a
   --trailer b` are indistinguishable.
5. **OpenAPI-for-CLI exists twice and is young** (OpenCLI, CLI Schema v1), both without OS kinds;
   import where a program emits `__schema`, do not adopt their kind model.
6. **Framework-generated help is a rendering**: prefer `__complete`, `--schema`,
   `--list-commands` when offered.

## 8. Suggestions

1. **S1 — Four arity axes** (<1 h) — §8.6 `{arity: 0|1|0..1|k|n, multiple, action, value_syntax}`;
   §32.5 `Arity` gains `Optional`.
2. **S2 — Amend §32.5's kind list, do not replace it** (<1 h) — add the five kinds; keep the 24;
   `config_file` gains `schema_ref`/`validator`; `value_grammar` as a field.
3. **S3 — `sources[].tier` per field** (days) — so a model's kind cannot outrank carapace or
   framework metadata.
4. **S4 — `invocation{}` per program** (days) — §15 reads `value_syntax` from here; validate the
   defaults on ~30 programs (POSIX vs GNU vs cobra vs git).
5. **S5 — Placeholder words are hints** (days) — `kind_source: placeholder`, confidence ≤ 0.6; a
   tier-2 probe (invalid value → error text) may promote it.
6. **S6 — `validator` on config-typed options** (<1 h) — feeds R-PROG-10's pre-flight check.
7. **S7 — Do not import JSON-Schema `format` as a kind** (<1 h) — Annex P: external formats are
   encoding/discovery; semantics stay in §32.5/§8.6.

## 9. Summary

- Arity is `arity × multiple × action`; three-value arity is insufficient.
- Kinds: the 24 of §32.5 + `signal`, `host_port`, `key_value`, `identity`, `list_value`;
  `config_file{format, schema_ref, validator}`; acceptance is a predicate on the kind.
- Syntax per program (bundling, stuck vs separate, `--`, `--no-`, abbreviation, optional-arg
  attachment) decides how argv is synthesized.
- Arity/optionality/repetition are structural in mdoc and framework metadata; kind is lexical,
  ~75 % recoverable from the best help text, 0 % from cobra help without a type table.
- carapace-spec: 1,005 completers, nargs/default, no kind; completions carry kind as actions;
  clap/click/argparse exact but in-process; CLI Schema and OpenCLI JSON-Schema-ish, no OS kinds.

## 10. Conclusion

Adopt the `ProgramSpec` argument block of §5.7 — four-axis arity, the extended kind list with
parameterised config kinds, a per-program `invocation` grammar, source tiers — as an amendment to
v3.1 §32.4–§32.5. Adopt no external kind vocabulary: carapace, MCP and JSON Schema lack OS
semantics, and carapace's only kind carrier (the completion action) is a hint. Confidence high on
the schema. The open item is the acceptance-criteria probe (S5), which needs an error-message
corpus (R-PROG-7) to lift kind from 0.6 to 0.9. What would change this: a measurement that a
constrained model recovers kind at ≥ 0.9 from placeholder words alone, making the probe optional.

## 11. Sources

Primary — POSIX.1-2024 XBD §12 (2024 edition); `getopt(1)`/`getopt_long(3)` (man7.org; glibc 2.44
manual); git `api-parse-options` (git-scm.com/docs); `mdoc(7)` (mandoc.bsd.lv, 2021-07-29),
`style/synopsis` (2015-09-08), `intro/synopsis_util` (read 2026-12-23), `style/arguments`;
`ssh(1)`, `ls(1)`, `date(1)` on the host; carapace-spec docs + `carapace --schema` (host);
clap `_derive`/`value_parser` (4.6.x); click `PathType` (8.6); argparse 3.15.3; Typer PR #1863
(merged 2026-07-15); docopt.org; help2man docs; MCP 2026-07-28 tools + SEP-2106 (2026-01-06);
CLI Schema v1 (draft 2026-05); OpenCLI 1.0.0-alpha.16; `git-config` (`--type`); mandible-extract
0.9.2 (docs.rs, tiered help-grammar pipeline); config-file-validator, confv.
Secondary — DeepWiki minimist types; golinuxcloud getopts; msiism "four canonical documents"
(2019-03-10); SumGuy carapace review.

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §8.6 `@switches` | arity `{0,1,0..1,k,n}` + `multiple` + `action` + `value_syntax`; `config_file{format,schema_ref}` |
| spec §32.5 | `Arity` +`Optional`; `ArgKind` +5; `value_grammar`; `sources[].tier` |
| spec §32.4 / §11.4 | `invocation{}` on the record and the tool card |
| spec Annex P | the delta table (§5.8) and the three example records |
| roadmap R-PROG-5 | resolved; R-PROG-7 tests kind recovery from placeholder words (0.6 prior) |
| register / D30 | carapace for arity/description/exclusion; kind only from completion actions |
