#!/usr/bin/env python3
"""adapters/carapace.py — T7 adapter: carapace-bin completion specs → option metadata (2-R66b).

Source: carapace-sh/carapace-bin, master pinned by commit sha (tarball of the commit).  Each
completer is generated Go: `completers/<platform>/<name>_completer/cmd/root.go` holds the root
command (`Use`, `Short`) and one line per flag:

    rootCmd.Flags().StringP("after-context", "A", "", "print NUM lines of trailing context")
    rootCmd.PersistentFlags().BoolS("an", "an", false, "disable archive_name field")
    rootCmd.Flag("color").NoOptDefVal = " "                       # value optional

and static value completions in

    carapace.Gen(rootCmd).FlagCompletion(carapace.ActionMap{
        "binary-files": carapace.ActionValues("binary", "test", "without-match"),
        "color":        carapace.ActionValues("always", "auto", "never").StyleF(...),
        "file":         carapace.ActionFiles(),                   # not a static domain
    })

Only the root.go files are extracted (1.5k files, a few MB) into
data/sources/carapace/<release>/completers/ (git-ignored); the anchor of every claim is that
file + sha256 + the line of the flag.  Platform dirs: common | linux | darwin | unix | bash |
fish | zsh | elvish | cmd | bsd | android | windows.  A name maps to the family that holds it
with the platform the family uses: macos → darwin > common > unix; the 8 Linux families →
linux > common > unix; a spec that exists only for another platform is counted as
platform_skipped.  Normalised records → completion_specs.ingest_specs.
"""
from __future__ import annotations

import collections
import json
import os
import re
import urllib.request

from common import (LICENCES, RELEASE, OUT, anchor, build_manifest, load_manifest, now_iso, rel,
                    save_manifest, sha256_file, source_dir, stage_url)
import completion_specs as CS

SID = "carapace"
SPEC = LICENCES[SID]
REPO_SLUG = "carapace-sh/carapace-bin"
BRANCH = "master"
ROOT_RE = r"^completers/[a-z]+/[^/]+_completer/cmd/root\.go$"
ROOT_RX = re.compile(ROOT_RE)
LINUX = ("alpine", "arch", "debian", "fedora", "gentoo", "nixos", "opensuse", "ubuntu")
FAMILY_PLATFORMS = {f: ("linux", "common", "unix") for f in LINUX}
FAMILY_PLATFORMS["macos"] = ("darwin", "common", "unix")
PLATFORM_RANK = {p: i for i, p in enumerate(("common", "linux", "darwin", "unix", "bash", "zsh",
                                             "fish", "elvish", "bsd", "android", "windows", "cmd"))}


