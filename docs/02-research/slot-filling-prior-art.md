# Slot filling, constrained resolution and suggestion UI: terminal prior art

Round-11 annex, 2026-12-21. Sources read 2026-12-21; UNVERIFIED = not confirmed by a primary source.

## 1. Completion engines

- **bash**: `complete -F func`; function fills `COMPREPLY` from `COMP_WORDS` with `compgen -W/-f/-d`; no descriptions or types (https://www.gnu.org/software/bash/manual/html_node/Programmable-Completion-Builtins.html).
- **zsh compsys**: `_arguments` binds slots to positions — `'--file[desc]:file:_files -g "*.md"'` — with descriptions, exclusion groups, repeats; `_describe`/`compadd -d` give per-candidate descriptions (https://zsh.sourceforge.io/Doc/Release/Completion-System.html).
- **fish**: `complete -c cmd -n CONDITION -a ARG -d DESC`; condition is shell code (`__fish_seen_subcommand_from`), ARG may be `(command)` evaluated at completion time, descriptions first-class; Tab opens pager (fish 4.9.3, https://fishshell.com/docs/current/completions.html).
- **nushell**: completer closure returns `{value, description}` records for positionals and flags; `external_completer` fallback; `@complete external` (https://www.nushell.sh/book/custom_completions.html).
- **carapace**: YAML/JSON spec (`carapace.sh/schemas/command.json`), 1005 completers (V149); bridges bash/zsh/fish/inshellisense (annex §2).
- **Fig → Amazon Q Developer CLI**: Fig sunset 2024-09-01 (https://fig.io/blog/post/fig-is-sunsetting); code and specs are now Amazon Q Developer CLI, "formerly known as Fig" (https://github.com/withfig/autocomplete). **inshellisense** (Microsoft, MIT) runs Fig-compatible specs (600+ tools), `is specs validate` (https://github.com/microsoft/inshellisense).

## 2. Ghost text

- fish: muted suffix from history, completions, paths; `→`/`Ctrl+F`/`End` accept, `Alt+→` one word; Tab opens the pager (fish interactive docs).
- zsh-autosuggestions: history+completions; `→`/`End` accept, `forward-word` partial; widgets configurable (https://github.com/zsh-users/zsh-autosuggestions).
- Warp: `→`/`Ctrl+F` accept, `Ctrl+→` one component; Tab can accept, menu then on `Ctrl+Space` (https://docs.warp.dev/terminal/command-completions/autosuggestions.md).
- Copilot inline: Tab accept, Esc dismiss, `Ctrl+Right` next word (https://code.visualstudio.com/docs/editing/ai-powered-suggestions, 2026-12-15).

Invariant: **Enter never accepts the ghost** (it executes); accept via cursor key or Tab; partial accept by word/component. Tab = accept vs menu is the split.

## 3. Palettes and forms

- **VS Code Quick Pick**: filter + `{label, description, detail}`, `canPickMany`, multi-step; Enter accepts active (https://code.visualstudio.com/api/ux-guidelines/quick-picks).
- **fzf**: fuzzy query; `--preview` per focused line (`{}`); `-m` Tab/Shift-Tab multi; Enter confirm, Esc cancel; `fzf-tab` replaces zsh menu (fzf 0.76.0 man, Dec 2026; https://github.com/Aloxaf/fzf-tab).
- **gum choose** (`--limit`, `--no-limit`), **whiptail/dialog** menu/checklist/radiolist: stdout is the choice; no filter or candidate computation (gum README 2026-10-14; whiptail(1)).
- Prompt libraries, `npm init`, `gh` interactive: fixed questions, bracketed defaults, Enter takes default (details UNVERIFIED).

## 4. NLP: filling and asking

- **Rasa forms**: `required_slots` asked in order, first empty next; `validate_<slot>` rejects and re-asks (https://legacy-docs-oss.rasa.com/docs/rasa/forms/).
- **AmbigQA** (EMNLP 2020): 14,042 NQ-open questions, over half ambiguous; all answers, rewritten per interpretation (https://aclanthology.org/2020.emnlp-main.466/).
- **CLAM** (2022-12-15): classify ambiguity first; clarify only then — unnecessary clarification is a failure (https://arxiv.org/abs/2212.07769).
- **CAmbigNQ** (EMNLP 2023 Findings, 2023-10-25): detect ambiguity → generate clarification question → answer (https://arxiv.org/html/2305.13808v2).
- **Horvitz, CHI 1999**: mixed-initiative — act or ask under uncertainty, weighing user cost, wrong-guess cost, interruption; undo, direct invocation (https://erichorvitz.com/chi99horvitz.pdf). Our rule: act if `P(unique)·value − cost(wrong) > cost(ask)` — cardinality + confidence floor, not a model threshold.

## 5. Types and grammars

- **Nushell**: `int`, `string`, `bool`, `date`, `filesize`, `duration`, `list`, `record`, `table`, `cell-path`; signatures check literal args at parse time (`def f [x: list<int>]`, `oneof<int, string>`) (https://www.nushell.sh/book/types_of_data.html).
- **Elvish**: completion returns `edit:complex-candidate $stem &display= &code-suffix= &style=` values — metadata as data (https://elv.sh/ref/edit.html).
- **PowerShell**: validates before run — `ValidateSet` (drives tab completion), `ValidatePattern`, `ValidateRange`, `ValidateLength`, `ValidateCount` (https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_functions_advanced_parameters, 2026-08-11).
- **carapace-spec** is JSON Schema 2020-12 for commands; jdx **usage** adds `effect read|write|destructive` per flag (annex §2).
- **tree-sitter**: incremental, error-recovering parse per keystroke; `(ERROR)` and zero-width `(MISSING)` nodes queryable (https://tree-sitter.github.io/tree-sitter/). Parse partial input to locate the cursor.

## 6. Safety

- **Permission gates**: Claude Code `allow`/`ask`/`deny`; project allow only after workspace trust (https://code.claude.com/docs/en/permissions, 2026-12-18). Codex CLI: approval policy (`on-request`, `never`; `untrusted` retired) × sandbox (`read-only`, `workspace-write`, `full-access`) (https://developers.openai.com/codex/concepts/sandboxing). Proposal ≠ permission.
- **Plan then apply**: `terraform plan -out`, `show`, `apply saved.tfplan` (stale refused) (https://developer.hashicorp.com/terraform/cli/commands/plan, 2025-11-19). `git add -p` is granular hunk picking.
- No mainstream completion engine filters candidate paths (UNVERIFIED). Ours denylists `/`, `/bin`, `/sbin`, `/usr/bin`, `/usr/sbin`, `/etc`, `/System` for write/install (canonicalise symlinks and `..` first); read slots still see them, tagged read-only.

## 7. Unique vs ambiguous

- **git**: short object ≥4 hex (`MINIMUM_ABBREV`, git-rev-parse(1)); non-unique prefix errors with candidates (`--disambiguate`; listing improved in 2.18, 2018).
- **docker**: one match or "Multiple IDs found with provided prefix" (moby `container/view.go`; issue #38345, 2018-12-11).
- **kubectl**: exact match first, else prefix matches (kubectl `describe.go`); ambiguous short CRD names warn (PR #110218, 2022-05-25).

Pattern: exact > unique prefix above a minimum length > list; extend `E_AMBIGUOUS` (≤5) from cells to slots.

## 8. Ten prior systems

| System (date) | Surface | Candidates / ranking | Accept | Ambiguity |
|---|---|---|---|---|
| fish 4.9.3 (2026) | inline ghost + pager | history, completions, paths; recency | →/Ctrl+F whole; Alt+→ word; Tab pager | Tab pager lists all |
| zsh-autosuggestions | inline ghost | history (+completions); recency | →/End whole; forward-word partial | ghost only; next on repeat |
| Fig → Amazon Q CLI (sunset 2024-09-01) | inline + menu | spec tree + generators; spec order | Tab/Enter | menu with descriptions |
| inshellisense (MIT) | inline + menu | Fig-compatible specs, 600+ tools | Tab | menu rows |
| carapace | popup | 1005 Go completers, specs, bridges; order | Tab | list |
| fzf + fzf-tab (0.76.0, Dec 2026) | popup | fuzzy score | Enter; Tab/Shift-Tab multi | full list; preview |
| VS Code Quick Pick | popup | filter over label/description/detail | Enter; `canPickMany` | full list |
| Warp | inline ghost + menu | history + completions; recency | →/Ctrl+F; Ctrl+→ partial; Tab configurable | menu on Ctrl+Space |
| Copilot inline (2026-12-15) | inline ghost | model; no list | Tab; Ctrl+Right word; Esc | alternates cycled (keys UNVERIFIED) |
| gum choose / whiptail menu | full-screen menu | input order; no filter | Enter | all visible |

## 9. Proposal: a slot grammar

`Slot { kind, type, source, min, max, effect, hint }` in the verb schema / capability card.

| Kind | Domain and check |
|---|---|
| `enum(cell)` | finite cell domain or config schema; membership |
| `path` | graph paths, file/dir, optional glob; canonicalised |
| `regex` | must compile; presets only |
| `date` | NL → typed date; presets (today, −7d…); timezone |
| `integer` / `math` | expression evaluated in the language; range from schema |
| `tool` | registry state: available (PATH-verified), installed (owner), installable (catalogue, marked); switches from tool card |
| `expr` | any language expression; parsed with slot grammar; result type must unify (Nushell-style) |
| `chain` | nested composition `a.b where c \| f`; resolved recursively, value is a pipeline |
| `condition` | boolean predicate over cells/facts |
| `env` / `config` | value from the planes with origin; session env union |
| `filetype` | host MIME/UTI universe filtered to types present in scope — not every registered type |

**Computation.** Three generators return `Candidate {value, display, description, origin, provenance (documented|verified|observed|inferred), effect, support}`: **graph** (cells/edges there; history as `@recent` suggestion only), **catalogs** (verb schemas, tool cards, carapace/usage completions, MIME/UTI, package catalogues, date/regex presets), **toolchain** (shells, versions, merged env, PATH). Pure, cached per (verb, slot, prefix), no network calls; installable tools from cached catalogues only.

**Ranking** (no model): filter type → prefix → safety, then `match (exact 1.0 / prefix 0.8 / fuzzy 0.3–0.6) × provenance (verified 1.0, observed 0.9, documented 0.8, inferred 0.4) × context (cwd 1.2, recent 1.1) × capability fit (R168 weights)`; ties by specificity then alphabetical; stable across redraws.

**Cardinality.** 1 valid → silent fill; 2–5 → ghost of top, popup on Tab; >5 → popup only, filtered, "… n more"; inline ≤ 5.

**Unique detection.** `V = {c : parse ok ∧ type unifies ∧ safety ok ∧ in domain}`. Silent iff `|V| = 1`, provenance ≠ inferred, effect = read; otherwise always show. "Exactly one valid fill" is enumeration; the confidence floor only forbids silent *inferred* fills.

## 10. Ghost / popup interaction

- Ghost: suffix-only `muted`; after 120 ms idle or |prefix| ≥ 3; erased on input.
- **Tab** accepts a unique ghost, else opens the popup. **↑/↓** move, updating ghost and preview. **Enter** writes the selected value; on the last slot it runs after preview/confirm for write/destructive; never executes partial input while the popup is open. **Alt+→ / Ctrl+→** accept one component (path segment, word, chain field). **Esc** closes popup → dismisses ghost → clears slot, in that order. **Ctrl+E** edits raw. **`? `** at an empty slot: the rest is natural language, parsed by the same engine and constrained to the slot type.
- Preview: `will run:` line (argv, cwd, env delta, effect) recomputed as selection moves; dry-run badge when effect ≠ read; write/destructive Enter opens the staged plan/diff and confirm (§15.9).
- Ambiguity: ghost shows rank 1; a `2/5` counter stays visible whenever |V| > 1, so the ghost never looks singular while ambiguous; popup rows carry provenance and effect badges.

## 11. Safety filters

- **Path denylist** for write/install: `/`, `/bin`, `/sbin`, `/usr/bin`, `/usr/sbin`, `/etc`, `/System`, and canonical paths inside another package manager's prefix, after resolving symlinks and `..`.
- **Specificity budgets**: filetypes only from types present in scope; tools only from registry states; switches only from tool cards; env/config keys only those referenced by verb/cell or session env — never all of `environ`; date/regex presets short.
- **Inherited env unions**: for an env slot or shell tool, offer component graph env ∪ session env ∪ minimal required (`TERM`, `PATH`, `LANG`/`LC_*`, `HOME`, `TMPDIR`), with origin; `TERM` and `ENV` (POSIX) are inherited by dry-run/install shells, never editable.
- **Provenance floor**: silent fill needs provenance ≥ observed; inferred candidates popup-only, labelled.
- **Effect gating**: read candidates preview then accept; write/destructive pass preview → confirm; permission is separate from proposal (Claude Code / Codex).

