#!/usr/bin/env python3
"""adapters/fig.py — T7 adapter: withfig/autocomplete Fig specs → option metadata (2-R66b).

Source: withfig/autocomplete (archived 2025-05-05), master pinned by commit sha (tarball of the
commit).  Specs are TypeScript object literals:

    const completionSpec: Fig.Spec = {
      name: "ls", description: "List directory contents",
      options: [ { name: "-a", description: "..." },
                 { name: ["-e", "--extended-regexp"], description: "...", args: { name: "pattern" } },
                 { name: "--color", description: "...", args: [{ name: "when", suggestions: ["always", "auto", "never"] }] } ],
      subcommands: [ ... ] }

The files are not valid JSON and contain generators/functions, so a small lenient JS-literal
parser (`JSParser`) reads only object / array / string / number / boolean literals; any other
expression (arrow function, call, template) becomes an opaque `Raw` value and is skipped.  The
root spec's `options` are ingested; `subcommands` are counted (phase 1 is program-level; a
subcommand tree needs `program:<family>:<name>#<subcmd>` subjects, phase 2).

Files: `src/<name>.ts` and `src/@scope/<name>.ts` are program specs (1,434 in the plan figure
counts every .ts; the plan figure of 1,434-1,484 names includes the multi-file subcommand
fragments under src/aws/, src/az/, src/gcloud/, ... which are NOT standalone programs and are
skipped here, counted as `nested_fragments_skipped`).  Normalised records → completion_specs.
"""
from __future__ import annotations

import collections
import json
import os
import re
import urllib.request

from common import (LICENCES, RELEASE, anchor, build_manifest, load_manifest, rel, save_manifest,
                    source_dir, stage_url)
import completion_specs as CS

SID = "fig"
SPEC = LICENCES[SID]
REPO_SLUG = "withfig/autocomplete"
BRANCH = "master"
TS_RE = r"^src/.+\.ts$"
# a program spec lives at src/<name>.ts or src/@scope/<name>.ts; src/aws/**, src/az/**, src/gcloud/**
# are multi-file subcommand fragments of their parent spec, not programs
ROOT_TS_RE = re.compile(r"^(?:[^/]+\.ts|@[^/]+/[^/]+\.ts)$")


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
    name = "autocomplete-%s.tar.gz" % commit[:12]
    rec = stage_url(SID, release, name, url, note="%s %s @ %s" % (REPO_SLUG, BRANCH, commit))
    rec["url"] = url
    files = CS.extract_selected(os.path.join(d, name), d, TS_RE)
    rec2 = {"name": "src", "url": url, "path": rel(os.path.join(d, "src")), "sha256": rec["sha256"],
            "bytes": 0, "origin": "extracted-selective",
            "note": "src/*.ts + src/@scope/*.ts only (%d files)" % len(files)}
    manifest = build_manifest(SPEC, [rec, rec2], url, release=release, subject_policy={},
                              extra={"commit": commit, "upstream": "https://github.com/%s" % REPO_SLUG,
                                     "branch": BRANCH, "ts_files": len(files), "selection": TS_RE,
                                     "archived": "2025-05-05"})
    save_manifest(SID, release, manifest)
    return manifest


# ------------------------------------------------------------------ lenient JS literal parser
class Raw:
    __slots__ = ("text",)

    def __init__(self, text: str):
        self.text = text

    def __repr__(self):
        return "Raw(%r)" % self.text[:40]


IDENT = re.compile(r"[A-Za-z_$][A-Za-z0-9_$]*")
NUM = re.compile(r"-?(?:0[xX][0-9a-fA-F]+|\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)")


