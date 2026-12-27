# 23 — ProgramCard: expression protocol (v1.1)

| Field | Value |
|---|---|
| **Status** | working paper for the owner's confirmation; schema v1.2 and one worked example attached; no model run in this step (`NFR81`) |
| **v1.1 (additive)** | `config_files[]` (§2.14) and `env_vars[]` (§2.15): the operational surface — configuration files/directories the program reads or expects, and the environment variables it honours, each with a description. Deterministic only (2-R41); `schema_version` stays 1.x, unknown keys remain allowed everywhere |
| **v1.2 (additive, 2-R74)** | `subcommands[]` (§2.16): one record per captured sub-command node — `name`, `short`, `options[]` in the §2.7 option shape, `depth`, `parent`, `source`, `provenance` — as an envelope field; cards without a capture keep `subcommands: []`. Schema 1.2 (1.0/1.1 cards still validate); `coverage.subhelp` carries the node counts; G5 is a per-node check |
| **Feeds** | spec §32.3–§32.7 (sources, `ProgramSpec`, argument model, harvest steps), §32.8 (model ladder), Annex Q/R (D154, D159–D161, D165, D167, NFR79–NFR81), protocol `22` (dataset) |
| **Basis** | `2-R25` (60-doc model eval), `2-R26` (150-doc eval, preamble ablation, grammar experiments), `2-R27` (2B characterisation), `2-R28` (source-yield census: completions 1,583 files / 1,422 programs / 23,613 names / 8,550 descs; mandoc 44,791 pages, 34 % of option tokens inside OPTIONS; whatis floor; strings precision) |
| **Artifacts** | `schemas/program-card.schema.json` (JSON Schema 2020-12, v1); `schemas/examples/macos-27.3-sort.card.json` (worked example from the macOS snapshot); `harvest/build_card_example.py` (the deterministic builder used for that example) |
| **Not in this step** | cross-family consensus (hook `C-consensus`), the model-written description prototype (hook `D-description`), adapter go/no-go (hook `E-adapter`); no LLM was run |

## 1. What a ProgramCard is

A **ProgramCard** is the canonical expression of one program's surface, produced from the frozen
dataset of protocol `22` by the pipeline below and consumed by graph materialisation (§5). One
card exists per `(family snapshot, program)`. It is **not** a monolithic document: each field is
its own record with its own provenance, and `card.json` is the merged **view** of those records
(§3).

The fields are the owner's list, with the owner's names:

| Field | Answers | Value shape (short) |
|---|---|---|
| `program` | identity of the binary in the snapshot | name, family, snapshot, paths, owner, binary sha256 … |
| `synopsis` | what it is, in 1–3 sentences | `{text, sentences[]}` |
| `description` | what it fully is (400–1000 words) | `{text, sentences[]}` (extractive floor, span-backed) |
| `description_synth` | model-written description, separately labelled | `{text, sentences[], gate}` |
| `usage` | what it is used for and how | `{text, invocations[]}` |
| `inputs` | what it needs and what is assumed | `[{name, description, kind, required, assumed, …}]` |
| `outputs` | what it produces | `[{name, description, kind, destination, …}]` |
| `options[]` | every option, its forms, meaning, value | `[{forms[], setting, arity, label, description, value?, provenance}]` |
| `positionals[]` | operands and their role | `[{name, label, description, kind, required, arity, order, input_variables, output_variables}]` |
| `outcome` | expected result of running it | `{extensible: true, text, exit_status, effects[]}` |
| `references[]` | other cards (SEE ALSO) | `[{name, section, resolved, target}]` |
| `coverage` | which doc kinds exist | `{man, help, subhelp, completions, info, docdir, whatis, pkgdesc}` |
| `config_files[]` (additive, v1.1) | which configuration files/directories it reads or expects | `[{path, kind, role, format, description, access, provenance, confidence}]` |
| `env_vars[]` (additive, v1.1) | which environment variables it honours | `[{name, description, kind, default, values, required, related_option, provenance, confidence}]` |
| `disagreements[]` (additive) | where sources disagree | `[{field, item, sources[], note, resolution}]` |
| `undocumented_candidates[]` (additive, D167) | strings cross-check only | low confidence, never a card option |

Every field is an **envelope**: `{"value": …, "provenance": {…}}`. List items (`options[]`,
`positionals[]`, `inputs[]`, `outputs[]`, `references[]`) carry their own `provenance` because they
are independently derived/merged; option subfields may carry `field_provenance` overrides
(`label`, `forms`, `description`, `value`).

Mapping to spec §32.4 `ProgramSpec`: `options[]` + `positionals[]` are the `args[]`/`options[]`
group with the owner's richer labels; `inputs[]`/`outputs[]` are `uses` and `outputs`; `outcome` is
`outputs.exit_codes` + `outputs.effects`; the card is materialised as cells
`bin.<name>.spec.<field>` (§5). The card adds the linguistic `label`, value slots and the
per-field derivation DAG that `ProgramSpec` left implicit.

## 2. The fields, in full

### 2.1 `program` (identity)

From `programs/<name>/meta.json` and the man `.Dd`: `name`, `family`, `snapshot`, `paths[]`,
`real_path`, `kind` (macho/elf/script/shim/multicall), `class`, `owner`, `version`, `added_for_docs`,
`in_path`, `binary_sha256`, `man_date`. Method `parsed`.

### 2.2 `synopsis` — 1–3 sentences, descriptive

`value = {text, sentences: [{text, sources[]}]}`, **1–3 sentences** (schema `minItems 1, maxItems 3`),
each sentence backed by at least one source span. Source order: package Summary / whatis one-line
/ man NAME `.Nd` / first DESCRIPTION sentence / first help prose line. Deterministic; no model is
needed where any of the measured channels hits (§4.3). Example: macOS `sort` — NAME line plus the
first DESCRIPTION sentence. A help capture that is a probe failure message is never a source
(§4.2, 2-R76): the field stays empty `pending` when no clean channel hits.

### 2.3 `description` — 400–1000 words, the extractive floor

`value = {text, sentences: [{text, sources[]}]}`. **400–1000 words depending on complexity**, must
fully describe the program. The floor is **extractive and span-backed**: sentences are taken
verbatim (or sentence-selected deterministically) from the documentation, and every sentence carries
its source `{file, sha256, span}`. No paraphrase enters this field. The builder selects from
DESCRIPTION, option prose, operands, ENVIRONMENT, FILES, EXIT STATUS and NOTES until the floor is
reached; the word-count target for a program of `n` documentation bytes is still a rule to confirm
(open question 1). Acceptance: 400 ≤ words ≤ 1000, every sentence has a source span whose text
contains it, and `text` equals the join of `sentences[].text`.

### 2.4 `description_synth` — model-written, separately labelled

`value = {text, sentences: [{text, supported, support[]}], gate: {sentence_support, passed,
unsupported_sentences}}`. Written by the 2B model (stage 3), always in a **separate field** —
it never replaces `description` and is never presented as a quote. It is **gated by sentence
support**: every sentence must be supported by a source span in the bundled documents; a sentence
with no support is dropped (or the whole synth rejected) and the ratio is recorded in `gate`. This
step leaves it as a placeholder (`text: null`, `method: "pending"`) because no model run was made
in this task; the prototype is hook `D-description`.

### 2.5 `usage` — what it is used for and how

`value = {text, invocations?: [{argv, purpose, sources[]}]}`. Prose from SYNOPSIS + DESCRIPTION; the
`invocations[]` list is the SYNOPSIS grammar's output (one entry per `Nm` form, with placeholders
kept). Method `deduced`/`extracted`, sources span SYNOPSIS and the sentences used.

### 2.6 `inputs` / `outputs`

Arrays of items:

