# 2-R43 — The lingual vendoring study: floors and caps, today's adequacy, the system-level index, the test cases

| Field | Value |
|---|---|
| **Item** | Phase 1.x — lingual vendoring study (study part 1): web research, soft floors/caps per kind, corpus-wide adequacy audit, system-level lingual index, test case design. Companion protocol: `docs/3-implementation/26-lingual-vendor-protocol.md` (draft v0.1) |
| **Status** | complete (research + measurement); no model run in this round; the ultra-tier produce is specified, not executed |
| **Basis** | `data/cards` schema v1.1 (9,503 cards, 94,569 options, 3,019 env records, 2,018 config records); `data/programs` 8 snapshots (alpine is absent from `data/programs` in this checkout); `labels/short-label-map.json`; `docs/2-research/data/program-surface/{EVAL-set-150,RUNTIME-set}.jsonl`; `2-R26`, `2-R30`, `2-R35`, `2-R39`, `2-R40`, `2-R41`, `2-R42` |
| **Artifacts** | `LINGUAL-floors.json`, `LINGUAL-audit.json`, `LINGUAL-system.json`, `LINGUAL-web.json`, `LINGUAL-cases.json` (all under `docs/2-research/data/program-surface/`); code `probes/lingual/{audit.py,floor_check.py,system_index.py,cases.py}` |

---

## 1. Verdict

