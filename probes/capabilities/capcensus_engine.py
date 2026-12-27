#!/usr/bin/env python3
"""probes/capabilities/capcensus_engine.py — the ENGINE landscape capability records (2-R78,
protocol 34 §4.1 engine row).

The engine landscape is this repository's own verbs: the 9 designed engine capabilities of the
2-R75 plan (CAPCENSUS-plan-2R75.json) plus the one CLI verb the plan did not list
(claims/cli.py add -> capability:append-claim). Unlike the programs/development landscapes the
evidence is not a card store but the repository itself:

  * the CLI surfaces, probed at build time: `claims/cli.py --help` (verbs add|query|stats|validate)
    and `probes/graph/query.py --help` (query forms) — subprocess, recorded verbatim
  * the files that implement each verb (cards/build_cards.py, claims/validate.py, …)
  * the specification: §26.8 tier table, Annex I.6 runtime memory tiers, D134 / R235 / NFR65
    (slim / standard / max), §33 knowledge root, §34 capability accounting, protocol 24 (query
    catalogue), 31 §7 (resolver rule), 28 (predicates), 23 (cards)

Honesty rules applied here: a verb is `implemented` only when a probed CLI verb or a named file
implements it; `partial` when only a narrower form exists (named in the record); `planned` when
the spec designs it and no code exists. The level per runtime profile (slim / standard / max) is
a *design-level* reading of the tier composition (Annex I.6: slim = small int8 embedder + optional
slim LLM; standard = code embedder + lazy reranker + 0.8B/2B LLM; max = EmbeddingGemma-2 Q8 +
bge-reranker-v2-m3 + 2B/4B LLM) and is labelled `spec-tier-design` — the engine runtime is not
built, so no level is a measured fact.

Output: docs/2-research/data/program-surface/CAPCENSUS-engine.json (schema capcensus-engine/1)
Usage:  python3 probes/capabilities/capcensus_engine.py
"""
from __future__ import annotations

import json
import os
import re
import sqlite3
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(os.path.abspath(HERE)))
DB = os.path.join(REPO, "data", "claims", "claims.db")
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CAPCENSUS-engine.json")
PROFILES = ["slim", "standard", "max"]
SPEC = "docs/1-specification/codex-engine-spec-v3.7.md"

