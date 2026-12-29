#!/usr/bin/env python3
"""ADAPT-E dataset builder — options-field LoRA training/validation pairs + the two 150-doc eval sets.

Deterministic (seed 20261231). Reuses the 2-R26 pool rules (build150.py) and decoder (e150_common.py).

Split:
  train families (7): ubuntu, debian, fedora, opensuse, arch, gentoo, nixos-system
  holdout families (2): macos, alpine          -> EVAL-HOLD (150 docs: 50 man / 50 help / 50 sub)
  train set: 1,500 pairs (7 families, 1/3 per kind)   valid: 210 pairs (30 per family)
  EVAL-IN: 150 docs from the 7 train families, hash-disjoint from train/valid
  all sets are content-hash-disjoint and disjoint from the R26 EVAL-set-150 snapshot

Label (silver, grounded): the deterministic option set of the doc = OPT_RE candidates whose token is in the
window the model sees, ordered by first appearance, capped at 100 (the R26 schema ceiling).
Target JSON: {"options":[{"name":"--foo"},...]}

Writes into --outdir: train.jsonl, valid.jsonl, eval-in.jsonl, eval-hold.jsonl, manifest.json
"""
import argparse, glob, hashlib, json, os, random, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import e150_common as C

SEED = 20261231
TRAIN_FAMS = ["ubuntu-26.04-arm64-2026-12-23", "debian-13-arm64-2026-12-23", "fedora-45-arm64-2026-12-23",
              "opensuse-tumbleweed-arm64-2026-12-23", "arch-arm64-2026-12-23", "gentoo-arm64-2026-12-23",
              "nixos-system-26.11-arm64-2026-12-23"]
HOLD_FAMS = ["macos-27.3-arm64-2026-12-23", "alpine-3.24-arm64-2026-12-23"]
KINDS = ("man", "help", "sub")
N_TRAIN, N_VALID = 1500, 210
MAX_ITEMS = 100
CFG_RE = re.compile(r"^CONFIG_[A-Z0-9_]+[= ]", re.M)
HELPY = re.compile(r"usage|options|flags|commands", re.I)
NOT_DOC = [re.compile(r"^total \d"), re.compile(r"IO Block:"), re.compile(r";; ->>HEADER<<"),
           re.compile(r"sessionID=\d"), re.compile(r"^\s*-rw[-r]")]

INSTR = ("You extract the command-line options documented in a program's manual page or help text.\n"
         "Reply with one JSON object only: {\"options\":[{\"name\":\"<option>\"}]}.\n"
         "List every option printed in the text, exactly as printed with its leading dashes, in the order "
         "it appears. At most 100 options. Do not add any option that does not appear in the text.")


def is_not_doc(t):
    head = t[:600]
    return any(r.search(head) for r in NOT_DOC)


_POOLS = {}


def fam_pools(fam):
    if fam in _POOLS:
        return _POOLS[fam]
    fd = C.ROOT + "data/programs/" + fam + "/programs"
    pools = {"man": [], "help": [], "sub": []}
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
            continue
        seg = p.split("/programs/")[-1].split("/")
        pools["sub"].append((fam, seg[0] + " " + seg[2], p))
    _POOLS[fam] = pools
    return pools


def decode(kind, p):
    t = C.read_text(p)
    if kind == "man" and p.split("/man/")[-1].split("/")[0].startswith("man"):
        r = C.render_roff(t)
        if r:
            return r, "rendered"
    return t, "raw"


def all_cands(win):
    return sorted(set(m.group(1) for m in C.OPT_RE.finditer(win)))


def target_of(win):
    """Silver label: OPT_RE candidates present in the window, ordered by first appearance, cap 100."""
    seen, out = set(), []
    for m in C.OPT_RE.finditer(win):
        name = m.group(1)
        if name in seen or name not in win:
            continue
        seen.add(name)
        out.append(name)
        if len(out) >= MAX_ITEMS:
            break
    return out


