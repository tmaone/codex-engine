# `adapters/` — external T7 adapter framework (protocol 28 §7, 2-R66a)

Third-party datasets enter the claim ledger as **T7** (authority only as alternate, seed, example).
One adapter per source, run by `adapters/run.py`:

```
source → adapter (fetch + normalise + snapshot hash + licence)      adapters/common.py: stage_url / stage_local / ensure_extract
       → mapper   (records → candidate claims, entity resolution)   Adapter.emit + the subject-id helpers (§8)
       → validator(schema, anchor resolvable, licence, no invented subject)   common.validate_source
       → ledger   (data/claims/<source_id>/<release>.jsonl, append-only, idempotent on claim_id)
       → views    (rebuilt from the ledger; the adapters write no view)
```

```bash
python3 adapters/run.py all                 # tldr, homebrew, nix, ubuntu-cnf, carapace, fig (second pass 0 added)
python3 adapters/run.py tldr                # one source
python3 adapters/run.py carapace            # carapace-bin completion specs (2-R66b)
python3 adapters/run.py all --ledger-docs   # also refresh docs/2-research/data/claims/CLAIMS-{stats,validation}.json (≈2 min)
```

## Files

| File | Role |
|---|---|
| `common.py` | licence ledger (`LICENCES`), staging + manifest (`data/sources/<sid>/<release>/_manifest.json`), subject-id builders, `Adapter` (emit, conflict check, subject classification, mapping side file), `validate_source`, `update_licence_ledger` |
| `tldr_pages.py` | tldr-pages main tarball (pinned commit) → `has_example`, `intent_example`, `has_summary` on `program:<family>:<name>`; unknown names → `proposed` `program:tldr:<name>` |
| `homebrew.py` | `formulae.brew.sh` `formula.json` + `cask.json` → `package:brew:<name>` / `package:brew-cask:<token>`: `pkg_desc`, `pkg_caveats`, `has_version`, `has_licence`, `has_homepage`, `requires` |
| `nix_options.py` | anotherhadi/nix-json `nixos.json`, `home-manager.json`, `darwin.json` → `knob:nix:<option>`: `has_type`, `has_default`, `has_description`, `has_example`; module in the qualifiers |
| `ubuntu_cnf.py` | Ubuntu 26.04 `commands.db` (copied from the `codex-ubuntu-26.04` VM) → `program:ubuntu:<cmd>` `owned_by_package` `{family, owner}`; other-family commands `proposed`; the rest in `_unmapped.jsonl` |
| `completion_specs.py` | 2-R66b shared mapper for completion specs: normalised record → `has_description` / `has_value_domain` on `option:<family>:<program>:<label>`, `has_option` (T1-shaped record, `t1_missing`) on the program subject for spec-only flags, `deviates_from` (status `conflict`) for arity disagreement, `proposed` `program:<sid>:<name>` for unmapped names; `_mismatch.json` + `ADAPT-t7-completion-mismatch.json` |
| `carapace.py` | carapace-sh/carapace-bin master (pinned commit): `completers/<platform>/<name>_completer/cmd/root.go` flags (`Flags().StringP/BoolS/...`, `NoOptDefVal`, `FlagCompletion(ActionMap{ActionValues(...)})`) → normalised records; platform chosen per family (macos → darwin > common > unix, Linux → linux > common > unix) |
| `fig.py` | withfig/autocomplete master (pinned commit, archived 2025-05-05): `src/*.ts` + `src/@scope/*.ts` Fig spec literals (lenient JS-literal parser) → normalised records; `src/aws|az|gcloud/...` subcommand fragments skipped; no platform field, the tldr name→family rule applies |
| `run.py` | per source: fetch/stage → ingest → validate → second ingest (idempotence) → `ADAPT-t7-<sid>.json`; then `ADAPT-t7-summary.json`, `ADAPT-t7-licences.json`, `ADAPT-t7-completion-mismatch.json` (carapace/fig), `data/sources/LICENCES.json` |
| `contents_index.py` | 2-R66c shared mapper for Debian/Ubuntu `Contents-<arch>.gz` indexes: streams the gz, writes derived `exec-index.tsv` (line anchors) + `package-index.json` (JSON-pointer anchors); `owned_by_package` on `program:<family>:<name>` per (program, package), `proposed` for other-family commands, `_unmapped.jsonl` for the rest, `has_field` `archive_contents` record on `package:dpkg:<pkg>` |
| `debian_contents.py` | Debian trixie `main`/`contrib` Contents-{arm64,all} (8.2M rows) → family `debian`; `owned_by_package` value shape of the T1 cards (conflicts recorded) |
| `ubuntu_contents.py` | Ubuntu resolute `Contents-arm64.gz` (all components) → family `ubuntu` |
| `arch_files.py` | Arch Linux ARM aarch64 `core`/`extra` `.files.tar.gz` (13,581 packages) → family `arch`: `owned_by_package`, `has_field` `archive_contents` on `package:pacman:<name>` |
| `appstream_dep11.py` | AppStream DEP-11 catalogs (Debian trixie main/contrib/non-free + Ubuntu resolute main/universe/multiverse/restricted, arm64) → `package:dpkg:<pkg>` `pkg_desc` long description (C locale, tags stripped) |
| `sysctl_db.py` | leommxj/sysctl-list (sysctl.guide data, kernel docs v2.6.11–v6.19) → `knob:sysctl:<name>`: `has_description`, `has_default` (regex from kernel prose, evidence in qualifiers), `has_field` `sysctl_record`; `has_type` not emitted (no type field in the DB) |
| `kconfig_db.py` | Linux 6.12.123 (longterm) Kconfig tree parsed with kconfiglib into `kconfig-db.json` → `knob:kconfig:<SYMBOL>`: `has_type`, `has_default`, `has_description` (help), `has_summary` (prompt), `has_field` `kconfig_record`; two Kconfig keywords unknown to kconfiglib 14.1.0 (`modules`, `transitional`) are shimmed out before parsing |
| `udev_modules.py` | Debian 13 VM capture (systemd `hwdb.d`, `modules.alias`, `modinfo` dump, 1,319 modules) → `system:debian:module/<name>` (`has_description`, `has_licence`, `has_alias`, `has_field` `module_record`) and `system:debian:hwdb/<pattern>` (`has_field` `hwdb_record`, vendor-name tables excluded) |
| `intent_corpus.py` | 2-R66d shared mapper for intent/example corpora: `leading_program` (first command word, wrapper/flag/assignment skipping), family targets for a program name, the placeholder/file-name filter of proposals, subject policy, `_unmapped.jsonl` writer |
| `nl2bash.py` | TellinaTool/nl2bash **data/bash** (MIT; `all.nl` + `all.cm`, 12,607 line-aligned NL↔command pairs, pinned commit) → `intent_example` + `has_example` on `program:<family>:<name>` for every family holding the invoked program; the `(GNU specific)` / `(Linux specific)` / `(Mac OSX specific)` / `(BSD specific)` marker restricts the families and is kept in `qualifiers.platform_note`; unknown names → `proposed` `program:nl2bash:<name>` |
| `cheat_sheet_common.py` | 2-R66d shared mapper + parser for cheatsheet corpora (cheat `# comment` / navi `% tags` / `$ var` syntax, `# or:` alternatives, `\` continuations): entries → `intent_example` + `has_example` on the invoked program's families (sheet stem as fallback for a lowercase command word); unmapped **sheet** names → `proposed` |
| `cheat_sheets.py` | cheat/cheatsheets master tarball (pinned commit, 275 sheets, **CC0-1.0** — plan said MIT) → 17,816 claims, 108 `proposed` `program:cheat-sheets:*` sheet names |
| `navi_cheats.py` | denisidoro/cheats (navi) master tarball (33 `*.cheat`, CC0-1.0) → 4,090 claims, `os/osx.cheat` restricted to macos, 14 `proposed` `program:navi-cheats:*` sheet names |
| `unixman_corpus.py` | UnixMan Corpus (Richardson & Kuhn, LREC 2014) `data/unixman/` in yakazimir/Code-Datasets: `unixman.e` descriptions + `unixman.f` **tokenised** commands (11,484 pairs), no licence file → 29,418 claims, `command_form: tokenized`, no proposals |

## Staging and the 2-R46 cache

Raw files live under `data/sources/<source_id>/<release>/` (git-ignored). `stage_url` downloads
the URL, and when a 2-R46 cached copy exists it compares sha256 with the fresh file: equal → the
cached copy is staged (`origin: cache-reuse`); different → the **fresh** file is staged
(`origin: refetched`, `cache_changed: true`, both hashes in the manifest); the download failed →
the cache is used (`cache-fallback`). A re-run finds the staged file and does not download again.

## Manifest, licence ledger, mapping side files

* `data/sources/<sid>/<release>/_manifest.json`: `source_id`, `tier`, `release`, `url`, `sha256`
  (snapshot digest over the file list), `fetched_at`, `licence`, `files[]` (name/url/path/sha256/
  bytes/origin), `subject_policy`.
* `_mapping.json`: `existing_subjects` (the pre-ingest subjects the mapper resolved to),
  `new_subjects` (counts by prefix), `proposed_subjects`, `unmapped` (+ adapter extras).
  `existing` = the subject already had a non-proposed claim from **another tier** before this
  ingest (another T7 source does not count, so the existing/new split is order-independent and a
  re-run reports the same numbers).
* `_unmapped.jsonl` (ubuntu-cnf): the command→package rows with no program subject in any family.
* Licence ledger: `data/sources/LICENCES.json` (working) = `ADAPT-t7-licences.json` (committed).

## Conflict rule (protocol 28 §6.4)

`CONFLICT_PREDICATES` = single-valued facts (`pkg_desc`, `pkg_caveats`, `has_version`,
`has_licence`, `has_homepage`, `owned_by_package`, `shipped_by_package`, `has_type`, `has_default`).
When another tier already holds a **different** value for the same (subject, predicate), the T7
claim is written with `status: conflict` and `qualifiers.conflict_with` (claim ids) +
`conflict_tiers`; the other claim is never touched. Equal value → agreement (counted, both stay
`active`). Descriptive text (examples, summaries, descriptions) is an alternate by definition and
is never flagged.

## Completion specs (2-R66b: `carapace`, `fig`)

Both sources normalise to one record (`completion_specs.py`): program name, one-line summary,
flags (forms long/short, description, arity `nullary | one | optional`, static value completions,
anchor file+sha+line). Mapping rules, all T7 alternate (never an overwrite):

| situation | claims |
|---|---|
| flag matches a T1 `has_option` by form (the T1 option's `label` names the subject) | `option:<family>:<program>:<label>`: `has_description` (text), `has_value_domain` (record `{spec, command, flag, kind, values}`); the option subject is created under `active_prefixes: ["option:"]` when T5 has not labelled it yet |
| T1 and spec disagree flag-vs-value (`nullary` ↔ `one`) | `deviates_from` (record, **status `conflict`**, `qualifiers.conflict_with` = the T1 claim id) on the option subject; `optional` vs `one`/`nullary` is only counted |
| flag absent from T1 (spec-only, a `missing_record` candidate) | `has_option` on `program:<family>:<name>` with a T1-shaped record (`id`, `forms`, `label`, `setting`, `arity`, `description`, `spec`, `value_domain`) + `qualifiers.t1_missing` |
| spec name held by no family | `proposed` `program:<sid>:<name>` `has_summary` (`candidate_match: []`) |
| T1 option no spec flag names | only in the mismatch report (`t1_only`) |

The report is `docs/2-research/data/program-surface/ADAPT-t7-completion-mismatch.json`
(per-source + per-family totals, every `(family, program)` pair, samples); the full per-pair
detail is `<source>/<release>/_mismatch.json` (git-ignored). `validate_source` also checks that
the new `option:` subjects are witnessed by a T1 `has_option` (option orphans 0).

## Intent/example corpora (2-R66d: `nl2bash`, `cheat-sheets`, `navi-cheats`, `unixman`)

All four carry the same shape — an English description and the shell command that does it — and
enter the way `tldr` does (`intent_example` text + `has_example` record on `program:<family>:<name>`,
a descriptive alternate, never a conflict):

| situation | claims |
|---|---|
| the invoked program (first command word of the command: flags, `VAR=` assignments and wrapper words such as `sudo`/`xargs`/`env` skipped; a wrapper that is itself a known program stays the subject) is held by ≥ 1 family | `intent_example` (the description) + `has_example` (record `{corpus, index/sheet, intent, command, language, …}`) on **every** family holding that name; anchors: the comment/description line and the command line of the staged source (sha256 per file) |
| the command word is not a program of any family, sheet source | the sheet's own name stands in for lowercase commands (a sheet is the unit of curation) |
| the description/command did not parse, or the name is a shell builtin, a placeholder (`foo`, `my_program`, …) or a file name (`script.sh`) | no claim; `_unmapped.jsonl` + counts |
| name held by no family | `nl2bash`: one `proposed` `program:nl2bash:<name>` per name (has_example record of the first pair); sheet sources: one `proposed` `program:<sid>:<sheet>` per unmapped **sheet**; `unixman`: none (the released commands are tokenised, the leading word is often a command type) |

Family count comes from the pre-ingest program universe (order-independent, as in 2-R66a). Platform:
nl2bash `(GNU specific)`/`(Linux specific)` → the 8 Linux families, `(Mac OSX specific)`/`(BSD specific)`
→ macos, unmarked → all families; navi `os/osx.cheat` → macos. Ingesting ~205k claims for nl2bash
takes ~25 s; the ledger grows ~234 MB.

## Validation (`common.validate_source`)

Per source ledger file: §4 required fields; predicate in the ontology and vtype allowed; method /
status / confidence / tier domains; licence present and equal to the source claim licence;
`claim_id` recomputed from (subject, predicate, value hash, source hash); anchors: file exists,
sha256 matches the manifest, line/end_line inside the file, JSON pointer resolvable by walking the
JSON file, SQLite pointer (`table.column:rowid`) resolvable by a row lookup; **no invented
subject**: an `active` claim is allowed only on a subject in `_mapping.json.existing_subjects` or
under the manifest's `active_prefixes` (`knob:nix:`, `package:brew:`, `package:brew-cask:`), a
`proposed` claim only under `proposed_prefixes` (`program:tldr:`, `program:ubuntu:`).

## Add a source

1. Add its `LICENCES` entry in `common.py`.
2. Write `<source>.py` with `fetch(release)` (stage files → `build_manifest` → `save_manifest`) and
   `ingest(release)` (open an `Adapter` with a `subject_policy`, emit claims with anchors,
   `a.finish(extra=...)`).
3. Register it in `MODULES`/`ORDER` in `run.py`.

Outputs: `docs/2-research/data/program-surface/ADAPT-t7-<source>.json`, `ADAPT-t7-summary.json`,
`ADAPT-t7-licences.json`.
