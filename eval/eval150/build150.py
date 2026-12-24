#!/usr/bin/env python3
"""Build the 150-doc stratified eval set (50 man / 50 help / 50 sub, 9 families, seed 20261224).

usage: build150.py   -> writes docs/2-research/data/program-surface/EVAL-set-150.jsonl
Decoding: decompress .gz/.bz2/.xz, mandoc-render man pages, roff overstrike stripped.
Non-docs (kernel-config dumps in the sub pool) are dropped before sampling.
"""
import glob, hashlib, json, os, random, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import e150_common as C

SEED = 20261224
N_PER_KIND = 50
CFG_RE = re.compile(r"^CONFIG_[A-Z0-9_]+[= ]", re.M)
HELPY = re.compile(r"usage|options|flags|commands", re.I)
# probe artefacts that are not documentation: dir listings, stat output, DNS replies, state dumps
NOT_DOC = [re.compile(r"^total \d"), re.compile(r"IO Block:"), re.compile(r";; ->>HEADER<<"),
           re.compile(r"sessionID=\d"), re.compile(r"^\s*-rw[-r]")]


def is_not_doc(t):
    head = t[:600]
    return any(r.search(head) for r in NOT_DOC)


def pool():
    fams = sorted(d for d in os.listdir(C.ROOT + "data/programs")
                  if os.path.isdir(C.ROOT + "data/programs/" + d) and not d.startswith("_"))
    pools = {"man": [], "help": [], "sub": []}
    for fam in fams:
        fd = C.ROOT + "data/programs/" + fam + "/programs"
        for p in glob.glob(fd + "/*/man/**/*", recursive=True):
            if os.path.isfile(p) and 1000 <= os.path.getsize(p) <= 150000:
                pools["man"].append((fam, p.split("/programs/")[-1].split("/")[1], p))
        for p in glob.glob(fd + "/*/help/*.out") + glob.glob(fd + "/*/help/*.err"):
            if not os.path.isfile(p) or not 300 <= os.path.getsize(p) <= 100000:
                continue
            t = C.read_text(p)[:4000]
            if not HELPY.search(t) or len(CFG_RE.findall(t)) >= 3:
                continue
            pools["help"].append((fam, p.split("/programs/")[-1].split("/")[0], p))
        for p in glob.glob(fd + "/*/sub/*/*.out"):
            if not os.path.isfile(p) or not 300 <= os.path.getsize(p) <= 100000:
                continue
            t = C.read_text(p)[:4000]
            if not re.search(r"usage|options|flags", t, re.I):
                continue
            if len(CFG_RE.findall(t)) >= 3 or len(re.findall(r"=y$|=m$", t, re.M)) >= 8:
                continue      # busybox bbconfig and other config dumps are not help text
            seg = p.split("/programs/")[-1].split("/")
            pools["sub"].append((fam, seg[0] + " " + seg[2], p))
    return fams, pools


def main():
    rng = random.Random(SEED)
    fams, pools = pool()
    recs, dropped = [], 0
    for kind in ("man", "help", "sub"):
        seen, byfam = set(), {}
        for fam, prog, p in pools[kind]:
            try:
                full, src = C.doc_text({"kind": kind, "path": os.path.relpath(p, C.ROOT)})
            except Exception:
                continue
            if len(full.strip()) < 200 or len(CFG_RE.findall(full[:4000])) >= 3 or is_not_doc(full):
                dropped += 1
                continue
            h = hashlib.sha256(full.encode("utf-8", "replace")).hexdigest()[:16]
            if h in seen:
                continue
            seen.add(h)
            byfam.setdefault(fam, []).append((fam, prog, p, h, full, src))
        for fam in byfam:
            rng.shuffle(byfam[fam])
        chosen, fi = [], 0
        famlist = sorted(byfam, key=lambda f: -len(byfam[f]))
        while len(chosen) < N_PER_KIND and any(byfam[f] for f in famlist):
            f = famlist[fi % len(famlist)]
            fi += 1
            if byfam[f]:
                chosen.append(byfam[f].pop())
        for i, (fam, prog, p, h, full, src) in enumerate(chosen):
            o = C.candidates(full)
            recs.append({
                "id": f"{kind}-{i:02d}", "kind": kind, "family": fam, "program": prog,
                "path": os.path.relpath(p, C.ROOT), "bytes": os.path.getsize(p),
                "sha256_16": h, "tokens_est": max(1, len(full) // 4),
                "n_options_regex": len(o), "options_regex_sample": o[:15],
                "text_chars": len(full), "text_source": src,
                "window_chars": min(len(full), C.WINDOW),
                "window_truncated": len(full) > C.WINDOW,
            })
    out = C.SURF + "EVAL-set-150.jsonl"
    with open(out, "w", encoding="utf-8") as f:
        for r in recs:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    from collections import Counter
    print("wrote", out, len(recs), "docs; dropped non-doc/dupe:", dropped)
    print(Counter(r["kind"] for r in recs))
    print(Counter(r["family"] for r in recs))
    print(Counter((r["kind"], r["family"]) for r in recs))
    print("window_truncated:", sum(r["window_truncated"] for r in recs),
          "rendered:", sum(r["text_source"] == "rendered" for r in recs),
          "max text_chars:", max(r["text_chars"] for r in recs),
          "median tokens_est:", sorted(r["tokens_est"] for r in recs)[75])


if __name__ == "__main__":
    main()