def take(rng, fams, kind, per_fam_n, exclude, quiet=False):
    """Draw up to per_fam_n docs of one kind from every family; deterministic given rng + exclude."""
    out = []
    for fam in fams:
        cands = fam_pools(fam)[kind][:]
        rng.shuffle(cands)
        got = 0
        for f, prog, p in cands:
            if got >= per_fam_n:
                break
            try:
                full, src = decode(kind, p)
            except Exception:
                continue
            if len(full.strip()) < 200 or len(CFG_RE.findall(full[:4000])) >= 3 or is_not_doc(full):
                continue
            h = hashlib.sha256(full.encode("utf-8", "replace")).hexdigest()[:16]
            if h in exclude:
                continue
            exclude.add(h)
            got += 1
            out.append({"kind": kind, "family": fam, "program": prog, "path": os.path.relpath(p, C.ROOT),
                        "sha256_16": h, "text_chars": len(full), "text_source": src, "text": full,
                        "window_chars": min(len(full), C.WINDOW),
                        "window_truncated": len(full) > C.WINDOW,
                        "n_candidates_window": len(all_cands(full[:C.WINDOW])),
                        "n_candidates_full": len(all_cands(full))})
        if got < per_fam_n and not quiet:
            print(f"  WARN {fam}/{kind}: wanted {per_fam_n}, got {got}", flush=True)
    return out


def take_balanced(rng, fams, quotas, exclude, label=""):
    """Per family: draw `quotas[kind]` per kind, then backfill any shortfall from the kinds with
    spare unique content (sub help collapses to a handful of unique texts on some families)."""
    out = []
    for fam in fams:
        got = []
        for kind in KINDS:
            got += take(rng, [fam], kind, quotas[kind], exclude, quiet=True)
        short = sum(quotas.values()) - len(got)
        for kind in ("help", "man", "sub"):
            if short <= 0:
                break
            extra = take(rng, [fam], kind, short, exclude, quiet=True)
            got += extra
            short -= len(extra)
        if short > 0:
            print(f"  WARN {label} {fam}: {short} short", flush=True)
        out += got
    return out


def chat_row(rec):
    win = rec["text"][:C.WINDOW]
    names = target_of(win)
    gold = {"options": [{"name": n} for n in names]}
    user = f"Program: {rec['program']}\n\n{win}"
    return {"messages": [{"role": "system", "content": INSTR}, {"role": "user", "content": user},
                         {"role": "assistant", "content": json.dumps(gold, separators=(",", ":"))}],
            "meta": {k: rec[k] for k in ("kind", "family", "program", "sha256_16", "text_chars")} |
                    {"n_gold": len(names), "sha256_16": rec["sha256_16"]}}


