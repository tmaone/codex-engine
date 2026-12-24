#!/usr/bin/env python3
"""desc_build.py — build the 50-doc description sample (20 man / 20 help / 10 sub) from data/programs.

seed 20261224; quotas guarantee >= 8 THIN and >= 8 LONG docs:
  man  20 = 5 thin (rendered < 800 chars) + 5 long (> 12,000 chars) + 10 normal
  help 20 = 4 thin (< 600 chars) + 3 long (> 12,000 chars) + 13 normal
  sub  10 = 2 thin (< 600 chars) + 0 long + 8 normal   (only one sub capture exceeds 12k chars
            and it is a rendered man page, not help text; rejected)
Round-robin across the nine family snapshots inside each bucket. Decoded/rendered text is
pinned in DESC-sample.json (capped at 30,000 chars; full length recorded).

Pools: man = man1/man1p/man8/man8p only (program manuals, not syscall/format pages);
help = */help/*.out|*.err passing the "help-like" filter; sub = */sub/*/*.out.
Non-docs (kernel-config dumps, directory listings, man pages captured as "help") are dropped.

usage: desc_build.py -> docs/2-research/data/program-surface/DESC-sample.json
"""
import glob, hashlib, json, os, random, re, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import desc_lib as L

SEED = 20261224
THIN = {"man": 800, "help": 600, "sub": 600}
LONG = 12000
PIN_CAP = 30000
QUOTAS = {"man": {"thin": 5, "long": 5, "normal": 10},
          "help": {"thin": 4, "long": 3, "normal": 13},
          "sub": {"thin": 2, "long": 0, "normal": 8}}
MAN_SECTIONS = ("man1", "man1p", "man8", "man8p")
CFG_RE = re.compile(r"^CONFIG_[A-Z0-9_]+[= ]", re.M)
HELPY = re.compile(r"usage|options|flags|commands", re.I)
NOT_DOC = [re.compile(r"^total \d"), re.compile(r"IO Block:"), re.compile(r";; ->>HEADER<<"),
           re.compile(r"sessionID=\d"), re.compile(r"^\s*-rw[-r]")]
MANPAGE_HEAD = re.compile(r"^[A-Za-z][A-Za-z0-9_.:-]*\(\d[A-Za-z]*\)\s{2,}[A-Z]")


def is_not_doc(t):
    head = t[:600]
    return any(r.search(head) for r in NOT_DOC)


def bucket_of(kind, n):
    if n < THIN[kind]:
        return "thin"
    if n > LONG:
        return "long"
    return "normal"


def enumerate_paths():
    fams = sorted(d for d in os.listdir(L.ROOT + "data/programs")
                  if os.path.isdir(L.ROOT + "data/programs/" + d) and not d.startswith("_"))
    pools = {"man": [], "help": [], "sub": []}
    for fam in fams:
        fd = L.ROOT + "data/programs/" + fam + "/programs"
        for p in glob.glob(fd + "/*/man/**/*", recursive=True):
            if not os.path.isfile(p):
                continue
            seg = os.path.relpath(p, L.ROOT).split("/")
            if not any(s in MAN_SECTIONS for s in seg):
                continue
            sz = os.path.getsize(p)
            if not (150 <= sz <= 250000) or p.endswith((".so", ".html", ".txt")):
                continue
            pools["man"].append({"kind": "man", "fam": fam, "prog": seg[4], "path": os.path.relpath(p, L.ROOT), "size": sz})
        for p in glob.glob(fd + "/*/help/*.out") + glob.glob(fd + "/*/help/*.err"):
            if not os.path.isfile(p):
                continue
            sz = os.path.getsize(p)
            if not (150 <= sz <= 150000):
                continue
            pools["help"].append({"kind": "help", "fam": fam, "prog": p.split("/programs/")[-1].split("/")[0],
                                  "path": os.path.relpath(p, L.ROOT), "size": sz})
        for p in glob.glob(fd + "/*/sub/*/*.out"):
            if not os.path.isfile(p):
                continue
            sz = os.path.getsize(p)
            if not (150 <= sz <= 150000):
                continue
            seg = os.path.relpath(p, L.ROOT).split("/programs/")[-1].split("/")
            pools["sub"].append({"kind": "sub", "fam": fam, "prog": seg[0] + " " + seg[2],
                                 "path": os.path.relpath(p, L.ROOT), "size": sz})
    return fams, pools


def decode_ok(c):
    """Decode/render one candidate; return record or None. Bucket by the decoded text length."""
    t0 = time.time()
    try:
        raw = L.read_text(L.ROOT + c["path"])
    except Exception:
        return None
    if c["kind"] == "man":
        if raw.startswith(".so ") or len(raw) < 80:
            return None
        text = L.render_roff(raw)
        if not text:
            return None
        src = "rendered"
    else:
        text = raw
        src = "raw"
        if c["kind"] in ("help", "sub") and MANPAGE_HEAD.match(text[:400]):
            return None           # a man page captured as help text — not help
        if c["kind"] == "help" and not (HELPY.search(text[:4000])):
            return None
        if c["kind"] == "sub" and not re.search(r"usage|options|flags", text[:4000], re.I):
            return None
        if len(re.findall(r"=y$|=m$", text[:4000], re.M)) >= 8:
            return None
    rt = text.strip()
    n = len(rt)
    if n < 60 or len(CFG_RE.findall(rt[:4000])) >= 3 or is_not_doc(rt):
        return None
    if L.n_words(rt) < 8:
        return None
    rec = dict(c)
    rec.update({"text_chars": n, "text_source": src, "bucket": bucket_of(c["kind"], n),
                "sha": hashlib.sha256(rt.encode("utf-8", "replace")).hexdigest()[:16],
                "n_options": len(L.option_names(rt)), "n_words": L.n_words(rt), "text_full": text})
    if c["kind"] == "man":
        secs = L.split_sections(text)
        rec["sections"] = [s for s, _, _ in secs]
        rec["has_description"] = any(s == "DESCRIPTION" for s in rec["sections"])
        rec["has_name"] = any(s == "NAME" for s in rec["sections"])
        nm = ""
        for s, a, b in secs:
            if s == "NAME":
                nm = L.norm_ws(text[a:b].split("\n\n")[0])
                break
        rec["name_line"] = nm[:300]
    return rec


