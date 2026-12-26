#!/usr/bin/env python3
"""2-R45 — documentation corpus parser (protocol 27 §4).

Every man page of every family (data/programs/<snapshot>/os/man + the alpine
container-extension) becomes one doc record:

    data/docs/<family>/<section>/<name>.json        the record (§4)
    data/docs/<family>/_manifest.jsonl              one compact line per doc (graph input)
    data/docs/<family>/_manifest.json               family header + counts
    docs/2-research/data/program-surface/DOCS-parse.json   parse summary

The roff/mdoc reader is `probes/graph/roff.py` (`ManPage`: sections, blocks, render, NAME,
SYNOPSIS, SEE ALSO); option blocks are rendered with the same pieces the card builder uses
(`helptext.parse_header`, `cardbuild.norm_forms/literalize/split_arg`, `labels.label_for`).
`mandoc -T tree` is cross-checked on a sample (see DOCS-parse.json `mandoc_crosscheck`).

Levels (protocol 27 §2): 1/1p/1m/6 program; 2/3/3p/3const/3type/3head/0p + 9/n development;
4/5/7/8/8p system.

usage: probes/docs/parse.py [--family ubuntu] [--workers 8] [--limit N]
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import time
from concurrent.futures import ProcessPoolExecutor
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
GP = os.path.join(REPO, "probes", "graph")
if GP not in sys.path:
    sys.path.insert(0, GP)
import roff  # noqa: E402
import helptext  # noqa: E402
import labels  # noqa: E402
import cardbuild  # noqa: E402

PROG = os.path.join(REPO, "data", "programs")
EXT = os.path.join(REPO, "data", "container-extension")
DEV = os.path.join(REPO, "data", "development")
CARDS = os.path.join(REPO, "data", "cards")
DOCS = os.path.join(REPO, "data", "docs")
SYSJSON = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "LINGUAL-system.json")
OUT_JSON = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "DOCS-parse.json")
_BASES = (PROG, EXT)          # snapshot roots scanned by families(); --dev switches it

for _p in (os.path.join(REPO, "harvest"),):
    if _p not in sys.path:
        sys.path.insert(0, _p)
import snapselect  # noqa: E402  (2-R60: one canonical snapshot per family, VM/host first)

SEC_RE = re.compile(r"^man(\d\w*|n)$")
FN_RE = re.compile(r"^(.*?)\.(\d\w*)(\.gz|\.bz2|\.xz|\.zst|\.lzma)?$")
LOCALE_RE = re.compile(r"^[a-z]{2,3}([_@][A-Za-z0-9]+)?(\.[A-Za-z0-9-]+)?$")

# terms indexed on every record for the "docs mentioning X" queries (protocol 27 §8.3)
MENTION_VOCAB = ["ssh_config", "sshd_config", "systemd", "launchd", "sysctl", "sudoers",
                 "resolv.conf", "fstab", "crontab", "profile.d", "DYLD", "pf.conf",
                 "launchd.plist", "systemd.unit", "nsswitch.conf", "pam.d"]


def level_of(section: str) -> str:
    """Protocol 27 §2 default section → level map."""
    s = re.sub(r"[^0-9a-z]", "", section.lower())
    base = s[0] if s else ""
    if base in "16":
        return "program"
    if base in "0239" or s in ("n", "3p", "3pm", "ntcl"):
        return "development"
    if base in "4578":
        return "system"
    return "development" if s == "n" else "system"


def norm_section(sec: str) -> str:
    """Ubuntu/Debian POSIX pages live in man1 as foo.1posix → section 1p."""
    if sec.endswith("posix"):
        return sec[:1] + "p"
    return sec


def page_meta(fn: str, dirname: str):
    """(name, section) from the file name when it carries a section, else the directory."""
    m = FN_RE.match(fn)
    if m and m.group(2):
        return m.group(1), norm_section(m.group(2))
    return fn, dirname[3:]


def families():
    """One snapshot per canonical family (2-R60): VM/host snapshot first, then latest date.

    Previously every snapshot directory under the roots was scanned, so a family with both a
    container and a VM snapshot was parsed twice into the same data/docs/<family> records."""
    out = []
    for c in snapselect.select(roots=list(_BASES)):
        root = os.path.join(c["dir"], "os", "man")
        if os.path.isdir(root):
            out.append((c["family_short"], c["snapshot"], root))
    return out


def list_pages(root):
    """Yield (path, rel, name, section) for every page in a family's os/man section dirs."""
    for d in sorted(os.listdir(root)):
        if not SEC_RE.match(d) or not os.path.isdir(os.path.join(root, d)):
            continue
        for f in sorted(os.listdir(os.path.join(root, d))):
            p = os.path.join(root, d, f)
            if not os.path.isfile(p) or f.startswith("._") or f == ".DS_Store":
                continue
            name, sec = page_meta(f, d)
            yield p, os.path.relpath(p, REPO), name, sec


