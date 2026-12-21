# Natural language → verified system operations: prior art and planning patterns

Research annex, round 6, 2026-12-21. `host` = measured here (macOS 27.3); `UNVERIFIED` = not
primary-confirmed; docs accessed 2026-12-21 unless dated.

## 1. Prior art (a) — comparison

| System | Gate / preview | Lesson |
| --- | --- | --- |
| Open Interpreter | diff review before edits; no typed plan | per-block approval gave way to whole-diff review |
| ShellGPT, aichat | `-s` executes after interactive confirm (`--no-interaction` escapes); aichat adds tools/agents/REPL | ask by default; REPL front ends |
| Warp | prompts on risky commands; denylist beats allow; Agent Decides / Always allow | risk tiers + non-overridable denylist |
| Amazon Q CLI (now Kiro, UNVERIFIED) | approval per tool; trusted-tools list | trust per tool and verb |
| Copilot CLI | manual; `--allow-tool`, `/yolo`, `/permissions assisted` (LLM classifier), `/reset-allowed-tools` | three tiers, revocable grants |
| Gemini CLI | folder trust, Seatbelt profiles, sandbox-expansion dialog | sandbox is enforcement, approvals the UX |
| Claude Code | read-only first; fail-closed on unanalysable commands; Accept Edits auto-approves `rm/mv/sed`; bypass only in containers; plan mode | fail-closed matching; plan before edit |
| Codex CLI | `approval_policy` × `sandbox_mode` (`read-only`/`workspace-write`, no network default) | writing vs asking are orthogonal axes |
| OpenHands | sandboxed runtime | sandbox, not prompt, bounds the agent |

Convergent: read-only default, per-action gate with revocable grants, OS sandbox,
look-before-edit; **none** ships a typed plan with postconditions.
**NL2Bash** (LREC 2018): 12,609 pairs collected, 9,305 kept; best top-1 49% structure, 36% full
command; errors = rare utilities, flags, argument formatting — "commands often remain executable
despite semantic errors". **Terminal-Bench 2.0** (arXiv:2601.11868, 2026-01-17): 89 tasks, frontier
<65% — verification, not trust, carries it.

## 2. Plans, DAGs, transactions

- **ReAct** (arXiv:2210.03629): thought/action interleaving re-sends each thought — the token
  burn. **Plan-and-Solve** (arXiv:2305.04091): plan first. **Reflexion**
  (arXiv:2303.11366): post-mortem → verify→report→replan.
- **LLMCompiler** (arXiv:2312.04511): planner emits a **DAG**, ready nodes dispatch in parallel;
  reports up to **3.7× speedup, 6.7× cost saving, ~9% accuracy** over
  ReAct.
- **PDDL** (McDermott 1998) + LLM+P (arXiv:2304.11477): keep precondition/effect/typed arguments.
- **Schemas**: OpenAI function calling (2023-06-13) and Structured Outputs `strict: true`
  (2024-08-06) moved argument validity into the API. MCP tools carry `inputSchema` +
  `readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint` (MCP 2025-06-18): publish
  these per intent command.
- **Durable execution**: LangGraph checkpoints + `interrupt`; Temporal — "the loop is a Workflow,
  each model and tool call an Activity, a crash resumes the conversation instead of restarting";
  Step Functions `Retry`/`Catch`, `.waitForTaskToken`, `Map`.
  **Saga** (Garcia-Molina & Salem 1987): no isolation, so each step needs a compensating action.
- **Shell transaction** = plan id + per-step idempotency key (Stripe `Idempotency-Key`) +
  checkpoint after each step + declared compensations. Installing a package or emptying trash has
  no inverse: `compensable:false`, named in the confirmation.

## 3. Preview, delete, rollback

| Mechanism | Verified behaviour |
| --- | --- |
| `rsync -n`, `-c`, `--itemize-changes` | host rsync is openrsync 2.6.9-compatible; flags present |
| `cp -n` | **not a dry run**: `man cp` "Do not overwrite an existing file"; cp has none |
| git | `clean -n`, `add -n`, `rm -n`; `-n, --[no-]dry-run` |
| find | prints by default → pair `-print` with a separate `-delete`; host BSD find rejects `-newermt` |
| rmlint 2.11.0 / fdupes 2.5.2 | rmlint `-n, --[no-]dry-run`; fdupes has none; `-d` prompts |
| Trash | macOS `/usr/bin/trash`; freedesktop Trash spec; trash-cli; `gio trash` — emptying trash is the explicit second step |
| Snapshots | APFS local (`tmutil localsnapshot`; host has 2026-12-19/20), `diskutil apfs listSnapshots`, `cp -c`; btrfs snapper `undochange`; zfs `rollback`/`diff` |