class JSParser:
    def __init__(self, text: str):
        self.s, self.n = text, len(text)
        self.starts: dict[int, int] = {}
        self.raws = 0

    def ws(self, i: int) -> int:
        s, n = self.s, self.n
        while i < n:
            c = s[i]
            if c in " \t\r\n":
                i += 1
            elif s.startswith("//", i):
                j = s.find("\n", i)
                i = n if j < 0 else j + 1
            elif s.startswith("/*", i):
                j = s.find("*/", i + 2)
                i = n if j < 0 else j + 2
            else:
                break
        return i

    def string(self, i: int):
        s, n, q = self.s, self.n, self.s[i]
        i += 1
        out = []
        while i < n:
            c = s[i]
            if c == "\\":
                if i + 1 < n:
                    nx = s[i + 1]
                    out.append({"n": "\n", "t": "\t", "r": "\r", "b": "\b", "f": "\f", "v": "\v",
                                "0": "\0"}.get(nx, nx))
                    i += 2
                    continue
                i += 1
                continue
            if c == q:
                return "".join(out), i + 1
            out.append(c)
            i += 1
        return "".join(out), i

    def raw(self, i: int):
        s, n = self.s, self.n
        start, depth, q, esc = i, 0, None, False
        while i < n:
            c = s[i]
            if q:
                if esc:
                    esc = False
                elif c == "\\":
                    esc = True
                elif c == q:
                    q = None
            elif c in "\"'`":
                q = c
            elif s.startswith("//", i):
                j = s.find("\n", i)
                i = n if j < 0 else j
                continue
            elif s.startswith("/*", i):
                j = s.find("*/", i + 2)
                i = n if j < 0 else j + 2
                continue
            elif c in "([{":
                depth += 1
            elif c in ")]}":
                if depth == 0:
                    break
                depth -= 1
            elif c == "," and depth == 0:
                break
            i += 1
        if i == start:          # never stall: a stray '}' / ']' in a value position consumes 1 char
            i += 1
        self.raws += 1
        return Raw(s[start:i].strip()), i

    def value(self, i: int):
        s = self.s
        i = self.ws(i)
        if i >= self.n:
            return None, i
        c = s[i]
        if c == "{":
            return self.obj(i)
        if c == "[":
            return self.arr(i)
        if c in "\"'`":
            return self.string(i)
        if c.isdigit() or (c == "-" and i + 1 < self.n and s[i + 1].isdigit()):
            m = NUM.match(s, i)
            tok = m.group(0)
            try:
                return (int(tok) if re.fullmatch(r"-?\d+", tok) else float(tok)), m.end()
            except ValueError:
                return tok, m.end()
        m = IDENT.match(s, i)
        if m:
            word = m.group(0)
            if word in ("true", "false"):
                return word == "true", m.end()
            if word == "null":
                return None, m.end()
            if word == "undefined":
                return None, m.end()
            j = self.ws(m.end())
            if j < self.n and s[j] in ".,([`":
                return self.raw(i)   # property access / call / tagged template → expression
            return Raw(word), m.end()
        return self.raw(i)

    def obj(self, i: int):
        s, n = self.s, self.n
        start = i
        i += 1
        d: dict = {}
        while i < n:
            i = self.ws(i)
            if i >= n:
                break
            if s[i] == "}":
                i += 1
                break
            if s.startswith("...", i):
                _raw, i = self.raw(i + 3)
                i = self.ws(i)
                if i < n and s[i] == ",":
                    i += 1
                continue
            if s[i] in "\"'`":
                key, i = self.string(i)
            else:
                m = IDENT.match(s, i) or NUM.match(s, i)
                if not m:
                    # unexpected char: give up on this object
                    j = s.find("}", i)
                    i = n if j < 0 else j + 1
                    break
                key, i = m.group(0), m.end()
            i = self.ws(i)
            if i < n and s[i] == "?":
                # optional property `foo?:` (TS)
                i = self.ws(i + 1)
            if i >= n or s[i] != ":":
                # shorthand / method: skip to next top-level comma
                _raw, i = self.raw(i)
                i = self.ws(i)
                if i < n and s[i] == ",":
                    i += 1
                continue
            val, i = self.value(i + 1)
            d[key] = val
            i = self.ws(i)
            if i < n and s[i] == ",":
                i += 1
                continue
            if i < n and s[i] == "}":
                i += 1
                break
            # malformed: skip to the closing brace of this object
            j = s.find("}", i)
            i = n if j < 0 else j + 1
            break
        self.starts[id(d)] = start
        return d, i

    def arr(self, i: int):
        s, n = self.s, self.n
        start = i
        i += 1
        out: list = []
        while i < n:
            i = self.ws(i)
            if i >= n:
                break
            if s[i] == "]":
                i += 1
                break
            if s[i] == ",":
                i += 1
                continue
            if s.startswith("...", i):
                _raw, i = self.raw(i + 3)
                continue
            val, i = self.value(i)
            out.append(val)
            i = self.ws(i)
            if i < n and s[i] == ",":
                i += 1
        self.starts[id(out)] = start
        return out, i