def github_head(slug: str, branch: str) -> str:
    req = urllib.request.Request("https://api.github.com/repos/%s/commits/%s" % (slug, branch),
                                 headers={"User-Agent": "codex-engine-t7/1.0"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.load(r)["sha"]


def fetch(release: str = RELEASE) -> dict:
    d = source_dir(SID, release)
    man0 = load_manifest(SID, release)
    commit = (man0 or {}).get("inputs", {}).get("commit") or github_head(REPO_SLUG, BRANCH)
    url = "https://codeload.github.com/%s/tar.gz/%s" % (REPO_SLUG, commit)
    name = "carapace-bin-%s.tar.gz" % commit[:12]
    rec = stage_url(SID, release, name, url, note="%s %s @ %s" % (REPO_SLUG, BRANCH, commit))
    rec["url"] = url
    files_rels = CS.extract_selected(os.path.join(d, name), d, ROOT_RE)
    rec2 = {"name": "completers", "url": url, "path": rel(os.path.join(d, "completers")),
            "sha256": rec["sha256"], "bytes": 0, "origin": "extracted-selective",
            "note": "completers/<platform>/<name>_completer/cmd/root.go only (%d files)" % len(files_rels)}
    manifest = build_manifest(SPEC, [rec, rec2], url, release=release, subject_policy={},
                              extra={"commit": commit, "upstream": "https://github.com/%s" % REPO_SLUG,
                                     "branch": BRANCH, "root_go_files": len(files_rels),
                                     "selection": ROOT_RE})
    save_manifest(SID, release, manifest)
    return manifest


# ------------------------------------------------------------------ root.go parsing
CTOR_RX = re.compile(r"\.(?:Persistent)?Flags\(\)\.([A-Za-z0-9]+?)([PS]?)\(")
BOOL_CTORS = {"Bool", "Count"}
NOOPTDEF_RX = re.compile(r'\.Flag\("([^"]+)"\)\.NoOptDefVal\s*=')


def _read_call(s: str, i: int) -> tuple[str, int]:
    """Read the argument text of a call starting just after '(' → (text, index of closing ')')."""
    depth, q, esc, out = 0, None, False, []
    while i < len(s):
        ch = s[i]
        if q:
            out.append(ch)
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == q:
                q = None
        elif ch in "\"'`":
            q = ch
            out.append(ch)
        elif ch in "([{":
            depth += 1
            out.append(ch)
        elif ch in ")]}":
            if depth == 0 and ch == ")":
                return "".join(out), i
            depth -= 1
            out.append(ch)
        else:
            out.append(ch)
        i += 1
    return "".join(out), i


def _split_args(s: str) -> list[str]:
    out, cur, q, esc, depth = [], [], None, False, 0
    for ch in s:
        if q:
            cur.append(ch)
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == q:
                q = None
        elif ch in "\"'`":
            q = ch
            cur.append(ch)
        elif ch in "([{":
            depth += 1
            cur.append(ch)
        elif ch in ")]}":
            depth -= 1
            cur.append(ch)
        elif ch == "," and depth == 0:
            out.append("".join(cur).strip())
            cur = []
        else:
            cur.append(ch)
    if "".join(cur).strip():
        out.append("".join(cur).strip())
    return out


def _unquote(tok: str) -> str | None:
    tok = (tok or "").strip()
    if len(tok) >= 2 and tok[0] == tok[-1] and tok[0] in "\"'`":
        body = tok[1:-1]
        if tok[0] == '"':
            body = body.replace('\\"', '"').replace("\\\\", "\\")
        elif tok[0] == "'":
            body = body.replace("\\'", "'").replace("\\\\", "\\")
        return body
    return None


def _parse_actionmap(s: str, brace: int) -> dict:
    """Parse `carapace.ActionMap{ "key": expr, ... }` starting at the '{' → {key: expr}."""
    out, i, n = {}, brace + 1, len(s)
    while i < n:
        while i < n and s[i] in " \t\r\n,":
            i += 1
        if i >= n or s[i] == "}":
            break
        if s[i] in "\"'`":
            q = s[i]
            j = i + 1
            while j < n and s[j] != q:
                j += 1 + (s[j] == "\\")
            key = _unquote(s[i:j + 1])
            i = j + 1
            while i < n and s[i] in " \t\r\n":
                i += 1
            if i >= n or s[i] != ":":
                break
            i += 1
        else:
            # non-literal key (variable, spread): skip to the next top-level comma
            key = None
        # expression up to the next top-level ',' or the closing '}'
        start = i
        depth, q, esc = 0, None, False
        while i < n:
            ch = s[i]
            if q:
                if esc:
                    esc = False
                elif ch == "\\":
                    esc = True
                elif ch == q:
                    q = None
            elif ch in "\"'`":
                q = ch
            elif ch in "([{":
                depth += 1
            elif ch in ")]}":
                if depth == 0:
                    break
                depth -= 1
            elif ch == "," and depth == 0:
                break
            i += 1
        expr = s[start:i].strip()
        if key:
            out[key] = expr
        i += 1
    return out


def _values_from_expr(expr: str) -> dict:
    """Static ActionValues → {'values': [...], 'kind': 'static'}; otherwise a kind hint."""
    e = expr.strip()
    for fn in ("carapace.ActionValuesDescribed(", "carapace.ActionValues("):
        if e.startswith(fn):
            end = _matching_paren(e, len(fn) - 1)
            args = _split_args(e[len(fn):end])
            lits = [_unquote(a) for a in args]
            if fn.endswith("Described("):
                lits = lits[0::2]
            lits = [v for v in lits if v is not None]
            if not lits:
                return {"kind": "dynamic"}
            # ActionValues("a", "b") pairs are (value, description) only for *Described
            return {"values": lits, "kind": "static"}
    for fn, kind in (("carapace.ActionFiles(", "files"), ("carapace.ActionDirectories(", "directories"),
                     ("carapace.ActionValuesFromChoices", "choices")):
        if fn in e:
            return {"kind": kind}
    return {"kind": "dynamic"}


def _matching_paren(s: str, open_idx: int) -> int:
    depth, q, esc = 0, None, False
    for i in range(open_idx, len(s)):
        ch = s[i]
        if q:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == q:
                q = None
        elif ch in "\"'`":
            q = ch
        elif ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return i
    return len(s)


def parse_root_go(path: str) -> dict:
    li = CS.LineIndex(path)
    s = li.text
    m = re.search(r'Use:\s*"((?:[^"\\]|\\.)*)"', s)
    use = m.group(1).split()[0] if m else os.path.basename(os.path.dirname(os.path.dirname(path)))
    m = re.search(r'Short:\s*"((?:[^"\\]|\\.)*)"', s)
    short = (m.group(1) if m else "").replace('\\"', '"')
    short_line = li.line(m.start()) if m else 1
    flags: dict[str, dict] = {}
    order: list[str] = []
    for mm in CTOR_RX.finditer(s):
        ctor, suffix = mm.group(1), mm.group(2)
        argstr, end = _read_call(s, mm.end())
        args = _split_args(argstr)
        if not args:
            continue
        name = _unquote(args[0])
        if not name:
            continue
        base = ctor  # the regex captures the ctor without the P/S suffix
        arity = "nullary" if base in BOOL_CTORS else "one"
        short_name = _unquote(args[1]) if (suffix in ("P", "S") and len(args) >= 4) else None
        desc = _unquote(args[-1]) if len(args) >= 3 else None
        if suffix == "P":
            forms = ["--" + name] + (["-" + short_name] if short_name else [])
        elif suffix == "S":
            forms = ["-" + name]
        else:
            forms = ["--" + name]
        line_start = s.rfind("\n", 0, mm.start()) + 1
        if name in flags:  # first definition wins (generated files repeat none)
            continue
        flags[name] = {"forms": forms, "description": desc, "arity": arity, "short": short_name,
                       "record": li.anchor(line_start, pointer="flag:" + forms[0])}
        order.append(name)
    # optional value: rootCmd.Flag("x").NoOptDefVal = " "
    for mm in NOOPTDEF_RX.finditer(s):
        f = flags.get(mm.group(1))
        if f is not None and f["arity"] == "one":
            f["arity"] = "optional"
    # static value completions
    for mm in re.finditer(r"FlagCompletion\(carapace\.ActionMap\{", s):
        brace = s.index("{", mm.start() + len("FlagCompletion(carapace.ActionMap"))
        amap = _parse_actionmap(s, brace)
        for key, expr in amap.items():
            f = flags.get(key)
            if f is None:
                continue
            vd = _values_from_expr(expr)
            if vd.get("values"):
                f["values"] = vd["values"]
                f["value_kind"] = "static"
            else:
                f["value_kind"] = vd.get("kind")
    return {"name": use, "summary": CS.clean_text(short)[0], "summary_line": short_line,
            "flags": flags, "order": order, "lines": len(li.starts), "sha": li.sha, "rel": li.rel}


def scan(d: str) -> dict:
    """name -> {platform: parsed root} over the extracted root.go files."""
    base = os.path.join(d, "completers")
    out: dict[str, dict] = collections.defaultdict(dict)
    n_files = 0
    for plat in sorted(os.listdir(base)):
        pd = os.path.join(base, plat)
        if not os.path.isdir(pd):
            continue
        for comp in sorted(os.listdir(pd)):
            if not comp.endswith("_completer"):
                continue
            p = os.path.join(pd, comp, "cmd", "root.go")
            if not os.path.exists(p):
                continue
            n_files += 1
            name = comp[:-len("_completer")]
            try:
                parsed = parse_root_go(p)
            except Exception as e:  # noqa: BLE001
                out[name]["__error__"] = "%s: %s" % (type(e).__name__, e)
                continue
            parsed["platform"] = plat
            out[name][plat] = parsed
    return {"names": out, "files": n_files}


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    sc = scan(d)
    names = sc["names"]

    # our program universe (pre-ingest) → family of each name
    led = CS.L.Ledger()
    fams_of = collections.defaultdict(set)
    for (s,) in led.conn.execute(
            "SELECT DISTINCT s.subject FROM subjects s WHERE s.cls='program' AND EXISTS (SELECT 1 "
            "FROM claims c WHERE c.subject=s.subject AND c.status!='proposed')"):
        p = s.split(":")
        if len(p) == 3:
            fams_of[p[2]].add(p[1])
    led.close()

    specs = []
    hits = collections.Counter()
    for name, by_plat in sorted(names.items()):
        parsed = {p: v for p, v in by_plat.items() if isinstance(v, dict) and "__error__" not in v}
        if not parsed:
            hits["completers_unparsed"] += 1
            continue
        fams = sorted(fams_of.get(name, ()))
        chosen = {}
        for fam in fams:
            for plat in FAMILY_PLATFORMS.get(fam, ("common",)):
                if plat in parsed:
                    chosen[fam] = parsed[plat]
                    break
        if not fams:
            # proposed name: best platform
            plat = min(parsed, key=lambda p: PLATFORM_RANK.get(p, 99))
            chosen = {"__proposed__": parsed[plat]}
        elif not chosen:
            hits["platform_skipped"] += 1
            specs.append({"name": name, "families": [], "flags": [], "summary": None,
                          "summary_record": None})
            continue
        else:
            hits["families_platform_skipped"] += len(fams) - len(chosen)
        # one spec record per distinct parsed root (families sharing a platform share the record,
        # but the emit loop needs one record per family set: emit per (family) group)
        groups = collections.defaultdict(list)
        for fam, pr in chosen.items():
            groups[id(pr)].append(fam)
        if "__proposed__" in chosen:
            pr = chosen["__proposed__"]
            specs.append(_record(name, pr, None))
        else:
            for gid, gfams in groups.items():
                pr = chosen[gfams[0]]
                specs.append(_record(name, pr, gfams))
    extra = {"completers": len(names), "root_go_files": sc["files"],
             "completers_with_errors": hits.get("completers_unparsed", 0),
             "families_platform_skipped": hits.get("families_platform_skipped", 0),
             "names_platform_skipped": hits.get("platform_skipped", 0)}
    return CS.ingest_specs(SID, release, specs, man, extra)


def _record(name: str, pr: dict, fams: list | None) -> dict:
    flags = []
    for key in pr["order"]:
        f = pr["flags"][key]
        desc, trunc = CS.clean_text(f.get("description"))
        flags.append({"forms": f["forms"], "description": desc, "arity": f["arity"],
                      "values": f.get("values"), "value_kind": f.get("value_kind"),
                      "record": f["record"], "truncated": trunc})
    rec = {"name": name, "summary": pr.get("summary"),
           "summary_record": anchor(pr["rel"], pr["sha"], line=pr.get("summary_line") or 1,
                                    pointer="Short"),
           "flags": flags, "platform": pr.get("platform"), "source_file": pr["rel"]}
    if fams is not None:
        rec["families"] = fams
    return rec


def run(release: str = RELEASE) -> dict:
    if load_manifest(SID, release) is None:
        fetch(release)
    return ingest(release)


if __name__ == "__main__":
    r = run()
    print(json.dumps({k: v for k, v in r.items() if k in ("claims", "added", "duplicates", "by_predicate",
                                                          "subjects", "unmapped_count", "conflicts")}, indent=1))
