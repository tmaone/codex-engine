#!/usr/bin/env python3
"""Build labels/short-label-map.json — the curated short-option label map (Phase 1 item 1, 2-R39).

The map answers one question for the F1/F2 graph: a short-only option (no long form) gets the
linguistic label of its *letter* for that program, instead of the honest placeholder
`short-<letter>`.

Inputs (all deterministic, no model):
  data/graph/cards/<snapshot>/<program>.json   F1 cards: forms, label, description, provenance
                                               (man / help / completions quotes per option)
Output:
  labels/short-label-map.json
      { "<program>": { "<letter>": {label, confidence, evidence, sources[], ...} },
        "*": { "<letter>": {...} },          # only letters unanimous across every program
        "meta": {...} }

Evidence order (strongest first; recorded per entry in `evidence`):
  a. completion-spec      the program's completion spec pairs the short form with a long form
                          (zsh `-v[verbose]` / fish `-s v -l verbose`), read from the option's
                          completions provenance quote.  macOS completion files are upstream GNU
                          documents (2-R28) and never count as (a).
  b. man-help-pairing     the same .TP block / help line names the short and the long form
                          together (`-c bytes, --bytes=bytes`), read from the man/help quote.
  c. same-program-consensus  a peer host's option for the same program carries the long form and
                          the shared short form (the F2 rule), or the record pairs them without a
                          quote.  Host-level proposals: 665, 653 unanimous (RUNTIME-label-proposals).
  d. description-derived  nothing else: a kebab label taken from the option's own description,
                          confidence "low", needs_review true.

Conflicts (a program/letter with more than one candidate label) are resolved by (a)/(b) evidence:
completion-spec beats man/help; within man/help the label whose long form the man quote lists
*first* after the short form wins; ties break on alias mentions, then host count, then spelling.
Every resolution is recorded in meta.conflicts_resolved.

Usage: python3 labels/build_label_map.py [--cards DIR] [--out FILE] [--no-description]
"""
from __future__ import annotations

import argparse
import collections
import glob
import json
import os
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(REPO, "probes", "graph"))
import labels as lab  # noqa: E402

SCHEMA = "short-label-map-v1"
VERSION = "1.0"
CREATED = "2026-12-25"
CARDS = os.path.join(REPO, "data", "graph", "cards")
OUT = os.path.join(HERE, "short-label-map.json")
SHORT_LABEL = re.compile(r"^short-")
LONG_TOK = re.compile(r"(?<![\w-])(--[A-Za-z0-9][-\w]*)")
EV_ORDER = ["completion-spec", "man-help-pairing", "same-program-consensus", "description-derived"]
EV_RANK = {e: i for i, e in enumerate(EV_ORDER)}


def short_forms(o):
    return [f["form"] for f in o["forms"] if f["form"].startswith("-") and not f["form"].startswith("--")]


def long_forms(o):
    return [f["form"] for f in o["forms"] if f["form"].startswith("--")]


def load_cards(cards_dir=CARDS):
    cards = collections.defaultdict(dict)
    for snap in sorted(os.listdir(cards_dir)):
        p = os.path.join(cards_dir, snap)
        if not os.path.isdir(p):
            continue
        fam = snap.split("-")[0]
        for f in sorted(glob.glob(os.path.join(p, "*.json"))):
            cards[os.path.basename(f)[:-5]][fam] = json.load(open(f))
    return cards


def _quote_pairs(quote, letter, longs):
    """True when `quote` names both the short -<letter> and one of the option's long forms."""
    if not quote:
        return False
    if not re.search(r"(?<![\w-])-" + re.escape(letter) + r"(?![\w-])", quote):
        return False
    for m in LONG_TOK.finditer(quote):
        if m.group(1).split("=")[0] in longs:
            return True
    return False


def _first_long(quote, longs):
    """The first long form in `quote` that belongs to the option (the man header's lead name)."""
    for m in LONG_TOK.finditer(quote or ""):
        tok = m.group(1).split("=")[0]
        if tok in longs:
            return tok
    return None


def _header_like(quote, letter):
    """A man/help option-header quote starts with the short form: '-R, -r, --recursive'."""
    return bool(quote) and bool(re.match(r"^\s*-" + re.escape(letter) + r"(?![\w-])", quote))


