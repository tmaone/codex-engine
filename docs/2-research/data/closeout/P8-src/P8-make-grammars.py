#!/usr/bin/env python3
"""P8 — regenerate GBNFs for the tight/flat IntentFrame schemas and emit
compact-whitespace variants of all of them.

Compact = the converter's `space` rule (which allows "\n"{1,2} [ \t]{0,20})
is replaced by the empty string, so the only accepted serialisation is the
one with no whitespace between tokens at all.

Usage: python3 P8-make-grammars.py
Writes P8-grammar-manifest.json (bytes, rules, sha256, space rule before/after).
"""
import hashlib
import json
import os
import re
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
P2 = "/Users/mds/.hermes/cache/scratch/closeout-P2"
DRIVER = os.path.join(P2, "gbnf_driver")
DATA = "/Users/mds/codex-engine/docs/2-research/data"


def convert(schema_path):
    p = subprocess.run([DRIVER, schema_path], capture_output=True, text=True, check=True)
    return p.stdout


def compact(gbnf):
    lines = gbnf.splitlines()
    out, replaced = [], []
    for ln in lines:
        if ln.startswith("space ::="):
            replaced.append(ln)
            out.append('space ::= ""')
        else:
            out.append(ln)
    return "\n".join(out) + "\n", replaced


def main():
    jobs = [
        ("if_pretty", os.path.join(DATA, "R2-schema-intentframe.json")),
        ("if_tight", os.path.join(HERE, "P8-schema-if-tight.json")),
        ("if_flat", os.path.join(HERE, "P8-schema-if-flat.json")),
        ("contract", os.path.join(DATA, "R2-schema-contract.json")),
    ]
    manifest = {}
    for name, schema in jobs:
        g = convert(schema)
        (path := os.path.join(HERE, f"P8-{name}.gbnf"))
        open(path, "w").write(g)
        c, rep = compact(g)
        cpath = os.path.join(HERE, f"P8-{name}-compact.gbnf")
        open(cpath, "w").write(c)
        manifest[name] = {
            "schema": schema,
            "schema_sha256": hashlib.sha256(open(schema, "rb").read()).hexdigest()[:16],
            "gbnf": path, "gbnf_bytes": len(g), "gbnf_rules": sum(1 for l in g.splitlines() if "::=" in l),
            "compact_gbnf": cpath, "compact_bytes": len(c), "compact_rules": sum(1 for l in c.splitlines() if "::=" in l),
            "space_rule_replaced": rep,
            "other_space_literals": [l for l in g.splitlines() if not l.startswith("space ::=") and '" "' in l][:5],
        }
        print(name, manifest[name]["gbnf_rules"], "rules", manifest[name]["gbnf_bytes"], "->", manifest[name]["compact_bytes"], "compact bytes")
    json.dump(manifest, open(os.path.join(HERE, "P8-grammar-manifest.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