`-n` varies and is partial (`cp -n` is a trap); the authoritative preview is the engine's typed
diff (§12).

## 4. Capability provisioning

| Runner | No global install | Privilege | Cold start |
| --- | --- | --- | --- |
| pkgx | yes (cache); mise backend | none | UNVERIFIED |
| `nix run nixpkgs#x` / `nix shell` | yes, flakes + cache | none | **1.35 s** (hello, nix 2.36.1) |
| `uvx tool` | yes, ephemeral venv | none | **0.57 s** (pyfiglet, uv 0.14.0) |
| `npx --yes tool` | yes, npm cache | none | **1.40 s** (cowsay) |
| `mise x tool@v -- cmd` | yes, aqua/asdf/pkgx backends | none | not installed |
| `brew install` (`-n` dry-run) | no, global keg; casks may need sudo | user | download |
| `apt-get install -y` / `dnf -y` | no; `DEBIAN_FRONTEND=noninteractive` | **root** | UNVERIFIED |
| aqua / hermit | per-project pin and shims | none | UNVERIFIED |
| `docker run --rm` | container only; mounts, uid, network | docker group | seconds |

Host: brew, nix, uv, docker, trash, gio, fdupes, rmlint present; mise, pkgx, hermit absent. Order: no-root runner (uvx, npx, nix run, pkgx, mise) → brew → system manager on
separate confirm; pin versions. Detect via `command -v`/`type -P`, `man -w`, `--version`; bind the
absolute path so PATH drift cannot change what runs.

## 5. Grounding the intent in host state

Host probe (Safari download):

```
com.apple.quarantine  0083;6aff6b74;Safari;CA585254-…
0x6aff6b74            = 2026-11-19 21:34:44 UTC
kMDItemDownloadedDate = "2026-11-19 21:34:44 +0000"
kMDItemWhereFroms     = ("https://clawhub.ai/api/v1/…/openclaw-integration.md…")
stat %SB              2026-11-19 22:34:44 CET (birth time)
```

Three "downloaded" signals: `kMDItemWhereFroms`, quarantine xattr (hex field = Unix epoch here;
old macOS used Mac-absolute, UNVERIFIED), path under `~/Downloads`.
`kMDItemFSCreationDate` can be null or later. "Recent" = absolute cutoff fixed at plan time over
`max(DownloadedDate, birth, mtime)`; BSD find lacks `-newermt` (GNU has it, `-printf %W`); Linux
birth is `statx` (`stat %w`), atime unreliable under `relatime`; `recently-used.xbel` records GUI
opens, not downloads. "Photos" = `kMDItemContentTypeTree == "public.image"`, not suffix. "My
photos archive" resolves via `fs` + semantic index; ask on zero or two matches.

## 6. Outcome verification

Predicates per step, engine-evaluated: exists/absent, exact name set, count (`find … | wc
-l` = planned `outputs.count`), bytes (`du -sb`; `du -sk` macOS), content (`rsync -c
--itemize-changes` twice, second empty; sha256 manifest; `diff -rq`). Copy Terraform's contract:
plan shows +/~/- counts, apply prints "N added, N changed, N destroyed"; mismatch = failure.
Ansible adds `--check --diff`, ok/changed/failed, idempotence = "second run, changed=0". For
`index … by day`: one output per day partition, row count = input, schema validates, source hashes
unchanged.

## 7. Token cost

LLMCompiler: up to **6.7× cost saving, 3.7× latency** vs ReAct. SWE-agent (arXiv:2405.15793):
12.47% of 2,294 SWE-bench tasks vs 3.8% prior best; early steps are dominated by
localization/reproduction; unresolved runs hit the $4 cap — exploration is the cost. Terminal-Bench
<65%: saving must come from planning, not a longer loop.

## (b) Recommended architecture

```
text | structured Intent{verb, targets, dest, constraints}
  → ground via fs resolver + recall (§13) + Spotlight/xbel; score ambiguity
  → capability: bin domain (§9.7), else pipeline (e); switches via §10.6 schemas, §17 planes
  → plan: typed steps, DAG deps, predicted pre/postconditions from the graph (§9)
  → dry-run: engine diff (authoritative) + tool -n (cross-check)
  → confirm: diff, counts, irreversibles, install cost; §18.2 grant or human
  → execute: job per step; snapshot before, checkpoint after (§12.6)
  → verify predicates → else stop, compensate, report
  → report: counts, checks, changed, undo handle, residual risk
```