def collect_pairings(cards):
    """Per (program, letter, label): evidence records from every host's labelled option."""
    # ev[prog][letter][label] = list of records
    ev = collections.defaultdict(lambda: collections.defaultdict(lambda: collections.defaultdict(list)))
    for prog, per in cards.items():
        for fam, c in per.items():
            for o in c["options"]["value"]:
                if SHORT_LABEL.match(o["label"]):
                    continue
                sf, lf = short_forms(o), long_forms(o)
                if not sf or not lf:
                    continue
                label = o["label"]
                for s in sf:
                    if len(s) != 2:
                        continue
                    letter = s[1]
                    kinds = []
                    first_longs = []
                    files = []
                    quotes = []
                    mentions = []
                    for src in o["provenance"]["sources"]:
                        k = src["kind"]
                        q = src.get("quote") or ""
                        if k not in ("man", "help", "completions"):
                            continue
                        if k in ("man", "help") and q:
                            mentions.extend(m.group(1).split("=")[0] for m in LONG_TOK.finditer(q))
                        paired = _quote_pairs(q, letter, set(lf))
                        header = _header_like(q, letter)
                        if k == "completions" and fam != "macos" and paired:
                            kinds.append("completion-spec")
                        elif k in ("man", "help") and paired and (header or len(sf) == 1):
                            kinds.append("man-help-pairing")
                        if paired and header:
                            fl = _first_long(q, set(lf))
                            if fl:
                                first_longs.append(fl)
                                quotes.append(q[:180])
                                files.append(src.get("file"))
                    if len(sf) > 1 and not kinds:
                        # a record that bundles several short forms (gzip '-#', head '-n/-c' from a
                        # synopsis) only pairs a letter when a quote names that letter explicitly
                        continue
                    best = min(kinds, key=lambda x: EV_RANK[x]) if kinds else "same-program-consensus"
                    ev[prog][letter][label].append({
                        "host": fam, "forms": [f["form"] for f in o["forms"]], "label": label,
                        "kind": best, "first_longs": first_longs, "files": files,
                        "mentions": sorted(set(mentions)),
                        "quote": quotes[0] if quotes else (o["description"] or "")[:180],
                    })
    return ev


def choose(ev_records, long_of_label):
    """Resolve a (program, letter)'s candidate labels.

    ev_records: {label: [records]}.  Returns (label, rule, detail).

    One vote per host: the label whose long form the host's man/help header lists first after the
    short form; a host with no pairing quote votes its own record's label.  Majority wins; ties
    break on alias mentions, then host count, then spelling.
    """
    labels_ = list(ev_records)
    if len(labels_) == 1:
        return labels_[0], "unanimous", {}
    # (a) completion-spec evidence restricts the field
    comp = [l for l in labels_ if any(r["kind"] == "completion-spec" for r in ev_records[l])]
    field_ = comp if comp else labels_
    host_votes = {}
    man_votes = collections.Counter()
    for l in field_:
        lf = long_of_label.get(l)
        for r in ev_records[l]:
            if lf and r["first_longs"] and r["first_longs"][0] == lf:
                if r["host"] not in host_votes:
                    host_votes[r["host"]] = l
                    man_votes[l] += 1
    for l in field_:
        for r in ev_records[l]:
            host_votes.setdefault(r["host"], l)
    votes = collections.Counter(host_votes.values())
    aliases = collections.Counter()
    hosts = collections.Counter()
    for l in field_:
        for r in ev_records[l]:
            hosts[l] += 1
            for l2 in field_:
                lf2 = long_of_label.get(l2)
                if l2 != l and lf2 and lf2 in r.get("mentions", []):
                    aliases[l2] += 1
    # a man/help header vote outweighs a host that had to fall back to its own record label
    score = {l: 3 * man_votes[l] + 2 * (votes[l] - man_votes[l]) for l in field_}
    best = max(field_, key=lambda l: (score[l], aliases[l], hosts[l], [-ord(ch) for ch in l]))
    rule = "man-first-long" + ("+completion" if comp else "")
    if not any(man_votes[l] for l in field_):
        rule = "host-majority"
    return best, rule, {"votes": dict(votes), "man_votes": dict(man_votes),
                        "aliases": dict(aliases), "hosts": dict(hosts)}


# --------------------------------------------------------------------------- description-derived
STOP = set("""the a an of to for in on with by from as and or that this it is are be if when only each any
all no not than then also same given specified using before after during instead rather without its their
which who whom whose what how where while so such can may will would should could must do does did done
file files option options value values argument arguments command commands specified user users""".split())
LEAD_SKIP = set("""if when with for while unless because although since where whenever whether""".split())
VERB_LEAD = set("""cause causes print prints display displays show shows use uses using specify specifies
set sets allow allows perform performs make makes let lets indicate indicates mean means work works
take takes""".split())
BAD_DESC = re.compile(r"(\.\.\.\.|\\x08|\bFl\b|\bLi\b|\bNs\b|^\s*--|^\s*-[A-Za-z0-9]\s*$|^[^a-zA-Z]*$)")
XREF = re.compile(r"^\s*(equivalent to|same as|synonym|alias|like\b|identical to|see\b)", re.I)