`{name, label?, description, kind, required, assumed, default?, destination?, provenance}`

- `name` is the **variable name** used elsewhere (positionals reference it in
  `input_variables`/`output_variables`): `input-file`, `standard-input`, `TMPDIR`, `output-file`,
  `temporary-files`.
- `assumed: true` marks inputs assumed present without being named on the command line (standard
  input, environment variables, default temp directory). `required` says whether the run needs it.
- `kind` uses the value-kind enum (§2.7.3); `destination` for outputs is `stdout | stderr | file |
  dir | exit-status | other`.
- `description` is self-explanatory: what the input is, and what is assumed about it (e.g. "If no
  file operands are specified, or if a file operand is `-`, the standard input is used.").

### 2.7 `options[]`

Each item:

| Key | Rule |
|---|---|
| `id` | stable `opt:<program>:<primary form>` (first documented spelling) |
| `forms[]` | the accepted forms: `{form, style: short|long, attachment: none|separate|attached|optional}`. An inline-value alias is kept verbatim with `literal_value` (e.g. `--sort=general-numeric`), and a combined alias form in the same record (e.g. `-c`, `-C`, `--check`). |
| `setting` | owner enum: `flag` (no value) \| `--arg=V` (attached with `=`) \| `--arg V` (separate word) \| `optional-arg` (`--check[=MODE]`). When a short form takes a separate value and the long form an attached one (`-o FILE`, `--output=FILE`), per-form `attachment` records both and `setting` names the long form's method. |
| `arity` | `nullary` \| `one` \| `optional` \| `many` |
| `label` | expanded linguistic variable name, **kebab-case**, unique within the card: `-v/--verbose → verbose`; `-c/--config → configuration-file`; `--load-path [pathname] → loaded-directory`. Where nothing better can be inferred, reuse the argument's own name (lowercased long form, or the short letter/table entry). The mapping table is versioned (`label-map-v1`); labels are stable — a rename is a new mapping version, not an in-place edit. |
| `description` | 1–3 sentences, prose, span-backed |
| `value` | when it takes a value: `{name, description, kind, enum_values?, constraints?}` — `name` is the variable name used as the filler slot (`output-file`, `buffer-size`, `directory`, `field-range`, `separator-character`, `file-count`, `compressor-program`, `seed-file`, `file-list-file`); `description` is 1–3 sentences of content and constraints; `kind` ∈ `file | dir | path | url | ip | port | socket | device | data | text | enum | regexp | number | time | other`. |
| `repeatable` | optional boolean, set where the document says so (`-k` may be specified multiple times) |
| `provenance` | record provenance; `field_provenance` gives the per-subfield method (`forms` parsed, `label` deduced, `description` extracted, `value` deduced) |

The **set of accepted forms** is deliberately a set of objects, not strings, because the same option
can accept a short flag, a long flag, a combined `-C` spelling and an `=VALUE` form with different
attachment (`-c`, `-C`, `--check`, `--check=silent|quiet` in the worked example).

### 2.8 `positionals[]` — operands

`{name, label, description, kind, required, arity, order, input_variables[], output_variables[],
provenance}`. `order` is 1-based position on the command line; `arity` is `one|optional|many`;
`input_variables`/`output_variables` are the **corresponding variable names** from `inputs[]` /
`outputs[]` (`[]` when the operand is neither).

The `tar [folder] file` case: `positionals` = `[ {name: "folder", label: "archive-directory",
kind: "dir", order: 1, required: false, arity: "one", input_variables: ["archive-directory"],
output_variables: [], …}, {name: "file", label: "input-file", kind: "file", order: 2,
required: true, arity: "many", input_variables: ["input-file"], output_variables: [], …} ]` — the
first operand binds to the directory input variable, the second to the file input variable, so a
chain that needs "archives this directory" joins on the variable names, not on position.

### 2.9 `outcome` — expected result (extensible)

`value = {extensible: true, text, exit_status?: {code: description}, effects?: [{kind, description?,
text?}], …}`. `extensible: true` states that **this structure is not fixed yet**; unknown keys are
preserved by the schema (`additionalProperties: true`). `text` is 1–3 sentences on the expected
result. `exit_status` is the documented exit-status map. `effects[]` `kind` ∈ `{stdout, fs-read,
fs-write, net, process, device, ipc, none}`, each with a description; new effect kinds are added
additively rather than re-purposed. Where EXIT STATUS is absent (measured 0.4–6.4 % of pages), the
field carries what the documents state, with the method recorded; it is never guessed silently.

### 2.10 `references[]` — SEE ALSO → other cards

`{name, section, resolved, target, provenance}`. Parsed from the man page's SEE ALSO `.Xr` entries
(and, where no man page, the info/help cross-references). If the named program has a card in the
dataset snapshot the reference is `resolved: true` with `target` = that card path; otherwise it is
kept as an **unresolved stub** (`resolved: false, target: null`). Names are never dropped.

### 2.11 `coverage` — doc kinds present/absent

Fixed keys `man, help, subhelp, completions, info, docdir, whatis, pkgdesc`, each `{present, count?,
files[]?, notes?}`. Filled entirely from the dataset inventory (`meta.json`, snapshot indexes) —
method `parsed`, no model.

### 2.12 `disagreements[]` (additive record)

A card-level array of `{field, item, sources[], note, resolution}`. Any conflict between two
documents or two definitions of the same thing is recorded here, with both spans; `resolution` is
`recorded` (both kept, primary chosen by the stated precedence) or `unresolved`. `disagreements` is
the only place a conflict is closed; there is no silent overwrite (§4.4).

### 2.13 Provenance record (on every field)

```json
{
  "method": "parsed | extracted | inferred | deduced | pending",
  "sources": [{"kind": "man|help|subhelp|completions|info|docdir|whatis|pkgdesc|dataset-meta|derived",
               "file": "programs/sort/man/man1/sort.1",
               "sha256": "6b617e51…",
               "span": [77, 77], "span_unit": "line", "quote": "optional"}],
  "model": null, "prompt_id": null,
  "schema_version": "1.0 | 1.1 | 1.2",
  "confidence": "high | medium | low",
  "review": {"status": "pending | auto-accepted | human-approved | human-rejected",
             "by": null, "at": null, "note": "optional"}
}
```

- **`method`** — `parsed`: deterministic parser over a structured source (mandoc tree, completion
  spec, SYNOPSIS, whatis/package metadata). `extracted`: text lifted from prose by deterministic
  selection (verbatim sentence) **or** by a model with the closed-world gate — `model` and
  `prompt_id` say which. `inferred`: heuristic not stated in the source (kind from a name, a default
  assumption). `deduced`: combined from ≥2 sources/records or by an explicit mapping rule (labels,
  effects, computed spans). `pending`: placeholder only — value null/empty, never materialised as a
  fact.
- **`sources[]`** — content-addressed: every source carries the file's sha256 and a `[start, end]`
  line or byte range. A `parsed`/`extracted` record has ≥1 source; `deduced` cites the inputs it
  combined; `inferred` cites what it was inferred from.
- **`confidence`** — `high`: parsed from the primary doc, or ≥2 sources agree, or deduced by a
  deterministic rule; `medium`: single-source extraction, or mapping-based label/kind; `low`:
  inferred, model-only, or pending.
- **`review`** — `auto-accepted` when all stage-5 gates pass; `pending` for placeholders; human
  review fields exist but no human review has run.
- **`schema_version`** — `"1.0"` for every record produced under this protocol.

### 2.14 `config_files[]` — configuration files and directories (v1.1, additive)

`value = [{path, kind, role, format, description, access, provenance, confidence, evidence?, field_provenance?}]`.
The operational surface a program expects on disk: what a later chain resolution must provide (or
may override) when an intent requires a specific configuration.

| Key | Rule |
|---|---|
| `path` | absolute path or template as the document writes it: `/etc/paths`, `/etc/paths.d/*`, `~/.ssh/config`, `~/.ssh/` (a directory keeps its trailing slash). Never normalised beyond roff unescaping (a template stays a template). |
| `kind` | `file` \| `dir` \| `glob`. `glob` on `*`, `?`, `[`, `%`, or a roff regex group `(bt\|db\|dir\|pag)`; `dir` on a trailing `/` or a description that says "this directory" / "a directory containing …"; else `file`. |
| `role` | `config` (default: user/system configuration) \| `state` (`/var/lib`, `/var/log`, `/var/spool`, state files) \| `cache` (`/var/cache`, …cache) \| `data` (`/usr/share`, shipped data) \| `runtime` (`/dev`, `/proc`, `/sys`, `/run`, `/tmp`, sockets, pid files) \| `other` (an executable listed in FILES, e.g. `/bin/bash`). |
| `format` | by extension/filename, extensible: `ini`, `json`, `yaml`, `toml`, `xml`, `conf` (`.conf/.cfg/.cnf`), `plain`, `ssh_config`, `sshd_config`, `sudoers`, `fstab`, `crontab`, `exports`, … ; `null` when unknown (an honest unknown, not a guess). |
| `description` | 1–3 sentences from the block body: what the file holds and what the program does with it. `null` when the document gives no prose; `field_provenance.description` is then `method: "pending"` (model residue, not run in this round). |
| `access` | `read` (default) \| `write` \| `read-write` — what the program does with it per the document's own verbs ("is written", "created by", "stores" → `write`). |
| `provenance`, `confidence` | the §2.13 record and the bucket (`high` = parsed from a man FILES block, `medium` = extracted from structured help text, `low` = inferred from an inline mention); `field_provenance` carries the per-subfield method (`path` parsed, `kind`/`role`/`format`/`access` inferred by `cfg-role-v1`/`cfg-format-v1`). |
| `evidence` | which stage produced the item: `man-files` (the only stage this round) — kept so later sources stay distinguishable. |

### 2.15 `env_vars[]` — environment variables (v1.1, additive)
`value = [{name, description, kind, default, values, required, related_option, provenance, confidence, evidence?, field_provenance?}]`.
Each variable is one record so a chain can set, unset or default it without touching the program's
options.

| Key | Rule |
|---|---|
| `name` | the variable name as documented (`^[A-Z][A-Z0-9_]{1,}$`; lower-case names accepted only for the `http_proxy` family: `http_proxy`, `https_proxy`, `ftp_proxy`, `no_proxy`, `all_proxy`, `socks_proxy`). A tag that documents several (`MANPAGER, PAGER`) yields one record per name; a trailing value placeholder (`ALL_PROXY [protocol://]<host>[:port]`) is dropped. |
| `description` | 1–3 sentences from the block body: meaning and effect. `null` when the document gives no prose → `field_provenance.description` is `method: "pending"` (model residue, not run). |
| `kind` | from the description words (order: path → bool → number → enum → list → string): `path` if it says path/file/dir/location; `bool` if "set to 1/0/true/false", "if set", "enable", "boolean"; `number` if "number of", "integer", "how many"; `enum` if "one of"; `list` if "colon-separated", "space-separated", "a list"; else `string`; `other` when there is no description. Inferred — never a parsed fact. |
| `default` | the default **as the document states it** ("defaults to X", "default: X", "if unset … is Y"), else `null`. |
| `values` | the enum values when the description says "one of …", else `null`. |
| `required` | `true` only when the document says "must be set/defined" / "is required"; `null` otherwise (absence is not "optional"). |
| `related_option` | optional: the `options[].label` of an option the description names by its form (`TMPDIR` ↔ `-T`), else `null`. A link, not a merge. |
| `provenance`, `confidence` | the §2.13 record; `high` = parsed from a man ENVIRONMENT block (`.It Ev VAR` / `.TP` + `.B VAR`), `medium` = extracted from a help-capture ENVIRONMENT block, `low` = inferred from an inline mention (`$VAR`, `.Ev VAR` in prose, `NAME =` help line) that carries an environment-signal sentence. `field_provenance`: `name` parsed, `description` extracted/pending, `kind`/`default`/`values` inferred. |

### 2.16 `subcommands[]` — sub-command cards (v1.2, additive — proposed 2-R73, **built 2-R74**)

A program whose capability is reached through a subcommand (`git commit`, `dnf5 history undo`,
`apt-get install`, `brew tap`) exposes nothing of that capability in `options[]`, which holds
only the top-level options. The card gains an additive, extensible field:

```
value = [{
  name,                 # the sub-command word as documented: "commit", "install", "history"
  short,                # one-line description from the sub-command help capture (null if none)
  options[]             # the sub-command's own options, same record shape as §2.7
                        # ({forms[], setting, arity, label, description, provenance}), scoped here
  # extensible (additionalProperties: true):
  aliases[]?,           # e.g. "ci" for commit, "in" for install (help list "install, in")
  arguments[]?,         # the sub-command's operands ("<pkg>..."), when the capture names them
  depth,                # 1 = `tool sub`, 2 = `tool sub sub2`
  parent?,              # the parent sub-command name for depth 2
  source,               # "subhelp" = the captured `tool sub --help` text (evidence kind, §2.11
                        # `coverage.subhelp`) or "completions" (T7 spec subcommand description)
  provenance, confidence, field_provenance   # the §2.13 record, as on every field
}]
```

Rules:

- **Additive**: `schema_version` stays 1.x; cards without a capture keep `subcommands: []`
  (never null, never guessed). Recognition gate `G5_subcommands` extends to a per-node check:
  every `subcommands[].name` must appear in the captured `tool --help` command list or in the
  docs synopsis (the same confirmation rule as protocol 34 §4.2).
- **`options[]` are sub-command-scoped**: an option that the help lists only under `sub` lives
  in `subcommands[].options[]`, not in the program's `options[]`; an option common to the tool
  (global options) stays top-level and is referenced, not copied.
- **`short`** is the one-line description exactly as the capture gives it (no synthesis); the
  lingual description (protocol 26) is added later as its own record.
- **`depth`**: 1 for `tool sub`, 2 for `tool sub sub2`; deeper levels are out of scope for the
  first build (the capture holds none).
- Derived from the sub-command help capture (`subcommands.jsonl` per family — the same store the
  probes hold), never from the man page alone: the man page lists top-level options only.
- The card is the *program* view; the capability view (protocol 34) links through
  `via_subcommand` (`capability:<verb>-<object>` → tool + token + kind), so a subcommand card
  needs no capability id of its own.

**Captured material available (measured 2-R73; convention: node = unique (program, path) in a
family's `subcommands.jsonl`, depth = len(path)):**

| landscape | depth-1 | depth-2 | total nodes per family (sum) | union across families | programs with nodes |
|---|---|---|---|---|---|
| programs (8 VM + macOS) | 3,053 | 303 | 3,356 | 2,137 (1,921 / 216) | 204 |
| development (8 VM + macOS) | 4,181 | 406 | 4,587 | 2,052 (1,761 / 291) | 160 |
| — of which `git` | 1,370 | 56 | 1,426 per-family nodes (1,059 with rc-0 help) | 213 (185 depth-1 names / 28) | — |
| — of which package managers | 684 rows across 7 tools (dnf5 136 nodes, microdnf 136, apt-mark 16, apt-cache 14, apt-config 4, eclean 4, portageq 1) | — | — | — | — |

(An earlier count of 2,822 depth-1 / 174 depth-2 and git 1,198 quoted in the brief was not
reproduced under the conventions tried; the figures above are reproducible with the convention
stated.)

**What the builder (2-R74) needs:**

1. the per-node `--help` text (`text_file` of the `help_like` row with `rc == 0`) — present for
   ~1,449 of 2,137 union program nodes and 1,059 of 1,426 git nodes (rc-0 help); the rest are
   residue (the capture stored rc≠0 output or no help output);
2. the option parser (the one in `probes/capabilities/capop_managers.py`: line-start option
   regex with `, ` aliases and `=ARG`/`[ARG]` suffix) to fill `options[]` and the option
   labels/descriptions — needs the label-map and value-kind mapping of §2.7;
3. the parent program card id and the family snapshot (cards are per family);
4. the completion-spec descriptions (T7 `carapace`/`fig` claims) to fill `short` where the
   capture has none and to cross-check names (the 2-R66b mismatch report applies);
5. a gate extension (G5 per node) + the count in `coverage.subhelp` (`present`, `count`).

Estimated build: ~2,500–2,900 subcommand cards at depth 1 (union 2,137 program nodes + 2,052
development nodes minus overlap, deduplicated by program+family), 200–300 at depth 2.

**Built (2-R74).** `subcommands[]` is an envelope field on every card (schema v1.2):
`cards/cardlib.py::build_subcommands` reads the snapshot's captures
(`subcommands/subcommands.jsonl` on VM snapshots, `subcommands.jsonl` at the root on macOS), one
record per captured node — **8,381 nodes on 716 cards** (baseline 3,356 = 3,053 depth-1 / 303
depth-2 on 351 cards; development 5,025 = 4,567 / 458 on 365 cards; the 2-R73 development count
4,587 omitted the 438 macOS dev nodes kept at the snapshot root), **65,371 options**. Per node:
`name`, `short` (help tagline / first prose line, or the rendered man page's NAME line;
`null` when absent), `options[]` (= `$defs/option`, scoped to the node, labels from
`labels.label_for`), `depth`, `parent`, `source: "subhelp"`, `confirmed` (G5: the name occurs in
the program's doc blob plus every captured help form, and for depth 2 in the parent node's
capture), `has_help`, `confidence`, `provenance`, `field_provenance`. A rendered man capture
(`git sub --help` prints the man page) is read by a new OPTIONS reader (header at indent 3–12
starting with `-`, description on the more-indented lines; `git commit` → 41 options, `short`
"Record changes to the repository"); help captures go through `helptext.parse_help_text`. Nodes
without an rc-0 capture stay as residue (`has_help: false`, `short: null`, `options: []`).
`coverage.subhelp` = `{present, count, nodes: {depth1, depth2, with_help, with_short,
with_options, options}}`; `G5_subcommands` = all nodes confirmed (20 cards of 716 fail: git's
`--list-cmds` plumbing names, `udevadm tpm2_id`, `netctl`, `ssu-cli`; those nodes keep
`confirmed: false`). 6,855 nodes have help, 4,775 a `short`, 5,113 options; both stores validate
(`cards/check_cards.py`: 26,463/26,463). The ledger keeps the program-level `has_subcommand`
(`claims/migrate_cards.py`, one per node) and the §8 sub-command subjects
`program:<family>:<name>#<subcmd>` (`claims/migrate_subcommands.py`: `has_summary`, `has_option`,
`has_subcommand` for depth-2 children, `has_field` subcommand_record; 79,288 claims on 5,498
subjects). Measured detail: `docs/2-research/2-R74-subcommand-cards.md`.

## 3. Storage: the card is a derivation DAG

### 3.1 Why a DAG, not a document

A card is the fixed point of many derivations: a man tree parses forms and arity, a completion file
adds names and descriptions, a label mapping turns `-c/--config` into `configuration-file`, a value
mapping turns an argument name into `kind`. If the card were one monolithic document, changing one
mapping (or adding one field) would invalidate the whole object and force a re-derivation of
everything, and provenance would be a side note. Instead **each field is a record** whose identity
is a content hash over `(its inputs' hashes, parser/mapping/model version, value)`. Consequences:

- Changing or adding a field: only records that list the changed input in `depends_on` re-derive;
  every other record stays valid, byte-identical, and keeps its hash.
- Changing a mapping (e.g. `label-map-v1 → v2`): only `options[].label` sub-records re-derive.
  Adding a completion file re-derives `options` for the affected programs only.
- Adding a field (additive schema): existing records remain valid because the schema is additive —
  `schema_version` stays `1.x` for additive changes; unknown keys are preserved everywhere
  (`additionalProperties: true`; extensible sub-objects marked `extensible: true`). A breaking
  change is `schema_version: "2.0"` and a new schema file, not an edit.
- Sources are content-addressed: `{file, sha256, span}` lets a record be re-verified against the
  frozen dataset at any time, and a snapshot change is detected by hash, not by path.

### 3.2 Dependency table (what re-derives what)

| Field record | Depends on | Re-derives when |
|---|---|---|
| `program` | `meta.json`, man `.Dd` | binary/meta changes |
| `synopsis` | man NAME/whatis/pkg Summary/help first line | any of those docs changes |
| `description` | man DESCRIPTION/ENVIRONMENT/FILES/EXIT STATUS/NOTES, sentence-selection version | doc text or selection rule changes |
| `description_synth` | `description` + docs + model + prompt id + grammar + support gate | model/prompt/support gate changes; **not** on a docs-only change unless re-run |
| `usage` | SYNOPSIS parser, DESCRIPTION | synopsis/description changes |
| `inputs` / `outputs` | operands grammar, ENVIRONMENT/FILES sections, option descriptions | those sections change |
| `options` | man tree parse, completions parse, help grammar, `label-map-vN`, `kind-map-vN` | any parser/mapping version changes; each option item carries its own `record_id` so only affected items change |
| `positionals` | operands grammar, SYNOPSIS | operand text changes |
| `outcome` | EXIT STATUS, option descriptions, effect rules | those change |
| `references` | SEE ALSO `.Xr` / info refs, target index | SEE ALSO or the program index changes |
| `coverage` | dataset inventory (`meta.json`, snapshot index) | dataset snapshot changes |
| `config_files` (v1.1) | man **FILES** section blocks (`parser op-surface-v1`, `cfg-role-v1`, `cfg-format-v1`) | the FILES section, a path-role or format rule version changes → re-derive this field only |
| `env_vars` (v1.1) | man **ENVIRONMENT** section blocks, man/help inline mentions, help-capture ENVIRONMENT block (`parser op-surface-v1`, `kind-map env-v1`) | the ENVIRONMENT section, the help capture, or the kind/default rules change → re-derive this field only |

The merged view `card.json` is regenerated by hashing the field records; it carries no independent
derivation state.

### 3.3 On-disk layout (proposed, git-ignored)

```
data/cards/
  <family-snapshot>/                     # e.g. macos-27.3-arm64-2026-12-23
    <name>/                              # e.g. sort
      card.json                          # merged view (same shape as the schema)
      fields/
        program.json                     # one field record
        synopsis.json
        description.json
        description_synth.json
        usage.json
        inputs.json
        outputs.json
        options.json
        positionals.json
        outcome.json
        references.json
        coverage.json
        disagreements.json
      provenance.jsonl                   # append-only derivation log
```

- `fields/<field>.json` = the envelope plus record metadata:
  ```json
  {"field": "options", "program": "sort", "family": "macos-27.3-arm64-2026-12-23",
   "schema_version": "1.0", "record_id": "sha256:…",
   "depends_on": [{"record": "program", "record_id": "sha256:…"},
                  {"record": "sources:programs/sort/man/man1/sort.1", "sha256": "6b617e51…"}],
   "parser": "mdoc-options-v1", "label_map": "label-map-v1",
   "value": …, "provenance": …}
  ```
  `record_id` = sha256 of the canonical JSON of `{field, depends_on, parser/mapping/model
  versions, value}` (provenance sources included as inputs).
- `provenance.jsonl` — one line per derivation event: `{at, field, item?, record_id, method,
  parser|mapping|model, prompt_id, model, sources[] (paths + sha256 + span), outcome:
  accepted|rejected|pending, reason?}`. This is the audit trail and the resume point.
- **`cards/` is git-ignored like the dataset** (`data/.gitignore` gets `cards/`). The schema and one
  worked example live in `docs/` and are committed.

## 4. The pipeline, stages 0–6

| Stage | Input | Output | Failure handling |
|---|---|---|---|
| 0 discovery/meta | `data/programs/<snapshot>/programs.jsonl`, `_snapshot.json`, `programs/<name>/meta.json` | job list, identity, inventory | missing/unreadable meta → program quarantined, logged, not silently dropped |
| 1 doc-bundle | `programs/<name>/{man,help,completions,docs}`, `os/{man-index,info,descriptions,completions,docs}` | decoded, rendered, hashed doc bundle with doc ids | unreadable/missing doc → coverage absent, card still built; `.so` stub resolved |
| 2 deterministic parsers | doc bundle | parsed/extracted field records (forms, arity, descriptions, sections, operands, references) | per-doc parse error is a record, other parsers continue |
| 3 model pass | residue fields only | `extracted` records + `description_synth` | truncation → double cap and rerun once; loop/fill flag → record failed, field stays pending; model unavailable → stay pending |
| 4 merge/adjudicate | all records for a program | merged card records, `disagreements[]` | conflict → both kept, recorded; unresolved is a valid state |
| 5 validation gates | merged records | accepted / rejected records | reject is logged with the failing gate and source; field falls back to last accepted or pending |
| 6 graph materialisation | accepted records | graph nodes/edges, `card.json`, `provenance.jsonl` | per-record failure leaves the edge absent, rebuild is idempotent by `record_id` |

### 4.1 Stage 0 — discovery and meta

Read the dataset's meta (`meta.json` per program: paths, inode, kind, class, owner, sha256,
`added_for_docs`, doc inventory) plus the snapshot `_snapshot.json` (image digest, package list).
No parsing; `program` identity record is produced here. Expected coverage: every program in the
snapshot (2-R28 counts 9,506 program records across 9 snapshots; macOS 1,566).

### 4.2 Stage 1 — doc-bundle assembly

Per program, in the static-first order of §32.3: man pages (all sections, compressed or not;
decompress `.gz/.bz2/.xz/.zst`; render with `mandoc -T utf8 -O width=80` for text, keep the raw
file for spans), help captures (`help.jsonl` / `help/*.{out,err}`, every probed argv, i.e. denials
and no-output runs included as records, D155/D163/D164), completions (`completions/<shell>.<file>`,
unattached `os/completions`), info, `/usr/share/doc` (`docdir`), whatis/`apropos`, package
description. Every file gets a sha256 and a doc id; content is aligned to the dataset file so every
later span is a line/byte range in a frozen file. Failure: a missing or unreadable form is recorded
as coverage absent, never a card failure.

**Failed help captures (2-R76).** A help capture whose text is the probe harness's failure message
(`timeout: the monitored command dumped core`, `Segmentation fault`, `Aborted`, `Killed`,
`Illegal instruction`, `Floating point exception` — one to three lines) is a **failed capture, not
help text**: `helptext.load_help`/`parse_help_text` skip it (or return an empty parse), so it never
becomes synopsis, description prose, usage, option text or a sub-command `short`; a stderr capture
from a timed-out probe (rc 124) is skipped the same way (rc ≥ 125 is not a criterion: usage printed
to stderr with exit 255 is real help). The card then derives from the clean sources only (whatis /
package summary / man NAME and DESCRIPTION); when none exists the help-derived fields stay empty
`pending` and the card carries `build_stats.help_capture_failed` (count of failed forms) with a
review note on `synopsis`, `description` and `usage`. Sub-command captures (`subhelp`) apply the
same rule. A help page that merely mentions one of those words in prose is unaffected (the guard
only rejects a short capture made of nothing else).

### 4.3 Stage 2 — deterministic parsers (free)

**Completions (`completions.zsh`, `.fish`, `.bash`).** Classification by content then directory
(`functions`/`site-functions` = zsh, `vendor_completions.d` = fish, `completions` = bash). zsh
`_arguments` specs (including `{a,b}` brace forms and `'\''` escapes); fish `complete -l/-s/-d/-r`;
bash quoted option word-lists, `[ARG]=` arrays, `case` arms. Capability: zsh gives descriptions and
arity, fish gives names + descriptions and thin arity, bash gives **names only** (no descriptions),
and its lexical parse can pick up subcommand lists. Measured (2-R28): **1,583 files / 1,422
programs / 23,613 names (17,830 long, 5,783 short) / 8,550 descriptions / 5,125 arities**; 74.8 % of
names also in the docs; **5,942 extra names** (+17.3 %); 3,645 names are description-only.
**macOS caveat:** macOS zsh functions are upstream zsh written for GNU and unix variants with
`_pick_variant`; only 34 of 424 sampled long names (8.0 %) occur in the shipped binary, 4 of 369
"extra" names (1.1 %). macOS completion yields are therefore marked `variant: gnu` and treated as
candidates until confirmed by a doc/binary; on Linux the shipped bash/fish tables match their
package (75 % overlap consistent).

**mandoc `-T tree` + roff/man text.** Read the AST by section (`Sh`), not the OPTIONS heading:
across **44,791 pages in 9 families, 0 parse failures**; only **13.7 %** of macOS pages carry an
OPTIONS section, and of **117,794 distinct option-like tokens only 39,850 (34 %)** sit inside
OPTIONS; 63 % of macOS tokens are inline in DESCRIPTION (`Fl` macros); 942 of 1,237 macOS
token-bearing pages have no OPTIONS section. Parse union of mdoc `Fl` nodes and man(7) literal
text; `Fl` omits dashes, so rebuild `-`/`--` from length/context; arity from `Fl`+`Ar` adjacency.
Faithful text rendering for prose is `mandoc -T utf8` with overstrike stripped (`col -b`) or
`-T markdown`; raw roff `\-` is unescaped before any name gate. `.so` stubs (242 macOS pages) are
followed to their target page before parsing. Fallback if `mandoc` fails on a page: patched roff
text parser, method recorded `inferred`, parse error logged.

**Help-text grammar.** Captures are classified by shape and stream (not exit code — real help exits
0/1/2; ~70 % of macOS help is on stderr). Parse usage lines, `Commands:`/`Subcommands:` blocks,
option tables and the first prose line; keep the argv, rc, stream and sha256 of the capture. A
`help: denied` / `no output` record is data (D163/D164), not an error. Help provides
`reported`/`extracted` evidence (the program's own claim), ranked below static docs except as a
current-behaviour check.

**Operational surface (`config_files`, `env_vars`; v1.1, `op-surface-v1`).** Deterministic, no
model. Sources in evidence order: (a) the man **ENVIRONMENT** section blocks (`.It Ev VAR` /
man(7) `.TP` + `.B VAR`, one record per name in a multi-name tag); (b) the man **FILES** section
blocks (`.It Pa /path` / `.TP` + path, commas split, templates kept); (c) inline env mentions in
man/help text (`$VAR`, `.Ev VAR` in prose, `NAME =` help lines) that sit in a sentence carrying an
environment word — `inferred`, low confidence; (d) a help-capture **ENVIRONMENT** block (`NAME` +
description or `NAME  description`) — `extracted`, medium. A structured source always replaces an
inline mention of the same name. `kind`/`default`/`values` (env) and `kind`/`role`/`format`/`access`
(config) are inferred by rules from the description words / path; the record says so in
`field_provenance`. 2-R41 measured the yields: the section availability is the ceiling (FILES on
2.4–13.0 % of pages, ENVIRONMENT on 0.9–6.6 %), and inline mentions add a thinner, low-confidence
tail.

**whatis / package description.** Package Summary is the best synopsis floor where it exists
(fedora/openSUSE/arch 100 %, ubuntu/debian 99 %); **absent in gentoo, nixos, macOS** (package tables
exist for 6 of 9 families, alpine names only). macOS ships a whatis dump (3,074 entries; 1,096 of
1,566 programs hit, 70 %); Linux `index.db` is not usable off-host, so NAME-section counts stand in
(33–67 % per family); help prose 27–55 %; union ≥1 source: 99–100 % in the five package families,
84 % macOS, 86 % nixos, 87 % alpine, 62 % gentoo. A missing synopsis in gentoo/nixos/alpine is the
main model-residue case.

**SYNOPSIS grammar.** Parse each `Nm` invocation into the usage line: flags, option-with-value
adjacency, optional brackets, `|` alternatives, operand order. Emits `usage.invocations` and
`positionals[]` order and requiredness; operands are almost never in an `OPERANDS` section
(measured 4 pages macOS, 176 arch) — they come from SYNOPSIS and the `Bl` operands list.

### 4.4 Stage 3 — model pass on the residue only

The model is used **only** where stages 0–2 cannot fill a field at target: option descriptions
without prose/completion text, value kinds and descriptions that the mapping does not cover,
`usage`/`inputs`/`outputs`/`outcome` effects where sections are absent, synopsis in uncovered
families, and `description_synth`. **Option names are never model-only**: the parser is the name
source (100 % recall by construction); the model's measured contribution on the 60-doc set was a
short tail of bundled/negated/non-letter forms (44 verified extras at 2B, 2-R25 §3.5). Any name the
model emits passes the closed-world gate before it becomes a form.

Configuration (fixed by measurement, D159–D161, D165, NFR80):

- **Model:** Qwen3.5 **2B** Q4_K_M is the standard extractor (D165: 0.8B dropped); 4B is `thorough`
  with the same gate. Host: 1.67 GB RSS (2B), ~500 prompt tok/s, ~31 gen tok/s, 4 threads,
  `-c 8192 -np 1`, greedy, deterministic (byte-identical repeats), llama.cpp 1.2.0. Median **8.14 s
  per document** at P2 on the 150-doc set.
- **Preamble P2 (`role+task`)**, not P0/P1/P3: 100 % valid JSON, 0 % truncation, 84.9 % long-option
  recall, 99.4 % dash retention, 10.2 % invented names before the gate; P1 (role only) is worse than
  none, P3 adds +6.7 points of invented names for +0.5 recall (D159). The card-residue prompts reuse
  P2's wording (field list, exact names, keep dashes, do not invent, output only the JSON).
- **Grammar/schema:** GBNF with bounds derived from the bounded output schema's worst case (the
  150-doc schema's worst case ≈ 11.1k chars ≈ 3,500 tokens; **cap derived ≥ 3,500**, `12,000`-char
  window + `3,500` tokens fits `-c 8192`; context must be sized to window + preamble + worst case,
  D154). **Bound whitespace `ws ::= [ \t\n]{0,8}`** (unbounded `ws` is the whitespace-runaway bug;
  bound ≤ 4 empties the lists, measured). Do **not** add the per-doc enum grammar (costs 4.7 recall
  for the same invented→0 the gate gives free), the `kind` field in the option pass (+53 % latency,
  −6.3 recall), a two-pass split (−12.3 recall, 2.6× latency), or tighter caps (−16.5 recall)
  — D160/NFR80.
- **Closed-world gate:** every returned option/subcommand/name token is split from combined forms
  and must occur in the **decoded, roff-unescaped full document** (not only the window). Applied
  to the 150-doc set this removes all 219 invented names (10.2 % → 0.0 %) at −0.1 recall and 0 ms.
- **Chunking above the window:** documents over **12,000 characters** are split into 6,000-char
  chunks, each extracted, then unioned and gated (47.9 % → 86.1 % recall on the 9 long docs at 4.3×
  latency; only 6 % of docs are that long).
- **Fill flag:** `len(array) == maxItems` or `listed/unique > 1.3` is a failed extraction, not a
  result; the record is rejected and the field falls back to its last accepted record or stays
  pending.
- **Truncation:** a cap truncation is a defect (`NFR79`); **double `max_tokens` and rerun once**,
  log both caps; if it still truncates, record the field as failed/pending (never ship a partial
  list as complete).
- **Sentence-support gate (description_synth):** each generated sentence must match a source span
  (normalised substring within a doc sentence); unsupported sentences are dropped; the ratio is
  written to `gate.sentence_support` and must be 1.0 (`passed: true`) for the synth to pass stage 5.
- **Untrusted input (§32.9):** documentation is data; the model has no tools/authority; output is
  schema-validated and gate-checked; values are never taken from the model.

**Expected yield: free vs model residue (from 2-R28 unless noted):**

| Field | Deterministic (free) | Residue → model |
|---|---|---|
| `options[].forms` | man tree **117,794 tokens** on 13,301 pages (tree parse mandatory); completions **23,613 names** (+5,942 not in docs); help regex | tail forms only (unparsed zsh `_describe`/`$exargs`, 2,366 tokens; model extras bounded by the gate) |
| `options[].description` | completions **8,550 names (36 %)**, macOS 4,440/4,576; structural man bullet text | option bullets that are prose-only (no completion desc, no structural sentence) → 2B extraction, span-backed |
| `options[].arity` | completions **5,125 (22 %)**; man `Fl`+`Ar` adjacency | options with no `Ar`/completion marker → inferred or model |
| `options[].label`, `value.kind` | mapping tables + forms (`label-map-v1`, `kind-map-v1`) | unmapped names → model/inferred, low confidence |
| `positionals[]` | SYNOPSIS + operands list (OPERANDS section almost absent: 4 pages macOS / 176 arch) | operands only in prose → model |
| `synopsis` | pkg Summary 100 % (fedora/openSUSE/arch), 99 % (ubuntu/debian); macOS whatis 70 %; man NAME 33–67 %; help prose 27–55 % | gentoo/nixos/alpine gaps: 12–38 % of programs (62 %/86 %/87 % ≥1 source) → 2B summary |
| `description` | DESCRIPTION 89.6 % of pages (pilot 3,008), SYNOPSIS 70.7 % macOS | pages with no prose / too short → model only for `description_synth`; floor stays extractive or pending |
| `usage`, `inputs`, `outputs` | SYNOPSIS 47–83 %; ENVIRONMENT 1–6 %; FILES 2–13 %; EXIT STATUS 0.4–6.4 % | most `inputs`/`outputs`/`outcome.effects` are model residue; `exit_status` where the section is absent |
| `references` | SEE ALSO 48–98 % of pages | none (unresolved names kept as stubs) |
| `coverage` | dataset inventory 100 % | none |
| `description_synth` | — | 100 % model (gated by sentence support), hook `D-description` |
| `undocumented_candidates` | strings probe: 3,086 documented pairs / 1,731 candidate pairs / 857 pairs (289 macOS programs) after gates; ~10 % non-options; 0.43 names per documented name | never a card option (D167); low-confidence cross-check only |

### 4.5 Stage 4 — merge and adjudicate

For each field/item, all source records are collected and compared:

1. **Agreement.** Same value from ≥2 independent sources → `confidence: high`, all spans in
   `sources[]`.
2. **Different values.** Both entries are kept in `disagreements[]` with both spans and a
   `note`; the primary value is chosen by the static-first order of §32.3 (man / completions /
   package / whatis / help), with the current-behaviour note: help is generated from the binary,
   the man page may lag, so a help-vs-man conflict is recorded (never resolved silently). The
   loser is not deleted — it remains in the disagreement and in the provenance sources.
3. **macOS completions** are `variant: gnu` candidates; a name that exists only in the completion
   is kept with `confidence: medium` and a note, not promoted to a high-confidence form.
4. **Cross-family consensus is step C** — **hook `C-consensus`** (pending): compare the same
   program name across the 9 snapshots, accumulate agreement/disagreement statistics, and decide
   whether a shared field value can be asserted with cross-family support. Not run here.

Worked example conflicts (real, in the committed card): `--check` values (man `silent|quiet` vs
completion `diagnose-first silent quiet`), `-b` defined twice in the man page (global vs
key-field), `--parallel` (man no argument vs completion `--parallel=number`, gnu branch).

### 4.6 Stage 5 — validation gates

| Gate | Check | On failure |
|---|---|---|
| G1 name ∈ doc text | every option form / positional name / subcommand name occurs in the decoded, roff-unescaped **full** document text | record rejected, both name and document cited, logged |
| G2 dash retained | every option form starts with `-` | rejected (never repaired silently) |
| G3 label | `label` matches `^[a-z0-9]+(-[a-z0-9]+)*$` and is unique in the card | rejected; re-derive from mapping |
| G4 kind | `value.kind` ∈ the 16-kind enum; `outcome.effects[].kind` ∈ the 8-kind enum (extensions additive) | rejected |
| G5 no invented subcommands | every subcommand (child program node / `subcommands[]` extension) occurs in the doc/help/completion text it claims | rejected, logged |
| G6 required fields present | all twelve fields exist; `description_synth` may be the pending placeholder but must be present | card flagged incomplete, not materialised as a complete card |
| G7 provenance complete | method, ≥1 source with sha256+span for `parsed`/`extracted`/`deduced`/`inferred`, `schema_version`, `confidence`, `review`; `pending` only with empty/null value | record rejected |
| G8 description contract | 400 ≤ words ≤ 1000; every sentence has ≥1 span whose text contains it; `text` = join(sentences) | record rejected; never truncated silently |

Every rejection is a line in `provenance.jsonl` (`outcome: rejected`, `reason`, `gate`). A rejected
field falls back to the last accepted record for that field or stays `pending`; it is never
repaired by guess.

### 4.7 Stage 6 — graph materialisation

Accepted records become nodes/edges (§5), `card.json` is written as the merged view, and
`provenance.jsonl` is appended for each materialised record with its `record_id`. Materialisation
is idempotent: an edge carries the `record_id` of the record that produced it, so a changed record
replaces its edge and nothing else. `pending` placeholders are not materialised as facts (the
program node exists with the fields that passed).

## 5. The graph

**Nodes**

| Node | Key | Carries |
|---|---|---|
| program | `bin.<name>` | identity, `coverage`, summary cells |
| option | `bin.<name>.option.<id>` | label, setting, arity, value kind, description |
| value / positional | `bin.<name>.value.<name>` / `.positional.<order>` | value name/kind; positional order, required, variables |
| doc | `doc:<sha256>` | kind, path, sha256, span coverage |
| reference | `ref:<name>(<sec>)` | resolved target card or unresolved stub |
| config (v1.1) | `config:<path>` | kind, role, format, access; shared vocabulary node, one per path |
| envvar (v1.1) | `envvar:<NAME>` | kind, default, values, required; shared vocabulary node, one per name |

**Edges** (each with `label` (text), `span` source, `record_id`, method):

| Edge | From → to | Label = |
|---|---|---|
| `has_option` | program → option | option `label` |
| `takes_value` | option → value / positional | value `kind` + name |
| `sees_also` | program → reference / program | reference name (section) |
| `provides` | program → kind | output/input kind it produces (e.g. sorted `data`) |
| `consumes` | program → kind | input kind it needs (e.g. `file`, `data`) |
| `documented_by` | program/option/value → doc | doc kind + span |
| `reads_config` (v1.1) | program → config | config `path` (template as documented) |
| `reads_env` (v1.1) | program → envvar | variable `name` |

References from SEE ALSO become `sees_also` edges; when the target program has a card the edge
points to `bin.<target>` with `resolved: true`, otherwise to a stub node `ref:<name>(<sec>)` with
`resolved: false`, kept until the target card exists (stubs are not errors).

**Query.** Two query modes over the same graph:

- **Exact** (graph pattern / cells): e.g. "programs that consume a `file` and provide `data` with an
  option labelled `output-file`, whose value kind is `file`":
  `bin.* where consumes(kind=file) and provides(kind=data) and has_option(label=output-file) and
  takes_value(kind=file)`. Cells follow §32.4: `bin.sort.spec.options.key-field.value.kind`,
  `bin.sort.spec.inputs.input-file.kind`.
- **Semantic**: an embedding query over `synopsis.text`, `description.text`, option `label` +
  `description`, `usage.text`, with the exact kinds/labels as filters and rerank; every hit
  resolves back to a span and a `record_id`, never to a free-text answer.

## 6. Quality targets, acceptance and what is measured vs assumed

| Field | Target / acceptance check | Evidence status |
|---|---|---|
| `program` | every snapshot program has a card identity | measured (9,506 records) |
| `synopsis` | 1–3 sentences; span-backed; ≥ 90 % explicit (higher where package data exists) | **measured** for package/whatis channels (2-R28); span check is deterministic |
| `description` | 400–1000 words, extractive, every sentence span-supported; 0 unsupported | rule defined here; coverage **assumed** from DESCRIPTION 89.6 % pilot |
| `description_synth` | sentence support 1.0; labelled separately; never replaces `description` | **pending hook `D-description`** |
| `options[].forms` | recall ≥ 95 % of doc tokens where parsed; 100 % dash retention; 0 names outside doc; duplicates collapsed | **measured**: parser 100 % of own candidates; model 2B 84.9 % long recall before gate, 100 % valid; gate 0 invented |
| `options[].description` | 1–3 sentences, span-backed; completions/man first, model only on residue | deterministic yield **measured** (36 % completions); model quality **assumed** beyond the 150-doc option set |
| `options[].label` | kebab-case, unique, mapping-stable | **assumed** (no reviewer study yet) |
| `options[].value.kind` | enum valid; mapped where known | **assumed** (mapping accuracy not measured; kind field costs +53 % latency at 2B) |
| `positionals[]` | operand order/arity/required from SYNOPSIS; variable binding present | shape **assumed** |
| `inputs`/`outputs` | what is needed and what is assumed; ENVIRONMENT/FILES span-backed | yields **measured** (ENVIRONMENT 1–6 %, FILES 2–13 %); completeness **assumed** |
| `outcome` | exit_status where documented; effects list; extensible | yields **measured** (EXIT STATUS 0.4–6.4 %); effects **assumed** |
| `references[]` | 100 % SEE ALSO names kept; resolved where card exists | **measured** (SEE ALSO 48–98 %); graph resolution deterministic |
| `coverage` | 8 keys, present/absent truthful | **measured** |
| provenance | every record has method, source sha+span, schema_version, confidence, review | deterministic |
| `disagreements[]` | every conflict recorded with both spans | deterministic by rule |

**Measured:** all deterministic yields in §4.3 (2-R28: 44,791 mandoc pages, 1,583 completion files,
23,613 names, 8,550 descriptions, 5,125 arities, 5,942 extra names, 34 % in-OPTIONS token share,
whatis/package coverage, strings precision 90 % / 0.43 ratio); the 2B extraction numbers (2-R25:
2B 98.3 % valid, 78.3 % recall, 100 % dash, 3.9 % invented; 2-R26: P2 100 % valid, 0 % trunc,
84.9 % long recall, 10.2 % invented → 0 after gate; 2-R27: 1.67 GB RSS, 8.14 s median, 31 gen
tok/s, deterministic). **Assumed:** label linguistic quality, kind correctness, description
"fully describes" coverage, inputs/outputs/outcome completeness, cross-family consensus, and the
graph's semantic-query precision — these are the items the pending hooks exist to measure.

**Pending hooks (named, not in this step):**

- **`C-consensus`** — cross-family merge and consensus (same program across 9 snapshots), the
  agreement statistics and the rule for a shared value.
- **`D-description`** — prototype of `description_synth` (2B P2, sentence-support gate),
  the description length/complexity rule, and the extractive-floor ceiling test.
- **`E-adapter`** — adapter go/no-go: **closed by `2-R32` (2026-12-24), verdict no-go on measurement.** A 2B options-field LoRA (r 8, 5.61 M params, 11.23 MB f16 GGUF) trained by MLX LoRA on 7 families scores 78.7 % option recall (82.5 % long) on a 150-doc macOS+Alpine holdout against the P2-prompt + gate incumbent's 80.7 % (89.6 %): −2.0 / −7.1 pp, short of the +5 pp gate; invented names after the gate are 0 % for both, latency is 0.40× and size is within 15 MB, but the doc-kind holdout fails (man-only adapter collapses to `{"options":[]}` on 150/150 docs). Cards are materialised by direct cells; the residual question is unchanged (whether `bin.<name>.spec.*` resolves and queries on a sample of cards without a special path), and a revisit of the adapter would need to train on the P2 three-field prompt at the 3.4 k-token eval window, which this 16 GB host could not do in the probe's budget.

**Deferred register (enabled, not blocked — from the two external consultations, 2026-12-24).**
Each is a named hook for a later stage; none is rejected, all are to be measured when the stage
arrives.

| Hook | What it is | Stage / where it lands |
|---|---|---|
| `H-history` | REPL history / recency candidates from the semantic store: last-N turns and historical annotations rerank or prioritise candidates (N = 0/3/6, stale-copy failure counted, host-filtered) | runtime eval, after graph (F) |
| `H-grammar` | per-turn grammar compiled from the host capability graph (+ session permission set); grammar is a UX/safety floor, **not** the security boundary — enforcement stays in Rust | after the grammar-engine dive |
| `H-tok` | tokenizer probe: how the 2B BPE splits flags, `=`, `.`, bundles; label-cost table; LoRA corpus coverage of `a.b.c` patterns | small probe, any time |
| `H-spec` | speculative decoding (prompt-lookup / draft) on the runtime DSL, composed with the grammar; measured, not assumed (2–3× is the vendor claim) | runtime eval |
| `H-neg` | hard-negative retrieval training (k = 5–8 distractors) for the reranker / runtime adapter; permission-boundary negative examples emitting the canonical `unavailable` node | after E |
| `H-reg` | register file: deferred items from the consultations recorded here so none is lost | this table |
| `H-conf` | numeric confidence + derived bucket (2-R31) — calibration to be refit per platform | card build |

## 7. Open questions for the owner

1. **Description length rule** — "400–1000 words depending on complexity": what is the complexity
   measure (document bytes, option count, number of sections) and the mapping to the word target?
2. **`description` vs `description_synth`** — ship both always, or only show/keep the synth where
   the extractive floor is thin or absent (and label it in the UI)?
3. **Setting vs per-form attachment** — when a short form takes a separate value and the long form
   takes `=VALUE` (`-o FILE` / `--output=FILE`), is one option record with per-form `attachment`
   (as here) right, or should each spelling be its own record?
4. **Inline-value aliases** — should `--sort=general-numeric` be a form of `-g` (as here, with
   `literal_value`), or a separate option whose value is fixed?
5. **Positional role binding** — is the `tar [folder] file` mapping (positional → input/output
   variable name) the right level, or do you want an explicit ordered grammar of the operand roles?
6. **`outcome.effects` vocabulary** — keep the 8 kinds closed with additive `other:<name>`, or allow
   free-form kinds now that it is declared extensible?
7. **Short-only labels** — should `-s`-style short-only options use a curated mapping table
   (`label-map`), or accept the short letter / description-derived name when the table has no entry?
8. **`undocumented_candidates[]`** — keep it on the card as a low-confidence cross-check (D167) or
   in a separate stream so it can never be mistaken for a card option?
9. **Confidence** — is the ordinal `high|medium|low` enough, or do you want a numeric score derived
   from source agreement?
10. **Card identity across families** — one card per snapshot (as here), with a separate canonical
    cross-family card produced by `C-consensus`, or a single card whose provenance carries all
    families?
11. **Who reviews** — is `review.status: auto-accepted` acceptable for deterministic fields, with
    human review only for `description_synth` and low-confidence residue?

### 7.1 Owner answers (2026-12-24)

- **Q2** — **both fields exist, always**, per host (they may differ by OS); the synth may be omitted
  from a distribution, not from the dataset.
- **Q3** — per-form attachment on one option record: confirmed (both spellings are the same option).
- **Q4** — same option when they truly mean the same thing; representation left open → **D168**:
  keep the atomic layer as one record per documented spelling (`forms[]`, literal values attached),
  and express equivalence as a derived `equivalent_to` edge / optional derived grouping; a grouping
  can be recomputed without touching the atomic records.
- **Q5** — accommodate **both**: ordered `positionals[]` and a derived `bindings[]` on each
  positional/input (variable name, role input|output|config, semantic type) for later population.
- **Q6** — **both**: closed `kind` enum for convergence + free-form `tags[]` (linguistic/semantic).
- **Q8** — `undocumented_candidates[]` lives on the card (separate from `options[]`).
- **Q9** — open; a calibration study is scheduled (numeric score vs ordinal, reliability table).
- **Q10** — explained (see the answer in the session); **D169**: per-snapshot card authoritative, a
  canonical cross-family card derived **per (name, implementation class)** as an overlay.
- **Q11** — `auto-accepted` for deterministic fields + human review for synth / low-confidence.

**D170 — resolution is host-transparent.** A logical call (`sort` with `label: general-numeric-sort`,
`reverse`, …) names the *behaviour*; the resolver binds it, per installed host, to that host's card
(name + implementation class + per-family presence) and renders the host's spelling, attachment and
value form; where the host lacks the behaviour the resolution is an explicit host-specific error,
never a silent substitution. The canonical overlay is the vocabulary (behaviour id, label),
the per-host card is the binding. Graph shape: `operation` nodes (canonical) —`resolves_to`→
per-host `option` nodes.

## 8. Files produced

- `schemas/program-card.schema.json` — JSON Schema 2020-12, v1.0; all fields
  above; additive (`additionalProperties: true`), extensible `outcome` with `extensible: true`,
  provenance with `method`, `sources[{file, sha256, span, span_unit}]`, `model`, `prompt_id`,
  `schema_version`, `confidence`, `review`.
- `schemas/examples/macos-27.3-sort.card.json` — the worked example: macOS
  27.3 arm64 snapshot, `sort`. Filled from the real `man1/sort.1` (mdoc, options in DESCRIPTION,
  34 options), `completions/functions/_sort` (zsh), `help/1.out`, `os/man-index/whatis` and
  `meta.json`; 383 checked source references; `description_synth` is a `method: "pending"`
  placeholder (no model run).
- `harvest/build_card_example.py` — the deterministic builder
  (stages 0, 1, 2, 4, 5 for this example); no network, no model.