`intent` is a §10 verb, not a new surface. Mutating steps ride the §12 gate (plan→diff→
confirm→commit); undo §12.6; nouns via §13; domains `pkg`, `bin`, `env`, `fs`, `shell`, `jobs`
(§9.5–9.7); switches §17; §14.2 MCP exposes `intent`/`plan`/`apply` with the same schema so an
agent gets a plan object, not a shell loop; §16 journals plan, approval, checks. `apply(plan_id)`
re-validates against the current graph (CAS, §11.4).

## (c) Plan / step schema sketch

```json
{"plan": {"id": "p-…", "intent": "…", "anchor": "epoch|hash", "created": "…Z",
          "snapshot_id": null, "policy": {"ask": ["destructive","root"]}, "steps": ["s1","s2"]}}
{"step": {"id": "s1", "op": "move|copy|delete|install|index|transform",
  "tool": "/opt/homebrew/bin/…", "argv": ["…"], "env": {"X": "…"}, "cwd": "…",
  "inputs": ["/path"], "outputs": ["/dest"], "depends_on": [],
  "preconditions": [{"kind":"count","path":"…","eq":42}, {"kind":"space_gte","bytes":0}],
  "postconditions": [{"kind":"count","path":"…","eq":42}, {"kind":"hash","path":"…","sha256":"…"},
                     {"kind":"absent","path":"…"}],
  "dry_run": {"argv": ["rsync","-n","…"], "expect_empty": true},
  "undo": {"op":"trash_restore","ref":"…"} | null,
  "retry": {"max": 0, "on": ["EBUSY"]},
  "on_fail": "abort|continue|ask|compensate",
  "idempotency_key": "p-…/s1", "compensable": true}}
```

`argv` is an array, never a shell string (§10.8); postconditions are engine-evaluated
predicates; `undo: null` forces a confirm.

## (d) Failure and ambiguity policy

Ask (one yes/no, with default) when: target set empty or anchors tie; destructive with `undo:
null`; root/global install; two candidate roots ("photos archive"); budget exceeded; postcondition
unmeasurable; no schema-backed flag. Assume when: read-only or inside a declared root with
snapshot undo; one exact name match; re-run of an approved plan (same hash) — and print "assumed
X".

## (e) Feasibility pipeline (tool missing or unknown)

1. Probe `command -v`/absolute path → `--version`, `man -w`; present → bind.
2. Known `bin` adapter → switch schema; never guess flags from the name.
3. Search `pkg` metadata (brew JSON, apt-cache, nix search) + semantic index (§13.7); choose
   no-root runner → brew → apt/dnf.
4. Simulate (`brew install -n`, `nix build --dry-run`, `apt-get -s`): version, size, latency,
   reversibility.
5. Confirm, install to cache, re-probe, rebind path, `compensable:false`.
6. No provider → report unsupported and what was searched; never fall back to an untyped string.

## Sources

NL2Bash: arxiv.org/abs/1802.08979 (= aclanthology.org/L18-1491). Terminal-Bench 2.0:
arXiv:2601.11868. ReAct 2210.03629 · Plan-and-Solve 2305.04091 · Reflexion 2303.11366 ·
LLMCompiler 2312.04511 · LLM+P 2304.11477 · SWE-agent 2405.15793 · OpenHands 2407.16741 (all
arxiv.org/abs/). OpenAI function calling
(openai.com/index/function-calling-and-other-api-updates, 2023-06-13), Structured Outputs
(…/introducing-structured-outputs-in-the-api, 2024-08-06). MCP spec 2025-06-18 (`ToolAnnotations`).
LangGraph docs.langchain.com/oss/python/langgraph/durable-execution; Temporal
docs.temporal.io/evaluate/use-cases-design-patterns; Step Functions
docs.aws.amazon.com/step-functions/latest/dg/sfn-saga-pattern.html. Agent docs:
docs.openinterpreter.com · github.com/TheR1D/shell_gpt · github.com/sigoden/aichat ·
docs.warp.dev/agents/capabilities/agent-profiles-permissions · docs.github.com/en/copilot (CLI
allowing-tools) · docs.aws.amazon.com/amazonq · github.com/google-gemini/gemini-cli ·
code.claude.com/docs/en/security · developers.openai.com/codex/concepts/sandboxing. Host probes:
man pages, `--help`, `mdfind`, `mdls`, `xattr`.