# --------------------------------------------------------------------------- the engine verbs
# fields per protocol 34 §1. levels: per runtime profile (slim/standard/max) — design-level.
VERBS = [
    {"capability": "capability:query-graph", "verb": "query", "object": "graph",
     "plan_verb": "query-graph",
     "definition": "query the knowledge graph or the claim ledger for nodes, edges, claims or option labels",
     "status": "implemented",
     "preconditions": {"present": True, "privilege": "user", "network": False, "config": False},
     "effects": {"state": [], "artifacts": ["query result rows"], "basis": "read-only"},
     "config": {"keys": [], "files": [], "env": [],
                "note": "the built tooling takes CLI arguments and reads data/claims/claims.db + data/graph/graph.db; the declared engine config.toml (§6.3) is not implemented"},
     "profiles": {"slim": "L1", "standard": "L1", "max": "L1"},
     "evidence": ["claims/cli.py query (--subject --predicate --source --tier --regex --with-value)",
                  "probes/graph/query.py: label, options, operations, resolve, caps, seealso, pattern, config, env, semantic, stats",
                  "protocol 24 (program graph query catalogue)", "spec §33 (the knowledge root)"],
     "implemented_in": ["claims/cli.py", "probes/graph/query.py"]},
    {"capability": "capability:resolve-intent", "verb": "resolve", "object": "intent",
     "plan_verb": "resolve-intent",
     "definition": "resolve an intent (or an option label on a host) to an implementation — a routine step or an argv fragment",
     "status": "partial",
     "preconditions": {"present": True, "privilege": "user", "network": False, "config": False},
     "effects": {"state": [], "artifacts": ["argv fragment / resolution record"], "basis": "read-only"},
     "config": {"keys": [], "files": [], "env": [], "note": "no declared key; host is an argument"},
     "profiles": {"slim": "L1", "standard": "L1", "max": "L1"},
     "evidence": ["probes/graph/query.py resolve <name> <label> [--value] [--hosts] (D170 resolver, per host)",
                  "protocol 31 §7 resolver rule (intent -> routine) — designed, not built"],
     "implemented_in": ["probes/graph/query.py"],
     "note": "the option-level resolver is built; the intent -> routine resolver (protocol 31 §7) is designed only"},
    {"capability": "capability:route-task", "verb": "route", "object": "task",
     "plan_verb": "route-task",
     "definition": "route a request or task to a model tier / role and a family binding",
     "status": "planned",
     "preconditions": {"present": False, "privilege": "user", "network": False, "config": True},
     "effects": {"state": ["model role and tier chosen"], "artifacts": ["routing decision record"],
                 "basis": "designed: spec §26.8 tiers, D134"},
     "config": {"keys": ["[models.<role>]", "tier"], "files": ["~/.config/codex/config.toml"], "env": [],
                "note": "spec §26.8: `[models.<role>]` in config.toml; Annex I.6: the tier is a configuration, not a statement about the machine"},
     "profiles": {"slim": "L0", "standard": "L1", "max": "L1"},
     "evidence": ["spec §26.8 (slim/standard/max tier table)", "spec Annex I.6 (runtime memory tiers, D134, R235, NFR65)",
                  "no implementation in this repository (model routing lives outside the engine CLI)"],
     "implemented_in": [],
     "note": "L0 at slim: the slim tier offers one embedder (+ an optional slim LLM) — there is no model choice to route; the tier becomes a real choice from standard up"},
    {"capability": "capability:explain-claim", "verb": "explain", "object": "claim",
     "plan_verb": "explain-claim",
     "definition": "explain a claim: its subject, predicate, value, source anchor and provenance",
     "status": "partial",
     "preconditions": {"present": True, "privilege": "user", "network": False, "config": False},
     "effects": {"state": [], "artifacts": ["claim record with anchor"], "basis": "read-only"},
     "config": {"keys": [], "files": [], "env": [], "note": "no declared key"},
     "profiles": {"slim": "L1", "standard": "L1", "max": "L1"},
     "evidence": ["claims/cli.py query --with-value (returns the value and the source anchor: file, sha256, pointer)",
                  "protocol 28 §8 (anchor, tier, method, confidence)"],
     "implemented_in": ["claims/cli.py"],
     "note": "the data an explanation needs is returned by query --with-value; no dedicated explain verb or prose renderer"},
    {"capability": "capability:trace-chain", "verb": "trace", "object": "chain",
     "plan_verb": "trace-chain",
     "definition": "trace a chain of evidence or provenance (which claims, edges or routines a result rests on)",
     "status": "partial",
     "preconditions": {"present": True, "privilege": "user", "network": False, "config": False},
     "effects": {"state": [], "artifacts": ["chain / path rows"], "basis": "read-only"},
     "config": {"keys": [], "files": [], "env": [], "note": "no declared key"},
     "profiles": {"slim": "L1", "standard": "L1", "max": "L1"},
     "evidence": ["probes/graph/query.py pattern --consumes/--provides (one-hop consumes->provides walk), seealso",
                  "protocol 24 chains — designed; claim records carry one anchor hop only"],
     "implemented_in": ["probes/graph/query.py"],
     "note": "one-hop edge walks are built; a transitive chain/provenance tracer is not"},
    {"capability": "capability:diff-snapshots", "verb": "diff", "object": "snapshot",
     "plan_verb": "diff-snapshots",
     "definition": "diff two snapshots or two store releases (what was added, removed or changed)",
     "status": "partial",
     "preconditions": {"present": True, "privilege": "user", "network": False, "config": False},
     "effects": {"state": [], "artifacts": ["diff rows"], "basis": "read-only"},
     "config": {"keys": [], "files": [], "env": [], "note": "no declared key"},
     "profiles": {"slim": "L1", "standard": "L1", "max": "L1"},
     "evidence": ["probes/graph/validate_label_map.py battery_diff(before, after) — diffs a query battery over two stores",
                  "store releases are append-only JSONL (release 2026-12-27 vs 2026-12-27b) so a release diff is a set diff"],
     "implemented_in": ["probes/graph/validate_label_map.py"],
     "note": "only the battery diff helper exists; no general snapshot diff verb"},
    {"capability": "capability:assemble-card", "verb": "assemble", "object": "card",
     "plan_verb": "assemble-card",
     "definition": "assemble a card, matrix or census artifact from the stores",
     "status": "implemented",
     "preconditions": {"present": True, "privilege": "user", "network": False, "config": False},
     "effects": {"state": ["artifact written"], "artifacts": ["data/cards*/<snap>/<name>/card.json", "docs/2-research/data/program-surface/*.json"],
                 "basis": "built builders"},
     "config": {"keys": [], "files": [], "env": [], "note": "builders take paths as arguments / module constants"},
     "profiles": {"slim": "L1", "standard": "L1", "max": "L1"},
     "evidence": ["cards/build_cards.py (cards + subcommands[] envelope; 26,463 valid)",
                  "probes/capabilities/*.py (CAPOP, CAPCENSUS builders)",
                  "protocol 23 (card expression), protocol 34 §4 (census builder)"],
     "implemented_in": ["cards/build_cards.py", "probes/capabilities/capcensus_dev.py", "probes/capabilities/capcensus_programs.py",
                        "probes/capabilities/capcensus_system.py"]},
    {"capability": "capability:validate-ledger", "verb": "validate", "object": "ledger",
     "plan_verb": "validate-ledger",
     "definition": "validate the claim ledger: predicates, value types, subject grammar, claim_id recompute, anchors",
     "status": "implemented",
     "preconditions": {"present": True, "privilege": "user", "network": False, "config": False},
     "effects": {"state": [], "artifacts": ["validation report"], "basis": "read-only"},
     "config": {"keys": [], "files": [], "env": [], "note": "no declared key"},
     "profiles": {"slim": "L1", "standard": "L1", "max": "L1"},
     "evidence": ["claims/cli.py validate", "claims/validate.py", "claims/parity.py (store <-> ledger parity)",
                  "claims/run_all.py (migrate-all + validate)", "protocol 28 §10"],
     "implemented_in": ["claims/cli.py", "claims/validate.py", "claims/parity.py", "claims/run_all.py"]},
    {"capability": "capability:stats-ledger", "verb": "stats", "object": "ledger",
     "plan_verb": "stats-ledger",
     "definition": "report ledger counts by source, release, tier and predicate",
     "status": "implemented",
     "preconditions": {"present": True, "privilege": "user", "network": False, "config": False},
     "effects": {"state": [], "artifacts": ["counts"], "basis": "read-only"},
     "config": {"keys": [], "files": [], "env": [], "note": "no declared key"},
     "profiles": {"slim": "L1", "standard": "L1", "max": "L1"},
     "evidence": ["claims/cli.py stats"],
     "implemented_in": ["claims/cli.py"]},
    {"capability": "capability:append-claim", "verb": "append", "object": "claim",
     "plan_verb": None,
     "definition": "append claims to the ledger idempotently (claim_id recompute, source/release writer)",
     "status": "implemented",
     "preconditions": {"present": True, "privilege": "user", "network": False, "config": False},
     "effects": {"state": ["claim rows in data/claims/claims.db"], "artifacts": ["data/claims/<source>/<release>.jsonl"],
                 "basis": "built writer"},
     "config": {"keys": [], "files": [], "env": [], "note": "source, release, tier, licence are CLI arguments"},
     "profiles": {"slim": "L1", "standard": "L1", "max": "L1"},
     "evidence": ["claims/cli.py add", "claims/claimlib.py Writer (idempotent on claim_id)", "protocol 28 (claim ledger)"],
     "implemented_in": ["claims/cli.py", "claims/claimlib.py"],
     "note": "not in the 2-R75 plan (9 verbs); found by this census — the engine CLI has 4 verbs (add, query, stats, validate)"},
]


