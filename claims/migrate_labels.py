#!/usr/bin/env python3
"""claims/migrate_labels.py — labels/short-label-map.json (T5) into has_label claims (2-R63).

The map (labels/build_label_map.py, short-label-map-v1) gives, per program and short letter, a
curated short label with its evidence (completion-spec > man-help-pairing > same-program-consensus
> description-derived) and the hosts it was read from.

  subject option:<family>:<program>:<label>    has_label   value = the map entry + {form, letter}
      one claim per family where the option with that label and form exists in the card stores
      (the witness: a has_option claim, indexed by the aux option index written by migrate_cards)
  no card option with that label/form in any family
      subject program:<family0>:<program>    has_label   the entry, status `proposed`
      (recorded as an unmatched candidate, never silently attached)
T5 curated, method mapped, licence project (MIT OR Apache-2.0), anchor labels/short-label-map.json.

Usage: python3 claims/migrate_labels.py   (run after migrate_cards)
"""
from __future__ import annotations

import collections
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import claimlib as L  # noqa: E402

REPO = L.REPO
RELEASE = "2026-12-26"
LM = os.path.join(REPO, "labels", "short-label-map.json")


def load_option_index() -> dict:
    """(family, program) -> set of (label, form) from the aux index written by migrate_cards."""
    idx = collections.defaultdict(set)
    aux_root = os.path.join(L.LEDGER_ROOT, "_aux")
    for fn in sorted(os.listdir(aux_root)):
        if not fn.startswith("cards-options-") or not fn.endswith(".jsonl"):
            continue
        for line in open(os.path.join(aux_root, fn), encoding="utf-8"):
            if not line.strip():
                continue
            d = json.loads(line)
            for f in d.get("forms") or []:
                idx[(d["family"], d["program"])].add((d.get("label"), f))
    return idx


def run() -> dict:
    raw = open(LM, "rb").read()
    sha = hashlib.sha256(raw).hexdigest()
    rel = os.path.relpath(LM, REPO)
    d = json.loads(raw)
    meta = d["meta"]
    idx = load_option_index()
    programs_by_name = collections.defaultdict(set)
    for (fam, prog) in idx:
        programs_by_name[prog].add(fam)
    w = L.Writer("labels", RELEASE, tier="T5", licence=L.LIC["curated"],
                 inputs={"stores": [rel], "protocol": "28 §8 labels map"})
    counts = collections.Counter()
    unmatched = []
    entries = 0
    for prog_key in sorted(k for k in d if k != "meta"):
        for letter, e in sorted(d[prog_key].items()):
            entries += 1
            progs = e.get("programs") if prog_key == "*" else [prog_key]
            if not progs:
                progs = [prog_key]
            label = e.get("label")
            form = "-" + letter
            matched_fams = []
            for p in progs:
                for fam in sorted(programs_by_name.get(p, ())):
                    if (label, form) in idx[(fam, p)]:
                        matched_fams.append((fam, p))
            if matched_fams:
                for fam, p in matched_fams:
                    subj = f"option:{fam}:{p}:{label}"
                    val = dict(e, form=form, letter=letter)
                    w.add(subj, "has_label", val, "record",
                          L.anchor(rel, sha, pointer="%s.%s" % (prog_key, letter)), "mapped",
                          e.get("confidence", "low"), {"family": fam, "program": p, "letter": letter,
                                                       "label": label, "form": form,
                                                       "evidence": e.get("evidence"),
                                                       "derived_from": "short-label-map"},
                          "active")
                    counts["has_label"] += 1
                counts["entries_matched"] += 1
            else:
                counts["entries_unmatched"] += 1
                unmatched.append({"program": prog_key, "letter": letter, "label": label})
                fams = sorted(programs_by_name.get(progs[0], ()))
                if fams:
                    subj = f"program:{fams[0]}:{progs[0]}"
                    val = dict(e, form=form, letter=letter)
                    w.add(subj, "has_label", val, "record",
                          L.anchor(rel, sha, pointer="%s.%s" % (prog_key, letter)), "mapped",
                          e.get("confidence", "low"), {"family": fams[0], "program": progs[0],
                                                       "letter": letter, "label": label, "form": form,
                                                       "unmatched": True}, "proposed")
                    counts["has_label_proposed"] += 1
                else:
                    counts["entries_no_subject"] += 1
    w.inputs.update({"label_map": rel, "entries": entries, "counts": dict(counts),
                     "meta_counts": meta.get("counts"), "unmatched": unmatched[:50],
                     "unmatched_n": len(unmatched)})
    info = w.finalize()
    info.update({"entries": entries, "by_predicate": dict(counts), "unmatched_n": len(unmatched),
                 "unmatched": unmatched[:20]})
    return info


if __name__ == "__main__":
    print(json.dumps(run(), indent=1))