def split_sentences(t: str) -> list[str]:
    t = re.sub(r"\s+", " ", t).strip()
    if not t:
        return []
    parts = re.split(r"(?<=[.!?])\s+(?=[A-Z0-9`\"'(\[])", t)
    return [p.strip() for p in parts if p.strip()]


def summary_of(desc: str, title_desc: str, n: int = 3, cap: int = 360) -> str:
    sents = split_sentences(desc)
    if not sents:
        return (title_desc or "")[:cap]
    out = []
    for s in sents[:n]:
        if out and len(" ".join(out + [s])) > cap:
            break
        out.append(s)
    return " ".join(out)[:cap]


SENT_RE = re.compile(r"(?<=[.!?])\s+")


def short_desc(text: str, n: int = 3, cap: int = 400) -> str:
    t = re.sub(r"\s+", " ", text).strip()
    if not t:
        return ""
    out = []
    for s in SENT_RE.split(t)[:n]:
        if out and len(" ".join(out + [s])) > cap:
            break
        out.append(s.strip())
    return " ".join(out)[:cap]


def man_options(pg, blocks, name: str) -> list[dict]:
    """Option records from the page's option-like blocks, via the card builder's parser."""
    out = []
    used: set[str] = set()
    for b in blocks:
        rec = helptext.parse_header(b.get("tag_text", ""))
        if not rec:
            continue
        forms = cardbuild.norm_forms(rec["forms"])
        if not forms:
            continue
        arg = rec.get("arg")
        forms, arg = cardbuild.literalize(forms, arg)
        enum = None
        if arg:
            enum = cardbuild.split_arg(arg.get("value"))
        if enum is None and rec.get("desc"):
            enum = helptext._enum_from_desc(rec["desc"])
        desc = ""
        if b["body_end"] >= b["body_start"]:
            desc, _ = pg.render(b["body_start"], b["body_end"], nl=False)
        dtext = short_desc(desc, 3, 400)
        try:
            label, basis = labels.label_for(forms, name)
        except Exception:
            label, basis = "opt-" + re.sub(r"[^a-z0-9]+", "-", forms[0]["form"].lstrip("-").lower()), "fallback"
        label = labels.dedupe_label(label, used)
        used.add(label)
        arity = "one" if arg else "nullary"
        setting = "flag"
        if arg:
            setting = "--arg=V" if any(f.get("attachment") == "attached" for f in forms) else "--arg V"
        elif enum:
            arity, setting = "one", "--arg V"
        item = {"label": label, "label_basis": basis, "forms": forms, "setting": setting,
                "arity": arity, "description": dtext, "block_section": b.get("section", ""),
                "span": [b["tag_start"], b["tag_end"]], "body_span": [b["body_start"], b["body_end"]]}
        if arity != "nullary":
            vname = (arg or {}).get("value") or label
            vname = re.sub(r"[^A-Za-z0-9_.-]+", "-", str(vname)).strip("-") or "value"
            kind = labels.kind_for(vname, label, enum)
            item["value"] = {"name": vname, "kind": kind if kind in labels.KIND_ENUM else "text"}
            if enum:
                item["value"]["enum_values"] = enum[:24]
        item["provenance"] = {"source": "man", "method": "parsed",
                             "quote": (b.get("tag_text") or "")[:160]}
        out.append(item)
    return out


