#!/usr/bin/env python3
"""Build the engine-matrix probe inputs: fixed card schema, 50-card host capability schema,
P2 preamble text. Source data: EVAL-set-150 + EVAL150-texts-snapshot + one snapshot's programs.
Outputs into docs/2-research/data/program-surface/ENGINE-*.json|txt.
"""
import bz2, gzip, json, lzma, os, re, subprocess, sys

ROOT = "/Users/mds/codex-engine/"
SURF = ROOT + "docs/2-research/data/program-surface/"
SNAP = "macos-27.3-arm64-2026-12-23"
OPT_RE = re.compile(r"(?<![-:\w])(--[A-Za-z0-9][-A-Za-z0-9_]*(?:-[A-Za-z0-9_]+)*|-[A-Za-z])(?![-:\w=])")


def read_text(p):
    b = open(p, "rb").read()
    if p.endswith(".gz"):
        b = gzip.decompress(b)
    elif p.endswith(".bz2"):
        b = bz2.decompress(b)
    elif p.endswith(".xz"):
        b = lzma.decompress(b)
    t = b.decode("utf-8", "replace")
    return re.sub(r"(.)\x08\1", r"\1", t)


def render_roff(t):
    try:
        o = subprocess.run(["mandoc", "-T", "utf8", "-O", "width=80"],
                           input=t.encode("utf-8", "replace"), capture_output=True, timeout=20)
        s = o.stdout.decode("utf-8", "replace")
        s = re.sub(r".\x08", "", s)
        return s if len(s.strip()) > 50 else None
    except Exception:
        return None


def main():
    snapdir = os.path.join(ROOT, "data/programs", SNAP)
    progs = [json.loads(l) for l in open(os.path.join(snapdir, "programs.jsonl"))]
    cards = []
    for p in progs:
        if len(cards) >= 50:
            break
        mans = (p.get("docs") or {}).get("man") or []
        if not mans:
            continue
        opts = set()
        for m in mans[:2]:
            path = os.path.join(snapdir, "programs", p["name"], "man", m)
            if not os.path.exists(path):
                path = os.path.join(snapdir, "programs", p["name"], m)
            if not os.path.exists(path):
                continue
            try:
                txt = read_text(path)
                r = render_roff(txt)
                txt = r or txt
            except Exception:
                continue
            for mo in OPT_RE.finditer(txt):
                opts.add(mo.group(1))
        opts = sorted(o for o in opts if len(o) <= 40)
        if len(opts) < 2:
            continue
        cards.append({"id": p["name"], "options": opts[:25]})
    if len(cards) < 50:
        raise SystemExit(f"only {len(cards)} programs with man options in {SNAP}")

    # fixed card schema (same shape as EVAL-schema-150.json, plus pattern on option names)
    fixed = {
        "type": "object", "additionalProperties": False,
        "required": ["summary", "options", "subcommands"],
        "properties": {
            "summary": {"type": "string", "maxLength": 600},
            "options": {
                "type": "array", "maxItems": 100,
                "items": {
                    "type": "object", "additionalProperties": False,
                    "required": ["name"],
                    "properties": {"name": {"type": "string", "maxLength": 48,
                                            "pattern": "^-{0,2}[A-Za-z0-9][A-Za-z0-9_.+-]*$"}}
                }
            },
            "subcommands": {"type": "array", "maxItems": 80,
                            "items": {"type": "string", "maxLength": 48}},
        },
    }
    json.dump(fixed, open(SURF + "ENGINE-schema-fixed.json", "w"), indent=1)

    # 50-card host capability schema: each card is one program of the snapshot, its options
    # an enum of that card's option names, id an enum of card ids.
    card_variants = []
    for c in cards:
        card_variants.append({
            "type": "object", "additionalProperties": False,
            "required": ["id", "summary", "options"],
            "properties": {
                "id": {"type": "string", "const": c["id"]},
                "summary": {"type": "string", "maxLength": 600},
                "options": {
                    "type": "array", "maxItems": 100,
                    "items": {"type": "string", "enum": c["options"]},
                },
            },
        })
    host = {
        "type": "object", "additionalProperties": False, "required": ["cards"],
        "properties": {
            "cards": {
                "type": "array", "minItems": 1, "maxItems": 50,
                "items": {
                    "type": "object", "additionalProperties": False,
                    "required": ["id", "summary", "options"],
                    "properties": {
                        "id": {"type": "string", "enum": [c["id"] for c in cards]},
                        "summary": {"type": "string", "maxLength": 600},
                        "options": {
                            "type": "array", "maxItems": 100,
                            "items": {"type": "string",
                                      "enum": sorted({o for c in cards for o in c["options"]})},
                        },
                    },
                },
            }
        },
    }
    json.dump(host, open(SURF + "ENGINE-schema-cards50.json", "w"), indent=1)
    json.dump({"snapshot": SNAP, "cards": cards,
               "host_schema_bytes": len(json.dumps(host)),
               "fixed_schema_bytes": len(json.dumps(fixed))},
              open(SURF + "ENGINE-cards50-build.json", "w"), indent=1)

    pre = json.load(open(SURF + "EVAL150-preambles.json"))["P2"].split("<<DOC>>")[0].rstrip()
    open(SURF + "ENGINE-preamble-P2.txt", "w").write(pre)
    print("cards:", len(cards), "options total:", sum(len(c["options"]) for c in cards))
    print("fixed bytes:", len(json.dumps(fixed)), "host bytes:", len(json.dumps(host)))


if __name__ == "__main__":
    main()