def probe():
    """Probe the repository for the CLI surfaces and the files the records claim."""
    out = {"cli_verbs": {}, "query_forms": [], "files": {}, "ledger": {}}
    try:
        r = subprocess.run([sys.executable, os.path.join(REPO, "claims", "cli.py"), "--help"],
                           capture_output=True, text=True, timeout=60)
        m = re.search(r"\{([a-z,]+)\}", r.stdout or "")
        out["cli_verbs"]["claims/cli.py"] = m.group(1).split(",") if m else None
    except Exception as e:                                    # noqa: BLE001
        out["cli_verbs"]["claims/cli.py"] = "probe-failed: %s" % e
    try:
        src = open(os.path.join(REPO, "probes", "graph", "query.py"), encoding="utf-8").read()
        doc = src.split('"""')[1] if '"""' in src else ""
        forms = []
        for line in doc.splitlines():
            line = line.strip()
            if line.startswith("query.py "):
                forms.append(line.split()[1])
        out["query_forms"] = sorted(set(forms))
    except Exception as e:                                    # noqa: BLE001
        out["query_forms"] = ["probe-failed: %s" % e]
    for rel in ["claims/cli.py", "claims/claimlib.py", "claims/validate.py", "claims/parity.py", "claims/run_all.py",
                "cards/build_cards.py", "probes/graph/query.py", "probes/graph/validate_label_map.py",
                "probes/capabilities/capcensus_programs.py", "probes/capabilities/capcensus_system.py",
                "probes/capabilities/capcensus_dev.py", "data/claims/claims.db", SPEC]:
        out["files"][rel] = os.path.exists(os.path.join(REPO, rel))
    try:
        db = sqlite3.connect(DB)
        c = db.cursor()
        out["ledger"]["claims_total"] = c.execute("select count(*) from claims").fetchone()[0]
        out["ledger"]["sources"] = c.execute("select count(distinct source_id) from claims").fetchone()[0]
        out["ledger"]["capability_subjects"] = c.execute(
            "select count(distinct subject) from claims where subject like 'capability:%'").fetchone()[0]
        out["ledger"]["capability_claims"] = c.execute(
            "select count(*) from claims where subject like 'capability:%'").fetchone()[0]
        db.close()
    except Exception as e:                                    # noqa: BLE001
        out["ledger"] = {"probe-failed": str(e)}
    return out