# ------------------------------------------------------------------ spec → records
def _suggestions(lst) -> list[str]:
    vs = []
    if not isinstance(lst, list):
        return vs
    for x in lst:
        if isinstance(x, str):
            vs.append(x)
        elif isinstance(x, dict) and isinstance(x.get("name"), str):
            vs.append(x["name"])
        if len(vs) >= CS.MAX_VALUES:
            break
    return vs


def _args_info(args) -> tuple[str, list | None, str | None]:
    """(arity, values, value_kind) of a Fig option's `args`."""
    arity, values, kind = "nullary", None, None
    blocks = []
    if isinstance(args, dict):
        blocks = [args]
    elif isinstance(args, list):
        blocks = [a for a in args if isinstance(a, dict)]
    if not blocks:
        if args is None or (isinstance(args, (list, dict)) and not args):
            return "nullary", None, None
        return "one", None, None
    if blocks[0].get("isOptional") is True and len(blocks) == 1:
        arity = "optional"
    else:
        arity = "optional" if all(b.get("isOptional") is True for b in blocks) else "one"
    for b in blocks:
        vs = _suggestions(b.get("suggestions"))
        if vs and not values:
            values = vs
        if not values:
            tpl = b.get("template")
            if isinstance(tpl, str) and tpl:
                kind = tpl
            gens = b.get("generators")
            if isinstance(gens, list):
                for g in gens:
                    if isinstance(g, dict) and isinstance(g.get("template"), str):
                        kind = g["template"]
                        break
                if kind is None:
                    kind = "dynamic"
            if kind is None and b.get("suggestions") is not None:
                kind = "dynamic"
    return arity, values, kind


SPLIT_RX = re.compile(r"[,\s]+")


def _spec_brace(s: str) -> int:
    """Index of the '{' that opens the spec literal: `const completionSpec: Fig.Spec = {`,
    `const completion: Fig.Spec = {`, `export default {`."""
    for rx in (r"completionSpec", r"Fig\.Spec", r"export\s+default"):
        for m in re.finditer(rx, s):
            eq = s.find("=", m.start())
            if eq < 0:
                continue
            k = s.find("{", eq)
            if k < 0 or k - eq > 40:
                continue
            return k
    return -1


