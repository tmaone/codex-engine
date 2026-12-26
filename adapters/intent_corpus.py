#!/usr/bin/env python3
"""adapters/intent_corpus.py — 2-R66d shared mapper for intent/example corpora.

NL2Bash (data/bash), cheat/cheatsheets, navi cheats (denisidoro/cheats) and the UnixMan
Corpus all provide the same shape: an English description of a task and the shell command
that does it.  They enter the ledger the way `tldr` already does (2-R66a §3.1, protocol 28
§6.2 mapped-never-merged):

  program:<family>:<name>   intent_example (text: the English description)
                            has_example    (record: {corpus, index, intent, command, ...})
      for every family whose snapshot holds the *program the example invokes* — the first
      command word of the command line (leading_program), the name rule tldr uses for its
      page names.  A sheet file's own name is only a fallback when the command word is not
      a program of any family (e.g. an `# or:` alternative or a wrapper line).
  name held by no family    → ONE `proposed` claim on program:<namespace>:<name> with
                              `candidate_match: []` (never merged into an existing subject).
  command word not parseable / shell builtin / junk → no claim, listed in the adapter's
                              `_unmapped.jsonl` and counted.

Both predicates are descriptive text (protocol 28 §3 `example`): an alternate by definition,
never a conflict (they are not in common.CONFLICT_PREDICATES), so these adapters record 0
conflicts — the counterpart of tldr's 0 in 2-R66a §4.
"""
from __future__ import annotations

import collections
import json
import os
import re

from common import LICENCES, RELEASE, anchor, program_subject, proposed_program_subject

LINUX_FAMILIES = ("alpine", "arch", "debian", "fedora", "gentoo", "nixos", "opensuse", "ubuntu")
ALL_FAMILIES = LINUX_FAMILIES + ("macos",)

# words that can precede the real program in a shell command line (wrappers / keywords); they
# carry no subject of their own here (they are also not programs of the family snapshots)
WRAPPERS = {"sudo", "env", "nohup", "time", "command", "exec", "xargs", "nice", "strace", "watch",
            "eval", "builtin", "noglob", "then", "do", "if", "while", "until", "!", "fi", "done",
            "else", "elif", "and", "or", "not", "repeat", "caffeinate", "setsid", "ionice",
            "chroot", "fakeroot", "pkexec", "su", "run0"}
ASSIGN = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=")
CMD_NAME = re.compile(r"^[A-Za-z0-9_][A-Za-z0-9_.+-]*$")
PROPOSABLE = re.compile(r"^[a-z][a-z0-9][a-z0-9_.+-]*$")
# placeholder words that stand in for a user program name in command templates (`foo`, `my_program`,
# `script.sh` …): they are not proposed as candidate subjects
PLACEHOLDER = re.compile(
    r"^(foo|bar|baz|qux|hello|world|test|tmp|temp|example|sample|random|whatever|anything|something|"
    r"your[_-]?command|your[_-]?script|some[_-]?command|somecommand|my[_-]?program|myprogram|"
    r"program[_-]?\d*|prog\d+|progam|script|command|filename|file[_-]?name|files?\d*|directory|dir|"
    r"path|name|value|input([_-]?prog)?|output|proc\d+|x\d+|days|localhost)$", re.I)
FILENAME = re.compile(r"\.(sh|bash|ksh|zsh|py|rb|pl|php|txt|json|csv|xml|log|conf|cfg|jpg|png|gif|md|html|js|tar|gz|zip)$",
                      re.I)

# shell builtins / reserved words: not programs, so a name of no family that is one of these is
# NOT proposed as a candidate program subject (counted as `unmapped_builtin`)
SHELL_BUILTINS = {
    "alias", "bg", "bind", "break", "builtin", "caller", "cd", "compgen", "complete", "continue",
    "declare", "dirs", "disown", "echo", "enable", "eval", "exec", "exit", "export", "false", "fc",
    "fg", "getopts", "hash", "help", "history", "jobs", "let", "local", "logout", "mapfile", "popd",
    "printf", "pushd", "pwd", "read", "readarray", "return", "set", "shift", "shopt", "source",
    "suspend", "test", "times", "trap", "true", "type", "typeset", "ulimit", "umask", "unalias",
    "unset", "wait", "for", "while", "until", "case", "esac", "select", "function", "coproc",
    "in", "{", "}", "[", "[[",
}