def eval_row(rec, i, prefix):
    return {"id": f"{prefix}-{rec['kind']}-{i:02d}", "kind": rec["kind"], "family": rec["family"],
            "program": rec["program"], "path": rec["path"], "sha256_16": rec["sha256_16"],
            "text_chars": rec["text_chars"], "text_source": rec["text_source"],
            "window_chars": rec["window_chars"], "window_truncated": rec["window_truncated"],
            "n_options_regex_full": rec["n_candidates_full"], "n_options_regex_window": rec["n_candidates_window"],
            "gold_options_window": target_of(rec["text"][:C.WINDOW]), "text": rec["text"]}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--outdir", default=HERE)
    a = ap.parse_args()
    rng = random.Random(SEED)

    excl = set()
    snap = os.path.join(os.path.dirname(HERE), "EVAL150-texts-snapshot.jsonl")
    for l in open(snap):
        excl.add(json.loads(l)["sha256_16"])
    r26 = set(excl)
    print("R26 eval hashes excluded:", len(r26), flush=True)

    # EVAL-HOLD: 50 man / 50 help / 50 sub wanted, 75 docs per holdout family, backfilled where
    # a family has no unique sub help (alpine: 0 unique sub docs)
    hold = take_balanced(rng, HOLD_FAMS, {"man": 25, "help": 25, "sub": 25}, excl, "EVAL-HOLD")
    for kind in KINDS:
        for i, r in enumerate([r for r in hold if r["kind"] == kind]):
            r["i"] = i
    print("EVAL-HOLD", len(hold), flush=True)

    # EVAL-IN: 50 per kind wanted over the 7 train families, 150 total
    evin = take_balanced(rng, TRAIN_FAMS, {"man": 8, "help": 7, "sub": 7}, excl, "EVAL-IN")[:150]
    for kind in KINDS:
        for i, r in enumerate([r for r in evin if r["kind"] == kind]):
            r["i"] = i
    print("EVAL-IN", len(evin), flush=True)

    # train + valid: 7 families, 214 per family (72/71/71 wanted), 30 per family to valid
    pool = take_balanced(rng, TRAIN_FAMS, {"man": 72, "help": 71, "sub": 71}, excl, "TRAIN")
    print("train+valid pool", len(pool), flush=True)
    byfam = {}
    for r in pool:
        byfam.setdefault(r["family"], []).append(r)
    train, valid = [], []
    for f, rows in byfam.items():
        rng.shuffle(rows)
        # 30 per family to valid: prefer 10 per kind
        vbyk = {k: 0 for k in KINDS}
        v = []
        for r in rows:
            if len(v) < N_VALID // len(TRAIN_FAMS) and vbyk[r["kind"]] < 10:
                v.append(r)
                vbyk[r["kind"]] += 1
        valid += v
        train += [r for r in rows if r not in v]
    print("train", len(train), "valid", len(valid), flush=True)

    with open(os.path.join(a.outdir, "train.jsonl"), "w", encoding="utf-8") as f:
        for r in train:
            f.write(json.dumps(chat_row(r), ensure_ascii=False) + "\n")
    with open(os.path.join(a.outdir, "valid.jsonl"), "w", encoding="utf-8") as f:
        for r in valid:
            f.write(json.dumps(chat_row(r), ensure_ascii=False) + "\n")
    with open(os.path.join(a.outdir, "eval-in.jsonl"), "w", encoding="utf-8") as f:
        for r in evin:
            f.write(json.dumps(eval_row(r, r["i"], "in"), ensure_ascii=False) + "\n")
    with open(os.path.join(a.outdir, "eval-hold.jsonl"), "w", encoding="utf-8") as f:
        for r in hold:
            f.write(json.dumps(eval_row(r, r["i"], "hold"), ensure_ascii=False) + "\n")

    from collections import Counter

    def stat(rows):
        return {"n": len(rows),
                "by_kind": dict(Counter(r["kind"] for r in rows)),
                "by_family": dict(Counter(r["family"] for r in rows)),
                "median_text_chars": sorted(r["text_chars"] for r in rows)[len(rows) // 2],
                "n_window_truncated": sum(1 for r in rows if r["window_chars"] == C.WINDOW and r["text_chars"] > C.WINDOW),
                "n_zero_cand_window": sum(1 for r in rows if r["n_candidates_window"] == 0),
                "median_cand_window": sorted(r["n_candidates_window"] for r in rows)[len(rows) // 2],
                "sum_cand_window": sum(r["n_candidates_window"] for r in rows)}
    golds = [len(target_of(r["text"][:C.WINDOW])) for r in train]
    man = {
        "seed": SEED, "window_chars": C.WINDOW, "max_items": MAX_ITEMS, "instruction": INSTR,
        "train_families": TRAIN_FAMS, "holdout_families": HOLD_FAMS,
        "r26_eval_hashes_excluded": len(r26),
        "train": stat(train), "valid": stat(valid), "eval_in": stat(evin), "eval_hold": stat(hold),
        "all_hashes_disjoint": len({r["sha256_16"] for r in train + valid + evin + hold}) == len(train + valid + evin + hold),
        "overlap_with_r26_eval": len({r["sha256_16"] for r in train + valid + evin + hold} & r26),
        "train_gold_median": sorted(golds)[len(golds) // 2],
        "train_gold_zero": sum(1 for g in golds if g == 0),
        "train_gold_capped_100": sum(1 for g in golds if g >= MAX_ITEMS),
        "caveat": "gold = deterministic OPT_RE option tokens present in the window; a proxy for the true option "
                  "set (regex recall/precision limits, e.g. prose '-x' or documented-but-unused options), not perfection",
    }
    json.dump(man, open(os.path.join(a.outdir, "manifest.json"), "w"), indent=1)
    print(json.dumps(man, indent=1))


if __name__ == "__main__":
    main()
