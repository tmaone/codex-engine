#!/usr/bin/env python3
"""Deterministic ProgramCard builder for the graph prototype (F1).

Stages exercised: 0 (identity from meta.json + snapshot), 1 (doc bundle: man, help, completions,
whatis/package description), 2 (deterministic parsers: roff option blocks, help tables,
completion specs, SYNOPSIS operands, SEE ALSO), 4 (merge man + help + completions with
disagreements recorded), 5 (validation gates G1/G2/G3/G4/G8).  No model pass: description_synth
is the protocol-23 pending placeholder.  The card is the schema-v1 merged view (protocol 23 §3.3
per-field records / record_id DAG are not written by this prototype).

Public: build_card(snap_dir, name, snapshot, family, syn) -> (card, stats)
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import time

import roff
import helptext
import labels

TODAY = "2026-12-24"
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys_paths = [os.path.join(REPO, "harvest")]
import sys
for p in sys_paths:
    if p not in sys.path:
        sys.path.insert(0, p)
import census_completions as cc  # noqa: E402  (reused completion parsers, 2-R28)

VALUE_KINDS = set(labels.KIND_ENUM)
_SHA_CACHE: dict[str, str] = {}


def sha_of(path: str) -> str:
    if path not in _SHA_CACHE:
        try:
            _SHA_CACHE[path] = hashlib.sha256(open(path, "rb").read()).hexdigest()
        except Exception:
            _SHA_CACHE[path] = "0" * 64
    return _SHA_CACHE[path]


def hex64(s: str) -> str:
    return hashlib.sha256(s.encode("utf-8")).hexdigest()


# --------------------------------------------------------------------------- synopsis sources
class Syn:
    """Snapshot-level synopsis sources: whatis dump (macOS) and package descriptions (Linux)."""

    def __init__(self, snap_dir: str):
        self.whatis = {}
        self.pkgdesc = {}
        self.whatis_file = os.path.join(snap_dir, "os", "man-index", "whatis")
        self.pkg_file = os.path.join(snap_dir, "os", "package-db", "descriptions.tsv")
        if os.path.isfile(self.whatis_file):
            for i, line in enumerate(open(self.whatis_file, errors="replace"), 1):
                m = re.match(r"^(\S+?)\((\d\w*)\)\s+-\s+(.*)$", line.rstrip("\n"))
                if m:
                    self.whatis.setdefault(m.group(1), (m.group(3), i))
        if os.path.isfile(self.pkg_file):
            for i, line in enumerate(open(self.pkg_file, errors="replace"), 1):
                parts = line.rstrip("\n").split("\t")
                if len(parts) >= 2 and not line.startswith(" "):
                    # ubuntu: name, version, summary ; fedora: name, summary
                    summary = parts[2] if len(parts) >= 3 else parts[1]
                    self.pkgdesc.setdefault(parts[0], (summary, i))

    def lookup(self, name: str, owner: str | None):
        """Return (kind, text, file, line) or None.

        The package description is used only for the program's *own* package (package key ==
        program name): a shared package's summary ("A set of basic GNU tools ...") describes the
        package, not the program (protocol 23 §2.2 order is whatis > man NAME > help prose).
        """
        if name in self.whatis:
            t, ln = self.whatis[name]
            return ("whatis", t, self.whatis_file, ln)
        for key in self._owner_keys(owner, name):
            if key == name and key in self.pkgdesc:
                t, ln = self.pkgdesc[key]
                return ("pkgdesc", t, self.pkg_file, ln)
        return None

    @staticmethod
    def _owner_keys(owner, name):
        keys = [name]
        if owner:
            o = owner.strip()
            keys.append(o)
            if " " in o:
                keys.append(o.split()[0])
            keys.append(os.path.basename(o))
        seen = []
        for k in keys:
            if k and k not in seen:
                seen.append(k)
        return seen


# --------------------------------------------------------------------------- helpers
def sentences(text: str, lmap: list[int], max_n: int | None = None, min_chars: int = 8):
    out = []
    if not text:
        return out
    last = 0
    cuts = []
    for m in re.finditer(r"(?<=[.!?])\s+(?=[A-Z(\"'`])", text):
        cuts.append((last, m.start()))
        last = m.start()
    cuts.append((last, len(text)))
    for a, b in cuts:
        seg = text[a:b].strip()
        if len(seg) < min_chars:
            continue
        lead = len(text[a:b]) - len(text[a:b].lstrip())
        a2, b2 = a + lead, a + lead + len(seg)
        lines = [lmap[i] for i in range(a2, min(b2, len(lmap))) if i < len(lmap)]
        if not lines:
            lines = [lmap[min(a, len(lmap) - 1)]] if lmap else [1]
        out.append({"text": seg, "span": [min(lines), max(lines)]})
        if max_n and len(out) >= max_n:
            break
    return out


def src(kind, rel, sha, a, b, quote=None, variant=None):
    d = {"kind": kind, "file": rel, "sha256": sha, "span": [int(a), int(b)], "span_unit": "line"}
    if quote:
        d["quote"] = quote[:300]
    if variant:
        d["variant"] = variant
    return d


def prov(method, sources, confidence="high", review="auto-accepted", model=None, note=None):
    d = {"method": method, "sources": sources, "model": model, "prompt_id": None,
         "schema_version": "1.0", "confidence": confidence,
         "review": {"status": review, "by": "probes/graph/cardbuild.py", "at": TODAY}}
    if note:
        d["review"]["note"] = note
    return d


def env(value, provenance):
    return {"value": value, "provenance": provenance}


def literalize(forms, arg):
    """Turn an inline-value alias into its own verbatim form (protocol 23 §2.7, D168).

    `-g, --general-numeric-sort, --sort=general-numeric`: the `--sort=general-numeric` spelling
    is a literal alias of this option, not an option taking a free argument.  Rule: the attached
    value is lowercase, has no alternation, and is a hyphen-substring of *another* long form in
    the same tag (general-numeric ⊂ general-numeric-sort).  `--output=output` has no second long
    form, so it stays an argument.
    """
    if not arg or not arg.get("value"):
        return forms, arg
    v = str(arg["value"])
    if "|" in v or v != v.lower() or not re.match(r"^[a-z][a-z0-9-]*$", v):
        return forms, arg
    long_names = [f["form"].lstrip("-") for f in forms if f["style"] == "long"]
    out = []
    changed = False
    for f in forms:
        if f["style"] == "long" and f.get("attachment") in ("attached", "optional"):
            others = [n for n in long_names if n != f["form"].lstrip("-") and n != v]
            if any(v in n for n in others):
                nf = dict(f)
                nf["form"] = f"{f['form']}={v}"
                nf["attachment"] = "none"
                nf["literal_value"] = v
                out.append(nf)
                changed = True
                continue
        out.append(f)
    if changed and not any(f.get("attachment") in ("attached", "separate", "optional") for f in out):
        arg = None
    return out, arg


def unescape_tok(s: str) -> str:
    return s.replace("\\-", "-").replace("\\&", "").replace("\\ ", " ").strip("(),")


def norm_forms(forms):
    seen = {}
    out = []
    for f in forms:
        name = f["form"]
        if name in seen:
            prev = seen[name]
            order = {"none": 0, "optional": 0, "separate": 1, "attached": 2}
            if order.get(f.get("attachment"), 0) > order.get(prev.get("attachment"), 0):
                prev["attachment"] = f.get("attachment", "none")
            continue
        nf = {"form": name, "style": f.get("style", "long" if name.startswith("--") else "short"),
              "attachment": f.get("attachment", "none")}
        seen[name] = nf
        out.append(nf)
    return out


def split_arg(value: str | None):
    """'silent|quiet' -> (['silent','quiet']); 'FILE' -> None."""
    if not value:
        return None
    if "|" in value:
        vs = [v.strip() for v in value.split("|") if v.strip()]
        return vs or None
    return None


# --------------------------------------------------------------------------- card builder
def build_card(snap_dir: str, name: str, snapshot: str, family: str, syn: Syn, with_ctx: bool = False):
    t0 = time.perf_counter()
    prog_dir = os.path.join(snap_dir, "programs", name)
    meta_path = os.path.join(prog_dir, "meta.json")
    meta = json.load(open(meta_path))
    meta_rel = f"programs/{name}/meta.json"
    meta_sha = sha_of(meta_path)
    meta_lines = len(open(meta_path, errors="replace").read().splitlines())
    stats = {"n_man_opts": 0, "n_help_opts": 0, "n_comp_opts": 0, "n_usage_forms": 0,
             "n_gate_dropped": 0, "n_disagreements": 0, "man_used": False, "help_used": False,
             "comp_used": False, "whatis_used": False, "pkgdesc_used": False}

    # ---------------- man page ----------------
    man_rel = man_path = None
    man_text = ""
    pg = None
    man_candidates = []
    man_root = os.path.join(prog_dir, "man")
    if os.path.isdir(man_root):
        for r, _, fs in os.walk(man_root):
            for f in fs:
                rel = os.path.relpath(os.path.join(r, f), prog_dir).replace("\\", "/")
                man_candidates.append(rel)
    # prefer section 1 and the page named after the program
    man_candidates.sort(key=lambda r: (0 if r.startswith("man/man1/") else 1, 0 if os.path.basename(r).split(".")[0] == name else 1, len(r)))
    for rel in man_candidates:
        path = os.path.join(prog_dir, rel)
        txt = roff.read_text(path)
        if not txt.strip():
            continue
        if txt.lstrip().startswith(".so "):
            # .so stub: follow to the target page in this snapshot (same program, another
            # program's dir, or os/man), protocol 23 §4.3
            tgt = txt.lstrip()[4:].strip().split()[0] if len(txt.lstrip()) > 4 else ""
            m = re.match(r"^(.+)\.([0-9A-Za-z]+)$", tgt)
            if not m:
                continue
            tname, tsec = m.group(1), m.group(2)
            cands = []
            for base in (os.path.join(prog_dir, "man", f"man{tsec}"),
                         os.path.join(snap_dir, "programs", tname, "man", f"man{tsec}"),
                         os.path.join(snap_dir, "os", "man", f"man{tsec}")):
                if os.path.isdir(base):
                    for f in sorted(os.listdir(base)):
                        if f == tgt or f.startswith(tgt + "."):
                            cands.append(os.path.join(base, f))
            if not cands:
                continue
            path2 = cands[0]
            txt2 = roff.read_text(path2)
            if not txt2.strip() or txt2.lstrip().startswith(".so "):
                continue
            rel = os.path.relpath(path2, snap_dir).replace("\\", "/")
            path, txt = path2, txt2
        pg = roff.ManPage(txt, nm=name, path=path)
        if not pg.option_blocks() and not pg.section("NAME") and not pg.section("DESCRIPTION"):
            pg = None
            continue
        man_rel, man_path, man_text = rel, path, txt
        break
    man_sha = sha_of(man_path) if man_path else "0" * 64
    if man_path:
        stats["man_used"] = True

    # ---------------- help capture ----------------
    hlp = helptext.load_help(prog_dir)
    # 2-R76: failed captures (timeout / signal death, harness message on stderr) are recorded on
    # the card instead of being parsed as help; when no usable capture is left the card carries
    # the flag help_capture_failed and its synopsis/description/usage stay empty (pending).
    n_failed = len(helptext.failed_captures(prog_dir))
    if n_failed:
        stats["help_capture_failed"] = n_failed
    if hlp:
        stats["help_used"] = True
        help_rel = hlp["rel"]
        help_path = hlp["path"]
        help_text = open(help_path, "rb").read().decode("utf-8", "replace")
        help_sha = sha_of(help_path)
    else:
        help_rel = help_path = None
        help_text = ""
        help_sha = "0" * 64

    # ---------------- completions ----------------
    comp_recs = []
    comp_files = []
    comp_root = os.path.join(prog_dir, "completions")
    if os.path.isdir(comp_root):
        for r, _, fs in os.walk(comp_root):
            for f in sorted(fs):
                p = os.path.join(r, f)
                txt = cc.read_text(p, cap=200000)
                if not txt.strip():
                    continue
                shell = cc.shell_of(p, txt)
                rel = os.path.relpath(p, prog_dir).replace("\\", "/")
                try:
                    if shell == "zsh":
                        recs = cc.parse_zsh(txt)
                    elif shell == "fish":
                        recs = cc.parse_fish(txt)
                    elif shell == "bash":
                        recs = cc.parse_bash(txt)
                    else:
                        recs = []
                except Exception:
                    recs = []
                if recs:
                    comp_files.append((rel, p, shell, txt))
                    for rec in recs:
                        comp_recs.append(dict(rec, rel=rel, path=p, sha=sha_of(p), shell=shell,
                                              variant="gnu" if family == "macos" else None))
    if comp_files:
        stats["comp_used"] = True

    # ---------------- option assembly ----------------
    # G1 corpus: roff-unescaped man text + the names that mdoc `Fl` macros spell (a form that
    # exists only as `Fl Fl x` never occurs literally in the raw text) + help + completions.
    fl_expand = []
    for l in man_text.splitlines():
        m = re.match(r"^\.\s*Fl\s+Fl\s+(\S+)", l)
        if m:
            fl_expand.append("--" + unescape_tok(m.group(1)))
            continue
        m = re.match(r"^\.\s*Fl\s+(\S+)", l)
        if m and unescape_tok(m.group(1)) != "Fl":
            fl_expand.append("-" + unescape_tok(m.group(1)))
    doc_blob = roff.unescape(man_text) + "\n" + " ".join(fl_expand) + "\n" + \
        "\n".join(b["tag_text"] for b in (pg.option_blocks() if pg is not None else [])) + "\n" + \
        help_text + "\n" + "".join(t[3] for t in comp_files)
    if pg is not None and stats["n_man_opts"] < 5:
        _inline_all = pg.inline_option_forms()
        doc_blob = doc_blob + "\n" + "\n".join(r["rendered"] for r in _inline_all)

    opts = []
    by_form = {}

    def find(form):
        return by_form.get(form)

    def new_option(primary_form, origin):
        o = {"forms": [], "setting": "flag", "arity": "nullary", "desc": "", "value_name": None,
             "enum_values": None, "sources": [], "features": {"in_man": 0, "in_help": 0, "in_comp": 0,
                                                              "in_mopt": 0, "parsed": 0, "arity_known": 0},
             "origin": origin, "label_basis": "unknown", "flags": set()}
        opts.append(o)
        return o

    def merge_forms(o, forms, origin):
        have = {f["form"] for f in o["forms"]}
        for f in forms:
            if f["form"] in have:
                # keep the richer attachment
                for e in o["forms"]:
                    if e["form"] == f["form"] and e.get("attachment") == "none" and f.get("attachment", "none") != "none":
                        e["attachment"] = f["attachment"]
                continue
            o["forms"].append(f)
            have.add(f["form"])
        for f in o["forms"]:
            by_form.setdefault(f["form"], o)

    # -- man options
    man_opts_raw = []
    if pg is not None:
        for b in pg.option_blocks():
            rec = helptext.parse_header(b["tag_text"])
            if not rec:
                continue
            forms = norm_forms(rec["forms"])
            if not forms:
                continue
            arg = rec.get("arg")
            forms, arg = literalize(forms, arg)
            enum = None
            if arg:
                enum = split_arg(arg.get("value"))
            if enum is None and rec.get("desc"):
                enum = helptext._enum_from_desc(rec["desc"])
            desc, lmap = (("", []) if b["body_end"] < b["body_start"] else pg.render(b["body_start"], b["body_end"]))
            sents = sentences(desc, lmap, max_n=3)
            dtext = " ".join(s["text"] for s in sents)[:600]
            # header / body source spans
            s_tag = src("man", man_rel, man_sha, b["tag_start"], b["tag_end"], quote=b["tag_text"])
            s_body = src("man", man_rel, man_sha, b["body_start"], b["body_end"]) if desc else None
            man_opts_raw.append({"forms": forms, "arg": arg, "enum": enum, "desc": dtext, "tag": b["tag_text"],
                                 "sources": [s_tag] + ([s_body] if s_body else []), "section": b["section"]})
    stats["n_man_opts"] = len(man_opts_raw)

    for rec in man_opts_raw:
        forms = rec["forms"]
        hit = None
        for f in forms:
            if f["form"] in by_form:
                hit = by_form[f["form"]]
                break
        if hit is None:
            hit = new_option(forms[0]["form"], "man")
        merge_forms(hit, forms, "man")
        hit["features"]["in_man"] = 1
        hit["features"]["in_mopt"] = 1
        hit["features"]["parsed"] = 1
        arg = rec["arg"]
        if arg:
            hit["arity"] = "one"
            hit["setting"] = "--arg=V" if any(f["attachment"] == "attached" for f in forms) else "--arg V"
            hit["value_name"] = arg.get("value")
            hit["features"]["arity_known"] = 1
        if rec["enum"]:
            hit["enum_values"] = rec["enum"]
        if rec["desc"] and (not hit["desc"] or hit["origin"] != "man"):
            hit["desc"] = rec["desc"]
        hit["sources"].extend(rec["sources"])
        hit["flags"].add("man")

    # -- inline Fl forms (mdoc inline options: SYNOPSIS `.Op Fl x`, DESCRIPTION prose)
    n_inline = 0
    if pg is not None and stats["n_man_opts"] < 5:
        inline_raw = pg.inline_option_forms()
        for rec in inline_raw:
            parsed = helptext.parse_header(rec["header"])
            if not parsed:
                continue
            forms = [f for f in norm_forms(parsed["forms"]) if f["form"].lstrip("-") in rec["names"]]
            if not forms:
                continue
            arg = parsed.get("arg")
            if arg and arg.get("value") and arg["value"].lstrip("-") not in rec["names"] \
                    and len(arg["value"]) > 12:
                arg = None
            dtext = ""
            if rec["section"] == "DESCRIPTION":
                body = rec["rendered"]
                sents = sentences(body, [rec["line"]] * max(1, len(body)), max_n=2)
                dtext = " ".join(s["text"] for s in sents)[:400]
            s_tag = src("man", man_rel, man_sha, rec["line"], rec["line"], quote=rec["rendered"][:160])
            hit = None
            for f in forms:
                if f["form"] in by_form:
                    hit = by_form[f["form"]]
                    break
            if hit is None:
                hit = new_option(forms[0]["form"], "man-inline")
            merge_forms(hit, forms, "man-inline")
            hit["features"]["in_man"] = 1
            hit["features"]["parsed"] = 0
            if arg and hit["arity"] == "nullary":
                hit["arity"] = "one"
                hit["setting"] = "--arg V"
                hit["value_name"] = arg.get("value")
                hit["features"]["arity_known"] = 1
            if dtext and not hit["desc"]:
                hit["desc"] = dtext
            hit["sources"].append(s_tag)
            hit["flags"].add("man-inline")
            n_inline += 1
    stats["n_man_inline"] = n_inline

    # -- help options
    help_opts_raw = []
    if hlp:
        for o in hlp["options"]:
            forms = norm_forms(o["forms"])
            arg = o.get("arg")
            enum = helptext._enum_from_desc(o.get("desc", "")) if o.get("desc") else None
            if arg and arg.get("value"):
                enum = split_arg(arg["value"]) or enum
            help_opts_raw.append({"forms": forms, "arg": arg, "enum": enum, "desc": re.sub(r"\s+", " ", o.get("desc", "")).strip()[:600],
                                  "line": o["line"]})
    stats["n_help_opts"] = len(help_opts_raw)

    for rec in help_opts_raw:
        forms = rec["forms"]
        if not forms:
            continue
        hit = None
        for f in forms:
            if f["form"] in by_form:
                hit = by_form[f["form"]]
                break
        s = src("help", help_rel, help_sha, rec["line"], rec["line"], quote=rec["desc"] or None)
        if hit is None:
            hit = new_option(forms[0]["form"], "help")
            hit["arity_known"] = False
        merge_forms(hit, forms, "help")
        hit["features"]["in_help"] = 1
        hit["features"]["parsed"] = 1
        if rec["desc"] and not hit["desc"]:
            hit["desc"] = rec["desc"]
        if rec["arg"] and hit["arity"] == "nullary":
            # man silent on arity (or no man): take help's
            hit["arity"] = "optional" if rec["arg"].get("optional") else "one"
            hit["setting"] = ("optional-arg" if rec["arg"].get("optional") else
                              ("--arg=V" if rec["arg"].get("attachment") == "attached" else "--arg V"))
            hit["value_name"] = hit["value_name"] or rec["arg"].get("value")
            hit["features"]["arity_known"] = 1
            hit["flags"].add("arity-from-help")
        if rec["enum"] and not hit["enum_values"]:
            hit["enum_values"] = rec["enum"]
        hit["sources"].append(s)
        hit["flags"].add("help")

    # -- usage-line forms (bundles of short flags, [--long arg]) as low-confidence additions
    usage_forms = []
    usage_lines = list(hlp["usage"]) if hlp else []
    if pg is not None:
        syn_text, _ = pg.synopsis()
        if syn_text:
            usage_lines = usage_lines + syn_text.splitlines()
    for uline in usage_lines:
        for m in re.finditer(r"\[-([A-Za-z0-9]{2,})\]", uline):
            for ch in m.group(1):
                usage_forms.append(("-" + ch, None, False))
        for m in re.finditer(r"\[(--[A-Za-z][-A-Za-z0-9_]*)(?:\s+([A-Za-z][-\w\[\].,]*|=[^\s\]]+))?\]", uline):
            spec = None
            if m.group(2):
                spec = helptext._arg_spec(m.group(2) if m.group(2).startswith("=") else m.group(2))
            usage_forms.append((m.group(1), spec, True))
    n_new_usage = 0
    for form, spec, is_long in usage_forms:
        if form in by_form:
            continue
        o = new_option(form, "usage")
        merge_forms(o, [{"form": form, "style": "long" if is_long else "short",
                         "attachment": spec["attachment"] if spec else "none"}], "usage")
        flags = o["flags"]
        if help_rel:
            o["features"]["in_help"] = 0  # not from the option table; usage only
            o["sources"].append(src("help", help_rel, help_sha, 1, 1, quote=None))
            flags.add("usage")
        if man_rel:
            o["sources"].append(src("man", man_rel, man_sha, 1, 1))
        if spec:
            o["arity"] = "one"
            o["setting"] = "--arg=V" if spec.get("attachment") == "attached" else "--arg V"
            o["value_name"] = spec.get("value")
        n_new_usage += 1
    stats["n_usage_forms"] = n_new_usage

    # -- completion options
    comp_new = 0
    by_form_comp = {}
    for rec in comp_recs:
        f = rec["name"]
        if f in by_form:
            o = by_form[f]
            o["features"]["in_comp"] = 1
            o["sources"].append(src("completions", rec["rel"], rec["sha"], 1, 1, quote=rec.get("spec"),
                                    variant=rec.get("variant")))
            if rec.get("desc") and not o["desc"]:
                o["desc"] = re.sub(r"\s+", " ", rec["desc"])[:600]
            if rec.get("arity") and o["arity"] == "nullary" and o["features"]["arity_known"] == 0:
                o["arity"] = "one"
                o["setting"] = "--arg V"
                o["value_name"] = o["value_name"] or "value"
                o["features"]["arity_known"] = 1
                o["flags"].add("arity-from-comp")
            o["flags"].add("comp")
            continue
        if family == "macos":
            # macOS completion files are upstream GNU documents (2-R28: 8.0 % binary match):
            # never a source of new forms there (2-R31: comp-only 2.1 %).
            continue
        o = by_form_comp.get(f)
        if o is None:
            o = new_option(f, "comp")
            o["features"]["in_comp"] = 1
            o["features"]["parsed"] = 1
            o["features"]["arity_known"] = 1 if rec.get("arity") is not None else 0
            merge_forms(o, [{"form": f, "style": "long" if f.startswith("--") else "short",
                             "attachment": "attached" if rec.get("arity") else "none"}], "comp")
            if rec.get("arity"):
                o["arity"] = "one"
                o["setting"] = "--arg V"
                o["value_name"] = "value"
            by_form_comp[f] = o
            comp_new += 1
        o["sources"].append(src("completions", rec["rel"], rec["sha"], 1, 1, quote=rec.get("spec"),
                                variant=rec.get("variant")))
        if rec.get("desc") and not o["desc"]:
            o["desc"] = re.sub(r"\s+", " ", rec["desc"])[:600]
    stats["n_comp_opts"] = comp_new

    # ---------------- finalize options ----------------
    used_labels: set[str] = set()
    disagreements = []
    out_options = []
    for o in opts:
        forms = o["forms"]
        # G1/G2: forms must occur in the doc blob and keep their dash
        good = []
        for f in forms:
            tok = f["form"].split("=")[0]
            if not f["form"].startswith("-"):
                stats["n_gate_dropped"] += 1
                stats.setdefault("gate_dropped_forms", []).append(f["form"])
                continue
            if tok not in doc_blob:
                stats["n_gate_dropped"] += 1
                stats.setdefault("gate_dropped_forms", []).append(f["form"])
                continue
            good.append(f)
        if not good:
            continue
        o["forms"] = good
        label, basis = labels.label_for(good, program=name)
        o["label"] = labels.dedupe_label(label, used_labels)
        o["label_basis"] = basis
        arity = o["arity"]
        if arity == "nullary" and o["enum_values"]:
            arity = "one"
        item = {
            "id": f"opt:{name}:{good[0]['form']}",
            "forms": good,
            "label": o["label"],
            "setting": o["setting"] if arity != "nullary" else "flag",
            "arity": arity,
            "description": o["desc"],
            "provenance": None,  # filled below
            "field_provenance": {},
            "features": o["features"],
            "origin": o["origin"],
            "label_basis": o["label_basis"],
        }
        if arity != "nullary":
            vname = o["value_name"] or o["label"]
            vname = re.sub(r"[^A-Za-z0-9_.-]+", "-", vname).strip("-") or "value"
            kind = labels.kind_for(vname, o["label"], o["enum_values"])
            if kind not in VALUE_KINDS:
                kind = "text"
            v = {"name": vname, "description": o["desc"], "kind": kind}
            if o["enum_values"]:
                v["enum_values"] = o["enum_values"][:24]
            item["value"] = v
        # confidence: 2-R31 bucket from doc sources (score added at graph stage with cons_k/fam_n)
        f = o["features"]
        bucket = "high" if (f["in_man"] and f["in_help"]) else ("medium" if f["in_man"] or f["in_help"] else "low")
        method = "parsed" if (f["in_man"] or f["in_help"]) else "parsed"
        sources = o["sources"] or [src("man", man_rel or "programs/%s/meta.json" % name, meta_sha if not man_rel else man_sha, 1, 1)]
        item["provenance"] = prov(method, sources, confidence=bucket)
        item["field_provenance"] = {
            "forms": prov("parsed", [s for s in sources if s["kind"] in ("man", "help", "completions")][:3], confidence=bucket),
            "label": prov("deduced", sources[:1], confidence="medium",
                          note=f"{labels.LABEL_MAP_VERSION}; basis={o['label_basis']}"),
            "description": prov("extracted" if o["desc"] else "pending", [s for s in sources if s["kind"] != "completions"][:2] or sources[:1],
                                confidence=bucket if o["desc"] else "low"),
        }
        if arity != "nullary":
            item["field_provenance"]["value"] = prov("deduced", sources[:1], confidence="medium",
                                                     note=f"{labels.KIND_MAP_VERSION}; kind from value name/label")
        out_options.append(item)

        # disagreement: arity stated by man (nullary) vs completion/help (takes a value)
        if "man" in o["flags"] and ("arity-from-help" in o["flags"] or "arity-from-comp" in o["flags"]):
            tag = o.get("tag", "")
            tagtxt = [r["tag"] for r in man_opts_raw if any(ff["form"] in {x["form"] for x in good} for ff in r["forms"])]
            disagreements.append({
                "field": "options", "item": f"{o['label']} ({good[0]['form']})",
                "sources": sources[:3],
                "note": "source arity conflict recorded: one source documents no argument, another documents a value; the richer arity was kept and the conflict kept here",
                "resolution": "recorded",
            })
    stats["n_disagreements"] = len(disagreements)

    # ---------------- synopsis ----------------
    syn_sources = []
    syn_sentences = []
    syn_lookup = syn.lookup(name, meta.get("owner"))
    if syn_lookup:
        kind, text, sfile, line = syn_lookup
        rel = os.path.relpath(sfile, snap_dir).replace("\\", "/")
        syn_sentences.append({"text": text.rstrip(".") + ".", "sources": [src(kind, rel, sha_of(sfile), line, line, quote=text)]})
        syn_sources.append(src(kind, rel, sha_of(sfile), line, line))
        stats[kind + "_used"] = True
    if pg is not None:
        nl, nl_lines = pg.name_line()
        if nl:
            cand = nl.rstrip(".") + "."
            if not syn_sentences or cand.lower() not in syn_sentences[0]["text"].lower():
                syn_sentences.append({"text": cand, "sources": [src("man", man_rel, man_sha,
                                                                    min(nl_lines) if nl_lines else 1,
                                                                    max(nl_lines) if nl_lines else 1, quote=nl)]})
    if pg is not None:
        dsec = pg.section("DESCRIPTION")
        if dsec:
            dt, dl = pg.render(dsec[0], min(dsec[1], dsec[0] + 12))
            for s in sentences(dt, dl, max_n=1, min_chars=20):
                if all(s["text"].lower() not in x["text"].lower() for x in syn_sentences):
                    syn_sentences.append({"text": s["text"], "sources": [src("man", man_rel, man_sha, s["span"][0], s["span"][1])]})
                    break
    if not syn_sentences and hlp:
        first = ""
        if hlp.get("tagline"):
            first = hlp["tagline"]
        elif hlp["prose"]:
            cand = [p for p in hlp["prose"] if not p.startswith("BusyBox v")]
            first = cand[0] if cand else ""
        if first:
            syn_sentences.append({"text": first.rstrip(".") + ".", "sources": [src("help", help_rel, help_sha, 1, 1, quote=first)]})
    if not syn_sentences and hlp and hlp["usage"]:
        first = hlp["usage"][0]
        syn_sentences.append({"text": first, "sources": [src("help", help_rel, help_sha, 1, 1, quote=first)]})
    syn_sentences = syn_sentences[:3]
    syn_text = " ".join(s["text"] for s in syn_sentences)
    synopsis_field = env({"text": syn_text, "sentences": syn_sentences},
                         prov("extracted" if syn_sentences else "pending",
                              syn_sources or ([src("man", man_rel, man_sha, 1, 1)] if man_rel else [src("dataset-meta", meta_rel, meta_sha, 1, meta_lines)]),
                              confidence="high" if syn_sentences else "low"))

    # ---------------- description (extractive floor) ----------------
    desc_sentences = []
    if pg is not None:
        secs = [("DESCRIPTION", 1000), ("ENVIRONMENT", 6), ("FILES", 6), ("EXIT STATUS", 6), ("NOTES", 6), ("EXAMPLES", 4)]
        wc = 0
        for secname, cap_words in secs:
            sec = pg.section(secname)
            if not sec:
                continue
            t, lm = pg.render(sec[0], sec[1])
            for s in sentences(t, lm):
                if len(s["text"]) < 12:
                    continue
                if wc + len(s["text"].split()) > 1000:
                    break
                desc_sentences.append({"text": s["text"], "sources": [src("man", man_rel, man_sha, s["span"][0], s["span"][1])]})
                wc += len(s["text"].split())
        # top up from option bodies towards the 400-word floor (protocol 23 §2.3)
        if wc < 400:
            for r in man_opts_raw:
                if not r["desc"]:
                    continue
                s0 = r["desc"].split(". ")[0].strip()
                if len(s0) < 20 or any(s0 in d["text"] for d in desc_sentences):
                    continue
                desc_sentences.append({"text": s0.rstrip(".") + ".", "sources": r["sources"][-1:] or [src("man", man_rel, man_sha, 1, 1)]})
                wc += len(s0.split())
                if wc >= 440:
                    break
        desc_method = "extracted"
        desc_srcs = [src("man", man_rel, man_sha, 1, len(man_text.splitlines()))]
    else:
        desc_method = "extracted" if hlp else "pending"
        desc_srcs = [src("help", help_rel, help_sha, 1, 1)] if hlp else []
        if hlp:
            body = " ".join(hlp["prose"] + [f"{o['desc']}" for o in help_opts_raw if o["desc"]][:30])
            for s in sentences(body, [1] * len(body)):
                desc_sentences.append({"text": s["text"], "sources": [src("help", help_rel, help_sha, 1, 1)]})
    desc_text = " ".join(s["text"] for s in desc_sentences)
    desc_words = len(desc_text.split())
    description_field = env({"text": desc_text, "sentences": desc_sentences},
                            prov(desc_method, desc_srcs, confidence="high" if desc_sentences else "low",
                                 note="extractive floor: verbatim sentences with source spans; polysemous pages not shortened"))

    # ---------------- usage / positionals ----------------
    syn_text_man, syn_lmap = pg.synopsis() if pg is not None else ("", [])
    usage_lines_man = [l.strip() for l in syn_text_man.splitlines() if l.strip()] if syn_text_man else []
    invocations = [{"argv": l} for l in usage_lines_man[:8]]
    usage_text = (syn_text or "")[:900]
    usage_field = env({"text": usage_text, "invocations": invocations},
                      prov("deduced" if usage_lines_man or usage_lines else "pending",
                           ([src("man", man_rel, man_sha, 1, man_sha and len(man_text.splitlines()))] if man_rel else []) +
                           ([src("help", help_rel, help_sha, 1, 1)] if help_rel and usage_lines else []),
                           confidence="medium" if usage_lines_man or usage_lines else "low"))

    # operands: (a) operand blocks of the man page (.It Ar file ...), (b) tokens of the primary
    # invocation that are not options / option arguments.  Approximate by construction: labelled
    # method deduced, confidence low (protocol 23 §4.3 lists operands as SYNOPSIS-derived).
    positionals = []
    cand_ops = []  # (name, many, bracketed, line)
    OPERAND_WORDS = {"file", "files", "dir", "directory", "path", "archive", "pattern", "patterns",
                     "string", "name", "source", "dest", "target", "url", "command", "script",
                     "user", "group", "host", "expression", "regexp", "template", "operand", "operands"}
    PLACEHOLDER_STOP = {"OPTION", "OPTIONS", "ARG", "ARGS", "ARG...", "OPTS"}
    if pg is not None:
        for b in pg.blocks:
            if b["kind"] != "it":
                continue
            raw_tag = b.get("tag_raw", "").strip()
            if not raw_tag.startswith("Ar "):
                continue
            rendered = roff.render_mdoc(raw_tag.split(), name)
            m = re.match(r"^([A-Za-z][\w-]*)(\s*\.\.\.|…)?$", rendered.strip())
            if not m:
                continue
            w = m.group(1)
            if len(w) < 3 or w.lower() in ("usage", "the", "and", "for"):
                continue
            # an .It Ar tag is an operand only when it is not an option's own argument value
            if not (w.lower() in OPERAND_WORDS or w.isupper()) or w.lower() in ("key", "module"):
                continue
            if w not in [c[0] for c in cand_ops] and len(cand_ops) < 4:
                cand_ops.append((w, bool(m.group(2)), False, b["tag_start"]))
    if not cand_ops:
        if usage_lines_man:
            primary = usage_lines_man[0]
        elif usage_lines:
            primary = usage_lines[0]
        else:
            primary = ""
        # keep only the first invocation when the synopsis holds several `<name> ...` lines
        parts = re.split(r"(?<!^)(?=\b%s\b)" % re.escape(name), primary)
        if len(parts) > 1:
            primary = parts[0]
        prim = re.sub(r"^usage:\s*", "", primary, flags=re.I)
        prim = re.sub(r"\{[^}]*\}", " ", prim)
        prim = re.sub(r"\([^)]*\)", " ", prim)
        prim = prim.replace(f"{name} ", " ", 1).replace("[OPTION]...", " ").replace("[OPTION...]", " ")
        prim = re.sub(r"\[-\[[^\]]*\]\]", " ", prim)
        prim = re.sub(r"\[-[^\]]*\]", " ", prim)
        prim = re.sub(r"\[\s*--?[^\]]*\]", " ", prim)
        prim = re.sub(r"-[A-Za-z0-9]+\s+(?:<[^>]+>|[A-Z][A-Z0-9_]*)", " ", prim)
        prim = re.sub(r"--[A-Za-z][-\w]*(?:[= ]\S+)?", " ", prim)
        for tok in re.split(r"[\s,]+", prim):
            raw_tok = tok
            t = tok.strip("[]|")
            if not t or t.startswith("-"):
                continue
            m = re.match(r"^([A-Za-z][\w.-]*?)(\.\.\.|…)?\]?$", t)
            if not m:
                continue
            nm = m.group(1)
            is_upper = nm.isupper() and len(nm) >= 3 and nm not in PLACEHOLDER_STOP
            is_word = nm.lower() in OPERAND_WORDS
            if not (is_upper or is_word):
                continue
            if nm not in [c[0] for c in cand_ops]:
                cand_ops.append((nm, bool(m.group(2)), "[" in raw_tok, 1))
    for order, (nm, many, bracketed, line) in enumerate(cand_ops[:4], 1):
        kind = labels.kind_for(nm, nm.lower())
        if kind not in VALUE_KINDS or kind == "text":
            kind = "file" if nm.lower().startswith(("file", "archive")) else ("dir" if nm.lower().startswith("dir") else "other")
        positionals.append({
            "name": nm, "label": nm.lower() if nm.isupper() else nm,
            "description": "", "kind": kind,
            "required": (not bracketed) and not many, "arity": "many" if many else "one",
            "order": order, "input_variables": [nm.lower() if nm.isupper() else nm], "output_variables": [],
            "provenance": prov("deduced", [src("man", man_rel, man_sha, line, line)] if man_rel else ([src("help", help_rel, help_sha, 1, 1)] if help_rel else []),
                               confidence="low", note="operand token from the primary usage/synopsis line or an .It Ar operand block"),
        })
    positionals_field = env(positionals, prov("deduced", [src("man", man_rel, man_sha, 1, 1)] if man_rel else [src("help", help_rel, help_sha, 1, 1)] if help_rel else [src("dataset-meta", meta_rel, meta_sha, 1, meta_lines)],
                                              confidence="low" if positionals else "low"))

    # ---------------- inputs / outputs ----------------
    inputs_value = []
    for p in positionals:
        inputs_value.append({"name": p["name"], "label": p["label"], "description": "", "kind": p["kind"],
                             "required": p["required"], "assumed": False, "provenance": p["provenance"]})
    # environment variables from ENVIRONMENT blocks (mdoc .It Ev NAME)
    if pg is not None and pg.section("ENVIRONMENT"):
        a, b = pg.section("ENVIRONMENT")
        for blk in pg.blocks:
            if not (a <= blk["tag_start"] <= b):
                continue
            tag = blk.get("tag_raw", "").strip()
            if tag.startswith("Ev ") or tag.startswith("It Ev"):
                v = tag.split("Ev", 1)[1].strip().split()[0] if "Ev" in tag else tag.split()[0]
                if re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", v) and v not in {i["name"] for i in inputs_value}:
                    dt, _ = pg.render(blk["body_start"], blk["body_end"]) if blk["body_end"] >= blk["body_start"] else ("", [])
                    inputs_value.append({"name": v, "label": v.lower().replace("_", "-"), "description": dt[:400],
                                         "kind": "text", "required": False, "assumed": True,
                                         "provenance": prov("extracted", [src("man", man_rel, man_sha, blk["tag_start"], blk["body_end"])], confidence="medium")})
    inputs_field = env(inputs_value, prov("deduced" if inputs_value else "pending",
                                          [src("man", man_rel, man_sha, 1, 1)] if man_rel else [src("dataset-meta", meta_rel, meta_sha, 1, meta_lines)],
                                          confidence="medium" if inputs_value else "low"))

    outputs_value = [{"name": "standard-output", "label": "standard output", "destination": "stdout",
                      "description": "Primary output written to standard output.", "kind": "data",
                      "required": True, "assumed": True,
                      "provenance": prov("inferred", [src("dataset-meta", meta_rel, meta_sha, 1, meta_lines)], confidence="low")}]
    for item in out_options:
        if item["label"] in ("output-file", "in-place") or (item.get("value") or {}).get("kind") == "file" and item["label"].startswith("output"):
            outputs_value.append({"name": item["label"], "label": item["label"],
                                  "destination": "file" if item["label"] != "in-place" else "file",
                                  "description": item["description"], "kind": "file", "required": False, "assumed": False,
                                  "provenance": prov("inferred", item["provenance"]["sources"][:1], confidence="low")})
            break
    outputs_field = env(outputs_value, prov("deduced", [src("dataset-meta", meta_rel, meta_sha, 1, meta_lines)], confidence="low",
                                            note="stdout always; output-file when an option maps to it"))

    # ---------------- outcome ----------------
    effects = [{"kind": "stdout", "description": "Primary output on standard output."}]
    if inputs_value:
        effects.append({"kind": "fs-read", "description": "Reads the named input operands when present."})
    if any(o["label"] == "output-file" for o in out_options):
        effects.append({"kind": "fs-write", "description": "Writes the output file when the output option is used."})
    outcome_value = {"extensible": True,
                     "text": "Effects inferred deterministically from inputs, outputs and option labels; no model run.",
                     "effects": effects}
    outcome_field = env(outcome_value, prov("inferred", [src("dataset-meta", meta_rel, meta_sha, 1, meta_lines)], confidence="low"))

    # ---------------- references ----------------
    references_value = []
    if pg is not None:
        for ref in pg.see_also():
            tgt_name = ref["name"]
            tgt_dir = os.path.join(snap_dir, "programs", tgt_name)
            resolved = os.path.isdir(tgt_dir)
            references_value.append({
                "name": tgt_name, "section": ref["section"], "resolved": resolved,
                "target": f"data/graph/cards/{snapshot}/{tgt_name}.json" if resolved else None,
                "provenance": prov("parsed", [src("man", man_rel, man_sha, ref["line"], ref["line"])], confidence="high"),
            })
    references_field = env(references_value, prov("parsed" if references_value else "pending",
                                                  [src("man", man_rel, man_sha, 1, 1)] if man_rel else [src("help", help_rel, help_sha, 1, 1)] if help_rel else [src("dataset-meta", meta_rel, meta_sha, 1, meta_lines)],
                                                  confidence="high" if references_value else "low"))

    # ---------------- coverage ----------------
    def cov(present, count=None, files=None, notes=None):
        d = {"present": present}
        if count is not None:
            d["count"] = count
        if files:
            d["files"] = files
        if notes:
            d["notes"] = notes
        return d

    n_help_files = len([f for f in (os.listdir(os.path.join(prog_dir, "help")) if os.path.isdir(os.path.join(prog_dir, "help")) else []) if f.endswith((".out", ".err"))])
    coverage_value = {
        "man": cov(bool(man_rel), len(man_candidates), [f"programs/{name}/{man_rel}"] if man_rel else None),
        "help": cov(bool(hlp), n_help_files, [f"programs/{name}/{help_rel}"] if help_rel else None),
        "subhelp": cov(False),
        "completions": cov(bool(comp_files), len(comp_files), [f"programs/{name}/{c[0]}" for c in comp_files]),
        "info": cov(bool(meta.get("docs", {}).get("doc_dir")) and False),
        "docdir": cov(bool(meta.get("docs", {}).get("doc_dir")), notes=meta.get("docs", {}).get("doc_dir")),
        "whatis": cov(bool(syn_lookup and syn_lookup[0] == "whatis")),
        "pkgdesc": cov(bool(syn_lookup and syn_lookup[0] == "pkgdesc")),
    }
    cov_srcs = [src("dataset-meta", meta_rel, meta_sha, 1, meta_lines)]
    coverage_field = env(coverage_value, prov("parsed", cov_srcs, confidence="high"))

    # ---------------- program identity ----------------
    kind = "binary"
    rp = meta.get("real_path") or ""
    owner = meta.get("owner")
    if owner == "/bin/busybox" or os.path.basename(rp) == "busybox":
        kind = "multicall"
    elif rp and os.path.basename(rp) != name:
        kind = "alias"
    elif meta.get("paths") and len(meta["paths"]) > 1 and rp and rp not in meta["paths"]:
        kind = "multicall"
    program_value = {
        "name": name, "family": family, "snapshot": snapshot,
        "paths": meta.get("paths") or [], "real_path": rp or "",
        "kind": kind, "class": meta.get("class"), "owner": owner,
        "version": None, "added_for_docs": bool(meta.get("added_for_docs")),
        "in_path": bool(meta.get("in_path")), "binary_sha256": meta.get("sha256"),
        "man_date": pg.date if pg is not None else None,
    }
    program_srcs = [src("dataset-meta", meta_rel, meta_sha, 1, meta_lines)]
    if man_rel:
        program_srcs.append(src("man", man_rel, man_sha, 1, 1))
    program_field = env(program_value, prov("parsed", program_srcs, confidence="high",
                                            note="identity from meta.json (+ .Dd/.TH date from the man page); binary_sha256 is null where the harvest did not hash the file (Linux snapshots)"))

    # ---------------- gates ----------------
    gates = {
        "G1_forms_in_doc": stats["n_gate_dropped"] == 0,
        "G2_dash": all(f["form"].startswith("-") for o in out_options for f in o["forms"]),
        "G3_labels": all(re.match(r"^[a-z0-9]+(-[a-z0-9]+)*$", o["label"]) for o in out_options),
        "G4_kinds": all(o["value"]["kind"] in VALUE_KINDS for o in out_options if "value" in o),
        "G8_words": 400 <= desc_words <= 1000,
    }
    card = {
        "schema_version": "1.0",
        "card_id": f"{family}/{snapshot}/{name}",
        "program": program_field,
        "synopsis": synopsis_field,
        "description": description_field,
        "description_synth": env({"text": None, "sentences": [], "gate": {"sentence_support": 0.0, "passed": False, "unsupported_sentences": 0}},
                                 prov("pending", [], confidence="low", review="pending",
                                      note="not run: hook D-description (2B P2 + sentence-support gate); placeholder only")),
        "usage": usage_field,
        "inputs": inputs_field,
        "outputs": outputs_field,
        "options": env(out_options, prov("parsed",
                                         ([src("man", man_rel, man_sha, 1, len(man_text.splitlines()))] if man_rel else []) +
                                         ([src("help", help_rel, help_sha, 1, 1)] if help_rel else []) +
                                         ([src("completions", c[0], sha_of(c[1]), 1, 1) for c in comp_files[:2]]),
                                         confidence="high" if any(o["provenance"]["confidence"] == "high" for o in out_options) else ("medium" if out_options else "low"),
                                         note=f"merged from man/help/completions; label {labels.LABEL_MAP_VERSION}; {stats['n_man_opts']} man, {stats['n_help_opts']} help, {stats['n_comp_opts']} comp-only, {stats['n_usage_forms']} usage-only")),
        "positionals": positionals_field,
        "outcome": outcome_field,
        "references": references_field,
        "coverage": coverage_field,
        "disagreements": disagreements,
        "gates": gates,
        "build_stats": stats,
    }
    stats["build_ms"] = round((time.perf_counter() - t0) * 1000, 2)
    if with_ctx:
        ctx = {"pg": pg, "hlp": hlp, "man_rel": man_rel, "man_sha": man_sha, "man_text": man_text,
               "man_lines": len(man_text.splitlines()) if man_text else 0,
               "help_rel": help_rel, "help_sha": help_sha, "help_text": help_text,
               "comp_files": comp_files, "meta": meta, "meta_rel": meta_rel, "meta_sha": meta_sha,
               "meta_lines": meta_lines, "man_opts_raw": man_opts_raw, "help_opts_raw": help_opts_raw,
               "man_candidates": man_candidates, "doc_blob": doc_blob}
        return card, stats, ctx
    return card, stats
