#!/usr/bin/env python3
"""cards/measure_surface.py — operational-surface coverage of the card store (2-R41).

Reads data/cards (schema v1.1: config_files[], env_vars[]) and the 2-R28 section census
(docs/2-research/data/program-surface/CENSUS-mandoc.json), and writes:

  docs/2-research/data/program-surface/OPS-surface.json   per-family table
  docs/2-research/data/program-surface/OPS-top.json       top-20 env vars / config paths

Usage: python3 cards/measure_surface.py [--root data/cards] [--out-dir docs/2-research/data/program-surface]
"""
from __future__ import annotations

import argparse
import collections
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
DEFAULT_OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
CENSUS = os.path.join(DEFAULT_OUT, "CENSUS-mandoc.json")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=os.path.join(REPO, "data", "cards"))
    ap.add_argument("--out-dir", default=DEFAULT_OUT)
    a = ap.parse_args()

    census = json.load(open(CENSUS, encoding="utf-8")) if os.path.isfile(CENSUS) else {}
    fams = collections.OrderedDict()
    env_programs = collections.defaultdict(set)     # name -> {family}
    env_cards = collections.Counter()
    env_fam = collections.defaultdict(collections.Counter)
    cfg_programs = collections.defaultdict(set)
    cfg_cards = collections.Counter()
    cfg_fam = collections.defaultdict(collections.Counter)
    fam_env_top = collections.defaultdict(collections.Counter)
    fam_cfg_top = collections.defaultdict(collections.Counter)

    for snap in sorted(os.listdir(a.root)):
        sd = os.path.join(a.root, snap)
        if not os.path.isdir(sd) or snap.startswith("_"):
            continue
        fam = snap.split("-arm64-")[0]
        st = {"snapshot": snap, "family": fam, "cards": 0, "cards_env": 0, "cards_config": 0,
              "env_total": 0, "config_total": 0, "cards_env_section": 0, "cards_env_inline_only": 0,
              "cards_cfg_section": 0, "env_evidence": collections.Counter(),
              "cfg_evidence": collections.Counter(), "env_confidence": collections.Counter(),
              "cfg_confidence": collections.Counter(), "env_kind": collections.Counter(),
              "cfg_kind": collections.Counter(), "cfg_role": collections.Counter(),
              "cfg_access": collections.Counter(), "cfg_format": collections.Counter(),
              "env_desc_null": 0, "cfg_desc_null": 0, "env_default_set": 0, "env_required_true": 0,
              "env_values_set": 0, "env_related_option": 0, "env_unique_names": 0,
              "cfg_unique_paths": 0, "env_man_section_pages": 0}
        env_names, cfg_paths = set(), set()
        f_env_top, f_cfg_top = collections.Counter(), collections.Counter()
        for name in sorted(os.listdir(sd)):
            p = os.path.join(sd, name, "card.json")
            if not os.path.isfile(p):
                continue
            card = json.load(open(p, encoding="utf-8"))
            st["cards"] += 1
            ev = (card.get("env_vars") or {}).get("value") or []
            cf = (card.get("config_files") or {}).get("value") or []
            if ev:
                st["cards_env"] += 1
                if any(x["evidence"] == "man-environment" for x in ev):
                    st["cards_env_section"] += 1
                elif all(x["evidence"].startswith("inline") or x["evidence"] == "help-environment" for x in ev):
                    st["cards_env_inline_only"] += 1
            if cf:
                st["cards_config"] += 1
                if any(x["evidence"] == "man-files" for x in cf):
                    st["cards_cfg_section"] += 1
            for it in ev:
                st["env_total"] += 1
                st["env_evidence"][it["evidence"]] += 1
                st["env_confidence"][it.get("confidence")] += 1
                st["env_kind"][it.get("kind")] += 1
                st["env_desc_null"] += 1 if it.get("description") is None else 0
                st["env_default_set"] += 1 if it.get("default") else 0
                st["env_required_true"] += 1 if it.get("required") is True else 0
                st["env_values_set"] += 1 if it.get("values") else 0
                st["env_related_option"] += 1 if it.get("related_option") else 0
                env_names.add(it["name"])
                f_env_top[it["name"]] += 1
                env_programs[it["name"]].add(fam)
                env_cards[it["name"]] += 1
                env_fam[it["name"]][fam] += 1
            for it in cf:
                st["config_total"] += 1
                st["cfg_evidence"][it["evidence"]] += 1
                st["cfg_confidence"][it.get("confidence")] += 1
                st["cfg_kind"][it.get("kind")] += 1
                st["cfg_role"][it.get("role")] += 1
                st["cfg_access"][it.get("access")] += 1
                st["cfg_format"][it.get("format")] += 1
                st["cfg_desc_null"] += 1 if it.get("description") is None else 0
                cfg_paths.add(it["path"])
                f_cfg_top[it["path"]] += 1
                cfg_programs[it["path"]].add(fam)
                cfg_cards[it["path"]] += 1
                cfg_fam[it["path"]][fam] += 1
        st["env_unique_names"] = len(env_names)
        st["cfg_unique_paths"] = len(cfg_paths)
        fam_env_top[fam] = f_env_top
        fam_cfg_top[fam] = f_cfg_top
        # 2-R28 section census (pages of the family)
        c = census.get(snap) or {}
        pages = c.get("pages") or 0
        st["census_pages"] = pages
        st["census_pages_env_section"] = c.get("has_ENVIRONMENT")
        st["census_pages_files_section"] = c.get("has_FILES")
        if pages:
            st["census_env_pct"] = round(100.0 * (c.get("has_ENVIRONMENT") or 0) / pages, 1)
            st["census_files_pct"] = round(100.0 * (c.get("has_FILES") or 0) / pages, 1)
        st["cards_env_pct"] = round(100.0 * st["cards_env"] / max(1, st["cards"]), 1)
        st["cards_config_pct"] = round(100.0 * st["cards_config"] / max(1, st["cards"]), 1)
        for k in ("env_evidence", "cfg_evidence", "env_confidence", "cfg_confidence", "env_kind",
                  "cfg_kind", "cfg_role", "cfg_access", "cfg_format"):
            st[k] = dict(st[k].most_common())
        fams[snap] = st

    tot = {}
    for k in ("cards", "cards_env", "cards_config", "env_total", "config_total", "cards_env_section",
              "cards_env_inline_only", "cards_cfg_section", "env_desc_null", "cfg_desc_null",
              "env_default_set", "env_required_true", "env_values_set", "env_related_option"):
        tot[k] = sum(s[k] for s in fams.values())
    for k in ("env_evidence", "cfg_evidence", "env_confidence", "cfg_confidence", "env_kind",
              "cfg_kind", "cfg_role", "cfg_access", "cfg_format"):
        c = collections.Counter()
        for s in fams.values():
            c.update(s[k])
        tot[k] = dict(c.most_common())
    tot["unique_env_names"] = len(env_programs)
    tot["unique_config_paths"] = len(cfg_programs)
    tot["cards_env_pct"] = round(100.0 * tot["cards_env"] / max(1, tot["cards"]), 1)
    tot["cards_config_pct"] = round(100.0 * tot["cards_config"] / max(1, tot["cards"]), 1)

    surface = {"generated_by": "cards/measure_surface.py", "schema_version": "1.1",
               "families": fams, "total": tot}
    top = {
        "env_vars": [{"name": n, "cards": env_cards[n], "families": len(env_programs[n]),
                      "by_family": dict(env_fam[n].most_common())}
                     for n in sorted(env_cards, key=lambda x: (-env_cards[x], x))[:20]],
        "config_paths": [{"path": p, "cards": cfg_cards[p], "families": len(cfg_programs[p]),
                          "by_family": dict(cfg_fam[p].most_common())}
                         for p in sorted(cfg_cards, key=lambda x: (-cfg_cards[x], x))[:20]],
        "by_family_top15": {
            fam: {"env_vars": [{"name": n, "cards": c} for n, c in fam_env_top[fam].most_common(15)],
                  "config_paths": [{"path": p, "cards": c} for p, c in fam_cfg_top[fam].most_common(15)]}
            for fam in sorted(fam_env_top)},
        "env_vars_by_program_name": [{"name": n, "programs": len(env_programs[n])}
                                     for n in sorted(env_programs, key=lambda x: (-len(env_programs[x]), x))[:20]],
        "config_paths_by_program_name": [{"path": p, "programs": len(cfg_programs[p])}
                                         for p in sorted(cfg_programs, key=lambda x: (-len(cfg_programs[x]), x))[:20]],
    }
    os.makedirs(a.out_dir, exist_ok=True)
    with open(os.path.join(a.out_dir, "OPS-surface.json"), "w", encoding="utf-8") as f:
        json.dump(surface, f, ensure_ascii=False, indent=1)
    with open(os.path.join(a.out_dir, "OPS-top.json"), "w", encoding="utf-8") as f:
        json.dump(top, f, ensure_ascii=False, indent=1)

    print(f"{'family':34s} {'cards':>5s} {'env%':>6s} {'cfg%':>6s} {'env':>5s} {'cfg':>5s} "
          f"{'sec%':>5s} {'files%':>6s} {'envH':>5s} {'cfgH':>5s}")
    for snap, s in fams.items():
        print(f"{s['family']:34s} {s['cards']:5d} {s['cards_env_pct']:6.1f} {s['cards_config_pct']:6.1f} "
              f"{s['env_total']:5d} {s['config_total']:5d} {s.get('census_env_pct', 0):5.1f} "
              f"{s.get('census_files_pct', 0):6.1f} {s['cards_env_section']:5d} {s['cards_cfg_section']:5d}")
    print(f"{'TOTAL':34s} {tot['cards']:5d} {tot['cards_env_pct']:6.1f} {tot['cards_config_pct']:6.1f} "
          f"{tot['env_total']:5d} {tot['config_total']:5d}")
    print("unique env names", tot["unique_env_names"], "unique config paths", tot["unique_config_paths"])
    print("wrote", os.path.join(a.out_dir, "OPS-surface.json"), "and OPS-top.json")


if __name__ == "__main__":
    main()