def leading_program(cmd: str, known: set | None = None) -> str | None:
    """The first command word of a shell command line (best effort, no shell parser).

    Skips leading subshell markers, `VAR=value` assignments, flags, wrapper words and fetches a
    path prefix; returns None when the line starts with a non-name token (`$(...)`, a quote, ...).
    A wrapper word is only skipped when it is not itself a program of the family snapshots
    (`known`), so `su`, `time`, `chroot` … stay the subject when the ledger holds them.
    """
    s = (cmd or "").strip()
    while s[:1] in ("(", "{", "$", "!", ";"):
        s = s[1:].strip()
    for t in s.split():
        if not t or t.startswith("#"):
            return None
        if t.startswith("-") or ASSIGN.match(t) or (t in WRAPPERS and not (known and t in known)):
            continue
        t = t.strip("'\"`").split("=", 1)[0]
        t = os.path.basename(t)
        if not CMD_NAME.match(t):
            return None
        return t
    return None


def name_families(progs: dict[str, set]) -> dict[str, set]:
    """program name -> set(family) over the pre-ingest program universe."""
    nf: dict[str, set] = collections.defaultdict(set)
    for fam, names in progs.items():
        for n in names:
            nf[n].add(fam)
    return nf


def families_for(name_fams: dict[str, set], name: str | None, only=None) -> list[str]:
    fams = name_fams.get(name) if name else None
    if not fams:
        return []
    if only is not None:
        fams = fams & set(only)
    return sorted(fams)


def what_is(name: str | None) -> str:
    """Why a name is not proposed: `unparsed`, `builtin`, `not_proposable`, `placeholder`, `file_like`
    or `unmapped_program` (the only one that becomes a `proposed` subject)."""
    if not name:
        return "unparsed"
    if name.lower() in SHELL_BUILTINS:
        return "builtin"
    if not PROPOSABLE.match(name) or "#" in name or ":" in name:
        return "not_proposable"
    if PLACEHOLDER.match(name):
        return "placeholder"
    if FILENAME.search(name):
        return "file_like"
    return "unmapped_program"


def policy(sid: str, propose: bool) -> dict:
    """Subject policy of an intent-corpus adapter: active only on pre-existing program subjects."""
    return {"active_requires_existing": True, "active_prefixes": [],
            "proposed_prefixes": ["program:%s:" % sid] if propose else []}


def write_unmapped(sid: str, release: str, rows: list[dict]) -> str | None:
    """Write data/sources/<sid>/<release>/_unmapped.jsonl (the names/pairs that produced no claim)."""
    from common import source_dir
    if not rows:
        return None
    p = os.path.join(source_dir(sid, release), "_unmapped.jsonl")
    with open(p, "w", encoding="utf-8") as fh:
        for r in rows:
            fh.write(json.dumps(r, ensure_ascii=False) + "\n")
    return p


def example_anchor(path_rel: str, sha: str, line: int, end_line: int | None = None,
                   pointer: str | None = None, note: str | None = None) -> dict:
    return anchor(path_rel, sha, line=line, end_line=end_line, pointer=pointer, kind="source-record", note=note)


def github_head(repo: str, ref: str = "master", timeout: int = 60) -> str | None:
    """Head commit sha of a GitHub branch (None when the API cannot be reached)."""
    import urllib.request
    req = urllib.request.Request("https://api.github.com/repos/%s/commits/%s" % (repo, ref),
                                 headers={"User-Agent": "codex-engine-t7/1.0"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return json.load(r)["sha"]
    except Exception:  # noqa: BLE001
        return None