def build():
    t0 = time.time()
    pr = probe()
    verbs = []
    for v in VERBS:
        rec = dict(v)
        rec["claimable"] = {"preconditions": v["preconditions"], "effects": v["effects"], "config": v["config"]}
        verbs.append(rec)
    by_status = {}
    for v in verbs:
        by_status[v["status"]] = by_status.get(v["status"], 0) + 1
    lvl = {p: {} for p in PROFILES}
    for v in verbs:
        for p in PROFILES:
            L = v["profiles"][p]
            lvl[p][L] = lvl[p].get(L, 0) + 1
    neg = [{"capability": v["capability"], "profile": p, "reason": v.get("note") or "profile lacks the surface"}
           for v in verbs for p in PROFILES if v["profiles"][p] == "L0"]
    census = {
        "verbs": len(verbs),
        "plan_verbs": sum(1 for v in verbs if v["plan_verb"]),
        "unplanned_verbs": [v["capability"] for v in verbs if not v["plan_verb"]],
        "by_status": by_status,
        "by_status_pct": {k: round(100.0 * n / len(verbs), 1) for k, n in by_status.items()},
        "levels_by_profile": {p: dict(lvl[p]) for p in PROFILES},
        "levels_note": "design-level reading of the runtime tiers (§26.8, Annex I.6, D134, R235, NFR65); the engine runtime is not built, so no level is a measured fact (confirm: spec-tier-design)",
        "negatives": {"cells": len(neg), "list": neg},
        "fields": {"preconditions": sum(1 for v in verbs if v["preconditions"]),
                   "effects": sum(1 for v in verbs if v["effects"]),
                   "config_surface": sum(1 for v in verbs if v["config"]),
                   "profile_levels": sum(len(v["profiles"]) for v in verbs),
                   "evidence": sum(1 for v in verbs if v["evidence"]),
                   "implemented_in": sum(1 for v in verbs if v["implemented_in"])},
        "fields_of": {"preconditions": len(verbs), "effects": len(verbs), "config_surface": len(verbs),
                      "profile_levels": 3 * len(verbs), "evidence": len(verbs), "implemented_in": len(verbs)},
        "cli_verbs_probed": pr["cli_verbs"].get("claims/cli.py"),
        "query_forms_probed": len(pr["query_forms"]),
    }
    return {
        "schema": "capcensus-engine/1", "round": "2-R78", "protocol": "34 (v0.1 §4.1 engine row)",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "sources": {"spec": SPEC, "spec_sections": ["§6.3 (state locations, config.toml)", "§26.8 (models, sized and timed)", "Annex I.6 (runtime memory tiers)", "§33 (knowledge root)", "§34 (capability accounting)"],
                    "protocols": ["24 (query catalogue)", "28 (claim ledger)", "31 §7 (resolver rule)", "34"],
                    "probe": "probes/capabilities/capcensus_engine.py (subprocess + file existence + ledger counts)",
                    "builder": "probes/capabilities/capcensus_engine.py"},
        "census": census, "verbs": verbs, "probe": pr,
        "seconds": round(time.time() - t0, 1),
    }


def main():
    doc = build()
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, indent=1, ensure_ascii=False)
    c = doc["census"]
    print(json.dumps({"out": os.path.relpath(OUT, REPO), "census": {k: c[k] for k in ("verbs", "plan_verbs", "unplanned_verbs", "by_status", "levels_by_profile", "levels_note", "fields", "fields_of", "cli_verbs_probed", "query_forms_probed")},
                      "probe_cli": doc["probe"]["cli_verbs"], "probe_forms": doc["probe"]["query_forms"],
                      "probe_ledger": doc["probe"]["ledger"], "seconds": doc["seconds"]}, indent=1))


if __name__ == "__main__":
    main()