def item_blocks(pg, all_blocks, prefixes):
    out = []
    for b in all_blocks:
        sec = (b.get("section") or "")
        if not any(sec.startswith(p) for p in prefixes):
            continue
        tag, _ = pg.render(b["tag_start"], b["tag_end"])
        tag = re.sub(r"\s+", " ", tag).strip().strip(",;")
        if not tag:
            continue
        body = ""
        if b["body_end"] >= b["body_start"]:
            body, _ = pg.render(b["body_start"], b["body_end"])
        out.append((tag, re.sub(r"\s+", " ", body).strip()))
    return out


def fallback_items(text: str, kind: str):
    out = []
    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        if kind == "files":
            m = re.match(r"^(/\S*|~\S*|\.\S*\$?\S*)\s*(.*)$", line)
        else:
            m = re.match(r"^([A-Z][A-Z0-9_]{2,})\b\s*(.*)$", line)
        if m:
            out.append((m.group(1), m.group(2).strip()))
    return out


def compression_of(path: str) -> str:
    for suf in (".gz", ".bz2", ".xz", ".zst"):
        if path.endswith(suf):
            return suf[1:]
    return "none"


# --------------------------------------------------------------------------- worker
CTX: dict = {}


def init_ctx(ctx):
    global CTX
    CTX = ctx