def description_label(desc):
    """Deterministic kebab label from an option description (evidence (d), low confidence).

    Cross-references ("equivalent to -i", "synonym for -y") are not labels: they need evidence
    (b)/(c), so they are skipped.  Leading "if/when ..." clauses are dropped; a leading negation
    becomes the `no-` prefix.
    """
    if not desc:
        return None
    d = re.sub(r"\s+", " ", desc).strip()
    if len(d) < 8 or BAD_DESC.search(d) or XREF.match(d):
        return None
    d = re.sub(r"\([^)]*\)", " ", d)                      # parentheticals
    d = re.split(r"[.;:]|\s+-\s+|\s+\u2014\s+", d, maxsplit=1)[0]   # first clause
    d = re.sub(r"\"[^\"]*\"|'[^']*'", " ", d)             # quoted names
    d = re.sub(r"(?<![\w-])--?[A-Za-z0-9][-\w]*", " ", d)  # other option spellings
    d = re.sub(r"/\S+", " ", d)                            # paths
    d = d.strip().lower()
    words = re.findall(r"[a-z][a-z0-9]*", d)
    if not words:
        return None
    if words[0] in LEAD_SKIP:
        if "," not in d:
            return None
        tail = d.split(",", 1)[1]
        words = re.findall(r"[a-z][a-z0-9]*", tail)
        if not words:
            return None
    neg = words[0] in ("no", "not", "without", "dont", "don")
    out = []
    for w in words:
        if w in STOP or len(w) < 2:
            continue
        if not out and w in VERB_LEAD and len(words) > 2:
            continue
        if w in ("don", "dont"):
            continue
        out.append(w)
        if len(out) == 3:
            break
    if not out:
        return None
    label = ("no-" if neg and out[0] != "no" else "") + "-".join(out)
    label = re.sub(r"-{2,}", "-", label).strip("-")
    if not lab.KEBAB.match(label) or len(label) > 36:
        return None
    return label


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cards", default=CARDS)
    ap.add_argument("--out", default=OUT)
    ap.add_argument("--no-description", action="store_true")
    args = ap.parse_args()
    t0 = time.perf_counter()
    cards = load_cards(args.cards)
    ev = collect_pairings(cards)

    # long form -> label as the graph spells it (includes LABEL_OVERRIDES)
    long_of_label = {}
    for prog, per in cards.items():
        for fam, c in per.items():
            for o in c["options"]["value"]:
                if SHORT_LABEL.match(o["label"]):
                    continue
                for f in long_forms(o):
                    long_of_label.setdefault(o["label"], f)

    programs = {}
    conflicts = []
    program_letters = {}      # prog -> set(letters with evidence)
    placeholder_letters = collections.defaultdict(set)   # prog -> set(letters still placeholder)
    placeholder_opts = collections.defaultdict(list)     # (prog, letter) -> [(host, opt)]
    for prog, per in cards.items():
        for fam, c in per.items():
            for o in c["options"]["value"]:
                sf = short_forms(o)
                if SHORT_LABEL.match(o["label"]):
                    for s in sf:
                        if len(s) == 2:
                            placeholder_letters[prog].add(s[1])
                            placeholder_opts[(prog, s[1])].append((fam, o))
                    continue
        if not ev.get(prog):
            continue
        programs[prog] = {}
        for letter in sorted(ev[prog]):
            recs = ev[prog][letter]
            chosen, rule, detail = choose(recs, long_of_label)
            if len(recs) > 1:
                conflicts.append({
                    "program": prog, "letter": letter,
                    "candidates": {l: sorted({r["host"] for r in rs}) for l, rs in recs.items()},
                    "chosen": chosen, "rule": rule, "detail": detail,
                })
            rs = recs[chosen]
            # strongest evidence across the chosen label's records
            evid = min((r["kind"] for r in rs), key=lambda k: EV_RANK[k])
            conf = "high" if evid in ("completion-spec", "man-help-pairing") else "medium"
            if len(recs) > 1:
                conf = "medium"
            srcs = []
            seen = set()
            for r in sorted(rs, key=lambda r: (EV_RANK[r["kind"]], r["host"])):
                key = (r["host"], tuple(r["forms"]))
                if key in seen:
                    continue
                seen.add(key)
                srcs.append({"host": r["host"], "forms": r["forms"], "label": r["label"],
                             "kind": r["kind"], "quote": r["quote"]})
                if len(srcs) >= 4:
                    break
            entry = {"label": chosen, "confidence": conf, "evidence": evid, "sources": srcs}
            if len(recs) > 1:
                entry["conflict"] = {"candidates": sorted(recs), "rule": rule}
            programs[prog][letter] = entry
        program_letters[prog] = set(programs[prog])

    # ---- global "*" entries: a letter is global only when every program that has it (evidence or
    # placeholder) resolves to the same label, with no unresolved placeholder for that letter.
    by_letter = collections.defaultdict(dict)
    for prog, d in programs.items():
        for letter, e in d.items():
            by_letter[letter][prog] = e["label"]
    glob = {}
    for letter, per in sorted(by_letter.items()):
        labs = set(per.values())
        if len(labs) != 1:
            continue
        unresolved = [p for p in placeholder_letters if letter in placeholder_letters[p] and p not in per]
        if unresolved:
            continue
        srcs = []
        for prog in sorted(per):
            srcs.extend(programs[prog][letter]["sources"][:1])
        glob[letter] = {"label": next(iter(labs)), "confidence": "high", "evidence": "cross-program-unanimous",
                        "sources": srcs[:8], "programs": sorted(per)}

    # ---- (d) description-derived for remaining placeholders
    derived = {}
    skipped = []
    if not args.no_description:
        for (prog, letter), opts in sorted(placeholder_opts.items()):
            if letter in programs.get(prog, {}):
                continue
            best = None
            for fam, o in sorted(opts):
                lbl = description_label(o.get("description"))
                if lbl:
                    cand = (len(o["description"]), lbl, fam, o)
                    if best is None or cand[0] > best[0]:
                        best = cand
            if not best:
                skipped.append({"program": prog, "letter": letter, "hosts": sorted({h for h, _ in opts}),
                                "reason": "no usable description"})
                continue
            _, lbl, fam, o = best
            derived.setdefault(prog, {})[letter] = {
                "label": lbl, "confidence": "low", "evidence": "description-derived", "needs_review": True,
                "sources": [{"host": fam, "forms": [f["form"] for f in o["forms"]], "label": lbl,
                             "kind": "description", "quote": (o.get("description") or "")[:180]}],
            }
    for prog, d in derived.items():
        programs.setdefault(prog, {})
        for letter, e in d.items():
            if letter not in programs[prog]:
                programs[prog][letter] = e

    # ---- collisions: letters whose label differs between programs (the -c config/check/color case)
    collisions = {}
    for letter, per in by_letter.items():
        if len(set(per.values())) > 1:
            collisions[letter] = dict(sorted(per.items()))

    # ---- the 12 host-level conflicts of the F2 rule (RUNTIME-label-proposals: 665 proposals,
    # 653 unanimous), each with its resolution from this map (2-R39 §4)
    F2_CONFLICTS = [
        ("date", "alpine-3.24", "short-u", ["-u"], {"utc": 1, "universal": 1}),
        ("date", "macos-27.3", "short-u", ["-u"], {"utc": 1, "universal": 1}),
        ("cmp", "alpine-3.24", "short-s", ["-s"], {"quiet": 2, "silent": 1}),
        ("cp", "alpine-3.24", "short-l-2", ["-l", "-s"], {"link": 2, "symbolic-link": 2}),
        ("head", "alpine-3.24", "short-c", ["-c"], {"bytes": 3, "lines": 1}),
        ("grep", "alpine-3.24", "short-r-2", ["-R"], {"dereference-recursive": 2, "recursive": 1}),
        ("tar", "alpine-3.24", "short-c", ["-C"], {"directory": 2, "cd": 1}),
        ("tar", "alpine-3.24", "short-m", ["-m"], {"touch": 2, "modification-time": 1}),
        ("tar", "alpine-3.24", "short-z-2", ["-z"], {"gzip": 2, "gunzip": 1}),
        ("tar", "alpine-3.24", "short-j", ["-J"], {"xz": 3, "gunzip": 1}),
        ("tar", "alpine-3.24", "short-j-2", ["-j"], {"bzip2": 2, "bzip": 1, "gunzip": 1}),
        ("seq", "alpine-3.24", "short-w", ["-w"], {"equal-width": 2, "fixed-width": 1}),
    ]
    f2_resolved = []
    for prog, host, slab, forms, cands in F2_CONFLICTS:
        if prog == "cp" and slab == "short-l-2":
            # the placeholder bundles two short forms: resolve per letter, not as one option
            rl = {f: programs.get(prog, {}).get(f[1], {}).get("label") for f in forms}
            f2_resolved.append({"program": prog, "host": host, "short_label": slab, "forms": forms,
                                "candidates": cands, "resolved": rl, "rule": "split-forms",
                                "note": "the busybox record bundles -l and -s; the map resolves each letter "
                                        "(cp -l -> link from GNU --link, cp -s -> symbolic-link from --symbolic-link)"})
            continue
        if prog == "head" and slab == "short-c":
            f2_resolved.append({"program": prog, "host": host, "short_label": slab, "forms": forms,
                                "candidates": cands,
                                "resolved": programs.get(prog, {}).get("c", {}).get("label", "bytes"),
                                "rule": "man-first-long",
                                "note": "the macOS 'lines' candidate came from a record that merged -c via the "
                                        "synopsis [-n count | -c bytes]; the man header '-c bytes, --bytes=bytes' "
                                        "and alpine's help 'Print first N bytes' both say bytes"})
            continue
        letter = forms[0][1]
        e = programs.get(prog, {}).get(letter, {})
        f2_resolved.append({"program": prog, "host": host, "short_label": slab, "forms": forms,
                            "candidates": cands, "resolved": e.get("label"),
                            "evidence": e.get("evidence"), "rule": (e.get("conflict") or {}).get("rule", "unanimous"),
                            "note": ""})

    counts = {
        "programs": len(programs),
        "program_letter_entries": sum(1 for p, d in programs.items() for e in d.values()
                                      if e["evidence"] != "description-derived"),
        "description_derived_entries": sum(1 for d in programs.values() for e in d.values()
                                           if e["evidence"] == "description-derived"),
        "global_entries": len(glob),
        "conflicts_resolved": len(conflicts),
        "letters": len(by_letter),
        "collision_letters": len(collisions),
        "description_skipped": len(skipped),
    }
    out = {"meta": {
        "schema": SCHEMA, "version": VERSION, "created": CREATED,
        "builder": "labels/build_label_map.py",
        "inputs": ["data/graph/cards/<snapshot>/<program>.json (F1 cards, 476 cards)"],
        "evidence_order": EV_ORDER,
        "rules": [
            "a completion-spec: the option's completions provenance quote pairs the short form with a long form (zsh _arguments / fish complete); macOS completion files (upstream GNU docs, 2-R28) never count as (a)",
            "b man-help-pairing: the option's man or help quote names the short and the long form in the same .TP block / help line",
            "c same-program-consensus: a peer host's option for the same program carries the long form and the shared short form (the F2 rule; 665 host proposals, 653 unanimous); form-merge records without a quote also land here",
            "d description-derived: kebab label from the option description, confidence low, needs_review true — never overrides a/b/c",
            "conflict resolution: completion-spec beats man/help; in a man/help header the label whose long form is listed first after the short wins; ties break on alias mentions, then host count, then spelling",
            "global '*': a letter enters '*' only when every program that has that letter (with evidence or as a placeholder) resolves to the same label; lookup order is program entry, then '*', then placeholder",
            "the map is consulted by probes/graph/labels.py label_for() for short-only options; entries keyed by letter are case-sensitive (-R != -r)",
        ],
        "counts": counts,
        "entries_by_evidence": dict(collections.Counter(
            e["evidence"] for d in programs.values() for e in d.values())),
        "entries_by_confidence": dict(collections.Counter(
            e["confidence"] for d in programs.values() for e in d.values())),
        "conflicts_resolved": conflicts,
        "f2_conflicts_resolved": f2_resolved,
        "collisions": collisions,
        "global_letters": sorted(glob),
        "derived_skipped": skipped[:200],
        "derived_skipped_n": len(skipped),
    }}
    out["*"] = glob
    for prog in sorted(programs):
        out[prog] = dict(sorted(programs[prog].items()))
    with open(args.out, "w") as f:
        json.dump(out, f, indent=1, ensure_ascii=False)
    print(json.dumps({"counts": counts, "seconds": round(time.perf_counter() - t0, 2),
                      "out": args.out, "bytes": os.path.getsize(args.out)}, indent=1))
    print("conflicts:", len(conflicts))
    for c in conflicts:
        print(f"  {c['program']:10s} -{c['letter']:2s} -> {c['chosen']:24s} ({c['rule']}) candidates={c['candidates']}")
    print("global '*':", {k: v["label"] for k, v in glob.items()})


if __name__ == "__main__":
    main()