def parse_spec(path: str, stem_name: str) -> dict | None:
    li = CS.LineIndex(path)
    s = li.text
    j = _spec_brace(s)
    if j < 0:
        return None
    p = JSParser(s)
    try:
        obj, _end = p.value(j)
    except Exception:  # noqa: BLE001
        return None
    if not isinstance(obj, dict):
        return None
    name = obj.get("name")
    if isinstance(name, list):
        name = next((x for x in name if isinstance(x, str)), None)
    if not isinstance(name, str) or not name.strip():
        name = stem_name
    name = name.strip().split()[0]
    summary, trunc = CS.clean_text(obj.get("description") if isinstance(obj.get("description"), str) else None)
    flags = []
    options = obj.get("options")
    for opt in (options if isinstance(options, list) else []):
        if not isinstance(opt, dict):
            continue
        names = opt.get("name")
        toks: list[str] = []
        if isinstance(names, str):
            toks = SPLIT_RX.split(names)
        elif isinstance(names, list):
            for x in names:
                if isinstance(x, str):
                    toks.extend(SPLIT_RX.split(x))
                elif isinstance(x, dict) and isinstance(x.get("name"), str):
                    toks.extend(SPLIT_RX.split(x["name"]))
        toks = [t for t in dict.fromkeys(toks) if t.startswith("-") and len(t) > 1]
        if not toks:
            continue
        toks = sorted(toks, key=lambda t: (0 if t.startswith("--") else 1, t))
        desc, dtrunc = CS.clean_text(opt.get("description") if isinstance(opt.get("description"), str) else None)
        arity, values, kind = _args_info(opt.get("args"))
        off = p.starts.get(id(opt), j)
        flags.append({"forms": toks, "description": desc, "arity": arity, "values": values,
                      "value_kind": kind, "truncated": bool(dtrunc),
                      "record": li.anchor(off, pointer="option:" + toks[0])})
    subs = obj.get("subcommands")
    return {"name": name, "summary": summary,
            "summary_record": anchor(li.rel, li.sha, line=li.line(j), pointer="spec.description"),
            "flags": flags, "subcommands": len(subs) if isinstance(subs, list) else 0,
            "source_file": li.rel, "sha": li.sha, "raws": p.raws}


def scan(d: str) -> dict:
    base = os.path.join(d, "src")
    specs, errors = [], []
    n_files = 0
    n_nested = 0
    for root, _dirs, files in os.walk(base):
        for fn in sorted(files):
            if not fn.endswith(".ts"):
                continue
            p = os.path.join(root, fn)
            n_files += 1
            rel_src = os.path.relpath(p, base)
            if not ROOT_TS_RE.match(rel_src):
                n_nested += 1
                continue
            try:
                rec = parse_spec(p, fn[:-3])
            except Exception as e:  # noqa: BLE001
                errors.append("%s: %s: %s" % (rel(p), type(e).__name__, e))
                continue
            if rec is None:
                errors.append("%s: no completionSpec literal" % rel(p))
                continue
            rec["path_dir"] = os.path.relpath(os.path.dirname(p), base)
            specs.append(rec)
    return {"specs": specs, "files": n_files, "nested_skipped": n_nested, "errors": errors}


def ingest(release: str = RELEASE) -> dict:
    man = load_manifest(SID, release)
    if man is None:
        man = fetch(release)
    d = source_dir(SID, release, create=False)
    sc = scan(d)
    # one record per name: prefer a top-level file (fewer dirs), then the shortest path
    best: dict[str, dict] = {}
    dups = 0
    for rec in sc["specs"]:
        depth = 0 if rec["path_dir"] == "." else 1
        key = rec["name"]
        cur = best.get(key)
        if cur is None:
            best[key] = rec
            continue
        dups += 1
        if (depth, len(rec["source_file"])) < (0 if cur["path_dir"] == "." else 1, len(cur["source_file"])):
            best[key] = rec
    specs = list(best.values())
    extra = {"ts_files": sc["files"], "specs_total": len(specs), "specs_parsed": len(sc["specs"]),
             "nested_fragments_skipped": sc["nested_skipped"],
             "spec_names_collapsed": dups, "parse_errors": len(sc["errors"]),
             "parse_error_samples": sc["errors"][:15],
             "subcommands_total": sum(r.get("subcommands", 0) for r in specs),
             "specs_with_subcommands": sum(1 for r in specs if r.get("subcommands")),
             "scoped_specs": sum(1 for r in specs if r["path_dir"] != ".")}
    return CS.ingest_specs(SID, release, specs, man, extra)


def run(release: str = RELEASE) -> dict:
    if load_manifest(SID, release) is None:
        fetch(release)
    return ingest(release)


if __name__ == "__main__":
    r = run()
    print(json.dumps({k: v for k, v in r.items() if k in ("claims", "added", "duplicates", "by_predicate",
                                                          "subjects", "unmapped_count", "conflicts")}, indent=1))