def pick_kind(kind, quotas, rng, used_texts, used_prog, me):
    by = {}
    for c in me[kind]:
        by.setdefault(c["bucket"], {}).setdefault(c["fam"], []).append(c)
    for b in by:
        for f in by[b]:
            rng.shuffle(by[b][f])
    chosen = []
    for b, q in quotas.items():
        fams = sorted(by.get(b, {}))
        need = q
        while need > 0:
            progressed = False
            for fam in fams:
                if need <= 0:
                    break
                lst = by.get(b, {}).get(fam, [])
                while lst:
                    c = lst.pop()
                    if (c["fam"], c["prog"]) in used_prog:
                        continue
                    if c["sha"] in used_texts:
                        continue
                    chosen.append(c)
                    used_texts.add(c["sha"])
                    used_prog.add((c["fam"], c["prog"]))
                    need -= 1
                    progressed = True
                    break
            if not progressed:
                break
        if need > 0:
            print(f"  !! {kind}/{b}: short by {need}", flush=True)
    return chosen


def write_sample(recs, path):
    docs = []
    for i, r in enumerate(recs):
        t = r["text_full"]
        rec = {"id": f"{r['kind']}-{i:02d}", "kind": r["kind"], "family": r["fam"], "program": r["prog"],
               "path": r["path"], "file_bytes": r["size"], "text_chars": r["text_chars"],
               "text_source": r["text_source"], "sha256_16": r["sha"], "bucket": r["bucket"],
               "n_options": r["n_options"], "n_words": r["n_words"],
               "window_chars": min(len(t), L.WINDOW), "window_truncated": len(t) > L.WINDOW,
               "text_pinned_chars": min(len(t), PIN_CAP), "text": t[:PIN_CAP]}
        for k in ("sections", "has_description", "has_name", "name_line"):
            if k in r:
                rec[k] = r[k]
        docs.append(rec)
    meta = {"_note": "Description prototype sample (2-R30, hook D-description). 20 man / 20 help / 10 sub, "
                     "9 families, seed 20261224. Text = decoded text the model and the extractor see "
                     "(man: mandoc -T utf8 -O width=80; help/sub: stored capture text); roff overstrike "
                     "collapsed. Buckets: thin man<800 chars / help,sub<600; long >12,000 chars. "
                     "text is pinned up to 30,000 chars (text_pinned_chars; full length in text_chars). "
                     "man pool = man1/man1p/man8/man8p only.",
            "seed": SEED, "thin_chars": THIN, "long_chars": LONG, "pin_cap": PIN_CAP, "quotas": QUOTAS,
            "n_docs": len(docs),
            "counts": {"kind": {}, "bucket": {}, "family": {}}}
    for d in docs:
        for k, v in (("kind", d["kind"]), ("bucket", d["bucket"]), ("family", d["family"])):
            meta["counts"][k][v] = meta["counts"][k].get(v, 0) + 1
    with open(path, "w", encoding="utf-8") as f:
        json.dump({"meta": meta, "docs": docs}, f, ensure_ascii=False, indent=1)
    return meta


if __name__ == "__main__":
    t0 = time.time()
    fams, pools = enumerate_paths()
    print("paths:", {k: len(v) for k, v in pools.items()}, f"({time.time()-t0:.0f}s)", flush=True)
    dec = {"man": [], "help": [], "sub": []}
    for kind in ("man", "help", "sub"):
        for c in pools[kind]:
            r = decode_ok(c)
            if r:
                dec[kind].append(r)
        from collections import Counter
        print(kind, len(dec[kind]), Counter(r["bucket"] for r in dec[kind]),
              Counter(r["fam"] for r in dec[kind]).most_common(3), f"({time.time()-t0:.0f}s)", flush=True)
    rng = random.Random(SEED)
    used_texts, used_prog = set(), set()
    allrecs = []
    for kind in ("man", "help", "sub"):
        recs = pick_kind(kind, QUOTAS[kind], rng, used_texts, used_prog, dec)
        print(kind, len(recs), {b: sum(1 for r in recs if r["bucket"] == b) for b in ("thin", "normal", "long")}, flush=True)
        allrecs += recs
    meta = write_sample(allrecs, L.SURF + "DESC-sample.json")
    print(json.dumps(meta["counts"], indent=1))
    print("min/max text:", min(d["text_chars"] for d in allrecs), max(d["text_chars"] for d in allrecs))
    print("total", round(time.time() - t0, 1), "s")
