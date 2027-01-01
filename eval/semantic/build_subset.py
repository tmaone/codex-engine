#!/usr/bin/env python3
"""Build the frozen semantic-retrieval subset for T145 (M3 eval, ORD-179).

The subset is deterministic and rebuilt from the checked-in claims/cards data only; no
measurement is made here. It is written to `eval/semantic/subset.json` and committed BEFORE
any run — the exit compares the measured numbers against `eval/semantic/GATE.md`.

Sources (all under `data/`, read-only):

- `data/lingual/releases/2026-12-26.3/records/card.description.jsonl` — the finished
  `cards-full` release: 3,539 records, one per (snapshot, program). Each record's card id is
  `<family-dir>/<snapshot>/<program>` (the `data/cards` card_id; verified for all 3,539 by
  this script). The corpus of the eval is these 3,539 cards.
- `data/claims/capabilities/2026-12-26.jsonl` — the capability labels (`has_label`): a
  capability's `name` is a plain-language task phrase ("search text with a regular
  expression"); `canonical` is the reference tool.
- `data/claims/capability-census/2026-12-27.jsonl` — the census (`provides_op`,
  `via_subcommand`): which tools, per package manager, provide a capability.
- `data/claims/tldr/2026-12-26.jsonl` — tldr examples (`has_example`): the `intent` is a
  natural-language description of one use of a program on one family.

Two query classes:

- **capability** (ids `C001…`): the capability label as the query; judged answers = the
  programs that the capability census says provide the capability and that have a card in
  the corpus.
- **intent** (ids `I001…`): one tldr intent per program (deterministically chosen by the
  smallest sha256 over the program's candidate intents), for 150 programs drawn by the
  smallest sha256 of the program name; intents that mention the judged program's own name
  are dropped (lexical leakage); judged answer = that program.

The judged answers are **program names**: the corpus carries one card per (snapshot,
program), so a hit is any card of a judged program (the harness maps a card id to its
program by its last path component).

Usage: python3 eval/semantic/build_subset.py [--check]
  --check  compare against the committed subset.json and exit 1 on any difference (the
           frozen file is the reference; the builder is the recipe).
"""

import hashlib
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
RELEASE = "data/lingual/releases/2026-12-26.3/records/card.description.jsonl"
CAPABILITIES = "data/claims/capabilities/2026-12-26.jsonl"
CENSUS = "data/claims/capability-census/2026-12-27.jsonl"
TLDR = "data/claims/tldr/2026-12-26.jsonl"
OUT = ROOT / "eval/semantic/subset.json"

INTENT_PROGRAMS = 150
DATE_SUFFIX = re.compile(r"-\d{4}-\d{2}-\d{2}$")


