---
id: "SR-04"
type: "sr"
title: "Heredoc / string-input (draft \u00b7 open; revised proposal) (2026-12-28)"
status: "folded"
since: "v3.9"
---

**Owner's words (first).** "supportive, semi-compatible availability of the heredocing — this
construct has been learned and perhaps expected … the print construct in fish [is] convenient but I
have rarely used it."

**Owner's words (revision, 2026-12-28).** "I don't like the closing delimiter — we should be
compatible with the input notation and semantics we have defined; there should be possible inputting
from string and from file, and also the luxurious conveniences of variable expansion if and where
they make sense to do so, and what implications may this introduce that we haven't foreseen."

**Revised proposal — no closing delimiter; input is a typed value or a file.**

1. *From file*: `cmd < path` (path-typed; §19.3 containment and read grants apply).
2. *From string*: `cmd <<< expr` — here-string: the value is fed to stdin. A **string literal in the
   language** is the body: `"..."` (single line, interpolating) or the new **triple-quoted
   multiline string** `"""…"""` (interpolating, common-indent stripped); **raw** form `r"""…"""`
   (no interpolation, no escapes). No `EOF` sentinel — the string's own delimiters close it (the
   language's string notation, LP-1).
3. *From the pipeline*: `text |> cmd` — the value becomes stdin per §7.6 ("lines for a list, the
   serialised form for a map/table, raw bytes for bytes"); a string becomes its bytes.
4. *Expansion*: the existing string interpolation `{expr}` (§8.2, fish-style) is the variable
   expansion; literal braces escaped `\{` `\}` or use a raw string. No `$VAR`, no `$( )`, no
   globbing or word splitting — commands are argv-only, no shell (§7.6 Safety).
5. `<<` (POSIX heredoc) is **not** in the language; a pasted `<<EOF … EOF` is a syntax error.
   `<<<` is the only here-form; `<` the only file redirect; `|>` the value flow.

**Implications to pin in the fold.**
- **Trailing newline**: `<<<` appends exactly one newline if the text does not end with one (bash/ksh
  here-string rule, so `wc -l` counts right); a string piped with `|>` is fed its exact bytes; a
  `"""…"""` literal is exactly its content after dedent.
- **Indentation**: `"""…"""` strips the common leading whitespace (the column of the closing `"""`
  is the reference); `r"""…"""` keeps everything literally (no dedent) — shell `<<-` is the weak
  form of this; no tab-only rule.
- **Brace collisions**: JSON/code in an interpolating body needs `\{` `\}`; raw string is the easy
  path for payloads.
- **Delimiter inside content**: `"""` inside content is escaped `\"\"\"`; raw strings accept a run
  of quotes (`r""""` etc.) if needed.
- **Escapes**: in interpolating strings `\n \t \\ \" \{ \}`; in raw strings none (except the
  closing delimiter).
- **Expansion is typed**: `{expr}` evaluates to a value and is serialised by the string's Display
  (string, number, bool, list → per §7.6); a value with no text form is `E_TYPE`.
- **Safety**: interpolated data reaches stdin only, never argv (§7.6); a command that consumes
  stdin as code (`sh <<< …`) is the caller's own choice and the exec grant stays on argv.
- **Caps**: `exec.max_output` bounds captured stdout; add a matching input cap (e.g.
  `exec.max_input`, default the same) and `E_BUDGET`/`E_LIMIT` when exceeded; UTF-8 for text,
  `Bytes` may carry NUL.
- **Shell porting gotcha**: `$VAR` and `$( )` are literal text — users write `{env.VAR}` and `|>`
  instead; documented as an L2 difference.
- **Grammar**: add `triple_string` / `raw_string` to §8.2 (`string := short | triple | raw`); the
  heredoc form `<<DELIM` is explicitly not in the grammar.

**Owner's second revision (2026-12-28).** "the `"""` shall be backticks ``` ``` ``` to conform with
markdown code sections! that is a good hint … the `<`, `<<`, `<<<` differentiation [is] one input,
`<<` append, `<<<` herestring? `<<<` [with] ``` ``` ``` heredoc-like multi string — is this the
idea?"

**Clarification (parent, 2026-12-28).** Append belongs to outputs, not inputs: `>>` (stdout),
`!>>` (stderr), `:>>` (both) are already agreed. In shells `<<` is the heredoc *start* (a marker,
not append); with the closing delimiter gone there is no `<<`. The arrow map stays minimal:
**input** `<` (file) and `<<<` (text: any string expression, inline or fenced); **output** `>`
(file), `>>` (append), `!>`/`!>>` (stderr), `:>`/`:>>` (both). Fenced multi-line string:

    cmd <<< ```\n{lines}\n```

Fenced strings are the language's multi-line string literal (Markdown fence): closing fence alone on
its line; a fence longer than any backtick run inside is allowed (Markdown rule); common indent
stripped; interpolating `{expr}` by default (like `"…"` and like an unquoted shell heredoc), raw
`r``` … ``` ` for literal (like the quoted delimiter); `<<<` adds the trailing newline per § (above).

**Owner's devil's-advocate question (2026-12-28).** "why not `<<`, then the `<<< ``` ``` notation
appears slightly exaggerated — could we simplify with alternative options to consider? and also
maybe somehow account for and accommodate the `'string'` `"string"` parts — all these syntactics and
semantics shall be clarified somewhere here already to take them into account."

**Text-input operator — options (parent, 2026-12-28).**

| option | spelling | pro | con |
|---|---|---|---|
| **A** — no here-operator | `"text" \|> cmd`, ```` ```…``` \|> cmd ````, `< path` | zero new syntax; one flow operator (LP-1); strings are values; value→stdin already §7.6 | shell users looking for `<<<` don't find it |
| **B** — `<<<` | `cmd <<< "text"`, `cmd <<< ```…``` ` | bash/zsh/ksh here-string exactly; reads "here, a string" | `<<<` + fence heavy; a second way to send text besides `\|>` |
| **C** — `<<` | `cmd << "text"`, `cmd << ```…``` ` | two chars, free symbol | shell muscle memory: `<<` starts a heredoc, and `cmd << "text"` in bash means delimiter `text`; misleading |
| D — named argument | `cmd(stdin = "text")` | no operator | verbose; `exec` already has `stdin_path` |

`<<` is not recommended (C); A is the minimal recommendation; B is the familiar-token alternative.

**String family to be settled with SR-04.**

| form | interpolation | escapes | shape |
|---|---|---|---|
| `"…"` | yes `{expr}` (§8.2 fish-style) | `\n \t \\ \" \{ \}` | existing short string — single line (newline inside = error) |
| `r"…"` | no | none | literal string |
| ```` ```…``` ```` | yes | same as above | fenced multi-line (Markdown fence; longer fence if content has backticks; common indent stripped) |
| ```` r```…``` ```` | no | none | raw fenced multi-line |
| `'…'` | — | — | **not a string**: the glob literal `'*.md'`, a Query (D-3, §8.2) — kept as is unless the owner wants fish-style single-quoted literal strings, in which case the glob form must move |

**Untangling — feature first (parent, 2026-12-28).** Owner: "let's untangle, but also unify and
consider how all that fits in the current architecture and if and how many of those are already
supported natively without language reconstruction … the string, multistring is the feature we may
want to keep rather than the whole heredoc constructs … focus on features to be used … the input
notation `<` in general, I kind of liked it, the prime construct … similar in how we output".

*Native already (no language reconstruction)*: `|>` flow with value→stdin (§7.6: "the piped value
becomes stdin: lines for a list, the serialised form for a map/table, raw bytes for bytes" — a Str
is its UTF-8 bytes); typed argv (`bin.grep(pat)`, switch schemas §8.6); `exec` tool `stdin_path`
(§17.2); L2 lists `< file` redirection (§8.7 table); output redirects (`>`, `>>`) per SR-02.

*Needs accounting*: (1) **multiline string** — a string value may span lines (grammar §8.2 + REPL /
CLI continuation like Python; closing fence ends it); (2) `<` as the **prime input construct**
(file → stdin; `< path`, path-typed, §19.3 containment), uniform with `>`; (3) §7.6 one line: a Str
value piped becomes its UTF-8 bytes; (4) no heredoc, no here-string operator (`<<`, `<<<` dropped):
text input is `|>` from a string value; (5) string family: `"…"` interpolating, fenced ``` ``` ```
multiline interpolating (dedent), `r`-prefix raw forms; `'…'` is the glob literal (D-3).

**Owner's agreement (2026-12-28).** "I agree with all that — it was the multiline fence that was
missing in principle, and I do like all your previous message; this is the kind of simplicity I was
looking for."

**Locked.** (1) **Multiline string literal** — backtick fence ``` ``` ``` (Markdown shape; longer
fence if content has backticks; common indent stripped; `{expr}` interpolation; `r```…``` ` raw).
(2) **REPL/CLI continuation**: an open fence keeps reading (Python-like) until the closing fence;
works in the REPL, scripts and `codex run`. (3) **String → stdin** is `|>` (native §7.6: a `Str`
piped becomes its UTF-8 bytes — one line to add); `"…"` and fenced strings alike. (4) **`<` is the
prime input construct**: `< path` file → stdin (path-typed, containment), mirroring `> `. (5) No
heredoc, no here-string: `<<`, `<<<` dropped. (6) String family: `"…"` interpolating single line,
fenced = multiline interpolating, `r`-prefix = raw, `'…'` = glob literal (D-3).

**Status.** folded in v3.9 (§8.2 fenced string; §8.3; §7.6 Str→stdin; REPL/CLI continuation in §8.2).

---