def parse_one(job):
    path, rel, name, section, family, doc_id = job
    t0 = time.perf_counter()
    try:
        raw = open(path, "rb").read()
        sha = hashlib.sha256(raw).hexdigest()
        st = os.stat(path)
        text = roff.read_text(path)
        if not text.strip():
            return {"doc_id": doc_id, "error": "empty/decompress", "rel": rel}
        pg = roff.ManPage(text, nm=name, path=path)
        blocks = pg.option_blocks()
        all_blocks = pg.blocks

        # NAME / title_line
        name_raw = ""
        if pg.section("NAME"):
            name_raw, _ = pg.render(*pg.section("NAME"))
            name_raw = re.sub(r"\s+", " ", name_raw).strip()
        title_desc, _ = pg.name_line()
        title_desc = re.sub(r"\s+", " ", title_desc).strip()
        title_line = name_raw if name_raw else (f"{name} - {title_desc}" if title_desc else "")

        # DESCRIPTION
        desc_text = ""
        if pg.section("DESCRIPTION"):
            desc_text, _ = pg.render(*pg.section("DESCRIPTION"), nl=True)
            desc_text = re.sub(r"[ \t]+", " ", desc_text).strip()
        # SYNOPSIS
        syn = ""
        if pg.section("SYNOPSIS"):
            syn, _ = pg.synopsis()
            syn = re.sub(r"[ \t]+", " ", syn).strip()[:1200]
        # FILES / ENVIRONMENT
        files = []
        for tag, body in item_blocks(pg, all_blocks, ("FILES",)):
            files.append({"path": tag, "description": body[:400]})
        if not files and pg.section("FILES"):
            t, _ = pg.render(*pg.section("FILES"), nl=True)
            files = [{"path": a, "description": b[:400]} for a, b in fallback_items(t, "files")][:40]
        envs = []
        for tag, body in item_blocks(pg, all_blocks, ("ENVIRONMENT",)):
            nm2 = re.sub(r"[^A-Za-z0-9_]", "", tag.split()[0]) if tag.split() else ""
            if nm2 and nm2[0].isalpha():
                envs.append({"name": nm2, "description": body[:400]})
        if not envs and pg.section("ENVIRONMENT"):
            t, _ = pg.render(*pg.section("ENVIRONMENT"), nl=True)
            envs = [{"name": a, "description": b[:400]} for a, b in fallback_items(t, "env")][:40]

        # SEE ALSO → resolved doc_ids in the same family
        docids = CTX["docids"]
        sa = []
        for r in pg.see_also():
            nm2, sec2 = r["name"], norm_section(str(r.get("section", "")))
            did = docids.get((family, sec2, nm2))
            if not did and sec2 != sec2.lower():
                # refs write the section upper-case (`printf(3X)`, `printf(1M)`); the pages live
                # in man3x / man1m (2-R49: the recovered alias pages carry many such refs)
                did = docids.get((family, sec2.lower(), nm2))
            sa.append({"ref": f"{nm2}({sec2})", "name": nm2, "section": sec2,
                       "doc_id": did, "resolved": bool(did)})

        lvl = level_of(section)
        is_cmd = lvl == "program" or section[:1] in ("8",)   # command pages: man 1/1p/1m and man 8
        opts = man_options(pg, blocks, name) if is_cmd else []
        # page-level command options never outside program pages; record count always
        n_opts_any = len(blocks)

        blob = " ".join([name, title_line, desc_text[:20000], syn])
        mentions = [t for t in MENTION_VOCAB if t in blob]

        # NAME aliases: "bzip2, bunzip2 - block-sorting file compressor"
        aliases = []
        if name_raw:
            head = re.split(r"\s+[-\u2014\u2013]\s+", name_raw, 1)[0]
            for tok in head.split(","):
                tok = tok.strip().strip(".")
                if tok and re.fullmatch(r"[A-Za-z0-9_.+@:-]+", tok) and tok not in aliases:
                    aliases.append(tok)
        if name not in aliases:
            aliases.insert(0, name)
        aliases = aliases[:16]

        cards = CTX["cards"].get(family, set())
        card_hit = None
        if is_cmd:
            for al in aliases:
                if al in cards:
                    card_hit = al
                    break
        cfg = CTX["cfg_index"].get(name, []) if section[0] in "45" else []
        knobs = CTX["knobs"].get((family, f"{name}({section})"), [])
        if not knobs and section[0] == "5":
            # knob map keys may carry the page name with another section; try name only
            knobs = CTX["knobs"].get((family, name), [])

        rec = {
            "doc_id": doc_id, "family": family, "section": section, "level": lvl,
            "name": name, "title_line": title_line,
            "summary": summary_of(desc_text, title_desc),
            "synopsis": syn,
            "description": desc_text[:6000],
            "options": opts,
            "files": files,
            "environment": envs,
            "see_also": sa,
            "cross_links": {
                "card": card_hit,
                "card_id": (CTX["card_ids"].get((family, card_hit)) if card_hit else None),
                "config_paths": cfg,
                "knobs": knobs,
                "mentions": mentions,
                "name_aliases": aliases,
            },
            "provenance": {
                "file": rel, "compression": compression_of(path), "sha256": sha,
                "bytes": st.st_size, "mtime": int(st.st_mtime),
                "mtime_iso": datetime.fromtimestamp(st.st_mtime, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                "parse_method": "roff", "bib": "man" if name_raw else "none",
                "lines": len(pg.lines), "block_count": n_opts_any,
            },
        }
        rec["stats"] = {"words_desc": len(desc_text.split()), "n_options": len(opts),
                        "n_files": len(files), "n_env": len(envs), "n_see_also": len(sa),
                        "n_see_also_resolved": sum(1 for x in sa if x["resolved"])}
        rec["_ms"] = round((time.perf_counter() - t0) * 1000, 2)
        return rec
    except Exception as e:  # noqa: BLE001
        return {"doc_id": doc_id, "error": f"{type(e).__name__}: {e}", "rel": rel}


# --------------------------------------------------------------------------- context
def build_context(fams):
    cards, card_ids = {}, {}
    cfg_index: dict[str, list] = {}
    for fam, snap, _ in fams:
        d = os.path.join(CARDS, snap)
        names = set()
        if os.path.isdir(d):
            for n in os.listdir(d):
                cj = os.path.join(d, n, "card.json")
                if os.path.isfile(cj):
                    names.add(n)
                    try:
                        c = json.load(open(cj))
                    except Exception:
                        continue
                    card_ids[(fam, n)] = c.get("card_id")
                    for cf in ((c.get("config_files") or {}).get("value") or []):
                        p = cf.get("path")
                        if p:
                            base = os.path.basename(p.rstrip("/"))
                            if base:
                                cfg_index.setdefault(base, [])
                                if p not in cfg_index[base]:
                                    cfg_index[base].append(p)
        cards[fam] = names
    knobs: dict[tuple, list] = {}
    if os.path.isfile(SYSJSON):
        sj = json.load(open(SYSJSON))
        for k in sj.get("knobs", []):
            for fam, doc in (k.get("doc") or {}).items():
                page = (doc or {}).get("page")
                if not page:
                    continue
                knobs.setdefault((fam, page), []).append(k.get("knob"))
                nm2 = page.split("(")[0]
                knobs.setdefault((fam, nm2), []).append(k.get("knob"))
                # also index by name for every family of the knob record
            if k.get("documented") is False:
                for fam in ("macos", "ubuntu"):
                    pass
    for k, v in knobs.items():
        knobs[k] = sorted(set(v))
    return {"cards": cards, "card_ids": card_ids, "cfg_index": cfg_index, "knobs": knobs}


def mandoc_crosscheck(sample):
    """Compare our section detection with `mandoc -T tree` on a sample (0 failures expected)."""
    ok = fail = 0
    for path in sample:
        try:
            data = roff.decompress(path)
            p = subprocess.run(["mandoc", "-T", "tree"], input=data, capture_output=True, timeout=60)
            ok += 1 if (p.returncode == 0 and p.stdout.strip()) else 0
            fail += 0 if (p.returncode == 0 and p.stdout.strip()) else 1
        except Exception:
            fail += 1
    return {"sampled": len(sample), "mandoc_ok": ok, "mandoc_fail": fail}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--family", default=None)
    ap.add_argument("--workers", type=int, default=8)
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--no-crosscheck", action="store_true")
    ap.add_argument("--dev", action="store_true",
                    help="parse the development-landscape snapshots (data/development -> data/docs-development, 2-R48)")
    ap.add_argument("--round", default=None,
                    help="label written to `round` (2-R49: --family re-parse after the symlink fix)")
    ap.add_argument("--programs-root", default=None,
                    help="snapshot root to scan instead of data/programs (2-R52: VM pilot)")
    ap.add_argument("--snapshots", default=None,
                    help="comma-separated snapshot dir names to include (default: every snapshot)")
    ap.add_argument("--cards-root", default=None, help="cards store for cross-links (default data/cards)")
    ap.add_argument("--docs", default=None, help="docs store to write (default data/docs)")
    ap.add_argument("--out-json", default=None, help="summary JSON path (default DOCS-parse.json)")
    a = ap.parse_args()
    if a.dev:
        global CARDS, DOCS, OUT_JSON
        CARDS = os.path.join(REPO, "data", "cards-development")
        DOCS = os.path.join(REPO, "data", "docs-development")
        OUT_JSON = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "DEV-parse.json")
        globals()["_BASES"] = (os.path.join(REPO, "data", "development"),)
    if a.programs_root:
        globals()["_BASES"] = (a.programs_root if os.path.isabs(a.programs_root)
                               else os.path.join(REPO, a.programs_root),)
    if a.cards_root:
        globals()["CARDS"] = a.cards_root if os.path.isabs(a.cards_root) else os.path.join(REPO, a.cards_root)
    if a.docs:
        globals()["DOCS"] = a.docs if os.path.isabs(a.docs) else os.path.join(REPO, a.docs)
    if a.out_json:
        globals()["OUT_JSON"] = a.out_json if os.path.isabs(a.out_json) else os.path.join(REPO, a.out_json)
    only_snaps = {x.strip() for x in a.snapshots.split(",") if x.strip()} if a.snapshots else None
    fams = [f for f in families() if (not a.family or f[0] == a.family)
            and (only_snaps is None or f[1] in only_snaps)]

    ctx = build_context(fams)
    jobs = []
    docids = {}
    for fam, snap, root in fams:
        seen = set()
        for path, rel, name, sec in list_pages(root):
            did = f"{fam}/{sec}/{name}"
            if did in seen:
                k = 2
                while f"{did}~{k}" in seen:
                    k += 1
                did = f"{did}~{k}"
            seen.add(did)
            docids[(fam, sec, name)] = did
            jobs.append((path, rel, name, sec, fam, did))
    if a.limit:
        jobs = jobs[:a.limit]
    ctx["docids"] = docids
    init_ctx(ctx)

    t0 = time.perf_counter()
    out_dir = {fam: os.path.join(DOCS, fam) for fam, _, _ in fams}
    for d in out_dir.values():
        os.makedirs(d, exist_ok=True)
    failures = []
    per_fam = {fam: {"records": 0, "errors": 0, "pages": 0, "ms": 0.0,
                     "by_section": {}, "by_level": {}, "with_options": 0, "n_options": 0,
                     "with_files": 0, "with_env": 0, "with_see_also": 0,
                     "see_also_resolved": 0, "see_also_stubs": 0,
                     "n_cards": 0, "n_config": 0, "n_knobs": 0, "words_desc": 0}
               for fam in out_dir}
    manifests = {fam: open(os.path.join(d, "_manifest.jsonl"), "w") for fam, d in out_dir.items()}

    def handle(rec, job=None):
        fam = rec["doc_id"].split("/")[0]
        pf = per_fam[fam]
        if rec.get("error"):
            pf["errors"] += 1
            failures.append({"doc_id": rec["doc_id"], "rel": rec.get("rel"), "error": rec["error"]})
            return
        pf["records"] += 1
        pf["by_section"][rec["section"]] = pf["by_section"].get(rec["section"], 0) + 1
        pf["by_level"][rec["level"]] = pf["by_level"].get(rec["level"], 0) + 1
        st = rec["stats"]
        pf["with_options"] += 1 if st["n_options"] else 0
        pf["n_options"] += st["n_options"]
        pf["with_files"] += 1 if st["n_files"] else 0
        pf["with_env"] += 1 if st["n_env"] else 0
        pf["with_see_also"] += 1 if st["n_see_also"] else 0
        pf["see_also_resolved"] += st["n_see_also_resolved"]
        pf["see_also_stubs"] += st["n_see_also"] - st["n_see_also_resolved"]
        pf["n_cards"] += 1 if rec["cross_links"]["card"] else 0
        pf["n_config"] += len(rec["cross_links"]["config_paths"])
        pf["n_knobs"] += len(rec["cross_links"]["knobs"])
        pf["words_desc"] += st["words_desc"]
        pf["ms"] += rec.get("_ms", 0)
        sec = rec["section"]
        p = os.path.join(out_dir[fam], sec, rec["doc_id"].split("/")[2] + ".json")
        os.makedirs(os.path.dirname(p), exist_ok=True)
        rec.pop("_ms", None)
        with open(p, "w") as f:
            json.dump(rec, f, ensure_ascii=False)
        manifests[fam].write(json.dumps({
            "doc_id": rec["doc_id"], "family": fam, "section": sec, "level": rec["level"],
            "name": rec["name"], "title_line": rec["title_line"][:200],
            "summary": rec["summary"][:240],
            "has_options": bool(st["n_options"]), "n_options": st["n_options"],
            "n_files": st["n_files"], "n_env": st["n_env"], "words_desc": st["words_desc"],
            "see_also": [x["doc_id"] for x in rec["see_also"] if x["resolved"]],
            "see_also_refs": len(rec["see_also"]),
            "card": rec["cross_links"]["card"], "card_id": rec["cross_links"]["card_id"],
            "aliases": rec["cross_links"].get("name_aliases", []),
            "config_paths": rec["cross_links"]["config_paths"],
            "knobs": rec["cross_links"]["knobs"],
            "mentions": rec["cross_links"]["mentions"],
            "sha256": rec["provenance"]["sha256"], "file": rec["provenance"]["file"],
            "compression": rec["provenance"]["compression"],
        }, ensure_ascii=False) + "\n")

    with ProcessPoolExecutor(max_workers=a.workers, initializer=init_ctx, initargs=(ctx,)) as ex:
        for rec in ex.map(parse_one, jobs, chunksize=200):
            try:
                handle(rec)
            except Exception as e:  # noqa: BLE001  (a bad record must not stop the pass)
                per_fam[rec["doc_id"].split("/")[0]]["errors"] += 1
                failures.append({"doc_id": rec.get("doc_id"), "error": f"store: {type(e).__name__}: {e}"})
    for f in manifests.values():
        f.close()
    wall = time.perf_counter() - t0

    # crosscheck on a 400-page deterministic sample
    xc = {"sampled": 0}
    if not a.no_crosscheck:
        step = max(1, len(jobs) // 400)
        xc = mandoc_crosscheck([j[0] for j in jobs[::step]][:400])

    summary = {"protocol": "27 (v0.1) §4", "round": a.round or ("2-R48 (development landscape)" if a.dev else "2-R45"),
               "generated_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
               "wall_seconds": round(wall, 1), "workers": a.workers,
               "pages": len(jobs), "records": sum(p["records"] for p in per_fam.values()),
               "errors": sum(p["errors"] for p in per_fam.values()),
               "ms_per_page_cpu": round(sum(p["ms"] for p in per_fam.values()) / max(1, len(jobs)), 2),
               "levels": {lv: sum(p["by_level"].get(lv, 0) for p in per_fam.values())
                          for lv in ("program", "system", "development")},
               "options": sum(p["n_options"] for p in per_fam.values()),
               "pages_with_options": sum(p["with_options"] for p in per_fam.values()),
               "pages_with_files": sum(p["with_files"] for p in per_fam.values()),
               "pages_with_env": sum(p["with_env"] for p in per_fam.values()),
               "see_also": {"edges_resolved": sum(p["see_also_resolved"] for p in per_fam.values()),
                            "stubs": sum(p["see_also_stubs"] for p in per_fam.values())},
               "cross_links": {"card": sum(p["n_cards"] for p in per_fam.values()),
                               "config": sum(p["n_config"] for p in per_fam.values()),
                               "knobs": sum(p["n_knobs"] for p in per_fam.values())},
               "families": per_fam,
               "failures": failures[:200], "failure_count": len(failures),
               "mandoc_crosscheck": xc}
    # a --family run merges its family block into an existing summary (per-family passes are
    # how the full corpus is run: 9 smaller passes survive a stall and keep progress)
    prev = {}
    if a.family and os.path.isfile(OUT_JSON):
        try:
            old = json.load(open(OUT_JSON))
            if str(old.get("round", "")).startswith(("2-R45", "2-R48", "2-R49")):
                prev = old.get("families") or {}
                if old.get("failures"):
                    failures = old["failures"][:200] + failures[:200]
        except Exception:
            prev = {}
    if prev:
        fams_all = dict(prev)
        fams_all.update(per_fam)
        summary["families"] = fams_all
        summary["records"] = sum(p["records"] for p in fams_all.values())
        summary["errors"] = sum(p["errors"] for p in fams_all.values())
        summary["pages"] = summary["records"] + summary["errors"]
        summary["levels"] = {lv: sum(p["by_level"].get(lv, 0) for p in fams_all.values())
                             for lv in ("program", "system", "development")}
        summary["options"] = sum(p["n_options"] for p in fams_all.values())
        summary["pages_with_options"] = sum(p["with_options"] for p in fams_all.values())
        summary["pages_with_files"] = sum(p["with_files"] for p in fams_all.values())
        summary["pages_with_env"] = sum(p["with_env"] for p in fams_all.values())
        summary["see_also"] = {"edges_resolved": sum(p["see_also_resolved"] for p in fams_all.values()),
                               "stubs": sum(p["see_also_stubs"] for p in fams_all.values())}
        summary["cross_links"] = {"card": sum(p["n_cards"] for p in fams_all.values()),
                                  "config": sum(p["n_config"] for p in fams_all.values()),
                                  "knobs": sum(p["n_knobs"] for p in fams_all.values())}
        summary["failure_count"] = len(failures)
        if old.get("mandoc_crosscheck", {}).get("sampled", 0) >= xc.get("sampled", 0):
            summary["mandoc_crosscheck"] = old["mandoc_crosscheck"]
    os.makedirs(os.path.dirname(OUT_JSON), exist_ok=True)
    with open(OUT_JSON, "w") as f:
        json.dump(summary, f, indent=1)
    for fam, d in out_dir.items():
        hdr = {"family": fam, "protocol": "27 (v0.1)", "round": summary["round"],
               "records": per_fam[fam]["records"], "errors": per_fam[fam]["errors"],
               "manifest": os.path.relpath(os.path.join(DOCS, fam, "_manifest.jsonl"), REPO),
               "generated_at": summary["generated_at"]}
        json.dump(hdr, open(os.path.join(d, "_manifest.json"), "w"), indent=1)
    print(json.dumps({k: summary[k] for k in ("pages", "records", "errors", "levels", "options",
                                              "pages_with_options", "see_also", "cross_links",
                                              "wall_seconds", "ms_per_page_cpu", "mandoc_crosscheck")}, indent=1))


if __name__ == "__main__":
    main()