**1. The floors are per kind, soft, and conditional; the only measured number is the 400-word card
band.** Seventeen kinds are defined in `LINGUAL-floors.json`: the card description keeps the 2-R30
§7 rule (floor 400 only where the document holds ≥ 400 available words, target
clamp(round100(available), 400, 1000), cap 1000), and every other kind gets a floor equal to the
shortest text that can state its aspects (option description 6 words / target 14 / cap 40; option
value 4/10/30; env var 6/20/50; config path 5/15/50; system knob 8/25/60; graph node 3/8/15; edge
4/12/25; query verb 5/12/30; intent class 3/10/20; error class 4/12/30; example 3/8/20 ≤ 300
chars; lexicon term 1/3/5 with a ≤ 25-word definition; synopsis 4/14/40; usage 1–3 invocations ≤ 30
words; outcome 8/20/60; label 1–3 words). Rows are marked **E** (evidence id exists), **M** (mix) or
**C** (convention) — 6 of 17 are convention and 5 mixed, so the numbers are proposals to be tuned on the
produce, not findings. The gate: mean sentence support ≥ **0.80** (the ultra tier's 0.844 median
passes 53/53, the 2B's 0.609 passes 44/53), per-sentence drop below 0.6, **0 invented terms**
(closed-world), literal support 1.0, aspect checklist, no template, declared-field agreement.

**2. Today's text is extractive and thin, and the thinness is worst where the volume is.**
`description`: p10 6 / p50 119 / p90 964 words; 24.2 % (2,297/9,503) in the 400–1000 band, 33.3 %
under 40 words, 249 empty. `option.description`: p50 **6** words, p10 2, 6.6 % empty, 58.1 % ≥ 6
words, only **16.1 %** meet word floor + action verb + a named literal; value kind is stated in
11.4 %, a default in 7.4 %, an interaction in 7.8 %; 26.0 % of labels are `short-x` placeholders;
the 32,610 valued options repeat the option text verbatim as their value description (100 %).
`env_vars`: p50 20 words but only 14.1 % state ≥ 3 of the 4 aspects (effect 55.5 %, type 51.2 %,
default 22.6 %, precedence 11.9 %); 0.7 % state all four. `config_files`: p50 7 words, 215 empty,
9.9 % carry what-is-read **and** format; precedence 3.8 %. `outcome`: **96.5 %** (9,169/9,503) carry
the builder's template sentence ("Runs and writes its primary output to standard output. No
exit-status section is documented…"), p10 = p90 = 19 words; exit status is documented on 3.5 %.
The card-level narrative is thus the only thing the corpus really has; the operational surface
(env/config) and per-option text is a placeholder.

**3. What this implies for the vendoring produce.** (a) It is **two produces, not one**: the card
description (2,308 cards have `available_words ≥ 400`; 2,297 are in band) and the record-level text
(94,569 options, 3,019 env, 2,018 config). The second is 100× the volume and is where the gate pays
— 84 % of option texts would fail the proposed floor today. (b) Records must be anchored on the
option's own quote span, not on the whole document: the evidence for an option is 1–3 lines and the
ultra tier's document-level produce (2-R42, 112 s / card) does not scale to 100k records — an
estimate from the measured throughput (120 prompt tok/s, 14 gen tok/s at `-ncmoe 8`) is ~4 s per
anchored record, ~105 h for 94.5k options on this host (~58 h with the wired limit raised).
**UNVERIFIED estimate** — needs a 50-record timing probe. (c) `outcome` must lose the template: it
is 96.5 % boilerplate and no gate we propose can pass it as written. (d) The lingual layer cannot
repair missing records: the GNU `sed` card lists none of `-n -e -f -i -E` although the manual has
all five (6 families), and 2,895 cards record `man_used` with `n_man_opts = 0` (1,250 of them also
have `help = 0`) — a parse question to check before spending model time on text for records that
do not exist. **UNVERIFIED**: whether the 2,895 is a parse miss or pages without option lists.

**4. The system level is documented better than expected, with a clean gap list.** man 5 format
pages exist in every family (197 macOS, 248–364 per Linux family); 36 macOS key pages parsed with
their NAME descriptions (`launchd.plist(5)` 5,624 words, `ssh_config(5)` 11,761, `sudoers(5)`
30,034, `pf.conf(5)` 16,165 …); 51/51 key Linux pages in ubuntu/debian/arch/nixos (45 opensuse, 30
gentoo, 0 alpine), with `os-release(5)`, `systemd.unit/exec/service(5)`, `ssh_config(5)`,
`sysctl.d(5)` present and `sudoers(5)` absent from the ubuntu snapshot. Of 82 knobs, 74 have a man 5
page, a card env record, or a named mention in a program page; **8 have nothing**: `kern.maxfiles`,
`iogpu.wired_limit_mb`, `/etc/vconsole.conf`, `/etc/profile.d`, `/etc/ld.so.conf.d`,
`DYLD_LIBRARY_PATH`, `DYLD_INSERT_LIBRARIES`, and the `defaults` domains (`com.apple.dock`,
`com.apple.finder`, `NSGlobalDomain`) — T6/curated candidates (protocol 25 §3.2). 33/33 macOS and
27/29 Linux system tools are cards (the T2 enumerators).

**5. The cases.** The standard layer is the existing 150-doc set and the 71-case runtime set
(reused unchanged). 44 new cases were authored and **all 44 check clean** against the corpus
(`probes/lingual/cases.py --check`): 21 canonical (`ls -la`, `cp -R`, `chmod u+x`, `grep -r`,
`curl -O`, `tar -xzf`, `ssh -i`, `lsof -i`, `du -sh`, `tail -f`, `sort -nr`, `wc -l`, `df -h`,
`ps -ef`, `kill -9`, `sed -i`, `tar -czf`, `grep -v`, `find -name -mtime`, `whoami`,
`scutil --set`), 23 diverse (`comm -3`, `join -t`, `od -A -t -N`, `cut -d -f` on `/etc/passwd`,
`sysctl name=value` / `-w`, `defaults write/read`, `launchctl print -w`, `visudo`, `path_helper`
`/etc/paths.d`, `xargs -I`, `dd if= of= bs=`, `printf` escapes, `awk -F`, `sed -n` range,
`stat -f` vs `-c`, `nc -z`, `systemctl`, `/etc/hosts` system intent, `sysctl.d` persistence, a
3-turn chain). Three cases exist only to mark record gaps: `defaults write`, `launchctl print`
and `find -name` have no record to resolve to (cards have no subcommand or expression field).

---

## 2. Method

| step | command | result |
|---|---|---|
| audit | `python3 probes/lingual/audit.py` | `LINGUAL-audit.json`, 9,503 cards, 12.3 s, no sampling; regexes and word counter recorded in the file |
| floor check | `python3 probes/lingual/floor_check.py` | `LINGUAL-audit.json → floor_check` (records meeting the proposed floors) |
| system index | `python3 probes/lingual/system_index.py` | `LINGUAL-system.json`, 8 snapshots, 82 knobs, 36 macOS man 5 pages, 51 key Linux pages per family |
| cases | `python3 probes/lingual/cases.py --check` | 44 cases, `bad: []` |
| web | `web_search_plus` (auto/exa/brave) + `web_extract_plus` (parallel), 39 sources | `LINGUAL-web.json` with claim + strength per source; all URLs checked with curl (36 × 200; 3 bot-blocked and read via snippets) |

Every audit metric is a regex on a card field (base: records with non-empty text); the definitions
sit in `LINGUAL-audit.json → definitions`. Nothing in this round is model-generated.

## 3. A — Web research (what the evidence says)

Full claims and URLs: `LINGUAL-web.json` (39 sources, ids W01–W39). Summary of what bears on us:

**A1 Tool/function/argument descriptions.** Official guidance agrees on content and on
concision: describe the tool as you would to a new hire, make implicit context explicit, name
parameters unambiguously, use enums for closed sets, keep the docstring "informative and concise"
(W01, W02, W03, W04). The single strongest empirical result is the BFCL ablation (W05): removing
each piece of the schema in turn costs **only** when the *parameter descriptions* go — the loss is
argument construction on the few parameters whose description was the only statement of an allowed
value, a format or an entity type; constraints moved into the schema restore all four models, while
moving them into the tool description restores only two of four; removing the statement of what a
tool does collapses selection everywhere. The MCP-smell study (W06, 856 tools, 97.1 % with at
least one smell, 56 % failing to state purpose) turns this into a six-component rubric (purpose,
usage guidance, limitations, parameter explanation, completeness, examples) and shows the cost of
over-writing: augmenting all components raised task success by 5.85 pp but execution steps by
67.46 % and regressed 16.67 % of cases; compact variants kept the reliability. Length is also a
fairness surface: small description edits move usage share by >10× (W07, 17 models), so the text
must follow one gated house style rather than per-record optimisation. A Shapley ablation over MCP
servers (W14) finds descriptions matter for models above 7B — our producer is 35B, our runtime 2B.
Tool documentation alone beats demonstrations for zero-shot use (W09), and synthetic API pools need
dual verification (W11).

**A2 Prompt compression and context.** Compression is real but it is a *token-level* shortener:
LLMLingua reaches 20× (W16), gist tokens 26× (W17, needs training — not on our frozen stack).
What matters more is position and length: "lost in the middle" (W18) — accuracy is U-shaped in
position, the middle is lost; "context rot" (W19, 18 models) — accuracy varies with input length
even on simple tasks and advertised context ≠ effective context. Consequence for us: the asset is
a short, front-loaded text; the what comes in the first sentence; details after; and the caps are a
context budget, not just a style rule.

**A3 CLI documentation.** The conventions are explicit and old: GNU `--help` prints brief
invocation documentation; help must be "meaningful enough to go beyond a crude list of unexplained
option letters" and "concise, yet complete" (W21); POSIX 12.2 fixes the SYNOPSIS notation (W22);
man-pages(7) fixes section order and content — NAME, SYNOPSIS, DESCRIPTION, OPTIONS, EXIT STATUS,
ENVIRONMENT, FILES, EXAMPLE (W23); clig.dev adds examples and actionable errors (W24). Empirically,
the quality attributes practitioners report as most lacking are **up-to-date-ness, preciseness and
use of examples** (W25); CLI usability studies show documentation and error text drive task success
(W26, W27); tldr-pages exists because man pages are long and option-dense (W28). Our corpus's
placeholder labels (`short-a`) are exactly the "unexplained option letters" the standard forbids.

**A4 Attribution and faithfulness.** AIS defines the target (a generic listener would agree the
output is fully supported) and is the strictest reading (W29); FActScore makes it atomic (W30);
SummaC (W31), AlignScore (W32) and QAFactEval (W33) are trained or QA-based sentence-level
scorers. We keep the **lexical sentence-support gate** inline (it is what separated 0.844 from
0.609 in 2-R42 and costs nothing) and recommend a SummaC-ZS check as a periodic audit; the
invented-term (closed-world) check stays the other half of the gate.

**A5 Structured output.** Grammar guarantees shape (W35, W36, W37) and cannot guarantee truth;
strict format constraints degrade reasoning (W34: tighter formats, more degradation). Our own
2-R30 §9 found a llama.cpp grammar length cap ignored above 2,000 chars. Division: grammar for
ids, enums, booleans, option forms; free text for prose, validated after.

**What the evidence does not give**: a numeric floor. No study measures "a description needs N
words"; the literature gives the *aspects* and the *cost* of length. All 8 convention rows in the
floors table are therefore marked C, and the produce should report the distribution of pass rates
per row so the owner can move them.

## 4. B — Floors and caps proposal

The table is reproduced in protocol 26 §3 and lives in `LINGUAL-floors.json` (with the per-kind
aspect tests, rubric items, precision rule and gate per kind). The sixteen aspects across kinds
collapse to five:

1. **purpose / action** — first words say what it does (W01, W05);
2. **value kind, constraint, unit** — the only thing whose removal costs every model (W05, W02);
3. **default and precedence** — our card data and protocol 25 layers; convention, no external study;
4. **interaction / restriction** — implies, overrides, ignored, incompatible (W06 limitation);
5. **examples** — the quality attribute most often missing (W25, W28).

Rules: floors are soft (`below_floor`, `available_words`, no padding); the card description floor is
conditional on `available_words ≥ 400`; caps cut at a sentence boundary or reject a synth record;
precision = literal support 1.0 + no vague quantifiers for value sets + no new nouns; the gate is
the six rules of protocol 26 §5.

The **budget** consequence: at target (14 words) the 94,569 option texts are ~1.3 M words; at cap
(40) ~3.8 M words. Probability of the corpus being read whole is zero, so the store is an index,
not a book — the coverage queries in protocol 26 §9 are the interface.

## 5. C — Adequacy audit of today's texts

Per field (all cards; p10/p50/p90 in words; aspects as % of records with non-empty text unless
stated). Full numbers, per-family splits and the failing examples are in `LINGUAL-audit.json`.

| field | n | p10 / p50 / p90 | empty | meets proposed floor | aspect coverage |
|---|---:|---|---:|---|---|
| description | 9,503 | 6 / 119 / 964 | 249 | 24.2 % in 400–1000; 66.7 % ≥ 40 words | span-backed 97.4 %, names a literal 74.9 %, mentions default 41.6 % |
| synopsis | 9,503 | 5 / 14 / 34 | 221 | — | — |
| usage invocations | 15,111 | — | 2,532 cards have none | — | — |
| outcome | 9,503 | 19 / 19 / 19 | 0 | 0 % (template) | template 96.5 %, exit documented 3.5 % |
| option.description | 94,569 | 2 / 6 / 29 | 6,230 (6.6 %) | 58.1 % ≥ 6 words; **16.1 %** word+verb+literal | verb 60.4 %, value kind 11.4 %, default 7.4 %, interaction 7.8 %, literal 37.6 % |
| option.value.description | 32,610 | 3 / 7 / 38 | 1,014 | 87.7 % ≥ 4 words | identical to option text 100 % |
| option.label | 94,569 | 1 / 1 / 1 | 0 | — | placeholder (`short-*`) 26.0 % |
| env var | 3,019 | 7 / 20 / 50 | 4 | 95.4 % ≥ 6 words | effect 55.5 %, type 51.2 %, default 22.6 %, precedence 11.9 %; 3-of-4 14.1 %, 4-of-4 0.7 % |
| config path | 2,018 | 0 / 7 / 30 | 215 | 70.8 % ≥ 5 words; **9.9 %** what+format | what 33.1 %, format 16.5 %, precedence 3.8 %, default 11.7 % |
| positionals | 3,454 | 0 / 17 / 58 | 452 | — | — |
| inputs / outputs | 5,267 / 9,995 | 17 / 17 ; 6 / 6 | 456 / 0 | — | — |

By family (description p50 words): alpine 39, arch 69, fedora 72, opensuse 103, gentoo 105, macos
116, ubuntu 187, debian 218, nixos 262. Option description p50 by family is in the audit file
(4–9 words everywhere: alpine 4, macOS 9, the GNU families 6). `vague` terms (`etc`, `various`, `several`, `such as`, …) appear in 2.4 %
of option texts, 6.9 % of env texts and 4.8 % of config texts.

**C.2 — system-level documentation without cards (the lingual index candidate).**
`LINGUAL-system.json`:

- **census**: man 5 pages per family — macOS 197, ubuntu 248, debian 261, opensuse 262, gentoo 248,
  fedora 344, nixos 334, arch 364. info/doc trees: arch 107/567, gentoo 105/2,462, debian 17/1,461,
  macOS 0/286, nixos 11/19.
- **macOS key pages (36)**: `launchd.plist(5)` 5,624 words, `ssh_config(5)` 11,761,
  `sshd_config(5)` 10,720, `sudoers(5)` 30,034, `hosts(5)` 555, `fstab(5)` 1,181, `sysctl.conf(5)`
  398, `passwd(5)` 994, `master.passwd(5)` empty stub (2 words), `group(5)` 739, `shells(5)` 427,
  `services(5)` 556, `protocols(5)` 516, `networks(5)` 583, `crontab(5)` 1,658, `exports(5)` 2,442,
  `aliases(5)` 1,109, `asl.conf(5)` 5,598, `syslog.conf(5)` 1,150, `pam.conf(5)` 925,
  `pf.conf(5)` 16,165, `auto_master(5)` 2,277, `ttys(5)` 1,113, `krb5.conf(5)` 3,173, `motd(5)` 139,
  `nologin(5)` 484, `snmpd.conf(5)` 11,842, `os_log(5)` 744, `xpcservice.plist(5)` 677,
  `com.apple.Boot.plist(5)` 772, `man.conf(5)` 675, `sudo.conf(5)` 3,652, `nologin(5)` … Each row
  carries whether the page has a FILES / ENVIRONMENT / EXAMPLES section (only 3 of 36 have FILES — sudoers, sudo.conf, snmpd.conf — 0 have ENVIRONMENT, 2 have EXAMPLES — the "format page" carries its keys in DESCRIPTION, not in sections named
  after them).
- **Linux key pages**: 51/51 present in ubuntu, debian, arch, nixos; 50 fedora; 45 opensuse; 30
  gentoo (no systemd pages except `systemd.link`; OpenRC); 0 alpine (no man tree in `data/programs`
  for alpine — nothing to index, a real family gap for the lingual vendor). Ubuntu has
  `systemd.unit/exec/service/timer/socket/mount/resource-control/kill/preset(5)`, `journald.conf(5)`,
  `sysctl.conf(5)`, `sysctl.d(5)`, `os-release(5)`, `resolv.conf(5)`, `nsswitch.conf(5)`,
  `login.defs(5)`, `limits.conf(5)`, `tmpfiles.d(5)`, `modules-load.d(5)`, `manpath(5)`,
  `proc_sys_*` (≈90 pages for the `/proc/sys` MIB), `ssh_config(5)`; **no `sudoers(5)`** in the
  ubuntu snapshot.
- **knob index (82)**: 74 documented, 8 with no documentation: `kern.maxfiles` (only via `sysctl`
  mechanism, no MIB description), `iogpu.wired_limit_mb` (no page anywhere — the knob 2-R42 needed
  for the wired limit), `/etc/vconsole.conf` (not in the ubuntu man5 tree), `/etc/profile.d`
  (named nowhere in the corpus), `/etc/ld.so.conf.d` (page `ld.so.conf(5)` not in the snapshots),
  `DYLD_LIBRARY_PATH`, `DYLD_INSERT_LIBRARIES` (mention only in perl/plockstat pages; `dyld(1)`
  does not name them), and the `defaults` domains `NSGlobalDomain`, `com.apple.dock`,
  `com.apple.finder` (T2 `defaults read` only; no man page by design). `/etc/paths` and
  `/etc/paths.d` are named in `path_helper(8)` (no FILES section) and in 0 cards (2-R41);
  `/etc/launchd.conf` is named in `launchctl(1)`.
- **system tools with cards**: macOS 33/33 (`sysctl`, `nvram`, `csrutil`, `spctl`, `defaults`,
  `plutil`, `scutil`, `launchctl`, `systemsetup`, `system_profiler`, `diskutil`, `networksetup`,
  `pmset`, `ioreg`, `security`, `dscacheutil`, `hostname`, `sw_vers`, `softwareupdate`,
  `path_helper`, `manpath`, `log`, `spindump`, `xattr`, `installer`, `dscl`, `kextstat`, `kmutil`,
  `bless`, `fdesetup`, `sharing`, `sysadminctl`, `profiles`); Linux 27/29
  (`sysctl`, `systemctl`, `journalctl`, `systemd-analyze`, `systemd-run`, `hostnamectl`,
  `localectl`, `timedatectl`, `loginctl`, `udevadm`, `modprobe`, `dpkg`, `apt`, `apt-config`, `rpm`,
  `dnf`, `pacman`, `apk`, `update-ca-certificates`, `update-alternatives`, `ldconfig`,
  `systemd-cat`, `systemd-path`, `systemd-tmpfiles`, `systemd-sysusers`, `resolvectl`,
  `networkctl`; missing: `syslogd`, `nixos-option`).

**C.3 — defects found while checking.** (1) GNU `sed` cards (arch, debian, fedora, nixos, opensuse,
ubuntu) list **none** of `-n -e -f -i -E`, all five present in the family's `sed.1`; `build_stats`
says `n_man_opts = 2` on a 10,516-byte page (ubuntu). The macOS card has all five. (2) 2,895 cards
record `man_used` with `n_man_opts = 0`; 1,250 of them also have `n_help_opts = 0` — the sed case
is a confirmed parse miss, the rest needs a check. **UNVERIFIED** whether the bulk is miss or
no-option pages. (3) No card has a `subcommands` field, so `defaults write`, `launchctl print`,
`systemctl show`, `find -name` have no record (cases D07, D09, D19, K19). (4) `outcome` is a
template on 96.5 % of cards.

## 6. D — Test case design

`LINGUAL-cases.json` (44 authored cases + the two standard sets by reference).

1. **Standard**: `EVAL-set-150.jsonl` (150 documents: man/help/sub-command across 9 families) is
   the source-text side of the description gate; `RUNTIME-set.jsonl` (71 intents: 7 simple, 26
   option, 13 value, 13 hostsplit, 4 refuse, 8 history; hosts macOS 28, ubuntu 25, alpine 18; gold
   54 ok / 13 unavailable / 4 refuse) is the acceptance set for "does the asset text improve the
   slot fill". Neither is re-authored.
2. **Known (21, K01–K21)**: canonical interactions with the option/operand resolution verified on
   the cards — `ls -la`, `cp -R`, `chmod u+x`, `grep -r`, `curl -O` (macOS; the ubuntu snapshot has
   no curl card), `tar -xzf`, `ssh -i` (+ `~/.ssh/config`), `lsof -i` (hostsplit: `ss -ltnp`),
   `du -sh`, `tail -f`, `sort -nr`, `wc -l`, `df -h`, `ps -ef`, `kill -9` (signal operand),
   `sed -i` (macOS card; GNU card miss), `tar -czf`, `grep -v`, `find -name -mtime` (expression
   operands, no record), `whoami`, `scutil --set ComputerName` (hostsplit `hostnamectl`).
3. **Diverse / unusual (23, D01–D23)**: `comm -3`, `join -t : -1 1 -2 1`, `od -A n -t x1 -N 16`
   (alpine od has only `-a -c`), `cut -d : -f 1 /etc/passwd`, `sysctl kern.maxfiles=4096` (macOS,
   no `-w`) vs `sysctl -w` (Linux), `sysctl kern.maxfiles`, `defaults write com.apple.dock autohide
   -bool true`, `defaults read com.apple.finder AppleShowAllFiles`, `launchctl print gui/501`,
   `launchctl load -w …plist`, `visudo`, `path_helper` / `/etc/paths.d`, `xargs -I {}`, `dd if= of=
   bs=1m`, `printf '%s\t%s\n'`, `awk -F:`, `sed -n '/a/,/b/p'`, `stat -f %z` (hostsplit `-c %s`),
   `nc -z`, `systemctl --all list-units sshd`, `/etc/hosts` (system intent, no program),
   `sysctl -w net.ipv4.ip_forward=1` (persistence = `/etc/sysctl.d`), a 3-turn chain (df → du/sort
   → rm -i).

Each case names: intent text, host, expected resolution `{program, option_forms[], value,
value_kind}`, the expected system knob if any, and a note when the host or the record is special.
`cases.py --check` verifies program + form presence on the named host; it reported three record
gaps before the cases were adjusted (sed on GNU, `test` absent on ubuntu/macOS, `sysctl -w` on
macOS — the last is real host semantics: macOS sets with `name=value`).

## 7. Sources

All 39 entries with claim text, strength and the "used for" field are in `LINGUAL-web.json`; the
list below is the citation table.

| id | source | year | url |
|---|---|---:|---|
| W01 | Anthropic, Writing effective tools for agents | 2025 | https://www.anthropic.com/engineering/writing-tools-for-agents |
| W02 | OpenAI, Function calling — defining functions | 2025 | https://developers.openai.com/api/docs/guides/function-calling |
| W03 | MCP specification 2025-06-18, Server / Tools | 2025 | https://modelcontextprotocol.io/specification/2025-06-18/server/tools |
| W04 | LangChain, Tools (docs) | 2025 | https://docs.langchain.com/oss/python/langchain/tools |
| W05 | Singh, What Do Language Models Need to Know About Their Tools? | 2026 | https://www.alphaxiv.org/abs/2611.singh2026tooldocs |
| W06 | Hasan et al., MCP Tool Descriptions Are Smelly! | 2026 | https://arxiv.org/abs/2602.14878 |
| W07 | Faghih et al., Tool Preferences in Agentic LLMs are Unreliable (EMNLP) | 2025 | https://arxiv.org/abs/2505.18135 |
| W08 | Patil et al., Berkeley Function Calling Leaderboard (ICML) | 2025 | https://proceedings.mlr.press/v267/patil25a.html |
| W09 | Hsieh et al., Tool Documentation Enables Zero-Shot Tool-Usage | 2023 | https://arxiv.org/abs/2308.00675 |
| W10 | Patil et al., Gorilla / APIBench (NeurIPS) | 2024 | https://proceedings.neurips.cc/paper_files/paper/2024/hash/e4c61f578ff07830f5c37378dd3ecb0d-Abstract-Conference.html |
| W11 | Liu et al., ToolACE (ICLR) | 2024 | https://arxiv.org/abs/2409.00920 |
| W12 | Wu et al., EASYTOOL (NAACL) | 2025 | https://aclanthology.org/2025.naacl-long.44.pdf |
| W13 | Not All Descriptions Help (ToolDoc), Springer LNCS | 2026 | https://link.springer.com/chapter/10.1007/978-981-92-3403-5_9 |
| W14 | Understanding Tool Selection in Multi-Server MCP (CNSM) | 2026 | https://doi.org/10.23919/cnsm71600.2026.11814833 |
| W15 | Tool-set size evidence (GitHub 52 tools; Anthropic 58 tools / 55K tokens), secondary | 2025 | https://www.anthropic.com/research/writing-tools-for-agents |
| W16 | Jiang et al., LLMLingua (EMNLP) | 2023 | https://arxiv.org/abs/2310.05736 |
| W17 | Mu et al., Gist tokens (NeurIPS) | 2023 | https://arxiv.org/abs/2304.08467 |
| W18 | Liu et al., Lost in the Middle (TACL) | 2024 | https://aclanthology.org/2024.tacl-1.9/ |
| W19 | Hong & Troynikov, Context Rot (Chroma) | 2025 | https://www.trychroma.com/research/context-rot |
| W20 | Anthropic, token-efficient tool responses | 2025 | https://www.anthropic.com/engineering/writing-tools-for-agents |
| W21 | GNU Coding Standards §4.7 / §4.6 (mirror) | 2024 | https://ftp.gwdg.de/pub/gnu/www/prep/standards/html_node/Command_002dLine-Interfaces.html |
| W22 | POSIX.1-2017 §12.2 Utility Conventions | 2018 | https://pubs.opengroup.org/onlinepubs/9699919799/basedefs/V1_chap12.html |
| W23 | man-pages(7) conventions | 2025 | https://man7.org/linux/man-pages/man7/man-pages.7.html |
| W24 | clig.dev — Command Line Interface Guidelines | 2021 | https://clig.dev/ |
| W25 | Garousi et al., quality of technical software documentation (EASE) | 2013 | https://pureadmin.qub.ac.uk/ws/portalfiles/portal/180441023/EASE_2013_paper_Garousi_et_al_camera_ready_mar_18.pdf |
| W26 | Ukrop & Matyáš, OpenSSL CLI usability (RSA) | 2018 | https://crocs.fi.muni.cz/_media/publications/pdf/2018-rsa-ukrop.pdf |
| W27 | Accessibility of Command Line Interfaces (CHI) | 2021 | https://dl.acm.org/doi/fullHtml/10.1145/3411764.3445544 |
| W28 | tldr-pages | 2025 | https://github.com/tldr-pages/tldr |
| W29 | Rashkin et al., AIS (Computational Linguistics) | 2023 | https://arxiv.org/abs/2112.12870 |
| W30 | Min et al., FActScore (EMNLP) | 2023 | https://arxiv.org/abs/2305.14251 |
| W31 | Laban et al., SummaC (TACL) | 2022 | https://aclanthology.org/2022.tacl-1.4/ |
| W32 | Zha et al., AlignScore (ACL) | 2023 | https://aclanthology.org/2023.acl-long.565/ |
| W33 | Fabbri et al., QAFactEval (NAACL) | 2022 | https://aclanthology.org/2022.naacl-main.187/ |
| W34 | Tam et al., Let Me Speak Freely? (EMNLP Industry) | 2024 | https://aclanthology.org/2024.emnlp-industry.91/ |
| W35 | Dong et al., XGrammar (MLSys) | 2024 | https://arxiv.org/abs/2411.15100 |
| W36 | Guidance AI, llguidance | 2025 | https://github.com/guidance-ai/llguidance |
| W37 | Geng et al., JSONSchemaBench | 2025 | https://arxiv.org/abs/2501.10868 |
| W38 | Guidance (Beurer-Kellner et al.) / Outlines (Willard & Louf) | 2023 | https://arxiv.org/abs/2307.09702 |
| W39 | Grammar-constrained generation (secondary blog) | 2026 | https://tianpan.co/blog/2026/04/16/grammar-constrained-generation-output-reliability |

## 8. Limits and UNVERIFIED marks

- **UNVERIFIED** W05's numeric arXiv id (only alphaXiv's id form was reachable); the abstract and
  findings were read from alphaXiv.
- **UNVERIFIED** the cost estimate for record-level synth (~4 s/record, ~105 h) — extrapolated from
  2-R42 throughput, no probe run.
- **UNVERIFIED** the 2,895 cards with `man_used` and `n_man_opts = 0`: spot check confirms sed; the
  bulk was not checked.
- The audit's aspect tests are regex proxies (e.g. `value_kind` 11.4 % understates what a reader
  would call a type); they are the floor_check's own definitions and can be tightened.
- The floor numbers marked C are conventions; the produce must report pass rates per kind before
  they are treated as acceptance criteria.
- The snapshot set in `data/programs` is 8 families (no alpine man tree), so the system-level index
  covers 8; the card corpus covers 9.
- `description_synth` is unpopulated on all 9,503 cards (2,297 eligible by the 400-word band, 2,308
  by `available_words ≥ 400`); the 2-R42 numbers (2,516 eligible) were measured on the 2-R40
  build, before the 2-R41 v1.1 rebuild.
- No non-English material was considered; the lexicon file has 2,144 entries with no definitions.
