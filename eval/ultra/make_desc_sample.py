#!/usr/bin/env python3
"""2-R42: build the eligible-only residue sample for the ultra-tier description arm.

Reads the 2-R40 residue sample (data/cards/_model_sample/sample.json, 225 cards, 25/family,
seed 20261225) and writes the 53 cards with available_words >= 400 (the 2-R30 §8.2
eligibility rule) to a separate out dir, so cards/model_residue.py --mode synth --out DIR
runs the same D2-synth prompt/grammar/scoring on exactly the eligible set.

usage: make_desc_sample.py [--src data/cards/_model_sample] [--out data/cards/_model_sample_qwen4]
"""
import argparse, json, os

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", default=os.path.join(REPO, "data/cards/_model_sample"))
    ap.add_argument("--out", default=os.path.join(REPO, "data/cards/_model_sample_qwen4"))
    ap.add_argument("--min-words", type=int, default=400)
    args = ap.parse_args()
    s = json.load(open(os.path.join(args.src, "sample.json")))
    items = [it for it in s["items"] if it.get("available_words", 0) >= args.min_words]
    os.makedirs(args.out, exist_ok=True)
    out = {"seed": s.get("seed"), "n_per_family": s.get("n_per_family"), "window": s.get("window"),
           "source": args.src, "filter": f"available_words >= {args.min_words}",
           "n_source": len(s["items"]), "n": len(items), "items": items}
    json.dump(out, open(os.path.join(args.out, "sample.json"), "w"), ensure_ascii=False)
    fam = {}
    for it in items:
        fam[it["family"]] = fam.get(it["family"], 0) + 1
    print(f"wrote {len(items)} of {len(s['items'])} eligible items to {args.out}/sample.json")
    print("by family:", json.dumps(fam, sort_keys=True))


if __name__ == "__main__":
    main()