def digest(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def load_cards():
    """(snapshot, program) -> record; card ids checked against the data/cards card_id."""
    cards = {}
    bad = []
    for line in (ROOT / RELEASE).open():
        line = line.strip()
        if not line:
            continue
        r = json.loads(line)
        snap = r["snapshot"]
        prog = r["subject"]["program"]
        family_dir = DATE_SUFFIX.sub("", snap)
        card_id = f"{family_dir}/{snap}/{prog}"
        card_json = ROOT / "data/cards" / snap / prog / "card.json"
        if not card_json.is_file():
            bad.append((card_id, "no data/cards card.json"))
        else:
            have = json.loads(card_json.read_text())["card_id"]
            if have != card_id:
                bad.append((card_id, have))
        cards[(snap, prog)] = {"card_id": card_id, "family": r["family"], "text": r["text"]}
    if bad:
        raise SystemExit(f"card id mismatch for {len(bad)} records, e.g. {bad[:3]}")
    return cards


def manager_snapshots(cards):
    """manager -> its snapshot (the corpus has one snapshot per manager)."""
    out = {}
    for (snap, _prog) in cards:
        manager = snap.split("-")[0]
        if manager in out and out[manager] != snap:
            raise SystemExit(f"two snapshots for manager {manager}")
        out[manager] = snap
    return out


def capability_queries(cards, manager_snapshot):
    labels = {}
    for line in (ROOT / CAPABILITIES).open():
        c = json.loads(line)
        if c.get("predicate") != "has_label":
            continue
        q = c.get("qualifiers") or {}
        cid = q.get("capability_id")
        if not cid:
            continue
        label = q.get("name") or (c.get("value") if isinstance(c.get("value"), str) else None)
        if label:
            labels.setdefault(cid, {"label": label.strip(), "canonical": q.get("canonical")})

    census = {}
    for line in (ROOT / CENSUS).open():
        c = json.loads(line)
        if c.get("predicate") not in ("provides_op", "via_subcommand"):
            continue
        v = c.get("value")
        if isinstance(v, str):
            try:
                v = json.loads(v)
            except Exception:
                continue
        if not isinstance(v, dict):
            continue
        tool, manager = v.get("tool"), v.get("manager")
        if not tool or not manager:
            continue
        snap = manager_snapshot.get(manager)
        if snap and (snap, tool) in cards:
            census.setdefault(c["subject"], set()).add(tool)

    queries = []
    for cid in sorted(labels):
        meta = labels[cid]
        judged = set(census.get(cid, set()))
        canonical = meta.get("canonical")
        if canonical and any(
            program == canonical for (_snap, program) in cards
        ):
            judged.add(canonical)
        if not judged:
            continue
        queries.append(
            {
                "id": f"C{len(queries) + 1:03d}",
                "class": "capability",
                "query": meta["label"],
                "judged": sorted(judged),
                "source": cid,
                "canonical": canonical,
            }
        )
    return queries


def intent_queries(cards, manager_snapshot):
    intents = {}
    for line in (ROOT / TLDR).open():
        c = json.loads(line)
        if c.get("predicate") != "has_example":
            continue
        v = c.get("value")
        if isinstance(v, str):
            try:
                v = json.loads(v)
            except Exception:
                continue
        if not isinstance(v, dict):
            continue
        parts = c.get("subject", "").split(":", 2)
        if len(parts) != 3 or parts[0] != "program":
            continue
        _kind, family, program = parts
        snap = manager_snapshot.get(family)
        if not snap or (snap, program) not in cards:
            continue
        intent = (v.get("intent") or "").strip()
        if len(intent) < 20:
            continue
        # lexical leakage: the intent names the judged program itself
        if re.search(r"(?<![A-Za-z0-9_-])" + re.escape(program) + r"(?![A-Za-z0-9_-])", intent, re.I):
            continue
        intents.setdefault(program, set()).add(intent)

    programs = sorted(intents, key=lambda p: (digest(p), p))[:INTENT_PROGRAMS]
    queries = []
    for program in programs:
        intent = sorted(intents[program], key=lambda t: (digest(program + "\n" + t), t))[0]
        queries.append(
            {
                "id": f"I{len(queries) + 1:03d}",
                "class": "intent",
                "query": intent,
                "judged": [program],
                "source": f"tldr:{program}",
                "canonical": None,
            }
        )
    return queries


def build():
    cards = load_cards()
    manager_snapshot = manager_snapshots(cards)
    queries = capability_queries(cards, manager_snapshot) + intent_queries(cards, manager_snapshot)
    subset = {
        "schema": "codex-semantic-subset-v1",
        "built_by": "eval/semantic/build_subset.py",
        "corpus": {
            "release": RELEASE,
            "card_id_rule": "<family-dir>/<snapshot>/<program>",
            "cards": len(cards),
            "snapshots": sorted(set(s for (s, _p) in cards)),
        },
        "sources": [CAPABILITIES, CENSUS, TLDR],
        "rule": (
            "capability: the has_label phrase of every capability whose census tools or canonical "
            "tool include a program with a card in the corpus (judged = those programs); intent: "
            "one tldr "
            "intent per program for the 150 programs with the smallest sha256(name), the intent "
            "chosen by the smallest sha256(program + newline + intent), >= 20 chars, not "
            "naming the program (judged = that program)"
        ),
        "counts": {
            "total": len(queries),
            "capability": sum(1 for q in queries if q["class"] == "capability"),
            "intent": sum(1 for q in queries if q["class"] == "intent"),
        },
        "queries": queries,
    }
    return subset


def main(argv):
    subset = build()
    text = json.dumps(subset, indent=1, ensure_ascii=False) + "\n"
    if "--check" in argv:
        have = OUT.read_text() if OUT.is_file() else ""
        if have != text:
            print("subset.json differs from the builder output", file=sys.stderr)
            return 1
        print(f"subset.json matches ({subset['counts']})")
        return 0
    OUT.write_text(text)
    print(f"wrote {OUT} — {subset['counts']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
